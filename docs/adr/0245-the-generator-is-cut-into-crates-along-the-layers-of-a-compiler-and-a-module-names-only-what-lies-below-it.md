# ADR 0245 — The generator is cut into crates along the layers of a compiler, and a module names only what lies below it

- Status: Accepted (2026-12-25)
- Date: 2026-12-25
- Scope: `sce-build` (its manifests, build script, sources and tests), the crates cut out of it under
  `sce-build/crates/`, `tools/crate-layers/` (new: the map of modules to crates and the program that holds the sources
  to it), the gate `crate-layers` (new), and whatever names a path under `sce-build/src`
- Related: ADR 0237 (the Bazel build graph, whose steps (b) and (d) wait on this order), ADR 0097 (the digest that
  names a generator), ADR 0163 (whose JSON value type is being written while this order runs)

How the numbers below were obtained. A number is *measured* where it was read off a build, *counted* where
`tools/crate-layers/crate_layers.py` or a script over the same reader read it off the sources of f1d9125a4c, and
*modelled* where it was computed from the two. No crate has been cut yet, so every number about a cut is modelled, and
the landing that makes the cut measures it (D6).

## Context

### What the one crate costs

`sce-build` is one crate of 584 files and 44.8 MB of Rust: 14.0 MB of code outside tests, comments and white space,
10.4 MB of unit tests, and the rest comments. Building `sce-codegen` from nothing takes (measured, 8 cores) 278 s and
881 CPU s with a peak of 10.0 GB, of which the crate itself is 250 s; its front end is 71 s of one thread, and its
code generation holds the peak. A second profile read 418 s and 958 CPU s. `cargo check --lib --bins` takes 65 s and
4.7 GB.

Every one of those is paid again for any change, because a crate is the smallest thing cargo, a compile cache and Bazel
rebuild. Over the last 60 landings, 45 changed something this crate is compiled from; over the last 400 commits, 174
did, 62 of them without touching its sources (a template, a runtime crate it links, a standard document).

### What is in the way

rustc takes a reference in either direction inside one crate, and the sources use that freedom: 258 of its 302 modules
stand in one strongly connected component (counted). It reads as one knot and is not one. Taken by item instead of by
module, the largest component is 1.9 MB, 14 per cent of the code. The modules mix layers; the code mostly does not. A
type the whole crate speaks of is declared in the module that first needed it, which happens to be a printer.

### An earlier count, corrected

The count this decision was asked with differs in these places, and the figures here replace it.

| Said | Counted |
|---|---|
| 45 MB of code | 44.8 MB of source, 14.0 MB of code |
| 201 of 304 modules in the component, so 40 of 45 MB is one knot | 258 of 302 modules by module, 1.9 of 14.0 MB by item |
| `forge::diagnostic` names the mesh 49 times | 1 site of code; the rest are in its tests (267) and in documentation |
| about 120 references into the upper modules | 35 to take `formal`, the command line, `diagram` and `ttcn3_export` out (D5); 55 more for `mesh`, beside the part of `lib.rs` that drives it |
| 41 of the last 60 landings recompile the crate | 45, with the templates and the linked crates counted |
| 174 of 400 commits did not touch the crate | 174 of 400 did |

## Decision

### D1. The layers

A compiler is a line of passes: text, diagnostics, model, reading, checking, lowering, printing, driving. Each pass
names the passes before it and none after. The generator is cut along that line. `tools/crate-layers/layers.toml` is
the one statement of which module goes to which crate; this table is a summary of it.

| Crate | Step | Code KB | What it holds |
|---|---|---|---|
| `text` | 1 | 356 | names, literals, grammars of a document and of a generated file; the target languages |
| `diagnostic` | 2 | 606 | the codes, the record, the error types of every pass up to the printers |
| `model` | 3 | 749 | the statechart's and Forge's models, the types, what a model answers of itself |
| `read` | 4 | 1,249 | the parsers, imports, XInclude, templates of documents, the schema validator |
| `check` | 5 | 1,890 | the judges of a document: the static data model, links, seams, reachability |
| `lower` | 6 | 1,998 | expressions, codecs, views, bodies, each turned to what a printer prints |
| `print` | 7 | 111 | what the printers of every lane share, the template environment |
| `print-rust`, `-cpp`, `-c11`, `-go`, `-kotlin`, `-python`, `-swift` | 8 | 402, 259, 244, 131, 177, 146, 156 | one lane each |
| `mesh` | 8 | 572 | deployments, topology, the mesh's transports |
| `records` | 9 | 348 | what a run writes beside code: tables, reports, manifests, overlays |
| `diagram` | 10 | 148 | the printed diagram |
| `ttcn3` | 10 | 131 | the TTCN-3 export |
| `emit` | 10 | 1,931 | the renderers of a whole machine and the library's entry points, which call the lanes |
| `conformance` | 11 | 119 | the conformance harnesses |
| `formal` | 11 | 1,866 | the judges of ADR 0115 and the models they judge |
| `build` | 12 | 448 | the command line, the actions, the C interface: `sce-build` itself |

**Direction.** A module names its own crate and crates of a lower step, never one of its own step or above. So a lane
names no other lane, which 179 places do today (each reaches into the Rust lane for a helper that belongs to `print`).

**Where the sources already follow it.** Nothing below names `diagram` or, outside one test, `conformance`. What stands
below `formal` and `ttcn3` names one function and four constants of the first and one function of the second, the
digest of D5 aside. Within `forge`, the order
of parser, checks, lowering and printers is the order the code runs in, and a refusal already implements
`SingleDiagnostic` in its own family's module.

**Surface.** A crate offers what the crates above name, and no more: 314 names of `text`, 61 of `diagnostic`, 714 of
`model`, 109 of `read`, 564 of `check`, 439 of `lower`, 110 of `print`, 19 to 34 of a lane (102 of Rust, while others
reach into it), 108 of `mesh`, 136 of `emit`, 138 of `formal` (counted). A name opened for a sibling crate becomes
plain `pub`. What a consumer may rely on is what `sce-build` documents and not what the compiler lets through, as it is
today for the `pub` items nothing documents.

### D2. The lanes can be cut apart, and what they share is small

`forge::generator` is 7.3 MB of source and 3.1 MB of code. Cut by language it gives the seven crates above, because
its language files already hold one language each. They name 115 items of the trunk, whose closure is 199 items and 141
KB; 34 more items (13 KB) lie in `rust_source` and are of no language. Those are `print`. Ten references go from that
shared part back into a lane (the admission plan asks each lane how it spells a set), and become a function the lane
hands in. The trunk calls the lanes from 88 items and stays above them, in `emit`. Some 0.6 MB of the trunk is code of a
single language that has not moved to its lane yet; it follows when a change of that lane touches it.

Seven crates buy little time over one: a mean share recompiled of 0.62 against 0.64 over the last 400 commits, since a
commit that touches one lane and nothing below it is rare (12 of 174). They are cut because the compiler then holds that
no lane names another, a lane's unit tests are compiled without the other six, and a lane is the unit a landing is
judged by.

### D3. The back references, by kind

5,813 places in code name a layer above their own, and they name 799 things; 1,567 more are in unit tests (counted).

| Kind | Places | Names | The fix |
|---|---|---|---|
| A type declared above its first user | 3,897 | 209 | The declaration moves down with its own methods. `generator::Language` alone is 1,812 places in 117 modules; the expression tree of `forge::expr` about 950 |
| A function in a layer above its use | 1,636 | 504 | Moves down. 537 places are the naming and escaping functions of `filters`, which are `text` |
| A constant likewise | 151 | 73 | Moves down |
| An import of a module | 96 | 7 | Follows what it is used for |
| The identity of the program | 20 | 1 | `GENERATOR_SOURCE_DIGEST` is handed in by the writer of the record (D5) |
| A diagnostic variant naming an upper type | 6 | 1 | `ForgeError::Mesh` (D4) |
| The registry of the embedded templates | 4 | 1 | The registry stands with the printers' environment, handed to what reads a template |
| Methods away from their type | 3 | 3 | A trait of the upper crate, or the methods move |

Moving the misplaced items, 1,578 of them and 792 KB, leaves 231 pairs of items that are real inversions. They are of
three sorts: a reader that calls a judge while it reads (the parser asks the static data model, the link rows, the
native actions), where the driver runs the check after the reading; a check that prints (`native_action`, `seam_call`,
`host_invoker_interface`, `view::rust`, `link_coupling`, `saved_migration`), whose printing half goes to `lower` or a
lane; and a module of `text` that raises a `ForgeError`, which belongs a layer up.

No registry of kinds was found that names every member from below: `codegen_matrix` names kinds and languages, which
are data, and the kind catalog names no printer.

### D4. One list of codes, whoever raises them

`DiagnosticCode` stays one closed enum in one crate, `diagnostic`, with `ALL_DIAGNOSTIC_CODES` beside it, the appendix
of `docs/SCE_ACCEPTED_SUBSET.md` and the schema. SCE_ERROR_CONTRACT.md asks for one closed list a consumer can
enumerate; it asks nothing about who raises a code. A crate above raises a code by naming its variant, so a new code is
an edit of `diagnostic` and recompiles everything, which is right: every consumer of the list has changed. The tests
that hold the list to the appendix and to the schema (`acceptance_doc_covers_every_code` and its neighbours) read only
the enum and the documents, and stay in that crate.

What crosses is the family's error, not the code. The families above already implement `SingleDiagnostic` in their own
modules. The one exception is `ForgeError::Mesh(Box<MeshError>)`: it becomes a boxed `SingleDiagnostic` (an error, sent
and shared between threads), its two `From` go to `mesh`, and the places that match on the variant (eight in tests, one
in the command line) ask for the family by a downcast. `ForgeError` is public, so the landing that does it carries a
section of `docs/SCE_CODEC_CONSUMER_MIGRATION.md`.

The golden table of a family stands in the unit tests beside its error. The tests of `forge::diagnostic` held a sample
of every family's records (297 places), and may name only what lies below that module. A family raised above it is named
there with the stage of its records (`RAISED_ABOVE`), and the test beside the error holds what the one table held:
every code of the family has a record, to the byte and valid by the schema, and each is as the catalogue of
SCE_ERROR_CONTRACT.md lists its code. A family with neither a place there nor a record in a table is a failure as it is
now. One test of `sce-build` with every table in it was the other way: it is one more binary to link, and no lane that a
change of the contract's document starts runs it, where the library's unit tests are run by one already.

### D5. The witness digest is the first obstacle

`SCE_GENERATOR_SOURCE_DIGEST` covers every source of the generator, and sixteen files below the top write it into what
they print. The crate that holds it is recompiled by a change anywhere, with all that is above it. So while a lower
crate holds it, no cut buys anything. It moves to the topmost crate, which stamps it: a record says what was found, and
the program that writes the record says which program it is. The run-time digest covers the templates and schemas
embedded in the binary and stays with them.

