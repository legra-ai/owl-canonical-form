//! The choices of a caller about the order.

use {
    crate::support::{Document, Ordered, Random, check, ex, sorter},
    owl_canonical_form::{
        Group, OntologyPart, OrderingLimits, OrderingRules, OrderingStage, PartComments,
    },
    owl_structural_model::{Axiom, ClassExpression, Entity},
};

const PAIRS: OrderingRules = OrderingRules::new().with_pairs_by_declaration();
const KEYS: OrderingRules = OrderingRules::new().with_keys_among_classes();
const UNIONS: OrderingRules = OrderingRules::new().with_disjoint_unions_first();

/// As [`check`], with `rules`.
async fn check_with(rules: OrderingRules, axioms: &str, expected: &str) {
    let document = Document::axioms(axioms).await;
    let order = async |document: &Document| -> Ordered {
        document.order_by(&sorter(64 << 20), rules).await
    };
    let ordered = order(&document).await;
    assert_eq!(ordered.text().await, expected);
    let again = order(&ordered.into_document()).await;
    assert_eq!(again.text().await, expected);
    for seed in 0..8 {
        let shuffled = document.shuffled(&mut Random::new(seed));
        assert_eq!(order(&shuffled).await.text().await, expected);
    }
}

#[tokio::test]
async fn a_pair_stands_with_the_first_name_that_is_declared() {
    let axioms = "DisjointClasses(ex:A ex:C) DisjointClasses(ex:B ex:C)
        EquivalentClasses(ex:A ObjectHasSelf(ex:p)) EquivalentClasses(ex:C ObjectHasSelf(ex:p))
        EquivalentClasses(ex:A ex:Z)
        InverseObjectProperties(ex:p ex:q) Declaration(ObjectProperty(ex:q))
        Declaration(Class(ex:C)) Declaration(Class(ex:B))";
    check_with(
        PAIRS,
        axioms,
        "Declaration(Class(ex:B))
DisjointClasses(ex:B ex:C)

Declaration(Class(ex:C))
EquivalentClasses(ex:C ObjectHasSelf(ex:p))
DisjointClasses(ex:A ex:C)

Declaration(ObjectProperty(ex:q))
InverseObjectProperties(ex:p ex:q)

EquivalentClasses(ex:A ex:Z)
EquivalentClasses(ex:A ObjectHasSelf(ex:p))
",
    )
    .await;
    check(
        axioms,
        "EquivalentClasses(ex:A ex:Z)
EquivalentClasses(ex:A ObjectHasSelf(ex:p))
DisjointClasses(ex:A ex:C)

Declaration(Class(ex:B))
DisjointClasses(ex:B ex:C)

Declaration(Class(ex:C))
EquivalentClasses(ex:C ObjectHasSelf(ex:p))

InverseObjectProperties(ex:p ex:q)

Declaration(ObjectProperty(ex:q))
",
    )
    .await;
}

/// Each kind of symmetric axiom needs a declaration of its own kind.
#[tokio::test]
async fn a_declaration_of_another_kind_does_not_count() {
    for (kind, pair) in [
        ("Class", "EquivalentClasses(ex:a ex:b)"),
        ("Class", "DisjointClasses(ex:a ex:b)"),
        ("ObjectProperty", "EquivalentObjectProperties(ex:a ex:b)"),
        ("ObjectProperty", "DisjointObjectProperties(ex:a ex:b)"),
        ("ObjectProperty", "InverseObjectProperties(ex:a ex:b)"),
        ("DataProperty", "EquivalentDataProperties(ex:a ex:b)"),
        ("DataProperty", "DisjointDataProperties(ex:a ex:b)"),
        ("NamedIndividual", "SameIndividual(ex:a ex:b)"),
        ("NamedIndividual", "DifferentIndividuals(ex:a ex:b)"),
    ] {
        let first = format!("Declaration({kind}(ex:a))");
        let second = format!("Declaration({kind}(ex:b))");
        let other = "Declaration(AnnotationProperty(ex:a))";
        check_with(
            PAIRS,
            &format!("{pair} {second} {other}"),
            &format!("{other}\n\n{second}\n{pair}\n"),
        )
        .await;
        check_with(
            PAIRS,
            &format!("{pair} {second} {first}"),
            &format!("{first}\n{pair}\n\n{second}\n"),
        )
        .await;
        check_with(
            PAIRS,
            &format!("{pair} {other}"),
            &format!("{other}\n\n{pair}\n"),
        )
        .await;
    }
}

