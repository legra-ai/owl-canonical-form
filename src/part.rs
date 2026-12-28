//! The parts of an ontology, as they go in and as they come out.

use {
    crate::{
        IriRole, OrderingError, OrderingLimits,
        code::Encoder,
        iris::{Iris, Walk},
        place::Place,
    },
    iri_rfc3987::Iri,
    owl_structural_model::{Annotation, Axiom, BlankNodeId, Comment, EventComments, OntologyId},
};

/// One part of an ontology document.
#[derive(Debug, Clone)]
pub enum OntologyPart {
    /// The IRI of the ontology and the IRI of its version, if it has them.
    Header(OntologyId),
    /// The IRI of an ontology that this one imports.
    Import(Iri<String>),
    /// An annotation of the ontology itself.
    Annotation(Box<Annotation>),
    /// An axiom with its annotations.
    Axiom(Box<Axiom>),
}

impl OntologyPart {
    /// What the part says, as bytes. Two parts say the same if and only if
    /// their bytes are the same: the operands of a set are sorted, and each
    /// comes once. An anonymous individual counts with its scope and label.
    ///
    /// A program can use this to check that a document has what it wrote. The
    /// time grows with the length of the part, while `==` on two axioms with
    /// large sets takes the square of that.
    ///
    /// # Errors
    ///
    /// [`OrderingError::Budget`] when the part is too long or nests too deep.
    pub fn content(&self, limits: OrderingLimits) -> Result<Vec<u8>, OrderingError> {
        let mut encoder = Encoder::new(limits);
        Ok(Place::unplaced(self, &mut encoder)?.into_bytes())
    }

    /// Show every IRI of the part to `see`, as often as it is there, with what
    /// it is for. Anonymous individuals have none. A writer can choose its
    /// prefixes with this.
    ///
    /// # Errors
    ///
    /// [`OrderingError::Budget`] when the part nests too deep. By then, `see`
    /// has got some of the IRIs.
    pub fn iris<'a>(
        &'a self,
        limits: OrderingLimits,
        mut see: impl FnMut(IriRole, &'a Iri<String>),
    ) -> Result<(), OrderingError> {
        self.visit(&mut Walk::new(limits, &mut see))
    }
}

/// The comments that belong to one part, in the order of the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartComments {
    /// Above the part, each on lines of its own.
    // bounded: by the byte limit of one part.
    pub above: Vec<Comment>,
    /// After the part, on the line where it ends.
    // bounded: by the byte limit of one part.
    pub beside: Vec<Comment>,
}

impl PartComments {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.above.is_empty() && self.beside.is_empty()
    }

    /// The comments in the form that the writers of the codecs take.
    #[must_use]
    pub fn as_event_comments(&self) -> EventComments<'_> {
        EventComments {
            above: &self.above,
            beside: &self.beside,
        }
    }

    pub(crate) fn text_bytes(&self) -> usize {
        let all = self.above.iter().chain(&self.beside);
        all.map(Comment::bytes).sum()
    }

    /// Add those of another copy of the same part.
    pub(crate) fn merge(&mut self, other: Self) {
        self.above.extend(other.above);
        self.beside.extend(other.beside);
    }

    /// Restore the order of the document.
    pub(crate) fn sort(&mut self) {
        for comments in [&mut self.above, &mut self.beside] {
            comments.sort_by(|left, right| {
                let place = |it: &Comment| it.position().byte_offset();
                let by_place = place(left).cmp(&place(right));
                by_place.then_with(|| left.text().cmp(right.text()))
            });
        }
    }
}

/// What a part stands with. Between two groups a document has an empty line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Group {
    /// The header, the imports and the annotations of the ontology.
    Header,
    /// The axioms about the entity with this IRI.
    Entity(Iri<String>),
    /// The axioms about this anonymous individual.
    Individual(BlankNodeId),
    /// The axioms that are not about one entity or individual.
    General,
}

/// One part in its place in the order.
#[derive(Debug, Clone)]
pub struct OrderedPart {
    pub(crate) part: OntologyPart,
    pub(crate) comments: PartComments,
    pub(crate) group: Group,
    pub(crate) starts_group: bool,
}

impl OrderedPart {
    /// The part, with its sets sorted.
    #[must_use]
    pub const fn part(&self) -> &OntologyPart {
        &self.part
    }

    /// The comments of the part, and of all its copies in the document.
    #[must_use]
    pub const fn comments(&self) -> &PartComments {
        &self.comments
    }

    /// The group that the part stands in.
    #[must_use]
    pub const fn group(&self) -> &Group {
        &self.group
    }

    /// Whether this is the first part of its group.
    #[must_use]
    pub const fn starts_group(&self) -> bool {
        self.starts_group
    }

    /// The part and its comments by value.
    #[must_use]
    pub fn into_parts(self) -> (OntologyPart, PartComments) {
        (self.part, self.comments)
    }
}
