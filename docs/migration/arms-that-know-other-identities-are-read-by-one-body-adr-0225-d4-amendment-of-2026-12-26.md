# Arms that know other identities are read by one body (ADR 0225, D4, amendment of 2026-12-26)

The Rust views of a set that are one shape but for the identities their chains know, for what each keeps of its chain
and for the admission sets their documents state are read by one body in the set's module `shared_bodies`, where each
was read by its own. No byte a codec reads or writes and no verdict changes, no public name and no signature, and each
view keeps in its own fields what it kept.

## Who it concerns

A consumer that generates the Rust views of a set of codecs, and compiles its codec modules under features of its own.

## What to do

- **Compile the codecs `shared_bodies` names wherever it is compiled**, as before (ADR 0225, D6). It may now name codecs
  it did not: the entry codec of a chain, or an embedded codec, two views of one shape both read by. A build that gates
  such a codec's module by hand and not the module of shared bodies stops compiling with an unresolved `super::<codec>`;
  compile that codec's module under no feature narrower than the module's.
- **A codec the documents of the set themselves gate by a feature** (`feature` of an `<sce:arm>`) is named by no shared
  read, so nothing is owed for one. A set that shared such a read has it no longer.
