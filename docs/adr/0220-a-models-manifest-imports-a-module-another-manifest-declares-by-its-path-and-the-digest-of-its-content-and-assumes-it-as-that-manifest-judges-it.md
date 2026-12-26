# ADR 0220 — A models manifest imports a module another manifest declares, by its path and the digest of its content, and assumes it as that manifest judges it

- Status: Proposed (2026-12-10), under the owner's standing rule: the most long-term correct, textbook structure. The
  main session accepts it when it merges the branch that implements it.
- Date: 2026-12-10
- Scope: `sce-build/src/formal/imports.rs` (new), `sce-build/src/formal/models.rs` (the judge of models),
  `sce-build/src/formal/tlaps.rs` (the judge of theorems), the runners that stage a run's modules
  (`inductive.rs`, `symbolic.rs`, `houdini.rs`), `schemas/sce-formal-models.v1.schema.json` and the codes
  `formal/import-unresolved`, `formal/import-undeclared`, `formal/import-clash`, `formal/import-cycle` and
  `formal/import-changed`.
- Amends: docs/adr/0146 (D1: the codes of the formal stage, and the modules a models manifest's runs read; D5: the
  models manifest's surface; D7: what a consumer runs), docs/adr/0211 (D1: what the judge of a models manifest reads;
  D2: "a models manifest has no such key"; D14: what a model refines).
- Related: docs/adr/0217 (the content-keyed discharge records whose key form this one shares).

## Context

A consumer models its transport as a client of a service another repository owns and judges: its TLA+ models extend,
instantiate or refine a service module that repository's models manifest declares. The judge of models
reads one directory (docs/adr/0146, D1; docs/adr/0211, "One manifest is one judgement"), so the consumer could only
copy the module beside its own, or judge its models with a second script that stages the other repository's files.
A copy drifts from the module its owner judges, and nothing says when; a second script is a second judge, which the
consumer's gate trusts without the checks the first one makes.

What the consumer needs is one judgement that reads the module where its owner keeps it, says that the module is the
owner's to judge, and stops standing the moment the module is no longer the one it read.

## Decision

### D1. An import names a manifest by its path and the modules it takes by name

A models manifest may declare `imports`, a list of objects, each `{"manifest": <path>, "sha256": <digest>, "modules":
[<name>, ...]}`. The path is relative to the importing manifest's directory, as every path of a models manifest is;
an absolute path is refused. Each module named must be one the imported manifest declares as a model
(`models[].module`). With it comes every module it reads by `EXTENDS` or `INSTANCE`: each found by its name beside
the imported manifest, else among the modules that manifest's own imports bring; a module found in neither is a
standard module of the tool, left out as `tla_lex::closure` leaves it out, and a module of the semantics is never
brought, since the judge stages its own into every run. A module is found by name and never by listing a directory.

Every run of the importing manifest, TLC's, Apalache's and SANY's, is given the imported modules beside its own, and
a model may name an imported module in `refines` (D2). An import that takes no module or one module twice, a
manifest imported twice, a module two imports take, and an imported module no module of the manifest reads or
refines are problems of the declaration (`formal/declaration`): an import is there to be read or refined.

The import is located by path and pinned by content (D3), as a path dependency with a checksum in a lock file is.
Against the two other forms a reader would reach for:

- **A library search path**, as TLC's `-DTLA-Library` gives one: a module is found by its name in whichever
  directory comes first. Nothing says which manifest judges the module found, or whether any does; a directory added
  earlier shadows it without a word; and the verdict depends on the command line, not on the manifest. It names no
  manifest to assume (D2) and no content to pin (D3).
- **The traces manifest's `library`** (docs/adr/0211, D2), which stages another directory's modules for a map
  module's runs, as TLC reads a library path: it names a directory, not a manifest, so it says no judgement to assume
  and pins no content. It serves a map over models a repository already judges itself; a module another repository
  owns and judges needs both, so the models manifest takes an import and not a `library`.
