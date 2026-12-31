// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Trigger-coverage gate: a test whose input set is wider than any
// `paths:` filter could express must be run by a workflow that declares
// no filter at all.
//
// One direction of hook/CI agreement is already structural.
// `gate_registry.py` reads the `paths:` filters out of the workflows
// instead of restating them, so a pre-push stage cannot drift from the CI
// trigger it mirrors. Nothing played that role for the other direction —
// whether a test's *inputs* stay inside the trigger of the workflow that
// runs it. Where they do not, the gate is enforced only by whoever
// happens to run `cargo test` locally, and CI reports green on changes it
// never examined.
//
// That failure is measured. `roadmap_marker_gate` enumerates every
// tracked file, but the workflow running it filters on `sce-build/**` and
// a few siblings. On 2026-08-04 a violation landed under
// `tools/git-hooks/`, outside that filter: no workflow started, main went
// green, and a local run caught it days later. Widening the filter by
// hand fixes that one path and leaves the next one open, because the
// mismatch is between a filter and a tree — no list of globs is both
// correct and narrower than "everything".
//
// So the arrangement is: such gates run in a workflow with no filter, and
// this test pins that they do. It reads all of `.github/workflows/`,
// which makes it one of the gates it describes; it is registered below
// and runs beside `roadmap_marker_gate` in the same unfiltered workflow.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::common;
use common::generator_sources::{packages, rust_files_under, source_root, test_sources};
use common::rust_source::{code_mask, code_only, continues_ident};

/// Test files whose input set outgrows any path filter.
///
/// `roadmap_marker_gate` and `codegen_binary_resolution` read every
/// tracked file; this test and `hook_ci_parity` read every workflow;
/// `cmake_option_guard_scope` reads every tracked CMake file, and a
/// directory acquiring a `CMakeLists.txt` is exactly the change a glob
/// list written today would not cover.
/// Adding an entry is a claim that the test's inputs cannot be
/// enumerated as globs — and it obliges the unfiltered workflow to run
/// the target that holds it by name: the file's own, or the group the file
/// is a module of (`tests/groups`), which for such a file is one of the
/// groups that hold no other.
const UNFILTERABLE_GATES: &[&str] = &[
    // Asks `git ls-files` for every tracked source file in six languages and
    // lexes each one, so that a standards designation reaching a position
    // that RUNS is refused while the same name in a comment survives. The
    // case it exists for is a specification SCE has never seen, arriving in
    // a file that does not exist today — the requirement-closure machinery
    // is built to not know which standard wrote the document it reads — so a
    // `paths:` filter written over today's tree would enumerate the answers
    // it already has and by construction miss the arrival.
    "a_standard_named_in_code_is_one_sce_implements",
    // Sweeps every committed `*.scxml` and checks each identifier-bearing
    // attribute against the grammar W3C gives it, so a document added
    // anywhere changes what it reads. The case it exists for is a hostile
    // `id` or `event` arriving in a document — and the directory holding
    // that document does not have to be one any lane's `paths:` filter
    // names today, so a filter written over the fixture trees as they stand
    // enumerates the documents already known to pass and by construction
    // cannot start on the arrival it was built to refuse.
    "an_identifier_is_checked_against_the_grammar_w3c_gives_it",
    // The same sweep for the names SCE owns: it finds, in every committed
    // `*.scxml`, a document carrying each `sce:` identifier attribute and
    // feeds it a hostile name. A row's carrier can be any document in the
    // tree, and the one that proves a NEW row reachable does not exist yet,
    // so a filter written over today's fixture trees names the carriers it
    // already has and cannot start on the arrival.
    "a_name_the_generated_code_spells_is_a_code_identifier",
    // Parses every committed `*.scxml` and fails if the rule against two names
    // that a backend spells as one refuses any of them, so a document added
    // anywhere changes what it reads. A pair that folds can arrive in
    // whichever document an author writes next, in any directory, so a filter
    // written over today's fixture trees names the documents already known to
    // pass and by construction cannot start on the arrival.
    "a_forge_document_never_declares_one_name_twice",
    // Parses every committed `sce-static` `*.scxml` and refuses one whose
    // internal queue a loop grows without end: a handler that raises what it
    // takes, or a chain of raised events back to itself with no condition.
    // The document that holds such a loop next is one an author writes in any
    // directory, so a filter over today's fixture trees names the documents
    // already known to pass.
    "a_machine_whose_state_has_no_bound_is_refused",
    // Parses every committed `*.scxml` and refuses one carrying an `sce:`
    // attribute nothing reads, then writes an invented one on each W3C
    // element name the documents use. The attribute that proves a reader
    // missing arrives in whichever document an author writes next, in any
    // directory, so a filter over today's fixture trees names the documents
    // already known to pass.
    "an_sce_attribute_nothing_reads_is_refused_not_ignored",
    // Parses every committed `*.scxml` and refuses one carrying an unqualified
    // attribute the SCXML Recommendation does not define for its element, and
    // holds the table that says which is which to the specification text the
    // ledger keeps. The attribute that proves a table row missing arrives in
    // whichever document an author writes next, in any directory, so a filter
    // over today's fixture trees names the documents already known to pass.
    "an_scxml_attribute_outside_the_standard_is_refused",
    // Parses every committed `*.scxml` and refuses one holding an SCXML child
    // its parent's content model does not admit, and holds the table that
    // says which to the specification text the ledger keeps. The child that
    // proves a table row wrong arrives in whichever document an author writes
    // next, in any directory, so a filter over today's fixture trees names the
    // documents already known to pass.
    "an_scxml_child_outside_its_content_model_is_refused",
    // Asks `git ls-files` for every tracked file and decodes each one,
    // refusing a line of prose written in a script this tree does not write
    // prose in unless the file argues for it. What it exists for is a
    // sentence arriving in a file nobody thought to look at — the six it was
    // written for were spread across the C AOT suite, a Gradle properties
    // file and the visualizer, which share no prefix — so a `paths:` filter
    // written over the tree as it stands would name the places already
    // cleaned and by construction miss the next one.
    "non_latin_prose_declares_why_it_is_here",
    // Asks `git ls-files` for every tracked file and reads each SPDX licence
    // expression it carries, and every Cargo or Python manifest's licence
    // field, against the expression LICENSE-EXCEPTION.md gives. Every source
    // file carries one, so the file that spells it wrongly next is a file
    // that does not exist today, in any directory.
    "the_licence_expression_names_its_exception_as_an_addition",
    // Reads every tracked text for a command that asks cargo for a test file
    // by its name although the file is a module of a group, which has no
    // target of that name. The command is written next in a script, a message
    // or a comment of any language, in any directory.
    "each_test_file_stands_in_one_target",
    // Sweeps every tracked file under `scripts/` for a second spelling of the
    // parallel-jobs rule, so a script added anywhere under that tree changes
    // what it reads — and a NEW script carrying its own copy is the case the
    // gate exists for, which is exactly what a `paths:` filter written over
    // today's script list would stop it seeing.
    "build_jobs_has_one_owner",
    // Reads every `.yml` in `.github/workflows/` and asks whether each lane's
    // supersession setting matches its measured duration, so a workflow added
    // anywhere changes what it reads — and an unclassified one is the case it
    // exists for. A `paths:` filter cannot carry it for a second reason
    // besides: a gate inherits its workflow's filter as its hook triggers, so
    // naming `.github/workflows/**` on the lane that runs the workspace suite
    // classified every workflow path for a `ci_only` gate the hook is never
    // offered, taking away the full run that editing an unfiltered lane's own
    // file is supposed to buy (`unfiltered-workflow-self` in
    // tools/git-hooks/gate_registry.py).
    "ci_supersession_policy",
    // Reads every `.yml` in `.github/workflows/` for a runner label GitHub
    // moves (`ubuntu-latest`), so a workflow added anywhere changes what it
    // reads — and a new lane that copies the label from an old example is the
    // case it exists for. A `paths:` filter over the workflows that exist
    // names the lanes already pinned and cannot start on the one that arrives.
    "a_workflow_names_the_image_it_runs_on",
    "cmake_option_guard_scope",
    // Asks `git ls-files` for every tracked CMake file and refuses a plan of
    // a generation that no request of the same file asks ahead, which the
    // configure would send to the generator alone. The file that asks one
    // next can be a `CMakeLists.txt` in a directory that has none today, so
    // a `paths:` filter over the files that ask plans now names the answers
    // it already has and cannot start on the arrival.
    "the_conformance_cmake_route_declares_what_the_generator_plans",
    // Asks `git ls-files` for every tracked file and refuses a run of W3C
    // registry ids a file keeps as its own list instead of asking the
    // registry. The four copies it was written after sat in a C++ runner, a
    // WASM pre-js, an interactive test and a Python test, which share no
    // prefix, and the next one is written in a file that does not exist
    // today, so a `paths:` filter over the places already cleaned names the
    // answers and not the case.
    "no_file_keeps_a_copy_of_the_w3c_registry",
    // Asks `git ls-files` for every tracked file and reads each one that
    // decodes, looking for a configuration RULE stated on a line that
    // cites a clause which does not state it. A SEVENTH backend writing
    // the same sentence is the case it exists for, and that file does not
    // exist today — so a `paths:` filter over the six carrying the rules
    // now enumerates the answers it already knows and by construction
    // cannot name the arrival it was built to catch.
    "configuration_rules_cite_their_clause",
    "codegen_binary_resolution",
    "committed_sourcemap_drift",
    // Sweeps every committed *.scxml for a typed `<data>` that arrived
    // without a script engine, so a document added anywhere changes what it
    // reads. A `paths:` filter over today's fixture trees would cover the
    // answer it already knows and miss the case it exists for.
    "datamodel_read_accessor",
    "diagnostic_corpus_schema",
    // Asks `git ls-files` which tracked file BINDS the path of a
    // divergence list, because the one failure the list's own suites
    // cannot see is a list nothing opens any more — an unread list scores
    // its engine perfect in both directions. A reader is a compile
    // definition or a `const val`, and the next one will arrive in a file
    // that does not exist today, so a `paths:` filter written over the
    // tree as it stands enumerates the readers the gate already knows and
    // by construction cannot name the one whose arrival or departure it
    // exists to catch. It reads `ARCHITECTURE.md`'s engine matrix and the
    // two JSON files under `tests/ecmascript/` besides, and no workflow's
    // filter names any of the three.
    "ecma262_scoreboard_contract",
    // Compiles every `cond` / `expr` / `<script>` in every committed
    // document through the ECMAScript frontend, so a document added
    // anywhere changes what it reads — and it is the gate that says a
    // rejection cannot fire on a document that used to build, which is
    // exactly the claim a stale `paths:` filter would stop checking.
    "ecmascript_semantics",
    // Renders every committed document through every backend that lowers
    // ECMAScript and compares the refusals the acceptance walker reports
    // against the raises the artifacts carry. A document added anywhere
    // changes both sides of that comparison, and the direction that
    // matters — a refusal the walker invents — is only visible on a
    // document that carries the construct.
    "ecmascript_acceptance_parity",
    // Lowers every expression in every committed document once per scope
    // stage, so a document added anywhere changes what it reads. The
    // sweep is the lesser half of the reason: its census is what says
    // whether a run-time lowering surface needs a scope handle at all,
    // and a zero there is an answer rather than a silence. What keeps
    // the census honest is a document that crosses a stage boundary —
    // exactly the input a `paths:` filter over today's trees cannot
    // name.
    "scope_obligation",
    // Sweeps every authored document for a refused expression, so a
    // document added under `examples/` or `integration_resources/`
    // changes what it reads. It is also the only CI-side copy of
    // `scripts/gates/example-codegen.sh`, which has no workflow.
    "cli_expression_refusal",
    // Reads every command-carrying file under `scripts/` and
    // `.github/workflows/` to ask whether the commands that reach a
    // `cli`-gated test target turn the feature on. The lane that gets
    // that wrong next is a script or a workflow that does not exist
    // today — an unmet feature drops a target without building it and
    // without reporting a skip — so a `paths:` filter written over the
    // callers as they stand enumerates the answers it already knows and
    // by construction cannot name the arrival it exists to catch.
    "cli_feature_gating",
    // Parses every committed *.scxml and asserts that each guard a
    // backend emits without a data model carries a value decided at
    // build time, so a document added anywhere changes what it reads —
    // and a document carrying the shape it exists for is exactly what a
    // `paths:` filter over today's trees would stop it seeing.
    "cli_guard_emission",
    // Lints every authored machine, deriving that population from the
    // tree: tracked statecharts, less the W3C corpus, less the ones
    // another document includes. A document added anywhere changes what
    // it reads, and an included fragment added anywhere changes what it
    // leaves out — neither is a path a filter written today could name.
    // It is also where `scripts/gates/example-codegen.sh` kept its lint
    // sweep until 2026-09-22, and that gate has no push-time trigger.
    "cli_lint_sweep",
    // Runs the CLI over every committed *.scxml and performs the repair
    // each rejection proposes, so a document added anywhere changes both
    // what it reads and what it replays.
    "diagnostic_fix_is_applicable",
    // Derives the kinds it checks from every committed *.scxml, so no
    // `paths:` filter enumerates its inputs — a document added anywhere
    // changes what it reads.
    "forge_document_name_is_the_stem",
    "gate_registry_contract",
    "hook_ci_parity",
    // Parses every tracked W3C resource for its hybrid invokes, holds that no
    // stub child is tracked, and asks the generator to plan each stub's
    // generation — a document or a stub added anywhere under `resources/`
    // changes what it reads.
    "hybrid_stubs_are_written_only_by_the_generator",
    // Asks `git ls-files` which backends own a `tools/codegen/templates/mesh/
    // <dir>/` tree, and that answer IS the gate: a directory appearing there
    // gives a backend a generated router, so SCE_MESH.md §9.5's roster has to
    // flip with it. A `paths:` filter written over the tree as it stands
    // enumerates `mesh/cpp/` — the answer this gate already knows — and by
    // construction cannot name the directory whose arrival it exists to
    // catch. It then drives `sce-codegen` for every `--lang` to check the
    // roster against the binary, which widens the input set again.
    "mesh_rpc_backend_contract",
    // Asks `git ls-files` for the mutation corpus and then asks the harness
    // what each casefile declares, so a casefile added anywhere — or one
    // that starts naming a new target — changes both what it reads and what
    // it expects. A `paths:` filter over `sce-build/tests/mutations/**`
    // would cover the corpus and still miss the half that matters: the
    // declared targets are files all over the tree, and it is a change to
    // one of THOSE that the selection has to keep getting right.
    "mutation_rounds_selection",
    // Reads the lane's `timeout-minutes:` and then drives
    // `scripts/gates/mutation-rounds.sh` over the whole corpus, which asks
    // `git ls-files` which casefiles exist and `scripts/mutate --declares`
    // what each one holds — so a casefile added anywhere changes both the
    // schedule it reads and the case counts it checks that schedule against.
    // The half a filter could name is the lane's own two files, and naming
    // them is exactly what the suite carrying this test did not do:
    // `rust-workspace-tests.yml` lists its own workflow and not
    // `mutation-rounds.yml`, so an edit to the ceiling never started the
    // test that checks the ceiling.
    "mutation_corpus_fits_its_lane",
    // Judges the `concurrency:` key of `.github/workflows/mutation-rounds.yml`,
    // a property of the trigger machinery rather than of any source tree —
    // the input class a `paths:` list cannot be keyed to at all. Same
    // measurement as its neighbour above, and the same shape as the
    // 2026-08-04 failure this registry was written for: the only workflow
    // running it was `rust-workspace-tests.yml`, whose filter does not name
    // the lane file it reads, so every edit to that group was held to this
    // rule by a workflow the edit could not start.
    "mutation_round_survives_the_next_push",
    // Asks `git ls-files` which trees cite the spec, so a citation added
    // to any file anywhere changes its verdict. A `paths:` filter over
    // the backend runtimes would cover today's answer and miss the one
    // case the test exists for: a NEW tree drifting outside the ledger's
    // symbol scan.
    "ledger_symbol_axis_reach",
    // Reads every tracked CMake file to answer whether anything links a
    // Rust artifact yet, which is the premise the one OPEN row of the D1
    // ledger rests on. A directory can acquire a `CMakeLists.txt`
    // anywhere, and the link this watches for would arrive in a file
    // that does not exist today — so a `paths:` filter written over the
    // tree as it stands enumerates the answer the gate already knows and
    // by construction cannot name the file whose arrival it exists to
    // catch. It reads `docs/SCE_LUA_TRANSLATION_SEAM.md` and two
    // `sce-build/src/forge/` enums besides.
    "lowering_decision_ledger",
    "roadmap_marker_gate",
    "script_engine_census",
    "scope_terminology",
    "sourced_scripts_are_tracked",
    "sourcemap_symbol_markers",
    // Asks `git ls-files` for every tracked path and derives, by shape,
    // which of them carry this repository's specification model — a
    // `.atomic/` store, a `conformance/` registry, a vendored upstream
    // snapshot, a JSON claiming to catalogue something — then refuses any
    // that `SCE_WIRE_CONTRACTS.md` does not name. What it judges spans
    // `docs/spec/**`, `docs/sce-ledger/**`, `tests/**`, `embed/` and
    // `tools/`, and no workflow's `paths:` filter names those roots;
    // more to the point, the case it exists for is a surface in a
    // directory that does not exist today, which is by construction the
    // one a filter written over the current tree cannot enumerate. That
    // is not hypothetical here: the eight `.atomic` stores arrived
    // exactly that way and stayed unregistered until 2026-09-13, when a
    // session spent a day rebuilding one of them.
    "spec_surface_registration",
    // Reads every workflow to check that a test-running step can fail its
    // job. A `paths:` filter on `.github/workflows/**` would cover its
    // inputs today and stop covering them the moment a workflow moves.
    // Asks `git ls-files` for every tracked `*.scxml` and reads each one,
    // because the arrival it exists for is a document that does not exist
    // today: one carrying `sce:req` that nobody classified. A `paths:` filter
    // written over the three annotated documents this tree has would enumerate
    // the answers it already knows and by construction miss the fourth, which
    // is the only case that matters.
    "every_annotated_document_is_accounted_for",
    // Asks `git ls-files` for every `*.scxml` the repository holds and
    // checks that each declared `sce:` attribute reaches the IR and each
    // `sce:` element a document carries is one the grammar names. The
    // arrival it exists for is a document added anywhere — a new
    // attribute's first writer, or an element nobody declared — which a
    // `paths:` filter over today's fixture roots cannot enumerate. It read
    // the tree with `read_dir` before 2026-09-22, which this registry's
    // detector does not see, so it ran tree-wide without being listed.
    "a_declared_attribute_must_reach_the_ir",
    // Eight more sweeps of every `*.scxml` the repository holds, each
    // holding a property of the whole corpus — a rendering reads back, a
    // deployment annotation stays out of the document, a line opening a
    // block carries its word, every page shape normalises to one, a
    // rendering keeps the author's literal, an action touches only its
    // declared fields, the analyzer declares what it writes, and every
    // `sce:req` a document declares reaches the requirement walk. Each
    // walked the directory tree with the same hand-written skip list
    // before 2026-09-22, which this registry's detector could not see;
    // they now read through `common::repository`, which it can.
    "a_deployment_annotation_is_not_the_document",
    "a_line_that_opens_a_block_carries_its_word",
    "a_page_in_any_shape_normalises_to_the_canonical_one",
    "a_rendering_reads_back_as_the_same_document",
    "a_rendering_shows_the_literal_the_author_wrote",
    "an_action_uses_only_the_fields_its_tag_declares",
    "the_analyzer_declares_which_fields_it_writes",
    "transition_action_annotations",
    // Four sweeps of a named set of directories, each read from what git
    // tracks there: committed generated trees keep a pinned stamp, every
    // shipped template's literals are escaped, every CMake codegen step
    // declares its inputs, no spec citation carries a line number. Each
    // walked its directories from disk before 2026-09-22, which this
    // registry's detector could not see. For two of them that was a hole,
    // not a formality: the CMake and citation sweeps read `cmake/`,
    // `tests/`, `tools/` and the non-Rust `backends/`, which no lane that
    // runs them filters on, so a change there alone started nothing that
    // judged it. The drift sweep was covered all along by
    // `drift-verify.yml`, whose filter names its trees.
    "b9_drift_detection",
    "a_value_written_into_a_string_literal_is_escaped",
    "codegen_depfile_coverage",
    "spec_citations_carry_no_line_numbers",
    "test_result_gating",
    // Asks `git ls-files` for every tracked `*.sh` under `scripts/` and for
    // every `mnemosyne.toml`, and holds the Mnemosyne revision to one shell
    // reader and one binary list. A second reader is added by writing a NEW
    // script — which is precisely what a `paths:` filter over today's scripts
    // cannot name — and the workspace configs sit under two roots no lane's
    // filter shares. The pin it guards has been in three places at once; the
    // copy that hurt was the one nothing enumerated.
    "the_pin_is_read_from_one_place",
    // Asks `git ls-files` for every committed file of the trees a regeneration
    // sets aside and holds each to being recognised as generated or written by
    // hand, and holds each step's trees to the outputs bx.toml declares for
    // that step's action. The file that breaks it is a new kind of generated
    // file, in whichever tree a generator writes it into next, and neither the
    // helper under `scripts/lib/` nor bx.toml is in any lane's filter.
    "a_regeneration_removes_what_it_no_longer_writes",
    // Asks `git ls-files` for every committed file under the roots of each tree
    // declared `committed = false`. The file that breaks it is one added in a
    // directory of any language, where that language's lane reads it as source.
    "a_tree_that_is_not_committed_is_in_no_commit",
    // Asks `git ls-files` for every C++ unit and counts the generated machines each
    // includes. The unit that breaks the bound is one an author writes next, in a
    // directory no C++ lane's filter needs to name, and the lane that would show it
    // is the one that dies of it without a test failing.
    "a_cpp_test_unit_compiles_a_bounded_number_of_machines",
    // Asks `git ls-files` for every tracked `*.scxml` and holds the tables of
    // each document the generator accepts to the numbering the Rust runtime's
    // Appendix D core relies on (ADR 0064). The document whose tree breaks
    // that numbering is one an author adds next, in any directory, and the
    // lanes that run `sce-build`'s suites filter on paths that do not name it.
    "a_documents_tables_are_its_tree_in_document_order",
    // Asks `git ls-files` for every tracked `*.scxml` and holds the rows and
    // the procedures the C++ machine of each document both backends write to
    // the C11 machine's. The document whose rows would part the two is one an
    // author adds next, in any directory no lane's filter names.
    "the_cpp_rows_are_the_c11_rows",
    // Asks `git ls-files` for every tracked shell script and refuses a pipe
    // handed to a reader that leaves before its writer is done. The script
    // that writes the next one is any script, in any directory, and most of
    // them sit where no lane's filter looks.
    "a_pipeline_has_no_reader_that_leaves_early",
    // Asks `git ls-files` for every tracked `*.scxml` and holds each
    // generatable document's selection rows to the events its descriptors
    // match. The document whose rows would enable the wrong event is one an
    // author adds next, in any directory no lane's filter names.
    "a_transitions_enabling_events_are_the_rows_its_event_enum_numbers",
    // Runs every generatable document of the static class in the corpus on
    // the class walker and on the general one, with seeded random events, and
    // holds the two to one journal. A document enters the class by its shape,
    // wherever it is written, so a filter over today's fixtures names the
    // documents already known to agree.
    "the_class_walker_runs_as_the_general_interpreter_does",
    // Asks `git ls-files` for every tracked `*.scxml` and holds the effect
    // plan of each document of the compiled class to the class walker over
    // every pair of a state and an event. A document enters the class by its
    // shape, wherever it is written, so a filter over today's fixtures names
    // the documents already known to agree.
    "the_effect_plan_does_what_the_class_walker_does",
    // Asks `git ls-files` for every decision record under `docs/adr/` and
    // refuses a number two records carry or a title that reads another
    // number. The record that breaks it is the next one written, and no lane
    // that runs `sce-build`'s suites names `docs/adr/**` in its filter: the
    // two records that shared 0146 and the two that shared 0148 each landed
    // on a push that started no lane reading the directory.
    "an_adr_is_titled_by_a_number_no_other_adr_has",
    // Reads the lane that starts Bazel's gate and refuses one that a committed
    // file of a declared tree does not start. The tree declared next keeps its
    // files where its language keeps them, in a directory this suite's lane
    // names only if somebody thought of it.
    "the_bazel_trial_declares_what_the_generator_writes",
    // Reads the build script of every member of the workspace, and calls the
    // generator's whole command line, some of whose commands ask git for every
    // tracked file. The script that calls the library on the first thread of
    // its process is a new member's, in any directory.
    "the_generator_works_within_half_of_its_stack",
    "workflow_trigger_coverage",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// Every workflow as `(file name, text)`, sorted for stable diagnostics.
fn workflows() -> Vec<(String, String)> {
    let dir = repo_root().join(".github/workflows");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {}", dir.display(), e))
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x == "yml" || x == "yaml")
        })
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(e.path())
                .unwrap_or_else(|err| panic!("read {}: {}", e.path().display(), err));
            (name, text)
        })
        .collect();
    out.sort();
    assert!(
        out.len() > 5,
        "found only {} workflow file(s) — enumeration is broken",
        out.len()
    );
    out
}

