// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// sce-gen-emit — what the generator prints of a document (docs/adr/0245): the
// printers of every language, the mesh, the records of a design and of a run,
// and the entries that generate. It stands on the core (`sce-gen-core`), whose
// names its root gives on, so a path `crate::forge::x` names what it names in
// the core. The library `sce-build` gives all of it on, and is what a consumer
// names: `sce_build::compile_scxml` is this crate's `compile_scxml`.

// This is an internal crate of the generator, and its documentation is built with
// `--document-private-items`: a link to a private item is navigation its
// readers follow, not a broken link. The package takes its lints from the
// workspace (`[lints] workspace = true`), so this attribute is the one place
// the crate can say so.
#![allow(rustdoc::private_intra_doc_links)]

// For `checkout_file!`, which a printer compiles a file of the checkout in by:
// the copy is the one this crate's build script makes.
#[macro_use]
extern crate sce_gen_core;

pub use sce_gen_core::*;

// A module whose file opens with `//!` documentation is summarized here in a
// plain `//` comment, not in `///`: rustdoc reads an outer `///` and the
// module's `//!` as one documentation and resolves the links of both from
// this file, where the module's own names are not in scope.

// What a person accepted — a manifest revision, a variant and every file
// the design was read from — pinned so its authority can lapse.
// Requirement-closure RFC §8.3.
pub mod acceptance_record;
// What a requirement's evidence depends on, as a closure over the IR
// rather than the nodes carrying its id — Requirement-closure RFC §7a.
pub mod acceptance_report;
// A module of the core whose name also gives what stands above it: a caller of
// `sce_build::analyzer::analyze` names one path, whichever crate holds it.
pub mod analyzer {
    pub use crate::statechart_analysis::{
        analyze, can_generate_carried_children, can_generate_static,
    };
    pub use sce_gen_core::analyzer::*;
}
// What a diagram must be told to draw the annotation family, carrying
// the acceptance report's own closure rather than a second derivation
// of it — NL→IR closure ledger row G2.
pub mod annotation_overlay;
// What a specification owner configures about how a design is authored
// for them — read from a file beside the specification, enforced the same
// way for every entry point, and pinned by an acceptance record.
pub mod authoring_profile;
// The linearizability checker for broadcast-log histories and the JSON form
// a backend's stress run writes one in (RFC §synth-5-S, ADR 0062 §5). Here, and not in a
// backend's tests, so `sce-codegen check-broadcast-history` judges the
// history of every backend.
pub mod broadcast_history;
pub mod conformance;
// The documents of one design, as the requirement and acceptance commands
// read them: the named ones, and with `--with-imports` what they reach.
pub mod design_set;
// What a statechart presents to the outside (events it takes, events it sends
// out, states, data) and whether that is the interface its owner accepted. The
// generate manifest carries it, a driver copies it into the observation trace,
// and the scenario judge compares the two.
pub mod design_surface;
pub mod ecmascript_acceptance;
pub mod filters;
// The kinds beside the statechart, as far as they are printed; the core's module
// of this name gives the rest.
pub mod forge;
pub mod formatter;
pub mod generator;
pub mod gui_structure;
pub mod kotlin;
// What the templates compiled into the generator say of a backend.
pub mod language_templates;
// The stdout manifest wire surface — the single JSON line
// `sce-codegen` writes on success. Shape, schema-file lockstep, and
// instance validation live together here; `SCE_ERROR_CONTRACT.md` §10
// carries the prose contract.
pub mod manifest;
pub mod mesh;
// The observed run: what was seen of a chart at its boundary, the events it
// was given, the calls it made and the events it sent out (docs/adr/0190),
// which `sce-codegen formal traces` judges against the document's model.
pub mod observed_run;
// What a design the product accepts still leaves to a person — open
// questions, assumed values, a parent it needs, a processor the host must
// serve — written once for the acceptance report, the manifest's `open`
// and the acceptance record.
pub mod open_matters;
// What each output of a generation is generated from (ADR 0094 section 4): a
// unit's own documents, and what a document set's compile read for it of the
// other members, which its header names.
pub mod output_reads;
// The surface a page is written against (docs/adr/0117, D7): a JavaScript
// module and its TypeScript declaration of the events a statechart takes and
// the snapshot it publishes, written by `sce-codegen surface`.
pub mod page_surface;
// The linearizability checker for queue histories and the JSON form a
// backend's stress run writes one in (RFC §synth-5-P, verification layer 2).
// Here, and not in a backend's tests, so `sce-codegen check-queue-history`
// judges the history of every backend.
pub mod queue_history;
// As `analyzer` above.
pub mod reader_names {
    pub use crate::statechart_analysis::emitted_members;
    pub use sce_gen_core::reader_names::*;
}
// The closed requirement set a document is measured against, and the
// set comparison it makes possible — Requirement-closure RFC ①.
pub mod requirement_manifest;
// Several manifests at once, so a claim pointing OUT of one document
// can be judged — Requirement-closure RFC §5.2e/§5.2f.
pub mod requirement_set;
// The verbatim sentences a manifest deliberately does not carry, read
// from a file that is never committed — Requirement-closure RFC §7a.
pub mod requirement_sidecar;
// Per-node `sce:req` requirement-annotation NDJSON emit.
// Drives the `sce-codegen requirements` CLI subcommand for
// downstream req-coverage tooling.
pub mod requirements_report;
// The template tree such a run reads, a file and a directory of it at a time.
pub mod run_time_templates;
// The run trace: the one JSON form every lane's trace port writes a run of a
// machine in, as the steps of Appendix D it took (docs/adr/0115, D4 and D8).
// Here, and not in a runtime, so `sce-codegen formal traces` reads the run of
// every lane.
pub mod run_trace;
// What a played example says about the requirement it names: a `shall_not`
// whose every scenario passed leaves `needs-scenario` for `scenario-passed`,
// and a failed scenario moves the requirement to `scenario-failed`.
pub mod scenario_closure;
// What an engine driver observed running a scenario set, and the judgement
// of it against what the scenarios expect: pass, fail, not judged.
pub mod scenario_judge;
// The engine-neutral scenario every backend's driver replays against a
// generated machine: the members it may carry, the rules between them, and the
// names it uses held to the machine's document.
pub mod scenario_replay;
// Examples of what a specification says a machine does, in the owner's
// words: the file format, and whether a set of them is usable. The
// evidence column `Outcome::NeedsScenario` is waiting for.
pub mod scenario_set;
// What `sce-codegen source-hash` prints: the `source-hash` generation writes
// into the drift header of some documents' files, with the closure it is the
// digest of (docs/adr/0218).
pub mod source_hash;
// The analysis of a statechart, handed what its generator adds beside the templates.
pub mod statechart_analysis;
// Compile-time registry of the Jinja2 template tree, derived from
// `tools/codegen/templates/` by `build.rs`. Serves callers with no
// filesystem (WASM) from the same tree the filesystem loader walks.
pub mod template_registry;
// The transition table, which is also the trace table —
// Requirement-closure RFC ②.
pub mod transition_table;
// The statements of a generated source that follow a statement which ended
// their list — what a compiler reports as unreachable code — read the same
// way for every language SCE emits. The crate compiles it only for its own
// tests, which hold every backend's statechart templates to writing none.
#[cfg(test)]
mod unreachable_statements;
pub mod w3c_dist_manifest;
/// W3C SCXML statechart conformance registry — which upstream tests this
/// repository runs and which harness each needs. Read by
/// `generate-w3c` and enumerated by `list-fixtures`, replacing the
/// regex over `tests/CMakeLists.txt` that made the build script the
/// source of truth.
pub mod w3c_registry;
/// Identity and packaging of an emitted W3C conformance suite — the
/// name its generated tests use to reach it, and the harness sources
/// that travel with a tree written outside this repository. Read by
/// `generate-w3c` when `--output-dir` names a root of the caller's own.
pub mod w3c_suite;

/// How far from this crate's manifest a test finds the package's fixtures: the
/// one rule each crate of the generator counts by.
#[cfg(test)]
#[path = "../../../tests/common/directory_above.rs"]
mod test_directory;
/// The directory of the package `sce-build`, which holds the fixtures a unit
/// test reads and stands at the root of the checkout, as the root of the core
/// says (docs/adr/0245, D7). This crate's manifest stands in `crates/emit` of
/// it.
#[cfg(test)]
pub(crate) const PACKAGE_DIR: &str =
    test_directory::directory_above(test_directory::directory_above(env!("CARGO_MANIFEST_DIR")));
/// What this crate's build script may tell cargo, held to by the rule the
/// integration tests hold the one of `sce-build` to.
#[cfg(test)]
#[path = "../../../tests/common/build_instructions.rs"]
mod test_build_instructions;
/// How a unit test installs an executable stand-in it is about to run — the
/// integration tests' `common::executable`, included here by path so both
/// halves of the crate's tests share the one installer and the race it
/// closes (see that file).
#[cfg(test)]
#[path = "../../../../sce-repository-tests/src/executable.rs"]
mod test_executable;
/// How the tests of the crates that spell a name hold a spelling to the folds
/// (docs/adr/0213, D9): one source, included by each.
#[cfg(test)]
#[path = "../../../tests/common/folds.rs"]
mod test_folds;
/// What a unit test reads of a decision record: one source, included by each
/// crate whose tests read one.
#[cfg(test)]
#[path = "../../../tests/common/records.rs"]
mod test_records;

pub use crate::compile_options::{
    BoundedCollectionResolution, BroadcastLogElementFacts, BroadcastLogResolution,
    CachePlatformInfo, DesignLints, ElementFieldSchema, ForgeCompileOptions, QueueResolution,
    SetInstance,
};
pub use crate::document_source::{
    classify_document, load_forge_source, DocumentLabel, LoadedForgeSource,
};
use crate::driver_headers::resolve_driver_refs;
pub use crate::driver_headers::resolve_driver_refs_with_root;
use crate::forge::algorithm_judgement::judge_algorithm_body;
pub use crate::forge::error::CompileError;
use crate::forge::imported_codec::{
    codec_arm_documents, codec_empty_arms, codec_is_borrowed_recursive,
    codec_may_read_to_end_recursive, codec_says_inputs_by_extent,
    codec_source_can_refuse_recursive, sized_codec, sized_codec_held, with_resolved_import_codec,
    UnresolvedImports,
};
use crate::forge::stateless_function::discover_stateless_signature;
use crate::generator::LanguageTemplates;
pub use crate::inline_child::{
    inline_child_label, inline_child_provenance, INLINE_INVOKE_PATH_SEPARATOR,
};
pub use crate::pipeline::Pipeline;
pub use crate::run_time_templates::GENERATOR_RUN_TIME_DIGEST;
/// Where a machine a document carries was written, which places every record
/// raised against it ([`carried_children`]).
pub use model::CarriedOrigin;
use model::SCXMLModel;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Result of the parse-phase: the analyzed SCXML model plus the
/// canonical paths of every external file the preprocessor consumed.
///
/// `preprocessor_deps` is collected by [`parser::SCXMLParser::parse_file`]
/// from the XInclude + `sce:template` expanders and surfaces here so
/// every codegen-side entry point can attach the same dep set to its
/// emitted [`generator::GeneratedOutput`] — single source of truth for
/// build-system rerun invalidation. Empty after `parse_string` (no fs
/// access).
pub(crate) struct ParsedSCXML {
    pub model: SCXMLModel,
    pub preprocessor_deps: Vec<std::path::PathBuf>,
}

/// Parse, analyze, and validate an SCXML file for static code generation.
/// SCE Forge inline kinds are extracted during parsing (single XML pass).
///
/// Returns `Located<ForgeError>` so parser and analyzer failures
/// travel through the typed wire contract end-to-end; the public
/// String-returning wrappers (`compile_scxml_to_string`,
/// `compile_from_string`, `compile_scxml_lang`) shim at their own
/// boundary because WASM/JS callers marshal only strings. See the
/// `CompileError` alias below — keeping this signature on the typed
/// side eliminates mid-function stringification.
///
/// The returned [`ParsedSCXML`] carries `preprocessor_deps` so callers
/// can attach the dep set to their codegen output. Discarding the
/// deps (e.g. in the `compile_scxml_to_string` shim that does not
/// have an output struct to populate) is legal but consumers that
/// drive Cargo / depfile sinks MUST forward them — see
/// [`generator::GeneratedOutput::deps`] for the canonical surface.
///
/// `include_dirs` is the search path the document's preprocessors resolve a
/// fragment on (`--include-dir`), and `features` the selection the document
/// is read through (ADR 0057 §6): the parse reads the variant it denotes.
/// `None` reads the document as written.
fn compile_model(
    scxml_path: &str,
    include_dirs: &[PathBuf],
    features: Option<&[String]>,
    lints: DesignLints,
) -> Result<ParsedSCXML, CompileError> {
    let mut parser = statechart_parser(include_dirs, features);
    let mut model = parser.parse_file(scxml_path)?;
    judge_statechart(&mut model, scxml_path, scxml_path, lints.asked())?;
    // No provenance root: the library entry points record the path their
    // caller named, which is the same default the CLI uses without
    // `--source-root`. A caller that wants a different spelling controls
    // it by choosing the string it passes here — the one thing the
    // recorded path must never depend on is the process working
    // directory. See [`header_source_path`].
    resolve_source_path(&mut model, scxml_path, None);
    let preprocessor_deps = parser.preprocessor_deps().to_vec();
    Ok(ParsedSCXML {
        model,
        preprocessor_deps,
    })
}

/// The parser a run reads a statechart of its own with: its preprocessors
/// resolve a fragment on `include_dirs` (`--include-dir`) after the
/// document's own directory, and it reads the variant `selection` denotes
/// (ADR 0057 §6), or the document as written for `None`. The one place the
/// two are put together, so the document a run is handed, a member of a set,
/// a variant of a product line and the document of another machine of a
/// deployment ([`DocumentReading`]) are read alike.
pub fn statechart_parser(
    include_dirs: &[PathBuf],
    selection: Option<&[String]>,
) -> parser::SCXMLParser {
    let parser = parser::SCXMLParser::new().with_include_dirs(include_dirs.to_vec());
    match selection {
        Some(features) => parser.with_features(features.to_vec()),
        None => parser,
    }
}

/// How a run reads the statecharts it is not handed and reads all the same:
/// the document of another machine of its deployment, which the checks of
/// its machine's transport read ([`compile_mesh_transport`]: the receivers
/// of its sends, the journals it follows, the machines its `<invoke>`s reach).
///
/// Such a document is read as the run reads its own. One the run holds
/// ([`Self::held`]) is that model, in the variant the run read it in, and is
/// not parsed again. Any other is parsed by its path
/// ([`parser::SCXMLParser::parse_file_text`]), so its imports and its
/// fragments resolve from its own directory, its fragments also through the
/// run's include directories, and in the variant the run's selection of
/// features denotes when it is written against a feature model
/// ([`member_selection`]), as a member of a set is read.
///
/// `generate --deploy` reads through its own include directories and
/// selection and holds nothing; `orchestrate --deploy` ([`compile_set`])
/// through the set's, holding every statechart of the set. The default reads
/// with neither and holds nothing.
#[derive(Clone, Copy, Default)]
pub struct DocumentReading<'a> {
    /// The search path a document's preprocessors resolve a fragment on
    /// (`--include-dir`).
    pub include_dirs: &'a [PathBuf],
    /// The selection of features the run is generated under (`--features`,
    /// ADR 0057 §6); `None` for none.
    pub features: Option<&'a [String]>,
    /// The statecharts the run has read already, each under the path it read
    /// it from: the members of a set, as the set compiled them.
    pub held: &'a [(PathBuf, SCXMLModel)],
    /// Where every document handed out ([`Self::held`], [`Self::parse`]) is
    /// recorded, for a run that heads an output by what its compile read: a
    /// document set for each statechart, and `generate --deploy` for its one
    /// machine, record the documents of the other machines its deployment's
    /// mutations and its transport read (ADR 0094 section 4,
    /// [`output_reads`]). `None` records nothing.
    pub reads: Option<&'a output_reads::DocumentReads>,
}

impl<'a> DocumentReading<'a> {
    /// The statechart the run holds of the document `path` names, if it holds
    /// it. Two spellings of one document are one ([`confine::canonicalize`]):
    /// a deployment names a machine's document beside the deploy file, and a
    /// set holds it under the path its caller named.
    pub fn held(&self, path: &Path) -> Option<&'a SCXMLModel> {
        let (_, model) = held_statechart(self.held, path)?;
        self.record(path);
        Some(model)
    }

    /// Parse `text`, the document at `path`, as the run parses a document of
    /// its own: by its path, through the run's include directories, in the
    /// variant the run's selection denotes when the document is written
    /// against a feature model.
    pub fn parse(&self, text: &str, path: &Path) -> Result<SCXMLModel, CompileError> {
        self.record(path);
        let selection = member_selection(path, self.include_dirs, self.features)?;
        statechart_parser(self.include_dirs, selection.as_deref())
            .parse_file_text(text, &path.to_string_lossy())
    }

    /// Record that the run read the document `path` names, where it records.
    pub fn record(&self, path: &Path) {
        if let Some(reads) = self.reads {
            reads.record(path);
        }
    }
}

/// The entry of `held` that holds the statechart of the document `path`
/// names: the path it was read from and its model. Two spellings of one
/// document are one ([`one_spelling`]).
fn held_statechart<'m>(
    held: &'m [(PathBuf, SCXMLModel)],
    path: &Path,
) -> Option<&'m (PathBuf, SCXMLModel)> {
    let wanted = one_spelling(path)?;
    held.iter()
        .find(|(held, _)| one_spelling(held).is_some_and(|held| held == wanted))
}

/// The one spelling of a document that is there to read, which two names of it
/// compare equal in: of a document of the standard library its folded name, of
/// a file its canonical path ([`forge::stdlib::identity`]). `None` for a file
/// that is neither on disk nor held in memory, which is no document yet.
fn one_spelling(path: &Path) -> Option<String> {
    (forge::stdlib::names_standard(path) || confine::canonicalize(path).is_ok())
        .then(|| forge::stdlib::identity(path))
}

/// Parse SCXML content string, analyze and validate (no filesystem).
/// SCE Forge inline kinds are extracted during parsing (single XML pass).
fn compile_model_from_string(
    scxml_content: &str,
    scxml_name: &str,
) -> Result<SCXMLModel, CompileError> {
    let mut parser = parser::SCXMLParser::new();
    let mut model = parser.parse_string(scxml_content, scxml_name)?;
    judge_statechart(&mut model, "", scxml_name, true)?;
    Ok(model)
}

/// The judgements a parsed statechart is held to before it is lowered, in the
/// order their diagnostics outrank each other: the analyzer's pass, the
/// static-generation preconditions, the transition function's purity, the
/// design-time lints when `lint` asks for them (the truth of each
/// `sce:unhandled` declaration when it does not, which is not a lint), and
/// the IR provenance guard.
///
/// One sequence for every route that holds a model to them — the library's
/// `compile_model*` and the check of every variant of a product line
/// ([`check_every_variant`]) — so a variant is judged by exactly what the
/// document is. `analyzed_as` is the path the analyzer reads beside the
/// document (empty for a model parsed from a string); `source` labels the
/// diagnostics.
///
/// The provenance guard (SCE Protocol-Synthesis RFC §synth-5-O) runs after
/// the analyzer, so synthesised IR additions are visible, and before a
/// caller populates the template-visible source path, so a `None` cannot
/// leak through to the marker-emitting templates: it fires
/// `traceability/scxml-line-range-missing` when a node eligible for SCE-MAP
/// marker emission carries `source_location: None` — a codegen-internal
/// invariant, no author repair. See `forge::provenance` for the scope.
pub fn judge_statechart(
    model: &mut SCXMLModel,
    analyzed_as: &str,
    source: &str,
    lint: bool,
) -> Result<(), CompileError> {
    analyzer::analyze(model, analyzed_as);
    guard_static_generatable(model, source)?;
    refuse_impure_transition_function(model, source)?;
    if lint {
        lint_statechart(model, source)?;
    } else if let Some(untrue) = unhandled_declaration_findings(model, source)
        .into_iter()
        .next()
    {
        // Not a lint, so judged whether or not the lints are asked, as the
        // single-document routes judge it; the lints judge it first of theirs.
        return Err(untrue);
    }
    forge::provenance::validate_emission_provenance(model, source)?;
    Ok(())
}

/// Hold every variant of a product line to what the document is held to
/// (ADR 0057 §5, the product-only class): each distinct variant other than the
/// document itself is parsed through its selection and judged by
/// [`judge_statechart`]. `model` is the parsed document, whose own judgement
/// is the caller's; a document that carries no condition has one variant and
/// is answered at once.
///
/// The first variant refused is reported as
/// `validation/feature-variant-ill-formed`, at the position the inner refusal
/// names — the variant's positions are the source's — with the least
/// configuration that denotes the variant and the inner record's code.
/// Variants are tried smallest first, so the configuration named is the
/// least one that shows a refusal.
pub fn check_every_variant(
    model: &SCXMLModel,
    scxml_path: &str,
    include_dirs: &[std::path::PathBuf],
    lint: bool,
) -> Result<(), CompileError> {
    use forge::diagnostic::ToDiagnostics;
    let Some(line) = model.product_line.as_ref().filter(|line| line.is_gated()) else {
        return Ok(());
    };
    for configuration in line.variants() {
        // The variant with every gate present is the document itself.
        if line
            .gates()
            .iter()
            .all(|gate| gate.effective.holds_in(&configuration))
        {
            continue;
        }
        let names: Vec<String> = line
            .model()
            .names_of(&configuration)
            .map(str::to_string)
            .collect();
        let mut parser = statechart_parser(include_dirs, Some(names.as_slice()));
        let judged = parser
            .parse_file(scxml_path)
            .and_then(|mut variant| judge_statechart(&mut variant, scxml_path, scxml_path, lint));
        let Err(inner) = judged else {
            continue;
        };
        let record = inner
            .to_diagnostics()
            .into_iter()
            .next()
            .expect("a refusal is at least one record");
        let mut refusal = forge::error::Located::new(
            forge::error::ValidationError::FeatureVariantIllFormed {
                witness: names,
                code: record.code.as_str().to_string(),
                message: record.message.clone(),
                actual: record.actual.clone(),
                inner_id: record.id.clone(),
            }
            .into(),
            inner.location.file.clone(),
            inner.location.line,
            inner.location.col,
        );
        for site in inner.related() {
            refusal = refusal.related_to(site.clone());
        }
        return Err(refusal);
    }
    Ok(())
}

/// Whether the document at `path` is written against a feature model (ADR
/// 0057 §2): whether the document its parse reads, its preprocessors expanded
/// with `include_dirs`, imports one
/// ([`product_line::imports_a_feature_model`]). A standard document
/// (`sce:std/...`) is read from the library this generator embeds.
///
/// The one judgement every run over a set of documents makes of a member
/// before it hands the member the set's selection of features
/// ([`member_selections`]): `generate --with-imports`, `orchestrate` and
/// `check` over a set all ask it here. A document that cannot be read or
/// expanded is refused here, with the refusal its read gives it.
pub fn written_against_a_feature_model(
    path: &Path,
    include_dirs: &[PathBuf],
) -> Result<bool, CompileError> {
    let loaded = load_forge_source(path, include_dirs)?;
    Ok(product_line::imports_a_feature_model(loaded.text()))
}

/// The selection of features a set of documents is given (`--features`, ADR
/// 0057 §6), as each of `members` reads it: the selection itself for a member
/// written against a feature model ([`written_against_a_feature_model`]), and
/// `None` for every other, which is read as written: the feature model
/// itself, a forge document, a statechart that imports no model. One entry per
/// member, in order; every entry is `None` when `features` is.
///
/// The selection is the set's, and it names one configuration of the one build
/// the set is generated for (§2: a build's features are the product line's).
/// So a member written against a model holds the whole selection to its own
/// model, as `generate --features` holds it for that member alone: a name its
/// model does not declare is refused there
/// (`validation/feature-selection-undeclared`), never dropped for that
/// member. Two members written against two models are generated together
/// only under a selection both models admit, and each member's variant is the
/// one it has when it is generated alone with the same flags, whatever else
/// the set holds.
///
/// A selection that no member reads selects nothing, which is the author's
/// mistake and not a build: it is refused,
/// `validation/feature-selection-without-model`, located at `set`, the
/// document the set is named by.
pub fn member_selections(
    members: &[&Path],
    include_dirs: &[PathBuf],
    features: Option<&[String]>,
    set: &str,
) -> Result<Vec<Option<Vec<String>>>, CompileError> {
    let Some(features) = features else {
        return Ok(vec![None; members.len()]);
    };
    let selections = members
        .iter()
        .map(|member| member_selection(member, include_dirs, Some(features)))
        .collect::<Result<Vec<_>, _>>()?;
    if selections.iter().all(Option::is_none) {
        return Err(forge::error::Located::new(
            forge::error::ValidationError::FeatureSelectionWithoutModel {
                features: features.to_vec(),
            }
            .into(),
            set,
            None,
            None,
        ));
    }
    Ok(selections)
}

/// The selection of features `features` as the document at `member` reads it
/// (ADR 0057 §6): the selection itself when the document is written against a
/// feature model ([`written_against_a_feature_model`]), and `None`, the
/// document as written, for any other or when `features` is `None`. The rule
/// [`member_selections`] applies to each member of a set, and
/// [`DocumentReading`] to a document of the deployment the run reads.
pub fn member_selection(
    member: &Path,
    include_dirs: &[PathBuf],
    features: Option<&[String]>,
) -> Result<Option<Vec<String>>, CompileError> {
    let Some(features) = features else {
        return Ok(None);
    };
    Ok(written_against_a_feature_model(member, include_dirs)?.then(|| features.to_vec()))
}

/// Design-time statechart lints, in the order their diagnostics
/// outrank each other. Single ordered list so the library entry
/// points and `sce-codegen --lint` cannot drift apart — the CLI
/// re-implements parse → analyze → generate and would otherwise have
/// to duplicate this sequence to offer the same checks.
///
/// **These reject legal SCXML.** Every rule here flags a document that
/// the W3C algorithms accept and an Interpreter would run; what it
/// asserts is design-time intent, not validity. The W3C IRP corpus is
/// the proof: `resources/278` declares a state whose only purpose is
/// to host a datamodel read from outside its lexical scope,
/// `resources/576` declares a state that must stay unentered for the
/// test to mean anything, and `resources/355` distinguishes
/// document-order default entry by leaving its second state dead.
/// That is why the lints are opt-in on the CLI (`--lint`) rather than
/// part of `analyzer::can_generate_static`, which carries only the
/// rules a document must satisfy to be lowered at all.
///
/// Ordering rationale: reachability first, because an orphan region is
/// the structural root cause that the two behavioural walkers would
/// otherwise report as a consequence; exhaustiveness before guard
/// analysis, because a missing sibling handler explains a guard that
/// looks dead.
///
/// The first of [`lint_statechart_findings`], so a library caller whose
/// result carries one error rejects on exactly the record the CLI lists
/// first.
pub fn lint_statechart(model: &model::SCXMLModel, source: &str) -> Result<(), CompileError> {
    lint_statechart_findings(model, source)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Every design-time lint finding, in the order [`lint_statechart`]
/// documents: all of reachability's, then exhaustiveness's, then guard
/// analysis's, then recording interception's, then discarded self-sends',
/// then unreadable send delays', each in document order.
///
/// All six run whatever the first finds. The ordering rationale above
/// is about which record an author reads FIRST, not about which walkers
/// may run: an orphan region and an unrelated always-false guard are two
/// repairs, and stopping at the first cost the author a build round per
/// finding (SCE_ERROR_CONTRACT.md §1 already lets one run carry several
/// records).
pub fn lint_statechart_findings(model: &model::SCXMLModel, source: &str) -> Vec<CompileError> {
    // NL→IR Mapping Roadmap Item 8 — the second resolver boundary,
    // after `analyzer::can_generate_static`. Every lint rejection
    // leaves through here, so one call gives every one of their codes
    // the anchors enclosing the node each names, and gives the next one
    // added the same without anyone remembering to
    // (SCE_ERROR_CONTRACT.md §2.1.2).
    scxml_reachability::findings(model, source)
        .into_iter()
        .chain(scxml_exhaustiveness::findings(model, source))
        .chain(scxml_guard_analysis::findings(model, source))
        .chain(scxml_recording_interception::findings(model, source))
        .chain(scxml_self_send::findings(model, source))
        .chain(scxml_send_delay::findings(model, source))
        .map(|err| model.with_enclosing_anchor(err))
        .collect()
}

/// Reject a `sce:unhandled` declaration the document contradicts.
///
/// NOT a lint, and separated from one for the reason the lints are opt-in in
/// the first place: they reject LEGAL SCXML, asserting design intent that a
/// W3C corpus document is entitled to violate. This asserts nothing about
/// intent. `sce:unhandled` is an SCE attribute whose whole content is a claim
/// about the document — "a sibling handles this event and I do not" — and a
/// claim that is false is false whether or not the operator asked for design
/// advice.
///
/// The inconsistency this closes was visible in one place: the attribute's
/// SHAPE is already judged unconditionally (`parse_sce_unhandled` refuses a
/// wildcard, a repeat, an empty value — `validation/attribute-rule-violated`, no
/// flag involved) while its TRUTH was judged only under `--lint`. One
/// attribute, two regimes, and the half that could rot silently was the half
/// that says something.
///
/// The gap REPORT stays where it was. "Which of these compounds should an
/// author be told about" is exactly the design-intent question `--lint`
/// exists for, and turning it on for every build would refuse the W3C corpus.
///
/// Library callers reach this through [`lint_statechart`] as before —
/// `scxml_exhaustiveness::validate` runs the declaration check first — so
/// this entry point exists for the CLI, whose lints are opt-in and whose
/// always-on stage had no way to ask the question.
///
/// Every untrue declaration, not the first, for the reason the lints give
/// every finding: each is a separate attribute the author corrects.
pub fn unhandled_declaration_findings(
    model: &model::SCXMLModel,
    source: &str,
) -> Vec<CompileError> {
    // Resolved here as well as in `lint_statechart`, because this is a
    // second door onto the same rejections rather than a step inside
    // that one — the CLI's always-on stage reaches
    // `check_declarations` without passing the lint boundary. Two
    // calls, not two mechanisms: enrichment leaves an already-anchored
    // record alone, so the door a rejection happens to leave by cannot
    // change what it carries.
    scxml_exhaustiveness::declaration_findings(model, source)
        .into_iter()
        .map(|err| model.with_enclosing_anchor(err))
        .collect()
}

/// Every refusal a statechart declaring `sce:transition-function="emit"`
/// earns (SCE Accepted Subset §2.21); none for one that does not declare it.
///
/// NOT a lint, for the reason [`unhandled_declaration_findings`] is not one:
/// it asserts nothing about intent. The declaration says the document is a
/// pure function of (leaf state, event), and a construct that contradicts it
/// makes the declaration false whether or not anyone asked for design advice.
/// So every route that judges or generates a statechart asks it, at the same
/// point — after [`analyzer::can_generate_static`], before the lints — and a
/// document they accept is one whose function [`model::TransitionFunction::of`]
/// computes: `check` and `generate` on one document, `check` and
/// `orchestrate` on a set (one pass over the set before it is compiled),
/// `generate-w3c` per fixture, and the library entry points: the compiling
/// ones, in-memory ones included, reject on the first record because their
/// result carries one error, and [`transition_function_from_string`] returns
/// every record.
///
/// Every refusal, not the first: each is a separate repair. The states no
/// path reaches are among them ([`scxml_reachability::findings`]): opt-in for
/// a document that declares nothing, they are a row of the function nobody
/// can arrive at for one that does. Resolved at this boundary as the lints
/// are, so each record carries the anchor enclosing what it names.
///
/// The declaration means the same wherever its root is, so the children the
/// document carries are judged here too, after the document's own records:
/// every child written in `<invoke><content>` or named by its library name
/// whose root declares the function (at any depth), each record placed where
/// its author wrote it (a child written in-line, on its row in this document;
/// a standard statechart, in its library coordinates). Every child the run
/// writes is held to it, since the run writes and binds each one's function.
/// One call therefore holds the children to it on every route that holds the
/// document, and a route that generates the children never reaches one this
/// call refuses.
pub fn transition_function_findings(model: &model::SCXMLModel, source: &str) -> Vec<CompileError> {
    let mut findings: Vec<CompileError> = scxml_transition_function::findings(model, source)
        .into_iter()
        .map(|err| model.with_enclosing_anchor(err))
        .collect();
    findings.extend(carried_transition_function_findings(model));
    findings
}

/// The records [`transition_function_findings`] gives the children `model`
/// carries, at any depth, in the order
/// [`model::SCXMLModel::inline_child_invokes`] gives them, each placed where
/// its author wrote it ([`CarriedOrigin::place`]).
///
/// A child is judged as the routes that generate it read it: analysed under
/// its own label, and past the gate a document of its own is asked
/// ([`analyzer::can_generate_document`]), since a child that gate refuses
/// refuses the document through the document's own gate, which every route
/// asks first ([`analyzer::can_generate_carried_children`]). A child that
/// declares nothing is not analysed; the children below it are still asked.
fn carried_transition_function_findings(model: &model::SCXMLModel) -> Vec<CompileError> {
    let mut findings = Vec::new();
    for (invoke, origin) in model.carried_origins() {
        let Some(carried) = invoke
            .inline_child
            .as_deref()
            .filter(|carried| carried.transition_function_declared)
        else {
            continue;
        };
        let label = origin.label();
        let mut child = carried.clone();
        analyzer::analyze(&mut child, &label);
        if analyzer::can_generate_document(&child, &label).is_err() {
            continue;
        }
        findings.extend(
            scxml_transition_function::findings(&child, &label)
                .into_iter()
                .map(|err| origin.place(child.with_enclosing_anchor(err))),
        );
    }
    findings
}

/// The transition function of the statechart `scxml_content`, as data
/// (SCE Accepted Subset §2.21, `docs/SCE_TRANSITION_FUNCTION.md`): what a
/// program that renders the function itself, at its own build time, reads
/// instead of a file `sce-codegen generate` wrote.
///
/// The document is judged as `sce-codegen generate` judges one that declares
/// the function, and refused with every record that route would refuse it
/// with: parse, analysis, [`analyzer::can_generate_static`],
/// [`transition_function_findings`] (the states no path reaches among them),
/// and [`unhandled_declaration_findings`]. The lints stay opt-in there and
/// are not asked here. `label` names the document in each record, as a path
/// does on the command line.
///
/// The document must declare `sce:transition-function="emit"`, and one that
/// does not is refused with `validation/missing-attribute`: the declaration is
/// what holds a document to §2.21 on every route, so a document read here is
/// held to it by `sce-codegen check` too. A function of a document that does
/// not claim to be one would be a table of a machine that may hold data,
/// guards or a second microstep the table cannot show.
///
/// No digest: the value is the document's alone (see
/// [`model::EmittedTransitionFunction`] for the one a generated file adds).
/// The document is read from the string, so it cannot include another file.
pub fn transition_function_from_string(
    scxml_content: &str,
    label: &str,
) -> Result<model::TransitionFunction, Vec<CompileError>> {
    let mut model = parser::SCXMLParser::new()
        .parse_string(scxml_content, label)
        .map_err(|refused| vec![refused])?;
    if !model.transition_function_declared {
        let refused = forge::error::ValidationError::MissingAttribute {
            element: "scxml".to_string(),
            attr: "sce:transition-function".to_string(),
        };
        return Err(vec![model.with_enclosing_anchor(model.locate(
            forge::error::ForgeError::from(refused),
            model.source_location.as_ref(),
            label,
        ))]);
    }
    analyzer::analyze(&mut model, label);
    analyzer::can_generate_static(&model, label).map_err(|refused| vec![refused])?;
    let mut refused = transition_function_findings(&model, label);
    refused.extend(unhandled_declaration_findings(&model, label));
    if !refused.is_empty() {
        return Err(refused);
    }
    Ok(model::TransitionFunction::of(&model))
}

/// Give `model` what its declarations need from the run that generates it:
/// the digest of the document's input closure (its `source-hash`, ADR 0094),
/// which a document cannot hold. The transition table (SCE Accepted Subset §2.20) and
/// the transition function (§2.21) each carry it as a value, so a header that
/// names a hash names the table and the function that came with it.
///
/// The one place a route binds them, called by every route that writes
/// drift-headed files, with the digest those files embed: `generate` for the
/// document, `orchestrate` through [`ForgeCompileOptions::source_hash`], and
/// `generate-w3c` for each fixture and each child it reads from disk; and,
/// for the in-line children of a document on every one of those routes,
/// through [`carried_children`] ([`RunDigest::bind`]). Called after the
/// declaration is judged
/// ([`transition_function_findings`]), so the function is built only for a
/// document that keeps it. A rejected document is written as a stub and gets
/// neither.
pub fn bind_run_digest(model: &mut model::SCXMLModel, source_hex: &str) {
    if model.document_rejected {
        return;
    }
    if model.transition_table_declared {
        model.emitted_transition_table = Some(model::EmittedTransitionTable::of(
            model,
            source_hex.to_string(),
        ));
    }
    if model.transition_function_declared {
        model.emitted_transition_function = Some(model::EmittedTransitionFunction {
            source_hash: source_hex.to_string(),
            function: model::TransitionFunction::of(model),
        });
    }
}

/// One declaration whose output carries the source hash of the run that
/// generates it, as [`digest_bound_declarations`] reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DigestBoundDeclaration {
    /// The declaration as the document writes it.
    pub written: &'static str,
    /// Whether [`bind_run_digest`] has given the model the output it asks for.
    pub bound: bool,
}

/// Every declaration of `model` whose output carries the source hash of the
/// run that generates it: the transition table (SCE Accepted Subset §2.20),
/// then the transition function (§2.21). Empty for a document that declares
/// neither.
///
/// The one question every route asks of these declarations: whether the run
/// needs a digest at all, and, on a route that has none to give, what it
/// refuses ([`refuse_unbound_digest_outputs`]). A third such declaration
/// added here is refused by every route without one, and asked for a digest
/// by every route with one, with no second list to keep in step.
pub fn digest_bound_declarations(model: &model::SCXMLModel) -> Vec<DigestBoundDeclaration> {
    let mut declared = Vec::new();
    if model.transition_table_declared {
        declared.push(DigestBoundDeclaration {
            written: "sce:transition-table=\"emit\"",
            bound: model.emitted_transition_table.is_some(),
        });
    }
    if model.transition_function_declared {
        declared.push(DigestBoundDeclaration {
            written: "sce:transition-function=\"emit\"",
            bound: model.emitted_transition_function.is_some(),
        });
    }
    declared
}

/// The `route` [`refuse_unbound_digest_outputs`] names for the entry points
/// that compile a document handed over as a string, WASM's among them.
const IN_MEMORY_ENTRY_POINTS: &str = "the library's in-memory entry points";

/// The `route` [`refuse_unbound_digest_outputs`] names for the entry points
/// that compile a document from its path, the `build.rs` facade among them.
const FILE_ENTRY_POINTS: &str = "the library's file entry points";

/// Refuse a document declaring an output that carries the run's source hash
/// on a route that has none to bind ([`bind_run_digest`]), and so cannot
/// generate it: `generate/source-hash-unavailable`, naming every such
/// declaration left unbound and the route.
///
/// Without this the route would hand back the machine and not the output the
/// document asked for: the templates render a table and the Rust arm of
/// [`generator::transition_function_files`] renders a function only once
/// bound, so a build that asked for either would find out only when it went
/// looking for it. A route that bound the digest passes, and so does a
/// rejected document, which is written as a stub.
fn refuse_unbound_digest_outputs(
    model: &model::SCXMLModel,
    source: &str,
    route: &str,
) -> Result<(), CompileError> {
    if model.document_rejected {
        return Ok(());
    }
    let unbound: Vec<&str> = digest_bound_declarations(model)
        .into_iter()
        .filter(|declaration| !declaration.bound)
        .map(|declaration| declaration.written)
        .collect();
    if unbound.is_empty() {
        return Ok(());
    }
    Err(locate_codegen_error(
        forge::error::GenerateError::SourceHashUnavailable {
            declarations: unbound.join(" and "),
            route: route.to_string(),
            at: model.source_location.clone(),
        },
        source,
        model,
    ))
}

/// The first of [`transition_function_findings`], for the library entry
/// points whose result carries one error.
fn refuse_impure_transition_function(
    model: &model::SCXMLModel,
    source: &str,
) -> Result<(), CompileError> {
    transition_function_findings(model, source)
        .into_iter()
        .next()
        .map_or(Ok(()), Err)
}

/// Promote the `analyzer::can_generate_static` precondition into a
/// `Located<ForgeError>` for the wire layer. §wire-W5 D3 refit:
/// `can_generate_static` itself now returns the correctly-classified
/// `ForgeError` (split between `ValidationDynamicFeatures` for genuine
/// codegen limitations and `ScxmlSemanticError::*` for hard semantic
/// violations), already anchored on the node that owns the rejection
/// where one does; this helper just names the document.
fn guard_static_generatable(model: &SCXMLModel, source_name: &str) -> Result<(), CompileError> {
    analyzer::can_generate_static(model, source_name)
}

/// Prepend the spec §synth-6.2.6 `// SCE-GENERATED` header to every file in
/// `output`. The comment prefix is picked per-file based on extension
/// (`.py` → `#`, everything else → `//`).
///
/// Idempotent across re-invocations — files that already lead with the
/// SCE-GENERATED banner get their existing header lines replaced rather
/// than duplicated. Repeat invocations with the same `header` are
/// byte-stable.
///
/// Pairs with `sce-codegen verify <out-dir>`: emit through this helper
/// so the verify command can recompute the `source-hash` and compare it
/// against the embedded value, fulfilling the spec invariant that every
/// emitted file carries a drift-detectable header.
///
/// Pure helper — does not touch the filesystem. Caller decides whether
/// to write the headered output.
pub fn apply_drift_headers_to_output(
    output: &mut generator::GeneratedOutput,
    header: &forge::drift::DriftHeader,
) {
    use std::path::Path;
    for (filename, content) in &mut output.files {
        let prefix = forge::drift::comment_prefix_for_path(Path::new(filename));
        *content = forge::drift::prepend_or_replace_header(content, header, prefix);
    }
}

/// Spelling of the input document recorded in the `// From:` provenance
/// line of every generated file.
///
/// Deterministic by construction: the answer is a function of its two
/// arguments and nothing else. It deliberately does not consult the
/// process working directory — a provenance line that varies with the
/// directory a build happened to run from cannot be reproduced without
/// also reproducing that directory, which no build system guarantees and
/// which makes byte-comparing a committed artifact against a pinned
/// generator impossible.
///
/// - With a `source_root`, the path is re-expressed relative to it. Both
///   sides are canonicalized for the comparison so `..` segments and
///   symlinked trees still resolve, while the emitted value stays the
///   relative one — that is what stays meaningful on a machine that never
///   ran the generator.
/// - Without one, the path is emitted exactly as the caller named it.
///   An input that has no relative spelling under the named root falls
///   back to the same rule, rather than emitting a `../..` chain that
///   only resolves where it was produced.
pub fn header_source_path(scxml_path: &str, source_root: Option<&Path>) -> String {
    let verbatim = || scxml_path.to_string();
    let Some(root) = source_root else {
        return verbatim();
    };
    // Keyed as `confine` keys a document, so a document a run holds in memory
    // (a child a `--plan` run planned) is spelled as the written one is.
    let (Ok(abs), Ok(abs_root)) = (
        confine::canonicalize(Path::new(scxml_path)),
        confine::canonicalize(root),
    ) else {
        return verbatim();
    };
    match abs.strip_prefix(&abs_root) {
        Ok(rel) => rel.to_string_lossy().into_owned(),
        Err(_) => verbatim(),
    }
}

/// Record the `// From:` provenance path on `model`. Thin wrapper over
/// [`header_source_path`]; see there for the determinism contract.
pub fn resolve_source_path(model: &mut SCXMLModel, scxml_path: &str, source_root: Option<&Path>) {
    model.scxml_source_path = header_source_path(scxml_path, source_root);
}

/// The document an [`inline_child_label`] names, given the invoke path it
/// ends in; `None` for a label that does not end in it. The label is no path
/// (an invoke path holds `/`), so what is resolved relative to the child, as
/// its author wrote it, is resolved from this document's directory.
pub fn inline_child_document<'l>(label: &'l str, invoke_path: &str) -> Option<&'l str> {
    label.strip_suffix(invoke_path)?.strip_suffix('#')
}

/// Compile SCXML files to Rust source code in `OUT_DIR`.
///
/// Generates `{name}_sm.rs` for each input SCXML file. Intended for
/// use in `build.rs`.
///
/// # Where the machine keeps its collections
///
/// No deployment places a machine a build script generates, so it is
/// generated for the class of the target Cargo builds the crate for
/// (docs/adr/0086, section 16.11): on a hosted target (Linux, macOS,
/// Windows, wasm) every text, byte string, list and map the machine holds is
/// kept on the heap (`<Machine>Storage` is `Heap`), grown and never past
/// its bound; on a target with no system or an RTOS (`target_os` `none`,
/// `espidf`, `nuttx`, `rtems`, `solid_asp3`) it is kept in the machine
/// (`Inline`). [`compile_scxml_for_class`] states the class instead.
///
/// No frame holds a value past 2 MiB, the least stack a thread the program
/// spawns is given: a machine whose event payload reserves more in place is
/// refused by name, `codegen/inline-value-over-stack-budget`, rather than
/// written to overflow the stack at run time, and a machine that reserves
/// more as a value is written with no constructor that returns it by value
/// (`new`, `new_with_session_id`, `Default` and their kind), so it is built
/// where it lives: `<Machine>Policy::new_in_place` in
/// `Engine::new_boxed_with` or `Engine::new_in_place_with`.
///
/// # How to consume what this writes
///
/// ```ignore
/// // src/sm.rs, in the crate whose build.rs called compile_scxml
/// pub mod ai_loop {
///     include!(concat!(env!("OUT_DIR"), "/ai_loop_sm.include.rs"));
/// }
/// ```
///
/// **`{name}_sm.include.rs`, not `{name}_sm.rs`.** The machine itself is
/// a module *file*: it opens with an audited suppression budget spelled
/// as inner attributes (`#![allow(…)]`) and an inner doc comment, both of
/// which rustc refuses in `include!`'s expansion position. The `.include`
/// file is a two-line index — `#[path = "…"] mod {name}_sm; pub use
/// {name}_sm::*;` — that names the machine absolutely and re-exports it,
/// so `include!`ing it puts the machine's items exactly where including
/// the machine would have, with the budget intact.
///
/// A consumer cannot write that `#[path]` themselves: built-in attributes
/// take a string literal, so `#[path = concat!(env!("OUT_DIR"), …)]` does
/// not expand. `build.rs` is the only place that holds `OUT_DIR` as a
/// value, which is why this function writes the line rather than
/// documenting it.
///
/// **Do not strip lines from `{name}_sm.rs`.** Filtering out `#![` and
/// `//!` makes it `include!`-able and costs the budget: the eleven allows
/// SCE audited against the W3C fixture suite are replaced by whatever
/// blanket the consumer reaches for, which then also swallows real
/// warnings in the generated code and does not narrow when SCE narrows.
/// Two independent consumers wrote that same filter before this route
/// existed. `sce-build/tests/build_rs_consumer_contract.rs` holds the
/// route to all three of its promises.
///
/// For every input, emits `cargo::rerun-if-changed=` lines for both
/// the input itself and every preprocessor dependency the parser
/// pulled in (`<xi:include>` targets, `<sce:use template>` fragments).
/// Without the dep lines, Cargo cannot tell that a shared
/// `*.sce-template.xml` participated in the build, so a template
/// edit silently keeps the previous generated `*_sm.rs` until either
/// the host SCXML is touched or `cargo clean` runs — a correctness
/// hazard, not just an ergonomic gap.
///
/// Routes through [`compile_scxml_lang_typed`] (Language::Rust)
/// rather than [`compile_scxml_to_string`] so the dep set survives
/// the parse boundary: the typed entry returns
/// [`generator::GeneratedOutput`] whose `deps` field is the canonical
/// build-system rerun surface.
pub fn compile_scxml(scxml_files: &[&str]) {
    compile_scxml_with_derives(scxml_files, &[], &[]);
}

/// [`compile_scxml`] for a host of a known platform class, which no
/// deployment states for a build script (docs/adr/0086, section 16.3): a Rust
/// machine generated for `PlatformClass::Ap` keeps every text, byte string,
/// list and map it holds on the heap (`Heap`), grown and never past its bound,
/// and one for `PlatformClass::Mcu` keeps them in itself (`Inline`). The
/// other facades build for the class of Cargo's target (section 16.11); this
/// one states the class whatever the target is, as a crate that keeps its
/// machine `Inline` on a hosted target does with `PlatformClass::Mcu`. A
/// payload past 2 MiB is refused by name
/// (`codegen/inline-value-over-stack-budget`), and a machine past it as a
/// value is built only in place, as [`compile_scxml`] says.
pub fn compile_scxml_for_class(scxml_files: &[&str], class: mesh::deploy::PlatformClass) {
    compile_scxml_configured(scxml_files, &[], &[], &[], &[], Some(class))
}

/// [`compile_scxml`] with caller-injected extra derives on every
/// generated `{machine}State` / `{machine}Event` enum. Intended for
/// downstream `build.rs` consumers that need those enums to carry
/// traits SCE does not derive by default — e.g. `serde::Serialize` /
/// `serde::Deserialize` so the state can back a reactive cell, or a
/// consumer's own a11y / RPC-introspect proc-macro derive. The extras
/// are appended verbatim to the shared derive-policy SSOT defaults
/// (deduped) and applied uniformly to every input file, matching the
/// "set once, centrally" build.rs usage; the consuming crate must have
/// the named traits / derive-macros in scope. `compile_scxml` is this
/// with empty extras.
/// [`compile_scxml`] for a host that serves its own Event I/O
/// Processors.
///
/// §scxml-6.2.5 makes a `<send>` `type` an extensible identifier, so a
/// platform may define its own — but the platform has to say so, because
/// codegen decides at compile time whether a site dispatches or refuses.
/// Naming a type here is that declaration; the host's other half is
/// `Engine::register_event_processor` at run time.
///
/// A `build.rs` that declares nothing is `compile_scxml`, unchanged.
/// A type declared here and never registered raises `error.execution` at
/// the send: from the document's side an act nobody performed is one
/// fact, and reporting it as success is the failure this exists to
/// prevent.
/// Two lists rather than one because they are two contracts: a host that
/// can deliver an event is not thereby able to run an invoked process
/// with a lifecycle, and a single list would make declaring either
/// silently claim both. Pass an empty slice for the surface this build
/// does not serve.
pub fn compile_scxml_with_host_processors(
    scxml_files: &[&str],
    host_processor_types: &[String],
    host_invoker_types: &[String],
) {
    compile_scxml_configured(
        scxml_files,
        &[],
        &[],
        host_processor_types,
        host_invoker_types,
        None,
    )
}

pub fn compile_scxml_with_derives(
    scxml_files: &[&str],
    state_extra_derives: &[String],
    event_extra_derives: &[String],
) {
    compile_scxml_configured(
        scxml_files,
        state_extra_derives,
        event_extra_derives,
        &[],
        &[],
        None,
    )
}

/// The one body behind [`compile_scxml`],
/// [`compile_scxml_with_derives`], [`compile_scxml_with_host_processors`]
/// and [`compile_scxml_for_class`].
///
/// Each facade is a named default over the same options, so a knob added
/// to one is available to the others without a fourth copy of the
/// write-and-shim loop below.
///
/// They are called by the `main` of a build script, whose thread has the stack
/// its platform gives a program, so the work is done on the generator's own
/// ([`stack::run`]), under the arguments and the limits the script's thread
/// was given.
fn compile_scxml_configured(
    scxml_files: &[&str],
    state_extra_derives: &[String],
    event_extra_derives: &[String],
    host_processor_types: &[String],
    host_invoker_types: &[String],
    platform_class: Option<mesh::deploy::PlatformClass>,
) {
    let arguments = forge::type_param::root_arguments();
    stack::run(|| {
        let _arguments = forge::type_param::scope(&arguments);
        write_scxml_configured(
            scxml_files,
            state_extra_derives,
            event_extra_derives,
            host_processor_types,
            host_invoker_types,
            platform_class,
        );
    })
}

/// What [`compile_scxml_configured`] does, on the thread it is called on.
fn write_scxml_configured(
    scxml_files: &[&str],
    state_extra_derives: &[String],
    event_extra_derives: &[String],
    host_processor_types: &[String],
    host_invoker_types: &[String],
    platform_class: Option<mesh::deploy::PlatformClass>,
) {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set (must be called from build.rs)");
    let template_dir = find_template_dir();
    // docs/adr/0086, section 16.11: a build script that names no class builds
    // for the class of the target Cargo builds the crate for, which Cargo
    // states to every build script as `CARGO_CFG_TARGET_OS`: a hosted target
    // keeps the machine's collections on the heap, a target with no system or
    // an RTOS keeps them in the machine. Where nothing states a target (a
    // caller outside Cargo), the machine keeps them in itself, as one generated
    // with no deployment does (section 16.3, item 2).
    let platform_class = platform_class.or_else(|| {
        std::env::var("CARGO_CFG_TARGET_OS")
            .ok()
            .map(|os| mesh::deploy::PlatformClass::of_target_os(&os))
    });

    let options = generator::StatechartCodegenOptions {
        no_std: false,
        state_extra_derives: state_extra_derives.to_vec(),
        event_extra_derives: event_extra_derives.to_vec(),
        host_processor_types: host_processor_types.to_vec(),
        host_invoker_types: host_invoker_types.to_vec(),
        // No deployment places a machine a build script generates: its class is
        // the one the script names, or its target's (docs/adr/0086, sections
        // 16.3 and 16.11).
        platform_class,
    };

    for scxml_path in scxml_files {
        // Route through the section-variant directly (rather than
        // `compile_scxml_lang_typed`) so the caller's `options` reach
        // the Rust codegen arm; driver_root / section_class stay `None`
        // for this single-file Rust build.rs facade.
        let output = compile_scxml_lang_typed_with_section(
            scxml_path,
            &template_dir,
            generator::Language::Rust,
            None,
            None,
            &options,
        )
        .unwrap_or_else(|e| panic!("Failed to compile {scxml_path}: {e}"));

        // The machine's files are named by its machine name, the file stem
        // written as an identifier, as the compile above named them.
        let stem = crate::model::statechart_machine_name(
            Path::new(scxml_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("Invalid SCXML filename"),
        );

        // Inline kinds produce sibling modules alongside the machine.
        // Build scripts must write every artifact the compiler reports.
        for (filename, code) in &output.files {
            let path = Path::new(&out_dir).join(filename);
            std::fs::write(&path, generator::with_trailing_newline(code).as_ref())
                .unwrap_or_else(|e| panic!("Cannot write {}: {e}", path.display()));
        }
        let machine_file = format!("{stem}_sm.rs");
        let out_path = Path::new(&out_dir).join(&machine_file);
        // The machine's text, whose own marker its declaration carries.
        let machine = output
            .files
            .iter()
            .find(|(filename, _)| *filename == machine_file)
            .map(|(_, code)| code.as_str())
            .unwrap_or_default();

        // The consumption route, written beside the artifact because
        // `build.rs` is the only place that knows `OUT_DIR` as a value.
        // See this function's documentation for what it is for.
        let include_path = Path::new(&out_dir).join(format!("{stem}_sm.include.rs"));
        let shim = generator::generate_rust_include_shim(&template_dir, &stem, &out_path, machine)
            .unwrap_or_else(|e| panic!("Cannot render the include shim for {stem}: {e}"));
        std::fs::write(
            &include_path,
            generator::with_trailing_newline(&shim).as_ref(),
        )
        .unwrap_or_else(|e| panic!("Cannot write {}: {e}", include_path.display()));

        println!("cargo::rerun-if-changed={scxml_path}");
        for dep in &output.deps {
            // `preprocessor_deps` is canonicalised at the parser
            // boundary, so emitting `display()` preserves the
            // absolute path Cargo needs to invalidate against. Cargo
            // de-duplicates rerun-if-changed across invocations
            // internally, so no extra dedup here.
            println!("cargo::rerun-if-changed={}", dep.display());
        }
    }
}

/// Adapt an arbitrary ForgeError-convertible codegen error into the
/// public typed channel, and — NL→IR Mapping Roadmap Item 8 — give it
/// the anchor enclosing whatever it is about.
///
/// This is the fourth resolver boundary, and the generation stage's
/// only one: every backend's `generate_*` returns through here, so one
/// call covers all six and covers a seventh added later.
///
/// `source_name` tags the file/record label so downstream consumers can
/// route repairs. The position comes from the error itself: most of
/// `GenerateError` is raised by minijinja well after the DOM is
/// discarded and carries none — fabricating `(1, 1)` for those would
/// mislead the repair loop — while the refusals that inspect the MODEL
/// before any template renders do know the element they are about, and
/// `GenerateError::unsupported_at` is how they say so.
fn locate_codegen_error<E: Into<forge::error::ForgeError>>(
    err: E,
    source_name: &str,
    model: &SCXMLModel,
) -> CompileError {
    use forge::error::{ForgeError, GenerateError};
    let err = err.into();
    // Read before the record takes ownership. Only the variant that
    // can carry a position is asked; everything else answers `None`
    // and reaches the wire exactly as it did before.
    let at = match &err {
        ForgeError::Generate(generate) => match generate.as_ref() {
            GenerateError::UnsupportedFeature { at, .. }
            | GenerateError::SourceHashUnavailable { at, .. }
            | GenerateError::InlineChildUnreturnable { at, .. }
            | GenerateError::JournalFactsInChild { at, .. }
            | GenerateError::CodegenStandardHostTypeNotServed { at, .. }
            | GenerateError::CodegenTextCodecNotServed { at, .. }
            | GenerateError::CodegenStandardHostBoundRelation { at, .. }
            | GenerateError::CodegenNoStdSchedulerUnbounded { at, .. }
            | GenerateError::CodegenNoStdInternalQueueUnbounded { at, .. }
            | GenerateError::Migration { at, .. } => at.clone(),
            GenerateError::CodegenInlineValueOverStackBudget(payload) => payload.at.clone(),
            GenerateError::CodegenStackSumOverBudget(sum) => sum.at.clone(),
            _ => None,
        },
        _ => None,
    };
    model.with_enclosing_anchor(model.locate(err, at.as_ref(), source_name))
}

/// Typed analogue of [`compile_scxml_to_string`] — consumers that can
/// observe `Located<ForgeError>` should prefer this entry point so they
/// receive structured `code` / `stage` / `fix` data instead of a
/// stringified message.
///
/// The result is one machine's source, so a document carrying an in-line
/// child, whose machine is a file of its own, is refused
/// (`generate/inline-child-unreturnable`, [`refuse_carried_children`]):
/// [`compile_scxml_lang_typed`] returns the child's files with the parent's.
pub fn compile_scxml_to_string_typed(
    scxml_path: &str,
    template_dir: &Path,
) -> Result<String, CompileError> {
    // String-only entry: deliberately drops `preprocessor_deps` because
    // the return type carries no dep channel. Build-system consumers
    // (`compile_scxml`, `sce-codegen --write-deps`) must route through
    // an entry that returns [`generator::GeneratedOutput`] so the dep
    // set survives to the depfile sink.
    let ParsedSCXML { model, .. } = compile_model(scxml_path, &[], None, DesignLints::Refuse)?;
    refuse_unbound_digest_outputs(&model, scxml_path, FILE_ENTRY_POINTS)?;
    refuse_carried_children(
        &model,
        scxml_path,
        "compile_scxml_to_string",
        "compile_scxml_lang",
    )?;
    generator::generate(&model, template_dir, false)
        .map_err(|e| locate_codegen_error(e, scxml_path, &model))
}

/// Compile a single SCXML file to Rust source code string.
///
/// This is the core API — parses SCXML, analyzes model, renders templates.
/// String-returning shim over [`compile_scxml_to_string_typed`]; callers
/// that can consume `CompileError` should use the typed entry point.
pub fn compile_scxml_to_string(scxml_path: &str, template_dir: &Path) -> Result<String, String> {
    compile_scxml_to_string_typed(scxml_path, template_dir).map_err(|e| e.to_string())
}

/// Typed analogue of [`compile_from_string`] — see the typed file-based
/// sibling for routing rationale.
///
/// The result is one machine's source, so a document carrying an in-line
/// child is refused (`generate/inline-child-unreturnable`,
/// [`refuse_carried_children`]): [`compile_from_string_lang_typed`] returns
/// the child's files with the parent's.
pub fn compile_from_string_typed(
    scxml_content: &str,
    scxml_name: &str,
    templates: &[(&str, &str)],
) -> Result<String, CompileError> {
    let model = compile_model_from_string(scxml_content, scxml_name)?;
    refuse_unbound_digest_outputs(&model, scxml_name, IN_MEMORY_ENTRY_POINTS)?;
    refuse_carried_children(
        &model,
        scxml_name,
        "compile_from_string",
        "compile_from_string_lang",
    )?;
    generator::generate_with_templates(&model, templates, false)
        .map_err(|e| locate_codegen_error(e, scxml_name, &model))
}

/// Refuse a document carrying an in-line child on an entry point that returns
/// the source of one machine (`entry`): `generate/inline-child-unreturnable`,
/// on the `<invoke>` that starts the first child, naming the child and the
/// entry point that takes the same input and returns every file
/// (`carrying_entry`).
///
/// The child's machine is a file of its own, written beside the parent's
/// ([`carried_children`]), and the parent's machine names it; returning the
/// parent alone hands back a machine whose child nobody can build. The same
/// shape as [`refuse_unbound_digest_outputs`]: the entry cannot give what the
/// document asks for, so it says which entry can.
fn refuse_carried_children(
    model: &SCXMLModel,
    source: &str,
    entry: &str,
    carrying_entry: &str,
) -> Result<(), CompileError> {
    let Some(invoke) = model
        .iter_scxml_invokes()
        .find(|invoke| invoke.inline_child.is_some())
    else {
        return Ok(());
    };
    Err(locate_codegen_error(
        forge::error::GenerateError::InlineChildUnreturnable {
            child: invoke.child_name.clone(),
            entry: entry.to_string(),
            carrying_entry: carrying_entry.to_string(),
            at: invoke.common.base.source_location.clone(),
        },
        source,
        model,
    ))
}

/// Compile SCXML content string to Rust code (no filesystem access).
///
/// This is the WASM-compatible API. Templates must be provided as (name, content) pairs.
/// String-returning shim over [`compile_from_string_typed`].
pub fn compile_from_string(
    scxml_content: &str,
    scxml_name: &str,
    templates: &[(&str, &str)],
) -> Result<String, String> {
    compile_from_string_typed(scxml_content, scxml_name, templates).map_err(|e| e.to_string())
}

/// Typed analogue of [`compile_from_string_lang`].
pub fn compile_from_string_lang_typed(
    scxml_content: &str,
    scxml_name: &str,
    templates: &[(&str, &str)],
    language: generator::Language,
) -> Result<generator::GeneratedOutput, CompileError> {
    let model = compile_model_from_string(scxml_content, scxml_name)?;
    // A document handed over as a string has no source set to hash, for
    // itself or for a child it carries.
    refuse_unbound_digest_outputs(&model, scxml_name, IN_MEMORY_ENTRY_POINTS)?;
    let mut output = emit_with_templates(&model, scxml_name, scxml_name, templates, language)?;
    // Every child the document carries, prepared as the file entry prepares
    // it and placed beside the machine that names it: the artefact this
    // entry hands back is the one the file entry writes.
    for child in carried_children(
        &model,
        &CarriedChildRun {
            document: scxml_name,
            language,
            host_processor_types: &[],
            host_invoker_types: &[],
            digest: RunDigest::Unavailable(IN_MEMORY_ENTRY_POINTS),
        },
    )? {
        let mut emitted =
            emit_with_templates(&child.model, &child.stem, &child.label, templates, language)
                .map_err(|refused| child.place(refused))?;
        place_in_package(
            &mut emitted,
            language,
            &child.model.name,
            &child.stem,
            &model.name,
            None,
        );
        output.files.extend(emitted.files);
        output.requires.extend(emitted.requires);
    }
    Ok(output)
}

/// The in-memory emission of one model, named `stem`, from templates held as
/// strings: the machine, the transition function it declares, and the
/// sibling artifact of every kind declared inside it, as
/// [`emit_model_artifacts`] emits them from a template directory. `source`
/// names the model in diagnostics.
fn emit_with_templates(
    model: &SCXMLModel,
    stem: &str,
    source: &str,
    templates: &[(&str, &str)],
    language: generator::Language,
) -> Result<generator::GeneratedOutput, CompileError> {
    // The in-memory entry emits the same sibling artifacts as the file entry.
    let mut output = match language {
        generator::Language::Rust => {
            let code = generator::generate_with_templates(model, templates, false)
                .map_err(|e| locate_codegen_error(e, source, model))?;
            Ok(generator::GeneratedOutput {
                files: vec![(format!("{stem}_sm.rs"), code)],
                ..Default::default()
            })
        }
        generator::Language::Cpp => generator::generate_cpp_with_templates(model, templates, stem)
            .map_err(|e| locate_codegen_error(e, source, model)),
        generator::Language::Kotlin => {
            let code = generator::generate_kotlin_with_templates(model, templates, None)
                .map_err(|e| locate_codegen_error(e, source, model))?;
            Ok(generator::GeneratedOutput {
                files: vec![(format!("{stem}Sm.kt"), code)],
                ..Default::default()
            })
        }
        generator::Language::Go => {
            let code = generator::generate_go_with_templates(model, templates)
                .map_err(|e| locate_codegen_error(e, source, model))?;
            Ok(generator::GeneratedOutput {
                files: vec![(crate::go_file_name::go_file_name(stem, "_sm"), code)],
                ..Default::default()
            })
        }
        generator::Language::Python => {
            let code = generator::generate_python_with_templates(model, templates)
                .map_err(|e| locate_codegen_error(e, source, model))?;
            Ok(generator::GeneratedOutput {
                files: vec![(format!("{stem}_sm.py"), code)],
                ..Default::default()
            })
        }
        generator::Language::C11 => generator::generate_c11_with_templates(model, templates, stem)
            .map_err(|e| locate_codegen_error(e, source, model)),
        generator::Language::Swift => {
            let code = generator::generate_swift_with_templates(model, templates)
                .map_err(|e| locate_codegen_error(e, source, model))?;
            Ok(generator::GeneratedOutput {
                files: vec![(format!("{stem}_sm.swift"), code)],
                ..Default::default()
            })
        }
    }?;
    // The same seam as the file entry's, under the default roots the machine
    // above is generated under too: this entry takes no naming prefix.
    output.files.extend(
        generator::transition_function_files(
            model,
            generator::TemplateSource::Strings(templates),
            stem,
            language,
            generator::TransitionFunctionNaming::default(),
        )
        .map_err(|e| locate_codegen_error(e, source, model))?,
    );
    emit_inline_kind_siblings(
        model,
        source,
        language,
        &ForgeCompileOptions {
            embedded_templates: true,
            ..Default::default()
        },
        &mut output,
    )?;
    Ok(output)
}

/// Compile SCXML content string for a specific language (WASM-compatible).
/// String-returning shim over [`compile_from_string_lang_typed`].
pub fn compile_from_string_lang(
    scxml_content: &str,
    scxml_name: &str,
    templates: &[(&str, &str)],
    language: generator::Language,
) -> Result<generator::GeneratedOutput, String> {
    compile_from_string_lang_typed(scxml_content, scxml_name, templates, language)
        .map_err(|e| e.to_string())
}

/// Typed analogue of [`compile_scxml_lang`].
pub fn compile_scxml_lang_typed(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
) -> Result<generator::GeneratedOutput, CompileError> {
    compile_scxml_lang_typed_with_driver_root(scxml_path, template_dir, language, None)
}

/// SCE Protocol-Synthesis RFC §5.2 — deploy-aware variant of
/// [`compile_scxml_lang_typed`] that honours `deploy.yaml`'s
/// `platform.driver_root` override. `driver_root: None`
/// means "fall back to the SCXML file's parent directory" so this is
/// a strict superset of the deploy-unaware entry — every existing
/// caller route remains byte-stable when no override is in play.
///
/// The orchestrator ([`compile_scxml_with_imports`]) selects both the
/// driver_root override and the C11 section attribute class per
/// machine and routes through [`compile_scxml_lang_typed_with_section`];
/// this entry is the no-section convenience wrapper that single-file
/// (deploy-unaware) callers keep using.
pub fn compile_scxml_lang_typed_with_driver_root(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
    driver_root: Option<&Path>,
) -> Result<generator::GeneratedOutput, CompileError> {
    compile_scxml_lang_typed_with_section(
        scxml_path,
        template_dir,
        language,
        driver_root,
        None,
        &generator::StatechartCodegenOptions::default(),
    )
}

/// SCE Protocol-Synthesis RFC §5.2 — deploy-aware variant that
/// additionally honours `deploy.yaml`'s `platform.c11_section_attribute.class`
/// for the C11 backend. When `section_class` is `Some("<name>")`, the
/// emitted `*_sm.c` defines `SCE_SM_FN` as
/// `__attribute__((section("<name>")))` and every statechart function
/// definition receives the prefix. When `None`, `SCE_SM_FN` expands to
/// empty so the emitted source stays byte-stable against the
/// no-section baseline (modulo the textual prefix token itself, which is part of
/// the round-trip lock).
///
/// `section_class` is ignored on non-C11 backends; the orchestrator
/// already fires `mcu/section-attribute-on-non-mcu-target` for that
/// case before this entry runs.
///
/// `options` carries the statechart Rust codegen knobs
/// ([`generator::StatechartCodegenOptions`] — `no_std`, injectable
/// State/Event derives). It is consumed only by the Rust arm; the
/// other backends have no derive concept and ignore it. Deploy-unaware
/// and deploy-aware callers that need no injection pass
/// `&StatechartCodegenOptions::default()`.
pub fn compile_scxml_lang_typed_with_section(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
    driver_root: Option<&Path>,
    section_class: Option<&str>,
    options: &generator::StatechartCodegenOptions,
) -> Result<generator::GeneratedOutput, CompileError> {
    compile_scxml_lang_typed_mutated(
        scxml_path,
        template_dir,
        language,
        &StatechartRun {
            driver_root,
            section_class,
            options,
            forge: None,
            features: None,
            digest: RunDigest::Unavailable(FILE_ENTRY_POINTS),
        },
        |_| Ok(()),
        |_, _| Ok(()),
    )
}

/// SCE_MESH.md §9.6 — compile with a `deploy.yaml` in scope.
///
/// Some emission blocks exist only under a topology: C++ lowers
/// `<send target="#_parent">` through the wire-16 mesh path instead of
/// the local invoke callback once the machine is a remote invoke target,
/// and that flag is set by [`apply_deploy_model_mutations`], never by
/// parsing. A caller that holds a deploy and compiles through the
/// deploy-unaware entries therefore gets source for a *different shape*
/// of machine, silently — same document, same templates, wrong block.
///
/// This is that entry: it applies the same mutations the CLI applies, in
/// the same order, through the same function, so a caller with a deploy
/// has one obvious way to honour it.
pub fn compile_scxml_lang_with_deploy(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
    deploy_path: &Path,
    for_partition: Option<&str>,
) -> Result<generator::GeneratedOutput, CompileError> {
    compile_scxml_lang_typed_mutated(
        scxml_path,
        template_dir,
        language,
        &StatechartRun {
            driver_root: None,
            section_class: None,
            options: &generator::StatechartCodegenOptions::default(),
            forge: None,
            features: None,
            digest: RunDigest::Unavailable(FILE_ENTRY_POINTS),
        },
        |model| {
            // The facts are dropped here: this entry compiles a model,
            // and has no manifest to report them on. The CLI is the
            // caller that carries them. The entry reads its document with no
            // include directory and no selection of features, and the
            // documents of the deployment's other machines alike.
            apply_deploy_model_mutations(
                model,
                deploy_path,
                for_partition,
                &DocumentReading::default(),
            )
            .map(|_facts| ())
            .map_err(|e| {
                forge::error::Located::new(
                    forge::error::ForgeError::from(e.source),
                    deploy_path.display().to_string(),
                    None,
                    None,
                )
            })
        },
        |_, _| Ok(()),
    )
}

/// What a compile entry decides about one statechart beyond its path and its
/// backend ([`compile_scxml_lang_typed_mutated`]).
#[derive(Clone, Copy)]
struct StatechartRun<'a> {
    /// Where `<sce:driver>` references resolve; `None` is the document's own
    /// directory.
    driver_root: Option<&'a Path>,
    /// The C11 linker section every function of the machine is placed in.
    section_class: Option<&'a str>,
    /// The Rust codegen decisions and the host's declarations.
    pub options: &'a generator::StatechartCodegenOptions,
    /// What the run gives every forge document it compiles, which the machine
    /// and every child it carries are given too: the Go module path a machine
    /// imports the packages it calls by, and what a kind declared inside a
    /// machine is compiled with. `None` for an entry that takes none.
    forge: Option<&'a ForgeCompileOptions>,
    /// The selection of features the document is read through (ADR 0057 §6),
    /// the variant it denotes; `None` reads the document as written.
    features: Option<&'a [String]>,
    /// The digest the files are written under, or the route that has none.
    pub digest: RunDigest<'a>,
}

/// Shared body of the compile entries: parse, bind the run's digest, let the
/// caller mutate the model, emit the machine and every child the document
/// carries, and let the caller add what it writes beside them. The hooks are
/// where deploy-derived state enters; without them the deploy-aware paths
/// would be a second copy of the language dispatch below, and the two would
/// drift.
///
/// The run's digest ([`StatechartRun::digest`]) is bound before `mutate`, the
/// order `generate` takes them in (its statechart is bound, then deployed): a
/// declared transition table or function is the document's, built before a
/// deployment's mutations. The document set binds the digest its caller
/// writes the files under, and the file entry points, which compute none,
/// refuse a declaration that needs one, the document's and each child's
/// alike.
///
/// `emitted` is handed the model the machine was rendered from and the output
/// that holds it and its children, after both are emitted: what a deployment
/// writes beside a machine it places is made from that model then, as
/// `generate --deploy` makes it ([`compile_set`]).
fn compile_scxml_lang_typed_mutated(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
    run: &StatechartRun<'_>,
    mutate: impl FnOnce(&mut SCXMLModel) -> Result<(), CompileError>,
    emitted: impl FnOnce(&mut SCXMLModel, &mut generator::GeneratedOutput) -> Result<(), CompileError>,
) -> Result<generator::GeneratedOutput, CompileError> {
    let StatechartRun {
        driver_root,
        section_class,
        options,
        forge,
        features,
        digest,
    } = *run;
    // The run's include directories are the ones it gives every forge
    // document it compiles; an entry that takes none resolves fragments
    // beside the document alone.
    let include_dirs: &[PathBuf] = match forge {
        Some(forge) => &forge.include_dirs,
        None => &[],
    };
    let ParsedSCXML {
        mut model,
        preprocessor_deps,
    } = compile_model(
        scxml_path,
        include_dirs,
        features,
        forge.map_or(DesignLints::Refuse, |forge| forge.design_lints),
    )?;
    // §scxml-6.2.5: applied here rather than inside `compile_model`
    // because this is the entry point that has the caller's options —
    // and applied before `mutate` and before any generator arm, so the
    // model every backend renders from already carries the decision.
    host_processor_analyzer::declare_host_surfaces(
        &mut model,
        &options.host_processor_types,
        &options.host_invoker_types,
    )
    .map_err(|refused| {
        forge::error::Located::new(
            forge::error::ForgeError::from(refused),
            scxml_path,
            None,
            None,
        )
    })?;
    digest.bind(&mut model, scxml_path)?;
    mutate(&mut model)?;
    if !model.driver_refs.is_empty() {
        match driver_root {
            Some(root) => resolve_driver_refs_with_root(&mut model, scxml_path, root)?,
            None => resolve_driver_refs(&mut model, scxml_path)?,
        }
    }
    if matches!(language, generator::Language::C11) {
        model.c11_section_attribute_class = section_class.map(str::to_string);
    }

    // Run language-specific codegen first, then attach the parse-phase
    // deps to the resulting `GeneratedOutput`. Codegen helpers
    // (`generate*`) do not see the deps — they live one layer above,
    // bound to the parser exit. Attaching here means every backend
    // (single-file Rust/Kotlin/Go/Python + multi-file C++/C11) gets
    // the same dep channel without each `generate_*` learning about
    // build-system metadata it doesn't otherwise touch.
    let emit_options = ModelEmitOptions {
        forge,
        codegen: Some(options),
        ..ModelEmitOptions::default()
    };
    // The files are named by the machine name the parse gave the model (the
    // file stem written as an identifier), never by the stem a second time.
    let mut output = emit_model_artifacts(
        &model,
        template_dir,
        &model.name,
        scxml_path,
        language,
        &emit_options,
    )?;
    // The machine names each child it starts by its stem, so the output is
    // the machine and every child the document carries, each beside it in
    // the document's package (SCE_MESH.md §9.6.6).
    let children = emit_carried_children(
        &model,
        template_dir,
        &CarriedChildRun {
            document: scxml_path,
            language,
            host_processor_types: &options.host_processor_types,
            host_invoker_types: &options.host_invoker_types,
            digest,
        },
        &model.name,
        &emit_options,
    )?;
    for EmittedChild { output: child, .. } in children {
        output.files.extend(child.files);
        output.deps.extend(child.deps);
        output.requires.extend(child.requires);
    }
    emitted(&mut model, &mut output)?;
    output.deps.extend(preprocessor_deps);
    output.deps.sort();
    output.deps.dedup();
    Ok(output)
}

/// The name table of the Rust machine generated from `model` (docs/adr/0244),
/// or the refusal of its tables, placed as a refusal of the machine is.
pub fn rust_name_table(
    model: &SCXMLModel,
    source_name: &str,
) -> Result<name_table::NameTable, CompileError> {
    name_table::NameTable::of_rust(model).map_err(|refusal| {
        locate_codegen_error(
            forge::error::GenerateError::unsupported(format!(
                "the Rust machine's name table: {refusal}"
            )),
            source_name,
            model,
        )
    })
}

/// The backend knobs a caller sets when emitting one model's artifacts.
///
/// Every field is a naming or lowering decision the model itself cannot
/// answer, so each one is the caller's to make; the defaults are what a
/// caller that makes none gets, and they reproduce the pre-existing
/// library behaviour byte-for-byte.
#[derive(Default)]
pub struct ModelEmitOptions<'a> {
    /// Import and rendering options for kinds declared inside the machine.
    pub forge: Option<&'a ForgeCompileOptions>,
    /// Rust-backend codegen decisions (`no_std`, extra derives, and the
    /// host-served surfaces). See [`generator::StatechartCodegenOptions`].
    /// `None` is that type's own default.
    pub codegen: Option<&'a generator::StatechartCodegenOptions>,
    /// The script engine the C++ / Kotlin backends lower expressions
    /// for. `None` takes the backend's own default, which is what every
    /// caller that does not offer the choice wants.
    pub script_engine: Option<generator::ScriptEngineTarget>,
    /// Prefix for the emitted C++ namespace (`--cpp-namespace-prefix`).
    pub cpp_namespace_prefix: Option<&'a str>,
    /// Prefix for the emitted Kotlin package (`--kotlin-package-prefix`).
    pub kotlin_package_prefix: Option<&'a str>,
    /// Prefix for the emitted C11 symbol names (`--c-symbol-prefix`).
    pub c_symbol_prefix: Option<&'a str>,
    /// The variants of a document that carries feature conditions, derived
    /// and prepared as the document was ([`variant_lift::Variants::derive`]):
    /// with them a backend that keeps the variability writes one output for
    /// every build (ADR 0057 §9). `None` for any other document.
    pub variants: Option<&'a variant_lift::Variants>,
}

/// Emit every artifact one analysed model produces for one language.
///
/// ⚠ ONE SITE, on purpose, and the reason is what an inline kind cost
/// before it existed. A kind declared inside a `<data>` element is a
/// standalone kind (see [`forge::model::InlineKind`]) whose sibling
/// artifact has to be emitted next to the machine's own — and the
/// predecessor of that emission, `render_inline_kinds`, was called from
/// five places and reached one backend of six, so the same document
/// compiled to a machine that could not call its own lookup on five of
/// them. Putting the backend dispatch and the sibling emission in one
/// function means a caller cannot have one without the other.
///
/// `input_stem` names the machine's files: the machine name the model was
/// parsed under, the file stem written as an identifier
/// ([`model::statechart_machine_name`]), or a carried child's synthesised
/// name. `source_name` is the document's path: it names the file in
/// diagnostics and it is the directory a sibling kind's imports resolve
/// against.
pub fn emit_model_artifacts(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    source_name: &str,
    language: generator::Language,
    options: &ModelEmitOptions<'_>,
) -> Result<generator::GeneratedOutput, CompileError> {
    // docs/adr/0107, D8: a standard host type is served on the lanes its
    // entry names, and a machine that runs one is refused for any other lane,
    // on the `<invoke>` that runs it. Here because every route that writes a
    // backend's machine comes through here (`generate`, `check`, the
    // document set and each child a document carries), and the parse that
    // holds the type to its records does not know the lane. The Interpreter's
    // lane is asked where a document is lowered for it (`static_js`).
    forge::standard_host::refuse_unserved(
        model,
        forge::standard_host::HostLane::Generated(language),
    )
    .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0109, D17: the records of a signing or a sealing the machine
    // runs hold their bounds as this build resolved them, and a build that
    // moved one bound of a relation and not the other is refused here, where
    // the machine is written, on the `<invoke>` that reads both.
    forge::standard_host::refuse_broken_bound_relations(model)
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0109, D0: an enum field of a typed host-run request is read on
    // the lanes that build it, and refused by name on every other, here for
    // the same reason the refusal above is.
    forge::standard_host::refuse_enum_request_fields(
        model,
        forge::standard_host::HostLane::Generated(language),
    )
    .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0109, D0 and D9: a record a COSE operation signs, seals,
    // verifies or opens by name is encoded and decoded on the lanes whose
    // runtime holds the record codec, and refused by name on every other.
    forge::payload_record::refuse_unread(
        model,
        forge::standard_host::HostLane::Generated(language),
    )
    .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0114, D1 and Scope: a fact said into the session's journal is
    // made by the host core that keeps the journal, the Rust one, and refused by
    // name on every other lane.
    forge::journal::refuse_unkept(model, forge::standard_host::HostLane::Generated(language))
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0238, step 8: a person said to stand no more is ended by the write of
    // the host core that keeps the members of open machines, the Rust one, and refused
    // by name on every other lane.
    forge::revocation::refuse_unserved(model, forge::standard_host::HostLane::Generated(language))
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0151, D10: no value that leaves a machine depends on a row of a
    // filtered table. Certified where the machine is written, on every lane,
    // before a lane says whether it keeps the views the machine holds; the
    // model of a machine that leaks is still written, so a statement of two
    // runs can find the leak as well.
    forge::view::flows::certify(model, source_name)
        .map_err(|refused| model.with_enclosing_anchor(refused))?;
    // docs/adr/0151, D9 and D11: a view a machine holds is kept by the lane
    // that prints its circuit, the Rust one, and refused by name on every
    // other lane.
    forge::view::held::refuse_unkept(model, forge::standard_host::HostLane::Generated(language))
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0114, D1: a child started locally keeps what it says in its own
    // engine, which no host core takes, on every lane.
    forge::journal::refuse_facts_of_children(model)
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0185, D8 and docs/adr/0163, D12: a text codec, a print or a lift
    // by a codec's grammar, is written on the lanes whose runtime holds the
    // printer of a type's JSON binding and the reader of a text by a plan, and
    // refused by name on every other, on the statement, here for the reason
    // the refusals above are.
    forge::print::refuse_unserved(model, forge::standard_host::HostLane::Generated(language))
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0170, the amendment of order step 6, item 11: a statechart that
    // imports a seam is generated for the lanes whose machine calls one, and
    // refused by name at the import on every other, here for the reason the
    // refusals above are.
    forge::seam_call::refuse_unserved(model, forge::standard_host::HostLane::Generated(language))
        .map_err(|refused| locate_codegen_error(refused, source_name, model))?;
    // docs/adr/0169, D2 item 5: what a macrostep of the machine costs, held to
    // the budget its document declares, or the default of a macrostep, and to
    // its deployment's budget of a reaction, here because every route that
    // writes a backend's machine comes through here, and alike for every lane.
    if let Some(refused) =
        macrostep_cost::MacrostepCost::of(model, import_base_dir(model, source_name)).refusal(model)
    {
        return Err(locate_codegen_error(refused, source_name, model));
    }
    // docs/adr/0169, D2 item 4: a machine whose internal queue a loop grows
    // without end is refused, where every lane writes it, as the budget is
    // above; after the budget, so a budget declared over such a machine is
    // refused by its own name. A document the static lowering refuses is not
    // judged here: each lane's lowering refuses it.
    if let Some(refused) = internal_queue_bound::InternalQueueBound::of_document(model)
        .ok()
        .and_then(|bound| bound.refusal(&model.name))
    {
        return Err(locate_codegen_error(refused, source_name, model));
    }
    // docs/SCE_TEST_PROFILE.md §11.9: a `test-component` is read and checked
    // on every backend, and a backend generates one only once the profile's
    // runtime lands there (`codegen_matrix::TEST_COMPONENT_BACKENDS`); every
    // route that writes a machine comes through here. Where it has landed, the
    // machine is the statechart's, lowered through the doors of §12.3 once for
    // every backend (`test_component::snapshot::lower`).
    let lowered_component;
    let model = if model.test_component.is_none() {
        model
    } else if forge::codegen_matrix::TEST_COMPONENT_BACKENDS.contains(&language) {
        lowered_component = test_component::snapshot::lower(model, language)
            .map_err(|e| locate_codegen_error(e, source_name, model))?;
        &lowered_component
    } else {
        return Err(forge::error::Located::new(
            forge::test_profile::document_not_generated(
                model.kind(),
                &model.name,
                model.source_location.clone(),
            )
            .into(),
            source_name,
            model.source_location.as_ref().and_then(|at| at.line),
            model.source_location.as_ref().and_then(|at| at.col),
        ));
    };
    // ADR 0057 §6: a document that carries feature conditions is generated one
    // variant at a time, except by a backend that keeps the variability in
    // its output (§9), given the variants. The parse of a selection
    // (`--features`) is a plain document and passes here; the document as
    // written would be the variant with every feature on, which nobody chose.
    if let Some(line) = model.product_line.as_ref().filter(|line| line.is_gated()) {
        let selection_required = || -> Result<generator::GeneratedOutput, CompileError> {
            Err(forge::error::Located::new(
                forge::error::GenerateError::CodegenFeatureSelectionRequired {
                    model: line.model_name().to_string(),
                    language: forge::codegen_matrix::language_wire_name(language).to_string(),
                }
                .into(),
                source_name,
                None,
                None,
            ))
        };
        return match (language, options.variants) {
            (generator::Language::Rust, Some(variants)) => emit_lifted_artifacts(
                model,
                template_dir,
                input_stem,
                source_name,
                options,
                variants,
                &variant_dialect::rust::Rust,
            ),
            (language @ (generator::Language::C11 | generator::Language::Cpp), Some(variants)) => {
                emit_lifted_artifacts(
                    model,
                    template_dir,
                    input_stem,
                    source_name,
                    options,
                    variants,
                    &variant_dialect::preprocessor::Preprocessor::new(
                        language,
                        line.model().features().map(|f| line.model().name(f)),
                    ),
                )
            }
            // The Swift reader is native code behind `swift-reader` (ADR 0057
            // §10): a build without it generates Swift one variant at a time.
            (generator::Language::Swift, Some(variants)) => {
                #[cfg(feature = "swift-reader")]
                {
                    emit_lifted_artifacts(
                        model,
                        template_dir,
                        input_stem,
                        source_name,
                        options,
                        variants,
                        &variant_dialect::swift::Swift::new(
                            line.model().features().map(|f| line.model().name(f)),
                        ),
                    )
                }
                #[cfg(not(feature = "swift-reader"))]
                {
                    let _ = variants;
                    selection_required()
                }
            }
            // Every backend is named: one added to `Language` is decided here, not
            // inherited from the arm (`a_backend_is_decided_at_every_site_and_listed_once`).
            (
                generator::Language::Rust
                | generator::Language::C11
                | generator::Language::Cpp
                | generator::Language::Swift,
                None,
            )
            | (
                generator::Language::Kotlin | generator::Language::Go | generator::Language::Python,
                _,
            ) => selection_required(),
        };
    }
    emit_artifacts_within(
        model,
        template_dir,
        input_stem,
        source_name,
        language,
        options,
        &generator::RustBounds::of(model),
    )
}

/// The digest of the source set a run writes its files under, as the run
/// gives it to each machine it generates ([`RunDigest::bind`]).
///
/// Three runs, three answers, and each is the run's to state: a run that
/// writes drift-headed files has the digest those files embed; a run that
/// writes files with no digest to embed (the library entry points) refuses a
/// declaration whose output carries one; and a run that writes nothing
/// (`check`) renders the machine and drops it, so it neither binds nor
/// refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunDigest<'a> {
    /// The run's files embed this digest (lower-case hex).
    Of(&'a str),
    /// The run writes files and has no digest to give them; the text names
    /// the route in the refusal ([`refuse_unbound_digest_outputs`]).
    Unavailable(&'a str),
    /// The run writes nothing.
    NotWritten,
}

impl RunDigest<'_> {
    /// Give `model` this run's digest ([`bind_run_digest`]), or refuse it,
    /// naming `source`, when it declares an output carrying a digest the run
    /// does not have.
    pub fn bind(self, model: &mut SCXMLModel, source: &str) -> Result<(), CompileError> {
        match self {
            RunDigest::Of(source_hex) => {
                bind_run_digest(model, source_hex);
                Ok(())
            }
            RunDigest::Unavailable(route) => refuse_unbound_digest_outputs(model, source, route),
            RunDigest::NotWritten => Ok(()),
        }
    }
}

/// What a run that generates a document gives every child the document
/// carries ([`carried_children`]).
#[derive(Debug, Clone, Copy)]
pub struct CarriedChildRun<'a> {
    /// The document's path as the run names it. The relative references the
    /// author of a child written in it wrote resolve from its directory, as
    /// the document's own do. A child's diagnostics name the document that
    /// holds its text and its invoke path, or a standard statechart's library
    /// name ([`CarriedChild::label`]), never a file of the run.
    pub document: &'a str,
    /// The backend the run generates for.
    pub language: generator::Language,
    /// The `<send>` types the host serves (§scxml-6.2.5): the document's
    /// declaration, which is the tree's (docs/adr/0045). The host serves every
    /// session the document's machine starts, so a child's `<send type>`
    /// naming one is the host's as the parent's is.
    pub host_processor_types: &'a [String],
    /// The `<invoke>` types the host runs (§scxml-6.4.1), handed down the
    /// tree as `host_processor_types` is: the invokers serve every session,
    /// each request naming the session that made it, so a child's
    /// `<invoke type>` naming one is host-run and not refused as undeclared.
    pub host_invoker_types: &'a [String],
    /// The digest the run's files embed, which a child declaring its
    /// transition table or function is bound to as a root is.
    pub digest: RunDigest<'a>,
}

/// One child a document carries, prepared as the run that generates the
/// document renders it ([`carried_children`]).
#[derive(Debug, Clone)]
pub struct CarriedChild {
    /// The stem its machine and every file beside it are named by:
    /// `<parent>__sce_synth_invoke__<id>` (SCE_MESH.md §9.6.6).
    pub stem: String,
    /// The name its diagnostics carry until they are placed on a row its
    /// author wrote ([`Self::place`]), and the one a record that cannot be
    /// placed keeps: for a child written in-line, the document that holds its
    /// text as the run names it and its invoke path
    /// (`<document>#<invoke path>`, [`inline_child_label`]); for a standard
    /// statechart, its library name ([`CarriedOrigin::label`]).
    pub label: String,
    /// Its model: analysed, given the host's declaration and the run's
    /// digest.
    pub model: SCXMLModel,
    /// Where its author wrote it, which places every record raised against
    /// it.
    pub origin: CarriedOrigin,
}

impl CarriedChild {
    /// `refused`, raised against this child under [`Self::label`] (its
    /// rendering by a backend, its host's declaration), placed where its
    /// author wrote it, as every refusal of a carried child is
    /// ([`CarriedOrigin::place`]).
    pub fn place(&self, refused: CompileError) -> CompileError {
        self.origin.place(refused)
    }
}

/// A carried child and every file its run emits for it
/// ([`emit_carried_children`]).
pub struct EmittedChild {
    /// The child, as it was rendered.
    pub child: CarriedChild,
    /// Its machine and every artifact beside it: a declared transition
    /// function, a kind declared inside it.
    pub output: generator::GeneratedOutput,
}

/// Every child `document` carries, at any depth, that a run generating it
/// writes beside it, in the order [`model::SCXMLModel::inline_child_invokes`]
/// gives them (a child before the children it starts), each prepared as that
/// run renders it.
///
/// A carried child is one written in `<content>` or named by its library name
/// (`sce:std/...`): the parser holds its document in memory, its machine is a
/// file of the run, and the machine that starts it names that file. So one
/// preparation serves every route that writes or judges a document: `generate`
/// and `orchestrate` write what this yields, `check` renders it and reports
/// the verdict `generate` would reach, and `generate-w3c` writes it into a
/// suite. A child prepared on one route alone is a verdict another never
/// reaches (the standard list, which calls imported algorithms, refused
/// `generate -l go` without a module prefix while `check -l go` accepted the
/// document).
///
/// A child a deploy placed on another partition is not one of them
/// ([`model::ScxmlInvokeInfo::carries_a_child_written_with_its_parent`]): its
/// machine is generated with the deploy by the run of that partition, from
/// the document this run writes, so each of its files has that one producer.
/// It is still asked the gate, which judges what the document carries.
///
/// Each child is:
/// - started by its parent, so it templates on the parent's type on every
///   backend but C11, whose child templates detect communication with the
///   parent from the document and break under the override;
/// - analysed with the relative references its author wrote resolved from
///   the document's directory, and given the host's declaration, a refusal of
///   which stands where the child is written;
/// - one the generator can generate: a child it cannot generate refuses the
///   document, on the row its author wrote
///   ([`analyzer::can_generate_carried_children`], which the document's own
///   gate asks as well), since a run that left the child out wrote a machine
///   naming a file nobody wrote and exited 0;
/// - bound to the run's digest ([`RunDigest::bind`]), after its declaration was
///   judged with the document's: its transition table and function are
///   written beside its machine, named after its stem, and a refusal of the
///   declaration is placed where its author wrote it, at any depth;
/// - given the place its author wrote it ([`CarriedOrigin`]). A child written
///   in-line is named by the document whose text holds it and its invoke path
///   ([`inline_child_provenance`], `// From:`), and its positions lead into
///   that document's text, through every enclosing child and expansion, so
///   its markers and its sourcemap rows name the rows its author wrote. A
///   standard statechart is named by its library name, and keeps its own
///   positions. Never a file the run writes: a `.scxml` of the child that a
///   run leaves in its output is a copy for a later step to read, and a copy
///   is not where anybody edits the child.
pub fn carried_children(
    document: &SCXMLModel,
    run: &CarriedChildRun<'_>,
) -> Result<Vec<CarriedChild>, CompileError> {
    analyzer::can_generate_carried_children(document)?;
    let mut children = Vec::new();
    for (invoke, origin) in document.written_carried_origins() {
        let Some(carried) = invoke.inline_child.as_deref() else {
            continue;
        };
        let stem = invoke.child_name.as_str();
        if stem.is_empty() {
            continue;
        }
        let label = origin.label();
        let mut model = carried.clone();
        if run.language != generator::Language::C11 {
            model.has_parent_communication = true;
        }
        model.runs_on_its_parents_stack = true;
        // The directory the child's relative references resolve from is the
        // document's, where its author wrote them.
        analyzer::analyze(&mut model, run.document);
        // A refusal is raised under the label the child was parsed under and
        // placed where its author wrote it, as its judgement is
        // (`carried_transition_function_findings`): through the text of every
        // machine above it, so a child of a child is placed in the document as
        // one of the document's own is.
        host_processor_analyzer::declare_host_surfaces(
            &mut model,
            run.host_processor_types,
            run.host_invoker_types,
        )
        .map_err(|refused| {
            origin.place(forge::error::Located::new(
                forge::error::ForgeError::from(refused),
                label.as_str(),
                None,
                None,
            ))
        })?;
        run.digest
            .bind(&mut model, &label)
            .map_err(|refused| origin.place(refused))?;
        // Placed where the document is: the same linker section on C11.
        model
            .c11_section_attribute_class
            .clone_from(&document.c11_section_attribute_class);
        // Named and placed where its author wrote it, after every refusal above
        // was moved by the positions it was raised in.
        model.scxml_source_path = origin.provenance();
        model.inline_invoke_path = origin.invoke_path();
        model.authored_positions = origin.positions().cloned();
        children.push(CarriedChild {
            stem: stem.to_string(),
            label,
            model,
            origin,
        });
    }
    Ok(children)
}

/// Every child `document` carries ([`carried_children`]), each emitted as a
/// machine of the run with every artifact beside it
/// ([`emit_model_artifacts`], under `options`, the document's), and placed in
/// the package of the machine named `adopter` ([`place_in_package`]).
///
/// The one operation every route that generates a statechart writes its
/// children through: `generate` (and `check`, which renders and drops them),
/// the library's file entry points, and the document-set compile
/// (`orchestrate`). The machine that starts a child names it, unqualified, by
/// its stem; a run that writes the document and not this leaves a machine
/// naming a file nobody wrote.
///
/// `adopter` is the name of the machine whose package the children join: the
/// document's own, or under `generate --as-child --parent-stem` the parent's
/// that adopts the document.
pub fn emit_carried_children(
    document: &SCXMLModel,
    template_dir: &Path,
    run: &CarriedChildRun<'_>,
    adopter: &str,
    options: &ModelEmitOptions<'_>,
) -> Result<Vec<EmittedChild>, CompileError> {
    carried_children(document, run)?
        .into_iter()
        .map(|child| -> Result<EmittedChild, CompileError> {
            // Named by its label, whose directory is the one a kind declared
            // in it resolves its imports from: the document's for a child
            // written in-line, the library's for a standard statechart.
            let mut output = emit_model_artifacts(
                &child.model,
                template_dir,
                &child.stem,
                &child.label,
                run.language,
                options,
            )
            .map_err(|refused| child.place(refused))?;
            place_in_package(
                &mut output,
                run.language,
                &child.model.name,
                &child.stem,
                adopter,
                options.kotlin_package_prefix,
            );
            Ok(EmittedChild { child, output })
        })
        .collect()
}

/// Move the machine `name`, written to the files of `stem`, from the package
/// its own name derives into the package of the machine named `adopter`.
///
/// Go and Kotlin name a machine's package after the machine
/// ([`generator::go_machine_package`], [`generator::kotlin_machine_package`]),
/// and a machine names the children it starts unqualified, so a child left in
/// a package of its own is a second package in one directory, which Go
/// refuses and against which Kotlin cannot resolve the name. Only the
/// machine's own file is re-addressed: a sibling artifact carries a package
/// derived from its own name, and a replace over every file would re-address
/// any whose package merely starts with the machine's. The other backends
/// carry no package header to re-address: C++ and C scope by namespace and
/// symbol prefix, Rust by module path at the consuming crate, Python and
/// Swift by file.
pub fn place_in_package(
    output: &mut generator::GeneratedOutput,
    language: generator::Language,
    name: &str,
    stem: &str,
    adopter: &str,
    kotlin_package_prefix: Option<&str>,
) {
    let (machine_file, from, to) = match language {
        generator::Language::Kotlin => (
            format!("{stem}Sm.kt"),
            generator::kotlin_machine_package(kotlin_package_prefix, name),
            generator::kotlin_machine_package(kotlin_package_prefix, adopter),
        ),
        generator::Language::Go => (
            crate::go_file_name::go_file_name(stem, "_sm"),
            generator::go_machine_package(name),
            generator::go_machine_package(adopter),
        ),
        generator::Language::Rust
        | generator::Language::Cpp
        | generator::Language::Python
        | generator::Language::C11
        | generator::Language::Swift => return,
    };
    if from == to {
        return;
    }
    let (from, to) = (format!("package {from}"), format!("package {to}"));
    for (file, code) in output.files.iter_mut() {
        if *file == machine_file {
            *code = code.replace(&from, &to);
        }
    }
}

/// One output for every build of the product line `model` is written as
/// (ADR 0057 §9 and §10): each distinct variant generated by the backend of
/// `dialect` as any document is, with the document's bounds, which hold each
/// of them, and the files merged in the dialect
/// ([`variant_merge::merge_folding`]), each part the variants share written
/// once, each part some write under the selector of those that write it, and
/// each number the dialect's reader marks that differs across them, a row's
/// reference into a dense table among them, as one expression over the
/// builds (docs/adr/0234).
///
/// The output is then held, for every build the product line tells apart, to
/// what that build's variant generates alone, each source of the dialect
/// resolved for the build ([`variant_lift::Variants::first_mismatch`]). A build
/// for which they differ, or a difference no selector can stand before,
/// refuses the generation (`codegen/feature-lifting-mismatch`): never an
/// output wrong for some build.
fn emit_lifted_artifacts<D: variant_dialect::Dialect>(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    source_name: &str,
    options: &ModelEmitOptions<'_>,
    variants: &variant_lift::Variants,
    dialect: &D,
) -> Result<generator::GeneratedOutput, CompileError> {
    let bounds = generator::RustBounds::of(model);
    let outputs = variants
        .variants()
        .iter()
        .map(|variant| {
            emit_artifacts_within(
                &variant.model,
                template_dir,
                input_stem,
                source_name,
                dialect.backend(),
                options,
                &bounds,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let refused = |difference: String, features: &[String]| {
        forge::error::Located::new(
            forge::error::GenerateError::CodegenFeatureLiftingMismatch {
                model: variants.product_line().model_name().to_string(),
                language: forge::codegen_matrix::language_wire_name(dialect.backend()).to_string(),
                features: features.to_vec(),
                difference,
            }
            .into(),
            source_name,
            None,
            None,
        )
    };
    let names = |output: &generator::GeneratedOutput| -> Vec<String> {
        output.files.iter().map(|(name, _)| name.clone()).collect()
    };
    let written = names(&outputs[0]);
    if let Some((variant, output)) = variants
        .variants()
        .iter()
        .zip(&outputs)
        .find(|(_, output)| names(output) != written)
    {
        return Err(refused(
            format!(
                "the variant writes the files {:?} where another writes {written:?}",
                names(output)
            ),
            &variant.features,
        ));
    }
    let spell = |set: &variant_merge::VariantSet, within: &variant_merge::VariantSet| {
        dialect.spell(&variants.selector_of(set, within))
    };
    let below = |lower: usize, upper: usize| variants.below(lower, upper);
    let mut files = Vec::with_capacity(written.len());
    for (index, name) in written.iter().enumerate() {
        let sources: Vec<(variant_merge::VariantSet, &str)> = outputs
            .iter()
            .enumerate()
            .map(|(variant, output)| (BTreeSet::from([variant]), output.files[index].1.as_str()))
            .collect();
        let merged = if dialect.is_source(name) {
            variant_merge::merge_folding(&sources, dialect, &spell, &below).map_err(
                |variant_merge::Unmerged(why)| refused(format!("in `{name}`, {why}"), &[]),
            )?
        } else {
            match sources.iter().find(|(_, text)| *text != sources[0].1) {
                Some(_) => {
                    return Err(refused(
                        format!("`{name}` is not the same text in every variant"),
                        &[],
                    ))
                }
                None => sources[0].1.to_string(),
            }
        };
        files.push((name.clone(), merged));
    }
    let guarded = dialect.guarded_file(input_stem);
    let (_, guarded_source) = files
        .iter_mut()
        .find(|(name, _)| *name == guarded)
        .unwrap_or_else(|| {
            panic!(
                "a {} generation writes `{guarded}`, the file a build of the statechart reads",
                dialect.name()
            )
        });
    push_requirement_refusals(dialect, guarded_source, variants.product_line());
    let references: Vec<Vec<(String, String)>> =
        outputs.iter().map(|output| output.files.clone()).collect();
    let mismatch = variants
        .first_mismatch(dialect, &files, &references)
        .map_err(|e| {
            locate_codegen_error(
                forge::error::GenerateError::TemplateRender(format!(
                    "the generated {} does not parse: {e}",
                    dialect.name()
                )),
                source_name,
                model,
            )
        })?;
    if let Some(mismatch) = mismatch {
        return Err(refused(mismatch.difference, &mismatch.features));
    }
    // A build compiles one variant of the guarded file, so it links what any
    // variant requires.
    let requires: BTreeSet<generator::RuntimeRequirement> = outputs
        .iter()
        .flat_map(|output| output.requires.iter().copied())
        .collect();
    let mut deps: Vec<PathBuf> = outputs.into_iter().flat_map(|output| output.deps).collect();
    deps.sort();
    deps.dedup();
    Ok(generator::GeneratedOutput {
        files,
        deps,
        requires,
        // A statechart shares no codec body.
        shared: Vec::new(),
    })
}

/// Write the edges of `line`'s feature model into `source`, the dialect's
/// guarded file, as refusals (ADR 0057 §6): the output is written for every
/// build the model admits, its conditions in a canonical form that leaves
/// implied features out, so a build that breaks *requires* would compile code
/// the model never allowed. The output carries the check of the edges it
/// relies on, and a build cannot include the one and leave the other out.
///
/// No build the model admits holds a refusal's selector, so the check of the
/// lifted output, which resolves it for each such build, finds every refusal
/// gone, as it is from the output each variant generates alone.
fn push_requirement_refusals<D: variant_dialect::Dialect>(
    dialect: &D,
    source: &mut String,
    line: &product_line::ProductLine,
) {
    let refusals = feature_selector::Refusal::of_model(line.model());
    if refusals.is_empty() {
        return;
    }
    if !source.ends_with('\n') {
        source.push('\n');
    }
    source.push('\n');
    source.push_str(&dialect.guard(&refusals, line.model_name()));
}

/// [`emit_model_artifacts`] for a model generated as it stands, the Rust
/// machine's buffers sized by `bounds`.
fn emit_artifacts_within(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    source_name: &str,
    language: generator::Language,
    options: &ModelEmitOptions<'_>,
    bounds: &generator::RustBounds,
) -> Result<generator::GeneratedOutput, CompileError> {
    let engine_for = |lang: generator::Language| {
        options
            .script_engine
            .unwrap_or_else(|| lang.default_script_engine_target())
    };
    // docs/adr/0174, D1 and D2: the units the build names by their path, among the
    // documents the machine reaches, each with the digest of the document read here, on
    // every lane whose statechart names a unit by its path. The run refuses the mapping on
    // any other lane before it reaches here.
    let externs = match options.forge {
        Some(forge) if forge::extern_unit::STATECHART_LANES.contains(&language) => {
            forge::extern_unit::statechart_units(
                model,
                source_name,
                &forge.externs,
                &forge.include_dirs,
                language,
            )?
        }
        _ => forge::extern_unit::ExternUnits::default(),
    };
    let mut output = match language {
        generator::Language::Rust => {
            let code = generator::generate_rust_within(
                model,
                template_dir,
                options
                    .codegen
                    .unwrap_or(&generator::StatechartCodegenOptions::default()),
                bounds,
                &externs,
            )
            .map_err(|e| locate_codegen_error(e, source_name, model))?;
            generator::GeneratedOutput {
                files: vec![(format!("{input_stem}_sm.rs"), code)],
                ..Default::default()
            }
        }
        generator::Language::Cpp => generator::generate_cpp_for_engine(
            model,
            template_dir,
            input_stem,
            options.cpp_namespace_prefix,
            engine_for(generator::Language::Cpp),
            &externs,
        )
        .map_err(|e| locate_codegen_error(e, source_name, model))?,
        generator::Language::Kotlin => {
            let code = generator::generate_kotlin_for_engine(
                model,
                template_dir,
                options.kotlin_package_prefix,
                engine_for(generator::Language::Kotlin),
            )
            .map_err(|e| locate_codegen_error(e, source_name, model))?;
            generator::GeneratedOutput {
                files: vec![(format!("{input_stem}Sm.kt"), code)],
                ..Default::default()
            }
        }
        generator::Language::Go => {
            let code = generator::generate_go_for_module(
                model,
                template_dir,
                options
                    .forge
                    .and_then(|forge| forge.go_module_prefix.as_deref()),
            )
            .map_err(|e| locate_codegen_error(e, source_name, model))?;
            generator::GeneratedOutput {
                files: vec![(crate::go_file_name::go_file_name(input_stem, "_sm"), code)],
                ..Default::default()
            }
        }
        generator::Language::Python => {
            let code = generator::generate_python(model, template_dir)
                .map_err(|e| locate_codegen_error(e, source_name, model))?;
            generator::GeneratedOutput {
                files: vec![(format!("{input_stem}_sm.py"), code)],
                ..Default::default()
            }
        }
        generator::Language::C11 => {
            generator::generate_c11(model, template_dir, input_stem, options.c_symbol_prefix)
                .map_err(|e| locate_codegen_error(e, source_name, model))?
        }
        generator::Language::Swift => {
            let code = generator::generate_swift(model, template_dir)
                .map_err(|e| locate_codegen_error(e, source_name, model))?;
            generator::GeneratedOutput {
                files: vec![(format!("{input_stem}_sm.swift"), code)],
                ..Default::default()
            }
        }
    };
    // The transition function a document may declare (SCE Accepted Subset
    // §2.21) is a file beside the machine's, emitted at this one site for the
    // reason the inline kinds below are: a caller cannot have the machine
    // without it. It is named under the roots the run gave the machine.
    output.files.extend(
        generator::transition_function_files(
            model,
            generator::TemplateSource::Directory(template_dir),
            input_stem,
            language,
            generator::TransitionFunctionNaming {
                cpp_namespace_prefix: options.cpp_namespace_prefix,
                kotlin_package_prefix: options.kotlin_package_prefix,
                c_symbol_prefix: options.c_symbol_prefix,
            },
        )
        .map_err(|e| locate_codegen_error(e, source_name, model))?,
    );
    emit_inline_kind_siblings(
        model,
        source_name,
        language,
        options.forge.unwrap_or(&ForgeCompileOptions::default()),
        &mut output,
    )?;
    if model.test_component.is_some() {
        forge::named_units::check_component(
            &model.forge_imports,
            import_base_dir(model, source_name),
            source_name,
            language,
        )?;
    }
    Ok(output)
}

/// The directory what `model`'s author wrote it imports is resolved from,
/// given the path `scxml_path` it was read under. A machine written in-line is
/// named by the document that holds it and its invoke path, and its author
/// wrote what it imports from that document.
fn import_base_dir<'p>(model: &SCXMLModel, scxml_path: &'p str) -> &'p Path {
    let document = model
        .inline_invoke_path
        .as_deref()
        .and_then(|path| inline_child_document(scxml_path, path))
        .unwrap_or(scxml_path);
    Path::new(document)
        .parent()
        .unwrap_or_else(|| Path::new("."))
}

/// Emit one sibling artifact per kind the statechart declares in place.
///
/// A kind declared inside a `<data>` element is a standalone kind, so it
/// is compiled by the standalone path and its files are added beside the
/// machine's. The name is `<machine>_<data id>`, which the parser
/// already built and the document carries.
///
/// Shared by the filesystem and in-memory artifact entry points.
fn emit_inline_kind_siblings(
    model: &SCXMLModel,
    scxml_path: &str,
    language: generator::Language,
    options: &ForgeCompileOptions,
    output: &mut generator::GeneratedOutput,
) -> Result<(), CompileError> {
    if model.inline_kinds.is_empty() {
        return Ok(());
    }
    let base_dir = import_base_dir(model, scxml_path);
    let in_place = ForgeCompileOptions {
        declared_in_place: true,
        ..options.clone()
    };
    for inline in &model.inline_kinds {
        let sibling = compile_forge_from_parsed(
            &inline.forge,
            DocumentLabel {
                // Read, never rebuilt. The parser already composed
                // `<machine>_<id>` and every symbol in the document was
                // derived from it; a second `format!` here would be a
                // second spelling of one name, and the two would agree
                // only until one of them was edited.
                identifier: inline.forge.document.name(),
                diagnostic_label: scxml_path,
            },
            language,
            base_dir,
            &in_place,
        )?;
        for (name, code) in sibling.files {
            // A sibling that would overwrite the machine's own file is
            // refused rather than silently winning: `<data id="sm">`
            // names `<machine>_sm`, which is the statechart's own stem
            // on four of the six backends.
            if output.files.iter().any(|(existing, _)| *existing == name) {
                return Err(CompileError::from(forge::error::Located::in_file(
                    forge::error::ForgeError::from(forge::error::ValidationError::DuplicateId {
                        kind: forge::model::ForgeKind::Statechart,
                        what: "generated file".into(),
                        id: name,
                    }),
                    scxml_path,
                )));
            }
            output.files.push((name, code));
        }
        output.deps.extend(sibling.deps);
        output.requires.extend(sibling.requires);
    }
    Ok(())
}

/// Compile SCXML file for a specific language (filesystem-based).
/// String-returning shim over [`compile_scxml_lang_typed`].
pub fn compile_scxml_lang(
    scxml_path: &str,
    template_dir: &Path,
    language: generator::Language,
) -> Result<generator::GeneratedOutput, String> {
    compile_scxml_lang_typed(scxml_path, template_dir, language).map_err(|e| e.to_string())
}

/// Locate template directory for a specific language.
pub fn locate_template_dir_for(
    language: generator::Language,
) -> Result<std::path::PathBuf, TemplatesNotFound> {
    // Scoping is owned by `Language::template_subdir` so the filesystem
    // source and the embedded registry cannot disagree about where a
    // language's templates live.
    let subdir = language.template_subdir();
    let base = locate_template_base()?;
    Ok(if subdir.is_empty() {
        base
    } else {
        base.join(subdir)
    })
}

/// [`locate_template_dir_for`] for a caller with no error to return; see
/// [`find_template_base`].
pub fn find_template_dir_for(language: generator::Language) -> std::path::PathBuf {
    locate_template_dir_for(language).unwrap_or_else(|missing| panic!("{missing}"))
}

/// The verdict [`compile_forge_file`] reaches for one document, as
/// [`check_forge_files`] answers it: the path, and the diagnostic records of its
/// refusal, empty when the document generates.
#[derive(Debug, Clone)]
pub struct ForgeFileCheck {
    pub path: PathBuf,
    pub diagnostics: Vec<forge::diagnostic::Diagnostic>,
}

impl ForgeFileCheck {
    /// Whether the document generates for the language it was checked for.
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Check every forge document of `paths` for `language` and answer each one's
/// verdict, in the order given, writing nothing (docs/adr/0078 §3).
///
/// A consumer that regenerates a set of codecs at a new SCE pin calls this
/// first, and writes its generated tree only when every verdict passed: a
/// generation that writes each document as it goes leaves a tree that is half
/// one pin and half the other when a later document is refused. One call names
/// every refused document, where generating them stops at the first. Within one
/// document the verdict is the first refusal `generate` would give, with every
/// record that refusal expands to.
pub fn check_forge_files(
    paths: &[PathBuf],
    language: generator::Language,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Vec<ForgeFileCheck> {
    use forge::diagnostic::ToDiagnostics;
    let mut reached: Vec<PathBuf> = paths.to_vec();
    let mut checks: Vec<ForgeFileCheck> = paths
        .iter()
        .map(|path| ForgeFileCheck {
            path: path.clone(),
            diagnostics: match compile_forge_file(path, language, include_dirs, options) {
                Ok(output) => {
                    reached.extend(output.deps);
                    Vec::new()
                }
                Err(refused) => refused.to_diagnostics(),
            },
        })
        .collect();
    // One compile sees one document and its imports, so only the whole set can
    // tell a capacity whose codec is misspelled from one for another document.
    if checks.iter().all(ForgeFileCheck::passed) {
        checks.extend(unreached_capacities(&reached, include_dirs, options));
        checks.extend(chains_of_one_site(&reached, include_dirs));
    }
    checks
}

/// A verdict for the first two chains of the documents of `reached` whose sites
/// are one number (docs/adr/0225, D7, sixteenth amendment), `None` where no two
/// are. One compile holds the chains of its document and of those its imports
/// reach, so only the set holds those of two documents neither of which imports
/// the other. It stands under the later chain's document.
fn chains_of_one_site(reached: &[PathBuf], include_dirs: &[PathBuf]) -> Option<ForgeFileCheck> {
    use forge::diagnostic::ToDiagnostics;
    let mut sites = forge::chain_site::ChainSites::default();
    for path in reached {
        let path_text = path.to_string_lossy();
        let Ok(loaded) = load_forge_source(path, include_dirs) else {
            continue;
        };
        let label = DocumentLabel::for_input_path(&path_text);
        let Ok(Some(document)) = forge::parser::parse_forge(loaded.text(), label) else {
            continue;
        };
        let held = sites.hold(&document, |line| {
            loaded
                .positions
                .authored_location(&forge::error::SourceLocation {
                    file: path_text.to_string(),
                    line,
                    col: None,
                })
        });
        if let Err(refused) = held {
            return Some(ForgeFileCheck {
                path: path.clone(),
                diagnostics: refused.to_diagnostics(),
            });
        }
    }
    None
}

/// A verdict for each codec the deployment states a capacity of and no document
/// of `reached` is (docs/adr/0077 §7): left alone, a misspelled name would leave
/// a field at its bound with nothing said. It stands under the deploy input,
/// which is what to change.
fn unreached_capacities(
    reached: &[PathBuf],
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Vec<ForgeFileCheck> {
    use forge::diagnostic::ToDiagnostics;
    const DEPLOY_INPUT: &str = "deploy";
    let names: BTreeSet<String> = reached
        .iter()
        .filter_map(|path| {
            let loaded = load_forge_source(path, include_dirs).ok()?;
            let path_text = path.to_string_lossy();
            let label = DocumentLabel::for_input_path(&path_text);
            let document = forge::parser::parse_forge(loaded.text(), label).ok()??;
            Some(document.name().to_string())
        })
        .collect();
    options
        .codec_capacities
        .iter()
        .filter(|(codec, _)| !names.contains(*codec))
        .map(|(codec, fields)| {
            let refused = forge::error::Located::new(
                forge::error::ValidationError::CodecCapacityInvalid {
                    codec: codec.clone(),
                    field: fields.keys().next().cloned().unwrap_or_default(),
                    rule: "no document of the set is a codec of this name".to_string(),
                }
                .into(),
                DEPLOY_INPUT,
                None,
                None,
            );
            ForgeFileCheck {
                path: PathBuf::from(DEPLOY_INPUT),
                diagnostics: refused.to_diagnostics(),
            }
        })
        .collect()
}

/// Compile a forge document straight from a path.
///
/// The file-facing counterpart to [`compile_scxml`], which the forge
/// half of the pipeline lacked: read, expand, parse, generate. A
/// consumer that only wants code out of a file should not have to
/// discover the order those four steps go in.
///
/// `output.deps` carries the preprocessor inputs as well as the
/// `<sce:import>` closure, so a build script can hand the whole list to
/// `cargo:rerun-if-changed` and have template edits trigger a rebuild.
pub fn compile_forge_file(
    path: &Path,
    language: generator::Language,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>> {
    let loaded = load_forge_source(path, include_dirs)?;

    let path_text = path.to_string_lossy();
    let label = DocumentLabel::for_input_path(&path_text);
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));

    // Every refusal of the expanded text reaches the caller in the
    // author's coordinates — the rows the statechart route has always
    // reported, and the ones a consumer can open.
    let mut output = compile_forge_with_imports(loaded.text(), label, language, base_dir, options)
        .map_err(|err| loaded.positions.authored(err))?;

    // Preprocessor inputs first, import closure after — the same order
    // the statechart route writes them, so a depfile reader sees one
    // convention rather than two.
    let mut deps = loaded.deps;
    deps.append(&mut output.deps);
    output.deps = deps;
    Ok(output)
}

/// A seam as one lane reads it: what [`read_seam`] hands its reader.
#[cfg(not(target_arch = "wasm32"))]
struct SeamRead<'a> {
    pub parsed: &'a forge::model::ParsedForge,
    model: &'a forge::model::SeamModel,
    imports: &'a [forge::generator::ImportContext],
    /// The seams below it, each with its imports resolved as the lane resolves
    /// them (docs/adr/0170, the amendment for the first seam written above
    /// another, item 2).
    pub below: &'a [forge::seam::Below],
    base_dir: &'a Path,
    /// What a refusal names the document by.
    pub label: &'a str,
    /// The document's text as it was read, expanded.
    text: &'a str,
}

/// Read the seam at `path` as `sce_build::seam_contract_module_file` reads it (expanded,
/// parsed, and held to every rule `generate` holds it to for `language`), its
/// imports resolved and enriched as that lane resolves them, and answer what
/// `read` reads of it. `None` for a document that is no seam.
#[cfg(not(target_arch = "wasm32"))]
fn read_seam<R>(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    language: generator::Language,
    read: impl FnOnce(&SeamRead<'_>) -> Result<R, forge::error::Located<forge::error::ForgeError>>,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    read_seam_as(path, None, include_dirs, options, language, read)
}

/// [`read_seam`] of the document at `path` read as `text` where one is
/// given, in place of what the file holds, its imports read beside `path` as
/// the file's are: how `sce-codegen formal seams` reads a change of a seam's
/// document that the judge must refuse (a mutant `in` the seam,
/// `docs/formal/seams.json`).
#[cfg(not(target_arch = "wasm32"))]
fn read_seam_as<R>(
    path: &Path,
    text: Option<&str>,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    language: generator::Language,
    read: impl FnOnce(&SeamRead<'_>) -> Result<R, forge::error::Located<forge::error::ForgeError>>,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    let loaded = match text {
        None => load_forge_source(path, include_dirs)?,
        Some(text) => {
            let label = path.to_string_lossy().into_owned();
            let (expanded, map, deps) =
                parser::expand_preprocessors(text, &label, path.parent(), include_dirs)?;
            LoadedForgeSource {
                positions: model::AuthoredPositions::new(label, expanded, map),
                deps,
            }
        }
    };
    let path_text = path.to_string_lossy();
    let label = DocumentLabel::for_input_path(&path_text);
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let Some(parsed) = forge::parser::parse_forge_with_imports(loaded.text(), label)
        .map_err(|err| loaded.positions.authored(err))?
    else {
        return Ok(None);
    };
    let forge::model::ForgeDocument::Seam(model) = &parsed.document else {
        return Ok(None);
    };
    compile_forge_from_parsed(&parsed, label, language, base_dir, options)
        .map_err(|err| loaded.positions.authored(err))?;
    let mut import_ctx = forge::generator::resolve_imports(&parsed.imports, &language, options)
        .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    validate_and_enrich_imports(
        &mut import_ctx,
        &parsed.imports,
        base_dir,
        &language,
        options,
        label.diagnostic_label,
    )
    .map_err(|err| loaded.positions.authored(err))?;
    let mut below = forge::seam::belows(&parsed, base_dir, label.diagnostic_label)
        .map_err(|err| loaded.positions.authored(err))?;
    resolve_below_imports(&mut below, &language, options)?;
    read(&SeamRead {
        parsed: &parsed,
        model,
        imports: &import_ctx,
        below: &below,
        base_dir,
        label: label.diagnostic_label,
        text: loaded.text(),
    })
    .map(Some)
}

/// Resolve and enrich the imports of each seam of `below`, and of each seam
/// below it, as `language` resolves the imports of the seam above: what each
/// is spelled by in the harness of a body above it.
#[cfg(not(target_arch = "wasm32"))]
fn resolve_below_imports(
    below: &mut [forge::seam::Below],
    language: &generator::Language,
    options: &ForgeCompileOptions,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    for one in below {
        let mut imports =
            forge::generator::resolve_imports(&one.seam.parsed.imports, language, options)
                .map_err(|e| Located::in_file(e, &one.seam.label))?;
        validate_and_enrich_imports(
            &mut imports,
            &one.seam.parsed.imports,
            &one.seam.base_dir,
            language,
            options,
            &one.seam.label,
        )?;
        one.imports = imports;
        resolve_below_imports(&mut one.seam.below, language, options)?;
    }
    Ok(())
}

/// What `sce-codegen formal seams` reads of a seam before it reads a body
/// (docs/adr/0170, D6, and the amendment of order step 3, items 8 and 10): the
/// names of its Rust unit, and every document its proof is a function of.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamReading {
    /// The names the rule reads a body by.
    pub names: forge::generator::SeamRustNames,
    /// Whether the seam is pure, a function of its arguments
    /// ([`forge::model::SeamModel::is_pure`]): its body is verified by Verus
    /// against its contracts too (docs/adr/0170, the amendment in order step
    /// 7).
    pub pure: bool,
    /// The seam's text as it was read, by its path, then the text of each
    /// document it imports, by its `src`.
    pub documents: Vec<(String, String)>,
}

/// The seam at `path` as [`seam_harness_file`] reads it, and what a body of it
/// is read and keyed by ([`SeamReading`]). `None` for a document that is no
/// seam.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_reading_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<SeamReading>, forge::error::Located<forge::error::ForgeError>> {
    read_seam(
        path,
        include_dirs,
        options,
        generator::Language::Rust,
        |seam| {
            Ok(SeamReading {
                names: forge::generator::seam_rust_names(seam.model, seam.imports, seam.below),
                pure: seam.model.is_pure(),
                documents: seam_documents(seam)?,
            })
        },
    )
}

/// Every document the proof of a body of `seam` is a function of: the seam's
/// text as it was read, by its path, then the text of each document it
/// imports, by its `src`, and of each document a seam below it imports.
#[cfg(not(target_arch = "wasm32"))]
fn seam_documents(
    seam: &SeamRead<'_>,
) -> Result<Vec<(String, String)>, forge::error::Located<forge::error::ForgeError>> {
    let mut documents = vec![(seam.label.to_string(), seam.text.to_string())];
    push_imported_documents(
        &mut documents,
        &seam.parsed.imports,
        seam.base_dir,
        seam.label,
        "",
    )?;
    push_below_documents(&mut documents, seam.below, "world")?;
    Ok(documents)
}

/// What `sce-codegen formal seams` reads of a seam before it reads a C11 body
/// (docs/adr/0170, D6, and the amendment of order step 4): the names of its
/// C11 header, and every document its proof is a function of.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamC11Reading {
    /// The names the rule reads a body by.
    pub names: forge::generator::SeamCNames,
    /// The seam's text as it was read, by its path, then the text of each
    /// document it imports, by its `src`.
    pub documents: Vec<(String, String)>,
}

/// The seam at `path` as [`seam_c11_harness_file`] reads it, and what a C11
/// body of it is read and keyed by ([`SeamC11Reading`]). `None` for a
/// document that is no seam.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_c11_reading_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<SeamC11Reading>, forge::error::Located<forge::error::ForgeError>> {
    read_seam(
        path,
        include_dirs,
        options,
        generator::Language::C11,
        |seam| {
            Ok(SeamC11Reading {
                names: forge::generator::seam_c_names(seam.model),
                documents: seam_documents(seam)?,
            })
        },
    )
}

/// The CBMC harness of `target`, a C11 implementation of the seam at `path`
/// (docs/adr/0170, D4, and the amendment of order step 4), the seam read as
/// `read_seam` reads it for C11: expanded, parsed, held to every rule
/// `generate` holds it to, its imports resolved as the C11 lane resolves them.
/// `None` for a document that is no seam.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_c11_harness_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::C11HarnessTarget,
) -> Result<Option<forge::generator::C11Harness>, forge::error::Located<forge::error::ForgeError>> {
    seam_c11_harness_file_as(path, None, include_dirs, options, target)
}

/// [`seam_c11_harness_file`] of the document at `path` read as `text` where
/// one is given, in place of what the file holds, as
/// [`seam_harness_file_as`] writes the Kani harness.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_c11_harness_file_as(
    path: &Path,
    text: Option<&str>,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::C11HarnessTarget,
) -> Result<Option<forge::generator::C11Harness>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    read_seam_as(
        path,
        text,
        include_dirs,
        options,
        generator::Language::C11,
        |seam| {
            let template_base = locate_template_base().map_err(|missing| {
                Located::in_file(
                    forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                    seam.label,
                )
            })?;
            let enums = forge::seam::enumerations(seam.parsed, seam.base_dir);
            forge::generator::render_c11_seam_harness(
                &template_base,
                options,
                seam.model,
                seam.imports,
                &enums,
                target,
            )
            .map_err(|err| Located::in_file(err, seam.label))
        },
    )
}

/// Push the text of each document `imports` names, read from `base_dir`, by
/// its `src`, behind `qualifier` and a space where the qualifier is not
/// empty.
#[cfg(not(target_arch = "wasm32"))]
fn push_imported_documents(
    documents: &mut Vec<(String, String)>,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    label: &str,
    qualifier: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    for import in imports {
        let source = forge::import_source::ImportSource::read(base_dir, import)
            .map_err(|e| forge::error::Located::in_file(e.into(), label))?;
        let name = if qualifier.is_empty() {
            import.src.clone()
        } else {
            format!("{qualifier} {}", import.src)
        };
        documents.push((name, source.content));
    }
    Ok(())
}

/// Push the text of each document a seam of `below`, or a seam below it,
/// imports: the proof of a body above is a function of the contracts below it
/// too (docs/adr/0170, D6, and the amendment for the first seam written above
/// another, item 2). The seams themselves are imports of the seam above them,
/// pushed with its imports. Each is named behind the path a contract above
/// reads the seam that imports it by, `world.<alias>`, so two seams that
/// import one `src` keep two names.
#[cfg(not(target_arch = "wasm32"))]
fn push_below_documents(
    documents: &mut Vec<(String, String)>,
    below: &[forge::seam::Below],
    prefix: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    for one in below {
        let at = format!("{prefix}.{}", one.alias);
        push_imported_documents(
            documents,
            &one.seam.parsed.imports,
            &one.seam.base_dir,
            &one.seam.label,
            &at,
        )?;
        push_below_documents(documents, &one.seam.below, &format!("{at}.world"))?;
    }
    Ok(())
}

/// The Kani harness of `target`, an implementation of the seam at `path`
/// (docs/adr/0170, D4, and the amendment of order step 3, items 1 and 3 to 7),
/// the seam read as `read_seam` reads it for Rust: expanded, parsed, held to
/// every rule `generate` holds it to, its imports resolved as the Rust lane
/// resolves them. `None` for a document that is no seam.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_harness_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::HarnessTarget,
) -> Result<Option<String>, forge::error::Located<forge::error::ForgeError>> {
    seam_harness_file_as(path, None, include_dirs, options, target)
}

/// [`seam_harness_file`] of the document at `path` read as `text` where one
/// is given, in place of what the file holds: the harness of a body as the
/// tree holds it under a change of its seam's contracts, which the judge must
/// refuse (a mutant `in` the seam, `docs/formal/seams.json`).
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_harness_file_as(
    path: &Path,
    text: Option<&str>,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::HarnessTarget,
) -> Result<Option<String>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    read_seam_as(
        path,
        text,
        include_dirs,
        options,
        generator::Language::Rust,
        |seam| {
            let template_base = locate_template_base().map_err(|missing| {
                Located::in_file(
                    forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                    seam.label,
                )
            })?;
            let enums = forge::seam::enumerations(seam.parsed, seam.base_dir);
            forge::generator::render_rust_seam_harness(
                &template_base,
                options,
                seam.model,
                seam.imports,
                &enums,
                target,
                seam.below,
            )
            .map_err(|err| Located::in_file(err, seam.label))
        },
    )
}

/// The Rust simulated world of the seam at `path` (docs/adr/0178, D6): an
/// implementation of its `<Seam>World` whose every call answers a value its
/// host chooses among those the call's postcondition admits, written for a
/// sibling module of the seam's own unit, `<seam>`, and named by
/// [`seam_sim_world_name`]. The seam is read as `seam_harness_file` reads it;
/// `None` for a document that is no seam, and a seam with seams below it is
/// refused (`generate/unsupported-feature`).
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_sim_world_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<String>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    read_seam(
        path,
        include_dirs,
        options,
        generator::Language::Rust,
        |seam| {
            let template_base = locate_template_base().map_err(|missing| {
                Located::in_file(
                    forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                    seam.label,
                )
            })?;
            let enums = forge::seam::enumerations(seam.parsed, seam.base_dir);
            forge::generator::render_rust_seam_sim_world(
                &template_base,
                options,
                seam.model,
                seam.imports,
                &enums,
                seam.below,
            )
            .map_err(|err| Located::in_file(err, seam.label))
        },
    )
}

/// The name of the file the simulated world of the seam whose document is
/// named `document_name` is written as ([`seam_sim_world_file`]): beside the
/// seam's own unit, `<seam>_sim_world.rs`.
pub fn seam_sim_world_name(document_name: &str) -> String {
    format!(
        "{}_sim_world.rs",
        filters::to_snake_case(document_name.to_string())
    )
}

/// The Verus specification of `target`, an implementation of the pure seam
/// at `path` (docs/adr/0170, D4, and the amendment in order step 7), the seam
/// read as `read_seam` reads it for its Kani harness. `None` for a
/// document that is no seam; a seam that is not pure is refused.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_verus_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::VerusTarget,
) -> Result<Option<String>, forge::error::Located<forge::error::ForgeError>> {
    seam_verus_file_as(path, None, include_dirs, options, target)
}

/// [`seam_verus_file`] of the document at `path` read as `text` where one
/// is given, in place of what the file holds, as [`seam_harness_file_as`]
/// writes the Kani harness.
#[cfg(not(target_arch = "wasm32"))]
pub fn seam_verus_file_as(
    path: &Path,
    text: Option<&str>,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    target: &forge::generator::VerusTarget,
) -> Result<Option<String>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    read_seam_as(
        path,
        text,
        include_dirs,
        options,
        generator::Language::Rust,
        |seam| {
            let template_base = locate_template_base().map_err(|missing| {
                Located::in_file(
                    forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                    seam.label,
                )
            })?;
            forge::generator::render_rust_seam_verus(
                &template_base,
                options,
                seam.model,
                seam.imports,
                target,
            )
            .map_err(|err| Located::in_file(err, seam.label))
        },
    )
}

/// The roles of the elements of the codec at `path` — which a value presents and
/// which the encoding derives (docs/adr/0058 §1) — read as `compile_forge_file`
/// reads it: expanded, parsed, its imports resolved and enriched, which is what
/// the parent-tag carriers are read from. `None` for a document that is not a
/// codec.
pub fn codec_roles_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<forge::codec_roles::CodecRoles>, forge::error::Located<forge::error::ForgeError>>
{
    read_codec_file(path, include_dirs, options, |model, imports, _| {
        forge::codec_roles::classify(&model, imports)
    })
}

/// The codec at `path` and where its encode can refuse a value
/// (docs/adr/0065 §2), read as `compile_forge_file` reads it: expanded,
/// parsed, its imports resolved and enriched, which is what a codec it holds is
/// judged by. `None` for a document that is not a codec.
pub fn codec_totality_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<
    Option<(forge::model::CodecModel, forge::codec_totality::Totality)>,
    forge::error::Located<forge::error::ForgeError>,
> {
    read_codec_file(path, include_dirs, options, |model, imports, _| {
        let totality =
            forge::codec_totality::analyse(&model, &mut forge::codec_totality::Resolved(imports));
        (model, totality)
    })
}

/// What `read` answers of the encode plan of the codec at `path`
/// (docs/adr/0081 §1), read as `compile_forge_file` reads it. `None` for a
/// document that is not a codec.
pub fn encode_plan_file<R>(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    read: impl FnOnce(&forge::encode_plan::CodecPlan<'_>) -> R,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    encode_plan_file_with_imports(path, include_dirs, options, |plan, _| read(plan))
}

/// Whether the Rust tree names the eager form of the positional codec at
/// `path` at its default profile, `{Codec}<'a> = {Codec}In<Lent<'a>>`
/// (docs/adr/0077 §7): every list of it and of every codec it holds has a
/// bound or a capacity. Read as `compile_forge_file` reads it, its imports
/// resolved, which is what the generator answers from. `None` for a document
/// that is not a codec.
pub fn codec_lent_holds_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file(path, include_dirs, options, |model, imports, _| {
        forge::generator::codec_lent_holds(&model, imports)
    })
}

/// Why no table states the Rust value of the codec at `path` whatever its
/// build's lists (docs/adr/0180, D1), each codec it holds counted as one a
/// table states: `Some(None)` where a table states it. Read as
/// `compile_forge_file` reads it, its imports resolved, which is what the
/// generator answers from; what the size model of a set reads of each codec
/// (docs/adr/0203). `None` for a document that is not a codec.
pub fn codec_table_refused_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Option<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file(path, include_dirs, options, |model, imports, _| {
        forge::generator::rust_codec_table_refused(&model, imports)
    })
}

/// Whether the C++ tree prints the codec at `path` from its encode plan
/// (docs/adr/0081 step 4): its value presents its elements through accessors
/// and is made by its constructor. Read as `compile_forge_file` reads it, its
/// imports resolved. `None` for a document that is not a codec.
pub fn cpp_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Cpp,
        |model, imports, _| forge::generator::cpp_codec_printed(&model, imports),
    )
}

/// Whether the Swift tree prints the encode of the codec at `path` from its
/// encode plan (docs/adr/0081 step 5), and not from its template: its value
/// holds no element the encode derives and each byte string and text in its
/// bounded type. Read as `compile_forge_file` reads it, its imports resolved.
/// `None` for a document that is not a codec.
pub fn swift_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Swift,
        |model, imports, _| {
            forge::generator::swift_codec_printed(
                &forge::encode_plan::CodecPlan::of(&model, imports),
                imports,
            )
        },
    )
}

/// The sentence the generator of `language` refuses the codec at `path` with
/// for a construct its backend does not print, identity dispatch
/// (docs/adr/0100 §1.1, §1.2), a chain's admission (docs/adr/0173 decision
/// 5), a gated arm under a build feature (docs/adr/0201) or a fixed value
/// (docs/adr/0100 §3), or `None` where it holds none or the backend prints them: the one
/// answer `generate` and the conformance schedule read, so a lane runs a case
/// exactly where its backend prints the fixture. Read as `compile_forge_file`
/// reads it, its imports resolved. `Ok(None)` for a document that is not a
/// codec.
pub fn codec_construct_refusal_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    language: generator::Language,
) -> Result<Option<Option<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        language,
        |model, imports, _| forge::generator::codec_construct_refusal(language, &model, imports),
    )
}

/// Every form of the codec at `path` that the C++ printer does not lower
/// (docs/adr/0081 step 4), in the order the printer meets them, the first of
/// which the C++ backend refuses the codec by; empty where it lowers every
/// form and the codec is printed. Read as [`cpp_codec_printed_file`] reads it.
/// `None` for a document that is not a codec.
pub fn cpp_codec_unlowered_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Vec<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Cpp,
        |model, imports, _| forge::generator::cpp_codec_unlowered(&model, imports),
    )
}

/// Whether the Python tree prints the codec at `path` from its encode plan
/// (docs/adr/0081 step 4): its value is a source of it, holds no element the
/// encode derives, and holds each byte string in the class of its bound. Read
/// as the Python tree reads it, its imports resolved. `None` for a document
/// that is not a codec.
pub fn python_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Python,
        |model, imports, _| forge::generator::python_codec_printed(&model, imports),
    )
}

/// Every form of the codec at `path` that the Python printer does not lower
/// (docs/adr/0081 step 4), in the order the printer meets them; empty where it
/// lowers every form and the codec is printed. The Python backend refuses a
/// codec it does not print by the first of them, as the C++ backend refuses
/// one. Read as [`python_codec_printed_file`] reads it.
/// `None` for a document that is not a codec.
pub fn python_codec_unlowered_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Vec<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Python,
        |model, imports, _| forge::generator::python_codec_unlowered(&model, imports),
    )
}

/// Whether the Kotlin tree prints the codec at `path` from its encode plan
/// (docs/adr/0081 step 4): its data class implements the codec's source
/// interface, holds no element the encode derives, and holds each byte string
/// in the value class of its bound. Read as the Kotlin tree reads it, its
/// imports resolved. `None` for a document that is not a codec.
pub fn kotlin_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Kotlin,
        |model, imports, _| forge::generator::kotlin_codec_printed(&model, imports),
    )
}

/// Every form of the codec at `path` that the Kotlin printer does not lower
/// (docs/adr/0081 step 4), in the order the printer meets them; empty where it
/// lowers every form and the codec is printed. A codec it does not print keeps
/// the template's encode whole. Read as [`kotlin_codec_printed_file`] reads it.
/// `None` for a document that is not a codec.
pub fn kotlin_codec_unlowered_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Vec<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Kotlin,
        |model, imports, _| forge::generator::kotlin_codec_unlowered(&model, imports),
    )
}

/// Whether the Go tree prints the codec at `path` from its encode plan
/// (docs/adr/0081 step 4): its value holds its elements in unexported fields,
/// presents each through a method of its `{Codec}Source`, and is made by
/// `Make{Codec}`. Read as the Go tree reads it, its imports resolved. `None`
/// for a document that is not a codec.
pub fn go_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Go,
        |model, imports, _| forge::generator::go_codec_printed(&model, imports),
    )
}

/// Every form of the codec at `path` that the Go printer does not lower
/// (docs/adr/0081 step 4), in the order the printer meets them; empty where it
/// lowers every form and the codec is printed. A codec it does not print keeps
/// the template's encode whole. Read as [`go_codec_printed_file`] reads it.
/// `None` for a document that is not a codec.
pub fn go_codec_unlowered_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Vec<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::Go,
        |model, imports, _| forge::generator::go_codec_unlowered(&model, imports),
    )
}

/// Whether the C11 tree prints the codec at `path` from its encode plan
/// (docs/adr/0081 step 4): its value is a source of it through the table
/// `{codec}_value_source` answers, and its encode is the encode over any
/// source, `{codec}_encode_source`. Read as the C11 tree reads it, its imports
/// resolved. `None` for a document that is not a codec.
pub fn c11_codec_printed_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<bool>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::C11,
        |model, imports, _| forge::generator::c11_codec_printed(&model, imports),
    )
}

/// Every form of the codec at `path` that the C11 printer does not lower
/// (docs/adr/0081 step 4), in the order the printer meets them; empty where it
/// lowers every form and the codec is printed. A codec it does not print keeps
/// the template's encode whole. Read as [`c11_codec_printed_file`] reads it.
/// `None` for a document that is not a codec.
pub fn c11_codec_unlowered_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<Vec<String>>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(
        path,
        include_dirs,
        options,
        generator::Language::C11,
        |model, imports, _| forge::generator::c11_codec_unlowered(&model, imports),
    )
}

/// A codec a codec imports: the alias it is imported as, the file it is read
/// from, and the names the Rust generator gives it, so a caller can read the
/// codec it holds as it read the codec holding it.
#[derive(Clone, Debug)]
pub struct ImportedCodec {
    /// The alias of `<sce:import as=..>`.
    pub alias: String,
    /// The document it is read from.
    pub path: PathBuf,
    /// The module of the Rust codec, a sibling of the module of its importer.
    pub module: String,
    /// The Rust name its types are named after (`{type_name}Parts`).
    pub type_name: String,
}

/// An enum a codec imports: the alias it is imported as, the name its document
/// gives it, the Rust path to its type from a sibling of its importer's module
/// (`{module}::{Type}`), and the variants it declares, in order and as the
/// document spells them, so a caller can name a value of it.
#[derive(Clone, Debug)]
pub struct ImportedEnum {
    /// The alias of `<sce:import as=..>`.
    pub alias: String,
    /// The `name` of the enum's document.
    pub name: String,
    /// The Rust path to the enum's type, as its importer names it.
    pub rust_type: String,
    /// The names of its variants, in declaration order.
    pub variants: Vec<String>,
}

/// What a codec imports that a reader of its values names: the codecs it holds
/// and the enums its fields are values of.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// The codecs it imports.
    pub codecs: Vec<ImportedCodec>,
    /// The enums it imports.
    pub enums: Vec<ImportedEnum>,
}

/// [`encode_plan_file`], with the codecs and the enums the codec imports, which
/// a reader of a codec that holds others needs to read them in turn.
pub fn encode_plan_file_with_imports<R>(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    read: impl FnOnce(&forge::encode_plan::CodecPlan<'_>, &Imported) -> R,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file(path, include_dirs, options, |model, imports, imported| {
        let enums = imports
            .iter()
            .filter(|import| import.kind == "enum")
            .map(|import| ImportedEnum {
                alias: import.alias.clone(),
                name: import.enum_source_name.clone(),
                rust_type: import.enum_qualified_type.clone(),
                variants: import.enum_variants.clone(),
            })
            .collect();
        read(
            &forge::encode_plan::CodecPlan::of(&model, imports),
            &Imported {
                codecs: imported.to_vec(),
                enums,
            },
        )
    })
}

/// What `read` answers of the codec at `path` and its imports, read as
/// `compile_forge_file` reads it: expanded, parsed, its imports resolved and
/// enriched, which is what a codec it holds is judged by. `None` for a document
/// that is not a codec: a statechart is no forge document and no codec. Its
/// imports are resolved as the Rust tree resolves them; a question of another
/// tree asks [`read_codec_file_as`].
fn read_codec_file<R>(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    read: impl FnOnce(
        forge::model::CodecModel,
        &[forge::generator::ImportContext],
        &[ImportedCodec],
    ) -> R,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    read_codec_file_as(path, include_dirs, options, generator::Language::Rust, read)
}

/// [`read_codec_file`], its imports resolved and enriched as the tree of
/// `language` resolves them: what a codec it holds is named as there, and
/// what that tree knows of it (whether the C++ tree prints it from its plan).
fn read_codec_file_as<R>(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
    language: generator::Language,
    read: impl FnOnce(
        forge::model::CodecModel,
        &[forge::generator::ImportContext],
        &[ImportedCodec],
    ) -> R,
) -> Result<Option<R>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    let loaded = load_forge_source(path, include_dirs)?;
    let path_text = path.to_string_lossy();
    let label = DocumentLabel::for_input_path(&path_text);
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let Some(parsed) = forge::parser::parse_forge_with_imports(loaded.text(), label)
        .map_err(|err| loaded.positions.authored(err))?
    else {
        return Ok(None);
    };
    // The enrichment below reads each codec import through this function
    // again, so a read follows the import graph down: the graph under the
    // document is held acyclic before it, which bounds that descent by the
    // graph's depth whichever caller starts it (a compile, a set, the
    // conformance schedule), and refuses a cycle by name.
    forge::cross_kind_check::check(&parsed, base_dir, label.diagnostic_label)
        .map_err(|err| loaded.positions.authored(err))?;
    let forge::model::ForgeDocument::Codec(model) = parsed.document else {
        return Ok(None);
    };
    let mut import_ctx = forge::generator::resolve_imports(&parsed.imports, &language, options)
        .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    validate_and_enrich_imports(
        &mut import_ctx,
        &parsed.imports,
        base_dir,
        &language,
        options,
        label.diagnostic_label,
    )
    .map_err(|err| loaded.positions.authored(err))?;
    // docs/adr/0100 §1.2: the codec each known arm holds where its body's tag
    // is the arm's own, imported beside the document's own imports.
    let mut held = known_arm_imports(&model, &parsed.imports, &import_ctx, base_dir, language);
    if !held.is_empty() {
        let mut held_ctx = forge::generator::resolve_imports(&held, &language, options)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        validate_and_enrich_imports(
            &mut held_ctx,
            &held,
            base_dir,
            &language,
            options,
            label.diagnostic_label,
        )
        .map_err(|err| loaded.positions.authored(err))?;
        import_ctx.extend(held_ctx);
    }
    // docs/adr/0180, amendment of 2026-12-18: the codec each kept identity's
    // body is written by, imported beside them.
    let kept = kept_arm_imports(&model, &parsed.imports, &import_ctx, base_dir, language);
    if !kept.is_empty() {
        let mut kept_ctx = forge::generator::resolve_imports(&kept, &language, options)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        validate_and_enrich_imports(
            &mut kept_ctx,
            &kept,
            base_dir,
            &language,
            options,
            label.diagnostic_label,
        )
        .map_err(|err| loaded.positions.authored(err))?;
        import_ctx.extend(kept_ctx);
        held.extend(kept);
    }
    let imported: Vec<ImportedCodec> = parsed
        .imports
        .iter()
        .chain(held.iter())
        .filter(|import| import.kind == forge::model::ForgeKind::Codec)
        .filter_map(|import| {
            let ctx = import_ctx.iter().find(|ctx| ctx.alias == import.alias)?;
            Some(ImportedCodec {
                alias: import.alias.clone(),
                path: forge::stdlib::resolve(base_dir, &import.src),
                module: ctx.namespace.clone(),
                type_name: ctx.type_name.clone(),
            })
        })
        .collect();
    Ok(Some(read(model, &import_ctx, &imported)))
}

/// Compile a forge (non-statechart) SCXML from already-read content.
///
/// Uses single-parse path: detects kind and parses model in one XML parse.
///
/// The error type is
/// [`Located<ForgeError>`](crate::forge::error::Located): location is
/// part of the error contract — every failure ties back to the `label`
/// the caller supplied, so downstream consumers (CLI diagnostics, build
/// scripts, consumers) never have to attach file context after the fact.
pub fn compile_forge_from_string(
    content: &str,
    label: DocumentLabel<'_>,
    language: generator::Language,
) -> Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};

    let parsed = forge::parser::parse_forge_with_imports(content, label)?.ok_or_else(|| {
        Located::new(
            ValidationError::WrongPipeline {
                kind: forge::model::ForgeKind::Statechart,
                pipeline: crate::Pipeline::Forge,
            }
            .into(),
            label.diagnostic_label,
            None,
            None,
        )
    })?;
    // docs/adr/0166, D6: the root held to the arguments the command line
    // gives it; a generic is generated as the instance they make.
    let doc = match forge::type_param::hold_root(
        &parsed,
        content,
        label.diagnostic_label,
        Path::new(label.diagnostic_label)
            .parent()
            .unwrap_or_else(|| Path::new(".")),
    )? {
        Some(instance) => instance.parsed.document,
        None => parsed.document,
    };

    // SCE Protocol-Synthesis RFC §synth-5-O — forge IR provenance pre-emit
    // guard. Mirrors the SCXML-side `validate_emission_provenance`
    // placement (compile_model* in this same file). The walker fires
    // `traceability/scxml-line-range-missing` when a per-kind body
    // emission would otherwise lose its SCE-MAP marker.
    forge::provenance::validate_forge_emission_provenance(&doc, label.diagnostic_label)?;

    let template_base = locate_template_base().map_err(|missing| {
        Located::in_file(
            forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
            label.diagnostic_label,
        )
    })?;

    // What a codec document is held to, with no import in hand: this road reads
    // one document and no other file.
    if let forge::model::ForgeDocument::Codec(m) = &doc {
        forge::generator::validate_codec(m, &[])
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    }

    let output = match language {
        generator::Language::Cpp => forge::generator::generate_cpp(&doc, &template_base),
        generator::Language::Kotlin => forge::generator::generate_kotlin(&doc, &template_base),
        generator::Language::Rust => forge::generator::generate_rust(&doc, &template_base),
        generator::Language::Go => forge::generator::generate_go(&doc, &template_base),
        generator::Language::Python => forge::generator::generate_python(&doc, &template_base),
        generator::Language::C11 => forge::generator::generate_c11(&doc, &template_base),
        generator::Language::Swift => forge::generator::generate_swift(&doc, &template_base),
    }
    .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    Ok(output)
}

/// Forge codegen entry that consumes deploy.yaml machine context for
/// validate-time OS-axis checks — RFC §synth-5-C.
///
/// Layered on top of [`compile_forge_from_string`]: parses, then runs
/// per-kind deploy-aware validators, then generates. Today the only
/// validator wired here is the §synth-5-C link-class × `platform.os` matrix
/// ([`forge::model::LinkClass::admits_os`]); further forge kinds opt
/// into deploy-aware validation by adding their own arms here without
/// affecting this entry's signature.
///
/// Both `deploy` and `target_machine` are `Option`-typed so the entry
/// stays usable in early-stage development where deploy.yaml is not
/// yet authored. When either is `None`, OR the resolved machine has
/// no `platform` block, the validate-time deploy checks are skipped
/// silently — matching the `validate_or_skip` convention used by
/// `xsd_validator.rs`. Authors who want strict OS-axis checking pass
/// `Some(&deploy)` + `Some("machine_name")` from their CLI/build
/// glue.
///
/// `compile_forge_from_string` remains the deploy-unaware entry; the
/// 6 existing link tests continue to use it and observe no behavioral
/// change from this addition.
pub fn compile_forge_with_deploy(
    content: &str,
    label: DocumentLabel<'_>,
    language: generator::Language,
    deploy: Option<&mesh::deploy::DeployConfig>,
    target_machine: Option<&str>,
) -> Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};

    // SCE Protocol-Synthesis RFC §synth-5-I — load target plugin from
    // deploy.yaml `extern_symbols.target_plugin: <path>` (a
    // path-pointed YAML). Plugin entries extend
    // the §synth-5-I baseline registry; baseline-shadowing surfaces as
    // `extern/target-plugin-symbol-conflict` (§synth-5-I verbatim).
    // Absent deploy or absent extern_symbols ⇒ baseline-only registry,
    // matching the plugin-free baseline semantics.
    let plugin_symbols = match deploy {
        Some(cfg) => load_target_plugin_for_compile(cfg, label.diagnostic_label)?,
        None => Vec::new(),
    };

    // C13 deferred-2: stateless_accept extern allowlist (SCE Protocol-Synthesis
    // RFC §synth-5-K). Single-doc path runs the same
    // allowlist check the orchestrator runs, against the same composed
    // (baseline ∪ plugin_symbols) registry. Failure short-circuits
    // before parse so callers that hit `compile_forge_with_deploy`
    // directly (CLI `sce-codegen generate --deploy=path`, in-process
    // tests) see the deploy-side diagnostic identically to the
    // orchestrator path.
    if let Some(cfg) = deploy {
        mesh::deploy::validate_stateless_accept_externs(cfg, &plugin_symbols).map_err(|e| {
            Located::new(
                forge::error::ForgeError::from(mesh::error::MeshError::from(e)),
                label.diagnostic_label,
                None,
                None,
            )
        })?;
    }

    let parsed =
        forge::parser::parse_forge_with_imports_and_plugin(content, label, &plugin_symbols)?
            .ok_or_else(|| {
                Located::new(
                    ValidationError::WrongPipeline {
                        kind: forge::model::ForgeKind::Statechart,
                        pipeline: crate::Pipeline::Forge,
                    }
                    .into(),
                    label.diagnostic_label,
                    None,
                    None,
                )
            })?;
    // docs/adr/0166, D6: the root held to the arguments the command line
    // gives it; a generic is generated as the instance they make.
    let parsed = match forge::type_param::hold_root(
        &parsed,
        content,
        label.diagnostic_label,
        Path::new(label.diagnostic_label)
            .parent()
            .unwrap_or_else(|| Path::new(".")),
    )? {
        Some(instance) => instance.parsed,
        None => parsed,
    };
    let extern_decls = parsed.externs.clone();
    let mut doc = parsed.document;

    // Variant-default overlay — apply deploy.yaml
    // `variant_defaults:` onto the parsed IR before downstream
    // validators see it. The overlay flips `<sce:arm>` `is_default`
    // flags so the existing `CodecVariantNoDefaultArm` validator
    // and the codegen-time arm-selection logic see a single
    // effective source of truth ("overlay if present, SCXML
    // `default=\"true\"` otherwise"). When deploy is `None`, the
    // SCXML's own `is_default` markers carry the choice unchanged —
    // the 107 `compile_forge_with_imports` call sites compile
    // identically.
    if let Some(cfg) = deploy {
        forge::variant_default_overlay::apply_variant_default_overlay(
            &mut doc,
            cfg,
            label.diagnostic_label,
        )?;
    }

    // SCE Protocol-Synthesis RFC §synth-5-O — forge IR provenance pre-emit
    // guard. Runs before deploy-aware validators so the wire payload
    // anchors at the same `location.file` an η rejection would.
    forge::provenance::validate_forge_emission_provenance(&doc, label.diagnostic_label)?;

    // η deploy-aware validation. Resolved target_os is the
    // intersection of deploy + target_machine + machine.platform —
    // any missing piece skips silently. When all three
    // are present, the per-kind validator fires on Link documents.
    //
    // `DeployConfig` nests machines under devices (`topology.<device>.
    // machines.<machine>`), so the lookup is two-step: device_for_machine
    // returns the owning `DeviceConfig`, then `.machines.get(name)` lands
    // on the `MachineConfig` whose `platform.os: OsKind` is the η axis.
    if let (Some(cfg), Some(machine_name)) = (deploy, target_machine) {
        let machine = cfg
            .device_for_machine(machine_name)
            .and_then(|d| d.machines.get(machine_name));
        if let Some(machine) = machine {
            if let Some(platform) = machine.platform.as_ref() {
                if let forge::model::ForgeDocument::Link(link) = &doc {
                    if !link.class.admits_os(platform.os) {
                        return Err(Located::new(
                            ValidationError::LinkClassUnsupportedOnTarget {
                                name: link.name.clone(),
                                class: link.class.to_string(),
                                target_os: platform.os.as_str().to_string(),
                                candidates: link
                                    .class
                                    .admitted_os_names()
                                    .into_iter()
                                    .map(|s| s.to_string())
                                    .collect(),
                            }
                            .into(),
                            label.diagnostic_label,
                            None,
                            None,
                        ));
                    }
                }
            }
            // RFC §synth-5-E buffer-pool placement validation.
            // Validates `<sce:section>` body
            // resolves against `machine.memory.sram_regions`. Skips
            // silently when the machine has no `memory` block.
            // The candidates axis is the resolved machine's
            // declared region names (sorted) — drives `Fix::ReplaceOneOf`
            // so authors can pick a legal section or extend deploy.yaml.
            //
            // RFC §synth-5-E layered size check — once the section has
            // resolved, verify the storage footprint (`slot_count ×
            // slot_size`) fits the resolved region's `size`. Section
            // resolution is the prerequisite: it makes no sense to
            // emit a size diagnostic against an unresolved section.
            if let forge::model::ForgeDocument::BufferPool(pool) = &doc {
                if let Some(memory) = machine.memory.as_ref() {
                    if let Some(region) = memory.sram_regions.get(&pool.section) {
                        let bytes_required: u64 =
                            (pool.slot_count as u64) * (pool.slot_size as u64);
                        if bytes_required > region.size {
                            return Err(Located::new(
                                ValidationError::BufferPoolTooLarge {
                                    name: pool.name.clone(),
                                    machine: machine_name.to_string(),
                                    section: pool.section.clone(),
                                    slot_count: pool.slot_count,
                                    slot_size: pool.slot_size,
                                    bytes_required,
                                    region_size: region.size,
                                }
                                .into(),
                                label.diagnostic_label,
                                None,
                                None,
                            ));
                        }
                    } else {
                        let mut candidates: Vec<String> =
                            memory.sram_regions.keys().cloned().collect();
                        candidates.sort();
                        return Err(Located::new(
                            ValidationError::BufferPoolSectionConflict {
                                name: pool.name.clone(),
                                machine: machine_name.to_string(),
                                section: pool.section.clone(),
                                candidates,
                            }
                            .into(),
                            label.diagnostic_label,
                            None,
                            None,
                        ));
                    }
                }

                // ── C5 cache-policy validators (RFC §synth-5-E) ──
                //
                // Four deploy-aware diagnostics keyed off `platform.has_dcache`
                // / `platform.dcache_line_size` / `platform.has_speculative_prefetch`
                // and the pool's `cache_policy`. Absent-input silent-skip when
                // the platform block is missing fields (the deploy.yaml-side
                // codes `deploy/has-dcache-missing` + `deploy/dcache-line-size-missing`
                // sit in §synth-5-K / C13 scope — not C5's reach). One exception:
                // `pool/speculative-prefetch-flag-missing` fires even when
                // the field is unset, because the pool's `cache-policy:
                // maintain` makes the field a per-pool requirement, not a
                // schema-shape question.
                if let Some(platform) = machine.platform.as_ref() {
                    let policy_label = match pool.cache_policy {
                        forge::model::CachePolicy::Maintain => Some("maintain"),
                        forge::model::CachePolicy::NonCacheable => Some("non-cacheable"),
                        forge::model::CachePolicy::None => None,
                    };

                    // (1) cache-policy: maintain | non-cacheable on a core
                    //     declared `has_dcache: false` (§synth-5-E).
                    if matches!(platform.has_dcache, Some(false)) {
                        if let Some(label_str) = policy_label {
                            return Err(Located::new(
                                ValidationError::BufferPoolCachePolicyUnsupportedOnNoDcacheCore {
                                    name: pool.name.clone(),
                                    machine: machine_name.to_string(),
                                    declared_policy: label_str.to_string(),
                                }
                                .into(),
                                label.diagnostic_label,
                                None,
                                None,
                            ));
                        }
                    }

                    if pool.cache_policy == forge::model::CachePolicy::Maintain {
                        // (2) `dcache_line_size` must be a power of two, and
                        //     (3) the pool's alignment must cover it (§synth-5-E).
                        //     Both fire only when the deploy
                        //     declares `dcache_line_size`; a missing field
                        //     skips silently (it's a §synth-5-K completeness
                        //     rule).
                        //
                        //     The power-of-two check is what `PlatformConfig`
                        //     deferred "alongside its codegen consumer" — this
                        //     validator is that consumer. It is load-bearing
                        //     rather than cosmetic: every rule below reasons
                        //     that a line size divides an alignment it is no
                        //     larger than, and that only holds for powers of
                        //     two (48 <= 64 but does not divide it). Every
                        //     real cache line is a power of two, so a deploy
                        //     declaring otherwise has a typo, not a target.
                        if let Some(line_size) = platform.dcache_line_size {
                            if !line_size.is_power_of_two() {
                                let next_power = line_size.next_power_of_two();
                                return Err(Located::new(
                                    ValidationError::DeployDcacheLineSizeNotPowerOfTwo {
                                        machine: machine_name.to_string(),
                                        dcache_line_size: line_size,
                                        previous_power: next_power / 2,
                                        next_power,
                                    }
                                    .into(),
                                    label.diagnostic_label,
                                    None,
                                    None,
                                ));
                            }
                            if pool.alignment < line_size {
                                return Err(Located::new(
                                    ValidationError::BufferPoolCacheLineAlignment {
                                        name: pool.name.clone(),
                                        machine: machine_name.to_string(),
                                        pool_alignment: pool.alignment,
                                        dcache_line_size: line_size,
                                    }
                                    .into(),
                                    label.diagnostic_label,
                                    None,
                                    None,
                                ));
                            }
                            // §synth-5-E asked for a third check here —
                            // `slot_size % dcache_line_size != 0`. It is now
                            // unreachable and is not emitted: `<sce:alignment>`
                            // is a power of two, `<sce:slot-size>` is a whole
                            // multiple of it, and the check above forces the
                            // alignment to be at least the line size. A power
                            // of two no larger than another therefore divides
                            // it, and division is transitive — the slot size
                            // is a whole number of cache lines by
                            // construction. `slot_size_is_always_a_whole_
                            // number_of_cache_lines` searches the legal space
                            // to keep that true if any of the three rules is
                            // relaxed.
                        }

                        // (4) `has_speculative_prefetch` REQUIRED when
                        //     `cache-policy: maintain` reaches a machine
                        //     with `has_dcache: true` (§synth-5-E).
                        //     The field's value materially changes
                        //     correctness on M7+ cores; silent default
                        //     in either direction would violate
                        //     `feedback_silently_broken_hooks.md`.
                        if matches!(platform.has_dcache, Some(true))
                            && platform.has_speculative_prefetch.is_none()
                        {
                            return Err(Located::new(
                                ValidationError::PoolSpeculativePrefetchFlagMissing {
                                    machine: machine_name.to_string(),
                                    pool_name: pool.name.clone(),
                                }
                                .into(),
                                label.diagnostic_label,
                                None,
                                None,
                            ));
                        }
                    }
                }
            }
        }
    }

    // Forge-side anchor for spec §synth-5-D
    // (`worker/scheduler-unsupported`). When a Worker doc compiles
    // against a resolved target machine, the machine MUST list it in
    // `machines.<m>.workers` so the cooperative scheduler can budget
    // a tick slot. Silent-skip when the deploy or target_machine is
    // absent (absent-input silent-skip — deploy-unaware paths cannot enforce
    // slot accounting); the deploy-side sum check
    // (`deploy/scheduler-incompatible-with-worker-count`) catches the
    // counterpart violation at deploy.yaml parse time.
    if let (Some(cfg), Some(machine_name)) = (deploy, target_machine) {
        if let forge::model::ForgeDocument::Worker(worker) = &doc {
            if let Some(machine) = cfg
                .device_for_machine(machine_name)
                .and_then(|d| d.machines.get(machine_name))
            {
                if !machine.workers.contains_key(&worker.name) {
                    return Err(Located::new(
                        ValidationError::WorkerSchedulerUnsupported {
                            worker_name: worker.name.clone(),
                            machine: machine_name.to_string(),
                        }
                        .into(),
                        label.diagnostic_label,
                        None,
                        None,
                    ));
                }
            }
        }
    }

    // C1: forge-side anchor for spec §synth-5-D
    // (`timer/period-below-tick-rate`). When a Timer doc compiles
    // against a resolved cooperative-scheduler machine, the timer's
    // `<sce:period>` MUST be >= `scheduler.tick_period_us` so the
    // dispatcher can hit every deadline. Silent-skip when:
    // - deploy or target_machine is absent,
    // - the machine has no scheduler block,
    // - `scheduler.kind` is not cooperative (preemptive runtimes
    //   own their own dispatch granularity),
    // - `scheduler.tick_period_us` is absent (the comparison has
    //   no reference point).
    if let (Some(cfg), Some(machine_name)) = (deploy, target_machine) {
        if let forge::model::ForgeDocument::Timer(timer) = &doc {
            if let Some(machine) = cfg
                .device_for_machine(machine_name)
                .and_then(|d| d.machines.get(machine_name))
            {
                if let Some(sched) = machine.scheduler.as_ref() {
                    if matches!(sched.kind, mesh::deploy::SchedulerKind::Cooperative) {
                        if let Some(tick_period_us) = sched.tick_period_us {
                            if timer.period_us < tick_period_us as u64 {
                                return Err(Located::new(
                                    ValidationError::TimerPeriodBelowTickRate {
                                        timer_name: timer.name.clone(),
                                        machine: machine_name.to_string(),
                                        period_us: timer.period_us,
                                        tick_period_us,
                                    }
                                    .into(),
                                    label.diagnostic_label,
                                    None,
                                    None,
                                ));
                            }
                        }
                    }
                }
            }
        }

        // ── Bounded-collection deploy-time capacity resolution ──
        //
        // RFC §synth-5-L: `<sce:capacity source="deploy"
        // key="machines.<m>.limits.<k>"/>` resolves at codegen time to
        // a per-language compile-time constant from the named limit
        // under `machines.<m>.limits:` in deploy.yaml. Fires
        // `collection/capacity-unresolved` when the key references the
        // target machine but the limit is not declared.
        //
        // Silent-skip paths:
        //   - `<sce:capacity const="N"/>` carries no deploy reference;
        //     no validation needed.
        //   - Key does not match the `machines.<m>.limits.<k>` shape
        //     (likely a different deploy schema author convention or
        //     malformed key — α parser accepts opaque strings; β/γ
        //     resolve only the shape spec defines).
        //   - Key's machine segment != target_machine (BC doc designed
        //     for a different machine; deploy resolution runs only on
        //     the host machine's compile).
        if let forge::model::ForgeDocument::BoundedCollection(bc) = &doc {
            if let forge::model::CapacitySource::DeployKey { key } = &bc.capacity {
                if let Some((machine_segment, limit_name)) =
                    parse_bounded_collection_deploy_key(key)
                {
                    if machine_segment == machine_name {
                        if let Some(machine) = cfg
                            .device_for_machine(machine_name)
                            .and_then(|d| d.machines.get(machine_name))
                        {
                            if !machine.limits.contains_key(limit_name) {
                                let mut candidates: Vec<String> =
                                    machine.limits.keys().cloned().collect();
                                candidates.sort();
                                return Err(Located::new(
                                    ValidationError::CollectionCapacityUnresolved {
                                        collection_name: bc.name.clone(),
                                        key: key.clone(),
                                        machine: machine_name.to_string(),
                                        limit: limit_name.to_string(),
                                        candidates,
                                    }
                                    .into(),
                                    label.diagnostic_label,
                                    None,
                                    None,
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // C5: build the cache_platform options threading from the resolved
    // machine's platform block. Fires only on the deploy-aware path
    // (deploy + target_machine + machine.platform all resolved). When
    // any piece is missing, `cache_platform` stays `None` and the
    // generator falls back to conservative defaults — but the
    // validators above guarantee the field IS resolved whenever a
    // `cache-policy: maintain` pool reaches the codegen layer with
    // `has_dcache: true`.
    let cache_platform = (|| -> Option<CachePlatformInfo> {
        let cfg = deploy?;
        let machine_name = target_machine?;
        let device = cfg.device_for_machine(machine_name)?;
        let machine = device.machines.get(machine_name)?;
        let platform = machine.platform.as_ref()?;
        Some(CachePlatformInfo {
            has_speculative_prefetch: platform.has_speculative_prefetch.unwrap_or(false),
        })
    })();

    // Bounded-collection capacity resolution. Single-doc path
    // so the map carries at most one entry. CompileConst BCs copy the
    // literal through for uniform render handling (the render layer
    // never needs to read `m.capacity` when this map is populated).
    // DeployKey BCs reuse the limits lookup performed above — the validator
    // returned Ok ⇒ the value MUST be present in `machine.limits`. The
    // `index_by_field_sce_type` axis stays `None` because this path
    // lacks the orchestrator's element-type candidate map; BCs going
    // through `compile_forge_with_deploy` with `<sce:index-by>`
    // declared raise `InvalidConfig` at the render layer per the
    // upstream-honesty discipline.
    let bounded_collection_resolutions: Option<
        std::collections::HashMap<String, BoundedCollectionResolution>,
    > = (|| -> Option<_> {
        let forge::model::ForgeDocument::BoundedCollection(bc) = &doc else {
            return None;
        };
        let capacity: u32 = match &bc.capacity {
            forge::model::CapacitySource::CompileConst { value } => *value,
            forge::model::CapacitySource::DeployKey { key } => {
                let cfg = deploy?;
                let machine_name = target_machine?;
                let (machine_segment, limit_name) = parse_bounded_collection_deploy_key(key)?;
                if machine_segment != machine_name {
                    return None;
                }
                let machine = cfg
                    .device_for_machine(machine_name)
                    .and_then(|d| d.machines.get(machine_name))?;
                *machine.limits.get(limit_name)?
            }
        };
        let mut map = std::collections::HashMap::new();
        map.insert(
            bc.name.clone(),
            BoundedCollectionResolution {
                capacity,
                index_by_field_sce_type: None,
                index_by_imports: Vec::new(),
                element_swift_unlowered: None,
                // A single document: its element is not in hand, and the
                // collection declares no index here.
                element_cpp_printed: false,
                element_kotlin_printed: false,
                element_go_printed: false,
            },
        );
        Some(map)
    })();

    // SCE Protocol-Synthesis RFC §synth-5-P: a queue's `source="deploy"`
    // capacity and participants resolve here, where the deploy file and the
    // target machine are in hand, and a key naming an undeclared limit is
    // refused before anything is emitted. Single-document path, so the map
    // carries at most one entry.
    let queue_resolutions = match (&doc, deploy, target_machine) {
        (forge::model::ForgeDocument::Queue(queue), Some(cfg), Some(machine_name)) => {
            let resolution =
                resolve_queue_deploy_limits(queue, cfg, machine_name, label.diagnostic_label)?;
            Some(std::collections::HashMap::from([(
                queue.name.clone(),
                resolution,
            )]))
        }
        _ => None,
    };

    let options = ForgeCompileOptions {
        cache_platform,
        bounded_collection_resolutions,
        queue_resolutions,
        ..Default::default()
    };

    // Cross-resolution. The `<sce:link-rx>` ref must resolve to a
    // declared kind=link import and the `<sce:inbox>` ref to a kind=queue
    // one; under `compile_forge_with_deploy` the validator was previously
    // missing — re-wiring closes the gap.
    validate_worker_cross_refs(&doc, &parsed.imports, label.diagnostic_label)?;

    // A backend with no emitter for the kind is refused here, before any step
    // below reads `language`: the import resolution is per-backend and has no
    // arm for a backend that renders nothing.
    forge::codegen_matrix::check(doc.kind(), language)
        .map_err(|e| Located::in_file(forge::error::ForgeError::from(e), label.diagnostic_label))?;
    // A backend that serves no decimal (docs/adr/0162, D12) refuses a document
    // that declares one by name, as [`compile_forge_from_parsed`] does.
    if let Some(refused) = forge::decimal_lanes::refusal(&doc, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }
    // So does one that serves no JSON object of no schema (docs/adr/0163,
    // "Amendment (2026-12-25)", A5).
    if let Some(refused) = forge::json_object_lanes::refusal(&doc, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }
    // A backend that opens no machine with an open value (docs/adr/0206, D7)
    // refuses a statechart that declares one by name, as
    // [`compile_forge_from_parsed`] does.
    if let Some(refused) = forge::open_value_lanes::refusal(&doc, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }
    // A declaration has nothing to resolve or render, and imports nothing.
    if forge::codegen_matrix::lookup(doc.kind(), language)
        == forge::codegen_matrix::EmitOutcome::Declaration
    {
        return Ok(generator::GeneratedOutput::default());
    }

    let template_base = locate_template_base().map_err(|missing| {
        Located::in_file(
            forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
            label.diagnostic_label,
        )
    })?;

    // RFC §synth-5-I — `<sce:extern>` rejected on
    // non-MCU backends. Mirrors the gate in
    // [`compile_forge_with_imports`]; the deploy-aware path catches
    // the rejection one stage later (after potential plugin loading)
    // because plugin entries also count as `<sce:extern>` declarations
    // through `parsed.externs`. Reuses the existing
    // `codegen/mcu-class-kind-on-non-mcu-language` family, with
    // `kind = "<sce:extern>"` to disambiguate from kind-
    // axis rejection on the same code.
    if !extern_decls.is_empty()
        && matches!(
            language,
            generator::Language::Kotlin | generator::Language::Go | generator::Language::Python
        )
    {
        return Err(Located::new(
            forge::error::GenerateError::CodegenMcuClassKindOnNonMcuLanguage {
                kind: "<sce:extern>".to_string(),
                language: language_wire_name(language).to_string(),
            }
            .into(),
            label.diagnostic_label,
            None,
            None,
        ));
    }

    // A worker's inbox is the queue it imports (RFC §synth-5-P, Migration), so
    // rendering one needs the import named. This path reads one document and no
    // files, so the contexts are the provisional ones the imports declare, named
    // for the stems of their `src` (the import pass that reads the files is
    // `compile_forge_from_parsed`'s). Every other kind is rendered as before,
    // with none.
    let import_ctx = if matches!(doc, forge::model::ForgeDocument::Worker(_)) {
        forge::generator::resolve_imports(&parsed.imports, &language, &options)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?
    } else {
        Vec::new()
    };
    // What a codec document is held to, as [`compile_forge_from_parsed`] asks
    // it, with the contexts this road has.
    if let forge::model::ForgeDocument::Codec(m) = &doc {
        forge::generator::validate_codec(m, &import_ctx)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    }

    let output = match language {
        generator::Language::Cpp => forge::generator::generate_cpp_with_imports_and_externs(
            &doc,
            &template_base,
            &import_ctx,
            &extern_decls,
            &options,
        ),
        // Kotlin, Go and Python take the options too. They were handed the
        // options-less entry points, so the deploy's resolutions (a queue's
        // capacity, participants and what the deploy says of the target) never
        // reached them and a `source="deploy"` number was refused as unresolved
        // on exactly the three backends that could not be told.
        generator::Language::Kotlin => forge::generator::generate_kotlin_with_imports(
            &doc,
            &template_base,
            &import_ctx,
            &options,
        ),
        generator::Language::Rust => forge::generator::generate_rust_with_imports_and_externs(
            &doc,
            &template_base,
            &import_ctx,
            &extern_decls,
            &options,
        ),
        generator::Language::Go => {
            forge::generator::generate_go_with_imports(&doc, &template_base, &import_ctx, &options)
        }
        generator::Language::Python => forge::generator::generate_python_with_imports(
            &doc,
            &template_base,
            &import_ctx,
            &options,
        ),
        generator::Language::C11 => forge::generator::generate_c11_with_imports_and_externs(
            &doc,
            &template_base,
            &import_ctx,
            &extern_decls,
            &options,
        ),
        generator::Language::Swift => forge::generator::generate_swift_with_imports(
            &doc,
            &template_base,
            &import_ctx,
            &options,
        ),
    }
    .map_err(|e| Located::in_file(e, label.diagnostic_label))?;

    // C5 codegen-invariant guard: `pool/cache-pre-arm-invalidate-missing-on-speculative-core`
    // (§synth-5-E). When the resolved platform has
    // `has_speculative_prefetch: true` AND the pool declares
    // `cache-policy: maintain`, the rendered source MUST contain a
    // `sce_dcache_invalidate_by_addr` call. The post-render scan
    // catches a future template edit that drops the pre-arm RX
    // invalidate edge, surfacing the regression as a typed
    // diagnostic rather than silently corrupting RX data on M7+
    // cores. Only meaningful for Rust + C11 (the two backends that
    // emit buffer-pool); Cpp/Go/Kotlin/Python don't produce
    // buffer-pool output and skip silently.
    if matches!(
        language,
        generator::Language::Rust | generator::Language::C11
    ) {
        if let forge::model::ForgeDocument::BufferPool(pool) = &doc {
            if pool.cache_policy == forge::model::CachePolicy::Maintain {
                if let Some(plat) = options.cache_platform.as_ref() {
                    if plat.has_speculative_prefetch {
                        let backend = match language {
                            generator::Language::Rust => "rust",
                            generator::Language::C11 => "c11",
                            generator::Language::Cpp
                            | generator::Language::Kotlin
                            | generator::Language::Go
                            | generator::Language::Python
                            | generator::Language::Swift => unreachable!(),
                        };
                        let primary = output.files.first().map_or("", |(_, src)| src.as_str());
                        if !primary.contains("sce_dcache_invalidate_by_addr") {
                            return Err(Located::new(
                                ValidationError::PoolCachePreArmInvalidateMissingOnSpeculativeCore {
                                    name: pool.name.clone(),
                                    backend: backend.to_string(),
                                }
                                .into(),
                                label.diagnostic_label,
                                None,
                                None,
                            ));
                        }
                    }
                }
            }
        }
    }

    Ok(output)
}

/// Resolve the deploy.yaml `extern_symbols.target_plugin` field into
/// a [`forge::target_plugin::PluginSymbol`] vector for the
/// plugin-aware parser.
///
/// Failure mapping (one spec-verbatim code):
///
/// - `BaselineConflict` → [`forge::error::ValidationError::ExternTargetPluginSymbolConflict`]
///   (§synth-5-I verbatim).
/// - `ReadFile` / `Yaml` / `UnknownAbi` → [`forge::error::ForgeError::Io`]
///   (existing `io/filesystem` code). The plugin file lives outside
///   the SCXML pipeline; treating its load failures as I/O on the
///   pipeline's input set keeps the wire-code surface bounded
///   to the spec-verbatim conflict axis. A dedicated
///   `extern/target-plugin-load` family is deliberately not minted: a
///   new diagnostic code is a wire-surface addition, and these are
///   ordinary I/O failures on a file the pipeline reads. Splitting
///   them would widen that surface without telling the author
///   anything the I/O code does not already say.
fn load_target_plugin_for_compile(
    cfg: &mesh::deploy::DeployConfig,
    diag_label: &str,
) -> Result<Vec<forge::target_plugin::PluginSymbol>, forge::error::Located<forge::error::ForgeError>>
{
    use forge::error::{ForgeError, Located, ValidationError};
    use forge::target_plugin::{parse_target_plugin_yaml, TargetPluginLoadError};

    let plugin_path = match cfg
        .extern_symbols
        .as_ref()
        .and_then(|es| es.target_plugin.as_ref())
    {
        Some(p) => p,
        None => return Ok(Vec::new()),
    };

    match parse_target_plugin_yaml(plugin_path) {
        Ok(symbols) => Ok(symbols),
        Err(TargetPluginLoadError::ReadFile { path, source }) => Err(Located::new(
            ForgeError::Io {
                path: std::path::PathBuf::from(path),
                source,
            },
            diag_label,
            None,
            None,
        )),
        Err(TargetPluginLoadError::Yaml { path, source }) => Err(Located::new(
            ForgeError::Io {
                path: std::path::PathBuf::from(path),
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, source.to_string()),
            },
            diag_label,
            None,
            None,
        )),
        Err(TargetPluginLoadError::UnknownAbi { path, name, abi }) => Err(Located::new(
            ForgeError::Io {
                path: std::path::PathBuf::from(path),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "plugin symbol `{name}` declares unknown ABI `{abi}`; only `c` and `rust` are accepted (closed set)"
                    ),
                ),
            },
            diag_label,
            None,
            None,
        )),
        Err(TargetPluginLoadError::BaselineConflict { path, name }) => Err(Located::new(
            ValidationError::ExternTargetPluginSymbolConflict {
                name,
                plugin_path: path,
            }
            .into(),
            diag_label,
            None,
            None,
        )),
    }
}

/// Compile a forge SCXML with cross-file import resolution, validation,
/// and language-specific codegen.
///
/// For each `<sce:import>`, validates the file exists relative to
/// `base_dir` and that its declared `kind` matches the actual kind in
/// the file, then renders the forge document for `language` with the
/// supplied `options`. This is the single entry point for crossfile
/// forge codegen — the CLI, test harness, and in-process build scripts
/// all go through here.
pub fn compile_forge_with_imports(
    content: &str,
    label: DocumentLabel<'_>,
    language: generator::Language,
    base_dir: &Path,
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};

    let parsed = forge::parser::parse_forge_with_imports(content, label)?.ok_or_else(|| {
        Located::new(
            ValidationError::WrongPipeline {
                kind: forge::model::ForgeKind::Statechart,
                pipeline: crate::Pipeline::Forge,
            }
            .into(),
            label.diagnostic_label,
            None,
            None,
        )
    })?;
    compile_forge_root(&parsed, content, label, language, base_dir, options)
        .map(|(output, _instance)| output)
}

/// What [`compile_forge_root`] generates of a root document: the output, and
/// the instance it was generated as when the root is a generic.
pub type CompiledRoot = (
    generator::GeneratedOutput,
    Option<forge::instance::Instance>,
);

/// Compile the root document of a run, `parsed` read from `content`, held to
/// the arguments the command line gives it or a set gives the instance it
/// generates (docs/adr/0166, D6, [`forge::type_param::hold_root`]). A written
/// document is compiled as it is. A generic is compiled as the instance its
/// arguments make, under its unit's name, its refusals still naming the file
/// its author wrote; one given no argument for a parameter generates nothing.
/// The one way `generate`, `check` and a set reach a root, so they cannot
/// disagree about what a generic generates.
pub fn compile_forge_root(
    parsed: &forge::model::ParsedForge,
    content: &str,
    label: DocumentLabel<'_>,
    language: generator::Language,
    base_dir: &Path,
    options: &ForgeCompileOptions,
) -> Result<CompiledRoot, forge::error::Located<forge::error::ForgeError>> {
    let instance = forge::type_param::hold_root(parsed, content, label.diagnostic_label, base_dir)?;
    let output = match &instance {
        Some(instance) => compile_forge_from_parsed(
            &instance.parsed,
            DocumentLabel {
                identifier: instance.parsed.document.name(),
                diagnostic_label: label.diagnostic_label,
            },
            language,
            base_dir,
            options,
        )?,
        None => compile_forge_from_parsed(parsed, label, language, base_dir, options)?,
    };
    Ok((output, instance))
}

/// The file of a Rust deployment (docs/adr/0077 §7): a storage profile that
/// holds each field of each codec `documents` hold or import at the capacity
/// `deployment` gives it, or at its bound.
///
/// A Rust tree takes a profile and holds no capacity, so one tree, generated
/// from the same documents by [`compile_forge_with_imports`], serves every
/// deployment in a build. The file goes beside the tree's modules, which it
/// names as `super::<codec>`. Its `deps` are every document read, for a build
/// script's `rerun-if-changed`. `options` gives the include directories and the
/// template source.
pub fn compile_rust_deployment(
    documents: &[&Path],
    deployment: &forge::deployment::RustDeployment,
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::deployment::RustDeploymentError> {
    let (ctx, deps) = forge::deployment::context(documents, &options.include_dirs, deployment)?;
    let template_base = locate_template_base().map_err(|missing| {
        forge::error::Located::in_file(
            forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
            deployment.source.clone(),
        )
    })?;
    let text = forge::generator::render_rust_deployment(&template_base, options, ctx)
        .map_err(|e| forge::error::Located::in_file(e, deployment.source.clone()))?;
    Ok(generator::GeneratedOutput {
        files: vec![(forge::deployment::file_name(&deployment.name), text)],
        deps,
        ..Default::default()
    })
}

/// The file of the module of a set's shared bodies (docs/adr/0225, D6): every
/// item the Rust outputs of the set's codecs hand up
/// ([`generator::GeneratedOutput::shared`]), each once, in the order of their
/// names. A codec of the set read or written alike with others calls an item of
/// it, so the file goes beside the codec modules, which name it as
/// `super::shared_bodies` ([`forge::shared_bodies::MODULE`]); a build declares
/// it under no codec's feature, so each codec compiles beside it whatever other
/// codec the build leaves out. A set whose codecs hand up no item has no file
/// to write, and the output then holds none. `options` gives the template
/// source.
pub fn compile_rust_shared_bodies<'a>(
    items: impl IntoIterator<Item = &'a forge::shared_bodies::SharedItem>,
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::error::ForgeError> {
    let items = forge::shared_bodies::SharedItems::of(items)?;
    if items.is_empty() {
        return Ok(generator::GeneratedOutput::default());
    }
    let template_base = locate_template_base().map_err(|missing| {
        forge::error::ForgeError::from(forge::error::GenerateError::from(missing))
    })?;
    let text = forge::generator::render_rust_shared_bodies(&template_base, options, &items)?;
    Ok(generator::GeneratedOutput {
        files: vec![(forge::shared_bodies::file_name(), text)],
        ..Default::default()
    })
}

/// The units of the record views `views` derive (docs/adr/0102, section 1.1)
/// on `language`: each record, union and enum a view of a codec a document of
/// the test profile names as a message type derives, each once, from the
/// templates `options` gives ([`forge::generator::render_message_units_rust`]).
/// A run writes them beside the documents that name them. A backend that
/// generates no codec message type yet
/// ([`forge::codegen_matrix::CODEC_MESSAGE_BACKENDS`]) refuses every document
/// that names one before a view reaches here, and has no unit to write.
pub fn compile_message_units(
    views: &[forge::record_view::MessageView],
    language: generator::Language,
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::error::ForgeError> {
    if views.is_empty() {
        return Ok(generator::GeneratedOutput::default());
    }
    if language != generator::Language::Rust {
        return Err(forge::error::GenerateError::unsupported(format!(
            "the units of the record view of a codec message type are generated on Rust \
             alone, and not on {} (docs/adr/0102, section 1.1)",
            language.canonical_name()
        ))
        .into());
    }
    let template_base = locate_template_base().map_err(|missing| {
        forge::error::ForgeError::from(forge::error::GenerateError::from(missing))
    })?;
    let files = forge::generator::render_message_units_rust(&template_base, views, options)?;
    Ok(generator::GeneratedOutput {
        files,
        ..Default::default()
    })
}

/// Forge codegen entry point for callers who already hold a
/// [`forge::model::ParsedForge`].
///
/// Splits the parse step out of [`compile_forge_with_imports`] so
/// downstream consumers — most importantly the `sce-codegen` CLI when
/// `--emit-ast=<path>` is set — can parse exactly once, observe or
/// emit the parsed IR, and only then trigger codegen. Eliminates the
/// previous double-parse on the AST emit path: parser cost is bounded
/// today but the typed-expression pipeline and XSD validator are
/// growth axes, and re-parsing the same document twice is an
/// architecture mismatch (`ParsedForge` is a cacheable artefact —
/// callers should not have to throw it away just to get codegen).
///
/// Semantics are byte-identical to `compile_forge_with_imports`
/// running on the same input: the wrapper now just funnels through
/// here after parsing. Existing call sites do not change.
pub fn compile_forge_from_parsed(
    parsed: &forge::model::ParsedForge,
    label: DocumentLabel<'_>,
    language: generator::Language,
    base_dir: &Path,
    options: &ForgeCompileOptions,
) -> Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::Located;

    // docs/adr/0166, D3 and D4: what each import passes a generic, held to
    // the generic's parameters before any import is read as an instance.
    forge::check_once::check_imports(parsed, base_dir, label.diagnostic_label)?;

    // docs/adr/0166, D6: a generic generates nothing of its own. One the
    // command line or a set names an instance of reaches here as that
    // instance ([`forge::type_param::hold_root`]), and one written alone is
    // refused.
    forge::type_param::hold_written(parsed, label.diagnostic_label)?;

    // What the deployment says this codec's storing forms hold is read before
    // anything sizes one (docs/adr/0077 §7). The parsed document stays the
    // caller's: a capacity is no fact of it. A tree that serves every
    // deployment only checks it ([`generator::Language::tree_holds_capacities`]).
    let with_capacities;
    let parsed = match &parsed.document {
        forge::model::ForgeDocument::Codec(m)
            if options.codec_capacities.contains_key(&m.name)
                && !language.tree_holds_capacities() =>
        {
            m.check_capacities(&options.codec_capacities)
                .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
            parsed
        }
        forge::model::ForgeDocument::Codec(m) if options.codec_capacities.contains_key(&m.name) => {
            let mut held = parsed.clone();
            if let forge::model::ForgeDocument::Codec(m) = &mut held.document {
                m.take_capacities(&options.codec_capacities)
                    .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
            }
            with_capacities = held;
            &with_capacities
        }
        _ => parsed,
    };

    // SCE Protocol-Synthesis RFC §synth-5-O — forge IR provenance pre-emit
    // guard. Runs before import resolution + cross-doc validators so a
    // missing-provenance regression in any parser site surfaces with
    // its own diagnostic instead of cascading into a downstream
    // import / cross-resolution error.
    forge::provenance::validate_forge_emission_provenance(
        &parsed.document,
        label.diagnostic_label,
    )?;

    // A name declared twice is refused before anything reads the
    // document, so it is named as the duplicate it is — not as the cycle,
    // shadowed import or rendering failure it would later become. See
    // `forge::namespace` for the four shapes that each slipped past or
    // were misnamed.
    forge::namespace::check(parsed, label.diagnostic_label)?;

    // A backend that serves no decimal (docs/adr/0162, D12) refuses a document
    // that declares one by name, before it reads the document's imports.
    if let Some(refused) = forge::decimal_lanes::refusal(&parsed.document, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }
    // A JSON object of no schema in a place that holds none is refused in one
    // sentence on every backend: the place is judged before a backend that serves
    // no such type refuses it by name, as one that serves no decimal does, and
    // before a view is planned over the types of its places (docs/adr/0163,
    // "Amendment (2026-12-25)", A1 and A5).
    forge::json_object_positions::check(parsed, base_dir, label.diagnostic_label)?;
    if let Some(refused) = forge::json_object_lanes::refusal(&parsed.document, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }
    // A backend that opens no machine with an open value (docs/adr/0206, D7)
    // refuses a statechart that declares one by name, before it reads the
    // document's imports, as one that serves no decimal does.
    if let Some(refused) = forge::open_value_lanes::refusal(&parsed.document, language) {
        return Err(Located::in_file(
            forge::error::ForgeError::from(refused),
            label.diagnostic_label,
        ));
    }

    // docs/adr/0170, D2: a backend that does not generate the interface of a
    // seam holds the seam to its rules and refuses it by name before it reads
    // the document's imports, which it would resolve for an interface it does
    // not write (as a backend that serves no decimal does, above).
    if let forge::model::ForgeDocument::Seam(m) = &parsed.document {
        if !forge::codegen_matrix::SEAM_BACKENDS.contains(&language) {
            forge::seam::check(parsed, base_dir, label.diagnostic_label)?;
            return Err(Located::in_file(
                forge::error::ForgeError::from(forge::seam::document_ungenerated(m)),
                label.diagnostic_label,
            ));
        }
    }

    let template_base = locate_template_base().map_err(|missing| {
        Located::in_file(
            forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
            label.diagnostic_label,
        )
    })?;

    // A view is read into its plan, with every view it imports, before the
    // import graph is walked: a cycle of views is refused as one
    // (`view/cycle`, docs/adr/0151, D3), and every refusal of D12 the
    // document's plan gives is given here, once, before any backend is asked,
    // so the verdict does not depend on the language.
    let view_plan = forge::view::typed_plan(parsed, base_dir, label.diagnostic_label)?;

    // The import graph: a cycle below this document is refused, and the
    // transitive `<sce:import>` closure this compile read is returned —
    // reported below as `GeneratedOutput::deps`. Whether an import's
    // members exist is the expression layer's question, asked where each
    // expression is read.
    //
    // Walked before any import is enriched: the enrichment reads each codec
    // import as it is generated, its own imports enriched in turn
    // (`read_codec_file_as`), and that read follows the graph down. So the
    // graph is held acyclic first, and a cycle is named from this document,
    // as the one compiled. ⚠ Walked after the enrichment, a cycle of codecs
    // compiled for Rust recursed through it until the stack ran out (from
    // 2026-12-03, when the Rust enrichment began to read each codec import
    // as it is generated, to 2026-12-21).
    let import_sources = forge::cross_kind_check::check(parsed, base_dir, label.diagnostic_label)?;

    let mut import_ctx = forge::generator::resolve_imports(&parsed.imports, &language, options)
        .map_err(|e| Located::in_file(e, label.diagnostic_label))?;

    validate_and_enrich_imports(
        &mut import_ctx,
        &parsed.imports,
        base_dir,
        &language,
        options,
        label.diagnostic_label,
    )?;

    // docs/adr/0174, D1, as amended 2026-12-22: of a codec it imports, a document
    // names the unit by its path where its kind prints the codec through the
    // import identity (`names_codec_by_path`); any other importer is refused by
    // name.
    let kind = parsed.document.kind();
    if !forge::extern_unit::names_codec_by_path(kind) {
        if let Some(imp) = import_ctx
            .iter()
            .filter(|imp| imp.kind == "codec")
            .find(|imp| forge::extern_unit::path_of(&options.externs, &imp.document_name).is_some())
        {
            return Err(Located::new(
                forge::extern_unit::codec_importer_refused(kind, &imp.document_name).into(),
                label.diagnostic_label,
                imp.line,
                None,
            ));
        }
    }
    // A unit of the test profile names a type of another document through that
    // document's module, at any depth, with no import line to hold the unit at a
    // path to its document: on the lanes of `TEST_PROFILE_LANES` it holds each
    // unit the build names that it reaches, one check each
    // (`ForgeCompileOptions::extern_units`); on every other it names what it
    // reaches through its sibling, and a build that names one is refused by name
    // at the import that reaches it.
    let extern_units = if kind.is_test_profile() {
        Some(forge::extern_unit::test_profile_units(
            &parsed.imports,
            label.diagnostic_label,
            base_dir,
            &options.externs,
            &options.include_dirs,
            kind,
            language,
        )?)
    } else {
        None
    };

    // docs/adr/0102, section 1.1: a template and a port type of the test profile
    // name a codec they import as a message type, whose value is its record
    // view, on a backend that generates one: each such import carries the view,
    // which the scope of the document's types holds under the codec's alias
    // (`forge::generator::import_type_scope`). A codec whose value the view has
    // no form for is refused at its import.
    let messages = forge::record_view::named_messages(parsed, base_dir, language)
        .map_err(|(e, line)| Located::new(e, label.diagnostic_label, line, None))?;
    for view in messages {
        if let Some(ctx) = import_ctx.iter_mut().find(|ctx| ctx.alias == view.alias) {
            ctx.record_type = Some(view.record);
        }
    }

    // docs/adr/0100 §1.2: the codec each known arm holds where its body's tag
    // is the arm's own, imported beside the document's own imports. The
    // document names none of them, so each is kept where the imports it names
    // are (`held_aliases`).
    let mut held_aliases: Vec<String> = Vec::new();
    if let forge::model::ForgeDocument::Codec(model) = &parsed.document {
        let held = known_arm_imports(model, &parsed.imports, &import_ctx, base_dir, language);
        held_aliases.extend(held.iter().map(|i| i.alias.clone()));
        if !held.is_empty() {
            let mut held_ctx = forge::generator::resolve_imports(&held, &language, options)
                .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
            validate_and_enrich_imports(
                &mut held_ctx,
                &held,
                base_dir,
                &language,
                options,
                label.diagnostic_label,
            )?;
            import_ctx.extend(held_ctx);
        }
        // docs/adr/0180, amendment of 2026-12-18: the codec each kept
        // identity's body is written by, kept as the arms' are.
        let kept = kept_arm_imports(model, &parsed.imports, &import_ctx, base_dir, language);
        held_aliases.extend(kept.iter().map(|i| i.alias.clone()));
        if !kept.is_empty() {
            let mut kept_ctx = forge::generator::resolve_imports(&kept, &language, options)
                .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
            validate_and_enrich_imports(
                &mut kept_ctx,
                &kept,
                base_dir,
                &language,
                options,
                label.diagnostic_label,
            )?;
            // The writer names each by its module's path, and the value, its
            // view and its storage hold none of them: no line imports one.
            for imp in kept_ctx.iter_mut() {
                imp.unspelled = true;
            }
            import_ctx.extend(kept_ctx);
        }
    }

    // Physical-quantity unit-mismatch
    // arithmetic verification. Walks expression sites whose typed
    // operands could collide on `sce:quantity=…` annotations and
    // surfaces `validation/cross-kind-type-mismatch` (typed via
    // `ValidationError::QuantityUnitMismatch`, sharing the existing
    // DiagnosticCode slot per the user-confirmed reuse decision) on
    // the first mismatch. Runs after cross-kind check so the unit
    // walker can trust that imported alias references resolve.
    forge::quantity_check::check(parsed, label.diagnostic_label)?;

    // A transform output may read a sibling output — the generator
    // lowers that read to a call of the sibling's own function. A CYCLE
    // among them cannot be lowered (the emitted functions would call
    // each other forever), so it is refused here, before any language is
    // rendered: the verdict must not depend on which backend was asked
    // for. See `forge::transform_dep_check` for the measurement that
    // prompted both halves.
    forge::transform_dep_check::check(parsed, label.diagnostic_label)?;

    // The integer arithmetic contract (SCE_FORGE.md §3.4.1): an algorithm
    // whose integer operation the range analysis cannot prove safe must
    // declare `may-fail`. Judged here, once, before any language is rendered,
    // for the reason the transform check above gives: the verdict must not
    // depend on which backend was asked for.
    if let forge::model::ForgeDocument::Algorithm(m) = &parsed.document {
        // docs/adr/0205, D6: a call of a codec the body makes is judged, and
        // refused by name on a backend that does not lower one, before the
        // judges below type the body: they are taught the call only for a
        // codec whose value the backend holds (`codec_call::signatures`).
        forge::codec_call::reject_in_unsupported_lang(m, &import_ctx, language)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        // docs/adr/0210, D7: a call of an algorithm that returns a text or a
        // byte string likewise, judged where it stands and refused by name on
        // a backend that does not lower one.
        forge::buffer_call::reject_in_unsupported_lang(m, &import_ctx, language)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        judge_algorithm_body(m, &import_ctx)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        // docs/adr/0086, section 16.12, item 4: a C++ algorithm holds each value it
        // builds in place, so what it and the algorithms it calls hold together is held
        // to the stack a thread has.
        if language == generator::Language::Cpp {
            if let Some(refused) =
                forge::stack_sum::algorithm_over_budget(&parsed.document, &parsed.imports, base_dir)
            {
                return Err(Located::in_file(refused.into(), label.diagnostic_label));
            }
        }
    }

    // docs/adr/0100 §1.1, §1.2, docs/adr/0173 decision 5: a document that
    // imports a codec the backend refuses for a construct it does not print is
    // refused for it, since the unit its member names is not written. A codec
    // is refused where it is rendered, after its own validators, in the same
    // sentence (`codec_construct_refusal`).
    if !matches!(parsed.document, forge::model::ForgeDocument::Codec(_)) {
        if let Some(why) = forge::generator::imported_construct_refusal(
            language,
            &parsed.document.kind().to_string(),
            parsed.document.name(),
            &import_ctx,
        ) {
            return Err(Located::in_file(
                forge::error::ForgeError::from(forge::error::GenerateError::unsupported(why)),
                label.diagnostic_label,
            ));
        }
    }

    // A codec states whether its encode can refuse a value (docs/adr/0065):
    // the statement is held to the refusals the encode has, once, before any
    // language is rendered, for the reason the checks above give.
    // The refusals are those of the entries a chain's identifier tells apart,
    // so an identifier that names nothing of its entry codec is refused first.
    if let forge::model::ForgeDocument::Codec(m) = &parsed.document {
        // The bits of a field are judged by its enum's carrier only now that
        // the imports name it (docs/adr/0095 §3): the parse could not.
        forge::parser::refuse_codec_bits_by_carrier(m, label, |alias| {
            crate::forge::cbor_unit::enum_carrier(&import_ctx, alias)
        })?;
        // docs/adr/0095, amendment of 2026-12-25: so are the bits of such a
        // field by the enum's variants, each a number they hold.
        forge::parser::refuse_variant_past_its_bits(m, label, |alias| {
            import_ctx
                .iter()
                .find(|i| i.kind == "enum" && i.alias == alias)
                .and_then(|i| i.enum_type.as_ref())
        })?;
        // docs/adr/0100 §3: a field of an enum is fixed to one of the enum's
        // variants, which the imports name only now, as they do its carrier.
        forge::parser::refuse_fixed_value_no_variant_declares(m, label, |alias| {
            import_ctx
                .iter()
                .find(|i| i.kind == "enum" && i.alias == alias)
                .and_then(|i| i.enum_type.as_ref())
                .map(|e| {
                    e.variants
                        .iter()
                        .map(|v| (v.name.clone(), v.value))
                        .collect()
                })
        })?;
        // What the document is held to beside the codecs it imports, asked here
        // once for every backend, so none renders a codec it was not asked of.
        forge::generator::validate_codec(m, &import_ctx)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        forge::codec_totality::check(m, &import_ctx)
            .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        // A text a grammar reads (docs/adr/0163), held to its checks above, is
        // served only where its reader is printed (docs/adr/0185, D8).
        forge::grammar::refuse_unserved(m, forge::standard_host::HostLane::Generated(language))
            .map_err(|e| {
                Located::in_file(forge::error::ForgeError::from(e), label.diagnostic_label)
            })?;
        // A value a CBOR entry holds is held in the type its unit declares
        // (docs/adr/0101, section 5.3): an enum, a record or a union whose
        // document did not resolve, and a record of no field, are refused here,
        // by name and alike for every language. What a backend does not print
        // yet is its own refusal (`cbor_codec::refusal`, section 5.4).
        let record_scope = forge::generator::import_type_scope(&import_ctx);
        if let Some(why) = forge::cbor_codec::unheld_value(m, &record_scope) {
            return Err(Located::in_file(
                forge::error::ForgeError::from(forge::error::GenerateError::unsupported_at(
                    format!("codec '{}': {why}", m.name),
                    m.source_location.clone(),
                )),
                label.diagnostic_label,
            ));
        }
        // A CBOR entry, or the map of them, whose largest encoding is past
        // 2^64 - 1 bytes has no number to size an encode by (docs/adr/0101,
        // section 4.4): refused here, alike for every language.
        if let Some(overflow) = forge::cbor_codec::size_overflow(m, &record_scope) {
            return Err(Located::in_file(overflow, label.diagnostic_label));
        }
        // A list a bound does not end is held to its walk moving
        // (docs/adr/0077 §7). Only such a list needs its imports read again.
        if m.fields.iter().any(|f| {
            matches!(f.bit_size, forge::model::BitSize::Repeat { .. }) && f.max_count.is_none()
        }) {
            let sized = sized_codec(m, &parsed.imports, base_dir, &mut HashSet::new());
            forge::codec_totality::check_lists_move(&sized)
                .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        }
    }

    // `previous(x)` reads x from the activation before this one: x must be
    // a field of this document and must say what it was before the first
    // one (`sce:initial`). Refused here, before any language, for the same
    // reason as the cycle above. Whether a bare `sce:initial` has a reader
    // at all is decided by `forge::retention` below, which asks this
    // module which fields are read that way.
    forge::previous_value::check(parsed, label.diagnostic_label)?;

    // A backend with no emitter for the kind is refused before any step below
    // reads `language`: the checks and the import resolution that follow are
    // per-backend and have no arm for a backend that renders nothing.
    forge::codegen_matrix::check(parsed.document.kind(), language)
        .map_err(|e| Located::in_file(forge::error::ForgeError::from(e), label.diagnostic_label))?;
    // A declaration has nothing to resolve or render, and imports nothing.
    if forge::codegen_matrix::lookup(parsed.document.kind(), language)
        == forge::codegen_matrix::EmitOutcome::Declaration
    {
        return Ok(generator::GeneratedOutput::default());
    }

    // ⚠ Every backend lowers `previous()` of a number, a bool or an enum.
    // The cells it does not lower are refused here, once, named — never left
    // to a renderer, where they would either not compile or keep a pointer
    // into memory the caller reuses:
    //
    //   bytes   on every backend: a buffer kept between activations needs a
    //           capacity, and no cell declares one.
    //   string  on C11: a `const char *` kept between activations points into
    //           the caller's buffer.
    //
    // C++, Rust, Go, Kotlin and Python hold an owned string and lower it.
    if let forge::model::ForgeDocument::Transform(m) = &parsed.document {
        for cell in forge::previous_value::cells(m) {
            let why = match (&cell.param.sce_type, language) {
                (
                    forge::model::SceType::Bytes,
                    generator::Language::Rust
                    | generator::Language::Cpp
                    | generator::Language::Kotlin
                    | generator::Language::Go
                    | generator::Language::Python
                    | generator::Language::C11
                    | generator::Language::Swift,
                ) => {
                    "a `bytes` field is not lowered for `previous()`: a buffer kept between \
                     activations needs a capacity, and no cell declares one"
                }
                (forge::model::SceType::String, generator::Language::C11) => {
                    "C11 keeps a `string` as a `const char *` into the caller's buffer, which \
                     the next activation may overwrite; C++, Rust, Go, Kotlin and Python hold \
                     an owned string and lower it"
                }
                (
                    _,
                    generator::Language::Rust
                    | generator::Language::Cpp
                    | generator::Language::Kotlin
                    | generator::Language::Go
                    | generator::Language::Python
                    | generator::Language::C11
                    | generator::Language::Swift,
                ) => continue,
            };
            // A cell exists only because an output reads it, so the read is
            // there to point at.
            let Some(read) = forge::previous_value::first_read(m, |f| f == cell.of) else {
                continue;
            };
            return Err(Located::new(
                forge::error::GenerateError::unsupported(format!(
                    "`previous({})` in output '{}' of transform '{}' has no {:?} codegen \
                     path: {why}",
                    read.field, read.output, m.name, language
                ))
                .into(),
                label.diagnostic_label,
                read.line,
                read.col,
            ));
        }
    }

    // `sce:default-covers` is the author's answer to the value-space
    // coverage report — "these variants reach the default on purpose".
    // The REPORT runs only when asked (`sce-codegen coverage`); the
    // CLAIM is checked here, on every build, because a claim nothing
    // verifies is how an attribute silences a question while meaning
    // nothing. Runs after cross-kind check so the imported enum the
    // claim is about is known to resolve.
    forge::coverage::check(parsed, base_dir, label.diagnostic_label)?;

    // A retained field's initial value is the one a system takes on the
    // day it is first switched on and on no other day — the value least
    // likely to be exercised by a test, and the one whose mistake
    // survives longest. Checking it here means a factory-fresh boot
    // cannot be the thing that discovers a misspelled variant.
    forge::retention::check(parsed, base_dir, label.diagnostic_label)?;

    // An event schema's default is what a delivery written before its field
    // existed reads in its place, so it has to be a value of the field. The
    // parser held it to everything the document alone can say; an enum
    // default names a variant only the enum document can confirm.
    forge::schema_revision::check(parsed, base_dir, label.diagnostic_label)?;

    // A union's cases are one to one with the variants of its tag's enum, the
    // enum is closed, and no case's record declares the tag's key: what the
    // parser could not ask without the documents the union imports
    // (docs/adr/0092, section 1.1).
    forge::union_check::check(parsed, base_dir, label.diagnostic_label)?;

    // An inductive document's union members are held to the same rules, and
    // every member an import names, and every use of one against its least
    // value and its least depth, is judged where the inductive documents are
    // read (docs/adr/0164, D1 to D3).
    forge::inductive::check(parsed, base_dir, label.diagnostic_label)?;

    // A record that holds a map or a set has no wire form: the key of each map
    // an event schema's field holds, and every position a wire form holds
    // that names such a record, are judged where the records are read
    // (docs/adr/0108, D13).
    forge::record_map::check(parsed, base_dir, label.diagnostic_label)?;

    // The record of an event schema nests no deeper than every runtime reads a
    // delivery (docs/adr/0087, "Amendment (2026-12-25)").
    forge::json_depth::check(parsed, base_dir, label.diagnostic_label)?;

    // A seam's declared failures, its init's one success, its initial
    // variants and every contract it states, in the scope each reads, judged
    // where the enumerations it imports are read (docs/adr/0170, D1).
    forge::seam::check(parsed, base_dir, label.diagnostic_label)?;

    // A tensor graph's constants, built from their text or held to their
    // file's digest, and each operator held to its check over its arguments'
    // types and its compile time constants (docs/adr/0177, D5).
    let tensor_graph = forge::tensor_graph::checked(parsed, base_dir, label.diagnostic_label)?;

    // A test template's positions below a field of an imported record or a
    // case of an imported union are typed by those documents, and its
    // references by the templates they name: what the parser could not ask
    // without them (docs/SCE_TEST_PROFILE.md §11.4).
    forge::test_template_check::check(parsed, base_dir, label.diagnostic_label)?;
    // A port type's messages carry distinct event names; a configuration's
    // ports and PTCs agree with its components; a test case runs in a
    // configuration; a suite selects by its features and declares what its
    // components read: what the parser could not ask without the documents a
    // test imports (docs/SCE_TEST_PROFILE.md §11.3, §11.6, §11.7, §11.8).
    forge::test_profile_assembly::check(parsed, base_dir, label.diagnostic_label)?;

    // A content-line codec reads a text off a line and names the variant whose
    // text it is, so an `enum:<alias>` entry needs an enum whose variants each
    // have a text a line can carry and no other variant has, and a number
    // without a sign, which the codec holds beside the text (docs/adr/0015).
    forge::content_line_enum::check(parsed, base_dir, label.diagnostic_label)?;

    // A `<sce:cycle>` stop that names no real value is a position no
    // cursor can land on — and because the stops ARE positions, it
    // shifts every stop after it, so the defect surfaces as "the wrong
    // alternative" some distance from the line that caused it.
    forge::cycle_check::check(parsed, base_dir, label.diagnostic_label)?;

    // Navigating a `<sce:cycle>` expands to ordinary conditionals over
    // the stops the document declares, so it is rewritten ONCE here
    // rather than lowered in each of the six backends: nothing about it
    // differs per language, and an emitter arm per backend is six copies
    // of one rewrite plus a seventh backend that silently lacks it.
    // Everything downstream — inference, folding, the unit checker,
    // every emitter — then sees expressions it already understands.
    //
    // ⚠ Runs AFTER `cycle_check`, so a cycle whose stops do not resolve
    // is refused before anything is expanded from it. `None` means the
    // document uses no cycles, and then the original document is passed
    // through untouched rather than cloned.
    let expanded = forge::cycle_expand::expand(parsed);
    let document = expanded.as_ref().unwrap_or(&parsed.document);

    // RFC §synth-5-C link-side cross-resolution. Runs after enrichment
    // populates the framer's largest frame on `ImportContext` (framer side) and
    // `ImportContext::buffer_pool_slot_size` (pool side); both axes
    // need to be present on the same `import_ctx` slice for the
    // comparison to fire. Cross-resolver is post-enrichment / pre-
    // codegen so a slot-size mismatch surfaces as `link/pool-slot-
    // smaller-than-framer-max` rather than as a silently-truncated
    // emit (or a silently-stage-copying TX path).
    validate_link_pool_framer_resolution(&parsed.document, &import_ctx, label.diagnostic_label)?;
    validate_link_framing(&parsed.document, &import_ctx, label.diagnostic_label)?;

    // RFC §synth-5-D worker cross-resolution. Per-doc resolution of
    // `<sce:link-rx ref>` against kind=link imports and `<sce:outbox
    // ref>` against kind=statechart imports. Silent-skip on non-
    // Worker docs. An earlier `ForgeWorkerRegistry` design was dropped
    // 2026-05-11 after preflight surfaced built-but-unconsumed
    // risk — the direct parsed.imports check is the textbook
    // path.
    validate_worker_cross_refs(&parsed.document, &parsed.imports, label.diagnostic_label)?;

    // RFC §synth-5-P Migration: the queue a worker names as its inbox is
    // single-consumer. Needs the imported document's cardinality, which
    // enrichment recorded on `import_ctx`.
    validate_worker_inbox_queue(&parsed.document, &import_ctx, label.diagnostic_label)?;

    // RFC §synth-5-I — `<sce:extern>` rejected on non-MCU
    // backends (Kotlin/Go/Python). The wire-format diagnostic reuses
    // the existing `codegen/mcu-class-kind-on-non-mcu-language` family
    // per spec prose ("rejected via codegen/mcu-class-kind-on-non-
    // mcu-language family"); the `kind` field carries the literal
    // string `<sce:extern>` to disambiguate from an MCU-class-kind
    // rejection on the same code (kind-axis rejection puts a kind name
    // there). Upstream parsing builds the `parsed.externs` slice;
    // this gate is the consumer that closes the built-but-unconsumed
    // path on non-MCU backends.
    if !parsed.externs.is_empty()
        && matches!(
            language,
            generator::Language::Kotlin | generator::Language::Go | generator::Language::Python
        )
    {
        return Err(Located::new(
            forge::error::GenerateError::CodegenMcuClassKindOnNonMcuLanguage {
                kind: "<sce:extern>".to_string(),
                language: language_wire_name(language).to_string(),
            }
            .into(),
            label.diagnostic_label,
            None,
            None,
        ));
    }

    // Every import above was validated and enriched, because a declaration
    // that names a missing file or the wrong kind is wrong whether or not
    // anything reads it. What is RENDERED depends only on the imports the
    // document names: Go refuses an unused import outright, and the backends
    // must not disagree about what this document depends on. See
    // `forge::import_use`.
    let mut named = forge::import_use::named_aliases(document, &parsed.cycles, &parsed.imports)
        .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    // A record parameter or local whose list field holds records reads each
    // element as a record of the algorithm's own import of its schema
    // (docs/adr/0086, section 7.3): the import is held, and, where no
    // expression names it too, no generated line spells it either.
    let mut listed_only = BTreeSet::new();
    if let forge::model::ForgeDocument::Algorithm(m) = document {
        // A union local of an algorithm names, beside its union, the record of
        // the case it builds (docs/adr/0092, section 6.1 item 5): no expression
        // spells that record, and a backend names its type where it builds the
        // case, so the record is read from the union's cases, which only the
        // enriched imports hold.
        named.extend(forge::algorithm_union::built_case_records(m, &import_ctx));
        listed_only = forge::generator::listed_element_records(m, &import_ctx)
            .into_iter()
            .filter(|alias| !named.contains(alias))
            .collect();
        named.extend(listed_only.iter().cloned());
    }
    // A codec a known arm holds in place of its body (docs/adr/0100 §1.2) is
    // named by the arm, through the plan, and rendered as an import of its own.
    named.extend(held_aliases);
    import_ctx.retain(|imp| named.contains(&imp.alias));
    // ... and names an enum it may name only as the tag of such a local, which
    // the renderer judges the tag's literal against and no generated line
    // spells: the local is built as a case of the union's own unit, which
    // names its tag's enum itself. Neither it nor a record held only as a
    // list's element is spelled (`ImportContext::unspelled`).
    if let forge::model::ForgeDocument::Algorithm(_) = document {
        let scope = forge::generator::import_type_scope(&import_ctx);
        let union_tag = |alias: &str| scope.unions.get(alias).map(|union| union.tag.clone());
        let tag_only = forge::import_use::tag_only_aliases(
            document,
            &parsed.cycles,
            &parsed.imports,
            &union_tag,
        )
        .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
        for imp in import_ctx.iter_mut() {
            imp.unspelled = tag_only.contains(&imp.alias) || listed_only.contains(&imp.alias);
        }
    }

    // A transform that reads a field through `previous()` is not callable as
    // the pure function a stateless import stands for: each of its output
    // functions also takes the values its holder keeps, and a caller passing
    // its own values alone has nowhere to keep them. The call would be
    // emitted with too few arguments, and exit 0 — so a document that NAMES
    // such an import is refused, at the import, until an import can hold a
    // transform's state the way a stateful import holds a filter's. One that
    // only declares it depends on nothing, and passes.
    if let Some((imp, read)) = import_ctx
        .iter()
        .find_map(|imp| imp.transform_state_read.as_ref().map(|read| (imp, read)))
    {
        return Err(Located::new(
            forge::error::GenerateError::unsupported(format!(
                "import '{}' names transform '{}', which reads `previous({})` in output \
                 '{}' and so keeps a value from one activation to the next; a transform \
                 is imported as a pure function, and one that keeps state cannot be \
                 called as one yet",
                imp.alias, imp.document_name, read.field, read.output
            ))
            .into(),
            label.diagnostic_label,
            imp.line,
            None,
        ));
    }

    // docs/adr/0174, D2: the digest the unit of an importable document carries,
    // of the document's own file, computed as an importer of it computes it.
    // A kind no importer names by its unit's path carries none, and nor does a
    // kind declared in place, whose label names the statechart's file.
    let digested;
    let digest = if !options.declared_in_place && forge::extern_unit::importable(document.kind()) {
        forge::document_digest::of_label(label.diagnostic_label, &options.include_dirs).map_err(
            |e| {
                Located::in_file(
                    forge::document_digest::unreadable(Path::new(label.diagnostic_label), e),
                    label.diagnostic_label,
                )
            },
        )?
    } else {
        None
    };
    // A view's plan rides with the options to the lane that prints its
    // circuit, and a tensor graph's constants to the lane that prints its
    // function, as the digest does to the unit that carries it.
    let options = if digest.is_some()
        || view_plan.is_some()
        || tensor_graph.is_some()
        || extern_units.is_some()
    {
        digested = ForgeCompileOptions {
            document_digest: digest.or(options.document_digest),
            view_plan,
            tensor_graph,
            extern_units: extern_units.unwrap_or_else(|| options.extern_units.clone()),
            ..options.clone()
        };
        &digested
    } else {
        options
    };

    let output = match language {
        generator::Language::Cpp => forge::generator::generate_cpp_with_imports_and_externs(
            document,
            &template_base,
            &import_ctx,
            &parsed.externs,
            options,
        ),
        generator::Language::Kotlin => forge::generator::generate_kotlin_with_imports(
            document,
            &template_base,
            &import_ctx,
            options,
        ),
        generator::Language::Rust => forge::generator::generate_rust_with_imports_and_externs(
            document,
            &template_base,
            &import_ctx,
            &parsed.externs,
            options,
        ),
        generator::Language::Go => forge::generator::generate_go_with_imports(
            document,
            &template_base,
            &import_ctx,
            options,
        ),
        generator::Language::Python => forge::generator::generate_python_with_imports(
            document,
            &template_base,
            &import_ctx,
            options,
        ),
        generator::Language::C11 => forge::generator::generate_c11_with_imports_and_externs(
            document,
            &template_base,
            &import_ctx,
            &parsed.externs,
            options,
        ),
        generator::Language::Swift => forge::generator::generate_swift_with_imports(
            document,
            &template_base,
            &import_ctx,
            options,
        ),
    }
    .map_err(|e| Located::in_file(e, label.diagnostic_label))?;
    // The unit above names the unit of each document this one names, which a generation
    // of its own writes: a document is refused where the backend refuses one of them,
    // once nothing of its own is.
    let named = |alias: &str| import_ctx.iter().any(|imp| imp.alias == alias);
    forge::named_units::check(parsed, &named, base_dir, label.diagnostic_label, language)?;
    // The forge backends render from the AST and know nothing about the
    // filesystem, so the dependency slice is attached here, at the one
    // layer that resolved imports. `GeneratedOutput::deps` is documented
    // as the single source of truth for build-system rerun invalidation;
    // leaving it empty on this route is what let `sce-codegen` re-derive
    // the direct imports and miss everything below them.
    let mut output = output;
    output.deps = import_sources;
    // The element of a collection this document imports is read with the
    // import (`ImportContext::bc_element`), so it is an input of this compile
    // as much as an imported document is.
    output.deps.extend(
        import_ctx
            .iter()
            .filter_map(|ctx| ctx.bc_element.as_ref())
            .filter_map(|element| crate::confine::canonicalize(&element.path).ok()),
    );
    output.deps.sort();
    output.deps.dedup();
    Ok(output)
}

/// Multi-doc compile entry point — SCE Protocol-Synthesis RFC §synth-5-D worker
/// outbox cross-resolution orchestrator (decisions locked 2026-05-12).
///
/// Walks every input doc (SCXML statechart + forge artifact files),
/// parses each, builds the build-wide [`forge::cross_doc_registry::
/// SceCrossDocRegistry`] (statechart + worker + link names) plus the
/// [`forge::pool_registry::ForgePoolRegistry`] (buffer-pool names),
/// then runs cross-document validators against the shared registries
/// before emitting code per-doc.
///
/// Distinguishing value vs the single-file entry points
/// ([`compile_scxml_lang_typed`], [`compile_forge_with_imports`]): the
/// orchestrator is the *only* production path that wires
/// [`parser::validate_on_sample_link_references`] into the build.
/// Before this entry point existed, the on-sample validator was
/// reachable only from tests — `<sce:on-sample link="undeclared">`
/// references silently passed every single-file build path (a
/// silently broken hook, closed by this orchestrator's wire-up).
///
/// Output shape: `Vec<(filename_basename, GeneratedOutput)>`. The
/// basename includes the source file extension so callers know which
/// emit path produced each artifact (forge sidecars travel together
/// in their `GeneratedOutput::files` vector; statechart sidecars
/// similarly).
///
/// Empty file lists (both slices empty) are legal and return an empty
/// output vector with no error — `compile_scxml_with_imports(&[], &[],
/// …)` is the no-op case the orchestrator must not crash on.
///
/// `deploy` is a deployment the set is judged against: the cross-document
/// validators above read it, and its per-machine artifacts are emitted. It
/// places no machine of the set: a deployment given as text has no file the
/// mutations and the transport of a machine read it from. The set a
/// deployment places, each machine of it mutated and given its transport as
/// `generate --deploy` gives one, is [`compile_set`]'s.
pub fn compile_scxml_with_imports(
    scxml_files: &[&Path],
    forge_files: &[&Path],
    template_dir: &Path,
    language: generator::Language,
    options: &ForgeCompileOptions,
    deploy: Option<&mesh::deploy::DeployConfig>,
) -> Result<Vec<(String, generator::GeneratedOutput)>, CompileError> {
    compile_set_in_scope(
        scxml_files,
        forge_files,
        template_dir,
        language,
        options,
        deploy.map_or(DeployScope::Absent, DeployScope::Judged),
    )
    .map(|set| {
        set.outputs
            .into_iter()
            .map(|produced| (produced.label, produced.output))
            .collect()
    })
}

/// The deployment a document set is generated for, as `orchestrate --deploy`
/// is given it: what it states, and the file it was read from.
///
/// The file is what places the machines. The deployment's mutations of a
/// machine ([`apply_deploy_model_mutations`]) and the machine's transport
/// ([`compile_mesh_transport`]) read it from there, and resolve beside it what
/// it names: the documents of the machines it places, the journals a pool
/// follows, a device's external configuration.
#[derive(Debug, Clone, Copy)]
pub struct SetDeployment<'a> {
    /// What the deployment states, read from [`Self::file`].
    pub config: &'a mesh::deploy::DeployConfig,
    /// The path the deployment was read from, as its reader was given it.
    pub file: &'a str,
    /// The statecharts of the set its caller did not name, taken in because a
    /// document of it reaches them (`--with-imports`), each by the path the
    /// set holds it under. Such a statechart is a member of the set, not a
    /// machine its caller asserts the deployment places: one the deployment
    /// places no machine on is generated as written, with no transport and no
    /// refusal. A statechart the caller named is a machine of the deployment,
    /// as the one document `generate --deploy` is handed is.
    pub reached: &'a [PathBuf],
    /// The server program of the deployment whose composition root the set is
    /// generated with (`--server`, docs/adr/0238, D1): the set holds the
    /// documents of its machines, and its last output is the root, which
    /// names every file of the others, and the schema of its configuration.
    pub server: Option<mesh::server_program::Declared<'a>>,
}

impl SetDeployment<'_> {
    /// Whether the statechart of the set held under `document`, whose machine
    /// the parse named `machine`, is a machine of this deployment: one its
    /// caller named, or one the deployment places.
    pub fn places(&self, document: &Path, machine: &str) -> bool {
        !self
            .reached
            .iter()
            .any(|reached| reached.as_path() == document)
            || self
                .config
                .device_for_machine(&self.config.machine_key_for(machine))
                .is_some()
    }
}

/// One output of a document set's compile ([`CompiledSet::outputs`]).
pub struct SetOutput {
    /// What the output is generated for: a document's file name, an
    /// instance's generic, or a machine of the deployment.
    pub label: String,
    pub output: generator::GeneratedOutput,
    /// The documents the output is generated from, which its files' header
    /// names (ADR 0094 section 4): its unit's own
    /// ([`output_reads::unit_seeds`]) and every member the compile read for
    /// it that their closure does not hold.
    /// The files the deployment writes for a machine, read from the
    /// deployment alone, are generated from the machine's statechart when the
    /// set holds it, and otherwise from every document of the set.
    pub generated_from: Vec<PathBuf>,
}

/// What the compile of a document set produced ([`compile_set`]).
#[derive(Default)]
pub struct CompiledSet {
    /// Every document's output, each with the documents it is generated from,
    /// in the order [`compile_scxml_with_imports`] returns them. A
    /// statechart's holds, beside its machine, the transport the deployment
    /// gives that machine.
    pub outputs: Vec<SetOutput>,
    /// What the build says of the deployed machines and does not refuse, one
    /// line each: each machine's, in the order the statecharts were compiled,
    /// as `generate --deploy` prints them for one ([`MeshResult::notices`]),
    /// then each event a machine of the set sends that the machine it names
    /// takes in no transition ([`validate_mesh_event_coverage`]).
    pub notices: Vec<String>,
    /// The files the transports read beside the deployment (a device's
    /// `vsomeip.json`), inputs of the run as the deployment is.
    pub reads: Vec<PathBuf>,
}

/// The document set `scxml_files` and `forge_files`, compiled as
/// [`compile_scxml_with_imports`] compiles it, and placed by `deployment` when
/// one is given: the one producer of a deployed set (`orchestrate --deploy`,
/// and `check`'s document-set route, which predicts its verdict).
///
/// Every machine of the set is given what `generate --deploy` gives one
/// document: the deployment's mutations of its model before its machine is
/// rendered, and after it, from the same model, its transport, written
/// beside the machine. A statechart the caller named is a machine: one the
/// deployment places no machine on is given them too, as `generate --deploy`
/// gives them to the document it is handed, so the set is refused where
/// `generate --deploy` refuses that document, on it. A statechart only
/// reached ([`SetDeployment::reached`]) is a machine when the deployment
/// places it, and otherwise a member generated as written, with no
/// transport. The set is generated for no one partition: a partition's
/// machine is the generation of `generate --partition`.
///
/// Every transport file is the machine's own, named by the machine. A file
/// two documents of the set would both write is refused, naming both, as
/// any two documents' files are; none is written over another.
pub fn compile_set(
    scxml_files: &[&Path],
    forge_files: &[&Path],
    template_dir: &Path,
    language: generator::Language,
    options: &ForgeCompileOptions,
    deployment: Option<SetDeployment<'_>>,
) -> Result<CompiledSet, CompileError> {
    compile_set_in_scope(
        scxml_files,
        forge_files,
        template_dir,
        language,
        options,
        deployment.map_or(DeployScope::Absent, DeployScope::Placed),
    )
}

/// The two entries' shared body, holding the map every refusal leaves
/// through.
fn compile_set_in_scope(
    scxml_files: &[&Path],
    forge_files: &[&Path],
    template_dir: &Path,
    language: generator::Language,
    options: &ForgeCompileOptions,
    scope: DeployScope<'_>,
) -> Result<CompiledSet, CompileError> {
    // Every refusal the set raises against a forge document is in that
    // document's expanded coordinates; it leaves here in the author's.
    // Statechart documents are placed where they are parsed.
    let mut sources = ForgeSources::default();
    compile_document_set(
        &mut sources,
        scxml_files,
        forge_files,
        template_dir,
        language,
        options,
        scope,
    )
    .map_err(|err| sources.authored(err))
}

/// What a document set's compile does with a deployment.
#[derive(Clone, Copy)]
enum DeployScope<'a> {
    /// None: the set is compiled as written.
    Absent,
    /// The set is judged against it and places no machine
    /// ([`compile_scxml_with_imports`]).
    Judged(&'a mesh::deploy::DeployConfig),
    /// The set is judged against it, and every statechart of it is placed by
    /// it ([`compile_set`]).
    Placed(SetDeployment<'a>),
}

impl<'a> DeployScope<'a> {
    /// What the deployment states, whatever the set does with it.
    fn config(self) -> Option<&'a mesh::deploy::DeployConfig> {
        match self {
            DeployScope::Absent => None,
            DeployScope::Judged(config) => Some(config),
            DeployScope::Placed(deployment) => Some(deployment.config),
        }
    }

    /// The deployment that places the set's machines, if one does.
    fn placement(self) -> Option<SetDeployment<'a>> {
        match self {
            DeployScope::Placed(deployment) => Some(deployment),
            DeployScope::Absent | DeployScope::Judged(_) => None,
        }
    }
}

/// A refusal raised while the deployment `deployment_file` places the machine
/// of `document` in a set, placed as [`place_mesh_refusal`] places it. One
/// of neither the deployment nor a statement of the document is placed on the
/// document whose machine it refused, the one member of the set it names. A
/// judge that reads one document as its deployment places it
/// (`formal::document_model::read_document`) places a refusal the same.
pub fn set_machine_refusal(
    err: mesh::error::MeshError,
    deployment_file: &str,
    document: &str,
) -> CompileError {
    place_mesh_refusal(err, deployment_file, document).unwrap_or_else(|unplaced| {
        forge::error::Located::new(
            forge::error::ForgeError::from(unplaced),
            document,
            None,
            None,
        )
    })
}

/// The forge documents a build set read, each once, in the order read —
/// the text every later pass works from, and the map its refusals leave
/// through.
///
/// Read once, not once per pass: this used to read and expand each forge
/// input again for code generation, so a file edited between the two
/// reads was validated as one text and generated as another.
#[derive(Default)]
struct ForgeSources {
    docs: Vec<(PathBuf, model::AuthoredPositions)>,
}

impl ForgeSources {
    /// Keep `positions` for the document read from `path` — once per
    /// label, so a document named twice is not mapped twice.
    fn record(&mut self, path: &Path, positions: model::AuthoredPositions) {
        if self
            .docs
            .iter()
            .all(|(_, known)| known.document != positions.document)
        {
            self.docs.push((path.to_path_buf(), positions));
        }
    }

    /// `err`, with every position in a document of this set moved to
    /// where its author wrote it.
    fn authored(&self, err: CompileError) -> CompileError {
        self.docs
            .iter()
            .fold(err, |err, (_, positions)| positions.authored(err))
    }
}

fn compile_document_set(
    sources: &mut ForgeSources,
    scxml_files: &[&Path],
    forge_files: &[&Path],
    template_dir: &Path,
    language: generator::Language,
    options: &ForgeCompileOptions,
    scope: DeployScope<'_>,
) -> Result<CompiledSet, CompileError> {
    use forge::cross_doc_registry::SceCrossDocRegistry;
    use forge::error::{Located, ValidationError};
    use forge::pool_registry::ForgePoolRegistry;

    // What every judgement below reads of the deployment, and the deployment
    // that places the set's statecharts, when one does.
    let deploy = scope.config();
    let placement = scope.placement();
    let mut notices: Vec<String> = Vec::new();
    let mut reads: Vec<PathBuf> = Vec::new();
    // What the machines of the server whose root the set is generated with ask
    // of it, each read from the model its machine is rendered from.
    let mut served: Vec<mesh::server_program::MachinePart> = Vec::new();
    if let Some((deployment, server)) =
        placement.and_then(|deployment| Some((deployment, deployment.server?)))
    {
        server.refuse_language(language).map_err(|refused| {
            set_machine_refusal(refused.into(), deployment.file, deployment.file)
        })?;
    }

    // Pass 1: parse forge docs, populate cross-doc + pool registries.
    // Worker docs are also captured for the worker-outbox
    // cross-resolution pass (`validate_worker_outbox_references`), which
    // cannot run until pass 2 finishes registering SCXML statechart
    // names (workers may route their outbox to statechart inboxes).
    //
    // Bounded-collection docs + codec/procedure docs + aggregated
    // externs are captured for the bounded-collection cross-doc
    // resolution pass (`validate_bounded_collection_cross_refs`). The
    // `SceCrossDocRegistry` reserves SCXML-cross-reference semantics
    // for Link / Statechart / Worker kinds (those that SCXML
    // documents may reference via `<sce:on-sample>` /
    // `<sce:outbox>`), while codec + procedure participate only in
    // forge→forge cross-references as bounded-collection element
    // types — so that surface lives on a dedicated map (decision
    // 2026-05-13).
    let mut namespace = DocumentNamespace::default();
    // docs/adr/0225, D7, sixteenth amendment: the site of each chain of the
    // set, no two of which are one number.
    let mut chain_sites = forge::chain_site::ChainSites::default();
    let mut cross_doc = SceCrossDocRegistry::new();
    let mut pool_reg = ForgePoolRegistry::new();
    let mut workers_for_outbox: Vec<(String, forge::model::WorkerModel)> = Vec::new();
    let mut bounded_collections_for_xref: Vec<(String, forge::model::BoundedCollectionModel)> =
        Vec::new();
    let mut queues_for_xref: Vec<(String, forge::model::QueueModel)> = Vec::new();
    let mut broadcast_logs_for_xref: Vec<(String, forge::model::BroadcastLogModel)> = Vec::new();
    let mut element_type_candidates: std::collections::HashMap<
        String,
        forge::model::ForgeDocument,
    > = std::collections::HashMap::new();
    // Which element-type candidates emit a `{Codec}Owned` mirror, keyed by
    // the snake element name a bounded-collection resolves against. Built
    // beside `element_type_candidates` from the same parse so the two cannot
    // disagree about a document.
    let mut element_type_owned_mirrors: std::collections::HashMap<String, bool> =
        std::collections::HashMap::new();
    // The element-type candidates the C++ backend prints from their plan, by
    // snake element name: a reader of such an element reads each field through
    // its accessor (docs/adr/0081 step 4). Decided by the same predicate the
    // codec emit uses, on a C++ compile only.
    let mut element_type_cpp_printed: HashSet<String> = HashSet::new();
    // Those the Swift backend prints from their plan: a log over such an
    // element reads each flag input its value says off it (docs/adr/0081 step
    // 5). Decided by the same predicate the codec emit uses, on a Swift
    // compile only.
    let mut element_type_swift_printed: HashSet<String> = HashSet::new();
    // Those the Python backend prints from their plan, which a log over such an
    // element reads each flag input its value says off, as on a Swift compile
    // (docs/adr/0081 step 4).
    let mut element_type_python_printed: HashSet<String> = HashSet::new();
    // Likewise on a Kotlin compile: a collection over such an element holds
    // each byte string and text in the value class of its bound.
    let mut element_type_kotlin_printed: HashSet<String> = HashSet::new();
    // Likewise on a Go compile: a collection over such an element reads its
    // index field through the element's method, and a log over such an element
    // reads the flag inputs its value says off it (docs/adr/0065 §6 R4a).
    let mut element_type_go_printed: HashSet<String> = HashSet::new();
    // Likewise on a C11 compile: their encode reads the flag inputs the value
    // says off the value (docs/adr/0065 §6 R4a), so a log over such an element
    // reads those off it.
    let mut element_type_c11_printed: HashSet<String> = HashSet::new();
    let mut element_import_sources: std::collections::HashMap<
        String,
        (Vec<forge::model::ForgeImport>, PathBuf),
    > = std::collections::HashMap::new();
    let mut all_externs: Vec<forge::model::ExternDeclaration> = Vec::new();
    // Deploy-aware cross-doc link validators (`validate_links_cross_doc`,
    // `validate_links_burst_invariants`, `validate_reassembly_cross_doc`)
    // need the parsed forge LinkModel + BufferPoolModel by name. Capture
    // them during pass-1 alongside the worker/BC vectors so the deploy-
    // aware orchestrator pass can build &HashMap views without re-parsing.
    // Mirrors the `workers_for_outbox` + `bounded_collections_for_xref`
    // pattern; consumed by `validate_*_cross_doc` only when `deploy` is
    // `Some` — `None` (deploy-unaware path) silent-skips
    // (no deploy ⇒ no cross-doc deploy-vs-forge to check).
    // The link's own `<sce:import>` list rides in the third slot
    // because a pool ref may resolve either way: through the build's
    // document set (this orchestrator's `--forge` inputs) or through
    // the link document's own import, which names a file directly.
    // `validate_link_pool_refs` accepts either, so both resolution
    // paths have to be reachable from one capture — a parallel vector
    // could disagree with this one about which link an import belongs
    // to.
    let mut link_models_for_xref: Vec<(
        String,
        forge::model::LinkModel,
        Vec<forge::model::ForgeImport>,
    )> = Vec::new();
    let mut pool_models_for_xref: Vec<(String, forge::model::BufferPoolModel)> = Vec::new();
    // What only the set holds for its forge members, each fact kept with the
    // members it was read from, so each member's output records what it read
    // of the others (ADR 0094 section 4).
    let mut facts = output_reads::SetFacts::default();

    for forge_path in forge_files {
        let path_text = forge_path.to_string_lossy();
        let path_str: &str = &path_text;
        // Read + expand. This function resolves its documents from paths,
        // so it owns the preprocessor step its callers cannot reach — the
        // statechart half already does, via `compile_model`. Recorded
        // before the parse result is judged, so a refusal of this very
        // text leaves through its map.
        let loaded = load_forge_source(forge_path, &options.include_dirs)?;
        let label = DocumentLabel::for_input_path(path_str);
        let parsed = forge::parser::parse_forge_with_imports(loaded.text(), label);
        sources.record(forge_path, loaded.positions);
        let parsed = parsed?.ok_or_else(|| {
            Located::new(
                ValidationError::WrongPipeline {
                    kind: forge::model::ForgeKind::Statechart,
                    pipeline: crate::Pipeline::Forge,
                }
                .into(),
                path_str,
                None,
                None,
            )
        })?;
        namespace.claim(parsed.document.name(), path_str)?;
        chain_sites.hold(&parsed.document, |line| forge::error::SourceLocation {
            file: path_str.to_string(),
            line,
            col: None,
        })?;
        cross_doc.record_document(&parsed.document);
        pool_reg.record_document(&parsed.document);
        // Aggregate every parsed doc's externs into the
        // build-wide slice consumed by the multi-writer atomic-
        // import check. The spec contract is "atomic imports must
        // exist somewhere in the build", so the union across all
        // forge docs is the relevant surface; per-doc isolation would
        // force authors to redeclare atomics in every BC doc, which
        // contradicts the §synth-5-I trust-surface design.
        all_externs.extend(parsed.externs.iter().cloned());
        // What the set's facts about this member are keyed by: its name, and
        // the element it holds when it holds one.
        let element = match &parsed.document {
            forge::model::ForgeDocument::BoundedCollection(bc) => Some(bc.element_type.as_str()),
            forge::model::ForgeDocument::Queue(queue) => Some(queue.element_type.as_str()),
            forge::model::ForgeDocument::BroadcastLog(log) => Some(log.element_type.as_str()),
            _ => None,
        };
        facts.member(forge_path, parsed.document.name(), element);

        // Capture per-kind for downstream cross-doc validators. The
        // worker-outbox path needs workers; the bounded-collection
        // path needs bounded-collections (subject docs) + codec /
        // procedure (element-type candidates). Other forge docs (link
        // / algorithm / buffer-pool / timer / transform / condition /
        // lookup / interpolation / filter / observer / validator)
        // silently skip — they have no role in either cross-doc
        // surface.
        match parsed.document {
            forge::model::ForgeDocument::Worker(worker) => {
                workers_for_outbox.push((path_str.to_string(), worker));
            }
            forge::model::ForgeDocument::BoundedCollection(bc) => {
                bounded_collections_for_xref.push((path_str.to_string(), bc));
            }
            forge::model::ForgeDocument::Queue(queue) => {
                queues_for_xref.push((path_str.to_string(), queue));
            }
            forge::model::ForgeDocument::BroadcastLog(log) => {
                broadcast_logs_for_xref.push((path_str.to_string(), log));
            }
            forge::model::ForgeDocument::Link(link) => {
                // The cross-doc link validators read this
                // back by link name to follow `<sce:rx-pool ref>` to
                // the bound BufferPoolModel. The diagnostic label (the
                // path as the caller named it, SCE_ERROR_CONTRACT.md
                // §2.2) rides along so error sites name the forge link
                // doc that wrote the offending ref.
                link_models_for_xref.push((path_str.to_string(), link, parsed.imports.clone()));
            }
            forge::model::ForgeDocument::BufferPool(pool) => {
                // The reassembly + burst validators look up pool
                // slot_count / slot_size / variant via this capture.
                // `pool_reg` only stores the kind discriminator; full
                // BufferPoolModel field access requires the parallel
                // capture vector.
                pool_models_for_xref.push((path_str.to_string(), pool));
            }
            doc @ (forge::model::ForgeDocument::Codec(_)
            | forge::model::ForgeDocument::Procedure(_)) => {
                // Element-type candidate map keyed by doc name; the
                // namespace claim above refuses a second document of any
                // kind under a taken name, so `insert` never replaces.
                let key = doc.name().to_string();
                element_import_sources.insert(
                    key.clone(),
                    (
                        parsed.imports.clone(),
                        forge_path
                            .parent()
                            .unwrap_or_else(|| Path::new("."))
                            .to_path_buf(),
                    ),
                );
                // Whether this candidate emits an owned mirror, decided by
                // the SAME predicate the codec emit uses
                // (`emit_owned == codec_is_borrowed`). A bounded-collection
                // storing this element must name the mirror when there is
                // one and the plain type when there is not; deriving that
                // from the element's field list instead would be a guess
                // that disagrees with the emit for a list of fixed-width
                // bodies (the repeat sentinel reads as `bytes`) and for a
                // codec borrowed only through a variant arm. Computed here
                // because this is the one place holding the document's own
                // imports and directory — the file graph the transitive walk
                // needs.
                if let forge::model::ForgeDocument::Codec(codec) = &doc {
                    let base_dir = forge_path
                        .parent()
                        .map_or_else(|| Path::new(".").to_path_buf(), |p| p.to_path_buf());
                    let mut visited: HashSet<PathBuf> = HashSet::new();
                    visited.insert(forge_path.to_path_buf());
                    let borrowed = codec_is_borrowed_recursive(
                        codec,
                        &parsed.imports,
                        &base_dir,
                        &mut visited,
                    );
                    // Both facts of this element, its mirror and whether the
                    // backend prints it, are read from this codec.
                    facts.read_for_element(&filters::to_snake_case(key.clone()), forge_path);
                    element_type_owned_mirrors
                        .insert(filters::to_snake_case(key.clone()), borrowed);
                    // Whether the backend of this compile prints the element
                    // from its plan, decided as the import of a collection
                    // decides it for an algorithm that walks the collection
                    // (`printed_element`), so the two cannot answer apart.
                    if printed_element(forge_path, language, options)?.printed {
                        let snake = filters::to_snake_case(key.clone());
                        match language {
                            generator::Language::Cpp => {
                                element_type_cpp_printed.insert(snake);
                            }
                            generator::Language::Go => {
                                element_type_go_printed.insert(snake);
                            }
                            generator::Language::Swift => {
                                element_type_swift_printed.insert(snake);
                            }
                            generator::Language::Python => {
                                element_type_python_printed.insert(snake);
                            }
                            generator::Language::Kotlin => {
                                element_type_kotlin_printed.insert(snake);
                            }
                            generator::Language::C11 => {
                                element_type_c11_printed.insert(snake);
                            }
                            generator::Language::Rust => {}
                        }
                    }
                }
                element_type_candidates.insert(key, doc);
            }
            // EventSchema and Enum documents are deliberately NOT indexed
            // here. Both are reached through a statechart's
            // `<sce:import src="…">`, and that import is resolved once, at
            // the parse seam, by following the `src` to the document it
            // names — the map every consumer then reads off the model
            // (`SCXMLModel::imported_event_schemas`): the receive-/send-side
            // typecheck, the `<sce:action>` validator, the engine-need
            // analyzer, the mesh cross-machine schema comparison, and all
            // six backend payload builders.
            //
            // A build-wide index keyed by file stem would be a second
            // answer to that question, and a weaker one: two documents with
            // the same stem index identically, so a validator reading the
            // index could typecheck against one schema while codegen
            // lowered against another. One import, one resolution.
            _ => {}
        }
    }

    // Pass 2: parse SCXML docs, register statechart names, run cross-ref
    // validators against the shared registries. The on-sample wire-up
    // here is the production-side closure for the pre-Atomic-A silently
    // broken hook (`feedback_silently_broken_hooks.md`).
    //
    // ADR 0057 §6: the set's selection of features, as each statechart reads
    // it: the variant it denotes for one written against a feature model, the
    // document as written for any other. Decided once, here, so the
    // validators below and the codegen of pass 3 read one variant of each.
    let set_label = scxml_files
        .iter()
        .chain(forge_files)
        .next()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let selections = member_selections(
        scxml_files,
        &options.include_dirs,
        options.features.as_deref(),
        &set_label,
    )?;
    let mut scxml_models: Vec<(std::path::PathBuf, SCXMLModel)> = Vec::new();
    for (scxml_path, selection) in scxml_files.iter().zip(&selections) {
        let path_str = scxml_path.to_str().unwrap_or("");
        // Pass-2 only consumes the model for cross-doc validators
        // (`validate_on_sample_link_references`, `resolve_listener_links`,
        // per-instance event-queue checks). Preprocessor deps are
        // re-collected in pass-3 by `compile_scxml_lang_typed_with_section`
        // and attached to each per-doc `GeneratedOutput.deps` — so
        // dropping them here is intentional, not a leak.
        let ParsedSCXML { model, .. } = compile_model(
            path_str,
            &options.include_dirs,
            selection.as_deref(),
            options.design_lints,
        )?;
        // A statechart's name is its file stem — `SCXMLModel::name` is the
        // label's identifier, never the `name` attribute — so every
        // statechart registers, and an outbox ref `<owner>.inbox` names
        // the file. This read `if !model.name.is_empty()` under a comment
        // about documents without a `name` attribute; the attribute never
        // reached this value, so the branch skipped nothing.
        namespace.claim(&model.name, path_str)?;
        cross_doc.record_statechart(model.name.clone());
        scxml_models.push(((*scxml_path).to_path_buf(), model));
    }
    for (path, model) in &scxml_models {
        parser::validate_on_sample_link_references(
            model,
            &cross_doc,
            &pool_reg,
            &path.to_string_lossy(),
        )?;
    }

    // §scxml-6.2.4: a member that sends to `#_parent` needs a parent, and
    // the set is the only place the build can see who invokes whom. Judged
    // beside the design-time lints every member already passed through
    // `compile_model`, and for their reason: a member invoked from outside
    // the set looks the same from inside it (docs/SCE_ACCEPTED_SUBSET.md,
    // "A document set whose member sends to a parent nobody is"). Not
    // judged against a deploy topology, whose machines may be invoked by
    // peers this build does not contain.
    if deploy.is_none() {
        let labels: Vec<String> = scxml_models
            .iter()
            .map(|(path, _)| path.to_string_lossy().into_owned())
            .collect();
        let members: Vec<(&str, &SCXMLModel)> = labels
            .iter()
            .zip(&scxml_models)
            .map(|(label, (_, model))| (label.as_str(), model))
            .collect();
        parent_send_analyzer::refuse_orphans(&members)?;
    }

    // ── EventSchema receive- + send-side typecheck ──
    //
    // Runs inside the parser, not here. The typecheck must validate the
    // schema map that *codegen* consumes, and that map
    // ([`SCXMLModel::imported_event_schemas`]) is resolved at the parse
    // seam by following each `<sce:import src="…">` to the document it
    // names. Re-resolving it here against a build-wide index keyed by file
    // stem would be a second, weaker answer to the same question — two
    // files with the same stem index identically, so the validator could
    // typecheck a `cond` against one schema while codegen lowered it
    // against another. One resolution, one map, one validation.
    //
    // Validating at the parse seam also reaches the entry points this
    // orchestrator does not own: `sce-codegen generate` parses a single
    // document and never calls into here, and used to emit typed payload
    // accesses that were never typechecked at all.

    // ── Link pool-ref cross-doc resolution ──
    //
    // First of the forge→forge cross-doc validators, per the
    // spec-section walk order the passes below follow: the link kind,
    // then the worker outbox, then bounded collections. Needs only
    // pass-1 captures, so it does not wait on pass-2 statechart
    // registration.
    //
    // Ordering it ahead of the deploy-aware block is also what makes
    // that block's joins well-founded: those reach the pool through
    // the very ref this pass proves resolves, and every one of them
    // skips on a miss — `resolve_link_rx_pool_slot_count` returns
    // `None`, and `validate_links_burst_invariants` /
    // `validate_reassembly_cross_doc` `continue` past the link. That
    // skip is right for a partial topology and wrong for a typo, and
    // only this entry point can tell the two apart, because only it is
    // handed the whole build.
    //
    // Deploy-independent by construction — the ref is a forge→forge
    // fact — so unlike the deploy block this one does not gate on
    // `deploy.is_some()`.
    validate_link_pool_refs(&link_models_for_xref, &pool_reg)?;

    // ── Link framer-ref cross-doc resolution ──
    //
    // The pool pass's twin, and ordered right behind it for the same
    // reason it sits ahead of the deploy block: the slot-size join
    // (`validate_link_pool_framer_resolution`, one layer down in
    // `compile_forge_with_imports`) reaches the codec through this very
    // ref and returns `Ok(())` on a miss. A ref proven to resolve is
    // what makes that comparison well-founded rather than skipped.
    //
    // Pool before framer matches the element order a link document
    // writes and keeps the first refusal predictable when a document
    // dangles on both axes.
    validate_link_framer_refs(&link_models_for_xref, &cross_doc)?;

    // ── Worker outbox cross-resolution ──
    //
    // Runs after pass-2 statechart registration so worker→statechart
    // outbox refs resolve symmetrically with worker→worker refs.
    // Captured WorkerModels from pass 1 carry the diag_label
    // (basename) so the diagnostic anchor points at the worker doc
    // that wrote the offending `<sce:outbox>`.
    validate_worker_outbox_references(&workers_for_outbox, &cross_doc)?;

    // ── Bounded-collection cross-doc resolution ──
    //
    // Runs after pass-1 captures all parsed forge docs (so
    // `element_type_candidates` + `all_externs` are
    // populated) and after worker outbox so cross-doc validators run
    // in spec-section order (§synth-5-D outbox before §synth-5-L bounded-
    // collection). Independent of SCXML statechart registration — the
    // surface is forge→forge entirely (codec/procedure element
    // types + atomic-purpose `<sce:extern>` declarations), so it
    // does not depend on pass-2's statechart-name population. Failing
    // here short-circuits codegen pass-3, matching the worker outbox
    // pattern.
    validate_bounded_collection_cross_refs(
        &bounded_collections_for_xref,
        &element_type_candidates,
        &all_externs,
    )?;
    // A queue stores the element document's own type, so its element type
    // resolves against the same candidates a bounded collection's does
    // (RFC §synth-5-P).
    validate_queue_cross_refs(&queues_for_xref, &element_type_candidates)?;
    // A broadcast log stores the bytes of the element document's own wire
    // form, so its element type resolves against the same candidates (ADR
    // 0062 §3), and that form must have a largest size (ADR 0062 §4), read
    // through the element documents' own imports.
    let broadcast_log_elements = validate_broadcast_log_cross_refs(
        &broadcast_logs_for_xref,
        &element_type_candidates,
        &element_import_sources,
    )?;

    // ── Deploy-aware cross-doc link validators ──
    //
    // When `deploy`
    // is `Some`, three validators fire in spec-section walk order:
    //   1. `validate_links_cross_doc` (§synth-5-K) — every forge
    //      `<sce:link name=X>` must have a `deploy.machines.<n>.links.X`
    //      counterpart, and vice versa.
    //   2. `validate_links_burst_invariants` (§synth-5-K) —
    //      RX pool drain capacity vs declared `burst_pps` per the
    //      cooperative tick window.
    //   3. `validate_reassembly_cross_doc` (§synth-5-M) —
    //      slot_size vs mtu, reassembly fragment count, trust class,
    //      stage-copy WCET.
    //
    // All three silent-skip on `None` deploy
    // (no deploy ⇒ no deploy-vs-forge axis to check). When deploy
    // is `Some`, the validators consume `&HashMap` views over the
    // pass-1 capture vectors — single source of truth for the
    // 3-way join `deploy.links.<X>` → forge `<sce:link>` →
    // `<sce:rx-pool ref>` → `BufferPoolModel`. Failure short-circuits
    // codegen pass-3, matching the worker outbox + BC cross-doc
    // pattern. Errors route through `ForgeError::Mesh(MeshError)` so
    // the wire payload preserves all rich DeployError diagnostic
    // fields (machine + link_name + pool_name + slot_count +
    // burst_pps + tick_period_us + arrivals_per_tick / drain_per_second);
    // forge-side reassembly validators emit `ValidationError`
    // directly per the existing `#[from]` flow.
    // ── Listener-role cross-doc validation ──
    //
    // Runs BEFORE listener-link resolution so partial-claim failures
    // surface as typed `link/...` or `scxml/...` diagnostics rather
    // than silently dropping into the listener-set union. Three typed
    // codes fire here:
    //   - link/deploy-role-listener-without-scxml-accept-side-role
    //   - scxml/accept-side-role-without-listener-link
    //   - link/role-listener-with-non-session-arming-trust-class
    // Legacy fixtures (no explicit role / session-role declarations)
    // silent-pass per the staged-migration discipline; the
    // promotion to required-on-every-listener waits until every
    // fixture declares the explicit role pair.
    if let Some(deploy_cfg) = deploy {
        validate_cross_doc_listener_roles(deploy_cfg, &scxml_models).map_err(|e| {
            Located::new(
                forge::error::ForgeError::Validation(e),
                deploy_cfg.label(),
                None,
                None,
            )
        })?;
    }

    // ── Listener-pair resolution (explicit-role join) ──
    //
    // Computed unconditionally so deploy-aware downstream consumers
    // (the C13 cross-doc validators + the per-doc compile_forge_with_imports
    // codegen pass) see a single source of truth. Defaults to an
    // empty set on `deploy: None` paths — silent-skip:
    // no deploy ⇒ no machine.source × session_arming axis to scan;
    // listener-pair synthesis cannot fire. The join is the
    // explicit-role pair only — the legacy substate-driven walker
    // was deleted from this path; `accepting_substate_present`
    // survives solely as the parser migration-helper's data source.
    let listener_links: std::collections::BTreeSet<String> = match deploy {
        Some(deploy_cfg) => {
            let roles = listener_link_roles(deploy_cfg, &scxml_models);
            // A link's role is read from the statecharts of the machines that
            // declare it a listener, whichever role each one claims.
            for (link, role) in &roles {
                for document in &role.read_from {
                    facts.read_for_name(link, document);
                }
            }
            listeners_of(roles)
        }
        None => std::collections::BTreeSet::new(),
    };

    if let Some(deploy_cfg) = deploy {
        let forge_link_models_view: std::collections::HashMap<String, &forge::model::LinkModel> =
            link_models_for_xref
                .iter()
                .map(|(_, link, _)| (link.name.clone(), link))
                .collect();
        let pool_models_view: std::collections::HashMap<String, &forge::model::BufferPoolModel> =
            pool_models_for_xref
                .iter()
                .map(|(_, pool)| (pool.name.clone(), pool))
                .collect();
        let forge_link_names: Vec<String> = forge_link_models_view
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<String>>()
            .into_iter()
            .collect();

        // The diag_label for cross-doc failures points at the deployment —
        // the cross-doc axis names a deploy-side fact, not a per-forge-
        // doc parser error — by the path it was read from
        // (`DeployConfig::label`); `Located::new` carries the label.
        let deploy_label = deploy_cfg.label();

        mesh::deploy::validate_links_cross_doc(deploy_cfg, &forge_link_names)
            .map_err(mesh::error::MeshError::from)
            .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        mesh::deploy::validate_links_burst_invariants(
            deploy_cfg,
            &forge_link_models_view,
            &pool_models_view,
        )
        .map_err(mesh::error::MeshError::from)
        .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        mesh::deploy::validate_link_driver_class_consistency(deploy_cfg, &forge_link_models_view)
            .map_err(mesh::error::MeshError::from)
            .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        mesh::deploy::validate_link_listeners_cross_doc(deploy_cfg, &forge_link_models_view)
            .map_err(mesh::error::MeshError::from)
            .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        mesh::deploy::validate_reassembly_cross_doc(
            deploy_cfg,
            &forge_link_models_view,
            &pool_models_view,
            &listener_links,
        )
        .map_err(|e| Located::new(e.into(), deploy_label, None, None))?;

        // C13 deferred-2: stateless_accept hmac_extern / rng_extern
        // allowlist (SCE Protocol-Synthesis RFC §synth-5-K). The
        // sorted union of §synth-5-I baseline + target_plugin-loaded symbols
        // is the closed candidate set. The orchestrator path loads
        // plugin_symbols here (mirroring `compile_forge_with_deploy`'s
        // single-doc loader) so the validator sees the same registry
        // composition the parser would see.
        // load_target_plugin_for_compile returns Located<ForgeError>
        // (the same type as the orchestrator's CompileError alias) —
        // bubble through with ?. Any plugin-load failure surfaces at
        // the deploy.yaml label set above.
        let orchestrator_plugin_symbols = load_target_plugin_for_compile(deploy_cfg, deploy_label)?;
        mesh::deploy::validate_stateless_accept_externs(deploy_cfg, &orchestrator_plugin_symbols)
            .map_err(mesh::error::MeshError::from)
            .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        // ── Cross-machine EventSchema validation ─────────────────
        //
        // Per-machine schema visibility (derived from each statechart's
        // `<sce:import kind="event-schema">` declarations) is compared
        // across every cross-machine `<send target="#X">` so divergent
        // schemas surface as `mesh/event-schema-mismatch` instead of
        // silently producing two incompatible wire contracts. Runs in
        // the deploy-aware path because the rejection depends on the
        // mesh topology — single-statechart compilations (no deploy)
        // cannot exhibit a cross-machine mismatch by construction.
        mesh::deploy::validate_event_schemas_cross_machine(deploy_cfg, &scxml_models)
            .map_err(mesh::error::MeshError::from)
            .map_err(|e| deploy_refusal(deploy_cfg, e))?;

        // ── link/inbound-event-queue-unsized (§synth-5-N) ──
        //
        // SCE Protocol-Synthesis RFC §synth-5-N verbatim — for every link
        // carrying `<sce:inbound>` events, the build must observe an
        // event-queue capacity binding from one of two sources:
        // SCXML per-instance `sce:capacity="N"` on the
        // machine's source SCXML doc (preferred), or deploy
        // `scheduler.default_event_queue_capacity` (fallback). The
        // validator walks the deploy/forge link union pair to enumerate
        // (machine, link_name, inbound_count) tuples and fires the
        // diagnostic when both size sources are absent.
        //
        // Sites the validator joins:
        //   1. `forge_link_models_view` (built above) → inbound count
        //      per link name.
        //   2. `deploy.machines.<m>.links` → which machine owns the
        //      link.
        //   3. `scxml_models` (already parsed in pass 2 above) → the
        //      machine's source SCXML's `event_queue_capacity`.
        //   4. `deploy.machines.<m>.scheduler.default_event_queue_capacity`
        //      → per-machine fallback.
        //
        // Silent-skip when the link has no inbound
        // events declared OR when no SCXML imports the link (no FSM
        // downstream to size).
        for device in deploy_cfg.topology.values() {
            for (machine_name, machine) in device.machines.iter() {
                for link_name in machine.links.keys() {
                    let Some(forge_link) = forge_link_models_view.get(link_name) else {
                        continue;
                    };
                    let inbound_count = forge_link.inbound.len() as u32;
                    if inbound_count == 0 {
                        continue;
                    }

                    // Per-instance source: machine.source SCXML's
                    // event_queue_capacity wins. Match scxml model by
                    // basename = machine.source. A child session names no
                    // document of its own, so it matches none of the set.
                    let machine_source = machine.source_path().unwrap_or_default();
                    let model = scxml_models.iter().find_map(|(path, model)| {
                        let matches = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .is_some_and(|n| n == machine_source)
                            || path.to_str().is_some_and(|p| p == machine_source);
                        if matches {
                            Some(model)
                        } else {
                            None
                        }
                    });
                    let has_per_instance = model.and_then(|m| m.event_queue_capacity).is_some();
                    // Per-machine fallback source.
                    let has_per_machine = machine
                        .scheduler
                        .as_ref()
                        .and_then(|s| s.default_event_queue_capacity)
                        .is_some();

                    if !has_per_instance && !has_per_machine {
                        return Err(Located::new(
                            ValidationError::LinkInboundEventQueueUnsized {
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                                inbound_event_count: inbound_count,
                            }
                            .into(),
                            deploy_label,
                            None,
                            None,
                        ));
                    }
                }
            }
        }
    }

    // Bounded-collection codegen resolutions for the orchestrator
    // path. CompileConst BCs copy the literal capacity through; DeployKey
    // BCs are skipped here (no deploy access on this entry point — those
    // route through [`compile_forge_with_deploy`]). For BCs with
    // `<sce:index-by>`, extract the type and enum import context of the named field
    // from the resolved element-type ForgeDocument that
    // `validate_bounded_collection_cross_refs` just confirmed. The render
    // layer reads `bounded_collection_resolutions[bc.name]` and surfaces
    // a clear `InvalidConfig` if a needed key is absent.
    let mut bc_resolutions = std::collections::HashMap::new();
    for (label, bc) in &bounded_collections_for_xref {
        // Refused here, before the enum import below is resolved: resolving an
        // import is per-backend, and a backend that emits no bounded
        // collection has nothing to resolve it for.
        forge::codegen_matrix::check(forge::model::ForgeKind::BoundedCollection, language)
            .map_err(|error| {
                Located::new(forge::error::ForgeError::from(error), label, None, None)
            })?;
        let capacity = match &bc.capacity {
            forge::model::CapacitySource::CompileConst { value } => *value,
            forge::model::CapacitySource::DeployKey { .. } => continue,
        };
        let index_by_field_sce_type = bc.index_by.as_ref().and_then(|field| {
            let element_doc = element_type_candidates.get(&bc.element_type)?;
            extract_bounded_collection_index_field_sce_type(element_doc, field)
        });
        let mut index_by_imports = Vec::new();
        if let Some(forge::model::SceType::Enum(reference)) = &index_by_field_sce_type {
            if let Some((imports, base_dir)) = element_import_sources.get(&bc.element_type) {
                let declarations: Vec<_> = imports
                    .iter()
                    .filter(|import| import.alias == reference.alias)
                    .cloned()
                    .collect();
                index_by_imports =
                    forge::generator::resolve_imports(&declarations, &language, options)
                        .map_err(|error| Located::new(error, &bc.element_type, None, None))?;
                validate_and_enrich_imports(
                    &mut index_by_imports,
                    &declarations,
                    base_dir,
                    &language,
                    options,
                    &bc.element_type,
                )?;
            }
        }
        // The element is held by the type its document is generated as: a codec Swift writes
        // (through the codecs its lists hold), and no other document.
        let element_swift_unlowered = match element_type_candidates.get(&bc.element_type) {
            _ if language != generator::Language::Swift => None,
            Some(forge::model::ForgeDocument::Codec(codec)) => element_import_sources
                .get(&bc.element_type)
                .and_then(|(imports, base_dir)| {
                    forge::static_imports::swift_codec_through_imports(codec, imports, base_dir)
                        .map(|construct| forge::generator::swift_codec_refusal(codec, &construct))
                }),
            Some(_) => Some(format!(
                "its element '{}' is not a codec, the one document Swift holds a collection's \
                 element by",
                bc.element_type
            )),
            None => None,
        };
        bc_resolutions.insert(
            bc.name.clone(),
            BoundedCollectionResolution {
                capacity,
                index_by_field_sce_type,
                index_by_imports,
                element_swift_unlowered,
                element_cpp_printed: element_type_cpp_printed
                    .contains(&filters::to_snake_case(bc.element_type.clone())),
                element_kotlin_printed: element_type_kotlin_printed
                    .contains(&filters::to_snake_case(bc.element_type.clone())),
                element_go_printed: element_type_go_printed
                    .contains(&filters::to_snake_case(bc.element_type.clone())),
            },
        );
        // The resolution is read from the element's document.
        if let Some(element) = facts.document_named(&bc.element_type) {
            facts.read_for_name(&bc.name, &element);
        }
    }
    // Thread the orchestrator-resolved listener-link set into
    // the per-doc ForgeCompileOptions so each `render_link_*` template
    // can synthesize the Sibling half + the post-render self-check
    // fires on the right links. The deploy-aware path always carries
    // an explicit-empty `Some(empty)` so downstream consumers can
    // distinguish "no listeners declared" from "deploy-unaware
    // compile" (the latter must not synthesize siblings — silent-skip).
    let listener_links_override: Option<std::collections::BTreeSet<String>> =
        deploy.map(|_| listener_links.clone());
    // SCE Protocol-Synthesis RFC §synth-5-P: every queue in the set resolves
    // against the machine the set is generated for, so what the deploy says of
    // the target's atomics reaches a document-set compile the way it reaches
    // `compile_forge_with_deploy`.
    let mut queue_resolutions_override = match (deploy, options.target_machine.as_deref()) {
        (Some(cfg), Some(machine)) if !queues_for_xref.is_empty() => {
            let mut resolved = std::collections::HashMap::new();
            for (label, queue) in &queues_for_xref {
                resolved.insert(
                    queue.name.clone(),
                    resolve_queue_deploy_limits(queue, cfg, machine, label)?,
                );
            }
            Some(resolved)
        }
        _ => None,
    };
    // A queue holds its element by the type its document is generated as: a codec Swift writes
    // (through the codecs its lists hold), and no other document. Only this compile has the element
    // document in hand, so the refusal is read here and carried to the renderer, with or without a
    // deploy.
    if language == generator::Language::Swift {
        for (_label, queue) in &queues_for_xref {
            // The refusal is read from the element's document.
            if let Some(element) = facts.document_named(&queue.element_type) {
                facts.read_for_name(&queue.name, &element);
            }
            let refusal = match element_type_candidates.get(&queue.element_type) {
                Some(forge::model::ForgeDocument::Codec(codec)) => element_import_sources
                    .get(&queue.element_type)
                    .and_then(|(imports, base_dir)| {
                        forge::static_imports::swift_codec_through_imports(codec, imports, base_dir)
                            .map(|construct| {
                                forge::generator::swift_codec_refusal(codec, &construct)
                            })
                    }),
                Some(_) => Some(format!(
                    "its element '{}' is not a codec, the one document Swift holds a queue's \
                     element by",
                    queue.element_type
                )),
                None => None,
            };
            if let Some(why) = refusal {
                queue_resolutions_override
                    .get_or_insert_with(Default::default)
                    .entry(queue.name.clone())
                    .or_default()
                    .element_swift_unlowered = Some(why);
            }
        }
    }
    // ADR 0062: every broadcast log in the set resolves here, where its element
    // document is in hand (the largest encoded size is read from it) and, with a
    // deploy and the machine the set is generated for, where a deploy-key
    // retention can be read. The element size is resolved for every set; the
    // retention only from a literal or that deploy.
    let broadcast_log_resolutions_override = if broadcast_logs_for_xref.is_empty() {
        None
    } else {
        Some(resolve_broadcast_logs(
            &broadcast_logs_for_xref,
            &broadcast_log_elements,
            deploy,
            options.target_machine.as_deref(),
        )?)
    };
    // A log's resolution is read from its element's document.
    for (_label, log) in &broadcast_logs_for_xref {
        if let Some(element) = facts.document_named(&log.element_type) {
            facts.read_for_name(&log.name, &element);
        }
    }
    // What only the set holds goes to each forge member as the view its own
    // closure reaches (`output_reads::SetFacts::options_for`): a family the set
    // resolved nothing of leaves what the caller gave as it was.
    facts.queue_resolutions = queue_resolutions_override;
    facts.broadcast_log_resolutions = broadcast_log_resolutions_override;
    facts.bounded_collection_resolutions = (!bc_resolutions.is_empty()).then_some(bc_resolutions);
    facts.listener_links = listener_links_override;
    facts.element_type_cpp_printed =
        (!element_type_cpp_printed.is_empty()).then_some(element_type_cpp_printed);
    facts.element_type_swift_printed =
        (!element_type_swift_printed.is_empty()).then_some(element_type_swift_printed);
    facts.element_type_python_printed =
        (!element_type_python_printed.is_empty()).then_some(element_type_python_printed);
    facts.element_type_c11_printed =
        (!element_type_c11_printed.is_empty()).then_some(element_type_c11_printed);
    facts.element_type_go_printed =
        (!element_type_go_printed.is_empty()).then_some(element_type_go_printed);
    facts.element_type_owned_mirrors =
        (!element_type_owned_mirrors.is_empty()).then_some(element_type_owned_mirrors);

    // Pass 3: codegen. Forge docs route through `compile_forge_with_imports`
    // (which re-parses + runs forge-internal cross-resolution + emits);
    // SCXML docs route through `compile_scxml_lang_typed` (which re-parses
    // + emits). The orchestrator's unique contribution is the registry +
    // validator pass above — codegen itself remains the existing pipeline
    // so single-file callers and the orchestrator share emit paths.
    let mut outputs = ProducedArtifacts::default();

    // Generated from the text pass 1 read and validated — the same bytes,
    // not a second read of a file that may have changed in between. Each is
    // compiled under the view of the set's facts its own closure reaches and
    // binds its own digest, and its output names the members it read.
    let written = forge::type_param::Arguments::default();
    for (forge_path, positions) in &sources.docs {
        let path_text = forge_path.to_string_lossy();
        let path_str: &str = &path_text;
        let basename = forge_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path_str);
        let label = DocumentLabel::for_input_path(path_str);
        let base_dir = forge_path.parent().unwrap_or_else(|| Path::new("."));
        let seeds = output_reads::unit_seeds(forge_path, &written);
        let mut read = std::collections::BTreeSet::new();
        let unit_options = facts.options_for(options, &seeds, &mut read);
        let out = compile_forge_with_imports(
            &positions.expanded,
            label,
            language,
            base_dir,
            &unit_options,
        )?;
        let generated_from = output_reads::generated_from(seeds, read, &options.include_dirs);
        outputs.add(basename, path_str, out, generated_from)?;
    }
    // docs/adr/0166, D6: each instance a document of the set imports, once,
    // generated as its generic given the arguments that make it, as a root is
    // given the command line's, under its unit's name, and generated from what
    // `generate` names for it: its generic and the documents its arguments
    // name.
    for instance in &options.set_instances {
        let generic_text = instance.generic.to_string_lossy();
        let generic: &str = &generic_text;
        let loaded = load_forge_source(&instance.generic, &options.include_dirs)?;
        let base_dir = instance.generic.parent().unwrap_or_else(|| Path::new("."));
        let seeds = output_reads::unit_seeds(&instance.generic, &instance.arguments);
        let mut read = std::collections::BTreeSet::new();
        let unit_options = facts.options_for(options, &seeds, &mut read);
        let out = {
            let _arguments = forge::type_param::scope(&instance.arguments);
            compile_forge_with_imports(
                loaded.text(),
                DocumentLabel::for_input_path(generic),
                language,
                base_dir,
                &unit_options,
            )
            .map_err(|error| loaded.positions.authored(error))?
        };
        let generated_from = output_reads::generated_from(seeds, read, &options.include_dirs);
        outputs.add(generic, generic, out, generated_from)?;
    }

    // SCE Protocol-Synthesis RFC §5.2 — codegen-entry checks
    // that depend on `deploy.yaml`. (i) Non-MCU backend reject of
    // `platform.c11_section_attribute` fires before any
    // SCXML codegen because the section attribute itself has no axis
    // outside C11; the early exit keeps templates from emitting
    // half-applied directives. (ii) `platform.driver_root` override
    // is resolved per-machine and threaded into
    // [`compile_scxml_lang_typed_with_section`] so each statechart
    // resolves `<sce:driver>` against the deploy-specified root.
    // (iii) `c11_section_attribute.class` is captured here and
    // routed through the same entry so the C11 backend's `SCE_SM_FN`
    // macro expands to `__attribute__((section("<class>")))` and every
    // statechart function definition carries the prefix. The first
    // machine carrying either override wins per-orchestrator-run; the
    // single-machine common case (one `deploy.yaml`, one `c11_*` backend
    // target) is the only committed shape.
    let mut deploy_driver_root: Option<std::path::PathBuf> = None;
    let mut deploy_section_class: Option<String> = None;
    if let Some(deploy_cfg) = deploy {
        for device in deploy_cfg.topology.values() {
            for machine in device.machines.values() {
                if let Some(platform) = machine.platform.as_ref() {
                    if let Some(section) = platform.c11_section_attribute.as_ref() {
                        forge::codegen_matrix::check_c11_section_attribute(
                            true,
                            section.class.as_deref(),
                            language,
                        )
                        .map_err(|e| Located::new(e.into(), deploy_cfg.label(), None, None))?;
                        if deploy_section_class.is_none() {
                            deploy_section_class.clone_from(&section.class);
                        }
                    }
                    if let Some(root) = platform.driver_root.as_deref() {
                        if deploy_driver_root.is_none() {
                            deploy_driver_root = Some(std::path::PathBuf::from(root));
                        }
                    }
                }
            }
        }
    }

    for (scxml_path, selection) in scxml_files.iter().zip(&selections) {
        let path_str = scxml_path.to_str().unwrap_or("");
        // How the machine's deployment and its transport read the document of
        // another machine of the deployment: as the set reads its own, and a
        // statechart of the set as the set compiled it above, in the variant
        // pass 2 read, not parsed again. Every document read so is recorded
        // for this statechart's output, which names it (ADR 0094 section 4).
        let peer_reads = output_reads::DocumentReads::default();
        let peer_reading = DocumentReading {
            include_dirs: &options.include_dirs,
            features: options.features.as_deref(),
            held: &scxml_models,
            reads: Some(&peer_reads),
        };
        let seeds = output_reads::unit_seeds(scxml_path, &written);
        // The digest of the document's own closure, which `generate` binds for
        // it, is the one its machine, each child it carries and each kind
        // declared inside them bind: all are built from the document before a
        // deployment mutates it.
        let statechart_options = ForgeCompileOptions {
            source_hash: options.unit_digest(&seeds).map(str::to_string),
            ..options.clone()
        };
        let basename = scxml_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path_str);
        // Deploy orchestration injects no extra enum derives; the
        // statechart State/Event derive extras are a downstream
        // library-consumer concern (see `compile_scxml_with_derives`).
        //
        // §scxml-6.2.5 + §scxml-6.4.1: the host declarations DO travel,
        // and this line is where they used to stop. `Default::default()`
        // here meant a document set could not be told what its host
        // serves — every `<send type>` naming a host processor stayed the
        // §scxml-6.2 refusal, however the caller was invoked. The single-
        // document route had carried the declaration since the surface
        // existed, so the two commands read the same document through
        // different eyes, and `check`'s document-set route hid it by
        // refusing the flag rather than by lacking the capability.
        let codegen_options = generator::StatechartCodegenOptions {
            host_processor_types: options.host_processor_types.clone(),
            host_invoker_types: options.host_invoker_types.clone(),
            ..Default::default()
        };
        // The output of one statechart is its machine and the machine of
        // every child it carries, each with what its declarations ask beside
        // it: a child's file colliding with another document's is refused by
        // `outputs.add` below, as two documents' files are.
        let out = compile_scxml_lang_typed_mutated(
            path_str,
            template_dir,
            language,
            &StatechartRun {
                driver_root: deploy_driver_root.as_deref(),
                section_class: deploy_section_class.as_deref(),
                options: &codegen_options,
                // The variant pass 2 read and validated, as the set selects it.
                features: selection.as_deref(),
                // The set's own options reach each statechart and every child
                // it carries, as they reach each forge document of the set and
                // as `generate` gives its one document its own: the Go module
                // path a machine imports the packages it calls by
                // (`--go-module-prefix`), and what a kind declared inside a
                // machine is compiled with. Given none, a set of statecharts
                // calling an imported algorithm was refused for want of a
                // prefix its caller had named.
                forge: Some(&statechart_options),
                // What a declared table or function carries, the document's
                // and each child's. Without a digest neither can be generated,
                // and a document declaring either, or carrying a child that
                // does, is refused here.
                digest: match statechart_options.source_hash.as_deref() {
                    Some(source_hex) => RunDigest::Of(source_hex),
                    None => RunDigest::Unavailable(
                        "compile_scxml_with_imports, given no ForgeCompileOptions::source_hash,",
                    ),
                },
            },
            // SCE_MESH.md section 7.2, step 3: the deployment's mutations of the
            // model, before its machine is rendered, by the function
            // `generate --deploy` applies them with and after the same steps.
            |model| match placement.filter(|deployment| deployment.places(scxml_path, &model.name))
            {
                Some(deployment) => apply_deploy_model_mutations(
                    model,
                    Path::new(deployment.file),
                    None,
                    &peer_reading,
                )
                .map(|_facts| ())
                .map_err(|refused| set_machine_refusal(refused.source, deployment.file, path_str)),
                None => Ok(()),
            },
            // Steps 4 to 7: the machine's transport, made from the model its
            // machine was rendered from and written beside it, as
            // `generate --deploy` writes it. Its files join the statechart's
            // output, so a file of it another document of the set would write
            // too is refused by `outputs.add` below, naming both.
            |model, output| {
                let Some(deployment) =
                    placement.filter(|deployment| deployment.places(scxml_path, &model.name))
                else {
                    return Ok(());
                };
                let transport = compile_mesh_transport(
                    model,
                    Path::new(deployment.file),
                    language,
                    &peer_reading,
                )
                .map_err(|refused| set_machine_refusal(refused, deployment.file, path_str))?;
                notices.extend(transport.notices());
                reads.extend(transport.output.deps.iter().cloned());
                output.files.extend(transport.output.files);
                output.deps.extend(transport.output.deps);
                output.requires.extend(transport.output.requires);
                if let Some(server) = deployment.server {
                    let machine = deployment.config.machine_key_for(&model.name);
                    if server.serves(&machine) {
                        let stem = scxml_path
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .unwrap_or(&model.name);
                        let part = mesh::server_program::MachinePart::of(
                            server.name(),
                            &machine,
                            stem,
                            model,
                        )
                        .map_err(|refused| {
                            set_machine_refusal(refused.into(), deployment.file, path_str)
                        })?;
                        served.push(part);
                    }
                }
                Ok(())
            },
        )?;
        let generated_from =
            output_reads::generated_from(seeds, peer_reads.documents(), &options.include_dirs);
        outputs.add(basename, path_str, out, generated_from)?;
    }

    // SCE_MESH.md section 7.2, step 7, the half that needs every model at once:
    // an event a machine of the set sends to another that takes it in no
    // transition (`validate_mesh_event_coverage`). A warning, as the check
    // is one: a receiver may take the event where this reading does not see.
    // Read off the documents of the machines as their authors wrote them, by
    // the name the deployment gives each machine, which is the name a
    // `<send target>` names it by; a member the set only reached is no
    // machine.
    if let Some(deployment) = placement {
        let machines: Vec<(String, &SCXMLModel)> = scxml_models
            .iter()
            .filter(|(path, model)| deployment.places(path, &model.name))
            .map(|(_, model)| (deployment.config.machine_key_for(&model.name), model))
            .collect();
        let named: Vec<(&str, &SCXMLModel)> = machines
            .iter()
            .map(|(name, model)| (name.as_str(), *model))
            .collect();
        let uncovered = validate_mesh_event_coverage(&named, Path::new(deployment.file))
            .map_err(|refused| deploy_refusal(deployment.config, refused))?;
        notices.extend(
            uncovered
                .iter()
                .map(|warning| format!("Warning: {warning}")),
        );
    }

    // ── Per-machine concurrency artifacts (§synth-5-N) ──
    //
    // SCE Protocol-Synthesis RFC §synth-5-N. Iterate
    // `deploy.machines` and emit per-machine AP `LinkBus` + MCU
    // round-robin scheduler artifacts alongside the per-doc outputs
    // above. The emit fires only on Rust + C11 and
    // silent-skips on the deploy-unaware path (single-file CLI).
    //
    // Uses [`find_template_base`] rather than the per-language
    // `template_dir` parameter — the latter is the SCXML-side root
    // (`<base>/<lang>` for some backends), while the per-machine
    // emitters resolve `forge/rust` and `forge/c` directly under the
    // shared template root (matching the existing
    // `compile_forge_with_imports` helper-discovery pattern at lib.rs:1338).
    if let Some(deploy_cfg) = deploy {
        let template_base = locate_template_base().map_err(|missing| {
            let first = scxml_files.iter().chain(forge_files).next();
            Located::in_file(
                forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                first.map_or_else(String::new, |path| path.display().to_string()),
            )
        })?;
        for device in deploy_cfg.topology.values() {
            for (machine_name, machine) in device.machines.iter() {
                let link_names: Vec<String> = machine
                    .links
                    .keys()
                    .cloned()
                    .collect::<std::collections::BTreeSet<String>>()
                    .into_iter()
                    .collect();
                let tick_period_us = machine.scheduler.as_ref().and_then(|s| s.tick_period_us);
                let per_link_budget_us = machine
                    .scheduler
                    .as_ref()
                    .and_then(|s| s.per_link_budget_us);
                let mut files = forge::generator::render_machine_concurrency_artifacts(
                    &template_base,
                    language,
                    machine_name,
                    &link_names,
                    tick_period_us,
                    per_link_budget_us,
                )
                .map_err(|e| Located::new(e, deploy_cfg.label(), None, None))?;
                // §synth-5-Q: the session runtime is the host runtime's
                // configuration, emitted whether or not the machine has links.
                files.extend(
                    forge::generator::render_machine_session_runtime_artifacts(
                        &template_base,
                        language,
                        machine_name,
                        machine
                            .scheduler
                            .as_ref()
                            .and_then(|s| s.session_runtime_profile()),
                    )
                    .map_err(|e| Located::new(e, deploy_cfg.label(), None, None))?,
                );
                // §synth-5-R: the queries a machine serves, from its own deploy
                // block and independent of its links and scheduler.
                let queryable_legs =
                    mesh::queryable::resolve_queryables(machine_name, &machine.queryables)
                        .map_err(|e| deploy_refusal(deploy_cfg, mesh::error::MeshError::from(e)))?;
                files.extend(
                    forge::queryables::render_machine_queryables_artifacts(
                        &template_base,
                        language,
                        machine_name,
                        &queryable_legs,
                    )
                    .map_err(|e| Located::new(e, deploy_cfg.label(), None, None))?,
                );
                if !files.is_empty() {
                    // Per-machine scheduler artifacts are
                    // synthesised from `deploy.yaml`, not the SCXML
                    // preprocessor pipeline — they have no
                    // filesystem-anchored fragment deps to forward.
                    // Read from the deployment alone, which every output
                    // of the run is generated under, they are generated
                    // for the machine they describe: from its statechart
                    // when the set holds it, and otherwise from the set.
                    // The machine's document stands beside the file the
                    // deployment was read from, as its mutations and its
                    // transport resolve it.
                    let deploy_dir =
                        Path::new(placement.map_or(deploy_cfg.label(), |placed| placed.file))
                            .parent()
                            .unwrap_or_else(|| Path::new(""));
                    let generated_from = machine
                        .document(deploy_dir)
                        .and_then(|document| held_statechart(&scxml_models, &document))
                        .map_or_else(
                            || {
                                scxml_files
                                    .iter()
                                    .chain(forge_files)
                                    .map(|document| document.to_path_buf())
                                    .collect()
                            },
                            |(document, _)| vec![document.clone()],
                        );
                    outputs.add(
                        machine_name,
                        deploy_cfg.label(),
                        generator::GeneratedOutput {
                            files,
                            ..Default::default()
                        },
                        generated_from,
                    )?;
                }
            }
        }
    }

    // docs/adr/0238, D1: the composition root of the server the set is
    // generated for, last, since it names every file the others write.
    if let Some((deployment, server)) =
        placement.and_then(|deployment| Some((deployment, deployment.server?)))
    {
        let refused = |err: mesh::error::MeshError| {
            set_machine_refusal(err, deployment.file, deployment.file)
        };
        let template_base = locate_template_base().map_err(|missing| {
            Located::in_file(
                forge::error::ForgeError::from(forge::error::GenerateError::from(missing)),
                deployment.file.to_string(),
            )
        })?;
        let files: Vec<&str> = outputs
            .outputs
            .iter()
            .flat_map(|produced| produced.output.files.iter())
            .map(|(name, _)| name.as_str())
            .collect();
        let root = server
            .generate(&served, &files, deployment.file, &template_base)
            .map_err(refused)?;
        let documents = scxml_files
            .iter()
            .chain(forge_files)
            .map(|document| document.to_path_buf())
            .collect();
        outputs.add(server.name(), deployment.file, root, documents)?;
    }

    // docs/adr/0213, step 8d: the set is one C unit, held to one file-scope
    // name per identifier before any of its files is written.
    outputs.refuse_c_identifier_collisions(language)?;
    reads.sort();
    reads.dedup();
    Ok(CompiledSet {
        outputs: outputs.into_outputs(),
        notices,
        reads,
    })
}

/// The one namespace the documents of a build set share.
///
/// Each document's name is claimed once, with the path it came from, so
/// a second claim can name both documents: the record at the later
/// input, the earlier one as a `related` site. Kinds do not partition
/// it — a cross-document reference resolves by name alone, and every
/// generated symbol derives from the name.
#[derive(Default)]
struct DocumentNamespace {
    claimed: std::collections::HashMap<String, String>,
}

impl DocumentNamespace {
    fn claim(&mut self, name: &str, path: &str) -> Result<(), CompileError> {
        match self.claimed.get(name) {
            Some(first) => Err(forge::error::Located::new(
                forge::error::ManifestError::DuplicateDocumentName {
                    name: name.to_string(),
                    first: first.clone(),
                }
                .into(),
                path,
                None,
                None,
            )
            .related_to(first_declared_at(first))),
            None => {
                self.claimed.insert(name.to_string(), path.to_string());
                Ok(())
            }
        }
    }
}

/// Every artifact one build set writes, refusing a second writer of a
/// path.
///
/// Checked as each output arrives rather than inferred from names:
/// distinct names do not rule a collision out (each kind derives file
/// names by its own rule: statechart `machine` and forge `machine_sm`
/// both write `machine_sm.rs`), and whatever the cause, the output
/// directory would keep only the last document's file.
#[derive(Default)]
struct ProducedArtifacts {
    pub outputs: Vec<SetOutput>,
    writers: std::collections::HashMap<String, String>,
}

impl ProducedArtifacts {
    pub fn add(
        &mut self,
        basename: &str,
        source: &str,
        output: generator::GeneratedOutput,
        generated_from: Vec<PathBuf>,
    ) -> Result<(), CompileError> {
        for (file_name, _) in &output.files {
            if let Some(first) = self.writers.get(file_name) {
                return Err(forge::error::Located::new(
                    forge::error::ManifestError::ArtifactPathCollision {
                        artifact: file_name.clone(),
                        first: first.clone(),
                    }
                    .into(),
                    source,
                    None,
                    None,
                )
                .related_to(first_declared_at(first)));
            }
        }
        for (file_name, _) in &output.files {
            self.writers.insert(file_name.clone(), source.to_string());
        }
        self.outputs.push(SetOutput {
            label: basename.to_string(),
            output,
            generated_from,
        });
        Ok(())
    }

    /// Refuse a C11 set two of whose documents write one file-scope
    /// identifier, read off the files the set holds
    /// ([`c_unit_names::refuse_collisions`]); each file is its writer's.
    fn refuse_c_identifier_collisions(
        &self,
        language: generator::Language,
    ) -> Result<(), CompileError> {
        let files: Vec<c_unit_names::UnitFile<'_>> = self
            .outputs
            .iter()
            .flat_map(|set_output| set_output.output.files.iter())
            .map(|(path, text)| c_unit_names::UnitFile {
                document: self.writers.get(path).map_or("", String::as_str),
                path,
                text,
            })
            .collect();
        c_unit_names::refuse_collisions(language, &files)
    }

    fn into_outputs(self) -> Vec<SetOutput> {
        self.outputs
    }
}

/// The earlier document of a set-level conflict, as a `related` site.
fn first_declared_at(path: &str) -> forge::error::RelatedSite {
    forge::error::RelatedSite {
        role: forge::error::RelatedRole::ConflictingUse,
        location: forge::error::SourceLocation {
            file: path.to_string(),
            line: None,
            col: None,
        },
        actual: None,
    }
}

/// Wire-format name for a [`generator::Language`].
///
/// Re-exported from the codegen matrix rather than restated here. The
/// local copy this replaced justified itself as "accessible from
/// `lib.rs` without crossing the matrix module boundary", but two
/// tables spelling the same six backends are free to disagree, and only
/// the arms a test happens to reach would notice.
use forge::codegen_matrix::language_wire_name;

/// Whether the Rust tree's `Inline` holds the codec `cm` and every codec it
/// holds, read through the same file-graph resolver as
/// [`codec_is_borrowed_recursive`] (`CodecModel::inline_holds_with`). A body
/// whose import does not resolve is answered as one `Inline` does not hold,
/// so no item that would name it there is written.
fn codec_inline_holds_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    cm.inline_holds_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_inline_holds_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    })
}

/// Whether the eager form at the default profile holds `cm` and every codec it
/// holds (`CodecModel::lent_holds_with`, docs/adr/0077 §7), read through the
/// same file-graph resolver as [`codec_inline_holds_recursive`].
fn codec_lent_holds_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    cm.lent_holds_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_lent_holds_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    })
}

/// Whether the decode of `cm` can answer `CAPACITY_EXCEEDED` in a tree that
/// holds the deployment's capacities (docs/adr/0077 §7): the deployment gives
/// `cm` or a codec it holds, read through the same file-graph resolver as
/// [`codec_inline_holds_recursive`], a capacity. An import that is no codec,
/// or one already on the walk, adds nothing (`with_resolved_import_codec`
/// answers `None`); a codec import that does not resolve fails its own
/// generation.
fn codec_may_exceed_capacity_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
    capacities: &forge::model::CodecCapacities,
) -> bool {
    capacities.contains_key(&cm.name)
        || imports.iter().any(|imp| {
            with_resolved_import_codec(&imp.alias, imports, base_dir, visited, |inner| {
                Some(codec_may_exceed_capacity_recursive(
                    inner.model,
                    inner.imports,
                    inner.base_dir,
                    inner.visited,
                    capacities,
                ))
            })
            .unwrap_or(false)
        })
}

/// Whether a codec's Rust view (`{Codec}View`, ADR 0049) carries a `<'a>`
/// lifetime: [`codec_is_borrowed_recursive`] plus any bounded list. Shares
/// `CodecModel::is_view_borrowed_with` with the codegen-time check
/// (`generator.rs::codec_self_view_borrowed`), so the two cannot diverge.
fn codec_view_is_borrowed_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    cm.is_view_borrowed_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_view_is_borrowed_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    })
}

/// Whether a read of a codec's Rust view reaches a `<sce:tlv-chain>`
/// (docs/adr/0195): `CodecModel::reaches_chain_with`, shared with the
/// codegen-time check (`generator.rs::codec_self_view_reaches_chain`), over the
/// file-graph resolver. An import that cannot be read, or that closes a cycle,
/// is taken to reach one, so a view whose read is not known to reach none keeps
/// its read with a hook.
fn codec_view_reaches_chain_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    cm.reaches_chain_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_view_reaches_chain_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(true)
    })
}

/// Whether a codec has a source interface (ADR 0058): the shapes
/// `forge::generator::rust_source::supported_with` covers, of the codec and of
/// every codec it holds. The same predicate the codec's own generation asks, so
/// a parent never names a source trait its child did not generate.
fn codec_has_source_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    forge::generator::supported_source_with(cm, |alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_has_source_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    })
}

/// The inputs among `said`, inputs `cm` says in every value, that it says by
/// its own elements (docs/adr/0065 §6 R4a, R4b): the one field gated on the
/// input alone, or the group the input decides
/// ([`forge::codec_roles::InputSource::Gate`], [`forge::codec_roles::InputSource::Group`]),
/// read by the classification [`codec_says_inputs_by_extent`] reads, in the
/// order of `said`.
fn codec_says_inputs_by_its_own_elements(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    said: &[String],
) -> Vec<String> {
    let inputs = forge::codec_roles::classify_with(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited: &mut HashSet::new(),
        },
    )
    .inputs;
    said.iter()
        .filter(|input| {
            matches!(
                inputs.get(input.as_str()),
                Some(
                    forge::codec_roles::InputSource::Gate { .. }
                        | forge::codec_roles::InputSource::Group
                )
            )
        })
        .cloned()
        .collect()
}

/// docs/adr/0111, D1: each list field of `cm`, a codec imported by `imports`
/// from `base_dir`, with the document of the codec its entries are and whether
/// that codec's Rust value borrows the frame, which a link row that raises an
/// event for each entry of the list types the entry by. A list whose entry
/// cannot be read is left out, and the row that names it is refused for it.
fn codec_lists(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Vec<forge::generator::CodecList> {
    cm.fields
        .iter()
        .filter_map(|field| {
            let alias = field.repeat_body_alias.as_deref()?;
            // Whether the entry borrows is the one walk below it, so it goes on
            // under the resolver's cycle guard, which holds the entry's file
            // already, as `codec_is_borrowed_recursive` recurses.
            with_resolved_import_codec(alias, imports, base_dir, visited, |entry| {
                Some(forge::generator::CodecList {
                    field: field.id.clone(),
                    document_name: entry.model.name.clone(),
                    borrowed: codec_is_borrowed_recursive(
                        entry.model,
                        entry.imports,
                        entry.base_dir,
                        entry.visited,
                    ),
                })
            })
        })
        .collect()
}

/// docs/adr/0100 §5.3: for a codec with no variant whose last field is a list
/// that ends before a byte its element names no arm for, the list's id and the
/// bytes an element of it can begin with, read from the element `imports`
/// resolves from `base_dir`; `None` for any other codec, and where the element
/// does not resolve to a codec with a variant on a peek byte, which the codec's
/// own generation refuses.
fn codec_ends_unmatched(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Option<(String, forge::codec_constraints::ListFirst)> {
    if cm.variant.is_some() {
        return None;
    }
    let last = cm.fields.last().filter(|field| {
        matches!(
            field.bit_size,
            forge::model::BitSize::Repeat {
                count_ref: forge::model::CountRef::UntilUnmatched
            }
        )
    })?;
    let alias = last.repeat_body_alias.as_deref()?;
    with_resolved_import_codec(alias, imports, base_dir, visited, |entry| {
        let first = entry
            .model
            .variant
            .as_ref()
            .and_then(forge::codec_constraints::ListFirst::of)?;
        Some((last.id.clone(), first))
    })
}

/// docs/adr/0100 §1.2: the imports `model`, a codec imported by `imports` from
/// `base_dir`, holds beside them, for the backend of `language` that prints a
/// dispatch inside the tag: for each known arm whose body's tag is chosen by
/// bits inside the variant's own tag, the codec of the one arm of the body that
/// tag names, which the arm holds. Each is the body's own import of that codec,
/// its `src` read from the directory of the body's own `src` (so it resolves
/// from `base_dir` to the document the body reads, whether `base_dir` is
/// absolute or relative to where the generator runs) and its alias
/// `<arm's alias>.<document>`, which no import the author writes can spell;
/// one the codec already imports, by `import_ctx`'s document names, is not
/// imported twice. The encode plan finds each by its document
/// (`EncodePlan::arms`).
fn known_arm_imports(
    model: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    import_ctx: &[forge::generator::ImportContext],
    base_dir: &Path,
    language: generator::Language,
) -> Vec<forge::model::ForgeImport> {
    use forge::codec_constraints::{DispatchBits, TagPartition, UseSite};
    if !forge::generator::prints_identity_dispatch(language) {
        return Vec::new();
    }
    let (Some(partition), Some(variant)) = (TagPartition::of(model), &model.variant) else {
        return Vec::new();
    };
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut out: Vec<forge::model::ForgeImport> = Vec::new();
    for arm in &variant.arms {
        let Some(body_import) = imports.iter().find(|i| i.alias == arm.body_alias) else {
            continue;
        };
        let Some(dispatch) = body_import.embed_dispatch.as_ref() else {
            continue;
        };
        let Some((carrier, flag)) = dispatch.flag_source.split_once('.') else {
            continue;
        };
        let Some(flag) = model
            .fields
            .iter()
            .find(|f| f.id == carrier.trim())
            .and_then(|f| f.flags.iter().find(|d| d.name == flag.trim()))
        else {
            continue;
        };
        let site = UseSite::Arm { tag: arm.value };
        let Some(DispatchBits::Known { value }) =
            partition.dispatch_bits(&site, carrier.trim(), flag)
        else {
            continue;
        };
        let inner =
            with_resolved_import_codec(&arm.body_alias, imports, base_dir, &mut visited, |body| {
                let body_variant = body.model.variant.as_ref()?;
                let inner_alias = body_variant
                    .arms
                    .iter()
                    .find(|a| a.value == value)
                    .or(body_variant.default_arm.as_ref())?
                    .body_alias
                    .clone();
                let inner_import = body
                    .imports
                    .iter()
                    .find(|i| i.alias == inner_alias)?
                    .clone();
                let name = with_resolved_import_codec(
                    &inner_alias,
                    body.imports,
                    body.base_dir,
                    body.visited,
                    |inner| Some(inner.model.name.clone()),
                )?;
                Some((inner_import, name))
            });
        let Some((inner_import, name)) = inner else {
            continue;
        };
        let src = src_beside(&body_import.src, &inner_import.src);
        let path = forge::stdlib::resolve(base_dir, &src);
        let held = import_ctx.iter().any(|c| c.document_name == name)
            || out
                .iter()
                .any(|i| forge::stdlib::resolve(base_dir, &i.src) == path);
        if held {
            continue;
        }
        out.push(forge::model::ForgeImport {
            src,
            alias: format!("{}.{name}", arm.body_alias),
            line: arm.line,
            embed_dispatch: None,
            flag_binds: Vec::new(),
            ..inner_import
        });
    }
    out
}

/// docs/adr/0180, amendment of 2026-12-18: the codecs a chain of `model` that
/// writes its kept identities from fields of their own (`tail`) writes their
/// bodies by, imported beside the document's own imports, for the backend of
/// `language` that prints such a chain: for each identity the chain keeps in
/// every build that names no codec of its own for its body (`body`), the
/// codec of the arm of its entry codec's variant the identity's bits select
/// (`forge::generator::identity_arm`). Each is the entry codec's own import of
/// that codec, its `src` read from the directory of the entry codec's `src`
/// ([`src_beside`]) and its alias `<entry alias>.<document>`, which no import
/// the author writes can spell; one the codec already imports, by
/// `import_ctx`'s document names, or imports here for another identity is not
/// imported twice. The writer finds each by its document.
fn kept_arm_imports(
    model: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    import_ctx: &[forge::generator::ImportContext],
    base_dir: &Path,
    language: generator::Language,
) -> Vec<forge::model::ForgeImport> {
    if !forge::generator::prints_tail_chain(language) {
        return Vec::new();
    }
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut out: Vec<forge::model::ForgeImport> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for chain in &model.fields {
        let forge::model::BitSize::TlvChain {
            admission: Some(admission),
            entry_id: Some(identifier),
            ..
        } = &chain.bit_size
        else {
            continue;
        };
        if admission.tail.is_none() {
            continue;
        }
        let Some(entry_alias) = chain.tlv_chain_body_alias.as_deref() else {
            continue;
        };
        let Some(entry_import) = imports.iter().find(|i| i.alias == entry_alias) else {
            continue;
        };
        let arms =
            with_resolved_import_codec(entry_alias, imports, base_dir, &mut visited, |entry| {
                let spans = forge::generator::resolve_chain_admission(
                    identifier,
                    admission,
                    &entry.model.fields,
                )
                .ok()?;
                let variant = entry.model.variant.as_ref()?;
                let mut arms: Vec<(forge::model::ForgeImport, String)> = Vec::new();
                for known in admission
                    .known
                    .iter()
                    .filter(|k| k.keep.is_some() && k.feature.is_none() && k.body.is_none())
                {
                    let forge::generator::IdentityArm::Selected(tag) =
                        forge::generator::identity_arm(
                            &spans,
                            Some(variant),
                            &entry.model.fields,
                            spans.whole(known.id, known.mandatory),
                        )
                    else {
                        continue;
                    };
                    let arm_alias = match tag {
                        Some(tag) => variant
                            .arms
                            .iter()
                            .find(|arm| arm.value == tag)
                            .map(|arm| arm.body_alias.clone()),
                        None => variant
                            .default_arm
                            .as_ref()
                            .map(|arm| arm.body_alias.clone()),
                    };
                    let Some(arm_alias) = arm_alias else {
                        continue;
                    };
                    let Some(arm_import) = entry.imports.iter().find(|i| i.alias == arm_alias)
                    else {
                        continue;
                    };
                    let name = with_resolved_import_codec(
                        &arm_alias,
                        entry.imports,
                        entry.base_dir,
                        &mut *entry.visited,
                        |arm| Some(arm.model.name.clone()),
                    );
                    if let Some(name) = name {
                        arms.push((arm_import.clone(), name));
                    }
                }
                Some(arms)
            })
            .unwrap_or_default();
        for (arm_import, name) in arms {
            if import_ctx.iter().any(|c| c.document_name == name) || names.contains(&name) {
                continue;
            }
            out.push(forge::model::ForgeImport {
                src: src_beside(&entry_import.src, &arm_import.src),
                alias: format!("{entry_alias}.{name}"),
                embed_dispatch: None,
                flag_binds: Vec::new(),
                ..arm_import
            });
            names.push(name);
        }
    }
    out
}

/// The `src` that names, from the directory of a document that imports
/// `holder_src`, the document `holder_src`'s own import `src` names: a
/// standard document by its own name, and any other read from the directory
/// `holder_src` lies in. Composed from the two `src`, never from a resolved
/// path, so the result resolves from the importing document's directory as the
/// holder's import resolves from the holder's, whether that directory is
/// absolute or relative to where the generator runs: a relative directory
/// joined to a path already resolved from it named it twice.
fn src_beside(holder_src: &str, src: &str) -> String {
    if src.starts_with(forge::stdlib::SCHEME) {
        return src.to_string();
    }
    Path::new(holder_src)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(src)
        .to_string_lossy()
        .into_owned()
}

/// Owned→borrowed projection round: transitive `as_borrowed`-fallibility
/// of a codec — whether its `{Codec}Owned::as_borrowed` must return a
/// `Result` (`try_as_borrowed`). Enrichment-time twin of
/// `codec_is_borrowed_recursive`, sharing `CodecModel::is_as_borrowed_with`'s
/// structural predicate over the file-graph resolver so codegen-time
/// (`generator.rs::codec_self_as_borrowed_fallible`) and this walk cannot
/// diverge.
fn codec_as_borrowed_fallible_recursive(
    cm: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    // A single import alias's *contribution* to the parent's projection
    // fallibility. A non-borrowed body is deep-cloned wholesale by the
    // projection (never fails), so it contributes only when it is itself
    // borrowed AND its own projection is fallible.
    cm.is_as_borrowed_fallible_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            // Borrowed gate: a non-borrowed body has no `as_borrowed`
            // projection (it is cloned), so it can never contribute
            // fallibility regardless of its internal list fields. The gate
            // runs its own traversal, seeded with the file already being
            // visited so the fresh walk keeps the same cycle guard.
            let mut borrow_visited: HashSet<PathBuf> = HashSet::new();
            borrow_visited.insert(inner.visit_key.to_path_buf());
            let borrowed = codec_is_borrowed_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                &mut borrow_visited,
            );
            if !borrowed {
                return Some(false);
            }
            Some(codec_as_borrowed_fallible_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    })
}

/// Validate and enrich `<sce:import>` declarations in a single pass.
///
/// For each import, reads the file once and performs:
/// 1. Existence check (`src` file must exist relative to `base_dir`)
/// 2. Kind validation (declared kind must match actual `sce:kind` in file)
/// 3. API enrichment for stateless kinds (discover primary function name
///    and build language-specific qualified call for expression aliasing)
fn validate_and_enrich_imports(
    import_ctx: &mut [forge::generator::ImportContext],
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    language: &generator::Language,
    options: &crate::ForgeCompileOptions,
    importing_doc: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{ImportError, Located};

    // Each enum document this document imports, by the alias it imports it under:
    // what an enum slot of an algorithm it imports is named by here.
    let own_enums: Vec<(String, String)> = imports
        .iter()
        .filter(|i| i.kind == forge::model::ForgeKind::Enum)
        .filter_map(|i| {
            let identity = forge::static_imports::enum_identity(imports, base_dir, &i.alias)?;
            Some((i.alias.clone(), identity))
        })
        .collect();

    for (ctx, imp) in import_ctx.iter_mut().zip(imports.iter()) {
        let src_label = forge::stdlib::resolve(base_dir, &imp.src)
            .display()
            .to_string();

        // 1. Existence, and one read — the reading every import reader
        //    shares, reported here because this pass is the one that
        //    speaks for an import. A file that is not there, or does not
        //    read, is refused where every other reader of an import refuses
        //    it: at the `<sce:import>` that names it, in `importing_doc`,
        //    the one file of the two a consumer can open to fix it.
        let source = forge::import_source::ImportSource::read(base_dir, imp)
            .map_err(|e| Located::new(e.into(), importing_doc, imp.line, None))?;
        let content = &source.content;

        // 2. Kind validation
        let actual_kind = forge::parser::detect_kind(content)
            .map_err(|e| Located::new(e, &src_label, None, None))?
            .ok_or_else(|| {
                Located::new(
                    forge::error::ForgeError::Import(ImportError::NotForge {
                        src: imp.src.clone(),
                    }),
                    &src_label,
                    None,
                    None,
                )
            })?;

        if actual_kind != imp.kind {
            // The `sce:kind="..."` attribute that disagrees lives in
            // the importing document, not in the imported file — so
            // the diagnostic's location anchors at `importing_doc` on
            // the `<sce:import>` element's own line (recorded during
            // `parse_imports`). Pointing at `src_label` was a double
            // mislabel: wrong file *and* no line.
            return Err(Located::new(
                ImportError::KindMismatch {
                    src: imp.src.clone(),
                    declared: imp.kind.to_string(),
                    actual: actual_kind.to_string(),
                }
                .into(),
                importing_doc,
                imp.line,
                None,
            ));
        }

        // 3. API enrichment (reuse already-read content). We parse the
        //    imported document once and extract both:
        //      • the qualified function call for stateless kinds (existing
        //        behavior), and
        //      • type information (param/return types for stateless kinds,
        //        member field types for stateful kinds) used by the typed
        //        expression transpiler pipeline in `forge::type_ctx`.
        //
        //    From here the document is the one the import reads: the
        //    instance its arguments make where it passes any, named by that
        //    instance's identity (docs/adr/0166, D5 and D6), so two imports
        //    of one instance name one type and two instances of one generic
        //    two.
        let forge::import_source::Imported { source, parsed } =
            forge::import_source::imported(base_dir, imp).map_err(|failure| {
                failure.located(|e| Located::new(e.into(), importing_doc, imp.line, None))
            })?;
        // docs/adr/0166, D5 and D6: an import that passes a generic its
        // arguments has its instance read and judged above, named for its
        // unit, which the importer generated here calls by that name on
        // every lane.
        if let Some(parsed) = parsed {
            // A union this one imports is held to the rules that read its own
            // imports here, at the import, and refused in its own words
            // (docs/adr/0092, section 1.1). Its imports are written relative
            // to it.
            forge::union_check::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // So is an inductive document it imports (docs/adr/0164, D1 to
            // D3).
            forge::inductive::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // So is a document it imports that names a record that holds a
            // map or a set (docs/adr/0108, D13).
            forge::record_map::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // So is one that holds a JSON object of no schema, or a record that
            // does (docs/adr/0163, "Amendment (2026-12-25)", A1).
            forge::json_object_positions::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // So is an event schema it imports, whose record a runtime has to
            // read back (docs/adr/0087, "Amendment (2026-12-25)").
            forge::json_depth::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // A test template this one references is held, the same way, to
            // the rules its own imports decide (docs/SCE_TEST_PROFILE.md
            // §11.4).
            forge::test_template_check::check(
                &parsed,
                source.path.parent().unwrap_or(base_dir),
                &src_label,
            )?;
            // docs/adr/0169, D2 item 5: what a call of an imported algorithm
            // costs, and the length of each field of an imported record, read
            // from the document and the ones it imports, alike for every
            // backend: what the cost of the body that imports it is a term of.
            ctx.cost = forge::cost_term::document_cost(
                &parsed.document,
                &parsed.imports,
                source.path.parent().unwrap_or(base_dir),
            );
            let mut doc = parsed.document;
            // A codec this one imports is sized by the same deployment
            // (docs/adr/0077 §7), where the tree is one deployment's.
            if let forge::model::ForgeDocument::Codec(cm) = &mut doc {
                if language.tree_holds_capacities() {
                    cm.take_capacities(&options.codec_capacities)
                } else {
                    cm.check_capacities(&options.codec_capacities)
                }
                .map_err(|e| Located::new(e, importing_doc, imp.line, None))?;
            }
            // Identity SSOT: recompute the name-derived emission context
            // (`#include` / `use` / `import`, namespace, type/member type)
            // from the imported document's authoritative
            // `ForgeDocument::name()` rather than the provisional file stem
            // `resolve_single_import` keyed on. The two agree for every kind
            // whose model name == file stem; only an `algorithm` carrying a
            // `name=` attribute distinct from its file stem diverges, and
            // there the imported document emits its file / namespace / module
            // from `name()` (see `generate_forge`), so the stem-based
            // provisional values dangle. This recompute lands the cross-doc
            // reference on the symbols the imported document actually emits,
            // uniformly across all six backends (the per-kind C11-only patch
            // that previously corrected only the include is now subsumed —
            // see the cross-doc call SSOT below).
            {
                let id = forge::generator::forge_import_identity(
                    doc.name(),
                    language,
                    ctx.is_stateful,
                    options,
                );
                ctx.include_stmt = id.include_stmt;
                ctx.type_name = id.type_name;
                ctx.namespace = id.namespace;
                ctx.module = id.module;
                ctx.member_type = id.member_type;
                ctx.document_name = doc.name().to_string();
            }
            // docs/adr/0174, D2 and D3: a document whose unit the build names
            // by its path is of a kind the lane imports so, and the importer
            // holds the unit there to the document read here, by its digest.
            if let Some(path) = forge::extern_unit::path_of(&options.externs, doc.name()) {
                if let Some(refusal) =
                    forge::extern_unit::refused_on(doc.name(), doc.kind(), *language)
                {
                    return Err(Located::new(refusal.into(), importing_doc, imp.line, None));
                }
                let digest = forge::document_digest::of(&source.path, &options.include_dirs)
                    .map_err(|e| {
                        Located::new(
                            forge::document_digest::unreadable(&source.path, e),
                            &src_label,
                            None,
                            None,
                        )
                    })?;
                let guarded = forge::extern_unit::guarded(
                    &ctx.include_stmt,
                    &ctx.namespace,
                    *language,
                    doc.name(),
                    path,
                    digest,
                );
                ctx.include_stmt = guarded.include_stmt;
                ctx.extern_check = guarded.extern_check;
            }
            // The facts of a codec import that its own imports decide, each
            // read through the file graph under it. Non-codec imports leave
            // them unset.
            if let forge::model::ForgeDocument::Codec(cm) = &doc {
                let inner_base = source
                    .path
                    .parent()
                    .map_or_else(|| base_dir.to_path_buf(), |p| p.to_path_buf());
                // The import's largest frame, which is one size read three
                // ways (`forge::codec_size::Measure`) off one reading of the
                // documents under it: as the language bounds it (docs/adr/0065
                // §6 R9: what a parent that counts a body of it holds the count
                // to), as this node's encode writes it (what the codec that
                // holds it sizes its own frame by, and a transmit slot holds),
                // and as a decode here accepts it (what a receive slot holds:
                // each VLE at the nine bytes of its longest ZInt, each QUIC
                // integer at eight, docs/adr/0198). The two of this node count
                // a byte string and a list at the deployment's capacity where
                // the tree is one deployment's (docs/adr/0077 §7), in the
                // import, whose own were taken above, and in every codec under
                // it.
                let mut sized_visited: HashSet<PathBuf> = HashSet::new();
                sized_visited.insert(source.path.clone());
                let sized = sized_codec_held(
                    cm.clone(),
                    &parsed.imports,
                    &inner_base,
                    &mut sized_visited,
                    language
                        .tree_holds_capacities()
                        .then_some(&options.codec_capacities),
                );
                ctx.codec_largest_encoded_bytes =
                    Some(forge::codec_size::largest_encoded_bytes(&sized));
                ctx.codec_largest_written_bytes = Some(forge::codec_size::largest_frame_bytes(
                    &sized,
                    forge::codec_size::Measure::WRITTEN,
                ));
                ctx.codec_largest_received_bytes = Some(forge::codec_size::largest_frame_bytes(
                    &sized,
                    forge::codec_size::Measure::RECEIVED,
                ));
                // docs/adr/0072, amendment of 2026-12-15: the resolved tree a
                // parent that crosses the import reads its crossing from.
                ctx.codec_sized = Some(std::sync::Arc::new(sized));
                // Borrowed zero-copy codec round: capture whether the
                // imported codec's generated Rust struct carries a `<'a>`
                // lifetime (holds a `&'a [u8]` / `&'a str` view or embeds
                // a body codec that does). The parent codec uses this to
                // thread `<'a>` into its own struct/decode signature when
                // it embeds / repeats / variant-dispatches this import.
                let mut borrow_visited: HashSet<PathBuf> = HashSet::new();
                borrow_visited.insert(source.path.clone());
                ctx.codec_is_borrowed = codec_is_borrowed_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut borrow_visited,
                );
                // docs/adr/0077 §7: whether the tree's `Inline` holds the
                // import, which decides whether the parent's default profile
                // holds the parent on the heap-free tier.
                let mut inline_visited: HashSet<PathBuf> = HashSet::new();
                inline_visited.insert(source.path.clone());
                ctx.codec_inline_holds = codec_inline_holds_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut inline_visited,
                );
                // docs/adr/0077 §7: whether the eager form at the default
                // profile holds the import, which decides whether the parent
                // names its own eager form.
                let mut lent_visited: HashSet<PathBuf> = HashSet::new();
                lent_visited.insert(source.path.clone());
                ctx.codec_lent_holds =
                    codec_lent_holds_recursive(cm, &parsed.imports, &inner_base, &mut lent_visited);
                // docs/adr/0077 §7: whether the import's decode can answer a
                // capacity, in a tree that holds the deployment's.
                if language.tree_holds_capacities() {
                    let mut capacity_visited: HashSet<PathBuf> = HashSet::new();
                    capacity_visited.insert(source.path.clone());
                    ctx.codec_may_exceed_capacity = codec_may_exceed_capacity_recursive(
                        cm,
                        &parsed.imports,
                        &inner_base,
                        &mut capacity_visited,
                        &options.codec_capacities,
                    );
                }
                // ADR 0049: whether the import's view carries a lifetime,
                // which a bounded list gives it whatever its entries are.
                let mut view_visited: HashSet<PathBuf> = HashSet::new();
                view_visited.insert(source.path.clone());
                ctx.codec_view_is_borrowed = codec_view_is_borrowed_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut view_visited,
                );
                // docs/adr/0195: whether no read of the import's view reaches a
                // chain, so a parent that holds it reads it with `()`.
                let mut reach_visited: HashSet<PathBuf> = HashSet::new();
                reach_visited.insert(source.path.clone());
                ctx.codec_view_reaches_no_chain = !codec_view_reaches_chain_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut reach_visited,
                );
                // docs/adr/0100 §1.1, §1.2, docs/adr/0173 decision 5: whether
                // the backend refuses the import for a construct it does not
                // print, and with what sentence, so the document that imports
                // it is refused for it too. Read as the import is generated,
                // its own imports resolved, which carries the refusal of a
                // codec it holds at any depth.
                if !forge::generator::prints_every_codec_construct(*language) {
                    ctx.construct_refused =
                        codec_construct_refusal_file(&source.path, &[], options, *language)?
                            .flatten();
                }
                // docs/adr/0081 step 4: whether the C++ backend prints the
                // import from its plan, so a parent, a procedure or a
                // validator reads its elements through accessors, reads a
                // number its encode derives through the function of its
                // namespace that derives it, and makes a value of it by its
                // constructor; or refuses it, and for what, so the parent is
                // refused for it too. Read as the import is generated, its own
                // imports resolved, which carries a refusal of a codec it holds.
                if matches!(language, generator::Language::Cpp) {
                    let read = read_codec_file_as(
                        &source.path,
                        &[],
                        options,
                        generator::Language::Cpp,
                        |model, imports, _| {
                            (
                                forge::generator::cpp_codec_unlowered(&model, imports),
                                forge::generator::cpp_codec_printed_reads(&model, imports),
                            )
                        },
                    )?;
                    // What a reader knows of the codec is `None` exactly where
                    // some form of it is refused (`cpp_codec_printed_reads`).
                    let (unlowered, printed) = match read {
                        Some((unlowered, printed)) => (Some(unlowered), printed),
                        None => (None, None),
                    };
                    ctx.printed = printed;
                    ctx.cpp_unlowered = unlowered.and_then(|forms| forms.into_iter().next());
                }
                // docs/adr/0081 step 4: whether the Python backend prints the
                // import from its plan, so a parent writes a body of it
                // through its module's `encode_source`, or refuses it, and for
                // what, so the parent is refused for it too. Read as the
                // import is generated, its own imports resolved.
                if matches!(language, generator::Language::Python) {
                    let unlowered = python_codec_unlowered_file(&source.path, &[], options)?;
                    ctx.python_printed = unlowered.as_ref().is_some_and(Vec::is_empty);
                    ctx.python_unlowered = unlowered.and_then(|forms| forms.into_iter().next());
                }
                // docs/adr/0081 step 5: whether the Swift backend prints the
                // import from its plan, so a parent hands its encode no input
                // its value says and makes and reads it through its protocol.
                if matches!(language, generator::Language::Swift) {
                    ctx.swift_printed =
                        swift_codec_printed_file(&source.path, &[], options)?.unwrap_or(false);
                }
                // docs/adr/0081 step 4: whether the Kotlin backend prints the
                // import from its plan, so a printed parent writes a body of
                // it through its companion's `encodeSource`. Read as the import
                // is generated, its own imports resolved.
                if matches!(language, generator::Language::Kotlin) {
                    ctx.kotlin_printed =
                        kotlin_codec_printed_file(&source.path, &[], options)?.unwrap_or(false);
                }
                // docs/adr/0081 step 4: whether the Go backend prints the
                // import from its plan, so a parent, a procedure or a
                // validator reads its elements through methods, reads an
                // element its encode derives from what it measures, and makes
                // a value of it by its `Make{Codec}`. Read as the import is
                // generated, its own imports resolved.
                if matches!(language, generator::Language::Go) {
                    ctx.printed = read_codec_file_as(
                        &source.path,
                        &[],
                        options,
                        generator::Language::Go,
                        |model, imports, _| {
                            forge::generator::go_codec_printed_reads(&model, imports)
                        },
                    )?
                    .flatten();
                }
                // docs/adr/0081 step 4: whether the C11 backend prints the
                // import from its plan, so a printed parent presents a body of
                // it as its table and context and writes it through its
                // `encode_source`. Read as the import is generated, its own
                // imports resolved.
                if matches!(language, generator::Language::C11) {
                    ctx.c11_printed =
                        c11_codec_printed_file(&source.path, &[], options)?.unwrap_or(false);
                }
                // docs/adr/0111, amendment of 2026-12-08; docs/adr/0233, D9 step
                // 2: whether the import's header declares the decode that
                // borrows, which a C11 and a C++ codec declare.
                if matches!(
                    language,
                    generator::Language::C11 | generator::Language::Cpp
                ) {
                    ctx.decode_lends_bytes = cm.c11_lent_bytes().is_some();
                }
                // docs/adr/0180, D3: whether the import's Rust value states its
                // layout in this build, so a parent's table reads it by the
                // table of its type. Read as the import is generated, its own
                // imports resolved, which carries the answer of each codec it
                // holds; a build that states no layout of it reads nothing.
                if matches!(language, generator::Language::Rust)
                    && options
                        .inline_decode
                        .forms(&cm.name, &options.body_reads)
                        .with_cold_codecs(options.cold_codecs)
                        .layouts
                {
                    ctx.rust_laid_out = read_codec_file_as(
                        &source.path,
                        &[],
                        options,
                        generator::Language::Rust,
                        |model, imports, _| {
                            forge::generator::rust_codec_laid_out(&model, imports, options)
                        },
                    )?
                    .unwrap_or(false);
                }
                // ADR 0058: whether the import has a source interface, which
                // a parent that lists or embeds it is written through.
                let mut source_visited: HashSet<PathBuf> = HashSet::new();
                source_visited.insert(source.path.clone());
                ctx.codec_has_source = codec_has_source_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut source_visited,
                );
                let mut refuse_visited: HashSet<PathBuf> = HashSet::new();
                refuse_visited.insert(source.path.clone());
                ctx.codec_source_can_refuse = codec_source_can_refuse_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut refuse_visited,
                );
                // docs/adr/0102, amendment of 2026-12-22: whether a value of the
                // import may read to the end of its frame.
                let mut end_visited: HashSet<PathBuf> = HashSet::new();
                end_visited.insert(source.path.clone());
                ctx.codec_may_read_to_end = codec_may_read_to_end_recursive(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut end_visited,
                );
                // ADR 0065 §6 R4a: the inputs the import's value says, which
                // its encode takes no argument for.
                let mut inputs_visited: HashSet<PathBuf> = HashSet::new();
                inputs_visited.insert(source.path.clone());
                let (always, partly) = codec_says_inputs_by_extent(
                    cm,
                    &parsed.imports,
                    &inner_base,
                    &mut inputs_visited,
                );
                ctx.codec_says_inputs = always.iter().chain(&partly).cloned().collect();
                ctx.codec_partly_says_inputs = partly;
                // docs/adr/0180, D5: whether the import's parts carry a
                // lifetime, which its parent's parts hold them by. An arm's
                // parts are held in place, so the answer reads each arm's, as
                // the import is generated, its own imports resolved.
                // The amendment of 2026-12-13 of docs/adr/0180: the least value
                // of the import's parts, read in the same pass, which a parent's
                // own least value holds where it holds the import's parts.
                if matches!(language, generator::Language::Rust) {
                    let (lifetime, vacant) = read_codec_file_as(
                        &source.path,
                        &[],
                        options,
                        generator::Language::Rust,
                        |model, imports, _| {
                            (
                                forge::generator::source_parts_have_lifetime(&model, imports),
                                forge::generator::source_parts_vacant(&model, imports),
                            )
                        },
                    )?
                    .unwrap_or((false, None));
                    ctx.codec_parts_lifetime = lifetime;
                    ctx.codec_parts_vacant = vacant;
                }
                // Owned→borrowed projection round: capture this import's
                // *contribution* to a parent's `as_borrowed` fallibility —
                // true only when it is borrowed (else cloned wholesale,
                // never fails) AND its own projection is fallible (holds a
                // bounded list, or embeds a fallible body). The parent
                // reads this to decide whether to call `_b.as_borrowed()`
                // or `_b.try_as_borrowed()?` on a field of this type, and
                // whether its own projection must return `Result`.
                ctx.codec_as_borrowed_fallible = ctx.codec_is_borrowed && {
                    let mut fallible_visited: HashSet<PathBuf> = HashSet::new();
                    fallible_visited.insert(source.path.clone());
                    codec_as_borrowed_fallible_recursive(
                        cm,
                        &parsed.imports,
                        &inner_base,
                        &mut fallible_visited,
                    )
                };
                // Flag inversion: capture the imported leaf
                // codec's declared `<sce:flag-inputs>` so the parent-
                // local cross-doc validator can confirm every input is
                // bound exactly once via the parent's authored
                // `<sce:flag-bind>` directives. Empty when the leaf
                // declares no flag-inputs.
                ctx.codec_flag_inputs = cm.flag_inputs.clone();
                // RFC §synth-5-B peek-byte: capture the
                // imported body codec's FIRST `<sce:flags>`-bearing
                // field at byte_offset=0 so the parent variant's
                // peek-byte cross-codec validator can confirm the
                // arm body's own header flag layout matches the
                // peek-byte's declaration. Only the first wire-zero
                // flag-bearing field qualifies — that's the byte the
                // peek would have observed.
                ctx.codec_first_flags = cm
                    .fields
                    .iter()
                    .find(|f| !f.flags.is_empty() && f.byte_offset == 0)
                    .map(|f| (f.id.clone(), f.flags.clone()));
                // A parent's `<sce:tlv-chain entry-id="…">` names a flag or
                // a field of this codec; the parent cannot judge the name
                // without the fields it is a name of.
                ctx.codec_fields = cm.fields.clone();
                // ADR 0065 §6 R6: with the fields, what tells whether the
                // entry a gate on a chain of this codec names is bare.
                ctx.codec_variant = cm.variant.clone();
                let mut arms_visited: HashSet<PathBuf> = HashSet::new();
                arms_visited.insert(source.path.clone());
                ctx.codec_empty_arms =
                    codec_empty_arms(cm, &parsed.imports, &inner_base, &mut arms_visited);
                // docs/adr/0100 §1.2: the document of each arm's body, which an
                // arm of the importer whose tag names that arm holds.
                ctx.codec_arm_documents =
                    codec_arm_documents(cm, &parsed.imports, &inner_base, &mut arms_visited);
                // docs/adr/0111, D1: the codec of each list's entries, which a
                // link row that raises an event for each entry types it by.
                ctx.codec_lists = codec_lists(cm, &parsed.imports, &inner_base, &mut arms_visited);
                // docs/adr/0100 §5.3: where the codec ends in a list that ends
                // before a byte its element names no arm for, what follows the
                // import follows the list, so the importer judges it against the
                // bytes an element can begin with, read from the element here.
                ctx.codec_ends_unmatched =
                    codec_ends_unmatched(cm, &parsed.imports, &inner_base, &mut arms_visited);
                // docs/adr/0111, amendment of 2026-12-07: the codec itself, whose
                // header a link that frames a stream by it reads its length from.
                ctx.codec_model = Some(std::sync::Arc::new(cm.clone()));
                // docs/adr/0205, D1: in an algorithm that imports the codec, its
                // value is `record:<alias>`, held in the type the codec's own
                // unit declares, which the import line brings into scope by its
                // name. A backend that does not hold it, or not the value of this
                // codec, refuses an algorithm that names it by name where its
                // record is rendered, as one that names a schema no algorithm
                // holds is.
                match forge::codec_call::held_value(cm, &ctx.alias, *language) {
                    Ok(fields) => {
                        ctx.record = Some(forge::generator::RecordImport {
                            qualified_type: ctx.type_name.clone(),
                            fields,
                            id: forge::types::RecordId::intern_codec(&source.identity(), &cm.name),
                            lists: Vec::new(),
                            codec_value: true,
                        });
                    }
                    Err(unheld) => ctx.record_composed = Some(unheld),
                }
                // The enums the codec imports whose set is open, whose fields
                // read a value from every carrier: what tells whether the
                // codec's decode of its header can refuse one
                // (`forge::link_framing::HeaderJudge`).
                ctx.codec_open_enums =
                    forge::link_framing::open_enums(&parsed.imports, &inner_base);
                // Variant-default uniformity (Go): the
                // imported codec emits a `NewT()` constructor iff its
                // own constructor gate fires — either any field declares a
                // `<sce:flag value=>` wire-MID or a `<sce:flag fixed=>`
                // (docs/adr/0100 §3), or it carries a
                // `<sce:variant>` whose marked-default arm steers a
                // non-zero Variant body pointer. Mirrors the
                // `has_flag_default or (has_variant and ns.default_arm)`
                // condition in `tools/codegen/templates/forge/go/codec.go.jinja2`
                // so cross-doc inner.NewT() calls stay name-stable.
                let inner_has_flag_default = cm
                    .fields
                    .iter()
                    .any(|f| f.flags.iter().any(|fl| fl.constant().is_some()));
                let inner_has_default_arm = cm
                    .variant
                    .as_ref()
                    .is_some_and(|v| v.arms.iter().any(|a| a.is_default));
                ctx.codec_emits_default_ctor = inner_has_flag_default || inner_has_default_arm;
                // Parent-tag dispatch inversion enrichment: for ANY variant
                // codec import (regardless of legacy tag_scope), surface
                // the arm count and default-arm presence so the
                // parent-local validator can reject decode ambiguity
                // (no dispatch + no default arm) and confirm the flag
                // width fits the arm count.
                if let Some(v) = cm.variant.as_ref() {
                    ctx.codec_variant_arms_for_inversion = Some(
                        v.arms
                            .iter()
                            .map(|arm| forge::generator::InvertedArm {
                                body_alias: arm.body_alias.clone(),
                                value: arm.value,
                                is_default: arm.is_default,
                                feature: arm.feature.clone(),
                            })
                            .collect(),
                    );
                    ctx.codec_variant_has_default_arm = Some(v.arms.iter().any(|a| a.is_default));
                    ctx.codec_variant_has_catch_all = v.default_arm.is_some();
                    ctx.codec_variant_catch_all_feature =
                        v.default_arm.as_ref().and_then(|arm| arm.feature.clone());
                    ctx.codec_variant_crosses = v.crosses_any();
                    // Caller-tag dispatch shape: tag-less `<sce:variant>`
                    // signals the imported codec uses caller-tag dispatch.
                    // Parents importing this codec MUST supply a `tag: u8`
                    // arg at the leaf's decode call site.
                    ctx.codec_variant_is_caller_tag = v.tag_field.is_none();
                    // docs/adr/0100 §1.1: the partition of a tag on a whole
                    // field, which a chain of this entry codec is checked
                    // against (it does not end on a flag the tag covers).
                    ctx.codec_tag_partition = forge::codec_constraints::TagPartition::of(cm);
                }
            }
            // RFC §synth-5-C cross-resolution: the link kind's
            // `<sce:rx-pool>` / `<sce:tx-pool>` cross-validator
            // (`validate_link_pool_framer_resolution`) needs the
            // imported pool's slot capacity at resolve time. Captured
            // here under the same enrichment pass that already populated
            // the largest frame of the framer side, so the cross-
            // resolver finds both axes on the same `ImportContext`
            // slice without re-walking the imports.
            if let forge::model::ForgeDocument::BufferPool(pm) = &doc {
                ctx.buffer_pool_slot_size = Some(pm.slot_size);
                // docs/adr/0111, amendment of 2026-12-08: the pool's cache
                // policy decides whether a link that names it as its
                // `<sce:rx-pool>` has a receive path a call fills.
                ctx.buffer_pool_cache_policy = Some(pm.cache_policy);
            }
            // RFC §synth-5-P Migration: a worker's inbox is a queue it
            // imports, and the queue must be single-consumer. The worker
            // cannot judge that without the imported document, so its
            // cardinality rides the import context to
            // `validate_worker_inbox_queue`.
            if let forge::model::ForgeDocument::Queue(qm) = &doc {
                ctx.queue_consumers_many = qm.consumers == forge::model::QueueCardinality::Many;
            }
            // RFC §synth-5-A + §synth-5-L (C7-lowering
            // 2026-05-13): bounded-collection imports carry their
            // element-type snake form forward so the algorithm-over-BC
            // iter emit can name the codec's `<element_snake>_t`
            // typedef when the C11 backend stack-copies the element
            // value (dot-access body preservation — see
            // `ImportContext::bc_element_snake` for the cross-backend
            // contract).
            if let forge::model::ForgeDocument::BoundedCollection(bcm) = &doc {
                ctx.bc_element_snake = Some(filters::to_snake_case(bcm.element_type.clone()));
                // The element the collection holds, read where the collection
                // names it: what an algorithm that walks the collection reads
                // each item as, alike whichever route brought the algorithm
                // here, a single document or a document set.
                ctx.bc_element = collection_element(&source.path, bcm, *language, options)?;
            }
            // Enum import enrichment: capture the per-language
            // qualified type name of imported `sce:kind="enum"`
            // documents so downstream renderers can resolve
            // `SceType::Enum(EnumRef { alias })` via
            // `LangCtx::type_name` without re-implementing the
            // namespace / separator matrix at every emission site.
            // Mirrors the `ctx.bc_element_snake` enrichment pattern
            // for BoundedCollection imports above.
            if let forge::model::ForgeDocument::Enum(em) = &doc {
                forge::generator::enum_import_facts(ctx, em, source.identity(), *language);
            }
            // A test template another references is called by the referencing
            // template's unit: its `match` takes a value of its own type, and
            // its `value` exists where it is specific through the templates it
            // references in turn, which its own imports, written relative to
            // it, decide (docs/SCE_TEST_PROFILE.md §6.2, §11.4).
            if let forge::model::ForgeDocument::TestTemplate(tm) = &doc {
                ctx.test_template = Some(forge::generator::TestTemplateImport {
                    template_type: tm.template_type.clone(),
                    specific: forge::test_template_check::is_specific(
                        tm,
                        &parsed.imports,
                        source.path.parent().unwrap_or(base_dir),
                    ),
                });
            }
            // The records on a test port type's `in` list, which a
            // configuration's system port of it takes from a recorded input
            // trace, are read here with the scope its own imports, written
            // relative to it, name them in (docs/SCE_TTCN3_LANE.md §10.2). On a
            // backend that generates a codec message type the scope holds the
            // record view of each codec it imports, and the door of each codec
            // it names crosses its value (docs/adr/0102, sections 1.1 and 2.2);
            // a codec neither has a form for is refused at its import.
            if let forge::model::ForgeDocument::TestPortType(pm) = &doc {
                let port_dir = source.path.parent().unwrap_or(base_dir);
                let at_its_import = |(error, line): (forge::error::ForgeError, Option<u32>)| {
                    Located::new(error, &src_label, line, None)
                };
                let port_type = if forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(language)
                {
                    forge::generator::TestPortTypeImport::of(
                        pm,
                        &parsed.imports,
                        forge::record_view::message_scope(&parsed.imports, port_dir)
                            .map_err(at_its_import)?,
                    )
                    .with_doors(
                        forge::codec_door::doors(pm, &parsed.imports, port_dir)
                            .map_err(at_its_import)?,
                    )
                } else {
                    forge::generator::TestPortTypeImport::of(
                        pm,
                        &parsed.imports,
                        forge::import_source::type_scope(&parsed.imports, port_dir),
                    )
                };
                ctx.test_port_type = Some(port_type);
            }
            // The features a suite's test cases are selected by, which its unit
            // names in place of the model, that writes none
            // (docs/SCE_TEST_PROFILE.md §11.8, §12.4).
            if let forge::model::ForgeDocument::FeatureModel(fm) = &doc {
                ctx.feature_declarations = fm.declarations();
            }
            // An imported event-schema is the record type an algorithm's
            // `record:<alias>` names (SCE_FORGE.md §4.12). Its struct name
            // and its fields are captured here, where the schema is in hand,
            // so the algorithm renders against them without reopening it.
            // An imported union is the type a field's `union:<alias>` names
            // (docs/adr/0092, section 1.1): read here, where its document is in
            // hand, with the scope its own imports name its tag's enum and its
            // cases' records in, so a unit that holds it is sized and its
            // grammar written without reopening it.
            if let forge::model::ForgeDocument::Union(um) = &doc {
                ctx.union_type = forge::import_source::scoped_union(
                    &source,
                    um,
                    &parsed.imports,
                    source.path.parent().unwrap_or(base_dir),
                );
            }
            if let forge::model::ForgeDocument::EventSchema(full) = &doc {
                // The schema's own imports are written relative to it.
                let schema_base = source.path.parent().unwrap_or(base_dir);
                // The record as the one type grammar reads it, sized in its own
                // document's scope wherever a type holds it (docs/adr/0086).
                ctx.record_type = Some(forge::import_source::scoped_record(
                    &source,
                    full,
                    &parsed.imports,
                    schema_base,
                ));
                // An algorithm holds a record one entry per field, and, on a
                // backend that lowers one, a field that holds a list of numbers,
                // `bool`s or records beside them, as a parameter it reads
                // (docs/adr/0086, section 7.3). Any other schema whose field is a
                // list, a record or an optional over either is named here and
                // refused by name where an algorithm names it.
                let mut lists = Vec::new();
                let listed = listed_record_fields(full, ctx.record_type.as_ref());
                let sm = match full.entry_schema() {
                    Ok(sm) => Some(sm),
                    Err(composed) => match listed {
                        Some(listed)
                            if forge::codegen_matrix::ALGORITHM_LISTED_RECORD_BACKENDS
                                .contains(language) =>
                        {
                            lists = listed;
                            Some(full.given_fields())
                        }
                        Some(listed) => {
                            ctx.record_composed =
                                Some(listed_record_unlowered(&full.name, &listed, *language));
                            None
                        }
                        None => {
                            ctx.record_composed =
                                Some(composed.sentence(&full.name, "an algorithm"));
                            None
                        }
                    },
                };
                // docs/adr/0086, sections 16.3 and 16.12: a Rust or a C++ record
                // that holds a collection is generic over its storage, and an
                // algorithm names it in its own.
                let holds = ctx
                    .record_type
                    .as_ref()
                    .is_some_and(forge::schema_unit_type::record_holds_storage);
                ctx.record = sm.map(|sm| forge::generator::RecordImport {
                    qualified_type: format!(
                        "{}{}",
                        forge::generator::event_schema_payload_type(&sm.name, *language),
                        forge::schema_unit_type::algorithm_storage_arguments(*language, holds)
                    ),
                    fields: sm
                        .fields
                        .iter()
                        .map(|f| forge::generator::RecordField {
                            id: f.id.clone(),
                            // The schema names its enum by its own alias, which
                            // another document's alias may equal and mean
                            // another enum by.
                            ty: f.sce_type.naming_enums(&|alias| {
                                enum_named_for(
                                    &enum_identity_or_words(
                                        &parsed.imports,
                                        schema_base,
                                        alias,
                                        &sm.name,
                                    ),
                                    &own_enums,
                                )
                            }),
                            max_size: f.max_size,
                            limit: f.limit.clone(),
                            // The schema's own enum imports are written relative to it.
                            swift_enum_unlowered: match language {
                                // Swift holds the field in the unit of the enum, written
                                // only for an enum it lowers.
                                generator::Language::Swift => match f.sce_type.present_type() {
                                    forge::model::SceType::Enum(reference) => {
                                        forge::static_imports::swift_enum_field_unlowered(
                                            &parsed.imports,
                                            schema_base,
                                            &reference.alias,
                                        )
                                    }
                                    _ => None,
                                },
                                // The others write every enum, and name no unit that may
                                // be missing.
                                generator::Language::Rust
                                | generator::Language::Cpp
                                | generator::Language::Kotlin
                                | generator::Language::Go
                                | generator::Language::Python
                                | generator::Language::C11 => None,
                            },
                        })
                        .collect(),
                    id: forge::types::RecordId::intern(&source.identity(), &sm.name),
                    lists: std::mem::take(&mut lists),
                    codec_value: false,
                });
            }
            // An algorithm with a record, an optional or a union slot, or a list
            // slot on a backend that hands a list across (and no union return),
            // is callable from another algorithm's body, so its whole signature
            // rides along, each record
            // slot named by the schema the CALLEE imported and each union slot
            // by the union document — resolved from the callee's own directory,
            // the way the callee itself resolves it. One another algorithm
            // cannot call is refused there by the slot it cannot fill, named
            // here, where the slots are read (`call_refusal`).
            let mut call_refusal: Option<String> = None;
            if let forge::model::ForgeDocument::Algorithm(am) = &doc {
                let callee_base = source
                    .path
                    .parent()
                    .map_or_else(|| base_dir.to_path_buf(), |p| p.to_path_buf());
                match algorithm_record_slots(am, &parsed.imports, &callee_base, *language) {
                    Ok(slots) => ctx.record_slots = slots,
                    Err(slot) => {
                        ctx.record_slots = None;
                        call_refusal = Some(slot);
                    }
                }
                // docs/adr/0210, D4: the text or the byte string the callee
                // returns, its kind and its bound, read from its document alone
                // and alike for every backend: what a call of it from an
                // algorithm's body is judged by, where the call stands
                // (`forge::buffer_call`).
                ctx.returned_buffer = forge::buffer_call::ReturnedBuffer::of(&am.signature);
                // docs/adr/0082, sections 7 and 8: whether its C11 function
                // takes the struct of its working storage, the fixed point over
                // the algorithms it calls, read from where it is: a C11 caller
                // holds it for every call it makes of it.
                ctx.holds_work =
                    forge::static_imports::holds_work(&doc, &parsed.imports, &callee_base);
                // docs/adr/0184, D1: a Rust and a C11 algorithm write such a
                // value into a destination its caller holds. A Rust algorithm's
                // body hands it the room of a buffer it declares (docs/adr/0210,
                // D8); a document that is no algorithm declares none, so its call
                // is refused by that return. A C++, a Go, a Kotlin, a Python and a
                // Swift algorithm answer a text beside the failure of one past
                // its bound, a failure no such document receives; each answers a
                // byte string by value.
                ctx.destination_only =
                    ctx.returned_buffer
                        .as_ref()
                        .and_then(|returned| match language {
                            generator::Language::Rust => Some(format!(
                                "returns {}, which it writes into a destination its caller holds: \
                                 on Rust an algorithm's body alone hands it one, the buffer its \
                                 value is appended to whole (docs/adr/0210, D2)",
                                returned.written
                            )),
                            generator::Language::C11 => Some(format!(
                                "returns {}, which it writes into a destination its caller holds: \
                                 on C11 no document that is no algorithm hands it one \
                                 (docs/adr/0184, D1)",
                                returned.written
                            )),
                            generator::Language::Cpp
                            | generator::Language::Kotlin
                            | generator::Language::Go
                            | generator::Language::Python
                            | generator::Language::Swift
                                if returned.text =>
                            {
                                Some(format!(
                                    "returns {}, and answers a text past that bound as a \
                                     failure: on {} no document that is no algorithm receives \
                                     one (docs/adr/0184, D1)",
                                    returned.written,
                                    language.display_name()
                                ))
                            }
                            generator::Language::Cpp
                            | generator::Language::Kotlin
                            | generator::Language::Go
                            | generator::Language::Python
                            | generator::Language::Swift => None,
                        });
                ctx.enum_slots =
                    algorithm_enum_slots(am, &parsed.imports, &callee_base, &own_enums);
                // docs/adr/0108, D8: whether the callee takes its caller's map
                // seed, the fixed point over the algorithms it calls, read from
                // where it is, as a statechart's callee answers it.
                ctx.takes_map_seed =
                    forge::static_imports::takes_map_seed(&doc, &parsed.imports, &callee_base);
                // docs/adr/0175, D11: whether a C11 callee builds its value where
                // its caller's place stands, the fixed point over the algorithms
                // its returns call, read from where it is.
                if *language == generator::Language::C11 {
                    ctx.c11_builds_in_place = forge::static_imports::c11_builds_in_place(
                        &doc,
                        &parsed.imports,
                        &callee_base,
                    );
                }
                // A Swift caller names the unit the callee is written as, which is
                // written only when the callee is lowered for Swift, itself read through
                // the algorithms it calls.
                if *language == generator::Language::Swift {
                    ctx.swift_unlowered = forge::static_imports::swift_callee_unlowered(
                        &doc,
                        &parsed.imports,
                        &callee_base,
                    );
                }
            }
            // A Swift algorithm takes an imported bounded collection as a parameter of the
            // unit its document is written as, which exists only when the collection's
            // element is one Swift writes: the document-set compile knows that
            // ([`BoundedCollectionResolution::element_swift_unlowered`]), and a route that
            // has no resolution leaves the collection's own generation to refuse it.
            if let forge::model::ForgeDocument::BoundedCollection(bm) = &doc {
                if *language == generator::Language::Swift {
                    ctx.swift_unlowered = options
                        .bounded_collection_resolutions
                        .as_ref()
                        .and_then(|resolutions| resolutions.get(&bm.name))
                        .and_then(|resolution| resolution.element_swift_unlowered.as_ref())
                        .map(|why| format!("whose element {why}"));
                }
            }
            // A Swift caller holds a value of an imported enum in the type its unit
            // declares, which is written only for a closed enum named for no reserved
            // word.
            if let forge::model::ForgeDocument::Enum(em) = &doc {
                if *language == generator::Language::Swift {
                    ctx.swift_unlowered = forge::generator::swift_enum_unlowered(em);
                }
            }
            // A Swift validator calls the unit a transform or a lookup is written as, and
            // holds the unit of a codec, which exist only when Swift writes that document: a
            // codec past fixed-width frames has none, and a value a transform
            // reads through `previous()` has no unit, and a table that answers an
            // optional on a miss, or a name, has one a comparison cannot read.
            if *language == generator::Language::Swift {
                match &doc {
                    forge::model::ForgeDocument::Transform(tm) => {
                        ctx.swift_unlowered = forge::generator::swift_transform_unlowered(tm);
                    }
                    forge::model::ForgeDocument::Codec(cm) => {
                        // Read through the codecs its lists hold entries of, each of
                        // which is a unit Swift must write for the list to name its type.
                        ctx.swift_unlowered = forge::static_imports::swift_codec_through_imports(
                            cm,
                            &parsed.imports,
                            source.path.parent().unwrap_or(base_dir),
                        );
                    }
                    forge::model::ForgeDocument::Lookup(lm) => {
                        // The unit of a table of names is written (it answers a case of
                        // a nested enum), but a validator's expression compares numbers
                        // and truth values, not the cases of an enum a table declares.
                        ctx.swift_unlowered = if lm.output_is_string() {
                            Some("an output that answers a name".to_string())
                        } else if lm.miss_policy.is_error() {
                            Some("an optional answer on a miss".to_string())
                        } else {
                            None
                        };
                    }
                    _ => {}
                }
            }
            // Whether the imported transform keeps state is recorded here,
            // where its model is in hand, and judged once the importing
            // document's use of it is known — see `transform_state_read`.
            if let forge::model::ForgeDocument::Transform(tm) = &doc {
                ctx.transform_state_read = forge::previous_value::first_read(tm, |_| true);
            }
            if !ctx.is_stateful {
                // `ctx.namespace` was recomputed from `doc.name()` above, so
                // the qualifier composes against the symbols the imported
                // document actually emits. `StatelessFunction::qualified_call`
                // carries the sole kind-specific exception (C11 algorithm →
                // bare symbol); the `#include` is already correct from the
                // identity SSOT recompute, so no per-kind include patch is
                // needed here.
                if let Some(function) = forge::generator::StatelessFunction::of(&doc) {
                    ctx.qualified_call = function.qualified_call(&ctx.namespace, language);
                }
                let sig = discover_stateless_signature(&doc);
                ctx.param_types = sig.params;
                // The bound each parameter of an algorithm states of what it
                // takes, which a call of it is held to (docs/adr/0192, D3).
                if let forge::model::ForgeDocument::Algorithm(algorithm) = &doc {
                    ctx.param_bounds = algorithm
                        .signature
                        .params
                        .iter()
                        .map(|param| param.bound.clone())
                        .collect();
                    ctx.regexps = forge::regexp_value::RegexpSlots::of(&algorithm.signature);
                    // docs/adr/0231, D1: whether a body evaluated at build may
                    // call it.
                    ctx.evaluated_at_build = algorithm.signature.evaluated_at_build;
                }
                ctx.ret_type = sig.ret;
                // An algorithm another algorithm cannot call is refused by the
                // slot it cannot fill, which may not be the first slot that is
                // no scalar (a union parameter is filled, a union return is not).
                ctx.host_only = call_refusal.or(sig.host_only);
                ctx.may_fail = sig.may_fail;
            } else {
                // Qualify every discovered field key with the import's alias
                // so the typed expression pipeline can look it up via the
                // `"{alias}.{field}"` convention used by `infer_types` when
                // it encounters `Member{Ident(alias), field}` AST nodes.
                // Unqualified bare field names would collide with the
                // enclosing kind's own inputs/internals that happen to share
                // a name, silently producing wrong type inference.
                //
                // A codec the C++ or the Go backend prints presents a group of
                // fields one gate decides whole (docs/adr/0081 step 4), so a
                // member of the group is no member of the value a reader names
                // alone, nor is a number its encode derives that no reader
                // holding the value is answered, as one whose measures a source
                // does not say all of or whose answer takes the inputs the
                // encode is handed (`PrintedCodec::reads`); an expression that
                // names one is refused as naming no member of the import.
                ctx.member_field_types = doc
                    .record_fields()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(field, _)| {
                        !matches!(&ctx.printed, Some(printed) if !printed.reads(field))
                    })
                    .map(|(field, ty)| (format!("{}.{}", ctx.alias, field), ty))
                    .collect();
                ctx.member_method_sigs = discover_stateful_member_methods(&doc)
                    .into_iter()
                    .map(|(method, params, ret)| (format!("{}.{}", ctx.alias, method), params, ret))
                    .collect();
            }
        } else if let Some(component) = source.parse_test_component()? {
            // A test component is a statechart, which the forge parser leaves to
            // the statechart parser: what a configuration's tables name of it,
            // its machine, its ports and timers and the module parameters it
            // reads, is read here (docs/SCE_TEST_PROFILE.md §11.6, §12.2).
            ctx.test_component = forge::generator::TestComponentImport::of(&component);
        }
    }
    Ok(())
}

/// RFC §synth-5-C cross-resolution: validate that every `<sce:rx-pool>`
/// / `<sce:tx-pool>` reference on a link kind binds to a buffer-pool
/// whose `<sce:slot-size>` is >= the framer codec's recursive
/// worst-case encoded byte count.
///
/// Runs **after** [`validate_and_enrich_imports`] populates the
/// `ImportContext` slice with the per-import largest frame
/// (`codec_largest_written_bytes`, `codec_largest_received_bytes`: codec
/// arm) and `buffer_pool_slot_size` (buffer-pool arm). Skips
/// silently when:
///   * the root document is not a `LinkModel` — other kinds carry no
///     pool/framer pair to cross-check;
///   * the framer alias does not resolve to an enriched codec import
///     (e.g. inline-only framer, partial topology) — the existing
///     `link/framer-missing` parser-stage gate already rejects pure
///     absence; here we tolerate enrichment gaps the way the rest of
///     the cross-file pipeline does;
///   * the link's `<sce:rx-pool>` / `<sce:tx-pool>` alias does not
///     resolve to an enriched buffer-pool import — same tolerance.
///
/// The diagnostic locator anchors at `importing_doc` (the link's own
/// file) — same convention as `validate_and_enrich_imports` for kind
/// mismatches, since the offending element (`<sce:rx-pool>` /
/// `<sce:tx-pool>` ref) lives in the importing document.
fn validate_link_pool_framer_resolution(
    doc: &forge::model::ForgeDocument,
    import_ctx: &[forge::generator::ImportContext],
    importing_doc: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::ForgeDocument;

    let link = match doc {
        ForgeDocument::Link(l) => l,
        _ => return Ok(()),
    };

    // Resolve the framer codec's recursive worst-case bytes via the
    // same `ImportContext` slice the codegen consumes for the variant
    // / repeat / tlv-chain max-bytes folding. `None` here means the
    // framer alias is not a cross-file codec import (or enrichment
    // gave up on it) — the cross-validator has nothing to compare
    // against and falls back to silent-skip.
    let Some(framer) = import_ctx.iter().find(|c| c.alias == link.framer) else {
        return Ok(());
    };

    // Compare each declared pool side independently. Both can be
    // present, only one, or neither (the `None` arms are normal — a
    // link without zero-copy pools is a valid v1 shape, the framer-
    // only path). A transmit slot holds the frame the encode writes; a
    // receive slot holds the frame a peer sends, which the decode accepts
    // with each VLE padded to its longest ZInt and each QUIC integer to
    // eight bytes, so it is held to that larger frame.
    for (side, pool_ref, framer_bytes) in [
        ("rx", &link.rx_pool, &framer.codec_largest_received_bytes),
        ("tx", &link.tx_pool, &framer.codec_largest_written_bytes),
    ] {
        // Enrichment sets both sizes of a codec import or neither.
        let Some(framer_bytes) = framer_bytes else {
            continue;
        };
        // A framer with no largest frame is one no slot holds: it is held to
        // the largest `u64`, which every slot size is below.
        let framer_max_bytes = framer_bytes.as_ref().copied().unwrap_or(u64::MAX);
        let pool_alias = match pool_ref.as_deref() {
            Some(s) => s,
            None => continue,
        };
        let pool_slot_size = match import_ctx
            .iter()
            .find(|c| c.alias == pool_alias)
            .and_then(|c| c.buffer_pool_slot_size)
        {
            Some(n) => n,
            // Pool ref present but not resolvable as an enriched
            // buffer-pool import — same tolerance as the framer
            // branch above.
            None => continue,
        };
        if u64::from(pool_slot_size) < framer_max_bytes {
            return Err(Located::new(
                ValidationError::LinkPoolSlotSmallerThanFramerMax {
                    link_name: link.name.clone(),
                    pool_side: side,
                    pool_alias: pool_alias.to_string(),
                    pool_slot_size,
                    framer_alias: link.framer.clone(),
                    framer_max_bytes,
                }
                .into(),
                importing_doc,
                None,
                None,
            ));
        }
    }
    Ok(())
}

/// docs/adr/0111, amendment of 2026-12-07: a link that frames a stream by its
/// framer's header (`<sce:framer length-field="F">`) names a field by which the
/// header states its frame's length ([`forge::link_framing::judge_link`]). Read from the
/// same enriched imports as [`validate_link_pool_framer_resolution`], and as
/// tolerant of a framer the build did not read, which the reference's own check
/// refuses.
fn validate_link_framing(
    doc: &forge::model::ForgeDocument,
    import_ctx: &[forge::generator::ImportContext],
    importing_doc: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    let forge::model::ForgeDocument::Link(link) = doc else {
        return Ok(());
    };
    forge::link_framing::judge_link(link, import_ctx)
        .map(|_| ())
        .map_err(|refusal| forge::error::Located::new(refusal, importing_doc, None, None))
}

/// RFC §synth-5-C / §synth-5-E: every `<sce:rx-pool>`, `<sce:tx-pool>`
/// and `<sce:stage-pool>` reference on a link kind must name a
/// buffer-pool document this build can see.
///
/// A ref resolves when it names either a `sce:kind="buffer-pool"`
/// document among the build's inputs (`pool_reg`) or a buffer-pool
/// `<sce:import>` alias on the link document itself. Both are genuine
/// resolutions and the two paths are not interchangeable: the import
/// form is how a link doc names a pool that the caller did not list,
/// and `validate_link_pool_framer_resolution` already follows it to
/// compare slot sizes. Requiring the build-set form alone would reject
/// documents the rest of the pipeline compiles correctly.
///
/// Unlike [`validate_link_pool_framer_resolution`], which compares a
/// resolved pool's capacity and therefore tolerates a ref it cannot
/// resolve, this pass is about resolution itself, so it has no
/// silent-skip arm on the pool axis. It only runs from
/// [`compile_scxml_with_imports`]: the single-document entry points
/// are handed one file and genuinely cannot know whether a name is
/// declared elsewhere in the build, so refusing there would reject
/// partial topologies that are legal by construction.
///
/// The diagnostic anchors at the link document — the file that wrote
/// the offending ref — matching the
/// `validate_link_pool_framer_resolution` convention. Sides are walked
/// rx → tx → stage over the links in input order, so the first
/// refusal is deterministic for a given invocation.
/// Repair candidates for a link ref that did not resolve: every name of
/// the wanted kind the link could legally have written.
///
/// Both resolution routes contribute, because both are how the ref may
/// resolve — the build's own document set (`build_names`) and the
/// link's `<sce:import>` aliases of that kind. A candidate list built
/// from the build set alone reports `[]` for a link whose only codec or
/// pool arrives by import, which is not a conservative answer but a
/// wrong one: `Fix::ReplaceOneOf` is a machine-applicable repair, and
/// the name the author meant was reachable all along.
///
/// Sorted and deduplicated so the `Fix` payload — and therefore the
/// diagnostic's FNV1a id — is reproducible for a given build, and so a
/// name reachable both ways is offered once.
fn link_ref_candidates(
    build_names: Vec<String>,
    imports: &[forge::model::ForgeImport],
    kind: forge::model::ForgeKind,
) -> Vec<String> {
    let mut out = build_names;
    out.extend(
        imports
            .iter()
            .filter(|imp| imp.kind == kind)
            .map(|imp| imp.alias.clone()),
    );
    out.sort();
    out.dedup();
    out
}

fn validate_link_pool_refs(
    links: &[(
        String,
        forge::model::LinkModel,
        Vec<forge::model::ForgeImport>,
    )],
    pool_reg: &forge::pool_registry::ForgePoolRegistry,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::ForgeKind;
    use forge::pool_registry::ForgePoolKind;

    let build_pools = pool_reg.names_of_kind(ForgePoolKind::BufferPool);
    for (diag_label, link, imports) in links {
        let candidates = link_ref_candidates(build_pools.clone(), imports, ForgeKind::BufferPool);
        for (side, pool_ref) in [
            ("rx", &link.rx_pool),
            ("tx", &link.tx_pool),
            ("stage", &link.stage_pool),
        ] {
            let Some(pool_ref) = pool_ref.as_deref() else {
                continue;
            };
            let declared_in_build = pool_reg.lookup(pool_ref).is_some();
            let imported_by_link = imports
                .iter()
                .any(|imp| imp.alias == pool_ref && imp.kind == ForgeKind::BufferPool);
            if declared_in_build || imported_by_link {
                continue;
            }
            return Err(Located::new(
                ValidationError::LinkPoolRefNotDeclared {
                    link_name: link.name.clone(),
                    pool_side: side,
                    pool_ref: pool_ref.to_string(),
                    candidates: candidates.clone(),
                }
                .into(),
                diag_label,
                None,
                None,
            ));
        }
    }
    Ok(())
}

/// A refusal of a fact the deployment `deploy` states, placed in it: its
/// `location.file` is the deployment's label, and its row and column are those
/// of the key the refusal names (`DeployConfig::mark_of`, docs/adr/0106 #76),
/// or none for a refusal of no key.
fn deploy_refusal(
    deploy: &mesh::deploy::DeployConfig,
    err: mesh::error::MeshError,
) -> forge::error::Located<forge::error::ForgeError> {
    let at = deploy.mark_of(&err);
    forge::error::Located::new(
        err.into(),
        deploy.label(),
        at.map(|mark| mark.line),
        at.map(|mark| mark.col),
    )
}

/// RFC §synth-5-C cross-resolution: every `<sce:framer ref>` on a link
/// kind must name a codec document this build can see.
///
/// The framer twin of [`validate_link_pool_refs`], and resolved the
/// same two ways: the name may be a `sce:kind="codec"` document among
/// the build's inputs (`cross_doc`) or a codec `<sce:import>` alias on
/// the link document itself. Both routes are how a real build spells
/// the dependency — the input-list form when the documents are siblings
/// handed to one `orchestrate`, the import form when the link names a
/// file the caller did not list — so requiring either alone would
/// reject topologies the rest of the pipeline compiles.
///
/// Why the pass exists separately from
/// [`validate_link_pool_framer_resolution`]: that pass *consumes* the
/// resolved framer to compare the codec's worst-case frame (written for a
/// tx pool, received for an rx pool) against the bound pool's slot, and
/// its framer arm returns `Ok(())`
/// on a miss. The tolerance is right for a partial topology and wrong
/// for a typo, and the two are indistinguishable from inside a pass
/// handed one document. This entry point is handed the whole build, so
/// it is the only layer that can separate them — the same argument
/// that put the pool axis here, one join earlier.
///
/// The generated link wrapper is not an argument against the join, it
/// is the request for it: a link that declares events is generated
/// against the framer its own `<sce:import>` reads, and a link that
/// declares none hands the bytes' reader a `*_LINK_FRAMER_REF` string
/// to resolve. A ref that names nothing the build has is refused here,
/// on both.
///
/// Runs only from [`compile_scxml_with_imports`] for
/// [`validate_link_pool_refs`]'s reason: the single-document entry
/// points are handed one file and genuinely cannot know whether a name
/// is declared elsewhere in the build.
///
/// The diagnostic anchors at the link document — the file that wrote
/// the offending ref — and links are walked in input order, so the
/// first refusal is deterministic for a given invocation.
fn validate_link_framer_refs(
    links: &[(
        String,
        forge::model::LinkModel,
        Vec<forge::model::ForgeImport>,
    )],
    cross_doc: &forge::cross_doc_registry::SceCrossDocRegistry,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::cross_doc_registry::ScxmlDocKind;
    use forge::error::{Located, ValidationError};
    use forge::model::ForgeKind;

    let build_codecs = cross_doc.names_of_kind(ScxmlDocKind::Codec);
    for (diag_label, link, imports) in links {
        let declared_in_build = cross_doc.lookup(&link.framer) == Some(ScxmlDocKind::Codec);
        let imported_by_link = imports
            .iter()
            .any(|imp| imp.alias == link.framer && imp.kind == ForgeKind::Codec);
        if declared_in_build || imported_by_link {
            continue;
        }
        return Err(Located::new(
            ValidationError::LinkFramerRefNotDeclared {
                link_name: link.name.clone(),
                framer_ref: link.framer.clone(),
                candidates: link_ref_candidates(build_codecs.clone(), imports, ForgeKind::Codec),
            }
            .into(),
            diag_label,
            None,
            None,
        ));
    }
    Ok(())
}

/// RFC §synth-5-D worker cross-resolution. Mirrors
/// `validate_link_pool_framer_resolution` shape — operates on a single
/// parsed worker doc and resolves its `<sce:link-rx ref>` +
/// `<sce:outbox ref>` against `parsed.imports`.
///
/// An earlier design (2026-05-10) specified a separate
/// `ForgeWorkerRegistry`; preflight (2026-05-11) surfaced that
/// the registry would carry zero production population today (worker
/// docs cannot import other workers per the §synth-5-D layering, and the spec
/// example's outbox ref targets a state machine, not another worker).
/// The textbook narrowing resolves cross-
/// refs directly against `parsed.imports` filtered by kind:
///   - `link-rx ref` → must match a `kind="link"` import alias.
///   - `outbox ref` (when present) → first-dot prefix must match a
///     `kind="statechart"` import alias.
///
/// Both diagnostic axes carry `Fix::ReplaceOneOf` over the sorted alias
/// candidate set of the expected kind. Silent-skip on non-Worker docs
/// matches the dispatch shape of `validate_link_pool_framer_resolution`.
fn validate_worker_cross_refs(
    doc: &forge::model::ForgeDocument,
    imports: &[forge::model::ForgeImport],
    importing_doc: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::{ForgeDocument, ForgeKind};

    let worker = match doc {
        ForgeDocument::Worker(w) => w,
        _ => return Ok(()),
    };

    // ── link-rx ref → kind=link import alias ──
    //
    // Sort the kind=link candidate set so `Fix::ReplaceOneOf` payload
    // bytes stay deterministic (precedent: every `Fix` candidate
    // list is sorted to keep the wire id reproducible).
    let mut link_aliases: Vec<String> = imports
        .iter()
        .filter(|i| i.kind == ForgeKind::Link)
        .map(|i| i.alias.clone())
        .collect();
    link_aliases.sort();
    if !link_aliases.iter().any(|a| a == &worker.link_rx) {
        return Err(Located::new(
            ValidationError::WorkerLinkRxRefUnknown {
                worker_name: worker.name.clone(),
                ref_name: worker.link_rx.clone(),
                candidates: link_aliases,
            }
            .into(),
            importing_doc,
            None,
            None,
        ));
    }

    // ── inbox ref → kind=queue import alias ──
    //
    // The inbox is a queue the worker imports (RFC §synth-5-P, Migration).
    // Same closed-set shape as the link-rx ref above. That the queue is
    // single-consumer needs the imported document, which this per-doc check
    // does not read: [`validate_worker_inbox_queue`] judges it from the
    // enriched import context.
    let mut queue_aliases: Vec<String> = imports
        .iter()
        .filter(|i| i.kind == ForgeKind::Queue)
        .map(|i| i.alias.clone())
        .collect();
    queue_aliases.sort();
    if !queue_aliases.iter().any(|a| a == &worker.inbox.queue_ref) {
        return Err(Located::new(
            ValidationError::WorkerInboxRefUnknown {
                worker_name: worker.name.clone(),
                ref_name: worker.inbox.queue_ref.clone(),
                candidates: queue_aliases,
            }
            .into(),
            importing_doc,
            None,
            None,
        ));
    }

    // ── outbox ref cross-resolution lives in a sibling validator ──
    //
    // [`validate_worker_outbox_references`] operates on the cross-doc
    // `SceCrossDocRegistry` (statechart + worker names across the build)
    // rather than this doc's own imports — outbox refs target peer
    // SCXML documents that the single-file
    // [`compile_forge_with_imports`] path cannot see. The orchestrator
    // [`compile_scxml_with_imports`] is the sole caller; single-file
    // forge compile paths accept any non-empty outbox value (the
    // forge-side parser at `forge/parser.rs` only enforces non-empty;
    // semantic resolution requires the cross-doc registry which
    // single-file paths do not assemble).

    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-D worker-outbox cross-resolution
/// (decisions locked 2026-05-12). SCXML-side `<sce:outbox ref="<owner>.<suffix>">`
/// cross-resolution against the build's
/// [`forge::cross_doc_registry::SceCrossDocRegistry`]. Three failure
/// axes map onto three spec-extension diagnostics:
///
/// * `worker/outbox-target-suffix-invalid` — suffix !=  `inbox`
///   (strict-suffix rule). Includes the missing-dot case where the
///   ref lacks a `.` entirely; suffix surfaces as the empty string.
/// * `worker/outbox-ref-unknown` — owner segment not registered in any
///   parsed forge / SCXML doc.
/// * `worker/outbox-target-wrong-kind` — owner registered but kind is
///   neither statechart nor worker (the accepted recipient kinds).
///
/// Suffix check fires first because it is syntactic (no registry
/// dependency); if it passes, owner resolution runs against the
/// statechart + worker union. The one-error-at-a-time wire policy
/// means an owner-typo on a suffix-typo ref surfaces only after the
/// suffix is repaired — but each error message names the exact axis
/// the author hit, so the repair sequence is bounded.
///
/// Workers without `<sce:outbox>` silent-skip (it is optional per
/// RFC §synth-5-D worker schema). Empty registry + worker-with-outbox is
/// a legitimate caller bug (orchestrator should populate the
/// registry before invoking the validator) — surfaces as
/// `worker/outbox-ref-unknown` with `candidates` = empty Vec, which
/// is the same shape as an authored typo against a single-worker
/// build (no peer to send to).
///
/// Called by [`compile_scxml_with_imports`] after pass-2 statechart
/// registration. The per-doc validator [`validate_worker_cross_refs`]
/// (link-rx axis) runs in pass-3 codegen via
/// [`compile_forge_with_imports`]; the outbox axis cannot live there
/// because the registry it consults is built only by the
/// orchestrator.
fn validate_worker_outbox_references(
    workers: &[(String, forge::model::WorkerModel)],
    registry: &forge::cross_doc_registry::SceCrossDocRegistry,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::cross_doc_registry::ScxmlDocKind;
    use forge::error::{Located, ValidationError};

    for (diag_label, worker) in workers {
        let Some(outbox_value) = worker.outbox.as_ref() else {
            continue;
        };

        // Decompose `<owner>.<suffix>` per the strict-suffix shape.
        // `split_once` on `.` yields the first dot's left/right pair,
        // matching §synth-5-D's `session_fsm.inbox` form. A
        // missing dot routes to suffix-invalid with empty suffix —
        // the strict-suffix rule rejects bare `<owner>` ("bare owner"
        // was rejected as a deprecated-on-arrival form).
        let (owner, suffix) = match outbox_value.split_once('.') {
            Some(pair) => pair,
            None => (outbox_value.as_str(), ""),
        };

        // ── Suffix-invalid axis (strict-suffix) ──
        if suffix != "inbox" {
            return Err(Located::new(
                ValidationError::WorkerOutboxTargetSuffixInvalid {
                    worker_name: worker.name.clone(),
                    outbox_value: outbox_value.clone(),
                    owner: owner.to_string(),
                    suffix: suffix.to_string(),
                }
                .into(),
                diag_label.clone(),
                None,
                None,
            ));
        }

        // ── Owner resolution axis (recipient kinds) ──
        //
        // Closed candidate union: every registered statechart +
        // worker, each suffixed with `.inbox` so candidates are
        // drop-in replacements for the entire `ref` attribute. Worker
        // self-reference is legal in spec terms (`outbox ref="<self>.
        // inbox"` would deliver into the worker's own inbox — odd
        // but not forbidden); we don't filter self out of the
        // candidate list because the validator surfaces resolution
        // failures, not stylistic guidance.
        let candidates: Vec<String> = registry
            .names_of_any_kind(&[ScxmlDocKind::Statechart, ScxmlDocKind::Worker])
            .into_iter()
            .map(|name| format!("{name}.inbox"))
            .collect();
        match registry.lookup(owner) {
            Some(ScxmlDocKind::Statechart) | Some(ScxmlDocKind::Worker) => {
                // Canonical case — passes.
            }
            Some(other_kind) => {
                return Err(Located::new(
                    ValidationError::WorkerOutboxTargetWrongKind {
                        worker_name: worker.name.clone(),
                        outbox_value: outbox_value.clone(),
                        owner: owner.to_string(),
                        actual_kind: other_kind.as_str().to_string(),
                        candidates,
                    }
                    .into(),
                    diag_label.clone(),
                    None,
                    None,
                ));
            }
            None => {
                return Err(Located::new(
                    ValidationError::WorkerOutboxRefUnknown {
                        worker_name: worker.name.clone(),
                        outbox_value: outbox_value.clone(),
                        owner: owner.to_string(),
                        candidates,
                    }
                    .into(),
                    diag_label.clone(),
                    None,
                    None,
                ));
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-L — parse a
/// `<sce:capacity source="deploy" key>` body into its
/// `(machine_segment, limit_name)` components, matching the
/// `machines.<machine>.limits.<limit>` shape from §synth-5-L.
/// Returns `None` when the key has fewer than four
/// dot-separated segments OR doesn't start with `machines.` / contain
/// `.limits.`, signalling the validator to silent-skip
/// (malformed keys are tolerated at this layer
/// because the parser accepts opaque strings; this helper only resolves the
/// shape the spec defines).
///
/// The `limit_name` may itself contain dots (e.g. `local.subs.v2`);
/// the parse splits only the leading `machines.<m>.limits.` prefix
/// and treats the remainder verbatim as the limit name. The
/// `machine_segment` is the second dot-separated segment, with no
/// inner-dot tolerance (machine names are not dotted per the deploy
/// schema convention).
fn parse_bounded_collection_deploy_key(key: &str) -> Option<(&str, &str)> {
    let after_machines = key.strip_prefix("machines.")?;
    let dot_after_machine = after_machines.find('.')?;
    let machine_segment = &after_machines[..dot_after_machine];
    let after_machine = &after_machines[dot_after_machine + 1..];
    let limit_name = after_machine.strip_prefix("limits.")?;
    if limit_name.is_empty() {
        return None;
    }
    Some((machine_segment, limit_name))
}

/// SCE Protocol-Synthesis RFC §synth-5-P — resolve a queue's `<sce:bounded>`
/// capacity and `<sce:participants>` count for `machine_name`.
///
/// Both take the bounded collection's `CapacitySource` forms: a constant is carried
/// through, and a deploy key `machines.<machine>.limits.<limit>` is read from
/// that machine's `limits:`. A key that does not have that shape, or whose
/// machine segment is another machine, resolves to `None` — the document was
/// written for another machine and its own compile resolves it. A key that
/// names this machine and a limit it does not declare is
/// `queue/deploy-limit-unresolved`, with the declared limits as candidates.
///
/// It also carries what the deploy says about the machine's atomics
/// (`platform.atomic_rmw_width`, `platform.core_count`) and the queue's
/// `min_wrap_ops`, which the C11 backend judges. Public because two callers
/// resolve a queue against a deploy: [`compile_forge_with_deploy`], and the
/// command line's `generate --deploy --target-machine`.
pub fn resolve_queue_deploy_limits(
    queue: &forge::model::QueueModel,
    cfg: &mesh::deploy::DeployConfig,
    machine_name: &str,
    diagnostic_label: &str,
) -> Result<QueueResolution, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::CapacitySource;

    let resolve = |element: &str, source: &CapacitySource| -> Result<Option<u32>, _> {
        let key = match source {
            CapacitySource::CompileConst { value } => return Ok(Some(*value)),
            CapacitySource::DeployKey { key } => key,
        };
        let Some((machine_segment, limit)) = parse_bounded_collection_deploy_key(key) else {
            return Ok(None);
        };
        if machine_segment != machine_name {
            return Ok(None);
        }
        let Some(machine) = cfg
            .device_for_machine(machine_name)
            .and_then(|device| device.machines.get(machine_name))
        else {
            return Ok(None);
        };
        match machine.limits.get(limit) {
            Some(value) => Ok(Some(*value)),
            None => {
                let mut candidates: Vec<String> = machine.limits.keys().cloned().collect();
                candidates.sort();
                Err(Located::new(
                    ValidationError::QueueDeployLimitUnresolved {
                        queue_name: queue.name.clone(),
                        element: element.to_string(),
                        key: key.clone(),
                        machine: machine_name.to_string(),
                        limit: limit.to_string(),
                        candidates,
                    }
                    .into(),
                    diagnostic_label,
                    None,
                    None,
                ))
            }
        }
    };

    let capacity = match &queue.storage {
        forge::model::QueueStorage::Bounded { capacity } => resolve("bounded", capacity)?,
        _ => None,
    };
    let participants = queue
        .participants
        .as_ref()
        .map(|source| resolve("participants", source))
        .transpose()?
        .flatten();
    let device = cfg.device_for_machine(machine_name);
    let machine = device.and_then(|device| device.machines.get(machine_name));
    let platform = machine.and_then(|machine| machine.platform.as_ref());
    let placement = machine
        .and_then(|machine| machine.queues.get(&queue.name))
        .and_then(|queue| queue.placement.clone());
    // ADR 0157 D2: an owner queue is the sequential ring, which no lock
    // guards, so the deploy places it in one context.
    if queue.sharing == forge::model::QueueSharing::Owner {
        if let Some(second) = placement.as_ref().and_then(queue_placement_second_context) {
            return Err(Located::new(
                ValidationError::QueueOwnerQueueInTwoContexts {
                    queue_name: queue.name.clone(),
                    contexts: format!(
                        "the placement machines.{machine_name}.queues.{}.placement, with {second},",
                        queue.name
                    ),
                }
                .into(),
                diagnostic_label,
                queue.sharing_line,
                None,
            ));
        }
    }
    Ok(QueueResolution {
        capacity,
        participants,
        atomic_rmw_width: platform
            .and_then(|platform| platform.atomic_rmw_width)
            .map(mesh::deploy::AtomicRmwWidth::bits),
        target: device.and_then(|device| device.target.clone()),
        core_count: platform.and_then(|platform| platform.core_count),
        min_wrap_ops: machine
            .and_then(|machine| machine.queues.get(&queue.name))
            .and_then(|queue| queue.min_wrap_ops),
        platform_class: platform.map(|platform| platform.class),
        placement,
        element_swift_unlowered: None,
    })
}

/// What in a queue's deploy placement names a second context, or `None` when
/// it names one (ADR 0157 D2): at most one producer and one consumer, in the
/// same kind of context on the same cores. A placement names no thread, so two
/// participants that agree on both are read as the one context an `owner`
/// queue declares; any that differ are two, an interrupt handler beside a
/// thread among them.
fn queue_placement_second_context(placement: &mesh::deploy::QueuePlacement) -> Option<String> {
    for (side, listed) in [
        ("producers", &placement.producers),
        ("consumers", &placement.consumers),
    ] {
        if listed.len() > 1 {
            return Some(format!("{} {side} listed", listed.len()));
        }
    }
    let word = |context: mesh::deploy::ExecutionContext| match context {
        mesh::deploy::ExecutionContext::Thread => "a thread",
        mesh::deploy::ExecutionContext::Isr => "an interrupt handler",
    };
    let mut participants = placement.producers.iter().chain(&placement.consumers);
    let first = participants.next()?;
    participants.find(|other| *other != first).map(|other| {
        format!(
            "{} on cores {:?} beside {} on cores {:?}",
            word(first.context),
            first.cores,
            word(other.context),
            other.cores
        )
    })
}

/// ADR 0062 §3 — resolve a broadcast log's `<sce:retention>` for `machine_name`,
/// as [`resolve_queue_deploy_limits`] resolves a queue's capacity.
///
/// The retention takes a capacity's two forms: a literal is carried through, and
/// a deploy key `machines.<machine>.limits.<limit>` is read from that machine's
/// `limits:`. A key that does not have that shape, or whose machine segment is
/// another machine, resolves to `None`: the document was written for another
/// machine and its own compile resolves it. A key that names this machine and a
/// limit it does not declare is `broadcast-log/deploy-limit-unresolved`, with
/// the declared limits as candidates, as the queue's is
/// `queue/deploy-limit-unresolved` and a bounded collection's is
/// `collection/capacity-unresolved`. A limit that is not a number is refused
/// where the deploy file is read (`limits:` maps a name to a `u32`), so it
/// never reaches here, as it never reaches the queue's resolution.
///
/// The refusal is a [`forge::error::ValidationError`] placed on the retention
/// row.
pub fn resolve_broadcast_log_retention(
    log: &forge::model::BroadcastLogModel,
    cfg: &mesh::deploy::DeployConfig,
    machine_name: &str,
    diagnostic_label: &str,
) -> Result<Option<u32>, forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::CapacitySource;

    let key = match &log.retention {
        CapacitySource::CompileConst { value } => return Ok(Some(*value)),
        CapacitySource::DeployKey { key } => key,
    };
    let Some((machine_segment, limit)) = parse_bounded_collection_deploy_key(key) else {
        return Ok(None);
    };
    if machine_segment != machine_name {
        return Ok(None);
    }
    let Some(machine) = cfg
        .device_for_machine(machine_name)
        .and_then(|device| device.machines.get(machine_name))
    else {
        return Ok(None);
    };
    match machine.limits.get(limit) {
        Some(value) => Ok(Some(*value)),
        None => {
            let mut candidates: Vec<String> = machine.limits.keys().cloned().collect();
            candidates.sort();
            Err(Located::new(
                ValidationError::BroadcastLogDeployLimitUnresolved {
                    log_name: log.name.clone(),
                    key: key.clone(),
                    machine: machine_name.to_string(),
                    limit: limit.to_string(),
                    candidates,
                }
                .into(),
                diagnostic_label,
                log.retention_line,
                None,
            ))
        }
    }
}

/// What the document-set compile learns of a broadcast log's element: the
/// number its slots are sized from, and whether the Rust template can hold it.
struct BroadcastLogElement {
    pub max_bytes: u64,
    facts: BroadcastLogElementFacts,
}

/// The facts of `codec` that decide whether a template can store it as a
/// broadcast log's element ([`BroadcastLogElementFacts`]). A log's typed
/// `publish` and `read` call the element's `encode(sink)` and `decode(cursor)`
/// and nothing else, so what the codec asks the caller for, and whether its
/// decoded form can hold a view into the buffer, are read where the element is
/// in hand and judged per language where the log is rendered.
fn broadcast_log_element_facts(
    codec: &forge::model::CodecModel,
    imports: &[forge::model::ForgeImport],
    base_dir: &Path,
    (said_flag_inputs, partly_said_flag_inputs): (Vec<String>, Vec<String>),
) -> BroadcastLogElementFacts {
    BroadcastLogElementFacts {
        caller_flag_inputs: codec
            .flag_inputs
            .iter()
            .map(|input| input.name.clone())
            .collect(),
        said_by_own_elements: codec_says_inputs_by_its_own_elements(
            codec,
            imports,
            base_dir,
            &said_flag_inputs,
        ),
        said_flag_inputs,
        partly_said_flag_inputs,
        caller_variant_tag: codec
            .variant
            .as_ref()
            .is_some_and(|variant| variant.tag_field.is_none()),
        cbor_record_list_entry: forge::cbor_codec::first_record_list(codec)
            .map(|entry| entry.id.clone()),
        // A log hands the codec what it asks its caller for, which it stores beside the bytes: a
        // flag input and a variant tag are not a reason to refuse the element, so what is left is
        // a codec the Swift emitter does not write.
        swift_unlowered: forge::static_imports::swift_codec_through_imports(
            codec, imports, base_dir,
        )
        .map(|construct| forge::generator::swift_codec_refusal(codec, &construct)),
    }
}

/// Resolve every broadcast log of a document set into what its render needs
/// ([`BroadcastLogResolution`]): the element's facts read in
/// [`validate_broadcast_log_cross_refs`], and the retention, from the
/// document or, when the set is given a deploy and a target machine, from that
/// deploy ([`resolve_broadcast_log_retention`]).
fn resolve_broadcast_logs(
    logs: &[(String, forge::model::BroadcastLogModel)],
    elements: &std::collections::HashMap<String, BroadcastLogElement>,
    deploy: Option<&mesh::deploy::DeployConfig>,
    target_machine: Option<&str>,
) -> Result<
    std::collections::HashMap<String, BroadcastLogResolution>,
    forge::error::Located<forge::error::ForgeError>,
> {
    let mut resolved = std::collections::HashMap::new();
    for (diag_label, log) in logs {
        let Some(element) = elements.get(&log.name) else {
            continue;
        };
        let (retention, atomics) = match (deploy, target_machine) {
            (Some(cfg), Some(machine)) => (
                resolve_broadcast_log_retention(log, cfg, machine, diag_label)?,
                broadcast_log_target_atomics(log, cfg, machine),
            ),
            _ => (
                match &log.retention {
                    forge::model::CapacitySource::CompileConst { value } => Some(*value),
                    forge::model::CapacitySource::DeployKey { .. } => None,
                },
                BroadcastLogResolution::default(),
            ),
        };
        resolved.insert(
            log.name.clone(),
            BroadcastLogResolution {
                retention,
                element_max_bytes: element.max_bytes,
                element: element.facts.clone(),
                ..atomics
            },
        );
    }
    Ok(resolved)
}

/// What the deploy says of the machine's atomics and of the pause a broadcast
/// log's design relies on, in the fields of a [`BroadcastLogResolution`] that carry
/// them (`platform.atomic_rmw_width`, `devices.<d>.target` and
/// `machines.<m>.queues.<log>.min_wrap_ops`); the rest is left at its default. The
/// reads are a queue's own, in [`resolve_queue_deploy_limits`], so a deploy that
/// states a machine's atomics for its queues states them for its logs.
fn broadcast_log_target_atomics(
    log: &forge::model::BroadcastLogModel,
    cfg: &mesh::deploy::DeployConfig,
    machine_name: &str,
) -> BroadcastLogResolution {
    let device = cfg.device_for_machine(machine_name);
    let machine = device.and_then(|device| device.machines.get(machine_name));
    let platform = machine.and_then(|machine| machine.platform.as_ref());
    BroadcastLogResolution {
        atomic_rmw_width: platform
            .and_then(|platform| platform.atomic_rmw_width)
            .map(mesh::deploy::AtomicRmwWidth::bits),
        target: device.and_then(|device| device.target.clone()),
        min_wrap_ops: machine
            .and_then(|machine| machine.queues.get(&log.name))
            .and_then(|queue| queue.min_wrap_ops),
        ..BroadcastLogResolution::default()
    }
}

/// SCE Protocol-Synthesis RFC §synth-5-L — look up `field` on the
/// resolved element-type [`forge::model::ForgeDocument`] and return
/// the abstract [`forge::model::SceType`] of that field. Each
/// backend's render fn converts the abstract type to its language-
/// specific string at codegen time via the existing `rust_type` /
/// SCE Protocol-Synthesis RFC §synth-5-C — `Accepting.*` substate
/// presence walk over an `SCXMLModel`. The session-FSM canonical state
/// shape (`docs/session-fsm.md` §2.6, §2.7) names the accept-side
/// states `Accepting`, `Accepting.AwaitingInitSyn`,
/// `Accepting.SentInitAck`, etc.; the spec's dot-glob `Accepting.*`
/// is matched here by an ID prefix walk.
///
/// Match rule: a state-id matches when it is exactly `Accepting` OR
/// it begins with `Accepting.` (with the trailing dot). The trailing-
/// dot guard rejects unrelated state IDs that share the `Accepting`
/// stem (e.g. `AcceptingPayment`).
pub fn accepting_substate_present(model: &SCXMLModel) -> bool {
    model
        .states
        .keys()
        .any(|id| id == "Accepting" || id.starts_with("Accepting."))
}

/// Listener-role resolution — resolve the
/// listener-pair set from the explicit cross-document role
/// declarations on both sides:
///
/// 1. **Deploy-side**: `LinkConfig.role: Some(Listener)`.
/// 2. **SCXML-side**: `SCXMLModel.declared_session_roles` contains
///    [`crate::model::SessionRoleKind::AcceptSide`].
///
/// Both halves must be declared for the link to join `listener_links`.
/// The historic substate-driven join (legacy `accepting_substate_
/// present` walker × `trust_class: session_arming`) was deleted —
/// the predicate function remains alive as the data source for the
/// parser-time migration-helper diagnostic
/// `scxml/accept-side-states-without-role-declaration`.
///
/// The role/trust-class matrix validator (in
/// [`validate_cross_doc_listener_roles`]) independently enforces
/// that any link with `role: listener` also carries
/// `trust_class: session_arming`, so the resolution path here does
/// not need to re-check trust class.
///
/// Returns the sorted `BTreeSet<String>` of listener link names —
/// the cross-doc consumer ([`crate::mesh::deploy::validate_reassembly_cross_doc`]
/// extended signature) and the codegen template populator
/// ([`ForgeCompileOptions::listener_links`]) both read this set.
/// `BTreeSet` keeps the iteration order deterministic so any
/// downstream `key_fragments` quoting derives a stable hash.
pub fn resolve_listener_links(
    deploy_cfg: &mesh::deploy::DeployConfig,
    scxml_models: &[(std::path::PathBuf, SCXMLModel)],
) -> std::collections::BTreeSet<String> {
    listeners_of(listener_link_roles(deploy_cfg, scxml_models))
}

/// What the statecharts of a set say of one link the deployment declares a
/// listener ([`listener_link_roles`]).
#[derive(Default)]
struct ListenerLinkRole {
    /// Whether a machine declaring the link a listener runs a statechart that
    /// declares the accept side: the link joins `listener_links`.
    pub listener: bool,
    /// The statecharts of the set the role was judged by: the document of
    /// every machine that declares the link a listener, whatever its own
    /// declaration says, since an edit to any of them can change the answer.
    read_from: std::collections::BTreeSet<PathBuf>,
}

/// Every link a machine of the deployment declares a listener whose
/// machine's statechart the set holds, with the role the set's statecharts
/// give it and the statecharts that role was read from: what
/// [`resolve_listener_links`] answers, and what a link's output reads of the
/// set (ADR 0094 section 4).
fn listener_link_roles(
    deploy_cfg: &mesh::deploy::DeployConfig,
    scxml_models: &[(std::path::PathBuf, SCXMLModel)],
) -> std::collections::BTreeMap<String, ListenerLinkRole> {
    use crate::model::SessionRoleKind;
    use mesh::deploy::LinkRole;
    let mut roles: std::collections::BTreeMap<String, ListenerLinkRole> =
        std::collections::BTreeMap::new();
    for device in deploy_cfg.topology.values() {
        for machine in device.machines.values() {
            // Resolve `machine.source` against the parsed scxml_models
            // by basename match — deploy.yaml's `source` is a path
            // string that the orchestrator passes verbatim to
            // `scxml_files`, so the two reach for the same filename. A
            // child session names no document of its own, so none of the
            // set is its.
            let Some(machine_source) = machine.source_path() else {
                continue;
            };
            let model = scxml_models.iter().find(|(path, _)| {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n == machine_source)
                    || path.to_str().is_some_and(|p| p == machine_source)
            });
            let Some((document, model)) = model else {
                // Source not in the build's SCXML set — silent-skip
                // (deploy declares a machine whose SCXML is not part
                // of this compile call; the existing reassembly /
                // burst validators silent-skip on the same join
                // absence).
                continue;
            };
            let scxml_declares_accept_side = model
                .declared_session_roles
                .contains(&SessionRoleKind::AcceptSide);
            for (link_name, link) in machine.links.iter() {
                if matches!(link.role, Some(LinkRole::Listener)) {
                    let role = roles.entry(link_name.clone()).or_default();
                    role.listener |= scxml_declares_accept_side;
                    role.read_from.insert(document.clone());
                }
            }
        }
    }
    roles
}

/// The links [`listener_link_roles`] found a listener for.
fn listeners_of(
    roles: std::collections::BTreeMap<String, ListenerLinkRole>,
) -> std::collections::BTreeSet<String> {
    roles
        .into_iter()
        .filter(|(_, role)| role.listener)
        .map(|(link, _)| link)
        .collect()
}

/// Cross-document validation of explicit listener-role declarations.
/// Runs BEFORE [`resolve_listener_links`] so a partial-claim failure
/// is surfaced as a typed `link/...` or `scxml/...` diagnostic rather
/// than silently dropping into the listener-set union.
///
/// Three checks (each NeutralOrDeterministic non_overlap class):
///
/// 1. **Role/trust-class matrix**: deploy declares `role: listener` but
///    `trust_class != session_arming` ⇒
///    `link/role-listener-with-non-session-arming-trust-class`.
/// 2. **Deploy→SCXML partial-claim**: deploy declares `role: listener`
///    but the machine's source SCXML has no `<sce:session-role
///    kind="accept-side"/>` declaration ⇒
///    `link/deploy-role-listener-without-scxml-accept-side-role`.
/// 3. **SCXML→Deploy partial-claim**: SCXML declares `<sce:session-
///    role kind="accept-side"/>` but no deploy link on the matched
///    machine has `role: listener` ⇒
///    `scxml/accept-side-role-without-listener-link`.
///
/// Silent-pass cases (matching the role/trust-class row table):
/// - `(role, trust_class) = (Some(Listener), SessionArming)`
/// - `role = Some(Initiator)` (forward-compat, v1 has no consumer)
/// - `role = None` (legacy fixtures pre-migration; partial-claim
///   discipline applies only when explicit declarations are present)
///
/// Per the staged-migration discipline this validator does NOT require `role: listener`
/// on every `session_arming` link — that promotion waits until
/// every fixture migrates to the explicit-role shape. It requires
/// consistency only among the explicit declarations actually present.
pub fn validate_cross_doc_listener_roles(
    deploy_cfg: &mesh::deploy::DeployConfig,
    scxml_models: &[(std::path::PathBuf, SCXMLModel)],
) -> Result<(), Box<crate::forge::error::ValidationError>> {
    use crate::forge::error::ValidationError;
    use crate::model::SessionRoleKind;
    use mesh::deploy::{LinkRole, TrustClass};

    for device in deploy_cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            // Role/trust-class matrix — runs independently of the SCXML
            // model lookup since it's a deploy-internal check.
            for (link_name, link) in machine.links.iter() {
                if !matches!(link.role, Some(LinkRole::Listener)) {
                    continue;
                }
                let trust_class = link.domain_attrs.as_ref().map(|d| d.trust_class);
                match trust_class {
                    Some(TrustClass::SessionArming) => {
                        // Happy path — role/trust pair matches.
                    }
                    Some(other) => {
                        return Err(Box::new(
                            ValidationError::LinkRoleListenerWithNonSessionArmingTrustClass {
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                                trust_class: other.as_str().to_string(),
                            },
                        ));
                    }
                    None => {
                        // `role: listener` without any `domain_attrs`
                        // block — still a matrix violation. The
                        // `actual` payload echoes the absent trust
                        // tier as `(absent)` so the failure shape is
                        // distinguishable from a present-but-wrong
                        // trust tier.
                        return Err(Box::new(
                            ValidationError::LinkRoleListenerWithNonSessionArmingTrustClass {
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                                trust_class: "(absent)".to_string(),
                            },
                        ));
                    }
                }
            }

            // Cross-doc partial-claim — requires the matching SCXML
            // model to be in this compile call. Silent-skip when the
            // model is absent (mirrors `resolve_listener_links`
            // discipline; the existing cross-doc reassembly + burst
            // validators silent-skip on the same join absence). A child
            // session names no document of its own, so none of the set is
            // its.
            let Some(machine_source) = machine.source_path() else {
                continue;
            };
            let model = scxml_models.iter().find(|(path, _)| {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n == machine_source)
                    || path.to_str().is_some_and(|p| p == machine_source)
            });
            let Some((_, model)) = model else {
                continue;
            };

            let scxml_declares_accept_side = model
                .declared_session_roles
                .contains(&SessionRoleKind::AcceptSide);

            // Direction 1: deploy → SCXML.
            for (link_name, link) in machine.links.iter() {
                let deploy_role_is_listener = matches!(link.role, Some(LinkRole::Listener));
                if deploy_role_is_listener && !scxml_declares_accept_side {
                    return Err(Box::new(
                        ValidationError::LinkDeployRoleListenerWithoutScxmlAcceptSideRole {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                        },
                    ));
                }
            }

            // Direction 2: SCXML → deploy.
            if scxml_declares_accept_side {
                let any_listener_on_machine = machine
                    .links
                    .values()
                    .any(|link| matches!(link.role, Some(LinkRole::Listener)));
                if !any_listener_on_machine {
                    return Err(Box::new(
                        ValidationError::ScxmlAcceptSideRoleWithoutListenerLink {
                            machine: machine_name.clone(),
                            scxml_source: machine_source.to_string(),
                        },
                    ));
                }
            }
        }
    }
    Ok(())
}

/// `cpp_type` / `kotlin_type` / etc. helpers.
///
/// Mirrors the field enumeration used by
/// [`validate_bounded_collection_cross_refs`]'s `collection/index-by-
/// field-missing` axis (codec: `fields[].id` → `fields[].sce_type`;
/// procedure: `inputs[].id ⊕ internals[].id` → `*.sce_type`). The
/// cross-resolution validator guarantees the field exists on the
/// element-type before this helper runs from the orchestrator
/// populator, so a `None` return here would imply the model layout
/// changed since validation — unreachable on a healthy build.
/// Item C7 keyexpr support: the element-type's full
/// `(field_id, SceType, length_field)` schema, in declaration order.
/// Mirrors [`extract_bounded_collection_index_field_sce_type`] but returns
/// every field rather than one named axis, so an algorithm iterating the
/// BC can type each `entry.<field>` access.
///
/// The third tuple slot is the codec field's **explicit** `length_field`
/// (the `sce:length-field` source), carried so the C11 borrowed-bytes-view
/// projection references the *actual* length sibling rather than
/// guessing `<field>_len`. `None` for a procedure field, or for a codec
/// field with no length reference (a tail / fixed `bytes` field, whose C11
/// length sibling the codec emit auto-names `<field>_len` — there the
/// convention is structurally guaranteed, so `None` is a faithful signal
/// to use it). Same element-doc admission as the single-field extractor
/// (codec / procedure only — the element-type candidate map holds no other
/// kind).
fn extract_bounded_collection_element_field_sce_types(
    element_doc: &forge::model::ForgeDocument,
) -> ElementFieldSchema {
    use forge::model::ForgeDocument;
    match element_doc {
        ForgeDocument::Codec(codec) => codec
            .fields
            .iter()
            .map(|f| {
                (
                    f.id.clone(),
                    f.sce_type.clone(),
                    f.length_field().map(str::to_string),
                )
            })
            .collect(),
        ForgeDocument::Procedure(proc) => proc
            .inputs
            .iter()
            .chain(proc.internals.iter())
            .map(|f| (f.id.clone(), f.sce_type.clone(), None))
            .collect(),
        _ => Vec::new(),
    }
}

/// The bound an element document states of each of its byte and text fields,
/// by id ([`forge::generator::CollectionElement::bounds`]). A codec field's is
/// its protocol's ([`forge::model::CodecField::bound`]), named by the limit its
/// `sce:max-size` names where that is what bounds it, and not the width of the
/// field that carries its length; a procedure's byte field's is the slot it is
/// stored in ([`forge::limits::resolve_bytes_max`]). A field its document
/// bounds by nothing has none, a procedure's text among them.
fn extract_bounded_collection_element_field_bounds(
    element_doc: &forge::model::ForgeDocument,
) -> std::collections::BTreeMap<String, forge::value_type::Bound> {
    use forge::model::{ForgeDocument, SceType};
    use forge::value_type::Bound;
    match element_doc {
        ForgeDocument::Codec(codec) => codec
            .fields
            .iter()
            .filter(|f| matches!(f.sce_type, SceType::String | SceType::Bytes))
            .filter_map(|f| {
                let max = u32::try_from(f.bound(&codec.fields)?).ok()?;
                let declared = f.declared_bound() == Some(u64::from(max));
                let bound = match f.max_size_limit.as_deref() {
                    Some(limit) if declared => Bound::named(limit, max),
                    _ => Bound::of(max),
                };
                Some((f.id.clone(), bound))
            })
            .collect(),
        ForgeDocument::Procedure(proc) => proc
            .inputs
            .iter()
            .chain(proc.internals.iter())
            .filter(|f| matches!(f.sce_type, SceType::Bytes))
            .map(|f| {
                let max = forge::limits::resolve_bytes_max(f.max_size);
                (f.id.clone(), Bound::of(max))
            })
            .collect(),
        _ => std::collections::BTreeMap::new(),
    }
}

/// What the backend of a compile makes of a codec a document holds as its
/// element: whether it prints the codec from its encode plan (docs/adr/0081),
/// and on Go what a reader knows of the printed codec.
struct PrintedElement {
    pub printed: bool,
    pub go: Option<forge::generator::PrintedCodec>,
}

/// [`PrintedElement`] of the codec at `path` on a `language` compile, read as
/// `compile_forge_file` reads the codec, its imports resolved. The one decision
/// a document set makes of each element it holds and the import of a
/// collection makes of the element an algorithm walks ([`collection_element`]),
/// so the two cannot answer apart. A document that is not a codec is printed by
/// no backend.
fn printed_element(
    path: &Path,
    language: generator::Language,
    options: &ForgeCompileOptions,
) -> Result<PrintedElement, CompileError> {
    let go = if language == generator::Language::Go {
        read_codec_file_as(
            path,
            &[],
            options,
            generator::Language::Go,
            |model, imports, _| forge::generator::go_codec_printed_reads(&model, imports),
        )?
        .flatten()
    } else {
        None
    };
    let printed = match language {
        generator::Language::Cpp => cpp_codec_printed_file(path, &[], options)?,
        generator::Language::Swift => swift_codec_printed_file(path, &[], options)?,
        generator::Language::Python => python_codec_printed_file(path, &[], options)?,
        generator::Language::Kotlin => kotlin_codec_printed_file(path, &[], options)?,
        generator::Language::C11 => c11_codec_printed_file(path, &[], options)?,
        generator::Language::Go => Some(go.is_some()),
        generator::Language::Rust => None,
    }
    .unwrap_or(false);
    Ok(PrintedElement { printed, go })
}

/// The element the bounded collection `collection`, read from
/// `collection_path`, holds, as an algorithm that walks it on a `language`
/// compile reads each item: the element's own document, read where the
/// collection names it ([`forge::import_source::ImportSource::read_element`]).
///
/// A document's generated code is a function of the document and of what its
/// imports reach, and of nothing else, so the element is read here, at the
/// import every route resolves the same way, and never taken from the other
/// documents a run happens to be given: a single document and a document set
/// that holds it read the same element and type each item alike.
///
/// `None` when no document is there, or the one there is not the codec or the
/// procedure of that name a collection holds; an item over the collection is
/// then an open record, on every route alike. A document set refuses such a
/// collection itself (`collection/element-type-not-a-kind`).
fn collection_element(
    collection_path: &Path,
    collection: &forge::model::BoundedCollectionModel,
    language: generator::Language,
    options: &ForgeCompileOptions,
) -> Result<Option<forge::generator::CollectionElement>, CompileError> {
    let dir = collection_path.parent().unwrap_or_else(|| Path::new("."));
    let imported = forge::import_source::imported_element(dir, &collection.element_type).map_err(
        |failure| {
            failure.located(|e| {
                forge::error::Located::new(
                    forge::error::ForgeError::from(e),
                    collection_path.display().to_string(),
                    None,
                    None,
                )
            })
        },
    )?;
    let Some(forge::import_source::Imported {
        source,
        parsed: Some(parsed),
    }) = imported
    else {
        return Ok(None);
    };
    if parsed.document.name() != collection.element_type.as_str() {
        return Ok(None);
    }
    let printed = match &parsed.document {
        forge::model::ForgeDocument::Codec(_) => printed_element(&source.path, language, options)?,
        forge::model::ForgeDocument::Procedure(_) => PrintedElement {
            printed: false,
            go: None,
        },
        _ => return Ok(None),
    };
    // The element names its enums by its own aliases; a field is told to be of
    // one by the enum's document, which each algorithm that walks the
    // collection names by the alias it imports it under.
    let base = source.path.parent().unwrap_or(dir);
    let mut fields = extract_bounded_collection_element_field_sce_types(&parsed.document);
    for (_, ty, _) in &mut fields {
        *ty = ty.naming_enum(&|alias| {
            enum_identity_or_words(&parsed.imports, base, alias, &collection.element_type)
        });
    }
    Ok(Some(forge::generator::CollectionElement {
        fields,
        bounds: extract_bounded_collection_element_field_bounds(&parsed.document),
        by_accessor: printed.printed
            && matches!(
                language,
                generator::Language::Cpp | generator::Language::Kotlin
            ),
        go: printed.go,
        path: source.path,
    }))
}

fn extract_bounded_collection_index_field_sce_type(
    element_doc: &forge::model::ForgeDocument,
    field: &str,
) -> Option<forge::model::SceType> {
    use forge::model::ForgeDocument;
    match element_doc {
        ForgeDocument::Codec(codec) => codec
            .fields
            .iter()
            .find(|f| f.id == field)
            .map(|f| f.sce_type.clone()),
        ForgeDocument::Procedure(proc) => proc
            .inputs
            .iter()
            .chain(proc.internals.iter())
            .find(|f| f.id == field)
            .map(|f| f.sce_type.clone()),
        // Element-type candidate map admits only codec / procedure
        // docs (pass-1 in `compile_scxml_with_imports`); other kinds
        // do not appear here. The validator above also rejects them
        // ahead of codegen via `collection/element-type-not-a-kind`.
        _ => None,
    }
}

/// SCE Protocol-Synthesis RFC §synth-5-L C6 Atomic β (Q1 user direction
/// 2026-05-13: separate forge-doc map for codec/procedure
/// element-type candidates; Q2 user direction: build-wide cross-doc
/// scan for atomic intrinsic imports). Four failure axes of the bounded
/// collection's contract in §synth-5-L:
///
/// * `collection/element-type-not-a-kind` — body text of
///   `<sce:element-type>NAME` does not resolve in `element_type_candidates`
///   (the orchestrator-assembled `HashMap<String, ForgeDocument>` of
///   codec + procedure docs only). Closed candidate list rides
///   `Fix::ReplaceOneOf`.
/// * `collection/index-by-field-missing` — `<sce:index-by field=\"X\"/>`
///   names a field absent from the resolved element-type's struct.
///   The fields are the element document's
///   [`forge::model::ForgeDocument::record_fields`].
/// * `collection/ordering-sorted-index-not-orderable` — the collection is
///   under `<sce:ordering>sorted-by(index-by)</sce:ordering>` and its index
///   field is of a type the backends do not order alike
///   ([`forge::model::SceType::is_ordered_alike_on_every_backend`]). Runs
///   after the index-by field resolves; the closed candidate list of the
///   element's integer and enumeration fields rides `Fix::ReplaceOneOf`.
/// * `collection/multi-writer-without-atomics` — `<sce:concurrency>`
///   declared as `multi-writer` while the build's aggregated
///   `externs` slice contains no entry whose registry-
///   resolved purpose starts with `\"atomic-\"`. The §synth-5-I
///   baseline registry tags `atomic-load` / `atomic-store` /
///   `atomic-cas-*` / `atomic-fetch-*` uniformly via the
///   [`forge::intrinsic_registry::Symbol::purpose`] field, so a single
///   prefix scan covers the entire family.
///
/// Element-type resolution runs first (suffix-then-owner mirror of
/// [`validate_worker_outbox_references`]); index-by enumeration only
/// fires when element-type resolves to a candidate. Multi-writer runs
/// independently — it does not depend on element-type resolving
/// because the spec contract is "atomic imports must exist in the
/// build" regardless of whether the element type is well-formed.
///
/// The one-error-at-a-time wire policy means a doc with both an
/// unknown element-type and a missing index-by field surfaces only
/// the element-type failure on the first build cycle. After the
/// element-type is fixed, the next build cycle catches the index-by
/// field. Multi-writer is reported separately when the BC's
/// `concurrency` mode is `MultiWriter` and the atomic-import surface
/// is empty.
///
/// Called by [`compile_scxml_with_imports`] in pass-2 (after pass-1
/// captures the parsed forge docs and aggregates externs) and before
/// pass-3 codegen so a failing build fails early. Empty
/// `bounded_collections` returns Ok with no work — the orchestrator
/// callsite is a no-op for builds without any BC docs.
fn validate_bounded_collection_cross_refs(
    bounded_collections: &[(String, forge::model::BoundedCollectionModel)],
    element_type_candidates: &std::collections::HashMap<String, forge::model::ForgeDocument>,
    externs: &[forge::model::ExternDeclaration],
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::{CollectionOrdering, ConcurrencyMode};

    // Pre-compute the sorted closed candidate set once (used by both
    // element-type-not-a-kind and the index-by validator that depends
    // on element-type resolution). The map iteration order is
    // unspecified, so we sort on every call — the cost is bounded by
    // the number of codec + procedure docs in the build (typically
    // <50) and keeps the wire payload deterministic.
    let mut element_type_names: Vec<String> = element_type_candidates.keys().cloned().collect();
    element_type_names.sort();

    // Pre-compute the build-wide atomic-import surface answer once —
    // every BC checks against the same global slice. The §synth-5-I
    // baseline registry tags load/store/cas-weak/cas-strong/fetch
    // uniformly via `purpose: "atomic-<op>"`, so a single prefix scan
    // covers the entire family. Symbols absent from the baseline
    // registry (would-be plugin extensions) are silently skipped — a
    // plugin author who wires an atomic-family symbol still benefits
    // from declaring the appropriate purpose tag at registry merge
    // time per the §synth-5-I plugin loader contract.
    let build_has_atomic_import = externs.iter().any(|decl| {
        forge::intrinsic_registry::lookup_symbol(&decl.name)
            .is_some_and(|sym| sym.purpose.starts_with("atomic-"))
    });

    for (diag_label, bc) in bounded_collections {
        // ── Element-type kind resolution axis ──
        match element_type_candidates.get(bc.element_type.as_str()) {
            Some(doc) => {
                // ── Index-by field enumeration axis (runs only when
                //    element-type resolves; otherwise the user must
                //    fix element-type first per one-error-at-a-time
                //    wire policy). ──
                if let Some(field) = bc.index_by.as_ref() {
                    // `element_type_candidates` holds only codec and
                    // procedure documents (pass-1 of
                    // `compile_scxml_with_imports`), and both are records.
                    let Some(fields) = doc.record_fields() else {
                        continue;
                    };
                    let element_kind = doc.kind().to_string();
                    let Some(field_type) = fields
                        .iter()
                        .find(|(name, _)| name == field)
                        .map(|(_, ty)| ty.clone())
                    else {
                        let mut field_candidates: Vec<String> =
                            fields.into_iter().map(|(name, _)| name).collect();
                        field_candidates.sort();
                        return Err(Located::new(
                            ValidationError::CollectionIndexByFieldMissing {
                                collection_name: bc.name.clone(),
                                field: field.clone(),
                                element_type: bc.element_type.clone(),
                                element_kind,
                                candidates: field_candidates,
                            }
                            .into(),
                            diag_label.clone(),
                            None,
                            None,
                        ));
                    };
                    // ── Sorted-key axis: a sorted collection is walked in
                    //    ascending order of its index field, which only an
                    //    integer and an enumeration's value are ordered
                    //    alike on every backend. ──
                    if matches!(bc.ordering, CollectionOrdering::SortedByIndex)
                        && !field_type.is_ordered_alike_on_every_backend()
                    {
                        let mut orderable: Vec<String> = fields
                            .into_iter()
                            .filter(|(_, ty)| ty.is_ordered_alike_on_every_backend())
                            .map(|(name, _)| name)
                            .collect();
                        orderable.sort();
                        return Err(Located::new(
                            ValidationError::CollectionOrderingSortedIndexNotOrderable {
                                collection_name: bc.name.clone(),
                                field: field.clone(),
                                field_type: field_type.as_attr(),
                                element_type: bc.element_type.clone(),
                                candidates: orderable,
                            }
                            .into(),
                            diag_label.clone(),
                            None,
                            None,
                        ));
                    }
                }
            }
            None => {
                return Err(Located::new(
                    ValidationError::CollectionElementTypeNotAKind {
                        collection_name: bc.name.clone(),
                        element_type: bc.element_type.clone(),
                        candidates: element_type_names.clone(),
                    }
                    .into(),
                    diag_label.clone(),
                    None,
                    None,
                ));
            }
        }

        // ── Multi-writer atomic-import surface axis ──
        if matches!(bc.concurrency, ConcurrencyMode::MultiWriter) && !build_has_atomic_import {
            return Err(Located::new(
                ValidationError::CollectionMultiWriterWithoutAtomics {
                    collection_name: bc.name.clone(),
                }
                .into(),
                diag_label.clone(),
                None,
                None,
            ));
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-P — the queue's reference to another
/// document, which only the whole build can judge:
/// `queue/element-type-not-a-kind`, `<sce:element-type>` does not name a
/// codec or procedure document in the build. The candidates are the same map
/// the bounded-collection pass reads, so a name that is an element there is
/// an element here. The closed list rides `Fix::ReplaceOneOf`.
///
/// Nothing else of the element is judged here, whatever the storage mode: an
/// intrusive queue links nodes its runtime defines and holds the element as
/// the node's value (ADR 0088), so the element declares no link.
///
/// The refusal is placed on the element-type row, so a consumer applying the
/// fix edits the right line. An empty `queues` is a no-op, which is every
/// build with no queue document.
fn validate_queue_cross_refs(
    queues: &[(String, forge::model::QueueModel)],
    element_type_candidates: &std::collections::HashMap<String, forge::model::ForgeDocument>,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};

    let mut element_type_names: Vec<String> = element_type_candidates.keys().cloned().collect();
    element_type_names.sort();

    for (diag_label, queue) in queues {
        if !element_type_candidates.contains_key(queue.element_type.as_str()) {
            return Err(Located::new(
                ValidationError::QueueElementTypeNotAKind {
                    queue_name: queue.name.clone(),
                    element_type: queue.element_type.clone(),
                    candidates: element_type_names.clone(),
                }
                .into(),
                diag_label.clone(),
                queue.element_type_line,
                None,
            ));
        }
    }
    Ok(())
}

/// ADR 0062 §3 — the broadcast log's reference to another document, which only
/// the whole build can judge: `broadcast-log/element-type-not-a-kind`,
/// `<sce:element-type>` does not name a codec or procedure document in the
/// build. The candidates are the same map the bounded-collection and queue
/// passes read, so a name that is an element there is an element here. The
/// closed list rides `Fix::ReplaceOneOf`, and the refusal is placed on the
/// element-type row. An empty `logs` is a no-op, which is every build with no
/// broadcast-log document.
///
/// `broadcast-log/element-size-unbounded` is raised here too, on the same row,
/// once the element resolves: a slot holds the element's wire bytes as a fixed
/// number of words (ADR 0062, section 4), so the element needs the largest
/// encoded size that [`forge::codec_size::largest_encoded_bytes`] gives, and a
/// document with none is refused with the reason it gives. The check reads the
/// documents and no language, so it holds for every language and for `check`.
/// `element_import_sources` is each element document's own imports and directory,
/// which the size of an embedded body, a list entry or a variant arm is read
/// through.
///
/// What it reads is returned, by log name, so that the number is computed once
/// and the render is handed the very number the refusal judged: the largest
/// encoded size, and the facts of the element's codec that each language's
/// template judges ([`broadcast_log_element_facts`]).
fn validate_broadcast_log_cross_refs(
    logs: &[(String, forge::model::BroadcastLogModel)],
    element_type_candidates: &std::collections::HashMap<String, forge::model::ForgeDocument>,
    element_import_sources: &std::collections::HashMap<
        String,
        (Vec<forge::model::ForgeImport>, PathBuf),
    >,
) -> Result<
    std::collections::HashMap<String, BroadcastLogElement>,
    forge::error::Located<forge::error::ForgeError>,
> {
    use forge::error::{Located, ValidationError};

    let mut element_type_names: Vec<String> = element_type_candidates.keys().cloned().collect();
    element_type_names.sort();

    let mut elements = std::collections::HashMap::new();
    for (diag_label, log) in logs {
        let Some(element) = element_type_candidates.get(log.element_type.as_str()) else {
            return Err(Located::new(
                ValidationError::BroadcastLogElementTypeNotAKind {
                    log_name: log.name.clone(),
                    element_type: log.element_type.clone(),
                    candidates: element_type_names.clone(),
                }
                .into(),
                diag_label.clone(),
                log.element_type_line,
                None,
            ));
        };
        let (bound, facts) = match element {
            forge::model::ForgeDocument::Codec(codec) => {
                // A codec with no recorded sources has no imports to resolve.
                let (imports, base_dir) = element_import_sources
                    .get(log.element_type.as_str())
                    .map_or((&[][..], Path::new(".")), |(imports, base_dir)| {
                        (imports.as_slice(), base_dir.as_path())
                    });
                let sized = sized_codec(codec, imports, base_dir, &mut HashSet::new());
                (
                    forge::codec_size::largest_encoded_bytes(&sized),
                    // An input the element says in some values only stays the
                    // caller's where the value says nothing: a log stores a flag
                    // for every element.
                    broadcast_log_element_facts(
                        codec,
                        imports,
                        base_dir,
                        codec_says_inputs_by_extent(codec, imports, base_dir, &mut HashSet::new()),
                    ),
                )
            }
            other => (
                Err(forge::codec_size::Unbounded::no_wire_form(other.kind())),
                BroadcastLogElementFacts::default(),
            ),
        };
        match bound {
            Ok(max_bytes) => {
                elements.insert(log.name.clone(), BroadcastLogElement { max_bytes, facts });
            }
            Err(unbounded) => {
                return Err(Located::new(
                    ValidationError::BroadcastLogElementSizeUnbounded {
                        log_name: log.name.clone(),
                        element_type: log.element_type.clone(),
                        element_kind: element.kind().to_string(),
                        reason: unbounded.to_string(),
                    }
                    .into(),
                    diag_label.clone(),
                    log.element_type_line,
                    None,
                ));
            }
        }
    }
    Ok(elements)
}

/// RFC §synth-5-P *Migration* (the worker) — the queue a worker names as its
/// inbox must declare `consumers` `one`: a worker is the only context that pops
/// its inbox, and a `many`-consumer queue is a different contract with an
/// algorithm (and a cost) chosen for it.
///
/// Reads the enriched import context, where `validate_and_enrich_imports` has
/// recorded the imported queue's cardinality, so it runs after enrichment.
/// Silent-skip on a non-Worker document, and on an alias that is not among the
/// imports (that is `worker/inbox-ref-unknown`, judged by
/// [`validate_worker_cross_refs`]).
fn validate_worker_inbox_queue(
    doc: &forge::model::ForgeDocument,
    import_ctx: &[forge::generator::ImportContext],
    importing_doc: &str,
) -> Result<(), forge::error::Located<forge::error::ForgeError>> {
    use forge::error::{Located, ValidationError};
    use forge::model::ForgeDocument;

    let worker = match doc {
        ForgeDocument::Worker(w) => w,
        _ => return Ok(()),
    };
    let Some(queue) = import_ctx
        .iter()
        .find(|i| i.alias == worker.inbox.queue_ref && i.kind == "queue")
    else {
        return Ok(());
    };
    if queue.queue_consumers_many {
        return Err(Located::new(
            ValidationError::WorkerInboxQueueNotSingleConsumer {
                worker_name: worker.name.clone(),
                queue_alias: queue.alias.clone(),
                queue_name: queue.document_name.clone(),
            }
            .into(),
            importing_doc,
            None,
            None,
        ));
    }
    Ok(())
}

/// The whole signature of an imported algorithm whose slots are not all
/// scalars — what another algorithm's body calls it through (SCE_FORGE.md
/// §4.12): a record slot, an optional slot (docs/adr/0055) and a union
/// parameter (docs/adr/0092, "Decided while handing a union from one algorithm
/// to another"). `Ok(None)` for an algorithm of scalar slots alone, which its
/// scalar signature carries. `Err` names the first slot another algorithm
/// cannot fill, in the words of [`discover_stateless_signature`]'s host-only
/// reason ("takes `list<int64>` `xs`", "returns union:Shape"), which then
/// refuses its call: a list slot on a backend not in
/// [`forge::codegen_matrix::ALGORITHM_LIST_CALL_BACKENDS`], where only a host
/// would fill it; a union return,
/// which no place of an algorithm takes whole; and a record or a union whose
/// document the callee cannot resolve (the callee's own compilation reports
/// that).
fn algorithm_record_slots(
    am: &forge::model::AlgorithmModel,
    callee_imports: &[forge::model::ForgeImport],
    callee_base: &Path,
    language: generator::Language,
) -> Result<Option<forge::generator::AlgorithmSlots>, String> {
    use forge::generator::{AlgorithmSlots, CalleeSlot};
    use forge::model::AlgorithmValueType;
    // The schema the callee's import `alias` names, and the payload type it is
    // spelled as on `language`: read from where the callee reads it.
    let schema = |alias: &str| -> Option<(forge::types::RecordId, String)> {
        let imp = callee_imports
            .iter()
            .find(|i| i.alias == alias && matches!(i.kind, forge::model::ForgeKind::EventSchema))?;
        let crate::forge::import_source::Imported { source, parsed } =
            crate::forge::import_source::imported(callee_base, imp).ok()?;
        let parsed = parsed?;
        let forge::model::ForgeDocument::EventSchema(sm) = &parsed.document else {
            return None;
        };
        // docs/adr/0086, sections 16.3 and 16.12: a Rust or a C++ record that
        // holds a collection is named in the storage of the algorithm that
        // holds it.
        let holds =
            forge::schema_unit_type::record_holds_storage(&forge::import_source::scoped_record(
                &source,
                sm,
                &parsed.imports,
                source.path.parent().unwrap_or(callee_base),
            ));
        Some((
            forge::types::RecordId::intern(&source.identity(), &sm.name),
            format!(
                "{}{}",
                forge::generator::event_schema_payload_type(&sm.name, language),
                forge::schema_unit_type::algorithm_storage_arguments(language, holds)
            ),
        ))
    };
    // The union document the callee's import `alias` names, by its identity, read
    // from where the callee reads it: what a union argument is held to.
    let union = |alias: &str| -> Option<forge::types::UnionParam> {
        let imp = callee_imports
            .iter()
            .find(|i| i.alias == alias && matches!(i.kind, forge::model::ForgeKind::Union))?;
        let crate::forge::import_source::Imported { source, parsed } =
            crate::forge::import_source::imported(callee_base, imp).ok()?;
        let parsed = parsed?;
        let forge::model::ForgeDocument::Union(um) = &parsed.document else {
            return None;
        };
        Some(forge::types::UnionParam {
            identity: source.identity(),
            document: um.name.clone(),
        })
    };
    // A list slot, on a backend that hands a list from one algorithm to another
    // ([`forge::codegen_matrix::ALGORITHM_LIST_CALL_BACKENDS`]): its element,
    // every bound in it stated, and, for a return, its `returns-max-size`, read
    // in the callee's own scope, which a list the caller lends or takes is held
    // to. A parameter is a view of the list it is lent (SCE_FORGE.md §4.12),
    // and the bound it states is the most that list holds (docs/adr/0169,
    // D2.4), set below where the parameter is read. Read once, for a callee
    // with a list slot.
    let lists_cross = forge::codegen_matrix::ALGORITHM_LIST_CALL_BACKENDS.contains(&language);
    let has_list = am
        .signature
        .params
        .iter()
        .map(|p| &p.sce_type)
        .chain(am.signature.return_type.as_ref())
        .any(|t| t.list_elem().is_some());
    let list_scope = (lists_cross && has_list)
        .then(|| forge::import_source::type_scope(callee_imports, callee_base));
    let list = |ty: &AlgorithmValueType, param: bool| -> Option<forge::types::ListParam> {
        let scope = list_scope.as_ref()?;
        let elem = ty.list_elem()?.clone().bounded().ok()?;
        let returned = if param {
            None
        } else {
            Some(match ty.stated_outer_bound() {
                Some(bound) => bound.clone(),
                None => forge::value_type::Bound::of(am.signature.returns_max_size()?),
            })
        };
        let mut slot = forge::types::ListParam {
            elem,
            returned,
            taken: None,
            written: ty.as_attr(),
            scope: scope.clone(),
        };
        if let Some(whole) = slot.returned_type() {
            slot.written = whole.to_string();
        }
        Some(slot)
    };
    // The slot `ty` is to another algorithm's call, a parameter when `param`;
    // `None` for one no such call fills.
    let slot = |ty: &AlgorithmValueType, param: bool| -> Option<CalleeSlot> {
        match ty {
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. } => ty.scalar().cloned().map(CalleeSlot::Scalar),
            AlgorithmValueType::Optional { elem } => match (elem.scalar(), elem.record_alias()) {
                // An optional slot over a scalar (docs/adr/0055): the value of an
                // enum in one is held to its enum by `algorithm_enum_slots`.
                (Some(t), _) => Some(CalleeSlot::Optional(t.clone())),
                // An optional record, of the schema the callee names.
                (None, Some(alias)) => {
                    schema(alias).map(|(id, _)| CalleeSlot::OptionalRecord { id })
                }
                (None, None) => None,
            },
            // A union parameter is handed the name of a union the caller holds of
            // the document the callee names (docs/adr/0092, "Decided while
            // handing a union from one algorithm to another"). A union return is
            // no slot of such a call: no place of an algorithm takes whole a
            // union a call answers, so the callee is called by a host alone.
            AlgorithmValueType::Union { alias } if param => union(alias).map(CalleeSlot::Union),
            // A list is lent to a parameter and taken whole from a return on a
            // backend that hands one across; on every other backend only a
            // host fills it.
            AlgorithmValueType::List { .. } => {
                list(ty, param).map(|slot| CalleeSlot::List(Box::new(slot)))
            }
            // No algorithm's slot holds a map yet (docs/adr/0108, D10): the
            // callee's own document is refused where its slot is read.
            AlgorithmValueType::Union { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => None,
            // docs/adr/0166, D5: a generic is called as its instances, whose
            // slots are of concrete types; a parameter holds no slot here.
            AlgorithmValueType::Param { .. } => None,
            AlgorithmValueType::Record { alias } => {
                schema(alias).map(|(id, qualified_type)| CalleeSlot::Record { id, qualified_type })
            }
        }
    };
    let sig = &am.signature;
    // A slot no scalar signature says: a record, a value that may be absent, a
    // union and a list.
    let beyond_scalars = |t: &AlgorithmValueType| {
        t.record_alias().is_some()
            || t.optional_elem().is_some()
            || t.union_alias().is_some()
            || t.list_elem().is_some()
    };
    let beyond = sig.params.iter().any(|p| beyond_scalars(&p.sce_type))
        || sig.return_type.as_ref().is_some_and(beyond_scalars);
    if !beyond {
        return Ok(None);
    }
    let params = sig
        .params
        .iter()
        .map(|p| {
            let mut filled = slot(&p.sce_type, true)
                .ok_or_else(|| format!("takes {} `{}`", p.sce_type.as_attr(), p.name));
            // The list lent to a list parameter is held to the bound the
            // parameter states (docs/adr/0169, D2.4).
            if let Ok(CalleeSlot::List(list)) = &mut filled {
                list.taken = p.bound.clone();
            }
            filled
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ret = sig
        .return_type
        .as_ref()
        .map(|t| slot(t, false).ok_or_else(|| format!("returns {}", t.as_attr())))
        .transpose()?;
    Ok(Some(AlgorithmSlots { params, ret }))
}

/// The fields of the schema `full` that hold a list of numbers, `bool`s or
/// records, each as an algorithm's record parameter holds it, when every other
/// field is one entry ([`forge::generator::RecordListField`], docs/adr/0086,
/// section 7.3). A record element is named by its schema's identity, read from
/// `scoped`, the record as its own document's imports name its types: the alias
/// the schema writes means nothing in the algorithm that reads the list. `None`
/// for a schema with no such field, and for one with a field that is none of
/// these, which no algorithm holds in a record yet.
fn listed_record_fields(
    full: &forge::model::EventSchemaModel,
    scoped: Option<&forge::value_type::ScopedRecord>,
) -> Option<Vec<forge::generator::RecordListField>> {
    use forge::generator::RecordListElem;
    use forge::value_type::ValueType;
    let mut lists = Vec::new();
    for field in &full.fields {
        if field.entry_field().is_ok() {
            continue;
        }
        let ValueType::List { elem, .. } = &field.sce_type else {
            return None;
        };
        let elem = match &**elem {
            ValueType::Scalar(scalar)
                if forge::model::AlgorithmValueType::list_elem_admitted(scalar) =>
            {
                RecordListElem::Scalar(scalar.clone())
            }
            ValueType::Record { alias } => {
                let record = scoped?.scope.records.get(alias)?;
                RecordListElem::Record(forge::types::RecordId::intern(
                    &record.identity,
                    &record.name,
                ))
            }
            _ => return None,
        };
        lists.push(forge::generator::RecordListField {
            id: field.id.clone(),
            elem,
            ty: field.sce_type.clone(),
        });
    }
    (!lists.is_empty()).then_some(lists)
}

/// The refusal of a record whose schema `schema` holds the list fields
/// `listed` by an algorithm of `language`, a backend that holds no such record
/// yet ([`forge::codegen_matrix::ALGORITHM_LISTED_RECORD_BACKENDS`]): the
/// field and its type, and the backends that hold one.
fn listed_record_unlowered(
    schema: &str,
    listed: &[forge::generator::RecordListField],
    language: generator::Language,
) -> String {
    let lowered: Vec<&str> = forge::codegen_matrix::ALGORITHM_LISTED_RECORD_BACKENDS
        .iter()
        .map(|backend| backend.canonical_name())
        .collect();
    let field = listed.first().map_or_else(String::new, |field| {
        format!(" `{}` ({})", field.id, field.ty)
    });
    format!(
        "{schema}: the field{field} holds a list, and an algorithm holds a record that holds \
         a list on {} alone; no {} algorithm holds one yet (docs/adr/0086, section 7.3)",
        lowered.join(", "),
        language.canonical_name()
    )
}

/// The identity of the enum document the document `owner` names `alias`, read from
/// its own imports (`imports`, written relative to `base`). A document that cannot be
/// read has no identity to compare: it is named for its owner, in words no alias of
/// another document can equal.
fn enum_identity_or_words(
    imports: &[forge::model::ForgeImport],
    base: &Path,
    alias: &str,
    owner: &str,
) -> String {
    forge::static_imports::enum_identity(imports, base, alias)
        .unwrap_or_else(|| format!("the enum `{alias}` of `{owner}`"))
}

/// The name the importing document, which imports each enum document of `own_enums`
/// by alias and identity, has for the enum document of `identity`: its alias, or the
/// identity where it imports none of it, which no alias equals.
fn enum_named_for(identity: &str, own_enums: &[(String, String)]) -> String {
    own_enums
        .iter()
        .find(|(_, own)| own == identity)
        .map_or_else(|| identity.to_string(), |(alias, _)| alias.clone())
}

/// The enum each slot of the imported algorithm `am` holds, named as the importing
/// document names it ([`forge::generator::CalleeEnumSlots`]): `own_enums` is each
/// enum document the importer imports, by alias and identity, and the callee's own
/// enum imports are read from `callee_base`, where the callee reads them. `None`
/// for an algorithm none of whose slots holds a value of an enum. A slot of
/// `optional<enum:…>` holds one, and says it may be absent (docs/adr/0055).
fn algorithm_enum_slots(
    am: &forge::model::AlgorithmModel,
    callee_imports: &[forge::model::ForgeImport],
    callee_base: &Path,
    own_enums: &[(String, String)],
) -> Option<forge::generator::CalleeEnumSlots> {
    let held = |ty: &forge::model::AlgorithmValueType| -> Option<forge::generator::CalleeEnum> {
        let (scalar, optional) = match ty.optional_elem() {
            Some(elem) => (elem.scalar()?, true),
            None => (ty.scalar()?, false),
        };
        let forge::model::SceType::Enum(reference) = scalar else {
            return None;
        };
        let identity =
            enum_identity_or_words(callee_imports, callee_base, &reference.alias, &am.name);
        Some(forge::generator::CalleeEnum {
            alias: enum_named_for(&identity, own_enums),
            optional,
        })
    };
    let slots = forge::generator::CalleeEnumSlots {
        params: am
            .signature
            .params
            .iter()
            .map(|p| held(&p.sce_type))
            .collect(),
        ret: am.signature.return_type.as_ref().and_then(held),
    };
    (slots.ret.is_some() || slots.params.iter().any(Option::is_some)).then_some(slots)
}

/// Discover member method signatures for a stateful import.
///
/// Returns `(method_name, param_types, return_type)` triples. Only instance
/// methods appear here — static factory methods like `decode(raw)` are
/// type-level calls invoked as `TypeName.decode(...)`, not `alias.decode(...)`,
/// so they are not member methods on the imported alias.
///
/// Match is exhaustive over every `ForgeDocument` variant so that adding a
/// new kind to the model forces a compile error here, ruling out the
/// silently-broken case where a new stateful kind exposes methods that the
/// type inference pipeline does not know about. Stateless kinds (transform,
/// condition, lookup, interpolation) never reach this function via the
/// caller's `is_stateful` gate but are listed for the same exhaustiveness
/// guarantee — they return an empty Vec.
fn discover_stateful_member_methods(
    doc: &forge::model::ForgeDocument,
) -> Vec<(String, Vec<forge::model::SceType>, forge::model::SceType)> {
    use forge::model::{ForgeDocument, SceType};
    match doc {
        // Statechart never reaches forge codegen — SCXML pipeline owns it.
        ForgeDocument::Statechart(_) => unreachable!(
            "discover_stateful_member_methods called on Statechart — only forge \
             pipeline reaches this helper (see `classify_document`)"
        ),
        ForgeDocument::Codec(_) => vec![("encode".to_string(), vec![], SceType::Bytes)],
        ForgeDocument::Filter(m) => vec![(
            "update".to_string(),
            vec![m.input.sce_type.clone()],
            m.output.sce_type.clone(),
        )],
        // Stateful kinds whose method APIs are not yet imported by any
        // conformance fixture. Each returns an empty Vec until the first
        // load-bearing consumer lands; the comment lists the methods that
        // would belong here so the next contributor extends rather than
        // re-discovers them.
        // - Validator: validate(args) → ValidationResult
        // - Procedure: execute(handler, args) → ProcedureRunResult
        // - Observer:  update(args) → ()
        // - Timer:     fire() → ()
        // - Link (RFC §synth-5-C): rx() → Option<RxFrame>, tx(&[u8]) → Result<(), LinkError>
        // - Worker (RFC §synth-5-D): inbox.try_push(T) → bool, inbox.try_pop() → Option<T>
        //   (the worker codegen emits the producer/consumer split; method names
        //   firm up alongside the template's `Producer<T,N>`/`Consumer<T,N>`
        //   API surface).
        ForgeDocument::Validator(_)
        | ForgeDocument::Procedure(_)
        | ForgeDocument::Observer(_)
        | ForgeDocument::Timer(_)
        | ForgeDocument::Link(_)
        | ForgeDocument::BufferPool(_)
        | ForgeDocument::Worker(_)
        // RFC §synth-5-L BoundedCollection: methods insert/remove/get/
        // find_by_index/iter/len/capacity per §synth-5-L are
        // emitted by the bounded-collection codegen. Until the first
        // `<sce:call alias.insert(...)>` consumer surfaces, member
        // method discovery returns empty.
        | ForgeDocument::BoundedCollection(_)
        // RFC §synth-5-P Queue: try_push/try_pop/capacity are reached
        // through the producer and consumer handles, not on the alias.
        | ForgeDocument::Queue(_) => Vec::new(),
        // Stateless kinds: caller filters via `is_stateful` before reaching
        // here. Listed so the match stays exhaustive — adding a new
        // ForgeDocument variant forces a decision at this site.
        // Algorithm (RFC §synth-5-A) is a free function with no instance methods.
        ForgeDocument::Transform(_)
        | ForgeDocument::Condition(_)
        | ForgeDocument::Lookup(_)
        | ForgeDocument::Interpolation(_)
        | ForgeDocument::Algorithm(_)
        // Enum exposes no instance methods —
        // typed enum declaration emits a type, not a callable. Same
        // empty stance as stateless kinds.
        | ForgeDocument::Enum(_)
        // EventSchema exposes no instance
        // methods — the schema is type-only metadata, addressed via
        // SCXML event names, not method calls on an alias.
        | ForgeDocument::EventSchema(_)
        // A feature model emits nothing, so nothing is called on it.
        | ForgeDocument::FeatureModel(_)
        // ADR 0062: a log's publish and read are reached through the
        // producer handle and the readers' cursors, not on the alias.
        | ForgeDocument::BroadcastLog(_)
        // A template is rendered by `<sce:render>`, never called on its alias
        // (docs/adr/0087, section 3.1).
        | ForgeDocument::TextTemplate(_)
        // A union is a type a value is held in, never called on its alias
        // (docs/adr/0092, section 1.1).
        | ForgeDocument::Union(_)
        // A document of the test profile is named by the documents that import
        // it, never called on its alias (docs/SCE_TEST_PROFILE.md §11).
        | ForgeDocument::TestTemplate(_)
        | ForgeDocument::TestPortType(_)
        | ForgeDocument::TestConfiguration(_)
        | ForgeDocument::TestCase(_)
        | ForgeDocument::TestSuite(_)
        // The documents of a formal judgement emit nothing, so nothing is
        // called on them (docs/adr/0115, D15).
        | ForgeDocument::Properties(_)
        | ForgeDocument::Exploration(_)
        // A view's value is read where a machine holds it (docs/adr/0151,
        // D9); nothing is called on its alias.
        | ForgeDocument::View(_)
        // An inductive document declares types, each named through an import
        // of one member (docs/adr/0164, D1); nothing is called on its alias.
        | ForgeDocument::Inductive(_)
        // A seam's operations are called by the bodies that implement and use
        // it, through its generated interface (docs/adr/0170, D2), never on an
        // alias of an expression.
        | ForgeDocument::Seam(_)
        // A tensor graph is one function a host calls (docs/adr/0177, D9);
        // no expression calls it through its alias yet.
        | ForgeDocument::TensorGraph(_) => Vec::new(),
    }
}

/// Build a forge dependency manifest from a directory of SCXML files.
///
/// Scans `dir` for `.scxml` files, extracts `sce:kind` and `<sce:import>`,
/// and produces a JSON-serializable manifest with topological build order.
///
/// Errors carry the scanned directory as their `location.file` so CLI
/// diagnostics and consumers see *where* the manifest build failed even
/// when the failure is a cross-file concern (circular imports, missing
/// files) rather than a single-document parse error.
pub fn build_forge_manifest(
    dir: &std::path::Path,
) -> Result<forge::model::ForgeManifest, forge::error::Located<forge::error::ForgeError>> {
    forge::manifest::build_manifest(dir)
}

/// Result of a mesh transport compilation — generated files plus all
/// build-time warnings collected during the pipeline.
pub struct MeshResult {
    /// Generated transport routing files.
    pub output: generator::GeneratedOutput,
    /// Every `<send targetexpr>`, with what the build could settle for it;
    /// [`mesh::topology::DynamicTargetSend::is_warning`] says which lost
    /// something.
    pub dynamic_target_sends: Vec<mesh::topology::DynamicTargetSend>,
    /// Informational notices when SCE_MESH.md §9.5 deadline precedence
    /// silently overrides a deploy.yaml binding-level deadline with a
    /// per-invoke `<param name="_mesh_deadline_ms">` value.
    pub deadline_override_notices: Vec<mesh::topology::DeadlineOverrideNotice>,
    /// Auto-symmetry subscription sites injected by the topology analyzer
    /// (SCE_MESH.md §13). Each entry means an `<onexit>` unsubscribe was
    /// synthesized for a qualifying `<onentry>` subscribe.
    pub auto_subscriptions: Vec<mesh::topology::AutoSubscription>,
    /// Lint notices for subscribe sends that did not qualify for
    /// auto-symmetry (nested in conditional, manual unsubscribe present,
    /// duplicate). Non-fatal informational output.
    pub subscription_lint_notices: Vec<mesh::topology::SubscriptionLintNotice>,
    /// SCE_MESH.md §16.4 auto-merge notices — one per R1/R2
    /// constraint the permissive-mode resolver collapsed into a
    /// single partition. Empty in strict mode (strict never
    /// merges — it errors).
    pub distributability_merge_notices: Vec<mesh::distributability::MergeNotice>,
    /// SCE_MESH.md §16.3 R3 snapshot-read notices — advisory only,
    /// identifies sibling regions that read an ancestor data
    /// location another region writes. Build never fails on R3.
    pub distributability_snapshot_notices: Vec<mesh::distributability::SnapshotNotice>,
    /// SCE_MESH.md §7.7 circular dependency detection — rings in the
    /// cross-machine `<invoke>` graph this machine participates in.
    /// Warnings, never errors: the section marks the check conservative,
    /// and a timeout or guard on any leg breaks the wait.
    pub invoke_wait_cycles: Vec<mesh::topology::InvokeWaitCycle>,
    /// What stage 2b resolved each `<send>` target to — the same values
    /// the templates were handed.
    ///
    /// Exposed because the pseudocode review surface has to tell a
    /// reviewer what a `<send>` will actually do
    /// ([`mesh::review`]), and the only honest source for that is the
    /// resolution codegen itself consumed. A second pass over
    /// `deploy.yaml` would be a second stage sequence, free to disagree
    /// with this one about exactly the thing the reviewer is approving.
    pub resolved_targets: Vec<mesh::topology::ResolvedTarget>,
    /// The device `deploy.yaml` places this machine on, when it names
    /// one.
    pub device: Option<String>,
}

impl MeshResult {
    /// What the build says of the machine's transport and does not refuse,
    /// one line each, as every producer of a deployed machine prints them:
    /// `generate --deploy` for its document, and `orchestrate --deploy` for
    /// each machine of its set ([`compile_set`]).
    ///
    /// The `<send targetexpr>`s that lost something; the deadlines a
    /// per-invoke value overrode; the subscribe sends that did not qualify
    /// for auto-symmetry; the invoke rings of SCE_MESH.md §7.7, each reported
    /// once per build by its lexicographically smallest member, whose text
    /// names every participant; the §16.4 auto-merges of a permissive
    /// partition plan, which an author who wrote a split plan must see
    /// collapsed, or the build behaves otherwise than the plan says; and the
    /// §16.3 R3 snapshot reads, advisory cues that an entry point needs a
    /// sync.
    pub fn notices(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        lines.extend(
            self.dynamic_target_sends
                .iter()
                .filter(|send| send.is_warning())
                .map(|send| format!("Warning: {send}")),
        );
        lines.extend(
            self.deadline_override_notices
                .iter()
                .map(|notice| format!("Notice: {notice}")),
        );
        lines.extend(
            self.subscription_lint_notices
                .iter()
                .map(|notice| format!("Lint: {notice}")),
        );
        lines.extend(
            self.invoke_wait_cycles
                .iter()
                .map(|cycle| format!("Warning: {cycle}")),
        );
        lines.extend(self.distributability_merge_notices.iter().map(|n| {
            format!(
                "Notice: machine '{}' <parallel id=\"{}\"> {:?} auto-merged — \
                 partitions {:?} absorbed into '{}' (SCE_MESH.md §16.4).",
                n.machine, n.parallel_id, n.rule, n.absorbed, n.canonical,
            )
        }));
        lines.extend(self.distributability_snapshot_notices.iter().map(|n| {
            format!(
                "Notice: machine '{}' <parallel id=\"{}\"> region '{}' reads \
                 ancestor data '{}' that sibling region '{}' writes — \
                 snapshot captured at parallel entry (SCE_MESH.md §16.3 R3).",
                n.machine, n.parallel_id, n.reader_region, n.location, n.writer_region,
            )
        }));
        lines
    }
}

/// Generate mesh transport routing code for an SCXML model.
///
/// This is the single public API for the mesh pipeline — CLI, test harness,
/// and build.rs all go through here. The pipeline is ordered so that each
/// stage's precondition is established by an earlier stage, and so that
/// architectural errors surface before implementation errors:
///
/// Step 1. Parse deploy.yaml (device-shared `transports:` and per-target
///         `bindings:` both validated at this stage; invalid values like
///         `mode: pier` are rejected here, before any topology work).
///
/// Step 1b. Resolve external infrastructure config (SCE_MESH.md §13):
///          load each device's vsomeip.json and resolve name-based binding
///          references into numeric IDs before topology runs. Reserved
///          SOME/IP ID key names in deploy.yaml are hard errors here.
///
/// Step 2. Collect `<send>` targets from the model (single pass).
///
/// Step 2a. Record every `<send targetexpr>` and what the build settles for it
///          (a route to every declared binding, or a warning for what is lost).
///
/// Step 2b. Resolve targets against deploy.yaml bindings.
///
/// Step 2c. Pattern capability validation — architectural: is the bound transport
///          even capable of the requested communication pattern? (e.g. can
///          cannot do request/reply). Runs BEFORE event coverage because a
///          transport mismatch is a deploy.yaml design error.
///
/// Step 2d. Event coverage validation — implementation: does the receiver have
///          a matching `<transition>` for every sent event?
///
/// Step 3. Transport codegen (template rendering). Device-shared session config
///         is read directly from `DeployConfig` (no extraction/merging step —
///         the schema makes shared config explicit).
///
/// Inject server-response synthetic sends into the model.
///
/// Must be called BEFORE SM code generation (`generate_cpp`, etc.) when
/// `--deploy` is provided and the machine is an RPC server. The SM
/// generator must see the injected `<send>` actions to emit
/// `raiseExternal` calls that trigger the mesh send callback for
/// server response routing via `handleServerResponse`.
///
/// Idempotent: safe to call multiple times (the underlying injection
/// skips raises that already have a following synthetic send).
///
/// Auto-symmetry injection (`inject_auto_subscriptions`) is NOT included
/// here because unsubscribe events may lack Event enum variants in the
/// SM — those sends are transport-level lifecycle actions that only the
/// transport codegen needs to see.
/// SCE_MESH.md §14 rule 12: populate partition-aware codegen context
/// on `model`. Always sets `partition_context_present` based on whether
/// `model.name` (or its `source:`-aliased deploy-yaml name) appears
/// under any `partitions.<name>.machines:` list. When `for_partition`
/// names a concrete partition, additionally populates
/// `partition_parallel_roles` with per-`<parallel>` role assignments
/// (Root / NonRoot / SinglePartition) for that partition's
/// perspective.
///
/// Must run BEFORE C++ SM code generation so the template dispatches
/// between the inline `<parallel>`-final branch and the delegated
/// `mesh/cpp/parallel_final.jinja2` include, and within the delegate
/// between the three per-parallel role branches. Idempotent: the
/// output is a pure function of the deploy.yaml, the machine
/// identifier, and the partition identifier.
///
/// Returns the resolved `partition_context_present` flag so CLI /
/// build.rs callers can log or test the membership decision.
pub fn inject_partition_context_flag(
    model: &mut SCXMLModel,
    deploy_path: &Path,
    reading: &DocumentReading<'_>,
) -> Result<bool, mesh::error::MeshError> {
    inject_partition_context_for(model, deploy_path, None, reading)
}

/// Which deploy-derived mutation failed, so a caller can keep reporting
/// it the way it always has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployMutationStage {
    /// Synthetic server-response `<send>` injection.
    ServerModel,
    /// SCE_MESH.md §14 rule 12 partition context, and the remote-invoke
    /// classification that rides with it.
    PartitionContext,
    /// `default_event_queue_capacity` fallback.
    EventQueueCapacity,
    /// The child sessions the deploy names, against the `<invoke>` sites of
    /// the machine's document (SCE_MESH.md, Child Sessions in Mesh).
    ChildSessions,
    /// The storage the deploy names for single places of the machine, against
    /// the places its document has (docs/adr/0086, section 16.12).
    PlaceStorage,
}

impl DeployMutationStage {
    /// Prefix this stage's failures have always been reported under.
    /// Kept with the stage rather than at the call site so the wording
    /// cannot drift per caller.
    pub fn error_prefix(self) -> &'static str {
        match self {
            Self::ServerModel => "Server model injection error: ",
            Self::PartitionContext => "Partition context injection error: ",
            Self::EventQueueCapacity => "Event-queue capacity injection error: ",
            Self::ChildSessions => "Child session check error: ",
            Self::PlaceStorage => "Place storage check error: ",
        }
    }
}

/// A deploy-derived mutation that failed, tagged with which one.
#[derive(Debug)]
pub struct DeployMutationError {
    /// The mutation that failed.
    pub stage: DeployMutationStage,
    /// Why it failed.
    pub source: mesh::error::MeshError,
}

/// Apply every deploy-derived mutation a model needs before codegen.
///
/// Order is load-bearing and is the reason this is one function rather
/// than three calls each caller repeats: the server-response sends must
/// exist before partition context classifies them, and the capacity
/// fallback must run last so an explicit `sce:capacity` still wins.
///
/// Whether these run at all decides *which emission block* a template
/// selects — `inject_partition_context_for` is what sets
/// `is_remote_invoke_target`, and C++ lowers `<send target="#_parent">`
/// through an entirely different site depending on it. A caller holding
/// a deploy that skips this does not get slightly different output; it
/// gets code for a machine that is not the one deployed. That was a real
/// gap: the value gate over author `<param>` literals compiled its
/// fixtures without a deploy and so could never see the mesh send site,
/// which stayed unguarded after being fixed.
/// Deploy-level declarations that change no emission and gate no build,
/// returned so a caller can report them.
///
/// A declaration nothing reads is indistinguishable from a typo: the
/// author believes they configured something and the build behaves as if
/// they had not. `distributability: permissive` avoids that by printing
/// its merge notices; the descriptive keys avoid it by travelling out
/// here into the `generate` manifest. Nothing in this struct is allowed
/// to influence codegen — its whole contract is to be visible.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployFacts {
    /// SCE Protocol-Synthesis RFC, synth-5-E — the analyzer this
    /// deployment declares it relies on. `None` when unstated, which is
    /// the common case and carries no meaning beyond "unstated".
    pub static_analyzer: Option<mesh::deploy::StaticAnalyzer>,
}

///
/// `reading` is how the run reads the documents of the deployment's other
/// machines, which the partition context reads ([`DocumentReading`]).
pub fn apply_deploy_model_mutations(
    model: &mut SCXMLModel,
    deploy_path: &Path,
    for_partition: Option<&str>,
    reading: &DocumentReading<'_>,
) -> Result<DeployFacts, DeployMutationError> {
    inject_server_model_mutations(model, deploy_path).map_err(|source| DeployMutationError {
        stage: DeployMutationStage::ServerModel,
        source,
    })?;
    inject_partition_context_for(model, deploy_path, for_partition, reading).map_err(|source| {
        DeployMutationError {
            stage: DeployMutationStage::PartitionContext,
            source,
        }
    })?;
    populate_event_queue_capacity_from_deploy(model, deploy_path).map_err(|source| {
        DeployMutationError {
            stage: DeployMutationStage::EventQueueCapacity,
            source,
        }
    })?;
    // Changes nothing in the model: it refuses a machine whose child
    // sessions the deploy names wrongly, or does not name, before any code
    // for it is emitted.
    validate_child_sessions(model, deploy_path).map_err(|source| DeployMutationError {
        stage: DeployMutationStage::ChildSessions,
        source,
    })?;
    // Read after the injectors, not before: they are what reject a
    // malformed deploy, and reporting facts off a file that is about to
    // be refused would surface a declaration from a build that never
    // happened. Reached only on the success path for that reason. The
    // person a deployment proves to the machine is read from it too.
    //
    // This is a fourth parse of the same file — each injector already
    // does its own. All four parse the same bytes into the same type, so
    // they cannot disagree; the redundancy is a cost, not a divergence,
    // and collapsing it means threading `&DeployConfig` through three
    // `pub` functions that have callers of their own.
    let cfg = mesh::deploy::parse_deploy(deploy_path).map_err(|source| DeployMutationError {
        stage: DeployMutationStage::ServerModel,
        source: source.into(),
    })?;
    // docs/adr/0116, D7 and D10: the machine holds the person its events and
    // runs are said for wherever the deployment proves one to it, by the one
    // predicate the refusal of D10 is decided by; what the document reads is
    // not changed (D3).
    model.principal_proved =
        mesh::principal::proves_person(&cfg.machine_key_for(&model.name), &cfg);
    // docs/adr/0086, section 16.3: the deployment chooses where the machine
    // keeps its collections, by the class of the platform it places it on.
    let entry = cfg.machine_entry_for(&model.name).map(|(_, entry)| entry);
    // docs/adr/0086, section 16.12: ... or lets one place of the machine grow, a
    // variable or the payload of an event, checked against the document that
    // declares it; and of each child the document carries, which the run of this
    // machine writes and the deployment names under the child's own.
    let grow = |machine: &str, model: &mut SCXMLModel| -> Result<(), mesh::error::DeployError> {
        if let Some((key, entry)) = cfg.machine_entry_for(machine) {
            model.grown = mesh::deploy_storage::grown_places(&key, entry, model)?;
        }
        Ok(())
    };
    let name = model.name.clone();
    grow(&name, model)
        .and_then(|()| model.change_written_children(&grow))
        .map_err(|source| DeployMutationError {
            stage: DeployMutationStage::PlaceStorage,
            source: source.into(),
        })?;
    // ... and of each child it starts, which runs on its stack (item 4): the
    // deployment names a place of a child under the child's own machine.
    let grows = |machine: &str, place: &model::NamedPlace| {
        cfg.machine_entry_for(machine)
            .is_some_and(|(_, entry)| mesh::deploy_storage::lets_grow(entry, place))
    };
    for stands in model.children_stands_mut() {
        stands.let_grow(&grows);
    }
    let platform = entry.and_then(|machine| machine.platform.as_ref());
    model.platform_class = platform.map(|platform| platform.class);
    // docs/adr/0086, section 16.11: the stack the platform gives the threads
    // that run the machine, which no value it holds whole in a frame passes.
    model.stack_budget = platform
        .and_then(|platform| platform.stack_budget)
        .map(std::num::NonZeroU64::get);
    model.deployed_as = Some(cfg.machine_key_for(&model.name));
    // docs/adr/0169, D2 item 5: the deadline of a reaction the deployment
    // declares, which the machine's macrostep is held to where it is written.
    model.reaction_budget = cfg.reaction_budget_ticks.map(std::num::NonZeroU64::get);
    Ok(DeployFacts {
        static_analyzer: cfg.build.as_ref().and_then(|b| b.static_analyzer),
    })
}

/// The child sessions `deploy_path` names for the machine `model` is, checked
/// against the `<invoke>` sites of its document and, under each child's own
/// name, of the child's (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043):
/// [`mesh::topology::validate_child_session_sites`].
///
/// A document that is no machine of the deploy is not judged: it is a
/// document compiled beside the deploy, such as a child generated on its own,
/// whose sites its deployed parent's build judges.
pub fn validate_child_sessions(
    model: &SCXMLModel,
    deploy_path: &Path,
) -> Result<(), mesh::error::MeshError> {
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;
    let resolved_name = if deploy_cfg.device_for_machine(&model.name).is_some() {
        Some(model.name.clone())
    } else {
        deploy_cfg.find_machine_name_by_source(&model.name)
    };
    let Some(machine) = resolved_name else {
        return Ok(());
    };
    let sites = host_processor_analyzer::child_mesh_sites(model);
    mesh::topology::validate_child_session_sites(&deploy_cfg, &machine, &sites)?;
    Ok(())
}

/// Partition-aware form of [`inject_partition_context_flag`]. Pass
/// `Some(<partition_name>)` to fill the per-`<parallel>` role map for
/// that partition's codegen build; pass `None` to keep the role map
/// empty (matching the pre-rule-12 scaffolding behaviour).
///
/// The documents of the deployment's other machines (the partition-listed
/// ones, and every one scanned for the machines that invoke this one) are
/// read as `reading` says the run reads a document ([`DocumentReading`]).
pub fn inject_partition_context_for(
    model: &mut SCXMLModel,
    deploy_path: &Path,
    for_partition: Option<&str>,
    reading: &DocumentReading<'_>,
) -> Result<bool, mesh::error::MeshError> {
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;
    let deploy_dir = deploy_path.parent().unwrap_or(Path::new("."));
    // SCE_MESH.md §16.3: run the distributability analyzer before
    // partition-context injection so wire-21 role assignment sees the
    // post-merge plan instead of the author's (possibly violating)
    // original.
    let resolved = mesh::resolve_deploy_config(deploy_dir, &deploy_cfg, reading)?;
    let resolved_name = deploy_cfg.machine_key_for(&model.name);
    let present = mesh::partitions::is_machine_partition_listed(&deploy_cfg, &resolved_name);
    model.partition_context_present = present;
    model.partition_parallel_roles.clear();
    model.partition_wire21_outbound_routes.clear();
    model.partition_wire21_inbound_sources.clear();
    model.partition_self_name = None;
    model.partition_barrier_timeouts.clear();
    model.scxml_remote_outbound_peers.clear();
    model.scxml_remote_inbound_peers.clear();

    // SCE_MESH.md §16.4 / §16.7 liveness opt-in. Set whenever the
    // machine declares `liveliness:` in deploy.yaml, regardless of
    // partition context — the codegen gate
    // `reject_liveliness_without_handler` is symmetric for row 8
    // (`PEER_PARTITIONED`, any machine) and row 13
    // (`REGION_PARTITIONED`, partitioned machine). Transport
    // emission is keyed on `partition_self_name` (row 13 tokens)
    // or the mesh transport codegen's direct deploy.yaml read
    // (row 8 tokens); this flag only drives the SM-level gate.
    model.machine_liveliness_opt_in = deploy_cfg
        .device_for_machine(&resolved_name)
        .and_then(|d| d.machines.get(&resolved_name))
        .and_then(|m| m.liveliness)
        .is_some();

    if let Some(partition_name) = for_partition {
        if let Some(partitions) = resolved.partitions() {
            let Some(decl) = partitions.get(partition_name) else {
                return Err(mesh::error::MeshError::from(
                    mesh::error::DeployError::PartitionParallelRootNotInMachines {
                        partition: partition_name.to_string(),
                        claimed_machine: resolved_name.clone(),
                        partition_machines: vec![],
                    },
                ));
            };

            model.partition_self_name = Some(partition_name.to_string());

            // Claims made by the selected partition — used to mark
            // `<parallel>` ids where this partition is Root.
            let claimed_roots: std::collections::BTreeSet<&String> = decl
                .hosts_parallel_roots
                .as_ref()
                .map(|v| {
                    v.iter()
                        .filter(|e| e.machine == resolved_name)
                        .map(|e| &e.parallel)
                        .collect()
                })
                .unwrap_or_default();

            // Regions of `resolved_name` hosted by ANY partition —
            // used to detect whether a `<parallel>` is distributed.
            let mut parallel_partitions: std::collections::BTreeMap<
                &String,
                std::collections::BTreeSet<&String>,
            > = std::collections::BTreeMap::new();
            for (part_name, part_decl) in partitions.iter() {
                for r in &part_decl.contains.parallel_regions {
                    if r.machine != resolved_name {
                        continue;
                    }
                    for (parallel_id, regions) in &model.parallel_regions {
                        if regions.iter().any(|reg| reg == &r.region) {
                            parallel_partitions
                                .entry(parallel_id)
                                .or_default()
                                .insert(part_name);
                        }
                    }
                }
            }

            // SCE_MESH.md §16.5 wire-21 routing: build a per-`<parallel>`
            // map of (parallel_id → claimant partition name) by scanning
            // every partition's `hosts_parallel_roots:` entries that
            // reference `resolved_name`. Rule 12's per-`(machine, parallel)`
            // uniqueness invariant guarantees at most one claimant per
            // parallel, so the lookup table is a plain map (not a multi-
            // map). Distributed parallels with no claimant cannot reach
            // here — `validate_parallel_root_designation` rejects them
            // before codegen runs.
            let mut parallel_root_partition: std::collections::BTreeMap<&String, &String> =
                std::collections::BTreeMap::new();
            for (part_name, part_decl) in partitions.iter() {
                if let Some(claims) = &part_decl.hosts_parallel_roots {
                    for entry in claims {
                        if entry.machine == resolved_name {
                            parallel_root_partition.insert(&entry.parallel, part_name);
                        }
                    }
                }
            }

            let mut wire21_inbound: std::collections::BTreeSet<String> =
                std::collections::BTreeSet::new();

            for parallel_id in model.parallel_regions.keys() {
                let hosting = parallel_partitions
                    .get(parallel_id)
                    .cloned()
                    .unwrap_or_default();
                let role = if hosting.len() < 2 {
                    // Regions live in at most one partition: the machine
                    // asks the engine's isInFinalState of them itself.
                    model::PartitionRole::SinglePartition
                } else if claimed_roots.contains(parallel_id) {
                    model::PartitionRole::Root
                } else if hosting.contains(&partition_name.to_string()) {
                    model::PartitionRole::NonRoot
                } else {
                    // This partition hosts no region of the
                    // `<parallel>` — treat as SinglePartition (template
                    // won't render the inline branch because
                    // `entry_exit_actions.jinja2` only emits
                    // `<parallel>`-final code for regions hosted here).
                    model::PartitionRole::SinglePartition
                };

                // SCE_MESH.md §16.5: derive the wire-21 routes from the
                // role assignment. NonRoot ⇒ outbound (one entry per
                // hosted parallel, keyed by parallel_id, valued by the
                // root partition name). Root ⇒ inbound (every other
                // partition that hosts at least one region of this
                // parallel becomes a wire-21 source). SinglePartition
                // generates no wire-21 traffic by definition.
                match role {
                    model::PartitionRole::NonRoot => {
                        if let Some(root_part) = parallel_root_partition.get(parallel_id) {
                            model
                                .partition_wire21_outbound_routes
                                .insert(parallel_id.clone(), (*root_part).clone());
                        }
                    }
                    model::PartitionRole::Root => {
                        for src in &hosting {
                            if src.as_str() != partition_name {
                                wire21_inbound.insert((*src).clone());
                            }
                        }
                        // The Root tracker raises `done.state.<parallel>`
                        // (`state_machine.jinja2`), so the enumerator must
                        // exist whenever this role does. The parser registers
                        // the event, before analysis, when some region holds a
                        // `<final>`. When none does, no region can complete,
                        // the tracker never fires, and the event is never
                        // raised: registering it after analysis (and so after
                        // prefix matching) only makes the reference compile.
                        model.events.insert(format!("done.state.{parallel_id}"));
                    }
                    model::PartitionRole::SinglePartition => {}
                }

                model
                    .partition_parallel_roles
                    .insert(parallel_id.clone(), role);

                // SCE_MESH.md §16.5 barrier-timeout plumbing.
                // Rule 12 pins exactly one claimant per distributed
                // parallel, and `barrier_timeout_ms:` on a non-
                // root-claiming partition is rejected at deploy time
                // (`partition-barrier-timeout-without-root`). So the
                // finite value, if any, lives on the partition we
                // matched as Root above — look it up once and stamp
                // the per-parallel map. SinglePartition parallels use
                // the legacy inline helper and never need a timer;
                // NonRoot partitions hold no tracker. A Root role
                // whose partition set None (W3C normative infinity)
                // leaves the map entry absent, which the jinja2
                // template interprets as "no TimerHooks emitted".
                if role == model::PartitionRole::Root {
                    if let Some(timeout_ms) = decl.barrier_timeout_ms {
                        model
                            .partition_barrier_timeouts
                            .insert(parallel_id.clone(), timeout_ms);
                    }
                }
            }

            model.partition_wire21_inbound_sources = wire21_inbound.into_iter().collect();
        }
    }

    classify_remote_scxml_invokes(model, &deploy_cfg, &resolved_name);
    let siblings = deployed_siblings(&deploy_cfg, &resolved_name, deploy_dir, reading)?;
    collect_scxml_remote_peers(model, &deploy_cfg, &resolved_name, &siblings);
    validate_scxml_invoke_target_exclusivity(
        model,
        &deploy_cfg,
        &resolved_name,
        deploy_dir,
        &siblings,
    )
    .map_err(mesh::error::MeshError::from)?;
    validate_scxml_invoke_transport(model, &deploy_cfg, &resolved_name)
        .map_err(mesh::error::MeshError::from)?;

    Ok(present)
}

/// SCE_MESH.md §9.6 — cross-device scxml-remote invoke transport
/// validator. The classifier
/// ([`classify_remote_scxml_invokes`]) has already marked each
/// `Invoke::Scxml` that crosses a partition with
/// `remote_mesh_target`/`remote_mesh_transport`; this pass layers the
/// device-identity check on top and rejects configurations that would
/// either emit no wire traffic (missing binding) or crash at link time
/// (incapable transport) or silently degrade to `SESSION_F_TRANSPORT_UNAVAILABLE`
/// at runtime because the Session 2 C++ wire-14/20 dispatch has not
/// been wired for the declared transport.
///
/// Same-device cross-partition peers remain accepted without a
/// `bindings` entry — they take the implicit shm channel which is the
/// only wired path today (§9.6.2). Cross-device is defined as "peer's
/// device ≠ parent's device" per §14 rule 7 (each partition is
/// single-device, so cross-device ⇔ the peer machine lives on a
/// different `topology.<device>` entry).
///
/// Scope: outbound-side only. A cross-device misdeclaration always
/// surfaces on the parent's codegen run, so inbound-side re-check is
/// redundant — Session 2's C++ wiring will pull symmetric pair
/// validation when the dispatch lands.
fn validate_scxml_invoke_transport(
    model: &SCXMLModel,
    deploy_cfg: &mesh::deploy::DeployConfig,
    resolved_name: &str,
) -> Result<(), mesh::error::DeployError> {
    // Locate the parent's device name. Absent ⇒ parent not deployed;
    // upstream parser rejected, so staying silent here avoids piling a
    // second error on top. Mirrors the fail-silent convention in
    // `validate_scxml_invoke_target_exclusivity`.
    let Some(parent_device) = device_name_for(deploy_cfg, resolved_name) else {
        return Ok(());
    };

    for peer_binding in &model.scxml_remote_outbound_peers {
        let peer_name = &peer_binding.name;
        let Some(peer_device) = device_name_for(deploy_cfg, peer_name) else {
            // Unknown peer — classifier should not have flagged this,
            // but defend against future classifier changes by skipping.
            continue;
        };
        if peer_device == parent_device {
            // Same-device cross-partition — implicit shm path is the
            // only wired codegen today. No binding required.
            continue;
        }

        // Cross-device. Now discriminate the failure shape.
        let failure: Option<mesh::error::ScxmlInvokeCrossDeviceFailure> =
            match &peer_binding.transport {
                None => Some(mesh::error::ScxmlInvokeCrossDeviceFailure::MissingBinding),
                Some(t) if t == "shm" || t == "local" => Some(
                    mesh::error::ScxmlInvokeCrossDeviceFailure::TransportIncapable {
                        transport: t.clone(),
                    },
                ),
                Some(t) if t == "custom_tcp" => {
                    // SCE_MESH.md §9.6 Session 2: custom_tcp
                    // scxml-remote is wired. Reject only when the
                    // device-shared server cannot be emitted for lack
                    // of a listen endpoint on either side. Both
                    // parent and peer devices need `listen:` because
                    // scxml-remote invoke is bidirectional — parent
                    // receives wire-15/16/18/20 replies, peer
                    // receives wire-14/17/19 requests.
                    let missing_device = [&parent_device, &peer_device].iter().find_map(|dev| {
                        let has_listen = deploy_cfg
                            .topology
                            .get(*dev)
                            .and_then(|d| d.transports.custom_tcp.as_ref())
                            .and_then(|c| c.listen.as_ref())
                            .is_some();
                        (!has_listen).then(|| (*dev).clone())
                    });
                    missing_device.map(|device| {
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportListenMissing {
                            transport: t.clone(),
                            device,
                        }
                    })
                }
                Some(t) if t == "someip" => {
                    // SCE_MESH.md §9.6 Session 4b: someip
                    // scxml-remote is wired. `vsomeip.json` OEM
                    // boundary validation belongs to §13 topology
                    // configuration (vsomeip_config validator + the
                    // OEM's own deploy pipeline), so we do not
                    // re-check applications[*] here — duplicating
                    // that validation would fracture the §13
                    // ownership boundary. The consolidated SCE app
                    // `<machine>[_<partition>]_sce_app_` (RFC F.X-2)
                    // is created unconditionally at codegen time; deploy-time
                    // failures surface through vsomeip runtime init
                    // returning false (TransportRouter::init → false
                    // propagates to the caller).
                    None
                }
                Some(t) if t == "zenoh_keyexpr" => {
                    // SCE_MESH.md §9.6 Session 5: zenoh_keyexpr
                    // scxml-remote is wired. The §9.6 endpoint
                    // shares the device-wide `zenoh_session_`
                    // (Zenoh has no §13 OEM boundary equivalent —
                    // SCE-reserved namespace is carved out via the
                    // `sce/scxml_invoke/...` key prefix instead),
                    // so there is no listen / endpoint gate to
                    // validate at this layer. Deploy-time session
                    // failures surface through `zenoh::Session::open`
                    // throwing `zenoh::ZException`, which the
                    // template's `try { ... }` block turns into
                    // `init()` returning false.
                    None
                }
                Some(t) => {
                    // Structurally capable (dds / can) but the C++
                    // wire-14/20 dispatch has not landed yet.
                    // Mirrors `partition-wire21-custom-tcp-
                    // unimplemented`: build-time rejection beats
                    // runtime silent fallback.
                    Some(
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportUnwired {
                            transport: t.clone(),
                        },
                    )
                }
            };

        if let Some(failure) = failure {
            return Err(mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(
                Box::new(mesh::error::ScxmlInvokeCrossDeviceTransportPayload {
                    parent: resolved_name.to_string(),
                    peer: peer_name.clone(),
                    parent_device,
                    peer_device,
                    failure,
                }),
            ));
        }
    }
    Ok(())
}

/// Resolve the `topology.<device>` key that hosts `machine`. Returned
/// as an owned `String` because most callers stash it in an error
/// payload; the lookup is O(devices × machines) which is constant for
/// realistic deployments.
fn device_name_for(deploy_cfg: &mesh::deploy::DeployConfig, machine: &str) -> Option<String> {
    deploy_cfg
        .topology
        .iter()
        .find_map(|(dev_name, dev)| dev.machines.contains_key(machine).then(|| dev_name.clone()))
}

/// SCE_MESH.md §9.6 — codegen-shape exclusivity. Reject any deployment
/// where a single machine M is simultaneously (a) invoked by a sibling
/// through the mesh shape `<invoke type="scxml" src="#M">` and (b)
/// invoked through a local-path shape `<invoke src="<M's source file>">`.
/// The two shapes demand different child SM code generation: the mesh
/// shape is default-constructed by
/// [`ChildSessionAdapter<Engine>`](../../sce/include/mesh/ChildSessionAdapter.h)
/// (§9.6 child session lifecycle) and routes `<send target="#_parent">`
/// through the mesh callback, while the local-path shape threads a
/// `ParentStateMachine` template parameter and a `parent_` pointer
/// through the ctor. Supporting both simultaneously would silently break
/// one caller.
///
/// Activates only when this machine already has at least one inbound
/// mesh peer (`scxml_remote_inbound_peers` non-empty) — otherwise no
/// mesh-shape constraint applies and the author may use the local-path
/// shape freely. Each other machine's model (`siblings`,
/// [`deployed_siblings`]) is searched for an `<invoke>` its document writes
/// ([`written_scxml_invokes`]) whose `src` is a non-hash path that,
/// resolved against that document's directory, is this machine's own SCXML
/// source. A path that does not canonicalize names no document there and is
/// passed over.
fn validate_scxml_invoke_target_exclusivity(
    model: &SCXMLModel,
    deploy_cfg: &mesh::deploy::DeployConfig,
    resolved_name: &str,
    deploy_dir: &Path,
    siblings: &[DeployedSibling<'_>],
) -> Result<(), mesh::error::DeployError> {
    if model.scxml_remote_inbound_peers.is_empty() {
        return Ok(());
    }

    // Locate this machine's SCXML source path. Absent ⇒ upstream parser
    // already rejected the deployment; stay silent to avoid piling a
    // second error on top.
    let Some(own_document) = deploy_cfg
        .topology
        .values()
        .flat_map(|dev| dev.machines.iter())
        .find(|(name, _)| name.as_str() == resolved_name)
        .and_then(|(_, cfg)| cfg.document(deploy_dir))
    else {
        return Ok(());
    };

    // Both sides of the comparison are keyed by `one_spelling`, so a document
    // the run holds in memory (its own, or the sibling's target) compares as
    // the file a writing run puts on disk.
    let Some(own_spelling) = one_spelling(&own_document) else {
        return Ok(());
    };

    for sibling in siblings {
        // The sibling's own directory — the URI base for any relative `src=`
        // it carries (§scxml-6.4.1), and the directory an in-line child it
        // carries was written in.
        let sibling_dir = sibling.document.parent().unwrap_or_else(|| Path::new("."));
        for info in written_scxml_invokes(&sibling.model) {
            let src_raw = info.src.as_str();
            if src_raw.is_empty() || src_raw.starts_with('#') {
                continue;
            }
            let candidate = forge::stdlib::resolve(sibling_dir, src_raw);
            if one_spelling(&candidate).is_some_and(|named| named == own_spelling) {
                // Downcast the peer-binding vec to plain names — the
                // diagnostic only shows the peer names as context
                // hints ("invoked by foo, bar as a mesh peer") and
                // does not need the transport detail.
                let inbound_names: Vec<String> = model
                    .scxml_remote_inbound_peers
                    .iter()
                    .map(|p| p.name.clone())
                    .collect();
                return Err(mesh::error::DeployError::ScxmlInvokeTargetConflict {
                    machine: resolved_name.to_string(),
                    inbound_peers: inbound_names,
                    local_invoker: sibling.name.to_string(),
                    local_src: src_raw.to_string(),
                });
            }
        }
    }
    Ok(())
}

/// Another machine of the deployment, read for what its document says about
/// the machine being built ([`deployed_siblings`]).
struct DeployedSibling<'a> {
    /// Its name in the deployment.
    pub name: &'a str,
    /// Its entry in the deployment.
    pub config: &'a mesh::deploy::MachineConfig,
    /// Its document, its `source:` resolved against the deploy file's
    /// directory.
    pub document: PathBuf,
    /// Its document's model, read as the run reads a document.
    model: SCXMLModel,
}

/// Every machine of the deployment but `resolved_name` that names a document
/// of its own, with that document's model, read as the run reads its own
/// documents (`reading`, through the one reader of another machine's
/// document, [`mesh::topology::parse_machine_source`]). A machine whose
/// document is not there is passed over: it is a document a later run writes
/// (an in-line child a deployment places on a partition of its own), whose
/// own build reads this machine's in turn. A document that is there and
/// cannot be read or parsed is refused, as the receiver of a send is.
fn deployed_siblings<'a>(
    deploy_cfg: &'a mesh::deploy::DeployConfig,
    resolved_name: &str,
    deploy_dir: &Path,
    reading: &DocumentReading<'_>,
) -> Result<Vec<DeployedSibling<'a>>, mesh::error::TopologyError> {
    let mut siblings = Vec::new();
    for device in deploy_cfg.topology.values() {
        for (name, config) in &device.machines {
            if name.as_str() == resolved_name {
                continue;
            }
            // A child session names no document of its own to read.
            let Some(document) = config.document(deploy_dir) else {
                continue;
            };
            let model =
                match mesh::topology::parse_machine_source(name, config, deploy_dir, reading) {
                    Ok(Some(model)) => model,
                    Ok(None) => continue,
                    // No run writes a document of the standard library, so one
                    // it does not hold is not there for good.
                    Err(mesh::error::TopologyError::ReceiverSourceRead {
                        source: error, ..
                    }) if error.kind() == std::io::ErrorKind::NotFound
                        && !forge::stdlib::names_standard(&document) =>
                    {
                        continue
                    }
                    Err(refused) => return Err(refused),
                };
            siblings.push(DeployedSibling {
                name: name.as_str(),
                config,
                document,
                model,
            });
        }
    }
    Ok(siblings)
}

/// The `<invoke>`s of the SCXML type the document of `model` writes with a
/// `src` of its own, those its in-line children write among them: what a
/// reader of the document's text finds in an `<invoke src>`, its fragments
/// expanded. An invoke that carries its child (`<content>`, or a standard
/// statechart named by `src`) is not one of them, since the parse names its
/// child by a synthesised `src` its author never wrote; the invokes of the
/// child it carries are.
fn written_scxml_invokes(model: &SCXMLModel) -> Vec<&model::ScxmlInvokeInfo> {
    let mut written = Vec::new();
    let mut documents = vec![model];
    while let Some(document) = documents.pop() {
        for state in document.states.values() {
            for invoke in &state.invokes {
                let model::Invoke::Scxml(info) = invoke else {
                    continue;
                };
                match info.inline_child.as_deref() {
                    Some(child) => documents.push(child),
                    None => written.push(info),
                }
            }
        }
    }
    written
}

/// SCE_MESH.md §9.6.2 wire-14/20 — build the two peer lists the transport
/// router needs to provision `ScxmlInvokeChannel` pairs:
///
/// * `scxml_remote_outbound_peers` — peer machines this machine invokes
///   (harvested directly from the just-classified `remote_mesh_target` field
///   on each local `Invoke::Scxml`).
/// * `scxml_remote_inbound_peers` — peer machines whose document invokes this
///   machine as `<invoke type="scxml" src="#<this>">`, read off the model of
///   every other machine of the deployment (`siblings`,
///   [`deployed_siblings`]): the document as the run reads it, so an invoke
///   a fragment or an in-line child holds counts and one a selection of
///   features removes does not ([`written_scxml_invokes`]). A machine whose
///   document is not there yet invokes nothing here; the machine's codegen
///   proceeds without an inbound channel from it, which is the safe default
///   (transport-absent local raise still fires via the classifier's
///   per-invoke `remote_mesh_target` on the caller side).
fn collect_scxml_remote_peers(
    model: &mut SCXMLModel,
    deploy_cfg: &mesh::deploy::DeployConfig,
    resolved_name: &str,
    siblings: &[DeployedSibling<'_>],
) {
    // Outbound: walk the just-enriched local invokes. Each peer carries
    // the author-declared transport (or `None` for same-device implicit
    // shm) resolved by `classify_remote_scxml_invokes` from the parent's
    // `bindings["#<peer>"]` entry. Two invokes in the same machine pointing
    // at the same peer cannot disagree on the transport — the deploy.yaml
    // binding is per-(parent, peer) pair, not per-invoke — so deduping on
    // `.name` via `BTreeMap` and keeping the first-observed transport is
    // correct. Sorted by name via `BTreeMap` iteration order.
    let mut outbound: std::collections::BTreeMap<String, Option<String>> =
        std::collections::BTreeMap::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            if let model::Invoke::Scxml(info) = invoke {
                if let Some(target) = &info.remote_mesh_target {
                    outbound
                        .entry(target.clone())
                        .or_insert_with(|| info.remote_mesh_transport.clone());
                }
            }
        }
    }
    model.scxml_remote_outbound_peers = outbound
        .into_iter()
        .map(|(name, transport)| {
            // SCE_MESH.md §9.6 Session 2: custom_tcp peers need the peer's
            // own `transports.custom_tcp.listen` so the parent's per-peer
            // `CustomTcp::Client` ctor has a connect endpoint. Other
            // transports (including shm/None) carry `None` — the template
            // only consults `connect_endpoint` inside the custom_tcp arm.
            let connect_endpoint = mesh::transport::custom_tcp::resolve_connect_endpoint(
                deploy_cfg,
                transport.as_deref(),
                &name,
            );
            model::ScxmlRemotePeerBinding {
                name,
                transport,
                connect_endpoint,
            }
        })
        .collect();

    // Inbound: every sibling whose document invokes this machine as
    // `<invoke type="scxml" src="#<this>">`. Each inbound entry records the
    // peer-side transport for `#<this>` — the peer's
    // `bindings["#<this>"].transport` is the authoritative value because the
    // peer is the parent in the wire-14 sense, and deploy.yaml places the
    // transport on the sender's binding (§9.6 L1393). `None` means the peer
    // did not declare an explicit binding (same-device implicit shm).
    let self_binding_key = format!("#{resolved_name}");
    let mut inbound: std::collections::BTreeMap<String, Option<String>> =
        std::collections::BTreeMap::new();
    for sibling in siblings {
        let invokes_this = written_scxml_invokes(&sibling.model)
            .into_iter()
            .any(|info| info.src.strip_prefix('#') == Some(resolved_name));
        if invokes_this {
            let peer_transport = sibling
                .config
                .bindings
                .get(self_binding_key.as_str())
                .map(|b| b.transport.clone());
            inbound
                .entry(sibling.name.to_string())
                .or_insert(peer_transport);
        }
    }

    // SCE_MESH.md §9.6.6 rule 3 — synth-side inbound resolution.
    // The parser rewrites inline `<content>` invokes to
    // `src="#<synth>"`, a `src` the parent's author never wrote, which the
    // scan above therefore passes over (`written_scxml_invokes`) when
    // `resolved_name` *is* the synth. Invert via the reserved
    // `__sce_synth_invoke__` infix: the parent is the prefix, declared
    // as a topology machine by the rule-3 override, and must be on a
    // different partition for the remote-mesh shape to apply (matching
    // the classifier's own cross-partition condition at
    // `classify_remote_scxml_invokes`).
    if let Some((parent_candidate, _)) =
        resolved_name.rsplit_once(crate::mesh::deploy::SYNTH_INVOKE_INFIX)
    {
        if !parent_candidate.is_empty() && deploy_cfg.device_for_machine(parent_candidate).is_some()
        {
            let self_partition = mesh::partitions::partition_for_machine(deploy_cfg, resolved_name);
            let parent_partition =
                mesh::partitions::partition_for_machine(deploy_cfg, parent_candidate);
            if self_partition != parent_partition {
                // Synth peers look up the parent's binding for the synth
                // machine's name — symmetric to the named-peer path above.
                let parent_transport = deploy_cfg
                    .device_for_machine(parent_candidate)
                    .and_then(|d| d.machines.get(parent_candidate))
                    .and_then(|m| m.bindings.get(self_binding_key.as_str()))
                    .map(|b| b.transport.clone());
                inbound
                    .entry(parent_candidate.to_string())
                    .or_insert(parent_transport);
            }
        }
    }

    model.scxml_remote_inbound_peers = inbound
        .into_iter()
        .map(|(name, transport)| {
            // SCE_MESH.md §9.6 Session 2: inbound peer's connect endpoint
            // is the *parent's* listen address — the worker's per-peer
            // `CustomTcp::Client` for `c2p_to_<peer>_` dials into it to
            // publish wire-15/16/18/20. Lookup is symmetric to the
            // outbound side (resolve_connect_endpoint consults the peer's
            // own device config).
            let connect_endpoint = mesh::transport::custom_tcp::resolve_connect_endpoint(
                deploy_cfg,
                transport.as_deref(),
                &name,
            );
            model::ScxmlRemotePeerBinding {
                name,
                transport,
                connect_endpoint,
            }
        })
        .collect();
    // SCE_MESH.md §9.6 — codegen-shape seam. When at least one sibling
    // invokes this machine remotely, the generated SM must be
    // default-constructible for `ChildSessionAdapter<Engine>` to own it.
    // The template swap reads this flag to decide whether to emit the
    // `ParentStateMachine`-templated shape (local-invoke only) or the
    // non-templated shape (`<send target="#_parent">` routes through
    // `performMeshSend`).
    model.is_remote_invoke_target = !model.scxml_remote_inbound_peers.is_empty();
    // Recompute the derived flag now that `is_remote_invoke_target` is
    // final. The analyzer set a provisional value earlier in the pipeline
    // (deploy.yaml was not yet consulted); this override is the
    // authoritative value for deploy-aware builds. Kept in sync with the
    // formula in `analyzer::analyze`.
    model.needs_parent_template = model.has_parent_communication && !model.is_remote_invoke_target;
}

/// SCE_MESH.md §9.6 — mark each `Invoke::Scxml` whose `src` is `#<name>`
/// referencing a **distinct** mesh machine declared in `deploy.yaml` as a
/// remote-mesh invoke. Sets
/// [`model::ScxmlInvokeInfo::remote_mesh_target`]; consumed by C++ codegen
/// to emit the wire runtime (patterns 14-20 per §9.6.2), which falls back to
/// the §10.7.1 `SESSION_F_TRANSPORT_UNAVAILABLE` raise when no transport
/// binds the peer.
///
/// Left `None` for:
/// - Local W3C invokes with `src="file:..."` or `src="<relative>.scxml"`
///   (external-file form; remain on the local child-session path).
/// - Inline `<content>` invokes synthesised by the parser into
///   `src="#<parent>__sce_synth_invoke__<id>"` (§9.6.6 rules 1+2) when
///   the synth machine is not registered in `deploy.yaml` — these flow
///   through the local child-session path, matching W3C semantics for
///   non-mesh builds and for mesh builds whose author did not opt into
///   distribution for the synth machine (§9.6.6 rule 3 default:
///   "same partition as parent").
/// - Self-references (`#<own machine>`) — these would always fail at
///   build time, but classification here is defensive against author typos.
/// - Unknown `#<name>` that is not a deploy-declared machine — the build
///   remains a local W3C invoke and the existing "child SCXML not found"
///   path reports it.
/// - Targets whose `deploy.yaml` partition matches the parent's
///   partition — per §9.6.6 rule 3 the synthesised child defaults to the
///   parent's partition; cross-partition placement is what turns the
///   invoke into a remote-mesh invoke.
fn classify_remote_scxml_invokes(
    model: &mut SCXMLModel,
    deploy_cfg: &mesh::deploy::DeployConfig,
    resolved_name: &str,
) {
    let mut mutated = false;
    let parent_partition = mesh::partitions::partition_for_machine(deploy_cfg, resolved_name);
    // SCE_MESH.md §9.6 — the parent's own `bindings["#<peer>"]`
    // entry is the single source of truth for "which transport when this
    // machine addresses #peer" for both `<send>` and `<invoke>` axes.
    // Cross-device peers require an entry here; same-device peers take
    // the implicit shm fallback (today's only wired codegen path).
    let parent_bindings = deploy_cfg
        .device_for_machine(resolved_name)
        .and_then(|d| d.machines.get(resolved_name))
        .map(|m| &m.bindings);
    for state in model.states.values_mut() {
        for invoke in state.invokes.iter_mut() {
            if let model::Invoke::Scxml(info) = invoke {
                let Some(target) = info.src.strip_prefix('#') else {
                    continue;
                };
                if target == resolved_name {
                    continue;
                }
                if deploy_cfg.device_for_machine(target).is_none() {
                    continue;
                }
                // §9.6.6 rule 3 — same-partition invokes run in one OS
                // process and therefore take the local child-session
                // path; only cross-partition invokes cross a mesh wire.
                let target_partition = mesh::partitions::partition_for_machine(deploy_cfg, target);
                if target_partition != parent_partition {
                    info.remote_mesh_target = Some(target.to_string());
                    // SCE_MESH.md §9.6 — record the declared transport
                    // for this peer so `validate_scxml_invoke_transport`
                    // can reject cross-device declarations that name an
                    // incapable or not-yet-wired transport. `None` here
                    // means "author declared no binding for this peer";
                    // the validator separates that case from "declared
                    // but transport is shm/local" for better diagnostics.
                    // `TargetId` implements `Borrow<str>`, so the `HashMap`
                    // lookup keys on the raw `"#<target>"` literal directly.
                    let peer_key = format!("#{target}");
                    info.remote_mesh_transport = parent_bindings
                        .and_then(|b| b.get(peer_key.as_str()))
                        .map(|binding| binding.transport.clone());
                    mutated = true;
                }
            }
        }
    }
    // [`SCXMLModel.invokes`] is a flat template-visible view built by
    // [`SCXMLModel::refresh_invokes_view`] during parsing. Refresh it
    // after classification so C++ class-level templates (`model.invokes
    // | scxml`) see the same `remote_mesh_target` the per-state
    // entry-action templates (`state.invokes | scxml`) do — otherwise
    // the class emits local-child-session machinery (child_* member,
    // pending-invoke queue) against a remote invoke whose `src` still
    // carries the `#<peer>` prefix, producing invalid C++ identifiers
    // like `SCE::Generated::#worker`.
    if mutated {
        model.refresh_invokes_view();
    }
}

pub fn inject_server_model_mutations(
    model: &mut SCXMLModel,
    deploy_path: &Path,
) -> Result<Vec<String>, mesh::error::MeshError> {
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;

    let effective_machine_name = deploy_cfg.machine_key_for(&model.name);

    let server_config = deploy_cfg
        .device_for_machine(&effective_machine_name)
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.server.as_ref());

    if server_config.is_none() {
        return Ok(vec![]);
    }

    let server_pairs = mesh::topology::detect_server_pairs(model);
    let field_access_pairs = mesh::topology::detect_server_field_access_pairs(model);
    // SCE_MESH.md §8.1: spontaneous eventgroup notifications declared in
    // deploy.yaml `server.events` with `event_group:` (SOME/IP) — these
    // raises have no in-SCXML request-pair sibling, so they must be read
    // from the deploy config directly. Omitting them here left the
    // injection set depending on whether some other pair (RPC, field get)
    // happened to share the same event name, which is exactly the shape
    // that accidentally masked the bug on the multi fixture while the
    // dedicated unsubscribe fixture exposed it.
    let eventgroup_events = server_config
        .map(mesh::topology::detect_server_eventgroup_events)
        .unwrap_or_default();
    if server_pairs.is_empty() && field_access_pairs.is_empty() && eventgroup_events.is_empty() {
        return Ok(vec![]);
    }

    let response_events: std::collections::HashSet<String> = server_pairs
        .iter()
        .map(|p| p.response_event.clone())
        .chain(field_access_pairs.iter().map(|p| p.response_event.clone()))
        .chain(eventgroup_events.iter().map(|eg| eg.event.clone()))
        .collect();
    Ok(mesh::topology::inject_server_response_sends(
        model,
        &response_events,
    ))
}

/// SCE Protocol-Synthesis RFC §synth-5-J-2 + §synth-5-L (item C3): apply the deploy.yaml
/// `machines.<m>.scheduler.default_event_queue_capacity` fallback
/// to a model whose per-instance `<scxml sce:capacity="N">` is
/// absent.
///
/// Resolution rule (§synth-5-J-2):
///   - per-instance attribute wins (`model.event_queue_capacity`
///     already set by parser ⇒ this function is a no-op),
///   - fallback to deploy.yaml `default_event_queue_capacity` when
///     attribute is absent, marked as the deployment's
///     (`SCXMLModel::event_queue_capacity_deployed`),
///   - both absent ⇒ remains `None` (the heapless no_std codegen
///     path surfaces a missing-capacity diagnostic when it needs
///     the literal; the std codegen path tolerates `None`).
///
/// Machine-name resolution mirrors
/// [`inject_server_model_mutations`]: try `model.name` first, then
/// fall back to the deploy.yaml's `source:` reverse-lookup. Silent
/// no-op when neither the machine nor the scheduler block resolves.
pub fn populate_event_queue_capacity_from_deploy(
    model: &mut model::SCXMLModel,
    deploy_path: &Path,
) -> Result<(), mesh::error::MeshError> {
    if model.event_queue_capacity.is_some() {
        return Ok(());
    }
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;

    let effective_machine_name = deploy_cfg.machine_key_for(&model.name);

    let capacity = deploy_cfg
        .device_for_machine(&effective_machine_name)
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.scheduler.as_ref())
        .and_then(|s| s.default_event_queue_capacity);

    if let Some(n) = capacity {
        model.event_queue_capacity = Some(n);
        model.event_queue_capacity_deployed = true;
    }
    Ok(())
}

/// What a machine's transport is generated for: its backend, and whether a
/// Rust machine is generated `--no-std`, for a host with no allocator, where
/// the host core is not there and a machine its deployment serves as a keyed
/// pool is written as the plan of a pool in storage the host lends
/// (docs/adr/0113, D7 as amended on 2026-12-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshTarget {
    /// The backend.
    pub language: generator::Language,
    /// Only ever true for Rust ([`Self::of`]).
    pub no_std: bool,
}

impl MeshTarget {
    /// The target of a generation for `language` run with `--no-std` or
    /// without: the flag is Rust's, and every other backend is generated as it
    /// always is.
    pub fn of(language: generator::Language, no_std: bool) -> Self {
        Self {
            language,
            no_std: no_std && language == generator::Language::Rust,
        }
    }
}

impl From<generator::Language> for MeshTarget {
    fn from(language: generator::Language) -> Self {
        Self::of(language, false)
    }
}

/// Returns `Ok(MeshResult)` with generated files and all warnings,
/// or `Err(MeshError)` on hard failure.
///
/// `reading` is how the run reads the document of another machine of the
/// deployment, which the checks of this machine's transport read: as it reads
/// its own ([`DocumentReading`]).
///
/// `target` is the backend the machine is generated for: a
/// [`generator::Language`], or a [`MeshTarget`] that also says whether a Rust
/// machine is generated for a host with no `std`.
pub fn compile_mesh_transport(
    model: &mut SCXMLModel,
    deploy_path: &Path,
    target: impl Into<MeshTarget>,
    reading: &DocumentReading<'_>,
) -> Result<MeshResult, mesh::error::MeshError> {
    let MeshTarget { language, no_std } = target.into();
    // SCE_MESH.md §mesh-7.2 build tool analysis. The section's step list is
    // this function's stage sequence: step 3 (apply deployment map) is stage
    // 1, step 2 (build topology map) is stage 2, step 4 (boundary analysis)
    // is stage 2b, step 7 (build-time validation) is stages 1b/2b/2c/2d, and
    // steps 5-6 (per-transport template selection, artifact emission) are
    // stage 3. Composition is the substance here — each stage's analysis
    // lives in `mesh::deploy` / `mesh::topology` / `mesh::codegen`, and the
    // order between them is what this function owns.
    //
    // Two halves of the section are deliberately elsewhere. Step 1 (parse
    // all SCXML documents) is shared with every non-mesh codegen path, so
    // the caller parses and drives this once per document. Step 7's event
    // coverage is split by what it can see: the per-sender direction is
    // stage 2d below, while "every sent event has at least one receiver
    // anywhere in the topology" needs all models at once and lives in
    // `validate_mesh_event_coverage`.
    //
    // Step 7 is a pipeline stage here, not the check catalogue — that is
    // §mesh-7.7, a separate section this function does not close. Of §7.2's
    // own four bullets the stages below cover target resolution (2b),
    // external entity resolution (1b), and event coverage (2d);
    // request/response pair completeness holds structurally rather than by
    // assertion, because stage 1d synthesises the response leg from the
    // detected pair instead of validating that an author wrote it.

    // Stage 1: deploy.yaml parsing (typed session config validated by serde)
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;

    // Stage 1b: resolve external infrastructure config (vsomeip.json) —
    // produces a typed `ExternalResolution` map consumed by topology. The
    // deploy config itself is treated read-only from here on.
    let deploy_dir = deploy_path.parent().unwrap_or(Path::new("."));

    // SCE_MESH.md §14 rules 1, 2, 11 + §16.3/§16.4 distributability —
    // resolve the partition plan against each partition-listed
    // machine's `<parallel>`/`<invoke>` inventory, then run the
    // R1-R4 analyzer (and §16.4 auto-merge under `distributability:
    // permissive`). Errors wrap `DeployError`; a no-op when
    // `partitions:` is absent. The resolved partition map itself is
    // consumed by `inject_partition_context_for` (which holds the
    // per-partition codegen state and re-runs the resolver on its
    // own entry); the notice vectors below surface to the author
    // through [`MeshResult`].
    let resolved_deploy = mesh::resolve_deploy_config(deploy_dir, &deploy_cfg, reading)?;
    let distributability_merge_notices = resolved_deploy.plan.merge_notices.clone();
    let distributability_snapshot_notices = resolved_deploy.plan.snapshot_notices.clone();
    drop(resolved_deploy);

    let external_resolution = mesh::external::resolve_external_bindings(&deploy_cfg, deploy_dir)?;

    // Stage 1c: auto-symmetry injection (SCE_MESH.md §13). Must run
    // BEFORE collect_send_summary so synthesized unsubscribe sends are
    // visible to pattern detection and event coverage validation.
    let (auto_subscriptions, subscription_lint_notices) =
        mesh::topology::inject_auto_subscriptions(model);

    // Stage 1d: Server role detection (SCE_MESH.md §13 Session E).
    // Detect RPC pairs, inject synthetic sends for response events, and
    // resolve the server binding from deploy.yaml. Must run BEFORE
    // collect_send_summary so injected sends are visible to the pipeline,
    // and AFTER external resolution (stage 1b) because SOME/IP server
    // bindings need vsomeip.json IDs.
    //
    // Machine lookup uses model.name first (file stem), falling back to
    // source filename matching when the deploy.yaml key uses the SCXML
    // name attribute (e.g., deploy.yaml has "motor:" but the file stem
    // is "motor_someip_multi"): `DeployConfig::machine_key_for`.
    let effective_machine_name = deploy_cfg.machine_key_for(&model.name);

    let server_config = deploy_cfg
        .device_for_machine(&effective_machine_name)
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.server.as_ref());

    let server_pairs = mesh::topology::detect_server_pairs(model);
    let mut server_fire_forget_events = mesh::topology::detect_server_fire_forget_events(model);
    // docs/adr/0085, section 3.2: a machine that is a member of a causal
    // group over SOME/IP reads its peers' vectors on the method its own
    // service interface declares for them, so its server serves that method
    // as one more one-way request, beside the events its document receives.
    let causal_over_someip = deploy_cfg
        .device_for_machine(&effective_machine_name)
        .and_then(|d| d.machines.get(&effective_machine_name))
        .is_some_and(|m| {
            m.bindings.values().any(|b| {
                b.transport == "someip" && b.delivery == Some(mesh::deploy::DeliveryMode::Causal)
            })
        });
    if causal_over_someip
        && server_config.is_some_and(|s| s.transport == "someip")
        && !server_fire_forget_events
            .iter()
            .any(|e| e == mesh::topology::CAUSAL_VECTOR_EVENT)
    {
        server_fire_forget_events.push(mesh::topology::CAUSAL_VECTOR_EVENT.to_string());
    }
    let server_field_access_pairs = mesh::topology::detect_server_field_access_pairs(model);
    // Eventgroup events are deploy.yaml-driven (server.events with
    // event_group: binding). Detection requires the server config.
    let server_eventgroup_events = server_config
        .map(mesh::topology::detect_server_eventgroup_events)
        .unwrap_or_default();
    // Build the server response event set once — used for both injection
    // and self-send exemption. Covers RPC responses, FieldAccess notifies,
    // and eventgroup notification events. FireForget is one-way (no raise),
    // so its events are excluded.
    let server_response_events: std::collections::HashSet<String> = server_pairs
        .iter()
        .map(|p| p.response_event.clone())
        .chain(
            server_field_access_pairs
                .iter()
                .map(|p| p.response_event.clone()),
        )
        .chain(server_eventgroup_events.iter().map(|eg| eg.event.clone()))
        .collect();

    let server_binding = if let Some(srv_cfg) = server_config {
        if !server_pairs.is_empty()
            || !server_fire_forget_events.is_empty()
            || !server_field_access_pairs.is_empty()
            || !server_eventgroup_events.is_empty()
        {
            // Inject synthetic <send> alongside each <raise> of a server
            // response/notification so the mesh send callback fires for
            // server response/publish routing.
            mesh::topology::inject_server_response_sends(model, &server_response_events);
            Some(mesh::topology::resolve_server_binding(
                srv_cfg,
                &server_pairs,
                &server_fire_forget_events,
                &server_field_access_pairs,
                &server_eventgroup_events,
                &effective_machine_name,
                &external_resolution,
            )?)
        } else {
            None
        }
    } else {
        None
    };

    // Stage 2: single-pass send action collection
    let mut summary = mesh::topology::collect_send_summary(model);

    // Stage 2a: the `<send targetexpr>`s, and what the build settles for each
    let dynamic_target_sends = summary.dynamic_sends.clone();

    // Stage 2a.1: exempt server response self-sends from topology resolution
    // and event coverage validation. These are injected synthetic sends that
    // target the machine's own SCXML name — they are intercepted by
    // handleServerResponse / publishEventgroupNotify before route_send and
    // never reach a transport binding. Without this exemption, the pipeline
    // would fail with "unresolved target" or "uncovered event".
    //
    // Reuses `server_response_events` built above (single-source set for
    // both injection and exemption).
    if server_binding.is_some() && !server_response_events.is_empty() {
        let scxml_name = if model.scxml_name.is_empty() {
            &model.name
        } else {
            &model.scxml_name
        };
        let self_target_str = format!("#{scxml_name}");
        if let Some(self_tid) = mesh::target::TargetId::new(&self_target_str) {
            summary.targets.remove(&self_tid);
            summary
                .target_events
                .retain(|(t, e)| !(t == &self_tid && server_response_events.contains(e)));
            summary
                .actions
                .retain(|a| !(a.target == self_tid && server_response_events.contains(&a.event)));
        }
    }

    // docs/adr/0113, D2: a literal address of an open machine names none of
    // its instances, whatever binding the deployment gives it, so it is
    // refused before any target is resolved.
    mesh::topology::refuse_literal_open_targets(model, &deploy_cfg, &effective_machine_name)?;

    // Machine-lifetime subscriptions from deploy.yaml (SCE_MESH.md §13).
    // Looked up once and consumed by both `build_resolved_targets` (to
    // synthesise the implicit target per source) and the codegen call
    // below (to emit the init-time subscribe blocks). Using
    // `effective_machine_name` — the deploy.yaml key — because it may
    // differ from the SCXML `name` attribute / file stem.
    let device = deploy_cfg.device_for_machine(&effective_machine_name);
    let machine_subscriptions: &[mesh::deploy::SubscriptionConfig] = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .map_or(&[], |m| m.subscriptions.as_slice());

    // Stage 2b: resolve static targets against deploy.yaml bindings,
    // attach per-event SOME/IP IDs, and validate per-event field presence
    // in a single pipeline — callers cannot observe the half-built state
    // between resolution and attach.
    let resolution = mesh::topology::build_resolved_targets(
        &mesh::topology::TargetContributions {
            send_summary: &summary,
            subscriptions: machine_subscriptions,
        },
        &deploy_cfg,
        &effective_machine_name,
        &external_resolution,
    )?;
    let resolved = resolution.targets;
    let deadline_override_notices = resolution.deadline_overrides;

    // A device-level `transports.custom_tcp.listen:` requires this machine
    // to host a TCP server even when it has no client targets, no server
    // binding, and no machine-lifetime subscriptions — pure-receiver
    // machines on a device that listens still need a transport.h to bind
    // the listen socket and dispatch inbound envelopes (SCE_MESH.md §16.8.3).
    // The same predicate gates `transport_types.insert("custom_tcp")` in
    // codegen.rs; `CustomTcpTransportConfig::hosts_server` is the SSoT.
    let has_custom_tcp_listen = device
        .and_then(|d| d.transports.custom_tcp.as_ref())
        .is_some_and(mesh::deploy::CustomTcpTransportConfig::hosts_server);

    // docs/adr/0238, step 8: a machine that serves an HTTP API takes the one
    // record a request is and answers by the one an answer is, and the server
    // refuses a request larger than the record holds in this build.
    let http_request = mesh::http_api::check_document(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
    )?;

    // SCE_MESH.md §14.4, "Keyed session pool": a machine the deployment
    // serves as a pool of sessions, one per key. Its key field is checked
    // against the requests this document serves before anything is emitted,
    // and the pool reaches codegen even with no binding, where a backend that
    // does not serve one refuses it.
    // docs/adr/0114, D1 and D4: the document and the deployment agree about
    // the machine's journal before its pool is resolved, and a pool that
    // follows journals takes their entries in as it takes requests, each
    // keyed by the field `key_from` names, or each its one session's when
    // `key_from` is `none`.
    let followed_events = mesh::topology::followed_entry_events(
        &effective_machine_name,
        &deploy_cfg,
        deploy_dir,
        reading,
    )?;
    mesh::topology::check_journal(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
        &followed_events,
    )?;
    // docs/adr/0114, D5 and Open question 1: a document reads only its own
    // journal and those its machine follows.
    mesh::topology::check_journal_reads(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
        &deploy_cfg,
        deploy_dir,
        reading,
    )?;
    // docs/adr/0243, D2 and D4: a session pulls only into a stream the deployment names its
    // machine to pull, of a page whose records are the stream's schemas, each of a valid time.
    mesh::topology::check_pulls(&effective_machine_name, model, &deploy_cfg, deploy_dir)?;
    // docs/adr/0238, step 8: what a machine says of another system's things is an entry of the
    // one stream the deployment names it the `inbound` of, a record of its schemas.
    let observes =
        mesh::topology::resolve_inbound(&effective_machine_name, model, &deploy_cfg, deploy_dir)?;
    // docs/adr/0238, step 8: a person a machine says stands no more is ended by the write of a
    // session of its pool.
    mesh::topology::check_revocations(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
    )?;
    // docs/adr/0243, D5: a state takes only a journal its machine follows.
    mesh::topology::check_takes(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
    )?;
    // docs/adr/0243, D5 and D6: a call is made for the entry of a followed journal the session
    // takes no other entry of while the call runs.
    mesh::topology::check_carried(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
    )?;
    // docs/adr/0116, "Amendment of 2026-12-25": a document that reads the position its session
    // has taken in is of a machine that follows a journal, and is no child's.
    mesh::topology::check_position(
        &effective_machine_name,
        device.and_then(|d| d.machines.get(&effective_machine_name)),
        model,
    )?;
    // docs/adr/0116, D10: a document that reads the person an instance acts for
    // is bound where a person is proved.
    mesh::principal::check_bound(&effective_machine_name, model, &deploy_cfg)?;
    // docs/adr/0182, D2, and docs/adr/0116, "Amendment of 2026-12-25": the key and the position a
    // pool reads of what it is asked are read of what the machines bound to it over the store send
    // it, too.
    let stored_events =
        mesh::topology::stored_events(&effective_machine_name, &deploy_cfg, deploy_dir, reading)?;
    let keyed_pool = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.sessions.as_ref())
        .map(|sessions| {
            mesh::topology::resolve_keyed_pool_following(
                &effective_machine_name,
                sessions,
                model,
                &followed_events,
                &stored_events,
            )
        })
        .transpose()?
        // docs/adr/0114, D4: the journals the pool takes in, as its deployment
        // names them.
        .map(|pool| mesh::topology::KeyedPool {
            follows: device
                .and_then(|d| d.machines.get(&effective_machine_name))
                .map(|m| m.follows.clone())
                .unwrap_or_default(),
            // docs/adr/0238, step 8: and the stream its sessions say.
            observes,
            ..pool
        });

    // docs/adr/0109, D12: the values the machine's deployment supplies,
    // checked against what its document declares before anything is emitted.
    // A configuration written in the deployment is written beside the machine
    // as the JSON its generated reader reads at start, whatever else the
    // machine needs of the transport; one in a file is the host's to read.
    let config_files: Vec<(String, String)> = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .map(|entry| {
            mesh::deploy_config::check_machine_config(&effective_machine_name, entry, model)
        })
        .transpose()?
        .flatten()
        .map(|json| {
            (
                mesh::deploy_config::config_file_name(&effective_machine_name),
                json,
            )
        })
        .into_iter()
        .collect();

    // SCE_MESH.md section 10.11 (docs/adr/0109, D10): a checkpoint holds the
    // machine's saved state, so `persistence: checkpoint` on a document that
    // saves nothing is refused before anything is emitted.
    let machine_entry = device.and_then(|d| d.machines.get(&effective_machine_name));
    if machine_entry.is_some_and(|m| m.persistence.is_some())
        && forge::static_lowering::saved_shape_text(model).is_none()
    {
        return Err(mesh::error::CodegenError::PersistenceWithoutSavedState {
            machine: effective_machine_name.clone(),
        }
        .into());
    }
    // What the machine keeps durable, which only the Rust host core keeps
    // (`CodegenError::DurableReceiptUnsupported`), and how its durable
    // dialing bindings send.
    let durable = machine_entry.is_some_and(|m| {
        m.persistence.is_some()
            || m.bindings
                .values()
                .any(|binding| binding.receipt() == mesh::deploy::ReceiptMode::Durable)
    });
    let machine_receipt = machine_entry
        .and_then(|m| m.receipt)
        .unwrap_or(mesh::deploy::ReceiptConfig::DEFAULT);

    // docs/adr/0113, D7: a deployment that declares an open machine reaches
    // codegen for each of its machines, with a binding or without, where a
    // backend that serves none refuses it by that machine's name.
    let open_machine = deploy_cfg.first_open_machine();
    // docs/adr/0113, D4 and D6: the terms each open machine's members are
    // held to, which a machine bound to one carries in its peer table.
    let open_members = deploy_cfg.open_members();
    // docs/adr/0182, D2: the keyed pool of each machine this one is bound to over the store, read
    // from that machine's document, by which a send to it is keyed. Read only for a backend whose
    // host core carries the binding: every other refuses it where the machine is generated.
    let store_pools = if !no_std
        && mesh::transport::host_core_languages("store").contains(&language)
    {
        mesh::topology::store_peer_pools(&effective_machine_name, &deploy_cfg, deploy_dir, reading)?
    } else {
        std::collections::BTreeMap::new()
    };

    // SCE_MESH.md §16.5 wire-21: a partition may produce no
    // conventional `<send target="#X">` traffic and still need a
    // transport.h that opens inter-partition shm channels for
    // ParallelRegionDone forwarding. Detected purely from the wire-21
    // routing fields populated by `inject_partition_context_for`; an
    // unpartitioned codegen always sees both empty and falls through
    // to the legacy early-return.
    let has_wire21_routing = !model.partition_wire21_outbound_routes.is_empty()
        || !model.partition_wire21_inbound_sources.is_empty();

    // SCE_MESH.md §9.6.2 wire 14/20 — a machine that issues a remote SCXML
    // invoke (outbound peer) or is named as a remote invoke target by any
    // sibling (inbound peer) needs `<machine>_transport.h` to open the
    // ScxmlInvokeChannel pairs, even when no conventional bindings/
    // subscriptions/server/custom_tcp-listen/wire-21-routing exists. Same
    // shape as the wire-21 early-return guard above.
    let has_scxml_remote_wire = !model.scxml_remote_outbound_peers.is_empty()
        || !model.scxml_remote_inbound_peers.is_empty();

    // Stage 2b.1: circular dependency detection (SCE_MESH.md §mesh-7.7).
    // Placed ahead of the no-transport early return below because the
    // check is about `<invoke>` edges, not about whether this machine
    // emits transport code — a machine can sit on a ring while owning
    // no binding of its own, and that is exactly the machine whose
    // silence would hide the ring. Warnings only: the section marks the
    // check conservative, so a build is never failed on a cycle that a
    // deadline or guard may break.
    let (invoke_wait_cycles, cycles_truncated) = mesh::topology::detect_invoke_wait_cycles(
        &effective_machine_name,
        model,
        &deploy_cfg,
        deploy_dir,
        reading,
    )?;
    if cycles_truncated {
        // No silent caps: say so rather than let an operator read a
        // bounded list as the complete one.
        eprintln!(
            "Warning: SCE_MESH.md §7.7 cycle search for '{effective_machine_name}' stopped at the \
             report limit — more invoke rings may exist than are listed."
        );
    }

    if resolved.is_empty()
        && server_binding.is_none()
        && keyed_pool.is_none()
        && open_machine.is_none()
        && !has_custom_tcp_listen
        && !has_wire21_routing
        && !has_scxml_remote_wire
    {
        // No bindings, so no resolved ID is consumed; the configurations were
        // read all the same, and are inputs of the run. The machine's own
        // configuration is written whether or not it has a transport.
        return Ok(MeshResult {
            output: generator::GeneratedOutput {
                files: config_files,
                deps: external_resolution.configs.iter().cloned().collect(),
                ..Default::default()
            },
            dynamic_target_sends,
            deadline_override_notices,
            auto_subscriptions,
            subscription_lint_notices,
            distributability_merge_notices,
            distributability_snapshot_notices,
            invoke_wait_cycles,
            resolved_targets: resolved,
            device: deploy_cfg
                .device_name_for_machine(&effective_machine_name)
                .map(str::to_string),
        });
    }

    // Stage 2c: pattern capability validation — architectural check.
    // A transport that lacks a required capability is a design error.
    if !resolved.is_empty() {
        let pattern_violations =
            mesh::topology::validate_pattern_capability(&summary, &deploy_cfg, &model.name);
        if !pattern_violations.is_empty() {
            return Err(mesh::error::TopologyError::PatternCapabilityViolation {
                sender: model.name.clone(),
                violations: pattern_violations,
            }
            .into());
        }

        // Stage 2d: event coverage — implementation check.
        let receiver_models = mesh::topology::load_receiver_models(
            &resolved,
            &deploy_cfg,
            deploy_dir,
            &model.name,
            reading,
        )?;
        let uncovered = mesh::topology::check_sender_event_coverage(
            &model.name,
            &summary,
            &receiver_models,
            &deploy_cfg,
        );
        if !uncovered.is_empty() {
            return Err(mesh::error::TopologyError::UncoveredEvents {
                sender: model.name.clone(),
                findings: uncovered,
            }
            .into());
        }
    }

    // Stage 3: transport codegen. Device-shared transport configs are read
    // directly from the device's `transports:` block; no merging/validation
    // pass is needed because the schema makes shared config structurally
    // singular (one entry per transport type per device).
    //
    // Use effective_machine_name for device lookup — model.name is the file
    // stem (e.g. "motor_zenoh_multi") which may differ from the deploy.yaml
    // key (e.g. "motor") when the SCXML name attribute is used.
    // `device` + `machine_subscriptions` are hoisted above the Stage 2b
    // call so the same slice feeds synthesis and codegen.
    let zenoh_session = device.and_then(|d| d.transports.zenoh_keyexpr.as_ref());
    let someip_config = device.and_then(|d| d.transports.someip.as_ref());
    let custom_tcp_config = device.and_then(|d| d.transports.custom_tcp.as_ref());
    let dds_config = device.and_then(|d| d.transports.dds.as_ref());
    // SCE_MESH.md §10.6.1: per-machine ordering buffer timings. The
    // `resolved_ordering_timings` helper supplies the absent-section
    // defaults from a single source (deploy::DEFAULT_*), so a
    // pure-receiver machine that never enters this branch and a fully
    // configured one share the same constants.
    let machine_ordering = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .map_or_else(
            mesh::deploy::OrderingTimings::default_const,
            mesh::deploy::MachineConfig::resolved_ordering_timings,
        );
    // SCE_MESH.md §10.5: per-machine duplicate-suppression window. Same
    // single-source shape as the ordering timings above — a machine that
    // declares no `dedup:` section and one that declares the default
    // reach codegen identically.
    let machine_dedup = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .map_or_else(
            mesh::deploy::DedupConfig::default_const,
            mesh::deploy::MachineConfig::resolved_dedup,
        );
    // SCE Mesh §16.7 row 8 (PEER_PARTITIONED): opt-in Zenoh liveliness
    // tokens. Absent section on the machine ⇒ `None`, and the template
    // emits zero liveliness code for that machine. `LivelinessConfig`
    // is `Copy`, so we flatten with `copied()` rather than holding a
    // reference across the codegen boundary.
    let machine_liveliness = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.liveliness);
    // SCE Mesh §10.10: opt-in per-machine outbound buffer. Absent
    // section ⇒ `None`, and the template emits zero buffer code for
    // that machine. `OutboundBufferConfig` is `Copy`, so we flatten
    // with `copied()`-equivalent (`and_then(|m| m.outbound_buffer)`
    // already produces an owned value).
    let machine_outbound_buffer = device
        .and_then(|d| d.machines.get(&effective_machine_name))
        .and_then(|m| m.outbound_buffer);
    let template_base =
        locate_template_base().map_err(|missing| mesh::error::CodegenError::TemplateRead {
            path: "tools/codegen/templates".to_string(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, missing.to_string()),
        })?;
    // SCE_MESH.md §16.5 wire-21 partition routes — threaded through to
    // codegen so the per-partition shm channel constants and members
    // can be emitted alongside the conventional per-`<send>` transport
    // wiring. Empty maps are a no-op in the template.
    let partition_self_name = model.partition_self_name.clone();
    let partition_wire21_outbound = model.partition_wire21_outbound_routes.clone();
    let partition_wire21_inbound = model.partition_wire21_inbound_sources.clone();
    let scxml_remote_outbound_peers = model.scxml_remote_outbound_peers.clone();
    let scxml_remote_inbound_peers = model.scxml_remote_inbound_peers.clone();
    // SCE Mesh RFC F.X-1: compute the deploy-wide §9.6 SOMEIP scxml-invoke
    // service ID map once. The validator already ran inside
    // `parse_deploy_str` above, so any overflow / pin / collision error
    // would have surfaced there; reaching this point means the deploy is
    // assignable and the function returns Ok. Codegen reads self's ID and
    // each peer's ID from this map to emit per-target constants instead of
    // `serviceIdForMachine(...)` constexpr calls.
    let someip_invoke_service_ids = mesh::deploy::assign_someip_invoke_service_ids(&deploy_cfg)?;
    // RFC F.X-3: §16.4 region-liveness service IDs live in the disjoint
    // [0x8180, 0x81FF] sub-range of the SCE-reserved space. The deploy
    // validator already ran inside `parse_deploy_str` above, so any
    // overflow / pin / collision error would have surfaced there;
    // reaching this point means the deploy is assignable. Codegen reads
    // self's partition-keyed liveness ID and each sibling partition's ID
    // from this map to emit per-target constants
    // (`SCE_LIVENESS_SERVICE_SELF` and
    // `SCE_LIVENESS_SERVICE_PEER_<sibling_partition>`).
    let someip_liveness_service_ids =
        mesh::deploy::assign_someip_liveness_service_ids(&deploy_cfg)?;
    // RFC F.X-4: §16.7 row 8 SOME/IP machine-level liveness service IDs
    // live in the disjoint [0x8280, 0x82FF] sub-range. The deploy
    // validator already ran inside `parse_deploy_str` above, so any
    // overflow / pin / collision error would have surfaced there;
    // reaching this point means the deploy is assignable. Codegen reads
    // self's machine-keyed liveness ID and each peer machine's ID from
    // this map to emit per-target constants
    // (`SCE_MACHINE_LIVENESS_SERVICE_SELF` and
    // `SCE_MACHINE_LIVENESS_SERVICE_PEER_<peer_machine>`).
    let someip_machine_liveness_service_ids =
        mesh::deploy::assign_someip_machine_liveness_service_ids(&deploy_cfg)?;
    // docs/adr/0152, D1, D4 and D9: the values a machine publishes to
    // subscribers are held by its document as its deployment says, and their
    // cursors fit the body of a request; then a machine that publishes values,
    // or whose instances may subscribe to them, is refused by every backend
    // whose Mesh core serves no subscription.
    mesh::subscribable::check_document(&effective_machine_name, model, &deploy_cfg)?;
    mesh::codegen::refuse_subscriptions(
        &effective_machine_name,
        mesh::subscribable::role(&deploy_cfg, &effective_machine_name),
        language,
    )?;
    // What of them the backend that serves them keeps, or the refusal of a
    // value it does not.
    let subscription_values =
        mesh::subscribable::values(&effective_machine_name, model, &deploy_cfg)?;
    let mut output = mesh::codegen::generate_mesh(
        mesh::codegen::MeshCodegenInputs {
            machine_name: &model.name,
            deploy_machine_name: &effective_machine_name,
            device_name: deploy_cfg.device_name_for_machine(&effective_machine_name),
            targets: &resolved,
            server: server_binding.as_ref(),
            zenoh_session,
            someip_config,
            custom_tcp_config,
            dds_config,
            subscriptions: machine_subscriptions,
            machine_ordering,
            machine_dedup,
            machine_liveliness,
            machine_outbound_buffer,
            partition_self_name: partition_self_name.as_deref(),
            partition_wire21_outbound: &partition_wire21_outbound,
            partition_wire21_inbound: &partition_wire21_inbound,
            scxml_remote_outbound_peers: &scxml_remote_outbound_peers,
            scxml_remote_inbound_peers: &scxml_remote_inbound_peers,
            someip_invoke_service_ids: &someip_invoke_service_ids,
            someip_liveness_service_ids: &someip_liveness_service_ids,
            someip_machine_liveness_service_ids: &someip_machine_liveness_service_ids,
            deployment_machines: deploy_cfg
                .topology
                .values()
                .map(|device| device.machines.len())
                .sum(),
            source_location: model.source_location.as_ref(),
            template_base: &template_base,
            sessions: keyed_pool.as_ref(),
            durable,
            machine_receipt,
            open_machine,
            open: machine_entry.is_some_and(mesh::deploy::MachineConfig::is_open),
            open_members: &open_members,
            store_pools: &store_pools,
            http_request,
            journal: machine_entry.is_some_and(|m| m.journal),
            no_std,
            values: &subscription_values,
        },
        language,
    )?;
    // The external configurations the transport was resolved against are
    // inputs of it as the deploy is (`ExternalResolution::configs`).
    output
        .deps
        .extend(external_resolution.configs.iter().cloned());
    // docs/adr/0109, D12: the machine's configuration, beside its transport.
    output.files.extend(config_files);
    Ok(MeshResult {
        output,
        dynamic_target_sends,
        deadline_override_notices,
        auto_subscriptions,
        subscription_lint_notices,
        distributability_merge_notices,
        distributability_snapshot_notices,
        invoke_wait_cycles,
        resolved_targets: resolved,
        device: deploy_cfg
            .device_name_for_machine(&effective_machine_name)
            .map(str::to_string),
    })
}

/// A refusal the deployment `deploy_file` raised against the machine of
/// `document` ([`apply_deploy_model_mutations`], [`compile_mesh_transport`]),
/// placed where it was written: a refusal of a key of the deployment at that
/// key (docs/adr/0106 #76), a refusal of a statement of the document the mesh
/// stage judged on that statement (docs/adr/0114, D1). `Err` hands back a
/// refusal of neither, which each producer reports where it reports the rest
/// of its run's.
///
/// One placement for every producer of a deployed machine: `generate
/// --deploy` and the set a deployment places ([`compile_set`]).
pub fn place_mesh_refusal(
    err: mesh::error::MeshError,
    deploy_file: &str,
    document: &str,
) -> Result<CompileError, mesh::error::MeshError> {
    let in_deployment = match &err {
        mesh::error::MeshError::Deploy(refusal) => Some(
            std::fs::read_to_string(deploy_file)
                .ok()
                .and_then(|text| refusal.mark_in(&text)),
        ),
        _ => None,
    };
    if let Some(at) = in_deployment {
        return Ok(forge::error::Located::new(
            forge::error::ForgeError::from(err),
            deploy_file,
            at.map(|mark| mark.line),
            at.map(|mark| mark.col),
        ));
    }
    match err.document_location().cloned() {
        Some(at) => Ok(forge::error::Located::new(
            forge::error::ForgeError::from(err),
            document,
            at.line,
            at.col,
        )),
        None => Err(err),
    }
}

/// Validate event coverage across multiple SCXML models in a deployment.
///
/// Multi-model API: takes all models referenced by deploy.yaml and
/// cross-references send events against receiver transitions. Separate
/// from `compile_mesh_transport` because it requires all models in the
/// topology, while codegen operates per-model: the set a deployment places
/// ([`compile_set`]) holds them all, and reports what this returns.
///
/// Returns warnings (not errors) for events that have no matching handler
/// in the target machine.
pub fn validate_mesh_event_coverage(
    models: &[(&str, &SCXMLModel)],
    deploy_path: &Path,
) -> Result<Vec<mesh::topology::EventCoverageWarning>, mesh::error::MeshError> {
    let deploy_cfg = mesh::deploy::parse_deploy(deploy_path)?;
    Ok(mesh::topology::validate_event_coverage(models, &deploy_cfg))
}

/// Decide which pipeline should process `content`.
///
/// See [`Pipeline`] for the full routing table and the rationale behind
/// each case. This predicate is the single source of truth for routing
/// — the CLI dispatches on it, and any future embedding API must too.
/// SCE Protocol-Synthesis RFC §synth-5-J-2 (item C3): reject SCXML constructs
/// that are incompatible with the `sce-rust-runtime` no_std variant.
///
/// Caller invokes this only when `sce-codegen generate -l rust --no-std`
/// is in effect — the gate is `lang == Rust && no_std == true` at the
/// CLI surface. The function reads three model flags already
/// populated by the parser and analyzer:
///
/// - `model.needs_script_engine` (per-state executable content that
///   requires ECMAScript)
/// - `model.has_unresolved_external_script` (parse-time
///   `<script src=...>` the parser could not load)
/// - `model.needs_http_send` (any `<send type="BasicHTTPEventProcessor">`
///   with an http(s) target/targetexpr)
///
/// Single-diagnostic-per-call matches the worker-outbox precedent (one
/// rejection per pass; the next surfaces after the author repairs the
/// first). Axis order is **most-specific first** so the author repair
/// path names the offending construct directly:
///
/// 1. **fs-load** — `<data src="...">` (filesystem helpers gated to
///    `!no_std` in `helpers/datamodel_init.rs`).
/// 2. **invoke** — `<invoke>` (alloc-coupled `Arc`/`Mutex`/`HashMap`
///    in `helpers/invoke_processing.rs`).
/// 3. **script** — any ECMAScript cause the analyzer detects
///    (`needs_script_engine` is the broad catch-all that also flags
///    `<data expr>`, transition guards, send-expr, etc.).
/// 4. **http** — `<send type="BasicHTTPEventProcessor">` (specific
///    rejection on its own when the document is otherwise script-clean).
///
/// `document` is the SCXML basename; `locations` is a single
/// human-readable summary so downstream consumers can dispatch on
/// `key_fragments` while authors get a readable message.
///
/// Returns `Ok(())` when no axis fires. The author-visible
/// `<data src>` and `<invoke>` rejections here complement the runtime
/// crate's no_std cfg-gates; the generated `no_std` emission is
/// compile-verified end-to-end by the `sce-nostd-build-probe` thumb
/// target gate.
pub fn validate_no_std_compatibility(
    model: &model::SCXMLModel,
    scxml_path: &std::path::Path,
) -> Result<(), CompileError> {
    // NL→IR Mapping Roadmap Item 8 — the third resolver boundary, after
    // `analyzer::can_generate_static` and `lint_statechart`. Every
    // rejection below leaves through the single `?`-free return at the
    // bottom of `no_std_rejection`, so one call anchors all four codes
    // and anchors a fifth axis added later without anyone remembering
    // to (`SCE_ERROR_CONTRACT.md` §2.1.2).
    //
    // ⚠ Wiring alone would have been theatre. All four axes raised with
    // a file and no row, and `with_enclosing_anchor` can only answer
    // about a location the record carries — the identical trap
    // `lint_statechart` sat in until Item 8's previous atomic. So each
    // axis below is first given the position of the node it already
    // names in its message, and only then is the boundary useful.
    validate_no_std_compatibility_impl(model, scxml_path)
        .map_or(Ok(()), |err| Err(model.with_enclosing_anchor(err)))
}

/// The four no_std axes, each located on the node its message names.
///
/// Split from the boundary so the resolution above happens in exactly
/// one place regardless of which axis fired — the `<name>_impl` shape
/// `can_generate_static` and `lint_statechart` already use for the
/// same reason.
fn validate_no_std_compatibility_impl(
    model: &model::SCXMLModel,
    scxml_path: &std::path::Path,
) -> Option<CompileError> {
    use forge::error::GenerateError;

    let document = scxml_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    // The document the way the caller named it — §2.2. `locate` takes
    // the file half from here whenever no preprocessor remapping
    // applies, so it must be the caller's spelling, not the stem.
    // Owned rather than borrowed from `document`, which each axis below
    // moves into the record it raises.
    let diag_label: String = scxml_path
        .to_str()
        .map(str::to_string)
        .unwrap_or_else(|| document.clone());

    // SCE Protocol-Synthesis RFC §synth-5-J-2: the
    // no_std variant has zero alloc dependency. Filesystem-coupled
    // helpers in `backends/rust/runtime/src/helpers/datamodel_init.rs` are
    // gated to `!no_std`; reject `<data src="...">` up-front so the
    // generated crate never tries to call them.
    //
    // The script-engine analyzer also flags `<data src>` (it triggers
    // `needs_script_engine` via [`crate::script_engine_analyzer::collect_datamodel_causes`]),
    // so checking fs-load *before* script lets the author see the more
    // specific repair ("remove src or inline content") instead of the
    // catch-all script diagnostic.
    // Each entry keeps the `<data>` element's own position beside the
    // prose, so the record can be anchored on the first offending
    // element rather than on the document that contains it.
    let fs_sites: Vec<(Option<&forge::error::SourceLocation>, String)> =
        std::iter::empty::<(Option<String>, &model::Variable)>()
            .chain(model.variables.iter().filter_map(|v| {
                if v.src.is_empty() {
                    None
                } else {
                    Some((None, v))
                }
            }))
            .chain(model.states.iter().flat_map(|(state_id, state)| {
                state.datamodel.iter().filter_map(move |v| {
                    if v.src.is_empty() {
                        None
                    } else {
                        Some((Some(state_id.clone()), v))
                    }
                })
            }))
            .map(|(state, v)| {
                let prose = match state {
                    Some(s) => format!("<data src=\"{}\"> in state '{}'", v.src, s),
                    None => format!("<data src=\"{}\"> at document scope", v.src),
                };
                (v.source_location.as_ref(), prose)
            })
            .collect();
    if !fs_sites.is_empty() {
        // The first site, not the document: §2.1.2 reads the anchor
        // down the containment chain from wherever the record says it
        // is, so a `<data>` inside an anchored state answers with that
        // state. Naming the document instead would answer with the
        // root's anchor, which is a different and less specific
        // paragraph — and pointing a reviewer at one that does not
        // govern the defect is the one outcome worse than answering
        // nothing.
        let at = fs_sites.iter().find_map(|(loc, _)| *loc);
        let locations = fs_sites
            .iter()
            .map(|(_, prose)| prose.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Some(
            model.locate(
                GenerateError::CodegenNoStdFsLoadNotSupported {
                    document,
                    locations,
                }
                .into(),
                at,
                &diag_label,
            ),
        );
    }

    // SCE Protocol-Synthesis RFC §synth-5-J-2: invoke processing in
    // `backends/rust/runtime/src/helpers/invoke_processing.rs` is
    // whole-module gated to `!no_std` because `Arc<Mutex<Vec<…>>>` +
    // `HashMap` are alloc-coupled. `model.invokes` is the aggregated
    // flat view refreshed in `parser::refresh_invokes_view` at the end
    // of every parse, so a single non-empty check covers state-nested
    // invokes too. Checked *before* the script axis: child-invoke
    // metadata propagates `child_needs_script_engine = true` whenever
    // the child file is missing or itself script-using (parser.rs:3568
    // `parse_child_metadata`), so the broad script axis would
    // otherwise mask the invoke-specific repair.
    if !model.invokes.is_empty() {
        let n = model.invokes.len();
        let locations = if n == 1 {
            "1 <invoke> element".to_string()
        } else {
            format!("{} <invoke> elements", n)
        };
        // The first `<invoke>`, through the accessor every variant
        // answers — the four kinds differ in what an invoke does, not
        // in it being an element at a position.
        let at = model
            .invokes
            .iter()
            .find_map(|i| i.base().source_location.as_ref());
        return Some(
            model.locate(
                GenerateError::CodegenNoStdInvokeNotSupported {
                    document,
                    locations,
                }
                .into(),
                at,
                &diag_label,
            ),
        );
    }

    if model.needs_script_engine || model.has_unresolved_external_script {
        let locations = if !model.global_scripts.is_empty() {
            format!(
                "{} <script> action(s) at document scope",
                model.global_scripts.len()
            )
        } else if model.has_unresolved_external_script {
            "<script src=...> with unresolved external reference".to_string()
        } else {
            "ECMAScript executable content (analyzer-detected)".to_string()
        };
        // The analyzer already recorded where each cause was written —
        // `script_engine_causes` exists so "a gate can point at a line
        // of SCXML" — so this branch reads that rather than re-deriving
        // which construct cost the pure-static lowering. The global
        // `<script>` list is preferred when the message names it, so
        // the row and the prose agree about which element they mean.
        let at = model
            .global_scripts
            .iter()
            .find_map(|a| a.source_location.as_ref())
            .or_else(|| {
                model
                    .script_engine_causes
                    .iter()
                    .find_map(|c| c.location.as_ref())
            });
        return Some(
            model.locate(
                GenerateError::CodegenNoStdScriptNotSupported {
                    document,
                    locations,
                }
                .into(),
                at,
                &diag_label,
            ),
        );
    }

    if model.needs_http_send {
        return Some(
            model.locate(
                GenerateError::CodegenNoStdHttpNotSupported {
                    document,
                    locations:
                        "BasicHTTPEventProcessor <send> target/targetexpr (analyzer-detected)"
                            .to_string(),
                }
                .into(),
                // Recorded in the same statement that set the flag — see
                // `SCXMLModel::http_send_location`. Re-deriving it here
                // would duplicate the send-type predicate two other modules
                // already own.
                model.http_send_location.as_ref(),
                &diag_label,
            ),
        );
    }

    // docs/adr/0005, decision 3: a computed target is sent by
    // `Engine::send_to_target`, the one routing of a value read at run time, which
    // the no_std runtime does not carry — its table is alloc-coupled as the invoke
    // processing is. A machine that declares one is refused by name, as every
    // construct a target has no lowering of yet is.
    if let Some((_, send)) = model
        .sends()
        .into_iter()
        .find(|(_, send)| !send.targets.is_empty())
    {
        return Some(
            model.locate(
                GenerateError::unsupported(
                    "a <send> with a targetexpr has no Rust no_std lowering yet".to_string(),
                )
                .into(),
                send.source_location.as_ref(),
                &diag_label,
            ),
        );
    }

    // docs/SCE_TEST_PROFILE.md §12.2, §12.3: a test component is driven by the
    // profile's runtime (`sce_rust_runtime::test`), which holds a run's
    // values, queues and log on the heap and is compiled under `std` alone, so
    // its machine has no context to bind on a no_std build.
    if model.test_component.is_some() {
        return Some(
            model.locate(
                GenerateError::unsupported(format!(
                    "test-component '{}' has no Rust no_std lowering: the profile's runtime \
                     that drives it is std only (docs/SCE_TEST_PROFILE.md §12.2)",
                    model.name
                ))
                .into(),
                model.source_location.as_ref(),
                &diag_label,
            ),
        );
    }

    None
}

/// The template tree is not where this binary looks for it.
///
/// A generator installed on a machine that does not carry the source tree it
/// was built from has no templates until `SCE_TEMPLATE_DIR` names them. That is
/// a fault of the installation and no fault of a document, and it is reported
/// as one: `generate/template-load`, whose message names where it looked and
/// what to do about it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{detail}. {remedy}")]
pub struct TemplatesNotFound {
    pub detail: String,
    pub remedy: &'static str,
}

/// What an installation without its templates does about it.
const NAME_THE_INSTALLED_TEMPLATES: &str = "Set SCE_TEMPLATE_DIR to the installed templates \
     directory (e.g. /usr/local/share/sce/codegen/templates)";

impl From<TemplatesNotFound> for forge::error::GenerateError {
    fn from(missing: TemplatesNotFound) -> Self {
        Self::TemplateLoad(missing.to_string())
    }
}

/// Locate the base template directory (contains rust/, kotlin/, actions/).
///
/// The one search: the tree compiled into this binary when the run reads that
/// one ([`run_time_files::RunTimeFiles::CompiledIn`], whose base is
/// [`generator_witness::RUN_TIME_TREE`], the path the tree has in the
/// generator's sources), else `SCE_TEMPLATE_DIR`, then
/// `tools/codegen/templates` of the tree the run works in
/// ([`source_tree::find`]). Never the tree the binary was compiled in: that
/// path is the build machine's, and a binary that carried it differed in its
/// bytes by where it was built.
pub fn locate_template_base() -> Result<std::path::PathBuf, TemplatesNotFound> {
    let run_time =
        run_time_files::RunTimeFiles::of_this_run().map_err(|unknown| TemplatesNotFound {
            detail: unknown.to_string(),
            remedy: "Leave it unset, or set it to the one value it takes",
        })?;
    search_template_base(
        run_time,
        std::env::var_os("SCE_TEMPLATE_DIR").as_deref(),
        &source_tree::search_starts(),
    )
}

/// [`locate_template_base`] over what it reads from its environment: where
/// the run reads its run-time files, the directory `SCE_TEMPLATE_DIR` names,
/// if any, and the directories the search for a tree climbs from.
fn search_template_base(
    run_time: run_time_files::RunTimeFiles,
    named: Option<&std::ffi::OsStr>,
    starts: &[std::path::PathBuf],
) -> Result<std::path::PathBuf, TemplatesNotFound> {
    if run_time == run_time_files::RunTimeFiles::CompiledIn {
        // A run reads one template tree: one told both to read the copies
        // compiled in and a directory is refused rather than given either.
        if let Some(dir) = named {
            return Err(TemplatesNotFound {
                detail: format!(
                    "{}={} asks for the templates compiled into this generator, and \
                     SCE_TEMPLATE_DIR names '{}'",
                    run_time_files::VARIABLE,
                    run_time_files::COMPILED_IN,
                    Path::new(dir).display()
                ),
                remedy:
                    "Leave SCE_TEMPLATE_DIR unset in a run that reads the compiled-in templates",
            });
        }
        return Ok(std::path::PathBuf::from(generator_witness::RUN_TIME_TREE));
    }
    if let Some(dir) = named {
        let p = Path::new(dir);
        // Named, so the only place looked: a directory the operator meant and
        // that is not there is not answered by another tree.
        if !p.is_dir() {
            return Err(TemplatesNotFound {
                detail: format!(
                    "SCE_TEMPLATE_DIR names '{}', which is no directory",
                    p.display()
                ),
                remedy: NAME_THE_INSTALLED_TEMPLATES,
            });
        }
        // If pointing to a language subdir, go up one level
        if p.join("state_machine.rs.jinja2").exists() || p.join("state_machine.kt.jinja2").exists()
        {
            return Ok(p.parent().unwrap_or(p).to_path_buf());
        }
        return Ok(p.to_path_buf());
    }
    let templates = Path::new(generator_witness::RUN_TIME_TREE);
    if let Some(root) = source_tree::find_from(templates, starts) {
        return Ok(root.join(templates));
    }
    let looked: Vec<String> = starts
        .iter()
        .map(|start| format!("'{}'", start.display()))
        .collect();
    Err(TemplatesNotFound {
        detail: format!(
            "Cannot find the Jinja2 templates (no {} in or above {})",
            templates.display(),
            looked.join(", ")
        ),
        remedy: NAME_THE_INSTALLED_TEMPLATES,
    })
}

/// [`locate_template_base`] for a caller with no error to return, a build
/// script or a test: panics where it would report.
pub fn find_template_base() -> std::path::PathBuf {
    locate_template_base().unwrap_or_else(|missing| panic!("{missing}"))
}

/// Locate the Rust Jinja2 template directory.
///
/// Delegates to `find_template_dir_for(Language::Rust)` for consistent behavior.
pub fn find_template_dir() -> std::path::PathBuf {
    find_template_dir_for(generator::Language::Rust)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one search: the named directory alone when one is named, then the
    /// template tree of the first tree a start climbs to, else where it
    /// looked.
    #[test]
    fn the_template_search_names_where_it_looked() {
        let checkout = PathBuf::from(crate::PACKAGE_DIR)
            .parent()
            .expect("the crate's checkout")
            .to_path_buf();
        let inside = checkout.join("sce-build/src");
        let absent = PathBuf::from("/nonexistent/sce-templates");
        let disk = run_time_files::RunTimeFiles::SourceTree;
        let found = search_template_base(disk, None, &[absent.clone(), inside.clone()]);
        assert_eq!(found, Ok(checkout.join("tools/codegen/templates")));
        let none =
            search_template_base(disk, None, std::slice::from_ref(&absent)).expect_err("no tree");
        assert!(
            none.to_string().contains("/nonexistent/sce-templates"),
            "{none}"
        );
        let named = search_template_base(disk, Some(absent.as_os_str()), &[inside])
            .expect_err("a named directory is the only place looked");
        assert!(
            named.to_string().contains("SCE_TEMPLATE_DIR names"),
            "{named}"
        );
    }

    /// A run that reads the compiled-in templates is given the path the tree
    /// has in the generator's sources, whatever tree a search would find, and
    /// one that also names a directory is refused rather than given either.
    #[test]
    fn a_run_that_reads_the_compiled_in_templates_searches_no_tree() {
        let compiled_in = run_time_files::RunTimeFiles::CompiledIn;
        let checkout = PathBuf::from(crate::PACKAGE_DIR);
        assert_eq!(
            search_template_base(compiled_in, None, std::slice::from_ref(&checkout)),
            Ok(PathBuf::from(generator_witness::RUN_TIME_TREE))
        );
        let both = search_template_base(
            compiled_in,
            Some(checkout.as_os_str()),
            std::slice::from_ref(&checkout),
        )
        .expect_err("a run reads one template tree");
        assert!(
            both.to_string().contains("SCE_TEMPLATE_DIR names"),
            "{both}"
        );
    }

    /// A statechart declaring its transition function: a nested state, an
    /// event two states take, and a top-level `<final>`.
    const DECLARING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:transition-function="emit" version="1.0" initial="idle" name="lamp" datamodel="null">
  <state id="idle"><transition event="on" target="lit"/></state>
  <state id="lit" initial="dim">
    <state id="dim"><transition event="up" target="bright"/></state>
    <state id="bright"/>
    <transition event="off" target="idle"/>
    <transition event="break" target="done"/>
  </state>
  <final id="done"/>
</scxml>"#;

    fn codes_of(refused: &[CompileError]) -> Vec<&'static str> {
        use crate::forge::diagnostic::ToDiagnostics;
        refused
            .iter()
            .map(|record| record.error.to_diagnostics()[0].code.as_str())
            .collect()
    }

    /// A machine that runs a standard host type its lane does not serve is
    /// refused on the `<invoke>` that runs it (docs/adr/0107, D8): the row the
    /// refusal carries is the row it reaches the wire with.
    #[test]
    fn a_standard_type_a_lane_does_not_serve_is_refused_on_its_invoke() {
        use forge::standard_host::{refuse_unserved_in, HostLane, StandardHostType};
        const PARTLY_SERVED: &[StandardHostType] = &[StandardHostType {
            invoke_type: "x-probe-op",
            request: None,
            result: "probe_result",
            served_by: &[HostLane::Generated(generator::Language::Rust)],
            by_key_ring: false,
        }];
        let model = parser::SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
  <state id="s">
    <invoke type="x-probe-op" id="op"/>
  </state>
</scxml>"#,
                "probe",
            )
            .expect("the probe parses");
        let kotlin = HostLane::Generated(generator::Language::Kotlin);
        let refused = refuse_unserved_in(&model, kotlin, PARTLY_SERVED)
            .expect_err("kotlin does not serve x-probe-op");
        let located = locate_codegen_error(refused, "probe.scxml", &model);
        assert_eq!(
            codes_of(std::slice::from_ref(&located)),
            ["codegen/standard-host-type-not-served"]
        );
        assert_eq!(
            located.location.line,
            Some(3),
            "the refusal is placed on the <invoke>, not on the document"
        );
    }

    /// What the library hands out is the producer's table of the document, the
    /// one every generated function renders.
    #[test]
    fn a_declaring_document_yields_the_producers_function() {
        let function = transition_function_from_string(DECLARING, "lamp.scxml")
            .unwrap_or_else(|refused| panic!("refused: {:?}", codes_of(&refused)));
        let mut model = parser::SCXMLParser::new()
            .parse_string(DECLARING, "lamp.scxml")
            .expect("parse");
        analyzer::analyze(&mut model, "lamp.scxml");
        assert_eq!(function, model::TransitionFunction::of(&model));
        assert_eq!(function.initial, "idle");
        assert_eq!(function.transition("bright", "off"), Some("idle"));
        assert_eq!(function.transition("idle", "on"), Some("dim"));
        assert_eq!(
            function.state("bright").map(|s| s.configuration.clone()),
            Some(vec!["lit".to_string(), "bright".to_string()])
        );
    }

    /// The declaration is what holds a document to §2.21, so a document
    /// without it is not read as a function of itself.
    #[test]
    fn a_document_that_does_not_declare_the_function_is_refused() {
        let undeclared = DECLARING.replace(r#"sce:transition-function="emit""#, "");
        let refused = transition_function_from_string(&undeclared, "lamp.scxml").unwrap_err();
        assert_eq!(codes_of(&refused), ["validation/missing-attribute"]);
        assert_eq!(refused[0].location.file, "lamp.scxml");
    }

    /// Every refusal, not the first: each is a separate repair, and a program
    /// that reads the function at build time reports them in one run.
    #[test]
    fn every_refusal_of_the_declaration_is_returned() {
        let acting = DECLARING
            .replace(
                r#"<transition event="on" target="lit"/>"#,
                r#"<transition event="on" target="lit"><log label="on"/></transition>"#,
            )
            .replace(
                r#"<transition event="up" target="bright"/>"#,
                r#"<transition event="up" target="bright"><log label="up"/></transition>"#,
            );
        let refused = transition_function_from_string(&acting, "lamp.scxml").unwrap_err();
        assert_eq!(
            codes_of(&refused),
            [
                "scxml/transition-function-rule",
                "scxml/transition-function-rule"
            ]
        );
    }

    /// The digest is the run's: a route that writes files adds it beside the
    /// function, which stays the document's.
    #[test]
    fn a_run_binds_its_digest_beside_the_function() {
        let mut model = parser::SCXMLParser::new()
            .parse_string(DECLARING, "lamp.scxml")
            .expect("parse");
        analyzer::analyze(&mut model, "lamp.scxml");
        bind_run_digest(&mut model, &"cd".repeat(32));
        let emitted = model.emitted_transition_function.clone().expect("bound");
        assert_eq!(emitted.source_hash, "cd".repeat(32));
        assert_eq!(emitted.function, model::TransitionFunction::of(&model));
    }

    /// The typed entry point surfaces `ValidationError::DynamicFeatures`
    /// as a structured `Located<ForgeError>` so Rust consumers can
    /// dispatch on the variant instead of parsing the human message.
    /// Pins the post-Task-D invariant that parser+analyzer failures
    /// travel the wire contract end-to-end for both WASM/JS (String
    /// shim) and in-process Rust callers (typed).
    #[test]
    fn typed_entry_exposes_structured_validation_error() {
        use forge::error::ForgeError;
        use scxml_semantic::{InitialStateScope, ScxmlSemanticError};
        // `initial="nope"` names a non-existent state — §wire-W5 D3
        // refit: this is a hard semantic violation, NOT a "dynamic
        // feature". Pre-W5 surface routed through
        // `ValidationError::DynamicFeatures`; W5 splits to
        // `ScxmlSemanticError::InitialStateUnknown` mapping to the
        // existing `validation/invalid-reference` wire code.
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="nope" name="typed_probe">
    <state id="s1"/>
</scxml>"##;
        let err = compile_from_string_typed(scxml, "typed_probe", &[])
            .expect_err("initial points at undeclared state must reject");
        assert!(
            matches!(
                err.error,
                ForgeError::Scxml(ref boxed)
                    if matches!(
                        **boxed,
                        ScxmlSemanticError::InitialStateUnknown {
                            ref state_id,
                            scope: InitialStateScope::DocumentRoot,
                            ..
                        } if state_id == "nope"
                    ),
            ),
            "expected ScxmlSemanticError::InitialStateUnknown(state_id=\"nope\", scope=DocumentRoot), \
             got: {:?}",
            err.error,
        );
    }

    // ── C11 backend foundation (RFC §synth-5-J-1, M1) ─────────────────
    //
    // M2 (this commit) replaces the M1 InvalidConfig boundary with a
    // working emitter for the minimum vertical slice (test355 — flat,
    // datamodel-less, eventless). The M1 tests pinned that the boundary
    // *rejected* C11; the M2 tests pin that the same boundary now
    // *accepts* C11 and produces a `.h` + `.c` pair, so a future
    // regression that re-routes C11 through `InvalidConfig` (e.g. by
    // grouping it with Python in a fall-through arm) still trips a test.
    //
    // Sister tests for FromStr live in `generator::tests`.

    /// Forge cpp procedure codegen emits the bytes-typed cap-check
    /// guard around an `<assign location="X" expr="_event.data"/>` when
    /// `X` is a `<data sce:type="bytes" sce:max-size="N"/>` slot. This
    /// pins the bounded-bytes cap contract's
    /// cpp half: heap-backed runtime raises `error.execution` through
    /// the shared `run_procedure` loop instead of throwing or letting
    /// the assign silently overflow. Companion tests in
    /// `forge::validate` cover the static (parse-time) cap-consistency
    /// check; this test covers the runtime-emitted guard.
    #[test]
    fn forge_cpp_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Cpp)
            .expect("forge cpp codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        // Event enum must always include ErrorExecution so the cap-check
        // guard has a target — even when no fixture transition matches it.
        assert!(
            body.contains("ErrorExecution"),
            "Event::ErrorExecution must be emitted; full source:\n{body}",
        );

        // executeTransitionActions returns std::optional<Event> so an
        // assign-time raise can be routed back through processTransition.
        assert!(
            body.contains("std::optional<Event> executeTransitionActions"),
            "executeTransitionActions must return std::optional<Event>; full source:\n{body}",
        );

        // The bytes-typed assign must be wrapped with the cap-check
        // pattern: capture into temp, check size against the resolved
        // cap (32 from the explicit annotation), raise ErrorExecution
        // on overflow, otherwise std::move into the slot.
        assert!(
            body.contains("_scope_tmp"),
            "bytes-typed assign must use the temp-then-check shape; full source:\n{body}",
        );
        assert!(
            body.contains("if (_scope_tmp.size() > 32)"),
            "cap-check must use the resolved cap (32 from sce:max-size); full source:\n{body}",
        );
        assert!(
            body.contains("return Event::ErrorExecution"),
            "cap violation path must raise Event::ErrorExecution; full source:\n{body}",
        );
        assert!(
            body.contains("v_seed = std::move(_scope_tmp)"),
            "successful path must std::move into the slot; full source:\n{body}",
        );
    }

    /// Forge Rust procedure codegen mirrors cpp's contract (commit 3a)
    /// for the cap-check raise path: a bytes-typed assign wraps in a
    /// temp+check shape, returns `Some(Event::ErrorExecution)` on
    /// overflow, and the procedure runtime's `execute_transition_actions`
    /// signature returns `Option<Event>`. Companion to
    /// `forge_cpp_procedure_emits_bytes_cap_check`; together they pin
    /// the 1:1 cpp↔Rust lift of the bounded-bytes cap-check contract.
    #[test]
    fn forge_rust_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("forge rust codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        // Always-emitted Event::ErrorExecution variant.
        assert!(
            body.contains("ErrorExecution"),
            "Event::ErrorExecution must be emitted in Rust enum; full source:\n{body}",
        );

        // execute_transition_actions returns Option<Event> (signature
        // mirror of cpp's std::optional<Event>).
        assert!(
            body.contains("fn execute_transition_actions(&mut self, source: State, tr_index: usize) -> Option<Event>"),
            "execute_transition_actions must return Option<Event>; full source:\n{body}",
        );

        // Bytes-typed assign uses the temp-then-check shape.
        assert!(
            body.contains("let _scope_tmp"),
            "bytes-typed assign must use temp shape; full source:\n{body}",
        );
        assert!(
            body.contains("if _scope_tmp.len() > 32"),
            "cap-check must use the resolved cap (32 from sce:max-size); full source:\n{body}",
        );
        assert!(
            body.contains("return Some(Event::ErrorExecution)"),
            "cap violation path must raise Event::ErrorExecution; full source:\n{body}",
        );
        assert!(
            body.contains("self.v_seed = _scope_tmp"),
            "successful path must move into the slot; full source:\n{body}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: link kind happy path. A
    /// well-formed `<sce:kind="link">` document with udp class +
    /// framer ref and no events → Rust generator emits a
    /// `<Pascal><T: LinkTx<W>, W: LinkTxWorld + Link>` wrapper struct that
    /// routes RX through the world's `Link` and TX through the
    /// `sce-link-runtime::Driver` of a body of the seam `link_tx`
    /// (docs/adr/0170, the amendment of order step 3, item 12). Asserts presence of the
    /// load-bearing tokens (struct decl + impl block + trait import +
    /// LINK_CLASS / FRAMER_REF / BACKPRESSURE constants) so codegen
    /// drift fails the build. A link that declares events is generated
    /// against its imported codecs: `tests/link_event_paths.rs`.
    #[test]
    fn link_rust_happy_path_emits_wrapper_struct() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("forge rust codegen must succeed for a well-formed link");
        assert_eq!(out.files.len(), 1, "link emits a single .rs file");
        let (filename, body) = &out.files[0];
        assert_eq!(filename, "udp_scout.rs");

        // `sce_link_runtime` import is the contract anchor — a drift
        // here means the generated code lost its trait surface.
        assert!(
            body.contains(
                "use sce_link_runtime::{Driver, Link, LinkError, LinkTx, LinkTxWorld, RxFrame}"
            ),
            "generated link must import the trait surface; full source:\n{body}",
        );

        // Pascal-cased wrapper over a body of `link_tx` and its world.
        assert!(
            body.contains("pub struct UdpScout<T: LinkTx<W>, W: LinkTxWorld + Link> {")
                && body.contains("    driver: Driver<T, W>,"),
            "wrapper must hold a driver of a body over its world; full source:\n{body}",
        );
        assert!(
            body.contains("impl<T: LinkTx<W>, W: LinkTxWorld + Link> UdpScout<T, W>"),
            "wrapper must have an inherent impl block; full source:\n{body}",
        );

        // Author-declared static metadata round-trips into constants.
        assert!(
            body.contains("LINK_CLASS: &'static str = \"udp\""),
            "link-class must round-trip as a const; full source:\n{body}",
        );
        assert!(
            body.contains("FRAMER_REF: &'static str = \"scout_frame_codec\""),
            "framer ref must round-trip as a const; full source:\n{body}",
        );
        assert!(
            body.contains("BACKPRESSURE: &'static str = \"drop\""),
            "backpressure policy must round-trip as a const; full source:\n{body}",
        );

        // RX / TX entry points threading through the trait.
        assert!(
            body.contains("self.driver.rx()"),
            "rx() must delegate to the driver; full source:\n{body}",
        );
        assert!(
            body.contains("self.driver.tx(bytes)"),
            "tx() must hand the slice to the driver, which makes it the seam's bytes; \
             full source:\n{body}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: link kind reject — missing
    /// `<sce:framer ref>` raises the dedicated `link/framer-missing`
    /// diagnostic at parse time, not at codegen. Pairs with the
    /// happy-path test above to verify the framer requirement is
    /// load-bearing (RFC §synth-5-C "Codegen contract" — RX/TX paths thread
    /// through `framer.decode()` / `framer.encode()`).
    #[test]
    fn link_no_framer_rejects_via_link_framer_missing() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:backpressure>drop</sce:backpressure>
  <sce:events>
    <sce:inbound event="scout.hello.received"/>
  </sce:events>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let err = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect_err("link without <sce:framer ref> must reject");
        let diags = err.to_diagnostics();
        assert_eq!(diags.len(), 1, "single diagnostic for missing framer");
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::LinkFramerMissing),
            "must be DiagnosticCode::LinkFramerMissing; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("<sce:framer ref="),
            "message must name the missing element; got {}",
            d.message,
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: `<sce:link-class>` body text
    /// outside the closed enum (RFC §synth-5-C — `udp` /
    /// `tcp` / `serial` / `websocket` / `raw_eth`) is caught by the
    /// XSD `linkClassType` enumeration in the default pipeline,
    /// surfacing as `xml/schema-validation` to the author. The
    /// dedicated `link/link-class-unknown` parser arm exists as a
    /// schema-skipped fallback (vendored builds without the
    /// `schemas/` directory) — exactly the same dual-path shape as
    /// `validation/unsupported-kind` for `sce:kind="bogus"`. The
    /// wire-format of the parser-arm diagnostic is locked by the
    /// `forge/link-link-class-unknown` golden in
    /// `forge_golden_entries`; this test pins the user-visible
    /// behavior in the standard XSD-validated pipeline.
    #[test]
    fn link_unknown_class_in_default_pipeline_routes_via_xsd() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udpx</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:events>
    <sce:inbound event="scout.hello.received"/>
  </sce:events>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let err = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect_err("link with unknown <sce:link-class> body must reject");
        let diags = err.to_diagnostics();
        assert!(
            !diags.is_empty(),
            "at least one diagnostic for unknown class"
        );
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::XmlSchemaValidation),
            "default pipeline must surface XmlSchemaValidation \
             (XSD enum); got {:?}. The dedicated LinkLinkClassUnknown \
             arm fires only when XSD is skipped (sce-build vendored \
             without schemas/) — see the wire-format golden \
             `forge/link-link-class-unknown` for the parser-arm shape.",
            d.code,
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: `<sce:backpressure>` element is
    /// required on every link kind. Earlier behaviour tolerated the missing
    /// element by parser-side defaulting to `drop`; now the
    /// absence is a hard error (`link/backpressure-undeclared`) so
    /// authors must declare `drop` / `block` / `signal-event`
    /// intentionally. The repair is structural element-add, so the
    /// fix surface is None and the message prose enumerates the
    /// three legal bodies.
    #[test]
    fn link_missing_backpressure_rejects_via_link_backpressure_undeclared() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:events>
    <sce:inbound event="scout.hello.received"/>
  </sce:events>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let err = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect_err("link without <sce:backpressure> must reject");
        let diags = err.to_diagnostics();
        assert_eq!(diags.len(), 1, "single diagnostic for missing backpressure");
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::LinkBackpressureUndeclared),
            "must be DiagnosticCode::LinkBackpressureUndeclared; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("<sce:backpressure>"),
            "message must name the missing element; got {}",
            d.message,
        );
        assert!(
            d.message.contains("drop|block|signal-event"),
            "message must enumerate the three legal policies; got {}",
            d.message,
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: `<sce:link-class>` must be admitted by
    /// the deploy-resolved `platform.os`. The strict-literal matrix at
    /// [`forge::model::LinkClass::admits_os`] mirrors RFC §synth-5-C
    /// — `serial` admits `bare_metal` only. Compiling an `udp_scout`-style
    /// link with `<sce:link-class>serial</sce:link-class>` against a
    /// `platform: { class: ap, os: linux }` machine raises
    /// `link/class-unsupported-on-target`. The new entry
    /// [`compile_forge_with_deploy`] is the only path that fires this
    /// diagnostic; the deploy-unaware [`compile_forge_from_string`] path
    /// stays silent (absent-input silent-skip) so the 6 existing link tests are unaffected.
    #[test]
    fn link_serial_on_linux_target_rejects_via_link_class_unsupported_on_target() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        // Minimal deploy.yaml authoring `linux_node` with platform.os=linux.
        // `DeployConfig` nests machines under devices via `topology.<device>.
        // machines.<machine>` per `mesh::deploy::DeployConfig`'s shape.
        let deploy_yaml = r#"
version: "1.0"
topology:
  ap_device:
    machines:
      linux_node:
        source: serial_console.scxml
        platform:
          class: ap
          os: linux
"#;
        let deploy = mesh::deploy::parse_deploy_str(deploy_yaml).expect("deploy.yaml parses");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="serial_console" version="1.0">
  <sce:link-class>serial</sce:link-class>
  <sce:framer ref="serial_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "serial_console",
            diagnostic_label: "serial_console.scxml",
        };
        let err = compile_forge_with_deploy(
            scxml,
            label,
            generator::Language::Rust,
            Some(&deploy),
            Some("linux_node"),
        )
        .expect_err("serial link on linux target must reject");
        let diags = err.to_diagnostics();
        assert_eq!(
            diags.len(),
            1,
            "single diagnostic for class-unsupported-on-target"
        );
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::LinkClassUnsupportedOnTarget),
            "must be DiagnosticCode::LinkClassUnsupportedOnTarget; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("`serial`"),
            "message must name the offending class; got {}",
            d.message,
        );
        assert!(
            d.message.contains("`linux`"),
            "message must name the target os; got {}",
            d.message,
        );
        assert!(
            d.message.contains("bare_metal"),
            "message must enumerate the admitted OS axis; got {}",
            d.message,
        );

        // Skip-when-no-deploy: the same SCXML compiled via the
        // deploy-unaware entry passes parse + validate (it only fails
        // later at codegen-on-non-MCU which is a different diagnostic).
        // Verifying the η check is layered on top of the existing
        // pipeline rather than added to it.
        let no_deploy_err =
            compile_forge_with_deploy(scxml, label, generator::Language::Rust, None, None);
        // Either succeeds (rust accepts MCU-class kinds on AP code path
        // via the codegen-matrix) or fails for codegen reasons unrelated
        // to η — what matters is η does NOT fire.
        if let Err(e) = no_deploy_err {
            for d in e.to_diagnostics() {
                assert!(
                    !matches!(d.code, DiagnosticCode::LinkClassUnsupportedOnTarget),
                    "η must not fire when deploy is None; got {:?}",
                    d.code,
                );
            }
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C / §synth-5-J-4: link is the first
    /// `KindClass::McuClass` kind. Authoring against kotlin/go/python
    /// raises `codegen/mcu-class-kind-on-non-mcu-language` via the
    /// existing A6 gate at `codegen_matrix::check`; C++ prints a link
    /// (docs/adr/0233, D4). Asserting on each non-MCU backend so a future
    /// refactor cannot accidentally flip a backend into the McuClass match
    /// arm.
    #[test]
    fn link_on_non_mcu_languages_rejects_via_codegen_matrix() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        for lang in [
            generator::Language::Kotlin,
            generator::Language::Go,
            generator::Language::Python,
        ] {
            let label = DocumentLabel {
                identifier: "udp_scout",
                diagnostic_label: "udp_scout.scxml",
            };
            let err = compile_forge_from_string(scxml, label, lang)
                .err()
                .unwrap_or_else(|| panic!("link must reject on {lang:?}"));
            let diags = err.to_diagnostics();
            assert_eq!(diags.len(), 1);
            assert!(
                matches!(
                    diags[0].code,
                    DiagnosticCode::CodegenMcuClassKindOnNonMcuLanguage
                ),
                "{lang:?} link emit must raise mcu-class-kind-on-non-mcu-language; got {:?}",
                diags[0].code,
            );
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-C: link kind c11 happy path. Same
    /// fixture as the rust happy test → C11 generator emits a header
    /// composing a `sce_forge_link_t` driver via the canonical Linux-
    /// kernel separate-vtable shape (`const sce_forge_link_ops_t *ops` +
    /// `void *self`). Asserts presence of the load-bearing tokens
    /// (contract include + wrapper struct + init/rx/tx static-inline
    /// helpers + LINK_CLASS / LINK_FRAMER_REF / LINK_BACKPRESSURE
    /// macros + ops-pointer dispatch) so codegen drift fails the
    /// build. The dispatch goes through
    /// `self->driver.ops->rx(self->driver.self, out)` — pattern (a)
    /// inline-vtable would route through `self->driver.rx(...)` with
    /// no `ops` indirection, so this assertion is what locks the
    /// shape.
    #[test]
    fn link_c11_happy_path_emits_struct_of_fnptrs() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed link");
        assert_eq!(out.files.len(), 1, "link emits a single .h file");
        let (filename, body) = &out.files[0];
        assert_eq!(filename, "udp_scout.h");

        // Header guard pin (mirrors `algorithm.h` / `codec.h` shape).
        assert!(
            body.contains("#ifndef SCE_C_GENERATED_UDP_SCOUT_H"),
            "header must declare the SCE_C_GENERATED_UDP_SCOUT_H guard; full source:\n{body}",
        );

        // `sce/c/forge/link.h` is the contract anchor — a drift here
        // means the generated code lost its driver-handle surface.
        assert!(
            body.contains("#include \"sce/c/forge/link.h\""),
            "generated link must include the contract header; full source:\n{body}",
        );

        // Wrapper struct composes a `sce_forge_link_t` by value.
        assert!(
            body.contains("sce_forge_link_t driver;"),
            "wrapper must compose a sce_forge_link_t driver; full source:\n{body}",
        );
        assert!(
            body.contains("} udp_scout_link_t;"),
            "wrapper struct must be typedef'd as udp_scout_link_t; full source:\n{body}",
        );

        // Init/rx/tx are static-inline helpers (header-only).
        assert!(
            body.contains("static inline void udp_scout_link_init("),
            "init helper must be emitted; full source:\n{body}",
        );
        assert!(
            body.contains("static inline bool udp_scout_link_rx("),
            "rx helper must be emitted; full source:\n{body}",
        );
        assert!(
            body.contains("static inline sce_forge_link_status_t udp_scout_link_tx("),
            "tx helper must return sce_forge_link_status_t; full source:\n{body}",
        );

        // Separate-vtable dispatch: the indirection goes
        // through `ops` rather than per-instance function pointers.
        // This assertion is the load-bearing pin for the textbook
        // Linux-kernel pattern decision.
        assert!(
            body.contains("self->driver.ops->rx(self->driver.self, out)"),
            "rx dispatch must route through `ops` (separate vtable); full source:\n{body}",
        );
        assert!(
            body.contains("self->driver.ops->tx(self->driver.self, frame)"),
            "tx dispatch must route through `ops` (separate vtable); full source:\n{body}",
        );

        // Author-declared static metadata round-trips into #defines
        // (C11 idiom; rust mirror uses `pub const`).
        assert!(
            body.contains("#define UDP_SCOUT_LINK_CLASS \"udp\""),
            "link-class must round-trip as a #define; full source:\n{body}",
        );
        assert!(
            body.contains("#define UDP_SCOUT_LINK_FRAMER_REF \"scout_frame_codec\""),
            "framer ref must round-trip as a #define; full source:\n{body}",
        );
        assert!(
            body.contains("#define UDP_SCOUT_LINK_BACKPRESSURE \"drop\""),
            "backpressure policy must round-trip as a #define; full source:\n{body}",
        );
    }

    /// docs/adr/0233, D4: a link a C++ machine imports is printed in C++ over
    /// the C11 driver handle. The byte endpoint of a link that declares no
    /// `<sce:events>` row holds `sce_forge_link_t` by value and dispatches
    /// through its `ops` table, as the C11 link does, in the link's own
    /// namespace.
    #[test]
    fn link_cpp_happy_path_holds_the_c11_driver_handle() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Cpp)
            .expect("forge cpp codegen must succeed for a well-formed link");
        assert_eq!(out.files.len(), 1, "link emits a single header");
        let (_, body) = &out.files[0];
        for token in [
            "#ifndef SCE_FORGE_UDP_SCOUT_H",
            "#include \"sce/c/forge/link.h\"",
            "namespace SCE::Generated::UdpScout {",
            "class UdpScout {",
            "sce_forge_link_t driver_;",
            "return driver_.ops->rx(driver_.self, &out);",
            "return driver_.ops->tx(driver_.self, frame);",
            "inline constexpr const char LINK_CLASS[] = \"udp\";",
            "inline constexpr const char LINK_BACKPRESSURE[] = \"drop\";",
        ] {
            assert!(
                body.contains(token),
                "the C++ link must hold `{token}`; full source:\n{body}"
            );
        }
        // A byte endpoint decodes nothing, so it names no codec and no event.
        assert!(
            !body.contains("sce/forge/codec.h") && !body.contains("enum class Inbound"),
            "a link with no events row prints no event surface; full source:\n{body}"
        );
    }

    /// Forge Kotlin procedure codegen mirrors cpp/Rust commit 3a/3b
    /// contract: bytes-typed assigns wrap in temp+check, return
    /// Event.ErrorExecution on overflow, executeTransitionActions
    /// signature now returns `Event?` per RFC §8 commit 3c.
    #[test]
    fn forge_kotlin_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Kotlin)
            .expect("forge kotlin codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        assert!(
            body.contains("ErrorExecution"),
            "Event.ErrorExecution must be emitted in Kotlin enum; full source:\n{body}",
        );
        assert!(
            body.contains(
                "override fun executeTransitionActions(source: State, trIndex: Int): Event?"
            ),
            "executeTransitionActions must return Event?; full source:\n{body}",
        );
        assert!(
            body.contains("scopeTmp"),
            "bytes-typed assign must use temp shape; full source:\n{body}",
        );
        assert!(
            body.contains("if (scopeTmp.size > 32)"),
            "cap-check must use the resolved cap (32 from sce:max-size); full source:\n{body}",
        );
        assert!(
            body.contains("return Event.ErrorExecution"),
            "cap violation path must raise Event.ErrorExecution; full source:\n{body}",
        );
    }

    /// Forge Go procedure codegen mirrors cpp/Rust/Kotlin contract:
    /// bytes-typed assigns wrap in scopeTmp+check shape, return
    /// (eventErrorExecution, true) on overflow per RFC §8 commit 3d.
    /// Go uses (raised, ok) tuple instead of Optional<Event> per
    /// idiomatic Go convention.
    #[test]
    fn forge_go_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Go)
            .expect("forge go codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        assert!(
            body.contains("eventErrorExecution"),
            "eventErrorExecution must be emitted in Go const block; full source:\n{body}",
        );
        assert!(
            body.contains("ExecuteTransitionActions(source int, trIndex int) (int, bool)"),
            "ExecuteTransitionActions must return (int, bool); full source:\n{body}",
        );
        assert!(
            body.contains("scopeTmp"),
            "bytes-typed assign must use scopeTmp shape; full source:\n{body}",
        );
        assert!(
            body.contains("if len(scopeTmp) > 32"),
            "cap-check must use the resolved cap (32); full source:\n{body}",
        );
        assert!(
            body.contains("return eventErrorExecution, true"),
            "cap violation path must return (eventErrorExecution, true); full source:\n{body}",
        );
    }

    /// Forge Python procedure codegen mirrors cpp/Rust/Kotlin/Go
    /// contract: bytes-typed assigns wrap in _scope_tmp+check shape,
    /// return Event.ErrorExecution on overflow per RFC §8 commit 3e.
    /// Python uses Optional[int] for the Optional<Event> analogue.
    #[test]
    fn forge_python_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Python)
            .expect("forge python codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        assert!(
            body.contains("ErrorExecution = 1"),
            "Event.ErrorExecution must be in IntEnum; full source:\n{body}",
        );
        assert!(
            body.contains("def _execute_transition_actions"),
            "_execute_transition_actions present; full source:\n{body}",
        );
        assert!(
            body.contains("-> Optional[int]"),
            "_execute_transition_actions must return Optional[int]; full source:\n{body}",
        );
        assert!(
            body.contains("_scope_tmp = "),
            "bytes-typed assign must use _scope_tmp shape; full source:\n{body}",
        );
        assert!(
            body.contains("if len(_scope_tmp) > 32"),
            "cap-check must use the resolved cap (32); full source:\n{body}",
        );
        assert!(
            body.contains("return Event.ErrorExecution"),
            "cap violation path must return Event.ErrorExecution; full source:\n{body}",
        );
    }

    /// Forge C11 procedure L2 codegen completes the 6-backend
    /// contract (cpp/Rust/Kotlin/Go/Python + C11) for the bytes
    /// cap-check raise path. C uses a stack-bounded
    /// sce_forge_bytes_t struct (no heap) and a
    /// (raised, event) tuple analogue from
    /// sce/c/forge/procedure.h. RFC §8 commit 4a — codegen path
    /// only; conformance harness wiring lands in commit 4b.
    #[test]
    fn forge_c11_procedure_emits_bytes_cap_check() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" initial="req" version="1.0">
  <datamodel>
    <data id="seed" sce:type="bytes" sce:direction="internal" sce:max-size="32"/>
  </datamodel>
  <state id="req">
    <onentry><send sce:service="Probe" sce:response-max-size="32"/></onentry>
    <transition event="ok" target="done">
      <assign location="seed" expr="_event.data"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bytes_probe",
            diagnostic_label: "bytes_probe.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a bytes-bounded probe");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];

        // Always-emitted EVENT_ERROR_EXECUTION enum value.
        assert!(
            body.contains("EVENT_ERROR_EXECUTION"),
            "C11 enum must include EVENT_ERROR_EXECUTION; full source:\n{body}",
        );
        // Cap-check raise typedef from the new runtime header.
        assert!(
            body.contains("sce_forge_procedure_raise_t"),
            "execute_transition_actions must return sce_forge_procedure_raise_t; full source:\n{body}",
        );
        // Bytes-typed assign uses the temp+check shape with the
        // resolved cap (32 from sce:max-size).
        assert!(
            body.contains("sce_forge_bytes_t _scope_tmp"),
            "bytes-typed assign must use _scope_tmp shape; full source:\n{body}",
        );
        assert!(
            body.contains("if (_scope_tmp.len > 32)"),
            "cap-check must use the resolved cap (32); full source:\n{body}",
        );
        // Raise path sets _r.raised + _r.event = ErrorExecution.
        assert!(
            body.contains("_r.raised = true"),
            "cap violation path must set _r.raised; full source:\n{body}",
        );
    }

    #[test]
    fn compile_from_string_lang_c11_emits_h_and_c_pair() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="c11_probe" initial="s">
  <state id="s"/>
</scxml>"##;
        // Resolve the template root the same way `find_template_dir_for(C11)`
        // does so this test runs from any cargo invocation directory.
        let template_dir = find_template_dir_for(generator::Language::C11);
        let templates: Vec<(String, String)> = collect_templates_for_test(&template_dir);
        let template_refs: Vec<(&str, &str)> = templates
            .iter()
            .map(|(n, c)| (n.as_str(), c.as_str()))
            .collect();
        let out = compile_from_string_lang_typed(
            scxml,
            "c11_probe",
            &template_refs,
            generator::Language::C11,
        )
        .expect("C11 statechart codegen must succeed for the minimum fixture");
        // Pair shape: `<stem>_sm.h` + `<stem>_sm.c`, both non-empty.
        let names: Vec<&str> = out.files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(
            names.contains(&"c11_probe_sm.h"),
            "C11 output must include c11_probe_sm.h: {names:?}"
        );
        assert!(
            names.contains(&"c11_probe_sm.c"),
            "C11 output must include c11_probe_sm.c: {names:?}"
        );
        for (name, body) in &out.files {
            assert!(!body.is_empty(), "C11 emitted empty body for {name}");
        }
    }

    /// Walk the template directory recursively and collect every `.jinja2`
    /// into `(relative_name, content)` pairs — the same shape that
    /// `compile_from_string_lang_typed` expects for the WASM-compatible
    /// path. Test-only helper so we exercise the string-template path
    /// without spawning a separate test for the filesystem path.
    fn collect_templates_for_test(base: &std::path::Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        fn walk(base: &std::path::Path, cur: &std::path::Path, out: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(cur).expect("read template dir") {
                let entry = entry.expect("dir entry");
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("jinja2") {
                    let rel = path.strip_prefix(base).expect("strip prefix");
                    let name = rel.to_string_lossy().replace('\\', "/");
                    let content = std::fs::read_to_string(&path).expect("read template");
                    out.push((name, content));
                }
            }
        }
        walk(base, base, &mut out);
        out
    }

    #[test]
    fn find_template_dir_for_c11_returns_template_root() {
        let dir = find_template_dir_for(generator::Language::C11);
        // M2 land: `find_template_dir_for(C11)` returns the shared
        // template root (matching the C++ arm) so `load_templates`
        // walks both `<root>/c/state_machine.{h,c}.jinja2` and the
        // root-level shared templates (`license_header.jinja2`,
        // `actions/*.jinja2`) in one pass.
        assert!(
            dir.exists(),
            "C11 template root must exist: {}",
            dir.display()
        );
        let c_subdir = dir.join("c");
        assert!(
            c_subdir.exists(),
            "C11 templates must live under <root>/c/: {}",
            c_subdir.display()
        );
        assert!(
            c_subdir.join("state_machine.h.jinja2").exists(),
            "C11 must ship state_machine.h.jinja2 at <root>/c/: {}",
            c_subdir.display()
        );
        assert!(
            c_subdir.join("state_machine.c.jinja2").exists(),
            "C11 must ship state_machine.c.jinja2 at <root>/c/: {}",
            c_subdir.display()
        );
    }

    /// Regression guard for the bug fixed in this commit: a server whose
    /// only reply path is a spontaneous eventgroup notification (no RPC
    /// pair, no FieldAccess pair) must still trigger
    /// `inject_server_response_sends` so the SM generator sees the
    /// synthetic `<send>` alongside the `<raise>`. Before the fix,
    /// eventgroup-only servers hit the `server_pairs.is_empty() &&
    /// field_access_pairs.is_empty()` early return; the raise emitted
    /// but the mesh send callback never fired.
    ///
    /// Pre-fix behaviour was masked on the multi fixture because a
    /// field.get pair happened to produce the same response event
    /// name as the eventgroup push — SCE Mesh §8.1's pure-push case
    /// (spontaneous `field.notify.X` from a sensor.update trigger)
    /// was therefore never exercised until the dedicated unsubscribe
    /// fixture landed.
    #[test]
    fn inject_server_model_mutations_handles_eventgroup_only_server() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_inject_eventgroup_only_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            events:
              "event.subscribe.speed":
                event_group: speed_group
      motor:
        source: motor.scxml
        server:
          transport: someip
          service: motor_control
          events:
            "field.notify.vehicle_speed":
              event_group: speed_group
"##;
        let vsomeip = r##"{
  "applications": [{"name": "brake_app"}],
  "services": [{
    "name": "motor_control",
    "service": "0x2000",
    "instance": "0x0001",
    "eventgroups": [{"name": "speed_group", "eventgroup": "0x0002", "events": ["0x8002"]}]
  }]
}
"##;
        // Motor has ONLY a spontaneous raise — no field.get/field.set pair,
        // no RPC pair. This is the exact shape the bug bit on.
        let motor_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="motor" initial="ready">
    <state id="ready">
        <transition event="sensor.update" target="ready">
            <raise event="field.notify.vehicle_speed"/>
        </transition>
    </state>
</scxml>"##;
        let brake_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="brake" initial="idle">
    <state id="idle"/>
</scxml>"##;
        fs::write(tmp.join("deploy.yaml"), deploy).unwrap();
        fs::write(tmp.join("vsomeip.json"), vsomeip).unwrap();
        fs::write(tmp.join("motor.scxml"), motor_scxml).unwrap();
        fs::write(tmp.join("brake.scxml"), brake_scxml).unwrap();

        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("motor.scxml").to_str().unwrap())
            .expect("parse motor");

        let injected =
            inject_server_model_mutations(&mut model, &tmp.join("deploy.yaml")).expect("inject");

        assert!(
            !injected.is_empty(),
            "eventgroup-only server should trigger injection; got empty vec"
        );

        // The motor's single transition now carries a [raise, send] pair
        // instead of the naked raise. Find it and assert the shape.
        let ready_state = model.states.get("ready").expect("ready state exists");
        let transition = ready_state
            .transitions
            .iter()
            .find(|t| t.event == "sensor.update")
            .expect("sensor.update transition exists");
        assert_eq!(
            transition.actions.len(),
            2,
            "transition must have raise + injected send (got {} actions)",
            transition.actions.len()
        );
        assert_eq!(transition.actions[0].action_type, "raise");
        assert_eq!(transition.actions[0].event, "field.notify.vehicle_speed");
        assert_eq!(transition.actions[1].action_type, "send");
        assert_eq!(transition.actions[1].event, "field.notify.vehicle_speed");
        assert_eq!(transition.actions[1].target, "#motor");

        let _ = fs::remove_dir_all(&tmp);
    }

    // ── SCE_MESH.md §9.6 remote-invoke classifier ─────────────────────

    /// The deploy config used by the remote-invoke classifier tests.
    /// Declares `parent` and `worker` on the same device; the classifier
    /// only cares about `device_for_machine()` membership, so a single
    /// device with both machines is enough to pin the behaviour.
    fn two_machine_deploy_cfg() -> mesh::deploy::DeployConfig {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent:
        source: parent.scxml
      worker:
        source: worker.scxml
"#;
        mesh::deploy::parse_deploy_str(yaml).expect("parse deploy yaml")
    }

    fn parse_parent(scxml: &str) -> SCXMLModel {
        parser::SCXMLParser::new()
            .parse_string(scxml, "parent")
            .expect("parse parent scxml")
    }

    /// Baseline: `<invoke type="scxml" src="#worker">` where `worker` is a
    /// distinct declared machine must be flagged as remote so C++ codegen
    /// emits the §9.6.2 wire-14 dispatch rather than the local-invoke path.
    #[test]
    fn remote_mesh_invoke_flagged_when_src_references_declared_peer() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &two_machine_deploy_cfg(), "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert_eq!(info.remote_mesh_target.as_deref(), Some("worker"));
    }

    /// WASM-mode inline-content invoke (`parse_string`, no `base_dir`)
    /// keeps `src` empty because the parser cannot write the synth
    /// sibling without a filesystem; the classifier therefore finds
    /// nothing to strip the `#` prefix from and leaves the entry
    /// alone. End-to-end inline synthesis (§9.6.6 rule 2) is covered
    /// by the W3C 191/192/253 ctest suite once a real sibling dir is
    /// in play.
    #[test]
    fn inline_content_invoke_left_unflagged() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c"><state id="c"/></scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &two_machine_deploy_cfg(), "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert!(
            info.remote_mesh_target.is_none(),
            "WASM-mode inline-content invoke must not be flagged; got {:?}",
            info.remote_mesh_target
        );
    }

    /// SCE_MESH.md §9.6.6 rule 3: a target whose deploy.yaml partition
    /// matches the parent's partition is a local invoke — the mesh
    /// wire would introduce a needless hop. Covers the upgraded
    /// partition-aware classifier; pre-upgrade the classifier would
    /// have flagged this as remote on pure "declared peer" grounds.
    #[test]
    fn same_partition_peer_not_flagged_remote() {
        let deploy = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      parent: { source: parent.scxml }
      worker: { source: worker.scxml }
partitions:
  grouped:
    machines: [parent, worker]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
"#;
        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must parse");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &cfg, "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert!(
            info.remote_mesh_target.is_none(),
            "same-partition peer must not be flagged remote; got {:?}",
            info.remote_mesh_target,
        );
    }

    /// §9.6.6 rule 3 cross-partition: distinct partitions ⇒ distinct
    /// OS processes ⇒ mesh hop. Classifier flags as remote so the
    /// C++ codegen takes the §10.7.1 Session F path.
    #[test]
    fn cross_partition_peer_flagged_remote() {
        let deploy = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      parent: { source: parent.scxml }
      worker: { source: worker.scxml }
partitions:
  left:
    machines: [parent]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
  right:
    machines: [worker]
    contains:
      invokes:
        - { machine: worker, invoke: dummy }
"#;
        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must parse");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &cfg, "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert_eq!(
            info.remote_mesh_target.as_deref(),
            Some("worker"),
            "cross-partition peer must be flagged remote",
        );
    }

    /// Self-reference (`src="#parent"`) is almost certainly an author
    /// mistake, but classification-wise it is not remote — the machine
    /// cannot `<invoke>` itself as a peer. Leaving it unflagged preserves
    /// the existing local-invoke error surface (unresolved child SCXML).
    #[test]
    fn self_reference_not_flagged_remote() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#parent" id="inv0"/>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &two_machine_deploy_cfg(), "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert!(info.remote_mesh_target.is_none());
    }

    /// SCE_MESH.md §9.6 codegen-shape exclusivity. When the same machine
    /// is both a mesh peer (inbound `<invoke src="#<this>">`) and a local
    /// invoke target (inbound `<invoke src="<this>.scxml">`) within the
    /// same deployment, the two child-SM shapes conflict and the build
    /// must reject with `ScxmlInvokeTargetConflict`. Absence of either
    /// shape passes through cleanly.
    #[test]
    fn scxml_invoke_target_conflict_rejected_when_both_shapes_present() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_invoke_target_conflict_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent_local:
        source: parent_local.scxml
      parent_mesh:
        source: parent_mesh.scxml
      worker:
        source: worker.scxml
"##;
        // parent_local takes the W3C local-file shape: src resolves to
        // worker.scxml via the sibling dir (same tempdir).
        let parent_local_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent_local">
  <state id="s1">
    <invoke type="scxml" src="worker.scxml" id="inv0"/>
  </state>
</scxml>"##;
        // parent_mesh takes the mesh shape: src starts with `#`.
        let parent_mesh_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent_mesh">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;

        fs::write(tmp.join("deploy.yaml"), deploy).unwrap();
        fs::write(tmp.join("parent_local.scxml"), parent_local_scxml).unwrap();
        fs::write(tmp.join("parent_mesh.scxml"), parent_mesh_scxml).unwrap();
        fs::write(tmp.join("worker.scxml"), worker_scxml).unwrap();

        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("worker.scxml").to_str().unwrap())
            .expect("parse worker");

        let err = inject_partition_context_for(
            &mut model,
            &tmp.join("deploy.yaml"),
            None,
            &DocumentReading::default(),
        )
        .expect_err("must reject when worker is both mesh peer and local invoke target");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeTargetConflict {
                    machine,
                    inbound_peers,
                    local_invoker,
                    local_src,
                } => {
                    assert_eq!(machine, "worker");
                    assert_eq!(inbound_peers, vec!["parent_mesh".to_string()]);
                    assert_eq!(local_invoker, "parent_local");
                    assert_eq!(local_src, "worker.scxml");
                }
                other => panic!("expected ScxmlInvokeTargetConflict, got {other:?}"),
            },
            other => panic!("expected ScxmlInvokeTargetConflict, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&tmp);
    }

    /// The exclusivity verdict of a run that holds the deployment's documents
    /// in memory (a `--plan` run, which writes nothing) is the verdict of the
    /// run that writes them to disk. The worker's own document and the one
    /// that invokes it by its file are compared by `confine::canonicalize`,
    /// which keys a held document as the file it is once written; keyed by
    /// the file system alone, the held worker had no key and the check passed.
    #[test]
    fn a_plan_and_a_writing_run_reach_the_same_invoke_target_verdict() {
        let deploy = r##"version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent_local:
        source: parent_local.scxml
      parent_mesh:
        source: parent_mesh.scxml
      worker:
        source: worker.scxml
"##;
        let documents = [
            (
                "parent_local.scxml",
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent_local">
  <state id="s1">
    <invoke type="scxml" src="./worker.scxml" id="inv0"/>
  </state>
</scxml>"##,
            ),
            (
                "parent_mesh.scxml",
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent_mesh">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##,
            ),
            (
                "worker.scxml",
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="done" name="worker">
  <final id="done"/>
</scxml>"##,
            ),
        ];
        let worker_text = documents[2].1;

        /// The conflict a run reports, or `None` when it reports none.
        type Verdict = Option<(String, Vec<String>, String, String)>;
        let verdict = |folder: &Path| -> Verdict {
            let mut worker = parser::SCXMLParser::new()
                .parse_string(worker_text, "worker")
                .expect("parse worker");
            match inject_partition_context_for(
                &mut worker,
                &folder.join("deploy.yaml"),
                None,
                &DocumentReading::default(),
            ) {
                Ok(_) => None,
                Err(mesh::error::MeshError::Deploy(boxed)) => match *boxed {
                    mesh::error::DeployError::ScxmlInvokeTargetConflict {
                        machine,
                        inbound_peers,
                        local_invoker,
                        local_src,
                    } => Some((machine, inbound_peers, local_invoker, local_src)),
                    other => panic!("expected ScxmlInvokeTargetConflict, got {other:?}"),
                },
                Err(other) => panic!("expected ScxmlInvokeTargetConflict, got {other:?}"),
            }
        };

        // The run that writes: every document on disk beside the deploy.
        let written = tempfile::tempdir().expect("tempdir");
        std::fs::write(written.path().join("deploy.yaml"), deploy).unwrap();
        for (name, text) in &documents {
            std::fs::write(written.path().join(name), text).unwrap();
        }
        let on_disk = verdict(written.path());

        // The run that plans: only the deploy on disk, the documents held.
        let planned = tempfile::tempdir().expect("tempdir");
        std::fs::write(planned.path().join("deploy.yaml"), deploy).unwrap();
        let held: Vec<(PathBuf, String)> = documents
            .iter()
            .map(|(name, text)| (planned.path().join(name), text.to_string()))
            .collect();
        assert!(!planned.path().join("worker.scxml").exists());
        let in_memory = crate::confine::with_documents(held, || verdict(planned.path()));

        assert_eq!(
            on_disk,
            Some((
                "worker".to_string(),
                vec!["parent_mesh".to_string()],
                "parent_local".to_string(),
                "./worker.scxml".to_string(),
            )),
            "the writing run does not refuse the worker invoked in both shapes",
        );
        assert_eq!(
            in_memory, on_disk,
            "a run that holds the documents judges the deployment otherwise than the run \
             that writes them",
        );
    }

    /// SCE_MESH.md §9.6 codegen-shape exclusivity — the absence path.
    /// When only one shape is present (here: mesh-only), the validator
    /// must accept cleanly so the round-trip W3C workers and pure mesh
    /// topologies continue to build. Also pins `is_remote_invoke_target`
    /// population through the same call path so downstream template
    /// authors can rely on the flag's definition.
    #[test]
    fn scxml_invoke_target_mesh_only_accepted_and_flag_set() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_invoke_target_mesh_only_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent_mesh:
        source: parent_mesh.scxml
      worker:
        source: worker.scxml
"##;
        let parent_mesh_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent_mesh">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;

        fs::write(tmp.join("deploy.yaml"), deploy).unwrap();
        fs::write(tmp.join("parent_mesh.scxml"), parent_mesh_scxml).unwrap();
        fs::write(tmp.join("worker.scxml"), worker_scxml).unwrap();

        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("worker.scxml").to_str().unwrap())
            .expect("parse worker");

        let ctx = inject_partition_context_for(
            &mut model,
            &tmp.join("deploy.yaml"),
            None,
            &DocumentReading::default(),
        )
        .expect("mesh-only worker must accept");
        // Partition context not required — single-device deploy.
        assert!(!ctx);
        assert_eq!(
            model.scxml_remote_inbound_peers,
            vec![model::ScxmlRemotePeerBinding::new("parent_mesh")],
        );
        assert!(
            model.is_remote_invoke_target,
            "mesh-peer worker must have is_remote_invoke_target set for the codegen-shape seam"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// `#<name>` that does not match any declared machine — e.g., author
    /// typo or a reference to something that was never registered —
    /// stays unflagged. The local W3C invoke lookup path reports the
    /// unresolved child with its existing diagnostic.
    #[test]
    fn unknown_peer_name_not_flagged_remote() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#nonexistent" id="inv0"/>
  </state>
</scxml>"##;
        let mut model = parse_parent(scxml);
        classify_remote_scxml_invokes(&mut model, &two_machine_deploy_cfg(), "parent");
        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert!(info.remote_mesh_target.is_none());
    }

    /// End-to-end §9.6.6 rule 3 override. Author places the
    /// synthesised child on a different partition than the parent;
    /// deploy validation admits the override-style topology entry and
    /// the classifier flags the synth as remote so C++ codegen emits
    /// the §10.7.1 Session F scaffold. Inline `<content>` is captured
    /// on the invoke as [`ScxmlInvokeInfo::inline_child`] so the
    /// child-side metadata (`child_needs_script_engine` etc.) is
    /// populated from the in-memory submodel rather than a sibling
    /// `.scxml` file on disk.
    #[test]
    fn synth_invoke_override_flagged_remote() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_synth_override_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent:
        source: parent.scxml
      parent__sce_synth_invoke__inv0:
        source: parent__sce_synth_invoke__inv0.scxml
partitions:
  p_main:
    machines: [parent]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
  p_remote:
    machines: [parent__sce_synth_invoke__inv0]
    contains:
      invokes:
        - { machine: parent__sce_synth_invoke__inv0, invoke: unused }
"##;
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done">
          <final id="done"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;

        fs::write(tmp.join("deploy.yaml"), deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();

        // parse_file captures the inline `<content>` submodel on the
        // invoke (no disk side-effect); `inject_partition_context_for`
        // and the classifier consume the in-memory child without
        // needing a sibling file.
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent with inline content");

        // Validate only the classification axis; partition-coverage
        // rule 1 is out of scope here (the fixture uses `unused`
        // invoke ids on the synth side to satisfy rule 10 non-empty).
        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must admit override");
        classify_remote_scxml_invokes(&mut model, &cfg, "parent");

        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert_eq!(
            info.remote_mesh_target.as_deref(),
            Some("parent__sce_synth_invoke__inv0"),
            "override-partitioned synth must be flagged remote",
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// §9.6.6 rule 3 default. Parent and inline-content invoke run in
    /// the same partition (the synth's implicit inheritance). The
    /// classifier must leave the synth local so the generated code
    /// uses the local child-session path, matching W3C test191/192/253
    /// semantics under a partitioned deploy.
    #[test]
    fn synth_invoke_default_inherits_parent_partition_local() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_synth_default_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    machines:
      parent:
        source: parent.scxml
partitions:
  p_main:
    machines: [parent]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
"##;
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done">
          <final id="done"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;

        fs::write(tmp.join("deploy.yaml"), deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();

        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent with inline content");

        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must parse");
        classify_remote_scxml_invokes(&mut model, &cfg, "parent");

        let state = model.states.get("s1").expect("s1 present");
        let info = match &state.invokes[0] {
            model::Invoke::Scxml(i) => i,
            other => panic!("expected Scxml invoke, got {other:?}"),
        };
        assert!(
            info.remote_mesh_target.is_none(),
            "default-inheritance synth must stay local; got {:?}",
            info.remote_mesh_target,
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// §9.6.6 rule 3 override — peer-collection layer. The parser keeps
    /// inline `<content>` in-memory on [`ScxmlInvokeInfo::inline_child`]
    /// and rewrites `src` to `#<synth>` for classification — the on-disk
    /// parent.scxml still carries inline content with no `src=`
    /// attribute. The synth-side inbound scan therefore needs the
    /// `__sce_synth_invoke__` infix inversion to recover its parent
    /// as an inbound peer; this test pins that contract by running
    /// `collect_scxml_remote_peers` from **both** sides of the same
    /// override fixture used by `synth_invoke_override_flagged_remote`.
    #[test]
    fn synth_invoke_override_wires_both_peer_sides() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_synth_peers_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      parent:
        source: parent.scxml
      parent__sce_synth_invoke__inv0:
        source: parent__sce_synth_invoke__inv0.scxml
partitions:
  p_main:
    machines: [parent]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
  p_remote:
    machines: [parent__sce_synth_invoke__inv0]
    contains:
      invokes:
        - { machine: parent__sce_synth_invoke__inv0, invoke: unused }
"##;
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done">
          <final id="done"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;

        let deploy_path = tmp.join("deploy.yaml");
        fs::write(&deploy_path, deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();

        // Parse parent — inline `<content>` is captured as an in-memory
        // submodel on the invoke (no disk side-effect).
        let mut parent_model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent with inline content");

        // §9.6.6 contract: inline child is pre-parsed and lives on the
        // invoke, not on disk. Snapshot it now (cloned) for the synth-side
        // peer-collection pass below; mutating `parent_model` afterwards
        // does not touch the cloned submodel.
        let mut synth_model = parent_model
            .states
            .get("s1")
            .and_then(|s| s.invokes.first())
            .and_then(|inv| match inv {
                model::Invoke::Scxml(i) => i.inline_child.as_deref().cloned(),
                _ => None,
            })
            .expect("parser must have captured the inline child in-memory");
        assert!(
            !tmp.join("parent__sce_synth_invoke__inv0.scxml").exists(),
            "parser must not write the synth sibling to disk",
        );

        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must admit override");

        classify_remote_scxml_invokes(&mut parent_model, &cfg, "parent");
        let siblings = deployed_siblings(&cfg, "parent", &tmp, &DocumentReading::default())
            .expect("the siblings are read");
        collect_scxml_remote_peers(&mut parent_model, &cfg, "parent", &siblings);

        assert_eq!(
            parent_model.scxml_remote_outbound_peers,
            vec![model::ScxmlRemotePeerBinding::new(
                "parent__sce_synth_invoke__inv0",
            )],
            "parent must list synth as outbound peer",
        );
        assert!(
            parent_model.scxml_remote_inbound_peers.is_empty(),
            "synth does not invoke back into parent; inbound must stay empty (got {:?})",
            parent_model.scxml_remote_inbound_peers,
        );

        // Now the synth side. The in-memory submodel contains only
        // `<final>` so it has no invokes of its own. The inbound scan
        // across siblings would miss the parent (parent.scxml still has
        // inline content, no `src=` attribute), so the §9.6.6 rule-3
        // infix inversion is what produces the correct inbound peer set.

        classify_remote_scxml_invokes(&mut synth_model, &cfg, "parent__sce_synth_invoke__inv0");
        let siblings = deployed_siblings(
            &cfg,
            "parent__sce_synth_invoke__inv0",
            &tmp,
            &DocumentReading::default(),
        )
        .expect("the siblings are read");
        collect_scxml_remote_peers(
            &mut synth_model,
            &cfg,
            "parent__sce_synth_invoke__inv0",
            &siblings,
        );

        assert!(
            synth_model.scxml_remote_outbound_peers.is_empty(),
            "synth body has no invokes; outbound must be empty (got {:?})",
            synth_model.scxml_remote_outbound_peers,
        );
        assert_eq!(
            synth_model.scxml_remote_inbound_peers,
            vec![model::ScxmlRemotePeerBinding::new("parent")],
            "synth must recognize its parent as an inbound peer via the \
             __sce_synth_invoke__ infix inversion (rule-3 override)",
        );
        assert!(
            synth_model.is_remote_invoke_target,
            "synth with a cross-partition parent must emit WorkerSessionHost",
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// §9.6.6 rule 3 default (same partition) — peer-collection layer.
    /// The synth inherits the parent's partition, classifier keeps the
    /// invoke local, and the peer collection must NOT wire the parent
    /// as a mesh inbound peer either. Otherwise the synth would emit a
    /// WorkerSessionHost for a partner that never publishes wire-14,
    /// corrupting the local child-session path shared with W3C
    /// test191/192/253.
    #[test]
    fn synth_invoke_default_does_not_wire_parent_inbound() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_synth_peers_local_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    machines:
      parent:
        source: parent.scxml
partitions:
  p_main:
    machines: [parent]
    contains:
      invokes:
        - { machine: parent, invoke: inv0 }
"##;
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done">
          <final id="done"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;

        let deploy_path = tmp.join("deploy.yaml");
        fs::write(&deploy_path, deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();

        let parent_model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent with inline content");

        // §9.6.6: inline `<content>` is captured in-memory on the invoke;
        // the synth submodel is read off the parent model, not re-parsed
        // from disk.
        let mut synth_model = parent_model
            .states
            .get("s1")
            .and_then(|s| s.invokes.first())
            .and_then(|inv| match inv {
                model::Invoke::Scxml(i) => i.inline_child.as_deref().cloned(),
                _ => None,
            })
            .expect("parser must have captured the inline child in-memory");
        assert!(
            !tmp.join("parent__sce_synth_invoke__inv0.scxml").exists(),
            "parser must not write the synth sibling to disk",
        );

        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must parse");

        classify_remote_scxml_invokes(&mut synth_model, &cfg, "parent__sce_synth_invoke__inv0");
        let siblings = deployed_siblings(
            &cfg,
            "parent__sce_synth_invoke__inv0",
            &tmp,
            &DocumentReading::default(),
        )
        .expect("the siblings are read");
        collect_scxml_remote_peers(
            &mut synth_model,
            &cfg,
            "parent__sce_synth_invoke__inv0",
            &siblings,
        );

        assert!(
            synth_model.scxml_remote_inbound_peers.is_empty(),
            "same-partition synth must NOT wire parent as inbound peer; got {:?}",
            synth_model.scxml_remote_inbound_peers,
        );
        assert!(
            !synth_model.is_remote_invoke_target,
            "same-partition synth must keep is_remote_invoke_target=false \
             to preserve the local child-session shape",
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// A sibling of the deployment that the run holds in memory (a `--plan`
    /// run writes there what a writing run writes to disk) is scanned where
    /// it is held: its `<invoke src="#worker">` makes it an inbound peer of
    /// the worker, with no file of it on any disk.
    #[test]
    fn a_sibling_the_run_holds_is_scanned_for_inbound_peers() {
        let deploy = r##"version: "1.0"
topology:
  ecu1:
    machines:
      caller:
        source: caller.scxml
      worker:
        source: worker.scxml
"##;
        let caller_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="caller">
  <state id="s1">
    <invoke type="scxml" id="w" src="#worker"/>
  </state>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;
        let folder = Path::new("/held_by_the_run/deployment");
        assert!(!folder.exists(), "the test's folder is on no disk");

        let cfg = mesh::deploy::parse_deploy_str(deploy).expect("deploy must parse");
        let mut worker = parser::SCXMLParser::new()
            .parse_string(worker_scxml, "worker")
            .expect("parse worker");
        let held = [(folder.join("caller.scxml"), caller_scxml.to_string())];
        crate::confine::with_documents(held, || {
            let siblings = deployed_siblings(&cfg, "worker", folder, &DocumentReading::default())
                .expect("the held sibling is read");
            collect_scxml_remote_peers(&mut worker, &cfg, "worker", &siblings)
        });

        assert_eq!(
            worker.scxml_remote_inbound_peers,
            vec![model::ScxmlRemotePeerBinding::new("caller")],
            "the held sibling that invokes the worker is not its inbound peer",
        );
        assert!(worker.is_remote_invoke_target);
    }

    /// A machine whose `source:` is a statechart of the standard library
    /// (docs/adr/0238, step 8) is read from the library, wherever deploy.yaml
    /// is and though no file of that name is there; one the library does not
    /// hold is refused, where a file that is not there is passed over as one a
    /// later run writes. Red where the source is looked for beside deploy.yaml,
    /// or where the missing one is passed over too.
    #[test]
    fn a_sibling_of_the_library_is_read_from_the_library() {
        let deploy = |document: &str| {
            mesh::deploy::parse_deploy_str(&format!(
                r##"version: "1.0"
topology:
  ecu1:
    machines:
      worker:
        source: worker.scxml
      later:
        source: written_by_a_later_run.scxml
      list:
        source: {document}
"##
            ))
            .expect("deploy must parse")
        };
        let folder = Path::new("/held_by_the_run/deployment");
        let held = deploy("sce:std/shared/record_list.scxml");
        let siblings = deployed_siblings(&held, "worker", folder, &DocumentReading::default())
            .expect("the library's statechart is read");
        let read: Vec<(&str, &Path, &str)> = siblings
            .iter()
            .map(|sibling| {
                (
                    sibling.name,
                    sibling.document.as_path(),
                    sibling.model.name.as_str(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [(
                "list",
                Path::new("sce:std/shared/record_list.scxml"),
                "record_list"
            )]
        );

        // One document under two spellings is the one the run holds.
        let models = [(
            PathBuf::from("sce:std/shared/record_list.scxml"),
            siblings[0].model.clone(),
        )];
        assert!(held_statechart(
            &models,
            Path::new("sce:std/time/../shared/record_list.scxml")
        )
        .is_some());
        assert!(held_statechart(&models, Path::new("sce:std/shared/record_op.scxml")).is_none());

        let missing = deploy("sce:std/shared/no_such_list.scxml");
        let Err(refused) =
            deployed_siblings(&missing, "worker", folder, &DocumentReading::default())
        else {
            panic!("a library that holds no such document refuses it");
        };
        let mesh::error::TopologyError::ReceiverSourceRead { machine, path, .. } = &refused else {
            panic!("expected ReceiverSourceRead, got {refused:?}");
        };
        assert_eq!(machine, "list");
        assert_eq!(path, "sce:std/shared/no_such_list.scxml");
        assert!(
            refused.to_string().contains("standard library"),
            "{refused}"
        );
    }

    /// A sibling whose `<invoke src="#worker">` is written in a fragment it
    /// includes by name, found only in a directory the run names, is an
    /// inbound peer of the worker: the sibling is read as the run reads a
    /// document, through its include directories, and not scanned as text,
    /// where it writes no `<invoke>` at all. Red if the scan reads the
    /// sibling's text, or parses it without the run's include directories,
    /// where the fragment is found nowhere and the sibling is refused.
    #[test]
    fn a_sibling_s_invoke_in_a_fragment_makes_it_an_inbound_peer() {
        let documents = tempfile::TempDir::new().unwrap();
        let fragments = tempfile::TempDir::new().unwrap();
        let deploy = r##"version: "1.0"
topology:
  ecu1:
    machines:
      caller:
        source: caller.scxml
      worker:
        source: worker.scxml
"##;
        let caller_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:xi="http://www.w3.org/2001/XInclude"
       version="1.0" initial="s1" name="caller">
  <state id="s1">
    <xi:include href="remote_invoke.xml"/>
  </state>
</scxml>"##;
        let remote_invoke = r##"<?xml version="1.0" encoding="UTF-8"?>
<fragment><invoke xmlns="http://www.w3.org/2005/07/scxml" type="scxml" id="w" src="#worker"/></fragment>
"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;
        let deploy_path = documents.path().join("deploy.yaml");
        std::fs::write(&deploy_path, deploy).unwrap();
        std::fs::write(documents.path().join("caller.scxml"), caller_scxml).unwrap();
        std::fs::write(documents.path().join("worker.scxml"), worker_scxml).unwrap();
        std::fs::write(fragments.path().join("remote_invoke.xml"), remote_invoke).unwrap();

        let mut worker = parser::SCXMLParser::new()
            .parse_file(documents.path().join("worker.scxml").to_str().unwrap())
            .expect("parse worker");
        let include_dirs = vec![fragments.path().to_path_buf()];
        let reading = DocumentReading {
            include_dirs: &include_dirs,
            ..Default::default()
        };
        inject_partition_context_for(&mut worker, &deploy_path, None, &reading)
            .unwrap_or_else(|refusal| panic!("the sibling is read: {refusal}"));

        assert_eq!(
            worker.scxml_remote_inbound_peers,
            vec![model::ScxmlRemotePeerBinding::new("caller")],
            "the sibling whose fragment invokes the worker is not its inbound peer",
        );
        assert!(worker.is_remote_invoke_target);
    }

    /// A machine another machine invokes remotely gets a
    /// `WorkerSessionHost` in its transport header, which names the
    /// machine's own SM class. The header includes the SM header that
    /// declares it, so it compiles alone rather than only after an
    /// includer happened to put `<stem>_sm.h` first. The stem is the
    /// document's file stem (what the SM generator writes `_sm.h` under),
    /// not the `<scxml name>` attribute; the invoking machine, which hosts
    /// no worker session, does not include its own SM header.
    #[test]
    fn a_remotely_invoked_machines_transport_includes_its_own_sm_header() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_worker_transport_includes_sm_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = r##"version: "1.0"
topology:
  ecu1:
    machines:
      caller:
        source: caller.scxml
      worker:
        source: worker.scxml
"##;
        let caller_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" datamodel="null" initial="waiting" name="caller">
  <state id="waiting">
    <invoke type="scxml" src="#worker" id="remote_inv"/>
    <transition event="done.invoke.remote_inv" target="pass"/>
  </state>
  <final id="pass"/>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" datamodel="null" initial="done" name="worker_by_attribute">
  <final id="done"/>
</scxml>"##;

        let deploy_path = tmp.join("deploy.yaml");
        fs::write(&deploy_path, deploy).unwrap();
        fs::write(tmp.join("caller.scxml"), caller_scxml).unwrap();
        fs::write(tmp.join("worker.scxml"), worker_scxml).unwrap();

        let transport_of = |file: &str, transport: &str| -> String {
            let mut model = parser::SCXMLParser::new()
                .parse_file(tmp.join(file).to_str().unwrap())
                .expect("parse");
            inject_partition_context_for(
                &mut model,
                &deploy_path,
                None,
                &DocumentReading::default(),
            )
            .expect("deploy context");
            let result = compile_mesh_transport(
                &mut model,
                &deploy_path,
                generator::Language::Cpp,
                &DocumentReading::default(),
            )
            .expect("compile_mesh_transport");
            result
                .output
                .files
                .iter()
                .find(|(name, _)| name == transport)
                .map(|(_, code)| code.clone())
                .unwrap_or_else(|| panic!("{transport} was not emitted"))
        };

        let worker = transport_of("worker.scxml", "worker_transport.h");
        assert!(
            worker.contains("WorkerSessionHost"),
            "the remotely invoked machine must host worker sessions"
        );
        assert!(
            worker.contains("#include \"worker_sm.h\""),
            "the worker's transport header must include the SM header that \
             declares the class its WorkerSessionHost names"
        );
        assert!(
            !worker.contains("worker_by_attribute_sm.h"),
            "the SM header is named after the file stem, not <scxml name>"
        );

        let caller = transport_of("caller.scxml", "caller_transport.h");
        assert!(
            !caller.contains("#include \"caller_sm.h\""),
            "a machine that hosts no worker session does not include its own SM header"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// WASM-style parse path (`parse_string`, no `base_dir`) captures
    /// inline `<invoke><content><scxml>` as a structured in-memory
    /// submodel — the historical disk-side-effect skip on `base_dir ==
    /// None` is gone (no asymmetry between filesystem and WASM hosts).
    /// Guards against regression of the WASM enablement that fell out
    /// of the synth-invoke parser purification refactor.
    #[test]
    fn wasm_parse_string_captures_inline_invoke_in_memory() {
        let parent_xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" id="inv0">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done">
          <final id="done"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"##;

        // `parse_string` is the WASM / in-memory entry point; no
        // `base_dir`, no filesystem access. The pre-refactor parser
        // skipped inline extraction entirely in this mode, leaving
        // `child_name` empty.
        let model = parser::SCXMLParser::new()
            .parse_string(parent_xml, "parent")
            .expect("WASM parse must accept inline-invoke parent");

        let invoke = model
            .states
            .get("s1")
            .and_then(|s| s.invokes.first())
            .and_then(|inv| match inv {
                model::Invoke::Scxml(i) => Some(i),
                _ => None,
            })
            .expect("s1 must carry a static Scxml invoke");

        assert_eq!(
            invoke.common.child_name, "parent__sce_synth_invoke__inv0",
            "SCE Mesh §9.6.6 rule 1 synth name must be set without filesystem access",
        );
        assert_eq!(
            invoke.src, "#parent__sce_synth_invoke__inv0",
            "§9.6.6 rule 2: src rewritten to canonical `#<synth>` mesh peer reference",
        );
        let inline = invoke
            .inline_child
            .as_deref()
            .expect("inline child must be parsed in-memory under WASM-style parse_string");
        assert_eq!(
            inline.name, "parent__sce_synth_invoke__inv0",
            "inline child's SCXMLModel.name carries the synth identifier",
        );
        assert!(
            inline.states.contains_key("done"),
            "inline child must preserve its declared states",
        );
        assert!(
            invoke.inline_child_xml.is_some(),
            "raw XML must ride alongside the parsed model so codegen can re-emit to -o",
        );
    }

    // ── SCE_MESH.md §9.6 cross-device transport validator ──
    //
    // Shared scaffold for the three rejection modes: two machines on
    // separate devices, parent invokes `#worker`, caller supplies a
    // per-target `bindings:` block shape (or none).
    fn setup_cross_device_deployment(
        tmp_subdir: &str,
        parent_bindings: &str,
    ) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_crossdev_{}_{}_{}",
            tmp_subdir,
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let deploy = format!(
            r##"version: "1.0"
topology:
  ecu_a:
    machines:
      parent:
        source: parent.scxml
{parent_bindings}
  ecu_b:
    machines:
      worker:
        source: worker.scxml
"##
        );
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;

        let deploy_path = tmp.join("deploy.yaml");
        fs::write(&deploy_path, deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();
        fs::write(tmp.join("worker.scxml"), worker_scxml).unwrap();
        (tmp, deploy_path)
    }

    /// Cross-device peer with no `bindings["#worker"]` entry — the
    /// author declared nothing, so the validator cannot know which
    /// transport to target. Rejected with `MissingBinding`.
    #[test]
    fn cross_device_missing_binding_rejected() {
        use std::fs;
        let (tmp, deploy_path) = setup_cross_device_deployment("missing", "");
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        let err = inject_partition_context_for(
            &mut model,
            &deploy_path,
            None,
            &DocumentReading::default(),
        )
        .expect_err("cross-device invoke without binding must reject");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
                    let mesh::error::ScxmlInvokeCrossDeviceTransportPayload {
                        parent,
                        peer,
                        parent_device,
                        peer_device,
                        failure,
                    } = *payload;
                    assert!(matches!(
                        failure,
                        mesh::error::ScxmlInvokeCrossDeviceFailure::MissingBinding
                    ));
                    assert_eq!(parent, "parent");
                    assert_eq!(peer, "worker");
                    assert_eq!(parent_device, "ecu_a");
                    assert_eq!(peer_device, "ecu_b");
                }
                other => {
                    panic!("expected ScxmlInvokeCrossDeviceTransport/MissingBinding, got {other:?}")
                }
            },
            other => {
                panic!("expected ScxmlInvokeCrossDeviceTransport/MissingBinding, got {other:?}")
            }
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with `bindings["#worker"].transport: shm` —
    /// shm segments are pid-namespaced and cannot cross a device boundary.
    /// Rejected with `TransportIncapable`.
    #[test]
    fn cross_device_shm_incapable_rejected() {
        use std::fs;
        let bindings = "        bindings:\n          \"#worker\":\n            transport: shm\n";
        let (tmp, deploy_path) = setup_cross_device_deployment("shm", bindings);
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        let err = inject_partition_context_for(
            &mut model,
            &deploy_path,
            None,
            &DocumentReading::default(),
        )
        .expect_err("cross-device invoke over shm must reject");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
                    let mesh::error::ScxmlInvokeCrossDeviceTransportPayload {
                        peer, failure, ..
                    } = *payload;
                    match failure {
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportIncapable {
                            transport,
                        } => {
                            assert_eq!(peer, "worker");
                            assert_eq!(transport, "shm");
                        }
                        other => panic!(
                            "expected ScxmlInvokeCrossDeviceTransport/TransportIncapable, got {other:?}"
                        ),
                    }
                }
                other => panic!(
                    "expected ScxmlInvokeCrossDeviceTransport/TransportIncapable, got {other:?}"
                ),
            },
            other => {
                panic!("expected ScxmlInvokeCrossDeviceTransport/TransportIncapable, got {other:?}")
            }
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with an unwired `bindings["#worker"].transport` —
    /// structurally capable transport but the C++ wire-14/20 dispatch
    /// has not landed for it. Rejected with `TransportUnwired`.
    #[test]
    fn cross_device_capable_transport_unwired_rejected() {
        // dds is structurally capable for §9.6 (RequestReply / FireForget /
        // PubSub / FieldAccess in transport.rs) but the codegen template
        // does not yet emit wire-14/20 dispatch for it (transport.rs
        // `implemented: false`). The classifier rejects with
        // `TransportUnwired` so authors see a build-time error instead of
        // a runtime silent fallback. Mirrors the original assertion's
        // intent — formerly aimed at zenoh_keyexpr, now aimed at the next
        // unwired-but-known transport since Session 5 wired zenoh_keyexpr
        // (§9.6 L1393 Session 5).
        use std::fs;
        let bindings = "        bindings:\n          \"#worker\":\n            transport: dds\n";
        let (tmp, deploy_path) = setup_cross_device_deployment("dds", bindings);
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        let err = inject_partition_context_for(
            &mut model,
            &deploy_path,
            None,
            &DocumentReading::default(),
        )
        .expect_err("cross-device invoke over dds must reject — wire-14/20 not wired for dds");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
                    let mesh::error::ScxmlInvokeCrossDeviceTransportPayload {
                        peer, failure, ..
                    } = *payload;
                    match failure {
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportUnwired {
                            transport,
                        } => {
                            assert_eq!(peer, "worker");
                            assert_eq!(transport, "dds");
                        }
                        other => panic!(
                            "expected ScxmlInvokeCrossDeviceTransport/TransportUnwired, got {other:?}"
                        ),
                    }
                }
                other => panic!(
                    "expected ScxmlInvokeCrossDeviceTransport/TransportUnwired, got {other:?}"
                ),
            },
            other => {
                panic!("expected ScxmlInvokeCrossDeviceTransport/TransportUnwired, got {other:?}")
            }
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Build a cross-device deploy.yaml whose two devices optionally
    /// declare their own `transports.custom_tcp.listen:`. Used by the
    /// custom_tcp acceptance / listen-missing suites — the base
    /// `setup_cross_device_deployment` helper hardcodes the topology
    /// shape and cannot thread device-level transport config through.
    fn setup_custom_tcp_deployment(
        tmp_subdir: &str,
        bindings: &str,
        ecu_a_listen: Option<&str>,
        ecu_b_listen: Option<&str>,
    ) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sce_crossdev_tcp_{}_{}_{}",
            tmp_subdir,
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let render_transports = |listen: Option<&str>| -> String {
            match listen {
                Some(ep) => {
                    format!("    transports:\n      custom_tcp:\n        listen: \"{ep}\"\n")
                }
                None => String::new(),
            }
        };
        let ecu_a_transports = render_transports(ecu_a_listen);
        let ecu_b_transports = render_transports(ecu_b_listen);

        let deploy = format!(
            r##"version: "1.0"
topology:
  ecu_a:
{ecu_a_transports}    machines:
      parent:
        source: parent.scxml
{bindings}
  ecu_b:
{ecu_b_transports}    machines:
      worker:
        source: worker.scxml
"##
        );
        let parent_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s1" name="parent">
  <state id="s1">
    <invoke type="scxml" src="#worker" id="inv0"/>
  </state>
</scxml>"##;
        let worker_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done" name="worker">
  <final id="done"/>
</scxml>"##;

        let deploy_path = tmp.join("deploy.yaml");
        fs::write(&deploy_path, deploy).unwrap();
        fs::write(tmp.join("parent.scxml"), parent_scxml).unwrap();
        fs::write(tmp.join("worker.scxml"), worker_scxml).unwrap();
        (tmp, deploy_path)
    }

    /// Cross-device peer with `bindings["#worker"].transport: someip` —
    /// SCE_MESH.md §9.6 Session 4b: someip is wired for scxml-invoke
    /// cross-device. Unlike custom_tcp, someip has no listen/endpoint
    /// gate on the SCE side (vsomeip.json OEM boundary owns that per
    /// §13). The classifier must accept the binding without reaching
    /// into topology.transports.someip.
    #[test]
    fn cross_device_someip_accepted() {
        use std::fs;
        let bindings = "        bindings:\n          \"#worker\":\n            transport: someip\n";
        let (tmp, deploy_path) = setup_cross_device_deployment("someip", bindings);
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        inject_partition_context_for(&mut model, &deploy_path, None, &DocumentReading::default())
            .expect("cross-device someip scxml-invoke must accept — §9.6 Session 4b wired");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with `bindings["#worker"].transport: zenoh_keyexpr` —
    /// SCE_MESH.md §9.6 Session 5: zenoh_keyexpr is wired for scxml-invoke
    /// cross-device. Like someip, zenoh_keyexpr has no listen/endpoint gate
    /// on the SCE side at this layer (deploy-time session failures
    /// surface through `zenoh::Session::open` ZException → init()
    /// returning false). The classifier must accept the binding
    /// without reaching into topology.transports.zenoh_keyexpr.
    #[test]
    fn cross_device_zenoh_accepted() {
        use std::fs;
        let bindings =
            "        bindings:\n          \"#worker\":\n            transport: zenoh_keyexpr\n";
        let (tmp, deploy_path) = setup_cross_device_deployment("zenoh", bindings);
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        inject_partition_context_for(&mut model, &deploy_path, None, &DocumentReading::default())
            .expect("cross-device zenoh_keyexpr scxml-invoke must accept — §9.6 Session 5 wired");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with `bindings["#worker"].transport: custom_tcp`
    /// and both devices declaring `transports.custom_tcp.listen:` — the
    /// wired path accepts without error.
    #[test]
    fn cross_device_custom_tcp_accepted() {
        use std::fs;
        let bindings =
            "        bindings:\n          \"#worker\":\n            transport: custom_tcp\n";
        let (tmp, deploy_path) = setup_custom_tcp_deployment(
            "accepted",
            bindings,
            Some("127.0.0.1:19200"),
            Some("127.0.0.1:19201"),
        );
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        inject_partition_context_for(&mut model, &deploy_path, None, &DocumentReading::default())
            .expect("cross-device custom_tcp with listen on both devices must accept");
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with `custom_tcp` but the peer's device
    /// omits `transports.custom_tcp.listen:` — wire-14/17/19 has no
    /// inbound channel on the peer side. Rejected with
    /// `TransportListenMissing` identifying the peer device.
    #[test]
    fn cross_device_custom_tcp_peer_listen_missing_rejected() {
        use std::fs;
        let bindings =
            "        bindings:\n          \"#worker\":\n            transport: custom_tcp\n";
        let (tmp, deploy_path) =
            setup_custom_tcp_deployment("peer_missing", bindings, Some("127.0.0.1:19202"), None);
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        let err = inject_partition_context_for(
            &mut model,
            &deploy_path,
            None,
            &DocumentReading::default(),
        )
        .expect_err("custom_tcp without peer listen must reject");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
                    let mesh::error::ScxmlInvokeCrossDeviceTransportPayload { failure, .. } =
                        *payload;
                    match failure {
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportListenMissing {
                            transport,
                            device,
                        } => {
                            assert_eq!(transport, "custom_tcp");
                            assert_eq!(device, "ecu_b");
                        }
                        other => panic!(
                            "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
                        ),
                    }
                }
                other => panic!(
                    "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
                ),
            },
            other => panic!(
                "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
            ),
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    /// Cross-device peer with `custom_tcp` but the parent's own
    /// device omits `transports.custom_tcp.listen:` — wire-15/16/18/20
    /// replies have no inbound channel on the parent side. Rejected
    /// with `TransportListenMissing` identifying the parent device
    /// (checked first in the `[parent, peer]` walk order).
    #[test]
    fn cross_device_custom_tcp_parent_listen_missing_rejected() {
        use std::fs;
        let bindings =
            "        bindings:\n          \"#worker\":\n            transport: custom_tcp\n";
        let (tmp, deploy_path) =
            setup_custom_tcp_deployment("parent_missing", bindings, None, Some("127.0.0.1:19203"));
        let mut model = parser::SCXMLParser::new()
            .parse_file(tmp.join("parent.scxml").to_str().unwrap())
            .expect("parse parent");
        let err = inject_partition_context_for(
            &mut model,
            &deploy_path,
            None,
            &DocumentReading::default(),
        )
        .expect_err("custom_tcp without parent listen must reject");
        match err {
            mesh::error::MeshError::Deploy(boxed) => match *boxed {
                mesh::error::DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
                    let mesh::error::ScxmlInvokeCrossDeviceTransportPayload { failure, .. } =
                        *payload;
                    match failure {
                        mesh::error::ScxmlInvokeCrossDeviceFailure::TransportListenMissing {
                            transport,
                            device,
                        } => {
                            assert_eq!(transport, "custom_tcp");
                            assert_eq!(device, "ecu_a");
                        }
                        other => panic!(
                            "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
                        ),
                    }
                }
                other => panic!(
                    "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
                ),
            },
            other => panic!(
                "expected ScxmlInvokeCrossDeviceTransport/TransportListenMissing, got {other:?}"
            ),
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    // ── §synth-5-E buffer-pool kind ─────────────────────────────────

    /// Every edge the FSM declares must reach the generated source,
    /// on both backends.
    ///
    /// The `buffer_pool_fsm` tests prove the *table* is sound — every
    /// state reachable, every state able to return to `free`. They
    /// cannot see whether the templates emitted any of it. That gap is
    /// how the pool shipped for as long as it did with six of eleven
    /// edges missing: the table said `dma-busy-rx → cpu-ref` existed,
    /// the template said in a comment that the progression was "owned
    /// by the runtime and not directly invocable", and no test
    /// compared the two. Arming a slot for DMA removed it from the
    /// pool permanently, on both backends, and every gate stayed
    /// green.
    ///
    /// Driven off `TRANSITIONS` rather than a list of names, so an
    /// edge added under the §synth-5-E FSM extension policy
    /// fails here until both templates render it.
    #[test]
    fn every_declared_fsm_edge_reaches_both_backends() {
        use crate::forge::buffer_pool_fsm as fsm;

        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };

        for (lang, filename, spelling) in [
            (
                generator::Language::Rust,
                "rx_pool_sram1.rs",
                "fn {op}(" as &str,
            ),
            (
                generator::Language::C11,
                "rx_pool_sram1.h",
                "rx_pool_sram1_{op}(",
            ),
        ] {
            let out = compile_forge_from_string(scxml, label, lang)
                .unwrap_or_else(|e| panic!("{lang:?} codegen must succeed: {e:?}"));
            let body = out
                .files
                .iter()
                .find(|(n, _)| n == filename)
                .map(|(_, b)| b.as_str())
                .unwrap_or_else(|| panic!("{lang:?} must emit {filename}"));

            // Collect every miss rather than stopping at the first:
            // halting leaves the rest of the edge set unproven, which
            // is the state this test exists to end.
            let mut missing: Vec<String> = Vec::new();
            for t in fsm::TRANSITIONS.iter() {
                let needle = spelling.replace("{op}", t.op_name);
                if !body.contains(&needle) {
                    missing.push(format!(
                        "{} → {} (`{needle}`)",
                        t.from.spec_name(),
                        t.to.spec_name()
                    ));
                }
            }
            assert!(
                missing.is_empty(),
                "{lang:?} emit is missing {} of {} declared FSM edges:\n  {}\n--- source ---\n{body}",
                missing.len(),
                fsm::TRANSITION_COUNT,
                missing.join("\n  "),
            );

            // Every holdable state must be nameable in the emit, or
            // its edges describe a handle nothing can hold.
            for st in fsm::STATES.iter().filter(|s| s.is_holdable()) {
                let needle = match lang {
                    generator::Language::Rust => st.pascal_name().to_string(),
                    generator::Language::Cpp
                    | generator::Language::Kotlin
                    | generator::Language::Go
                    | generator::Language::Python
                    | generator::Language::Swift
                    | generator::Language::C11 => format!("SCE_SLOT_{}", st.c_enum_suffix()),
                };
                assert!(
                    body.contains(&needle),
                    "{lang:?} emit never names holdable state `{}`",
                    st.spec_name(),
                );
            }
        }
    }

    /// Every state that hands a slot to a bus master must be able to
    /// tell that bus master where the slot is, on both backends.
    ///
    /// `every_declared_fsm_edge_reaches_both_backends` proves the
    /// transitions are all emitted, and they were: `link_arm_rx`
    /// yields a handle, `dma_start_rx` takes it back, `rx_complete`
    /// returns a readable one. What no gate looked at is that the
    /// address the peripheral has to be pointed at is obtainable
    /// nowhere in between — the only accessors are on `cpu-mut` and
    /// `cpu-ref`, the two states a bus master never owns. A driver
    /// could walk the whole RX lifecycle and never learn a buffer
    /// address, which is a pool that type-checks and cannot be wired
    /// to hardware.
    ///
    /// Driven off `STATES` and `SlotState::publishes_bus_address`
    /// rather than a list of names, so a bus master added under the
    /// §synth-5-E FSM extension policy fails here
    /// until both templates publish its address too. The constness is
    /// checked alongside the name because a TX accessor handing back a
    /// writable pointer is the same defect one layer down.
    #[test]
    fn every_bus_hand_off_state_publishes_its_address_on_both_backends() {
        use crate::forge::buffer_pool_fsm::{self as fsm, BusDirection};

        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };

        for (lang, filename, prefix, reads, writes) in [
            (
                generator::Language::Rust,
                "rx_pool_sram1.rs",
                "fn " as &str,
                "*const u8",
                "*mut u8",
            ),
            (
                generator::Language::C11,
                "rx_pool_sram1.h",
                "rx_pool_sram1_",
                "const uint8_t *",
                "uint8_t *",
            ),
        ] {
            let out = compile_forge_from_string(scxml, label, lang)
                .unwrap_or_else(|e| panic!("{lang:?} codegen must succeed: {e:?}"));
            let body = out
                .files
                .iter()
                .find(|(n, _)| n == filename)
                .map(|(_, b)| b.as_str())
                .unwrap_or_else(|| panic!("{lang:?} must emit {filename}"));

            // Collect every miss rather than stopping at the first —
            // halting leaves the rest unproven, which is the state
            // this test exists to end.
            let mut missing: Vec<String> = Vec::new();
            let mut checked = 0usize;
            for st in fsm::STATES.iter().filter(|s| s.publishes_bus_address()) {
                let op = st
                    .address_op_name()
                    .expect("a publishing state names its accessor");
                let needle = format!("{prefix}{op}(");
                if !body.contains(&needle) {
                    missing.push(format!(
                        "{} has no address accessor (`{needle}`)",
                        st.spec_name()
                    ));
                    continue;
                }
                let expected_ptr = match st.bus_direction() {
                    Some(BusDirection::DeviceReads) => reads,
                    Some(BusDirection::DeviceWrites) => writes,
                    None => unreachable!("a hand-off target is bus-master owned"),
                };
                // The accessor's own line carries the return type.
                let signature = body
                    .lines()
                    .find(|l| l.contains(&needle))
                    .expect("the needle matched somewhere");
                if !signature.contains(expected_ptr) {
                    missing.push(format!(
                        "{} publishes `{expected_ptr}` per its bus direction \
                         ({:?}) but the emitted signature reads:\n      {}",
                        st.spec_name(),
                        st.bus_direction(),
                        signature.trim(),
                    ));
                }
                checked += 1;
            }
            assert!(
                missing.is_empty(),
                "{lang:?} emit cannot point a bus master at {} of {} hand-off states:\n  {}\n--- source ---\n{body}",
                missing.len(),
                fsm::STATES
                    .iter()
                    .filter(|s| s.publishes_bus_address())
                    .count(),
                missing.join("\n  "),
            );
            assert!(
                checked >= 2,
                "{lang:?}: only {checked} accessors checked; the filter narrowed",
            );

            // The return leg. A completion callback arrives carrying
            // the buffer address the driver published, and every edge
            // back into the pool is keyed by slot index — so without a
            // way to map one to the other the driver has to keep its
            // own shadow table of the layout the pool already knows.
            let reverse = format!("{prefix}slot_index_of_ptr(");
            assert!(
                body.contains(&reverse),
                "{lang:?} publishes slot addresses but offers no way back \
                 (`{reverse}`); a completion signal carrying an address \
                 cannot name the slot it belongs to.\n--- source ---\n{body}",
            );
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: buffer-pool kind happy path.
    /// A well-formed `<sce:kind="buffer-pool">` document → Rust
    /// generator emits a `<Pascal>` struct owning a `[[u8; SLOT_SIZE];
    /// SLOT_COUNT]` storage table + per-slot `slot_states` array +
    /// phantom-typed `Slot<S>` API per spec §synth-5-E +
    /// SECTION / ALIGNMENT / CACHE_POLICY constants. Asserts the
    /// load-bearing tokens so codegen drift fails the build.
    #[test]
    fn buffer_pool_rust_happy_path_emits_storage_struct() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("forge rust codegen must succeed for a well-formed buffer-pool");
        assert_eq!(out.files.len(), 1, "buffer-pool emits a single .rs file");
        let (filename, body) = &out.files[0];
        assert_eq!(filename, "rx_pool_sram1.rs");
        assert!(
            body.contains("pub const SLOT_COUNT: usize = 8;"),
            "SLOT_COUNT constant must lower the slot-count body; full source:\n{body}",
        );
        assert!(
            body.contains("pub const SLOT_SIZE: usize = 256;"),
            "SLOT_SIZE constant must lower the slot-size body; full source:\n{body}",
        );
        assert!(
            body.contains("pub const SECTION: &'static str = \"sram1\";"),
            "SECTION constant must round-trip the section name; full source:\n{body}",
        );
        assert!(
            body.contains("pub const ALIGNMENT: u32 = 32;"),
            "ALIGNMENT constant must lower the alignment body; full source:\n{body}",
        );
        assert!(
            body.contains("pub const DMA_CHANNEL: &'static str = \"DW0_CH3\";"),
            "DMA_CHANNEL constant must round-trip the channel binding; full source:\n{body}",
        );
        assert!(
            body.contains("pub const CACHE_POLICY: &'static str = \"maintain\";"),
            "CACHE_POLICY constant must round-trip the policy enum; full source:\n{body}",
        );
        // γ: STATE_COUNT / TRANSITION_COUNT mirror
        // forge::buffer_pool_fsm constants (7 + 11 per §synth-5-E).
        // Drift between the IR table and
        // the emitted constants would mean the generator and
        // template disagree on the FSM contract.
        assert!(
            body.contains("pub const STATE_COUNT: usize = 7;"),
            "STATE_COUNT must mirror forge::buffer_pool_fsm::STATE_COUNT; full source:\n{body}",
        );
        assert!(
            body.contains("pub const TRANSITION_COUNT: usize = 11;"),
            "TRANSITION_COUNT must mirror forge::buffer_pool_fsm::TRANSITION_COUNT; full source:\n{body}",
        );
        assert!(
            body.contains("pub struct RxPoolSram1"),
            "must emit pascal-cased struct; full source:\n{body}",
        );
        // γ: phantom-typed API replaces the α bare-`usize` surface. The pool
        // over its own storage lends every slot whole (docs/adr/0111 D4): the
        // surface it had before the book.
        assert!(
            body.contains("pub fn pool_acquire_for_encode(&mut self) -> Option<Slot<CpuMut>>"),
            "must emit phantom-typed acquire surface (§synth-5-E); full source:\n{body}",
        );
        assert!(
            body.contains("pub fn link_arm_rx(&mut self) -> Option<Slot<DmaArmedRx>>"),
            "must emit phantom-typed RX-arm surface (§synth-5-E); full source:\n{body}",
        );
        assert!(
            body.contains("impl Slot<CpuMut, ()>"),
            "must emit Slot<CpuMut> impl block; full source:\n{body}",
        );
        assert!(
            body.contains("pub fn link_arm_tx(self, pool: &mut RxPoolSram1)"),
            "must emit consuming link_arm_tx on Slot<CpuMut>; full source:\n{body}",
        );
        assert!(
            body.contains("pub fn pool_return(self, pool: &mut RxPoolSram1)"),
            "must emit consuming pool_return on Slot<CpuMut> (§synth-5-E); full source:\n{body}",
        );
        assert!(
            body.contains("impl Slot<CpuRef, ()>"),
            "must emit Slot<CpuRef> impl block; full source:\n{body}",
        );
        assert!(
            body.contains("pub enum SlotState"),
            "must emit SlotState enum mirroring C11 tag values; full source:\n{body}",
        );
        assert!(
            body.contains("[SlotBytes([0u8; SLOT_SIZE]); SLOT_COUNT]"),
            "must initialize storage as a fixed-size array of slot-sized chunks; full source:\n{body}",
        );
        assert!(
            body.contains("#[repr(C, align(32))]"),
            "the slot type must carry the declared alignment, so that every slot starts \
             on the DMA boundary rather than only the first; full source:\n{body}",
        );
        // docs/adr/0111 D4: the pool over its own storage lends every slot
        // whole, so it keeps one state per slot, the layout it had before the
        // book, and its handle carries no generation.
        for needle in [
            "pub const fn new() -> Self",
            "pub struct Owned([SlotBytes; SLOT_COUNT]);",
            "type Book = [SlotState; SLOT_COUNT];",
            "type Generation = ();",
            "pub struct Slot<S, G = ()> {",
            "book: [SlotState::Free; SLOT_COUNT],",
            "pub trait TxPool {",
            "impl TxPool for &mut RxPoolSram1 {",
        ] {
            assert!(
                body.contains(needle),
                "must emit `{needle}`; full source:\n{body}",
            );
        }
        assert!(
            !body.contains("pub fn with_count("),
            "a pool that lends every slot whole has no run-time count; full source:\n{body}",
        );
        // The pool over the caller's storage lends at run time: it is made with
        // a run-time count and length, a lent slot is named across an interface
        // by a generational index, and an owner's book is plain cells.
        for needle in [
            "pub fn over(bytes: &'a mut [u8], count: usize, len: usize) -> Result<Self, PoolRefused>",
            "pub fn pool_acquire_for_encode(&self, len: usize, headroom: usize) -> Result<Slot<CpuMut, u64>, LendRefused>",
            "pub fn link_arm_tx(self, pool: &RxPoolSram1<impl SlotStore>, frame: usize) -> Result<SlotIndex, Self>",
            // SCE's one generational index (docs/adr/0154 D2, docs/adr/0111 D4
            // as amended 2026-12-05), not a type of the pool's own.
            "pub use ::sce_forge_runtime::portable::SlotIndex;",
            "pub fn into_index(self, pool: &RxPoolSram1<impl SlotStore>) -> SlotIndex",
            "pub fn reclaim<S: Held>(&self, index: SlotIndex) -> Option<Slot<S, u64>>",
            "pub unsafe fn take_prefixed(&self, index: SlotIndex, prefix: &[u8]) -> Result<Span, TakeRefused>",
            "pub fn release(&self, index: SlotIndex) -> bool",
            "pub const SHARING: &'static str = \"owner\";",
            "type Word = core::cell::Cell<u32>;",
            "type GenerationWord = core::cell::Cell<u64>;",
            "const RETIRED: u32 = STATE_BITS;",
            "impl<'p, St: SlotStore> TxPool for &'p RxPoolSram1<St> {",
        ] {
            assert!(
                body.contains(needle),
                "must emit `{needle}`; full source:\n{body}",
            );
        }
        assert!(
            !body.contains("unsafe impl<St: SlotStore + Send> Sync"),
            "an owner's pool is not shared between threads; full source:\n{body}",
        );
        assert!(
            !body.contains("pub struct SlotIndex"),
            "a pool defines no generational index of its own; full source:\n{body}",
        );
    }

    /// docs/adr/0111 D4: a pool that a driver context moves too declares
    /// `<sce:sharing>shared</sce:sharing>`, and its book is atomic words, each
    /// transition a compare-and-swap, or the deployment's critical section on
    /// a target with none; the pool is `Sync`.
    #[test]
    fn a_shared_buffer_pool_keeps_an_atomic_book() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="tx_pool_shared" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>shared</sce:sharing>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "tx_pool_shared",
            diagnostic_label: "tx_pool_shared.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("a shared pool generates");
        let (_, body) = &out.files[0];
        for needle in [
            "pub const SHARING: &'static str = \"shared\";",
            "type Word = core::sync::atomic::AtomicU32;",
            "#[cfg(target_has_atomic = \"32\")]",
            "#[cfg(not(target_has_atomic = \"32\"))]",
            "::sce_forge_runtime::critical_section::with(|_| {",
            "unsafe impl<St: SlotStore + Send> Sync for TxPoolShared<St> {}",
            // The pool over its own storage keeps the atomic book: a driver
            // context moves its slots too (docs/adr/0111 D4).
            "pub struct Owned(core::cell::UnsafeCell<[SlotBytes; SLOT_COUNT]>);",
            "unsafe impl SlotStore for Owned {",
            "pub struct Slot<S, G = u64> {",
            "book: Book::new(0),",
            // A generation is 64 bits: an atomic word where the target has
            // 64-bit atomics, the deployment's critical section where not.
            "#[cfg(target_has_atomic = \"64\")]\ntype GenerationWord = core::sync::atomic::AtomicU64;",
            "#[cfg(not(target_has_atomic = \"64\"))]\ntype GenerationWord = ::sce_forge_runtime::critical_section::Mutex<core::cell::Cell<u64>>;",
        ] {
            assert!(
                body.contains(needle),
                "a shared pool must emit `{needle}`; full source:\n{body}",
            );
        }
        assert!(
            !body.contains("type Word = core::cell::Cell<u32>;"),
            "a shared pool keeps no plain cells; full source:\n{body}",
        );
        assert!(
            !body.contains("impl TxPool for &mut TxPoolShared {"),
            "a shared pool's own storage is not taken by `&mut`; full source:\n{body}",
        );
    }

    /// docs/adr/0111 D4: a shared C11 pool's own storage keeps the atomic book,
    /// a `<pool>_over_t` over it, behind the calls of a pool before the book;
    /// what only a lending pool does stays the lending type's.
    #[test]
    fn a_shared_c11_pool_keeps_its_own_storage_in_an_atomic_book() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="tx_pool_shared" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>shared</sce:sharing>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "tx_pool_shared",
            diagnostic_label: "tx_pool_shared.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("a shared pool generates");
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "tx_pool_shared.h")
            .map(|(_, body)| body.as_str())
            .expect("header file must be `tx_pool_shared.h`");
        let over = out
            .files
            .iter()
            .find(|(n, _)| n == "tx_pool_shared_over.h")
            .map(|(_, body)| body.as_str())
            .expect("the lending form's header must be `tx_pool_shared_over.h`");
        // The atomic book is the lending type's, so a shared pool's header, and
        // only a shared one's, includes the lending form's header for it.
        for needle in [
            "#include \"tx_pool_shared_over.h\"",
            "static tx_pool_shared_over_t tx_pool_shared_self = {",
            "static inline sce_slot_handle_t tx_pool_shared_pool_acquire_for_encode(void) {",
            "return tx_pool_shared_over_pool_acquire_for_encode(&tx_pool_shared_self, TX_POOL_SHARED_SLOT_SIZE, 0u);",
            "static inline bool tx_pool_shared_link_arm_tx(sce_slot_handle_t *handle) {",
        ] {
            assert!(
                header.contains(needle),
                "a shared pool must emit `{needle}`; full header:\n{header}",
            );
        }
        for needle in [
            "extern void _sce_critical_enter(void);",
            "#define TX_POOL_SHARED_SHARING \"shared\"",
            // A generation is 64 bits: the platform's 64-bit intrinsics where
            // the target has 64-bit atomics, the critical section where not.
            "#ifndef SCE_POOL_NO_ATOMIC_64",
            "extern uint64_t sce_atomic_load_acquire_u64(const uint64_t *p0);",
            "static inline uint64_t tx_pool_shared_generation_load(const uint64_t *word) {",
        ] {
            assert!(
                over.contains(needle),
                "a shared pool's lending form must emit `{needle}`; full header:\n{over}",
            );
        }
        assert!(
            !header.contains("tx_pool_shared_slot_states["),
            "a shared pool keeps no state array; full header:\n{header}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E / §synth-5-J-4: buffer-pool is the second
    /// `KindClass::McuClass` kind (after Link). Authoring against
    /// kotlin/go/python/swift raises `codegen/mcu-class-kind-on-non-mcu-language`
    /// via the existing MCU-class kind gate. C++ succeeds: it prints the C11
    /// pool a link of its machine receives into (docs/adr/0233, D5). C11
    /// succeeds: the c11 template ships (`__attribute__((section, aligned))` storage table +
    /// sidecar linker fragment); the c11 happy-path emission is
    /// pinned by `buffer_pool_c11_happy_path_emits_storage_struct_and_linker_fragment`.
    #[test]
    fn buffer_pool_on_non_mcu_languages_rejects_via_codegen_matrix() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        for lang in [
            generator::Language::Kotlin,
            generator::Language::Go,
            generator::Language::Python,
            generator::Language::Swift,
        ] {
            let label = DocumentLabel {
                identifier: "rx_pool_sram1",
                diagnostic_label: "rx_pool_sram1.scxml",
            };
            let err = compile_forge_from_string(scxml, label, lang)
                .err()
                .unwrap_or_else(|| panic!("buffer-pool on {lang:?} must reject"));
            let diags = err.to_diagnostics();
            assert_eq!(
                diags.len(),
                1,
                "single diagnostic for MCU-class-on-non-MCU-language; lang={lang:?}",
            );
            let d = &diags[0];
            assert!(
                matches!(d.code, DiagnosticCode::CodegenMcuClassKindOnNonMcuLanguage),
                "must be CodegenMcuClassKindOnNonMcuLanguage; got {:?} on {lang:?}",
                d.code,
            );
        }
        // C11 takes the `KindClass::McuClass` arm and `template_ships`
        // returns true — the c11 buffer-pool
        // template + linker fragment sidecar exist, so emission succeeds. The
        // load-bearing tokens are asserted in the c11 happy-path test
        // (`buffer_pool_c11_happy_path_emits_storage_struct_and_linker_fragment`);
        // here we only pin that the dispatch reaches `EmitOutcome::Emit`
        // rather than the previous `TemplateMissing` arm.
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("buffer-pool must emit on c11");
        assert_eq!(
            out.files.len(),
            3,
            "c11 emits header, the lending form's header (docs/adr/0111 D4) + linker fragment",
        );
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let cpp = compile_forge_from_string(scxml, label, generator::Language::Cpp)
            .expect("buffer-pool must emit on cpp");
        assert!(
            !cpp.files.is_empty(),
            "cpp emits the pool its link receives into"
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: section-placement validation.
    /// `<sce:section>` body must resolve against the deploy-resolved
    /// machine's `memory.sram_regions` map. Compiling a buffer-pool
    /// with `<sce:section>nonexistent</sce:section>` against a machine
    /// declaring `sram1` + `dtcm` raises `mem/pool-section-conflict`
    /// with `Fix::ReplaceOneOf` candidates listing the declared regions.
    /// The new entry [`compile_forge_with_deploy`] is the only path that
    /// fires this diagnostic (absent-input precedent — silent skip when
    /// deploy is unavailable).
    #[test]
    fn buffer_pool_section_not_in_deploy_memory_rejects_via_mem_pool_section_conflict() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let deploy_yaml = r#"
version: "1.0"
topology:
  mcu_device:
    machines:
      mcu_node:
        source: pool_owner.scxml
        platform:
          class: mcu
          os: bare_metal
        memory:
          sram_regions:
            sram1:
              base: 0x08000000
              size: 524288
            dtcm:
              base: 0x20000000
              size: 65536
"#;
        let deploy = mesh::deploy::parse_deploy_str(deploy_yaml)
            .expect("deploy.yaml parses with memory.sram_regions");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_phantom" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>128</sce:slot-size>
  <sce:section>nonexistent</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_phantom",
            diagnostic_label: "rx_pool_phantom.scxml",
        };
        let err = compile_forge_with_deploy(
            scxml,
            label,
            generator::Language::Rust,
            Some(&deploy),
            Some("mcu_node"),
        )
        .expect_err("section not in deploy memory must reject");
        let diags = err.to_diagnostics();
        assert_eq!(
            diags.len(),
            1,
            "single diagnostic for mem-pool-section-conflict",
        );
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::MemPoolSectionConflict),
            "must be DiagnosticCode::MemPoolSectionConflict; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("nonexistent"),
            "message must name the offending section; got {}",
            d.message,
        );
        assert!(
            d.message.contains("mcu_node"),
            "message must name the target machine; got {}",
            d.message,
        );
        assert!(
            d.message.contains("dtcm") && d.message.contains("sram1"),
            "message must enumerate the declared regions for repair; got {}",
            d.message,
        );

        // Skip-when-no-deploy: same SCXML compiled via the
        // deploy-unaware entry passes parse + validate (rust generates
        // the slot table without section validation). This verifies the
        // deploy-aware check is layered on top of the existing pipeline
        // rather than added to it.
        let no_deploy_out =
            compile_forge_with_deploy(scxml, label, generator::Language::Rust, None, None)
                .expect("no-deploy path must skip section validation (deploy-unaware silent skip)");
        assert_eq!(no_deploy_out.files.len(), 1);
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: positive case for section-placement
    /// validation.
    /// A pool with `<sce:section>sram1</sce:section>` against a machine
    /// declaring `sram1` in `memory.sram_regions` passes validation and
    /// produces the same Rust output as the deploy-unaware entry. Pins
    /// the validation-then-codegen ordering so a future refactor cannot
    /// accidentally short-circuit the validate step.
    #[test]
    fn buffer_pool_section_in_deploy_memory_passes() {
        let deploy_yaml = r#"
version: "1.0"
topology:
  mcu_device:
    machines:
      mcu_node:
        source: pool_owner.scxml
        platform:
          class: mcu
          os: bare_metal
        memory:
          sram_regions:
            sram1:
              base: 0x08000000
              size: 524288
"#;
        let deploy = mesh::deploy::parse_deploy_str(deploy_yaml).expect("deploy.yaml parses");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_with_deploy(
            scxml,
            label,
            generator::Language::Rust,
            Some(&deploy),
            Some("mcu_node"),
        )
        .expect("pool section in deploy memory map must pass validation");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];
        assert!(
            body.contains("pub const SECTION: &'static str = \"sram1\";"),
            "must round-trip the validated section; full source:\n{body}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E negative coverage. The XSD at
    /// `schemas/sce-forge-ext.xsd` constrains `<sce:cache-policy>` to
    /// the closed enumeration AND `<sce:slot-count>` / `<sce:slot-size>`
    /// / `<sce:alignment>` to `xs:positiveInteger` — so bogus body text
    /// and zero-valued integers are XSD-pre-empted in the default
    /// pipeline (precedent: `LinkLinkClassUnknown` is XSD-pre-empted
    /// likewise; the parser-side check is the schema-skipped fallback
    /// pinned by the wire-format golden, not by a live default-pipeline
    /// test). Required-element absence (`<sce:section>` etc.) is enforced
    /// only by the parser because the XSD does not constrain
    /// foreign-namespace `<scxml>` body composition for buffer-pool kinds.
    /// `<sce:sharing>` is a string in the schema, as a queue's words are, so
    /// the parser refuses an unknown word and names the two it takes.
    #[test]
    fn buffer_pool_parser_negative_coverage() {
        use crate::forge::diagnostic::{DiagnosticCode, Fix, ToDiagnostics};
        // Missing <sce:section> — parser-only check (XSD does not
        // enforce required children of foreign-namespace `<scxml>`).
        let no_section = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>128</sce:slot-size>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "bad_pool",
            diagnostic_label: "bad_pool.scxml",
        };
        let err = compile_forge_from_string(no_section, label, generator::Language::Rust)
            .expect_err("buffer-pool without <sce:section> must reject");
        let diags = err.to_diagnostics();
        assert!(
            matches!(diags[0].code, DiagnosticCode::ValidationMissingElement),
            "must be ValidationMissingElement for missing section; got {:?}",
            diags[0].code,
        );

        // Bogus <sce:cache-policy> — XSD-pre-empted via cachePolicyType
        // enumeration. γ precedent (LinkLinkClassUnknown) — wire-format
        // for the parser-side InvalidAttribute fallback is locked by
        // golden, not by a live default-pipeline test.
        let bad_policy = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>128</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>maybe</sce:cache-policy>
</scxml>"##;
        let err = compile_forge_from_string(bad_policy, label, generator::Language::Rust)
            .expect_err("buffer-pool with invalid cache-policy must reject");
        let diags = err.to_diagnostics();
        assert!(
            matches!(diags[0].code, DiagnosticCode::XmlSchemaValidation),
            "must be XmlSchemaValidation for bogus cache-policy (XSD-pre-empted); got {:?}",
            diags[0].code,
        );

        // Bogus <sce:sharing> (docs/adr/0111 D4): the schema holds it as a
        // string, as a queue's words are (docs/adr/0157, D2), so the parser
        // refuses it and names the two words it takes as the fix.
        let bad_sharing = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>128</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>everyone</sce:sharing>
</scxml>"##;
        let err = compile_forge_from_string(bad_sharing, label, generator::Language::Rust)
            .expect_err("buffer-pool with an unknown sharing must reject");
        let diags = err.to_diagnostics();
        assert!(
            matches!(diags[0].code, DiagnosticCode::ValidationInvalidAttribute),
            "must be ValidationInvalidAttribute for an unknown sharing; got {:?}",
            diags[0].code,
        );
        assert!(
            matches!(
                &diags[0].fix,
                Some(Fix::ReplaceOneOf { candidates })
                    if candidates == &["owner".to_string(), "shared".to_string()]
            ),
            "an unknown sharing names the two words as its fix; got {:?}",
            diags[0].fix,
        );

        // Zero-valued slot-size — XSD-pre-empted via xs:positiveInteger
        // (excludes 0). Parser-side `if value == 0` check is the
        // schema-skipped fallback.
        let zero_slot_size = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>0</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let err = compile_forge_from_string(zero_slot_size, label, generator::Language::Rust)
            .expect_err("buffer-pool with zero slot-size must reject");
        let diags = err.to_diagnostics();
        assert!(
            matches!(diags[0].code, DiagnosticCode::XmlSchemaValidation),
            "must be XmlSchemaValidation for zero slot-size (XSD-pre-empted); got {:?}",
            diags[0].code,
        );

        // Non-power-of-2 alignment. Both backends lower `<sce:alignment>`
        // to a language alignment specifier, and neither language admits
        // anything else. Until this check existed the value went through
        // untouched and the *consumer's* build failed with "requested
        // alignment '3' is not a positive power of 2", while the linker
        // fragment carried an `ALIGN(3)` that rounds to a boundary which
        // is not one. The build that produced them reported success.
        let odd_alignment = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>96</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>3</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let err = compile_forge_from_string(odd_alignment, label, generator::Language::Rust)
            .expect_err("buffer-pool with a non-power-of-2 alignment must reject");
        let diags = err.to_diagnostics();
        assert!(
            matches!(diags[0].code, DiagnosticCode::MemAlignmentNotPowerOfTwo),
            "must be MemAlignmentNotPowerOfTwo for a non-power-of-2 alignment; got {:?}",
            diags[0].code,
        );

        // `slot-size` that is not a multiple of `alignment`. The stride
        // between slots is the slot size, so a stride that does not
        // divide by the alignment puts slot 0 on the boundary and every
        // later slot off it — which is what both backends emitted, and
        // what makes the per-slot cache maintenance reach into a
        // neighbouring slot's cache line.
        let unaligned_stride = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="bad_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>100</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        for lang in [generator::Language::Rust, generator::Language::C11] {
            let err = compile_forge_from_string(unaligned_stride, label, lang)
                .err()
                .unwrap_or_else(|| {
                    panic!("{lang:?}: slot-size 100 against alignment 32 must reject")
                });
            let diags = err.to_diagnostics();
            assert!(
                matches!(
                    diags[0].code,
                    DiagnosticCode::MemSlotSizeNotAlignmentMultiple
                ),
                "{lang:?}: must be MemSlotSizeNotAlignmentMultiple for a slot-size that \
                 is not a multiple of the alignment; got {:?}",
                diags[0].code,
            );
            // The author has to be told which way to round, or the
            // diagnostic names a rule without naming a fix.
            let rendered = format!("{:?}", diags[0]);
            assert!(
                rendered.contains("96") && rendered.contains("128"),
                "{lang:?}: the diagnostic must offer the nearest multiples (96 / 128); got:\n{rendered}",
            );
        }

        // And the boundary case passes: a slot size that is exactly the
        // alignment, and one that is a multiple of it.
        for size in [32usize, 64, 256] {
            let ok = format!(
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="ok_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>{size}</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##
            );
            let label = DocumentLabel {
                identifier: "ok_pool",
                diagnostic_label: "ok_pool.scxml",
            };
            assert!(
                compile_forge_from_string(&ok, label, generator::Language::Rust).is_ok(),
                "slot-size {size} divides alignment 32 and must be accepted",
            );
        }
    }

    // ── §synth-5-E buffer-pool kind c11 parity + linker fragment ─────

    /// SCE Protocol-Synthesis RFC §synth-5-E: c11 parity for the rust slot
    /// table. Compiling a well-formed buffer-pool to
    /// `Language::C11` emits a header that places the storage table
    /// in `__attribute__((section(".sram1_<name>"), aligned(32)))` and
    /// pairs it with a sidecar linker fragment carrying the matching
    /// `SECTIONS{}` block. Asserts the load-bearing tokens on both
    /// files so codegen drift fails the build.
    #[test]
    fn buffer_pool_c11_happy_path_emits_storage_struct_and_linker_fragment() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");
        // β emits the header, the header of its lending form (docs/adr/0111
        // D4) and the linker fragment, in that order: the lending form is
        // pushed beside the header, the fragment after them in
        // `generate_c11_with_imports`.
        assert_eq!(
            out.files
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            [
                "rx_pool_sram1.h",
                "rx_pool_sram1_over.h",
                "rx_pool_sram1_pool.ld"
            ],
            "buffer-pool c11 emits (.h, _over.h, .ld)",
        );
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1.h")
            .map(|(_, body)| body.as_str())
            .expect("header file must be `rx_pool_sram1.h`");
        let over = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1_over.h")
            .map(|(_, body)| body.as_str())
            .expect("the lending form's header must be `rx_pool_sram1_over.h`");
        let ld = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1_pool.ld")
            .map(|(_, body)| body.as_str())
            .expect("linker fragment must be `rx_pool_sram1_pool.ld`");

        // Header — round-trip macros + storage attribute.
        assert!(
            header.contains("#define RX_POOL_SRAM1_SLOT_COUNT ((size_t)8)"),
            "SLOT_COUNT macro must lower the slot-count body; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_SLOT_SIZE ((size_t)256)"),
            "SLOT_SIZE macro must lower the slot-size body; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_SECTION \"sram1\""),
            "SECTION macro must round-trip the section name; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_ALIGNMENT (32u)"),
            "ALIGNMENT macro must lower the alignment body; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_DMA_CHANNEL \"DW0_CH3\""),
            "DMA_CHANNEL macro must round-trip the channel binding; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_CACHE_POLICY \"maintain\""),
            "CACHE_POLICY macro must round-trip the policy enum; full header:\n{header}",
        );
        assert!(
            header.contains("__attribute__((section(\".sram1_rx_pool_sram1\"), aligned(32)))"),
            "storage variable must carry section+aligned attribute; full header:\n{header}",
        );
        assert!(
            header.contains("SCE_ALIGNAS(32) uint8_t bytes[RX_POOL_SRAM1_SLOT_SIZE];"),
            "the slot type must carry the declared alignment, so that every slot starts \
             on the DMA boundary rather than only the first; full header:\n{header}",
        );
        assert!(
            header.contains("static rx_pool_sram1_slot_t rx_pool_sram1_storage[8];"),
            "storage shape must be SLOT_COUNT alignment-carrying slots; full header:\n{header}",
        );
        // γ: STATE_COUNT / TRANSITION_COUNT macros mirror the
        // forge::buffer_pool_fsm IR module (7 + 11 per §synth-5-E).
        assert!(
            header.contains("#define RX_POOL_SRAM1_STATE_COUNT ((size_t)7)"),
            "STATE_COUNT macro must mirror forge::buffer_pool_fsm::STATE_COUNT; full header:\n{header}",
        );
        assert!(
            header.contains("#define RX_POOL_SRAM1_TRANSITION_COUNT ((size_t)11)"),
            "TRANSITION_COUNT macro must mirror forge::buffer_pool_fsm::TRANSITION_COUNT; full header:\n{header}",
        );
        // ε: the seven-state FSM enum + tag-checked handle struct
        // (spec §synth-5-E) now live in
        // `<sce/sample.h>` (sce-c-runtime Tier 1 INTERFACE). The
        // per-pool emit pulls them in transitively so downstream code
        // compiling against just `<pool>.h` still sees the canonical
        // typedefs. The runtime header pins the discriminants via
        // `_Static_assert` against this template's spec anchors —
        // anonymous-tag typedef redeclaration is not portable, hence
        // the move to a single source of truth.
        assert!(
            header.contains("#include <sce/sample.h>"),
            "Sample-runtime integration: pool header must `#include <sce/sample.h>` so \
             the runtime header's seven-state FSM + tag-checked handle + \
             typestate family reach consumer builds; full header:\n{header}",
        );
        // docs/adr/0111 D4: the storage type decides what a pool keeps. The pool
        // over the header's own storage keeps one state per slot and lends each
        // whole: the layout and the functions of a pool before the book.
        assert!(
            header.contains(
                "static sce_slot_state_t rx_pool_sram1_slot_states[8] = { SCE_SLOT_FREE };"
            ),
            "the pool over its own storage keeps one state per slot; full header:\n{header}",
        );
        // γ: tag-checked author API per spec §synth-5-E.
        assert!(
            header.contains("static inline sce_slot_handle_t rx_pool_sram1_pool_acquire_for_encode(void)"),
            "must emit pool_acquire_for_encode tag-checked surface (§synth-5-E); full header:\n{header}",
        );
        assert!(
            header.contains("static inline sce_slot_handle_t rx_pool_sram1_link_arm_rx(void)"),
            "must emit link_arm_rx tag-checked surface (§synth-5-E); full header:\n{header}",
        );
        assert!(
            header.contains(
                "static inline bool rx_pool_sram1_link_arm_tx(sce_slot_handle_t *handle)"
            ),
            "must emit tag-checked link_arm_tx (§synth-5-E); full header:\n{header}",
        );
        // The pool over its own storage has no book, no run-time count and no
        // index: no static of the lending type, and no function of it but the
        // lending pool's own.
        for needle in [
            "_book_t",
            "static rx_pool_sram1_over_t",
            "rx_pool_sram1_init(",
            "_CALLER_STORAGE",
            "_sce_critical_enter",
            "static inline rx_pool_sram1_slot_index_t rx_pool_sram1_into_index(",
        ] {
            assert!(
                !header.contains(needle),
                "the pool over its own storage must not emit `{needle}`; full header:\n{header}",
            );
        }
        // The lending pool, a type over storage the caller holds, in the
        // header beside it: a run-time count and length, and a slot index
        // that crosses an interface.
        for needle in [
            "#include \"rx_pool_sram1.h\"",
            "#ifndef SCE_C_GENERATED_RX_POOL_SRAM1_OVER_H",
            "} rx_pool_sram1_over_t;",
            "static inline bool rx_pool_sram1_init_over(rx_pool_sram1_over_t *pool, uint8_t *bytes, size_t len, size_t count, size_t slot_len)",
            "static inline sce_slot_handle_t rx_pool_sram1_over_pool_acquire_for_encode(rx_pool_sram1_over_t *pool, size_t len, size_t headroom)",
            "static inline bool rx_pool_sram1_over_link_arm_tx(rx_pool_sram1_over_t *pool, sce_slot_handle_t *handle, size_t frame)",
            // SCE's one generational index (docs/adr/0154 D2, docs/adr/0111 D4
            // as amended 2026-12-05), not a type of the pool's own.
            "#include <sce/slot_index.h>",
            "typedef sce_slot_index_t rx_pool_sram1_slot_index_t;",
            // docs/adr/0111, D7: the operations a byte string lent on holds a
            // slot of the pool through, in the pool's own book.
            "#include <sce/lent_bytes.h>",
            "static inline bool rx_pool_sram1_over_lender_hold(void *pool, sce_slot_index_t index) {",
            "return rx_pool_sram1_over_release((rx_pool_sram1_over_t *)pool, index);",
            "static inline const sce_slot_lender_t *rx_pool_sram1_over_lender(void) {",
            "#define RX_POOL_SRAM1_RETIRED (RX_POOL_SRAM1_STATE_BITS)",
            "static inline rx_pool_sram1_slot_index_t rx_pool_sram1_over_into_index(rx_pool_sram1_over_t *pool, sce_slot_handle_t *handle)",
            "static inline sce_slot_handle_t rx_pool_sram1_over_reclaim(rx_pool_sram1_over_t *pool, rx_pool_sram1_slot_index_t index, sce_slot_state_t state)",
            "/*lint -sem(rx_pool_sram1_over_link_arm_tx, inout(2)) */",
            "#define RX_POOL_SRAM1_SHARING \"owner\"",
        ] {
            assert!(
                over.contains(needle),
                "the lending form's header must emit `{needle}`; full header:\n{over}",
            );
        }
        assert!(
            header.contains(
                "static inline bool rx_pool_sram1_pool_return(sce_slot_handle_t *handle)"
            ),
            "must emit tag-checked pool_return (§synth-5-E); full header:\n{header}",
        );

        // Linker fragment — RFC §synth-5-E contract.
        assert!(
            ld.contains(".sram1_rx_pool_sram1 (NOLOAD) : ALIGN(32)"),
            "SECTIONS entry must carry explicit ALIGN(N) per §synth-5-E; full ld:\n{ld}",
        );
        assert!(
            ld.contains("KEEP(*(.sram1_rx_pool_sram1*))"),
            "KEEP must wildcard-pattern the section; full ld:\n{ld}",
        );
        assert!(
            ld.contains("> SRAM1"),
            "MEMORY region directive must uppercase the section name; full ld:\n{ld}",
        );
        // The sentinel has to sit *inside* the output section body
        // (§synth-5-E). Written after the closing brace it
        // advances only the location counter, which a `> SRAM1`
        // successor ignores in favour of the region cursor — it would
        // link clean and constrain nothing.
        // `buffer_pool_linker_fragment_aligns_the_post_pool_boundary`
        // links this fragment and proves the effect; this assertion
        // keeps the placement pinned on hosts with no linker.
        // Measure the directives, not the prose. The fragment's header
        // block quotes the sentinel token while explaining it, and that
        // quotation precedes the SECTIONS body — matching it would
        // report the documentation's placement and pass either way.
        let directives = {
            let mut out = String::with_capacity(ld.len());
            let mut rest = ld;
            while let Some(open) = rest.find("/*") {
                out.push_str(&rest[..open]);
                rest = match rest[open..].find("*/") {
                    Some(close) => &rest[open + close + 2..],
                    None => "",
                };
            }
            out.push_str(rest);
            out
        };
        let sentinel = directives
            .find(". = ALIGN(32);")
            .unwrap_or_else(|| panic!("inter-pool sentinel must be emitted; full ld:\n{ld}"));
        let body_close = directives.find("} > SRAM1").unwrap_or_else(|| {
            panic!("output section must close onto the MEMORY region; full ld:\n{ld}")
        });
        assert!(
            sentinel < body_close,
            "inter-pool sentinel must sit inside the output section body, \
             before `}} > SRAM1`, per §synth-5-E; full ld:\n{ld}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: the emitted C11 buffer-pool
    /// header must compile end-to-end as a real C source — byte
    /// assertions alone do not prove the tag-checked handle API is
    /// well-formed (per `feedback_byte_goldens_not_compile.md`).
    /// Drives the generator output through `gcc -c -std=c11
    /// -Wall -Wextra -Werror` so that any drift in the enum
    /// initializer, struct layout, or `static inline` signatures
    /// surfaces here rather than at integration time. The
    /// `__attribute__((section, aligned))` storage variable is
    /// MCU-firmware-targeted; the host gcc compile validates only
    /// the C-language well-formedness, not the linker placement
    /// (the sidecar `.ld` fragment carries that contract). The host
    /// build is permitted to drop the section attribute via
    /// `-D__attribute__(x)=` so unused-static warnings do not gate
    /// the test.
    ///
    /// docs/adr/0111 D4: the lending form is `<pool>_over.h`, and the driver
    /// includes it alone, as a program that lends does: the header must bring
    /// in `<pool>.h` itself, under gcc and under g++.
    #[test]
    fn buffer_pool_c11_emitted_header_compiles_under_gcc() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1_over.h")
            .map(|(_, body)| body.as_str())
            .expect("the lending form's header must be `rx_pool_sram1_over.h`");

        let tmp = std::env::temp_dir().join(format!(
            "sce-build-buffer-pool-gamma-cc-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create tmp dir");
        // Both headers sit where the generation writes them; the driver
        // names the lending form's alone.
        for (name, body) in out.files.iter().filter(|(n, _)| n.ends_with(".h")) {
            std::fs::write(tmp.join(name), body).expect("write generated header");
        }
        // The header is `static`-only; #include it from a tiny
        // translation unit so the compile drives every static
        // function. `__used__` would suppress unused warnings on a
        // hypothetical extension, but here we just call each
        // entry point so the storage / state arrays count as used.
        let driver_path = tmp.join("driver.c");
        std::fs::write(
            &driver_path,
            r#"#include "rx_pool_sram1_over.h"

/* C5: cache-policy: maintain emits sce_dcache_*_by_addr calls in
 * link_arm_tx + link_arm_rx. Provide host-side no-op stubs so the
 * gcc link finds the symbols. On bare-metal targets these come from
 * sce_intrinsics_runtime per spec §synth-5-I. */
void sce_dcache_clean_by_addr(const void *start, size_t len) {
    (void)start; (void)len;
}
void sce_dcache_invalidate_by_addr(void *start, size_t len) {
    (void)start; (void)len;
}

/* Storage the caller holds (ADR 0082): the lending pool, `rx_pool_sram1_over_t`,
 * is made over it (docs/adr/0111 D4). */
SCE_ALIGNAS(16) static uint8_t arena[RX_POOL_SRAM1_SLOT_COUNT * RX_POOL_SRAM1_SLOT_SIZE];

int main(void) {
    rx_pool_sram1_over_t pool;
    if (!rx_pool_sram1_init_over(&pool, arena, sizeof arena, RX_POOL_SRAM1_SLOT_COUNT,
                                 RX_POOL_SRAM1_SLOT_SIZE)) return 72;
    sce_slot_handle_t h = rx_pool_sram1_over_pool_acquire_for_encode(&pool, RX_POOL_SRAM1_SLOT_SIZE, 0);
    if (h.state == SCE_SLOT_INVALID) return 1;
    uint8_t *w = rx_pool_sram1_over_slot_write(&pool, &h);
    if (w == NULL) return 2;
    w[0] = 0xAB;
    if (!rx_pool_sram1_over_pool_return(&pool, &h)) return 3;

    sce_slot_handle_t r = rx_pool_sram1_over_link_arm_rx(&pool, RX_POOL_SRAM1_SLOT_SIZE);
    if (r.state != SCE_SLOT_DMA_ARMED_RX) return 4;
    /* Reading or writing a dma-armed-rx slot must be rejected
     * by the runtime tag check. */
    if (rx_pool_sram1_over_slot_read(&pool, &r) != NULL) return 5;
    if (rx_pool_sram1_over_slot_write(&pool, &r) != NULL) return 6;

    /* link_arm_tx on a non-cpu-mut handle is rejected. */
    if (rx_pool_sram1_over_link_arm_tx(&pool, &r, 0)) return 7;

    if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT - 1) return 8;

    /* Runtime seam: the slot armed above is still out of the pool.
       Drive it home through the peripheral-start and RX-completion
       edges the driver owns (§synth-5-E). Before the seam
       was emitted this was impossible and the loop below would spin
       the pool down to zero and stay there. */
    if (!rx_pool_sram1_over_dma_start_rx(&pool, &r)) return 9;
    if (r.state != SCE_SLOT_INVALID) return 10;
    sce_slot_handle_t done = rx_pool_sram1_over_rx_complete(&pool, 0);
    if (done.state != SCE_SLOT_CPU_REF) return 11;
    if (rx_pool_sram1_over_slot_read(&pool, &done) == NULL) return 12;
    if (rx_pool_sram1_over_slot_write(&pool, &done) != NULL) return 13;
    if (!rx_pool_sram1_over_pool_return(&pool, &done)) return 14;
    if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT) return 15;

    /* TX arm closes too: cpu-mut -> dma-armed-tx -> dma-busy-tx -> free. */
    sce_slot_handle_t t = rx_pool_sram1_over_pool_acquire_for_encode(&pool, RX_POOL_SRAM1_SLOT_SIZE, 0);
    if (t.state != SCE_SLOT_CPU_MUT) return 16;
    size_t ti = t.idx;
    if (!rx_pool_sram1_over_link_arm_tx(&pool, &t, 0)) return 17;
    if (t.state != SCE_SLOT_DMA_ARMED_TX) return 18;
    if (rx_pool_sram1_over_slot_read(&pool, &t) != NULL) return 19;
    if (!rx_pool_sram1_over_dma_start_tx(&pool, ti)) return 20;
    if (!rx_pool_sram1_over_tx_complete(&pool, ti)) return 21;
    if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT) return 22;

    /* A stray interrupt naming a slot in some other state is refused
       rather than acted on — the index-keyed seam has no handle tag to
       lean on, so this check is the whole defence. */
    if (rx_pool_sram1_over_tx_complete(&pool, 0)) return 23;
    if (rx_pool_sram1_over_rx_complete(&pool, RX_POOL_SRAM1_SLOT_COUNT).state != SCE_SLOT_INVALID) return 24;
    if (rx_pool_sram1_over_un_arm_tx(&pool, 0).state != SCE_SLOT_INVALID) return 25;

    /* Address publication. The lifecycle above walks the states; this
       hands the slot to the bus master that is supposed to fill or
       drain it, which is what the states are for. Touching the slot
       only through the published address is the point: reaching for
       slot_read / slot_write instead would exercise the CPU accessors
       and pass with no address accessor emitted at all. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
        if ((uintptr_t)(arena + i * RX_POOL_SRAM1_SLOT_SIZE) % RX_POOL_SRAM1_ALIGNMENT) return 32;
    }

    sce_slot_handle_t ar = rx_pool_sram1_over_link_arm_rx(&pool, RX_POOL_SRAM1_SLOT_SIZE);
    if (ar.state != SCE_SLOT_DMA_ARMED_RX) return 33;
    size_t ari = ar.idx;
    uint8_t *rxbuf = rx_pool_sram1_over_dma_armed_rx_ptr(&pool, &ar);
    if (rxbuf == NULL) return 34;
    if ((uintptr_t)rxbuf % RX_POOL_SRAM1_ALIGNMENT) return 35;
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, rxbuf) != ari) return 36;
    /* Standing in for the MAC writing the buffer it was pointed at. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        rxbuf[i] = (uint8_t)(i % 251u);
    }
    if (!rx_pool_sram1_over_dma_start_rx(&pool, &ar)) return 37;
    /* dma-busy-rx already holds the address; re-publishing it would
       name memory the peripheral is mid-transfer on. */
    if (rx_pool_sram1_over_dma_armed_rx_ptr(&pool, &ar) != NULL) return 38;
    sce_slot_handle_t filled = rx_pool_sram1_over_rx_complete(&pool, ari);
    if (filled.state != SCE_SLOT_CPU_REF) return 39;
    const uint8_t *readback = rx_pool_sram1_over_slot_read(&pool, &filled);
    if (readback == NULL) return 40;
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        if (readback[i] != (uint8_t)(i % 251u)) return 41;
    }
    if (!rx_pool_sram1_over_pool_return(&pool, &filled)) return 42;

    sce_slot_handle_t at = rx_pool_sram1_over_pool_acquire_for_encode(&pool, RX_POOL_SRAM1_SLOT_SIZE, 0);
    if (at.state != SCE_SLOT_CPU_MUT) return 43;
    size_t ati = at.idx;
    uint8_t *enc = rx_pool_sram1_over_slot_write(&pool, &at);
    if (enc == NULL) return 44;
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        enc[i] = (uint8_t)(i % 241u);
    }
    /* A slot the CPU still owns publishes no bus address. */
    if (rx_pool_sram1_over_dma_armed_tx_ptr(&pool, ati) != NULL) return 45;
    if (!rx_pool_sram1_over_link_arm_tx(&pool, &at, RX_POOL_SRAM1_SLOT_SIZE)) return 46;
    const uint8_t *txbuf = rx_pool_sram1_over_dma_armed_tx_ptr(&pool, ati);
    if (txbuf == NULL) return 47;
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, txbuf) != ati) return 48;
    /* Standing in for the DMA controller draining the descriptor. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        if (txbuf[i] != (uint8_t)(i % 241u)) return 49;
    }
    if (!rx_pool_sram1_over_dma_start_tx(&pool, ati)) return 50;
    if (rx_pool_sram1_over_dma_armed_tx_ptr(&pool, ati) != NULL) return 51;
    if (!rx_pool_sram1_over_tx_complete(&pool, ati)) return 52;
    if (rx_pool_sram1_over_dma_armed_tx_ptr(&pool, ati) != NULL) return 53;
    if (rx_pool_sram1_over_dma_armed_tx_ptr(&pool, RX_POOL_SRAM1_SLOT_COUNT) != NULL) return 54;
    if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT) return 55;

    /* The reverse map resolves exactly what the pool published.
       An interior pointer names no slot base, and rounding one down
       would turn a driver bug into a plausible-looking index. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
        if (rx_pool_sram1_over_slot_index_of_ptr(&pool, (arena + i * RX_POOL_SRAM1_SLOT_SIZE)) != i) return 56;
    }
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, arena + 1) != SIZE_MAX) return 57;
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, NULL) != SIZE_MAX) return 58;
    /* One past the table, and one byte below it. Both deterministic,
       unlike the address of some unrelated object, which could land
       inside the pool's range and pass for the wrong reason. */
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, 
            (const void *)((uintptr_t)arena
                           + sizeof arena)) != SIZE_MAX) return 59;
    if (rx_pool_sram1_over_slot_index_of_ptr(&pool, 
            (const void *)((uintptr_t)arena - 1u)) != SIZE_MAX) return 60;

    /* docs/adr/0111 D4: a handle given up for its index is rebuilt once,
       and a slot lent with a headroom leaves with its prefix in front. */
    sce_slot_handle_t p = rx_pool_sram1_over_pool_acquire_for_encode(&pool, RX_POOL_SRAM1_SLOT_SIZE, 2);
    if (p.state != SCE_SLOT_CPU_MUT) return 61;
    if (rx_pool_sram1_over_slot_capacity(&pool, &p) != RX_POOL_SRAM1_SLOT_SIZE - 2) return 62;
    rx_pool_sram1_slot_index_t pi = rx_pool_sram1_over_into_index(&pool, &p);
    if (p.state != SCE_SLOT_INVALID) return 63;
    sce_slot_handle_t back = rx_pool_sram1_over_reclaim(&pool, pi, SCE_SLOT_CPU_MUT);
    if (back.state != SCE_SLOT_CPU_MUT) return 64;
    if (rx_pool_sram1_over_reclaim(&pool, pi, SCE_SLOT_CPU_MUT).state != SCE_SLOT_INVALID) return 65;
    if (rx_pool_sram1_over_ownership_violations(&pool) != 1u) return 66;
    uint8_t *frame = rx_pool_sram1_over_slot_write(&pool, &back);
    if (frame == NULL) return 67;
    frame[0] = 0xA1;
    if (!rx_pool_sram1_over_link_arm_tx(&pool, &back, 1)) return 68;
    rx_pool_sram1_slot_index_t armed = rx_pool_sram1_over_slot_index(&pool, &back);
    const uint8_t prefix[2] = {0x00, 0x01};
    rx_pool_sram1_span_t span = rx_pool_sram1_over_take_prefixed(&pool, armed, prefix, sizeof prefix);
    if (span.ptr == NULL || span.len != 3u || span.ptr[0] != 0x00 || span.ptr[2] != 0xA1) return 69;
    if (!rx_pool_sram1_over_tx_complete(&pool, armed.slot)) return 70;
    if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT) return 71;

    /* Whole ring, twice: arming every slot must remain recoverable. */
    for (int round = 0; round < 2; ++round) {
        for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
            sce_slot_handle_t a = rx_pool_sram1_over_link_arm_rx(&pool, RX_POOL_SRAM1_SLOT_SIZE);
            if (a.state != SCE_SLOT_DMA_ARMED_RX) return 26;
            if (!rx_pool_sram1_over_dma_start_rx(&pool, &a)) return 27;
        }
        if (rx_pool_sram1_over_free_count(&pool) != 0) return 28;
        for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
            sce_slot_handle_t c = rx_pool_sram1_over_rx_complete(&pool, i);
            if (c.state != SCE_SLOT_CPU_REF) return 29;
            if (!rx_pool_sram1_over_pool_return(&pool, &c)) return 30;
        }
        if (rx_pool_sram1_over_free_count(&pool) != RX_POOL_SRAM1_SLOT_COUNT) return 31;
    }
    return 0;
}
"#,
        )
        .expect("write driver.c");

        let exec_path = tmp.join("driver");
        // sample.h integration: the generated pool header pulls in
        // `<sce/sample.h>` from `backends/c/runtime/include/`, so the host
        // gcc compile must see that include path alongside the temp
        // dir holding the generated header.
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");
        let status = std::process::Command::new("gcc")
            .arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            // The generated header places a `static` storage
            // variable in a section that does not exist on the host
            // toolchain (`.sram1_rx_pool_sram1`). Stripping the
            // attribute keeps the host gcc compile honest about the
            // C-level API surface; the linker placement contract is
            // pinned by the sidecar `.ld` fragment golden test. The
            // same suppression neutralises the `SCE_CONSUMABLE`
            // whole-struct attribute on `sce_sample_t` from
            // `<sce/sample.h>` — the typestate family is silently-
            // inert on host gcc per §synth-5-E.
            .arg("-D__attribute__(x)=")
            .arg("-I")
            .arg(&tmp)
            .arg("-I")
            .arg(&runtime_include)
            .arg(&driver_path)
            .arg("-o")
            .arg(&exec_path)
            .output()
            .expect("gcc must be on PATH for the build environment");

        if !status.status.success() {
            let _ = std::fs::remove_dir_all(&tmp);
            panic!(
                "generated C header must compile under gcc.\nstdout:\n{}\nstderr:\n{}\n--- header ---\n{}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr),
                header,
            );
        }
        // Run the driver — every tag-check and state transition we
        // assert through it is a runtime check on the emitted code.
        let run = std::process::Command::new(&exec_path)
            .output()
            .expect("driver binary must execute");
        assert!(
            run.status.success(),
            "driver run failed: status={:?}, stderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stderr),
        );

        // The same driver as C++. The header wraps its declarations in
        // `extern "C"`, and that wrapper is a claim: the pool an MCU
        // compiles as C11 is consumable from a C++ application on the
        // AP side. `extern "C"` only fixes linkage — one C-only
        // keyword anywhere voids the claim for the whole file with a
        // parse error, which is why the alignment specifier goes
        // through `SCE_ALIGNAS` / `SCE_ALIGNOF` rather than
        // `_Alignas` / `_Alignof`. Nothing checked that until this
        // arm: `c11_cxx_consumption` covers other kinds, not the pool.
        if let Some(cxx) =
            crate::toolchain::require_or_skip("g++", "consume the generated C header from C++")
        {
            let cxx_src = tmp.join("driver.cpp");
            std::fs::copy(&driver_path, &cxx_src).expect("copy driver for the C++ arm");
            let cxx_exec = tmp.join("driver_cxx");
            let cxx_status = std::process::Command::new(&cxx)
                .arg("-std=c++17")
                .arg("-Wall")
                .arg("-Wextra")
                .arg("-D__attribute__(x)=")
                .arg("-I")
                .arg(&tmp)
                .arg("-I")
                .arg(&runtime_include)
                .arg(&cxx_src)
                .arg("-o")
                .arg(&cxx_exec)
                .output()
                .expect("g++ must be runnable once located");
            if !cxx_status.status.success() {
                let _ = std::fs::remove_dir_all(&tmp);
                panic!(
                    "generated C header must also compile as C++.\nstdout:\n{}\nstderr:\n{}\n--- header ---\n{}",
                    String::from_utf8_lossy(&cxx_status.stdout),
                    String::from_utf8_lossy(&cxx_status.stderr),
                    header,
                );
            }
            let cxx_run = std::process::Command::new(&cxx_exec)
                .output()
                .expect("C++ driver binary must execute");
            let cxx_code = cxx_run.status.code();
            let cxx_err = String::from_utf8_lossy(&cxx_run.stderr).into_owned();
            let _ = std::fs::remove_dir_all(&tmp);
            assert!(
                cxx_run.status.success(),
                "C++ driver run failed: status={cxx_code:?}, stderr={cxx_err}",
            );
        } else {
            crate::toolchain::skipped(
                "buffer_pool_c11_emitted_header_compiles_under_gcc: g++ not on PATH, \
                 C++ consumption arm skipped",
            );
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }

    /// docs/adr/0111 D4: the header of a pool that lends every slot whole
    /// keeps the calls of a pool before the book, so a driver written against
    /// them compiles and runs unchanged: the same driver as before the book,
    /// through the same compile as `buffer_pool_c11_emitted_header_compiles_under_gcc`.
    ///
    /// The emitted C11 buffer-pool
    /// header must compile end-to-end as a real C source — byte
    /// assertions alone do not prove the tag-checked handle API is
    /// well-formed (per `feedback_byte_goldens_not_compile.md`).
    /// Drives the generator output through `gcc -c -std=c11
    /// -Wall -Wextra -Werror` so that any drift in the enum
    /// initializer, struct layout, or `static inline` signatures
    /// surfaces here rather than at integration time. The
    /// `__attribute__((section, aligned))` storage variable is
    /// MCU-firmware-targeted; the host gcc compile validates only
    /// the C-language well-formedness, not the linker placement
    /// (the sidecar `.ld` fragment carries that contract). The host
    /// build is permitted to drop the section attribute via
    /// `-D__attribute__(x)=` so unused-static warnings do not gate
    /// the test.
    #[test]
    fn buffer_pool_c11_fixed_header_compiles_under_gcc_with_the_calls_before_the_book() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1.h")
            .map(|(_, body)| body.as_str())
            .expect("header file must be `rx_pool_sram1.h`");

        let tmp = std::env::temp_dir().join(format!(
            "sce-build-buffer-pool-fixed-cc-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create tmp dir");
        let header_path = tmp.join("rx_pool_sram1.h");
        std::fs::write(&header_path, header).expect("write generated header");
        // The header is `static`-only; #include it from a tiny
        // translation unit so the compile drives every static
        // function. `__used__` would suppress unused warnings on a
        // hypothetical extension, but here we just call each
        // entry point so the storage / state arrays count as used.
        let driver_path = tmp.join("driver.c");
        std::fs::write(
            &driver_path,
            r#"#include "rx_pool_sram1.h"

/* C5: cache-policy: maintain emits sce_dcache_*_by_addr calls in
 * link_arm_tx + link_arm_rx. Provide host-side no-op stubs so the
 * gcc link finds the symbols. On bare-metal targets these come from
 * sce_intrinsics_runtime, as for the lending pool's driver above. */
void sce_dcache_clean_by_addr(const void *start, size_t len) {
    (void)start; (void)len;
}
void sce_dcache_invalidate_by_addr(void *start, size_t len) {
    (void)start; (void)len;
}

int main(void) {
    sce_slot_handle_t h = rx_pool_sram1_pool_acquire_for_encode();
    if (h.state == SCE_SLOT_INVALID) return 1;
    uint8_t *w = rx_pool_sram1_slot_write(&h);
    if (w == NULL) return 2;
    w[0] = 0xAB;
    if (!rx_pool_sram1_pool_return(&h)) return 3;

    sce_slot_handle_t r = rx_pool_sram1_link_arm_rx();
    if (r.state != SCE_SLOT_DMA_ARMED_RX) return 4;
    /* Reading or writing a dma-armed-rx slot must be rejected
     * by the runtime tag check. */
    if (rx_pool_sram1_slot_read(&r) != NULL) return 5;
    if (rx_pool_sram1_slot_write(&r) != NULL) return 6;

    /* link_arm_tx on a non-cpu-mut handle is rejected. */
    if (rx_pool_sram1_link_arm_tx(&r)) return 7;

    if (rx_pool_sram1_free_count() != RX_POOL_SRAM1_SLOT_COUNT - 1) return 8;

    /* Runtime seam: the slot armed above is still out of the pool.
       Drive it home through the peripheral-start and RX-completion
       edges the driver owns (§synth-5-E). Before the seam
       was emitted this was impossible and the loop below would spin
       the pool down to zero and stay there. */
    if (!rx_pool_sram1_dma_start_rx(&r)) return 9;
    if (r.state != SCE_SLOT_INVALID) return 10;
    sce_slot_handle_t done = rx_pool_sram1_rx_complete(0);
    if (done.state != SCE_SLOT_CPU_REF) return 11;
    if (rx_pool_sram1_slot_read(&done) == NULL) return 12;
    if (rx_pool_sram1_slot_write(&done) != NULL) return 13;
    if (!rx_pool_sram1_pool_return(&done)) return 14;
    if (rx_pool_sram1_free_count() != RX_POOL_SRAM1_SLOT_COUNT) return 15;

    /* TX arm closes too: cpu-mut -> dma-armed-tx -> dma-busy-tx -> free. */
    sce_slot_handle_t t = rx_pool_sram1_pool_acquire_for_encode();
    if (t.state != SCE_SLOT_CPU_MUT) return 16;
    size_t ti = t.idx;
    if (!rx_pool_sram1_link_arm_tx(&t)) return 17;
    if (t.state != SCE_SLOT_DMA_ARMED_TX) return 18;
    if (rx_pool_sram1_slot_read(&t) != NULL) return 19;
    if (!rx_pool_sram1_dma_start_tx(ti)) return 20;
    if (!rx_pool_sram1_tx_complete(ti)) return 21;
    if (rx_pool_sram1_free_count() != RX_POOL_SRAM1_SLOT_COUNT) return 22;

    /* A stray interrupt naming a slot in some other state is refused
       rather than acted on — the index-keyed seam has no handle tag to
       lean on, so this check is the whole defence. */
    if (rx_pool_sram1_tx_complete(0)) return 23;
    if (rx_pool_sram1_rx_complete(RX_POOL_SRAM1_SLOT_COUNT).state != SCE_SLOT_INVALID) return 24;
    if (rx_pool_sram1_un_arm_tx(0).state != SCE_SLOT_INVALID) return 25;

    /* Address publication. The lifecycle above walks the states; this
       hands the slot to the bus master that is supposed to fill or
       drain it, which is what the states are for. Touching the slot
       only through the published address is the point: reaching for
       slot_read / slot_write instead would exercise the CPU accessors
       and pass with no address accessor emitted at all. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
        if ((uintptr_t)rx_pool_sram1_storage[i].bytes % RX_POOL_SRAM1_ALIGNMENT) return 32;
    }

    sce_slot_handle_t ar = rx_pool_sram1_link_arm_rx();
    if (ar.state != SCE_SLOT_DMA_ARMED_RX) return 33;
    size_t ari = ar.idx;
    uint8_t *rxbuf = rx_pool_sram1_dma_armed_rx_ptr(&ar);
    if (rxbuf == NULL) return 34;
    if ((uintptr_t)rxbuf % RX_POOL_SRAM1_ALIGNMENT) return 35;
    if (rx_pool_sram1_slot_index_of_ptr(rxbuf) != ari) return 36;
    /* Standing in for the MAC writing the buffer it was pointed at. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        rxbuf[i] = (uint8_t)(i % 251u);
    }
    if (!rx_pool_sram1_dma_start_rx(&ar)) return 37;
    /* dma-busy-rx already holds the address; re-publishing it would
       name memory the peripheral is mid-transfer on. */
    if (rx_pool_sram1_dma_armed_rx_ptr(&ar) != NULL) return 38;
    sce_slot_handle_t filled = rx_pool_sram1_rx_complete(ari);
    if (filled.state != SCE_SLOT_CPU_REF) return 39;
    const uint8_t *readback = rx_pool_sram1_slot_read(&filled);
    if (readback == NULL) return 40;
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        if (readback[i] != (uint8_t)(i % 251u)) return 41;
    }
    if (!rx_pool_sram1_pool_return(&filled)) return 42;

    sce_slot_handle_t at = rx_pool_sram1_pool_acquire_for_encode();
    if (at.state != SCE_SLOT_CPU_MUT) return 43;
    size_t ati = at.idx;
    uint8_t *enc = rx_pool_sram1_slot_write(&at);
    if (enc == NULL) return 44;
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        enc[i] = (uint8_t)(i % 241u);
    }
    /* A slot the CPU still owns publishes no bus address. */
    if (rx_pool_sram1_dma_armed_tx_ptr(ati) != NULL) return 45;
    if (!rx_pool_sram1_link_arm_tx(&at)) return 46;
    const uint8_t *txbuf = rx_pool_sram1_dma_armed_tx_ptr(ati);
    if (txbuf == NULL) return 47;
    if (rx_pool_sram1_slot_index_of_ptr(txbuf) != ati) return 48;
    /* Standing in for the DMA controller draining the descriptor. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_SIZE; ++i) {
        if (txbuf[i] != (uint8_t)(i % 241u)) return 49;
    }
    if (!rx_pool_sram1_dma_start_tx(ati)) return 50;
    if (rx_pool_sram1_dma_armed_tx_ptr(ati) != NULL) return 51;
    if (!rx_pool_sram1_tx_complete(ati)) return 52;
    if (rx_pool_sram1_dma_armed_tx_ptr(ati) != NULL) return 53;
    if (rx_pool_sram1_dma_armed_tx_ptr(RX_POOL_SRAM1_SLOT_COUNT) != NULL) return 54;
    if (rx_pool_sram1_free_count() != RX_POOL_SRAM1_SLOT_COUNT) return 55;

    /* The reverse map resolves exactly what the pool published.
       An interior pointer names no slot base, and rounding one down
       would turn a driver bug into a plausible-looking index. */
    for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
        if (rx_pool_sram1_slot_index_of_ptr(rx_pool_sram1_storage[i].bytes) != i) return 56;
    }
    if (rx_pool_sram1_slot_index_of_ptr(rx_pool_sram1_storage[0].bytes + 1) != SIZE_MAX) return 57;
    if (rx_pool_sram1_slot_index_of_ptr(NULL) != SIZE_MAX) return 58;
    /* One past the table, and one byte below it. Both deterministic,
       unlike the address of some unrelated object, which could land
       inside the pool's range and pass for the wrong reason. */
    if (rx_pool_sram1_slot_index_of_ptr(
            (const void *)((uintptr_t)rx_pool_sram1_storage
                           + sizeof(rx_pool_sram1_storage))) != SIZE_MAX) return 59;
    if (rx_pool_sram1_slot_index_of_ptr(
            (const void *)((uintptr_t)rx_pool_sram1_storage - 1u)) != SIZE_MAX) return 60;

    /* Whole ring, twice: arming every slot must remain recoverable. */
    for (int round = 0; round < 2; ++round) {
        for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
            sce_slot_handle_t a = rx_pool_sram1_link_arm_rx();
            if (a.state != SCE_SLOT_DMA_ARMED_RX) return 26;
            if (!rx_pool_sram1_dma_start_rx(&a)) return 27;
        }
        if (rx_pool_sram1_free_count() != 0) return 28;
        for (size_t i = 0; i < RX_POOL_SRAM1_SLOT_COUNT; ++i) {
            sce_slot_handle_t c = rx_pool_sram1_rx_complete(i);
            if (c.state != SCE_SLOT_CPU_REF) return 29;
            if (!rx_pool_sram1_pool_return(&c)) return 30;
        }
        if (rx_pool_sram1_free_count() != RX_POOL_SRAM1_SLOT_COUNT) return 31;
    }
    return 0;
}
"#,
        )
        .expect("write driver.c");

        let exec_path = tmp.join("driver");
        // sample.h integration: the generated pool header pulls in
        // `<sce/sample.h>` from `backends/c/runtime/include/`, so the host
        // gcc compile must see that include path alongside the temp
        // dir holding the generated header.
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");
        let status = std::process::Command::new("gcc")
            .arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            // The generated header places a `static` storage
            // variable in a section that does not exist on the host
            // toolchain (`.sram1_rx_pool_sram1`). Stripping the
            // attribute keeps the host gcc compile honest about the
            // C-level API surface; the linker placement contract is
            // pinned by the sidecar `.ld` fragment golden test. The
            // same suppression neutralises the `SCE_CONSUMABLE`
            // whole-struct attribute on `sce_sample_t` from
            // `<sce/sample.h>` — the typestate family is silently-
            // inert on host gcc, as for the lending pool's header above.
            .arg("-D__attribute__(x)=")
            .arg("-I")
            .arg(&tmp)
            .arg("-I")
            .arg(&runtime_include)
            .arg(&driver_path)
            .arg("-o")
            .arg(&exec_path)
            .output()
            .expect("gcc must be on PATH for the build environment");

        if !status.status.success() {
            let _ = std::fs::remove_dir_all(&tmp);
            panic!(
                "generated C header must compile under gcc.\nstdout:\n{}\nstderr:\n{}\n--- header ---\n{}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr),
                header,
            );
        }
        // Run the driver — every tag-check and state transition we
        // assert through it is a runtime check on the emitted code.
        let run = std::process::Command::new(&exec_path)
            .output()
            .expect("driver binary must execute");
        assert!(
            run.status.success(),
            "driver run failed: status={:?}, stderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stderr),
        );

        // The same driver as C++. The header wraps its declarations in
        // `extern "C"`, and that wrapper is a claim: the pool an MCU
        // compiles as C11 is consumable from a C++ application on the
        // AP side. `extern "C"` only fixes linkage — one C-only
        // keyword anywhere voids the claim for the whole file with a
        // parse error, which is why the alignment specifier goes
        // through `SCE_ALIGNAS` / `SCE_ALIGNOF` rather than
        // `_Alignas` / `_Alignof`. Nothing checked that until this
        // arm: `c11_cxx_consumption` covers other kinds, not the pool.
        if let Some(cxx) =
            crate::toolchain::require_or_skip("g++", "consume the generated C header from C++")
        {
            let cxx_src = tmp.join("driver.cpp");
            std::fs::copy(&driver_path, &cxx_src).expect("copy driver for the C++ arm");
            let cxx_exec = tmp.join("driver_cxx");
            let cxx_status = std::process::Command::new(&cxx)
                .arg("-std=c++17")
                .arg("-Wall")
                .arg("-Wextra")
                .arg("-D__attribute__(x)=")
                .arg("-I")
                .arg(&tmp)
                .arg("-I")
                .arg(&runtime_include)
                .arg(&cxx_src)
                .arg("-o")
                .arg(&cxx_exec)
                .output()
                .expect("g++ must be runnable once located");
            if !cxx_status.status.success() {
                let _ = std::fs::remove_dir_all(&tmp);
                panic!(
                    "generated C header must also compile as C++.\nstdout:\n{}\nstderr:\n{}\n--- header ---\n{}",
                    String::from_utf8_lossy(&cxx_status.stdout),
                    String::from_utf8_lossy(&cxx_status.stderr),
                    header,
                );
            }
            let cxx_run = std::process::Command::new(&cxx_exec)
                .output()
                .expect("C++ driver binary must execute");
            let cxx_code = cxx_run.status.code();
            let cxx_err = String::from_utf8_lossy(&cxx_run.stderr).into_owned();
            let _ = std::fs::remove_dir_all(&tmp);
            assert!(
                cxx_run.status.success(),
                "C++ driver run failed: status={cxx_code:?}, stderr={cxx_err}",
            );
        } else {
            crate::toolchain::skipped(
                "buffer_pool_c11_fixed_header_compiles_under_gcc_with_the_calls_before_the_book: g++ not on PATH, \
                 C++ consumption arm skipped",
            );
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }

    /// docs/adr/0111 D4: the header of a pool over its own storage that is not
    /// `shared` is the header of a pool before the book. The lending form is
    /// `<pool>_over.h`, which only a program that lends includes, so this
    /// header includes what the header before the book included and declares
    /// the macros and functions it declared: nothing of the lending form, in a
    /// declaration or in a body. A program that lends nothing compiles none of
    /// it, however its build counts what a header holds (a unit kept with
    /// `-fkeep-inline-functions` counts every `static inline` it reads).
    ///
    /// The pool's header names neither `sce/text.h` nor a `sce_text_*` function,
    /// and reaches neither through what it includes: `sce/sample.h` takes
    /// `memset` from `sce/mem.h`, which declares the memory functions alone
    /// (docs/adr/0110, D1).
    #[test]
    fn an_owner_c11_pool_header_declares_what_it_did_before_the_book() {
        /// The text of a C header with its comments blanked, its string and
        /// character literals kept: what the compiler reads of it.
        fn code_of(text: &str) -> String {
            let mut code = String::with_capacity(text.len());
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    '/' if chars.peek() == Some(&'*') => {
                        chars.next();
                        let mut last = ' ';
                        for c in chars.by_ref() {
                            if c == '\n' {
                                code.push('\n');
                            }
                            if last == '*' && c == '/' {
                                break;
                            }
                            last = c;
                        }
                        code.push(' ');
                    }
                    '/' if chars.peek() == Some(&'/') => {
                        for c in chars.by_ref() {
                            if c == '\n' {
                                code.push('\n');
                                break;
                            }
                        }
                    }
                    '"' | '\'' => {
                        code.push(c);
                        while let Some(d) = chars.next() {
                            code.push(d);
                            if d == '\\' {
                                if let Some(e) = chars.next() {
                                    code.push(e);
                                }
                            } else if d == c || d == '\n' {
                                break;
                            }
                        }
                    }
                    _ => code.push(c),
                }
            }
            code
        }

        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1.h")
            .map(|(_, body)| body.as_str())
            .expect("header file must be `rx_pool_sram1.h`");
        let code = code_of(header);

        let includes: Vec<&str> = code
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("#include"))
            .collect();
        assert_eq!(
            includes,
            [
                "#include <stdbool.h>",
                "#include <stddef.h>",
                "#include <stdint.h>",
                "#include <sce/sample.h>",
                "#include <sce/portability.h>",
            ],
            "the header of a pool that is not shared includes what it did before the book; \
             full header:\n{header}",
        );

        let defines: std::collections::BTreeSet<&str> = code
            .lines()
            .filter_map(|line| line.trim().strip_prefix("#define "))
            .filter_map(|rest| rest.split(|c: char| c == '(' || c.is_whitespace()).next())
            .collect();
        let expected_defines: std::collections::BTreeSet<&str> = [
            "SCE_C_GENERATED_RX_POOL_SRAM1_H",
            "RX_POOL_SRAM1_SLOT_COUNT",
            "RX_POOL_SRAM1_SLOT_SIZE",
            "RX_POOL_SRAM1_SECTION",
            "RX_POOL_SRAM1_ALIGNMENT",
            "RX_POOL_SRAM1_DMA_CHANNEL",
            "RX_POOL_SRAM1_CACHE_POLICY",
            "RX_POOL_SRAM1_STATE_COUNT",
            "RX_POOL_SRAM1_TRANSITION_COUNT",
            "RX_POOL_SRAM1_INVALID_HANDLE",
        ]
        .into_iter()
        .collect();
        assert_eq!(
            defines, expected_defines,
            "the header of a pool that is not shared defines the macros it did before the \
             book; full header:\n{header}",
        );

        let functions: std::collections::BTreeSet<&str> = code
            .lines()
            .filter_map(|line| line.trim().strip_prefix("static inline "))
            .filter_map(|rest| rest.split('(').next())
            .filter_map(|head| head.rsplit(|c: char| c.is_whitespace() || c == '*').next())
            .collect();
        let expected_functions: std::collections::BTreeSet<String> = [
            "pool_acquire_for_encode",
            "link_arm_rx",
            "link_arm_tx",
            "pool_return",
            "slot_read",
            "slot_write",
            "dma_start_tx",
            "tx_complete",
            "dma_start_rx",
            "rx_complete",
            "mutate_in_place",
            "un_arm_tx",
            "dma_armed_rx_ptr",
            "dma_armed_tx_ptr",
            "slot_index_of_ptr",
            "slot_state",
            "free_count",
        ]
        .into_iter()
        .map(|op| format!("rx_pool_sram1_{op}"))
        .collect();
        let expected_functions: std::collections::BTreeSet<&str> =
            expected_functions.iter().map(String::as_str).collect();
        assert_eq!(
            functions, expected_functions,
            "the header of a pool that is not shared declares the functions it did before \
             the book; full header:\n{header}",
        );

        for needle in [
            "_over",
            "sce/text",
            "sce_text",
            "_word_",
            "_slot_index_t",
            "_span_t",
            "_lend_refused_t",
            "_entry_t",
            "_SHARING",
            "SCE_POOL_NO_CAS",
            "_sce_critical_",
            "sce_atomic_",
        ] {
            assert!(
                !code.contains(needle),
                "the header of a pool that is not shared names `{needle}`, which is the \
                 lending form's; full header:\n{header}",
            );
        }

        // What the header's runtime includes bring, followed through every
        // `sce/` header they name in turn: the memory functions' declarations
        // (`sce/mem.h`) and not the text routines (`sce/text.h`), whose
        // `static inline` bodies the pool has no use for (docs/adr/0110, D1).
        let runtime_include =
            std::path::Path::new(crate::PACKAGE_DIR).join("../backends/c/runtime/include");
        let mut reached: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut pending: Vec<String> = vec![header.to_string()];
        while let Some(text) = pending.pop() {
            for line in code_of(&text).lines() {
                let Some(rest) = line.trim().strip_prefix("#include") else {
                    continue;
                };
                let name = rest
                    .trim()
                    .trim_matches(|c| c == '<' || c == '>' || c == '"');
                if !name.starts_with("sce/") || !reached.insert(name.to_string()) {
                    continue;
                }
                let path = runtime_include.join(name);
                let included = std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
                pending.push(included);
            }
        }
        assert!(
            reached.contains("sce/sample.h") && reached.contains("sce/mem.h"),
            "the pool's header reaches the ownership contract and the memory functions' \
             declarations through it: {reached:?}",
        );
        assert!(
            !reached.contains("sce/text.h"),
            "the pool's header reaches `sce/text.h`, whose text routines every unit that \
             includes it would then hold: {reached:?}",
        );
    }

    /// docs/adr/0111 D4: a `shared` pool's header includes the lending form's,
    /// whose header includes the pool's, so the two compile in either order:
    /// whichever a unit includes second finds the other's guard set. A pool
    /// that is not shared is read the same way through the lending form's
    /// header, which a program that lends includes beside the pool's.
    #[test]
    fn a_c11_pools_two_headers_compile_included_in_either_order() {
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");
        for (name, sharing) in [("tx_pool_shared", "shared"), ("tx_pool_owner", "owner")] {
            let scxml = format!(
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="{name}" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>{sharing}</sce:sharing>
</scxml>"##
            );
            let label = DocumentLabel {
                identifier: name,
                diagnostic_label: name,
            };
            let out = compile_forge_from_string(&scxml, label, generator::Language::C11)
                .expect("a pool generates");
            let tmp = std::env::temp_dir().join(format!(
                "sce-build-buffer-pool-either-order-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).expect("create tmp dir");
            for (file, body) in out.files.iter().filter(|(n, _)| n.ends_with(".h")) {
                std::fs::write(tmp.join(file), body).expect("write generated header");
            }
            let pool_h = format!("{name}.h");
            let over_h = format!("{name}_over.h");
            for (first, second) in [(&pool_h, &over_h), (&over_h, &pool_h)] {
                let unit = tmp.join("unit.c");
                std::fs::write(
                    &unit,
                    format!(
                        "#include \"{first}\"\n#include \"{second}\"\n\n\
                         int main(void) {{\n    \
                         sce_slot_handle_t h = {name}_pool_acquire_for_encode();\n    \
                         {name}_over_t pool;\n    \
                         (void)pool;\n    \
                         return h.state == SCE_SLOT_INVALID;\n}}\n"
                    ),
                )
                .expect("write the unit");
                let compiled = std::process::Command::new("gcc")
                    .arg("-std=c11")
                    .arg("-fsyntax-only")
                    .arg("-Wall")
                    .arg("-Wextra")
                    .arg("-D__attribute__(x)=")
                    .arg("-I")
                    .arg(&tmp)
                    .arg("-I")
                    .arg(&runtime_include)
                    .arg(&unit)
                    .output()
                    .expect("gcc must be on PATH for the build environment");
                if !compiled.status.success() {
                    let _ = std::fs::remove_dir_all(&tmp);
                    panic!(
                        "a {sharing} pool's headers must compile with `{first}` included \
                         before `{second}`.\nstderr:\n{}",
                        String::from_utf8_lossy(&compiled.stderr),
                    );
                }
            }
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: region-size check on
    /// [`compile_forge_with_deploy`]. After section validation passes
    /// (the prerequisite gate), the storage footprint must fit the
    /// resolved region's `size`. A pool declaring `slot_count=32` ×
    /// `slot_size=4096` (= 128 KiB) against a region of 64 KiB raises
    /// `mem/pool-too-large` with the bytes_required / region_size
    /// values reflected in the message.
    #[test]
    fn buffer_pool_storage_exceeds_region_size_rejects_via_mem_pool_too_large() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        let deploy_yaml = r#"
version: "1.0"
topology:
  mcu_device:
    machines:
      mcu_node:
        source: pool_owner.scxml
        platform:
          class: mcu
          os: bare_metal
        memory:
          sram_regions:
            sram1:
              base: 0x08000000
              size: 65536
"#;
        let deploy = mesh::deploy::parse_deploy_str(deploy_yaml)
            .expect("deploy.yaml parses with sized sram region");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>32</sce:slot-count>
  <sce:slot-size>4096</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let err = compile_forge_with_deploy(
            scxml,
            label,
            generator::Language::Rust,
            Some(&deploy),
            Some("mcu_node"),
        )
        .expect_err("storage footprint exceeding region size must reject");
        let diags = err.to_diagnostics();
        assert_eq!(diags.len(), 1, "single diagnostic for mem-pool-too-large");
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::MemPoolTooLarge),
            "must be DiagnosticCode::MemPoolTooLarge; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("131072"),
            "message must name the bytes_required figure; got {}",
            d.message,
        );
        assert!(
            d.message.contains("65536"),
            "message must name the region_size figure; got {}",
            d.message,
        );
        assert!(
            d.message.contains("rx_pool_sram1") && d.message.contains("sram1"),
            "message must name pool + section for repair; got {}",
            d.message,
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E positive path: a pool whose
    /// storage footprint fits the resolved region size passes
    /// validation under [`compile_forge_with_deploy`] and produces
    /// the same (.h, .ld) pair as the deploy-unaware c11 entry.
    /// 8 × 256 = 2 KiB ≤ 64 KiB → pass.
    #[test]
    fn buffer_pool_storage_fits_region_size_passes() {
        let deploy_yaml = r#"
version: "1.0"
topology:
  mcu_device:
    machines:
      mcu_node:
        source: pool_owner.scxml
        platform:
          class: mcu
          os: bare_metal
        memory:
          sram_regions:
            sram1:
              base: 0x08000000
              size: 65536
"#;
        let deploy = mesh::deploy::parse_deploy_str(deploy_yaml).expect("deploy.yaml parses");
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>8</sce:slot-count>
  <sce:slot-size>256</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_with_deploy(
            scxml,
            label,
            generator::Language::C11,
            Some(&deploy),
            Some("mcu_node"),
        )
        .expect("pool footprint fitting region must pass and emit c11 (.h, _over.h, .ld)");
        assert_eq!(
            out.files.len(),
            3,
            "c11 emits header, the lending form's header (docs/adr/0111 D4) + linker fragment",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: the inter-pool
    /// sentinel is *linked*, not grepped.
    ///
    /// The spec's claim is a placement claim — the sentinel constrains
    /// "the byte distance from the previous section's tail" so a master
    /// script that splices an unaligned section after the pool still
    /// starts it on the boundary. Only a linker can decide whether that
    /// holds: `mem/inter-pool-padding-not-emitted` sees the emit marker,
    /// and a golden test sees the token, but neither can tell a working
    /// sentinel from a decorative one.
    ///
    /// Two facts make the probe able to fail:
    ///
    /// 1. **The pool footprint is deliberately not a multiple of the
    ///    alignment** (3 × 100 = 300 bytes, alignment 32). A pool whose
    ///    size already divides the alignment lands the next section on
    ///    the boundary with or without a sentinel, so the assertion
    ///    would hold against a fragment that does nothing.
    /// 2. **The trailing section carries no `ALIGN()` of its own.** The
    ///    spec notes the sentinel is redundant when the next section is
    ///    another pool; the splice case is the one it is *for*.
    ///
    /// The negative control links the same objects against a
    /// hand-written fragment with the sentinel removed and requires the
    /// link to fail. Without it a linker that ignored `ASSERT` — or a
    /// master script that never reached it — would report success for
    /// both arms and certify nothing.
    #[test]
    fn buffer_pool_linker_fragment_aligns_the_post_pool_boundary() {
        let Some(cc) = crate::toolchain::require_or_skip(
            "gcc",
            "compile the buffer-pool storage table so the linker has a \
             `.section` input to place (spec §synth-5-E)",
        ) else {
            return;
        };
        let Some(linker) = crate::toolchain::require_or_skip(
            "ld",
            "link the generated buffer-pool linker fragment and decide \
             whether the inter-pool sentinel aligns the post-pool boundary",
        ) else {
            return;
        };

        // The pool's own storage can no longer end off the boundary:
        // `slot-size` must be a multiple of `alignment`, so the slot type's
        // size is too and `count * size` always divides it. What the
        // sentinel actually defends is the case the spec names — a master
        // script splicing another section into the pool's output section
        // via the fragment's `KEEP(*(.<section>_<pool>*))` glob. So the
        // fixture splices one: 288 bytes of storage plus a 12-byte
        // author section is 300, and 300 % 32 == 12, so the post-pool
        // boundary moves only if the fragment moves it.
        const SLOT_COUNT: usize = 3;
        const SLOT_SIZE: usize = 96;
        const ALIGNMENT: usize = 32;
        const SPLICED_BYTES: usize = 12;
        assert_eq!(
            (SLOT_COUNT * SLOT_SIZE) % ALIGNMENT,
            0,
            "per-slot alignment makes the storage table's own size a multiple \
             of the alignment; a fixture that did not would be rejected at parse",
        );
        assert_ne!(
            (SLOT_COUNT * SLOT_SIZE + SPLICED_BYTES) % ALIGNMENT,
            0,
            "the spliced section must push the pool section's tail off the \
             boundary, or a fragment that emits no sentinel at all would \
             satisfy this test",
        );

        let scxml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="odd_pool" version="1.0">
  <sce:slot-count>{SLOT_COUNT}</sce:slot-count>
  <sce:slot-size>{SLOT_SIZE}</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>{ALIGNMENT}</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##
        );
        let label = DocumentLabel {
            identifier: "odd_pool",
            diagnostic_label: "odd_pool.scxml",
        };
        let out = compile_forge_from_string(&scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");

        let tmp = std::env::temp_dir().join(format!("sce-pool-link-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).expect("create link fixture dir");
        for (name, body) in &out.files {
            std::fs::write(tmp.join(name), body).expect("write generated artifact");
        }

        // The storage table is `static`, so a translation unit that never
        // reaches it leaves the compiler free to drop the whole section
        // and the linker with nothing to place. `odd_pool_slot_write`
        // is the shortest path that takes its address.
        std::fs::write(
            tmp.join("driver.c"),
            r#"#include <stdint.h>
#include <stddef.h>
#include "odd_pool.h"

/* Spliced into the pool's own output section through the fragment's
   `KEEP(*(.sram1_odd_pool*))` glob — the master-script case the
   sentinel exists for. Its odd size is what pushes the section's tail
   off the boundary now that the storage table's own size cannot. */
__attribute__((section(".sram1_odd_pool_spliced"), used)) uint8_t spliced_buf[SCE_SPLICED_BYTES];

/* The spliced section: no ALIGN() of its own, so its base is whatever
   the region cursor holds when the pool's output section ends. */
__attribute__((section(".after_pool"), used)) uint8_t author_buf[4];

volatile uint8_t *sce_test_sink;

void _start(void) {
    sce_slot_handle_t h = odd_pool_pool_acquire_for_encode();
    sce_test_sink = odd_pool_slot_write(&h);
    sce_test_sink = spliced_buf;
}
"#
            .replace("SCE_SPLICED_BYTES", &SPLICED_BYTES.to_string()),
        )
        .expect("write driver.c");

        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");
        let obj = tmp.join("driver.o");
        let compile = std::process::Command::new(&cc)
            .arg("-c")
            .arg("-std=c11")
            .arg("-ffreestanding")
            .arg("-Os")
            .arg("-I")
            .arg(&tmp)
            .arg("-I")
            .arg(&runtime_include)
            .arg(tmp.join("driver.c"))
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("gcc must be runnable for the build environment");
        assert!(
            compile.status.success(),
            "the generated pool header must compile.\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&compile.stdout),
            String::from_utf8_lossy(&compile.stderr),
        );

        // A master script in the shape the buffer-pool section documents:
        // a MEMORY region, the fragment spliced in by INCLUDE, then an
        // unaligned author section. The ASSERTs are the observation — they
        // read linker-resolved addresses, so no object reader is needed.
        let master = |splice: &str| {
            format!(
                r#"MEMORY {{
  FLASH (rx)  : ORIGIN = 0x08000000, LENGTH = 256K
  SRAM1 (rw)  : ORIGIN = 0x20000000, LENGTH = 128K
}}
SECTIONS {{ .text : {{ *(.text*) }} > FLASH }}
{splice}
SECTIONS {{
  .after_pool (NOLOAD) : {{ KEEP(*(.after_pool*)) }} > SRAM1
  ASSERT(ADDR(.sram1_odd_pool) >= ORIGIN(SRAM1), "pool escaped its MEMORY region")
  ASSERT(ADDR(.sram1_odd_pool) % {ALIGNMENT} == 0, "pool section base is not aligned")
  ASSERT(ADDR(.after_pool) % {ALIGNMENT} == 0, "post-pool boundary is not aligned")
}}
"#
            )
        };

        let link = |script_name: &str, script: &str| {
            std::fs::write(tmp.join(script_name), script).expect("write master linker script");
            std::process::Command::new(&linker)
                // `-L` must precede `-T`: ld processes the command line in
                // order and resolves the script's `INCLUDE` while parsing
                // `-T`, so a search path given afterwards arrives too late.
                .arg("-L")
                .arg(&tmp)
                .arg("-T")
                .arg(tmp.join(script_name))
                .arg("-o")
                .arg(tmp.join(format!("{script_name}.elf")))
                .arg(&obj)
                .output()
                .expect("ld must be runnable for the build environment")
        };

        let live = link("live.ld", &master("INCLUDE odd_pool_pool.ld"));

        // Negative control: the same link with the sentinel taken out.
        // It must fail, or the ASSERTs above are not being evaluated and
        // the positive arm proves nothing.
        let control = link(
            "control.ld",
            &master(&format!(
                "SECTIONS {{ .sram1_odd_pool (NOLOAD) : ALIGN({ALIGNMENT}) \
                 {{ KEEP(*(.sram1_odd_pool*)) }} > SRAM1 }}"
            )),
        );

        let live_ok = live.status.success();
        let control_ok = control.status.success();
        let _ = std::fs::remove_dir_all(&tmp);

        assert!(
            !control_ok,
            "the sentinel-free control must fail to link; it succeeded, so the \
             ASSERT directives are not deciding anything and the positive arm \
             below is vacuous",
        );
        assert!(
            live_ok,
            "the generated linker fragment must align the post-pool boundary. \
             An `ALIGN()` on the pool's own output section constrains only that \
             section's base; a `. = ALIGN(N);` written *after* the section's \
             closing brace does not move a region-allocated successor, because \
             the linker advances `> SRAM1` from the region cursor rather than \
             from the location counter. The sentinel has to be inside the \
             output section body, where it grows the section itself.\
             \nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&live.stdout),
            String::from_utf8_lossy(&live.stderr),
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E codegen-invariant force-fixture (linker
    /// padding sentinel).
    /// The `mem/inter-pool-padding-not-emitted` self-check inspects
    /// the rendered linker fragment for the `. = ALIGN(N);` sentinel
    /// (§synth-5-E). In normal use the template always
    /// emits the sentinel — the diagnostic exists to catch a future
    /// template edit that drops it. This force-fixture drives the
    /// invariant check directly with a synthesized broken fragment
    /// so the diagnostic has a live consumer per
    /// `feedback_silently_broken_hooks.md`. The convert path is
    /// validated end-to-end (ValidationError → Diagnostic →
    /// DiagnosticCode), keeping the normal-render path
    /// performance-free.
    #[test]
    fn buffer_pool_inter_pool_padding_self_check_force_fixture() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        use forge::error::{ForgeError, Located, ValidationError};
        // Synthesize the codegen-invariant violation through the
        // ValidationError → diagnostic conversion pipeline rather
        // than through a live render call. The render path always
        // emits the sentinel by template construction; this fixture
        // forces the diagnostic so the wire format and convert path
        // stay byte-stable.
        let err: ForgeError = ValidationError::BufferPoolInterPoolPaddingNotEmitted {
            name: "rx_pool_sram1".into(),
        }
        .into();
        let located: Located<ForgeError> = Located::new(err, "rx_pool_sram1.scxml", None, None);
        let diags = located.to_diagnostics();
        assert_eq!(diags.len(), 1);
        let d = &diags[0];
        assert!(
            matches!(d.code, DiagnosticCode::MemInterPoolPaddingNotEmitted),
            "must be DiagnosticCode::MemInterPoolPaddingNotEmitted; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("rx_pool_sram1"),
            "message must name the offending pool; got {}",
            d.message,
        );
        assert!(
            d.message.contains(". = ALIGN(N);"),
            "message must name the missing artifact; got {}",
            d.message,
        );
        assert!(
            d.message.contains("§synth-5-E"),
            "message must cite the spec anchor; got {}",
            d.message,
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E codegen-invariant force-fixture
    /// (sample.h include guard).
    /// The `pool/sample-typestate-attributes-disabled` self-check
    /// guards the `#include <sce/sample.h>` directive in
    /// `tools/codegen/templates/forge/c/buffer_pool.h.jinja2`. The
    /// runtime header is the producer of the typestate macro
    /// family (`SCE_CONSUMABLE` / `SCE_CALLABLE_WHEN` /
    /// `SCE_SET_TYPESTATE` / `SCE_PARAM_TYPESTATE` / `SCE_WARN_UNUSED`) +
    /// the `sce_sample_t` borrow type; consumer builds compiling
    /// against just the per-pool header inherit those decls only when
    /// the include is present. In normal use the template emits the
    /// include unconditionally — this fixture drives the
    /// ValidationError → Diagnostic → DiagnosticCode pipeline directly
    /// against a synthesized broken-emit scenario so the diagnostic has
    /// a live consumer per `feedback_silently_broken_hooks.md` and the
    /// wire format / convert path stays byte-stable. Mirrors the β
    /// `mem/inter-pool-padding-not-emitted` codegen self-check shape.
    #[test]
    fn buffer_pool_sample_typestate_pull_through_self_check_force_fixture() {
        use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
        use forge::error::{ForgeError, Located, ValidationError};
        let err: ForgeError = ValidationError::BufferPoolSampleTypestateAttributesDisabled {
            name: "rx_pool_sram1".into(),
        }
        .into();
        let located: Located<ForgeError> = Located::new(err, "rx_pool_sram1.scxml", None, None);
        let diags = located.to_diagnostics();
        assert_eq!(diags.len(), 1);
        let d = &diags[0];
        assert!(
            matches!(
                d.code,
                DiagnosticCode::PoolSampleTypestateAttributesDisabled
            ),
            "must be DiagnosticCode::PoolSampleTypestateAttributesDisabled; got {:?}",
            d.code,
        );
        assert!(
            d.message.contains("rx_pool_sram1"),
            "message must name the offending pool; got {}",
            d.message,
        );
        assert!(
            d.message.contains("#include <sce/sample.h>"),
            "message must name the missing artifact; got {}",
            d.message,
        );
        assert!(
            d.message.contains("§synth-5-E"),
            "message must cite the spec anchor; got {}",
            d.message,
        );
    }

    /// Locate a Clang ≥ 9 binary. Typestate analysis requires Clang's
    /// `consumable` / `callable_when` / `param_typestate` /
    /// `set_typestate` / `warn_unused_result` attribute family which
    /// GCC does not implement.
    ///
    /// Discovery is delegated to [`crate::toolchain`], which searches
    /// past `PATH` into the versioned install directories distributions
    /// use. This function previously probed a hardcoded
    /// `clang`..`clang-9` name list against `PATH` only, so a host with
    /// Clang under `/usr/lib/llvm-19/bin` and no `clang` symlink
    /// reported "no Clang" and skipped the whole typestate axis.
    ///
    /// A miss still skips rather than fails — the gcc compile-check
    /// above already covers the silently-inert path mandated by §synth-5-E
    /// — unless `SCE_REQUIRE_TOOLS` is set, which a CI
    /// lane uses to assert this axis actually ran.
    #[cfg(test)]
    fn locate_clang_binary() -> Option<std::path::PathBuf> {
        crate::toolchain::require_or_skip(
            "clang",
            "check that the typestate attribute family stays inert in C \
             (§synth-5-E)",
        )
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: the typestate layer as the spec
    /// describes it does not exist on this API's shape. This test pins
    /// the measured behaviour, not the claim.
    ///
    /// Measured against Clang 19.1.7:
    ///
    /// * `consumable` applies to C++ *classes* — dropped on a C struct
    ///   with `-Wignored-attributes`.
    /// * `callable_when` / `set_typestate` apply to *member* functions
    ///   — dropped on a free function in C and in C++ alike.
    /// * `param_typestate` requires an identifier; the string form the
    ///   spec writes (`param_typestate("unconsumed")`) is a hard error
    ///   in C++ and dropped in C.
    ///
    /// So `-Wconsumed` produces nothing for these declarations, and
    /// two things must hold:
    ///
    /// 1. the typestate misuse patterns **compile** — no diagnostic
    ///    exists to catch them, which is exactly why the analyzer
    ///    and runtime layers carry the whole contract on this backend;
    /// 2. the `warn_unused_result` pattern is still **rejected** — that
    ///    attribute is the one member of the original five that works.
    ///
    /// The previous version of this test asserted all three were
    /// rejected, and passed. It was measuring its own fixture: the
    /// attribute-syntax errors made compilation fail, and the echoed
    /// source line containing `"unconsumed"` satisfied its substring
    /// check for `"consumed"`. Both signals it read were artefacts.
    ///
    /// If case 1 ever starts failing, Clang has gained C support for
    /// the family — at which point `SCE_OWNERSHIP_ATTRS_AVAILABLE`'s
    /// pin to 0 and the defensive default that reads it both need
    /// revisiting. That is the drift this direction guards.
    ///
    /// Skips informatively on build environments without Clang.
    #[test]
    fn sample_h_typestate_is_inert_in_c_and_only_warn_unused_survives() {
        let Some(clang) = locate_clang_binary() else {
            return;
        };

        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");

        // Each entry: (case-name, driver source, must_be_rejected).
        // All three drivers share the same prologue + struct bodies so
        // `sce_sample_t` can be instantiated locally without a runtime
        // crate link.
        let prologue = r#"#include <sce/sample.h>
struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };
"#;
        let cases: &[(&str, &str, bool)] = &[
            (
                "use-after-take",
                r#"
int main(void) {
    sce_sample_t s = (sce_sample_t){ 0 };
    uint8_t buf[16];
    size_t n = 0;
    (void)sce_sample_take(&s, buf, sizeof buf, &n);
    /* Typestate violation: payload accessor is callable_when("unconsumed")
     * but the prior take transitioned the sample to "consumed". */
    const uint8_t *p = sce_sample_payload(&s);
    (void)p;
    return 0;
}
"#,
                // No diagnostic exists: callable_when is dropped on a
                // free function, so the use-after-take compiles.
                false,
            ),
            (
                "double-take",
                r#"
int main(void) {
    sce_sample_t s = (sce_sample_t){ 0 };
    uint8_t buf[16];
    size_t n = 0;
    (void)sce_sample_take(&s, buf, sizeof buf, &n);
    /* Typestate violation: param_typestate("unconsumed") but the prior
     * take has already transitioned the sample to "consumed". */
    (void)sce_sample_take(&s, buf, sizeof buf, &n);
    return 0;
}
"#,
                // Same reason: param_typestate never attached.
                false,
            ),
            (
                "warn-unused-result-ignored",
                r#"
int main(void) {
    sce_sample_t s = (sce_sample_t){ 0 };
    uint8_t buf[16];
    size_t n = 0;
    /* warn_unused_result violation: sce_sample_take returns
     * sce_result_t; discarding it forfeits the OK / ERR signal
     * the spec mandates the caller inspect. */
    sce_sample_take(&s, buf, sizeof buf, &n);
    return 0;
}
"#,
                // warn_unused_result is real on both compilers and
                // both languages; this one must still be rejected.
                true,
            ),
        ];

        for (case, body, must_be_rejected) in cases {
            let tmp = std::env::temp_dir().join(format!(
                "sce-build-typestate-probe-{}-{}",
                std::process::id(),
                case,
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).expect("create tmp dir");
            let driver = tmp.join("driver.c");
            std::fs::write(&driver, format!("{}{}", prologue, body)).expect("write driver.c");

            let out = std::process::Command::new(&clang)
                .arg("-std=c11")
                .arg("-Wall")
                .arg("-Wextra")
                .arg("-Wconsumed")
                .arg("-Wthread-safety")
                .arg("-Werror=consumed")
                .arg("-Werror=unused-result")
                .arg("-c")
                .arg("-I")
                .arg(&runtime_include)
                .arg(&driver)
                .arg("-o")
                .arg(tmp.join("driver.o"))
                .output()
                .expect("clang must execute");

            let stderr = String::from_utf8_lossy(&out.stderr);
            let _ = std::fs::remove_dir_all(&tmp);

            if *must_be_rejected {
                assert!(
                    !out.status.success(),
                    "clang must REJECT the {case} pattern: it rests on \
                     `warn_unused_result`, which is the one attribute of \
                     the original family that applies to these \
                     declarations. Compilation succeeding means \
                     SCE_WARN_UNUSED stopped expanding. stderr:\n{stderr}",
                );
                assert!(
                    stderr.to_lowercase().contains("unused"),
                    "the {case} diagnostic must be the unused-result one, \
                     so a rejection arriving from some other axis is \
                     visible. stderr:\n{stderr}",
                );
            } else {
                assert!(
                    out.status.success(),
                    "the {case} pattern must COMPILE. Clang's consumed \
                     analysis does not apply to this header's \
                     free-function C API — `consumable` is class-only and \
                     `callable_when` / `set_typestate` are member-only — \
                     so no diagnostic exists to catch it, and the analyzer \
                     3 / 3.5 carry the contract instead. A rejection here \
                     means the family became applicable: revisit the \
                     SCE_OWNERSHIP_ATTRS_AVAILABLE pin to 0 and the Layer \
                     3.5 default that reads it. stderr:\n{stderr}",
                );
                assert!(
                    !stderr.to_lowercase().contains("ignored-attributes"),
                    "the {case} driver compiled but Clang warned that \
                     attributes were ignored — the typestate family must \
                     expand to nothing rather than to something the \
                     compiler then drops, or `-Werror` consumers break. \
                     stderr:\n{stderr}",
                );
            }
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: the silently-inert axis.
    /// On non-Clang toolchains the typestate attribute family (per
    /// `<sce/sample.h>`) expands to empty per §synth-5-E;
    /// the emitted pool header + transitively pulled-in sample.h must
    /// still compile under host gcc with strict flags including
    /// `-Werror` so a hypothetical extension that emits a stray
    /// warning surfaces. This test pairs with the Clang-axis reject
    /// test above — Clang catches the typestate violations, gcc
    /// merely confirms the host build is clean despite the
    /// silently-inert macros.
    #[test]
    fn buffer_pool_emitted_header_with_sample_pull_through_compiles_silently_under_gcc() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "rx_pool_sram1",
            diagnostic_label: "rx_pool_sram1.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("forge c11 codegen must succeed for a well-formed buffer-pool");
        let header = out
            .files
            .iter()
            .find(|(n, _)| n == "rx_pool_sram1.h")
            .map(|(_, body)| body.as_str())
            .expect("header file must be `rx_pool_sram1.h`");

        let tmp =
            std::env::temp_dir().join(format!("sce-build-eps-gcc-silent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create tmp dir");
        std::fs::write(tmp.join("rx_pool_sram1.h"), header).expect("write generated header");
        // Minimal driver — just `#include "<pool>.h"` to drive the
        // include chain through `<sce/sample.h>`. The `(void)0`
        // statement keeps `main` well-formed; we are not exercising
        // pool functions here (the γ functional test already does).
        std::fs::write(
            tmp.join("driver.c"),
            r#"#include "rx_pool_sram1.h"
struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };
int main(void) { (void)0; return 0; }
"#,
        )
        .expect("write driver.c");

        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let runtime_include = crate_dir.join("../backends/c/runtime/include");
        let out = std::process::Command::new("gcc")
            .arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            .arg("-Werror")
            // Strip the host-incompatible section attribute on the
            // pool storage table (`.sram1_rx_pool_sram1` does not exist
            // on the host toolchain). The same suppression neutralises
            // any `__attribute__` payload elsewhere in the include
            // chain — the typestate attributes are already empty under gcc
            // per the silently-inert path.
            .arg("-D__attribute__(x)=")
            .arg("-I")
            .arg(&tmp)
            .arg("-I")
            .arg(&runtime_include)
            .arg("-c")
            .arg(tmp.join("driver.c"))
            .arg("-o")
            .arg(tmp.join("driver.o"))
            .output()
            .expect("gcc must be on PATH");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let success = out.status.success();
        let _ = std::fs::remove_dir_all(&tmp);

        assert!(
            success,
            "buffer_pool.h emission with #include <sce/sample.h> must \
             compile under host gcc -std=c11 -Wall -Wextra -Werror; the \
             silently-inert path means 0 warnings AND clean exit. \
             stdout:\n{stdout}\nstderr:\n{stderr}",
        );
    }

    /// Drift guard: the `tools/codegen/templates/forge/c/
    /// buffer_pool.h.jinja2` template must contain the
    /// `#include <sce/sample.h>` directive that the force-fixture
    /// above's diagnostic guards against. The presence of the include
    /// in the template is the *real* enforcement — the diagnostic only
    /// fires if it goes missing. This test reads the template directly
    /// so a future edit removing the include surfaces here even before
    /// any pool render runs. Pairs with
    /// `buffer_pool_sample_typestate_pull_through_self_check_force_fixture`
    /// which exercises the diagnostic wire format.
    #[test]
    fn buffer_pool_template_pulls_in_sce_sample_h() {
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let template_path =
            crate_dir.join("../tools/codegen/templates/forge/c/buffer_pool.h.jinja2");
        let body = std::fs::read_to_string(&template_path).unwrap_or_else(|e| {
            panic!(
                "template {} must exist for the sample-runtime integration: {e}",
                template_path.display(),
            )
        });
        assert!(
            body.contains("#include <sce/sample.h>"),
            "buffer_pool.h.jinja2 must `#include <sce/sample.h>` so consumer \
             builds inherit the typestate attribute family + \
             sce_sample_t; missing this is the codegen-invariant violation \
             pool/sample-typestate-attributes-disabled guards against \
             (RFC §synth-5-E)",
        );
    }

    // ── §synth-5-C / §synth-5-E link-side pool-ref schema ──────────────────

    /// SCE Protocol-Synthesis RFC §synth-5-C body + §synth-5-E schema-only: a link
    /// document with `<sce:rx-pool ref="..."/>` / `<sce:tx-pool ref="..."/>`
    /// children parses successfully and emits the pool refs as
    /// `pub const RX_POOL` / `pub const TX_POOL` on the wrapper struct.
    /// This test pins the link-side schema-only surface; the
    /// cross-resolution validator (`link/pool-slot-smaller-than-framer-max`,
    /// `validate_link_pool_framer_resolution`) is wired through
    /// `compile_forge_with_imports` and is not exercised here.
    #[test]
    fn link_with_rx_pool_tx_pool_emits_constants() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:rx-pool ref="rx_pool_sram1"/>
  <sce:tx-pool ref="tx_pool_sram1"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("link with rx-pool/tx-pool must parse and emit");
        assert_eq!(out.files.len(), 1);
        let (_, body) = &out.files[0];
        assert!(
            body.contains("pub const RX_POOL: &'static str = \"rx_pool_sram1\";"),
            "RX_POOL constant must lower the rx-pool ref; full source:\n{body}",
        );
        assert!(
            body.contains("pub const TX_POOL: &'static str = \"tx_pool_sram1\";"),
            "TX_POOL constant must lower the tx-pool ref; full source:\n{body}",
        );

        // Without <sce:rx-pool>, the constant must NOT emit (silent
        // omission, not a default value). This pins the {% if %}
        // guard on the template against drift.
        let no_pools = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let out = compile_forge_from_string(no_pools, label, generator::Language::Rust)
            .expect("link without pools must still emit");
        let (_, body) = &out.files[0];
        assert!(
            !body.contains("RX_POOL"),
            "RX_POOL must NOT emit when no <sce:rx-pool> declared; full source:\n{body}",
        );
        assert!(
            !body.contains("TX_POOL"),
            "TX_POOL must NOT emit when no <sce:tx-pool> declared; full source:\n{body}",
        );
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E stage-pool gate: link-side
    /// `<sce:stage-pool ref="X"/>` lowers to a `STAGE_POOL` const on
    /// the Rust side and a `_LINK_STAGE_POOL` macro on the C11 side,
    /// mirroring the `<sce:rx-pool>` / `<sce:tx-pool>` precedent. The
    /// `{% if has_stage_pool %}` guard means absence emits nothing —
    /// the field is link-declared, not link-required, so borrow-only
    /// callbacks (`<sce:on-sample link="X">` consumers that never
    /// call `Sample::take()`) remain valid without any stage-copy
    /// destination.
    #[test]
    fn link_with_stage_pool_emits_constant() {
        let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:stage-pool ref="scout_stage_pool"/>
</scxml>"##;
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: "udp_scout.scxml",
        };
        let out = compile_forge_from_string(scxml, label, generator::Language::Rust)
            .expect("link with stage-pool must parse and emit");
        let (_, body) = &out.files[0];
        assert!(
            body.contains("pub const STAGE_POOL: &'static str = \"scout_stage_pool\";"),
            "STAGE_POOL constant must lower the stage-pool ref; full source:\n{body}",
        );

        // C11 backend emits the same field as a `_LINK_STAGE_POOL`
        // preprocessor macro — round-tripping via the
        // `link.h.jinja2` template's `{% if has_stage_pool %}` guard.
        let out_c = compile_forge_from_string(scxml, label, generator::Language::C11)
            .expect("c11 backend must accept the same link");
        let (_, body_c) = &out_c.files[0];
        assert!(
            body_c.contains("#define UDP_SCOUT_LINK_STAGE_POOL \"scout_stage_pool\""),
            "C11 backend must emit the STAGE_POOL macro; full source:\n{body_c}",
        );

        // Absence path: no `<sce:stage-pool>` ⇒ no STAGE_POOL anywhere
        // in the generated output. Pins the `{% if %}` guard against
        // template drift that would inject an empty default.
        let no_stage = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
</scxml>"##;
        let out_none = compile_forge_from_string(no_stage, label, generator::Language::Rust)
            .expect("link without stage-pool must still emit");
        let (_, body_none) = &out_none.files[0];
        assert!(
            !body_none.contains("STAGE_POOL"),
            "STAGE_POOL must NOT emit when no <sce:stage-pool>; full source:\n{body_none}",
        );
        let out_c_none = compile_forge_from_string(no_stage, label, generator::Language::C11)
            .expect("c11 backend without stage-pool must still emit");
        let (_, body_c_none) = &out_c_none.files[0];
        assert!(
            !body_c_none.contains("LINK_STAGE_POOL"),
            "C11 LINK_STAGE_POOL must NOT emit absent <sce:stage-pool>; \
             full source:\n{body_c_none}",
        );
    }

    /// RFC §synth-5-C cross-resolution fixtures. Three sibling files in
    /// a tempdir — link.scxml + scout_frame_codec.scxml + a buffer-pool —
    /// drive `compile_forge_with_imports` through enrichment so the
    /// link's `<sce:rx-pool>` / `<sce:tx-pool>` ref can be cross-checked
    /// against the framer codec's largest frame.
    fn write_link_pool_fixture_files(
        dir: &std::path::Path,
        framer_byte_count: u32,
        rx_slot_size: u32,
        tx_slot_size: u32,
    ) -> (std::path::PathBuf, &'static str) {
        // Codec body: a single payload field whose bound is
        // `framer_byte_count`. Its largest frame is exactly that many
        // bytes — no variant/repeat/tlv-chain bodies in play, so
        // `ImportContext::codec_largest_written_bytes` matches
        // `framer_byte_count`.
        let codec_scxml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="scout_frame_codec">
  <datamodel>
    <sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="tail" sce:max-size="{framer_byte_count}"/>
  </datamodel>
</scxml>"##
        );
        std::fs::write(dir.join("scout_frame_codec.scxml"), codec_scxml).unwrap();

        // Two distinct pools so the rx/tx axes can carry different
        // slot-sizes — driver tests parameterise the side under test.
        //
        // Alignment 8 rather than 32: the subject here is a pool whose
        // slots are smaller than the framer's largest frame (32) —
        // the driver tests go down to 8 — and `<sce:slot-size>` must be
        // a whole multiple of `<sce:alignment>`, so a boundary larger
        // than the smallest slot under test is rejected at parse time
        // and never reaches the cross-resolution check these are about.
        let rx_pool_scxml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>{rx_slot_size}</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>8</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##
        );
        std::fs::write(dir.join("rx_pool_sram1.scxml"), rx_pool_scxml).unwrap();

        let tx_pool_scxml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="tx_pool_sram1">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>{tx_slot_size}</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>8</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##
        );
        std::fs::write(dir.join("tx_pool_sram1.scxml"), tx_pool_scxml).unwrap();

        let link_path = dir.join("udp_scout.scxml");
        let link_body = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:import as="scout_frame_codec" kind="codec" src="scout_frame_codec.scxml"/>
  <sce:import as="rx_pool_sram1" kind="buffer-pool" src="rx_pool_sram1.scxml"/>
  <sce:import as="tx_pool_sram1" kind="buffer-pool" src="tx_pool_sram1.scxml"/>
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:rx-pool ref="rx_pool_sram1"/>
  <sce:tx-pool ref="tx_pool_sram1"/>
</scxml>"##;
        std::fs::write(&link_path, link_body).unwrap();
        (link_path, "udp_scout.scxml")
    }

    #[test]
    fn link_with_undersized_rx_pool_rejects_via_link_pool_slot_smaller_than_framer_max() {
        use crate::forge::error::{ForgeError, ValidationError};
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        // framer worst-case = 32 bytes, rx slot = 16 bytes (undersized),
        // tx slot = 64 bytes (sufficient). The cross-resolver must
        // surface the rx-axis violation first per the iteration order
        // (rx, tx).
        let (link_path, link_label) = write_link_pool_fixture_files(tmp.path(), 32, 16, 64);
        let content = std::fs::read_to_string(&link_path).unwrap();
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: link_label,
        };
        let result = compile_forge_with_imports(
            &content,
            label,
            generator::Language::Rust,
            tmp.path(),
            &ForgeCompileOptions::default(),
        );
        let err = match result {
            Ok(_) => panic!("undersized rx-pool must be rejected at cross-resolution"),
            Err(e) => e,
        };
        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::LinkPoolSlotSmallerThanFramerMax {
                    link_name,
                    pool_side,
                    pool_alias,
                    pool_slot_size,
                    framer_alias,
                    framer_max_bytes,
                } => {
                    assert_eq!(link_name, "udp_scout");
                    assert_eq!(*pool_side, "rx");
                    assert_eq!(pool_alias, "rx_pool_sram1");
                    assert_eq!(*pool_slot_size, 16);
                    assert_eq!(framer_alias, "scout_frame_codec");
                    assert_eq!(*framer_max_bytes, 32);
                }
                other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
            },
            other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
        }
    }

    #[test]
    fn link_with_undersized_tx_pool_rejects_via_link_pool_slot_smaller_than_framer_max() {
        use crate::forge::error::{ForgeError, ValidationError};
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        // framer worst-case = 32 bytes, rx slot = 64 bytes (sufficient),
        // tx slot = 8 bytes (undersized). Cross-resolver must reach the
        // tx axis after rx passes.
        let (link_path, link_label) = write_link_pool_fixture_files(tmp.path(), 32, 64, 8);
        let content = std::fs::read_to_string(&link_path).unwrap();
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: link_label,
        };
        let result = compile_forge_with_imports(
            &content,
            label,
            generator::Language::Rust,
            tmp.path(),
            &ForgeCompileOptions::default(),
        );
        let err = match result {
            Ok(_) => panic!("undersized tx-pool must be rejected at cross-resolution"),
            Err(e) => e,
        };
        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::LinkPoolSlotSmallerThanFramerMax {
                    pool_side,
                    pool_alias,
                    pool_slot_size,
                    framer_max_bytes,
                    ..
                } => {
                    assert_eq!(*pool_side, "tx");
                    assert_eq!(pool_alias, "tx_pool_sram1");
                    assert_eq!(*pool_slot_size, 8);
                    assert_eq!(*framer_max_bytes, 32);
                }
                other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
            },
            other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
        }
    }

    /// The link fixture of [`write_link_pool_fixture_files`] with a framer
    /// of one `uint16` VLE: its encode writes at most 3 bytes, and a decode
    /// accepts the value padded to the 9 bytes of the longest ZInt, so a
    /// peer's frame the decode accepts is 9 bytes long.
    fn write_vle_framer_link_fixture_files(
        dir: &std::path::Path,
        rx_slot_size: u32,
        tx_slot_size: u32,
    ) -> (std::path::PathBuf, &'static str) {
        let written = write_link_pool_fixture_files(dir, 8, rx_slot_size, tx_slot_size);
        let codec_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="scout_frame_codec">
  <datamodel>
    <sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>"##;
        std::fs::write(dir.join("scout_frame_codec.scxml"), codec_scxml).unwrap();
        written
    }

    type LinkCompile =
        Result<generator::GeneratedOutput, forge::error::Located<forge::error::ForgeError>>;

    fn compile_link_fixture(
        dir: &std::path::Path,
        link_path: &std::path::Path,
        link_label: &str,
    ) -> LinkCompile {
        let content = std::fs::read_to_string(link_path).unwrap();
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: link_label,
        };
        compile_forge_with_imports(
            &content,
            label,
            generator::Language::Rust,
            dir,
            &ForgeCompileOptions::default(),
        )
    }

    #[test]
    fn an_rx_pool_holds_the_frame_a_decode_accepts_and_a_tx_pool_the_frame_an_encode_writes() {
        use crate::forge::error::{ForgeError, ValidationError};
        use tempfile::TempDir;

        // An rx slot of 8 holds every frame the encode writes (3 bytes) and
        // not the 9 a peer may pad the VLE to: refused on the rx side, with
        // the received figure.
        let tmp = TempDir::new().expect("tempdir");
        let (link_path, link_label) = write_vle_framer_link_fixture_files(tmp.path(), 8, 8);
        let err = match compile_link_fixture(tmp.path(), &link_path, link_label) {
            Ok(_) => panic!("an rx slot shorter than a padded VLE frame must be refused"),
            Err(e) => e,
        };
        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::LinkPoolSlotSmallerThanFramerMax {
                    pool_side,
                    pool_slot_size,
                    framer_max_bytes,
                    ..
                } => {
                    assert_eq!(*pool_side, "rx");
                    assert_eq!(*pool_slot_size, 8);
                    assert_eq!(*framer_max_bytes, 9);
                }
                other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
            },
            other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
        }

        // An rx slot of 16 holds the padded frame, and a tx slot of 8 the
        // 3 bytes the encode writes: the link is accepted.
        let tmp = TempDir::new().expect("tempdir");
        let (link_path, link_label) = write_vle_framer_link_fixture_files(tmp.path(), 16, 8);
        compile_link_fixture(tmp.path(), &link_path, link_label)
            .expect("an rx slot of the received frame and a tx slot of the written one pass");
    }

    /// A framer with no largest frame is one no slot holds, so a link that
    /// names a pool for it is refused, and not passed for want of a number to
    /// compare. Turns red where a framer whose size is a refusal is skipped.
    #[test]
    fn a_framer_with_no_largest_frame_is_held_by_no_slot() {
        use crate::forge::error::{ForgeError, ValidationError};
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        let (link_path, link_label) = write_link_pool_fixture_files(tmp.path(), 32, 64, 64);
        // A byte string to the end of the frame that states no bound.
        let codec_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="scout_frame_codec">
  <datamodel>
    <sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="tail"/>
  </datamodel>
</scxml>"##;
        std::fs::write(tmp.path().join("scout_frame_codec.scxml"), codec_scxml).unwrap();
        let err = match compile_link_fixture(tmp.path(), &link_path, link_label) {
            Ok(_) => panic!("a pool that holds a framer with no largest frame must be refused"),
            Err(e) => e,
        };
        match &err.error {
            ForgeError::Validation(boxed) => match boxed.as_ref() {
                ValidationError::LinkPoolSlotSmallerThanFramerMax {
                    pool_side,
                    framer_max_bytes,
                    ..
                } => {
                    assert_eq!(*pool_side, "rx");
                    assert_eq!(*framer_max_bytes, u64::MAX);
                }
                other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
            },
            other => panic!("expected LinkPoolSlotSmallerThanFramerMax, got: {other:?}"),
        }
    }

    /// A `MAX_ENCODED_BYTES` a generated Rust codec states: a number, or, for
    /// a codec some of whose byte strings and texts the build that compiles
    /// the tree bounds (docs/adr/0222, D4), its bytes plus the constant of
    /// each such limit as many times as the frame counts it.
    #[derive(Debug, PartialEq, Eq)]
    struct StatedFrame {
        /// The bytes no build limit moves.
        bytes: u64,
        /// Each limit's constant, `SCHEMA_MAX`, and how many times it is added.
        limits: std::collections::BTreeMap<String, u64>,
    }

    impl StatedFrame {
        /// The frame the constant states where each limit is `value`.
        fn at(&self, value: u64) -> u64 {
            self.limits.values().fold(self.bytes, |frame, count| {
                frame.saturating_add(value.saturating_mul(*count))
            })
        }
    }

    /// The `MAX_ENCODED_BYTES` a generated Rust codec states, each time it
    /// states one, read as the generator writes it: `137`, or
    /// `14usize.saturating_add(super::limits::SCHEMA_MAX)`, a limit counted
    /// more than once as `.saturating_add(super::limits::N.saturating_mul(2))`.
    fn stated_largest_frames(text: &str) -> Vec<StatedFrame> {
        const STATED: &str = "pub const MAX_ENCODED_BYTES: usize = ";
        const LIMIT: &str = ".saturating_add(super::limits::";
        text.lines()
            .filter_map(|line| line.trim_start().strip_prefix(STATED))
            .map(|rest| {
                let stated = rest.trim_end_matches(';');
                let (bytes, mut terms) = stated.split_once("usize").unwrap_or((stated, ""));
                let bytes = bytes
                    .parse()
                    .unwrap_or_else(|e| panic!("`{rest}` states no number: {e}"));
                let mut limits = std::collections::BTreeMap::new();
                while !terms.is_empty() {
                    let term = terms
                        .strip_prefix(LIMIT)
                        .unwrap_or_else(|| panic!("`{rest}` adds no limit at `{terms}`"));
                    let end = term
                        .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
                        .unwrap_or(term.len());
                    let (constant, after) = term.split_at(end);
                    let (count, after) = match after.strip_prefix(".saturating_mul(") {
                        Some(times) => {
                            let (count, after) = times
                                .split_once("))")
                                .unwrap_or_else(|| panic!("`{rest}` closes no product"));
                            let count: u64 = count
                                .parse()
                                .unwrap_or_else(|e| panic!("`{rest}` counts no number: {e}"));
                            (count, after)
                        }
                        None => (
                            1,
                            after
                                .strip_prefix(')')
                                .unwrap_or_else(|| panic!("`{rest}` closes no sum")),
                        ),
                    };
                    *limits.entry(constant.to_string()).or_insert(0) += count;
                    terms = after;
                }
                StatedFrame { bytes, limits }
            })
            .collect()
    }

    /// `model` with each byte string and text the build that compiles the
    /// tree bounds (docs/adr/0222) bounded at `value` at generation instead,
    /// as `--limit` resolves a named bound (docs/adr/0077 §8).
    fn bounded_at_generation(
        model: &forge::model::CodecModel,
        value: u32,
    ) -> forge::model::CodecModel {
        let mut resolved = model.clone();
        for field in &mut resolved.fields {
            if field.bound_at_build().is_some() {
                field.max_size_at_build = false;
                field.max_size = Some(value);
            }
        }
        resolved
    }

    /// One size answers how long a codec's frame is (`forge::codec_size`), and
    /// the constant a generated codec states of it is that size: for every
    /// codec document of the fixtures that generates, the Rust tree states
    /// `MAX_ENCODED_BYTES` exactly where the codec has a largest frame a
    /// target's size type holds, and states that number. A codec some of whose
    /// fields the build that compiles the tree bounds (docs/adr/0222, D4)
    /// states the sum of its bytes and those limits' constants, and at each
    /// value of them the sum is the largest frame of the codec bounded at that
    /// value at generation. A constant below it sizes a buffer that refuses a
    /// frame the encode writes; one where there is no largest frame is a number
    /// no document states. Turns red where the generator sizes a codec by a
    /// count of its own, counts a codec it holds for nothing, or counts a limit
    /// the build fixes otherwise than a bound of the same value.
    #[test]
    fn every_fixture_codec_states_the_largest_frame_its_one_size_answers() {
        let base_dir = &Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources");
        let mut documents: Vec<PathBuf> = std::fs::read_dir(base_dir)
            .expect("the fixtures' directory")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
            .collect();
        documents.sort();
        // The codecs that state their largest frame, those of them that hold
        // another codec, those that state it as a sum of the build's limits,
        // and the codecs that have none to state.
        let (mut stated, mut holding, mut at_build, mut silent) = (0usize, 0usize, 0usize, 0usize);
        for path in &documents {
            let content = std::fs::read_to_string(path).expect("read the fixture");
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a fixture's name is UTF-8");
            let label = DocumentLabel {
                identifier: name.trim_end_matches(".scxml"),
                diagnostic_label: name,
            };
            let Ok(Some(parsed)) = forge::parser::parse_forge_with_imports(&content, label) else {
                continue;
            };
            let forge::model::ForgeDocument::Codec(model) = &parsed.document else {
                continue;
            };
            if model.encoding != forge::model::CodecEncoding::Positional {
                continue;
            }
            // A fixture of a refusal generates nothing to compare.
            let Ok(out) = compile_forge_with_imports(
                &content,
                label,
                generator::Language::Rust,
                base_dir,
                &ForgeCompileOptions::default(),
            ) else {
                continue;
            };
            let largest = forge::codec_size::largest_encoded_bytes(&sized_codec(
                model,
                &parsed.imports,
                base_dir,
                &mut HashSet::new(),
            ));
            let text: String = out.files.iter().map(|(_, text)| text.as_str()).collect();
            let constants = stated_largest_frames(&text);
            match largest {
                Ok(bytes) if forge::model::frame_bytes_fit_every_target(bytes) => {
                    assert!(
                        !constants.is_empty()
                            && constants
                                .iter()
                                .all(|constant| constant.limits.is_empty()
                                    && constant.bytes == bytes),
                        "{name}: the codec's largest frame is {bytes} bytes, and its Rust tree \
                         states {constants:?}"
                    );
                    stated += 1;
                    if parsed
                        .imports
                        .iter()
                        .any(|import| import.kind == forge::model::ForgeKind::Codec)
                    {
                        holding += 1;
                    }
                }
                // docs/adr/0222, D4: no number states the frame at generation,
                // and the tree states it as the build does. A codec that
                // zero-fills to a payload's offset writes no such sum, and
                // states none.
                Err(forge::codec_size::Unbounded::AtBuild { .. })
                    if !model.has_dma_aligned_fields() =>
                {
                    let named: std::collections::BTreeSet<String> = model
                        .fields
                        .iter()
                        .filter_map(|field| field.bound_at_build())
                        .map(|limit| limit.constant())
                        .collect();
                    assert!(
                        !constants.is_empty()
                            && constants.iter().all(|constant| {
                                constant
                                    .limits
                                    .keys()
                                    .cloned()
                                    .collect::<std::collections::BTreeSet<_>>()
                                    == named
                            }),
                        "{name}: the codec's frame is fixed by the build's {named:?}, and its \
                         Rust tree states {constants:?}"
                    );
                    for value in [1u32, 300] {
                        let bytes = forge::codec_size::largest_encoded_bytes(&sized_codec(
                            &bounded_at_generation(model, value),
                            &parsed.imports,
                            base_dir,
                            &mut HashSet::new(),
                        ))
                        .unwrap_or_else(|unbounded| {
                            panic!("{name} bounded at {value} has no largest frame: {unbounded}")
                        });
                        for constant in &constants {
                            assert_eq!(
                                constant.at(u64::from(value)),
                                bytes,
                                "{name}: {constant:?} at {value} is not the largest frame of the \
                                 codec bounded there"
                            );
                        }
                    }
                    at_build += 1;
                }
                refused => {
                    assert!(
                        constants.is_empty(),
                        "{name}: the codec has no largest frame a target states ({refused:?}), \
                         and its Rust tree states {constants:?}"
                    );
                    silent += 1;
                }
            }
        }
        // So that a walk that compared nothing fails.
        assert!(
            stated >= 80 && holding >= 20 && at_build >= 1 && silent >= 10,
            "{stated} codecs state their largest frame, {holding} of them holding another, \
             {at_build} state it as a sum of the build's limits, and {silent} state none"
        );
    }

    /// A codec's largest frame is a term of the limits its bounds name
    /// (docs/adr/0118, D2): for every codec document of the fixtures, the
    /// term's value at the build's limits is `largest_encoded_bytes`, and the
    /// term is refused where that is, by the same reason; and its value where
    /// each limit it names is moved is the largest frame the build computes of
    /// the document read again under that setting. Turns red where a size
    /// counts a bound at its number and not at the limit it names, or where an
    /// operation of the term is not the arithmetic the size does.
    #[test]
    fn every_fixture_codec_is_sized_by_a_term_of_its_limits() {
        use forge::term::Atom;

        let base_dir = &Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources");
        let mut documents: Vec<PathBuf> = std::fs::read_dir(base_dir)
            .expect("the fixtures' directory")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
            .collect();
        documents.sort();
        // The codec of a document, its imports read under this thread's limits.
        let read = |content: &str, name: &str| {
            let label = DocumentLabel {
                identifier: name.trim_end_matches(".scxml"),
                diagnostic_label: name,
            };
            let Ok(Some(parsed)) = forge::parser::parse_forge_with_imports(content, label) else {
                return None;
            };
            let forge::model::ForgeDocument::Codec(model) = &parsed.document else {
                return None;
            };
            Some(sized_codec(
                model,
                &parsed.imports,
                base_dir,
                &mut HashSet::new(),
            ))
        };
        // The codecs whose term and size were compared, those of them that have
        // a size, and those whose term names a limit, compared again moved.
        let (mut compared, mut sized, mut moved) = (0usize, 0usize, 0usize);
        for path in &documents {
            let content = std::fs::read_to_string(path).expect("read the fixture");
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a fixture's name is UTF-8");
            let (term, bytes) = {
                let _as_written = crate::limits::scope(&crate::limits::Limits::none());
                let Some(codec) = read(&content, name) else {
                    continue;
                };
                (
                    forge::codec_size::largest_encoded_term(&codec),
                    forge::codec_size::largest_encoded_bytes(&codec),
                )
            };
            compared += 1;
            let term = match (term, bytes) {
                (Ok(term), Ok(bytes)) => {
                    assert_eq!(
                        forge::codec_size::frame_bytes(&term),
                        bytes,
                        "{name}: the term {term} is not the codec's largest frame"
                    );
                    term
                }
                (Err(refused), Err(unbounded)) => {
                    assert_eq!(
                        refused, unbounded,
                        "{name}: the term and the size refuse apart"
                    );
                    continue;
                }
                (term, bytes) => panic!("{name}: the term is {term:?} and the size {bytes:?}"),
            };
            sized += 1;
            let limits: std::collections::BTreeMap<&str, u64> = term
                .atoms()
                .into_iter()
                .filter_map(|atom| match atom {
                    Atom::Limit { name, value } => Some((name.as_str(), *value)),
                    _ => None,
                })
                .collect();
            if limits.is_empty() {
                continue;
            }
            // Each limit moved past a CBOR head's step, a fold of a content
            // line and the largest a one-byte length carries.
            let mut given = crate::limits::Limits::none();
            let mut at = std::collections::BTreeMap::new();
            for (limit, value) in &limits {
                let to = u32::try_from(*value)
                    .unwrap_or(u32::MAX)
                    .saturating_mul(3)
                    .saturating_add(301);
                given = given.with(limit, to).expect("a limit");
                at.insert(limit.to_string(), u128::from(to));
            }
            let at_moved = term
                .value(&|atom| match atom {
                    Atom::Limit { name, .. } => at.get(name).copied(),
                    _ => atom.at_build(),
                })
                .map_or(u64::MAX, |bytes| u64::try_from(bytes).unwrap_or(u64::MAX));
            let _moved = crate::limits::scope(&given);
            let codec = read(&content, name)
                .unwrap_or_else(|| panic!("{name} does not read with its limits at {at:?}"));
            assert_eq!(
                Ok(at_moved),
                forge::codec_size::largest_encoded_bytes(&codec),
                "{name}: the term {term} at {at:?} is not the largest frame built there"
            );
            moved += 1;
        }
        // So that a walk that compared nothing fails.
        assert!(
            compared >= 100 && sized >= 80 && moved >= 1,
            "{compared} codecs compared, {sized} of them sized and {moved} of those moved"
        );
    }

    /// A codec held under an import is sized by the same deployment as the
    /// import (docs/adr/0077 §7): the frame a node writes counts a byte string
    /// two codecs below the import at the capacity the deployment gives it, in
    /// a tree that holds capacities, and at its bound in one that serves every
    /// deployment. The frame of the language is the bound's in both. Turns red
    /// where only the import's own fields, or only the codecs it holds itself,
    /// take their capacities.
    #[test]
    fn the_largest_frame_of_a_codec_under_an_import_counts_the_deployments_capacity() {
        use tempfile::TempDir;

        const LEAF: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="sized_leaf">
  <datamodel>
    <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="32"/>
  </datamodel>
</scxml>"##;
        const INNER: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="sized_inner">
  <sce:import src="sized_leaf.scxml" kind="codec" as="sized_leaf"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="body" type="sized_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"##;
        const MIDDLE: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="sized_middle">
  <sce:import src="sized_inner.scxml" kind="codec" as="sized_inner"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
    <sce:embed id="body" type="sized_inner" sce:byte="2"/>
  </datamodel>
</scxml>"##;
        const OUTER: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="sized_outer">
  <sce:import src="sized_middle.scxml" kind="codec" as="sized_middle"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="body" type="sized_middle" sce:byte="1"/>
  </datamodel>
</scxml>"##;

        let tmp = TempDir::new().expect("tempdir");
        std::fs::write(tmp.path().join("sized_leaf.scxml"), LEAF).unwrap();
        std::fs::write(tmp.path().join("sized_inner.scxml"), INNER).unwrap();
        std::fs::write(tmp.path().join("sized_middle.scxml"), MIDDLE).unwrap();
        let label = DocumentLabel {
            identifier: "sized_outer",
            diagnostic_label: "sized_outer.scxml",
        };
        let parsed = match forge::parser::parse_forge_with_imports(OUTER, label) {
            Ok(Some(parsed)) => parsed,
            Ok(None) => panic!("the outer codec is no forge document"),
            Err(located) => panic!("the outer codec does not parse: {:?}", located.error),
        };
        let forge::model::ForgeDocument::Codec(outer) = &parsed.document else {
            panic!("the outer document is a codec");
        };
        let options = ForgeCompileOptions {
            codec_capacities: [(
                "sized_leaf".to_string(),
                [("payload".to_string(), 8)].into(),
            )]
            .into(),
            ..ForgeCompileOptions::default()
        };
        // The frames of `sized_middle` as the outer codec's generation reads
        // them, and the outer codec's own, in a tree of `language`.
        let sized = |language: generator::Language| {
            let mut imports =
                match forge::generator::resolve_imports(&parsed.imports, &language, &options) {
                    Ok(imports) => imports,
                    Err(refused) => panic!("the outer codec's import has no identity: {refused:?}"),
                };
            if let Err(located) = validate_and_enrich_imports(
                &mut imports,
                &parsed.imports,
                tmp.path(),
                &language,
                &options,
                "sized_outer.scxml",
            ) {
                panic!("the outer codec's import is refused: {:?}", located.error);
            }
            let middle = imports
                .iter()
                .find(|import| import.alias == "sized_middle")
                .expect("the import the outer codec makes");
            (
                middle.codec_largest_encoded_bytes.clone(),
                middle.codec_largest_written_bytes.clone(),
                middle.codec_largest_received_bytes.clone(),
                forge::generator::codec_largest_written_bytes(outer, &imports),
            )
        };
        // The middle codec: tag (1), seq (a VLE of 16 bits: 3 written, as
        // many as 9 read), the inner codec's tag (1), and the leaf's len (1)
        // and payload, 32 by the protocol and 8 on the node. The outer codec
        // adds its tag.
        assert_eq!(
            sized(generator::Language::C11),
            (Some(Ok(38)), Some(Ok(14)), Some(Ok(20)), Ok(15))
        );
        assert_eq!(
            sized(generator::Language::Rust),
            (Some(Ok(38)), Some(Ok(38)), Some(Ok(44)), Ok(39))
        );
    }

    /// Smoke check that the prereq runtime header
    /// `backends/c/runtime/include/sce/sample.h` is well-formed C11. Drives
    /// gcc under `-std=c11 -Wall -Wextra -Werror` against a tiny
    /// translation unit that `#include`s the header and exercises the
    /// `_Static_assert` invariants + macro expansions. The clang-axis
    /// Typestate verification (`-Wconsumed -Wthread-safety`
    /// rejecting use-after-take + double-take + callback-leak) is
    /// covered by the dedicated Clang typestate tests above. This smoke test is
    /// the runtime-header-side prereq's silent-broken-hook guard:
    /// without it, a typo in the macro family or the `_Static_assert`
    /// list would land unobserved until ε's clang test catches it
    /// sessions later.
    #[test]
    fn sce_c_runtime_sample_h_compiles_under_gcc_c11() {
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let include_dir = crate_dir.join("../backends/c/runtime/include");
        assert!(
            include_dir.join("sce/sample.h").exists(),
            "expected backends/c/runtime/include/sce/sample.h to exist; \
             searched at {}",
            include_dir.display(),
        );

        let tmp =
            std::env::temp_dir().join(format!("sce-build-sample-h-smoke-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create tmp dir");

        // The opaque forward-declared structs (`sce_keyexpr_t` /
        // `sce_timestamp_t`) need a complete definition before we can
        // store *pointers* to them in `sce_sample_t` — pointer-to-
        // incomplete is fine for storage, but inspection (e.g. taking
        // the address of an instance) requires a body. Provide trivial
        // bodies in the driver TU so the header's borrow shape is
        // exercised end-to-end.
        let driver_path = tmp.join("driver.c");
        std::fs::write(
            &driver_path,
            r#"#include <sce/sample.h>

struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };

/* Drive the macro family + struct definition + function declarations.
 * No call to sce_sample_take / sce_sample_payload — they are extern
 * decls; this TU compiles to .o without a link. */
static const sce_sub_callback_t cb = (sce_sub_callback_t)0;

int main(void) {
    sce_sample_t s = (sce_sample_t){ 0 };
    /* Touch every field so a typo in sample.h's struct lowering would
     * surface as a missing-member error. */
    (void)s.key_expr;
    (void)s.payload;
    (void)s.payload_len;
    (void)s.timestamp;
    (void)s._slot.state;
    (void)s._slot.idx;
    (void)cb;
    /* SCE_OWNERSHIP_ATTRS_AVAILABLE evaluates to a literal 0 or 1 at
     * preprocess time on every supported toolchain; assert it's
     * one of those two so a malformed detection block surfaces. */
    _Static_assert(SCE_OWNERSHIP_ATTRS_AVAILABLE == 0
                   || SCE_OWNERSHIP_ATTRS_AVAILABLE == 1,
                   "SCE_OWNERSHIP_ATTRS_AVAILABLE must be 0 or 1");
    return 0;
}
"#,
        )
        .expect("write driver.c");

        let exec_path = tmp.join("driver");
        let mut cmd = std::process::Command::new("gcc");
        cmd.arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            .arg("-Werror")
            // `__has_attribute(consumable)` is false on host gcc; the
            // header's `#warning` (Clang-detected + attributes
            // unavailable) only fires under Clang, so gcc compiles
            // cleanly. The empty-macro path is the silently-inert
            // typestate surface the spec calls out in §synth-5-E.
            .arg("-I")
            .arg(&include_dir)
            .arg(&driver_path)
            .arg("-o")
            .arg(&exec_path);
        let status = cmd
            .output()
            .expect("gcc must be on PATH for the build environment");

        if !status.status.success() {
            let _ = std::fs::remove_dir_all(&tmp);
            panic!(
                "sce/sample.h must compile cleanly under gcc -std=c11 \
                 -Wall -Wextra -Werror.\nstdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr),
            );
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E:
    /// the runtime ownership boundary is compiled AND RUN under
    /// gcc, so the assertions are about behaviour rather than about
    /// text appearing in a header.
    ///
    /// Each case is a self-contained driver whose exit status encodes
    /// which assertion failed; the driver defines the ownership seam
    /// (`_sce_ownership_trap`) to count reports and return, which is
    /// what makes the trap paths observable at all, and is a definition
    /// the header allows: the seam may return. The cases pin the three
    /// facts that would otherwise be silently wrong: the default layer selection,
    /// that debug-poison actually writes the poison byte, and that defensive
    /// actually does not.
    #[test]
    fn sample_h_ownership_boundary_behaves_under_gcc() {
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let include_dir = crate_dir.join("../backends/c/runtime/include");

        // The driver is the deployment: it defines the seam the header
        // declares (docs/adr/0110, D2), as a host or a target does.
        let prologue = r#"#include <sce/sample.h>
static int sce_trap_hits = 0;
void _sce_ownership_trap(const char *what) {
    (void)what;
    sce_trap_hits++;
}
struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };

static inline sce_sample_t borrow_over(uint8_t *buf, size_t len, sce_slot_state_t st) {
    sce_sample_t s = (sce_sample_t){ 0 };
    s.payload = buf;
    s.payload_len = len;
    s._slot.state = st;
    s._slot.idx = 0;
    return s;
}
"#;

        // (case, extra gcc flags, body). Exit 0 = every assertion in
        // the body held.
        let cases: &[(&str, &[&str], &str)] = &[
            (
                // Host gcc has no `consumable` family, so the typestate layer is
                // inert and 3.5 must pick up the slack. This is the
                // case the spec's compiler-keyed default gets wrong
                // on a Clang build with the attributes missing.
                "defaults-where-typestate-is-inert",
                &[],
                r#"int main(void) {
    _Static_assert(SCE_OWNERSHIP_ATTRS_AVAILABLE == 0, "host gcc has no consumable family");
    _Static_assert(SCE_DEBUG_OWNERSHIP == 0, "debug-poison must never default on");
    _Static_assert(SCE_DEFENSIVE_OWNERSHIP == 1, "defensive must default on where typestate is inert");
    _Static_assert(SCE_OWNERSHIP_CHECKED == 1, "the boundary must be instrumented");
    return sce_trap_hits;
}
"#,
            ),
            (
                "debug-poison-fills-the-payload",
                &["-DSCE_DEBUG_OWNERSHIP=1"],
                r#"int main(void) {
    /* Pin the spec's value, not the macro's own definition. Comparing
       the buffer against SCE_OWNERSHIP_POISON_BYTE alone would let a
       changed macro rewrite both sides of the check and stay green. */
    _Static_assert(SCE_OWNERSHIP_POISON_BYTE == 0xDE, "§synth-5-E fixes the poison byte at 0xDE");
    uint8_t buf[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_CPU_REF);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    /* a well-behaved borrow-only callback runs here */
    sce_ownership_callback_exit(&sc, &s);
    if (sce_trap_hits != 0) return 2;
    for (size_t i = 0; i < sizeof buf; ++i) {
        if (buf[i] != 0xDE) return 3;
    }
    return 0;
}
"#,
            ),
            (
                // The single behavioural difference between the two
                // layers. If this ever poisons, the defensive layer has silently
                // become a debug build in production.
                "defensive-leaves-the-payload-intact",
                &["-DSCE_DEFENSIVE_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_CPU_REF);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    sce_ownership_callback_exit(&sc, &s);
    if (sce_trap_hits != 0) return 2;
    for (size_t i = 0; i < sizeof buf; ++i) {
        if (buf[i] != (uint8_t)(i + 1)) return 3;
    }
    return 0;
}
"#,
            ),
            (
                // The RX path published a slot the peripheral still
                // owns — payload bytes would be whatever DMA has
                // written so far.
                "enter-traps-on-a-dma-owned-slot",
                &["-DSCE_DEBUG_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 0 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_DMA_BUSY_RX);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    (void)sc;
    if (sce_trap_hits != 1) return 2;
    return 0;
}
"#,
            ),
            (
                // A callback that casts the `const` away and reshapes
                // the borrow would otherwise redirect the poison fill
                // at memory it does not own.
                "exit-traps-on-a-mutated-borrow-and-skips-the-fill",
                &["-DSCE_DEBUG_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_CPU_REF);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    s.payload_len = 4;  /* the tamper a hostile or buggy callback does */
    sce_ownership_callback_exit(&sc, &s);
    if (sce_trap_hits != 1) return 2;
    /* the fill must not have run against the reshaped borrow */
    if (buf[0] == 0xDE) return 3;
    return 0;
}
"#,
            ),
            (
                // Turning both off must remove the instrumentation
                // rather than leave a zero-cost-looking call behind.
                "both-layers-off-elides-the-boundary",
                &["-DSCE_DEFENSIVE_OWNERSHIP=0"],
                r#"int main(void) {
    _Static_assert(SCE_OWNERSHIP_CHECKED == 0, "both layers off must elide the boundary");
    return sce_trap_hits;
}
"#,
            ),
        ];

        for (case, flags, body) in cases {
            let tmp = std::env::temp_dir().join(format!(
                "sce-build-boundary-{}-{}",
                std::process::id(),
                case,
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).expect("create tmp dir");
            let driver = tmp.join("driver.c");
            std::fs::write(&driver, format!("{}{}", prologue, body)).expect("write driver.c");
            let exe = tmp.join("driver");

            let mut cmd = std::process::Command::new("gcc");
            cmd.arg("-std=c11")
                .arg("-Wall")
                .arg("-Wextra")
                .arg("-Werror");
            for f in *flags {
                cmd.arg(f);
            }
            let build = cmd
                .arg("-I")
                .arg(&include_dir)
                .arg(&driver)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("gcc must be on PATH");

            if !build.status.success() {
                let stderr = String::from_utf8_lossy(&build.stderr).into_owned();
                let _ = std::fs::remove_dir_all(&tmp);
                panic!("boundary case `{case}` failed to compile:\n{stderr}");
            }

            let run = std::process::Command::new(&exe)
                .output()
                .expect("run the compiled driver");
            let code = run.status.code().unwrap_or(-1);
            let _ = std::fs::remove_dir_all(&tmp);
            assert_eq!(
                code, 0,
                "boundary case `{case}` compiled but failed at runtime with exit {code}; \
                 the body's return values name which assertion broke",
            );
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E, with
    /// docs/adr/0110 D2: the host's definition of the ownership seam
    /// (`backends/c/runtime/posix/ownership.c`) writes the violation to
    /// `stderr` and aborts, in a release build as in a debug one, so the
    /// defensive layer, which ships in release, cannot run every check and
    /// then say nothing.
    ///
    /// Nothing in the header chooses by `NDEBUG`: the release and debug
    /// arms below link the same seam and must behave alike. A violating
    /// driver must die by `SIGABRT` having written its one line, and a
    /// clean one must exit 0 having written nothing; the second half is
    /// what keeps "it died" from being satisfied by an unrelated crash.
    #[test]
    fn the_hosted_ownership_seam_reports_the_violation_and_aborts() {
        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let include_dir = crate_dir.join("../backends/c/runtime/include");
        let hosted_seam = crate_dir.join("../backends/c/runtime/posix/ownership.c");

        let prologue = r#"#include <sce/sample.h>
struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };

static inline sce_sample_t borrow_over(uint8_t *buf, size_t len, sce_slot_state_t st) {
    sce_sample_t s = (sce_sample_t){ 0 };
    s.payload = buf;
    s.payload_len = len;
    s._slot.state = st;
    s._slot.idx = 0;
    return s;
}
"#;
        // The line `posix/ownership.c` writes for the violation both
        // violating cases make: a borrow delivered in a state the CPU does
        // not own.
        const VIOLATION: &str =
            "sce ownership violation: sample delivered to a callback while the \
                                 slot is not CPU-visible\n";

        // (case, extra gcc flags, body, must_die)
        let cases: &[(&str, &[&str], &str, bool)] = &[
            (
                // The case an `assert` default lost: release build,
                // defensive layer on, borrow arrives in a state the CPU
                // does not own.
                "release-violation-reports-and-aborts",
                &["-DNDEBUG", "-DSCE_DEFENSIVE_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 0 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_DMA_BUSY_RX);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    (void)sc;
    return 0;  /* must not be reached */
}
"#,
                true,
            ),
            (
                // The same seam without `NDEBUG`: there is no second
                // program for a debug build.
                "debug-violation-reports-and-aborts",
                &["-DSCE_DEFENSIVE_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 0 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_DMA_ARMED_TX);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    (void)sc;
    return 0;  /* must not be reached */
}
"#,
                true,
            ),
            (
                // Same build, well-behaved borrow: the seam must not be
                // reached, or the violating cases would prove nothing.
                "release-clean-borrow-exits-zero",
                &["-DNDEBUG", "-DSCE_DEFENSIVE_OWNERSHIP=1"],
                r#"int main(void) {
    uint8_t buf[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_CPU_REF);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    sce_ownership_callback_exit(&sc, &s);
    return 0;
}
"#,
                false,
            ),
        ];

        for (case, flags, body, must_die) in cases {
            let tmp = std::env::temp_dir().join(format!(
                "sce-build-trap-{}-{}",
                std::process::id(),
                case
            ));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).expect("create tmp dir");
            let driver = tmp.join("driver.c");
            std::fs::write(&driver, format!("{}{}", prologue, body)).expect("write driver.c");
            let exe = tmp.join("driver");

            let mut cmd = std::process::Command::new("gcc");
            cmd.arg("-std=c11")
                .arg("-Wall")
                .arg("-Wextra")
                .arg("-Werror");
            for f in *flags {
                cmd.arg(f);
            }
            let build = cmd
                .arg("-I")
                .arg(&include_dir)
                .arg(&driver)
                .arg(&hosted_seam)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("gcc must be on PATH");
            if !build.status.success() {
                let stderr = String::from_utf8_lossy(&build.stderr).into_owned();
                let _ = std::fs::remove_dir_all(&tmp);
                panic!("trap case `{case}` failed to build:\n{stderr}");
            }

            let run = std::process::Command::new(&exe)
                .output()
                .expect("run the compiled driver");
            let _ = std::fs::remove_dir_all(&tmp);
            let stderr = String::from_utf8_lossy(&run.stderr).into_owned();

            if *must_die {
                assert!(
                    !run.status.success(),
                    "trap case `{case}` exited cleanly: the ownership violation was \
                     detected and then discarded, which is the silently-inert hook the \
                     defensive layer exists to avoid.",
                );
                assert_eq!(
                    stderr, VIOLATION,
                    "trap case `{case}`: the hosted seam must write the violation, and \
                     nothing else, before it stops the program",
                );
                #[cfg(unix)]
                {
                    use std::os::unix::process::ExitStatusExt;
                    assert_eq!(
                        run.status.signal(),
                        Some(6),
                        "trap case `{case}` must end by `abort` (SIGABRT), not by some \
                         other way out: {:?}",
                        run.status,
                    );
                }
            } else {
                assert_eq!(
                    run.status.code(),
                    Some(0),
                    "trap case `{case}` did not exit cleanly ({:?}); a well-formed borrow \
                     must pass the boundary untouched, or the violating cases prove \
                     nothing.\nstderr:\n{stderr}",
                    run.status,
                );
                assert!(
                    stderr.is_empty(),
                    "trap case `{case}` reached the seam on a well-formed borrow:\n{stderr}",
                );
            }
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E, with
    /// docs/adr/0110 D1 and D2: on a freestanding target the ownership
    /// boundary references the seam and nothing of a hosted library, so a
    /// deployment that defines the seam links with no C library at all,
    /// and one that does not is told which symbol it owes.
    ///
    /// The header's trap used to default to `abort()` under `NDEBUG` and
    /// to `assert` without it, which left `abort` or the C library's
    /// assertion handler in every freestanding object that checked a
    /// borrow. Every arm links `-ffreestanding -nostdlib`. The two arms
    /// that define the seam as a target fault handler, one with `NDEBUG`
    /// and one without, must link clean, which a reference to anything
    /// hosted would not let them. The arm that defines nothing must fail
    /// on `_sce_ownership_trap` and name nothing hosted: `-nostdlib`
    /// removes plenty of symbols, so "the link failed" on its own says
    /// nothing, and the clean arms are what attribute the failure to the
    /// seam.
    #[test]
    fn sample_h_on_a_freestanding_target_needs_only_the_ownership_seam() {
        let Some(cc) = crate::toolchain::require_or_skip(
            "gcc",
            "link the ownership boundary for a freestanding target and check \
             that it references the ownership seam and nothing hosted",
        ) else {
            return;
        };

        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let include_dir = crate_dir.join("../backends/c/runtime/include");

        // `_start` stands in for the reset vector: `-nostdlib` drops the
        // C runtime's entry point, and leaving it undefined would put an
        // unrelated diagnostic in the arm that must fail.
        let source = r#"#include <sce/sample.h>
#ifdef SCE_TEST_FAULT_HANDLER
void _sce_ownership_trap(const char *what) {
    (void)what;
    for (;;) { }
}
#endif
struct sce_keyexpr_t { int dummy; };
struct sce_timestamp_t { uint64_t lo, hi; };

static inline sce_sample_t borrow_over(uint8_t *buf, size_t len, sce_slot_state_t st) {
    sce_sample_t s = (sce_sample_t){ 0 };
    s.payload = buf;
    s.payload_len = len;
    s._slot.state = st;
    s._slot.idx = 0;
    return s;
}

void _start(void) {
    static uint8_t buf[8];
    /* a borrow the CPU does not own: the boundary must report it */
    sce_sample_t s = borrow_over(buf, sizeof buf, SCE_SLOT_DMA_BUSY_RX);
    sce_ownership_scope_t sc = sce_ownership_callback_enter(&s);
    (void)sc;
    for (;;) { }
}
"#;

        let tmp =
            std::env::temp_dir().join(format!("sce-build-freestanding-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create tmp dir");
        let driver = tmp.join("driver.c");
        std::fs::write(&driver, source).expect("write driver.c");

        let build = |name: &str, extra: &[&str]| {
            let mut cmd = std::process::Command::new(&cc);
            cmd.arg("-std=c11")
                .arg("-O2")
                .arg("-DSCE_DEFENSIVE_OWNERSHIP=1")
                .arg("-ffreestanding")
                .arg("-nostdlib");
            for f in extra {
                cmd.arg(f);
            }
            cmd.arg("-I")
                .arg(&include_dir)
                .arg(&driver)
                .arg("-o")
                .arg(tmp.join(name))
                .output()
                .expect("gcc must be runnable for the build environment")
        };

        let release = build("release", &["-DNDEBUG", "-DSCE_TEST_FAULT_HANDLER"]);
        let debug = build("debug", &["-DSCE_TEST_FAULT_HANDLER"]);
        let undefined = build("undefined", &["-DNDEBUG"]);
        let _ = std::fs::remove_dir_all(&tmp);

        for (arm, out) in [("release", &release), ("debug", &debug)] {
            assert!(
                out.status.success(),
                "the {arm} arm must link: it defines the ownership seam as a target \
                 fault handler, and nothing else in this source needs a C library. It \
                 failed, so the boundary references something hosted.\nstderr:\n{}",
                String::from_utf8_lossy(&out.stderr),
            );
        }
        let undefined_stderr = String::from_utf8_lossy(&undefined.stderr).into_owned();
        assert!(
            !undefined.status.success(),
            "the arm that defines no ownership seam linked on a freestanding target, \
             so the boundary reports a violation to nothing",
        );
        assert!(
            undefined_stderr.contains("_sce_ownership_trap"),
            "the arm without the seam failed to link, but not over \
             `_sce_ownership_trap`, so this test is measuring the wrong thing.\
             \nstderr:\n{undefined_stderr}",
        );
        for hosted in ["abort", "assert", "memset"] {
            assert!(
                !undefined_stderr.contains(hosted),
                "the arm without the seam names `{hosted}`: the boundary reaches the \
                 hosted library.\nstderr:\n{undefined_stderr}",
            );
        }
    }

    /// SCE Protocol-Synthesis RFC §synth-5-E: the
    /// analyzer annotations carried by
    /// `backends/c/runtime/include/sce/sample.h` must be exactly what
    /// `forge::ownership_contract` renders — checked in both
    /// directions.
    ///
    /// Forward: every contract's rendered lines appear in the header.
    /// Reverse: every `/*lint` and `/* coverity` line in the header
    /// came from a contract. The reverse direction is the load-bearing
    /// one — a hand-added annotation is precisely how the spec's
    /// `-function(sce_sample_take, sce_sample_payload)` defect would
    /// re-enter, and a forward-only check would pass while it sat
    /// there telling analyzers the borrow accessor consumes its
    /// argument.
    ///
    /// Placement is checked too: both syntaxes key on the declaration
    /// that follows the comment, so an annotation that drifts away
    /// from its declaration silently applies to the wrong function or
    /// to none.
    #[test]
    fn sample_h_analyzer_annotations_match_the_ownership_contract() {
        use crate::forge::ownership_contract::RUNTIME_CONTRACTS;

        let crate_dir = std::path::Path::new(crate::PACKAGE_DIR);
        let header_path = crate_dir.join("../backends/c/runtime/include/sce/sample.h");
        let header = std::fs::read_to_string(&header_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", header_path.display()));
        let lines: Vec<&str> = header.lines().map(str::trim).collect();

        // ── Forward: contract → header ──────────────────────────────
        for contract in RUNTIME_CONTRACTS.iter() {
            for rendered in contract.rendered_lines() {
                let at = lines
                    .iter()
                    .position(|l| *l == rendered)
                    .unwrap_or_else(|| {
                        panic!(
                            "sce/sample.h is missing the analyzer annotation the \
                         ownership contract renders for `{}`:\n  {rendered}\n\
                         Edit sce-build/src/forge/ownership_contract.rs and \
                         mirror the rendered line here.",
                            contract.name
                        )
                    });

                // The annotated declaration must follow within the
                // comment block that introduces it. Ten lines covers
                // the attribute-macro prefix (`SCE_WARN_UNUSED`,
                // `SCE_CALLABLE_WHEN`, `SCE_SET_TYPESTATE`) without
                // reaching the next declaration.
                let window = lines[at + 1..lines.len().min(at + 11)].join("\n");
                assert!(
                    window.contains(contract.name),
                    "analyzer annotation for `{}` is not immediately above its \
                     declaration; both PC-lint and Coverity key on the \
                     following declaration.\nannotation: {rendered}\n\
                     following lines:\n{window}",
                    contract.name
                );
            }
        }

        // ── Reverse: header → contract ──────────────────────────────
        let sanctioned: Vec<String> = RUNTIME_CONTRACTS
            .iter()
            .flat_map(|c| c.rendered_lines())
            .collect();
        for (idx, line) in lines.iter().enumerate() {
            let is_annotation = line.starts_with("/*lint") || line.starts_with("/* coverity[");
            if !is_annotation {
                continue;
            }
            assert!(
                sanctioned.iter().any(|s| s == line),
                "sce/sample.h line {} carries an analyzer annotation that no \
                 ownership contract renders:\n  {line}\nAnnotations must be \
                 declared in sce-build/src/forge/ownership_contract.rs so the \
                 PC-lint (1-based) and Coverity (0-based) forms cannot \
                 disagree.",
                idx + 1,
            );
        }
    }

    #[test]
    fn link_with_sufficient_pool_slots_passes_cross_resolution() {
        use tempfile::TempDir;

        let tmp = TempDir::new().expect("tempdir");
        // framer worst-case = 32 bytes, both pools >= 32 bytes — the
        // boundary case (slot_size == framer_max_bytes) must pass.
        let (link_path, link_label) = write_link_pool_fixture_files(tmp.path(), 32, 32, 64);
        let content = std::fs::read_to_string(&link_path).unwrap();
        let label = DocumentLabel {
            identifier: "udp_scout",
            diagnostic_label: link_label,
        };
        let out = compile_forge_with_imports(
            &content,
            label,
            generator::Language::Rust,
            tmp.path(),
            &ForgeCompileOptions::default(),
        )
        .expect("sufficient pools must pass cross-resolution and emit");
        // udp_scout.rs is the link's own emit; the codec/pool imports
        // each emit as siblings via cross-file generation.
        let names: Vec<&str> = out.files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(
            names.iter().any(|n| n.contains("udp_scout")),
            "link emit missing from cross-file output: {names:?}",
        );
    }

    /// SCE_MESH.md §16.5: the partition that hosts a distributed
    /// `<parallel>`'s root holds the completion tracker, and the tracker
    /// raises `done.state.<parallel>`. The fixture's regions hold no
    /// `<final>`, so the parser leaves that event out; the generated header
    /// then named `Event::Done_state_root` without declaring it, which
    /// GCC 15 rejects. The enumerator the tracker raises must be declared.
    #[test]
    fn a_root_partition_declares_the_done_state_event_its_tracker_raises() {
        let crate_dir = Path::new(crate::PACKAGE_DIR);
        let mesh_dir = crate_dir.join("../tests/mesh");
        let scxml = mesh_dir.join("brake_region_liveness.scxml");
        let scxml = scxml.to_str().expect("utf-8 fixture path");
        let mut model = parser::SCXMLParser::new()
            .parse_file(scxml)
            .expect("parse brake_region_liveness");
        analyzer::analyze(&mut model, scxml);
        assert!(
            !model.events.contains("done.state.root"),
            "the fixture must leave done.state.root to the partition, or this test proves nothing"
        );

        inject_partition_context_for(
            &mut model,
            &mesh_dir.join("deploy_zenoh_region_liveness.yaml"),
            Some("brake_left_part"),
            &DocumentReading::default(),
        )
        .expect("brake_left_part is a declared partition");
        assert_eq!(
            model.partition_parallel_roles.get("root"),
            Some(&model::PartitionRole::Root),
            "brake_left_part claims the root of <parallel id=\"root\">"
        );

        let template_dir = crate_dir.join("../tools/codegen/templates");
        let out = generator::generate_cpp(&model, &template_dir, "brake_region_liveness", None)
            .expect("render brake_left_part");
        let body: String = out.files.into_iter().map(|(_, body)| body).collect();
        assert!(
            body.contains("Event::Done_state_root"),
            "the Root tracker must raise done.state.root"
        );
        let enum_start = body.find("enum class Event").expect("Event enum");
        let enum_body = &body[enum_start..enum_start + body[enum_start..].find("};").unwrap()];
        assert!(
            enum_body.contains("Done_state_root"),
            "Event must declare the enumerator the tracker raises; enum was:\n{enum_body}"
        );
    }

    /// docs/adr/0100 §1.2: an import a holder makes is named, from the
    /// document that imports the holder, from the directory of the holder's
    /// own `src`; a standard document keeps its name.
    #[test]
    fn a_held_import_is_named_from_the_directory_of_its_holder() {
        assert_eq!(src_beside("by_enc.scxml", "unit.scxml"), "unit.scxml");
        assert_eq!(
            src_beside("arms/by_enc.scxml", "unit.scxml"),
            Path::new("arms").join("unit.scxml").to_string_lossy()
        );
        assert_eq!(
            src_beside("arms/by_enc.scxml", "../unit.scxml"),
            Path::new("arms").join("../unit.scxml").to_string_lossy()
        );
        assert_eq!(
            src_beside("sce:std/codec/by_enc.scxml", "unit.scxml"),
            "sce:std/codec/unit.scxml"
        );
        assert_eq!(
            src_beside("arms/by_enc.scxml", "sce:std/codec/unit.scxml"),
            "sce:std/codec/unit.scxml"
        );
    }

    /// docs/adr/0100 §1.2: a codec whose known arm holds the one arm its tag
    /// names generates from a directory given relative to where the generator
    /// runs, as `generate-conformance --manifest tests/forge/conformance/fixtures.json`
    /// gives it. The held import's `src` was the path already resolved from
    /// that directory, and resolving it again named the directory twice
    /// (`tests/forge/resources/tests/forge/resources/...`).
    #[test]
    fn a_known_arms_held_codec_is_found_from_a_relative_directory() {
        // A unit test runs from the directory of its package.
        let base_dir = Path::new("../../tests/forge/resources");
        let entry = base_dir.join("codec_variant_tag_except.scxml");
        assert!(
            entry.is_relative() && entry.is_file(),
            "{}",
            entry.display()
        );
        let content = std::fs::read_to_string(&entry).expect("read the fixture");
        let label = DocumentLabel {
            identifier: "codec_variant_tag_except",
            diagnostic_label: "codec_variant_tag_except.scxml",
        };
        let out = compile_forge_with_imports(
            &content,
            label,
            generator::Language::Rust,
            base_dir,
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("a relative directory must generate the codec: {e:?}"));
        assert!(
            out.files
                .iter()
                .any(|(name, _)| name.contains("codec_variant_tag_except")),
            "no file of the codec: {:?}",
            out.files.iter().map(|(n, _)| n).collect::<Vec<_>>()
        );
    }
}
