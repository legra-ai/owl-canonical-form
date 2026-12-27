//! Sets, pairs and lists of operands.

use {
    super::{Code, Damaged, Decoder, Encoder},
    crate::OrderingError,
    owl_structural_model::{OperandList, OperandSet, UnorderedPair},
};

impl<T: Code + Clone, const MIN: usize> Code for OperandSet<T, MIN> {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.set(self, MIN)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Self::try_new(input.set(MIN)?).map_err(|_| Damaged)
    }
}

impl<T: Code + Clone> Code for UnorderedPair<T> {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.set(self.as_slice(), 2)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        let pair = <[T; 2]>::try_from(input.set(2)?).map_err(|_| Damaged)?;
        let [first, second] = pair;
        Ok(Self::new(first, second))
    }
}

impl<T: Code, const MIN: usize> Code for OperandList<T, MIN> {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        out.list(self)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        Self::try_new(input.list()?).map_err(|_| Damaged)
    }
}