/// The body of the top-level `on:` key: every line indented under it, up
/// to the next line that starts in column zero. A top-level comment ends
/// the block, so prose about triggers cannot be mistaken for one.
fn on_block(name: &str, text: &str) -> String {
    let mut lines = text.lines();
    let mut saw_on = false;
    for line in lines.by_ref() {
        if line.starts_with("on:") {
            assert_eq!(
                line.trim_end(),
                "on:",
                "{name}: `on:` carries an inline value; this gate reads the block form only"
            );
            saw_on = true;
            break;
        }
    }
    assert!(saw_on, "{name}: no top-level `on:` key");

    let mut block = String::new();
    for line in lines {
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !line.trim().is_empty() && !indented {
            break;
        }
        block.push_str(line);
        block.push('\n');
    }
    block
}

/// Whether the `on:` block narrows which changes start the workflow.
/// `paths-ignore` counts: it is the same filter with the sense flipped.
fn declares_path_filter(on: &str) -> bool {
    on.lines()
        .map(str::trim)
        .any(|l| l == "paths:" || l == "paths-ignore:")
}

/// Whether a workflow runs a target that holds the test file `file` **by
/// name**: the group the file is a module of, or the file itself.
///
/// A workspace sweep (`cargo test --workspace`) also executes the target,
/// but coverage acquired that way is bound to the sweep's own trigger —
/// which is exactly the filter this gate exists to escape. Counting only
/// `--test <name>` keeps the coverage declared rather than incidental.
fn runs_by_name(text: &str, file: &str) -> bool {
    let targets = common::test_groups::targets_of(file);
    let names_one = |script: &str| {
        // `run:` bodies wrap with trailing backslashes; join them so a
        // continuation does not hide the flag from a line-wise scan.
        script
            .replace("\\\n", " ")
            .lines()
            .filter(|line| line.contains("cargo test"))
            .any(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                words
                    .windows(2)
                    .any(|pair| pair[0] == "--test" && targets.contains(pair[1]))
            })
    };
    if names_one(text) {
        return true;
    }

    // A workflow may delegate to the gate runner instead of restating
    // the target list, in which case the names live one file away. Not
    // following the delegation would read "no workflow runs this gate"
    // off a workflow that runs exactly it — the reading that made this
    // test red the first time a lane was converted.
    for line in text.replace("\\\n", " ").lines() {
        let Some(rest) = line.split("scripts/gate ").nth(1) else {
            continue;
        };
        for slug in rest.split_whitespace() {
            let script = repo_root().join(format!("scripts/gates/{slug}.sh"));
            if fs::read_to_string(&script).is_ok_and(|body| names_one(&body)) {
                return true;
            }
        }
    }
    false
}

/// Text that reaches past any glob list, counted.
///
/// Two signatures, both of which have to be spelled where the reading
/// happens to do the thing they signal: shelling out to git's tracked-file
/// enumeration, and reading the workflow directory. The former is
/// assembled at compile time so this file does not match itself on a
/// signature it never uses.
fn tree_wide_reads(code: &str) -> usize {
    let tracked_file_enumeration = concat!("ls-", "files");
    code.matches(tracked_file_enumeration).count() + code.matches(".github/workflows").count()
}

/// Whether `text` NAMES `ident` — as a word, not as a run of characters.
///
/// `every_texts_of` contains `every_text`, and answering yes to that would
/// report a call nobody makes.
fn names_ident(text: &str, ident: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let w: Vec<char> = ident.chars().collect();
    if w.is_empty() || w.len() > t.len() {
        return false;
    }
    (0..=t.len() - w.len()).any(|i| {
        t[i..i + w.len()] == w[..]
            && (i == 0 || !continues_ident(t[i - 1]))
            && (i + w.len() == t.len() || !continues_ident(t[i + w.len()]))
    })
}

/// Every function in one module source, paired with the text of its body:
/// [`fn_items`] with only what the shared module's derivation asks of it.
fn fn_bodies(code: &str, mask: &str) -> Vec<(String, String)> {
    fn_items(code, mask)
        .into_iter()
        .map(|item| (item.name, item.body))
        .collect()
}

/// One outermost function of a source, with what a caller in another file
/// needs to name it.
struct FnItem {
    name: String,
    /// The body as code, literals kept: where a read's signature is spelled.
    body: String,
    /// The same body with its literals blanked: where a call is spelled.
    body_mask: String,
    /// The inline `mod NAME { .. }` blocks around it, outermost first.
    inline: Vec<String>,
    /// The type, and the trait, of the `impl` (or `trait`) block around it.
    owners: Vec<String>,
    /// Takes `self`, so `value.name(..)` calls it.
    method: bool,
    /// Callable from outside its module: declared `pub` in any form, or a
    /// trait's, which is as visible as the trait. A method of a trait the
    /// same source declares without `pub` is called by `.name(` only where
    /// the trait is in scope, its module and the ones below it, as a private
    /// method of the type's own is.
    public: bool,
}

/// A brace the walk is inside of, as far as naming an item goes.
enum Block {
    /// `mod NAME { .. }`: its functions sit one module further down.
    Module(String),
    /// `impl [Trait for] Type { .. }` or `trait Name { .. }`: the names a
    /// path qualifies its functions by, and whether it is of a trait visible
    /// outside its module: one declared `pub`, or one this source does not
    /// declare, whose visibility it cannot see and so takes as public.
    Owner {
        names: Vec<String>,
        of_public_trait: bool,
    },
    /// Any other brace: a struct, an enum, a `const` block.
    Other,
}

