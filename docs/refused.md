---
title: What is left out or refused
nav_order: 4
permalink: /refused/
---

# What is left out or refused

## Repetitions

An axiom that comes twice is written once. So is an operand that comes twice in a
set:

```text
DisjointClasses(ex:Cup ex:Cup ex:Jug)
DisjointClasses(ex:Cup ex:Jug)
```

Both lines are the same axiom. The
[OWL specification, section 2.1](https://www.w3.org/TR/2012/REC-owl2-syntax-20121211/#Structural_Specification)
says about these operands: "By default, all associations are sets; that is, the
objects in them are unordered and repetitions are disallowed." Section 2.1 also
says that a document need not be free of duplicates, and that "Duplicates SHOULD
be eliminated" when it is read.

But not every program does that. One that takes the operands pair by pair reads
the first line as "no cup is a cup", so that there can be no cups. If your
ontology has such an axiom, look at what was meant. `OrderedOntology::repetitions`
therefore counts three things apart:

| Count | What came more than once |
| --- | --- |
| `parts` | axioms, imports and annotations of the ontology |
| `operands` | operands of a set in one axiom |
| `annotations` | annotations of one axiom, or of one annotation |

Each has a `count`, and the position of the `first` one if you gave the parts
with `OrderingStage::insert_at`. A program can then point to the line.

In a syntax with frames, such as the Manchester syntax, many programs write
`DisjointClasses(ex:Cup ex:Jug)` in the frame of the cup and in that of the jug.
That is a habit, not a mistake. So the `parts` are also counted in two groups:
`pairs` are axioms about two names, and `others` are the rest. A program that
reads such a syntax can report only the `others`.

The syntax needs two operands in `DisjointClasses(ex:Cup ex:Cup)`, so there the
name is written twice and is not counted.

Two axioms that differ in their annotations are two axioms, and both stay. In a
property chain a repeated member means something, so it stays too.

## What is refused

Each of these is a variant of `OrderingError`.

- **A second ontology** (`SecondHeader`). A stage takes one ontology. The same
  header twice is a repetition.
- **An axiom that is too large or too deep** (`Budget`). See [Memory](memory.md).
- **Anonymous individuals that take too long to tell apart** (`Budget`). This is
  rare: it takes a dozen or more that all refer to each other in the same way.

SWRL rules are not OWL axioms, and `owl-structural-model` has no type for them. A
reader refuses them before they come here.
