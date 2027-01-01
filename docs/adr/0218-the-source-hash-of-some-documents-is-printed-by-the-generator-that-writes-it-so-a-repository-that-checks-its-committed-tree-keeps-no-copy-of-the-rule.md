# ADR 0218 — The source-hash of some documents is printed by the generator that writes it, so a repository that checks its committed tree keeps no copy of the rule

- Status: Accepted (2026-12-10, at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked).
- Date: 2026-12-10
- Scope: `sce-codegen source-hash` (`sce-build/src/cli/mod.rs`), its line (`sce-build/src/source_hash.rs`), the
  entries of an input closure read out (`InputClosure::members`, `sce-build/src/forge/drift.rs`), its wire schema
  (`schemas/sce-source-hash.v1.schema.json`) and its row of `SCE_WIRE_CONTRACTS.md`.
- Related: ADR 0094 (what a generated file's `source-hash` covers: the input closure), ADR 0111 D6 (`--check`, a
  tree compared on content), `sce-codegen verify` (a tree's headers compared with their closures),
  `SCE_WIRE_CONTRACTS.md` (the registry of wire surfaces).

## Context

A repository that commits the trees SCE generates checks, before it commits, that the `source-hash` each committed
file's drift header carries is the hash of its current sources: a document edited and not regenerated is a tree that
no longer says what it was made from. To make that check it has had to know the rule the hash is taken by, and a
downstream consumer wrote it again in its own language: which files a document's generation reads (its imports, a
child started by its file, a fragment found through an include path, the standard documents it reaches), how each is
keyed, which entries a run's options add beside them (`deploy.yaml`, the limits, the platform class), and how the
keyed digests fold into one.

That copy is a second source of one rule. The rule is ADR 0094's and lives in one place on this side
(`InputClosure`, `DriftHeader`); it has moved before (ADR 0094 itself moved it from the directory to the closure) and
will move again, and each move re-stamps every committed tree. A copy that does not move with it does not fail
loudly: it computes another hash, and the check either refuses every tree a correct generator wrote or, worse, agrees
with a stale one on an input the copy does not read. The consumer asked for the hash from the generator it pins, so
the copy can be retired.

The generator already holds every piece. It does not offer them without generating: `generate` writes the hash only
into the files it writes, `verify` recomputes it only to compare it, and `transition-table --header` prints it only
for one document whose whole design it parses.

## Decision

### D1. `sce-codegen source-hash` prints the hash of some documents, and generates nothing

`source-hash DOCUMENT...` prints one line per document: the hash the header of every file `generate DOCUMENT` writes
carries. `--together` prints one line for all of them, the closure of several seeds a file with one `source:` line
per document carries (an instance and the documents its arguments name; a deployed machine and the other machines'
documents its generation read). `--directory DIR` (repeatable) prints the set form, the closure of every document
under a directory, which a file generated from every document of a directory carries (its one `source:` line is
`./`). These are the two forms generation heads a file by (`DriftContext::of_documents`, `of_directory`); there is
no third.

The command takes the closure options `generate` takes, spelled as `generate` spells them: `-I` / `--include-dir`,
`--input-root`, `--deploy`, `--platform-class`, and the global `--limit` / `--limits`. Each is an input of the hash
when given, so a line asked without an option the generation had is the hash of another closure, and is meant to
differ. The argument flags (`--type-arg`, `--bound-arg`,
`--algorithm-arg`) stay refused here as on every command but `generate` and `lower-algorithm`: a generic's instance
is headed by the closure of the generic and of each document its arguments name (`output_reads::unit_seeds`), which
is `--together` over those documents, and the argument values themselves are no input of the hash. It reads
documents and writes nothing; every line is computed before the first is printed, so a refusal of
any of them leaves stdout empty and a reader never takes a partial answer for a whole one.

### D2. One code path: the closure generation takes, spelled as the header spells it

The command calls what `generate` calls. The two closures `DriftContext` was built from are now two functions,
`closure_of_documents` and `closure_of_directory` in `sce-build/src/cli/mod.rs`, which `DriftContext::of_documents` /
`of_directory` and `source-hash` share, with the same refusals; the hash is `DriftHeader::of(closure).source_hex()`,
the value `render_header` writes after `source-hash: `. Nothing in the command computes a digest. A hash the command
prints and a hash a header carries, for the same documents under the same options, are therefore one computation, and
a change to the rule moves both in the commit that makes it.

### D3. The line carries the hash, the closure it is the digest of, and the generator that printed it

Each line is one JSON object:

