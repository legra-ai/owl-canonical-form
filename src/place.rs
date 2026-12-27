//! [`Place`]: where a part stands in the order, and the key that puts it there.

use {
    crate::{
        Group, OntologyPart, OrderingError,
        code::{Code, Decoder, Encoder},
        row::PartKey,
    },
    iri_rfc3987::Iri,
    owl_structural_model::{
        AnnotationSubject, Axiom, ClassExpression, Individual, ObjectPropertyExpression,
        SubObjectPropertyExpression,
    },
};

/// The sections of an ontology, in their order.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Section {
    Header = 1,
    Import = 2,
    Annotation = 3,
    Entity = 4,
    General = 5,
}

/// The first part of a key.
pub(crate) struct Place;

impl Place {
    pub(crate) fn key(
        part: &OntologyPart,
        encoder: &mut Encoder,
    ) -> Result<PartKey, OrderingError> {
        match part {
            OntologyPart::Header(id) => {
                encoder.tag(Section::Header as u8);
                id.encode(encoder)?;
            }
            OntologyPart::Import(iri) => {
                encoder.tag(Section::Import as u8);
                iri.encode(encoder)?;
            }
            OntologyPart::Annotation(annotation) => {
                encoder.tag(Section::Annotation as u8);
                annotation.encode(encoder)?;
            }
            OntologyPart::Axiom(axiom) => {
                axiom.encode(encoder)?;
                let content = encoder.take();
                match Self::subject(axiom, &content)? {
                    Some(subject) => {
                        encoder.tag(Section::Entity as u8);
                        subject.encode(encoder)?;
                    }
                    None => encoder.tag(Section::General as u8),
                }
                encoder.append(&content);
            }
        }
        Ok(PartKey::new(encoder.take()))
    }

    pub(crate) fn read(key: &PartKey) -> Result<(Group, OntologyPart), OrderingError> {
        let mut input = Decoder::new(key.as_bytes());
        let axiom = |input: &mut Decoder<'_>| Code::decode(input).map(OntologyPart::Axiom);
        let read = match input.tag()? {
            tag if tag == Section::Header as u8 => {
                let id = Code::decode(&mut input)?;
                (Group::Header, OntologyPart::Header(id))
            }
            tag if tag == Section::Import as u8 => {
                let iri = Code::decode(&mut input)?;
                (Group::Header, OntologyPart::Import(iri))
            }
            tag if tag == Section::Annotation as u8 => {
                let annotation = Code::decode(&mut input)?;
                (Group::Header, OntologyPart::Annotation(annotation))
            }
            tag if tag == Section::Entity as u8 => {
                let subject = Code::decode(&mut input)?;
                (Group::Entity(subject), axiom(&mut input)?)
            }
            tag if tag == Section::General as u8 => (Group::General, axiom(&mut input)?),
            _ => return Err(OrderingError::DamagedRow),
        };
        input.end()?;
        Ok(read)
    }

    /// The entity that the axiom is about.
    fn subject(axiom: &Axiom, content: &[u8]) -> Result<Option<Iri<String>>, OrderingError> {
        if !Self::is_symmetric(axiom) {
            return Ok(Self::named_subject(axiom).cloned());
        }
        // The encoded axiom has its operands sorted and without repetitions.
        let sorted = Axiom::decode(&mut Decoder::new(content))?;
        Ok(Self::named_subject(&sorted).cloned())
    }

    const fn is_symmetric(axiom: &Axiom) -> bool {
        matches!(
            axiom,
            Axiom::EquivalentClasses { .. }
                | Axiom::DisjointClasses { .. }
                | Axiom::EquivalentObjectProperties { .. }
                | Axiom::DisjointObjectProperties { .. }
                | Axiom::InverseObjectProperties { .. }
                | Axiom::EquivalentDataProperties { .. }
                | Axiom::DisjointDataProperties { .. }
                | Axiom::SameIndividual { .. }
                | Axiom::DifferentIndividuals { .. }
        )
    }

