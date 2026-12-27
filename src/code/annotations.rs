//! Annotations.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::OrderingError,
    iri_rfc3987::Iri,
    owl_structural_model::{
        Annotation, AnnotationSubject, AnnotationValue, AxiomAnnotations,
        ReservedAnnotationProperty,
    },
};

impl Encoder {
    /// The property of an annotation. `rdfs:label` comes first, then
    /// `rdfs:comment`, and the others follow by IRI.
    pub(super) fn annotation_property(
        &mut self,
        property: &Iri<String>,
    ) -> Result<(), OrderingError> {
        let first = [
            ReservedAnnotationProperty::Label,
            ReservedAnnotationProperty::Comment,
        ];
        let is_reserved = |it: &ReservedAnnotationProperty| it.as_str() == property.as_str();
        self.tag(match first.iter().position(is_reserved) {
            Some(0) => 1,
            Some(_) => 2,
            None => 3,
        });
        property.encode(self)
    }
}

impl Decoder<'_> {
    pub(super) fn annotation_property(&mut self) -> Result<Iri<String>, Damaged> {
        self.tag()?;
        Code::decode(self)
    }
}

impl Code for Annotation {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.nested(|out| {
            out.annotation_property(self.property())?;
            self.value().encode(out)?;
            self.annotations().encode(out)
        })
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let annotation = Self::new(input.annotation_property()?, Code::decode(input)?);
        Ok(annotation.with_annotations(Code::decode(input)?))
    }
}

impl Code for AxiomAnnotations {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.annotations(self.as_slice())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        input.list().map(Self::new)
    }
}

impl Code for AnnotationValue {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        match self {
            Self::Iri(iri) => {
                out.tag(1);
                iri.encode(out)
            }
            Self::Literal(literal) => {
                out.tag(2);
                literal.encode(out)
            }
            Self::AnonymousIndividual(node) => {
                out.tag(3);
                out.anonymous(node)
            }
        }
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        match input.tag()? {
            1 => Code::decode(input).map(Self::Iri),
            2 => Code::decode(input).map(Self::Literal),
            3 => input.anonymous().map(Self::AnonymousIndividual),
            _ => Err(Damaged),
        }
    }
}

impl Code for AnnotationSubject {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        match self {
            Self::Iri(iri) => iri.encode(out),
            Self::AnonymousIndividual(node) => out.anonymous(node),
        }
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        if input.is_next(Encoder::ANONYMOUS) {
            input.anonymous().map(Self::AnonymousIndividual)
        } else {
            Code::decode(input).map(Self::Iri)
        }
    }
}
