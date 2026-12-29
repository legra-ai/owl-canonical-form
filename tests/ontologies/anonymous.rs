//! Labels for anonymous individuals, and the places of their axioms.

use {
    crate::{
        renamed::Axioms,
        support::{Document, check, ex, iri, labels, sorter},
    },
    owl_canonical_form::Group,
    rdf_canonical_form::{LabellingStage, Part},
    rdf_structural_model::{BlankNodeId, GraphName, Literal, Quad, Subject, Term, Triple},
    std::collections::BTreeSet,
};

#[tokio::test]
async fn every_individual_has_a_group_before_the_last_one() {
    let axioms = r#"
        DisjointClasses(ex:A ex:B ex:C)
        ClassAssertion(ex:Cup _:x)
        ObjectPropertyAssertion(ex:owns _:x _:y)
        AnnotationAssertion(rdfs:label _:x "x")
        ObjectPropertyAssertion(ex:owns ex:ann _:x)
        SameIndividual(_:x ex:ann)
        SameIndividual(_:x _:y)
        DifferentIndividuals(_:x ex:bob _:y)
        ClassAssertion(ex:Jug _:y)"#;
    let document = Document::axioms(axioms).await;
    let groups = document.order().await.groups();
    let [
        Group::Entity(ann),
        Group::Individual(first),
        Group::Individual(second),
        Group::General,
    ] = &groups[..]
    else {
        panic!("{groups:?}")
    };
    assert_eq!(*ann, ex("ann"));
    assert!(first.label() < second.label());
    // The labels are in this order: `_:y` comes first.
    let expected = "\
        SameIndividual(ex:ann _:X)\nObjectPropertyAssertion(ex:owns ex:ann _:X)\n\n\
        SameIndividual(_:Y _:X)\nClassAssertion(ex:Jug _:Y)\n\n\
        AnnotationAssertion(rdfs:label _:X \"x\")\nClassAssertion(ex:Cup _:X)\n\
        ObjectPropertyAssertion(ex:owns _:X _:Y)\n\n\
        DisjointClasses(ex:A ex:B ex:C)\nDifferentIndividuals(ex:bob _:Y _:X)\n";
    let expected = expected
        .replace("_:X", &format!("_:{}", second.label()))
        .replace("_:Y", &format!("_:{}", first.label()));
    check(axioms, &expected).await;
}

/// The example of the documentation. Its label is in documents by now.
#[tokio::test]
async fn a_label_stays_what_it_is() {
    check(
        "AnnotationAssertion(rdfs:seeAlso _:genid2147484733 ex:issue-259)",
        "AnnotationAssertion(rdfs:seeAlso _:cde20de55134cf1b3 ex:issue-259)\n",
    )
    .await;
}

/// The second one with the same label comes before the tenth.
#[tokio::test]
async fn numbers_after_a_label_are_in_order() {
    let individuals: Vec<_> = (0..12)
        .map(|n| format!("ClassAssertion(ex:A _:i{n})"))
        .collect();
    let ordered = Document::axioms(&individuals.join("\n"))
        .await
        .order()
        .await;
    let text = ordered.text().await;
    let labels = labels(&text);
    let numbers: Vec<_> = labels.iter().map(|it| it.split_once('-')).collect();
    assert_eq!(numbers[0], None);
    let numbers = numbers[1..].iter().map(|it| it.unwrap().1);
    let expected: Vec<_> = (2..=12).map(|n| n.to_string()).collect();
    assert_eq!(numbers.collect::<Vec<_>>(), expected);
}

#[tokio::test]
async fn an_individual_can_be_anywhere() {
    let axioms = [
        "ClassAssertion(ex:A _:n0_)",
        "ClassAssertion(ObjectOneOf(_:n0_ _:n1_ ex:i) _:n0_)",
        "SameIndividual(ex:i _:n0_)",
        "SameIndividual(_:n0_ _:n0_)",
        "DifferentIndividuals(_:n0_ _:n1_ _:n2_)",
        "ObjectPropertyAssertion(ex:p ex:i _:n0_)",
        "ObjectPropertyAssertion(ObjectInverseOf(ex:p) _:n0_ _:n1_)",
        "NegativeObjectPropertyAssertion(ex:p _:n0_ _:n1_)",
        "DataPropertyAssertion(ex:d _:n0_ \"1\")",
        "NegativeDataPropertyAssertion(ex:d _:n0_ \"1\")",
        "SubClassOf(ex:A ObjectSomeValuesFrom(ex:p ObjectOneOf(ex:i _:n0_ _:n1_)))",
        "SubClassOf(ObjectUnionOf(ObjectHasValue(ex:p _:n0_) ObjectHasValue(ex:p _:n1_)) ex:A)",
        "AnnotationAssertion(rdfs:label _:n0_ \"1\")",
        "AnnotationAssertion(rdfs:label ex:A _:n0_)",
        "AnnotationAssertion(rdfs:label _:n0_ _:n0_)",
        "Declaration(Annotation(Annotation(rdfs:label _:n0_) rdfs:label _:n1_) Class(ex:A))",
    ];
    for axiom in axioms {
        let text = Axioms(vec![axiom.to_owned()]).check().await;
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(!text.contains("_:n"), "{text}");
    }
    let all = Axioms(axioms.map(str::to_owned).to_vec()).check().await;
    assert_eq!(
        all.lines().filter(|it| !it.is_empty()).count(),
        axioms.len()
    );
    let document = Document::read("Ontology(Annotation(rdfs:label _:x))").await;
    let text = document.order().await.text().await;
    assert_eq!(labels(&text).len(), 1);
}

