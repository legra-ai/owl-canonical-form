#![doc = include_str!("../README.md")]

mod anonymous;
mod code;
mod error;
mod iris;
mod limits;
mod ordered;
mod pair;
mod part;
mod place;
mod placing;
mod repetitions;
mod row;
mod rules;
mod session;
mod stage;

pub use {
    error::{Budget, OrderingError},
    iris::IriRole,
    limits::OrderingLimits,
    ordered::OrderedOntology,
    part::{Group, OntologyPart, OrderedPart, PartComments},
    repetitions::{Repeated, Repetitions},
    rules::OrderingRules,
    stage::OrderingStage,
};
