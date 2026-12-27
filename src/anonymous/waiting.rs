//! [`Waiting`]: parts that have no place yet, because they mention anonymous
//! individuals.

use {
    super::{Digest, Label, statements::Statements},
    crate::{
        OrderingError, OrderingLimits,
        code::{Encoder, Labels, Names},
        place::Place,
        row::{PartKey, PartRow},
        session::{Sorted, Sorting},
    },
    rdf_canonical_form::{BlankNodeLabels, LabelledBlankNodes},
    serde::{Deserialize, Serialize},
    sort_governor::SorterHandle,
};

/// The number of a part, in the order in which they came.
type PartNumber = u64;

/// A part under the names of the source.
#[derive(Debug, Serialize, Deserialize)]
struct WaitingRow {
    number: PartNumber,
    part: PartRow,
}

/// An individual that a part mentions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct MentionRow {
    individual: Digest,
    part: PartNumber,
}

/// The label of an individual.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LabelRow {
    individual: Digest,
    label: Label,
}

/// The label of an individual that a part mentions.
#[derive(Debug, Serialize, Deserialize)]
struct RenameRow {
    part: PartNumber,
    label: LabelRow,
}

/// Keeps the parts in sorts until all labels are known.
pub(crate) struct Waiting {
    sorter: SorterHandle,
    limits: OrderingLimits,
    labels: BlankNodeLabels,
    count: PartNumber,
    parts: Sorting<PartNumber, WaitingRow>,
    mentions: Sorting<MentionRow, MentionRow>,
}

impl Waiting {
    pub(crate) async fn open(
        sorter: &SorterHandle,
        limits: OrderingLimits,
    ) -> Result<Self, OrderingError> {
        Ok(Self {
            sorter: sorter.clone(),
            limits,
            labels: BlankNodeLabels::open(sorter, limits.of_labels()).await?,
            count: 0,
            parts: Sorting::open(sorter, "parts to label").await?,
            mentions: Sorting::open(sorter, "mentions of individuals").await?,
        })
    }

    /// Add a part that mentions `individuals`.
    pub(crate) async fn insert(
        &mut self,
        part: PartRow,
        mut individuals: Vec<Digest>,
    ) -> Result<(), OrderingError> {
        let (_, read) = Place::read(part.key())?;
        for said in Statements::of(&read, part.key(), self.limits)? {
            self.labels.insert_noted(&said.quad, &said.note).await?;
        }
        let number = self.count;
        self.count += 1;
        individuals.sort_unstable();
        individuals.dedup();
        for individual in individuals {
            let row = MentionRow {
                individual,
                part: number,
            };
            let bytes = 2 * size_of::<MentionRow>();
            self.mentions.push(row, row, bytes).await?;
        }
        let bytes = size_of::<WaitingRow>() + part.retained_bytes();
        let row = WaitingRow { number, part };
        self.parts.push(number, row, bytes).await
    }

    /// Find the labels, and put every part in its place in `sorted`.
    pub(crate) async fn finish(
        self,
        sorted: &mut Sorting<PartKey, PartRow>,
    ) -> Result<(), OrderingError> {
        let labels = Box::pin(self.labels.finish()).await?;
        let labels = Self::by_individual(&self.sorter, labels).await?;
        let mentions = self.mentions.finish().await?;
        let mut renames = Self::by_part(&self.sorter, mentions, labels).await?;
        let mut parts = self.parts.finish().await?;
        while let Some(WaitingRow { number, part }) = parts.next().await? {
            let mut labels = Labels::new();
            while let Some(row) = renames.next_if(|row| row.part == number).await? {
                labels.insert(row.label.individual, row.label.label);
            }
            let (_, read) = Place::read(part.key())?;
            let mut encoder = Encoder::with_names(self.limits, Names::Labels(labels));
            let key = Place::key(&read, &mut encoder)?;
            sorted.push_part(part.with_key(key)).await?;
        }
        Ok(())
    }

    async fn by_individual(
        sorter: &SorterHandle,
        mut labels: LabelledBlankNodes,
    ) -> Result<Sorted<LabelRow>, OrderingError> {
        let mut rows = Sorting::open(sorter, "labels of individuals").await?;
        while let Some(node) = labels.next().await? {
            let individual = Digest::of_node(&node.source);
            let label = Label::new(node.labelled.label())?;
            let bytes = 2 * size_of::<LabelRow>() + label.retained_bytes();
            let row = LabelRow { individual, label };
            rows.push(individual, row, bytes).await?;
        }
        rows.finish().await
    }

    async fn by_part(
        sorter: &SorterHandle,
        mut mentions: Sorted<MentionRow>,
        mut labels: Sorted<LabelRow>,
    ) -> Result<Sorted<RenameRow>, OrderingError> {
        let mut rows = Sorting::open(sorter, "labels of parts").await?;
        while let Some(label) = labels.next().await? {
            while let Some(mention) = mentions
                .next_if(|row| row.individual == label.individual)
                .await?
            {
                let part = mention.part;
                let bytes = 2 * size_of::<RenameRow>() + label.label.retained_bytes();
                let label = label.clone();
                rows.push(part, RenameRow { part, label }, bytes).await?;
            }
        }
        rows.finish().await
    }
}