/// Every function in one module source, with its body and what encloses it.
///
/// The structure is read off the MASK and the body sliced out of the code
/// at the same offsets, because a `{` inside a string literal is data: a
/// scan that counted it would run one body to the end of the file. An
/// unbalanced body is a hard error rather than a shorter answer — a parse
/// that silently gives up reports every helper past that point as reading
/// nothing, which is the quiet direction this whole gate exists to refuse.
///
/// Outermost only. A nested `fn` is not a name a test can call, and
/// attributing its read to both itself and the body it sits in would count
/// one read twice — which is exactly what the equality below measures.
///
/// The braces between functions are followed too, so that each function
/// knows the inline module and the `impl` it sits in: the names another
/// file has to spell to reach it. A `}` that closes nothing the walk
/// opened, or a block still open at the end, is the same hard error.
fn fn_items(code: &str, mask: &str) -> Vec<FnItem> {
    let c: Vec<char> = code.chars().collect();
    let m: Vec<char> = mask.chars().collect();
    assert_eq!(
        c.len(),
        m.len(),
        "the mask is {} char(s) long against the code's {} — they are not the \
         same walk any more, so an offset into one is not an offset into the other",
        m.len(),
        c.len()
    );

    let private = private_traits(&m);
    let mut out: Vec<FnItem> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut i = 0usize;
    while i < m.len() {
        if let Some(after_kw) = keyword_at(&m, i, "fn") {
            let start = skip_whitespace(&m, after_kw);
            let end = ident_end(&m, start);
            if end == start {
                i += 1;
                continue;
            }
            let name: String = m[start..end].iter().collect();

            // A declaration without a body ends at the `;` before any brace.
            let Some(open) = block_opening(&m, end) else {
                i = end;
                continue;
            };

            let mut depth = 0usize;
            let mut k = open;
            let close = loop {
                match m[k] {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break k;
                        }
                    }
                    _ => {}
                }
                k += 1;
                assert!(
                    k < m.len(),
                    "the body of `fn {name}` never closes: the mask still carries a \
                     brace that belongs to a literal, so the structure being read \
                     is not the file's"
                );
            };

            let (owners, of_public_trait) = blocks
                .iter()
                .rev()
                .find_map(|block| match block {
                    Block::Owner {
                        names,
                        of_public_trait,
                    } => Some((names.clone(), *of_public_trait)),
                    _ => None,
                })
                .unwrap_or_default();
            out.push(FnItem {
                inline: blocks
                    .iter()
                    .filter_map(|block| match block {
                        Block::Module(module) => Some(module.clone()),
                        _ => None,
                    })
                    .collect(),
                owners,
                method: receives_self(&m[end..open]),
                public: of_public_trait || declared_public(&m, i),
                body: c[open + 1..close].iter().collect(),
                body_mask: m[open + 1..close].iter().collect(),
                name,
            });
            i = close + 1;
            continue;
        }
        if let Some(after_kw) = keyword_at(&m, i, "impl") {
            match block_opening(&m, after_kw) {
                Some(open) => {
                    let names = impl_owners(&m[after_kw..open]);
                    // `impl Trait for Type`: the trait is the second name.
                    let of_public_trait = names.get(1).is_some_and(|name| !private.contains(name));
                    blocks.push(Block::Owner {
                        names,
                        of_public_trait,
                    });
                    i = open + 1;
                }
                None => i = after_kw,
            }
            continue;
        }
        if let Some(after_kw) = keyword_at(&m, i, "trait") {
            let start = skip_whitespace(&m, after_kw);
            let end = ident_end(&m, start);
            match block_opening(&m, after_kw) {
                Some(open) if end > start => {
                    blocks.push(Block::Owner {
                        names: vec![m[start..end].iter().collect()],
                        of_public_trait: declared_public(&m, i),
                    });
                    i = open + 1;
                }
                _ => i = after_kw,
            }
            continue;
        }
        if let Some(after_kw) = keyword_at(&m, i, "mod") {
            let start = skip_whitespace(&m, after_kw);
            let end = ident_end(&m, start);
            let brace = skip_whitespace(&m, end);
            if end > start && m.get(brace) == Some(&'{') {
                blocks.push(Block::Module(m[start..end].iter().collect()));
                i = brace + 1;
            } else {
                i = after_kw;
            }
            continue;
        }
        match m[i] {
            '{' => blocks.push(Block::Other),
            '}' => assert!(
                blocks.pop().is_some(),
                "a `}}` at character {i} closes no block the walk opened: the mask \
                 still carries a brace that belongs to a literal, so the structure \
                 being read is not the file's"
            ),
            _ => {}
        }
        i += 1;
    }
    assert!(
        blocks.is_empty(),
        "{} block(s) never close: the mask still carries a brace that belongs \
         to a literal, so the structure being read is not the file's",
        blocks.len()
    );
    out
}

/// The traits the masked source `m` declares with no `pub` in any form.
fn private_traits(m: &[char]) -> BTreeSet<String> {
    (0..m.len())
        .filter_map(|at| {
            let after = keyword_at(m, at, "trait")?;
            let start = skip_whitespace(m, after);
            let end = ident_end(m, start);
            (end > start && !declared_public(m, at)).then(|| m[start..end].iter().collect())
        })
        .collect()
}

/// Where the block an item opens at or after `from` starts: the first `{`,
/// unless a `;` ends the item first.
fn block_opening(m: &[char], from: usize) -> Option<usize> {
    m[from..]
        .iter()
        .position(|c| *c == '{' || *c == ';')
        .map(|k| from + k)
        .filter(|k| m[*k] == '{')
}

/// The first character at or after `from` that is not whitespace.
fn skip_whitespace(s: &[char], from: usize) -> usize {
    let mut j = from;
    while j < s.len() && s[j].is_whitespace() {
        j += 1;
    }
    j
}

/// Where the whitespace that ends at `end` starts.
fn skip_whitespace_back(s: &[char], end: usize) -> usize {
    let mut j = end;
    while j > 0 && s[j - 1].is_whitespace() {
        j -= 1;
    }
    j
}

/// Where the identifier that starts at `from` ends.
fn ident_end(s: &[char], from: usize) -> usize {
    let mut j = from;
    while j < s.len() && continues_ident(s[j]) {
        j += 1;
    }
    j
}

/// Past the `<..>` that opens at `from`. The `>` of a `->` closes nothing.
fn past_angles(s: &[char], from: usize) -> usize {
    let mut depth = 0usize;
    let mut k = from;
    while k < s.len() {
        match s[k] {
            '<' => depth += 1,
            '>' if k > 0 && s[k - 1] == '-' => {}
            '>' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
        k += 1;
    }
    s.len()
}

/// The names an `impl` header gives its functions' paths: the type, and
/// the trait when it is `impl Trait for Type`.
fn impl_owners(header: &[char]) -> Vec<String> {
    let mut j = skip_whitespace(header, 0);
    if header.get(j) == Some(&'<') {
        j = past_angles(header, j);
    }
    let rest = &header[j..];
    let mut depth = 0usize;
    let mut end = rest.len();
    let mut for_at = None;
    let mut k = 0usize;
    while k < rest.len() {
        match rest[k] {
            '<' => depth += 1,
            '>' if k > 0 && rest[k - 1] == '-' => {}
            '>' => depth = depth.saturating_sub(1),
            _ if depth == 0 && keyword_at(rest, k, "where").is_some() => {
                end = k;
                break;
            }
            _ if depth == 0 && for_at.is_none() && keyword_at(rest, k, "for").is_some() => {
                for_at = Some(k);
            }
            _ => {}
        }
        k += 1;
    }
    match for_at {
        Some(at) => [owner_name(&rest[at + 3..end]), owner_name(&rest[..at])]
            .into_iter()
            .flatten()
            .collect(),
        None => owner_name(&rest[..end]).into_iter().collect(),
    }
}

/// The last segment of the type path `part` spells: `Judge` of
/// `&'a mut crate::seams::Judge<'_>`.
fn owner_name(part: &[char]) -> Option<String> {
    let text: String = part.iter().collect();
    let mut t = text.trim().trim_start_matches(['!', '&']).trim_start();
    if let Some(lifetime) = t.strip_prefix('\'') {
        t = lifetime.trim_start_matches(continues_ident).trim_start();
    }
    for qualifier in ["mut ", "dyn "] {
        if let Some(rest) = t.strip_prefix(qualifier) {
            t = rest.trim_start();
        }
    }
    let path: String = t
        .chars()
        .take_while(|c| continues_ident(*c) || *c == ':')
        .collect();
    path.rsplit("::")
        .find(|segment| !segment.is_empty())
        .map(str::to_string)
}

/// Whether a signature's first parameter is `self` in any of its forms.
fn receives_self(signature: &[char]) -> bool {
    let mut j = skip_whitespace(signature, 0);
    if signature.get(j) == Some(&'<') {
        j = past_angles(signature, j);
    }
    let Some(open) = signature[j..].iter().position(|c| *c == '(').map(|k| j + k) else {
        return false;
    };
    let mut depth = 0usize;
    let mut end = open + 1;
    while end < signature.len() {
        match signature[end] {
            '(' | '[' | '<' => depth += 1,
            '>' if signature[end - 1] == '-' => {}
            ')' | ']' | '>' if depth > 0 => depth -= 1,
            ')' | ',' if depth == 0 => break,
            _ => {}
        }
        end += 1;
    }
    let first: String = signature[open + 1..end].iter().collect();
    names_ident(&first, "self")
}

/// Whether the `fn` at `fn_at` is declared `pub` in any form, past the
/// qualifiers that may stand between the two.
fn declared_public(m: &[char], fn_at: usize) -> bool {
    let mut end = fn_at;
    loop {
        end = skip_whitespace_back(m, end);
        if end > 0 && m[end - 1] == ')' {
            // `pub(crate)`, `pub(super)`, `pub(in path)`.
            let mut depth = 0usize;
            let mut k = end;
            while k > 0 {
                k -= 1;
                match m[k] {
                    ')' => depth += 1,
                    '(' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let close = skip_whitespace_back(m, k);
            let mut start = close;
            while start > 0 && continues_ident(m[start - 1]) {
                start -= 1;
            }
            return m[start..close].iter().collect::<String>() == "pub";
        }
        let mut start = end;
        while start > 0 && continues_ident(m[start - 1]) {
            start -= 1;
        }
        let word: String = m[start..end].iter().collect();
        match word.as_str() {
            // An `extern` ABI's literal is blanked, so it reads as whitespace.
            "const" | "async" | "unsafe" | "extern" => end = start,
            _ => return word == "pub",
        }
    }
}

/// Whether the word `kw` starts at `i`, and where it ends if so.
fn keyword_at(s: &[char], i: usize, kw: &str) -> Option<usize> {
    let w: Vec<char> = kw.chars().collect();
    let end = i + w.len();
    (end <= s.len()
        && s[i..end] == w[..]
        && (i == 0 || !continues_ident(s[i - 1]))
        && (end == s.len() || !continues_ident(s[end])))
    .then_some(end)
}

/// The `mod NAME;` declarations one Rust file makes for a SEPARATE file.
///
/// Read off the mask, so a declaration cannot be spelled by a string
/// literal, and cut at the `;`: `mod tests {` is a module whose code is
/// already this file's own and is not a second file to open. A module a
/// `#[path]` places is not among them: `path_declarations` says which file
/// that one is.
fn declared_submodules(path: &Path, text: &str) -> Vec<String> {
    let mut declared: Vec<String> = code_mask(text)
        .lines()
        .filter_map(|line| {
            let t = line.trim();
            let rest = t
                .strip_prefix("pub mod ")
                .or_else(|| t.strip_prefix("pub(crate) mod "))
                .or_else(|| t.strip_prefix("mod "))?;
            let name = rest.strip_suffix(';')?.trim();
            (!name.is_empty() && name.chars().all(continues_ident)).then(|| name.to_string())
        })
        .collect();
    for (name, _) in path_declarations(path, text) {
        let at = declared.iter().position(|found| *found == name);
        let at = at.unwrap_or_else(|| {
            panic!(
                "{}: a `#[path]` places `mod {name}`, which this walk reads as no \
                 declaration of a file, so it would look for that module by the \
                 default rule too",
                path.display()
            )
        });
        declared.remove(at);
    }
    declared
}

/// Where the children of one module file live.
///
/// A crate root and a `mod.rs` own their own directory; any other module
/// file owns a directory named after it. That is the language's rule, and
/// spelling it here is what lets the walk follow a module tree it has not
/// been told the shape of.
fn child_dir(path: &Path, is_crate_root: bool) -> PathBuf {
    let parent = path
        .parent()
        .unwrap_or_else(|| panic!("{} has no parent directory", path.display()))
        .to_path_buf();
    if is_crate_root || path.file_name().and_then(|n| n.to_str()) == Some("mod.rs") {
        parent
    } else {
        let stem = path
            .file_stem()
            .unwrap_or_else(|| panic!("{} has no stem", path.display()));
        parent.join(stem)
    }
}

/// The one file a `mod NAME;` in `dir` resolves to.
///
/// Both spellings are looked for and exactly one must exist. Zero is a
/// declaration the compiler could not satisfy either; two is a tree whose
/// meaning depends on which the reader picked, and picking is what a gate
/// must not do.
fn resolve_submodule(dir: &Path, name: &str) -> PathBuf {
    let flat = dir.join(format!("{name}.rs"));
    let nested = dir.join(name).join("mod.rs");
    match (flat.exists(), nested.exists()) {
        (true, false) => flat,
        (false, true) => nested,
        (true, true) => panic!(
            "`mod {name};` under {} resolves to both {} and {}",
            dir.display(),
            flat.display(),
            nested.display()
        ),
        (false, false) => panic!(
            "`mod {name};` under {} resolves to neither {} nor {}",
            dir.display(),
            flat.display(),
            nested.display()
        ),
    }
}

/// Every source file the integration targets compile in besides their own.
///
/// The roots are DERIVED from what the test sources declare, not named:
/// `common` is today's answer and not the question, and a second support
/// module would otherwise be a door this detector does not know about.
/// From each root the walk follows the module tree, and every directory it
/// enters is cross-checked against its own contents — the declaration and
/// the directory are two independent statements of the same set, so a
/// reader that lost one answers with a module smaller than the one the
/// compiler builds and every helper it failed to open reads nothing.
///
/// A file a `#[path]` places is read as any other. Its directory is another
/// module's and says nothing of this one, so it is not cross-checked, and the
/// modules it declares itself lie beside it, as those of a `mod.rs` do.
fn shared_module_sources() -> Vec<(String, String)> {
    let checkout = canonical(&repo_root());
    let mut crate_root_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    let mut placed: BTreeSet<PathBuf> = BTreeSet::new();
    let mut declaring = 0usize;
    for path in test_sources(&checkout) {
        let src =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
        let names = declared_submodules(&path, &src);
        let by_path = path_declarations(&path, &src);
        if !names.is_empty() || !by_path.is_empty() {
            declaring += 1;
        }
        placed.extend(by_path.iter().map(|(_, file)| canonical(file)));
        let dir = child_dir(&path, true);
        for name in names {
            roots.insert(canonical(&resolve_submodule(&dir, &name)));
        }
        crate_root_dirs.insert(dir);
    }
    assert!(
        declaring > 0 && !roots.is_empty(),
        "{declaring} test source(s) declared a separate module and {} root(s) \
         resolved; the declarations are not being read, so every helper they \
         reach is invisible to this gate",
        roots.len()
    );

    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut queue: Vec<PathBuf> = roots.iter().chain(&placed).cloned().collect();
    let mut module_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    while let Some(path) = queue.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let text =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
        let is_placed = placed.contains(&path);
        let here = child_dir(&path, is_placed);
        for name in declared_submodules(&path, &text) {
            queue.push(canonical(&resolve_submodule(&here, &name)));
        }
        for (_, file) in path_declarations(&path, &text) {
            let file = canonical(&file);
            placed.insert(file.clone());
            queue.push(file);
        }
        // A crate root's own directory holds the test targets, not a
        // module's files, so it is never one of these.
        if let Some(parent) = path.parent() {
            if !is_placed && !crate_root_dirs.contains(parent) {
                module_dirs.insert(parent.to_path_buf());
            }
        }
        out.push((
            path.strip_prefix(&checkout)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned(),
            text,
        ));
    }

    for module_dir in &module_dirs {
        let on_disk: BTreeSet<PathBuf> = fs::read_dir(module_dir)
            .unwrap_or_else(|e| panic!("read {}: {}", module_dir.display(), e))
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("rs"))
            .collect();
        let missed: Vec<String> = on_disk
            .iter()
            .filter(|p| !seen.contains(*p))
            .map(|p| p.display().to_string())
            .collect();
        assert!(
            missed.is_empty(),
            "the declarations and the directory {} disagree: {:?} sit(s) in \
             the module and were not read, so anything they read is invisible \
             here",
            module_dir.display(),
            missed
        );
    }
    out.sort();
    out
}

/// The helpers in that module whose own reading outgrows a filter.
///
/// Seeded by the signature and then closed over calls: a helper that calls
/// one is one, because the caller's caller gets the same input set and a
/// thin wrapper is the obvious next shape of a module written to be the
/// single reader.
///
/// A helper that calls a linked library's reader by a name it can be called
/// by is one too: the module is test code, and it links the library like
/// the test does (see `library_helpers` for which names those are).
fn tree_wide_helpers(
    sources: &[(String, String)],
    library: &BTreeSet<LibraryFn>,
) -> BTreeSet<String> {
    let bodies: Vec<(String, String)> = sources
        .iter()
        .flat_map(|(_, text)| fn_bodies(&code_only(text), &code_mask(text)))
        .collect();

    let calling_a_library: Vec<String> = sources
        .iter()
        .flat_map(|(name, text)| {
            let mask = code_mask(text);
            let site = test_site(name, &mask);
            fn_items(&code_only(text), &mask)
                .into_iter()
                .filter(|item| {
                    let said = mentions(&item.body_mask);
                    library.iter().any(|helper| reaches(&site, &said, helper))
                })
                .map(|item| item.name)
                .collect::<Vec<_>>()
        })
        .collect();

    let mut marked: BTreeSet<String> = bodies
        .iter()
        .filter(|(_, body)| tree_wide_reads(body) > 0)
        .map(|(name, _)| name.clone())
        .chain(calling_a_library)
        .collect();

    loop {
        let grown: BTreeSet<String> = bodies
            .iter()
            .filter(|(name, body)| {
                !marked.contains(name) && marked.iter().any(|h| names_ident(body, h))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if grown.is_empty() {
            break marked;
        }
        marked.extend(grown);
    }
}

/// Test sources whose inputs reach past any glob list.
///
/// The prose is stripped first. A signature spelled in a comment is a
/// file EXPLAINING the input, not reading it, and registering such a
/// file would put a target with an ordinary glob for its inputs into the
/// workflow that runs on every push. Measured 2026-08-30:
/// `gate_selectors_do_not_leak.rs` names a workflow in its opening
/// comment, to say which caller exports the variables it holds shut, and
/// opens nothing under that directory — see `common::rust_source`.
///
/// A call into `common` counts as the read it performs. The shared module
/// exists so that suites asking the same question stop writing the same
/// reader, and `workflow_texts` is that reader for the workflow directory:
/// a suite that took it up would drop its own `read_dir` and disappear
/// from a detector that reads call sites only. That direction is the quiet
/// one — the registry would then call a needed entry `stale` and invite
/// somebody to delete it — so the helpers are derived rather than listed.
///
/// A call into a linked library counts the same way, by the names that
/// library's modules give its readers (`library_helpers`). A test that runs
/// the `sce-codegen` binary reaches library code through its arguments
/// instead, which no name in its source shows: see `library_helpers` for
/// that limit and what was checked against it.
fn inputs_outgrow_a_filter(src: &str, reach: &Reach<'_>) -> bool {
    let code = code_only(src);
    tree_wide_reads(&code) > 0
        || reach.shared.iter().any(|h| names_ident(&code, h))
        || reaches_a_library_reader(src, reach.library)
}

/// Every name a test can reach a read past a filter through.
struct Reach<'a> {
    /// The shared module's helpers, by bare name: that module is compiled
    /// into the test, so its names are the test's own.
    shared: BTreeSet<String>,
    /// The linked libraries' readers, by the names their modules give them.
    library: &'a BTreeSet<LibraryFn>,
}

/// Where a test-side source sits: no module of a library, so its `crate`,
/// `self` and `super` resolve to none, and no file of one, so no bare name
/// it spells is a library's.
fn test_site(name: &str, mask: &str) -> Site {
    Site {
        file: format!("test {name}"),
        module: None,
        uses: use_entries(mask),
    }
}

/// Whether a test-side source calls any of `library` by a name it can be
/// called by from there.
fn reaches_a_library_reader(src: &str, library: &BTreeSet<LibraryFn>) -> bool {
    if library.is_empty() {
        return false;
    }
    let mask = code_mask(src);
    let site = test_site("", &mask);
    let said = mentions(&mask);
    library.iter().any(|helper| reaches(&site, &said, helper))
}

/// Every file of integration tests of the generator and of the repository, by
/// its name, with its source.
///
/// The name is all this registry says of a test, so two files of one name are
/// refused: running one would read as running the other.
fn integration_test_sources() -> Vec<(String, String)> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for path in test_sources(&repo_root()) {
        let stem = path
            .file_stem()
            .expect("a .rs file has a stem")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("read {}: {}", path.display(), err));
        assert!(
            out.insert(stem.clone(), text).is_none(),
            "two files of integration tests are named {stem}, so the name says nothing of which \
             of them a lane runs"
        );
    }
    assert!(
        out.len() > 20,
        "found only {} integration test source(s) — enumeration is broken",
        out.len()
    );
    out.into_iter().collect()
}

