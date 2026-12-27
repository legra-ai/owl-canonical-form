//! The code that the documentation shows.

use std::{error::Error, sync::Arc};

use iri_rfc3987::Iri;
use owl_canonical_form::{OntologyPart, OrderingLimits, OrderingStage, PartComments};
use owl_structural_model::{Axiom, ClassExpression, Entity};
use sort_governor::{SorterConfig, SorterHandle, StaticPressure};

fn axioms() -> Vec<Axiom> {
    let name = |name: &str| Iri::parse_owned(format!("http://example.org/{name}")).unwrap();
    let class = |it: &str| ClassExpression::named(name(it));
    vec![
        Axiom::disjoint_classes(vec![class("Teapot"), class("Jug"), class("Cup")]).unwrap(),
        Axiom::sub_class_of(class("Teapot"), class("Pot")),
        Axiom::declaration(Entity::class(name("Teapot"))),
        Axiom::sub_class_of(class("Teapot"), class("Pot")),
    ]
}

#[tokio::test]
async fn an_ontology_is_read_in_document_order() -> Result<(), Box<dyn Error>> {
    let axioms = axioms();
    let mut lines = Vec::new();

    let sorter = SorterHandle::spawn(
        SorterConfig::default(),
        32,
        Arc::new(StaticPressure::new(256 * 1024 * 1024, 0)),
        std::env::temp_dir(),
    );

    let mut stage = OrderingStage::open(&sorter, OrderingLimits::default()).await?;
    for axiom in axioms {
        let part = OntologyPart::Axiom(Box::new(axiom));
        stage.insert(part, PartComments::default()).await?;
    }

    let mut ontology = stage.finish().await?;
    while let Some(part) = ontology.next_part().await? {
        if part.starts_group() {
            lines.push("a new group".to_owned());
        }
        if let OntologyPart::Axiom(axiom) = part.part() {
            lines.push(axiom.kind().functional_syntax_production().to_owned());
        }
    }
    let repetitions = ontology.repetitions();

    let expected = [
        "a new group",
        "Declaration",
        "SubClassOf",
        "a new group",
        "DisjointClasses",
    ];
    assert_eq!(lines, expected);
    assert_eq!(repetitions.parts.count(), 1);
    Ok(())
}
