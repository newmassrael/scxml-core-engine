// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The command line of `sce-codegen`: the commands of the generation
//! ([`sce_gen_commands::cli`]) and those of what stands on it, which this crate
//! alone links: the print diagram, the formal judges and the TTCN-3 export.
//!
//! One command line runs them all ([`Program`]): it reads the flags every
//! command is offered, and asks each command which of them apply to it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use clap::{Subcommand, ValueEnum};

use sce_gen_commands::cli::{
    self as generation, cli_exit, current_error_format, current_workspace_root_override,
    document_set_drift_context, emit_generated, ensure_output_dir, finish_generated_output,
    load_requirement_manifest, locate_workspace_root, out_bytes, out_line, out_stream, read_design,
    refuse_argument_flags, registered_lexicons, selected_features, write_if_changed_drift_aware,
    Design, ErrorFormat, Program, WritePolicy, NOT_A_GENERATOR, NOT_PLANNED, RECORDS_NO_READS,
};

use crate::cli_error::CliError;
use crate::generator::with_trailing_newline;

mod diagram;
mod judges;
mod ttcn3;
mod verify;

use diagram::{cmd_diagram, registered_pages, DiagramFormat, SheetOptions};
use judges::{cmd_contract_module, cmd_formal, cmd_model, FormalCommand, ModelText, ReadingArgs};
use ttcn3::{cmd_check_trace, cmd_export_ttcn3};
use verify::cmd_verify_generator;

/// Every command of `sce-codegen`.
#[derive(Subcommand)]
enum Commands {
    /// The commands of the generation, each beside the others in the program's
    /// help.
    #[command(flatten)]
    Generation(generation::Commands),

