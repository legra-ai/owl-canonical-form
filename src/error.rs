//! Why an ontology has no canonical order here, or why it was not found.

use {
    owl_structural_model::{BlankNodeId, OntologyId},
    sort_governor::SorterError,
};

/// A failure of the ordering stage.
#[derive(Debug, thiserror::Error)]
pub enum OrderingError {
    /// There are two headers that are not the same. A stage takes one
    /// ontology.
    #[error("a second ontology, {second}, comes after {first}")]
    SecondHeader {
        /// The header that came first.
        first: Box<OntologyId>,
        /// The other one.
        second: Box<OntologyId>,
    },
    /// A bound on memory was reached.
    #[error("{0}")]
    Budget(Budget),
    /// The labels of the anonymous individuals were not found for a reason
    /// that this crate does not expect.
    #[error("the anonymous individuals have no labels: {0}")]
    Labels(Box<rdf_canonical_form::OrderingError>),
    /// The sort failed.
    #[error(transparent)]
    Sort(#[from] SorterError),
    /// The sort returned something that did not go in.
    #[error("the sort returned a damaged row")]
    DamagedRow,
}

impl OrderingError {
    /// Whether a larger budget could have led to a result.
    #[must_use]
    pub const fn is_budget(&self) -> bool {
        matches!(
            self,
            Self::Budget(_) | Self::Sort(SorterError::MemoryBudget { .. } | SorterError::RunLimit)
        )
    }
}

/// A bound that was reached.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Budget {
    /// See
    /// [`OrderingLimits::with_part_bytes`](crate::OrderingLimits::with_part_bytes).
    #[error("one axiom with its comments takes more than {limit} bytes")]
    PartBytes {
        /// The limit in bytes.
        limit: usize,
    },
    /// See [`OrderingLimits::with_depth`](crate::OrderingLimits::with_depth).
    #[error("an axiom nests deeper than {limit} levels")]
    Depth {
        /// The limit.
        limit: usize,
    },
    /// See
    /// [`OrderingLimits::with_connected_bytes`](crate::OrderingLimits::with_connected_bytes).
    #[error(
        "the axioms about the individuals connected with _:{} take more than {limit} bytes",
        .individual.label()
    )]
    ConnectedBytes {
        /// One of the individuals, with the label of its document.
        individual: Box<BlankNodeId>,
        /// The limit in bytes.
        limit: usize,
    },
    /// See
    /// [`OrderingLimits::with_label_work`](crate::OrderingLimits::with_label_work).
    #[error(
        "telling the individuals connected with _:{} apart takes more than {limit} bytes of work",
        .individual.label()
    )]
    LabelWork {
        /// One of the individuals, with the label of its document.
        individual: Box<BlankNodeId>,
        /// The limit in bytes.
        limit: usize,
    },
}

impl From<rdf_canonical_form::OrderingError> for OrderingError {
    fn from(error: rdf_canonical_form::OrderingError) -> Self {
        use rdf_canonical_form::{Budget as Labels, OrderingError as Error};
        match error {
            Error::Sort(error) => Self::Sort(error),
            Error::Budget(Labels::ComponentBytes { node, limit }) => {
                let individual = node;
                Self::Budget(Budget::ConnectedBytes { individual, limit })
            }
            Error::Budget(Labels::LabelWork { node, limit }) => {
                let individual = node;
                Self::Budget(Budget::LabelWork { individual, limit })
            }
            other => Self::Labels(Box::new(other)),
        }
    }
}
