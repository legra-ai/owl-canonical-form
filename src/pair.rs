//! [`Pair`]: what a symmetric axiom with two operands is about.

use {
    crate::OntologyPart,
    owl_structural_model::{
        Axiom, BlankNodeId, ClassExpression, Entity, Individual, ObjectPropertyExpression,
    },
};

/// What one operand names.
#[derive(PartialEq, Eq)]
enum Operand {
    Entity(Entity),
    Anonymous(BlankNodeId),
    Expression,
}

/// The two operands of a symmetric axiom.
pub(crate) struct Pair([Operand; 2]);

impl Pair {
    /// `axiom` has its operands sorted. A single one is there twice.
    pub(crate) fn of(axiom: &Axiom) -> Option<Self> {
        match axiom {
            Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
                Self::new(classes, |class| match class {
                    ClassExpression::Named(iri) => Operand::Entity(Entity::class(iri.clone())),
                    _ => Operand::Expression,
                })
            }
            Axiom::EquivalentObjectProperties { properties, .. }
            | Axiom::DisjointObjectProperties { properties, .. } => {
                Self::new(properties, Self::object_property)
            }
            Axiom::InverseObjectProperties { properties, .. } => {
                Self::new(properties.as_slice(), Self::object_property)
            }
            Axiom::EquivalentDataProperties { properties, .. }
            | Axiom::DisjointDataProperties { properties, .. } => Self::new(properties, |iri| {
                Operand::Entity(Entity::data_property(iri.clone()))
            }),
            Axiom::SameIndividual { individuals, .. }
            | Axiom::DifferentIndividuals { individuals, .. } => {
                Self::new(individuals, |individual| match individual {
                    Individual::Named(iri) => {
                        Operand::Entity(Entity::named_individual(iri.clone()))
                    }
                    Individual::Anonymous(node) => Operand::Anonymous(node.clone()),
                })
            }
            _ => None,
        }
    }

    fn new<T>(operands: &[T], operand: impl Fn(&T) -> Operand) -> Option<Self> {
        match operands {
            [first, second] => Some(Self([operand(first), operand(second)])),
            _ => None,
        }
    }

    fn object_property(property: &ObjectPropertyExpression) -> Operand {
        match property {
            ObjectPropertyExpression::Named(iri) => {
                Operand::Entity(Entity::object_property(iri.clone()))
            }
            ObjectPropertyExpression::InverseOf(_) => Operand::Expression,
        }
    }

    /// The entities, each with the number of its operand.
    pub(crate) fn entities(&self) -> impl Iterator<Item = (u8, &Entity)> {
        (0..)
            .zip(&self.0)
            .filter_map(|(at, operand)| match operand {
                Operand::Entity(entity) => Some((at, entity)),
                Operand::Anonymous(_) | Operand::Expression => None,
            })
    }

    /// Whether a syntax with frames has a frame for both operands of `part`,
    /// and so can have the axiom twice.
    pub(crate) fn is_repeated_in_frames(part: &OntologyPart) -> bool {
        let OntologyPart::Axiom(axiom) = part else {
            return false;
        };
        Self::of(axiom).is_some_and(|Self([first, second])| {
            first != second && first != Operand::Expression && second != Operand::Expression
        })
    }
}