The same holds for the crates the generator links. The part of the crate below `formal` and `ttcn3` needs
`sce-rust-runtime`, and through it four more crates of the runtime, for two answers: `document_tables` asks the runtime
whether an event matches a descriptor, a question `event_descriptor` of the same crate answers, and `json_depth` reads
the depth to which a JSON text is read, a number. Of the 174 commits, 53 touch those five crates and 26 of them touch
nothing else the core is compiled from. Those two lines are why they would go on recompiling the core: with them the
first cut's share over the 400 commits is 0.89, without them 0.76. What the core goes on linking are leaves. One of
them, the reference evaluator of a view, brings `sce-portable-bytes`, which changes with the collections of the Rust
runtime: it costs the first cut one hundredth of the share over the last 200 landings and over the last 1,000 commits,
which the table of D6 counts.

### D6. The order

A back reference is taken away before a crate is cut, in landings of their own that move no file, and the gate holds
what they won. The cut itself then rewrites manifests and paths and no logic. Landing 2 is taken in two, and landing 3
is not taken (the amendments of 2026-12-27).

| Landing | Crates after | Back references taken away | Names opened |
|---|---|---|---|
| 1. The top, `formal`, `diagram`, `ttcn3` leave | 5 | 35, and 37 in tests | 179 |
| 2. `print`, the lanes, `mesh`, `records`, `emit`, `conformance` leave | 17 | 3,664, and 1,162 in tests | 952 |
| 3. `read`, `check`, `lower` leave; `text`, `diagnostic`, `model` are what remains | 20 | 1,718, and 158 in tests | 167 |

What each buys, modelled: the mean share of the code recompiled by a landing or a commit that recompiles any, the wall
time of a build from nothing on 8 cores, and the largest crate, which is what one compiler process holds.

| After | Last 60 landings | Last 200 | Last 400 commits | Last 1,000 | Cold build | Largest crate |
|---|---|---|---|---|---|---|
| today | 1.00 | 1.00 | 1.00 | 1.00 | 250 s | 14.0 MB |
| 1 | 0.94 | 0.91 | 0.76 | 0.74 | 205 s | 11.5 MB |
| 2 | 0.84 | 0.84 | 0.62 | 0.59 | 140 s | 7.1 MB |
| 3 | 0.74 | 0.78 | 0.55 | 0.52 | 110 s | 1.9 MB |

- **A landing** gains least. It stacks many changes, and most stacks touch a low layer: half the landings still
  recompile three quarters or more after the third cut. Landing 1 takes 6 per cent off what a mean landing recompiles:
  about 45 of the crate's 770 CPU s, because 42 of the 45 landings change something the core is compiled from and
  rebuild it as today. Landing 2 takes 16 per cent and landing 3 takes 26, about 200 CPU s. That is no cure of the
  landing queue: a landing runs the gates it ran before, and none is left out for the cut (see Gates below).
- **A single commit** gains more. Of the 451 that recompile the crate among the last 1,000, 139 recompile a third of
  the code or less after landing 1 and 235 after landing 2; landing 3 leaves that count and makes the rest cheaper.
- **Memory.** The peak of one compiler falls with the largest crate, about 0.7 GB per MB on today's figures: 8 GB after
  landing 1, 5 GB after 2, under 2 GB after 3. The peak of a machine building everything falls far less, because the
  crates of one step compile at once: 13.8, 12.7 and 9.8 MB of code live at a time against 14.0. A machine that cannot
  hold today's build can hold landing 3's by running fewer jobs, which it cannot do with one crate.
- **CPU.** The seconds of a cold build do not fall. The same code is compiled, and each crate adds its own overhead.

What one touched file recompiles, in MB of the 14.0:

| Touched | today | 1 | 2 | 3 |
|---|---|---|---|---|
| the command line, an action | 14.0 | 0.4 | 0.4 | 0.4 |
| `formal` | 14.0 | 2.3 | 2.3 | 2.3 |
| `diagram`, `ttcn3` | 14.0 | 0.6 | 0.6 | 0.6 |
| `emit` | 14.0 | 14.0 | 4.2 | 4.2 |
| a lane | 14.0 | 14.0 | 4.3 to 4.5 | 4.3 to 4.5 |
| `mesh`, `records` | 14.0 | 14.0 | 4.7 | 4.7 |
| `print` | 14.0 | 14.0 | 5.9 | 5.9 |
| `lower`, `check`, `read` | 14.0 | 14.0 | 14.0 | 8.9, 10.7, 12.1 |
| `text`, `diagnostic`, `model` | 14.0 | 14.0 | 14.0 | 14.0 |

**After a change of `forge` the cuts save little.** Of the last 399 commits of main that changed a source under
`sce-build/src/forge` (counted 2026-12-26 at 60a205970e), 323 touch a file of `lower` or of a layer below it. Such a
change recompiles every byte of the 14.0 MB after landing 1 and after landing 2 as it does today, and 8.9 MB or more
after landing 3. The other 76 touch printers and the emitter alone, and landing 2 is what they gain from. Landing 1
takes no CPU second from any change of `forge`; it takes wall time, where the machine has cores to compile what was cut
beside the core, and on two cores next to none.

Splitting `text`, `diagnostic` and `model` from each other moves the shares by one hundredth. It is not a landing of
this order; the map keeps the three apart so that the checker holds their direction, and they are one crate.

**Acceptance.** Each cut's landing records in this file, by a run on a machine with the cores of the measurement above:
`cargo build --timings` of `sce-codegen` from nothing (CPU seconds, wall, peak memory, and the largest unit), and the
units a build redoes after one line is changed in one file of each crate. A cut whose touched crate rebuilds a crate
below it has failed. The modelled figures above are replaced by the measured ones, and an order whose first cut misses
its model by a quarter is looked at again before the second.

**Gates.** No gate's inputs narrow by the cuts alone, and none is promised. A gate that runs the generator is keyed on
the program, the program is every crate, and its digest covers every source, comments included. What narrows is the
compilation inside a gate, which a compile cache keeps per crate, and the unit tests, which run per crate. A gate that
judges a lane could stop at the unchanged output of the generator, and that needs Bazel's early cutoff (D8).

### D7. The first landing

Taken first because it moves the most for the fewest references: 2.6 of 14.0 MB for 35 places, and the two repairs of
D5 without which every later cut is worthless. `mesh` is not in it: 55 places below name it, and `lib.rs` drives it.

**Where things go.** The rest of the crate does not move. It becomes the package `sce-gen-core`, whose manifest is
`sce-build/src/Cargo.toml` and whose root is the `lib.rs` that stands there. `sce-build/Cargo.toml` stays the package
`sce-build`, with its features, its program and its 902 integration tests, and its library is a new
`sce-build/crates/facade/lib.rs`. So each file moves once, on the day its own crate is cut, and never with the
remainder; 246 of the 273 mutation casefiles that name a source of the generator name only files that stay. What moves
stands under the one directory `sce-build/crates`, the facade too, so each filter, glob and walk of `sce-build/src`
gains one line beside it, in the first commit of the cut, and none in the later ones.

| Package | Directory | Files moved there |
|---|---|---|
| `sce-gen-core` | `sce-build/src` | none; it keeps 445 files |
| `sce-gen-formal` | `sce-build/crates/formal/src/formal/` | `src/formal/**` but `allowlist.rs`, and but the pins and the procedures of the tools, which go to `tools/formal/` |
| `sce-gen-diagram` | `sce-build/crates/diagram/src/diagram/` | `src/diagram/**` |
| `sce-gen-ttcn3` | `sce-build/crates/ttcn3/src/ttcn3_export/` | `src/ttcn3_export/**` |
| `sce-build` | `sce-build/crates/facade/` | `src/cli/**`, `src/action/**`, `src/bin/**`, `src/ffi.rs`, `src/formal/allowlist.rs` |

148 files move. Each keeps its module's name and its `crate::` paths: the root of a cut crate declares the module it
holds and imports the crates below by glob, so `crate::forge::x` in a file of `formal` reads as before. The facade
re-exports: `pub use sce_gen_core::*`, `pub use sce_gen_formal::formal`, and so on; a path `sce_build::a::b` of today
stays one.

**The back references, each with its fix.** `crate_layers.py --cut formal build diagram ttcn3` prints every one with
its line.

| What | Places | Fix |
|---|---|---|
| `GENERATOR_SOURCE_DIGEST` in the core: `forge/diagnostic.rs` 138 and 6071, `forge/xsd_validator.rs` 114 | 3 | `Diagnostic` loses its field `generator` and its `Serialize`. `Diagnostic::written_by(generator)` gives the record a writer serialises, the stamp third as now. There are two writers: the command line's `emit_ndjson` and `sce-build-wasm` |
| the same: `annotation_overlay.rs` 360, `transition_table.rs` 597, `source_hash.rs` 88, `forge/kind_catalog.rs` 1475, `forge/ast_export.rs` 134, and `diagram/json.rs` 296 | 6 | The constructor takes `generator: &'static str`. Its callers are the command line (one each, two for `SourceHashLine::of`, none for `ForgeAstEnvelope::new`), `sce-build-wasm` (the overlay), the unit tests beside each, and the tests `forge_ast_export`, `broadcast_log_kind` and `a_diagram_is_told_the_closure_not_the_id_set` |
| the same in `formal`: `verdicts.rs` 223 and 864, `units.rs` 576, `seams.rs` 1245, `run_store.rs` 87, `obligations.rs` 628, 964 and 975, `discharge.rs` 279, `costs.rs` 164, `attestation.rs` 187 | 11 | A judge takes the identity it judges as, a value the command line makes once and hands to each command of `formal` |
| `env!("SCE_GENERATOR_SOURCE_DIGEST")` inside `Diagnostic::TERMINAL_FALLBACK_NDJSON` (`forge/diagnostic.rs` 6120), which the checker does not see and the compiler refuses | 1 | The constant moves to `cli/mod.rs`, its only user, where a test holds it to the record serde writes |
| `formal::document_model::events_with_data`, asked by the seven renderers, `link_coupling` and `forge::generator` (twice) | 10 | A new module of the core, `forge::held_kinds`, holds the kinds of value a model holds and which type of a document is of one: `Held`, `Width`, `Unheld`, `held`, the words TLA+ keeps, the payload of each event and `events_with_data`, out of `formal/document_model.rs` and `formal/static_terms.rs`, which import them back at their old paths. How TLA+ writes a value of a kind (its type, its predicate, its first value) stays in `formal`, as the trait `TlaForm` |
| four `DEFAULT_*` bounds of `formal::seam_model`, read by `forge/generator/seam_sim_world.rs` | 4 | They move to `forge::seam`, whose world they bound |
| `ttcn3_export::names::unit_name`, one line over `filters::to_snake_case` | 1 | Moves to `forge::generator::test_template_walk`, its user below; `names` re-exports it |
| `sce_rust_runtime` in `document_tables.rs` 489 | 1 | `event_descriptor::attribute_matches`, which reduces a descriptor by the same rule. The runtime's matcher was called so that the table is decided by the function the engine decides by; two tests hold the two functions equal: `a_transitions_enabling_events_are_the_rows_its_event_enum_numbers` over every descriptor and event of the suite's documents, and `a_build_and_a_rust_machine_match_a_descriptor_alike` over every spelling the clause gives |
| `sce_rust_runtime` in `forge/json_depth.rs` 37, which came with the bound on a JSON text's depth | 1 | `sce_json_text::MAX_DEPTH`: the number moves to the leaf crate that holds the JSON text, which the runtime links already, and both sides read it there. No second number is held to the first by a test |
| `seam_contract_module_file` of `lib.rs`, which returns a type of `formal` (the map already places it there) | 1 function | The function moves to `formal`; the facade re-exports it at its old path |
| Tests: 30 places of `formal_golden_entries` in `forge/diagnostic.rs`; 7 that compare a stamp | 37 | The table moves to the tests of `formal::error` (D4); the seven stamp a text of their own |

