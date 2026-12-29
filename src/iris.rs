//! [`Iris`]: the IRIs in a part, without what is around them.

use {
    crate::{Budget, OntologyPart, OrderingError, OrderingLimits},
    iri_rfc3987::Iri,
    owl_structural_model::{
        Annotation, AnnotationSubject, AnnotationValue, AxiomAnnotations, BuiltInEntity,
        Cardinality, ClassExpression, DataRange, Entity, FacetRestriction, Individual,
        KeyProperties, ObjectPropertyExpression, OntologyId, OperandList, OperandSet, OwlLiteral,
        SubObjectPropertyExpression, UnaryDataRange, UnorderedPair, VocabularyTerm,
    },
    rdf_structural_model::LiteralFacets,
};

/// What an IRI is for, in the part that has it.
///
/// New roles can come. An IRI with a role that you do not know is best treated
/// as a [`Term`](Self::Term).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IriRole {
    /// The address of an ontology: of this one, of its version, or of one that
    /// it imports.
    Address,
    /// The name of a class, property, datatype or individual.
    Term,
    /// The datatype of a literal. Some syntaxes always write it in full, or
    /// have a short form without it.
    LiteralDatatype,
    /// The name of a facet. Some syntaxes always write it in full, or have a
    /// word or sign for it.
    Facet,
    /// The `owl:Thing` or `rdfs:Literal` at the end of a cardinality, as in
    /// `ObjectMinCardinality(1 ex:p owl:Thing)`. It says the same as no last
    /// operand, so a syntax can leave it out. The ontology does not tell
    /// whether its document had one.
    ImpliedOperand,
    /// What an annotation assertion is about. That can be anything with an
    /// IRI, but most often it is a term.
    Subject,
    /// The value of an annotation, such as a link to a web page.
    Value,
}

/// Goes through a part.
pub(crate) struct Walk<'s, 'a> {
    see: &'s mut dyn FnMut(IriRole, &'a Iri<String>),
    depth: usize,
    limit: usize,
}

impl<'s, 'a> Walk<'s, 'a> {
    pub(crate) fn new(
        limits: OrderingLimits,
        see: &'s mut dyn FnMut(IriRole, &'a Iri<String>),
    ) -> Self {
        let limit = limits.depth;
        Self {
            see,
            depth: 0,
            limit,
        }
    }

    /// One level deeper in an expression or an annotation.
    pub(crate) fn nested(
        &mut self,
        visit: impl FnOnce(&mut Self) -> Result<(), OrderingError>,
    ) -> Result<(), OrderingError> {
        let limit = self.limit;
        if self.depth == limit {
            return Err(OrderingError::Budget(Budget::Depth { limit }));
        }
        self.depth += 1;
        let visited = visit(self);
        self.depth -= 1;
        visited
    }

    /// The operand at the end of a cardinality, if it stands for everything.
    pub(crate) fn implied(&mut self, operand: &'a impl LastOperand) {
        if let Some(iri) = operand.implied() {
            (self.see)(IriRole::ImpliedOperand, iri);
        }
    }
}

/// A value with IRIs. The axioms and the class expressions are beside their
/// codes, which have the same list of forms.
pub(crate) trait Iris {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError>;
}

impl Iris for OntologyPart {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self {
            Self::Header(id) => id.visit(walk),
            Self::Import(iri) => {
                (walk.see)(IriRole::Address, iri);
                Ok(())
            }
            Self::Annotation(annotation) => annotation.visit(walk),
            Self::Axiom(axiom) => axiom.visit(walk),
        }
    }
}

impl Iris for OntologyId {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        for iri in [self.ontology_iri(), self.version_iri()]
            .into_iter()
            .flatten()
        {
            (walk.see)(IriRole::Address, iri);
        }
        Ok(())
    }
}

impl Iris for Iri<String> {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        (walk.see)(IriRole::Term, self);
        Ok(())
    }
}

impl<T: Iris> Iris for Box<T> {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        T::visit(self, walk)
    }
}

