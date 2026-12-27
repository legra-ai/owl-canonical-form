//! Small random ontologies, dense in anonymous individuals, under other names.

use {
    crate::support::{Document, Random},
    proptest::prelude::{ProptestConfig, any, proptest},
};

/// Axioms as text, in which an individual such as `_:n3_` can be renamed.
pub struct Axioms(pub Vec<String>);

impl Axioms {
    fn renamed(&self, random: &mut Random) -> Self {
        let mut names: Vec<usize> = (0..10).collect();
        random.shuffle(&mut names);
        let rename = |axiom: &String| {
            let names = names.iter().enumerate();
            names.fold(axiom.clone(), |axiom, (old, new)| {
                axiom.replace(&format!("_:n{old}_"), &format!("_:other{new}"))
            })
        };
        Self(self.0.iter().map(rename).collect())
    }

    async fn document(&self) -> Document {
        Document::axioms(&self.0.join("\n")).await
    }

    /// The text of the ontology, whatever the source is like.
    pub async fn check(&self) -> String {
        let ordered = self.document().await.order().await;
        let text = ordered.text().await;
        let again = ordered.into_document().order().await;
        assert_eq!(again.text().await, text);
        for seed in 0..8 {
            let random = &mut Random::new(seed);
            let other = self.renamed(random).document().await;
            assert_eq!(other.shuffled(random).order().await.text().await, text);
        }
        text
    }
}

struct Generator<'a>(&'a mut Random);

impl Generator<'_> {
    fn node(&mut self) -> String {
        match self.0.below(12) {
            0 => "ex:i".to_owned(),
            n => format!("_:n{}_", n % 6),
        }
    }

    fn nodes(&mut self) -> String {
        let count = 2 + self.0.below(2);
        (0..count)
            .map(|_| self.node())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn class(&mut self, depth: usize) -> String {
        match self.0.below(if depth == 0 { 3 } else { 5 }) {
            0 => "ex:A".to_owned(),
            1 => format!("ObjectHasValue(ex:p {})", self.node()),
            2 => format!("ObjectOneOf({})", self.nodes()),
            _ => format!(
                "ObjectUnionOf({} {})",
                self.class(depth - 1),
                self.class(depth - 1)
            ),
        }
    }

    fn axiom(&mut self) -> String {
        let note = match self.0.below(4) {
            0 => format!("Annotation(rdfs:label {}) ", self.node()),
            1 => "Annotation(rdfs:label \"1\") ".to_owned(),
            _ => String::new(),
        };
        match self.0.below(8) {
            0 => format!("DifferentIndividuals({note}{})", self.nodes()),
            1 => format!("SameIndividual({note}{})", self.nodes()),
            2 => format!("ClassAssertion({note}{} {})", self.class(1), self.node()),
            3 => format!("SubClassOf({note}{} {})", self.class(2), self.class(1)),
            4 => format!(
                "ObjectPropertyAssertion({note}ObjectInverseOf(ex:p) {} {})",
                self.node(),
                self.node()
            ),
            5 => format!(
                "AnnotationAssertion({note}rdfs:label {} {})",
                self.node(),
                self.node()
            ),
            _ => format!(
                "ObjectPropertyAssertion({note}ex:p {} {})",
                self.node(),
                self.node()
            ),
        }
    }
}

/// `n2` is in two sets and `n1` in a set and a value. The others are in one
/// place each, some of them deeper than others.
#[tokio::test]
async fn individuals_at_different_depths_have_one_order() {
    let axiom = "SubClassOf(Annotation(rdfs:label \"1\") \
                 ObjectUnionOf(\
                 ObjectUnionOf(ex:A ObjectOneOf(ex:i _:n2_)) \
                 ObjectUnionOf(ObjectOneOf(_:n1_ _:n4_) ObjectHasValue(ex:p _:n1_))) \
                 ObjectUnionOf(ObjectOneOf(_:n2_ _:n3_) ObjectOneOf(_:n5_ _:n6_)))";
    Axioms(vec![axiom.to_owned()]).check().await;
}

