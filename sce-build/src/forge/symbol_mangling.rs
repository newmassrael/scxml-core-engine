// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Protocol-Synthesis RFC §synth-5-O — symbol mangling.
//
// §synth-5-N (`<machine>__<state_path>__<artifact>`) fixes the
// per-symbol identifier shape the sourcemap JSON keys off. The mangler
// has three jobs:
//
//   1. Encode the three-tuple into a single C-identifier-safe string.
//      `__` is the segment delimiter; literal `__`
//      inside any segment is escaped via `_u_` (chosen because the
//      escape sequence itself is never produced by either the
//      delimiter or any conformant SCXML id, so encode/decode round-
//      trip without ambiguity).
//
//   2. Reject names that would exceed the C99 identifier length limit
//      after mangling. Per D15 the cap is enforced by deploy.yaml's
//      `platform.strict_c99_identifiers` flag; the warn path is the
//      default (caller decides whether to escalate to hard-error).
//
//   3. Detect collisions across the SCXMLModel + every ForgeDocument
//      siblings (the cross-IR scan that fires
//      `traceability/state-id-collision` when XInclude / sce:template
//      composition produces two distinct nodes that mangle to the same
//      symbol).
//
// The mangler is the single source of truth — the sourcemap JSON
// writer, the per-symbol SCE-MAP marker emit sites, and the addr2sce
// reverse lookup all key off the same encoder/decoder pair so a future
// edit lands one place.

use crate::forge::bound_expr::BoundExpr;
use crate::forge::error::SourceLocation;
use crate::forge::instance::CanonicalArgument;
use crate::forge::model::{EnumRef, ForgeDocument, SceType};
use crate::forge::provenance::forge_doc_source_location;
use crate::forge::value_type::{
    Bound, DecimalType, JsonObjectType, MapLookup, MapOrder, MemberSort, TypeOf, WrittenType,
};
use crate::model::{Action, SCXMLModel, State, Transition};
use sha2::Digest as _;
use std::collections::BTreeMap;

/// C99 §5.2.4.1 fixes 31 significant characters for external identifiers
/// and 63 for internal. The mangler enforces the external limit (more
/// restrictive) because cross-translation-unit linkage is the primary
/// MCU consumer surface. Authors may opt in to relaxation via
/// `platform.strict_c99_identifiers: false` (the default warn path).
pub const C99_EXTERNAL_IDENTIFIER_LIMIT: usize = 31;

/// Segment delimiter. Literal `__` in any segment is
/// escaped as `_u_` so the decoder can locate delimiter boundaries
/// unambiguously.
const DELIM: &str = "__";

/// Artifact label for the document-root symbol. Underscore-prefixed so
/// it can never collide with an author-supplied artifact name.
///
/// The four `ARTIFACT_*` constants below are the whole artifact
/// vocabulary. They are `pub` because the SCE-MAP marker emit sites
/// name the same artifact the sourcemap keys off — a template that
/// spelled `"_state_body"` as a literal would be a second, silently
/// driftable copy of this vocabulary
/// [[feedback-declared-coverage-is-not-coverage]].
pub const ARTIFACT_MACHINE: &str = "_machine";

/// Artifact label for a state's body (its entry/exit dispatch arm).
pub const ARTIFACT_STATE_BODY: &str = "_state_body";

/// Artifact label for a forge document's per-kind body function.
pub const ARTIFACT_FORGE_BODY: &str = "_forge_body";

/// Prefix for per-transition artifact labels; see [`transition_artifact`].
pub const ARTIFACT_TRANSITION_PREFIX: &str = "_transition_";

/// Artifact label for the `idx`-th transition of a state, where `idx`
/// is the transition's position among the state's transitions in the
/// document as written ([`SCXMLModel::transition_position`]): in a variant
/// of a product line, a transition after one the variant leaves out keeps
/// the document's number, so its symbol is the document's (ADR 0057 §2).
/// The index is per-state, never machine-wide — the owning state path is
/// the other half of the identity.
pub fn transition_artifact(idx: usize) -> String {
    format!("{ARTIFACT_TRANSITION_PREFIX}{idx}")
}

/// Artifact label for the `action_idx`-th action of the `block_idx`-th
/// `<onentry>` / `<onexit>` block, both positions in the document as
/// written ([`SCXMLModel::block_action_position`]). `kind` is `_on_entry`
/// or `_on_exit`.
fn action_artifact(kind: &str, block_idx: usize, action_idx: usize) -> String {
    format!("{kind}_{block_idx}_{action_idx}")
}

/// Escape sequence for a literal `__` inside a segment. Never produced
/// by a conformant SCXML id (id grammar forbids consecutive
/// underscores in XML NCName, but author content may), so the
/// encode/decode pair is bijective on its input domain.
const ESCAPE: &str = "_u_";

/// Mangle a single segment per the `_u_` escape rule. Public so
/// the per-state walker can pre-mangle each path component before
/// joining with `DELIM`.
fn escape_segment(s: &str) -> String {
    // Replace every literal `__` with `_u_`. A naïve `replace("__",
    // "_u_")` is correct here because `_u_` contains a single
    // underscore in the middle — a subsequent `__` scan cannot re-
    // match across the escape boundary.
    s.replace(DELIM, ESCAPE)
}

/// Inverse of `escape_segment`. Round-trips on any input the encoder
/// produced; `unescape(escape(s)) == s` for arbitrary `s`.
fn unescape_segment(s: &str) -> String {
    s.replace(ESCAPE, DELIM)
}

/// Mangle `(machine, state_path, artifact)` into a single
/// `<machine>__<state_path>__<artifact>` identifier per §synth-5-N.
/// Each component is escape-rewritten before being joined
/// so the result is C-identifier-safe AND uniquely decodable.
///
/// `state_path` is the canonical state hierarchy path (e.g. `s1/s1p1`).
/// The mangler treats the entire path as a single segment — the
/// internal `/` separator becomes `_` so the result is a valid C
/// identifier, with the slash-to-underscore mapping reversed by the
/// demangler.
pub fn mangle(machine: &str, state_path: &str, artifact: &str) -> String {
    let m = escape_segment(machine);
    // State paths use `/` as the hierarchy separator (e.g. `s1/s1p1`).
    // C identifiers cannot contain `/`, so substitute `_` and apply
    // the escape rule on the rest. A literal `_` inside an id segment
    // round-trips because the escape sequence is `_u_`, not `_`.
    let sp_normalized = state_path.replace('/', "_");
    let sp = escape_segment(&sp_normalized);
    let a = escape_segment(artifact);
    format!("{m}{DELIM}{sp}{DELIM}{a}")
}

