//! Parts of an ontology as bytes whose order is the canonical order.
//!
//! Every value ends where its own bytes say so, and what comes first in the
//! order has the smaller bytes. So comparing two keys byte by byte compares
//! the values, operand by operand, and equal bytes mean equal values. The
//! members of a set are sorted by their bytes. No code here compares two
//! expressions with `==` or by their hash: for sets that takes time that grows
//! with the square of the number of operands.

mod annotations;
mod axioms;
mod classes;
mod data_ranges;
mod decoder;
mod encoder;
mod individuals;
mod names;
mod properties;
mod sequences;

pub(crate) use {
    axioms::mark_among_classes,
    decoder::{Damaged, Decoder},
    encoder::{Code, Encoder},
    individuals::{Labels, Names},
};
