//! [`OrderingStage`]: takes the parts of an ontology in any order.

use {
    crate::{
        Budget, OntologyPart, OrderedOntology, OrderingError, OrderingLimits, OrderingRules,
        PartComments, Repetitions,
        anonymous::{Digest, Waiting},
        code::Encoder,
        place::Place,
        placing::Placing,
        row::{PartRow, SourcePlace},
    },
    owl_structural_model::{DocumentPosition, OntologyId},
    sort_governor::SorterHandle,
};

/// Takes the parts of one ontology in any order, repeated ones included, and
/// returns them as an [`OrderedOntology`].
pub struct OrderingStage {
    sorter: SorterHandle,
    placing: Placing,
    /// The parts with anonymous individuals, if there are any.
    waiting: Option<Box<Waiting>>,
    limits: OrderingLimits,
    header: Option<OntologyId>,
    repetitions: Repetitions,
}

impl OrderingStage {
    /// Open a stage whose sort is admitted, budgeted and spilled by `sorter`.
    ///
    /// # Errors
    ///
    /// [`OrderingError::Sort`] when the sorter has stopped.
    pub async fn open(
        sorter: &SorterHandle,
        limits: OrderingLimits,
    ) -> Result<Self, OrderingError> {
        Self::open_with(sorter, limits, OrderingRules::new()).await
    }

    /// As [`Self::open`], with another order than the usual one.
    ///
    /// # Errors
    ///
    /// Those of [`Self::open`].
    pub async fn open_with(
        sorter: &SorterHandle,
        limits: OrderingLimits,
        rules: OrderingRules,
    ) -> Result<Self, OrderingError> {
        Ok(Self {
            sorter: sorter.clone(),
            placing: Placing::open(sorter, limits, Place(rules)).await?,
            waiting: None,
            limits,
            header: None,
            repetitions: Repetitions::default(),
        })
    }

    /// Add a part with the comments that belong to it, as
    /// [`Self::insert_at`] does, but without a position.
    ///
    /// # Errors
    ///
    /// Those of [`Self::insert_at`].
    pub async fn insert(
        &mut self,
        part: OntologyPart,
        comments: PartComments,
    ) -> Result<(), OrderingError> {
        self.insert_part(part, comments, None).await
    }

    /// Add a part with the comments that belong to it and its position in the
    /// source, which [`Repetitions`] tells when the part is a repetition. They
    /// make no difference to the order.
    ///
    /// # Errors
    ///
    /// [`OrderingError::SecondHeader`], [`OrderingError::Budget`], and the
    /// errors of the sort. The stage cannot
    /// go on after an error.
    pub async fn insert_at(
        &mut self,
        part: OntologyPart,
        comments: PartComments,
        position: DocumentPosition,
    ) -> Result<(), OrderingError> {
        self.insert_part(part, comments, Some(position.into()))
            .await
    }

    async fn insert_part(
        &mut self,
        part: OntologyPart,
        comments: PartComments,
        place: Option<SourcePlace>,
    ) -> Result<(), OrderingError> {
        if let OntologyPart::Header(id) = &part {
            self.keep_header(id)?;
        }
        let mut encoder = Encoder::new(self.limits);
        let (key, claim) = self.placing.place().claimed(&part, &mut encoder)?;
        self.repetitions.add(encoder.left_out(), place);
        let limit = self.limits.part_bytes;
        if key.as_bytes().len() + comments.text_bytes() > limit {
            return Err(OrderingError::Budget(Budget::PartBytes { limit }));
        }
        let row = PartRow::new(key, comments, place);
        let individuals = encoder.into_individuals();
        if individuals.is_empty() {
            self.placing.push(row, claim).await
        } else {
            Box::pin(self.wait(row, individuals)).await
        }
    }

    /// Keep a part until its anonymous individuals have their labels.
    async fn wait(&mut self, row: PartRow, individuals: Vec<Digest>) -> Result<(), OrderingError> {
        let waiting = if let Some(waiting) = &mut self.waiting {
            waiting
        } else {
            let waiting = Waiting::open(&self.sorter, self.limits).await?;
            self.waiting.insert(Box::new(waiting))
        };
        waiting.insert(row, individuals).await
    }

    fn keep_header(&mut self, id: &OntologyId) -> Result<(), OrderingError> {
        match &self.header {
            Some(first) if first != id => Err(OrderingError::SecondHeader {
                first: Box::new(first.clone()),
                second: Box::new(id.clone()),
            }),
            Some(_) => Ok(()),
            None => {
                self.header = Some(id.clone());
                Ok(())
            }
        }
    }

    /// Find the labels of the anonymous individuals, and the order of all
    /// parts.
    ///
    /// # Errors
    ///
    /// [`OrderingError::Budget`] when finding the labels takes too much memory
    /// or work, and the errors of the sort.
    pub async fn finish(mut self) -> Result<OrderedOntology, OrderingError> {
        if let Some(waiting) = self.waiting {
            Box::pin(waiting.finish(&mut self.placing)).await?;
        }
        let parts = self.placing.finish().await?;
        Ok(OrderedOntology::new(parts, self.limits, self.repetitions))
    }
}
