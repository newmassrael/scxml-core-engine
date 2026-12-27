// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// CLI-boundary error family.
//
// This error set sits alongside [`forge::error::ForgeError`] and
// [`mesh::error::MeshError`] as the third first-party diagnostic
// family: its variants map one-to-one to the `cli/*` codes on the
// wire vocabulary. Variants cover argument parsing, workspace
// layout discovery, and I/O at the CLI boundary — failure modes
// that the original implementation handled with ad-hoc
// `eprintln!` + `exit(1)` calls.
//
// Housing it in the library (rather than the `sce_codegen` binary)
// is what lets every downstream embedder — library tests, future
// IDE plugins, alternate binaries — emit these codes uniformly
// through the same `ToDiagnostics` pipeline. The binary continues
// to be the only process that routes these errors to stderr.

use crate::forge::diagnostic::{
    Diagnostic, DiagnosticCode, DiagnosticPayload, Fix, SingleDiagnostic, Stage, ToDiagnostics,
};

/// CLI-driver errors that do not originate in a compiler pipeline.
///
/// Every subcommand dispatches through [`ToDiagnostics`] so the
/// `--error-format=json` flag is honoured uniformly: the flag is not
/// a contract if half the failure modes still emit prose.
///
/// Almost every variant exits 20 so build systems that branch on
/// 0 / non-zero keep working while consumers use the structured
/// `code` field for finer routing. Dedicated codes would be
/// over-fitting — the user-visible distinctions (unknown language
/// vs missing file) aren't pipeline stages in the forge/mesh sense.
///
/// [`CliError::QueryNoMatch`] and [`CliError::GeneratedOutputChanged`]
/// are the exceptions, and they are exceptions about what happened rather
/// than about how loudly to complain: nothing failed there — a query
/// matched nothing, a check (`--check`, `--assert-unchanged`) found the
/// files on disk not as the run leaves them — so collapsing either into
/// the driver-failure status would erase the distinction a shell consumer
/// branches on. `SCE_ERROR_CONTRACT.md` §6 registers both statuses.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// A `--language` value no backend answers to.
    ///
    /// The menu comes from the route rather than from a sentence written
    /// here: this variant is raised by seven subcommands that do not all
    /// serve the same backends, and the one sentence that used to end it
    /// ("Use rust, cpp, kotlin, or go.") named a set that was stale for
    /// two of them and wrong for all seven.
    #[error("Unknown language: {lang}. `{}` takes {}.", .route.subcommand(), .route.menu())]
    UnknownLanguage {
        lang: String,
        route: crate::cli_language::LanguageRoute,
    },

    /// A backend that exists but that this route does not serve.
    ///
    /// Distinct from [`CliError::UnknownLanguage`] because the repair is
    /// different — the caller spelled a real backend and needs to know
    /// which route reaches it, not which names parse. `lang` holds the
    /// backend, so `actual` on the wire means one thing across both
    /// variants; the route and its reason ride the message.
    #[error("`{}` does not target {lang}. It takes {}{}",
        .route.subcommand(),
        .route.menu(),
        .route.exclusion_reason().map(|r| format!(" — {r}")).unwrap_or_default())]
    UnsupportedLanguage {
        lang: String,
        route: crate::cli_language::LanguageRoute,
    },

    /// A `--script-engine` value that names no script-engine language.
    ///
    /// The menu is [`crate::script_engine_language::SCRIPT_ENGINE_LANGUAGES`], the one
    /// list the manifest's `script_engine_language` field is drawn from.
    #[error(
        "--script-engine '{value}' is not a script engine language. Valid values: {}.",
        crate::script_engine_language::SCRIPT_ENGINE_LANGUAGES.join(", ")
    )]
    UnknownScriptEngine { value: String },

    /// A backend asked to emit for a script-engine language it cannot
    /// serve.
    ///
    /// Distinct from [`CliError::UnknownScriptEngine`] for the reason the
    /// language pair is distinct: the caller named a real engine, and the
    /// repair is which engines this backend reaches. `reason` is the
    /// backend's own account of why — a migration still in progress, or no
    /// source-emitting arm at all — and keys nothing.
    #[error(
        "backend '{lang}' cannot emit for --script-engine {engine}. It emits for {}{reason}",
        .supported.join(", ")
    )]
    UnsupportedScriptEngine {
        lang: String,
        engine: String,
        supported: Vec<String>,
        reason: String,
    },

    #[error("Cannot read {path}: {source}")]
    ReadInput {
        path: String,
        source: std::io::Error,
    },

    #[error("Cannot write {path}: {source}")]
    WriteOutput {
        path: String,
        source: std::io::Error,
    },

    #[error("Cannot create output directory {path}: {source}")]
    CreateOutputDir {
        path: String,
        source: std::io::Error,
    },

    #[error("{stage}: {detail}")]
    ScxmlGenerate { stage: &'static str, detail: String },

    #[error("No description field found in {path}")]
    MissingMetadataField { path: String },

    #[error("Not a directory: {path}")]
    NotADirectory { path: String },

    #[error("unknown --format {value}; expected {expected}")]
    InvalidFormatOption { value: String, expected: String },

    #[error("JSON serialization failed: {detail}")]
    JsonSerialization { detail: String },

    #[error("Cannot find project root. Run from project directory or set --registry/--resources.")]
    ProjectRootNotFound,

    #[error("--format-style file not found: {path}")]
    FormatStyleNotFound { path: String },

    /// The run would format C++ and no clang-format of the pinned major can
    /// serve: none found, only other majors found, or an override that names
    /// something else. `reason` is the formatter's own sentence, which names
    /// what it found and the three ways out.
    #[error("{reason}")]
    FormatterUnavailable { reason: String },

    /// clang-format could not format one emitted file. The file is not kept
    /// unformatted: that would ship bytes no other host produces.
    #[error("clang-format could not format {file}: {detail}")]
    FormatFailed { file: String, detail: String },

    /// `--suite-package` names what an emitted W3C conformance suite
    /// calls itself, and there are three ways to name it wrongly: the
    /// backend emits nothing that spells a suite, the name cannot be
    /// spelled in the target language, or the run is writing into this
    /// repository — where the committed build files already fix the
    /// name, so a rename would leave the emitted sources naming a
    /// package that does not exist.
    ///
    /// One variant rather than three because the repair is the same
    /// shape in all three — change or drop the flag — and `detail`
    /// carries which of the three it was. Splitting would put a
    /// pipeline-stage distinction on what is one option's validation.
    #[error("--suite-package: {detail}")]
    InvalidSuitePackage { detail: String },

    /// The binary was not built from the sources it is standing in.
    ///
    /// The message carries the rebuild command rather than a description
    /// of the mismatch, because the mismatch is never the interesting
    /// half: whoever sees this needs the one command that makes it go
    /// away, and every caller — CMake, gradle, a developer — repairs it
    /// the same way. See [`crate::generator_witness`] for why the check
    /// is a digest over bytes and not a comparison of timestamps.
    #[error(
        "this sce-codegen was built from different sources than {root} holds \
         (binary={embedded_hex}, tree={recomputed_hex}) — rebuild it with: \
         cargo build --bin sce-codegen --features cli -p sce-build"
    )]
    GeneratorSourceDrift {
        root: String,
        embedded_hex: String,
        recomputed_hex: String,
    },

    /// Freshness could not be established, on either side of the
    /// comparison. Deliberately not spelled as drift: nothing was
    /// measured, so there is no disagreement to report, and saying there
    /// is would send the reader to rebuild against a tree that was never
    /// the problem.
    ///
    /// `reason` carries which half was missing — the binary was built
    /// where the witness set was unreadable, or the tree in front of it
    /// does not hold one. One variant rather than two because the reader's
    /// next move is the same in both cases (get a full checkout on the
    /// side that lacks one) and `reason` already names which side.
    #[error(
        "cannot establish whether this sce-codegen matches {root}: {reason}. \
         Both halves need a full checkout — rebuild the binary with \
         `cargo build --bin sce-codegen --features cli -p sce-build`, or point \
         --root at the workspace it was built from"
    )]
    GeneratorSourceUnverifiable { root: String, reason: String },

    /// Spec §synth-6.2.6 generated-source drift: the embedded `source-hash`
    /// in a generated file no longer matches the value recomputed over the
    /// current source set. `actual_hex` is the embedded (out-of-date)
    /// value, `expected_hex` is the freshly-computed one. Repair is
    /// deterministic: rerun `sce-codegen` with the same inputs.
    #[error(
        "{path}: §6.2.6 source-hash mismatch (embedded={actual_hex}, recomputed={expected_hex}) — regenerate via sce-codegen"
    )]
    VerifySourceHashMismatch {
        path: String,
        expected_hex: String,
        actual_hex: String,
    },

    /// Spec §synth-6.2.6 source-set coverage: the `source-hash` about to be
    /// embedded in generated output does not describe the input that
    /// produced it.
    ///
    /// The set is folded from every `**/*.scxml` under `root`; when that
    /// walk resolves to nothing the fold still produces a well-formed
    /// sha256 (the empty-input digest), which no downstream drift check
    /// can tell apart from a real one. Refusing to emit is the only
    /// signal that survives — a wrong-but-plausible hash does not.
    ///
    /// Two ways to get here, distinguishable from `hashed`:
    /// - `hashed == 0` — the root resolved to nothing, so the header would
    ///   carry the empty-input digest. Always an error.
    /// - `hashed > 0` — the root was inferred from the input's own
    ///   location, yet the input is absent from the set the walk built.
    ///   A caller that named `--input-root` explicitly is not held to this:
    ///   it may be generating from a staged derivative of a tracked source
    ///   (the fixture regen scripts do exactly that), and the root it named
    ///   is an assertion rather than an inference to second-guess.
    #[error(
        "{input}: §6.2.6 source-hash would not describe it — {hashed} file(s) \
         collected from {root}; pass --input-root <DIR> containing the input"
    )]
    SourceHashInputUncovered {
        input: String,
        root: String,
        hashed: usize,
    },

    /// Spec §synth-6.2.6 source-set enumeration did not terminate within its
    /// descent ceiling.
    ///
    /// A directory symlink naming a sibling contributes under every name
    /// that reaches it, so nested levels of such links name a number of
    /// root-relative paths exponential in the depth. Those paths are all
    /// genuine inputs under the documented rule, which is why the walk
    /// refuses rather than hashing whichever prefix it reached: a digest
    /// over a subset is the same unauditable header the empty-set refusal
    /// above exists to prevent.
    ///
    /// Distinct from `ReadInput` on purpose. Both used to surface as
    /// `cli/read-input`, which routes a repair consumer at file permissions;
    /// the repair here is the input layout — re-point `--input-root` below
    /// the link farm, or remove the aliasing.
    ///
    /// `limit` is the ceiling, never how far the traversal got. The latter
    /// varies with directory iteration order, and a diagnostic that shifts
    /// between machines for one tree is not a diagnostic.
    #[error(
        "{root}: §6.2.6 source set exceeds {limit} directories — a directory \
         symlink reaching a sibling multiplies the paths under it; re-point \
         --input-root at a tree without the aliasing, or remove it"
    )]
    SourceHashWalkUnbounded { root: String, limit: usize },

    /// Spec §synth-6.2.6, decided on content: an `--assert-unchanged` run did
    /// all its generation without writing, and found `paths` on disk not as
    /// that generation would leave them — `missing` of them absent, `stale`
    /// of them present though the generation would have removed them, the
    /// rest holding other bytes.
    ///
    /// Every path is named rather than the first: the run already compared
    /// them all, and a caller repairing one at a time would rerun the whole
    /// generation per file to find the next.
    #[error(
        "§6.2.6: {count} generated file(s) are not as this generation leaves them \
         ({missing} absent, {stale} it would remove): {listed} — rerun it without \
         --assert-unchanged, or undo the hand edit this exposes",
        count = .paths.len(),
        listed = .paths.join(", ")
    )]
    GeneratedOutputChanged {
        paths: Vec<String>,
        missing: usize,
        stale: usize,
    },

    /// The command line did not parse.
    ///
    /// `detail` is the argument parser's own rendering, kept verbatim
    /// because it already names the offending token and prints the
    /// usage line — restating it here would be a second sentence about
    /// one fact, which is how the two halves drift apart.
    ///
    /// This variant is why the binary parses with `try_parse` rather
    /// than `parse`: the derive helper's failure path prints prose and
    /// exits 2 on its own, and 2 is the status
    /// `SCE_ERROR_CONTRACT.md` §6 assigns to `xml/*`. A machine caller
    /// that mistypes a flag was being told its *document* was
    /// malformed, with no record to read.
    #[error("{detail}")]
    Usage { detail: String },

    /// A query ran against a well-formed artifact and matched nothing.
    ///
    /// `searched` names what was looked in so the caller can tell an
    /// empty artifact from a wrong query; it stays out of
    /// `key_fragments` because it carries a caller-supplied path and
    /// the `id` must not move with it.
    #[error("{tool}: {query} matched nothing in {searched}")]
    QueryNoMatch {
        tool: &'static str,
        query: String,
        searched: String,
    },

    /// A file a requirement-closure subcommand reads — the manifest, its
    /// sidecar, an acceptance record — cannot be used.
    ///
    /// These subcommands used to print the loader's sentence and exit 1,
    /// the status `SCE_ERROR_CONTRACT.md` §6 reserves for a query that
    /// matched nothing, with no record at all. `what` names which input it
    /// was and `kind` which refusal, both free of the path; `detail` is the
    /// loader's own sentence, kept verbatim because it already names the
    /// field or entry at fault.
    #[error("{detail}")]
    ClosureInputUnusable {
        path: String,
        what: &'static str,
        kind: &'static str,
        detail: String,
    },

    /// An acceptance record no longer holds: the manifest, the variant or a
    /// file the design was read from moved since a person accepted it.
    ///
    /// Requirement-closure RFC §8.3. The check ran and its answer is that a
    /// person must accept again. One record carries every lapse, so a reader
    /// learns the whole of what moved at once; `lapses` are the library's
    /// sentences, which name paths relative to the record's root and so read
    /// the same on every checkout.
    #[error("{record}: the acceptance no longer holds: {}", lapses.join("; "))]
    AcceptanceLapsed { record: String, lapses: Vec<String> },

    /// A host declared a `<send>` or `<invoke>` type under the prefix SCE
    /// keeps for the processors it defines itself
    /// (`host_processor_analyzer::RESERVED_TYPE_PREFIX`).
    ///
    /// Raised by the command line and by the `build.rs` facade alike: both
    /// hand their lists to `declare_host_surfaces`, which is the one place
    /// that refuses.
    #[error(transparent)]
    ReservedHostType(#[from] crate::host_processor_analyzer::ReservedHostType),

    /// A requirement claim pointing out of its document does not land
    /// within the manifests this run was given.
    ///
    /// Requirement-closure RFC §5.2e. One record carries every unresolved
    /// claim, so a reader learns the whole of the hole at once. `claims`
    /// are the set's own sentences, which name documents and requirement
    /// ids — never filesystem paths, so the same broken closure is the
    /// same diagnostic wherever the manifests are checked out.
    #[error("the requirement closure does not close: {}", claims.join("; "))]
    RequirementClosureBroken { claims: Vec<String> },

    /// Pseudocode was asked for of a document carrying a construct
    /// [`crate::forge::pseudo::render`] does not cover.
    ///
    /// ⚠ Deliberately NOT a partial rendering, for a reason one step
    /// stronger than the review table's. That artefact is a projection
    /// and says so; this one exists to be *approved*, so a reader who
    /// signs a rendering has signed the document. A rendering missing
    /// part of the document reads exactly like one missing none of it,
    /// which would turn an unreviewed document into a signed one.
    ///
    /// ⚠⚠ `feature` is the load-bearing half and was added after the
    /// message told an author their KIND was unrendered while every kind
    /// rendered and their document carried an `<invoke>`. A refusal that
    /// misnames the cause sends the reader to the wrong question.
    #[error("{kind}: no pseudocode — this document carries {feature}")]
    PseudoUnavailable { kind: String, feature: String },

    /// A print figure was asked for of a document carrying something a
    /// figure cannot say (`sce_gen_diagram::diagram::boxes::BoxError`). Refused
    /// for the same reason as [`Self::PseudoUnavailable`]: a figure is
    /// read as the whole document, so it is drawn whole or not at all.
    #[error("no print figure — {feature}")]
    DiagramUnavailable { feature: String },

    /// A print figure larger than its page at the minimum type size.
    ///
    /// ⚠ Never answered by shrinking: the minimum is what the reader was
    /// promised. The message carries both sizes, so the author can tell
    /// a figure a larger page would hold from one whose container has to
    /// be split.
    #[error(
        "the figure '{figure}' needs {need_w:.0} x {need_h:.0} pt at {min_pt} pt type, \
         and the page gives {area_w:.0} x {area_h:.0} pt; it is not shrunk below \
         that size — use a larger page, or split the container's children"
    )]
    DiagramDoesNotFit {
        figure: String,
        min_pt: f64,
        need_w: f64,
        need_h: f64,
        area_w: f64,
        area_h: f64,
    },

    /// The authoring profile a command was handed cannot be used.
    ///
    /// Refused whole: a profile is the owner's statement of what a design is
    /// held to, so a run that applied the part it understood and passed a
    /// document would say the document met something it was never checked
    /// against (`authoring_profile`). `fault` says which refusal
    /// and `detail` is the reader's own sentence; the path is what the
    /// caller typed, so it rides `actual` and not the record's key — the same
    /// broken profile at another path is the same finding.
    #[error("the authoring profile {path} cannot be used: {detail}")]
    ProfileUnusable {
        path: String,
        fault: crate::profile_refusal::ProfileFault,
        detail: String,
    },

    /// `--type-arg`, `--bound-arg` or `--algorithm-arg` given to a run that
    /// generates a set (docs/adr/0166, D6): the flags bind the parameters of
    /// the one document generated, and a parameter's name belongs to its own
    /// document, unlike a limit's, so in a set they would name no parameter
    /// of any one. `flag` is the first flag given, `route` says which set.
    #[error(
        "{flag} binds a parameter of the one document generated, and a parameter's name is its \
         own document's: it is refused {route}, where an import passes each generic its \
         arguments (docs/adr/0166, D6)"
    )]
    ArgumentFlagInASet { flag: String, route: String },

    /// `generate` or `lower-algorithm` of a generic document with a
    /// parameter the command line gives no argument (docs/adr/0166, D6): a
    /// generic generates nothing of its own, and its unit is an instance's,
    /// which `--type-arg`, `--bound-arg` and `--algorithm-arg` name.
    /// `document` is the generic's name, `sort` and `parameter` the first
    /// parameter left without an argument, on whose declaration the record
    /// stands.
    #[error(
        "`{document}` is generic, and its {sort} parameter `{parameter}` has no argument: a \
         generic generates nothing of its own, and the instance generated is named by \
         --type-arg, --bound-arg and --algorithm-arg (docs/adr/0166, D6)"
    )]
    Uninstantiated {
        document: String,
        sort: String,
        parameter: String,
    },
}

