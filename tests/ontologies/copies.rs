//! What comes more than once is written once, and nothing else is lost.

use {
    crate::support::{Document, Random, sorter},
    owl_canonical_form::{OntologyPart, OrderingLimits, OrderingStage, Repeated, Repetitions},
    owl_structural_model::DocumentPosition,
    std::num::NonZeroU64,
};

const COPIES: &str = "
    # first
    SubClassOf(ex:A ObjectUnionOf(ex:C ex:B)) # beside 1
    # second
    # second, too
    SubClassOf(ex:A ObjectUnionOf(ex:B ex:C)) # beside 2
    # other
    SubClassOf(ex:A ex:B)
    # third
    SubClassOf(ex:A ObjectUnionOf(ex:B ex:C ex:B))";

/// The same about an anonymous individual, which waits for its label.
const ANONYMOUS_COPIES: &str = "
    ClassAssertion(ObjectUnionOf(ex:C ex:B) _:x)
    ClassAssertion(ObjectUnionOf(ex:B ex:C) _:x)
    ClassAssertion(ex:B _:x)
    ClassAssertion(ObjectUnionOf(ex:B ex:C ex:B) _:x)";

fn counts(it: &Repetitions) -> (u64, u64, u64) {
    let annotations = it.annotations.count();
    (it.parts.count(), it.operands.count(), annotations)
}

/// All comments stay, in the order of the document. Only one of them has room
/// beside an axiom in this syntax, so its writer moves the other one above.
#[tokio::test]
async fn one_axiom_has_the_comments_of_all_its_copies() {
    let document = Document::axioms(COPIES).await;
    for seed in 0..8 {
        let ordered = document.shuffled(&mut Random::new(seed)).order().await;
        assert_eq!(ordered.parts.len(), 2);
        let comments = ordered.parts[1].comments();
        let texts = |comments: &[owl_structural_model::Comment]| {
            let texts = comments.iter().map(|it| it.text().trim().to_owned());
            texts.collect::<Vec<_>>()
        };
        let above = ["first", "second", "second, too", "third"];
        assert_eq!(texts(&comments.above), above);
        assert_eq!(texts(&comments.beside), ["beside 1", "beside 2"]);
        assert_eq!(
            ordered.text().await,
            "# other\nSubClassOf(ex:A ex:B)\n# first\n# second\n# second, too\n# third\n\
             # beside 2\nSubClassOf(ex:A ObjectUnionOf(ex:B ex:C)) # beside 1\n"
        );
        assert_eq!(counts(&ordered.repetitions), (2, 1, 0));
    }
}

/// Whatever the order in which they come, the copy that is first in the source
/// is not a repetition.
#[tokio::test]
async fn the_first_repetition_has_its_place() {
    for axioms in [COPIES, ANONYMOUS_COPIES] {
        let document = Document::axioms(axioms).await;
        for seed in 0..8 {
            let mut parts: Vec<_> = (0..).zip(document.0.clone()).collect();
            Random::new(seed).shuffle(&mut parts);
            let limits = OrderingLimits::default();
            let mut stage = OrderingStage::open(&sorter(64 << 20), limits)
                .await
                .unwrap();
            for (offset, (part, comments)) in parts {
                let position = DocumentPosition::new(offset, NonZeroU64::MIN);
                stage.insert_at(part, comments, position).await.unwrap();
            }
            let mut ontology = stage.finish().await.unwrap();
            while ontology.next_part().await.unwrap().is_some() {}
            let repetitions = ontology.repetitions();
            let first = |it: Repeated| it.first().map(DocumentPosition::byte_offset);
            assert_eq!(counts(&repetitions), (2, 1, 0));
            assert_eq!(first(repetitions.parts), Some(1));
            assert_eq!(first(repetitions.operands), Some(3));
            assert_eq!(first(repetitions.annotations), None);
        }
    }
}