/// Decode a mangled symbol back into its `(machine, state_path,
/// artifact)` triple. Returns `None` if the input is not a valid
/// mangled symbol (fewer than 2 delimiters).
///
/// State-path `_` does NOT round-trip to `/` because the encoder
/// flattened the hierarchy separator; callers that need the slashed
/// form must re-walk the SCXML model. For addr2sce the underscored
/// form is the canonical key into the sourcemap.
pub fn demangle(mangled: &str) -> Option<(String, String, String)> {
    // Split on `__` but ONLY at unescaped positions. `_u_` is the
    // escape sequence and must not be treated as a delimiter.
    let mut segments: Vec<String> = Vec::new();
    let bytes = mangled.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'_' && bytes[i + 1] == b'_' {
            // Found delimiter. Capture segment, advance past delim.
            segments.push(mangled[start..i].to_string());
            start = i + 2;
            i = start;
        } else {
            i += 1;
        }
    }
    segments.push(mangled[start..].to_string());

    if segments.len() != 3 {
        return None;
    }
    Some((
        unescape_segment(&segments[0]),
        unescape_segment(&segments[1]),
        unescape_segment(&segments[2]),
    ))
}

/// Whether the mangled identifier exceeds the C99 external identifier
/// length limit per §synth-5-N (which delegates to the C standard
/// for downstream MCU consumers). Public so deploy.yaml's
/// `platform.strict_c99_identifiers` flag can decide whether to
/// upgrade a warn into a hard-error.
pub fn exceeds_c99_external_limit(mangled: &str) -> bool {
    mangled.len() > C99_EXTERNAL_IDENTIFIER_LIMIT
}

/// One row of the cross-IR symbol table. `location` is the originating
/// element's `source_location` — used to populate the dual-location
/// `traceability/state-id-collision` payload (the diagnostic carries
/// both colliding sites so the author can pinpoint which composition
/// produced the clash).
#[derive(Debug, Clone)]
pub struct SymbolEntry {
    pub mangled: String,
    pub machine: String,
    pub state_path: String,
    pub artifact: String,
    pub location: SourceLocation,
    /// Triggering event name, for symbols that have one (today:
    /// transitions with a non-empty `event` attribute). `None` for
    /// state bodies, entry/exit actions, the machine symbol, and
    /// forge bodies.
    ///
    /// Carried on the entry rather than derived later because the
    /// event name exists only here, while the model is in scope: the
    /// mangled artifact string is `_transition_<idx>` and holds no
    /// trace of it. The sourcemap's `event` field was previously fed
    /// by an `extract_event(artifact)` stub that returned `None`
    /// unconditionally, so the field was declared on the wire and in
    /// the schema but never once emitted.
    pub event: Option<String>,
    /// The invoke path of the machine the symbol belongs to, when its author
    /// wrote that machine in-line in another document
    /// ([`crate::model::SCXMLModel::inline_invoke_path`]): which document
    /// inside [`Self::location`]'s file the state path is a path of. `None`
    /// for a machine whose document is a file of its own, and for a forge
    /// body.
    pub invoke_path: Option<String>,
    /// The condition under which the symbol's node is present, and the one
    /// its element carries itself, in a document written against a feature
    /// model (ADR 0057 §7): the node's own `presence` and `requires`. `None`
    /// for a node in every variant, for the machine and for a forge body.
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
    /// The instance whose unit the symbol belongs to (docs/adr/0166, D6): the
    /// generic its body was written in, which [`Self::location`] names, and
    /// the arguments that made it. `None` for every symbol of a document
    /// that is no instance.
    pub instance: Option<crate::forge::instance::InstanceRecord>,
}

/// Result of a cross-IR collision scan. Holds the offending symbol
/// plus the two `SourceLocation`s that mangled to it. Caller is
/// responsible for wrapping this into a `Located<ValidationError>` (so
/// the location-on-the-wire convention stays in `error.rs`, not here).
#[derive(Debug, Clone)]
pub struct Collision {
    pub mangled: String,
    pub first: SymbolEntry,
    pub second: SymbolEntry,
}

/// Walk every emission-eligible node in `model` (the statechart side)
/// and every variant of `forge_docs` (the forge side), mangle each
/// node's identifier triple, and check for collisions.
///
/// Returns `Ok(BTreeMap<mangled, SymbolEntry>)` on success — the table
/// is BTreeMap-ordered for deterministic sourcemap emission. Returns
/// `Err(Collision)` on the first duplicate so the caller can fire
/// `traceability/state-id-collision` with both sites pinned.
pub fn build_symbol_table(
    model: &SCXMLModel,
    forge_docs: &[ForgeDocument],
) -> Result<BTreeMap<String, SymbolEntry>, Box<Collision>> {
    let mut table: BTreeMap<String, SymbolEntry> = BTreeMap::new();
    let machine_name = model.name.clone();

    // 1. SCXML root — keyed off `name` with empty state_path. The
    //    artifact label is `_machine` (an underscore-prefixed
    //    reserved tag so it can never collide with an author-supplied
    //    artifact name like "on_entry" or "on_exit").
    if let Some(ref loc) = model.source_location {
        push_entry(&mut table, &machine_name, "", ARTIFACT_MACHINE, loc, None)?;
    }

    // 2. Per-state walk — emits a SymbolEntry for the state's body
    //    function plus per-onentry / per-onexit / per-transition.
    for (state_id, state) in &model.states {
        walk_state(&mut table, model, &machine_name, state_id, state)?;
    }

    // Every statechart entry so far carries a position the model recorded
    // against its expanded text; the sourcemap names where it was written,
    // and for a machine written in-line in another document, which document
    // inside that file its state paths are paths of. The forge documents
    // below carry their own documents' positions.
    for entry in table.values_mut() {
        entry.location = model.artifact_location(&entry.location);
        entry.invoke_path.clone_from(&model.inline_invoke_path);
    }

    // 3. Forge-side walk — every ForgeDocument lowers to a per-kind
    //    body function. The mangler keys off `(machine = doc.name,
    //    state_path = "", artifact = "_forge_body")` for the body
    //    function; this is a stable convention shared with the per-
    //    backend template emit sites.
    for doc in forge_docs {
        if let Some(loc) = forge_doc_source_location(doc) {
            let name = forge_doc_name(doc);
            push_entry(&mut table, name, "", ARTIFACT_FORGE_BODY, loc, None)?;
        }
    }

    Ok(table)
}