/// The workflows that run `gate` by name and filter no paths.
fn unfiltered_carriers(gate: &str) -> Vec<String> {
    workflows()
        .into_iter()
        .filter(|(name, text)| {
            runs_by_name(text, gate) && !declares_path_filter(&on_block(name, text))
        })
        .map(|(name, _)| name)
        .collect()
}

/// The quoted patterns under a `paths-ignore:` key, in written order.
fn ignore_patterns(on: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in on.lines() {
        let trimmed = line.trim();
        if trimmed == "paths-ignore:" {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        let Some(item) = trimmed.strip_prefix("- ") else {
            break; // the list ended
        };
        out.push(item.trim().trim_matches('\'').trim_matches('"').to_string());
    }
    out
}

/// Whether GitHub's filter `pattern` matches `path`.
///
/// ⚠ It understands four shapes and **panics on a fifth**, which is the
/// point rather than a limitation. A matcher that quietly answered `false`
/// for a pattern it could not read would report every unknown shape as
/// "does not cover the workflow", turning this case green exactly when a
/// new pattern arrives — the shape of failure where an absent answer reads
/// as a passing one. Teaching it a new shape is a deliberate edit.
///
/// GitHub's semantics for the two wildcards: `*` does not cross `/`, `**`
/// does.
fn github_glob_matches(workflow: &str, pattern: &str, path: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix("/**") {
        return path.starts_with(&format!("{prefix}/"));
    }
    if let Some(suffix) = pattern.strip_prefix("**/*") {
        return path.ends_with(suffix);
    }
    if let Some(suffix) = pattern.strip_prefix('*') {
        // `*` does not cross `/`, so this can only match a bare file name.
        return !path.contains('/') && path.ends_with(suffix);
    }
    if !pattern.contains('*') {
        return path == pattern;
    }
    panic!(
        "{workflow}: paths-ignore pattern {pattern:?} uses a glob shape this \
         case does not understand. Teach `github_glob_matches` the shape — \
         do not let it answer `false`, which would report the workflow as \
         reachable without having checked."
    );
}

/// A push that EDITS a workflow is a push that runs it.
///
/// Three ways to satisfy it, and a workflow needs one: declare no path
/// filter, so every push reaches it; name its own path in an allow-list
/// (`paths:`); or, in a deny-list (`paths-ignore:`), not be covered by it.
/// A workflow that fails all three is edited without being run, so its next
/// verdict is the first push that happens to touch something else — and the
/// edit that broke it is not the one that reports.
///
/// ⚠ The two filter kinds take OPPOSITE evidence, and conflating them is
/// how this case first read `cpp-suite.yml` as broken when it is fine: it
/// declares `paths-ignore`, where naming yourself is what would exclude
/// you. `declares_path_filter` deliberately collapses the two — for its own
/// question, "does this narrow at all", they are the same — so this case
/// asks which kind separately rather than reusing that answer.
///
/// # Why this exists now
///
/// `gate_registry.py`'s self-test says it in a comment, as settled fact:
/// *"Every other workflow classifies its own edits by naming itself in its
/// `paths:`. The unfiltered one has no such list to name itself in"* — and
/// the `unfiltered-workflow-self` case rests on it, since a workflow that
/// named itself would be classified and would not force the full run.
///
/// Nothing checked it. Measured 2026-09-14 the comment is true — 19
/// filtered workflows all name their own path, 7 declare no filter, zero
/// exceptions — but it is a fact about 26 files, not a structural property,
/// so a 27th could falsify it in silence and take that self-test's premise
/// with it. A filtered workflow omitting its own path is also the plain
/// defect underneath: it is edited without being run, so the push that
/// broke it is not the push that reports.
#[test]
fn a_push_that_edits_a_workflow_is_a_push_that_runs_it() {
    let mut unreached: Vec<String> = Vec::new();
    let all = workflows();
    let mut examined = 0usize;
    for (name, text) in &all {
        let on = on_block(name, text);
        if !declares_path_filter(&on) {
            continue; // every push reaches it
        }
        examined += 1;
        let own = format!(".github/workflows/{name}");
        if on.lines().map(str::trim).any(|l| l == "paths-ignore:") {
            // Deny-list: the edit runs it unless a pattern covers the file.
            if let Some(pattern) = ignore_patterns(&on)
                .into_iter()
                .find(|p| github_glob_matches(name, p, &own))
            {
                unreached.push(format!(
                    "  {name}: paths-ignore pattern {pattern:?} covers the \
                     workflow's own path"
                ));
            }
        } else {
            // Allow-list: matched against the `on:` block alone rather than
            // the whole document, so a mention in a job step or a trailing
            // comment cannot satisfy it.
            if !on.contains(name.as_str()) {
                unreached.push(format!(
                    "  {name}: paths: list does not name the workflow itself"
                ));
            }
        }
    }
    assert!(
        examined >= 15,
        "only {examined} filtered workflow(s) examined; if the enumeration \
         or the filter detection breaks, this case passes by looking at \
         nothing"
    );
    assert!(
        unreached.is_empty(),
        "workflow(s) an edit does not run:\n{}\n\n\
         Add the workflow's own path to its `paths:` list, or drop the \
         filter. Until then the edit that breaks one of these lanes is not \
         the push that reports it, and `gate_registry.py`'s \
         `unfiltered-workflow-self` case rests on a premise the tree no \
         longer satisfies.",
        unreached.join("\n"),
    );
    assert!(
        all.len() >= 20,
        "only {} workflow(s) examined; a shrunken enumeration passes this \
         for the wrong reason",
        all.len(),
    );
}

#[test]
fn every_unfilterable_gate_runs_in_a_workflow_without_a_path_filter() {
    let mut unbacked = Vec::new();
    for gate in UNFILTERABLE_GATES {
        if unfiltered_carriers(gate).is_empty() {
            let filtered: Vec<String> = workflows()
                .into_iter()
                .filter(|(_, text)| runs_by_name(text, gate))
                .map(|(name, _)| name)
                .collect();
            unbacked.push(format!(
                "  {gate}: no unfiltered workflow runs it by name (workflows naming it: {})",
                if filtered.is_empty() {
                    "none".to_string()
                } else {
                    filtered.join(", ")
                }
            ));
        }
    }

    assert!(
        unbacked.is_empty(),
        "gate(s) whose inputs span the tree are triggered by a narrower filter, \
         so a change outside it is judged by the gate but never starts CI:\n{}\n\
         Fix by moving the file to a group a workflow with no `paths:` key \
         runs (`tree_wide` and its neighbours in sce-build/tests/groups, \
         .github/workflows/tree-hygiene.yml), not by widening a filter — \
         no glob list is both correct and narrower than the tree.",
        unbacked.join("\n")
    );
}

#[test]
fn the_pre_push_hook_runs_every_unfilterable_gate() {
    // Half one: the gate registry maps the carrying workflow, which is
    // how the selector derives "run this stage always" — an unfiltered
    // workflow yields the catch-all trigger. A gate names its workflows in
    // its own entry, a file per gate beside the registry, so the registry
    // and every entry are read together.
    let selector_path = repo_root().join("tools/git-hooks/gate_registry.py");
    let entries_dir = repo_root().join("tools/git-hooks/gates");
    let mut selector = fs::read_to_string(&selector_path)
        .unwrap_or_else(|e| panic!("read {}: {}", selector_path.display(), e));
    let mut entries: Vec<PathBuf> = fs::read_dir(&entries_dir)
        .unwrap_or_else(|e| panic!("read {}: {}", entries_dir.display(), e))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "py"))
        .collect();
    assert!(
        !entries.is_empty(),
        "no gate entries under {} — this half would read the registry alone",
        entries_dir.display()
    );
    entries.sort();
    for path in entries {
        selector.push('\n');
        selector.push_str(
            &fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e)),
        );
    }

    let mut carriers: BTreeSet<String> = BTreeSet::new();
    for gate in UNFILTERABLE_GATES {
        carriers.extend(unfiltered_carriers(gate));
    }
    assert!(
        !carriers.is_empty(),
        "no unfiltered workflow carries any registered gate — \
         the companion test explains this failure in full"
    );

    let unmapped: Vec<&String> = carriers.iter().filter(|w| !selector.contains(*w)).collect();
    assert!(
        unmapped.is_empty(),
        "workflow(s) carrying a tree-wide gate are absent from the pre-push \
         gate registry, so the hook skips a gate CI runs on every push: {:?}\n\
         Add a gate (an entry in {}) mapping the workflow; its missing \
         `paths:` filter makes the stage unconditional, which is the intent.",
        unmapped,
        entries_dir.display()
    );

    // Half two: a registered gate that runs nothing is a table entry, not a
    // gate. Selecting a gate and executing the target are separate edits, so
    // check that some gate script names each target too. The body to read is
    // `scripts/gates/`, not the hook: the hook now only decides which gates a
    // change needs, and the commands live one per file there.
    let gates_dir = repo_root().join("scripts/gates");
    let mut gate_bodies = String::new();
    let mut scripts: Vec<PathBuf> = fs::read_dir(&gates_dir)
        .unwrap_or_else(|e| panic!("read {}: {}", gates_dir.display(), e))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sh"))
        .collect();
    assert!(
        !scripts.is_empty(),
        "no gate scripts under {} — this half would pass by reading nothing",
        gates_dir.display()
    );
    scripts.sort();
    for path in scripts {
        gate_bodies.push('\n');
        gate_bodies.push_str(
            &fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e)),
        );
    }

    let unrun: Vec<&&str> = UNFILTERABLE_GATES
        .iter()
        .filter(|gate| !runs_by_name(&gate_bodies, gate))
        .collect();
    assert!(
        unrun.is_empty(),
        "a tree-wide gate is registered but no gate script runs \
         target(s) {:?}, so the gate holds locally only by way of the full \
         workspace sweep — the coupling this arrangement exists to break.\n\
         Name each target in {}/tree-hygiene.sh.",
        unrun,
        gates_dir.display()
    );
}

#[test]
fn the_registry_lists_every_gate_whose_inputs_outgrow_a_filter() {
    let readers = &library().helpers;
    let reach = Reach {
        shared: tree_wide_helpers(&shared_module_sources(), readers),
        library: readers,
    };
    let detected: BTreeSet<String> = integration_test_sources()
        .into_iter()
        .filter(|(_, src)| inputs_outgrow_a_filter(src, &reach))
        .map(|(stem, _)| stem)
        .collect();
    let registered: BTreeSet<String> = UNFILTERABLE_GATES.iter().map(|s| s.to_string()).collect();

    let unregistered: Vec<&String> = detected.difference(&registered).collect();
    assert!(
        unregistered.is_empty(),
        "test(s) read inputs no `paths:` filter can enumerate but are not \
         registered in UNFILTERABLE_GATES: {unregistered:?}\n\
         Register each one, then run it by name from the unfiltered \
         workflow — otherwise it judges changes that never start CI."
    );

    let stale: Vec<&String> = registered.difference(&detected).collect();
    assert!(
        stale.is_empty(),
        "UNFILTERABLE_GATES names test(s) that no longer read tree-wide \
         inputs: {stale:?}\n\
         Drop the entry so the unfiltered workflow stops carrying a target \
         that a normal path filter would now cover."
    );
}

