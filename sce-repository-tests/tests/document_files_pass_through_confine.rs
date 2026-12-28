// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Every place that opens a file goes through `confine`, unless it is listed as not a document's.
//!
//! # What is held
//!
//! A caller can confine the generator to one folder (`SCE_FILE_ROOT`), so that a document handed
//! over by someone who does not own the machine cannot make it open a file elsewhere, or tell
//! that one is there. That holds for the places that were found, and a place added later that
//! opens a file directly would be a way round it that nothing noticed: a document would reach it
//! and the folder would not.
//!
//! The rule is therefore the other way round from a list of the modules that read documents. A
//! list of those is a list of the places somebody thought of, and it was short by two when it was
//! first checked against all the sources (`<data src>` read by a template filter, and the copy of
//! an `sce:candidates` document into the output). So every source of the generator is scanned, a
//! file that is not in the table below is held to the rule (it opens nothing but through
//! `confine::{exists, read, read_to_string}`), and a place that opens a file otherwise is listed
//! here with the function it is in, how many times, and why the file it opens is not one a
//! document names. A new one fails this test, a listed one that is gone or has another count
//! fails it too, so that the list is no longer than what is true and a function that was listed
//! for one open cannot take a second without being looked at.
//!
//! The test reads the sources, which is what the rule is about: where a file is opened is a fact
//! of the text. It reads them without their comments, strings and tests.
//!
//! `canonicalize` is not among the ways of looking: it is used for keys (a cycle, a set of files
//! already read) and what it returns is not said. A file is opened or looked for by the others.

use sce_repository_tests as common;

/// How a file is opened or looked for, past `confine`.
const RAW: [&str; 11] = [
    "fs::read_to_string(",
    "fs::read(",
    "File::open(",
    ".exists()",
    ".is_file()",
    ".is_dir()",
    "fs::read_dir(",
    "fs::metadata(",
    ".metadata()",
    "try_exists(",
    "OpenOptions",
];

/// Why a place that opens a file is not one a document names.
#[derive(Clone, Copy)]
enum Why {
    /// A command-line argument, the operator's own deployment descriptor or record: the operator
    /// chose the file, a document did not.
    Operator,
    /// What the generator itself wrote, read back or cleaned.
    Output,
    /// The generator's own templates, schemas, toolchain and program.
    Installation,
    /// The checkout the operator works in: its conformance suite, its git metadata.
    Repository,
    /// What the kernel says of the running process (its cgroup's memory limit, the machine's
    /// memory): a description of where the generator runs, never a file a document names.
    Host,
}

impl Why {
    fn words(self) -> &'static str {
        match self {
            Why::Operator => "a file the operator names, and not a document",
            Why::Output => "the generator's own output tree",
            Why::Installation => "the generator's own templates, schemas, toolchain and program",
            Why::Repository => "the checkout the operator works in",
            Why::Host => "the kernel's description of the running process",
        }
    }
}

/// The functions of one source that open a file, and how many opens each has.
type Functions = &'static [(&'static str, usize)];