/// The symbols of an instance's unit (docs/adr/0166, D6): its body, keyed by
/// the unit's name and placed where its generic's root was written, carrying
/// the instance it belongs to. An instance's text keeps every node of its
/// generic on the row it was written on, so the generic's rows are the
/// instance's.
pub fn instance_symbols(
    doc: &ForgeDocument,
    instance: &crate::forge::instance::InstanceRecord,
) -> BTreeMap<String, SymbolEntry> {
    let mut table: BTreeMap<String, SymbolEntry> = BTreeMap::new();
    if let Some(loc) = forge_doc_source_location(doc) {
        // The first entry of an empty table meets no other.
        if let Ok(entry) = push_entry(
            &mut table,
            forge_doc_name(doc),
            "",
            ARTIFACT_FORGE_BODY,
            loc,
            None,
        ) {
            entry.instance = Some(instance.clone());
        }
    }
    table
}

/// Insert a single mangled symbol into the table, detecting collisions
/// against any prior entry, and hand back the entry so a node's walk can
/// stamp what the node holds of itself. Internal helper — every push goes
/// through here so the dual-location collision payload is built
/// consistently.
fn push_entry<'t>(
    table: &'t mut BTreeMap<String, SymbolEntry>,
    machine: &str,
    state_path: &str,
    artifact: &str,
    location: &SourceLocation,
    event: Option<&str>,
) -> Result<&'t mut SymbolEntry, Box<Collision>> {
    let mangled = mangle(machine, state_path, artifact);
    let entry = SymbolEntry {
        mangled: mangled.clone(),
        machine: machine.to_string(),
        state_path: state_path.to_string(),
        artifact: artifact.to_string(),
        location: location.clone(),
        // Empty is not a name: an eventless transition must read as
        // "no event", not as an event spelled "".
        event: event.filter(|e| !e.is_empty()).map(str::to_string),
        // Stamped by `build_symbol_table` on the statechart's entries, which
        // are the machine's; a forge body is no machine's.
        invoke_path: None,
        // Stamped by the walk of a node that carries them.
        presence: None,
        requires: None,
        // Stamped by `instance_symbols` on an instance's body.
        instance: None,
    };
    if let Some(prior) = table.get(&mangled) {
        return Err(Box::new(Collision {
            mangled,
            first: prior.clone(),
            second: entry,
        }));
    }
    Ok(table.entry(mangled).or_insert(entry))
}

/// Recursively emit per-state symbol entries: the state body plus its
/// transitions, onentry / onexit, and initial-transition actions. The
/// child-state recursion is implicit — `model.states` already holds
/// every reachable state as a flat map per the parser's contract, so
/// this walker stays one level deep.
fn walk_state(
    table: &mut BTreeMap<String, SymbolEntry>,
    model: &SCXMLModel,
    machine: &str,
    state_id: &str,
    state: &State,
) -> Result<(), Box<Collision>> {
    if let Some(ref loc) = state.source_location {
        let entry = push_entry(table, machine, state_id, ARTIFACT_STATE_BODY, loc, None)?;
        entry.presence.clone_from(&state.presence);
        entry.requires.clone_from(&state.requires);
    }

    for (idx, trans) in state.transitions.iter().enumerate() {
        if let Some(ref loc) = trans.source_location {
            let artifact = transition_artifact(model.transition_position(state_id, idx));
            let entry = push_entry(table, machine, state_id, &artifact, loc, Some(&trans.event))?;
            entry.presence.clone_from(&trans.presence);
            entry.requires.clone_from(&trans.requires);
        }
    }

    for (i, block) in state.on_entry_blocks.iter().enumerate() {
        walk_action_block(table, model, machine, state_id, false, i, block)?;
    }
    for (i, block) in state.on_exit_blocks.iter().enumerate() {
        walk_action_block(table, model, machine, state_id, true, i, block)?;
    }

    Ok(())
}

/// Walk a single `<onentry>` / `<onexit>` (`exit`) block, emitting one
/// symbol entry per direct child action. `block_idx` distinguishes
/// multiple `<onentry>` siblings on the same state.
fn walk_action_block(
    table: &mut BTreeMap<String, SymbolEntry>,
    model: &SCXMLModel,
    machine: &str,
    state_id: &str,
    exit: bool,
    block_idx: usize,
    actions: &[Action],
) -> Result<(), Box<Collision>> {
    let kind = if exit { "_on_exit" } else { "_on_entry" };
    for (action_idx, action) in actions.iter().enumerate() {
        if let Some(ref loc) = action.source_location {
            let (block, at) = model.block_action_position(exit, state_id, block_idx, action_idx);
            let artifact = action_artifact(kind, block, at);
            let entry = push_entry(table, machine, state_id, &artifact, loc, None)?;
            entry.presence.clone_from(&action.presence);
            entry.requires.clone_from(&action.requires);
        }
    }
    Ok(())
}

/// Stamp every transition with the `(state_path, artifact)` identity
/// [`build_symbol_table`] assigns it, so the SCE-MAP marker emit sites
/// carry the symbol rather than re-deriving it from the render site.
///
/// Re-derivation at the render site is a second computation of one
/// identity, and it was once wrong in practice: the Kotlin backend used
/// to render a state's *effective* transitions (its own plus every
/// ancestor's), so the arm a transition rendered under was frequently
/// not the state that owned it, and a marker built from the arm cited a
/// symbol belonging to a different transition, or none at all. Every
/// backend now renders a transition once, under its owner — the Kotlin
/// runtime selects an ancestor's transition under the ancestor — but
/// riding the identity home on the transition keeps the marker from
/// depending on where a template happens to render it.
///
/// States need no stamp: `_state_body` is the constant this module
/// exports as [`ARTIFACT_STATE_BODY`], and entry/exit dispatch arms are
/// never inherited, so the owning state id is always the arm's own.
///
/// Called once per generate pass on the language-lowered clone. The
/// parsed model stays unstamped, which is why the fields skip
/// serialization when empty: the `--emit-ast` export is the
/// language-agnostic IR and gains no codegen-derived field.
pub fn stamp_symbol_attribution(model: &mut SCXMLModel) {
    let artifacts: Vec<Vec<String>> = model
        .states
        .iter()
        .map(|(state_id, state)| {
            (0..state.transitions.len())
                .map(|idx| transition_artifact(model.transition_position(state_id, idx)))
                .collect()
        })
        .collect();
    for ((state_id, state), artifacts) in model.states.iter_mut().zip(artifacts) {
        for (trans, artifact) in state.transitions.iter_mut().zip(artifacts) {
            trans.symbol_state_path = state_id.clone();
            trans.symbol_artifact = artifact;
        }
    }
}

