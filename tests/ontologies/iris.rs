//! The IRIs that a part has.

use {
    crate::support::{Document, ex, iri},
    iri_rfc3987::Iri,
    owl_canonical_form::{IriRole, OntologyPart, OrderingError, OrderingLimits, PartComments},
    std::num::NonZeroUsize,
};

fn iris(part: &OntologyPart) -> Vec<(IriRole, Iri<String>)> {
    let mut iris = Vec::new();
    part.iris(OrderingLimits::default(), |role, iri| {
        iris.push((role, iri.clone()));
    })
    .unwrap();
    iris
}

/// The IRIs of two namespaces in a text of the functional syntax.
fn written(text: &str) -> Vec<Iri<String>> {
    let is_end = |it: char| it.is_whitespace() || "()".contains(it);
    let names = text.split(is_end).filter_map(|name| {
        if let Some(name) = name.strip_prefix("ex:") {
            return Some(ex(name));
        }
        if let Some(name) = name.strip_prefix("skos:") {
            return Some(iri(&format!("http://www.w3.org/2004/02/skos/core#{name}")));
        }
        Some(iri(name.strip_prefix('<')?.strip_suffix('>')?))
    });
    names.collect()
}

/// Whatever a writer writes as an IRI is there, as often as it writes it.
#[tokio::test]
async fn every_iri_of_every_form_is_seen() {
    let text = include_str!("everything.ofn");
    let document = Document::read(text).await;
    for (part, _) in document.0 {
        let text = Document::text(part.clone(), &PartComments::default()).await;
        let mut expected = written(&text);
        let is_standard = |it: &str| {
            it.starts_with("http://www.w3.org/") && !it.starts_with("http://www.w3.org/2004/")
        };
        let mut seen: Vec<_> = iris(&part).into_iter().map(|(_, iri)| iri).collect();
        seen.retain(|it| !is_standard(it.as_str()));
        expected.sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
        seen.sort_unstable_by(|left, right| left.as_str().cmp(right.as_str()));
        assert_eq!(seen, expected, "{text}");
    }
}

#[tokio::test]
async fn an_iri_has_a_role() {
    let document = Document::read(
        "Ontology(ex:o ex:v
Import(ex:i)
Annotation(ex:p ex:page)
AnnotationAssertion(Annotation(ex:q \"1\"^^ex:D) ex:p ex:A ex:page)
DataPropertyRange(ex:r DatatypeRestriction(ex:T ex:f \"1\"^^ex:D))
ClassAssertion(ObjectOneOf(ex:a _:x) _:y)
)",
    )
    .await;
    let expected = [
        &[(IriRole::Address, "o"), (IriRole::Address, "v")][..],
        &[(IriRole::Address, "i")],
        &[(IriRole::Term, "p"), (IriRole::Value, "page")],
        &[
            (IriRole::Subject, "A"),
            (IriRole::Term, "p"),
            (IriRole::Value, "page"),
            (IriRole::Term, "q"),
            (IriRole::LiteralDatatype, "D"),
        ],
        &[
            (IriRole::Term, "r"),
            (IriRole::Term, "T"),
            (IriRole::Facet, "f"),
            (IriRole::LiteralDatatype, "D"),
        ],
        &[(IriRole::Term, "a")],
    ];
    assert_eq!(document.0.len(), expected.len());
    for ((part, _), expected) in document.0.iter().zip(expected) {
        let expected: Vec<_> = expected.iter().map(|(role, it)| (*role, ex(it))).collect();
        assert_eq!(iris(part), expected);
    }
}

/// "If CE is missing, it is taken to be owl:Thing" (OWL 2, 8.3), and "If DR is
/// not present, it is taken to be rdfs:Literal" (8.5). Everywhere else, the two
/// are ordinary names.
#[tokio::test]
async fn an_operand_that_can_be_missing_has_its_own_role() {
    const THING: &str = "<http://www.w3.org/2002/07/owl#Thing>";
    const LITERAL: &str = "<http://www.w3.org/2000/01/rdf-schema#Literal>";
    let mut cases = vec![
        (
            format!("ObjectSomeValuesFrom(ex:p {THING})"),
            vec!["p", THING],
        ),
        (
            format!("DataAllValuesFrom(ex:p {LITERAL})"),
            vec!["p", LITERAL],
        ),
        (format!("ObjectComplementOf({THING})"), vec![THING]),
        (THING.to_owned(), vec![THING]),
    ];
    for bound in ["Min", "Max", "Exact"] {
        let object = |last: &str| format!("Object{bound}Cardinality(1 ex:p {last})");
        let data = |last: &str| format!("Data{bound}Cardinality(1 ex:p {last})");
        cases.extend([
            (object(""), vec!["p", "implied Thing"]),
            (object(THING), vec!["p", "implied Thing"]),
            (object("ex:B"), vec!["p", "B"]),
            (object(LITERAL), vec!["p", LITERAL]),
            (data(""), vec!["p", "implied Literal"]),
            (data(LITERAL), vec!["p", "implied Literal"]),
            (data("ex:D"), vec!["p", "D"]),
            (data(THING), vec!["p", THING]),
            // Only the end of the inner one can be missing.
            (object(&object(THING)), vec!["p", "p", "implied Thing"]),
            (
                object(&format!("ObjectComplementOf({THING})")),
                vec!["p", THING],
            ),
            (
                data(&format!("DataComplementOf({LITERAL})")),
                vec!["p", LITERAL],
            ),
            (
                format!(
                    "ObjectSomeValuesFrom(ex:q ObjectUnionOf({THING} {}))",
                    data("")
                ),
                vec!["q", THING, "p", "implied Literal"],
            ),
        ]);
    }
    for (expression, expected) in cases {
        let axiom = format!("SubClassOf(ex:A {expression})");
        let document = Document::axioms(&axiom).await;
        let full = |it: &str| iri(it.trim_matches(['<', '>']));
        let expected: Vec<_> = ["A"]
            .into_iter()
            .chain(expected)
            .map(|it| match it {
                "implied Thing" => (IriRole::ImpliedOperand, full(THING)),
                "implied Literal" => (IriRole::ImpliedOperand, full(LITERAL)),
                THING | LITERAL => (IriRole::Term, full(it)),
                name => (IriRole::Term, ex(name)),
            })
            .collect();
        assert_eq!(iris(&document.0[0].0), expected, "{axiom}");
    }
}

#[tokio::test]
async fn what_nests_too_deep_is_refused() {
    let document = Document::axioms(
        "SubClassOf(ex:A ObjectComplementOf(ObjectComplementOf(ObjectComplementOf(ex:B))))",
    )
    .await;
    let limits = |depth| OrderingLimits::default().with_depth(NonZeroUsize::new(depth).unwrap());
    let part = &document.0[0].0;
    assert!(part.iris(limits(4), |_, _| {}).is_ok());
    let refused = part.iris(limits(3), |_, _| {});
    assert!(matches!(refused, Err(OrderingError::Budget(it)) if it.to_string().contains('3')));
}
