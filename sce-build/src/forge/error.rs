// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Structured error hierarchy for the SCE Forge pipeline.
//
// Each variant maps to a pipeline stage:
//   Xml        → stages 1-2 (XML parsing, XSD schema validation)
//   Validation → stage 3   (kind-specific semantic validation in parser.rs)
//   Expression → stage 4   (expression transpilation in expr.rs)
//   Import     → stage 5   (cross-file resolution in lib.rs)
//   Manifest   → stage 6   (dependency graph in manifest.rs)
//   Generate   → stage 7   (template rendering in generator.rs)
//   Io         → cross-cutting filesystem errors

use crate::forge::model::{ForgeKind, SceType};
use crate::forge::types::OptionalElem;
use std::path::PathBuf;

/// Source location attached to an error for machine-readable diagnostics.
///
/// Carried by the [`Located`] wrapper struct (below) to answer *where*
/// an error was raised. The leaf error enums stay focused on *what* is
/// wrong — identity, expected/actual values, stage — and remain
/// orthogonal to position.
///
/// SCE Protocol-Synthesis RFC §synth-5-O: also reused as the per-IR-node
/// provenance record. Every emission-eligible node carries an
/// `Option<SourceLocation>` so codegen templates can emit per-backend
/// SCE-MAP markers (`#line` / `//line` / `// SCE-MAP:` / `#[doc]`)
/// above the function header that node lowers to. Serialised so
/// minijinja templates can `{% if state.source_location %}{{ ... }}{% endif %}`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SourceLocation {
    /// Producer-defined identifier for the source document — typically
    /// the SCXML file's basename, but consumers MUST treat it as an
    /// opaque label scoped to the current emit (see
    /// `docs/SCE_FORGE_AST.md` §9 for the consumer contract). Not
    /// guaranteed to be an absolute or workspace-relative path, and
    /// not guaranteed unique across emits when two inputs share a
    /// basename.
    pub file: String,
    /// 1-based source line. Optional — XSD-level diagnostics carry
    /// no line; synthesised IR nodes have no source position.
    pub line: Option<u32>,
    /// 1-based source column. Optional — only node-precise raises
    /// carry column info.
    pub col: Option<u32>,
}

/// Error + source-location context as a single unit.
///
/// Preferred over an enum variant on `ForgeError` because:
///   - the leaf error type (`E`) stays narrow — a function that only
///     produces `ValidationError` still advertises `Result<_,
///     Located<ValidationError>>`, not a widened `ForgeError`,
///   - nesting is structurally impossible (`Located<Located<E>>` is
///     a type error, not a runtime surprise),
///   - `exit_code()` / `to_diagnostic()` become plain delegates
///     without a recursive match arm,
///   - diagnostic emission (`to_diagnostic`) can key off the type,
///     not a runtime discriminant.
///
/// This mirrors the wrapper-struct pattern used by `syn::Spanned`,
/// `codespan`, and `miette::Report`.
#[derive(Debug, Clone)]
pub struct Located<E> {
    pub error: E,
    /// Boxed for the reason `context` is: this type is the `Err` half of
    /// most signatures in the crate, so its size is paid by every caller
    /// on the success path too, and `clippy::result_large_err` is what
    /// noticed. A location is read once, on the failure path, where an
    /// indirection costs nothing.
    pub location: Box<SourceLocation>,
    /// What only some rejections carry, boxed together so one that
    /// carries none of it — almost all of them — costs one pointer.
    ///
    /// ⚠ One box, not one per field: each rare field boxed on its own was
    /// how this type grew past `clippy::result_large_err`'s threshold the
    /// day a third one arrived. Read it through [`Self::expansion_site`],
    /// [`Self::spec_provenance`] and [`Self::related`].
    context: Option<Box<LocatedContext>>,
}

/// The parts of a [`Located`] only some rejections carry.
#[derive(Debug, Clone, Default)]
struct LocatedContext {
    /// The `<sce:use>` whose parameters synthesised the rejected
    /// value, when a preprocessor assembled it.
    ///
    /// Separate from `location`, which names where the value *is*.
    /// After template expansion those are two different files and both
    /// are load-bearing: `location` is the template row a reader opens
    /// to see the shape, this is the call site that chose the value.
    expanded_from: Option<SourceLocation>,
    /// NL→IR Mapping Roadmap Item 7 — the spec documents the rejected
    /// node is anchored at, carried verbatim from its
    /// `sce:provenance`. Rides onto the diagnostic wire's
    /// `spec_provenance`.
    spec_provenance: Vec<crate::provenance::SpecProvenance>,
    /// The other places the rejection involves, when it is a relation
    /// between two sites rather than a fault at one — the earlier call
    /// whose signature this one contradicts, say. `location` and `actual`
    /// stay the one site a consumer edits; these are what it reads to
    /// decide how (SCE_ERROR_CONTRACT §2.4).
    related: Vec<RelatedSite>,
    /// What the document spells at `location`, when the placement read it
    /// off the source — the record's `actual` in place of the decoded
    /// token the payload names (SCE_ERROR_CONTRACT §3.1.1).
    as_written: Option<AsWritten>,
}

/// What the document spells at the site a refusal was placed at, read off
/// the source by [`crate::forge::expression_site::ExpressionSite::place`].
///
/// It exists because a refusal's payload names what the PIPELINE saw — a
/// token as the XML reader decoded it — while SCE_ERROR_CONTRACT §3.1.1 has
/// a consumer find `actual` on `location.line` as the document spells it:
/// `&&` is written `&amp;&amp;` there, and the end of an expression is
/// written nowhere at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsWritten {
    /// This text, on the placed row.
    Text(String),
    /// Nothing: the refused site is the end of the expression, where no
    /// token is written.
    Nothing,
}

/// Another place a rejection involves, beside the one its record is
/// located at (SCE_ERROR_CONTRACT §2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedSite {
    pub role: RelatedRole,
    pub location: SourceLocation,
    /// The token at `location` the relation is about, as the document
    /// spells it — held to the rule the record's own `actual` is
    /// (§3.1.1). `None` when nothing on that row spells it.
    pub actual: Option<String>,
}

/// What a related site is to the record it rides on. A closed set, so a
/// consumer dispatches on it as it does on `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RelatedRole {
    /// Another use of the same name whose shape this one contradicts —
    /// the call site that fixed the signature first.
    ConflictingUse,
    /// Another site the same rule refuses, reported with this one rather
    /// than as a record of its own — every state a naming rule catches,
    /// say, when one declaration elsewhere repairs them all.
    AlsoRefused,
    /// A site that must come after the record's own in the document and
    /// does not — the field a flags carrier has to be declared before.
    MustFollow,
    /// A site in another document that names the record's document — an
    /// `<sce:import>`, the `src` of an `<invoke>`, or an entry of a hybrid
    /// `<invoke>`'s `sce:candidates` — through which a run that generates a
    /// document together with what it imports (`generate --with-imports`)
    /// reached it, or through which the parse of a statechart read the child
    /// it starts ([`Located::reached_through`]). One entry per step, the
    /// document named on the command line first.
    ReachedFrom,
    /// The element the record's site names — a transition's target state —
    /// when the relation between the two is what is refused: a state some
    /// configuration removes while the element that names it stays (ADR 0057
    /// §5).
    Referent,
    /// The element the record's element is read under, where the record's
    /// element was written under another: the `<datamodel>` a misplaced
    /// `<sce:helper>` moves into (`validation/misplaced-element`).
    Destination,
}

impl RelatedRole {
    /// Every role, so the schema's list of them can be checked against
    /// what the producer can send.
    pub const ALL: &'static [RelatedRole] = &[
        RelatedRole::ConflictingUse,
        RelatedRole::AlsoRefused,
        RelatedRole::MustFollow,
        RelatedRole::ReachedFrom,
        RelatedRole::Referent,
        RelatedRole::Destination,
    ];
}

impl<E> Located<E> {
    /// Build a located error from its parts.
    ///
    /// `line` and `col` are optional so XSD-level errors (line only),
    /// file-scoped errors (neither), and node-precise errors (both)
    /// share a single constructor.
    pub fn new(error: E, file: impl Into<String>, line: Option<u32>, col: Option<u32>) -> Self {
        Self {
            error,
            location: Box::new(SourceLocation {
                file: file.into(),
                line,
                col,
            }),
            context: None,
        }
    }

    fn context_mut(&mut self) -> &mut LocatedContext {
        self.context.get_or_insert_with(Default::default)
    }

    /// The call site that supplied the substituted bytes, when a
    /// preprocessor assembled the rejected value.
    pub fn expansion_site(&self) -> Option<&SourceLocation> {
        self.context.as_ref()?.expanded_from.as_ref()
    }

    /// The spec documents the rejected node is anchored at.
    pub fn spec_provenance(&self) -> &[crate::provenance::SpecProvenance] {
        self.context
            .as_deref()
            .map_or(&[], |context| context.spec_provenance.as_slice())
    }

    /// The other places the rejection involves (SCE_ERROR_CONTRACT §2.4).
    pub fn related(&self) -> &[RelatedSite] {
        self.context
            .as_deref()
            .map_or(&[], |context| context.related.as_slice())
    }

    /// Record another place the rejection involves.
    pub fn related_to(mut self, site: RelatedSite) -> Self {
        self.context_mut().related.push(site);
        self
    }

    /// Record a site in another document that names the document this
    /// rejection is in — the `<invoke src>` of the statechart whose parse read
    /// the child the rejection was raised in — as a `reached-from` site
    /// (SCE_ERROR_CONTRACT §2.4). `actual` is the token at `location` the
    /// reference is, as the document spells it, when one row holds it.
    ///
    /// A refusal leaves the document it was raised in before it leaves the
    /// one that names that document, so the steps of a route are recorded
    /// innermost first; the route reads outermost first, so each step goes
    /// ahead of every `reached-from` site already recorded.
    pub fn reached_through(mut self, location: SourceLocation, actual: Option<String>) -> Self {
        let related = &mut self.context_mut().related;
        let first_step = related
            .iter()
            .position(|site| site.role == RelatedRole::ReachedFrom)
            .unwrap_or(related.len());
        related.insert(
            first_step,
            RelatedSite {
                role: RelatedRole::ReachedFrom,
                location,
                actual,
            },
        );
        self
    }

    /// The related sites, to rewrite in place — how a mapping back to
    /// authored coordinates reaches every site the record names, not only
    /// its own location.
    pub(crate) fn related_mut(&mut self) -> &mut [RelatedSite] {
        self.context
            .as_deref_mut()
            .map_or(&mut [], |context| context.related.as_mut_slice())
    }

    /// What the document spells at `location`, when a placement read it off
    /// the source.
    pub fn as_written(&self) -> Option<&AsWritten> {
        self.context.as_deref()?.as_written.as_ref()
    }

    /// Record what the document spells at `location` — or, with `None`,
    /// that nothing read it.
    pub fn with_as_written(mut self, as_written: Option<AsWritten>) -> Self {
        if as_written.is_some() {
            self.context_mut().as_written = as_written;
        } else if let Some(context) = self.context.as_mut() {
            context.as_written = None;
        }
        self
    }

    /// Record the call site that supplied the substituted bytes.
    pub fn expanded_from(mut self, file: impl Into<String>, line: u32, col: u32) -> Self {
        self.context_mut().expanded_from = Some(SourceLocation {
            file: file.into(),
            line: Some(line),
            col: Some(col),
        });
        self
    }

    /// Record the spec documents the rejected node is anchored at.
    ///
    /// The counterpart of [`Self::expanded_from`] one axis over:
    /// `location` says where the value is, `expanded_from` says which
    /// call site chose it, and this says which document the author
    /// says governs it. A consumer triaging the rejection can go
    /// straight to the paragraph instead of stopping at an SCXML line.
    ///
    /// Empty by default and left empty everywhere the raising code
    /// does not have the node in hand — SCE never infers an anchor
    /// (RFC §4.3), so a rejection about an unannotated node carries
    /// nothing rather than a guess.
    pub fn with_spec_provenance(
        mut self,
        anchors: impl Into<Vec<crate::provenance::SpecProvenance>>,
    ) -> Self {
        let anchors = anchors.into();
        // An empty set of anchors is no context to carry.
        if !anchors.is_empty() {
            self.context_mut().spec_provenance = anchors;
        } else if let Some(context) = self.context.as_mut() {
            context.spec_provenance.clear();
        }
        self
    }
}

impl<E: std::fmt::Display> std::fmt::Display for Located<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Delegate: the location rides on the outer record, not the
        // human-readable message. Rendering stays identical to the
        // wrapped error's own Display.
        self.error.fmt(f)
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Located<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Top-level error for the forge code-generation pipeline.
///
/// Variants correspond to pipeline stages so callers can react
/// programmatically (distinct CLI exit codes, IDE diagnostics, etc.)
/// without parsing error message strings.
// The four largest child enums (`Validation` 160 B, `Mesh` 168 B,
// `Scxml` 80 B, `Generate` 80 B) are boxed so `Located<ForgeError>`
// (the wrapped shape callers actually return) stays under clippy's
// `result_large_err` threshold (128 B). `Located` adds 40 B for its
// `SourceLocation` payload, so any inline child enum >= 88 B pushes
// the wrapper over the lint. The smaller variants (`Xml`,
// `Expression`, `Import`, `Manifest`) stay inline because they fit
// comfortably under the budget without an extra allocation.
#[derive(Debug, thiserror::Error)]
pub enum ForgeError {
    #[error(transparent)]
    Xml(#[from] XmlError),

    #[error(transparent)]
    Validation(Box<ValidationError>),

    #[error(transparent)]
    Expression(#[from] ExprError),

    #[error(transparent)]
    Import(#[from] ImportError),

    #[error(transparent)]
    Manifest(#[from] ManifestError),

    #[error(transparent)]
    Generate(Box<GenerateError>),

    /// An error raised while code generation handled a model element
    /// whose row the model recorded — a `<sce:call>`, a `<sce:const>`.
    /// Transparent to every reading; the compile boundary splits it off
    /// with [`ForgeError::into_positioned`] into the record's
    /// `location.line`, so no consumer sees this variant.
    ///
    /// ⚠ Code generation used to be located at the boundary with a file
    /// and nothing else, so a generation-stage record's `actual` could
    /// only be found by searching the whole document for it — ambiguous
    /// when the token occurs twice, as `telemetry` did in the fixture
    /// that exercises it (measured 2026-09-21).
    #[error("{error}")]
    Positioned {
        at: Box<Placement>,
        error: Box<ForgeError>,
    },

    /// SCXML semantic-validation failures — distinct from forge
    /// `ValidationError` because the rules come from §scxml-3
    /// reference resolution, not forge-document structure rules.
    /// §wire-W5 D2 keeps `ScxmlSemanticError` as a parallel enum
    /// outside `forge::*` but routes it through `ForgeError` so the
    /// `Located<ForgeError>` plumbing and JSON wire layer apply
    /// uniformly. Wire codes mostly REUSE existing `validation/*`
    /// per the §wire-W4 D4 fold (concept identity); only `TopLevelScriptUnloaded`
    /// is W3C-SCXML-specific and gets its own `scxml/*` code.
    #[error(transparent)]
    Scxml(Box<crate::scxml_semantic::ScxmlSemanticError>),

    /// Mesh-deploy / topology / external-config / codegen failures
    /// routed through the forge compile pipeline: the orchestrator
    /// (`compile_scxml_with_imports`) surfaces `mesh/deploy/*` codes through
    /// the same `Located<ForgeError>` plumbing the forge cross-doc
    /// validators use. The error is `mesh::error::MeshError`, of a stage
    /// above this one, so it is carried whole and asked for by its type
    /// ([`CarriedError::downcast_ref`]); its own records and its own exit
    /// code are this variant's.
    #[error(transparent)]
    Mesh(CarriedError),

    /// A refusal whose subject is the caller's own arguments rather than
    /// the document — raised on a library route (the `build.rs` facade,
    /// `orchestrate`) that has no argv of its own but was handed the same
    /// option the command line takes. Carried whole so the wire record is
    /// the one `sce-codegen` would emit for that option.
    #[error(transparent)]
    Cli(Box<crate::cli_error::CliError>),

    /// A valid document that is not what the authoring profile it was
    /// judged under asks for (`authoring_profile`).
    ///
    /// Not a rule of SCXML or of SCE's grammar: the same document passes
    /// without the profile, and a document the profile refuses builds the
    /// same machine as one it accepts. Its own variant rather than a
    /// [`Self::Scxml`] case for that reason — a reader of the wire `code`
    /// sees `profile/...` and knows the refusal is the owner's expectation,
    /// not the language's.
    #[error(transparent)]
    Profile(Box<crate::profile_refusal::ProfileError>),

    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// An error of a stage that stands above this module, carried whole
/// (docs/adr/0245, D4).
///
/// [`ForgeError`] names the errors of the stages below it. One of a stage above
/// answers for itself what any error is asked, its sentence, its records and its
/// exit code, and who knows the stage asks for the error by its type.
pub struct CarriedError(Box<dyn Carried>);

/// What an error answers to be carried.
pub trait Carried:
    std::error::Error + crate::forge::diagnostic::SingleDiagnostic + Send + Sync
{
}

impl<E> Carried for E where
    E: std::error::Error + crate::forge::diagnostic::SingleDiagnostic + Send + Sync
{
}

impl CarriedError {
    /// `error`, carried.
    pub fn new<E>(error: E) -> Self
    where
        E: std::error::Error + crate::forge::diagnostic::SingleDiagnostic + Send + Sync + 'static,
    {
        Self(Box::new(error))
    }

    /// The error carried, where it is an `E`.
    pub fn downcast_ref<E: std::error::Error + 'static>(&self) -> Option<&E> {
        let error: &(dyn std::error::Error + 'static) = &*self.0;
        error.downcast_ref()
    }

    /// The error carried, taken out, where it is an `E`; itself where it is
    /// not.
    pub fn downcast<E: std::error::Error + 'static>(self) -> Result<Box<E>, Self> {
        if self.downcast_ref::<E>().is_none() {
            return Err(self);
        }
        let error: Box<dyn std::error::Error> = self.0;
        Ok(error
            .downcast()
            .expect("the error was read as one of the type"))
    }

    /// The error, for what is asked of any.
    pub fn carried(&self) -> &dyn Carried {
        &*self.0
    }
}

impl std::fmt::Debug for CarriedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

impl std::fmt::Display for CarriedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl std::error::Error for CarriedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

// Hand-written `From` impls so `?` still propagates the unboxed leaf
// types into `ForgeError` for the boxed variants — the `#[from]`
// derive can't be used on a boxed variant because it would generate
// `From<Box<E>>` and leave the unboxed form unsupported. Both arms
// are provided per boxed variant so callers may pass either shape.
// The inline variants (Xml/Expression/Import/Manifest) get their
// `From` from thiserror's `#[from]` derive.

/// A span is a range of the expression the pipeline was handed, and only a
/// caller holding the attribute that expression was read from can turn it
/// into a row — [`crate::forge::expression_site::ExpressionSite::place`].
/// A `?` straight into `ForgeError` holds no such thing, so the refusal
/// arrives as it is and the span, which names no row by itself, is dropped
/// here rather than carried where nothing reads it.
impl From<Spanned<ExprError>> for ForgeError {
    fn from(refusal: Spanned<ExprError>) -> Self {
        Self::Expression(refusal.error)
    }
}

impl From<ValidationError> for ForgeError {
    fn from(err: ValidationError) -> Self {
        Self::Validation(Box::new(err))
    }
}

impl From<Box<ValidationError>> for ForgeError {
    fn from(err: Box<ValidationError>) -> Self {
        Self::Validation(err)
    }
}

impl From<GenerateError> for ForgeError {
    fn from(err: GenerateError) -> Self {
        Self::Generate(Box::new(err))
    }
}

impl From<Box<GenerateError>> for ForgeError {
    fn from(err: Box<GenerateError>) -> Self {
        Self::Generate(err)
    }
}

impl From<crate::scxml_semantic::ScxmlSemanticError> for ForgeError {
    fn from(err: crate::scxml_semantic::ScxmlSemanticError) -> Self {
        Self::Scxml(Box::new(err))
    }
}

impl From<Box<crate::scxml_semantic::ScxmlSemanticError>> for ForgeError {
    fn from(err: Box<crate::scxml_semantic::ScxmlSemanticError>) -> Self {
        Self::Scxml(err)
    }
}

impl From<crate::cli_error::CliError> for ForgeError {
    fn from(err: crate::cli_error::CliError) -> Self {
        Self::Cli(Box::new(err))
    }
}

impl From<crate::host_processor_analyzer::ReservedHostType> for ForgeError {
    fn from(err: crate::host_processor_analyzer::ReservedHostType) -> Self {
        Self::Cli(Box::new(err.into()))
    }
}

impl From<crate::profile_refusal::ProfileError> for ForgeError {
    fn from(err: crate::profile_refusal::ProfileError) -> Self {
        Self::Profile(Box::new(err))
    }
}

// ── Stage 1-2: XML / XSD ───────────────────────────────────────

/// Syntactic errors from XML parsing and XSD schema validation.
#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    #[error("XML parse error: {0}")]
    Parse(String),

    /// The document's elements nest deeper than the generator reads, which
    /// [`crate::nesting::DEEPEST`] says: the text may be well formed, and no
    /// reader of it is asked. Raised by the readers of a document's text at the
    /// first element that stands too deep, before the schema's validator and
    /// the preprocessors are given the text.
    #[error("{}", crate::nesting::too_deep("the document's elements nest"))]
    TooDeep,

    #[error("{0}")]
    SchemaValidation(#[from] crate::forge::xsd_validator::XsdErrors),

    /// SCXML source file not found at the resolved path. Distinct
    /// from generic `ForgeError::Io` so the wire dispatch can surface
    /// the parser-entry retry strategy (PATH_RETRY) without re-parsing
    /// `io::Error::kind()`. Raised by [`crate::parser::SCXMLParser::parse_file`]
    /// when `std::fs::read_to_string` returns
    /// `io::ErrorKind::NotFound`; other I/O failures (permission
    /// denied, etc.) keep flowing through `ForgeError::Io` so the
    /// distinction stays semantically meaningful.
    ///
    /// Mirrors C++ `SCE::parsing::ParseFileNotFound` (§wire-W4 D2).
    #[error("SCXML file not found: {path}")]
    FileNotFound { path: String },

    /// Document parsed as well-formed XML but the root element is not
    /// `<scxml>`. Catches a previously-silent failure mode where a
    /// non-SCXML document (after `classify_document` routed it into
    /// the SCXML pipeline) would parse to an empty model with
    /// downstream `parse_states` finding nothing to walk. Raised by
    /// [`crate::parser::SCXMLParser::parse_impl`] immediately after
    /// `roxmltree::Document::parse` succeeds, before any structural
    /// parsing.
    ///
    /// Mirrors C++ `SCE::parsing::ParseWrongRootElement` (§wire-W4 D2).
    #[error("Root element is not <scxml>, found: <{found}>")]
    WrongRootElement { found: String },

    /// W3C XInclude preprocessing failure. The Rust AOT pipeline
    /// rejects XInclude failures that the C++ runtime would warn
    /// and skip — the two parsers must yield the same effective
    /// document or AOT-generated code silently diverges from
    /// Interpreter-parsed behaviour. Raised by
    /// [`crate::xinclude::expand`] before roxmltree sees the
    /// document.
    #[error(transparent)]
    XInclude(#[from] crate::xinclude::XIncludeError),

    /// `<sce:use>` / `<sce:template>` preprocessing failure. AOT-only
    /// expansion per RFC §6.5 — the C++ runtime does not
    /// implement template expansion, so documents containing
    /// `<sce:use>` are accepted only through `sce-build`. Raised by
    /// [`crate::template::expand`] immediately after XInclude so
    /// templates see a post-XInclude document.
    #[error(transparent)]
    Template(#[from] crate::template::TemplateError),

    /// The document still carries a preprocessor directive, so
    /// [`crate::parser::expand_preprocessors`] never ran on it.
    ///
    /// Every other `xml/template-*` code names a way expansion can
    /// fail; this one names expansion not having been attempted, the
    /// quietest failure of the set. The in-memory parse entries take
    /// already-read content, so a caller that assembles the pipeline
    /// itself can hand them raw bytes — and both the statechart and
    /// forge parsers select children by tag name with no else-branch,
    /// so a surviving directive is skipped rather than refused. In a
    /// `lookup` with `sce:default` that turns a missing row into a
    /// plausible answer; in a statechart it drops whole states.
    ///
    /// The XSD cannot stand in for this check: `<sce:use>` is a
    /// declared element and its containers are `xs:any
    /// processContents="lax"`, so schema validation calls the
    /// unexpanded document valid (see `xsd_validator.rs`'s `VALID_USE`
    /// fixture). Raised by
    /// [`crate::parser::reject_unexpanded_directives`] at both parse
    /// entries, after the document tree exists and before any parser
    /// walks it.
    #[error(
        "<{element}> survived into parsing: the document was never run through \
         preprocessor expansion (expand_preprocessors)"
    )]
    PreprocessorNotRun { element: String },
}

impl XmlError {
    /// The refusal of a document whose text was not read, worded with its
    /// repair when the fault is one authors make.
    ///
    /// ⚠ ONE constructor for every parse site. `XmlError::Parse` took the
    /// parser's own sentence — "unexpected XML declaration at 2:1" — which
    /// names the fault and not the fix, and the fault is the commonest one a
    /// document written by a model has: a comment placed above the
    /// `<?xml ?>` line, which the XML grammar forbids. Measured 2026-09-30, a
    /// draft handed on as passing the check was refused for exactly that when
    /// its saved file was checked again. The wording is here so that every
    /// site that reads a document says the same thing about it.
    pub fn from_refused(refused: &crate::nesting::Refused) -> Self {
        let error = match refused {
            crate::nesting::Refused::TooDeep(_) => return Self::TooDeep,
            crate::nesting::Refused::Malformed(error) => error,
        };
        let repair = match error {
            roxmltree::Error::UnexpectedDeclaration(_) => Some(
                "the XML declaration (<?xml ...?>) has to be the first thing in the file: a \
                 comment or a blank line before it is not allowed — move it below the \
                 declaration",
            ),
            _ => None,
        };
        match repair {
            Some(repair) => XmlError::Parse(format!("{error} — {repair}")),
            None => XmlError::Parse(error.to_string()),
        }
    }
}

// ── Stage 3: Semantic validation ───────────────────────────────

/// A rule of the test profile a [`ValidationError::TestProfile`] names
/// (docs/SCE_TEST_PROFILE.md §11), one wire code each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestProfileRule {
    /// §11.2: a document of the profile names a data model other than
    /// `sce-static`. Wire code `test-profile/datamodel`.
    Datamodel,
    /// §11.4: a matcher, or an attribute of one, that its position's type
    /// does not admit, and `any-value-or-none` as an element of a
    /// `list-match`. Wire code `test-profile/matcher-type`.
    MatcherType,
    /// §11.4: a literal outside its type, in a matcher, as a module
    /// parameter's default or as the value a map gives a parameter. Wire code
    /// `test-profile/literal`.
    Literal,
    /// §11.4: a `param` or an `args` entry that is not a formal parameter of
    /// the template, or whose type is not its position's; §11.5: a
    /// `sce:template-args` whose count or whose variables' types differ from
    /// the template's formal parameters. Wire code
    /// `test-profile/template-parameter`.
    TemplateParameter,
    /// §11.4 and §8.1: a template whose type holds `float32` or `float64`.
    /// Wire code `test-profile/template-float`.
    TemplateFloat,
    /// §11.5 and §11.8: a duration that is not one of SCXML's delays, or not
    /// a whole number of microseconds; and §4.7: a start's `durationexpr`
    /// that is no expression of seconds over integers and integer module
    /// parameters, or whose parts may pass a signed 64-bit integer. Wire code
    /// `test-profile/duration`.
    Duration,
    /// §11.6: a port of the configuration joined by more than one `connect`
    /// or `map`, or by none. Wire code `test-profile/port-connection`.
    PortConnection,
    /// §11.4: a `record-match` whose fields and the fields of its record are
    /// not one to one: a field of the record it holds no matcher for, or a
    /// matcher for a field the record does not declare. Wire code
    /// `test-profile/record-fields`.
    RecordFields,
    /// §11.3: two message types of a port type that carry one event name.
    /// Wire code `test-profile/message-event-name`.
    MessageEventName,
    /// §11.6: a `connect` whose two ports' message lists do not agree
    /// (-1 §21.1.1 b), or a `map` whose component port and system port do not
    /// (-1 §21.1.1 c). Wire code `test-profile/port-lists`.
    PortLists,
    /// §11.6: a PTC that is not created by exactly one `<invoke>` of the
    /// configuration's components, whose `src` is a document of the PTC's
    /// type, in a tree rooted at the MTC; or an `<invoke>` of a test component
    /// that names no PTC the configuration declares. Wire code
    /// `test-profile/ptc-invocation`.
    PtcInvocation,
    /// §11.8: a module parameter that a component reached from the suite
    /// reads, or that a map of a configuration reached from it hands the
    /// system adapter, and the suite does not declare, or declares of another
    /// type. Wire code `test-profile/module-parameter`.
    ModuleParameter,
    /// docs/adr/0091 §3: a native expression (`cpp:`, `kt:`) in a
    /// `test-component`. Wire code `test-profile/native-code`.
    NativeCode,
    /// docs/adr/0091 §3: a `test-component` that needs a script engine, by
    /// any cause the script-engine analysis names. Wire code
    /// `test-profile/script-engine`.
    ScriptEngine,
    /// §8.2: an element a `test-component` does not hold: `<parallel>`,
    /// `<history>`, `<script>`, `<donedata>`, `<raise>`, `<cancel>`; §11.8:
    /// an `<sce:import kind="feature-model">`, since feature conditions appear
    /// only on a suite's `<sce:execute>`. Wire code
    /// `test-profile/component-construct`.
    ComponentConstruct,
    /// §4.4 (P4) and docs/adr/0091 §3: `_event` read anywhere but in the
    /// executable content of a receive branch, a `cond` among them, or in a
    /// receive any branch (ES 201 873-1 §22.2.2, restriction d); §11.5: a
    /// receive branch that reads the message of a record the component does
    /// not import. Wire code `test-profile/message-read`.
    MessageRead,
    /// docs/adr/0102, section 1.3, and §11.8: a `<sce:codec-binding>` whose
    /// `type` is no codec the suite imports, an event schema among them, or a
    /// codec no system port of the suite carries; a type bound twice; and a
    /// type in the closures of two consumer modules, or of one and of a type
    /// the types module defines. Wire code `test-profile/codec-binding`.
    CodecBinding,
    /// §8.2 and §11.5: a `<send>` that is not the send of the profile: a type
    /// other than the test-port processor, a target of `#_internal`, an
    /// attribute or a child the form does not take. Wire code
    /// `test-profile/send`.
    Send,
    /// §8.2 and §11.5: an `<invoke>` that is not the creation of a PTC: a
    /// type other than the test-component invocation, an attribute or a
    /// child the form does not take, a `src` that is no test component. Wire
    /// code `test-profile/invoke`.
    Invoke,
    /// §8.2: a transition that is not one branch kind: an `event` other than
    /// `done.invoke.<id>` of an invocation of its own state, more than one of
    /// `event`, `sce:receive` and `sce:timeout`, or a template on a
    /// transition that receives nothing. Wire code `test-profile/branch`.
    Branch,
    /// §8.2: a done branch that leaves the invoking state active. Wire code
    /// `test-profile/done-branch`.
    DoneBranch,
    /// §11.5: a module parameter given a value in the component, by an
    /// `expr` or by a write. Wire code `test-profile/module-parameter-written`.
    ModuleParameterWritten,
    /// §11.5: a send whose template's type is not on its port's `out` list,
    /// or a receive whose template's type is not on its port's `in` list.
    /// Wire code `test-profile/port-direction`.
    PortDirection,
    /// §6.2 and §11.5: a send whose template is not specific. Wire code
    /// `test-profile/specific-template`.
    SpecificTemplate,
    /// §9.5: a name the TTCN-3 export writes as it is written, which is no
    /// TTCN-3 identifier, is a reserved word of TTCN-3, or is one identifier
    /// with another name the export writes in the same scope. Wire code
    /// `test-profile/export-name`.
    ExportName,
    /// docs/adr/0102, amendment of 2026-12-23, and §11.3: a `max-size` on a
    /// message other than the octets message type, and the octets message
    /// type on the `in` list of a port type a codec message type of which is
    /// on it too. Wire code `test-profile/octets-message`.
    OctetsMessage,
    /// docs/adr/0247, D12, and §11.6: a `map` that gives no value of a
    /// parameter the type of its system port declares, or gives one the type
    /// does not declare. Wire code `test-profile/map-parameter`.
    MapParameter,
    /// docs/adr/0242, D5: an `<sce:action>` in a `test-component`: a
    /// component calls a host operation only through a seam its host
    /// registered, and no runner registers one. Wire code
    /// `test-profile/host-operation`.
    HostOperation,
    /// docs/adr/0242, D6: a `test-component` whose macrostep's length the
    /// structure of the document does not prove. Wire code
    /// `test-profile/unbounded-macrostep`.
    UnboundedMacrostep,
}

/// Why a recorded input trace does not fit the suite it is checked against
/// (docs/SCE_TTCN3_LANE.md §10.2), one wire code each: the refusal a
/// [`ValidationError::TestTrace`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceRule {
    /// The text is not a trace: not JSON, not of the shape
    /// `sce-test-trace.v1`, its inputs out of the order of their instants, or
    /// not its one canonical text. Wire code `test-profile/trace-text`.
    Text,
    /// The trace's `suite` is not the suite it is checked against, or its
    /// `test_case` names no test case the suite runs. Wire code
    /// `test-profile/trace-test-case`.
    TestCase,
    /// An input's or an output's `port` is no system port of the test case's
    /// configuration. Wire code `test-profile/trace-port`.
    Port,
    /// An input's `type` is not on the `in` list of the type of its system
    /// port, or an output's not on its `out` list. Wire code
    /// `test-profile/trace-type`.
    Type,
    /// An input or an output holds `octets` for a type that is no codec type
    /// (docs/adr/0102, section 2.6). Wire code `test-profile/trace-octets`.
    Octets,
    /// An input's `value` does not belong to its type, read in the value form
    /// of docs/SCE_TEST_PROFILE.md §12.5. Wire code `test-profile/trace-value`.
    Value,
}

/// The message of a [`ValidationError::TestTrace`]: the reader's own words,
/// after the JSON pointer of the place in the trace they are about, where
/// there is one.
fn trace_refusal_message(pointer: &str, detail: &str) -> String {
    if pointer.is_empty() {
        detail.to_string()
    } else {
        format!("{pointer}: {detail}")
    }
}

/// Semantic validation errors from kind-specific parsing.
///
/// These fire *after* XML is successfully parsed — the document
/// structure is well-formed but violates forge domain rules.
#[derive(Debug, thiserror::Error)]
pub enum ValidationError {
    /// A required child element is missing.
    /// e.g. "Transform kind requires a `<datamodel>` element"
    #[error("{kind} kind requires a <{element}> element")]
    MissingElement { kind: ForgeKind, element: String },

    /// A required attribute is missing on an element.
    /// e.g. "Codec field must have an 'id' attribute"
    #[error("{element} must have an '{attr}' attribute")]
    MissingAttribute { element: String, attr: String },

    /// An attribute has a value outside a CLOSED set of legal values —
    /// `sce:type="blob"`, `sce:filter="median"`. `allowed` is that set,
    /// and it rides the wire as the fix's candidates.
    ///
    /// ⚠ Only a set belongs here. A value that breaks a RULE — a positive
    /// integer, a non-empty name, a factor that must not be zero — is
    /// [`ValidationError::AttributeRuleViolated`]. This variant used to
    /// carry both as one comma-joined string, which the wire split on
    /// commas into "candidates": a consumer applying the fix for a zero
    /// `sce:scale` was offered `decimal` and `or \`num/denom\`` as values
    /// (measured 2026-09-21: ~100 of 134 sites carried a rule).
    #[error("{element}: unknown {attr} value '{value}' (expected: {})", .allowed.join(", "))]
    InvalidAttribute {
        element: String,
        attr: String,
        value: String,
        allowed: Vec<String>,
    },

    /// A child element its parent does not take — `<sce:foo>` inside
    /// `<sce:flags>`. `allowed` is the closed set of children the parent
    /// does take, spelled as the document spells the SCE namespace, and
    /// rides the wire as the fix's candidates.
    ///
    /// ⚠ Five parents refused a stray child as an ATTRIBUTE error, with
    /// the attribute named `child element` — a name no document carries,
    /// and a rule in place of the closed set the parser already knew.
    #[error("{parent}: <{child}> is not a child it accepts (expected: {})", .allowed.join(", "))]
    UnexpectedChildElement {
        parent: String,
        child: String,
        allowed: Vec<String>,
    },

    /// An SCE element written under a parent that does not take it, where
    /// another element of the same document does: a `<sce:helper>` under a
    /// procedure's root rather than its `<datamodel>`. `belongs_under` is
    /// that other element's tag as written, without brackets, as `child`
    /// is, and rides the wire as the fix's `under`; the record carries its
    /// position as a `destination` site.
    ///
    /// ⚠ Derived from what the parse asked for (`crate::read_ledger`), never
    /// from a list of where elements belong: a parent that asked for the
    /// name is the proof that the name is read there. Where no parent asked,
    /// the element is [`Self::UnexpectedChildElement`], with the children
    /// its own parent does take as the candidates.
    #[error("{parent}: <{child}> is not read here; it is read under <{belongs_under}>")]
    MisplacedElement {
        parent: String,
        child: String,
        belongs_under: String,
    },

    /// An attribute's value breaks a rule no list of values can state —
    /// `sce:window="0"` where a positive integer is required. `rule` says
    /// what a legal value satisfies, and rides the wire as `expected`
    /// with no fix: the producer knows the rule, not the value meant.
    ///
    /// `value` is the value as written, the record's `actual`. It is empty
    /// where no written value breaks the rule — a count of children, an
    /// element as a whole — and the record then carries no `actual`
    /// (SCE_ERROR_CONTRACT.md §2.1): a count is no text of the document.
    /// `attr` then names what breaks the rule, a count with the number it
    /// came to (`matcher count 2`), so the message still says it.
    #[error("{}", attribute_rule_message(.element, .attr, .value, .rule))]
    AttributeRuleViolated {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// A CBOR or content-line codec document written in codec format 1
    /// (docs/adr/0055, section 8): it declares no `sce:codec-format`, or
    /// `sce:codec-format="1"`. Format 1 spelt an entry that may be absent by
    /// leaving `sce:required="true"` off it, the reverse of format 2, where a
    /// bare type is required and `optional<T>` is optional, so a document
    /// cannot be told from one in the other spelling by its entries alone: it is
    /// refused, never read, and told its rewrite.
    ///
    /// `declared` is the value written (`None` when the root declares none);
    /// `attribute` is the attribute as the document spells it, prefix included,
    /// which is the record's `actual` when one is written. `entries` is the
    /// rewrite of every entry, in document order: the type format 2 spells what
    /// format 1 said. The refusal is part of the grammar and has no end: a
    /// document built for the first time years after this was decided is
    /// refused and told its rewrite exactly as one built the day after.
    #[error("{}", codec_format_superseded_message(.declared.as_deref(), .entries))]
    CodecFormatSuperseded {
        declared: Option<String>,
        attribute: String,
        entries: Vec<crate::forge::codec_format::EntryRewrite>,
    },

    /// A bound written as an attribute of a declaration rather than in its type
    /// (docs/adr/0086, section 1.3): `sce:max-size` or `sce:max-count` on an event
    /// schema's field, `sce:capacity` on a `sce-static` variable, `capacity=` on
    /// an algorithm's local, `returns-max-size=` on its return, each with the
    /// `sce:limit` beside it. The attribute is a synonym of the bracket on the
    /// outermost type it bounds, and is read as one: this is no refusal, and a
    /// run that reports only it succeeds, unless `--lint` makes it one.
    ///
    /// `attrs` are the attributes the rewrite removes, as the document spells
    /// them, the bound first: the first is the record's `actual`. `type_attr` is
    /// the attribute that carries the type, as spelled (`sce:type`, `type`), and
    /// `sce_type` the type with the bound in its bracket (`string[32]`,
    /// `list<int64>[slots=16]`), which is what the rewrite writes there.
    #[error(
        "{element}: the bound written as {} is a spelling of the bound the type now \
         carries; write {type_attr}=\"{sce_type}\" and remove {}. The attribute is read in \
         this revision of the authoring grammar and refused in the next; `sce-codegen \
         bound-spelling <document>` prints the document so rewritten",
        .attrs.first().map(String::as_str).unwrap_or_default(),
        .attrs.join(" and ")
    )]
    BoundAttributeSuperseded {
        element: String,
        attrs: Vec<String>,
        type_attr: String,
        sce_type: String,
    },

    /// An element that takes exactly one of several attributes, carrying
    /// none of them or more than one — `<sce:repeat>` with both `count` and
    /// `until-eof`. `alternatives` names every attribute that may stand, as
    /// the document spells them, and rides the wire as `expected`. `extra`
    /// is the attribute written beyond the first, as written: the record's
    /// `actual`, placed at that attribute. `None` when none is written; the
    /// record then reports nothing and stands at the element.
    ///
    /// ⚠ Three sites refused this as [`Self::AttributeRuleViolated`], which
    /// needs a value, and each invented one: `<both or neither>`, `2 of
    /// value/hex/string attributes set`, the empty string — text no row of
    /// the document holds, reported as `actual` (SCE_ERROR_CONTRACT §3.1.1).
    #[error("{}", exactly_one_attribute_message(.element, .alternatives, .extra.as_deref()))]
    ExactlyOneAttribute {
        element: String,
        alternatives: Vec<String>,
        extra: Option<String>,
    },

    /// A procedure `<send>` hands its service an operand of a type the
    /// service request cannot carry — a payload that is not bytes, an
    /// address that is neither an integer nor a string.
    ///
    /// ⚠ The payload refusal was an [`ValidationError::AttributeRuleViolated`]
    /// whose `value` was `"<name> (declared <type>)"`, so the record's
    /// `actual` was a sentence no row of the document holds, and it carried
    /// no line. `observed` is the operand as written — the `actual` — and
    /// `found` is what it is, for the message.
    #[error(
        "<send sce:service=\"{service}\">: {attr}=\"{observed}\" is {found} — expected {rule}"
    )]
    SendOperandType {
        service: String,
        /// `sce:payload` or `sce:addr`.
        attr: &'static str,
        observed: String,
        found: String,
        rule: &'static str,
    },

    /// An attribute in the SCE namespace that nothing in the parser
    /// reads.
    ///
    /// ⚠ WHY THIS IS A REFUSAL AND NOT A WARNING. The forge parser looks
    /// attributes up BY NAME, so an attribute it does not look for is not
    /// merely unused — it is invisible. Measured 2026-09-18:
    /// `sce:totallyMadeUpAttribute` generated with exit 0, and so did a
    /// conformance fixture carrying `sce:pre-transform="…"` that nothing
    /// has ever read, while its own comment told the reader the transform
    /// was applied. A typo behaves the same way: `sce:directon="out"`
    /// leaves the field at its default and says nothing. The author's
    /// sentence and the machine's behaviour part company silently, which
    /// is the one failure mode a generator must not have.
    ///
    /// `attr` and `known` are spelled as the document writes them — with
    /// the prefix it binds to the SCE namespace — so a suggestion is text
    /// that can stand where the unknown name stands. ⚠ The suggestions
    /// used to be bare (`direction`) beside a prefixed `actual`
    /// (`sce:directon`): applying one dropped the namespace, and the
    /// attribute became one nobody reads, silently at its default.
    #[error("{element}: unknown attribute {attr} (known: {})", crate::forge::error::joined_or_none(.known))]
    UnknownSceAttribute {
        element: String,
        attr: String,
        /// Suggestions — the known names closest to what was written, so
        /// the refusal answers "then what should I have typed".
        known: Vec<String>,
    },

    /// `sce:default-covers` names something that is not a variant of the
    /// field's declared value space.
    ///
    /// ⚠ WHY THIS IS A REFUSAL. The attribute exists to SILENCE a
    /// question (see [`crate::forge::coverage`]), so a name in it that
    /// means nothing is worse than no name at all: the author believes a
    /// value is accounted for, and the machine agrees with a claim about
    /// a value that does not exist. The likeliest cause is not a typo but
    /// DRIFT — the enum document is generated from a platform model, and
    /// a variant renamed upstream leaves the acknowledgement pointing at
    /// a name nobody declares any more. That is exactly the moment the
    /// author must look again.
    #[error(
        "field '{field}': sce:default-covers names '{name}', which is not a variant of {value_space} (declared: {})",
        .known.join(", ")
    )]
    DefaultCoversUnknownVariant {
        field: String,
        value_space: String,
        name: String,
        /// The value space's own variants, so the refusal answers "then
        /// what could I have written".
        known: Vec<String>,
    },

    /// `sce:default-covers` names a variant the document's own conditions
    /// test for, so the claim that it reaches the default is false.
    ///
    /// ⚠ WHY THIS IS A REFUSAL AND NOT A REPORT. The gap this surface
    /// reports on is legal — falling through to a default is ordinary,
    /// and `coverage` is deliberately exit-0 about it. A CLAIM is a
    /// different object: here the document states something untrue about
    /// itself, which is the same failure
    /// [`ValidationError::UnknownSceAttribute`] refuses — the author's
    /// sentence and the machine's behaviour parting company in silence.
    #[error(
        "field '{field}': sce:default-covers names '{name}', but this document tests for it, so it does not reach the default"
    )]
    DefaultCoversTestedVariant {
        field: String,
        value_space: String,
        name: String,
    },

    /// `sce:default-covers` on a field that has no value space to
    /// acknowledge — a non-enum type, or an output rather than an input.
    ///
    /// ⚠ Its own code rather than a share of
    /// `default-covers-unknown-variant`, although it is the same finding
    /// one level up. The repair is a different SHAPE: there is no name
    /// the author could have written instead, so the diagnostic offers a
    /// removal rather than candidates — and a code whose raises disagree
    /// about whether `fix` carries a candidate list cannot sit in one
    /// bucket of the non-overlap contract (SCE_ERROR_CONTRACT.md §3.2).
    ///
    /// ⚠⚠ Without this, the attribute would be parsed, ignored, and
    /// exit 0 — the invisible-attribute failure that
    /// [`ValidationError::UnknownSceAttribute`] exists to prevent, let
    /// back in by a name that IS on the roster.
    #[error(
        "field '{field}': sce:default-covers needs an enum-typed input to acknowledge; this field is {found}"
    )]
    DefaultCoversWithoutValueSpace {
        field: String,
        /// What the field is instead, as the author would recognise it —
        /// its `sce:type`, or `"an output"` when the type is fine and
        /// the direction is not.
        found: String,
    },

    /// The sce:kind value is not recognised or supported.
    #[error("unsupported sce:kind value: '{0}'")]
    UnsupportedKind(String),

    /// An `sce:kind` on a statechart's `<data>` element that cannot be a
    /// kind declared in place.
    ///
    /// ⚠ TWO REASONS, ONE REPAIR, AND THAT IS WHY THEY SHARE A CODE. The
    /// value is either not a kind at all or a kind that keeps state, and
    /// either way the author picks from the four this site admits. The
    /// general `UnsupportedKind` offers every kind, which at an inline
    /// site proposes fourteen edits that would be refused again.
    ///
    /// ⚠⚠ Until 2026-09-22 neither reason was reported: both fell
    /// through to "this `<data>` is an ordinary variable", so a document
    /// that opted into a kind got a datamodel variable with the same id
    /// and the guard reading it answered from the datamodel instead.
    #[error("sce:kind '{value}' cannot be declared inline: {why}")]
    KindNotInlineEligible {
        /// The `sce:kind` the document wrote.
        value: String,
        /// Which of the two it is, as the author would recognise it.
        why: String,
    },

    /// A name, key, or state id appears more than once.
    /// e.g. "duplicate state id: 'armed'"
    #[error("{kind}: duplicate {what}: '{id}'")]
    DuplicateId {
        kind: ForgeKind,
        what: String,
        id: String,
    },

    /// An identifier-bearing attribute whose value is not an XML Name.
    ///
    /// W3C SCXML types `id` as an XML Schema `ID` and `target` / `initial`
    /// as `IDREF(S)` (§3.3.1, §3.4.1, §3.7.1, §3.13), and the value does not
    /// stay in the document — it becomes a code identifier in every backend
    /// SCE emits. Raised by [`crate::scxml_identifier::reject_malformed`],
    /// which sweeps the parsed tree; that module's header states which
    /// attributes are covered and what SCE narrows against W3C.
    #[error(
        "<{element} {attr}=\"{value}\">: '{token}' is not a valid {expected} \
         — an identifier starts with a letter or '_' and continues with \
         letters, digits, '_' or '-', with '.' separating tokens"
    )]
    MalformedIdentifier {
        element: String,
        attr: String,
        value: String,
        token: String,
        expected: &'static str,
    },

    /// A name the generated code spells verbatim — an `sce:` element's
    /// field, alias, variant or variable, a forge document's `<data id>` —
    /// that is not a code identifier.
    ///
    /// Separate from [`ValidationError::MalformedIdentifier`] because the
    /// rule is SCE's, not W3C's, and narrower: an XML Name admits `-` and
    /// `.`, both operators in every target language and in the forge
    /// expression language. Raised by
    /// [`crate::scxml_identifier::reject_malformed`]; that module's header
    /// states which attributes are covered.
    ///
    /// A variable of a `datamodel="sce-static"` statechart is held to a
    /// narrower production (`scxml_identifier::Grammar::VariableIdentifier`),
    /// and the message states that one's rule.
    #[error(
        "{}",
        malformed_code_identifier_message(element, attr, value, token, expected)
    )]
    MalformedCodeIdentifier {
        element: String,
        attr: String,
        value: String,
        token: String,
        expected: &'static str,
    },

    /// A code identifier that is a word some target language reserves, as
    /// that language spells it — `override` is a Rust keyword, `pass` a
    /// Python one, `auto` a C++ one, and a variant `self` is Rust's `Self`.
    ///
    /// The same narrowing as [`ValidationError::MalformedCodeIdentifier`], one
    /// step further: a name one backend cannot declare is refused for every
    /// backend at once, on the attribute's own line, rather than surfacing as
    /// a compiler error in generated code for one of them. A statechart's
    /// `<data id>` is not held to this — it names a W3C data-model location,
    /// and its reader is escaped instead (`reader_names`).
    ///
    /// The Interpreter is asked with the backends, of the ECMAScript document
    /// it runs (`reader_names::ECMASCRIPT`): `language` is then that name and
    /// no backend's.
    #[error(
        "{}",
        reserved_code_identifier_message(element, attr, value, spelled, language, *reason)
    )]
    ReservedCodeIdentifier {
        element: String,
        attr: String,
        value: String,
        /// How `language` spells `value` — the word it reserves. The same as
        /// `value` when the backend emits the name as written.
        spelled: String,
        language: &'static str,
        /// Why the generated code cannot declare `spelled` when it is neither a
        /// word `language` reserves nor a name a generated Python class keeps
        /// for itself, whose reasons the message finds by itself: the clause
        /// the message gives after the name. A parameter of a repeated
        /// content-line property spelled as the member its line record holds
        /// the line's value by is one
        /// (`scxml_identifier::line_record_member`).
        reason: Option<&'static str>,
    },

    /// Two names a forge document declares that a backend spells as one, so
    /// the generated code would declare one parameter, field or method twice
    /// — `minRpm` beside `min_rpm`, which Rust, C11 and Python write
    /// `min_rpm`.
    ///
    /// The same narrowing as [`ValidationError::ReservedCodeIdentifier`]: a
    /// pair one backend cannot declare is refused for every backend at once,
    /// on the later declaration's own attribute, rather than surfacing as a
    /// compiler error, or as a value silently read into the wrong variable,
    /// in the generated code of one of them. Raised by
    /// [`crate::forge::declared_names::reject_colliding`], whose header
    /// states which declarations are compared and where they share a
    /// namespace.
    #[error(
        "{}",
        crate::forge::declared_names::colliding_code_identifier_message(
            element, attr, value, noun, other, other_noun, spellings
        )
    )]
    CollidingCodeIdentifier {
        element: String,
        attr: String,
        /// The later declaration, as the document spells it — where the record
        /// is placed.
        value: String,
        /// What the later declaration is: `codec member`, `flag`, `data id`.
        noun: &'static str,
        /// The earlier declaration it collides with.
        other: String,
        other_noun: &'static str,
        /// `(backend, spelling)` for every backend that spells the two as
        /// one, in [`crate::language::Language::ALL`] order.
        spellings: Vec<(&'static str, String)>,
    },

    /// docs/adr/0213, D9: a name that snake_case, camelCase or PascalCase
    /// spells as an earlier name of its kind (`count_max` beside `countMax`,
    /// two variables of one machine), or as no name at all (`__`).
    ///
    /// Unlike [`ValidationError::CollidingCodeIdentifier`] it names no backend
    /// and is read off none: the three folds are the document language's, so
    /// the refusal is the same for `check --lint` and for every `--language`,
    /// and stays the same when a backend changes how it spells a name. Raised
    /// by [`crate::name_folds::reject_folded`], whose `KINDS` are the names
    /// held.
    ///
    /// Wire code: `validation/folded-code-identifier`.
    #[error(
        "{}",
        crate::name_folds::folded_code_identifier_message(
            element, attr, value, noun, other.as_deref(), fold, spelled
        )
    )]
    FoldedCodeIdentifier {
        element: String,
        attr: String,
        /// The later declaration, as the document spells it: where the record
        /// is placed.
        value: String,
        /// What the declaration is: `variable`, `host action`.
        noun: &'static str,
        /// The earlier name of its kind the fold spells the same; `None` for
        /// a name the fold leaves no name of.
        other: Option<String>,
        /// The fold, as a message names it: `snake_case`.
        fold: &'static str,
        /// The name as that fold spells it.
        spelled: String,
    },

    /// An `event` attribute whose descriptor is not a legal token sequence.
    ///
    /// Separate from [`ValidationError::MalformedIdentifier`] because W3C
    /// gives it a different clause (§3.12.1) and a genuinely different
    /// grammar: an event token may begin with a digit, an XML Name may not.
    /// A consumer branching on the wire code therefore learns which of the
    /// two rules it broke.
    #[error(
        "<{element} {attr}=\"{value}\">: '{token}' is not a valid {expected} \
         — a token starts with a letter, digit or '_' and continues with \
         letters, digits, '_' or '-', with '.' separating tokens"
    )]
    EventNameGrammar {
        element: String,
        attr: String,
        value: String,
        token: String,
        expected: &'static str,
    },

    /// Duplicate `<sce:context id="...">` declaration. Orthogonal to
    /// `DuplicateId` because `<sce:context>` is a document-wide
    /// extension scope that can appear in any forge kind (a codec, a
    /// procedure, a statechart) — keying its duplicate signal by
    /// `ForgeKind` would be a semantic lie, so it gets its own variant.
    #[error("duplicate <sce:context id=\"{id}\"> declaration")]
    DuplicateContextObject { id: String },

    /// `<sce:context id="...">` names an identifier that collides with
    /// a type alias the C++ codegen emits on the generated state-machine
    /// class — e.g. `id="policy"` would generate `using PolicyType = ...`
    /// alongside the pre-existing `using PolicyType = <PolicyInstance>;`.
    /// Rejected at parse time so the collision never reaches template
    /// rendering or C++ compilation. `reserved` carries the closed list
    /// of disallowed names so the message can quote it without
    /// duplicating the source of truth.
    #[error(
        "<sce:context id=\"{id}\"> uses reserved name; rename to any identifier not in: {}",
        reserved.join(", ")
    )]
    ReservedContextId {
        id: String,
        reserved: &'static [&'static str],
    },

    /// A required collection (fields, entries, states, …) is empty.
    /// e.g. "Codec kind requires at least one field with byte layout"
    #[error("{kind} kind requires at least one {what}")]
    EmptyCollection { kind: ForgeKind, what: String },

    /// A count doesn't match the expected value.
    /// e.g. "Linear interpolation: value count (5) must match axis breakpoints (4)"
    #[error("{kind}: {detail}")]
    CountMismatch { kind: ForgeKind, detail: String },

    /// Attributes that cannot coexist on the same element.
    /// e.g. "sce:on-miss='error' is incompatible with sce:default"
    #[error("{element}: {detail}")]
    IncompatibleAttributes { element: String, detail: String },

    /// Native-code blocks (`<cpp>`, `<kt>`, `cpp:`/`kt:` conditions)
    /// reference external objects but the document carries no
    /// matching `<sce:context>` declaration. `site` names the offending
    /// surface ("cpp: condition", "kt: condition", "`<cpp>` action",
    /// "`<kt>` action") so consumers can route the repair at the generator
    /// that owns that site; `detail` carries the offending expression.
    #[error("{site}: {detail}")]
    MissingContext { site: String, detail: String },

    /// A reference (target, initial state, …) doesn't resolve.
    /// e.g. "Initial state 'armed' does not match any state"
    ///
    /// `available` is the list itself, not a joined string: the wire
    /// offers it as candidates, and splitting a joined list back apart is
    /// how a candidate containing the separator would come out as two.
    #[error("{kind}: {name} does not match any {what} (available: {})", .available.join(", "))]
    InvalidReference {
        kind: ForgeKind,
        name: String,
        what: String,
        available: Vec<String>,
    },

    /// A direction value is invalid for the context.
    /// e.g. "Transform kind does not support 'internal' direction"
    #[error("{kind} kind does not support '{direction}' direction{}", if field.is_empty() { String::new() } else { format!(" (field '{field}')") })]
    InvalidDirection {
        kind: ForgeKind,
        direction: String,
        field: String,
    },

    /// Numeric parsing failure on an attribute value.
    /// e.g. "Invalid sce:byte value '0xZZ' on field 'crc'"
    #[error("invalid {attr} value '{value}' on {element}: {detail}")]
    NumericParse {
        element: String,
        attr: String,
        value: String,
        detail: String,
    },

    /// An attribute value must not be empty.
    /// e.g. "<sce:helper> 'name' attribute must not be empty"
    #[error("{element} '{attr}' attribute must not be empty")]
    EmptyValue { element: String, attr: String },

    /// Only one instance of a specific attribute is allowed.
    /// e.g. "Only one sce:plausibility attribute allowed"
    #[error("only one {attr} attribute allowed per {kind} kind")]
    SingletonViolation { kind: ForgeKind, attr: String },

    /// At least one of the listed attributes must be present.
    /// e.g. "`<cancel>` must have at least one of: sendid, sendidexpr"
    #[error("{element} must have at least one of: {}", alternatives.join(", "))]
    RequireEither {
        element: String,
        alternatives: Vec<String>,
    },

    /// A document reached a pipeline that cannot process its `sce:kind`.
    ///
    /// Both directions are real and they are not symmetric in the
    /// message: a statechart handed to the forge pipeline and a forge
    /// kind handed to the SCXML pipeline are different repairs. The
    /// refusing pipeline is therefore carried rather than implied — the
    /// message named "the forge pipeline" unconditionally while only
    /// one caller could produce it, so the other direction had no way
    /// to say what it was.
    #[error("{kind} kind cannot be processed by the {pipeline} pipeline")]
    WrongPipeline {
        kind: ForgeKind,
        /// The pipeline that refused the document, not the one it belongs to.
        pipeline: crate::pipeline::Pipeline,
    },

    /// Statechart uses features the static AOT generator cannot
    /// express (`<invoke srcexpr=...>`, missing initial state,
    /// `_event` metadata, …). `reason` carries which specific blocker
    /// the analyzer detected so consumers know whether to rewrite the
    /// document (missing initial) or accept the Interpreter fallback
    /// (dynamic invoke).
    #[error("cannot generate static code for '{name}': {reason}")]
    DynamicFeatures { name: String, reason: String },

    /// §scxml-G-7 — a `<sce:action>` Custom Action Element appears
    /// somewhere v1 does not support: anywhere other than a direct
    /// `<transition>` child (e.g. `<onentry>`, `<onexit>`, an initial
    /// transition, or nested inside `<if>` / `<foreach>`).
    #[error("<sce:action name=\"{name}\">: {detail}")]
    NativeActionPlacement { name: String, detail: String },

    /// A host-run `<invoke>`'s typed interface (`sce:request` /
    /// `sce:result`) cannot be established: the attribute sits on an
    /// invoke SCE runs itself, the invoke has no `id` to name its typed
    /// methods after, or the alias names no imported event schema.
    #[error("<invoke id=\"{invoke_id}\" sce:{attr}=\"{alias}\">: {detail}")]
    TypedInvokeSchema {
        invoke_id: String,
        attr: String,
        alias: String,
        detail: String,
    },

    /// A typed host-run `<invoke>`'s request does not match the schema
    /// `sce:request` names: a `<param>` the schema lacks, a field no
    /// `<param>` supplies, a name given twice, or a `namelist` /
    /// `<content>` beside the typed request.
    #[error("<invoke id=\"{invoke_id}\" sce:request=\"{alias}\">: {detail}")]
    TypedInvokeRequest {
        invoke_id: String,
        alias: String,
        detail: String,
        observed: String,
    },

    /// docs/adr/0193, D6: a `<param>` of a field the request record marks
    /// `sce:sensitivity="secret"` (a password, a derivation's input keying
    /// material, a key's material) gives a value that is neither a read of a
    /// place whose last step is a field an event schema marks secret nor the
    /// empty literal, so the secret would reach its host as a value of no mark:
    /// a literal of it, or a variable a `<log>` writes in the clear. `field`
    /// is the request's field and `expr` the value as written, the record's
    /// `actual`.
    #[error(
        "<invoke id=\"{invoke_id}\" sce:request=\"{alias}\">: <param name=\"{field}\"> gives \
         `{expr}`, and '{field}' is a field the request marks secret: give it a read of a \
         field an event schema marks sce:sensitivity=\"secret\" (keep the value in a field of a \
         record whose schema marks it), or the empty value ''"
    )]
    SecretRequestFieldUnmarked {
        invoke_id: String,
        alias: String,
        field: String,
        expr: String,
    },

    /// docs/adr/0087, section 2.1: a `<sce:lift>` whose `location` is not a
    /// variable of `record:R` or `optional<record:R>`, `R` the document its
    /// `schema` names, or whose `refusal` is not a variable of
    /// `optional<record:L>`, `L` the document `sce:std/lift/refusal.scxml`.
    /// `attr` is the attribute (`location` or `refusal`) and `value` the name
    /// it holds, which is the record's `actual`; `detail` says what the name is
    /// and what it must be.
    #[error("<sce:lift {attr}=\"{value}\">: {detail}")]
    LiftLocation {
        attr: String,
        value: String,
        detail: String,
    },

    /// docs/adr/0087, section 2.1: a `<sce:lift>` whose `text` is not the name
    /// of a `string[N]` value (a variable, a field of a record variable, a field
    /// of the payload of the transition's event), or names an optional one the
    /// build has not proven present. `text` is the attribute as written, the
    /// record's `actual`.
    #[error("<sce:lift text=\"{text}\">: {detail}")]
    LiftText { text: String, detail: String },

    /// docs/adr/0087, section 2.4: a schema whose longest strict RFC 6901
    /// pointer to a place it declares is longer than the bound of the refusal
    /// record's `path`, so a refusal of a text read as it could not name its
    /// place whole. `pointer` is that pointer, the record's `actual`, and
    /// `length` its length in bytes.
    ///
    /// `element` is the statement whose refusal it is, `sce:lift` or
    /// `sce:print`: every refusal of a lift names a place of the schema, and a
    /// refusal of a print a place of a float (docs/adr/0185, D6). `attr` is
    /// the attribute that names what the text is read or printed by, `schema`,
    /// or `codec` for a lift by a text codec (docs/adr/0163, D12), whose
    /// pointers name places of the type the codec reads; `schema` holds the
    /// name it holds.
    #[error(
        "<{element} {attr}=\"{schema}\">: the longest pointer a refusal of it names is \
         `{pointer}`, {length} bytes, past the {bound} bytes the refusal record's path holds \
         (string[lift_path={bound}]): raise the bound with --limit lift_path=N, or shorten \
         the names on the way to that place"
    )]
    LiftPathBound {
        element: &'static str,
        attr: &'static str,
        schema: String,
        pointer: String,
        length: u64,
        bound: u32,
    },

    /// docs/adr/0185, D6: a `<sce:print>` whose `location` is not a variable of
    /// `string[N]` or a `string[N]` field of a record variable that is never
    /// absent, or whose `refusal` is not a variable of `optional<record:L>`,
    /// `L` the document `sce:std/lift/refusal.scxml`, or names a place the
    /// statement reads or writes besides. `attr` is the attribute and `value`
    /// the name it holds, which is the record's `actual`; `detail` says what the
    /// name is and what it must be.
    #[error("<sce:print {attr}=\"{value}\">: {detail}")]
    PrintLocation {
        attr: String,
        value: String,
        detail: String,
    },

    /// docs/adr/0185, D4: a `<sce:print>` that names a `refusal` where the build
    /// proves the print total (its longest text within the location's bound and
    /// no float in the type), or names none where it does not. `attr` is the
    /// attribute the refusal is placed on, `refusal` or `schema`, and `value`
    /// the name it holds, the record's `actual`; `detail` names the longest
    /// text and the bound, or the place of a float.
    #[error("<sce:print {attr}=\"{value}\">: {detail}")]
    PrintRefusal {
        attr: String,
        value: String,
        detail: String,
    },

    /// docs/adr/0086, section 15.2: a list's lower count past its bound, as
    /// written (`list<uint8>[4..3]`) or after a build's `--limit` moved the
    /// bound below it, so the type has no value. `value` is the type as the
    /// document spells it, the record's `actual`; `rule` says which count and
    /// which bound. No fix: which of the two numbers to change is the
    /// author's choice.
    #[error("{element}: {attr} '{value}' has no value: {rule}")]
    LowerCountPastBound {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0086, sections 15.2, 15.7 and 15.8: a lower count where
    /// nothing reads it, on a string or bytes, in a variable's or an algorithm
    /// slot's type, or on a list a later revision adds. `value` is the type as
    /// the document spells it, the record's `actual`, and `to` the same text
    /// with every lower count removed, the one type that keeps everything else
    /// the declaration says: the record's `replace_with`.
    #[error("{element}: {attr} '{value}' states a lower count nothing reads: {rule}")]
    LowerCountMisplaced {
        element: String,
        attr: String,
        value: String,
        rule: String,
        to: String,
    },

    /// docs/adr/0087, section 3.1: a hole of a text template that breaks a
    /// rule of holes — a type whose text is not the same on every backend,
    /// `sce:trust` missing on a text hole or written on another, a hole
    /// declared twice or never put — or a `<sce:put>` naming no hole. `template`
    /// is the document's name, `hole` the id the rule is broken at (the
    /// record's `actual`), and `detail` says what it is and what it must be.
    ///
    /// Wire code: `validation/text-template-hole`.
    #[error("text-template '{template}', hole '{hole}': {detail}")]
    TextTemplateHole {
        template: String,
        hole: String,
        detail: String,
    },

    /// docs/adr/0087, section 3.1: a text template's fence that breaks a rule
    /// of fences — an untrusted hole with no fence, a fence with no untrusted
    /// hole, a second fence, or a marker that is empty, longer than 32 bytes,
    /// not printable ASCII, inside the other, or in the template's own text.
    /// `marker` is the marker the rule is broken at, empty where the rule
    /// is about the fence as a whole.
    ///
    /// Wire code: `validation/text-template-fence`.
    #[error("text-template '{template}': {detail}")]
    TextTemplateFence {
        template: String,
        marker: String,
        detail: String,
    },

    /// docs/adr/0087, section 3.1, item 6: a `<sce:render>` whose `<sce:set>`
    /// children do not give each hole of its template once, or give one a
    /// value that does not fit it. `hole` is the name the rule is broken at
    /// (the record's `actual`).
    ///
    /// Wire code: `validation/render-holes`.
    #[error("<sce:render template=\"{template}\">, hole '{hole}': {detail}")]
    RenderHoles {
        template: String,
        hole: String,
        detail: String,
    },

    /// docs/adr/0087, section 3.1, item 6: a `<sce:render>` whose `location`
    /// holds fewer bytes than the longest text its template renders, so a
    /// rendering could not be held whole.
    ///
    /// Wire code: `validation/render-bound`.
    #[error(
        "<sce:render template=\"{template}\" location=\"{location}\">: {location} holds at most \
         {bound} bytes, and the template renders a text of up to {max_len} bytes (its MAX_LEN): \
         declare {location} with a bound of at least {max_len}, or shorten a hole"
    )]
    RenderBound {
        template: String,
        location: String,
        bound: u32,
        max_len: u64,
    },

    /// docs/adr/0092, section 1.1: the cases of a union document and the
    /// variants of its tag's enum are not one to one — a variant with no case,
    /// a case naming no variant, a variant given two cases — or the union
    /// declares no case, or every case is empty, which makes the union its
    /// enum. `document` is the union document's name, `variant` the first
    /// variant the rule is broken at that the document writes (the record's
    /// `actual`, empty where the rule is about the cases as a whole or the
    /// variant is written only in the enum, as a variant with no case is), and
    /// `detail` names each.
    ///
    /// Wire code: `validation/union-cases`.
    #[error("union '{document}': {detail}")]
    UnionCases {
        document: String,
        variant: String,
        detail: String,
    },

    /// docs/adr/0092, section 1.1: a case's record declares a field whose
    /// `id` is the key the union's tag is written under, so the field and the
    /// tag would stand under one key of one object.
    ///
    /// Wire code: `validation/union-tag-collision`.
    #[error(
        "union '{document}', case '{case}': the record '{record}' declares the field \
         '{field}', the key the union's tag is written under — the tag and a case's fields \
         stand beside each other in one object, so no case's record declares the tag's key: \
         rename the field or the tag"
    )]
    UnionTagCollision {
        document: String,
        case: String,
        record: String,
        field: String,
    },

    /// docs/adr/0164, D2: a member of an inductive document that lies on no
    /// cycle of the document: it names no member through which it is named
    /// again, so it is no recursive type, and is an event schema or a union of
    /// its own. One fact has one spelling.
    ///
    /// Wire code: `inductive/member-not-recursive`.
    #[error(
        "inductive '{document}', member '{member}': no member of the document names it again \
         through the members it names, so it is no recursive type: declare it an event schema \
         or a union of its own (docs/adr/0164, D2)"
    )]
    InductiveMemberNotRecursive { document: String, member: String },

    /// docs/adr/0164, D2: a member of an inductive document with no finite
    /// value, the least fixed point of its document leaving it out. `field`
    /// names what cannot be filled: a record member's field, or every case of a
    /// union member.
    ///
    /// Wire code: `inductive/uninhabited`.
    #[error(
        "inductive '{document}', member '{member}': {field} cannot hold a finite value, so the \
         member has none and its type no value (docs/adr/0164, D2): a tree ends where a field \
         is optional, a list may be empty or a union has a case that holds no member"
    )]
    InductiveUninhabited {
        document: String,
        member: String,
        field: String,
    },

    /// docs/adr/0164, D2: two members of one inductive document of one name,
    /// or a member named as an alias the document imports. `taken_by` says
    /// which.
    ///
    /// Wire code: `inductive/member-name-taken`.
    #[error(
        "inductive '{document}': the member name '{member}' is taken by {taken_by}: a member's \
         name is unique in its document and is no alias the document imports (docs/adr/0164, D2)"
    )]
    InductiveMemberNameTaken {
        document: String,
        member: String,
        taken_by: String,
    },

    /// docs/adr/0164, D3: a use of a member of an inductive document whose
    /// node bound is below the member's least value, or whose depth bound is
    /// below its least depth (`unit` says which: `nodes` or `levels`), as
    /// written or after a build moved it by name, so the type has no value.
    /// `element` is the position, `value` the type as it stands there and
    /// `member` the member's lineage.
    ///
    /// Wire code: `inductive/bound-below-least-value`.
    #[error(
        "{element}: `{value}` bounds a value of the member '{member}' at {bound} {unit}, and its \
         smallest value holds {least} {unit}: the type has no value (docs/adr/0164, D3); raise \
         the bound to at least {least}"
    )]
    InductiveBoundBelowLeastValue {
        element: String,
        value: String,
        member: String,
        unit: String,
        bound: u32,
        least: u64,
    },

    /// docs/adr/0170, D1 and its amendment of order step 2, item 2: a type a
    /// seam's field, parameter or result does not take. A seam's every value
    /// is of a bounded type, so its contract module is finite; a handle stands
    /// in a world call's parameters and result alone. `written` is the type as
    /// the document writes it, `admitted` the forms the place takes.
    ///
    /// Wire code: `validation/seam-type-unbounded`.
    #[error(
        "{element}: `{written}` is no type a seam takes here: every value a seam holds or passes \
         is of a bounded type, so its contract module is finite (docs/adr/0170, D1); the types \
         admitted here are {}",
        .admitted.join(", ")
    )]
    SeamTypeUnbounded {
        element: String,
        written: String,
        admitted: Vec<String>,
    },

    /// docs/adr/0170, the amendment of order step 2, item 4: a name a seam's
    /// contract would read two ways. A parameter or a field named `result`,
    /// `world` or `old`, two names of one scope alike, and a handle and a
    /// field of one name. `taken_by` says what holds the name already.
    ///
    /// Wire code: `validation/seam-name-taken`.
    #[error(
        "{element}: the name '{name}' is taken by {taken_by}: a name a seam's contract reads \
         stands for one thing in its scope, and `result`, `world` and `old` are the contract's \
         own (docs/adr/0170, D1)"
    )]
    SeamNameTaken {
        element: String,
        name: String,
        taken_by: String,
    },

    /// docs/adr/0170, the amendment of order step 2, item 6: a declared
    /// failure that names no variant of its operation's result. `result` is
    /// the result's type as written, or `none` for an operation that answers
    /// nothing.
    ///
    /// Wire code: `validation/seam-outcome-undeclared`.
    #[error(
        "{element}: the declared failure '{outcome}' is no variant of the result `{result}`: a \
         failure is an outcome of the result's enumeration that the caller handles \
         (docs/adr/0170, D1)"
    )]
    SeamOutcomeUndeclared {
        element: String,
        outcome: String,
        result: String,
    },

    /// docs/adr/0170, the amendment of order step 2, item 6: an init whose
    /// result leaves no variant, or more than one, that is no declared
    /// failure. `successes` lists those variants, or reads `none`.
    ///
    /// Wire code: `validation/seam-init-success`.
    #[error(
        "seam '{document}': the init's result `{result}` leaves {successes} as its success: the \
         variants of an init's result but one are declared failures, and that one is the success \
         the generated `init` returns its state for (docs/adr/0170, D1); declare every other \
         variant with <sce:fails outcome>"
    )]
    SeamInitSuccess {
        document: String,
        result: String,
        successes: String,
    },

    /// docs/adr/0170, the amendment of order step 6, items 3 and 8: a call of
    /// a seam's operation a statechart writes that the operation does not
    /// admit, judged against its signature where it is written. `construct`
    /// names the call as written, `observed` the token the refusal is about,
    /// and `detail` what the operation admits.
    ///
    /// Wire code: `validation/seam-call`.
    #[error(
        "{construct}: {detail}; a call of a seam is judged against the operation's signature \
         (docs/adr/0170, the amendment of order step 6)"
    )]
    SeamCall {
        construct: String,
        observed: String,
        detail: String,
    },

    /// docs/adr/0170, the amendment for the first seam written above another,
    /// item 2: seams whose imports make a cycle, a seam below itself through a
    /// chain of seams. A layer is defined by what lies under it, and a cycle of
    /// layers has no bottom. `cycle` names each document of the cycle by the
    /// `src` that reached it, starting and ending with the same one.
    ///
    /// Wire code: `validation/seam-below-cycle`.
    #[error(
        "the seams below one another make a cycle: {}; a seam is defined by the seams below \
         it, and a cycle of them has no bottom (docs/adr/0170, the amendment for the first \
         seam written above another, item 2); drop one of the imports",
        .cycle.join(" → ")
    )]
    SeamBelowCycle {
        /// The cycle in the order the imports reach it, each document by the
        /// `src` that reached it. Length >= 2 by construction.
        cycle: Vec<String>,
    },

    /// docs/adr/0170, the amendment that states the frame, item 4: a frame
    /// that names no field in the scope of its element. A field neither the
    /// abstract state nor, as `world.<field>`, the world state declares; a
    /// `world.` field of a seam that declares no world state; a field of a seam
    /// below that seam does not declare, or of an alias no seam import names;
    /// a field of the abstract state in the frame of the init or of a world
    /// call. `reason` says which.
    ///
    /// Wire code: `validation/seam-modifies-undeclared`.
    #[error(
        "{element}: the frame names `{field}`, which is no field it may change: {reason}; a \
         frame names the fields its element may change as its contracts read them \
         (docs/adr/0170, D1)"
    )]
    SeamModifiesUndeclared {
        element: String,
        field: String,
        reason: String,
    },

    /// docs/adr/0170, the amendment that states the frame, item 4: a frame
    /// that names what is no field: `old(...)`, `result`, a parameter, a part
    /// of a field, or any other expression. `reason` says which.
    ///
    /// Wire code: `validation/seam-modifies-not-a-field`.
    #[error(
        "{element}: the frame names `{field}`, which is no field: {reason}; a frame lists \
         whole fields, each by the name its contracts read it by (docs/adr/0170, D1)"
    )]
    SeamModifiesNotAField {
        element: String,
        field: String,
        reason: String,
    },

    /// docs/adr/0170, the amendment that states the frame, item 4: a field one
    /// frame lists twice.
    ///
    /// Wire code: `validation/seam-modifies-repeated`.
    #[error(
        "{element}: the frame lists `{field}` twice: a frame lists each field its element may \
         change once (docs/adr/0170, D1)"
    )]
    SeamModifiesRepeated { element: String, field: String },

    /// docs/adr/0177, D2: a tensor graph that declares TOSA's floating-point
    /// profile, or writes a data type of it, whose compliance is a tolerance.
    /// `written` is what the document writes.
    ///
    /// Wire code: `tensor-graph/profile-not-admitted`.
    #[error(
        "{element}: '{written}' is of TOSA's floating-point profile, whose compliance is a \
         tolerance; a tensor graph is of the integer profile PRO-INT, whose every operation is \
         exact, and a floating-point model enters SCE quantized to it (docs/adr/0177, D2)"
    )]
    TensorGraphProfileNotAdmitted { element: String, written: String },

    /// docs/adr/0177, D2: a tensor graph that writes a data type, an operator
    /// or a rounding mode of an experimental extension of TOSA. `written` is
    /// what the document writes, `extension` the extension it is of.
    ///
    /// Wire code: `tensor-graph/extension-not-admitted`.
    #[error(
        "{element}: '{written}' is of {extension}, an experimental extension of TOSA whose \
         compatibility is not guaranteed, which a tensor graph does not admit until its status \
         is Complete (docs/adr/0177, D2)"
    )]
    TensorGraphExtensionNotAdmitted {
        element: String,
        written: String,
        extension: String,
    },

    /// docs/adr/0177, D4: an operator the accepted set of a tensor graph does
    /// not hold, an operator of TOSA not admitted yet or a name TOSA does not
    /// define. `admitted` is the accepted set, in the order its refusal names
    /// it.
    ///
    /// Wire code: `tensor-graph/operator-not-admitted`.
    #[error(
        "{element}: '{operator}' is not an operator a tensor graph admits (expected: {}); the \
         accepted set grows one operator of PRO-INT at a time, and an operator outside it is \
         never lowered approximately (docs/adr/0177, D4)",
        .admitted.join(", ")
    )]
    TensorGraphOperatorNotAdmitted {
        element: String,
        operator: String,
        admitted: Vec<String>,
    },

    /// docs/adr/0177, D5: a value of a tensor graph defined twice, by two
    /// operators, by two inputs, or by an input and an operator.
    ///
    /// Wire code: `tensor-graph/value-redefined`.
    #[error(
        "{element}: the value '{value}' is defined twice; every value of a tensor graph is \
         defined once, by one input or by one operator (docs/adr/0177, D5)"
    )]
    TensorGraphValueRedefined { element: String, value: String },

    /// docs/adr/0177, D5: an operator that reads a value no input and no
    /// operator above it defines, which is a use before its definition or a
    /// cycle, or a graph output that names no value an operator defines.
    ///
    /// Wire code: `tensor-graph/graph-not-acyclic`.
    #[error(
        "{element}: '{value}' is no value defined above it; an operator reads only the graph's \
         inputs and the outputs of the operators above it, and a graph output names the output \
         of an operator, so the graph has no cycle (docs/adr/0177, D5)"
    )]
    TensorGraphNotAcyclic { element: String, value: String },

    /// docs/adr/0177, D5: an operator whose arguments its argument table or
    /// its supported data types do not admit, or for which an `ERROR_IF` holds
    /// or a `LEVEL_CHECK` fails, judged from the arguments' types, its
    /// attributes and its compile time constants; or a graph output of
    /// another type or shape than the value it names. `condition` names the
    /// operator, the kind of condition and the condition as TOSA writes it.
    ///
    /// Wire code: `tensor-graph/shape-mismatch`.
    #[error("{element}: TOSA refuses it, {condition}; the graph is not valid (docs/adr/0177, D5)")]
    TensorGraphShapeMismatch { element: String, condition: String },

    /// docs/adr/0177, D5: a constant whose file's bytes do not hash to the
    /// SHA-256 the document declares for it. `path` is the file as the
    /// document names it.
    ///
    /// Wire code: `tensor-graph/constant-digest-mismatch`.
    #[error(
        "{element}: the bytes of '{path}' hash to sha256 {computed}, not to the {declared} the \
         document declares; a constant's file is the one its digest names (docs/adr/0177, D5)"
    )]
    TensorGraphConstantDigestMismatch {
        element: String,
        path: String,
        declared: String,
        computed: String,
    },

    /// docs/adr/0177, D5: an input PRO-INT makes a compile time constant that
    /// reads a value no CONST defines, or a `shape_t` one that reads a value
    /// no CONST_SHAPE defines; `definer` names the operator that is to
    /// define it.
    ///
    /// Wire code: `tensor-graph/argument-not-constant`.
    #[error(
        "{element}: {argument} reads '{value}', which no {definer} defines; PRO-INT makes \
         {argument} a compile time constant, which a conformant graph connects to the output \
         of a {definer} (docs/adr/0177, D5)"
    )]
    TensorGraphArgumentNotConstant {
        element: String,
        argument: String,
        value: String,
        definer: String,
    },

    /// docs/adr/0177, D2 and D7: an operator of a tensor graph with a
    /// `REQUIRE` that the bounds of the values it reads, over every input of
    /// the graph's domain, do not show to hold, so the graph may compute a
    /// result TOSA leaves unpredictable. `condition` names the operator and the
    /// condition as TOSA writes it; `witness` is an input on which it fails,
    /// where a search of the extreme inputs finds one.
    ///
    /// Wire code: `tensor-graph/unpredictable-reachable`.
    #[error(
        "{element}: {condition} is not shown to hold for every input of the graph's domain{}; a \
         tensor graph is a total function on its domain, the values each input's <sce:requires> \
         admits and every value of its data type where it writes none, so no REQUIRE of its \
         operators fails there (docs/adr/0177, D2 and D7)",
        .witness.as_ref().map_or_else(String::new, |input| format!(", and it fails for {input}"))
    )]
    TensorGraphUnpredictableReachable {
        element: String,
        condition: String,
        witness: Option<String>,
    },

    /// docs/adr/0158, D2 and D3: a message catalog whose messages, with the
    /// ones it inherits, and the cases of its message set are not one to one,
    /// whose message set is an open enum, whose language is no canonical
    /// language identifier, or whose message set has another catalog of its
    /// language; or one that imports a catalog its language does not inherit
    /// from. `subject` is what the refusal is about: a case, the message set,
    /// the language as written, or a catalog.
    ///
    /// Wire code: `validation/message-catalog`.
    #[error("message catalog '{catalog}' in '{language}': {detail} (docs/adr/0158, D1 to D3)")]
    MessageCatalog {
        catalog: String,
        language: String,
        subject: String,
        detail: String,
    },

    /// docs/adr/0158, D3: a message of a catalog that is none of MessageFormat 2
    /// (UTS #35 Part 9), or holds markup. `error` is the name the
    /// specification gives what is wrong.
    ///
    /// Wire code: `validation/message-syntax`.
    #[error(
        "message catalog '{catalog}' in '{language}', the message of '{case}': {detail} \
         (docs/adr/0158, D3)"
    )]
    MessageSyntax {
        catalog: String,
        language: String,
        case: String,
        error: String,
        detail: String,
    },

    /// docs/adr/0158, D3 and D4: a message of a catalog that reads a variable
    /// its case does not have, applies a function or an option the registry
    /// does not hold or to a type it does not take, or has a key its selector
    /// can never choose. `subject` is what the message writes that is refused.
    ///
    /// Wire code: `validation/message-argument`.
    #[error(
        "message catalog '{catalog}' in '{language}', the message of '{case}': {detail} \
         (docs/adr/0158, D3 and D4)"
    )]
    MessageArgument {
        catalog: String,
        language: String,
        case: String,
        subject: String,
        detail: String,
    },

    /// docs/adr/0151, D2: the key a view's result names is not one the build
    /// infers by the rules of functional dependency (a table's key; a join's
    /// pair of keys, or the left side's alone where it joins on the right
    /// side's; a group's columns), so the result could hold two rows of one
    /// key. `inferred` says what the build infers.
    ///
    /// Wire code: `view/result-key-not-unique`.
    #[error(
        "view '{view}': the result is keyed by {}, and the build infers {inferred}: a result never \
         holds two rows of one key, so the key it names is one the keys of its tables and the \
         columns of its group determine (docs/adr/0151, D2)",
        .key.join(", ")
    )]
    ViewResultKeyNotUnique {
        view: String,
        key: Vec<String>,
        inferred: String,
    },

    /// docs/adr/0151, D2: a result or a nest declares a bound its rows may
    /// reach and no order, so which rows the cut keeps is not determined.
    ///
    /// Wire code: `view/bound-without-order`.
    #[error(
        "view '{view}': {what} is cut at {bound} rows, may hold {most}, and states no order: a cut \
         without an order is not determined (docs/adr/0151, D2); order it, or bound it at no fewer \
         rows than it may hold"
    )]
    ViewBoundWithoutOrder {
        view: String,
        what: String,
        bound: u32,
        most: String,
    },

    /// docs/adr/0151, D3: a view reads itself through the views it imports.
    ///
    /// Wire code: `view/cycle`.
    #[error(
        "view '{view}' reads itself through {}: a view is a function of its tables, and a cycle \
         of views has no value (docs/adr/0151, D3); recursion is a document of relations' (D5)",
        .cycle.join(" -> ")
    )]
    ViewCycle { view: String, cycle: Vec<String> },

    /// docs/adr/0151, D5: a relation of a document of relations depends on
    /// its own exclusion, so its rules have no stratification and no one
    /// least fixed point.
    ///
    /// Wire code: `view/relation-cycle-through-exclusion`.
    #[error(
        "view '{view}': the relation '{relation}' depends on its own exclusion ({}): rules whose \
         negation is not stratified have no one least fixed point (docs/adr/0151, D5)",
        .cycle.join(" -> ")
    )]
    ViewRelationCycleThroughExclusion {
        view: String,
        relation: String,
        cycle: Vec<String>,
    },

    /// docs/adr/0151, D6: a table of a type says by neither `<sce:visible>` nor
    /// `public="true"` who may read a row.
    ///
    /// Wire code: `view/table-without-visibility`.
    #[error(
        "view '{view}': the table '{table}' says who may read a row by neither <sce:visible \
         relations relation object> nor public=\"true\": access is lacking unless it is declared \
         (docs/adr/0151, D6)"
    )]
    ViewTableWithoutVisibility { view: String, table: String },

    /// docs/adr/0151, D3 and D6: a view reads rows its viewer may not: a view
    /// with no viewer names a viewer's relation or reads a view with a viewer,
    /// or a view reads a view of another viewer.
    ///
    /// Wire code: `view/viewer-mismatch`.
    #[error("view '{view}', table '{table}': {reason} (docs/adr/0151, D6)")]
    ViewViewerMismatch {
        view: String,
        table: String,
        reason: String,
    },

    /// docs/adr/0151, D1; docs/adr/0133: an expression of a view is not one
    /// the build proves total, and a maintenance step that failed halfway
    /// would leave the view and its tables disagreeing.
    ///
    /// Wire code: `view/expression-may-fail`.
    #[error(
        "view '{view}': `{expr}` may fail: {why}; a view has no error.execution to raise, so each \
         of its expressions is one the build proves total (docs/adr/0151, D1)"
    )]
    ViewExpressionMayFail {
        view: String,
        expr: String,
        why: String,
    },

    /// docs/adr/0151, D1: a count or a sum is held in a type that does not
    /// hold every value the column's type and the group's largest count give.
    ///
    /// Wire code: `view/aggregate-may-overflow`.
    #[error(
        "view '{view}': the {aggregate} '{column}' is held in {ty} and may reach {most}: an \
         aggregate is of a type the build proves wide enough from its column's type and its \
         group's largest count (docs/adr/0151, D1)"
    )]
    ViewAggregateMayOverflow {
        view: String,
        aggregate: String,
        column: String,
        ty: String,
        most: String,
    },

    /// docs/adr/0194, D1: a view declares a parameter no expression names, so
    /// two reads that differ in it would be two reads of one value.
    ///
    /// Wire code: `view/parameter-unused`.
    #[error(
        "view '{view}': the parameter '{parameter}' is named by no expression, and two reads that \
         differ in it would be two reads of one value (docs/adr/0194, D1); use it as \
         ${parameter} in a <sce:where>, or remove it"
    )]
    ViewParameterUnused { view: String, parameter: String },

    /// docs/adr/0194, D1 and D2: a parameter stands where no arrangement the
    /// plan keeps answers it: outside a top-level conjunct of a `<sce:where>`,
    /// in a conjunct that is neither a lookup, a seek bound on the result's seek
    /// column nor a search of a JSON object's members, in a second conjunct, or
    /// in a document of relations.
    /// `reason` says which, with the conjunct.
    ///
    /// Wire code: `view/parameter-not-keyed`.
    #[error(
        "view '{view}': the parameter '{parameter}' {reason}: a parameter stands once, in a \
         top-level conjunct of a <sce:where>, as a lookup `col === $p`, as a seek bound \
         `col < $p` (or <=, >, >=) on the result's seek column, or as a search \
         `contains(col, $p)` of a JSON object's members, so every read is answered from the \
         arrangement the plan keeps (docs/adr/0194, D2)"
    )]
    ViewParameterNotKeyed {
        view: String,
        parameter: String,
        reason: String,
    },

    /// docs/adr/0194, D2: a parameter is of another type than the column it
    /// stands against takes. `rule` says what it takes: the column's own type,
    /// since equality and order are those of one type, or, of a search of a JSON
    /// object's members, another such object of few members and no deeper.
    ///
    /// Wire code: `view/parameter-type-mismatch`.
    #[error(
        "view '{view}': the parameter '{parameter}' is {declared}, and the column `{column}` it \
         stands against is {column_type}: {rule} (docs/adr/0194, D2)"
    )]
    ViewParameterTypeMismatch {
        view: String,
        parameter: String,
        column: String,
        declared: String,
        column_type: String,
        rule: String,
    },

    /// docs/adr/0194, D4: a view's page does not fit its result: a view with
    /// parameters and no page, a page of a document of relations, an order term
    /// that names no column of the result, or a page or `after` record that
    /// does not declare exactly what a page and a seek key are. `subject` names
    /// what the refusal is about.
    ///
    /// Wire code: `view/page-mismatch`.
    #[error("view '{view}': {reason} (docs/adr/0194, D4)")]
    ViewPageMismatch {
        view: String,
        subject: String,
        reason: String,
    },

    /// docs/adr/0194, D10: a view reads, as a table, a view that declares
    /// parameters: the read would pass it values from its own rows, a
    /// correlated read, or read every binding, of which a seek bound has no
    /// finite set.
    ///
    /// Wire code: `view/parameterized-view-read`.
    #[error(
        "view '{view}', table '{table}': the view '{read}' declares parameters, and a view reads \
         no view with parameters: it would pass values from its own rows, or read every binding \
         (docs/adr/0194, D10); write the query over the tables"
    )]
    ViewParameterizedViewRead {
        view: String,
        table: String,
        read: String,
    },

    /// docs/adr/0151, D9: a variable that holds a view (`<data sce:view>`) whose
    /// view, or whose bindings, the build does not hold it to: an alias that
    /// imports no view, a document of relations, a result whose record the
    /// statechart does not import, or bindings that do not cover the tables of
    /// the view and of the views it reads each once with a map or a set
    /// variable of the type the view declares. `variable` is the variable,
    /// `view` the alias it holds, `subject` the table, the variable or the
    /// alias the refusal is about, and `reason` which of these it is. No fix:
    /// which table a variable is is the author's.
    ///
    /// Wire code: `view/binding-mismatch`.
    #[error("<data id=\"{variable}\" sce:view=\"{view}\">: {reason} (docs/adr/0151, D9)")]
    ViewBindingMismatch {
        variable: String,
        view: String,
        subject: String,
        reason: String,
    },

    /// docs/adr/0151, D9: a statement that writes a variable that holds a
    /// view, or a place inside one: an `<assign>`, a put, a clear, an
    /// algorithm's `location` or an argument it writes in place. The value is
    /// the query of the tables the variable binds wherever it is read.
    /// `element` and `attr` name the statement and the attribute that names
    /// the place, `location` the place as written (the record's `actual`),
    /// `value` the variable, and `site` where the statement stands. No fix:
    /// which table the change belongs to is the author's.
    ///
    /// Wire code: `view/assigned`.
    #[error(
        "{element} {attr}=\"{location}\" in {site}: writes '{value}', a variable that holds a \
         view, whose value is the query of the tables it binds wherever it is read \
         (docs/adr/0151, D9): write the tables"
    )]
    ViewAssigned {
        element: String,
        attr: String,
        location: String,
        value: String,
        site: String,
    },

    /// docs/adr/0194, D6: a read of a variable that holds a view with a viewer or
    /// with parameters, which has no one value to be read, and a read of a page
    /// of one, `v.page(<the parameters>, after, limit)`, where a document takes
    /// none: a view with a viewer, whose pages a host reads for who asks, a view
    /// that declares no page, a call that is not the whole `expr` of an
    /// `<assign>` to a variable of the page's record, and an argument of
    /// another type than the view's. `variable` is the variable, `view` the
    /// alias it holds, `read` the read as written (the record's `actual`), and
    /// `reason` which of these it is. No fix: what the document reads instead
    /// is the author's.
    ///
    /// Wire code: `view/read-mismatch`.
    #[error(
        "`{read}` reads '{variable}', which holds the view '{view}': {reason} (docs/adr/0194, D6)"
    )]
    ViewReadMismatch {
        variable: String,
        view: String,
        read: String,
        reason: String,
    },

    /// docs/adr/0151, D10: a value that leaves a machine depends on a row of a
    /// filtered table, a variable bound to a table a view with a viewer reads
    /// through `<sce:visible>`, explicitly or through a guard, a branch, a
    /// loop, a state's activity or a failure that read one. `leaves` names the
    /// point where the value leaves (a variable published, a variable bound as
    /// a public table, a send, an invocation, the end of the machine), `table`
    /// the variable bound to the filtered table, and `chain` each flow from the
    /// one to the other, explicit or implicit. Refused where the machine is
    /// written ([`crate::forge::view::flows::certify`]). No fix: what the value
    /// is computed from is the author's, who moves it into a view with a viewer.
    ///
    /// Wire code: `view/filtered-table-flows-out`.
    #[error(
        "{leaves} depends on the filtered table '{table}': {chain}; no value that leaves a \
         machine depends on a row a viewer may not read (docs/adr/0151, D10): compute it in a \
         view with a viewer"
    )]
    ViewFilteredTableFlowsOut {
        leaves: String,
        table: String,
        chain: String,
    },

    /// docs/adr/0169, D3: a document of the set judged uses a construct of
    /// D3's table (`sce_gen_formal::formal::requires::ROWS`), and no document of the
    /// set declares the property the table names for it. `subject` is the
    /// construct as the document writes it, `construct` and `property` the
    /// row of the table, and `declaration` the declaration that is missing and
    /// where it is written. No fix: the property is the author's to state and
    /// the obligation it derives the judge's to discharge.
    ///
    /// Wire code: `obligation/property-undeclared`.
    #[error(
        "{subject}: {construct} requires {property}, and no document judged with it declares \
         it: write {declaration} (docs/adr/0169, D3)"
    )]
    ObligationPropertyUndeclared {
        subject: String,
        construct: String,
        property: String,
        declaration: String,
    },

    /// docs/adr/0165, D1: `nodes` or `edges` of a graph names no map or set
    /// variable of the document. `attr` is the attribute, `name` what it
    /// names (the record's `actual`), and `found` what that is: no variable,
    /// or a variable of another type. No fix: which tables a graph reads is the
    /// author's.
    ///
    /// Wire code: `graph/table-not-map`.
    #[error(
        "<sce:graph id=\"{graph}\"> {attr}=\"{name}\": {found}; a graph reads two tables, each a \
         map or a set variable of the document (docs/adr/0165, D1)"
    )]
    GraphTableNotMap {
        graph: String,
        attr: String,
        name: String,
        found: String,
    },

    /// docs/adr/0165, D1: `tail` or `head` of a graph is no value of the key
    /// type of its `nodes`. `expr` is the expression as written (the record's
    /// `actual`), `expected` the key type (its `expected`) and `found` what
    /// the expression is.
    ///
    /// Wire code: `graph/endpoint-type-mismatch`.
    #[error(
        "<sce:graph id=\"{graph}\"> {attr}=\"{expr}\": it is {found}, and an end of an arc is a \
         value of `{expected}`, the key type of the graph's nodes (docs/adr/0165, D1)"
    )]
    GraphEndpointTypeMismatch {
        graph: String,
        attr: String,
        expr: String,
        expected: String,
        found: String,
    },

    /// docs/adr/0165, D1 and D2: the `weight` of a graph is of no unsigned
    /// integer type. `expr` is the expression as written (the record's
    /// `actual`) and `found` what it is.
    ///
    /// Wire code: `graph/weight-not-unsigned-integer`.
    #[error(
        "<sce:graph id=\"{graph}\"> weight=\"{expr}\": it is {found}, and a weight is a value of \
         an unsigned integer type, so that no arc lowers a label (docs/adr/0165, D1 and D2)"
    )]
    GraphWeightNotUnsignedInteger {
        graph: String,
        expr: String,
        found: String,
    },

    /// docs/adr/0165, D1; docs/adr/0133, D1: `tail`, `head` or `weight` of a
    /// graph, or the roots of a statement over one, is not an expression the
    /// build proves total. `at` is the element and the attribute it is written
    /// in, `expr` the expression (the record's `actual`) and `why` what may
    /// fail.
    ///
    /// Wire code: `graph/expression-may-fail`.
    #[error(
        "{at}=\"{expr}\" may fail: {why}; a statement over a graph that failed halfway would \
         leave a result half written, so each expression it reads is one the build proves total \
         (docs/adr/0165, D1 and D3)"
    )]
    GraphExpressionMayFail {
        at: String,
        expr: String,
        why: String,
    },

    /// docs/adr/0165, D1: two graphs of one document share an `id`. `graph`
    /// is the id (the record's `actual`).
    ///
    /// Wire code: `graph/duplicate-graph`.
    #[error(
        "<sce:graph id=\"{graph}\">: the document declares a graph of this id already, and a \
         statement names its graph by an id only one has (docs/adr/0165, D1)"
    )]
    GraphDuplicateGraph { graph: String },

    /// docs/adr/0165, D3: a statement names no graph of the document.
    /// `statement` is the element (`sce:reach`), `graph` the id it names
    /// (the record's `actual`) and `declared` the graphs there are.
    ///
    /// Wire code: `graph/unknown-graph`.
    #[error(
        "<{statement} graph=\"{graph}\">: names no graph of the document, which declares \
         {declared} (docs/adr/0165, D3)"
    )]
    GraphUnknownGraph {
        statement: String,
        graph: String,
        declared: String,
    },

    /// docs/adr/0165, D2 and D3: the roots of a statement are neither a vertex
    /// nor a set of vertices of its graph. `roots` is the expression as
    /// written (the record's `actual`), `expected` the key type of the
    /// graph's `nodes` (its `expected`) and `found` what the roots are.
    ///
    /// Wire code: `graph/roots-type-mismatch`.
    #[error(
        "<{statement} graph=\"{graph}\" roots=\"{roots}\">: the roots are {found}, and a \
         statement's roots are a vertex of its graph, a value of `{expected}`, or a set of it \
         (docs/adr/0165, D2)"
    )]
    GraphRootsTypeMismatch {
        statement: String,
        graph: String,
        roots: String,
        expected: String,
        found: String,
    },

    /// docs/adr/0165, D3 and D6: a result of a statement is a variable of
    /// another type than its statement writes. `result` is the attribute,
    /// `variable` the variable it names (the record's `actual`), `expected`
    /// the type written (its `expected`) and `found` the variable's.
    ///
    /// Wire code: `graph/result-type-mismatch`.
    #[error(
        "<{statement} {result}=\"{variable}\">: '{variable}' is a variable of `{found}`, and \
         the statement writes {expected} there (docs/adr/0165, D3)"
    )]
    GraphResultTypeMismatch {
        statement: String,
        result: String,
        variable: String,
        expected: String,
        found: String,
    },

    /// docs/adr/0165, D6: the bound of a result is below the bound of its
    /// graph's `nodes`, so a search may reach more vertices than the result
    /// holds. `bound` is the result's bound as written (the record's
    /// `actual`), `nodes` the table and `nodes_bound` its bound (the record's
    /// `expected`).
    ///
    /// Wire code: `graph/result-bound-below-nodes`.
    #[error(
        "<{statement} {result}=\"{variable}\">: '{variable}' holds at most {bound} and the \
         graph's nodes '{nodes}' at most {nodes_bound}; a result holds an entry for every vertex, \
         so its bound is at least that of the nodes (docs/adr/0165, D6)"
    )]
    GraphResultBoundBelowNodes {
        statement: String,
        result: String,
        variable: String,
        bound: String,
        nodes: String,
        nodes_bound: String,
    },

    /// docs/adr/0165, D3: a result names no variable of the document that
    /// holds its bound: a place inside a variable, a name a loop binds, or a
    /// name the document does not declare. `variable` is what it names (the
    /// record's `actual`) and `why` what that is.
    ///
    /// Wire code: `graph/result-target`.
    #[error(
        "<{statement} {result}=\"{variable}\">: {why}; a result is written whole to a variable \
         of the document, which holds its bound (docs/adr/0165, D3)"
    )]
    GraphResultTarget {
        statement: String,
        result: String,
        variable: String,
        why: String,
    },

    /// docs/adr/0165, D3: a result is a variable its statement reads: a table
    /// of its graph, a variable its roots or its graph's `tail`, `head` or
    /// `weight` read, or the variable of another result of the statement.
    /// `variable` is the variable (the record's `actual`) and `why` which of
    /// them it is.
    ///
    /// Wire code: `graph/result-aliases-input`.
    #[error(
        "<{statement} {result}=\"{variable}\">: '{variable}' is {why}; a result is emptied and \
         written whole when its statement ends, so it is nothing the statement reads and no \
         other result of it (docs/adr/0165, D3)"
    )]
    GraphResultAliasesInput {
        statement: String,
        result: String,
        variable: String,
        why: String,
    },

    /// docs/adr/0165, D3: a search names no result, and so writes nothing.
    /// `results` lists the results its statement may name.
    ///
    /// Wire code: `graph/no-result`.
    #[error(
        "<{statement} graph=\"{graph}\">: names no result, and a search writes what it names \
         and nothing else: name {results} (docs/adr/0165, D3)"
    )]
    GraphNoResult {
        statement: String,
        graph: String,
        results: String,
    },

    /// docs/adr/0165, D3: `<sce:shortest-paths>` over a graph that declares no
    /// `weight`. `graph` is the graph's id (the record's `actual`).
    ///
    /// Wire code: `graph/unweighted`.
    #[error(
        "<sce:shortest-paths graph=\"{graph}\">: the graph declares no weight, and \
         <sce:breadth-first> is the one spelling of a search whose arcs weigh alike \
         (docs/adr/0165, D3)"
    )]
    GraphUnweighted { graph: String },

    /// docs/adr/0165, D6: a label of a search over a graph may pass the type
    /// that holds it. `what` names the label and `why` the bounds that let it.
    ///
    /// Wire code: `graph/label-may-overflow`.
    #[error(
        "<sce:shortest-paths graph=\"{graph}\">: {what} may pass its type: {why} \
         (docs/adr/0165, D6)"
    )]
    GraphLabelMayOverflow {
        graph: String,
        what: String,
        why: String,
    },

    /// docs/adr/0108, D1: a map or a set whose key is no key — a float, an
    /// optional, a union, a list, a map or a set, or a record one of whose
    /// fields, through every record a field names, is none. `value` is the
    /// type as the document spells it, the record's `actual`; `rule` names the
    /// map, its key and what makes the key none, a record key's field among
    /// it. No fix: which key a table is found by is the author's choice.
    ///
    /// Wire code: `validation/map-key-type`.
    #[error("{element}: {attr} '{value}' has a map or a set whose key is no key: {rule}")]
    MapKeyType {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0207, D2: a map or a set whose type names the order its keys
    /// are walked in, `order:<alias>`, where the alias names no comparison of
    /// its key: no algorithm the document imports goes by it, or the one that
    /// does takes other than two keys of the key's type, answers other than
    /// `bool`, declares `may-fail` or writes a slot in place. `value` is the
    /// type as the document spells it, the record's `actual`; `rule` names the
    /// map, the alias and what does not fit. No fix: which comparison the author
    /// meant is theirs.
    ///
    /// Wire code: `validation/map-order-comparison`.
    #[error(
        "{element}: {attr} '{value}' has a map or a set whose order is no comparison of its \
         key: {rule}"
    )]
    MapOrderComparison {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0108, D7 and D13: a map or a set, spelled `place`, in a
    /// type that crosses the wire — a payload and a lift's answer, a codec's
    /// entry, a union's or a text template's place, a test message's type, an
    /// event schema's field inside a list or an optional value — where no wire
    /// form holds one yet. An event schema's field that is a map or a set
    /// outermost is held (D13 item 2), and its record has no wire form: each
    /// wire use of it is refused here, `place` naming the field that holds
    /// the map (`subs: map<uint8, uint16>[2]`). `value` is the type as the
    /// document spells it, or the event a statechart names, the record's
    /// `actual`.
    ///
    /// Wire code: `validation/map-in-wire-position`.
    #[error(
        "{element}: {attr} '{value}' holds `{place}`, and a map or a set has no wire form yet, \
         so no payload, codec's entry, union's case, template's hole or test message holds one, \
         nor does an event schema's field inside another type (docs/adr/0108, D7 and D13): \
         a table crosses the wire as a list of its entries"
    )]
    MapInWirePosition {
        element: String,
        attr: String,
        value: String,
        place: String,
    },

    /// docs/adr/0153, D3, D7 and D9: a place that holds a reference to a blob
    /// (a record of `sce:std/host/blob_ref.scxml`, [`crate::forge::blob_ref`]),
    /// at any depth of its type, and breaks a rule of one: a field or a variable
    /// that states no bound, one no build can move, or one past the 2^30 bytes a
    /// blob holds; a document with no place for the bound that imports the
    /// record; a value the deployment supplies, which no store granted it; and a
    /// statechart whose data model types no value. `attr` and `value` are the
    /// attribute at fault as written (`value` is the record's `actual`), and
    /// `rule` the whole sentence. No fix: the size a product allows is its own.
    ///
    /// Wire code: `validation/blob-reference`.
    #[error("{element}: {attr}=\"{value}\": {rule} (docs/adr/0153)")]
    BlobReference {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0109, D12: a statement that writes a value the deployment
    /// supplies (`<data sce:from="deployment">`), or a place inside one: an
    /// `<assign>`, an `<sce:append>`, an `<sce:clear>`, an `<sce:render>`, an
    /// `<sce:lift>`, a `<send>`'s or an `<invoke>`'s `idlocation`, a
    /// `<foreach>`'s item or index, an `<sce:put>`'s or an `<sce:remove>`'s
    /// target or outcome. The machine reads such a value and never
    /// writes it. `element` and `attr` name the statement and the attribute
    /// that names the place, `location` the place as written (the record's
    /// `actual`), `value` the deployment value it is in. No fix: whether the
    /// machine keeps a variable of its own for what changes is the author's.
    ///
    /// Wire code: `validation/deployment-value-assigned`.
    #[error(
        "{element} {attr}=\"{location}\": writes '{value}', a value the deployment supplies, \
         which the machine reads and never writes (docs/adr/0109, D12): keep what changes in a \
         variable of the machine's own"
    )]
    DeploymentValueAssigned {
        element: String,
        attr: String,
        location: String,
        value: String,
    },

    /// docs/adr/0172, D1: a statement that writes an input
    /// (`<data sce:direction="in">`), or a place inside one, with every
    /// statement [`Self::DeploymentValueAssigned`] names. The host holds the
    /// value and the machine reads it as the turn opened it, so nothing of the
    /// document writes it. `element` and `attr` name the statement and the
    /// attribute that names the place, `location` the place as written (the
    /// record's `actual`), `value` the input it is in. No fix: whether the
    /// machine keeps a variable of its own for what changes is the author's.
    ///
    /// Wire code: `validation/input-assigned`.
    #[error(
        "{element} {attr}=\"{location}\": writes '{value}', an input its host provides, \
         which the machine reads and never writes (docs/adr/0172, D1): keep what changes in a \
         variable of the machine's own"
    )]
    InputAssigned {
        element: String,
        attr: String,
        location: String,
        value: String,
    },

    /// docs/adr/0172, D1: an input given a value of the document's: an
    /// `expr`, a `<sce:set>` or in-line content on its `<data>`. The host's
    /// value is the only one an input holds. `input` is the `<data>` id,
    /// `what` what gives it the value (`expr`, `<sce:set>`, `in-line
    /// content`), and `actual` the expression as written where an `expr`
    /// gives it, `None` otherwise. No fix: removing it is the repair, and what
    /// the author meant by it is theirs.
    ///
    /// Wire code: `validation/input-initialized`.
    #[error(
        "<data id=\"{input}\" sce:direction=\"in\">: {what} gives an input a value of the \
         document's, and an input holds the value its host provides and no other \
         (docs/adr/0172, D1)"
    )]
    InputInitialized {
        input: String,
        what: String,
        actual: Option<String>,
    },

    /// docs/adr/0172, D1: an input of a type the host does not hand by value
    /// at each turn. An input is a fixed-width integer, `bool` or an
    /// `enum:<alias>`; a text, a byte string, a record, a list, a map or an
    /// optional value would need a borrow from the host for the length of a
    /// turn, which is a decision of its own. `input` is the `<data>` id and
    /// `written` its `sce:type` (the record's `actual`). No fix: which type
    /// the value is held in is the author's.
    ///
    /// Wire code: `validation/input-type`.
    #[error(
        "<data id=\"{input}\" sce:direction=\"in\">: sce:type '{written}' is no type of an \
         input, which is a fixed-width integer (int8 to int64, uint8 to uint64), bool or \
         enum:<alias>, a value its host hands at each turn (docs/adr/0172, D1)"
    )]
    InputType { input: String, written: String },

    /// docs/adr/0172, D1a: a range an input declares (`sce:range-min`,
    /// `sce:range-max`) that is no range of it: a bound that is no integer of
    /// the input's type, a most value below the least, or a range on an input of
    /// `bool` or an enum, which has none. `input` is the `<data>` id, `attr`
    /// the attribute refused, `written` its value as written (the record's
    /// `actual`) and `rule` what it breaks. No fix: which range the input
    /// holds is the author's.
    ///
    /// Wire code: `validation/input-range`.
    #[error(
        "<data id=\"{input}\" sce:direction=\"in\">: {attr}=\"{written}\": {rule} \
         (docs/adr/0172, D1a)"
    )]
    InputRange {
        input: String,
        attr: String,
        written: String,
        rule: String,
    },

    /// docs/adr/0172, D2: an input no expression of the document reads. A turn
    /// asks the host for every input it declares, so one nothing reads is a
    /// host call for nothing. `input` is the `<data>` id (the record's
    /// `actual`). No fix: reading it and removing it are both repairs.
    ///
    /// Wire code: `validation/input-unread`.
    #[error(
        "<data id=\"{input}\" sce:direction=\"in\">: no expression of the document reads the \
         input, and each turn asks its host for every input the document declares \
         (docs/adr/0172, D2): read it, or remove it"
    )]
    InputUnread { input: String },

    /// docs/adr/0206, D1: a statement that writes an open value
    /// (`<data sce:from="open">`), or a place inside one, with every statement
    /// [`Self::DeploymentValueAssigned`] names. Whoever opens the machine gives
    /// the value once and the machine holds it for its life, so nothing of the
    /// document writes it. `element` and `attr` name the statement and the
    /// attribute that names the place, `location` the place as written (the
    /// record's `actual`), `value` the open value it is in. No fix: whether the
    /// machine keeps a variable of its own for what changes is the author's.
    ///
    /// Wire code: `validation/open-value-assigned`.
    #[error(
        "{element} {attr}=\"{location}\": writes '{value}', a value read when the machine is \
         opened, which the machine reads and never writes (docs/adr/0206, D1): keep what \
         changes in a variable of the machine's own"
    )]
    OpenValueAssigned {
        element: String,
        attr: String,
        location: String,
        value: String,
    },

    /// docs/adr/0206, D2 and D5 item 5: a bound naming an open value where
    /// none stands (`[@room]` in an event's field, a codec's entry, an
    /// algorithm's slot, a deployment value's type), one naming no open value
    /// of the statechart, or a place of an open bound lent to an algorithm that
    /// writes it. `value` is the type or the place as the document spells it,
    /// the record's `actual`; `rule` says which. No fix: which bound the place
    /// takes is the author's.
    ///
    /// Wire code: `validation/open-bound-misplaced`.
    #[error("{element}: {attr} '{value}' names an open value where none stands: {rule}")]
    OpenBoundMisplaced {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0206, D5 items 1 and 6: a whole list, map or set written into a
    /// place of open bound, or an initial value of a text or byte string of
    /// open bound, that the build does not prove fits on every open: its bound
    /// is neither the place's open value nor at most the least that value's
    /// range admits. `element` and `attr` name the statement and the
    /// attribute, `value` what is written as the document spells it (the
    /// record's `actual`) and `rule` the place, the value's bound and the
    /// open value's least. No fix: raising the least and writing another value
    /// are both the author's.
    ///
    /// Wire code: `validation/open-bound-unproved`.
    #[error(
        "{element} {attr}=\"{value}\": {rule}: the build proves a value fits an open bound \
         where its bound is that open value or at most the least its sce:range-min admits \
         (docs/adr/0206, D5)"
    )]
    OpenBoundUnproved {
        element: String,
        attr: String,
        value: String,
        rule: String,
    },

    /// docs/adr/0114, D1: a statement that writes a value held to the
    /// journal's facts (`<data sce:from="journal">`), or a place inside one,
    /// where no fact is applied: in an `<onentry>`, an `<onexit>`, an initial
    /// transition, a history default, a transition with no event, or one whose
    /// event is not the event of an imported schema named exactly. The value is
    /// then a fold of the entries the session said or took in, which a fresh
    /// session given the same entries computes again. `element` and `attr`
    /// name the statement and the attribute that names the place, `location`
    /// the place as written (the record's `actual`), `value` the variable, and
    /// `site` where the statement stands. No fix: whether what changes is a
    /// fold of the facts or a variable of the machine's own is the author's.
    ///
    /// Wire code: `validation/journal-value-assigned`.
    #[error(
        "{element} {attr}=\"{location}\" in {site}: writes '{value}', a value held to the \
         journal's facts, which only its initial value and a transition whose event is an \
         entry's write (docs/adr/0114, D1): write it where the fact is applied, or keep what \
         else changes in a variable of the machine's own"
    )]
    JournalValueAssigned {
        element: String,
        attr: String,
        location: String,
        value: String,
        site: String,
    },

    /// docs/adr/0116, D3: the record a document reads the person an instance
    /// acts for as (`<scxml sce:principal>`) cannot be one, or a transition
    /// requires a person (`sce:principal="required"`) of a document that reads
    /// none: the declaration is under a data model other than `sce-static`,
    /// names no imported event schema, or the schema declares a field that is
    /// none of issuer, subject, proved_ms, method and instance, one of another
    /// type, or a text with a bound. `element` is where the attribute is
    /// written, `value` its value (the record's `actual`), `reason` which of
    /// these it is. No fix: which record the document reads is the author's.
    ///
    /// Wire code: `validation/principal-record`.
    #[error("{element} sce:principal=\"{value}\": {reason} (docs/adr/0116, D3)")]
    PrincipalRecord {
        element: String,
        value: String,
        reason: String,
    },

    /// docs/adr/0116, D4: a `<send sce:on-behalf>` that quotes a person to the
    /// receiver. Every quote is refused until a deployment lists the machines a
    /// machine takes one from (Open question 2 of the record); the reason
    /// names what the attribute is held to first, that it quotes
    /// `_x.principal` of a document that declares the person it reads.
    /// `value` is the attribute's value (the record's `actual`).
    ///
    /// Wire code: `validation/quote-refused`.
    #[error("<send> sce:on-behalf=\"{value}\": {reason} (docs/adr/0116, D4)")]
    QuoteRefused { value: String, reason: String },

    /// docs/adr/0166, D1: a parameter declared by a document of a kind that
    /// takes none. Four kinds take type and bound parameters, those whose
    /// every slot is of the one type grammar and which keep no state between
    /// two calls (an algorithm, an event schema, a union and a CBOR codec),
    /// and an algorithm alone takes an algorithm parameter. `element` is the
    /// declaration, `kind` the document's kind as written (the record's
    /// `actual`), `takes` the kinds that would take it.
    ///
    /// Wire code: `type-param/kind-not-parametric`.
    #[error(
        "{element} in a {kind} document: a parameter is declared by {takes} alone, whose every \
         slot is of the one type grammar and which keeps no state between two calls \
         (docs/adr/0166, D1)"
    )]
    KindNotParametric {
        element: String,
        kind: String,
        takes: String,
    },

    /// docs/adr/0166, D1: a use `$P` that names no parameter the document
    /// declares, or one of another sort (a bound where a type is written, or
    /// the reverse). `place` is the attribute that writes it, `written` the
    /// use (the record's `actual`), `reason` which of the two it is.
    ///
    /// Wire code: `type-param/unknown-parameter`.
    #[error("{place}: `{written}` {reason} (docs/adr/0166, D1)")]
    UnknownParameter {
        place: String,
        written: String,
        reason: String,
    },

    /// docs/adr/0166, D1: a parameter no slot, type or call of its document
    /// names. An instance's identity would hang on an argument that changes
    /// none of its values, and two instances would be two types of the same
    /// values. `element` is the declaration, `name` the parameter (the
    /// record's `actual`).
    ///
    /// Wire code: `type-param/parameter-unused`.
    #[error(
        "{element}: no slot, type or call of the document names the parameter `{name}`, so an \
         instance's identity would hang on an argument that changes none of its values \
         (docs/adr/0166, D1)"
    )]
    ParameterUnused { element: String, name: String },

    /// docs/adr/0166, D2: a contract (`<sce:require>`, `<sce:ensure>`) on an
    /// `<sce:algorithm-param>`, refused until a signature carries one (docs/adr/0115,
    /// D10), when an argument fits a declared contract by the plug-in match.
    /// `name` is the parameter, `contract` the element (the record's
    /// `actual`).
    ///
    /// Wire code: `type-param/algorithm-param-contract`.
    #[error(
        "<sce:algorithm-param name=\"{name}\"> holds {contract}: an algorithm parameter carries \
         no contract until a signature has one (docs/adr/0166, D2)"
    )]
    AlgorithmParamContract { name: String, contract: String },

    /// docs/adr/0166, D4: an operation on a value of a type parameter, or a
    /// rule of the language at one, whose condition the parameter's declared
    /// classes do not entail. `place` is where it is written, `rule` the
    /// operation or the position, `parameter` the parameter (the record's
    /// `actual`, with its sigil), `declared` its declaration, `requirement`
    /// what meets the rule, and `classes` the classes any one of which would
    /// (the record's `expected`), none where no class does.
    ///
    /// Wire code: `type-param/class-not-held`.
    #[error(
        "{place}: {rule}, at the type parameter `${parameter}` ({declared}), needs \
         {requirement} (docs/adr/0166, D4)"
    )]
    ClassNotHeld {
        place: String,
        rule: String,
        parameter: String,
        declared: String,
        requirement: String,
        classes: Vec<String>,
    },

    /// docs/adr/0166, D3: a field a later revision of a generic event schema
    /// adds (`sce:since`) whose type holds a type parameter, and which is
    /// neither an optional value, read absent, nor a list, read empty, nor a
    /// parameter of a numeric class with a literal default every member holds.
    /// No other literal is of every type a parameter ranges over. `field` is
    /// the field, `written` its type (the record's `actual`), `parameter` the
    /// parameter it holds.
    ///
    /// Wire code: `type-param/added-field-without-default`.
    #[error(
        "<data id=\"{field}\"> sce:type=\"{written}\": a field a later revision adds whose \
         type holds the type parameter `${parameter}` is an optional value, read absent, or a \
         list, read empty, or a parameter of a numeric class with a literal default every \
         member holds; no other literal is of every type (docs/adr/0166, D3)"
    )]
    AddedFieldWithoutDefault {
        field: String,
        written: String,
        parameter: String,
    },

    /// docs/adr/0166, D3: a revision of a generic that adds a parameter: a
    /// field a later revision adds names one no field of the first revision
    /// names. A revision keeps its generic's parameters, and a generic with
    /// others is a new family under an event of its own. `field` is the
    /// field, `parameter` the parameter (the record's `actual`).
    ///
    /// Wire code: `type-param/revision-changes-parameters`.
    #[error(
        "<data id=\"{field}\">: a field a later revision adds names the parameter \
         `${parameter}`, which no field of the first revision names, and a revision keeps its \
         generic's parameters: a generic with others is a new family, under an event of its \
         own (docs/adr/0166, D3)"
    )]
    RevisionChangesParameters { field: String, parameter: String },

    /// docs/adr/0166, D3: an instance of a parametric event schema imported by
    /// a statechart, whose every imported schema is the schema of an event it
    /// takes or sends. An event's name names one schema, and a family is many,
    /// so an instance is a record and no event's schema. `src` is the import
    /// (the record's `actual`), `event` the family's event.
    ///
    /// Wire code: `type-param/instance-as-event`.
    #[error(
        "<sce:import src=\"{src}\">: an instance of the parametric schema of `{event}` is a \
         record and no event's schema, since an event's name names one schema and a family \
         is many; a schema of its own holds the instance as a field (docs/adr/0166, D3)"
    )]
    InstanceAsEvent { src: String, event: String },

    /// docs/adr/0166, D5: an instance refused by a rule of the language the
    /// check once of its generic holds (D4), which no argument that holds its
    /// parameter's classes can break. A defect of the check once, not of the
    /// document: `generic` names the generic, `arguments` the arguments as
    /// the import writes them, `rule` the code of the instance's own refusal,
    /// and `refusal` its words. The record stands where the instance's own
    /// refusal stands, on the generic's line.
    ///
    /// Wire code: `type-param/instance-breaks-its-generic`.
    #[error(
        "the instance of `{generic}` at {arguments} breaks `{rule}`, a rule the check once of \
         its generic holds, so the check once let through what it should have refused \
         (docs/adr/0166, D5): {refusal}"
    )]
    InstanceBreaksItsGeneric {
        generic: String,
        arguments: String,
        rule: String,
        refusal: String,
    },

    /// docs/adr/0209, D3: two arms of one `<sce:shape>` whose patterns some
    /// type has both of, so no rule would choose between them. Coherence is
    /// decided where the shape is declared, by the patterns alone: a
    /// variable stands for the forms its classes admit, and a bound overlaps
    /// another unless both are numbers and differ. `first` and `second` are
    /// the two patterns as written, `second` the later arm's (the record's
    /// `actual`, the earlier arm its related site); `both` names a type
    /// that has both.
    ///
    /// Wire code: `type-param/shape-arms-overlap`.
    #[error(
        "<sce:when type=\"{second}\"> overlaps <sce:when type=\"{first}\">, an arm of the same \
         <sce:shape>: {both} has both patterns, and a shape chooses the one arm a field's type \
         has; narrow one of the two so that no type has both (docs/adr/0209, D3)"
    )]
    ShapeArmsOverlap {
        first: String,
        second: String,
        both: String,
    },

    /// docs/adr/0209, D3: an instance whose record holds a field whose type
    /// has the pattern of no arm of a `<sce:shape>`. Totality is judged where
    /// an instance is made: the types a record may hold are open, and the
    /// generic is right about every type its arms name, so the refusal is the
    /// instance's and is kept as it is (docs/adr/0166, D5). `generic` is the
    /// generic's name, `record` the record's, `field` and `ty` the field and
    /// its type as the record's schema writes them (the type the record's
    /// `actual`), and `arms` the patterns the shape's arms take.
    ///
    /// Wire code: `type-param/field-shape-unmatched`.
    #[error(
        "the instance of `{generic}` at the record `{record}` has no statements for the field \
         `{field}`: its type `{ty}` has the pattern of no arm of the <sce:shape> (its arms take \
         {arms}); add an arm that takes it, or give the generic a record whose fields its arms \
         take (docs/adr/0209, D3)"
    )]
    FieldShapeUnmatched {
        generic: String,
        record: String,
        field: String,
        ty: String,
        arms: String,
    },

    /// docs/adr/0192, D1: a bound written as an expression in a document that
    /// declares no bound parameter. An expression is of a generic's bound
    /// parameters, and a written document's bound is a number or `name=N`.
    /// `place` is the attribute that writes it, `written` the expression in
    /// its normal form (the record's `actual`).
    ///
    /// Wire code: `bound-expr/no-parameter`.
    #[error(
        "{place}: the bound `{written}` is written as an expression, and an expression is of \
         the bound parameters of a generic document, which this document does not declare: \
         its bound is a number or `name=N` (docs/adr/0192, D1)"
    )]
    BoundExprNoParameter { place: String, written: String },

    /// docs/adr/0192, D1: a bound expression of a generic that names no bound
    /// parameter, its normal form a number, which is written as one. `place`
    /// is the attribute that writes it, `value` the number (the record's
    /// `actual`).
    ///
    /// Wire code: `bound-expr/constant`.
    #[error(
        "{place}: a bound written as an expression names no bound parameter, so it is the \
         number {value} and is written as one (docs/adr/0192, D1)"
    )]
    BoundExprConstant { place: String, value: u64 },

    /// docs/adr/0192, D2: a value held to a place, in a generic checked once,
    /// whose two bounds the normal forms decide neither way: they are not
    /// equal, the place's is not the value's plus a natural, and the value is
    /// no number at most the place's least value. `site` is where the value
    /// is held to the place, `value` its bound (the record's `actual`, where
    /// the record is placed at no attribute whose text it reports) and `place`
    /// the place's (its `expected`).
    ///
    /// Wire code: `bound-expr/not-comparable`.
    #[error(
        "{site}: a value of the bound `{value}` is held to the bound `{place}`, and the check \
         of a generic decides two bounds only where their normal forms are equal, where the \
         place's is the value's plus a number, or where the value's is a number at most the \
         place's least value: write one expression where both stand (docs/adr/0192, D2)"
    )]
    BoundExprNotComparable {
        site: String,
        value: String,
        place: String,
    },

    /// docs/adr/0192, D4: an instance at whose arguments a bound expression of
    /// its generic is 0 or past 2^32 - 1, the largest bound a type holds: the
    /// instance is refused as a number (docs/adr/0166, D5). `place` is the
    /// attribute of the generic that writes the expression, `expression` its
    /// normal form, `arguments` the import's, and `value` the expression's
    /// value there (the record's `actual`).
    ///
    /// Wire code: `bound-expr/value-out-of-range`.
    #[error(
        "{place}: the bound `{expression}` is {value} at {arguments}, and a bound is a whole \
         number from 1 to 2^32 - 1, so the instance has no such type (docs/adr/0192, D4)"
    )]
    BoundExprValueOutOfRange {
        place: String,
        expression: String,
        arguments: String,
        value: String,
    },

    /// docs/adr/0101, section 4.4: the largest encoding of a value of `ty` at
    /// `place` is past 2^64 - 1 bytes, so the build has no number to size an
    /// encode, a buffer or a slot by. Raised where `C` of a CBOR codec's entry
    /// or map, or `J` of an event schema's or a union's payload, overflows.
    ///
    /// Wire code: `validation/encoded-size-overflow`.
    #[error(
        "the largest encoding of `{ty}` at {place} is past 2^64 - 1 bytes, so the build has no \
         number to size its encode by: lower a bound inside it"
    )]
    EncodedSizeOverflow { ty: String, place: String },

    /// A rule of the test profile one document breaks (docs/adr/0091;
    /// docs/SCE_TEST_PROFILE.md §11). `rule` names the rule and decides the
    /// wire code; `kind` and `document` name the document; `actual` is what
    /// the document wrote where the rule is broken, empty where the rule is
    /// about an element as a whole; `detail` says what is wrong and what the
    /// rule asks.
    ///
    /// Wire code: `test-profile/<rule>` ([`TestProfileRule`]).
    #[error("{kind} '{document}': {detail}")]
    TestProfile {
        rule: TestProfileRule,
        kind: ForgeKind,
        document: String,
        actual: String,
        detail: String,
    },

    /// A recorded input trace that does not fit the suite it is checked
    /// against (docs/SCE_TTCN3_LANE.md §10.2), `sce-codegen check-trace`.
    /// `rule` names why and decides the wire code; `pointer` is the JSON
    /// pointer of the place in the trace the refusal is about (`/inputs/0/port`),
    /// empty where the text is no trace at all; `actual` is what the trace
    /// spells there, a token, empty where the place holds none (an object, an
    /// array, a text the canonical form escapes); `detail` is the refusal in the
    /// words of the Rust runtime's reader of a trace, which says it at replay.
    ///
    /// Wire code: `test-profile/trace-<rule>` ([`TraceRule`]).
    #[error("{}", trace_refusal_message(.pointer, .detail))]
    TestTrace {
        rule: TraceRule,
        pointer: String,
        actual: String,
        detail: String,
    },

    /// docs/adr/0087, section 4.1, item 2: an `sce:answer` that names no answer
    /// schema the build can write: on an `<invoke>` of a type other than
    /// `sce-host-model-generate`, empty, naming no event schema the document
    /// imports, naming one whose payload has no grammar (an open enum among
    /// them) or whose id does not fit the request's `answer_schema`, or two
    /// answer schemas of one machine under one id. `alias` is the attribute as
    /// written, the record's `actual` when it is not empty.
    #[error("<invoke id=\"{invoke_id}\" sce:answer=\"{alias}\">: {detail}")]
    ModelAnswerSchema {
        invoke_id: String,
        alias: String,
        detail: String,
    },

    /// docs/adr/0109, D14: an `sce:entry` that names no schema the build can
    /// write an audit entry of: on an `<invoke>` of a type other than
    /// `sce-host-audit-append`, empty, naming no event schema the document
    /// imports, naming one that holds a record or a union in a field, whose
    /// entry may be longer than the request's `entry` holds or whose marks are
    /// longer than its `sensitivity` holds; or an `sce-host-audit-append` that
    /// names none. `alias` is the attribute as written, the record's `actual`
    /// when it is not empty.
    #[error("<invoke id=\"{invoke_id}\" sce:entry=\"{alias}\">: {detail}")]
    AuditEntrySchema {
        invoke_id: String,
        alias: String,
        detail: String,
    },

    /// docs/adr/0107, Open question 1, and docs/adr/0109, D9: an `sce:payload`
    /// that names no record the build can sign, seal, verify or open by name:
    /// on an `<invoke>` of a type other than the four COSE operations, empty,
    /// naming no event schema the document imports, naming one whose type has
    /// no CBOR form, or one whose largest deterministic CBOR is past the bound
    /// of the byte string it crosses in; or a completion's derived record whose
    /// alias the document imports another record under. `alias` is the
    /// attribute as written, the record's `actual` when it is not empty.
    #[error("<invoke id=\"{invoke_id}\" sce:payload=\"{alias}\">: {detail}")]
    PayloadRecordSchema {
        invoke_id: String,
        alias: String,
        detail: String,
    },

    /// docs/adr/0114, D5: a read of the event journal (`sce-host-journal-read`)
    /// that names no stream or union the build can read a page of: `sce:journal`,
    /// `sce:stream` or `sce:entries` on an `<invoke>` of another type, a read
    /// that names no stream, two, or none by a name, no union, or a union the
    /// document does not import, one with an empty case, two cases of one
    /// record, or a case whose record has no deterministic CBOR; or a derived
    /// record whose alias the document imports another record under. `attr` is
    /// the attribute the refusal stands on, `value` its value as written, the
    /// record's `actual` when it is not empty.
    #[error("<invoke id=\"{invoke_id}\" {attr}=\"{value}\">: {detail}")]
    JournalReadSchema {
        invoke_id: String,
        attr: String,
        value: String,
        detail: String,
    },

    /// §scxml-G-7 — a `<sce:action>` `<sce:arg>` cannot be lowered to
    /// a typed native value: it is not a bare `_event.data.<field>`
    /// reference, the triggering event imports no EventSchema, or the
    /// referenced payload field is enum-typed (not natively representable).
    ///
    /// `observed` is what the record's row spells for the refusal — the
    /// argument's `expr` when one argument is at fault and the record
    /// names its `<sce:arg>`, the action's name when the refusal is about
    /// the action's arguments as a whole.
    #[error("<sce:action name=\"{name}\">: {detail}")]
    NativeActionArgument {
        name: String,
        detail: String,
        observed: String,
    },

    /// §scxml-G-7 — a `<sce:action name>` appears on more than one
    /// transition with incompatible argument signatures, so a single
    /// generated `Actions` trait method cannot serve every call site.
    #[error("<sce:action name=\"{name}\">: {detail}")]
    NativeActionSignatureConflict { name: String, detail: String },

    /// docs/adr/0038 — a `<sce:action released-by>` that cannot be honoured:
    /// it sits off an `<onentry>`, on an action that is not a duty, names no
    /// action of the document, names one that is not performed on the
    /// `<onexit>` of the same state, or names a release that is not itself a
    /// duty. `released_by` is the name the document writes; `detail` says
    /// which of the five it is.
    #[error("<sce:action name=\"{name}\" released-by=\"{released_by}\">: {detail}")]
    NativeActionRelease {
        name: String,
        released_by: String,
        detail: String,
    },

    /// Reserved `_mesh_*` `<param>` rule violation on
    /// `<invoke type="sce:mesh-rpc">` (SCE Mesh §9.5). Covers the four
    /// cases the spec calls out as hard build-time errors: the required
    /// `_mesh_event` is missing; `_mesh_event` (or any other reserved
    /// name) appears more than once; an unknown `_mesh_*` name is used
    /// (the prefix is reserved for future metadata); or
    /// `_mesh_deadline_ms` carries a non-integer value.
    ///
    /// `param` names the offending `<param name="...">` so consumers can
    /// target the repair at the exact child element; `detail` explains
    /// which specific rule was broken. One variant covers the whole
    /// family because the repair surface is uniform — the author must
    /// rename or retype the param — and an unstructured detail string
    /// follows the existing precedent of `IncompatibleAttributes`.
    #[error("<invoke type=\"sce:mesh-rpc\">: {detail} (param '{param}')")]
    MeshRpcReservedParam { param: String, detail: String },

    /// An SCXML attribute removed by SCE Mesh §13 path B still appears
    /// on a `<send>`. The migration window (parse-tolerant
    /// warning) is closed; presence of the attribute is
    /// a hard build error.
    ///
    /// `attribute` names the offending attribute including its
    /// `sce:` prefix (e.g. `sce:qos`); `event` carries the `<send
    /// event="...">` value when present for locator context.
    #[error("deprecated attribute {attribute} on <send{}> was removed in SCE Mesh §13 path B; pattern is now inferred from event-name conventions and RPC reply pairing from topology structure. Remove the attribute.",
             match event { Some(ev) => format!(" event=\"{ev}\""), None => String::new() })]
    RemovedAttribute {
        attribute: String,
        event: Option<String>,
    },

    /// `sce:` attributes on W3C-namespace elements that no reader of the
    /// document consumes (`crate::sce_attr`).
    ///
    /// ⚠ The grammar cannot refuse these: `schemas/sce-forge.xsd` takes a
    /// W3C element's attributes as `anyAttribute ##other lax`, which lets
    /// an undeclared `sce:*` through unvalidated. Before this refusal an
    /// annotation on an element SCE does not read it from — or a
    /// misspelled attribute — built with exit 0 and meant nothing.
    ///
    /// One variant for every such attribute in the document: each fans
    /// out to a record of its own, located at the attribute, so an author
    /// sees them all in one run rather than one per build.
    #[error("{}", unread_sce_summary(.0))]
    UnreadSceAttributes(Vec<crate::read_ledger::Unread>),

    /// Unqualified attributes on SCXML elements that the Recommendation
    /// does not define for them (`crate::scxml_attributes`).
    ///
    /// ⚠ The grammar cannot refuse these either (the same `lax` wrapper),
    /// and the parsers read only the attributes they know: `<state
    /// type="parallel">` built with exit 0 and was read as an ordinary
    /// compound state, so only its first child was ever entered.
    ///
    /// One variant for every such attribute in the document; each fans out
    /// to a record of its own, located at the attribute.
    #[error("{}", unknown_scxml_summary(.0))]
    UnknownScxmlAttributes(Vec<crate::scxml_attributes::NotAnScxmlAttribute>),

    /// Breaches of the content model the Recommendation gives each SCXML
    /// element (`crate::scxml_content_model`): a child it does not take (a
    /// `<transition>` written as a child of `<scxml>`, an `<initial>` under a
    /// `<parallel>`, a second `<datamodel>` in a state, a misspelt element),
    /// or one it lacks (an `<initial>` with no `<transition>`, a statechart
    /// whose root holds no state).
    ///
    /// ⚠ The parsers ask each element for its children by name, so a child
    /// written where none is asked for was dropped with exit 0: the
    /// `<transition>` under `<scxml>`, and the actions inside it (reported
    /// 2026-12-03).
    ///
    /// One variant for every breach in the document; each fans out to a
    /// record of its own, located at the tag it stands at: a child not taken
    /// is `validation/unexpected-child-element` at the child, a child lacked
    /// is `validation/missing-element` (or `validation/empty-collection` for
    /// the root's states) at the element that lacks it.
    #[error("{}", crate::scxml_content_model::summary(.0))]
    OutsideScxmlContentModel(Vec<crate::scxml_content_model::OutsideContentModel>),

    /// `<invoke type="sce:mesh-rpc">` is missing both `src` and
    /// `srcexpr`. Exactly one must be present (SCE_MESH.md §9.5).
    #[error("<invoke type=\"sce:mesh-rpc\"> must declare exactly one of `src` or `srcexpr` — both are missing. Add `src=\"#<machine>\"` for a build-time target, or `srcexpr=\"...\"` to pick among declared bindings at runtime.")]
    MeshRpcMissingTarget,

    /// `<invoke type="sce:mesh-rpc">` has both `src` and `srcexpr`. They
    /// are mutually exclusive (SCE_MESH.md §9.5).
    #[error("<invoke type=\"sce:mesh-rpc\"> declares both `src` and `srcexpr` — they are mutually exclusive. Keep only the one matching how the target is chosen (static vs runtime).")]
    MeshRpcDuplicateTarget,

    /// A bytes-typed slot's declared cap is exceeded by an upstream
    /// source's declared cap (helper return, `<send>` response). The
    /// inconsistency is static — the declarations themselves contradict
    /// each other before any runtime data flows.
    #[error("{procedure}: {detail}")]
    BytesMaxSizeViolation { procedure: String, detail: String },

    /// RFC §synth-5-A: a local `<sce:var>` or `<sce:foreach item>` reuses
    /// the name of a parameter (or another local) inside the same
    /// algorithm body. Read/write access becomes ambiguous in v1, so
    /// the parser rejects the reuse before lowering.
    #[error("algorithm: identifier '{name}' shadows {what}")]
    AlgorithmLocalShadowsParam { name: String, what: String },

    /// RFC §synth-5-A: `<sce:assign target=...>` writes to an l-value the
    /// algorithm body cannot mutate. v1 forbids assigning to a
    /// parameter (parameters are read-only) and to the foreach loop
    /// variable. `target` is the offending l-value text;
    /// `restriction` names which rule was hit.
    #[error("<sce:assign target=\"{target}\">: {restriction}")]
    AlgorithmLvalueUnsupported { target: String, restriction: String },

    /// RFC §synth-5-A: an algorithm declares a non-void `<sce:return type>`
    /// in the signature and a path reaches the end of its body without
    /// `<sce:return expr>`. A body that holds no union must end in a
    /// `<sce:return>`; one that holds a union may end where its tag's tests
    /// have returned on every case, a point no path passes (docs/adr/0092,
    /// section 6.1 item 4), and is refused while a case is left there.
    #[error(
        "algorithm: signature declares return type but a path reaches the end of the body \
         without <sce:return>"
    )]
    AlgorithmReturnMissing,

    /// RFC §synth-5-A + §synth-5-L (item C7 lowering): `<sce:foreach
    /// in="X">` where X resolves to neither (a) an algorithm signature
    /// param of type `bytes` nor (b) an `<sce:import
    /// kind="bounded-collection" as="X">` alias. Codegen-time check,
    /// fires from `lower_algorithm_stmt::Foreach`'s source dispatch.
    /// `candidates` is the sorted union of bytes-typed params + BC
    /// import aliases visible at the foreach call site.
    #[error("algorithm: <sce:foreach in=\"{src}\">: source does not resolve to a bytes param or a bounded-collection import alias")]
    AlgorithmForeachSourceNotIterable {
        src: String,
        candidates: Vec<String>,
    },

    /// RFC §synth-5-A + §synth-5-L (item C7 lowering): `<sce:call
    /// target>` names nothing its form reaches — the `alias` of
    /// `alias.method` is no `<sce:import as="...">` of the enclosing
    /// algorithm doc, or a bare target is no imported algorithm's alias.
    /// `reach` says which, and `candidates` is what that form does reach,
    /// sorted: every declared import alias for `alias.method`, the imported
    /// algorithms' for a bare target.
    #[error("algorithm: <sce:call target=\"{target}\">: alias '{alias}' is not {reach}")]
    AlgorithmCallTargetUnknown {
        target: String,
        alias: String,
        reach: CallReach,
        candidates: Vec<String>,
    },

    /// RFC §synth-5-A + §synth-5-L (item C7 lowering): dotted
    /// call's alias resolves but `method` is not in the kind's
    /// public-method set. For bounded-collection imports the closed
    /// callable set is `{find_by_index, get, get_by_slot, len,
    /// capacity}` (read-only — mutation is rejected separately via
    /// `algorithm/bc-mutation-forbidden`). For algorithm imports the
    /// only callable method name equals the imported algorithm's
    /// declared `name`.
    #[error("algorithm: <sce:call target=\"{target}\">: method '{method}' is not callable on import '{alias}' (kind={kind})")]
    AlgorithmCallTargetMethodUnknown {
        target: String,
        alias: String,
        method: String,
        kind: String,
        candidates: Vec<String>,
    },

    /// RFC §synth-5-A (algorithms are pure: no heap allocation, no
    /// closures, no exceptions/panics) + §synth-5-L (BC mutation
    /// API is `insert`/`remove`). Algorithm-body dispatch into a BC
    /// alias is read-only; `<sce:call target="bc_alias.insert">` or
    /// `bc_alias.remove` violates the purity contract.
    #[error("algorithm: <sce:call target=\"{target}\">: mutating bounded-collection method '{method}' is forbidden from algorithm body (algorithms are pure per RFC §5.A)")]
    AlgorithmBcMutationForbidden { target: String, method: String },

    /// RFC §synth-5-A v1 + §synth-5-L (item C7 lowering): `<sce:foreach
    /// in="<bc-alias>">` body declares a `<sce:var name="..."
    /// type="uint8">` — the legacy bytes-iteration pattern where the
    /// loop item is a `u8`. BC iteration carries the element-type, not
    /// `uint8`; the body cannot rely on `u8` semantics.
    #[error("algorithm: <sce:foreach in=\"{src}\"> over bounded-collection: body's <sce:var name=\"{var_name}\" type=\"uint8\"> uses the bytes-iteration pattern but '{src}' is a bounded-collection (item carries element-type)")]
    AlgorithmForeachSourceBcWithBytesItemType { src: String, var_name: String },

    /// RFC §synth-5-A (item C7 lowering): dotted `<sce:call
    /// target="alias.method">` argument count does not match the
    /// imported callable's signature arity. For algorithm imports the
    /// expected arity comes from the imported `<sce:signature>`'s
    /// `<sce:param>` count. BC methods have fixed arities (1-2 per
    /// §synth-5-L), validated by the same path.
    #[error("algorithm: <sce:call target=\"{target}\">: argument count {actual} does not match callable's arity {expected}")]
    AlgorithmCallArgCountMismatch {
        target: String,
        actual: usize,
        expected: usize,
    },

    /// SCE byte-buffer-build (SCE_FORGE.md §4.12): `<sce:append target="X">`
    /// where `X` is not a declared `<sce:var type="bytes">` buffer local
    /// (a scalar, a parameter, the foreach item, or an undeclared name).
    /// `candidates` is the sorted list of visible bytes-buffer names so the
    /// authoring loop can retarget.
    #[error("algorithm: <sce:append target=\"{target}\">: '{target}' is not a declared bytes buffer (declare it with <sce:var type=\"bytes\" capacity=\"N\"/>)")]
    AlgorithmAppendTargetNotBuffer {
        target: String,
        candidates: Vec<String>,
    },

    /// SCE byte-buffer-build (SCE_FORGE.md §4.12): the static type of an
    /// `<sce:append expr>` is none its buffer takes. A byte buffer takes a
    /// `uint8` (single-byte push), `bytes` (extend) or a `string`, whose
    /// UTF-8 bytes extend it (docs/adr/0187, D1): appending a wider integer
    /// would silently truncate, so the author must narrow it to a `uint8`
    /// first. A text buffer takes a text or the code point an unsigned
    /// integer of at most 32 bits names (docs/adr/0184, D3). `takes` names the
    /// types the buffer takes, which the wire reports as `expected`; `got`
    /// names the inferred type; `observed` is the appended expression as
    /// written, which is what the wire reports as `actual`.
    ///
    /// ⚠ `actual` used to be `got` — the type SCE inferred, `uint16`, which
    /// the row does not spell: what the author edits is the expression
    /// (SCE_ERROR_CONTRACT §2.1).
    #[error(
        "algorithm: <sce:append target=\"{target}\">: expr must be {}, got {got}",
        .takes.join(" or ")
    )]
    AlgorithmAppendTypeMismatch {
        target: String,
        /// The types the buffer takes: `uint8`, `bytes` and `string` for a
        /// byte buffer (docs/adr/0187, D1), a `string` and an unsigned integer
        /// of at most 32 bits, the code point it names, for a text buffer
        /// (docs/adr/0184, D3).
        takes: Vec<String>,
        got: String,
        observed: Option<String>,
    },

    /// SCE_FORGE.md §3.4.1, the integer arithmetic contract: an integer
    /// operation the range analysis ([`crate::forge::int_ranges`]) cannot
    /// prove safe — it can overflow its width, divide by zero, divide a
    /// signed MIN by -1, or store a value where a narrower integer type is
    /// declared that the type cannot hold — in an algorithm that does not declare
    /// `<sce:return may-fail="true">`. The backends disagree on such a result,
    /// so without the declaration there is nothing any of them may return.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — declare
    /// `may-fail` so the failure reaches the caller, or guard the operation so
    /// the analysis proves it safe. `observed` is the operation as written.
    #[error(
        "algorithm '{algorithm}': `{operation}` can {hazard} ({ty}), and the algorithm does not \
         declare <sce:return may-fail=\"true\"> — declare it, or guard the operation so it cannot"
    )]
    AlgorithmUndeclaredIntegerFailure {
        algorithm: String,
        operation: String,
        /// What the operation can do: `overflow`, `divide by zero`,
        /// `divide the minimum by -1`, `leave the type it is stored in`,
        /// `read outside its collection`, `shift by a count below 0`,
        /// `append a code point that is no Unicode scalar value`, or
        /// `take a value that is no finite number`.
        hazard: String,
        /// The integer or decimal type the operation computes in — for a
        /// store, the type of the place.
        ty: String,
        observed: Option<String>,
    },

    /// SCE_FORGE.md §4.12, byte-buffer-build: an `<sce:append>` the range
    /// analysis ([`crate::forge::int_ranges`]) cannot prove keeps its buffer
    /// within the capacity the buffer's type states, in an algorithm that does
    /// not declare `<sce:return may-fail="true">`: any append of one that
    /// returns a byte string, and an append to a list of any (the list's bound
    /// being part of its type, [`crate::forge::int_ranges::list_appends_are_proven`]).
    /// Such an algorithm states no failure, so an append past the capacity has
    /// no failure to become: every such append is proven and written with no
    /// failure to hand on, or the algorithm is refused here, before any backend
    /// renders.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — declare
    /// `may-fail` so the failure reaches the caller, or guard the append so
    /// the analysis proves the length it reaches. `observed` is the appended
    /// expression as written.
    #[error(
        "algorithm '{algorithm}': the append of `{appended}` to `{buffer}` is not proven to keep \
         it within {capacity} ({reached}), and the algorithm does not declare \
         <sce:return may-fail=\"true\"> — declare it, or guard the append so the length it \
         reaches is bounded"
    )]
    AlgorithmAppendPastCapacity {
        algorithm: String,
        /// The buffer appended to.
        buffer: String,
        /// The appended expression, as written.
        appended: String,
        /// The capacity the buffer's type states: `its 8 bytes`, `its 64
        /// elements`, or `its bound, which the build gives no number`.
        capacity: String,
        /// What the analysis proved of the length the append reaches: `it can
        /// reach 9 bytes`, or `no bound on the length it reaches is proven`.
        reached: String,
        observed: Option<String>,
    },

    /// SCE_FORGE.md §3.4.1: a text, or an optional text or byte string, stored
    /// whole where its type states a bound the range analysis cannot prove it
    /// within, and no failure takes its place when the body runs: in a local of
    /// an algorithm that does not declare `<sce:return may-fail="true">`, or in
    /// the optional value an algorithm returns, whatever it declares. Every
    /// proof reads such a place at the bound its type states, so what is put
    /// in it is held to that bound or refused here.
    ///
    /// No `fix`: two repairs are right (take the failure, or guard the
    /// store), and the record cannot choose.
    #[error(
        "algorithm '{algorithm}': `{value}` is not proven within {bound} of {place} ({holds}) — \
         {repair}"
    )]
    AlgorithmValuePastBound {
        algorithm: String,
        /// The value, as written.
        value: String,
        /// Where it is stored: `the local `held``, or `the value it
        /// returns`.
        place: String,
        /// The bound the place's type states: `the 16 bytes`, or `the bound,
        /// which the build gives no number,`.
        bound: String,
        /// What the analysis proved of the value: `it can hold 512 bytes`, or
        /// why nothing bounds it.
        holds: String,
        /// The two ways out of it.
        repair: String,
        observed: Option<String>,
    },

    /// SCE_FORGE.md §3.4.1: a `<sce:require>` precondition in an algorithm
    /// that does not declare `<sce:return may-fail="true">`. A precondition
    /// that does not hold fails to the caller, and without the declaration
    /// the algorithm has no failure to hand it.
    ///
    /// No `fix`: two repairs are right — declare `may-fail`, or drop the
    /// precondition — and the record cannot choose.
    #[error(
        "algorithm '{algorithm}': <sce:require cond=\"{cond}\"> fails to the caller, and the \
         algorithm does not declare <sce:return may-fail=\"true\"> — declare it, or drop the \
         precondition"
    )]
    AlgorithmRequireWithoutMayFail { algorithm: String, cond: String },

    /// docs/adr/0205, D3: a call of an imported codec's decode, or of an
    /// encode its codec declares `sce:encode-may-fail` for, in an algorithm
    /// that does not declare `<sce:return may-fail="true">`. The call fails
    /// to the algorithm, and without the declaration the algorithm has no
    /// failure to hand its caller. `call` is the call as `<alias>.<method>`.
    ///
    /// No `fix`: two repairs are right — declare `may-fail`, or take the
    /// call out of the body — and the record cannot choose.
    ///
    /// Wire code: `algorithm/codec-call-without-may-fail`.
    #[error(
        "algorithm '{algorithm}': `{call}` can fail, and the algorithm does not declare \
         <sce:return may-fail=\"true\"> — declare it, or take the call out of the body"
    )]
    AlgorithmCodecCallWithoutMayFail { algorithm: String, call: String },

    /// docs/adr/0108, D6 item 2: an `inout` map or set parameter on an
    /// algorithm that declares `<sce:return may-fail="true">`. A failure ends
    /// a statechart's statement with its state as it was, and a call that had
    /// already written half a table could not keep that promise, so a slot
    /// written in place is given only to an algorithm proven never to fail.
    /// `value` is the `inout` attribute's value, the record's `actual`.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — drop
    /// `may-fail` where the analysis proves the body cannot fail, or return
    /// the new map from the `may-fail` algorithm instead.
    ///
    /// Wire code: `algorithm/inout-on-may-fail`.
    #[error(
        "algorithm '{algorithm}': <sce:param name=\"{param}\" inout=\"{value}\"> is written in \
         place, and the algorithm declares <sce:return may-fail=\"true\"> — a failure would \
         leave the map half written, so an inout slot is given only to an algorithm that \
         cannot fail: drop may-fail, or return the new map instead (docs/adr/0108, D6)"
    )]
    AlgorithmInoutOnMayFail {
        algorithm: String,
        param: String,
        value: String,
    },

    /// SCE_FORGE.md §4.12: a statement written after the `<sce:else>` of its
    /// `<sce:if>`. The else branch is what `<sce:else>` contains; an
    /// `<sce:if>` ends with it. `statement` and `else_tag` are the two tags
    /// as the document spells them, `statement` the record's `actual`; the
    /// record is placed on the statement and carries the `<sce:else>` as a
    /// `must-follow` site.
    ///
    /// ⚠ Until 2026-11-23 such a statement was read into the then branch. An
    /// author who wrote SCXML's separator form, `<sce:else/>` with the else
    /// branch after it, got the else branch's statements run under the
    /// condition and an empty else, and `check` said nothing.
    ///
    /// No `fix`: the statement may belong to either branch, and the record
    /// cannot choose.
    ///
    /// Wire code: `algorithm/statement-after-else`.
    #[error(
        "<{statement}> is written after <{else_tag}> in the same <sce:if>: the else branch is \
         what <{else_tag}> contains, not what follows it (unlike SCXML's <else/>, which \
         separates the branches) — move the statement inside <{else_tag}>, or before it"
    )]
    AlgorithmStatementAfterElse { statement: String, else_tag: String },

    /// docs/adr/0169, D2.4: a parameter of a list, a map, a set, a text or a
    /// byte string, an optional one among them, whose type states no bound. A
    /// parameter is a view of its argument, and its bound is the precondition
    /// of every call: the most the argument holds, which a call from a
    /// document is held to and the range analysis reads `len` of the
    /// parameter as at most. `ty` is the type as the document spells it, the
    /// record's `actual`.
    ///
    /// No `fix`: the bound is the most any caller hands the parameter, which
    /// the author chooses (D9), and no number the record could name is it. The
    /// message names the command that lists what the calls of a set of
    /// documents hand it (`sce-codegen param-bounds`, the amendment of
    /// 2026-12-17).
    ///
    /// Wire code: `algorithm/param-unbounded`.
    #[error(
        "algorithm '{algorithm}': <sce:param name=\"{param}\" type=\"{ty}\"> states no bound — a \
         parameter of a list, a map, a set, a text or a byte string states the most its \
         argument holds, which every call is held to (docs/adr/0169, D2): write it in the \
         type's outermost bracket, a number, a named limit (`name=N`) or a bound parameter \
         (`list<T>[N]`, `bytes[N]`, `optional<string[N]>`); `sce-codegen param-bounds` over \
         the documents that call it lists the least bound every call fits"
    )]
    AlgorithmParamUnbounded {
        algorithm: String,
        param: String,
        ty: String,
    },

    /// docs/adr/0169, D2.3: a `<sce:while>` that states no `max-iter`, the
    /// most passes it makes. Every loop of an algorithm is bounded: a
    /// `<sce:foreach>` by the collection it walks, a `<sce:while>` by the
    /// number it states. `cond` is the loop's condition as the document
    /// spells it, the record's `actual`, on the row the loop begins.
    ///
    /// Wire code: `algorithm/while-unbounded`.
    #[error(
        "algorithm '{algorithm}': <sce:while cond=\"{cond}\"> states no max-iter — every loop of \
         an algorithm states the most passes it makes (docs/adr/0169, D2): add max-iter, a \
         number, a named limit (`name=N`) or, in a generic, an expression of its bound \
         parameters"
    )]
    AlgorithmWhileUnbounded { algorithm: String, cond: String },

    /// docs/adr/0169, D2 item 5: the cost of a call of an algorithm, or of a
    /// macrostep of a statechart, is a term of the bounds the document states
    /// ([`crate::forge::cost_term`]), and its value at the build's limits
    /// passes the budget that holds it: the one the document declares
    /// (`<sce:budget ticks>`), the default of its kind, or the reaction budget
    /// a deployment declares. `term` is the term as a reader reads it
    /// (`7*|known|^2 + 3*|known| + 6`), `at` the value of each bound it
    /// reads at this build, `value` its value there, the record's `actual`,
    /// and `parts` what a macrostep's cost is made of: the microstep that
    /// starts it and each one after it, each at most what it costs
    /// (`crate::macrostep_cost::MacrostepCost::parts`), empty for a call.
    /// A budget a deployment declares is judged where the deployment is read,
    /// at `generate` (`by_deployment`); every other at `validation`.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — make
    /// the work smaller, or declare the budget the work needs, which a
    /// reviewer reads.
    ///
    /// Wire code: `obligation/cost-over-budget`.
    #[error(
        "{subject}: the cost of {what} is at most `{term}` ticks{at}, {value} in all{parts}, past {budget} — {remedy} (docs/adr/0169, D2)"
    )]
    ObligationCostOverBudget {
        /// `algorithm 'name'` or `statechart 'name'`.
        subject: String,
        /// `a call` or `a macrostep`.
        what: String,
        term: String,
        /// Each bound the term reads, at its value at this build, after a
        /// comma; empty for a term that reads no bound.
        at: String,
        value: String,
        /// What the cost is made of, in parentheses after its value: a
        /// macrostep's first microstep and each one after it; empty for a
        /// cost read whole.
        parts: String,
        /// The budget and where it comes from.
        budget: String,
        /// What makes the document pass.
        remedy: String,
        by_deployment: bool,
    },

    /// docs/adr/0169, D4: an exemption states why the obligation it names is
    /// waived (`<sce:exempt reason>`), so a reviewer reads the reason where the
    /// obligation stands and the obligation manifest lists it. One whose reason
    /// is absent or empty waives nothing and is refused where it is read.
    ///
    /// No `fix`: the reason is the author's to write.
    ///
    /// Wire code: `obligation/exemption-without-reason`.
    #[error(
        "<sce:exempt obligation=\"{obligation}\">: an exemption states why the obligation is waived, and this one states no reason — write reason=\"...\", and answers=\"...\" where a record or an open debt answers it (docs/adr/0169, D4)"
    )]
    ObligationExemptionWithoutReason { obligation: String },

    /// docs/adr/0169, D4: an exemption waives an obligation the generator
    /// derives, so one that waives none is refused, and a stale one cannot
    /// outlive its cause: a cost exemption of a call or a macrostep within its
    /// budget, or whose cost has no value at the build's limits, and an
    /// exemption of a kind no obligation is derived of. `subject` is what it
    /// stands on, `why` what the generator derives there. `actual` is the
    /// obligation it names.
    ///
    /// No `fix`: the repair is to remove it, or to make the obligation it names
    /// one the document fails, and the record cannot tell which.
    ///
    /// Wire code: `obligation/exemption-matches-nothing`.
    #[error(
        "{subject}: the exemption of `{obligation}` waives no obligation the generator derives — {why}; remove it, so that an exemption cannot outlive its cause (docs/adr/0169, D4)"
    )]
    ObligationExemptionMatchesNothing {
        subject: String,
        obligation: String,
        why: String,
    },

    /// docs/adr/0169, D4: well-formedness, totality, termination and a bound
    /// (D2 items 1 to 4) are never exempted, since the generated code relies on
    /// each for its memory and its progress, and no decision lets an author
    /// waive the inductive obligations of a machine's state or a seam's
    /// contract: only a cost budget and a property a construct requires (D3)
    /// may be. `what` is the obligation as a reader names it, `decision` the
    /// one that derives it; `actual` is the kind the exemption names.
    ///
    /// No `fix`: the repair is to discharge the obligation, which the record
    /// cannot write.
    ///
    /// Wire code: `obligation/exemption-not-exemptible`.
    #[error(
        "<sce:exempt obligation=\"{obligation}\">: {what} ({decision}) is never exempted, since the generated code relies on it — only a cost budget (`cost`) and a property a construct requires (docs/adr/0169, D3) may be (docs/adr/0169, D4)"
    )]
    ObligationExemptionNotExemptible {
        obligation: String,
        what: String,
        decision: String,
    },

    /// docs/adr/0169, D2 item 5: a document declares a budget
    /// (`<sce:budget ticks>`), and the cost it holds has no value at the
    /// build's limits: a macrostep whose length the bound of its internal
    /// queue does not bound, or a term that reads a length no bound states. A
    /// cost with no value is never compared with a budget, so the budget would
    /// read as a bound and bind nothing. `why` says what leaves the cost
    /// without a value, `written` is the budget as the document writes it, the
    /// record's `actual`.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — a cost
    /// the build bounds, or no budget.
    ///
    /// Wire code: `obligation/budget-over-unbounded-cost`.
    #[error(
        "{subject}: the cost of {what} has no value at this build, so {budget}, holds nothing: {why} — bound the cost, or remove the <sce:budget> (docs/adr/0169, D2)"
    )]
    ObligationBudgetOverUnboundedCost {
        /// `algorithm 'name'` or `machine 'name'`.
        subject: String,
        /// `a call` or `a macrostep`.
        what: String,
        /// The budget and where it comes from.
        budget: String,
        /// What leaves the cost without a value at this build.
        why: String,
        written: String,
    },

    /// docs/adr/0169, D2 item 4: a part of a machine's state has no bound. The
    /// bound of its internal queue finds a loop
    /// ([`crate::internal_queue_bound::Unproven::Loop`]): an internal event
    /// whose microstep raises what leads back to it through transitions that
    /// need no condition (a handler of `error.execution` that runs a statement
    /// that can fail, among them a count by `+ 1` at its largest value), or
    /// an eventless guard that can fail. The queue grows without end. Judged where
    /// every lane writes a machine, from the model the Rust lowering leaves
    /// ([`crate::internal_queue_bound::as_lowered`]), so it is alike on every
    /// lane. `reason` is the loop as the bound names it.
    ///
    /// No `fix`: which transition to change is the author's decision.
    ///
    /// Wire code: `obligation/state-unbounded`.
    #[error(
        "machine '{machine}' holds a part of its state with no bound: {reason} (docs/adr/0169, D2)"
    )]
    ObligationStateUnbounded {
        /// The machine's name.
        machine: String,
        /// The loop, as the bound of the internal queue names it.
        reason: String,
    },

    /// SCE_FORGE.md §4.6, docs/adr/0065 §3: a codec that does not declare
    /// `sce:encode-may-fail="true"` states that its encode is total, and the
    /// encode refuses a value its source admits at `element`. Reported once
    /// for each place the encode refuses.
    ///
    /// No `fix`: two repairs are right and the record cannot choose — declare
    /// `sce:encode-may-fail="true"`, or change the grammar so the refusal is
    /// gone (a wider field, a bound the value's type already keeps).
    #[error(
        "codec '{codec}': the encode refuses a value at `{element}`: {reason} ({kind}), and the \
         codec does not declare sce:encode-may-fail=\"true\" — declare it, or change the grammar \
         so the encode cannot refuse there"
    )]
    CodecUndeclaredEncodeRefusal {
        codec: String,
        element: String,
        /// The error the encode returns there (`LengthOutOfRange`, …), or
        /// that a codec it holds refuses.
        kind: String,
        reason: String,
    },

    /// SCE_FORGE.md §4.6, docs/adr/0065 §3: a codec declares
    /// `sce:encode-may-fail="true"` and its encode refuses no value. A
    /// declaration that is not true tells every consumer to handle an error
    /// that cannot occur.
    #[error(
        "codec '{codec}' declares sce:encode-may-fail=\"true\", and its encode refuses no value \
         — drop the declaration"
    )]
    CodecEncodeMayFailWithoutRefusal { codec: String },

    /// docs/adr/0163, D2 and D3: a grammar codec fails one of the checks that
    /// prove it reads every text one way and prints back what it reads, or a
    /// part binds a field or a type it does not fit. `check` names which,
    /// each its own `grammar/*` code; `element` and `name` the part refused,
    /// and `detail` why, with a witness text where the check has one.
    ///
    /// No `fix`: the repair is a change to the grammar its author chooses.
    #[error("codec '{codec}' (sce:encoding=\"grammar\"): the {element} `{name}` {detail}")]
    Grammar {
        check: crate::forge::grammar::Check,
        codec: String,
        element: String,
        name: String,
        detail: String,
    },

    /// A deployment's capacity for a codec's field that no form can hold
    /// (docs/adr/0077 §7): it names no field of the codec, a field a form
    /// stores nothing of, nothing at all, or more than the field's bound. The
    /// repair is the deploy input's, and `rule` says which.
    #[error("the deployment's capacity for '{codec}.{field}' is refused: {rule}")]
    CodecCapacityInvalid {
        codec: String,
        field: String,
        rule: String,
    },

    /// docs/adr/0077 §7, a walk moves: a list that states no `max-count` and
    /// whose entry can take no bytes. A bound is what would end its walk, and a
    /// frame cannot: read to the end of the frame it never gets there, and read
    /// by count it runs as many times as the frame says, reading nothing.
    #[error(
        "codec '{codec}': the list `{field}` states no max-count and its entry can take no \
         bytes, so no frame ends its walk — state a max-count, or give the entry a byte it \
         always writes"
    )]
    CodecListCannotMove { codec: String, field: String },

    /// RFC §synth-5-B variant primitive: the variant's enumerated
    /// arms don't cover the tag field's value domain AND no
    /// `<sce:default>` arm catches the unenumerated values. At least
    /// one tag value would reach the runtime decoder with no matching
    /// branch — author resolves by adding `<sce:default type="..."/>`
    /// or by enumerating every missing tag value explicitly. The
    /// `domain_size` is `Some(N)` for practically enumerable tag types
    /// (uint8 = 256, uint16 = 65536); `None` for uint32 / uint64 whose
    /// domain is too large to enumerate.
    ///
    /// `left` names a tag the arms do not name and no refusal that names no
    /// feature covers (docs/adr/0100 §2.2: exhaustiveness is a partition), and
    /// the world or the use it is left in; `None` where no tag is named.
    #[error(
        "codec '{codec}': variant on tag '{tag_field}' (type {tag_type}) has {arm_count} arm(s) but no <sce:default> declared{}{} — at least one tag value would have no matching arm at runtime; add <sce:default type=\"...\"/> or enumerate the missing values explicitly",
        match domain_size {
            Some(n) => format!(" (tag type domain has {n} values)"),
            None => String::new(),
        },
        match left {
            Some(left) => format!(", and {left}"),
            None => String::new(),
        }
    )]
    CodecVariantArmUnreachable {
        codec: String,
        tag_field: String,
        tag_type: String,
        arm_count: usize,
        domain_size: Option<u64>,
        left: Option<String>,
    },

    /// Variant default-arm uniformity rule: more than one
    /// `<sce:arm default="true"/>` declared inside the same
    /// `<sce:variant>`. The `default` attribute steers the outer
    /// codec's `Default::default()` to a single deliberately-chosen
    /// arm — two declarations are ambiguous and the parser refuses
    /// to silently pick one. Author resolves by removing the
    /// `default="true"` from all but the intended arm. Distinct
    /// from `<sce:default>` (catch-all for unknown tag values),
    /// which the parser still permits at most once per RFC §synth-5-B.
    #[error(
        "codec '{codec}': <sce:variant> declares more than one <sce:arm default=\"true\"/> \
         (first arm value={first_arm_value:#x}, second arm value={second_arm_value:#x}) — \
         only one arm may be marked the Default-trait starting value; remove \
         default=\"true\" from all but the intended arm. (The catch-all \
         <sce:default> element is unrelated and still permitted once.)"
    )]
    CodecVariantDuplicateDefaultArm {
        codec: String,
        first_arm_value: u64,
        second_arm_value: u64,
    },

    /// Variant default-arm uniformity rule: an outer
    /// `<sce:arm value="X"/>` declares X as the wire-dispatch
    /// value, but the inner codec it points at declares a
    /// different `<sce:flag value="Y"/>` on its matching
    /// peek-byte flag. Round-trip would land the wrong arm at
    /// decode time (peek byte = Y ≠ X) for any default-constructed
    /// inner instance. Applies to every arm — the wire-MID baked
    /// on the inner codec is intrinsic to its identity, not to
    /// whether it is the variant's Default-trait starting arm.
    /// Author resolves by aligning either the outer arm value or
    /// the inner flag value. `inner_flag_attr` is the attribute that states
    /// the inner flag's constant: `value`, or `fixed` (docs/adr/0100 §3).
    #[error(
        "codec '{codec}': <sce:arm value={arm_value:#x}/> selects inner codec \
         '{inner_codec}' but that codec declares <sce:flag name='{inner_flag}' \
         {inner_flag_attr}={inner_flag_value:#x}/> on its dispatch field — outer arm value and \
         inner flag value must match for round-trip dispatch to resolve to the same \
         arm; align one to the other"
    )]
    CodecVariantArmMidMismatch {
        codec: String,
        arm_value: u64,
        inner_codec: String,
        inner_flag: String,
        inner_flag_attr: &'static str,
        inner_flag_value: u64,
    },

    /// Variant default-arm uniformity rule: an outer
    /// `<sce:arm value="X"/>` selects an inner codec, but that
    /// codec's matching peek-byte flag does NOT declare a
    /// `value="..."` constant. Without a baked wire-MID the
    /// inner's `Default::default()` zero-fills the dispatch byte
    /// and a standalone encode of the default-constructed inner
    /// produces wire bytes that decode into the catch-all (or a
    /// different) arm. Applies to every arm — the inner codec's
    /// wire-MID is intrinsic to its identity, not gated on
    /// whether the arm is the variant's Default-trait starting
    /// arm. Author resolves by adding `value="..."` to the inner
    /// codec's flag whose bit-range matches the variant's peek
    /// byte.
    #[error(
        "codec '{codec}': <sce:arm value={arm_value:#x}/> selects inner codec \
         '{inner_codec}', but '{inner_codec}' does not declare a <sce:flag value=\"...\"/> \
         constant on its dispatch field — the inner's Default would zero-fill the wire byte \
         and break round-trip; add <sce:flag name='{expected_flag}' value={arm_value:#x}/> \
         to '{inner_codec}'"
    )]
    CodecVariantArmInnerMidUndeclared {
        codec: String,
        arm_value: u64,
        inner_codec: String,
        expected_flag: String,
    },

    /// docs/adr/0100 §1.2: a flag dispatched inside the importing variant's own
    /// tag, at an arm or at the `<sce:default>`, takes its bits from the tag,
    /// and the caller-tag body it is handed to names no arm with a value those
    /// bits can hold. At a known arm the tag is its `value` (`arm_value`
    /// `Some`); at the default arm it is any tag the default is admitted with
    /// (`arm_value` `None`). The body has no `<sce:default>` to catch it.
    /// The repair is the author's: an arm in the body, a default in the body,
    /// or another tag for the outer arm.
    #[error(
        "codec '{parent_codec}': <sce:variant-dispatch flag=\"{carrier}.{flag}\"/> on import \
         '{embedded_alias}' lies inside the variant's tag, so {} hands '{embedded_codec}' the \
         value {value:#x}, and '{embedded_codec}' names no arm with it and has no \
         <sce:default>; give '{embedded_codec}' an arm for {value:#x} or a <sce:default>, or \
         {}",
        arm_value
            .map(|v| format!("the arm value={v:#x}"))
            .unwrap_or_else(|| "the default arm, with a tag no arm names,".to_string()),
        if arm_value.is_some() {
            "choose an arm tag whose bits name an arm of its body"
        } else {
            "name the tags that carry the value with arms of their own"
        }
    )]
    CodecVariantDispatchArmTagUnmatched {
        parent_codec: String,
        /// The outer arm's tag, or `None` for the `<sce:default>` arm.
        arm_value: Option<u64>,
        embedded_alias: String,
        embedded_codec: String,
        carrier: String,
        flag: String,
        /// The value the dispatched flag takes that the body names no arm with.
        value: u64,
        /// The tags the body's arms are chosen by.
        named: Vec<u64>,
    },

    /// docs/adr/0100 §1.1, §3: a declaration states an element another
    /// declaration of the codec derives, so the element would have two
    /// sources (docs/adr/0058 §1). `element` names it, `declaration` the one
    /// refused and `derived_by` the other. The cases it is raised for: a
    /// chain that ends on a flag of its entry codec (`entry-flag-name`) whose
    /// variant's tag covers that flag, so the arm the entry holds and the
    /// chain would both set it, and an entry's identity would depend on where
    /// it stands, or that the entry codec fixes; a fixed value (`fixed`,
    /// `sce:fixed`) on a length or count field, a variant's tag or a flag it
    /// covers, or a dispatched flag; a `sce:present-if` that reads a fixed
    /// flag; and an element that declarations of two kinds derive (docs/adr/0058
    /// §1), a variant's tag and a dispatch, a length and a count, or a dispatch
    /// and a gate of one flag. The repair is the author's: remove one of the
    /// two declarations (for a flag a tag covers, leave it out of the tag with
    /// `tag-except`), or give one of them an element of its own.
    #[error(
        "codec '{codec}': {declaration} states {element}, and {derived_by} derives it; an \
         element one declaration derives is stated by no other, so remove one of the two"
    )]
    CodecConstraintOnDerivedElement {
        codec: String,
        element: String,
        declaration: String,
        derived_by: String,
    },

    /// docs/adr/0100 §1.3: a `sce:present-if` reads a flag or an input at a
    /// width its reading does not take. A one-bit flag or input is a truth
    /// value and is not compared (one spelling for one test); a wider one is
    /// read only through a comparison, with a constant its width holds.
    /// `operand` is what the formula reads, `width` its bits, `expected` what
    /// the reading takes, and `reason` the rule and the spelling that reads
    /// it.
    #[error(
        "codec '{codec}': sce:present-if=\"{predicate}\" on field '{field}' reads \
         '{operand}', which is {width} bit(s) wide; {reason}"
    )]
    CodecPredicateOperandWidth {
        codec: String,
        field: String,
        predicate: String,
        operand: String,
        width: u32,
        expected: String,
        reason: String,
    },

    /// docs/adr/0100 §2.1: a `<sce:refuse>` covers no tag outside the arms of
    /// its variant, so no decode reaches it: its value sets a bit outside its
    /// mask, or every tag it covers is one an arm names. `mask` and `value`
    /// are as written; `reason` says which.
    #[error(
        "codec '{codec}': <sce:refuse mask=\"{mask}\" value=\"{value}\"> of the variant on \
         '{tag}' covers no tag outside its arms: {reason}; a refusal that refuses no tag is \
         removed"
    )]
    CodecVariantRefuseUnreachable {
        codec: String,
        tag: String,
        mask: String,
        value: String,
        reason: String,
    },

    /// docs/adr/0100 §2.2: a variant's `<sce:default>` reaches no tag, the arms
    /// and the refusals that name no feature covering every tag of its domain.
    #[error(
        "codec '{codec}': the <sce:default type=\"{body}\"> of the variant on '{tag}' reaches no \
         tag: its arms and the refusals that name no feature cover every tag of it; remove the \
         <sce:default>"
    )]
    CodecVariantDefaultUnreachable {
        codec: String,
        tag: String,
        body: String,
    },

    /// docs/adr/0100 §5.1: a `<sce:repeat until="unmatched">` reads an element
    /// that is not a codec whose variant dispatches on a flag of a byte it
    /// peeks and has no `<sce:default>`. `element` is the import alias it
    /// names, `reason` what that codec is instead.
    #[error(
        "codec '{codec}': <sce:repeat id='{field}' until=\"unmatched\"> reads '{element}', \
         {reason}; a list that ends before a byte its element names no arm for reads a codec \
         whose variant dispatches on a flag of a byte it peeks and has no <sce:default>"
    )]
    CodecRepeatUntilUnmatchedElement {
        codec: String,
        field: String,
        element: String,
        reason: String,
    },

    /// docs/adr/0100 §5.3: what follows a `<sce:repeat until="unmatched">` can
    /// begin with a byte whose tag the list's element names or refuses, so the
    /// list cannot tell its end from its next element. `follower` is what
    /// follows, `tags` the element's tags both can begin with.
    #[error(
        "codec '{codec}': <sce:repeat id='{field}' until=\"unmatched\"> is followed by \
         {follower}, which can begin with a byte whose tag the list's element names or \
         refuses ({}); the list could not tell where it ends",
        tags.join(", ")
    )]
    CodecRepeatUntilUnmatchedAmbiguous {
        codec: String,
        field: String,
        follower: String,
        tags: Vec<String>,
    },

    /// docs/adr/0173 decision 5: a `<sce:tlv-chain>` states a part of its
    /// admission and not the statement it belongs to. Admission is one
    /// statement headed by `unknown-mandatory="refuse"`, which reads the
    /// identity off `entry-id` and the mark off `mandatory-flag`, and whose
    /// `<sce:known>` children name the identities the chain knows: the head
    /// states both of those, and a part states the head. `stated` is what the
    /// chain states, `missing` what it needs beside it.
    #[error(
        "codec '{codec}': <sce:tlv-chain id='{chain}'> states {stated} without {missing}; a \
         chain's admission is unknown-mandatory=\"refuse\" with the mandatory-flag it reads \
         and the entry-id its known identities are values of, and mandatory-flag and \
         <sce:known> are parts of it"
    )]
    CodecChainAdmissionIncomplete {
        codec: String,
        chain: String,
        stated: String,
        missing: String,
    },

    /// docs/adr/0173 decision 5: a chain's admission knows one identity
    /// twice; each `<sce:known>` names one identity and its repeat rule.
    /// `id` is the identity as the second `<sce:known>` spells it.
    #[error(
        "codec '{codec}': <sce:tlv-chain id='{chain}'> knows the identity {id} more than \
         once; each identity is named by one <sce:known>, which says its repeat rule"
    )]
    CodecChainKnownIdDuplicate {
        codec: String,
        chain: String,
        id: String,
    },

    /// docs/adr/0173 decision 5: a chain's `mandatory-flag` names no one-bit
    /// flag of the carrier its `entry-id` reads in the entry codec `entry`.
    /// The mark is one bit of the carrier the identity is read from, so the
    /// scan reads both off one number. `flag` is the flag as written,
    /// `carrier` the carrier `entry-id` reads, `candidates` its one-bit
    /// flags.
    #[error(
        "codec '{codec}': <sce:tlv-chain id='{chain}'> mandatory-flag=\"{flag}\" names no \
         one-bit flag of '{carrier}', the carrier of '{entry}' its entry-id reads; the flag \
         that marks an entry mandatory is one bit of the carrier its identity is read from"
    )]
    CodecChainMandatoryFlagNotCarrierBit {
        codec: String,
        chain: String,
        flag: String,
        carrier: String,
        entry: String,
        candidates: Vec<String>,
    },

    /// docs/adr/0173 decision 5: a chain knows an identity no entry has:
    /// one with a bit outside the identity its `entry-id` reads, or with the
    /// flag that marks an entry mandatory set, which an identity has clear.
    /// `id` is the identity as written, `why` which of the two, and `mask`
    /// the bits an identity may set.
    #[error(
        "codec '{codec}': <sce:tlv-chain id='{chain}'> knows the identity {id}, which {why}; \
         a known identity is a value of the chain's entry-id with the mandatory flag clear, \
         within the bits {mask:#x}"
    )]
    CodecChainKnownIdOutsideIdentity {
        codec: String,
        chain: String,
        id: String,
        why: String,
        mask: u64,
    },

    /// Variant default-arm uniformity rule: the
    /// `<sce:variant>` declares no `<sce:arm default="true"/>` —
    /// every variant must name a deliberate default arm so the
    /// outer codec's `Default::default()` does not fall back to
    /// the implicit "first declared arm" convention (which led to
    /// the default-arm fallback defect). Author resolves by adding
    /// `default="true"` to the intended arm. Distinct from
    /// `<sce:default>` (catch-all for unknown tag values), which
    /// may or may not coexist on the same variant.
    #[error(
        "codec '{codec}': <sce:variant> declares no <sce:arm default=\"true\"/> — \
         every variant must mark one arm as the deliberate Default-trait starting \
         value so codegen does not implicitly pick the first declared arm; add \
         default=\"true\" to the intended arm. (The catch-all <sce:default> \
         element is a separate concept and does not satisfy this requirement.)"
    )]
    CodecVariantNoDefaultArm { codec: String },

    /// docs/adr/0072: an arm that every build of the codec holds names a
    /// build feature, which would leave it out of the builds without that
    /// feature. Two arms are held by every build: the catch-all
    /// `<sce:default>` (`arm_value` `None`), which stands for every tag the
    /// document does not name and has no tag of its own a build could refuse
    /// in its place, and the `<sce:arm default="true">` arm (`arm_value`
    /// `Some`), which the codec's `Default` value is built from (the deploy
    /// overlay's `variant_defaults` choice included). The repair is to drop
    /// the attribute from that arm. The grammar refuses the catch-all case
    /// first where it runs; the parser holds a build without it to the same.
    #[error(
        "codec '{codec}': {} names the build feature '{feature}', and every build \
         must hold that arm: {}; remove feature=\"{feature}\" from it",
        arm_value
            .map(|v| format!("<sce:arm value={v:#x} default=\"true\">"))
            .unwrap_or_else(|| "<sce:default>".to_string()),
        if arm_value.is_some() {
            "the codec's Default value is built from it"
        } else {
            "it stands for every tag the document does not name"
        }
    )]
    CodecVariantFeatureOnRequiredArm {
        codec: String,
        arm_value: Option<u64>,
        feature: String,
    },

    /// docs/adr/0201: a field names a build feature (`feature="<name>"`)
    /// outside the one shape that leaves a gated arm out of a build. The
    /// fields that name it are the arm one positive test of a flag holds set,
    /// every field that test gates names it and the codec names no other,
    /// the test's negation gates an arm every build keeps, and no field
    /// every build holds reads or measures a field of the arm. `reason`
    /// names the rule the field breaks. The repair is the author's: align
    /// the arm, or drop the attribute.
    #[error("codec '{codec}': field '{field}' names the build feature '{feature}': {reason}")]
    CodecGroupFeatureShape {
        codec: String,
        field: String,
        feature: String,
        reason: String,
    },

    /// Variant-default deploy overlay rule: the `deploy.yaml`
    /// `variant_defaults:` overlay names a codec and an arm value,
    /// but the codec either has no `<sce:variant>` to dispatch over
    /// (the overlay can't apply) or has a variant whose declared
    /// `<sce:arm value="V"/>` set does not contain the overlay's
    /// chosen value. Author resolves by aligning the overlay entry
    /// with a declared arm value, or removing the overlay entry if
    /// the codec is not meant to carry a per-consumer default
    /// choice. The candidates axis lists every declared arm value
    /// on the codec — empty when the codec has no variant at all.
    #[error(
        "codec '{codec}': deploy.yaml variant_defaults names arm value \
         {overlay_arm_value:#x}, but the codec declares no matching <sce:arm value=...> — \
         {declared_summary}; align the overlay entry with one of the declared values \
         or remove it from variant_defaults",
        declared_summary = if declared_arms.is_empty() {
            "the codec has no <sce:variant> at all".to_string()
        } else {
            format!(
                "declared arms: [{}]",
                declared_arms
                    .iter()
                    .map(|v| format!("{v:#x}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    )]
    CodecVariantDefaultOverlayArmNotDeclared {
        codec: String,
        overlay_arm_value: u64,
        declared_arms: Vec<u64>,
    },

    /// Parent-side variant-dispatch rule: a parent codec's
    /// `<sce:variant-dispatch flag="X.Y">` at an import-site names a
    /// dotted `<carrier>.<flag>` that does not resolve against the
    /// parent's own fields — either the carrier field `X` is not
    /// declared, or the flag `Y` is not declared on that carrier.
    /// Author repairs the dotted reference; the candidates list
    /// surfaces the available carriers (or flags on the resolved
    /// carrier) to disambiguate typos.
    #[error(
        "parent codec '{parent_codec}': <sce:variant-dispatch flag=\"{flag_source}\"/> on \
         import '{embedded_alias}' does not resolve — {detail}. Correct the dotted reference \
         to one of: [{candidates_summary}].",
        candidates_summary = candidates.join(", ")
    )]
    CodecVariantDispatchFlagNotResolved {
        parent_codec: String,
        embedded_alias: String,
        flag_source: String,
        detail: String,
        candidates: Vec<String>,
    },

    /// Parent-side variant-dispatch rule: a parent codec's
    /// `<sce:variant-dispatch flag="X.Y">` names a flag whose `width`
    /// cannot represent the imported codec's full arm enumeration.
    /// The dispatch value is `(carrier >> bit) & ((1<<width)-1)` —
    /// `1 << width` distinct values; the imported variant has more
    /// arms than that. Author resolves by widening the flag (more bits)
    /// or shrinking the variant (fewer arms).
    #[error(
        "parent codec '{parent_codec}': <sce:variant-dispatch flag=\"{carrier}.{flag}\"/> on \
         import '{embedded_alias}' (codec '{embedded_codec}') — flag width {flag_width} can \
         encode at most {max_values} dispatch values, but the imported codec declares \
         {arm_count} arms. Widen the flag or reduce the arm count."
    )]
    CodecVariantDispatchBitWidthMismatch {
        parent_codec: String,
        embedded_alias: String,
        embedded_codec: String,
        carrier: String,
        flag: String,
        flag_width: u32,
        max_values: u64,
        arm_count: usize,
    },

    /// Parent-side variant-dispatch rule: a parent codec imports a variant
    /// codec WITHOUT declaring `<sce:variant-dispatch>`, AND the
    /// imported codec has no `<sce:arm default="true"/>` marker. With
    /// no wire-level dispatch and no default arm, the parent's decode
    /// cannot deterministically pick which arm to instantiate from
    /// the wire bytes — the leaf's arms would all be equally
    /// plausible. Author resolves by either (a) adding
    /// `<sce:variant-dispatch flag="X.Y"/>` on the import to provide a
    /// dispatch source, or (b) marking one arm in the imported codec
    /// as `default="true"` so the parent's decode falls back to it
    /// when no dispatch is wired.
    #[error(
        "parent codec '{parent_codec}': import '{embedded_alias}' (codec '{embedded_codec}') \
         is a variant codec but the import declares no <sce:variant-dispatch> and the \
         imported codec has no <sce:arm default=\"true\"/> marker. Add \
         <sce:variant-dispatch flag=\"...\"/> to the import, or mark one arm in '{embedded_codec}' \
         as default=\"true\"."
    )]
    CodecVariantDispatchArmsNotDistinguishableWithoutDefault {
        parent_codec: String,
        embedded_alias: String,
        embedded_codec: String,
    },

    /// Parent-side variant-dispatch rule: a parent codec's
    /// `<sce:variant-dispatch flag="X.Y">` targets a flag that ALSO
    /// carries a static `value=` constant on the same parent codec.
    /// Derived (from arm choice) and static cannot coexist on the
    /// same bit — they would have to agree, which is structurally
    /// ambiguous when the author later changes the arm. Author
    /// resolves by either removing the `value=` constant (derivation
    /// wins) or moving the dispatch to a different flag.
    #[error(
        "parent codec '{parent_codec}': flag '{carrier}.{flag}' has static <sce:flag \
         value={static_value:#x}/>, but <sce:variant-dispatch flag=\"{carrier}.{flag}\"/> on \
         import '{embedded_alias}' would derive the same bit from the variant's arm choice — \
         static and derived cannot coexist. Remove the value= constant or move the dispatch \
         to a different flag."
    )]
    CodecVariantDispatchFlagHasStaticValue {
        parent_codec: String,
        embedded_alias: String,
        carrier: String,
        flag: String,
        static_value: u64,
        /// `value=` as the author wrote it on the `<sce:flag>` — what the
        /// wire reports as `actual`, since the flag's row spells that and
        /// not the number's re-rendering. Empty when no document spelled
        /// it (a model built from pseudocode).
        value_text: String,
    },

    /// Parent-side variant-dispatch rule: a parent codec declares a field
    /// with `<sce:variant-dispatch>` BEFORE the carrier field that
    /// the dispatch flag belongs to. Encode-side derivation needs the
    /// carrier byte to be emitted AFTER (or with) the derived bit set;
    /// having the embed declared before the carrier breaks readable
    /// declaration order (the carrier-first convention also matches
    /// wire order). Author resolves by reordering fields so the
    /// carrier appears before the embed field.
    #[error(
        "parent codec '{parent_codec}': field '{embedded_field}' (import '{embedded_alias}') \
         has <sce:variant-dispatch flag=\"{carrier}.{flag}\"/>, but carrier '{carrier}' is \
         declared at field index {carrier_index} which is AFTER the embed field at index \
         {embedded_index}. Reorder fields so '{carrier}' precedes '{embedded_field}'."
    )]
    CodecVariantDispatchCarrierAfterEmbed {
        parent_codec: String,
        embedded_alias: String,
        embedded_field: String,
        carrier: String,
        flag: String,
        carrier_index: usize,
        embedded_index: usize,
    },

    /// Parent-side flag-bind rule: parent's `<sce:flag-bind input="X" ...>`
    /// references a leaf-side input name that the imported codec does
    /// not declare in its `<sce:flag-inputs>` block. Either the leaf
    /// renamed the input or the parent's bind has a typo. Repair: align
    /// the bind's `input=` attribute with the leaf's
    /// `<sce:flag-input name="...">`.
    #[error(
        "codec '{parent_codec}': <sce:flag-bind input=\"{input}\"/> on <sce:import as=\"{embedded_alias}\"> targets a leaf-side input that '{embedded_codec}' does not declare. Available inputs on the imported leaf: [{}]. Align the bind's input= attribute with a declared <sce:flag-input name=\"…\">, or remove the bind if the leaf no longer needs that input.",
        .available_inputs.join(", ")
    )]
    CodecFlagBindInputNotDeclared {
        parent_codec: String,
        embedded_alias: String,
        embedded_codec: String,
        input: String,
        available_inputs: Vec<String>,
    },

    /// Parent-side flag-bind rule: parent's `<sce:flag-bind source="...">`
    /// references a source identifier that does not resolve to either
    /// (a) a local flags-carrier flag in `<carrier>.<flag>` dotted form,
    /// or (b) one of the parent's own `<sce:flag-input>` declarations
    /// for the chain-forwarder bare-name form. The carrier or flag name
    /// is typo'd, or the chain-forwarder source is missing from the
    /// parent's own `<sce:flag-inputs>`.
    #[error(
        "codec '{parent_codec}': <sce:flag-bind input=\"{input}\" source=\"{bind_source}\"/> on <sce:import as=\"{embedded_alias}\"> cannot be resolved against this codec's namespace. {detail}. Use <carrier>.<flag> form to reference a local flags-carrier flag, or the bare input name to forward one of this codec's own <sce:flag-input> declarations."
    )]
    CodecFlagBindSourceNotResolved {
        parent_codec: String,
        embedded_alias: String,
        input: String,
        bind_source: String,
        detail: String,
    },

    /// Parent-side flag-bind rule: parent's `<sce:flag-bind>` source width
    /// does not match the leaf-side input's declared width. An input is as
    /// wide as it declares (docs/adr/0100 §1.4), and the flag or input that
    /// binds it is of that width.
    #[error(
        "codec '{parent_codec}': <sce:flag-bind input=\"{input}\" source=\"{bind_source}\"/> on <sce:import as=\"{embedded_alias}\"> has source width {source_width} but leaf-side input '{input}' declares width {input_width}; a flag input is bound by a flag or an input of its own width."
    )]
    CodecFlagBindWidthMismatch {
        parent_codec: String,
        embedded_alias: String,
        input: String,
        bind_source: String,
        source_width: u32,
        input_width: u32,
    },

    /// Parent-side flag-bind rule: the imported leaf codec declares a
    /// `<sce:flag-input name="X" .../>` but the parent's `<sce:import>`
    /// does not supply a matching `<sce:flag-bind input="X" .../>` —
    /// the leaf would receive an undefined value for that input. Repair:
    /// add the missing `<sce:flag-bind input="X" source="..."/>` child
    /// to the `<sce:import>`.
    #[error(
        "codec '{parent_codec}': <sce:import as=\"{embedded_alias}\"> imports '{embedded_codec}' which declares <sce:flag-input name=\"{input}\"/> but no matching <sce:flag-bind input=\"{input}\"/> is supplied. Bind the input to one of this codec's local flags-carrier flags (<sce:flag-bind input=\"{input}\" source=\"carrier.flag\"/>) or to one of this codec's own <sce:flag-input> declarations (<sce:flag-bind input=\"{input}\" source=\"local_input\"/>)."
    )]
    CodecFlagInputUnbound {
        parent_codec: String,
        embedded_alias: String,
        embedded_codec: String,
        input: String,
    },

    /// Parent-side flag-bind rule: a parent's `<sce:import>` declares two
    /// `<sce:flag-bind>` children with the same `input=` attribute.
    /// Each leaf-side input must be bound at most once.
    #[error(
        "codec '{parent_codec}': <sce:import as=\"{embedded_alias}\"> has duplicate <sce:flag-bind input=\"{input}\"/> declarations. Each leaf-side input may be bound at most once per import site."
    )]
    CodecFlagBindDuplicateInput {
        parent_codec: String,
        embedded_alias: String,
        input: String,
    },

    /// Parent-side flag-bind rule: parent's `<sce:flag-bind source="X.Y">`
    /// references a local carrier flag whose carrier field is declared
    /// AFTER the field that depends on it — an embed, a repeat or a TLV
    /// chain, all of which hand the bound input to the imported codec. The
    /// streaming codec cannot read the flag's bit before reaching that
    /// field; the carrier must precede it in field declaration order.
    /// Mirrors the legacy
    /// `codec/requires-parent-flags-carrier-after-embed` ordering
    /// constraint translated into the inverted shape.
    #[error(
        "codec '{parent_codec}': <sce:flag-bind input=\"{input}\" source=\"{carrier}.{flag}\"/> on <sce:import as=\"{embedded_alias}\"> references a carrier '{carrier}' declared at field-index {carrier_index} but the embed '{embedded_field}' (which consumes the bound input) is at field-index {embedded_index}. Streaming decode requires carrier to precede consumer — reorder the fields so '{carrier}' is declared before '{embedded_field}'."
    )]
    CodecFlagBindCarrierAfterEmbed {
        parent_codec: String,
        embedded_alias: String,
        embedded_field: String,
        input: String,
        carrier: String,
        flag: String,
        carrier_index: usize,
        embedded_index: usize,
    },

    /// RFC §synth-5-B present-if primitive (item B1): the predicate on a
    /// `sce:present-if` attribute references a field that is **not**
    /// declared earlier in the same codec — either declared later
    /// (a forward reference, which would require a runtime peek the
    /// streaming decoder cannot perform) or never declared at all.
    /// Author resolves by reordering field declarations so the
    /// referenced flags carrier (or `<sce:tlv-chain>`, for the
    /// `<chain>.has(<value>)` form) precedes every consumer, or by
    /// correcting a typo in the predicate's field id.
    #[error(
        "codec '{codec}': field '{field}' has sce:present-if=\"{refers_to}.…\" but '{refers_to}' is not declared earlier in this codec — present-if predicates must reference a flags-bearing carrier or a tlv-chain that the streaming decoder has already consumed; reorder the fields so the carrier comes first, or correct the predicate"
    )]
    CodecPresentIfRefsLaterField {
        codec: String,
        field: String,
        refers_to: String,
    },

    /// RFC §synth-5-B repeat primitive (B2): the `count` reference on a
    /// `<sce:repeat>` element points to a field that is **not**
    /// declared earlier in the same codec — either declared later (a
    /// forward reference the streaming decoder cannot resolve) or never
    /// declared at all. Author resolves by reordering the count field
    /// to precede the `<sce:repeat>`, or by correcting a typo in the
    /// `count` attribute. `count` is unqualified, as the grammar declares
    /// it and the document writes it.
    #[error(
        "codec '{codec}': repeat field '{field}' has count=\"{refers_to}\" but '{refers_to}' is not declared earlier in this codec — repeat count references must resolve to a sibling integer field that the streaming decoder has already consumed; reorder the fields so the count comes first, or correct the attribute"
    )]
    CodecRepeatCountRefsLaterField {
        codec: String,
        field: String,
        refers_to: String,
    },

    /// RFC §synth-5-B test-vector primitive: a `<sce:test-vector>` element
    /// appears under a `sce:kind` other than `algorithm` or
    /// `codec`. Other kinds (transform / lookup / validator
    /// / etc.) cannot host a hex-bytes round-trip oracle in v1 —
    /// their wire shape is not byte-stable enough to anchor a single
    /// reference vector. Author resolves by moving the test vector
    /// onto a supported kind or expressing the round-trip in the
    /// kind-specific harness oracle.
    #[error(
        "<sce:test-vector> is only supported on sce:kind=\"algorithm\" and sce:kind=\"codec\", but '{name}' declares sce:kind=\"{kind:?}\" — move the test vector to an algorithm/codec file or use the kind-specific harness oracle"
    )]
    TestVectorUnsupportedKind {
        /// Forge document name (root `name=` attribute).
        name: String,
        /// Actual kind that the test-vector was declared under.
        kind: ForgeKind,
    },

    /// RFC §synth-5-B B3 DMA alignment primitive: a field with
    /// `sce:dma-burst-align="N"` cannot be honored at build time —
    /// either its authored `sce:byte` is not divisible by `N`, or one
    /// of its preceding fields is variable-length (vle / length-ref /
    /// tail / repeat / tlv-chain) so the field's wire offset is
    /// runtime-dependent. §synth-5-B "fixed-offset positions
    /// only — no VLE-following alignment". Repair is structural:
    /// reorder fields, lower the alignment requirement, or change the
    /// variable predecessor to a fixed-width carrier.
    #[error(
        "codec '{codec}': field '{field}' with sce:dma-burst-align=\"{burst_align}\" cannot be honored — {reason}"
    )]
    CodecDmaAlignmentUnsatisfiable {
        codec: String,
        field: String,
        burst_align: u32,
        reason: String,
    },

    /// RFC §synth-5-B peek-byte cross-codec contract — a
    /// parent variant declares `<sce:peek-byte id="X"><sce:flag name=
    /// "F" bit="B" width="W"/></sce:peek-byte>` and an arm body codec
    /// declares its first `<sce:flags>` field with a `<sce:flag>` of
    /// the same name but a different bit / width. Since the peeked byte
    /// IS the arm body's first wire byte, both declarations must agree
    /// exactly. Repair by aligning one side to the other.
    #[error(
        "codec '{body_codec}' (arm body): peek-byte flag layout mismatch against parent codec '{parent_codec}' — {reason}"
    )]
    CodecPeekByteFlagLayoutMismatch {
        body_codec: String,
        parent_codec: String,
        reason: String,
    },

    /// RFC §synth-5-C byte-stream link endpoint: `<sce:framer ref="..."/>`
    /// is required on `sce:kind="link"` declarations. Without a framer
    /// reference, the codegen cannot wire the §synth-5-B codec into the RX/TX
    /// path, so the parser rejects the document at authoring time. The
    /// repair is structural — add a `<sce:framer ref="<codec_name>"/>`
    /// child whose `ref` matches a `sce:kind="codec"` document imported
    /// or declared inline.
    #[error(
        "link '{name}': missing required <sce:framer ref=\"...\"/> child — `sce:kind=\"link\"` requires a framer codec reference so RX bytes can be decoded and TX events can be encoded; add a <sce:framer ref=\"<codec_name>\"/> child"
    )]
    LinkFramerMissing {
        /// Link document name (root `name=` attribute).
        name: String,
    },

    /// RFC §synth-5-C negative coverage: `<sce:link-class>` body text is
    /// not in the closed enumeration (RFC §synth-5-C — `udp` /
    /// `tcp` / `serial` / `websocket` / `raw_eth`). Promotes the
    /// generic `validation/invalid-attribute` to a
    /// dedicated link-kind code so downstream consumers can pattern-match
    /// on link-class violations without inspecting the message prose.
    /// Repair: replace `value` with one of the listed candidates.
    #[error(
        "link '{name}': <sce:link-class> body text {value:?} is not in the closed enum {{`udp`, `tcp`, `serial`, `websocket`, `raw_eth`}} per RFC §synth-5-C; replace with one of the listed candidates (OS-specific classes such as `unix_socket` or `qnx_msg` land additively in later phases)"
    )]
    LinkLinkClassUnknown {
        /// Link document name (root `name=` attribute).
        name: String,
        /// The body text the author wrote that did not match the enum.
        value: String,
    },

    /// RFC §synth-5-C negative coverage: `<sce:backpressure>` element
    /// is required on `sce:kind="link"` declarations — the policy is
    /// load-bearing for the runtime crate's RX queue behavior under
    /// load. The parser used to tolerate the missing element by
    /// defaulting to `drop`; absence is now a hard error
    /// so authors must declare `drop` / `block` / `signal-event`
    /// intentionally rather than inheriting an implicit default.
    #[error(
        "link '{name}': missing required <sce:backpressure> child — `sce:kind=\"link\"` requires an explicit backpressure policy declaration per RFC §5.C; add a <sce:backpressure>drop|block|signal-event</sce:backpressure> child"
    )]
    LinkBackpressureUndeclared {
        /// Link document name (root `name=` attribute).
        name: String,
    },

    /// RFC §synth-5-C OS-axis negative coverage: the declared
    /// `<sce:link-class>` cannot run on the deploy-resolved
    /// `platform.os`. RFC §synth-5-C names this code; the
    /// admissibility matrix lives in [`crate::forge::model::LinkClass::admits_os`] mirroring
    /// the table at RFC §synth-5-C strict-literal:
    /// `udp` / `tcp` admit `bare_metal | linux | qnx`; `serial` /
    /// `websocket` / `raw_eth` admit `bare_metal` only. Anything off
    /// the table fires this diagnostic. The `candidates` axis is the
    /// list of OS names the class admits — drives `Fix::ReplaceOneOf`
    /// repair surface so the author can either change the class
    /// (`<sce:link-class>` body) or the deployment target
    /// (deploy.yaml `machines.<id>.platform.os`).
    #[error(
        "link '{name}': link-class `{class}` cannot run on target OS `{target_os}` per RFC §synth-5-C; the matrix admits `{class}` on {candidates:?} only — change either the <sce:link-class> body or the deploy.yaml `machines.<id>.platform.os` for the target machine"
    )]
    LinkClassUnsupportedOnTarget {
        /// Link document name (root `name=` attribute).
        name: String,
        /// The declared `<sce:link-class>` body (e.g. `serial`).
        class: String,
        /// The deploy-resolved `platform.os` for the target machine
        /// (e.g. `linux`).
        target_os: String,
        /// The list of OS names this class DOES admit, for `Fix::ReplaceOneOf`.
        candidates: Vec<String>,
    },

    /// RFC §synth-5-C cross-resolution: the `<sce:rx-pool>` or
    /// `<sce:tx-pool>` reference resolves to a buffer-pool whose
    /// `<sce:slot-size>` is smaller than the framer codec's
    /// recursive worst-case encoded byte count. The TX path
    /// `event extract -> framer.encode() -> pool slot -> driver.send()`
    /// (RFC §synth-5-C) cannot honor zero-copy when the slot
    /// cannot hold a full encoded frame; the link would silently
    /// stage-copy on every TX, defeating the whole point of pinning
    /// pool to framer in the schema. Fires only via
    /// `compile_forge_with_imports` post-enrichment, when both the
    /// `<sce:rx-pool>`/`<sce:tx-pool>` ref and the `<sce:framer>` ref
    /// resolve to imported documents whose [`ImportContext`] carries
    /// `buffer_pool_slot_size` and the framer's largest frame respectively.
    /// Skipped silently when either side fails to enrich (matches the
    /// other cross-file diagnostics' tolerance for partial topologies).
    /// No `candidates` axis — the repair is to raise `<sce:slot-size>`
    /// on the bound pool or shrink the codec's worst-case body, both
    /// author choices; emitted as `Fix::None`.
    /// RFC §synth-5-C spec anchor (rx-pool/tx-pool inherit the
    /// §synth-5-E pool model on both sides of the byte-stream).
    ///
    /// [`ImportContext`]: crate::forge::import_context::ImportContext
    #[error(
        "link '{link_name}': {pool_side}-pool '{pool_alias}' slot-size {pool_slot_size} bytes is smaller than framer '{framer_alias}' worst-case frame size {framer_max_bytes} bytes — raise <sce:slot-size> on the bound pool or shrink the codec's worst-case body"
    )]
    LinkPoolSlotSmallerThanFramerMax {
        /// Link document name (root `name=` attribute).
        link_name: String,
        /// `"rx"` or `"tx"` — which `<sce:*-pool>` reference triggered.
        pool_side: &'static str,
        /// Imported buffer-pool's alias / document name (matches the
        /// `<sce:rx-pool ref>` / `<sce:tx-pool ref>` value).
        pool_alias: String,
        /// `<sce:slot-size>` body of the resolved buffer-pool.
        pool_slot_size: u32,
        /// Imported codec's alias / document name (matches the
        /// `<sce:framer ref>` value).
        framer_alias: String,
        /// The largest frame of the resolved codec on the pool's side
        /// (`crate::forge::codec_size`), every body it holds counted: for a
        /// tx pool the frame the encode writes
        /// (`ImportContext::codec_largest_written_bytes`), for an rx pool
        /// the frame a decode accepts, each VLE at its longest ZInt
        /// (`ImportContext::codec_largest_received_bytes`). The largest
        /// `u64` for a framer with no largest frame, which no slot holds.
        framer_max_bytes: u64,
    },

    /// docs/adr/0111, amendment of 2026-12-07: a link that frames a stream by
    /// its framer's header (`<sce:framer length-field="F">`) names a field by
    /// which the framer's header states no frame length. The link writes no
    /// prefix of its own under that framing, so a reader of the stream finds
    /// where a frame ends only from the header: the field is an unsigned integer
    /// of one to four whole bytes in the run of the framer's leading fields
    /// each of fixed width and present in every frame, so that the header alone
    /// places it, in a byte order the document states. `why` names what of
    /// the framer breaks that ([`crate::forge::link_framing::frame_length`]).
    /// Raised where the link's imports resolve, as
    /// `link/pool-slot-smaller-than-framer-max` is, and by the link's
    /// generation. The repair, another field, another framer or a prefix of the
    /// link's own, is the author's choice, so `Fix::None`.
    #[error(
        "link '{link_name}': <sce:framer ref=\"{framer_alias}\" length-field=\"{length_field}\"/> frames the stream by the framer's header, and the header states no frame length by that field: {why}; name an unsigned field of whole bytes the header places, or frame the stream by a prefix of the link's own by naming no length-field (docs/adr/0111, amendment of 2026-12-07)"
    )]
    LinkFramingLengthField {
        /// Link document name (root `name=` attribute).
        link_name: String,
        /// The framer's alias (the `<sce:framer ref>` value).
        framer_alias: String,
        /// The field the link names (the `<sce:framer length-field>` value).
        length_field: String,
        /// What of the framer leaves the frame's length unstated by it.
        why: String,
    },

    /// RFC §synth-5-C / §synth-5-E cross-resolution: a
    /// `<sce:rx-pool ref>`, `<sce:tx-pool ref>` or
    /// `<sce:stage-pool ref>` on a link kind names no
    /// `sce:kind="buffer-pool"` document reachable from this build —
    /// neither among the documents the build was handed nor among the
    /// link's own `<sce:import>` aliases.
    ///
    /// Every consumer of these refs resolves them by joining against
    /// the build's pool set, and every one of those joins skips on a
    /// miss: `mesh::deploy::validate_links_burst_invariants`
    /// and `mesh::deploy::validate_reassembly_cross_doc`
    /// `continue` past a link whose pool does not resolve, and
    /// `validate_link_pool_framer_resolution` falls through its `None`
    /// arm. Skipping is correct for a partial topology — the pool
    /// really is outside this build — and wrong for a typo, which is
    /// indistinguishable from a partial topology at those layers.
    /// The multi-document entry point is handed the whole build, so it
    /// is the one layer that can tell them apart; without this
    /// diagnostic a one-character slip in a pool ref silently disables
    /// the MCU burst-absorption and reassembly checks instead of
    /// failing the build.
    ///
    /// Fires only from `compile_scxml_with_imports`, the
    /// closed-world entry point. The single-document paths keep their
    /// existing tolerance: they are handed one file and cannot know
    /// whether a name is declared elsewhere in the build.
    ///
    /// `candidates` is the sorted buffer-pool name set of the build,
    /// driving `Fix::ReplaceOneOf`. The diagnostic anchors at the link
    /// document — the file that wrote the offending ref — matching the
    /// `validate_link_pool_framer_resolution` convention.
    #[error(
        "link '{link_name}': <sce:{pool_side}-pool ref=\"{pool_ref}\"/> names no `sce:kind=\"buffer-pool\"` document in this build — declare the pool document and pass it to the build, or correct the ref to one of {candidates:?}"
    )]
    LinkPoolRefNotDeclared {
        /// Link document name (root `name=` attribute).
        link_name: String,
        /// `"rx"`, `"tx"` or `"stage"` — which `<sce:*-pool>` element
        /// carried the unresolved ref. A `&'static str` because the
        /// set is closed by [`crate::forge::model::LinkModel`]'s three
        /// pool fields, not by author input.
        pool_side: &'static str,
        /// The unresolved `ref` attribute value as written.
        pool_ref: String,
        /// Sorted buffer-pool document names declared in this build,
        /// for `Fix::ReplaceOneOf`. Empty when the build declares no
        /// buffer-pool at all — the repair is then to add the document
        /// rather than to pick a different name.
        candidates: Vec<String>,
    },

    /// RFC §synth-5-C: a link's `<sce:framer ref>` names no
    /// `sce:kind="codec"` document the build can see, neither among its
    /// inputs nor among the link's own `<sce:import>` aliases.
    ///
    /// The framer axis is the pool axis's twin, one join later. A link
    /// that declares events is generated against its framer, read
    /// through the link's own `<sce:import>` (docs/adr/0106, #142); a
    /// link that declares none is a byte endpoint that emits the ref as a
    /// `*_LINK_FRAMER_REF` string for the bytes' reader. Either way the
    /// ref is a claim about a join, and the build is the layer that can
    /// check it.
    ///
    /// The join that consumes the resolved framer,
    /// `validate_link_pool_framer_resolution`, returns `Ok(())` when the
    /// alias misses, because at that layer an unresolvable framer is
    /// indistinguishable from a partial topology. Skipping is right for
    /// a partial topology and wrong for a typo: a one-character slip in
    /// the ref turns `link/pool-slot-smaller-than-framer-max` — the
    /// check that a pool slot can hold one framed message — from a
    /// refusal into a silent accept, shipping a DMA overrun.
    ///
    /// Fires only from `compile_scxml_with_imports`, the
    /// closed-world entry point, matching
    /// [`Self::LinkPoolRefNotDeclared`]. The single-document paths keep
    /// their tolerance for the same reason: handed one file, they
    /// cannot know what the rest of the build declares.
    ///
    /// `candidates` is the sorted codec name set of the build, driving
    /// `Fix::ReplaceOneOf`. The diagnostic anchors at the link document
    /// — the file that wrote the offending ref.
    #[error(
        "link '{link_name}': <sce:framer ref=\"{framer_ref}\"/> names no `sce:kind=\"codec\"` document in this build — declare the codec document and pass it to the build, or correct the ref to one of {candidates:?}"
    )]
    LinkFramerRefNotDeclared {
        /// Link document name (root `name=` attribute).
        link_name: String,
        /// The unresolved `ref` attribute value as written.
        framer_ref: String,
        /// Sorted codec document names declared in this build, for
        /// `Fix::ReplaceOneOf`. Empty when the build declares no codec
        /// at all — the repair is then to add the document rather than
        /// to pick a different name.
        candidates: Vec<String>,
    },

    /// RFC §synth-5-E buffer-pool placement validation: the declared
    /// `<sce:section>` is not in the resolved machine's
    /// `memory.sram_regions` map. Fires only via
    /// `compile_forge_with_deploy` when both `deploy` and
    /// `target_machine` are present (skip silently
    /// when deploy.yaml is unavailable). The `candidates` axis is the
    /// list of region names the resolved machine declares — drives
    /// `Fix::ReplaceOneOf` so the author can either rename the pool's
    /// `<sce:section>` body or extend deploy.yaml `memory.sram_regions`.
    /// RFC §synth-5-E spec anchor.
    #[error(
        "buffer-pool '{name}': section `{section}` is not declared in deploy.yaml `machines.{machine}.memory.sram_regions` — extend the memory map or rename the pool's <sce:section> body to one of {candidates:?}"
    )]
    BufferPoolSectionConflict {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// Target machine name (deploy.yaml top-level key).
        machine: String,
        /// The declared `<sce:section>` body (e.g. `sram1`).
        section: String,
        /// The list of section names the resolved machine declares, for `Fix::ReplaceOneOf`.
        candidates: Vec<String>,
    },

    /// RFC §synth-5-E buffer-pool size validation: the pool's storage
    /// footprint (`slot_count × slot_size`) does not fit inside the
    /// resolved SRAM region's `size` field. Fires only via
    /// `compile_forge_with_deploy` when section validation already
    /// passed (skip silently when deploy.yaml is
    /// unavailable; `mem/pool-section-conflict` is the prerequisite
    /// gate). No `candidates` axis — the repair is to raise the
    /// region size in deploy.yaml or shrink `slot_count`/`slot_size`;
    /// emitted as `Fix::None` because both axes are author choices.
    /// RFC §synth-5-E spec anchor (linker-fragment-side
    /// SECTIONS{} entry constrains the same byte budget).
    #[error(
        "buffer-pool '{name}': storage footprint {bytes_required} bytes ({slot_count} × {slot_size}) does not fit in deploy.yaml `machines.{machine}.memory.sram_regions.{section}` of size {region_size} bytes — raise the region size or shrink slot-count/slot-size"
    )]
    BufferPoolTooLarge {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// Target machine name (deploy.yaml top-level key).
        machine: String,
        /// The declared `<sce:section>` body (e.g. `sram1`).
        section: String,
        /// `<sce:slot-count>` body.
        slot_count: u32,
        /// `<sce:slot-size>` body.
        slot_size: u32,
        /// Computed `slot_count × slot_size` in bytes.
        bytes_required: u64,
        /// Declared region size in bytes (deploy.yaml `size` field).
        region_size: u64,
    },

    /// RFC §synth-5-E codegen self-check: the rendered linker fragment
    /// is missing the explicit `. = ALIGN(<n>);` inter-pool sentinel
    /// (§synth-5-E). This is a codegen invariant violation,
    /// not an authoring mistake — fires only when the template itself
    /// drops the sentinel. The artifact is what makes the inter-pool
    /// boundary diff-visible (any PR that drops it shows up in the
    /// linker fragment) and what protects the post-pool boundary from
    /// master-script INCLUDE re-ordering. RFC §synth-5-E spec anchor.
    #[error(
        "buffer-pool '{name}': linker fragment is missing the inter-pool `. = ALIGN(N);` sentinel — codegen invariant violation per RFC §synth-5-E; report at https://github.com/newmassrael/scxml-core-engine/issues"
    )]
    BufferPoolInterPoolPaddingNotEmitted {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance validation
    /// (§synth-5-E): pool `alignment` is smaller than the resolved
    /// target's `platform.dcache_line_size` while `cache-policy:
    /// maintain` is in effect. The cache-line alignment violation
    /// matters because partial-line `cache_invalidate_by_addr` calls
    /// corrupt adjacent data on the start side — the unaligned head
    /// crosses into the previous slot's last cache line, which the
    /// invalidate then evicts together with the slot's own bytes.
    /// Fires only via `compile_forge_with_deploy` after section
    /// validation passes (silent-skip when deploy.yaml is
    /// unavailable). Author resolution: raise `<sce:alignment>` to at
    /// least the platform's `dcache_line_size`. RFC §synth-5-E +
    /// §synth-5-I spec anchor.
    #[error(
        "buffer-pool '{name}': alignment {pool_alignment} is smaller than target platform's `dcache_line_size` {dcache_line_size} on machine '{machine}' under `cache-policy: maintain`. Partial-line cache_invalidate_by_addr corrupts adjacent slot data on the start side. Raise <sce:alignment> to at least {dcache_line_size}."
    )]
    BufferPoolCacheLineAlignment {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// Target machine name (deploy.yaml top-level key).
        machine: String,
        /// `<sce:alignment>` body as authored.
        pool_alignment: u32,
        /// `platform.dcache_line_size` from deploy.yaml.
        dcache_line_size: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance
    /// validation: `platform.dcache_line_size` is not a power of two.
    ///
    /// `PlatformConfig` deferred this check "alongside its codegen
    /// consumer"; the §synth-5-E cache validator is that consumer, and
    /// the rule is load-bearing there rather than cosmetic. Every
    /// downstream cache rule reasons that a line size divides an
    /// alignment it is no larger than, and that inference holds only
    /// for powers of two — 48 is no larger than 64 and does not divide
    /// it. Every real cache line is a power of two, so a deploy
    /// declaring otherwise has a typo rather than a target.
    #[error(
        "machine '{machine}': `platform.dcache_line_size` {dcache_line_size} is not a power of two. Cache lines are powers of two on every core SCE targets, and the buffer-pool cache rules divide by this value. Nearest powers of two are {previous_power} and {next_power}."
    )]
    DeployDcacheLineSizeNotPowerOfTwo {
        /// Target machine name (deploy.yaml top-level key).
        machine: String,
        /// `platform.dcache_line_size` as declared.
        dcache_line_size: u32,
        /// Largest power of two below the declared value.
        previous_power: u32,
        /// Smallest power of two above the declared value.
        next_power: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E:
    /// `<sce:alignment>` is not a power of two. Both backends lower
    /// the value to a language alignment specifier — `_Alignas(n)` on
    /// C11, `#[repr(align(n))]` on Rust — and neither language admits
    /// anything else, so a value like `3` produced a header whose
    /// *consumer* failed to compile and a linker fragment whose
    /// `ALIGN(3)` rounds to a boundary that is not one, while the
    /// build that emitted them reported success. Parse-time, so it
    /// fires without a deploy.yaml. Author resolution: use the DMA or
    /// cache-line boundary the peripheral actually requires.
    #[error(
        "buffer-pool '{name}': alignment {alignment} is not a power of two. DMA and cache-line boundaries are powers of two, and both backends lower `<sce:alignment>` to a language alignment specifier that admits nothing else. Nearest powers of two are {previous_power} and {next_power}."
    )]
    BufferPoolAlignmentNotPowerOfTwo {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// `<sce:alignment>` body as authored.
        alignment: u32,
        /// Largest power of two below `alignment` — repair candidate.
        previous_power: u32,
        /// Smallest power of two above `alignment` — repair candidate.
        next_power: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E:
    /// `<sce:slot-size>` is not a whole-number multiple of
    /// `<sce:alignment>`.
    ///
    /// The slot size is the stride between slots, so a stride that
    /// does not divide by the alignment puts slot 0 on the boundary
    /// and every later slot off it — which is what both backends
    /// emitted for as long as the alignment lived on the storage
    /// array rather than on the slot. Two things ride on it: the
    /// address published to the peripheral, and the per-slot cache
    /// maintenance, which operates by cache line and so reaches into
    /// a neighbouring slot whenever a slot does not start on one.
    ///
    /// This is the pool's own declared DMA boundary, so it holds under
    /// every cache policy, with or without a deploy. Together with
    /// [`Self::BufferPoolCacheLineAlignment`] and
    /// [`Self::DeployDcacheLineSizeNotPowerOfTwo`] it also settles the
    /// cache-line question the spec raised separately in §synth-5-E: a
    /// slot size that is a multiple of a power-of-two alignment no
    /// smaller than a power-of-two line size is a whole number of
    /// cache lines by construction, so no fourth check is emitted.
    ///
    /// Rejected rather than padded: padding would spend up to
    /// `alignment - 1` bytes of SRAM per slot that the author's
    /// memory budget never accounted for, and `mem/pool-too-large`
    /// would then be checked against a size the author never wrote.
    #[error(
        "buffer-pool '{name}': slot-size {slot_size} is not a whole-number multiple of alignment {alignment} (remainder {remainder}). The slot size is the stride between slots, so only the first slot would start on the declared DMA boundary — and the per-slot cache maintenance would reach into the neighbouring slot's line. Round slot-size to {previous_multiple} or {next_multiple}."
    )]
    BufferPoolSlotSizeNotAlignmentMultiple {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// `<sce:slot-size>` body as authored.
        slot_size: u32,
        /// `<sce:alignment>` body as authored.
        alignment: u32,
        /// `slot_size % alignment` — the over-the-boundary excess.
        remainder: u32,
        /// `slot_size - remainder` — repair target, rounding down.
        previous_multiple: u32,
        /// `slot_size - remainder + alignment` — repair target,
        /// rounding up.
        next_multiple: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance validation
    /// (§synth-5-E): pool declares `cache-policy: maintain` or
    /// `cache-policy: non-cacheable` while the resolved target
    /// platform has `has_dcache: false`. The maintenance call sites
    /// would be no-ops at best, MPU configuration request at worst —
    /// neither is meaningful on a core without a data cache. Fires
    /// only via `compile_forge_with_deploy` after section
    /// validation passes (silent-skip when deploy.yaml is
    /// unavailable). Author resolution: switch the pool to
    /// `cache-policy: none`. RFC §synth-5-E spec anchor.
    #[error(
        "buffer-pool '{name}': `cache-policy: {declared_policy}` declared on machine '{machine}' which has `platform.has_dcache: false`. Cache maintenance is meaningless on a core without a data cache. Switch to `cache-policy: none`."
    )]
    BufferPoolCachePolicyUnsupportedOnNoDcacheCore {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// Target machine name (deploy.yaml top-level key).
        machine: String,
        /// The declared `<sce:cache-policy>` body — `maintain` or
        /// `non-cacheable`. (`none` does not trigger.)
        declared_policy: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance + §synth-5-I author-
    /// guard (§synth-5-E): an `<sce:extern>` declaration in the
    /// build attempts to author one of the cache-maintenance trio
    /// (`sce_dcache_clean_by_addr`, `sce_dcache_invalidate_by_addr`,
    /// `sce_dcache_clean_invalidate_by_addr`). Per §synth-5-E,
    /// cache maintenance is **FSM-driven**: codegen
    /// auto-injects the externs and emits the calls on the buffer-
    /// pool lifecycle edges. Author authoring would silently allow
    /// duplicate declarations and the class of bugs ("the maintenance
    /// call sits in the wrong place") that the FSM-driven design
    /// prevents. Fires at parse time, before the whitelist
    /// validator. Author resolution: remove the offending
    /// `<sce:extern>`; the buffer-pool kind handles cache calls
    /// automatically when `cache-policy: maintain`. RFC §synth-5-E
    /// spec anchor.
    #[error(
        "<sce:extern name=\"{attempted_symbol}\">: cache-maintenance intrinsics are FSM-driven and authored automatically by the buffer-pool kind under `cache-policy: maintain` (RFC §synth-5-E). Author <sce:extern> for the cache trio is forbidden — remove the declaration; codegen emits the calls on lifecycle edges."
    )]
    PoolCacheMaintenanceMisplaced {
        /// The cache trio symbol the author tried to declare.
        attempted_symbol: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance config-
    /// completeness diagnostic (§synth-5-E): a target machine
    /// declares `platform.has_dcache: true` without setting
    /// `platform.has_speculative_prefetch`. Codegen cannot decide
    /// whether to emit the `free → dma-armed-rx` pre-arm cache-
    /// invalidate edge — silently emitting it on M0/M3/M4 wastes
    /// cycles, silently omitting it on M7+/A-class cores leads to
    /// documented packet corruption (RFC §synth-5-E).
    /// Fires only via `compile_forge_with_deploy` when at least
    /// one buffer-pool with `cache-policy: maintain` exists in the
    /// build (silent skip when no maintain-policy pool is reachable
    /// — the field has no consumer to require it). Author
    /// resolution: declare `has_speculative_prefetch` per the SoC
    /// datasheet (M7+/A-class = true, M3/M4 = false). RFC §synth-5-E
    /// spec anchor.
    #[error(
        "machine '{machine}': `platform.has_dcache: true` is set but `platform.has_speculative_prefetch` is not. Buffer-pool '{pool_name}' uses `cache-policy: maintain` and codegen cannot decide whether to emit the pre-DMA-RX invalidate edge. Declare `has_speculative_prefetch` per the SoC datasheet (M7+/A-class = true, M3/M4 = false)."
    )]
    PoolSpeculativePrefetchFlagMissing {
        /// Target machine name (deploy.yaml top-level key) whose
        /// platform block lacks the field.
        machine: String,
        /// Name of one buffer-pool that triggered the requirement
        /// — surfaces a concrete consumer in the message so the
        /// author can localize "why does my deploy.yaml suddenly
        /// require this field?".
        pool_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E C5 cache-maintenance codegen self-
    /// check (§synth-5-E): `cache-policy: maintain` +
    /// `platform.has_speculative_prefetch: true` resolved, but the
    /// rendered buffer-pool template did not emit a
    /// `sce_dcache_invalidate_by_addr` call inside the
    /// `link_arm_rx` body. Codegen-invariant violation — fires only
    /// when the `tools/codegen/templates/forge/{rust,c}/buffer_pool`
    /// template itself drops the pre-arm invalidate edge. The
    /// diagnostic guards against template regression that would
    /// silently corrupt RX data on M7+ cores. Authors cannot fix
    /// this from the SCXML side; the prose links to the issue
    /// tracker so a regression report finds the right team. RFC
    /// §synth-5-E spec anchor.
    #[error(
        "buffer-pool '{name}': generated source for backend `{backend}` is missing the `sce_dcache_invalidate_by_addr` call on the `free → dma-armed-rx` edge despite `cache-policy: maintain` + `platform.has_speculative_prefetch: true` — codegen invariant violation per RFC §synth-5-E; report at https://github.com/newmassrael/scxml-core-engine/issues"
    )]
    PoolCachePreArmInvalidateMissingOnSpeculativeCore {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
        /// Backend label whose template skipped the call (e.g.
        /// "rust", "c11"). Surfaces which template needs repair
        /// in the regression report.
        backend: String,
    },

    /// RFC §synth-5-E codegen self-check: the rendered C11 buffer-pool
    /// header is missing the `#include <sce/sample.h>` directive. The
    /// generated pool header surfaces the runtime Sample API
    /// (typestate-tracked `sce_sample_t` + the attribute family) by
    /// pulling in `backends/c/runtime/include/sce/sample.h`; without the
    /// include, downstream consumers building against the pool header
    /// silently lose the ownership contract the analyzer and defensive
    /// layers rest on
    /// because the macro family is unreachable. The diagnostic fires
    /// only when the template itself drops the include — it is a
    /// codegen invariant, not an authoring mistake. RFC §synth-5-E
    /// spec anchors.
    #[error(
        "buffer-pool '{name}': generated C11 header is missing the `#include <sce/sample.h>` directive — the ownership contract the analyzer and defensive layers rest on will be absent from consumer builds, codegen invariant violation per RFC §synth-5-E; report at https://github.com/newmassrael/scxml-core-engine/issues"
    )]
    BufferPoolSampleTypestateAttributesDisabled {
        /// Buffer-pool document name (root `name=` attribute).
        name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E: a `<sce:on-sample>`
    /// element appears outside a `<state>` or `<parallel>` parent.
    /// The parser-AST extension means the validator can
    /// see the actual parent at parse time and quote the offending
    /// XML path so authors do not have to guess. Reachable via
    /// document tree walk (the well-formed-placement parser collects
    /// children of `<state>` / `<parallel>` only — strays remain
    /// unparented in the AST and are surfaced here).
    #[error("<sce:on-sample> at {path}: must appear directly inside a <state> or <parallel>; found inside <{actual_parent}>. Move the element under a state or parallel ancestor.")]
    OnSampleInvalidParent {
        /// XML path describing where the stray element was found,
        /// e.g. "scxml > onentry" or "scxml > final > onentry". The
        /// path is descriptive prose, not a machine-parseable
        /// XPath, because authoring-time tooling reads the message.
        path: String,
        /// Tag name of the immediate parent (`scxml`, `onentry`,
        /// `final`, etc.) so the diagnostic surfaces the boundary
        /// without forcing the author to expand the path.
        actual_parent: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E: two or more
    /// `<sce:on-sample>` blocks in the same state declare the same
    /// `link=`. Multiple blocks per state are explicitly allowed
    /// (fan-in across links) but each link must appear at most once
    /// per state — duplicate registrations would compete for the
    /// same RX callback slot at runtime, producing undefined
    /// dispatch order.
    #[error("state '{state_id}': duplicate <sce:on-sample link=\"{link}\"> declarations. Each link is allowed at most one on-sample block per state; merge the duplicates or rename one of the link references.")]
    OnSampleLinkDuplicateInState {
        /// State id whose body contains the duplicates.
        state_id: String,
        /// Link name that appears more than once.
        link: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E: a `<sce:on-sample>`
    /// declares an `event=` whose name collides with a built-in W3C
    /// SCXML event prefix (`error.*`, `done.*`). The §scxml-5.10
    /// internal event family carries fixed semantics — letting an
    /// author overload `done.state.foo` (raised when state foo
    /// reaches `<final>`) by an on-sample dispatch would silently
    /// crosstalk completions with sample arrivals. Author safety net.
    #[error("<sce:on-sample event=\"{event}\"> collides with the reserved W3C SCXML internal event prefix '{reserved_prefix}'. Pick an event name outside that family (e.g. 'sample.{event}') so dispatched samples stay distinct from built-in lifecycle events.")]
    OnSampleEventNameConflict {
        /// Event name as authored.
        event: String,
        /// Reserved prefix that the event name collides with
        /// (`error.` or `done.`).
        reserved_prefix: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E cross-ref:
    /// a `<sce:on-sample link="X">` reference points at a name that
    /// no `.forge` file in the build declares as a link kind. The
    /// `Fix::ReplaceOneOf` candidate list is sourced from the
    /// build's `SceCrossDocRegistry` (sorted) so authors see legal
    /// alternatives without scraping the message body. An empty
    /// `candidates` list means no link kind is declared anywhere in
    /// the build — likely a missing `.forge` file rather than a
    /// typo. State id surfaces in the message for source navigation.
    #[error("state '{state_id}': <sce:on-sample link=\"{link}\"> references a name that no `.forge` file in the build declares as a link kind. Add a forge `<scxml sce:kind=\"link\" name=\"{link}\">` document or fix the reference. See SCE Protocol-Synthesis RFC §5.E.")]
    OnSampleLinkNotDeclared {
        /// State id whose `<sce:on-sample>` carries the unresolved
        /// reference.
        state_id: String,
        /// Link name as authored.
        link: String,
        /// Sorted list of every link kind name registered in the
        /// build. Drives `Fix::ReplaceOneOf` so authors can repoint
        /// the reference to one of the legal alternatives. Empty
        /// when no link kind has been registered.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E cross-ref:
    /// a `<sce:on-sample link="X">` reference resolves to a forge
    /// artifact that exists but is not a link kind. Today only link
    /// kind documents satisfy the on-sample subscriber contract;
    /// algorithm / codec / buffer-pool / etc. kinds cannot back a
    /// callback registration because they have no RX path. The
    /// repair is to point the reference at one of the build's
    /// actual link kind names.
    ///
    /// Production reachability: forward-compat. The single-variant
    /// `ScxmlDocKind` registry today only stores Link kinds, so
    /// the validator's match never reaches the `Some(non-Link)`
    /// arm. Wired through the full 11-place sync (enum,
    /// `ALL_DIAGNOSTIC_CODES`, schema, acceptance, golden, payload)
    /// so a future cross-registry generalization (or new
    /// `ScxmlDocKind` variant) can fire it without re-plumbing.
    #[error("state '{state_id}': <sce:on-sample link=\"{link}\"> resolves to a forge '{actual_kind}' kind, not 'link'. Only link kind documents back the on-sample subscriber contract. Repoint the reference at one of the build's link kind names. See SCE Protocol-Synthesis RFC §5.E.")]
    OnSampleLinkWrongKind {
        /// State id whose `<sce:on-sample>` carries the
        /// wrongly-kinded reference.
        state_id: String,
        /// Link name as authored.
        link: String,
        /// Forge kind label of the resolved artifact (e.g.
        /// "buffer-pool", "codec"). Slash-path-free wire form to
        /// match the spec-line-1515 family of `Fix::ReplaceOneOf`
        /// diagnostics.
        actual_kind: String,
        /// Sorted list of every link kind name registered in the
        /// build. Drives `Fix::ReplaceOneOf` so authors can repoint
        /// at a legal link kind.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E application-layer
    /// ownership diagnostic (§synth-5-E): a state declares
    /// `<sce:on-sample link="X">` and link `X` is registered, but the
    /// link's forge document does not declare a `<sce:stage-pool>`
    /// element. Without a stage pool the generated `Sample::take()`
    /// has no destination to copy into and the link's
    /// `LinkConfig::stage_copy_hook` falls back to `PanicOnTakeHook`
    /// (sce-link-runtime default) — silently pushing the failure to
    /// runtime callbacks. The diagnostic surfaces the gap at codegen
    /// time so authors decide consciously: either add
    /// `<sce:stage-pool ref="...">` to the link kind, or accept that
    /// callbacks on this link must be borrow-only (no `.take()`
    /// across the callback boundary).
    ///
    /// Schema locality choice: the
    /// stage pool is a *link* property, co-located with rx_pool /
    /// tx_pool on the `<scxml sce:kind="link">` document, not a
    /// deploy-yaml binding property. The
    /// `BindingConfig.stage_pool` field is a
    /// deploy-time override mechanism — orthogonal to this diagnostic.
    #[error("state '{state_id}': <sce:on-sample link=\"{link}\"> targets a link kind whose forge document does not declare a `<sce:stage-pool>` element. Subscriber callbacks on this link cannot escape the borrow lifetime via `Sample::take()` because there is no stage-copy destination. Add `<sce:stage-pool ref=\"...\">` to the link's `.forge` document or restrict callbacks to borrow-only access. See SCE Protocol-Synthesis RFC §5.E.")]
    PoolSampleTakeWithoutStagePool {
        /// State id whose `<sce:on-sample>` triggers the gap.
        state_id: String,
        /// Link name as authored. Cross-references the link kind
        /// document that lacks a `<sce:stage-pool>`.
        link: String,
        /// Sorted list of every buffer-pool kind name registered in
        /// the build. Drives `Fix::ReplaceOneOf` so authors picking
        /// a `<sce:stage-pool ref="...">` value see legal pool names
        /// at hand. Empty when no buffer-pool kind has been declared
        /// anywhere in the build (then the fix is to add a
        /// `<scxml sce:kind="buffer-pool">` document first).
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-E application-layer
    /// ownership diagnostic (§synth-5-E): an
    /// `<sce:on-sample callback="...">` attribute carries an authoring
    /// path that fails its language's path subset. Today's reachable
    /// arms are path-syntax failures (unknown language prefix,
    /// leading/trailing/double `::`, a `::` on the C axis, non-NCName
    /// segment, empty path); future signature inspection extends the
    /// same diagnostic code with shape-mismatch arms (owned-mode first
    /// parameter rejected at the SCE-side parser when a consumer needs
    /// it).
    ///
    /// Diagnostic name preserves spec wording
    /// verbatim; the `reason` field
    /// disambiguates the per-instance message so authors see the
    /// exact path-syntax mistake rather than generic
    /// "callback-signature-non-borrow" wording.
    #[error(
        "state '{state_id}': <sce:on-sample link=\"{link}\" callback=\"{callback}\"> {reason}. \
         The `callback` value must match `rust:crate::module::fn` or `c:identifier`. \
         The borrow-mode contract is enforced at the dispatch site; rustc rejects \
         owned-mode signatures at user-crate compile time, and the C11 backend emits a \
         prototype the host definition must match. See SCE Protocol-Synthesis RFC §5.E."
    )]
    PoolSampleCallbackSignatureNonBorrow {
        /// State id whose `<sce:on-sample callback>` triggers the
        /// path-syntax violation.
        state_id: String,
        /// Link name as authored — surfaces in the message so a
        /// reader can locate the offending element without grepping
        /// for the callback string alone (which may not be unique).
        link: String,
        /// `callback` attribute value verbatim. Carried through to
        /// the wire format's `actual` field so consumers see exactly
        /// what was authored.
        callback: String,
        /// Path-classification result. Drives the message body's
        /// "reason" clause so authors see the specific mistake (vs
        /// generic "malformed callback").
        reason: CallbackPathReason,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-I `<sce:extern>` whitelist rejection
    /// (§synth-5-I): `<sce:extern name="...">` references a
    /// symbol absent from the §synth-5-I baseline registry. `candidates`
    /// rides `Fix::ReplaceOneOf` so authors see closest-match
    /// suggestions without paging through 116 baseline entries.
    /// Parse-time rejection; closed-set membership
    /// follows the `LinkLinkClassUnknown` precedent.
    #[error(
        "<sce:extern name=\"{name}\"> references a symbol that is not on the §5.I baseline whitelist. \
         Choose a registry-listed name (closest matches: {}) or extend the whitelist via a target plugin (deploy.yaml `extern_symbols.target_plugin`).",
        crate::forge::error::joined_or_none(.candidates)
    )]
    ExternSymbolNotInWhitelist {
        /// Symbol name as authored — guaranteed absent from the
        /// registry.
        name: String,
        /// Closest baseline-name candidates, sorted by shared-prefix
        /// length. Bounded at 8 for wire-payload bound.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-I `<sce:extern abi="...">` mismatch
    /// (§synth-5-I): the authored ABI does not match the
    /// registry entry's canonical ABI, which rides `Fix::ReplaceWith`: the
    /// registry names one ABI, so the vocabulary `[c, rust]` is not the
    /// repair — half of it is the value just refused.
    #[error(
        "<sce:extern name=\"{name}\" abi=\"{actual}\"> uses a non-canonical ABI; the registry entry requires `abi=\"{expected}\"`. The accepted set is [\"c\", \"rust\"]."
    )]
    ExternAbiMismatch {
        /// Symbol name (registry-resolved).
        name: String,
        /// Registry's canonical ABI (`c` or `rust`).
        expected: String,
        /// What the author wrote.
        actual: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-I `<sce:extern sig="...">` mismatch
    /// (§synth-5-I): the authored signature does not byte-match
    /// the registry entry's canonical signature. `Fix::Replace`
    /// carries the canonical sig.
    #[error(
        "<sce:extern name=\"{name}\" sig=\"{actual}\"> declares a signature that does not match the registry entry. Replace with `sig=\"{expected}\"`."
    )]
    ExternSignatureMismatch {
        /// Symbol name (registry-resolved).
        name: String,
        /// Registry's canonical signature.
        expected: String,
        /// What the author wrote.
        actual: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-I atomic-family ordering-suffix omission
    /// (§synth-5-I): the authored `name` is an atomic-family base
    /// (`sce_atomic_load`, `sce_atomic_cas_weak`, …) without the
    /// required `_<ordering>_<width>` suffix. `Fix::ReplaceOneOf`
    /// carries the legal completions.
    #[error(
        "<sce:extern name=\"{base}\"> is an atomic-family base without an explicit ordering + width suffix. Pick one of: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    ExternOrderingUnspecified {
        /// Atomic-family base as authored
        /// (e.g. `sce_atomic_load`, `sce_atomic_fence`).
        base: String,
        /// Suffix-bearing legal completions
        /// (e.g. `sce_atomic_load_acquire_u32`, …). 10 entries for
        /// load/store/fetch_*; 15 for cas_*; 4 for fences.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-I target-plugin baseline-shadowing
    /// (§synth-5-I verbatim): a target plugin YAML
    /// (`extern_symbols.target_plugin: <path>`) declares a `name` that
    /// already appears in the §synth-5-I baseline registry.
    /// Additive-composition rule: plugins extend, never override; a
    /// platform-specific impl plugs in via the registry entry's
    /// `crate` field on a differently-named symbol. Repair is
    /// non-algorithmic — the plugin author renames the conflicting
    /// entry to a non-baseline name; SCE cannot synthesize a
    /// candidate. `fix: None` per the wire contract.
    #[error(
        "target plugin {plugin_path} redefines core whitelist symbol `{name}`. Plugin entries extend the §5.I baseline registry but cannot override it (additive composition — extend, never override). Rename the plugin entry to a name not already in the §5.I baseline; for a platform-specific impl, declare the entry under a vendor-prefixed name (e.g. `sce_hw_<symbol>`) and route through the registry entry's `crate` field."
    )]
    ExternTargetPluginSymbolConflict {
        /// Symbol name declared by both the plugin and the baseline.
        name: String,
        /// Plugin file path (deploy-relative or absolute) for source
        /// location surfacing in diagnostic.
        plugin_path: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D — worker kind cannot reach
    /// other workers' state through any path other than its own inbox.
    /// Two static recognition layers are implemented: layer 1 rejects
    /// `<sce:import kind="worker">` siblings inside a worker document
    /// (workers must not import other workers' kinds — encapsulation
    /// boundary); layer 2 rejects SCXML body data-refs whose namespace
    /// prefix names a foreign owner (not the worker's own name, not
    /// `_event` / `_data` / `_name` / `_iolocation`, not the declared
    /// `<sce:outbox ref="...">` target). Layer 3 — `<sce:extern>`
    /// non-inbox symbol use in the body — couples to the §synth-5-I
    /// intrinsic-registry composition and is not implemented until a
    /// consumer needs it; §synth-5-D phrasing "any non-inbox
    /// access" covers all three layers together.
    ///
    /// Fires at parse time; the
    /// per-instance payload carries which layer detected the
    /// violation so the diagnostic message can name the exact path-
    /// syntax mistake. RFC §synth-5-D spec anchor.
    #[error(
        "worker '{worker_name}': {reason}. \
         Workers must communicate with other workers only through their \
         own inbox (consume) and the recipient's inbox via <sce:outbox \
         ref=\"...\"> (produce); all other paths to another worker's \
         state are forbidden per RFC §synth-5-D (\"any non-inbox \
         access to another worker's state\")."
    )]
    WorkerSharedMutableState {
        /// The worker document whose body / sibling imports triggered
        /// the diagnostic. Anchored at the offending DOM node by
        /// `located()` at the call site.
        worker_name: String,
        /// Layered classification — see [`WorkerSharedStateReason`].
        reason: WorkerSharedStateReason,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D cross-resolution. The worker's
    /// `<sce:link-rx ref="X">` names `X` that does not resolve to a
    /// `<sce:import as="X" kind="link">` declaration on this worker
    /// document. `validate_link_pool_framer_resolution` precedent: a
    /// worker driven by a link kind must declare the link via
    /// `<sce:import>` so cross-resolution within
    /// `compile_forge_with_imports` can confirm shape compatibility
    /// before codegen. Closed candidate list rides `Fix::ReplaceOneOf`
    /// with the sorted set of link-kind import aliases (mirroring the
    /// link-class closest-match suggestions). Non-spec diagnostic:
    /// the spec example elides imports but SCE's per-doc compile path
    /// requires explicit cross-resolution.
    #[error(
        "worker '{worker_name}': <sce:link-rx ref=\"{ref_name}\"> references a name that is not imported as a link kind. \
         Declare the link via <sce:import as=\"{ref_name}\" src=\"...\" kind=\"link\"/> on this worker document, or replace the ref with one of the imported link-kind aliases (closest matches: {}).",
        crate::forge::error::joined_or_none(.candidates)
    )]
    WorkerLinkRxRefUnknown {
        /// The worker document whose `<sce:link-rx>` carries the
        /// unresolvable ref. Anchored at the `<sce:link-rx>` node by
        /// `located()` at the call site.
        worker_name: String,
        /// Offending `<sce:link-rx ref>` value as authored.
        ref_name: String,
        /// Sorted closed candidate set — every kind=link alias known
        /// to `parsed.imports` for this document. Wire payload's
        /// `Fix::ReplaceOneOf` consumes this verbatim.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P *Migration* (worker, §synth-5-D) —
    /// `<sce:inbox>` names no queue: it carries the removed inline `depth`
    /// and/or `ordering` attributes. The inbox is now a queue the worker
    /// imports and refers to by alias (`<sce:inbox ref="..."/>`); the queue
    /// document owns the capacity and the algorithm, and the ordering is the
    /// algorithm's, not an author's choice. The fix names the queue document
    /// that is exactly what the old ring held: `capacity = depth - 1`, one
    /// producer, one consumer, `wait-free` progress.
    #[error(
        "worker '{worker_name}': <sce:inbox {removed}> names no queue. The inline `depth` and `ordering` attributes are removed: \
         import a queue document with `<sce:import kind=\"queue\" .../>` and write `<sce:inbox ref=\"<alias>\"/>`. \
         The queue that holds what this ring held declares {replacement} (SCE Protocol-Synthesis RFC §5.P, Migration)."
    )]
    WorkerInboxInlineRemoved {
        /// The worker document whose `<sce:inbox>` carries the removed
        /// attributes. Anchored at the `<sce:inbox>` node by `located()`.
        worker_name: String,
        /// The removed attributes as authored, in document order
        /// (`depth="16"`, `ordering="acq_rel"`).
        removed: String,
        /// The queue document that replaces them, spelled out: the capacity
        /// is `depth - 1` when the depth parses, the formula when it does not.
        replacement: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P *Migration* (worker, §synth-5-D) —
    /// `<sce:inbox ref>` does not name an `<sce:import kind="queue">` of this
    /// worker document. Same closed-set shape as
    /// [`Self::WorkerLinkRxRefUnknown`]: `candidates` are the sorted aliases
    /// of the queue imports, and the fix replaces the ref with one of them.
    #[error(
        "worker '{worker_name}': <sce:inbox ref=\"{ref_name}\"> references a name that is not imported as a queue kind. \
         Declare the queue via <sce:import as=\"{ref_name}\" src=\"...\" kind=\"queue\"/> on this worker document, \
         or replace the ref with one of the imported queue-kind aliases (closest matches: {}).",
        crate::forge::error::joined_or_none(.candidates)
    )]
    WorkerInboxRefUnknown {
        /// The worker document whose `<sce:inbox>` carries the unresolvable
        /// ref. Anchored at the `<sce:inbox>` node by `located()`.
        worker_name: String,
        /// Offending `<sce:inbox ref>` value as authored.
        ref_name: String,
        /// Sorted closed candidate set — every kind=queue alias known to
        /// `parsed.imports` for this document.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P *Migration* (worker, §synth-5-D) — the
    /// queue a worker names as its inbox declares `consumers` `many`. A worker
    /// is the one context that pops its inbox, so the queue must declare
    /// `consumers` `one`; a `many`-consumer queue is a different contract and
    /// its algorithm (and cost) is chosen for it.
    #[error(
        "worker '{worker_name}': <sce:inbox ref=\"{queue_alias}\"> names queue '{queue_name}', which declares consumers=\"many\". \
         A worker is the only consumer of its inbox: declare `consumers` `one` in the queue document (SCE Protocol-Synthesis RFC §5.P, Migration)."
    )]
    WorkerInboxQueueNotSingleConsumer {
        /// The worker document whose inbox names the queue. Anchored at the
        /// `<sce:inbox>` node by `located()`.
        worker_name: String,
        /// The import alias the worker refers to the queue by.
        queue_alias: String,
        /// The queue document's own name.
        queue_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D
    /// (`worker/scheduler-unsupported`) — a Worker doc reached
    /// `compile_forge_with_deploy` but the resolved target
    /// machine does not list it under `machines.<m>.workers`. The
    /// cooperative scheduler tracks one tick slot per declared worker;
    /// an undeclared worker has no slot, so codegen would emit a
    /// worker the scheduler cannot account for. The deploy-side anchor
    /// for the slot-count sum check is
    /// `mesh::error::DeployError::SchedulerIncompatibleWithWorkerCount`
    /// (spec §synth-5-K); the forge-side anchor here fires on the
    /// per-doc miss.
    #[error(
        "worker '{worker_name}': not declared in deploy.yaml under \
         `machines.{machine}.workers`. SCE Protocol-Synthesis RFC §synth-5-D \
         (`worker/scheduler-unsupported`) — the cooperative scheduler \
         tracks one tick slot per declared worker; an undeclared \
         worker has no slot. Repair: add `{worker_name}:` under \
         `machines.{machine}.workers:` in deploy.yaml, or remove the \
         Worker doc from the build."
    )]
    WorkerSchedulerUnsupported {
        /// Worker name from `<scxml sce:kind="worker" name="...">`.
        worker_name: String,
        /// Target machine that did not list the worker.
        machine: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D worker-outbox cross-resolution —
    /// `<sce:outbox ref="X">`
    /// names an owner segment (`X.split('.').next()`) that does not
    /// resolve to a recorded statechart or worker doc in the build's
    /// [`crate::forge::cross_doc_registry::SceCrossDocRegistry`].
    /// Both statechart and worker recipients are admitted per §synth-5-D
    /// ("any non-inbox access" admits inbox access regardless of
    /// owner kind). The failure axis splits: this code
    /// fires on owner-not-in-registry; [`Self::WorkerOutboxTargetWrongKind`]
    /// fires when the owner resolves but to an incompatible kind (e.g.
    /// link kind); [`Self::WorkerOutboxTargetSuffixInvalid`] fires on
    /// suffix !=  `inbox` per the strict-suffix rule.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the sorted
    /// union of statechart + worker doc names (each suffixed with
    /// `.inbox` so the candidate strings are drop-in replacements for
    /// the entire `ref` attribute). Precedent:
    /// [`Self::WorkerLinkRxRefUnknown`] uses the same sorted-closed-set
    /// shape.
    #[error(
        "worker '{worker_name}': <sce:outbox ref=\"{outbox_value}\"> names owner '{owner}' which is not a registered statechart or worker. \
         Declare the recipient as a separate `.scxml` document in this build (statechart: `<scxml name=\"{owner}\">`; worker: `<scxml sce:kind=\"worker\" name=\"{owner}\">`), or replace the ref with one of the registered recipients: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    WorkerOutboxRefUnknown {
        /// The worker document whose `<sce:outbox>` carries the
        /// unresolvable ref. Anchored at the `<sce:outbox>` node by
        /// `located()` at the call site.
        worker_name: String,
        /// `<sce:outbox ref>` value as authored (full
        /// `<owner>.<suffix>` string).
        outbox_value: String,
        /// Owner segment extracted from `outbox_value` (the substring
        /// before the first `.`). Surfaced so the diagnostic message
        /// names the failing segment rather than burying it in the
        /// full ref string.
        owner: String,
        /// Sorted closed candidate set — every registered statechart +
        /// worker doc name, each suffixed with `.inbox` so each entry
        /// is a complete drop-in replacement for the offending `ref`
        /// attribute value. Wire payload's `Fix::ReplaceOneOf` consumes
        /// this verbatim.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D worker-outbox cross-resolution —
    /// `<sce:outbox ref="X">`
    /// names an owner that *does* resolve in the cross-doc registry but
    /// to a kind incompatible with the outbox contract (today: link
    /// kind, since `<sce:outbox>` can only target the heapless::spsc::Queue
    /// inbox primitive that statechart + worker docs both lower into).
    /// Distinct from [`Self::WorkerOutboxRefUnknown`] (owner not in
    /// registry at all) so authors get distinct repair guidance: a
    /// wrong-kind hit usually means the author confused a link import
    /// alias with a statechart name; an unknown hit usually means a
    /// typo or a missing file.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the same
    /// sorted union as [`Self::WorkerOutboxRefUnknown`] — valid
    /// statechart + worker `.inbox` targets.
    #[error(
        "worker '{worker_name}': <sce:outbox ref=\"{outbox_value}\"> names '{owner}' which is registered as a {actual_kind} kind, not a statechart or worker. \
         Outbox refs may only target statechart or worker inboxes (RFC §synth-5-D \"any non-inbox access\" by negation admits inbox access on statechart + worker kinds). Replace with one of: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    WorkerOutboxTargetWrongKind {
        /// The worker document whose `<sce:outbox>` carries the
        /// wrong-kind ref. Anchored at the `<sce:outbox>` node by
        /// `located()` at the call site.
        worker_name: String,
        /// `<sce:outbox ref>` value as authored.
        outbox_value: String,
        /// Owner segment extracted from `outbox_value`.
        owner: String,
        /// Actual kind registered for `owner` in the cross-doc registry
        /// (e.g. `"link"` for a link import alias mistaken for a
        /// statechart). Slash-path label from
        /// [`crate::forge::cross_doc_registry::ScxmlDocKind::as_str`].
        actual_kind: String,
        /// Sorted closed candidate set — same union shape as
        /// [`Self::WorkerOutboxRefUnknown::candidates`].
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D worker-outbox cross-resolution —
    /// `<sce:outbox ref="X">`
    /// declares a suffix !=  `inbox`, violating the
    /// strict-suffix rule. §synth-5-D example writes
    /// `session_fsm.inbox` exactly; codegen contract for both
    /// statechart and worker recipients is "deliver to the
    /// heapless::spsc::Queue named `inbox`" (§synth-5-J-2 codegen
    /// table), so other suffixes (`.event_loop`, `.inbx` typos, bare
    /// `<owner>` without dot, …) have no codegen contract today.
    ///
    /// Repair is deterministic: keep the authored owner, replace the
    /// suffix with the literal `inbox`. `Fix::ReplaceWith` carries
    /// `"{owner}.inbox"`. Single-value repair places this in the
    /// `NeutralOrDeterministic` non-overlap class.
    ///
    /// Suffix is checked before owner — even if the owner is also
    /// unresolvable, the syntactic repair surfaces first. One-error-
    /// at-a-time wire policy then surfaces the owner failure on the
    /// next build cycle after the suffix is fixed.
    #[error(
        "worker '{worker_name}': <sce:outbox ref=\"{outbox_value}\"> declares suffix '{suffix}' but the only legal suffix is 'inbox' (RFC §synth-5-D example: `<owner>.inbox`; §synth-5-J-2 codegen table fixes the recipient queue name to `inbox`). \
         Replace with `{owner}.inbox`."
    )]
    WorkerOutboxTargetSuffixInvalid {
        /// The worker document whose `<sce:outbox>` carries the
        /// suffix-invalid ref. Anchored at the `<sce:outbox>` node by
        /// `located()`.
        worker_name: String,
        /// `<sce:outbox ref>` value as authored.
        outbox_value: String,
        /// Owner segment as authored (substring before the first `.`,
        /// or the entire `outbox_value` if there is no `.`). Used to
        /// compose the deterministic `Fix::ReplaceWith` target.
        owner: String,
        /// Suffix as authored (substring after the first `.`, or empty
        /// when no `.` is present — both forms violate the strict
        /// `<owner>.inbox` requirement).
        suffix: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-D
    /// (`timer/period-below-tick-rate`) — `<sce:period>` declared
    /// shorter than `scheduler.tick_period_us`. The cooperative
    /// scheduler cannot dispatch a timer faster than its tick rate.
    #[error(
        "timer '{timer_name}': <sce:period> = {period_us} us is shorter \
         than scheduler.tick_period_us = {tick_period_us} us on machine \
         '{machine}'. SCE Protocol-Synthesis RFC §synth-5-D \
         (`timer/period-below-tick-rate`) — the cooperative scheduler \
         dispatches at most one timer per tick, so a period below the \
         tick rate would miss every other deadline. Repair: raise \
         `<sce:period>` to >= {tick_period_us}us, or lower \
         `scheduler.tick_period_us` (warning: lowering tick rate \
         increases scheduler overhead), or switch the target machine \
         to `scheduler.kind: tokio` / `rt` (preemptive)."
    )]
    TimerPeriodBelowTickRate {
        /// Timer name from `<scxml sce:kind="timer" name="...">`.
        timer_name: String,
        /// Target machine whose scheduler tick rate this period falls below.
        machine: String,
        /// Period declared in the source SCXML (microseconds).
        period_us: u64,
        /// Cooperative scheduler tick period (microseconds).
        tick_period_us: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/ordering-sorted-requires-index-by`) — a
    /// `<sce:ordering>sorted-by(index-by)</sce:ordering>` declaration
    /// without an accompanying `<sce:index-by field="..."/>` element.
    /// §synth-5-L fixes the SortedByIndex iteration order to the
    /// `index-by` field; without that field there is no comparator the
    /// codegen can lower. Parse-time structure check.
    #[error(
        "bounded-collection '{collection_name}': <sce:ordering>sorted-by(index-by)</sce:ordering> declared without <sce:index-by field=\"...\"/>. \
         SCE Protocol-Synthesis RFC §synth-5-L fixes sorted iteration to the `index-by` field; without it the codegen has no comparator to lower. \
         Repair: add an `<sce:index-by field=\"FIELD\"/>` element naming a field of the element-type struct, or change `<sce:ordering>` to `insertion`."
    )]
    CollectionOrderingSortedRequiresIndexBy {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/storage-not-exactly-one`)
    /// — a queue document that writes none, or more than one, of
    /// `<sce:bounded>`, `<sce:segmented>` and `<sce:intrusive>`. The storage
    /// mode selects the algorithm, the memory profile it can run on and the
    /// reclamation it needs, so there is no default to fall back on.
    #[error(
        "queue '{queue_name}': {} of <sce:bounded>, <sce:segmented>, <sce:intrusive> written ({}); exactly one is required. \
         SCE Protocol-Synthesis RFC §5.P: the storage mode selects the algorithm, so a default would choose one the author never saw. \
         Repair: keep the one storage element the queue should use and remove the others.",
        .written.len(),
        .written.join(", ")
    )]
    QueueStorageNotExactlyOne {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The storage elements the document writes, in document order.
        written: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/allocator-progress-missing`)
    /// — `<sce:segmented>` without `allocator-progress`. The progress check
    /// runs at build time and the allocator arrives only at run time, so the
    /// document has to state what it relies on.
    #[error(
        "queue '{queue_name}': <sce:segmented> has no allocator-progress attribute. \
         SCE Protocol-Synthesis RFC §5.P: a segmented push allocates when the tail segment is full, so its progress is the lesser of the ring's and the allocator's, and the build-time check needs the allocator's. \
         Repair: add allocator-progress=\"wait-free\", \"lock-free\" or \"blocking\", whichever the injected allocator guarantees."
    )]
    QueueAllocatorProgressMissing {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/progress-unreachable`) —
    /// the declared `<sce:progress>` is stronger than the algorithm the
    /// selection table gives this storage mode and cardinality. Refused rather
    /// than weakened: a declaration the queue cannot keep is a contract the
    /// author would rely on.
    #[error(
        "queue '{queue_name}': <sce:progress>{declared}</sce:progress> cannot be met: the {algorithm} that {storage} storage selects (producers {producers}, consumers {consumers}) gives {reachable}. \
         SCE Protocol-Synthesis RFC §5.P: progress is declared, checked, and never silently weakened. \
         Repair: declare {reachable}, or {otherwise}."
    )]
    QueueProgressUnreachable {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The progress the document declares.
        declared: String,
        /// The strongest progress the selected algorithm gives both push and pop.
        reachable: String,
        /// The selected algorithm, as the RFC names it.
        algorithm: String,
        /// The storage mode (`bounded`, `segmented` or `intrusive`).
        storage: String,
        /// `one` or `many`.
        producers: String,
        /// `one` or `many`.
        consumers: String,
        /// The other repair, after "declare {reachable}, or": a row whose
        /// algorithm gives the declaration. Another cardinality or storage mode
        /// for the published rows; owner sharing, or a queue those rows serve,
        /// for the locked ring (ADR 0157 D2).
        otherwise: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/participants-unresolved`)
    /// — the selected algorithm needs a ring size or a reclamation domain
    /// sized by `<sce:participants>`, and the document writes none. An SCQ
    /// ring is correct only for as many enqueuers and dequeuers as it has
    /// slots, so the generator cannot choose the ring without the number.
    #[error(
        "queue '{queue_name}': the {algorithm} that {storage} storage selects (producers {producers}, consumers {consumers}) needs <sce:participants>, and the document writes none. \
         SCE Protocol-Synthesis RFC §5.P: its ring is correct only for as many contexts per side as it has slots (Nikolaev 2019 §5.1), so the ring is sized from the participants. \
         Repair: add <sce:participants const=\"N\"/> (or source=\"deploy\" key=\"...\"), N being the most contexts that hold a handle on one side at once."
    )]
    QueueParticipantsUnresolved {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The selected algorithm, as the RFC names it.
        algorithm: String,
        /// The storage mode (`bounded` or `segmented`).
        storage: String,
        /// `one` or `many`.
        producers: String,
        /// `one` or `many`.
        consumers: String,
    },

    /// ADR 0157 D2 (`queue/full-policy-not-for-storage`) — a full policy other
    /// than `refuse`, or a fullness, written for a storage mode no row of which
    /// serves it: any of them on `<sce:intrusive>`, whose push never meets a
    /// full queue; `evict-oldest` and `drop-newest` on `<sce:segmented>`; and an
    /// exact fullness there for several producers or consumers. Refused rather
    /// than lowered to a queue that refuses where the document said otherwise.
    #[error(
        "queue '{queue_name}': {written} is not served by {storage} storage: {reason}. \
         ADR 0157 D2: a queue is given only a row that keeps the full policy and the fullness it declares, and no {storage} row keeps this one. \
         Repair: remove it, so that a full queue refuses the push and the push keeps its element, or use <sce:bounded> storage, whose locked and sequential rings serve every policy at an exact fullness."
    )]
    QueueFullPolicyNotForStorage {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// What the document writes that no row serves, as it writes it:
        /// `<sce:on-full>evict-oldest</sce:on-full>` or `fullness="exact"`.
        written: String,
        /// The storage mode (`intrusive` or `segmented`).
        storage: String,
        /// Why no row of that storage mode serves it.
        reason: String,
    },

    /// ADR 0157 D2 (`queue/close-not-for-storage`) — `<sce:closable/>` on a
    /// storage mode no row of which holds a close: `<sce:intrusive>`, whose
    /// push is an exchange that cannot fail, and `<sce:segmented>` until a
    /// candidate that closes is promoted.
    #[error(
        "queue '{queue_name}': <sce:closable/> is not served by {storage} storage: {reason}. \
         ADR 0157 D2: a queue that can be closed is a type of its own, whose push and pop answer that it is closed, and no {storage} row holds a close. \
         Repair: remove <sce:closable/>, or use <sce:bounded> storage, whose locked and sequential rings hold one."
    )]
    QueueCloseNotForStorage {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The storage mode (`intrusive` or `segmented`).
        storage: String,
        /// Why no row of that storage mode holds a close.
        reason: String,
    },

    /// ADR 0157 D2 (`queue/owner-queue-in-two-contexts`) — `<sce:sharing>owner</sce:sharing>`
    /// on a queue that names more than one context: a side the document
    /// declares `many`, or a deploy placement whose participants are not one
    /// context. The sequential ring an owner queue selects takes no lock and
    /// makes no atomic access, so a second context would race it.
    #[error(
        "queue '{queue_name}': <sce:sharing>owner</sce:sharing> says one context runs every producer and every consumer, and {contexts} names more than one. \
         ADR 0157 D2: an owner queue is served with no lock and no atomic access, so a second context would race it, and an interrupt handler is a context of its own. \
         Repair: declare <sce:sharing>shared</sce:sharing>, or run every producer and every consumer in the one context."
    )]
    QueueOwnerQueueInTwoContexts {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// What names the second context: a side declared `many`, or the
        /// deploy placement and what it lists.
        contexts: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/deploy-limit-unresolved`)
    /// — `<sce:bounded source="deploy" key="...">` or `<sce:participants
    /// source="deploy" key="...">` names a `machines.<machine>.limits.<limit>`
    /// whose `<limit>` is not declared in deploy.yaml. Both take the §synth-5-L
    /// `CapacitySource` forms and both lower to a compile-time constant (the
    /// ring is sized from them), so an unresolved key blocks emission.
    ///
    /// Fires only on the `compile_forge_with_deploy` path, and
    /// silent-skips a key whose machine segment is not the target machine, as
    /// `collection/capacity-unresolved` does. The closed candidate list rides
    /// `Fix::ReplaceOneOf` with the sorted limit names declared under
    /// `machines.<machine>.limits:`.
    #[error(
        "queue '{queue_name}': <sce:{element} source=\"deploy\" key=\"{key}\"/> references limit '{limit}' on machine '{machine}', but deploy.yaml does not declare `machines.{machine}.limits.{limit}`. \
         SCE Protocol-Synthesis RFC §5.P: a queue's capacity and participants take the §5.L capacity forms and resolve at codegen time to a constant from `machines.<machine>.limits.<limit>:`; an unresolved limit blocks emission. \
         Repair: declare `{limit}: <count>` under `machines.{machine}.limits:` in deploy.yaml (declared limits today: {}), or write the element with `const=\"N\"`.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    QueueDeployLimitUnresolved {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The element that named the key: `bounded` or `participants`.
        element: String,
        /// The key as authored (`machines.<machine>.limits.<limit>`).
        key: String,
        /// Target machine (the key's middle segment).
        machine: String,
        /// Limit name (the key's final segment).
        limit: String,
        /// Sorted limit names declared under `machines.<machine>.limits:`.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/element-type-not-a-kind`)
    /// — `<sce:element-type>` does not name a codec or procedure document in
    /// this build. The queue stores the element document's own type, so the
    /// name has to resolve exactly as a bounded collection's does.
    ///
    /// Raised by the cross-document pass of
    /// `compile_scxml_with_imports`, which holds the element
    /// candidates; a single-document compile cannot resolve it. The closed
    /// candidate list rides `Fix::ReplaceOneOf` with the sorted codec and
    /// procedure names.
    #[error(
        "queue '{queue_name}': <sce:element-type>{element_type}</sce:element-type> does not name a codec-kind struct or procedure-kind state record in this build. \
         SCE Protocol-Synthesis RFC §5.P: the queue stores the element document's own type, which resolves as a bounded collection's element does. \
         Declare the element type as a separate `.scxml` document (codec: `<scxml sce:kind=\"codec\" name=\"{element_type}\">`; procedure: `<scxml sce:kind=\"procedure\" name=\"{element_type}\">`), or replace the body text with one of the registered candidates: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    QueueElementTypeNotAKind {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// `<sce:element-type>` body text as authored.
        element_type: String,
        /// Sorted codec and procedure document names in the build.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P, as ADR 0088 amends it
    /// (`queue/intrusive-link-field-removed`) — `<sce:intrusive>` carries the
    /// removed `link-field` attribute. An intrusive queue links nodes of a type
    /// its runtime defines, and the element is the value a node holds, so the
    /// element carries no link and the author names none. The repair removes
    /// the attribute; the field the attribute named can then leave the element
    /// codec, since nothing reads it as a link any more. Judged on the queue
    /// document alone, before the element type is resolved.
    #[error(
        "queue '{queue_name}': <sce:intrusive link-field=\"{link_field}\"/> names a link field of element-type '{element_type}', and the element no longer carries the link. \
         An intrusive queue links nodes its runtime defines, and each node holds an element as its value (ADR 0088, amending SCE Protocol-Synthesis RFC §5.P). \
         Remove `link-field` and write `<sce:intrusive/>`; the field '{link_field}' can leave the element's codec, '{element_type}'."
    )]
    QueueIntrusiveLinkFieldRemoved {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// `link-field` value as authored.
        link_field: String,
        /// `<sce:element-type>` body text as authored (not yet resolved).
        element_type: String,
    },

    // RFC §synth-5-S: the broadcast log's refusals begin here.
    /// ADR 0062 §3 (`broadcast-log/element-type-not-a-kind`) —
    /// `<sce:element-type>` does not name a codec or procedure document in
    /// this build. The log stores the bytes of the element document's own wire
    /// form, so the name has to resolve exactly as a queue's does.
    ///
    /// Raised by the cross-document pass of
    /// `compile_scxml_with_imports`, which holds the element
    /// candidates; a single-document compile cannot resolve it. The closed
    /// candidate list rides `Fix::ReplaceOneOf` with the sorted codec and
    /// procedure names.
    #[error(
        "broadcast-log '{log_name}': <sce:element-type>{element_type}</sce:element-type> does not name a codec-kind struct or procedure-kind state record in this build. \
         ADR 0062 §3: the log stores the bytes of the element document's own wire form, which resolves as a queue's element does. \
         Declare the element type as a separate `.scxml` document (codec: `<scxml sce:kind=\"codec\" name=\"{element_type}\">`; procedure: `<scxml sce:kind=\"procedure\" name=\"{element_type}\">`), or replace the body text with one of the registered candidates: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    BroadcastLogElementTypeNotAKind {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// `<sce:element-type>` body text as authored.
        element_type: String,
        /// Sorted codec and procedure document names in the build.
        candidates: Vec<String>,
    },

    /// ADR 0062 §3 (`broadcast-log/element-size-unbounded`) — the element
    /// document's encoded size is not a constant of the build. A slot holds the
    /// element's bytes as a fixed number of words (ADR 0062 §4), so an element
    /// whose size varies has no slot to live in.
    ///
    /// Raised by the cross-document pass beside
    /// `broadcast-log/element-type-not-a-kind`, on the element-type row, from
    /// [`crate::forge::codec_size::largest_encoded_bytes`]: `reason` is that
    /// refusal's own text, which names the field and the declaration it lacks
    /// (ADR 0062, "What step 6a landed").
    #[error(
        "broadcast-log '{log_name}': the encoded size of element-type '{element_type}' ({element_kind} kind) is not a build-time constant: {reason}. \
         ADR 0062 §4: a slot holds the element's wire bytes as a fixed number of words. \
         Repair: bound the element (a `sce:max-size` on each variable-length field), or log a fixed-size record that refers to the variable part."
    )]
    BroadcastLogElementSizeUnbounded {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// Element-type name, already resolved to a codec or procedure.
        element_type: String,
        /// `codec` or `procedure`.
        element_kind: String,
        /// What makes the size unbounded, in a clause that follows "is not a
        /// build-time constant: ".
        reason: String,
    },

    /// ADR 0062 §8 (`broadcast-log/producers-many-unsupported`) —
    /// `<sce:producers>many</sce:producers>`. The document parses, and the kind
    /// refuses it: with several producers a claimed but unpublished sequence
    /// number is a hole that readers can neither return nor skip.
    #[error(
        "broadcast-log '{log_name}': <sce:producers>many</sce:producers> is not offered. \
         ADR 0062 §8: with several producers a claimed but unpublished sequence number is a hole that readers can neither return nor skip, and the design that closes it gives readers a weaker progress and needs a read-modify-write atomic. \
         Repair: declare <sce:producers>one</sce:producers> (several producers publish through one context that owns the log's producer handle)."
    )]
    BroadcastLogProducersManyUnsupported {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
    },

    /// ADR 0062 §3 (`broadcast-log/progress-unreachable`) — the declared
    /// `<sce:progress>` is stronger than the row the selection table gives the
    /// log. Refused rather than weakened: a declaration the log cannot keep is
    /// a contract the author would rely on.
    #[error(
        "broadcast-log '{log_name}': <sce:progress>{declared}</sce:progress> cannot be met: the log's selection row gives {reachable}. \
         ADR 0062 §3: progress is declared, checked, and never silently weakened. \
         Repair: declare {reachable}."
    )]
    BroadcastLogProgressUnreachable {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The progress the document declares.
        declared: String,
        /// The strongest progress the selection row gives both publish and read.
        reachable: String,
    },

    /// ADR 0062 §3 (`broadcast-log/deploy-limit-unresolved`) —
    /// `<sce:retention source="deploy" key="...">` names a
    /// `machines.<machine>.limits.<limit>` whose `<limit>` is not declared in
    /// deploy.yaml. The retention takes the §synth-5-L `CapacitySource` forms and
    /// lowers to a compile-time constant (the ring is sized from it), so an
    /// unresolved key blocks emission, as a queue's does.
    ///
    /// Fires only on the path that holds a deploy and a target machine
    /// (`resolve_broadcast_log_retention`), and a key whose machine
    /// segment is not the target machine is left to that machine's own compile,
    /// as for `queue/deploy-limit-unresolved`. The closed candidate list rides
    /// `Fix::ReplaceOneOf` with the sorted limit names declared under
    /// `machines.<machine>.limits:`.
    #[error(
        "broadcast-log '{log_name}': <sce:retention source=\"deploy\" key=\"{key}\"/> references limit '{limit}' on machine '{machine}', but deploy.yaml does not declare `machines.{machine}.limits.{limit}`. \
         SCE Protocol-Synthesis RFC §5.S: a retention written as a deploy key takes the §5.L capacity forms and resolves at codegen time to a constant from `machines.<machine>.limits.<limit>:`, as a queue's capacity does; an unresolved limit blocks emission. \
         Repair: declare `{limit}: <count>` under `machines.{machine}.limits:` in deploy.yaml (declared limits today: {}), or write the retention with `entries=\"N\"`.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    BroadcastLogDeployLimitUnresolved {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The key as authored (`machines.<machine>.limits.<limit>`).
        key: String,
        /// Target machine (the key's middle segment).
        machine: String,
        /// Limit name (the key's final segment).
        limit: String,
        /// Sorted limit names declared under `machines.<machine>.limits:`.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/overflow-policy-oldest-wins-requires-ordering-insertion`)
    /// — `<sce:on-overflow>oldest-wins</sce:on-overflow>` declared
    /// together with `<sce:ordering>sorted-by(index-by)</sce:ordering>`.
    /// §synth-5-L lists this combination as the explicit anti-
    /// pattern: the `oldest-wins` policy presumes a temporal ordering
    /// (insertion timestamp) that `sorted-by` mode replaces with the
    /// `index-by` field comparator, so "oldest" has no defined meaning.
    /// Parse-time structure check.
    #[error(
        "bounded-collection '{collection_name}': <sce:on-overflow>oldest-wins</sce:on-overflow> requires <sce:ordering>insertion</sce:ordering>, but ordering is `sorted-by(index-by)`. \
         SCE Protocol-Synthesis RFC §synth-5-L lists this combination as the explicit anti-pattern: `oldest-wins` presumes a temporal ordering that `sorted-by` replaces with the `index-by` field comparator. \
         Repair: change `<sce:ordering>` to `insertion` (keeps the oldest-wins policy), or change `<sce:on-overflow>` to `reject` / `diagnostic-event`."
    )]
    CollectionOverflowPolicyOldestWinsRequiresOrderingInsertion {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`mem/reassembly-pool-variant-missing-max-fragments`) —
    /// `<sce:variant>reassembly</sce:variant>` declared on a buffer-pool
    /// without an accompanying `<sce:max-fragments-per-message>` sibling.
    /// §synth-5-M fixes the per-slot fragment-index bitmap width to
    /// this value; without it codegen has no upper bound on the per-slot
    /// fragment-ID tracking. Parse-time structure check.
    #[error(
        "buffer-pool '{pool_name}': <sce:variant>reassembly</sce:variant> declared without <sce:max-fragments-per-message>N</sce:max-fragments-per-message>. \
         SCE Protocol-Synthesis RFC §synth-5-M fixes the per-slot fragment-index bitmap width to this value; without it codegen has no upper bound on the per-slot fragment-ID tracking. \
         Repair: add an `<sce:max-fragments-per-message>N</sce:max-fragments-per-message>` element with a positive integer N derived from the wire framer's per-message maximum."
    )]
    MemReassemblyPoolVariantMissingMaxFragments {
        /// Buffer-pool name from `<scxml sce:kind="buffer-pool" name="...">`.
        pool_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`mem/reassembly-pool-variant-missing-timeout`) —
    /// `<sce:variant>reassembly</sce:variant>` declared on a buffer-pool
    /// without an accompanying `<sce:reassembly-timeout-ms>` sibling.
    /// §synth-5-M fixes the per-slot deadline field to
    /// this value; without it the reassembly FSM has no
    /// `Receiving → TimedOut` edge timer (`docs/reassembly-fsm.md`
    /// §2.4.5). Parse-time structure check.
    #[error(
        "buffer-pool '{pool_name}': <sce:variant>reassembly</sce:variant> declared without <sce:reassembly-timeout-ms>N</sce:reassembly-timeout-ms>. \
         SCE Protocol-Synthesis RFC §synth-5-M fixes the per-slot deadline field to this value; without it the reassembly FSM has no `Receiving → TimedOut` edge timer (`docs/reassembly-fsm.md` §2.4.5). \
         Repair: add an `<sce:reassembly-timeout-ms>N</sce:reassembly-timeout-ms>` element with a positive integer N (milliseconds) derived from link latency budget and acceptable hold time."
    )]
    MemReassemblyPoolVariantMissingTimeout {
        /// Buffer-pool name from `<scxml sce:kind="buffer-pool" name="...">`.
        pool_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`mem/reassembly-slot-size-below-declared-mtu`) — an `<sce:rx-pool
    /// ref>` binding resolved to a buffer-pool whose `<sce:slot-size>`
    /// is smaller than the bound link's `mtu_bytes`. The slot cannot
    /// hold a single full-MTU datagram; even the non-fragmented happy
    /// path fails to admit one wire frame. Cross-doc consumer
    /// of `resolve_link_rx_pool_slot_count` (silent-skip on join
    /// failure).
    #[error(
        "buffer-pool '{pool_name}' is bound as RX pool for link '{link_name}' on machine '{machine}', but `<sce:slot-size>{slot_size}</sce:slot-size>` is smaller than the link's `mtu_bytes: {mtu_bytes}`. \
         SCE Protocol-Synthesis RFC §synth-5-M — the slot cannot admit a single full-MTU datagram, so even the non-fragmented happy path fails. \
         Repair: raise `<sce:slot-size>` on pool '{pool_name}' to >= {mtu_bytes}, lower `mtu_bytes` on link '{link_name}', or bind a different (larger) pool."
    )]
    MemReassemblySlotSizeBelowDeclaredMtu {
        /// Buffer-pool name from `<scxml sce:kind="buffer-pool" name="...">`.
        pool_name: String,
        /// Pool's declared `<sce:slot-size>` value.
        slot_size: u32,
        /// Link's declared `mtu_bytes` from deploy.yaml.
        mtu_bytes: u32,
        /// Deploy machine hosting the link binding.
        machine: String,
        /// Link name (joins deploy.yaml + forge `<sce:link>`).
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`reassembly/max-fragments-insufficient-for-mtu`) — reassembly-
    /// variant pool's `<sce:slot-size>` cannot hold the worst-case
    /// reassembled message implied by `<sce:max-fragments-per-message>`
    /// and the bound link's `mtu_bytes`. Spec invariant verbatim:
    /// `slot_size >= max-fragments-per-message × mtu_bytes`. Hard
    /// error. Cross-doc consumer.
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' is bound to link '{link_name}' on machine '{machine}', but `<sce:slot-size>{slot_size}</sce:slot-size>` cannot hold the worst-case reassembled message: `<sce:max-fragments-per-message>{max_fragments_per_message}</sce:max-fragments-per-message> × link.mtu_bytes ({mtu_bytes}) = {required}` bytes required. \
         SCE Protocol-Synthesis RFC §synth-5-M verbatim: `slot_size >= max-fragments-per-message × mtu_bytes` — worst-case message must complete reassembly within declared bounds. \
         Repair: raise `<sce:slot-size>` on pool '{pool_name}' to >= {required}, lower `<sce:max-fragments-per-message>`, or lower link `mtu_bytes`."
    )]
    ReassemblyMaxFragmentsInsufficientForMtu {
        pool_name: String,
        slot_size: u32,
        max_fragments_per_message: u32,
        mtu_bytes: u32,
        required: u32,
        machine: String,
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`reassembly/expected-fragmentation-rate-high`) — the bound
    /// link's `expected_p99_bytes` exceeds the regular RX pool's
    /// `<sce:slot-size>` such that more than 25% of inbound traffic
    /// would run the ARCHITECTURE §9.3 stage-copy path. Default
    /// warning per spec (suppressible via
    /// `<sce:accept-stage-copy-rate>` on the link source, gated by
    /// the deploy `stage_copy_policy`). Silent-skip when no regular
    /// `BufferPoolVariant::Default`
    /// pool is bound (the formula references "the
    /// regular RX pool's slot_size" which does not exist for the link).
    #[error(
        "link '{link_name}' on machine '{machine}': `expected_p99_bytes: {expected_p99_bytes}` exceeds RX pool '{pool_name}' `<sce:slot-size>{slot_size}</sce:slot-size>` by more than the 25% default stage-copy threshold (rate = {rate_percent}%). \
         SCE Protocol-Synthesis RFC §synth-5-M — `(expected_p99_bytes - rx_pool.slot_size) / expected_p99_bytes > 0.25` triggers the warning. \
         Repair: raise `<sce:slot-size>` on pool '{pool_name}', lower `expected_p99_bytes` (with justification), or add `<sce:accept-stage-copy-rate>` on the link source."
    )]
    ReassemblyExpectedFragmentationRateHigh {
        pool_name: String,
        slot_size: u32,
        expected_p99_bytes: u32,
        rate_percent: u32,
        machine: String,
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`reassembly/untrusted-link-binding`) — reassembly-variant
    /// pool bound to a link with `trust_class: untrusted` or
    /// `session_arming`. Hard error: fragmentation on these links
    /// is forbidden; only `established_session` links may carry
    /// fragmented traffic. Defends against UDP source-IP spoofing
    /// exhausting per-peer quota space.
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' is bound to link '{link_name}' on machine '{machine}', but the link declares `trust_class: {trust_class}`. \
         SCE Protocol-Synthesis RFC §synth-5-M — only `trust_class: established_session` links may carry fragmented traffic; reassembly on `untrusted` / `session_arming` links exposes the per-peer quota space to source-IP spoofing. \
         Repair: change link '{link_name}' to `trust_class: established_session` (only if the link is in fact post-handshake), or remove the reassembly-pool binding."
    )]
    ReassemblyUntrustedLinkBinding {
        pool_name: String,
        trust_class: String,
        machine: String,
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`reassembly/trust-class-missing-on-fragmenting-link`) —
    /// reassembly-variant pool bound to a link whose `domain_attrs`
    /// block is absent entirely. Build cannot
    /// decide whether the binding is safe.
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' is bound to link '{link_name}' on machine '{machine}', but the link does not declare `domain_attrs.trust_class`. \
         SCE Protocol-Synthesis RFC §synth-5-M — build cannot decide whether the binding is safe without a declared trust class. \
         Repair: declare `domain_attrs: {{ trust_class: established_session }}` on link '{link_name}' (data-plane links), or remove the reassembly-pool binding (control-plane links)."
    )]
    ReassemblyTrustClassMissingOnFragmentingLink {
        pool_name: String,
        machine: String,
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M
    /// (`reassembly/stage-copy-wcet-exceeds-slot-budget`) — the
    /// implicit memcpy in the stage-copy path alone blows the
    /// cooperative slot. Formula verbatim: `expected_p99_bytes ×
    /// memcpy_cycles_per_byte / clock_freq_mhz > worker_slot_budget_us`.
    /// Silent-skip when any of the four platform/scheduler inputs
    /// absent (deploy-aware silent-skip precedent).
    #[error(
        "link '{link_name}' on machine '{machine}': stage-copy WCET ({stage_copy_wcet_us} µs) exceeds `scheduler.worker_slot_budget_us: {worker_slot_budget_us}`. \
         SCE Protocol-Synthesis RFC §synth-5-M — `expected_p99_bytes ({expected_p99_bytes}) × memcpy_cycles_per_byte ({memcpy_cycles_per_byte}) / clock_freq_mhz ({clock_freq_mhz}) > worker_slot_budget_us`. \
         The stage copy alone starves Keepalive and parallel-region timers (ARCHITECTURE §9.3 + §3.4). \
         Repair: raise `worker_slot_budget_us` (and re-validate every algorithm), lower `expected_p99_bytes` so stage copy is never invoked at that size, or raise the bound pool's `<sce:slot-size>` to absorb p99 without invoking stage copy."
    )]
    ReassemblyStageCopyWcetExceedsSlotBudget {
        machine: String,
        link_name: String,
        expected_p99_bytes: u32,
        memcpy_cycles_per_byte: f32,
        clock_freq_mhz: u32,
        worker_slot_budget_us: u32,
        stage_copy_wcet_us: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-M verbatim
    /// (`reassembly/peer-id-not-zid-on-established-session`) — internal
    /// codegen invariant: per-peer quota check on an
    /// `established_session` link must use ZID (handshake-derived) as
    /// the peer key, not the wire source address. Codegen guard
    /// against template regression that would silently fall back to
    /// spoofable wire ID.
    ///
    /// Wired as a post-render substring check inside
    /// `render_buffer_pool_rust` / `render_buffer_pool_c` when the
    /// resolved variant is [`crate::forge::model::BufferPoolVariant::Reassembly`]: the
    /// emitted output must contain the 16-byte ZID peer-id signature.
    /// In normal use the template always emits the ZID shape (the
    /// reassembly variant only resolves for `established_session`
    /// bindings — the cross-doc validator
    /// `reassembly/untrusted-link-binding` rejects any other
    /// trust class). The diagnostic exists to catch a future
    /// template edit that drops the ZID type or substitutes a
    /// wire-source typedef — mirrors the
    /// `BufferPoolInterPoolPaddingNotEmitted` self-check shape per
    /// generator.rs:10225.
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' ({language} backend): emitted per-slot peer-id is not the 16-byte ZID signature required for `trust_class: established_session` bindings. \
         SCE Protocol-Synthesis RFC §synth-5-M — codegen invariant violation: per-peer quota check must use the handshake-derived ZID as the peer key, not the wire source address (defends against UDP source-IP spoofing on `established_session` links). \
         In well-formed templates the reassembly variant always emits the 16-byte ZID typedef (the cross-doc validator `reassembly/untrusted-link-binding` gates non-`established_session` bindings upstream), so this diagnostic fires only on template regression; report at https://github.com/newmassrael/scxml-core-engine/issues"
    )]
    ReassemblyPeerIdNotZidOnEstablishedSession { pool_name: String, language: String },

    /// SCE Protocol-Synthesis RFC §synth-5-C verbatim
    /// (`link/listener-link-not-paired-with-established-sibling`) —
    /// codegen self-check that every `session_arming` listener
    /// instance has emitted its `established_session` sibling per the
    /// "Listener-link sibling emission" contract above (RFC §synth-5-C).
    /// Hard error. Template regression guard,
    /// unreachable in well-formed codegen; it exists to ensure the
    /// listener emission template cannot silently regress to single-
    /// instance shape (which would re-introduce the unstable
    /// per-peer dispatch identity contradiction).
    ///
    /// Wired as a post-render substring check inside
    /// `super::generator::render_link_rust` +
    /// `super::generator::render_link_c` when
    /// [`crate::compile_options::ForgeCompileOptions::listener_links`] contains the
    /// rendered link's name: the emitted output must carry the
    /// durable Sibling type-name suffix (`EstablishedSession` for
    /// Rust, `_established_session_t` for C11). In normal use the
    /// template always emits both halves under the orchestrator
    /// flag; the diagnostic exists to catch a future template edit
    /// that drops the Sibling block — mirrors the
    /// `BufferPoolInterPoolPaddingNotEmitted` /
    /// `ReassemblyPeerIdNotZidOnEstablishedSession` self-check shape
    /// per generator.rs:10225.
    #[error(
        "link '{link_name}' ({language} backend): listener-link sibling emission missing the `established_session` half. \
         SCE Protocol-Synthesis RFC §synth-5-C — codegen invariant violation: every `session_arming` listener must emit its paired `established_session` sibling so per-peer dispatch retains a stable codegen-time identity (re-introduces OQ-W22 if dropped). \
         In well-formed templates the diagnostic never fires (the per-language link template emits both halves unconditionally when `listener_links` contains this name); report at https://github.com/newmassrael/scxml-core-engine/issues"
    )]
    LinkListenerLinkNotPairedWithEstablishedSibling { link_name: String, language: String },

    /// SCE Protocol-Synthesis RFC §synth-5-M verbatim
    /// (`reassembly/binding-on-unpaired-listener`) — a reassembly-
    /// pool binding has resolved to a `session_arming` link instance
    /// whose paired `established_session` sibling does not exist.
    /// Hard error. In well-formed codegen this is unreachable (the
    /// listener-link sibling emission contract in §synth-5-C guarantees
    /// pairing); the diagnostic guards SCXML that explicitly targets
    /// the `session_arming` half (bypassing the auto-resolution) and
    /// any future schema evolution that introduces non-listener
    /// `session_arming` instances. Distinct from
    /// `reassembly/untrusted-link-binding` (which now fires
    /// only on Untrusted bindings) and from
    /// `link/listener-link-not-paired-with-established-sibling`
    /// (which is the §synth-5-C link-side codegen self-check).
    ///
    /// Wired inside
    /// `mesh::deploy::validate_reassembly_cross_doc`:
    /// when the bound link's trust_class is
    /// `session_arming` AND the orchestrator-resolved listener-link
    /// set does NOT contain the link name (i.e. the deploy link has
    /// no `role: listener` AND/OR the machine's source SCXML has no
    /// `<sce:session-role kind="accept-side"/>` declaration — the
    /// implicit `Accepting.*` pattern walker has been deleted in
    /// favor of the explicit role pair), the validator fires this
    /// code in place of the historic
    /// `reassembly/untrusted-link-binding` for the session-arming
    /// subcase. NeutralOrDeterministic — two valid repair paths:
    /// declare the explicit listener-pair role on both sides
    /// (making the link a real listener so the sibling auto-
    /// synthesizes), or remove the reassembly-pool binding.
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' is bound to link '{link_name}' on machine '{machine}'; the link declares `trust_class: session_arming` but its machine source SCXML did not pair with a listener-role declaration (deploy `role: listener` + SCXML `<sce:session-role kind=\"accept-side\"/>`), so codegen cannot synthesize the paired `established_session` sibling. \
         SCE Protocol-Synthesis RFC §synth-5-M — only listeners (the explicit deploy/SCXML role pair) auto-rebind a `session_arming` reassembly binding to the `established_session` sibling; without that pairing the binding has no valid landing site. \
         Repair: declare `role: listener` on the deploy link AND add `<sce:session-role kind=\"accept-side\"/>` to machine '{machine}'s source SCXML (making link '{link_name}' a real listener so the sibling auto-synthesizes), or remove the reassembly-pool binding from link '{link_name}'."
    )]
    ReassemblyBindingOnUnpairedListener {
        pool_name: String,
        machine: String,
        link_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-N verbatim
    /// (`link/inbound-event-queue-unsized`) — cross-doc
    /// orchestrator-level check. A `<sce:link>` declares
    /// `<sce:inbound event="X"/>` rows but no FSM event-queue
    /// capacity reaches the machine that imports the link. Two
    /// acceptable sources: SCXML per-instance
    /// `<scxml sce:capacity="N">` (preferred) or deploy
    /// `machines.<m>.scheduler.default_event_queue_capacity`
    /// (fallback). Both absent ⇒ no compile-time bound on the
    /// downstream queue depth.
    ///
    /// Wired inside
    /// `compile_scxml_with_imports` pass-2 after the
    /// reassembly + listener-pair validators (matching the
    /// orchestrator-level cross-doc
    /// precedent). Silent-skip when the link has no inbound events
    /// declared or when no SCXML imports the link.
    /// NeutralOrDeterministic — two-axis repair (per-instance vs
    /// per-machine size source).
    #[error(
        "link '{link_name}' on machine '{machine}': declares {inbound_event_count} inbound event(s) but no downstream FSM event-queue capacity is bound. \
         SCE Protocol-Synthesis RFC §synth-5-N — link declared but downstream FSM inbox depth unset. \
         Repair: add `<scxml sce:capacity=\"N\">` to machine '{machine}'s source SCXML (per-instance), or add `scheduler.default_event_queue_capacity: N` under `machines.{machine}` (per-machine fallback)."
    )]
    LinkInboundEventQueueUnsized {
        machine: String,
        link_name: String,
        inbound_event_count: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`pool/stage-copy-policy-error`). `pool_defaults.stage_copy_policy:
    /// error` (or `forbid`) AND the §synth-5-M / ARCHITECTURE §9.3
    /// stage-copy-rate gate fires; the warning is promoted to hard
    /// error. Deploy-aware consumer of
    /// `MachineConfig::resolved_stage_copy_policy`.
    #[error(
        "link '{link_name}' on machine '{machine}': `expected_p99_bytes: {expected_p99_bytes}` vs RX pool '{pool_name}' `<sce:slot-size>{slot_size}</sce:slot-size>` triggers stage-copy rate {rate_percent}% (> 25% threshold), promoted to hard error under `pool_defaults.stage_copy_policy: {policy}`. \
         SCE Protocol-Synthesis RFC §synth-5-K — author resolution: raise `<sce:slot-size>` on pool '{pool_name}', lower `expected_p99_bytes`, or add `<sce:accept-stage-copy-rate>` on link '{link_name}' (last option unavailable under `forbid`)."
    )]
    PoolStageCopyPolicyError {
        pool_name: String,
        slot_size: u32,
        expected_p99_bytes: u32,
        rate_percent: u32,
        machine: String,
        link_name: String,
        policy: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`pool/stage-copy-accept-rejected-under-forbid`).
    /// `pool_defaults.stage_copy_policy: forbid` AND the link source
    /// carries `<sce:accept-stage-copy-rate>`. The opt-out itself is
    /// rejected outright regardless of whether the rate threshold is
    /// exceeded (spec contract is the element's mere presence under
    /// `forbid` is the violation).
    #[error(
        "link '{link_name}' on machine '{machine}': `<sce:accept-stage-copy-rate>` declared but `pool_defaults.stage_copy_policy: forbid` rejects the opt-out outright. \
         SCE Protocol-Synthesis RFC §synth-5-K — only structural fixes (raise `<sce:slot-size>` or lower `expected_p99_bytes`) are accepted under `forbid`. \
         Repair: remove `<sce:accept-stage-copy-rate>` from link '{link_name}', or change `pool_defaults.stage_copy_policy` to `error` (which permits the opt-out)."
    )]
    PoolStageCopyAcceptRejectedUnderForbid { machine: String, link_name: String },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/element-type-not-a-kind`) — `<sce:element-type>NAME`
    /// body text does not resolve in the build's forge-doc registry to
    /// a codec-kind struct (§synth-5-B) or procedure-kind state record. The
    /// parser stores the body text as an opaque `String`; the
    /// cross-doc pass consumes the
    /// orchestrator-assembled element-type candidate map
    /// (`HashMap<String, ForgeDocument>` populated only for codec +
    /// procedure docs during pass-1 of
    /// `compile_scxml_with_imports`) and either fires this
    /// code (name absent from the map OR present but with an
    /// incompatible kind — both surface as the same code per the
    /// `*RefUnknown` + `*WrongKind` precedent that splits axes only
    /// when repair surfaces differ; here both axes share the closed
    /// candidate set so the single code suffices) or returns Ok.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the sorted
    /// union of registered codec + procedure doc names. Precedent:
    /// [`Self::WorkerOutboxRefUnknown`] uses the same sorted-closed-set
    /// shape.
    #[error(
        "bounded-collection '{collection_name}': <sce:element-type>{element_type}</sce:element-type> does not name a codec-kind struct or procedure-kind state record in this build. \
         SCE Protocol-Synthesis RFC §synth-5-L — element types must reference another forge kind by name (codec for byte-encoded structs, procedure for stateful records). \
         Declare the element type as a separate `.scxml` document (codec: `<scxml sce:kind=\"codec\" name=\"{element_type}\">`; procedure: `<scxml sce:kind=\"procedure\" name=\"{element_type}\">`), or replace the body text with one of the registered candidates: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    CollectionElementTypeNotAKind {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
        /// `<sce:element-type>` body text as authored. Surfaced in the
        /// message + `actual` so the diagnostic names the failing
        /// reference verbatim.
        element_type: String,
        /// Sorted closed candidate set — every registered codec +
        /// procedure doc name. Wire payload's `Fix::ReplaceOneOf`
        /// consumes this verbatim.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/index-by-field-missing`) — `<sce:index-by field="X"/>`
    /// names a field that does not exist on the resolved element-type
    /// struct. Fires only when [`Self::CollectionElementTypeNotAKind`]
    /// would not also fire (suffix-then-owner pattern: element-type
    /// resolution succeeds first, then field enumeration runs against
    /// the resolved kind's field set).
    ///
    /// The fields are the element document's
    /// [`crate::forge::model::ForgeDocument::record_fields`] — a codec's
    /// `fields`, a procedure's `inputs` and `internals`.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the sorted
    /// list of field names from the resolved element-type kind.
    #[error(
        "bounded-collection '{collection_name}': <sce:index-by field=\"{field}\"/> names a field that does not exist on element-type '{element_type}' ({element_kind} kind). \
         SCE Protocol-Synthesis RFC §synth-5-L — the `index-by` field enables `find_by_index(IndexKey)` and must name an actual struct field of the element type. \
         Replace `field=\"{field}\"` with one of the {element_type}'s declared fields: {}.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    CollectionIndexByFieldMissing {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
        /// `<sce:index-by field>` value as authored.
        field: String,
        /// Element-type name (already verified to resolve in the
        /// forge-doc registry to a codec or procedure kind — this
        /// code runs after element-type-not-a-kind passes).
        element_type: String,
        /// Slash-path label for the resolved element-type kind
        /// (`codec` or `procedure`). Surfaced in the message so the
        /// author sees which field surface applies.
        element_kind: String,
        /// Sorted closed candidate set — every declared field of the
        /// resolved element-type kind.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/ordering-sorted-index-not-orderable`) — a collection under
    /// `<sce:ordering>sorted-by(index-by)</sce:ordering>` is indexed by a
    /// field whose type the backends do not order alike: a float (whose NaN
    /// is ordered by none), a boolean, a text or a byte string. A sorted
    /// collection is walked in ascending order of its index field
    /// (docs/adr/0154, item 7 of its amendment), and only an integer and an
    /// enumeration's value are ordered the same way on every backend. Fires
    /// only when [`Self::CollectionIndexByFieldMissing`] does not.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the sorted
    /// names of the element's integer and enumeration fields.
    #[error(
        "bounded-collection '{collection_name}': <sce:ordering>sorted-by(index-by)</sce:ordering> sorts by <sce:index-by field=\"{field}\"/>, a field of type `{field_type}` on element-type '{element_type}', which the backends do not order alike. \
         SCE Protocol-Synthesis RFC §synth-5-L — a sorted collection is walked in ascending order of its index field, so the field is an integer or an enumeration. \
         Replace `field=\"{field}\"` with one of the {element_type}'s integer or enumeration fields: {}, or declare <sce:ordering>insertion</sce:ordering>.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    CollectionOrderingSortedIndexNotOrderable {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
        /// `<sce:index-by field>` value as authored.
        field: String,
        /// The field's type as an `sce:type` attribute spells it.
        field_type: String,
        /// Element-type name, already resolved to a codec or procedure.
        element_type: String,
        /// Sorted closed candidate set — every integer or enumeration
        /// field of the resolved element-type kind.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/multi-writer-without-atomics`) —
    /// `<sce:concurrency>multi-writer</sce:concurrency>` declared on a
    /// bounded-collection without any §synth-5-I atomic intrinsic having been
    /// imported via `<sce:extern>` anywhere in the build. The spec
    /// fixes multi-writer to "acquire/release atomics on head/tail",
    /// so the build's `<sce:extern>` trust-surface must acknowledge
    /// atomic intrinsics for codegen to legitimately emit them.
    ///
    /// The check is build-wide cross-doc: pass-1 of
    /// `compile_scxml_with_imports` aggregates every parsed
    /// forge doc's `externs` into a single slice; the
    /// validator scans for any entry whose registry-resolved purpose
    /// starts with `"atomic-"` (the §synth-5-I baseline registry
    /// tags atomic-load / atomic-store / atomic-cas-* / atomic-fetch-*
    /// uniformly via the [`crate::forge::intrinsic_registry::Symbol::purpose`]
    /// field). At least one such declaration anywhere in the build
    /// allows multi-writer; zero declarations fires this code.
    ///
    /// No closed candidate set — the §synth-5-I baseline registry's atomic
    /// family is too large (≥101 spans load/store/cas/fetch ×
    /// 5 widths × multiple orderings) for a useful
    /// `Fix::ReplaceOneOf`; author judgment chooses the right ordering +
    /// width. NeutralOrDeterministic non_overlap_class with
    /// `fix: None`.
    #[error(
        "bounded-collection '{collection_name}': <sce:concurrency>multi-writer</sce:concurrency> requires at least one §5.I atomic intrinsic to be declared via <sce:extern> somewhere in this build. \
         SCE Protocol-Synthesis RFC §synth-5-L — multi-writer codegen lowers to acquire/release atomics on head/tail; the build's <sce:extern> trust-surface must acknowledge atomic intrinsics for codegen to emit them. \
         Repair: either declare an atomic intrinsic via <sce:extern> (e.g. `<sce:extern name=\"sce_atomic_load_acquire_u32\" sig=\"(*const u32) -> u32\" abi=\"c\"/>` in any forge doc in this build), or change `<sce:concurrency>` to `single-writer`."
    )]
    CollectionMultiWriterWithoutAtomics {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-L
    /// (`collection/capacity-unresolved`) — `<sce:capacity source="deploy"
    /// key="machines.<machine>.limits.<limit>"/>` names a deploy-key
    /// whose `<limit>` segment is not declared under
    /// `machines.<machine>.limits:` in deploy.yaml. The codegen must
    /// lower the capacity into a per-language compile-time constant
    /// (§synth-5-L), so an unresolved key blocks emit.
    ///
    /// Fires only on the `compile_forge_with_deploy` path
    /// (deploy + target_machine both Some) per the deploy-aware silent-
    /// skip precedent: single-file compile paths cannot resolve
    /// deploy-key capacities because they don't know which machine
    /// will host the BC doc. Silent-skips also when the key's
    /// machine segment does not equal `target_machine` — the BC doc
    /// was designed for a different machine; deploy.yaml resolution
    /// runs only on the host machine's compile.
    ///
    /// Closed candidate list rides `Fix::ReplaceOneOf` with the
    /// sorted set of limit names declared under
    /// `machines.<machine>.limits:` (matches the
    /// `BufferPoolSectionConflict` precedent for sorted-declared-name
    /// candidate sets). FixCarriesCandidates non_overlap_class.
    #[error(
        "bounded-collection '{collection_name}': <sce:capacity source=\"deploy\" key=\"{key}\"/> references limit '{limit}' on machine '{machine}', but deploy.yaml does not declare `machines.{machine}.limits.{limit}`. \
         SCE Protocol-Synthesis RFC §synth-5-L — `<sce:capacity source=\"deploy\">` resolves at codegen time to a per-language compile-time constant from `machines.<machine>.limits.<limit>:`; an unresolved limit blocks emission. \
         Repair: declare `{limit}: <count>` under `machines.{machine}.limits:` in deploy.yaml (declared limits today: {}), or switch the BC's `<sce:capacity>` to `const=\"N\"`.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    CollectionCapacityUnresolved {
        /// Bounded-collection name from `<scxml sce:kind="bounded-collection" name="...">`.
        collection_name: String,
        /// `<sce:capacity key>` value as authored (full dotted path,
        /// e.g. `machines.mcu_node.limits.local_subscriptions`).
        key: String,
        /// Target machine name (extracted from the key's middle
        /// segment; matches `compile_forge_with_deploy`'s
        /// `target_machine` param when the validator fires).
        machine: String,
        /// Limit name (final dotted segment) the author asked for.
        limit: String,
        /// Sorted closed candidate set — every declared limit name
        /// under `machines.<machine>.limits:`. Wire payload's
        /// `Fix::ReplaceOneOf` consumes this verbatim.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — IR provenance pre-emit
    /// guard. Fires when a node eligible for SCE-MAP marker emission
    /// reaches the codegen pre-emit walker with `source_location:
    /// None`. Codegen-internal invariant: authors never see this
    /// signal in practice; the fix lives in the parser site that
    /// produced the IR node. `node_kind` names the IR type
    /// (`<scxml>`, `<state>`, `<transition>`, `<action>`); `node_id`
    /// names the document-order identifier where available (state
    /// id, transition event+target, or auto-id) so the parser site
    /// is locatable from the wire payload alone.
    #[error(
        "{node_kind} '{node_id}': source_location not populated — \
         sourcemap pre-emit guard (parser site missed)"
    )]
    TraceabilityScxmlLineRangeMissing {
        node_kind: &'static str,
        node_id: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — symbol-mangling collision.
    /// Fires when the cross-IR symbol-table walker (`forge::
    /// symbol_mangling::build_symbol_table`) finds two distinct IR
    /// nodes whose `(machine, state_path, artifact)` triple mangles
    /// to the same identifier. The common trigger is XInclude or
    /// `sce:template` composition that imports a state fragment whose
    /// id collides with a top-level state on the importer; the dual-
    /// location payload pins both sites so the author can resolve the
    /// clash by renaming one.
    ///
    /// `mangled` carries the colliding mangled id verbatim; `first_*` +
    /// `second_*` describe the two offending sites by file:line. The
    /// diagnostic carries no closed candidate set — the repair (rename
    /// one of the two states) is author-domain — so it rides
    /// `FixCarriesCandidates` with the empty-but-present second-site
    /// pinned (one alternative, naming the second-site path).
    #[error(
        "symbol collision: '{mangled}' maps to two IR nodes — \
         {first_file}:{first_line} and {second_file}:{second_line}. \
         Repair: rename one of the colliding ids so the mangled symbols \
         differ"
    )]
    TraceabilityStateIdCollision {
        mangled: String,
        first_file: String,
        first_line: u32,
        second_file: String,
        second_line: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — mangled symbol exceeds the
    /// C99 §5.2.4.1 external-identifier length limit (31 chars).
    /// Default rendering is warn; `platform.strict_c99_identifiers:
    /// true` in deploy.yaml escalates to hard-error. `mangled` is the
    /// offending identifier verbatim so the author can see exactly
    /// what was emitted; `over_by` carries the excess char count.
    #[error(
        "mangled symbol '{mangled}' exceeds C99 external identifier \
         limit by {over_by} char(s) (got {actual_len}, max 31). \
         Repair: shorten one of the contributing names (machine id, \
         state id, or artifact suffix) or enable \
         `platform.strict_c99_identifiers: false` in deploy.yaml to \
         suppress this warning"
    )]
    TraceabilitySymbolNameExceedsCIdentifierLimit {
        mangled: String,
        actual_len: u32,
        over_by: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — sourcemap `source_hash`
    /// drift against the §synth-6.2.6 header `source-hash`. Codegen-
    /// invariant: every emitted `sce_sourcemap.json`'s
    /// `source_hash` field MUST be byte-equal to the
    /// `source-hash` value in the per-file §synth-6.2.6 drift header.
    /// Mismatch indicates the sourcemap was written from a stale
    /// snapshot or a manual edit; `sce-codegen addr2sce` rejects
    /// the sourcemap until the values match. No author repair —
    /// regenerate via `sce-codegen generate`.
    #[error(
        "sourcemap source_hash drift: sourcemap recorded '{sourcemap_hash}' \
         but §6.2.6 header recorded '{header_hash}' on {file}. \
         Repair: regenerate via `sce-codegen generate` to rebuild both \
         sides from the same inputs"
    )]
    TraceabilitySourcemapSourceHashMismatch {
        file: String,
        sourcemap_hash: String,
        header_hash: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — Rust SCE-MAP marker
    /// preservation guard. Fires from `sce-codegen
    /// addr2sce` when a rustdoc JSON dump for the generated crate
    /// contains no `#[doc = "SCE-MAP: ..."]` attribute on a function
    /// whose sourcemap entry says one should exist. The empirical
    /// preservation test catches both `--release` strip mishaps and
    /// future rustdoc behaviour changes. Author repair is to fall
    /// back to the `// SCE-MAP:` line-comment form via the dual-emit
    /// path (the default emission shape); this diagnostic
    /// signals the fallback is needed.
    #[error(
        "SCE-MAP `#[doc]` marker stripped from '{function}' in \
         {crate_name} ({profile}); falling back to `// SCE-MAP:` \
         line comments. Repair: re-emit with the dual-marker form \
         (the default dual-marker form) or upstream the rustdoc fix"
    )]
    TraceabilitySceMapAttributeStripped {
        crate_name: String,
        function: String,
        profile: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-O — codegen-internal
    /// traceability invariant: every SCE-emitted file (one carrying a
    /// `// SCE-GENERATED` drift header per §synth-6.2.6) MUST contain at
    /// least one `SCE-MAP:` marker line. The two artefacts ship
    /// together — the templates that populate the markers are the
    /// same ones the sourcemap JSON fingerprints —
    /// so a drift-headered file with no marker indicates a template
    /// edit dropped the marker macro call without anyone noticing.
    /// ARCHITECTURE.md "Traceability Ownership Boundary" pins the
    /// scope: only files SCE emits directly are subject to this
    /// invariant; external meta-generator output (protoc, bindgen,
    /// cbindgen, capnproto, hand-authored sources) carries no drift
    /// header and is silently out-of-scope.
    ///
    /// Author repair is empty: this is an SCE codegen-pipeline bug,
    /// not a document bug. The fix is upstream in
    /// `tools/codegen/templates/_macros/sce_map_marker.jinja2`'s
    /// callers — re-add the missing `SCE-MAP:` marker emission and
    /// the invariant repairs.
    #[error(
        "emitted file '{file}' carries a §6.2.6 drift header but no \
         `SCE-MAP:` marker line. Per ARCHITECTURE.md \"Traceability \
         Ownership Boundary\", every SCE-emitted file must carry at \
         least one marker. Repair: a template under \
         `tools/codegen/templates/` is missing its \
         `sce_map_marker` macro call — report upstream"
    )]
    TraceabilityMetaGeneratedSourceLineMarkerMissing { file: String },

    /// A `<sce:driver href="..."/>`
    /// reference cannot be resolved against `deploy.yaml`'s
    /// `platform.driver_root` (or the SCXML file's parent directory
    /// as fallback). The referenced header is the author's contract
    /// with the C11 backend: `*_sm.c` `#include`s the resolved path,
    /// so absence breaks cross-TU symbol resolution before any C
    /// compiler can speak up. The diagnostic fires at compile-model
    /// time, before codegen.
    ///
    /// Repair is author-domain — fix the `href` value, add the
    /// missing file, or set `platform.driver_root` so the relative
    /// path resolves. No closed candidate set; NeutralOrDeterministic.
    #[error(
        "driver header reference '{href}' could not be resolved \
         (searched under '{resolved_dir}'). Repair: correct the \
         `<sce:driver href=\"...\"/>` value, add the missing header, \
         or set `platform.driver_root` in deploy.yaml so the relative \
         path resolves."
    )]
    McuDriverHeaderNotFound {
        /// Author-written `href` value, verbatim from the SCXML.
        href: String,
        /// Directory the resolver searched (resolved root or SCXML
        /// file's parent).
        resolved_dir: String,
    },

    /// Listener session-role declarations — a `<sce:session-role kind="..."/>`
    /// element on the SCXML root nominates a kind value outside the
    /// v1 closed set ([`crate::model::SessionRoleKind::all_wire_names`]).
    /// Fires at parse time so the author surfaces the typo before any
    /// downstream cross-doc validator runs.
    ///
    /// Repair surface: pick a kind value from the embedded vocabulary
    /// list. The `Fix::ReplaceOneOf` payload carries the v1 set, so
    /// CLI / IDE consumers can surface a closed-set picker without
    /// scraping the message body. Future kind variants extend the
    /// vocabulary in lockstep with their codegen-side semantics.
    #[error(
        "<sce:session-role kind=\"{kind}\"/>: unknown session-role kind. \
         v1 vocabulary: {allowed:?}. Repair: change `kind` to one of the \
         listed values or remove the element if no session-FSM role applies."
    )]
    ScxmlUnknownSessionRoleKind {
        /// Author-written `kind` attribute value, verbatim from the SCXML.
        kind: String,
        /// Closed-set vocabulary list — copy of
        /// [`crate::model::SessionRoleKind::all_wire_names`] as
        /// `Vec<String>` so the variant lives in a non-`'static` arm.
        /// Powers the `Fix::ReplaceOneOf` candidate list.
        allowed: Vec<String>,
    },

    /// Listener session-role declarations — the same session-role kind appears
    /// in two distinct `<sce:session-role kind="..."/>` declarations on
    /// one SCXML document root. Set semantics: multiple
    /// distinct kinds are permitted, but duplicates of one kind are
    /// not — the author intent is undefined and silently keeping only
    /// one would obscure the authoring mistake.
    ///
    /// Repair: delete the duplicate declaration. The element has no
    /// payload beyond `kind`, so two declarations with the same kind
    /// carry no extra information.
    #[error(
        "<sce:session-role kind=\"{kind}\"/>: declared more than once on this SCXML \
         document. Each session-role kind may appear at most once per document. \
         Repair: delete the duplicate `<sce:session-role kind=\"{kind}\"/>` element."
    )]
    ScxmlDuplicateSessionRoleDeclaration {
        /// Kind that was declared twice. Stable wire-form string from
        /// [`crate::model::SessionRoleKind::as_str`] so the diagnostic
        /// echo matches the original SCXML attribute value verbatim.
        kind: String,
    },

    /// Listener-role partial-claim (typed per direction) —
    /// a deploy.yaml link declares `role: listener`
    /// but its machine's source SCXML carries no
    /// `<sce:session-role kind="accept-side"/>` declaration. The
    /// implicit-claim hazard that the historic `Accepting.*` substate
    /// pattern walker silently degraded on — now typed.
    ///
    /// Repair: add `<sce:session-role kind="accept-side"/>` to the
    /// machine's source SCXML if it implements the canonical session-
    /// FSM accept-side state machine, OR remove `role: listener` from
    /// the deploy link config if the link is not a listener half.
    /// `NeutralOrDeterministic` non_overlap class (2-axis repair).
    #[error(
        "deploy machine '{machine}' link '{link_name}': declares `role: listener` but \
         its source SCXML carries no `<sce:session-role kind=\"accept-side\"/>` top-level \
         declaration. Repair: add `<sce:session-role kind=\"accept-side\"/>` to the SCXML \
         root if it implements the session-FSM accept-side, OR remove `role: listener` \
         from the deploy link if the link is not a listener half."
    )]
    LinkDeployRoleListenerWithoutScxmlAcceptSideRole {
        /// Deploy `machines.<n>` that declared the listener role.
        machine: String,
        /// `<sce:link name="X">` body name. Same shape as the
        /// `reassembly/binding-on-unpaired-listener` `key_fragments`
        /// quoting (item C10 listener-pair precedent) so external consumers can join
        /// diagnostic streams on `(machine, link_name)`.
        link_name: String,
    },

    /// Listener-role partial-claim (typed per direction) —
    /// an SCXML doc declares
    /// `<sce:session-role kind="accept-side"/>` but no deploy.yaml
    /// link on the machine that sources this SCXML has
    /// `role: listener`. The mirror direction of the
    /// `LinkDeployRoleListenerWithoutScxmlAcceptSideRole` partial-
    /// claim.
    ///
    /// Repair: declare `role: listener` on the deploy link that hosts
    /// the accept-side handshake, OR remove the
    /// `<sce:session-role kind="accept-side"/>` element if the SCXML
    /// is not actually serving as the accept-side FSM.
    /// `NeutralOrDeterministic` (2-axis repair).
    #[error(
        "SCXML machine '{machine}' (source `{scxml_source}`): declares \
         `<sce:session-role kind=\"accept-side\"/>` but no deploy link on this machine \
         has `role: listener`. Repair: add `role: listener` to the deploy link that \
         hosts the accept-side handshake, OR remove the `<sce:session-role>` element \
         from the SCXML if it does not serve as the accept-side FSM."
    )]
    ScxmlAcceptSideRoleWithoutListenerLink {
        /// Deploy `machines.<n>` whose source SCXML carries the
        /// accept-side role declaration.
        machine: String,
        /// Source SCXML basename (deploy `machine.source` value).
        /// Surfaces in `key_fragments` so consumers can navigate to
        /// the offending SCXML file without parsing the message body.
        /// Named `scxml_source` (not `source`) to avoid thiserror's
        /// `#[source]` magic — a plain `source: String` is interpreted
        /// as a wrapped error source.
        scxml_source: String,
    },

    /// Listener-role × trust-class matrix — a deploy.yaml link
    /// declares `role: listener` but `trust_class != session_arming`.
    /// The combination is structurally invalid because the only trust
    /// tier where pre-handshake listener semantics apply is
    /// `session_arming` (see the `mesh/deploy.rs::TrustClass`
    /// doc). The new explicit `role`
    /// field decouples the listener-role declaration from the trust
    /// tier by design — so an explicit
    /// `role: listener` + `trust_class: untrusted` combination must
    /// be rejected eagerly rather than silently dropped.
    ///
    /// Repair: flip `trust_class` to `session_arming` if the link
    /// genuinely carries pre-handshake traffic, OR remove
    /// `role: listener` if the link is on a different trust tier.
    /// `NeutralOrDeterministic` (2-axis repair).
    #[error(
        "deploy machine '{machine}' link '{link_name}': declares `role: listener` but \
         `trust_class: {trust_class}` (not `session_arming`). The listener-role \
         declaration applies only to pre-handshake traffic, which lives on the \
         `session_arming` trust tier. Repair: change `trust_class` to `session_arming`, \
         OR remove `role: listener`."
    )]
    LinkRoleListenerWithNonSessionArmingTrustClass {
        /// Deploy `machines.<n>`.
        machine: String,
        /// `<sce:link name="X">` body name.
        link_name: String,
        /// Trust-class wire form from
        /// `mesh::deploy::TrustClass::as_str` — stable across
        /// Rust edition / `Debug`-impl changes.
        trust_class: String,
    },

    /// Migration-helper diagnostic
    /// — an SCXML document carries any `Accepting` or `Accepting.*`
    /// state-id but no `<sce:session-role kind="accept-side"/>` top-
    /// level declaration. The canonical session-FSM state naming
    /// (`docs/session-fsm.md` §2.6) is reserved for the accept-side
    /// session FSM; using it without claiming the role is either a
    /// migration mistake (legacy SCXML not yet declaring
    /// the role) or a naming collision (an unrelated terms-acceptance
    /// flow happening to share the stem).
    ///
    /// Repair: add `<sce:session-role kind="accept-side"/>` to the
    /// SCXML root if the document genuinely implements the session-
    /// FSM accept-side, OR rename the offending state ids so they do
    /// not collide with the reserved `Accepting.*` prefix.
    /// `NeutralOrDeterministic` (2-axis repair).
    ///
    /// Invariant: the migrated test corpus is
    /// expected to be free of fixtures triggering this diagnostic.
    /// Production SCXML adopting SCE must follow the same discipline.
    #[error(
        "SCXML doc carries state ids matching the reserved `Accepting.*` prefix \
         ({offending_ids:?}) but no top-level \
         `<sce:session-role kind=\"accept-side\"/>` declaration. The canonical \
         session-FSM accept-side state names are reserved for documents that \
         claim the accept-side role. Repair: add \
         `<sce:session-role kind=\"accept-side\"/>` to the SCXML root if the doc \
         implements the session-FSM accept-side, OR rename the offending state \
         ids to avoid the `Accepting.*` reservation."
    )]
    ScxmlAcceptSideStatesWithoutRoleDeclaration {
        /// Sorted list of state ids that triggered the reserved-prefix
        /// check. Empty would not reach this variant, so the field is
        /// always non-empty at the diagnostic emit site. `Vec` not
        /// `BTreeSet` so insertion order is preserved for the
        /// diagnostic's `actual` payload — sorted-by-construction at
        /// the parser layer for determinism.
        offending_ids: Vec<String>,
    },

    /// Reassembly declared-consumption invariant (SCE Protocol-Synthesis RFC
    /// §synth-5-M):
    /// the build-time invariant
    /// `peer_table.capacity × per_peer_quota >= slot_count` is
    /// violated for a reassembly-variant buffer-pool bound to a
    /// session-arming link with a declared `peer_table`. Without the
    /// guarantee, a peer storm under attack can occupy more slots
    /// than the per-peer cap allows — the per-peer accounting silently
    /// degrades into shared-pool contention.
    ///
    /// Fields surface every input the invariant needs so authors
    /// repair on the appropriate axis: raise `peer_table.capacity`,
    /// raise `per_peer_quota`, or lower `slot_count`.
    /// `NeutralOrDeterministic` (3-axis repair).
    #[error(
        "reassembly-variant buffer-pool '{pool_name}' (slot_count={slot_count}) bound to \
         machine '{machine}' link '{link_name}' violates the per-peer-quota build invariant: \
         `peer_table.capacity ({peer_table_capacity}) × per_peer_quota ({per_peer_quota}) = \
         {product}` < `slot_count ({slot_count})`. RFC §synth-5-M — without this \
         bound a peer storm can occupy more slots than the per-peer cap permits, silently \
         degrading per-peer accounting into shared-pool contention. Repair: raise \
         `peer_table.capacity` on the link's `stateless_accept`, raise `per_peer_quota` on \
         the pool, or lower `slot_count` on the pool."
    )]
    ReassemblyPerPeerQuotaBuildInvariantViolated {
        pool_name: String,
        slot_count: u32,
        machine: String,
        link_name: String,
        peer_table_capacity: u32,
        per_peer_quota: u32,
        /// `peer_table.capacity × per_peer_quota` — surfaced verbatim
        /// so authors don't need to recompute from the other fields.
        /// `u64` to absorb the multiplication without overflow on the
        /// extreme corner (`u32::MAX × 1` is the realistic ceiling).
        product: u64,
    },

    /// `sce:req="ID1 ID2 ID2"` repeats the same requirement ID on a
    /// single node. The `sce:req` token is opaque, but
    /// duplicates would survive into req-coverage NDJSON as a phantom
    /// double-count and mask the actually-missing second annotation.
    /// Rejected so the author either drops the duplicate or splits
    /// the annotation across siblings deliberately.
    #[error("{element}: duplicate sce:req id '{id}'")]
    DuplicateRequirementId {
        /// Author-facing element label, e.g. `<state id="armed">`,
        /// `<transition>`, `<onentry>`.
        element: String,
        /// The repeated requirement id verbatim — opaque, no shape
        /// constraint enforced (SCE keeps `sce:req` tokens opaque by
        /// design).
        id: String,
    },

    /// `sce:provenance` names no source document — the attribute form
    /// carries a compact URI whose `doc_id` part is empty (`""`,
    /// `"@23"`, `"#4.4.2"`), or the element form omits `doc-id` /
    /// leaves it empty.
    ///
    /// Rejected rather than dropped because an anchor that resolves to
    /// no document is indistinguishable downstream from a node that
    /// was never annotated: the `(doc_id, rev)` set the requirement
    /// report publishes is what a consumer compares against the
    /// revisions actually in force, and a silently discarded entry
    /// shrinks that set without saying so.
    #[error("{element}: sce:provenance '{value}' names no source document")]
    MalformedProvenance {
        /// Author-facing element label, e.g. `<state id="armed">`.
        element: String,
        /// The offending text verbatim: the `sce:provenance` attribute
        /// value on the attribute form, the `doc-id` attribute value
        /// (empty when the attribute is absent) on the element form.
        value: String,
    },

    /// A `<sce:kind-basis>` that does not say why the document is its
    /// kind: misplaced, repeated, empty, or ruling out the very kind the
    /// document declares. See [`crate::forge::kind_basis`].
    #[error("<sce:kind-basis>: {fault}")]
    MalformedKindBasis {
        fault: crate::forge::kind_basis::Fault,
    },

    /// The same `doc_id` is anchored twice on one node, via any
    /// combination of the attribute and element forms.
    ///
    /// Same shape as [`ValidationError::DuplicateRequirementId`] and
    /// for the same reason: the per-node anchor list is a `Vec`, so two
    /// entries naming one document make the node's own answer to
    /// "which revision of this document governs it" ambiguous, and a
    /// consumer counting `(doc_id, rev)` pairs double-counts the
    /// document. The author either drops the duplicate or splits the
    /// annotation across the nodes it actually describes.
    #[error("{element}: duplicate sce:provenance doc id '{doc_id}'")]
    DuplicateProvenanceDocId {
        /// Author-facing element label, e.g. `<state id="armed">`.
        element: String,
        /// The repeated document id verbatim — opaque, no shape
        /// constraint enforced (SCE never reads the document).
        doc_id: String,
    },

    /// `sce:unresolved` placeholder found while `--strict-unresolved`
    /// is in effect. The marker is a
    /// deliberate "revisit later" signal; strict mode lifts it from
    /// silent metadata to a build-failing rejection so CI gates
    /// cannot merge unresolved IR. Default (non-strict) builds pass
    /// — the marker survives only in the model and the
    /// `sce-codegen unresolved` NDJSON report.
    #[error(
        "{element}: unresolved placeholder id='{id}'{}",
        if let Some(r) = reason.as_ref() {
            format!(" reason='{r}'")
        } else {
            String::new()
        }
    )]
    UnresolvedPlaceholder {
        /// Author-facing element label, e.g. `<state id="armed">`.
        element: String,
        /// Opaque marker id from `sce:unresolved="..."` or the
        /// `<sce:unresolved id="..."/>` element.
        id: String,
        /// Optional human-readable reason carried verbatim from
        /// `sce:unresolved-reason="..."` or the element's
        /// `reason="..."` attribute.
        reason: Option<String>,
    },

    /// An expression in an importing kind references `<alias>.<field>`
    /// where `<alias>` resolves to a known `<sce:import>` declaration
    /// but `<field>` is not a member exposed by the imported kind. The
    /// `candidates` list is the imported kind's full member surface
    /// (sorted, deduplicated) so the diagnostic carries a closed
    /// `Fix::ReplaceOneOf` for `did_you_mean`-style repair. Sibling of
    /// `<sce:on-sample link>` cross-resolution but on the field-binding
    /// axis: that one resolves doc names, this one resolves
    /// post-resolution member fields.
    ///
    /// Emitted by the statechart's event-schema check: a guard's
    /// `_event.data.<field>` against the event schema the triggering event
    /// carries. A forge expression's `<alias>.<member>` is judged by the
    /// expression layer instead, as [`ExprError::UnknownMember`] — it once
    /// was judged here too, but only in algorithms, where an import's alias
    /// is not a value at all.
    #[error(
        "{importing_kind} '{importing_name}': '{alias}.{field}' references an undeclared field on imported {imported_kind} '{imported_name}'{}",
        if candidates.is_empty() {
            String::new()
        } else {
            format!(" (declared fields: {})", candidates.join(", "))
        }
    )]
    CrossKindFieldNotFound {
        /// Importing kind, e.g. `algorithm`, `procedure`.
        importing_kind: ForgeKind,
        /// Importing document's `name` attribute.
        importing_name: String,
        /// The `<sce:import as="..."/>` alias used in the expression.
        alias: String,
        /// The field name that did not resolve, verbatim from the
        /// expression source.
        field: String,
        /// Imported kind, e.g. `codec`, `bounded-collection`.
        imported_kind: ForgeKind,
        /// Imported document's `name` attribute.
        imported_name: String,
        /// Sorted, deduplicated list of legal field names exposed by
        /// the imported kind. Drives `Fix::ReplaceOneOf` so consumers
        /// see the closed candidate set.
        candidates: Vec<String>,
    },

    /// A value meets a field an imported kind types, and cannot inhabit
    /// it: `_event.data.<field>` compared with a literal of another kind,
    /// or a `<send>` param written as one, where the field's type comes
    /// from an imported event schema.
    ///
    /// Cross-kind typed binding.
    #[error(
        "{importing_kind} '{importing_name}': '{alias}.{field}' expects '{expected}', got {found}"
    )]
    CrossKindTypeMismatch {
        importing_kind: ForgeKind,
        importing_name: String,
        alias: String,
        field: String,
        /// What the field met, described: the kind of literal, or the
        /// rule the literal breaks (an enum value that overflows its
        /// carrier or names no variant, a bytes literal that is not
        /// printable ASCII).
        found: String,
        /// The type or rule the field imposes, spelled as the document
        /// spells types.
        expected: String,
        /// The operand as the author wrote it — what the wire reports as
        /// `actual`, since a consumer searches the reported row for it
        /// (SCE_ERROR_CONTRACT §3.1.1). `None` when no source text spells
        /// it.
        observed: Option<String>,
    },

    /// An integer literal meets a field an imported strict enum types, fits
    /// the enum's carrier, and is the value of none of its variants:
    /// `_event.data.status === 7` against `{ok=0, error=1, timeout=2}`.
    ///
    /// ⚠ Its own code, not [`Self::CrossKindTypeMismatch`]: the variants'
    /// values are a closed set, and a closed set rides `fix` as candidates
    /// (SCE_ERROR_CONTRACT.md §3.2). Carried in the mismatch's `found` prose
    /// it reached a consumer as a sentence (`declared: ok=0, error=1`) where
    /// the contract promises a list. A value that does not fit the carrier
    /// is still a mismatch: no variant can be meant by it.
    #[error(
        "{importing_kind} '{importing_name}': '{alias}.{field}' is of enum '{enum_alias}', \
         and integer literal {value} is the value of none of its variants (declared: {})",
        declared_variants(.variants)
    )]
    EnumValueNotDeclared {
        importing_kind: ForgeKind,
        importing_name: String,
        alias: String,
        field: String,
        /// The `<sce:import kind="enum" as="…">` alias the field's type names.
        enum_alias: String,
        /// The literal's value.
        value: i128,
        /// The enum's variants, name and value, in declaration order.
        variants: Vec<(String, i128)>,
        /// The literal as the author wrote it, the record's `actual`;
        /// `None` when no source text spells it.
        observed: Option<String>,
    },

    /// Two operands carrying `sce:quantity=…` annotations on
    /// **different** units meet in an arithmetic or bitwise operator.
    /// Arithmetic between different units is rejected without
    /// introducing a new `DiagnosticCode` variant
    /// — semantically a "type incompatibility", it
    /// surfaces under `validation/cross-kind-type-
    /// mismatch` with a typed payload that names both units and the
    /// operator they collide under.
    #[error(
        "{kind} '{name}': operator '{op}' combines incompatible quantity units '{left_unit}' and '{right_unit}' (expression: `{expr}`)"
    )]
    QuantityUnitMismatch {
        /// Kind of the enclosing document (Transform, Condition, …) so
        /// the diagnostic key is stable across kinds.
        kind: ForgeKind,
        /// Document name (the kind's `name` attribute).
        name: String,
        /// The operator token (`+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`,
        /// `<<`, `>>`, …) that meets the two units.
        op: String,
        /// Left operand's unit, rendered via `UnitTag::as_str`.
        left_unit: String,
        /// Right operand's unit, rendered via `UnitTag::as_str`.
        right_unit: String,
        /// The whole expression as authored, for the message.
        expr: String,
        /// The operation the two units meet in, as the author wrote it —
        /// the innermost one, when several are nested — which the wire
        /// reports as `actual` (SCE_ERROR_CONTRACT §3.1.1). The units are
        /// not: they are declared on the fields, not in the expression.
        observed: Option<String>,
    },

    /// The `<sce:import>` graph contains a cycle:
    /// `A.scxml` imports `B.scxml`, `B.scxml` imports `A.scxml`. This
    /// is a defensive check; the import enrichment pass would otherwise
    /// recurse into infinite open-file work or surface as an opaque
    /// stack-overflow at codegen time.
    ///
    /// Cross-kind typed binding.
    #[error(
        "circular <sce:import> dependency: {}",
        cycle.join(" → ")
    )]
    CrossKindCircularDependency {
        /// Cycle path in traversal order, starting and ending with the
        /// same document name. Length >= 2 by construction.
        cycle: Vec<String>,
    },

    /// A transform's outputs depend on each other in a cycle:
    /// `<data id="a" … expr="b + 1"/>` and `<data id="b" … expr="a * 2"/>`.
    ///
    /// ⚠ WHY THIS EXISTS. An output may read a sibling output — a spec
    /// routinely names an intermediate value and has several outputs
    /// consume it, and forcing the author to paste the expression into
    /// every consumer would lose the spec's own name for the thing and
    /// let the copies drift. The generator lowers such a read to a call
    /// of the sibling's `compute_*` function, which is sound because
    /// every one of them is a pure function of the document's inputs.
    ///
    /// A cycle is the one shape that lowering cannot serve: the emitted
    /// functions would call each other forever. Refusing it here is what
    /// makes the permission above safe — without this the reward for
    /// writing a cycle is generated code that recurses until the stack
    /// ends, which is far worse than the unbound-name error the tree
    /// used to emit for ANY sibling read.
    #[error(
        "transform '{name}': outputs form a dependency cycle: {}",
        cycle.join(" → ")
    )]
    TransformOutputCycle {
        /// The transform document's `name`.
        name: String,
        /// Cycle path in traversal order, starting and ending with the
        /// same output id. Length >= 2 by construction.
        cycle: Vec<String>,
    },

    // ── Enum kind invariants ───────────────────────────────────
    /// Enum document declares no `<sce:variant>` children. An
    /// enum must enumerate at least one
    /// named variant — empty vocabularies have no codegen lowering.
    ///
    /// Wire code: `validation/enum-no-variants`.
    #[error("enum '{name}': declares no <sce:variant> — at least one variant required")]
    EnumNoVariants {
        /// Document name (the kind's `name` attribute).
        name: String,
    },

    /// Two variants in the same enum document share an identifier.
    /// Variant names must be unique because authors reference
    /// variants as `<EnumName>.<variant_name>` — a collision would
    /// produce an ambiguous reference at the import site.
    ///
    /// Wire code: `validation/enum-variant-duplicate-name`.
    #[error("enum '{enum_name}': duplicate variant name '{name}'")]
    EnumVariantDuplicateName {
        /// Owning enum document name.
        enum_name: String,
        /// The duplicate variant name (appears twice).
        name: String,
    },

    /// Two variants in the same enum document share an underlying
    /// integer value. Enum's bijectivity invariant: the inverse
    /// function `variant → wire_byte` must be defined and total.
    /// Enum's defining departure from Lookup is exactly this
    /// invariant.
    ///
    /// Wire code: `validation/enum-variant-duplicate-value`.
    #[error(
        "enum '{enum_name}': variants '{first_name}' and '{second_name}' both have value {value}"
    )]
    EnumVariantDuplicateValue {
        /// Owning enum document name.
        enum_name: String,
        /// The shared underlying integer value.
        value: i128,
        /// Name of the first variant declared with this value.
        first_name: String,
        /// Name of the second variant attempting to reuse the value.
        second_name: String,
    },

    /// A variant's declared `value` does not fit in the document's
    /// `sce:underlying-type`. The per-variant overflow check
    /// runs at parse time so authors see the diagnostic anchored at
    /// the specific `<sce:variant>` element, not at downstream
    /// import sites.
    ///
    /// Wire code: `validation/enum-variant-value-overflows-underlying`.
    #[error(
        "enum '{enum_name}' variant '{variant_name}': value {value} overflows underlying type '{underlying}'"
    )]
    EnumVariantValueOverflowsUnderlying {
        /// Owning enum document name.
        enum_name: String,
        /// Variant carrying the overflowing value.
        variant_name: String,
        /// The numeric value as authored. Out of range for the declared
        /// carrier in either direction — `-1` against an unsigned
        /// carrier reports here just as `256` against `uint8` does,
        /// because the sign belongs to the declared carrier and not to
        /// the literal.
        value: i128,
        /// The underlying-type spelling (e.g. `uint8`).
        underlying: String,
    },

    /// `sce:underlying-type` declares a type that is not one of the
    /// supported fixed-width integer carriers (`uint8`/`uint16`/
    /// `uint32`/`uint64`/`int8`/`int16`/`int32`/`int64`). Non-integer
    /// types (string/bool/float) are rejected unconditionally — enum
    /// variants need a fixed-width integer carrier for wire
    /// round-tripping.
    ///
    /// Wire code: `validation/enum-unsupported-underlying-type`.
    #[error(
        "enum '{name}': sce:underlying-type='{declared}' is not supported \
         (supported: uint8 | uint16 | uint32 | uint64 | int8 | int16 | int32 | int64)"
    )]
    EnumUnsupportedUnderlyingType {
        /// Document name (the kind's `name` attribute).
        name: String,
        /// The author's literal attribute value.
        declared: String,
    },

    /// A `<sce:feature name>` of a feature model is not a feature name:
    /// lower-case letters and digits, starting with a letter, in words
    /// joined by single hyphens (ADR 0057 §2). The grammar is what makes
    /// every backend's spelling of a name lose nothing.
    ///
    /// Wire code: `validation/feature-name-invalid`.
    #[error(
        "feature model '{model}': '{name}' is not a feature name — a feature name is \
         lower-case letters and digits, starting with a letter, in words joined by single hyphens"
    )]
    FeatureNameInvalid {
        /// Document name of the feature model.
        model: String,
        /// The name as written.
        name: String,
    },

    /// Two `<sce:feature>` elements of one model give the same name.
    ///
    /// Wire code: `validation/feature-declared-twice`.
    #[error("feature model '{model}': feature '{name}' is declared twice")]
    FeatureDeclaredTwice {
        /// Document name of the feature model.
        model: String,
        /// The name both declarations give.
        name: String,
    },

    /// A `requires` entry of a `<sce:feature>` names no feature of the
    /// same model.
    ///
    /// Wire code: `validation/feature-requirement-undeclared`.
    #[error(
        "feature model '{model}': feature '{feature}' requires '{missing}', which the model \
         does not declare"
    )]
    FeatureRequirementUndeclared {
        /// Document name of the feature model.
        model: String,
        /// The feature whose `requires` names it.
        feature: String,
        /// The name it requires.
        missing: String,
    },

    /// Features of one model require each other in a cycle. The features of
    /// a cycle are on and off together in every configuration, so they are
    /// one feature under several names (ADR 0057 §1).
    ///
    /// Wire code: `validation/feature-model-cycle`.
    #[error(
        "feature model '{model}': features {} require each other in a cycle, so they are one \
         feature — declare it once",
        cycle.join(" -> ")
    )]
    FeatureModelCycle {
        /// Document name of the feature model.
        model: String,
        /// The cycle from its least name back to itself.
        cycle: Vec<String>,
    },

    /// A statechart imports a second feature model. A statechart is written
    /// against one model (ADR 0057 §2).
    ///
    /// Wire code: `validation/feature-model-imported-twice`.
    #[error(
        "<sce:import kind=\"feature-model\" src=\"{src}\"> is a second feature model: a \
         statechart is written against one"
    )]
    FeatureModelImportedTwice {
        /// The `src` of the second import.
        src: String,
    },

    /// A statechart imports a feature model and the parse has no directory to
    /// read it from (a document parsed from a string). Its conditions cannot be
    /// resolved without the model, and a parse that ignored them would hold the
    /// document to nothing it says.
    ///
    /// Wire code: `validation/feature-model-not-read`.
    #[error(
        "the feature model '{src}' this statechart imports is not read: the document was \
         parsed with no directory to read its imports from — parse it from its file"
    )]
    FeatureModelNotRead {
        /// The `src` of the import.
        src: String,
    },

    /// An `sce:requires` (or, on an SCE element, `requires`) value is not a
    /// condition of the grammar `NAME | all(P, …) | any(P, …)` (ADR 0057 §3).
    ///
    /// Wire code: `validation/feature-condition-malformed`.
    #[error("'{condition}' is not a feature condition: {reason}")]
    FeatureConditionMalformed {
        /// The attribute value as written.
        condition: String,
        /// What the reader expected where it stopped.
        reason: String,
    },

    /// A condition names a feature the imported feature model does not
    /// declare, or the document imports no feature model at all.
    ///
    /// Wire code: `validation/feature-undeclared`.
    #[error("{}", feature_undeclared_message(feature, model.as_deref()))]
    FeatureUndeclared {
        /// The name the condition writes.
        feature: String,
        /// The imported model's document name; `None` when the document
        /// imports none.
        model: Option<String>,
    },

    /// A condition on an element that takes none (ADR 0057 §3): one whose
    /// removal would not leave a document of the accepted subset.
    ///
    /// Wire code: `validation/feature-gate-unsupported`.
    #[error("<{element}> takes no feature condition: {reason}")]
    FeatureGateUnsupported {
        /// The element as written.
        element: String,
        /// Why this element takes none, and what to gate instead.
        reason: String,
    },

    /// A condition that holds wherever the condition of its enclosing elements
    /// holds, so it removes nothing: a condition is written once, where the
    /// variation is.
    ///
    /// Wire code: `validation/feature-condition-redundant`.
    #[error(
        "<{element}>'s condition '{condition}' holds wherever the condition '{enclosing}' of the \
         elements around it does, so it removes nothing — write a condition once, where the \
         variation is"
    )]
    FeatureConditionRedundant {
        /// The element as written.
        element: String,
        /// Its condition as written.
        condition: String,
        /// The enclosing condition, in its canonical spelling.
        enclosing: String,
    },

    /// An element names a state that some configuration removes while keeping
    /// the element (ADR 0057 §5): the variant of that configuration would
    /// refer to a state it does not have. `witness` is the least such
    /// configuration.
    ///
    /// Wire code: `validation/feature-gate-escapes`.
    #[error(
        "<{element} {attribute}> names '{referent}', which is absent while the <{element}> is \
         present when {}",
        witness_phrase(witness)
    )]
    FeatureGateEscapes {
        /// The referring element: `transition`, `state`, `scxml`.
        element: String,
        /// The attribute that names the referent: `target`, `initial`.
        attribute: String,
        /// The id it names.
        referent: String,
        /// The features of the least configuration that shows it, in the
        /// model's order.
        witness: Vec<String>,
    },

    /// A variant of a product line is refused by a rule the document itself
    /// passes (ADR 0057 §5): the document is accepted, and the configuration
    /// `witness` derives a document that is not. The record stands where the
    /// variant's refusal stands, which is the source's own position, and
    /// carries that refusal's code.
    ///
    /// Wire code: `validation/feature-variant-ill-formed`.
    #[error(
        "the variant where {} is refused: [{code}] {message}",
        witness_phrase(witness)
    )]
    FeatureVariantIllFormed {
        /// The least configuration that denotes the variant, in the model's
        /// order.
        witness: Vec<String>,
        /// The code of the variant's own refusal.
        code: String,
        /// That refusal's message.
        message: String,
        /// That refusal's `actual`, the token at the position both share.
        actual: Option<String>,
        /// That refusal's id, which SCE computed: what makes two such records
        /// one.
        inner_id: String,
    },

    /// Features were selected (`--features`) for a document that imports no
    /// feature model, so the selection is held to nothing (ADR 0057 §6).
    ///
    /// Wire code: `validation/feature-selection-without-model`.
    #[error(
        "the features {} were selected for a document that imports no feature model — a \
         selection is held to the model the document is written against",
        features.join(", ")
    )]
    FeatureSelectionWithoutModel {
        /// The selection as given.
        features: Vec<String>,
    },

    /// A selected feature the document's feature model does not declare.
    ///
    /// Wire code: `validation/feature-selection-undeclared`.
    #[error("the selected feature '{feature}' is not a feature of the model '{model}'")]
    FeatureSelectionUndeclared {
        /// The name as selected.
        feature: String,
        /// The model's document name.
        model: String,
    },

    /// A selection that holds a feature and not one it requires. A selection is
    /// refused rather than completed, so that a build never runs a
    /// configuration nobody wrote (ADR 0057 §6).
    ///
    /// Wire code: `validation/feature-selection-incomplete`.
    #[error(
        "the selection holds '{feature}' and not '{missing}', which '{feature}' requires in \
         the model '{model}' — select both"
    )]
    FeatureSelectionIncomplete {
        /// The selected feature.
        feature: String,
        /// The feature it requires that the selection leaves out.
        missing: String,
        /// The model's document name.
        model: String,
    },

    /// An EventSchema
    /// document declares `sce:event-name="<X>"` against an event name
    /// that is reserved for the W3C SCXML platform (`error.*`,
    /// `done.invoke.*`, `done.state.*`). The platform raises these
    /// events with implementation-defined payload shape; an authored
    /// schema cannot constrain them without contradicting the platform
    /// contract. Wire code: `validation/event-schema-on-builtin-event`.
    /// See [`crate::forge::model::EventSchemaModel::BUILTIN_EVENT_PREFIXES`]
    /// for the closed prefix set.
    #[error(
        "EventSchema cannot declare a schema for W3C built-in event '{event_name}' \
         (reserved namespace: {})",
        crate::forge::model::EventSchemaModel::BUILTIN_EVENT_PREFIXES.join(", ")
    )]
    EventSchemaOnBuiltinEvent {
        /// Authored `sce:event-name` value that collides with a
        /// reserved W3C namespace prefix.
        event_name: String,
    },

    /// Send-side payload validation: a
    /// `<send event="X">` or `<raise event="X">` carries a
    /// `<param name="F"/>` whose name `F` is not declared on the
    /// EventSchema imported for event `X`. Wire code:
    /// `validation/event-payload-field-unknown`. Carries the schema's
    /// declared field surface as a closed `Fix::ReplaceOneOf`
    /// candidate set so consumers see the legal alternatives for
    /// `did_you_mean`-style typo repair, mirroring
    /// [`ValidationError::CrossKindFieldNotFound`] from the receive-
    /// side validator.
    #[error(
        "{importing_kind} '{importing_name}': <send event=\"{event_name}\"> declares <param name=\"{field}\"> not in the EventSchema for '{event_name}' (imported {imported_kind} '{imported_name}'){}",
        if candidates.is_empty() {
            String::new()
        } else {
            format!(" (declared fields: {})", candidates.join(", "))
        }
    )]
    EventPayloadFieldUnknown {
        /// Importing kind — typically `ForgeKind::Statechart` since
        /// `<send>`/`<raise>` originate from SCXML executable content.
        importing_kind: ForgeKind,
        /// Statechart-document name carrying the offending send.
        importing_name: String,
        /// SCXML event name (the `event="..."` attribute on the
        /// offending `<send>` / `<raise>`).
        event_name: String,
        /// Authored `<param name="...">` value that did not resolve
        /// to a declared field on the schema.
        field: String,
        /// Imported kind — fixed at `ForgeKind::EventSchema` for this
        /// variant; carried for diagnostic-payload symmetry with
        /// [`ValidationError::CrossKindFieldNotFound`].
        imported_kind: ForgeKind,
        /// Schema-document `name` attribute (typically derived from
        /// the schema's `sce:event-name`).
        imported_name: String,
        /// Sorted, deduplicated list of the schema's declared field
        /// ids. Drives `Fix::ReplaceOneOf` so consumers see the
        /// closed candidate set for typo repair.
        candidates: Vec<String>,
    },

    /// Send-side payload validation, the other half of
    /// [`Self::EventPayloadFieldUnknown`]: a `<send event="X">` gives no
    /// value for fields of the first revision of the EventSchema imported for
    /// event `X`, which every delivery of it carries (docs/adr/0086, section
    /// 10.1), so each receiver would refuse what the send delivers. Wire
    /// code: `validation/event-payload-field-missing`. Every such field is
    /// named at once, and the record carries them as its `expected`: which
    /// value each takes is the author's, so there is no `fix`.
    #[error(
        "{importing_kind} '{importing_name}': <send event=\"{event_name}\"> {}gives no value for {} of the EventSchema for '{event_name}' (imported {imported_kind} '{imported_name}'), and every delivery of the event carries each field of that schema's first revision (docs/adr/0086, section 10.1): give each by a <param>, a name of the namelist or a field of the record a <content expr> names, an optional one that has no value by a variable of its type that holds null",
        content
            .as_ref()
            .map(|content| format!("with {content} "))
            .unwrap_or_default(),
        if fields.len() == 1 {
            format!("the field '{}'", fields[0])
        } else {
            format!("the fields '{}'", fields.join("', '"))
        }
    )]
    EventPayloadFieldMissing {
        /// Importing kind — `ForgeKind::Statechart`, as a `<send>` is
        /// SCXML executable content.
        importing_kind: ForgeKind,
        /// Statechart-document name carrying the offending send.
        importing_name: String,
        /// SCXML event name (the `event="..."` attribute of the
        /// `<send>`).
        event_name: String,
        /// The fields the send gives no value, in the order the schema
        /// declares them; never empty.
        fields: Vec<String>,
        /// Imported kind — fixed at `ForgeKind::EventSchema` for this
        /// variant, as [`Self::EventPayloadFieldUnknown`]'s is.
        imported_kind: ForgeKind,
        /// Schema-document `name` attribute.
        imported_name: String,
        /// The `<content>` the send carries its data as, where it has one:
        /// what gives the fields no value.
        content: Option<String>,
        /// That content's value as written on one row, which the record's
        /// `actual` is; `None` where nothing of the document is the value
        /// at fault.
        observed: Option<String>,
    },

    /// A transition guard applies an ordering operator (`<`, `>`, `<=`,
    /// `>=`) to a `bytes`-typed `_event.data.<field>`. Lexicographic
    /// ordering of an opaque payload byte-blob is not a meaningful
    /// author intent; only equality-as-bytes (`===` / `!==`) lowers to
    /// a well-defined, byte-identical comparison on every backend.
    /// Rejecting is more textbook than silently defining an order that
    /// would diverge per language. Wire code:
    /// `validation/bytes-comparison-not-equality`.
    #[error(
        "{importing_kind} '{importing_name}': operator '{op}' is not defined on the bytes payload '_event.data.{field}' \u{2014} only equality ('===' / '!==') is supported on bytes"
    )]
    BytesComparisonNotEquality {
        /// Importing kind — `ForgeKind::Statechart`, since the guard
        /// originates from an SCXML transition `cond`.
        importing_kind: ForgeKind,
        /// Statechart-document name carrying the offending guard.
        importing_name: String,
        /// The `bytes` payload field id (the `_event.data.<field>`
        /// operand the operator was applied to).
        field: String,
        /// The rejected ordering operator token (`<`, `>`, `<=`, `>=`).
        op: String,
        /// The operator as the guard spells it — `&lt;` where `op` is `<`,
        /// since XML does not let a document write the character bare —
        /// when the guard was read from a document and the operator lies
        /// on one row. The record's `actual`.
        observed: Option<String>,
    },

    /// A `<sce:migration from to>` (docs/adr/0109, D11) that leaves part of its
    /// old shape or of its new one unaccounted for: an old state, history,
    /// invocation or variable neither kept, renamed, mapped nor dropped, a new
    /// variable neither kept, renamed nor added, or a child that names what its
    /// shape does not hold, names one thing twice, or gives an added variable no
    /// constant. `from` and `to` are the shape files as the document writes
    /// them, and `subject` the name the refusal is about, the record's
    /// `actual`. Wire code: `validation/migration-not-total`.
    #[error("<sce:migration from=\"{from}\" to=\"{to}\">: {detail}")]
    MigrationNotTotal {
        from: String,
        to: String,
        subject: String,
        detail: String,
    },

    /// A `<sce:migration from to>` that carries the variable `variable` (as the
    /// new shape names it) to a type its old one does not widen to, with no
    /// `<sce:convert>`, or gives it a conversion or a constant of another type
    /// (docs/adr/0109, D11). Wire code: `validation/migration-type-change`.
    #[error("<sce:migration from=\"{from}\" to=\"{to}\">: the variable '{variable}' {detail}")]
    MigrationTypeChange {
        from: String,
        to: String,
        variable: String,
        detail: String,
    },

    /// A shape file a `<sce:migration>` names that cannot be read, or whose text
    /// is no shape (docs/adr/0109, D11). `path` is as the document writes it.
    /// Wire code: `validation/migration-shape-unreadable`.
    #[error("<sce:migration>: the shape file '{path}' cannot be read as a shape: {detail}")]
    MigrationShapeUnreadable { path: String, detail: String },

    /// The `<sce:migration>` steps of a document that do not form one chain, in
    /// the order they are written, whose last `to` is the document's own shape
    /// (docs/adr/0109, D11). `path` is the shape file the chain breaks at, as the
    /// document writes it. Wire code: `validation/migration-chain-broken`.
    #[error("<sce:migration>: {detail}")]
    MigrationChainBroken { path: String, detail: String },

    /// A `<sce:host-handle>` whose `scope` names no kind the document
    /// declares, or whose scopes lead back to a kind already on the way
    /// (docs/adr/0111, D3): each handle of a kind with a scope is taken in a
    /// handle of the scope's kind, so the scopes form a tree. `kind` is the
    /// declaration refused, `scope` its `scope` as written, and `detail`
    /// which of the two it is. Wire code: `validation/host-handle-scope`.
    #[error("<sce:host-handle kind=\"{kind}\" scope=\"{scope}\">: {detail}")]
    HostHandleScope {
        kind: String,
        scope: String,
        detail: String,
    },

    /// A use of the datamodel type `handle:<kind>` the kinds a document
    /// declares do not admit (docs/adr/0111, D3): a type that names no
    /// declared kind, a `<sce:handle-end>` whose `handle` names no variable of
    /// a handle's type, a handle of one kind stored where another kind's is
    /// held, or an end event of a kind that another kind or an imported schema
    /// already names. `construct` is the element as written, `written` the
    /// value refused, and `detail` which rule it breaks. Wire code:
    /// `validation/host-handle-type`.
    #[error("{construct}: {detail}")]
    HostHandleType {
        construct: String,
        written: String,
        detail: String,
    },

    /// A dial a statechart asks for that is not written as one
    /// (docs/adr/0111, D1): an `<invoke type="sce:link-dial">` with no `id`,
    /// with no `sce:link` or one that names no imported link, with no
    /// `locator` or with two, or that writes what a dial does not take (a
    /// `src`, a `typeexpr`, a `namelist`, a `<content>`, ...), and an
    /// `sce:link` on an invocation of another type. `construct` is the
    /// invocation as written, `observed` the token the refusal is about, and
    /// `detail` the rule it breaks. Wire code: `validation/link-dial-invoke`.
    #[error("{construct}: {detail}; a dial is judged where it is written (docs/adr/0111, D1)")]
    LinkDialInvoke {
        construct: String,
        observed: String,
        detail: String,
    },

    /// An event a row of a link the statechart imports raises that an
    /// imported event schema types too (docs/adr/0111, D1): the row's event
    /// carries the record view of the value its row decodes, and one event of
    /// a machine is of one type. `construct` is the link's import as written,
    /// `event` the event, and `detail` the two records. Wire code:
    /// `validation/link-row-typed-twice`.
    #[error("{construct}: the event {event} is typed twice: {detail}; one event is of one type (docs/adr/0111, D1)")]
    LinkRowTypedTwice {
        construct: String,
        event: String,
        detail: String,
    },

    /// A link a statechart imports that declares the event its host's own open
    /// of an instance posts (`<sce:opened event>`, docs/adr/0111, D1), where no
    /// transition of the statechart takes that event by any of its descriptors.
    /// The open is the handle event of the instance it posts, and a handle event
    /// no transition takes closes its instance as unclaimed, so every instance
    /// the host opens is closed the moment it opens. `construct` is the link's
    /// import as written, `event` the event, and `link` the name the link
    /// document gives itself. Wire code: `validation/link-opened-untaken`.
    #[error("{construct}: the link '{link}' posts {event} for each instance its host opens, and no transition of this machine takes {event}, so every instance the host opens is closed as unclaimed the moment it opens; a transition that takes {event} claims it (docs/adr/0111, D1)")]
    LinkOpenedUntaken {
        construct: String,
        event: String,
        link: String,
    },
}

/// [`ValidationError::MalformedCodeIdentifier`]'s message: the token, the
/// production it is not, and that production's rule. A variable of a
/// `datamodel="sce-static"` statechart has a rule of its own, a code
/// identifier that does not begin with `_`, and an id refused only for its
/// first character is told that, not the rule it kept.
fn malformed_code_identifier_message(
    element: &str,
    attr: &str,
    value: &str,
    token: &str,
    expected: &str,
) -> String {
    let rule = if expected == crate::scxml_identifier::VARIABLE_IDENTIFIER {
        "a variable of a datamodel=\"sce-static\" document starts with an ASCII letter and \
         continues with ASCII letters, digits or '_': SCXML keeps a name that starts with '_' \
         for the system variables of a session"
    } else {
        "a name the generated code spells starts with an ASCII letter or '_' and continues \
         with ASCII letters, digits or '_'"
    };
    format!("<{element} {attr}=\"{value}\">: '{token}' is not a valid {expected} — {rule}")
}

/// [`ValidationError::ReservedCodeIdentifier`]'s message. Names the spelling
/// when the backend folds the name, because the author wrote `self` and the
/// word Rust refuses is `Self` — a message quoting only the first would send
/// them looking for a keyword they never typed.
///
/// A Python name that is no keyword is refused for a different reason, and the
/// message says that one: `decode` is not a reserved word, it is a method every
/// generated codec class defines, and "a reserved word in python" would send
/// the author to a keyword list that does not contain it.
fn reserved_code_identifier_message(
    element: &str,
    attr: &str,
    value: &str,
    spelled: &str,
    language: &str,
    reason: Option<&str>,
) -> String {
    use crate::reader_names::{python_name_clash, python_name_clash_reason, PythonDeclaration};
    if let Some(reason) = reason {
        let word = if spelled == value {
            format!("'{value}' is {reason}")
        } else {
            format!("{language} spells '{value}' as '{spelled}', which is {reason}")
        };
        return format!(
            "<{element} {attr}=\"{value}\">: {word}, so the generated {language} code \
             cannot declare it — rename it"
        );
    }
    if language == "python" {
        // The element says which kind of name it declared: a flag-input is a
        // parameter, and any other is a class attribute or, in a procedure, an
        // input or helper with a public setter. No name clashes as both of the
        // last two, so asking each in turn names the one that refused it.
        let kinds: &[PythonDeclaration] = if element.ends_with("flag-input") {
            &[PythonDeclaration::CallParameter]
        } else {
            &[
                PythonDeclaration::ClassAttribute,
                PythonDeclaration::ProcedureSetter,
            ]
        };
        if let Some(clash) = kinds
            .iter()
            .find_map(|kind| python_name_clash(*kind, spelled))
        {
            let reason = python_name_clash_reason(clash);
            let word = if spelled == value {
                format!("'{value}' is {reason}")
            } else {
                format!("python spells '{value}' as '{spelled}', which is {reason}")
            };
            return format!(
                "<{element} {attr}=\"{value}\">: {word}, so the generated python code \
                 cannot declare it — rename it"
            );
        }
    }
    // A type the generated C11 or C++ code writes (docs/adr/0213, D14) is no
    // keyword, and the message says what it is.
    if crate::reader_names::is_c_type_name(language, spelled) {
        let word = if spelled == value {
            format!("'{value}' is the name of a type the generated {language} code writes")
        } else {
            format!(
                "{language} spells '{value}' as '{spelled}', the name of a type its generated \
                 code writes"
            )
        };
        return format!(
            "<{element} {attr}=\"{value}\">: {word}, and a name of the document so spelled is \
             read where the type is meant — rename it"
        );
    }
    let word = if spelled == value {
        format!("'{value}' is a reserved word in {language}")
    } else {
        format!("{language} spells '{value}' as '{spelled}', a word it reserves")
    };
    // The Interpreter generates nothing: what cannot declare the name is the
    // ECMAScript document it runs.
    if language == crate::reader_names::ECMASCRIPT {
        return format!(
            "<{element} {attr}=\"{value}\">: {word}, so the document the Interpreter runs \
             cannot declare it — rename it"
        );
    }
    format!(
        "<{element} {attr}=\"{value}\">: {word}, so the generated {language} code \
         cannot declare it — rename it"
    )
}

/// SCE Protocol-Synthesis RFC §synth-5-E callback-path failure
/// classification. Attached to
/// [`ValidationError::PoolSampleCallbackSignatureNonBorrow`] so the
/// per-instance message names the exact path-syntax mistake; the
/// outer code stays spec-verbatim
/// (`pool/sample-callback-signature-non-borrow`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallbackPathReason {
    /// Empty `callback=""` attribute or empty body after the language
    /// prefix (`rust:` with nothing after). Authors typically arrive
    /// here by removing a path mid-edit and forgetting to delete the
    /// attribute itself.
    #[error("declares an empty callback path")]
    EmptyPath,
    /// Unknown or missing language prefix. The legal prefixes are
    /// `rust:` and `c:` — one per backend that has a lowering for the
    /// callback. The empty `prefix` carries the missing-colon case;
    /// non-empty prefixes carry the unknown-prefix case.
    #[error("uses an unsupported language prefix `{prefix}` (accepted: `rust:`, `c:`)")]
    UnknownLanguagePrefix {
        /// Prefix as authored, or `""` when no `:` separator was
        /// present in the original value.
        prefix: String,
    },
    /// Leading `::`, trailing `::`, or `::::` between two segments.
    /// Captured separately from `MalformedSegment` so the message
    /// can name the structural mistake rather than echoing a
    /// suspicious-looking empty token.
    #[error("contains a malformed `::` separator")]
    MalformedPath,
    /// A path segment failed the
    /// `(crate|self|super|<NCName-identifier>)` subset. The
    /// `segment` field carries the offending substring so the
    /// message can quote it for the author.
    #[error("contains a non-identifier segment `{segment}`")]
    MalformedSegment {
        /// Offending segment verbatim.
        segment: String,
    },
}

/// What an `<sce:call target>` has to name, by the form it is written in —
/// carried on [`ValidationError::AlgorithmCallTargetUnknown`] so its message
/// says what the target failed to be.
///
/// ⚠ The message used to say "is not a declared import" for both forms. A
/// bare target that names a declared import of another kind — a bounded
/// collection called without a method — made that sentence false.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallReach {
    /// `alias.method`: the alias of any `<sce:import>` of the document.
    Import,
    /// A bare target: the alias of an imported algorithm, the name the
    /// expression form calls it by.
    Algorithm,
}

impl std::fmt::Display for CallReach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Import => "a declared import",
            Self::Algorithm => "an imported algorithm",
        })
    }
}

/// SCE Protocol-Synthesis RFC §synth-5-D — worker shared-mutable-state
/// failure classification. Attached to
/// [`ValidationError::WorkerSharedMutableState`] so the outer code
/// stays spec-verbatim (`worker/shared-mutable-state`)
/// while each per-instance message
/// names the exact path that crossed the encapsulation boundary.
///
/// Layers 1 + 2 are implemented; layer 3 (hardening
/// against `<sce:extern>` non-inbox symbol use in worker bodies)
/// couples to the §synth-5-I intrinsic-registry composition and is not
/// implemented until a consumer needs it.
/// Each future layer extends this enum with additional variants
/// without changing the outer code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkerSharedStateReason {
    /// Layer 1: `<sce:import kind="worker">` sibling declared inside
    /// (or alongside) the worker document. Cross-worker direct imports
    /// would expose the imported worker's data model as a named alias
    /// (`<alias>.field`), which is exactly the non-inbox access path
    /// §synth-5-D forbids. The empty `imported_src` value carries
    /// the case where the offending `<sce:import>` has no `src=` (a
    /// shape that fails earlier validation but reaches this enum on
    /// malformed authoring).
    #[error("declares <sce:import as=\"{imported_alias}\" src=\"{imported_src}\" kind=\"worker\"/>; workers cannot import other worker kinds")]
    WorkerImportForbidden {
        /// `<sce:import as="X">` value as authored — surfaces the
        /// alias name in the message so authors can locate the
        /// offending declaration without grepping the kind attribute.
        imported_alias: String,
        /// `<sce:import src="...">` value as authored.
        imported_src: String,
    },
    /// Layer 2: a body SCXML element carries a `location`, `target`,
    /// `id`, `expr`, or similar attribute whose value names a foreign
    /// owner — a namespace prefix not in the allowlist `[<self-name>,
    /// "_event", "_data", "_name", "_iolocation", <outbox-target>]`.
    /// The `foreign_prefix` captures the offending namespace owner so
    /// the message can quote what was crossed.
    #[error("body element <{element} {attr}=\"{value}\"/> reaches into namespace `{foreign_prefix}`, which is outside the inbox-only access surface")]
    BodyForeignNamespace {
        /// XML element local name where the foreign attribute appeared
        /// (`assign` / `send` / `data` / `param` etc.).
        element: String,
        /// Attribute name that carried the foreign reference
        /// (`location` / `target` / `id` / `expr` etc.).
        attr: String,
        /// Attribute value verbatim — surfaces the offending dotted
        /// expression so authors locate the exact ref.
        value: String,
        /// Foreign owner prefix extracted from the value (i.e. the
        /// text before the first `.`).
        foreign_prefix: String,
    },
}

// ── Stage 4: Expression transpilation ──────────────────────────

/// What the refusal of an unproven read of `optional` names beside the test that
/// proves it present: the read with a default, where a value of `elem` takes one
/// (docs/adr/0055), and otherwise that it has none.
fn beside_a_test(optional: &str, elem: OptionalElem) -> String {
    match elem {
        OptionalElem::Record => "; a record has no default to read it with, so read a field of \
                                 it only where that test holds"
            .to_string(),
        OptionalElem::JsonObject => "; a JSON object of no schema has no default to read it \
                                     with, so read it only where that test holds"
            .to_string(),
        OptionalElem::Number(_)
        | OptionalElem::Bool
        | OptionalElem::Str
        | OptionalElem::Bytes
        | OptionalElem::Enum
        | OptionalElem::List(_) => {
            format!(", or read it with a default (`{optional} ?? <value>`)")
        }
    }
}

/// Errors from the `tokenize → parse → infer → emit` expression pipeline.
#[derive(Debug, thiserror::Error)]
pub enum ExprError {
    /// Empty input to `transpile_typed` or `transpile_lvalue`.
    #[error("empty {what}")]
    Empty { what: &'static str },

    /// Lexer failure: unterminated string, unexpected character, etc.
    #[error("at position {position}: {detail}")]
    Lex { position: usize, detail: String },

    /// The expression, or the script, nests deeper than the generator reads,
    /// which [`crate::nesting::DEEPEST`] says. Each operator of a chain holds
    /// the one before it, so a chain of operators nests as parentheses do.
    #[error(
        "{}. Each operator of a chain `a + b + c` holds what stands before it: write a long \
         chain as groups in parentheses",
        crate::nesting::too_deep("the expression nests")
    )]
    TooDeep,

    /// A string literal holds an escape the expression language does not
    /// read (`expression/unsupported-string-escape`): a `\x`, `\u` or
    /// `\u{…}` that is malformed or names no code point, a surrogate that is
    /// not one half of a pair, and in a forge expression a legacy octal or a
    /// backslash before a character that has no escape meaning. The lexer's
    /// literal decoder raises it (`crate::forge::expr`), which reads every
    /// literal once, so no emitter meets an escape it would have to guess at.
    ///
    /// `escape` is the escape as the author wrote it, which the wire reports
    /// as `actual`; `reason` says which rule refused it.
    #[error("at position {position}: the string escape `{escape}` is not read: {reason}")]
    UnsupportedStringEscape {
        position: usize,
        escape: String,
        reason: &'static str,
    },

    /// Unsupported ECMAScript construct (arrow, nullish, spread, …).
    ///
    /// `construct` names the construct for the message; `observed` is the
    /// text the author wrote for it — the operator, the reserved word, the
    /// name, the literal — and is what the wire reports as `actual`,
    /// since a consumer searches the document for that and not for a
    /// description (SCE_ERROR_CONTRACT §3.1.1). `None` when no single
    /// spelling in the source stands for the construct.
    #[error("unsupported ECMAScript construct: {construct}. Extended SCXML expressions must use the stateless subset.")]
    UnsupportedConstruct {
        construct: String,
        observed: Option<String>,
    },

    /// A standard-library *name* the ECMAScript datamodel does not
    /// provide — `words.map(...)`, `JSON.serialize(...)`, `Math.tanh(...)`.
    ///
    /// Separate from [`ExprError::UnsupportedConstruct`] because the two
    /// ask different things of the author. A construct rejection is
    /// about grammar and has no alternative to offer; this one names a
    /// method that exists in the language and not in this datamodel, so
    /// the vocabulary that *is* available is the whole of the answer and
    /// rides in `available`. See [`crate::ecmascript::builtins`] for
    /// which names are decided and why the rest stay open.
    #[error("{name} is not provided by {vocabulary}. Available: {}", .available.join(", "))]
    UnsupportedBuiltin {
        /// The name as the author reached for it, qualified by its owner
        /// where there is one: `JSON.serialize`, `.map`. Never the call:
        /// its arguments are the author's, and `.map()` is not what a
        /// document that wrote `.map(f)` holds.
        name: String,
        /// ⚠ WHICH vocabulary refused it — and this field exists because
        /// naming the wrong one is worse than naming none.
        ///
        /// Two different vocabularies raise this error. The ECMAScript
        /// datamodel carries `Math.round`, `Math.atan` and fourteen more
        /// (`crate::ecmascript::builtins::MATH_FUNCTIONS`); the forge
        /// expression layer carries exactly `len` and `eq`. The message
        /// used to name the ECMAScript datamodel unconditionally, so a
        /// `transform` that reached for `Math.round` was told it is *"not
        /// provided by SCE's ECMAScript datamodel"* — which is false, and
        /// sends the reader to a list that has the name in it.
        ///
        /// Measured 2026-09-18 while converting a real specification
        /// formula (`ATAN((x - 128)/100)*180/pi`).
        vocabulary: String,
        /// What this datamodel does carry in that position — the closed
        /// candidate set, so the diagnostic can offer it as a
        /// `Fix::ReplaceOneOf` rather than sending the author to the
        /// specification.
        available: Vec<String>,
    },

    /// A name this datamodel binds to a value, written as a call —
    /// `t.length()`, `Math.PI()`, `_sessionid()`.
    ///
    /// Separate from [`ExprError::UnsupportedBuiltin`] because the claim
    /// is the opposite one. That error says the name is absent and
    /// offers the vocabulary that is present; this one says the name is
    /// present and the author reached for it the wrong way. Reusing it
    /// would have the producer state something false — `Math.PI` is
    /// provided, and was answered *"not provided by SCE's ECMAScript
    /// datamodel"* for exactly as long as the two shared a variant.
    ///
    /// ECMA-262 11.2.3 throws a TypeError when a value that is not a
    /// function is called, so the repair is single-valued and rides
    /// `Fix::ReplaceWith` — unless the call carries arguments, in which
    /// case dropping it discards them and the author, not the producer,
    /// decides what becomes of them.
    #[error("{name} holds a value, not a function. Write {name} without the call.")]
    PropertyNotCallable {
        /// The name as it can be written to repair the call: `.length`,
        /// `Math.PI`, `_sessionid`.
        name: String,
        /// How many arguments the call carried, which is what decides
        /// whether the repair is a single replacement.
        arguments: usize,
    },

    /// A namespace this datamodel installs, written as a call —
    /// `Math()`, `JSON()`, `Object()`, `new Object()`.
    ///
    /// Separate from [`ExprError::PropertyNotCallable`] because the
    /// repair that variant offers is false here. That one says the name
    /// holds a value and dropping the call is the whole repair; a
    /// namespace holds no value this datamodel hands out. On the engines
    /// that lower to Lua, `Math` read whole is the table the shared library
    /// installs for a reference the frontend cannot prove is the namespace
    /// ([`crate::ecmascript::lua`] writes a proved `Math.<member>` in Lua's
    /// own `math`), and that table gives each function back as text: so
    /// answering `Math()` with *"write Math without the call"* would repair
    /// a refusal into a copy whose functions are not functions.
    ///
    /// So there is no single replacement, and none is offered. The
    /// members that may stand in that position are the whole of what the
    /// producer knows, and they ride `expected` as metadata rather than
    /// `fix`: choosing one of them is choosing its arguments too, which
    /// is the author's decision and not a local edit.
    #[error("{namespace} is a namespace, not a function. Call one of its members: {}", .members.join(", "))]
    NamespaceNotCallable {
        /// The namespace as the author wrote it: `Math`, `JSON`,
        /// `Object`.
        namespace: String,
        /// The members a call may name, qualified — `Math.abs`,
        /// `JSON.parse`. Callable members alone: a constant such as
        /// `Math.PI` cannot stand where a call was written.
        members: Vec<String>,
    },

    /// A namespace this datamodel installs, read as a value — `Math`,
    /// `JSON` on their own, or `Math[key]` with a key no literal folds
    /// into a member.
    ///
    /// The read half of [`ExprError::NamespaceNotCallable`]. Written as
    /// the call it is a TypeError on every engine; read as a value it is
    /// worse than that, because the engines disagree. The four backends
    /// that lower to Lua answer `Math` with the table the shared library
    /// installs for a reference the frontend cannot prove, whose functions
    /// read back as text, while the two that hand the author's ECMAScript
    /// to an ECMAScript engine answer with the object the language
    /// defines. One document, two meanings, and nothing said at build
    /// time.
    ///
    /// So the name is legal in one position: as the receiver of a
    /// member. `members` documents that position and no `fix` rides,
    /// for the reason its sibling gives.
    #[error("{namespace} is a namespace, not a value. Reach one of its members: {}", .members.join(", "))]
    NamespaceNotAValue {
        /// The namespace as the author wrote it.
        namespace: String,
        /// The members that may be reached, qualified. Both halves this
        /// time — a read may legally name a constant, which is what
        /// separates this list from the one a call is offered.
        members: Vec<String>,
    },

    /// A literal written as the thing being called — `1()`, `'abc'()`,
    /// `null()`.
    ///
    /// The third shape of ECMA-262 11.2.3's TypeError, after
    /// [`ExprError::PropertyNotCallable`] and
    /// [`ExprError::NamespaceNotCallable`], and the only one whose
    /// callee the frontend can type without consulting anything: a
    /// literal is what it is written as.
    ///
    /// It carries no repair, and that is the whole difference from
    /// `PropertyNotCallable`. Dropping the call from `t.length()` leaves
    /// the value the author was after; dropping it from `1()` leaves the
    /// number 1, which nobody wrote that expression to obtain. Offering
    /// it would be inventing an intention.
    ///
    /// The rule stops at literals deliberately. `(1 + 2)()` is a call on
    /// something this datamodel also knows is not a function, but
    /// knowing that means inferring a type, and
    /// [`crate::ecmascript`] has no inference pass between its AST and
    /// its emitter — by design, because the W3C datamodel is untyped and
    /// the engine underneath is too.
    #[error("{what} is not a function")]
    LiteralNotCallable {
        /// The literal as the message names it: `the number literal`,
        /// `the literal null or undefined`.
        what: String,
        /// The literal as the author wrote it, which the wire reports as
        /// `actual` (SCE_ERROR_CONTRACT §3.1.1): a number in its source
        /// spelling, `true` or `false`. `None` where the AST does not keep
        /// the spelling — a string's escapes are decoded, `null` and
        /// `undefined` are one node — or no single token is the literal.
        observed: Option<String>,
    },

    /// A free identifier nothing declares — `conut + 1` where the
    /// document declares `count`.
    ///
    /// Separate from [`ExprError::UnsupportedBuiltin`] because the
    /// repair comes from somewhere else. An unsupported builtin is a
    /// name the *language* has and this datamodel lacks, so the answer
    /// is SCE's vocabulary; an unknown identifier is a name *nothing*
    /// has, so the answer is the document's own declarations — the
    /// author either misspelled one or has yet to write the `<data>`
    /// that declares it. `candidates` carries the near misses and is
    /// empty when there are none, which is the honest shape for "no
    /// local edit repairs this".
    #[error("{name} is not declared by this document{}", crate::forge::error::did_you_mean(.candidates))]
    UnknownIdentifier {
        name: String,
        candidates: Vec<String>,
    },

    /// A name read for its value that is the `id` of an inline kind the
    /// document declares — `cond="canEnterProgramming"` beside
    /// `<data id="canEnterProgramming" sce:kind="condition">`.
    ///
    /// Separate from [`ExprError::UnknownIdentifier`] because the name IS
    /// declared, and the repair is not a spelling: an inline kind is an
    /// artifact the host imports and calls, not a value of the datamodel
    /// (SCE_FORGE.md section 3.4, "Kind Reference Resolution";
    /// docs/adr/0106, item #102). Told as "not declared", it sent the author
    /// to declare a name that already was.
    #[error(
        "{name} is the id of an inline {kind}, which is an artifact the host binds and calls, \
         not a value of this document's datamodel"
    )]
    InlineKindIsNoValue {
        name: String,
        /// The inline kind's `sce:kind`, as written.
        kind: &'static str,
    },

    /// `<alias>.<name>` where `<alias>` is an imported enum that declares no
    /// variant `<name>` — `Mode.RUN` against an enum declaring `RUN_BATCH`.
    ///
    /// Separate from [`ExprError::UnknownIdentifier`] because the repair
    /// comes from somewhere else again: not the document's declarations but
    /// the IMPORTED enum's, which is a closed set the author can be shown in
    /// full. `declared` is that set; the prose adds its near misses, which
    /// are deliberately none when nothing is close — `RUN` is not offered
    /// `RUN_BATCH`, because choosing which mode is the specification's call,
    /// not a spelling correction.
    ///
    /// ⚠ The near misses are DERIVED, not stored. A stored copy made this
    /// variant the largest in `ExprError` and pushed every
    /// `Result<_, Located<ForgeError>>` in the crate over clippy's
    /// `result_large_err` bound — for a value `name` and `declared` already
    /// determine.
    #[error(
        "{alias}.{name} is not a variant of {alias} (declared: {}){}",
        .declared.join(", "),
        crate::forge::error::did_you_mean(&crate::near_miss::near_misses(
            .name,
            .declared.iter().map(String::as_str),
        ))
    )]
    UnknownEnumVariant {
        alias: String,
        name: String,
        declared: Vec<String>,
    },

    /// `<record>.<member>` where `<record>`'s members are known and
    /// `<member>` is none of them — `frame.msgIdd` against a codec whose
    /// fields are `length`, `msgId` and `payload`.
    ///
    /// The member twin of [`ExprError::UnknownEnumVariant`]: `declared` is
    /// the record's whole member set — the fields and methods registered
    /// for it — shown in full because it is closed, with the near misses
    /// derived for the prose. Only a [`crate::forge::types::RecordShape::Closed`]
    /// record is judged; an open one's members belong to a pass that knows
    /// them.
    ///
    /// ⚠ Nothing refused this before. The only member check ran on
    /// algorithms, where an import's alias is not a value, so a misspelled
    /// field of an import in a procedure, or of a bounded-collection item,
    /// reached the generated code (measured 2026-09-21).
    #[error(
        "{record}.{member} is not a member of {record}{} (declared: {}){}",
        .left_out.as_ref().map(|why| format!(", since {why}")).unwrap_or_default(),
        crate::forge::error::joined_or_none(.declared),
        crate::forge::error::did_you_mean(&crate::near_miss::near_misses(
            .member,
            .declared.iter().map(String::as_str),
        ))
    )]
    UnknownMember {
        record: String,
        member: String,
        declared: Vec<String>,
        /// Why the record has no such member, where it is the record view of a
        /// codec whose encoding derives the member's value
        /// ([`crate::forge::record_view::left_out`]). Prose alone: the
        /// candidates and the id are those of any other unknown member. A boxed
        /// text, so the error stays of a size a `Result` carries.
        left_out: Option<Box<str>>,
    },

    /// `<name>.<member>` where `<name>` is a declared value rather than a
    /// record — `x.foo` with `x` a `uint8` input.
    ///
    /// Separate from [`ExprError::UnknownIdentifier`] because the name IS
    /// declared; what is wrong is asking it for a member at all. Only a
    /// record has members (a stateful import, `_event`, an item of a
    /// bounded collection); every other declaration is a value, and no
    /// member spelling repairs that — `len(x)` is a call, not `x.length` —
    /// so the record carries no fix.
    ///
    /// `ty` is the declaration's `sce:type` when inference knows it, and
    /// absent for an enum-typed value or a const, whose type this layer
    /// does not carry.
    #[error(
        "{name} has no members{}, so {name}.{member} names nothing",
        .ty.map_or_else(String::new, |t| format!(" (it is declared {t})"))
    )]
    MemberOfNonRecord {
        name: String,
        member: String,
        ty: Option<&'static str>,
    },

    /// `<x>.value` where the build has not proven the optional value `<x>`
    /// present (docs/adr/0055, section 3): no test that proves it holds where
    /// the read stands, or `<x>` is no subject a test can prove — an element
    /// read by its index, the value of a call.
    ///
    /// There is no read that can fail: a value is read out of an optional one
    /// only where it is proven present, so no backend has a run-time path for
    /// reading an absent value. Refused when the document is checked, at the
    /// read. The record carries no fix: the repair is the author's choice
    /// between a test around the read and a read with a default.
    ///
    /// A record and a JSON object of no schema are no operands, so `??` takes
    /// neither: the repair named for one is the test alone (`beside_a_test`).
    #[error(
        "{read} reads the value of {optional}, which may be absent here: test it \
         first (`{optional} !== null` around the read){}",
        beside_a_test(.optional, *.elem)
    )]
    OptionalReadUnproven {
        /// The optional value read, as the subject a test would name, or as
        /// written where it is no subject.
        optional: String,
        /// The read as written (`due.value`).
        read: String,
        /// What the optional value holds, which decides whether a default reads
        /// it.
        elem: OptionalElem,
    },

    /// `<s>.<field>` where `<s>` is a union and the build has not proven it in
    /// cases that each declare `<field>` with one type (docs/adr/0092, section
    /// 6.1): no test of its tag that leaves only such cases holds where the read
    /// stands, or `<s>` is no subject a test can name (an element read by its
    /// index). A write of the field is held to the same rule.
    ///
    /// The tag is always readable, and a case's field is read only where its
    /// case is proven, so no backend has a run-time path for reading a field of
    /// a case the value is not in. Refused when the document is checked, at the
    /// read. No fix: which case to test for is the author's choice.
    ///
    /// Boxed, as [`ForgeError::Validation`] is: its four parts would make it
    /// the largest variant and every `Result<_, Refusal>` of the crate larger
    /// with it.
    #[error(transparent)]
    UnionReadUnproven(Box<UnionReadUnproven>),

    /// Loose equality (`==` / `!=`) instead of strict.
    #[error("loose {operator} is not permitted in Extended SCXML. Use {strict} instead.")]
    StrictEquality {
        operator: &'static str,
        strict: &'static str,
    },

    /// Parser failure: unexpected or mismatched token.
    #[error("expected {expected}, got '{got}'")]
    ParseMismatch { expected: String, got: String },

    /// Parser failure: trailing or unexpected token.
    #[error("unexpected token: '{token}'")]
    UnexpectedToken { token: String },

    /// Assignment target is not a legal lvalue.
    ///
    /// Single-quoted like every sibling in this enum rather than
    /// `{location:?}`: the message travels inside the generated artifact
    /// as a Lua string literal held by a string literal of the target
    /// language, and a double quote has to survive both escapings intact
    /// for a reader — or for `ecmascript_acceptance_parity`, which joins
    /// the two sides on this text — to see the whole sentence.
    #[error("assign location '{location}' is not an lvalue: {detail}")]
    InvalidLvalue { location: String, detail: String },

    /// Type coercion failure in a language emitter (Rust, Go).
    ///
    /// `observed` is the operand as the author wrote it — the literal that
    /// cannot be promoted — and is what the wire reports as `actual`.
    ///
    /// ⚠ `actual` used to be `lang`: the name of the backend, which is an
    /// argument of the invocation and occurs in no document, so a consumer
    /// told to find it on the row found nothing (SCE_ERROR_CONTRACT §2.1).
    /// The backend is the message's to name.
    #[error("cannot coerce {lang} expression: {detail}")]
    TypeCoercion {
        lang: &'static str,
        detail: String,
        observed: Option<String>,
    },

    /// A value of one kind where the place it flows into — an output, a
    /// local, a returned value, a condition, a parameter — declares
    /// another. Extended SCXML is typed and admits no implicit coercion
    /// (SCE_FORGE.md, Expression Language), so a `bool` is not a number, a
    /// number is not a `bool`, and a real is not an integer. Which values
    /// stand where is `expr::slot_admits`.
    ///
    /// `observed` is the value as the author wrote it, which the wire
    /// reports as `actual`.
    ///
    /// ⚠ Nothing judged this before 2026-09-24: a comparison assigned to a
    /// `uint16` local, and a comparison as a `float64` output, generated on
    /// every backend and compiled only where the target language converts
    /// on its own.
    #[error("{got} where {expected} is expected: Extended SCXML admits no implicit coercion")]
    TypeMismatch {
        expected: String,
        got: String,
        observed: Option<String>,
    },

    /// A call of a function the document registered — an imported
    /// algorithm, transform, condition, lookup or interpolation, a
    /// `<sce:helper>`, a stateful import's method — with more or fewer
    /// arguments than it takes.
    ///
    /// ⚠ Nothing counted them before 2026-09-24: an imported two-parameter
    /// algorithm called with one argument generated on every backend, and
    /// only the target language's compiler refused it.
    #[error("{callee} takes {expected} argument(s), not {actual}")]
    ArgumentCount {
        callee: String,
        expected: usize,
        actual: usize,
    },

    /// An integer literal the type it takes cannot hold — the type of the
    /// place it lands in, of the operand it meets, or of the parameter it is
    /// passed to. A leading minus belongs to the literal: `-128` fits an
    /// `int8`, and `-1` fits no unsigned type.
    ///
    /// `literal` is the literal as the author wrote it, which the wire
    /// reports as `actual`; `min` and `max` bound the type.
    ///
    /// ⚠ Nothing judged this before 2026-09-24: `300` as a `uint8` local's
    /// initial value generated on every backend; rustc and `go build`
    /// refused it, C, C++ and Kotlin made it 44, and Python kept 300.
    #[error("{literal} does not fit in {ty}, which holds {min} to {max}")]
    LiteralOutOfRange {
        literal: String,
        ty: String,
        min: String,
        max: String,
    },

    /// A value of a decimal that would be rounded, or would lose its integer
    /// digits, where the document declares no rounding
    /// (`expression/decimal-rounding-undeclared`, docs/adr/0162, D3 and D4): a
    /// quotient, a product past 38 fraction digits, a store of more fraction
    /// digits than its place has, a real stored as a decimal, and a rounding
    /// whose scale is no literal. `what` says which, and `names` is the operation
    /// that declares one, which the wire reports as `expected`.
    #[error("{what}: no rounding is declared here, and `{names}` declares one")]
    DecimalRoundingUndeclared {
        what: String,
        names: String,
        observed: Option<String>,
    },

    /// A regular expression a document writes that is not an I-Regexp
    /// (`expression/invalid-regexp`, docs/adr/0149, D2, item 1): RFC 9485's
    /// grammar stops at the byte `offset` of its text, where it found what
    /// `reason` says. `regexp` is the text, which the wire reports as
    /// `actual`.
    #[error(
        "the regular expression `{regexp}` is not an I-Regexp: RFC 9485's grammar stops at \
         byte {offset} of it, at {reason}"
    )]
    InvalidRegexp {
        regexp: String,
        offset: usize,
        reason: &'static str,
    },

    /// A regular expression a document writes whose Thompson's automaton has
    /// more states than the named bound `regexp_nfa_states`
    /// (`expression/regexp-too-large`, docs/adr/0149, D2, item 2): `states`
    /// is the automaton's count, read from the expression without building
    /// it, and `bound` the bound the build was held to, which the wire
    /// reports as `expected`.
    #[error(
        "the regular expression `{regexp}` is built into an automaton of {states} states, past \
         the bound `regexp_nfa_states` of {bound}; `sce-codegen --limit regexp_nfa_states=N` \
         moves it"
    )]
    RegexpTooLarge {
        regexp: String,
        states: u64,
        bound: usize,
    },

    /// A facility of a text on a lane that does not serve it
    /// (`codegen/text-facility-not-served`, docs/adr/0149, D6): a test of a
    /// text against a regular language, a normal form of one, a byte of one
    /// read at an index, a regular expression an algorithm makes of one.
    ///
    /// The refusal of one lane and never of the document, which another lane
    /// generates (SCE_ERROR_CONTRACT.md §10.3.1), so it is no
    /// [`ExprError::UnsupportedConstruct`], which every lane refuses alike.
    ///
    /// Boxed, as [`ExprError::UnionReadUnproven`] is.
    #[error(transparent)]
    TextFacilityNotServed(Box<TextFacilityNotServed>),

    /// A conditional expression the Go emitter cannot give a result type.
    /// Go lowers `c ? a : b` to a typed function literal, so it needs a type
    /// it can spell; neither the slot the value flows into nor the
    /// expression itself supplied one (an opaque member access, or untyped
    /// literals flowing into an untyped slot).
    #[error(
        "cannot lower this conditional expression to Go: neither the value it flows into nor its branches have a type Go can name"
    )]
    GoTernary,
}

/// The facility of a text [`ExprError::TextFacilityNotServed`] and
/// [`GenerateError::CodegenTextFacilityNotServed`] refuse: what it is, the lane that does not serve it and those that do.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{facility}, on the {lane} lane: the lanes that serve it are {} ({record})",
    .served.join(", ")
)]
pub struct TextFacilityNotServed {
    /// The facility, as the refusal names it.
    pub facility: String,
    /// The lane the document was generated or lowered for.
    pub lane: &'static str,
    /// The lanes that serve the facility.
    pub served: Vec<&'static str>,
    /// The record that says which lanes serve it (`docs/adr/0149, D6`).
    pub record: &'static str,
    /// The name the author wrote for the facility, which the wire reports as
    /// `actual`; `None` for a read, which no one name stands for.
    pub observed: Option<String>,
}

/// The read [`ExprError::UnionReadUnproven`] refuses (docs/adr/0092, section
/// 6.1): the read as written, the union, the cases that declare the field and
/// the test that proves one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{read} reads a field of the union `{union}` that the case(s) {} declare, where the \
     build has not proven the union in cases that each declare it with one type: test \
     its tag first (`{test}` around the read)",
    .declaring.join(", ")
)]
pub struct UnionReadUnproven {
    /// The read as written (`when.count`).
    pub read: String,
    /// The alias the union is named by.
    pub union: String,
    /// The cases whose records declare the field, in the enum's order.
    pub declaring: Vec<String>,
    /// The test that proves one of them, as the author would write it.
    pub test: String,
}

impl ExprError {
    /// `self`, raised at `span` of the expression the pipeline was handed.
    pub fn at(self, span: Option<std::ops::Range<usize>>) -> Spanned<ExprError> {
        Spanned { error: self, span }
    }

    /// Whether what `self` refuses is a name: an identifier, the path of a member
    /// read or the name a call is made by. The record of one reports the name
    /// alone, so an editor marks what is to be written another way; the record of
    /// a value reports the operand as it is written, its parentheses with it
    /// ([`crate::forge::expression_site::ExpressionSite::place`]).
    pub(crate) fn refuses_a_name(&self) -> bool {
        match self {
            ExprError::UnsupportedBuiltin { .. }
            | ExprError::PropertyNotCallable { .. }
            | ExprError::NamespaceNotCallable { .. }
            | ExprError::NamespaceNotAValue { .. }
            | ExprError::UnknownIdentifier { .. }
            | ExprError::InlineKindIsNoValue { .. }
            | ExprError::UnknownEnumVariant { .. }
            | ExprError::UnknownMember { .. }
            | ExprError::MemberOfNonRecord { .. }
            | ExprError::OptionalReadUnproven { .. }
            | ExprError::UnionReadUnproven(_)
            | ExprError::ArgumentCount { .. } => true,
            ExprError::Empty { .. }
            | ExprError::Lex { .. }
            | ExprError::UnsupportedStringEscape { .. }
            | ExprError::UnsupportedConstruct { .. }
            | ExprError::LiteralNotCallable { .. }
            | ExprError::StrictEquality { .. }
            | ExprError::ParseMismatch { .. }
            | ExprError::UnexpectedToken { .. }
            | ExprError::InvalidLvalue { .. }
            | ExprError::TypeCoercion { .. }
            | ExprError::TypeMismatch { .. }
            | ExprError::LiteralOutOfRange { .. }
            | ExprError::DecimalRoundingUndeclared { .. }
            | ExprError::InvalidRegexp { .. }
            | ExprError::RegexpTooLarge { .. }
            | ExprError::TooDeep
            | ExprError::GoTernary => false,
            // The name of the call; a read, such as a byte of a text, has none.
            ExprError::TextFacilityNotServed(refused) => refused.observed.is_some(),
        }
    }
}

/// A refusal, and the range of the expression it was raised at — the node
/// or token the pipeline was judging when it refused.
///
/// The expression pipeline's [`Located`], one stage in. A span names no row
/// by itself: it indexes the expression the pipeline was handed, TRIMMED —
/// how every entry point hands it to the parser — and only a caller holding
/// the attribute that expression was read from can turn it into the row,
/// the column and the text as the document spells it
/// ([`crate::forge::expression_site::ExpressionSite::place`]).
///
/// ⚠ A wrapper, NOT an [`ExprError`] variant. `ExprError`'s variants are
/// the frontend's failure alphabet, each mapped to a `DiagnosticCode` of its
/// own, and a decision was taken on that bijection
/// (`docs/SCE_LUA_TRANSLATION_SEAM.md`, the error channel): an FFI carries
/// the code because the code distinguishes every failure. A variant that
/// only says WHERE would be a member of the alphabet that is no failure —
/// the first version of this was one, and the ledger holding that document
/// to the tree refused it.
///
/// ⚠⚠ Before any of this, the pipeline knew which token it refused and said
/// nothing about where it was: a lowering refusal reached the wire with a
/// file and no row, though the model had kept every expression attribute as
/// written, row and column included (measured 2026-09-23).
#[derive(Debug)]
pub struct Spanned<E> {
    pub error: E,
    /// `None` where no one range is the fault — an empty expression.
    pub span: Option<std::ops::Range<usize>>,
}

/// A refusal no range was attached to — a helper that judges no node.
impl<E> From<E> for Spanned<E> {
    fn from(error: E) -> Self {
        Spanned { error, span: None }
    }
}

impl<E: std::fmt::Display> std::fmt::Display for Spanned<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Where is the location's business; the sentence is the refusal's.
        self.error.fmt(f)
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Spanned<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// The trailing clause of an "unknown name" message, or nothing when
/// there is no near miss to offer.
///
/// A free function rather than an inline format expression because
/// `Display` is what `SingleDiagnostic` reads for the record's
/// `message`, so the empty case has to produce a sentence that ends
/// cleanly — "Var1 is not declared by this document." — rather than a
/// dangling "Did you mean: ".
pub fn did_you_mean(candidates: &[String]) -> String {
    if candidates.is_empty() {
        return String::new();
    }
    format!(". Did you mean: {}?", candidates.join(", "))
}

/// A candidate list as a message lists it inline: the names joined, or
/// `<none>` when there are none, so "(closest matches: )" never reaches
/// a reader.
///
/// ⚠ ONE rendering, read from the list itself. Variants used to carry a
/// second field holding this string, joined at each raise site — two
/// copies of one list, free to disagree, and each empty case spelled by
/// whoever raised it (one site wrote `<no close matches>`, the rest wrote
/// nothing at all).
pub fn joined_or_none(candidates: &[String]) -> String {
    if candidates.is_empty() {
        return "<none>".to_string();
    }
    candidates.join(", ")
}

/// The message of [`ValidationError::FeatureUndeclared`]: a name the model
/// lacks, or a document that imports no model.
fn feature_undeclared_message(feature: &str, model: Option<&str>) -> String {
    match model {
        Some(model) => format!(
            "the condition names feature '{feature}', which the feature model '{model}' does \
             not declare"
        ),
        None => format!(
            "the condition names feature '{feature}', and this document imports no feature \
             model — import one with <sce:import kind=\"feature-model\">"
        ),
    }
}

/// The configuration of a [`ValidationError::FeatureGateEscapes`] witness, as
/// the end of its sentence.
fn witness_phrase(witness: &[String]) -> String {
    match witness {
        [] => "no feature is on".to_string(),
        [one] => format!("only the feature {one} is on"),
        many => format!("only the features {} are on", many.join(", ")),
    }
}

/// The message one record of [`ValidationError::UnreadSceAttributes`]
/// carries — the same words whether the list fans out or is summarised.
pub fn unread_sce_message(unread: &crate::read_ledger::Unread) -> String {
    format!(
        "{} on <{}> is not read by SCE: nothing gives it a meaning on this element. \
         Remove it, or move it to an element that takes it (docs/SCE_ACCEPTED_SUBSET.md \
         lists which)",
        unread.attribute, unread.element
    )
}

/// The message one record of [`ValidationError::UnknownScxmlAttributes`]
/// carries — the same words whether the list fans out or is summarised: what
/// the element takes, the nearest spelling, and the repair for a mistake
/// whose shape is known.
pub fn unknown_scxml_message(unknown: &crate::scxml_attributes::NotAnScxmlAttribute) -> String {
    let takes = if unknown.takes.is_empty() {
        "no attributes".to_string()
    } else {
        unknown.takes.join(", ")
    };
    let mut message = format!(
        "{} is not an attribute of <{}> in SCXML (it takes {takes}); a parser that read the \
         document and ignored it would build something other than what it says",
        unknown.attribute, unknown.element
    );
    if !unknown.near.is_empty() {
        message.push_str(&format!("; did you mean {}", unknown.near.join(" or ")));
    }
    if let Some(hint) = unknown.hint {
        message.push_str(&format!(": {hint}"));
    }
    message
}

/// The one-line message of [`ValidationError::UnknownScxmlAttributes`] as a
/// whole: the first record's, and how many follow it.
fn unknown_scxml_summary(unknown: &[crate::scxml_attributes::NotAnScxmlAttribute]) -> String {
    match unknown {
        [] => "no unknown SCXML attribute".to_string(),
        [only] => unknown_scxml_message(only),
        [first, rest @ ..] => format!(
            "{} (and {} more unknown SCXML attribute(s))",
            unknown_scxml_message(first),
            rest.len()
        ),
    }
}

/// The one-line message of [`ValidationError::UnreadSceAttributes`] as a
/// whole: the first record's, and how many follow it.
fn unread_sce_summary(unread: &[crate::read_ledger::Unread]) -> String {
    match unread {
        [] => "no unread sce: attribute".to_string(),
        [only] => unread_sce_message(only),
        [first, rest @ ..] => format!(
            "{} (and {} more unread sce: attribute(s))",
            unread_sce_message(first),
            rest.len()
        ),
    }
}

/// The lanes of [`GenerateError::CodegenStandardHostTypeNotServed`] and of
/// [`GenerateError::CodegenTextCodecNotServed`] by their wire names, in the
/// table's order.
fn lane_names(lanes: &[crate::forge::standard_host::HostLane]) -> String {
    lanes
        .iter()
        .map(|lane| lane.wire_name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What of a document a lane's reference host does not serve, as
/// [`GenerateError::CodegenStandardHostTypeNotServed`] says it. Its names of the
/// standard library are borrowed from the tables that hold them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotServed {
    /// An `<invoke>` of the operation `invoke_type` (docs/adr/0107, D8).
    Operation {
        invoke_id: String,
        invoke_type: &'static str,
    },
    /// The standard record `document`, which the values of the import `alias`
    /// may hold at any depth (docs/adr/0153, D9).
    Record {
        alias: String,
        document: &'static str,
    },
}

impl std::fmt::Display for NotServed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Operation {
                invoke_id,
                invoke_type,
            } => write!(
                f,
                "<invoke id=\"{invoke_id}\"> runs the standard host type '{invoke_type}'"
            ),
            Self::Record { alias, document } => write!(
                f,
                "<sce:import as=\"{alias}\"> reaches the standard record '{document}'"
            ),
        }
    }
}

/// Where a Rust machine keeps its collections, as
/// [`GenerateError::CodegenInlineValueOverStackBudget`] says it.
fn collections_kept(inline: bool) -> &'static str {
    if inline {
        "in itself (`Inline`)"
    } else {
        "on the heap (`Heap`)"
    }
}

/// What repairs a payload past the stack, as
/// [`GenerateError::CodegenInlineValueOverStackBudget`] says it: for a machine
/// that keeps its collections in itself first the line that moves them to the
/// heap, whole, since a `platform:` that leaves out its `os` is refused in its
/// turn; for one that keeps them there already, what is left.
fn stack_repairs(inline: bool) -> &'static str {
    if inline {
        "Keep its collections on the heap (in deploy.yaml the line `platform: { class: ap, os: \
         linux }` of the machine, `os` the system it runs on; `--platform-class ap`; or \
         `compile_scxml_for_class(.., PlatformClass::Ap)` in a build script), lower the bounds \
         it holds, or state the stack its threads are given (`platform.stack_budget`)"
    } else {
        "Lower the bounds it holds, or state the stack its threads are given \
         (`platform.stack_budget`)"
    }
}

/// The message of [`GenerateError::CodegenStandardHostBoundRelation`]: the
/// `<invoke>`, the two bounds by their names and the numbers the build gave
/// them, why one is held to the other, and the `--limit` that repairs the
/// build: the least number the object's bound takes, or, past the object's
/// ceiling, the ceiling, or the most the content's bound may be when no object
/// under the ceiling holds it.
fn bound_relation_message(
    invoke_id: &str,
    invoke_type: &str,
    relation: &crate::forge::standard_host::BoundRelation,
    content: u32,
    object: u32,
) -> String {
    let least = relation.least_object(content);
    let held = format!(
        "<invoke id=\"{invoke_id}\"> runs the standard host type '{invoke_type}', which this \
         build serves at {content} bytes under `{}` and {object} under `{}`: {}",
        relation.content, relation.object, relation.reason
    );
    match relation.ceiling {
        Some(ceiling) if least > u64::from(ceiling) => format!(
            "{held}, and `{}` is at most {ceiling}, so `{}` is at most {}; build with \
             --limit {}={} or less",
            relation.object,
            relation.content,
            u64::from(ceiling) - u64::from(relation.overhead),
            relation.content,
            u64::from(ceiling) - u64::from(relation.overhead)
        ),
        Some(ceiling) if object > ceiling => format!(
            "{held}, and `{}` is at most {ceiling}; build with --limit {}={ceiling} or less",
            relation.object, relation.object
        ),
        _ => format!(
            "{held}, so `{}` is at least {least}; build with --limit {}={least} or more",
            relation.object, relation.object
        ),
    }
}

/// The message of [`GenerateError::ExternUnused`]: the name as given, and the
/// documents the build imports, which are the names a mapping can give.
fn extern_unused_message(document: &str, imported: &[String]) -> String {
    let held = if imported.is_empty() {
        "it imports no document".to_string()
    } else {
        format!("the documents it imports are {}", imported.join(", "))
    };
    format!(
        "the build names where the unit of '{document}' lives (--extern), and no document of \
         the build imports '{document}': {held}; remove the mapping or name a document the \
         build imports (docs/adr/0174, D3)"
    )
}

/// The message of [`GenerateError::CodegenInlineDecodeCodecNotInSet`]: the
/// name as given, the list it was given in, and the codecs the set holds,
/// which are the names a build can give.
fn inline_decode_codec_message(
    codec: &str,
    set: &[String],
    list: &crate::forge::body_reads::BuildCodecList,
) -> String {
    let held = if set.is_empty() {
        "it holds no codec".to_string()
    } else {
        format!("its codecs are {}", set.join(", "))
    };
    format!(
        "the build names the codec '{codec}' {} ({}), and no codec of the set being \
         generated is named so: {held}",
        list.purpose(),
        list.flag()
    )
}

/// The message of [`ValidationError::ExactlyOneAttribute`]: which attributes
/// the element takes one of, and whether it carries none or one too many.
fn atomic_width_contradiction_message(
    queue_name: &str,
    target: &str,
    stated: u32,
    known: u32,
    platform_may_offer_fewer: bool,
) -> String {
    let (rule, repair) = if platform_may_offer_fewer {
        (
            "a platform can offer fewer atomics than its hardware has, never more".to_string(),
            format!("state a platform.atomic_rmw_width of {known} or less, or correct the target"),
        )
    } else {
        (
            "the target's atomics decide which queue rows it can have, and two statements of them that differ cannot both hold".to_string(),
            "remove platform.atomic_rmw_width, which the target already says, or correct the target".to_string(),
        )
    };
    format!(
        "queue '{queue_name}': the deploy states platform.atomic_rmw_width {stated} for a target `{target}` whose widest read-modify-write atomic is {known} bits (what rustc reports of it). \
         SCE Protocol-Synthesis RFC §5.P: {rule}. \
         Repair: {repair}."
    )
}

/// The variants of an enum as [`ValidationError::EnumValueNotDeclared`]
/// names them, `name=value` in declaration order.
fn declared_variants(variants: &[(String, i128)]) -> String {
    variants
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The sentence of [`ValidationError::AttributeRuleViolated`]: the value as
/// written when one breaks the rule, and what breaks it alone when none does.
fn attribute_rule_message(element: &str, attr: &str, value: &str, rule: &str) -> String {
    if value.is_empty() {
        format!("{element}: invalid {attr} (expected: {rule})")
    } else {
        format!("{element}: invalid {attr} value '{value}' (expected: {rule})")
    }
}

fn exactly_one_attribute_message(
    element: &str,
    alternatives: &[String],
    extra: Option<&str>,
) -> String {
    let one_of = alternatives.join(", ");
    match extra {
        None => format!("{element}: takes exactly one of {one_of}, and carries none"),
        Some(extra) => {
            format!("{element}: takes exactly one of {one_of}, and '{extra}' is one too many")
        }
    }
}

/// The sentence of [`ValidationError::CodecFormatSuperseded`]: what the document
/// declares, what format 2 is, and the rewrite — the types format 2 spells for
/// each entry — with the command that prints the document so rewritten.
fn codec_format_superseded_message(
    declared: Option<&str>,
    entries: &[crate::forge::codec_format::EntryRewrite],
) -> String {
    let written = match declared {
        Some(value) => format!("it declares sce:codec-format=\"{value}\""),
        None => "it declares no sce:codec-format".to_string(),
    };
    let types = if entries.is_empty() {
        String::new()
    } else {
        let rows: Vec<String> = entries
            .iter()
            .map(|e| format!("{}: {}", e.id, e.sce_type))
            .collect();
        format!(", and write the entries' types as {}", rows.join(", "))
    };
    format!(
        "this codec document is written in codec format 1 ({written}), which is refused and \
         never read: format 2 writes an entry that must be present as its bare type and one \
         that may be absent as optional<T>, and has no sce:required. Rewrite it: declare \
         sce:codec-format=\"2\" on the root{types}, and remove every sce:required; \
         `sce-codegen codec-format <document>` prints the document so rewritten"
    )
}

// ── Stage 5: Cross-file import resolution ──────────────────────

/// Errors from `<sce:import>` validation and enrichment.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The imported file does not exist at the resolved path.
    #[error("<sce:import src=\"{src}\">: file not found (searched: {searched})")]
    FileNotFound { src: String, searched: String },

    /// The declared kind on `<sce:import>` doesn't match the file's actual kind.
    #[error(
        "<sce:import src=\"{src}\" kind=\"{declared}\">: actual kind is '{actual}' (mismatch)"
    )]
    KindMismatch {
        src: String,
        declared: String,
        actual: String,
    },

    /// The imported file is not a forge document.
    #[error("<sce:import src=\"{src}\">: not a forge document (no sce:kind)")]
    NotForge { src: String },

    /// Cannot read the imported file.
    #[error("<sce:import src=\"{src}\">: cannot read: {source}")]
    ReadError { src: String, source: std::io::Error },

    /// docs/adr/0166, D3: a parameter of a generic document left without an
    /// argument where its arguments are written, an import or the command
    /// line (`site`). Every parameter has exactly one, and none is inferred
    /// or defaulted. `sort` is the parameter's (`type`, `bound`,
    /// `algorithm`), `parameter` its name (the record's `actual`),
    /// `document` the generic's.
    ///
    /// Wire code: `type-param/argument-missing`.
    #[error(
        "{site}: the {sort} parameter `{parameter}` of `{document}` has no argument; every \
         parameter takes exactly one, never inferred and never defaulted (docs/adr/0166, D3)"
    )]
    ArgumentMissing {
        site: String,
        sort: String,
        parameter: String,
        document: String,
    },

    /// docs/adr/0166, D3: an argument that names no parameter of the document
    /// it is given to, one given to a document that declares none, or one of
    /// another sort than its parameter. `argument` names it (the record's
    /// `actual`), `reason` which it is.
    ///
    /// Wire code: `type-param/argument-unknown`.
    #[error("{site}: {argument} {reason} (docs/adr/0166, D3)")]
    ArgumentUnknown {
        site: String,
        argument: String,
        reason: String,
    },

    /// docs/adr/0166, D3 and D4: an argument outside its parameter's classes,
    /// a bound below its parameter's `min`, or an algorithm whose signature
    /// does not fit the declared one at the type arguments. `argument` names
    /// it (the record's `actual`), `reason` where it fails.
    ///
    /// Wire code: `type-param/argument-outside-class`.
    #[error("{site}: {argument} {reason} (docs/adr/0166, D3)")]
    ArgumentOutsideClass {
        site: String,
        argument: String,
        reason: String,
    },

    /// docs/adr/0166, D3: imports of one document whose arguments name each
    /// other's aliases in a cycle (a type argument `record:B`, an algorithm
    /// argument `ref="z"`). An instance on it would hold an instance of
    /// itself at every depth, a type of no finite value and an identity of no
    /// end, though the graph of the documents' imports is acyclic. `cycle`
    /// names the aliases in the order each names the next, starting at the
    /// import written first and ending with it again; the first is the
    /// record's `actual`.
    ///
    /// Wire code: `type-param/argument-cycle`.
    #[error(
        "the arguments of the imports {} name each other in a cycle: an instance on it would \
         hold an instance of itself at every depth, and its identity would have no end \
         (docs/adr/0166, D3)",
        .cycle.join(" -> ")
    )]
    ArgumentCycle {
        /// The aliases on the cycle, the first written again at the end.
        /// Length >= 2 by construction.
        cycle: Vec<String>,
    },
}

// ── Stage 6: Dependency manifest ───────────────────────────────

/// Errors from manifest building and topological sort.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// A cycle in the import dependency graph: the documents on one
    /// cycle, by their paths in the directory, in import order, the first
    /// written again at the end (`a.scxml → b.scxml → a.scxml`).
    ///
    /// ⚠ One cycle, not what the sort left: every document that imports a
    /// document on a cycle is left unsorted too, and naming them all as
    /// "among" the cycle sent the author to imports that were not part of
    /// it.
    #[error("circular <sce:import> dependency: {}", .0.join(" → "))]
    CircularDependency(Vec<String>),

    /// Filesystem error during directory scan.
    #[error("{context}: {source}")]
    Io {
        context: String,
        source: std::io::Error,
    },

    /// Two documents of one build set declare the same name.
    ///
    /// A document set is one namespace: a cross-document reference
    /// (`<sce:outbox ref>`, `<sce:framer ref>`, a pool `ref`) resolves by
    /// name, and every generated symbol and artifact derives from it. Two
    /// documents with one name leave a reference with two answers and an
    /// output directory where one document silently overwrites the other.
    /// The record is located at the later document; the earlier one rides
    /// in `related`.
    #[error("document name '{name}' is already declared by {first}")]
    DuplicateDocumentName { name: String, first: String },

    /// Two documents of one build set generate an artifact at one path.
    ///
    /// Distinct names do not rule this out: each kind derives its file
    /// names from the document name by its own rule — a statechart
    /// `machine` writes `machine_sm.rs`, and so does a forge document
    /// named `machine_sm`. Whatever the cause, a run that writes one path
    /// twice has lost one document's output without saying so.
    #[error("artifact '{artifact}' is also generated by {first}, which it would overwrite")]
    ArtifactPathCollision { artifact: String, first: String },

    /// Two documents of one C11 unit write one file-scope identifier
    /// (docs/adr/0213, step 8d).
    ///
    /// C has one namespace for the file-scope names of a program, and the
    /// backend keeps one document's names apart from another's by a prefix
    /// of the document's name, which does not hold them apart: the machine
    /// `sm` writes `SM_STATE_X_0J_MIN_BYTES` for its state `x_0j.min_bytes`,
    /// and so does an enum named `sm_state_x_0j` for its variant
    /// `min_bytes`. Read off the files the unit writes
    /// ([`crate::c_unit_names`]), so only a name both documents write is
    /// refused. The record is located at the later document; the earlier one
    /// rides in `related`.
    /// Boxed, so that every result carrying a manifest error stays small.
    #[error("{0}")]
    CIdentifierCollision(Box<CIdentifierCollision>),

    /// Two chains of one set of codecs whose sites are one number
    /// (docs/adr/0225, D7, sixteenth amendment).
    ///
    /// The site a hook tells its chains apart by is a digest of the chain's
    /// two names, so a codec generated by itself states the number it states
    /// in a set, and two chains may come to one. Refused on every backend
    /// alike, a site of names included, so no document is accepted on one and
    /// refused on another. Producer: [`crate::forge::chain_site::ChainSites`],
    /// for the documents a run walks, for those a document's imports reach and
    /// for the chains of a module of shared bodies. The record is located at the
    /// later chain; the earlier one rides in `related`.
    /// Boxed, so that every result carrying a manifest error stays small.
    #[error("{0}")]
    ChainSiteCollision(Box<ChainSiteCollision>),
}

/// The two chains of one set whose sites are one number
/// ([`ManifestError::ChainSiteCollision`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "the chains '{chain}' and '{first}' of one set have one site number, {number:#010x}, so \
     a hook of the set could not tell the entries of one from the entries of the other: the \
     number is a digest of the codec's name and the chain's id, so rename one of the two \
     chains, or the codec that declares it; no byte on the wire changes"
)]
pub struct ChainSiteCollision {
    /// The number both chains come to.
    pub number: u32,
    /// The later chain, `<codec>.<field>`.
    pub chain: String,
    /// The earlier chain, `<codec>.<field>`.
    pub first: String,
}

/// The two writings of one file-scope identifier of a C11 unit
/// ([`ManifestError::CIdentifierCollision`]).
#[derive(Debug, thiserror::Error)]
#[error(
    "'{identifier}' is {what} of {file}, which {document} generates, and {first_what} of \
     {first_file}, which {first} generates: a program declares a file-scope name of C \
     once, so rename one of the two documents, or the name in it the identifier is \
     spelled from (a state id, an invoke id, a declared name)"
)]
pub struct CIdentifierCollision {
    /// The identifier both documents write.
    pub identifier: String,
    /// The later document, as the set names it.
    pub document: String,
    /// The file of the later document that writes it.
    pub file: String,
    /// What that file declares it as: `a macro`, `a type`.
    pub what: &'static str,
    /// The earlier document.
    pub first: String,
    /// The file of the earlier document that writes it.
    pub first_file: String,
    /// What that file declares it as.
    pub first_what: &'static str,
}

// ── Stage 7: Template rendering ────────────────────────────────

/// The most bytes a [`GenerateError`] takes. It is the `Err` half of every
/// renderer's signature, so its size is paid by every caller on the success path
/// too, and `clippy::result_large_err` refuses it at 128. In this crate that lint
/// reads the largest variant without its tag; the printers stand in a crate above,
/// where it reads the whole type. What a producer takes from a table is therefore
/// borrowed from it here, and a variant past the bound boxes a field.
const GENERATE_ERROR_BYTES: usize = 120;

const _: () = assert!(std::mem::size_of::<GenerateError>() <= GENERATE_ERROR_BYTES);

/// Errors from Jinja2 template loading and rendering.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    /// Language-specific configuration is missing or invalid.
    #[error("{0}")]
    InvalidConfig(String),

    /// Template directory not found or template load failure.
    #[error("template load error: {0}")]
    TemplateLoad(String),

    /// Template rendering failure.
    #[error("template render error: {0}")]
    TemplateRender(String),

    /// SCXML construct exists in the model but the requested target
    /// language does not (yet) implement it. Distinct from
    /// `InvalidConfig` because the model itself is well-formed — the
    /// gap is in the codegen backend, and the message names both the
    /// feature and the language so the operator can pick a different
    /// `--lang` or wait on backend support.
    ///
    /// `at` is where the refused construct was written, when the
    /// refusal knows — `SCE_ERROR_CONTRACT.md` §2.1.2. It is optional
    /// rather than required because this one variant answers two
    /// shapes of question and only one of them has a position: a
    /// document construct the target cannot lower (a `cpp:` guard, a
    /// mesh-rpc `<invoke>`) is written at a row, while a gap in SCE's
    /// own coverage (a per-kind template the backend never shipped) is
    /// not written anywhere.
    ///
    /// ⚠ Optional, and NOT two variants. Splitting it would need a
    /// line between "the document is wrong" and "SCE does not cover
    /// it", and that line does not survive its own first case: a
    /// mesh-rpc `<invoke>` compiled for Rust is a legal document AND a
    /// coverage gap AND has a row. A taxonomy bought to avoid an
    /// `Option` would be false about the very cases it sorts.
    #[error("feature unsupported in this language: {detail}")]
    UnsupportedFeature {
        detail: String,
        at: Option<SourceLocation>,
    },

    /// A document declares an output that carries the source hash of the
    /// run that generates it — its transition table (SCE Accepted Subset
    /// §2.20) or its transition function (§2.21) — and the route it was
    /// handed to has no source hash to give it: the library entry points,
    /// which write no drift-headed file, and a set compile its caller gave
    /// none. Refused rather than returned as a machine without the output
    /// the document asked for.
    ///
    /// Not [`Self::UnsupportedFeature`]: nothing here is missing from a
    /// language, and the same document generates on another route.
    /// `declarations` is what the document wrote (`sce:transition-function
    /// ="emit"`, both joined when both are written); `route` names the
    /// entry the caller took. `at` is the document's root, which carries
    /// the declarations.
    #[error(
        "the document declares {declarations}, whose output carries the source hash of the \
         run that generates it, which {route} cannot supply; generate the document with \
         `sce-codegen generate` or `sce-codegen orchestrate`"
    )]
    SourceHashUnavailable {
        declarations: String,
        route: String,
        at: Option<SourceLocation>,
    },

    /// A document carries an in-line child (written in `<content>`, or a
    /// standard statechart named by `src`), whose machine is a file of its own
    /// written beside the parent's, and the entry point it was handed to
    /// returns the source of one machine. Refused rather than returned as the
    /// parent alone, whose code names the child's file.
    ///
    /// Not [`Self::SourceHashUnavailable`]: no value is missing from the
    /// route, its result has no place for a second file. `child` is the
    /// child's stem, the name the parent's machine starts it by; `entry` names
    /// the entry the caller took, and `carrying_entry` the entry that takes the
    /// same input and returns every file. `at` is the `<invoke>` that starts
    /// the child.
    #[error(
        "the document carries the in-line child `{child}`, whose machine is a file of its own \
         beside the parent's, and `{entry}` returns the parent's source alone; compile the \
         document with `{carrying_entry}`, which returns every file"
    )]
    InlineChildUnreturnable {
        child: String,
        entry: String,
        carrying_entry: String,
        at: Option<SourceLocation>,
    },

    /// docs/adr/0114, D1: a document starts locally a child (`<invoke
    /// type="scxml">`, or a candidate of a hybrid one) that says facts into an
    /// event journal, itself or through a child of its own. A child's entries
    /// are its own engine's, which no host core's write of a checkpoint takes,
    /// so they would be said and never kept: only the session of a keyed pool
    /// says facts. `child` is the child's name, `event` the event of its first
    /// fact, `at` the `<invoke>` that starts it.
    #[error(
        "the child `{child}` says the fact `{event}` into an event journal (<send \
         type=\"sce:journal\">), and a child's entries are its own engine's, which no host \
         core's write takes: only the session of a keyed pool says facts, so send the fact to \
         the parent and say it there (docs/adr/0114, D1)"
    )]
    JournalFactsInChild {
        child: String,
        event: String,
        at: Option<SourceLocation>,
    },

    /// docs/adr/0174, D3: a build names where the unit of a document lives
    /// (`generate --extern`, a tree's `[extern]`, `ForgeCompileOptions::externs`)
    /// and the document is of a kind no importer refers to by its unit's path:
    /// only an enum, an event schema, an algorithm and a codec are
    /// ([`crate::forge::extern_unit::importable`]). `document` is the name as
    /// the build gives it, `kind` the document's kind.
    #[error(
        "the build names where the unit of '{document}' lives (--extern), and '{document}' is of \
         kind {kind}, whose unit no importer names by its path: only an enum, an event schema, \
         an algorithm and a codec are named so (docs/adr/0174, D3)"
    )]
    ExternNotImportable { document: String, kind: String },

    /// docs/adr/0174, D3: a build names where the unit of a document lives and
    /// no document of the build imports it, so the mapping would do nothing and
    /// a stale one would go unseen. Producer:
    /// [`crate::forge::extern_unit::check_set`], before any document is
    /// generated. `document` is the name as given; `imported` every document
    /// the build imports, by name, in order. No document holds the name, so the
    /// record carries no location.
    #[error("{}", extern_unused_message(.document, .imported))]
    ExternUnused {
        document: String,
        imported: Vec<String>,
    },

    /// docs/adr/0174, D3: a build names, as where the unit of a document lives,
    /// a path the lane cannot spell: a Rust path that does not parse as one, a
    /// header that is not a relative path, a Go import path or a Python module
    /// path that is not one, a Kotlin package other than the one the
    /// document's unit is generated in, a Swift module that is not one
    /// identifier. Refused where it is given
    /// ([`crate::forge::extern_unit::check`]). `why` says what is wrong with
    /// `path`; `language` is the lane's wire name.
    #[error(
        "the build names '{path}' as where the unit of '{document}' lives (--extern), which \
         the {language} lane cannot name a unit by: {why} (docs/adr/0174, D3)"
    )]
    ExternPathMalformed {
        document: String,
        path: String,
        language: String,
        why: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-J-4: an MCU-class kind (link / worker /
    /// buffer-pool / reassembly, or an MCU-only codec sub-feature)
    /// was authored against a language target outside `(rust, c11)`.
    /// MCU-class kinds bottom out on the rust/c11 substrate only;
    /// binding them to cpp/kotlin/go/python has no defined emitter
    /// shape. Producer: the codegen matrix walker in
    /// `forge::codegen_matrix`.
    #[error(
        "MCU-class kind '{kind}' cannot be lowered to language '{language}': \
         only rust and c11 have MCU substrate (SCE Protocol-Synthesis RFC §5.J.4)"
    )]
    CodegenMcuClassKindOnNonMcuLanguage { kind: String, language: String },

    /// SCE Protocol-Synthesis RFC §synth-5-J-5: a generic-class kind expected to
    /// emit on every backend that emits per the parity matrix is missing its
    /// per-kind Jinja2 template for the requested language. Template
    /// absence on an emitting backend is an SCE bug, not a downstream
    /// concern; a backend that emits nothing yet is refused with the same
    /// code for every kind. Producer: the codegen matrix walker in
    /// `forge::codegen_matrix`.
    #[error(
        "generic-class kind '{kind}': template missing for language '{language}' \
         (SCE Protocol-Synthesis RFC §5.J.4 expects every backend that emits to ship one)"
    )]
    CodegenGenericKindBackendEmitMissing { kind: String, language: String },

    /// A statechart that carries feature conditions, generated for a backend
    /// that writes one variant at a time, with no variant named (ADR 0057 §6).
    /// Generating it as written would choose the variant with every feature on
    /// without anyone having chosen it; `--features` names the variant, and
    /// `sce-codegen project` writes it as a plain document.
    #[error(
        "this statechart is written against the feature model '{model}' and carries feature \
         conditions, and the {language} backend generates one variant of it at a time: name \
         the variant with --features"
    )]
    CodegenFeatureSelectionRequired { model: String, language: String },

    /// A machine generated for every build of a product line that is not, for
    /// the build `features`, the machine that build's variant generates on its
    /// own, or a difference between variants that no selector can stand before
    /// (ADR 0057 §9). The generator merged the variants' machines wrongly, or
    /// wrote a construct the merge cannot select; either is the generator's
    /// defect, and the variant generated with `--features` is correct for the
    /// build. `language` is the backend's wire name.
    #[error(
        "the {language} machine generated for every build of the feature model '{model}' is \
         not, with the features [{}] on, the machine that variant generates on its own \
         ({difference}): this is a defect of the generator; generate the variant with --features",
        features.join(", ")
    )]
    CodegenFeatureLiftingMismatch {
        model: String,
        language: String,
        features: Vec<String>,
        difference: String,
    },

    /// A machine runs an `<invoke>` of a standard host type
    /// (docs/SCE_HOST_FEATURES.md) whose entry in the table of standard types
    /// does not list the lane the machine is written for among the lanes
    /// whose reference host serves it (docs/adr/0107, D8): a backend's
    /// generated machine, or the document lowered for the Interpreter.
    /// Writing it would give the lane a machine whose request no host of that
    /// lane answers. Producer:
    /// [`crate::forge::standard_host::refuse_unserved`], asked where a machine
    /// is written for a lane. `what` and `served_by` name the table's own,
    /// `served_by` in its order; `at` is the `<invoke>`. A lane that holds no
    /// blob refuses a machine, or a document generated by itself, whose types
    /// reach the record of a reference to one the same way (docs/adr/0153, D9,
    /// [`crate::forge::blob_ref::refuse_unserved`]), `at` the `<sce:import>`.
    /// Borrowed from the tables and not copied into strings, so the variant stays under the
    /// size every `Result<_, GenerateError>` is held to
    /// (`clippy::result_large_err`, 128 bytes).
    #[error(
        "{what}, which the {} lane does not serve: it is served on {}",
        crate::forge::standard_host::HostLane::wire_name(*.lane),
        lane_names(.served_by)
    )]
    CodegenStandardHostTypeNotServed {
        what: NotServed,
        lane: crate::forge::standard_host::HostLane,
        served_by: &'static [crate::forge::standard_host::HostLane],
        at: Option<SourceLocation>,
    },

    /// A machine holds a text codec, a `<sce:print>` (docs/adr/0185, D8) or a
    /// `<sce:lift codec>` (docs/adr/0163, D12), and is written for a lane whose
    /// runtime holds no printer of a type's JSON binding or no reader of a text
    /// by the plan of its grammar: a backend's generated machine, or the
    /// document lowered for the Interpreter. Writing it would give the lane a
    /// statement it has no spelling of. Producer:
    /// [`crate::forge::print::refuse_unserved`], asked where a machine is
    /// written for a lane. A codec that is a text a grammar
    /// reads (`sce:encoding="grammar"`, docs/adr/0163) is refused the same way
    /// for a lane that prints no reader of it, by
    /// [`crate::forge::grammar::refuse_unserved`], asked where the codec is
    /// compiled. `construct` names the statement
    /// and its schema or its codec; `served_by` is [`crate::forge::print::TEXT_CODEC_LANES`],
    /// borrowed so the variant stays under the size every
    /// `Result<_, GenerateError>` is held to (`clippy::result_large_err`,
    /// 128 bytes); `at` is the statement.
    #[error(
        "{construct} is a text codec (docs/adr/0163, D16), which the {} lane does not serve: \
         it is served on {}",
        crate::forge::standard_host::HostLane::wire_name(*.lane),
        lane_names(.served_by)
    )]
    CodegenTextCodecNotServed {
        construct: String,
        lane: crate::forge::standard_host::HostLane,
        served_by: &'static [crate::forge::standard_host::HostLane],
        at: Option<SourceLocation>,
    },

    /// A document that is a facility of a text, generated for a lane that does
    /// not serve it (`codegen/text-facility-not-served`, docs/adr/0158, D8): a
    /// message catalog, whose messages a host writes. Where an expression uses
    /// such a facility the same refusal is
    /// [`ExprError::TextFacilityNotServed`], raised where the expression is
    /// lowered; the wire gives both one record.
    #[error(transparent)]
    CodegenTextFacilityNotServed(Box<TextFacilityNotServed>),

    /// An algorithm generated for C11 calls the algorithm `callee` for nothing
    /// but its failure (`<sce:call>`), and `callee` builds the record, the
    /// union or the optional record it returns where its caller's place stands
    /// ([`crate::forge::import_context::ImportContext::c11_builds_in_place`]): a call
    /// made for nothing hands no place, and C11 holds no value of a bound in a
    /// frame (docs/adr/0175, D11), so the value would have nowhere to be built.
    /// A lane that returns a value from its function holds it there and takes
    /// the call. Producer: the C11 lowering of `<sce:call>` in an algorithm's
    /// body, placed at its `target`. `returned` is the callee's return as
    /// written.
    #[error(
        "<sce:call target=\"{callee}\">: `{callee}` builds the {returned} it returns where its \
         caller's place stands, and a call made for nothing but its failure hands no place: C11 \
         holds no value of a bound in a frame (docs/adr/0175, D11), so the value would have \
         nowhere to be built; keep it in a local, an assignment or a return"
    )]
    CodegenC11UnkeptValueHasNoPlace { callee: String, returned: String },

    /// An algorithm generated for C11 assigns `target` the record or the
    /// optional record a call of `callee` returns, and an argument of the
    /// call that C11 hands by an address into its caller's storage (a record,
    /// an optional record or a union lent by a const pointer, a text, a byte
    /// string or a list handed as its view) reads `root`, the variable
    /// `target` is a part of: the call writes the value where `target` stands,
    /// its bytes zeroed first, while it reads the argument through that
    /// address, so the write would change what the call reads before it has
    /// read it (docs/adr/0175, D11).
    /// A lane that hands the argument and takes the value back by value takes
    /// the assignment. Producer: the C11 lowering of `<sce:assign>` in an
    /// algorithm's body, placed at its `target`. `argument` is the argument
    /// as written.
    #[error(
        "<sce:assign target=\"{target}\">: the call of `{callee}` writes the value it returns \
         where `{target}` stands, and its argument `{argument}` reads `{root}`, which C11 lends \
         the call by its address (docs/adr/0175, D11): the write would change what the call \
         reads; assign the call to a local first, then the local to `{target}`"
    )]
    CodegenC11WideAssignmentAliasesArgument {
        target: String,
        callee: String,
        argument: String,
        root: String,
    },

    /// A machine runs an `<invoke>` of a standard host operation whose
    /// records, at the bounds this build resolved them to (`--limit`), break
    /// a relation of the table of standard types: the bound of the object the
    /// operation makes or reads is below the bound of what it signs or seals
    /// and the bytes the object adds to it (docs/adr/0109, D17). Writing it
    /// would give the machine a record that holds a value whose object no
    /// record of the operation holds. Producer:
    /// [`crate::forge::standard_host::refuse_broken_bound_relations`], asked
    /// where a machine is written. `relation` is the table's own entry,
    /// borrowed as the lanes of the refusal above are, so the variant stays
    /// under `clippy::result_large_err`; `content` and `object` are the two
    /// bounds as the build resolved them; `at` is the `<invoke>`.
    #[error(
        "{}",
        bound_relation_message(.invoke_id, .invoke_type, .relation, *.content, *.object)
    )]
    CodegenStandardHostBoundRelation {
        invoke_id: String,
        invoke_type: &'static str,
        relation: &'static crate::forge::standard_host::BoundRelation,
        content: u32,
        object: u32,
        at: Option<SourceLocation>,
    },

    /// A codec a build names for its body reads to be inlined
    /// (`generate --inline-decode-for`, docs/adr/0139), to be kept printed
    /// off its hot path (`generate --printed`, docs/adr/0180, D1), or for the
    /// last entry of a chain of it to be read in place (`generate
    /// --inline-chain`, docs/adr/0225, D7), that is no codec of the set being
    /// generated.
    /// Producer: [`crate::forge::body_reads::BodyReadSites::build_lists`] and
    /// [`crate::forge::body_reads::BodyReadSites::inline_chains`], before any
    /// document of the set is generated. Refused rather than ignored, since a
    /// name misspelt would leave the hot read it meant out of line, or the codec
    /// it meant a table, with no word said. `codec` is the name as given;
    /// `set` the name of every codec of the set, in order; `list` the list the
    /// name was given in. No document holds the name, so the record carries no
    /// location.
    #[error("{}", inline_decode_codec_message(.codec, .set, .list))]
    CodegenInlineDecodeCodecNotInSet {
        codec: String,
        set: Vec<String>,
        list: crate::forge::body_reads::BuildCodecList,
    },

    /// A name a build gives for a codec's body reads to be inlined
    /// (`generate --inline-decode-for`, docs/adr/0140), for a codec to be
    /// kept printed off its hot path (`generate --printed`, docs/adr/0180,
    /// D1), or for the last entry of a chain of a codec to be read in place
    /// (`generate --inline-chain`, docs/adr/0225, D7), that names two codecs of the set
    /// being generated: the stem of one codec's document and an alias an import
    /// gives another, or one alias two imports give two codecs. Producer:
    /// [`crate::forge::body_reads::BodyReadSites::build_lists`] and
    /// [`crate::forge::body_reads::BodyReadSites::inline_chains`], before any
    /// document of the set is generated. Refused rather than resolved to
    /// either, since the build measured one of them and the other would change
    /// form with no word said. `name` is the name as given; `codecs` the stems
    /// of the codecs it names, in order; `list` the list the name was given in.
    /// No document holds the name, so the record carries no location.
    #[error(
        "the build names '{name}' {} ({}), and it names more than one codec of the set \
         being generated: {}; name the codec by its document's stem",
        .list.purpose(),
        .list.flag(),
        .codecs.join(", ")
    )]
    CodegenInlineDecodeCodecAmbiguous {
        name: String,
        codecs: Vec<String>,
        list: crate::forge::body_reads::BuildCodecList,
    },

    /// A chain a build names for its last entry to be read in place (`generate
    /// --inline-chain`, docs/adr/0225, D7) that no read of the set would read
    /// so: a name that is not a codec's and a chain field's of it, one no rule of
    /// its site walks, or one of a chain with no one entry its site could tell as
    /// the last by the frame's next byte, as a chain that knows several
    /// identities or none has not. Producer:
    /// [`crate::forge::body_reads::BodyReadSites::inline_chains`], before any
    /// document of the set is generated. Refused rather than ignored, since the
    /// build would measure an image without the read it asked for with no word
    /// said. `chain` is the name as given; `why` what it lacks. A codec of the
    /// name the set does not hold, or holds twice, is
    /// [`Self::CodegenInlineDecodeCodecNotInSet`] or
    /// [`Self::CodegenInlineDecodeCodecAmbiguous`]. No document holds the
    /// name, so the record carries no location.
    #[error(
        "the build names the chain '{chain}' for its last entry to be read in place ({}), and {why}",
        crate::forge::body_reads::BuildCodecList::InlineChains.flag()
    )]
    CodegenInlineChainNotWalkable {
        chain: String,
        why: crate::forge::body_reads::InlineChainRefused,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/storage-runtime-missing`)
    /// — a queue document whose storage mode the target language's forge
    /// runtime does not implement yet. The kind is specified for three
    /// storage modes on six backends and the runtimes land one algorithm at a
    /// time (RFC §synth-5-P landing order), so a document that is valid can still be
    /// one a backend cannot lower yet. Refused by name rather than lowered to
    /// a weaker queue.
    #[error(
        "queue '{queue_name}': {storage} storage is not implemented by the {language} forge runtime{status}. \
         Repair: use a storage mode the {language} runtime has ({implemented}), or generate for a backend that has {storage}."
    )]
    QueueStorageRuntimeMissing {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The storage mode the document selects.
        storage: &'static str,
        /// The target language's wire name.
        language: &'static str,
        /// The storage modes that language's runtime implements, for the
        /// repair to name.
        implemented: &'static str,
        /// What follows "is not implemented by the {language} forge runtime":
        /// either that it is not implemented *yet* (the runtimes land in the
        /// RFC's order, and the document is valid), or that it will not be, and
        /// why (a garbage-collected backend has no in-place atomic link for an
        /// intrusive list). Begins with the punctuation that joins it.
        status: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P
    /// (`queue/progress-unreachable-on-backend`) — the declared
    /// `<sce:progress>` is stronger than the most the target can give any
    /// queue. `queue/progress-unreachable` judges the document alone against
    /// the selection table; this is the same judgement against the target:
    /// Python has no compare-and-swap primitive and its queue is one ring under
    /// one lock, and a C11 target whose `platform.atomic_rmw_width` is 0 runs
    /// every row in an interrupt-masked critical section. Refused rather than
    /// weakened, for the reason that code gives.
    #[error(
        "queue '{queue_name}': <sce:progress>{declared}</sce:progress> cannot be met on the {language} backend: {because}, so its queue gives {reachable} at most. \
         SCE Protocol-Synthesis RFC §5.P: progress is declared, checked, and never silently weakened. \
         Repair: declare {reachable}, or generate for a target that gives {declared}."
    )]
    QueueProgressUnreachableOnBackend {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The progress the document declares.
        declared: &'static str,
        /// The strongest progress the target gives.
        reachable: &'static str,
        /// The target language's wire name.
        language: &'static str,
        /// Why the target gives no more, in a clause that follows "on the
        /// {language} backend: ".
        because: &'static str,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/atomic-width-unstated`) —
    /// an SCQ row generated for C11 and the deploy states no
    /// `platform.atomic_rmw_width`. C11 cannot assert what its atomics are: they
    /// are the `sce_atomic_*` extern symbols of the intrinsics whitelist, whose implementation the
    /// compiler never sees, so the generator needs the platform to say whether
    /// the target has 64-bit, 32-bit or no read-modify-write atomics and does not
    /// guess.
    #[error(
        "queue '{queue_name}': the {algorithm} that its cardinality selects is built on read-modify-write atomics, and the C11 backend cannot see what the target's `sce_atomic_*` symbols are. \
         SCE Protocol-Synthesis RFC §5.P: an SCQ row on C11 requires platform.atomic_rmw_width. \
         Repair: state platform.atomic_rmw_width (64, 32, or 0 for a target with none) for this machine in deploy.yaml and generate with it."
    )]
    QueueAtomicWidthUnstated {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The selected algorithm, as the RFC names it.
        algorithm: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/no-atomics-across-cores`)
    /// — `platform.atomic_rmw_width` is 0 and `platform.core_count` is above one.
    /// Masking interrupts excludes nothing on another core, so the ring under an
    /// interrupt-masked critical section that a target with no read-modify-write
    /// atomics gets is correct on one core only.
    #[error(
        "queue '{queue_name}': platform.atomic_rmw_width is 0 and platform.core_count is {core_count}. \
         SCE Protocol-Synthesis RFC §5.P: a target with no read-modify-write atomics runs its queue under an interrupt-masked critical section, which excludes nothing on another core. \
         Repair: use a target with read-modify-write atomics (platform.atomic_rmw_width 32 or 64), or run the queue's participants on one core (platform.core_count 1)."
    )]
    QueueNoAtomicsAcrossCores {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The `platform.core_count` the deploy states.
        core_count: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P
    /// (`queue/atomic-width-contradicts-target`) — a queue whose deploy states
    /// `platform.atomic_rmw_width` beside a device target triple that says
    /// otherwise. The triple is a fact of the hardware (what rustc reports of
    /// it, `target_atomics`). Rust's atomics are the hardware's, so a stated
    /// width is a second statement of the same fact and any other width is
    /// refused. C11's are the platform's own `sce_atomic_*` set, which may offer
    /// fewer than the hardware has and never more, so only a wider one is.
    #[error(
        "{}",
        atomic_width_contradiction_message(
            .queue_name,
            .target,
            *.stated,
            *.known,
            *.platform_may_offer_fewer
        )
    )]
    QueueAtomicWidthContradictsTarget {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The device's target triple.
        target: String,
        /// The `platform.atomic_rmw_width` the deploy states.
        stated: u32,
        /// The width the triple has.
        known: u32,
        /// Whether the backend's atomics are a platform's set that may offer
        /// fewer than the hardware has (C11), rather than the hardware's own
        /// (Rust).
        platform_may_offer_fewer: bool,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/target-atomics-unknown`)
    /// — a Rust queue row built on a read-modify-write atomic, on a device whose
    /// target triple the generator has no width for (a custom target), and the
    /// deploy states no `platform.atomic_rmw_width`. The row cannot be judged
    /// against the target at generation, and is not guessed.
    #[error(
        "queue '{queue_name}': the {algorithm} needs a read-modify-write atomic, and the target `{target}` is not one whose atomics the generator knows. \
         SCE Protocol-Synthesis RFC §5.P: a row is judged against the target's atomics before it is generated. \
         Repair: state platform.atomic_rmw_width (64, 32, or 0 for a target with none) for this machine in deploy.yaml."
    )]
    QueueTargetAtomicsUnknown {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The selected algorithm, as the RFC names it.
        algorithm: String,
        /// The device's target triple.
        target: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/wrap-bound-unstated`) — an
    /// SCQ row over 32-bit entries, whose wrap bound is 2^30 operations (about a
    /// billion, which a busy queue reaches in minutes), and the deploy does not
    /// state `queues.<q>.min_wrap_ops`, the longest delay the design relies on.
    /// Without it the bound cannot be judged against anything.
    #[error(
        "queue '{queue_name}': platform.atomic_rmw_width is 32, so the SCQ ring's entries leave its cycle too few bits for a wrap bound beyond {bound} operations, and the deploy states no machines.<machine>.queues.{queue_name}.min_wrap_ops to judge it against. \
         SCE Protocol-Synthesis RFC §5.P (Counter width). \
         Repair: state machines.<machine>.queues.{queue_name}.min_wrap_ops, the longest delay in operations the design relies on, or use a target with 64-bit atomics (a bound of 2^62)."
    )]
    QueueWrapBoundUnstated {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The queue's wrap bound in operations.
        bound: u64,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P
    /// (`queue/wrap-bound-below-deploy-minimum`) — the deploy states a
    /// `min_wrap_ops` above the queue's wrap bound, so a delay the design relies
    /// on is long enough to mislead a participant.
    #[error(
        "queue '{queue_name}': the SCQ ring's wrap bound is {bound} operations, below the {min_wrap_ops} that machines.<machine>.queues.{queue_name}.min_wrap_ops says the design relies on. \
         SCE Protocol-Synthesis RFC §5.P (Counter width). \
         Repair: use a target with 64-bit atomics (a bound of 2^62), or lower min_wrap_ops to a delay the design can bound."
    )]
    QueueWrapBoundBelowDeployMinimum {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The queue's wrap bound in operations.
        bound: u64,
        /// The `min_wrap_ops` the deploy states.
        min_wrap_ops: u64,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P
    /// (`queue/progress-insufficient-for-isr`) — the deploy places a side of
    /// the queue in an interrupt handler, and the operation that side performs
    /// gives less than `lock-free` on this target. An interrupt handler runs to
    /// completion over whatever it preempted: a participant stopped partway
    /// through a blocking operation stays stopped until the handler returns, so
    /// a handler that waits for it waits forever. Lock-freedom is what lets the
    /// handler finish, because some operation completes in a bounded number of
    /// steps and, with the handler the only thing running, it can only be the
    /// handler's. The one exception is the interrupt-masked ring of a
    /// single-core target without atomics, which no handler can preempt.
    #[error(
        "queue '{queue_name}': the {side} runs in an interrupt handler, and its {operation} gives {reachable} on this target ({algorithm}). \
         SCE Protocol-Synthesis RFC §5.P (Placement): an ISR-side operation must be lock-free or better, or run inside the interrupt-masked section of a single-core target without atomics. \
         Repair: run the {side} in a thread (machines.<machine>.queues.{queue_name}.placement), or use a target whose queue gives lock-free (read-modify-write atomics, platform.atomic_rmw_width 32 or 64), or on a target without them keep platform.core_count 1."
    )]
    QueueProgressInsufficientForIsr {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// `producer` or `consumer`.
        side: &'static str,
        /// `push` or `pop`.
        operation: &'static str,
        /// What the operation gives on this target.
        reachable: &'static str,
        /// The algorithm the target gave the contract.
        algorithm: &'static str,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/alloc-in-isr`) — an
    /// interrupt-handler producer on a `segmented` queue. Its push may allocate
    /// a segment, and an interrupt handler must not allocate: the allocator may
    /// be mid-operation in the code the handler preempted.
    #[error(
        "queue '{queue_name}': a producer runs in an interrupt handler, and the queue is `segmented`, so its push may allocate a segment. \
         SCE Protocol-Synthesis RFC §5.P (Placement): an ISR producer on a segmented queue is refused. \
         Repair: use `bounded` storage, whose push allocates nothing, or run the producer in a thread."
    )]
    QueueAllocInIsr {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-P (`queue/segmented-needs-alloc`) —
    /// a `segmented` queue on the no-alloc profile. Its occupancy is bounded by
    /// an allocator, and a target whose whole memory is fixed at build time has
    /// none. The no-alloc profile is a machine of `platform.class` `mcu`.
    #[error(
        "queue '{queue_name}': `segmented` storage is bounded by an injected allocator, and the target machine is platform.class {platform_class}, whose memory is fixed at build time. \
         SCE Protocol-Synthesis RFC §5.P (Storage modes): `segmented` is refused on the no-alloc profile. \
         Repair: use `bounded` storage (a capacity fixed at build time) or `intrusive` (the caller owns the nodes), or target a machine that has a heap."
    )]
    QueueSegmentedNeedsAlloc {
        /// Queue name from `<scxml sce:kind="queue" name="...">`.
        queue_name: String,
        /// The target's `platform.class`, as the deploy spells it.
        platform_class: String,
    },

    /// ADR 0062 §3 (`broadcast-log/progress-unreachable-on-backend`) — the
    /// declared `<sce:progress>` is stronger than the most the target language
    /// can give any broadcast log. `broadcast-log/progress-unreachable` judges
    /// the document alone against the selection table; this is the same
    /// judgement against the target: a Python log is one ring under one lock and
    /// gives `blocking`. Refused rather than weakened.
    #[error(
        "broadcast-log '{log_name}': <sce:progress>{declared}</sce:progress> cannot be met on the {language} backend: {because}, so its log gives {reachable} at most. \
         ADR 0062 §3: progress is declared, checked, and never silently weakened. \
         Repair: declare {reachable}, or generate for a target that gives {declared}."
    )]
    BroadcastLogProgressUnreachableOnBackend {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The progress the document declares.
        declared: &'static str,
        /// The strongest progress the target gives.
        reachable: &'static str,
        /// The target language's wire name.
        language: &'static str,
        /// Why the target gives no more, in a clause that follows "on the
        /// {language} backend: ".
        because: &'static str,
    },

    /// ADR 0062 §4 (`broadcast-log/wrap-bound-unstated`) — a log whose stamp is
    /// narrower than 64 bits, which covers a pause of at most `2^(bits - 1)` less
    /// its slots publishes (`broadcast_log_longest_pause_ops`), and the deploy does
    /// not state `queues.<log>.min_wrap_ops`, the longest pause the design relies
    /// on. Without it the bound cannot be judged against anything.
    #[error(
        "broadcast-log '{log_name}': the log's {stamp_bits}-bit stamp tells {bound} publishes apart, and the deploy states no machines.<machine>.queues.{log_name}.min_wrap_ops to judge it against. \
         ADR 0062 §4: a reader stopped for longer than the bound could mistake a later lap for its own, which is not decidable from the document. \
         Repair: state machines.<machine>.queues.{log_name}.min_wrap_ops, the longest delay in publishes the design relies on, or use a target with 64-bit atomic loads and stores (a bound of 2^63)."
    )]
    BroadcastLogWrapBoundUnstated {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The stamp's width in bits.
        stamp_bits: u32,
        /// The longest pause in publishes the log's stamp covers.
        bound: u64,
    },

    /// ADR 0062 §4 (`broadcast-log/wrap-bound-below-deploy-minimum`) — the
    /// deploy states a `min_wrap_ops` above the longest pause the log's stamp
    /// covers, so a pause the design relies on is long enough to mislead a
    /// reader.
    #[error(
        "broadcast-log '{log_name}': the log's {stamp_bits}-bit stamp tells {bound} publishes apart, below the {min_wrap_ops} that machines.<machine>.queues.{log_name}.min_wrap_ops says the design relies on. \
         ADR 0062 §4: a reader stopped for longer than the bound could mistake a later lap for its own. \
         Repair: use a target with 64-bit atomic loads and stores (a bound of 2^63), or lower min_wrap_ops to a delay the design can bound."
    )]
    BroadcastLogWrapBoundBelowDeployMinimum {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The stamp's width in bits.
        stamp_bits: u32,
        /// The longest pause in publishes the log's stamp covers.
        bound: u64,
        /// The `min_wrap_ops` the deploy states.
        min_wrap_ops: u64,
    },

    /// ADR 0062 §4 (`broadcast-log/slots-not-a-divisor-of-the-stamp-space`) — a
    /// log whose stamp is narrower than 64 bits keeps `retention + 1` slots, and
    /// that number is not a power of two. The slot index `n mod (retention + 1)`
    /// must stay continuous across the stamp's wrap, which only a divisor of
    /// `2^bits` guarantees. The repair is a choice of retention (one of the two
    /// nearest accepted, or a wider stamp), so it is not a `Fix`.
    #[error(
        "broadcast-log '{log_name}': retention {retention} keeps {slots} slots, which does not divide the 2^{stamp_bits} values of the log's {stamp_bits}-bit stamp. \
         ADR 0062 §4: the slot index must stay continuous across the stamp's wrap, so a narrow stamp needs a slot count that is a power of two. \
         Repair: declare a retention one less than a power of two (the nearest below is {nearest_below}, the nearest above is {nearest_above}), or use a target with 64-bit atomic loads and stores."
    )]
    BroadcastLogSlotsNotADivisorOfTheStampSpace {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The retention the document declares, resolved to a count.
        retention: u32,
        /// `retention + 1`.
        slots: u64,
        /// The stamp's width in bits.
        stamp_bits: u32,
        /// The largest retention below the declared one that is accepted.
        nearest_below: u64,
        /// The smallest retention above the declared one that is accepted.
        nearest_above: u64,
    },

    /// ADR 0062 §3 (`broadcast-log/runtime-missing`) — a valid broadcast log
    /// document for a language whose forge runtime has no row for it yet. The
    /// runtimes land one language at a time (ADR 0062, "Order of landing"), so a
    /// document that is valid can still be one a backend cannot lower yet.
    /// Refused by name rather than lowered to a log that gives less.
    #[error(
        "broadcast-log '{log_name}': the {language} forge runtime has no broadcast-log row yet. \
         ADR 0062 §3: the kind is specified for the backends in the ADR's order, and this document is valid; it is refused rather than lowered to a log that gives less. \
         Repair: generate for a backend whose runtime has the row, or wait for the {language} row."
    )]
    BroadcastLogRuntimeMissing {
        /// Log name from `<scxml sce:kind="broadcast-log" name="...">`.
        log_name: String,
        /// The target language's wire name.
        language: String,
    },

    /// docs/adr/0151, D11 (`view/backend-unsupported`): a view document, read and
    /// checked into its plan, for a backend that does not lower a view. Rust is
    /// the lane, from the plan, once the operators of its forge runtime land;
    /// every other backend and the Interpreter refuse it by name.
    #[error(
        "view '{view}': the {language} backend does not lower a view: a view is lowered by the \
         Rust lane alone, from its plan, over the operators of the Rust forge runtime, and every \
         other backend and the Interpreter refuse it by name (docs/adr/0151, D11)"
    )]
    ViewBackendUnsupported {
        /// The view's name.
        view: String,
        /// The target language's wire name.
        language: String,
    },

    /// `deploy.yaml`'s
    /// `platform.c11_section_attribute` is present but the codegen
    /// target backend is not C11. The section attribute injects
    /// `__attribute__((section("...")))` which only the C11 emitter
    /// understands; non-MCU backends (cpp / rust / kotlin / go /
    /// python) have no equivalent contract and reject the field by
    /// design, mirroring the `<sce:extern>` non-MCU reject pattern so the
    /// section directive does not silently disappear on a non-C11
    /// compile. Producer: `forge::codegen_matrix::check_c11_section_attribute`.
    #[error(
        "platform.c11_section_attribute is set in deploy.yaml but the \
         target backend is '{backend}', not 'c11'. The section attribute \
         injects `__attribute__((section(...)))` which only the C11 \
         backend emits. Repair: remove the section attribute, switch \
         the backend to 'c11', or split deploy configurations per target."
    )]
    McuSectionAttributeOnNonMcuTarget { backend: String },

    /// `deploy.yaml`'s `platform.c11_section_attribute.class` names a
    /// section the C11 emitter cannot place verbatim into a string
    /// literal. The name reaches two nested string contexts — a plain
    /// C string in `__attribute__((section("<name>")))` and a string
    /// inside a string in `_Pragma("location=\"<name>\"")` for IAR — so
    /// a quote or backslash would terminate one of them and produce
    /// generated C that is either malformed or silently placing code in
    /// a section nobody named. Rejecting at codegen entry keeps that
    /// failure out of the emitted file.
    ///
    /// The accepted subset is the portable intersection of what GNU ld,
    /// armlink and IAR's ILINK take in a section name; it covers every
    /// conventional spelling (`.app_code`, `.text.fast`, `MYSEC`,
    /// `.ARM.__at_0x1000`). Producer:
    /// `forge::codegen_matrix::check_c11_section_attribute`.
    #[error(
        "platform.c11_section_attribute.class = '{name}' is not a usable section \
         name: {reason}. Accepted characters are letters, digits, `.`, `_`, `$` \
         and `-`, and the name must not be empty. Repair: rename the section in \
         deploy.yaml and in the linker script that places it."
    )]
    McuSectionAttributeNameInvalid { name: String, reason: String },

    /// SCE Protocol-Synthesis RFC §synth-5-J-2 (item C3): the SCXML document
    /// is generated with `sce-codegen generate -l rust --no-std` but
    /// contains a `<script>` element. The script engine seam is part
    /// of the `sce-rust-runtime` `std` profile, and the bare-metal
    /// profile (the runtime without its `std` feature) has no
    /// allocator per §synth-5-J-2 ("zero `alloc` dependency"): a Lua
    /// or QuickJS interpreter cannot be linked into a target without a
    /// global allocator. Author repair is to remove every `<script>` from
    /// the document, or drop `--no-std` from this codegen call.
    /// `document` is the SCXML basename; `locations` is a single
    /// human-readable summary of where the offending `<script>` was
    /// found (e.g. `"<script> in state 'init'"`).
    #[error(
        "Rust no_std variant rejects `<script>`: document '{document}' uses ECMAScript \
         at {locations} (SCE Protocol-Synthesis RFC §5.J.2; a script engine needs an \
         allocator, and sce-rust-runtime without its `std` feature has none)"
    )]
    CodegenNoStdScriptNotSupported { document: String, locations: String },

    /// SCE Protocol-Synthesis RFC §synth-5-J-2 (item C3): the SCXML document
    /// is generated with `sce-codegen generate -l rust --no-std` but
    /// contains a §scxml-C-2 `<send>` that targets
    /// `BasicHTTPEventProcessor` (either by explicit `type=` or by
    /// `target` URL beginning with `http://` / `https://`). The
    /// BasicHTTP processor is the runtime crate's `http-send` feature,
    /// which asks for its `std` profile; the bare-metal profile has no
    /// such processor (docs/adr/0053). Author repair is to remove the
    /// HTTP send, or drop `--no-std`. `locations` is a single
    /// human-readable summary of the offending `<send>` site.
    #[error(
        "Rust no_std variant rejects HTTP send: document '{document}' uses \
         BasicHTTPEventProcessor at {locations} (SCE Protocol-Synthesis RFC §5.J.2; \
         the BasicHTTP processor is sce-rust-runtime's `http-send` feature, which \
         asks for `std`)"
    )]
    CodegenNoStdHttpNotSupported { document: String, locations: String },

    /// SCE Protocol-Synthesis RFC §synth-5-J-2 (item C3): the SCXML document is
    /// generated with `sce-codegen generate -l rust --no-std` but contains a
    /// `<data src="...">` element. External-file loading requires
    /// `std::fs::read_to_string` plus `PathBuf` / `std::env::current_exe`,
    /// all of which are alloc- or OS-coupled and forbidden under the no_std
    /// variant per §synth-5-J-2 ("no path from generated no_std code
    /// into `alloc::*`"). Author repair is to inline the data via `expr` /
    /// element content or drop `--no-std`. `locations` is a single
    /// human-readable summary of the offending `<data>` sites.
    #[error(
        "Rust no_std variant rejects external `<data src>`: document '{document}' \
         loads file content at {locations} (SCE Protocol-Synthesis RFC §5.J.2; \
         filesystem helpers are gated to !no_std and unreachable from emitted code)"
    )]
    CodegenNoStdFsLoadNotSupported { document: String, locations: String },

    /// SCE Protocol-Synthesis RFC §synth-5-J-2 (item C3): the SCXML document is
    /// generated with `sce-codegen generate -l rust --no-std` but contains a
    /// `<invoke>` element. SCXML invoke binds child-session lifecycle to the
    /// parent statechart through `Arc<Mutex<Vec<…>>>` queues plus a
    /// `HashMap` of active sessions, all of which are alloc-coupled and
    /// forbidden under the no_std variant per §synth-5-J-2. Author
    /// repair is to remove the `<invoke>` (sub-statecharts are out of scope
    /// for the firmware profile) or drop `--no-std`. `locations` is a single
    /// human-readable summary of the offending `<invoke>` sites.
    #[error(
        "Rust no_std variant rejects `<invoke>`: document '{document}' invokes \
         child sessions at {locations} (SCE Protocol-Synthesis RFC §5.J.2; \
         invoke processing is gated to !no_std and unreachable from emitted code)"
    )]
    CodegenNoStdInvokeNotSupported { document: String, locations: String },

    /// docs/adr/0132: the SCXML document is generated with `sce-codegen
    /// generate -l rust --no-std`, arms delayed events whose capacity the
    /// generator proves no bound for, and declares none with
    /// `<scxml sce:scheduler-capacity>`. A bare-metal machine keeps its delayed
    /// sends in a ring of fixed capacity, and no number is guessed for one.
    /// Producer: the Rust generator, from
    /// [`crate::scheduler_bound::SchedulerBound::of`] over the lowered model.
    /// `document` is the machine's name; `reason` the construct that keeps
    /// the capacity from being proven, as that analysis states it; `at` where
    /// it is written, when the model knows.
    #[error(
        "Rust no_std variant of '{document}' has no capacity for its delayed-send queue: \
         {reason}. Declare the most delayed events it holds at once with \
         <scxml sce:scheduler-capacity=\"N\">, or cancel each delayed send by its id where \
         its state exits (ADR 0132)"
    )]
    CodegenNoStdSchedulerUnbounded {
        document: String,
        reason: String,
        at: Option<SourceLocation>,
    },

    /// docs/adr/0076, the amendment of 2026-12-09 (fourth): the SCXML document
    /// is generated with `sce-codegen generate -l rust --no-std`, and the
    /// generator proves no depth for its internal queue. A bare-metal machine
    /// keeps that queue in a ring of fixed capacity whose push past it stops
    /// the program, so only a proven depth sizes it: the external queue's
    /// declared capacity is a statement about what the host delivers, and the
    /// runtime's default is a guess. Producer: the Rust generator, from
    /// [`crate::internal_queue_bound::InternalQueueBound::of`] over the lowered
    /// model. `document` is the machine's name; `reason` why no depth is proven,
    /// as that analysis states it; `at` the document's `<scxml>` element, when the
    /// model knows where it is written.
    #[error(
        "Rust no_std variant of '{document}' has no proven depth for its internal queue: \
         {reason}. A bare-metal queue holds a fixed count and a push past it stops the \
         program, so only a depth the generator proves sizes it: bound what one macrostep \
         raises for itself, or generate the document without --no-std (ADR 0076)"
    )]
    CodegenNoStdInternalQueueUnbounded {
        document: String,
        reason: String,
        at: Option<SourceLocation>,
    },

    /// docs/adr/0086, section 16.11: the payload of an event a Rust machine
    /// carries, which every raise, inject and lift holds whole in a frame,
    /// reserves more in place than the stack its threads are given: the
    /// deployment's `platform.stack_budget`, or 2 MiB, the least stack a hosted
    /// Rust program gives a thread it starts by default. Such a machine
    /// overflows the first time the payload is made, so it is refused where it
    /// would have been written. (A machine past the stack as a value is not
    /// refused: it is written with no constructor that returns it by value.)
    /// Producer: the Rust generator, from
    /// [`crate::forge::inline_size::first_payload_over_budget`].
    /// Boxed, so that every result carrying a generation error stays small.
    #[error("{0}")]
    CodegenInlineValueOverStackBudget(Box<InlineValueOverStackBudget>),

    /// docs/adr/0086, section 16.12, item 4: what a C++ machine or algorithm holds on
    /// one stack at once, each bounded value of it in place, is more than the stack its
    /// threads are given: the deployment's `platform.stack_budget`, or 512 KiB where
    /// none is stated.
    /// Producer: the C++ generator, from [`crate::forge::stack_sum`].
    /// Boxed, so that every result carrying a generation error stays small.
    #[error("{0}")]
    CodegenStackSumOverBudget(Box<StackSumOverBudget>),

    /// RFC §synth-5-F: a `<sce:fold>` body or a `<sce:const init=...>` scalar
    /// expression cannot be reduced to a build-time value. The host
    /// interpreter rejects every construct outside the §synth-5-F substrate
    /// (member access, function calls, runtime-only identifiers, string
    /// or null literals, malformed numeric literals, …) under this
    /// single wire code; `detail` quotes the specific clause that
    /// triggered. `algorithm` + `const_name` locate the offending
    /// declaration so the consumer can route the repair without parsing
    /// the message.
    #[error(
        "algorithm '{algorithm}': <sce:const name=\"{const_name}\">: \
         const-not-foldable: {detail}"
    )]
    ConstNotFoldable {
        algorithm: String,
        const_name: String,
        detail: String,
    },

    /// RFC §synth-5-F bound 1: total iteration count across the body of a
    /// single `<sce:fold>` (or its nested while/foreach loops) exceeded
    /// the configured budget. Default is
    /// [`crate::forge::const_fold::Budget::DEFAULT_MAX_ITERS`]
    /// (1_000_000); the CLI knob is `--const-fold-budget=N`.
    /// `const_name` is `Some` when the budget tripped inside a specific
    /// const declaration (the common case); a future caller that drives
    /// the interpreter outside `lower_algorithm_consts` can pass `None`.
    #[error(
        "algorithm '{algorithm}': {}const-fold-budget-exceeded: \
         total iteration count exceeded the configured budget of {budget} \
         (RFC §5.F bound 1; override with --const-fold-budget=N)",
        match const_name { Some(n) => format!("<sce:const name=\"{n}\">: "), None => String::new() }
    )]
    ConstFoldBudgetExceeded {
        algorithm: String,
        const_name: Option<String>,
        budget: u64,
    },

    /// RFC §synth-5-F: the value yielded by a `<sce:fold>` body (or the init
    /// expression of a scalar `<sce:const>`) cannot be coerced to the
    /// declared element / scalar type. `expected` is the declared slot
    /// type; `produced` is a short tag describing the produced value's
    /// domain (e.g. `"bool"`, `"float"`). Neither is a token the document
    /// spells at the `<sce:const>`, so the wire's `actual` is the const's
    /// name, as it is for the two sibling fold codes.
    #[error(
        "algorithm '{algorithm}': <sce:const name=\"{const_name}\">: \
         const-yield-type-mismatch: cannot coerce {produced} to {}",
        expected.as_attr()
    )]
    ConstYieldTypeMismatch {
        algorithm: String,
        const_name: String,
        expected: SceType,
        produced: String,
    },

    /// SCE_FORGE.md §3.4.1, the integer arithmetic contract, at build time:
    /// folding a `<sce:const>` met an integer operation that overflows its
    /// width, divides by zero, or divides a signed MIN by -1 — or a value
    /// the slot it is stored in cannot hold. The runtime refuses the same
    /// operation, so a table folded by wrapping would hold a value no
    /// backend computes; and a build-time value has no caller to hand a
    /// failure to, so the build is refused.
    ///
    /// `operation` is the operation as written, `observed` the operands the
    /// fold met it with (`65535 + 1`). No `fix`: whether to widen the type,
    /// bound the operation, or shorten the range is the author's call.
    #[error(
        "algorithm '{algorithm}': <sce:const name=\"{const_name}\">: `{operation}` would \
         {} ({ty}) while folding, at {observed} — a build-time value cannot fail, \
         so widen the type or bound the operation",
        hazard.described()
    )]
    ConstIntegerFailure {
        algorithm: String,
        const_name: String,
        operation: String,
        hazard: crate::forge::int_ranges::HazardKind,
        /// The integer type the operation computes in, boxed for the size of
        /// this type ([`GENERATE_ERROR_BYTES`]).
        ty: Box<str>,
        observed: String,
    },

    /// A `<sce:migration>` the document declares refused where the machine is
    /// built (docs/adr/0109, D11): the step is judged against the shape the
    /// machine is bound to, which only the build knows, since the host's
    /// declaration of what it serves is part of it. `refusal` is one of
    /// [`ValidationError::MigrationNotTotal`],
    /// [`ValidationError::MigrationTypeChange`],
    /// [`ValidationError::MigrationShapeUnreadable`] and
    /// [`ValidationError::MigrationChainBroken`]: a document every backend that
    /// applies a migration refuses alike, so its record is the validation
    /// stage's and its status the one `validation/*` exits with. `at` is the
    /// `<sce:migration>`, or the child of it the refusal is about.
    #[error("{refusal}")]
    Migration {
        refusal: Box<ValidationError>,
        at: Option<SourceLocation>,
    },

    /// docs/adr/0166, D6: two instances of one set whose units are named
    /// alike, so one unit would stand for two documents. A unit's name is its
    /// generic's name and the injective encoding of its arguments, so two
    /// names agree only for two generics of one name at one argument, or for
    /// two names a build that holds its identifiers to C11's 63 characters
    /// shortens alike. `unit` is the name, `first` and `second` the two
    /// instances' identities, the first as the walk of the set met it.
    ///
    /// Wire code: `type-param/instance-name-collision`.
    #[error(
        "the instances {first} and {second} of one set both name their unit `{unit}`, so one \
         unit would stand for two documents: a unit is named by its generic's name and its \
         arguments, so give one of the two generics another name (docs/adr/0166, D6)"
    )]
    InstanceNameCollision {
        unit: String,
        first: String,
        second: String,
    },
}

/// The payload of an event a Rust machine carries, past the stack its threads are
/// given ([`GenerateError::CodegenInlineValueOverStackBudget`]).
#[derive(Debug, thiserror::Error)]
#[error(
    "Rust machine '{document}' keeps its collections {}, and {value} reserves at least \
     {bytes} bytes in place, past the stack budget of {budget} bytes: a frame that holds it \
     whole overflows the stack. {} (ADR 0086 §16.11)",
    collections_kept(*.inline),
    stack_repairs(*.inline)
)]
pub struct InlineValueOverStackBudget {
    /// The machine, by its name.
    pub document: String,
    /// The value and its largest part, by name, type and bytes.
    pub value: String,
    /// What the value reserves at least.
    pub bytes: u64,
    /// The stack.
    pub budget: u64,
    /// Whether the machine keeps its collections in itself.
    pub inline: bool,
    /// The machine by its key in the deployment (its name, where there is none),
    /// where it keeps them so only because nothing states its platform and the
    /// heap would hold the payload, so a `platform:` of the machine is what
    /// repairs it; `None` otherwise.
    pub unplaced: Option<String>,
    /// The document's `<scxml>` element, when the model knows where it is written.
    pub at: Option<SourceLocation>,
}

/// What a C++ machine or algorithm holds on one stack at once, past the stack its
/// threads are given ([`GenerateError::CodegenStackSumOverBudget`]).
#[derive(Debug, thiserror::Error)]
#[error(
    "C++ {holder} holds up to {bytes} bytes on one stack at once, past the stack budget of \
     {budget} bytes: {parts}. {repair} (ADR 0086 §16.12)"
)]
pub struct StackSumOverBudget {
    /// The machine or the algorithm, by its name.
    pub holder: String,
    /// Each thing that stands in the sum, with its bytes, its place and its type.
    pub parts: String,
    /// The sum.
    pub bytes: u64,
    /// The stack.
    pub budget: u64,
    /// What to write so that the sum fits.
    pub repair: String,
    /// The document's `<scxml>` element, when the model knows where it is written.
    pub at: Option<SourceLocation>,
}

impl GenerateError {
    /// [`GenerateError::UnsupportedFeature`] for a refusal that knows
    /// no position.
    ///
    /// Every Forge-side raise is one of these by construction rather
    /// than by omission: a Forge document builds no
    /// [`crate::anchor_index::AnchorIndex`] and
    /// `crate::forge::model` holds no provenance field, so there is no
    /// anchor for a row to resolve to and the empty
    /// `spec_provenance` is already the true answer
    /// (`SCE_ERROR_CONTRACT.md` §2.1.2).
    pub fn unsupported(detail: impl Into<String>) -> Self {
        GenerateError::UnsupportedFeature {
            detail: detail.into(),
            at: None,
        }
    }

    /// The same refusal, carrying the element it is about.
    ///
    /// `at` stays an `Option` here because a node's own recorded
    /// position is one — the parser records what it has — so a caller
    /// that holds the node still cannot promise a row.
    pub fn unsupported_at(detail: impl Into<String>, at: Option<SourceLocation>) -> Self {
        GenerateError::UnsupportedFeature {
            detail: detail.into(),
            at,
        }
    }
}

/// CLI exit code by error category.
impl ForgeError {
    pub fn exit_code(&self) -> i32 {
        match self {
            ForgeError::Xml(_) => 2,
            // A trace that does not fit its suite is the answer of a run that
            // read both its inputs, as a query that matched nothing is: the
            // status SCE_ERROR_CONTRACT.md §6 gives `test-profile/trace-*`,
            // the codes of this variant alone.
            ForgeError::Validation(refused)
                if matches!(**refused, ValidationError::TestTrace { .. }) =>
            {
                1
            }
            ForgeError::Validation(_) => 3,
            // A facility of a text a lane does not serve is the lane's
            // refusal, `codegen/text-facility-not-served`, and exits as
            // `codegen/*` does (SCE_ERROR_CONTRACT.md §6): a caller that reads
            // 7 as "this backend does not lower it" passes over the backend.
            ForgeError::Expression(ExprError::TextFacilityNotServed(_)) => 7,
            ForgeError::Expression(_) => 4,
            ForgeError::Import(_) => 5,
            ForgeError::Manifest(_) => 6,
            // A migration refused where the machine is built is a document's
            // refusal, `validation/migration-*`, and exits as `validation/*`
            // does (SCE_ERROR_CONTRACT.md §6): a caller that reads 7 as "this
            // backend does not lower it" must not pass over a wrong document.
            ForgeError::Generate(refused)
                if matches!(**refused, GenerateError::Migration { .. }) =>
            {
                3
            }
            ForgeError::Generate(_) => 7,
            // §wire-W5 D2: SCXML semantic-validation shares the
            // forge-validation exit code (3) — both are post-parse
            // semantic-stage rejections; the wire `code` distinguishes
            // forge vs SCXML failures, the exit code does not.
            ForgeError::Scxml(_) => 3,
            // A document the profile refuses is a post-parse rejection of a
            // valid document, the same category as a semantic one.
            ForgeError::Profile(_) => 3,
            // Mesh-deploy / topology / external / codegen failures
            // answer with their own code, so the deploy-aware
            // path through `compile_scxml_with_imports` surfaces the
            // same CLI exit code an mesh-only entry point would
            // (`sce-codegen mesh ...`). The mesh's error owns the
            // categorical mapping per its own taxonomy.
            ForgeError::Mesh(e) => crate::forge::diagnostic::ToDiagnostics::exit_code(e),
            // The exit code `sce-codegen` gives the same refusal, so a
            // library route and the command line agree on it too.
            ForgeError::Cli(e) => crate::forge::diagnostic::ToDiagnostics::exit_code(e.as_ref()),
            ForgeError::Io { .. } => 8,
            ForgeError::Positioned { error, .. } => error.exit_code(),
        }
    }

    /// Place `self` at `line` — the row the model recorded for the element
    /// being handled when it was raised — or leave it as it is when the
    /// model recorded none.
    pub fn at_line(self, line: Option<u32>) -> Self {
        match line {
            Some(line) => self.placed(Placement {
                line: Some(line),
                ..Placement::default()
            }),
            None => self,
        }
    }

    /// Record another row the rejection involves, beside the one it is
    /// placed at (SCE_ERROR_CONTRACT §2.4).
    pub fn related_row(self, role: RelatedRole, line: Option<u32>, actual: Option<String>) -> Self {
        self.placed(Placement {
            related: vec![RelatedRow { role, line, actual }],
            ..Placement::default()
        })
    }

    pub fn placed(self, at: Placement) -> Self {
        ForgeError::Positioned {
            at: Box::new(at),
            error: Box::new(self),
        }
    }

    /// Split a [`ForgeError::Positioned`] into the error it wraps and where
    /// it sits. The innermost site wins: the element nearest the failure is
    /// the one the author edits. Its row, column and spelling are taken
    /// together — a column read off one layer and a row off another would
    /// name a place neither layer meant. Related rows gather from every
    /// layer.
    pub fn into_positioned(self) -> (Self, Placement) {
        match self {
            ForgeError::Positioned { at, error } => {
                let (inner, nearer) = error.into_positioned();
                let site = if nearer.line.is_some() { &nearer } else { &*at };
                let (line, col, as_written) = (site.line, site.col, site.as_written.clone());
                let mut related = nearer.related;
                related.extend(at.related);
                (
                    inner,
                    Placement {
                        line,
                        col,
                        as_written,
                        related,
                    },
                )
            }
            other => (other, Placement::default()),
        }
    }
}

/// Where a code-generation error sits in the document it was raised on —
/// the row of the element being handled, or the token being judged when a
/// placement read it off the source, and any other rows the rejection
/// involves. The compile boundary names the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placement {
    pub line: Option<u32>,
    /// The column on `line`, when the placement knew the token and not only
    /// its element.
    pub col: Option<u32>,
    /// What the document spells there, when the placement read it off the
    /// source ([`AsWritten`]).
    pub as_written: Option<AsWritten>,
    pub related: Vec<RelatedRow>,
}

/// A related site as code generation knows it: a row of the document the
/// error is raised on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedRow {
    pub role: RelatedRole,
    pub line: Option<u32>,
    pub actual: Option<String>,
}

impl Located<ForgeError> {
    /// The refusal of the document `file` whose text was not read, at the place
    /// where the reader stopped.
    pub fn unread(refused: &crate::nesting::Refused, file: impl Into<String>) -> Self {
        let at = refused.pos();
        Self::new(
            XmlError::from_refused(refused).into(),
            file,
            Some(at.row),
            Some(at.col),
        )
    }

    /// A code-generation error located in `file`: at the site and with the
    /// related rows [`ForgeError::Positioned`] carries, with no row
    /// otherwise. Every compile boundary that receives a generation error
    /// builds its record through here, so the wrapper never reaches a
    /// consumer.
    pub fn in_file(error: ForgeError, file: impl Into<String>) -> Self {
        let file = file.into();
        let (error, at) = error.into_positioned();
        at.related.into_iter().fold(
            Located::new(error, file.clone(), at.line, at.col).with_as_written(at.as_written),
            |located, row| {
                located.related_to(RelatedSite {
                    role: row.role,
                    location: SourceLocation {
                        file: file.clone(),
                        line: row.line,
                        col: None,
                    },
                    actual: row.actual,
                })
            },
        )
    }
}

pub fn render_error(e: minijinja::Error) -> GenerateError {
    use std::error::Error;
    let mut msg = format!("Template render error: {e}");
    let mut source: Option<&dyn Error> = e.source();
    while let Some(cause) = source {
        msg.push_str(&format!("\n  caused by: {cause}"));
        source = cause.source();
    }
    if let Some(detail) = e.detail() {
        msg.push_str(&format!("\n  detail: {detail}"));
    }
    GenerateError::TemplateRender(msg)
}

/// Typed error channel for the two `compile_model*` helpers.
pub type CompileError = Located<ForgeError>;