Three helpers only a test build has were used across the cut, and none is handed out: a feature of the core that a
development dependency asks for is on in a test run and off in a build, so the two would compile the core, and all above
it, once each. The test of `formal` that an import outside the confined folder is not read goes, since
`tests/formal_judge.rs` holds it with the program itself (`an_import_outside_the_confined_folder_is_not_read`). The one
that reads back the text a grammar prints takes its codec from a parsed statechart, as a lift does. `test_executable` is
a file of the integration tests included by its path, and each crate that runs a stand-in includes it.

**Visibility.** 179 names become `pub`: 169 of the core in 31 files, most in `forge/generator/test_tables.rs` (25),
`forge/expr.rs` (24) and `forge/generator.rs` (22), and 10 of `formal` for the command line. Each is one word on one
line. They are the names an upper crate writes, the members it reaches, and the types the signature of either shows,
which clippy refuses to be narrower than what shows them. A member of a type the upper crate never names is found by the
compiler at the cut.

**Paths.** A unit test finds its fixtures and the rest of the checkout from the directory of the package `sce-build`,
which `env!("CARGO_MANIFEST_DIR")` gives while that is the package it is compiled in. The 221 lines that said so, all
in unit tests, name the constant `PACKAGE_DIR` of their crate's root, which only a test build has. Every crate the cut
leaves gives it the value seen from its own manifest, the command line's too, whose manifest then stands elsewhere: a
`const fn` takes the last components off, and no test changes. A variable the build script sets was the other way, and
is not open: its value would be the path of a checkout, and the script may hand the compiler only what the tree
determines, so that the same sources make the same binary wherever they stand
(`the_build_script_hands_the_compiler_only_what_the_tree_determines`).
28 relative includes of moved files gain the steps their file goes down: two in a cut crate, one in the facade.

**The build script** divides with what it does. `sce-build/build.rs` keeps the witness digest. The core's copies the
files the core compiles in, embeds the templates, the schemas and the standard library with the run-time digest, and
reads off the templates the names they write (docs/adr/0097); `formal`'s copies the modules of `docs/formal` it
stages, so an edit of one recompiles `formal` and the top. All three read `generator_witness.rs`, whose lists gain
`sce-build/crates` and the new manifests.

**Commits**, each building and passing alone:

1. The digest is stamped by the writer (20 places and the constant). Consumer-visible: a section of the migration
   document says that a library user writes `record.written_by(sce_build::GENERATOR_SOURCE_DIGEST)`. The wire does not
   change by a byte.
2. The kinds a model holds, the seam bounds and `unit_name` move below their users.
3. `document_tables` asks the crate's own matcher and `json_depth` reads its number from `sce-json-text`; `layers.toml`
   lets `ttcn3` and `formal` alone link the runtime.
4. The golden table of `formal` moves beside its error. `layers.toml` closes `build`, `formal` and `ttcn3`.
5. The 179 names are opened, the tests of `formal` ask for what is public in place of two helpers, and the unit tests
   name the package's directory by one constant.
6. The cut, in four commits in the order of this table, the command line first and the judges after it (the letters
   are names, given before the order was settled):

| Commit | Files moved | Lines the script rewrites | Left to a person | Ledger bindings |
|---|---|---|---|---|
| 6a. `sce-gen-core` beside the command line | 16 | 166 in 47 files | 141 lines | 50 |
| 6d. `sce-gen-formal` | 92 | 329 in 86 files | none | 0 |
| 6b. `sce-gen-ttcn3` | 14 | 14 in 7 files | none | 0 |
| 6c. `sce-gen-diagram` | 26 | 14 in 7 files | none | 5 |

1 to 5 move no file and can land one at a time as they are ready, 4 after 1 and 2. With them goes one that no layer
asks for and the cut needs: the checks that walk the generator's sources take them from its packages.
`sce-repository-tests/src/generator_sources.rs` reads the members of the workspace under `sce-build/` and the directory
of each one's library, and a package that gives no file ends the walk. Twelve places walked a directory by its name,
seven of them as a `join("src")` that no search for the path finds. Such a walk does not fail when files leave its directory, it
reads fewer, and nine of the twelve would have passed so.

**Why four, and why each builds alone.** The change of the package's name is the one step that cannot be divided, and it
comes first. `cli` names `formal` 299 times, `diagram` 37 and `ttcn3_export` 6, so while it stands in the package of the
core, a crate cut from the core would be linked by the core and link it, which cargo refuses. In 6a the name `sce-build`
goes to the package of the command line and the rest becomes the core: `--cut build` names no reference left in the core
to the command line, the action store, the C ABI or the digest, and the three other crates stay modules of the core for
as long as they are not cut. After it only the facade names each of the three, and none of them names another. The tree
6a leaves was made on a copy: there `--cut` finds no back reference for `ttcn3`, for `diagram` or for `formal`, each
asked alone, and manifests drafted for each of the four resolve offline with no package from outside that the lock did
not hold. So 6b, 6c and 6d go in any order, and one that is not ready holds up none of the others. What this does not
show is that the compiler agrees; the first check of each does. The judges go first of the three because they are the
most: of the 45 s the model takes off a cold build on 8 cores, about 32 are theirs, 8 the command line's and 5 those of
the two others together (the 45 shared out by the code each moves, 1.85, 0.45 and 0.3 MB), and so is most of the fall
in the peak of one compiler.

What a person writes in each commit:

- **6a**: `sce-build/src/Cargo.toml` and `build.rs`, the facade's `lib.rs`, the split of the package's own manifest and
  build script, a `BUILD.bazel` for the core, the two packages' tables of features, the profile table of the core, the
  witness's lists, and `sce-build/crates/**` beside each filter and glob of `sce-build/src`: 57 lines of 30
  workflows, 25 of 22 gate entries, 7 build files, the scripts, the enrolled paths of the ledgers and 7 tests. The
  integration tests link by their own package's manifest, so `minijinja`, `quote`, `regex`, `roxmltree`,
  `sce-rust-regexp` and `serde_yaml_ng` become development dependencies of `sce-build`. The unit tests go
  with their crate, so 61 casefiles, the gate `doc-content`, the ignored tests `formal-models` names and the commands
  written in a dozen texts select `-p sce-gen-core`, or both packages. One name is missed quietly:
  `workflow_trigger_coverage` follows a read of the tree through the linked libraries by the name each crate has in its
  manifest, and a test names what the facade re-exports, as `sce_build::x`, while the facade names a module of the core
  as `crate::x`. Every package of the generator is read there under the facade's name
  (`the_generators_crates_are_read_under_the_name_a_caller_has_for_them`), and so are the crates only the core links
  (`a_crate_only_the_generators_core_binds_is_linked_here`). A package that stands inside another one's directory was
  also new to the reader of what a build script reads: the `..` its paths start from named the outer package, and every
  gate that builds the generator was keyed on the whole tree.
- **6d**: a manifest, a root of a few lines with `seam_contract_module_file`, a build script, a `BUILD.bazel`, the
  profile table, the line of the core's `lib.rs` that leaves and the `pub use` in the facade that takes its place. The
  feature `cli` leaves the core, whose `toml` stays a development dependency for the unit test that finds the
  packages, and the core exports the macro `checkout_file`, hidden from its documentation. Both build scripts copy by
  one function, and one question of the witness's list, `compiled_in_by_the_judges`, says which of the two copies a
  file, so a change of a module of `docs/formal` compiles the judges again and not the core. The 20 casefiles that
  asked for the core's unit tests with the feature `cli` drop it, `doc-content` runs three libraries, and
  `formal-models` asks this crate for its ignored tests. The filters of the formal workflows and gates name the crate's
  directory, since its manifest decides what is compiled as much as its sources do. In Bazel a glob gives no file of a
  package below its own, so the test that holds the witness to the BUILD files reads each package below a tree of the
  witness as a member of its own. The pins of the judges' tools, their installer and its procedures go to `tools/formal`
  and not with the crate, which carries them by `checkout_file!`: a build machine keys a tool it built by the path and
  the text of its procedure, so in a crate each move of that crate would build all eight again on every machine, TLAPS
  for over an hour. The registry's self-test refuses a procedure that names a place under `sce-build`.
- **6b, 6c**: a manifest, a root of a few lines, a `BUILD.bazel`, the profile table, and the same two lines. With 6b
  the runtime becomes a development dependency of the core, whose unit tests alone name it, and its entry leaves
  `layers.toml`: a line of the core's library that names the runtime is refused by the gate from then on, whichever
  crate it stands in.
- The bindings, through Mnemosyne's primitives. The crate that is cut leaves `layers.toml`, since cargo refuses a back
  reference between packages by itself. The lock file of the workspace gains the package.

**Redone, not kept.** Main moves under a cut, so no list of its moves is kept: `layers.toml` says where each of the four
crates goes, and `crate_layers.py --moves CRATE` reads the tree at hand and prints every file with its new place, every
path it rewrites with its line, the lines left to a person, the module lines and items that leave their file, the
bindings, and what each side asks of its manifest and its build script. `--apply TREE` makes the moves and the rewrites
in another copy of the tree. A decision record keeps the paths of its day: 146 names in 39 records are left.

**Acceptance**, against the model: a cold build of about 205 s in place of 250 on the same cores; no crate above 11.5 MB
of code and no compiler above about 8 GB; one line changed in `formal` rebuilds two crates and in `cli`, one; one line
changed in `backends/rust/runtime/src` rebuilds `formal`, `ttcn3` and `sce-build` and not the core. The peak of the
whole build is not expected to fall.

### D8. How it meets ADR 0237

Bazel and the cut answer two questions. Bazel decides whether an action runs; the cut decides how large the compile
action is. Bazel over one crate runs one action of 250 s for every change, as cargo does, and the cut without Bazel
still re-runs every gate that uses the program.

- **Step (b)**, the remaining generated trees, gains little from the cut: any change of a source changes the program,
  since the digest is in it, and each generation runs again; its unchanged output then stops what follows. What it needs
  is a settled shape of the packages, because each cut rewrites `sce-build/BUILD.bazel` and the test that holds the
  Bazel crates to cargo's. **It is worth resuming after landing 1**, when that shape is set (one `BUILD.bazel` beside
  each manifest, one target per crate) and a later cut adds a file and changes a list.
- **Step (d)**, the Rust workspace with its tests and lints, gains from every cut: a clippy or test action is keyed on
  the crates it reads. **It is worth starting after landing 2.** After landing 1, 125 of the 174 commits, and 42 of the
  45 landings, still recompile the core and so re-run nearly every action the step would define; after landing 2, 89 and
  35 do. Its first use is the unit tests of the crates. The 902 integration tests link the facade, 355 of them run the
  program, and they re-run on every change until a test is moved to the crate it tests, which is that step's work.
