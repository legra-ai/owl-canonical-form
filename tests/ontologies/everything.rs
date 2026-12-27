//! One document with every kind of axiom, class expression and data range.

use {
    crate::support::{Document, Random, ex, sorter},
    owl_canonical_form::{OntologyPart, PartComments, Repetitions},
    owl_structural_model::{
        AnnotationSubject, AnnotationValue, Axiom, AxiomAnnotations, AxiomKind, ClassExpression,
        DataArity, DataRange, OperandList, OwlLiteral,
    },
    rdf_structural_model::{BaseDirection, LanguageTag},
};

const EVERYTHING: &str = include_str!("everything.ofn");

/// The document, with every axiom also annotated.
async fn everything() -> Document {
    let mut document = Document::read(EVERYTHING).await;
    let annotations = Document::axioms(
        r#"SubClassOf(Annotation(skos:note "2"@en) Annotation(rdfs:label "1")
            Annotation(Annotation(ex:n ex:b) Annotation(ex:n ex:a) skos:note ex:a) ex:A ex:B)"#,
    )
    .await;
    let Some((OntologyPart::Axiom(annotated), _)) = annotations.0.first() else {
        panic!("an axiom")
    };
    let axioms = document.0.iter().filter_map(|(part, _)| match part {
        OntologyPart::Axiom(axiom) => Some(axiom),
        _ => None,
    });
    let annotate = |axiom: &Axiom| {
        axiom
            .clone()
            .with_annotations(annotated.annotations().clone())
    };
    let annotated: Vec<Axiom> = axioms.map(|axiom| annotate(axiom)).collect();
    document.0.extend(Document::of(annotated).0);
    document
}

#[tokio::test]
async fn all_kinds_of_axioms_are_there() {
    let document = everything().await;
    for kind in AxiomKind::ALL {
        for is_annotated in [false, true] {
            let is_it = |part: &OntologyPart| {
                matches!(part, OntologyPart::Axiom(axiom)
                if axiom.kind() == kind && axiom.annotations().is_empty() != is_annotated)
            };
            assert!(document.0.iter().any(|(part, _)| is_it(part)), "{kind:?}");
        }
    }
}

/// Every part is in the result, as it is written when it is alone.
#[tokio::test]
async fn nothing_is_lost_or_changed() {
    let document = everything().await;
    let all = document.order().await;
    assert_eq!(all.parts.len(), document.0.len());
    assert_eq!(all.repetitions, Repetitions::default());
    let text = all.text().await;
    for part in &document.0 {
        let alone = Document(vec![part.clone()]).order().await.text().await;
        assert!(text.contains(&alone), "{alone}");
    }
}

/// Up to the order of operands, the result has the axioms of the source.
#[tokio::test]
async fn sorted_operands_are_the_operands_of_the_source() {
    let document = everything().await;
    let characters = |text: String| {
        let mut characters: Vec<char> = text.chars().collect();
        characters.sort_unstable();
        characters
    };
    for part in &document.0 {
        let ordered = Document(vec![part.clone()]).order().await;
        let source = Document::text(part.0.clone(), &PartComments::default()).await;
        assert_eq!(characters(ordered.text().await), characters(source));
    }
}

#[tokio::test]
async fn the_order_of_the_source_makes_no_difference() {
    let document = everything().await;
    let expected = document.order().await.text().await;
    for seed in 0..32 {
        let shuffled = document.shuffled(&mut Random::new(seed)).order().await;
        assert_eq!(shuffled.text().await, expected);
    }
}

#[tokio::test]
async fn a_second_time_changes_nothing() {
    let first = everything().await.order().await;
    let text = first.text().await;
    let second = first.into_document().order().await;
    assert_eq!(second.text().await, text);
    // The same through the text itself.
    let read = Document::read(&format!("{text})")).await;
    assert_eq!(read.order().await.text().await, text);
}

/// With so little memory the sort uses files.
#[tokio::test]
async fn the_same_order_comes_from_the_disk() {
    let document = everything().await;
    let expected = document.order().await.text().await;
    let mut many = Document::default();
    for _ in 0..400 {
        many.0.extend(document.0.iter().cloned());
    }
    Random::new(1).shuffle(&mut many.0);
    let ordered = many.order_with(&sorter(16 << 20)).await;
    assert_eq!(ordered.text().await, expected);
    let copies = many.0.len() - document.0.len();
    assert_eq!(ordered.repetitions.parts.count(), copies as u64);
}

/// Three things that the functional syntax of the tests cannot say. The two
/// data properties belong to two places of the data range, so their order
/// means something.
#[tokio::test]
async fn tuples_and_directions_stay_as_they_are() {
    let pairs = DataRange::nary_datatype(ex("pairs"), DataArity::try_new(2).unwrap()).unwrap();
    let properties = vec![ex("z"), ex("a")];
    let literal = |direction| {
        let language = LanguageTag::try_new("ar-EG".to_owned()).unwrap();
        AnnotationValue::Literal(OwlLiteral::directional("x", language, direction))
    };
    let label = |value| Axiom::AnnotationAssertion {
        property: ex("label"),
        subject: AnnotationSubject::Iri(ex("A")),
        value,
        annotations: AxiomAnnotations::empty(),
    };
    let expected = [
        label(literal(BaseDirection::Ltr)),
        label(literal(BaseDirection::Rtl)),
        Axiom::sub_class_of(
            ClassExpression::named(ex("A")),
            ClassExpression::DataSomeValuesFrom {
                properties: OperandList::try_new(properties).unwrap(),
                range: pairs,
            },
        ),
    ];
    let ordered = Document::of(expected.iter().rev().cloned()).order().await;
    for (part, expected) in ordered.parts.iter().zip(&expected) {
        let OntologyPart::Axiom(axiom) = part.part() else {
            panic!("an axiom")
        };
        assert_eq!(format!("{axiom:?}"), format!("{expected:?}"));
    }
}