- **A dependency addressed by content alone**, fetched into a store by its digest: the judge never fetches
  (docs/adr/0146, D3), there is no store, and the consumer already holds the other repository's checkout at a
  revision its version control pins. The path finds the module in that checkout; the digest says it is the one judged.

### D2. An imported module is judged by its own manifest, and assumed here

The importing judgement does not judge an imported module again: SANY reads it only as a module of the importer reads
it, no run of its own is made, no proof of its own is asked, and no recorded verdict of it is required. Its manifest's
judgement is where it is judged. The importing report states the assumption, one line for each module taken:
`assume Service of ../../service/formal/models.json, sha256 <digest>: judged by that manifest, not here`.

This is assume-guarantee reasoning (Jones, 1983; Abadi and Lamport, "Conjoining specifications", 1995): the importer
proves that its model satisfies the promise it states, a refinement of the imported module under its mapping
(`Svc == INSTANCE Service WITH ...`, `RefinesService == Svc!Spec`), and assumes what the imported module's manifest
guarantees of it. What the composition establishes, and what it does not:

- The importer's verdict establishes that every behaviour of its model, at the configurations it runs, is a
  behaviour of the imported specification under the mapping. It establishes nothing of the imported specification's
  own properties; those are what its manifest's judgement establishes, at its configurations.
- A property of the imported specification carries over to the importer's model, by refinement, only where both
  judgements hold of the instances concerned: TLC judges a configuration, a bounded instance, so the transfer is at
  the parameters both judged, not at every size. A theorem the imported manifest proves for every size (docs/adr/0179)
  carries over at every size.
- A liveness property carries over only if the promise the importer checks carries the fairness it rests on;
  `[][Next]_vars` alone is a safety promise.
