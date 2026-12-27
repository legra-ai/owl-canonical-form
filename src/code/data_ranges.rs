//! Data ranges.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::OrderingError,
    owl_structural_model::{DataArity, DataRange, FacetRestriction, UnaryDataRange},
};

impl Code for DataRange {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.nested(|out| match self {
            Self::Datatype(datatype) => out.form(1, |out| datatype.encode(out)),
            Self::NaryDatatype { datatype, arity } => out.form(2, |out| {
                datatype.encode(out)?;
                arity.encode(out)
            }),
            Self::DataIntersectionOf(operands) => out.form(3, |out| operands.encode(out)),
            Self::DataUnionOf(operands) => out.form(4, |out| operands.encode(out)),
            Self::DataComplementOf(operand) => out.form(5, |out| operand.encode(out)),
            Self::DataOneOf(literals) => out.form(6, |out| literals.encode(out)),
            Self::DatatypeRestriction {
                datatype,
                restrictions,
            } => out.form(7, |out| {
                datatype.encode(out)?;
                restrictions.encode(out)
            }),
        })
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        match input.tag()? {
            1 => input.form(|input| Code::decode(input).map(Self::Datatype)),
            2 => input.form(|input| {
                Ok(Self::NaryDatatype {
                    datatype: Code::decode(input)?,
                    arity: Code::decode(input)?,
                })
            }),
            3 => input.form(|input| Code::decode(input).map(Self::DataIntersectionOf)),
            4 => input.form(|input| Code::decode(input).map(Self::DataUnionOf)),
            5 => input.form(|input| Code::decode(input).map(Self::DataComplementOf)),
            6 => input.form(|input| Code::decode(input).map(Self::DataOneOf)),
            7 => input.form(|input| {
                Ok(Self::DatatypeRestriction {
                    datatype: Code::decode(input)?,
                    restrictions: Code::decode(input)?,
                })
            }),
            _ => Err(Damaged),
        }
    }
}

impl Code for DataArity {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.number(self.get() as u64);
        Ok(())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let arity = usize::try_from(input.number()?).map_err(|_| Damaged)?;
        Self::try_new(arity).map_err(|_| Damaged)
    }
}

impl Code for UnaryDataRange {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        self.as_data_range().encode(out)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Self::try_new(Code::decode(input)?).map_err(|_| Damaged)
    }
}

impl Code for FacetRestriction {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        self.facet().encode(out)?;
        self.value().encode(out)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Ok(Self::new(Code::decode(input)?, Code::decode(input)?))
    }
}