/// An axiom with annotations, or a declaration that waits for the label of an
/// individual, is no exception.
#[tokio::test]
async fn pairs_and_declarations_can_mention_anonymous_individuals() {
    let text = "SameIndividual(ex:a _:x) DifferentIndividuals(_:x _:y) ClassAssertion(ex:C _:x)
        SameIndividual(ex:b _:x) Declaration(Annotation(ex:note _:y) NamedIndividual(ex:b))
        DisjointClasses(Annotation(ex:note _:y) ex:A ex:B) Declaration(Class(ex:B))";
    let document = Document::axioms(text).await;
    let usual = document.order().await.text().await;
    let ordered = document.order_by(&sorter(64 << 20), PAIRS).await;
    let mut groups = Vec::new();
    for part in &ordered.parts {
        let OntologyPart::Axiom(axiom) = part.part() else {
            panic!("an axiom")
        };
        if !matches!(**axiom, Axiom::Declaration { .. }) {
            groups.push(part.group().clone());
        }
    }
    assert_eq!(
        groups[..2],
        [Group::Entity(ex("B")), Group::Entity(ex("b"))]
    );
    assert!(matches!(groups[2], Group::Individual(_)));
    assert_eq!(groups[3..], [Group::General, Group::General]);
    // The labels, and so the axioms, are the same as in the usual order.
    let lines = |text: &str| {
        let mut lines: Vec<_> = text.lines().filter(|it| !it.is_empty()).collect();
        lines.sort_unstable();
        lines.join("\n")
    };
    assert_eq!(lines(&ordered.text().await), lines(&usual));
}

#[tokio::test]
async fn copies_of_a_pair_become_one_with_all_comments() {
    check_with(
        PAIRS,
        "Declaration(Class(ex:B))
        # One.
        DisjointClasses(ex:A ex:B)",
        "Declaration(Class(ex:B))\n# One.\nDisjointClasses(ex:A ex:B)\n",
    )
    .await;
    let document = Document::axioms(
        "# One.\nDisjointClasses(ex:A ex:B)\n# Two.\nDisjointClasses(ex:B ex:A ex:B)
        Declaration(Class(ex:B)) Declaration(Class(ex:B))",
    )
    .await;
    let ordered = document.order_by(&sorter(64 << 20), PAIRS).await;
    assert_eq!(
        ordered.text().await,
        "Declaration(Class(ex:B))\n# One.\n# Two.\nDisjointClasses(ex:A ex:B)\n"
    );
    assert_eq!(ordered.repetitions.parts.count(), 2);
}