- `v` (1), the line's shape;
- `generator`, the digest of the sources of the generator that printed it, or `unavailable`;
- `form`, `documents` or `directory`;
- `inputs`, what the line answers for, as the command line named it;
- `source_hash`, 64 lowercase hex characters, byte-equal to the header's `source-hash`;
- `seeds`, the header's `source:` lines;
- `members`, every entry the digest folds, in the order it folds them, each a `key` (the name the fold gives it: a
  path relative to the closure's anchor, an `sce:std/...` name, `deploy.yaml`, `limits`, `platform-class` or, as
  ADR 0158 D6 adds, `unicode-pin`) and the `sha256` of its bytes;
- `files`, the files on disk whose bytes fed the digest, as a depfile of the same generation names them.

`members` is the fold's whole input, so two lines whose hashes differ show which entry moved; `files` is what a
build watches. The members are read out of the closure itself (`InputClosure::members`), not recomputed.

The generator is no input of the hash. ADR 0094 left it out of the header on purpose, so that a generator change does
not re-stamp a committed tree whose inputs did not move, and this command does not put it back: `generator` on the
line is the stamp every surface a run prints carries (`SCE_WIRE_CONTRACTS.md`, policy item 2), naming whose rule the
hash was taken by. A consumer that pins its generator compares it with its pin; it is never compared with a header.

### D4. No comparison mode

The command prints and compares nothing. The comparisons that exist are kept where they are, and not written twice:

- `sce-codegen verify OUT --input-root ROOT` compares every header of a tree with its recomputed closure and refuses
  the first mismatch with `forge/source-hash-mismatch`;
- `--check` (`--assert-unchanged`, ADR 0111 D6) compares a tree's content with what a run would write.

A `source-hash --check` would be a third route to the first of those, with its own reading of a tree's headers and
its own idea of which file answers to which line. A consumer whose question differs from `verify`'s (every stale file
listed rather than the first; a tree whose generation used an include path or a platform class, which `verify`, taking
neither, cannot recompute) reads its own headers, asks this command for the lines and compares them: the rule stays
here, and only the reading of its own tree is the consumer's. Should a second consumer need the same comparison,
`verify` is the command that grows it (a flag that lists every mismatch, the closure options `generate` takes), by a
decision of its own.

### D5. The line is a registered wire surface, pre-release

`schemas/sce-source-hash.v1.schema.json` (draft-07) is the line's schema; `SOURCE_HASH_SCHEMA_STATUS` in
`sce-build/src/source_hash.rs` and the schema's `x-sce-schema-status` hold its status, `pre-release`, and
`SCE_WIRE_CONTRACTS.md` has its row. A field is added without a `v` bump; flipping to `stable` follows the registry's
procedure.

### D6. A refusal is a diagnostic already in the contract

A document that cannot be read is `cli/read-input`; a walk past its ceiling is the code `generate` refuses it with;
a directory that holds no document is `forge/source-hash-input-uncovered` (its row in `docs/SCE_ACCEPTED_SUBSET.md`
now names the command). Each goes through `cli_exit`, so `--error-format=json` gives the NDJSON record on stderr. No
code is added.

## Alternatives

- **Keep the rule in the consumer, documented.** A document is a third copy, read by people; the consumer's copy
  would still part from the generator at the next move of the rule, which is what this decision removes.
- **Ship the rule as a library the consumer links.** The consumer runs the generator's binary already and pins it;
  a library is a second artefact to pin to the same revision, and in another language a port again.
- **Extend `transition-table --header`.** It parses the whole design to print rows, takes one document, and has no
  set form and no closure detail; the hash would be a by-product of an export about something else.
- **Print the generator witness inside the hash.** It would make the line's hash differ from every header, which is
  the one property the command exists for.

## Consequences

- A repository that checks its committed tree asks its pinned generator for the hash, and a move of the rule reaches
  it with the generator, in the commit that makes it.
- The closure's entries become readable (`InputClosure::members`); the fold itself is unchanged and no committed
  `source-hash` moves.
- One more wire surface is registered, pre-release.

## Tests

- `sce-build/tests/the_source_hash_command_prints_what_generation_writes.rs`: the line equals the header `generate`
  wrote for a document that starts a child by its file and for one that uses a fragment found through `-I`, and the
  sourcemap's `source_hash` for the latter; an edit to each file the line names moves the hash, and `generate`'s
  header after the edit equals the new line; documents one by one and `--together`; the set form; a document that
  cannot be read and an empty directory, refused with nothing on stdout; every closure option of the command is a flag
  `generate` takes. Red under: a closure taken by another route than generation's, an option the command does not
  pass on, a line printed before a refusal.
- `sce-build/src/source_hash.rs` unit tests: the line against `render_header` read back, each member's digest against
  its bytes, an edit to each member, a fragment outside the include path, the entries a deployment and a platform
  class fold, and the schema's positive and negative validation (`sce-repository-tests/tests/wire_surface_stability.rs`
  requires both by name).
