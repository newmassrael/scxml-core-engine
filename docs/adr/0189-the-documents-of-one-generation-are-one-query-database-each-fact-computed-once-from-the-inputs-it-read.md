# ADR 0189 — The documents of one generation are one query database: each fact about a document is computed once, from the inputs it read, and given again only while those inputs hold

- Status: Accepted (2026-12-04), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked.
- Date: 2026-12-04
- Extends: docs/SCE_CODEGEN_DETERMINISM.md (a generated file is a function of the generation's inputs), which this record
  makes the rule of every fact the generator computes about a document on the way, not only of the files it writes.
- Scope:
  - `sce-build/src`: a module `query` (D2), the inputs it tracks (D1), and the facts it keeps (D3), with every caller
    of those facts turned into a lookup;
  - `sce-build/src/limits.rs`: its `reads_of` and `Reads` become the limit kind of D1;
  - `sce-build/src/confine.rs`: every read of a file is a tracked input (D1);
  - `sce-build/src/timings.rs`: the report counts each fact computed and each given again (D6).
- Related: mass-licensing claim 20 (the regression this record answers), ADR 0086 (named bounds, read through
  `crate::limits`), ADR 0097 (generated code as build output, cached by its inputs), ADR 0176 (the record of the
  sources a build compiles).

## Context

A statechart's generation reads the documents it imports, and the documents they import. Many parts of the generator
need a fact about one of those documents: its parse, its imports, the type names it brings into scope, the closure of
what it reaches. Each part derived the fact again from the text. `parse_forge_with_imports` is called from 95 places
in 37 files, and a walk of a statechart's imports parses every document it reaches; one generation runs many such
walks. Mass-licensing's claim 20 measured a generation that took 15.28 s, of which almost all was the same few documents
parsed and schema-validated hundreds of times. Compiling the schema once per thread and keeping each parse per thread
brought it to 0.59 s (item 671).

The first form of that parse memo was keyed by the text and its label, on the claim that a parse is a function of
them alone. It is not: a parse resolves each named bound (`bytes[frame_max=64]`) to the number the deployment gives
the name (`crate::limits`). A build script that generated one document as written and the next larger was handed the
first parse for the second, and refused it (the queue returned item 669). The memo was then made to keep the limits
each parse read and to give a parse again only while those reads hold. That is the general structure, and the
problem it solves is not particular to parses: every derived fact the generator keeps, or will keep, has the same
hidden inputs, and a memo that forgets one of them is wrong in the same way.

The structure is the one incremental compilers use: a database of queries, each a function of its key and of the
inputs it read, memoised with the record of those reads and reused only after the record is verified (the verifying
traces of Mokhov, Mitchell and Peyton Jones, "Build systems à la carte", ICFP 2018; the query system of rustc and its
library form salsa; demanded computation graphs, Hammer et al., PLDI 2014).

## Decision

### D1. An input is read through one accessor that records it

The inputs of a generation are the files it reads, the limits the deployment gives (`crate::limits`), the arguments the
command line gives the root document (`type_param`'s `--type-arg`, `--bound-arg`, `--algorithm-arg`), and what is
fixed for the process: the generator itself, its schemas and its registry, named by the generator's digest. Every read
of an input that is not fixed for the process goes through one accessor, and each accessor records the read in every
query open on the thread: a file by its path and the digest of what was read (or its absence), a limit by its name, the
number the element wrote and the number it got, a root argument by its name and value. A file reached through
`confine::with_documents` is read through the same accessor and recorded the same way, by the digest of the text held.

A read that does not go through an accessor is an untracked input, and a query whose value depends on one is wrong
when that input changes. So the accessors are the only way in: the parsers and the generator read no file except
through `confine` (already the rule, which `tests/document_files_pass_through_confine.rs` holds), and no thread-local of the generator is read by a query
except through its accessor.

### D2. A query keeps its value with its reads and is given again only while they hold

`query::get(kind, key, compute)` answers the value of `compute` for `key`. Computing it opens a recording; the value is
kept with the reads made while it ran (D1), including those of queries it asked, which are recorded as reads of
those queries. Asked again, the kept value is given only when every read holds: each file has the digest recorded, each
limit resolves to the number recorded, each root argument has the value recorded, each query read gives the same
value. Otherwise it is computed again and replaces the entry. A value given again replays its reads into the queries
open around it and into the thread's own records (`limits::declared`, `limits::unused`, the reads a depfile names), so
a run that reuses a fact reports what a run that computed it would.

A query that ends in a refusal keeps nothing: the refusal ends the run that meets it, and the diagnostics are made by
the computation that reports them.

The database is per thread, as the inputs it tracks are, and lives for the process. A process that generates once
pays one computation per fact. A process that generates many times, a build script or a workbench, verifies each
reused fact by its reads, so an edited file is seen as edited. The database is bounded by a count of entries and
cleared at it, which no single generation reaches.

### D3. The facts a generation keeps

Each is a query of D2, and each caller that derived it becomes a lookup:

1. `parse(document)`: the parse of one document under its label (`parse_forge_with_imports`).
2. `imports(document)`: its imports resolved to the documents they name.
3. `type_scope(document)`: the names its imports bring into scope (`forge::import_source::type_scope`,
   `forge::generator::import_type_scope`).
4. `closure(statechart)`: every document it reaches (`import_closure::walk`, `import_closure::reads`).
5. `named_unit(document, backend)`: that the backend writes the unit of the document (`forge::named_units`), which each
   document that names it asks. Its value holds nothing: a refusal is not kept, and is made again where it is asked
   again.
6. `int-ranges(algorithm, scope)`: what the analysis of an algorithm's integers found and proved
   (`forge::int_ranges`), asked by the pass that refuses the algorithm and by the backend that writes what was proved.

Another fact joins the list when a second caller needs it, by the same rule.

### D4. A query's value is a function of its key and its reads

This is the determinism contract of docs/SCE_CODEGEN_DETERMINISM.md carried to every fact. A query reads no clock, no
environment and no thread-local except through D1, and a value that is reused is the value computing it again would
give. A run with `SCE_QUERY_VERIFY=1` computes every query again on each hit and compares the two values, refusing the
run with the query and the key named when they differ: an untracked input found as a fault, not as a wrong file later.
The test lanes of `sce-build` run their generation tests with it set.

### D5. One generation parses each document once

A test of `sce-build` generates statecharts that import a deep and wide closure, with `--timings` (D6), and holds that
the number of parses equals the number of distinct documents the closure holds. A wall-clock budget is not the test:
it depends on the machine, and a count does not.

### D6. The report

`--timings` reports, per document generated, each query kind's computations and reuses and the time computing took,
beside the phases it reports already. A reuse that verified and failed is counted as a computation.

## Order of work

1. The parse query with the limits it reads: `limits::reads_of` and `parsed_once` (item 671).
2. The module `query`: D1's accessors for files, limits and root arguments, the recording stack, verification and
   replay; `limits::reads_of` becomes its limit kind; `parsed_once` becomes `parse` over it, now also recording the
   files it reads.
3. `imports` and `type_scope`, and every caller turned into a lookup.
4. `closure`, with `import_closure`'s walks over it.
5. D4's verify mode and its lane; D5's test; D6's report.

## Progress

Every step of the order of work is done.

- Step 1: fa52fae1ac. Step 2: 326943dbdc, 63898779de, with the report of `--timings` (66b2cd39e9). Step 3:
  6860835f2a, ae3c757416, b20f371b29. Step 4: 14f498330f.
- Step 5: 3232f64d6a, b6fe8e1387, and the lane.
  - D4: `query::get` asked from a kept value under `SCE_QUERY_VERIFY=1` (`query::VERIFY`, read once per process)
    computes the fact again and refuses the run, naming the kind and the key and the first line where the two values
    part, when they differ or when the computation is now refused. Its tests are in `sce-build/src/query.rs`. The
    lane: `scripts/gates/workspace-tests.sh` exports the variable, so every generation the workspace suite makes, by
    the library or by `sce-codegen`, is verified.
  - D5: `sce-build/tests/one_generation_parses_each_document_once.rs` generates `static_grow_2` (nine documents, four
    imports deep, most imported more than once) and `static_composed_relay` with `--timings` and holds the count of
    the fact `parse` to the documents each closure holds, each document once; and holds a run under
    `SCE_QUERY_VERIFY=1` to the files and the counts of a plain run.
  - D6: the report says whether its run verified (`verified`), and counts what a run that does not verify counts.

### Decided while building step 5

The record left three things open; each is answered by the verifying trace of Mokhov, Mitchell and Peyton Jones (ICFP
2018), which this record adopted in its context: a kept result is checked by running its task again against the store,
its dependencies fetched as any fetch is, and comparing the result with the one recorded.

1. **What the computation made again reads.** The store: a fact it asks is asked as any fact is, and verified as well
   where it is given again, so the innermost fact that read an untracked input is the one named. It is made apart from
   the run: its reads are made in no recording of the run's, and `crate::timings` records nothing of it, so the value
   given, the reads replayed and the counts reported are those of a run that does not verify (`query::apart`,
   `timings::unrecorded`).
2. **How two values are compared.** By their structural rendering (`Debug`), which every kept value has and which names
   where they first part, as the trace compares a value by its hash rather than by an equality each value must
   declare. A derived rendering shows every field, and no kept value holds a hash map, whose rendering would follow its
   order. Comparing by `PartialEq` would have needed the equality derived over the whole forge model for a check that
   runs only in a lane.
3. **How the run is refused.** By a panic naming the fact and its key. A difference is a fault of the generator, not of
   a document, so it is no diagnostic of the wire (SCE_ERROR_CONTRACT.md); rustc's incremental verification reports
   the same fault the same way, as an internal error.

### A fact of values held in memory (amendment of 2026-12-27)

The facts 1 to 5 are named by a document, or by a document and a backend. The judgement of an algorithm's body is
asked of a parsed model and of the scope its names are read in, which no path names, so its key is the digest of
everything the analysis is handed, as it renders (`query::digest_of`). That is not the key the alternatives below
refuse, which lists the inputs of the generation a computation could read: those are still recorded as they are read,
and the arguments of the computation are not inputs but the question.

- A field added to the scope is in the key from the day it is added, since the whole of it is rendered. So the scope
  (`forge::types::TypeCtx`) holds ordered maps alone: one whose order differs from one map to the next would render a
  question otherwise each time it is asked.
- A backend that read the body in a scope of its own would ask another question, and be answered it. That is right and
  dear, so a test holds that none does: `sce-build/tests/one_generation_judges_each_algorithm_once.rs` counts one
  judgement for each algorithm a generation reaches, on every backend.

What remains: no step. The first run of the lane under `SCE_QUERY_VERIFY=1` is the first check of every fact a
generation keeps; a fact it refuses reads an input that is to be made a read of D1, at its accessor.

## Alternatives rejected

- **Key a fact by everything it could read.** Keying the parse by the whole set of limits is correct and reuses
  less than it could, since a document reads only the names it carries; and it is the same mistake waiting for the
  next input: a key lists what the author remembered, a recording lists what was read.
- **Thread the inputs as parameters.** Every parser would take the limits, the root arguments and the file reader.
  That is the second way of saying what one scope says, which `limits` was written to avoid, and it does not keep a
  fact: the cost was the recomputation, not the reading.
- **Adopt salsa.** Its model is this one. It asks every value it keeps to carry the database's lifetime and its
  update trait, and the inputs to be declared as input structs before a query reads them. The generator's inputs are
  found while it reads (a document names the next one), its models are plain values shared with every backend, and
  the thread-local scopes it already has are D1's accessors. The algorithm is adopted; the library is not. Revisit if
  a long-lived process needs invalidation finer than verifying a trace.
- **Keep the per-call memos.** Each memo would carry its own key and its own idea of its inputs, which is how item 669
  happened.
