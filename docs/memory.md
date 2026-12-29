---
title: Memory
nav_order: 5
permalink: /memory/
---

# Memory

The axioms are sorted by
[sort-governor](https://crates.io/crates/sort-governor). It keeps them in
memory while they fit in its budget, and in files in the folder you gave it when
they do not. Give it 16 MiB or more; with a much smaller budget it can fail with
an error instead of sorting more slowly.

Outside that budget, one axiom at a time is in memory, with its comments. While
the labels of [anonymous individuals](order.md#anonymous-individuals) are found,
one group of connected ones is in memory, with the axioms about them. Two of them
are connected if one axiom mentions both. `OrderingLimits` bounds all this.
Reaching a bound is an error for which `OrderingError::is_budget` is true, not a
wrong result.

| Bound | Default |
| --- | --- |
| Bytes of one axiom, with full IRIs and with the comments of all its copies | 64 MiB |
| Nesting depth of expressions and of annotations | 256, which is also the most |
| Bytes of one group of connected anonymous individuals | 64 MiB |
| Bytes hashed to find the labels of one group | 512 MiB |

The last bound is on work. If a dozen individuals all refer to each other in the
same way, the search has to try their permutations, and could take longer than
anyone can wait. Then the crate gives an error, and never a label that depends on
the source.

Axioms without anonymous individuals go to one sort. The others wait in a few
more sorts until the labels are known.

With [`with_pairs_by_declaration`](order.md#for-a-syntax-with-frames), the axioms
with two operands wait in a sort as well, until all declarations are there. Their
names and the declared entities are in two more, as hashes of 32 bytes. So
nothing in memory grows with the number of declarations.

While an axiom goes in or comes out, it is in memory about three times: as you
gave it, as bytes, and as bytes with sorted operands.

## Large sets

Some axioms have very many operands, such as a `DifferentIndividuals` with
100,000 names. The crate never compares two expressions with `==` or by their
hash. In `owl-structural-model`, `==` on two sets looks for each operand of one
set in the other one, so its time grows with the square of the number of
operands. Here every operand becomes a sequence of bytes in the order of the
form. Comparing two of them is one pass, and equal bytes mean equal operands.

A program can do the same, for example to check that a document has everything
that was written to it. `OntologyPart::content` gives the bytes of one part. Two
parts say the same if their bytes are the same.