/// The places that open a file without `confine`: the source, the function the open is in as the
/// scan attributes it (the nearest `fn` above it), how many opens that function has, and why.
const NOT_A_DOCUMENTS: &[(&str, Why, Functions)] = &[
    // The action layer (ADR 0097): it materializes the trees the checkout declares, running
    // the generator as a program of its own, which reads a document through `confine` as any
    // run does. What it opens itself is the checkout's manifests and the files a run's read set
    // names, there to be hashed into a key, and its own scratch, cache and output.
    (
        "crates/commands/src/action/build_script.rs",
        Why::Repository,
        &[("checkout_of", 1)],
    ),
    (
        "crates/commands/src/action/generation.rs",
        Why::Repository,
        // `run` also reads back the read set the run wrote into its scratch.
        &[("generation_key", 1), ("run", 3), ("hash", 2)],
    ),
    (
        "crates/commands/src/action/generation.rs",
        Why::Output,
        &[("new", 1), ("walk_files", 3), ("is_executable", 1)],
    ),
    (
        "crates/commands/src/action/materialize.rs",
        Why::Repository,
        // The checkout's `Cargo.toml` for the edition rustfmt formats by, and the committed
        // tree a materialized one is compared with.
        &[("rustfmt_settings", 1), ("compare", 3)],
    ),
    (
        "crates/commands/src/action/materialize.rs",
        Why::Output,
        &[
            ("rustfmt", 2),
            ("remove_empty_directories", 3),
            ("files_under", 3),
            ("rust_files_under", 3),
            ("is_generated_file", 1),
        ],
    ),
    (
        "crates/commands/src/action/provenance.rs",
        Why::Output,
        &[
            ("output_tree", 1),
            ("read", 1),
            ("record", 1),
            ("is_executable", 1),
        ],
    ),
    (
        "crates/commands/src/action/store.rs",
        Why::Output,
        &[
            ("read", 1),
            ("find_missing", 1),
            ("keep_within", 2),
            ("members", 1),
            ("sweep_when_due", 1),
            ("used", 1),
        ],
    ),
    (
        "crates/commands/src/action/tree.rs",
        Why::Repository,
        &[("trees", 2), ("matching", 7)],
    ),
    // The core's build script, and what every script of the generator's packages shares
    // (docs/adr/0245). They run as the generator is built, before there is a document, over the
    // checkout's templates, schemas and the files a crate compiles in.
    (
        "src/build.rs",
        Why::Repository,
        &[
            ("emit_template_names", 1),
            ("emit_reserved_context_ids", 1),
            ("emit_schema_registry", 1),
        ],
    ),
    (
        "src/build_support.rs",
        Why::Repository,
        &[
            ("copy_into_out_dir", 1),
            ("copy_checkout_files", 1),
            ("watched_tree", 1),
            ("collect_tree", 2),
        ],
    ),
    (
        "crates/emit/src/acceptance_record.rs",
        Why::Operator,
        &[
            ("succeeding", 1),
            ("recheck", 3),
            ("design_inputs", 1),
            ("file_sha256", 1),
        ],
    ),
    (
        "crates/emit/src/authoring_profile.rs",
        Why::Operator,
        &[("load", 1)],
    ),
    (
        "crates/emit/src/conformance.rs",
        Why::Repository,
        &[
            ("document_exists", 1),
            ("read_document", 1),
            ("load", 1),
            ("render_harness", 1),
        ],
    ),
    (
        "crates/emit/src/formatter.rs",
        Why::Installation,
        &[("with_locator", 1)],
    ),
    (
        "crates/emit/src/generator.rs",
        Why::Installation,
        &[
            ("template_scope", 1),
            ("shared_macro_dir", 1),
            ("collect", 3),
        ],
    ),
    (
        "src/generator_witness.rs",
        Why::Installation,
        // `holds_generator_sources` asks whether the checkout a run serves is
        // the generator's own source tree.
        &[
            ("walk", 2),
            ("hash_file", 1),
            ("holds_generator_sources", 1),
        ],
    ),
    (
        "crates/emit/src/lib.rs",
        Why::Installation,
        &[("search_template_base", 2)],
    ),
    // The deployment a refusal of it is placed in, read again for the row of the key the
    // refusal names: the operator's descriptor, as `load_deploy_config` reads it, for
    // `generate --deploy` and the set a deployment places alike.
    (
        "crates/emit/src/lib.rs",
        Why::Operator,
        &[("place_mesh_refusal", 1)],
    ),
    (
        "crates/emit/src/requirement_manifest.rs",
        Why::Operator,
        &[("load", 1)],
    ),
    // The copies of the schemas compiled in, placed where libxml2 resolves the forge schema's
    // import.
    (
        "src/run_time_files.rs",
        Why::Installation,
        &[("holds_compiled_in_schemas", 1)],
    ),
    // Every read of the generator's template tree on disk.
    (
        "crates/emit/src/run_time_templates.rs",
        Why::Installation,
        &[
            ("read", 1),
            ("is_template_directory", 1),
            ("file_names_in", 1),
        ],
    ),
    (
        "crates/emit/src/requirement_sidecar.rs",
        Why::Operator,
        &[("load", 1)],
    ),
    (
        "crates/emit/src/scenario_judge.rs",
        Why::Operator,
        &[("load", 1)],
    ),
    (
        "crates/emit/src/scenario_set.rs",
        Why::Operator,
        &[("load_with_digest", 1)],
    ),
    // Looks for the generator's own tree (its templates, its schemas) by a path inside it,
    // climbing from where the run starts.
    ("src/source_tree.rs", Why::Installation, &[("search", 1)]),
    (
        "crates/toolchain/src/toolchain.rs",
        Why::Installation,
        &[
            ("is_executable_file", 3),
            ("family_members_in", 1),
            ("discover_versioned_bin_dirs", 1),
        ],
    ),
    (
        "crates/emit/src/w3c_dist_manifest.rs",
        Why::Repository,
        &[("parse_file", 1)],
    ),
    (
        "crates/emit/src/w3c_registry.rs",
        Why::Repository,
        &[("load", 1), ("check_aot_header_briefs", 1)],
    ),
    // The formal judges (docs/adr/0146): the manifest the operator names on the command line,
    // the models, configurations and proved files it declares in the operator's repository, and
    // the scratch TLC runs in. A model or a proof is no document a document names.
    (
        "crates/formal/src/formal/models.rs",
        Why::Operator,
        &[
            ("read", 1),
            ("unshown", 1),
            ("declared", 2),
            ("files_with", 2),
            // The manifest every judgement of it reads first, with what it imports.
            ("opened", 1),
            // The configuration of each run that holds, for the invariants it checks: what the
            // inductive and the Houdini entries of the manifest are held to.
            ("checked_by_holding_runs", 1),
        ],
    ),
    (
        "crates/formal/src/formal/proofs.rs",
        Why::Operator,
        // `declared` also looks for each specification file a proof includes and reads the one
        // a mutant is made in, `check` reads that one to make the mutant, and `staged_changed`
        // (which `staged` is) copies each of them for Verus.
        &[("declared", 4), ("check", 3), ("staged_changed", 1)],
    ),
    // The graph TLC writes of a run's states: `graph_read_as_written` makes it a pipe in the
    // directory the judge made for the run and reads it while TLC writes it, or, off Linux,
    // reads back the file TLC wrote there once it has ended.
    (
        "crates/formal/src/formal/tlc.rs",
        Why::Output,
        &[("graph_read_as_written", 3)],
    ),
    // The directories a judge makes for its runs, each opened to be locked while it is in use,
    // and the temporary directory swept of those a judge that is gone left behind
    // (`formal::ending`): the judge's own scratch, never a file a document names.
    (
        "crates/formal/src/formal/ending.rs",
        Why::Output,
        &[("locked", 1), ("sweep", 2)],
    ),
    // The high-water mark of the memory a tool the judge runs held: the `VmHWM` line of
    // `/proc/<pid>/status`.
    (
        "crates/formal/src/formal/ending.rs",
        Why::Host,
        &[("high_water_kb", 1)],
    ),
    // The runs of TLC and Apalache a lane keeps (docs/adr/0250), in the directory the operator
    // names: the lists a judgement leaves of what it asked, and the records of runs, each written
    // by a judgement before it under the key it is looked for by.
    (
        "crates/formal/src/formal/kept_runs.rs",
        Why::Output,
        &[("list", 1), ("held", 1), ("read", 1)],
    ),
    // The memory the judge may give TLC: `/proc/self/cgroup`, each `memory.max` up to
    // `/sys/fs/cgroup`, and `/proc/meminfo`.
    (
        "crates/formal/src/formal/tlc.rs",
        Why::Host,
        &[("read_allowed_megabytes", 3)],
    ),
    // The one copy of the operator's modules into a run's scratch, for TLC and Apalache alike,
    // and the look, before it, at each module of the operator's directory that bears the name of
    // one of the semantics the judge carries, and at the head of each module there, for the
    // semantics a module `sce-codegen model` wrote names (docs/adr/0211, D6).
    (
        "crates/formal/src/formal/mod.rs",
        Why::Operator,
        &[
            // The one account of the files a run is staged with, which the copy writes
            // and the store of runs keys a run by (docs/adr/0230, D7).
            ("staged_files", 2),
            ("semantics_problems", 1),
            ("written_against_problems", 2),
        ],
    ),
    // The quantities manifest the operator names, the documents, modules, configurations
    // and recorded runs it declares beside it (ADR 0119).
    (
        "crates/formal/src/formal/quantities.rs",
        Why::Operator,
        &[("runs_of", 1), ("declared", 4), ("check", 1)],
    ),
    // The module a models, quantities or traces manifest declares beside it, and each module it
    // extends there, read for the events from outside it a declaration states: the one reader
    // those judges share.
    (
        "crates/formal/src/formal/outside.rs",
        Why::Operator,
        &[("module_text", 1)],
    ),
    // The modules and configurations of the symbolic runs a models manifest declares beside it
    // (docs/adr/0156, D17).
    (
        "crates/formal/src/formal/symbolic.rs",
        Why::Operator,
        &[("declared", 4)],
    ),
    // The deployments and the schedules the operator names on the command line
    // (`formal schedules`).
    (
        "crates/formal/src/formal/schedules.rs",
        Why::Operator,
        &[("check", 2)],
    ),
    // The documents the operator names on the command line (`formal obligations`), read whole
    // for the kind their root declares before they are parsed, and read first to find the
    // explorations among them, under each of which an invariant's obligations are stated, and
    // the properties documents among them for the statements of two runs they declare.
    (
        "crates/formal/src/formal/obligations.rs",
        Why::Operator,
        &[("derive_written", 2), ("stated_noninterference", 1)],
    ),
    // What the obligation commands (`formal grandfather`, `judge`, `discharge`, `recompute`)
    // are named on the command line: the obligation manifest the base's generator wrote
    // (`--base-obligations`), the hand-written models, proofs and traces manifests, the
    // grandfather list, the executors file and an executor's signing key. The operator's
    // records of a judgement, not documents a document names.
    (
        "crates/formal/src/formal/derived.rs",
        Why::Operator,
        &[("read", 1)],
    ),
    (
        "crates/formal/src/formal/discharges.rs",
        Why::Operator,
        &[("read", 1)],
    ),
    (
        "crates/formal/src/formal/grandfather.rs",
        Why::Operator,
        &[("read", 1)],
    ),
    (
        "crates/formal/src/formal/attestation.rs",
        Why::Operator,
        &[("read_executors", 1)],
    ),
    (
        "crates/formal/src/formal/discharger.rs",
        Why::Operator,
        &[("signing_key", 1)],
    ),
    // The record of an obligation's discharge, read back from the integrator's namespace of
    // the store the executors write them to.
    (
        "crates/formal/src/formal/attestation.rs",
        Why::Output,
        &[("find", 1)],
    ),
    // The allowlist manifest the operator names (`formal allowlist`).
    (
        "crates/facade/formal/allowlist.rs",
        Why::Operator,
        &[("check", 1)],
    ),
    // The work tree an allowlist is read in (docs/adr/0169, D14): the files git tracks there,
    // the first bytes of each to tell a script by its `#!`, the trees it declares and the files
    // of each the pinned generator writes, and the body of each seam its seams manifest declares.
    (
        "crates/facade/formal/allowlist.rs",
        Why::Repository,
        &[
            ("language", 1),
            ("generated", 2),
            ("bodies", 1),
            ("tracked", 1),
        ],
    ),
    // The root a seams manifest is read from (docs/adr/0238, D3), walked for what a unit of the
    // judgement holds: the seam documents of the tree, and the files a tool the judge runs reads
    // of it, those of each package a body is built from and of each directory a C11 body's
    // headers are searched in. Each of those is then read through `confine`, as every document
    // of the manifest is, so the trace of a judgement holds it.
    (
        "crates/formal/src/formal/seams/inputs.rs",
        Why::Repository,
        &[
            ("is_no_source", 4),
            ("files_under", 3),
            // Whether a directory a C11 implementation declares is there.
            ("searched", 1),
            ("recorded", 1),
            ("of", 1),
        ],
    ),
    // The directory of the tools a run of the judge of seams declares (`--tools`,
    // docs/adr/0238, D3), and whether a configuration of cargo's stands above the
    // directory a run is given, where cargo would read it and no input names it.
    (
        "crates/formal/src/formal/tools.rs",
        Why::Installation,
        &[("declared", 1)],
    ),
    (
        "crates/formal/src/formal/tools.rs",
        Why::Host,
        &[("lay_out", 1)],
    ),
    // The archives of the packages of a registry such a run declares (`--crates`), each
    // named by the lock and held to the checksum there.
    (
        "crates/formal/src/formal/seams/packages.rs",
        Why::Operator,
        &[("admitted", 1)],
    ),
    // The `cargo-kani` beside the pinned Kani the toolchain admitted.
    (
        "crates/formal/src/formal/kani.rs",
        Why::Installation,
        &[("admitted", 1)],
    ),
    // The programs beside the pinned CBMC the toolchain admitted.
    (
        "crates/formal/src/formal/cbmc.rs",
        Why::Installation,
        &[("admitted", 1)],
    ),
    // The state space Storm exported into the judge's own scratch (ADR 0119, D4.1).
    (
        "crates/formal/src/formal/storm.rs",
        Why::Operator,
        &[("build", 1)],
    ),
    // The recorded runs of each lane beside the scenarios the operator names (D15).
    (
        "crates/formal/src/formal/replay.rs",
        Why::Operator,
        &[("read_dir", 2)],
    ),
    // The directory a paths run writes its suite into, read to remove each scenario a suite
    // written there before chose and this one does not.
    (
        "crates/formal/src/formal/paths.rs",
        Why::Output,
        &[("write_suite", 2)],
    ),
    // The modules beside the promise module the operator names that it extends or
    // instantiates.
    (
        "crates/formal/src/formal/properties/refinement.rs",
        Why::Operator,
        &[("read_promise", 1)],
    ),
    // A record of a discharged obligation, read back from the store the judge writes them to.
    (
        "crates/formal/src/formal/discharge.rs",
        Why::Output,
        &[("get", 1)],
    ),
    // The name of the machine a record says its obligation was discharged on.
    (
        "crates/formal/src/formal/discharge.rs",
        Why::Host,
        &[("host_name", 1)],
    ),
    // The proofs manifest the operator names.
    (
        "crates/formal/src/formal/tlaps.rs",
        Why::Operator,
        &[("check", 1)],
    ),
    // The standard modules of the pinned Apalache, which a proof of a module that extends
    // them is given, and the z3 the pinned TLAPS bundles beside its tlapm, which the judge
    // runs each obligation's SMT with (docs/adr/0217, D2).
    (
        "crates/formal/src/formal/tlaps.rs",
        Why::Installation,
        // The standard modules of Apalache and those of proofs of TLAPS are each read by
        // the one reader of the `.tla` files of an installed directory.
        &[("modules_in", 1), ("bundled_z3", 1)],
    ),
    // What z3 spent on each obligation, which the solver command the judge gives tlapm
    // writes into a directory of the judge's own run (docs/adr/0217, D2).
    (
        "crates/formal/src/formal/tlaps.rs",
        Why::Output,
        &[("measure", 1)],
    ),
    // The configurations the inductive runs of the operator's manifest name, beside it.
    (
        "crates/formal/src/formal/inductive.rs",
        Why::Operator,
        &[("declared", 1)],
    ),
    // The configuration each Houdini entry of the operator's manifest names, beside it.
    (
        "crates/formal/src/formal/houdini.rs",
        Why::Operator,
        &[("declared_one", 1)],
    ),
    // The tools the judge pins (docs/adr/0146, D3), and the Java runtime TLC and Apalache run on,
    // found and admitted by their digest, and the process's own descriptors a jobserver is named
    // by.
    (
        "crates/formal/src/formal/toolchain.rs",
        Why::Installation,
        &[
            ("sha256_of", 1),
            ("admitted_tlc", 1),
            // The record of the digest the build of the pinned TLC gave its jar.
            ("admit_tlc", 1),
            ("admitted_verus", 2),
            ("admitted_apalache", 1),
            ("admitted_java", 1),
            ("admitted_storm", 1),
            ("admitted_tlaps", 1),
            ("admitted_kani", 2),
            ("admitted_cbmc", 1),
            // Whether each module of the library the pinned Apalache carries is in its
            // directory of standard modules.
            ("missing_library", 1),
            // Whether the pinned Apalache is installed at all, its place a directory.
            ("apalache_modules_in", 1),
            // Whether the tool is there already; the installer it runs otherwise is a
            // script of its own, which this scan does not read.
            ("install_tlc", 1),
            ("install_verus", 1),
            ("install_java", 1),
            ("install_apalache", 1),
            ("install_storm", 1),
            ("install_tlaps", 1),
            ("install_kani", 1),
            ("install_cbmc", 1),
        ],
    ),
    (
        "crates/formal/src/formal/proofs.rs",
        Why::Installation,
        &[("descriptor_is_open", 1)],
    ),
    // The traces manifest the operator names, the recorded runs and the models it declares
    // beside it, and the module and configurations of a symbolic run it declares: read where
    // the manifest is judged, and again where each recorded or observed run is judged.
    (
        "crates/formal/src/formal/traces.rs",
        Why::Operator,
        &[
            ("declared", 1),
            ("check", 1),
            ("symbolic_problems", 3),
            ("model_problems", 2),
            ("arrival_problems", 1),
            ("without_problems", 1),
            ("observed_problems", 3),
            ("apalache_accepts", 1),
            ("judge_recorded", 1),
            ("check_recorded", 2),
            ("check_observed", 2),
        ],
    ),
    // The configuration and the recorded run a door or a link table declares beside the traces
    // manifest: read where the declaration is judged, and again where its run is.
    (
        "crates/formal/src/formal/traces/door.rs",
        Why::Operator,
        &[
            ("door_problems", 1),
            ("handles_problems", 2),
            ("check_handles", 2),
        ],
    ),
    (
        "crates/formal/src/formal/traces/link.rs",
        Why::Operator,
        &[("link_problems", 1)],
    ),
    // The event run and the configuration an `events` entry declares beside the traces
    // manifest, and the modules of the libraries it names beside the manifest's directory: read
    // where the declaration is judged, and again where its run is.
    (
        "crates/formal/src/formal/traces/events.rs",
        Why::Operator,
        &[
            ("library_of", 2),
            ("map_problems", 1),
            ("events_problems", 2),
            ("check_events", 2),
        ],
    ),
    // The file `generate --timings` names, which the run appends its report to: the operator
    // chose it, and a timing is never written into the output tree.
    ("src/timings.rs", Why::Operator, &[("drop", 1)]),
    // The command-line program: what it is given to read, what it writes, and where it is run.
    (
        "crates/commands/src/cli/mod.rs",
        Why::Operator,
        &[
            ("load_deploy_config", 1),
            // The limits file `--limits` names: the numbers the operator's
            // build gives its bounds, read before any document is.
            ("limits_of_run", 1),
            // The deployment `--deploy` names, looked at for whether a machine of it holds
            // strict identifiers before the reader that takes it for what it says reads it.
            ("identifiers_of", 1),
            ("cmd_read_metadata", 1),
            ("cmd_manifest", 1),
            ("read_review_input", 1),
            ("cmd_acceptance_check", 1),
            ("cmd_acceptance_impact", 1),
            ("cmd_acceptance_delta", 1),
            ("cmd_scenarios", 1),
            ("cmd_unresolved", 1),
            ("cmd_expand", 1),
            ("addr2sce_load_symbol_table", 1),
            ("load_sourcemap", 1),
            // The run histories a backend's stress test wrote, named on the
            // command line (`check-queue-history`, `check-broadcast-history`,
            // `check-inbox-history`): records of a run and not documents a
            // document names. Every such command reads them in the one function
            // that judges the files of a kind.
            ("judge_history_files", 1),
            // The replay scenario a command is named: the operator's own
            // argument, as `cmd_scenarios` reads it. (The document a command is
            // named is read through `confine`, so a plan run can answer for a
            // child document it holds in memory.)
            ("replay_scenario", 1),
            // The requests of a `plan-batch` run, named on its command line:
            // each is the arguments of a plan, whose run reads its document
            // through `confine` as any plan does.
            ("cmd_plan_batch", 1),
            // The directory `verify` is given, which a header's `source:` lines are found
            // in: a seed is looked for under the roots the operator named.
            ("anchor_of", 1),
            // The tables a `view eval` run evaluates a view over, named on its
            // command line: the operator's input, not a document a document names.
            ("cmd_view_eval", 1),
        ],
    ),
    (
        "crates/facade/cli/judges.rs",
        Why::Operator,
        &[
            // The verdicts a formal properties run is told were recorded (`--recorded`):
            // the operator's record of a judgement, not a document a document names. It
            // is read inside the judge the arm hands to `judged`, and the nearest `fn`
            // above it is `say_runs`, the nested function that writes what became of each
            // run of TLC, so the scan finds it there. So is the look of `formal grandfather
            // --write` for the list it is named, which it writes afresh where none is there.
            ("say_runs", 2),
        ],
    ),
    (
        "crates/commands/src/cli/mod.rs",
        Why::Output,
        &[
            ("write_to_disk", 1),
            ("remove_generated", 2),
            ("read_generated", 1),
            ("finish_generated_output", 1),
            ("cmd_orchestrate", 1),
            ("clean", 10),
            ("clean_stale", 9),
            ("cmd_verify", 1),
            ("walk", 2),
            // A child the run asked for: a document the run wrote or staged into its output.
            ("generate_child_generations", 1),
            // The date of the stamp a `plan-batch` run has just written,
            // which its answers are dated by.
            ("date_written_now", 1),
        ],
    ),
    (
        "crates/commands/src/cli/mod.rs",
        Why::Installation,
        // `this_program` asks whether the running program is still on disk, to
        // name it as a prerequisite of what it wrote.
        &[("this_program", 1)],
    ),
    (
        "crates/commands/src/cli/mod.rs",
        Why::Repository,
        &[
            ("find_project_root", 1),
            ("read_metadata", 2),
            ("find_scxml", 1),
            ("validates", 1),
            // What a `generate-w3c` run reads: the registry and every file of the
            // checkout's W3C resources directory.
            ("w3c_reads", 3),
        ],
    ),
    (
        "src/forge/drift.rs",
        Why::Operator,
        &[
            ("collect_within", 2),
            // The deployment named on the command line, as `deploy.yaml` of the closure.
            ("read_deploy", 1),
            ("walk", 2),
            ("read_to_string", 1),
            ("observe", 1),
            ("walk_filtered_recursive", 5),
        ],
    ),
    (
        "src/forge/manifest.rs",
        Why::Operator,
        &[("build_manifest", 1), ("collect_scxml_files", 1)],
    ),
    // `verify` hands this the algorithm document the operator names on the command line.
    // The paths `param-bounds` is named on the command line: each file, or each `.scxml`
    // under a directory at any depth (docs/adr/0169, the amendment of 2026-12-17). Each
    // document found, and every one it imports, is read through `confine`.
    (
        "src/forge/param_bounds.rs",
        Why::Operator,
        &[("documents_in", 3)],
    ),
    (
        "crates/emit/src/forge/static_js.rs",
        Why::Operator,
        &[("lower_algorithm_document", 1)],
    ),
    (
        "src/forge/target_plugin.rs",
        Why::Operator,
        &[("parse_target_plugin_yaml", 1)],
    ),
    (
        "src/forge/xsd_validator.rs",
        Why::Installation,
        &[("schema_of", 1)],
    ),
    (
        "crates/emit/src/mesh/deploy.rs",
        Why::Operator,
        &[("parse_deploy", 1)],
    ),
    (
        "crates/emit/src/mesh/vsomeip_config.rs",
        Why::Operator,
        &[("load", 1)],
    ),
];

