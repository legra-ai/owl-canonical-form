//! [`OrderingLimits`]: what may be held in memory outside the sort.

use std::num::NonZeroUsize;

/// The bounds of one part of an ontology. The sort has a budget of its own,
/// in the sort governor, and goes on in files when that is full.
#[derive(Debug, Clone, Copy)]
pub struct OrderingLimits {
    pub(crate) part_bytes: usize,
    pub(crate) depth: usize,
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
}

impl Default for OrderingLimits {
    fn default() -> Self {
        Self {
            part_bytes: 64 * 1024 * 1024,
            depth: Self::MAX_DEPTH,
        }
    }
}