- **The cuts come first** because they need nothing of Bazel's, and each file of step (d) written before a cut is
  written again after it. Nothing in this order waits for Bazel.

### D9. A gate holds the direction

`tools/crate-layers/crate_layers.py` reads the sources with a reader of its own (590 files in 2 to 4 s, no build),
resolves every path, import and `impl` to the item it names, and holds them to `layers.toml`:

- a crate marked `closed` is named by nothing below it, in code or in a unit test. `diagram` is closed today, and
  `build`, `formal` and `ttcn3` with commit 4 of D7;
- a module belongs to a crate, and an entry names a module that exists, so a new module is placed when it is written;
- a crate of the repository beside `sce-build` that a source names is declared, with the crates that may link it where
  not every one may: `sce-rust-runtime` is linked by `ttcn3` and `formal`, and a line of the core that names it is
  refused. A unit test may name any, as a `[dev-dependencies]` line lets it;
- the directory of the manifest a file is compiled by is read by the constant `PACKAGE_DIR` of the root alone (D7). No
  compiler holds this one: the line compiles in every crate, and the test finds its fixture gone after the cut;
- a file outside the package is compiled in from the copy the build script makes, but by a test. cargo writes the
  absolute path of such a file down, so a copy of the checkout at another path compiled the generator again for one
  template read by its place (`parser::RESERVED_CONTEXT_IDS`), whatever else was the same;
- the back references into crates not yet closed are counted and refuse nothing, so a branch in flight is held to what
  is done and not to what is planned.

It is a gate (`crate-layers`, with its workflow) and not a test of `sce-build`: a test would have to compile the crate,
15 CPU minutes and 10 GB, to ask a question of its text, and it would belong to one crate where this order makes many.
It runs in landings and in hosted CI when a source or a manifest of the generator's packages, the map or the reader
changes, and before them as an item is submitted (ADR 0196): a branch that adds a module and the map of another conflict
in no line. When a crate is cut its entries leave the map, and cargo holds the direction from then on. After the third
landing the map holds the three layers of the remainder. The same map and reader plan each cut (`--cut`, `--moves`),
and the gate runs the cases of both.

## What must not change, and what holds it

| What | Who names it | What holds it today, and after |
|---|---|---|
| The package `sce-build` and `sce_build::...` | 688 test files, 10 packages of the repository, `sce-build-wasm`, consumers by path or by revision | They compile. The facade re-exports every public path; the two changes a consumer sees (the stamp in landing 1, `ForgeError::Mesh` in landing 2) carry a migration section |
| The features `xsd`, `swift-reader`, `cli`, `remote-cache`, `ffi` | consumers, `cmake/SCEBuildLowering.cmake`, the clippy sweep | The facade declares them and forwards each to the crate that uses it: `xsd` and `swift-reader` to the core, `cli` to `formal` for what unpacks an archive. `ffi` stays with the facade |
| The witness digest and `verify-generator` | every generated record, the fleet's caches | `generator_source_witness.rs`, whose test `every_file_of_this_tree_the_binary_compiles_in_is_witnessed` reads the compiler's own list of the program's sources, which names every local crate |
| The files compiled in, by copy in the build directory | `checkout_file!`, the embedded trees | The same test, and the compiler, which refuses a copy that is not there. The macro is exported by the core and reads the build directory of the crate that writes it |
| `sce-build-wasm` | the visualizer | Its gate `visualizer-wasm`. It builds without default features, so no crate may need `cli` to compile |
| The Bazel crates | `sce-build/BUILD.bazel` and twelve more | `the_bazel_crates_are_the_crates_cargo_builds.rs`, `the_bazel_trial_declares_what_the_generator_writes.rs`, the gate `bazel-trees`. A package of the core's own stops the globs of `sce-build`, so its witness list is a target of its own |
| Mutation casefiles | 273 of 626 name a source of the generator | The pre-commit hook and the gate `mutation-cases`, which refuse an anchor that no longer applies |
| Gate triggers and workflow filters | 33 workflows, 27 gate entries, 8 actions of `bx.toml` | `gate_registry.py --self-test` and `workflow_trigger_coverage.rs`. New crates stand under `sce-build/crates`, so a filter of `sce-build/**` covers them and one of `sce-build/src/**` does not: each of the latter gains `sce-build/crates/**` in commit 6a, and none is touched again |
| Tests that read sources by path | 138 test files; `a_backend_is_decided_at_every_site_and_listed_once.rs` parses all of `sce-build/src` | Their floors on the number of files read. A walk of `sce-build/src` becomes a walk of the crates' roots in the first landing that moves a file it has to see |
| The bindings of claims to source files | 344 references in the SCXML ledger, 741 in the synthesis ledger, three more ledgers enrol `sce-build/src` | The gate `ledger-citations`. Bindings move by Mnemosyne's primitives and never by hand; the enrolled paths widen with them. Landing 1 moves 55 |
| `docs/formal` and the judges' toolchain files | the flat modules cite `sce-build/src/document_tables.rs`, which stays; `bx.toml`, the caches of the formal lanes and the Bazel labels of the tools name the pins, the installer and its procedures | The formal gates, and the first landing rewrites the names once, to `tools/formal/`, where no crate stands |

## The branches in flight

Moving a whole file does not conflict: git follows it, and a line changed on a branch lands in the moved file. Rewriting
lines does. This was tried, not argued: landing 1 was made mechanically on a copy (the 148 moves, 280 visibility
edits where 179 were needed, 165 path lines, the include paths and the lines of the back references) and merged with the
ten branches then in flight, with git's default rename settings. None conflicted, and none of them conflicted with that
day's main either.
Merging says nothing of meaning: a branch that adds a use of `GENERATOR_SOURCE_DIGEST` below the top, or a `pub(crate)`
name of the core used from `formal`, merges and does not compile.

**The JSON value type** (ADR 0163) is written while landing 1 is, and touches the type grammar, the checks, the Rust
lowering and the Rust printer. The files where the decimal type is named show where it will go; 12 of them are edited
by landing 1 as well:

| File | What landing 1 does there |
|---|---|
| `forge/expr.rs`, `forge/generator.rs`, `forge/static_datamodel.rs`, `forge/static_js.rs`, `forge/static_js_algorithm.rs`, `forge/static_lowering.rs` | opens names, one word each. `generator.rs` also asks the traced events elsewhere (2 lines), and `static_js.rs` and `static_js_algorithm.rs` have path lines in their tests (5) |
| `forge/value_type.rs`, `forge/payload_schema.rs`, `forge/rust_algorithm_map.rs`, `forge/schema_revision.rs`, `scenario_replay.rs` | path lines of tests |
| `lib.rs` | opens 2 names, has 16 path lines in its tests, and one function leaves |

One place is more than a word. A new kind of type needs an arm in `held` of `formal/static_terms.rs`, whose matches
name every kind, and commit 2 moves that function to the core. The order that hurts least is therefore: commits 1 to 5
land first, being small and touching no logic of the type; the branch takes main and writes its arm where `held` then
stands; the cut (commits 6a to 6d) lands whenever it is ready, before or after, since it moves no file the branch edits
but `ttcn3_export/reach.rs` and `cli/mod.rs`, which git follows. If the arm is written first, commit 2 moves it with
the rest and is redone, not merged. A new module of the branch needs its line in `layers.toml`.

**Landing 2** rewrites lines of `forge/generator.rs` and `generator.rs`, which most branches touch. Its moves of names
go in small landings, one family at a time (`Language`, the naming and escaping functions, the expression tree, the
options), each merged within a day, and after the branches that rewrite the printers have landed: the one that shares
the walkers of the lanes, the one that carries flags through them, and the JSON value type.

## Alternatives rejected

- **More codegen units.** They divide the code generation of one crate over threads, which it already uses. The front
  end stays one thread of 62 to 106 s in the builds measured, nothing is recompiled less, and the peak is the same
  crate's.
- **A faster linker.** The crate is 250 s of the 278; linking is within the rest.
- **Incremental compilation in landings.** Its state belongs to one target directory and one history of edits. A landing
  judges a candidate in a clean tree, the compile cache keeps no incremental unit and the workflows that use it turn
  incremental off. It would also leave the memory and the cold build as they are. It stays what a developer's own
  directory uses.
- **Building the generator unoptimised.** Measured: 230 CPU s in place of 958, a peak of 7.5 GB in place of 10.1. The
  same three test files then take 2,998 CPU s in place of 688. The generator is run hundreds of times by the gates, so
  the seconds come back. (Read again since, and taken for every build that is not a test's: the amendment of
  2026-12-26.)
- **Doing nothing until Bazel.** Step (d) keys actions on crates and would find one. It would also cost a second
  writing of its build files.
- **One crate per module tree, as the directories stand** (`forge`, `mesh`, `formal`). `forge` is 8.8 of the 14.0 MB,
  holds every layer, and is named by the rest and names it.
- **A lower core that keeps the name `sce-build`.** The program would then depend on crates that depend on its own
  package, which cargo refuses. The package with the program, the features and the tests is the top one.
- **Moving the remainder too, to `sce-build/crates/core`.** It merges as well as the chosen layout, but every file of
  the later layers would move twice, and with it 246 more casefiles, over a thousand ledger references and the filters
  of 33 workflows, for a crate that ends empty.
- **A test of `sce-build` in place of the gate.** D9.

A smaller change stands beside this order and needs none of it, and is made first: the generator's crate is built
without debug information in the dev and test profiles. With none in any crate the build takes 706 CPU s in place of 881
and 8.8 GB in place of 10.0 (measured). A backtrace loses the files and lines of the generator's frames and keeps their
names. Each crate cut out states the same table in the workspace's `Cargo.toml`, since a profile's wildcard does not
reach a member; the test `every_package_of_the_generator_is_built_alike` refuses a package under `sce-build/` without
it.

## Risks

- The reader is not a compiler. A name made by a macro, or a member reached through a value whose type is not named, is
  not seen; and a member is matched by its name, so a list may hold one of another type. The first build of a cut finds
  what is missing.
- The wall times and shares come from a schedule model calibrated on one measured build. The order rests on their
  ranking, not on their digits, and D6 replaces them.
- 17 and 20 crates are 17 and 20 manifests, build files and lint runs. A crate that turns out to be recompiled with its
  neighbour every time is merged back.
- Names opened for a sibling are open to consumers as well. The facade could list what it re-exports instead of
  passing it all through; it does not, because today's public paths are too many to list by hand without losing one.

## Decided questions (2026-12-25)

1. **Seven lane crates**, for the direction between lanes the compiler then holds (D2). One would be six build files
   fewer and lose two hundredths of the share.
2. **The internal crates carry no published version.** `sce-build` already depends by path on crates that are not
   published, so it is taken by path or by revision, and so are they.
3. **The two changes a library user sees are made**: `Diagnostic` loses its field `generator` and its `Serialize` in
   landing 1, and `ForgeError::Mesh` becomes a boxed `SingleDiagnostic` in landing 2. Each carries its section of
   `docs/SCE_CODEC_CONSUMER_MIGRATION.md`, and the wire does not change by a byte, which a test holds that compares the
   bytes.

