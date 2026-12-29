//! [`Digest`]: stands for something longer.

use {
    crate::{
        OrderingError, OrderingLimits,
        code::{Code, Encoder},
    },
    owl_structural_model::{BlankNodeId, Entity},
    serde::{Deserialize, Serialize},
    std::fmt,
};

/// A BLAKE3 hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Digest(#[serde(with = "serde_bytes")] [u8; 32]);

impl Digest {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        Self(*blake3::hash(bytes).as_bytes())
    }

    /// Stands for an entity: its kind and its IRI.
    pub(crate) fn of_entity(
        entity: &Entity,
        limits: OrderingLimits,
    ) -> Result<Self, OrderingError> {
        let mut encoder = Encoder::new(limits);
        entity.encode(&mut encoder)?;
        Ok(Self::of(&encoder.take()))
    }

    /// Stands for an anonymous individual of the source.
    pub(crate) fn of_node(node: &BlankNodeId) -> Self {
        let scope = node.scope().as_str();
        let mut hasher = blake3::Hasher::new();
        hasher.update(&(scope.len() as u64).to_le_bytes());
        hasher.update(scope.as_bytes());
        hasher.update(node.label().as_bytes());
        Self(*hasher.finalize().as_bytes())
    }
}

/// As hexadecimal digits.
impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}