    /// The first operand of a symmetric axiom that has two. Names are before
    /// expressions, so if one of them has a name, the first has.
    fn pair<T>(operands: &[T]) -> Option<&T> {
        match operands {
            [first, _] => Some(first),
            _ => None,
        }
    }

    fn named_subject(axiom: &Axiom) -> Option<&Iri<String>> {
        match axiom {
            Axiom::Declaration { entity, .. } => Some(entity.iri()),
            Axiom::SubClassOf { sub_class, .. } => Self::class(sub_class),
            Axiom::DisjointUnion { class, .. } => Some(class),
            Axiom::HasKey { class, .. } => Self::class(class),
            Axiom::SubObjectPropertyOf {
                sub_property,
                super_property,
                ..
            } => match sub_property {
                SubObjectPropertyExpression::Property(property) => Self::property(property),
                SubObjectPropertyExpression::Chain(_) => Self::property(super_property),
            },
            Axiom::FunctionalObjectProperty { property, .. }
            | Axiom::InverseFunctionalObjectProperty { property, .. }
            | Axiom::ReflexiveObjectProperty { property, .. }
            | Axiom::IrreflexiveObjectProperty { property, .. }
            | Axiom::SymmetricObjectProperty { property, .. }
            | Axiom::AsymmetricObjectProperty { property, .. }
            | Axiom::TransitiveObjectProperty { property, .. }
            | Axiom::ObjectPropertyDomain { property, .. }
            | Axiom::ObjectPropertyRange { property, .. } => Self::property(property),
            Axiom::SubDataPropertyOf { sub_property, .. }
            | Axiom::SubAnnotationPropertyOf { sub_property, .. } => Some(sub_property),
            Axiom::DataPropertyDomain { property, .. }
            | Axiom::DataPropertyRange { property, .. }
            | Axiom::FunctionalDataProperty { property, .. }
            | Axiom::AnnotationPropertyDomain { property, .. }
            | Axiom::AnnotationPropertyRange { property, .. } => Some(property),
            Axiom::DatatypeDefinition { datatype, .. } => Some(datatype),
            Axiom::ClassAssertion { individual, .. } => Self::individual(individual),
            Axiom::ObjectPropertyAssertion { source, .. }
            | Axiom::NegativeObjectPropertyAssertion { source, .. }
            | Axiom::DataPropertyAssertion { source, .. }
            | Axiom::NegativeDataPropertyAssertion { source, .. } => Self::individual(source),
            Axiom::AnnotationAssertion { subject, .. } => match subject {
                AnnotationSubject::Iri(iri) => Some(iri),
                AnnotationSubject::AnonymousIndividual(_) => None,
            },
            Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
                Self::pair(classes).and_then(Self::class)
            }
            Axiom::EquivalentObjectProperties { properties, .. }
            | Axiom::DisjointObjectProperties { properties, .. } => {
                Self::pair(properties).and_then(Self::property)
            }
            Axiom::InverseObjectProperties { properties, .. } => {
                Self::pair(properties.as_slice()).and_then(Self::property)
            }
            Axiom::EquivalentDataProperties { properties, .. }
            | Axiom::DisjointDataProperties { properties, .. } => Self::pair(properties),
            Axiom::SameIndividual { individuals, .. }
            | Axiom::DifferentIndividuals { individuals, .. } => {
                Self::pair(individuals).and_then(Self::individual)
            }
        }
    }

    const fn class(class: &ClassExpression) -> Option<&Iri<String>> {
        match class {
            ClassExpression::Named(iri) => Some(iri),
            _ => None,
        }
    }

    const fn property(property: &ObjectPropertyExpression) -> Option<&Iri<String>> {
        match property {
            ObjectPropertyExpression::Named(iri) => Some(iri),
            ObjectPropertyExpression::InverseOf(_) => None,
        }
    }

    const fn individual(individual: &Individual) -> Option<&Iri<String>> {
        match individual {
            Individual::Named(iri) => Some(iri),
            Individual::Anonymous(_) => None,
        }
    }
}
