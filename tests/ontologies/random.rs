//! Properties of the order of small random ontologies, dense in repetitions.

use {
    crate::support::{Document, Random, ex},
    owl_structural_model::{Axiom, ClassExpression, ObjectPropertyExpression, OwlLiteral},
    proptest::prelude::{ProptestConfig, any, proptest},
};

struct Generator(Random);

impl Generator {
    fn property(&mut self) -> ObjectPropertyExpression {
        let iri = ex(["p", "q"][self.0.below(2)]);
        match self.0.below(3) {
            0 => ObjectPropertyExpression::inverse_of(iri),
            _ => ObjectPropertyExpression::named(iri),
        }
    }

    fn classes(&mut self, depth: usize) -> Vec<ClassExpression> {
        let count = 2 + self.0.below(3);
        (0..count).map(|_| self.class(depth)).collect()
    }

    fn class(&mut self, depth: usize) -> ClassExpression {
        let form = if depth == 0 { 0 } else { self.0.below(6) };
        match form {
            0 | 1 => ClassExpression::named(ex(["A", "B", "C"][self.0.below(3)])),
            2 => ClassExpression::object_union_of(self.classes(depth - 1)).unwrap(),
            3 => ClassExpression::object_intersection_of(self.classes(depth - 1)).unwrap(),
            4 => ClassExpression::ObjectSomeValuesFrom {
                property: self.property(),
                filler: Box::new(self.class(depth - 1)),
            },
            _ => ClassExpression::DataHasValue {
                property: ex("d"),
                value: OwlLiteral::string(["", "a", "a\0", "a\u{1}", "ab"][self.0.below(5)]),
            },
        }
    }

    fn axiom(&mut self) -> Axiom {
        match self.0.below(4) {
            0 => Axiom::equivalent_classes(self.classes(2)).unwrap(),
            1 => Axiom::disjoint_classes(self.classes(1)).unwrap(),
            2 => Axiom::disjoint_union(ex("A"), self.classes(1)).unwrap(),
            _ => Axiom::sub_class_of(self.class(2), self.class(2)),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    #[test]
    fn the_result_depends_on_the_ontology_alone(seed in any::<u64>()) {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let mut generator = Generator(Random::new(seed));
            let axioms: Vec<Axiom> = (0..20).map(|_| generator.axiom()).collect();
            let document = Document::of(axioms);
            let ordered = document.order().await;
            let text = ordered.text().await;
            let parts = ordered.parts.len() as u64 + ordered.repetitions.parts.count();
            assert_eq!(parts, document.0.len() as u64);

            for part in &document.0 {
                let alone = Document(vec![part.clone()]).order().await.text().await;
                assert!(text.contains(&alone));
            }
            let again = ordered.into_document();
            assert_eq!(again.order().await.text().await, text);
            let shuffled = document.shuffled(&mut generator.0);
            assert_eq!(shuffled.order().await.text().await, text);
        });
    }
}