/// The rule itself: the one source that opens a file directly on purpose.
const THE_RULE: &str = "src/confine.rs";

// ---- reading the sources --------------------------------------------------------------------

/// `source` with its comments, the contents of its strings and of its characters taken out, so that
/// what is left is what the compiler sees as code. Lines are kept, so that a line number is the
/// source's.
fn code_of(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let at = |i: usize| bytes.get(i).copied().unwrap_or(0);
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && at(i + 1) == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if b == b'/' && at(i + 1) == b'*' {
            let mut depth = 1;
            i += 2;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && at(i + 1) == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && at(i + 1) == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push(b'\n');
                    }
                    i += 1;
                }
            }
        } else if b == b'r' && (i == 0 || !is_word(bytes[i - 1])) && {
            let mut j = i + 1;
            while at(j) == b'#' {
                j += 1;
            }
            at(j) == b'"'
        } {
            // A raw string: `r"..."`, `r#"..."#`.
            let mut hashes = 0;
            let mut j = i + 1;
            while at(j) == b'#' {
                hashes += 1;
                j += 1;
            }
            j += 1;
            loop {
                if j >= bytes.len() {
                    break;
                }
                if bytes[j] == b'"' && (0..hashes).all(|k| at(j + 1 + k) == b'#') {
                    j += 1 + hashes;
                    break;
                }
                if bytes[j] == b'\n' {
                    out.push(b'\n');
                }
                j += 1;
            }
            out.extend_from_slice(b"\"\"");
            i = j;
        } else if b == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                if at(i) == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            i += 1;
            out.extend_from_slice(b"\"\"");
        } else if b == b'\'' {
            // A character literal (`'x'`, `'\n'`, one of several bytes), whose quote must not be
            // taken for the start of a string, or a lifetime (`'a`), which is code.
            if at(i + 1) == b'\\' {
                let mut j = i + 2;
                while j < bytes.len() && bytes[j] != b'\'' {
                    j += 1;
                }
                out.extend_from_slice(b"''");
                i = j + 1;
            } else {
                let width = match at(i + 1) {
                    0..=0x7f => 1,
                    0xc0..=0xdf => 2,
                    0xe0..=0xef => 3,
                    _ => 4,
                };
                if at(i + 1) != b'\'' && at(i + 1 + width) == b'\'' {
                    out.extend_from_slice(b"''");
                    i += 2 + width;
                } else {
                    out.push(b);
                    i += 1;
                }
            }
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The lines of `code` before its tests, which have their own files to open: the first
/// attribute at the left margin that compiles what follows for tests alone ([`is_test_only`])
/// and is followed by a module with a body.
fn before_its_tests(code: &str) -> Vec<&str> {
    let lines: Vec<&str> = code.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        if !is_test_only(line.trim_end()) {
            continue;
        }
        let next = lines[at + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !l.is_empty());
        let is_module_with_body = next.is_some_and(|l| {
            let l = l
                .strip_prefix("pub(crate) ")
                .or_else(|| l.strip_prefix("pub "))
                .unwrap_or(l);
            l.starts_with("mod ") && l.trim_end().ends_with('{')
        });
        if is_module_with_body {
            return lines[..at].to_vec();
        }
    }
    lines
}