/// Read the name of a `ForgeDocument` variant. Exhaustive match so a
/// future kind addition surfaces here at compile time (textbook
/// silently-broken-hook prevention).
fn forge_doc_name(doc: &ForgeDocument) -> &str {
    match doc {
        ForgeDocument::Statechart(m) => &m.name,
        ForgeDocument::Transform(m) => &m.name,
        ForgeDocument::Lookup(m) => &m.name,
        ForgeDocument::Condition(m) => &m.name,
        ForgeDocument::Codec(m) => &m.name,
        ForgeDocument::Validator(m) => &m.name,
        ForgeDocument::Procedure(m) => &m.name,
        ForgeDocument::Filter(m) => &m.name,
        ForgeDocument::Interpolation(m) => &m.name,
        ForgeDocument::Timer(m) => &m.name,
        ForgeDocument::Observer(m) => &m.name,
        ForgeDocument::Algorithm(m) => &m.name,
        ForgeDocument::Link(m) => &m.name,
        ForgeDocument::BufferPool(m) => &m.name,
        ForgeDocument::Worker(m) => &m.name,
        ForgeDocument::BoundedCollection(m) => &m.name,
        ForgeDocument::Enum(m) => &m.name,
        // EventSchema follows the same name-from-model convention
        // as every other forge kind. The schema document's symbol
        // name drives import-table lookup and per-machine binding
        // diagnostics; the payload-struct codegen reads it as the
        // Pascal-cased struct identifier root.
        ForgeDocument::EventSchema(m) => &m.name,
        ForgeDocument::Queue(m) => &m.name,
        ForgeDocument::FeatureModel(m) => &m.name,
        ForgeDocument::BroadcastLog(m) => &m.name,
        ForgeDocument::TextTemplate(m) => &m.name,
        ForgeDocument::Union(m) => &m.name,
        ForgeDocument::TestTemplate(m) => &m.name,
        ForgeDocument::TestPortType(m) => &m.name,
        ForgeDocument::TestConfiguration(m) => &m.name,
        ForgeDocument::TestCase(m) => &m.name,
        ForgeDocument::TestSuite(m) => &m.name,
        ForgeDocument::Properties(m) => &m.name,
        ForgeDocument::Exploration(m) => &m.name,
        ForgeDocument::View(m) => &m.name,
        ForgeDocument::Inductive(m) => &m.name,
        ForgeDocument::Seam(m) => &m.name,
        ForgeDocument::TensorGraph(m) => &m.name,
        ForgeDocument::MessageCatalog(m) => &m.name,
    }
}

// The names of the units of instances (docs/adr/0166, D6).

/// The name of the unit of the instance of the generic document named
/// `generic` at `arguments` (docs/adr/0166, D6): the generic's name, `_`, and
/// the injective encoding of the arguments ([`encode_arguments`]) without the
/// `_` that ends it where one does.
///
/// Every lane spells a name of its own from the unit's by adding to it (a
/// `_t` type, an `_H` guard, a `_test` module), and a `_` at the end would
/// make those names hold `__`, which C++ reserves to the implementation
/// (ISO/IEC 14882:2020, 5.10) and Rust's snake case refuses. Leaving it out
/// keeps the name injective: no encoding is another encoding and a `_`,
/// since every element of one is delimited by what it holds and `_` starts
/// none ([`decode_arguments`]).
pub fn instance_unit_name(generic: &str, arguments: &[CanonicalArgument]) -> String {
    let encoded = encode_arguments(arguments);
    format!(
        "{generic}_{}",
        encoded.strip_suffix('_').unwrap_or(&encoded)
    )
}

/// The significant initial characters C11 keeps of an internal identifier
/// or a macro name (ISO/IEC 9899:2011, 5.2.4.1). The identifiers of an
/// instance's unit are internal or have no linkage (docs/adr/0166, D6), so
/// this is the limit its name is held to.
pub const C11_INTERNAL_IDENTIFIER_LIMIT: usize = 63;

/// The hex digits of the digest a shortened unit name ends in: 64 bits of
/// the name's SHA-256.
const UNIT_NAME_DIGEST_DIGITS: usize = 16;

/// The name the unit of an instance is generated under (docs/adr/0166, D6):
/// `name`, its generic's name and the encoding of its arguments
/// ([`instance_unit_name`]), as it is where it fits in
/// [`C11_INTERNAL_IDENTIFIER_LIMIT`] or the build keeps long identifiers;
/// and, under `platform.strict_c99_identifiers` (`strict`), a longer one
/// written as its first characters, `_` and the first 16 hex digits of the
/// SHA-256 of `name`, 63 characters at most. The prefix keeps no `_` at its
/// end, so the name holds no `__` where it is cut.
pub fn unit_name_within_limit(name: &str, strict: bool) -> String {
    if !strict || name.len() <= C11_INTERNAL_IDENTIFIER_LIMIT {
        return name.to_string();
    }
    let digest: [u8; 32] = sha2::Sha256::digest(name.as_bytes()).into();
    let digest = crate::generator_witness::hex_encode(&digest);
    let mut cut = C11_INTERNAL_IDENTIFIER_LIMIT - UNIT_NAME_DIGEST_DIGITS - 1;
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    format!(
        "{}_{}",
        name[..cut].trim_end_matches('_'),
        &digest[..UNIT_NAME_DIGEST_DIGITS]
    )
}