/// Sources the detector has to read the way a compiler would.
///
/// Written out rather than drawn from the tree, because a fixture taken
/// from today's files measures today's files and the reading this gate
/// gets wrong is the one that arrives tomorrow. The first row is the
/// reading that turned the registry test red on 2026-08-30: a workflow
/// named in a comment by a file that opens nothing under it.
///
/// Both directions are here on purpose. Stripping too little registers a
/// gate whose inputs an ordinary `paths:` filter covers, which grows the
/// workflow that runs on every push; stripping too much drops a gate that
/// genuinely sweeps the tree, which is the failure the registry exists to
/// prevent.
///
/// The first two positive rows hold the floor: the marker in plain code,
/// which a stripper that deleted everything would lose. EVERY POSITIVE ROW
/// AFTER THEM puts a `//` where mis-reading the literal under test turns it
/// into a live comment that then eats the marker. Without that the row
/// would answer `true` however the literal was parsed — literals are
/// copied through verbatim, so only an activated comment can change the
/// answer — and a row that cannot fail is a row claiming coverage it does
/// not have.
#[test]
fn the_detector_reads_the_code_and_not_the_prose() {
    let cases: &[(&str, bool, &str)] = &[
        (
            "// the round job in .github/workflows/mutation-rounds.yml sets it\n\
             fn f() {}\n",
            false,
            "a whole-line comment naming a workflow",
        ),
        (
            "fn f() {} // reads .github/workflows for the list\n",
            false,
            "a comment trailing a line of code",
        ),
        (
            "/* it used to /* even here */ walk .github/workflows/ once,\n   \
             and it does not any more */\nfn f() {}\n",
            false,
            "a block comment whose marker sits past a nested one",
        ),
        (
            "//! it also runs `git ls-files` in the shell script\nfn f() {}\n",
            false,
            "an inner doc comment naming the enumeration",
        ),
        (
            "fn f() { read_dir(root.join(\".github/workflows\")).unwrap(); }\n",
            true,
            "the directory opened in code",
        ),
        (
            "fn f() { Command::new(\"git\").arg(\"ls-files\").output(); }\n",
            true,
            "the tracked-file enumeration in code",
        ),
        (
            "fn f(p: &'a str) {}\n// it once walked .github/workflows and no \
             longer does\n",
            false,
            "a lifetime must not swallow the prose after it",
        ),
        (
            "fn f() { let s = r#\"a \" b\"#; let t = \"u // v\"; \
             open(\".github/workflows\"); }\n",
            true,
            "a raw string's lone quote does not shift what follows it",
        ),
        (
            "fn f() { let s = \"https://example.invalid\"; open(\".github/workflows\"); }\n",
            true,
            "a `//` inside a string does not open a comment",
        ),
        (
            "fn f() { let q = '\"'; let t = \"u // v\"; \
             open(\".github/workflows\"); }\n",
            true,
            "a quote inside a character literal does not open a string",
        ),
        (
            "fn f() { let s = \"a \\\" // still data\"; open(\".github/workflows\"); }\n",
            true,
            "an escaped quote does not close the string it sits in",
        ),
    ];

    // The same two markers carry both verdicts, so a stripper that removes
    // everything and one that removes nothing each fail this table —
    // neither direction passes by accident.
    let yes = cases.iter().filter(|(_, expected, _)| *expected).count();
    let no = cases.len() - yes;
    assert!(
        yes >= 4 && no >= 4,
        "the table has {yes} positive and {no} negative row(s); it stops \
         measuring one direction as soon as either side empties"
    );

    // No helpers: every row here is about what the file itself spells, and
    // handing the detector a set would let a row pass on the other arm.
    let no_library = BTreeSet::new();
    let none = Reach {
        shared: BTreeSet::new(),
        library: &no_library,
    };
    for (src, expected, what) in cases {
        assert_eq!(
            inputs_outgrow_a_filter(src, &none),
            *expected,
            "{what}: the detector answered {} for:\n{src}",
            !expected
        );
    }
}

/// The shared module, written out, so the hop through it can be measured.
///
/// Every part of the answer is a deliberate row. `texts` reads the
/// directory; `every_text` only calls `texts`, which is the wrapper shape
/// the closure exists for; `one_script` opens ONE named file, which a
/// `paths:` filter enumerates perfectly well and which must therefore not
/// be picked up. `outer` holds a nested `fn` that reads, so a walk that
/// captured both would report `inner` — a name no test can call — and
/// would count that one read twice.
///
/// The literal in `texts` carries an unbalanced `{` and the word `fn`.
/// Neither is code, and a walk that read the source instead of the mask
/// runs `texts` to the end of the fixture and says so.
fn shared_module_fixture() -> Vec<(String, String)> {
    // Assembled here for the reason `tree_wide_reads` assembles it: spelled
    // out, this file would carry a signature it does not use.
    let enumeration = concat!("ls-", "files");
    let source = format!(
        "pub fn texts(root: &Path) -> Vec<String> {{\n\
         \x20   let hint = \"{{ fn not_a_function() \";\n\
         \x20   read_dir(root.join(\".github/workflows\")).map(|_| hint.into()).collect()\n\
         }}\n\
         pub fn every_text() -> Vec<String> {{\n\
         \x20   texts(&repo_root())\n\
         }}\n\
         pub fn one_script() -> String {{\n\
         \x20   read_to_string(repo_root().join(\"scripts/gates/mutation-rounds.sh\"))\n\
         }}\n\
         pub fn outer() -> usize {{\n\
         \x20   fn inner() -> usize {{\n\
         \x20       Command::new(\"git\").arg(\"{enumeration}\").status();\n\
         \x20       0\n\
         \x20   }}\n\
         \x20   inner()\n\
         }}\n"
    );
    vec![("workflow".to_string(), source)]
}

/// A read reached through the shared module is still that test's input.
///
/// Registered but not repaid on 2026-09-02, when the declaration round
/// noticed that the detector reads a test's own source and nothing else.
/// The three suites that pull `common::workflow` in each spell a read of
/// their own as well, so the hop changes no verdict on today's tree —
/// which is precisely why it is measured here against a written-out module
/// rather than against the one on disk. A gate whose subject does not
/// exist yet is a gate that measures nothing, and the arrival it is for is
/// a suite that drops its own `read_dir` in favour of the shared reader.
#[test]
fn a_read_reached_through_the_shared_module_is_still_a_read() {
    let no_library = BTreeSet::new();
    let helpers = tree_wide_helpers(&shared_module_fixture(), &no_library);
    let expected: BTreeSet<String> = ["every_text", "outer", "texts"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        helpers, expected,
        "the helpers whose reading outgrows a filter were derived as {helpers:?}"
    );

    let cases: &[(&str, bool, &str)] = &[
        (
            "mod common;\nuse common::workflow::texts;\nfn t() { texts(&p); }\n",
            true,
            "a suite that reads the directory only through the shared reader",
        ),
        (
            "fn t() { for w in every_text() { check(w); } }\n",
            true,
            "a suite that calls the wrapper rather than the reader",
        ),
        (
            "fn t() { assert!(one_script().contains(\"SCE_\")); }\n",
            false,
            "a helper that opens one named file is not a tree-wide read",
        ),
        (
            "// it used to call every_text and walk them all\nfn t() {}\n",
            false,
            "a helper named in prose is a file explaining the read",
        ),
        (
            "fn t() { every_texts_of(&lane); }\n",
            false,
            "a longer identifier that merely contains a helper's name",
        ),
    ];

    let yes = cases.iter().filter(|(_, expected, _)| *expected).count();
    let no = cases.len() - yes;
    assert!(
        yes >= 2 && no >= 3,
        "the table has {yes} positive and {no} negative row(s); it stops \
         measuring one direction as soon as either side empties"
    );

    let reach = Reach {
        shared: helpers,
        library: &no_library,
    };
    for (src, expected, what) in cases {
        assert_eq!(
            inputs_outgrow_a_filter(src, &reach),
            *expected,
            "{what}: the detector answered {} for:\n{src}",
            !expected
        );
    }
}

/// Every tree-wide read in the shared module belongs to a helper by name.
///
/// The closure above can only mark what the walk attributed to a name. A
/// read sitting in a `const`, in a macro body, or past a brace the walk
/// mis-counted is unattributed — not exempt — so this counts occurrences
/// on both sides and refuses any difference. Equality rather than a floor:
/// a count that came out too HIGH means one read was attributed twice, and
/// the name it was attributed to may be one no caller can reach.
#[test]
fn every_tree_wide_read_in_the_shared_module_sits_inside_a_helper() {
    for (name, text) in shared_module_sources() {
        let (whole, attributed) = attribution(&text);
        assert_eq!(
            whole, attributed,
            "{name} spells {whole} read(s) past a filter and the walk \
             attributed {attributed} of them to a named helper; a read no name \
             carries cannot be followed to the suite that performs it"
        );
    }
}

/// A module a `#[path]` places is read from the file the attribute names, and
/// is not looked for by the default rule. Turns red where the walk passes the
/// attribute by (`shared_module_sources`), or takes its module for one beside
/// the declaring file (`declared_submodules`).
#[test]
fn a_module_placed_by_path_is_read_from_the_file_it_names() {
    let tree = tempfile::tempdir().expect("a directory");
    let here = tree.path().join("tests");
    fs::create_dir_all(&here).expect("a directory");
    fs::write(tree.path().join("shared.rs"), "").expect("write the placed module");
    let declaring = here.join("target.rs");
    let text = "mod beside;\n#[allow(dead_code)]\n#[path = \"../shared.rs\"]\nmod placed;\n\
                // #[path = \"gone.rs\"]\n";
    assert_eq!(declared_submodules(&declaring, text), ["beside"]);
    let by_path = path_declarations(&declaring, text);
    assert_eq!(by_path, [("placed".to_string(), here.join("../shared.rs"))]);

    let read = shared_module_sources();
    let placed = "sce-build/src/language.rs";
    assert!(
        read.iter().any(|(name, _)| name == placed),
        "{placed} is placed by a test and was not read"
    );
}

/// The directory of every crate an integration target here can call into.
///
/// This crate's own, each in-repository crate its manifest depends on by path,
/// and each one that a crate of the generator among those does: this crate
/// offers every crate of the generator whole (docs/adr/0245), so a target
/// calls into what that crate links as it calls into what this one does.
/// Derived from the manifests rather than listed, because one more such
/// dependency is exactly the arrival a list written today cannot name.
fn linked_crates() -> BTreeSet<PathBuf> {
    let own = canonical(Path::new(env!("CARGO_MANIFEST_DIR")));
    let mut crates = BTreeSet::from([own.clone()]);
    let mut pending = vec![own.clone()];
    while let Some(package) = pending.pop() {
        for linked in crates_bound_by(&package) {
            let linked = canonical(&linked);
            if crates.insert(linked.clone()) && linked.starts_with(&own) {
                pending.push(linked);
            }
        }
    }
    crates
}

/// The directory of each in-repository crate the manifest of `package` depends
/// on by path, in whichever of its tables of dependencies. A crate may bind
/// none: the one that finds the tools stands below the rest of the generator.
fn crates_bound_by(package: &Path) -> Vec<PathBuf> {
    let manifest_path = package.join("Cargo.toml");
    let manifest: toml::Table = fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("read {}: {}", manifest_path.display(), e))
        .parse()
        .unwrap_or_else(|e| panic!("{} is no TOML: {}", manifest_path.display(), e));

    let of_a_platform = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|platforms| platforms.values().filter_map(toml::Value::as_table));
    let mut crates = Vec::new();
    for of in std::iter::once(&manifest).chain(of_a_platform) {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let bound = of.get(kind).and_then(toml::Value::as_table);
            for (name, entry) in bound.into_iter().flatten() {
                let Some(raw) = entry.get("path").and_then(toml::Value::as_str) else {
                    continue;
                };
                let crate_dir = package.join(raw);
                assert!(
                    crate_dir.join("Cargo.toml").is_file(),
                    "`{name}` binds path {raw:?}, which holds no Cargo.toml — the \
                     manifest is not being read the way cargo reads it"
                );
                crates.push(crate_dir);
            }
        }
    }
    crates
}

/// What a crate below this one is linked for: a dependency that only the
/// manifest of another crate of the generator binds is among the linked ones.
///
/// Red when the walk stops at this crate's own manifest, which since the core
/// was cut out binds none of what the core alone links.
#[test]
fn a_crate_only_the_generators_core_binds_is_linked_here() {
    let own = canonical(Path::new(env!("CARGO_MANIFEST_DIR")));
    let bound: BTreeSet<PathBuf> = crates_bound_by(&own)
        .iter()
        .map(|dir| canonical(dir))
        .collect();
    let below: Vec<PathBuf> = linked_crates()
        .into_iter()
        .filter(|dir| !dir.starts_with(&own) && !bound.contains(dir))
        .collect();
    assert!(
        below.iter().any(|dir| dir.ends_with("json-text")),
        "the JSON reader the generator's core links is no crate this suite is \
         read as linking: {below:?}"
    );
}

// ── Library functions, named the way the language names them ────────

/// What one stretch of masked code names, read once so that asking it about
/// a function is a lookup rather than another scan.
#[derive(Default)]
struct Mentions {
    /// Every identifier, wherever it stands.
    words: BTreeSet<String>,
    /// Each `a::b::name`, as its qualifier (`[a, b]`) and its last name.
    paths: Vec<(Vec<String>, String)>,
    /// Each `value.name(` and `value.name::<`: a method called by name.
    methods: BTreeSet<String>,
}

/// What `mask` names. A literal is blanked in the mask, so a function's name
/// spelled inside a string is not a call of it.
fn mentions(mask: &str) -> Mentions {
    let m: Vec<char> = mask.chars().collect();
    let mut said = Mentions::default();
    let mut i = 0usize;
    while i < m.len() {
        if !continues_ident(m[i]) {
            i += 1;
            continue;
        }
        let start = i;
        i = ident_end(&m, start);
        if m[start].is_numeric() {
            continue;
        }
        let word: String = m[start..i].iter().collect();
        let before = skip_whitespace_back(&m, start);
        if before >= 2 && m[before - 1] == ':' && m[before - 2] == ':' {
            let qualifier = qualifier_of(&m, before - 2);
            if !qualifier.is_empty() {
                said.paths.push((qualifier, word.clone()));
            }
        } else if before >= 1 && m[before - 1] == '.' && (before < 2 || m[before - 2] != '.') {
            let next = skip_whitespace(&m, i);
            if m.get(next) == Some(&'(') || m[next..].starts_with(&[':', ':']) {
                said.methods.insert(word.clone());
            }
        }
        said.words.insert(word);
    }
    said
}

/// The path segments written before the `::` at `colons`, nearest last.
///
/// A segment closed by `>` (`<T as Trait>::name`, `Vec::<u8>::new`) ends
/// the walk: the type inside the brackets is not read, and the `>` stands
/// for it, which no qualifier a file can bind matches.
fn qualifier_of(m: &[char], colons: usize) -> Vec<String> {
    let mut segments = Vec::new();
    let mut at = colons;
    loop {
        let end = skip_whitespace_back(m, at);
        if end > 0 && m[end - 1] == '>' {
            segments.push(">".to_string());
            break;
        }
        let mut start = end;
        while start > 0 && continues_ident(m[start - 1]) {
            start -= 1;
        }
        if start == end {
            break;
        }
        segments.push(m[start..end].iter().collect());
        let before = skip_whitespace_back(m, start);
        if before >= 2 && m[before - 1] == ':' && m[before - 2] == ':' {
            at = before - 2;
        } else {
            break;
        }
    }
    segments.reverse();
    segments
}

/// One name a `use` item binds.
struct UseEntry {
    /// The path it names, braces and `self` resolved away.
    path: Vec<String>,
    /// The name it binds in the file: the path's last segment, its `as`
    /// rename, or `*` for a glob, which binds every public name of `path`.
    bound: String,
}

/// Every name the `use` items of one source bind, read off its mask.
///
/// A `use` inside a function body binds only there; it is read as the
/// file's, which can only over-report.
fn use_entries(mask: &str) -> Vec<UseEntry> {
    let m: Vec<char> = mask.chars().collect();
    let mut entries = Vec::new();
    let mut i = 0usize;
    while i < m.len() {
        let Some(after_kw) = keyword_at(&m, i, "use") else {
            i += 1;
            continue;
        };
        let mut depth = 0usize;
        let mut end = after_kw;
        while end < m.len() {
            match m[end] {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                ';' if depth == 0 => break,
                _ => {}
            }
            end += 1;
        }
        let tree = m[after_kw..end]
            .iter()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        parse_use_tree(&tree, &[], &mut entries);
        i = end;
    }
    entries
}

/// Flatten one use tree, under `prefix`, into the names it binds.
fn parse_use_tree(tree: &str, prefix: &[String], entries: &mut Vec<UseEntry>) {
    let tree = tree.trim();
    if let Some(open) = tree.find('{') {
        let mut path = prefix.to_vec();
        path.extend(path_segments(tree[..open].trim_end().trim_end_matches(':')));
        let inner = tree[open + 1..].trim_end();
        let inner = inner.strip_suffix('}').unwrap_or(inner);
        for part in split_top_level(inner) {
            parse_use_tree(part, &path, entries);
        }
        return;
    }
    let (spelled, rename) = match tree.split_once(" as ") {
        Some((spelled, rename)) => (spelled, Some(rename.trim())),
        None => (tree, None),
    };
    let mut path = prefix.to_vec();
    path.extend(path_segments(spelled));
    let Some(last) = path.pop() else {
        return;
    };
    let bound = if last == "*" {
        last
    } else if last == "self" {
        let Some(module) = path.last() else {
            return;
        };
        rename.unwrap_or(module.as_str()).to_string()
    } else {
        let bound = rename.unwrap_or(last.as_str()).to_string();
        path.push(last);
        bound
    };
    entries.push(UseEntry { path, bound });
}