/// The names are declared after all pairs that mention them, and the sorts have
/// a small part of the memory that the axioms take.
#[tokio::test]
async fn a_million_declarations_can_follow_the_pairs() {
    const COUNT: usize = 1_000_000;
    const PAIR_EVERY: usize = 10;
    let name = |n: usize| ex(&format!("C{n:07}"));
    let mut stage = OrderingStage::open_with(&sorter(32 << 20), OrderingLimits::default(), PAIRS)
        .await
        .unwrap();
    let mut insert = async |axiom: Axiom| {
        let part = OntologyPart::Axiom(Box::new(axiom));
        stage.insert(part, PartComments::default()).await.unwrap();
    };
    // The numbers that are divided by three are not declared.
    for first in (0..COUNT).rev().step_by(PAIR_EVERY) {
        let pair = [first, (first + 1) % COUNT].map(|n| ClassExpression::named(name(n)));
        insert(Axiom::disjoint_classes(pair.into()).unwrap()).await;
    }
    for n in (0..COUNT).rev().filter(|n| n % 3 != 0) {
        insert(Axiom::declaration(Entity::class(name(n)))).await;
    }
    let mut ontology = stage.finish().await.unwrap();
    let (mut declared, mut pairs) = (0, 0);
    while let Some(part) = ontology.next_part().await.unwrap() {
        let OntologyPart::Axiom(axiom) = part.part() else {
            panic!("an axiom")
        };
        let Axiom::DisjointClasses { classes, .. } = &**axiom else {
            declared += 1;
            continue;
        };
        pairs += 1;
        let names = classes.iter().map(|class| match class {
            ClassExpression::Named(iri) => iri,
            _ => panic!("a name"),
        });
        let is_declared = |iri: &str| {
            let number = iri.rsplit('C').next().unwrap();
            number.parse::<usize>().unwrap() % 3 != 0
        };
        let first = names.into_iter().find(|iri| is_declared(iri.as_str()));
        let group = first.map_or(Group::General, |iri| Group::Entity(iri.clone()));
        assert_eq!(*part.group(), group);
    }
    assert_eq!(declared, (0..COUNT).filter(|n| n % 3 != 0).count());
    assert_eq!(pairs, COUNT / PAIR_EVERY);
}

#[tokio::test]
async fn a_key_stands_with_the_axioms_about_its_class() {
    let axioms = "HasKey(ex:A (ex:p) ()) FunctionalObjectProperty(ex:A) ClassAssertion(ex:C ex:A)
        DatatypeDefinition(ex:A xsd:string) DisjointUnion(ex:A ex:B ex:C) SubClassOf(ex:A ex:B)
        Declaration(Class(ex:A)) FunctionalDataProperty(ex:A)
        HasKey(ObjectHasSelf(ex:p) (ex:p) ())";
    check_with(
        KEYS,
        axioms,
        "Declaration(Class(ex:A))
SubClassOf(ex:A ex:B)
DisjointUnion(ex:A ex:B ex:C)
HasKey(ex:A (ex:p) ())
FunctionalObjectProperty(ex:A)
FunctionalDataProperty(ex:A)
DatatypeDefinition(ex:A xsd:string)
ClassAssertion(ex:C ex:A)

HasKey(ObjectHasSelf(ex:p) (ex:p) ())
",
    )
    .await;
    check(
        axioms,
        "Declaration(Class(ex:A))
SubClassOf(ex:A ex:B)
DisjointUnion(ex:A ex:B ex:C)
FunctionalObjectProperty(ex:A)
FunctionalDataProperty(ex:A)
DatatypeDefinition(ex:A xsd:string)
HasKey(ex:A (ex:p) ())
ClassAssertion(ex:C ex:A)

HasKey(ObjectHasSelf(ex:p) (ex:p) ())
",
    )
    .await;
}

