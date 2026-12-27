---
title: Getting started
nav_order: 2
permalink: /getting-started/
---

# Getting started

## Add the dependency

```sh
cargo add owl-canonical-form owl-structural-model sort-governor
```

Axioms are values of `owl_structural_model::Axiom`. The sort runs in a
`sort_governor::SorterHandle`, which has the memory budget and the folder for
temporary files. Everything is `async` and needs a [Tokio](https://tokio.rs)
runtime.

## 1. Start a sorter

One sorter serves a whole program: all sorts share its budget.

<!-- excerpt of tests/example.rs -->
```rust
let sorter = SorterHandle::spawn(
    SorterConfig::default(),
    32,
    Arc::new(StaticPressure::new(256 * 1024 * 1024, 0)),
    std::env::temp_dir(),
);
```

The number 32 is how many files the sorts may have open at the same time.

## 2. Insert the parts of the ontology

They can come in any order, and more than once.

<!-- excerpt of tests/example.rs -->
```rust
let mut stage = OrderingStage::open(&sorter, OrderingLimits::default()).await?;
for axiom in axioms {
    let part = OntologyPart::Axiom(Box::new(axiom));
    stage.insert(part, PartComments::default()).await?;
}
```

`OntologyPart` also has the header, an import and an annotation of the ontology.

`PartComments` has the comments above a part and those beside it. A reader that
gives a comment as one *within* an axiom can put it above: the order of the
operands changes, so it has no place inside.

## 3. Read them in canonical order

<!-- excerpt of tests/example.rs -->
```rust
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
```

Where a new group starts, a writer can put an empty line. The operands of the
axiom are in canonical order too.

`repetitions` says how many parts and operands came more than once, and are
[written once](refused.md).

## Prefixes

The crate sees full IRIs only. Prefixes belong to a syntax, so the program that
writes the document chooses them and sorts them. They make no difference to the
order of the axioms.
