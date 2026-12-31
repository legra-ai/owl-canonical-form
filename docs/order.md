---
title: The order
nav_order: 3
permalink: /order/
---

# The order

```text
Ontology(<http://example.org/tea> <http://example.org/tea-2>
Import(<http://example.org/pots>)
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
by IRI, and the annotations of the ontology. Then every entity has a group, and
after them every [anonymous individual](#anonymous-individuals). The axioms that
are not about one of these are the last group.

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
| `ClassAssertion(ex:Teapot _:x)` | the individual: `_:x` |
| `ObjectPropertyAssertion(ex:owns ex:ann _:x)` | the source: `ex:ann` |
| `SameIndividual(_:x ex:mine)` | the name: `ex:mine` |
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
- Values are IRIs first, then literals, and then anonymous individuals. Literals
  compare by text, then by language, where none comes first, and then by
  datatype.
- Among individuals, names come before anonymous ones, which follow by label.
- The annotations of an axiom are a set as well, at every depth.

These stay as they are, because their order means something: the members of a
property chain, and the properties of `DataSomeValuesFrom` and
`DataAllValuesFrom`.

The crate changes no name and no literal. Two literals that differ only in how
they are spelled, such as `"tea"@en` and `"tea"@EN`, both stay.

## Anonymous individuals

```text
AnnotationAssertion(rdfs:seeAlso _:genid2147484733 ex:issue-259)
AnnotationAssertion(rdfs:seeAlso _:cde20de55134cf1b3 ex:issue-259)
```

The label of an anonymous individual means nothing, and many programs write
another one each time. So the crate gives it a label that follows from the
ontology: a `c` and 16 hexadecimal digits, the start of a hash of what the
individual says.

**What it says** are the assertions about it: its classes, its properties and
its annotations. If one of these mentions another anonymous individual, what
that one says counts too. Nothing else changes the label: not an axiom that only
mentions the individual, and not an annotation on one of the assertions. So a
change in one place does not give the rest of the document new labels.

**Two that say the same** have the same hash. The second one gets `-2` after its
label, and so on. Which one is second follows from all axioms that mention them,
and from the individuals that are connected with them by such axioms. If nothing
in the ontology tells two of them apart, they can be swapped without a
difference to any axiom. Only their comments could show it, so then the one
whose label comes first in the source stays the first.

The labels are found with
[rdf-canonical-form](https://legra-ai.github.io/rdf-canonical-form/order/), which
gives them to the blank nodes of RDF.

### The same label as in RDF

An assertion is one statement in RDF. So an individual has the same 16 digits in
N-Triples as in the functional syntax, if both documents are formatted with these
crates. This holds as long as the individual, and those that it refers to, have
nothing but assertions with names, literals and other individuals. Annotations
on the assertions make no difference, and
`ObjectPropertyAssertion(ObjectInverseOf(ex:made) _:x _:y)` counts as what it is
in RDF: `_:y ex:made _:x`.

The label can differ from the one in RDF in these cases:

| Axiom | Why |
| --- | --- |
| `ClassAssertion(ObjectUnionOf(…) _:x)` | In RDF the expression is a tree of blank nodes, with its operands in a list. Here it is one value, in which the order of the operands means nothing. |
| `SameIndividual(_:x _:y)` | In RDF this is `_:x owl:sameAs _:y`, or the other way round. So one of the two says it, and which one depends on the order in the source. Here neither does. |
| `DifferentIndividuals(_:x _:y)` | The same with `owl:differentFrom`. With three operands or more, RDF has a node of its own for the axiom, and the label is the same. |
| `SameIndividual(ex:mine _:x)` and `DifferentIndividuals(ex:mine _:x)` | The label is the same if the document in RDF has the name as the subject. |

The number after equal labels can differ as well.

Turtle nests most blank nodes where they are used, and shows no label for them.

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
  stands on its own. [Another order](#for-a-syntax-with-frames) puts it in a frame
  that is there.
- Some axioms have no place in that syntax at all: a `SubClassOf` or `HasKey`
  whose subject is an expression, an annotated declaration, and the domain,
  range or characteristic of an inverse property. A writer has to refuse them.

## For a syntax with frames

This ontology declares the teapot, but not the jug, which another ontology does:

```text
DisjointClasses(ex:Jug ex:Teapot)

Declaration(Class(ex:Teapot))
SubClassOf(ex:Teapot ex:Pot)
```

The first axiom is about the jug, but a frame for the jug would declare it. A
writer can choose another order in `OrderingRules`, and open the stage with
`OrderingStage::open_with`. Without a choice, the order is the one above.

**`with_pairs_by_declaration`** puts a symmetric axiom with two operands in the
group of the first one that the ontology declares:

```text
Declaration(Class(ex:Teapot))
SubClassOf(ex:Teapot ex:Pot)
DisjointClasses(ex:Jug ex:Teapot)
```

- The declaration has to be of the kind that the axiom is about. For
  `DisjointClasses` that is a class, and for `SameIndividual` an individual.
- If the ontology declares neither operand, the axiom is in the last group.
- The declaration can come after the axiom.

**`with_keys_among_classes`** makes a difference if an IRI names a class and also
a property or a datatype. `HasKey` is about the class, so it stands with the
other axioms about the class, before those about the property:

```text
SubClassOf(ex:Weight ex:Quality)
HasKey(ex:Weight () (ex:grams))
FunctionalDataProperty(ex:Weight)
```

Without it, the last two are the other way round.

**`with_disjoint_unions_first`** puts `DisjointUnion` before the other axioms
about its class, directly behind the declaration and the annotations:

```text
Declaration(Class(ex:Pot))
AnnotationAssertion(rdfs:label ex:Pot "pot")
DisjointUnion(ex:Pot ex:Jug ex:Teapot)
SubClassOf(ex:Pot ex:Ware)
```

Without it, the last two are the other way round. Versions 4.5.29 and 5.5.1 of
the OWL API, the library in Protégé, do not open a file in Manchester syntax with
`DisjointUnionOf:` behind another clause of its frame. Version 5.1.20 does.
