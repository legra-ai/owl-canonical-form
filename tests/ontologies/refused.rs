//! What has no place in the order, and what is too large.

use {
    crate::support::{Document, ex, size, sorter},
    owl_canonical_form::{Budget, OntologyPart, OrderingError, OrderingLimits, PartComments},
    owl_structural_model::OntologyId,
};

async fn refusal(document: &Document, limits: OrderingLimits) -> OrderingError {
    let ordered = document.try_order(&sorter(64 << 20), limits).await;
    ordered.err().expect("a refusal")
}

#[tokio::test]
async fn an_anonymous_individual_is_refused_wherever_it_is() {
    let axioms = [
        "ClassAssertion(ex:A _:x)",
        "SameIndividual(ex:i _:x)",
        "ObjectPropertyAssertion(ex:p ex:i _:x)",
        "DataPropertyAssertion(ex:d _:x \"1\")",
        "SubClassOf(ex:A ObjectSomeValuesFrom(ex:p ObjectOneOf(ex:i _:x)))",
        "SubClassOf(ex:A ObjectHasValue(ex:p _:x))",
        "AnnotationAssertion(rdfs:label _:x \"1\")",
        "AnnotationAssertion(rdfs:label ex:A _:x)",
        "Declaration(Annotation(Annotation(rdfs:label _:x) rdfs:label \"1\") Class(ex:A))",
    ];
    for axiom in axioms {
        let document = Document::axioms(axiom).await;
        let error = refusal(&document, OrderingLimits::default()).await;
        let message = error.to_string();
        assert!(
            matches!(error, OrderingError::AnonymousIndividual { .. }),
            "{axiom}"
        );
        assert_eq!(
            message,
            "the anonymous individual _:x has no place in the order"
        );
    }
    let document = Document::read("Ontology(Annotation(rdfs:label _:x))").await;
    let error = refusal(&document, OrderingLimits::default()).await;
    assert!(matches!(error, OrderingError::AnonymousIndividual { .. }));
}

#[tokio::test]
async fn a_second_ontology_is_refused() {
    let header = |name| {
        let id = OntologyId::named(ex(name));
        (OntologyPart::Header(id), PartComments::default())
    };
    let twice = Document(vec![header("a"), header("a")]);
    assert_eq!(twice.order().await.text().await, "Ontology(ex:a\n");
    let two = Document(vec![header("a"), header("b")]);
    let error = refusal(&two, OrderingLimits::default()).await;
    assert_eq!(
        error.to_string(),
        "a second ontology, http://example.org/b, comes after http://example.org/a"
    );
}

#[tokio::test]
async fn a_part_that_is_too_large_is_refused() {
    let limits = OrderingLimits::default().with_part_bytes(size(1000));
    let long = "x".repeat(1000);
    let cases = [
        format!("Declaration(Class(ex:{long}))"),
        format!("AnnotationAssertion(rdfs:label ex:A \"{long}\")"),
        format!("# {long}\nDeclaration(Class(ex:A))"),
        // Neither comment is too long, but both of them are.
        format!(
            "# {0}\nDeclaration(Class(ex:A))\n# {0}\nDeclaration(Class(ex:A))",
            &long[..500]
        ),
    ];
    for axiom in cases {
        let error = refusal(&Document::axioms(&axiom).await, limits).await;
        assert!(error.is_budget());
        let expected = Budget::PartBytes { limit: 1000 };
        assert!(matches!(error, OrderingError::Budget(it) if it == expected));
    }
}

#[tokio::test]
async fn an_axiom_that_is_too_deep_is_refused() {
    let limits = OrderingLimits::default().with_depth(size(3));
    let sorter = sorter(64 << 20);
    let cases = [
        (
            "SubClassOf(ex:A ObjectComplementOf(ObjectComplementOf(",
            "ex:B",
            ")))",
        ),
        (
            "DataPropertyRange(ex:d DataComplementOf(DataComplementOf(",
            "ex:D",
            ")))",
        ),
    ];
    for (start, end, close) in cases {
        let fits = Document::axioms(&format!("{start}{end}{close}")).await;
        assert!(fits.try_order(&sorter, limits).await.is_ok());
        let word = if end == "ex:B" { "Object" } else { "Data" };
        let deep = format!("{start}{word}ComplementOf({end}){close}");
        let error = refusal(&Document::axioms(&deep).await, limits).await;
        let expected = Budget::Depth { limit: 3 };
        assert!(matches!(error, OrderingError::Budget(it) if it == expected));
    }
}
