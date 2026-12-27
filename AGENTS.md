# Release approval

Every minor and major version increase requires the user's explicit approval of
the exact level, version and release scope before changing that number or
publishing it. General permission to implement, merge, maintain, or release does
not suffice. Preserve accurate breaking-change markers and stop at the
release-approval gate. Never approve an environment through owner credentials
without that specific user authorization. Patch releases are fully automatic.

## Patch-only automated releases

Automated releases are always patch releases, features and
breaking changes included: release planning and preparation both use
`release-bump: patch`, which caps each releasable change at a patch, so
releases publish automatically without a release-approval review. Keep
breaking-change markers accurate. Whether a minor or major release is needed is a
manual decision the owner makes; automation and agents never make or request
it. Do not add
migrations or compatibility paths for hypothetical consumers.

## This crate

- A change to the order changes the documents of everyone who uses the crate.
  The rules are in `docs/order.md`, and `tests/ontologies/order.rs` has a test
  for each of them.
- The order depends on the ontology alone, never on the source: tests shuffle
  the axioms, and order the result a second time.
- The labels of anonymous individuals are in every document that has them.
  `src/anonymous` decides what is hashed: a change there changes them all. The
  tests in `tests/ontologies/anonymous.rs` compare them with those of
  `rdf-canonical-form`.
- Never compare axioms or expressions with `==` or by a hash, also not in tests.
  On a set with many operands that takes time that grows with the square of
  their number. Compare sorted bytes: the key of a part (`src/code`), or its
  text.
- The bytes of a key are the order. A new operand or form needs `encode` and
  `decode` in the same sequence, and a place among the others.
- All library code is async. Nothing that grows with the ontology is held in
  memory outside the sorts; a `// bounded:` comment says why a collection is
  small.
- `docs/` is the GraphArch site. Code in it is an excerpt of
  `tests/example.rs`.
