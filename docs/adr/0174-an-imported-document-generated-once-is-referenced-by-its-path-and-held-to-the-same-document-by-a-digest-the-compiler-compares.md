# ADR 0174 — An imported document generated once is referenced by its path, and held to the same document by a digest the compiler compares

- Status: Proposed (2026-11-30) under the owner's standing rule (the most long-term correct, textbook structure, cost
  ignored; decided, not asked), by the session that holds ADR 0168. Requested by a downstream consumer on 2026-11-29 and
  accepted in principle that day, to be written after ADR 0168's stage 1, which has landed.
- Landed: steps 2 to 4 (2026-11-30). Every unit of an importable document carries its digest on all
  seven lanes (`forge::document_digest`); Rust takes `--extern` on `generate` and `check`, a tree's
  `[extern]` and `ForgeCompileOptions::externs`, and C11 and C++ name a header; Go, Kotlin, Python and
  Swift, and a statechart's imports, refused the mapping by name until step 5. The assertion's message names
  the document, the path and the digest expected: a constant evaluation's message cannot print the
  constant at the path.
- Landed: step 5 (2026-12-02). Every lane names an extern unit by its path, and no lane refuses the mapping;
  each holds the importer to the digest with the strongest check its language makes before the program runs.
  Go imports the package at its import path and writes, after its import block, a blank function whose index
  `x[q.SceDocumentDigest^0x...]` into a one-element array is out of range unless the two digests agree, so
  `go build` stops there. Python imports the module, absolute or relative, and raises `ImportError` naming both
  digests as the importer is imported, the earliest moment Python meets both units. Kotlin and Swift compare no
  two constants as they compile, so each unit also declares its digest by a name that carries it
  (`SCE_DOCUMENT_DIGEST_<digits>`, `public enum SceDocumentDigest_<Document>_<digits> {}`) and the importer
  imports that name, which a unit of another revision does not declare: the build stops at an unresolved
  import. A Kotlin unit's package is its document's whatever the build, so the Kotlin path is that package and
  any other is refused; a Swift path is the module the unit is compiled into, imported whole. A statechart's
  imports still refuse the mapping by name: the static lowering writes their import lines and names no unit by
  a path, and step 5 is a step of the lanes, not of the lowering. That refusal is open.
- Landed: a C++ statechart names a unit by its path (2026-12-17, the order of work step 5 of ADR 0236). The run
  reads the documents the statechart reaches, and for each the mapping names takes the digest of the document read
  (`extern_unit::statechart_units`); the static lowering writes every import line of such a document from its path
  (`static_lowering::lower_cpp_naming`), `--with-imports` writes no copy of it, and the machine's header holds each
  unit it includes to that digest by a `static_assert` written after every include (`extern_unit::c_family_check`).
  A statechart on any other lane still refuses the mapping by name, and the refusal names the lane.
- Amended: 2026-12-22, a codec, a unit of the test profile and a Rust statechart (the amendment of
  2026-12-22 below). A codec is importable on the Rust lane, a Rust unit of the test profile names each unit
  a build maps by its path, and a Rust statechart takes the mapping through the resolution a C++ one uses;
  every other lane keeps a refusal that names it.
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
- **Go**: `<path>` is the package's import path, `what_am_i=example.com/generated/kinds`, imported under the
  document's name where its last element is another.
- **Python**: `<path>` is the module, absolute or relative, `what_am_i=kinds.what_am_i`.
- **Kotlin**: `<path>` is the package the document's unit is generated in, `what_am_i=com.sce.generated.what_am_i`,
  which is fixed by the document whatever the build; the mapping says the unit there is not written again.
- **Swift**: `<path>` is the module the unit is compiled into, `what_am_i=Kinds`, which the importer imports whole.
- Until step 5 each of those four lanes refused `--extern` by name (`generate/unsupported-feature`).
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
- A lane without an assertion of constants uses the strongest check it has before the program runs: Go an array
  index that is out of range unless the digests agree, Python an `ImportError` raised as the importer is
  imported, Kotlin and Swift the import of a name the unit declares its digest by
  (`SCE_DOCUMENT_DIGEST_<digits>`, `SceDocumentDigest_<Document>_<digits>`), which a unit of another revision
  does not declare.
- The check is the compiler's, at the consumer's build, where both units meet. The generator cannot read the other
  crate, and a check at generation would hold nothing once one side is regenerated alone.