## Open question

**Is `formal` a default feature of `sce-build`, so that a consumer who only generates code does not compile it?** It is
1.9 of the 14.0 MB, and with it the cryptography and the archives. It changes what a consumer with
`default-features = false` gets, so it waits until landing 1 is measured.

## Amendment (2026-12-26): the generator has the level of the profile it is built in

`sce-build` stood at `opt-level = 1` in every build. A plain build ran a generator at level 0 that read every template
again at each start, 94 per cent of its time, and the alternative above was rejected by a reading taken while it still
did. The templates are read once now, their names while the generator is built (ADR 0097, the amendments of the same
day), so both sides were read again.

Each reading is one run, with the generator out of every compile cache, on one tree (1a98b0d999). The machines differed,
so each run timed the same loop of an interpreter in processor time, and the figures in brackets are scaled to a loop of
1.30 s. Cores are those the run was granted, processor time is in seconds, and memory is what the whole run needed.

| what was run | level | cores | loop | build | the runs | memory, MB |
|---|---|---|---|---|---|---|
| a plain build, then three trees written by a build script | 1 | 14 | 1.30 | 1,053 | 167 | 10,179 |
| the same | 0 | 3 | 1.67 | 276 (215) | 267 (208) | 7,078 |
| the tests of `forge_conformance` | 1 | 2 | 1.58 | 1,136 (935) | 409 (336) | 10,465 |
| the same | 0 | 3 | 1.29 | 249 (251) | 454 (457) | 7,665 |
| the tests of `a_static_datamodel_holds_every_variable_to_a_type` | 1 | 2 | 1.58 | that of the row above it | 490 (403) | that of the row |
| the same | 0 | 2 | 1.42 | 287 (263) | 1,197 (1,096) | 7,777 |

The third and the fifth row are one run. The builds of the tests compiled the crates the generator depends on too; the
plain ones found most of them. The three trees are the same bytes at both levels, 2,501 files by one digest over each
tree, and the goldens of `forge_conformance` pass at both.

**The two uses answer differently, and by the crates the generator depends on.** A plain build compiles those at level
0, a template engine and a JSON reader among them. With the generator's own code at 0 too a generation takes 1.25 times
as long, and the build takes a fifth. In a test they are at 1, and the tests that start the generator take 2.7 times as
long with its code at 0. One such test target then costs 693 s more, and the build it is run on saves 672, once for all
the targets there are. That a generation is mostly in those crates in the first case and mostly in the generator in
the second is read off the two ratios; no profile was taken.

**So the generator states no level.** `[profile.dev.package.sce-build]` keeps `debug = false` alone.

- A plain build, a check and every build script compile it at 0. For what runs while a build runs cargo takes 0 in every
  profile, the test profile among them, unless a package states another.
- A test compiles it at 1, the level of the test profile, as before. Nothing is compiled twice that was compiled once:
  the two forms of a `cargo test --workspace` have crates at different levels under them, so cargo never shared them.
- `target/debug/sce-codegen` is still one path both write. Which of them wrote it last moves its speed and not its
  bytes.

**What holds it.** `every_package_of_the_generator_is_built_alike` in `sce-repository-tests/tests/hook_ci_parity.rs`:
every package under `sce-build/` states `debug = false` and nothing else, the test profile sets none of them apart, the
dev profile states no level, the test profile states 1, and neither states one for what runs while a build runs. A crate
cut out of `sce-build` states the same table. The two levels are held to one set of files besides: the goldens by a
generator at 1, and the trees the landing queue writes by one at 0.

**What was not taken.**

- **Level 0 everywhere.** It is right for a run of `forge_conformance` alone, 708 s in place of 1,271, and wrong for
  the suite. A gate that runs that one target can ask for the dev profile, which is a change of the gate.
- **The template engine and the JSON reader at a higher level in a plain build.** The 450 runs of the three trees take 41 s
  more at level 0, and that is all there is to win back. Those crates would be compiled slower for everyone who builds
  the generator.

## Amendment (2026-12-27): the generator states the stack it works on

The amendment above took the generator to level 0 in a plain build and in every build script. A debug build gives every
local and every temporary of a function a slot of its own, so its frames grew, and on Windows, where the first thread of
a program has 1 MiB, `sce-codegen` ended with an overflow of its stack in every command. Linux and macOS give 8 MiB,
and no gate before a landing runs Windows, so two hosted lanes said it afterwards.

**What it takes**, measured at level 0 by painting the stack of 7,113 runs, on Linux: every generation of the trees of
this repository, a check of every document, and documents written to nest.

| what | bytes of stack |
|---|---|
| the command line, in every command and before a document is opened | 2,662,335 |
| the deepest generation or check of a document of the tree | the same: none passed it |
| each `<sce:if>` within another | 122,416 |
| each `<state>` within another | 51,712 |
| each parenthesis within another | about 45,600 |

The stack of 161 generations and 425 checks was not read, those that ended through `exit`.

**Decision.** How deep the generator goes is its own affair, and no platform decides it. Its work is done on threads
that have `stack::BYTES`, 256 MiB, on every system (`sce_build::stack`): each command of `sce-codegen`, what the
library does for a build script, and every thread the generator starts beside its first. A document that nests 256 deep,
with an expression as deep within, needs about 46 MB by the figures above, so the number is more than five times the
need. It is address space, and a system gives a page when it is written; one that counts promised memory in full
(`vm.overcommit_memory=2`) counts all of it for each thread.

**What holds it.** `the_generator_works_within_half_of_its_stack`: the command line and such a document take less than
half; every thread the generator starts states its size; every build script of the workspace that calls the library does
it on such a thread; and the program works where its first thread has half of what its command line takes, which is red
at any level if `main` does its work where it stands.

**What it does not hold.**

- The C interface and the WASM build work on the stack of their caller.
- No limit refuses a document that nests deeper than 256, so one deep enough still reaches the end of this stack. The
  amendment below adds it.

**What was not taken.**

- **The former level.** The frames of level 1 fit 1 MiB today and nothing would say when they no longer do.
- **A larger first thread, by a flag of the linker.** It would hold for `sce-codegen` where this repository builds it,
  and not for the build script of a consumer.
- **A stack that grows as it is used** (the crate `stacker`). It puts a check into each function that recurses, and one
  that is missed is found by a document. It also needs a compiler of assembler wherever the generator is built.

## Amendment (2026-12-27): how deep a document may nest

The amendment above states a stack for a document that nests 256 deep, and nothing held a document to that.

**What there was.** What a document holds may hold itself, and each reader, check and printer goes a call deeper for
each level: the XML reader for an element, the two readers of expressions, the readers of a type, of a bound, of a term
of limits, of `sce:present-if` and of a duration. None had a limit, so a document deep enough ended the generator by a
signal and not by a diagnostic. Where there was a limit, nobody could see it: the walk from the initial state of a chart
down to its leaf, and the one up from the target of a transition, ended after 20 steps. A chart whose states nest 22
deep was generated, with no word, with an initial state that is no leaf, and with an internal transition to a leaf that
far below its source taken as an external one.

**Decision.** How deep a thing may nest is one number, 256, stated in one place, `sce_build::nesting`, and one level
more is refused in words where it stands.

- It holds the elements of a document, an expression, a script, a type and every formula of an attribute. Other readers
  of nested text stop there: libxml2 at that many elements, and clang at that many brackets. The deepest documents that
  were measured are far below it: 19 levels of elements, 5 of states, and 9 of `<if>` and `<foreach>`.
- The elements are counted in the text, before any reader that descends is given it, and again once includes and
  templates are expanded; every text of a document is read through one function, which does so. An expression is counted
  twice, by the constructs the reader is inside of and by the height of what it has built, since `a + b + c` is read by
  a loop and is a sum that holds a sum.
- States have no bound but the one on elements: the two walks go as far as the tree does.
- The codes are `xml/too-deep` and `expression/too-deep` (docs/SCE_ACCEPTED_SUBSET.md §3.10).

**The C interface** (`sce_lower_*`) works on the stack of its caller still, and what it takes is bounded by the limit.
Its header states it: a thread that calls one has 6,144 KiB left. The deepest text, 256 calls within one another, takes
2.1 MiB in the optimised build the CMake module makes and 2.2 MiB at level 1, on Linux on x86-64. A library built
without optimisation takes several times as much, and the header states no number for one.

**What holds it.** `what_nests_is_read_to_the_limit_and_refused_past_it`: each reader at its limit, one level past it
and 25,600 levels deep; a chart at the limit of elements, whose C11 names its leaf as the state it starts in; one of 32
states within one another, the most a C11 machine holds, compiled and run, which starts in its leaf and keeps its
internal transition; and no source of the generator that gives a text to the XML reader by itself.
`ffi_header_parity` holds the deepest lowering to half of what the header states.

**What it does not hold.**

- An `<if>` or a `<foreach>` within 25 others on Kotlin, and within 50 on Rust and Python, still ends in the words of
  the template engine, which counts what a template includes within itself and stops at 500. No machine is generated
  wrong by it.
- The WASM build works on the stack of the page that calls it, 1 MiB of its own and what the browser gives. It ends in
  a trap there, which is not silent, and no document has been measured on it.
- The blocks of an algorithm (`<sce:if>`, `<sce:while>`, `<sce:foreach>`) are held to the limit of elements alone.
  CPython takes 20 loops within one another and 99 levels of indentation, so a body that nests deeper is generated in
  Python and its interpreter refuses it.

## Amendment (2026-12-27): where a tool is found is a crate below the core

`toolchain` says where a compiler, a formatter or an interpreter of others is found on a machine, and `skip` what a
test does with a check it cannot run without one. Neither names a document, a language or a diagnostic. They stood in
the core because `formatter` asks the first for `clang-format`, so whoever wanted a C compiler linked the readers and
the printers of every language, and was compiled and run again for a change of any of them.

**Decision.** The two modules are the crate `sce-gen-toolchain`, at `sce-build/crates/toolchain`, which names nothing of
the generator and takes nothing beside the standard library. The core links it and gives both modules on at its root,
so `sce_build::toolchain::locate` and `crate::toolchain` name what they always named, and no caller changes. A test that
needs a tool and no document links the crate alone.

It is under `sce-build/` like every crate cut out of the core, so the generator's witness, the walks of its sources and
the profile's table hold it as they hold the others. `skip.rs` still names nothing but the standard library: two
packages that link no crate of the generator include it by its path.

**What was not taken.** The two modules in a crate of the tests, beside `sce-build/`. The generator itself runs
`clang-format`, and the crate that finds it for the generator is then one the generator's identity has to count.

## Amendment (2026-12-27): the tests of the repository are a package beside the generator

Every integration test of `sce-build` is a program linked with the generator, so each is compiled, linked and run
again for a change of any line of it. 81 of them name nothing of it. They read workflows, gates, ledgers, schemas,
build files and prose, or run the mutation harness, and stood there because that directory was where a test was
written.

