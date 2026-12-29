//! Class expressions.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::{
        OrderingError,
        iris::{Iris, LastOperand, Walk},
    },
    owl_structural_model::{Cardinality, ClassExpression},
};

/// Gives each form of a class expression its place in the order, and the
/// order of its operands.
macro_rules! class_code {
    (
        $($tag:literal $form:ident,)*
        ;
        $($place:literal $restriction:ident { $($operand:ident),* },)*
    ) => {
        impl Code for ClassExpression {
            fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
                out.nested(|out| match self {
                    $(Self::$form(operands) => out.form($tag, |out| operands.encode(out)),)*
                    $(Self::$restriction { $($operand),* } => out.form($place, |out| {
                        $($operand.encode(out)?;)*
                        Ok(())
                    }),)*
                })
            }

            fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
                match input.tag()? {
                    $($tag => input.form(|input| Code::decode(input).map(Self::$form)),)*
                    $($place => input.form(|input| Ok(Self::$restriction {
                        $($operand: Code::decode(input)?),*
                    })),)*
                    _ => Err(Damaged),
                }
            }
        }

        impl Iris for ClassExpression {
            fn visit<'a>(&'a self, walk: &mut Walk<'_, 'a>) -> Result<(), OrderingError> {
                walk.nested(|walk| match self {
                    Self::ObjectMinCardinality { property, filler, .. }
                    | Self::ObjectMaxCardinality { property, filler, .. }
                    | Self::ObjectExactCardinality { property, filler, .. }
                        if filler.implied().is_some() =>
                    {
                        property.visit(walk)?;
                        walk.implied(filler.as_ref());
                        Ok(())
                    }
                    Self::DataMinCardinality { property, range, .. }
                    | Self::DataMaxCardinality { property, range, .. }
                    | Self::DataExactCardinality { property, range, .. }
                        if range.as_data_range().implied().is_some() =>
                    {
                        property.visit(walk)?;
                        walk.implied(range.as_data_range());
                        Ok(())
                    }
                    $(Self::$form(operands) => operands.visit(walk),)*
                    $(Self::$restriction { $($operand),* } => {
                        $($operand.visit(walk)?;)*
                        Ok(())
                    })*
                })
            }
        }
    };
}

class_code! {
    1 Named,
    2 ObjectIntersectionOf,
    3 ObjectUnionOf,
    4 ObjectComplementOf,
    5 ObjectOneOf,
    ;
    6 ObjectSomeValuesFrom { property, filler },
    7 ObjectAllValuesFrom { property, filler },
    8 ObjectHasValue { property, individual },
    9 ObjectHasSelf { property },
    10 ObjectMinCardinality { cardinality, property, filler },
    11 ObjectMaxCardinality { cardinality, property, filler },
    12 ObjectExactCardinality { cardinality, property, filler },
    13 DataSomeValuesFrom { properties, range },
    14 DataAllValuesFrom { properties, range },
    15 DataHasValue { property, value },
    16 DataMinCardinality { cardinality, property, range },
    17 DataMaxCardinality { cardinality, property, range },
    18 DataExactCardinality { cardinality, property, range },
}

/// A cardinality has no leading zeros, so the longer one is the larger one.
impl Code for Cardinality {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.number(self.as_str().len() as u64);
        out.text(self.as_str())
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        input.number()?;
        Self::try_new(input.text()?).map_err(|_| Damaged)
    }
}
