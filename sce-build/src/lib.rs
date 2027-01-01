// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// sce-gen-core — what the rest of the generator stands on (docs/adr/0245).
//
// Everything between a document and what is printed of it: the readers, the
// checks and the lowerings, which say in no target language's file what they
// decided. The crate `sce-gen-emit` stands on this one and prints, and
// `sce-gen-commands` on that one, with the commands that generate and the action
// store; the library `sce-build` (its root is `crates/facade/lib.rs`) gives them on
// beside the other crates that stand on the emitter (`crates/diagram`,
// `crates/formal`, `crates/ttcn3`), and is what a consumer names. Below this crate stands `crates/toolchain`, which finds the programs of
// others the generator runs.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

/// The contents of `$path`, a file of the checkout outside this package
/// named by its path from the workspace root, compiled in from the copy the
/// build script puts in `$OUT_DIR` (`generator_witness::OUT_DIR_TREE`).
///
/// Never `include_str!` of its place in the checkout: cargo records such a
/// file by its absolute path, and a copy of the tree at another path then
/// compiles this crate again (`generator_witness::WITNESS_FILES` says when
/// that was measured). What is copied is what a digest of the generator
/// covers: the members of `WITNESS_FILES`, and the kind examples, the standard
/// library, the templates and the schemas the build script lays beside them. So
/// no other file of the checkout compiles in.
/// `tools/crate-layers/crate_layers.py` refuses an `include_str!` of any file
/// outside the package.
///
/// Exported for the other crates of the generator, each of which has a build
/// script of its own that makes the copies: `OUT_DIR` is that of the crate the
/// macro is written in. It is no part of what a consumer is given.
#[doc(hidden)]
#[macro_export]
macro_rules! checkout_file {
    ($path:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/tree/", $path))
    };
}

// A module whose file opens with `//!` documentation is summarized here in a
// plain `//` comment, not in `///`: rustdoc reads an outer `///` and the
// module's `//!` as one documentation and resolves the links of both from
// this file, where the module's own names are not in scope.

