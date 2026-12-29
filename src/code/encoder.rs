//! [`Encoder`]: writes the bytes of a key.

use {
    super::{Damaged, Decoder, Names},
    crate::{
        Budget, OrderingError, OrderingLimits,
        anonymous::{Description, Digest},
        repetitions::LeftOut,
    },
    std::ops::Range,
};

/// A value with ordered bytes, from which it can be read again.
pub(crate) trait Code: Sized {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError>;

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged>;
}

impl<T: Code> Code for Box<T> {
    fn encode(&self, out: &mut Encoder) -> Result<(), OrderingError> {
        T::encode(self, out)
    }

    fn decode(input: &mut Decoder<'_>) -> Result<Self, Damaged> {
        T::decode(input).map(Self::new)
    }
}

/// The bytes of one part, as far as they are written.
pub(crate) struct Encoder {
    // bounded: by the byte limit of one part.
    bytes: Vec<u8>,
    depth: usize,
    limits: OrderingLimits,
    left_out: LeftOut,
    pub(super) names: Names,
}

impl Encoder {
    /// Ends a list. Everything else in its place is larger.
    pub(super) const END: u8 = 0;
    /// Comes before each member of a list.
    pub(super) const MEMBER: u8 = 1;
    /// A NUL character in a text is this pair of bytes, and the end of the
    /// text is a pair of zeros. So a text comes before all that it begins.
    pub(super) const NUL: [u8; 2] = [0, 0xFF];
    pub(super) const TEXT_END: [u8; 2] = [0, 0];

    /// Writes anonymous individuals as they are in the source.
    pub(crate) const fn new(limits: OrderingLimits) -> Self {
        Self::with_names(limits, Names::Source(Vec::new()))
    }

    pub(crate) const fn with_names(limits: OrderingLimits, names: Names) -> Self {
        Self {
            bytes: Vec::new(),
            depth: 0,
            limits,
            left_out: LeftOut {
                operands: 0,
                annotations: 0,
            },
            names,
        }
    }

    /// The bytes so far. The next ones start anew.
    pub(crate) fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes)
    }

    pub(crate) fn append(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub(crate) const fn limits(&self) -> OrderingLimits {
        self.limits
    }

    /// What was left out of the sets.
    pub(crate) const fn left_out(&self) -> LeftOut {
        self.left_out
    }

    /// The anonymous individuals of the source, once for each place.
    pub(crate) fn into_individuals(self) -> Vec<Digest> {
        match self.names {
            Names::Source(seen) => seen,
            Names::Labels(_) | Names::Described(_) => Vec::new(),
        }
    }

    pub(crate) fn into_description(self) -> Option<Description> {
        match self.names {
            Names::Described(description) => Some(description),
            Names::Source(_) | Names::Labels(_) => None,
        }
    }

    /// Whether names that are read from the bytes are not those of the source.
    pub(crate) const fn renames(&self) -> bool {
        matches!(self.names, Names::Labels(_))
    }

    /// Take the bytes back that were written after the first `length`.
    pub(super) fn split_off(&mut self, length: usize) -> Vec<u8> {
        self.bytes.split_off(length)
    }

    pub(super) const fn len(&self) -> usize {
        self.bytes.len()
    }

    pub(crate) fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }

    /// Text sorts by code point, which is the order of its UTF-8 bytes.
    pub(super) fn text(&mut self, text: &str) -> Result<(), OrderingError> {
        let limit = self.limits.part_bytes;
        if self.bytes.len() + text.len() > limit {
            return Err(OrderingError::Budget(Budget::PartBytes { limit }));
        }
        for (index, piece) in text.as_bytes().split(|byte| *byte == 0).enumerate() {
            if index > 0 {
                self.append(&Self::NUL);
            }
            self.append(piece);
        }
        self.append(&Self::TEXT_END);
        Ok(())
    }

    /// Numbers sort by value.
    pub(super) fn number(&mut self, number: u64) {
        self.append(&number.to_be_bytes());
    }

    /// One level deeper in an expression or an annotation.
    pub(super) fn nested(
        &mut self,
        write: impl FnOnce(&mut Self) -> Result<(), OrderingError>,
    ) -> Result<(), OrderingError> {
        let limit = self.limits.depth;
        if self.depth == limit {
            return Err(OrderingError::Budget(Budget::Depth { limit }));
        }
        self.depth += 1;
        let written = write(self);
        self.depth -= 1;
        written
    }

    /// One form of an expression, in a stack frame of its own, as
    /// [`Decoder::form`] has it.
    #[inline(never)]
    pub(super) fn form(
        &mut self,
        tag: u8,
        write: impl FnOnce(&mut Self) -> Result<(), OrderingError>,
    ) -> Result<(), OrderingError> {
        self.tag(tag);
        write(self)
    }

    /// Members whose order means something stay as they are.
    pub(super) fn list<T: Code>(&mut self, items: &[T]) -> Result<(), OrderingError> {
        for item in items {
            self.tag(Self::MEMBER);
            item.encode(self)?;
        }
        self.tag(Self::END);
        Ok(())
    }

    /// The operands of a set: sorted, each once. The set must have `minimum`
    /// operands when it is read again, so that many copies are not counted as
    /// repetitions.
    pub(super) fn set<T: Code>(
        &mut self,
        items: &[T],
        minimum: usize,
    ) -> Result<(), OrderingError> {
        let distinct = self.members(items)?;
        let written = distinct.max(minimum);
        self.left_out.operands += items.len().saturating_sub(written) as u64;
        Ok(())
    }

    /// The annotations of an axiom or of another annotation.
    pub(super) fn annotations<T: Code>(&mut self, items: &[T]) -> Result<(), OrderingError> {
        let distinct = self.members(items)?;
        self.left_out.annotations += (items.len() - distinct) as u64;
        Ok(())
    }

    /// Write the members in order, each once, and count them.
    fn members<T: Code>(&mut self, items: &[T]) -> Result<usize, OrderingError> {
        if matches!(self.names, Names::Described(_)) {
            return self.described_members(items);
        }
        let start = self.bytes.len();
        // bounded: the operands of one axiom in memory.
        let mut members: Vec<Range<usize>> = Vec::with_capacity(items.len());
        for item in items {
            let from = self.bytes.len() - start;
            self.tag(Self::MEMBER);
            item.encode(self)?;
            members.push(from..self.bytes.len() - start);
        }
        let text = &self.bytes[start..];
        if !members.is_sorted_by(|left, right| text[left.clone()] < text[right.clone()]) {
            let text = self.bytes.split_off(start);
            members.sort_unstable_by(|left, right| text[left.clone()].cmp(&text[right.clone()]));
            members.dedup_by(|left, right| text[left.clone()] == text[right.clone()]);
            for member in &members {
                self.append(&text[member.clone()]);
            }
        }
        self.tag(Self::END);
        Ok(members.len())
    }
}