/// The items of a brace list, split at its own commas and not a nested one's.
fn split_top_level(list: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (at, c) in list.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&list[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&list[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// The segments of a path as written, a leading `::` dropped.
fn path_segments(path: &str) -> Vec<String> {
    path.split("::")
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .map(String::from)
        .collect()
}

/// Where a source sits, for resolving the paths it spells.
struct Site {
    /// The file: a bare name reaches only what this file declares.
    file: String,
    /// Its module path, crate name first. None on the test side, whose
    /// `crate`, `self` and `super` name no module of a library.
    module: Option<Vec<String>>,
    uses: Vec<UseEntry>,
}

/// A library function as a caller in another file has to name it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LibraryFn {
    file: String,
    /// Its module path, crate name first: `sce_build::formal::seams`.
    module: Vec<String>,
    /// The type, and the trait, of the `impl` or `trait` block holding it.
    owners: Vec<String>,
    name: String,
    /// Takes `self`.
    method: bool,
    /// Callable from outside its module.
    public: bool,
}

impl LibraryFn {
    /// `module::Owner::name`, the way a fully qualified call spells it.
    fn label(&self) -> String {
        let mut path = self.module.clone();
        path.extend(self.owners.first().cloned());
        path.push(self.name.clone());
        path.join("::")
    }
}

/// The module a path that starts `crate`, `self` or `super` names, from
/// the module `here`.
fn resolve_relative(path: &[String], here: Option<&[String]>) -> Option<Vec<String>> {
    let here = here?;
    let (first, rest) = path.split_first()?;
    let mut module = match first.as_str() {
        "crate" => vec![here.first()?.clone()],
        "self" => here.to_vec(),
        "super" => here[..here.len().saturating_sub(1)].to_vec(),
        _ => return None,
    };
    for segment in rest {
        match segment.as_str() {
            "super" => {
                module.pop();
            }
            "self" => {}
            _ => module.push(segment.clone()),
        }
    }
    (!module.is_empty()).then_some(module)
}

/// Whether `path`, spelled at `site`, names the module `module`.
///
/// A path from `crate`, `self` or `super` is resolved and compared whole.
/// Any other is compared by its last segment: an absolute path, a path
/// relative to the current module, and a path through a re-export of the
/// module under its own name all end in that segment, and comparing the
/// rest would need the re-exports this walk does not read.
fn refers_to(path: &[String], site: &Site, module: &[String]) -> bool {
    match path.first().map(String::as_str) {
        None => false,
        Some("crate" | "self" | "super") => resolve_relative(path, site.module.as_deref())
            .is_some_and(|resolved| resolved == module),
        Some(_) => path.last() == module.last(),
    }
}

/// The name `entry` binds `helper` to at `site`, if it imports it.
fn imported_as<'a>(entry: &'a UseEntry, site: &Site, helper: &'a LibraryFn) -> Option<&'a str> {
    if !helper.owners.is_empty() {
        // A function of an `impl` is reached through its type, not imported.
        return None;
    }
    if entry.bound == "*" {
        return refers_to(&entry.path, site, &helper.module).then_some(helper.name.as_str());
    }
    let (last, module) = entry.path.split_last()?;
    (*last == helper.name && !module.is_empty() && refers_to(module, site, &helper.module))
        .then_some(entry.bound.as_str())
}

/// The names `site` can qualify `helper` by. For a free function: its
/// module's last segment and every name the file binds that module to. For
/// one of an `impl` or a `trait`: its owners' names where the file sees
/// them, in the file that declares them or through a `use` of them.
fn qualifiers(site: &Site, helper: &LibraryFn) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if helper.owners.is_empty() {
        names.extend(helper.module.last().cloned());
        names.extend(
            site.uses
                .iter()
                .filter(|entry| entry.bound != "*" && refers_to(&entry.path, site, &helper.module))
                .map(|entry| entry.bound.clone()),
        );
        return names;
    }
    if site.file == helper.file {
        names.extend(helper.owners.iter().cloned());
        names.insert("Self".to_string());
    }
    for entry in &site.uses {
        if entry.bound == "*" {
            if refers_to(&entry.path, site, &helper.module) {
                names.extend(helper.owners.iter().cloned());
            }
            continue;
        }
        let Some((last, module)) = entry.path.split_last() else {
            continue;
        };
        if helper.owners.contains(last)
            && !module.is_empty()
            && refers_to(module, site, &helper.module)
        {
            names.insert(entry.bound.clone());
        }
    }
    names
}

/// Whether code at `site` that names `said` calls `helper`.
///
/// Four ways, and only these:
/// - in the file that declares it, by its bare name (a method on `self`
///   included);
/// - by a name a `use` item binds it to: its own, an `as` rename, a glob;
/// - by a path whose qualifier is one `qualifiers` gives, or a path from
///   `crate`, `self` or `super` that resolves to its module (or to its
///   module and its type);
/// - for a method, by `.name(` where the method is visible: public, or
///   called from its own module or one below it. The receiver's type is not
///   resolved, so every such call counts.
fn reaches(site: &Site, said: &Mentions, helper: &LibraryFn) -> bool {
    if site.file == helper.file && said.words.contains(&helper.name) {
        return true;
    }
    if site
        .uses
        .iter()
        .filter_map(|entry| imported_as(entry, site, helper))
        .any(|bound| said.words.contains(bound))
    {
        return true;
    }
    if helper.method
        && said.methods.contains(&helper.name)
        && (helper.public
            || site
                .module
                .as_deref()
                .is_some_and(|here| here.starts_with(&helper.module)))
    {
        return true;
    }
    let paths: Vec<&Vec<String>> = said
        .paths
        .iter()
        .filter(|(_, name)| *name == helper.name)
        .map(|(qualifier, _)| qualifier)
        .collect();
    if paths.is_empty() {
        return false;
    }
    let names = qualifiers(site, helper);
    let modules = qualifiers(
        site,
        &LibraryFn {
            owners: Vec::new(),
            ..helper.clone()
        },
    );
    paths.into_iter().any(|qualifier| {
        let Some((last, before)) = qualifier.split_last() else {
            return false;
        };
        if matches!(qualifier[0].as_str(), "crate" | "self" | "super") {
            return resolve_relative(qualifier, site.module.as_deref()).is_some_and(|resolved| {
                if helper.owners.is_empty() {
                    resolved == helper.module
                } else {
                    resolved.split_last().is_some_and(|(owner, module)| {
                        helper.owners.contains(owner) && module == helper.module.as_slice()
                    })
                }
            });
        }
        names.contains(last)
            || (helper.owners.contains(last)
                && before.last().is_some_and(|module| modules.contains(module)))
    })
}

/// One source of a linked library, with the module path the compiler gives it.
struct LibrarySource {
    file: String,
    module: Vec<String>,
    text: String,
}

/// One function of a linked library, as the derivation below reads it.
struct LibraryItem {
    /// Index of the source it sits in.
    site: usize,
    helper: LibraryFn,
    /// The reads past a filter its own body spells.
    reads: usize,
    said: Mentions,
}

/// The functions of the linked libraries whose reading outgrows a filter,
/// each keyed by the module path the language names it by.
///
/// Seeded by the signature and closed over calls, as the shared module's
/// helpers are, with one difference that decides the answer: a bare name
/// does not cross a file. Inside a file a bare name is the file's own
/// function, or a method on `self`, so it is followed there. Outside it
/// the same word is, in a library, almost always somebody else's: closed
/// over bare names across `sce-build/src`, the two readers `formal::seams`
/// then held marked about 13,500 functions (measured 2026-12-03), because `list`, `parse`, `declared` and `check` are names every
/// module has, and nearly every integration target would then be
/// registered as reading the whole tree. So another file reaches a
/// function only the way the compiler lets it (`reaches`): through a path
/// qualified by its module or its type, through a name a `use` binds to
/// it, or, for a method, through `.name(` where the method is visible. A
/// `use` in a library file is itself a name for the function in that
/// file's module, so a re-export is followed to the path it publishes.
///
/// What this cannot follow, stated so its silence is not read as an
/// answer:
/// - a test that runs the `sce-codegen` binary reaches library code
///   through its arguments, not by a name. `cli::main` dispatches on the
///   command line, so `formal seams` reaches `seams::list` and
///   `seams::check` with no name of either in the test's source, and the
///   test never names `cli::main` either. `formal seams` outgrows no
///   filter: it reads the files its units name and enumerates none by Git
///   (docs/adr/0238, D3), those files are globs of the lanes that run it, and
///   `the_seams_lane_is_started_by_every_file_a_judgement_reads` holds the
///   judge's own lane to them. A test that runs a judge that does enumerate
///   this tree (`formal allowlist`) has to be registered by hand;
/// - a trait method the language calls without its name: an operator, a
///   `for` loop, a `Drop`, a derive's expansion, `<T as Trait>::f`;
/// - a module re-exported under another name, and a `#[path]` written
///   inside an inline module.
fn library_helpers(sources: &[LibrarySource]) -> BTreeSet<LibraryFn> {
    let mut sites: Vec<Site> = Vec::new();
    let mut items: Vec<LibraryItem> = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let mask = code_mask(&source.text);
        for item in fn_items(&code_only(&source.text), &mask) {
            let mut module = source.module.clone();
            module.extend(item.inline);
            let helper = LibraryFn {
                file: source.file.clone(),
                module,
                owners: item.owners,
                name: item.name,
                method: item.method,
                public: item.public,
            };
            items.push(LibraryItem {
                site: index,
                reads: tree_wide_reads(&item.body),
                said: mentions(&item.body_mask),
                helper,
            });
        }
        sites.push(Site {
            file: source.file.clone(),
            module: Some(source.module.clone()),
            uses: use_entries(&mask),
        });
    }

    let mut marked: BTreeSet<LibraryFn> = BTreeSet::new();
    let mut queue: Vec<LibraryFn> = Vec::new();
    for item in &items {
        if item.reads > 0 && marked.insert(item.helper.clone()) {
            queue.push(item.helper.clone());
        }
    }
    while let Some(reader) = queue.pop() {
        let mut found: Vec<LibraryFn> = items
            .iter()
            .filter(|item| {
                !marked.contains(&item.helper) && reaches(&sites[item.site], &item.said, &reader)
            })
            .map(|item| item.helper.clone())
            .collect();
        for site in &sites {
            for entry in &site.uses {
                if let Some(bound) = imported_as(entry, site, &reader) {
                    found.push(LibraryFn {
                        file: site.file.clone(),
                        module: site.module.clone().unwrap_or_default(),
                        owners: Vec::new(),
                        name: bound.to_string(),
                        method: false,
                        public: true,
                    });
                }
            }
        }
        for helper in found {
            if marked.insert(helper.clone()) {
                queue.push(helper);
            }
        }
    }
    marked
}

/// The name a crate's library is linked by: its `[lib] name`, or its
/// package name with `-` read as `_`, as cargo derives it.
fn library_name(crate_dir: &Path) -> String {
    let manifest_path = crate_dir.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("read {}: {}", manifest_path.display(), e));
    let mut section = "";
    let mut package = None;
    let mut lib = None;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            section = t;
            continue;
        }
        let Some(value) = t
            .strip_prefix("name")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='))
            .map(|rest| rest.trim().trim_matches('"'))
        else {
            continue;
        };
        match section {
            "[package]" => package = package.or(Some(value)),
            "[lib]" => lib = lib.or(Some(value)),
            _ => {}
        }
    }
    lib.or(package)
        .unwrap_or_else(|| panic!("{} names no package", manifest_path.display()))
        .replace('-', "_")
}

/// The name a caller here names what the crate at `crate_dir` holds by: this
/// library's for each crate of the generator, which it offers whole under its
/// own name (`pub use sce_gen_emit::*`, docs/adr/0245), and the crate's own for
/// any other. Keyed by the core's name, a reader of the core would be named by
/// no path the facade writes from `crate`, and lost with every function there
/// that calls it.
fn offered_as(crate_dir: &Path) -> String {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    if canonical(crate_dir).starts_with(canonical(own)) {
        library_name(own)
    } else {
        library_name(crate_dir)
    }
}

/// The module path of the file at `relative` under a crate's `src`, by the
/// default rule: `formal/seams.rs` is `formal::seams`, a `mod.rs` is its
/// directory, `lib.rs` and `main.rs` are the crate, and `bin/NAME.rs` (or
/// `bin/NAME/main.rs`) is a crate of its own named `NAME`.
fn module_of(relative: &Path, krate: &str) -> Vec<String> {
    let mut parts: Vec<String> = relative
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let file = parts
        .pop()
        .unwrap_or_else(|| panic!("{} names no file", relative.display()));
    let stem = file.strip_suffix(".rs").unwrap_or(&file).to_string();
    let is_bin = parts.first().is_some_and(|part| part == "bin");
    let depth = parts.len() - usize::from(is_bin);
    let crate_root = match (is_bin, depth) {
        (false, 0) => stem == "lib" || stem == "main",
        (true, 1) => stem == "main",
        _ => false,
    };
    let mut module = if is_bin {
        Vec::new()
    } else {
        vec![krate.to_string()]
    };
    module.extend(parts.into_iter().skip(usize::from(is_bin)));
    if stem != "mod" && !crate_root {
        module.push(stem);
    }
    module
}

/// The modules a source places by `#[path]`: each declared name, and the
/// file it names, from the directory that holds the declaring file (the
/// rule for an attribute outside an inline module).
fn path_declarations(path: &Path, text: &str) -> Vec<(String, PathBuf)> {
    let c: Vec<char> = code_only(text).chars().collect();
    let m: Vec<char> = code_mask(text).chars().collect();
    let marker: Vec<char> = "#[path".chars().collect();
    let dir = path
        .parent()
        .unwrap_or_else(|| panic!("{} has no parent directory", path.display()));
    (0..m.len())
        .filter(|at| m[*at..].starts_with(&marker))
        .map(|at| {
            let literal: String = c[at..]
                .iter()
                .skip_while(|ch| **ch != '"')
                .skip(1)
                .take_while(|ch| **ch != '"')
                .collect();
            let name = (at..m.len())
                .find_map(|k| keyword_at(&m, k, "mod"))
                .map(|after| {
                    let start = skip_whitespace(&m, after);
                    m[start..ident_end(&m, start)].iter().collect::<String>()
                })
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    panic!(
                        "{}: a `#[path]` is followed by no `mod NAME`, so the module it \
                         places has no name this walk can key it by",
                        path.display()
                    )
                });
            let target = dir.join(&literal);
            assert!(
                target.is_file(),
                "{}: `#[path = {literal:?}]` names {}, which is no file; the walk \
                 resolves an attribute from the declaring file's directory, so \
                 the module it places would go unread",
                path.display(),
                target.display()
            );
            (name, target)
        })
        .collect()
}

/// A path as the file system names it, so two spellings of one file agree.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize()
        .unwrap_or_else(|e| panic!("canonicalize {}: {}", path.display(), e))
}

/// Every source of every crate this suite links, with the module path a caller
/// here names it by.
///
/// The module path is read off the file path (`module_of`), except where a
/// `#[path]` attribute places a file: there it is the declaring module's
/// path and the declared name. A file placed outside the crate's source root (a
/// specification beside the crate, a generated tree) is read as well, with
/// every module it declares in turn. Without that, a read in such a file
/// would be keyed by a name no caller spells, or not read at all.
fn library_sources() -> Vec<LibrarySource> {
    let mut out: Vec<LibrarySource> = Vec::new();
    for crate_dir in &linked_crates() {
        let krate = offered_as(crate_dir);
        let root = source_root(crate_dir);
        let files = rust_files_under(&root);
        // Every arm carries its own floor: a root that yields nothing has
        // stopped contributing to the sweep, and the sweep as a whole would
        // still look busy on the strength of the others.
        assert!(
            !files.is_empty(),
            "no Rust source under {}; that crate is linked and unexamined",
            root.display()
        );
        let mut by_rule: Vec<(PathBuf, String, Vec<String>)> = Vec::new();
        for path in files {
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
            let relative = path
                .strip_prefix(&root)
                .unwrap_or_else(|_| panic!("{} is not under {}", path.display(), root.display()));
            let module = module_of(relative, &krate);
            by_rule.push((path, text, module));
        }
        let mut placed: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        for (path, text, module) in by_rule
            .iter()
            .filter(|(_, text, _)| text.contains("#[path"))
        {
            for (name, target) in path_declarations(path, text) {
                let mut placed_module = module.clone();
                placed_module.push(name);
                placed.insert(canonical(&target), placed_module);
            }
        }
        for (path, text, module) in by_rule {
            let module = placed.remove(&canonical(&path)).unwrap_or(module);
            out.push(LibrarySource {
                file: path.display().to_string(),
                module,
                text,
            });
        }
        // What is left was placed outside the source root.
        let mut queue: Vec<(PathBuf, Vec<String>)> = placed.into_iter().collect();
        while let Some((path, module)) = queue.pop() {
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
            let here = child_dir(&path, true);
            for name in declared_submodules(&path, &text) {
                let mut child = module.clone();
                child.push(name.clone());
                queue.push((resolve_submodule(&here, &name), child));
            }
            out.push(LibrarySource {
                file: path.display().to_string(),
                module,
                text,
            });
        }
    }
    out
}