pub mod analyzer;
// The innermost-enclosing-anchor lookup behind
// `SCE_ERROR_CONTRACT.md` §2.1.2 — source location to the
// `sce:provenance` of the innermost anchored region enclosing it.
// Built by the parser, carried on [`model::SCXMLModel`], read by the
// stages that raise diagnostics.
pub mod anchor_index;
// An attribute value as the document spells it, beside the decoded value
// every check reads — so a refusal naming a piece of an expression
// reports it as written, on the row it sits on. See [`attribute_spelling`].
pub mod attribute_spelling;
// What the proofs of a machine's bounds read of its document alike: which
// states can be active together and the most a configuration of them weighs,
// the places a `<foreach>` walks, and a basis in lines of a comment
// (docs/adr/0056, docs/adr/0076, docs/adr/0132).
pub mod bound_reading;
// The file-scope C names the documents of one unit write, and the refusal of
// two documents that write one identifier (docs/adr/0213, step 8d).
pub mod c_unit_names;
pub mod cli_error;
pub mod cli_language;
// Text placed inside a comment in generated source — the one encoding
// that keeps opaque author text (`sce:req`, `sce:provenance`,
// `sce:unresolved`) from reaching code in any backend.
pub mod comment_text;
// How a binding of a mesh is talked over.
pub mod communication_pattern;
// What a caller of the generator decides of one compile.
pub mod compile_options;
// How deep the code of a document goes, held to what the compilers of its
// language read.
pub mod compiler_limits;
pub mod computed_route_analyzer;
// Which files a document may make the generator open: the one folder a caller names
// (`SCE_FILE_ROOT`), and a file outside it answered as a file that is not there.
pub mod confine;
// A forge document as its author wrote it: which pipeline reads it, and its text.
pub mod document_source;
// A document's state tree as the rows the Rust runtime's one Appendix D core
// reads: its states, histories and transitions numbered in document order, and
// their targets, children and history records as spans of shared pools.
pub mod document_tables;
pub mod driver_headers;
// The W3C SCXML ECMAScript datamodel — parsed, then emitted as Lua. It replaces the
// string-rewriting transformer whose entry point could not fail; see the
// module docs for what that signature cost.
pub mod ecmascript;
// What every pair of an atomic state and an event does to a machine of the
// compiled class: the plan its printed transition body is written from
// (docs/adr/0159).
pub mod effect_plan;
// §scxml-3.12.1 event descriptors — the one definition of which
// events a transition's `event` attribute matches.
pub mod event_descriptor;
// The features of a product line and the configurations Cargo can build of
// them (ADR 0057 §1).
pub mod feature_model;
// The predicates a generator writes to select code by a build's features
// (ADR 0057 §9).
pub mod feature_selector;
pub mod forge;
/// Content witness binding the `sce-codegen` binary to the sources it was
/// built from.
///
/// # The failure this exists for
///
/// CMake does not build `sce-codegen`. `cmake/SCEFindCodegen.cmake` locates
/// whatever binary happens to sit in `target/`, and the generation rules
/// list that binary in `DEPENDS` — so a *changed* binary regenerates, but
/// nothing ever produces a new one. `target/` is also excluded from the
/// transfer that populates a build machine, so a tree whose Rust sources
/// are current can generate with a binary that is months old.
///
/// That happened on 2026-08-13: one commit compiled locally and failed on
/// the build machine with an undeclared `Done_state_run`. The two trees
/// were byte-identical; the only difference was which binary was on disk.
/// Compilation failure is the lucky direction — when the older generator
/// is the *more permissive* one, the output compiles and is wrong, and the
/// acceptance suites cannot see it because they run against the generator
/// rather than against its age.
///
/// # Why the witness is content and not a timestamp
///
/// The first attempt at this compared mtimes at configure time and was
/// reverted the same day. The transfer that populates a build machine runs
/// `rsync -rlpgoD --checksum` — no `-t`, so mtimes are not preserved. Every
/// arriving source is newer than the remote binary, and the check refused
/// every remote configure for a generator that was in fact current. A
/// digest over bytes has no such dependency on how the tree was delivered.
///
/// # What the witness covers, and what it deliberately does not
///
/// The set is everything that decides what the compiled binary *is*:
/// [`generator_witness::WITNESS_FILES`] plus every file under
/// [`generator_witness::WITNESS_TREES`]. `Cargo.lock` is folded in as the
/// surrogate for dependency identity, since compiled bytes are not
/// reproducible enough to hash directly.
///
/// What generates is less than the program: a formal judge writes no generated
/// file. So a second digest is taken over the sources that generate alone
/// ([`generator_witness::Scope::Generation`]), which a generated file's records and
/// the key of its action name, and which no source of a judge moves.
///
/// The Jinja2 template tree is **not** in the set, and neither are the
/// schemas a run reads ([`generator_witness::RUN_TIME_SCHEMAS`]); that
/// omission is load-bearing rather than an oversight. A native `sce-codegen`
/// run on a checkout of its own sources reads them from disk at run time
/// (`SCE_TEMPLATE_DIR`, resolved by `locate_template_base`); the
/// `include_str!` registries `build.rs` emits serve the WASM build, which has
/// no filesystem, and a run on a checkout that does not hold the generator's
/// sources ([`run_time_files`]), whose actions name them by
/// `GENERATOR_RUN_TIME_DIGEST`. So an edited
/// template is already in effect for the binary CMake invokes, and
/// demanding a rebuild for one would refuse a build that is correct — the
/// same false refusal the mtime attempt was reverted for. A template edit
/// is caught where its effect lands instead — in the generated bytes, which
/// `--assert-unchanged` compares against the committed tree (§synth-6.2.6).
///
/// # How the two halves are compared
///
/// The build script of `sce-build` calls [`generator_witness::digest_hex`] at
/// compile time and embeds the result as `sce_build::PROGRAM_SOURCE_DIGEST`.
/// `sce-codegen verify-generator` calls the *same* function against the tree in front of
/// it and compares. One implementation answers both halves, so the
/// comparison cannot fail because two spellings of the algorithm drifted
/// apart — which is the failure mode a CMake-side reimplementation of the
/// hash would carry.
pub mod generator_witness;
// The name of a file the generator writes Go into, kept off the endings Go
// reads as a build constraint (`_arm`, `_linux`) or as a test (`_test`). See
// [`go_file_name::go_file_name`].
pub mod go_file_name;
// What the history checkers of the concurrent kinds share: the clock model,
// the real-time order, the checker's answer and the error of a file that is
// not a history (ADR 0062 §7).
pub mod history_common;
// Which `<send>` / `<invoke>` `type` values this build has a lowering
// path for, and the sites naming one it does not. Single source of
// truth for the accepted set — the per-backend send templates read the
// decision rather than each re-spelling the list.
pub mod host_processor_analyzer;
// The documents a set of documents is generated from — every document an
// `<sce:import>` reaches, the standard library's among them — each once, and
// the package directory each unit is generated into
// (`sce-codegen generate --with-imports`).
pub mod import_closure;
// The linearizability checker for inbox histories and the JSON form a
// runtime's inbox conformance test writes one in (docs/adr/0147, D3): ADR
// 0084's door judged against `docs/formal/InboxService.tla`. Here, and not in
// a runtime's tests, so `sce-codegen check-inbox-history` judges the history
// of every runtime.
pub mod inbox_history;
// What a statechart written in-line in another is called.
pub mod inline_child;
// What the text between the tags of a `<content>` or a `<data>` is, and the
// form it has on the wire.
pub mod inline_content;
// How deep a Rust machine's internal event queue must be, proven from what its
// document can raise for itself, or why no depth is proven (docs/adr/0076).
pub mod internal_queue_bound;
// The tree of objects a Kotlin machine declares its events in.
pub mod kotlin_event_tree;
// The languages the generator emits and which templates are whose, in a file
// the build script compiles as well.
pub mod language;
// The words of a target language a generated name may not take as they are.
pub mod language_words;
// The conventions a name is written in and how a name is cut into its words.
pub mod letter_case;
// Translation validation of a lifted Rust machine against each variant's own
// (ADR 0057 §9).
pub mod lift_validation;
// The bounds a deployment chooses: `sce:limit` names a bound, and the number a
// build gives the name replaces the one the document wrote.
pub mod limits;
// A text as a literal of each target language holds it, whatever its length.
pub mod literal_escape;
pub mod literal_text;
// What the unit generated from a statechart is named, and where it stands.
pub mod machine_unit;
// What a macrostep of a statechart costs, held to the budget its document
// declares and to its deployment's budget of a reaction (docs/adr/0169, D2).
pub mod macrostep_cost;
// Which states one macrostep can enter again, and what a microstep enters and
// exits, by which the cost of a macrostep counts a state's blocks.
mod macrostep_entries;
// The one place a statechart's state, history and event names become
// members of its generated code, and the refusal of a document in which two
// of them would become the same member.
pub mod member_names;
// How generated code spells the member that stands for a state or an event.
pub mod member_spelling;
// By which of two routes a backend serves a mesh-rpc request.
pub mod mesh_route;
// What a document's state tree bounds in the Rust runtime's microstep: the
// most states a configuration holds, the most transitions a selection enables,
// the depth of the hierarchy. The generator writes them on the policy it emits,
// so the runtime's buffers are the document's size and not a constant's.
pub mod microstep_bounds;
pub mod model;
// The rule that two names of one kind a document declares stay two names in
// snake_case, camelCase and PascalCase, whichever backend is generated
// (docs/adr/0213, D9).
pub mod name_folds;
// The name table of a Rust machine: its states and events in the order its
// `StateId` and `EventId` number them, which `generate` writes beside it so a
// reader of the runtime's records turns a number back into a name
// (docs/adr/0244).
pub mod name_table;
// How far a misspelling is from what the author meant — the one edit
// distance every "did you mean" in this crate is measured with.
pub mod near_miss;
// How deep what a document holds may nest, the one door its text is read
// through, and the counter each reader of an expression holds. See
// [`nesting::DEEPEST`].
pub mod nesting;
// The sites that send to the parent session (`<send target="#_parent">`)
// — the fact that a machine needs one, which only a deployment can
// satisfy. Published on the manifest as `needs_parent`.
pub mod parent_send_analyzer;
pub mod parser;
// Which of the two pipelines a document is read by.
pub mod pipeline;
// The platform a deployment places a machine or a queue on.
pub mod platform_class;
/// Byte-level mapping from an expanded SCXML document back to its
/// source origins. Consumed by the parser boundary to remap
/// post-expansion diagnostic coordinates (XSD line numbers,
/// roxmltree row/col, semantic validation) to author file/row/col.
/// See [`position_map`] for the shape and lookup semantics.
pub mod position_map;
// The condition under which an element is present, its canonical form and the
// exact check of one condition implying another (ADR 0057 §1, §5).
pub mod presence_condition;
// A statechart written against a feature model: the conditions on its
// elements, the variant each configuration denotes, and the check that no
// variant keeps a reference it removed (ADR 0057).
pub mod product_line;
// What a document is refused for under an authoring profile.
pub mod profile_refusal;
// Spec-provenance + requirement-traceability + unresolved-placeholder
// types — shared by [`model`], [`forge::model`], and
// [`forge::diagnostic`]. Shared-type rationale: the requirement
// report, unresolved-placeholder report, and provenance emit would
// fragment into incompatible representations if each grew its own.
pub mod provenance;
// The facts a generation computes about its documents, each kept with the
// inputs it read and given again only while they hold (docs/adr/0189).
pub mod query;
// The answer of a queryable of a machine, field by field.
pub mod queryable_leg;
// What a parse read of a document — its SCE elements and its `sce:`
// attributes — so what it did not read is refused rather than ignored.
pub mod read_ledger;
// §scxml-5.3: the one place a `<data>` id becomes a target-language reader
// name, and the decision of which variables get readers at all.
pub mod reader_names;
// Every node of a statechart that carries a requirement, and the refs it carries.
pub mod requirement_tree;
/// Single source of truth for `<xi:include>` / `<sce:use>` fragment
/// path resolution — the search-path precedence shared by
/// [`xinclude`] and [`template`] and mirrored by the C++ runtime's
/// `FragmentResolver.h`.
pub mod resolve;
// Where a byte of a text stands, asked of a table that is made of it once.
pub mod rows;
// Where a run reads the generator's run-time files, its templates and its
// schemas: the SCE source tree, or the copies compiled into the binary for a
// run on a checkout that does not hold the generator's sources. See
// [`run_time_files::RunTimeFiles`].
pub mod run_time_files;
// Single source of truth for `#[derive(...)]` attributes on every
// Rust type the codegen emits — shared across both Rust-emitting
// engines (statechart codegen in [`generator`] and forge codegen in
// [`forge::generator`]). Promoted out of `forge/` so neither engine
// reaches into the other's namespace for shared derive policy.
pub mod rust_derive_policy;
// The lints a consumer of generated Rust denies on a panic-free path, which
// the generated algorithms and buffer pools are held to.
pub mod rust_lint_policy;
pub mod sce_attr;
// How many delayed events a Rust machine's delayed-send queue can hold at once,
// proven from its document, or why no capacity is proven (docs/adr/0132).
pub mod scheduler_bound;
pub mod script_engine_analyzer;
// The languages of the script engines a machine may carry.
pub mod script_engine_language;
// The unqualified attributes the SCXML Recommendation defines for each
// element, and the refusal of one it does not: `<state type="parallel">`
// was read as an ordinary state without a word.
pub mod scxml_attributes;
// The children the SCXML Recommendation lets each element hold, and the
// refusal of one it does not: a `<transition>` written as a child of
// `<scxml>` was dropped, with its actions, without a word.
pub mod scxml_content_model;
/// Event-set exhaustiveness
/// validator. Flags compound `<state>` parents whose sibling children
/// disagree on event coverage with no parent fallthrough — the
/// AI-generated SCXML intent-gap pattern. Narrow heuristic (requires
/// a shared event vocabulary across siblings) keeps W3C IRP at zero
/// false positives.
pub mod scxml_exhaustiveness;
/// Guard analysis. Recognises
/// trivially-false `<transition cond>` expressions and shadowed
/// transitions (unconditional siblings making later same-event
/// siblings dead per §scxml-5.10). Stays narrow: language-prefixed
/// conds (`cpp:`, `kotlin:`, `rust:`) are opaque, token-prefix
/// superset shadowing is not flagged.
pub mod scxml_guard_analysis;
// The grammar W3C gives an identifier-bearing attribute (`id`,
// `target`, `initial`, `event`), checked at parse on the attribute
// itself. One sweep over the post-expansion document rather than a
// guard at each of the parser's reads, so an attribute a future
// reader picks up is already covered. Invoked from
// [`parser::SCXMLParser::parse_file`] and its in-memory siblings.
pub mod scxml_identifier;
// A statechart's closed interface (`sce:interface="closed"`): every event
// crossing it is one an imported event-schema declares.
pub mod scxml_interface;
/// Statechart graph reachability
/// validator. BFS from the document `initial` configuration computes
/// the design-time reach set and rejects orphan states / dead
/// transitions before codegen.
pub mod scxml_reachability;
pub mod scxml_recording_interception;
/// Statechart state-reference resolution. Rejects `<transition
/// target>`, `<state initial>`, `<initial>` and `<history>` default
/// ids that name nothing in the document — the shapes that otherwise
/// lower to a `State` enum variant the generator never declares.
/// Invoked from [`analyzer::can_generate_static_with`], the one gate the
/// library entry and the `sce-codegen` CLI both pass through.
pub mod scxml_references;
// A `<send>` a statechart addresses to itself that nothing takes: a lint,
// and the reading of "discarded" the closed interface shares.
pub mod scxml_self_send;
pub mod scxml_semantic;
pub mod scxml_send_delay;
// What a statechart declaring `sce:transition-function="emit"` is held to:
// every construct a pure function of (leaf state, event) cannot represent,
// refused where it is written.
pub mod scxml_transition_function;
// How long the id of a `<send>` of a document can be: the capacity the Rust
// runtime's scheduler gives the key a `<cancel>` finds a delayed send by.
pub mod send_id_bound;
// A number as the author wrote it, beside the number it denotes —
// so the pseudocode review surface can show `0x1a` where the model
// holds `26`. See [`source_literal`].
pub mod source_literal;
// Where the SCE source tree a run works in is, found from where the run
// starts and never from where the generator was compiled. See
// [`source_tree::find`].
pub mod source_tree;
// The stack the generator works on, whose size it states: how deep it goes is
// decided by no platform's default. See [`stack::run`].
pub mod stack;
// Which standard-library units (Go packages, C++ headers) a piece of
// generated source reaches for, read off the program text with literals and
// comments skipped, so that the import block of a generated file is decided in
// one place and not once per template.
pub mod std_imports;
// An author's JSON read the way they meant it: an object that writes a key
// twice is refused, not resolved to the last. See [`strict_json::from_str`].
pub mod strict_json;
// The binary image a test suite's documents are read into (docs/adr/0242, D3):
// its layout, writer and reader.
pub mod suite_image;
// What a build target has of read-modify-write atomics, from its triple: the width a deploy's
// `devices.<d>.target` says, so that a width typed beside it (`platform.atomic_rmw_width`) is a
// statement to check and not a second place the fact is kept.
pub mod target_atomics;
/// `sce:template` / `sce:use` / `sce:param` preprocessing —
/// parameterised composition adjacent to XInclude. AOT-only;
/// runs immediately after XInclude expansion
/// so templates see a post-XInclude document. See [`template`]
/// for the expansion semantics and error model.
pub mod template;
// Where a comment ends and code begins in the language a template emits —
// the lexical context the generator encodes each template value for.
pub mod template_lexing;
// The names the templates and the runtimes write into a generated type, which
// the build script reads off their text by this module's scans.
pub mod template_names;
/// What the core's own build script may tell cargo, held to by the rule the
/// integration tests hold the one of `sce-build` to.
#[cfg(test)]
#[path = "../tests/common/build_instructions.rs"]
mod test_build_instructions;
// The templates of the checkout, for the tests of the code that reads one. Only a
// test build has it.
#[cfg(test)]
pub(crate) mod template_tree;
// What a statechart of `sce:kind="test-component"` declares and writes of
// the test profile (docs/adr/0091, docs/SCE_TEST_PROFILE.md §11.5).
pub mod test_component;
/// How a unit test installs an executable stand-in it is about to run — the
/// integration tests' `common::executable`, included here by path so both
/// halves of the crate's tests share the one installer and the race it
/// closes (see that file).
#[cfg(test)]
#[path = "../../sce-repository-tests/src/executable.rs"]
mod test_executable;
/// How the tests of the crates that spell a name hold a spelling to the folds
/// (docs/adr/0213, D9): one source, included by each.
#[cfg(test)]
mod test_folds;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads and stands at the root of the checkout. A test names it here
/// and not by `env!("CARGO_MANIFEST_DIR")`, which is the directory of the
/// manifest its own crate is built by: each crate of the generator
/// (docs/adr/0245, D7) says at its root where this directory is from there,
/// and no test changes. This crate's manifest stands in the package's `src`.
/// Only a test build has it, so no build that ships holds the path of a checkout.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str = test_directory::directory_above(env!("CARGO_MANIFEST_DIR"));
/// How far from this crate's manifest that directory is: the one rule each
/// crate of the generator counts by.
#[cfg(test)]
#[path = "../tests/common/directory_above.rs"]
mod test_directory;
/// What a unit test reads of a decision record: one source, included by each
/// crate whose tests read one.
#[cfg(test)]
mod test_records;
// Where a generation's time goes, by phase and by document
// (`sce-codegen generate --timings`).
pub mod timings;
// A statechart that declares `sce:transition-function="emit"` as a pure
// function of (leaf state, event), computed once for every backend.
pub mod transition_function;
// The transitions of a machine as one list produced once — the record every
// transition surface renders.
pub mod transition_records;
// `<sce:unresolved>` placeholder
// detection — strict-mode build gate + NDJSON report. Drives
// `--strict-unresolved` on `generate` and `sce-codegen unresolved`.
pub mod unresolved_check;
// What a backend's language decides of the output for every build: its
// reader, writer, resolver and guard (ADR 0057 §10).
pub mod variant_dialect;
// The variants of a product line as the output for every build reads them:
// the selector of a set of variants, and the check of the output against
// each (ADR 0057 §9).
pub mod variant_lift;
// One source for every build of a product line, merged from the source each
// distinct variant generates, in any dialect (ADR 0057 §9 and §10).
pub mod variant_merge;
/// W3C XInclude preprocessing. Runs between XSD validation and
/// roxmltree's document parse so the AOT code generator consumes
/// the same post-expansion document as the C++ runtime. See
/// [`xinclude`] for the expansion semantics and the deliberate
/// divergence in error handling (runtime warns-and-continues,
/// AOT hard-errors).
pub mod xinclude;

/// Where a program of others the generator runs is found, and what a test does
/// with a check it cannot run without one: the crate below this one
/// (docs/adr/0245), given on under the names its modules always had.
pub use sce_gen_toolchain::{skip, toolchain};
