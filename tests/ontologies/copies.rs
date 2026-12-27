//! What comes more than once is written once, and nothing else is lost.

use {
    crate::support::{Document, Random, sorter},
    owl_canonical_form::Repetitions,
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
        let expected = Repetitions {
            parts: 2,
            operands: 1,
            annotations: 0,
        };
        assert_eq!(ordered.repetitions, expected);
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
    assert_eq!(ordered.repetitions.parts, 4 * 2001 - 2);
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
    let expected = Repetitions {
        parts: 1,
        operands: 0,
        annotations: 1,
    };
    assert_eq!(ordered.repetitions, expected);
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
        assert_eq!(ordered.repetitions.operands, operands, "{axiom}");
        let again = ordered.into_document().order().await;
        assert_eq!(again.repetitions, Repetitions::default(), "{axiom}");
    }
}