/// The two groups say the same in RDF. They differ only in whether the plain
/// assertion is there, beside one with the inverse property or an annotation.
#[tokio::test]
async fn a_plain_assertion_counts_beside_another_form_of_it() {
    let forms = [
        "ObjectPropertyAssertion(ObjectInverseOf(ex:p) TARGET SOURCE)",
        "ObjectPropertyAssertion(Annotation(rdfs:label \"1\") ex:p SOURCE TARGET)",
    ];
    for form in forms {
        let form = |source, target| form.replace("SOURCE", source).replace("TARGET", target);
        let axioms = [
            form("_:n0_", "_:n1_"),
            form("_:n2_", "_:n3_"),
            "ObjectPropertyAssertion(ex:p _:n2_ _:n3_)".to_owned(),
        ];
        Axioms(axioms.to_vec()).check().await;
    }
}

/// The names in an annotation are those of the source, so they must not decide
/// between the two assertions. What `_:n3_` and `_:n4_` say does.
#[tokio::test]
async fn names_in_an_annotation_make_no_difference() {
    for annotation in [
        "Annotation(rdfs:seeAlso VALUE)",
        "Annotation(Annotation(rdfs:seeAlso VALUE) rdfs:comment \"why\")",
        "Annotation(rdfs:comment \"why\") Annotation(rdfs:seeAlso VALUE)",
    ] {
        for assertion in [
            "ObjectPropertyAssertion(NOTE ex:p ONE ex:i)",
            "ObjectPropertyAssertion(NOTE ObjectInverseOf(ex:p) ex:i ONE)",
            "AnnotationAssertion(NOTE rdfs:label ONE \"one\")",
            "ClassAssertion(NOTE ObjectOneOf(ex:i ex:j) ONE)",
        ] {
            let assertion = |one: &str, value: &str| {
                let note = annotation.replace("VALUE", value);
                assertion.replace("NOTE", &note).replace("ONE", one)
            };
            let axioms = [
                assertion("_:n1_", "_:n3_"),
                assertion("_:n2_", "_:n4_"),
                "ClassAssertion(ex:A _:n3_)".to_owned(),
                "ClassAssertion(ex:B _:n4_)".to_owned(),
            ];
            let text = Axioms(axioms.to_vec()).check().await;
            assert!(text.contains("-2"), "both have one label:\n{text}");
        }
    }
}

/// Swapping both pairs of individuals changes nothing but the comments, so
/// these have to stay with their individuals when the result is ordered again.
#[tokio::test]
async fn comments_stay_with_individuals_that_can_be_swapped() {
    let properties = ["rdfs:label", "rdfs:comment", "ex:p", "ex:q"];
    let pairs = properties
        .iter()
        .flat_map(|it| properties.map(|noted| (it, noted)));
    for (property, noted) in pairs {
        let assertion = |subject: &str, value: &str, about: &str| {
            let note = format!("Annotation({noted} {about})");
            format!("AnnotationAssertion({note} {property} {subject} {value})")
        };
        let axioms = [
            format!("# one\n{}", assertion("_:n1_", "_:n2_", "_:n3_")),
            format!("# two\n{}", assertion("_:n4_", "_:n3_", "_:n2_")),
        ];
        let ordered = Axioms(axioms.to_vec()).document().await.order().await;
        let text = ordered.text().await;
        let again = ordered.into_document().order().await;
        assert_eq!(again.text().await, text);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Neither the names nor the order in the source make a difference. When
    /// the result is ordered again, every comment stays with its individual,
    /// also if nothing else tells it from another one.
    #[test]
    fn labels_depend_on_the_ontology_alone(seed in any::<u64>()) {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let random = &mut Random::new(seed);
            let count = 1 + random.below(9);
            let axioms: Vec<_> = (0..count).map(|_| Generator(random).axiom()).collect();
            let axioms = Axioms(axioms);
            let text = axioms.document().await.order().await.text().await;
            let other = axioms.renamed(random).document().await;
            assert_eq!(other.shuffled(random).order().await.text().await, text);

            let lines = axioms.0.iter().enumerate();
            let lines = lines.map(|(at, axiom)| format!("# comment {at}\n{axiom}"));
            let ordered = Axioms(lines.collect()).document().await.order().await;
            let text = ordered.text().await;
            let again = ordered.into_document().order().await;
            assert_eq!(again.text().await, text);
        });
    }
}
