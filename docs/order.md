---
title: The order
nav_order: 3
permalink: /order/
---

# The order

```text
Ontology(ex:tea ex:tea-2
Import(ex:pots)
Annotation(rdfs:label "Tea")

Declaration(Class(ex:Teapot))
AnnotationAssertion(rdfs:label ex:Teapot "teapot"@en)
AnnotationAssertion(skos:editorialNote ex:Teapot "Sold out.")
SubClassOf(ex:Teapot ex:Pot)
EquivalentClasses(ex:Teapot ObjectSomeValuesFrom(ex:pours ex:Tea))

Declaration(ObjectProperty(ex:pours))
FunctionalObjectProperty(ex:pours)

DisjointClasses(ex:Cup ex:Jug ex:Teapot)
)
```

The header comes first: the IRI of the ontology and of its version, the imports
by IRI, and the annotations of the ontology. Then every entity has a group. The
axioms that are not about one named entity are the last group.

Text compares by Unicode code point, and IRIs as full IRIs. So
`skos:Concept` comes after `ex:Teapot`, not because `s` comes after `e`, but
because `http://www.w3.org/…` comes after `http://example.org/…`. Another choice
of prefixes does not change the order.

## Which group an axiom is in

| Axiom | Group |
| --- | --- |
| `SubClassOf(ex:Teapot …)` | its subject: `ex:Teapot` |
| `ClassAssertion(ex:Teapot ex:mine)` | the individual: `ex:mine` |
| `ObjectPropertyAssertion(ex:owns ex:ann ex:mine)` | the source: `ex:ann` |
| `EquivalentClasses(ex:Teapot ex:Theepot)` | the first of its two names: `ex:Teapot` |
| `DisjointClasses(ex:Cup ex:Jug ex:Teapot)` | the last group: it has three operands |
| `SubClassOf(ObjectUnionOf(…) ex:Pot)` | the last group: its subject has no name |
| `ObjectPropertyDomain(ObjectInverseOf(ex:pours) …)` | the last group: its subject has no name |
| `SubObjectPropertyOf(ObjectPropertyChain(…) ex:pours)` | the superproperty: `ex:pours` |

The groups are in the order of their IRIs. If one IRI is the name of a class and
of an individual, it has one group for both.

## In a group

1. Declarations: class, datatype, object property, data property, annotation
   property, individual.
2. Annotation assertions: `rdfs:label`, then `rdfs:comment`, then the other
   properties by IRI. This is also the order of
   [rdf-canonical-form](https://legra-ai.github.io/rdf-canonical-form/order/)
   for the same annotations in RDF.
3. The other axioms, in the order in which the
   [OWL specification](https://www.w3.org/TR/owl2-syntax/) introduces them:
   first about classes, then object properties, data properties, datatypes,
   keys, individuals and annotation properties.

Two axioms of the same kind compare operand by operand, and then by their
annotations. One without annotations comes first.

## Operands

The specification says that an association is a set, unless it is marked as
ordered. The operands of a set are sorted:

```text
ObjectIntersectionOf(ObjectSomeValuesFrom(ex:pours ex:Tea) ex:Pot ex:Gift)
ObjectIntersectionOf(ex:Gift ex:Pot ObjectSomeValuesFrom(ex:pours ex:Tea))
```

- Names come before expressions. Expressions follow in the order of the
  specification, and compare operand by operand.
- Cardinalities compare as numbers: 2 comes before 10.
- Values are IRIs first and then literals. Literals compare by text, then by
  language, where none comes first, and then by datatype.
- The annotations of an axiom are a set as well, at every depth.

These stay as they are, because their order means something: the members of a
property chain, and the properties of `DataSomeValuesFrom` and
`DataAllValuesFrom`.

The crate changes no name and no literal. Two literals that differ only in how
they are spelled, such as `"tea"@en` and `"tea"@EN`, both stay.

## Comments

A comment stands with its axiom, wherever that goes. If the axiom comes more
than once in the source, it keeps the comments of all its copies, in the order
of the source. Comments make no difference to the order.

## In each syntax

The functional syntax, OWL/XML and OWL/JSON have one item for each axiom, so
their documents follow this order exactly.

The Manchester syntax has a *frame* for each entity instead, with the axioms
about it as clauses. A writer can follow the order of the groups, and of the
axioms in them, but differs in these points:

- An IRI that is a class and an individual has two frames. A writer that keeps
  the order opens the frame of the class, and then that of the individual, as
  often as the axioms ask for it.
- A declaration is the start of a frame, not an axiom of its own. So the frame
  of an entity also declares it.
- An axiom with two names, such as `EquivalentClasses(ex:Teapot ex:Theepot)`, is
  a clause in the frame of the first one only if that frame is open. Otherwise it
  stands on its own.
- Some axioms have no place in that syntax at all: a `SubClassOf` or `HasKey`
  whose subject is an expression, an annotated declaration, and the domain,
  range or characteristic of an inverse property. A writer has to refuse them.