    /// Draw a statechart as print figures — one SVG per container, the
    /// document's top level and each compound or parallel state — for a
    /// printed specification. Writes `<out>/document.svg` and
    /// `<out>/inside-<state>.svg`, and prints each path written.
    ///
    /// Every transition is described once: numbered on its arrow in the
    /// figure of the state it leaves, with its row in the table under
    /// that figure. Box text is the pseudocode page's own words.
    ///
    /// A document of any other kind (a lookup, a codec, a timer, ...) is
    /// not boxes and arrows, so it is set as the table of every value it
    /// states, field by field, in `<out>/fields-<n>.svg`: nothing the
    /// document says is left off a sheet except where each node was written
    /// in its file. A kind that has a picture (a buffer pool's slots, ...)
    /// also gets it, as `<out>/<picture>.svg` beside the table: the picture
    /// is an aid to reading, the table is the reading.
    ///
    /// With `--format json` the same figures are written as one document,
    /// `<out>/diagram.json` (`schemas/sce-diagram.v1.schema.json`), for a
    /// host that draws them itself: every figure's boxes, arrow paths, label
    /// places, folded compounds, the boxes standing for states of other
    /// figures and the table, each keyed by the document's identifiers as
    /// `annotation-overlay` keys its nodes, so a requirement or a step of a
    /// run joins the element that draws it. The figures are split, fitted and
    /// routed once, by the code that draws the SVG, so both forms of one
    /// document on one page hold the same coordinates.
    ///
    /// ⚠ Exits with `cli/diagram-does-not-fit` when a figure or a table is
    /// larger than the page at `--min-pt`. It is never shrunk below that
    /// size: the minimum is what the reader was promised.
    Diagram {
        /// Document path: a statechart, or a document of any other kind
        document: String,
        /// Directory the files are written into
        #[arg(short, long, value_name = "DIR")]
        out: String,
        /// What is written: `svg`, one picture per figure (and the
        /// checklist and field sheets), or `json`, the figures' model and
        /// geometry as one document, `diagram.json`.
        ///
        /// `json` holds a statechart's figures: a document of another kind,
        /// which is set as tables, and `--manifest`, whose checklist is a
        /// table too, are refused with it as `cli/diagram-unavailable`.
        #[arg(long, value_enum, default_value_t = DiagramFormat::Svg)]
        format: DiagramFormat,
        /// The page each figure has to fit, margins included. `fit` draws
        /// the set on the smallest of A4 portrait, A4 landscape, A3 portrait
        /// and A3 landscape that holds it at `--min-pt`, for a reader with no
        /// paper (a screen); the type is never shrunk, only the paper grows.
        #[arg(
            long,
            value_name = "NAME",
            default_value = "a4-portrait",
            value_parser = registered_pages()
        )]
        page: String,
        /// The smallest type size on the page, in points. Titles are set
        /// one point larger.
        #[arg(long, value_name = "PT", default_value_t = 7.0)]
        min_pt: f64,
        /// Paper kept around every figure, in points, written into each
        /// SVG. It is spent from the page's printable area, so a figure
        /// that fits at `--margin 12` fits the page with that paper around
        /// it. The default, 0, writes exactly what the command always wrote.
        #[arg(long, value_name = "PT", default_value_t = 0.0)]
        margin: f64,
        /// What the figure's own words and the page's words are called.
        #[arg(
            long,
            value_name = "NAME",
            default_value = "en",
            value_parser = registered_lexicons()
        )]
        lexicon: String,
        /// The specification's closed requirement set. Given it, the
        /// command also writes the requirement checklist — every
        /// requirement, its outcome, and where the figures show it — as
        /// `<out>/checklist-<n>.svg`. A requirement no figure shows says
        /// so, which is how a gap in the design becomes visible on paper.
        #[arg(long, value_name = "PATH")]
        manifest: Option<String>,
    },

    /// Export a test suite to TTCN-3 (docs/adr/0091; docs/SCE_TEST_PROFILE.md
    /// §9.5): the suite's types module, `<suite>_Types.ttcn`, the structural
    /// manifest of it, `<suite>_Types.manifest.json`, the behaviour module,
    /// `<suite>.ttcn`, and the correspondence witness of the two modules,
    /// `<suite>.witness.json` (§9.4), written to `--output-dir`.
    ///
    /// `<suite>` is the unit name of the suite's document, its file's stem in
    /// lower snake case. The suite and every document it reaches are first
    /// held to the rules `check` holds them to. Every name the export writes
    /// is a name of the documents, written as it is written: one that is no
    /// TTCN-3 identifier, is a word TTCN-3 reserves, or is one identifier
    /// with another name of its scope is refused (`test-profile/export-name`),
    /// never renamed. Nothing is written until the whole export is computed,
    /// so a refused suite leaves no file.
    ///
    /// The behaviour module imports the types module whole and holds the
    /// port types, the templates, the module parameters, the component types
    /// and their functions, a test case for each test case the suite
    /// executes and the control part that executes them (§9.2, E2 to E15).
    /// Each feature of the suite's feature model is a `modulepar boolean
    /// PICS_<NAME>;` with no default, which the caller sets.
    #[command(name = "export-ttcn3")]
    ExportTtcn3 {
        /// The `test-suite` document.
        scxml: String,
        /// Directory the files are written to.
        #[arg(short, long, default_value = ".")]
        output_dir: String,
        /// Directory the `source-hash` the modules' headers carry is computed
        /// over. Defaults to the suite's directory, as in `generate`.
        #[arg(long)]
        input_root: Option<String>,
        /// Directories searched to resolve `<xi:include>` and `<sce:use>`
        /// fragments by name — same semantics as `generate --include-dir`.
        #[arg(short = 'I', long = "include-dir", value_name = "DIR")]
        include_dir: Vec<String>,
    },

    /// Check a recorded input trace against the test suite it is of, without
    /// running it (docs/SCE_TTCN3_LANE.md §4, §10.2).
    ///
    /// The suite is read as `export-ttcn3` reads it, held to the rules
    /// `check` holds it to with every document it reaches. The trace is read
    /// by the Rust runtime's reader of a trace, and is refused where it is
    /// not JSON, not of the shape `sce-test-trace.v1`, out of the order of its
    /// instants or not its one canonical text (`test-profile/trace-text`),
    /// where it is of another suite or of a test case the suite does not run
    /// (`test-profile/trace-test-case`), and, for each input, where its port
    /// is no system port of the test case's configuration
    /// (`test-profile/trace-port`), its type is not on the `in` list of that
    /// port's type (`test-profile/trace-type`), its value does not belong to
    /// its type (`test-profile/trace-value`), or it holds octets and its type
    /// is no codec type (`test-profile/trace-octets`); for each output, where
    /// its port is no system port, its type is not on the `out` list of that
    /// port's type, or it holds octets of no codec type. It does not decode:
    /// that no codec reads the octets is what the run is to find. Every
    /// refusal is reported, in the words of the runtime's reader, placed in
    /// the trace file with the JSON pointer of what it is about.
    ///
    /// Exit 0 when the trace fits the suite, writing nothing; 1 when it does
    /// not, each refusal a `test-profile/trace-*` record; any other status is
    /// the one `SCE_ERROR_CONTRACT.md` §6 gives the record that says an input
    /// was not read (the suite refused, a file not read, the command line).
    #[command(name = "check-trace")]
    CheckTrace {
        /// The `test-suite` document.
        suite: String,
        /// The trace, a file of `sce-test-trace.v1`.
        trace: String,
        /// Directories searched to resolve the suite's `<xi:include>` and
        /// `<sce:use>` fragments by name — same semantics as
        /// `generate --include-dir`.
        #[arg(short = 'I', long = "include-dir", value_name = "DIR")]
        include_dir: Vec<String>,
    },

    /// The formal judges of every level (docs/adr/0115), run on a manifest
    /// it is given (docs/adr/0146): the TLA+ models a models manifest
    /// declares and the theorems it declares of them, the Verus proofs a
    /// proofs manifest declares, the recorded runs a traces manifest
    /// declares, the schedules a simulation host wrote, the tools they run,
    /// and the installation of those tools.
    ///
    /// A judge prints one line per run and per problem of the declaration,
    /// and leaves through the exit statuses of `SCE_ERROR_CONTRACT.md` §6:
    /// 1 with `formal/declaration` (the manifest is not as the tree is),
    /// `formal/verdict` (a run answered otherwise than declared),
    /// `formal/proof-unsound` (a proof takes a formula on trust) or
    /// `formal/proof-incomplete` (an obligation is not proved),
    /// `formal/allowlist` (a downstream file the allowlist does not accept) or
    /// `formal/import-*` (a module another manifest declares that this one
    /// imports does not resolve, is not declared there, clashes, leads back
    /// to the manifest, or changed since its digest was recorded), 7 with
    /// `formal/no-translation` (a document has no model), and, where nothing
    /// was judged, 15 with `formal/tool-unavailable` (a pinned tool or its
    /// runtime is missing, or is not the one pinned), 16 with
    /// `formal/tool-out-of-memory` (a tool ran out of the memory the judge
    /// gave it, `--memory`) or 17 with `formal/tool-undecided` (a clock ended
    /// a tool before it decided, `--guard`). A judge never fetches a tool;
    /// `formal install` does.
    Formal {
        #[command(subcommand)]
        judge: FormalCommand,
    },

    /// Write a document's model over Appendix D as a TLA+ module on stdout
    /// (docs/adr/0115, D7).
    ///
    /// A document's model is three modules, and each run writes one: the
    /// module, with `--flat` its flat module, with `--timed` its timed
    /// module, or with `--assumptions` the module of its assumptions. A
    /// module is the text of the file TLC and Apalache read it from, named
    /// after it (`<module>.tla`, `<module>Flat.tla`, `<module>Timed.tla`,
    /// `<module>Assumptions.tla`), so stdout holds one module, never two.
    ///
    /// The assumptions module (`<module>Assumptions`, which `--assumptions`
    /// writes) declares the constants a run gives the flat module but the
    /// `<scxml>` element and the events from outside, and assumes the type of
    /// each and the capacities' range; the flat module extends it, and a
    /// theorem of the flat module rests on it alone (docs/adr/0156, D4;
    /// docs/adr/0179).
    ///
    /// The flat module (`<module>Flat`, which `--flat` writes) extends
    /// `docs/formal/DocumentTables.tla` and `docs/formal/Effects.tla`, writes
    /// the tables the generated code is printed from, in the code's numbering
    /// of the transitions, with each condition and block of executable content
    /// as an operator over the datamodel, the event and the configuration, and
    /// is Appendix D evaluated over them ahead of the checker (docs/adr/0156,
    /// D17). The module extends it, instantiates `docs/formal/AppendixD.tla`
    /// with the tables, and checks each of the flat module's steps against
    /// Appendix D's (`Refines`). The timed module (`<module>Timed`, which
    /// `--timed` writes) extends the module, puts the digital clock of
    /// `docs/formal/Clock.tla` beside the flat module's steps, and checks that
    /// with the clock the module still refines Appendix D (`TimedRefines`,
    /// docs/adr/0115, D15). A construct
    /// with no translation into that domain is refused by name, every one of
    /// the document at once, with `formal/no-translation` (exit 7), and no
    /// module is written: never a model of part of the document.
    ///
    /// With `--houdini` it writes, in place of a module, the Houdini entry of
    /// the flat module as JSON (docs/adr/0156, D9): the candidate invariants
    /// the flat module defines, the actions of its `Next`, the operator that
    /// gives every variable a value of its type, and the configuration of the
    /// flat module's name. A models manifest declares it; `formal models
    /// --record` writes the largest inductive subset Houdini finds.
    ///
    /// With `--exploration` each module is written with what the exploration
    /// of the machine names, as the module of its properties is
    /// (docs/adr/0115, D15): the events from outside, the data of each, the
    /// values the deployment supplies, the inputs and the moments of the
    /// turn's instant `_x.now_ms`. A document that reads the instant has a
    /// model only so (docs/adr/0172, D6), and its timed module reads the
    /// instant on its clock.
    Model {
        /// SCXML file path
        scxml: String,
        /// The module's name, which is the name of the file TLC reads it from;
        /// the machine's name when not given.
        #[arg(long)]
        module: Option<String>,
        /// Write the verdict the W3C corpus judges a test by as two properties
        /// of the module: `NeverFails`, the session never ends in the
        /// top-level final state `fail`, and `Passes`, it ends in `pass`.
        #[arg(long)]
        w3c_verdict: bool,
        /// Write the document's second encoding instead, a JANI model Storm
        /// reads (docs/adr/0119, D2), from the same tables as the module; a
        /// document the module refuses is refused the same.
        #[arg(long)]
        jani: bool,
        /// Write the document's flat module instead, the module the model
        /// extends and Apalache reads: Appendix D evaluated over the
        /// document's tables (docs/adr/0156, D17).
        #[arg(long, conflicts_with = "jani")]
        flat: bool,
        /// Write the document's timed module instead, the module with the
        /// digital clock of `docs/formal/Clock.tla` beside the flat module's
        /// steps, which extends the module (docs/adr/0115, D15).
        #[arg(long, conflicts_with_all = ["jani", "flat", "assumptions"])]
        timed: bool,
        /// Write the document's assumptions module instead, the module the
        /// flat module extends: the type of each constant a run gives it and
        /// the range of the capacities (docs/adr/0156, D4).
        #[arg(long, conflicts_with_all = ["jani", "flat", "timed"])]
        assumptions: bool,
        /// Write the Houdini entry of the document's flat module instead, as
        /// JSON (docs/adr/0156, D9): with `--w3c-verdict` the verdict is a
        /// candidate too.
        #[arg(long, conflicts_with_all = ["jani", "flat", "timed", "assumptions"])]
        houdini: bool,
        /// Write the document's self-composed module instead (docs/adr/0151,
        /// D7 and D10): two copies of the module that take the same events
        /// from outside and whose data differ by what a viewer may not read,
        /// with the specification and the invariant of each statement of two
        /// runs. A machine that holds no view with a viewer is refused.
        #[arg(
            long,
            conflicts_with_all = ["jani", "flat", "timed", "assumptions", "houdini"]
        )]
        self_composed: bool,
        /// An event that may come from outside, one flag per event: the
        /// module's table of names holds it, so a manifest's `outside` may
        /// name it (docs/adr/0156, D17), and with `--jani` the configuration's
        /// `Outside` gives it.
        #[arg(long)]
        outside: Vec<String>,
        /// With `--jani`: the most events that come from outside, the
        /// configuration's `MaxOutside`; none when not given.
        #[arg(long, requires = "jani")]
        max_outside: Option<u32>,
        /// Write the model of the variant these features denote, mirroring
        /// `generate --features` (ADR 0057 §6): comma-separated, `--features`
        /// alone for the variant with no feature on, the selection held to
        /// the document's feature model. A model is of one variant: without
        /// it a document that carries feature conditions is refused, naming
        /// the features they name.
        #[arg(long, value_delimiter = ',', num_args = 0.., value_name = "FEATURE")]
        features: Option<Vec<String>>,
        /// The slots the flat module holds the external queue, and the
        /// internal one, in, where fewer than the document's capacity: the
        /// cutoff the document's runs are judged at, which a run that finds
        /// no queue passing it shows (docs/adr/0156, D17). More slots than
        /// the capacity are refused.
        #[arg(long, value_name = "SLOTS")]
        queue_slots: Option<usize>,
        /// The slots the flat module holds the delayed sends in, where fewer
        /// than the document's capacity, as `--queue-slots` holds a queue.
        #[arg(long, value_name = "SLOTS")]
        delayed_slots: Option<usize>,
        /// The exploration document (`sce:kind="exploration"`) of the same
        /// machine, whose events from outside and whose values the model is
        /// given (docs/adr/0115, D15; docs/adr/0172, D6). The machine is read
        /// as the build the exploration names, with its features and the
        /// processors its host serves, so `--outside` and `--features` are
        /// the exploration's. An exploration of another machine, of a
        /// deployment, or that names no variant of a machine written against
        /// a feature model is refused as `formal properties` refuses it
        /// (`formal/declaration`).
        #[arg(
            long,
            value_name = "PATH",
            conflicts_with_all = ["jani", "outside", "features"]
        )]
        exploration: Option<PathBuf>,
        #[command(flatten)]
        reading: ReadingArgs,
    },

    /// Write the contract module of a seam as a TLA+ module on stdout
    /// (docs/adr/0170, D4), or with `--config` the configuration of the run
    /// that explores it.
    ///
    /// The module's states are the seam's abstract state and world state; each
    /// operation is an action whose enabling condition is its precondition,
    /// which chooses its result and the fields its frame lists and leaves
    /// every other field unchanged. The configuration bounds what the
    /// run explores: a byte string over two byte values and lengths up to two,
    /// an integer over the values around zero and the ones the initial values
    /// write. The seam is read and judged as `generate` judges it; a construct
    /// of a contract with no translation is refused by name, and no module is
    /// written. A document that is no seam, and a seam of no abstract state and
    /// no world state, whose contract has no state to explore, is refused.
    ContractModule {
        /// The seam document. Its imports are resolved from beside it, as
        /// `generate` resolves them.
        scxml: String,
        /// Write the configuration of the run that explores the module instead
        /// of the module.
        #[arg(long)]
        config: bool,
        /// Directories searched to resolve `<xi:include>` and `<sce:use>`
        /// fragments by name — same semantics as `generate --include-dir`.
        #[arg(short = 'I', long = "include-dir", value_name = "DIR")]
        include_dir: Vec<String>,
    },

    /// Answer whether this binary was built from the sources in a given
    /// tree.
    ///
    /// Nothing in the C++ build graph produces `sce-codegen` — CMake finds
    /// whatever binary is in `target/` and generates with it — so a build
    /// system has no way to ask that question of the build graph, and this
    /// is where it asks instead. `cmake/SCEFindCodegen.cmake` runs it at
    /// configure time and again as a build-time target, because a source
    /// edit followed by `ninja` does not re-run configure.
    ///
    /// Exits `0` when the binary is current, `20` (`cli/*`) when it is
    /// stale or carries no witness — two distinct codes, since "disagrees
    /// with this tree" and "cannot be checked" have different repairs.
    VerifyGenerator {
        /// Workspace root to check this binary against. Defaults to the
        /// same resolution chain `verify` uses, so an invocation from
        /// anywhere inside the checkout finds it.
        #[arg(long)]
        root: Option<String>,
        /// When the binary is current, print each file of the set its
        /// digest is taken over, one path per line, under the root: what a
        /// build that runs this binary watches, so that it runs again, and
        /// asks again, when a source of the generator changes.
        #[arg(long)]
        list_sources: bool,
    },
}

