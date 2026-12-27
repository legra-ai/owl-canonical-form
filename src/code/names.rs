//! Names and literals.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::OrderingError,
    iri_rfc3987::Iri,
    owl_structural_model::{Entity, EntityKind, Individual, OntologyId, OwlLiteral},
    rdf_structural_model::{BaseDirection, LanguageTag, LiteralFacets},
};

impl Code for Iri<String> {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.text(self.as_str())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Self::parse_owned(input.text()?).map_err(|_| Damaged)
    }
}

impl Code for OntologyId {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        let names = [self.ontology_iri(), self.version_iri()];
        for name in names.into_iter().flatten() {
            out.tag(Encoder::MEMBER);
            name.encode(out)?;
        }
        out.tag(Encoder::END);
        Ok(())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let mut names = input.list()?.into_iter();
        let id = Self::try_new(names.next(), names.next());
        id.map_err(|_| Damaged)
    }
}

/// An entity sorts by its kind first, in the order of the OWL specification.
impl Code for Entity {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.tag(match self.kind() {
            EntityKind::Class => 1,
            EntityKind::Datatype => 2,
            EntityKind::ObjectProperty => 3,
            EntityKind::DataProperty => 4,
            EntityKind::AnnotationProperty => 5,
            EntityKind::NamedIndividual => 6,
        });
        self.iri().encode(out)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let kind = match input.tag()? {
            1 => EntityKind::Class,
            2 => EntityKind::Datatype,
            3 => EntityKind::ObjectProperty,
            4 => EntityKind::DataProperty,
            5 => EntityKind::AnnotationProperty,
            6 => EntityKind::NamedIndividual,
            _ => return Err(Damaged),
        };
        Ok(Self::new(kind, Code::decode(input)?))
    }
}

impl Code for Individual {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        match self {
            Self::Named(iri) => iri.encode(out),
            Self::Anonymous(individual) => Err(OrderingError::AnonymousIndividual {
                individual: Box::new(individual.clone()),
            }),
        }
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Code::decode(input).map(Self::Named)
    }
}

/// A literal sorts by its text, its language and its datatype. The letter case
/// of a language makes a difference only if the rest is the same.
impl Code for OwlLiteral {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.text(self.lexical())?;
        let (tag, language) = match self.metadata().facets() {
            LiteralFacets::None => {
                out.tag(1);
                return self.metadata().datatype().encode(out);
            }
            LiteralFacets::Language(language) => (2, language),
            LiteralFacets::Directional {
                language,
                direction,
            } => match direction {
                BaseDirection::Ltr => (3, language),
                BaseDirection::Rtl => (4, language),
            },
        };
        // A language comes before its direction.
        out.tag(2);
        out.text(&language.as_str().to_ascii_lowercase())?;
        out.tag(tag);
        out.text(language.as_str())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let text = input.text()?;
        if input.tag()? == 1 {
            let datatype = Code::decode(input)?;
            return Self::typed(text, datatype).map_err(|_| Damaged);
        }
        input.text()?;
        let direction = match input.tag()? {
            2 => None,
            3 => Some(BaseDirection::Ltr),
            4 => Some(BaseDirection::Rtl),
            _ => return Err(Damaged),
        };
        let language = LanguageTag::try_new(input.text()?).map_err(|_| Damaged)?;
        Ok(match direction {
            None => Self::language_tagged(text, language),
            Some(direction) => Self::directional(text, language, direction),
        })
    }
}