/// Whether `attribute` compiles what follows for tests alone: `#[cfg(test)]`, or
/// `#[cfg(all(..))]` with `test` among what it joins (a test module that runs on one platform,
/// `#[cfg(all(test, unix))]`).
fn is_test_only(attribute: &str) -> bool {
    attribute == "#[cfg(test)]"
        || attribute
            .strip_prefix("#[cfg(all(")
            .and_then(|rest| rest.strip_suffix("))]"))
            .is_some_and(|joined| joined.split(',').any(|part| part.trim() == "test"))
}

/// One place that opens a file, and the function the scan finds it in.
#[derive(Debug)]
struct Open {
    line: usize,
    function: String,
    text: String,
}

/// The name after the first `fn ` on a line, when there is one.
fn function_on(line: &str) -> Option<String> {
    let mut from = 0;
    while let Some(found) = line[from..].find("fn ") {
        let at = from + found;
        let before_ok = at == 0
            || !line.as_bytes()[at - 1].is_ascii_alphanumeric() && line.as_bytes()[at - 1] != b'_';
        if before_ok {
            let name: String = line[at + 3..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
        from = at + 3;
    }
    None
}

/// Every open in `source`, as `before_its_tests` of its code finds it.
fn opens_in(source: &str) -> Vec<Open> {
    let code = code_of(source);
    let mut function = String::from("<top>");
    let mut found = Vec::new();
    for (row, line) in before_its_tests(&code).into_iter().enumerate() {
        if let Some(name) = function_on(line) {
            function = name;
        }
        if RAW.iter().any(|raw| line.contains(raw)) {
            found.push(Open {
                line: row + 1,
                function: function.clone(),
                text: line.trim().to_string(),
            });
        }
    }
    found
}

/// The sources of the generator and their text, each named from the directory
/// of the package `sce-build` (`src/...`), without the files of the modules only its
/// tests compile: they have their own files to open, as the tests in a source have.
fn sources() -> Vec<(String, String)> {
    let root = common::repository::root();
    let package = root.join("sce-build");
    let mut found: Vec<(String, String)> = common::test_only_modules::compiled_outside_tests(&root)
        .into_iter()
        .map(|source| {
            let name = source
                .path
                .strip_prefix(&package)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            (name, source.text)
        })
        .collect();
    found.sort();
    found
}

// ---- the rule -------------------------------------------------------------------------------

/// What the scan finds wrong with `table` over `sources`: each open that is not listed, and each
/// listed function whose count is not what the scan finds. Both are found in one pass, so that an
/// unlisted open does not hide a count that has gone stale behind it.
fn judged(sources: &[(String, String)], table: &[(&str, Why, Functions)]) -> Judged {
    let mut unlisted = Vec::new();
    // The opens the table covers, by (source, function): how many were found.
    let mut found: std::collections::BTreeMap<(String, String), usize> = Default::default();

    for (name, source) in sources {
        if name == THE_RULE {
            continue;
        }
        for open in opens_in(source) {
            let listed = table.iter().any(|(file, _, functions)| {
                file == name && functions.iter().any(|(f, _)| *f == open.function)
            });
            if listed {
                *found
                    .entry((name.clone(), open.function.clone()))
                    .or_default() += 1;
            } else {
                unlisted.push(format!(
                    "{name}:{} in `{}`: {}",
                    open.line, open.function, open.text
                ));
            }
        }
    }

    let mut wrong = Vec::new();
    for (file, why, functions) in table {
        for (function, count) in *functions {
            let seen = found
                .get(&((*file).to_string(), (*function).to_string()))
                .copied()
                .unwrap_or(0);
            // A function listed under two reasons of one source would be counted for both; a
            // source lists a function once.
            if seen != *count {
                wrong.push(format!(
                    "{file}: `{function}` ({}) is listed with {count} open(s) and has {seen}",
                    why.words()
                ));
            }
        }
    }
    Judged { unlisted, wrong }
}

/// What [`judged`] found: the opens nobody listed, and the listed counts that are not true.
struct Judged {
    unlisted: Vec<String>,
    wrong: Vec<String>,
}

impl Judged {
    /// The one message that says everything that was found, or nothing when the table is true.
    fn failure(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.unlisted.is_empty() {
            parts.push(format!(
                "a file is opened without `confine`, so a document that names it is not held to \
                 the folder a caller confined the generator to. Open it with `confine::exists` / \
                 `confine::read` / `confine::read_to_string`, or, when it is no file of a \
                 document's, list it in this test with the function it is in and why:\n{}",
                self.unlisted.join("\n")
            ));
        }
        if !self.wrong.is_empty() {
            parts.push(format!(
                "listed as a place that opens a file without `confine`, and that is no longer \
                 true of it: correct the list so that it is no longer than what is true, and look \
                 at an open that was added to a function that is listed:\n{}",
                self.wrong.join("\n")
            ));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }
}

#[test]
fn a_place_that_opens_a_file_goes_through_confine_unless_it_is_listed_as_not_a_documents() {
    if let Some(failure) = judged(&sources(), NOT_A_DOCUMENTS).failure() {
        panic!("{failure}");
    }
}

/// An open nobody listed and a listed count that went stale are said in the same failure: the
/// first is not left to hide the second until somebody pays it.
#[test]
fn an_unlisted_open_and_a_stale_count_fail_together() {
    let sources = vec![
        (
            "src/new.rs".to_string(),
            "fn added(p: &Path) {\n    let _ = fs::read(p);\n}\n".to_string(),
        ),
        ("src/old.rs".to_string(), "fn emptied() {}\n".to_string()),
    ];
    let table: &[(&str, Why, Functions)] = &[("src/old.rs", Why::Operator, &[("emptied", 1)])];
    let found = judged(&sources, table);
    assert_eq!(found.unlisted.len(), 1, "{:?}", found.unlisted);
    assert_eq!(found.wrong.len(), 1, "{:?}", found.wrong);
    let failure = found.failure().expect("two things are wrong");
    assert!(failure.contains("src/new.rs:2 in `added`"), "{failure}");
    assert!(
        failure.contains("src/old.rs: `emptied`") && failure.contains("has 0"),
        "{failure}"
    );
    let listed: &[(&str, Why, Functions)] = &[
        ("src/new.rs", Why::Operator, &[("added", 1)]),
        ("src/old.rs", Why::Operator, &[]),
    ];
    assert!(judged(&sources, listed).failure().is_none());
}

#[test]
fn every_source_of_the_generator_is_read_and_the_ones_that_read_documents_are_among_them() {
    // A scan that found no source, or a renamed one, would pass on what it does not find.
    let all = sources();
    let names: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).collect();
    for needed in [
        "src/lib.rs",
        "crates/emit/src/lib.rs",
        "src/parser.rs",
        "src/resolve.rs",
        "src/xinclude.rs",
        "src/template.rs",
        "crates/emit/src/filters.rs",
        "src/forge/import_source.rs",
        "crates/emit/src/forge/static_js.rs",
        "crates/commands/src/cli/mod.rs",
        THE_RULE,
    ] {
        assert!(
            names.contains(&needed),
            "{needed} is not scanned: {names:?}"
        );
    }
    assert!(
        all.len() > 80,
        "{} sources: the scan is cut short",
        all.len()
    );
    // A module only a test build compiles is none of them, though it is a file of its own.
    let of_tests = "crates/emit/src/unreachable_statements.rs";
    assert!(
        common::repository::root()
            .join("sce-build")
            .join(of_tests)
            .is_file(),
        "{of_tests} is no source, so nothing here says that one is passed over"
    );
    assert!(
        !names.contains(&of_tests),
        "{of_tests} is compiled for tests alone and is scanned"
    );
    // Each is read to its end: a cut in the wrong place would leave a few lines.
    for (name, source) in &all {
        let before = before_its_tests(&code_of(source)).len();
        assert!(
            before > 5 || source.lines().count() < 40,
            "{name}: {before} lines are read of {}",
            source.lines().count()
        );
    }
    // And the table names only sources that are there.
    for (file, _, _) in NOT_A_DOCUMENTS {
        assert!(names.contains(file), "{file} is listed and is not a source");
    }
}

// ---- the scan -------------------------------------------------------------------------------

#[test]
fn the_scan_sees_a_code_open_and_not_one_in_a_comment_a_string_or_a_test() {
    let source = r##"
fn code() {
    let a = std::fs::read_to_string(p);
}
// fn a_comment() { std::fs::read(p); }
/* fn nested() { /* inner */ std::fs::read(p); } */
fn text() {
    let s = "std::fs::read(p) and .exists()";
    let t = r#"File::open("x")"#;
}
#[cfg(test)]
mod tests {
    fn only_a_test() { std::fs::read(p); }
}
"##;

    let found: Vec<(String, usize)> = opens_in(source)
        .into_iter()
        .map(|open| (open.function, open.line))
        .collect();

    assert_eq!(found, vec![("code".to_string(), 3)]);
}

#[test]
fn a_quote_in_a_character_does_not_open_a_string_and_a_lifetime_is_code() {
    // The `'"'` would otherwise swallow the lines to the next quote and hide the open between.
    let source = "
fn a<'x>(s: &'x str) -> bool {
    let q = '\"';
    let other = '\u{d55c}';
    std::fs::read(s).is_ok() && s.contains(q) && other != 'a'
}
";

    let found = opens_in(source);

    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].function, "a");
}

