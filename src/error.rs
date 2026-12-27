//! Why an ontology has no canonical order here, or why it was not found.

use {
    owl_structural_model::{BlankNodeId, OntologyId},
    sort_governor::SorterError,
};

/// A failure of the ordering stage.
#[derive(Debug, thiserror::Error)]
pub enum OrderingError {
    /// The ontology has an anonymous individual. Its label means nothing, so
    /// it must not decide the order.
    #[error("the anonymous individual _:{} has no place in the order", .individual.label())]
    AnonymousIndividual {
        /// The individual, with the label of its document.
        individual: Box<BlankNodeId>,
    },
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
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
}
