//! [`Statements`]: what a part says about its anonymous individuals.

use {
    super::{Description, Digest},
    crate::{
        OntologyPart, OrderingError, OrderingLimits,
        code::{Code, Encoder, Names},
        place::Place,
        row::PartKey,
    },
    iri_rfc3987::Iri,
    owl_structural_model::{
        AnnotationSubject, AnnotationValue, Axiom, ClassExpression, Individual,
        ObjectPropertyExpression,
    },
    rdf_structural_model::{GraphName, Quad, Subject, Term, Triple},
};

/// The statements from which the labels follow.
///
/// An assertion is the statement that it is in RDF. So an individual has the
/// label that it has there, if assertions are all that is said about it.
///
/// The same statement can come from a plain assertion, from one with
/// annotations, and from one with the inverse property. A note says which one it
/// is.
///
/// Any other part becomes a [`Description`], in which no individual is a
/// subject. So does an assertion if its annotations mention individuals.
///
/// Notes and descriptions can tell two individuals apart that say the same, but
/// change no more.
pub(crate) struct Statements {
    limits: OrderingLimits,
    // bounded: by the operands of one part.
    said: Vec<Statement>,
}

/// A statement, and which form of it the part has.
pub(crate) struct Statement {
    pub(crate) quad: Quad,
    /// Empty for the plain form. It must not depend on the names in the source,
    /// so an individual in an annotation counts as one, whichever it is.
    pub(crate) note: String,
}

impl From<Quad> for Statement {
    fn from(quad: Quad) -> Self {
        Self {
            quad,
            note: String::new(),
        }
    }
}

/// What an assertion says beside its statement.
enum Form {
    /// Nothing.
    Plain,
    /// Something that a note can say.
    Noted,
    /// Something about other individuals too, for which it takes a
    /// [`Description`].
    Described,
}

impl Statements {
    const TYPE: &'static str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    /// `part` is the one that `key` has, so its sets are in order.
    pub(crate) fn of(
        part: &OntologyPart,
        key: &PartKey,
        limits: OrderingLimits,
    ) -> Result<Vec<Statement>, OrderingError> {
        let mut this = Self {
            limits,
            said: Vec::new(),
        };
        let assertion = match part {
            OntologyPart::Axiom(axiom) => this.assertion(axiom)?,
            _ => None,
        };
        if matches!(assertion, Some((_, Form::Plain))) {
            this.said.extend(assertion.map(|(quad, _)| quad.into()));
            return Ok(this.said);
        }
        let description = Description::new(Digest::of(key.as_bytes()));
        let (description, form) = this.describe(description, |out| Place::content(part, out))?;
        let mut is_all = false;
        if let Some((quad, kind)) = assertion {
            let note = Digest::of(&form).to_string();
            this.said.push(Statement { quad, note });
            is_all = matches!(kind, Form::Noted);
        }
        if !is_all {
            let description = description.finish(&form);
            this.said
                .extend(description.into_iter().map(Statement::from));
        }
        Ok(this.said)
    }

    fn describe(
        &self,
        description: Description,
        write: impl FnOnce(&mut Encoder) -> Result<(), OrderingError>,
    ) -> Result<(Description, Vec<u8>), OrderingError> {
        let mut encoder = Encoder::with_names(self.limits, Names::Described(description));
        write(&mut encoder)?;
        let form = encoder.take();
        let description = encoder.into_description();
        Ok((description.ok_or(OrderingError::DamagedRow)?, form))
    }

    /// The statement of an assertion, and how much of the axiom that is.
    fn assertion(&mut self, axiom: &Axiom) -> Result<Option<(Quad, Form)>, OrderingError> {
        let mut is_inverse = false;
        let (subject, property, object) = match axiom {
            Axiom::ClassAssertion {
                class, individual, ..
            } => {
                let property = Iri::parse(Self::TYPE).expect("a constant IRI").into();
                let class = self.class(class, individual)?;
                (Self::subject(individual), property, class)
            }
            Axiom::ObjectPropertyAssertion {
                property,
                source,
                target,
                ..
            } => match property {
                ObjectPropertyExpression::Named(property) => {
                    let object = Self::object(target);
                    (Self::subject(source), property.clone(), object)
                }
                // In RDF this is the assertion of the property itself.
                ObjectPropertyExpression::InverseOf(property) => {
                    is_inverse = true;
                    let object = Self::object(source);
                    (Self::subject(target), property.clone(), object)
                }
            },
            Axiom::DataPropertyAssertion {
                property,
                source,
                value,
                ..
            } => {
                let value = Term::Literal(value.clone());
                (Self::subject(source), property.clone(), value)
            }
            Axiom::AnnotationAssertion {
                property,
                subject,
                value,
                ..
            } => {
                let subject = match subject {
                    AnnotationSubject::Iri(iri) => Subject::Iri(iri.clone()),
                    AnnotationSubject::AnonymousIndividual(it) => Subject::BlankNode(it.clone()),
                };
                let value = match value {
                    AnnotationValue::Iri(iri) => Term::Iri(iri.clone()),
                    AnnotationValue::Literal(literal) => Term::Literal(literal.clone()),
                    AnnotationValue::AnonymousIndividual(it) => Term::BlankNode(it.clone()),
                };
                (subject, property.clone(), value)
            }
            _ => return Ok(None),
        };
        let mut annotations = Encoder::new(self.limits);
        axiom.annotations().encode(&mut annotations)?;
        let form = if !annotations.into_individuals().is_empty() {
            Form::Described
        } else if is_inverse || !axiom.annotations().is_empty() {
            Form::Noted
        } else {
            Form::Plain
        };
        let triple = Triple::new(subject, property, object);
        Ok(Some((Quad::new(triple, GraphName::Default), form)))
    }

    fn subject(individual: &Individual) -> Subject {
        match individual {
            Individual::Named(iri) => Subject::Iri(iri.clone()),
            Individual::Anonymous(node) => Subject::BlankNode(node.clone()),
        }
    }

    fn object(individual: &Individual) -> Term {
        match individual {
            Individual::Named(iri) => Term::Iri(iri.clone()),
            Individual::Anonymous(node) => Term::BlankNode(node.clone()),
        }
    }

    /// What stands for the class. An expression would be a tree of blank nodes
    /// in RDF, and is one term here, so labels differ from those in RDF. Its
    /// helper nodes are for this assertion alone, with or without annotations.
    fn class(
        &mut self,
        class: &ClassExpression,
        individual: &Individual,
    ) -> Result<Term, OrderingError> {
        if let ClassExpression::Named(class) = class {
            return Ok(Term::Iri(class.clone()));
        }
        let mut assertion = Encoder::new(self.limits);
        individual.encode(&mut assertion)?;
        class.encode(&mut assertion)?;
        let description = Description::new(Digest::of(&assertion.take()));
        let (description, form) = self.describe(description, |out| class.encode(out))?;
        let (class, quads) = description.finish_class(&form);
        self.said.extend(quads.into_iter().map(Statement::from));
        Ok(class)
    }
}
