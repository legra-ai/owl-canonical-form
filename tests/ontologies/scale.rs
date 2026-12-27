//! Large and deep axioms.

use {
    crate::support::{Document, Random, ex, sorter},
    owl_canonical_form::{OntologyPart, OrderingLimits, OrderingStage, PartComments},
    owl_structural_model::{
        Annotation, AnnotationValue, Axiom, AxiomAnnotations, BlankNodeId, ClassExpression,
        DataRange, Entity, Individual, ObjectPropertyExpression, UnaryDataRange,
    },
    std::fmt::Write as _,
};

/// Comparing every operand with every other one would take hours.
#[tokio::test]
async fn a_set_with_very_many_operands_is_sorted_in_time() {
    let mut names: Vec<usize> = (0..300_000).map(|n| 1_000_000 + n % 200_000).collect();
    Random::new(7).shuffle(&mut names);
    let class = |n: usize| ClassExpression::named(ex(&format!("C{n}")));
    let axiom = Axiom::disjoint_classes(names.into_iter().map(class).collect()).unwrap();
    let ordered = Document::of([axiom.clone(), axiom]).order().await;
    assert_eq!(ordered.repetitions.parts.count(), 1);
    assert_eq!(ordered.repetitions.operands.count(), 2 * 100_000);
    let OntologyPart::Axiom(axiom) = ordered.parts[0].part() else {
        panic!("an axiom")
    };
    let Axiom::DisjointClasses { classes, .. } = &**axiom else {
        panic!("the axiom")
    };
    assert_eq!(classes.len(), 200_000);
    let names = classes.iter().map(|class| match class {
        ClassExpression::Named(iri) => iri.as_str(),
        _ => panic!("a name"),
    });
    assert!(names.is_sorted());
}

fn individual(label: String) -> Individual {
    Individual::Anonymous(BlankNodeId::try_new(ex("document"), label).unwrap())
}

/// Rings of four individuals. Every tenth ring is the same as many others, so
/// they need numbers. The sorts have less memory than the axioms take.
#[tokio::test]
async fn very_many_anonymous_individuals_have_labels() {
    const COUNT: usize = 100_000;
    let axioms = |name: &dyn Fn(usize) -> String| {
        let axioms = (0..COUNT).flat_map(|n| {
            let ring = n / 4;
            let next = ring * 4 + (n + 1) % 4;
            let class = if ring % 10 == 0 { 0 } else { ring };
            let class = ClassExpression::named(ex(&format!("C{class}")));
            let next = Axiom::object_property_assertion(
                ObjectPropertyExpression::named(ex("next")),
                individual(name(n)),
                individual(name(next)),
            );
            [Axiom::class_assertion(class, individual(name(n))), next]
        });
        Document::of(axioms)
    };
    let mut texts = Vec::new();
    let random = &mut Random::new(5);
    for name in [|n| format!("x{n}"), |n| format!("y{}", COUNT - n)] {
        let document = axioms(&name).shuffled(random);
        let mut stage = OrderingStage::open(&sorter(32 << 20), OrderingLimits::default())
            .await
            .unwrap();
        for (part, comments) in document.0 {
            stage.insert(part, comments).await.unwrap();
        }
        let mut ontology = stage.finish().await.unwrap();
        let (mut groups, mut parts, mut text) = (0, 0, String::new());
        while let Some(part) = ontology.next_part().await.unwrap() {
            groups += usize::from(part.starts_group());
            parts += 1;
            writeln!(text, "{:?}", part.part()).unwrap();
        }
        assert_eq!((groups, parts), (COUNT, 2 * COUNT));
        texts.push(text);
    }
    // Not `assert_eq!`, which would print both.
    let is_equal = texts[0] == texts[1];
    assert!(is_equal);
}

/// In a thread with the stack of the main thread of a Windows program.
fn order_on_a_small_stack(make: impl Fn() -> Axiom + Send + 'static) {
    let run = move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            // A clone of an expression takes more stack than its order.
            let mut stage = OrderingStage::open(&sorter(64 << 20), OrderingLimits::default())
                .await
                .unwrap();
            for _ in 0..2 {
                let part = OntologyPart::Axiom(Box::new(make()));
                let inserted = Box::pin(stage.insert(part, PartComments::default()));
                inserted.await.unwrap();
            }
            let mut ontology = Box::pin(stage.finish()).await.unwrap();
            assert!(Box::pin(ontology.next_part()).await.unwrap().is_some());
            assert!(Box::pin(ontology.next_part()).await.unwrap().is_none());
            assert_eq!(ontology.repetitions().parts.count(), 1);
        });
    };
    let thread = std::thread::Builder::new().stack_size(1 << 20);
    thread.spawn(run).unwrap().join().unwrap();
}

/// The value that comes from wrapping `value` as often as the depth allows.
fn deepest<T>(value: T, wrap: impl Fn(T) -> T) -> T {
    (1..OrderingLimits::MAX_DEPTH).fold(value, |value, _| wrap(value))
}

#[test]
fn the_deepest_class_expressions_fit_on_a_small_stack() {
    fn name() -> ClassExpression {
        ClassExpression::named(ex("A"))
    }
    order_on_a_small_stack(|| {
        let wrap = |class| ClassExpression::ObjectComplementOf(Box::new(class));
        Axiom::sub_class_of(name(), deepest(name(), wrap))
    });
    order_on_a_small_stack(|| {
        let wrap = |class| ClassExpression::object_union_of(vec![name(), class]).unwrap();
        Axiom::sub_class_of(name(), deepest(name(), wrap))
    });
}

#[test]
fn the_deepest_expressions_with_individuals_fit_on_a_small_stack() {
    fn is(node: &str) -> ClassExpression {
        ClassExpression::ObjectHasValue {
            property: ObjectPropertyExpression::named(ex("p")),
            individual: individual(node.to_owned()),
        }
    }
    order_on_a_small_stack(|| {
        let wrap = |class| ClassExpression::object_union_of(vec![is("a"), class]).unwrap();
        Axiom::class_assertion(deepest(is("b"), wrap), individual("a".to_owned()))
    });
}

#[test]
fn the_deepest_data_range_fits_on_a_small_stack() {
    order_on_a_small_stack(|| {
        let name = || DataRange::datatype(ex("D"));
        let wrap = |range| DataRange::data_union_of(vec![name(), range]).unwrap();
        let range = UnaryDataRange::try_new(deepest(name(), wrap)).unwrap();
        Axiom::data_property_range(ex("d"), range)
    });
}

#[test]
fn the_deepest_annotation_fits_on_a_small_stack() {
    order_on_a_small_stack(|| {
        let note = || Annotation::new(ex("note"), AnnotationValue::Iri(ex("A")));
        let wrap = |it| note().with_annotations(AxiomAnnotations::new(vec![note(), it]));
        let annotations = AxiomAnnotations::new(vec![deepest(note(), wrap)]);
        Axiom::declaration(Entity::class(ex("A"))).with_annotations(annotations)
    });
}