/// The linked libraries, read and derived once for this target: two tests
/// ask, and the read is every source of every crate.
struct Library {
    sources: Vec<LibrarySource>,
    helpers: BTreeSet<LibraryFn>,
}

fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let sources = library_sources();
        let helpers = library_helpers(&sources);
        Library { sources, helpers }
    })
}

/// How many reads past a filter a source spells, and how many of them sit
/// inside a function a caller can name.
fn attribution(text: &str) -> (usize, usize) {
    let code = code_only(text);
    let attributed: usize = fn_items(&code, &code_mask(text))
        .iter()
        .map(|item| tree_wide_reads(&item.body))
        .sum();
    (tree_wide_reads(&code), attributed)
}

/// The library sources that spell a read outside every named function, each
/// with its two counts.
fn unattributed_reads(sources: &[LibrarySource]) -> Vec<String> {
    sources
        .iter()
        // Stripping removes characters and never adds them, so a source whose
        // raw text spells no read spells none in its code either.
        .filter(|source| tree_wide_reads(&source.text) > 0)
        .filter_map(|source| {
            let (whole, attributed) = attribution(&source.text);
            (whole != attributed).then(|| {
                format!(
                    "{}: {whole} read(s), {attributed} inside a function",
                    source.file
                )
            })
        })
        .collect()
}

/// Every read past a filter in a library this suite links sits inside a
/// function a caller can name.
///
/// A test target's inputs are whatever its code reaches: its own source
/// (matched directly), the module tree it declares (the shared module
/// above), and the libraries it links. The last holds the `git` enumeration
/// of `formal::allowlist`, `tracked`. That is a product read over a work tree
/// the caller names, so it is attributed rather than forbidden:
/// `library_helpers` keys it by the name its module gives it, and the
/// registry test above asks every integration target whether it reaches it.
///
/// That derivation can only follow what sits inside a named function. A
/// read in a `const`, a `static` or a macro body belongs to no name a
/// caller spells, so this counts the reads of each source on both sides and
/// refuses any difference, as the shared module's test does. The count
/// reads code, not prose: a comment naming the workflow directory is a file
/// explaining a read, as everywhere else in this gate.
///
/// Red when a library source spells a read outside every function, when a
/// crate the manifest binds yields no source, or when a `#[path]` names a
/// file that is not there.
#[test]
fn every_tree_wide_read_in_a_linked_library_sits_inside_a_named_function() {
    let unattributed = unattributed_reads(&library().sources);
    assert!(
        unattributed.is_empty(),
        "library source(s) spell a read past any `paths:` filter outside every \
         named function: {unattributed:?}\n\
         A test calling into one inherits that input set, and the derivation \
         follows a read only through the function that holds it. Move the read \
         into a function; do not delete it, and do not exempt the file."
    );
}

/// Each crate of the generator is read under the one name a caller has for all
/// of them, so a path the facade writes from `crate` names a function of the
/// core as the compiler reads it.
///
/// Red when a crate of the generator is keyed by its own name: the command line
/// then reaches no reader of the core, and a test that calls into it is not
/// asked to register what it reads.
#[test]
fn the_generators_crates_are_read_under_the_name_a_caller_has_for_them() {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let name = library_name(own);
    for package in packages(&repo_root()) {
        let root = canonical(&package.root);
        let mut read = 0;
        for source in &library().sources {
            if !canonical(Path::new(&source.file)).starts_with(&root) {
                continue;
            }
            read += 1;
            let first = source.module.first();
            assert!(
                first == Some(&name) || source.file.contains("/bin/"),
                "{} is read as {:?}, and a caller names it through `{name}`",
                source.file,
                source.module
            );
        }
        assert!(read > 0, "no source of `{}` was read", package.name);
    }
    // One of each side of the cut, by the path a test spells.
    let modules: BTreeSet<String> = library()
        .sources
        .iter()
        .map(|source| source.module.join("::"))
        .collect();
    for module in ["formal::seams", "formal::allowlist", "cli"] {
        let module = format!("{name}::{module}");
        assert!(modules.contains(&module), "no source is read as {module}");
    }
}

/// A small library, written out, so that every way of reaching a reader from
/// another file is a row.
///
/// `seams` holds two readers: `seam_documents`, a free function, and
/// `Judge::built_from`, a method. `list` and `Judge::implementation` reach
/// them by bare name inside the file, and `nested::walk` through
/// `super::`. `cli::main` reaches `list` from another file through a
/// module import. `formal` re-exports `list` as `seam_list`. `other`
/// declares a `list` of its own that reads nothing, and `every` calls it
/// bare: the word is the reader's, the function is not. `parse` and
/// `version` read nothing; `version` spells `seams::list` inside a literal.
/// `Judge` reaches `built_from` through `read`, a method of the trait
/// `Probe`, which the file declares without `pub`, and through `prove`, a
/// method of the public trait `Prove`.
///
/// The literal in `seam_documents` carries an unbalanced `{` and the word
/// `fn`, as the shared module's fixture does.
fn library_fixture() -> Vec<LibrarySource> {
    // Assembled here for the reason `tree_wide_reads` assembles it: spelled
    // out, this file would carry a signature it does not use.
    let enumeration = concat!("ls-", "files");
    let seams = format!(
        "pub fn seam_documents(root: &Path) -> Vec<String> {{\n\
         \x20   let hint = \"{{ fn not_a_function() \";\n\
         \x20   run(Command::new(\"git\").arg(\"-C\").arg(root).arg(\"{enumeration}\"), hint)\n\
         }}\n\
         pub fn list(root: &Path) -> Vec<String> {{\n\
         \x20   seam_documents(root)\n\
         }}\n\
         pub fn parse(text: &str) -> usize {{\n\
         \x20   text.len()\n\
         }}\n\
         pub struct Judge;\n\
         impl Judge {{\n\
         \x20   pub fn built_from(&self) -> usize {{\n\
         \x20       Command::new(\"git\").arg(\"{enumeration}\").status();\n\
         \x20       0\n\
         \x20   }}\n\
         \x20   fn implementation(&self) -> usize {{\n\
         \x20       self.built_from()\n\
         \x20   }}\n\
         }}\n\
         trait Probe {{\n\
         \x20   fn read(&self) -> usize;\n\
         }}\n\
         impl Probe for Judge {{\n\
         \x20   fn read(&self) -> usize {{\n\
         \x20       self.built_from()\n\
         \x20   }}\n\
         }}\n\
         pub trait Prove {{\n\
         \x20   fn prove(&self) -> usize;\n\
         }}\n\
         impl Prove for Judge {{\n\
         \x20   fn prove(&self) -> usize {{\n\
         \x20       self.built_from()\n\
         \x20   }}\n\
         }}\n\
         pub mod nested {{\n\
         \x20   pub fn walk(root: &Path) -> usize {{\n\
         \x20       super::seam_documents(root).len()\n\
         \x20   }}\n\
         }}\n"
    );
    let cli = "use crate::formal::seams;\n\
               pub fn main() {\n\
               \x20   seams::list(&root());\n\
               }\n\
               pub fn version() -> &'static str {\n\
               \x20   \"seams::list\"\n\
               }\n";
    let formal = "pub mod seams;\npub use self::seams::list as seam_list;\n";
    let other = "pub fn list() -> Vec<String> {\n\
                 \x20   Vec::new()\n\
                 }\n\
                 pub fn every() -> Vec<String> {\n\
                 \x20   list()\n\
                 }\n";
    [
        (
            "lib/src/formal/seams.rs",
            &["lib", "formal", "seams"][..],
            seams.as_str(),
        ),
        ("lib/src/cli/mod.rs", &["lib", "cli"][..], cli),
        ("lib/src/formal/mod.rs", &["lib", "formal"][..], formal),
        ("lib/src/other.rs", &["lib", "other"][..], other),
    ]
    .into_iter()
    .map(|(file, module, text)| LibrarySource {
        file: file.to_string(),
        module: module.iter().map(|segment| segment.to_string()).collect(),
        text: text.to_string(),
    })
    .collect()
}

/// A library's reader is followed by the names its module gives it, and by
/// no other.
///
/// Both directions are rows, because each costs something different. A path
/// the derivation fails to follow leaves a test that reads the whole tree
/// judged by a filter that never starts it; a bare name it follows across a
/// file registers, on 2026-12-03's tree, nearly every integration target as
/// reading the whole tree, and fills the workflow that runs on every push.
///
/// Red when the derived set differs from the one written here (a reader
/// missed, a wrapper not followed, a same-named function taken for the
/// reader), or when any row's verdict flips: among them a method of a trait
/// declared without `pub` taken as one any file calls by `.name(`.
#[test]
fn a_librarys_reader_is_followed_by_the_names_its_module_gives_it() {
    let helpers = library_helpers(&library_fixture());
    let derived: BTreeSet<String> = helpers.iter().map(LibraryFn::label).collect();
    let expected: BTreeSet<String> = [
        "lib::cli::main",
        "lib::formal::seam_list",
        "lib::formal::seams::Judge::built_from",
        "lib::formal::seams::Judge::implementation",
        "lib::formal::seams::Judge::prove",
        "lib::formal::seams::Judge::read",
        "lib::formal::seams::list",
        "lib::formal::seams::nested::walk",
        "lib::formal::seams::seam_documents",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(
        derived, expected,
        "the library functions whose reading outgrows a filter were derived as {derived:?}"
    );

    let cases: &[(&str, bool, &str)] = &[
        (
            "use lib::formal::seams;\nfn t() { seams::list(&p); }\n",
            true,
            "a module imported, then its reader called through it",
        ),
        (
            "fn t() { lib::formal::seams::list(&p); }\n",
            true,
            "the reader by its full path",
        ),
        (
            "use lib::formal::seams::{parse, list as listed};\nfn t() { listed(&p); }\n",
            true,
            "the reader imported under another name, in a group",
        ),
        (
            "use lib::formal::seams::*;\nfn t() { list(&p); }\n",
            true,
            "the reader brought in by a glob",
        ),
        (
            "use lib::formal::seams as s;\nfn t() { s::list(&p); }\n",
            true,
            "the module imported under another name",
        ),
        (
            "fn t() { lib::cli::main(); }\n",
            true,
            "a wrapper in another file of the library",
        ),
        (
            "fn t() { lib::formal::seam_list(&p); }\n",
            true,
            "the path a re-export publishes",
        ),
        (
            "fn t() { lib::formal::seams::nested::walk(&p); }\n",
            true,
            "a function of an inline module, by its module",
        ),
        (
            "fn t(judge: &Judge) { judge.built_from(); }\n",
            true,
            "a public method called on a value",
        ),
        (
            "use lib::formal::seams::Judge;\nfn t() { Judge::built_from(&j); }\n",
            true,
            "a method through its imported type",
        ),
        (
            "fn t(judge: &Judge) { judge.prove(); }\n",
            true,
            "a method of a public trait, called on a value",
        ),
        (
            "fn t() { lib::formal::seams::Judge::built_from(&j); }\n",
            true,
            "a method by its full path",
        ),
        (
            "fn t() { list(&p); }\n",
            false,
            "the reader's bare name, from another file",
        ),
        (
            "fn t() { lib::other::list(); }\n",
            false,
            "a function of the same name in another module",
        ),
        (
            "use lib::other::list;\nfn t() { list(); }\n",
            false,
            "a function of the same name imported from another module",
        ),
        (
            "fn t(judge: &Judge) { judge.implementation(); }\n",
            false,
            "a private method, from outside its module",
        ),
        (
            "fn t(judge: &Judge) { judge.read(); }\n",
            false,
            "a method of a trait declared without `pub`, from outside its module",
        ),
        (
            "fn t() { other::Judge::built_from(&j); }\n",
            false,
            "a type of the same name in another module",
        ),
        (
            "fn t() { lib::formal::seams::parse(\"seams::list\"); }\n",
            false,
            "a function of the module that reads nothing, the reader in a literal",
        ),
        (
            "fn t() { lib::cli::version(); }\n",
            false,
            "a function that spells the reader's path only inside a literal",
        ),
    ];

    let yes = cases.iter().filter(|(_, expected, _)| *expected).count();
    let no = cases.len() - yes;
    assert!(
        yes >= 8 && no >= 6,
        "the table has {yes} positive and {no} negative row(s); it stops \
         measuring one direction as soon as either side empties"
    );

    let reach = Reach {
        shared: BTreeSet::new(),
        library: &helpers,
    };
    for (src, expected, what) in cases {
        assert_eq!(
            inputs_outgrow_a_filter(src, &reach),
            *expected,
            "{what}: the detector answered {} for:\n{src}",
            !expected
        );
    }
}

/// A read outside every named function is refused, and one inside any of
/// them is not.
///
/// The derivation keys a read by the function that holds it, so a read in a
/// `const` or a macro body is one no caller can be followed to. The written
/// library above must come back clean, which keeps this from passing on a
/// count that refuses everything.
///
/// Red when the count stops seeing a read outside a function, or starts
/// refusing one that sits in a function, a method or an inline module's
/// function.
#[test]
fn a_read_outside_every_named_function_is_refused() {
    let enumeration = concat!("ls-", "files");
    let cases: &[(String, (usize, usize), &str)] = &[
        (
            format!("const ARGS: &[&str] = &[\"{enumeration}\"];\npub fn f() {{}}\n"),
            (1, 0),
            "a read in a `const`",
        ),
        (
            format!("macro_rules! m {{\n    () => {{ \"{enumeration}\" }};\n}}\n"),
            (1, 0),
            "a read in a macro body",
        ),
        (
            format!(
                "pub fn f() {{\n    g(\"{enumeration}\");\n}}\n\
                 impl S {{\n    pub fn h(&self) {{\n        g(\"{enumeration}\");\n    }}\n}}\n\
                 mod inner {{\n    pub fn k() {{\n        g(\"{enumeration}\");\n    }}\n}}\n"
            ),
            (3, 3),
            "reads in a function, a method and an inline module's function",
        ),
    ];
    for (text, expected, what) in cases {
        assert_eq!(
            attribution(text),
            *expected,
            "{what}: (spelled, inside a function) for:\n{text}"
        );
    }

    let outside = [LibrarySource {
        file: "lib/src/args.rs".to_string(),
        module: vec!["lib".to_string(), "args".to_string()],
        text: cases[0].0.clone(),
    }];
    assert_eq!(
        unattributed_reads(&outside).len(),
        1,
        "a read in a `const` was not refused"
    );
    let written = unattributed_reads(&library_fixture());
    assert!(
        written.is_empty(),
        "the written library holds every read inside a function and was refused: {written:?}"
    );
}

/// Prose comes out, line numbering stays.
///
/// The sibling scan in `gate_selectors_do_not_leak` reports the LINE a
/// bare shell was built on. It reads the stripped text, so a stripper
/// that closed the gaps would send a reader to the wrong line of a file
/// that does have the defect — a diagnostic that is wrong only when it
/// fires, which is the shape nothing catches by accident.
#[test]
fn stripping_prose_keeps_the_line_numbering() {
    let src = "fn a() {}\n// one\n/* two\n   three */\nfn b() {}\n";
    let code = code_only(src);
    assert_eq!(
        code.lines().count(),
        src.lines().count(),
        "line count changed:\n{code}"
    );
    assert_eq!(
        code.lines().nth(4),
        Some("fn b() {}"),
        "the last line moved:\n{code}"
    );
}

/// Lower bound on the debug-only build steps this gate must observe.
///
/// Moves down when a lane stops spelling the build out — the no_std lane
/// now calls `scripts/gate nostd-mcu`, which reaches the binary through
/// `sce_codegen_require`. That helper drops the stale release binary
/// itself, so the property this test protects survives the delegation
/// rather than leaking out of view with the step. The floor guards the
/// scan, not the count: it fails when the walk stops finding workflows.
///
/// 11 -> 2 on 2026-11-27: the lanes that run their gates in an image
/// (docs/adr/0145) build the generator inside it, through
/// `sce_codegen_require`, since a generator linked on the runner is not one
/// to hand to the image's libc. Two lanes still spell the build out.
const MIN_CODEGEN_BUILD_STEPS: usize = 2;

/// A step that builds only the debug binary must first delete the
/// release one an earlier build may have left.
///
/// Until 2026-11-25 the Cargo cache in these workflows restored all of
/// `target` (they now keep none: .github/actions/compile-cache), and a
/// tree a build machine reuses keeps its own, while every
/// `Build sce-codegen` step builds the debug profile alone. A release
/// binary left by an older cache or build therefore survives into a run
/// that never produced it, and a debug-only build that has not yet
/// produced its own binary leaves that stale one as the only candidate
/// the locators can hand out — which is how CI once executed a binary
/// predating a filter its own templates use and failed with
/// "unknown filter: unsupported" while the source tree was consistent.
///
/// Nothing else can see that: the source is self-consistent, every
/// local run builds both profiles from the same tree, and the only
/// evidence is a binary older than the checkout that produced it.
///
/// The needle is the locator call rather than the `rm` it performs.
/// Which path holds a release binary is exactly the build-layout detail
/// `codegen_binary_resolution.rs` keeps out of every file but the four
/// locators, so a workflow spelling it out would satisfy this gate by
/// breaking that one.
/// The helper every delegating caller reaches the binary through drops
/// the stale release too.
///
/// Without this the workflow-side check above could be satisfied by
/// deleting the build step rather than by making it safe: a lane that
/// delegates has no `cargo build --bin sce-codegen` line for the scan to
/// find, and the risk moves into `sce_codegen_require` unobserved. That
/// is what happened when the no_std lane converted.
#[test]
fn the_codegen_helper_drops_the_stale_release_before_building() {
    let helper = fs::read_to_string(repo_root().join("scripts/lib/sce_codegen.sh"))
        .expect("scripts/lib/sce_codegen.sh is readable");
    let build = helper
        .find("cargo build --bin sce-codegen")
        .expect("the helper builds the binary when no profile holds one");
    let drop = helper
        .find("sce_codegen_drop_stale_release \"$root\"")
        .expect("the helper drops the stale release binary");
    assert!(
        drop < build,
        "`sce_codegen_require` must drop the stale release binary BEFORE it \
         builds the debug one, or a restored cache decides which binary a \
         delegating caller runs"
    );
}

#[test]
fn debug_only_codegen_builds_drop_the_stale_release_binary() {
    const BUILD: &str = "cargo build --bin sce-codegen";
    const DROP: &str = "sce_codegen_drop_stale_release";

    let mut builds = 0usize;
    let mut offenders: Vec<String> = Vec::new();

    for (name, text) in workflows() {
        let joined = text.replace("\\\n", " ");
        let n_build = joined.matches(BUILD).count();
        if n_build == 0 {
            continue;
        }
        builds += n_build;
        let n_drop = joined.matches(DROP).count();
        if n_drop < n_build {
            offenders.push(format!(
                "{name}: {n_build} debug-only build step(s) but only \
                 {n_drop} drop the stale release binary"
            ));
        }
    }

    assert!(
        offenders.is_empty(),
        "a build step that produces only the debug binary must call \
         `sce_codegen_drop_stale_release` first (source \
         scripts/lib/sce_codegen.sh), or the cache decides which binary \
         CI runs:\n  {}",
        offenders.join("\n  "),
    );
    assert!(
        builds >= MIN_CODEGEN_BUILD_STEPS,
        "found only {builds} sce-codegen build step(s); expected at \
         least {MIN_CODEGEN_BUILD_STEPS}. A scan that matches nothing \
         certifies nothing.",
    );
}

/// The tree the committed-artefact population cannot lose, so a probe that
/// stops finding artefacts fails instead of certifying an empty sweep.
///
/// Measured 2026-08-30: 1303 tracked files carried a §synth-6.2.6 drift
/// header, and a floor of 1000 stood under them. The trees became build
/// outputs one by one (docs/adr/0097), so a count only says how many are
/// still committed; the Rust runtime's engine tree stays committed, because
/// the generator is compiled from it, and a probe that finds none of its
/// files is a BROKEN probe.
const BOOTSTRAP_TREE: &str = "backends/rust/runtime/generated/";

/// Whether a tracked file is a committed §synth-6.2.6 artefact.
///
/// The drift header is the generator's own mark and it is emitted in
/// every backend language, so asking for it is asking the tree rather
/// than restating a directory list that the next backend invalidates.
/// Both halves are required: `SCE-GENERATED` alone appears in prose
/// about the marker, and the `source-hash` line is what makes the file
/// something `scripts/regen_all_committed_trees.sh` rewrites.
fn is_committed_artefact(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(400)]);
    head.contains("SCE-GENERATED") && head.contains("source-hash:")
}

