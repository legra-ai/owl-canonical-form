//! [`Pair`]: what a symmetric axiom with two operands is about.

use owl_structural_model::{Axiom, ClassExpression, Entity, Individual, ObjectPropertyExpression};

/// The entities that the two operands of a symmetric axiom name, if they do.
pub(crate) struct Pair([Option<Entity>; 2]);

impl Pair {
    /// `axiom` has its operands sorted. A single one is there twice.
    pub(crate) fn of(axiom: &Axiom) -> Option<Self> {
        match axiom {
            Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
                Self::new(classes, |class| match class {
                    ClassExpression::Named(iri) => Some(Entity::class(iri.clone())),
                    _ => None,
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
            | Axiom::DisjointDataProperties { properties, .. } => {
                Self::new(properties, |iri| Some(Entity::data_property(iri.clone())))
            }
            Axiom::SameIndividual { individuals, .. }
            | Axiom::DifferentIndividuals { individuals, .. } => {
                Self::new(individuals, |individual| match individual {
                    Individual::Named(iri) => Some(Entity::named_individual(iri.clone())),
                    Individual::Anonymous(_) => None,
                })
            }
            _ => None,
        }
    }

    fn new<T>(operands: &[T], entity: impl Fn(&T) -> Option<Entity>) -> Option<Self> {
        match operands {
            [first, second] => Some(Self([entity(first), entity(second)])),
            _ => None,
        }
    }

    fn object_property(property: &ObjectPropertyExpression) -> Option<Entity> {
        match property {
            ObjectPropertyExpression::Named(iri) => Some(Entity::object_property(iri.clone())),
            ObjectPropertyExpression::InverseOf(_) => None,
        }
    }

    /// The entities, each with the number of its operand.
    pub(crate) fn entities(&self) -> impl Iterator<Item = (u8, &Entity)> {
        (0..)
            .zip(&self.0)
            .filter_map(|(at, entity)| Some((at, entity.as_ref()?)))
    }
}