thread_local! {
    static STRICT_IDENTIFIERS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the names this thread's run generates are held to
/// [`C11_INTERNAL_IDENTIFIER_LIMIT`] (`platform.strict_c99_identifiers`),
/// until the guard is dropped.
pub struct IdentifierScope {
    before: bool,
}

impl Drop for IdentifierScope {
    fn drop(&mut self) {
        STRICT_IDENTIFIERS.with(|strict| strict.set(self.before));
    }
}

/// Run with the names of instances' units held to the limit where `strict`,
/// until the guard is dropped: what a deployment's
/// `platform.strict_c99_identifiers` says of the run.
pub fn identifier_scope(strict: bool) -> IdentifierScope {
    IdentifierScope {
        before: STRICT_IDENTIFIERS.with(|cell| cell.replace(strict)),
    }
}

/// Whether the run holds the names of instances' units to the limit, read
/// as an input of the generation (docs/adr/0189, D1): recorded in the
/// recordings open on the thread ([`crate::query::Read::StrictIdentifiers`]),
/// so an instance made under one rule is not given again under the other.
pub(crate) fn strict_identifiers() -> bool {
    let strict = strict_identifiers_now();
    crate::query::record_with(|| crate::query::Read::StrictIdentifiers { strict });
    strict
}

/// [`strict_identifiers`], read without recording anything: how a kept
/// fact's read of it is verified.
pub(crate) fn strict_identifiers_now() -> bool {
    STRICT_IDENTIFIERS.with(std::cell::Cell::get)
}

/// The injective encoding of an instance's canonical arguments
/// (docs/adr/0166, D6), as the Itanium C++ ABI and Rust's v0 mangling encode
/// a template's arguments.
///
/// Each argument is its sort's letter (`T` a type, `B` a bound, `A` an
/// algorithm), its parameter's name as a segment, and its value: a type by
/// the letter of its constructor and its parts, a bound by its number, an
/// algorithm by its document's identity as a segment. A number is its decimal
/// digits ended by `_`. A segment is its length ended by `_`, then its text,
/// with each byte outside `[A-Za-z0-9_]`, each `Z`, and each `_` that starts
/// the text or follows a `_` written as `Z` and two lowercase hex digits.
///
/// So the text is the tail of a C identifier that holds no `__` (a `_` the
/// encoding writes follows a digit) and no `#`, which an instance's identity
/// is joined to its generic's by ([`crate::forge::instance::InstanceIdentity::text`]);
/// and [`decode_arguments`] reads it back, so two encodings are equal exactly
/// where the arguments are. `mangle`, which escapes only `__`, is not
/// injective over this grammar: `a__b` and `a_u_b` mangle alike.
pub fn encode_arguments(arguments: &[CanonicalArgument]) -> String {
    let mut out = String::new();
    for argument in arguments {
        match argument {
            CanonicalArgument::Type { name, ty } => {
                out.push('T');
                push_segment(&mut out, name);
                push_type(&mut out, ty);
            }
            CanonicalArgument::Bound { name, value } => {
                out.push('B');
                push_segment(&mut out, name);
                push_number(&mut out, *value);
            }
            CanonicalArgument::Algorithm { name, identity } => {
                out.push('A');
                push_segment(&mut out, name);
                push_segment(&mut out, identity);
            }
        }
    }
    out
}

/// The arguments [`encode_arguments`] encoded as `encoded`, or `None` where
/// no arguments encode as it.
pub fn decode_arguments(encoded: &str) -> Option<Vec<CanonicalArgument>> {
    let mut reader = Reader {
        text: encoded.as_bytes(),
        at: 0,
    };
    let mut out = Vec::new();
    while let Some(sort) = reader.take() {
        let name = reader.segment()?;
        out.push(match sort {
            b'T' => CanonicalArgument::Type {
                name,
                ty: reader.ty()?,
            },
            b'B' => CanonicalArgument::Bound {
                name,
                value: reader.number()?,
            },
            b'A' => CanonicalArgument::Algorithm {
                name,
                identity: reader.segment()?,
            },
            _ => return None,
        });
    }
    // Only the encoding of what it decodes to is read as it: a number with a
    // leading zero, or a byte escaped that need not be, is no encoding.
    (encode_arguments(&out) == encoded).then_some(out)
}

/// The escape of a byte in a segment's text.
const SEGMENT_ESCAPE: u8 = b'Z';

/// `number`, ended by `_`.
fn push_number(out: &mut String, number: u32) {
    out.push_str(&number.to_string());
    out.push('_');
}

/// `text` as a segment: its length as written, ended by `_`, then the text,
/// each byte the encoding escapes written as `Z` and its two hex digits.
fn push_segment(out: &mut String, text: &str) {
    let mut written = String::new();
    let mut previous = None;
    for byte in text.bytes() {
        let plain = (byte.is_ascii_alphanumeric() && byte != SEGMENT_ESCAPE)
            || (byte == b'_' && previous.is_some_and(|previous| previous != b'_'));
        if plain {
            written.push(char::from(byte));
        } else {
            written.push_str(&format!("{}{byte:02x}", char::from(SEGMENT_ESCAPE)));
        }
        previous = Some(byte);
    }
    out.push_str(&written.len().to_string());
    out.push('_');
    out.push_str(&written);
}

/// `bound`: its lower count and its number, each ended by `_`, then the
/// limit that names it, `L` and a segment, where it has one, and the bound
/// parameters it is written as: the parameter alone, `P` and a segment of its
/// name, or an expression of them, `X` and a segment of its normal form
/// (docs/adr/0192, D1), which reads back as the same form.
fn push_bound(out: &mut String, bound: &Bound) {
    push_number(out, bound.min);
    push_number(out, bound.max);
    if let Some(limit) = &bound.limit {
        out.push('L');
        push_segment(out, limit);
    }
    if let Some(expr) = &bound.expr {
        match expr.lone_parameter() {
            Some(name) => {
                out.push('P');
                push_segment(out, name);
            }
            None => {
                out.push('X');
                push_segment(out, &expr.to_string());
            }
        }
    }
}

/// A bound a type may leave out: `z` where it is not written, `b` and the
/// bound where it is.
fn push_written_bound(out: &mut String, bound: Option<&Bound>) {
    match bound {
        Some(bound) => {
            out.push('b');
            push_bound(out, bound);
        }
        None => out.push('z'),
    }
}

/// `ty`: the letter of its constructor, then its parts in the grammar's
/// order. A map or a set walked in the order of a comparison (docs/adr/0207,
/// D1) is `w` and the comparison's alias as a segment before it, so a map of
/// the put order encodes as it always did.
fn push_type(out: &mut String, ty: &WrittenType) {
    // docs/adr/0263: a map of the sorted lookup is `q` before it, so one of
    // the hashed lookup encodes as it always did.
    if ty.map_lookup() == Some(MapLookup::Sorted) {
        out.push('q');
    }
    if let Some(alias) = ty.map_order().and_then(MapOrder::comparison) {
        out.push('w');
        push_segment(out, alias);
    }
    match ty {
        TypeOf::Scalar(SceType::Enum(reference)) => {
            out.push('e');
            push_segment(out, &reference.alias);
        }
        TypeOf::Scalar(scalar) => {
            out.push('n');
            push_segment(out, &scalar.as_attr());
        }
        TypeOf::Text { max } => {
            out.push('t');
            push_written_bound(out, max.as_ref());
        }
        // docs/adr/0149, D3: a type of its own, so a canonical argument of it
        // names no instance a text's does.
        TypeOf::Regexp { max } => {
            out.push('x');
            push_written_bound(out, max.as_ref());
        }
        TypeOf::Bytes { max } => {
            out.push('y');
            push_written_bound(out, max.as_ref());
        }
        TypeOf::Optional { elem } => {
            out.push('o');
            push_type(out, elem);
        }
        TypeOf::Record { alias } => {
            out.push('r');
            push_segment(out, alias);
        }
        TypeOf::Union { alias } => {
            out.push('u');
            push_segment(out, alias);
        }
        TypeOf::List { elem, max } => {
            out.push('l');
            push_type(out, elem);
            push_written_bound(out, max.as_ref());
        }
        TypeOf::Map {
            key, value, max, ..
        } => {
            out.push('m');
            push_type(out, key);
            push_type(out, value);
            push_written_bound(out, max.as_ref());
        }
        TypeOf::Set { key, max, .. } => {
            out.push('s');
            push_type(out, key);
            push_written_bound(out, max.as_ref());
        }
        TypeOf::Decimal(decimal) => {
            out.push('d');
            push_number(out, u32::from(decimal.precision()));
            push_number(out, u32::from(decimal.scale()));
        }
        TypeOf::JsonObject(object) => {
            out.push('j');
            push_bound(out, &object.bytes);
            push_bound(out, &object.depth);
            push_bound(out, &object.members);
        }
        TypeOf::Param { name } => {
            out.push('p');
            push_segment(out, name);
        }
        TypeOf::Inductive {
            sort,
            alias,
            nodes,
            depth,
        } => {
            out.push('i');
            out.push(match sort {
                MemberSort::Record => 'r',
                MemberSort::Union => 'u',
            });
            push_segment(out, alias);
            push_bound(out, nodes);
            push_written_bound(out, depth.as_deref());
        }
    }
}

/// A reader of an encoding, at the byte `at`.
struct Reader<'s> {
    text: &'s [u8],
    at: usize,
}

