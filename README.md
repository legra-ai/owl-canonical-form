# owl-canonical-form

This crate puts the axioms of an [OWL 2](https://www.w3.org/TR/owl2-overview/)
ontology in one fixed order, so that a writer gives the same document for the
same ontology. A small change to the ontology is then a small change to its
document.

[![crates.io](https://img.shields.io/crates/v/owl-canonical-form.svg)](https://crates.io/crates/owl-canonical-form)
[![Documentation](https://docs.rs/owl-canonical-form/badge.svg)](https://docs.rs/owl-canonical-form)
[![CI](https://github.com/legra-ai/owl-canonical-form/actions/workflows/ci.yml/badge.svg)](https://github.com/legra-ai/owl-canonical-form/actions/workflows/ci.yml)
[![License](https://img.shields.io/crates/l/owl-canonical-form.svg)](https://github.com/legra-ai/owl-canonical-form#license)

These axioms, for example, are in no particular order:

```text
DisjointClasses(ex:Teapot ex:Jug ex:Cup)
SubClassOf(ex:Teapot ex:Pot)
AnnotationAssertion(skos:editorialNote ex:Teapot "Sold out.")
Declaration(Class(ex:Teapot))
```

In canonical order, everything about the teapot stands together:

```text
Declaration(Class(ex:Teapot))
AnnotationAssertion(skos:editorialNote ex:Teapot "Sold out.")
SubClassOf(ex:Teapot ex:Pot)

DisjointClasses(ex:Cup ex:Jug ex:Teapot)
```

- `OrderingStage` takes the header, the imports, the annotations and the axioms
  of an ontology, in any order.
- `OrderedOntology` returns them as a stream in canonical order. Each of them
  comes once, and says whether a new group starts with it.

`OntologyPart::iris` shows the IRIs of a part, so that a writer knows which
prefixes the document needs.

Comments go along. Each belongs to an axiom, and comes back with it.

The crate reads and writes no syntax. It works with the types of
[owl-structural-model](https://crates.io/crates/owl-structural-model), so the
order is the same for the functional syntax, OWL/XML, OWL/JSON and the
Manchester syntax. Ontologies larger than memory are sorted on disk.

Anonymous individuals such as `_:x` get a new label, made from what the ontology
says about them. So the result does not depend on the labels in the source.

## Guides

- [Getting started](https://legra-ai.github.io/owl-canonical-form/getting-started/)
- [The order](https://legra-ai.github.io/owl-canonical-form/order/)
- [What is left out or refused](https://legra-ai.github.io/owl-canonical-form/refused/)
- [Memory](https://legra-ai.github.io/owl-canonical-form/memory/)

## License

Apache License, Version 2.0.