impl<T: Iris> Iris for [T] {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.iter().try_for_each(|item| item.visit(walk))
    }
}

impl<T: Iris, const MIN: usize> Iris for OperandSet<T, MIN> {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.as_slice().visit(walk)
    }
}

impl<T: Iris, const MIN: usize> Iris for OperandList<T, MIN> {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.as_slice().visit(walk)
    }
}

impl<T: Iris> Iris for UnorderedPair<T> {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.as_slice().visit(walk)
    }
}

impl Iris for Entity {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.iri().visit(walk)
    }
}

impl Iris for Individual {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self {
            Self::Named(iri) => iri.visit(walk),
            Self::Anonymous(_) => Ok(()),
        }
    }
}

impl Iris for ObjectPropertyExpression {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self {
            Self::Named(iri) | Self::InverseOf(iri) => iri.visit(walk),
        }
    }
}

impl Iris for SubObjectPropertyExpression {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self {
            Self::Property(property) => property.visit(walk),
            Self::Chain(chain) => chain.as_slice().visit(walk),
        }
    }
}

impl Iris for KeyProperties {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.object_properties().visit(walk)?;
        self.data_properties().visit(walk)
    }
}

/// What can end a cardinality.
pub(crate) trait LastOperand {
    /// Its IRI, if it stands for everything, as a missing operand does.
    fn implied(&self) -> Option<&Iri<String>>;
}

impl LastOperand for ClassExpression {
    fn implied(&self) -> Option<&Iri<String>> {
        match self {
            Self::Named(iri) if BuiltInEntity::Thing.names(iri) => Some(iri),
            _ => None,
        }
    }
}

impl LastOperand for DataRange {
    fn implied(&self) -> Option<&Iri<String>> {
        match self {
            Self::Datatype(iri) if BuiltInEntity::Literal.names(iri) => Some(iri),
            _ => None,
        }
    }
}

impl Iris for Cardinality {
    fn visit<'a>(&'a self, _: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        Ok(())
    }
}

/// The datatype of a text with a language says nothing that the language does
/// not say, and no syntax writes it.
impl Iris for OwlLiteral {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self.metadata().facets() {
            LiteralFacets::None => {
                (walk.see)(IriRole::LiteralDatatype, self.metadata().datatype());
            }
            LiteralFacets::Language(_) | LiteralFacets::Directional { .. } => {}
        }
        Ok(())
    }
}

impl Iris for DataRange {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        walk.nested(|walk| match self {
            Self::Datatype(datatype) | Self::NaryDatatype { datatype, .. } => datatype.visit(walk),
            Self::DataIntersectionOf(operands) | Self::DataUnionOf(operands) => {
                operands.visit(walk)
            }
            Self::DataComplementOf(operand) => operand.visit(walk),
            Self::DataOneOf(literals) => literals.visit(walk),
            Self::DatatypeRestriction {
                datatype,
                restrictions,
            } => {
                datatype.visit(walk)?;
                restrictions.visit(walk)
            }
        })
    }
}

impl Iris for UnaryDataRange {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.as_data_range().visit(walk)
    }
}

impl Iris for FacetRestriction {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        (walk.see)(IriRole::Facet, self.facet());
        self.value().visit(walk)
    }
}

impl Iris for Annotation {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        walk.nested(|walk| {
            self.property().visit(walk)?;
            self.value().visit(walk)?;
            self.annotations().visit(walk)
        })
    }
}

impl Iris for AxiomAnnotations {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        self.as_slice().visit(walk)
    }
}

impl Iris for AnnotationValue {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        match self {
            Self::Iri(iri) => (walk.see)(IriRole::Value, iri),
            Self::Literal(literal) => literal.visit(walk)?,
            Self::AnonymousIndividual(_) => {}
        }
        Ok(())
    }
}

impl Iris for AnnotationSubject {
    fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
        if let Self::Iri(iri) = self {
            (walk.see)(IriRole::Subject, iri);
        }
        Ok(())
    }
}
