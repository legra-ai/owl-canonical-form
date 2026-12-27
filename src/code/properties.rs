//! Property expressions, property chains and keys.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::OrderingError,
    owl_structural_model::{
        KeyProperties, ObjectPropertyChain, ObjectPropertyExpression, SubObjectPropertyExpression,
    },
};

impl Code for ObjectPropertyExpression {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        let (tag, iri) = match self {
            Self::Named(iri) => (1, iri),
            Self::InverseOf(iri) => (2, iri),
        };
        out.tag(tag);
        iri.encode(out)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        match input.tag()? {
            1 => Code::decode(input).map(Self::Named),
            2 => Code::decode(input).map(Self::InverseOf),
            _ => Err(Damaged),
        }
    }
}

impl Code for SubObjectPropertyExpression {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        match self {
            Self::Property(property) => {
                out.tag(1);
                property.encode(out)
            }
            Self::Chain(chain) => {
                out.tag(2);
                out.list(chain.as_slice())
            }
        }
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        match input.tag()? {
            1 => Code::decode(input).map(Self::Property),
            2 => ObjectPropertyChain::try_new(input.list()?)
                .map(Self::Chain)
                .map_err(|_| Damaged),
            _ => Err(Damaged),
        }
    }
}

impl Code for KeyProperties {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.set(self.object_properties(), 0)?;
        out.set(self.data_properties(), 0)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let properties = Self::try_new(input.set(0)?, input.set(0)?);
        properties.map_err(|_| Damaged)
    }
}