**Decision.** They are the package `sce-repository-tests`, beside `sce-build/`. Which of the two a test stands in is
what it names: the library of the generator, its program or a module of the generator's own shared tests keep it with
`sce-build`. `a_test_that_names_no_generator_stands_apart_from_it` reads each test of `sce-build` for one of the three,
since a test in the wrong directory compiles there and passes. One stands with the generator without naming it,
`codegen_hash_root_gate`, because a ledger binds a section to it by its path.

What the tests share is divided by the same question. The readers of the tree (the workflows, the files git holds, Rust
source without its prose, a Kotlin or a C engine build) are the library of the new package, and
`sce-build/tests/common` gives them on under the names they had, so a question about the tree has one reader in both.
The package links one crate of the generator, `sce-gen-toolchain`, which finds a program on a machine. Three of its
files are also included by path, by unit tests of crates that do not link the package.

**What it does not hold.** Four of the tests read what the Rust runtime writes, so a change of the runtime still
rechecks all 81 with the library they share.

**What was not taken.** A module of `sce-build` that its tests of the tree would share with the generator's: cargo
divides what it compiles again by package, and a directory divides nothing.

## Amendment (2026-12-27): the integration tests of the generator are the modules of a few programs

Cargo makes a program of every file directly under `tests/`, and each program is linked with the generator whole.
`sce-build` had 862 such files. A build of the suite in the profile `dev` took 2,642 CPU seconds and wrote 80 GB of
programs; the same tests as the modules of 24 programs took 922 CPU seconds and wrote 3.9 GB. So two thirds of what a
build of the tests did was the linking of one library into hundreds of programs.

**Decision.** `sce-build/Cargo.toml` turns the search of the directory off (`autotests = false`) and names the targets.
A group is a target whose root, in `sce-build/tests/groups`, lists the files of one subject as its modules. No test file
moves, none is rewritten but for the path of the module they share, and a casefile, a gate's registry and a person go
on naming the file. There are 32 groups, of 2 to 43 files.

- *What divides them.* The subject, then two things cargo and the lanes need: the files that start `sce-codegen` stand
  in groups that require the feature `cli` (named `..._by_command`), and the files whose input is the whole tree stand
  in `tree_wide`, `tree_wide_by_command` and two more, which the lane of no path filter runs.
- *What stands alone.* 16 files keep a target of their own. A file that changes its process or judges it as a whole (its
  environment, its working directory, its panic hook, its allocator, a program started again from its own path, a time
  it measures) has to; the others are the tests that a script or a lane names one by one, or that a change of the
  generator is most often read by.
- *How a file is run.* `cargo test -p sce-build --test <group> -- <file>::`, which
  `python3 scripts/lib/test_groups.py command <file>` prints with the features it needs (`sce-build/tests/README.md`).
  `scripts/mutate` takes `--test <file>` as before and runs that file's tests of the group. The name of a group where one
  file is meant, and a name nothing has, are refused by name.
- *How the lanes divide them.* A part of a sharded lane holds whole targets, so the longest group bounds it. The cost of
  a group no run has measured is the sum of its files' (`scripts/lib/workspace_shards.py`).

**What holds it.** `each_test_file_stands_in_one_target`: every file in one target and no other; a root that names its
files in order and nothing else; no file whose name another's of the group ends in, since libtest finds a filter
anywhere in a name; no file that changes its process in a group, found by what it calls; no scratch directory that two
files of one group name alike; and no command in the tree that still names a file as a target.
`cli_feature_gating` holds each file that starts the program to a target that requires the feature.

**What it costs.** One file that does not compile hides the verdict of its group until it does, where it hid its own
alone. A change of one test file compiles and links its group, so a mutation round whose test is one short file spends
more on each mutant than it did.

**What was not taken.** One program for all of them: it is the least to link, and a change of one line then waits for
the compile of every file. The files moved into directories by group: a move breaks every record, casefile and branch
that names one, and cargo does not need it.

## Amendment (2026-12-27): the second landing leaves one crate above the core first

The table of D6 has the layers from `print` to `conformance` leave the core as twelve crates in one landing. They leave
as one, `sce-gen-emit`, and are cut from each other afterwards.

**Why in two.** What the cut buys is that a change above the core no longer compiles the core, and one crate gives that:
D2 counts 0.64 of the code recompiled by a mean commit with one crate above the core and 0.62 with seven lanes. What the
lanes ask is of another kind. 363 places in the emitter's code name a layer of their own step or above (counted on this
cut), 317 of them a lane that reaches into the trunk or into the Rust lane, and each is a line of a printer that other
branches are writing. The first cut moves files and changes no line of those.

**Where things go.** `sce-build/crates/emit` is the package, with a root, a manifest, a build script and a
`BUILD.bazel` of its own, as D7 has them for the first landing. 144 files move and keep their module's name. The root of
the core divides: what reads a document stays in `sce-build/src/lib.rs`, and the entries that generate stand in the
emitter's, which gives the core on whole (`pub use sce_gen_core::*`). `formal`, `diagram` and `ttcn3` stand on the
emitter, and so does the facade, so a path `sce_build::a::b` stays one. `forge::ast_export` stays with the model it
exports: the types of a model derive their JSON schema in a test build alone, and a test build of one crate is not one
of the crate below it.

**Two maps.** `layers.toml` holds the core to the six layers it keeps, and `layers-emit.toml` beside it holds the
emitter to its twelve. The program reads both. The second is the statement the next cut is made from.

**What stands with the templates.** The registry of the embedded templates and the digest of what a run reads go up with
the environment that renders them. The schemas a reader validates by stay below, under a digest of their own, and the
emitter's is made of both. Three things the core asks of the template tree stay with it, read by its build script: the
names a template writes into a generated type, which the checks hold a document's names to, the ids a context may not
take, and the trees of the mesh's routers.

**So a change of a template still compiles the core under cargo**, which compiles a crate again when its build script
has run again, whatever the script wrote. A build system that compares what an action wrote with what it had written
before (Bazel, a compile cache) stops there whenever the three answers are what they were, and they are for every change
that adds no name. The other way is that the checks are handed the names by the crate above. It is not taken with this
cut, since it would change the signature of every check on the way.

**What a commit recompiles**, counted over the commits of main before 2026-12-27 by the bytes of source of the crates
that are compiled again, tests and comments included, among the commits that compile any of the generator again. D6
modelled the same question by code alone, so the two tables are not to be laid beside each other.

| | Last 200 commits (85) | Last 400 (159) | Last 1,000 (347) |
|---|---|---|---|
| touch the core | 62 | 110 | 239 |
| touch a template, and not the core | 6 | 14 | 46 |
| touch the emitter, and neither | 12 | 25 | 42 |
| touch only what stands above it | 5 | 10 | 20 |
| mean share after landing 1 | 0.95 | 0.94 | 0.95 |
| mean share after this cut, under cargo | 0.87 | 0.86 | 0.89 |
| the same, where unchanged answers stop a build | 0.84 | 0.82 | 0.82 |

The core is 23.3 MB of source of the generator's 45.6, the emitter 13.5. Seven commits of ten touch the core, and no cut
above it is of use to them: that is what landing 3 was for, and the last amendment counts what it would give.

**What was opened.** About 1,250 declarations of the core became `pub`, in 131 files, each by one word. The first
compile of the opened core found three sorts the reader had not followed: a name a `pub use` gives on is declared
`pub` where it stands, so is every type its signature shows, and a type handed to a closure is reached by a crate that
never names it.

**Not measured yet.** D6 asks each cut for a build from nothing and for the units a build redoes after one line. Both
are owed for this cut and for the first, and are read on the landed tree.

## Amendment (2026-12-27): landing 3 and the lanes are not taken, by a count of what a commit recompiles

The count above laid a commit to a crate by the path of the file it touched, and the old root of the crate and the two
`generator.rs` held items of several. It was made again by hunk: each hunk of a commit is laid to the crate that holds
its lines today, and in the core to the layer `layers.toml` places them in. A commit then recompiles the crates it
touches and every crate above them, counted in bytes of source, tests and comments included. `tools/crate-layers` holds
the map; the count was a script of the day and is not kept.

Four stretches of 1,000 commits of main, the newest first, with the commits of each that recompile anything. The first
figure is cargo's, which compiles the core again for a change of a template, and the second that of a build that stops
where an answer is what it was.

| | to 2026-12-27 (347) | to 12-17 (509) | to 12-11 (502) | to 12-06 (441) |
|---|---|---|---|---|
| one emitter on one core, as the second landing leaves them | 0.88 / 0.83 | 0.77 / 0.72 | 0.81 / 0.76 | 0.81 / 0.75 |
| and `print`, `mesh`, `records` apart | 0.87 / 0.82 | 0.77 / 0.71 | 0.80 / 0.76 | 0.80 / 0.74 |
| and landing 3 | 0.80 / 0.73 | 0.71 / 0.63 | 0.75 / 0.68 | 0.75 / 0.67 |
| and the lanes | 0.80 / 0.72 | 0.70 / 0.63 | 0.75 / 0.68 | 0.74 / 0.66 |
| the lanes without landing 3 | 0.86 / 0.81 | 0.77 / 0.71 | 0.80 / 0.75 | 0.79 / 0.73 |
| all six layers of the core apart, and the lanes | 0.79 / 0.71 | 0.69 / 0.62 | 0.73 / 0.66 | 0.73 / 0.65 |

**The level moves with the work and the gain does not.** A stretch in which many commits touch the formal judges alone
stands lower in every row. Landing 3 takes 5 to 7 points of a hundred under cargo and 7 to 9 where unchanged answers
stop a build, in each of the four; the lanes take one more or none; and what the trunk of the emitter takes alone is
one or none.

**Why it is no more.** The three layers landing 3 leaves whole at the bottom, `text`, `diagnostic` and `model`, are
where changes begin: 112 of the 347 commits of the newest stretch touch one of them, and such a commit recompiles all of
the generator in every order of these crates. Nor is there a small set of files to cut around instead. Of the 347, 209
touch the core, in 243 files:

| the files of the core most touched | commits | layer |
|---|---|---|
| `forge/diagnostic.rs` | 30 | diagnostic |
| `forge/model.rs` | 30 | model |
| `forge/parser.rs` | 29 | read |
| `forge/static_lowering.rs` | 26 | lower |
| `forge/expr.rs` | 22 | lower |
| `forge/error.rs` | 21 | diagnostic |
| `forge/pseudo.rs` | 18 | read |
| `forge/encode_plan.rs` | 18 | lower |
| `parser.rs` | 16 | read |
| `lib.rs` | 16 | text |

121 of the 209 touch one of the ten, 33 touch no other file of the core, and the first 40 files hold 89 whole. The ten
stand in five of the six layers.

**What it would cost.** 2,418 places of the core name a layer above their own, and each has to be turned before a cut.
For that a mean commit would save about a fourteenth of a build of the generator under cargo: some 15 of the 215 CPU
seconds of a plain build, some 65 of the 935 of a build of its tests, taking the time to follow the source, which no
build of one crate has yet shown.

