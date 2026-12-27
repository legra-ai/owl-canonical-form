//! [`OrderingStage`]: takes the parts of an ontology in any order.

use {
    crate::{
        Budget, OntologyPart, OrderedOntology, OrderingError, OrderingLimits, PartComments,
        Repetitions, code::Encoder, place::Place, row::PartRow, session::Sorting,
    },
    owl_structural_model::OntologyId,
    sort_governor::SorterHandle,
};

/// Takes the parts of one ontology in any order, repeated ones included, and
/// returns them as an [`OrderedOntology`].
pub struct OrderingStage {
    parts: Sorting,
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
        Ok(Self {
            parts: Sorting::open(sorter).await?,
            limits,
            header: None,
            repetitions: Repetitions::default(),
        })
    }

    /// Add a part with the comments that belong to it. They make no difference
    /// to the order.
    ///
    /// # Errors
    ///
    /// [`OrderingError::AnonymousIndividual`], [`OrderingError::SecondHeader`],
    /// [`OrderingError::Budget`], and the errors of the sort. The stage cannot
    /// go on after an error.
    pub async fn insert(
        &mut self,
        part: OntologyPart,
        comments: PartComments,
    ) -> Result<(), OrderingError> {
        if let OntologyPart::Header(id) = &part {
            self.keep_header(id)?;
        }
        let mut encoder = Encoder::new(self.limits);
        let key = Place::key(&part, &mut encoder)?;
        self.repetitions.add(encoder.repetitions());
        let limit = self.limits.part_bytes;
        if key.as_bytes().len() + comments.text_bytes() > limit {
            return Err(OrderingError::Budget(Budget::PartBytes { limit }));
        }
        self.parts.push(PartRow::new(key, comments)).await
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

    /// Find the order of all parts.
    ///
    /// # Errors
    ///
    /// The errors of the sort.
    pub async fn finish(self) -> Result<OrderedOntology, OrderingError> {
        let parts = self.parts.finish().await?;
        Ok(OrderedOntology::new(parts, self.limits, self.repetitions))
    }
}