#[test]
fn a_test_module_without_a_body_does_not_end_the_part_that_is_read() {
    // `lib.rs` declares test-only modules among its others: `#[cfg(test)] mod name;`.
    let source = "
#[cfg(test)]
mod unreachable_statements;
fn after() { std::fs::read(p); }
#[cfg(test)]
mod tests {
    fn t() { std::fs::read(p); }
}
";

    let found = opens_in(source);

    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].function, "after");
}

#[test]
fn a_test_module_on_one_platform_is_a_test_module_too() {
    // `formal::ending` keeps its tests under `#[cfg(all(test, unix))]`; a conjunction without
    // `test` among its parts, or with `test` inside another of them, is code.
    let source = "
fn before() { std::fs::read(p); }
#[cfg(all(unix, not(test)))]
mod platform {
    fn code() { std::fs::read(p); }
}
#[cfg(all(test, unix))]
mod tests {
    fn t() { std::fs::read(p); }
}
";

    let found: Vec<String> = opens_in(source).into_iter().map(|o| o.function).collect();

    assert_eq!(found, vec!["before".to_string(), "code".to_string()]);
    assert!(is_test_only("#[cfg(all(unix, test))]"));
    assert!(!is_test_only("#[cfg(all(unix, any(test, windows)))]"));
}

#[test]
fn an_open_is_attributed_to_the_nearest_function_above_it() {
    let source = "
fn outer() {
    fn inner() { std::fs::read(p); }
    inner();
}
pub(crate) fn another() -> bool {
    p.exists()
}
";

    let found: Vec<String> = opens_in(source).into_iter().map(|o| o.function).collect();

    assert_eq!(found, vec!["inner".to_string(), "another".to_string()]);
}
