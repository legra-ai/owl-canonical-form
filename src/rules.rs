//! [`OrderingRules`]: what a caller can choose about the order.

/// Choices for a syntax with a frame for each entity, such as the Manchester
/// syntax. Without them, the order is the usual one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OrderingRules {
    pub(crate) pairs_by_declaration: bool,
    pub(crate) keys_among_classes: bool,
}

impl OrderingRules {
    /// The usual order.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pairs_by_declaration: false,
            keys_among_classes: false,
        }
    }

    /// Put a symmetric axiom with two operands, such as
    /// `DisjointClasses(ex:Cup ex:Jug)`, in the group of the first of its names
    /// that the ontology declares, as the kind of entity that the axiom needs.
    /// If it declares neither, the axiom goes to the last group. Without this,
    /// the first name counts, declared or not.
    ///
    /// The declarations can come after the axiom. They are kept in a sort of
    /// their own, which goes on in files when its budget is full.
    #[must_use]
    pub const fn with_pairs_by_declaration(mut self) -> Self {
        self.pairs_by_declaration = true;
        self
    }

    /// Put `HasKey` directly behind the other axioms about a class. Without
    /// this, axioms about properties and datatypes are between them if an IRI
    /// names a class and one of those.
    #[must_use]
    pub const fn with_keys_among_classes(mut self) -> Self {
        self.keys_among_classes = true;
        self
    }
}
