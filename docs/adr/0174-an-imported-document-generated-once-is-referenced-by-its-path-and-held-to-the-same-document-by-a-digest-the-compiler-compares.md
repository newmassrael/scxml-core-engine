# ADR 0174 — An imported document generated once is referenced by its path, and held to the same document by a digest the compiler compares

- Status: Proposed (2026-11-30) under the owner's standing rule (the most long-term correct, textbook structure, cost
  ignored; decided, not asked), by the session that holds ADR 0168. Requested by a downstream consumer on 2026-11-29 and
  accepted in principle that day, to be written after ADR 0168's stage 1, which has landed.
- Landed: steps 2 to 4 (2026-11-30). Every unit of an importable document carries its digest on all
  seven lanes (`forge::document_digest`); Rust takes `--extern` on `generate` and `check`, a tree's
  `[extern]` and `ForgeCompileOptions::externs`, and C11 and C++ name a header; Go, Kotlin, Python and
  Swift, and a statechart's imports, refuse the mapping by name. The assertion's message names the
  document, the path and the digest expected: a constant evaluation's message cannot print the
  constant at the path. Step 5 is open.
- Date: 2026-11-30
- Related: ADR 0094 (a generated file's source hash covers the documents it is generated from), the import identity
  (`forge_import_identity` in `sce-build/src/forge/generator.rs`, the one producer of each lane's import line).

## Context

A document that imports another (`<sce:import kind="enum" src="what_am_i.scxml"/>`) is generated beside a copy of the
imported unit: Rust writes `use super::<snake>::<Pascal>;` and the build emits the enum again in the importer's
output. A consumer that already generates the enum in one crate, and builds an algorithm that takes it in another,
gets two types for one closed set. Its seam then converts between them, which costs a match per call, and the two
copies can drift if one crate is regenerated and the other is not. The consumer measured four functions where that
seam is the whole of the difference from its hand-written code (+32 to +80 B each).

Interface languages answer this one way. Protocol Buffers' `extern_path` and Cap'n Proto's imports generate a
declaration once, in the unit that owns it, and every other unit that names it refers to it by its path; neither
writes a copy. The generator only has to know where the declaration lives and be sure it is the one the document
means.

## Decision

### D1. A build names where an imported document's unit lives, and the generator writes no copy

`sce-codegen generate --extern <document>=<path>` (repeatable) names, for a document some generated document imports,
the place its generated unit already lives in the language being generated. The generator then refers to that path
wherever it would have referred to the sibling copy, and writes no copy of the unit.

- **Rust**: `<path>` is the module that holds the generated unit, `what_am_i=::codecs::what_am_i`. Every import
  line the identity producer writes for that document names the path in place of `super::<snake>`.
- **C11 and C++**: `<path>` is the header to include, `what_am_i=codecs/what_am_i.h`. The include names it, and the
  types keep their generated names.
- **Every other lane** refuses `--extern` by name (`generate/unsupported-feature`, naming this record) until its
  landing: a Kotlin package, a Go import path, a Python module and a Swift module each get their own spelling then.
- The same mapping can be written once for a committed tree, as an `[extern]` table of its `tools/codegen/trees/*.toml`,
  and in `ForgeCompileOptions` for a library caller. The identity producer is the one place that reads it, so no
  lane builds an import line of its own.

### D2. The importer is held to the same document by a digest the compiler compares

A path alone could name a unit generated from another revision of the document, and the program would then compile
against a closed set that is not the one the importer was checked against. So:

- Every generated unit of an importable document carries its document's digest as a constant: the ADR 0094 source
  hash of that document alone, as a 64-bit number (`pub const SCE_DOCUMENT_DIGEST: u64` in Rust,
  `#define SCE_DOCUMENT_DIGEST_<NAME> 0x...ULL` in C).
- A unit generated with `--extern` asserts, at compile time, that the constant at the path equals the digest of the
  document it was generated against: `const _: () = assert!(<path>::SCE_DOCUMENT_DIGEST == 0x...);` in Rust, and
  `_Static_assert` in C11. A unit built against another revision does not compile, and the message names the
  document and both digests.
- The check is the compiler's, at the consumer's build, where both units meet. The generator cannot read the other
  crate, and a check at generation would hold nothing once one side is regenerated alone.

### D3. What may be named

- **Importable documents only**: enums, event schemas (their records) and stateless algorithms. A statechart is never
  imported by type, and naming one is refused (`generate/extern-not-importable`).
- **A name no document of the build imports** is refused (`generate/extern-unused`), so a stale mapping is found and
  does not quietly do nothing.
- **A path the lane cannot spell** (a Rust path that does not parse as one, a header that is not a relative path) is
  refused where it is given (`generate/extern-path-malformed`).
- New codes are added to the accepted subset's appendix.

### D4. The extern unit is the generated one

The unit at the path is the one SCE generated from the document, not a hand-written type. A consumer that wants its
own methods on the type writes them beside it, as an `impl` block in the crate that holds the generated module or as
free functions in C, so the closed set has one definition and SCE writes it. A hand-written type in place of the
generated one would make the document no longer the source of the set, and the digest of D2 would have nothing to
hold it to.

## Alternatives considered

- **Convert at the seam** (today): two types for one set, a match per call, and a drift the build cannot see. Refused.
- **Name a hand-written type in the document** (`sce:rust-type="..."`): the document would stop being the source of
  the set. The generator could not check the type's variants, and every lane would need its own annotation. Refused.
- **Check the digest at generation**, by reading the other unit's header: the check would hold only at the moment of
  generation, and a later regeneration of one side would pass unseen. Refused for D2's compile-time assertion.
- **Generate both units in one invocation only**: correct but too narrow. The consumer generates its crates
  separately and has to.

## Order of work

1. This record, Proposed.
2. The digest constant in every generated importable unit, all lanes (D2's first part); trees regenerated.
3. Rust: `--extern`, the tree TOML's `[extern]` and `ForgeCompileOptions`, the identity producer reading them, the
   assertion, D3's refusals; a test that builds two crates (one holding the enum, one an algorithm over it) and one
   that builds against a changed document and fails to compile with the message.
4. C11 and C++: the include and `_Static_assert`.
5. Each other lane, removing its refusal.