**So neither is taken, for what it gives against what it asks.** It gives 5 to 7 points under cargo and 7 to 9 where
unchanged answers stop a build. It asks 2,418 places to be turned, in files every open branch is writing. The table of
D6 modelled the same gain, 7 points over the 1,000 commits before it, from a lower level (0.59 to 0.52): it counted code
alone, with each crate above only those it names, and this count puts the crates one above the other, as they were cut.
`layers.toml` stays as the map of the core.

**What reopens it.** Either of two: the build that stops where an answer is unchanged (Bazel, ADR 0237) becomes what
most of CI's compile time is spent in, or the seconds a mean commit would save are measured on compiled crates, and not
computed as here, and are several times the 15 and the 65.

## Amendment (2026-12-27): content is generated as deep as a compiler of its language reads it

The amendment on how deep a document may nest left two ends open. An `<if>` or a `<foreach>` within 25 others on Kotlin,
and within 50 on Rust and Python, ended in the words of the template engine. And what the generator took, a compiler of
the language did not always: 20 loops within one another are the most CPython compiles, and a document of 21 was
generated in Python with no word.

**The template engine's bound.** An action that holds others was printed by a template that included itself, and the
engine bounds what one render includes within itself. Every action is a render of its own now, begun by a function the
templates call (`action_code`), so the bound counts what one action takes and not what a document nests. A render that
begins sees nothing of the one it is called from. What it is given is a list of names a language, and a name a template
reads that the list does not hold is an error where it is read.

**The compilers' bounds.** What a document nests is written as blocks and brackets of the language, and each compiler
reads those to a depth of its own:

| Language | Counted within one another | Most | Whose, and how it is known |
|---|---|---|---|
| Python | loops and `try` blocks | 20 | CPython: `CO_MAXBLOCKS`, 20 up to 3.12 and 21 after |
| Python | levels of indentation | 99 | CPython: `MAXINDENT` of its tokenizer |
| Python | brackets of every kind together | 200 | CPython: `MAXLEVEL` of its tokenizer |
| C++, C11 | blocks, an `else if` in the `if` before it | 100 | MSVC, by the least its documentation states |
| C++, C11 | brackets of one kind | 256 | clang: the default of `-fbracket-depth` |
| Swift | brackets of every kind together | 256 | the Swift compiler: its parser |
| Kotlin | brackets, and an `else if` in the `if` before it | 160 | kotlinc, measured: see below |
| Rust | | | rustc 1.100 compiled all a document holds: 1,266 brackets, and a chain of 1,500 `else if` |
| Go | | | Go 1.22 compiled 1,024 blocks, loops and brackets |

**Decision.** A document whose code goes past what a compiler of its language reads is refused in that language
(`generate/unsupported-feature`), by the name of the compiler and its number, and generated in the others. The limit is
the least over the compilers a generated unit is given to, since a document is generated once and compiled by whoever
takes it.

- What is judged is the code, after it is printed, in one place (`compiler_limits`). How many blocks and brackets a
  level of a document takes is for the templates to say, differs by what the level is, and changes with them; a number
  of levels a language would have to be kept true by hand.
- MSVC states three numbers. Its list of limits says of nested blocks "generally between 100 and 110", and its page of
  C1061 that 128 is a hard limit. The least one holds.
- kotlinc has no number. It descends with the code, on the 1 MiB of stack the JVM gives a thread on Linux on x86-64
  where nobody asks for more. Of what the generator writes it read last, counted as the table does: loops of a
  statechart at 171, loops of an algorithm at 179, branches of an algorithm at 192, loops over the values of a script
  engine at 200, chains of `else if` at 243. The limit is a sixteenth below the least of them.
- A refusal is placed at the element whose content no longer fits, in every language: of blocks within one another the
  one that opens the block too many, of a chain the `<elseif>` or the `<else>` at which the limit is passed. The code
  does not say which action wrote it, so a machine that is refused is printed once more with every action's code marked.
- An expression is judged before the statement it stands in is written, with eight brackets left to the statement.
- What stands side by side in a document stands side by side in its code. An `else if` stands in the `if` before it, so
  a generator that writes one for each thing of a flat list nests a level for each, and a document of a hundred would be
  refused as a deep one. Four places did: the guarded transitions of a state on one event and the cases of a union in
  C11, the events whose data has a type in Kotlin, and the documents an invocation may start in C++. Each is written now
  as an `if` a thing, the first that holds leaving the others. A chain is left where the document writes one, and over
  the states of a C11 machine, which holds 32.

**What holds it.** `what_nests_is_read_to_the_limit_and_refused_past_it`: for each language, content of `<if>`, of
`<else>`, of `<foreach>` and of both, chains of `<elseif>`, and expressions. The deepest that is generated holds every
level of the document, and one level more is refused by the name of the compiler, at the element. The interpreter of
CPython on the machine compiles the deepest that is generated in Python. The tests of `compiler_limits` hold each count
at its number and one past it. `what_stands_side_by_side_in_a_document_is_no_nesting`: for each language, 300 of each
kind of thing a statechart holds side by side are generated, 110 of the documents an invocation may start, and as many
states as a C11 machine holds.

**What it does not hold.**

- No compiler but CPython is run on the deepest code by a test. The numbers of the others were read or measured on
  2026-12-27 with the versions the source names, and a later version that reads less is met by its first user.
- A `cond` of a `<transition>` or an `expr` of a `<data>` past a limit of brackets is refused without the line it
  stands on.
- An expression of the ECMAScript datamodel is a text for the script engine, and no compiler of the language reads it.
  Lua's own reader goes 200 calls deep, so one of about 190 parentheses within one another is generated and raises
  `error.execution` at run time. That is read in Lua's source and not tried.

## Amendment (2026-12-27): a component is read as a statechart is

The amendment on the compilers' bounds judged the code of a statechart. The blocks of an algorithm (`<sce:if>`,
`<sce:while>`, `<sce:foreach>`) were held to the limit of elements alone, so a body of 21 loops within one another was
generated in Python and its interpreter refused it.

**Decision.** Every road from a document to its code ends in one call (`forge::generator::generate`), and what it writes
is read as a statechart's code is, by the same reader and to the same numbers (`compiler_limits`).

- An algorithm is refused at the statement whose content no longer fits, or at the `<sce:else>` where that is the block
  too many. The code of each statement is marked as the code of an action is.
- A component of another kind nests nothing its author writes but expressions. Where its code goes past, it is refused
  without a line.
- An expression past a limit of brackets is `expression/unsupported-construct` in a component, which stands at the
  expression, and `generate/unsupported-feature` in a statechart, which stands at the element.
- What stands side by side is written side by side here too. Two emitters of a codec wrote an `else if` a thing: the
  arms of a group of gated fields in C11 and C++, which are one for each way the gates may stand, and the contents that
  share one length in C11, C++ and Kotlin.

**What holds it.** `what_nests_is_read_to_the_limit_and_refused_past_it`: for each language, bodies of each block and of
all of them, to the deepest that is generated and one level past it, and CPython compiles the deepest. The parts of a
component stand in `what_stands_side_by_side_in_a_document_is_no_nesting` beside those of a statechart: the statements
of an algorithm, the entries of a lookup, the outputs of a transform, the inputs of a validator, the points of an
interpolation, the monitors of an observer, the values of an enum, and the fields, the shared lengths, the gates and
the arms of a codec.

**What it does not hold.** The other kinds of a component have no document of 300 parts in a test, among them a
procedure, a queue, a buffer pool, a text template and a view.

## Amendment (2026-12-28): a build script links what generates, and no judge

The next step after the cut that has landed, decided here. The amendment after this one says how it was built.

**What a line of the Rust runtime costs.** The line was added to `backends/rust/runtime/src/lib.rs` and the workspace
checked as a commit checks it, after the first cut and before the second (2026-12-27, one core given, processor
seconds): 1,419 s, against 1,472 s for a line of the generator's own `parser.rs` and 2,071 s from nothing. The core is
neither built nor checked again for it, as D5 has it. What goes again and is no user of the runtime:

| What | Seconds | Why |
|---|---|---|
| The build scripts of the crates that hold generated code | 409 | they link `sce-build`, which links the judges |
| The core's unit tests, listed and checked | 113 | a dev-dependency, for two modules of tests |

The judges are what reaches the runtime: `sce-gen-formal` reads the bounds of its queues and the form of a payload,
`sce-gen-ttcn3` runs its macrostep and its reader of a trace. A build script asks for none of it. It is the generator
itself, by `cli::main`, and that module holds every command, those of the judges among them. The 178 actions the tree
manifests declare run four commands, `generate`, `orchestrate`, `generate-w3c` and `generate-conformance`.

**Decision.**

- **The commands are parted by what they need.** A crate below `sce-build`, on the core and the emitter, holds the
  commands that write code, the action layer and what a build script calls. It links neither `sce-gen-formal` nor
  `sce-gen-ttcn3`, so the boundary is held by the compiler: a generation that asked a judge would not build.
  `sce-build` stays the package of the program, with every command, the judges' beside those.
- **A generation is named by the crate that writes it.** The digest an action states covers the sources of that crate
  and of those it links. The program and a build script state the same one, so either finds what the other recorded.
  The digest of the whole program stays for `verify-generator` and for the records a judge writes.
- **The unit tests of the core that call the runtime** (`forge::payload_schema`, `forge::payload_record`) become
  modules of a group of `sce-build`'s tests, which link the runtime already, and the core loses the dev-dependency.
- **What the emitter and the core read of a runtime stays**: `policy.rs`, for the names in it, and the harness of the
  W3C suite. A line of either is a change of what is generated.

**What it is worth.** Of the 1,419 s, some 520 to 550: a sum of the parts above, not a measurement. The rest is the
runtime's own users, which a change of it has to compile again. A generation recorded before a change of the runtime or
of a judge answers after it too, in a build and in the actions the landing queue derives with.

**What it does not change.** The features and the profile of the generator stay in the name an action gives it, since
the core and the emitter are what they change. A line of the core or of the emitter runs every build script as before.

## Amendment (2026-12-28): the commands that generate stand apart, and the tests that ask the generator are one package

**What the first cut did not save.** The workspace was checked from nothing and again after one line added to a file,
at the commit before the cut and at the one after it (processor seconds, one core given; the machine was crowded both
times, so 100 to 200 s of a difference may be noise):

| The workspace checked | Before the cut | After it |
|---|---|---|
| from nothing | 2,071 | 1,909 |
| after a line of the core (`parser.rs`) | 1,472 | 1,679 |
| after a line of the Rust runtime (`lib.rs`) | 1,419 | 1,572 |
| after a line of the emitter (`emit/forge/generator.rs`) | not taken | 1,406 |

No line became cheaper. What was cut was the compile of the generator, and that is the smaller part of what a line
costs: the rest was compiled again because it linked the generator, and the cut left every one of those links as it
was. Two kinds of them were no need. The build scripts linked `sce-build`, the program with its judges. And three
packages of tests of the Rust runtimes had it as a dev-dependency for one to three files each, which cargo gives to
every test target of a package.

**Decision, as built.**

- **`sce-build/crates/commands` (`sce-gen-commands`)** holds the commands that generate, the action layer and what a
  build script calls, on the emitter. `sce-build` adds the judges' commands to the same command line, by one trait the
  program gives the parser, so no command is written twice.
