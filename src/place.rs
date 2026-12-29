//! [`Place`]: where a part stands in the order, and the key that puts it there.

use {
    crate::{
        Group, OntologyPart, OrderingError, OrderingLimits, OrderingRules,
        anonymous::Digest,
        code::{Code, Decoder, Encoder, mark_among_classes},
        pair::Pair,
        row::PartKey,
    },
    iri_rfc3987::Iri,
    owl_structural_model::{
        AnnotationSubject, Axiom, BlankNodeId, ClassExpression, Individual,
        ObjectPropertyExpression, SubObjectPropertyExpression,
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
    Individual = 5,
    General = 6,
}

/// What an axiom is about.
enum Subject<'a> {
    Name(&'a Iri<String>),
    Individual(&'a BlankNodeId),
}

impl Subject<'_> {
    /// Write the group of an axiom about this.
    fn write(subject: Option<&Self>, encoder: &mut Encoder) -> Result<(), OrderingError> {
        match subject {
            Some(Subject::Name(iri)) => {
                encoder.tag(Section::Entity as u8);
                iri.encode(encoder)
            }
            Some(Subject::Individual(node)) => {
                encoder.tag(Section::Individual as u8);
                encoder.written(node)
            }
            None => {
                encoder.tag(Section::General as u8);
                Ok(())
            }
        }
    }
}

/// What the place of a part has to do with declarations.
pub(crate) enum Claim {
    Nothing,
    /// The part declares this entity.
    Declares(Digest),
    /// The part goes to the first of these entities that is declared. Until
    /// that is known, its key has the last group.
    First(Pair),
}

/// Gives the parts their keys. The first part of a key is the place.
#[derive(Clone, Copy, Default)]
pub(crate) struct Place(pub(crate) OrderingRules);

impl Place {
    /// The key of `part`, and what it has to do with declarations.
    pub(crate) fn claimed(
        self,
        part: &OntologyPart,
        encoder: &mut Encoder,
    ) -> Result<(PartKey, Claim), OrderingError> {
        let mut claim = Claim::Nothing;
        if self.0.pairs_by_declaration
            && let OntologyPart::Axiom(axiom) = part
        {
            if Self::is_symmetric(axiom) {
                let key = Self::unplaced(part, encoder)?;
                let pair = Self::pair(&key)?;
                return Ok((key, pair.map_or(Claim::Nothing, Claim::First)));
            }
            if let Axiom::Declaration { entity, .. } = &**axiom {
                claim = Claim::Declares(Digest::of_entity(entity, encoder.limits())?);
            }
        }
        Ok((self.key(part, encoder)?, claim))
    }

    /// The key of a pair in the group of its operand with this number. `key`
    /// has the last group.
    pub(crate) fn beside(
        key: &PartKey,
        operand: u8,
        limits: OrderingLimits,
    ) -> Result<PartKey, OrderingError> {
        let pair = Self::pair(key)?.ok_or(OrderingError::DamagedRow)?;
        let mut entities = pair.entities().filter(|(at, _)| *at == operand);
        let (_, entity) = entities.next().ok_or(OrderingError::DamagedRow)?;
        let mut encoder = Encoder::new(limits);
        Subject::write(Some(&Subject::Name(entity.iri())), &mut encoder)?;
        let content = key.as_bytes().get(1..);
        encoder.append(content.ok_or(OrderingError::DamagedRow)?);
        Ok(PartKey::new(encoder.take()))
    }

    /// The entities in the part with this key, if it is a pair.
    fn pair(key: &PartKey) -> Result<Option<Pair>, OrderingError> {
        Ok(match Self::read(key)? {
            (_, OntologyPart::Axiom(axiom)) => Pair::of(&axiom),
            _ => None,
        })
    }

    fn key(self, part: &OntologyPart, encoder: &mut Encoder) -> Result<PartKey, OrderingError> {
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
                Self::group(axiom, &content, encoder)?;
                if self.0.keys_among_classes {
                    encoder.append(mark_among_classes(&content));
                }
                encoder.append(&content);
            }
        }
        Ok(PartKey::new(encoder.take()))
    }

    /// As [`Self::key`], but without the group of an axiom, which takes time to
    /// find.
    pub(crate) fn unplaced(
        part: &OntologyPart,
        encoder: &mut Encoder,
    ) -> Result<PartKey, OrderingError> {
        let OntologyPart::Axiom(axiom) = part else {
            return Self::default().key(part, encoder);
        };
        encoder.tag(Section::General as u8);
        axiom.encode(encoder)?;
        Ok(PartKey::new(encoder.take()))
    }

    /// Write what the part says, without its place.
    pub(crate) fn content(part: &OntologyPart, out: &mut Encoder) -> Result<(), OrderingError> {
        match part {
            OntologyPart::Header(id) => id.encode(out),
            OntologyPart::Import(iri) => iri.encode(out),
            OntologyPart::Annotation(annotation) => {
                // No axiom begins with this.
                out.tag(0);
                annotation.encode(out)
            }
            OntologyPart::Axiom(axiom) => axiom.encode(out),
        }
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
            tag if tag == Section::Individual as u8 => {
                let subject = input.anonymous()?;
                (Group::Individual(subject), axiom(&mut input)?)
            }
            tag if tag == Section::General as u8 => (Group::General, axiom(&mut input)?),
            _ => return Err(OrderingError::DamagedRow),
        };
        input.end()?;
        Ok(read)
    }

    /// Write the group of an axiom, which is encoded as `content`.
    fn group(axiom: &Axiom, content: &[u8], encoder: &mut Encoder) -> Result<(), OrderingError> {
        if !Self::is_symmetric(axiom) && !encoder.renames() {
            return Subject::write(Self::subject(axiom).as_ref(), encoder);
        }
        // The encoded axiom has its operands sorted and without repetitions,
        // and its individuals under their new names.
        let sorted = Axiom::decode(&mut Decoder::new(content))?;
        Subject::write(Self::subject(&sorted).as_ref(), encoder)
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
    fn first<T>(operands: &[T]) -> Option<&T> {
        match operands {
            [first, _] => Some(first),
            _ => None,
        }
    }

    fn subject(axiom: &Axiom) -> Option<Subject<'_>> {
        match axiom {
            Axiom::Declaration { entity, .. } => Some(Subject::Name(entity.iri())),
            Axiom::SubClassOf { sub_class, .. } => Self::class(sub_class),
            Axiom::DisjointUnion { class, .. } => Some(Subject::Name(class)),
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
            | Axiom::SubAnnotationPropertyOf { sub_property, .. } => {
                Some(Subject::Name(sub_property))
            }
            Axiom::DataPropertyDomain { property, .. }
            | Axiom::DataPropertyRange { property, .. }
            | Axiom::FunctionalDataProperty { property, .. }
            | Axiom::AnnotationPropertyDomain { property, .. }
            | Axiom::AnnotationPropertyRange { property, .. } => Some(Subject::Name(property)),
            Axiom::DatatypeDefinition { datatype, .. } => Some(Subject::Name(datatype)),
            Axiom::ClassAssertion { individual, .. } => Some(Self::individual(individual)),
            Axiom::ObjectPropertyAssertion { source, .. }
            | Axiom::NegativeObjectPropertyAssertion { source, .. }
            | Axiom::DataPropertyAssertion { source, .. }
            | Axiom::NegativeDataPropertyAssertion { source, .. } => Some(Self::individual(source)),
            Axiom::AnnotationAssertion { subject, .. } => match subject {
                AnnotationSubject::Iri(iri) => Some(Subject::Name(iri)),
                AnnotationSubject::AnonymousIndividual(node) => Some(Subject::Individual(node)),
            },
            Axiom::EquivalentClasses { classes, .. } | Axiom::DisjointClasses { classes, .. } => {
                Self::first(classes).and_then(Self::class)
            }
            Axiom::EquivalentObjectProperties { properties, .. }
            | Axiom::DisjointObjectProperties { properties, .. } => {
                Self::first(properties).and_then(Self::property)
            }
            Axiom::InverseObjectProperties { properties, .. } => {
                Self::first(properties.as_slice()).and_then(Self::property)
            }
            Axiom::EquivalentDataProperties { properties, .. }
            | Axiom::DisjointDataProperties { properties, .. } => {
                Self::first(properties).map(Subject::Name)
            }
            Axiom::SameIndividual { individuals, .. }
            | Axiom::DifferentIndividuals { individuals, .. } => {
                Self::first(individuals).map(Self::individual)
            }
        }
    }

    const fn class(class: &ClassExpression) -> Option<Subject<'_>> {
        match class {
            ClassExpression::Named(iri) => Some(Subject::Name(iri)),
            _ => None,
        }
    }

    const fn property(property: &ObjectPropertyExpression) -> Option<Subject<'_>> {
        match property {
            ObjectPropertyExpression::Named(iri) => Some(Subject::Name(iri)),
            ObjectPropertyExpression::InverseOf(_) => None,
        }
    }

    const fn individual(individual: &Individual) -> Subject<'_> {
        match individual {
            Individual::Named(iri) => Subject::Name(iri),
            Individual::Anonymous(node) => Subject::Individual(node),
        }
    }
}
