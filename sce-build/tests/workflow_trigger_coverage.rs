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

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

mod common;
use common::rust_source::{code_mask, code_only, continues_ident};

/// Test targets whose input set outgrows any path filter.
///
/// `roadmap_marker_gate` and `codegen_binary_resolution` read every
/// tracked file; this test and `hook_ci_parity` read every workflow;
/// `cmake_option_guard_scope` reads every tracked CMake file, and a
/// directory acquiring a `CMakeLists.txt` is exactly the change a glob
/// list written today would not cover.
/// Adding an entry is a claim that the target's inputs cannot be
/// enumerated as globs — and it obliges the unfiltered workflow to run
/// that target by name.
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

/// Whether a workflow runs `target` **by name**.
///
/// A workspace sweep (`cargo test --workspace`) also executes the target,
/// but coverage acquired that way is bound to the sweep's own trigger —
/// which is exactly the filter this gate exists to escape. Counting only
/// `--test <name>` keeps the coverage declared rather than incidental.
fn runs_target_by_name(text: &str, target: &str) -> bool {
    // `run:` bodies wrap with trailing backslashes; join them so a
    // continuation does not hide the flag from a line-wise scan.
    let joined = text.replace("\\\n", " ");
    let flag = format!("--test {target}");
    if joined
        .lines()
        .any(|l| l.contains("cargo test") && l.contains(&flag))
    {
        return true;
    }

    // A workflow may delegate to the gate runner instead of restating
    // the target list, in which case the names live one file away. Not
    // following the delegation would read "no workflow runs this gate"
    // off a workflow that runs exactly it — the reading that made this
    // test red the first time a lane was converted.
    for line in joined.lines() {
        let Some(rest) = line.split("scripts/gate ").nth(1) else {
            continue;
        };
        for slug in rest.split_whitespace() {
            let script = repo_root().join(format!("scripts/gates/{slug}.sh"));
            if let Ok(body) = fs::read_to_string(&script) {
                let joined = body.replace("\\\n", " ");
                if joined
                    .lines()
                    .any(|l| l.contains("cargo test") && l.contains(&flag))
                {
                    return true;
                }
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

/// Every function in one module source, paired with the text of its body.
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
fn fn_bodies(code: &str, mask: &str) -> Vec<(String, String)> {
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

    let mut out: Vec<(String, String)> = Vec::new();
    let mut i = 0usize;
    while i < m.len() {
        let Some(after_kw) = keyword_at(&m, i, "fn") else {
            i += 1;
            continue;
        };
        let mut j = after_kw;
        while j < m.len() && m[j].is_whitespace() {
            j += 1;
        }
        let start = j;
        while j < m.len() && continues_ident(m[j]) {
            j += 1;
        }
        if j == start {
            i += 1;
            continue;
        }
        let name: String = m[start..j].iter().collect();

        // A declaration without a body ends at the `;` before any brace.
        let Some(open) = m[j..]
            .iter()
            .position(|c| *c == '{' || *c == ';')
            .map(|k| j + k)
            .filter(|k| m[*k] == '{')
        else {
            i = j;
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

        out.push((name, c[open + 1..close].iter().collect()));
        i = close + 1;
    }
    out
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

/// The directory `tests/`, where every integration target's crate root sits.
fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The `mod NAME;` declarations one Rust file makes for a SEPARATE file.
///
/// Read off the mask, so a declaration cannot be spelled by a string
/// literal, and cut at the `;`: `mod tests {` is a module whose code is
/// already this file's own and is not a second file to open.
///
/// `#[path]` is refused rather than ignored. It moves a module somewhere
/// this resolver does not look, and a resolver that skipped it would
/// return a module tree smaller than the one the compiler builds while
/// reporting nothing — the exact shape this gate exists to refuse.
fn declared_submodules(path: &Path, masked: &str) -> Vec<String> {
    assert!(
        !masked.contains("#[path"),
        "{} carries a `#[path]` attribute; this walk resolves modules by the \
         default rule only, so the file it names would never be read",
        path.display()
    );
    masked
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
        .collect()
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
fn shared_module_sources() -> Vec<(String, String)> {
    let dir = tests_dir();
    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    let mut declaring = 0usize;
    for (stem, src) in integration_test_sources() {
        let path = dir.join(format!("{stem}.rs"));
        let names = declared_submodules(&path, &code_mask(&src));
        if !names.is_empty() {
            declaring += 1;
        }
        for name in names {
            roots.insert(resolve_submodule(&dir, &name));
        }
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
    let mut queue: Vec<PathBuf> = roots.into_iter().collect();
    let mut module_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    while let Some(path) = queue.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let text =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
        let masked = code_mask(&text);
        let here = child_dir(&path, false);
        for name in declared_submodules(&path, &masked) {
            queue.push(resolve_submodule(&here, &name));
        }
        // The crate roots' own directory holds the test targets, not a
        // module's files, so it is never one of these.
        if let Some(parent) = path.parent() {
            if parent != dir {
                module_dirs.insert(parent.to_path_buf());
            }
        }
        out.push((
            path.strip_prefix(&dir)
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
fn tree_wide_helpers(sources: &[(String, String)]) -> BTreeSet<String> {
    let bodies: Vec<(String, String)> = sources
        .iter()
        .flat_map(|(_, text)| fn_bodies(&code_only(text), &code_mask(text)))
        .collect();

    let mut marked: BTreeSet<String> = bodies
        .iter()
        .filter(|(_, body)| tree_wide_reads(body) > 0)
        .map(|(name, _)| name.clone())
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
fn inputs_outgrow_a_filter(src: &str, helpers: &BTreeSet<String>) -> bool {
    let code = code_only(src);
    tree_wide_reads(&code) > 0 || helpers.iter().any(|h| names_ident(&code, h))
}

fn integration_test_sources() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {}", dir.display(), e))
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("rs"))
        .map(|e| {
            let stem = e
                .path()
                .file_stem()
                .expect("a .rs file has a stem")
                .to_string_lossy()
                .into_owned();
            let text = fs::read_to_string(e.path())
                .unwrap_or_else(|err| panic!("read {}: {}", e.path().display(), err));
            (stem, text)
        })
        .collect();
    out.sort();
    assert!(
        out.len() > 20,
        "found only {} integration test source(s) — enumeration is broken",
        out.len()
    );
    out
}

/// The workflows that run `gate` by name and filter no paths.
fn unfiltered_carriers(gate: &str) -> Vec<String> {
    workflows()
        .into_iter()
        .filter(|(name, text)| {
            runs_target_by_name(text, gate) && !declares_path_filter(&on_block(name, text))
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
                .filter(|(_, text)| runs_target_by_name(text, gate))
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
         Fix by running the target from a workflow with no `paths:` key \
         (.github/workflows/tree-hygiene.yml), not by widening a filter — \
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
        .filter(|gate| !runs_target_by_name(&gate_bodies, gate))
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
    let helpers = tree_wide_helpers(&shared_module_sources());
    let detected: BTreeSet<String> = integration_test_sources()
        .into_iter()
        .filter(|(_, src)| inputs_outgrow_a_filter(src, &helpers))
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
    let none = BTreeSet::new();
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
    let helpers = tree_wide_helpers(&shared_module_fixture());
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

    for (src, expected, what) in cases {
        assert_eq!(
            inputs_outgrow_a_filter(src, &helpers),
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
        let code = code_only(&text);
        let whole = tree_wide_reads(&code);
        let attributed: usize = fn_bodies(&code, &code_mask(&text))
            .iter()
            .map(|(_, body)| tree_wide_reads(body))
            .sum();
        assert_eq!(
            whole, attributed,
            "{name} spells {whole} read(s) past a filter and the walk \
             attributed {attributed} of them to a named helper; a read no name \
             carries cannot be followed to the suite that performs it"
        );
    }
}

/// The `src/` of every crate an integration target here can call into.
///
/// This crate's own library, plus each in-repository crate its manifest
/// depends on by path — derived from the manifest rather than listed,
/// because a third such dependency is exactly the arrival a list written
/// today cannot name. A dependency entry is a line binding a NAME to a
/// table carrying `path`; the bare `path =` lines belong to `[[bin]]` and
/// `[[test]]` targets and name a file, not a crate.
fn linked_crate_roots() -> Vec<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_path = manifest_dir.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .unwrap_or_else(|e| panic!("read {}: {}", manifest_path.display(), e));

    let mut roots = vec![manifest_dir.join("src")];
    let mut bound = 0usize;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        let Some((name, rest)) = t.split_once('=') else {
            continue;
        };
        if name.trim().is_empty() || !rest.trim_start().starts_with('{') {
            continue;
        }
        let Some(after) = rest.split_once("path").and_then(|(_, r)| r.split_once('"')) else {
            continue;
        };
        let Some((raw, _)) = after.1.split_once('"') else {
            continue;
        };
        bound += 1;
        let crate_dir = manifest_dir.join(raw);
        assert!(
            crate_dir.join("Cargo.toml").is_file(),
            "`{}` binds path {raw:?}, which holds no Cargo.toml — the manifest \
             is not being read the way cargo reads it",
            name.trim()
        );
        roots.push(crate_dir.join("src"));
    }
    assert!(
        bound > 0,
        "no path dependency was found in {}; the manifest scan is broken, not \
         the manifest — a crate this target links would then go unexamined",
        manifest_path.display()
    );
    // One root per bound dependency, plus this crate's own. Written as an
    // equality against what the scan COUNTED rather than as a number,
    // because a number would have to be edited every time the manifest
    // grows and would then be the thing that is stale.
    assert_eq!(
        roots.len(),
        bound + 1,
        "the manifest bound {bound} path dependenc(ies) and {} root(s) came \
         back; a crate the scan recognised and did not collect is a library \
         this suite links and never examines",
        roots.len()
    );
    roots
}

/// Every `.rs` file under a directory.
fn rust_sources_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(here) = stack.pop() {
        for entry in fs::read_dir(&here)
            .unwrap_or_else(|e| panic!("read {}: {}", here.display(), e))
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The third door, and it is measured shut rather than assumed shut.
///
/// A test target's inputs are whatever its code reaches: its own source
/// (matched directly), the module tree it declares (attributed above), and
/// the libraries it links. Measured 2026-09-03 over 130 files — this
/// crate's 96 and the 34 in the two crates its manifest binds by path —
/// the signature appears in NONE of them, so no library call is a read
/// past a filter today.
///
/// It is asserted rather than attributed on purpose, and the reason is
/// what makes it a gate instead of scaffolding: attribution over an empty
/// population measures nothing and no mutation can redden it, while THIS
/// can be reddened by putting a read into any one of the 130 files. When
/// it fires, the repair is to bring that crate into the walk above — not
/// to delete the read, and not to add the file to an exemption list.
///
/// The asymmetry with the module walk is deliberate and worth stating:
/// there the population is real (17 test sources declare a module, and the
/// module holds a reader), so the answer is derived and every part of the
/// derivation can be shown red. Here it is empty, so a derivation would be
/// a machine nothing drives.
///
/// The scan reads raw text. That can only over-report, never under-report:
/// stripping prose removes characters and never adds them, so a signature
/// the code spells is a signature the file spells. An over-report here
/// costs a sentence in a comment; an under-report costs the gate.
#[test]
fn no_library_this_suite_links_reads_past_a_filter_unattributed() {
    let mut offenders: Vec<String> = Vec::new();
    for root in linked_crate_roots() {
        let sources = rust_sources_under(&root);
        // Every arm carries its own floor: a root that yields nothing has
        // stopped contributing to the sweep, and the sweep as a whole would
        // still look busy on the strength of the others.
        assert!(
            !sources.is_empty(),
            "no Rust source under {}; that crate is linked and unexamined",
            root.display()
        );
        for path in sources {
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
            if tree_wide_reads(&text) > 0 {
                offenders.push(path.display().to_string());
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "library source(s) now read past any `paths:` filter: {offenders:?}\n\
         A test calling into one inherits that input set, and the detector \
         above only follows the module tree the test declares. Extend \
         `shared_module_sources` to walk that crate so the read is attributed \
         to a name, then this list is empty again for the right reason."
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

/// The floor under the committed-artefact population, so a probe that
/// stops finding artefacts fails instead of certifying an empty sweep.
///
/// Measured 2026-08-30: 1303 tracked files carry a §synth-6.2.6 drift
/// header. The floor sits below that rather than at it — trees do get
/// retired, and this number exists to catch a BROKEN probe, not to pin a
/// corpus size some other gate owns.
const MIN_COMMITTED_ARTEFACTS: usize = 1000;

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
        artefacts.len() >= MIN_COMMITTED_ARTEFACTS,
        "found only {} tracked file(s) carrying a §synth-6.2.6 drift \
         header; expected at least {MIN_COMMITTED_ARTEFACTS}. Either the \
         committed trees are gone or this probe stopped recognising them \
         — and a probe that matches nothing certifies nothing.",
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