- **Two digests.** `GENERATOR_SOURCE_DIGEST`, of `sce-gen-commands` and all it is compiled from, is what a generated
  record and the key of an action state. `PROGRAM_SOURCE_DIGEST`, of every crate, is `sce-build`'s, and is what
  `verify-generator` answers with and what a judge writes into its records. A source that
  `BESIDE_THE_GENERATION` does not name is the generation's, so a new crate is named too much and never too little.
- **A build script links the lowest crate that has what it asks for**: `sce-gen-emit` for a document's code,
  `sce-gen-commands` for a tree.
- **The eight files of tests that ask the generator are `sce-rust-generator-judged`**
  (`backends/rust/generator-judged`): the histories of the queue, the broadcast log and the inbox by their checkers, the
  turnstile's scenarios by the replay, a maintained view by the plan the build makes of it, a printed value by the
  schema it is of, and the two tables of the trust layer by the documents they are of. They are one program. Their
  machines are generated by the package's own script, so no other package is built for them. Three more files of views
  (`forge_view_everyone`, `forge_view_json_object`, `forge_view_pages`), written while this change stood apart, hold
  their views to plans the generator makes, and joined `forge_view` when the two met. A fourth
  (`a_codec_message_is_the_value_the_reference_decodes`) reads what a generated codec decodes by the record view the
  generator derives of it, and came with the configuration it runs, which the tree `rust-static-datamodel` held for it
  alone. The gate `forge-rust` runs them under the optimiser, as it did three of the files where they stood.
- **The world's one other question** was the generator's digest, which its test of the Kotlin step server compares a
  build's record with. It is read from a file the build script writes. As a constant it would compile each test again
  for a line that changes nothing in what is generated.

**What a change now reaches**, counted from the manifests as test programs of the workspace. One that links the crate
is compiled again and no cache answers for it. One reached through a build script alone is asked for again by cargo,
and the cache answers where the script wrote the same bytes:

| A line of | Linked with it, before | after | By a script alone, before | after |
|---|---|---|---|---|
| the core or the emitter | 296 | 50 | 154 | 393 |
| the commands that generate | 296 | 49 | 154 | 388 |
| the formal judges | 296 | 50 | 154 | none |
| the TTCN-3 judge, the diagrams, the facade | 296 | 49 | 154 | none |
| the Rust runtime | 569 | 562 | 4 | none |

The last row is the runtime's own users, whom nothing here could spare. What a line of it no longer does is run the ten
build scripts.

**Measured after it** (2026-12-28, one run, one core given, processor seconds). Both columns are of the workspace
checked; the later one has the level of the next amendment in it and what main brought in between, so the difference is
that of the three together:

| The workspace checked | After the first cut | After this one |
|---|---|---|
| from nothing | 1,909 | 1,897 |
| after a line of the core (`parser.rs`) | 1,679 | 1,009 |
| after a line of the Rust runtime (`lib.rs`) | 1,572 | 821 |
| after a line of the emitter (`emit/forge/generator.rs`) | 1,406 | 768 |

For the emitter's line the level alone was measured, at 1,275, so some 507 of the 638 s are of the rest. For the
other two lines no reading tells the parts. The sums of the parts taken out had come to 520 to 550 for the runtime's
line; it saved 751. Of the 768 s of the emitter's line 238 are the build scripts': `sce-rust-scenarios` 101,
`sce-rust-tests` 62, `sce-forge-conformance` 46, `sce-server-suite` 22, `sce-rust-world` 7. The formal judges are
still compiled for it, 35 s, since they stand on the emitter.

**What holds it.** `a_package_that_links_the_generator_has_a_reason`: which packages outside `sce-build/` may link the
generator into their library or tests, each with its reason, and that no build script links the program.
`the_script_of_the_commands_is_given_what_generates_and_no_judge` and
`the_digest_of_the_generation_is_of_what_its_commands_are_compiled_from` hold the boundary and the digest.

**What was not taken.** A crate of the history checkers alone, below the core, for the runtimes' tests to link: three of
the eight files would have gone back, and a line of a checker would compile the 157 programs beside the inbox's again.

**Nor were the scripts of `sce-forge-conformance` and `sce-rust-world` made actions of the store** (docs/adr/0097),
which would have answered them where the generator and their documents are those of an earlier run. Counted on
2026-12-28 over 16 days of main: of 119 moves of the branch, 88 changed a source the digest of the generation covers,
and there every stored result misses. None changed the documents of either script and no such source, which is the
case the store is for. In the other 31 cargo runs neither script again where its directory stands. What is left is a
machine with an empty one, and there the store would save the 126 processor seconds the first script takes; the second
was not timed. A move is what one fetch of main brought, so two landings between two fetches count as one, and a
change was read from the paths. Whoever takes this up counts again first: it is worth doing when landings that move
those documents alone, or builds from an empty directory at a digest seen before, have become common.

## Amendment (2026-12-28): the crates from outside the workspace are optimised in every build

The amendment of 2026-12-26 on the generator's level left the crates under the generator at level 0 in a build script,
and gave as the reason that 41 s "is all there is to win back". That was read off the wrong comparison. The 41 s were
the difference between two levels of the generator's OWN code, over 450 runs of three trees. How long a generation
takes with the template engine and the readers of XML and JSON at another level was not measured, though the same
amendment says that a generation in a plain build is mostly in those.

**Measured now.** The workspace was checked as a commit checks it, from an empty target directory and again after one
line added to `emit/forge/generator.rs`, at 8f715952d4 and at a commit where what a build script links was at level 1
but for the generator's own packages. One core was given both times, and the figures are processor seconds, each of
one run.

| After a line of the emitter | At level 0 | At level 1 |
|---|---|---|
| The script of `sce-rust-scenarios` | 172 | 132 |
| of `sce-forge-conformance` | 137 | 118 |
| of `sce-rust-tests` | 101 | 65 |
| of `sce-server-suite` | 29 | 21 |
| of `sce-rust-world` | 28 | 29 |
| The five together | 467 | 365 |
| All that is compiled and run for the line | 1,406 | 1,275 |

A line of the generator costs a tenth less, 102 s of it in the scripts. The other 29 s of the total are not accounted
for, and may be the difference between two runs.

**What it costs.** From an empty directory the workspace took 2,068 s in place of 1,909. The two are not one reading:
the run at level 1 compiled 1,089 kinds of unit and the other 836, since the compile cache answered for more crates in
the earlier one. So 159 s is not the price of the level and no figure here is. Where both compiled a crate the price is
seen: `bindgen` 19 s in place of 2, `sce-rust-runtime` 20 in place of 5, `sce-rust-session-store` 25 in place of 5. It
is paid once for a version of the crate, and a compile cache keeps the result, where the 102 s are paid for every line
of the generator by everyone who builds the workspace after it.

**So `[profile.dev.package."*"]` states `opt-level = 1`.** Cargo gives that table to every package that is no member of
the workspace, wherever it is linked. The generator's packages keep their tables, which state no level.

**It is not where the measured commit stated it**, which was in `build-override`, with a level 0 for each package of the
generator to take it out of that again and a level 1 for each in the test profile. Cargo applies the table of a package
after that of `build-override`, so the level 1 of the test profile would have held for the generator in the build
scripts of every `cargo test` too: a build of it then takes 1,053 s and not 276 (the first table of that amendment).
A check, which is all that was measured, does not show it, since it runs in the dev profile. In the form taken:

- The generator is compiled as it was, everywhere: 0 in a plain build and in every build script, 1 in a test.
- The members of the workspace that a build script links, the two runtimes above among them, are at 0 as before. What
  the generator itself links of them is a few small readers, and their part of the 102 s is not known.
- A build script gains in a test run as it does in a check.
- A plain build and a test compile a crate from outside at one level, which they did not.
- **A plain build of what runs on the target pays too**: `cargo build` of the TLS peers compiles their cryptography and
  their HTTP at 1. That was not measured. A check compiles no code for the target and pays nothing there.

**What it does not change.** The bytes that are generated: a test has these crates at level 1 and holds the goldens. The
generator's use of its stack, which is that of its own code at level 0.

**What was not taken.** A table for each crate the generator depends on. It would spare the plain builds of the target,
and be a list of some dozens of names to keep true with every change of a dependency.

**What holds it.** `every_package_of_the_generator_is_built_alike`, which holds this table beside those of the generator
and of the profiles.

## Amendment (2026-12-28): the emitter is not cut further

The amendment of 2026-12-27 on the second landing has the layers of `sce-gen-emit` cut from each other afterwards. The
next cut was written, on a branch: what every printer uses, the mesh and the records leave the emitter, which keeps
about two thirds of its source. It was to be finished if the emitter's one compile was the longest part of the time a
check of the workspace takes after a line of it.

**It is not.** Read on 2026-12-28 with `scripts/measure_compile_peaks.py`, eight cores given on a shared machine and a
compile cache that answered nothing, after one line added to `emit/src/forge/generator.rs`. The check took 364 s, and
this is its longest chain:

| What | Seconds |
|---|---|
| The build of `sce-gen-emit` for the build scripts | 84 |
| The commands that generate, and the compile of the script | 17 |
| The build script of `sce-rust-scenarios` | 102 |
| The check of `sce-rust-scenarios` | 70 |
| The check of `sce-rust-tests` with its unit tests, after 26 s of others | 45 |

A third off the first is 28 s of the 364, and that at best. From an empty directory the emitter's build is 76 s, behind
112 of the core. So the branch is given up, at 9ea07c0714, and nothing of it is taken: about half of the places it moves
in tests and pages name a file that only the cut makes.

**What opens it again.** A reading in which the emitter's build is the longest link after a line of it. The script above
it is a generation of each static machine, so that is what to shorten first.

**Read for the cuts that landed.** D6 asks for a build from nothing and for what one line builds again. On one core, in
processor seconds, with a build script that links no judge: 1,897 from nothing, 1,009 after a line of the core's
`parser.rs`, 768 after one of the emitter, 821 after one of the Rust runtime. Before that step the last three were
1,679, 1,406 and 1,571. The two are not one comparison: a compile cache took part in both, the crates from outside the
workspace were at another level, and the scripts themselves became shorter in between. The step alone accounts for about
33 s of the difference after a line of the emitter, by the crates it no longer builds.

## Amendment (2026-12-31): the stack of the build scripts is held by the names their manifests give

Two checks of the amendment of 2026-12-27 on the stack rested on what the cuts after it changed, and were red.

- **The build scripts.** The check looked for calls of `sce_build`, and since the commands that generate stand apart, a
  script links `sce-gen-emit` or `sce-gen-commands`, so it found none. It now takes the names from each member's
  manifest, every build dependency that is a package under `sce-build/`, and a script that links one and in which no
  call is seen fails it. All that link one state the stack.
- **The first thread.** It had half of what the command line takes, and at level 1 that takes 248,599 bytes, whose half
  is under the 128 KiB the check asks for before it starts a program. It now has the 1 MiB that Windows gives one, on
  the document that nests as deep as one may, which takes about 6 MB at level 1 and 46 MB at level 0.