/// The annotations stay in front of it, as many as there are.
#[tokio::test]
async fn a_disjoint_union_comes_before_the_other_axioms_about_its_class() {
    let axioms = "HasKey(ex:A (ex:p) ()) DisjointClasses(ex:A ex:D) EquivalentClasses(ex:A ex:C)
        SubClassOf(ex:A ex:B) DisjointUnion(ex:A ex:Y ex:X) DisjointUnion(ex:A ex:B ex:C)
        DisjointUnion(Annotation(ex:note \"b\") ex:A ex:B ex:C) Declaration(Class(ex:A))
        FunctionalObjectProperty(ex:A) AnnotationAssertion(ex:note ex:A \"a\")
        AnnotationAssertion(ex:zeta ex:A \"z\")";
    let start = "Declaration(Class(ex:A))
AnnotationAssertion(ex:note ex:A \"a\")
AnnotationAssertion(ex:zeta ex:A \"z\")
";
    let unions = "DisjointUnion(ex:A ex:B ex:C)
DisjointUnion(Annotation(ex:note \"b\") ex:A ex:B ex:C)
DisjointUnion(ex:A ex:X ex:Y)
";
    let others = "SubClassOf(ex:A ex:B)
EquivalentClasses(ex:A ex:C)
DisjointClasses(ex:A ex:D)
";
    let key = "HasKey(ex:A (ex:p) ())\n";
    let property = "FunctionalObjectProperty(ex:A)\n";
    check_with(
        UNIONS,
        axioms,
        &[start, unions, others, property, key].concat(),
    )
    .await;
    check_with(
        UNIONS.with_keys_among_classes(),
        axioms,
        &[start, unions, others, key, property].concat(),
    )
    .await;
    check(axioms, &[start, others, unions, property, key].concat()).await;
}

/// Its comments go with it, and an anonymous individual keeps its label.
#[tokio::test]
async fn a_disjoint_union_takes_its_comments_along() {
    let text = "SubClassOf(ex:A ex:B)
        # Above.
        DisjointUnion(Annotation(ex:note _:x) ex:A ex:B ex:C) # Beside.
        # About the last.
        EquivalentClasses(ex:A ex:C)
        AnnotationAssertion(ex:note ex:A _:x) AnnotationAssertion(ex:note _:x \"x\")";
    let document = Document::axioms(text).await;
    let usual = document.order().await.text().await;
    let ordered = document.order_by(&sorter(64 << 20), UNIONS).await;
    let text = ordered.text().await;
    let (_, rest) = text.split_once("\n# Above.\nDisjointUnion(").unwrap();
    let (union, rest) = rest.split_once('\n').unwrap();
    assert!(union.ends_with(" ex:A ex:B ex:C) # Beside."), "{text}");
    assert!(
        rest.starts_with(
            "SubClassOf(ex:A ex:B)\n# About the last.\nEquivalentClasses(ex:A ex:C)\n"
        ),
        "{text}"
    );
    let lines = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(lines(&text), lines(&usual));
}

/// With both choices, a pair has its place among the axioms of its group.
#[tokio::test]
async fn the_choices_go_together() {
    check_with(
        PAIRS.with_keys_among_classes(),
        "HasKey(ex:B (ex:p) ()) DisjointClasses(ex:A ex:B) InverseObjectProperties(ex:A ex:B)
        Declaration(Class(ex:B)) Declaration(ObjectProperty(ex:B)) SubClassOf(ex:B ex:C)",
        "Declaration(Class(ex:B))
Declaration(ObjectProperty(ex:B))
SubClassOf(ex:B ex:C)
DisjointClasses(ex:A ex:B)
HasKey(ex:B (ex:p) ())
InverseObjectProperties(ex:A ex:B)
",
    )
    .await;
}

/// Only an axiom about two different names, or individuals, is a pair.
#[tokio::test]
async fn repeated_pairs_are_counted_apart() {
    for (axiom, is_pair) in [
        ("DisjointClasses(ex:A ex:B)", true),
        ("InverseObjectProperties(ex:p ex:q)", true),
        ("EquivalentDataProperties(ex:d ex:e)", true),
        ("SameIndividual(ex:a _:x)", true),
        ("DifferentIndividuals(_:x _:y)", true),
        ("DisjointClasses(ex:A ex:A)", false),
        ("SameIndividual(_:x _:x)", false),
        ("DisjointClasses(ex:A ex:B ex:C)", false),
        ("EquivalentClasses(ex:A ObjectHasSelf(ex:p))", false),
        ("InverseObjectProperties(ex:p ObjectInverseOf(ex:q))", false),
        ("SubClassOf(ex:A ex:B)", false),
        ("Declaration(Class(ex:A))", false),
    ] {
        let document = Document::axioms(&format!("{axiom} {axiom} {axiom}")).await;
        let repetitions = document.order().await.repetitions;
        let counts = [repetitions.parts, repetitions.pairs, repetitions.others];
        let expected = if is_pair { [2, 2, 0] } else { [2, 0, 2] };
        assert_eq!(counts.map(|it| it.count()), expected, "{axiom}");
    }
}
