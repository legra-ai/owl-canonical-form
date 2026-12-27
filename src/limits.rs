//! [`OrderingLimits`]: what may be held in memory outside the sort.

use std::num::NonZeroUsize;

/// The bounds of one part of an ontology, and of the anonymous individuals that
/// are connected with each other. The sort has a budget of its own,
/// in the sort governor, and goes on in files when that is full.
#[derive(Debug, Clone, Copy)]
pub struct OrderingLimits {
    pub(crate) part_bytes: usize,
    pub(crate) depth: usize,
    connected_bytes: NonZeroUsize,
    label_work: NonZeroUsize,
}

impl OrderingLimits {
    /// The largest nesting depth that [`Self::with_depth`] accepts.
    pub const MAX_DEPTH: usize = 256;

    /// The bytes of text that one axiom may have, with full IRIs and with the
    /// comments of all its copies.
    #[must_use]
    pub const fn with_part_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.part_bytes = bytes.get();
        self
    }

    /// How deep class expressions, data ranges or annotations may nest, at
    /// most [`Self::MAX_DEPTH`].
    #[must_use]
    pub const fn with_depth(mut self, depth: NonZeroUsize) -> Self {
        self.depth = if depth.get() < Self::MAX_DEPTH {
            depth.get()
        } else {
            Self::MAX_DEPTH
        };
        self
    }

    /// The bytes that the axioms about one group of connected anonymous
    /// individuals may take while their labels are found. Two of them are
    /// connected if one axiom mentions both.
    #[must_use]
    pub const fn with_connected_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.connected_bytes = bytes;
        self
    }

    /// The bytes that may be hashed to find the labels of one such group. This
    /// bounds the time: some groups would take longer than anyone can wait.
    #[must_use]
    pub const fn with_label_work(mut self, bytes: NonZeroUsize) -> Self {
        self.label_work = bytes;
        self
    }

    pub(crate) fn of_labels(self) -> rdf_canonical_form::OrderingLimits {
        rdf_canonical_form::OrderingLimits::default()
            .with_component_bytes(self.connected_bytes)
            .with_label_work(self.label_work)
    }
}

impl Default for OrderingLimits {
    fn default() -> Self {
        Self {
            part_bytes: 64 * 1024 * 1024,
            depth: Self::MAX_DEPTH,
            connected_bytes: const { NonZeroUsize::new(64 * 1024 * 1024).unwrap() },
            label_work: const { NonZeroUsize::new(512 * 1024 * 1024).unwrap() },
        }
    }
}
