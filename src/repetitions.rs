//! [`Repetitions`]: what came more than once.

use {crate::row::SourcePlace, owl_structural_model::DocumentPosition};

/// How much of the document came more than once and is written once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Repetitions {
    /// Axioms, imports and annotations of the ontology.
    pub parts: Repeated,
    /// Those `parts` that are about two names, such as
    /// `DisjointClasses(ex:Cup ex:Jug)`. In a syntax with frames, many programs
    /// write such an axiom in the frames of both.
    pub pairs: Repeated,
    /// Those `parts` that are not among the `pairs`.
    pub others: Repeated,
    /// Operands of a set within one axiom, such as the second `ex:Cup` in
    /// `DisjointClasses(ex:Cup ex:Cup ex:Jug)`. A program that compares the
    /// operands pair by pair reads that as "no cup is a cup".
    pub operands: Repeated,
    /// Annotations within the annotations of one axiom or annotation.
    pub annotations: Repeated,
}

impl Repetitions {
    pub(crate) fn add_part(&mut self, is_pair: bool, place: Option<SourcePlace>) {
        self.parts.add(1, place);
        let kind = if is_pair {
            &mut self.pairs
        } else {
            &mut self.others
        };
        kind.add(1, place);
    }

    pub(crate) fn add(&mut self, left_out: LeftOut, place: Option<SourcePlace>) {
        self.operands.add(left_out.operands, place);
        self.annotations.add(left_out.annotations, place);
    }
}

/// One kind of repetition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Repeated {
    count: u64,
    first: Option<SourcePlace>,
}

impl Repeated {
    /// How many are left out.
    #[must_use]
    pub const fn count(&self) -> u64 {
        self.count
    }

    /// Where the first part is that repeats an earlier one, or that has a
    /// repetition in it. Only parts that came with their position count.
    #[must_use]
    pub fn first(&self) -> Option<DocumentPosition> {
        self.first.map(DocumentPosition::from)
    }

    pub(crate) fn add(&mut self, count: u64, place: Option<SourcePlace>) {
        if count == 0 {
            return;
        }
        self.count += count;
        self.first = match (self.first, place) {
            (Some(first), Some(place)) => Some(first.min(place)),
            (first, place) => first.or(place),
        };
    }
}

/// What the sets of one part had more than once.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LeftOut {
    pub(crate) operands: u64,
    pub(crate) annotations: u64,
}