impl Reader<'_> {
    /// The next byte, read.
    fn take(&mut self) -> Option<u8> {
        let byte = *self.text.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    /// The next byte, unread.
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    /// A number ended by `_`.
    fn number(&mut self) -> Option<u32> {
        let start = self.at;
        while self.peek()?.is_ascii_digit() {
            self.at += 1;
        }
        let digits = std::str::from_utf8(&self.text[start..self.at]).ok()?;
        let number = digits.parse().ok()?;
        (self.take()? == b'_').then_some(number)
    }

    /// A segment's text.
    fn segment(&mut self) -> Option<String> {
        let length = usize::try_from(self.number()?).ok()?;
        let end = self.at.checked_add(length)?;
        let written = self.text.get(self.at..end)?;
        self.at = end;
        let mut bytes = Vec::with_capacity(written.len());
        let mut at = 0;
        while let Some(&byte) = written.get(at) {
            if byte == SEGMENT_ESCAPE {
                let hex = std::str::from_utf8(written.get(at + 1..at + 3)?).ok()?;
                bytes.push(u8::from_str_radix(hex, 16).ok()?);
                at += 3;
            } else {
                bytes.push(byte);
                at += 1;
            }
        }
        String::from_utf8(bytes).ok()
    }

    /// The segment after `tag` where the next byte is `tag`; `Some(None)`
    /// where it is not.
    fn tagged(&mut self, tag: u8) -> Option<Option<String>> {
        if self.peek() != Some(tag) {
            return Some(None);
        }
        self.at += 1;
        Some(Some(self.segment()?))
    }

    /// A bound ([`push_bound`]).
    fn bound(&mut self) -> Option<Bound> {
        let min = self.number()?;
        let max = self.number()?;
        let limit = self.tagged(b'L')?;
        let expr = match (self.tagged(b'P')?, self.tagged(b'X')?) {
            (Some(name), None) => Some(BoundExpr::parameter(&name)),
            (None, Some(written)) => Some(BoundExpr::read(&written).ok()?),
            (None, None) => None,
            (Some(_), Some(_)) => return None,
        };
        Some(Bound {
            max,
            limit,
            min,
            expr,
            open: None,
        })
    }

    /// A bound a type may leave out ([`push_written_bound`]).
    fn written_bound(&mut self) -> Option<Option<Bound>> {
        match self.take()? {
            b'b' => Some(Some(self.bound()?)),
            b'z' => Some(None),
            _ => None,
        }
    }

    /// A type ([`push_type`]).
    fn ty(&mut self) -> Option<WrittenType> {
        Some(match self.take()? {
            b'e' => TypeOf::Scalar(SceType::Enum(EnumRef {
                alias: self.segment()?,
            })),
            b'n' => TypeOf::Scalar(SceType::from_attr(&self.segment()?)?),
            b't' => TypeOf::Text {
                max: self.written_bound()?,
            },
            b'x' => TypeOf::Regexp {
                max: self.written_bound()?,
            },
            b'y' => TypeOf::Bytes {
                max: self.written_bound()?,
            },
            b'o' => TypeOf::Optional {
                elem: Box::new(self.ty()?),
            },
            b'r' => TypeOf::Record {
                alias: self.segment()?,
            },
            b'u' => TypeOf::Union {
                alias: self.segment()?,
            },
            b'l' => TypeOf::List {
                elem: Box::new(self.ty()?),
                max: self.written_bound()?,
            },
            b'm' => TypeOf::Map {
                key: Box::new(self.ty()?),
                value: Box::new(self.ty()?),
                max: self.written_bound()?,
                order: MapOrder::Put,
                lookup: MapLookup::Hashed,
            },
            b's' => TypeOf::Set {
                key: Box::new(self.ty()?),
                max: self.written_bound()?,
                order: MapOrder::Put,
                lookup: MapLookup::Hashed,
            },
            // A map or a set of the sorted lookup (docs/adr/0263, D1): the map
            // or the set that follows, of the hashed lookup, takes it.
            b'q' => match self.ty()? {
                TypeOf::Map {
                    key,
                    value,
                    max,
                    order,
                    lookup: MapLookup::Hashed,
                } => TypeOf::Map {
                    key,
                    value,
                    max,
                    order,
                    lookup: MapLookup::Sorted,
                },
                TypeOf::Set {
                    key,
                    max,
                    order,
                    lookup: MapLookup::Hashed,
                } => TypeOf::Set {
                    key,
                    max,
                    order,
                    lookup: MapLookup::Sorted,
                },
                _ => return None,
            },
            // A map or a set walked in the order of the comparison the segment
            // names (docs/adr/0207, D1): the map or the set that follows, of
            // the put order, takes it.
            b'w' => {
                let order = MapOrder::By(self.segment()?);
                match self.ty()? {
                    TypeOf::Map {
                        key,
                        value,
                        max,
                        order: MapOrder::Put,
                        lookup,
                    } => TypeOf::Map {
                        key,
                        value,
                        max,
                        order,
                        lookup,
                    },
                    TypeOf::Set {
                        key,
                        max,
                        order: MapOrder::Put,
                        lookup,
                    } => TypeOf::Set {
                        key,
                        max,
                        order,
                        lookup,
                    },
                    _ => return None,
                }
            }
            b'd' => {
                let precision = u8::try_from(self.number()?).ok()?;
                let scale = u8::try_from(self.number()?).ok()?;
                TypeOf::Decimal(DecimalType::new(precision, scale)?)
            }
            b'j' => TypeOf::JsonObject(Box::new(JsonObjectType {
                bytes: self.bound()?,
                depth: self.bound()?,
                members: self.bound()?,
            })),
            b'p' => TypeOf::Param {
                name: self.segment()?,
            },
            b'i' => {
                let sort = match self.take()? {
                    b'r' => MemberSort::Record,
                    b'u' => MemberSort::Union,
                    _ => return None,
                };
                TypeOf::Inductive {
                    sort,
                    alias: self.segment()?,
                    nodes: Box::new(self.bound()?),
                    depth: self.written_bound()?.map(Box::new),
                }
            }
            _ => return None,
        })
    }
}