- The reasoning is sound only without a circle: two manifests each assuming the other's verdict prove nothing
  (Abadi and Lamport's composition theorem needs an induction the circle does not give). An import that leads back to a
  manifest on the way to it is refused (D4).
- A record of a discharge is no evidence for another machine (`discharge.rs`), so the importer requires no record of
  the imported manifest's verdict. The assumption is stated, and a gate that wants it discharged runs the imported
  manifest's judgement at the same revision, as the gate of this repository does for its fixture.

### D3. The key is content: the digest of what is taken

The digest of an import is SHA-256 over the domain of the discharge key (`sce-discharge-key\0v1\0`) and the field
`import` = `models`, then, each field fed as the length of its name, its name, the length of its value and its
value, lengths as eight bytes, big end first (`KeyInputs`): for each module taken, in the order of its name, the field
`module <name>` whose value is the module's declaration by its own manifest, written as JSON with the keys of each
object in order and no space; and for each module that comes with them, in the order of its file name, the field
`file <name>.tla` whose value is its text. A path is no part of it, so a checkout moved gives the same digest; spacing
and the order of a declaration's keys are no part of it either.

The importing manifest records the digest in `sha256`, and `formal models --record` writes it beside the counts it
writes, the text otherwise unmoved. A judgement over modules that give another digest is refused before any tool runs
(`formal/import-changed`): the counts the manifest records were measured over other modules, so none of them stands.
An import that records no digest is a problem of the declaration, except under `--record`, which writes it. The
digest covers the declaration as well as the text, since a change of the imported manifest's parts or runs changes
what its judgement guarantees, and so what the importer assumes. The judge of theorems holds the imported texts in its
library, so the key of every discharge that reads one is keyed by it (docs/adr/0217), and refuses a changed import
whatever it is asked: only the judge of models records the digest.

### D4. An import is refused by name, through the diagnostic path

Five codes of the formal stage, each exit 1 (an answer about the inputs), each record carrying the importing
manifest in `actual` and one finding for each thing refused, each naming the manifest that imports and the path it
names:

| Code | Refused |
|---|---|
| `formal/import-unresolved` | an import whose path names no file the judge may read, an absolute path, a text that is no models manifest or of another `v`, or a module it declares with no text beside it |
| `formal/import-cycle` | an import that leads back to a manifest on the way to it, said manifest by manifest |
| `formal/import-undeclared` | a module an import takes that the manifest it names does not declare as a model |
| `formal/import-clash` | a module name an import brings that a module beside the importing manifest holds, that a model of it declares, or that another import brings with another text (one text brought twice is one module) |
| `formal/import-changed` | an import whose recorded digest is not the one its modules give now (D3) |

Imports are resolved before anything of the importing manifest is judged. Where several kinds are found, the first in
the order of the table is the failure, with every finding of that kind (`changed` is asked only once every import
resolves): a path that resolves comes before what it holds, and what it holds before what it clashes with.
A clash is refused, never resolved by an order: a run reads one module by a name, so two texts of one name would leave
which one it read to the order they were staged in.

### D5. Imports are read through the folder a caller confines the judge to

Every file of an import is read through `crate::confine`, so `SCE_FILE_ROOT` holds imports as it holds a document:
an import outside the folder is answered as a file that is not there (`formal/import-unresolved`, in the words of a
missing file), and `sce-repository-tests/tests/document_files_pass_through_confine.rs` holds `imports.rs` to opening
nothing past it. A caller that confines the judge and imports another repository's models names a folder that holds both
checkouts. There is no second list of folders an import may come from: a second rule beside the one every reader of
the generator is held to is one the confinement test cannot hold.

### D6. The schema takes `imports` without a version step

`schemas/sce-formal-models.v1.schema.json`, which is `pre-release`, takes `imports` as an addition: a manifest that
imports nothing is read as before, and `refines` is widened to a module the manifest imports. The schema holds each
import to what the judge reads of one (a manifest by its path, at least one module, each once, and a digest of 64
lowercase hexadecimal digits), and `the_models_schema_holds_an_import_to_what_the_judge_reads` shows it refusing
each.

### D7. What a judge reads

docs/adr/0211, D1, lists what the judge of a models manifest reads: the manifest, every `.tla` and `.cfg` of its
directory, the modules of the semantics and the pinned tools; and D2 says a models manifest has no key that reads
another directory. It reads as well the manifests that manifest imports and the modules it takes from each (D1),
through the folder it is confined to (D5), and still no path of this repository. A consumer runs the judge as
docs/adr/0146, D7, says, on its own manifest: the imported manifest is judged by the same command, on that manifest.

## Consequences

- A consumer models a client of another repository's service by importing the service's module, and its judgement
  says, line by line, what it assumes and at what content.
- A change on the service's side, of its module or of its declaration, refuses the consumer's judgement by name until
  the consumer records again and reads the diff; nothing the consumer records stands over modules it did not measure.
- `sce-build/tests/fixtures/formal_imports` holds two manifests, a service and a client that imports, instantiates and
  refines it; the gates `formal-models` and `formal-parse` judge both, and the refusals are shown by
  `sce-build/tests/formal_judge.rs` with no tool installed.

## Alternatives rejected

- **A library search path** (D1): it finds a module by name with no manifest to assume and no content to pin, and
  makes the verdict depend on the command line.
- **A content-addressed dependency fetched into a store** (D1): the judge never fetches, and the checkout is already
  pinned by the consumer's version control.
- **Judging the imported modules again in the importer**: it repeats the owner's judgement at the importer's cost, at
  configurations the importer did not choose, and a failure there is the owner's to fix, not the importer's.
- **Requiring a recorded verdict of the imported manifest**: a record on one machine is no evidence on another, and a
  verdict that travels with the importer would be the trust D2 states, made implicit.
- **Keying the import by the imported manifest's file**: a change of a run or a part the importer does not read would
  refuse it, while a change of a module the taken one reads would not, since that module is not in the file.
- **Resolving a clash by an order** (the importer's module first, or the import's): which module a run reads would
  depend on that order and not on the manifest.
- **A second list of folders imports may come from**: confinement is one rule, held by one test (D5).