### D3. What may be named

- **Importable documents only**: enums, event schemas (their records), stateless algorithms and, from the amendment
  of 2026-12-22, codecs. A statechart is never imported by type, and naming one is refused
  (`generate/extern-not-importable`).
- **A name no document of the build imports** is refused (`generate/extern-unused`), so a stale mapping is found and
  does not quietly do nothing.
- **A path the lane cannot spell** (a Rust path that does not parse as one, a header that is not a relative path, a
  Go import path or a Python module path that is not one, a Kotlin package other than the document's, a Swift module
  that is not one identifier) is refused where it is given (`generate/extern-path-malformed`).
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
6. The amendment of 2026-12-22: a codec on the Rust lane, a Rust unit of the test profile and a Rust statechart.

## Amendment of 2026-12-22: a codec, a unit of the test profile and a Rust statechart

A consumer generates its test suite into its own crate and imports codecs already generated into another. It meant
to name them with `--extern` and write no copy, and met three refusals: a codec was not importable, a unit of the
test profile refused the mapping, and a Rust statechart refused it. Each refusal is lifted where the lane names the
unit through the import identity, and every lane that does not yet do so keeps a refusal that names the lane.

- **A codec is importable (D3) on the Rust lane.** Its unit carries `SCE_DOCUMENT_DIGEST` as every importable unit
  does: each Rust codec template writes the constant where the compile gives a digest. Every place a Rust unit names
  an imported codec goes through the module the import identity resolves (`ImportContext::module`): its types, its
  storage traits, its parts, its forms, its views and its variants. That module is the sibling or the path. A Rust
  codec that embeds a codec named by its path writes the check of D2 after the `use`, as every Rust importer does.
- **On every other lane the mapping of a codec is refused by name, naming the lane**
  (`generate/unsupported-feature`). Their codec printers still name an imported codec by spellings of their own,
  which the identity does not produce for a path.
- **Who may name a codec by its path.** Two kinds name a codec through the identity: a codec that embeds another,
  and a unit of the test profile. Every other kind that imports a codec names it by printers of its own: a queue, a
  broadcast log, a collection, a link, a worker and a buffer pool. A build that maps a codec one of them imports is
  refused by name (`generate/unsupported-feature`). The importer is not written against a sibling the build does
  not write.
- **A Rust unit of the test profile** names each type of another document through that document's module, with no
  import line of its own. A template and a configuration name each unit the build maps by its path. A
  configuration's codec door names each codec it crosses by the same resolution. The unit holds every mapped unit it
  reaches, at any depth, to the digest of the document read: one `const _: () = assert!(...)` each
  (`ForgeCompileOptions::extern_units`, from `extern_unit::test_profile_units`). On every other lane a unit of the
  test profile names what it reaches through its sibling, so a mapping of any document it reaches is refused by
  name at the import that reaches it, naming the lane.
- **A Rust statechart** reaches its imports through the resolution a C++ one uses (`extern_unit::statechart_units`).
  Its static lowering writes each import line of a mapped document from its path (`static_lowering::lower_rust_naming`),
  and `--with-imports` writes no copy. The machine's module holds each unit it reaches to its digest: a path from the
  crate's root is reachable without a `use`.
- **The order of the lanes.** Statecharts: C++ (2026-12-17), then Rust (this amendment). C11, Go, Kotlin, Python and
  Swift refuse by name, each until its lowering names an import through the identity. Codecs and the test profile:
  Rust first (this amendment), since its codec printers and its test-profile units already name every imported unit
  through one module. Each other lane follows when its printers do.
- **A document a mapped codec imports is mapped with it.** The unit at the path names its own imports in its own
  crate. A copy of one of them written beside the importer would be a second unit of one document, and the two would
  not be one type. That mapping is the build's to give, and no refusal names it yet.
- Tested by `sce-build/tests/a_codec_of_another_crate_is_named_by_its_path.rs`, whose tests show each of these:
  - a codec that embeds a codec of another crate compiles and round-trips a value with one type for it, and no copy
    is written;
  - a codec generated against a changed document does not compile against the old crate, and the compiler names the
    document and the digest;
  - the C lanes refuse the mapping of a codec by name;
  - a Rust statechart names each mapped unit by its path and writes no copy of it;
  - a Rust configuration names a mapped codec by its path and holds the unit to its digest, and a Go configuration
    refuses the mapping by name.