impl CliError {
    /// Canonical CLI-boundary exit code. Shared across every variant
    /// except [`CliError::QueryNoMatch`] — see the type-level comment.
    pub const EXIT_CODE: i32 = 20;

    /// Exit status for a query that ran and found nothing.
    ///
    /// Separate from [`CliError::EXIT_CODE`] because the two answer
    /// different questions: 20 means the driver could not do the work,
    /// 1 means it did the work and the answer was "none". The query
    /// subcommands document this so a build gate can assert symbol
    /// presence without parsing JSON.
    pub const EXIT_QUERY_NO_MATCH: i32 = 1;

    /// Exit status for a check that ran and found the files on disk not as
    /// the run leaves them (`--check`, docs/adr/0111, D6).
    ///
    /// The answer of `diff` and `rustfmt --check`: the inputs were read and
    /// the answer is no. Separate from [`CliError::EXIT_CODE`] so a build
    /// that checks its committed output tells a changed file (1) from a run
    /// that could not be made (20) by the status alone.
    pub const EXIT_OUTPUT_CHANGED: i32 = 1;
}

impl ToDiagnostics for CliError {
    fn exit_code(&self) -> i32 {
        match self {
            CliError::QueryNoMatch { .. } => Self::EXIT_QUERY_NO_MATCH,
            CliError::GeneratedOutputChanged { .. } => Self::EXIT_OUTPUT_CHANGED,
            _ => Self::EXIT_CODE,
        }
    }