/// Every tracked path, from git rather than from a directory walk, so
/// build output and ignored trees cannot enter the population.
fn tracked_files() -> Vec<String> {
    common::repository::paths_git_tracks(&[])
}

/// Whether `path` matches one GitHub Actions `paths:` filter pattern.
///
/// The two wildcards differ in exactly the way that decides this gate's
/// answers: `**` crosses `/`, a single `*` does not. A matcher that
/// blurred them would read `com/sce/generated/**` as covering
/// `com/sce/integration/...` and report the very hole it exists to find
/// as covered.
fn filter_matches(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        if p.is_empty() {
            return s.is_empty();
        }
        if p[0] == b'*' {
            if p.len() > 1 && p[1] == b'*' {
                // `**` crosses separators.
                let rest = &p[2..];
                for i in 0..=s.len() {
                    if go(rest, &s[i..]) {
                        return true;
                    }
                }
                return false;
            }
            // A single `*` stops at the next separator.
            let rest = &p[1..];
            for i in 0..=s.len() {
                if go(rest, &s[i..]) {
                    return true;
                }
                if s.get(i) == Some(&b'/') {
                    break;
                }
            }
            return false;
        }
        if p[0] == b'?' {
            return !s.is_empty() && s[0] != b'/' && go(&p[1..], &s[1..]);
        }
        !s.is_empty() && p[0] == s[0] && go(&p[1..], &s[1..])
    }
    go(pattern.as_bytes(), path.as_bytes())
}

/// The `paths:` / `paths-ignore:` patterns declared anywhere in an `on:`
/// block, as written.
fn declared_filter_patterns(on: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in on.lines() {
        let t = line.trim();
        if t == "paths:" || t == "paths-ignore:" {
            inside = true;
            continue;
        }
        if inside {
            if let Some(rest) = t.strip_prefix("- ") {
                out.push(rest.trim().trim_matches(['\'', '"']).to_owned());
                continue;
            }
            if !t.is_empty() && !t.starts_with('#') {
                inside = false;
            }
        }
    }
    out
}

/// The lane of the judge of seams is started by a change to any file a
/// judgement of docs/formal/seams.json reads, as the judge itself lists them
/// (docs/adr/0238, D3): the seams, the bodies and their interfaces, every
/// package a Rust body is built from, the workspace's manifest and lock,
/// cargo's configuration, the directories of a C11 body's headers and the
/// statecharts. A file outside the lane's filter is a verdict that goes stale
/// with no run to say so. Turns red if a body takes a package, a header or a
/// document the filter does not cover, under `push` or under `pull_request`.
#[test]
fn the_seams_lane_is_started_by_every_file_a_judgement_reads() {
    const LANE: &str = "formal-seams.yml";

    let root = repo_root();
    let manifest = root.join("docs/formal/seams.json");
    let units =
        sce_build::formal::seams::units(sce_build::PROGRAM_SOURCE_DIGEST, &manifest, &root, &[])
            .expect("the units of the seams manifest");
    let read: BTreeSet<&str> = units
        .iter()
        .flat_map(|unit| unit.inputs.iter().map(|input| input.path.as_str()))
        .collect();
    assert!(
        read.contains("Cargo.lock"),
        "a Rust body is built from the lock: {read:?}"
    );
    let text = fs::read_to_string(root.join(".github/workflows").join(LANE))
        .unwrap_or_else(|e| panic!("read {LANE}: {e}"));
    let on = on_block(LANE, &text);
    let (push, pull_request) = on
        .split_once("\n  pull_request:")
        .expect("the lane runs on a push and on a pull request");
    for (event, block) in [("push", push), ("pull_request", pull_request)] {
        let patterns = declared_filter_patterns(block);
        assert!(!patterns.is_empty(), "{LANE}: no filter read of {event}");
        let unseen: Vec<&&str> = read
            .iter()
            .filter(|path| !patterns.iter().any(|pattern| filter_matches(pattern, path)))
            .collect();
        assert!(
            unseen.is_empty(),
            "{LANE}: {event} is not started by {} file(s) a judgement reads: {unseen:?}",
            unseen.len(),
        );
    }
}

/// The lane of the judge of seams runs the bodies of docs/formal/seams.json in as many
/// parts as its matrix has jobs (docs/adr/0120, D3; docs/adr/0170, "Amended
/// 2026-12-31"): every body in one part and in no other, each weighed by the time its
/// judgement took, and no part longer than the heaviest body, which no plan can split.
/// Turns red if a job names a part of another count than the matrix has, if a body is
/// declared with no weight, or if the bodies outgrow the parts: the lane then takes one
/// job more, in its matrix and in the variable it hands the gate.
#[test]
fn the_parts_of_the_seams_lane_are_even_and_hold_every_body_once() {
    const LANE: &str = "formal-seams.yml";

    let root = repo_root();
    let lane = fs::read_to_string(root.join(".github/workflows").join(LANE))
        .unwrap_or_else(|e| panic!("read {LANE}: {e}"));
    let said = |before: &str| -> &str {
        let mut found = lane
            .lines()
            .filter_map(|line| line.trim().strip_prefix(before));
        match (found.next(), found.next()) {
            (Some(rest), None) => rest,
            _ => panic!("{LANE} says `{before}` once"),
        }
    };
    let count: usize = said("SCE_FORMAL_SEAMS_SHARD: ${{ matrix.shard }}/")
        .parse()
        .expect("a count of parts");
    let jobs: Vec<String> = (1..=count).map(|part| part.to_string()).collect();
    assert_eq!(said("shard: "), format!("[{}]", jobs.join(", ")));

    let text = fs::read_to_string(root.join("docs/formal/seams.json")).expect("the manifest");
    let manifest = sce_build::formal::seams::parse(&text).expect("a seams manifest");
    let weights: BTreeMap<String, u64> = manifest
        .implementations
        .iter()
        .zip(sce_build::formal::seams::implementations_of(&manifest))
        .map(|(entry, implementation)| {
            let unit = implementation.unit();
            assert!(entry.contains_key("weight"), "{unit} says no weight");
            (unit, implementation.weight)
        })
        .collect();
    let parts = sce_build::formal::seams::shard_units(&manifest, count).expect("a plan");
    let held: Vec<&String> = parts.iter().flatten().collect();
    assert_eq!(
        held.iter().copied().collect::<BTreeSet<_>>(),
        weights.keys().collect::<BTreeSet<_>>()
    );
    assert_eq!(held.len(), weights.len(), "a body in two parts: {parts:?}");
    let heaviest = *weights.values().max().expect("a body is declared");
    for part in &parts {
        let load: u64 = part.iter().map(|unit| weights[unit]).sum();
        assert!(
            load <= heaviest,
            "a part of {LANE} weighs {load}, over the heaviest body's {heaviest}: {part:?}"
        );
    }
}

/// The matcher separates the two wildcards, and says so about the exact
/// pair that produced the hole.
///
/// The gate above is only as strong as this: a matcher that let a single
/// `*` cross `/` would read `com/sce/generated/**` as covering
/// `com/sce/integration/...` and report the 538 uncovered artefacts as
/// covered — a green that means the opposite of what it says. That
/// failure is invisible from the gate itself, because with no filter
/// declared the matcher is never called at all, so it is asserted here
/// directly rather than left to a sweep that may not reach it.
#[test]
fn the_filter_matcher_separates_the_two_wildcards() {
    // `**` crosses separators; a single `*` stops at one.
    assert!(filter_matches("a/**", "a/b/c.kt"));
    assert!(filter_matches("a/*", "a/b.kt"));
    assert!(!filter_matches("a/*", "a/b/c.kt"));
    // `a/**` covers what is under `a`, not `a` itself.
    assert!(!filter_matches("a/**", "a"));
    // A wildcard inside a segment stays inside it.
    assert!(filter_matches(
        "scripts/regen_static_datamodel*.sh",
        "scripts/regen_static_datamodel_kotlin.sh"
    ));
    assert!(!filter_matches(
        "scripts/regen_static_datamodel*.sh",
        "scripts/x/regen_static_datamodel_kotlin.sh"
    ));
    // A literal pattern matches only itself.
    assert!(filter_matches(
        "tests/w3c/conformance/fixtures.json",
        "tests/w3c/conformance/fixtures.json"
    ));
    assert!(!filter_matches(
        "tests/w3c/conformance/fixtures.json",
        "tests/w3c/conformance/fixtures.json.bak"
    ));

    // The measured pair. The filter this lane used to carry named the
    // `generated` tree; the artefacts that went stale live in the
    // `integration` one beside it, and no reading of that pattern
    // reaches them.
    const OLD: &str = "backends/kotlin/tests/src/main/kotlin/com/sce/generated/**";
    assert!(filter_matches(
        OLD,
        "backends/kotlin/tests/src/main/kotlin/com/sce/generated/test150/test150Sm.kt"
    ));
    assert!(!filter_matches(
        OLD,
        "backends/kotlin/tests/src/main/kotlin/com/sce/integration/ai_loop/ai_loopSm.kt"
    ));
}

/// The lane that regenerates every committed tree is started by a change
/// to any artefact it regenerates.
///
/// A `paths:` filter on that lane is a claim that the changes able to
/// break it can be enumerated as globs. Measured 2026-08-30, the filter
/// it carried made that claim falsely: 538 of the 1303 committed
/// artefacts sat outside it — every Kotlin `com/sce/integration/**` and
/// `src/test/**` tree, every Rust `src/integration/**` tree and
/// `tests/test_*.rs`, and the Go forge round-trip codecs — because it
/// named the two `generated/**` roots and stopped.
///
/// What that costs is not a slower red but an UNCLEARABLE one. The round
/// that made lowered Lua the Kotlin backend's default artefact left 40
/// Kotlin integration files stale and this lane failing; the commit whose
/// whole content is those 40 regenerated files would not have started the
/// lane, so the red would have stayed on the dashboard while the tree
/// underneath it was already correct.
///
/// The lane therefore declares no filter, and this test is what keeps
/// that true. It does not forbid a filter — it requires that one cover
/// every artefact the lane reproduces, which is the property the removed
/// filter did not have.
#[test]
fn the_regen_lane_is_started_by_every_artefact_it_reproduces() {
    const LANE: &str = "regen-reproduces.yml";

    let root = repo_root();
    let artefacts: Vec<String> = tracked_files()
        .into_iter()
        .filter(|p| is_committed_artefact(&root.join(p)))
        .collect();

    // A sweep that found nothing would pass every assertion below while
    // measuring nothing at all.
    assert!(
        artefacts.iter().any(|a| a.starts_with(BOOTSTRAP_TREE)),
        "found {} tracked file(s) carrying a §synth-6.2.6 drift header, and \
         none of them under {BOOTSTRAP_TREE}, which stays committed. This \
         probe stopped recognising them — and a probe that matches nothing \
         certifies nothing.",
        artefacts.len(),
    );

    let text = fs::read_to_string(root.join(".github/workflows").join(LANE))
        .unwrap_or_else(|e| panic!("read {LANE}: {e}"));
    let on = on_block(LANE, &text);
    if !declares_path_filter(&on) {
        return;
    }

    let patterns = declared_filter_patterns(&on);
    assert!(
        !patterns.is_empty(),
        "{LANE} declares `paths:` but this gate read no pattern out of it, \
         so it cannot say what the lane covers"
    );

    let uncovered: Vec<&String> = artefacts
        .iter()
        .filter(|a| !patterns.iter().any(|p| filter_matches(p, a)))
        .collect();

    assert!(
        uncovered.is_empty(),
        "{LANE} regenerates {} committed artefact(s) but its `paths:` \
         filter does not start on {} of them, so a commit that repairs \
         those files cannot clear the red they cause. Either cover them \
         or drop the filter — the lane's input set is the union of the \
         generator, the templates, every regeneration script, every \
         authored document they read and every artefact they write.\n  \
         first uncovered: {}\n  ({} more)",
        artefacts.len(),
        uncovered.len(),
        uncovered[0],
        uncovered.len().saturating_sub(1),
    );
}