/// Run `sce-codegen` on this process's arguments ([`generation::start`]).
pub fn main() {
    generation::start::<Commands>();
}

/// What [`main`] does with the process's arguments, done with `arguments`, the
/// program's name first, on the thread it is called on ([`generation::run`]).
pub fn run(arguments: &[OsString]) {
    generation::run::<Commands>(arguments);
}

impl Program for Commands {
    /// What a program of the generation alone prints, and a line `program
    /// <digest>` more, the digest of every source of this one
    /// ([`crate::PROGRAM_SOURCE_DIGEST`]): the `generator` of what the commands
    /// of this crate write.
    fn version() -> &'static str {
        static VERSION: OnceLock<String> = OnceLock::new();
        VERSION.get_or_init(|| {
            format!(
                "{}\nprogram {}",
                generation::VERSION,
                crate::PROGRAM_SOURCE_DIGEST
            )
        })
    }

    fn written_by(&self) -> &'static str {
        match self {
            Commands::Generation(command) => command.written_by(),
            _ => crate::PROGRAM_SOURCE_DIGEST,
        }
    }

    fn plan_refusal(&self, plan_children: bool) -> Option<String> {
        match self {
            Commands::Generation(command) => command.plan_refusal(plan_children),
            _ => Some(NOT_PLANNED.to_string()),
        }
    }

    fn argument_flags_refusal(&self, given: &[(&str, &[String])]) -> Option<CliError> {
        match self {
            Commands::Generation(command) => command.argument_flags_refusal(given),
            _ => refuse_argument_flags(given),
        }
    }

    fn reads_refusal(&self) -> Option<String> {
        match self {
            Commands::Generation(command) => command.reads_refusal(),
            _ => Some(RECORDS_NO_READS.to_string()),
        }
    }

    fn assert_unchanged_refusal(&self) -> Option<String> {
        match self {
            Commands::Generation(command) => command.assert_unchanged_refusal(),
            Commands::Diagram { .. } | Commands::ExportTtcn3 { .. } => None,
            Commands::CheckTrace { .. }
            | Commands::Formal { .. }
            | Commands::Model { .. }
            | Commands::ContractModule { .. }
            | Commands::VerifyGenerator { .. } => Some(NOT_A_GENERATOR.to_string()),
        }
    }

    fn run_the_command(self, error_format: ErrorFormat) {
        run_the_command(self, error_format);
    }
}