/// The statements of an ontology in RDF, with their labels there.
async fn labels_in_rdf(statements: &[(&str, &str, &str)]) -> BTreeSet<String> {
    let term = |text: &str| match (text.strip_prefix("_:"), text.strip_prefix('"')) {
        (Some(label), _) => {
            Term::BlankNode(BlankNodeId::try_new(iri("urn:rdf"), label.to_owned()).unwrap())
        }
        (_, Some(value)) => Term::Literal(Literal::string(value)),
        _ => Term::Iri(iri(text)),
    };
    let mut stage = LabellingStage::new(
        sorter(64 << 20),
        rdf_canonical_form::OrderingLimits::default(),
    );
    for (subject, property, object) in statements {
        let subject = Subject::try_from(term(subject)).unwrap();
        let triple = Triple::new(subject, iri(property), term(object));
        let quad = Quad::new(triple, GraphName::Default);
        stage.insert(Part::Statement(quad)).await.unwrap();
    }
    let mut labels = BTreeSet::new();
    let mut labelled = stage.finish().await.unwrap();
    while let Some(Part::Statement(quad)) = labelled.next().await.unwrap() {
        let subject = match quad.triple().subject() {
            Subject::BlankNode(node) => Some(node.label()),
            _ => None,
        };
        let object = match quad.triple().object() {
            Term::BlankNode(node) => Some(node.label()),
            _ => None,
        };
        labels.extend([subject, object].into_iter().flatten().map(str::to_owned));
    }
    labels
}

/// Assertions are statements in RDF, and give the labels that they give there.
/// The nodes that RDF needs for annotations refer to the individuals, and make
/// no difference.
#[tokio::test]
async fn assertions_give_the_labels_that_they_give_in_rdf() {
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
    const LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
    let axioms = r#"
        ClassAssertion(ex:Cup _:x)
        ObjectPropertyAssertion(Annotation(rdfs:comment "why") ex:by _:x _:y)
        ObjectPropertyAssertion(ObjectInverseOf(ex:made) _:z _:y)
        AnnotationAssertion(Annotation(rdfs:comment "why") rdfs:label _:y "y")
        AnnotationAssertion(rdfs:label _:y "y")
        NegativeObjectPropertyAssertion(ex:by _:x _:z)
        DifferentIndividuals(_:x _:y _:z)"#;
    let text = Document::axioms(axioms).await.order().await.text().await;
    let found: BTreeSet<_> = labels(&text).into_iter().map(str::to_owned).collect();
    let expected = labels_in_rdf(&[
        ("_:a", TYPE, "http://example.org/Cup"),
        ("_:a", "http://example.org/by", "_:b"),
        ("_:b", "http://example.org/made", "_:c"),
        ("_:b", LABEL, "\"y"),
    ])
    .await;
    assert_eq!(expected.len(), 3);
    assert_eq!(found, expected);
}

/// An annotation or another axiom that mentions an individual does not change
/// its label.
#[tokio::test]
async fn only_what_an_individual_says_changes_its_label() {
    let label = async |more: &str| {
        let axioms = format!("ObjectPropertyAssertion(ex:p _:x ex:i)\n{more}");
        let text = Document::axioms(&axioms).await.order().await.text().await;
        labels(&text)[0].to_owned()
    };
    let alone = label("").await;
    for more in [
        "ObjectPropertyAssertion(Annotation(rdfs:label \"1\") ex:p _:x ex:i)",
        "ObjectPropertyAssertion(ex:p ex:i _:x)",
        "SubClassOf(ex:A ObjectHasValue(ex:p _:x))",
        "DifferentIndividuals(_:x ex:a ex:b)",
        "SameIndividual(_:x ex:a)",
    ] {
        assert_eq!(label(more).await, alone, "{more}");
    }
    for more in [
        "ObjectPropertyAssertion(ex:p _:x ex:j)",
        "ClassAssertion(ObjectHasSelf(ex:p) _:x)",
        "ObjectPropertyAssertion(ObjectInverseOf(ex:p) ex:j _:x)",
    ] {
        assert_ne!(label(more).await, alone, "{more}");
    }
}

/// These individuals say the same, so the axioms that mention them decide which
/// is first. The kinds of those axioms count, and their numbers must not change.
#[tokio::test]
async fn the_kind_of_an_axiom_keeps_its_effect_on_the_labels() {
    check(
        "ReflexiveObjectProperty(Annotation(ex:n _:a) ex:p)
        FunctionalDataProperty(Annotation(ex:n _:b) ex:d)
        HasKey(Annotation(ex:n _:c) ex:A (ex:p) ())
        DatatypeDefinition(Annotation(ex:n _:d) ex:D xsd:string)
        SubAnnotationPropertyOf(Annotation(ex:n _:e) ex:n ex:m)
        DisjointUnion(Annotation(ex:n _:f) ex:A ex:B ex:C)
        DifferentIndividuals(Annotation(ex:n _:g) ex:a ex:b)",
        "DisjointUnion(Annotation(ex:n _:caf1349b9f5f9a1a6-5) ex:A ex:B ex:C)
HasKey(Annotation(ex:n _:caf1349b9f5f9a1a6-7) ex:A (ex:p) ())

DatatypeDefinition(Annotation(ex:n _:caf1349b9f5f9a1a6-3) ex:D xsd:string)

DifferentIndividuals(Annotation(ex:n _:caf1349b9f5f9a1a6-2) ex:a ex:b)

FunctionalDataProperty(Annotation(ex:n _:caf1349b9f5f9a1a6-6) ex:d)

SubAnnotationPropertyOf(Annotation(ex:n _:caf1349b9f5f9a1a6-4) ex:n ex:m)

ReflexiveObjectProperty(Annotation(ex:n _:caf1349b9f5f9a1a6) ex:p)
",
    )
    .await;
}
