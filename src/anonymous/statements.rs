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
/// label that it has there, if assertions are all that is said about it. Any
/// other part becomes a [`Description`], in which no individual is a subject:
/// it can tell two individuals apart that say the same, but changes no more.
pub(crate) struct Statements {
    limits: OrderingLimits,
    // bounded: by the operands of one part.
    quads: Vec<Quad>,
}

impl Statements {
    const TYPE: &'static str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    /// `part` is the one that `key` has, so its sets are in order.
    pub(crate) fn of(
        part: &OntologyPart,
        key: &PartKey,
        limits: OrderingLimits,
    ) -> Result<Vec<Quad>, OrderingError> {
        let mut this = Self {
            limits,
            quads: Vec::new(),
        };
        let is_all = match part {
            OntologyPart::Axiom(axiom) => this.assertion(axiom)?,
            _ => false,
        };
        if !is_all {
            let description = Description::new(Digest::of(key.as_bytes()));
            let (description, form) =
                this.describe(description, |out| Place::content(part, out))?;
            this.quads.extend(description.finish(&form));
        }
        Ok(this.quads)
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

    /// Add the statement of an assertion. This is `true` if the statement is
    /// all that the axiom says.
    fn assertion(&mut self, axiom: &Axiom) -> Result<bool, OrderingError> {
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
                    let object = Self::object(source);
                    self.say(Self::subject(target), property.clone(), object);
                    return Ok(false);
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
            _ => return Ok(false),
        };
        self.say(subject, property, object);
        Ok(axiom.annotations().is_empty())
    }

    fn say(&mut self, subject: Subject, property: Iri<String>, object: Term) {
        let triple = Triple::new(subject, property, object);
        self.quads.push(Quad::new(triple, GraphName::Default));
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
        self.quads.extend(quads);
        Ok(class)
    }
}
