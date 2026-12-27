//! Labels for anonymous individuals, from what the ontology says about them.

mod description;
mod digest;
mod label;
mod statements;
mod waiting;

pub(crate) use {description::Description, digest::Digest, label::Label, waiting::Waiting};