    fn to_diagnostics(&self) -> Vec<Diagnostic> {
        vec![self.to_single_diagnostic()]
    }
}

impl SingleDiagnostic for CliError {
    /// Per-variant extraction: `key_fragments` drives the content-hash
    /// id; `actual` / `fix` populate the corresponding diagnostic
    /// fields. `expected` is never populated from CLI errors — every
    /// case with a candidate list routes it through `fix` instead,
    /// keeping the two fields disjoint as required by the diagnostic
    /// contract.
    fn diagnostic_payload(&self) -> DiagnosticPayload {
        let (code, key_fragments, actual, fix) = match self {
            // The route joins the hash key because the same rejected
            // name means a different diagnostic on a different route:
            // `python` is unknown to nobody, but `c11` is a dead end on
            // `generate-w3c` and a working target on `generate`, and the
            // candidate list a consumer repairs from differs with it.
            CliError::UnknownLanguage { lang, route } => (
                DiagnosticCode::CliUnknownLanguage,
                vec![lang.clone(), route.subcommand().to_string()],
                Some(lang.clone()),
                Some(Fix::ReplaceOneOf {
                    candidates: route.candidates(),
                }),
            ),
            // Carries the same repair as the unknown case: the caller
            // named a real backend, so the actionable answer is which
            // backends this route does reach. Leaving it absent made a
            // machine consumer's only recourse the prose message.
            CliError::UnsupportedLanguage { lang, route } => (
                DiagnosticCode::CliUnsupportedLanguage,
                vec![lang.clone(), route.subcommand().to_string()],
                Some(lang.clone()),
                Some(Fix::ReplaceOneOf {
                    candidates: route.candidates(),
                }),
            ),
            CliError::UnknownScriptEngine { value } => (
                DiagnosticCode::CliUnknownScriptEngine,
                vec![value.clone()],
                Some(value.clone()),
                Some(Fix::ReplaceOneOf {
                    candidates: crate::script_engine_language::SCRIPT_ENGINE_LANGUAGES
                        .iter()
                        .map(|s| s.to_string())
                        .collect(),
                }),
            ),
            // The backend joins the key for the reason the route joins the
            // unsupported-language key: `lua` is a dead end for one backend
            // and the working engine of another.
            CliError::UnsupportedScriptEngine {
                lang,
                engine,
                supported,
                ..
            } => (
                DiagnosticCode::CliUnsupportedScriptEngine,
                vec![engine.clone(), lang.clone()],
                Some(engine.clone()),
                Some(Fix::ReplaceOneOf {
                    candidates: supported.clone(),
                }),
            ),
            CliError::ReadInput { path, .. } => (
                DiagnosticCode::CliReadInput,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::WriteOutput { path, .. } => (
                DiagnosticCode::CliWriteOutput,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::CreateOutputDir { path, .. } => (
                DiagnosticCode::CliCreateOutputDir,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::ScxmlGenerate { stage, detail } => (
                DiagnosticCode::CliScxmlGenerate,
                vec![(*stage).to_string(), detail.clone()],
                None,
                None,
            ),
            CliError::MissingMetadataField { path } => (
                DiagnosticCode::CliMissingMetadataField,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::NotADirectory { path } => (
                DiagnosticCode::CliNotADirectory,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::InvalidFormatOption { value, expected } => (
                DiagnosticCode::CliInvalidFormatOption,
                vec![value.clone(), expected.clone()],
                Some(value.clone()),
                Some(Fix::ReplaceOneOf {
                    candidates: expected.split('|').map(str::to_string).collect(),
                }),
            ),
            CliError::JsonSerialization { detail } => (
                DiagnosticCode::CliJsonSerialization,
                vec![detail.clone()],
                None,
                None,
            ),
            CliError::ProjectRootNotFound => (
                DiagnosticCode::CliProjectRootNotFound,
                Vec::new(),
                None,
                None,
            ),
            CliError::FormatStyleNotFound { path } => (
                DiagnosticCode::CliFormatStyleNotFound,
                vec![path.clone()],
                Some(path.clone()),
                None,
            ),
            CliError::FormatterUnavailable { reason } => (
                DiagnosticCode::CliFormatterUnavailable,
                vec![reason.clone()],
                None,
                None,
            ),
            CliError::FormatFailed { file, detail } => (
                DiagnosticCode::CliFormatFailed,
                vec![file.clone(), detail.clone()],
                Some(file.clone()),
                None,
            ),
            CliError::InvalidSuitePackage { detail } => (
                DiagnosticCode::CliInvalidSuitePackage,
                vec![detail.clone()],
                None,
                None,
            ),
            CliError::GeneratorSourceDrift {
                root,
                embedded_hex,
                recomputed_hex,
            } => (
                DiagnosticCode::CliGeneratorSourceDrift,
                // The tree's digest is the identity of the answer: the
                // same stale binary in front of two different trees is
                // two different facts, while the same tree reported twice
                // is one. Keying on the embedded digest instead would
                // collapse the first pair and split the second.
                vec![root.clone(), recomputed_hex.clone()],
                // `actual` is what the binary claims to be — the value a
                // consumer needs in order to say *which* generator it
                // was holding.
                Some(embedded_hex.clone()),
                None,
            ),
            CliError::GeneratorSourceUnverifiable { root, reason } => (
                DiagnosticCode::CliGeneratorSourceUnverifiable,
                vec![root.clone(), reason.clone()],
                None,
                None,
            ),
            CliError::VerifySourceHashMismatch {
                path,
                expected_hex,
                actual_hex,
            } => (
                DiagnosticCode::ForgeSourceHashMismatch,
                vec![path.clone(), expected_hex.clone(), actual_hex.clone()],
                // `actual` carries the header key with the embedded value,
                // the line as the file spells it, so a consumer parsing the
                // wire sees what was found without re-reading the file.
                Some(format!("source-hash={actual_hex}")),
                None,
            ),
            CliError::SourceHashInputUncovered {
                input,
                root,
                hashed,
            } => (
                DiagnosticCode::ForgeSourceHashInputUncovered,
                vec![input.clone(), root.clone()],
                // `actual` carries the root that came up short plus the
                // collected count, which is what a consumer needs to decide
                // between "root resolved to nothing" and "input lives
                // elsewhere" without re-walking the tree itself.
                Some(format!("root={root} hashed={hashed}")),
                None,
            ),
            CliError::SourceHashWalkUnbounded { root, limit } => (
                DiagnosticCode::ForgeSourceHashWalkUnbounded,
                vec![root.clone()],
                // `actual` states the ceiling rather than a traversal count
                // so the record is identical for one tree on any machine.
                Some(format!("root={root} descent-limit={limit}")),
                None,
            ),
            CliError::GeneratedOutputChanged {
                paths,
                missing,
                stale,
            } => (
                DiagnosticCode::ForgeGeneratedOutputChanged,
                // Keyed by the set of paths, so two runs that found the same
                // files changed are one diagnostic and a different set is
                // another.
                paths.clone(),
                Some(format!(
                    "changed={} missing={missing} stale={stale}",
                    paths.len()
                )),
                None,
            ),
            // The parser's text is the whole diagnostic, so it is also
            // the whole hash key: two different malformed command lines
            // are two different diagnostics.
            CliError::Usage { detail } => {
                (DiagnosticCode::CliUsage, vec![detail.clone()], None, None)
            }
            CliError::QueryNoMatch { tool, query, .. } => (
                DiagnosticCode::CliQueryNoMatch,
                vec![(*tool).to_string(), query.clone()],
                Some(query.clone()),
                None,
            ),
            // Which input and which refusal key the record; the path does
            // not, and neither does the loader's sentence, which embeds it.
            // The same broken manifest checked out at another path is the
            // same diagnostic.
            CliError::ClosureInputUnusable {
                path, what, kind, ..
            } => (
                DiagnosticCode::CliClosureInputUnusable,
                vec![(*what).to_string(), (*kind).to_string()],
                Some(path.clone()),
                None,
            ),
            // The lapses key the record and the record's own path does not:
            // each lapse names paths relative to the root it was checked
            // against, so the same lapse is the same diagnostic on every
            // checkout, and two different lapses are two.
            // No `actual`: a lapse is SCE's sentence, not an argument the
            // invocation gave (SCE_ERROR_CONTRACT.md §2.1); it rides
            // `message`.
            CliError::AcceptanceLapsed { lapses, .. } => (
                DiagnosticCode::CliAcceptanceLapsed,
                lapses.clone(),
                None,
                None,
            ),
            // The flag joins the key because the same name is a different
            // refusal on the other surface: `sce:mesh` declared as a
            // processor and as an invoker are two lines to fix. No fix: the
            // repair is a name the host chooses, from no set SCE knows.
            CliError::ReservedHostType(refused) => (
                DiagnosticCode::CliReservedHostType,
                vec![
                    refused.surface.flag().to_string(),
                    refused.type_name.clone(),
                ],
                Some(refused.type_name.clone()),
                None,
            ),
            // The claims key the record and nothing else does: they name
            // documents and requirement ids, which are the same words on
            // every checkout, so one broken closure is one diagnostic
            // however the manifests were reached on the command line.
            // No `actual`, for the reason a lapse has none.
            CliError::RequirementClosureBroken { claims } => (
                DiagnosticCode::CliRequirementClosureBroken,
                claims.clone(),
                None,
                None,
            ),
            // Keyed by the CONSTRUCT, not the kind: every document
            // carrying an `<invoke>` is one finding about SCE, and two
            // kinds blocked by the same construct are still that one
            // finding. Keying on the kind would split it and keying on
            // the path would multiply it per file.
            //
            // No `actual` here or in the two figure refusals below: the
            // construct and the sizes are SCE's description of the
            // document, not an argument the invocation gave
            // (SCE_ERROR_CONTRACT.md §2.1); they ride `message`.
            CliError::PseudoUnavailable { feature, .. } => (
                DiagnosticCode::CliPseudoUnavailable,
                vec![feature.clone()],
                None,
                None,
            ),
            CliError::DiagramUnavailable { feature } => (
                DiagnosticCode::CliDiagramUnavailable,
                vec![feature.clone()],
                None,
                None,
            ),
            // Keyed by the figure: the same container too large is one
            // finding however the page is chosen.
            CliError::DiagramDoesNotFit { figure, .. } => (
                DiagnosticCode::CliDiagramDoesNotFit,
                vec![figure.clone()],
                None,
                None,
            ),
            // The refusal keys the record and the path does not: the same
            // broken profile at another checkout is the same finding, and
            // the reader's sentence can embed a platform's spelling of an
            // error. No fix: the repair is an edit to the file.
            CliError::ProfileUnusable { path, fault, .. } => (
                DiagnosticCode::CliProfileUnusable,
                vec![fault.as_str().to_string()],
                Some(path.clone()),
                None,
            ),
            // The flag and the route key the record; the flag is `actual`,
            // and the repair, an import in the set that passes the arguments,
            // is the author's to write, so no fix.
            CliError::ArgumentFlagInASet { flag, route } => (
                DiagnosticCode::TypeParamArgumentFlagInASet,
                vec![flag.clone(), route.clone()],
                Some(flag.clone()),
                None,
            ),
            // The generic and its parameter key the record; the parameter is
            // `actual`, written on the declaration the record stands on, and
            // its argument is the caller's to give, so no fix.
            CliError::Uninstantiated {
                document,
                parameter,
                ..
            } => (
                DiagnosticCode::TypeParamUninstantiated,
                vec![document.clone(), parameter.clone()],
                Some(parameter.clone()),
                None,
            ),
        };
        DiagnosticPayload {
            code,
            stage: Stage::Cli,
            expected: None,
            actual,
            fix,
            key_fragments,
        }
    }
}
