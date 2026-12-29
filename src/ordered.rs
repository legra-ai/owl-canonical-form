//! [`OrderedOntology`]: the parts of an ontology in document order.

use crate::{
    Budget, Group, OntologyPart, OrderedPart, OrderingError, OrderingLimits, PartComments,
    Repetitions,
    pair::Pair,
    place::Place,
    row::{PartKey, PartRow, SourcePlace},
    session::Sorted,
};

/// The parts of one ontology, as a stream in document order, each part once.
///
/// One part at a time is in memory. Reading them all removes the files of the
/// sort; [`Self::close`] does so earlier.
pub struct OrderedOntology {
    parts: Sorted<PartRow>,
    limits: OrderingLimits,
    group: Option<Group>,
    repetitions: Repetitions,
}

impl OrderedOntology {
    pub(crate) const fn new(
        parts: Sorted<PartRow>,
        limits: OrderingLimits,
        repetitions: Repetitions,
    ) -> Self {
        Self {
            parts,
            limits,
            group: None,
            repetitions,
        }
    }

    /// The next part, or `None` at the end.
    ///
    /// # Errors
    ///
    /// [`Budget::PartBytes`] when the comments of all copies of one part take
    /// too much memory, and the errors of the sort.
    pub async fn next_part(&mut self) -> Result<Option<OrderedPart>, OrderingError> {
        let Some(row) = self.parts.next().await? else {
            return Ok(None);
        };
        let place = row.place();
        let (key, comments) = row.into_parts();
        let (group, part) = Place::read(&key)?;
        let comments = self.merge_copies(&key, &part, comments, place).await?;
        let starts_group = self.group.as_ref() != Some(&group);
        if starts_group {
            self.group = Some(group.clone());
        }
        Ok(Some(OrderedPart {
            part,
            comments,
            group,
            starts_group,
        }))
    }

    async fn merge_copies(
        &mut self,
        key: &PartKey,
        part: &OntologyPart,
        mut comments: PartComments,
        mut first: Option<SourcePlace>,
    ) -> Result<PartComments, OrderingError> {
        let limit = self.limits.part_bytes;
        let mut bytes = key.as_bytes().len() + comments.text_bytes();
        while let Some(copy) = self.parts.next_if(|row| row.key() == key).await? {
            // Copies come in any order, and the first one is not a repetition.
            let repeated = first.max(copy.place());
            first = first.min(copy.place());
            let is_pair = Pair::is_repeated_in_frames(part);
            self.repetitions.add_part(is_pair, repeated);
            let (_, more) = copy.into_parts();
            bytes += more.text_bytes();
            if bytes > limit {
                return Err(OrderingError::Budget(Budget::PartBytes { limit }));
            }
            comments.merge(more);
        }
        comments.sort();
        Ok(comments)
    }

    /// What came more than once. The parts among them are all counted after the
    /// last part was read.
    #[must_use]
    pub const fn repetitions(&self) -> Repetitions {
        self.repetitions
    }

    /// Drop the remaining parts and wait until their files are removed.
    ///
    /// # Errors
    ///
    /// [`OrderingError::Sort`] when a file cannot be removed.
    pub async fn close(self) -> Result<(), OrderingError> {
        self.parts.close().await
    }
}