#[tokio::test]
async fn the_comments_survive_a_sort_on_disk() {
    let mut document = Document::axioms(COPIES).await;
    let copies = document.0.clone();
    for _ in 0..2000 {
        document.0.extend(copies.iter().cloned());
    }
    let ordered = document.order_with(&sorter(16 << 20)).await;
    assert_eq!(ordered.repetitions.parts.count(), 4 * 2001 - 2);
    assert_eq!(ordered.parts.len(), 2);
    let comments = ordered.parts[1].comments();
    assert_eq!(comments.above.len(), 4 * 2001);
    assert_eq!(comments.beside.len(), 2 * 2001);
}

/// Annotations make another axiom.
#[tokio::test]
async fn an_annotation_makes_a_difference() {
    let axioms = r#"SubClassOf(ex:A ex:B) SubClassOf(Annotation(rdfs:label "x") ex:A ex:B)
        SubClassOf(Annotation(rdfs:label "x") Annotation(rdfs:label "x") ex:A ex:B)"#;
    let ordered = Document::axioms(axioms).await.order().await;
    assert_eq!(
        ordered.text().await,
        "SubClassOf(ex:A ex:B)\nSubClassOf(Annotation(rdfs:label \"x\") ex:A ex:B)\n"
    );
    assert_eq!(counts(&ordered.repetitions), (1, 0, 1));
}

/// The axiom, the axiom that is written, and the operands left out.
const OPERANDS: [(&str, &str, u64); 6] = [
    (
        "DisjointClasses(ex:A ex:B ex:A)",
        "DisjointClasses(ex:A ex:B)",
        1,
    ),
    // Two operands are the least that the syntax allows.
    (
        "DisjointClasses(ex:A ex:A)",
        "DisjointClasses(ex:A ex:A)",
        0,
    ),
    (
        "DisjointClasses(ex:A ex:A ex:A)",
        "DisjointClasses(ex:A ex:A)",
        1,
    ),
    ("SameIndividual(ex:a ex:a)", "SameIndividual(ex:a ex:a)", 0),
    (
        "HasKey(ex:A (ex:p ex:p) (ex:d ex:d))",
        "HasKey(ex:A (ex:p) (ex:d))",
        2,
    ),
    (
        "SubObjectPropertyOf(ObjectPropertyChain(ex:p ex:p) ex:p)",
        "SubObjectPropertyOf(ObjectPropertyChain(ex:p ex:p) ex:p)",
        0,
    ),
];

#[tokio::test]
async fn repeated_operands_of_a_set_are_counted() {
    for (axiom, written, operands) in OPERANDS {
        let ordered = Document::axioms(axiom).await.order().await;
        assert_eq!(ordered.text().await.trim_end(), written);
        assert_eq!(ordered.repetitions.operands.count(), operands, "{axiom}");
        let again = ordered.into_document().order().await;
        assert_eq!(again.repetitions, Repetitions::default(), "{axiom}");
    }
}

/// Two parts that say the same have the same bytes, and no others.
#[tokio::test]
async fn the_bytes_tell_whether_parts_say_the_same() {
    let content = |part: &OntologyPart| part.content(OrderingLimits::default()).unwrap();
    let kinds = Document::read(
        "Ontology(ex:a
        Import(ex:a)
        Annotation(ex:a ex:a)
        DisjointClasses(ex:A ex:B) DisjointClasses(ex:B ex:A ex:B)
        SameIndividual(_:x _:y) SameIndividual(_:y _:x)
        ClassAssertion(ex:A _:x) ClassAssertion(ex:A _:y)
        SubObjectPropertyOf(ObjectPropertyChain(ex:p ex:q) ex:p)
        SubObjectPropertyOf(ObjectPropertyChain(ex:q ex:p) ex:p)
        )",
    )
    .await;
    let bytes: Vec<_> = kinds.0.iter().map(|(part, _)| content(part)).collect();
    for (left, one) in bytes.iter().enumerate() {
        for (right, other) in bytes.iter().enumerate() {
            let is_same =
                left == right || matches!((left, right), (3, 4) | (4, 3) | (5, 6) | (6, 5));
            assert_eq!(one == other, is_same, "{left} {right}");
        }
    }
}