/// Run `command`. See each variant of [`Commands`].
fn run_the_command(command: Commands, error_format: ErrorFormat) {
    match command {
        Commands::Generation(command) => command.run_the_command(error_format),
        Commands::Diagram {
            document,
            out,
            format,
            page,
            min_pt,
            margin,
            lexicon,
            manifest,
        } => cmd_diagram(
            &document,
            &out,
            format,
            SheetOptions {
                page: &page,
                min_pt,
                margin_pt: margin,
            },
            &lexicon,
            manifest.as_deref(),
            error_format,
        ),
        Commands::ExportTtcn3 {
            scxml,
            output_dir,
            input_root,
            include_dir,
        } => cmd_export_ttcn3(
            &scxml,
            &output_dir,
            input_root.as_deref(),
            &include_dir,
            error_format,
        ),
        Commands::CheckTrace {
            suite,
            trace,
            include_dir,
        } => cmd_check_trace(&suite, &trace, &include_dir, error_format),
        Commands::Formal { judge } => cmd_formal(judge),
        Commands::Model {
            scxml,
            module,
            w3c_verdict,
            jani,
            flat,
            timed,
            assumptions,
            houdini,
            self_composed,
            outside,
            max_outside,
            features,
            queue_slots,
            delayed_slots,
            exploration,
            reading,
        } => {
            let features = selected_features(features);
            let environment = jani.then(|| crate::formal::document_jani::Environment {
                outside: outside
                    .iter()
                    .map(|event| event.split('.').map(str::to_string).collect())
                    .collect(),
                max_outside: max_outside.unwrap_or(0),
            });
            let text = match &environment {
                Some(environment) => ModelText::Jani(environment),
                None if flat => ModelText::Flat,
                None if timed => ModelText::Timed,
                None if assumptions => ModelText::Assumptions,
                None if houdini => ModelText::Houdini,
                None if self_composed => ModelText::SelfComposed,
                None => ModelText::Module,
            };
            let slots = crate::formal::document_model::Slots {
                events: queue_slots,
                delayed: delayed_slots,
            };
            match exploration {
                // docs/adr/0172, D6: the machine as the build the exploration
                // names, given what the exploration names, as the properties
                // judge reads the two.
                Some(exploration) => {
                    use crate::formal::properties::{read_explored, Unread};
                    let explored =
                        read_explored(Path::new(&scxml), &exploration, reading.reading())
                            .unwrap_or_else(|unread| match unread {
                                Unread::Document(refused) => {
                                    error_format.emit_and_exit(&*refused, "SCXML parse error: ")
                                }
                                Unread::Formal(err) => error_format.emit_and_exit(&err, ""),
                            });
                    let named = &explored.exploration.model;
                    let manifest = explored.exploration.path.display().to_string();
                    cmd_model(
                        &scxml,
                        &explored.machine.model,
                        crate::formal::document_model::Options {
                            module: module.as_deref(),
                            w3c_verdict,
                            events: &named.outside,
                            wired: &[],
                            slots,
                            given: crate::formal::document_model::Given {
                                manifest: &manifest,
                                payloads: &named.payloads,
                                deployed: &named.deployed,
                                sampled: &named.sampled,
                                origins: &named.origins,
                                decoded: &named.decoded,
                            },
                            originated: false,
                            children: false,
                            product: None,
                        },
                        text,
                        error_format,
                    )
                }
                None => {
                    // The model the generator receives, of the variant
                    // `--features` selects where it is given, read under what
                    // the build is given and with the sends `--host-processor`
                    // makes the host's, so the tables are the ones its code is
                    // printed from.
                    let model = crate::formal::document_model::read_document(
                        &scxml,
                        reading.reading().with_features(features.as_deref()),
                    )
                    .unwrap_or_else(|e| error_format.emit_and_exit(&e, "SCXML parse error: "));
                    cmd_model(
                        &scxml,
                        &model,
                        crate::formal::document_model::Options {
                            module: module.as_deref(),
                            w3c_verdict,
                            events: &outside,
                            wired: &[],
                            slots,
                            given: crate::formal::document_model::Given::default(),
                            originated: false,
                            children: false,
                            product: None,
                        },
                        text,
                        error_format,
                    )
                }
            }
        }
        Commands::ContractModule {
            scxml,
            config,
            include_dir,
        } => cmd_contract_module(&scxml, config, &include_dir, error_format),
        Commands::VerifyGenerator { root, list_sources } => {
            cmd_verify_generator(root.as_deref(), list_sources, error_format)
        }
    }
}