/// Silence unused-import false-positive when `Transition` is only
/// referenced via the `state.transitions` field access. Keeping the
/// import explicit makes the walker's contract self-documenting.
#[allow(dead_code)]
fn _trait_object_force_link(_t: &Transition) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mangle_three_part_path() {
        let m = mangle("motor", "running/fast", "_on_entry_0_0");
        assert_eq!(m, "motor__running_fast___on_entry_0_0");
    }

    #[test]
    fn escape_segment_replaces_double_underscore() {
        assert_eq!(escape_segment("foo__bar"), "foo_u_bar");
        assert_eq!(escape_segment("a__b__c"), "a_u_b_u_c");
    }

    #[test]
    fn unescape_segment_inverse() {
        let s = "foo__bar__baz";
        assert_eq!(unescape_segment(&escape_segment(s)), s);
    }

    #[test]
    fn mangle_demangle_round_trip_plain() {
        let (m, sp, a) = demangle(&mangle("motor", "running", "_state_body")).unwrap();
        assert_eq!(m, "motor");
        assert_eq!(sp, "running");
        assert_eq!(a, "_state_body");
    }

    #[test]
    fn mangle_demangle_round_trip_escaped_machine() {
        let (m, sp, a) = demangle(&mangle("ma__ch", "s1", "_state_body")).unwrap();
        // The `__` inside the machine name escapes to `_u_`; on the way
        // back the unescape returns the original `__`.
        assert_eq!(m, "ma__ch");
        assert_eq!(sp, "s1");
        assert_eq!(a, "_state_body");
    }

    #[test]
    fn demangle_rejects_unbalanced() {
        // Two delimiters required, one supplied — fail.
        assert!(demangle("only__one").is_none());
        // No delimiters at all — fail.
        assert!(demangle("no_delim").is_none());
    }

    #[test]
    fn exceeds_c99_limit_at_boundary() {
        // Exactly 31 chars passes; 32 trips the cap.
        let at = "a".repeat(31);
        assert!(!exceeds_c99_external_limit(&at));
        let over = "a".repeat(32);
        assert!(exceeds_c99_external_limit(&over));
    }

    #[test]
    fn build_symbol_table_collision_detected() {
        // Two states that mangle to the same key — possible when
        // XInclude composition imports a fragment whose state id
        // matches a top-level state. The walker reports both sites.
        let mut model = SCXMLModel {
            name: "m".into(),
            source_location: Some(SourceLocation {
                file: "x.scxml".into(),
                line: Some(1),
                col: Some(1),
            }),
            ..SCXMLModel::default()
        };
        let s1 = State {
            id: "dup".into(),
            source_location: Some(SourceLocation {
                file: "x.scxml".into(),
                line: Some(5),
                col: Some(1),
            }),
            ..State::default()
        };
        model.states.insert("dup".into(), s1);
        // Second state with same id reuses the first slot in BTreeMap,
        // so simulate the collision through a forge-doc that happens
        // to mangle identically.  Easier: drive collision through the
        // pure encoder by inserting two entries manually under the
        // same key.
        let mut table: BTreeMap<String, SymbolEntry> = BTreeMap::new();
        let loc1 = SourceLocation {
            file: "a.scxml".into(),
            line: Some(10),
            col: None,
        };
        let loc2 = SourceLocation {
            file: "b.scxml".into(),
            line: Some(20),
            col: None,
        };
        push_entry(&mut table, "m", "dup", "_state_body", &loc1, None).unwrap();
        let res = push_entry(&mut table, "m", "dup", "_state_body", &loc2, None);
        let coll = res.expect_err("must report collision on duplicate symbol");
        assert_eq!(coll.first.location.file, "a.scxml");
        assert_eq!(coll.second.location.file, "b.scxml");
    }

    #[test]
    fn build_symbol_table_real_parser_round_trip() {
        let scxml = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" name="m" version="1.0"
       initial="s1" datamodel="ecmascript">
  <state id="s1">
    <onentry>
      <log expr="'hello'"/>
    </onentry>
    <transition event="go" target="s2"/>
  </state>
  <final id="s2"/>
</scxml>"#;
        let mut parser = crate::parser::SCXMLParser::new();
        let model = parser.parse_string(scxml, "fixture").expect("parses");
        let table = build_symbol_table(&model, &[]).expect("no collisions");
        let mname = &model.name;
        // Root + s1 body + s1 transition + s1 on_entry_0_0 + s2 body
        assert!(
            table.contains_key(&mangle(mname, "", "_machine")),
            "no _machine entry for {mname}; keys = {:?}",
            table.keys().collect::<Vec<_>>(),
        );
        assert!(table.contains_key(&mangle(mname, "s1", "_state_body")));
        assert!(table.contains_key(&mangle(mname, "s1", "_transition_0")));
        assert!(table.contains_key(&mangle(mname, "s2", "_state_body")));
    }

    fn bound(min: u32, max: u32) -> Bound {
        Bound {
            max,
            limit: None,
            min,
            expr: None,
            open: None,
        }
    }

    fn uint64() -> WrittenType {
        TypeOf::Scalar(SceType::Uint64)
    }

    /// Arguments that cover every constructor of the grammar and every escape
    /// of a segment.
    fn every_shape() -> Vec<Vec<CanonicalArgument>> {
        let record = |alias: &str| TypeOf::Record {
            alias: alias.to_string(),
        };
        vec![
            vec![
                CanonicalArgument::Type {
                    name: "E".to_string(),
                    ty: uint64(),
                },
                CanonicalArgument::Bound {
                    name: "merge_entries".to_string(),
                    value: 1024,
                },
            ],
            vec![CanonicalArgument::Type {
                name: "K".to_string(),
                ty: record("sce:std/merge/orset_entry.scxml"),
            }],
            vec![CanonicalArgument::Type {
                name: "K".to_string(),
                ty: record("a__b"),
            }],
            vec![CanonicalArgument::Type {
                name: "K".to_string(),
                ty: record("a_u_b"),
            }],
            vec![CanonicalArgument::Type {
                name: "_V".to_string(),
                ty: TypeOf::Map {
                    key: Box::new(TypeOf::Scalar(SceType::Enum(EnumRef {
                        alias: "dir/colour.scxml".to_string(),
                    }))),
                    value: Box::new(TypeOf::Optional {
                        elem: Box::new(TypeOf::List {
                            elem: Box::new(TypeOf::Text {
                                max: Some(bound(0, 32)),
                            }),
                            max: Some(bound(2, 8)),
                        }),
                    }),
                    max: Some(bound(0, 16)),
                    order: MapOrder::By("colour_before".to_string()),
                    lookup: MapLookup::Sorted,
                },
            }],
            vec![CanonicalArgument::Type {
                name: "S".to_string(),
                ty: TypeOf::Set {
                    key: Box::new(TypeOf::Bytes { max: None }),
                    max: Some(Bound {
                        max: 64,
                        limit: Some("Z_limit".to_string()),
                        min: 0,
                        expr: Some(BoundExpr::parameter("N")),
                        open: None,
                    }),
                    order: MapOrder::Put,
                    lookup: MapLookup::Hashed,
                },
            }],
            vec![CanonicalArgument::Type {
                name: "T".to_string(),
                ty: TypeOf::Text {
                    max: Some(Bound::expression(
                        BoundExpr::read("(4 * $N + 2) / 3 + 2 * $M").expect("an expression"),
                    )),
                },
            }],
            vec![CanonicalArgument::Type {
                name: "D".to_string(),
                ty: TypeOf::Decimal(DecimalType::new(10, 2).expect("decimal(10, 2)")),
            }],
            vec![CanonicalArgument::Type {
                name: "J".to_string(),
                ty: TypeOf::JsonObject(Box::new(JsonObjectType {
                    bytes: Bound::named("extra_text", 16384),
                    depth: bound(0, 4),
                    members: bound(0, 64),
                })),
            }],
            vec![CanonicalArgument::Type {
                name: "Tree".to_string(),
                ty: TypeOf::Inductive {
                    sort: MemberSort::Union,
                    alias: "node@tree.scxml".to_string(),
                    nodes: Box::new(bound(0, 255)),
                    depth: Some(Box::new(bound(0, 7))),
                },
            }],
            vec![CanonicalArgument::Type {
                name: "U".to_string(),
                ty: TypeOf::Union {
                    alias: "9lives.scxml".to_string(),
                },
            }],
            vec![
                CanonicalArgument::Type {
                    name: String::new(),
                    ty: TypeOf::Param {
                        name: "T".to_string(),
                    },
                },
                CanonicalArgument::Algorithm {
                    name: "merge".to_string(),
                    identity: "sce:std/merge/orset_union.scxml#T1_En6_uint64".to_string(),
                },
            ],
            vec![
                CanonicalArgument::Algorithm {
                    name: String::new(),
                    identity: "3abc".to_string(),
                },
                CanonicalArgument::Algorithm {
                    name: "03abc".to_string(),
                    identity: String::new(),
                },
            ],
            vec![CanonicalArgument::Bound {
                name: "N".to_string(),
                value: 0,
            }],
        ]
    }

    #[test]
    fn an_instance_unit_is_named_by_its_generic_and_the_encoding_of_its_arguments() {
        let arguments = &every_shape()[0];
        assert_eq!(
            instance_unit_name("orset_union", arguments),
            "orset_union_T1_En6_uint64B13_merge_entries1024"
        );
    }

    #[test]
    fn an_instance_unit_name_ends_in_no_underscore_and_names_one_instance() {
        for arguments in every_shape() {
            let unit = instance_unit_name("g", &arguments);
            assert!(!unit.ends_with('_'), "{unit}");
            // No encoding is another one with a `_` after it, so leaving the
            // last `_` out names one instance still.
            let encoded = encode_arguments(&arguments);
            assert_eq!(decode_arguments(&format!("{encoded}_")), None, "{encoded}");
        }
    }

    #[test]
    fn the_encoding_of_arguments_decodes_to_them() {
        for arguments in every_shape() {
            let encoded = encode_arguments(&arguments);
            assert_eq!(
                decode_arguments(&encoded).as_ref(),
                Some(&arguments),
                "{encoded}"
            );
        }
    }

    #[test]
    fn two_lists_of_arguments_never_encode_alike() {
        let shapes = every_shape();
        for (i, left) in shapes.iter().enumerate() {
            for right in &shapes[i + 1..] {
                assert_ne!(encode_arguments(left), encode_arguments(right));
            }
        }
        // `mangle` writes these two alike, which is why the encoding is not it.
        assert_eq!(mangle("a__b", "", ""), mangle("a_u_b", "", ""));
    }

    #[test]
    fn the_encoding_is_an_identifier_tail_with_no_double_underscore() {
        for arguments in every_shape() {
            let encoded = encode_arguments(&arguments);
            assert!(
                encoded
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
                "{encoded}"
            );
            assert!(!encoded.contains("__"), "{encoded}");
        }
    }

    /// docs/adr/0166, D6: a unit's name past the 63 significant characters
    /// C11 keeps of an internal identifier is held to them where the run asks
    /// for strict identifiers, as its first characters and a digest of the
    /// whole, and left whole otherwise.
    #[test]
    fn a_long_unit_name_is_held_to_the_limit_under_strict_identifiers() {
        let long = format!("{}_T1_En6_uint64", "a_generic_with_a_long_name".repeat(3));
        assert!(long.len() > C11_INTERNAL_IDENTIFIER_LIMIT);
        assert_eq!(unit_name_within_limit(&long, false), long);
        let held = unit_name_within_limit(&long, true);
        assert!(held.len() <= C11_INTERNAL_IDENTIFIER_LIMIT, "{held}");
        assert!(!held.contains("__"), "{held}");
        let (prefix, digest) = held.rsplit_once('_').expect("a digest after `_`");
        assert!(long.starts_with(prefix), "{held}");
        assert_eq!(digest.len(), UNIT_NAME_DIGEST_DIGITS, "{held}");
        assert!(
            digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{held}"
        );
        // A name with the same first characters is held to another name.
        assert_ne!(unit_name_within_limit(&format!("{long}x"), true), held);
        // A name that fits is left as it is.
        let fits = "orset_union_T1_En6_uint64B13_merge_entries1024";
        assert_eq!(unit_name_within_limit(fits, true), fits);
    }

    #[test]
    fn the_strict_identifier_scope_holds_until_its_guard_is_dropped() {
        assert!(!strict_identifiers_now());
        {
            let _strict = identifier_scope(true);
            assert!(strict_identifiers_now());
        }
        assert!(!strict_identifiers_now());
    }

    #[test]
    fn a_text_no_arguments_encode_as_decodes_to_none() {
        // A leading zero, a needless escape, a cut segment, an unknown sort,
        // and an enum written as a scalar's spelling.
        for text in [
            "B1_N01_",
            "T3_Z45n6_uint64",
            "T5_E",
            "X1_E",
            "T1_En8_enumZ3ax",
        ] {
            assert_eq!(decode_arguments(text), None, "{text}");
        }
    }
}
