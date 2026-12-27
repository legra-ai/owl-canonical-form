//! [`Decoder`]: reads the bytes of a key.

use {
    super::{Code, Encoder},
    crate::OrderingError,
};

/// The bytes are not those of a key. This is much smaller than an
/// [`OrderingError`], which every level of an expression would have room for.
#[derive(Debug)]
pub(crate) struct Damaged;

impl From<Damaged> for OrderingError {
    fn from(Damaged: Damaged) -> Self {
        Self::DamagedRow
    }
}

/// The bytes that were not read yet.
pub(crate) struct Decoder<'a>(&'a [u8]);

impl<'a> Decoder<'a> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// Read one form of an expression in a stack frame of its own. Without
    /// optimisation, a function has room for what every arm of a `match`
    /// makes, at each level of the expression.
    #[inline(never)]
    pub(super) fn form<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, Damaged>,
    ) -> Result<T, Damaged> {
        read(self)
    }

    /// Nothing may be left.
    pub(crate) const fn end(&self) -> Result<(), Damaged> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Damaged)
        }
    }

    pub(crate) fn tag(&mut self) -> Result<u8, Damaged> {
        let (tag, rest) = self.0.split_first().ok_or(Damaged)?;
        self.0 = rest;
        Ok(*tag)
    }

    pub(super) fn is_next(&self, tag: u8) -> bool {
        self.0.first() == Some(&tag)
    }

    pub(super) fn number(&mut self) -> Result<u64, Damaged> {
        let (number, rest) = self.0.split_first_chunk().ok_or(Damaged)?;
        self.0 = rest;
        Ok(u64::from_be_bytes(*number))
    }

    pub(super) fn text(&mut self) -> Result<String, Damaged> {
        // bounded: by the byte limit of one part.
        let mut text = Vec::new();
        loop {
            let zero = self.0.iter().position(|byte| *byte == 0);
            let (piece, rest) = self.0.split_at(zero.ok_or(Damaged)?);
            let (mark, rest) = rest.split_first_chunk::<2>().ok_or(Damaged)?;
            self.0 = rest;
            text.extend_from_slice(piece);
            match *mark {
                Encoder::TEXT_END => break,
                Encoder::NUL => text.push(0),
                _ => return Err(Damaged),
            }
        }
        String::from_utf8(text).map_err(|_| Damaged)
    }

    pub(super) fn list<T: Code>(&mut self) -> Result<Vec<T>, Damaged> {
        // bounded: the operands of one axiom.
        let mut items = Vec::new();
        loop {
            match self.tag()? {
                Encoder::MEMBER => items.push(T::decode(self)?),
                Encoder::END => return Ok(items),
                _ => return Err(Damaged),
            }
        }
    }

    /// The operands of a set, the first of them repeated until there are
    /// `minimum`.
    pub(super) fn set<T: Code + Clone>(&mut self, minimum: usize) -> Result<Vec<T>, Damaged> {
        let mut items = self.list::<T>()?;
        while items.len() < minimum {
            let first = items.first().ok_or(Damaged)?.clone();
            items.insert(0, first);
        }
        Ok(items)
    }
}
