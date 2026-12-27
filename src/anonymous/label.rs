//! [`Label`]: the label of an anonymous individual.

use {
    crate::OrderingError,
    owl_structural_model::BlankNodeId,
    rdf_canonical_form::LabellingStage,
    serde::{Deserialize, Serialize},
};

/// A label such as `c4f1b0a2d3e4f5a6b` or `c4f1b0a2d3e4f5a6b-2`. The first
/// part is from what the individual says, and the number is for the next one
/// that says the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Label {
    content: String,
    number: u64,
}

impl Label {
    pub(crate) fn new(label: &str) -> Result<Self, OrderingError> {
        let (content, number) = match label.split_once('-') {
            Some((content, number)) => (content, number.parse()),
            None => (label, Ok(1)),
        };
        Ok(Self {
            content: content.to_owned(),
            number: number.map_err(|_| OrderingError::DamagedRow)?,
        })
    }

    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) const fn number(&self) -> u64 {
        self.number
    }

    pub(crate) const fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.content.capacity()
    }

    /// The individual to write.
    pub(crate) fn node(content: &str, number: u64) -> Option<BlankNodeId> {
        let label = if number == 1 {
            content.to_owned()
        } else {
            format!("{content}-{number}")
        };
        BlankNodeId::try_new(LabellingStage::scope(), label).ok()
    }
}
