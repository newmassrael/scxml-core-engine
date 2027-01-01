// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Structured error hierarchy for the SCE Mesh pipeline.
//
// Each variant maps to a pipeline stage:
//   Deploy         → stage 1 (deploy.yaml parsing)
//   External       → stage 1b (vsomeip.json / zenoh.json5 parsing + 3-way check)
//   Topology       → stage 2 (target resolution + validation)
//   Codegen        → stage 3 (template rendering)
//   Io             → cross-cutting filesystem errors

use std::path::PathBuf;

use crate::forge::error::{CarriedError, ForgeError};
use crate::mesh::deploy_marks::{DeployKeyPath, DeployMarks, Mark};

/// Render the " — closest legal key: `x`" clause for
/// [`DeployError::UnknownBindingField`], or the empty string when nothing
/// in the legal set is near enough to be a plausible slip.
///
/// `candidates` arrives closest-first, so only the head is a suggestion
/// candidate. The threshold scales with the key's length: one edit for a
/// short name, up to a third of the characters for a long one, so
/// `deadline_msec` → `deadline_ms` (two edits over eleven characters) is
/// still named while an unrelated word is not.
///
/// Lives here rather than at the construction site because it is a
/// display concern: carrying the rendered clause on the variant would
/// cost a `String` in every `Result<_, DeployError>` in the crate.
fn closest_legal_key_clause(field: &str, candidates: &[String]) -> String {
    match candidates.first() {
        Some(name) if crate::near_miss::edit_distance(field, name) <= (name.len() / 3).max(1) => {
            format!(" \u{2014} closest legal key: `{name}`")
        }
        _ => String::new(),
    }
}

/// Top-level error for the mesh code-generation pipeline.
///
/// Variants correspond to pipeline stages so callers can react
/// programmatically (distinct CLI exit codes, IDE diagnostics, etc.)
/// without parsing error message strings.
// `Deploy` and `Topology` carry the two stage enums whose largest
// variants land above clippy's `result_large_err` 128 B threshold
// (DeployError 128 B, TopologyError 128 B); both are boxed so
// `Result<_, MeshError>` returns no longer flag. `External` (104 B)
// and `Codegen` (72 B) stay inline because they fit under the
// budget without an extra allocation. The boxed variants drop
// `#[from]` because thiserror's derive cannot bridge `T → Box<T>` —
// hand-written `From` impls below cover both unboxed and boxed
// argument shapes so `?` propagation still works either way.
#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error(transparent)]
    Deploy(Box<DeployError>),

    #[error(transparent)]
    External(#[from] ExternalConfigError),

    #[error(transparent)]
    Topology(Box<TopologyError>),

    #[error(transparent)]
    Codegen(#[from] CodegenError),

    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl MeshError {
    /// Where in the machine's document a refusal of the document stands, for
    /// one the mesh stage judges against a statement of it: a value held to the
    /// journal's facts written on an event that is no entry of the machine
    /// (docs/adr/0114, D1). `None` for every other refusal, which is placed in
    /// the deployment ([`DeployError::mark_in`]) or nowhere.
    pub fn document_location(&self) -> Option<&crate::forge::error::SourceLocation> {
        match self {
            Self::Codegen(
                CodegenError::JournalMismatch { at, .. }
                | CodegenError::JournalReadRefused { at, .. },
            ) => at.as_ref(),
            _ => None,
        }
    }
}

/// The mesh stands above the forge pipeline, so an error of it is carried there
/// ([`CarriedError`]).
impl From<MeshError> for ForgeError {
    fn from(err: MeshError) -> Self {
        Self::Mesh(CarriedError::new(err))
    }
}

impl From<Box<MeshError>> for ForgeError {
    fn from(err: Box<MeshError>) -> Self {
        Self::from(*err)
    }
}

impl From<DeployError> for MeshError {
    fn from(err: DeployError) -> Self {
        Self::Deploy(Box::new(err))
    }
}

impl From<Box<DeployError>> for MeshError {
    fn from(err: Box<DeployError>) -> Self {
        Self::Deploy(err)
    }
}

impl From<TopologyError> for MeshError {
    fn from(err: TopologyError) -> Self {
        Self::Topology(Box::new(err))
    }
}

impl From<Box<TopologyError>> for MeshError {
    fn from(err: Box<TopologyError>) -> Self {
        Self::Topology(err)
    }
}

// ── Stage 1: deploy.yaml parsing ─────────────────────────────

/// Why a `transport_binding:` value was rejected by
/// [`DeployError::PartitionTransportBindingUnsupported`]. Two shapes
/// share one diagnostic code (§mesh-14 L2729-2730); this enum keeps them
/// structurally distinguishable without forcing consumers to
/// substring-grep the prose.
///
/// The `Display` impl emits the exact phrases the §mesh-14 diagnostic
/// template splices via `{failure}`, so the generated JSON payload is
/// byte-identical to the pre-typed `reason: String` shape — the goal
/// of this refactor is drift-trap closure, not message change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartitionTransportBindingFailure {
    /// The transport name is not in the implemented registry. The
    /// known set is carried so the diagnostic can list valid names
    /// without the enum needing a back-reference to
    /// [`crate::mesh::transport`]; callers pass
    /// `implemented_names()` at construction time.
    Unknown { known_names: Vec<String> },
    /// The transport is registered but its
    /// [`crate::mesh::transport::TransportDescriptor::supports_inter_partition_ipc`]
    /// flag is `false`. Carries the transport name for the message
    /// template, quoted identically to the previous `format!(...)` output.
    Incapable { transport: String },
}

impl std::fmt::Display for PartitionTransportBindingFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown { known_names } => write!(
                f,
                "unknown transport name (known implemented transports: {})",
                known_names.join(", ")
            ),
            Self::Incapable { transport } => write!(
                f,
                "transport '{transport}' does not carry inter-partition IPC \
                 (supports_inter_partition_ipc = false)"
            ),
        }
    }
}

/// Why a cross-device `<invoke type="scxml" src="#<peer>">` deploy
/// declaration was rejected by
/// [`DeployError::ScxmlInvokeCrossDeviceTransport`] (SCE_MESH.md §mesh-9.6).
/// The shapes are structurally distinct so tests + IDE
/// diagnostics can match without prose-parsing:
///
/// - `MissingBinding` — parent declares no `bindings["#<peer>"]` entry
///   at all; the cross-device invoke has no transport declaration.
/// - `TransportIncapable` — binding present but names `shm` or `local`,
///   transports that cannot cross a device boundary (shm segments are
///   pid-namespaced; local is in-process).
/// - `TransportUnwired` — binding names a structurally capable
///   transport (someip / zenoh_keyexpr / dds) but the C++ wire-14/20 dispatch
///   has not yet landed for it. Same precedent as §mesh-16.5's
///   `partition-wire21-custom-tcp-unimplemented`: reject at build time
///   rather than silent runtime fallback.
/// - `TransportListenMissing` — binding selects a wired transport
///   whose device-shared server model requires a `listen:` endpoint
///   on the named device (today: custom_tcp on parent or peer), but
///   the device's `transports.<transport>` config omits it. Without
///   `listen:` the generated `TransportRouter` skips the Server
///   emission, so wire-15/16/18/20 replies (parent-side) or
///   wire-14/17/19 requests (worker-side) have no inbound channel —
///   silent send-only failure. The device field names which side is
///   missing the config so the fix is unambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScxmlInvokeCrossDeviceFailure {
    MissingBinding,
    TransportIncapable { transport: String },
    TransportUnwired { transport: String },
    TransportListenMissing { transport: String, device: String },
}

impl std::fmt::Display for ScxmlInvokeCrossDeviceFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingBinding => write!(
                f,
                "parent declares no `bindings[\"#<peer>\"]` entry for the cross-device peer"
            ),
            Self::TransportIncapable { transport } => write!(
                f,
                "transport '{transport}' cannot cross a device boundary \
                 (shm segments are pid-namespaced; local is in-process)"
            ),
            Self::TransportUnwired { transport } => write!(
                f,
                "transport '{transport}' is structurally capable but \
                 cross-device wire-14/20 dispatch has not landed for it \
                 yet (shm same-device and custom_tcp are the wired paths)"
            ),
            Self::TransportListenMissing { transport, device } => write!(
                f,
                "transport '{transport}' requires `transports.{transport}.listen:` \
                 on device '{device}' so the device-shared server can receive \
                 the reply stream (parent) or request stream (worker); without it \
                 the generated TransportRouter skips the Server emission and the \
                 inbound direction is silently dropped"
            ),
        }
    }
}

/// Payload for [`DeployError::ScxmlInvokeCrossDeviceTransport`].
/// Extracted into a standalone struct + `Box` so the parent enum
/// stays under clippy's `result_large_err` 128 B threshold — the
/// inline form was 144 B (4×String + ScxmlInvokeCrossDeviceFailure)
/// which made `Result<_, DeployError>` flag everywhere it was
/// returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScxmlInvokeCrossDeviceTransportPayload {
    pub parent: String,
    pub peer: String,
    pub parent_device: String,
    pub peer_device: String,
    pub failure: ScxmlInvokeCrossDeviceFailure,
}

/// Payload for [`DeployError::LinkDriverClassMismatch`]. Extracted
/// for the same reason as
/// [`ScxmlInvokeCrossDeviceTransportPayload`]: the inline form was
/// 168 B (6×String + `Vec<String>`) and dominated DeployError's enum
/// size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDriverClassMismatchPayload {
    pub machine: String,
    pub link_name: String,
    pub driver: String,
    /// `<sce:link-class>` value as authored on the forge side.
    pub declared_class: String,
    /// Driver-implied class per the KNOWN_DRIVERS allowlist.
    pub expected_class: String,
    /// 1-element vec carrying the driver name that matches the
    /// declared class (the inverse map from class → driver).
    /// `Fix::ReplaceOneOf` single-axis repair — the deploy-side
    /// driver swap. The forge-side class swap is a parallel
    /// valid path the prose names but the structured fix only
    /// carries one axis per non-overlap-class invariant.
    pub driver_candidates: Vec<String>,
}

/// Payload for [`DeployError::InvalidServer`], boxed for the same
/// `clippy::result_large_err` threshold reason as
/// [`ScxmlInvokeCrossDeviceTransportPayload`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidServerPayload {
    pub device: String,
    /// The server, by its name under the device's `servers:`.
    pub server: String,
    /// The key the refusal is of, under the server's entry; none for the
    /// entry itself.
    pub keys: Vec<String>,
    /// The item of the list at `keys` the refusal is of, when it is of one.
    pub value: Option<String>,
    pub reason: String,
}

impl InvalidServerPayload {
    /// The key of the deployment the refusal stands on.
    fn key_path(&self) -> DeployKeyPath {
        let server = DeployKeyPath::device(&self.device)
            .key("servers")
            .key(&self.server);
        let path = self.keys.iter().fold(server, |path, key| path.key(key));
        match &self.value {
            Some(value) => path.value(value),
            None => path,
        }
    }

    /// What the refusal is of, as its message names it.
    fn place(&self) -> String {
        match (self.keys.join("."), &self.value) {
            (keys, _) if keys.is_empty() => "its entry".to_string(),
            (keys, Some(value)) => format!("'{value}' of its `{keys}:`"),
            (keys, None) => format!("its `{keys}:`"),
        }
    }
}

/// Payload for [`DeployError::SubscribableUnsigned`], boxed for the same
/// reason as [`ScxmlInvokeCrossDeviceTransportPayload`]: the inline form was
/// 136 B (five `String`s and a `&'static str`) and made
/// `Result<_, DeployError>` flag everywhere it was returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribableUnsignedPayload {
    /// The machine whose binding does not sign the subscriptions.
    pub machine: String,
    /// The binding, by its target as the deployment writes it.
    pub binding: String,
    /// The key of the binding the refusal stands on.
    pub field: &'static str,
    /// The machine that publishes the value.
    pub publisher: String,
    /// The value of the publisher's `subscribable:`.
    pub value: String,
    /// What the binding writes, or leaves out, that does not sign them.
    pub reason: String,
}

/// Payload for [`CodegenError::SubscribableCursorsExceedBody`], boxed for the
/// same reason as [`ScxmlInvokeCrossDeviceTransportPayload`]: the inline form
/// was 120 B (five `String`s), the largest of the enum, and carried
/// `MeshError` with it, and `DeployMutationError`, which holds one beside its
/// stage, to clippy's `result_large_err` threshold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribableCursorsExceedBodyPayload {
    /// The machine that publishes the value.
    pub machine: String,
    /// The value of the machine's `subscribable:`.
    pub value: String,
    /// The machine whose instances hold the cursors.
    pub audience: String,
    /// The binding whose `max_body_bytes` the cursors pass.
    pub binding: String,
    /// The bytes counted, or why a cursor has no largest size.
    pub reason: String,
}

/// What a link's entry wrote of `bind` and `listeners`, where it did not
/// write exactly one of the two ([`DeployError::LinkEndpointNotExactlyOne`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEndpointsWritten {
    /// Neither key: the link is bound nowhere.
    Neither,
    /// Both keys: the link is bound at one endpoint and at one for each
    /// listener, and only one of the two can be what the host binds.
    Both,
}

impl LinkEndpointsWritten {
    /// The word a diagnostic's id tells the two apart by.
    pub fn key(self) -> &'static str {
        match self {
            Self::Neither => "neither",
            Self::Both => "both",
        }
    }
}

impl std::fmt::Display for LinkEndpointsWritten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Neither => write!(f, "writes neither `bind` nor `listeners`"),
            Self::Both => write!(f, "writes both `bind` and `listeners`"),
        }
    }
}

/// EventSchema cross-machine validation — distinguishes the
/// three shapes a cross-machine EventSchema mismatch can take so
/// consumers can match without substring-greping the `Display` prose.
/// The `Display` impl emits the exact phrases spliced into the outer
/// `DeployError::EventSchemaMismatch` `{reason}` placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventSchemaMismatchReason {
    /// Both machines declare an EventSchema for the event, and the two are not
    /// revisions of one schema ([`crate::forge::schema_revision::divergence`],
    /// docs/adr/0044): a field both declare is declared differently (a
    /// widening to `optional<T>` the other side's revision cannot hold
    /// included, docs/adr/0055), or a field one declares is missing from the
    /// other at a revision that has it. Two
    /// revisions of one schema are not refused: a receiver reads an older
    /// sender's delivery through its defaults and walks past the fields a newer
    /// sender adds.
    NotOneSchema {
        /// The sender's `sce:revision` (1 when it declares none).
        sender_revision: u32,
        /// The receiver's `sce:revision` (1 when it declares none).
        receiver_revision: u32,
        /// Where the two part, the sender as the first schema and the receiver
        /// as the second. Boxed: held inline it is the largest field of
        /// any `DeployError`, which every deploy check returns in its `Result`.
        divergence: Box<crate::forge::schema_revision::Divergence>,
    },
    /// Sender declares an EventSchema for the event; receiver does
    /// not. The receiver would observe a dynamically-shaped payload
    /// where the sender promised a typed one.
    SenderOnly,
    /// Receiver declares an EventSchema for the event; sender does
    /// not. The sender's `<param>` set is unvalidated where the
    /// receiver expects a typed contract.
    ReceiverOnly,
}

impl std::fmt::Display for EventSchemaMismatchReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotOneSchema {
                sender_revision,
                receiver_revision,
                divergence,
            } => write!(
                f,
                "the two are not revisions of one schema: {}",
                parting_text(divergence, *sender_revision, *receiver_revision)
            ),
            Self::SenderOnly => write!(
                f,
                "sender declares an EventSchema but receiver does not (partial coverage)"
            ),
            Self::ReceiverOnly => write!(
                f,
                "receiver declares an EventSchema but sender does not (partial coverage)"
            ),
        }
    }
}

/// Where two schemas part, the sender's the first and at `sender_revision`, the
/// receiver's at `receiver_revision`: the clause a refusal states after "the two
/// are not revisions of one schema: ". Two records a field holds part in the same
/// words, each record at its own revision, so a parting inside a record reads as
/// one at the top, one field deeper.
fn parting_text(
    divergence: &crate::forge::schema_revision::Divergence,
    sender_revision: u32,
    receiver_revision: u32,
) -> String {
    use crate::forge::schema_revision::{Divergence, Party};
    match divergence {
        Divergence::Redeclared {
            field,
            first,
            second,
        } => format!(
            "both declare field '{field}' (sender revision {sender_revision}, receiver revision \
             {receiver_revision}) and declare it differently: the sender as {first}, the receiver \
             as {second}; two revisions declare a field alike (its type, bound, sce:since, \
             sce:default and sce:optional-since), or one as T and the other as optional<T> \
             widened at a revision past that of the one declaring T"
        ),
        Divergence::Missing { field, since, from } => {
            let (declares, declares_revision, lacks, lacks_revision) = match from {
                Party::Second => ("sender", sender_revision, "receiver", receiver_revision),
                Party::First => ("receiver", receiver_revision, "sender", sender_revision),
            };
            format!(
                "the {declares} (revision {declares_revision}) declares field '{field}' as of \
                 revision {since}, and the {lacks} (revision {lacks_revision}, which includes \
                 revision {since}) does not declare it; a later revision keeps every field of an \
                 earlier one"
            )
        }
        Divergence::Enum {
            field,
            first_revision,
            second_revision,
            divergence,
        } => format!(
            "field '{field}' is of an enum the two hold as two enums, not two revisions of one \
             (sender enum revision {first_revision}, receiver enum revision {second_revision}): \
             {}",
            enum_parting_text(divergence)
        ),
        Divergence::Within { field, inside } => format!(
            "both declare field '{field}' (sender revision {sender_revision}, receiver revision \
             {receiver_revision}) and the two part inside it: {}",
            inside_text(inside)
        ),
    }
}

/// Where two enums of one field part, the sender's the first: the clause a
/// refusal states after naming the field and the two enums' revisions.
fn enum_parting_text(divergence: &crate::forge::schema_revision::EnumDivergence) -> String {
    use crate::forge::schema_revision::{EnumDivergence, Party};
    match divergence {
        EnumDivergence::Carrier => {
            "they declare another sce:underlying-type or sce:strict-variants".to_string()
        }
        EnumDivergence::Redeclared { variant } => format!(
            "both declare variant '{variant}' and declare it differently (its value or sce:since)"
        ),
        EnumDivergence::Missing {
            variant,
            since,
            from,
        } => {
            let (declares, lacks) = match from {
                Party::Second => ("sender's", "receiver's"),
                Party::First => ("receiver's", "sender's"),
            };
            format!(
                "the {declares} enum declares variant '{variant}' as of revision {since}, and the \
                 {lacks}, at a revision that includes it, does not declare it; a later revision \
                 keeps every variant of an earlier one"
            )
        }
    }
}

/// Where two declarations of one field part inside a record or a union the field
/// holds, the sender's the first (docs/adr/0086, section 10.3).
fn inside_text(inside: &crate::forge::schema_revision::Inside) -> String {
    use crate::forge::schema_revision::Inside;
    match inside {
        Inside::Lineage { first, second } => format!(
            "the sender's holds a record of the schema of event '{first}' and the receiver's a \
             record of the schema of event '{second}', two record schemas and not two revisions \
             of one; a record inside a field grows only by its own schema's revisions"
        ),
        Inside::Record {
            first_revision,
            second_revision,
            divergence,
        } => format!(
            "the records it holds are not revisions of one record schema: {}",
            parting_text(divergence, *first_revision, *second_revision)
        ),
        Inside::Union(union) => format!(
            "the unions it holds are not revisions of one union: {}",
            union_parting_text(union)
        ),
    }
}

/// Where two unions a field holds part, the sender's the first (docs/adr/0092,
/// section 8).
fn union_parting_text(union: &crate::forge::schema_revision::UnionDivergence) -> String {
    use crate::forge::schema_revision::UnionDivergence;
    match union {
        UnionDivergence::TagKey { first, second } => format!(
            "the sender's writes its tag under '{first}' and the receiver's under '{second}'"
        ),
        UnionDivergence::Tag(divergence) => format!(
            "their tag enums are not revisions of one enum: {}",
            enum_parting_text(divergence)
        ),
        UnionDivergence::CaseMoved { variant } => format!(
            "the case '{variant}' holds a record of another schema on one side, or a record on \
             one side and none on the other"
        ),
        UnionDivergence::CaseRecord {
            variant,
            first_revision,
            second_revision,
            divergence,
        } => format!(
            "the records the case '{variant}' holds are not revisions of one record schema: {}",
            parting_text(divergence, *first_revision, *second_revision)
        ),
    }
}

/// Which way a `scheduler.worker_threads` figure fails (see
/// [`DeployError::SchedulerWorkerThreadsInvalid`]). The `Display` impl
/// emits the clause spliced into that variant's `{fault}` placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerThreadsFault {
    /// `drive: worker-pool` without `worker_threads`.
    Missing,
    /// `drive: worker-pool` with `worker_threads: 0`, a pool with no worker.
    BelowOne,
    /// `worker_threads` written without `drive: worker-pool`, so no pool
    /// reads it.
    WithoutWorkerPool,
}

/// Which way a `session_runtime.rx_busy_poll_us` figure fails (see
/// [`DeployError::SchedulerRxBusyPollInvalid`]). The `Display` impl emits the
/// clause spliced into that variant's `{fault}` placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RxBusyPollFault {
    /// `rx_busy_poll_us: 0`, a second spelling of leaving it off.
    Zero,
    /// A budget longer than the `tick_period_us` the same scheduler declares.
    ExceedsTick { tick_period_us: u32 },
}

impl RxBusyPollFault {
    /// The classification as it enters the diagnostic id. The tick figure is
    /// left out: it is the deploy's number and moves with the deploy, where
    /// the classification does not.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::ExceedsTick { .. } => "exceeds-tick",
        }
    }
}

impl std::fmt::Display for RxBusyPollFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Zero => write!(
                f,
                "`rx_busy_poll_us` is 0, which says nothing that leaving it out does not"
            ),
            Self::ExceedsTick { tick_period_us } => write!(
                f,
                "`rx_busy_poll_us` is longer than `tick_period_us` ({tick_period_us}), so a wait would spin through a whole tick"
            ),
        }
    }
}

impl WorkerThreadsFault {
    /// The classification as it enters the diagnostic id. Spelled out rather
    /// than taken from `Debug`, so renaming a variant cannot move an id.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::BelowOne => "below-one",
            Self::WithoutWorkerPool => "without-worker-pool",
        }
    }
}

impl std::fmt::Display for WorkerThreadsFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(
                f,
                "`drive: worker-pool` needs `worker_threads`, and none is declared"
            ),
            Self::BelowOne => write!(
                f,
                "`drive: worker-pool` needs at least one worker thread, and `worker_threads` is 0"
            ),
            Self::WithoutWorkerPool => write!(
                f,
                "`worker_threads` is declared without `drive: worker-pool`, so no pool reads it"
            ),
        }
    }
}

/// Which way a `queryables[].key` fails (see
/// [`DeployError::QueryableKeyInvalid`]). The `Display` impl emits the clause
/// spliced into that variant's `{fault}` placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryableKeyFault {
    /// A chunk with nothing in it: `a//b`, or a leading or trailing `/`.
    EmptyChunk,
    /// `$*` inside a chunk. A declared key is whole-chunk wildcards only, so
    /// that matching a query against it is bounded.
    SubChunkWildcard,
    /// `*` in a chunk that is neither `*` nor `**`.
    WildcardInsideChunk,
    /// `**/**` or `**/*`, which the canonical forms write as `**` and `*/**`.
    NotCanonical,
    /// A character a key expression does not carry (`?`, `#`, whitespace, a
    /// control character).
    ForbiddenCharacter(char),
    /// More chunks than the matcher holds a position for.
    TooManyChunks { max: usize },
}

impl QueryableKeyFault {
    /// The classification as it enters the diagnostic id. The character and
    /// the limit are left out: they are the deploy's text and the tree's
    /// constant, and neither changes what kind of fault this is.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EmptyChunk => "empty-chunk",
            Self::SubChunkWildcard => "sub-chunk-wildcard",
            Self::WildcardInsideChunk => "wildcard-inside-chunk",
            Self::NotCanonical => "not-canonical",
            Self::ForbiddenCharacter(_) => "forbidden-character",
            Self::TooManyChunks { .. } => "too-many-chunks",
        }
    }
}

impl std::fmt::Display for QueryableKeyFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyChunk => write!(f, "the key has an empty chunk"),
            Self::SubChunkWildcard => write!(
                f,
                "the key has a `$*` inside a chunk, and a declared key uses `*` and `**` as whole chunks only"
            ),
            Self::WildcardInsideChunk => write!(
                f,
                "the key has a `*` in a chunk that is neither `*` nor `**`"
            ),
            Self::NotCanonical => write!(
                f,
                "`**` is followed by `**` or `*`, which the canonical form writes as `**` and `*/**`"
            ),
            Self::ForbiddenCharacter(c) => {
                write!(f, "the key has the character {c:?}, which a key expression does not carry")
            }
            Self::TooManyChunks { max } => write!(f, "the key has more than {max} chunks"),
        }
    }
}

/// Which way a `queryables[].name` fails (see
/// [`DeployError::QueryableNameInvalid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryableNameFault {
    /// Not a code identifier: the name is a variant and a type-name prefix in
    /// the generated code.
    NotIdentifier,
    /// A Rust keyword.
    Reserved,
    /// Another queryable of the machine has a name that is the same once
    /// written in PascalCase.
    Duplicate,
}

impl QueryableNameFault {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotIdentifier => "not-identifier",
            Self::Reserved => "reserved",
            Self::Duplicate => "duplicate",
        }
    }
}

impl std::fmt::Display for QueryableNameFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotIdentifier => write!(
                f,
                "the name is not a code identifier (an ASCII letter or `_`, then letters, digits or `_`)"
            ),
            Self::Reserved => write!(f, "the name is a Rust keyword"),
            Self::Duplicate => write!(
                f,
                "another queryable of the machine has the same name once written in PascalCase"
            ),
        }
    }
}

/// Which way a `queryables[].reply` fails (see
/// [`DeployError::QueryableReplyInvalid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryableReplyFault {
    /// The encoding is not `type/subtype`.
    EncodingInvalid,
    /// Neither `body` nor `document` is stated.
    NeitherBodyNorDocument,
    /// Both `body` and `document` are stated.
    BodyAndDocument,
    /// A `document` under an encoding other than `application/json`.
    DocumentNeedsJson,
    /// A `body` under `application/json` that is not JSON.
    BodyNotJson,
    /// A `body` longer than a `u32` can count.
    BodyTooLarge,
}

impl QueryableReplyFault {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EncodingInvalid => "encoding-invalid",
            Self::NeitherBodyNorDocument => "neither-body-nor-document",
            Self::BodyAndDocument => "body-and-document",
            Self::DocumentNeedsJson => "document-needs-json",
            Self::BodyNotJson => "body-not-json",
            Self::BodyTooLarge => "body-too-large",
        }
    }
}

impl std::fmt::Display for QueryableReplyFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EncodingInvalid => write!(
                f,
                "`encoding` is not a `type/subtype` MIME type without parameters"
            ),
            Self::NeitherBodyNorDocument => {
                write!(f, "the reply states neither `body` nor `document`")
            }
            Self::BodyAndDocument => write!(f, "the reply states both `body` and `document`"),
            Self::DocumentNeedsJson => write!(
                f,
                "a `document` is JSON, and its `encoding` is not `application/json`"
            ),
            Self::BodyNotJson => write!(
                f,
                "`encoding` is `application/json` and the `body` is not JSON"
            ),
            Self::BodyTooLarge => write!(f, "the `body` is longer than 4294967295 bytes"),
        }
    }
}

/// Which way a `queryables[].reply.document` fails (see
/// [`DeployError::QueryableDocumentInvalid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryableDocumentFault {
    /// A field of an object has no `name`.
    NameMissing,
    /// The `items:` of an array has a `name`; an element has none.
    NameNotAllowed,
    /// A field name that is not a code identifier.
    NameNotIdentifier,
    /// A field name that is a Rust keyword.
    NameReserved,
    /// Two fields of one object share a name.
    NameDuplicate,
    /// A `string` without `max_len`, or an `array` without `max_items`.
    BoundMissing { attr: &'static str },
    /// A bound of 0.
    BoundZero { attr: &'static str },
    /// An attribute the type does not take.
    AttributeNotApplicable {
        attr: &'static str,
        ty: &'static str,
    },
    /// An `array` without `items`.
    ArrayItemsMissing,
    /// An `object` with no fields.
    ObjectEmpty,
    /// Nesting deeper than the generator emits types for.
    TooDeep { max: usize },
    /// A reply that can be larger than 4294967295 bytes.
    TooLarge,
    /// Two objects of the machine's documents would generate the same type;
    /// the error's `path` is that type's name.
    TypeNameCollision,
}

impl QueryableDocumentFault {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NameMissing => "name-missing",
            Self::NameNotAllowed => "name-not-allowed",
            Self::NameNotIdentifier => "name-not-identifier",
            Self::NameReserved => "name-reserved",
            Self::NameDuplicate => "name-duplicate",
            Self::BoundMissing { .. } => "bound-missing",
            Self::BoundZero { .. } => "bound-zero",
            Self::AttributeNotApplicable { .. } => "attribute-not-applicable",
            Self::ArrayItemsMissing => "array-items-missing",
            Self::ObjectEmpty => "object-empty",
            Self::TooDeep { .. } => "too-deep",
            Self::TooLarge => "too-large",
            Self::TypeNameCollision => "type-name-collision",
        }
    }
}

impl std::fmt::Display for QueryableDocumentFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NameMissing => write!(f, "a field of an object has no `name`"),
            Self::NameNotAllowed => {
                write!(f, "the `items` of an array has a `name`, and an element has none")
            }
            Self::NameNotIdentifier => write!(
                f,
                "the field name is not a code identifier (an ASCII letter or `_`, then letters, digits or `_`)"
            ),
            Self::NameReserved => write!(f, "the field name is a Rust keyword"),
            Self::NameDuplicate => write!(f, "another field of the object has this name"),
            Self::BoundMissing { attr } => write!(f, "`{attr}` is required and is not declared"),
            Self::BoundZero { attr } => write!(f, "`{attr}` is 0, and a bound is at least 1"),
            Self::AttributeNotApplicable { attr, ty } => {
                write!(f, "`{attr}` does not apply to the type `{ty}`")
            }
            Self::ArrayItemsMissing => write!(f, "an `array` needs `items`, and none is declared"),
            Self::ObjectEmpty => write!(f, "an `object` needs at least one field"),
            Self::TooDeep { max } => write!(f, "the document nests deeper than {max} levels"),
            Self::TooLarge => write!(f, "the reply can be larger than 4294967295 bytes"),
            Self::TypeNameCollision => write!(
                f,
                "two objects of the machine's documents would generate the same type; rename a field"
            ),
        }
    }
}

/// What is wrong with the shape of a machine entry that is, or would be, a
/// child session (SCE_MESH.md, "Child Sessions in Mesh").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChildEntryFault {
    /// The entry has neither `source:` nor `invoked_by:`, so nothing says
    /// what document it runs.
    NoOrigin,
    /// The entry has both: a machine is started by its host or by its
    /// parent, not by both.
    BothOrigins,
    /// A child session carries a section (`platform:`, `scheduler:`,
    /// `memory:`) that belongs to the process its parent runs in.
    ProcessSection(&'static str),
}

impl ChildEntryFault {
    /// The deploy key that repairs the entry when removed, if one does.
    pub fn removable_field(&self) -> Option<&'static str> {
        match self {
            Self::ProcessSection(section) => Some(*section),
            Self::NoOrigin | Self::BothOrigins => None,
        }
    }

    /// A stable word for the fault, which a diagnostic's id is keyed on.
    pub fn key(&self) -> &'static str {
        match self {
            Self::NoOrigin => "no-origin",
            Self::BothOrigins => "both-origins",
            Self::ProcessSection(section) => section,
        }
    }
}

impl std::fmt::Display for ChildEntryFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOrigin => write!(
                f,
                "the entry has neither `source:` nor `invoked_by:`; a machine the host starts \
                 names its document, and a child session names the `<invoke>` that starts it"
            ),
            Self::BothOrigins => write!(
                f,
                "the entry has both `source:` and `invoked_by:`; a machine is started by its \
                 host or by its parent's `<invoke>`, which names its document, not by both"
            ),
            Self::ProcessSection(section) => write!(
                f,
                "a child session (`invoked_by:`) runs in its parent's process, so `{section}:` \
                 is its parent's to declare; remove it from the child"
            ),
        }
    }
}

/// The key of a machine entry a refusal of its configuration stands on
/// (docs/adr/0109, D12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigSource {
    /// `config:`, the values written in the deployment.
    Inline,
    /// `config_file:`, the file the host reads the values from.
    File,
}

impl ConfigSource {
    /// The key as deploy.yaml spells it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Inline => "config",
            Self::File => "config_file",
        }
    }
}

/// The key of a machine entry that names the storage of single places
/// (docs/adr/0086, section 16.1, item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageSection {
    /// `variables:`, by the `id` of the variable's `<data>`.
    Variables,
    /// `events:`, by the name of the event whose payload it speaks of.
    Events,
}

impl StorageSection {
    /// The key as deploy.yaml spells it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Variables => "variables",
            Self::Events => "events",
        }
    }

    /// The places the section may name, as a refusal names them.
    fn places(self) -> &'static str {
        match self {
            Self::Variables => "variable of the machine's document that holds",
            Self::Events => "event of the machine's document whose payload holds",
        }
    }
}

/// What a machine cannot follow of a storage its deployment names for one of its
/// places ([`DeployError::StorageInvalid`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageFault {
    /// The key names no place of the machine's document that holds a text, a byte
    /// string or a list. `declared` is every place of its section that does;
    /// `candidates` those of them the deployment does not name yet.
    NoPlace {
        declared: Vec<String>,
        candidates: Vec<String>,
    },
    /// The place is let grow on a platform of `class: mcu`, whose machines allocate
    /// nothing.
    GrownOnMcu,
}

impl StorageFault {
    /// What a refusal says of `place`, a key of `section`.
    fn sentence(&self, section: StorageSection, place: &str) -> String {
        let key = section.key();
        match self {
            Self::NoPlace { declared, .. } => format!(
                "`{key}.{place}.storage` names no {} a text, a byte string or a list (those that \
                 do: {}), so there is nothing whose storage it chooses. Name one that does, or \
                 remove the key",
                section.places(),
                declared_values(declared)
            ),
            Self::GrownOnMcu => format!(
                "`{key}.{place}.storage` is `grown`, and a machine on a platform of `class: mcu` \
                 allocates nothing. Write `fixed`, or place the machine on a platform of another \
                 class"
            ),
        }
    }
}

/// The values a document declares, as a refusal lists them: each in
/// backticks, or `none` for a document that declares none.
fn declared_values(declared: &[String]) -> String {
    if declared.is_empty() {
        "none".to_string()
    } else {
        declared
            .iter()
            .map(|value| format!("`{value}`"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The machine whose instance `address` names, `mesh://<machine>/<instance>` and
/// what follows it; the address itself where it names none.
fn machine_of_an_instance(address: &str) -> &str {
    crate::host_processor_analyzer::instance_origin(address)
        .and_then(|name| name.split_once('/'))
        .map_or(address, |(machine, _)| machine)
}

/// What a literal address of an instance that acts for a person lacks
/// ([`TopologyError::InstanceNamedLiterally`]).
fn whom_a_literal_misses(address: &str) -> &'static str {
    use crate::host_processor_analyzer::{instance_address, GivenFor};
    match instance_address(address).map_or(GivenFor::Unsaid, |(_, given)| given) {
        GivenFor::Unsaid => {
            "the address does not say for whom it was given, so what is sent to it reaches nobody"
        }
        GivenFor::Person(_) => {
            "the tag of a person is made of a secret of the store that serves them, which no \
             document knows"
        }
        GivenFor::Nobody => {
            "every instance of it joins with a proof of a person (`proof: required`), so none \
             stands there for nobody"
        }
    }
}

/// The address of a literal that is taken, which a refusal of `address` names
/// beside the origin: the instance as it stands for nobody, where one may
/// (`proof: accepted`).
fn nobody_in_place_of(address: &str, required: bool) -> String {
    let Some(name) = crate::host_processor_analyzer::instance_origin(address).filter(|_| !required)
    else {
        return String::new();
    };
    format!(", or whoever stands there for nobody by `mesh://{name};for=nobody`")
}

/// The place inside a configuration a refusal names, after the key it stands
/// on: ` at '<pointer>'`, or nothing for the configuration whole.
fn pointer_clause(pointer: &str) -> String {
    if pointer.is_empty() {
        String::new()
    } else {
        format!(" at '{pointer}'")
    }
}

/// Why the field a keyed pool reads its key from is not a key of what the pool
/// takes in: the requests the machine serves, the entries it follows, and what
/// the machines bound to it over the store send it by its name
/// (SCE_MESH.md §mesh-14.4, "Keyed session pool").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionKeyFault {
    /// The machine serves no request (`service.request.*`), follows no journal
    /// and is sent nothing by its name over the store, so nothing carries the
    /// field.
    NoRequest,
    /// The event `event` has no event schema the document imports, so
    /// nothing says it carries the field.
    NoSchema { event: String },
    /// The schema of the event `event` declares no field of that name.
    NoField { event: String },
    /// The schema of the event `event` declares the field as
    /// `written_type`, which is neither a bounded text nor an integer.
    NotAKey { event: String, written_type: String },
    /// The schema of the event `event` declares the field as a text of up
    /// to `max` bytes, more than a session key holds.
    TooLong { event: String, max: u32 },
}

impl SessionKeyFault {
    /// Stable words for the fault, which a diagnostic's id is keyed on.
    pub fn key_fragments(&self) -> Vec<String> {
        match self {
            Self::NoRequest => vec!["no-request".to_string()],
            Self::NoSchema { event } => vec!["no-schema".to_string(), event.clone()],
            Self::NoField { event } => vec!["no-field".to_string(), event.clone()],
            Self::NotAKey { event, .. } => vec!["not-a-key".to_string(), event.clone()],
            Self::TooLong { event, .. } => vec!["too-long".to_string(), event.clone()],
        }
    }
}

impl std::fmt::Display for SessionKeyFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRequest => write!(
                f,
                "nothing it takes in carries it: the machine serves no request \
                 (`service.request.*`), follows no journal, and is sent no event by its name \
                 over the store; key the pool by `client`, or serve the requests that carry the \
                 key"
            ),
            Self::NoSchema { event } => write!(
                f,
                "the event '{event}' has no event schema the document imports, so nothing \
                 says it carries the field; import the event's schema"
            ),
            Self::NoField { event } => write!(
                f,
                "the schema of the event '{event}' declares no such field; every request the \
                 machine serves, every entry it follows and every event sent it by its name over \
                 the store carries the key of the session it is for"
            ),
            Self::NotAKey {
                event,
                written_type,
            } => write!(
                f,
                "the schema of the event '{event}' declares it as `{written_type}`; a key is a \
                 text of a stated bound (`string[N]`) or an integer"
            ),
            Self::TooLong { event, max } => write!(
                f,
                "the schema of the event '{event}' declares it as a text of up to {max} bytes, \
                 more than the {} a session key holds",
                super::deploy::MAX_SESSION_KEY_BYTES
            ),
        }
    }
}

/// The chain of parents a child session's `invoked_by` follows, when it comes
/// back on itself instead of ending at a machine the host starts; empty when
/// the parent named is no machine of the child's device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParentChain(pub Vec<String>);

impl std::fmt::Display for ParentChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_empty() {
            write!(f, "which is no machine of its device")
        } else {
            write!(
                f,
                "and its parents name each other: {}",
                self.0.join(" -> ")
            )
        }
    }
}

/// Errors from deploy.yaml deserialization.
#[derive(Debug, thiserror::Error)]
pub enum DeployError {
    /// Cannot read the deploy.yaml file from disk.
    #[error("cannot read deploy config '{path}': {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },

    /// YAML syntax or schema error in deploy.yaml: serde's words for it, and
    /// the row and column serde read it at apart from them (docs/adr/0106,
    /// #76), so the place is the record's `location` and the words hold no
    /// coordinate a consumer would have to parse back out.
    #[error("deploy.yaml parse error: {message}")]
    Yaml {
        /// What serde refused, without the place it gives it.
        message: String,
        /// Where serde read the refusal, when it gives a place.
        at: Option<Mark>,
    },

    /// `version:` field specifies a schema version this compiler does not know.
    /// Prevents silent misinterpretation of fields whose semantics change
    /// between schema revisions.
    #[error("deploy.yaml version '{found}' is not supported. Supported: {supported}. \
             Update sce-codegen or change the `version:` field.",
             supported = .supported.join(", "))]
    UnsupportedVersion {
        found: String,
        supported: Vec<&'static str>,
    },

    /// `languages:` (docs/adr/0158, D5) names a language that is none or not in its
    /// canonical form, one twice, a default it does not support, or a language no
    /// catalog of a message set of the build is reached from. `key` is the key under
    /// `languages:` the refusal stands on.
    #[error("deploy.yaml `languages:`: {detail} (docs/adr/0158, D5)")]
    InvalidLanguages {
        key: &'static str,
        language: Option<String>,
        detail: String,
    },

    /// A machine name appears under more than one device in the topology.
    /// Since machine names are used globally (receiver lookup, `<send
    /// target="#X"/>` resolution, generated namespace), they must be unique
    /// across the entire deployment.
    ///
    /// Fix: rename one of the machines, or remove the duplicate declaration.
    #[error("machine '{machine}' is declared on multiple devices: {}. \
             Machine names must be globally unique across the deployment.",
             .devices.join(", "))]
    DuplicateMachine {
        machine: String,
        devices: Vec<String>,
    },

    /// A machine entry is neither a machine the host starts nor a child
    /// session, or is both, or a child session carries a section that
    /// belongs to the process its parent runs in (SCE_MESH.md §mesh-21.2,
    /// "Child Sessions in Mesh"; docs/adr/0043).
    #[error("machine '{machine}': {fault}")]
    ChildEntryShape {
        machine: String,
        fault: ChildEntryFault,
    },

    /// A child session's `invoked_by.machine` names no machine of its own
    /// device, or a chain of parents that never reaches a machine the host
    /// starts. `candidates` are the machines of the child's device it could
    /// name instead, sorted.
    #[error(
        "machine '{machine}': `invoked_by.machine` names '{parent}', {chain}. A child session's \
         parent is a machine of the same device, and its chain of parents ends at a machine \
         with a `source:`."
    )]
    ChildUnknownParent {
        machine: String,
        parent: String,
        /// The chain of parents that comes back on itself, in order from the
        /// child; empty when `parent` is simply not a machine of the device.
        chain: ParentChain,
        candidates: Vec<String>,
    },

    /// Two machine entries name one `<invoke>` site. One site is one machine:
    /// a document invoked from two sites is two machines, and one site
    /// started twice is the same machine to its peers.
    #[error(
        "machines '{first}' and '{second}' both name `invoked_by: {{machine: {parent}, invoke: \
         {invoke}}}`. One `<invoke>` site is one machine; remove one of the two entries."
    )]
    ChildDuplicateSite {
        first: String,
        second: String,
        parent: String,
        invoke: String,
    },

    /// A child session's parent is a machine served as a pool of sessions, a
    /// server pool (`server.instances:`) or a keyed pool (`sessions:`,
    /// §mesh-14.4), whose sessions would share the child's one name.
    #[error(
        "machine '{machine}': its parent '{parent}' is a pool of sessions (`server.instances:` \
         or `sessions:`), whose sessions would each start a child under the one name \
         '{machine}'. A child of a pooled machine cannot be given a name of its own on the \
         network."
    )]
    ChildPooledParent { machine: String, parent: String },

    /// A child session is placed by a partition. A child runs in its parent's
    /// process; one a partition places in another would need the worker to
    /// carry its peer sends and its router, which it does not.
    #[error(
        "machine '{machine}' is a child session (`invoked_by:`), and partition '{partition}' \
         places it. A child that talks to its peers runs in its parent's process; placing it in \
         another partition is not supported."
    )]
    ChildPartitioned { machine: String, partition: String },

    /// A child session's `invoked_by.invoke` names no `<invoke type="scxml">`
    /// of its parent's document. `candidates` are the ids of the parent's
    /// sites, in document order.
    #[error(
        "machine '{machine}': `invoked_by.invoke` names '{invoke}', and the document of \
         '{parent}' has no `<invoke>` of type scxml with that id."
    )]
    ChildUnknownInvoke {
        machine: String,
        parent: String,
        invoke: String,
        candidates: Vec<String>,
    },

    /// A child session names an `<invoke>` whose id is not written: it has
    /// an `idlocation`, or no `id` and so one the processor generates. Such
    /// an id names a different invocation on every start and cannot name a
    /// machine.
    #[error(
        "machine '{machine}': `invoked_by` names the `<invoke>` '{invoke}' of '{parent}', which \
         has no literal `id`. Give the `<invoke>` an `id` and name it."
    )]
    ChildGeneratedId {
        machine: String,
        parent: String,
        invoke: String,
    },

    /// A deployed machine starts a child that talks to its Mesh peers (or
    /// starts one that does), and no machine entry names the site. The child
    /// needs a name of its own on the network, which only the deploy gives.
    #[error(
        "machine '{parent}': the child its `<invoke>` '{invoke}' starts talks to Mesh peers, and \
         no machine entry names it. Declare it under `machines:` with `invoked_by: {{machine: \
         {parent}, invoke: {invoke}}}` and the bindings it sends over."
    )]
    ChildUndeclared { parent: String, invoke: String },

    /// A machine declared an `ordering:` section with a value that
    /// violates the per-machine ordering timing constraints
    /// (SCE_MESH.md §mesh-10.6.1): both fields must be positive AND
    /// `tick_period_ms` must be strictly less than `gap_timeout_ms`
    /// (Nyquist). Rejected at parse time so a bad value cannot reach
    /// the generated router.
    #[error(
        "machine '{machine}': invalid `ordering:` section in deploy.yaml — {reason}. \
             Either fix the values or omit the section entirely to accept the defaults."
    )]
    InvalidOrderingTimings { machine: String, reason: String },

    /// A machine declared a `dedup:` section whose `window_size` cannot
    /// produce a working filter (SCE_MESH.md §mesh-10.5). Rejected at
    /// parse time so the value cannot reach codegen, where it would
    /// become a `DedupRouterT<0>` and fail as a C++ `static_assert`
    /// pointing at generated code.
    #[error("machine '{machine}': invalid `dedup:` section in deploy.yaml — {reason}")]
    InvalidDedupWindow { machine: String, reason: String },

    /// A machine's delivery settings contradict one another or the
    /// topology around a causal binding (docs/adr/0085, section 3.2):
    /// `ordering:` beside `delivery: causal`, a `dedup:` section that
    /// reaches only causal bindings, a causal binding without its
    /// `group:` (or a `group:` on a binding that is not causal), or a
    /// view that does not name the instances the deploy declares.
    /// `target` is empty when the conflict is the machine's own section.
    #[error("machine '{machine}': {reason}")]
    DeliveryConflict {
        machine: String,
        target: String,
        reason: String,
    },

    /// A device's `transports.custom_tcp:` block declares a socket-layer
    /// value that would disable what it configures (SCE_MESH.md
    /// §mesh-16.8.3). custom_tcp is SCE's own implementation, so there
    /// is no vendor config file below this schema to correct it —
    /// which is why the value is rejected here rather than passed
    /// through to a `listen(fd, 0)` whose only symptom is that every
    /// peer connection is refused.
    #[error("device '{device}': invalid `transports.custom_tcp:` socket setting — {reason}")]
    InvalidCustomTcpSocket { device: String, reason: String },

    /// A device's `transports.dds.qos:` overlay declares a value that is
    /// already the DDS default (SCE_MESH.md §mesh-8.2). The overlay's
    /// shape is closed by `deny_unknown_fields`, so an author reaching
    /// for a derived policy (`reliability:`, `durability:`, `history:`,
    /// `ignore_local:`) is refused at parse time; this variant covers
    /// the other half — a field that parses but changes nothing.
    #[error("device '{device}': invalid `transports.dds.qos:` setting — {reason}")]
    InvalidDdsQos { device: String, reason: String },

    /// A machine declared a `liveliness:` section whose `lease_ms`
    /// violates the minimum-floor constraint (SCE Mesh §mesh-16.7 row 8;
    /// see `MIN_LIVELINESS_LEASE_MS` in deploy.rs). Rejected at parse
    /// time so a bad value cannot reach the generated router.
    #[error(
        "machine '{machine}': invalid `liveliness:` section in deploy.yaml — {reason}. \
             Either fix the value or omit the section entirely to disable liveliness."
    )]
    InvalidLiveliness { machine: String, reason: String },

    /// A machine declared a `server.response_deadline_ms` that violates
    /// the minimum-floor constraint (see
    /// `MIN_SERVER_RESPONSE_DEADLINE_MS` in deploy.rs) or that names a
    /// transport whose registry entry declares
    /// `ServerDeadlineNotice::Unsupported` (SCE Mesh §mesh-9.5 server
    /// response deadline). Rejected at parse time so neither a bad
    /// value nor an unrealised knob reaches the generated router.
    #[error(
        "machine '{machine}': invalid `server.response_deadline_ms` in deploy.yaml — {reason}. \
             Either fix the value or omit the knob entirely to disable the server deadline."
    )]
    InvalidServerResponseDeadline { machine: String, reason: String },

    /// A machine declared an `outbound_buffer:` section that cannot
    /// buffer anything (SCE Mesh §mesh-10.10). Two ways to get there,
    /// both rejected at parse time because both let the author opt into
    /// readiness gating and silently receive the opt-out path:
    ///
    /// * `max_pending_per_target` below the minimum (see
    ///   `MIN_OUTBOUND_BUFFER_MAX_PENDING` in deploy.rs) — a
    ///   zero-capacity buffer is semantically no buffer.
    /// * no binding on the machine is on a transport whose registry entry
    ///   sets `buffers_outbound`. Buffering is per-target and needs a
    ///   readiness edge to gate on, so on such a machine the generated
    ///   router emits the `OutboundBuffer.h` include and not one buffer
    ///   member.
    #[error(
        "machine '{machine}': invalid `outbound_buffer:` section in deploy.yaml — {reason}. \
             Either correct the section or omit it entirely to opt out of §10.10 buffering."
    )]
    InvalidOutboundBuffer { machine: String, reason: String },

    /// A machine's `sessions:` section cannot be served (SCE_MESH.md
    /// §mesh-14.4, "Keyed session pool"): its key source or idle time is not
    /// one a pool reads, or it sits beside what a keyed pool cannot keep (a
    /// `server:` block, an ordered binding, a causal one). Read off the
    /// deployment alone, at parse time.
    #[error("machine '{machine}': invalid `sessions:` section in deploy.yaml — {reason}.")]
    InvalidSessions { machine: String, reason: String },

    /// A machine declared to run as an open set of instances
    /// (`instances: open`, docs/adr/0113, D1) in a deployment that could not
    /// tell its instances apart or serve them (D7): beside `sessions:`,
    /// `server:` or `invoked_by:`, in a partition, with a causal binding, or
    /// with a binding on a transport that serves no open machine. Read off the
    /// deployment alone, at parse time.
    #[error("machine '{machine}': `instances: open` in deploy.yaml cannot be kept — {reason}.")]
    InvalidInstances { machine: String, reason: String },

    /// A machine's `members: { lease_ms, provisional_ms, max_instances }`
    /// (docs/adr/0113, D4 and D6) cannot be kept: a field below 1, a
    /// provisional lease longer than the lease, or the section on a machine
    /// that runs once; and its `max_subscriptions` (docs/adr/0152, D8) not
    /// written on a machine an audience admits, or written on one none does.
    /// Read off the deployment alone, at parse time.
    ///
    /// `field` is the field of the section at fault, when one is: the refusal
    /// stands on it, and on the section's key otherwise.
    #[error("machine '{machine}': `members:` in deploy.yaml cannot be kept — {reason}.")]
    InvalidMembers {
        machine: String,
        field: Option<&'static str>,
        reason: String,
    },

    /// A declaration of the event journal (docs/adr/0114) the deployment
    /// alone shows cannot be kept: `journal: true` or `follows:` on a machine
    /// that is no keyed pool, a machine that follows itself or what keeps no
    /// journal, and a stream of `streams:` named as a machine is or with no
    /// schema. Read off the deployment alone, at parse time.
    #[error("{at} in deploy.yaml cannot be kept — {reason}.")]
    InvalidJournal {
        at: JournalDeclaration,
        reason: String,
    },

    /// A machine's `subscribable:` (docs/adr/0152, D1) cannot be kept as
    /// written: a list that names no value, a value named twice or by no name,
    /// an audience that names no machine, one twice, one the deployment does
    /// not declare or one no binding of each side joins to the machine, and
    /// `audience: viewer` on a machine bound to no open machine. Read off the
    /// deployment alone, at parse time.
    #[error("machine '{machine}': {at} in deploy.yaml cannot be kept — {reason}.")]
    InvalidSubscribable {
        machine: String,
        at: SubscribableAt,
        reason: String,
    },

    /// A view a machine's `readable:` lets clients ask pages of (docs/adr/0194,
    /// D7) that its host cannot answer them from: an entry that does not name one
    /// view, one request and its readers, a bound of the reads that wait not
    /// written or past what the machine's inbox holds, and, once the machine's
    /// document is read, a variable that holds no view with a page, a schema
    /// that is not the request's or the page's, and a transition on the request.
    /// One refusal for both, since either side may be the one written wrong.
    #[error(
        "machine '{machine}': {at} in deploy.yaml cannot be kept — {reason} (docs/adr/0194, D7)."
    )]
    ReadableMismatch {
        machine: String,
        at: ReadableAt,
        reason: String,
    },

    /// A server program of a device (`servers:`, docs/adr/0238, D1) cannot be
    /// generated as written: a name that is none, a number out of its range, a
    /// machine that is no keyed pool of the device or that two servers serve,
    /// a binding no generated server accepts, two machines behind one address,
    /// or a key left out that a machine needs, or written that none reads.
    /// What the deployment alone decides is read at parse time, and what a
    /// machine's document asks of its server where the program is generated.
    #[error("server '{}' of device '{}': {} in deploy.yaml cannot be kept — {}.", .0.server, .0.device, .0.place(), .0.reason)]
    InvalidServer(Box<InvalidServerPayload>),

    /// An audience of a machine's `subscribable:` names a machine that is not
    /// open (docs/adr/0152, D1): a subscriber is an instance of an open machine
    /// (docs/adr/0113), which the server knows only as it arrives, and a machine
    /// that runs once is no such subscriber. Read off the deployment alone.
    #[error(
        "machine '{machine}': `subscribable:` entry '{value}' names '{audience}' in its audience, \
         which is not an open machine (`instances: open`): a subscriber is an instance of an \
         open machine, which the server knows only as it arrives (docs/adr/0152, D1)."
    )]
    SubscribableAudienceNotOpen {
        machine: String,
        value: String,
        audience: String,
    },

    /// A machine that declares `subscribable:` and whose sessions no durable
    /// session store keeps (docs/adr/0152, D9): one that is no keyed pool
    /// (`sessions:`, docs/adr/0107, D3). A value's changelog is written by the
    /// write that keeps its session's checkpoint (D2). Whether a pool's store is
    /// durable is the host's to say when it starts (docs/adr/0107, D6), where the
    /// server refuses one that is not.
    #[error(
        "machine '{machine}': `subscribable:` in deploy.yaml needs the machine's sessions kept \
         by a durable session store, whose write that keeps a session's checkpoint keeps its \
         values' changelogs, and the machine declares no `sessions:`, so it is no keyed pool \
         (docs/adr/0152, D9). Declare `sessions:` on it, or remove `subscribable:`."
    )]
    SubscribableNotDurable { machine: String },

    /// A binding that carries the subscriptions to a value of a machine's
    /// `subscribable:` and does not sign them (docs/adr/0152, D3 and D9): on
    /// either side an authenticator other than `key`, under which an instance
    /// signs the request whose body holds its cursors, no `sign:` on the
    /// server's side, or no `verify:` on the client's, which together sign and
    /// verify a response. `field` is the key of the binding the refusal stands
    /// on. Read off the deployment alone, at parse time.
    #[error(
        "machine '{}': binding '{}' in deploy.yaml carries the subscriptions to \
         `subscribable:` entry '{}' of machine '{}', and {}: a subscription's \
         cursors travel in a request body the client signs, and what is owed to it in a response \
         the server signs and the client verifies (docs/adr/0152, D3 and D9).",
        .0.machine, .0.binding, .0.value, .0.publisher, .0.reason
    )]
    SubscribableUnsigned(Box<SubscribableUnsignedPayload>),

    /// A machine's `receipt: { window, retry_ms }` block cannot be kept (SCE_MESH.md section
    /// 10.11; docs/adr/0109, D10): a field below 1, or a machine none of whose bindings is
    /// durable, which leaves the block reading nothing. Read off the deployment alone.
    #[error("machine '{machine}': invalid `receipt:` section in deploy.yaml — {reason}.")]
    InvalidReceipt { machine: String, reason: String },

    /// A binding declares `receipt: durable` and a machine it joins is not checkpointed
    /// (SCE_MESH.md section 10.11; docs/adr/0109, D10): the receiver acknowledges only what a
    /// durable checkpoint holds and the sender keeps what it sent in its own, so both ends must
    /// checkpoint. `missing` is the end that does not.
    #[error(
        "machine '{machine}': binding '{target}' declares `receipt: durable`, which needs both \
         machines it joins checkpointed, and machine '{missing}' is not: it declares no \
         `persistence: checkpoint`, is no keyed pool, and is held in the tree of no machine that \
         is. Declare `persistence: checkpoint` on '{missing}', or remove `receipt: durable`."
    )]
    ReceiptWithoutPersistence {
        machine: String,
        target: String,
        missing: String,
    },

    /// A binding on `transport: store` that cannot join its two machines through the session
    /// store they share (docs/adr/0182, D1): an end that is no keyed pool, a target that names
    /// no machine or one of another device, another end that does not bind this machine back
    /// over the store, or a key the binding does not read. `key` is the key of the binding the
    /// refusal stands on, when it stands on one. Read off the deployment alone.
    #[error(
        "machine '{machine}': binding '{target}' on transport `store` cannot be kept — {reason}."
    )]
    InvalidStoreBinding {
        machine: String,
        target: String,
        key: Option<&'static str>,
        reason: String,
    },

    /// A binding on `transport: http_api` that cannot serve the machine's protocol to a client
    /// (docs/adr/0238, step 8): a machine that is no keyed pool, a peer that is a machine of the
    /// deployment, an address another binding accepts on, a key the binding does not read, or a
    /// document that does not take the library's request and answer it. `key` is the key of the
    /// binding the refusal stands on, when it stands on one.
    #[error(
        "machine '{machine}': binding '{target}' on transport `http_api` cannot be served — \
         {reason}."
    )]
    InvalidHttpApiBinding {
        machine: String,
        target: String,
        key: Option<&'static str>,
        reason: String,
    },

    /// A binding that carries one-way sends declares `deadline_ms:` (docs/adr/0182, D5): the key is
    /// the fallback deadline of a request that waits for its reply, and `binding` says which
    /// setting makes the binding hold none, so the key could bound nothing. Judged by
    /// `BindingConfig::one_way`, as [`TopologyError::RequestOverOneWayBinding`] is.
    #[error(
        "machine '{machine}': binding '{target}' ({binding}) declares `deadline_ms:`, which bounds \
         a request that waits for its reply, and the binding carries one-way sends and holds none: \
         {}. Remove `deadline_ms:` from it, or bind '{target}' {}.",
        .binding.why(), .binding.by_request()
    )]
    DeadlineOnOneWayBinding {
        machine: String,
        target: String,
        binding: OneWayBinding,
    },

    /// A keyed pool reads its key from a field of the data of what it takes in,
    /// and a request the machine serves, an entry it follows or an event a
    /// machine bound to it over the store sends it by its name does not carry
    /// that field as a key (SCE_MESH.md §mesh-14.4). Judged against the
    /// machine's document, when it is generated.
    #[error(
        "machine '{machine}': `sessions.key_from` names the field '{field}' of the data of what \
         the pool takes in, and {fault}."
    )]
    SessionKeyNotInRequest {
        machine: String,
        field: String,
        fault: SessionKeyFault,
    },

    /// A value the machine's document declares its deployment supplies
    /// (`<data sce:from="deployment">`, docs/adr/0109, D12) that the
    /// deployment gives no value: the machine's `config:` leaves it out, or
    /// the entry writes neither `config:` nor `config_file:`. Judged against
    /// the machine's document, when it is generated.
    #[error(
        "machine '{machine}': its document declares `{value}`, a value of `{written_type}` the \
         deployment supplies, and the deployment gives it none. Write it under the machine's \
         `config:`, or name the `config_file:` the host reads it from."
    )]
    ConfigMissing {
        machine: String,
        value: String,
        written_type: String,
    },

    /// A key of the machine's `config:` that names no value its document
    /// declares the deployment supplies (docs/adr/0109, D12): a value the
    /// machine would never read. `declared` is every value the document
    /// declares, in declaration order; `candidates` the ones of them
    /// `config:` does not give, which are the names the key can be replaced
    /// by without giving a value twice. Judged against the machine's
    /// document, when it is generated.
    #[error(
        "machine '{machine}': `config:` gives '{key}', which the machine's document declares no \
         value of (it declares {}). Remove it, or declare it as a `<data sce:from=\"deployment\">`.",
        declared_values(declared)
    )]
    ConfigUnknown {
        machine: String,
        key: String,
        declared: Vec<String>,
        candidates: Vec<String>,
    },

    /// A machine's configuration that the deployment cannot supply as it is
    /// written (docs/adr/0109, D12): a value of its `config:` that is no
    /// value of the type its document declares, judged by the type's payload
    /// schema at the strict RFC 6901 pointer `pointer`; both `config:` and
    /// `config_file:` written; or a `config_file:` for a machine whose
    /// document declares no value to read from it. `place` is the key the
    /// refusal stands on.
    #[error("machine '{machine}': `{}`{}: {reason}.", place.key(), pointer_clause(pointer))]
    ConfigInvalid {
        machine: String,
        place: ConfigSource,
        pointer: String,
        reason: String,
    },

    /// A storage a machine's deployment names for one of its places that the machine
    /// cannot follow (docs/adr/0086, sections 16.1 and 16.12): `place`, a key of
    /// `section`, names nothing of the machine's document that holds what a storage
    /// keeps, or is let grow where a machine allocates nothing. Judged against the
    /// machine's document, when the deployment is applied to it: a key nothing
    /// follows would let a deployment believe what is not so.
    #[error("machine '{machine}': {}.", fault.sentence(*section, place))]
    StorageInvalid {
        machine: String,
        section: StorageSection,
        place: String,
        fault: StorageFault,
    },

    /// A `retry:` section on a transport binding violates the
    /// §mesh-16.7 row 3 parse-time constraints (see `RetryPolicyConfig`
    /// validation rules in deploy.rs). Rejected at parse time so a
    /// degenerate retry policy (zero retries, sub-unit multiplier,
    /// zero initial backoff, etc.) cannot reach the generated router
    /// where the `RetryingDispatcher` would behave indistinguishably
    /// from the opt-out path or compute arithmetically degenerate
    /// backoff intervals.
    #[error(
        "machine '{machine}', binding '{target}': invalid `retry:` section in deploy.yaml — {reason}. \
             Either fix the value or omit the section entirely to opt out of §16.7 row 3 retry-layer wrapping."
    )]
    InvalidRetryPolicy {
        machine: String,
        target: String,
        reason: String,
    },

    /// A per-binding `auth:` section is malformed or placed on a
    /// transport that does not support §mesh-16.7 row 10 in this release
    /// (custom_tcp / shm). Surfaced at parse time so authors do not
    /// reach codegen with a silently-no-op auth wiring (the runtime
    /// would never raise UNAUTHORIZED for those transports — the
    /// rejection signal does not exist there) or a fingerprint string
    /// whose digest cannot be canonicalized byte-for-byte.
    #[error(
        "machine '{machine}', binding '{target}': invalid `auth:` section in deploy.yaml — {reason}. \
             Either fix the configuration or omit the section to opt out of §16.7 row 10 UNAUTHORIZED classification."
    )]
    InvalidAuthPolicy {
        machine: String,
        target: String,
        reason: String,
    },

    /// A `discovery:` top-level block appeared in deploy.yaml. SCE Mesh
    /// §mesh-3.3 invariant: transport-native routing is the source of truth
    /// for peer availability, and SCE does not maintain a peer table
    /// (the §mesh-13 rejected list rejects SCE-maintained peer tables and a
    /// `discovery.mode: static | dynamic` deploy switch outright).
    /// Authors wanting per-binding runtime target
    /// selection use value-field placeholders (§mesh-14.4); authors wanting
    /// transport-level peer discovery configure the external OEM config
    /// (zenoh.json5 scouting, vsomeip.json service-discovery). Rejected
    /// at parse time so an authored block cannot silently round-trip
    /// through codegen producing no runtime behaviour.
    #[error(
        "deploy.yaml 'discovery:' top-level block is not supported ({content_kind}). \
             SCE Mesh §3.3 invariant: transport-native routing is the source of truth for \
             peer availability; SCE does not maintain a peer table (the §13 rejected list \
             rejects SCE-maintained peer tables and a `discovery.mode: static | dynamic` \
             deploy switch). For per-binding runtime \
             target selection use value-field placeholders (§14.4). For transport-level peer \
             discovery configure the external OEM config (zenoh.json5 scouting, \
             vsomeip.json service-discovery)."
    )]
    DiscoveryNotSupported { content_kind: String },

    /// A binding carries a `{name}` placeholder value but the binding's
    /// transport declares [`crate::mesh::transport::PoolShape::None`] in
    /// the registry (SCE Mesh §mesh-14.4). Transports without a native
    /// routing layer cannot substitute runtime values without SCE
    /// reimplementing transport discovery, which the §mesh-3.3 design
    /// invariant explicitly rejects.
    #[error(
        "machine '{machine}': binding '{binding}' on transport '{transport}' carries a \
             '{{name}}' placeholder, but this transport does not support pool bindings \
             (pool_shape = None). Transports that do: {realised_transports}. Move the \
             binding to one of those, or drop the placeholder."
    )]
    PoolNotSupportedByTransport {
        machine: String,
        binding: String,
        transport: String,
        /// Rendered by [`crate::mesh::transport::pool_alternatives`] at
        /// the raise site, and annotated with the shape each one takes
        /// so the repair advice carries the `instances:` requirement a
        /// bounded pool would otherwise reject on the next build.
        ///
        /// Not part of `key_fragments` — a property of the build's
        /// registry, not of the rejected declaration.
        realised_transports: String,
    },

    /// A binding declares a `reply_from:` responder set wider than its
    /// own target, but the binding's transport declares
    /// `supports_cross_target_reply: false` in the registry
    /// (SCE Mesh §mesh-14.6). On Zenoh the reply closure is bound to one
    /// target's KeyExpr by `session.get`, so a wider set has no place to
    /// arrive; transports without `RequestReply` have no reply path at
    /// all. Rejected at parse time rather than generating a router whose
    /// declared set can never be exercised.
    #[error(
        "machine '{machine}': binding '{binding}' on transport '{transport}' declares a \
             `reply_from:` set wider than its own target, but this transport cannot carry \
             a cross-target reply (supports_cross_target_reply = false). Either drop \
             `reply_from:` to keep the same-target default, or move the binding to a \
             transport that correlates replies through a lookup table (someip, local)."
    )]
    CrossTargetReplyNotSupported {
        machine: String,
        binding: String,
        transport: String,
    },

    /// A binding's `reply_from:` list is structurally invalid — empty, or
    /// naming a machine the topology does not declare (SCE Mesh
    /// §mesh-14.6). Rejected at parse time so an unresolvable responder
    /// name cannot silently widen (or narrow) the correlation gate.
    #[error(
        "machine '{machine}': binding '{binding}' has an invalid `reply_from:` list — \
             {reason}. Omit the field entirely to keep the same-target default."
    )]
    InvalidReplyFrom {
        machine: String,
        binding: String,
        reason: String,
    },

    /// A binding (or `server:`) declares a key that neither the shared
    /// schema nor the bound transport reads. `BindingConfig` cannot use
    /// `deny_unknown_fields` — its flattened `extra` map is what carries
    /// transport-native keys such as zenoh_keyexpr's `key:` — so the closed set
    /// comes from the transport registry
    /// ([`crate::mesh::transport::TransportDescriptor::known_binding_fields`])
    /// plus the typed schema fields.
    ///
    /// Rejected at parse time for the same reason
    /// [`Self::ServerPoolNotSupported`] is: a tuning key that parses and
    /// then reaches no template arm is indistinguishable, from the
    /// author's side, from one that took effect.
    #[error(
        "deploy.yaml `{location}` (transport: {transport}) declares unknown key \
             `{field}:`{}. No transport reads it, so it would be \
             dropped between parse and codegen. Legal keys for a '{transport}' \
             binding: [{}].",
        closest_legal_key_clause(.field, .candidates),
        .candidates.join(", ")
    )]
    UnknownBindingField {
        location: String,
        transport: String,
        field: String,
        /// The transport's legal binding keys, ordered closest-first to
        /// [`Self::UnknownBindingField::field`]. The suggestion is derived
        /// at display time, as every candidate-carrying variant now does
        /// (`crate::forge::error::joined_or_none`), rather than stored
        /// beside the list.
        candidates: Vec<String>,
    },

    /// A binding requests a pool on a transport whose
    /// [`PoolShape`](crate::mesh::transport::PoolShape) is `Bounded` but
    /// does not enumerate its members (SCE Mesh §mesh-14.4). Both
    /// bounded transports need the set at build time, for the same
    /// class of reason and through different keys:
    ///
    /// * SOME/IP (`instances:`) — `request_service(SERVICE,
    ///   ANY_INSTANCE)` is interpreted as specific-instance-0xFFFF, not
    ///   a wildcard, so codegen must pre-request each id at `init()`.
    /// * DDS (`members:`) — a writer built at invoke time has not
    ///   matched when the first sample is written and a VOLATILE writer
    ///   drops it with no error, so each member's endpoints must exist
    ///   by `init()`.
    ///
    /// `expected_field` is read from the transport's carrier so the
    /// diagnostic names the key the author actually has to write.
    #[error(
        "machine '{machine}': binding '{binding}' on transport '{transport}' requests a \
             runtime pool but is missing the required `{expected_field}:` list. This \
             transport cannot discover members on demand; declare the expected set \
             explicitly."
    )]
    PoolMissingMemberList {
        machine: String,
        binding: String,
        transport: String,
        expected_field: String,
    },

    /// A binding declared an empty member list (SCE Mesh §mesh-14.4).
    /// An empty pool registers no members at `init()` and the runtime
    /// would refuse every placeholder value, so the configuration is
    /// silently broken.
    #[error(
        "machine '{machine}': binding '{binding}' has an empty `{declared_field}: []` list. \
             Declare at least one member or remove the list entirely."
    )]
    PoolEmptyMemberList {
        machine: String,
        binding: String,
        declared_field: String,
    },

    /// A binding declared a pool key that its transport's
    /// [`PoolMemberCarrier`](crate::mesh::transport::PoolMemberCarrier)
    /// does not read (SCE Mesh §mesh-14.4). One code for the whole
    /// carrier-mismatch axis, because every case is the same mistake —
    /// the author wrote the *other* carrier's syntax:
    ///
    /// * `instances:` on a string-segment transport (Zenoh, DDS), whose
    ///   members are topic/key names rather than typed instance ids.
    /// * `members:` on a typed-instance transport (SOME/IP).
    /// * `instance_from:` on a string-segment transport, which selects
    ///   via a `{name}` embed in the address instead.
    /// * any of the three on a transport with no pool at all.
    ///
    /// Rejected rather than ignored because a declaration nothing reads
    /// is indistinguishable from one that took effect: before this
    /// gate, `instances: [1, 2]` on a Zenoh binding parsed, was stored
    /// on the config, and reached no consumer — the author would have
    /// shipped believing the pool was bounded.
    ///
    /// `expected_mechanism` is `None` when the transport supports no
    /// pool at all, which is a different repair (change transport) from
    /// writing the other carrier's syntax (rewrite the key).
    #[error(
        "machine '{machine}': binding '{binding}' on transport '{transport}' declares \
             `{declared_field}:`, which this transport does not read.{}",
        match expected_mechanism {
            Some(m) => format!(" {m}"),
            None => " This transport supports no runtime pool; remove the key or move \
                     the binding to a transport that does.".to_string(),
        }
    )]
    PoolBindingFieldNotSupported {
        machine: String,
        binding: String,
        transport: String,
        declared_field: String,
        expected_mechanism: Option<String>,
    },

    /// A machine combined a §mesh-14.4 pool binding with a feature that
    /// dispatches on that binding without an author-supplied member
    /// value.
    ///
    /// A pool resolves its member from a `<param>` on the `<send>` or
    /// `<invoke>` that triggered the dispatch. Two deploy.yaml features
    /// dispatch with no such trigger to read, and each one silently
    /// picks a member the author never named:
    ///
    /// * `outbound_buffer:` — the buffer defers the send and releases it
    ///   when the target is "ready", but readiness is one signal per
    ///   binding (a SOME/IP `(service, instance)` availability handler, a
    ///   Zenoh publisher's matching status) and a pool has one address
    ///   per member. The buffer would gate every member on the first
    ///   one's readiness and dispatch through the endpoint declared for
    ///   it.
    /// * `subscriptions:` — a machine-lifetime subscription is issued at
    ///   `init()` from an envelope the router builds itself. There is no
    ///   `<param>` on it, so the member is unresolvable and the
    ///   subscription would attach to whichever address the unresolved
    ///   binding names.
    ///
    /// Rejected rather than ignored for the reason every pool diagnostic
    /// is: the author sees a declaration that parsed, and nothing
    /// downstream says it did not take effect.
    ///
    /// `feature` names the deploy.yaml key that conflicts, so the repair
    /// is unambiguous — drop the key, or move the pool to its own
    /// machine.
    #[error(
        "machine '{machine}': binding '{binding}' on transport '{transport}' declares a \
             §14.4 pool, which cannot be combined with `{feature}:` on the same machine — \
             {reason}. Remove `{feature}:`, or move the pool binding to a machine without it."
    )]
    PoolDispatchWithoutMember {
        machine: String,
        binding: String,
        transport: String,
        feature: String,
        reason: String,
    },

    /// A binding value field contains a malformed placeholder (unbalanced
    /// braces, empty name, invalid characters). Rejected at parse time
    /// so a malformed placeholder cannot be confused with a literal
    /// brace in the value string.
    #[error(
        "machine '{machine}': binding '{binding}' has an invalid placeholder — {reason}. \
             Fix the placeholder syntax or escape intended literal braces."
    )]
    PoolInvalidPlaceholder {
        machine: String,
        binding: String,
        reason: String,
    },

    /// A machine's `server:` section declared `instances: [...]` — a
    /// server-side pool on a transport whose native routing has no
    /// peer-identifying inbound distinguisher. Today only SOME/IP
    /// exposes `msg->get_instance()` at dispatch time, so it is the
    /// sole transport whose registry entry sets
    /// `supports_multi_instance_server: true`. Other transports reject
    /// `server.instances:` at parse time; the `transport` field lets
    /// the author see which transport the deploy.yaml declared so the
    /// diagnostic distinguishes the per-transport policy from the
    /// machine-level one. See SCE_MESH.md §mesh-14.4.
    #[error(
        "machine '{machine}': `server.instances:` is not supported on transport '{transport}' \
             — only transports with a peer-identifying inbound distinguisher (SOME/IP today) can \
             host a multi-instance server pool. Drop `instances:` from the server section, switch \
             the server transport to one that supports pools, or run N processes each hosting a \
             single-instance server. See SCE_MESH.md §14.4."
    )]
    ServerPoolNotSupported { machine: String, transport: String },

    /// A `binding.stage_pool: <name>` reference points at a forge pool
    /// that no `.forge` file in the build declares (SCE Protocol-Synthesis RFC
    /// §synth-5-E). The wire form keys on the missing name so duplicate
    /// references coalesce in the diagnostic stream;
    /// [`Fix::ReplaceOneOf`] carries the registry's declared
    /// buffer-pool names, sorted for determinism. An empty
    /// `candidates` list means no buffer-pool kind is declared anywhere
    /// in the build — likely a missing `.forge` file rather than a
    /// typo.
    #[error(
        "machine '{machine}': binding '{binding}' references stage_pool '{stage_pool}' but \
             no `.forge` file in the build declares a pool by that name. Add a forge \
             `<scxml sce:kind=\"buffer-pool\" name=\"{stage_pool}\">` document or fix the \
             reference. See SCE Protocol-Synthesis RFC §5.E."
    )]
    StagePoolNotDeclared {
        machine: String,
        binding: String,
        stage_pool: String,
        candidates: Vec<String>,
    },

    /// A `binding.stage_pool: <name>` reference resolves to a forge
    /// artifact that exists but is not a buffer-pool kind
    /// (SCE Protocol-Synthesis RFC §synth-5-E). Today only buffer-pool kind
    /// satisfies the `Sample::take()` slot contract; algorithm /
    /// codec / link kinds cannot back a stage copy because they have
    /// no slot table. The repair is to point the reference at one of
    /// the build's actual buffer-pool kind names.
    #[error(
        "machine '{machine}': binding '{binding}' references stage_pool '{stage_pool}' which \
             resolves to a forge '{actual_kind}' kind, not 'buffer-pool'. Only buffer-pool kind \
             documents back the `Sample::take()` slot contract. Repoint the reference at one of \
             the build's buffer-pool kind names. See SCE Protocol-Synthesis RFC §5.E."
    )]
    StagePoolWrongKind {
        machine: String,
        binding: String,
        stage_pool: String,
        actual_kind: String,
        candidates: Vec<String>,
    },

    /// A `binding.stage_pool` field was declared on a binding whose
    /// transport has no buffer-pool RX staging surface (SCE Protocol-Synthesis
    /// RFC §synth-5-E). Today only RX paths
    /// integrated with the forge buffer-pool kind support
    /// `Sample::take()`; mesh RPC transports (`zenoh_keyexpr`, `someip`,
    /// `shm`, `local`, `dds`, `custom_tcp`) route logical events
    /// rather than allocating from a slot table. The repair is to
    /// drop the `stage_pool` field on the binding (its presence is
    /// otherwise inert and would silently mislead a future reader
    /// into thinking RX staging applied here).
    #[error(
        "machine '{machine}': binding '{binding}' declares stage_pool '{stage_pool}' on \
             transport '{transport}', which has no buffer-pool RX staging surface. The \
             `stage_pool` field is meaningful only for transports that bind a forge buffer-pool \
             kind on their RX path. Drop the field or change the transport. See SCE Protocol-Synthesis \
             RFC §5.E."
    )]
    StagePoolTransportMismatch {
        machine: String,
        binding: String,
        stage_pool: String,
        transport: String,
    },

    /// A single machine is used as both a remote `<invoke type="scxml"
    /// src="#<M>">` target (mesh peer) and a local `<invoke src="<M's
    /// source path>">` target (direct file reference) within the same
    /// deployment (SCE_MESH.md §mesh-9.6). The two shapes require different
    /// code-generation decisions on `<M>`: a mesh peer must emit a
    /// non-templated, default-constructible engine for
    /// `ChildSessionAdapter<Engine>` (§mesh-9.6 child session lifecycle),
    /// while a local invoke target must emit the `ParentStateMachine`-
    /// templated shape so the parent's `Event` enum is reachable at
    /// `<send target="#_parent">` emission time. Supporting both
    /// simultaneously would silently break one caller.
    ///
    /// Fix: either drop the local-path `<invoke src="...">` on the
    /// named invoker and call the mesh peer through `#<M>`, or remove
    /// `<M>` from the deploy.yaml topology so it ceases to be a mesh
    /// peer.
    #[error("machine '{machine}' is both a remote `<invoke type=\"scxml\" src=\"#{machine}\">` \
             target (mesh peer, inbound from: {inbound_peers}) and a local-path invoke target of \
             machine '{local_invoker}' (src=\"{local_src}\"). These two shapes cannot coexist: \
             the mesh peer shape is default-constructible for SCE_MESH.md §9.6 \
             `ChildSessionAdapter<Engine>`, while the local shape carries a `ParentStateMachine` \
             template parameter. Fix: drop one — either change '{local_invoker}' to invoke \
             '#{machine}' through mesh, or remove '{machine}' from deploy.yaml topology.",
             inbound_peers = .inbound_peers.join(", "))]
    ScxmlInvokeTargetConflict {
        machine: String,
        inbound_peers: Vec<String>,
        local_invoker: String,
        local_src: String,
    },

    /// Two entries under `partitions:` declare the same partition name
    /// (SCE_MESH.md §mesh-14 rule 6). Partition names are process identities
    /// at runtime and double as log-correlation tags; aliased entries
    /// would silently mask the earlier one under standard YAML map
    /// semantics, so the parser detects the collision via a custom
    /// [`crate::mesh::deploy::PartitionMap`] deserializer and surfaces
    /// it here before the downstream validators run on a truncated map.
    #[error(
        "partition name '{name}' is declared more than once under `partitions:`. \
             Partition names are globally unique process identities (SCE_MESH.md §14 rule 6). \
             Rename one of the entries or delete the duplicate."
    )]
    PartitionDuplicateName { name: String },

    /// A partition's `contains:` references machines hosted on more
    /// than one device (SCE_MESH.md §mesh-14 rule 7). A partition occupies
    /// exactly one process on one device; spanning multiple devices
    /// would require cross-device transport for the partition's
    /// internal membership, contradicting the single-process
    /// abstraction. Split the partition into one-per-device entries.
    #[error("partition '{partition}': its `machines:` list spans more than one device ({devices}). \
             A partition is one process on one device (SCE_MESH.md §14 rule 7). Split the \
             partition into one entry per device, or narrow `machines:` to a single-device set.",
             devices = .devices.join(", "))]
    PartitionMultiDevice {
        partition: String,
        devices: Vec<String>,
    },

    /// A single orthogonal unit (parallel region or invoke) appears in
    /// more than one partition's `contains:` block (SCE_MESH.md §mesh-14
    /// rule 8). The unit would have no well-defined host process; the
    /// analyzer never silently picks one. Remove the unit from every
    /// partition except the intended one.
    #[error("unit '{unit}' appears in more than one partition ({partitions}). Each \
             orthogonal unit belongs to exactly one partition (SCE_MESH.md §14 rule 8). \
             Remove the entry from every partition except the intended one.",
             partitions = .partitions.join(", "))]
    PartitionUnitDuplicate {
        unit: String,
        partitions: Vec<String>,
    },

    /// A partition's `contains:` entry references a machine that is
    /// not listed in the same partition's `machines:` field
    /// (SCE_MESH.md §mesh-14 rule 9). A partition cannot reach into
    /// another partition's address space; the membership declaration
    /// and the `contains:` entries must agree.
    #[error(
        "partition '{partition}': `contains:` entry references machine '{machine}', \
             but '{machine}' is not listed under the partition's `machines:` field. \
             Add '{machine}' to `machines:` or remove the stray entry (SCE_MESH.md §14 rule 9)."
    )]
    PartitionMachineNotListed { partition: String, machine: String },

    /// A partition has no `contains:` entries at all — no parallel
    /// regions and no invokes (SCE_MESH.md §mesh-14 rule 10). An empty
    /// partition has no runtime purpose and usually indicates a
    /// copy-paste error. Authors who want a reserved entry must
    /// declare the units they plan to host.
    #[error(
        "partition '{partition}' is empty (no `contains.parallel_regions:` and no \
             `contains.invokes:`). Empty partitions have no runtime purpose (SCE_MESH.md \
             §14 rule 10); either add the units this partition hosts or delete the entry."
    )]
    PartitionEmpty { partition: String },

    /// A partition name contains characters that are not legal in a
    /// C++ identifier (SCE_MESH.md §mesh-14 partition shape). Codegen bakes
    /// each partition name into the generated namespace path
    /// (`SCE::Generated::<machine>::P_<partition>`) per arch-debt
    /// #4 closure; a name like `motor-left` or `0worker` would emit
    /// non-compiling C++. Detected at deploy parse so the failure
    /// surfaces before codegen rather than at the downstream C++
    /// compiler.
    #[error(
        "partition '{partition}' is not a valid C++ identifier: must start with a \
             letter or underscore and contain only letters, digits, and underscores. \
             Codegen bakes this name into `SCE::Generated::<machine>::P_{partition}` \
             (SCE_MESH.md §14 arch-debt #4 closure) — non-identifier characters would \
             emit non-compiling C++. Rename the partition in deploy.yaml."
    )]
    PartitionNameNotIdentifier { partition: String },

    /// An author-declared machine id contains the reserved
    /// `__sce_synth_invoke__` infix (SCE_MESH.md §mesh-14 rule 5 + §mesh-9.6.6).
    /// The infix is used to name machines synthesised from
    /// `<invoke type="scxml">` inline `<content>`: a colliding author
    /// id would shadow or be shadowed by a synthesised peer at runtime,
    /// and partition rules 1-2 could not disambiguate the two. Detected
    /// unconditionally across every `topology.*.machines.*` key — the
    /// reservation stands even when `partitions:` is absent, so that
    /// opting into partitions later never turns previously-valid ids
    /// into silent collisions.
    #[error(
        "machine '{machine}' uses the reserved `__sce_synth_invoke__` infix in its \
             name. SCE Mesh §14 rule 5 reserves this substring for machines synthesised \
             from `<invoke type=\"scxml\">` inline `<content>` (§9.6.6); an author id \
             collision would silently shadow the synthesised peer at runtime. Rename the \
             machine to drop the substring."
    )]
    PartitionSynthInfixCollision { machine: String },

    /// A machine listed under some partition's `machines:` leaves one or
    /// more orthogonal units (parallel regions or invokes) uncovered,
    /// *and* a `<machine>_default:` partition already exists
    /// (SCE_MESH.md §mesh-14 rule 1). The default is therefore incomplete —
    /// the cheapest repair is to extend its `contains:` with the
    /// missing units, which is why this diagnostic is distinct from
    /// [`Self::PartitionPartialCoverageRequiresDefault`] (where the
    /// default partition has not been declared at all and the author
    /// may prefer to assign units into other existing partitions).
    #[error("machine '{machine}' has partitions declared but the following orthogonal \
             units are not covered by any partition's `contains:`: {}. The \
             '{machine}_default' partition exists, so the direct repair is to extend its \
             `contains:` with the missing entries (SCE_MESH.md §14 rule 1).",
             .units.iter().map(|u| format!("\n  - {u}")).collect::<String>())]
    PartitionUncoveredUnit { machine: String, units: Vec<String> },

    /// A machine is mentioned in some partition's `machines:` list but
    /// one or more of its orthogonal units is not covered by any
    /// partition's `contains:`, and **no** `<machine>_default:`
    /// partition has been declared (SCE_MESH.md §mesh-14 rule 2). The error
    /// message reproduces the spec L2793-2800 wording verbatim so
    /// authors can follow the prescribed repair (extend an existing
    /// partition or add a dedicated `<machine>_default:` with the
    /// missing entries). Distinct from [`Self::PartitionUncoveredUnit`]
    /// because the `_default` suggestion is only honest when that
    /// partition does not already exist.
    #[error("machine '{machine}' has partitions declared, but the following orthogonal \
             units are unassigned:{}\n            Either add them to an existing \
             partition under `machines: [{machine}]`, or declare a '{machine}_default' \
             partition with `contains:` entries for each (SCE_MESH.md §14 rule 2).",
             .missing.iter().map(|u| format!("\n              - {u}")).collect::<String>())]
    PartitionPartialCoverageRequiresDefault {
        machine: String,
        missing: Vec<String>,
    },

    /// A machine that declares a SOME/IP server pool (`server.instances:`,
    /// SCE_MESH.md §mesh-14.4) is listed under some partition's `machines:`
    /// block. The two grammars describe orthogonal axes: a pool is one
    /// router offering N SOME/IP sessions on a single process, while a
    /// partition splits a machine across M OS processes (SCE_MESH.md
    /// §mesh-14). deploy.yaml does not define a combined meaning today, so
    /// the combination is rejected at parse time instead of silently
    /// accepted. Authors drop the pool to partition the machine, or
    /// drop the partition listing to keep the pool.
    #[error(
        "machine '{machine}' declares `server.instances:` (SCE Mesh §14.4 SOME/IP \
             server pool) but partition '{partition}' lists it under `machines:`. A pool \
             is one router hosting N SOME/IP sessions on a single process; a partition \
             splits a machine across M OS processes (SCE_MESH.md §14). deploy.yaml does \
             not define the combined meaning — either remove '{machine}' from \
             partition '{partition}' `machines:` (keep the pool as one monolithic \
             process), or drop `server.instances:` from the machine and run N processes \
             each hosting a single-instance server."
    )]
    PartitionPoolMachine { machine: String, partition: String },

    /// A partition declared `transport_binding:` naming a transport
    /// that does not carry inter-partition IPC within a single
    /// machine (SCE_MESH.md §mesh-14). The spec default is
    /// "kind tcp/shm"; today `shm` and `custom_tcp` qualify. A
    /// transport the registry does not recognise, or a recognised
    /// transport whose `supports_inter_partition_ipc` is `false`,
    /// both fall here — [`PartitionTransportBindingFailure`]
    /// discriminates the two shapes so the author sees why the value
    /// was rejected and downstream consumers can match structurally
    /// without parsing the prose. Partition IPC carried over `local`
    /// cannot cross process boundaries; carrying it over `someip` /
    /// `zenoh_keyexpr` / `dds` / `can` routes through a middleware daemon or
    /// broadcast fabric instead of the direct channel §mesh-14 intends.
    #[error(
        "partition '{partition}': `transport_binding: {transport}` is not a valid \
             inter-partition IPC transport — {failure}. SCE Mesh §14 requires a transport \
             whose primary purpose is same-machine IPC (today: shm, custom_tcp). Switch to \
             one of those or omit `transport_binding:` to accept the default (§14 L2730 \
             \"kind tcp/shm\")."
    )]
    PartitionTransportBindingUnsupported {
        partition: String,
        transport: String,
        failure: PartitionTransportBindingFailure,
    },

    /// SCE_MESH.md §mesh-9.6 — `<invoke type="scxml" src="#<peer>">`
    /// classified as cross-device (parent's partition's `device:` differs
    /// from peer's partition's `device:`) but the parent's
    /// `bindings["#<peer>"]` declaration is absent, names an incapable
    /// transport, or names a transport whose Session F wire-14/20
    /// dispatch has not yet landed in C++ codegen. [`ScxmlInvokeCrossDeviceFailure`]
    /// discriminates the three shapes so downstream consumers (tests,
    /// IDE diagnostics, CI error mapping) can match structurally.
    ///
    /// Same-device cross-partition invokes are accepted without any
    /// `bindings` declaration — they take the implicit shm channel
    /// which is today's only wired path (§mesh-9.6.2 wire-14/20 over shm).
    #[error(
        "machine '{}' (device '{}') → \
             `<invoke type=\"scxml\" src=\"#{}\">` on device '{}': {}. \
             SCE Mesh §9.6 L1393 requires each cross-device scxml-remote peer to declare \
             its transport on `machines.{}.bindings[\"#{}\"].transport`, and that \
             transport must be both capable of crossing devices AND wired by the Session F \
             C++ dispatch.",
        .0.parent, .0.parent_device, .0.peer, .0.peer_device, .0.failure,
        .0.parent, .0.peer
    )]
    ScxmlInvokeCrossDeviceTransport(Box<ScxmlInvokeCrossDeviceTransportPayload>),

    /// §mesh-9.6 SOMEIP scxml-invoke participant count exceeds the
    /// hybrid-allocator sub-range ceiling (RFC F.X-1). Subsystem range
    /// partitioning gives invoke 128 slots in `[0x8100, 0x817F]`; the upper
    /// half of the SCE-reserved range is reserved for §mesh-16.4 region-liveness
    /// (F.X-3). Beyond 128 §mesh-9.6 SOMEIP participants, the hybrid counter +
    /// pin allocator cannot fit them inside the sub-range — operator must
    /// either reduce the participant count or wait on the multi-domain
    /// landing (today's single-domain assumption is the conservative
    /// trade).
    #[error(
        "§9.6 SOME/IP scxml-invoke service-ID overflow: \
             {participant_count} participants exceed the {ceiling}-slot \
             sub-range ceiling [0x8100, 0x817F] (RFC F.X-1 subsystem range \
             partitioning reserves [0x8180, 0x81FF] for §16.4 region-liveness). \
             Reduce the §9.6 SOMEIP participant count or split deploy.yaml \
             across multi-OEM domains (multi-domain support is a separate \
             landing)."
    )]
    SomeipScxmlInvokeServiceIdOverflow {
        participant_count: usize,
        ceiling: usize,
    },

    /// A machine pinned `someip_service_id:` outside the §mesh-9.6 invoke
    /// sub-range `[0x8100, 0x817F]`. Pins outside the sub-range either
    /// collide with the F.X-3 region-liveness reservation (`[0x8180,
    /// 0x81FF]`) or escape the SCE-reserved range entirely
    /// (`[0x0000, 0x80FF]` / `[0x8200, 0xFFFF]` are OEM-owned). Operator
    /// fix: choose a pin inside the sub-range, or remove the pin to let
    /// the counter auto-assign.
    #[error(
        "machine '{machine}': pinned `someip_service_id: {pinned_id:#06x}` \
             is outside the §9.6 SOMEIP scxml-invoke sub-range \
             [{range_lo:#06x}, {range_hi:#06x}] (RFC F.X-1). The upper half of \
             the SCE-reserved range is reserved for §16.4 region-liveness; pins \
             outside the SCE-reserved range collide with OEM-owned service \
             space. Pick a value inside [{range_lo:#06x}, {range_hi:#06x}] \
             or drop the pin to use the auto-assigner."
    )]
    SomeipScxmlInvokeServiceIdPinOutOfRange {
        machine: String,
        pinned_id: u16,
        range_lo: u16,
        range_hi: u16,
    },

    /// Two or more machines pinned the same `someip_service_id:` — author
    /// error, deterministic conflict at parse time. Operator fix: choose a
    /// distinct pin for one of the listed machines, or drop one pin to let
    /// the counter auto-assign.
    #[error("§9.6 SOME/IP scxml-invoke service-ID pin collision at \
             {pinned_id:#06x}: machines [{}] all pin the same value via \
             deploy.yaml `someip_service_id:`. Each pin must be unique \
             inside the [0x8100, 0x817F] sub-range. Repick the pin on one \
             of the listed machines or drop a pin to fall back to the \
             counter auto-assigner.",
             .machines.iter().map(|m| format!("'{m}'"))
                 .collect::<Vec<_>>().join(", "))]
    SomeipScxmlInvokeServiceIdPinCollision {
        machines: Vec<String>,
        pinned_id: u16,
    },

    /// Total §mesh-16.4 SOMEIP region-liveness participant count exceeds the
    /// 128-slot ceiling of the liveness sub-range `[0x8180, 0x81FF]`
    /// (RFC F.X-3). Operator fix: reduce the partition count, or split
    /// the deploy across multi-OEM domains (separate landing).
    #[error(
        "§16.4 SOME/IP region-liveness service-ID overflow: \
             {participant_count} partitions exceed the {ceiling}-slot \
             sub-range ceiling [0x8180, 0x81FF] (RFC F.X-3 subsystem range \
             partitioning reserves the upper half of the SCE-reserved \
             space for region-liveness, disjoint from §9.6 invoke's \
             [0x8100, 0x817F]). Reduce the §16.4 SOMEIP partition count \
             or split deploy.yaml across multi-OEM domains."
    )]
    SomeipLivenessServiceIdOverflow {
        participant_count: usize,
        ceiling: usize,
    },

    /// A partition pinned `someip_liveness_service_id:` outside the §mesh-16.4
    /// liveness sub-range `[0x8180, 0x81FF]`. Pins below the sub-range
    /// collide with the F.X-1 invoke reservation; pins above escape the
    /// SCE-reserved range entirely. Operator fix: choose a pin inside
    /// the sub-range, or remove the pin to let the counter auto-assign.
    #[error(
        "partition '{partition_key}': pinned \
             `someip_liveness_service_id: {pinned_id:#06x}` is outside \
             the §16.4 SOMEIP region-liveness sub-range \
             [{range_lo:#06x}, {range_hi:#06x}] (RFC F.X-3). The lower \
             half of the SCE-reserved range is reserved for §9.6 \
             scxml-invoke; pins outside the SCE-reserved range collide \
             with OEM-owned service space. Pick a value inside \
             [{range_lo:#06x}, {range_hi:#06x}] or drop the pin to use \
             the auto-assigner."
    )]
    SomeipLivenessServiceIdPinOutOfRange {
        partition_key: String,
        pinned_id: u16,
        range_lo: u16,
        range_hi: u16,
    },

    /// Two or more partitions pinned the same `someip_liveness_service_id:`
    /// — author error, deterministic conflict at parse time. Operator
    /// fix: choose a distinct pin for one of the listed partitions, or
    /// drop one pin to let the counter auto-assign.
    #[error("§16.4 SOME/IP region-liveness service-ID pin collision at \
             {pinned_id:#06x}: partitions [{}] all pin the same value \
             via deploy.yaml `someip_liveness_service_id:`. Each pin must \
             be unique inside the [0x8180, 0x81FF] sub-range. Repick the \
             pin on one of the listed partitions or drop a pin to fall \
             back to the counter auto-assigner.",
             .partition_keys.iter().map(|k| format!("'{k}'"))
                 .collect::<Vec<_>>().join(", "))]
    SomeipLivenessServiceIdPinCollision {
        partition_keys: Vec<String>,
        pinned_id: u16,
    },

    /// More machines opt into §mesh-16.7 row 8 SOME/IP machine-level liveness
    /// (RFC F.X-4) than fit in the F.X-4-reserved sub-range
    /// `[0x8280, 0x82FF]` (128 slots). Operator fix: drop `liveliness:`
    /// from a SOME/IP-only machine, switch some machines to Zenoh
    /// transport (which carries row 8 + row 13 unconditionally), or
    /// split the deploy across multi-OEM domains.
    #[error(
        "§16.7 row 8 SOME/IP machine-liveness service-ID overflow: \
             {participant_count} machines exceed the {ceiling}-slot \
             sub-range ceiling [0x8280, 0x82FF] (RFC F.X-4 subsystem range \
             partitioning reserves a third disjoint 128-slot sub-range \
             for machine-level liveness, disjoint from §9.6 invoke's \
             [0x8100, 0x817F] and §16.4 region-liveness's [0x8180, 0x81FF]). \
             Drop `liveliness:` from some SOME/IP machines, switch them \
             to Zenoh transport, or split deploy.yaml across multi-OEM \
             domains."
    )]
    SomeipMachineLivenessServiceIdOverflow {
        participant_count: usize,
        ceiling: usize,
    },

    /// A machine pinned `someip_machine_liveness_service_id:` outside the
    /// §mesh-16.7 row 8 SOME/IP machine-liveness sub-range `[0x8280, 0x82FF]`
    /// (RFC F.X-4). Pins below the sub-range collide with F.X-3 region-
    /// liveness or F.X-1 invoke; pins above escape the SCE-reserved
    /// namespace into OEM-owned space. Operator fix: choose a pin inside
    /// the sub-range, or remove the pin to let the counter auto-assign.
    #[error(
        "machine '{machine}': pinned \
             `someip_machine_liveness_service_id: {pinned_id:#06x}` is \
             outside the §16.7 row 8 SOME/IP machine-liveness sub-range \
             [{range_lo:#06x}, {range_hi:#06x}] (RFC F.X-4). The lower \
             SCE-reserved sub-ranges are reserved for §9.6 scxml-invoke \
             and §16.4 region-liveness; pins outside the SCE-reserved \
             namespace collide with OEM-owned service space. Pick a value \
             inside [{range_lo:#06x}, {range_hi:#06x}] or drop the pin to \
             use the auto-assigner."
    )]
    SomeipMachineLivenessServiceIdPinOutOfRange {
        machine: String,
        pinned_id: u16,
        range_lo: u16,
        range_hi: u16,
    },

    /// Two or more machines pinned the same
    /// `someip_machine_liveness_service_id:` — author error, deterministic
    /// conflict at parse time (RFC F.X-4). Operator fix: choose a distinct
    /// pin for one of the listed machines, or drop one pin to let the
    /// counter auto-assign.
    #[error("§16.7 row 8 SOME/IP machine-liveness service-ID pin collision \
             at {pinned_id:#06x}: machines [{}] all pin the same value via \
             deploy.yaml `someip_machine_liveness_service_id:`. Each pin \
             must be unique inside the [0x8280, 0x82FF] sub-range. Repick \
             the pin on one of the listed machines or drop a pin to fall \
             back to the counter auto-assigner.",
             .machines.iter().map(|m| format!("'{m}'"))
                 .collect::<Vec<_>>().join(", "))]
    SomeipMachineLivenessServiceIdPinCollision {
        machines: Vec<String>,
        pinned_id: u16,
    },

    /// A partition declared `barrier_timeout_ms:` with a value that
    /// makes the distributed parallel-final barrier (SCE_MESH.md
    /// §mesh-16.5) meaningless. Today the sole rejected value is `0`: a
    /// zero-millisecond timer would fire before the first region can
    /// report `ParallelRegionDone`, raising
    /// `error.communication / PARALLEL_BARRIER_TIMEOUT` on every
    /// `<parallel>` activation irrespective of region progress — the
    /// knob exists to bound authentic hangs, not to unconditionally
    /// convert barriers into errors. Authors who genuinely want "do
    /// not wait" should omit the knob and let the W3C normative
    /// default (infinity, per spec L2732) apply, then handle
    /// non-completion through standard SCXML transitions. Range-only
    /// at parse time; the deeper rule that `barrier_timeout_ms:`
    /// applies only on partitions hosting a `<parallel>` root is a
    /// SCXML cross-reference rule (SCE_MESH.md §mesh-16.5) — its runtime
    /// consumer is the §mesh-16.5 scope, not this validator.
    #[error(
        "partition '{partition}': `barrier_timeout_ms: {value}` is invalid — {reason}. \
             SCE Mesh §14 L2731-2732 pins the W3C normative default as infinity (null / \
             field omitted); finite values must be >= 1 ms. Either fix the value or drop \
             the key to accept the default."
    )]
    PartitionBarrierTimeoutInvalid {
        partition: String,
        value: u32,
        reason: String,
    },

    /// A distributed `<parallel>` (regions span two or more partitions)
    /// has no partition claiming its root via `hosts_parallel_roots:`
    /// (SCE_MESH.md §mesh-14 rule 12). Without a claimant, the
    /// §mesh-16.5 `ParallelCompletionTracker` has no unique owner and
    /// `done.state.<parallel_id>` cannot be raised. The author repairs
    /// by naming exactly one partition (of those hosting at least one
    /// region of the parallel) as the root.
    #[error("machine '{machine}': distributed `<parallel id=\"{parallel}\">` (regions span \
             partitions {}) has no root claimant. SCE Mesh §14 rule 12 requires exactly \
             one partition to declare `hosts_parallel_roots: [{{ machine: {machine}, \
             parallel: {parallel} }}]`. Add the entry to one of the listed partitions — \
             the root must co-host at least one region of the parallel.",
             .hosting_partitions.iter().map(|p| format!("'{p}'"))
                 .collect::<Vec<_>>().join(", "))]
    PartitionParallelRootUndesignated {
        machine: String,
        parallel: String,
        hosting_partitions: Vec<String>,
    },

    /// Two or more partitions claim the same `(machine, parallel)` pair
    /// as their root (SCE_MESH.md §mesh-14 rule 12). Tracker
    /// ownership is per-`<parallel>`-unique; ambiguous claims would
    /// produce two `done.state.<parallel_id>` raises (one per root).
    /// The author repairs by removing all but one claim.
    #[error("machine '{machine}': `<parallel id=\"{parallel}\">` is claimed as root by \
             multiple partitions: {}. SCE Mesh §14 rule 12 requires exactly one claimant \
             per distributed parallel. Remove the entry from all but one partition's \
             `hosts_parallel_roots:`.",
             .claiming_partitions.iter().map(|p| format!("'{p}'"))
                 .collect::<Vec<_>>().join(", "))]
    PartitionParallelRootAmbiguous {
        machine: String,
        parallel: String,
        claiming_partitions: Vec<String>,
    },

    /// A `hosts_parallel_roots[*].machine:` entry names a machine that
    /// is not in the partition's `machines:` list (SCE_MESH.md §mesh-14 rule
    /// 12 — rule 9 shape applied to root entries). One partition
    /// cannot claim root for a parallel in another partition's
    /// machine's document.
    #[error("partition '{partition}': `hosts_parallel_roots:` entry claims machine \
             '{claimed_machine}' but the partition's `machines:` list is [{}]. SCE Mesh \
             §14 rule 12 applies rule 9 shape to root entries — the claimed machine must \
             be one the partition already lists. Either add '{claimed_machine}' to \
             `machines:` or move the `hosts_parallel_roots:` entry to a partition that \
             already lists it.",
             .partition_machines.iter().map(|m| format!("'{m}'"))
                 .collect::<Vec<_>>().join(", "))]
    PartitionParallelRootNotInMachines {
        partition: String,
        claimed_machine: String,
        partition_machines: Vec<String>,
    },

    /// A partition claims `(machine, parallel)` as its root but hosts
    /// no region of that `<parallel>` in its `contains.parallel_regions:`
    /// (SCE_MESH.md §mesh-14 rule 12). A root that co-hosts no region
    /// would force every region update to cross process boundaries as
    /// inter-partition traffic — the spec rejects the shape to keep the
    /// §mesh-16.5 tracker's aggregation path coherent.
    #[error(
        "partition '{partition}': claims root for machine '{machine}' \
             `<parallel id=\"{parallel}\">` but hosts no region of that parallel in \
             `contains.parallel_regions:`. SCE Mesh §14 rule 12 requires a root claimant \
             to co-host at least one region — otherwise every region update crosses \
             partitions as inter-partition traffic. Either add a region of the parallel \
             to this partition's `contains:`, or move the `hosts_parallel_roots:` entry \
             to a partition that already hosts one."
    )]
    PartitionParallelRootNonHost {
        partition: String,
        machine: String,
        parallel: String,
    },

    /// A partition declared `barrier_timeout_ms:` but did not claim
    /// any `<parallel>` root via `hosts_parallel_roots:` (SCE_MESH.md
    /// §mesh-14 rule 12). The timeout has no §mesh-16.5 tracker to gate
    /// — it would silently do nothing. Distinct from
    /// [`Self::PartitionBarrierTimeoutInvalid`] which is a value-range
    /// check; this diagnostic catches the orthogonal configuration
    /// error of setting a timeout on a partition that is not a root.
    #[error(
        "partition '{partition}': `barrier_timeout_ms: {value}` is set but the \
             partition has no `hosts_parallel_roots:` entries. SCE Mesh §14 rule 12 \
             (L2842) requires the timeout to gate a §16.5 `ParallelCompletionTracker`, \
             and trackers only exist on root-hosting partitions. Either add a \
             `hosts_parallel_roots:` entry (making this partition a root) or drop \
             `barrier_timeout_ms:` (which has no consumer here)."
    )]
    PartitionBarrierTimeoutWithoutRoot { partition: String, value: u32 },

    /// A partition declared `transport_binding: custom_tcp` and
    /// participates in a distributed `<parallel>` (§mesh-16.5) wire-21
    /// route — but the wire-21 channel emitter currently materializes
    /// `PartitionWire21Channel = SCE::Mesh::ShmChannel<>` unconditionally.
    /// Compiling such a partition would produce a shm channel the
    /// runtime never opens, which surfaces at SM step time as a
    /// missing-callback throw inside `sendParallelRegionDone`.
    /// Reject at deploy-validation time so the configuration gap
    /// surfaces here instead of as a delayed runtime fault. Spec §mesh-14
    /// rule 4 accepts custom_tcp; the gap is in the codegen surface
    /// (SCE_MESH.md §mesh-16.5 banner + matrix carve-out).
    #[error(
        "partition '{partition}': `transport_binding: custom_tcp` is set, but the \
             partition participates in distributed `<parallel id=\"{parallel}\">` \
             (machine '{machine}') wire-21 routing. The §16.5 wire-21 channel emitter \
             currently supports `transport_binding: shm` only — a `custom_tcp` channel \
             is not yet generated for ParallelRegionDone forwarding. Either change this \
             partition's `transport_binding:` to `shm` (same-device deployments), or \
             remove the partition from any distributed `<parallel>` route until the \
             custom_tcp wire-21 emitter lands."
    )]
    PartitionWire21CustomTcpUnimplemented {
        partition: String,
        machine: String,
        parallel: String,
    },

    /// SCE_MESH.md §mesh-16.3 R1 — two or more child regions of a
    /// `<parallel>` write the same ancestor-scope data location.
    /// Under `distributability: strict` this is a build failure;
    /// `permissive` (the default) auto-merges the offending regions
    /// per §mesh-16.4 and records a
    /// [`crate::mesh::distributability::MergeNotice`] instead.
    #[error("machine '{machine}', `<parallel id=\"{parallel}\">`: R1 shared-write — \
             regions {} all assign to ancestor data '{location}'. \
             SCE_MESH.md §16.3 R1 forbids this because distribution cannot preserve \
             W3C sequential consistency on shared writable state without cross-process \
             locks. Either place these regions in the same partition or move the \
             shared variable into per-region datamodels. (Set `distributability: \
             permissive` in deploy.yaml to auto-merge instead of failing the build.)",
             .regions.iter().map(|r| format!("'{r}'"))
                 .collect::<Vec<_>>().join(", "))]
    DistributabilityR1SharedWrite {
        machine: String,
        parallel: String,
        location: String,
        regions: Vec<String>,
    },

    /// SCE_MESH.md §mesh-16.3 R2 — a `<transition target>` resolves to a
    /// state inside a sibling region of the same `<parallel>`.
    /// Cross-region transitions require macrostep atomicity across
    /// the W3C exit-set/enter-set computation, which distribution
    /// cannot supply. `strict` fails; `permissive` auto-merges via
    /// §mesh-16.4.
    #[error("machine '{machine}', `<parallel id=\"{parallel}\">`: R2 cross-region \
             transition — regions {} are connected by a transition that crosses \
             the region boundary. SCE_MESH.md §16.3 R2 forbids this because \
             distribution cannot preserve the W3C exit-set/enter-set computation \
             atomically across partitions. Either merge the regions into one \
             partition, or refactor the transition target to an ancestor of the \
             `<parallel>` (which exits it wholesale and is distribution-safe). \
             (Set `distributability: permissive` in deploy.yaml to auto-merge \
             instead of failing the build.)",
             .regions.iter().map(|r| format!("'{r}'"))
                 .collect::<Vec<_>>().join(", "))]
    DistributabilityR2CrossRegionTransition {
        machine: String,
        parallel: String,
        regions: Vec<String>,
    },

    /// A machine declared `platform.class` and `platform.os` that are
    /// not mutually admissible per [`crate::mesh::deploy::PlatformClass::admits_os`]
    /// (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC §synth-5-K). `class: mcu` admits only
    /// `bare_metal` / `rtos`; `class: ap` admits only the general-purpose
    /// OS values. Rejected at parse time so a contradictory pairing
    /// cannot reach the codegen-matrix walker (RFC §synth-5-J-4 / §synth-5-J-5).
    #[error(
        "machine '{machine}': platform.class '{class}' is not compatible with \
             platform.os '{os}'. SCE Mesh §14 (RFC §5.K) admits 'mcu' with \
             os ∈ {{bare_metal, rtos}} and 'ap' with os ∈ {{linux, qnx, macos, \
             freebsd, windows}}. Repair: change either field so the pair becomes \
             admissible, or drop the platform: section to leave the machine \
             unclassified."
    )]
    PlatformClassOsMismatch {
        machine: String,
        class: &'static str,
        os: &'static str,
    },

    /// A machine declared `scheduler.kind: cooperative` without
    /// `scheduler.worker_stack_budget` (SCE Protocol-Synthesis RFC §synth-5-K
    /// `deploy/worker-stack-budget-missing`). The cooperative
    /// worker drives `<send>` queue draining inside a fixed stack
    /// frame; without an authored bound, codegen has no static budget
    /// to gate TLV-decode recursion against. Rejected at parse time.
    #[error(
        "machine '{machine}': scheduler.kind 'cooperative' requires \
             scheduler.worker_stack_budget (bytes). SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/worker-stack-budget-missing`) — cooperative \
             drives the `<send>` queue inside a fixed stack frame; a missing \
             budget would let TLV-decode recursion silently overflow. \
             Repair: add `worker_stack_budget: <bytes>` under `scheduler:` (e.g. \
             4096), or change `kind:` to `tokio` / `rt` to inherit the host \
             runtime's stack defaults."
    )]
    SchedulerCooperativeMissingStackBudget { machine: String },

    /// A machine declared `scheduler.kind: cooperative` without
    /// `scheduler.worker_slot_budget_us` (SCE Protocol-Synthesis RFC §synth-5-K
    /// `deploy/worker-slot-budget-missing`). The cooperative
    /// scheduler hosts each worker for at most this many microseconds
    /// per tick slot; without an authored ceiling, the §synth-5-B aggregate
    /// WCET check has no budget to compare against and the slot-count
    /// derivation (per `super::deploy::validate_machine_scheduler_worker_capacity`)
    /// cannot run. Rejected at parse time.
    #[error(
        "machine '{machine}': scheduler.kind 'cooperative' requires \
             scheduler.worker_slot_budget_us (microseconds). SCE Protocol-Synthesis \
             RFC §synth-5-K (`deploy/worker-slot-budget-missing`) — \
             per-slot WCET ceiling drives the §5.B aggregate WCET check and \
             the cooperative slot-count derivation. Repair: add \
             `worker_slot_budget_us: <us>` under `scheduler:` (e.g. 200), or \
             change `kind:` to `tokio` / `rt` to skip the WCET check."
    )]
    SchedulerCooperativeMissingSlotBudget { machine: String },

    /// A machine declared `scheduler.kind: cooperative` without
    /// `scheduler.keepalive_jitter_budget_us` (SCE Protocol-Synthesis RFC §synth-5-K
    /// `deploy/keepalive-jitter-budget-missing`). The
    /// sum of worst-case slot budgets in one tick window MUST fit inside
    /// this bound, so the consumer check (§synth-5-B aggregate WCET) needs
    /// the ceiling to enforce keepalive emission jitter limits.
    /// Rejected at parse time.
    #[error(
        "machine '{machine}': scheduler.kind 'cooperative' requires \
             scheduler.keepalive_jitter_budget_us (microseconds). SCE Protocol-Synthesis \
             RFC §synth-5-K (`deploy/keepalive-jitter-budget-missing`) \
             — sum of worst-case slot budgets in one tick window must fit \
             inside this bound. Repair: add `keepalive_jitter_budget_us: <us>` \
             under `scheduler:` (recommended default: 0.5 × min lease), or \
             change `kind:` to `tokio` / `rt` to inherit host runtime jitter."
    )]
    SchedulerCooperativeMissingKeepaliveJitterBudget { machine: String },

    /// A machine wrote a `scheduler.session_runtime:` block under a `kind`
    /// other than `tokio` (SCE Protocol-Synthesis RFC §synth-5-Q, Session
    /// runtime; `deploy/scheduler-session-runtime-not-applicable`). The block
    /// configures the runtime a `tokio` host creates for the machine's
    /// sessions; `cooperative` is the SCE-built single-thread tick loop and
    /// `rt` runs in an RTOS task, and neither creates one. Rejected at parse
    /// time.
    #[error(
        "machine '{machine}': scheduler.session_runtime is not applicable to scheduler.kind '{kind}'. \
             SCE Protocol-Synthesis RFC §5.Q (Session runtime, \
             `deploy/scheduler-session-runtime-not-applicable`) — the block \
             configures the runtime a `tokio` host creates for the session, and \
             a '{kind}' scheduler creates none. \
             Repair: remove `session_runtime` from `scheduler:`, or change `kind:` to `tokio`."
    )]
    SchedulerSessionRuntimeNotApplicable {
        machine: String,
        /// The scheduler kind as the deploy spells it.
        kind: &'static str,
    },

    /// A `tokio` machine whose `session_runtime.worker_threads` contradicts its
    /// `session_runtime.drive` (SCE Protocol-Synthesis RFC §synth-5-Q, Session
    /// runtime; `deploy/scheduler-worker-threads-invalid`). A worker pool needs
    /// a stated count of at least 1, and a count with no worker pool is read
    /// by nothing. Rejected at parse time.
    #[error(
        "machine '{machine}': {fault}. \
             SCE Protocol-Synthesis RFC §5.Q (Session runtime, \
             `deploy/scheduler-worker-threads-invalid`). \
             Repair: write `drive: worker-pool` with `worker_threads: <n>` (n >= 1), \
             or write `drive: own-thread` and remove `worker_threads`."
    )]
    SchedulerWorkerThreadsInvalid {
        machine: String,
        fault: WorkerThreadsFault,
        /// The figure the deploy states, when it states one.
        worker_threads: Option<u32>,
    },

    /// A `tokio` machine whose `session_runtime.rx_busy_poll_us` cannot be a
    /// wait budget (SCE Protocol-Synthesis RFC §synth-5-Q, Session runtime;
    /// `deploy/scheduler-rx-busy-poll-invalid`): 0, which is the spelling of
    /// leaving it off twice, or longer than the scheduler's own
    /// `tick_period_us`. Rejected at parse time.
    #[error(
        "machine '{machine}': {fault}. \
             SCE Protocol-Synthesis RFC §5.Q (Session runtime, \
             `deploy/scheduler-rx-busy-poll-invalid`). \
             Repair: write `rx_busy_poll_us: <us>` of at least 1 and, when `tick_period_us` \
             is declared, no more than it, or remove `rx_busy_poll_us` to leave it off."
    )]
    SchedulerRxBusyPollInvalid {
        machine: String,
        fault: RxBusyPollFault,
        /// The figure the deploy states.
        rx_busy_poll_us: u32,
    },

    /// A `machines.<m>.queryables[].key` that no matcher can be generated for
    /// (SCE Protocol-Synthesis RFC §synth-5-R, Queryables a machine serves;
    /// `deploy/queryable-key-invalid`). A declared key is literal chunks and
    /// whole-chunk `*` and `**`. Rejected at parse time.
    #[error(
        "machine '{machine}': queryable '{name}' declares the key '{key}', and {fault}. \
             SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, \
             `deploy/queryable-key-invalid`). \
             Repair: write the key as `/`-separated chunks, each a literal, `*` or `**`."
    )]
    QueryableKeyInvalid {
        machine: String,
        name: String,
        key: String,
        fault: QueryableKeyFault,
    },

    /// Two queryables of a machine declare the same key
    /// (`deploy/queryable-key-duplicate`): a query for it would have two
    /// answers and the generated matching names one. Overlapping keys are
    /// not this error. Rejected at parse time.
    #[error(
        "machine '{machine}': queryables '{first}' and '{second}' both declare the key '{key}'. \
             SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, \
             `deploy/queryable-key-duplicate`). \
             Repair: give one of them a different key, or remove one."
    )]
    QueryableKeyDuplicate {
        machine: String,
        key: String,
        first: String,
        second: String,
    },

    /// A `machines.<m>.queryables[].name` the generated code cannot spell
    /// (`deploy/queryable-name-invalid`). Rejected at parse time.
    #[error(
        "machine '{machine}': queryable '{name}': {fault}. \
             SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, \
             `deploy/queryable-name-invalid`). \
             Repair: name it with an ASCII letter or `_` followed by letters, digits or `_`, \
             not a Rust keyword, and distinct from the machine's other queryables."
    )]
    QueryableNameInvalid {
        machine: String,
        name: String,
        fault: QueryableNameFault,
    },

    /// A `machines.<m>.queryables[].reply` that does not say what is
    /// answered (`deploy/queryable-reply-invalid`). Rejected at parse time.
    #[error(
        "machine '{machine}': queryable '{name}': {fault}. \
             SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, \
             `deploy/queryable-reply-invalid`). \
             Repair: state `encoding` as `type/subtype` and exactly one of `body` and `document` \
             (a `document` is `application/json`)."
    )]
    QueryableReplyInvalid {
        machine: String,
        name: String,
        fault: QueryableReplyFault,
    },

    /// A `machines.<m>.queryables[].reply.document` whose shape has no
    /// bounded writer (`deploy/queryable-document-invalid`). `path` is the
    /// field the fault is at, `a.b` for a field of an object and `a[]` for
    /// the element of an array; empty for the document itself. Rejected at
    /// parse time.
    #[error(
        "machine '{machine}': queryable '{name}', document field '{path}': {fault}. \
             SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, \
             `deploy/queryable-document-invalid`). \
             Repair: give every field a code-identifier `name` and a type, every `string` a \
             `max_len`, every `array` a `max_items` and `items`, and every `object` its `fields`."
    )]
    QueryableDocumentInvalid {
        machine: String,
        name: String,
        path: String,
        fault: QueryableDocumentFault,
    },

    /// A machine declared more workers (entries under `machines.<m>.workers`)
    /// than the cooperative scheduler can host in one tick window
    /// (SCE Protocol-Synthesis RFC §synth-5-K
    /// `deploy/scheduler-incompatible-with-worker-count`). The
    /// derived ceiling is `floor(tick_period_us / worker_slot_budget_us)`;
    /// `workers.len()` exceeds this. The forge-side anchor for the same
    /// failure mode is `worker/scheduler-unsupported` (spec §synth-5-D),
    /// raised during [`crate::compile_forge_with_deploy`] for
    /// the specific Worker doc that overflowed the budget.
    #[error(
        "machine '{machine}': declared {worker_count} workers under \
             machines.{machine}.workers, but cooperative scheduler can host \
             only {slot_count} per tick window (derived from tick_period_us \
             {tick_period_us} / worker_slot_budget_us {worker_slot_budget_us}). \
             SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/scheduler-incompatible-with-worker-count`). Repair: \
             raise `tick_period_us`, lower `worker_slot_budget_us`, remove \
             excess workers, or switch `scheduler.kind:` to a preemptive \
             host (`tokio` / `rt`)."
    )]
    SchedulerIncompatibleWithWorkerCount {
        machine: String,
        worker_count: u32,
        slot_count: u32,
        tick_period_us: u32,
        worker_slot_budget_us: u32,
    },

    /// A machine declared more Timer docs under `machines.<m>.timers`
    /// than `scheduler.timer_wheel_depth` can accommodate
    /// (SCE Protocol-Synthesis RFC §synth-5-D `timer/slot-overflow`).
    /// The MCU static timer wheel is sized at compile time; each
    /// timer slot is one wheel cell.
    #[error(
        "machine '{machine}': declared {timer_count} timers under \
             machines.{machine}.timers, but scheduler.timer_wheel_depth = \
             {wheel_depth} slots cannot accommodate them. SCE Protocol-Synthesis \
             RFC §synth-5-D (`timer/slot-overflow`) — the static \
             timer wheel is sized at compile time. Repair: raise \
             `scheduler.timer_wheel_depth`, remove excess timers, or \
             switch to `scheduler.kind: tokio` / `rt` to inherit \
             host runtime timer scheduling."
    )]
    TimerSlotOverflow {
        machine: String,
        timer_count: u32,
        wheel_depth: u32,
    },

    // ── §synth-5-K `links:` block parse-time + cross-doc validators
    //    (SCE Protocol-Synthesis RFC §synth-5-K). 9 codes total: 7
    //    spec-named + 2 cross-doc. The
    //    anti-flood family follows further below in this enum; the
    //    §synth-5-M reassembly cross-doc codes live on
    //    `crate::forge::error::ValidationError`. ──
    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-driver-unknown`). `machines.<n>.links.<name>.driver`
    /// names a driver that is not in the known-driver baseline
    /// (currently `{lwip_udp, lwip_tcp}`) AND not declared as a forge
    /// `<scxml sce:kind="link" name="X">` document in the build's
    /// cross-doc registry.
    ///
    /// `candidates` carries the sorted union (known-driver + forge
    /// link-doc names); the registry-driven
    /// expansion lets new forge link-kind docs extend the validator
    /// without freezing the Rust enum surface.
    #[error(
        "machine '{machine}': link '{link_name}' declares driver \
             '{driver}' which is unknown. SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-driver-unknown`) — the build's \
             closed-allowlist + forge `<sce:link>` cross-doc registry \
             union does not contain this driver. Repair: pick one of \
             [{}].",
        crate::forge::error::joined_or_none(.candidates)
    )]
    LinkDriverUnknown {
        machine: String,
        link_name: String,
        driver: String,
        /// Sorted candidate set (known-driver baseline union forge
        /// `<sce:link>` document names). Empty list when nothing is
        /// known — diagnostic still surfaces the unknown driver but
        /// the `Fix::ReplaceOneOf` will be empty.
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-mtu-missing-on-fragmenting-link`). A link with
    /// `domain_attrs.trust_class: established_session` (the only trust
    /// class permitted to carry Fragment traffic per RFC §synth-5-M)
    /// declares no `mtu_bytes`. The build cannot size reassembly
    /// pool slots per the §synth-5-M `reassembly/max-fragments-insufficient-
    /// for-mtu` consumer.
    ///
    /// **Under-approximation note**: the parse-time check uses the
    /// trust-class signal as a conservative proxy for "Fragment-FSM-
    /// bound link" — precise reassembly-pool-bound detection happens in
    /// the cross-doc step (`validate_reassembly_cross_doc`). Authors
    /// who declare an `established_session` link without `mtu_bytes`
    /// see this earlier than the §synth-5-M reassembly consumer.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `domain_attrs.trust_class: established_session` but \
             `mtu_bytes:` is absent. SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-mtu-missing-on-fragmenting-link`) \
             — only `established_session` trust class carries Fragment \
             traffic (RFC §synth-5-M) and the build cannot size \
             reassembly pool slots without the link-layer MTU. Repair: \
             add `mtu_bytes: <bytes>` under this link entry (e.g. \
             1472 for UDP/IPv4 over Ethernet)."
    )]
    LinkMtuMissingOnFragmentingLink { machine: String, link_name: String },

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-mtu-below-driver-floor`). `mtu_bytes` declared
    /// smaller than the driver's minimum payload; the driver default
    /// would override silently. Baseline driver floors:
    /// `lwip_udp` = 28 (IPv4 minimum header), `lwip_tcp` = 40
    /// (IPv4+TCP minimum). Unknown drivers silent-skip this check
    /// until their floor is registered.
    #[error(
        "machine '{machine}': link '{link_name}' declares `mtu_bytes: \
             {declared_mtu}` which is below driver '{driver}'s minimum \
             payload floor ({driver_floor}). SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-mtu-below-driver-floor`) — \
             the driver's default minimum would override the declared \
             value silently. Repair: raise `mtu_bytes` to >= \
             {driver_floor}, or change the driver to one with a smaller \
             header floor."
    )]
    LinkMtuBelowDriverFloor {
        machine: String,
        link_name: String,
        driver: String,
        declared_mtu: u32,
        driver_floor: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-C + §synth-8 Q8 —
    /// the forge `<sce:link-class>` value declared on the link doc
    /// does not match the protocol class implied by the deploy.yaml
    /// `driver:` allowlist entry. Each core driver implements
    /// exactly one class (`lwip_udp`→udp, `lwip_tcp`→tcp,
    /// `serial_uart`→serial, `websocket_tcp`→websocket); a mismatch
    /// would compile but produce a wrapper whose `LINK_CLASS` const
    /// disagrees with the bound driver impl, surfacing at runtime
    /// as framer/decode errors. C11-WebSocket follow-up RFC §5.1 +
    /// parent C11 RFC §5.2 named this hook for closure once the
    /// driver matrix reached 4×4; `60fba30c` (C11-WebSocket
    /// landing) satisfied the trigger.
    #[error(
        "machine '{}': link '{}' declares forge \
             `<sce:link-class>{}</sce:link-class>` but \
             deploy.yaml binds `driver: {}` which implements \
             class '{}'. SCE Protocol-Synthesis RFC §synth-5-C \
             + §synth-8 Q8 \
             (`deploy/link-driver-class-mismatch`) — each core \
             driver implements exactly one protocol class. Repair: \
             change `driver:` to the entry matching the declared \
             class, or change `<sce:link-class>` to match the bound \
             driver.",
        .0.machine, .0.link_name, .0.declared_class, .0.driver, .0.expected_class
    )]
    LinkDriverClassMismatch(Box<LinkDriverClassMismatchPayload>),

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-expected-p99-exceeds-mtu`).
    /// `expected_p99_bytes > mtu_bytes`; the p99 message would always
    /// fragment. The structural warning fires at parse-time
    /// regardless of pool binding — the §synth-5-M reassembly consumer
    /// (`reassembly/expected-fragmentation-rate-high`) refines this
    /// in the reassembly-pool-bound-to-link cross-doc step
    /// (`validate_reassembly_cross_doc`).
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `expected_p99_bytes: {expected_p99_bytes}` which exceeds \
             `mtu_bytes: {mtu_bytes}`. SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-expected-p99-exceeds-mtu`) — the \
             p99 message would always fragment. Repair: lower \
             `expected_p99_bytes` to <= `mtu_bytes`, or raise \
             `mtu_bytes` (driver permitting), or bind a reassembly \
             pool to this link via a forge `<sce:link>` declaration."
    )]
    LinkExpectedP99ExceedsMtu {
        machine: String,
        link_name: String,
        expected_p99_bytes: u32,
        mtu_bytes: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-burst-absorption-insufficient`). `burst_pps × 1s`
    /// of worst-case inbound exceeds the RX pool's drain rate within
    /// one cooperative tick window. Cross-doc consumer of
    /// `resolve_link_rx_pool_slot_count` (joins `deploy.links.<X>` →
    /// forge `<sce:link>` → `<sce:rx-pool ref>` → ForgePoolRegistry's
    /// BufferPoolModel slot_count). Threshold: `slot_count × 1_000_000
    /// / tick_period_us < burst_pps × 2` (safety factor 2.0 per §synth-5-K).
    /// Silent-skips on any join failure or missing
    /// `scheduler.tick_period_us` / `burst_pps`.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `burst_pps: {burst_pps}` against RX pool '{pool_name}' \
             with `<sce:slot-count>{slot_count}</sce:slot-count>` \
             and scheduler `tick_period_us: {tick_period_us}`. \
             Effective drain capacity is {drain_per_second} pps \
             (with the 2.0 safety factor required by SCE Protocol-Synthesis \
             RFC §synth-5-K), insufficient for the declared \
             burst. Repair: raise `<sce:slot-count>` on pool \
             '{pool_name}', lower `scheduler.tick_period_us`, or \
             switch `rx_dispatch: isr_to_pool` when currently \
             `worker_tick`."
    )]
    LinkBurstAbsorptionInsufficient {
        machine: String,
        link_name: String,
        pool_name: String,
        slot_count: u32,
        burst_pps: u32,
        tick_period_us: u32,
        drain_per_second: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-rx-dispatch-worker-tick-on-high-burst`).
    /// `rx_dispatch: worker_tick` declared but one tick window of
    /// arrivals overruns the RX pool: `burst_pps × tick_period_us /
    /// 1_000_000 > slot_count`. Cross-doc consumer of
    /// `resolve_link_rx_pool_slot_count`. Silent-skips on any join
    /// failure or missing `scheduler.tick_period_us` / `burst_pps`.
    #[error(
        "machine '{machine}': link '{link_name}' resolves to \
             `rx_dispatch: worker_tick` but one tick window of \
             arrivals overruns RX pool '{pool_name}'. \
             `burst_pps × tick_period_us / 1_000_000 = {arrivals_per_tick}` \
             exceeds `<sce:slot-count>{slot_count}</sce:slot-count>`. \
             SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-rx-dispatch-worker-tick-on-high-burst`). \
             Repair: switch `rx_dispatch: isr_to_pool` (descriptor-ring \
             re-arm absorbs the burst), raise `<sce:slot-count>` on \
             pool '{pool_name}' to admit the per-tick arrivals, or \
             lower `scheduler.tick_period_us` so each window admits \
             fewer arrivals."
    )]
    LinkRxDispatchWorkerTickOnHighBurst {
        machine: String,
        link_name: String,
        pool_name: String,
        slot_count: u32,
        burst_pps: u32,
        tick_period_us: u32,
        arrivals_per_tick: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K
    /// (`deploy/link-burst-pps-missing-on-isr-dispatch`). The resolved
    /// `rx_dispatch` is `IsrToPool` but `burst_pps` is not declared.
    /// ISR fast-path requires the rate to size descriptor ring +
    /// validate stack budget. Fires at parse-time since the
    /// resolution is purely intra-link-config (per the conditional
    /// `rx_dispatch` default).
    #[error(
        "machine '{machine}': link '{link_name}' resolves to \
             `rx_dispatch: isr_to_pool` but `burst_pps` is not declared. \
             SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/link-burst-pps-missing-on-isr-dispatch`) — ISR \
             fast-path requires `burst_pps` to size the descriptor \
             ring and validate the stack budget. Repair: declare \
             `burst_pps: <pps>`, or explicitly set `rx_dispatch: \
             worker_tick` to opt into the slower cooperative-tick \
             path."
    )]
    LinkBurstPpsMissingOnIsrDispatch { machine: String, link_name: String },

    /// Cross-doc link validator pair (§synth-5-K). A forge
    /// `<scxml sce:kind="link" name="X">` document was declared in the
    /// build's cross-doc registry but no `machines.<n>.links.<X>`
    /// entry exists in deploy.yaml. The forge-side link declares its
    /// framer / codec / pool refs but has no deploy-side wire endpoint
    /// to bind. Author repair: add the deploy entry, or remove the
    /// orphan forge link doc.
    ///
    /// `candidates` carries the sorted deploy-side link name set
    /// across the build (union across all machines) — primary repair
    /// is adding the missing entry, but knowing what names ARE
    /// declared helps the author spot typos.
    #[error(
        "forge `<sce:link name=\"{link_name}\">` declared but no \
             `deploy.yaml::machines.<n>.links.{link_name}` entry \
             exists. Cross-doc validator \
             (`deploy/link-not-declared-in-deploy`). Repair: add the deploy entry under one of [\
             {}] or another machine, or remove the \
             forge link doc.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    LinkNotDeclaredInDeploy {
        link_name: String,
        candidates: Vec<String>,
    },

    /// Cross-doc link validator pair (§synth-5-K). A
    /// `deploy.yaml::machines.<n>.links.<X>` entry exists but no
    /// forge `<sce:link name="X">` was declared/imported in the
    /// build. The deploy entry has no wire framer / codec pairing —
    /// dead config. Author repair: add the forge `<sce:link>` doc, or
    /// remove the orphan deploy entry.
    #[error(
        "machine '{machine}': link '{link_name}' declared in \
             deploy.yaml but no forge `<scxml sce:kind=\"link\" \
             name=\"{link_name}\">` document was declared/imported. \
             Cross-doc validator \
             (`deploy/link-not-declared-in-forge`). Repair: declare the forge link doc and import it \
             from a statechart/worker on this machine, or pick one \
             of [{}] (forge link doc names known to \
             this build), or remove the orphan deploy entry.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    LinkNotDeclaredInForge {
        machine: String,
        link_name: String,
        candidates: Vec<String>,
    },

    /// docs/adr/0111, D1 as amended 2026-12-08
    /// (`deploy/link-endpoint-not-exactly-one`). A link's entry is bound at
    /// one endpoint (`bind`) or at one for each listener its document names
    /// (`listeners`), and this one writes neither or both. Parse-time: the
    /// rule is the entry's own.
    #[error(
        "machine '{machine}': link '{link_name}' {written}. A link is bound at one \
         endpoint (`bind`) or at one for each listener its document names \
         (`listeners`), so its entry writes exactly one of the two (ADR 0111, \
         `deploy/link-endpoint-not-exactly-one`)."
    )]
    LinkEndpointNotExactlyOne {
        machine: String,
        link_name: String,
        written: LinkEndpointsWritten,
    },

    /// docs/adr/0111, D1 as amended 2026-12-08
    /// (`deploy/link-listener-not-bound`). The link's document names a
    /// listener (`<sce:listener name="N"/>`) and the entry's `listeners`
    /// gives it no endpoint, so the host has nowhere to accept its instances.
    /// Cross-doc: the names are the link document's.
    #[error(
        "machine '{machine}': link '{link_name}' gives listener '{listener}' no \
         endpoint, and the link's document names it. The deployment binds each \
         listener a link names (ADR 0111, `deploy/link-listener-not-bound`). \
         Repair: write `listeners.{listener}: <endpoint>` under this link, in \
         place of `bind` where the entry writes one."
    )]
    LinkListenerNotBound {
        machine: String,
        link_name: String,
        listener: String,
    },

    /// docs/adr/0111, D1 as amended 2026-12-08
    /// (`deploy/link-listener-not-declared`). The entry's `listeners` gives
    /// an endpoint to a name the link's document does not declare, so no
    /// instance is ever accepted on it. `candidates` are the names the
    /// document declares, in its order; empty for a link that names none.
    /// Cross-doc: the names are the link document's.
    #[error(
        "machine '{machine}': link '{link_name}' gives an endpoint to listener \
         '{listener}', which the link's document does not name (it names: {}). The \
         deployment binds the listeners a link names and no other (ADR 0111, \
         `deploy/link-listener-not-declared`). Repair: write a name the link \
         declares, declare this one in the link's `<sce:listeners>`, or bind a \
         link that names none at one endpoint with `bind`.",
        crate::forge::error::joined_or_none(.candidates)
    )]
    LinkListenerNotDeclared {
        machine: String,
        link_name: String,
        listener: String,
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/stage-copy-policy-unknown`).
    /// `pool_defaults.stage_copy_policy` declared with a value other
    /// than `warn` / `error` / `forbid`. Parse-time typo guard;
    /// FixCarriesCandidates over the closed set.
    #[error(
        "machine '{machine}': `pool_defaults.stage_copy_policy: \
             {value}` is not a known policy. SCE Protocol-Synthesis RFC §synth-5-K \
             (`deploy/stage-copy-policy-unknown`) — \
             closed-set typo guard. Repair: pick one of \
             [{}].",
        crate::forge::error::joined_or_none(.candidates)
    )]
    StageCopyPolicyUnknown {
        machine: String,
        value: String,
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/session-arming-quota-missing`). Link declares
    /// `trust_class: session_arming` but no `session_arming_quota`.
    /// Hard error.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `trust_class: session_arming` but no \
             `session_arming_quota`. SCE Protocol-Synthesis RFC §synth-5-K \
             — without a cap an attacker can fill every \
             `Accepting.*` slot. Repair: declare \
             `session_arming_quota: <count>` (MCU recommended 8, AP \
             recommended 32 per §synth-5-K)."
    )]
    SessionArmingQuotaMissing { machine: String, link_name: String },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/accept-rate-config-missing`). `trust_class:
    /// session_arming` link missing `accept_rate_per_sec` or
    /// `accept_rate_burst`.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `trust_class: session_arming` but missing \
             accept-rate config: {missing_fields}. SCE Protocol-Synthesis \
             RFC §synth-5-K — token-bucket rate-limit is \
             required to prevent half-open quota saturation. Repair: \
             declare both `accept_rate_per_sec` and \
             `accept_rate_burst` (§synth-5-K recommends \
             defaults `accept_rate_per_sec: 4` MCU / `16` AP and \
             `accept_rate_burst: 2 × accept_rate_per_sec`)."
    )]
    AcceptRateConfigMissing {
        machine: String,
        link_name: String,
        missing_fields: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/session-arming-fields-on-non-arming-link`). Anti-
    /// flood / stateless_accept fields declared on a `trust_class:
    /// untrusted` or `established_session` link where `Accepting.*`
    /// is never instantiated.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `trust_class: {trust_class}` but anti-flood / \
             stateless_accept fields are present ({offending_fields}). \
             SCE Protocol-Synthesis RFC §synth-5-K — `Accepting.*` is \
             never instantiated on this trust class so the fields are \
             dead config (suggests author confusion about which link \
             is the listener). Repair: change `trust_class` to \
             `session_arming` on link '{link_name}' if it is in fact \
             the listener, or remove the dead fields."
    )]
    SessionArmingFieldsOnNonArmingLink {
        machine: String,
        link_name: String,
        trust_class: String,
        offending_fields: String,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/stateless-accept-required-on-untrusted-source`).
    /// Link with `domain_attrs.untrusted_source: true` but no
    /// `stateless_accept` block.
    #[error(
        "machine '{machine}': link '{link_name}' declares \
             `domain_attrs.untrusted_source: true` but no \
             `stateless_accept` block. SCE Protocol-Synthesis RFC §synth-5-K \
             — links exposed to networks the deployment \
             does not control must use HMAC cookies to prevent \
             stateful spoofing. Repair: add a `stateless_accept:` \
             block with `mode`, `cookie_lifetime_ms`, \
             `key_rotation_s`, `hmac_extern`, `rng_extern` per §synth-5-K, \
             or set `untrusted_source: false` if the \
             link is on a controlled network."
    )]
    StatelessAcceptRequiredOnUntrustedSource { machine: String, link_name: String },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/stateless-accept-key-rotation-shorter-than-lifetime`).
    /// `key_rotation_s × 1000 ≤ 2 × cookie_lifetime_ms`.
    #[error(
        "machine '{machine}': link '{link_name}' \
             `stateless_accept.key_rotation_s: {key_rotation_s}` × 1000 \
             ≤ 2 × `cookie_lifetime_ms: {cookie_lifetime_ms}` \
             ({rotation_ms} ≤ {lifetime_doubled}). SCE Protocol-Synthesis RFC §synth-5-K \
             — the previous-key honor window cannot \
             bridge a rotation, so handshakes near rotation boundaries \
             get spurious cookie rejection. Repair: raise \
             `key_rotation_s` to > `2 × cookie_lifetime_ms / 1000`, or \
             lower `cookie_lifetime_ms` to < `key_rotation_s × 500`."
    )]
    StatelessAcceptKeyRotationShorterThanLifetime {
        machine: String,
        link_name: String,
        key_rotation_s: u32,
        cookie_lifetime_ms: u32,
        rotation_ms: u64,
        lifetime_doubled: u64,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/session-arming-quota-vs-peer-table-invariant-violated`).
    /// `session_arming_quota × max_handshake_time_s > peer_table.capacity`.
    /// A slow legitimate handshake can be evicted under attack.
    #[error(
        "machine '{machine}': link '{link_name}' \
             `session_arming_quota: {session_arming_quota}` × \
             `stateless_accept.max_handshake_time_s: {max_handshake_time_s}` \
             > `stateless_accept.peer_table.capacity: {peer_table_capacity}` \
             ({product} > {peer_table_capacity}). SCE Protocol-Synthesis RFC §synth-5-K \
             — a slow legitimate handshake can be \
             evicted under attack when the attacker churns the quota \
             faster than the per-peer table can absorb. Repair: raise \
             `peer_table.capacity` to ≥ {product}, or lower \
             `session_arming_quota` or `max_handshake_time_s` so the \
             product fits the table."
    )]
    SessionArmingQuotaVsPeerTableInvariantViolated {
        machine: String,
        link_name: String,
        session_arming_quota: u32,
        max_handshake_time_s: u32,
        peer_table_capacity: u32,
        product: u64,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-K verbatim
    /// (`deploy/stateless-accept-extern-not-whitelisted`). `hmac_extern`
    /// or `rng_extern` symbol not present in `sce_intrinsics_runtime`
    /// core whitelist AND not declared in any loaded `target_plugin`.
    /// The wire payload's `candidates` field rides the closed sorted
    /// union of baseline + plugin symbols so authors get a `Fix::
    /// ReplaceOneOf` shape (FixCarriesCandidates non_overlap_class).
    #[error(
        "machine '{machine}': link '{link_name}' \
             `stateless_accept.{role}_extern: {extern_name}` not present \
             in the §5.I baseline intrinsics whitelist AND not declared \
             in any loaded `target_plugin`. SCE Protocol-Synthesis RFC §synth-5-K \
             — `hmac_extern` and `rng_extern` symbols \
             must come from the baseline registry or a target-plugin \
             entry. Repair: spell the symbol exactly as it appears in \
             the baseline registry or add the symbol to a loaded \
             target-plugin file."
    )]
    StatelessAcceptExternNotWhitelisted {
        machine: String,
        link_name: String,
        extern_name: String,
        role: String,
        candidates: Vec<String>,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-N verbatim
    /// (`link/concurrent-count-exceeds-scheduler-slots`). MCU-only:
    /// the cooperative scheduler's per-tick slot ceiling is
    /// `floor(tick_period_us / per_link_budget_us)` (mirroring
    /// `validate_machine_scheduler_worker_capacity`);
    /// when `links.len() > slot_count`, a fixed-order round-robin
    /// cannot service every link within one tick.
    #[error(
        "machine '{machine}' (MCU): {link_count} links declared but the cooperative scheduler accommodates only {slot_count} per-tick slots \
         (`floor(tick_period_us {tick_period_us} / per_link_budget_us {per_link_budget_us}) = {slot_count}`). \
         SCE Protocol-Synthesis RFC §synth-5-N — more links than the cooperative scheduler can accommodate. \
         Repair: raise `per_link_budget_us`, lower `tick_period_us`, or remove a link declaration from `machines.<m>.links`."
    )]
    LinkConcurrentCountExceedsSchedulerSlots {
        machine: String,
        link_count: u32,
        slot_count: u32,
        tick_period_us: u32,
        per_link_budget_us: u32,
    },

    /// SCE Protocol-Synthesis RFC §synth-5-N verbatim
    /// (`link/per-link-budget-exceeds-tick-period`). The per-link
    /// budget must fit inside one cooperative tick:
    /// `per_link_budget_us > tick_period_us` (single-
    /// link sanity check). Author-side repair is two-axis (lower
    /// budget or raise tick period).
    #[error(
        "machine '{machine}': `scheduler.per_link_budget_us: {per_link_budget_us}` exceeds `scheduler.tick_period_us: {tick_period_us}`. \
         SCE Protocol-Synthesis RFC §synth-5-N — a single link's budget cannot exceed the entire cooperative tick. \
         Repair: lower `per_link_budget_us` to ≤ `tick_period_us`, or raise `tick_period_us`."
    )]
    LinkPerLinkBudgetExceedsTickPeriod {
        machine: String,
        per_link_budget_us: u32,
        tick_period_us: u32,
    },

    /// EventSchema typed-event support (mesh cross-machine
    /// validation): a `<send target="#{receiver_machine}">` in a
    /// statechart deployed on `{sender_machine}` carries event name
    /// `{event_name}`, but the sender's and receiver's imported
    /// EventSchema for that event are not revisions of one schema
    /// (docs/adr/0044) or one side declares a schema while the other
    /// does not (partial coverage). Wire code:
    /// `mesh/event-schema-mismatch`. Repair is author-domain: realign
    /// the two schemas (a later revision keeps every field of an
    /// earlier one and adds fields with `sce:since` and `sce:default`)
    /// or declare a schema on the side that is missing it.
    #[error(
        "cross-machine schema mismatch on event '{event_name}' between sender machine '{sender_machine}' and receiver machine '{receiver_machine}': {reason}"
    )]
    EventSchemaMismatch {
        /// SCXML event name (the `event="..."` attribute on the
        /// offending `<send target="#...">`).
        event_name: String,
        /// Machine id hosting the statechart that authored the
        /// `<send target="#...">`.
        sender_machine: String,
        /// Machine id targeted by the send (the value after `#` in
        /// `target`).
        receiver_machine: String,
        /// Why the schemas were rejected — distinguishes two schemas
        /// that are not revisions of one from the partial-coverage
        /// cases without forcing consumers to substring-grep the
        /// `Display` text.
        reason: EventSchemaMismatchReason,
    },
}

impl DeployError {
    /// The key of the deployment this refusal is about (docs/adr/0106, #76):
    /// what [`Self::mark_in`] places it by. A refusal of a key the author did
    /// not write names the key it is missing from, or the missing key itself
    /// under it (the lookup stands on the deepest key that was written).
    ///
    /// `None` for the refusals that are about no key: the file could not be
    /// read, its YAML could not be (it carries the place serde read it at), or
    /// a count over the whole deployment ran past a ceiling.
    ///
    /// ⚠ No `_` arm: a new refusal decides where it stands here, or the crate
    /// does not build.
    pub fn key_path(&self) -> Option<DeployKeyPath> {
        use DeployKeyPath as P;
        let binding =
            |machine: &str, binding: &str| P::machine(machine).key("bindings").key(binding);
        let queryable =
            |machine: &str, name: &str| P::machine(machine).key("queryables").item("name", name);
        let session_runtime =
            |machine: &str| P::machine(machine).key("scheduler").key("session_runtime");
        let last = |names: &[String]| names.last().cloned().unwrap_or_default();
        Some(match self {
            Self::ReadFile { .. }
            | Self::Yaml { .. }
            | Self::SomeipScxmlInvokeServiceIdOverflow { .. }
            | Self::SomeipLivenessServiceIdOverflow { .. }
            | Self::SomeipMachineLivenessServiceIdOverflow { .. }
            | Self::LinkNotDeclaredInDeploy { .. } => return None,
            Self::UnsupportedVersion { .. } => P::root("version"),
            Self::InvalidLanguages { key, language, .. } => {
                let at = P::root("languages").key(key);
                match language {
                    Some(language) if *key == "supported" => at.value(language),
                    _ => at,
                }
            }
            Self::DuplicateMachine { machine, .. }
            | Self::ScxmlInvokeTargetConflict { machine, .. }
            | Self::PartitionSynthInfixCollision { machine } => P::machine(machine),
            Self::ChildEntryShape { machine, .. } => P::machine(machine).key("invoked_by"),
            Self::ChildUnknownParent { machine, .. } | Self::ChildPooledParent { machine, .. } => {
                P::machine(machine).key("invoked_by").key("machine")
            }
            Self::ChildDuplicateSite { second, .. } => P::machine(second).key("invoked_by"),
            Self::ChildPartitioned { machine, partition } => {
                P::partition(partition).key("machines").value(machine)
            }
            Self::ChildUnknownInvoke { machine, .. } | Self::ChildGeneratedId { machine, .. } => {
                P::machine(machine).key("invoked_by").key("invoke")
            }
            Self::ChildUndeclared { parent, .. } => P::machine(parent),
            Self::InvalidOrderingTimings { machine, .. } => P::machine(machine).key("ordering"),
            Self::InvalidDedupWindow { machine, .. } => P::machine(machine).key("dedup"),
            Self::DeliveryConflict {
                machine, target, ..
            } => binding(machine, target),
            Self::InvalidCustomTcpSocket { device, .. } => {
                P::device(device).key("transports").key("custom_tcp")
            }
            Self::InvalidDdsQos { device, .. } => {
                P::device(device).key("transports").key("dds").key("qos")
            }
            Self::InvalidLiveliness { machine, .. } => P::machine(machine).key("liveliness"),
            Self::InvalidServerResponseDeadline { machine, .. } => P::machine(machine)
                .key("server")
                .key("response_deadline_ms"),
            Self::InvalidOutboundBuffer { machine, .. } => {
                P::machine(machine).key("outbound_buffer")
            }
            Self::InvalidSessions { machine, .. } => P::machine(machine).key("sessions"),
            Self::InvalidInstances { machine, .. } => P::machine(machine).key("instances"),
            Self::InvalidMembers { machine, field, .. } => match field {
                Some(field) => P::machine(machine).key("members").key(field),
                None => P::machine(machine).key("members"),
            },
            Self::InvalidJournal { at, .. } => match at {
                JournalDeclaration::Journal { machine } => P::machine(machine).key("journal"),
                JournalDeclaration::Follows { machine, followed } => {
                    let follows = P::machine(machine).key("follows");
                    match followed {
                        Some(name) => follows.value(name),
                        None => follows,
                    }
                }
                JournalDeclaration::Stream { stream } => P::root("streams").key(stream),
            },
            Self::InvalidSubscribable { machine, at, .. } => at.key_path(machine),
            Self::ReadableMismatch { machine, at, .. } => at.key_path(machine),
            Self::InvalidServer(payload) => payload.key_path(),
            Self::SubscribableAudienceNotOpen {
                machine,
                value,
                audience,
            } => SubscribableAt::Audience {
                value: value.clone(),
                machine: audience.clone(),
            }
            .key_path(machine),
            Self::SubscribableNotDurable { machine } => SubscribableAt::List.key_path(machine),
            Self::SubscribableUnsigned(payload) => {
                binding(&payload.machine, &payload.binding).key(payload.field)
            }
            Self::InvalidReceipt { machine, .. } => P::machine(machine).key("receipt"),
            Self::ReceiptWithoutPersistence {
                machine, target, ..
            } => binding(machine, target).key("receipt"),
            Self::InvalidStoreBinding {
                machine,
                target,
                key,
                ..
            }
            | Self::InvalidHttpApiBinding {
                machine,
                target,
                key,
                ..
            } => match *key {
                Some(key) => binding(machine, target).key(key),
                None => binding(machine, target),
            },
            Self::DeadlineOnOneWayBinding {
                machine, target, ..
            } => binding(machine, target).key("deadline_ms"),
            Self::SessionKeyNotInRequest { machine, .. } => {
                P::machine(machine).key("sessions").key("key_from")
            }
            // A value missing from `config:` stands on the deepest key written
            // above it: the value's own key, `config:`, or the machine.
            Self::ConfigMissing { machine, value, .. } => {
                P::machine(machine).key("config").key(value)
            }
            Self::ConfigUnknown { machine, key, .. } => P::machine(machine).key("config").key(key),
            // The value the pointer's first token names, under `config:`; the
            // key itself for a refusal of the configuration whole.
            Self::ConfigInvalid {
                machine,
                place,
                pointer,
                ..
            } => {
                let at = P::machine(machine).key(place.key());
                match crate::mesh::deploy_config::first_token(pointer) {
                    Some(value) if *place == ConfigSource::Inline => at.key(&value),
                    _ => at,
                }
            }
            // The name of a place there is none of; the storage itself where the place
            // is one and cannot be kept in it.
            Self::StorageInvalid {
                machine,
                section,
                place,
                fault,
            } => {
                let at = P::machine(machine).key(section.key()).key(place);
                match fault {
                    StorageFault::NoPlace { .. } => at,
                    StorageFault::GrownOnMcu => at.key("storage"),
                }
            }
            Self::InvalidRetryPolicy {
                machine, target, ..
            } => binding(machine, target).key("retry"),
            Self::InvalidAuthPolicy {
                machine, target, ..
            } => binding(machine, target).key("auth"),
            Self::DiscoveryNotSupported { .. } => P::root("discovery"),
            Self::PoolNotSupportedByTransport {
                machine,
                binding: b,
                ..
            }
            | Self::PoolMissingMemberList {
                machine,
                binding: b,
                ..
            }
            | Self::PoolInvalidPlaceholder {
                machine,
                binding: b,
                ..
            } => binding(machine, b),
            Self::CrossTargetReplyNotSupported {
                machine,
                binding: b,
                ..
            }
            | Self::InvalidReplyFrom {
                machine,
                binding: b,
                ..
            } => binding(machine, b).key("reply_from"),
            Self::UnknownBindingField {
                location, field, ..
            } => P::Dotted(format!("{location}.{field}")),
            Self::PoolEmptyMemberList {
                machine,
                binding: b,
                declared_field,
            }
            | Self::PoolBindingFieldNotSupported {
                machine,
                binding: b,
                declared_field,
                ..
            } => binding(machine, b).key(declared_field),
            Self::PoolDispatchWithoutMember {
                machine,
                binding: b,
                feature,
                ..
            } => binding(machine, b).key(feature),
            Self::ServerPoolNotSupported { machine, .. } => {
                P::machine(machine).key("server").key("instances")
            }
            Self::StagePoolNotDeclared {
                machine,
                binding: b,
                ..
            }
            | Self::StagePoolWrongKind {
                machine,
                binding: b,
                ..
            }
            | Self::StagePoolTransportMismatch {
                machine,
                binding: b,
                ..
            } => binding(machine, b).key("stage_pool"),
            Self::PartitionDuplicateName { name } => P::partition(name),
            Self::PartitionMultiDevice { partition, .. } => P::partition(partition).key("machines"),
            Self::PartitionUnitDuplicate { partitions, .. } => P::partition(&last(partitions)),
            Self::PartitionMachineNotListed { partition, .. } => {
                P::partition(partition).key("contains")
            }
            Self::PartitionEmpty { partition } | Self::PartitionNameNotIdentifier { partition } => {
                P::partition(partition)
            }
            Self::PartitionUncoveredUnit { .. }
            | Self::PartitionPartialCoverageRequiresDefault { .. } => P::root("partitions"),
            Self::PartitionPoolMachine { machine, partition } => {
                P::partition(partition).key("machines").value(machine)
            }
            Self::PartitionTransportBindingUnsupported { partition, .. }
            | Self::PartitionWire21CustomTcpUnimplemented { partition, .. } => {
                P::partition(partition).key("transport_binding")
            }
            Self::ScxmlInvokeCrossDeviceTransport(payload) => P::machine(&payload.peer),
            Self::SomeipScxmlInvokeServiceIdPinOutOfRange { machine, .. } => {
                P::machine(machine).key("someip_service_id")
            }
            Self::SomeipScxmlInvokeServiceIdPinCollision { machines, .. } => {
                P::machine(&last(machines)).key("someip_service_id")
            }
            Self::SomeipLivenessServiceIdPinOutOfRange { partition_key, .. } => {
                P::partition(partition_key).key("someip_liveness_service_id")
            }
            Self::SomeipLivenessServiceIdPinCollision { partition_keys, .. } => {
                P::partition(&last(partition_keys)).key("someip_liveness_service_id")
            }
            Self::SomeipMachineLivenessServiceIdPinOutOfRange { machine, .. } => {
                P::machine(machine).key("someip_machine_liveness_service_id")
            }
            Self::SomeipMachineLivenessServiceIdPinCollision { machines, .. } => {
                P::machine(&last(machines)).key("someip_machine_liveness_service_id")
            }
            Self::PartitionBarrierTimeoutInvalid { partition, .. }
            | Self::PartitionBarrierTimeoutWithoutRoot { partition, .. } => {
                P::partition(partition).key("barrier_timeout_ms")
            }
            Self::PartitionParallelRootUndesignated {
                hosting_partitions, ..
            } => P::partition(&last(hosting_partitions)).key("hosts_parallel_roots"),
            Self::PartitionParallelRootAmbiguous {
                claiming_partitions,
                ..
            } => P::partition(&last(claiming_partitions)).key("hosts_parallel_roots"),
            Self::PartitionParallelRootNotInMachines { partition, .. }
            | Self::PartitionParallelRootNonHost { partition, .. } => {
                P::partition(partition).key("hosts_parallel_roots")
            }
            Self::DistributabilityR1SharedWrite { .. }
            | Self::DistributabilityR2CrossRegionTransition { .. } => P::root("distributability"),
            Self::PlatformClassOsMismatch { machine, .. } => {
                P::machine(machine).key("platform").key("os")
            }
            Self::SchedulerCooperativeMissingStackBudget { machine } => P::machine(machine)
                .key("scheduler")
                .key("worker_stack_budget"),
            Self::SchedulerCooperativeMissingSlotBudget { machine } => P::machine(machine)
                .key("scheduler")
                .key("worker_slot_budget_us"),
            Self::SchedulerCooperativeMissingKeepaliveJitterBudget { machine } => {
                P::machine(machine)
                    .key("scheduler")
                    .key("keepalive_jitter_budget_us")
            }
            Self::SchedulerSessionRuntimeNotApplicable { machine, .. } => session_runtime(machine),
            Self::SchedulerWorkerThreadsInvalid { machine, .. } => {
                session_runtime(machine).key("worker_threads")
            }
            Self::SchedulerRxBusyPollInvalid { machine, .. } => {
                session_runtime(machine).key("rx_busy_poll_us")
            }
            Self::QueryableKeyInvalid { machine, name, .. } => queryable(machine, name).key("key"),
            Self::QueryableKeyDuplicate {
                machine, second, ..
            } => queryable(machine, second).key("key"),
            Self::QueryableNameInvalid { machine, name, .. } => {
                queryable(machine, name).key("name")
            }
            Self::QueryableReplyInvalid { machine, name, .. } => {
                queryable(machine, name).key("reply")
            }
            Self::QueryableDocumentInvalid { machine, name, .. } => {
                queryable(machine, name).key("reply").key("document")
            }
            Self::SchedulerIncompatibleWithWorkerCount { machine, .. } => {
                P::machine(machine).key("scheduler")
            }
            Self::TimerSlotOverflow { machine, .. } => P::machine(machine)
                .key("scheduler")
                .key("timer_wheel_depth"),
            Self::LinkDriverUnknown {
                machine, link_name, ..
            } => P::link(machine, link_name).key("driver"),
            Self::LinkDriverClassMismatch(payload) => {
                P::link(&payload.machine, &payload.link_name).key("driver")
            }
            Self::LinkMtuMissingOnFragmentingLink { machine, link_name }
            | Self::LinkMtuBelowDriverFloor {
                machine, link_name, ..
            } => P::link(machine, link_name).key("mtu_bytes"),
            Self::LinkExpectedP99ExceedsMtu {
                machine, link_name, ..
            } => P::link(machine, link_name).key("expected_p99_bytes"),
            Self::LinkBurstAbsorptionInsufficient {
                machine, link_name, ..
            }
            | Self::LinkBurstPpsMissingOnIsrDispatch { machine, link_name } => {
                P::link(machine, link_name).key("burst_pps")
            }
            Self::LinkRxDispatchWorkerTickOnHighBurst {
                machine, link_name, ..
            } => P::link(machine, link_name).key("rx_dispatch"),
            Self::LinkNotDeclaredInForge {
                machine, link_name, ..
            } => P::link(machine, link_name),
            Self::LinkEndpointNotExactlyOne {
                machine,
                link_name,
                written,
            } => match written {
                LinkEndpointsWritten::Neither => P::link(machine, link_name),
                LinkEndpointsWritten::Both => P::link(machine, link_name).key("listeners"),
            },
            Self::LinkListenerNotBound {
                machine, link_name, ..
            } => P::link(machine, link_name).key("listeners"),
            Self::LinkListenerNotDeclared {
                machine,
                link_name,
                listener,
                ..
            } => P::link(machine, link_name).key("listeners").key(listener),
            Self::StageCopyPolicyUnknown { machine, .. } => P::machine(machine)
                .key("pool_defaults")
                .key("stage_copy_policy"),
            Self::SessionArmingQuotaMissing { machine, link_name }
            | Self::SessionArmingQuotaVsPeerTableInvariantViolated {
                machine, link_name, ..
            } => P::link(machine, link_name).key("session_arming_quota"),
            Self::AcceptRateConfigMissing {
                machine, link_name, ..
            } => P::link(machine, link_name).key("accept_rate_per_sec"),
            Self::SessionArmingFieldsOnNonArmingLink {
                machine, link_name, ..
            } => P::link(machine, link_name)
                .key("domain_attrs")
                .key("trust_class"),
            Self::StatelessAcceptRequiredOnUntrustedSource { machine, link_name } => {
                P::link(machine, link_name).key("stateless_accept")
            }
            Self::StatelessAcceptKeyRotationShorterThanLifetime {
                machine, link_name, ..
            } => P::link(machine, link_name)
                .key("stateless_accept")
                .key("key_rotation_s"),
            Self::StatelessAcceptExternNotWhitelisted {
                machine,
                link_name,
                role,
                ..
            } => P::link(machine, link_name)
                .key("stateless_accept")
                .key(&format!("{role}_extern")),
            Self::LinkConcurrentCountExceedsSchedulerSlots { machine, .. } => {
                P::machine(machine).key("links")
            }
            Self::LinkPerLinkBudgetExceedsTickPeriod { machine, .. } => P::machine(machine)
                .key("scheduler")
                .key("per_link_budget_us"),
            Self::EventSchemaMismatch { sender_machine, .. } => P::machine(sender_machine),
        })
    }

    /// Where in `text`, the deployment this refusal is of, the refusal stands:
    /// the key its [`Self::key_path`] names, or where its `actual` is written
    /// on that key or a parent of it. A refusal of the YAML itself stands where
    /// serde read it, which it carries. `None` for any other refusal of no
    /// key, and for a text the marked reading cannot read.
    pub fn mark_in(&self, text: &str) -> Option<Mark> {
        if let Self::Yaml { at, .. } = self {
            return *at;
        }
        let path = self.key_path()?;
        let marks = DeployMarks::read(text)?;
        marks.locate(&path, deploy_fields(self).actual.as_deref())
    }
}

// ── Stage 1b: External infrastructure config ─────────────────

/// Errors from vsomeip.json / zenoh.json5 parsing and 3-way name resolution.
///
/// External config files are owned by the platform team (OEM tooling,
/// ARXML/Franca pipelines). sce-build reads them to resolve deploy.yaml
/// name references into numeric transport IDs; diagnostics therefore carry
/// the file path so operators can correlate with their OEM source.
#[derive(Debug, thiserror::Error)]
pub enum ExternalConfigError {
    /// Cannot read the external config file from disk.
    #[error("cannot read external config '{path}': {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },

    /// External config file is malformed (JSON / JSON5 syntax or schema).
    #[error("external config '{path}' parse error: {reason}")]
    Parse { path: String, reason: String },

    /// deploy.yaml references one or more entities that do not exist in
    /// the referenced external config. All unresolved references for a
    /// single (machine, config) pair are batched into one error so operators
    /// see the full picture instead of fixing them one at a time.
    ///
    /// Format mirrors SCE_MESH.md §mesh-13 example — one line per missing entity
    /// with the deploy.yaml kind (`service`/`method`/`event_group`) and the
    /// unmet assertion.
    #[error("deploy.yaml for machine '{machine}' references SOME/IP entities that do not exist in\n\
             {config_path}:\n{}",
             .missing.iter().map(|m| format!("  - {m}"))
                 .collect::<Vec<_>>().join("\n"))]
    UnresolvedNames {
        machine: String,
        config_path: String,
        missing: Vec<UnresolvedName>,
    },

    /// A binding uses the `event_group:` sugar but the referenced event group
    /// in vsomeip.json contains more than one event. The current template
    /// models one event per binding; resolving a multi-event group would
    /// silently pick a single id. Rejected at the Rust level.
    #[error(
        "machine '{machine}': binding '{target}' references event_group '{event_group}' \
             in '{config_path}', which contains {count} events. \
             Per-event fanout is not yet supported; declare a single-event group \
             or add a per-event binding."
    )]
    AmbiguousEventGroup {
        machine: String,
        target: String,
        config_path: String,
        event_group: String,
        count: usize,
    },

    /// A binding uses the `event_group:` sugar but the referenced event group
    /// in vsomeip.json contains no events. Building on that would emit an
    /// event_id of 0 and route nothing.
    #[error(
        "machine '{machine}': binding '{target}' references event_group '{event_group}' \
             in '{config_path}', which has no events declared. Add the event id in vsomeip.json."
    )]
    EmptyEventGroup {
        machine: String,
        target: String,
        config_path: String,
        event_group: String,
    },

    /// A SOME/IP binding declared a name-based reference (e.g. `service: motor`)
    /// but the owning device did not declare `transports.someip.config:`.
    /// Without the config file path there is no way to resolve the name.
    #[error(
        "machine '{machine}': binding '{target}' uses name-based SOME/IP references \
             but device '{device}' does not declare 'transports.someip.config:'. \
             Add the vsomeip.json path to the device's transports block."
    )]
    NamedReferenceWithoutConfig {
        machine: String,
        device: String,
        target: String,
    },

    /// A binding declares a reserved SOME/IP numeric-ID key (`service_id`,
    /// `method_id`, `event_group_id`, `event_id`, `getter_id`, `setter_id`,
    /// `instance_id`). These key names are reserved: SOME/IP numeric IDs
    /// come from the external vsomeip.json, not from deploy.yaml. The keys
    /// are rejected on every transport — they never had a meaning on
    /// non-SOME/IP transports, and on SOME/IP they are replaced by
    /// name-based references (`service:`, `events.*.method:`, …) that
    /// resolve against `transports.someip.config:`. See SCE_MESH.md §mesh-14.
    #[error(
        "machine '{machine}': binding '{target}' (transport: {transport}) uses \
             reserved SOME/IP numeric-ID key(s) {fields:?}. deploy.yaml does not declare \
             numeric IDs directly — for SOME/IP bindings reference names against \
             `transports.someip.config:` (vsomeip.json); on other transports remove these keys."
    )]
    ReservedSomeipIdKeys {
        machine: String,
        target: String,
        transport: String,
        fields: Vec<&'static str>,
    },

    /// A binding whose `transport:` is not `someip` carries SOME/IP-only
    /// name-based fields (`service`, `method`, `event_group`, `getter`,
    /// `setter`). Catches misconfigured deploy.yaml at build time instead
    /// of silently ignoring the fields.
    #[error(
        "machine '{machine}': binding '{target}' uses transport '{transport}' but \
             declares SOME/IP-only fields {fields:?}. Either change the transport to 'someip' \
             or remove the SOME/IP-specific fields."
    )]
    SomeipFieldOnNonSomeipTransport {
        machine: String,
        target: String,
        transport: String,
        fields: Vec<&'static str>,
    },

    /// A binding declared both flat per-binding fields (`method:`,
    /// `event_group:`, `getter:`, `setter:`) AND a per-event `events:` block.
    /// Rejected because the two are mutually exclusive and a reader would
    /// have to know a precedence rule that the spec does not define.
    #[error("machine '{machine}': binding '{target}' declares both flat fields ({flat_fields:?}) \
             and an 'events:' block. These are mutually exclusive — use 'events:' for per-event \
             mappings, or the flat fields for a single mapping shared by every event on this target.")]
    ConflictingEventSchema {
        machine: String,
        target: String,
        flat_fields: Vec<&'static str>,
    },

    /// A single per-event entry sets more than one field family (e.g. both
    /// `method:` and `event_group:`). Each SCXML event addresses exactly
    /// one SOME/IP resource kind — mixing families within one entry would
    /// silently pick a variant at codegen time. Rejected at resolution.
    #[error(
        "machine '{machine}': binding '{target}' event '{event}' sets multiple \
             field kinds ({fields:?}). Each per-event entry must declare exactly one \
             of method / event_group / getter / setter."
    )]
    ConflictingEventFieldKinds {
        machine: String,
        target: String,
        event: String,
        fields: Vec<String>,
    },

    /// A per-event entry declares no field at all (`events.foo: {}`).
    /// Every entry must set exactly one of `method`/`event_group`/
    /// `getter`/`setter` — an empty entry contributes no mapping and
    /// would silently drop the event at codegen time. Rejected at
    /// resolution so the diagnostic points at the SCXML event.
    #[error(
        "machine '{machine}': binding '{target}' event '{event}' declares no field. \
             Each per-event entry must set exactly one of method / event_group / getter / setter."
    )]
    EmptyEventEntry {
        machine: String,
        target: String,
        event: String,
    },
    // EventBindingUnused lives on TopologyError because detection requires
    // the SCXML send summary (an SCXML-stage input).
}

/// One unresolved name entry inside `ExternalConfigError::UnresolvedNames`.
#[derive(Debug, Clone)]
pub struct UnresolvedName {
    /// The deploy.yaml key kind: "service", "method", "event_group",
    /// "getter", "setter", or "application_name".
    pub kind: &'static str,
    /// The unresolved name as declared in deploy.yaml.
    pub name: String,
    /// Extra context for multi-level lookups (e.g. "in service \"motor\"").
    pub context: Option<String>,
}

impl std::fmt::Display for UnresolvedName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.context {
            Some(ctx) => write!(
                f,
                "{kind} \"{name}\" → no match {ctx}",
                kind = self.kind,
                name = self.name,
                ctx = ctx
            ),
            None => write!(
                f,
                "{kind} \"{name}\" → no match",
                kind = self.kind,
                name = self.name
            ),
        }
    }
}

// ── Stage 2: Topology resolution ─────────────────────────────

/// Why a peer cannot ask a machine's store for a blob (docs/adr/0153, D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoWayToTheStore {
    /// The peer is bound over this transport, which has no route to a store.
    Transport(String),
    /// The machine keeps its sessions in a store of its own and dials the peer as a
    /// server, which reads blobs of its own store alone.
    AnotherServer,
}

impl std::fmt::Display for NoWayToTheStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(transport) => write!(
                f,
                "a peer bound over `{transport}` has no way to ask that store for it: bind the \
                 peer over `https`, whose clients read a blob by its reference, or send the peer an \
                 event without one"
            ),
            Self::AnotherServer => write!(
                f,
                "the peer is a server this machine dials, which reads the blobs of its own store \
                 alone: send the peer an event without one"
            ),
        }
    }
}

/// Errors from `<send>` target collection and deploy.yaml binding matching.
#[derive(Debug, thiserror::Error)]
pub enum TopologyError {
    /// SCXML `<send>` targets that have no matching deploy.yaml binding.
    #[error("unresolved send targets for machine '{machine}': {targets}. \
             Each <send target=\"...\"> in SCXML must have a corresponding \
             binding in deploy.yaml",
             targets = .targets.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(", "))]
    UnresolvedTargets {
        machine: String,
        targets: Vec<super::target::TargetId>,
    },

    /// Machine name (from SCXML `<scxml name="...">`) not found in deploy.yaml.
    #[error("machine '{machine}' not found in deploy.yaml topology. \
             Available: {available}", available = if .available.is_empty() { "(none)".to_string() } else { .available.join(", ") })]
    MachineNotFound {
        machine: String,
        available: Vec<String>,
    },

    /// A `<send target="#X"/>` references a receiver machine not declared in
    /// deploy.yaml. Required so the event coverage analyzer can locate the
    /// receiver's SCXML source and read its `<transition event="...">` set.
    #[error(
        "machine '{sender}' sends to '{target}' but no machine '{receiver}' \
             is declared in deploy.yaml. Add the receiver under topology.*.machines \
             with its `source:` path."
    )]
    ReceiverNotDeclared {
        sender: String,
        target: super::target::TargetId,
        receiver: String,
    },

    /// The `source:` field uses an absolute path. Deploy descriptors must be
    /// portable across checkouts and build roots — absolute paths defeat that.
    #[error(
        "machine '{machine}' has absolute source path '{path}'. Use a path \
             relative to the deploy.yaml file instead."
    )]
    AbsoluteSourcePath { machine: String, path: String },

    /// Cannot read a receiver's SCXML source file during event coverage validation.
    #[error(
        "cannot read receiver SCXML '{path}' (for machine '{machine}'): {source}. \
             Check the `source:` field in deploy.yaml for this machine."
    )]
    ReceiverSourceRead {
        machine: String,
        path: String,
        source: std::io::Error,
    },

    /// Cannot parse a receiver's SCXML source file.
    #[error("cannot parse receiver SCXML '{path}' (for machine '{machine}'): {reason}")]
    ReceiverSourceParse {
        machine: String,
        path: String,
        reason: String,
    },

    /// Send events that have no matching `<transition event="...">` in the
    /// receiver machine. Detected at build time; otherwise these events
    /// would be silently dropped at runtime by the transport layer.
    #[error("event coverage violations in machine '{sender}':\n{}\nEach <send event=\"X\"> must have a matching <transition event=\"X\"> in the receiver. \
             Fix: add the missing transition in the receiver, or correct the event name in the sender.",
             .findings.iter().map(|f| format!("  - send target=\"{}\" event=\"{}\" has no matching transition in '{}'",
                 f.target, f.event, f.target.name()))
                 .collect::<Vec<_>>().join("\n"))]
    UncoveredEvents {
        sender: String,
        findings: Vec<super::topology::EventCoverageWarning>,
    },

    /// SCXML `<send>` uses a communication pattern that the bound transport
    /// does not support (SCE_MESH.md Section 8.2). Build error, not warning:
    /// the generated code would fail at runtime.
    #[error("pattern capability violations in machine '{sender}':\n{}\nEach communication pattern must be supported by the bound transport. \
             Fix: change the transport in deploy.yaml, or use a different event pattern.",
             .violations.iter().map(|v| format!("  - {v}"))
                 .collect::<Vec<_>>().join("\n"))]
    PatternCapabilityViolation {
        sender: String,
        violations: Vec<super::pattern::PatternViolation>,
    },

    /// A deploy.yaml binding is missing a field required by its transport.
    /// Detected at the Rust level (topology stage) so users get a clear
    /// deploy.yaml diagnostic instead of a deferred C++ `#error`.
    #[error(
        "machine '{machine}': binding for '{target}' (transport: {transport}) \
             is missing required field '{field}'. \
             Add '{field}:' to the binding in deploy.yaml."
    )]
    MissingBindingField {
        machine: String,
        target: super::target::TargetId,
        transport: String,
        field: String,
    },

    /// A binding field has an invalid value (wrong type, out of range,
    /// violates a constraint like power-of-two). Reported from the Rust
    /// validation stage so the diagnostic points at deploy.yaml, not at
    /// a deferred C++ static_assert.
    #[error(
        "machine '{machine}': binding '{target}' (transport: {transport}) \
             has invalid '{field}': {reason}"
    )]
    InvalidBindingField {
        machine: String,
        target: super::target::TargetId,
        transport: String,
        field: String,
        reason: String,
    },

    /// A binding on a transport whose server keeps a mailbox per client name
    /// names no `authenticator` (ADR 0107, D2). A mailbox is read only by the
    /// name that owns it, so a binding that lets any caller claim a name
    /// would hand one client another's envelopes. Its own code rather than
    /// [`Self::MissingBindingField`]: what is missing is the rule that keeps
    /// clients apart, not a setting with a default.
    #[error(
        "machine '{machine}': binding '{target}' (transport: {transport}) names no \
             authenticator, so any caller could claim a name and read its mailbox. \
             Add 'authenticator:' with one of bearer, install, mtls to the binding in \
             deploy.yaml."
    )]
    BindingWithoutAuthenticator {
        machine: String,
        target: super::target::TargetId,
        transport: String,
    },

    /// A request that waits for its reply (`<invoke type="sce:mesh-rpc">`) is reached over a
    /// binding that carries one-way sends (docs/adr/0182, D5): `binding` says which setting makes
    /// it one, and why no request is held there. `invoke` is the request's id and `state` the
    /// state that holds it.
    #[error(
        "machine '{machine}': the request `<invoke type=\"sce:mesh-rpc\">` '{invoke}' of state \
         '{state}' is reached over binding '{target}' ({binding}), which carries one-way sends: \
         {}. {}, or bind '{target}' {}.",
        .binding.why(), .binding.by_sends(), .binding.by_request()
    )]
    RequestOverOneWayBinding {
        machine: String,
        target: super::target::TargetId,
        binding: OneWayBinding,
        state: String,
        invoke: String,
    },

    /// A binding's `events:` table declares an entry for an SCXML event
    /// that the sender never `<send>`s to this target. Detecting this
    /// here (instead of at runtime where the event would silently route
    /// to no method_id) catches deploy.yaml typos at build time.
    #[error(
        "machine '{machine}': binding '{target}' declares events.{event} in deploy.yaml, \
             but the SCXML model never sends '{event}' to this target. Remove the unused \
             entry, or correct the event name."
    )]
    EventBindingUnused {
        machine: String,
        target: super::target::TargetId,
        event: String,
    },

    /// A binding declares `ordering: required` on a transport whose
    /// broadcast semantics leave no per-(sender, receiver) sequence
    /// domain — the runtime `OrderingBuffer` cannot operate because a
    /// sender-stamped `sequence_no` is indistinguishable at each
    /// receiver on the bus (SCE_MESH.md §mesh-10.6.2). CAN is the only
    /// in-tree transport in this category today.
    #[error(
        "machine '{machine}': binding for '{target}' (transport: {transport}) declares \
             `ordering: required`, but '{transport}' is a broadcast bus whose semantics do not \
             support per-(sender, receiver) sequence reconstruction (SCE Mesh §10.6.2). \
             Either change the transport to a point-to-point one (e.g. local, shm, custom_tcp, \
             someip, zenoh_keyexpr) or remove the `ordering: required` declaration from this binding."
    )]
    OrderingCannotBeGuaranteed {
        machine: String,
        target: super::target::TargetId,
        transport: String,
    },

    /// A binding declares a runtime pool (Zenoh `{name}` placeholders or
    /// SOME/IP `instance_from:`) but at least one `<invoke
    /// type="sce:mesh-rpc">` site targeting this binding does not
    /// supply the corresponding `<param>` name. Without a value at the
    /// invoke site there is nothing to substitute into the transport
    /// address, and the runtime would raise `error.invoke.<id>` with
    /// `RpcStatus::Unavailable` on every dispatch — a silently-broken
    /// deployment. Detecting at build time pinpoints the offending
    /// invoke site (state + invoke id) in a single diagnostic instead
    /// of dozens of runtime misfires.
    #[error(
        "machine '{machine}': binding '{target}' declares a runtime pool that needs \
             <param> values {missing:?} at every using <invoke>, but invoke '{invoke_id}' \
             in state '{state}' does not supply {missing:?}. Add the missing <param>(s) \
             to that invoke, or drop the placeholder / `instance_from:` from the binding."
    )]
    PoolParamNameMissing {
        machine: String,
        target: super::target::TargetId,
        state: String,
        invoke_id: String,
        missing: Vec<String>,
    },

    /// A document names an open machine (`instances: open`, docs/adr/0113,
    /// D1) by a literal address, `<send target="#m">` or `<invoke
    /// type="sce:mesh-rpc" src="#m">`: the name is every instance's, so the
    /// literal names none of them (D2). An instance is addressed by the origin
    /// its event carried.
    #[error(
        "state '{state}' of machine '{machine}': `{written}` names machine '{open}', which runs \
         as an open set of instances (`instances: open`), so the literal names none of them. \
         Address an instance by the origin its event carried: `<send \
         targetexpr=\"_event.origin\">`, or a data item that kept that origin \
         (docs/adr/0113, D2)",
        open = .target.name()
    )]
    OpenMachineNamedLiterally {
        machine: String,
        state: String,
        target: super::target::TargetId,
        /// The element as the author wrote its address.
        written: String,
    },

    /// A document names one instance of an open machine whose instances act for
    /// persons (`members.person`) by a literal address, and either not for whom
    /// or for a person whose tag no document can know, a deployment's store
    /// making it of a secret of its own; or for nobody, where every instance
    /// joins with a proof (docs/adr/0116, the amendment of 2026-12-28). An
    /// instance is addressed by the origin its event carried, which says it.
    #[error(
        "state '{state}' of machine '{machine}': `{written}` names an instance of machine \
         '{open}', whose instances act for persons (`members.person`), and {}. Address an \
         instance by the origin its event carried: `<send targetexpr=\"_event.origin\">`, or a \
         data item that kept that origin{} (docs/adr/0116, the amendment of 2026-12-28)",
        whom_a_literal_misses(.address),
        nobody_in_place_of(.address, *.required),
        open = machine_of_an_instance(.address),
    )]
    InstanceNamedLiterally {
        machine: String,
        state: String,
        /// The address, `mesh://<machine>/<instance>` and what follows it.
        address: String,
        /// The element as the author wrote its address.
        written: String,
        /// Every instance joins with a proof of a person
        /// (`members.person.proof: required`).
        required: bool,
    },

    /// A `<send>` carries a reference to a blob to a peer that cannot ask for it: a
    /// blob is in one store, and only a client of an `https` binding and a machine of
    /// the same store have a way to that one (docs/adr/0153, D3).
    #[error(
        "state '{state}' of machine '{machine}': `<send target=\"{target}\">` carries in `{field}` a reference to a \
         blob, which stays in the store of this machine, and {peer} (docs/adr/0153, D3)",
    )]
    ReferenceOutOfReach {
        machine: String,
        state: String,
        /// The peer, as the `target` names it.
        target: String,
        /// The field of the event the reference crosses in.
        field: String,
        /// Why the peer cannot ask this machine's store.
        peer: NoWayToTheStore,
    },

    /// A statement of a document puts a text made of the address of whoever sent
    /// the event into a place that is too short for one of an instance that acts
    /// for a person (docs/adr/0116, the amendment of 2026-12-28): how long the
    /// address is depends on the id a device chose, so the statement fails for
    /// some of them and for no other.
    #[error(
        "state '{}' of machine '{machine}': {} puts `{}` into a place of at most {} bytes, and \
         with the address of an instance of machine '{open}' that acts for a person that is up to \
         {}: an instance chooses its own id, so the statement would fail for some of them. Give \
         the place a bound of at least {} (docs/adr/0116, the amendment of 2026-12-28)",
        .store.state, .store.statement, .store.written, .store.holds, .store.needs, .store.needs,
    )]
    OriginPastBound {
        machine: String,
        /// The open machine whose instances' addresses are the longest.
        open: String,
        store: Box<crate::forge::static_datamodel::OriginStore>,
    },

    /// A deploy.yaml `machines.<name>.subscriptions:` entry names a
    /// `source:` that has no matching binding in the machine's
    /// `bindings:` map. Without the binding, transport synthesis has
    /// no key expression / service identity to subscribe on, so the
    /// machine-lifetime subscribe would silently never reach the wire.
    /// Detected at topology time so the diagnostic points at the
    /// deploy.yaml entry rather than surfacing as a runtime no-op.
    ///
    /// SCE_MESH.md §mesh-13 machine-lifetime path: the `source:` attribute
    /// is the same target identifier the machine's `bindings:` map is
    /// keyed on — the two must agree for the subscribe to resolve.
    #[error("machine '{machine}': subscription source '{source_target}' has no matching binding. \
             Available: {available}. Add the source to machines.{machine}.bindings:, \
             or drop the subscription from machines.{machine}.subscriptions:.",
             available = if .available.is_empty() {
                 "(none)".to_string()
             } else {
                 .available.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(", ")
             })]
    SubscriptionSourceUnbound {
        machine: String,
        source_target: String,
        available: Vec<super::target::TargetId>,
    },

    /// A deploy.yaml `machines.<name>.subscriptions:` entry names a
    /// `source:` whose binding transport does not support the
    /// machine-lifetime synthesis path. The init-time subscribe
    /// envelope synthesised from deploy.yaml alone would drop at the
    /// transport's send path, whose dispatch carries no subscribe arm.
    /// Detected at topology time so the diagnostic fires at the
    /// build rather than surfacing as a never-delivered subscription
    /// at runtime.
    ///
    /// SSoT: `super::transport::TransportDescriptor::
    /// supports_machine_lifetime_subscribe`.
    ///
    /// A transport that *does* support the path but whose binding is
    /// missing the per-event addressing metadata (a SOME/IP eventgroup
    /// declaration, say) is a different failure and reports as
    /// [`Self::MissingBindingField`] naming the event — the repair is a
    /// declaration, not a change of transport.
    #[error(
        "machine '{machine}': subscription on source '{source_target}' for event \
             '{event}' uses transport '{transport}', which does not support the \
             machine-lifetime subscription path in this build. Transports that do \
             realise it: {realised_transports}. Move the binding to one of those, or \
             drop the subscription from machines.{machine}.subscriptions:."
    )]
    MachineLifetimeSubscriptionUnsupported {
        machine: String,
        source_target: super::target::TargetId,
        event: String,
        transport: String,
        /// Rendered by
        /// [`super::transport::machine_lifetime_subscribe_alternatives`]
        /// at the raise site. Read out of the registry rather than
        /// restated in prose: the message used to say "e.g. 'zenoh_keyexpr'"
        /// while three transports realised the path, and a diagnostic
        /// that names the wrong set is worse than one that names none.
        ///
        /// Not part of `key_fragments` — it is a property of the build's
        /// registry, not of the rejected declaration, so two authors
        /// hitting this on the same binding must get the same
        /// diagnostic id.
        realised_transports: String,
    },
}

// ── Stage 3: Template rendering ──────────────────────────────

/// Errors from transport template selection and rendering.
#[derive(Debug, thiserror::Error)]
pub enum CodegenError {
    /// Mesh codegen is not yet implemented for this language.
    #[error("mesh codegen not yet supported for language '{0}'")]
    UnsupportedLanguage(String),

    /// The core generating this machine does not carry the transport: it
    /// is unknown, not yet implemented, or served by the other core
    /// (§mesh-10.4.2 `served_by`).
    #[error("transport '{transport}' has no {served} arm (target '{target}')")]
    UnsupportedTransport {
        transport: String,
        target: super::target::TargetId,
        /// The core that was asked — the diagnostic offers the transports
        /// it does carry.
        served: super::transport::ServiceKind,
    },

    /// Cannot read the mesh Jinja2 template file.
    #[error("cannot read mesh template '{path}': {source}")]
    TemplateRead {
        path: String,
        source: std::io::Error,
    },

    /// Jinja2 template rendering failure.
    #[error("mesh template render error: {0}")]
    TemplateRender(String),

    /// Two distinct SCXML event names on the same target map to the same
    /// C++ identifier suffix (e.g. `service.request.x` and
    /// `service-request-x` both collapse to `SERVICE_REQUEST_X`). Without
    /// this check the collision would only surface as a C++ redefinition
    /// error on the downstream compiler — an unhelpful diagnostic location.
    #[error(
        "target '{target}': SCXML events {events:?} both map to the same \
             C++ constant suffix '{suffix}'. Rename one of the events (or use \
             a per-event explicit mapping) so generated constants are unique."
    )]
    EventNameCollision {
        target: super::target::TargetId,
        suffix: String,
        events: Vec<String>,
    },

    /// A machine combines a multi-instance SOME/IP server pool
    /// (`server.instances: [N > 1]`) with an outbound RPC client
    /// path whose correlation state lives in a router-scoped table
    /// (SCE Mesh §mesh-9.5 + §mesh-10.9 + §mesh-14.4). Two kinds of RPC client are
    /// covered:
    ///
    /// * [`RpcClientKind::MeshRpc`] — any `<invoke type="sce:mesh-rpc">`
    ///   site on the machine. `invoke_correlation_` and
    ///   `active_invokes_` are router-scoped; hosting multiple
    ///   SCXML sessions would alias their invoke_id tables.
    /// * [`RpcClientKind::SomeipRpcRequest`] — any SOME/IP target
    ///   with an outbound `<send>` RpcRequest pattern. `pending_rpcs_`
    ///   is the router-scoped correlation table that maps
    ///   `correlation_id → reply-event-name`, and the generated
    ///   client-side receive handler dispatches replies to
    ///   `sessions_[0]` because there is no per-session identity
    ///   threaded through the correlation key.
    ///
    /// Two equally-valid repairs (drop the RPC client site or
    /// reduce `server.instances:` to a single entry) — the
    /// diagnostic keeps both arms so the author picks. Split
    /// across deployments is fine: the rejection is per-router,
    /// not per-deployment.
    #[error(
        "machine '{machine}': SOME/IP server pool (`server.instances: [...]` with more than \
             one entry) cannot be combined with {kind} in the same router. Router-scoped \
             correlation tables (`invoke_correlation_` / `active_invokes_` / `pending_rpcs_`) \
             cannot safely alias across hosted sessions. Either remove the RPC client site(s) \
             from this machine or reduce `server.instances:` to a single instance. See \
             SCE_MESH.md §14.4."
    )]
    PoolWithRpcClientUnsupported {
        machine: String,
        kind: RpcClientKind,
    },

    /// SCE_MESH.md §mesh-19: a host Mesh core carries a machine's sends to
    /// its bound peers and their deliveries, and nothing else. A
    /// deployment that also asks it for a feature only the generated C++
    /// router has is refused rather than emitted without it — the peer
    /// table would build, and the feature would simply never happen. So is a
    /// host-served transport the backend's own core has no adapter for.
    #[error("machine '{machine}' declares {feature}, {}", .feature.refusal())]
    HostCoreUnsupported {
        machine: String,
        feature: HostCoreGap,
    },

    /// The converse of [`Self::HostCoreUnsupported`]: a deployment feature a
    /// host core carries and the generated C++ `TransportRouter` does not.
    /// The router would build without it, and the feature would never
    /// happen.
    #[error("machine '{machine}' declares {feature}, {}", .feature.refusal())]
    CppRouterUnsupported {
        machine: String,
        feature: CppRouterGap,
    },

    /// A machine the deployment serves as a keyed pool of sessions
    /// (`sessions:`, SCE_MESH.md §mesh-14.4) generated for a backend that
    /// serves no form of one: the generated C++ router, whose pool is the
    /// `server:` block's declared instances, and the host cores that do not
    /// carry the pool yet. Refused rather than emitted as one session, which
    /// would build and serve every key from one state. The C11 runtime and the
    /// Rust one generated `--no-std` serve the pool in storage the host lends,
    /// and refuse what that form cannot serve under
    /// [`Self::BoundedKeyedPoolUnsupported`] (docs/adr/0113, D7 as amended on
    /// 2026-12-05).
    #[error(
        "machine '{machine}' declares `sessions:`, a keyed pool of sessions, which the \
         {backend} Mesh core does not serve (SCE_MESH.md §mesh-14.4). Generate this machine \
         with `--lang rust`, whose host core serves it, with `--lang c11` or `--lang rust \
         --no-std`, which keep it in storage the host lends, or remove `sessions:` from \
         deploy.yaml."
    )]
    KeyedPoolUnsupported { machine: String, backend: String },

    /// A machine the deployment serves as a keyed pool of sessions, generated
    /// for a backend that keeps the pool in storage its host lends (the C11
    /// runtime, and the Rust one generated `--no-std`; docs/adr/0113, D7 as
    /// amended on 2026-12-05), with a part of its deployment that form does
    /// not serve: it has no data wire, no session store and no Mesh core.
    /// Refused by what the author wrote rather than emitted as a pool that
    /// leaves it out.
    #[error(
        "machine '{machine}' is served as a keyed pool (`sessions:`) with {part}, which the \
         {backend} pool kept in storage its host lends does not serve (SCE_MESH.md \
         §mesh-14.4; docs/adr/0113, D7). Generate this machine with `--lang rust` and \
         without `--no-std`, whose host core serves it, or {}.",
        .part.repair()
    )]
    BoundedKeyedPoolUnsupported {
        machine: String,
        backend: String,
        part: BoundedPoolGap,
    },

    /// A machine the deployment checkpoints, or one with a binding under `receipt: durable`
    /// (SCE_MESH.md section 10.11; docs/adr/0109, D10), generated for a backend whose Mesh core
    /// keeps neither: every backend but Rust's host core, which carries the checkpoint, the
    /// outbox and the durable receipt. Refused by name (docs/adr/0109, D0) rather than emitted
    /// as a machine that loses what the deployment promised to keep.
    #[error(
        "machine '{machine}' declares `persistence: checkpoint` or a binding with `receipt: \
         durable`, which the {backend} Mesh core does not keep (SCE_MESH.md section 10.11). \
         Generate this machine with `--lang rust`, whose host core keeps them, or remove them \
         from deploy.yaml."
    )]
    DurableReceiptUnsupported { machine: String, backend: String },

    /// A machine of a deployment that declares an open machine (`instances: open`,
    /// docs/adr/0113, D1) generated for a backend whose Mesh core tells no instance of one
    /// machine from another: every backend but Rust's host core (D7). Refused by name rather
    /// than emitted as a machine that reads every instance as one sender.
    #[error(
        "machine '{machine}' declares `instances: open`, an open set of instances, which the \
         {backend} Mesh core does not serve (docs/adr/0113, D7). Generate this deployment's \
         machines with `--lang rust`, whose host core serves it, or remove `instances:` from \
         deploy.yaml."
    )]
    OpenInstancesUnsupported { machine: String, backend: String },

    /// An open machine whose server takes an instance only with a proof of a person
    /// (`members.person.proof: required`), generated for a backend that runs as an instance and whose
    /// client core brings no such proof (docs/adr/0117, point 11 of the amendment of 2026-12-27).
    /// Refused by name rather than emitted as a client every join of which is refused.
    #[error(
        "machine '{machine}' is an open machine whose server takes an instance only with a proof \
         of a person (`members.person.proof: required`), and the {backend} Mesh core brings none \
         (docs/adr/0117, the amendment of 2026-12-27). Generate this machine with `--lang rust`."
    )]
    PersonProofUnsupported { machine: String, backend: String },

    /// A machine the deployment checkpoints (`persistence: checkpoint`, SCE_MESH.md section
    /// 10.11) whose document has no saved state for a checkpoint to hold: one not under the
    /// statically typed data model, or one that starts a child whose state a saved tree cannot
    /// hold (docs/adr/0045, "Which documents save").
    #[error(
        "machine '{machine}' declares `persistence: checkpoint`, and its document has no saved \
         state for a checkpoint to hold (SCE_MESH.md section 10.11): a document saves under \
         `datamodel=\"sce-static\"` when every child it can start saves too. Make the document \
         one that saves, or remove `persistence:` from deploy.yaml."
    )]
    PersistenceWithoutSavedState { machine: String },

    /// A machine whose document and deployment disagree about its event journal
    /// (docs/adr/0114, D1 and D4): the document says facts
    /// (`<send type="sce:journal">`) and the deployment keeps no journal of the
    /// machine, the deployment keeps one and the document says none, or a value
    /// held to the journal's facts is written on an event that is no entry the
    /// machine says or follows. Judged with the documents the deployment names.
    ///
    /// `at` is the transition whose statement writes a held value on another
    /// event, in the machine's document, where the refusal is placed
    /// ([`MeshError::document_location`]); `None` for a disagreement of the
    /// document as a whole with its deployment.
    #[error("machine '{machine}': its event journal cannot be kept as written — {reason} (docs/adr/0114, D1).")]
    JournalMismatch {
        machine: String,
        reason: String,
        at: Option<crate::forge::error::SourceLocation>,
    },

    /// A read of the event journal (`sce-host-journal-read`, docs/adr/0114, D5)
    /// the deployment does not let the machine make: of a machine that is
    /// neither this one, keeping a journal, nor one it follows, of an observed
    /// stream it does not follow, or with a union that holds no case of a
    /// schema the stream's facts are of. A document reads only its own journal
    /// and those it follows (Open question 1). `journal` is the stream the
    /// read names, `at` where its `sce:journal` or `sce:stream` is written,
    /// where the refusal is placed ([`MeshError::document_location`]).
    #[error(
        "machine '{machine}': its read of the journal '{journal}' is refused — {reason} \
         (docs/adr/0114, D5)."
    )]
    JournalReadRefused {
        machine: String,
        journal: String,
        reason: String,
        at: Option<crate::forge::error::SourceLocation>,
    },

    /// A machine whose document reads the person an instance acts for
    /// (`<scxml sce:principal>`, docs/adr/0116, D3), bound where no person is
    /// proved (D10): to no instance of an open machine, or on a binding of one
    /// under an authenticator other than `key` (the others prove no key a proof
    /// of a person is bound to, D2), without `sign:` on its side or `verify:` on
    /// the instances', or without durable receipt (an event is told the person
    /// of the incarnation it was taken in under, which only an instance's
    /// completion records judge, docs/adr/0113, D5). Judged with the documents
    /// the deployment names.
    #[error(
        "machine '{machine}' reads the person an instance acts for (`sce:principal`), and \
         {reason} (docs/adr/0116, D10)."
    )]
    PrincipalUnproved { machine: String, reason: String },

    /// A machine that publishes values to subscribers (`subscribable:`), or
    /// one whose instances may subscribe to them (docs/adr/0152, D1), generated
    /// for a backend whose Mesh core serves no subscription: every backend but
    /// Rust, whose host core alone keeps a value's changelog in its server and
    /// the cursors in its client core (D9). Refused by name, after every check
    /// of the deployment and of the document, rather than emitted as a machine
    /// whose subscriptions nothing answers.
    #[error(
        "machine '{machine}' {role}, which the {backend} Mesh core does not serve: only the Rust \
         host core carries a subscription's server and its client (docs/adr/0152, D9). Generate \
         the machine for Rust, or remove from deploy.yaml the `subscribable:` entries that \
         declare or admit it."
    )]
    SubscriptionsUnsupported {
        machine: String,
        backend: String,
        role: SubscriptionRole,
    },

    /// A value of a machine's `subscribable:` (docs/adr/0152, D1 and D9),
    /// valid as the deployment and the document write it, that the Rust host
    /// core, which serves subscriptions, does not serve: a variable that holds
    /// a view, a published variable of a type other than a record, or a record
    /// the record codec cannot write or read. Its server keeps a value in a
    /// session's changelog as one row, the deterministic CBOR of the record,
    /// and its client core reads the row by the record of the event the
    /// subscriber is given it by. Refused by name, on the machine that
    /// publishes the value and on one whose instances may subscribe to it,
    /// rather than emitted as a subscription nothing answers.
    #[error(
        "machine '{machine}': `subscribable:` entry '{value}' in deploy.yaml {reason}: the Rust \
         host core serves a published variable of a record's type, kept as one row \
         (docs/adr/0152, D9)."
    )]
    SubscribedValueUnserved {
        machine: String,
        value: String,
        reason: String,
    },

    /// A machine a server program serves (`servers:`, docs/adr/0238, D1) whose
    /// document asks its host for what no generated server gives: a function
    /// that is no body of a seam, a duty, an input, a person's proof, a value
    /// its opener gives, a script engine, a machine its document does not
    /// carry, or an operation the reference host has no adapter for. The
    /// server is refused rather than written with a part its author would
    /// have to fill in.
    #[error("server '{server}' cannot be generated: its machine '{machine}' {reason} (docs/adr/0238, D1).")]
    ServerUnsupported {
        server: String,
        machine: String,
        reason: String,
    },

    /// A value of a machine's `subscribable:` (docs/adr/0152, D1) that its
    /// document does not hold as the entry says: no variable of the document
    /// by the name, one that is neither published (`sce:direction="out"`) nor
    /// holds a view, one of no type, and an audience that does not match the
    /// value, `viewer` for a value the same for every subscriber, or a list of
    /// machines for a view with a viewer, whose value is one per viewer. Read
    /// where the machine is generated with its deployment.
    #[error("machine '{machine}': `subscribable:` entry '{value}' in deploy.yaml {reason} (docs/adr/0152, D1).")]
    SubscribableMismatch {
        machine: String,
        value: String,
        reason: String,
    },

    /// A value of a machine's `subscribable:` that names a variable holding
    /// a view with parameters (docs/adr/0194, D10): a subscription names one
    /// value and keeps its changelog (docs/adr/0152, D2), and such a view has
    /// a value per binding of its parameters, which a client chooses. Read
    /// where the machine is generated with its deployment.
    #[error("machine '{machine}': `subscribable:` entry '{value}' in deploy.yaml names a variable that holds the view '{view}', which has parameters: a subscription names one value and keeps its changelog, and the view has a value per binding of its parameters (docs/adr/0194, D10). Remove the entry, or hold a view without parameters in the variable.")]
    ParameterizedViewSubscribed {
        machine: String,
        value: String,
        view: String,
    },

    /// The cursors of the subscriptions an instance holds do not fit, at their
    /// largest, in the body of the one request that carries them
    /// (docs/adr/0152, D4 and D9): `max_subscriptions` `ValueSubscribe`
    /// records of a value of the machine, each at its largest, past the
    /// `max_body_bytes` of the binding the instance's requests arrive on, or
    /// a cursor whose key has no largest size. Only the records' bytes are
    /// counted. Read where the machine is generated with its deployment.
    #[error(
        "machine '{}': binding '{}' in deploy.yaml takes in one request body the \
         cursors of the subscriptions an instance of '{}' holds, and {} \
         (docs/adr/0152, D4 and D9).",
        .0.machine, .0.binding, .0.audience, .0.reason
    )]
    SubscribableCursorsExceedBody(Box<SubscribableCursorsExceedBodyPayload>),
}

/// Which declaration of the event journal (docs/adr/0114) a
/// [`DeployError::InvalidJournal`] refuses, and so where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalDeclaration {
    /// A machine's `journal: true` (D1).
    Journal { machine: String },
    /// A machine's `follows:` (D4), and the name of it the refusal is of, when it
    /// is of one; `None` for a refusal of the key whole.
    Follows {
        machine: String,
        followed: Option<String>,
    },
    /// An observed stream of the deployment's `streams:` (D6).
    Stream { stream: String },
}

impl JournalDeclaration {
    /// The machine or the stream the declaration is of.
    pub fn subject(&self) -> &str {
        match self {
            Self::Journal { machine } | Self::Follows { machine, .. } => machine,
            Self::Stream { stream } => stream,
        }
    }

    /// What the refusal stands on, as the deployment writes it (the record's
    /// `actual`): the value `true` of `journal:`, the name `follows:` lists that
    /// is refused, or none for a refusal of `follows:` whole, and the stream's own
    /// key.
    pub fn actual(&self) -> Option<String> {
        match self {
            Self::Journal { .. } => Some("true".to_string()),
            Self::Follows { followed, .. } => followed.clone(),
            Self::Stream { stream } => Some(stream.clone()),
        }
    }

    /// A short tag of the declaration, which tells two refusals of one name
    /// apart in a diagnostic's identity.
    pub fn tag(&self) -> &'static str {
        match self {
            Self::Journal { .. } => "journal",
            Self::Follows { .. } => "follows",
            Self::Stream { .. } => "streams",
        }
    }
}

impl std::fmt::Display for JournalDeclaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Journal { machine } => write!(f, "machine '{machine}': `journal: true`"),
            Self::Follows { machine, .. } => write!(f, "machine '{machine}': `follows:`"),
            Self::Stream { stream } => write!(f, "stream '{stream}' of `streams:`"),
        }
    }
}

/// Where in a machine's `subscribable:` (docs/adr/0152, D1) a
/// [`DeployError::InvalidSubscribable`] stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscribableAt {
    /// The key itself.
    List,
    /// An entry, by the value it names.
    Entry { value: String },
    /// A field of the entry that names `value`.
    Field { value: String, field: &'static str },
    /// A machine the audience of the entry that names `value` lists.
    Audience { value: String, machine: String },
}

impl SubscribableAt {
    /// The key of the deployment the refusal stands on, under `machine`'s entry.
    pub fn key_path(&self, machine: &str) -> DeployKeyPath {
        let list = DeployKeyPath::machine(machine).key("subscribable");
        match self {
            Self::List => list,
            Self::Entry { value } => list.item("value", value),
            Self::Field { value, field } => list.item("value", value).key(field),
            Self::Audience { value, machine } => {
                list.item("value", value).key("audience").value(machine)
            }
        }
    }

    /// What the refusal stands on, as the deployment writes it (the record's
    /// `actual`): the value an entry names, or the machine an audience lists;
    /// none for the key or a field, which stand by their key paths.
    pub fn actual(&self) -> Option<String> {
        match self {
            Self::Entry { value } if !value.is_empty() => Some(value.clone()),
            Self::Audience { machine, .. } => Some(machine.clone()),
            Self::List | Self::Entry { .. } | Self::Field { .. } => None,
        }
    }

    /// A short tag of the place, which tells two refusals of one machine apart
    /// in a diagnostic's identity.
    pub fn tag(&self) -> String {
        match self {
            Self::List => "list".to_string(),
            Self::Entry { value } => format!("entry:{value}"),
            Self::Field { value, field } => format!("field:{value}:{field}"),
            Self::Audience { value, machine } => format!("audience:{value}:{machine}"),
        }
    }
}

impl std::fmt::Display for SubscribableAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::List => write!(f, "`subscribable:`"),
            Self::Entry { value } => write!(f, "`subscribable:` entry '{value}'"),
            Self::Field { value, field } => {
                write!(f, "the `{field}` of `subscribable:` entry '{value}'")
            }
            Self::Audience { value, machine } => write!(
                f,
                "the machine '{machine}' in the audience of `subscribable:` entry '{value}'"
            ),
        }
    }
}

/// Where in a machine's `readable:` (docs/adr/0194, D7) a
/// [`DeployError::ReadableMismatch`] stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadableAt {
    /// The key itself.
    List,
    /// An entry, by the value it names.
    Entry { value: String },
    /// A field of the entry that names `value`, with what it says where that
    /// is one word.
    Field {
        value: String,
        field: &'static str,
        said: Option<String>,
    },
    /// A machine the audience of the entry that names `value` lists.
    Audience { value: String, machine: String },
    /// A machine the `by:` of the entry that names `value` lists: one that quotes
    /// who a read is for.
    By { value: String, machine: String },
}

impl ReadableAt {
    /// The key of the deployment the refusal stands on, under `machine`'s entry.
    pub fn key_path(&self, machine: &str) -> DeployKeyPath {
        let list = DeployKeyPath::machine(machine).key("readable");
        match self {
            Self::List => list,
            Self::Entry { value } => list.item("value", value),
            Self::Field { value, field, .. } => list.item("value", value).key(field),
            Self::Audience { value, machine } => {
                list.item("value", value).key("audience").value(machine)
            }
            Self::By { value, machine } => list.item("value", value).key("by").value(machine),
        }
    }

    /// What the refusal stands on, as the deployment writes it (the record's
    /// `actual`): the value or the event an entry names, or the machine an
    /// audience or a `by:` lists; none for the key and for a field of no one word, which
    /// stand by their key paths.
    pub fn actual(&self) -> Option<String> {
        match self {
            Self::Entry { value } if !value.is_empty() => Some(value.clone()),
            Self::Field { said, .. } => said.clone(),
            Self::Audience { machine, .. } | Self::By { machine, .. } => Some(machine.clone()),
            Self::List | Self::Entry { .. } => None,
        }
    }

    /// A short tag of the place, which tells two refusals of one machine apart
    /// in a diagnostic's identity.
    pub fn tag(&self) -> String {
        match self {
            Self::List => "list".to_string(),
            Self::Entry { value } => format!("entry:{value}"),
            Self::Field { value, field, .. } => format!("field:{value}:{field}"),
            Self::Audience { value, machine } => format!("audience:{value}:{machine}"),
            Self::By { value, machine } => format!("by:{value}:{machine}"),
        }
    }
}

impl std::fmt::Display for ReadableAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::List => write!(f, "`readable:`"),
            Self::Entry { value } => write!(f, "`readable:` entry '{value}'"),
            Self::Field { value, field, .. } => {
                write!(f, "the `{field}` of `readable:` entry '{value}'")
            }
            Self::Audience { value, machine } => write!(
                f,
                "the machine '{machine}' in the audience of `readable:` entry '{value}'"
            ),
            Self::By { value, machine } => write!(
                f,
                "the machine '{machine}' in the `by` of `readable:` entry '{value}'"
            ),
        }
    }
}

/// What a machine is to the subscriptions of its deployment (docs/adr/0152,
/// D1), which a backend that serves none refuses it for
/// ([`CodegenError::SubscriptionsUnsupported`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscriptionRole {
    /// It publishes values to subscribers (`subscribable:`).
    Publishes,
    /// Its instances may subscribe to a value of `publisher`, whose audience
    /// admits it.
    Subscribes { publisher: String },
}

impl SubscriptionRole {
    /// A short tag of the role, for a diagnostic's identity.
    pub fn tag(&self) -> &'static str {
        match self {
            Self::Publishes => "publishes",
            Self::Subscribes { .. } => "subscribes",
        }
    }
}

impl std::fmt::Display for SubscriptionRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Publishes => write!(f, "publishes values to subscribers (`subscribable:`)"),
            Self::Subscribes { publisher } => write!(
                f,
                "may subscribe to a value machine '{publisher}' publishes, whose audience admits it \
                 (`subscribable:`)"
            ),
        }
    }
}

/// What a [`CodegenError::CppRouterUnsupported`] refused: a deployment feature
/// a host core has and the generated C++ `TransportRouter` does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CppRouterGap {
    /// The accepting side of a binding whose C++ arm carries only the side
    /// that dials: the `https` binding's server holds a mailbox per client
    /// and answers its exchanges, which the C++ router has no arm for
    /// (ADR 0107, D2).
    AcceptingSide { transport: String },
}

impl std::fmt::Display for CppRouterGap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AcceptingSide { transport } => {
                write!(
                    f,
                    "a binding that accepts (`listen:`) on transport '{transport}'"
                )
            }
        }
    }
}

impl CppRouterGap {
    /// Stable short tag for `key_fragments`. Never rendered to users.
    fn tag(&self) -> &'static str {
        match self {
            Self::AcceptingSide { .. } => "accepting-side",
        }
    }

    /// Why the C++ router refuses it and what repairs it: the tail of the
    /// [`CodegenError::CppRouterUnsupported`] message. The backends offered
    /// are read from the registry, so a host core that gains the transport is
    /// offered here without a second edit.
    fn refusal(&self) -> String {
        match self {
            Self::AcceptingSide { transport } => {
                let carriers = super::transport::host_core_languages(transport)
                    .iter()
                    .map(|language| format!("`--lang {}`", language.canonical_name()))
                    .collect::<Vec<_>>()
                    .join(" or ");
                format!(
                    "which the generated C++ router does not carry: its arm for \
                     '{transport}' is the side that dials (`url:`). Generate this \
                     machine with {carriers}, or make it the side that dials."
                )
            }
        }
    }
}

/// What a [`CodegenError::HostCoreUnsupported`] refused: a deployment
/// feature the generated C++ `TransportRouter` has and a host core does
/// not. Each is its own arm so the message names what the author wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostCoreGap {
    /// A `server:` block — a request/reply server on a named transport.
    ServerBlock { transport: String },
    /// A device-level listen endpoint (`transports.custom_tcp.listen:`),
    /// which makes every machine on the device host a server.
    DeviceListen { transport: String },
    /// §mesh-16.5 wire-21 routes between partitions of one machine.
    PartitionRoutes,
    /// §mesh-9.6 remote `<invoke type="scxml">` to or from a peer machine.
    RemoteScxmlInvoke { peer: String },
    /// A binding on a host-served transport whose adapter the core of
    /// `backend` does not have, though another host core does
    /// ([`super::transport::host_core_languages`]).
    CoreLacksTransport { transport: String, backend: String },
}

impl std::fmt::Display for HostCoreGap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CoreLacksTransport { transport, .. } => {
                write!(f, "a binding on transport '{transport}'")
            }
            Self::ServerBlock { transport } => {
                write!(f, "a `server:` block on transport '{transport}'")
            }
            Self::DeviceListen { transport } => {
                write!(f, "a device `transports.{transport}.listen:` endpoint")
            }
            Self::PartitionRoutes => write!(f, "`partitions:` routes between its partitions"),
            Self::RemoteScxmlInvoke { peer } => {
                write!(f, "a remote `<invoke type=\"scxml\">` with peer '{peer}'")
            }
        }
    }
}

impl HostCoreGap {
    /// Stable short tag for `key_fragments`, so the shapes keep distinct
    /// diagnostic ids. Never rendered to users.
    fn tag(&self) -> &'static str {
        match self {
            Self::ServerBlock { .. } => "server-block",
            Self::DeviceListen { .. } => "device-listen",
            Self::PartitionRoutes => "partition-routes",
            Self::RemoteScxmlInvoke { .. } => "remote-scxml-invoke",
            Self::CoreLacksTransport { .. } => "core-lacks-transport",
        }
    }

    /// Why the host cores refuse it and what repairs it: the tail of the
    /// [`CodegenError::HostCoreUnsupported`] message, which follows the
    /// feature's own [`std::fmt::Display`] text. A feature only the C++
    /// router has is repaired by generating for C++; a transport one host
    /// core lacks is repaired by the backend whose core has it.
    fn refusal(&self) -> String {
        match self {
            Self::CoreLacksTransport { transport, backend } => {
                // The backends whose core carries the transport are read from the registry, so a
                // core that gains the adapter is offered here without a second edit.
                let carriers = super::transport::host_core_languages(transport)
                    .iter()
                    .map(|language| format!("`--lang {}`", language.canonical_name()))
                    .collect::<Vec<_>>()
                    .join(" or ");
                format!(
                    "which the {backend} host Mesh core does not carry (SCE_MESH.md §mesh-19). \
                     Generate this machine with {carriers}, or bind the peer over a \
                     transport that core carries."
                )
            }
            Self::ServerBlock { .. }
            | Self::DeviceListen { .. }
            | Self::PartitionRoutes
            | Self::RemoteScxmlInvoke { .. } => "which the host Mesh cores do not carry \
                 (SCE_MESH.md §mesh-19). Generate this machine with `--lang cpp`, or \
                 remove it from deploy.yaml."
                .to_string(),
        }
    }
}

/// What a [`CodegenError::BoundedKeyedPoolUnsupported`] refused: a part of a
/// machine's deployment that its keyed pool cannot serve when the pool is kept
/// in storage its host lends (docs/adr/0113, D7 as amended on 2026-12-05). Each
/// is its own arm so the message names what the author wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundedPoolGap {
    /// `key_from: data.<field>`: a key read from a request's data, which a
    /// host with no data wire does not carry. The host names the key with
    /// each input under `key_from: client`.
    KeyFromField { field: String },
    /// `journal: true`, `follows:` or `sessions.position_from:`
    /// (docs/adr/0114, D1 and D4; docs/adr/0116, D5): a journal the pool keeps
    /// or takes in, which a host with no store does not keep.
    Journal,
    /// `persistence: checkpoint` or a binding under `receipt: durable`
    /// (docs/adr/0109, D10): what the deployment promised to keep, which a
    /// host with no store cannot.
    Durable,
    /// `sessions.tables: rows` (docs/adr/0249, D8): tables a store keeps by their rows, which a
    /// host with no store does not keep.
    Tables,
    /// An open machine of the deployment (`instances: open`, docs/adr/0113,
    /// D1), whose instances only a Mesh core tells apart.
    OpenMachine { machine: String },
    /// A part of the deployment that wires the machine to a Mesh transport
    /// (a binding to a peer, a `server:` block, a subscription, a device
    /// listen endpoint, `partitions:` routes or a remote
    /// `<invoke type="scxml">`): the pool's host hands it every input itself,
    /// and there is no Mesh core to route one.
    Transport { by: &'static str },
}

impl std::fmt::Display for BoundedPoolGap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeyFromField { field } => write!(f, "`key_from: data.{field}`"),
            Self::Journal => write!(f, "`journal: true`, `follows:` or `position_from:`"),
            Self::Durable => {
                write!(
                    f,
                    "`persistence: checkpoint` or a binding with `receipt: durable`"
                )
            }
            Self::Tables => write!(f, "`tables: rows`"),
            Self::OpenMachine { machine } => {
                write!(f, "the open machine '{machine}' in its deployment")
            }
            Self::Transport { by } => write!(f, "{by}"),
        }
    }
}

impl BoundedPoolGap {
    /// Stable short tag for `key_fragments`, so the shapes keep distinct
    /// diagnostic ids. Never rendered to users.
    fn tag(&self) -> &'static str {
        match self {
            Self::KeyFromField { .. } => "key-from-field",
            Self::Journal => "journal",
            Self::Durable => "durable",
            Self::Tables => "tables",
            Self::OpenMachine { .. } => "open-machine",
            Self::Transport { .. } => "transport",
        }
    }

    /// The repair that keeps the machine in storage its host lends: the tail
    /// of the [`CodegenError::BoundedKeyedPoolUnsupported`] message.
    fn repair(&self) -> &'static str {
        match self {
            Self::KeyFromField { .. } => {
                "key the pool with `key_from: client`, the name the host gives each input"
            }
            Self::Journal => "remove `journal:`, `follows:` and `position_from:` from deploy.yaml",
            Self::Durable => "remove `persistence:` and every `receipt: durable` from deploy.yaml",
            Self::Tables => "remove `tables:` from `sessions:` in deploy.yaml",
            Self::OpenMachine { .. } => "deploy it with no open machine beside it",
            Self::Transport { .. } => "bind it to no Mesh transport: its host hands it every input",
        }
    }
}

/// What makes a binding carry one-way sends and hold no request for its reply (docs/adr/0182, D5),
/// as `BindingConfig::one_way` judges it, in a [`TopologyError::RequestOverOneWayBinding`] and a
/// [`DeployError::DeadlineOnOneWayBinding`]. The `Display` is the setting of the deployment that
/// says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneWayBinding {
    /// `transport: store`: what one session sends another is kept in the store.
    Store,
    /// `delivery: causal` (docs/adr/0085, section 3.2): the route of a causal group.
    CausalGroup,
    /// `transport: http_api` (docs/adr/0238, step 8): the client asks and the machine answers.
    HttpApi,
}

impl OneWayBinding {
    /// Why no request is held for its reply there.
    fn why(self) -> &'static str {
        match self {
            Self::Store => "a request held for its reply would end at a restore",
            Self::CausalGroup => {
                "every member of the group is delivered what is sent to it, and none of them is the \
                 one that answers"
            }
            Self::HttpApi => "its client asks the machine and takes no request of it",
        }
    }

    /// The repair that keeps the binding: the question and its answer as two sends.
    fn by_sends(self) -> &'static str {
        match self {
            Self::Store => {
                "Send the command with `<send>` and take its result as a later send to \
                 `_event.origin`"
            }
            Self::CausalGroup => {
                "Ask the group with `<send>` and take the answer as a later `<send>` of a member to \
                 the group, naming in the data of both which question it answers"
            }
            Self::HttpApi => {
                "Answer the client's own request with `<send event=\"service.response.http\">`, and \
                 ask another system by a call of a seam"
            }
        }
    }

    /// The repair that keeps the request: how the peer is bound instead.
    fn by_request(self) -> &'static str {
        match self {
            Self::Store => "over a transport that carries a request",
            Self::CausalGroup => "without `delivery: causal`, as the one machine that answers",
            Self::HttpApi => {
                "as a machine of the deployment, over a transport that carries a request"
            }
        }
    }
}

impl std::fmt::Display for OneWayBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Store => "transport: store",
            Self::CausalGroup => "delivery: causal",
            Self::HttpApi => "transport: http_api",
        })
    }
}

/// Which router-scoped correlation surface drove a
/// [`CodegenError::PoolWithRpcClientUnsupported`] rejection. The
/// `Display` rendering is consumed verbatim by the `#[error(...)]`
/// format string so the diagnostic message names the exact shape
/// the deployment picked up (authors fix one or the other, not a
/// generic category).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcClientKind {
    /// `<invoke type="sce:mesh-rpc">` outbound site — consumes
    /// `invoke_correlation_` + `active_invokes_`.
    MeshRpc,
    /// SOME/IP `<send>` RpcRequest outbound event — consumes
    /// `pending_rpcs_` with a `sessions_[0]`-hard-coded reply
    /// dispatch path.
    SomeipRpcRequest,
}

impl std::fmt::Display for RpcClientKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MeshRpc => write!(f, "`<invoke type=\"sce:mesh-rpc\">`"),
            Self::SomeipRpcRequest => write!(f, "SOME/IP `<send>` RpcRequest"),
        }
    }
}

/// CLI exit code by error category.
impl MeshError {
    pub fn exit_code(&self) -> i32 {
        match self {
            MeshError::Deploy(_) => 10,
            MeshError::External(_) => 14,
            MeshError::Topology(_) => 11,
            MeshError::Codegen(_) => 12,
            MeshError::Io { .. } => 13,
        }
    }
}

// ── Machine-readable diagnostic mapping ──────────────────────────
//
// Kept in this module (not diagnostic.rs) so variant additions to
// MeshError and its mapping stay next to each other. The trait impl
// lives in `crate::forge::diagnostic`; we only supply the per-variant
// `(code, stage, key_fragments)` triple.

use crate::forge::diagnostic::{
    Diagnostic, DiagnosticCode, DiagnosticPayload, Fix, SingleDiagnostic, Stage, ToDiagnostics,
};

fn deploy_fields(e: &DeployError) -> DiagnosticPayload {
    match e {
        DeployError::ReadFile { path, .. } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployRead,
            stage: Stage::MeshDeploy,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![path.clone()],
        },
        DeployError::Yaml { message, .. } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployParse,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![message.clone()],
        },
        DeployError::UnsupportedVersion { found, supported } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployUnsupportedVersion,
            stage: Stage::MeshDeploy,
            actual: Some(found.clone()),
            // Candidate list rides `fix`; `expected` stays None so the
            // two fields never duplicate each other (contract §3.2).
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: supported.iter().map(|s| (*s).to_string()).collect(),
            }),
            key_fragments: vec![found.clone()],
        },
        // The record a catalog's own refusals have: the deployment adds languages a message set
        // is held to, not another rule.
        DeployError::InvalidLanguages {
            key,
            language,
            detail,
        } => DiagnosticPayload {
            code: DiagnosticCode::ValidationMessageCatalog,
            stage: Stage::Validation,
            expected: None,
            actual: language.clone(),
            fix: None,
            key_fragments: vec![(*key).to_string(), detail.clone()],
        },
        DeployError::DuplicateMachine { machine, devices } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployDuplicateMachine,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone()];
                k.extend(devices.iter().cloned());
                k
            },
        },
        DeployError::ChildEntryShape { machine, fault } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildEntryShape,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // A section that belongs to the parent's process is removed from
            // the child; an entry with neither origin or both has no field
            // whose removal says which the author meant.
            fix: fault.removable_field().map(|field| Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}"),
                fields: vec![field.to_string()],
            }),
            key_fragments: vec![machine.clone(), fault.key().to_string()],
        },
        DeployError::ChildUnknownParent {
            machine,
            parent,
            chain,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildUnknownParent,
            stage: Stage::MeshDeploy,
            actual: Some(parent.clone()),
            expected: None,
            fix: (!candidates.is_empty()).then(|| Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: {
                let mut k = vec![machine.clone(), parent.clone()];
                k.extend(chain.0.iter().cloned());
                k
            },
        },
        DeployError::ChildDuplicateSite {
            first,
            second,
            parent,
            invoke,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildDuplicateSite,
            stage: Stage::MeshDeploy,
            actual: Some(second.clone()),
            // Which of the two entries is the one meant is the author's to
            // say; neither removal is a repair the build can choose.
            expected: None,
            fix: None,
            key_fragments: vec![
                first.clone(),
                second.clone(),
                parent.clone(),
                invoke.clone(),
            ],
        },
        DeployError::ChildPooledParent { machine, parent } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildPooledParent,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), parent.clone()],
        },
        DeployError::ChildPartitioned { machine, partition } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildPartitioned,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), partition.clone()],
        },
        DeployError::ChildUnknownInvoke {
            machine,
            parent,
            invoke,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildUnknownInvoke,
            stage: Stage::MeshDeploy,
            actual: Some(invoke.clone()),
            expected: None,
            fix: (!candidates.is_empty()).then(|| Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), parent.clone(), invoke.clone()],
        },
        DeployError::ChildGeneratedId {
            machine,
            parent,
            invoke,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildGeneratedId,
            stage: Stage::MeshDeploy,
            actual: Some(invoke.clone()),
            // The repair is an `id` the author writes on the `<invoke>`,
            // which is a name of their choosing, not one from a set.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), parent.clone(), invoke.clone()],
        },
        DeployError::ChildUndeclared { parent, invoke } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployChildUndeclared,
            stage: Stage::MeshDeploy,
            actual: Some(invoke.clone()),
            // The repair is a new machine entry whose name the author
            // chooses; there is nothing to substitute into this record.
            expected: None,
            fix: None,
            key_fragments: vec![parent.clone(), invoke.clone()],
        },
        DeployError::InvalidDdsQos { device, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidDdsQos,
            stage: Stage::MeshDeploy,
            actual: Some(device.clone()),
            // The reason names the only repair (omit the field); there is
            // no closed candidate set to carry.
            expected: None,
            fix: None,
            key_fragments: vec![device.clone(), reason.clone()],
        },
        DeployError::InvalidCustomTcpSocket { device, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidCustomTcpSocket,
            stage: Stage::MeshDeploy,
            actual: Some(device.clone()),
            // The reason string names the only repair (omit the field
            // to take the default), and the legal set is "any positive
            // integer" — not a closed candidate list.
            expected: None,
            fix: None,
            key_fragments: vec![device.clone(), reason.clone()],
        },
        DeployError::InvalidDedupWindow { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidDedupWindow,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // The reason string already names the only legal repair
            // (raise the value or drop the section), and both are the
            // author's call — no closed candidate set to carry.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::DeliveryConflict {
            machine,
            target,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployDeliveryConflict,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // Which of two settings gives way is the author's call
            // (the causal route or the per-source rules it replaces),
            // so no closed candidate set is carried.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), reason.clone()],
        },
        DeployError::InvalidOrderingTimings { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidOrderingTimings,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // No mechanical repair: the author chooses between fixing
            // the explicit values and dropping back to the defaults
            // (omit the section). Same shape as
            // `MeshTopologyOrderingCannotBeGuaranteed` — author intent
            // decides which side gives way.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidLiveliness { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidLiveliness,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // Same author-intent shape as InvalidOrderingTimings:
            // either fix the explicit value or omit the section.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidServerResponseDeadline { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidServerResponseDeadline,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // Same author-intent shape as InvalidLiveliness: either fix
            // the explicit value or omit the knob.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidOutboundBuffer { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidOutboundBuffer,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // Same author-intent shape as InvalidServerResponseDeadline:
            // either fix the explicit value or omit the section.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidSessions { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidSessions,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // The repair is a value of the section, or the section or what
            // sits beside it removed, and which depends on what the machine
            // is for: nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidInstances { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidInstances,
            stage: Stage::MeshDeploy,
            // The value that cannot be kept, where it is written: the key's
            // one value (docs/adr/0113, D1).
            actual: Some("open".into()),
            // `instances:` removed, or what it cannot stand beside: which
            // depends on what the machine is for, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidMembers {
            machine, reason, ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidMembers,
            stage: Stage::MeshDeploy,
            // The refusal stands on the field at fault, or on the section, by
            // its key path: no one scalar is the value refused, and the machine's
            // name as `actual` would place it on the machine's key.
            actual: None,
            // The values are the deployment's to choose (no default exists),
            // so none is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::InvalidJournal { at, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidJournal,
            stage: Stage::MeshDeploy,
            // What the refusal stands on, as the deployment writes it.
            actual: at.actual(),
            // The declaration removed, or the machine made a keyed pool, or
            // another name followed: which depends on what the deployment is
            // for, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![
                at.tag().to_string(),
                at.subject().to_string(),
                reason.clone(),
            ],
        },
        DeployError::InvalidSubscribable {
            machine,
            at,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidSubscribable,
            stage: Stage::MeshDeploy,
            // What the refusal stands on, as the deployment writes it.
            actual: at.actual(),
            // The entry written otherwise, or removed: which depends on what
            // the deployment is for, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), at.tag(), reason.clone()],
        },
        DeployError::ReadableMismatch {
            machine,
            at,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::ViewReadableMismatch,
            stage: Stage::MeshDeploy,
            // What the refusal stands on, as the deployment writes it.
            actual: at.actual(),
            // The entry, a schema or the document written otherwise: which
            // depends on what the author means, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), at.tag(), reason.clone()],
        },
        DeployError::InvalidServer(payload) => {
            let InvalidServerPayload {
                device,
                server,
                keys,
                value,
                reason,
            } = payload.as_ref();
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployInvalidServer,
                stage: Stage::MeshDeploy,
                // The item refused, or the server's name where its entry is;
                // a key stands by its path.
                actual: value
                    .clone()
                    .or_else(|| keys.is_empty().then(|| server.clone())),
                // What the server is to do is the author's to say.
                expected: None,
                fix: None,
                key_fragments: vec![
                    device.clone(),
                    server.clone(),
                    keys.join("."),
                    value.clone().unwrap_or_default(),
                    reason.clone(),
                ],
            }
        }
        DeployError::SubscribableAudienceNotOpen {
            machine,
            value,
            audience,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySubscribableAudienceNotOpen,
            stage: Stage::MeshDeploy,
            // The machine the audience names, where it is written.
            actual: Some(audience.clone()),
            // Another machine named, or this one made open: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), value.clone(), audience.clone()],
        },
        DeployError::SubscribableUnsigned(payload) => {
            let SubscribableUnsignedPayload {
                machine,
                binding,
                field,
                publisher,
                value,
                reason,
            } = payload.as_ref();
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeploySubscribableUnsigned,
                stage: Stage::MeshDeploy,
                // The refusal stands on the binding's key by its path, which may
                // be the key the binding does not write.
                actual: None,
                // `authenticator: key` with `sign:` and `verify:` written, or the
                // entry removed: which keys sign them is the deployment's.
                expected: None,
                fix: None,
                key_fragments: vec![
                    machine.clone(),
                    binding.clone(),
                    (*field).to_string(),
                    publisher.clone(),
                    value.clone(),
                    reason.clone(),
                ],
            }
        }
        DeployError::SubscribableNotDurable { machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySubscribableNotDurable,
            stage: Stage::MeshDeploy,
            // The refusal stands on the `subscribable:` key by its path.
            actual: None,
            // `sessions:` declared, or the key removed: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone()],
        },
        DeployError::InvalidReceipt { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidReceipt,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // A value of the block, or the block removed, or a binding made durable: which
            // depends on what the machine is for, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        DeployError::ReceiptWithoutPersistence {
            machine,
            target,
            missing,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployReceiptWithoutPersistence,
            stage: Stage::MeshDeploy,
            actual: Some(missing.clone()),
            // `persistence: checkpoint` on the end that lacks it, or the binding made
            // `transport` again: two repairs, neither offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), missing.clone()],
        },
        DeployError::DeadlineOnOneWayBinding {
            machine,
            target,
            // The binding has one setting that makes it one-way, so the target names it.
            binding: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployDeadlineOnOneWayBinding,
            stage: Stage::MeshDeploy,
            actual: Some("deadline_ms".to_string()),
            expected: None,
            // The key bounds nothing where it stands, so removing it changes nothing the
            // deployment does. Binding the peer so that it carries a request is another
            // deployment, and stays in the prose.
            fix: Some(Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}.bindings.{target}"),
                fields: vec!["deadline_ms".to_string()],
            }),
            key_fragments: vec![machine.clone(), target.clone()],
        },
        DeployError::InvalidStoreBinding {
            machine,
            target,
            reason,
            ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidStoreBinding,
            stage: Stage::MeshDeploy,
            // The refusal stands on the binding, or on the key of it at fault, by its key
            // path: no one scalar is the value refused.
            actual: None,
            // A machine made a keyed pool, a binding declared or moved to another transport, a
            // key removed: which depends on what the deployment is for, so nothing is offered.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), reason.clone()],
        },
        DeployError::InvalidHttpApiBinding {
            machine,
            target,
            reason,
            ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidHttpApiBinding,
            stage: Stage::MeshDeploy,
            // As for a store binding: the refusal stands on the binding, or on the key of it at
            // fault, and what repairs it depends on what the deployment is for.
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), reason.clone()],
        },
        DeployError::SessionKeyNotInRequest {
            machine,
            field,
            fault,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySessionsKeyNotInRequest,
            stage: Stage::MeshDeploy,
            actual: Some(field.clone()),
            // The repair is a field the author adds to a schema, or another
            // key source: no candidate the build knows.
            expected: None,
            fix: None,
            key_fragments: {
                let mut fragments = vec![machine.clone(), field.clone()];
                fragments.extend(fault.key_fragments());
                fragments
            },
        },
        // docs/adr/0109, D12: the value left out is `actual`; its value is the
        // operator's, so no fix is offered.
        DeployError::ConfigMissing {
            machine,
            value,
            written_type: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployConfigMissing,
            stage: Stage::MeshDeploy,
            actual: Some(value.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), value.clone()],
        },
        // The key no value is declared for is `actual`; the values the
        // document declares and `config:` does not give yet are the closed
        // set it can be replaced by, so they ride `Fix::ReplaceOneOf` and
        // `expected` stays absent (SCE_ERROR_CONTRACT.md section 3.2). With
        // every declared value given there is no name to offer, and no fix.
        DeployError::ConfigUnknown {
            machine,
            key,
            declared: _,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployConfigUnknown,
            stage: Stage::MeshDeploy,
            actual: Some(key.clone()),
            expected: None,
            fix: (!candidates.is_empty()).then(|| Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), key.clone()],
        },
        // The place refused is `actual`, as a strict RFC 6901 pointer below
        // the key the refusal stands on; the repair is a value of the type,
        // which the operator chooses.
        DeployError::ConfigInvalid {
            machine,
            place,
            pointer,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployConfigInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{}{pointer}", place.key())),
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                place.key().to_string(),
                pointer.clone(),
                reason.clone(),
            ],
        },
        // The name no place answers to is `actual`, and the places the deployment
        // does not name yet the closed set it can become, as a `config:` key is;
        // a storage the platform keeps none in is `actual`, and `fixed` the one other.
        DeployError::StorageInvalid {
            machine,
            section,
            place,
            fault,
        } => {
            let (actual, candidates, slug) = match fault {
                StorageFault::NoPlace { candidates, .. } => {
                    (place.clone(), candidates.clone(), "no-place")
                }
                StorageFault::GrownOnMcu => (
                    "grown".to_string(),
                    vec!["fixed".to_string()],
                    "grown-on-mcu",
                ),
            };
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployStorageInvalid,
                stage: Stage::MeshDeploy,
                actual: Some(actual),
                expected: None,
                fix: (!candidates.is_empty()).then_some(Fix::ReplaceOneOf { candidates }),
                key_fragments: vec![
                    machine.clone(),
                    section.key().to_string(),
                    place.clone(),
                    slug.to_string(),
                ],
            }
        }
        DeployError::InvalidRetryPolicy {
            machine,
            target,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidRetryPolicy,
            stage: Stage::MeshDeploy,
            // `actual` surfaces the offending machine so the
            // diagnostic UI highlights the machine-binding pair the
            // author authored; `key_fragments` keys the FNV hash on
            // (machine, target, reason) so two distinct retry
            // misconfigurations on the same machine surface as
            // distinct ids in the diagnostic stream.
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), reason.clone()],
        },
        DeployError::InvalidAuthPolicy {
            machine,
            target,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidAuthPolicy,
            stage: Stage::MeshDeploy,
            // Mirror InvalidRetryPolicy's actual / key_fragments shape:
            // `actual` highlights the offending machine; the
            // (machine, target, reason) key hashes two distinct auth
            // misconfigurations on the same machine to disjoint
            // diagnostic ids.
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), reason.clone()],
        },
        DeployError::DiscoveryNotSupported { content_kind } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployDiscoveryNotSupported,
            stage: Stage::MeshDeploy,
            // No per-machine target: `discovery:` is a top-level deploy
            // key, and the key as written is `actual`. The summary of what
            // it held is SCE's description, not a token of the file
            // (SCE_ERROR_CONTRACT.md §2.1); it rides `message` and keys
            // the record.
            actual: Some("discovery".to_string()),
            expected: None,
            fix: None,
            // fnv1a keying on the content summary so two differently
            // shaped rejections hash distinct.
            key_fragments: vec![content_kind.clone()],
        },
        DeployError::PoolNotSupportedByTransport {
            machine,
            binding,
            transport,
            // Registry state, not declaration state — see the field's
            // doc comment. Kept out of the structured payload so two
            // authors hitting this on the same binding get the same
            // diagnostic id.
            realised_transports: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolNotSupportedByTransport,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), binding.clone(), transport.clone()],
        },
        DeployError::CrossTargetReplyNotSupported {
            machine,
            binding,
            transport,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployCrossTargetReplyNotSupported,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), binding.clone(), transport.clone()],
        },
        DeployError::InvalidReplyFrom {
            machine,
            binding,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployInvalidReplyFrom,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // Same author-intent shape as InvalidOutboundBuffer: either
            // fix the list or omit the field. Two equally-valid repairs,
            // so no single Fix candidate is emitted.
            fix: None,
            key_fragments: vec![machine.clone(), binding.clone(), reason.clone()],
        },
        DeployError::UnknownBindingField {
            location,
            transport,
            field,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployUnknownBindingField,
            stage: Stage::MeshDeploy,
            // `actual` is the offending key; the legal set rides
            // `Fix::ReplaceOneOf` closest-first, so a consumer repairing
            // the file can take candidates[0] as the likely intent.
            actual: Some(field.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![location.clone(), transport.clone(), field.clone()],
        },
        DeployError::PoolMissingMemberList {
            machine,
            binding,
            transport,
            expected_field,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolMissingMemberList,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // The key to add is deterministic once the transport is
            // known, but its *values* are the author's deployment
            // topology — a consumer cannot synthesise them, so the prose
            // names the key and no structured fix claims to repair it.
            // `expected` stays absent per the §3.2 non-overlap rule.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                binding.clone(),
                transport.clone(),
                expected_field.clone(),
            ],
        },
        DeployError::PoolEmptyMemberList {
            machine,
            binding,
            declared_field,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolEmptyMemberList,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), binding.clone(), declared_field.clone()],
        },
        DeployError::PoolBindingFieldNotSupported {
            machine,
            binding,
            transport,
            declared_field,
            // The carrier's own syntax is named in the prose (see the
            // `#[error]` attribute); the structured repair is the
            // removal below, which does not need it.
            expected_mechanism: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolBindingFieldNotSupported,
            stage: Stage::MeshDeploy,
            actual: Some(declared_field.clone()),
            // Same split the sibling `ServerPoolNotSupported` makes:
            // the mechanical repair is "remove the key nothing reads",
            // which is deterministic and safe. Renaming it to the
            // carrier's own key is a *different* deployment (it turns
            // the binding into a bounded pool), so that path stays in
            // the prose rather than riding a structured fix a consumer
            // would apply unattended.
            expected: None,
            fix: Some(Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}.bindings.{binding}"),
                fields: vec![declared_field.clone()],
            }),
            key_fragments: vec![
                machine.clone(),
                binding.clone(),
                transport.clone(),
                declared_field.clone(),
            ],
        },
        DeployError::PoolDispatchWithoutMember {
            machine,
            binding,
            transport,
            feature,
            // Why the two cannot coexist is the prose's job (see the
            // `#[error]` attribute); the structured repair is the removal
            // below, which does not need it.
            reason: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolDispatchWithoutMember,
            stage: Stage::MeshDeploy,
            actual: Some(feature.clone()),
            expected: None,
            // The mechanical repair is dropping the conflicting key: it
            // is deterministic, and it leaves the pool — the feature the
            // author wrote a `<param>` for — in place. The other repair
            // (move the pool binding to its own machine) restructures the
            // topology, so it stays in the prose rather than riding a
            // structured fix a consumer would apply unattended.
            fix: Some(Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}"),
                fields: vec![feature.clone()],
            }),
            key_fragments: vec![
                machine.clone(),
                binding.clone(),
                transport.clone(),
                feature.clone(),
            ],
        },
        DeployError::PoolInvalidPlaceholder {
            machine,
            binding,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPoolInvalidPlaceholder,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), binding.clone(), reason.clone()],
        },
        DeployError::ServerPoolNotSupported { machine, transport } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployServerPoolNotSupported,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // The deterministic repair remains "remove `instances:`";
            // the alternative ("switch transport" / "run N processes")
            // is deployment-topology advice, not a field-level edit,
            // so it stays in the error prose. `key_fragments` carries
            // the transport so duplicate-deploy aggregation groups
            // rejections by (machine, transport).
            expected: None,
            fix: Some(Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}.server"),
                fields: vec!["instances".to_string()],
            }),
            key_fragments: vec![machine.clone(), transport.clone()],
        },
        DeployError::StagePoolNotDeclared {
            machine,
            binding,
            stage_pool,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStagePoolNotDeclared,
            stage: Stage::MeshDeploy,
            // `actual` surfaces the missing name so CLI consumers can
            // spot the typo without parsing the message body. The
            // candidate list rides `Fix::ReplaceOneOf` per the
            // FixCarriesCandidates non-overlap class.
            actual: Some(stage_pool.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), binding.clone(), stage_pool.clone()],
        },
        DeployError::StagePoolWrongKind {
            machine,
            binding,
            stage_pool,
            actual_kind,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStagePoolWrongKind,
            stage: Stage::MeshDeploy,
            actual: Some(actual_kind.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), binding.clone(), stage_pool.clone()],
        },
        DeployError::StagePoolTransportMismatch {
            machine,
            binding,
            stage_pool,
            transport,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStagePoolTransportMismatch,
            stage: Stage::MeshDeploy,
            actual: Some(transport.clone()),
            expected: None,
            // The deterministic repair drops the field; switching
            // transport is a deployment-topology decision left to
            // operator judgment.
            fix: Some(Fix::RemoveFields {
                location: format!("topology.*.machines.{machine}.bindings.{binding}"),
                fields: vec!["stage_pool".to_string()],
            }),
            key_fragments: vec![
                machine.clone(),
                binding.clone(),
                stage_pool.clone(),
                transport.clone(),
            ],
        },
        DeployError::ScxmlInvokeTargetConflict {
            machine,
            inbound_peers,
            local_invoker,
            local_src,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployScxmlInvokeTargetConflict,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            // Two equally-valid repairs — flip '{local_invoker}' to the
            // `#<machine>` shape, OR remove '{machine}' from deploy.yaml
            // topology. Author intent decides; no mechanical single-edit
            // Fix applies. Same shape as PartitionMultiDevice above.
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), local_invoker.clone(), local_src.clone()];
                k.extend(inbound_peers.iter().cloned());
                k
            },
        },
        DeployError::PartitionDuplicateName { name } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionDuplicateName,
            stage: Stage::MeshDeploy,
            actual: Some(name.clone()),
            expected: None,
            // The author decides which of the two aliased entries to
            // rename; no mechanical repair exists.
            fix: None,
            key_fragments: vec![name.clone()],
        },
        DeployError::PartitionMultiDevice { partition, devices } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionMultiDevice,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            // Two equally-valid repairs (split the partition per device
            // OR narrow `machines:`); author intent decides.
            fix: None,
            key_fragments: {
                let mut k = vec![partition.clone()];
                k.extend(devices.iter().cloned());
                k
            },
        },
        DeployError::PartitionUnitDuplicate { unit, partitions } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionUnitDuplicate,
            stage: Stage::MeshDeploy,
            actual: Some(unit.clone()),
            expected: None,
            // Author picks which partition keeps the unit; the other
            // entry must be removed by hand.
            fix: None,
            key_fragments: {
                let mut k = vec![unit.clone()];
                k.extend(partitions.iter().cloned());
                k
            },
        },
        DeployError::PartitionMachineNotListed { partition, machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionMachineNotListed,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // Two equally-valid repairs (add the machine to the
            // partition's `machines:` list OR remove the stray
            // `contains:` entry); author intent decides.
            fix: None,
            key_fragments: vec![partition.clone(), machine.clone()],
        },
        DeployError::PartitionEmpty { partition } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionEmpty,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![partition.clone()],
        },
        DeployError::PartitionNameNotIdentifier { partition } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionNameNotIdentifier,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            // Repair is "rename the partition" — no mechanical edit
            // sce-build can pre-compute because legal substitutes
            // depend on author intent.
            fix: None,
            key_fragments: vec![partition.clone()],
        },
        DeployError::PartitionSynthInfixCollision { machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionSynthInfixCollision,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // The only mechanical repair is "rename the machine", which
            // the author must do with full knowledge of downstream
            // name references — not a field-level edit sce-build can
            // pre-compute.
            fix: None,
            key_fragments: vec![machine.clone()],
        },
        DeployError::PartitionUncoveredUnit { machine, units } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionUncoveredUnit,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // Repair is semantic: the author picks which partition
            // (existing or <machine>_default) each unit belongs in.
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone()];
                k.extend(units.iter().cloned());
                k
            },
        },
        DeployError::PartitionPartialCoverageRequiresDefault { machine, missing } => {
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployPartitionPartialCoverageRequiresDefault,
                stage: Stage::MeshDeploy,
                actual: Some(machine.clone()),
                expected: None,
                // Two equally-valid repairs (extend an existing
                // partition or add <machine>_default); the spec
                // prose carries both options, so no mechanical fix.
                fix: None,
                key_fragments: {
                    let mut k = vec![machine.clone()];
                    k.extend(missing.iter().cloned());
                    k
                },
            }
        }
        DeployError::PartitionPoolMachine { machine, partition } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionPoolMachine,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            // Two equally-valid repairs (remove the machine from the
            // partition's `machines:` list OR drop `server.instances:`);
            // the spec prose names both and author intent decides.
            fix: None,
            key_fragments: vec![machine.clone(), partition.clone()],
        },
        DeployError::PartitionTransportBindingUnsupported {
            partition,
            transport,
            failure,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionTransportBindingUnsupported,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            // Two equally-valid repairs: switch to a supported transport
            // OR drop the key entirely to accept §mesh-14 L2730 defaults.
            // Author intent decides — no mechanical one.
            fix: None,
            // key_fragments feed the fnv1a id hash; formatting `failure`
            // via Display yields the same bytes the pre-typed
            // `reason: String` produced, preserving the diagnostic id
            // across this refactor (see
            // `forge/diagnostic.rs::mesh_golden_entries`).
            key_fragments: vec![partition.clone(), transport.clone(), failure.to_string()],
        },
        DeployError::ScxmlInvokeCrossDeviceTransport(payload) => {
            let ScxmlInvokeCrossDeviceTransportPayload {
                parent,
                peer,
                parent_device,
                peer_device,
                failure,
            } = payload.as_ref();
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployScxmlInvokeCrossDeviceTransport,
                stage: Stage::MeshDeploy,
                // `{parent}/{peer}` names the per-invoke pair that triggered
                // the rejection — matches the shape `ScxmlInvokeTargetConflict`
                // uses so downstream UIs can render both §mesh-9.6 diagnostics the
                // same way.
                actual: Some(format!("{parent}/{peer}")),
                expected: None,
                // Three equally-valid repairs depending on `failure`: add the
                // binding, pick a different transport, or wait for the
                // Session 2 C++ wire-14/20 dispatch to land. Author intent
                // decides — no mechanical fix.
                fix: None,
                // All discriminating data flows through `key_fragments` so
                // the fnv1a id is stable across the three failure shapes.
                key_fragments: vec![
                    parent.clone(),
                    peer.clone(),
                    parent_device.clone(),
                    peer_device.clone(),
                    failure.to_string(),
                ],
            }
        }
        DeployError::SomeipScxmlInvokeServiceIdOverflow {
            participant_count,
            ceiling,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipScxmlInvokeServiceIdOverflow,
            stage: Stage::MeshDeploy,
            // Participant count is the violation site. Hex would be
            // misleading (it's not an ID); raw decimal pinpoints the
            // operator's "how many did I declare" question.
            actual: Some(participant_count.to_string()),
            expected: None,
            // No mechanical fix: operator either reduces the count or
            // waits on multi-domain landing. Same shape as
            // MeshDeploySomeipScxmlInvokeServiceIdCollision.
            fix: None,
            key_fragments: vec![participant_count.to_string(), ceiling.to_string()],
        },
        DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipScxmlInvokeServiceIdPinOutOfRange,
            stage: Stage::MeshDeploy,
            // Pinned ID names the violation site at the routing-layer
            // key. Hex format mirrors SCXML_INVOKE_SERVICE_BASE.
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            // No mechanical fix variant fits — operator picks any value
            // inside the sub-range, no closed candidate set.
            fix: None,
            key_fragments: vec![
                machine.clone(),
                format!("{pinned_id:#06x}"),
                format!("{range_lo:#06x}"),
                format!("{range_hi:#06x}"),
            ],
        },
        DeployError::SomeipScxmlInvokeServiceIdPinCollision {
            machines,
            pinned_id,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipScxmlInvokeServiceIdPinCollision,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            // Same "rename, no closed candidates" shape as the legacy
            // MeshDeploySomeipScxmlInvokeServiceIdCollision diagnostic
            // — operator picks any non-colliding value.
            fix: None,
            key_fragments: {
                let mut k = vec![format!("{pinned_id:#06x}")];
                k.extend(machines.iter().cloned());
                k
            },
        },
        DeployError::SomeipLivenessServiceIdOverflow {
            participant_count,
            ceiling,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipLivenessServiceIdOverflow,
            stage: Stage::MeshDeploy,
            actual: Some(participant_count.to_string()),
            expected: None,
            fix: None,
            key_fragments: vec![participant_count.to_string(), ceiling.to_string()],
        },
        DeployError::SomeipLivenessServiceIdPinOutOfRange {
            partition_key,
            pinned_id,
            range_lo,
            range_hi,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipLivenessServiceIdPinOutOfRange,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            fix: None,
            key_fragments: vec![
                partition_key.clone(),
                format!("{pinned_id:#06x}"),
                format!("{range_lo:#06x}"),
                format!("{range_hi:#06x}"),
            ],
        },
        DeployError::SomeipLivenessServiceIdPinCollision {
            partition_keys,
            pinned_id,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipLivenessServiceIdPinCollision,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![format!("{pinned_id:#06x}")];
                k.extend(partition_keys.iter().cloned());
                k
            },
        },
        DeployError::SomeipMachineLivenessServiceIdOverflow {
            participant_count,
            ceiling,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipMachineLivenessServiceIdOverflow,
            stage: Stage::MeshDeploy,
            actual: Some(participant_count.to_string()),
            expected: None,
            fix: None,
            key_fragments: vec![participant_count.to_string(), ceiling.to_string()],
        },
        DeployError::SomeipMachineLivenessServiceIdPinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipMachineLivenessServiceIdPinOutOfRange,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                format!("{pinned_id:#06x}"),
                format!("{range_lo:#06x}"),
                format!("{range_hi:#06x}"),
            ],
        },
        DeployError::SomeipMachineLivenessServiceIdPinCollision {
            machines,
            pinned_id,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySomeipMachineLivenessServiceIdPinCollision,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{pinned_id:#06x}")),
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![format!("{pinned_id:#06x}")];
                k.extend(machines.iter().cloned());
                k
            },
        },
        DeployError::PartitionBarrierTimeoutInvalid {
            partition,
            value,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPartitionBarrierTimeoutInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            // Same author-intent shape as the `Invalid*Timings` family:
            // either fix the value or omit the knob to accept the
            // W3C normative default (infinity).
            fix: None,
            key_fragments: vec![partition.clone(), value.to_string(), reason.clone()],
        },
        DeployError::PartitionParallelRootUndesignated {
            machine,
            parallel,
            hosting_partitions,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionParallelRootUndesignated,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{machine}/{parallel}")),
            expected: None,
            fix: None,
            key_fragments: {
                let mut frags = vec![machine.clone(), parallel.clone()];
                frags.extend(hosting_partitions.iter().cloned());
                frags
            },
        },
        DeployError::PartitionParallelRootAmbiguous {
            machine,
            parallel,
            claiming_partitions,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionParallelRootAmbiguous,
            stage: Stage::MeshDeploy,
            actual: Some(format!("{machine}/{parallel}")),
            expected: None,
            fix: None,
            key_fragments: {
                let mut frags = vec![machine.clone(), parallel.clone()];
                frags.extend(claiming_partitions.iter().cloned());
                frags
            },
        },
        DeployError::PartitionParallelRootNotInMachines {
            partition,
            claimed_machine,
            partition_machines,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionParallelRootNotInMachines,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            fix: None,
            key_fragments: {
                let mut frags = vec![partition.clone(), claimed_machine.clone()];
                frags.extend(partition_machines.iter().cloned());
                frags
            },
        },
        DeployError::PartitionParallelRootNonHost {
            partition,
            machine,
            parallel,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionParallelRootNonHost,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![partition.clone(), machine.clone(), parallel.clone()],
        },
        DeployError::PartitionBarrierTimeoutWithoutRoot { partition, value } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionBarrierTimeoutWithoutRoot,
            stage: Stage::MeshDeploy,
            actual: Some(partition.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![partition.clone(), value.to_string()],
        },
        DeployError::PartitionWire21CustomTcpUnimplemented {
            partition,
            machine,
            parallel,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshPartitionWire21CustomTcpUnimplemented,
            stage: Stage::MeshDeploy,
            actual: Some("custom_tcp".to_string()),
            // `expected` carries the supported binding so authors can
            // copy-paste the repair without re-reading the message;
            // mirrors the `PartitionTransportBindingUnsupported` shape.
            expected: Some(vec!["shm".to_string()]),
            fix: None,
            key_fragments: vec![partition.clone(), machine.clone(), parallel.clone()],
        },
        DeployError::DistributabilityR1SharedWrite {
            machine,
            parallel,
            location,
            regions,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDistributabilityR1SharedWrite,
            stage: Stage::MeshDeploy,
            actual: Some(location.clone()),
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), parallel.clone(), location.clone()];
                k.extend(regions.iter().cloned());
                k
            },
        },
        DeployError::DistributabilityR2CrossRegionTransition {
            machine,
            parallel,
            regions,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDistributabilityR2CrossRegionTransition,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), parallel.clone()];
                k.extend(regions.iter().cloned());
                k
            },
        },
        DeployError::PlatformClassOsMismatch { machine, class, os } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployPlatformClassOsMismatch,
            stage: Stage::MeshDeploy,
            actual: Some((*os).to_string()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), (*class).to_string(), (*os).to_string()],
        },
        DeployError::SchedulerCooperativeMissingStackBudget { machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerCooperativeMissingStackBudget,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone()],
        },
        DeployError::SchedulerCooperativeMissingSlotBudget { machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerCooperativeMissingSlotBudget,
            stage: Stage::MeshDeploy,
            actual: Some(machine.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone()],
        },
        DeployError::SchedulerCooperativeMissingKeepaliveJitterBudget { machine } => {
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeploySchedulerCooperativeMissingKeepaliveJitterBudget,
                stage: Stage::MeshDeploy,
                actual: Some(machine.clone()),
                expected: None,
                fix: None,
                key_fragments: vec![machine.clone()],
            }
        }
        DeployError::SchedulerSessionRuntimeNotApplicable { machine, kind } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerSessionRuntimeNotApplicable,
            stage: Stage::MeshDeploy,
            actual: Some("session_runtime".to_string()),
            // The only kind the block applies to is a closed fact; whether the
            // author wants `tokio` or no block is theirs, so it is metadata and
            // not a `Fix`.
            expected: Some(vec!["tokio".to_string()]),
            fix: None,
            key_fragments: vec![machine.clone(), (*kind).to_string()],
        },
        DeployError::SchedulerRxBusyPollInvalid {
            machine,
            fault,
            rx_busy_poll_us,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerRxBusyPollInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(rx_busy_poll_us.to_string()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), fault.as_str().to_string()],
        },
        DeployError::SchedulerWorkerThreadsInvalid {
            machine,
            fault,
            worker_threads,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerWorkerThreadsInvalid,
            stage: Stage::MeshDeploy,
            actual: worker_threads.map(|n| n.to_string()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), fault.as_str().to_string()],
        },
        DeployError::QueryableKeyInvalid {
            machine,
            name,
            key,
            fault,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployQueryableKeyInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(key.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                name.clone(),
                key.clone(),
                fault.as_str().to_string(),
            ],
        },
        DeployError::QueryableKeyDuplicate {
            machine,
            key,
            first,
            second,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployQueryableKeyDuplicate,
            stage: Stage::MeshDeploy,
            actual: Some(key.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), key.clone(), first.clone(), second.clone()],
        },
        DeployError::QueryableNameInvalid {
            machine,
            name,
            fault,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployQueryableNameInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(name.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), name.clone(), fault.as_str().to_string()],
        },
        DeployError::QueryableReplyInvalid {
            machine,
            name,
            fault,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployQueryableReplyInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(name.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), name.clone(), fault.as_str().to_string()],
        },
        DeployError::QueryableDocumentInvalid {
            machine,
            name,
            path,
            fault,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployQueryableDocumentInvalid,
            stage: Stage::MeshDeploy,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                name.clone(),
                path.clone(),
                fault.as_str().to_string(),
            ],
        },
        DeployError::SchedulerIncompatibleWithWorkerCount {
            machine,
            worker_count,
            slot_count,
            tick_period_us,
            worker_slot_budget_us,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySchedulerIncompatibleWithWorkerCount,
            stage: Stage::MeshDeploy,
            actual: Some(worker_count.to_string()),
            expected: Some(vec![slot_count.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                worker_count.to_string(),
                slot_count.to_string(),
                tick_period_us.to_string(),
                worker_slot_budget_us.to_string(),
            ],
        },
        DeployError::TimerSlotOverflow {
            machine,
            timer_count,
            wheel_depth,
        } => DiagnosticPayload {
            code: DiagnosticCode::TimerSlotOverflow,
            stage: Stage::MeshDeploy,
            actual: Some(timer_count.to_string()),
            expected: Some(vec![wheel_depth.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                timer_count.to_string(),
                wheel_depth.to_string(),
            ],
        },

        // ── §synth-5-K `links:` block (RFC §synth-5-K) ──
        DeployError::LinkDriverUnknown {
            machine,
            link_name,
            driver,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkDriverUnknown,
            stage: Stage::MeshDeploy,
            actual: Some(driver.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), link_name.clone(), driver.clone()],
        },
        DeployError::LinkMtuMissingOnFragmentingLink { machine, link_name } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkMtuMissingOnFragmentingLink,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), link_name.clone()],
        },
        DeployError::LinkMtuBelowDriverFloor {
            machine,
            link_name,
            driver,
            declared_mtu,
            driver_floor,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkMtuBelowDriverFloor,
            stage: Stage::MeshDeploy,
            actual: Some(declared_mtu.to_string()),
            expected: Some(vec![driver_floor.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                driver.clone(),
                declared_mtu.to_string(),
            ],
        },
        DeployError::LinkDriverClassMismatch(payload) => {
            let LinkDriverClassMismatchPayload {
                machine,
                link_name,
                driver,
                declared_class,
                expected_class: _,
                driver_candidates,
            } = payload.as_ref();
            // The candidates are DRIVERS of the class the link needs, so
            // what they replace — `actual` — is the driver. It used to be
            // the declared class, with the needed class in `expected`: a
            // consumer applying the fix wrote a driver name into the class
            // slot, and §3.2 forbids `expected` beside a candidate fix.
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployLinkDriverClassMismatch,
                stage: Stage::MeshDeploy,
                actual: Some(driver.clone()),
                expected: None,
                fix: Some(Fix::ReplaceOneOf {
                    candidates: driver_candidates.clone(),
                }),
                key_fragments: vec![
                    machine.clone(),
                    link_name.clone(),
                    driver.clone(),
                    declared_class.clone(),
                ],
            }
        }
        DeployError::LinkExpectedP99ExceedsMtu {
            machine,
            link_name,
            expected_p99_bytes,
            mtu_bytes,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkExpectedP99ExceedsMtu,
            stage: Stage::MeshDeploy,
            actual: Some(expected_p99_bytes.to_string()),
            expected: Some(vec![mtu_bytes.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                expected_p99_bytes.to_string(),
                mtu_bytes.to_string(),
            ],
        },
        DeployError::LinkBurstPpsMissingOnIsrDispatch { machine, link_name } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkBurstPpsMissingOnIsrDispatch,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), link_name.clone()],
        },
        DeployError::LinkBurstAbsorptionInsufficient {
            machine,
            link_name,
            pool_name,
            slot_count,
            burst_pps,
            tick_period_us,
            drain_per_second,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkBurstAbsorptionInsufficient,
            stage: Stage::MeshDeploy,
            // `actual` = declared burst rate; `expected` = computed
            // drain capacity. Both axes of the failed inequality ride
            // the wire payload so a downstream renderer can name the
            // shortfall. Per non_overlap_class: the concrete repair
            // value (raise slot_count to X / lower tick_period_us to Y
            // / switch dispatch) is author-domain — no closed
            // candidate set.
            actual: Some(burst_pps.to_string()),
            expected: Some(vec![drain_per_second.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                pool_name.clone(),
                slot_count.to_string(),
                burst_pps.to_string(),
                tick_period_us.to_string(),
            ],
        },
        DeployError::LinkRxDispatchWorkerTickOnHighBurst {
            machine,
            link_name,
            pool_name,
            slot_count,
            burst_pps,
            tick_period_us,
            arrivals_per_tick,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkRxDispatchWorkerTickOnHighBurst,
            stage: Stage::MeshDeploy,
            // `actual` = per-tick arrivals (the overrun rate);
            // `expected` = pool slot_count (the per-tick admission
            // ceiling). NeutralOrDeterministic: three repair axes
            // (switch dispatch mode / raise slot_count / lower
            // tick_period_us) are all author-domain choices.
            actual: Some(arrivals_per_tick.to_string()),
            expected: Some(vec![slot_count.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                pool_name.clone(),
                slot_count.to_string(),
                burst_pps.to_string(),
                tick_period_us.to_string(),
            ],
        },
        DeployError::LinkNotDeclaredInDeploy {
            link_name,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkNotDeclaredInDeploy,
            stage: Stage::MeshDeploy,
            actual: Some(link_name.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![link_name.clone()],
        },
        DeployError::LinkNotDeclaredInForge {
            machine,
            link_name,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkNotDeclaredInForge,
            stage: Stage::MeshDeploy,
            actual: Some(link_name.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), link_name.clone()],
        },
        DeployError::LinkEndpointNotExactlyOne {
            machine,
            link_name,
            written,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkEndpointNotExactlyOne,
            stage: Stage::MeshDeploy,
            // The two keys are the choice the entry has, so they are what was
            // expected; `listeners` is the one too many of an entry that
            // writes both, and an entry that writes neither has no `actual`.
            actual: match written {
                LinkEndpointsWritten::Neither => None,
                LinkEndpointsWritten::Both => Some("listeners".to_string()),
            },
            expected: Some(vec!["bind".to_string(), "listeners".to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                written.key().to_string(),
            ],
        },
        DeployError::LinkListenerNotBound {
            machine,
            link_name,
            listener,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkListenerNotBound,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), link_name.clone(), listener.clone()],
        },
        DeployError::LinkListenerNotDeclared {
            machine,
            link_name,
            listener,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployLinkListenerNotDeclared,
            stage: Stage::MeshDeploy,
            actual: Some(listener.clone()),
            expected: None,
            // A link that names no listener offers no name to write in this
            // one's place, and a choice of none is no fix.
            fix: (!candidates.is_empty()).then(|| Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), link_name.clone(), listener.clone()],
        },
        DeployError::StageCopyPolicyUnknown {
            machine,
            value,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStageCopyPolicyUnknown,
            stage: Stage::MeshDeploy,
            // `actual` = the offending value; closed-set candidates
            // ride `Fix::ReplaceOneOf` (StageCopyPolicy::ALL = {warn,
            // error, forbid}).
            actual: Some(value.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![machine.clone(), value.clone()],
        },
        DeployError::SessionArmingQuotaMissing { machine, link_name } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySessionArmingQuotaMissing,
            stage: Stage::MeshDeploy,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), link_name.clone()],
        },
        DeployError::AcceptRateConfigMissing {
            machine,
            link_name,
            missing_fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployAcceptRateConfigMissing,
            stage: Stage::MeshDeploy,
            actual: Some(missing_fields.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), link_name.clone(), missing_fields.clone()],
        },
        DeployError::SessionArmingFieldsOnNonArmingLink {
            machine,
            link_name,
            trust_class,
            offending_fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySessionArmingFieldsOnNonArmingLink,
            stage: Stage::MeshDeploy,
            actual: Some(trust_class.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                trust_class.clone(),
                offending_fields.clone(),
            ],
        },
        DeployError::StatelessAcceptRequiredOnUntrustedSource { machine, link_name } => {
            DiagnosticPayload {
                code: DiagnosticCode::MeshDeployStatelessAcceptRequiredOnUntrustedSource,
                stage: Stage::MeshDeploy,
                actual: None,
                expected: None,
                fix: None,
                key_fragments: vec![machine.clone(), link_name.clone()],
            }
        }
        DeployError::StatelessAcceptKeyRotationShorterThanLifetime {
            machine,
            link_name,
            key_rotation_s,
            cookie_lifetime_ms,
            rotation_ms,
            lifetime_doubled,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStatelessAcceptKeyRotationShorterThanLifetime,
            stage: Stage::MeshDeploy,
            // `actual` = rotation_ms (LHS); `expected` = lifetime_doubled (RHS).
            actual: Some(rotation_ms.to_string()),
            expected: Some(vec![lifetime_doubled.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                key_rotation_s.to_string(),
                cookie_lifetime_ms.to_string(),
            ],
        },
        DeployError::SessionArmingQuotaVsPeerTableInvariantViolated {
            machine,
            link_name,
            session_arming_quota,
            max_handshake_time_s,
            peer_table_capacity,
            product,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeploySessionArmingQuotaVsPeerTableInvariantViolated,
            stage: Stage::MeshDeploy,
            // `actual` = the violating product (LHS of the invariant);
            // `expected` = the table capacity (RHS bound the product
            // must not exceed). Two-axis repair (raise capacity OR
            // lower quota / handshake time) — fix: None signals
            // NeutralOrDeterministic, the bound is in `expected`.
            actual: Some(product.to_string()),
            expected: Some(vec![peer_table_capacity.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                session_arming_quota.to_string(),
                max_handshake_time_s.to_string(),
                peer_table_capacity.to_string(),
            ],
        },
        DeployError::StatelessAcceptExternNotWhitelisted {
            machine,
            link_name,
            extern_name,
            role,
            candidates,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshDeployStatelessAcceptExternNotWhitelisted,
            stage: Stage::MeshDeploy,
            actual: Some(extern_name.clone()),
            expected: None,
            // FixCarriesCandidates non_overlap_class — sorted-union
            // baseline + plugin symbols ride `Fix::ReplaceOneOf` so
            // authors get the canonical name set without the wire
            // payload iterating the full 101-symbol baseline.
            fix: Some(Fix::ReplaceOneOf {
                candidates: candidates.clone(),
            }),
            key_fragments: vec![
                machine.clone(),
                link_name.clone(),
                role.clone(),
                extern_name.clone(),
            ],
        },
        // ── §synth-5-N concurrent-count-exceeds-scheduler-slots ──
        DeployError::LinkConcurrentCountExceedsSchedulerSlots {
            machine,
            link_count,
            slot_count,
            tick_period_us,
            per_link_budget_us,
        } => DiagnosticPayload {
            code: DiagnosticCode::LinkConcurrentCountExceedsSchedulerSlots,
            stage: Stage::MeshDeploy,
            // `actual` = declared link count; `expected` = derived slot
            // ceiling (the bound link_count must not exceed). The
            // tick_period + per_link_budget inputs ride key_fragments
            // so a downstream renderer can reproduce the derivation.
            actual: Some(link_count.to_string()),
            expected: Some(vec![slot_count.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                link_count.to_string(),
                slot_count.to_string(),
                tick_period_us.to_string(),
                per_link_budget_us.to_string(),
            ],
        },
        // ── §synth-5-N per-link-budget-exceeds-tick-period ──
        DeployError::LinkPerLinkBudgetExceedsTickPeriod {
            machine,
            per_link_budget_us,
            tick_period_us,
        } => DiagnosticPayload {
            code: DiagnosticCode::LinkPerLinkBudgetExceedsTickPeriod,
            stage: Stage::MeshDeploy,
            // `actual` = the overshooting per_link_budget; `expected`
            // = the tick period bound. Two-axis repair (lower budget /
            // raise tick) — `fix: None` signals NeutralOrDeterministic.
            actual: Some(per_link_budget_us.to_string()),
            expected: Some(vec![tick_period_us.to_string()]),
            fix: None,
            key_fragments: vec![
                machine.clone(),
                per_link_budget_us.to_string(),
                tick_period_us.to_string(),
            ],
        },
        // ── EventSchema cross-
        //    machine EventSchema mismatch. No reason carries `actual`
        //    or `expected`: the record is located in the deploy file,
        //    and neither a schema's presence nor the field two schemas
        //    part on is a token that file holds (SCE_ERROR_CONTRACT.md
        //    §2.1 — a value not in the document is not an `actual`), so
        //    the message names them. `key_fragments` joins event + both
        //    machine names + reason tag (+ the field) so two distinct
        //    mismatches in the same build collapse to different
        //    `fnv1a:...` IDs.
        DeployError::EventSchemaMismatch {
            event_name,
            sender_machine,
            receiver_machine,
            reason,
        } => {
            let mut key_fragments = vec![
                event_name.clone(),
                sender_machine.clone(),
                receiver_machine.clone(),
            ];
            match reason {
                EventSchemaMismatchReason::NotOneSchema { divergence, .. } => {
                    let (tag, field, variant) = parting_key(divergence);
                    key_fragments.push(tag.to_string());
                    key_fragments.push(field);
                    key_fragments.extend(variant);
                }
                EventSchemaMismatchReason::SenderOnly => {
                    key_fragments.push("sender-only".to_string());
                }
                EventSchemaMismatchReason::ReceiverOnly => {
                    key_fragments.push("receiver-only".to_string());
                }
            }
            DiagnosticPayload {
                code: DiagnosticCode::MeshEventSchemaMismatch,
                stage: Stage::MeshDeploy,
                actual: None,
                expected: None,
                fix: None,
                key_fragments,
            }
        }
    }
}

/// What tells one parting of two schemas from another in a diagnostic's id: its
/// kind, the field it is at, a field inside a record a field holds by its path
/// (`terms.seats`, a union's case by its variant, `shape.circle.radius`), and
/// the enum variant or union case it names, if any.
fn parting_key(
    divergence: &crate::forge::schema_revision::Divergence,
) -> (&'static str, String, Option<String>) {
    use crate::forge::schema_revision::{Divergence, Inside, UnionDivergence};
    match divergence {
        Divergence::Redeclared { field, .. } => ("field-redeclared", field.clone(), None),
        Divergence::Missing { field, .. } => ("field-missing", field.clone(), None),
        Divergence::Enum {
            field, divergence, ..
        } => {
            let (tag, variant) = enum_parting_key(divergence);
            (tag, field.clone(), variant)
        }
        Divergence::Within { field, inside } => match inside.as_ref() {
            Inside::Lineage { .. } => ("record-lineage", field.clone(), None),
            Inside::Record { divergence, .. } => {
                let (tag, inner, variant) = parting_key(divergence);
                (tag, format!("{field}.{inner}"), variant)
            }
            Inside::Union(union) => match union {
                UnionDivergence::TagKey { .. } => ("union-tag-key", field.clone(), None),
                UnionDivergence::Tag(divergence) => {
                    let (tag, variant) = enum_parting_key(divergence);
                    (tag, field.clone(), variant)
                }
                UnionDivergence::CaseMoved { variant } => {
                    ("union-case-moved", field.clone(), Some(variant.clone()))
                }
                UnionDivergence::CaseRecord {
                    variant,
                    divergence,
                    ..
                } => {
                    let (tag, inner, inner_variant) = parting_key(divergence);
                    (tag, format!("{field}.{variant}.{inner}"), inner_variant)
                }
            },
        },
    }
}

/// [`parting_key`] of two enums: the kind of their parting and the variant it
/// names, if any.
fn enum_parting_key(
    divergence: &crate::forge::schema_revision::EnumDivergence,
) -> (&'static str, Option<String>) {
    use crate::forge::schema_revision::EnumDivergence;
    match divergence {
        EnumDivergence::Carrier => ("enum-carrier", None),
        EnumDivergence::Redeclared { variant } => ("variant-redeclared", Some(variant.clone())),
        EnumDivergence::Missing { variant, .. } => ("variant-missing", Some(variant.clone())),
    }
}

fn external_fields(e: &ExternalConfigError) -> DiagnosticPayload {
    match e {
        ExternalConfigError::Read { path, .. } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalRead,
            stage: Stage::MeshExternal,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![path.clone()],
        },
        ExternalConfigError::Parse { path, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalParse,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![path.clone(), reason.clone()],
        },
        ExternalConfigError::UnresolvedNames {
            machine,
            config_path,
            missing,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalUnresolvedNames,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), config_path.clone()];
                k.extend(missing.iter().map(|m| format!("{}:{}", m.kind, m.name)));
                k
            },
        },
        ExternalConfigError::AmbiguousEventGroup {
            machine,
            target,
            event_group,
            count,
            ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalAmbiguousEventGroup,
            stage: Stage::MeshExternal,
            actual: Some(count.to_string()),
            // Cardinality metadata: "exactly 1 match expected, got N".
            // The `1` is not a substitution candidate for `count` —
            // it describes the rule. No deterministic repair exists
            // (the author must re-author the event_group mapping), so
            // `fix` stays None and `expected` carries pure metadata,
            // which is exactly what the non-overlap contract allows.
            expected: Some(vec!["1".to_string()]),
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), event_group.clone()],
        },
        ExternalConfigError::EmptyEventGroup {
            machine,
            target,
            event_group,
            ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalEmptyEventGroup,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), event_group.clone()],
        },
        ExternalConfigError::NamedReferenceWithoutConfig {
            machine,
            device,
            target,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalNamedReferenceWithoutConfig,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), device.clone(), target.clone()],
        },
        ExternalConfigError::ReservedSomeipIdKeys {
            machine,
            target,
            transport,
            fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalReservedSomeipIdKeys,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            // Fully deterministic repair: the reserved keys were
            // listed by the producer, and the fix is always "remove
            // them" — never "rename" or "replace". The dotted path
            // names the binding precisely so consumers apply without
            // re-parsing the error message.
            fix: Some(Fix::RemoveFields {
                location: format!("machines.{machine}.bindings.{target}"),
                fields: fields.iter().map(|f| (*f).to_string()).collect(),
            }),
            key_fragments: {
                let mut k = vec![machine.clone(), target.clone(), transport.clone()];
                k.extend(fields.iter().map(|f| (*f).to_string()));
                k
            },
        },
        ExternalConfigError::SomeipFieldOnNonSomeipTransport {
            machine,
            target,
            transport,
            fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalSomeipFieldOnNonSomeipTransport,
            stage: Stage::MeshExternal,
            actual: Some(transport.clone()),
            // Single deterministic answer: the offending fields are
            // SOME/IP-specific, so the only repair that preserves them
            // is to switch the binding's transport to `someip`.
            expected: None,
            fix: Some(Fix::ReplaceWith {
                to: "someip".to_string(),
            }),
            key_fragments: {
                let mut k = vec![machine.clone(), target.clone(), transport.clone()];
                k.extend(fields.iter().map(|f| (*f).to_string()));
                k
            },
        },
        ExternalConfigError::ConflictingEventSchema {
            machine,
            target,
            flat_fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalConflictingEventSchema,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), target.clone()];
                k.extend(flat_fields.iter().map(|f| (*f).to_string()));
                k
            },
        },
        ExternalConfigError::ConflictingEventFieldKinds {
            machine,
            target,
            event,
            fields,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalConflictingEventFieldKinds,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone(), target.clone(), event.clone()];
                k.extend(fields.iter().cloned());
                k
            },
        },
        ExternalConfigError::EmptyEventEntry {
            machine,
            target,
            event,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshExternalEmptyEventEntry,
            stage: Stage::MeshExternal,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), target.clone(), event.clone()],
        },
    }
}

fn topology_fields(e: &TopologyError) -> DiagnosticPayload {
    match e {
        TopologyError::UnresolvedTargets { machine, targets } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyUnresolvedTargets,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![machine.clone()];
                k.extend(targets.iter().map(|t| t.as_str().to_string()));
                k
            },
        },
        TopologyError::MachineNotFound { machine, available } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyMachineNotFound,
            stage: Stage::MeshTopology,
            actual: Some(machine.clone()),
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: available.clone(),
            }),
            key_fragments: vec![machine.clone()],
        },
        TopologyError::ReceiverNotDeclared {
            sender,
            target,
            receiver,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyReceiverNotDeclared,
            stage: Stage::MeshTopology,
            actual: Some(receiver.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![
                sender.clone(),
                target.as_str().to_string(),
                receiver.clone(),
            ],
        },
        TopologyError::AbsoluteSourcePath { machine, path } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyAbsoluteSourcePath,
            stage: Stage::MeshTopology,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), path.clone()],
        },
        TopologyError::ReceiverSourceRead { machine, path, .. } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyReceiverSourceRead,
            stage: Stage::MeshTopology,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), path.clone()],
        },
        TopologyError::ReceiverSourceParse {
            machine,
            path,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyReceiverSourceParse,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), path.clone(), reason.clone()],
        },
        TopologyError::UncoveredEvents { sender, findings } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyUncoveredEvents,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![sender.clone()];
                for f in findings {
                    k.push(format!("{}:{}", f.target.as_str(), f.event));
                }
                k
            },
        },
        TopologyError::PatternCapabilityViolation { sender, violations } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyPatternCapabilityViolation,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![sender.clone()];
                k.extend(violations.iter().map(|v| v.to_string()));
                k
            },
        },
        TopologyError::MissingBindingField {
            machine,
            target,
            transport,
            field,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyMissingBindingField,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            // The binding path and the missing field are both known;
            // the fix is to add one attribute. Reuses the same Fix
            // variant as forge ValidationError::MissingAttribute so
            // consumers share one dispatch arm.
            fix: Some(Fix::AddAttribute {
                element: format!("machines.{machine}.bindings.{}", target.as_str()),
                attr: field.clone(),
            }),
            key_fragments: vec![
                machine.clone(),
                target.as_str().to_string(),
                transport.clone(),
                field.clone(),
            ],
        },
        TopologyError::InvalidBindingField {
            machine,
            target,
            transport,
            field,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyInvalidBindingField,
            stage: Stage::MeshTopology,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                target.as_str().to_string(),
                transport.clone(),
                field.clone(),
                reason.clone(),
            ],
        },
        TopologyError::BindingWithoutAuthenticator {
            machine,
            target,
            transport,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyBindingWithoutAuthenticator,
            stage: Stage::MeshTopology,
            actual: None,
            // The repair is to add one key, and which authenticator is the
            // deployment's choice among a closed set: the key is the fix, and
            // the values are named in the message.
            expected: None,
            fix: Some(Fix::AddAttribute {
                element: format!("machines.{machine}.bindings.{}", target.as_str()),
                attr: "authenticator".to_string(),
            }),
            key_fragments: vec![
                machine.clone(),
                target.as_str().to_string(),
                transport.clone(),
            ],
        },
        TopologyError::RequestOverOneWayBinding {
            machine,
            target,
            // The binding has one setting that makes it one-way, so the target names it.
            binding: _,
            state,
            invoke,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyRequestOverOneWayBinding,
            stage: Stage::MeshTopology,
            // The request refused, by the id it is told back by.
            actual: Some(invoke.clone()),
            // The question sent with `<send>`, or the peer bound so that it carries a request: two
            // repairs, neither offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                target.as_str().to_string(),
                state.clone(),
                invoke.clone(),
            ],
        },
        TopologyError::EventBindingUnused {
            machine,
            target,
            event,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyEventBindingUnused,
            stage: Stage::MeshTopology,
            actual: Some(event.clone()),
            expected: None,
            // The unused entry is a single known key under the
            // binding's `events:` map; removing it is the only
            // well-defined repair. (The alternative — "rename the
            // sender's <send event=...>" — lives elsewhere and is
            // not local to this binding.)
            fix: Some(Fix::RemoveFields {
                location: format!("machines.{machine}.bindings.{}.events", target.as_str()),
                fields: vec![event.clone()],
            }),
            key_fragments: vec![machine.clone(), target.as_str().to_string(), event.clone()],
        },
        TopologyError::OrderingCannotBeGuaranteed {
            machine,
            target,
            transport,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyOrderingCannotBeGuaranteed,
            stage: Stage::MeshTopology,
            actual: Some(transport.clone()),
            expected: None,
            // Two equally-valid repairs (switch transport OR drop the
            // ordering requirement). Neither is mechanically derivable
            // from this diagnostic alone — the author's intent decides.
            // Leaving `fix: None` keeps consumers from prescribing a
            // transport switch when the author may have meant to accept
            // arrival order.
            fix: None,
            key_fragments: vec![
                machine.clone(),
                target.as_str().to_string(),
                transport.clone(),
            ],
        },
        TopologyError::PoolParamNameMissing {
            machine,
            target,
            state,
            invoke_id,
            missing,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyPoolParamNameMissing,
            stage: Stage::MeshTopology,
            actual: Some(invoke_id.clone()),
            // Two equally-valid repairs (add the missing <param>(s) OR
            // drop the binding-level pool). Author intent decides;
            // leaving fix unstructured keeps consumers from prescribing
            // either automatically.
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![
                    machine.clone(),
                    target.as_str().to_string(),
                    state.clone(),
                    invoke_id.clone(),
                ];
                k.extend(missing.iter().cloned());
                k
            },
        },
        TopologyError::OpenMachineNamedLiterally {
            machine,
            state,
            target,
            written,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyOpenMachineNamedLiterally,
            stage: Stage::MeshTopology,
            actual: Some(target.as_str().to_string()),
            // The repair is a `targetexpr` whose value is an origin the
            // document received or kept, and which of the two it is, the
            // document's author knows.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                state.clone(),
                target.as_str().to_string(),
                written.clone(),
            ],
        },
        TopologyError::InstanceNamedLiterally {
            machine,
            state,
            address,
            written,
            required: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyOpenMachineNamedLiterally,
            stage: Stage::MeshTopology,
            actual: Some(address.clone()),
            // As above: whose origin it is, or that it is for nobody, the
            // document's author knows.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                state.clone(),
                address.clone(),
                written.clone(),
            ],
        },
        TopologyError::ReferenceOutOfReach {
            machine,
            state,
            target,
            field,
            peer: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::ValidationBlobReference,
            stage: Stage::MeshTopology,
            actual: Some(field.clone()),
            // Which of the two the deployment means, another binding or
            // another event, its author knows.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                state.clone(),
                target.clone(),
                field.clone(),
            ],
        },
        TopologyError::OriginPastBound {
            machine,
            open,
            store,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyOriginPastBound,
            stage: Stage::MeshTopology,
            actual: Some(store.holds.to_string()),
            expected: None,
            // The least bound that holds every address, which is what the place
            // is given.
            fix: Some(Fix::ReplaceWith {
                to: store.needs.to_string(),
            }),
            key_fragments: vec![
                machine.clone(),
                open.clone(),
                store.state.clone(),
                store.statement.clone(),
                store.written.clone(),
            ],
        },
        TopologyError::SubscriptionSourceUnbound {
            machine,
            source_target,
            available,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologySubscriptionSourceUnbound,
            stage: Stage::MeshTopology,
            actual: Some(source_target.clone()),
            // Candidate list rides `fix` alone; `expected` stays None
            // to preserve non-overlap. Same shape as MachineNotFound.
            expected: None,
            fix: Some(Fix::ReplaceOneOf {
                candidates: available.iter().map(|t| t.as_str().to_string()).collect(),
            }),
            key_fragments: vec![machine.clone(), source_target.clone()],
        },
        TopologyError::MachineLifetimeSubscriptionUnsupported {
            machine,
            source_target,
            event,
            transport,
            // Deliberately not projected onto the payload: the realised
            // set describes this build's registry, not the rejected
            // declaration, so it belongs in the prose the author reads
            // and not in the structured fields a tool keys on.
            realised_transports: _,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshTopologyMachineLifetimeSubscriptionUnsupported,
            stage: Stage::MeshTopology,
            actual: Some(transport.clone()),
            // Two equally-valid repairs (change transport OR drop the
            // subscription). Neither is mechanically derivable from
            // this diagnostic alone — author intent decides, same
            // shape as OrderingCannotBeGuaranteed.
            expected: None,
            fix: None,
            key_fragments: vec![
                machine.clone(),
                source_target.as_str().to_string(),
                event.clone(),
                transport.clone(),
            ],
        },
    }
}

fn codegen_fields(e: &CodegenError) -> DiagnosticPayload {
    match e {
        CodegenError::UnsupportedLanguage(lang) => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenUnsupportedLanguage,
            stage: Stage::MeshCodegen,
            actual: Some(lang.clone()),
            expected: None,
            // The backends with a mesh emitter, read from the emitter
            // table itself so a backend gaining one is offered here with
            // no second edit; the structured list lets consumers decide
            // without regexing the message.
            fix: Some(Fix::ReplaceOneOf {
                candidates: super::codegen::mesh_backend_languages()
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            }),
            key_fragments: vec![lang.clone()],
        },
        CodegenError::UnsupportedTransport {
            transport,
            target,
            served,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenUnsupportedTransport,
            stage: Stage::MeshCodegen,
            actual: Some(transport.clone()),
            expected: None,
            // What the asked core carries lives in a single registry
            // (`mesh::transport::implemented_names_served_by`). The repair
            // path is authoritative; consumers don't parse error prose.
            fix: Some(Fix::ReplaceOneOf {
                candidates: super::transport::implemented_names_served_by(*served)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            }),
            key_fragments: vec![transport.clone(), target.as_str().to_string()],
        },
        CodegenError::TemplateRead { path, .. } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenTemplateRead,
            stage: Stage::MeshCodegen,
            actual: Some(path.clone()),
            expected: None,
            fix: None,
            key_fragments: vec![path.clone()],
        },
        CodegenError::TemplateRender(detail) => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenTemplateRender,
            stage: Stage::MeshCodegen,
            actual: None,
            expected: None,
            fix: None,
            key_fragments: vec![detail.clone()],
        },
        CodegenError::EventNameCollision {
            target,
            suffix,
            events,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenEventNameCollision,
            stage: Stage::MeshCodegen,
            actual: Some(suffix.clone()),
            expected: None,
            fix: None,
            key_fragments: {
                let mut k = vec![target.as_str().to_string(), suffix.clone()];
                k.extend(events.iter().cloned());
                k
            },
        },
        CodegenError::PoolWithRpcClientUnsupported { machine, kind } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenPoolWithRpcClientUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Two equally-valid repairs (drop the RPC client site(s)
            // OR reduce `server.instances:` to a single entry).
            // Neither is mechanically derivable from this diagnostic
            // alone — the author's intent decides. Same shape as
            // `MeshTopologyOrderingCannotBeGuaranteed`. The kind
            // discriminator is keyed so diagnostics from the two
            // correlation surfaces stay distinguishable in golden
            // snapshots + downstream tooling.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), rpc_client_kind_tag(kind).to_string()],
        },
        CodegenError::HostCoreUnsupported { machine, feature } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenHostCoreUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Two repairs — another backend, or drop the feature — and
            // which is right depends on what the machine is for, so
            // neither is offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), feature.tag().to_string()],
        },
        CodegenError::CppRouterUnsupported { machine, feature } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenCppRouterUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Two repairs — a host-core backend, or the other side of the
            // binding — and which is right depends on what the machine is
            // for, so neither is offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), feature.tag().to_string()],
        },
        CodegenError::KeyedPoolUnsupported { machine, backend } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenKeyedPoolUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Two repairs, as for HostCoreUnsupported: another backend, or a
            // machine that is one session. Neither is offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone()],
        },
        CodegenError::BoundedKeyedPoolUnsupported {
            machine,
            backend,
            part,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenKeyedPoolUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Two repairs, as for KeyedPoolUnsupported: the host core's pool, or
            // a deployment without the part. Neither is offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone(), part.tag().to_string()],
        },
        CodegenError::DurableReceiptUnsupported { machine, backend } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenDurableReceiptUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Another backend, or a deployment that keeps nothing durable: neither is
            // offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone()],
        },
        CodegenError::OpenInstancesUnsupported { machine, backend } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenOpenInstancesUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Another backend, or a deployment whose machines each run once: neither is
            // offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone()],
        },
        CodegenError::PersonProofUnsupported { machine, backend } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenPersonProofUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Another backend, or a deployment that takes an instance for nobody: neither is
            // offered as the fix.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone()],
        },
        CodegenError::PersistenceWithoutSavedState { machine } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenPersistenceWithoutSavedState,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // A document that saves, or no `persistence:`: which depends on the document.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone()],
        },
        CodegenError::JournalReadRefused {
            machine,
            journal,
            reason,
            ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenJournalReadRefused,
            stage: Stage::MeshCodegen,
            // The stream as the read names it.
            actual: Some(journal.clone()),
            // Follow the stream, read another, or widen the union: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), journal.clone(), reason.clone()],
        },
        CodegenError::JournalMismatch {
            machine, reason, ..
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenJournalMismatch,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // The document or the deployment changed: which is the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        CodegenError::PrincipalUnproved { machine, reason } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenPrincipalUnproved,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Bind the machine where a person is proved, or read none: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), reason.clone()],
        },
        CodegenError::SubscriptionsUnsupported {
            machine,
            backend,
            role,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenSubscriptionsUnsupported,
            stage: Stage::MeshCodegen,
            actual: Some(machine.clone()),
            // Another backend, or another deployment: the author's to choose.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), backend.clone(), role.tag().to_string()],
        },
        CodegenError::SubscribedValueUnserved {
            machine,
            value,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenSubscriptionsUnsupported,
            stage: Stage::MeshCodegen,
            // The value as the deployment names it.
            actual: Some(value.clone()),
            // Publish another value, or remove the entry: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), value.clone(), reason.clone()],
        },
        CodegenError::ServerUnsupported {
            server,
            machine,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenServerUnsupported,
            stage: Stage::MeshCodegen,
            // The machine as the server names it.
            actual: Some(machine.clone()),
            // The document written otherwise, or the machine served by a
            // program of the author's own: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![server.clone(), machine.clone(), reason.clone()],
        },
        CodegenError::SubscribableMismatch {
            machine,
            value,
            reason,
        } => DiagnosticPayload {
            code: DiagnosticCode::MeshCodegenSubscribableMismatch,
            stage: Stage::MeshCodegen,
            // The value as the deployment names it.
            actual: Some(value.clone()),
            // The entry or the document written otherwise: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), value.clone(), reason.clone()],
        },
        CodegenError::ParameterizedViewSubscribed {
            machine,
            value,
            view,
        } => DiagnosticPayload {
            code: DiagnosticCode::ViewParameterizedViewSubscribed,
            stage: Stage::MeshCodegen,
            // The value as the deployment names it.
            actual: Some(value.clone()),
            // Remove the entry or hold another view: the author's.
            expected: None,
            fix: None,
            key_fragments: vec![machine.clone(), value.clone(), view.clone()],
        },
        CodegenError::SubscribableCursorsExceedBody(payload) => {
            let SubscribableCursorsExceedBodyPayload {
                machine,
                value,
                audience,
                binding,
                reason,
            } = payload.as_ref();
            DiagnosticPayload {
                code: DiagnosticCode::MeshCodegenSubscribableCursorsExceedBody,
                stage: Stage::MeshCodegen,
                actual: Some(binding.clone()),
                // A larger body, fewer subscriptions or a smaller key: the
                // deployment's or the document's to choose.
                expected: None,
                fix: None,
                key_fragments: vec![
                    machine.clone(),
                    value.clone(),
                    audience.clone(),
                    binding.clone(),
                    reason.clone(),
                ],
            }
        }
    }
}

/// Stable short tag for the [`RpcClientKind`] arm, fed into the
/// diagnostic's `key_fragments` so `fnv1a:...` identity differs
/// between the two rejection shapes. Tags stay ASCII-only and are
/// never rendered to users — the human message reads `kind` via
/// its [`Display`](std::fmt::Display) impl.
fn rpc_client_kind_tag(kind: &RpcClientKind) -> &'static str {
    match kind {
        RpcClientKind::MeshRpc => "mesh_rpc",
        RpcClientKind::SomeipRpcRequest => "someip_rpc_request",
    }
}

impl ToDiagnostics for MeshError {
    fn exit_code(&self) -> i32 {
        MeshError::exit_code(self)
    }

    fn to_diagnostics(&self) -> Vec<Diagnostic> {
        vec![self.to_single_diagnostic()]
    }
}

impl SingleDiagnostic for MeshError {
    fn diagnostic_payload(&self) -> DiagnosticPayload {
        match self {
            MeshError::Deploy(e) => deploy_fields(e.as_ref()),
            MeshError::External(e) => external_fields(e),
            MeshError::Topology(e) => topology_fields(e.as_ref()),
            MeshError::Codegen(e) => codegen_fields(e),
            MeshError::Io { path, .. } => DiagnosticPayload {
                code: DiagnosticCode::MeshIo,
                stage: Stage::Io,
                actual: None,
                expected: None,
                fix: None,
                key_fragments: vec![path.display().to_string()],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    //! The records of this family, pinned beside its error: the tables of
    //! `forge::diagnostic` hold those of the families raised there and name this
    //! one as raised above them (docs/adr/0245, D4).

    use super::*;
    use crate::forge::diagnostic_records::{hold_family, Golden};

    /// Shared golden table for first-party `MeshError` cases. See
    /// `forge_golden_entries` of `forge::diagnostic` for the rationale; same shape.
    fn mesh_golden_entries() -> Vec<(&'static str, MeshError, &'static str)> {
        use crate::communication_pattern::CommunicationPattern;
        use crate::communication_pattern::TransportCapability;
        use crate::mesh::error::{
            ChildEntryFault, CodegenError, DeployError, ExternalConfigError, LinkEndpointsWritten,
            MeshError, ParentChain, RpcClientKind, TopologyError, UnresolvedName,
        };
        use crate::mesh::pattern::PatternViolation;
        use crate::mesh::target::TargetId;
        use crate::mesh::topology::EventCoverageWarning;
        vec![
            (
                "mesh/deploy-read",
                DeployError::ReadFile {
                    path: "deploy.yaml".into(),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:bb3b4a7b769b5da5","code":"mesh/deploy-read","stage":"mesh-deploy","message":"cannot read deploy config 'deploy.yaml': entity not found","actual":"deploy.yaml"}"#,
            ),
            (
                "mesh/deploy-parse",
                DeployError::Yaml {
                    message: "line 3: unexpected token".into(),
                    at: None,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:e4569cf099b99bad","code":"mesh/deploy-parse","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"deploy.yaml parse error: line 3: unexpected token"}"#,
            ),
            (
                "mesh/deploy-unsupported-version",
                DeployError::UnsupportedVersion {
                    found: "99".into(),
                    supported: vec!["1"],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:1ca45c4f97a6bbad","code":"mesh/deploy-unsupported-version","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"deploy.yaml version '99' is not supported. Supported: 1. Update sce-codegen or change the `version:` field.","actual":"99","fix":{"kind":"replace_one_of","candidates":["1"]}}"#,
            ),
            (
                "mesh/deploy-duplicate-machine",
                DeployError::DuplicateMachine {
                    machine: "motor".into(),
                    devices: vec!["ecu_a".into(), "ecu_b".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2696f6f9c7da22b8","code":"mesh/deploy-duplicate-machine","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'motor' is declared on multiple devices: ecu_a, ecu_b. Machine names must be globally unique across the deployment.","actual":"motor"}"#,
            ),
            (
                "mesh/deploy-child-entry-shape",
                DeployError::ChildEntryShape {
                    machine: "list".into(),
                    fault: ChildEntryFault::ProcessSection("platform"),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a9723a07eed593e0","code":"mesh/deploy-child-entry-shape","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list': a child session (`invoked_by:`) runs in its parent's process, so `platform:` is its parent's to declare; remove it from the child","actual":"list","fix":{"kind":"remove_fields","location":"topology.*.machines.list","fields":["platform"]}}"#,
            ),
            (
                "mesh/deploy-child-unknown-parent",
                DeployError::ChildUnknownParent {
                    machine: "list".into(),
                    parent: "planer".into(),
                    chain: ParentChain::default(),
                    candidates: vec!["planner".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:504845498570c5b8","code":"mesh/deploy-child-unknown-parent","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list': `invoked_by.machine` names 'planer', which is no machine of its device. A child session's parent is a machine of the same device, and its chain of parents ends at a machine with a `source:`.","actual":"planer","fix":{"kind":"replace_one_of","candidates":["planner"]}}"#,
            ),
            (
                "mesh/deploy-child-duplicate-site",
                DeployError::ChildDuplicateSite {
                    first: "alice".into(),
                    second: "bob".into(),
                    parent: "planner".into(),
                    invoke: "list".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2079381fb66f2391","code":"mesh/deploy-child-duplicate-site","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machines 'alice' and 'bob' both name `invoked_by: {machine: planner, invoke: list}`. One `<invoke>` site is one machine; remove one of the two entries.","actual":"bob"}"#,
            ),
            (
                "mesh/deploy-child-pooled-parent",
                DeployError::ChildPooledParent {
                    machine: "list".into(),
                    parent: "server".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:41a4c3622aa92256","code":"mesh/deploy-child-pooled-parent","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list': its parent 'server' is a pool of sessions (`server.instances:` or `sessions:`), whose sessions would each start a child under the one name 'list'. A child of a pooled machine cannot be given a name of its own on the network.","actual":"list"}"#,
            ),
            (
                "mesh/deploy-child-partitioned",
                DeployError::ChildPartitioned {
                    machine: "list".into(),
                    partition: "worker".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:1e76c3ae625ed96c","code":"mesh/deploy-child-partitioned","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list' is a child session (`invoked_by:`), and partition 'worker' places it. A child that talks to its peers runs in its parent's process; placing it in another partition is not supported.","actual":"list"}"#,
            ),
            (
                "mesh/deploy-child-unknown-invoke",
                DeployError::ChildUnknownInvoke {
                    machine: "list".into(),
                    parent: "planner".into(),
                    invoke: "lst".into(),
                    candidates: vec!["list".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:8df3392395b56d28","code":"mesh/deploy-child-unknown-invoke","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list': `invoked_by.invoke` names 'lst', and the document of 'planner' has no `<invoke>` of type scxml with that id.","actual":"lst","fix":{"kind":"replace_one_of","candidates":["list"]}}"#,
            ),
            (
                "mesh/deploy-child-generated-id",
                DeployError::ChildGeneratedId {
                    machine: "list".into(),
                    parent: "planner".into(),
                    invoke: "_invoke_0".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2ff5ad83f70f4a59","code":"mesh/deploy-child-generated-id","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'list': `invoked_by` names the `<invoke>` '_invoke_0' of 'planner', which has no literal `id`. Give the `<invoke>` an `id` and name it.","actual":"_invoke_0"}"#,
            ),
            (
                "mesh/deploy-child-undeclared",
                DeployError::ChildUndeclared {
                    parent: "planner".into(),
                    invoke: "list".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ac71a196e65bc0fe","code":"mesh/deploy-child-undeclared","stage":"mesh-deploy","spec":"SCE Mesh §21","message":"machine 'planner': the child its `<invoke>` 'list' starts talks to Mesh peers, and no machine entry names it. Declare it under `machines:` with `invoked_by: {machine: planner, invoke: list}` and the bindings it sends over.","actual":"list"}"#,
            ),
            (
                "mesh/deploy-invalid-ordering-timings",
                DeployError::InvalidOrderingTimings {
                    machine: "brake".into(),
                    reason: "tick_period_ms (100) must be strictly less than gap_timeout_ms (100) so a missed sequence is detected within `gap_timeout + tick_period`".into(),
                }
                .into(),
                // Hash placeholder — will be replaced with the runtime-
                // observed value on first failure of the byte-stability
                // assertion. The shape is what's pinned here.
                r#"{"v":1,"id":"fnv1a:8dedacb2b46600f4","code":"mesh/deploy-invalid-ordering-timings","stage":"mesh-deploy","spec":"SCE Mesh §10.6","message":"machine 'brake': invalid `ordering:` section in deploy.yaml — tick_period_ms (100) must be strictly less than gap_timeout_ms (100) so a missed sequence is detected within `gap_timeout + tick_period`. Either fix the values or omit the section entirely to accept the defaults.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-invalid-dedup-window",
                DeployError::InvalidDedupWindow {
                    machine: "brake".into(),
                    reason: "window_size must be greater than zero — a zero-length window admits every duplicate, which is not a narrow filter but no filter. Omit the `dedup:` section to take the default of 256 entries.".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:e3f14d59a0d51e88","code":"mesh/deploy-invalid-dedup-window","stage":"mesh-deploy","spec":"SCE Mesh §10.5","message":"machine 'brake': invalid `dedup:` section in deploy.yaml — window_size must be greater than zero — a zero-length window admits every duplicate, which is not a narrow filter but no filter. Omit the `dedup:` section to take the default of 256 entries.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-delivery-conflict",
                DeployError::DeliveryConflict {
                    machine: "list".into(),
                    target: "#people".into(),
                    reason: "binding `#people` declares `ordering: required` beside `delivery: causal`. A causal route delivers each change once and in causal order by its vectors, which subsumes per-source ordering; remove `ordering:` from the binding.".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f2c3b40874b3959f","code":"mesh/deploy-delivery-conflict","stage":"mesh-deploy","spec":"SCE Mesh §10.12","message":"machine 'list': binding `#people` declares `ordering: required` beside `delivery: causal`. A causal route delivers each change once and in causal order by its vectors, which subsumes per-source ordering; remove `ordering:` from the binding.","actual":"list"}"#,
            ),
            (
                "mesh/deploy-invalid-custom-tcp-socket",
                DeployError::InvalidCustomTcpSocket {
                    device: "ecu1".into(),
                    reason: "backlog (0) must be at least 1 — omit the field to take the default rather than declaring a value that disables it".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c3ab6607263bd89f","code":"mesh/deploy-invalid-custom-tcp-socket","stage":"mesh-deploy","spec":"SCE Mesh §16.8.3","message":"device 'ecu1': invalid `transports.custom_tcp:` socket setting — backlog (0) must be at least 1 — omit the field to take the default rather than declaring a value that disables it","actual":"ecu1"}"#,
            ),
            (
                "mesh/deploy-invalid-dds-qos",
                DeployError::InvalidDdsQos {
                    device: "ecu1".into(),
                    reason: "partition must not be empty — the empty string is the default partition, so declaring it changes nothing; omit the field instead".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:920c01994d026981","code":"mesh/deploy-invalid-dds-qos","stage":"mesh-deploy","spec":"SCE Mesh §8.2","message":"device 'ecu1': invalid `transports.dds.qos:` setting — partition must not be empty — the empty string is the default partition, so declaring it changes nothing; omit the field instead","actual":"ecu1"}"#,
            ),
            (
                "mesh/deploy-invalid-liveliness",
                DeployError::InvalidLiveliness {
                    machine: "brake".into(),
                    reason: "lease_ms (50) must be >= 100 ms — values below this floor race Zenoh's own keepalive and generate spurious DELETE/PUT churn".into(),
                }
                .into(),
                // Hash placeholder — will be replaced with the runtime-
                // observed value on first failure of the byte-stability
                // assertion. The shape is what's pinned here.
                r#"{"v":1,"id":"fnv1a:45153e0eac48ec1b","code":"mesh/deploy-invalid-liveliness","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"machine 'brake': invalid `liveliness:` section in deploy.yaml — lease_ms (50) must be >= 100 ms — values below this floor race Zenoh's own keepalive and generate spurious DELETE/PUT churn. Either fix the value or omit the section entirely to disable liveliness.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-invalid-server-response-deadline",
                DeployError::InvalidServerResponseDeadline {
                    machine: "motor".into(),
                    reason: "response_deadline_ms (5) must be >= 10 ms — values below this floor race typical engine macrostep latency and would expire every inbound request before the engine can respond".into(),
                }
                .into(),
                // Hash placeholder — the byte-stability assertion patches
                // it on first run. Shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:57355b72c52cc9ad","code":"mesh/deploy-invalid-server-response-deadline","stage":"mesh-deploy","spec":"SCE Mesh §9.5","message":"machine 'motor': invalid `server.response_deadline_ms` in deploy.yaml — response_deadline_ms (5) must be >= 10 ms — values below this floor race typical engine macrostep latency and would expire every inbound request before the engine can respond. Either fix the value or omit the knob entirely to disable the server deadline.","actual":"motor"}"#,
            ),
            (
                "mesh/deploy-invalid-outbound-buffer",
                DeployError::InvalidOutboundBuffer {
                    machine: "brake".into(),
                    reason: "max_pending_per_target (0) must be >= 1 — a zero-capacity buffer cannot hold any envelope, which is indistinguishable from the pre-§10.10 silent-drop behaviour; omit the section entirely to opt out of buffering instead".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:a62483a5bfc65457","code":"mesh/deploy-invalid-outbound-buffer","stage":"mesh-deploy","spec":"SCE Mesh §10.10","message":"machine 'brake': invalid `outbound_buffer:` section in deploy.yaml — max_pending_per_target (0) must be >= 1 — a zero-capacity buffer cannot hold any envelope, which is indistinguishable from the pre-§10.10 silent-drop behaviour; omit the section entirely to opt out of buffering instead. Either correct the section or omit it entirely to opt out of §10.10 buffering.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-invalid-sessions",
                DeployError::InvalidSessions {
                    machine: "rooms".into(),
                    reason: "`key_from` is 'room', which is neither `client` nor `data.<field>` naming one top-level field of a request's data (a letter or `_`, then letters, digits or `_`)".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6da513c942580141","code":"mesh/deploy-invalid-sessions","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'rooms': invalid `sessions:` section in deploy.yaml — `key_from` is 'room', which is neither `client` nor `data.<field>` naming one top-level field of a request's data (a letter or `_`, then letters, digits or `_`).","actual":"rooms"}"#,
            ),
            (
                "mesh/deploy-invalid-instances",
                DeployError::InvalidInstances {
                    machine: "phone".into(),
                    reason: "the machine also declares `sessions:`, and a pool of open machines would be several masters of one key, which the lease and fence of a keyed pool choose one of".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c0d6f7f257a9845b","code":"mesh/deploy-invalid-instances","stage":"mesh-deploy","spec":"ADR 0113 D7","message":"machine 'phone': `instances: open` in deploy.yaml cannot be kept — the machine also declares `sessions:`, and a pool of open machines would be several masters of one key, which the lease and fence of a keyed pool choose one of.","actual":"open"}"#,
            ),
            (
                "mesh/deploy-invalid-members",
                DeployError::InvalidMembers {
                    machine: "phone".into(),
                    field: Some("provisional_ms"),
                    reason: "`provisional_ms` (90000) is longer than `lease_ms` (60000), and a member no session kept yet is held no longer than one a session kept".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:8f80acff0f95faea","code":"mesh/deploy-invalid-members","stage":"mesh-deploy","spec":"ADR 0113 D4","message":"machine 'phone': `members:` in deploy.yaml cannot be kept — `provisional_ms` (90000) is longer than `lease_ms` (60000), and a member no session kept yet is held no longer than one a session kept."}"#,
            ),
            (
                "mesh/deploy-invalid-journal",
                DeployError::InvalidJournal {
                    at: crate::mesh::error::JournalDeclaration::Follows {
                        machine: "rooms".into(),
                        followed: Some("rooms".into()),
                    },
                    reason: "the machine follows itself, and its own entries were taken in as they were said, so each would take effect twice".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f528268f2ef08ba9","code":"mesh/deploy-invalid-journal","stage":"mesh-deploy","spec":"ADR 0114 D4","message":"machine 'rooms': `follows:` in deploy.yaml cannot be kept — the machine follows itself, and its own entries were taken in as they were said, so each would take effect twice.","actual":"rooms"}"#,
            ),
            (
                "mesh/deploy-invalid-subscribable",
                DeployError::InvalidSubscribable {
                    machine: "rooms".into(),
                    at: crate::mesh::error::SubscribableAt::Audience {
                        value: "board".into(),
                        machine: "tablet".into(),
                    },
                    reason: "no binding of each side joins the two machines: an instance subscribes on the binding it dials, and the server answers on its own".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2184ad5f8a8d433c","code":"mesh/deploy-invalid-subscribable","stage":"mesh-deploy","spec":"ADR 0152 D1","message":"machine 'rooms': the machine 'tablet' in the audience of `subscribable:` entry 'board' in deploy.yaml cannot be kept — no binding of each side joins the two machines: an instance subscribes on the binding it dials, and the server answers on its own.","actual":"tablet"}"#,
            ),
            (
                "view/readable-mismatch",
                DeployError::ReadableMismatch {
                    machine: "inventory".into(),
                    at: crate::mesh::error::ReadableAt::Entry {
                        value: "assets".into(),
                    },
                    reason: "'assets' is no variable of the machine's document that holds a view".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:fbf08aaeb4ba978e","code":"view/readable-mismatch","stage":"mesh-deploy","spec":"ADR 0194 D7","message":"machine 'inventory': `readable:` entry 'assets' in deploy.yaml cannot be kept — 'assets' is no variable of the machine's document that holds a view (docs/adr/0194, D7).","actual":"assets"}"#,
            ),
            (
                "mesh/deploy-invalid-server",
                DeployError::InvalidServer(Box::new(crate::mesh::error::InvalidServerPayload {
                    device: "host".into(),
                    server: "desk".into(),
                    keys: vec!["lease".into(), "renew_every_ms".into()],
                    value: None,
                    reason: "it is 5000, and a lease that lasts 5000 ms is over before it is renewed".into(),
                }))
                .into(),
                r#"{"v":1,"id":"fnv1a:b8fe1f38f11011a0","code":"mesh/deploy-invalid-server","stage":"mesh-deploy","spec":"ADR 0238 D1","message":"server 'desk' of device 'host': its `lease.renew_every_ms:` in deploy.yaml cannot be kept — it is 5000, and a lease that lasts 5000 ms is over before it is renewed."}"#,
            ),
            (
                "mesh/deploy-invalid-server",
                DeployError::InvalidServer(Box::new(crate::mesh::error::InvalidServerPayload {
                    device: "host".into(),
                    server: "desk".into(),
                    keys: vec!["machines".into()],
                    value: Some("clock".into()),
                    reason: "'clock' is no keyed pool (`sessions:`), which is what a server serves; a machine that is one session declares `sessions: { key_from: none }`".into(),
                }))
                .into(),
                r#"{"v":1,"id":"fnv1a:c08f1290f67de855","code":"mesh/deploy-invalid-server","stage":"mesh-deploy","spec":"ADR 0238 D1","message":"server 'desk' of device 'host': 'clock' of its `machines:` in deploy.yaml cannot be kept — 'clock' is no keyed pool (`sessions:`), which is what a server serves; a machine that is one session declares `sessions: { key_from: none }`.","actual":"clock"}"#,
            ),
            (
                "mesh/deploy-subscribable-audience-not-open",
                DeployError::SubscribableAudienceNotOpen {
                    machine: "rooms".into(),
                    value: "board".into(),
                    audience: "clock".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2324e5f55a839c2c","code":"mesh/deploy-subscribable-audience-not-open","stage":"mesh-deploy","spec":"ADR 0152 D1","message":"machine 'rooms': `subscribable:` entry 'board' names 'clock' in its audience, which is not an open machine (`instances: open`): a subscriber is an instance of an open machine, which the server knows only as it arrives (docs/adr/0152, D1).","actual":"clock"}"#,
            ),
            (
                "mesh/deploy-subscribable-unsigned",
                DeployError::SubscribableUnsigned(Box::new(
                    crate::mesh::error::SubscribableUnsignedPayload {
                        machine: "phone".into(),
                        binding: "#rooms".into(),
                        field: "verify",
                        publisher: "rooms".into(),
                        value: "board".into(),
                        reason: "it names no `verify:`, the key the client verifies the server's responses by".into(),
                    },
                ))
                .into(),
                r#"{"v":1,"id":"fnv1a:56fc9790893d6862","code":"mesh/deploy-subscribable-unsigned","stage":"mesh-deploy","spec":"ADR 0152 D3","message":"machine 'phone': binding '#rooms' in deploy.yaml carries the subscriptions to `subscribable:` entry 'board' of machine 'rooms', and it names no `verify:`, the key the client verifies the server's responses by: a subscription's cursors travel in a request body the client signs, and what is owed to it in a response the server signs and the client verifies (docs/adr/0152, D3 and D9)."}"#,
            ),
            (
                "mesh/deploy-subscribable-not-durable",
                DeployError::SubscribableNotDurable {
                    machine: "rooms".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6ba88002a32740e8","code":"mesh/deploy-subscribable-not-durable","stage":"mesh-deploy","spec":"ADR 0152 D9","message":"machine 'rooms': `subscribable:` in deploy.yaml needs the machine's sessions kept by a durable session store, whose write that keeps a session's checkpoint keeps its values' changelogs, and the machine declares no `sessions:`, so it is no keyed pool (docs/adr/0152, D9). Declare `sessions:` on it, or remove `subscribable:`."}"#,
            ),
            (
                "mesh/deploy-invalid-receipt",
                DeployError::InvalidReceipt {
                    machine: "calendar".into(),
                    reason: "`window` is 0, and a durable binding holds at least one envelope unacknowledged".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a063b8d08036464f","code":"mesh/deploy-invalid-receipt","stage":"mesh-deploy","spec":"SCE Mesh §10.11","message":"machine 'calendar': invalid `receipt:` section in deploy.yaml — `window` is 0, and a durable binding holds at least one envelope unacknowledged.","actual":"calendar"}"#,
            ),
            (
                "mesh/deploy-receipt-without-persistence",
                DeployError::ReceiptWithoutPersistence {
                    machine: "calendar".into(),
                    target: "#phone".into(),
                    missing: "phone".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c696c565962a15c1","code":"mesh/deploy-receipt-without-persistence","stage":"mesh-deploy","spec":"SCE Mesh §10.11","message":"machine 'calendar': binding '#phone' declares `receipt: durable`, which needs both machines it joins checkpointed, and machine 'phone' is not: it declares no `persistence: checkpoint`, is no keyed pool, and is held in the tree of no machine that is. Declare `persistence: checkpoint` on 'phone', or remove `receipt: durable`.","actual":"phone"}"#,
            ),
            (
                "mesh/deploy-invalid-store-binding",
                DeployError::InvalidStoreBinding {
                    machine: "rooms".into(),
                    target: "#guest".into(),
                    key: Some("receipt"),
                    reason: "`receipt:` is not read on a store binding, since its receipt is the store's, durable by construction: an envelope is appended by the write that keeps the checkpoint that sent it, and taken in once by the session it names".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2e74161f612cafa9","code":"mesh/deploy-invalid-store-binding","stage":"mesh-deploy","spec":"ADR 0182 D1","message":"machine 'rooms': binding '#guest' on transport `store` cannot be kept — `receipt:` is not read on a store binding, since its receipt is the store's, durable by construction: an envelope is appended by the write that keeps the checkpoint that sent it, and taken in once by the session it names."}"#,
            ),
            (
                "mesh/deploy-invalid-http-api-binding",
                DeployError::InvalidHttpApiBinding {
                    machine: "steward".into(),
                    target: "#phone".into(),
                    key: None,
                    reason: "it names 'phone', a machine of the deployment, and its peer is a client that is not SCE's; join two machines by `https`, `wss` or `store`".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:8b0d896ba8a58f53","code":"mesh/deploy-invalid-http-api-binding","stage":"mesh-deploy","spec":"ADR 0238 D4","message":"machine 'steward': binding '#phone' on transport `http_api` cannot be served — it names 'phone', a machine of the deployment, and its peer is a client that is not SCE's; join two machines by `https`, `wss` or `store`."}"#,
            ),
            (
                "mesh/deploy-deadline-on-one-way-binding",
                DeployError::DeadlineOnOneWayBinding {
                    machine: "phone_list".into(),
                    target: "#people".into(),
                    binding: crate::mesh::error::OneWayBinding::CausalGroup,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a1df6d99547f1260","code":"mesh/deploy-deadline-on-one-way-binding","stage":"mesh-deploy","spec":"ADR 0182 D5","message":"machine 'phone_list': binding '#people' (delivery: causal) declares `deadline_ms:`, which bounds a request that waits for its reply, and the binding carries one-way sends and holds none: every member of the group is delivered what is sent to it, and none of them is the one that answers. Remove `deadline_ms:` from it, or bind '#people' without `delivery: causal`, as the one machine that answers.","actual":"deadline_ms","fix":{"kind":"remove_fields","location":"topology.*.machines.phone_list.bindings.#people","fields":["deadline_ms"]}}"#,
            ),
            (
                "mesh/deploy-sessions-key-not-in-request",
                DeployError::SessionKeyNotInRequest {
                    machine: "rooms".into(),
                    field: "room".into(),
                    fault: crate::mesh::error::SessionKeyFault::NoField {
                        event: "service.request.join".into(),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:28e78c52e22db9cc","code":"mesh/deploy-sessions-key-not-in-request","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'rooms': `sessions.key_from` names the field 'room' of the data of what the pool takes in, and the schema of the event 'service.request.join' declares no such field; every request the machine serves, every entry it follows and every event sent it by its name over the store carries the key of the session it is for.","actual":"room"}"#,
            ),
            (
                // docs/adr/0109, D12: a value the document declares and the
                // deployment leaves out.
                "mesh/deploy-config-missing",
                DeployError::ConfigMissing {
                    machine: "calendar".into(),
                    value: "limits".into(),
                    written_type: "record:Limits".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f3a8d3a9c6458af7","code":"mesh/deploy-config-missing","stage":"mesh-deploy","spec":"ADR 0109 D12","message":"machine 'calendar': its document declares `limits`, a value of `record:Limits` the deployment supplies, and the deployment gives it none. Write it under the machine's `config:`, or name the `config_file:` the host reads it from.","actual":"limits"}"#,
            ),
            (
                // A key of `config:` the document declares no value of, beside
                // `hosts`, given: `limits`, the value not given, is the name
                // the key can become.
                "mesh/deploy-config-unknown",
                DeployError::ConfigUnknown {
                    machine: "calendar".into(),
                    key: "limit".into(),
                    declared: vec!["limits".into(), "hosts".into()],
                    candidates: vec!["limits".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:4287d83c7703590c","code":"mesh/deploy-config-unknown","stage":"mesh-deploy","spec":"ADR 0109 D12","message":"machine 'calendar': `config:` gives 'limit', which the machine's document declares no value of (it declares `limits`, `hosts`). Remove it, or declare it as a `<data sce:from=\"deployment\">`.","actual":"limit","fix":{"kind":"replace_one_of","candidates":["limits"]}}"#,
            ),
            (
                // A value of `config:` that is no value of its type.
                "mesh/deploy-config-invalid",
                DeployError::ConfigInvalid {
                    machine: "calendar".into(),
                    place: crate::mesh::error::ConfigSource::Inline,
                    pointer: "/limits/max_rows".into(),
                    reason: "is -1, below the least uint32 (0)".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:9b47b798a4e78ba3","code":"mesh/deploy-config-invalid","stage":"mesh-deploy","spec":"ADR 0109 D12","message":"machine 'calendar': `config` at '/limits/max_rows': is -1, below the least uint32 (0).","actual":"config/limits/max_rows"}"#,
            ),
            (
                // docs/adr/0086, section 16.12: a storage named for a place the
                // machine's document has none of, beside `label`, named: `rows` is
                // the name the key can become.
                "mesh/deploy-storage-invalid",
                DeployError::StorageInvalid {
                    machine: "calendar".into(),
                    section: crate::mesh::error::StorageSection::Variables,
                    place: "rowz".into(),
                    fault: crate::mesh::error::StorageFault::NoPlace {
                        declared: vec!["rows".into(), "label".into()],
                        candidates: vec!["rows".into()],
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ba992f2e47a65fc3","code":"mesh/deploy-storage-invalid","stage":"mesh-deploy","spec":"ADR 0086 §16.12","message":"machine 'calendar': `variables.rowz.storage` names no variable of the machine's document that holds a text, a byte string or a list (those that do: `rows`, `label`), so there is nothing whose storage it chooses. Name one that does, or remove the key.","actual":"rowz","fix":{"kind":"replace_one_of","candidates":["rows"]}}"#,
            ),
            (
                "mesh/deploy-invalid-retry-policy",
                DeployError::InvalidRetryPolicy {
                    machine: "throttle".into(),
                    target: "#motor".into(),
                    reason: "max_retries (0) must be >= 1 — a zero-retry policy is semantically equivalent to omitting the section (the dispatcher would fast-fail every failure and SEND_FAILED would fire per Stage 1/2 behaviour); omit the section entirely to opt out of retries instead".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:a595b4da59d04f93","code":"mesh/deploy-invalid-retry-policy","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"machine 'throttle', binding '#motor': invalid `retry:` section in deploy.yaml — max_retries (0) must be >= 1 — a zero-retry policy is semantically equivalent to omitting the section (the dispatcher would fast-fail every failure and SEND_FAILED would fire per Stage 1/2 behaviour); omit the section entirely to opt out of retries instead. Either fix the value or omit the section entirely to opt out of §16.7 row 3 retry-layer wrapping.","actual":"throttle"}"#,
            ),
            (
                "mesh/deploy-invalid-auth-policy",
                DeployError::InvalidAuthPolicy {
                    machine: "throttle".into(),
                    target: "#motor".into(),
                    reason: "transport 'custom_tcp' does not support §16.7 row 10 UNAUTHORIZED in this release — only `zenoh_keyexpr` (mTLS cert pinning) and `someip` (SD denial classification) are wired. Either move the binding to a supported transport or set `required: false`".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:fa8541d0571f709e","code":"mesh/deploy-invalid-auth-policy","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"machine 'throttle', binding '#motor': invalid `auth:` section in deploy.yaml — transport 'custom_tcp' does not support §16.7 row 10 UNAUTHORIZED in this release — only `zenoh_keyexpr` (mTLS cert pinning) and `someip` (SD denial classification) are wired. Either move the binding to a supported transport or set `required: false`. Either fix the configuration or omit the section to opt out of §16.7 row 10 UNAUTHORIZED classification.","actual":"throttle"}"#,
            ),
            (
                "mesh/deploy-discovery-not-supported",
                DeployError::DiscoveryNotSupported {
                    content_kind: "object with keys [mode, resolution]".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:b515214da13d33fa","code":"mesh/deploy-discovery-not-supported","stage":"mesh-deploy","spec":"SCE Mesh §3.3","message":"deploy.yaml 'discovery:' top-level block is not supported (object with keys [mode, resolution]). SCE Mesh §3.3 invariant: transport-native routing is the source of truth for peer availability; SCE does not maintain a peer table (the §13 rejected list rejects SCE-maintained peer tables and a `discovery.mode: static | dynamic` deploy switch). For per-binding runtime target selection use value-field placeholders (§14.4). For transport-level peer discovery configure the external OEM config (zenoh.json5 scouting, vsomeip.json service-discovery).","actual":"discovery"}"#,
            ),
            (
                "mesh/deploy-pool-not-supported-by-transport",
                DeployError::PoolNotSupportedByTransport {
                    machine: "brake".into(),
                    binding: "#logger".into(),
                    transport: "shm".into(),
                    // Read from the registry exactly as the raise site
                    // does, so a pool_shape change lands here as a
                    // golden diff rather than as stale repair advice.
                    realised_transports: crate::mesh::transport::pool_alternatives(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:d6c4a65cf22dfccc","code":"mesh/deploy-pool-not-supported-by-transport","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#logger' on transport 'shm' carries a '{name}' placeholder, but this transport does not support pool bindings (pool_shape = None). Transports that do: 'someip' (requires instances:), 'zenoh_keyexpr', 'dds' (requires members:). Move the binding to one of those, or drop the placeholder.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-pool-missing-member-list",
                DeployError::PoolMissingMemberList {
                    machine: "brake".into(),
                    binding: "#player".into(),
                    transport: "dds".into(),
                    // Carrier-derived: the DDS arm demands `members:`,
                    // the SOME/IP arm `instances:`, and the golden pins
                    // that the message quotes whichever the transport
                    // actually reads.
                    expected_field: "members".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:e38c83d89b136e7a","code":"mesh/deploy-pool-missing-member-list","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' on transport 'dds' requests a runtime pool but is missing the required `members:` list. This transport cannot discover members on demand; declare the expected set explicitly.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-pool-empty-member-list",
                DeployError::PoolEmptyMemberList {
                    machine: "brake".into(),
                    binding: "#player".into(),
                    declared_field: "instances".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:80e7e4b37861e924","code":"mesh/deploy-pool-empty-member-list","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' has an empty `instances: []` list. Declare at least one member or remove the list entirely.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-pool-binding-field-not-supported",
                DeployError::PoolBindingFieldNotSupported {
                    machine: "brake".into(),
                    binding: "#player".into(),
                    transport: "zenoh_keyexpr".into(),
                    declared_field: "instances".into(),
                    // Zenoh has a pool, so its carrier does describe a
                    // mechanism — the rejection is "other carrier's
                    // syntax", not "no pool at all".
                    expected_mechanism: crate::mesh::transport::lookup("zenoh_keyexpr")
                        .unwrap()
                        .pool_member_carrier
                        .selection_mechanism()
                        .map(str::to_string),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a9b1ecd29bd76f1c","code":"mesh/deploy-pool-binding-field-not-supported","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' on transport 'zenoh_keyexpr' declares `instances:`, which this transport does not read. Its pool members are string segments of the binding address: embed a `{name}` placeholder naming the selecting <param>, and — on a bounded pool — enumerate the values in `members:`.","actual":"instances","fix":{"kind":"remove_fields","location":"topology.*.machines.brake.bindings.#player","fields":["instances"]}}"#,
            ),
            (
                "mesh/deploy-pool-dispatch-without-member",
                DeployError::PoolDispatchWithoutMember {
                    machine: "brake".into(),
                    binding: "#player".into(),
                    transport: "zenoh_keyexpr".into(),
                    feature: "outbound_buffer".into(),
                    reason: "the buffer holds sends until ONE readiness signal for this \
                             binding fires, and a pool has one address per member"
                        .into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:98b73c5e32fd5866","code":"mesh/deploy-pool-dispatch-without-member","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' on transport 'zenoh_keyexpr' declares a §14.4 pool, which cannot be combined with `outbound_buffer:` on the same machine — the buffer holds sends until ONE readiness signal for this binding fires, and a pool has one address per member. Remove `outbound_buffer:`, or move the pool binding to a machine without it.","actual":"outbound_buffer","fix":{"kind":"remove_fields","location":"topology.*.machines.brake","fields":["outbound_buffer"]}}"#,
            ),
            (
                "mesh/deploy-pool-invalid-placeholder",
                DeployError::PoolInvalidPlaceholder {
                    machine: "brake".into(),
                    binding: "#player".into(),
                    reason: "unbalanced '{' at byte 10 — every '{' must have a matching '}' within the same value".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d4345eb44590146d","code":"mesh/deploy-pool-invalid-placeholder","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' has an invalid placeholder — unbalanced '{' at byte 10 — every '{' must have a matching '}' within the same value. Fix the placeholder syntax or escape intended literal braces.","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-server-pool-not-supported",
                DeployError::ServerPoolNotSupported {
                    machine: "motor".into(),
                    transport: "zenoh_keyexpr".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:77132dfcdd5bb169","code":"mesh/deploy-server-pool-not-supported","stage":"mesh-deploy","spec":"SCE Mesh §14.4","message":"machine 'motor': `server.instances:` is not supported on transport 'zenoh_keyexpr' — only transports with a peer-identifying inbound distinguisher (SOME/IP today) can host a multi-instance server pool. Drop `instances:` from the server section, switch the server transport to one that supports pools, or run N processes each hosting a single-instance server. See SCE_MESH.md §14.4.","actual":"motor","fix":{"kind":"remove_fields","location":"topology.*.machines.motor.server","fields":["instances"]}}"#,
            ),
            (
                "mesh/deploy-cross-target-reply-not-supported",
                DeployError::CrossTargetReplyNotSupported {
                    machine: "brake".into(),
                    binding: "#alpha".into(),
                    transport: "zenoh_keyexpr".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ca5688b55b98d536","code":"mesh/deploy-cross-target-reply-not-supported","stage":"mesh-deploy","spec":"SCE Mesh §14.6","message":"machine 'brake': binding '#alpha' on transport 'zenoh_keyexpr' declares a `reply_from:` set wider than its own target, but this transport cannot carry a cross-target reply (supports_cross_target_reply = false). Either drop `reply_from:` to keep the same-target default, or move the binding to a transport that correlates replies through a lookup table (someip, local).","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-invalid-reply-from",
                DeployError::InvalidReplyFrom {
                    machine: "brake".into(),
                    binding: "#alpha".into(),
                    reason: "names machine 'ghost', which the topology does not declare".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2449562e1103c5ed","code":"mesh/deploy-invalid-reply-from","stage":"mesh-deploy","spec":"SCE Mesh §14.6","message":"machine 'brake': binding '#alpha' has an invalid `reply_from:` list — names machine 'ghost', which the topology does not declare. Omit the field entirely to keep the same-target default.","actual":"brake"}"#,
            ),
            (
                // Parse-time typo guard for the per-binding key surface.
                // FixCarriesCandidates over the transport's legal keys,
                // ordered closest-first so `candidates[0]` is the repair.
                "mesh/deploy-unknown-binding-field",
                DeployError::UnknownBindingField {
                    location: "topology.ecu1.machines.brake.bindings.#motor".into(),
                    transport: "zenoh_keyexpr".into(),
                    field: "orderng".into(),
                    candidates: vec!["ordering".into(), "key".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:68ed63606f59fd40","code":"mesh/deploy-unknown-binding-field","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"deploy.yaml `topology.ecu1.machines.brake.bindings.#motor` (transport: zenoh_keyexpr) declares unknown key `orderng:` — closest legal key: `ordering`. No transport reads it, so it would be dropped between parse and codegen. Legal keys for a 'zenoh_keyexpr' binding: [ordering, key].","actual":"orderng","fix":{"kind":"replace_one_of","candidates":["ordering","key"]}}"#,
            ),
            (
                "mesh/deploy-stage-pool-not-declared",
                DeployError::StagePoolNotDeclared {
                    machine: "mcu_node".into(),
                    binding: "#sub".into(),
                    stage_pool: "rx_pool_sram1".into(),
                    candidates: vec!["scout_rx_pool".into()],
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run. Shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:43c3861fc17b431c","code":"mesh/deploy-stage-pool-not-declared","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.E","message":"machine 'mcu_node': binding '#sub' references stage_pool 'rx_pool_sram1' but no `.forge` file in the build declares a pool by that name. Add a forge `<scxml sce:kind=\"buffer-pool\" name=\"rx_pool_sram1\">` document or fix the reference. See SCE Protocol-Synthesis RFC §5.E.","actual":"rx_pool_sram1","fix":{"kind":"replace_one_of","candidates":["scout_rx_pool"]}}"#,
            ),
            (
                "mesh/deploy-stage-pool-wrong-kind",
                DeployError::StagePoolWrongKind {
                    machine: "mcu_node".into(),
                    binding: "#sub".into(),
                    stage_pool: "scout_codec".into(),
                    actual_kind: "codec".into(),
                    candidates: vec!["scout_rx_pool".into()],
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:e05f280783ac494b","code":"mesh/deploy-stage-pool-wrong-kind","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.E","message":"machine 'mcu_node': binding '#sub' references stage_pool 'scout_codec' which resolves to a forge 'codec' kind, not 'buffer-pool'. Only buffer-pool kind documents back the `Sample::take()` slot contract. Repoint the reference at one of the build's buffer-pool kind names. See SCE Protocol-Synthesis RFC §5.E.","actual":"codec","fix":{"kind":"replace_one_of","candidates":["scout_rx_pool"]}}"#,
            ),
            (
                "mesh/deploy-stage-pool-transport-mismatch",
                DeployError::StagePoolTransportMismatch {
                    machine: "mcu_node".into(),
                    binding: "#sub".into(),
                    stage_pool: "scout_rx_pool".into(),
                    transport: "zenoh_keyexpr".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:a247150c57e7abc8","code":"mesh/deploy-stage-pool-transport-mismatch","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.E","message":"machine 'mcu_node': binding '#sub' declares stage_pool 'scout_rx_pool' on transport 'zenoh_keyexpr', which has no buffer-pool RX staging surface. The `stage_pool` field is meaningful only for transports that bind a forge buffer-pool kind on their RX path. Drop the field or change the transport. See SCE Protocol-Synthesis RFC §5.E.","actual":"zenoh_keyexpr","fix":{"kind":"remove_fields","location":"topology.*.machines.mcu_node.bindings.#sub","fields":["stage_pool"]}}"#,
            ),
            (
                "mesh/deploy-scxml-invoke-target-conflict",
                DeployError::ScxmlInvokeTargetConflict {
                    machine: "worker".into(),
                    inbound_peers: vec!["parent_mesh".into()],
                    local_invoker: "parent_local".into(),
                    local_src: "worker.scxml".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion on first run.
                r##"{"v":1,"id":"fnv1a:8891aa8035b7c7da","code":"mesh/deploy-scxml-invoke-target-conflict","stage":"mesh-deploy","spec":"SCE Mesh §9.6","message":"machine 'worker' is both a remote `<invoke type=\"scxml\" src=\"#worker\">` target (mesh peer, inbound from: parent_mesh) and a local-path invoke target of machine 'parent_local' (src=\"worker.scxml\"). These two shapes cannot coexist: the mesh peer shape is default-constructible for SCE_MESH.md §9.6 `ChildSessionAdapter<Engine>`, while the local shape carries a `ParentStateMachine` template parameter. Fix: drop one — either change 'parent_local' to invoke '#worker' through mesh, or remove 'worker' from deploy.yaml topology.","actual":"worker"}"##,
            ),
            (
                "mesh/deploy-partition-duplicate-name",
                DeployError::PartitionDuplicateName {
                    name: "brake_main".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b397cf843f9bb794","code":"mesh/deploy-partition-duplicate-name","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition name 'brake_main' is declared more than once under `partitions:`. Partition names are globally unique process identities (SCE_MESH.md §14 rule 6). Rename one of the entries or delete the duplicate.","actual":"brake_main"}"#,
            ),
            (
                "mesh/deploy-partition-multi-device",
                DeployError::PartitionMultiDevice {
                    partition: "cross_part".into(),
                    devices: vec!["ecu_a".into(), "ecu_b".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:aade5f5b0da2ca31","code":"mesh/deploy-partition-multi-device","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'cross_part': its `machines:` list spans more than one device (ecu_a, ecu_b). A partition is one process on one device (SCE_MESH.md §14 rule 7). Split the partition into one entry per device, or narrow `machines:` to a single-device set.","actual":"cross_part"}"#,
            ),
            (
                "mesh/deploy-partition-unit-duplicate",
                DeployError::PartitionUnitDuplicate {
                    unit: "parallel_region:brake/shared".into(),
                    partitions: vec!["part_a".into(), "part_b".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6bb09cb8cb802106","code":"mesh/deploy-partition-unit-duplicate","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"unit 'parallel_region:brake/shared' appears in more than one partition (part_a, part_b). Each orthogonal unit belongs to exactly one partition (SCE_MESH.md §14 rule 8). Remove the entry from every partition except the intended one.","actual":"parallel_region:brake/shared"}"#,
            ),
            (
                "mesh/deploy-partition-machine-not-listed",
                DeployError::PartitionMachineNotListed {
                    partition: "brake_only".into(),
                    machine: "motor".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:71de62a977d18b9f","code":"mesh/deploy-partition-machine-not-listed","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'brake_only': `contains:` entry references machine 'motor', but 'motor' is not listed under the partition's `machines:` field. Add 'motor' to `machines:` or remove the stray entry (SCE_MESH.md §14 rule 9).","actual":"motor"}"#,
            ),
            (
                "mesh/deploy-partition-empty",
                DeployError::PartitionEmpty {
                    partition: "empty_part".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:5c3f22193c998160","code":"mesh/deploy-partition-empty","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'empty_part' is empty (no `contains.parallel_regions:` and no `contains.invokes:`). Empty partitions have no runtime purpose (SCE_MESH.md §14 rule 10); either add the units this partition hosts or delete the entry.","actual":"empty_part"}"#,
            ),
            (
                "mesh/deploy-partition-name-not-identifier",
                DeployError::PartitionNameNotIdentifier {
                    partition: "motor-left".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:f34df70fd07c3a96","code":"mesh/deploy-partition-name-not-identifier","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'motor-left' is not a valid C++ identifier: must start with a letter or underscore and contain only letters, digits, and underscores. Codegen bakes this name into `SCE::Generated::<machine>::P_motor-left` (SCE_MESH.md §14 arch-debt #4 closure) — non-identifier characters would emit non-compiling C++. Rename the partition in deploy.yaml.","actual":"motor-left"}"#,
            ),
            (
                "mesh/deploy-partition-synth-infix-collision",
                DeployError::PartitionSynthInfixCollision {
                    machine: "parent__sce_synth_invoke__child".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:6c17e971ff381f93","code":"mesh/deploy-partition-synth-infix-collision","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'parent__sce_synth_invoke__child' uses the reserved `__sce_synth_invoke__` infix in its name. SCE Mesh §14 rule 5 reserves this substring for machines synthesised from `<invoke type=\"scxml\">` inline `<content>` (§9.6.6); an author id collision would silently shadow the synthesised peer at runtime. Rename the machine to drop the substring.","actual":"parent__sce_synth_invoke__child"}"#,
            ),
            (
                "mesh/deploy-partition-uncovered-unit",
                DeployError::PartitionUncoveredUnit {
                    machine: "brake".into(),
                    units: vec![
                        "parallel_region:brake/monitoring".into(),
                        "invoke:brake/compute_force_inv".into(),
                    ],
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:0ccf7ab1ec88806c","code":"mesh/deploy-partition-uncovered-unit","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'brake' has partitions declared but the following orthogonal units are not covered by any partition's `contains:`: \n  - parallel_region:brake/monitoring\n  - invoke:brake/compute_force_inv. The 'brake_default' partition exists, so the direct repair is to extend its `contains:` with the missing entries (SCE_MESH.md §14 rule 1).","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-partition-partial-coverage-requires-default",
                DeployError::PartitionPartialCoverageRequiresDefault {
                    machine: "brake".into(),
                    missing: vec![
                        "parallel_region:brake/monitoring".into(),
                        "invoke:brake/compute_force_inv".into(),
                    ],
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:f4c724f239f9f76f","code":"mesh/deploy-partition-partial-coverage-requires-default","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'brake' has partitions declared, but the following orthogonal units are unassigned:\n              - parallel_region:brake/monitoring\n              - invoke:brake/compute_force_inv\n            Either add them to an existing partition under `machines: [brake]`, or declare a 'brake_default' partition with `contains:` entries for each (SCE_MESH.md §14 rule 2).","actual":"brake"}"#,
            ),
            (
                "mesh/deploy-partition-pool-machine",
                DeployError::PartitionPoolMachine {
                    machine: "motor".into(),
                    partition: "motor_region_a".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:02f99e5ae78bf9e8","code":"mesh/deploy-partition-pool-machine","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'motor' declares `server.instances:` (SCE Mesh §14.4 SOME/IP server pool) but partition 'motor_region_a' lists it under `machines:`. A pool is one router hosting N SOME/IP sessions on a single process; a partition splits a machine across M OS processes (SCE_MESH.md §14). deploy.yaml does not define the combined meaning — either remove 'motor' from partition 'motor_region_a' `machines:` (keep the pool as one monolithic process), or drop `server.instances:` from the machine and run N processes each hosting a single-instance server.","actual":"motor"}"#,
            ),
            (
                "mesh/deploy-partition-transport-binding-unsupported",
                DeployError::PartitionTransportBindingUnsupported {
                    partition: "motor_left".into(),
                    transport: "zenoh_keyexpr".into(),
                    failure: crate::mesh::error::PartitionTransportBindingFailure::Incapable {
                        transport: "zenoh_keyexpr".into(),
                    },
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:2f8b85c2257173e5","code":"mesh/deploy-partition-transport-binding-unsupported","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'motor_left': `transport_binding: zenoh_keyexpr` is not a valid inter-partition IPC transport — transport 'zenoh_keyexpr' does not carry inter-partition IPC (supports_inter_partition_ipc = false). SCE Mesh §14 requires a transport whose primary purpose is same-machine IPC (today: shm, custom_tcp). Switch to one of those or omit `transport_binding:` to accept the default (§14 L2730 \"kind tcp/shm\").","actual":"motor_left"}"#,
            ),
            (
                "mesh/deploy-scxml-invoke-cross-device-transport",
                DeployError::ScxmlInvokeCrossDeviceTransport(Box::new(
                    crate::mesh::error::ScxmlInvokeCrossDeviceTransportPayload {
                        parent: "parent_x".into(),
                        peer: "worker_y".into(),
                        parent_device: "ecu_a".into(),
                        peer_device: "ecu_b".into(),
                        failure: crate::mesh::error::ScxmlInvokeCrossDeviceFailure::MissingBinding,
                    },
                ))
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                // r##"..."## because the `<invoke src=\"#worker_y\">`
                // payload contains `"#` which would close r#"..."# early.
                r##"{"v":1,"id":"fnv1a:612c7ce1ce735e8d","code":"mesh/deploy-scxml-invoke-cross-device-transport","stage":"mesh-deploy","spec":"SCE Mesh §9.6 L1393","message":"machine 'parent_x' (device 'ecu_a') → `<invoke type=\"scxml\" src=\"#worker_y\">` on device 'ecu_b': parent declares no `bindings[\"#<peer>\"]` entry for the cross-device peer. SCE Mesh §9.6 L1393 requires each cross-device scxml-remote peer to declare its transport on `machines.parent_x.bindings[\"#worker_y\"].transport`, and that transport must be both capable of crossing devices AND wired by the Session F C++ dispatch.","actual":"parent_x/worker_y"}"##,
            ),
            (
                "mesh/deploy-someip-scxml-invoke-service-id-overflow",
                DeployError::SomeipScxmlInvokeServiceIdOverflow {
                    participant_count: 129,
                    ceiling: 128,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:e5d3768d0e062066","code":"mesh/deploy-someip-scxml-invoke-service-id-overflow","stage":"mesh-deploy","spec":"SCE Mesh §9.6","message":"§9.6 SOME/IP scxml-invoke service-ID overflow: 129 participants exceed the 128-slot sub-range ceiling [0x8100, 0x817F] (RFC F.X-1 subsystem range partitioning reserves [0x8180, 0x81FF] for §16.4 region-liveness). Reduce the §9.6 SOMEIP participant count or split deploy.yaml across multi-OEM domains (multi-domain support is a separate landing).","actual":"129"}"#,
            ),
            (
                "mesh/deploy-someip-scxml-invoke-service-id-pin-out-of-range",
                DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange {
                    machine: "brake".into(),
                    pinned_id: 0x8180,
                    range_lo: 0x8100,
                    range_hi: 0x817F,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:31a71109b709256a","code":"mesh/deploy-someip-scxml-invoke-service-id-pin-out-of-range","stage":"mesh-deploy","spec":"SCE Mesh §9.6","message":"machine 'brake': pinned `someip_service_id: 0x8180` is outside the §9.6 SOMEIP scxml-invoke sub-range [0x8100, 0x817f] (RFC F.X-1). The upper half of the SCE-reserved range is reserved for §16.4 region-liveness; pins outside the SCE-reserved range collide with OEM-owned service space. Pick a value inside [0x8100, 0x817f] or drop the pin to use the auto-assigner.","actual":"0x8180"}"#,
            ),
            (
                "mesh/deploy-someip-scxml-invoke-service-id-pin-collision",
                DeployError::SomeipScxmlInvokeServiceIdPinCollision {
                    machines: vec!["alpha".into(), "beta".into()],
                    pinned_id: 0x8105,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:aad388fcf85f5fd0","code":"mesh/deploy-someip-scxml-invoke-service-id-pin-collision","stage":"mesh-deploy","spec":"SCE Mesh §9.6","message":"§9.6 SOME/IP scxml-invoke service-ID pin collision at 0x8105: machines ['alpha', 'beta'] all pin the same value via deploy.yaml `someip_service_id:`. Each pin must be unique inside the [0x8100, 0x817F] sub-range. Repick the pin on one of the listed machines or drop a pin to fall back to the counter auto-assigner.","actual":"0x8105"}"#,
            ),
            (
                "mesh/deploy-someip-liveness-service-id-overflow",
                DeployError::SomeipLivenessServiceIdOverflow {
                    participant_count: 129,
                    ceiling: 128,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:9c5db6329d9656ab","code":"mesh/deploy-someip-liveness-service-id-overflow","stage":"mesh-deploy","spec":"SCE Mesh §16.4","message":"§16.4 SOME/IP region-liveness service-ID overflow: 129 partitions exceed the 128-slot sub-range ceiling [0x8180, 0x81FF] (RFC F.X-3 subsystem range partitioning reserves the upper half of the SCE-reserved space for region-liveness, disjoint from §9.6 invoke's [0x8100, 0x817F]). Reduce the §16.4 SOMEIP partition count or split deploy.yaml across multi-OEM domains.","actual":"129"}"#,
            ),
            (
                "mesh/deploy-someip-liveness-service-id-pin-out-of-range",
                DeployError::SomeipLivenessServiceIdPinOutOfRange {
                    partition_key: "brake__P__left".into(),
                    pinned_id: 0x817F,
                    range_lo: 0x8180,
                    range_hi: 0x81FF,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:806588814d3ea3e2","code":"mesh/deploy-someip-liveness-service-id-pin-out-of-range","stage":"mesh-deploy","spec":"SCE Mesh §16.4","message":"partition 'brake__P__left': pinned `someip_liveness_service_id: 0x817f` is outside the §16.4 SOMEIP region-liveness sub-range [0x8180, 0x81ff] (RFC F.X-3). The lower half of the SCE-reserved range is reserved for §9.6 scxml-invoke; pins outside the SCE-reserved range collide with OEM-owned service space. Pick a value inside [0x8180, 0x81ff] or drop the pin to use the auto-assigner.","actual":"0x817f"}"#,
            ),
            (
                "mesh/deploy-someip-liveness-service-id-pin-collision",
                DeployError::SomeipLivenessServiceIdPinCollision {
                    partition_keys: vec![
                        "alpha__P__l".into(),
                        "beta__P__r".into(),
                    ],
                    pinned_id: 0x8185,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:48369888c142d0ed","code":"mesh/deploy-someip-liveness-service-id-pin-collision","stage":"mesh-deploy","spec":"SCE Mesh §16.4","message":"§16.4 SOME/IP region-liveness service-ID pin collision at 0x8185: partitions ['alpha__P__l', 'beta__P__r'] all pin the same value via deploy.yaml `someip_liveness_service_id:`. Each pin must be unique inside the [0x8180, 0x81FF] sub-range. Repick the pin on one of the listed partitions or drop a pin to fall back to the counter auto-assigner.","actual":"0x8185"}"#,
            ),
            (
                "mesh/deploy-someip-machine-liveness-service-id-overflow",
                DeployError::SomeipMachineLivenessServiceIdOverflow {
                    participant_count: 129,
                    ceiling: 128,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:00af94fa6eca6527","code":"mesh/deploy-someip-machine-liveness-service-id-overflow","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"§16.7 row 8 SOME/IP machine-liveness service-ID overflow: 129 machines exceed the 128-slot sub-range ceiling [0x8280, 0x82FF] (RFC F.X-4 subsystem range partitioning reserves a third disjoint 128-slot sub-range for machine-level liveness, disjoint from §9.6 invoke's [0x8100, 0x817F] and §16.4 region-liveness's [0x8180, 0x81FF]). Drop `liveliness:` from some SOME/IP machines, switch them to Zenoh transport, or split deploy.yaml across multi-OEM domains.","actual":"129"}"#,
            ),
            (
                "mesh/deploy-someip-machine-liveness-service-id-pin-out-of-range",
                DeployError::SomeipMachineLivenessServiceIdPinOutOfRange {
                    machine: "brake_ctrl".into(),
                    pinned_id: 0x827F,
                    range_lo: 0x8280,
                    range_hi: 0x82FF,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:2262f524a063ef22","code":"mesh/deploy-someip-machine-liveness-service-id-pin-out-of-range","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"machine 'brake_ctrl': pinned `someip_machine_liveness_service_id: 0x827f` is outside the §16.7 row 8 SOME/IP machine-liveness sub-range [0x8280, 0x82ff] (RFC F.X-4). The lower SCE-reserved sub-ranges are reserved for §9.6 scxml-invoke and §16.4 region-liveness; pins outside the SCE-reserved namespace collide with OEM-owned service space. Pick a value inside [0x8280, 0x82ff] or drop the pin to use the auto-assigner.","actual":"0x827f"}"#,
            ),
            (
                "mesh/deploy-someip-machine-liveness-service-id-pin-collision",
                DeployError::SomeipMachineLivenessServiceIdPinCollision {
                    machines: vec!["alpha".into(), "beta".into()],
                    pinned_id: 0x8285,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:4a0d4b54f2c7ffe4","code":"mesh/deploy-someip-machine-liveness-service-id-pin-collision","stage":"mesh-deploy","spec":"SCE Mesh §16.7","message":"§16.7 row 8 SOME/IP machine-liveness service-ID pin collision at 0x8285: machines ['alpha', 'beta'] all pin the same value via deploy.yaml `someip_machine_liveness_service_id:`. Each pin must be unique inside the [0x8280, 0x82FF] sub-range. Repick the pin on one of the listed machines or drop a pin to fall back to the counter auto-assigner.","actual":"0x8285"}"#,
            ),
            (
                "mesh/deploy-partition-barrier-timeout-invalid",
                DeployError::PartitionBarrierTimeoutInvalid {
                    partition: "motor_left".into(),
                    value: 0,
                    reason: "barrier_timeout_ms (0) would fire the §16.5 parallel-final barrier before any region can report ParallelRegionDone".into(),
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:2b289d036acef025","code":"mesh/deploy-partition-barrier-timeout-invalid","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"partition 'motor_left': `barrier_timeout_ms: 0` is invalid — barrier_timeout_ms (0) would fire the §16.5 parallel-final barrier before any region can report ParallelRegionDone. SCE Mesh §14 L2731-2732 pins the W3C normative default as infinity (null / field omitted); finite values must be >= 1 ms. Either fix the value or drop the key to accept the default.","actual":"motor_left"}"#,
            ),
            (
                "mesh/partition-parallel-root-undesignated",
                DeployError::PartitionParallelRootUndesignated {
                    machine: "motor".into(),
                    parallel: "root".into(),
                    hosting_partitions: vec!["motor_left".into(), "motor_right".into()],
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion
                // on first run; shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:3e54ff7bc3314b81","code":"mesh/partition-parallel-root-undesignated","stage":"mesh-deploy","spec":"SCE Mesh §14 rule 12","message":"machine 'motor': distributed `<parallel id=\"root\">` (regions span partitions 'motor_left', 'motor_right') has no root claimant. SCE Mesh §14 rule 12 requires exactly one partition to declare `hosts_parallel_roots: [{ machine: motor, parallel: root }]`. Add the entry to one of the listed partitions — the root must co-host at least one region of the parallel.","actual":"motor/root"}"#,
            ),
            (
                "mesh/partition-parallel-root-ambiguous",
                DeployError::PartitionParallelRootAmbiguous {
                    machine: "motor".into(),
                    parallel: "root".into(),
                    claiming_partitions: vec!["motor_left".into(), "motor_right".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:edd08e9e1ce92654","code":"mesh/partition-parallel-root-ambiguous","stage":"mesh-deploy","spec":"SCE Mesh §14 rule 12","message":"machine 'motor': `<parallel id=\"root\">` is claimed as root by multiple partitions: 'motor_left', 'motor_right'. SCE Mesh §14 rule 12 requires exactly one claimant per distributed parallel. Remove the entry from all but one partition's `hosts_parallel_roots:`.","actual":"motor/root"}"#,
            ),
            (
                "mesh/partition-parallel-root-not-in-machines",
                DeployError::PartitionParallelRootNotInMachines {
                    partition: "motor_left".into(),
                    claimed_machine: "brake".into(),
                    partition_machines: vec!["motor".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2c9a433f272223bc","code":"mesh/partition-parallel-root-not-in-machines","stage":"mesh-deploy","spec":"SCE Mesh §14 rule 12","message":"partition 'motor_left': `hosts_parallel_roots:` entry claims machine 'brake' but the partition's `machines:` list is ['motor']. SCE Mesh §14 rule 12 applies rule 9 shape to root entries — the claimed machine must be one the partition already lists. Either add 'brake' to `machines:` or move the `hosts_parallel_roots:` entry to a partition that already lists it.","actual":"motor_left"}"#,
            ),
            (
                "mesh/partition-parallel-root-non-host",
                DeployError::PartitionParallelRootNonHost {
                    partition: "motor_default".into(),
                    machine: "motor".into(),
                    parallel: "root".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:62c032a8a89709d9","code":"mesh/partition-parallel-root-non-host","stage":"mesh-deploy","spec":"SCE Mesh §14 rule 12","message":"partition 'motor_default': claims root for machine 'motor' `<parallel id=\"root\">` but hosts no region of that parallel in `contains.parallel_regions:`. SCE Mesh §14 rule 12 requires a root claimant to co-host at least one region — otherwise every region update crosses partitions as inter-partition traffic. Either add a region of the parallel to this partition's `contains:`, or move the `hosts_parallel_roots:` entry to a partition that already hosts one.","actual":"motor_default"}"#,
            ),
            (
                "mesh/partition-barrier-timeout-without-root",
                DeployError::PartitionBarrierTimeoutWithoutRoot {
                    partition: "motor_right".into(),
                    value: 5000,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2c7305b9bb84a6e1","code":"mesh/partition-barrier-timeout-without-root","stage":"mesh-deploy","spec":"SCE Mesh §14 rule 12","message":"partition 'motor_right': `barrier_timeout_ms: 5000` is set but the partition has no `hosts_parallel_roots:` entries. SCE Mesh §14 rule 12 (L2842) requires the timeout to gate a §16.5 `ParallelCompletionTracker`, and trackers only exist on root-hosting partitions. Either add a `hosts_parallel_roots:` entry (making this partition a root) or drop `barrier_timeout_ms:` (which has no consumer here).","actual":"motor_right"}"#,
            ),
            (
                "mesh/partition-wire21-custom-tcp-unimplemented",
                DeployError::PartitionWire21CustomTcpUnimplemented {
                    partition: "motor_left".into(),
                    machine: "motor".into(),
                    parallel: "root".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:dae8841d93dfb4c6","code":"mesh/partition-wire21-custom-tcp-unimplemented","stage":"mesh-deploy","spec":"SCE Mesh §16.5","message":"partition 'motor_left': `transport_binding: custom_tcp` is set, but the partition participates in distributed `<parallel id=\"root\">` (machine 'motor') wire-21 routing. The §16.5 wire-21 channel emitter currently supports `transport_binding: shm` only — a `custom_tcp` channel is not yet generated for ParallelRegionDone forwarding. Either change this partition's `transport_binding:` to `shm` (same-device deployments), or remove the partition from any distributed `<parallel>` route until the custom_tcp wire-21 emitter lands.","expected":["shm"],"actual":"custom_tcp"}"#,
            ),
            (
                "mesh/distributability-r1-shared-write",
                DeployError::DistributabilityR1SharedWrite {
                    machine: "motor".into(),
                    parallel: "root".into(),
                    location: "shared".into(),
                    regions: vec!["left".into(), "right".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2aeb9f32f5c45f20","code":"mesh/distributability-r1-shared-write","stage":"mesh-deploy","spec":"SCE Mesh §16.3","message":"machine 'motor', `<parallel id=\"root\">`: R1 shared-write — regions 'left', 'right' all assign to ancestor data 'shared'. SCE_MESH.md §16.3 R1 forbids this because distribution cannot preserve W3C sequential consistency on shared writable state without cross-process locks. Either place these regions in the same partition or move the shared variable into per-region datamodels. (Set `distributability: permissive` in deploy.yaml to auto-merge instead of failing the build.)","actual":"shared"}"#,
            ),
            (
                "mesh/distributability-r2-cross-region-transition",
                DeployError::DistributabilityR2CrossRegionTransition {
                    machine: "motor".into(),
                    parallel: "root".into(),
                    regions: vec!["left".into(), "right".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:2dcde5ac51ed902f","code":"mesh/distributability-r2-cross-region-transition","stage":"mesh-deploy","spec":"SCE Mesh §16.3","message":"machine 'motor', `<parallel id=\"root\">`: R2 cross-region transition — regions 'left', 'right' are connected by a transition that crosses the region boundary. SCE_MESH.md §16.3 R2 forbids this because distribution cannot preserve the W3C exit-set/enter-set computation atomically across partitions. Either merge the regions into one partition, or refactor the transition target to an ancestor of the `<parallel>` (which exits it wholesale and is distribution-safe). (Set `distributability: permissive` in deploy.yaml to auto-merge instead of failing the build.)"}"#,
            ),
            (
                "mesh/deploy-platform-class-os-mismatch",
                DeployError::PlatformClassOsMismatch {
                    machine: "mcu_node".into(),
                    class: "mcu",
                    os: "linux",
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:9195176fda736ee8","code":"mesh/deploy-platform-class-os-mismatch","stage":"mesh-deploy","spec":"SCE Mesh §14","message":"machine 'mcu_node': platform.class 'mcu' is not compatible with platform.os 'linux'. SCE Mesh §14 (RFC §5.K) admits 'mcu' with os ∈ {bare_metal, rtos} and 'ap' with os ∈ {linux, qnx, macos, freebsd, windows}. Repair: change either field so the pair becomes admissible, or drop the platform: section to leave the machine unclassified.","actual":"linux"}"#,
            ),
            (
                "deploy/worker-stack-budget-missing",
                DeployError::SchedulerCooperativeMissingStackBudget {
                    machine: "mcu_node".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:936f4785a68e36b5","code":"deploy/worker-stack-budget-missing","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': scheduler.kind 'cooperative' requires scheduler.worker_stack_budget (bytes). SCE Protocol-Synthesis RFC §synth-5-K (`deploy/worker-stack-budget-missing`) — cooperative drives the `<send>` queue inside a fixed stack frame; a missing budget would let TLV-decode recursion silently overflow. Repair: add `worker_stack_budget: <bytes>` under `scheduler:` (e.g. 4096), or change `kind:` to `tokio` / `rt` to inherit the host runtime's stack defaults.","actual":"mcu_node"}"#,
            ),
            (
                "deploy/worker-slot-budget-missing",
                DeployError::SchedulerCooperativeMissingSlotBudget {
                    machine: "mcu_node".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c7e272ab44356ef1","code":"deploy/worker-slot-budget-missing","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': scheduler.kind 'cooperative' requires scheduler.worker_slot_budget_us (microseconds). SCE Protocol-Synthesis RFC §synth-5-K (`deploy/worker-slot-budget-missing`) — per-slot WCET ceiling drives the §5.B aggregate WCET check and the cooperative slot-count derivation. Repair: add `worker_slot_budget_us: <us>` under `scheduler:` (e.g. 200), or change `kind:` to `tokio` / `rt` to skip the WCET check.","actual":"mcu_node"}"#,
            ),
            (
                "deploy/keepalive-jitter-budget-missing",
                DeployError::SchedulerCooperativeMissingKeepaliveJitterBudget {
                    machine: "mcu_node".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:79db8ea5ee156731","code":"deploy/keepalive-jitter-budget-missing","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': scheduler.kind 'cooperative' requires scheduler.keepalive_jitter_budget_us (microseconds). SCE Protocol-Synthesis RFC §synth-5-K (`deploy/keepalive-jitter-budget-missing`) — sum of worst-case slot budgets in one tick window must fit inside this bound. Repair: add `keepalive_jitter_budget_us: <us>` under `scheduler:` (recommended default: 0.5 × min lease), or change `kind:` to `tokio` / `rt` to inherit host runtime jitter.","actual":"mcu_node"}"#,
            ),
            (
                "deploy/scheduler-incompatible-with-worker-count",
                DeployError::SchedulerIncompatibleWithWorkerCount {
                    machine: "mcu_node".into(),
                    worker_count: 5,
                    slot_count: 3,
                    tick_period_us: 1000,
                    worker_slot_budget_us: 300,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f26a225afadc7a9a","code":"deploy/scheduler-incompatible-with-worker-count","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': declared 5 workers under machines.mcu_node.workers, but cooperative scheduler can host only 3 per tick window (derived from tick_period_us 1000 / worker_slot_budget_us 300). SCE Protocol-Synthesis RFC §synth-5-K (`deploy/scheduler-incompatible-with-worker-count`). Repair: raise `tick_period_us`, lower `worker_slot_budget_us`, remove excess workers, or switch `scheduler.kind:` to a preemptive host (`tokio` / `rt`).","expected":["3"],"actual":"5"}"#,
            ),
            (
                "deploy/scheduler-session-runtime-not-applicable",
                DeployError::SchedulerSessionRuntimeNotApplicable {
                    machine: "mcu_node".into(),
                    kind: "cooperative",
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d30d87b6b0c48c10","code":"deploy/scheduler-session-runtime-not-applicable","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.Q","message":"machine 'mcu_node': scheduler.session_runtime is not applicable to scheduler.kind 'cooperative'. SCE Protocol-Synthesis RFC §5.Q (Session runtime, `deploy/scheduler-session-runtime-not-applicable`) — the block configures the runtime a `tokio` host creates for the session, and a 'cooperative' scheduler creates none. Repair: remove `session_runtime` from `scheduler:`, or change `kind:` to `tokio`.","expected":["tokio"],"actual":"session_runtime"}"#,
            ),
            (
                "deploy/scheduler-rx-busy-poll-invalid",
                DeployError::SchedulerRxBusyPollInvalid {
                    machine: "ap_node".into(),
                    fault: crate::mesh::error::RxBusyPollFault::ExceedsTick {
                        tick_period_us: 1000,
                    },
                    rx_busy_poll_us: 5000,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c4a429f9a60b8de3","code":"deploy/scheduler-rx-busy-poll-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.Q","message":"machine 'ap_node': `rx_busy_poll_us` is longer than `tick_period_us` (1000), so a wait would spin through a whole tick. SCE Protocol-Synthesis RFC §5.Q (Session runtime, `deploy/scheduler-rx-busy-poll-invalid`). Repair: write `rx_busy_poll_us: <us>` of at least 1 and, when `tick_period_us` is declared, no more than it, or remove `rx_busy_poll_us` to leave it off.","actual":"5000"}"#,
            ),
            (
                "deploy/scheduler-worker-threads-invalid",
                DeployError::SchedulerWorkerThreadsInvalid {
                    machine: "ap_node".into(),
                    fault: crate::mesh::error::WorkerThreadsFault::BelowOne,
                    worker_threads: Some(0),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:4c263c309109f5c6","code":"deploy/scheduler-worker-threads-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.Q","message":"machine 'ap_node': `drive: worker-pool` needs at least one worker thread, and `worker_threads` is 0. SCE Protocol-Synthesis RFC §5.Q (Session runtime, `deploy/scheduler-worker-threads-invalid`). Repair: write `drive: worker-pool` with `worker_threads: <n>` (n >= 1), or write `drive: own-thread` and remove `worker_threads`.","actual":"0"}"#,
            ),
            // ── §synth-5-R `queryables:` block ──
            (
                "deploy/queryable-key-invalid",
                DeployError::QueryableKeyInvalid {
                    machine: "admin".into(),
                    name: "cfg".into(),
                    key: "a//b".into(),
                    fault: crate::mesh::error::QueryableKeyFault::EmptyChunk,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:02ae9d1c9da20fb7","code":"deploy/queryable-key-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.R","message":"machine 'admin': queryable 'cfg' declares the key 'a//b', and the key has an empty chunk. SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, `deploy/queryable-key-invalid`). Repair: write the key as `/`-separated chunks, each a literal, `*` or `**`.","actual":"a//b"}"#,
            ),
            (
                "deploy/queryable-key-duplicate",
                DeployError::QueryableKeyDuplicate {
                    machine: "admin".into(),
                    key: "config".into(),
                    first: "a".into(),
                    second: "b".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6efa1bde15bd4c1a","code":"deploy/queryable-key-duplicate","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.R","message":"machine 'admin': queryables 'a' and 'b' both declare the key 'config'. SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, `deploy/queryable-key-duplicate`). Repair: give one of them a different key, or remove one.","actual":"config"}"#,
            ),
            (
                "deploy/queryable-name-invalid",
                DeployError::QueryableNameInvalid {
                    machine: "admin".into(),
                    name: "a-b".into(),
                    fault: crate::mesh::error::QueryableNameFault::NotIdentifier,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6b91bc0f564d0245","code":"deploy/queryable-name-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.R","message":"machine 'admin': queryable 'a-b': the name is not a code identifier (an ASCII letter or `_`, then letters, digits or `_`). SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, `deploy/queryable-name-invalid`). Repair: name it with an ASCII letter or `_` followed by letters, digits or `_`, not a Rust keyword, and distinct from the machine's other queryables.","actual":"a-b"}"#,
            ),
            (
                "deploy/queryable-reply-invalid",
                DeployError::QueryableReplyInvalid {
                    machine: "admin".into(),
                    name: "cfg".into(),
                    fault: crate::mesh::error::QueryableReplyFault::NeitherBodyNorDocument,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b204edbd7b467567","code":"deploy/queryable-reply-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.R","message":"machine 'admin': queryable 'cfg': the reply states neither `body` nor `document`. SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, `deploy/queryable-reply-invalid`). Repair: state `encoding` as `type/subtype` and exactly one of `body` and `document` (a `document` is `application/json`).","actual":"cfg"}"#,
            ),
            (
                "deploy/queryable-document-invalid",
                DeployError::QueryableDocumentInvalid {
                    machine: "admin".into(),
                    name: "cfg".into(),
                    path: "endpoints".into(),
                    fault: crate::mesh::error::QueryableDocumentFault::BoundMissing {
                        attr: "max_items",
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:4ad710d19056a542","code":"deploy/queryable-document-invalid","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.R","message":"machine 'admin': queryable 'cfg', document field 'endpoints': `max_items` is required and is not declared. SCE Protocol-Synthesis RFC §5.R (Queryables a machine serves, `deploy/queryable-document-invalid`). Repair: give every field a code-identifier `name` and a type, every `string` a `max_len`, every `array` a `max_items` and `items`, and every `object` its `fields`.","actual":"endpoints"}"#,
            ),
            // ── §synth-5-K `links:` block (RFC §synth-5-K) ──
            (
                "deploy/link-driver-unknown",
                DeployError::LinkDriverUnknown {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    driver: "foo_udp".into(),
                    candidates: vec!["lwip_tcp".into(), "lwip_udp".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:29690d741179d6f1","code":"deploy/link-driver-unknown","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares driver 'foo_udp' which is unknown. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-driver-unknown`) — the build's closed-allowlist + forge `<sce:link>` cross-doc registry union does not contain this driver. Repair: pick one of [lwip_tcp, lwip_udp].","actual":"foo_udp","fix":{"kind":"replace_one_of","candidates":["lwip_tcp","lwip_udp"]}}"#,
            ),
            (
                "deploy/link-mtu-missing-on-fragmenting-link",
                DeployError::LinkMtuMissingOnFragmentingLink {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:863c8c160c2fe018","code":"deploy/link-mtu-missing-on-fragmenting-link","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares `domain_attrs.trust_class: established_session` but `mtu_bytes:` is absent. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-mtu-missing-on-fragmenting-link`) — only `established_session` trust class carries Fragment traffic (RFC §synth-5-M) and the build cannot size reassembly pool slots without the link-layer MTU. Repair: add `mtu_bytes: <bytes>` under this link entry (e.g. 1472 for UDP/IPv4 over Ethernet)."}"#,
            ),
            (
                "deploy/link-mtu-below-driver-floor",
                DeployError::LinkMtuBelowDriverFloor {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    driver: "lwip_udp".into(),
                    declared_mtu: 20,
                    driver_floor: 28,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b923c818f30343df","code":"deploy/link-mtu-below-driver-floor","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares `mtu_bytes: 20` which is below driver 'lwip_udp's minimum payload floor (28). SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-mtu-below-driver-floor`) — the driver's default minimum would override the declared value silently. Repair: raise `mtu_bytes` to >= 28, or change the driver to one with a smaller header floor.","expected":["28"],"actual":"20"}"#,
            ),
            (
                // C11-WebSocket follow-up sibling — driver↔class
                // cross-validator. Forge declares `websocket` but
                // deploy binds `lwip_tcp` whose class is `tcp`;
                // the validator surfaces the mismatch with the
                // candidate driver list (single-element: the
                // driver implementing `websocket` = `websocket_tcp`).
                "deploy/link-driver-class-mismatch",
                DeployError::LinkDriverClassMismatch(Box::new(
                    crate::mesh::error::LinkDriverClassMismatchPayload {
                        machine: "mcu_node".into(),
                        link_name: "ws_control".into(),
                        driver: "lwip_tcp".into(),
                        declared_class: "websocket".into(),
                        expected_class: "tcp".into(),
                        driver_candidates: vec!["websocket_tcp".into()],
                    },
                ))
                .into(),
                r#"{"v":1,"id":"fnv1a:4ac5fbe980bb4938","code":"deploy/link-driver-class-mismatch","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'ws_control' declares forge `<sce:link-class>websocket</sce:link-class>` but deploy.yaml binds `driver: lwip_tcp` which implements class 'tcp'. SCE Protocol-Synthesis RFC §synth-5-C + §synth-8 Q8 (`deploy/link-driver-class-mismatch`) — each core driver implements exactly one protocol class. Repair: change `driver:` to the entry matching the declared class, or change `<sce:link-class>` to match the bound driver.","actual":"lwip_tcp","fix":{"kind":"replace_one_of","candidates":["websocket_tcp"]}}"#,
            ),
            (
                "deploy/link-expected-p99-exceeds-mtu",
                DeployError::LinkExpectedP99ExceedsMtu {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    expected_p99_bytes: 2048,
                    mtu_bytes: 1472,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:04a20137542a8e63","code":"deploy/link-expected-p99-exceeds-mtu","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares `expected_p99_bytes: 2048` which exceeds `mtu_bytes: 1472`. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-expected-p99-exceeds-mtu`) — the p99 message would always fragment. Repair: lower `expected_p99_bytes` to <= `mtu_bytes`, or raise `mtu_bytes` (driver permitting), or bind a reassembly pool to this link via a forge `<sce:link>` declaration.","expected":["1472"],"actual":"2048"}"#,
            ),
            (
                "deploy/link-burst-pps-missing-on-isr-dispatch",
                DeployError::LinkBurstPpsMissingOnIsrDispatch {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ae5e6142a2e8c826","code":"deploy/link-burst-pps-missing-on-isr-dispatch","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' resolves to `rx_dispatch: isr_to_pool` but `burst_pps` is not declared. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-burst-pps-missing-on-isr-dispatch`) — ISR fast-path requires `burst_pps` to size the descriptor ring and validate the stack budget. Repair: declare `burst_pps: <pps>`, or explicitly set `rx_dispatch: worker_tick` to opt into the slower cooperative-tick path."}"#,
            ),
            (
                // Cross-doc: declared burst_pps overruns RX
                // pool drain capacity within one cooperative tick.
                "deploy/link-burst-absorption-insufficient",
                DeployError::LinkBurstAbsorptionInsufficient {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    pool_name: "rx_data_pool".into(),
                    slot_count: 16,
                    burst_pps: 50_000,
                    tick_period_us: 1000,
                    drain_per_second: 16_000,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:149ee464a43d20f6","code":"deploy/link-burst-absorption-insufficient","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares `burst_pps: 50000` against RX pool 'rx_data_pool' with `<sce:slot-count>16</sce:slot-count>` and scheduler `tick_period_us: 1000`. Effective drain capacity is 16000 pps (with the 2.0 safety factor required by SCE Protocol-Synthesis RFC §synth-5-K), insufficient for the declared burst. Repair: raise `<sce:slot-count>` on pool 'rx_data_pool', lower `scheduler.tick_period_us`, or switch `rx_dispatch: isr_to_pool` when currently `worker_tick`.","expected":["16000"],"actual":"50000"}"#,
            ),
            (
                // Cross-doc: rx_dispatch: worker_tick overruns
                // RX pool in one tick window.
                "deploy/link-rx-dispatch-worker-tick-on-high-burst",
                DeployError::LinkRxDispatchWorkerTickOnHighBurst {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    pool_name: "rx_data_pool".into(),
                    slot_count: 16,
                    burst_pps: 100_000,
                    tick_period_us: 1000,
                    arrivals_per_tick: 100,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f396cb2184d51ea2","code":"deploy/link-rx-dispatch-worker-tick-on-high-burst","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' resolves to `rx_dispatch: worker_tick` but one tick window of arrivals overruns RX pool 'rx_data_pool'. `burst_pps × tick_period_us / 1_000_000 = 100` exceeds `<sce:slot-count>16</sce:slot-count>`. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-rx-dispatch-worker-tick-on-high-burst`). Repair: switch `rx_dispatch: isr_to_pool` (descriptor-ring re-arm absorbs the burst), raise `<sce:slot-count>` on pool 'rx_data_pool' to admit the per-tick arrivals, or lower `scheduler.tick_period_us` so each window admits fewer arrivals.","expected":["16"],"actual":"100"}"#,
            ),
            (
                "deploy/link-not-declared-in-deploy",
                DeployError::LinkNotDeclaredInDeploy {
                    link_name: "udp_data".into(),
                    candidates: vec!["udp_scout".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:7769451379390caa","code":"deploy/link-not-declared-in-deploy","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"forge `<sce:link name=\"udp_data\">` declared but no `deploy.yaml::machines.<n>.links.udp_data` entry exists. Cross-doc validator (`deploy/link-not-declared-in-deploy`). Repair: add the deploy entry under one of [udp_scout] or another machine, or remove the forge link doc.","actual":"udp_data","fix":{"kind":"replace_one_of","candidates":["udp_scout"]}}"#,
            ),
            (
                "deploy/link-not-declared-in-forge",
                DeployError::LinkNotDeclaredInForge {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    candidates: vec!["udp_scout".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:68d69cab5e950a11","code":"deploy/link-not-declared-in-forge","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declared in deploy.yaml but no forge `<scxml sce:kind=\"link\" name=\"udp_data\">` document was declared/imported. Cross-doc validator (`deploy/link-not-declared-in-forge`). Repair: declare the forge link doc and import it from a statechart/worker on this machine, or pick one of [udp_scout] (forge link doc names known to this build), or remove the orphan deploy entry.","actual":"udp_data","fix":{"kind":"replace_one_of","candidates":["udp_scout"]}}"#,
            ),
            (
                // An entry that binds its link nowhere: `expected` names the two
                // keys it writes one of, and there is no `actual` to stand on.
                "deploy/link-endpoint-not-exactly-one",
                DeployError::LinkEndpointNotExactlyOne {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    written: LinkEndpointsWritten::Neither,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:75a48fe711fc8dc6","code":"deploy/link-endpoint-not-exactly-one","stage":"mesh-deploy","spec":"ADR 0111 D1","message":"machine 'mcu_node': link 'udp_data' writes neither `bind` nor `listeners`. A link is bound at one endpoint (`bind`) or at one for each listener its document names (`listeners`), so its entry writes exactly one of the two (ADR 0111, `deploy/link-endpoint-not-exactly-one`).","expected":["bind","listeners"]}"#,
            ),
            (
                // Both keys: `listeners` is the one too many, and is `actual`.
                "mesh/link-endpoint-both",
                DeployError::LinkEndpointNotExactlyOne {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    written: LinkEndpointsWritten::Both,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:16477de85c82cc34","code":"deploy/link-endpoint-not-exactly-one","stage":"mesh-deploy","spec":"ADR 0111 D1","message":"machine 'mcu_node': link 'udp_data' writes both `bind` and `listeners`. A link is bound at one endpoint (`bind`) or at one for each listener its document names (`listeners`), so its entry writes exactly one of the two (ADR 0111, `deploy/link-endpoint-not-exactly-one`).","expected":["bind","listeners"],"actual":"listeners"}"#,
            ),
            (
                // The link names `legacy` and the entry gives it no endpoint. The
                // endpoint is the deployment's to say, so the record has no fix.
                "deploy/link-listener-not-bound",
                DeployError::LinkListenerNotBound {
                    machine: "mcu_node".into(),
                    link_name: "tcp_served".into(),
                    listener: "legacy".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:e717c620fbb4043f","code":"deploy/link-listener-not-bound","stage":"mesh-deploy","spec":"ADR 0111 D1","message":"machine 'mcu_node': link 'tcp_served' gives listener 'legacy' no endpoint, and the link's document names it. The deployment binds each listener a link names (ADR 0111, `deploy/link-listener-not-bound`). Repair: write `listeners.legacy: <endpoint>` under this link, in place of `bind` where the entry writes one."}"#,
            ),
            (
                // An endpoint for a name the link does not declare: the names it
                // declares are the candidates, in the order it declares them.
                "deploy/link-listener-not-declared",
                DeployError::LinkListenerNotDeclared {
                    machine: "mcu_node".into(),
                    link_name: "tcp_served".into(),
                    listener: "legcy".into(),
                    candidates: vec!["current".into(), "legacy".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:21f337b6750fc9e4","code":"deploy/link-listener-not-declared","stage":"mesh-deploy","spec":"ADR 0111 D1","message":"machine 'mcu_node': link 'tcp_served' gives an endpoint to listener 'legcy', which the link's document does not name (it names: current, legacy). The deployment binds the listeners a link names and no other (ADR 0111, `deploy/link-listener-not-declared`). Repair: write a name the link declares, declare this one in the link's `<sce:listeners>`, or bind a link that names none at one endpoint with `bind`.","actual":"legcy","fix":{"kind":"replace_one_of","candidates":["current","legacy"]}}"#,
            ),
            (
                // A link that names no listener offers no name to choose, and a
                // `replace_one_of` of none is no record the schema reads: no fix.
                "mesh/link-listener-not-declared-by-a-link-of-none",
                DeployError::LinkListenerNotDeclared {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    listener: "current".into(),
                    candidates: vec![],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b9b770649d0635fc","code":"deploy/link-listener-not-declared","stage":"mesh-deploy","spec":"ADR 0111 D1","message":"machine 'mcu_node': link 'udp_data' gives an endpoint to listener 'current', which the link's document does not name (it names: <none>). The deployment binds the listeners a link names and no other (ADR 0111, `deploy/link-listener-not-declared`). Repair: write a name the link declares, declare this one in the link's `<sce:listeners>`, or bind a link that names none at one endpoint with `bind`.","actual":"current"}"#,
            ),
            (
                // Parse-time typo guard for the policy enum.
                // FixCarriesCandidates over StageCopyPolicy::ALL.
                "deploy/stage-copy-policy-unknown",
                DeployError::StageCopyPolicyUnknown {
                    machine: "mcu_node".into(),
                    value: "errr".into(),
                    candidates: vec![
                        "warn".into(),
                        "error".into(),
                        "forbid".into(),
                    ],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:5ca8faec9e11c481","code":"deploy/stage-copy-policy-unknown","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': `pool_defaults.stage_copy_policy: errr` is not a known policy. SCE Protocol-Synthesis RFC §synth-5-K (`deploy/stage-copy-policy-unknown`) — closed-set typo guard. Repair: pick one of [warn, error, forbid].","actual":"errr","fix":{"kind":"replace_one_of","candidates":["warn","error","forbid"]}}"#,
            ),
            // ── Anti-flood + stateless_accept (RFC §synth-5-K) ──
            (
                "deploy/session-arming-quota-missing",
                DeployError::SessionArmingQuotaMissing {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f5f597205aa5b0e5","code":"deploy/session-arming-quota-missing","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' declares `trust_class: session_arming` but no `session_arming_quota`. SCE Protocol-Synthesis RFC §synth-5-K — without a cap an attacker can fill every `Accepting.*` slot. Repair: declare `session_arming_quota: <count>` (MCU recommended 8, AP recommended 32 per §synth-5-K)."}"#,
            ),
            (
                "deploy/accept-rate-config-missing",
                DeployError::AcceptRateConfigMissing {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                    missing_fields: "accept_rate_per_sec, accept_rate_burst".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6fbd647f1bd1aeb1","code":"deploy/accept-rate-config-missing","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' declares `trust_class: session_arming` but missing accept-rate config: accept_rate_per_sec, accept_rate_burst. SCE Protocol-Synthesis RFC §synth-5-K — token-bucket rate-limit is required to prevent half-open quota saturation. Repair: declare both `accept_rate_per_sec` and `accept_rate_burst` (§synth-5-K recommends defaults `accept_rate_per_sec: 4` MCU / `16` AP and `accept_rate_burst: 2 × accept_rate_per_sec`).","actual":"accept_rate_per_sec, accept_rate_burst"}"#,
            ),
            (
                "deploy/session-arming-fields-on-non-arming-link",
                DeployError::SessionArmingFieldsOnNonArmingLink {
                    machine: "mcu_node".into(),
                    link_name: "udp_data".into(),
                    trust_class: "established_session".into(),
                    offending_fields: "session_arming_quota".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a981ec0d75389842","code":"deploy/session-arming-fields-on-non-arming-link","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_data' declares `trust_class: established_session` but anti-flood / stateless_accept fields are present (session_arming_quota). SCE Protocol-Synthesis RFC §synth-5-K — `Accepting.*` is never instantiated on this trust class so the fields are dead config (suggests author confusion about which link is the listener). Repair: change `trust_class` to `session_arming` on link 'udp_data' if it is in fact the listener, or remove the dead fields.","actual":"established_session"}"#,
            ),
            (
                "deploy/stateless-accept-required-on-untrusted-source",
                DeployError::StatelessAcceptRequiredOnUntrustedSource {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:06e17061b74e6486","code":"deploy/stateless-accept-required-on-untrusted-source","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' declares `domain_attrs.untrusted_source: true` but no `stateless_accept` block. SCE Protocol-Synthesis RFC §synth-5-K — links exposed to networks the deployment does not control must use HMAC cookies to prevent stateful spoofing. Repair: add a `stateless_accept:` block with `mode`, `cookie_lifetime_ms`, `key_rotation_s`, `hmac_extern`, `rng_extern` per §synth-5-K, or set `untrusted_source: false` if the link is on a controlled network."}"#,
            ),
            (
                "deploy/stateless-accept-key-rotation-shorter-than-lifetime",
                DeployError::StatelessAcceptKeyRotationShorterThanLifetime {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                    key_rotation_s: 30,
                    cookie_lifetime_ms: 30_000,
                    rotation_ms: 30_000,
                    lifetime_doubled: 60_000,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:16e83b54ae5813fa","code":"deploy/stateless-accept-key-rotation-shorter-than-lifetime","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' `stateless_accept.key_rotation_s: 30` × 1000 ≤ 2 × `cookie_lifetime_ms: 30000` (30000 ≤ 60000). SCE Protocol-Synthesis RFC §synth-5-K — the previous-key honor window cannot bridge a rotation, so handshakes near rotation boundaries get spurious cookie rejection. Repair: raise `key_rotation_s` to > `2 × cookie_lifetime_ms / 1000`, or lower `cookie_lifetime_ms` to < `key_rotation_s × 500`.","expected":["60000"],"actual":"30000"}"#,
            ),
            (
                "deploy/session-arming-quota-vs-peer-table-invariant-violated",
                DeployError::SessionArmingQuotaVsPeerTableInvariantViolated {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                    session_arming_quota: 8,
                    max_handshake_time_s: 2,
                    peer_table_capacity: 8,
                    product: 16,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:4fea7d1c968b2879","code":"deploy/session-arming-quota-vs-peer-table-invariant-violated","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' `session_arming_quota: 8` × `stateless_accept.max_handshake_time_s: 2` > `stateless_accept.peer_table.capacity: 8` (16 > 8). SCE Protocol-Synthesis RFC §synth-5-K — a slow legitimate handshake can be evicted under attack when the attacker churns the quota faster than the per-peer table can absorb. Repair: raise `peer_table.capacity` to ≥ 16, or lower `session_arming_quota` or `max_handshake_time_s` so the product fits the table.","expected":["8"],"actual":"16"}"#,
            ),
            (
                "deploy/stateless-accept-extern-not-whitelisted",
                DeployError::StatelessAcceptExternNotWhitelisted {
                    machine: "mcu_node".into(),
                    link_name: "udp_listener".into(),
                    extern_name: "my_custom_hmac".into(),
                    role: "hmac".into(),
                    candidates: vec![
                        "__sce_intrinsic_cookie_hmac_sha256".to_string(),
                        "__sce_intrinsic_csprng".to_string(),
                    ],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:023288f561f5a592","code":"deploy/stateless-accept-extern-not-whitelisted","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.K","message":"machine 'mcu_node': link 'udp_listener' `stateless_accept.hmac_extern: my_custom_hmac` not present in the §5.I baseline intrinsics whitelist AND not declared in any loaded `target_plugin`. SCE Protocol-Synthesis RFC §synth-5-K — `hmac_extern` and `rng_extern` symbols must come from the baseline registry or a target-plugin entry. Repair: spell the symbol exactly as it appears in the baseline registry or add the symbol to a loaded target-plugin file.","actual":"my_custom_hmac","fix":{"kind":"replace_one_of","candidates":["__sce_intrinsic_cookie_hmac_sha256","__sce_intrinsic_csprng"]}}"#,
            ),
            (
                "timer/slot-overflow",
                DeployError::TimerSlotOverflow {
                    machine: "mcu_node".into(),
                    timer_count: 5,
                    wheel_depth: 4,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f5757abc38261115","code":"timer/slot-overflow","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.D","message":"machine 'mcu_node': declared 5 timers under machines.mcu_node.timers, but scheduler.timer_wheel_depth = 4 slots cannot accommodate them. SCE Protocol-Synthesis RFC §synth-5-D (`timer/slot-overflow`) — the static timer wheel is sized at compile time. Repair: raise `scheduler.timer_wheel_depth`, remove excess timers, or switch to `scheduler.kind: tokio` / `rt` to inherit host runtime timer scheduling.","expected":["4"],"actual":"5"}"#,
            ),
            (
                // RFC §synth-5-N: MCU cooperative scheduler slot
                // overrun. NeutralOrDeterministic — three-axis repair
                // (raise per_link_budget, lower tick_period, drop a
                // link).
                "link/concurrent-count-exceeds-scheduler-slots",
                DeployError::LinkConcurrentCountExceedsSchedulerSlots {
                    machine: "mcu_node".into(),
                    link_count: 4,
                    slot_count: 2,
                    tick_period_us: 1000,
                    per_link_budget_us: 500,
                }
                .into(),
                // Hash placeholder — patched by byte-stability assertion.
                r#"{"v":1,"id":"fnv1a:e23d9c6761cfacc7","code":"link/concurrent-count-exceeds-scheduler-slots","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.N","message":"machine 'mcu_node' (MCU): 4 links declared but the cooperative scheduler accommodates only 2 per-tick slots (`floor(tick_period_us 1000 / per_link_budget_us 500) = 2`). SCE Protocol-Synthesis RFC §synth-5-N — more links than the cooperative scheduler can accommodate. Repair: raise `per_link_budget_us`, lower `tick_period_us`, or remove a link declaration from `machines.<m>.links`.","expected":["2"],"actual":"4"}"#,
            ),
            (
                // RFC §synth-5-N: per-link budget can't fit one
                // tick. NeutralOrDeterministic — two-axis repair.
                "link/per-link-budget-exceeds-tick-period",
                DeployError::LinkPerLinkBudgetExceedsTickPeriod {
                    machine: "mcu_node".into(),
                    per_link_budget_us: 2000,
                    tick_period_us: 1000,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b3df0736b5b45af5","code":"link/per-link-budget-exceeds-tick-period","stage":"mesh-deploy","spec":"SCE Protocol-Synthesis RFC §5.N","message":"machine 'mcu_node': `scheduler.per_link_budget_us: 2000` exceeds `scheduler.tick_period_us: 1000`. SCE Protocol-Synthesis RFC §synth-5-N — a single link's budget cannot exceed the entire cooperative tick. Repair: lower `per_link_budget_us` to ≤ `tick_period_us`, or raise `tick_period_us`.","expected":["1000"],"actual":"2000"}"#,
            ),
            (
                "mesh/external-read",
                ExternalConfigError::Read {
                    path: "vsomeip.json".into(),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:aa558451e9e2d96a","code":"mesh/external-read","stage":"mesh-external","message":"cannot read external config 'vsomeip.json': entity not found","actual":"vsomeip.json"}"#,
            ),
            (
                "mesh/external-parse",
                ExternalConfigError::Parse {
                    path: "vsomeip.json".into(),
                    reason: "expected `}` at line 5".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:bb3ddd8b1609d557","code":"mesh/external-parse","stage":"mesh-external","message":"external config 'vsomeip.json' parse error: expected `}` at line 5"}"#,
            ),
            (
                "mesh/external-unresolved-names",
                ExternalConfigError::UnresolvedNames {
                    machine: "ecu_a".into(),
                    config_path: "vsomeip.json".into(),
                    missing: vec![UnresolvedName {
                        kind: "service",
                        name: "motor".into(),
                        context: None,
                    }],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:087408c4f27fcc9f","code":"mesh/external-unresolved-names","stage":"mesh-external","message":"deploy.yaml for machine 'ecu_a' references SOME/IP entities that do not exist in\nvsomeip.json:\n  - service \"motor\" → no match"}"#,
            ),
            (
                "mesh/external-ambiguous-event-group",
                ExternalConfigError::AmbiguousEventGroup {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    config_path: "vsomeip.json".into(),
                    event_group: "overspeed".into(),
                    count: 3,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:9bca8939ab487cd2","code":"mesh/external-ambiguous-event-group","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' references event_group 'overspeed' in 'vsomeip.json', which contains 3 events. Per-event fanout is not yet supported; declare a single-event group or add a per-event binding.","expected":["1"],"actual":"3"}"#,
            ),
            (
                "mesh/external-empty-event-group",
                ExternalConfigError::EmptyEventGroup {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    config_path: "vsomeip.json".into(),
                    event_group: "overspeed".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:80fb287b140e259b","code":"mesh/external-empty-event-group","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' references event_group 'overspeed' in 'vsomeip.json', which has no events declared. Add the event id in vsomeip.json."}"#,
            ),
            (
                "mesh/external-named-reference-without-config",
                ExternalConfigError::NamedReferenceWithoutConfig {
                    machine: "ecu_a".into(),
                    device: "dev0".into(),
                    target: "#motor".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:66693396e8f7200e","code":"mesh/external-named-reference-without-config","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' uses name-based SOME/IP references but device 'dev0' does not declare 'transports.someip.config:'. Add the vsomeip.json path to the device's transports block."}"#,
            ),
            (
                "mesh/external-reserved-someip-id-keys",
                ExternalConfigError::ReservedSomeipIdKeys {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    transport: "someip".into(),
                    fields: vec!["service_id", "method_id"],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:7fad79aaf5b8d7e8","code":"mesh/external-reserved-someip-id-keys","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' (transport: someip) uses reserved SOME/IP numeric-ID key(s) [\"service_id\", \"method_id\"]. deploy.yaml does not declare numeric IDs directly — for SOME/IP bindings reference names against `transports.someip.config:` (vsomeip.json); on other transports remove these keys.","fix":{"kind":"remove_fields","location":"machines.ecu_a.bindings.#motor","fields":["service_id","method_id"]}}"#,
            ),
            (
                "mesh/external-someip-field-on-non-someip-transport",
                ExternalConfigError::SomeipFieldOnNonSomeipTransport {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    transport: "zenoh_keyexpr".into(),
                    fields: vec!["service", "method"],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ea6a85d1fd598ca7","code":"mesh/external-someip-field-on-non-someip-transport","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' uses transport 'zenoh_keyexpr' but declares SOME/IP-only fields [\"service\", \"method\"]. Either change the transport to 'someip' or remove the SOME/IP-specific fields.","actual":"zenoh_keyexpr","fix":{"kind":"replace_with","to":"someip"}}"#,
            ),
            (
                "mesh/external-conflicting-event-schema",
                ExternalConfigError::ConflictingEventSchema {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    flat_fields: vec!["method", "event_group"],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:85d4a28ba6402f73","code":"mesh/external-conflicting-event-schema","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' declares both flat fields ([\"method\", \"event_group\"]) and an 'events:' block. These are mutually exclusive — use 'events:' for per-event mappings, or the flat fields for a single mapping shared by every event on this target."}"#,
            ),
            (
                "mesh/external-conflicting-event-field-kinds",
                ExternalConfigError::ConflictingEventFieldKinds {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    event: "brake.activate".into(),
                    fields: vec!["method".into(), "getter".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b020ea734bf7eacc","code":"mesh/external-conflicting-event-field-kinds","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' event 'brake.activate' sets multiple field kinds ([\"method\", \"getter\"]). Each per-event entry must declare exactly one of method / event_group / getter / setter."}"#,
            ),
            (
                "mesh/external-empty-event-entry",
                ExternalConfigError::EmptyEventEntry {
                    machine: "ecu_a".into(),
                    target: "#motor".into(),
                    event: "brake.activate".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:1c24ba9d4506b785","code":"mesh/external-empty-event-entry","stage":"mesh-external","message":"machine 'ecu_a': binding '#motor' event 'brake.activate' declares no field. Each per-event entry must set exactly one of method / event_group / getter / setter."}"#,
            ),
            (
                "mesh/topology-unresolved-targets",
                TopologyError::UnresolvedTargets {
                    machine: "ecu_a".into(),
                    targets: vec![TargetId::new("#motor").unwrap()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:7cf5ee3bd9f38fc1","code":"mesh/topology-unresolved-targets","stage":"mesh-topology","spec":"SCE Mesh §9","message":"unresolved send targets for machine 'ecu_a': #motor. Each <send target=\"...\"> in SCXML must have a corresponding binding in deploy.yaml"}"#,
            ),
            (
                "mesh/topology-machine-not-found",
                TopologyError::MachineNotFound {
                    machine: "ecu_z".into(),
                    available: vec!["ecu_a".into(), "ecu_b".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:24627485b3d1728d","code":"mesh/topology-machine-not-found","stage":"mesh-topology","spec":"SCE Mesh §14","message":"machine 'ecu_z' not found in deploy.yaml topology. Available: ecu_a, ecu_b","actual":"ecu_z","fix":{"kind":"replace_one_of","candidates":["ecu_a","ecu_b"]}}"#,
            ),
            (
                "mesh/topology-receiver-not-declared",
                TopologyError::ReceiverNotDeclared {
                    sender: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    receiver: "motor".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:0df0ff337a608f8b","code":"mesh/topology-receiver-not-declared","stage":"mesh-topology","spec":"SCE Mesh §9","message":"machine 'ecu_a' sends to '#motor' but no machine 'motor' is declared in deploy.yaml. Add the receiver under topology.*.machines with its `source:` path.","actual":"motor"}"#,
            ),
            (
                "mesh/topology-absolute-source-path",
                TopologyError::AbsoluteSourcePath {
                    machine: "motor".into(),
                    path: "/absolute/path.scxml".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d48777da2ca3f441","code":"mesh/topology-absolute-source-path","stage":"mesh-topology","message":"machine 'motor' has absolute source path '/absolute/path.scxml'. Use a path relative to the deploy.yaml file instead.","actual":"/absolute/path.scxml"}"#,
            ),
            (
                "mesh/topology-receiver-source-read",
                TopologyError::ReceiverSourceRead {
                    machine: "motor".into(),
                    path: "motor.scxml".into(),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b607ba8f6eede073","code":"mesh/topology-receiver-source-read","stage":"mesh-topology","message":"cannot read receiver SCXML 'motor.scxml' (for machine 'motor'): entity not found. Check the `source:` field in deploy.yaml for this machine.","actual":"motor.scxml"}"#,
            ),
            (
                "mesh/topology-receiver-source-parse",
                TopologyError::ReceiverSourceParse {
                    machine: "motor".into(),
                    path: "motor.scxml".into(),
                    reason: "unexpected end tag".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:665c9e5b41ae8ce7","code":"mesh/topology-receiver-source-parse","stage":"mesh-topology","message":"cannot parse receiver SCXML 'motor.scxml' (for machine 'motor'): unexpected end tag"}"#,
            ),
            (
                "mesh/topology-uncovered-events",
                TopologyError::UncoveredEvents {
                    sender: "ecu_a".into(),
                    findings: vec![EventCoverageWarning {
                        sender: "ecu_a".into(),
                        target: TargetId::new("#motor").unwrap(),
                        event: "brake.activate".into(),
                    }],
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:40828afc2df752c2","code":"mesh/topology-uncovered-events","stage":"mesh-topology","spec":"SCE Mesh §9","message":"event coverage violations in machine 'ecu_a':\n  - send target=\"#motor\" event=\"brake.activate\" has no matching transition in 'motor'\nEach <send event=\"X\"> must have a matching <transition event=\"X\"> in the receiver. Fix: add the missing transition in the receiver, or correct the event name in the sender."}"##,
            ),
            (
                "mesh/topology-pattern-capability-violation",
                TopologyError::PatternCapabilityViolation {
                    sender: "ecu_a".into(),
                    violations: vec![PatternViolation {
                        state: "on".into(),
                        target: TargetId::new("#motor").unwrap(),
                        event: "service.request.stop".into(),
                        pattern: CommunicationPattern::ServiceRequest,
                        required: TransportCapability::RequestReply,
                        transport: "local_fire_forget".into(),
                    }],
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:1facc4cb6fb444ba","code":"mesh/topology-pattern-capability-violation","stage":"mesh-topology","spec":"SCE Mesh §9","message":"pattern capability violations in machine 'ecu_a':\n  - send target=\"#motor\" event=\"service.request.stop\" uses pattern 'service.request' (requires request/reply capability), but transport 'local_fire_forget' does not support it\nEach communication pattern must be supported by the bound transport. Fix: change the transport in deploy.yaml, or use a different event pattern."}"##,
            ),
            (
                "mesh/missing-binding-field",
                TopologyError::MissingBindingField {
                    machine: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    transport: "someip".into(),
                    field: "service".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d7ba280d1556705e","code":"mesh/topology-missing-binding-field","stage":"mesh-topology","spec":"SCE Mesh §14","message":"machine 'ecu_a': binding for '#motor' (transport: someip) is missing required field 'service'. Add 'service:' to the binding in deploy.yaml.","fix":{"kind":"add_attribute","element":"machines.ecu_a.bindings.#motor","attr":"service"}}"#,
            ),
            (
                "mesh/topology-invalid-binding-field",
                TopologyError::InvalidBindingField {
                    machine: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    transport: "shm".into(),
                    field: "size".into(),
                    reason: "must be a power of two".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:17263f5574103176","code":"mesh/topology-invalid-binding-field","stage":"mesh-topology","spec":"SCE Mesh §14","message":"machine 'ecu_a': binding '#motor' (transport: shm) has invalid 'size': must be a power of two"}"#,
            ),
            (
                "mesh/topology-binding-without-authenticator",
                TopologyError::BindingWithoutAuthenticator {
                    machine: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    transport: "https".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ab88acfe148a4c4b","code":"mesh/topology-binding-without-authenticator","stage":"mesh-topology","spec":"SCE Mesh §14","message":"machine 'ecu_a': binding '#motor' (transport: https) names no authenticator, so any caller could claim a name and read its mailbox. Add 'authenticator:' with one of bearer, install, mtls to the binding in deploy.yaml.","fix":{"kind":"add_attribute","element":"machines.ecu_a.bindings.#motor","attr":"authenticator"}}"#,
            ),
            (
                "mesh/topology-request-over-one-way-binding",
                TopologyError::RequestOverOneWayBinding {
                    machine: "rooms".into(),
                    target: TargetId::new("#guest").unwrap(),
                    binding: crate::mesh::error::OneWayBinding::Store,
                    state: "asking".into(),
                    invoke: "ask".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d8b087d30051e2b4","code":"mesh/topology-request-over-one-way-binding","stage":"mesh-topology","spec":"ADR 0182 D5","message":"machine 'rooms': the request `<invoke type=\"sce:mesh-rpc\">` 'ask' of state 'asking' is reached over binding '#guest' (transport: store), which carries one-way sends: a request held for its reply would end at a restore. Send the command with `<send>` and take its result as a later send to `_event.origin`, or bind '#guest' over a transport that carries a request.","actual":"ask"}"#,
            ),
            (
                "mesh/event-binding-unused",
                TopologyError::EventBindingUnused {
                    machine: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    event: "legacy.ping".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:4fdd02e5a9781de8","code":"mesh/topology-event-binding-unused","stage":"mesh-topology","spec":"SCE Mesh §14","message":"machine 'ecu_a': binding '#motor' declares events.legacy.ping in deploy.yaml, but the SCXML model never sends 'legacy.ping' to this target. Remove the unused entry, or correct the event name.","actual":"legacy.ping","fix":{"kind":"remove_fields","location":"machines.ecu_a.bindings.#motor.events","fields":["legacy.ping"]}}"#,
            ),
            (
                "mesh/topology-ordering-cannot-be-guaranteed",
                TopologyError::OrderingCannotBeGuaranteed {
                    machine: "ecu_a".into(),
                    target: TargetId::new("#motor").unwrap(),
                    transport: "can".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:ad421a502df8f70d","code":"mesh/topology-ordering-cannot-be-guaranteed","stage":"mesh-topology","spec":"SCE Mesh §10.6","message":"machine 'ecu_a': binding for '#motor' (transport: can) declares `ordering: required`, but 'can' is a broadcast bus whose semantics do not support per-(sender, receiver) sequence reconstruction (SCE Mesh §10.6.2). Either change the transport to a point-to-point one (e.g. local, shm, custom_tcp, someip, zenoh_keyexpr) or remove the `ordering: required` declaration from this binding.","actual":"can"}"#,
            ),
            (
                "mesh/topology-pool-param-name-missing",
                TopologyError::PoolParamNameMissing {
                    machine: "brake".into(),
                    target: TargetId::new("#player").unwrap(),
                    state: "s".into(),
                    invoke_id: "_invoke_0".into(),
                    missing: vec!["id".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:a5b1eb818d07e3a7","code":"mesh/topology-pool-param-name-missing","stage":"mesh-topology","spec":"SCE Mesh §14.4","message":"machine 'brake': binding '#player' declares a runtime pool that needs <param> values [\"id\"] at every using <invoke>, but invoke '_invoke_0' in state 's' does not supply [\"id\"]. Add the missing <param>(s) to that invoke, or drop the placeholder / `instance_from:` from the binding.","actual":"_invoke_0"}"#,
            ),
            (
                "mesh/topology-open-machine-named-literally",
                TopologyError::OpenMachineNamedLiterally {
                    machine: "rooms".into(),
                    state: "open".into(),
                    target: TargetId::new("#phone").unwrap(),
                    written: r##"<send target="#phone">"##.into(),
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:22d614e5eaf3976b","code":"mesh/topology-open-machine-named-literally","stage":"mesh-topology","spec":"ADR 0113 D2","message":"state 'open' of machine 'rooms': `<send target=\"#phone\">` names machine 'phone', which runs as an open set of instances (`instances: open`), so the literal names none of them. Address an instance by the origin its event carried: `<send targetexpr=\"_event.origin\">`, or a data item that kept that origin (docs/adr/0113, D2)","actual":"#phone"}"##,
            ),
            (
                "mesh/topology-instance-named-literally",
                TopologyError::InstanceNamedLiterally {
                    machine: "rooms".into(),
                    state: "open".into(),
                    address: "mesh://phone/a1".into(),
                    written: r##"<send target="mesh://phone/a1">"##.into(),
                    required: false,
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:5e28e76c619e34a3","code":"mesh/topology-open-machine-named-literally","stage":"mesh-topology","spec":"ADR 0113 D2","message":"state 'open' of machine 'rooms': `<send target=\"mesh://phone/a1\">` names an instance of machine 'phone', whose instances act for persons (`members.person`), and the address does not say for whom it was given, so what is sent to it reaches nobody. Address an instance by the origin its event carried: `<send targetexpr=\"_event.origin\">`, or a data item that kept that origin, or whoever stands there for nobody by `mesh://phone/a1;for=nobody` (docs/adr/0116, the amendment of 2026-12-28)","actual":"mesh://phone/a1"}"##,
            ),
            (
                "validation/blob-reference",
                TopologyError::ReferenceOutOfReach {
                    machine: "rooms".into(),
                    state: "lobby".into(),
                    target: "#board".into(),
                    field: "cover".into(),
                    peer: NoWayToTheStore::Transport("wss".into()),
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:693a82cca87c5e3b","code":"validation/blob-reference","stage":"mesh-topology","spec":"ADR 0153 D7","message":"state 'lobby' of machine 'rooms': `<send target=\"#board\">` carries in `cover` a reference to a blob, which stays in the store of this machine, and a peer bound over `wss` has no way to ask that store for it: bind the peer over `https`, whose clients read a blob by its reference, or send the peer an event without one (docs/adr/0153, D3)","actual":"cover"}"##,
            ),
            (
                "mesh/topology-origin-past-bound",
                TopologyError::OriginPastBound {
                    machine: "rooms".into(),
                    open: "phone".into(),
                    store: Box::new(crate::forge::static_datamodel::OriginStore {
                        state: "lobby".into(),
                        statement: r##"<assign location="placer">"##.into(),
                        written: "_event.origin".into(),
                        holds: 96,
                        needs: 104,
                    }),
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:c24a1c027f27539a","code":"mesh/topology-origin-past-bound","stage":"mesh-topology","spec":"ADR 0116","message":"state 'lobby' of machine 'rooms': <assign location=\"placer\"> puts `_event.origin` into a place of at most 96 bytes, and with the address of an instance of machine 'phone' that acts for a person that is up to 104: an instance chooses its own id, so the statement would fail for some of them. Give the place a bound of at least 104 (docs/adr/0116, the amendment of 2026-12-28)","actual":"96","fix":{"kind":"replace_with","to":"104"}}"##,
            ),
            (
                "mesh/topology-subscription-source-unbound",
                TopologyError::SubscriptionSourceUnbound {
                    machine: "brake".into(),
                    source_target: "#ghost".into(),
                    available: vec![
                        TargetId::new("#motor").unwrap(),
                        TargetId::new("#chassis").unwrap(),
                    ],
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:899faa900fbcb018","code":"mesh/topology-subscription-source-unbound","stage":"mesh-topology","spec":"SCE Mesh §13","message":"machine 'brake': subscription source '#ghost' has no matching binding. Available: #motor, #chassis. Add the source to machines.brake.bindings:, or drop the subscription from machines.brake.subscriptions:.","actual":"#ghost","fix":{"kind":"replace_one_of","candidates":["#motor","#chassis"]}}"##,
            ),
            (
                "mesh/topology-machine-lifetime-subscription-unsupported",
                TopologyError::MachineLifetimeSubscriptionUnsupported {
                    machine: "brake".into(),
                    source_target: TargetId::new("#motor").unwrap(),
                    event: "event.notification.status".into(),
                    transport: "someip".into(),
                    // Read from the registry exactly as the raise site
                    // does, so a flag flip lands here as a golden diff
                    // rather than as a message nobody re-read.
                    realised_transports:
                        crate::mesh::transport::machine_lifetime_subscribe_alternatives(),
                }
                .into(),
                r##"{"v":1,"id":"fnv1a:a66a86a130ed11be","code":"mesh/topology-machine-lifetime-subscription-unsupported","stage":"mesh-topology","spec":"SCE Mesh §13","message":"machine 'brake': subscription on source '#motor' for event 'event.notification.status' uses transport 'someip', which does not support the machine-lifetime subscription path in this build. Transports that do realise it: 'someip', 'zenoh_keyexpr', 'custom_tcp', 'dds'. Move the binding to one of those, or drop the subscription from machines.brake.subscriptions:.","actual":"someip"}"##,
            ),
            (
                "mesh/codegen-unsupported-language",
                CodegenError::UnsupportedLanguage("ruby".into()).into(),
                r#"{"v":1,"id":"fnv1a:7d6e0a4752f9975b","code":"mesh/codegen-unsupported-language","stage":"mesh-codegen","spec":"SCE Mesh §7","message":"mesh codegen not yet supported for language 'ruby'","actual":"ruby","fix":{"kind":"replace_one_of","candidates":["rust","cpp","kotlin","swift"]}}"#,
            ),
            (
                "mesh/codegen-unsupported-transport",
                CodegenError::UnsupportedTransport {
                    transport: "carrier_pigeon".into(),
                    target: TargetId::new("#motor").unwrap(),
                    served: crate::mesh::transport::ServiceKind::CppTemplate,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:aa145685cde035e6","code":"mesh/codegen-unsupported-transport","stage":"mesh-codegen","spec":"SCE Mesh §8","message":"transport 'carrier_pigeon' has no C++ template arm (target '#motor')","actual":"carrier_pigeon","fix":{"kind":"replace_one_of","candidates":["local","shm","someip","zenoh_keyexpr","custom_tcp","dds","https"]}}"#,
            ),
            (
                "mesh/codegen-template-read",
                CodegenError::TemplateRead {
                    path: "mesh/someip.cpp.jinja2".into(),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:5a1fa3fbe4418aba","code":"mesh/codegen-template-read","stage":"mesh-codegen","message":"cannot read mesh template 'mesh/someip.cpp.jinja2': entity not found","actual":"mesh/someip.cpp.jinja2"}"#,
            ),
            (
                "mesh/codegen-template-render",
                CodegenError::TemplateRender("unknown filter `upper_camel`".into()).into(),
                r#"{"v":1,"id":"fnv1a:17464f8403ad70d9","code":"mesh/codegen-template-render","stage":"mesh-codegen","message":"mesh template render error: unknown filter `upper_camel`"}"#,
            ),
            (
                "mesh/codegen-event-name-collision",
                CodegenError::EventNameCollision {
                    target: TargetId::new("#motor").unwrap(),
                    suffix: "SERVICE_REQUEST_X".into(),
                    events: vec!["service.request.x".into(), "service-request-x".into()],
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:97c61b17b678ca97","code":"mesh/codegen-event-name-collision","stage":"mesh-codegen","message":"target '#motor': SCXML events [\"service.request.x\", \"service-request-x\"] both map to the same C++ constant suffix 'SERVICE_REQUEST_X'. Rename one of the events (or use a per-event explicit mapping) so generated constants are unique.","actual":"SERVICE_REQUEST_X"}"#,
            ),
            (
                "mesh/codegen-pool-with-rpc-client-unsupported (mesh-rpc)",
                CodegenError::PoolWithRpcClientUnsupported {
                    machine: "motor_pool".into(),
                    kind: RpcClientKind::MeshRpc,
                }
                .into(),
                // Hash placeholder — the byte-stability assertion replaces
                // it with the runtime-observed value on first failure.
                // Shape + message are the contract.
                r#"{"v":1,"id":"fnv1a:3386d55e1a264fda","code":"mesh/codegen-pool-with-rpc-client-unsupported","stage":"mesh-codegen","message":"machine 'motor_pool': SOME/IP server pool (`server.instances: [...]` with more than one entry) cannot be combined with `<invoke type=\"sce:mesh-rpc\">` in the same router. Router-scoped correlation tables (`invoke_correlation_` / `active_invokes_` / `pending_rpcs_`) cannot safely alias across hosted sessions. Either remove the RPC client site(s) from this machine or reduce `server.instances:` to a single instance. See SCE_MESH.md §14.4.","actual":"motor_pool"}"#,
            ),
            (
                "mesh/codegen-pool-with-rpc-client-unsupported (someip-rpc-request)",
                CodegenError::PoolWithRpcClientUnsupported {
                    machine: "motor_pool".into(),
                    kind: RpcClientKind::SomeipRpcRequest,
                }
                .into(),
                // Distinct `id` from the MeshRpc arm above because the
                // rejection kind is part of `key_fragments`. Keeps the
                // two arms independently traceable downstream.
                r#"{"v":1,"id":"fnv1a:2b42825f2462bed8","code":"mesh/codegen-pool-with-rpc-client-unsupported","stage":"mesh-codegen","message":"machine 'motor_pool': SOME/IP server pool (`server.instances: [...]` with more than one entry) cannot be combined with SOME/IP `<send>` RpcRequest in the same router. Router-scoped correlation tables (`invoke_correlation_` / `active_invokes_` / `pending_rpcs_`) cannot safely alias across hosted sessions. Either remove the RPC client site(s) from this machine or reduce `server.instances:` to a single instance. See SCE_MESH.md §14.4.","actual":"motor_pool"}"#,
            ),
            (
                "mesh/codegen-host-core-unsupported",
                CodegenError::HostCoreUnsupported {
                    machine: "calendar".into(),
                    feature: crate::mesh::error::HostCoreGap::ServerBlock {
                        transport: "zenoh_keyexpr".into(),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:b7033381df436a0b","code":"mesh/codegen-host-core-unsupported","stage":"mesh-codegen","spec":"SCE Mesh §19","message":"machine 'calendar' declares a `server:` block on transport 'zenoh_keyexpr', which the host Mesh cores do not carry (SCE_MESH.md §mesh-19). Generate this machine with `--lang cpp`, or remove it from deploy.yaml.","actual":"calendar"}"#,
            ),
            (
                "mesh/codegen-cpp-router-unsupported",
                CodegenError::CppRouterUnsupported {
                    machine: "calendar".into(),
                    feature: crate::mesh::error::CppRouterGap::AcceptingSide {
                        transport: "https".into(),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:5c231b0547bb72c5","code":"mesh/codegen-cpp-router-unsupported","stage":"mesh-codegen","spec":"SCE Mesh §10.4","message":"machine 'calendar' declares a binding that accepts (`listen:`) on transport 'https', which the generated C++ router does not carry: its arm for 'https' is the side that dials (`url:`). Generate this machine with `--lang rust`, or make it the side that dials.","actual":"calendar"}"#,
            ),
            (
                "mesh/codegen-keyed-pool-unsupported",
                CodegenError::KeyedPoolUnsupported {
                    machine: "rooms".into(),
                    backend: "cpp".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f158097a4217dc2e","code":"mesh/codegen-keyed-pool-unsupported","stage":"mesh-codegen","spec":"SCE Mesh §14.4","message":"machine 'rooms' declares `sessions:`, a keyed pool of sessions, which the cpp Mesh core does not serve (SCE_MESH.md §mesh-14.4). Generate this machine with `--lang rust`, whose host core serves it, with `--lang c11` or `--lang rust --no-std`, which keep it in storage the host lends, or remove `sessions:` from deploy.yaml.","actual":"rooms"}"#,
            ),
            (
                "mesh/codegen-keyed-pool-unsupported",
                CodegenError::BoundedKeyedPoolUnsupported {
                    machine: "rooms".into(),
                    backend: "c11".into(),
                    part: crate::mesh::error::BoundedPoolGap::KeyFromField {
                        field: "room".into(),
                    },
                }
                .into(),
                // Distinct `id` from the arm above: the backend and the part the
                // pool in lent storage does not serve are in `key_fragments`.
                r#"{"v":1,"id":"fnv1a:a850bbe6994f778e","code":"mesh/codegen-keyed-pool-unsupported","stage":"mesh-codegen","spec":"SCE Mesh §14.4","message":"machine 'rooms' is served as a keyed pool (`sessions:`) with `key_from: data.room`, which the c11 pool kept in storage its host lends does not serve (SCE_MESH.md §mesh-14.4; docs/adr/0113, D7). Generate this machine with `--lang rust` and without `--no-std`, whose host core serves it, or key the pool with `key_from: client`, the name the host gives each input.","actual":"rooms"}"#,
            ),
            (
                "mesh/codegen-durable-receipt-unsupported",
                CodegenError::DurableReceiptUnsupported {
                    machine: "calendar".into(),
                    backend: "cpp".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:5ce07e1021118305","code":"mesh/codegen-durable-receipt-unsupported","stage":"mesh-codegen","spec":"SCE Mesh §10.11","message":"machine 'calendar' declares `persistence: checkpoint` or a binding with `receipt: durable`, which the cpp Mesh core does not keep (SCE_MESH.md section 10.11). Generate this machine with `--lang rust`, whose host core keeps them, or remove them from deploy.yaml.","actual":"calendar"}"#,
            ),
            (
                "mesh/codegen-open-instances-unsupported",
                CodegenError::OpenInstancesUnsupported {
                    machine: "phone".into(),
                    backend: "cpp".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:22a3a69c390f9b20","code":"mesh/codegen-open-instances-unsupported","stage":"mesh-codegen","spec":"ADR 0113 D7","message":"machine 'phone' declares `instances: open`, an open set of instances, which the cpp Mesh core does not serve (docs/adr/0113, D7). Generate this deployment's machines with `--lang rust`, whose host core serves it, or remove `instances:` from deploy.yaml.","actual":"phone"}"#,
            ),
            (
                "mesh/codegen-persistence-without-saved-state",
                CodegenError::PersistenceWithoutSavedState {
                    machine: "calendar".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:d22e4e08a43f9043","code":"mesh/codegen-persistence-without-saved-state","stage":"mesh-codegen","spec":"SCE Mesh §10.11","message":"machine 'calendar' declares `persistence: checkpoint`, and its document has no saved state for a checkpoint to hold (SCE_MESH.md section 10.11): a document saves under `datamodel=\"sce-static\"` when every child it can start saves too. Make the document one that saves, or remove `persistence:` from deploy.yaml.","actual":"calendar"}"#,
            ),
            (
                "mesh/codegen-person-proof-unsupported",
                CodegenError::PersonProofUnsupported {
                    machine: "guest".into(),
                    backend: "cpp".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:e5677f350e9d0f07","code":"mesh/codegen-person-proof-unsupported","stage":"mesh-codegen","spec":"ADR 0117","message":"machine 'guest' is an open machine whose server takes an instance only with a proof of a person (`members.person.proof: required`), and the cpp Mesh core brings none (docs/adr/0117, the amendment of 2026-12-27). Generate this machine with `--lang rust`.","actual":"guest"}"#,
            ),
            (
                "mesh/codegen-journal-mismatch",
                CodegenError::JournalMismatch {
                    at: None,
                    machine: "rooms".into(),
                    reason: "the deployment keeps a journal of the machine (`journal: true`), and its document says no fact into it (<send type=\"sce:journal\">)".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:33d6e86a4a6f05a9","code":"mesh/codegen-journal-mismatch","stage":"mesh-codegen","spec":"ADR 0114 D1","message":"machine 'rooms': its event journal cannot be kept as written — the deployment keeps a journal of the machine (`journal: true`), and its document says no fact into it (<send type=\"sce:journal\">) (docs/adr/0114, D1).","actual":"rooms"}"#,
            ),
            (
                "mesh/codegen-principal-unproved",
                CodegenError::PrincipalUnproved {
                    machine: "rooms".into(),
                    reason: "its binding '#phone' is under the `bearer` authenticator, which proves no key a proof of a person is bound to".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:0d1e74bac417be3a","code":"mesh/codegen-principal-unproved","stage":"mesh-codegen","spec":"ADR 0116 D10","message":"machine 'rooms' reads the person an instance acts for (`sce:principal`), and its binding '#phone' is under the `bearer` authenticator, which proves no key a proof of a person is bound to (docs/adr/0116, D10).","actual":"rooms"}"#,
            ),
            (
                "mesh/codegen-subscriptions-unsupported",
                CodegenError::SubscriptionsUnsupported {
                    machine: "rooms".into(),
                    backend: "kotlin".into(),
                    role: crate::mesh::error::SubscriptionRole::Publishes,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:74869c0cf7ece05d","code":"mesh/codegen-subscriptions-unsupported","stage":"mesh-codegen","spec":"ADR 0152 D9","message":"machine 'rooms' publishes values to subscribers (`subscribable:`), which the kotlin Mesh core does not serve: only the Rust host core carries a subscription's server and its client (docs/adr/0152, D9). Generate the machine for Rust, or remove from deploy.yaml the `subscribable:` entries that declare or admit it.","actual":"rooms"}"#,
            ),
            (
                "mesh/codegen-subscriptions-unsupported",
                CodegenError::SubscribedValueUnserved {
                    machine: "rooms".into(),
                    value: "my_tasks".into(),
                    reason: "names a variable that holds the view 'Tasks'".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:fffdedf8427da70a","code":"mesh/codegen-subscriptions-unsupported","stage":"mesh-codegen","spec":"ADR 0152 D9","message":"machine 'rooms': `subscribable:` entry 'my_tasks' in deploy.yaml names a variable that holds the view 'Tasks': the Rust host core serves a published variable of a record's type, kept as one row (docs/adr/0152, D9).","actual":"my_tasks"}"#,
            ),
            (
                "mesh/codegen-server-unsupported",
                CodegenError::ServerUnsupported {
                    server: "desk".into(),
                    machine: "orders".into(),
                    reason: "calls a function of its host (`<sce:action>` in 'orders'), and a server is given functions only as the body of a seam".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:9c9f6262feff9cf1","code":"mesh/codegen-server-unsupported","stage":"mesh-codegen","spec":"ADR 0238 D1","message":"server 'desk' cannot be generated: its machine 'orders' calls a function of its host (`<sce:action>` in 'orders'), and a server is given functions only as the body of a seam (docs/adr/0238, D1).","actual":"orders"}"#,
            ),
            (
                "mesh/codegen-subscribable-mismatch",
                CodegenError::SubscribableMismatch {
                    machine: "rooms".into(),
                    value: "board".into(),
                    reason: "names no variable of the machine's document".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6bed07615d25b95c","code":"mesh/codegen-subscribable-mismatch","stage":"mesh-codegen","spec":"ADR 0152 D1","message":"machine 'rooms': `subscribable:` entry 'board' in deploy.yaml names no variable of the machine's document (docs/adr/0152, D1).","actual":"board"}"#,
            ),
            (
                "view/parameterized-view-subscribed",
                CodegenError::ParameterizedViewSubscribed {
                    machine: "rooms".into(),
                    value: "my_tasks".into(),
                    view: "Tasks".into(),
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:6eefda3f992b8d6e","code":"view/parameterized-view-subscribed","stage":"mesh-codegen","spec":"ADR 0194 D10","message":"machine 'rooms': `subscribable:` entry 'my_tasks' in deploy.yaml names a variable that holds the view 'Tasks', which has parameters: a subscription names one value and keeps its changelog, and the view has a value per binding of its parameters (docs/adr/0194, D10). Remove the entry, or hold a view without parameters in the variable.","actual":"my_tasks"}"#,
            ),
            (
                "mesh/codegen-subscribable-cursors-exceed-body",
                CodegenError::SubscribableCursorsExceedBody(Box::new(
                    crate::mesh::error::SubscribableCursorsExceedBodyPayload {
                        machine: "rooms".into(),
                        value: "board".into(),
                        audience: "phone".into(),
                        binding: "#phone".into(),
                        reason: "its `max_subscriptions` (4) cursors of `subscribable:` entry 'board', each of 300 bytes at its largest, are 1200 bytes, past the binding's `max_body_bytes` (1000): raise `max_body_bytes`, or lower `max_subscriptions`".into(),
                    },
                ))
                .into(),
                r##"{"v":1,"id":"fnv1a:63cba09fa4ee0dec","code":"mesh/codegen-subscribable-cursors-exceed-body","stage":"mesh-codegen","spec":"ADR 0152 D4","message":"machine 'rooms': binding '#phone' in deploy.yaml takes in one request body the cursors of the subscriptions an instance of 'phone' holds, and its `max_subscriptions` (4) cursors of `subscribable:` entry 'board', each of 300 bytes at its largest, are 1200 bytes, past the binding's `max_body_bytes` (1000): raise `max_body_bytes`, or lower `max_subscriptions` (docs/adr/0152, D4 and D9).","actual":"#phone"}"##,
            ),
            (
                "mesh/codegen-journal-read-refused",
                CodegenError::JournalReadRefused {
                    machine: "view".into(),
                    journal: "rooms".into(),
                    reason: "machine 'rooms' is neither this machine nor one it follows (`follows:`), and a document reads only its own journal and those it follows".into(),
                    at: None,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:784710b2db11460f","code":"mesh/codegen-journal-read-refused","stage":"mesh-codegen","spec":"ADR 0114 D5","message":"machine 'view': its read of the journal 'rooms' is refused — machine 'rooms' is neither this machine nor one it follows (`follows:`), and a document reads only its own journal and those it follows (docs/adr/0114, D5).","actual":"rooms"}"#,
            ),
            (
                "mesh/io",
                MeshError::Io {
                    path: std::path::PathBuf::from("/tmp/mesh.log"),
                    source: std::io::Error::from(std::io::ErrorKind::NotFound),
                },
                r#"{"v":1,"id":"fnv1a:8d27e49c9b609f34","code":"mesh/io","stage":"io","message":"I/O error on /tmp/mesh.log: entity not found"}"#,
            ),
            // ── NL→IR Item C1 Path A: EventSchema mesh DL-7' ──
            (
                "mesh/event-schema-mismatch",
                DeployError::EventSchemaMismatch {
                    event_name: "job.completed".into(),
                    sender_machine: "alpha".into(),
                    receiver_machine: "beta".into(),
                    reason: crate::mesh::error::EventSchemaMismatchReason::NotOneSchema {
                        sender_revision: 1,
                        receiver_revision: 2,
                        divergence: Box::new(
                            crate::forge::schema_revision::Divergence::Redeclared {
                                field: "elapsed_ms".into(),
                                first: crate::forge::schema_revision::DeclaredType {
                                    sce_type: "uint32".into(),
                                    optional_since: None,
                                },
                                second: crate::forge::schema_revision::DeclaredType {
                                    sce_type: "uint64".into(),
                                    optional_since: None,
                                },
                            },
                        ),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:beb22930fc8f4567","code":"mesh/event-schema-mismatch","stage":"mesh-deploy","message":"cross-machine schema mismatch on event 'job.completed' between sender machine 'alpha' and receiver machine 'beta': the two are not revisions of one schema: both declare field 'elapsed_ms' (sender revision 1, receiver revision 2) and declare it differently: the sender as uint32, the receiver as uint64; two revisions declare a field alike (its type, bound, sce:since, sce:default and sce:optional-since), or one as T and the other as optional<T> widened at a revision past that of the one declaring T"}"#,
            ),
            // A parting inside a record a field holds: the records' schemas
            // are two (docs/adr/0086, section 10.4), and the id names the field.
            (
                "mesh/event-schema-mismatch (records of two schemas)",
                DeployError::EventSchemaMismatch {
                    event_name: "job.completed".into(),
                    sender_machine: "alpha".into(),
                    receiver_machine: "beta".into(),
                    reason: crate::mesh::error::EventSchemaMismatchReason::NotOneSchema {
                        sender_revision: 1,
                        receiver_revision: 1,
                        divergence: Box::new(crate::forge::schema_revision::Divergence::Within {
                            field: "terms".into(),
                            inside: Box::new(crate::forge::schema_revision::Inside::Lineage {
                                first: "terms.held".into(),
                                second: "terms.other".into(),
                            }),
                        }),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:44a0360af32843b4","code":"mesh/event-schema-mismatch","stage":"mesh-deploy","message":"cross-machine schema mismatch on event 'job.completed' between sender machine 'alpha' and receiver machine 'beta': the two are not revisions of one schema: both declare field 'terms' (sender revision 1, receiver revision 1) and the two part inside it: the sender's holds a record of the schema of event 'terms.held' and the receiver's a record of the schema of event 'terms.other', two record schemas and not two revisions of one; a record inside a field grows only by its own schema's revisions"}"#,
            ),
            // A parting one record deeper reads as one at the top, at the
            // records' own revisions, and the id names the field by its path.
            (
                "mesh/event-schema-mismatch (inside a record)",
                DeployError::EventSchemaMismatch {
                    event_name: "job.completed".into(),
                    sender_machine: "alpha".into(),
                    receiver_machine: "beta".into(),
                    reason: crate::mesh::error::EventSchemaMismatchReason::NotOneSchema {
                        sender_revision: 1,
                        receiver_revision: 2,
                        divergence: Box::new(crate::forge::schema_revision::Divergence::Within {
                            field: "terms".into(),
                            inside: Box::new(crate::forge::schema_revision::Inside::Record {
                                first_revision: 1,
                                second_revision: 1,
                                divergence: crate::forge::schema_revision::Divergence::Redeclared {
                                    field: "seats".into(),
                                    first: crate::forge::schema_revision::DeclaredType {
                                        sce_type: "uint32".into(),
                                        optional_since: None,
                                    },
                                    second: crate::forge::schema_revision::DeclaredType {
                                        sce_type: "uint64".into(),
                                        optional_since: None,
                                    },
                                },
                            }),
                        }),
                    },
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:24ae7920103d1191","code":"mesh/event-schema-mismatch","stage":"mesh-deploy","message":"cross-machine schema mismatch on event 'job.completed' between sender machine 'alpha' and receiver machine 'beta': the two are not revisions of one schema: both declare field 'terms' (sender revision 1, receiver revision 2) and the two part inside it: the records it holds are not revisions of one record schema: both declare field 'seats' (sender revision 1, receiver revision 1) and declare it differently: the sender as uint32, the receiver as uint64; two revisions declare a field alike (its type, bound, sce:since, sce:default and sce:optional-since), or one as T and the other as optional<T> widened at a revision past that of the one declaring T"}"#,
            ),
            // A schema on one side only: no `actual` or `expected`, since
            // whether a document declares a schema is no token of the deploy
            // file the record is located in (SCE_ERROR_CONTRACT.md §2.1).
            (
                "mesh/event-schema-mismatch (sender only)",
                DeployError::EventSchemaMismatch {
                    event_name: "job.completed".into(),
                    sender_machine: "alpha".into(),
                    receiver_machine: "beta".into(),
                    reason: crate::mesh::error::EventSchemaMismatchReason::SenderOnly,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:c8052b4aa921013d","code":"mesh/event-schema-mismatch","stage":"mesh-deploy","message":"cross-machine schema mismatch on event 'job.completed' between sender machine 'alpha' and receiver machine 'beta': sender declares an EventSchema but receiver does not (partial coverage)"}"#,
            ),
            (
                "mesh/event-schema-mismatch (receiver only)",
                DeployError::EventSchemaMismatch {
                    event_name: "job.completed".into(),
                    sender_machine: "alpha".into(),
                    receiver_machine: "beta".into(),
                    reason: crate::mesh::error::EventSchemaMismatchReason::ReceiverOnly,
                }
                .into(),
                r#"{"v":1,"id":"fnv1a:f9f772675629e3e1","code":"mesh/event-schema-mismatch","stage":"mesh-deploy","message":"cross-machine schema mismatch on event 'job.completed' between sender machine 'alpha' and receiver machine 'beta': receiver declares an EventSchema but sender does not (partial coverage)"}"#,
            ),
        ]
    }

    /// Turns red where a code of the family has no record here, where a byte of
    /// a record moves, and where a record says, repairs or places its code
    /// otherwise than the contract does (`hold_family` names each).
    #[test]
    fn every_mesh_record_is_as_the_contract_asks() {
        let goldens: Vec<Golden> = mesh_golden_entries()
            .iter()
            .map(|(label, error, line)| Golden::of(label, error, line))
            .collect();
        hold_family("5.3 Mesh", &goldens);
    }

    /// An error of the mesh carried by the forge pipeline is the error it was:
    /// its sentence, its record, its exit code, and itself where it is asked
    /// for by its type. Turns red where the carrier answers any of them for it.
    #[test]
    fn a_carried_error_answers_as_itself() {
        let unknown = || {
            MeshError::from(TopologyError::MachineNotFound {
                machine: "ecu_z".into(),
                available: vec!["ecu_a".into(), "ecu_b".into()],
            })
        };
        let carried = ForgeError::from(unknown());
        assert_eq!(carried.to_string(), unknown().to_string());
        assert_eq!(carried.exit_code(), unknown().exit_code());
        assert_eq!(
            crate::forge::diagnostic_records::written(&carried),
            crate::forge::diagnostic_records::written(&unknown()),
        );
        let ForgeError::Mesh(carried) = carried else {
            panic!("an error of the mesh is carried as one");
        };
        assert!(carried.downcast_ref::<DeployError>().is_none());
        let carried = carried
            .downcast::<DeployError>()
            .expect_err("the error is no refusal of a deployment");
        let error = carried
            .downcast::<MeshError>()
            .expect("the error is one of the mesh");
        assert!(matches!(
            &*error,
            MeshError::Topology(not_found) if matches!(
                &**not_found,
                TopologyError::MachineNotFound { machine, .. } if machine == "ecu_z"
            )
        ));
    }
}
