// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! SCE Mesh topology analyzer — collects `<send>` targets from an SCXML
//! model, matches them against deploy.yaml bindings, and performs
//! build-time validation.
//!
//! `Option<T>` fields in this module follow the serialization convention
//! documented at [`crate::model`]: `is not none`-guarded template consumers
//! omit `skip_serializing_if` (serialize JSON `null`); truthy / subfield /
//! `| default(y)` consumers keep it (omit from JSON). When adding a new
//! `Option<T>` field, consult that docstring before picking a shape.
//!
//! The blob routes of the https binding: SCE_MESH.md §mesh-22.10.

use crate::forge::static_datamodel::origin_stores;
use crate::host_processor_analyzer::{
    instance_address, is_static_instance_send, is_static_mesh_send, longest_instance_address,
    GivenFor,
};
use crate::mesh::deploy::{BindingConfig, DeployConfig, MembersConfig, PersonProof};
use crate::mesh::error::{NoWayToTheStore, TopologyError};
use crate::mesh::target::TargetId;
use crate::model::{ContentSite, Invoke, Param, SCXMLModel};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Per-event pattern metadata, detected at build time from the event name
/// prefix convention (`pattern::detect_pattern`). Used by codegen to generate
/// pattern-aware send logic (wireTo → PatternKind) and RPC correlation tables.
/// SCE_MESH.md §mesh-13 path B: no longer carries sce:* attribute provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventPatternInfo {
    /// SCXML event name (e.g. "service.request.brake_status").
    pub event: String,
    /// PatternKind wire value for C++ enum (e.g. 2 for RpcRequest).
    /// This is the only pattern representation the code generator needs —
    /// the symbolic form is recoverable from the event name and is not
    /// serialized into generated code.
    pub pattern_kind_value: u16,
    /// Paired reply event, inferred by convention for RPC requests
    /// (`service.request.X` → `service.response.X`). `None` for non-RPC
    /// patterns or when no convention match exists — empty-string sentinels
    /// are not used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_event: Option<String>,
}

impl EventPatternInfo {
    /// The classification an event's name states, which is the one a written
    /// `<send event>` gets (SCE_MESH.md §mesh-14): its reserved prefix, and
    /// FireForget for every other event — "everything else → FireForget", so
    /// an application event is not dropped from the pattern table.
    ///
    /// One function for every contributor that classifies a sent event by its
    /// name, so their entries for one event agree by construction.
    pub fn by_name(event: &str) -> Self {
        let pattern = super::pattern::detect_pattern(event)
            .unwrap_or(super::pattern::CommunicationPattern::FireForget);
        Self {
            event: event.to_string(),
            pattern_kind_value: pattern.wire_value(),
            reply_event: pattern.infer_reply_event(event),
        }
    }
}

/// Per-event resolved SOME/IP numeric IDs (SCE_MESH.md §mesh-14).
///
/// Tagged enum: each event binds to exactly one SOME/IP resource family
/// (RPC method, event group, field getter, or field setter) per the event's
/// communication pattern. Variant is the dispatch — no probing of which
/// `Option` happens to be populated, and impossible states (an event with
/// both `method_id` and `getter_id`) are unrepresentable.
///
/// Produced from:
///   1. Per-event `events:` block in deploy.yaml (spec canonical) — one
///      variant per entry, chosen by which `EventBinding` field is set.
///   2. Flat per-binding sugar projected through
///      [`crate::mesh::pattern::CommunicationPattern::someip_field`] — see
///      [`BindingDefaultIds::project_to`].
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "field_kind", rename_all = "snake_case")]
pub enum SomeipEventIds {
    /// RPC / FireForget — `services[*].methods[*]` slot.
    Method { method_id: u16 },
    /// Subscribe / Notification — `services[*].eventgroups[*]` slot plus
    /// the single event ID it contains (the current template expects
    /// exactly one event per group; multi-event groups are rejected at
    /// resolution time).
    EventGroup { event_group_id: u16, event_id: u16 },
    /// Field read — `services[*].methods[*]` slot used as getter.
    Getter { getter_id: u16 },
    /// Field write — `services[*].methods[*]` slot used as setter.
    Setter { setter_id: u16 },
}

/// The reserved event name under which a causal binding's SOME/IP service
/// interface declares the method that carries its vector (pattern 23,
/// `causalVector`; docs/adr/0085, section 3.2), on the sending binding's
/// `events:` table and on the receiving machine's `server:` events alike.
/// The vector itself carries no event name: this name only addresses its
/// method, as every event name addresses one.
pub const CAUSAL_VECTOR_EVENT: &str = "mesh.causal_vector";

impl SomeipEventIds {
    /// The SOME/IP field kind this entry represents. Used by codegen and
    /// validation to dispatch uniformly (`match SomeipFieldKind { … }`)
    /// instead of probing which variant they see.
    pub fn field_kind(&self) -> super::pattern::SomeipFieldKind {
        use super::pattern::SomeipFieldKind;
        match self {
            Self::Method { .. } => SomeipFieldKind::Method,
            Self::EventGroup { .. } => SomeipFieldKind::EventGroup,
            Self::Getter { .. } => SomeipFieldKind::Getter,
            Self::Setter { .. } => SomeipFieldKind::Setter,
        }
    }
}

/// Binding-level defaults: optional IDs gathered from flat sugar
/// (`method:` / `event_group:` / `getter:` / `setter:` on `BindingConfig`).
/// A single binding may set more than one family at once — flat sugar is
/// "apply these defaults to all events whose pattern wants this family".
///
/// `project_to(pattern)` fans a default entry out into a per-event
/// [`SomeipEventIds`]; callers consult
/// [`crate::mesh::pattern::CommunicationPattern::someip_field`] to decide which fields are
/// relevant to each event's pattern.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct BindingDefaultIds {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_group_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub getter_id: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setter_id: Option<u16>,
}

/// Binding-level SOME/IP service identity (SCE_MESH.md §mesh-14). Populated
/// by name-based resolution of `service:` against vsomeip.json in
/// `external.rs`; inline `service_id:`/`instance_id:` are rejected
/// outright (see [`ExternalConfigError::ReservedSomeipIdKeys`]).
///
/// Held as a typed field on [`ResolvedTarget`] rather than probed out of
/// the untyped `extra` map at codegen time; this keeps `extra` reserved
/// for genuinely opaque transport-native passthrough keys.
///
/// [`ExternalConfigError::ReservedSomeipIdKeys`]:
///     crate::mesh::error::ExternalConfigError::ReservedSomeipIdKeys
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct SomeipServiceIds {
    pub service_id: u16,
    pub instance_id: u16,
}

impl BindingDefaultIds {
    pub fn is_empty(&self) -> bool {
        self.method_id.is_none()
            && self.event_group_id.is_none()
            && self.event_id.is_none()
            && self.getter_id.is_none()
            && self.setter_id.is_none()
    }

    /// Project the default into a per-event value for a specific pattern,
    /// using [`crate::mesh::pattern::CommunicationPattern::someip_field`] as SSOT for which
    /// family the pattern needs. Returns `None` if the pattern's required
    /// family is not populated on this default — caller treats that as
    /// "no defaults to attach for this event".
    pub fn project_to(
        &self,
        pattern: super::pattern::CommunicationPattern,
    ) -> Option<SomeipEventIds> {
        use super::pattern::SomeipFieldKind;
        // A pattern with no dedicated SOME/IP slot (currently only
        // FieldNotify, which piggybacks on the getter/setter reply path)
        // never consumes a per-binding default. Binding-level flat sugar
        // is only meaningful for request/subscribe/field-access patterns.
        match pattern.someip_field()? {
            SomeipFieldKind::Method => self
                .method_id
                .map(|id| SomeipEventIds::Method { method_id: id }),
            SomeipFieldKind::EventGroup => match (self.event_group_id, self.event_id) {
                (Some(group), Some(event)) => Some(SomeipEventIds::EventGroup {
                    event_group_id: group,
                    event_id: event,
                }),
                _ => None,
            },
            SomeipFieldKind::Getter => self
                .getter_id
                .map(|id| SomeipEventIds::Getter { getter_id: id }),
            SomeipFieldKind::Setter => self
                .setter_id
                .map(|id| SomeipEventIds::Setter { setter_id: id }),
        }
    }
}

/// SCE Mesh §mesh-9.5: a single `<invoke type="sce:mesh-rpc">` attached to
/// a resolved target. Collected from `SCXMLModel.invokes` in
/// [`collect_send_summary`] and attached to the matching
/// [`ResolvedTarget`] in [`finalize_targets`].
///
/// The data duplicates a subset of [`crate::model::MeshRpcInvokeInfo`]
/// but deliberately lives in the topology layer: the parser artifact
/// describes what the author wrote, while this struct describes what
/// codegen needs per target (invoke methods on `TransportRouter`,
/// state-entry/exit hooks). Keeping them distinct lets topology skip
/// fields like `idlocation` that are irrelevant to the wire and also
/// keeps parser output independent of codegen shape.
#[derive(Debug, Clone, Serialize)]
pub struct MeshRpcInvokeSite {
    /// Enclosing SCXML state — the parent that runs `<invoke>` on
    /// entry. Matches `Invoke::MeshRpc.base.state_name`.
    pub state_name: String,
    /// SCXML invoke id (possibly auto-generated like `_invoke_0`).
    /// Surfaces as `_event.invokeid` / `done.invoke.<id>` /
    /// `error.invoke.<id>` on the parent engine.
    pub invoke_id: String,
    /// Identifier-safe suffix for generated field / method names: the
    /// invoke's `InvokeBase::field_suffix` (`crate::model::invoke_identifier`),
    /// copied, so codegen sites compose `invoke_<suffix>` / `cancel_<suffix>`
    /// from the one derivation.
    pub field_suffix: String,
    /// Value of the required `<param name="_mesh_event">`. Populates
    /// the outbound envelope's `type` field per §mesh-9.5 wire mapping.
    pub mesh_event: String,
    /// Value of the optional `<param name="_mesh_deadline_ms">`.
    /// `None` means no per-invoke deadline; the deploy.yaml binding
    /// deadline (if any) applies, otherwise no timeout.
    ///
    /// No `skip_serializing_if`: the field always serializes to JSON
    /// `null` when absent so minijinja templates can distinguish
    /// "attribute omitted" (`null` → fails `is not none`) from
    /// "attribute missing" (undefined → succeeds `is not none` in
    /// minijinja's lax semantics). `DoneDataParam.expr` / `.location`
    /// follow the same convention (see `crate::model::DoneDataParam`).
    pub deadline_ms: Option<u64>,
    /// Author payload — the `<param>` entries that remained after the
    /// reserved `_mesh_*` names were stripped by
    /// `parse_mesh_rpc_invoke`.
    pub params: Vec<Param>,
}

/// Per-target transport-specific state. Variant identity replaces the
/// `transport: String` runtime tag — a reader can no longer reach for
/// `someip_service` on a non-someip target because the field does not
/// exist on those variants.
///
/// Three sources are merged into the variant payloads at construction
/// (`finalize_targets` + `build_transport_state`):
///   1. `transport:` from the deploy.yaml binding selects the variant.
///   2. Validated typed fields (e.g. `Shm::arena_bytes`) come from
///      `validate_shm_extras_partial` having already proven the source
///      yaml value parses cleanly.
///   3. `extra: HashMap<...>` carries genuinely opaque transport-native
///      passthrough keys (e.g. someip `protocol:`) — reserved-name keys
///      that aliased typed fields are stripped before this lands here.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TransportState {
    /// Same-process direct call. No transport state besides the target
    /// identity carried by `ResolvedTarget`.
    Local,
    /// Shared-memory cross-process channel. Capacity tunables are typed
    /// here so the template never re-validates them.
    Shm {
        /// `None` falls back to `SCE::Mesh::SHM_DEFAULT_ARENA_BYTES`.
        #[serde(skip_serializing_if = "Option::is_none")]
        arena_bytes: Option<u32>,
        /// `None` falls back to `SCE::Mesh::SHM_DEFAULT_RING_CAPACITY`.
        #[serde(skip_serializing_if = "Option::is_none")]
        ring_capacity: Option<u32>,
    },
    /// SOME/IP via vsomeip. Identity + per-event ID map are inseparable.
    Someip {
        /// Service / instance numeric IDs resolved from vsomeip.json.
        service: SomeipServiceIds,
        /// Per-event resolved IDs. Topology guarantees one entry per
        /// `event_patterns` entry — `validate_someip_pattern_fields`
        /// rejects builds where this invariant is violated.
        event_bindings: BTreeMap<String, SomeipEventIds>,
        /// Non-typed passthrough (e.g. `protocol: udp/tcp`). Reserved
        /// SOME/IP ID keys are stripped upstream. Always serialised as
        /// an object so consumers can probe `extra.<key>` with `is
        /// defined` even on empty bindings.
        extra: std::collections::HashMap<String, serde_yaml_ng::Value>,
    },
    /// Zenoh pub/sub, addressed by key expression (transport name
    /// `zenoh_keyexpr`). The key expression is mandatory.
    ZenohKeyexpr {
        /// Zenoh key expression (`brake/cmd`, etc).
        key: String,
        /// Non-typed passthrough. Always serialised (see Someip::extra).
        extra: std::collections::HashMap<String, serde_yaml_ng::Value>,
    },
    /// custom_tcp reference transport (SCE_MESH.md §mesh-16.8.3). One TCP
    /// client per binding connecting to `connect`. The device's optional
    /// listen endpoint is device-shared state and lives on
    /// [`crate::mesh::deploy::CustomTcpTransportConfig`], not here.
    CustomTcp {
        /// Server endpoint to dial (`host:port`). Validated as present
        /// upstream by `required_binding_fields = ["connect"]`.
        connect: String,
        /// Non-typed passthrough; always serialised so consumers can probe
        /// `extra.<key>` with `is defined` even on empty bindings.
        extra: std::collections::HashMap<String, serde_yaml_ng::Value>,
    },
    /// DDS via Eclipse Cyclone DDS. The topic name is mandatory.
    ///
    /// A binding names ONE topic; the reply and notification topics are
    /// derived from it rather than declared, so an author cannot pair a
    /// request topic with an unrelated reply topic. The DomainParticipant
    /// is device-shared state and lives on
    /// [`crate::mesh::deploy::DdsTransportConfig`], not here — the same
    /// split `custom_tcp` uses for its listen endpoint.
    Dds {
        /// DDS topic name for the request leg (`ChassisBrakeCmd`, etc).
        /// Validated as present upstream by
        /// `required_binding_fields = ["topic"]`.
        topic: String,
        /// Non-typed passthrough; always serialised so consumers can probe
        /// `extra.<key>` with `is defined` even on empty bindings.
        extra: std::collections::HashMap<String, serde_yaml_ng::Value>,
    },
    /// WebSocket binding to a host Mesh core (SCE_MESH.md §mesh-18). The
    /// side holding `url` dials; the side without one accepts, so the role
    /// is the binding's own shape rather than a second key to agree with.
    Wss {
        /// `wss://<host>[:<port>][<base>]` the client dials; `None` on the
        /// server, which the client reaches.
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Ping interval (§mesh-18.3); `None` keeps the core's 30 s.
        #[serde(skip_serializing_if = "Option::is_none")]
        keepalive_ms: Option<u32>,
    },
    /// The Mesh binding over HTTP request and response (ADR 0107, D2;
    /// SCE_MESH.md §mesh-22), its keys as that section's table names them. The
    /// side holding `url` dials and the side holding `listen` accepts;
    /// exactly one of the two is present, which
    /// `validate_https_extras_partial` proved. Every number is resolved here,
    /// its default applied once, so no reader carries a second default.
    Https {
        /// `https://<host>[:<port>][<base>]` the client POSTs its exchanges
        /// under (`<base>/sce-mesh/1/<client>`); `http://` only to a loopback
        /// host. `None` on the accepting side.
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// `host:port` the server listens on. `None` on the dialing side.
        #[serde(skip_serializing_if = "Option::is_none")]
        listen: Option<String>,
        /// Who may claim a name, on both sides.
        authenticator: HttpsAuthenticator,
        /// How long the client asks the server to hold an exchange that has
        /// nothing to answer yet (`Sce-Mesh-Hold-Ms`). Read by the client.
        hold_ms: u32,
        /// The longest hold the server grants. Read by the server.
        max_hold_ms: u32,
        /// The largest request body the server takes in before `413`.
        max_body_bytes: u64,
        /// How long a client may go without an exchange before the server
        /// holds it not ready.
        absence_ms: u32,
        /// How many envelopes the server keeps for one client before a send
        /// to it is dropped as backpressure.
        mailbox: u32,
        /// The most client entries the server holds in memory; an exchange
        /// for a name past it is answered `503` (docs/adr/0109, D1).
        max_clients: u32,
        /// The most mailbox bytes one response carries; the rest go at the
        /// next exchange (docs/adr/0109, D1). `max_body_bytes` when unset.
        max_response_bytes: u64,
        /// The edge's rate limits (docs/adr/0109, D2). Boxed: the limiters
        /// are the largest part of the binding, and held inline they would
        /// make every variant of this type as large as this one.
        rate: Box<HttpsRates>,
        /// The proxies whose `Forwarded` header names the client's address
        /// (docs/adr/0109, D2): CIDR blocks, each as written.
        trusted_proxies: Vec<String>,
        /// The `sign` key of the server's host that signs every `200`
        /// (docs/adr/0109, D9; SCE_MESH.md section 22.9), by its id. Read by
        /// the server; `None` signs nothing.
        #[serde(skip_serializing_if = "Option::is_none")]
        sign: Option<String>,
        /// The trust set of the client's host a response is verified under
        /// (docs/adr/0109, D9), by its name. Read by the client; `None`
        /// verifies nothing.
        #[serde(skip_serializing_if = "Option::is_none")]
        verify: Option<String>,
        /// How far a signed request's `created` may lie from the server's
        /// clock under the `key` authenticator (docs/adr/0109, D9).
        max_skew_ms: u32,
        /// The freshness step a request under the `key` authenticator signs
        /// a value of (docs/adr/0117, D4). Read by the server; `None` holds
        /// a request to none, and only the binding of an open machine names
        /// one.
        #[serde(skip_serializing_if = "Option::is_none")]
        fresh_ms: Option<u32>,
        /// The binding's `receipt:` (SCE_MESH.md section 10.11; docs/adr/0109,
        /// D10): under `durable` the accepting side keeps each client's outbox
        /// in its store, and the dialing side acknowledges only what a durable
        /// checkpoint of its own holds.
        receipt: crate::mesh::deploy::ReceiptMode,
        /// How long an outbox entry is kept unless the client acknowledges it
        /// (docs/adr/0109, D10, Open question 6). Read by the accepting side
        /// under `receipt: durable`.
        retain_ms: u64,
        /// What a client of the binding holds of the blobs of the machine's store
        /// (docs/adr/0153, D4). Read by the accepting side; `None` on the binding of a
        /// machine that holds no reference to one.
        #[serde(skip_serializing_if = "Option::is_none")]
        blobs: Option<ClientBlobs>,
    },
    /// Zenoh binding of the host Mesh cores (§mesh-20). The
    /// binding carries no field: the peer is the `#peer` it is keyed by, the
    /// key is derived from the two machine names, and the router endpoints
    /// are the host's own client configuration. Not the variant of the C++
    /// template transport `zenoh_keyexpr`, which is a different wire.
    ZenohInbox,
    /// The store binding (docs/adr/0182, D1): the two machines' sessions are
    /// kept in one session store, and an envelope is a row of the binding's
    /// queue in it, appended by the write that keeps the checkpoint that sent
    /// it. The binding names its peer and its window and nothing else.
    Store {
        /// The most envelopes the queue holds not yet taken in, a send past
        /// it refused at admit (D6); [`STORE_DEFAULT_WINDOW`] when the binding
        /// sets none.
        window: u32,
    },
    /// The HTTP API binding (docs/adr/0238, step 8; SCE_MESH.md section 23): the machine's own
    /// protocol over HTTP, spoken by a client that is no machine of the deployment. Every key is
    /// resolved here, its default applied once (`crate::mesh::http_api`).
    HttpApi {
        /// `host:port` the server listens on.
        listen: String,
        /// Where the machine's API begins, an absolute path.
        path: String,
        /// The largest request body the server takes in before `413`.
        max_body_bytes: u64,
        /// How long the server waits for the machine's answer before `503`.
        answer_ms: u32,
        /// The edge's rate limits, of an address and of its failed proofs; the two of a client's
        /// name are off, since a client has none. Boxed as [`Self::Https`]'s are.
        rate: Box<HttpsRates>,
        /// The proxies whose `Forwarded` header names the client's address: CIDR blocks, each as
        /// written.
        trusted_proxies: Vec<String>,
    },
    /// Recognised in the registry but not yet implemented (can, …).
    /// Codegen rejects with `UnsupportedTransport` before this variant
    /// reaches the template — the variant exists so the sum type
    /// covers every entry in `transport::lookup`.
    Unimplemented {
        /// The deploy.yaml `transport:` string, retained verbatim for
        /// diagnostics emitted by codegen.
        transport_name: String,
    },
}

impl TransportState {
    /// Stable string label identifying the transport variant. Used by
    /// diagnostics that need to refer to the transport by name (e.g.
    /// `transport::lookup` queries, error messages).
    pub fn transport_name(&self) -> &str {
        match self {
            Self::Local => "local",
            Self::Shm { .. } => "shm",
            Self::Someip { .. } => "someip",
            Self::ZenohKeyexpr { .. } => "zenoh_keyexpr",
            Self::CustomTcp { .. } => "custom_tcp",
            Self::Dds { .. } => "dds",
            Self::Wss { .. } => "wss",
            Self::Https { .. } => "https",
            Self::ZenohInbox => "zenoh_inbox",
            Self::Store { .. } => "store",
            Self::HttpApi { .. } => super::http_api::TRANSPORT,
            Self::Unimplemented { transport_name } => transport_name,
        }
    }
}

/// Who may claim a name on an `https` binding (ADR 0107, D2): the three
/// authenticators of SCE_MESH.md §mesh-22.5. A mailbox is read only by the
/// name that owns it, so a binding names one of these on both sides and a
/// binding with none is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HttpsAuthenticator {
    /// `Authorization: Bearer <token>`: a token the host gives the client and
    /// the server's host verifies.
    Bearer,
    /// `Authorization: SCE-Install <base64url secret>`: a 256-bit secret the
    /// client draws once from the operating system's random source and keeps
    /// where its host says; the server pins the name to the secret's hash at
    /// the first exchange and refuses any other secret for it.
    Install,
    /// A TLS client certificate the host configures on its HTTP stack.
    Mtls,
    /// Every request signed by an Ed25519 key the client's host generated
    /// once (docs/adr/0109, D9; §mesh-22.5, §mesh-22.9); the server pins
    /// the name to the key at the first exchange, or takes a key its host
    /// registered. No `Authorization` is sent.
    Key,
}

impl HttpsAuthenticator {
    /// Every authenticator, in the order a diagnostic lists them.
    pub const ALL: [Self; 4] = [Self::Bearer, Self::Install, Self::Mtls, Self::Key];

    /// The deploy.yaml spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bearer => "bearer",
            Self::Install => "install",
            Self::Mtls => "mtls",
            Self::Key => "key",
        }
    }

    /// The authenticator a deploy.yaml value names, if any.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == value)
    }
}

/// The hold a client asks for when its binding sets no `hold_ms`.
pub const HTTPS_DEFAULT_HOLD_MS: u32 = 25_000;
/// The longest hold a server grants when its binding sets no `max_hold_ms`.
pub const HTTPS_DEFAULT_MAX_HOLD_MS: u32 = 30_000;
/// The request body a server takes in when its binding sets no
/// `max_body_bytes` (1 MiB).
pub const HTTPS_DEFAULT_MAX_BODY_BYTES: u64 = 1_048_576;
/// The absence after which a server holds a client not ready, when its
/// binding sets no `absence_ms`.
pub const HTTPS_DEFAULT_ABSENCE_MS: u32 = 120_000;
/// The envelopes a server keeps for one client when its binding sets no
/// `mailbox`.
pub const HTTPS_DEFAULT_MAILBOX: u32 = 1024;
/// The envelopes a store binding's queue holds not yet taken in when the
/// binding sets no `window` (docs/adr/0182, D6): the default of an `https`
/// client's `mailbox`, the other durable window a pool's sessions share.
pub const STORE_DEFAULT_WINDOW: u32 = HTTPS_DEFAULT_MAILBOX;
/// The client entries a server holds in memory when its binding sets no
/// `max_clients` (docs/adr/0109, D1).
pub const HTTPS_DEFAULT_MAX_CLIENTS: u32 = 100_000;
/// The keys each edge limiter tracks when the binding's `rate:` sets no
/// `max_tracked` (docs/adr/0109, D2).
pub const HTTPS_DEFAULT_RATE_MAX_TRACKED: u32 = 100_000;
/// How far a signed request's `created` may lie from the server's clock when
/// the binding sets no `max_skew_ms` (docs/adr/0109, D9): five minutes.
pub const HTTPS_DEFAULT_MAX_SKEW_MS: u32 = 300_000;
/// How long an outbox entry is kept unless its client acknowledges it, when
/// the binding sets no `retain_ms` (docs/adr/0109, D10, Open question 6):
/// thirty days. No default is unbounded, since a server that runs for years
/// would keep every vanished client's outbox.
pub const HTTPS_DEFAULT_RETAIN_MS: u64 = 2_592_000_000;
/// The longest id of a `sign` key or name of a trust set a binding may name:
/// the bound of a key id in the host's records (docs/SCE_HOST_FEATURES.md
/// section 10).
pub const HTTPS_KEY_NAME_MAX_BYTES: usize = 64;

/// One limiter of the edge (docs/adr/0109, D2), judged by the generic cell
/// rate algorithm of `sce:std/rate/gcra_admit`: one permit regenerates every
/// `interval_ms`, and at most `burst` are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HttpsRate {
    pub interval_ms: u64,
    pub burst: u32,
}

/// The limiters of an `https` accepting binding's `rate:` (docs/adr/0109,
/// D2), each `None` when the deployment turned it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HttpsRates {
    /// Every exchange, keyed by the remote address.
    pub address: Option<HttpsRate>,
    /// Every authenticated exchange, keyed by the client's name.
    pub client: Option<HttpsRate>,
    /// Each `401`, keyed by the name and by the address.
    pub failed_auth: Option<HttpsRate>,
    /// Each name pinned for the first time, keyed by the address.
    pub new_names: Option<HttpsRate>,
    /// The most keys each limiter tracks.
    pub max_tracked: u32,
}

impl HttpsRates {
    /// The limiters a binding that writes no `rate:` has: `address` 100 a
    /// second with a burst of 200, `client` 20 a second with 40,
    /// `failed_auth` 10 a minute with 10, `new_names` 20 an hour with 20.
    pub const DEFAULT: Self = Self {
        address: Some(HttpsRate {
            interval_ms: 10,
            burst: 200,
        }),
        client: Some(HttpsRate {
            interval_ms: 50,
            burst: 40,
        }),
        failed_auth: Some(HttpsRate {
            interval_ms: 6_000,
            burst: 10,
        }),
        new_names: Some(HttpsRate {
            interval_ms: 180_000,
            burst: 20,
        }),
        max_tracked: HTTPS_DEFAULT_RATE_MAX_TRACKED,
    };

    /// `rate: none`: every limiter off.
    pub const NONE: Self = Self {
        address: None,
        client: None,
        failed_auth: None,
        new_names: None,
        max_tracked: HTTPS_DEFAULT_RATE_MAX_TRACKED,
    };

    /// The limiters `rate:` names, in the order deploy.yaml lists them.
    pub const LIMITERS: [&'static str; 4] = ["address", "client", "failed_auth", "new_names"];
}

/// The largest span, `interval_ms` times `burst`, an edge limiter may hold:
/// the rule adds it to a clock reading in 64-bit milliseconds, so it leaves
/// room for any reading a server makes.
pub const HTTPS_RATE_MAX_SPAN_MS: u64 = (i64::MAX as u64) / 4;

/// A resolved send target: SCXML `<send>` target matched to a deploy.yaml binding.
///
/// Transport-specific data lives on `state` ([`TransportState`]). The
/// runtime tag that used to live on a separate `transport: String` field
/// is the variant identity itself — readers cannot probe SOME/IP fields
/// on a non-SOME/IP target because those fields do not exist on those
/// variants.
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedTarget {
    /// The target ID from SCXML (e.g. "#motor").
    pub target: TargetId,
    /// Outbound events this machine `<send>`s to the target. Scoped to
    /// outbound vocabulary so `resolvePattern()` classification stays
    /// honest — machine-lifetime subscription interest lives on
    /// [`Self::subscription_events`] instead.
    pub events: Vec<String>,
    /// Per-event pattern metadata for codegen (pattern-aware send + RPC correlation).
    pub event_patterns: Vec<EventPatternInfo>,
    /// Inbound machine-lifetime subscription events (SCE_MESH.md §mesh-13,
    /// Z5a). Populated by
    /// [`contribute_subscription_partials`] from deploy.yaml
    /// `machines.<name>.subscriptions:` entries; empty for targets
    /// that only participate in outbound sends. Feeds codegen's
    /// `has_pubsub` computation so the subscription refcount map is
    /// emitted whether the target's pub/sub edge came from SCXML or
    /// deploy.yaml. Kept separate from [`Self::events`] so the
    /// outbound-pattern invariant behind `resolvePattern()` is not
    /// stretched to classify inbound notification names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscription_events: Vec<String>,
    /// Tagged transport state — variant identity is the dispatch key for
    /// codegen and validators. Replaces the historical
    /// `transport: String` + `someip_service: Option<...>` +
    /// `event_bindings: BTreeMap<...>` + `extra: HashMap<...>` quartet
    /// whose populated/empty correlation was a runtime invariant.
    pub state: TransportState,
    /// `<invoke type="sce:mesh-rpc">` sites whose `src="#<target>"`
    /// resolves to this target. Empty for targets that only receive
    /// `<send>` traffic. Populated by [`finalize_targets`] from the
    /// summary collected in [`collect_send_summary`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invoke_sites: Vec<MeshRpcInvokeSite>,
    /// SCE_MESH.md §mesh-10.6 per-binding ordering declaration. Copied
    /// verbatim from the binding's `ordering:` key; default is
    /// [`crate::mesh::deploy::OrderingRequirement::None`]. Codegen consumes this alongside
    /// the registry-level `supplies_ordering` to decide whether the
    /// generated mesh-send-callback must stamp `env.sequence_no` and
    /// whether the receiver path must route through `admitOrdered`.
    #[serde(
        default,
        skip_serializing_if = "crate::mesh::deploy::OrderingRequirement::is_none"
    )]
    pub ordering: crate::mesh::deploy::OrderingRequirement,
    /// The causal group (docs/adr/0085, section 3.2): `Some` when the binding
    /// declares `delivery: causal`, with the group's name and initial view
    /// (deploy validation holds the two keys together). Codegen reads it
    /// to turn the per-source rules off for the binding and to give the
    /// core its group, and to refuse the binding on a backend whose core
    /// does not carry the causal route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub causal: Option<crate::mesh::deploy::CausalGroupConfig>,
    /// SCE_MESH.md §mesh-14.6 responder set — the machine names (no
    /// leading `#`) whose RpcReply may retire a correlation entry for a
    /// request sent to this target. Derived from the binding's
    /// `reply_from:`; when that is absent the set is this target alone,
    /// which is the same-target default. Never empty.
    ///
    /// Codegen emits it as the `responders` argument to
    /// `InvokeCorrelation::registerInvoke` and as the per-target
    /// allow-list the SOME/IP response handler checks before consulting
    /// `pending_rpcs_`. A binding to an open machine has no such list
    /// ([`Responders::Instance`]).
    pub responders: Responders,
    /// SCE_MESH.md §mesh-9.5 binding-level request deadline — deploy.yaml
    /// `bindings.<target>.deadline_ms`, the fallback a request takes when
    /// its `<invoke>` carries no `_mesh_deadline_ms`. Static sites already
    /// have it folded into [`MeshRpcInvokeSite::deadline_ms`]; it is kept
    /// here as well because a host core resolves the peer only at run
    /// time (`srcexpr`) and so reads the fallback per peer.
    #[serde(default)]
    pub deadline_ms: Option<u64>,
    /// SCE_MESH.md §mesh-16.7 row 3 retry policy. `None` ⇒ no retry layer
    /// (codegen wires the OutboundBuffer dispatcher directly to the
    /// transport-send closure, Stage 1/2 behaviour); `Some(_)` ⇒
    /// codegen emits a per-target `RetryingDispatcher` member +
    /// wraps the OutboundBuffer dispatcher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<crate::mesh::deploy::RetryPolicyConfig>,
    /// SCE_MESH.md §mesh-16.7 row 10 auth policy. `None` ⇒ no row-10 wiring;
    /// transport rejection stays classified as row 1 / row 8. `Some(_)`
    /// ⇒ codegen emits the auth-classification arm at the transport's
    /// rejection site (Zenoh ZException::what() inspection for cert
    /// errors; SOMEIP `register_availability_handler(false)` upgrade to
    /// row 10 when `sd_denied_classifies_as_unauthorized: true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<crate::mesh::deploy::AuthPolicyConfig>,
    /// SCE_MESH.md §mesh-14.4 — runtime pool substitution plan, or `None` if
    /// this target has no placeholder bindings. The typed sum type
    /// (`OpenString { placeholders }` vs `Someip { instance_from, instances }`)
    /// replaces the historical pattern of consulting `pt.extra` +
    /// `pt.instance_from` + `pt.instances` at every codegen / validator
    /// site; each consumer dispatches by variant and cannot observe an
    /// ambiguous half-built pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_plan: Option<PoolPlan>,
}

/// Whose reply may answer a request sent to a resolved target
/// ([`ResolvedTarget::responders`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Responders {
    /// The machines the binding declares, by name. Never empty.
    Machines(Vec<String>),
    /// The target runs as an open set of instances (`instances: open`,
    /// docs/adr/0113, D3): the instance the request was sent to, and no list
    /// the build could write.
    Instance,
}

impl Responders {
    /// The machines named, or none for [`Self::Instance`].
    pub fn machines(&self) -> &[String] {
        match self {
            Self::Machines(names) => names,
            Self::Instance => &[],
        }
    }
}

/// SCE_MESH.md §mesh-14.4 — resolved binding pool plan for runtime target
/// substitution. Transport-specific because each transport exposes a
/// different substitution surface (Zenoh uses `{name}` embeds inside a
/// `key:` string; SOME/IP uses a typed `uint16_t` instance selector).
/// Tagged serialisation (`{"kind":"open_string", "placeholders":[...]}`)
/// keeps the minijinja template branch unambiguous.
///
/// Call sites dispatch by variant; every field a consumer reads is
/// populated by construction, so there is no "pool requested but
/// half-wired" middle state like the old `placeholder_names` + `instances`
/// pair would permit.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PoolPlan {
    /// Open string-segment pool (Zenoh): the address carries one or
    /// more `{name}` placeholder tokens and codegen emits
    /// `zenoh::KeyExpr(std::string(prefix) + ...)`, assembling the
    /// runtime address from named `<param>` values. Nothing is
    /// registered up front — the transport's routing layer resolves
    /// whatever string the send site produces.
    OpenString {
        /// Placeholder identifiers in declaration order (sorted). Each
        /// must be supplied as a `<param name="<id>">` on every using
        /// invoke / send site — enforced by
        /// [`validate_pool_param_names`].
        placeholders: Vec<String>,
    },
    /// Bounded string-segment pool (DDS): the address carries exactly
    /// one `{name}` placeholder and `members:` enumerates the values it
    /// may take. Codegen substitutes each member at build time and
    /// builds that member's endpoints at `init()`, because a writer
    /// created at invoke time has not finished discovery and a VOLATILE
    /// writer drops its first sample with no error.
    ///
    /// Distinct from [`Self::OpenString`] by the axis that matters to
    /// the emitter: open assembles an address per send, bounded selects
    /// among endpoints that already exist.
    BoundedString {
        /// The single placeholder identifier whose value set is
        /// `members`. Bounded pools reject multi-placeholder addresses
        /// at parse time — the member list could not say which factor
        /// of the product it enumerates.
        placeholder: String,
        /// The substituted addresses, one per declared member, in
        /// declaration order. Pre-substituted here rather than in the
        /// template so the emitter never re-implements placeholder
        /// syntax.
        members: Vec<PoolMember>,
    },
    /// Bounded typed-instance pool (SOME/IP): `instance_from:
    /// <param-name>` names the `<param>` whose runtime value feeds
    /// `message->set_instance(...)`, validated against the finite
    /// `instances:` list before dispatch.
    TypedInstance {
        /// `<param>` name whose value becomes the instance_id at send
        /// time. Enforced present on every using invoke / send site by
        /// [`validate_pool_param_names`].
        instance_from: String,
        /// Finite instance set pre-registered at init via
        /// `request_service(SERVICE, i)`. Runtime values outside the
        /// list fail fast with `RpcStatus::Unavailable`.
        instances: Vec<u16>,
        /// On a causal binding (docs/adr/0085, sections 3.2 and 3.3), each
        /// view member the pool reaches with the instance it is
        /// ([`crate::mesh::deploy::causal_pool_members`]): the route's
        /// vector and its repairs go to every one of them, while a change
        /// goes to the instance its `<param>` names. Empty otherwise, and
        /// serialised empty, so the review surface says so.
        causal_members: Vec<crate::mesh::deploy::CausalPoolMember>,
    },
}

/// One member of a [`PoolPlan::BoundedString`] pool: the value the
/// author declared and the address it substitutes into.
///
/// Both halves reach the template because they answer different
/// questions — `value` is what a runtime `<param>` is matched against,
/// `address` is what the endpoint is built on — and deriving one from
/// the other in the template would put placeholder syntax into Jinja.
#[derive(Debug, Clone, Serialize)]
pub struct PoolMember {
    /// The declared member value, e.g. `front_left`.
    pub value: String,
    /// The binding address with the placeholder replaced by `value`,
    /// e.g. `sensors/front_left/data`.
    pub address: String,
    /// `value` lowered to a C identifier fragment, for naming the
    /// member's generated endpoint member variable.
    pub ident: String,
}

impl PoolPlan {
    /// The set of `<param>` names that every using invoke / send site
    /// must supply for this pool to resolve. Consumed by
    /// [`validate_pool_param_names`]; a missing name is a build error.
    pub fn required_param_names(&self) -> Vec<&str> {
        match self {
            Self::OpenString { placeholders } => placeholders.iter().map(String::as_str).collect(),
            Self::BoundedString { placeholder, .. } => vec![placeholder.as_str()],
            Self::TypedInstance { instance_from, .. } => vec![instance_from.as_str()],
        }
    }
}

/// A `<send targetexpr>`, which names its target only at run time, and what
/// the generated router can make of it at build time.
#[derive(Debug, Clone)]
pub struct DynamicTargetSend {
    /// State in which the send was found.
    pub state: String,
    /// The targetexpr attribute value.
    pub targetexpr: String,
    /// What the build could and could not settle for this send.
    pub reach: DynamicTargetReach,
}

/// How far the build can prepare the router for a `<send targetexpr>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicTargetReach {
    /// A send that may name a Mesh peer, with its event written: the router
    /// carries a route to every declared binding and knows the event's
    /// pattern. Nothing is lost, so nothing is warned.
    DeclaredBindings,
    /// A send that may name a Mesh peer but names its event by `eventexpr`:
    /// every declared binding still gets its route, but the event is not
    /// known here, so its pattern is FireForget whatever it turns out to be.
    PatternUnknown,
    /// A send the router does not treat as a Mesh send at all (a `typeexpr`
    /// names its processor at run time): no route is prepared for it.
    NotRouted,
}

impl DynamicTargetSend {
    /// Whether the build lost something the author should hear about.
    pub fn is_warning(&self) -> bool {
        self.reach != DynamicTargetReach::DeclaredBindings
    }
}

impl std::fmt::Display for DynamicTargetSend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = format!(
            "state '{}': <send targetexpr=\"{}\">",
            self.state, self.targetexpr
        );
        match self.reach {
            DynamicTargetReach::DeclaredBindings => write!(
                f,
                "{prefix} may name any declared binding; the router carries a route to each"
            ),
            DynamicTargetReach::PatternUnknown => write!(
                f,
                "{prefix} may name any declared binding and each has a route, but its event is \
                 an eventexpr, so its pattern is not known at build time and it is sent as \
                 FireForget (SCE_MESH.md §mesh-9.5)"
            ),
            DynamicTargetReach::NotRouted => write!(
                f,
                "{prefix} cannot be statically resolved. \
                 This target will not appear in generated transport routing code"
            ),
        }
    }
}

/// Informational notice emitted when SCE_MESH.md §mesh-9.5 deadline precedence
/// silently overrides a deploy.yaml binding-level value with a per-invoke
/// `<param name="_mesh_deadline_ms">`. The override itself is the spec's
/// expected usage (per-invoke wins); the notice surfaces the divergence
/// so the deploy.yaml author can see whether the binding-level fallback
/// is still meaningful for this target. Not an error — printed to stderr,
/// not propagated to MeshError.
#[derive(Debug, Clone)]
pub struct DeadlineOverrideNotice {
    /// State that hosts the `<invoke>` whose `<param>` won.
    pub state: String,
    /// Resolved mesh target the invoke fires against (e.g. `#motor`).
    pub target: TargetId,
    /// SCXML invoke id (parser-assigned, e.g. `_invoke_0`).
    pub invoke_id: String,
    /// Per-invoke `<param name="_mesh_deadline_ms">` value (the winner).
    pub param_value: u64,
    /// deploy.yaml `bindings.<target>.deadline_ms` value (the fallback).
    pub binding_value: u64,
}

impl std::fmt::Display for DeadlineOverrideNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "state '{}', invoke '{}' targeting {}: per-invoke \
             _mesh_deadline_ms={}ms overrides deploy.yaml \
             binding deadline_ms={}ms (per SCE_MESH.md §9.5 precedence; \
             remove either value if the override is unintended)",
            self.state,
            self.invoke_id,
            self.target.as_str(),
            self.param_value,
            self.binding_value
        )
    }
}

/// Result of [`contribute_send_partials`] / [`build_resolved_targets`]: the
/// payload (targets) plus any informational notices the resolution
/// stage produced. Named struct rather than a tuple so call sites read
/// `outcome.targets` / `outcome.deadline_overrides` instead of
/// positional `.0` / `.1` — keeps intent explicit when the second
/// vector is forwarded several layers up to the CLI.
#[derive(Debug, Clone, Default)]
pub struct TargetResolution {
    /// Per-target resolved binding state, in deterministic
    /// `summary.targets` (BTreeSet) iteration order.
    pub targets: Vec<ResolvedTarget>,
    /// SCE_MESH.md §mesh-9.5 deadline-precedence notices emitted when a
    /// per-invoke value silently overrode a binding-level fallback.
    /// Empty in the common case where the two agree (or only one is
    /// present).
    pub deadline_overrides: Vec<DeadlineOverrideNotice>,
}

// ── Common action traversal ──────────────────────────────────

/// Visit every `<send>` action in the model, providing state ID and action ref.
/// Single traversal point for entry/exit blocks, transitions, initial actions
/// and each `<history>`'s default transition, read through the model's one
/// walk of its content ([`SCXMLModel::content_blocks`]), and in each for
/// what an `<if>` and a `<foreach>` nest ([`crate::model::Action::walk`]):
/// a send the machine makes on a condition is one its deployment has to
/// carry, as one it always makes is.
///
/// Public because being the single traversal point is the point:
/// [`crate::mesh::review`] has to count the sends this pipeline injects
/// into a model, and a second walk written for counting would be free
/// to visit a different set than the one that gets resolved.
pub fn for_each_send_action<F>(model: &SCXMLModel, mut visitor: F)
where
    F: FnMut(&str, SendSite<'_>, &crate::model::Action),
{
    for block in model.content_blocks() {
        let site = match (block.site, block.transition()) {
            (ContentSite::Entry(_), _) => SendSite::OnEntry,
            (ContentSite::Exit(_), _) => SendSite::OnExit,
            (ContentSite::Initial, _) => SendSite::InitialTransition,
            (ContentSite::HistoryDefault(history), _) => SendSite::HistoryDefault { history },
            (ContentSite::Transition(_), Some(transition)) => SendSite::Transition {
                event: &transition.event,
            },
            // A transition site holds its transition.
            (ContentSite::Transition(_), None) => continue,
        };
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == "send" {
                    visitor(block.state, site, action);
                }
            });
        }
    }
}

/// Which of a state's action lists a `<send>` was found in, at whatever
/// depth.
///
/// Carried by [`for_each_send_action`] because a caller that reports a
/// send to a person needs to say when it fires, and the state id alone
/// does not: a machine that sends on entry and on a transition would
/// otherwise have the two reported identically.
/// [`crate::mesh::review`] is that caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendSite<'a> {
    /// An `<onentry>` block.
    OnEntry,
    /// An `<onexit>` block.
    OnExit,
    /// A `<transition>`, named by the event it fires on. The event is
    /// empty for an eventless transition, which is how the document
    /// spells it.
    Transition { event: &'a str },
    /// The state's `<initial>` transition.
    InitialTransition,
    /// The default transition of the `<history>` of this id, a child of the
    /// state.
    HistoryDefault { history: &'a str },
}

impl SendSite<'_> {
    /// How the site reads in a sentence a person will see.
    ///
    /// Spelled here rather than at the reporting site, so the one
    /// vocabulary serves every caller that has to name a site.
    pub fn label(&self) -> String {
        match self {
            Self::OnEntry => "on entry".to_string(),
            Self::OnExit => "on exit".to_string(),
            Self::Transition { event: "" } => "on an eventless transition".to_string(),
            Self::Transition { event } => format!("on {event}"),
            Self::InitialTransition => "on the initial transition".to_string(),
            Self::HistoryDefault { history } => {
                format!("on the default transition of history {history}")
            }
        }
    }
}

// W3C internal targets (#_parent, #_child, …) are identified by
// `TargetId::is_internal()` — the previous free helper `is_internal_target`
// was removed when the newtype migration centralised target semantics.

// ── Server role detection (SCE_MESH.md §mesh-13 Session E) ───────

/// A confirmed server RPC pair: the machine transitions on a
/// `service.request.X` event AND produces a matching `service.response.X`
/// somewhere in its actions (send or raise). This pairing is the build-time
/// evidence that the machine is an RPC server for `X`.
#[derive(Debug, Clone, Serialize)]
pub struct ServerRpcPair {
    /// Inbound request event (e.g. `"service.request.compute_force"`).
    pub request_event: String,
    /// Outbound response event (e.g. `"service.response.compute_force"`).
    pub response_event: String,
}

/// Which field access operation a confirmed server pair handles. SOME/IP
/// codegen dispatches on this to pick between `SOMEIP_SERVER_GETTER_*` and
/// `SOMEIP_SERVER_SETTER_*` method constants; the transport reply path
/// (Zenoh `Query::reply`, SOME/IP `create_response`) is identical across
/// both kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldAccessKind {
    Getter,
    Setter,
}

/// A confirmed server field access pair: the machine transitions on a
/// `field.get.X` (or `field.set.X`) event AND produces a matching
/// `field.notify.X` somewhere in its actions (send or raise). Structurally
/// parallel to [`ServerRpcPair`] — both patterns share the
/// request/response injection + transport reply path (SCE_MESH.md §mesh-8.3).
#[derive(Debug, Clone, Serialize)]
pub struct ServerFieldAccessPair {
    /// Inbound request event (e.g. `"field.get.vehicle_speed"`).
    pub request_event: String,
    /// Outbound response event (e.g. `"field.notify.vehicle_speed"`).
    pub response_event: String,
    /// Whether this pair handles a field read (Getter) or write (Setter).
    pub kind: FieldAccessKind,
}

/// A server-side eventgroup notification event: the machine publishes
/// this event spontaneously (without a preceding getter/setter request)
/// via the transport's native pub/sub mechanism — SOME/IP
/// `offer_event` + `notify`, Zenoh `session.put`.
///
/// SCE_MESH.md §mesh-8.1: eventgroup notifications are declared in the
/// `server.events` block of deploy.yaml with an `event_group:` binding.
/// The SCXML model raises the event from any transition; the build-time
/// `inject_server_response_sends` appends a synthetic `<send>` so the
/// transport's publish path fires.
#[derive(Debug, Clone, Serialize)]
pub struct ServerEventgroupEvent {
    /// Event name to publish (e.g. `"field.notify.vehicle_speed"`).
    pub event: String,
}

/// Resolved server-side binding — the transport-specific state needed to
/// register the machine as a transport-native server. Produced by
/// [`resolve_server_binding`] and consumed by codegen to emit
/// `offer_service` / `declare_queryable` + response handlers.
#[derive(Debug, Clone, Serialize)]
pub struct ServerBinding {
    /// Confirmed RPC pairs detected from the SCXML model.
    pub rpc_pairs: Vec<ServerRpcPair>,
    /// `service.fire_forget.X` events the server must accept from
    /// clients. Detected by [`detect_server_fire_forget_events`] —
    /// inbound-only, no paired response event. SCE_MESH.md §mesh-8.3 claims
    /// FireForget is realized end-to-end, which requires the server
    /// transport to install a receive handler
    /// (SOME/IP `register_message_handler` with MT_REQUEST and no
    /// response, Zenoh `declare_subscriber` on the server key).
    pub fire_forget_events: Vec<String>,
    /// Confirmed field access pairs detected from the SCXML model.
    /// SCE_MESH.md §mesh-8.3: `field.get.X`/`field.set.X` requests are paired
    /// with `field.notify.X` replies by convention. Codegen emits a
    /// server handler that forwards the request to the engine and stashes
    /// the transport-native request handle; the paired
    /// `<raise event="field.notify.X">` flows through
    /// `inject_server_response_sends` + `handleServerResponse` to reply.
    pub field_access_pairs: Vec<ServerFieldAccessPair>,
    /// Server-initiated eventgroup notification events (SCE_MESH.md §mesh-8.1).
    /// These events are published spontaneously (not in response to a
    /// request) via SOME/IP `offer_event` + `notify` or Zenoh
    /// `session.put`. Declared in deploy.yaml `server.events` with
    /// `event_group:` binding. Coexists with the FieldNotify piggyback
    /// reply path — the mesh send callback discriminates at runtime by
    /// `correlation_id` presence.
    pub eventgroup_events: Vec<ServerEventgroupEvent>,
    /// Transport-specific state (Someip or Zenoh variant) carrying the
    /// server's identity (service IDs / key expression).
    pub state: TransportState,
    /// Per-event pattern metadata for the inbound request events.
    pub event_patterns: Vec<EventPatternInfo>,
    /// SCE Mesh §mesh-9.5: per-server response deadline. Propagated
    /// verbatim from [`super::deploy::ServerConfig`]. `None` ⇒ no
    /// deadline armed; `Some` ⇒ codegen arms a `MeshDeadlineScheduler`
    /// entry at every inbound-request stash and cancels it at
    /// `handleServerResponse`.
    ///
    /// The stash the deadline bounds and the notice it emits are
    /// per-transport, resolved from `state`: SOME/IP times out
    /// `pending_server_requests_` and answers `MT_ERROR` / `E_TIMEOUT`
    /// with `RpcStatus::DeadlineExceeded`; Zenoh times out
    /// `pending_server_queries_` and drops the stored query. Parse-time
    /// validation in [`super::deploy::ServerConfig`] rejects the knob
    /// on transports whose registry entry declares
    /// `ServerDeadlineNotice::Unsupported`, so by the time codegen
    /// reads this field the transport invariant holds.
    pub response_deadline_ms: Option<u64>,
    /// SCE_MESH.md §mesh-14.4 — multi-instance server pool member
    /// list. Propagated verbatim from
    /// [`super::deploy::ServerConfig::instances`] once the parse-time
    /// validator has confirmed the transport supports it. Codegen
    /// iterates the list to emit one `offer_service` /
    /// `register_message_handler` / `offer_event` per declared
    /// instance at `init()`. `None` ⇒ single-instance server (the
    /// transport's default instance, resolved via `state`).
    pub instance_pool: Option<Vec<u16>>,
}

/// Collect every send/raise action's `<pattern>.X` suffix across the model.
///
/// Shared scanner for server-role response detection, the second condition
/// of SCE_MESH.md §mesh-13 Session E: the server raises a response event
/// (`service.response.X`, `field.notify.X`) from any state, and the
/// detector needs a model-wide suffix set to pair against inbound request
/// transitions. A response stands where the document writes it, under
/// an `<if>` or a `<foreach>` as well
/// ([`crate::host_processor_analyzer::walk_model_actions`]). Only non-empty
/// suffixes are returned (the bare pattern prefix carries no suffix identity
/// to match).
fn collect_response_suffixes(
    model: &SCXMLModel,
    pattern: super::pattern::CommunicationPattern,
) -> std::collections::HashSet<String> {
    let mut suffixes: std::collections::HashSet<String> = std::collections::HashSet::new();
    crate::host_processor_analyzer::walk_model_actions(model, &mut |_state, action| {
        if action.action_type != "send" && action.action_type != "raise" {
            return;
        }
        if let Some(suffix) = pattern.match_suffix(&action.event) {
            if !suffix.is_empty() {
                suffixes.insert(suffix.to_string());
            }
        }
    });
    suffixes
}

/// Detect server RPC pairs from an SCXML model.
///
/// A machine is a confirmed RPC server for suffix `X` iff:
///   1. It has a `<transition event="service.request.X">` in any state.
///   2. Somewhere in its actions (send or raise across all states), it
///      produces `service.response.X` ([`collect_response_suffixes`]).
///
/// The detection is static and model-wide — no control-flow reachability
/// analysis is performed. This is conservative: if the response event
/// exists ANYWHERE in the model, the pair is confirmed. A future session
/// may tighten this to reachability from the request-handling state.
pub fn detect_server_pairs(model: &SCXMLModel) -> Vec<ServerRpcPair> {
    use super::pattern::CommunicationPattern;

    // Step 1: collect all service.request.* events from transitions
    let mut request_suffixes: Vec<(String, String)> = Vec::new(); // (suffix, full_event)
    for state in model.states.values() {
        for transition in &state.transitions {
            if let Some(suffix) =
                CommunicationPattern::ServiceRequest.match_suffix(&transition.event)
            {
                if !suffix.is_empty() {
                    request_suffixes.push((suffix.to_string(), transition.event.clone()));
                }
            }
        }
    }
    if request_suffixes.is_empty() {
        return Vec::new();
    }

    // Step 2: collect all service.response.* events from sends and raises
    let response_suffixes = collect_response_suffixes(model, CommunicationPattern::ServiceResponse);

    // Step 3: pair request suffixes with confirmed response suffixes
    let mut pairs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (suffix, request_event) in &request_suffixes {
        if response_suffixes.contains(suffix) && seen.insert(suffix.clone()) {
            let response_event = format!(
                "{}.{}",
                CommunicationPattern::ServiceResponse.prefix_str(),
                suffix
            );
            pairs.push(ServerRpcPair {
                request_event: request_event.clone(),
                response_event,
            });
        }
    }
    pairs
}

/// Detect `service.fire_forget.X` events the server-role machine must
/// accept from clients.
///
/// SCE_MESH.md §mesh-8.3: `service.fire_forget` is realized end-to-end across
/// transports. When a machine is declared as a server in deploy.yaml AND
/// has a `<transition event="service.fire_forget.X">`, the transport
/// layer must install an inbound handler (SOME/IP
/// `register_message_handler` with `MT_REQUEST` and no response, Zenoh
/// `declare_subscriber` on the server key).
///
/// Detection mirrors [`detect_server_pairs`] — static, model-wide — but
/// requires no outbound pairing because FireForget is one-way by
/// definition.
pub fn detect_server_fire_forget_events(model: &SCXMLModel) -> Vec<String> {
    use super::pattern::CommunicationPattern;
    let mut events = std::collections::BTreeSet::new();
    for state in model.states.values() {
        for transition in &state.transitions {
            if let Some(suffix) = CommunicationPattern::FireForget.match_suffix(&transition.event) {
                if !suffix.is_empty() {
                    events.insert(transition.event.clone());
                }
            }
        }
    }
    events.into_iter().collect()
}

/// Detect server FieldAccess pairs from an SCXML model.
///
/// SCE_MESH.md §mesh-8.3: a machine is a confirmed FieldAccess server for
/// suffix `X` iff:
///   1. It has a `<transition event="field.get.X">` or
///      `<transition event="field.set.X">` in any state.
///   2. Somewhere in its actions (send or raise across all states), it
///      produces `field.notify.X`.
///
/// Detection mirrors [`detect_server_pairs`] — static, model-wide. The
/// conservative pairing rule (the response event must exist ANYWHERE in
/// the model, not only reachable from the handling state) matches the
/// RPC case; tightening to reachability is a future refinement.
///
/// Getter and setter roles are disambiguated by the request event prefix
/// so codegen can pick the `SOMEIP_SERVER_GETTER_*` vs
/// `SOMEIP_SERVER_SETTER_*` method constants. A suffix that happens to
/// appear in both FieldGet and FieldSet transitions yields two distinct
/// pairs (one Getter, one Setter) — that is the authored contract.
pub fn detect_server_field_access_pairs(model: &SCXMLModel) -> Vec<ServerFieldAccessPair> {
    use super::pattern::CommunicationPattern;

    // Step 1: collect (kind, suffix, full_event) for every field.get/field.set
    // transition in the model.
    let mut requests: Vec<(FieldAccessKind, String, String)> = Vec::new();
    for state in model.states.values() {
        for transition in &state.transitions {
            if let Some(suffix) = CommunicationPattern::FieldGet.match_suffix(&transition.event) {
                if !suffix.is_empty() {
                    requests.push((
                        FieldAccessKind::Getter,
                        suffix.to_string(),
                        transition.event.clone(),
                    ));
                }
            } else if let Some(suffix) =
                CommunicationPattern::FieldSet.match_suffix(&transition.event)
            {
                if !suffix.is_empty() {
                    requests.push((
                        FieldAccessKind::Setter,
                        suffix.to_string(),
                        transition.event.clone(),
                    ));
                }
            }
        }
    }
    if requests.is_empty() {
        return Vec::new();
    }

    // Step 2: collect all field.notify.* suffixes emitted as send or raise
    // action events anywhere in the model.
    let response_suffixes = collect_response_suffixes(model, CommunicationPattern::FieldNotify);

    // Step 3: pair each (kind, suffix) with a confirmed field.notify suffix.
    // The dedup key is (kind, suffix) so a suffix that appears as both a
    // getter and a setter produces two distinct pairs without dropping one.
    let mut pairs = Vec::new();
    let mut seen: std::collections::HashSet<(FieldAccessKind, String)> =
        std::collections::HashSet::new();
    for (kind, suffix, request_event) in &requests {
        if !response_suffixes.contains(suffix) {
            continue;
        }
        let key = (*kind, suffix.clone());
        if !seen.insert(key) {
            continue;
        }
        let response_event = format!(
            "{}.{}",
            CommunicationPattern::FieldNotify.prefix_str(),
            suffix
        );
        pairs.push(ServerFieldAccessPair {
            request_event: request_event.clone(),
            response_event,
            kind: *kind,
        });
    }
    pairs
}

/// Detect server-side eventgroup notification events from deploy.yaml.
///
/// SCE_MESH.md §mesh-8.1: the `server.events` block in deploy.yaml declares
/// events the machine can publish spontaneously (without a preceding
/// request) via the transport's native pub/sub mechanism. Detection is
/// transport-aware:
///
///   - **SOME/IP**: requires `event_group:` binding (name-resolved to
///     `event_group_id` + `event_id` via vsomeip.json). The `event_group`
///     field is the declaration — without it, the event is not offered.
///   - **Zenoh**: has no eventgroup concept. Instead, any `field.notify.*`
///     or `event.notification.*` event declared in `server.events` is
///     recognized as an eventgroup publish event. The event name prefix
///     is the declaration; no `event_group:` field required.
///
/// Events that also appear in field_access_pairs (e.g.
/// `field.notify.vehicle_speed` with both a getter and an eventgroup
/// binding) are included — both paths coexist at runtime, discriminated
/// by `correlation_id` presence.
pub fn detect_server_eventgroup_events(
    server_cfg: &super::deploy::ServerConfig,
) -> Vec<ServerEventgroupEvent> {
    use super::pattern::CommunicationPattern;
    let is_publish_event = |event_name: &str| -> bool {
        CommunicationPattern::FieldNotify
            .match_suffix(event_name)
            .is_some()
            || CommunicationPattern::Notification
                .match_suffix(event_name)
                .is_some()
    };

    server_cfg
        .events
        .iter()
        .filter(|(event_name, binding)| {
            if server_cfg.transport == "someip" {
                // SOME/IP: event_group binding required (resolves to IDs).
                binding.event_group.is_some()
            } else {
                // Zenoh and others: event name prefix is the declaration.
                is_publish_event(event_name)
            }
        })
        .map(|(event_name, _binding)| ServerEventgroupEvent {
            event: event_name.clone(),
        })
        .collect()
}

/// Inject synthetic `<send>` actions for server response events.
///
/// SCE_MESH.md §mesh-13 Session E / §mesh-8.3: the SCXML spec says server machines
/// use `<raise event="service.response.X">` or `<raise event="field.notify.X">`
/// for responses. `<raise>` puts events in the internal queue only — the
/// mesh send callback does not fire. This function injects a synthetic
/// `<send>` action alongside each qualifying raise, so the transport
/// layer receives the response event through the mesh send callback.
///
/// The injected send targets `#{scxml_name}` (self-target). The topology
/// pipeline exempts this target from binding resolution and coverage
/// validation (it is a server-internal route, not a cross-machine send).
///
/// `response_events` is the full set of event names that should be
/// intercepted — the caller merges RPC response events and FieldAccess
/// notify events (and any future server-response kind) into a single set
/// so this function owns one responsibility: "after any raise of a known
/// response event, append a synthetic self-send". A raise is any the
/// machine's content holds ([`SCXMLModel::content_blocks_mut`]), an
/// `<if>`'s branches and a `<foreach>`'s body among it: the send stands in
/// the list its raise stands in, so it is made when the raise is.
///
/// Answers the events injected, one for each raise. Called again on the
/// model it answered it injects nothing: a raise its send follows is left
/// as it is (the pipeline calls it before the machine is generated and
/// again inside `compile_mesh_transport`).
///
/// Must be called BEFORE `collect_send_summary` so the synthetic sends
/// are visible to pattern detection.
pub fn inject_server_response_sends(
    model: &mut crate::model::SCXMLModel,
    response_events: &std::collections::HashSet<String>,
) -> Vec<String> {
    let mut injected = Vec::new();
    if response_events.is_empty() {
        return injected;
    }

    // The self-target for injected sends. Uses the SCXML name attribute
    // (e.g., "motor") so the target is `#motor`. Falls back to model.name
    // (file stem) if no SCXML name is declared.
    let scxml_name = if model.scxml_name.is_empty() {
        &model.name
    } else {
        &model.scxml_name
    };
    let self_target = format!("#{scxml_name}");
    for mut block in model.content_blocks_mut() {
        follow_responses(
            block.actions(),
            response_events,
            &self_target,
            &mut injected,
        );
    }
    injected
}

/// Put a send to `self_target` after each raise in `actions` of one of
/// `response_events` that none follows, in every list nested in them as well,
/// and note its event in `injected` ([`inject_server_response_sends`]).
fn follow_responses(
    actions: &mut Vec<crate::model::Action>,
    response_events: &std::collections::HashSet<String>,
    self_target: &str,
    injected: &mut Vec<String>,
) {
    let mut at = 0;
    while at < actions.len() {
        for block in actions[at].nested_blocks_mut() {
            follow_responses(block, response_events, self_target, injected);
        }
        let action = &actions[at];
        at += 1;
        if action.action_type != "raise" || !response_events.contains(&action.event) {
            continue;
        }
        let followed = actions.get(at).is_some_and(|next| {
            next.action_type == "send" && next.event == action.event && next.target == self_target
        });
        if followed {
            continue;
        }
        let event = action.event.clone();
        actions.insert(
            at,
            crate::model::Action {
                action_type: "send".to_string(),
                event: event.clone(),
                target: self_target.to_string(),
                ..crate::model::Action::default()
            },
        );
        injected.push(event);
        at += 1;
    }
}

/// Resolve a deploy.yaml `server:` section into a [`ServerBinding`].
///
/// Applies the same external-config resolution pipeline as client bindings:
/// SOME/IP service names resolve against vsomeip.json, per-event method
/// names resolve to numeric IDs. The result is a fully typed transport
/// state ready for codegen.
pub fn resolve_server_binding(
    server_cfg: &super::deploy::ServerConfig,
    pairs: &[ServerRpcPair],
    fire_forget_events: &[String],
    field_access_pairs: &[ServerFieldAccessPair],
    eventgroup_events: &[ServerEventgroupEvent],
    machine_name: &str,
    external: &super::external::ExternalResolution,
) -> Result<ServerBinding, TopologyError> {
    use super::pattern::CommunicationPattern;

    // Build event patterns from RPC pairs + FireForget events + FieldAccess
    // pairs (all inbound request events). The response/notify events
    // themselves do not appear in `event_patterns` — they flow through
    // `handleServerResponse`, not the inbound receive path.
    let mut event_patterns: Vec<EventPatternInfo> = pairs
        .iter()
        .map(|pair| EventPatternInfo {
            event: pair.request_event.clone(),
            pattern_kind_value: CommunicationPattern::ServiceRequest.wire_value(),
            reply_event: Some(pair.response_event.clone()),
        })
        .collect();
    for event in fire_forget_events {
        event_patterns.push(EventPatternInfo {
            event: event.clone(),
            pattern_kind_value: CommunicationPattern::FireForget.wire_value(),
            reply_event: None,
        });
    }
    for pair in field_access_pairs {
        let pattern = match pair.kind {
            FieldAccessKind::Getter => CommunicationPattern::FieldGet,
            FieldAccessKind::Setter => CommunicationPattern::FieldSet,
        };
        event_patterns.push(EventPatternInfo {
            event: pair.request_event.clone(),
            pattern_kind_value: pattern.wire_value(),
            reply_event: Some(pair.response_event.clone()),
        });
    }

    // Build transport state from server config
    let state = build_server_transport_state(server_cfg, machine_name, external)?;

    // SOME/IP requires deploy.yaml to declare a method/getter/setter
    // binding for every inbound event so the external resolver produces
    // a numeric ID. Zenoh shares the single server key across every event
    // (subscriber/queryable callback dispatches by `env.type`), so it
    // needs no per-event binding.
    if server_cfg.transport == "someip" {
        for event in fire_forget_events {
            let has_method_binding = match &state {
                TransportState::Someip { event_bindings, .. } => matches!(
                    event_bindings.get(event),
                    Some(SomeipEventIds::Method { .. })
                ),
                _ => false,
            };
            if !has_method_binding {
                let server_target = TargetId::new("#_server").expect("static target ID");
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target,
                    transport: "someip".to_string(),
                    field: format!(
                        "server.events.\"{event}\".method (required for FireForget server handler)"
                    ),
                });
            }
        }
        for pair in field_access_pairs {
            let (expected, field_label) = match pair.kind {
                FieldAccessKind::Getter => ("getter", "getter"),
                FieldAccessKind::Setter => ("setter", "setter"),
            };
            let has_binding = match &state {
                TransportState::Someip { event_bindings, .. } => {
                    match event_bindings.get(&pair.request_event) {
                        Some(SomeipEventIds::Getter { .. }) if expected == "getter" => true,
                        Some(SomeipEventIds::Setter { .. }) if expected == "setter" => true,
                        _ => false,
                    }
                }
                _ => false,
            };
            if !has_binding {
                let server_target = TargetId::new("#_server").expect("static target ID");
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target,
                    transport: "someip".to_string(),
                    field: format!(
                        "server.events.\"{}\".{field_label} (required for FieldAccess server handler)",
                        pair.request_event
                    ),
                });
            }
        }
        // Eventgroup events require an event_group binding so the external
        // resolver produces event_group_id + event_id.
        for eg in eventgroup_events {
            let has_eventgroup_binding = match &state {
                TransportState::Someip { event_bindings, .. } => matches!(
                    event_bindings.get(&eg.event),
                    Some(SomeipEventIds::EventGroup { .. })
                ),
                _ => false,
            };
            if !has_eventgroup_binding {
                let server_target = TargetId::new("#_server").expect("static target ID");
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target,
                    transport: "someip".to_string(),
                    field: format!(
                        "server.events.\"{}\".event_group (required for eventgroup notification)",
                        eg.event
                    ),
                });
            }
        }
    }

    Ok(ServerBinding {
        rpc_pairs: pairs.to_vec(),
        fire_forget_events: fire_forget_events.to_vec(),
        field_access_pairs: field_access_pairs.to_vec(),
        eventgroup_events: eventgroup_events.to_vec(),
        state,
        event_patterns,
        response_deadline_ms: server_cfg.response_deadline_ms,
        instance_pool: server_cfg.instances.clone(),
    })
}

/// Build the server-side [`TransportState`] from a `ServerConfig`.
///
/// SOME/IP: service IDs and per-event method IDs come from
/// `ExternalResolution.server_bindings` (already resolved in external.rs).
/// Zenoh: key expression is taken directly from deploy.yaml.
fn build_server_transport_state(
    server_cfg: &super::deploy::ServerConfig,
    machine_name: &str,
    external: &super::external::ExternalResolution,
) -> Result<TransportState, TopologyError> {
    let server_target = TargetId::new("#_server").expect("static target ID");

    match server_cfg.transport.as_str() {
        "someip" => {
            // Service identity + per-event IDs already resolved by
            // external.rs into `server_bindings[machine_name]`.
            let resolution = external.server_bindings.get(machine_name).ok_or_else(|| {
                TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target.clone(),
                    transport: "someip".to_string(),
                    field: "service (required for server-side SOME/IP)".to_string(),
                }
            })?;

            Ok(TransportState::Someip {
                service: resolution.service_ids,
                event_bindings: resolution.by_event.clone(),
                extra: server_cfg.extra.clone(),
            })
        }
        "zenoh_keyexpr" => {
            // SCE_MESH.md §mesh-15.1: the server-side counterpart of the
            // per-target mapping. A machine that answers queries declares
            // its queryable on the key expression its `server:` block
            // names, so the same deploy.yaml-only rule holds in the
            // receive direction — this is what lets the build tool derive
            // a subscriber's key from the publisher's topology entry
            // instead of requiring both sides to agree in prose. Absent
            // `key:` is rejected rather than defaulted: a silent empty
            // key would declare a queryable nobody can address.
            let key = server_cfg
                .key
                .clone()
                .ok_or_else(|| TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target,
                    transport: "zenoh_keyexpr".to_string(),
                    field: "key (required for server-side Zenoh queryable)".to_string(),
                })?;
            Ok(TransportState::ZenohKeyexpr {
                key,
                extra: server_cfg.extra.clone(),
            })
        }
        "custom_tcp" => {
            // SCE_MESH.md §mesh-10.4.4: the server side of custom_tcp is
            // addressed by the device's `transports.custom_tcp.listen:`
            // endpoint, which is declared once per device rather than per
            // machine. There is consequently no per-server binding field
            // to require here — unlike SOME/IP (numeric service identity)
            // and Zenoh (`key:`), whose addressing lives on the server
            // block itself.
            //
            // Inbound requests arrive on that shared listener and are
            // answered on the connection they arrived on, so the server
            // needs no address for the client either.
            Ok(TransportState::CustomTcp {
                connect: String::new(),
                extra: server_cfg.extra.clone(),
            })
        }
        "dds" => {
            // The server reads the request-leg topic named here and
            // answers on the reply topic derived from it, so `topic:` is
            // the whole of its addressing — the same shape Zenoh's `key:`
            // has, and unlike custom_tcp whose server address is the
            // device's listen endpoint.
            let topic = server_cfg.topic.clone().unwrap_or_default();
            if topic.is_empty() {
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: server_target,
                    transport: "dds".to_string(),
                    field: "topic".to_string(),
                });
            }
            Ok(TransportState::Dds {
                topic,
                extra: server_cfg.extra.clone(),
            })
        }
        other => Err(TopologyError::MissingBindingField {
            machine: machine_name.to_string(),
            target: server_target,
            transport: other.to_string(),
            field: "server transport must be 'someip', 'zenoh_keyexpr', 'custom_tcp', or 'dds'"
                .to_string(),
        }),
    }
}

// ── Single-pass send action collection ──────────────────────

/// Details of a single `<send>` action, collected for downstream validators.
/// SCE_MESH.md §mesh-13 path B: no longer carries sce:* attribute values — pattern
/// and reply pairing are derived from the event name by the analyzer.
///
/// Only actions with a non-empty `target` attribute are captured; empty-target
/// (e.g. `targetexpr`-only) sends produce a [`DynamicTargetSend`] instead.
#[derive(Debug, Clone)]
pub struct SendActionDetail {
    /// The state containing the `<send>`.
    pub state: String,
    /// The `target` attribute (e.g. "#motor"), non-empty by construction.
    pub target: TargetId,
    /// The `event` attribute.
    pub event: String,
    /// Pattern detected at summary-collection time from the event name.
    /// `None` for application-specific events (no reserved prefix match).
    /// Caching here avoids re-running `detect_pattern` in every consumer.
    pub pattern: Option<super::pattern::CommunicationPattern>,
}

/// Pre-collected `<send>` action data from a single model traversal.
///
/// Created by `collect_send_summary()` and consumed by `resolve_targets()`,
/// `validate_pattern_capability()`, and `check_sender_event_coverage()`.
/// Eliminates redundant model traversals.
#[derive(Debug)]
pub struct SendActionSummary {
    /// Deduplicated external targets from both `<send target="#X">`
    /// and `<invoke type="sce:mesh-rpc" src="#X">`. Unified in one
    /// set so the deploy.yaml resolution pipeline handles every
    /// cross-machine interaction through a single path; a target
    /// reached only by mesh-rpc invokes is just as "external" as one
    /// reached only by `<send>`.
    pub targets: BTreeSet<TargetId>,
    /// Every `<send targetexpr>`, with what the build could settle for it.
    pub dynamic_sends: Vec<DynamicTargetSend>,
    /// The written events of the `<send targetexpr>`s that may name a Mesh
    /// peer, deduplicated — `None` among them when one names its event by
    /// `eventexpr`. [`contribute_targetexpr_partials`] spreads them over the
    /// machine's declared bindings, as `srcexpr_sites` are spread, because
    /// the value is one of those bindings or no peer at all.
    pub targetexpr_events: Vec<Option<String>>,
    /// (target, event) pairs for event coverage validation.
    pub target_events: Vec<(TargetId, String)>,
    /// Per-action details for QoS and pattern validation.
    pub actions: Vec<SendActionDetail>,
    /// Mesh-RPC invoke sites keyed by the target their `src="#X"`
    /// resolves to. Consumed by [`contribute_send_partials`] — each partial
    /// target pops its bucket and carries the sites through to
    /// [`ResolvedTarget::invoke_sites`]. Absent targets yield an
    /// empty site list (i.e. a pure-`<send>` target).
    pub invoke_sites_by_target: BTreeMap<TargetId, Vec<MeshRpcInvokeSite>>,
    /// Mesh-RPC invoke sites whose target is an `srcexpr`, which no
    /// build-time lookup resolves to one key.
    ///
    /// They are carried apart from `invoke_sites_by_target` because they
    /// belong to EVERY declared binding rather than to one: SCE_MESH.md
    /// §9.5 defines the srcexpr target as "a static deploy.yaml binding
    /// whose key the expression resolves to", and §9.5 again as a choice
    /// "among already-declared bindings". [`contribute_srcexpr_partials`]
    /// spreads them over the machine's bindings so the generated router
    /// carries a dispatch entry for each one the expression could name.
    pub srcexpr_sites: Vec<MeshRpcInvokeSite>,
}

/// The target a written `<send target>` or mesh-rpc `src` resolves to in the
/// deployment: the machine whose binding carries it. That is the target as
/// written, or, for the origin of an instance of an open machine,
/// `mesh://<machine>/<instance>` (docs/adr/0113, D2), its machine's `#<machine>`:
/// the instance is reached over the one binding of its machine, and is bound
/// by the router when it arrives.
pub(super) fn addressed_target(raw: &str) -> Option<TargetId> {
    match crate::host_processor_analyzer::instance_origin(raw) {
        Some(name) => {
            let machine = name.split_once('/').map_or(name, |(machine, _)| machine);
            TargetId::new(format!("#{machine}"))
        }
        None => TargetId::new(raw),
    }
}

/// Collect all `<send>` action data from an SCXML model in a single pass.
///
/// Replaces five separate `for_each_send_action` traversals with one.
/// Each downstream validator reads from the summary instead of re-traversing.
pub fn collect_send_summary(model: &SCXMLModel) -> SendActionSummary {
    let mut targets = BTreeSet::new();
    let mut dynamic_sends = Vec::new();
    let mut targetexpr_events: Vec<Option<String>> = Vec::new();
    let mut target_events = Vec::new();
    let mut actions = Vec::new();

    for_each_send_action(model, |state_id, _site, action| {
        if !action.targetexpr.is_empty() {
            // The send the host routers' dynamic Mesh branch asks about is
            // the one this router must be ready for: one predicate, so the
            // two cannot come to disagree about which sends may name a peer.
            let reach = if !crate::host_processor_analyzer::may_name_a_mesh_peer(action) {
                DynamicTargetReach::NotRouted
            } else if action.event.is_empty() {
                DynamicTargetReach::PatternUnknown
            } else {
                DynamicTargetReach::DeclaredBindings
            };
            if reach != DynamicTargetReach::NotRouted {
                let event = (!action.event.is_empty()).then(|| action.event.clone());
                if !targetexpr_events.contains(&event) {
                    targetexpr_events.push(event);
                }
            }
            dynamic_sends.push(DynamicTargetSend {
                state: state_id.to_string(),
                targetexpr: action.targetexpr.clone(),
                reach,
            });
        }

        // Empty-target sends (e.g. targetexpr-only) are recorded above but
        // contribute no SendActionDetail — the downstream validators, event
        // coverage among them, judge written targets only.
        let Some(tid) = addressed_target(&action.target) else {
            return;
        };

        // External (non-internal) static targets feed deploy.yaml resolution
        // and event-coverage analysis.
        if !tid.is_internal() {
            targets.insert(tid.clone());
            target_events.push((tid.clone(), action.event.clone()));
        }

        // Per-action details for pattern validation (includes internal
        // targets; validators filter them via TargetId::is_internal()).
        actions.push(SendActionDetail {
            state: state_id.to_string(),
            target: tid,
            event: action.event.clone(),
            pattern: super::pattern::detect_pattern(&action.event),
        });
    });

    // SCE Mesh §mesh-9.5: collect `<invoke type="sce:mesh-rpc">` sites.
    // Each invoke's `src="#target"` becomes an external target that
    // goes through the same deploy.yaml resolution as `<send>`
    // targets — the transport selects the RPC wire (SOME/IP method
    // call, Zenoh get/reply) and the deadline binding supplies any
    // fallback for missing per-invoke deadlines (§mesh-9.5 precedence).
    let mut invoke_sites_by_target: BTreeMap<TargetId, Vec<MeshRpcInvokeSite>> = BTreeMap::new();
    let mut srcexpr_sites: Vec<MeshRpcInvokeSite> = Vec::new();
    for invoke in &model.invokes {
        let Invoke::MeshRpc(info) = invoke else {
            continue;
        };
        // Only the `Src` variant names ONE target at build time.
        // `SrcExpr` is evaluated at `<invoke>` entry and looked up
        // against the static topology, so its candidates are the
        // machine's declared bindings — every one of them, since the
        // expression decides at run time which it names. Carried to
        // `contribute_srcexpr_partials`, which spreads the site over
        // them; a name no binding carries is the §9.5 miss, and it
        // stays a miss because the router has the others to compare it
        // against.
        //
        // ⚠ Skipping the site here is what this used to do, and it left
        // a document whose only mesh-rpc invoke is an `srcexpr` with an
        // EMPTY router: `<machine>_transport.h` was not emitted at all,
        // so `performMeshInvoke` returned false and every resolution
        // missed — including the ones deploy.yaml had a binding for.
        // Both srcexpr fixtures carried a static `src` invoke in an
        // unreachable state to work around it (measured 2026-09-22).
        let Some(src_literal) = info.target.src_literal() else {
            srcexpr_sites.push(MeshRpcInvokeSite {
                state_name: info.base.state_name.clone(),
                invoke_id: info.base.invoke_id.clone(),
                field_suffix: info.base.field_suffix.clone(),
                mesh_event: info.mesh_event.clone(),
                deadline_ms: info.deadline_ms,
                params: info.base.params.clone(),
            });
            continue;
        };
        let Some(tid) = addressed_target(src_literal) else {
            // `src` malformed — pure-parse problem that should have
            // been flagged earlier. Skip rather than invent a
            // diagnostic in the wrong layer.
            continue;
        };
        if tid.is_internal() {
            // `src="#_internal"` or sibling — not a mesh target. Skip;
            // W3C semantics already cover the internal delivery.
            continue;
        }
        targets.insert(tid.clone());
        invoke_sites_by_target
            .entry(tid)
            .or_default()
            .push(MeshRpcInvokeSite {
                state_name: info.base.state_name.clone(),
                invoke_id: info.base.invoke_id.clone(),
                field_suffix: info.base.field_suffix.clone(),
                mesh_event: info.mesh_event.clone(),
                deadline_ms: info.deadline_ms,
                params: info.base.params.clone(),
            });
    }

    SendActionSummary {
        targets,
        dynamic_sends,
        targetexpr_events,
        target_events,
        actions,
        invoke_sites_by_target,
        srcexpr_sites,
    }
}

/// Refuse a literal address of an open machine in `model`, the document of the
/// machine `machine_name` (docs/adr/0113, D2): `<send target="#m">` and
/// `<invoke type="sce:mesh-rpc" src="#m">` name a machine that runs as any
/// number of instances, and so name none of them. An instance is addressed by
/// the origin its event carried.
///
/// Where the instances of the machine act for persons (`members.person`), a
/// literal that names one of them, `mesh://m/a1`, is refused too (docs/adr/0116,
/// the amendment of 2026-12-28), in an entry of `sce:targets` as well: it does
/// not say for whom it was given and reaches nobody, or it carries a tag no
/// document can know. The one it may name is whoever stands there for nobody,
/// `mesh://m/a1;for=nobody`, where an instance may.
///
/// Every `<send>` a state runs is read, nesting included, by the predicate the
/// host routers take a literal peer by ([`is_static_mesh_send`]), or the
/// origin of an instance ([`is_static_instance_send`]). Sites are
/// judged in order of their state and what they wrote, so the refusal reported
/// is the same on every run.
pub fn refuse_literal_open_targets(
    model: &SCXMLModel,
    deploy: &DeployConfig,
    machine_name: &str,
) -> Result<(), TopologyError> {
    let members = deploy.open_members();
    let mut sites: BTreeSet<(String, String, NamedLiterally)> = BTreeSet::new();
    let mut literal = |state: &str, address: &str, written: String| {
        if let Some(named) = named_literally(&members, address) {
            sites.insert((state.to_string(), written, named));
        }
    };
    crate::host_processor_analyzer::walk_model_actions(model, &mut |state, action| {
        if is_static_mesh_send(action) || is_static_instance_send(action) {
            let written = format!("<send target=\"{}\">", action.target);
            literal(state, &action.target, written);
        }
        for entry in &action.targets {
            literal(state, entry, format!("<send sce:targets=\"{entry}\">"));
        }
    });
    for invoke in &model.invokes {
        let Invoke::MeshRpc(info) = invoke else {
            continue;
        };
        if let Some(src) = info.target.src_literal() {
            let written = format!("<invoke type=\"sce:mesh-rpc\" src=\"{src}\">");
            literal(&info.base.state_name, src, written);
        }
    }
    match sites.into_iter().next() {
        Some((state, written, NamedLiterally::Machine(target))) => {
            Err(TopologyError::OpenMachineNamedLiterally {
                machine: machine_name.to_string(),
                state,
                target,
                written,
            })
        }
        Some((state, written, NamedLiterally::Instance { address, required })) => {
            Err(TopologyError::InstanceNamedLiterally {
                machine: machine_name.to_string(),
                state,
                address,
                written,
                required,
            })
        }
        None => Ok(()),
    }
}

/// What a literal address names and may not ([`refuse_literal_open_targets`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum NamedLiterally {
    /// An open machine, by its name.
    Machine(TargetId),
    /// An instance of one whose instances act for persons, each with a proof
    /// where `required`.
    Instance { address: String, required: bool },
}

/// What `address` names of the open machines of a deployment, by their
/// `members:`, that a document may not write; `None` for one it may.
fn named_literally(
    members: &BTreeMap<String, MembersConfig>,
    address: &str,
) -> Option<NamedLiterally> {
    let Some((name, given_for)) = instance_address(address) else {
        return TargetId::new(address)
            .filter(|target| members.contains_key(target.name()))
            .map(NamedLiterally::Machine);
    };
    let (machine, _) = name.split_once('/')?;
    let required = match members.get(machine)?.person?.proof {
        PersonProof::Required => true,
        PersonProof::Accepted => false,
    };
    let taken = match given_for {
        GivenFor::Nobody => !required,
        GivenFor::Unsaid | GivenFor::Person(_) => false,
    };
    (!taken).then(|| NamedLiterally::Instance {
        address: address.to_string(),
        required,
    })
}

/// Refuse a statement of `model`, the document of the machine `machine_name`, that
/// puts a text of `_event.origin` into a place too short for the address of an
/// instance that acts for a person (docs/adr/0116, the amendment of 2026-12-28).
///
/// An address is as long as the id its instance chose, so such a statement fails
/// for some of them when it runs and for no other. How long one may be is known
/// here: the machines of `members.person` that are bound to this one, the longest
/// name of them. A document of another data model than `sce-static` bounds no
/// text, and a machine bound to none of them is held to nothing.
pub fn refuse_short_origins(
    model: &SCXMLModel,
    deploy: &DeployConfig,
    machine_name: &str,
) -> Result<(), TopologyError> {
    let members = deploy.open_members();
    let bound = deploy
        .device_for_machine(machine_name)
        .and_then(|device| device.machines.get(machine_name))
        .into_iter()
        .flat_map(|machine| machine.bindings.keys())
        .filter(|target| {
            members
                .get(target.name())
                .is_some_and(|members| members.person.is_some())
        })
        .map(|target| (longest_instance_address(target.name()), target.name()))
        .max();
    let Some((longest, open)) = bound else {
        return Ok(());
    };
    // A name past 2^32 bytes is no name a deployment is read with.
    let longest = u32::try_from(longest).unwrap_or(u32::MAX);
    match origin_stores(model, longest).into_iter().next() {
        Some(store) => Err(TopologyError::OriginPastBound {
            machine: machine_name.to_string(),
            open: open.to_string(),
            store: Box::new(store),
        }),
        None => Ok(()),
    }
}

/// Refuse a `<send>` of `model`, the document of the machine `machine_name`, that
/// carries a reference to a blob to a peer that cannot ask this machine's store for
/// it (docs/adr/0153, D3). `targets` are the peers the deployment binds the machine
/// to, and `pooled` says that the machine keeps its sessions in a store (`sessions:`).
/// Only a written target is judged: a document that holds a reference is a
/// `sce-static` one, whose computed target names a session of the machine or an
/// instance of an open machine (`sce:targets`), and an open machine is bound over
/// `https` alone.
pub fn refuse_references_out_of_reach(
    model: &SCXMLModel,
    targets: &[ResolvedTarget],
    machine_name: &str,
    pooled: bool,
) -> Result<(), TopologyError> {
    let mut refused: Option<TopologyError> = None;
    crate::host_processor_analyzer::walk_model_actions(model, &mut |state, action| {
        if refused.is_some() || !(is_static_mesh_send(action) || is_static_instance_send(action)) {
            return;
        }
        let Some(field) = crate::forge::blob_ref::carried_by(model, action) else {
            return;
        };
        let named = addressed_target(&action.target);
        let out_of_reach = targets
            .iter()
            .find(|peer| Some(&peer.target) == named.as_ref())
            .and_then(|peer| no_way_to_the_store(&peer.state, pooled));
        if let Some(peer) = out_of_reach {
            refused = Some(TopologyError::ReferenceOutOfReach {
                machine: machine_name.to_string(),
                state: state.to_string(),
                target: action.target.clone(),
                field: field.to_string(),
                peer,
            });
        }
    });
    refused.map_or(Ok(()), Err)
}

/// The most bytes a client of `https` may upload to the machine `machine_name` of `deploy`, whose
/// document is `model`: the largest bound of a reference among the events the machine takes
/// (docs/adr/0153, D7). `None` where none of them holds one.
fn upload_bound(model: &SCXMLModel, deploy: &DeployConfig, machine_name: &str) -> Option<u32> {
    let taken = events_taken(machine_name, model, deploy);
    model
        .imported_records
        .iter()
        .filter(|(_, schema)| event_matches_any(&schema.event_name, &taken))
        .filter_map(|(alias, _)| {
            crate::forge::blob_ref::largest_bound(&model.imported_type_scope, alias)
        })
        .max()
}

/// Hold each accepting `https` binding of the machine `machine_name`, whose document is `model`,
/// to what the machine holds of blobs (docs/adr/0153, D4 and D7), and answer the most bytes a
/// client may upload to it, `None` where the machine takes no reference from one. `blobs:` is
/// written exactly where the machine holds references, and its `uploads:` exactly where it takes
/// one from a client, since what is written anywhere else would silently do nothing; and a client
/// may hold at least one blob of the largest size it may upload. `targets` are the peers
/// `deploy` binds the machine to.
pub fn judge_client_blobs(
    model: &SCXMLModel,
    targets: &[ResolvedTarget],
    deploy: &DeployConfig,
    machine_name: &str,
) -> Result<Option<u32>, TopologyError> {
    let keeps = crate::forge::static_lowering::blob_places::kept_in_tree(model);
    let bound = upload_bound(model, deploy, machine_name);
    for peer in targets {
        let TransportState::Https {
            listen: Some(_),
            blobs,
            ..
        } = &peer.state
        else {
            continue;
        };
        let reason = match (blobs, keeps) {
            (None, false) => continue,
            (None, true) => "is required where the machine holds references to blobs: what a \
                             client holds of them, and how it carries them"
                .to_string(),
            (Some(_), false) => "is read only on a binding of a machine that holds references to \
                                 blobs; this one holds none"
                .to_string(),
            (Some(blobs), true) => match (blobs.uploads, bound) {
                (None, None) => continue,
                (None, Some(bound)) => format!(
                    "names no `uploads`, what a client may upload, and the machine takes an \
                     event that holds a reference to a blob of up to {bound} bytes"
                ),
                (Some(_), None) => "names `uploads`, and no event the machine takes holds a \
                                    reference to a blob"
                    .to_string(),
                (Some(uploads), Some(bound)) if uploads.client_blob_bytes < u64::from(bound) => {
                    format!(
                        "`client_blob_bytes` of its `uploads` is {}, and a client may upload a \
                         blob of {bound} bytes, the largest an event of the machine holds a \
                         reference to",
                        uploads.client_blob_bytes
                    )
                }
                (Some(_), Some(_)) => continue,
            },
        };
        return Err(TopologyError::InvalidBindingField {
            machine: machine_name.to_string(),
            target: peer.target.clone(),
            transport: peer.state.transport_name().to_string(),
            field: "blobs".to_string(),
            reason,
        });
    }
    Ok(bound)
}

/// Why a peer bound as `state` cannot ask the store a machine's references are of for a
/// blob (docs/adr/0153, D3), or nothing where it can: a client of an `https` binding, by
/// the binding's own routes, and a machine of the same store. A server the machine dials
/// reads its own store, which is the one the references of a client are of, and not the
/// one of a machine that is `pooled` in a store itself.
fn no_way_to_the_store(state: &TransportState, pooled: bool) -> Option<NoWayToTheStore> {
    match state {
        TransportState::Https {
            listen: Some(_), ..
        }
        | TransportState::Store { .. } => None,
        TransportState::Https { listen: None, .. } => {
            pooled.then_some(NoWayToTheStore::AnotherServer)
        }
        TransportState::Local
        | TransportState::Shm { .. }
        | TransportState::Someip { .. }
        | TransportState::ZenohKeyexpr { .. }
        | TransportState::CustomTcp { .. }
        | TransportState::Dds { .. }
        | TransportState::Wss { .. }
        | TransportState::ZenohInbox
        | TransportState::HttpApi { .. }
        | TransportState::Unimplemented { .. } => Some(NoWayToTheStore::Transport(
            state.transport_name().to_string(),
        )),
    }
}

/// Collect (target, event) pairs from an SCXML model.
///
/// Used by `validate_event_coverage` (multi-model API). The per-model
/// pipeline uses `SendActionSummary.target_events` instead.
fn collect_target_events(model: &SCXMLModel) -> Vec<(TargetId, String)> {
    let mut pairs = Vec::new();
    for_each_send_action(model, |_, _site, action| {
        if let Some(tid) = addressed_target(&action.target) {
            if !tid.is_internal() {
                pairs.push((tid, action.event.clone()));
            }
        }
    });
    pairs
}

// ── Target resolution ────────────────────────────────────────

/// Analyze `<send>` actions and produce per-target event/pattern/reply
/// metadata by pure inference (no deploy.yaml involvement).
///
/// SCE_MESH.md §mesh-13 path B decomposition: this pass owns pattern detection
/// and topology-inferred RPC pairing. `resolve_targets` consumes the result
/// and is responsible only for matching targets to deploy.yaml bindings.
/// Separating the two enforces single responsibility: pairing is a property
/// of the SCXML event vocabulary, binding is a property of deployment.
///
/// Returns a map `target → Vec<EventPatternInfo>` deduplicated by event name.
pub fn analyze_event_pairs(
    summary: &SendActionSummary,
) -> std::collections::HashMap<TargetId, Vec<EventPatternInfo>> {
    let mut pattern_map: std::collections::HashMap<TargetId, Vec<EventPatternInfo>> =
        std::collections::HashMap::new();

    for action in &summary.actions {
        if action.target.is_internal() || action.event.is_empty() {
            continue;
        }
        // Spec §mesh-14: "everything else → FireForget" — events that don't match
        // a reserved prefix default to FireForget rather than dropping out
        // of the pattern table. Falling out would leave such events with
        // no per-event metadata for codegen to emit, so app-level events
        // (e.g. `brake.activate`) would silently route to no method_id.
        let entry = pattern_map.entry(action.target.clone()).or_default();
        if entry.iter().any(|e| e.event == action.event) {
            continue; // Same event to same target — already captured.
        }
        entry.push(EventPatternInfo::by_name(&action.event));
    }

    // SCE_MESH.md §mesh-9.5: <invoke type="sce:mesh-rpc"> contributes its
    // `_mesh_event` as an RpcRequest event on the target binding. Without
    // this, a SOME/IP binding targeted only by mesh-rpc invokes has an
    // empty `event_patterns` → no per-event method_id constant is emitted
    // → the §mesh-14.4 pool dispatch in invokeMeshRpc finds no method match
    // and silently returns RpcStatus::Unavailable for every invoke. The
    // Zenoh path is independent (ZENOH_KEY_<target> is per-target, not
    // per-event), but the SOME/IP per-event ID resolution is driven off
    // this map so the entry must land here too.
    for (target, sites) in &summary.invoke_sites_by_target {
        for site in sites {
            if site.mesh_event.is_empty() {
                continue;
            }
            let entry = pattern_map.entry(target.clone()).or_default();
            if entry.iter().any(|e| e.event == site.mesh_event) {
                continue;
            }
            let pattern = super::pattern::CommunicationPattern::ServiceRequest;
            entry.push(EventPatternInfo {
                event: site.mesh_event.clone(),
                pattern_kind_value: pattern.wire_value(),
                reply_event: pattern.infer_reply_event(&site.mesh_event),
            });
        }
    }

    pattern_map
}

/// Intermediate target produced by [`contribute_send_partials`] before the
/// external-config stage has filled in per-event SOME/IP IDs. Internal
/// to topology — it exists precisely to keep `ResolvedTarget` free of the
/// half-built `event_bindings: BTreeMap::new()` state. External callers
/// only ever see `ResolvedTarget`, produced by [`build_resolved_targets`].
#[derive(Debug, Clone)]
pub(crate) struct PartialTarget {
    pub target: TargetId,
    pub events: Vec<String>,
    pub transport: String,
    pub extra: std::collections::HashMap<String, serde_yaml_ng::Value>,
    pub event_patterns: Vec<EventPatternInfo>,
    /// See [`ResolvedTarget::subscription_events`]. Populated by the
    /// machine-lifetime synthesis pass; always empty on partials
    /// produced by `contribute_send_partials` from SCXML sends.
    pub subscription_events: Vec<String>,
    /// Mesh-RPC invoke sites targeting this binding. Carried through
    /// to the final [`ResolvedTarget`] unchanged — no external-config
    /// stage touches invokes (per-invoke deadlines / event names are
    /// authoritative from `<param>`, no vsomeip.json lookup needed).
    pub invoke_sites: Vec<MeshRpcInvokeSite>,
    /// SCE_MESH.md §mesh-10.6 per-binding ordering declaration, copied
    /// verbatim from the `BindingConfig`. Carried through to
    /// [`ResolvedTarget::ordering`] so codegen can compute the
    /// per-binding `needs_ordering` decision without revisiting
    /// deploy.yaml.
    pub ordering: crate::mesh::deploy::OrderingRequirement,
    /// The binding's `receipt:` (SCE_MESH.md section 10.11; docs/adr/0109,
    /// D10), copied from the `BindingConfig`; the `https` binding carries it
    /// into its [`TransportState::Https`].
    pub receipt: crate::mesh::deploy::ReceiptMode,
    /// See [`ResolvedTarget::causal`]. Derived from the `BindingConfig` by
    /// [`causal_group`].
    pub causal: Option<crate::mesh::deploy::CausalGroupConfig>,
    /// SCE_MESH.md §mesh-14.6 responder set, derived from the binding's
    /// `reply_from:` by [`responder_set`]. Carried through the partial
    /// so the merge step does not have to revisit deploy.yaml.
    pub responders: Vec<String>,
    /// See [`ResolvedTarget::deadline_ms`]. Copied verbatim from the
    /// `BindingConfig`.
    pub deadline_ms: Option<u64>,
    /// SCE_MESH.md §mesh-16.7 row 3 retry policy, copied verbatim from the
    /// `BindingConfig`. `None` ⇒ no retry layer; OutboundBuffer's
    /// dispatcher goes straight to the transport. `Some(_)` ⇒ codegen
    /// emits a `RetryingDispatcher` per opt-in target and wires the
    /// OutboundBuffer to it.
    pub retry: Option<crate::mesh::deploy::RetryPolicyConfig>,
    /// SCE_MESH.md §mesh-16.7 row 10 auth policy, copied verbatim from the
    /// `BindingConfig`. Threaded through `build_partials` /
    /// `finalize_targets` so `ResolvedTarget.auth` is the codegen
    /// source-of-truth.
    pub auth: Option<crate::mesh::deploy::AuthPolicyConfig>,
    /// SCE_MESH.md §mesh-14.4 — raw `BindingConfig.instance_from` copied
    /// for SOME/IP pool resolution in [`finalize_targets`]. `None`
    /// means no SOME/IP pool is requested at this binding; the exact
    /// SOME/IP validation (transport match, instances pairing) has
    /// already run at parse time in `validate_pool_capability` so
    /// `Some(_)` here implies a SOME/IP binding.
    pub instance_from: Option<String>,
    /// SCE_MESH.md §mesh-14.4 — raw `BindingConfig.instances` copied for
    /// SOME/IP pool resolution. `None` / empty means no bounded pool.
    pub instances: Option<Vec<u16>>,
    /// SCE_MESH.md §mesh-14.4 — raw `BindingConfig.members` copied for
    /// string-segment pool resolution (DDS). `None` / empty means no
    /// bounded pool. The typed-instance counterpart is
    /// [`Self::instances`]; a binding carries at most one of the two,
    /// enforced at parse time by `validate_pool_capability`.
    pub members: Option<Vec<String>>,
}

/// SCXML-outbound contributor (SCE_MESH.md §mesh-9.5 `<invoke>` + §mesh-13 `<send>`).
///
/// Resolves every `<send>`/`<invoke>` target in the model against the
/// machine's deploy.yaml bindings and produces a [`PartialTarget`] per
/// target, with outbound slot fields (`events`, `event_patterns`,
/// `invoke_sites`) populated from the model and binding-derived fields
/// (`transport`, `extra`, `ordering`, `instance_from`, `instances`) copied
/// from the binding. The inbound slot (`subscription_events`) is left empty
/// — that slot belongs to [`contribute_subscription_partials`].
///
/// Also emits [`DeadlineOverrideNotice`]s when per-invoke `_mesh_deadline_ms`
/// disagrees with the binding's fallback: SCXML-specific metadata the CLI
/// surfaces to the operator, not part of the resolved-target shape.
///
/// Returns `TopologyError::UnresolvedTargets` when an SCXML target has no
/// binding, and `OrderingCannotBeGuaranteed` when one asks for an order its
/// transport cannot carry. A malformed binding is [`validate_binding_extras`]'s to
/// refuse, over the targets every contributor brought in.
pub(crate) fn contribute_send_partials(
    summary: &SendActionSummary,
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
    machine_name: &str,
) -> Result<(Vec<PartialTarget>, Vec<DeadlineOverrideNotice>), TopologyError> {
    if summary.targets.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    // Build events-per-target map from summary
    let mut events_map: std::collections::HashMap<TargetId, Vec<String>> =
        std::collections::HashMap::new();
    for (target, event) in &summary.target_events {
        events_map
            .entry(target.clone())
            .or_default()
            .push(event.clone());
    }

    // Pattern metadata + RPC reply pairing — pure event-vocabulary inference.
    let mut pattern_map = analyze_event_pairs(summary);

    // Validate: every SCXML target must have a deploy.yaml binding
    let mut unresolved: Vec<TargetId> = Vec::new();
    let mut partials = Vec::new();
    let mut deadline_overrides: Vec<DeadlineOverrideNotice> = Vec::new();

    for target in &summary.targets {
        match bindings.get(target) {
            Some(binding) => {
                // SCE_MESH.md §mesh-9.5 deadline precedence:
                //   1. per-invoke <param name="_mesh_deadline_ms">    (authoritative)
                //   2. deploy.yaml bindings.<target>.deadline_ms      (fallback)
                //   3. absent ⇒ no deadline
                // Apply (2) when (1) is None; emit a notice when both
                // are present with different values so the deploy author
                // can see the override took effect.
                let raw_sites = summary
                    .invoke_sites_by_target
                    .get(target)
                    .cloned()
                    .unwrap_or_default();
                let merged_sites = raw_sites
                    .into_iter()
                    .map(|mut site| {
                        match (site.deadline_ms, binding.deadline_ms) {
                            (Some(per), Some(bind)) if per != bind => {
                                deadline_overrides.push(DeadlineOverrideNotice {
                                    state: site.state_name.clone(),
                                    target: target.clone(),
                                    invoke_id: site.invoke_id.clone(),
                                    param_value: per,
                                    binding_value: bind,
                                });
                            }
                            (None, Some(bind)) => {
                                site.deadline_ms = Some(bind);
                            }
                            _ => {}
                        }
                        site
                    })
                    .collect();
                partials.push(PartialTarget {
                    target: target.clone(),
                    events: events_map.remove(target).unwrap_or_default(),
                    transport: binding.transport.clone(),
                    extra: binding.extra.clone(),
                    event_patterns: pattern_map.remove(target).unwrap_or_default(),
                    invoke_sites: merged_sites,
                    ordering: binding.ordering,
                    receipt: binding.receipt(),
                    causal: causal_group(binding),
                    responders: responder_set(target, binding),
                    deadline_ms: binding.deadline_ms,
                    retry: binding.retry,
                    auth: binding.auth.clone(),
                    instance_from: binding.instance_from.clone(),
                    instances: binding.instances.clone(),
                    members: binding.members.clone(),
                    // Machine-lifetime subscription interest is layered
                    // on by `contribute_subscription_partials` via the
                    // `build_resolved_targets` merge step; SCXML-send
                    // partials always start with an empty slot here.
                    subscription_events: Vec::new(),
                });
            }
            None => {
                unresolved.push(target.clone());
            }
        }
    }

    if !unresolved.is_empty() {
        return Err(TopologyError::UnresolvedTargets {
            machine: machine_name.to_string(),
            targets: unresolved,
        });
    }

    for pt in &partials {
        // SCE_MESH.md §mesh-10.6.2: `ordering: required` on a transport whose
        // broadcast semantics leave no per-(sender, receiver) sequence
        // domain is structurally unrepairable by a runtime buffer.
        // Reject at topology time with an actionable diagnostic rather
        // than deferring to a silently-incorrect OrderingBuffer that
        // cannot distinguish "skipped for me" from "not destined for me".
        if pt.ordering == crate::mesh::deploy::OrderingRequirement::Required {
            if let Some(desc) = super::transport::lookup(&pt.transport) {
                if !desc.ordering_representable {
                    return Err(TopologyError::OrderingCannotBeGuaranteed {
                        machine: machine_name.to_string(),
                        target: pt.target.clone(),
                        transport: pt.transport.clone(),
                    });
                }
            }
        }
    }

    Ok((partials, deadline_overrides))
}

/// Each binding of `partials` provides what its transport requires, and what
/// it declares beyond that is well formed. Without this, a missing field would
/// only surface as a C++ `#error` in the generated template, or as the panic of
/// an arm of [`build_transport_state`] that reads what it proved.
///
/// Asked of the merged list, whichever contributor brought a binding in: one
/// reached only by a `targetexpr`, an `srcexpr` or a subscription is the same
/// binding, read by the same arms. An open machine's is reached by nothing else
/// (docs/adr/0113, D2).
fn validate_binding_extras(
    machine_name: &str,
    partials: &[PartialTarget],
) -> Result<(), TopologyError> {
    for pt in partials {
        if let Some(desc) = super::transport::lookup(&pt.transport) {
            for &field in desc.required_binding_fields {
                if !pt.extra.contains_key(field) {
                    return Err(TopologyError::MissingBindingField {
                        machine: machine_name.to_string(),
                        target: pt.target.clone(),
                        transport: pt.transport.clone(),
                        field: field.to_string(),
                    });
                }
            }
        }

        // Transport-specific optional field validation. These fields are
        // optional (fall back to defaults) but must be well-formed when
        // present. SCE_MESH.md Section 7.5.
        if pt.transport == "shm" {
            validate_shm_extras_partial(machine_name, pt)?;
        }
        if pt.transport == "wss" {
            validate_wss_extras_partial(machine_name, pt)?;
        }
        if pt.transport == "https" {
            validate_https_extras_partial(machine_name, pt)?;
        }
        if pt.transport == "store" {
            validate_store_extras_partial(machine_name, pt)?;
        }
        if pt.transport == super::http_api::TRANSPORT {
            super::http_api::check_fields(&pt.extra).map_err(|(field, reason)| {
                TopologyError::InvalidBindingField {
                    machine: machine_name.to_string(),
                    target: pt.target.clone(),
                    transport: pt.transport.clone(),
                    field: field.to_string(),
                    reason,
                }
            })?;
        }

        // SOME/IP per-event ID validation runs after `finalize_targets`
        // has fanned the per-binding resolution out into per-event entries.
    }
    Ok(())
}

/// docs/adr/0182, D5: a request that waits for its reply
/// (`<invoke type="sce:mesh-rpc">`) reached over a binding that carries one-way
/// sends ([`BindingConfig::one_way`]) is refused, whatever backend the machine is generated for;
/// what answers a send is a later send. An `srcexpr` site reaches every
/// declared binding ([`contribute_srcexpr_partials`]), a one-way binding among
/// them, since the build cannot tell which one its expression names. Asked of
/// the merged list, so the first site of the first one-way binding in target
/// order is the one named.
fn refuse_requests_over_one_way_bindings(
    machine_name: &str,
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
    partials: &[PartialTarget],
) -> Result<(), TopologyError> {
    let mut by_target: Vec<&PartialTarget> = partials.iter().collect();
    by_target.sort_by(|a, b| a.target.cmp(&b.target));
    for pt in by_target {
        let Some(binding) = bindings.get(&pt.target).and_then(BindingConfig::one_way) else {
            continue;
        };
        if let Some(site) = pt.invoke_sites.first() {
            return Err(TopologyError::RequestOverOneWayBinding {
                machine: machine_name.to_string(),
                target: pt.target.clone(),
                binding,
                state: site.state_name.clone(),
                invoke: site.invoke_id.clone(),
            });
        }
    }
    Ok(())
}

/// docs/adr/0117, D4: `fresh_ms` is read on the binding of an open machine
/// (`instances: open`), whose instances a server holds to the freshness step,
/// and a binding of a machine that runs once naming it is refused: no client
/// of it is held to the step (the C++ client signs no value), so the key would
/// parse and then refuse every request. Whether a target is an open machine
/// is the deployment's to say, so it is read here, off the one place that
/// declares it; `deploy::validate_instances` requires the key where it is read.
fn validate_fresh_steps(
    deploy: &DeployConfig,
    machine_name: &str,
    partials: &[PartialTarget],
) -> Result<(), TopologyError> {
    for pt in partials {
        if pt.transport == "https"
            && pt.extra.contains_key("fresh_ms")
            && !deploy.is_open_machine(pt.target.name())
        {
            return Err(TopologyError::InvalidBindingField {
                machine: machine_name.to_string(),
                target: pt.target.clone(),
                transport: pt.transport.clone(),
                field: "fresh_ms".to_string(),
                reason: format!(
                    "is read only on the binding of an open machine (`instances: open`), and \
                     machine '{}' runs once",
                    pt.target.name()
                ),
            });
        }
    }
    Ok(())
}

/// Public pipeline entry: resolve, attach, validate in a single step so
/// external callers cannot observe (let alone construct) a half-built
/// [`ResolvedTarget`]. Replaces the sequence
/// `resolve_targets → attach_event_bindings → validate_someip_event_fields`
/// that previously required correct caller ordering.
///
/// Returns both the resolved targets and any informational notices the
/// resolution stage produced (currently: deadline overrides per
/// SCE_MESH.md §mesh-9.5). Notices are non-fatal and exposed for the CLI to
/// surface to the operator; consumers that only care about the targets
/// can pattern-match `(resolved, _)`.
/// Bundled inputs for every build-time target contributor that feeds
/// [`build_resolved_targets`].
///
/// Each field is consumed by exactly one contributor function. Adding a
/// new contributor (e.g. a runtime `<invoke srcexpr>` target binding,
/// or reply-source routing) extends this struct with a
/// new field rather than growing `build_resolved_targets`' positional
/// argument list — the pattern that was pushing the signature from
/// five parameters toward seven before this struct was introduced.
///
/// All fields are borrows; the caller owns the underlying data for the
/// lifetime of the `build_resolved_targets` call.
pub struct TargetContributions<'a> {
    /// SCXML `<send>` / `<invoke>` action summary. Consumed by
    /// [`contribute_send_partials`].
    pub send_summary: &'a SendActionSummary,
    /// deploy.yaml `machines.<name>.subscriptions:` entries. Consumed by
    /// [`contribute_subscription_partials`] (SCE_MESH.md §mesh-13 / Z5a).
    /// Empty slice is the "no machine-lifetime subscriptions" case; the
    /// contributor short-circuits without consulting bindings.
    pub subscriptions: &'a [super::deploy::SubscriptionConfig],
}

pub fn build_resolved_targets(
    contributions: &TargetContributions<'_>,
    deploy: &DeployConfig,
    machine_name: &str,
    external: &super::external::ExternalResolution,
) -> Result<TargetResolution, TopologyError> {
    // §mesh-4.1: every `#target` is resolved to a physical binding here, at
    // build time, so the generated router carries constant routing and asks
    // nothing at runtime. A target with no binding fails now rather than
    // becoming a lookup that could miss on a device.
    //
    // Single lookup of the machine's deploy.yaml bindings drives every
    // contributor. They all consult the same map so a future divergence
    // (e.g. subscriptions targeting a binding that SCXML also uses)
    // cannot observe a half-indexed machine.
    let bindings = find_machine_bindings(deploy, machine_name)?;

    // Contributor order matters for the deterministic-per-input property:
    // SCXML-outbound runs first so binding-derived fields on each target
    // are seeded from the SCXML path's binding lookup; later contributors
    // that land on the same target merge their slot fields through
    // `merge_partial_into`, which leaves the seed fields untouched. Since
    // every contributor reads the same `bindings` map the seed values
    // are by construction identical — the discipline is about keeping
    // that guarantee observable rather than proving it per-contributor.
    let (mut partials, deadline_overrides) =
        contribute_send_partials(contributions.send_summary, bindings, machine_name)?;

    if !contributions.subscriptions.is_empty() {
        let subscription_partials =
            contribute_subscription_partials(contributions.subscriptions, bindings, machine_name)?;
        for p in subscription_partials {
            merge_partial_into(&mut partials, p);
        }
    }

    // §9.5 srcexpr: the sites that name their target at run time reach
    // every declared binding, so they contribute after the two above
    // and merge into whatever those produced for the same key. A
    // document whose only mesh-rpc invoke is an srcexpr has no partial
    // from them at all, and this is what gives it a router to dispatch
    // through.
    for p in contribute_srcexpr_partials(
        &contributions.send_summary.srcexpr_sites,
        bindings,
        machine_name,
    ) {
        merge_partial_into(&mut partials, p);
    }

    // SCE_MESH.md §mesh-9.5: a `<send targetexpr>` that may name a peer
    // reaches every declared binding, for the reason an srcexpr site does,
    // and merges into the partials above. A document whose only peer send
    // is a `targetexpr` has no partial from them at all, and this is what
    // gives it a router.
    for p in contribute_targetexpr_partials(&contributions.send_summary.targetexpr_events, bindings)
    {
        merge_partial_into(&mut partials, p);
    }

    // The bindings over a link a host core reads are read whether or not the
    // document sends over them, so they contribute after the senders and merge
    // into what they produced for the same key.
    for p in contribute_read_partials(bindings) {
        merge_partial_into(&mut partials, p);
    }

    validate_binding_extras(machine_name, &partials)?;
    validate_fresh_steps(deploy, machine_name, &partials)?;
    refuse_requests_over_one_way_bindings(machine_name, bindings, &partials)?;
    let mut resolved = finalize_targets(partials, machine_name, external)?;
    // docs/adr/0085, sections 3.2 and 3.3: a causal SOME/IP pool binding
    // sends its vector and its repairs to every view member it reaches, so
    // each member's instance is read off the deploy here. Deploy validation
    // has refused a member it cannot place; one that fails here would be a
    // deploy that skipped it.
    for target in &mut resolved {
        if let Some(PoolPlan::TypedInstance { causal_members, .. }) = target.pool_plan.as_mut() {
            if let Some(binding) = bindings.get(&target.target) {
                *causal_members = crate::mesh::deploy::causal_pool_members(
                    deploy,
                    target.target.as_str(),
                    binding,
                )
                .map_err(|reason| TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: target.target.clone(),
                    transport: "someip".to_string(),
                    field: format!("server instance of a causal pool member ({reason})"),
                })?;
            }
        }
    }
    // docs/adr/0113, D3: a request to an instance is answered by that
    // instance, which no list of machine names could say. Whether a target is
    // an open machine is the deployment's to say, not the binding's, so it is
    // read here, off the one place that declares it.
    for target in &mut resolved {
        if deploy.is_open_machine(target.target.name()) {
            target.responders = Responders::Instance;
        }
    }
    validate_someip_event_fields(&resolved, machine_name)?;
    validate_pool_param_names(&resolved, machine_name)?;
    Ok(TargetResolution {
        targets: resolved,
        deadline_overrides,
    })
}

/// Merge a contributor-produced [`PartialTarget`] into the accumulating
/// list, folding its per-source slot fields (`events`, `event_patterns`,
/// `invoke_sites`, `subscription_events`) into any existing entry for
/// the same target. Binding-derived fields (`transport`, `extra`,
/// `ordering`, `instance_from`, `instances`) stay at the first
/// contributor's values — every contributor reads the same `bindings`
/// map, so the values are identical by construction.
///
/// `events` / `subscription_events` dedupe on merge so identical
/// entries from separate contributors (e.g. a subscription entered
/// twice in deploy.yaml) do not compound. `event_patterns` dedupe by
/// event: the router emits one per-event classification, so a written
/// send and a `targetexpr` spread over the same binding must not emit two.
/// Entries that disagree resolve to [`EventPatternInfo::by_name`], the
/// classification the document's own event name states, whichever
/// contributor carried it — never to whichever merged first.
/// `invoke_sites` accumulate unconditionally — contributors are
/// responsible for emitting no duplicates within their own output.
///
/// If no existing entry matches, `new` is appended as-is.
/// SCE_MESH.md §mesh-14.6 — derive a binding's responder set.
///
/// `reply_from:` entries are `#<machine>` targets (deploy validation
/// enforces the shape); the correlation gate compares against
/// `MeshEnvelope::source`, which is a bare machine name, so the `#` is
/// stripped here rather than at every comparison site.
///
/// Absent `reply_from:` yields the binding's own target — the
/// same-target default. The result is never empty: deploy validation
/// rejects an empty list, and the default arm always produces one
/// element.
fn responder_set(target: &TargetId, binding: &crate::mesh::deploy::BindingConfig) -> Vec<String> {
    // §mesh-14.6: absent `reply_from:` yields the binding's own target —
    // the same-target default — and the `#` is stripped because the
    // correlation gate compares against `MeshEnvelope::source`.
    match &binding.reply_from {
        Some(list) => list
            .iter()
            .map(|raw| raw.trim_start_matches('#').to_string())
            .collect(),
        None => vec![target.name().to_string()],
    }
}

/// A binding's causal group (docs/adr/0085, section 3.2): its `group:` when
/// it declares `delivery: causal`, and `None` otherwise. Deploy validation
/// refuses one key without the other.
fn causal_group(
    binding: &crate::mesh::deploy::BindingConfig,
) -> Option<crate::mesh::deploy::CausalGroupConfig> {
    match binding.delivery {
        Some(crate::mesh::deploy::DeliveryMode::Causal) => binding.group.clone(),
        None => None,
    }
}

fn merge_partial_into(partials: &mut Vec<PartialTarget>, new: PartialTarget) {
    let Some(existing) = partials.iter_mut().find(|pt| pt.target == new.target) else {
        partials.push(new);
        return;
    };
    for ev in new.events {
        if !existing.events.contains(&ev) {
            existing.events.push(ev);
        }
    }
    for info in new.event_patterns {
        match existing
            .event_patterns
            .iter_mut()
            .find(|e| e.event == info.event)
        {
            None => existing.event_patterns.push(info),
            // Two contributors classified one event differently — possible
            // only where an `srcexpr` site's forced request meets a written
            // send of the same name. The name's own classification wins,
            // whichever contributor carried it, so the router does not
            // depend on the order the partials were merged in.
            Some(held) if *held != info && info == EventPatternInfo::by_name(&info.event) => {
                *held = info;
            }
            Some(_) => {}
        }
    }
    existing.invoke_sites.extend(new.invoke_sites);
    for se in new.subscription_events {
        if !existing.subscription_events.contains(&se) {
            existing.subscription_events.push(se);
        }
    }
}

/// Machine-lifetime inbound contributor (SCE_MESH.md §mesh-13 / Z5a).
///
/// Folds deploy.yaml `machines.<name>.subscriptions:` entries into a
/// list of [`PartialTarget`]s so the subscribe dispatched at `init()`
/// has a matching `route_send` arm. Each subscription's `source:` must
/// match an entry in the machine's `bindings:` map; the binding supplies
/// the transport identity (Zenoh key expression, SOME/IP service IDs, …)
/// the produced target carries into codegen.
///
/// Semantic separation from the SCXML-outbound contributor
/// ([`contribute_send_partials`]):
/// - `PartialTarget.events` / `event_patterns` stay scoped to the
///   machine's **outbound send** vocabulary — an SCXML `<send
///   target="#x" event="E"/>` pushes `E` into `events` and an
///   `EventPatternInfo { event: "E", … }` into `event_patterns`.
/// - Machine-lifetime subscriptions are inbound interest, not outbound
///   sends, so they ride a dedicated `subscription_events` list. This
///   keeps `resolvePattern()`'s outbound classification (`event →
///   pattern`) honest — it never sees a notification event name
///   classified as Subscribe. `has_pubsub` is computed from both
///   lists in codegen.
/// - Transport capability is checked per entry: a binding whose
///   transport lacks `TransportDescriptor::supports_machine_lifetime_subscribe`
///   rejects with `MachineLifetimeSubscriptionUnsupported` rather than
///   silently dispatching to a `route_send` arm whose transport handler
///   has no `case EventSubscribe`.
///
/// Per-event addressing metadata is *not* resolved here — it belongs to
/// [`resolve_someip_ids`], which projects the binding's eventgroup
/// declaration onto every entry of `subscription_events` after the
/// SCXML-outbound fan-out. Splitting it that way keeps this contributor
/// transport-agnostic and keeps one resolver for both subscribe paths.
///
/// The returned vector is already deduplicated within this contributor's
/// output (two subscription entries naming the same source + event
/// collapse into one partial). Cross-contributor merge — with the
/// SCXML-outbound partials — happens through
/// [`merge_partial_into`] in `build_resolved_targets`.
///
/// Errors:
/// - `SubscriptionSourceUnbound` when the source has no binding at
///   all — the available bindings ride the diagnostic as
///   `Fix::ReplaceOneOf`.
/// - `MachineLifetimeSubscriptionUnsupported` when the binding's
///   transport does not support pub/sub — fail-closed on a transport
///   whose runtime would silently drop the subscribe envelope.
pub(crate) fn contribute_subscription_partials(
    subscriptions: &[super::deploy::SubscriptionConfig],
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
    machine_name: &str,
) -> Result<Vec<PartialTarget>, TopologyError> {
    let mut partials: Vec<PartialTarget> = Vec::new();
    for sub in subscriptions {
        let Some(source_target) = TargetId::new(sub.source.clone()) else {
            // Empty source — rejected at deploy parse time, but guard
            // against a future parser bypass. Treat as unbound with
            // empty key for diagnostic symmetry.
            return Err(TopologyError::SubscriptionSourceUnbound {
                machine: machine_name.to_string(),
                source_target: sub.source.clone(),
                available: sorted_target_keys(bindings),
            });
        };

        let binding = bindings.get(&source_target).ok_or_else(|| {
            TopologyError::SubscriptionSourceUnbound {
                machine: machine_name.to_string(),
                source_target: sub.source.clone(),
                available: sorted_target_keys(bindings),
            }
        })?;

        // Machine-lifetime synthesis gate: the transport's send path
        // must carry a subscribe arm reachable from a deploy.yaml
        // declaration. The `supports_machine_lifetime_subscribe` flag is
        // the registry SSoT. Fail-closed so a subscription source on a
        // transport without that arm does not silently fall through to
        // the "unknown event" return.
        let transport_supports_machine_lifetime = super::transport::lookup(&binding.transport)
            .is_some_and(|d| d.supports_machine_lifetime_subscribe);
        if !transport_supports_machine_lifetime {
            return Err(TopologyError::MachineLifetimeSubscriptionUnsupported {
                machine: machine_name.to_string(),
                source_target: source_target.clone(),
                event: sub.event.clone(),
                transport: binding.transport.clone(),
                realised_transports: super::transport::machine_lifetime_subscribe_alternatives(),
            });
        }

        // Intra-contributor dedup shares the cross-contributor merge
        // helper: a subscription that names a source another entry
        // already covered accumulates its `subscription_events`, which
        // is the same operation `build_resolved_targets` runs when
        // this vector later merges into the SCXML-outbound partials.
        merge_partial_into(
            &mut partials,
            PartialTarget {
                target: source_target.clone(),
                events: Vec::new(),
                transport: binding.transport.clone(),
                extra: binding.extra.clone(),
                event_patterns: Vec::new(),
                invoke_sites: Vec::new(),
                ordering: binding.ordering,
                receipt: binding.receipt(),
                causal: causal_group(binding),
                responders: responder_set(&source_target, binding),
                deadline_ms: binding.deadline_ms,
                retry: binding.retry,
                auth: binding.auth.clone(),
                instance_from: binding.instance_from.clone(),
                instances: binding.instances.clone(),
                members: binding.members.clone(),
                subscription_events: vec![sub.event.clone()],
            },
        );
    }
    Ok(partials)
}

/// Spread every `srcexpr` mesh-rpc site over the machine's declared
/// bindings, so the router can dispatch whichever one the expression
/// names at run time.
///
/// SCE_MESH.md §9.5 defines the srcexpr target as "a static deploy.yaml
/// binding whose key the expression resolves to", and says the
/// construct "only allows the author to pick among already-declared
/// bindings" — so the candidate set is exactly `bindings`, and a name
/// outside it is the pre-envelope miss the same section spells as
/// `error.execution` / `INVOKE_SRC_NOT_FOUND`.
///
/// ⚠ No deadline-override notice is raised here, unlike
/// [`contribute_send_partials`]. A notice names the (state, target,
/// invoke) triple whose per-invoke deadline overrode a binding's, and
/// an srcexpr site has no one target — reporting it against every
/// binding would name triples the author never wrote. The fallback
/// itself still applies, per binding, which is what the runtime needs.
pub(crate) fn contribute_srcexpr_partials(
    sites: &[MeshRpcInvokeSite],
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
    _machine_name: &str,
) -> Vec<PartialTarget> {
    if sites.is_empty() {
        return Vec::new();
    }
    let mut partials: Vec<PartialTarget> = Vec::new();
    // Sorted so the emitted router is a function of the deployment and
    // not of HashMap iteration order — the same reason
    // `sorted_target_keys` exists.
    for target in sorted_target_keys(bindings) {
        let binding = &bindings[&target];
        let invoke_sites: Vec<MeshRpcInvokeSite> = sites
            .iter()
            .cloned()
            .map(|mut site| {
                if site.deadline_ms.is_none() {
                    site.deadline_ms = binding.deadline_ms;
                }
                site
            })
            .collect();
        let mut event_patterns: Vec<EventPatternInfo> = Vec::new();
        for site in &invoke_sites {
            if site.mesh_event.is_empty()
                || event_patterns.iter().any(|e| e.event == site.mesh_event)
            {
                continue;
            }
            let pattern = super::pattern::CommunicationPattern::ServiceRequest;
            event_patterns.push(EventPatternInfo {
                event: site.mesh_event.clone(),
                pattern_kind_value: pattern.wire_value(),
                reply_event: pattern.infer_reply_event(&site.mesh_event),
            });
        }
        merge_partial_into(
            &mut partials,
            PartialTarget {
                target: target.clone(),
                events: Vec::new(),
                transport: binding.transport.clone(),
                extra: binding.extra.clone(),
                event_patterns,
                invoke_sites,
                ordering: binding.ordering,
                receipt: binding.receipt(),
                causal: causal_group(binding),
                responders: responder_set(&target, binding),
                deadline_ms: binding.deadline_ms,
                retry: binding.retry,
                auth: binding.auth.clone(),
                instance_from: binding.instance_from.clone(),
                instances: binding.instances.clone(),
                members: binding.members.clone(),
                subscription_events: Vec::new(),
            },
        );
    }
    partials
}

/// Spread every `<send targetexpr>` that may name a Mesh peer over the
/// machine's declared bindings, so the router carries a route to whichever
/// one the expression names at run time, and knows the pattern of the event
/// it sends there.
///
/// SCE_MESH.md §mesh-9.5: a target named at run time is a choice among the
/// already-declared bindings, as for `srcexpr`, so the candidate set is
/// exactly `bindings`; a value outside it names no peer, and the router's
/// unknown-target answer is what the send then meets. Without this, a
/// `targetexpr` reached no route unless a written `target` elsewhere in the
/// document named the same peer, and its event, never written against that
/// peer, went out as FireForget — a reply the requester could not retire.
///
/// An `eventexpr` send (`None` among `events`) still gives every binding its
/// route; only its pattern stays unknown, which [`DynamicTargetReach`]
/// reports. Event coverage is not asked of these sends: it judges a written
/// `(target, event)` pair, and a `targetexpr` writes neither.
pub(crate) fn contribute_targetexpr_partials(
    events: &[Option<String>],
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
) -> Vec<PartialTarget> {
    if events.is_empty() {
        return Vec::new();
    }
    let written: Vec<&String> = events.iter().flatten().collect();
    let mut partials: Vec<PartialTarget> = Vec::new();
    // Sorted for the reason `contribute_srcexpr_partials` sorts.
    for target in sorted_target_keys(bindings) {
        let binding = &bindings[&target];
        // The classification a written send of the same event gets.
        let event_patterns: Vec<EventPatternInfo> = written
            .iter()
            .map(|event| EventPatternInfo::by_name(event))
            .collect();
        merge_partial_into(
            &mut partials,
            PartialTarget {
                target: target.clone(),
                events: written.iter().map(|e| (*e).clone()).collect(),
                transport: binding.transport.clone(),
                extra: binding.extra.clone(),
                event_patterns,
                invoke_sites: Vec::new(),
                ordering: binding.ordering,
                receipt: binding.receipt(),
                causal: causal_group(binding),
                responders: responder_set(&target, binding),
                deadline_ms: binding.deadline_ms,
                retry: binding.retry,
                auth: binding.auth.clone(),
                instance_from: binding.instance_from.clone(),
                instances: binding.instances.clone(),
                members: binding.members.clone(),
                subscription_events: Vec::new(),
            },
        );
    }
    partials
}

/// Every binding of the machine over a link a host core reads, whether or not
/// the document sends over it: a router takes in what comes from the peers of
/// its table and from nobody else, and the link carries what the peer sends as
/// well as what the machine does. So a machine that only takes a client's events
/// in, or whose host answers its requests (`readable:`, docs/adr/0194, D7), has
/// that client in its table, and a client that is only told things has its
/// server. A store binding is the queue the peer's binding back appends to
/// (docs/adr/0182, D3; `deploy::validate_store_bindings` holds that both ends
/// declare it), and an HTTP API's client asks first (docs/adr/0238, step 8). The
/// links of the generated C++ router alone are not here: an inbound end of
/// those is declared by the binding of the machine that sends, or by `server:`.
/// A binding the document does send over merges into the partial its sends made,
/// which carries the same binding fields.
fn contribute_read_partials(
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
) -> Vec<PartialTarget> {
    sorted_target_keys(bindings)
        .into_iter()
        .filter(|target| {
            !super::transport::host_core_languages(&bindings[target].transport).is_empty()
        })
        .map(|target| {
            let binding = &bindings[&target];
            PartialTarget {
                target: target.clone(),
                events: Vec::new(),
                transport: binding.transport.clone(),
                extra: binding.extra.clone(),
                event_patterns: Vec::new(),
                invoke_sites: Vec::new(),
                ordering: binding.ordering,
                receipt: binding.receipt(),
                causal: causal_group(binding),
                responders: responder_set(&target, binding),
                deadline_ms: binding.deadline_ms,
                retry: binding.retry,
                auth: binding.auth.clone(),
                instance_from: binding.instance_from.clone(),
                instances: binding.instances.clone(),
                members: binding.members.clone(),
                subscription_events: Vec::new(),
            }
        })
        .collect()
}

/// Deterministic ordering for the `available` field of the unbound
/// subscription diagnostic. HashMap iteration order is
/// unspecified; sorted output gives stable diagnostics and stable
/// byte-goldens.
fn sorted_target_keys(
    bindings: &std::collections::HashMap<TargetId, BindingConfig>,
) -> Vec<TargetId> {
    let mut keys: Vec<TargetId> = bindings.keys().cloned().collect();
    keys.sort();
    keys
}

/// SCE_MESH.md §mesh-14.4 — cross-reference pool placeholder / instance_from
/// names against every `<invoke type="sce:mesh-rpc">` site targeting a
/// pooled binding. A pool binding that no using invoke supplies
/// substitution values for is a silently-broken deployment (every
/// dispatch would miss at runtime with `RpcStatus::Unavailable`).
/// Detecting at build time pinpoints the (state, invoke_id, missing
/// names) triple so the author can fix one invoke site instead of
/// diagnosing runtime misfires.
///
/// Scope: only `<invoke type="sce:mesh-rpc">` sites are cross-referenced
/// here. `<send>` does not carry `<param>` metadata through
/// [`SendActionSummary`], and the pool dispatch path in `invokeMeshRpc`
/// is the only emission site that consumes pool plans, so there is no
/// other call-site kind to verify. If `<send>` later grows a param-
/// propagating path, extend [`SendActionSummary`] and add a parallel
/// cross-reference branch here.
fn validate_pool_param_names(
    resolved: &[ResolvedTarget],
    machine_name: &str,
) -> Result<(), TopologyError> {
    for rt in resolved {
        let Some(plan) = &rt.pool_plan else {
            continue;
        };
        let required: Vec<&str> = plan.required_param_names();
        for site in &rt.invoke_sites {
            let supplied: std::collections::BTreeSet<&str> =
                site.params.iter().map(|p| p.name.as_str()).collect();
            let missing: Vec<String> = required
                .iter()
                .filter(|name| !supplied.contains(*name))
                .map(|s| s.to_string())
                .collect();
            if !missing.is_empty() {
                return Err(TopologyError::PoolParamNameMissing {
                    machine: machine_name.to_string(),
                    target: rt.target.clone(),
                    state: site.state_name.clone(),
                    invoke_id: site.invoke_id.clone(),
                    missing,
                });
            }
        }
    }
    Ok(())
}

/// Validate SOME/IP per-event field presence.
///
/// Runs after `finalize_targets`, so it can read the populated
/// `TransportState::Someip { event_bindings, .. }` variant directly.
/// Each SCXML event must have the IDs its communication pattern
/// requires, otherwise the template would silently emit `return false`
/// for that event at runtime.
pub(crate) fn validate_someip_event_fields(
    resolved: &[ResolvedTarget],
    machine_name: &str,
) -> Result<(), TopologyError> {
    for rt in resolved {
        if let TransportState::Someip { event_bindings, .. } = &rt.state {
            validate_someip_pattern_fields(machine_name, rt, event_bindings)?;
        }
    }
    Ok(())
}

/// Validate a wss binding's optional fields (SCE_MESH.md §mesh-18).
///
///   - `url`, on the dialing side only: `wss://<host>[:<port>][<base>]`, or
///     `ws://` to a loopback host — §mesh-18.1 keeps TLS-less connections to
///     loopback tests. No query or fragment: the core appends
///     `/sce-mesh/1/<client>` to it, and either would land after that path.
///     The dialing machine's name must then be one path segment of
///     unreserved characters (RFC 3986 §2.3), since it IS the last one.
///   - `keepalive_ms`: a positive integer that fits a u32 (§mesh-18.3).
fn validate_wss_extras_partial(
    machine_name: &str,
    pt: &PartialTarget,
) -> Result<(), TopologyError> {
    let invalid = |field: &str, reason: String| TopologyError::InvalidBindingField {
        machine: machine_name.to_string(),
        target: pt.target.clone(),
        transport: pt.transport.clone(),
        field: field.to_string(),
        reason,
    };

    if let Some(v) = pt.extra.get("url") {
        check_dial_url(machine_name, v, &WSS_DIAL_URL).map_err(|reason| invalid("url", reason))?;
    }

    if let Some(v) = pt.extra.get("keepalive_ms") {
        check_positive_u32(v).map_err(|reason| invalid("keepalive_ms", reason))?;
    }
    Ok(())
}

/// What a dialing binding's `url` may be, for a binding whose core appends
/// `/sce-mesh/1/<client>` to it: the WebSocket binding (section 18.1) and the
/// `https` binding (ADR 0107, D2) share the rule and differ in their schemes
/// and the section a refusal names.
struct DialUrlRule {
    /// The scheme with TLS (`wss://`).
    secure: &'static str,
    /// The scheme without TLS, accepted only for a loopback host (`ws://`).
    plain: &'static str,
    /// Where the rule is stated, for the refusal's text.
    section: &'static str,
}

const WSS_DIAL_URL: DialUrlRule = DialUrlRule {
    secure: "wss://",
    plain: "ws://",
    section: "§mesh-18.1",
};

const HTTPS_DIAL_URL: DialUrlRule = DialUrlRule {
    secure: "https://",
    plain: "http://",
    section: "ADR 0107, D2",
};

/// Check a dialing `url`, answering why it is refused:
///
///   - it starts with the rule's TLS scheme, or with its plain scheme for a
///     loopback host only;
///   - it carries no query or fragment, which would land after the path the
///     core appends;
///   - the dialing machine's name is one path segment of unreserved characters
///     (RFC 3986 section 2.3), since it IS the path's last segment.
fn check_dial_url(
    machine_name: &str,
    value: &serde_yaml_ng::Value,
    rule: &DialUrlRule,
) -> Result<(), String> {
    let url = value
        .as_str()
        .ok_or_else(|| format!("must be a string (got {})", render_yaml_value(value)))?;
    let (tls, rest) = if let Some(rest) = url.strip_prefix(rule.secure) {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix(rule.plain) {
        (false, rest)
    } else {
        return Err(format!("must start with `{}` (got '{url}')", rule.secure));
    };
    if rest.contains(['?', '#']) {
        return Err(format!(
            "must carry no query or fragment: the core appends \
             `/sce-mesh/1/<client>` after it (got '{url}')"
        ));
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.rsplit_once(':').map_or(authority, |(h, _)| h),
    };
    if host.is_empty() {
        return Err(format!("names no host (got '{url}')"));
    }
    if !tls && !matches!(host, "localhost" | "127.0.0.1" | "::1") {
        return Err(format!(
            "`{}` without TLS is for a loopback test only ({}); \
             use `{}` for host '{host}'",
            rule.plain, rule.section, rule.secure
        ));
    }
    let segment_safe = machine_name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'));
    if !segment_safe {
        return Err(format!(
            "machine '{machine_name}' dials as `/sce-mesh/1/{machine_name}`, \
             and a name outside A-Z a-z 0-9 - . _ ~ is not one path segment \
             ({})",
            rule.section
        ));
    }
    Ok(())
}

/// Check a positive integer that fits a u32.
pub(super) fn check_positive_u32(value: &serde_yaml_ng::Value) -> Result<(), String> {
    let n = value.as_u64().ok_or_else(|| {
        format!(
            "must be a positive integer (got {})",
            render_yaml_value(value)
        )
    })?;
    if n == 0 || n > u64::from(u32::MAX) {
        return Err(format!("must be between 1 and {} (got {n})", u32::MAX));
    }
    Ok(())
}

/// The keys only the dialing side of an `https` binding reads.
const HTTPS_DIAL_KEYS: [&str; 3] = ["url", "hold_ms", "verify"];
/// The keys only the accepting side of an `https` binding reads.
const HTTPS_ACCEPT_KEYS: [&str; 14] = [
    "listen",
    "max_hold_ms",
    "max_body_bytes",
    "absence_ms",
    "mailbox",
    "max_clients",
    "max_response_bytes",
    "rate",
    "trusted_proxies",
    "sign",
    "max_skew_ms",
    "fresh_ms",
    "retain_ms",
    "blobs",
];

/// Validate an `https` binding's fields (ADR 0107, D2).
///
///   - exactly one of `url` (the side that dials) and `listen` (the side that
///     accepts), and no key of the other side beside it;
///   - `url`: `https://<host>[:<port>][<base>]`, or `http://` to a loopback
///     host, under the rule the WebSocket binding's `url` follows;
///   - `listen`: `host:port`, the port a number from 1 to 65535;
///   - `authenticator`: present, and one of `bearer`, `install`, `mtls`,
///     `key`; a binding without one is refused by name
///     ([`TopologyError::BindingWithoutAuthenticator`]);
///   - the numbers: positive integers that fit a u32 (`max_body_bytes`, a
///     u64);
///   - `sign` and `verify` (docs/adr/0109, D9): a key id and a trust set's
///     name, each 1 to 64 bytes; `max_skew_ms` only beside the `key`
///     authenticator, which is the one that reads it;
///   - `fresh_ms` (docs/adr/0117, D4): a positive integer that fits a u32,
///     only beside the `key` authenticator, whose signature covers the value;
///     whether the binding is of an open machine is the deployment's to say
///     ([`validate_fresh_steps`]).
///
/// The closed key set itself is the registry's (`optional_binding_fields`),
/// held at parse time; this checks the values and which side a key belongs to.
fn validate_https_extras_partial(
    machine_name: &str,
    pt: &PartialTarget,
) -> Result<(), TopologyError> {
    let invalid = |field: &str, reason: String| TopologyError::InvalidBindingField {
        machine: machine_name.to_string(),
        target: pt.target.clone(),
        transport: pt.transport.clone(),
        field: field.to_string(),
        reason,
    };

    // §mesh-22: which side dials is read from which of `url` and `listen`
    // the binding has, and a binding with both or neither is refused here.
    let dials = pt.extra.contains_key("url");
    let accepts = pt.extra.contains_key("listen");
    match (dials, accepts) {
        (true, true) => {
            return Err(invalid(
                "listen",
                "a binding names `url` on the side that dials or `listen` on the side \
                 that accepts, never both"
                    .to_string(),
            ))
        }
        (false, false) => {
            return Err(invalid(
                "url",
                "a binding names `url` on the side that dials or `listen` on the side \
                 that accepts, and this one names neither"
                    .to_string(),
            ))
        }
        _ => {}
    }
    let (own, other, side) = if dials {
        (
            &HTTPS_DIAL_KEYS[..],
            &HTTPS_ACCEPT_KEYS[..],
            "dials (`url`)",
        )
    } else {
        (
            &HTTPS_ACCEPT_KEYS[..],
            &HTTPS_DIAL_KEYS[..],
            "accepts (`listen`)",
        )
    };
    // Sorted so the refusal names the same key on every run.
    let mut foreign: Vec<&str> = other
        .iter()
        .copied()
        .filter(|key| pt.extra.contains_key(*key))
        .collect();
    foreign.sort_unstable();
    if let Some(&key) = foreign.first() {
        return Err(invalid(
            key,
            format!(
                "is read only by the other side of the binding, and this side {side}; \
                 its keys are {}",
                own.iter()
                    .map(|k| format!("`{k}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }

    // §mesh-22.5: a mailbox is read only by the name that owns it, so a
    // binding without an authenticator is refused at deploy validation.
    match pt.extra.get("authenticator") {
        None => {
            return Err(TopologyError::BindingWithoutAuthenticator {
                machine: machine_name.to_string(),
                target: pt.target.clone(),
                transport: pt.transport.clone(),
            })
        }
        Some(v) => {
            let known = || {
                HttpsAuthenticator::ALL
                    .iter()
                    .map(|a| format!("`{}`", a.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let named = v.as_str().ok_or_else(|| {
                invalid(
                    "authenticator",
                    format!("must be one of {} (got {})", known(), render_yaml_value(v)),
                )
            })?;
            if HttpsAuthenticator::parse(named).is_none() {
                return Err(invalid(
                    "authenticator",
                    format!("must be one of {} (got '{named}')", known()),
                ));
            }
        }
    }

    if let Some(v) = pt.extra.get("url") {
        check_dial_url(machine_name, v, &HTTPS_DIAL_URL)
            .map_err(|reason| invalid("url", reason))?;
    }
    if let Some(v) = pt.extra.get("listen") {
        check_listen_endpoint(v).map_err(|reason| invalid("listen", reason))?;
    }
    for key in [
        "hold_ms",
        "max_hold_ms",
        "absence_ms",
        "mailbox",
        "max_clients",
    ] {
        if let Some(v) = pt.extra.get(key) {
            check_positive_u32(v).map_err(|reason| invalid(key, reason))?;
        }
    }
    for key in ["max_body_bytes", "max_response_bytes"] {
        if let Some(v) = pt.extra.get(key) {
            match v.as_u64() {
                Some(n) if n > 0 => {}
                _ => {
                    return Err(invalid(
                        key,
                        format!("must be a positive integer (got {})", render_yaml_value(v)),
                    ))
                }
            }
        }
    }
    if let Some(v) = pt.extra.get("rate") {
        https_rates(v).map_err(|reason| invalid("rate", reason))?;
    }
    if let Some(v) = pt.extra.get("trusted_proxies") {
        trusted_proxies(v).map_err(|reason| invalid("trusted_proxies", reason))?;
    }
    // §mesh-22.9: `sign` names a key of the server's host and `verify` a
    // trust set of the client's, each by the id the host holds it under
    // (docs/adr/0109, D9).
    for key in ["sign", "verify"] {
        if let Some(v) = pt.extra.get(key) {
            check_key_name(v).map_err(|reason| invalid(key, reason))?;
        }
    }
    // §mesh-22.9: a bound that nothing reads is a setting that silently does
    // nothing, and only the `key` authenticator signs requests: the skew of
    // their `created`, and the freshness step whose value they sign
    // (docs/adr/0117, D4).
    for key in ["max_skew_ms", "fresh_ms"] {
        if let Some(v) = pt.extra.get(key) {
            check_positive_u32(v).map_err(|reason| invalid(key, reason))?;
            if pt.extra.get("authenticator").and_then(|a| a.as_str()) != Some("key") {
                return Err(invalid(
                    key,
                    "is read only by the `key` authenticator, which signs requests; \
                     this binding names another"
                        .to_string(),
                ));
            }
        }
    }
    // docs/adr/0109, D10 and Open question 6: an outbox entry is kept at
    // least as long as its client may be absent and still ready, and the key
    // is read only by a durable binding, which keeps an outbox.
    if let Some(v) = pt.extra.get("retain_ms") {
        let retain = v.as_u64().filter(|n| *n > 0).ok_or_else(|| {
            invalid(
                "retain_ms",
                format!("must be a positive integer (got {})", render_yaml_value(v)),
            )
        })?;
        if pt.receipt != crate::mesh::deploy::ReceiptMode::Durable {
            return Err(invalid(
                "retain_ms",
                "is read only under `receipt: durable`, which keeps the client's outbox; \
                 this binding's receipt is the transport's"
                    .to_string(),
            ));
        }
        let absence = pt
            .extra
            .get("absence_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(u64::from(HTTPS_DEFAULT_ABSENCE_MS));
        if retain < absence {
            return Err(invalid(
                "retain_ms",
                format!(
                    "is {retain}, shorter than the {absence} ms `absence_ms` a client may be \
                     away and still be ready; an outbox entry is kept at least that long"
                ),
            ));
        }
    }
    if let Some(v) = pt.extra.get("blobs") {
        client_blobs(v).map_err(|reason| invalid("blobs", reason))?;
    }
    Ok(())
}

/// What a client of an accepting `https` binding holds of the blobs of the machine's store, and
/// how it carries them (docs/adr/0153, D4, D6 and D7): the binding's `blobs:`. No key of it has a
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ClientBlobs {
    /// How long a client's grant of a blob stands from when it was given, or last named in an
    /// exchange.
    pub grant_ms: u64,
    /// How long an upload or a download may take from its first byte to its last.
    pub blob_timeout_ms: u32,
    /// The uploads and downloads the server carries at once at most.
    pub blob_streams: u32,
    /// What a client may upload; written exactly where the machine takes a reference from one
    /// ([`judge_client_blobs`]).
    pub uploads: Option<ClientUploads>,
}

/// What a client of an accepting `https` binding may upload (docs/adr/0153, D7): the `uploads:`
/// of the binding's `blobs:`. The bound of one upload is no key of it: the build reads it from
/// the events the machine takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ClientUploads {
    /// The blobs a client's grants name and its uploads in progress bring, at most.
    pub client_blobs: u32,
    /// The bytes of them, at most.
    pub client_blob_bytes: u64,
    /// The limiter of the uploads of one client; `None` for `none`.
    pub new_blobs: Option<HttpsRate>,
}

/// The map `value`, whose keys are `keys`, each beside what it says: every one of them but
/// `optional` is there and no other is. `Err` with what it lacks or names.
fn closed_map<'v>(
    value: &'v serde_yaml_ng::Value,
    keys: &[(&str, &str)],
    optional: &str,
) -> Result<&'v serde_yaml_ng::Mapping, String> {
    let named = || {
        keys.iter()
            .map(|(key, _)| format!("`{key}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let map = value.as_mapping().ok_or_else(|| {
        format!(
            "must be a map of {} (got {})",
            named(),
            render_yaml_value(value)
        )
    })?;
    if let Some(unknown) = map
        .keys()
        .find(|key| !keys.iter().any(|(known, _)| key.as_str() == Some(known)))
    {
        return Err(format!(
            "names `{}`; its keys are {}",
            render_yaml_value(unknown),
            named()
        ));
    }
    match keys
        .iter()
        .find(|(key, _)| *key != optional && map.get(key).is_none())
    {
        Some((key, says)) => Err(format!("names no `{key}`, {says}, which has no default")),
        None => Ok(map),
    }
}

/// The positive integer under `key` of `map`, which [`closed_map`] found there.
fn positive(map: &serde_yaml_ng::Mapping, key: &str) -> Result<u64, String> {
    let entry = &map[key];
    entry.as_u64().filter(|n| *n > 0).ok_or_else(|| {
        format!(
            "`{key}` must be a positive integer (got {})",
            render_yaml_value(entry)
        )
    })
}

/// [`positive`], of a number that fits 32 bits.
fn positive_u32(map: &serde_yaml_ng::Mapping, key: &str) -> Result<u32, String> {
    let entry = &map[key];
    check_positive_u32(entry).map_err(|reason| format!("`{key}` {reason}"))?;
    u32::try_from(positive(map, key)?).map_err(|e| format!("`{key}` {e}"))
}

/// `blobs:` as an `https` binding writes it.
fn client_blobs(value: &serde_yaml_ng::Value) -> Result<ClientBlobs, String> {
    let map = closed_map(
        value,
        &[
            (
                "grant_ms",
                "how long a client's grant of a blob stands unless the client names it again",
            ),
            (
                "blob_timeout_ms",
                "how long an upload or a download may take",
            ),
            (
                "blob_streams",
                "how many uploads and downloads are carried at once",
            ),
            ("uploads", "what a client may upload"),
        ],
        "uploads",
    )?;
    Ok(ClientBlobs {
        grant_ms: positive(map, "grant_ms")?,
        blob_timeout_ms: positive_u32(map, "blob_timeout_ms")?,
        blob_streams: positive_u32(map, "blob_streams")?,
        uploads: map.get("uploads").map(client_uploads).transpose()?,
    })
}

/// `uploads:` of `blobs:`.
fn client_uploads(value: &serde_yaml_ng::Value) -> Result<ClientUploads, String> {
    let of_uploads = |reason: String| format!("`uploads` {reason}");
    let map = closed_map(
        value,
        &[
            ("client_blobs", "how many blobs a client may hold"),
            (
                "client_blob_bytes",
                "how many bytes the blobs of a client may hold",
            ),
            ("new_blobs", "how often a client may upload"),
        ],
        "",
    )
    .map_err(of_uploads)?;
    Ok(ClientUploads {
        client_blobs: positive_u32(map, "client_blobs").map_err(of_uploads)?,
        client_blob_bytes: positive(map, "client_blob_bytes").map_err(of_uploads)?,
        new_blobs: https_rate("new_blobs", &map["new_blobs"]).map_err(of_uploads)?,
    })
}

/// Validate a store binding's one key (docs/adr/0182, D6): `window`, the most
/// envelopes its queue holds not yet taken in, a positive integer that fits a
/// u32. The closed key set is the registry's, held at parse time; what the
/// deployment alone shows (both ends keyed pools of one device, each binding
/// the other over the store) is `deploy::validate_store_bindings`'s.
fn validate_store_extras_partial(
    machine_name: &str,
    pt: &PartialTarget,
) -> Result<(), TopologyError> {
    if let Some(v) = pt.extra.get("window") {
        check_positive_u32(v).map_err(|reason| TopologyError::InvalidBindingField {
            machine: machine_name.to_string(),
            target: pt.target.clone(),
            transport: pt.transport.clone(),
            field: "window".to_string(),
            reason,
        })?;
    }
    Ok(())
}

/// Check the id of a key or the name of a trust set: a text of 1 to
/// [`HTTPS_KEY_NAME_MAX_BYTES`] bytes.
fn check_key_name(value: &serde_yaml_ng::Value) -> Result<(), String> {
    let name = value
        .as_str()
        .ok_or_else(|| format!("must be a key id (got {})", render_yaml_value(value)))?;
    if name.is_empty() || name.len() > HTTPS_KEY_NAME_MAX_BYTES {
        return Err(format!(
            "must be 1 to {HTTPS_KEY_NAME_MAX_BYTES} bytes (got {} bytes)",
            name.len()
        ));
    }
    Ok(())
}

/// The limiters an `https` binding's `rate:` declares (docs/adr/0109, D2):
/// `none`, every limiter off; or a map of `address`, `client`,
/// `failed_auth` and `new_names`, each `{ interval_ms, burst }` or `none`
/// and each at its default when left out, and `max_tracked`. Every number
/// is a positive integer, a burst and `max_tracked` fit a u32, and a
/// limiter's span (`interval_ms` times `burst`) is at most
/// [`HTTPS_RATE_MAX_SPAN_MS`].
pub(super) fn https_rates(value: &serde_yaml_ng::Value) -> Result<HttpsRates, String> {
    if value.as_str() == Some("none") {
        return Ok(HttpsRates::NONE);
    }
    let map = value.as_mapping().ok_or_else(|| {
        format!(
            "must be `none` or a map of {} and `max_tracked` (got {})",
            HttpsRates::LIMITERS
                .iter()
                .map(|l| format!("`{l}`"))
                .collect::<Vec<_>>()
                .join(", "),
            render_yaml_value(value)
        )
    })?;
    let mut rates = HttpsRates::DEFAULT;
    for (key, entry) in map {
        let name = key.as_str().unwrap_or_default();
        let slot = match name {
            "address" => &mut rates.address,
            "client" => &mut rates.client,
            "failed_auth" => &mut rates.failed_auth,
            "new_names" => &mut rates.new_names,
            "max_tracked" => {
                check_positive_u32(entry).map_err(|reason| format!("`max_tracked` {reason}"))?;
                rates.max_tracked = entry
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(HTTPS_DEFAULT_RATE_MAX_TRACKED);
                continue;
            }
            _ => {
                return Err(format!(
                    "names `{}`, which is no limiter; the limiters are {} and the bound is \
                     `max_tracked`",
                    render_yaml_value(key),
                    HttpsRates::LIMITERS
                        .iter()
                        .map(|l| format!("`{l}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
        };
        *slot = https_rate(name, entry)?;
    }
    Ok(rates)
}

/// One limiter of `rate:`: `none`, or `{ interval_ms, burst }`.
fn https_rate(name: &str, value: &serde_yaml_ng::Value) -> Result<Option<HttpsRate>, String> {
    if value.as_str() == Some("none") {
        return Ok(None);
    }
    let shape = || {
        format!(
            "`{name}` must be `none` or `{{ interval_ms, burst }}` (got {})",
            render_yaml_value(value)
        )
    };
    let map = value.as_mapping().ok_or_else(shape)?;
    if map.len() != 2 {
        return Err(shape());
    }
    let interval_ms = map
        .get("interval_ms")
        .and_then(serde_yaml_ng::Value::as_u64)
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("`{name}.interval_ms` must be a positive integer"))?;
    let burst = map
        .get("burst")
        .and_then(serde_yaml_ng::Value::as_u64)
        .filter(|n| *n > 0)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| {
            format!(
                "`{name}.burst` must be an integer between 1 and {}",
                u32::MAX
            )
        })?;
    if interval_ms.saturating_mul(u64::from(burst)) > HTTPS_RATE_MAX_SPAN_MS {
        return Err(format!(
            "`{name}` spans {interval_ms} ms times {burst}, more than the \
             {HTTPS_RATE_MAX_SPAN_MS} ms a limiter can count"
        ));
    }
    Ok(Some(HttpsRate { interval_ms, burst }))
}

/// The CIDR blocks of `trusted_proxies:` (docs/adr/0109, D2): a list of
/// `<address>/<prefix>` or bare addresses, IPv4 or IPv6, the prefix at most
/// the address's width.
pub(super) fn trusted_proxies(value: &serde_yaml_ng::Value) -> Result<Vec<String>, String> {
    let list = value.as_sequence().ok_or_else(|| {
        format!(
            "must be a list of CIDR blocks (got {})",
            render_yaml_value(value)
        )
    })?;
    list.iter()
        .map(|entry| {
            let block = entry.as_str().ok_or_else(|| {
                format!(
                    "must list CIDR blocks as text (got {})",
                    render_yaml_value(entry)
                )
            })?;
            check_cidr(block)?;
            Ok(block.to_string())
        })
        .collect()
}

/// Check `block` is `<address>[/<prefix>]`, the prefix at most 32 for IPv4
/// and 128 for IPv6.
fn check_cidr(block: &str) -> Result<(), String> {
    let (address, prefix) = match block.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (block, None),
    };
    let address: std::net::IpAddr = address
        .parse()
        .map_err(|_| format!("'{block}' names no IPv4 or IPv6 address"))?;
    let width = if address.is_ipv4() { 32 } else { 128 };
    if let Some(prefix) = prefix {
        match prefix.parse::<u8>() {
            Ok(n) if n <= width => {}
            _ => return Err(format!("'{block}' has a prefix that is not 0 to {width}")),
        }
    }
    Ok(())
}

/// Check a `host:port` listen endpoint: a host, and a port from 1 to 65535.
/// An IPv6 host is bracketed (`[::1]:8443`).
pub(super) fn check_listen_endpoint(value: &serde_yaml_ng::Value) -> Result<(), String> {
    let endpoint = value.as_str().ok_or_else(|| {
        format!(
            "must be a `host:port` string (got {})",
            render_yaml_value(value)
        )
    })?;
    let (host, port) = endpoint
        .rsplit_once(':')
        .ok_or_else(|| format!("must be `host:port` (got '{endpoint}')"))?;
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if host.is_empty() {
        return Err(format!("names no host (got '{endpoint}')"));
    }
    match port.parse::<u16>() {
        Ok(p) if p > 0 => Ok(()),
        _ => Err(format!(
            "must end in a port from 1 to 65535 (got '{endpoint}')"
        )),
    }
}

/// The largest request body the server side of an `https` binding takes in,
/// as its keys `extra` write it: its `max_body_bytes`, or the default where
/// it writes none. What [`https_state`] resolves, and what the cursors of a
/// subscription are held to (docs/adr/0152, D4).
pub(crate) fn https_max_body_bytes(
    extra: &std::collections::HashMap<String, serde_yaml_ng::Value>,
) -> u64 {
    extra
        .get("max_body_bytes")
        .and_then(|v| v.as_u64())
        .unwrap_or(HTTPS_DEFAULT_MAX_BODY_BYTES)
}

/// The resolved state of an `https` binding whose fields
/// [`validate_https_extras_partial`] proved, each default applied here.
fn https_state(pt: &PartialTarget) -> TransportState {
    let extra = &pt.extra;
    let text = |key: &str| extra.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let number = |key: &str, default: u32| {
        extra
            .get(key)
            .and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(default)
    };
    // §mesh-22: the defaults of the binding's key table, each applied once.
    let max_body_bytes = https_max_body_bytes(extra);
    TransportState::Https {
        url: text("url"),
        listen: text("listen"),
        authenticator: text("authenticator")
            .as_deref()
            .and_then(HttpsAuthenticator::parse)
            .expect("validate_https_extras_partial proved the authenticator"),
        hold_ms: number("hold_ms", HTTPS_DEFAULT_HOLD_MS),
        max_hold_ms: number("max_hold_ms", HTTPS_DEFAULT_MAX_HOLD_MS),
        max_body_bytes,
        absence_ms: number("absence_ms", HTTPS_DEFAULT_ABSENCE_MS),
        mailbox: number("mailbox", HTTPS_DEFAULT_MAILBOX),
        max_clients: number("max_clients", HTTPS_DEFAULT_MAX_CLIENTS),
        max_response_bytes: extra
            .get("max_response_bytes")
            .and_then(|v| v.as_u64())
            .unwrap_or(max_body_bytes),
        rate: Box::new(
            extra
                .get("rate")
                .map(|v| https_rates(v).expect("validate_https_extras_partial proved the rates"))
                .unwrap_or(HttpsRates::DEFAULT),
        ),
        trusted_proxies: extra
            .get("trusted_proxies")
            .map(|v| trusted_proxies(v).expect("validate_https_extras_partial proved the proxies"))
            .unwrap_or_default(),
        // §mesh-22.9: what signs a response and what verifies it, and the
        // skew a signed request is held to, its default applied once here.
        sign: text("sign"),
        verify: text("verify"),
        max_skew_ms: number("max_skew_ms", HTTPS_DEFAULT_MAX_SKEW_MS),
        // docs/adr/0117, D4: no default, and none when the binding names none.
        fresh_ms: extra
            .get("fresh_ms")
            .and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok()),
        // docs/adr/0109, D10: the binding's receipt, and how long an outbox
        // entry is kept, its default applied once here.
        receipt: pt.receipt,
        retain_ms: extra
            .get("retain_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(HTTPS_DEFAULT_RETAIN_MS),
        // docs/adr/0153, D4: no default, and none when the binding names none.
        blobs: extra
            .get("blobs")
            .map(|v| client_blobs(v).expect("validate_https_extras_partial proved the blobs")),
    }
}

/// Validate optional shm binding fields (partial stage — runs before
/// external IDs are attached, so there is no `ResolvedTarget` yet):
///   - `shm_arena_bytes`   positive integer, must fit in u32 (offset/length
///     fields in the wire layout use uint32_t)
///   - `shm_ring_capacity` positive power of two (EventQueueBridge
///     requires power-of-two capacity)
fn validate_shm_extras_partial(
    machine_name: &str,
    pt: &PartialTarget,
) -> Result<(), TopologyError> {
    let invalid = |field: &str, reason: String| TopologyError::InvalidBindingField {
        machine: machine_name.to_string(),
        target: pt.target.clone(),
        transport: pt.transport.clone(),
        field: field.to_string(),
        reason,
    };

    if let Some(v) = pt.extra.get("shm_arena_bytes") {
        let n = v.as_u64().ok_or_else(|| {
            invalid(
                "shm_arena_bytes",
                format!("must be a positive integer (got {})", render_yaml_value(v)),
            )
        })?;
        if n == 0 {
            return Err(invalid(
                "shm_arena_bytes",
                "must be greater than zero".into(),
            ));
        }
        if n > u32::MAX as u64 {
            return Err(invalid(
                "shm_arena_bytes",
                format!(
                    "exceeds u32 max ({n} > {}); arena offsets use uint32_t",
                    u32::MAX
                ),
            ));
        }
    }

    if let Some(v) = pt.extra.get("shm_ring_capacity") {
        let n = v.as_u64().ok_or_else(|| {
            invalid(
                "shm_ring_capacity",
                format!("must be a positive integer (got {})", render_yaml_value(v)),
            )
        })?;
        if n == 0 || (n & (n - 1)) != 0 {
            return Err(invalid(
                "shm_ring_capacity",
                format!("must be a power of two (got {n})"),
            ));
        }
    }

    Ok(())
}

/// Validate someip pattern-specific per-event IDs.
///
/// `service_id` / `instance_id` are binding-level and guaranteed present
/// by `resolve_someip_ids`. The per-event resource ID is pattern-dependent;
/// [`super::pattern::CommunicationPattern::someip_field`] is the SSOT. This
/// validator checks that the expected [`crate::mesh::pattern::SomeipFieldKind`] appears as a
/// matching [`SomeipEventIds`] variant in the SOME/IP variant's
/// `event_bindings` map (passed in by the caller after destructuring
/// the variant).
fn validate_someip_pattern_fields(
    machine_name: &str,
    rt: &ResolvedTarget,
    event_bindings: &BTreeMap<String, SomeipEventIds>,
) -> Result<(), TopologyError> {
    for ep in &rt.event_patterns {
        // Recover the detected pattern from the cached wire value; pattern
        // is what knows which field kind is required.
        let Some(pattern) = super::pattern::CommunicationPattern::from_wire(ep.pattern_kind_value)
        else {
            // Unknown wire value — upstream produced a pattern we don't
            // recognize. Skip rather than fail: the catalogue is the SSOT
            // and a missing arm is a pattern-layer bug, not an event bug.
            continue;
        };
        let Some(expected) = pattern.someip_field() else {
            // Pattern has no dedicated SOME/IP slot (FieldNotify rides the
            // getter/setter reply path) — nothing to validate on the
            // per-event binding map.
            continue;
        };
        let actual_kind = event_bindings.get(&ep.event).map(|ids| ids.field_kind());
        if actual_kind != Some(expected) {
            return Err(TopologyError::MissingBindingField {
                machine: machine_name.to_string(),
                target: rt.target.clone(),
                transport: rt.state.transport_name().to_string(),
                field: format!(
                    "{} (event \"{}\")",
                    field_kind_yaml_name(expected),
                    ep.event
                ),
            });
        }
    }
    Ok(())
}

/// Map a SOME/IP field kind back to the deploy.yaml identifier the operator
/// would use to declare it. Kept close to validation so diagnostics match
/// the user-facing vocabulary exactly.
///
/// These are the *name* keys (`method:`, `event_group:`, …) that resolve
/// against vsomeip.json — not the `_id` forms. The `_id` spellings are in
/// [`super::external::RESERVED_SOMEIP_ID_KEYS`] and are rejected outright,
/// so a diagnostic that named them would be telling the author to add the
/// one key the next build refuses.
fn field_kind_yaml_name(kind: super::pattern::SomeipFieldKind) -> &'static str {
    use super::pattern::SomeipFieldKind;
    match kind {
        SomeipFieldKind::Method => "method",
        SomeipFieldKind::EventGroup => "event_group",
        SomeipFieldKind::Getter => "getter",
        SomeipFieldKind::Setter => "setter",
    }
}

/// Fan the per-binding external resolution into per-event SOME/IP IDs
/// and construct the public [`ResolvedTarget`]s.
///
/// Three sources are merged into `target.event_bindings`:
///   1. Per-event `events:` entries from deploy.yaml — copied verbatim.
///   2. Flat sugar (`method:` / `event_group:` / ...) — one entry per
///      SCXML event whose pattern matches the field set.
///
/// Per-event entries always win on conflict — they are the most specific
/// declaration. `EventBindingUnused` is reported when an `events:` entry
/// names an SCXML event that is never actually `<send>`-ed to this
/// target (likely a typo).
///
/// Consumes `partials` by value: `ResolvedTarget` has only one construction
/// path (this function), so the "empty `event_bindings` BTreeMap" transient
/// state is never observable — callers either see a half-built
/// `PartialTarget` (internal) or a fully populated `ResolvedTarget` (public).
pub(crate) fn finalize_targets(
    partials: Vec<PartialTarget>,
    machine_name: &str,
    external: &super::external::ExternalResolution,
) -> Result<Vec<ResolvedTarget>, TopologyError> {
    let mut resolved = Vec::with_capacity(partials.len());

    for pt in partials {
        let someip_resolved = if pt.transport == "someip" {
            Some(resolve_someip_ids(&pt, machine_name, external)?)
        } else {
            None
        };

        let pool_plan = derive_pool_plan(&pt);
        let state = build_transport_state(&pt, someip_resolved);

        resolved.push(ResolvedTarget {
            target: pt.target,
            events: pt.events,
            event_patterns: pt.event_patterns,
            subscription_events: pt.subscription_events,
            state,
            invoke_sites: pt.invoke_sites,
            ordering: pt.ordering,
            causal: pt.causal,
            responders: Responders::Machines(pt.responders),
            deadline_ms: pt.deadline_ms,
            retry: pt.retry,
            auth: pt.auth,
            pool_plan,
        });
    }

    Ok(resolved)
}

/// Compute the typed [`PoolPlan`] for a binding, or `None` if no pool
/// substitution is requested. `validate_pool_capability` (deploy.rs)
/// has already enforced the transport / field pairing (Zenoh uses
/// `{name}` in `extra`; SOME/IP uses `instance_from` + `instances`),
/// so the match here is exhaustive over the remaining valid shapes.
/// Invalid combinations are parse-time errors and do not reach this
/// function.
fn derive_pool_plan(pt: &PartialTarget) -> Option<PoolPlan> {
    use crate::mesh::transport::{PoolMemberCarrier, PoolShape};
    // Which plan a binding resolves to is a function of the two
    // registry axes, not of the transport's name: the carrier decides
    // where the members come from, the shape decides whether they are
    // enumerated. A `match pt.transport.as_str()` here was correct only
    // while each axis had exactly one transport.
    let descriptor = crate::mesh::transport::lookup(&pt.transport)?;
    match descriptor.pool_member_carrier {
        PoolMemberCarrier::None => None,
        PoolMemberCarrier::TypedInstanceId => {
            // `instance_from` + `instances` pair gated by
            // `validate_pool_capability`. Either both present or both
            // absent by that point.
            match (pt.instance_from.as_ref(), pt.instances.as_ref()) {
                (Some(instance_from), Some(list)) if !list.is_empty() => {
                    Some(PoolPlan::TypedInstance {
                        instance_from: instance_from.clone(),
                        instances: list.clone(),
                        // Filled by `build_resolved_targets`, which holds
                        // the deploy the members are read from.
                        causal_members: Vec::new(),
                    })
                }
                _ => None,
            }
        }
        PoolMemberCarrier::StringSegment => {
            // Placeholders live inside string `extra` values (Zenoh
            // `key:`, DDS `topic:`). Collect every `{name}` in
            // insertion order, de-duplicate, sort — an open pool's
            // substitution plan is position-independent.
            let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for value in pt.extra.values() {
                if let Some(s) = value.as_str() {
                    if let Ok(ids) = crate::mesh::deploy::extract_placeholders(s) {
                        names.extend(ids);
                    }
                }
            }
            if names.is_empty() {
                return None;
            }
            match descriptor.pool_shape {
                PoolShape::Open => Some(PoolPlan::OpenString {
                    placeholders: names.into_iter().collect(),
                }),
                PoolShape::Bounded => {
                    // `validate_pool_capability` has already pinned
                    // both preconditions: exactly one placeholder, and
                    // a non-empty `members:` list. Substituting here
                    // rather than in the template keeps placeholder
                    // syntax in one place.
                    let placeholder = names.into_iter().next()?;
                    let declared = pt.members.as_ref()?;
                    let address_field = string_extra_with_placeholder(pt)?;
                    let members = declared
                        .iter()
                        .map(|value| PoolMember {
                            value: value.clone(),
                            address: address_field.replace(&format!("{{{placeholder}}}"), value),
                            ident: sanitize_ident(value),
                        })
                        .collect();
                    Some(PoolPlan::BoundedString {
                        placeholder,
                        members,
                    })
                }
                // `PoolShape::None` cannot pair with a carrier —
                // `pool_axes_agree_on_absence` pins the biconditional.
                PoolShape::None => None,
            }
        }
    }
}

/// The one `extra` string value carrying a placeholder — the binding's
/// address field (Zenoh `key:`, DDS `topic:`).
///
/// Returned by search rather than by field name so the helper does not
/// re-encode which key each transport addresses on; the registry's
/// `required_binding_fields` already owns that, and a binding is
/// rejected upstream if more than one field carries placeholders on a
/// bounded pool.
fn string_extra_with_placeholder(pt: &PartialTarget) -> Option<String> {
    pt.extra.values().find_map(|value| {
        let s = value.as_str()?;
        match crate::mesh::deploy::extract_placeholders(s) {
            Ok(ids) if !ids.is_empty() => Some(s.to_string()),
            _ => None,
        }
    })
}

/// Lower a declared member value to a C identifier fragment for naming
/// its generated endpoint. DDS topic segments admit characters a C
/// identifier does not (`-`, `.`), so every non-alphanumeric byte
/// collapses to `_`.
fn sanitize_ident(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .to_lowercase()
}

/// Construct the [`TransportState`] variant for a partial target.
///
/// SHM capacity tunables are extracted via `as_u64` after
/// [`validate_shm_extras_partial`] has already confirmed they fit in
/// `u32`; the cast is therefore lossless. SOME/IP identity and per-event
/// IDs are produced by the caller via [`resolve_someip_ids`] and passed
/// in as a single tuple — non-`None` iff `pt.transport == "someip"`.
/// `zenoh_keyexpr`'s `key` is required by the registry
/// (`required_binding_fields = ["key"]`) so its presence is guaranteed
/// upstream; non-string values render as the empty string here, which
/// downstream codegen will surface as a build-time mismatch.
fn build_transport_state(
    pt: &PartialTarget,
    someip_resolved: Option<(SomeipServiceIds, BTreeMap<String, SomeipEventIds>)>,
) -> TransportState {
    match pt.transport.as_str() {
        "local" => TransportState::Local,
        "shm" => TransportState::Shm {
            arena_bytes: pt
                .extra
                .get("shm_arena_bytes")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32),
            ring_capacity: pt
                .extra
                .get("shm_ring_capacity")
                .and_then(|v| v.as_u64())
                .map(|n| n as u32),
        },
        "someip" => {
            // `someip_resolved` is `Some` for every someip target after
            // `resolve_someip_ids` runs (typed `PerBindingResolution`
            // invariant). The `expect` pins that contract; reaching
            // `None` here would be an upstream bug.
            let (service, event_bindings) = someip_resolved
                .expect("build_transport_state: someip target must have resolved service identity");
            TransportState::Someip {
                service,
                event_bindings,
                // `pt.extra` already excludes typed BindingConfig fields
                // (`service`, `method`, `events`, …) and reserved ID keys
                // (rejected upstream). Whatever lands here is opaque
                // passthrough such as `protocol: udp/tcp`.
                extra: pt.extra.clone(),
            }
        }
        "zenoh_keyexpr" => {
            // SCE_MESH.md §mesh-15.1 key expression mapping. The key
            // expression for a `#target` comes from that binding's `key:`
            // in deploy.yaml and from nowhere else — never from the SCXML
            // document, which names only `#target`. Reading it here, at
            // the single point where a binding becomes a typed
            // `TransportState::ZenohKeyexpr`, is what keeps location transparency
            // structural rather than a convention: there is no path by
            // which an authored SCXML string could reach the emitted key.
            let key = pt
                .extra
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let extra = pt
                .extra
                .iter()
                .filter(|(k, _)| k.as_str() != "key")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            TransportState::ZenohKeyexpr { key, extra }
        }
        "custom_tcp" => {
            // `connect` presence is enforced by `required_binding_fields`
            // (`["connect"]`) before we reach this point — empty string here
            // would signal that the registry's required-fields list and this
            // arm have drifted apart.
            let connect = pt
                .extra
                .get("connect")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let extra = pt
                .extra
                .iter()
                .filter(|(k, _)| k.as_str() != "connect")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            TransportState::CustomTcp { connect, extra }
        }
        "dds" => {
            // Same location-transparency argument as the zenoh_keyexpr arm above:
            // the topic name comes from this binding's `topic:` and from
            // nowhere else, so no authored SCXML string can reach the
            // emitted DDS topic. `topic` presence is enforced by
            // `required_binding_fields` (`["topic"]`) before we get here —
            // an empty string would mean the registry list and this arm
            // have drifted apart.
            let topic = pt
                .extra
                .get("topic")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let extra = pt
                .extra
                .iter()
                .filter(|(k, _)| k.as_str() != "topic")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            TransportState::Dds { topic, extra }
        }
        // Both fields were proven well-formed by `validate_wss_extras_partial`.
        "wss" => TransportState::Wss {
            url: pt
                .extra
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            keepalive_ms: pt
                .extra
                .get("keepalive_ms")
                .and_then(|v| v.as_u64())
                .and_then(|n| u32::try_from(n).ok()),
        },
        // Every field was proven by `validate_https_extras_partial`.
        "https" => https_state(pt),
        // The registry lists no binding key for it, so `pt.extra` is empty
        // here: an unknown key was rejected at parse time.
        "zenoh_inbox" => TransportState::ZenohInbox,
        // `window` was proven by `validate_store_extras_partial`.
        "store" => TransportState::Store {
            window: pt
                .extra
                .get("window")
                .and_then(|v| v.as_u64())
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(STORE_DEFAULT_WINDOW),
        },
        // Every field was proven by `http_api::check_fields`.
        super::http_api::TRANSPORT => super::http_api::state(&pt.extra),
        other => TransportState::Unimplemented {
            transport_name: other.to_string(),
        },
    }
}

/// Per-target someip resolution: service identity + per-event IDs.
///
/// Invariants established by `external::resolve_external_bindings`:
///  * Every SOME/IP target that reached this stage has an entry in
///    `external.bindings` — targets without `service:` or `events:` are
///    rejected upstream as `NamedReferenceWithoutConfig`; targets whose
///    `service:` fails to resolve are filtered out and surface as
///    `UnresolvedNames`.
///  * `PerBindingResolution.service_ids` is typed (non-Option) — if the
///    binding reaches topology the service identity is always concrete.
///
/// The two defensive `Err(MissingBindingField)` branches this function
/// used to emit are therefore unreachable; `unreachable!` pins the
/// invariant in the type system rather than hiding it behind a
/// convincing-looking error path.
fn resolve_someip_ids(
    pt: &PartialTarget,
    machine_name: &str,
    external: &super::external::ExternalResolution,
) -> Result<(SomeipServiceIds, BTreeMap<String, SomeipEventIds>), TopologyError> {
    let key = (machine_name.to_string(), pt.target.clone());
    let per_binding = external.bindings.get(&key).unwrap_or_else(|| {
        unreachable!(
            "someip target '{}' for machine '{machine_name}' has no ExternalResolution entry; \
             external::resolve_external_bindings should have rejected it upstream",
            pt.target.as_str(),
        )
    });

    let someip_service = per_binding.service_ids;
    let default_ids = &per_binding.default;
    let mut event_bindings: BTreeMap<String, SomeipEventIds> = BTreeMap::new();

    // Fan out per-event entries.
    for ep in &pt.event_patterns {
        // Per-event explicit entry wins.
        if let Some(by_event) = per_binding.by_event.get(&ep.event) {
            event_bindings.insert(ep.event.clone(), by_event.clone());
            continue;
        }
        // Otherwise project the binding-level default through the event's
        // pattern. `project_to` consults the pattern's `someip_field` SSOT
        // and only yields Some when the fields the pattern wants are
        // populated on the default. Events whose pattern has no matching
        // default ID simply have no per-event entry —
        // `validate_someip_event_fields` will flag the gap.
        let Some(pattern) = super::pattern::CommunicationPattern::from_wire(ep.pattern_kind_value)
        else {
            continue;
        };
        if let Some(ids) = default_ids.project_to(pattern) {
            event_bindings.insert(ep.event.clone(), ids);
        }
    }

    // Auto-symmetry binding derivation: an EventUnsubscribe event generated
    // by inject_auto_subscriptions always shares the same event_group as its
    // paired EventSubscribe (event.subscribe.X ↔ event.unsubscribe.X). When
    // the unsubscribe event has no explicit per-event entry and no matching
    // default, clone the subscribe event's resolved binding. This fulfils the
    // auto-symmetry contract ("lifecycle symmetry comes from codegen") at the
    // deploy.yaml level — the author declares the subscribe binding once,
    // the unsubscribe binding is derived.
    for ep in &pt.event_patterns {
        if event_bindings.contains_key(&ep.event) {
            continue; // already resolved
        }
        let Some(pattern) = super::pattern::CommunicationPattern::from_wire(ep.pattern_kind_value)
        else {
            continue;
        };
        if pattern != super::pattern::CommunicationPattern::Unsubscribe {
            continue;
        }
        // Derive the paired subscribe event name:
        // "event.unsubscribe.X" → "event.subscribe.X"
        let sub_prefix = super::pattern::CommunicationPattern::Subscribe.prefix_str();
        let unsub_prefix = super::pattern::CommunicationPattern::Unsubscribe.prefix_str();
        let suffix = match ep.event.strip_prefix(unsub_prefix) {
            Some(s) => s,
            None => continue,
        };
        let subscribe_event = format!("{sub_prefix}{suffix}");
        if let Some(ids) = event_bindings.get(&subscribe_event) {
            event_bindings.insert(ep.event.clone(), ids.clone());
        }
    }

    // Machine-lifetime subscriptions (SCE_MESH.md §mesh-13). A
    // `subscriptions:` entry addresses a SOME/IP eventgroup by
    // construction — `request_event` + `subscribe` want an
    // `(event_group_id, event_id)` pair and nothing else — so the field
    // kind comes from the entry's *role*, not from the event name's
    // pattern prefix. The name is an SCXML dispatch key the author picks
    // freely; deriving a field kind from it would let
    // `subscriptions: [{event: service.request.x}]` resolve to a method
    // id and emit an RPC request where a subscribe belongs.
    //
    // Resolution order matches the outbound path: an entry already
    // resolved by the SCXML fan-out above wins (the same event may be
    // both `<send>`-subscribed and machine-lifetime subscribed), then the
    // explicit `events:` table, then the binding-level flat sugar.
    for event in &pt.subscription_events {
        let ids = event_bindings
            .get(event)
            .or_else(|| per_binding.by_event.get(event))
            .cloned()
            .or_else(|| default_ids.project_to(super::pattern::CommunicationPattern::Subscribe));
        // Anything other than an eventgroup pairing cannot drive a
        // subscribe. vsomeip would accept the mismatched call and then
        // never deliver; naming the missing declaration is the whole
        // reason deploy.yaml references vsomeip.json by name.
        match ids {
            Some(SomeipEventIds::EventGroup { .. }) => {
                event_bindings.insert(event.clone(), ids.expect("matched Some above"));
            }
            _ => {
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: pt.target.clone(),
                    transport: "someip".to_string(),
                    field: format!(
                        "{} (machine-lifetime subscription on event \"{event}\")",
                        field_kind_yaml_name(super::pattern::SomeipFieldKind::EventGroup),
                    ),
                });
            }
        }
    }

    // docs/adr/0085, section 3.2: a causal binding sends its vector, pattern
    // 23, which carries no event of the document. SOME/IP addresses a message
    // by the method its service interface gives a name, so the vector takes a
    // method of its own, declared under the reserved name
    // [`CAUSAL_VECTOR_EVENT`] in the binding's `events:` table and resolved
    // against `vsomeip.json` like every event. A causal binding without it is
    // refused here: its gaps could never be repaired.
    if pt.causal.is_some() {
        match per_binding.by_event.get(CAUSAL_VECTOR_EVENT) {
            Some(ids @ SomeipEventIds::Method { .. }) => {
                event_bindings.insert(CAUSAL_VECTOR_EVENT.to_string(), ids.clone());
            }
            _ => {
                return Err(TopologyError::MissingBindingField {
                    machine: machine_name.to_string(),
                    target: pt.target.clone(),
                    transport: "someip".to_string(),
                    field: format!(
                        "{} (the causal vector of a `delivery: causal` binding, \
                         event \"{CAUSAL_VECTOR_EVENT}\")",
                        field_kind_yaml_name(super::pattern::SomeipFieldKind::Method),
                    ),
                });
            }
        }
    }

    // Detect unused per-event entries (likely typos). Subscription
    // interest counts as a use: a subscriptions-only machine sends
    // nothing, so cross-checking against the outbound vocabulary alone
    // would reject the `events:` entry that makes the deployment work.
    // A causal binding's vector method is a use of its own.
    let actual_events: BTreeSet<&str> = pt
        .event_patterns
        .iter()
        .map(|ep| ep.event.as_str())
        .chain(pt.subscription_events.iter().map(String::as_str))
        .chain(pt.causal.as_ref().map(|_| CAUSAL_VECTOR_EVENT))
        .collect();
    for declared in per_binding.by_event.keys() {
        if !actual_events.contains(declared.as_str()) {
            return Err(TopologyError::EventBindingUnused {
                machine: machine_name.to_string(),
                target: pt.target.clone(),
                event: declared.clone(),
            });
        }
    }

    Ok((someip_service, event_bindings))
}

/// Render a YAML value compactly for diagnostic messages.
/// Uses serde_yaml_ng's built-in serialization, falling back to Debug
/// if serialization fails (should not happen for valid input).
pub(super) fn render_yaml_value(v: &serde_yaml_ng::Value) -> String {
    serde_yaml_ng::to_string(v).map_or_else(|_| format!("{v:?}"), |s| s.trim().to_string())
}

/// Find bindings for a machine across all devices in the topology.
///
/// Returns the first match (single-device assumption). When a
/// consumer needs the same machine deployed on multiple devices,
/// this must be extended to accept a device qualifier or return all matches.
///
/// A machine no device declares is refused here, and it is this refusal a
/// document the deployment places no machine on leaves a build with
/// ([`build_resolved_targets`]); a reader that takes a document for a machine
/// of the deployment without making its transport asks here too
/// (`sce_gen_formal::formal::document_model::read_document`).
pub fn find_machine_bindings<'a>(
    deploy: &'a DeployConfig,
    machine_name: &str,
) -> Result<&'a std::collections::HashMap<TargetId, BindingConfig>, TopologyError> {
    for device in deploy.topology.values() {
        if let Some(machine) = device.machines.get(machine_name) {
            return Ok(&machine.bindings);
        }
    }
    Err(TopologyError::MachineNotFound {
        machine: machine_name.to_string(),
        available: deploy
            .topology
            .values()
            .flat_map(|d| d.machines.keys())
            .cloned()
            .collect(),
    })
}

// ── Event coverage validation ───────────────────────────────

/// Build-time warning about an event sent to a target that has no matching
/// transition in the receiver.
#[derive(Debug, Clone)]
pub struct EventCoverageWarning {
    /// The sender machine name.
    pub sender: String,
    /// The receiver target (e.g. "#motor").
    pub target: TargetId,
    /// The event name that has no matching transition in the receiver.
    pub event: String,
}

impl std::fmt::Display for EventCoverageWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "machine '{}': <send target=\"{}\" event=\"{}\"/> has no matching \
             <transition event=\"...\"/> in the receiver. The event may be \
             silently dropped at runtime",
            self.sender, self.target, self.event
        )
    }
}

/// Collect all transition event names from an SCXML model.
///
/// Returns the set of event names that the model has `<transition event="...">`
/// handlers for. Wildcard (`*`) events are represented as the literal `"*"`.
pub(super) fn collect_transition_events(model: &SCXMLModel) -> BTreeSet<String> {
    let mut events = BTreeSet::new();
    for state in model.states.values() {
        for transition in &state.transitions {
            if !transition.event.is_empty() {
                // §scxml-3.12.1: space-separated event descriptors
                for descriptor in transition.event.split_whitespace() {
                    events.insert(descriptor.to_string());
                }
            }
        }
    }
    events
}

/// The events the machine `name` of `deploy` takes: those its document `model` has
/// a transition on, and the requests its host answers with a page of a view
/// (`readable:`, docs/adr/0194, D7), which the document takes no transition on.
fn events_taken(name: &str, model: &SCXMLModel, deploy: &DeployConfig) -> BTreeSet<String> {
    let mut events = collect_transition_events(model);
    events.extend(super::readable::answered(deploy, name));
    events
}

/// Whether a sent event name matches any event descriptor in the
/// receiver's transition set.
///
/// §scxml-3.12.1, decided by [`crate::event_descriptor`] and nowhere here.
/// This used to carry its own copy, which agreed with the specification on
/// `brake.*` and not on a trailing-dot `brake.` — while the validator and the
/// analyzer each disagreed somewhere else.
pub(super) fn event_matches_any(sent_event: &str, receiver_events: &BTreeSet<String>) -> bool {
    receiver_events.iter().any(|descriptor| {
        crate::event_descriptor::EventDescriptor::parse(descriptor).matches(sent_event)
    })
}

/// Validate event coverage across multiple SCXML models in a deployment.
///
/// For each `<send target="#X" event="Y">` in a sender model, checks whether
/// the receiver model `X` has at least one `<transition event="...">` that
/// matches `Y`. Returns warnings (not errors) because receivers may use
/// wildcard events or handle events in deeply nested states not visible
/// to this static analysis.
///
/// `models` maps machine name → parsed SCXML model. Only machines present
/// in `deploy` are cross-referenced.
pub fn validate_event_coverage(
    models: &[(&str, &SCXMLModel)],
    deploy: &DeployConfig,
) -> Vec<EventCoverageWarning> {
    let mut warnings = Vec::new();

    // Index: machine_name → the events it takes
    let mut receiver_events: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for &(name, model) in models {
        receiver_events.insert(name, events_taken(name, model, deploy));
    }

    for &(sender_name, sender_model) in models {
        let target_events = collect_target_events(sender_model);

        for (target, event) in &target_events {
            if event.is_empty() {
                continue; // No event name — content-only send
            }
            // SCE_MESH.md §mesh-13: subscribe/unsubscribe events are transport-
            // layer lifecycle actions, not receiver-engine events.
            if let Some(p) = super::pattern::detect_pattern(event) {
                if p == super::pattern::CommunicationPattern::Subscribe
                    || p == super::pattern::CommunicationPattern::Unsubscribe
                {
                    continue;
                }
            }

            // Resolve target to machine name: "#motor" → "motor"
            let receiver_name = target.name();

            // Only validate if receiver model is available
            if let Some(rx_events) = receiver_events.get(receiver_name) {
                if !event_matches_any(event, rx_events) {
                    warnings.push(EventCoverageWarning {
                        sender: sender_name.to_string(),
                        target: target.clone(),
                        event: event.clone(),
                    });
                }
            }
        }
    }

    // Second filter: suppress warnings for receivers whose model was provided
    // (via `models`) but that aren't actually deployed in this topology.
    // The first filter (receiver_events.get) already skips receivers with no
    // model — this catches the case where a model exists but isn't in deploy.yaml.
    warnings.retain(|w| {
        let receiver = w.target.name();
        deploy
            .topology
            .values()
            .any(|d| d.machines.contains_key(receiver))
    });

    warnings
}

// SCE_MESH.md §mesh-13 path B: QoS is a transport binding concern (declared in
// deploy.yaml or external config such as vsomeip.json), not a per-<send>
// SCXML annotation — so there is no `sce:qos` consistency validator here.

// ── Pattern capability validation ────────────────────────────

/// Validate that SCXML communication patterns are supported by bound transports
/// (SCE_MESH.md Section 8.2).
///
/// Uses pre-collected action details from `SendActionSummary` to avoid
/// redundant model traversal. SCE_MESH.md §mesh-13 path B: patterns are inferred
/// from event names only — never fails on author-provided input, so the
/// return type is a plain `Vec` of transport-mismatch violations.
pub fn validate_pattern_capability(
    summary: &SendActionSummary,
    deploy: &DeployConfig,
    machine_name: &str,
) -> Vec<super::pattern::PatternViolation> {
    use super::pattern::PatternViolation;
    use super::transport;

    let bindings = match find_machine_bindings(deploy, machine_name) {
        Ok(b) => b,
        Err(_) => return Vec::new(), // Machine not in deploy.yaml — no validation
    };

    let mut violations = Vec::new();

    for action in &summary.actions {
        if action.target.is_internal() || action.event.is_empty() {
            continue;
        }

        // SCE_MESH.md §mesh-13 path B: pattern is cached on SendActionDetail by
        // collect_send_summary (inferred from event name). Application-specific
        // events have no pattern — skip capability check.
        let Some(pattern) = action.pattern else {
            continue;
        };

        let binding = match bindings.get(&action.target) {
            Some(b) => b,
            None => continue, // Unresolved target — caught by resolve_targets()
        };

        // §mesh-8.2 capability matrix: a pattern the bound transport does not
        // support is a build error, not a warning. Collecting the mismatch
        // here is what makes the caller reject the build.
        let required = pattern.required_capability();
        // docs/adr/0152, D6: over `https`, which keeps no subscription of an
        // event, `event.subscribe.X` and `event.unsubscribe.X` are a
        // subscription to the value `X` the target publishes, carried as a
        // `ValueSubscribe` (D4): admitted where the target's `subscribable:`
        // lists `X` and its audience holds the sender, and refused with every
        // other pattern the transport does not carry.
        let subscribes_to_a_value = binding.transport == "https"
            && super::subscribable::admits(
                deploy,
                machine_name,
                action.target.name(),
                &action.event,
            );
        if !transport::supports(&binding.transport, required) && !subscribes_to_a_value {
            violations.push(PatternViolation {
                state: action.state.clone(),
                target: action.target.clone(),
                event: action.event.clone(),
                pattern,
                required,
                transport: binding.transport.clone(),
            });
        }
    }

    violations
}

// ── Build-time event coverage enforcement ───────────────────

/// Load each receiver machine's SCXML model by reading the `source:` path
/// declared in deploy.yaml (resolved relative to `deploy_dir`), as `reading`
/// says the run reads a document (see `parse_machine_source`).
///
/// Each unique receiver target (`#motor` → "motor") is loaded once. Errors
/// cover three distinct failure modes so diagnostics point at the right
/// line in deploy.yaml: receiver not declared, source unreadable, source
/// unparseable.
pub fn load_receiver_models(
    resolved: &[ResolvedTarget],
    deploy: &DeployConfig,
    deploy_dir: &Path,
    sender_name: &str,
    reading: &crate::DocumentReading<'_>,
) -> Result<Vec<(String, SCXMLModel)>, TopologyError> {
    // BTreeSet: dedup + deterministic iteration order across platforms.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();

    for t in resolved {
        // The client of an HTTP API is no machine of the deployment and has no
        // document: what it is sent is held to the one event an exchange carries
        // (`http_api::check_document`).
        if matches!(t.state, TransportState::HttpApi { .. }) {
            continue;
        }
        let receiver = t.target.name().to_string();
        if !seen.insert(receiver.clone()) {
            continue;
        }

        let machine_cfg = deploy
            .topology
            .values()
            .find_map(|d| d.machines.get(&receiver))
            .ok_or_else(|| TopologyError::ReceiverNotDeclared {
                sender: sender_name.to_string(),
                target: t.target.clone(),
                receiver: receiver.clone(),
            })?;

        // A receiver that is a child session has no document of its own to
        // read; its coverage is not judged (see `parse_machine_source`).
        if let Some(rx_model) = parse_machine_source(&receiver, machine_cfg, deploy_dir, reading)? {
            out.push((receiver, rx_model));
        }
    }

    Ok(out)
}

/// Read and parse one machine's SCXML source named by its deploy.yaml
/// `source:` field, resolved against `deploy_dir`: the one place the
/// document of another machine of the deployment is read.
///
/// It is read as the run reads its own documents (`reading`,
/// [`crate::DocumentReading`]). A statechart the run holds under that path
/// (a member of the set `orchestrate --deploy` compiles) is that model, in
/// the variant the run compiled, and is not parsed again. Any other is parsed
/// by its path, so its `<sce:import>`s resolve from its own directory, its
/// `<xi:include>`s and `<sce:use>`s from there and through the run's include
/// directories, in the variant the run's selection of features denotes when
/// it is written against a feature model (ADR 0057 §6).
///
/// Shared by every reader of another machine's document in a deployed run:
/// the event-coverage loader, the §mesh-7.7 cycle walk, the readers of a
/// followed journal (docs/adr/0114, D4 and D5), the partition coverage and
/// distributability analysis (`crate::mesh::partitions`) and the scan for
/// the machines that invoke this one remotely
/// (`crate::inject_partition_context_for`), so all of them reject an
/// absolute `source:` the same way and surface the same read/parse
/// diagnostics. The caller supplies `machine_cfg` because they have
/// different things to say when a machine is missing from the topology
/// altogether.
pub fn parse_machine_source(
    machine: &str,
    machine_cfg: &crate::mesh::deploy::MachineConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<Option<SCXMLModel>, TopologyError> {
    // A child session (`invoked_by:`) names no document of its own: it runs
    // the one its parent's `<invoke>` names, which is read where the parent
    // is built (SCE_MESH.md, "Child Sessions in Mesh"). No `<invoke>` names a
    // child as a remote peer, so the cycle walk has nothing to read; the
    // event coverage of a send to a child is not judged here, because the
    // child's document is reached through its parent's, which this loader
    // does not read.
    let (Some(source), Some(source_path)) =
        (machine_cfg.source_path(), machine_cfg.document(deploy_dir))
    else {
        return Ok(None);
    };
    // Portability: absolute source paths break deploy descriptors across
    // checkouts and build roots. Reject early with a distinct diagnostic.
    if Path::new(source).is_absolute() {
        return Err(TopologyError::AbsoluteSourcePath {
            machine: machine.to_string(),
            path: source.to_string(),
        });
    }

    // Through the one place every document is opened (`crate::confine`): a
    // machine of the deployment can be a document the run itself writes (the
    // in-line child a deploy places on a partition of its own), which a run
    // that holds its output in memory reads from there, as a run that writes
    // reads the disk. A statechart of the standard library is the one this
    // generator embeds.
    if let Some(held) = reading.held(&source_path) {
        return Ok(Some(held.clone()));
    }
    let content = crate::forge::stdlib::read_to_string(&source_path).map_err(|e| {
        TopologyError::ReceiverSourceRead {
            machine: machine.to_string(),
            path: source_path.display().to_string(),
            source: e,
        }
    })?;

    reading
        .parse(&content, &source_path)
        .map(Some)
        .map_err(|e| {
            // The typed refusal is flattened into the reason: the same variant
            // carries the refusal of an observed stream's schema
            // (`stream_schema_event`), whose reason is no parser error, and the
            // reason is a key fragment of the record's `id`, so a typed source
            // would change the wire shape. The machine and the path name the
            // document to open, and the reason says the refusal the parse of it
            // gives, in the words `generate` gives it for that document.
            TopologyError::ReceiverSourceParse {
                machine: machine.to_string(),
                path: source_path.display().to_string(),
                reason: e.to_string(),
            }
        })
}

/// Load a machine's model by deploy.yaml name, read as `reading` says
/// (`parse_machine_source`); `None` for a child session, which has no
/// document of its own to load.
fn load_machine_model(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<Option<SCXMLModel>, TopologyError> {
    let machine_cfg = deploy
        .topology
        .values()
        .find_map(|d| d.machines.get(machine))
        .ok_or_else(|| TopologyError::MachineNotFound {
            machine: machine.to_string(),
            available: deploy
                .topology
                .values()
                .flat_map(|d| d.machines.keys().cloned())
                .collect(),
        })?;
    parse_machine_source(machine, machine_cfg, deploy_dir, reading)
}

/// The events of the entries `machine` follows (`follows:`, docs/adr/0114,
/// D4): each a fact a followed machine's document says (`<send
/// type="sce:journal">`), or the event of a schema an observed stream of
/// `streams:` names. Empty for a machine that follows nothing. A followed
/// machine's document is read as `reading` says (`parse_machine_source`).
pub fn followed_entry_events(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<BTreeSet<String>, TopologyError> {
    Ok(
        followed_journal_entries(machine, deploy, deploy_dir, reading)?
            .into_values()
            .flatten()
            .collect(),
    )
}

/// The events of the entries of each journal `machine` follows (`follows:`,
/// docs/adr/0114, D4), by the journal's name (docs/adr/0243, D5): of an
/// observed stream of `streams:` the event of each schema it names, of a
/// machine the facts its document says (`<send type="sce:journal">`). A
/// followed child session, which has no document of its own, is not among
/// them. Empty for a machine that follows nothing. A followed machine's
/// document is read as `reading` says (`parse_machine_source`).
pub fn followed_journal_entries(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<BTreeMap<String, BTreeSet<String>>, TopologyError> {
    let mut journals = BTreeMap::new();
    for followed in followed_names(machine, deploy) {
        let events = if let Some(stream) = deploy.streams.get(followed) {
            stream_entry_events(followed, stream, deploy_dir)?
        } else if let Some(model) = load_machine_model(followed, deploy, deploy_dir, reading)? {
            crate::forge::journal::journal_events(&model)
        } else {
            continue;
        };
        journals.insert(followed.clone(), events);
    }
    Ok(journals)
}

/// The keyed pool of each machine `machine` is bound to over the store
/// (`transport: store`, docs/adr/0182, D2), by its name, as that machine's own
/// build resolves it from its document ([`resolve_keyed_pool_following`]): a
/// sender reads the key of what it sends the machine by the receiving pool's
/// `key_from`, and refuses at admit a key past the receiving pool's bound, with
/// the reason the receiving pool would have given, so the two cannot read one
/// envelope two ways. Each such machine's document is read as `reading` says
/// ([`parse_machine_source`]), and one that cannot be read or does not resolve
/// is refused as the receiver of a send is. Empty for a machine bound over no
/// store. Both ends of a store binding are keyed pools the host starts
/// (`deploy::validate_store_bindings`; a child session declares no `sessions:`),
/// so each names a document of its own.
pub fn store_peer_pools(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<BTreeMap<String, KeyedPool>, crate::mesh::error::MeshError> {
    let mut pools = BTreeMap::new();
    for (peer, peer_entry) in store_peers(machine, deploy) {
        let Some(sessions) = &peer_entry.sessions else {
            continue;
        };
        let Some(model) = parse_machine_source(peer, peer_entry, deploy_dir, reading)? else {
            continue;
        };
        let followed = followed_entry_events(peer, deploy, deploy_dir, reading)?;
        let stored = stored_events(peer, deploy, deploy_dir, reading)?;
        let answered = super::readable::answered(deploy, peer);
        let pool =
            resolve_keyed_pool_following(peer, sessions, &model, &followed, &stored, &answered)?;
        pools.insert(peer.to_string(), pool);
    }
    Ok(pools)
}

/// Each machine `machine` is bound to over the store (`transport: store`, docs/adr/0182, D1),
/// with its entry, in the order of their names; none for a machine the deployment does not
/// declare.
fn store_peers<'d>(
    machine: &str,
    deploy: &'d DeployConfig,
) -> Vec<(&'d str, &'d crate::mesh::deploy::MachineConfig)> {
    let entry_of = |name: &str| deploy.topology.values().find_map(|d| d.machines.get(name));
    let Some(entry) = entry_of(machine) else {
        return Vec::new();
    };
    let mut peers: Vec<(&str, &crate::mesh::deploy::MachineConfig)> = entry
        .bindings
        .iter()
        .filter(|(_, binding)| binding.transport == "store")
        .filter_map(|(target, _)| Some((target.name(), entry_of(target.name())?)))
        .collect();
    peers.sort_unstable_by_key(|(name, _)| *name);
    peers
}

/// The events the machines bound to a machine over the store may send it ([`stored_events`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredEvents {
    /// Each event a document of theirs sends it by its name (`<send target="#machine">`), whose
    /// session its `key_from` names (docs/adr/0182, D2). A send to the origin of a session names
    /// the session itself.
    pub by_name: BTreeSet<String>,
    /// Each event they may send it at all, in whose data its `position_from` is read
    /// (docs/adr/0116, "Amendment of 2026-12-25"): those of [`Self::by_name`], those sent to the
    /// origin of one of its sessions, and those a `<send targetexpr>` that may name a machine
    /// sends, since an answer goes back to `_event.origin`.
    pub sent: BTreeSet<String>,
}

/// The events the machines bound to `machine` over the store may send it, read of their
/// documents. An event named by an `eventexpr` is not known here: the sender's pool holds it to
/// the key as it is sent. None for a machine bound over no store. Each such machine's document is
/// read as `reading` says ([`parse_machine_source`]).
pub fn stored_events(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<StoredEvents, TopologyError> {
    let to_it = |target: Option<TargetId>| target.is_some_and(|target| target.name() == machine);
    let mut events = StoredEvents::default();
    for (peer, entry) in store_peers(machine, deploy) {
        let Some(model) = parse_machine_source(peer, entry, deploy_dir, reading)? else {
            continue;
        };
        // Every send of the document, one inside an `<if>` or a `<foreach>` included.
        for (_, send) in model.sends() {
            if send.event.is_empty() {
                continue;
            }
            if to_it(TargetId::new(&send.target)) {
                events.by_name.insert(send.event.clone());
            }
            if to_it(addressed_target(&send.target))
                || crate::host_processor_analyzer::may_name_a_mesh_peer(send)
            {
                events.sent.insert(send.event.clone());
            }
        }
    }
    Ok(events)
}

/// The names `machine` follows (`follows:`), as its deployment entry writes
/// them; none for a machine the deployment does not declare.
fn followed_names<'d>(machine: &str, deploy: &'d DeployConfig) -> &'d [String] {
    deploy
        .topology
        .values()
        .find_map(|d| d.machines.get(machine))
        .map(|m| m.follows.as_slice())
        .unwrap_or_default()
}

/// The events of the entries of the observed streams `machine` follows
/// (`follows:` naming a stream of `streams:`, docs/adr/0114, D4 and D6): the
/// event of each schema such a stream names. No machine of the deployment
/// writes them: they come from outside it. Empty for a machine that follows
/// no observed stream.
pub fn observed_entry_events(
    machine: &str,
    deploy: &DeployConfig,
    deploy_dir: &Path,
) -> Result<BTreeSet<String>, TopologyError> {
    let mut events = BTreeSet::new();
    for followed in followed_names(machine, deploy) {
        if let Some(stream) = deploy.streams.get(followed) {
            events.extend(stream_entry_events(followed, stream, deploy_dir)?);
        }
    }
    Ok(events)
}

/// The event of each schema the observed stream `name` of `streams:` names
/// (docs/adr/0114, D6), each read relative to `deploy_dir`.
fn stream_entry_events(
    name: &str,
    stream: &crate::mesh::deploy::StreamConfig,
    deploy_dir: &Path,
) -> Result<BTreeSet<String>, TopologyError> {
    stream
        .schemas
        .iter()
        .map(|schema| stream_schema_event(name, schema, deploy_dir))
        .collect()
}

/// The event the schema document `schema` of the observed stream `stream`
/// declares, read relative to `deploy_dir`, or from the standard library where
/// it is one of it (docs/adr/0114, D6; docs/adr/0238, step 8).
fn stream_schema_event(
    stream: &str,
    schema: &str,
    deploy_dir: &Path,
) -> Result<String, TopologyError> {
    let path = crate::forge::stdlib::resolve(deploy_dir, schema);
    let label = path.display().to_string();
    let content = crate::forge::stdlib::read_to_string(&path).map_err(|e| {
        TopologyError::ReceiverSourceRead {
            machine: stream.to_string(),
            path: label.clone(),
            source: e,
        }
    })?;
    let refused = |reason: String| TopologyError::ReceiverSourceParse {
        machine: stream.to_string(),
        path: label.clone(),
        reason,
    };
    match crate::forge::parser::parse_forge(&content, crate::DocumentLabel::for_input_path(&label))
    {
        Ok(Some(crate::forge::model::ForgeDocument::EventSchema(schema))) => Ok(schema.event_name),
        Ok(_) => Err(refused(
            "it is no event schema (`sce:kind=\"event-schema\"`), and an entry of an observed \
             stream is a record of one"
                .to_string(),
        )),
        Err(e) => Err(refused(e.to_string())),
    }
}

/// Refuse `machine`, generated with its deployment entry `entry`, as
/// [`crate::mesh::error::CodegenError::JournalMismatch`] where its document and
/// its deployment disagree about its journal (docs/adr/0114, D1 and D4): it says
/// facts (`<send type="sce:journal">`) and the deployment keeps no journal of it
/// (`journal: true`), or the deployment keeps one and it says none; or a value
/// held to the journal's facts (`<data sce:from="journal">`) is written by a
/// transition on an event that is no entry the machine says or follows
/// (`followed`).
pub fn check_journal(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
    followed: &BTreeSet<String>,
) -> Result<(), crate::mesh::error::CodegenError> {
    let refuse = |reason: String| crate::mesh::error::CodegenError::JournalMismatch {
        machine: machine.to_string(),
        reason,
        at: None,
    };
    let said = crate::forge::journal::journal_events(model);
    let keeps = entry.is_some_and(|m| m.journal);
    match said.iter().next() {
        Some(event) if !keeps => {
            return Err(refuse(format!(
                "its document says facts of `{event}` into the journal (<send \
                 type=\"sce:journal\">), and the deployment keeps no journal of the machine: \
                 declare `journal: true` on its keyed pool"
            )))
        }
        None if keeps => {
            return Err(refuse(
                "the deployment keeps a journal of the machine (`journal: true`), and its \
                 document says no fact into it (<send type=\"sce:journal\">)"
                    .to_string(),
            ))
        }
        _ => {}
    }
    // docs/adr/0114, D4: a session keeps the position it took in of each journal
    // it follows in its checkpoint, which a session that ends takes with it: an
    // entry handed again after its end would start its key's session anew and
    // take effect twice. A follower's document runs while the journal does.
    if !followed.is_empty() {
        let mut finals: Vec<_> = model
            .states
            .values()
            .filter(|state| state.is_final && state.parent.is_none())
            .collect();
        finals.sort_by_key(|state| state.document_order);
        if let Some(state) = finals.first() {
            return Err(crate::mesh::error::CodegenError::JournalMismatch {
                machine: machine.to_string(),
                reason: format!(
                    "the machine follows journals, and its document ends in the top-level final \
                     state '{}', which takes the position each session took in of a journal \
                     with it, so an entry handed again after it would take effect twice",
                    state.id
                ),
                at: state.source_location.clone(),
            });
        }
    }
    // docs/adr/0114, D4: an entry the machine follows is read into the data its
    // event carries by its record's deterministic CBOR, so each one the document
    // imports has one. One it does not import is the keyed pool's to refuse.
    for event in followed {
        if let Some(Err(why)) = crate::forge::journal::entry_record(model, event) {
            return Err(refuse(format!(
                "the machine follows entries of `{event}`, whose record has no deterministic \
                 CBOR an entry is kept as (docs/adr/0101, section 2): {why}"
            )));
        }
    }
    let entries: BTreeSet<&str> = said
        .iter()
        .chain(followed.iter())
        .map(String::as_str)
        .collect();
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        for transition in &state.transitions {
            let Some(value) = crate::forge::journal::first_held_write(model, &transition.actions)
            else {
                continue;
            };
            if let Some(event) = transition
                .event
                .split_whitespace()
                .find(|event| !entries.contains(event))
            {
                // Placed on the transition, in the machine's document, as a
                // refusal of the document is.
                return Err(crate::mesh::error::CodegenError::JournalMismatch {
                    machine: machine.to_string(),
                    reason: format!(
                        "the transition of state '{}' on '{}' writes '{value}', a value held to \
                         the journal's facts, and `{event}` is the event of no entry the \
                         machine says or follows",
                        state.id,
                        transition.event.trim()
                    ),
                    at: transition.source_location.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Refuse `machine`'s reads of the event journal (`sce-host-journal-read`,
/// docs/adr/0114, D5) that its deployment entry `entry` does not let it make, as
/// [`crate::mesh::error::CodegenError::JournalReadRefused`], placed on the read's
/// `sce:journal` or `sce:stream`. A document reads only its own journal and
/// those it follows (Open question 1):
///
/// * `sce:journal` names the machine itself, which keeps a journal
///   (`journal: true`), or a machine of the deployment it follows;
/// * `sce:stream` names an observed stream of `streams:` it follows;
///
/// and the read's union holds a case of every schema the stream's facts are of:
/// the facts the machine itself or the followed machine says, or the schemas of
/// the observed stream, so no page holds a fact the machine could not read. A
/// followed machine's document is read as `reading` says
/// (`parse_machine_source`).
pub fn check_journal_reads(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<(), crate::mesh::error::MeshError> {
    let follows = |name: &str| entry.is_some_and(|m| m.follows.iter().any(|f| f == name));
    for read in crate::forge::journal::reads(model) {
        let refuse = |reason: String| crate::mesh::error::CodegenError::JournalReadRefused {
            machine: machine.to_string(),
            journal: read.stream.clone(),
            reason,
            at: read.at.clone(),
        };
        let stream = read.stream.as_str();
        let events: BTreeSet<String> = if read.observed {
            let Some(declared) = deploy.streams.get(stream).filter(|_| follows(stream)) else {
                return Err(refuse(format!(
                    "'{stream}' is no observed stream of `streams:` the machine follows \
                     (`follows:`), and a document reads only its own journal and those it follows"
                ))
                .into());
            };
            let mut events = BTreeSet::new();
            for schema in &declared.schemas {
                events.insert(stream_schema_event(stream, schema, deploy_dir)?);
            }
            events
        } else if stream == machine {
            if !entry.is_some_and(|m| m.journal) {
                return Err(refuse(
                    "the machine keeps no journal (`journal: true`), so its own has no entry to \
                     read"
                        .to_string(),
                )
                .into());
            }
            crate::forge::journal::journal_events(model)
        } else if follows(stream) && deploy.device_for_machine(stream).is_some() {
            load_machine_model(stream, deploy, deploy_dir, reading)?
                .map(|followed| crate::forge::journal::journal_events(&followed))
                .unwrap_or_default()
        } else {
            return Err(refuse(format!(
                "machine '{stream}' is neither this machine nor one it follows (`follows:`), and a \
                 document reads only its own journal and those it follows"
            ))
            .into());
        };
        if let Some(event) = events.iter().find(|event| !read.cases.contains(*event)) {
            return Err(refuse(format!(
                "the stream's facts of `{event}` are no case of the union the read names \
                 (`sce:entries`), so a page that holds one could not be read"
            ))
            .into());
        }
    }
    Ok(())
}

/// Refuse `machine`'s calls of an operation that pulls (docs/adr/0243, D2 and D4) that its
/// deployment does not let it make, as [`crate::mesh::error::CodegenError::JournalMismatch`]
/// placed on the call: the stream its `sce:observes` names must be a stream of `streams:` whose
/// `pull:` is this machine; the records its page may hold must be the stream's schemas, each
/// once, so every change it appends is a record of one of them and the stream holds no schema a
/// pull never writes; and each must mark the field its entry holds from
/// (`sce:valid-time="from"`), since a pulled change holds from the source's time of change and
/// never from the moment the pull recorded it. The schemas are read relative to `deploy_dir`.
pub fn check_pulls(
    machine: &str,
    model: &SCXMLModel,
    deploy: &DeployConfig,
    deploy_dir: &Path,
) -> Result<(), crate::mesh::error::MeshError> {
    for call in crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| info.seam_call.as_deref())
    {
        let Some(stream) = call.observes.as_deref() else {
            continue;
        };
        let refuse = |reason: String| crate::mesh::error::CodegenError::JournalMismatch {
            machine: machine.to_string(),
            reason,
            at: call.at.clone(),
        };
        let Some(declared) = deploy
            .streams
            .get(stream)
            .filter(|declared| declared.pull.as_deref() == Some(machine))
        else {
            return Err(refuse(format!(
                "the call of '{}.{}' appends its page to the observed stream '{stream}', and \
                 the deployment names no stream '{stream}' of `streams:` whose `pull:` is this \
                 machine, the one whose sessions may pull into it (docs/adr/0243, D2)",
                call.alias, call.operation
            ))
            .into());
        };
        let mut schemas = BTreeSet::new();
        for schema in &declared.schemas {
            schemas.insert(stream_schema_event(stream, schema, deploy_dir)?);
        }
        let paged: BTreeSet<String> = call.page.iter().map(|page| page.schema.clone()).collect();
        if let Some(event) = paged.difference(&schemas).next() {
            return Err(refuse(format!(
                "a change of the page of '{}.{}' may be a record of `{event}`, which is no \
                 schema of the stream '{stream}', so the pull would append an entry the stream \
                 holds no schema of (docs/adr/0243, D2)",
                call.alias, call.operation
            ))
            .into());
        }
        if let Some(event) = schemas.difference(&paged).next() {
            return Err(refuse(format!(
                "`{event}` is a schema of the stream '{stream}' of which no change of the page \
                 of '{}.{}' is a record, and the stream's schemas are the union of its page \
                 (docs/adr/0243, D2)",
                call.alias, call.operation
            ))
            .into());
        }
        if let Some(page) = call.page.iter().find(|page| page.valid_time.is_none()) {
            return Err(refuse(format!(
                "the schema of `{}`, a record of the page of '{}.{}', marks no field \
                 `sce:valid-time=\"from\"`, and an entry of a pulled stream holds from the \
                 source's time of change, never from the moment it was pulled (docs/adr/0243, D4)",
                page.schema, call.alias, call.operation
            ))
            .into());
        }
    }
    Ok(())
}

/// The observed stream `machine` is the `inbound` of (docs/adr/0238, step 8), whose entries its
/// sessions say (`<send type="sce:journal" sce:origin sce:version>`); `None` for a machine that is
/// no stream's and says no observation. Refused, as
/// [`crate::mesh::error::CodegenError::JournalMismatch`], where the document and the deployment
/// disagree: an observation of a machine that is no stream's `inbound`, which would have no stream
/// to be an entry of, and a stream whose `inbound` says none; a record that is no schema of the
/// stream, and a schema of the stream no observation is a record of, since this machine is the
/// stream's one writer; and a schema that marks no field its entry holds from
/// (`sce:valid-time="from"`), since an observation holds from the moment its thing changed and
/// never from the one it was recorded at. What the document says is refused on the send that says
/// it. The schemas are read relative to `deploy_dir`.
pub fn resolve_inbound(
    machine: &str,
    model: &SCXMLModel,
    deploy: &DeployConfig,
    deploy_dir: &Path,
) -> Result<Option<String>, crate::mesh::error::MeshError> {
    let refuse = |reason: String, at: Option<crate::forge::error::SourceLocation>| {
        crate::mesh::error::CodegenError::JournalMismatch {
            machine: machine.to_string(),
            reason,
            at,
        }
    };
    let said: Vec<&crate::model::Action> = model
        .sends()
        .into_iter()
        .map(|(_, send)| send)
        .filter(|send| crate::forge::journal::is_observation(send))
        .collect();
    let declared = deploy
        .streams
        .iter()
        .find(|(_, declared)| declared.inbound.as_deref() == Some(machine));
    let Some((stream, declared)) = declared else {
        return match said.first() {
            None => Ok(None),
            Some(send) => Err(refuse(
                format!(
                    "its document says an observation of `{}` (<send type=\"sce:journal\" \
                     sce:origin>), and the deployment names no stream of `streams:` whose \
                     `inbound:` is this machine, so the observation has no stream to be an entry \
                     of (docs/adr/0238, step 8)",
                    send.event
                ),
                send.source_location.clone(),
            )
            .into()),
        };
    };
    if said.is_empty() {
        return Err(refuse(
            format!(
                "the deployment names the machine the `inbound` of the observed stream \
                 '{stream}', and its document says no observation (<send type=\"sce:journal\" \
                 sce:origin>), so nothing would write the stream (docs/adr/0238, step 8)"
            ),
            None,
        )
        .into());
    }
    let schemas = stream_entry_events(stream, declared, deploy_dir)?;
    for send in &said {
        if !schemas.contains(&send.event) {
            return Err(refuse(
                format!(
                    "its document says an observation of `{}`, which is no schema of the stream \
                     '{stream}' the machine is the `inbound` of, so the stream would hold an \
                     entry it has no schema of (docs/adr/0238, step 8)",
                    send.event
                ),
                send.source_location.clone(),
            )
            .into());
        }
        if send.journal_valid_time.is_empty() {
            return Err(refuse(
                format!(
                    "the schema of `{}`, an observation the machine says, marks no field \
                     `sce:valid-time=\"from\"`, and an observation holds from the moment its \
                     thing changed, never from the one it was recorded at (docs/adr/0238, step 8)",
                    send.event
                ),
                send.source_location.clone(),
            )
            .into());
        }
    }
    if let Some(event) = schemas
        .iter()
        .find(|event| !said.iter().any(|send| send.event == **event))
    {
        return Err(refuse(
            format!(
                "`{event}` is a schema of the stream '{stream}' the machine is the `inbound` of, \
                 and its document says no observation of it, so the stream declares an entry \
                 nothing writes (docs/adr/0238, step 8)"
            ),
            None,
        )
        .into());
    }
    Ok(Some(stream.clone()))
}

/// Refuse a person `machine` says stands no more (`<send type="sce:revocation">`, docs/adr/0238,
/// step 8) where no write would end them, as [`crate::mesh::error::CodegenError::JournalMismatch`]
/// placed on the send: a machine that is no keyed pool (`sessions:`; `entry` is the machine's entry
/// of the deployment) has no write that keeps its state, which is what a revocation goes with.
pub fn check_revocations(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
) -> Result<(), crate::mesh::error::MeshError> {
    if entry.is_some_and(|m| m.sessions.is_some()) {
        return Ok(());
    }
    match crate::forge::revocation::first(model) {
        None => Ok(()),
        Some(send) => Err(crate::mesh::error::CodegenError::JournalMismatch {
            machine: machine.to_string(),
            reason: format!(
                "its document says that a person stands no more (<send type=\"{}\" \
                 event=\"{}\">), and the machine is no keyed pool (`sessions:`), whose write of a \
                 session is what ends them (docs/adr/0238, step 8)",
                crate::forge::revocation::SEND_TYPE,
                send.event
            ),
            at: send.source_location.clone(),
        }
        .into()),
    }
}

/// Refuse a state of `machine` whose `sce:takes` names a journal the machine does not follow
/// (docs/adr/0243, D5), as [`crate::mesh::error::CodegenError::JournalMismatch`] placed on the
/// state: the entries a configuration takes are those of a journal its pool reads, one of
/// `follows:` (`entry` is the machine's entry of the deployment), and a state that named another
/// would wait for entries no reader hands it.
pub fn check_takes(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
) -> Result<(), crate::mesh::error::MeshError> {
    let follows = |journal: &str| entry.is_some_and(|m| m.follows.iter().any(|f| f == journal));
    let mut states: Vec<&crate::model::State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        if let Some(journal) = state
            .takes
            .iter()
            .find(|journal| !follows(journal.as_str()))
        {
            return Err(crate::mesh::error::CodegenError::JournalMismatch {
                machine: machine.to_string(),
                reason: format!(
                    "the state '{}' takes the journal '{journal}' (`sce:takes`), which the \
                     machine does not follow (`follows:`), so no reader would hand it an entry \
                     of it (docs/adr/0243, D5)",
                    state.id
                ),
                at: state.source_location.clone(),
            }
            .into());
        }
    }
    Ok(())
}

/// Refuse a call of `machine` made for the entry of a journal (`sce:for`, docs/adr/0243, D6) that
/// its deployment gives no entry of, or whose entry would not stay the one the session took last
/// while the call runs, as [`crate::mesh::error::CodegenError::JournalMismatch`] placed on the
/// call: a journal the machine does not follow (`entry` is the machine's entry of the deployment),
/// one no state takes, whose entries the session is handed in every configuration (D5), and one a
/// state that can be active together with the calling state takes. So while a call runs no entry
/// of its journal is handed the session, and every start of it, a restore's as well, is made for
/// one entry.
pub fn check_carried(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
) -> Result<(), crate::mesh::error::MeshError> {
    let follows = |journal: &str| entry.is_some_and(|m| m.follows.iter().any(|f| f == journal));
    let tree = crate::bound_reading::Tree::of(model);
    let mut states: Vec<&crate::model::State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in &states {
        let calls = state.invokes.iter().filter_map(|invoke| match invoke {
            crate::model::Invoke::Unsupported(info) => info.seam_call.as_deref(),
            _ => None,
        });
        for call in calls {
            let Some(journal) = call.made_for.as_deref() else {
                continue;
            };
            let refuse = |reason: String| crate::mesh::error::CodegenError::JournalMismatch {
                machine: machine.to_string(),
                reason,
                at: call.at.clone(),
            };
            let named = format!("the call of '{}.{}'", call.alias, call.operation);
            if !follows(journal) {
                return Err(refuse(format!(
                    "{named} is made for the entry of the journal '{journal}' the session took \
                     last (`sce:for`), and the machine does not follow it (`follows:`), so it \
                     takes no entry of it (docs/adr/0243, D6)"
                ))
                .into());
            }
            let mut takers = states
                .iter()
                .filter(|taker| taker.takes.iter().any(|taken| taken == journal))
                .peekable();
            if takers.peek().is_none() {
                return Err(refuse(format!(
                    "{named} is made for the entry of the journal '{journal}' the session took \
                     last (`sce:for`), and no state takes the journal (`sce:takes`), so the \
                     session is handed its next entry while the call runs: name the journal on \
                     the state the session takes its entries in (docs/adr/0243, D5 and D6)"
                ))
                .into());
            }
            if let Some(taker) = takers.find(|taker| tree.coexist(&state.id, &taker.id)) {
                return Err(refuse(format!(
                    "{named} is made for the entry of the journal '{journal}' the session took \
                     last (`sce:for`), and the state '{}', which takes the journal \
                     (`sce:takes`), can be active together with the state '{}' that makes the \
                     call, so the session could be handed the next entry while the call runs \
                     (docs/adr/0243, D5 and D6)",
                    taker.id, state.id
                ))
                .into());
            }
        }
    }
    Ok(())
}

/// Refuse a machine whose document reads the position its session has taken in, `_x.position`
/// (docs/adr/0116, "Amendment of 2026-12-25", item 10), and whose sessions take in none, as
/// [`crate::mesh::error::CodegenError::JournalMismatch`]: a machine that follows no journal
/// (`entry` is its entry of the deployment), placed on the first read, and a child it starts
/// locally, at any depth, placed on the `<invoke>` that starts it, since the entries a session
/// takes in are handed to its own machine and no child of it. Either would read `0` for ever.
pub fn check_position(
    machine: &str,
    entry: Option<&crate::mesh::deploy::MachineConfig>,
    model: &SCXMLModel,
) -> Result<(), crate::mesh::error::MeshError> {
    let read = crate::forge::expr::SESSION_POSITION;
    if entry.is_none_or(|m| m.follows.is_empty()) {
        if let Some(at) = crate::forge::turn_sample::position_read(model) {
            return Err(crate::mesh::error::CodegenError::JournalMismatch {
                machine: machine.to_string(),
                reason: format!(
                    "its document reads `{read}`, the greatest position of the entries its \
                     session has taken in, and the machine follows no journal (`follows:`), so its \
                     session takes in none and the read is `0` for ever (docs/adr/0116, \
                     \"Amendment of 2026-12-25\")"
                ),
                at,
            }
            .into());
        }
    }
    if let Some(reading) = crate::forge::turn_sample::child_reading_position(model) {
        return Err(crate::mesh::error::CodegenError::JournalMismatch {
            machine: machine.to_string(),
            reason: format!(
                "the child '{}' it starts reads `{read}`, and the entries a session takes in are \
                 handed to its own machine and to no child of it, so the read is `0` for ever: \
                 hand the child the position by a `<param>` (docs/adr/0116, \"Amendment of \
                 2026-12-25\")",
                reading.child
            ),
            at: reading.at,
        }
        .into());
    }
    Ok(())
}

/// Strict event coverage check for a single sender: every `<send event="Y"/>`
/// to a static target must have a matching `<transition event="Y"/>` in the
/// receiver — with the §mesh-9.5 exemption that RpcReply events targeting a
/// receiver that declares `<invoke type="sce:mesh-rpc">` are consumed by the
/// correlation table before reaching SCXML, so the reply event name will
/// never appear on a literal transition and must not be flagged.
///
/// Sender-scoped by construction: only the sender's target_events are
/// iterated, so the cost is proportional to the sender's `<send>` count
/// regardless of how many other machines are in the deployment.
pub fn check_sender_event_coverage(
    sender_name: &str,
    summary: &SendActionSummary,
    receiver_models: &[(String, SCXMLModel)],
    deploy: &DeployConfig,
) -> Vec<EventCoverageWarning> {
    // Index the events each receiver takes once.
    let receiver_events: BTreeMap<&str, BTreeSet<String>> = receiver_models
        .iter()
        .map(|(name, m)| (name.as_str(), events_taken(name, m, deploy)))
        .collect();

    // Collect each receiver's §mesh-9.5 reply-event exemption set: for every
    // `<invoke type="sce:mesh-rpc">` the receiver hosts, the paired reply
    // event (derived via `CommunicationPattern::infer_reply_event`) is
    // delivered through InvokeCorrelation, not a literal transition.
    let receiver_rpc_replies: BTreeMap<&str, BTreeSet<String>> = receiver_models
        .iter()
        .map(|(name, m)| {
            let replies = m
                .states
                .values()
                .flat_map(|s| s.invokes.iter())
                .filter_map(|i| match i {
                    Invoke::MeshRpc(info) => Some(info),
                    _ => None,
                })
                .filter_map(|info| {
                    super::pattern::detect_pattern(&info.mesh_event)
                        .and_then(|p| p.infer_reply_event(&info.mesh_event))
                })
                .collect::<BTreeSet<String>>();
            (name.as_str(), replies)
        })
        .collect();

    let mut findings = Vec::new();
    for (target, event) in &summary.target_events {
        if event.is_empty() {
            continue; // content-only <send>; no event name to match
        }
        // SCE_MESH.md §mesh-13: subscribe and unsubscribe events are transport-
        // layer lifecycle actions consumed by the sender's own router, not
        // by the receiver engine. Skip coverage check for both patterns.
        if let Some(p) = super::pattern::detect_pattern(event) {
            if p == super::pattern::CommunicationPattern::Subscribe
                || p == super::pattern::CommunicationPattern::Unsubscribe
            {
                continue;
            }
        }
        let receiver_name = target.name();
        let rx_events = match receiver_events.get(receiver_name) {
            Some(s) => s,
            None => continue, // receiver model not supplied — out of scope
        };
        if let Some(rpc_replies) = receiver_rpc_replies.get(receiver_name) {
            if rpc_replies.contains(event) {
                continue; // §mesh-9.5 reply consumed by correlation, not SCXML
            }
        }
        if !event_matches_any(event, rx_events) {
            findings.push(EventCoverageWarning {
                sender: sender_name.to_string(),
                target: target.clone(),
                event: event.clone(),
            });
        }
    }

    // Mirror validate_event_coverage: only report for receivers that are
    // actually deployed. A supplied-but-undeployed receiver would indicate
    // an inconsistent caller, not a real runtime violation.
    findings.retain(|w| {
        let receiver = w.target.name();
        deploy
            .topology
            .values()
            .any(|d| d.machines.contains_key(receiver))
    });

    findings
}

// ── Keyed session pool (SCE_MESH.md section 14.4) ──────────────────────────

/// A machine's keyed pool as the build resolved it against the machine's
/// document: what a host core's peer table carries for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyedPool {
    /// Where a session's key is read: the field of a request's data
    /// (`key_from: data.<field>`), the client's name (`key_from: client`), or
    /// nowhere, for a pool that keeps one session (`key_from: none`,
    /// docs/adr/0114, D4).
    pub key_from: crate::mesh::deploy::SessionKeySource,
    /// The most bytes a key the pool reads can hold: the largest bound the
    /// key field's type states across the requests the machine serves,
    /// [`MAX_SESSION_KEY_BYTES`] for a client's name, or `0` for the empty
    /// key of a pool that keeps one session.
    ///
    /// [`MAX_SESSION_KEY_BYTES`]: crate::mesh::deploy::MAX_SESSION_KEY_BYTES
    pub max_key_bytes: u32,
    /// deploy.yaml's `sessions.idle_ms`.
    pub idle_ms: u64,
    /// deploy.yaml's `sessions.max_live`, its default applied.
    pub max_live: u32,
    /// deploy.yaml's `sessions.max_inbox`, its default applied.
    pub max_inbox: u32,
    /// deploy.yaml's `sessions.commit_delay_us`, `0` when the section sets none
    /// (docs/adr/0109, D15).
    pub commit_delay_us: u64,
    /// deploy.yaml's `follows:` (docs/adr/0114, D4): the journals the pool
    /// takes the entries of, by name, in the order written; empty for a pool
    /// that follows none.
    pub follows: Vec<String>,
    /// The record of each kind of entry those journals make, by the event its
    /// schema declares: what the pool reads an entry's data by.
    pub followed: Vec<FollowedRecord>,
    /// deploy.yaml's `sessions.position_from` (docs/adr/0116, D5): the field
    /// of a request's data that carries a position of the journals the pool
    /// follows, a `uint64` or an `optional<uint64>` in every request that
    /// declares it; `None` for a pool whose requests carry none.
    pub position_field: Option<String>,
    /// The observed stream the pool's sessions say the entries of, the one whose
    /// `inbound` is the machine (docs/adr/0238, step 8), as [`resolve_inbound`]
    /// held it to the document; `None` for a pool that says no observation.
    pub observes: Option<String>,
    /// Whether deploy.yaml's `sessions.tables` is `rows` (docs/adr/0249, D1): the machine is then
    /// generated to give its store the rows its runs moved
    /// ([`crate::model::SCXMLModel::tables_by_rows`]).
    pub tables_by_rows: bool,
}

/// One kind of entry a keyed pool follows (docs/adr/0114, D4): the event its
/// schema declares, and the description of its record
/// ([`crate::forge::payload_record::describe`]) the runtime's record codec reads
/// an entry of it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowedRecord {
    pub event: String,
    pub record: String,
}

/// `machine`'s `sessions:` section resolved against its document `model`
/// (SCE_MESH.md section 14.4, "Keyed session pool").
///
/// A pool keyed by `data.<field>` reads the key from what every request the
/// machine serves carries: each `service.request.*` its transitions name must
/// have an event schema the document imports, the schema must declare the
/// field, and the field must be a key: a text whose bound is at most
/// [`MAX_SESSION_KEY_BYTES`], or an integer, whose digits are the key. A field
/// a request may leave out, or whose value is a record, a list, a number with
/// a fraction or a flag, names no session, and is refused here rather than at
/// the first event that arrives
/// ([`DeployError::SessionKeyNotInRequest`]). A pool keyed by `client` reads
/// nothing of the document. A pool that keeps one session (`key_from: none`,
/// docs/adr/0114, D4) reads no key, so it holds no request or followed entry to
/// a field; it reads the records of the entries it follows, and the position
/// field of the requests it serves, as a pool keyed by a field does.
///
/// [`MAX_SESSION_KEY_BYTES`]: crate::mesh::deploy::MAX_SESSION_KEY_BYTES
/// [`DeployError::SessionKeyNotInRequest`]: crate::mesh::error::DeployError::SessionKeyNotInRequest
pub fn resolve_keyed_pool(
    machine: &str,
    sessions: &crate::mesh::deploy::SessionsConfig,
    model: &SCXMLModel,
) -> Result<KeyedPool, crate::mesh::error::DeployError> {
    resolve_keyed_pool_following(
        machine,
        sessions,
        model,
        &BTreeSet::new(),
        &StoredEvents::default(),
        &BTreeSet::new(),
    )
}

/// [`resolve_keyed_pool`] of a pool that also takes in the entries of the
/// journals it follows (`follows:`, docs/adr/0114, D4), whose events are
/// `followed`: each is delivered to the session the key field of its data
/// names, so each is held to what a request is, its schema one the document
/// imports and declaring the field as a key; or, in a pool that keeps one
/// session, to that session, its schema one the document imports. A pool that
/// follows a journal and serves no request is a view of what it follows.
///
/// `stored` are the events the machines bound to it over the store may send it
/// ([`stored_events`]). Those sent by its name are keyed the same way
/// (docs/adr/0182, D2), so they are held to the same; and the position field of
/// each is read as a request's is (docs/adr/0116, "Amendment of 2026-12-25"). A
/// pool served by such sends alone serves no request and follows nothing: a
/// command between two machines of one store is a send, and no request waits
/// there (docs/adr/0182, D5).
///
/// `answered` are the requests the host answers with a page of a view
/// ([`super::readable::answered`], docs/adr/0194, D7), which the document takes no
/// transition on: each is asked in a session, so it is keyed as a request the
/// machine serves is, and waits for a position as one does.
pub fn resolve_keyed_pool_following(
    machine: &str,
    sessions: &crate::mesh::deploy::SessionsConfig,
    model: &SCXMLModel,
    followed: &BTreeSet<String>,
    stored: &StoredEvents,
    answered: &BTreeSet<String>,
) -> Result<KeyedPool, crate::mesh::error::DeployError> {
    use super::pattern::CommunicationPattern;
    use crate::mesh::deploy::{SessionKeySource, MAX_SESSION_KEY_BYTES};
    use crate::mesh::error::{DeployError, SessionKeyFault};

    let source = sessions
        .key_source()
        .map_err(|reason| DeployError::InvalidSessions {
            machine: machine.to_string(),
            reason,
        })?;
    let position = sessions
        .position_field()
        .map_err(|reason| DeployError::InvalidSessions {
            machine: machine.to_string(),
            reason,
        })?;
    let tables_by_rows =
        keeps_tables_by_rows(sessions, model).map_err(|reason| DeployError::InvalidSessions {
            machine: machine.to_string(),
            reason,
        })?;
    let key_field = match source {
        // docs/adr/0116, D5: a position is one of the journals the pool follows, and a pool keyed
        // by its clients' names follows none (`validate_journal`).
        SessionKeySource::Client if position.is_some() => {
            return Err(DeployError::InvalidSessions {
                machine: machine.to_string(),
                reason: "`position_from` names where a request carries a position of the \
                         journals the pool follows, and a pool keyed by its clients' names \
                         follows none"
                    .to_string(),
            })
        }
        SessionKeySource::Client => {
            return Ok(KeyedPool {
                key_from: SessionKeySource::Client,
                max_key_bytes: MAX_SESSION_KEY_BYTES,
                idle_ms: sessions.idle_ms,
                max_live: sessions.max_live,
                max_inbox: sessions.max_inbox,
                commit_delay_us: sessions.commit_delay_us,
                follows: Vec::new(),
                followed: Vec::new(),
                position_field: None,
                observes: None,
                tables_by_rows,
            })
        }
        // docs/adr/0114, D4: every input of a pool that keeps one session is that session's, so no
        // field of a request or a followed entry is read as its key.
        SessionKeySource::One => None,
        SessionKeySource::Field(field) => Some(field),
    };
    // The requests the machine serves, each by its full name: a descriptor
    // that matches many (`service.request`, `service.request.*`) names no
    // one schema, and the requests it matches are named by their own
    // transitions or by none. docs/adr/0116, D5: their position field is read,
    // and not the followed entries', which a request carries no position of.
    let served: BTreeSet<String> = collect_transition_events(model)
        .into_iter()
        .filter(|event| {
            !event.contains('*')
                && CommunicationPattern::ServiceRequest
                    .match_suffix(event)
                    .is_some_and(|suffix| !suffix.is_empty())
        })
        .chain(answered.iter().cloned())
        .collect();
    let max_key_bytes = match &key_field {
        Some(field) => key_field_bytes(
            machine,
            field,
            served
                .iter()
                .chain(followed)
                .chain(&stored.by_name)
                .cloned()
                .collect(),
            model,
        )?,
        // The empty key, the one key of a pool that keeps one session.
        None => 0,
    };
    // docs/adr/0114, D4: each followed entry is read by its record, which
    // `check_journal` held to having a deterministic CBOR.
    let mut records = Vec::with_capacity(followed.len());
    for event in followed {
        match crate::forge::journal::entry_record(model, event) {
            Some(Ok(record)) => records.push(FollowedRecord {
                event: event.clone(),
                record,
            }),
            _ => {
                return Err(match &key_field {
                    Some(field) => DeployError::SessionKeyNotInRequest {
                        machine: machine.to_string(),
                        field: field.clone(),
                        fault: SessionKeyFault::NoSchema {
                            event: event.clone(),
                        },
                    },
                    None => DeployError::InvalidSessions {
                        machine: machine.to_string(),
                        reason: format!(
                            "`key_from` is `none`, and the machine follows entries of \
                             '{event}', which no event schema the document imports declares, so \
                             nothing says the record an entry of it is read by; import the \
                             entry's schema"
                        ),
                    },
                })
            }
        }
    }
    let position_field = position
        .map(|position| {
            let asked = served.union(&stored.sent).map(String::as_str);
            position_in_what_it_is_asked(machine, &position, asked, model).map(|()| position)
        })
        .transpose()?;
    Ok(KeyedPool {
        key_from: key_field.map_or(SessionKeySource::One, SessionKeySource::Field),
        max_key_bytes,
        idle_ms: sessions.idle_ms,
        max_live: sessions.max_live,
        max_inbox: sessions.max_inbox,
        commit_delay_us: sessions.commit_delay_us,
        follows: Vec::new(),
        followed: records,
        position_field,
        // `resolve_inbound` reads it, of the deployment and the document.
        observes: None,
        tables_by_rows,
    })
}

/// Whether `sessions` keeps the tables of the document `model` by their rows (docs/adr/0249, D1),
/// or why it says so of a document that has none (D8): its data model declares no variable of a
/// type, or it declares no map and no set.
fn keeps_tables_by_rows(
    sessions: &crate::mesh::deploy::SessionsConfig,
    model: &SCXMLModel,
) -> Result<bool, String> {
    match sessions.tables {
        None => Ok(false),
        Some(crate::mesh::deploy::SessionTables::Rows) => {
            if model.datamodel != crate::model::Datamodel::SceStatic {
                return Err(format!(
                    "`tables: rows` keeps the maps and sets of the machine by their rows, and its \
                     document's data model is '{}', which declares none; only a `sce-static` \
                     document has tables",
                    model.datamodel.as_str()
                ));
            }
            if model.row_tables().next().is_none() {
                let kept = if model.variables.iter().any(crate::model::Variable::is_table) {
                    " but one that holds a reference to a blob, which stays in the state \
                     (docs/adr/0153, D4)"
                } else {
                    ""
                };
                return Err(format!(
                    "`tables: rows` keeps the maps and sets of the machine by their rows, and its \
                     document declares no `map` and no `set` variable{kept}; take `tables:` away, \
                     and its sessions are kept whole"
                ));
            }
            Ok(true)
        }
    }
}

/// The most bytes the key field `field` of `machine`'s pool holds: the widest
/// of its types across `keyed`, the requests the machine serves, the entries it
/// follows and what is sent it by its name over the store, each of which
/// carries the field as a key. Refused, as
/// [`DeployError::SessionKeyNotInRequest`], when there is none of them, or one
/// has no schema the document imports, declares no such field, declares it as
/// no key, or as a text longer than [`MAX_SESSION_KEY_BYTES`].
///
/// [`DeployError::SessionKeyNotInRequest`]: crate::mesh::error::DeployError::SessionKeyNotInRequest
/// [`MAX_SESSION_KEY_BYTES`]: crate::mesh::deploy::MAX_SESSION_KEY_BYTES
fn key_field_bytes(
    machine: &str,
    field: &str,
    keyed: BTreeSet<String>,
    model: &SCXMLModel,
) -> Result<u32, crate::mesh::error::DeployError> {
    use crate::mesh::deploy::MAX_SESSION_KEY_BYTES;
    use crate::mesh::error::{DeployError, SessionKeyFault};
    let refuse = |fault: SessionKeyFault| DeployError::SessionKeyNotInRequest {
        machine: machine.to_string(),
        field: field.to_string(),
        fault,
    };
    if keyed.is_empty() {
        return Err(refuse(SessionKeyFault::NoRequest));
    }
    let mut max_key_bytes = 0;
    for event in keyed {
        let Some(schema) = model.imported_event_schemas.get(&event) else {
            return Err(refuse(SessionKeyFault::NoSchema { event }));
        };
        let Some(declared) = schema.fields.iter().find(|f| f.id == field) else {
            return Err(refuse(SessionKeyFault::NoField { event }));
        };
        let Some(bytes) = key_bytes(&declared.sce_type) else {
            return Err(refuse(SessionKeyFault::NotAKey {
                written_type: declared.sce_type.to_string(),
                event,
            }));
        };
        if bytes > MAX_SESSION_KEY_BYTES {
            return Err(refuse(SessionKeyFault::TooLong { event, max: bytes }));
        }
        max_key_bytes = max_key_bytes.max(bytes);
    }
    Ok(max_key_bytes)
}

/// Refuse, as [`DeployError::InvalidSessions`], the field `position` that
/// `sessions.position_from` names (docs/adr/0116, D5) unless one of `asked`, the
/// requests the machine serves and the events a machine bound to it over the
/// store may send it, declares it and every one that declares it holds a
/// position of a journal in it: a `uint64`, the type of every position, or an
/// `optional<uint64>` for one that may carry none. One that does not declare it
/// carries no position and waits for nothing.
///
/// [`DeployError::InvalidSessions`]: crate::mesh::error::DeployError::InvalidSessions
fn position_in_what_it_is_asked<'a>(
    machine: &str,
    position: &str,
    asked: impl Iterator<Item = &'a str>,
    model: &SCXMLModel,
) -> Result<(), crate::mesh::error::DeployError> {
    use crate::forge::model::SceType;
    use crate::forge::value_type::TypeOf;
    let refuse = |reason: String| crate::mesh::error::DeployError::InvalidSessions {
        machine: machine.to_string(),
        reason,
    };
    let mut declared_by = 0_usize;
    for event in asked {
        let Some(declared) = model
            .imported_event_schemas
            .get(event)
            .and_then(|schema| schema.fields.iter().find(|f| f.id == position))
        else {
            continue;
        };
        let holds_a_position = match &declared.sce_type {
            TypeOf::Scalar(SceType::Uint64) => true,
            TypeOf::Optional { elem } => matches!(**elem, TypeOf::Scalar(SceType::Uint64)),
            TypeOf::Scalar(_)
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::Bytes { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::List { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => false,
        };
        if !holds_a_position {
            return Err(refuse(format!(
                "`position_from` names the field '{position}', which '{event}' declares as \
                 `{}`, and a position of a journal is a `uint64` or an `optional<uint64>`",
                declared.sce_type
            )));
        }
        declared_by += 1;
    }
    if declared_by == 0 {
        return Err(refuse(format!(
            "`position_from` names the field '{position}', which no request the machine serves, \
             and no event a machine bound to it over the store sends it, declares, so nothing it is \
             sent carries a position"
        )));
    }
    Ok(())
}

/// The most bytes a key read from a value of `sce_type` holds: a text's
/// bound, or the digits of the widest integer of the type with its sign.
/// `None` for a type whose value is no key.
fn key_bytes(sce_type: &crate::forge::value_type::ValueType) -> Option<u32> {
    use crate::forge::model::SceType;
    use crate::forge::value_type::TypeOf;
    match sce_type {
        TypeOf::Text { max } | TypeOf::Regexp { max } => Some(max.max),
        TypeOf::Scalar(scalar) => match scalar {
            SceType::Uint8 => Some(3),
            SceType::Int8 => Some(4),
            SceType::Uint16 => Some(5),
            SceType::Int16 => Some(6),
            SceType::Uint32 => Some(10),
            SceType::Int32 => Some(11),
            SceType::Uint64 | SceType::Int64 => Some(20),
            SceType::Float32
            | SceType::Float64
            | SceType::Bool
            | SceType::String
            | SceType::Bytes
            | SceType::Enum(_) => None,
        },
        TypeOf::Bytes { .. }
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => None,
        TypeOf::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

// ── Child sessions (SCE_MESH.md §mesh-21.2, Child Sessions in Mesh) ────────

/// The `<invoke>` sites of `machine`'s document checked against the child
/// sessions the deploy names (docs/adr/0043, section 1), and then the sites of
/// each named child's document under the child's own name, down to the last
/// session that talks.
///
/// `sites` are the document's own ([`crate::host_processor_analyzer::child_mesh_sites`]);
/// a child's are what the parse read from the child's document. Refused, in
/// this order for each machine:
///
/// - an entry that names `machine` and an `<invoke>` its document does not
///   have ([`DeployError::ChildUnknownInvoke`], offering the document's ids);
/// - an entry that names a site whose id is not written
///   ([`DeployError::ChildGeneratedId`]);
/// - a site whose child talks to a peer, or starts one that does, that no
///   entry names ([`DeployError::ChildUndeclared`]).
///
/// A site that no entry names and whose child does not talk is a local child
/// as before, and one that only receives may be named: being sent to is
/// taking part.
///
/// [`DeployError::ChildUnknownInvoke`]: crate::mesh::error::DeployError::ChildUnknownInvoke
/// [`DeployError::ChildGeneratedId`]: crate::mesh::error::DeployError::ChildGeneratedId
/// [`DeployError::ChildUndeclared`]: crate::mesh::error::DeployError::ChildUndeclared
pub fn validate_child_session_sites(
    deploy: &DeployConfig,
    machine: &str,
    sites: &[crate::model::ChildMeshSite],
) -> Result<(), crate::mesh::error::DeployError> {
    use crate::mesh::error::DeployError;
    let named = deploy.children_of(machine);
    for (child, invoke) in &named {
        let Some(site) = sites.iter().find(|site| site.invoke_id == *invoke) else {
            return Err(DeployError::ChildUnknownInvoke {
                machine: (*child).to_string(),
                parent: machine.to_string(),
                invoke: (*invoke).to_string(),
                candidates: sites
                    .iter()
                    .filter(|site| site.literal_id)
                    .map(|site| site.invoke_id.clone())
                    .collect(),
            });
        };
        if !site.literal_id {
            return Err(DeployError::ChildGeneratedId {
                machine: (*child).to_string(),
                parent: machine.to_string(),
                invoke: (*invoke).to_string(),
            });
        }
    }
    for site in sites {
        match named.iter().find(|(_, invoke)| *invoke == site.invoke_id) {
            Some((child, _)) => validate_child_session_sites(deploy, child, &site.child.sites)?,
            None if site.child.needs_router() => {
                return Err(DeployError::ChildUndeclared {
                    parent: machine.to_string(),
                    invoke: site.invoke_id.clone(),
                });
            }
            None => {}
        }
    }
    Ok(())
}

// ── Circular dependency detection (SCE_MESH.md §mesh-7.7) ────────

/// A cycle in the machine-to-machine `<invoke>` graph.
///
/// Machines are listed in cycle order; the edge from the last back to
/// the first closes it. The first element is the lexicographically
/// smallest member, which is also the only machine whose compilation
/// reports this cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvokeWaitCycle {
    /// Cycle members in order, smallest first.
    pub machines: Vec<String>,
}

impl std::fmt::Display for InvokeWaitCycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "possible circular wait across mesh invokes: {} -> {}. \
             Each machine holds its invoking state until the next answers, \
             so if every leg is entered the ring cannot complete. This check \
             is conservative (SCE_MESH.md §7.7) — a timeout, a guard, or a \
             parallel region on any leg breaks the wait.",
            self.machines.join(" -> "),
            self.machines[0]
        )
    }
}

/// Statically-resolvable `<invoke>` targets of `model`, as deploy.yaml
/// machine names.
///
/// Only literal `#<machine>` targets participate. `Invoke::Hybrid` and
/// `MeshRpcTarget::SrcExpr` name their target through a datamodel
/// expression evaluated at invoke time, so no build-time analysis can
/// know where they point — skipping them is what keeps this check to
/// cycles it can actually see rather than cycles it guesses at. A
/// `#`-prefixed target that names no deploy.yaml machine is a plain
/// child SCXML document, not a mesh peer, and carries no cross-machine
/// wait.
pub fn static_invoke_targets(
    model: &SCXMLModel,
    self_name: &str,
    deploy: &DeployConfig,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            let literal = match invoke {
                Invoke::Scxml(info) => Some(info.src.as_str()),
                Invoke::MeshRpc(info) => info.target.src_literal(),
                Invoke::Hybrid(_) => None,
                // §scxml-6.4.1: no processor, so no `src` target to
                // resolve against the mesh topology.
                Invoke::Unsupported(_) => None,
            };
            let Some(target) = literal.and_then(|s| s.strip_prefix('#')) else {
                continue;
            };
            if target == self_name {
                continue;
            }
            if deploy.device_for_machine(target).is_some() {
                out.insert(target.to_string());
            }
        }
    }
    out
}

/// Upper bound on reported cycles per compiled machine. A deployment
/// that trips this is already past the point where more witnesses help,
/// and the caller says so rather than truncating in silence.
const MAX_REPORTED_CYCLES: usize = 16;

/// SCE_MESH.md §mesh-7.7 "Circular dependency detection": find rings in
/// the cross-machine `<invoke>` graph that `start` participates in.
///
/// `<send>` is not an edge here. A send is fire-and-forget, so a mutual
/// send pair (the normal shape of a request/response topology) is not a
/// wait and flagging it would make the check noise. `<invoke>` is the
/// construct that blocks: the invoking state stays active until the
/// child completes, so a ring of invokes is a ring of waits.
///
/// Only cycles whose lexicographically smallest member is `start` are
/// returned. Every machine in a deployment gets compiled, so without
/// that rule an N-machine ring would be reported N times; with it, each
/// ring is reported exactly once per build. The same rule prunes the
/// search — a path is abandoned as soon as it reaches a machine smaller
/// than `start`, because that ring belongs to the smaller machine.
pub fn detect_invoke_wait_cycles(
    start: &str,
    start_model: &SCXMLModel,
    deploy: &DeployConfig,
    deploy_dir: &Path,
    reading: &crate::DocumentReading<'_>,
) -> Result<(Vec<InvokeWaitCycle>, bool), TopologyError> {
    // SCE_MESH.md §mesh-7.7 row "Circular dependency detection": this is
    // the conservative over-approximation the section asks for. It errs
    // toward reporting — a ring whose legs all carry deadlines still
    // gets named — because the section's stated precision contract is
    // "may flag safe cycles but will not miss real issues", and the
    // build is only warned, never failed, on what it finds.
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    adjacency.insert(
        start.to_string(),
        static_invoke_targets(start_model, start, deploy),
    );

    // Adjacency is discovered lazily: only machines reachable from
    // `start` through invoke edges are read and parsed, so a deployment
    // whose machines never invoke each other costs nothing beyond the
    // start model's own scan.
    let mut frontier: Vec<String> = adjacency[start].iter().cloned().collect();
    while let Some(machine) = frontier.pop() {
        if adjacency.contains_key(&machine) {
            continue;
        }
        // A child session is started by its parent, not invoked as a peer:
        // it has no document of its own here and no edge out.
        let edges = match load_machine_model(&machine, deploy, deploy_dir, reading)? {
            Some(model) => static_invoke_targets(&model, &machine, deploy),
            None => BTreeSet::new(),
        };
        for next in &edges {
            if !adjacency.contains_key(next) {
                frontier.push(next.clone());
            }
        }
        adjacency.insert(machine, edges);
    }

    let mut cycles = Vec::new();
    let mut path = vec![start.to_string()];
    let truncated = collect_cycles_through(start, start, &adjacency, &mut path, &mut cycles);
    Ok((cycles, truncated))
}

/// Depth-first walk collecting simple cycles that return to `start`.
/// Returns true when [`MAX_REPORTED_CYCLES`] cut the search short.
fn collect_cycles_through(
    current: &str,
    start: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    path: &mut Vec<String>,
    out: &mut Vec<InvokeWaitCycle>,
) -> bool {
    let Some(edges) = adjacency.get(current) else {
        return false;
    };
    for next in edges {
        if out.len() >= MAX_REPORTED_CYCLES {
            return true;
        }
        if next == start {
            out.push(InvokeWaitCycle {
                machines: path.clone(),
            });
            continue;
        }
        // A ring through a machine smaller than `start` is that
        // machine's to report, so this path cannot produce a cycle
        // this call is allowed to emit.
        if next.as_str() < start {
            continue;
        }
        if path.iter().any(|m| m == next) {
            continue;
        }
        path.push(next.clone());
        let truncated = collect_cycles_through(next, start, adjacency, path, out);
        path.pop();
        if truncated {
            return true;
        }
    }
    false
}

// ── Subscription auto-symmetry (SCE_MESH.md §mesh-13) ────────────

/// A single auto-symmetry site: an `<onentry>` `<send event="event.subscribe.X">`
/// that qualifies for automatic `<onexit>` unsubscribe generation.
#[derive(Debug, Clone)]
pub struct AutoSubscription {
    /// State containing the qualifying `<onentry>` subscribe.
    pub state_id: String,
    /// Target of the subscribe send (e.g. `#bus`).
    pub target: TargetId,
    /// The original subscribe event name (`event.subscribe.X`).
    pub subscribe_event: String,
    /// The synthesized unsubscribe event name (`event.unsubscribe.X`).
    pub unsubscribe_event: String,
}

/// Lint notice emitted when a subscribe send does not qualify for
/// auto-symmetry. Not a build error — the document still compiles —
/// but subscription lifecycle becomes the author's responsibility.
#[derive(Debug, Clone)]
pub struct SubscriptionLintNotice {
    /// State containing the ineligible subscribe.
    pub state_id: String,
    /// The subscribe event name.
    pub event: String,
    /// Why auto-symmetry was suppressed.
    pub reason: SubscriptionLintReason,
}

/// Reason auto-symmetry was suppressed for a subscribe send.
#[derive(Debug, Clone)]
pub enum SubscriptionLintReason {
    /// The `<send>` is nested inside `<if>`, `<foreach>`, or other
    /// conditional/iterative executable content (not a direct child of
    /// `<onentry>`).
    NestedInConditional,
    /// The state's `<onexit>` already contains a manual
    /// `<send event="event.unsubscribe.X">` for the same topic.
    ManualUnsubscribePresent,
    /// Duplicate subscribe for the same event in the same `<onentry>` block.
    DuplicateSubscribe,
}

impl std::fmt::Display for SubscriptionLintNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reason = match &self.reason {
            SubscriptionLintReason::NestedInConditional => {
                "subscribe is nested inside <if>/<foreach> (not a direct child of <onentry>)"
            }
            SubscriptionLintReason::ManualUnsubscribePresent => {
                "state already has a manual <onexit> unsubscribe for the same event"
            }
            SubscriptionLintReason::DuplicateSubscribe => {
                "duplicate subscribe for the same event in the same <onentry> block"
            }
        };
        write!(
            f,
            "state '{}': <send event=\"{}\"> does not qualify for auto-symmetry \
             unsubscribe generation ({}). Write an explicit <onexit> unsubscribe \
             if subscription lifecycle management is intended.",
            self.state_id, self.event, reason
        )
    }
}

/// Detect subscribe sends eligible for auto-symmetry and inject
/// synthetic unsubscribe sends into the model's `<onexit>` blocks.
///
/// SCE_MESH.md §mesh-13 auto-symmetry rules:
///   1. Direct child of `<onentry>` (not nested in `<if>`, `<foreach>`)
///   2. No manual `<send event="event.unsubscribe.X">` in `<onexit>`
///   3. Not a duplicate subscribe in the same `<onentry>` block
///
/// Returns qualifying sites + lint notices for suppressed ones. The
/// model is mutated in place: synthetic `Action { action_type: "send",
/// event: "event.unsubscribe.X", target: ... }` entries are appended
/// to the state's first `on_exit_blocks` entry (created if absent).
///
/// Must be called BEFORE `collect_send_summary` so the synthetic
/// sends are visible to pattern detection and event coverage.
pub fn inject_auto_subscriptions(
    model: &mut crate::model::SCXMLModel,
) -> (Vec<AutoSubscription>, Vec<SubscriptionLintNotice>) {
    let mut sites = Vec::new();
    let mut notices = Vec::new();

    // Collect subscription candidates by scanning all states.
    // Two-pass: first collect (immutable read), then inject (mutable write).
    struct Candidate {
        state_id: String,
        target: TargetId,
        subscribe_event: String,
        unsubscribe_event: String,
    }
    let mut candidates: Vec<Candidate> = Vec::new();

    for (state_id, state) in &model.states {
        // Collect existing manual unsubscribe event names in onexit, one
        // under an `<if>` among them: its author ends the subscription.
        // Used to suppress auto-symmetry (rule 3: manual takes precedence).
        let mut manual_unsubscribes: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        for action in state.on_exit_blocks.iter().flatten() {
            action.walk(&mut |a| {
                if a.action_type == "send"
                    && super::pattern::detect_pattern(&a.event)
                        == Some(super::pattern::CommunicationPattern::Unsubscribe)
                {
                    manual_unsubscribes.insert(a.event.clone());
                }
            });
        }

        // Also scan nested actions for subscribe patterns that don't
        // qualify (for lint notices).
        let mut seen_subscribes_in_block: std::collections::HashSet<String> =
            std::collections::HashSet::new();

        for block in &state.on_entry_blocks {
            seen_subscribes_in_block.clear();

            // Scan nested actions for non-qualifying subscribe sends.
            for action in block {
                if action.action_type == "if" || action.action_type == "foreach" {
                    collect_nested_subscribe_notices(state_id, action, &mut notices);
                }
            }

            // Direct children: check eligibility.
            for action in block {
                if action.action_type != "send" {
                    continue;
                }
                if super::pattern::detect_pattern(&action.event)
                    != Some(super::pattern::CommunicationPattern::Subscribe)
                {
                    continue;
                }

                let Some(unsub_event) = super::pattern::subscribe_to_unsubscribe(&action.event)
                else {
                    continue;
                };

                // Rule 3: duplicate subscribe in same block
                if !seen_subscribes_in_block.insert(action.event.clone()) {
                    notices.push(SubscriptionLintNotice {
                        state_id: state_id.clone(),
                        event: action.event.clone(),
                        reason: SubscriptionLintReason::DuplicateSubscribe,
                    });
                    continue;
                }

                // Rule 2: manual unsubscribe already present
                if manual_unsubscribes.contains(&unsub_event) {
                    notices.push(SubscriptionLintNotice {
                        state_id: state_id.clone(),
                        event: action.event.clone(),
                        reason: SubscriptionLintReason::ManualUnsubscribePresent,
                    });
                    continue;
                }

                // Eligible — collect candidate.
                let Some(tid) = TargetId::new(&action.target) else {
                    continue;
                };
                candidates.push(Candidate {
                    state_id: state_id.clone(),
                    target: tid,
                    subscribe_event: action.event.clone(),
                    unsubscribe_event: unsub_event,
                });
            }
        }
    }

    // Inject synthetic unsubscribe sends into the model.
    for c in &candidates {
        let state = model
            .states
            .get_mut(&c.state_id)
            .expect("state must exist — collected from the same model");

        // Build synthetic send action.
        let unsub_action = crate::model::Action {
            action_type: "send".to_string(),
            event: c.unsubscribe_event.clone(),
            target: c.target.as_str().to_string(),
            ..crate::model::Action::default()
        };

        // Append to the first onexit block; create one if absent.
        if state.on_exit_blocks.is_empty() {
            state.on_exit_blocks.push(Vec::new());
        }
        state.on_exit_blocks[0].push(unsub_action);

        sites.push(AutoSubscription {
            state_id: c.state_id.clone(),
            target: c.target.clone(),
            subscribe_event: c.subscribe_event.clone(),
            unsubscribe_event: c.unsubscribe_event.clone(),
        });
    }

    (sites, notices)
}

/// Recursively scan nested actions (inside `<if>`, `<foreach>`) for
/// subscribe sends and emit lint notices for each.
fn collect_nested_subscribe_notices(
    state_id: &str,
    action: &crate::model::Action,
    notices: &mut Vec<SubscriptionLintNotice>,
) {
    // Flat list of all action sequences inside this conditional/iterative,
    // as `Action::nested_blocks` defines them — `<if>`'s branches and
    // `<foreach>`'s body, in document order.
    let sequences: Vec<&[crate::model::Action]> = action
        .nested_blocks()
        .into_iter()
        .map(|block| block.actions)
        .collect();

    for seq in sequences {
        for a in seq {
            if a.action_type == "send"
                && super::pattern::detect_pattern(&a.event)
                    == Some(super::pattern::CommunicationPattern::Subscribe)
            {
                notices.push(SubscriptionLintNotice {
                    state_id: state_id.to_string(),
                    event: a.event.clone(),
                    reason: SubscriptionLintReason::NestedInConditional,
                });
            }
            if a.action_type == "if" || a.action_type == "foreach" {
                collect_nested_subscribe_notices(state_id, a, notices);
            }
        }
    }
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::deploy::parse_deploy_str;
    use crate::mesh::error::OneWayBinding;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Scratch directory with RAII cleanup. The dir is created on construction
    /// and removed on drop so /tmp doesn't accumulate `sce_mesh_topology_*`
    /// entries across test runs. `Deref<Target = Path>` lets callers use it
    /// transparently with `fs::write(dir.join(...), ...)` etc.
    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "sce_mesh_topology_{}_{}_{}",
                label,
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl std::ops::Deref for TempDir {
        type Target = std::path::Path;
        fn deref(&self) -> &std::path::Path {
            &self.0
        }
    }

    const BRAKE_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="brake" initial="idle">
    <state id="idle">
        <transition event="brake.press" target="braking"/>
    </state>
    <state id="braking">
        <onentry>
            <send target="#motor" event="brake.activate"/>
        </onentry>
        <transition event="brake.release" target="idle"/>
    </state>
</scxml>"##;

    const BRAKE_BAD_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="brake" initial="idle">
    <state id="idle">
        <transition event="brake.press" target="braking"/>
    </state>
    <state id="braking">
        <onentry>
            <send target="#motor" event="brake.typo"/>
        </onentry>
    </state>
</scxml>"##;

    const MOTOR_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="motor" initial="running">
    <state id="running">
        <transition event="brake.activate" target="stopped"/>
    </state>
    <state id="stopped"/>
</scxml>"##;

    fn parse_model(content: &str, name: &str) -> SCXMLModel {
        let mut p = crate::parser::SCXMLParser::new();
        p.parse_string(content, name).expect("parse")
    }

    fn summary_for(model: &SCXMLModel) -> SendActionSummary {
        collect_send_summary(model)
    }

    fn resolved_motor_target() -> Vec<ResolvedTarget> {
        // Non-someip target — `TransportState::Local` carries no
        // SOME/IP fields, so impossible-state probing is unrepresentable.
        vec![ResolvedTarget {
            target: TargetId::new("#motor").unwrap(),
            events: vec!["brake.activate".to_string()],
            event_patterns: Vec::new(),
            subscription_events: Vec::new(),
            state: TransportState::Local,
            invoke_sites: Vec::new(),
            ordering: crate::mesh::deploy::OrderingRequirement::None,
            causal: None,
            responders: Responders::Machines(vec!["motor".to_string()]),
            deadline_ms: None,
            retry: None,
            auth: None,
            pool_plan: None,
        }]
    }

    // ── load_receiver_models: happy path ─────────────────────

    #[test]
    fn load_receiver_models_reads_source() {
        let dir = TempDir::new("happy");
        fs::write(dir.join("motor.scxml"), MOTOR_SCXML).unwrap();
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let loaded = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .expect("load");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, "motor");
        assert!(!loaded[0].1.states.is_empty());
    }

    #[test]
    fn a_receiver_the_run_holds_is_read_from_where_it_is_held() {
        // The run wrote the receiver's document into memory (a `--plan` run)
        // and not to the deploy's folder, where nothing is.
        let dir = TempDir::new("held");
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let held = [(dir.join("motor.scxml"), MOTOR_SCXML.to_string())];

        let resolved = resolved_motor_target();
        let loaded = crate::confine::with_documents(held, || {
            load_receiver_models(
                &resolved,
                &deploy,
                &dir,
                "brake",
                &crate::DocumentReading::default(),
            )
        })
        .expect("the held receiver is read");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, "motor");
        assert!(loaded[0].1.states.contains_key("stopped"));
    }

    /// An enum the geared motor's document imports from beside it.
    const GEAR_ENUM: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="gear" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

    /// The motor, holding a value of the enum it imports from its own
    /// directory.
    const GEARED_MOTOR_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" name="motor" initial="running">
    <sce:import kind="enum" src="gear.scxml" as="Gear"/>
    <datamodel>
        <data id="gear" sce:type="enum:Gear" expr="Gear.low"/>
    </datamodel>
    <state id="running">
        <transition event="brake.activate" target="stopped"/>
    </state>
    <state id="stopped"/>
</scxml>"##;

    /// A receiver's document is read by its path: the enum it imports from its
    /// own directory, which is not the deploy file's, resolves, and the value
    /// it holds of it is read. Red if the document is parsed as a string with
    /// no place on disk, where the enum is declared by no document.
    #[test]
    fn a_receiver_s_imports_resolve_from_its_own_directory() {
        let dir = TempDir::new("own_dir");
        fs::create_dir_all(dir.join("motor")).unwrap();
        fs::write(dir.join("motor/gear.scxml"), GEAR_ENUM).unwrap();
        fs::write(dir.join("motor/motor.scxml"), GEARED_MOTOR_SCXML).unwrap();
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor/motor.scxml }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let loaded = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .unwrap_or_else(|refusal| panic!("the receiver's import resolves: {refusal}"));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, "motor");
        assert!(loaded[0].1.states.contains_key("stopped"));
    }

    /// A receiver the run holds (a member of the set it compiles) is the model
    /// it holds, found under another spelling of its path, and its file is not
    /// parsed again: the file here is no document at all. Red if the loader
    /// parses the file whatever the run holds.
    #[test]
    fn a_receiver_the_run_holds_is_the_model_it_holds() {
        let dir = TempDir::new("held_model");
        fs::write(dir.join("motor.scxml"), "<<<not-xml>>>").unwrap();
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: ./motor.scxml }
"##,
        )
        .unwrap();
        let held = [(dir.join("motor.scxml"), parse_model(MOTOR_SCXML, "motor"))];
        let reading = crate::DocumentReading {
            held: &held,
            ..Default::default()
        };

        let resolved = resolved_motor_target();
        let loaded = load_receiver_models(&resolved, &deploy, &dir, "brake", &reading)
            .unwrap_or_else(|refusal| panic!("the held receiver is read: {refusal}"));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].0, "motor");
        assert!(loaded[0].1.states.contains_key("stopped"));
    }

    // ── ReceiverNotDeclared ──────────────────────────────────

    #[test]
    fn receiver_not_declared_errors() {
        let dir = TempDir::new("notdecl");
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let err = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .unwrap_err();
        match err {
            TopologyError::ReceiverNotDeclared {
                sender,
                target,
                receiver,
            } => {
                assert_eq!(sender, "brake");
                assert_eq!(target, "#motor");
                assert_eq!(receiver, "motor");
            }
            other => panic!("expected ReceiverNotDeclared, got {other:?}"),
        }
    }

    // ── ReceiverSourceRead (missing file) ────────────────────

    #[test]
    fn receiver_source_missing_file_errors() {
        let dir = TempDir::new("missingfile");
        // Note: motor.scxml is NOT written to scratch dir.
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let err = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .unwrap_err();
        match err {
            TopologyError::ReceiverSourceRead { machine, path, .. } => {
                assert_eq!(machine, "motor");
                assert!(path.ends_with("motor.scxml"), "path was {path}");
            }
            other => panic!("expected ReceiverSourceRead, got {other:?}"),
        }
    }

    // ── ReceiverSourceParse (bad XML) ────────────────────────

    #[test]
    fn receiver_source_bad_xml_errors() {
        let dir = TempDir::new("badxml");
        fs::write(dir.join("motor.scxml"), "<<<not-xml>>>").unwrap();
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let err = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .unwrap_err();
        match err {
            TopologyError::ReceiverSourceParse { machine, .. } => {
                assert_eq!(machine, "motor");
            }
            other => panic!("expected ReceiverSourceParse, got {other:?}"),
        }
    }

    // ── AbsoluteSourcePath ───────────────────────────────────

    #[test]
    fn absolute_source_path_rejected() {
        let dir = TempDir::new("absolute");
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: /etc/motor.scxml }
"##,
        )
        .unwrap();

        let resolved = resolved_motor_target();
        let err = load_receiver_models(
            &resolved,
            &deploy,
            &dir,
            "brake",
            &crate::DocumentReading::default(),
        )
        .unwrap_err();
        match err {
            TopologyError::AbsoluteSourcePath { machine, path } => {
                assert_eq!(machine, "motor");
                assert_eq!(path, "/etc/motor.scxml");
            }
            other => panic!("expected AbsoluteSourcePath, got {other:?}"),
        }
    }

    // ── check_sender_event_coverage: positive + negative ─────

    #[test]
    fn check_sender_event_coverage_ok_when_matched() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let brake = parse_model(BRAKE_SCXML, "brake");
        let motor = parse_model(MOTOR_SCXML, "motor");
        let receivers = vec![("motor".to_string(), motor)];

        let summary = summary_for(&brake);
        let findings = check_sender_event_coverage("brake", &summary, &receivers, &deploy);
        assert!(
            findings.is_empty(),
            "expected no findings, got {findings:?}"
        );
    }

    #[test]
    fn check_sender_event_coverage_exempts_mesh_rpc_reply() {
        // §mesh-9.5 scenario: brake hosts <invoke type="sce:mesh-rpc"> with
        // mesh_event="service.request.compute_force"; motor replies with
        // "service.response.compute_force" targeting #brake. Brake has NO
        // literal transition for the reply event (it rides the correlation
        // table), so the coverage check must exempt it.
        const BRAKE_INVOKE_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" name="brake" initial="idle">
    <state id="idle">
        <transition event="go" target="computing"/>
    </state>
    <state id="computing">
        <invoke type="sce:mesh-rpc" src="#motor">
            <param name="_mesh_event" expr="'service.request.compute_force'"/>
        </invoke>
        <transition event="done.invoke.*" target="ok"/>
    </state>
    <final id="ok"/>
</scxml>"##;
        const MOTOR_REPLIES_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="motor" initial="ready">
    <state id="ready">
        <transition event="service.request.compute_force" target="replying"/>
    </state>
    <state id="replying">
        <onentry>
            <send target="#brake" event="service.response.compute_force"/>
        </onentry>
    </state>
</scxml>"##;
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml, bindings: { "#brake": { transport: local } } }
"##,
        )
        .unwrap();
        let motor = parse_model(MOTOR_REPLIES_SCXML, "motor");
        let brake = parse_model(BRAKE_INVOKE_SCXML, "brake");
        let receivers = vec![("brake".to_string(), brake)];

        let summary = summary_for(&motor);
        let findings = check_sender_event_coverage("motor", &summary, &receivers, &deploy);
        assert!(
            findings.is_empty(),
            "expected RpcReply exemption, got {findings:?}"
        );
    }

    #[test]
    fn check_sender_event_coverage_reports_mismatch() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let brake = parse_model(BRAKE_BAD_SCXML, "brake");
        let motor = parse_model(MOTOR_SCXML, "motor");
        let receivers = vec![("motor".to_string(), motor)];

        let summary = summary_for(&brake);
        let findings = check_sender_event_coverage("brake", &summary, &receivers, &deploy);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].event, "brake.typo");
        assert_eq!(findings[0].target, "#motor");
        assert_eq!(findings[0].sender, "brake");
    }

    /// A sender with a written send the receiver does not cover, beside a
    /// `<send targetexpr>` of an event the receiver does cover.
    const BRAKE_BAD_WITH_TARGETEXPR_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" name="brake" initial="idle">
    <state id="idle">
        <transition event="brake.press" target="braking"/>
    </state>
    <state id="braking">
        <onentry>
            <send target="#motor" event="brake.typo"/>
            <send targetexpr="'#motor'" event="brake.activate"/>
        </onentry>
    </state>
</scxml>"##;

    /// The spread gives every binding a route, and must not stand in for the
    /// written `(target, event)` pairs event coverage judges: a typo in a
    /// written send is still reported beside a `targetexpr` to the same peer.
    #[test]
    fn a_targetexpr_send_does_not_mask_a_written_coverage_failure() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let brake = parse_model(BRAKE_BAD_WITH_TARGETEXPR_SCXML, "brake");
        let motor = parse_model(MOTOR_SCXML, "motor");
        let receivers = vec![("motor".to_string(), motor)];

        let summary = summary_for(&brake);
        assert_eq!(
            summary.targetexpr_events,
            vec![Some("brake.activate".to_string())],
            "the targetexpr send is spread"
        );
        let findings = check_sender_event_coverage("brake", &summary, &receivers, &deploy);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].event, "brake.typo");
        assert_eq!(findings[0].target, "#motor");
    }

    /// One `<send targetexpr>` of each shape the router distinguishes.
    const TARGETEXPR_SHAPES_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" name="sender" initial="s">
    <state id="s">
        <onentry>
            <send targetexpr="'#peer'" event="service.response.ping"/>
            <send targetexpr="'#peer'" eventexpr="'service.response.pong'"/>
            <send targetexpr="'#peer'" typeexpr="'http://www.w3.org/TR/scxml/#SCXMLEventProcessor'" event="app.note"/>
        </onentry>
    </state>
</scxml>"##;

    /// The predicate is the host routers' `may_name_a_mesh_peer`, and each
    /// answer is kept apart: a written event is spread with its pattern, an
    /// `eventexpr` is spread with none, and a `typeexpr` is not spread.
    #[test]
    fn targetexpr_sends_are_classified_by_what_the_router_can_settle() {
        let summary = summary_for(&parse_model(TARGETEXPR_SHAPES_SCXML, "sender"));
        let reaches: Vec<&DynamicTargetReach> =
            summary.dynamic_sends.iter().map(|s| &s.reach).collect();
        assert_eq!(
            reaches,
            vec![
                &DynamicTargetReach::DeclaredBindings,
                &DynamicTargetReach::PatternUnknown,
                &DynamicTargetReach::NotRouted,
            ]
        );
        assert_eq!(
            summary.targetexpr_events,
            vec![Some("service.response.ping".to_string()), None]
        );
        let warned: Vec<bool> = summary
            .dynamic_sends
            .iter()
            .map(DynamicTargetSend::is_warning)
            .collect();
        assert_eq!(warned, vec![false, true, true]);
    }

    /// The peers of [`TARGETEXPR_SHAPES_SCXML`]'s machine, bound to `#phone` by
    /// `binding`, where `phone`'s entry is `phone`.
    fn reached_at_run_time(
        binding: &str,
        phone: &str,
    ) -> Result<Vec<ResolvedTarget>, TopologyError> {
        let deploy = parse_deploy_str(&format!(
            r##"version: "1.0"
topology:
  cloud:
    machines:
      sender: {{ source: sender.scxml, bindings: {{ "#phone": {binding} }} }}
      phone: {phone}
"##
        ))
        .unwrap();
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&parse_model(TARGETEXPR_SHAPES_SCXML, "sender")),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &super::super::external::ExternalResolution::default(),
        )
        .map(|resolution| resolution.targets)
    }

    /// A binding the document reaches only by a `targetexpr`, as it reaches
    /// every open machine's, is held to its transport's fields as one a written
    /// target reaches is. Red if only written targets are judged: the arm that
    /// reads the binding then panics on what nothing proved.
    #[test]
    fn a_binding_reached_only_at_run_time_is_held_to_its_fields() {
        let refused = reached_at_run_time(
            r#"{ transport: https, listen: "127.0.0.1:9443" }"#,
            "{ source: phone.scxml }",
        );
        assert!(
            matches!(
                refused,
                Err(TopologyError::BindingWithoutAuthenticator { .. })
            ),
            "{refused:?}"
        );
    }

    /// docs/adr/0113, D3: a request to an open machine is answered by the
    /// instance it was sent to, and to any other by the machines the binding
    /// declares. Red if an open machine keeps a list of names.
    #[test]
    fn the_responder_of_an_open_machine_is_the_instance_itself() {
        let https = r#"{ transport: https, listen: "127.0.0.1:9443", authenticator: install }"#;
        let responders = |phone: &str| -> Vec<Responders> {
            reached_at_run_time(https, phone)
                .expect("a valid binding")
                .into_iter()
                .map(|target| target.responders)
                .collect()
        };
        assert_eq!(
            responders(
                "{ source: phone.scxml, instances: open, members: { lease_ms: 60000, \
                 provisional_ms: 1000, max_instances: 4 } }"
            ),
            vec![Responders::Instance]
        );
        assert_eq!(
            responders("{ source: phone.scxml }"),
            vec![Responders::Machines(vec!["phone".to_string()])]
        );
    }

    /// docs/adr/0117, D4: the binding of an open machine under `key` reads its
    /// freshness step as written; a binding of a machine that runs once naming
    /// one is refused, since no client of it signs a value. Red if
    /// `validate_fresh_steps` takes the key off an open machine's binding.
    #[test]
    fn a_freshness_step_is_read_on_the_binding_of_an_open_machine_alone() {
        let https = r#"{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000 }"#;
        let open = reached_at_run_time(
            https,
            "{ source: phone.scxml, instances: open, members: { lease_ms: 60000, \
             provisional_ms: 1000, max_instances: 4 } }",
        )
        .expect("an open machine's binding");
        assert!(
            matches!(
                &open[0].state,
                TransportState::Https {
                    fresh_ms: Some(60_000),
                    ..
                }
            ),
            "{:?}",
            open[0].state
        );
        match reached_at_run_time(https, "{ source: phone.scxml }") {
            Err(TopologyError::InvalidBindingField { field, reason, .. }) => {
                assert_eq!(field, "fresh_ms");
                assert!(reason.contains("runs once"), "{reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    /// A deployment whose server `rooms` is bound to the open machine `phone`, each of whose
    /// instances joins `person` (docs/adr/0116, the amendment of 2026-12-27): with a proof of
    /// one, with it or for nobody, or, unsaid, under an authenticator that proves none.
    fn served_to(person: Option<&str>) -> DeployConfig {
        let proved = person.map(|proof| {
            (
                format!(", person: {{ login_ms: 1000, proof: {proof} }}"),
                "authenticator: key, sign: rooms-key, fresh_ms: 60000",
                "authenticator: key, verify: rooms",
            )
        });
        let (person, listening, dialing) = proved.unwrap_or((
            String::new(),
            "authenticator: install",
            "authenticator: install",
        ));
        let pins = if person.is_empty() {
            ""
        } else {
            "        key_pins: first_use\n"
        };
        parse_deploy_str(&format!(
            r##"version: "1.0"
topology:
  host:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: client, idle_ms: 60000 }}
        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", {listening}, receipt: durable }}
    servers:
      desk:
        machines: [rooms]
        lease: {{ ttl_ms: 15000, renew_every_ms: 5000 }}
        store: clear
        stop_within_ms: 20000
{pins}  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4{person} }}
        persistence: checkpoint
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", {dialing}, receipt: durable }}
"##
        ))
        .expect("a served open machine")
    }

    /// `rooms` as a `sce-static` document of `data` whose one transition runs `body`.
    fn rooms_document(data: &str, body: &str) -> SCXMLModel {
        parse_model(
            &format!(
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     version="1.0" name="rooms" initial="lobby" datamodel="sce-static">
                 <datamodel>{data}</datamodel>
                 <state id="lobby"><transition event="enter">{body}</transition></state>
               </scxml>"##
            ),
            "rooms",
        )
    }

    /// docs/adr/0116, the amendment of 2026-12-28: where the instances of an open machine act for
    /// persons, a document may write the address of none of them but as it stands for nobody, and
    /// not that where each joins with a proof; in an entry of `sce:targets` as in a `target`. An
    /// open machine of no persons is reached by its instance's plain address as before. Red if the
    /// refusal reads the machine's name alone, or asks every open machine for whom.
    #[test]
    fn a_literal_address_of_an_instance_says_whom_it_is_for() {
        let sent = |target: &str| {
            rooms_document("", &format!(r##"<send target="{target}" event="pong"/>"##))
        };
        let listed = |target: &str| {
            rooms_document(
                r##"<data id="to" sce:type="string[104]" expr="''"/>"##,
                &format!(
                    r##"<send targetexpr="to" sce:targets="mesh://phone/{{instance}} {target}" event="pong"/>"##
                ),
            )
        };
        const PLAIN: &str = "mesh://phone/a1";
        const TAGGED: &str = "mesh://phone/a1;for=AAECAwQFBgcICQoLDA0ODw";
        const NOBODY: &str = "mesh://phone/a1;for=nobody";
        for (person, address, taken) in [
            (Some("accepted"), PLAIN, false),
            (Some("accepted"), TAGGED, false),
            (Some("accepted"), NOBODY, true),
            (Some("required"), PLAIN, false),
            (Some("required"), TAGGED, false),
            (Some("required"), NOBODY, false),
            (None, PLAIN, true),
        ] {
            let deploy = served_to(person);
            for (model, written) in [
                (sent(address), format!("<send target=\"{address}\">")),
                (listed(address), format!("<send sce:targets=\"{address}\">")),
            ] {
                let judged = refuse_literal_open_targets(&model, &deploy, "rooms");
                if taken {
                    judged.unwrap_or_else(|e| panic!("{person:?} {written}: {e}"));
                    continue;
                }
                match judged {
                    Err(TopologyError::InstanceNamedLiterally {
                        machine,
                        state,
                        address: named,
                        written: at,
                        required,
                    }) => {
                        assert_eq!(
                            (machine.as_str(), state.as_str(), named.as_str()),
                            ("rooms", "lobby", address)
                        );
                        assert_eq!(at, written);
                        assert_eq!(required, person == Some("required"), "{written}");
                    }
                    other => panic!("{person:?} {written}: {other:?}"),
                }
            }
        }
    }

    /// docs/adr/0116, the amendment of 2026-12-28: a place a document keeps a text of the origin
    /// in holds the longest address an instance that acts for a person may have, 99 bytes and the
    /// machine's name, or the machine is refused with the bound it needs. A place long enough, a
    /// text of no origin and an open machine of no persons are taken. Red if a statement that
    /// stores is not read, if the length is not the longest, or if the refusal is asked where no
    /// address says for whom.
    #[test]
    fn a_place_too_short_for_the_address_of_an_instance_is_refused() {
        let data = r##"
            <data id="placer" sce:type="string[103]" expr="''"/>
            <data id="held" sce:type="string[104]" expr="''"/>
            <data id="maybe" sce:type="optional&lt;string[96]&gt;" expr="null"/>
            <data id="kept" sce:type="list&lt;string[96]&gt;[4]"/>
            <data id="by" sce:type="map&lt;string[96], string[90]&gt;[4]"/>"##;
        let found = |person: Option<&str>, body: &str| match refuse_short_origins(
            &rooms_document(data, body),
            &served_to(person),
            "rooms",
        ) {
            Ok(()) => None,
            Err(TopologyError::OriginPastBound {
                machine,
                open,
                store,
            }) => {
                assert_eq!((machine.as_str(), open.as_str()), ("rooms", "phone"));
                assert_eq!(store.state, "lobby");
                Some((store.statement, store.holds, store.needs))
            }
            Err(other) => panic!("refused by another: {other}"),
        };
        for (body, statement, holds, needs) in [
            (
                r##"<assign location="placer" expr="_event.origin"/>"##,
                r##"<assign location="placer">"##,
                103,
                104,
            ),
            (
                r##"<if cond="placer === ''"><assign location="maybe" expr="_event.origin"/></if>"##,
                r##"<assign location="maybe">"##,
                96,
                104,
            ),
            (
                r##"<assign location="held" expr="_event.origin + '/x'"/>"##,
                r##"<assign location="held">"##,
                104,
                106,
            ),
            (
                r##"<sce:append target="kept" expr="_event.origin"/>"##,
                r##"<sce:append target="kept">"##,
                96,
                104,
            ),
            (
                r##"<sce:put target="by" key="_event.origin" expr="'a'"/>"##,
                r##"the key of <sce:put target="by">"##,
                96,
                104,
            ),
            (
                r##"<sce:put target="by" key="'a'" expr="_event.origin"/>"##,
                r##"the value of <sce:put target="by">"##,
                90,
                104,
            ),
        ] {
            for proof in ["accepted", "required"] {
                assert_eq!(
                    found(Some(proof), body),
                    Some((statement.to_string(), holds, needs)),
                    "{proof}: {body}"
                );
            }
            assert_eq!(found(None, body), None, "no address says for whom: {body}");
        }
        for body in [
            r##"<assign location="held" expr="_event.origin"/>"##,
            r##"<assign location="maybe" expr="'x'"/>"##,
            r##"<assign location="held" expr="placer"/>"##,
        ] {
            assert_eq!(found(Some("required"), body), None, "{body}");
        }
    }

    /// docs/adr/0113, D2: a literal `<send target="mesh://phone/a1">` names an
    /// instance of the open machine `phone`, and resolves to the one binding of
    /// that machine, answered by the instance; it names no target of its own.
    /// Red if the origin is taken as a target name, which no binding carries.
    #[test]
    fn a_literal_instance_origin_resolves_to_its_machines_binding() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  cloud:
    machines:
      sender:
        source: sender.scxml
        bindings:
          "#phone": { transport: https, listen: "127.0.0.1:9443", authenticator: install }
      phone:
        source: phone.scxml
        instances: open
        members: { lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }
"##,
        )
        .unwrap();
        let model = parse_model(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="sender" initial="s">
                 <state id="s">
                   <onentry><send target="mesh://phone/a1" event="pong"/></onentry>
                 </state>
               </scxml>"##,
            "sender",
        );
        let summary = summary_for(&model);
        assert_eq!(
            summary
                .targets
                .iter()
                .map(TargetId::as_str)
                .collect::<Vec<_>>(),
            ["#phone"]
        );
        let targets = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary,
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &super::super::external::ExternalResolution::default(),
        )
        .expect("the origin resolves to the open machine's binding")
        .targets;
        assert_eq!(
            targets
                .iter()
                .map(|target| (target.target.as_str(), target.responders.clone()))
                .collect::<Vec<_>>(),
            [("#phone", Responders::Instance)]
        );
    }

    /// Two contributors that disagree about one event on one binding resolve
    /// to the classification the event's name states, in either merge order.
    #[test]
    fn a_disagreeing_event_pattern_merges_the_same_in_either_order() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml, bindings: { "#motor": { transport: local } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let bindings = find_machine_bindings(&deploy, "brake").expect("bindings");
        let by_name = contribute_targetexpr_partials(&[Some("compute".to_string())], bindings)
            .pop()
            .expect("one partial per binding");
        // An srcexpr site's forced request for the same event name.
        let mut forced = by_name.clone();
        let request = crate::mesh::pattern::CommunicationPattern::ServiceRequest;
        forced.event_patterns = vec![EventPatternInfo {
            event: "compute".to_string(),
            pattern_kind_value: request.wire_value(),
            reply_event: request.infer_reply_event("compute"),
        }];
        assert_ne!(
            forced.event_patterns, by_name.event_patterns,
            "the two disagree"
        );

        let merged = |first: &PartialTarget, second: &PartialTarget| {
            let mut partials = vec![first.clone()];
            merge_partial_into(&mut partials, second.clone());
            partials.pop().expect("one target").event_patterns
        };
        let expected = vec![EventPatternInfo::by_name("compute")];
        assert_eq!(merged(&by_name, &forced), expected);
        assert_eq!(merged(&forced, &by_name), expected);
    }

    // ── validate_pattern_capability ─────────────────────────

    /// SCXML with communication pattern events for pattern validation tests.
    const PATTERN_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="tester" initial="idle">
    <state id="idle">
        <onentry>
            <send target="#service" event="service.request.get_status"/>
        </onentry>
        <transition event="done" target="idle"/>
    </state>
</scxml>"##;

    /// SCXML with fire-and-forget pattern (universally supported).
    const FIRE_FORGET_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="sender" initial="s">
    <state id="s">
        <onentry>
            <send target="#receiver" event="service.fire_forget.motor_cmd"/>
        </onentry>
    </state>
</scxml>"##;

    /// SCXML with subscribe pattern.
    const SUBSCRIBE_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="subscriber" initial="s">
    <state id="s">
        <onentry>
            <send target="#broker" event="event.subscribe.speed_updates"/>
        </onentry>
    </state>
</scxml>"##;

    /// SCXML with application-specific events (no pattern — no validation).
    const APP_EVENT_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="app" initial="s">
    <state id="s">
        <onentry>
            <send target="#motor" event="brake.activate"/>
        </onentry>
    </state>
</scxml>"##;

    #[test]
    fn pattern_validation_passes_on_capable_transport() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      tester: { source: tester.scxml, bindings: { "#service": { transport: someip } } }
      service: { source: service.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(PATTERN_SCXML, "tester");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "tester");
        assert!(
            violations.is_empty(),
            "expected no violations, got {violations:?}"
        );
    }

    #[test]
    fn pattern_validation_detects_request_on_shm() {
        // shm does not support request/reply — service.request should fail.
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      tester: { source: tester.scxml, bindings: { "#service": { transport: shm } } }
      service: { source: service.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(PATTERN_SCXML, "tester");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "tester");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].event, "service.request.get_status");
        assert_eq!(violations[0].transport, "shm");
        assert_eq!(
            violations[0].pattern,
            super::super::pattern::CommunicationPattern::ServiceRequest
        );
    }

    #[test]
    fn pattern_validation_detects_field_get_on_shm() {
        // shm is one-way with no reverse path — FieldAccess (which needs
        // the §mesh-8.3 field.notify reply) is unrealisable, so the descriptor
        // advertises FireForget only. field.get over shm must be rejected
        // at build time rather than silently never receiving its reply.
        const FIELD_GET_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" name="tester" initial="s">
    <state id="s">
        <onentry>
            <send target="#service" event="field.get.vehicle_speed"/>
        </onentry>
    </state>
</scxml>"##;
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      tester: { source: tester.scxml, bindings: { "#service": { transport: shm } } }
      service: { source: service.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(FIELD_GET_SCXML, "tester");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "tester");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].event, "field.get.vehicle_speed");
        assert_eq!(violations[0].transport, "shm");
        assert_eq!(
            violations[0].pattern,
            super::super::pattern::CommunicationPattern::FieldGet
        );
        assert_eq!(
            violations[0].required,
            super::super::transport::TransportCapability::FieldAccess
        );
    }

    #[test]
    fn pattern_validation_detects_subscribe_on_can() {
        // CAN does not support pub/sub — event.subscribe should fail.
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      subscriber: { source: sub.scxml, bindings: { "#broker": { transport: can } } }
      broker: { source: broker.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(SUBSCRIBE_SCXML, "subscriber");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "subscriber");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].event, "event.subscribe.speed_updates");
        assert_eq!(violations[0].transport, "can");
    }

    #[test]
    fn pattern_validation_fire_forget_passes_everywhere() {
        // fire_forget is supported by all known transports.
        for transport in &["local", "shm", "someip", "dds", "zenoh_keyexpr", "can"] {
            let yaml = format!(
                r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender: {{ source: s.scxml, bindings: {{ "#receiver": {{ transport: {transport} }} }} }}
      receiver: {{ source: r.scxml }}
"##
            );
            let deploy = parse_deploy_str(&yaml).unwrap();
            let model = parse_model(FIRE_FORGET_SCXML, "sender");

            let violations = validate_pattern_capability(&summary_for(&model), &deploy, "sender");
            assert!(
                violations.is_empty(),
                "fire_forget should pass on {transport}, got {violations:?}"
            );
        }
    }

    #[test]
    fn pattern_validation_skips_application_events() {
        // Application-specific events (brake.activate) have no pattern — no validation.
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      app: { source: app.scxml, bindings: { "#motor": { transport: can } } }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(APP_EVENT_SCXML, "app");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "app");
        assert!(violations.is_empty(), "app events should not be validated");
    }

    #[test]
    fn pattern_validation_skips_unknown_transport() {
        // Unknown transports get conservative pass (no validation).
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      tester: { source: t.scxml, bindings: { "#service": { transport: custom_ipc } } }
      service: { source: s.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(PATTERN_SCXML, "tester");

        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "tester");
        assert!(violations.is_empty(), "unknown transport should pass");
    }

    #[test]
    fn pattern_validation_skips_machine_not_in_deploy() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      other: { source: other.scxml }
"##,
        )
        .unwrap();
        let model = parse_model(PATTERN_SCXML, "tester");

        // Machine "tester" not in deploy.yaml — no validation.
        let violations = validate_pattern_capability(&summary_for(&model), &deploy, "tester");
        assert!(violations.is_empty());
    }

    // ── shm_* binding field validation ──────────────────────────

    const SHM_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" name="sender" initial="s">
  <state id="s">
    <onentry><send target="#receiver" event="e"/></onentry>
  </state>
</scxml>"##;

    fn resolve_for_shm(yaml: &str) -> Result<Vec<ResolvedTarget>, TopologyError> {
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SHM_SCXML, "sender");
        let external = super::super::external::ExternalResolution::default();
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &external,
        )
        .map(|r| r.targets)
    }

    #[test]
    fn shm_no_extras_accepts_defaults() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender: { source: s.scxml, bindings: { "#receiver": { transport: shm } } }
      receiver: { source: r.scxml }
"##;
        resolve_for_shm(yaml).expect("defaults should be accepted");
    }

    #[test]
    fn shm_valid_arena_and_ring_accepted() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_arena_bytes: 131072
            shm_ring_capacity: 512
      receiver: { source: r.scxml }
"##;
        resolve_for_shm(yaml).expect("valid shm extras should be accepted");
    }

    #[test]
    fn shm_zero_arena_rejected() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_arena_bytes: 0
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, reason, .. } => {
                assert_eq!(field, "shm_arena_bytes");
                assert!(reason.contains("greater than zero"), "reason: {reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    #[test]
    fn shm_ring_capacity_must_be_power_of_two() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_ring_capacity: 300
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, reason, .. } => {
                assert_eq!(field, "shm_ring_capacity");
                assert!(reason.contains("power of two"), "reason: {reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    #[test]
    fn shm_ring_capacity_zero_rejected() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_ring_capacity: 0
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, .. } => {
                assert_eq!(field, "shm_ring_capacity");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    #[test]
    fn shm_non_integer_arena_rejected() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_arena_bytes: "not-a-number"
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, reason, .. } => {
                assert_eq!(field, "shm_arena_bytes");
                // Message should include the offending value for diagnostics.
                assert!(reason.contains("positive integer"), "reason: {reason}");
                assert!(reason.contains("not-a-number"), "reason: {reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    #[test]
    fn shm_arena_exceeds_u32_rejected() {
        // 2^32 = 4294967296 > u32::MAX (4294967295) — out of range.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_arena_bytes: 4294967296
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, reason, .. } => {
                assert_eq!(field, "shm_arena_bytes");
                assert!(reason.contains("exceeds u32"), "reason: {reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    /// A `sender` machine with one wss binding to `#receiver` carrying
    /// `fields` (YAML flow-map entries, possibly empty).
    fn resolve_wss(sender: &str, fields: &str) -> Result<Vec<ResolvedTarget>, TopologyError> {
        resolve_on("wss", sender, fields)
    }

    /// A `sender` machine with one binding on `transport` to `#receiver`
    /// carrying `fields` (YAML flow-map entries, possibly empty).
    fn resolve_on(
        transport: &str,
        sender: &str,
        fields: &str,
    ) -> Result<Vec<ResolvedTarget>, TopologyError> {
        let yaml = format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      {sender}:\n        \
             source: s.scxml\n        bindings:\n          \"#receiver\": {{ transport: {transport}{fields} }}\n      \
             receiver: {{ source: r.scxml }}\n"
        );
        let deploy = parse_deploy_str(&yaml).unwrap();
        let model = parse_model(
            &SHM_SCXML.replace("name=\"sender\"", &format!("name=\"{sender}\"")),
            sender,
        );
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            sender,
            &super::super::external::ExternalResolution::default(),
        )
        .map(|r| r.targets)
    }

    #[test]
    fn a_wss_binding_carries_its_role_in_whether_it_names_a_url() {
        // §mesh-18.1: the side that dials names the server; the side that
        // accepts names nothing.
        let dial = resolve_wss(
            "sender",
            ", url: \"wss://cal.example:8443/api\", keepalive_ms: 15000",
        )
        .expect("a well-formed client binding");
        assert!(
            matches!(
                &dial[0].state,
                TransportState::Wss { url: Some(url), keepalive_ms: Some(15000) }
                    if url == "wss://cal.example:8443/api"
            ),
            "{:?}",
            dial[0].state
        );
        let accept = resolve_wss("sender", "").expect("a server binding names nothing");
        assert!(
            matches!(
                accept[0].state,
                TransportState::Wss {
                    url: None,
                    keepalive_ms: None
                }
            ),
            "{:?}",
            accept[0].state
        );
        let loopback = resolve_wss("sender", ", url: \"ws://127.0.0.1:9000\"");
        assert!(
            loopback.is_ok(),
            "ws:// to loopback is the test carve-out: {loopback:?}"
        );
    }

    #[test]
    fn a_wss_binding_that_no_core_could_dial_is_refused() {
        // (machine, fields, the field refused, a fragment of why)
        let cases = [
            ("sender", ", url: \"https://cal.example\"", "url", "wss://"),
            ("sender", ", url: \"ws://cal.example\"", "url", "loopback"),
            (
                "sender",
                ", url: \"wss://cal.example/api?v=1\"",
                "url",
                "query or fragment",
            ),
            ("sender", ", url: \"wss:///api\"", "url", "no host"),
            ("sender", ", url: 7", "url", "string"),
            ("sender", ", keepalive_ms: 0", "keepalive_ms", "between 1"),
            (
                "sender",
                ", keepalive_ms: 4294967296",
                "keepalive_ms",
                "between 1",
            ),
            // The dialing machine's name is the path's last segment.
            (
                "cal:app",
                ", url: \"wss://cal.example\"",
                "url",
                "path segment",
            ),
        ];
        for (machine, fields, field, why) in cases {
            match resolve_wss(machine, fields) {
                Err(TopologyError::InvalidBindingField {
                    field: refused,
                    reason,
                    ..
                }) => {
                    assert_eq!(refused, field, "{fields}");
                    assert!(reason.contains(why), "{fields}: {reason}");
                }
                other => panic!("{fields}: expected InvalidBindingField, got {other:?}"),
            }
        }
    }

    #[test]
    fn an_https_binding_resolves_its_side_and_every_default() {
        // ADR 0107, D2: `url` dials and `listen` accepts; each number is
        // resolved once here, so a reader never applies a second default.
        let dial = resolve_on(
            "https",
            "sender",
            ", url: \"https://cal.example:8443/api\", authenticator: bearer",
        )
        .expect("a well-formed client binding");
        match &dial[0].state {
            TransportState::Https {
                url,
                listen,
                authenticator,
                hold_ms,
                max_hold_ms,
                max_body_bytes,
                absence_ms,
                mailbox,
                max_clients,
                max_response_bytes,
                rate,
                trusted_proxies,
                sign,
                verify,
                max_skew_ms,
                fresh_ms,
                receipt,
                retain_ms,
                blobs,
            } => {
                assert_eq!(url.as_deref(), Some("https://cal.example:8443/api"));
                // docs/adr/0153, D4: no lease of a client's grants unless named.
                assert_eq!(*blobs, None);
                // docs/adr/0109, D10: the transport's receipt unless the binding says
                // `durable`, and the outbox's retain at its default.
                assert_eq!(*receipt, crate::mesh::deploy::ReceiptMode::Transport);
                assert_eq!(*retain_ms, HTTPS_DEFAULT_RETAIN_MS);
                // docs/adr/0109, D1 and D2: the edge's bounds at their defaults.
                assert_eq!(*max_clients, HTTPS_DEFAULT_MAX_CLIENTS);
                assert_eq!(*max_response_bytes, HTTPS_DEFAULT_MAX_BODY_BYTES);
                assert_eq!(**rate, HttpsRates::DEFAULT);
                assert!(trusted_proxies.is_empty());
                // docs/adr/0109, D9: nothing signed or verified unless named.
                assert_eq!(*sign, None);
                assert_eq!(*verify, None);
                assert_eq!(*max_skew_ms, HTTPS_DEFAULT_MAX_SKEW_MS);
                // docs/adr/0117, D4: no freshness step unless named, and none by default.
                assert_eq!(*fresh_ms, None);
                assert_eq!(*listen, None);
                assert_eq!(*authenticator, HttpsAuthenticator::Bearer);
                assert_eq!(*hold_ms, HTTPS_DEFAULT_HOLD_MS);
                assert_eq!(*max_hold_ms, HTTPS_DEFAULT_MAX_HOLD_MS);
                assert_eq!(*max_body_bytes, HTTPS_DEFAULT_MAX_BODY_BYTES);
                assert_eq!(*absence_ms, HTTPS_DEFAULT_ABSENCE_MS);
                assert_eq!(*mailbox, HTTPS_DEFAULT_MAILBOX);
            }
            other => panic!("expected TransportState::Https, got {other:?}"),
        }
        assert_eq!(dial[0].state.transport_name(), "https");

        let held = resolve_on(
            "https",
            "sender",
            ", url: \"http://127.0.0.1:9000\", authenticator: install, hold_ms: 5000",
        )
        .expect("http:// to loopback is the test carve-out");
        assert!(
            matches!(
                held[0].state,
                TransportState::Https {
                    hold_ms: 5000,
                    authenticator: HttpsAuthenticator::Install,
                    ..
                }
            ),
            "{:?}",
            held[0].state
        );

        let accept = resolve_on(
            "https",
            "sender",
            ", listen: \"0.0.0.0:8443\", authenticator: mtls, max_hold_ms: 10000, \
             max_body_bytes: 65536, absence_ms: 60000, mailbox: 16",
        )
        .expect("a well-formed server binding");
        match &accept[0].state {
            TransportState::Https {
                url,
                listen,
                authenticator,
                max_hold_ms,
                max_body_bytes,
                absence_ms,
                mailbox,
                ..
            } => {
                assert_eq!(*url, None);
                assert_eq!(listen.as_deref(), Some("0.0.0.0:8443"));
                assert_eq!(*authenticator, HttpsAuthenticator::Mtls);
                assert_eq!(*max_hold_ms, 10_000);
                assert_eq!(*max_body_bytes, 65_536);
                assert_eq!(*absence_ms, 60_000);
                assert_eq!(*mailbox, 16);
            }
            other => panic!("expected TransportState::Https, got {other:?}"),
        }
        // A response carries at most the request body's bound when the
        // binding names no `max_response_bytes`.
        assert!(
            matches!(
                accept[0].state,
                TransportState::Https {
                    max_response_bytes: 65_536,
                    ..
                }
            ),
            "{:?}",
            accept[0].state
        );
    }

    /// docs/adr/0109, D1 and D2: the accepting side's bounds on what a client
    /// costs are read as written, a limiter left out keeps its default, and
    /// `rate: none` turns every limiter off.
    #[test]
    fn an_https_server_binding_reads_its_bounds_and_rates() {
        let accept = resolve_on(
            "https",
            "sender",
            ", listen: \"0.0.0.0:8443\", authenticator: install, max_clients: 5, \
             max_response_bytes: 4096, trusted_proxies: [\"10.0.0.0/8\", \"::1\"], \
             rate: { address: { interval_ms: 100, burst: 3 }, new_names: none, \
             max_tracked: 64 }",
        )
        .expect("a well-formed server binding");
        match &accept[0].state {
            TransportState::Https {
                max_clients,
                max_response_bytes,
                rate,
                trusted_proxies,
                ..
            } => {
                assert_eq!(*max_clients, 5);
                assert_eq!(*max_response_bytes, 4096);
                assert_eq!(
                    **rate,
                    HttpsRates {
                        address: Some(HttpsRate {
                            interval_ms: 100,
                            burst: 3
                        }),
                        new_names: None,
                        max_tracked: 64,
                        ..HttpsRates::DEFAULT
                    }
                );
                assert_eq!(trusted_proxies, &["10.0.0.0/8", "::1"]);
            }
            other => panic!("expected TransportState::Https, got {other:?}"),
        }
        let off = resolve_on(
            "https",
            "sender",
            ", listen: \"0.0.0.0:8443\", authenticator: bearer, rate: none",
        )
        .expect("a server binding whose edge limits nothing");
        assert!(
            matches!(
                &off[0].state,
                TransportState::Https { rate, .. } if **rate == HttpsRates::NONE
            ),
            "{:?}",
            off[0].state
        );
    }

    /// docs/adr/0109, D1 and D2: a bound or a limiter no server can hold is
    /// refused by the field that names it, and so is one on the dialing side.
    #[test]
    fn an_https_server_binding_with_bounds_no_server_can_hold_is_refused() {
        let accept = ", listen: \"0.0.0.0:8443\", authenticator: bearer";
        let cases = [
            (", max_clients: 0", "max_clients", "between 1"),
            (", max_response_bytes: 0", "max_response_bytes", "positive"),
            (", rate: off", "rate", "must be `none` or a map"),
            (", rate: { everyone: none }", "rate", "no limiter"),
            (
                ", rate: { address: { interval_ms: 0, burst: 1 } }",
                "rate",
                "interval_ms",
            ),
            (
                ", rate: { client: { interval_ms: 1, burst: 0 } }",
                "rate",
                "burst",
            ),
            (
                ", rate: { client: { burst: 3 } }",
                "rate",
                "`client` must be",
            ),
            (
                ", rate: { client: { interval_ms: 4611686018427387904, burst: 2 } }",
                "rate",
                "more than",
            ),
            (", rate: { max_tracked: 0 }", "rate", "max_tracked"),
            (
                ", trusted_proxies: \"10.0.0.0/8\"",
                "trusted_proxies",
                "a list",
            ),
            (
                ", trusted_proxies: [\"10.0.0.0/33\"]",
                "trusted_proxies",
                "prefix",
            ),
            (
                ", trusted_proxies: [\"proxy.example\"]",
                "trusted_proxies",
                "no IPv4",
            ),
        ];
        for (fields, field, why) in cases {
            let fields = format!("{accept}{fields}");
            match resolve_on("https", "sender", &fields) {
                Err(TopologyError::InvalidBindingField {
                    field: refused,
                    reason,
                    ..
                }) => {
                    assert_eq!(refused, field, "{fields}");
                    assert!(reason.contains(why), "{fields}: {reason}");
                }
                other => panic!("{fields}: expected InvalidBindingField, got {other:?}"),
            }
        }
        match resolve_on(
            "https",
            "sender",
            ", url: \"https://cal.example\", authenticator: bearer, rate: none",
        ) {
            Err(TopologyError::InvalidBindingField { field, reason, .. }) => {
                assert_eq!(field, "rate");
                assert!(reason.contains("other side"), "{reason}");
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    /// docs/adr/0109, D9: `sign` is read on the side that accepts and
    /// `verify` on the side that dials, each a key's id as written; the `key`
    /// authenticator reads `max_skew_ms`, which no other authenticator may
    /// name; and each is refused on the other side or out of its bounds. Red
    /// if `max_skew_ms` is taken beside an authenticator that never reads it.
    #[test]
    fn an_https_binding_reads_its_signature_keys_on_their_sides() {
        let dial = resolve_on(
            "https",
            "sender",
            ", url: \"https://cal.example\", authenticator: key, verify: servers",
        )
        .expect("a client that verifies and signs");
        assert!(
            matches!(
                &dial[0].state,
                TransportState::Https {
                    authenticator: HttpsAuthenticator::Key,
                    verify: Some(set),
                    sign: None,
                    ..
                } if set == "servers"
            ),
            "{:?}",
            dial[0].state
        );
        let accept = resolve_on(
            "https",
            "sender",
            ", listen: \"0.0.0.0:9443\", authenticator: key, sign: \"generated:0a1b\", \
             max_skew_ms: 60000",
        )
        .expect("a server that signs and checks request signatures");
        assert!(
            matches!(
                &accept[0].state,
                TransportState::Https {
                    sign: Some(key),
                    verify: None,
                    max_skew_ms: 60_000,
                    ..
                } if key == "generated:0a1b"
            ),
            "{:?}",
            accept[0].state
        );

        let long = "k".repeat(HTTPS_KEY_NAME_MAX_BYTES + 1);
        let long_sign = format!(", listen: \"0.0.0.0:9443\", authenticator: bearer, sign: {long}");
        let cases = [
            (
                ", url: \"https://cal.example\", authenticator: bearer, sign: k",
                "sign",
                "other side",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: bearer, verify: servers",
                "verify",
                "other side",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: install, max_skew_ms: 1000",
                "max_skew_ms",
                "`key` authenticator",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, max_skew_ms: 0",
                "max_skew_ms",
                "between 1",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: install, fresh_ms: 60000",
                "fresh_ms",
                "`key` authenticator",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, fresh_ms: 0",
                "fresh_ms",
                "between 1",
            ),
            (
                ", url: \"https://cal.example\", authenticator: key, fresh_ms: 60000",
                "fresh_ms",
                "other side",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: 60000",
                "blobs",
                "a map of `grant_ms`, `blob_timeout_ms`, `blob_streams`, `uploads`",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: {}",
                "blobs",
                "names no `grant_ms`",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grant_ms: 1, blob_streams: 1 }",
                "blobs",
                "names no `blob_timeout_ms`",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grant_ms: 0, blob_timeout_ms: 1, blob_streams: 1 }",
                "blobs",
                "`grant_ms` must be a positive integer",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grant_ms: 1, blob_timeout_ms: 1, blob_streams: 4294967296 }",
                "blobs",
                "`blob_streams` ",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grants: 1 }",
                "blobs",
                "names `grants`; its keys are `grant_ms`",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grant_ms: 1, blob_timeout_ms: 1, blob_streams: 1, uploads: { client_blobs: 1, client_blob_bytes: 1 } }",
                "blobs",
                "`uploads` names no `new_blobs`",
            ),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: key, blobs: { grant_ms: 1, blob_timeout_ms: 1, blob_streams: 1, uploads: { client_blobs: 1, client_blob_bytes: 1, new_blobs: { interval_ms: 1 } } }",
                "blobs",
                "`uploads` `new_blobs` must be `none` or",
            ),
            (
                ", url: \"https://cal.example\", authenticator: key, blobs: { grant_ms: 1 }",
                "blobs",
                "other side",
            ),
            (
                ", url: \"https://cal.example\", authenticator: bearer, verify: \"\"",
                "verify",
                "1 to 64 bytes",
            ),
            (long_sign.as_str(), "sign", "1 to 64 bytes"),
            (
                ", listen: \"0.0.0.0:9443\", authenticator: bearer, sign: 7",
                "sign",
                "a key id",
            ),
        ];
        for (fields, field, why) in cases {
            match resolve_on("https", "sender", fields) {
                Err(TopologyError::InvalidBindingField {
                    field: refused,
                    reason,
                    ..
                }) => {
                    assert_eq!(refused, field, "{fields}");
                    assert!(reason.contains(why), "{fields}: {reason}");
                }
                other => panic!("{fields}: expected InvalidBindingField, got {other:?}"),
            }
        }
    }

    /// docs/adr/0109, D10 and Open question 6: an accepting `https` binding
    /// under `receipt: durable` carries its receipt and reads `retain_ms`,
    /// thirty days when it names none; a `retain_ms` below the binding's
    /// `absence_ms`, one on a binding whose receipt is the transport's, and one
    /// that is no positive integer are refused naming the key. Red if
    /// `retain_ms` is taken below `absence_ms`.
    #[test]
    fn a_durable_https_binding_keeps_its_outbox_at_least_as_long_as_its_absence() {
        let resolve = |fields: &str| {
            resolve_for_shm(&format!(
                "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      sender:\n        \
                 source: s.scxml\n        persistence: checkpoint\n        bindings:\n          \
                 \"#receiver\": {{ transport: https, listen: \"0.0.0.0:9443\", \
                 authenticator: install{fields} }}\n      receiver: {{ source: r.scxml, \
                 persistence: checkpoint }}\n"
            ))
        };
        for (fields, retain) in [
            (", receipt: durable", HTTPS_DEFAULT_RETAIN_MS),
            (", receipt: durable, retain_ms: 3600000", 3_600_000),
            (
                ", receipt: durable, absence_ms: 500, retain_ms: 1000",
                1_000,
            ),
        ] {
            let resolved = resolve(fields).unwrap_or_else(|error| panic!("{fields}: {error:?}"));
            match &resolved[0].state {
                TransportState::Https {
                    receipt, retain_ms, ..
                } => {
                    assert_eq!(
                        *receipt,
                        crate::mesh::deploy::ReceiptMode::Durable,
                        "{fields}"
                    );
                    assert_eq!(*retain_ms, retain, "{fields}");
                }
                other => panic!("{fields}: expected TransportState::Https, got {other:?}"),
            }
        }
        for (fields, why) in [
            (", receipt: durable, retain_ms: 1000", "shorter than"),
            (", retain_ms: 3600000", "read only under `receipt: durable`"),
            (", receipt: durable, retain_ms: 0", "positive integer"),
        ] {
            match resolve(fields) {
                Err(TopologyError::InvalidBindingField { field, reason, .. }) => {
                    assert_eq!(field, "retain_ms", "{fields}");
                    assert!(reason.contains(why), "{fields}: {reason}");
                }
                other => panic!("{fields}: expected InvalidBindingField, got {other:?}"),
            }
        }
    }

    #[test]
    fn an_https_binding_without_an_authenticator_is_refused_by_its_own_code() {
        // Either side: a mailbox is read only by the name that owns it.
        for fields in [
            ", url: \"https://cal.example\"",
            ", listen: \"0.0.0.0:8443\"",
        ] {
            match resolve_on("https", "sender", fields) {
                Err(TopologyError::BindingWithoutAuthenticator {
                    machine,
                    target,
                    transport,
                }) => {
                    assert_eq!(machine, "sender");
                    assert_eq!(target.as_str(), "#receiver");
                    assert_eq!(transport, "https");
                }
                other => panic!("{fields}: expected BindingWithoutAuthenticator, got {other:?}"),
            }
        }
    }

    #[test]
    fn an_https_binding_no_core_could_carry_is_refused() {
        // (machine, fields, the field refused, a fragment of why)
        let cases = [
            // Exactly one side.
            (
                "sender",
                ", url: \"https://cal.example\", listen: \"0.0.0.0:1\", authenticator: bearer",
                "listen",
                "never both",
            ),
            ("sender", ", authenticator: bearer", "url", "names neither"),
            // A key of the other side.
            (
                "sender",
                ", url: \"https://cal.example\", authenticator: bearer, mailbox: 4",
                "mailbox",
                "other side",
            ),
            (
                "sender",
                ", listen: \"0.0.0.0:8443\", authenticator: bearer, hold_ms: 4",
                "hold_ms",
                "other side",
            ),
            // The authenticator's value.
            (
                "sender",
                ", url: \"https://cal.example\", authenticator: password",
                "authenticator",
                "`bearer`, `install`, `mtls`",
            ),
            (
                "sender",
                ", url: \"https://cal.example\", authenticator: 3",
                "authenticator",
                "must be one of",
            ),
            // The url.
            (
                "sender",
                ", url: \"wss://cal.example\", authenticator: bearer",
                "url",
                "https://",
            ),
            (
                "sender",
                ", url: \"http://cal.example\", authenticator: bearer",
                "url",
                "loopback",
            ),
            (
                "sender",
                ", url: \"https://cal.example/api#x\", authenticator: bearer",
                "url",
                "query or fragment",
            ),
            (
                "cal:app",
                ", url: \"https://cal.example\", authenticator: bearer",
                "url",
                "path segment",
            ),
            // The listen endpoint.
            (
                "sender",
                ", listen: \"0.0.0.0\", authenticator: bearer",
                "listen",
                "host:port",
            ),
            (
                "sender",
                ", listen: \"0.0.0.0:70000\", authenticator: bearer",
                "listen",
                "port from 1 to 65535",
            ),
            (
                "sender",
                ", listen: \":8443\", authenticator: bearer",
                "listen",
                "no host",
            ),
            // The numbers.
            (
                "sender",
                ", url: \"https://cal.example\", authenticator: bearer, hold_ms: 0",
                "hold_ms",
                "between 1",
            ),
            (
                "sender",
                ", listen: \"0.0.0.0:8443\", authenticator: bearer, max_body_bytes: 0",
                "max_body_bytes",
                "positive integer",
            ),
            (
                "sender",
                ", listen: \"0.0.0.0:8443\", authenticator: bearer, mailbox: 4294967296",
                "mailbox",
                "between 1",
            ),
        ];
        for (machine, fields, field, why) in cases {
            match resolve_on("https", machine, fields) {
                Err(TopologyError::InvalidBindingField {
                    field: refused,
                    reason,
                    ..
                }) => {
                    assert_eq!(refused, field, "{fields}");
                    assert!(reason.contains(why), "{fields}: {reason}");
                }
                other => panic!("{fields}: expected InvalidBindingField, got {other:?}"),
            }
        }
    }

    #[test]
    fn shm_negative_arena_rejected() {
        // Negative values cannot coerce to u64; error message should
        // include the offending value for diagnostics.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: shm
            shm_arena_bytes: -1
      receiver: { source: r.scxml }
"##;
        let err = resolve_for_shm(yaml).unwrap_err();
        match err {
            TopologyError::InvalidBindingField { field, reason, .. } => {
                assert_eq!(field, "shm_arena_bytes");
                assert!(
                    reason.contains("-1"),
                    "reason should include value: {reason}"
                );
            }
            other => panic!("expected InvalidBindingField, got {other:?}"),
        }
    }

    // ── SCE_MESH.md §mesh-9.5: per-invoke vs binding-level deadline ─────

    /// Build a sender model with one `<invoke type="sce:mesh-rpc">`
    /// targeting `#motor`, optionally embedding a per-invoke deadline.
    fn mesh_rpc_sender_scxml(per_invoke_deadline: Option<u64>) -> String {
        let dl_param = match per_invoke_deadline {
            Some(ms) => format!("\n        <param name=\"_mesh_deadline_ms\" expr=\"{ms}\"/>"),
            None => String::new(),
        };
        format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="brake" initial="idle">
  <state id="idle">
    <invoke type="sce:mesh-rpc" src="#motor">
      <param name="_mesh_event" expr="'service.request.compute_force'"/>{dl_param}
    </invoke>
  </state>
</scxml>"##
        )
    }

    fn deploy_with_motor_binding(deadline_yaml_line: &str) -> String {
        format!(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: local{deadline_yaml_line}
      motor: {{ source: motor.scxml }}
"##
        )
    }

    fn resolve_for_mesh_rpc(per_invoke: Option<u64>, binding_yaml: &str) -> TargetResolution {
        let model = parse_model(&mesh_rpc_sender_scxml(per_invoke), "brake");
        let deploy = parse_deploy_str(&deploy_with_motor_binding(binding_yaml)).unwrap();
        let external = super::super::external::ExternalResolution::default();
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "brake",
            &external,
        )
        .expect("resolve")
    }

    #[test]
    fn deadline_per_invoke_only_no_notice_no_inheritance() {
        let res = resolve_for_mesh_rpc(Some(50), "");
        assert!(
            res.deadline_overrides.is_empty(),
            "no binding-level deadline → no notice"
        );
        let site = &res.targets[0].invoke_sites[0];
        assert_eq!(site.deadline_ms, Some(50));
    }

    #[test]
    fn deadline_binding_only_inherits_to_site() {
        let res = resolve_for_mesh_rpc(None, "\n            deadline_ms: 75");
        assert!(
            res.deadline_overrides.is_empty(),
            "per-invoke absent → no notice"
        );
        let site = &res.targets[0].invoke_sites[0];
        assert_eq!(
            site.deadline_ms,
            Some(75),
            "binding fallback should populate site"
        );
    }

    #[test]
    fn deadline_both_set_equal_no_notice() {
        let res = resolve_for_mesh_rpc(Some(40), "\n            deadline_ms: 40");
        assert!(res.deadline_overrides.is_empty(), "equal values → silent");
        assert_eq!(res.targets[0].invoke_sites[0].deadline_ms, Some(40));
    }

    #[test]
    fn deadline_both_set_diverge_emits_notice_and_per_invoke_wins() {
        let res = resolve_for_mesh_rpc(Some(50), "\n            deadline_ms: 200");
        assert_eq!(
            res.deadline_overrides.len(),
            1,
            "diverging values → exactly one notice"
        );
        let n = &res.deadline_overrides[0];
        assert_eq!(n.param_value, 50);
        assert_eq!(n.binding_value, 200);
        assert_eq!(n.invoke_id, "_invoke_0");
        assert_eq!(n.target.as_str(), "#motor");
        // §mesh-9.5: per-invoke is authoritative.
        assert_eq!(res.targets[0].invoke_sites[0].deadline_ms, Some(50));
        // Display message must name both values so a deploy author can
        // diff intent vs effect without re-running with --verbose.
        let msg = format!("{n}");
        assert!(
            msg.contains("50ms"),
            "notice should name per-invoke value: {msg}"
        );
        assert!(
            msg.contains("200ms"),
            "notice should name binding value: {msg}"
        );
    }

    #[test]
    fn deadline_both_absent_remains_none() {
        let res = resolve_for_mesh_rpc(None, "");
        assert!(res.deadline_overrides.is_empty());
        assert_eq!(res.targets[0].invoke_sites[0].deadline_ms, None);
    }

    /// Two keyed pools of one device, `brake` and `motor`, each binding the other over the
    /// store (docs/adr/0182, D1); `brake_line` is what follows `transport: store` on brake's
    /// binding.
    fn deploy_with_store_binding(brake_line: &str) -> String {
        format!(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
        bindings:
          "#motor": {{ transport: store{brake_line} }}
      motor:
        source: motor.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
        bindings:
          "#brake": {{ transport: store }}
"##
        )
    }

    fn resolve_over_store(
        scxml: &str,
        brake_line: &str,
    ) -> Result<TargetResolution, TopologyError> {
        let model = parse_model(scxml, "brake");
        let deploy = parse_deploy_str(&deploy_with_store_binding(brake_line)).unwrap();
        let external = super::super::external::ExternalResolution::default();
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "brake",
            &external,
        )
    }

    const SENDS_NOTHING: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="brake" initial="s">
  <state id="s"/>
</scxml>"##;

    /// docs/adr/0182, D5: a request that waits for its reply, reached over a store binding, is
    /// refused, naming the request and the state that holds it. Red if
    /// `refuse_requests_over_one_way_bindings` is not called, or `BindingConfig::one_way` does not
    /// name the store bindings.
    #[test]
    fn a_request_over_a_store_binding_is_refused() {
        match resolve_over_store(&mesh_rpc_sender_scxml(None), "") {
            Err(TopologyError::RequestOverOneWayBinding {
                machine,
                target,
                binding,
                state,
                invoke,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(target.as_str(), "#motor");
                assert_eq!(binding, OneWayBinding::Store);
                assert_eq!(state, "idle");
                assert_eq!(invoke, "_invoke_0");
            }
            other => panic!("expected RequestOverOneWayBinding, got {other:?}"),
        }
    }

    /// `brake`, whose binding `#horn` is one machine's and whose binding `#motor` is the route of
    /// a causal group (docs/adr/0085, section 3.2).
    fn resolve_beside_a_causal_route(scxml: &str) -> Result<TargetResolution, TopologyError> {
        let model = parse_model(scxml, "brake");
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#horn": { transport: local }
          "#motor":
            transport: local
            delivery: causal
            group: { name: pair, view: [ecu1/brake, ecu1/motor] }
      horn: { source: horn.scxml }
      motor: { source: motor.scxml }
"##,
        )
        .unwrap();
        let external = super::super::external::ExternalResolution::default();
        build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "brake",
            &external,
        )
    }

    /// docs/adr/0182, D5: a request reached over the route of a causal group, which no one of its
    /// members is the responder of, is refused as one over the store is, whether the document
    /// writes the group or names its target at run time, which may be the group; one to a machine
    /// bound beside the group is resolved. Red if `BindingConfig::one_way` does not name the causal
    /// bindings (the first two are resolved), or names every binding (the last is refused).
    #[test]
    fn a_request_over_a_causal_route_is_refused() {
        let written = mesh_rpc_sender_scxml(None);
        let named_at_run_time = written.replace("src=\"#motor\"", "srcexpr=\"'#horn'\"");
        assert_ne!(written, named_at_run_time);
        for scxml in [&written, &named_at_run_time] {
            match resolve_beside_a_causal_route(scxml) {
                Err(TopologyError::RequestOverOneWayBinding {
                    machine,
                    target,
                    binding,
                    state,
                    ..
                }) => {
                    assert_eq!(machine, "brake");
                    assert_eq!(target.as_str(), "#motor");
                    assert_eq!(binding, OneWayBinding::CausalGroup);
                    assert_eq!(state, "idle");
                }
                other => panic!("expected RequestOverOneWayBinding, got {other:?}"),
            }
        }
        let to_the_horn = written.replace("src=\"#motor\"", "src=\"#horn\"");
        let resolved = resolve_beside_a_causal_route(&to_the_horn).expect("resolve");
        assert_eq!(resolved.targets.len(), 1);
        assert_eq!(resolved.targets[0].target.as_str(), "#horn");
    }

    /// docs/adr/0182, D3 and D6: a store binding is in the machine's table though the document
    /// sends nothing over it, since the machine reads the queue its peer appends to; its window
    /// is the binding's, or 1024 when it sets none. Red if `contribute_read_partials` is not
    /// merged (no target), or the default moves.
    #[test]
    fn a_store_peer_is_resolved_though_the_document_sends_it_nothing() {
        let resolved = resolve_over_store(SENDS_NOTHING, "")
            .expect("resolve")
            .targets;
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].target.as_str(), "#motor");
        assert!(resolved[0].events.is_empty());
        assert!(matches!(
            resolved[0].state,
            TransportState::Store { window: 1024 }
        ));
        assert_eq!(STORE_DEFAULT_WINDOW, 1024);
        assert_eq!(resolved[0].state.transport_name(), "store");

        let resolved = resolve_over_store(SENDS_NOTHING, ", window: 8")
            .expect("resolve")
            .targets;
        assert!(matches!(
            resolved[0].state,
            TransportState::Store { window: 8 }
        ));
    }

    /// A machine whose document sends its peer nothing has the peer in its table over every link
    /// that carries both ways, on the side that accepts and on the one that dials: its router takes
    /// in what comes from a peer it lists, and its host opens the links it lists. Red if a client a
    /// machine only hears, or one whose reads its host answers, is left out.
    #[test]
    fn a_peer_the_document_sends_nothing_is_resolved_over_a_link_that_carries_both_ways() {
        let external = super::super::external::ExternalResolution::default();
        for binding in [
            "transport: https, listen: \"127.0.0.1:9443\", authenticator: bearer",
            "transport: https, url: \"https://motor.example\", authenticator: bearer",
            "transport: wss",
            "transport: zenoh_inbox",
        ] {
            let yaml = format!(
                "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
                 source: brake.scxml\n        bindings:\n          \"#motor\": {{ {binding} }}\n      \
                 motor: {{ source: motor.scxml }}\n"
            );
            let resolved = build_resolved_targets(
                &TargetContributions {
                    send_summary: &summary_for(&parse_model(SENDS_NOTHING, "brake")),
                    subscriptions: &[],
                },
                &parse_deploy_str(&yaml).unwrap_or_else(|error| panic!("{binding}: {error}")),
                "brake",
                &external,
            )
            .unwrap_or_else(|error| panic!("{binding}: {error}"))
            .targets;
            let named: Vec<&str> = resolved.iter().map(|peer| peer.target.as_str()).collect();
            assert_eq!(named, ["#motor"], "{binding}");
            assert!(resolved[0].events.is_empty(), "{binding}");
        }
    }

    /// docs/adr/0182, D6: a window of 0, or one past a u32, is refused as an invalid binding
    /// field. Red if `validate_store_extras_partial` is not called.
    #[test]
    fn a_store_window_that_holds_nothing_is_refused() {
        for line in [", window: 0", ", window: 4294967296"] {
            match resolve_over_store(SENDS_NOTHING, line) {
                Err(TopologyError::InvalidBindingField {
                    machine,
                    target,
                    transport,
                    field,
                    ..
                }) => {
                    assert_eq!(machine, "brake");
                    assert_eq!(target.as_str(), "#motor");
                    assert_eq!(transport, "store");
                    assert_eq!(field, "window");
                }
                other => panic!("{line}: expected InvalidBindingField, got {other:?}"),
            }
        }
    }

    // ── inject_auto_subscriptions ─────────────────────────────

    /// SCXML with a qualifying onentry subscribe (direct child, no manual unsubscribe).
    const AUTO_SUB_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="sub_test" initial="monitoring">
    <state id="monitoring">
        <onentry>
            <send target="#bus" event="event.subscribe.brake_status"/>
        </onentry>
        <transition event="event.notification.brake_status" target="monitoring"/>
    </state>
</scxml>"##;

    /// SCXML with a subscribe nested inside <if> (should lint, not auto-generate).
    const NESTED_SUB_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" name="nested_test" initial="s">
    <state id="s">
        <onentry>
            <if cond="true">
                <send target="#bus" event="event.subscribe.speed"/>
            </if>
        </onentry>
    </state>
</scxml>"##;

    /// SCXML with a manual unsubscribe in onexit (should suppress auto-generation).
    const MANUAL_UNSUB_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="manual_test" initial="s">
    <state id="s">
        <onentry>
            <send target="#bus" event="event.subscribe.brake_status"/>
        </onentry>
        <onexit>
            <send target="#bus" event="event.unsubscribe.brake_status"/>
        </onexit>
    </state>
</scxml>"##;

    #[test]
    fn auto_subscription_injects_unsubscribe_in_onexit() {
        let mut model = parse_model(AUTO_SUB_SCXML, "sub_test");
        let (sites, notices) = inject_auto_subscriptions(&mut model);

        assert_eq!(sites.len(), 1, "one qualifying site");
        assert_eq!(sites[0].state_id, "monitoring");
        assert_eq!(sites[0].subscribe_event, "event.subscribe.brake_status");
        assert_eq!(sites[0].unsubscribe_event, "event.unsubscribe.brake_status");
        assert_eq!(sites[0].target, "#bus");
        assert!(notices.is_empty(), "no lint notices for qualifying site");

        // Verify the model was mutated: onexit block should have the synthetic send.
        let state = model.states.get("monitoring").expect("state exists");
        assert!(!state.on_exit_blocks.is_empty(), "onexit block created");
        let exit_block = &state.on_exit_blocks[0];
        let unsub = exit_block
            .iter()
            .find(|a| a.action_type == "send" && a.event == "event.unsubscribe.brake_status");
        assert!(unsub.is_some(), "synthetic unsubscribe send injected");
        let unsub = unsub.unwrap();
        assert_eq!(unsub.target, "#bus");
    }

    #[test]
    fn nested_subscribe_emits_lint_notice() {
        let mut model = parse_model(NESTED_SUB_SCXML, "nested_test");
        let (sites, notices) = inject_auto_subscriptions(&mut model);

        assert!(
            sites.is_empty(),
            "nested subscribe should not auto-generate"
        );
        assert_eq!(notices.len(), 1, "one lint notice");
        assert_eq!(notices[0].event, "event.subscribe.speed");
        assert!(matches!(
            notices[0].reason,
            SubscriptionLintReason::NestedInConditional
        ));
    }

    #[test]
    fn manual_unsubscribe_suppresses_auto_generation() {
        let mut model = parse_model(MANUAL_UNSUB_SCXML, "manual_test");
        let (sites, notices) = inject_auto_subscriptions(&mut model);

        assert!(
            sites.is_empty(),
            "manual unsubscribe suppresses auto-generation"
        );
        assert_eq!(notices.len(), 1, "one lint notice for manual suppression");
        assert!(matches!(
            notices[0].reason,
            SubscriptionLintReason::ManualUnsubscribePresent
        ));
    }

    /// An unsubscribe the state makes on a condition is its author's: none is generated beside it.
    /// Red while only what an `<onexit>` holds directly is read, which leaves the subscription twice.
    #[test]
    fn a_manual_unsubscribe_under_an_if_suppresses_auto_generation() {
        let nested = MANUAL_UNSUB_SCXML
            .replace("datamodel=\"null\"", "datamodel=\"ecmascript\"")
            .replace("<onexit>", "<onexit><if cond=\"true\">")
            .replace("</onexit>", "</if></onexit>");
        let mut model = parse_model(&nested, "manual_test");
        let (sites, notices) = inject_auto_subscriptions(&mut model);

        assert!(sites.is_empty(), "{sites:?}");
        assert!(
            matches!(
                notices.as_slice(),
                [SubscriptionLintNotice {
                    reason: SubscriptionLintReason::ManualUnsubscribePresent,
                    ..
                }]
            ),
            "{notices:?}"
        );
    }

    #[test]
    fn auto_subscription_detected_by_collect_send_summary() {
        let mut model = parse_model(AUTO_SUB_SCXML, "sub_test");
        inject_auto_subscriptions(&mut model);

        // After injection, collect_send_summary should see both subscribe and unsubscribe.
        let summary = collect_send_summary(&model);
        let events: Vec<&str> = summary.actions.iter().map(|a| a.event.as_str()).collect();
        assert!(
            events.contains(&"event.subscribe.brake_status"),
            "subscribe detected"
        );
        assert!(
            events.contains(&"event.unsubscribe.brake_status"),
            "unsubscribe detected"
        );
    }

    #[test]
    fn subscribe_events_exempt_from_coverage() {
        let deploy = parse_deploy_str(
            r##"version: "1.0"
topology:
  ecu1:
    machines:
      sub_test: { source: sub_test.scxml, bindings: { "#bus": { transport: local } } }
      bus: { source: bus.scxml }
"##,
        )
        .unwrap();
        let mut model = parse_model(AUTO_SUB_SCXML, "sub_test");
        inject_auto_subscriptions(&mut model);

        let bus_scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="bus" initial="idle">
    <state id="idle"/>
</scxml>"##;
        let bus_model = parse_model(bus_scxml, "bus");
        let receivers = vec![("bus".to_string(), bus_model)];

        let summary = collect_send_summary(&model);
        let findings = check_sender_event_coverage("sub_test", &summary, &receivers, &deploy);
        assert!(
            findings.is_empty(),
            "subscribe/unsubscribe events should be exempt from coverage: {findings:?}"
        );
    }

    // ── §mesh-10.6 ordering validation ────────────────────────────

    #[test]
    fn zenoh_with_ordering_required_passes_topology() {
        // Zenoh: supplies_ordering=false, ordering_representable=true.
        // `ordering: required` is valid — codegen will emit the runtime
        // buffer — and must traverse topology without error.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: zenoh_keyexpr
            key: receiver/key
            ordering: required
      receiver: { source: r.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SHM_SCXML, "sender");
        let external = super::super::external::ExternalResolution::default();
        let resolved = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &external,
        )
        .expect("zenoh + ordering:required is valid");
        assert_eq!(resolved.targets.len(), 1);
        assert_eq!(
            resolved.targets[0].ordering,
            crate::mesh::deploy::OrderingRequirement::Required,
            "ordering must survive the topology→resolved pipeline"
        );
    }

    #[test]
    fn zenoh_with_ordering_none_passes_topology() {
        // Default path: ordering key absent → OrderingRequirement::None.
        // No runtime buffer emitted; arrival order contract.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: zenoh_keyexpr
            key: receiver/key
      receiver: { source: r.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SHM_SCXML, "sender");
        let external = super::super::external::ExternalResolution::default();
        let resolved = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &external,
        )
        .expect("zenoh without ordering key is valid");
        assert_eq!(
            resolved.targets[0].ordering,
            crate::mesh::deploy::OrderingRequirement::None
        );
    }

    #[test]
    fn can_with_ordering_required_rejected_at_topology() {
        // CAN: ordering_representable=false (broadcast bus). A binding
        // that asks for runtime-reconstructed order is structurally
        // unrepairable — topology must reject before codegen reaches
        // the `implemented=false` check. The resulting diagnostic
        // points at the CAN binding and enumerates the two repair
        // paths in the error message.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: can
            ordering: required
      receiver: { source: r.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SHM_SCXML, "sender");
        let external = super::super::external::ExternalResolution::default();
        let err = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &external,
        )
        .expect_err("CAN + ordering:required must be rejected");
        match err {
            TopologyError::OrderingCannotBeGuaranteed {
                machine,
                target,
                transport,
            } => {
                assert_eq!(machine, "sender");
                assert_eq!(target.as_str(), "#receiver");
                assert_eq!(transport, "can");
            }
            other => panic!("expected OrderingCannotBeGuaranteed, got {other:?}"),
        }
    }

    #[test]
    fn can_with_ordering_none_passes_ordering_check() {
        // CAN with default ordering (None) bypasses the §mesh-10.6 check
        // entirely — no runtime reconstruction is requested. The
        // build still fails later at codegen because CAN has
        // implemented=false, but the topology-stage ordering check
        // must not be the failure point.
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      sender:
        source: s.scxml
        bindings:
          "#receiver":
            transport: can
      receiver: { source: r.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SHM_SCXML, "sender");
        let external = super::super::external::ExternalResolution::default();
        // Topology succeeds — the ordering check is the only one we
        // care about here. Downstream codegen would reject CAN for
        // the separate implemented=false reason.
        let resolved = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &[],
            },
            &deploy,
            "sender",
            &external,
        )
        .expect("CAN with ordering:none must clear the §10.6 check");
        assert_eq!(
            resolved.targets[0].ordering,
            crate::mesh::deploy::OrderingRequirement::None
        );
    }

    // ── Machine-lifetime subscription synthesis (SCE Mesh §mesh-13 / Z5a) ──
    //
    // A machine that declares `subscriptions:` without any SCXML `<send>`
    // to the subscription source must still produce a `ResolvedTarget`
    // for that source so codegen emits a matching `route_send` arm.
    // Without synthesis the subscribe envelope dispatched at `init()`
    // lands on an empty switch and never reaches the transport.

    const SUBSCRIPTION_ONLY_SCXML: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="brake" initial="idle">
    <state id="idle">
        <transition event="event.notification.status" target="subscribed"/>
    </state>
    <state id="subscribed"/>
</scxml>"#;

    #[test]
    fn synthesizes_implicit_target_for_subscription_only_machine() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr: { mode: peer, connect: ["tcp/127.0.0.1:0"] }
    machines:
      brake:
        source: b.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: brake/motor/status
        subscriptions:
          - event: event.notification.status
            source: "#motor"
      motor: { source: m.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SUBSCRIPTION_ONLY_SCXML, "brake");
        let external = super::super::external::ExternalResolution::default();
        let subs = deploy.topology["ecu1"].machines["brake"]
            .subscriptions
            .clone();
        let resolution = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &subs,
            },
            &deploy,
            "brake",
            &external,
        )
        .expect("synthesis should succeed when the subscription source is bound");
        assert_eq!(
            resolution.targets.len(),
            1,
            "subscriptions-only machine must still produce one resolved target"
        );
        let t = &resolution.targets[0];
        assert_eq!(t.target.as_str(), "#motor");
        assert!(
            matches!(
                t.state,
                crate::mesh::topology::TransportState::ZenohKeyexpr { .. }
            ),
            "synthesized target must carry the binding's transport state",
        );
        assert!(
            t.events.is_empty() && t.event_patterns.is_empty(),
            "subscriptions-only target must NOT pollute the outbound-send vocabulary \
             (events/event_patterns stay empty); inbound subscription interest lives \
             on `subscription_events` instead",
        );
        assert_eq!(
            t.subscription_events,
            vec!["event.notification.status".to_string()],
            "subscription event must land on the inbound list for codegen has_pubsub",
        );
    }

    #[test]
    fn unbound_subscription_source_rejected_with_candidates() {
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr: { mode: peer, connect: ["tcp/127.0.0.1:0"] }
    machines:
      brake:
        source: b.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: brake/motor/status
          "#chassis":
            transport: zenoh_keyexpr
            key: brake/chassis/speed
        subscriptions:
          - event: event.notification.foo
            source: "#ghost"
      motor: { source: m.scxml }
      chassis: { source: c.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(SUBSCRIPTION_ONLY_SCXML, "brake");
        let external = super::super::external::ExternalResolution::default();
        let subs = deploy.topology["ecu1"].machines["brake"]
            .subscriptions
            .clone();
        let err = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &subs,
            },
            &deploy,
            "brake",
            &external,
        )
        .expect_err("unbound subscription source must reject");
        match err {
            TopologyError::SubscriptionSourceUnbound {
                machine,
                source_target,
                available,
            } => {
                assert_eq!(machine, "brake");
                assert_eq!(source_target, "#ghost");
                let names: Vec<&str> = available.iter().map(|t| t.as_str()).collect();
                assert!(
                    names.contains(&"#motor") && names.contains(&"#chassis"),
                    "available must enumerate all existing bindings, got {names:?}"
                );
            }
            other => panic!("expected SubscriptionSourceUnbound, got {other:?}"),
        }
    }

    #[test]
    fn subscription_on_already_sent_target_merges_into_existing_partial() {
        // Machine both <send>s to #motor AND declares a machine-lifetime
        // subscription against #motor. The synthesis must NOT duplicate
        // the partial — it folds the subscribe pattern into the existing
        // target so downstream consumers (route_send arms, event
        // coverage, etc.) see one arm per target.
        let scxml = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="brake" initial="idle">
    <state id="idle">
        <onentry>
            <send target="#motor" event="service.fire_forget.tick"/>
        </onentry>
    </state>
</scxml>"##;
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr: { mode: peer, connect: ["tcp/127.0.0.1:0"] }
    machines:
      brake:
        source: b.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: brake/motor/tick
        subscriptions:
          - event: event.notification.heartbeat
            source: "#motor"
      motor: { source: m.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(scxml, "brake");
        let external = super::super::external::ExternalResolution::default();
        let subs = deploy.topology["ecu1"].machines["brake"]
            .subscriptions
            .clone();
        let resolution = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &subs,
            },
            &deploy,
            "brake",
            &external,
        )
        .expect("mixed SCXML-send + subscription must resolve");
        assert_eq!(
            resolution.targets.len(),
            1,
            "one target per source — the subscription must merge into the existing partial"
        );
        let t = &resolution.targets[0];
        assert_eq!(
            t.events,
            vec!["service.fire_forget.tick".to_string()],
            "outbound events stay scoped to SCXML sends; the subscription event \
             must not leak into this list",
        );
        assert_eq!(
            t.subscription_events,
            vec!["event.notification.heartbeat".to_string()],
            "subscription interest lands on the dedicated inbound list",
        );
        assert!(
            t.event_patterns
                .iter()
                .any(|ep| ep.event == "service.fire_forget.tick"),
            "SCXML-derived outbound pattern metadata must survive the merge",
        );
        assert!(
            !t.event_patterns
                .iter()
                .any(|ep| ep.event == "event.notification.heartbeat"),
            "merging must NOT classify the inbound notification name as an \
             outbound pattern — that was the Subscribe-pattern-drift invariant",
        );
    }

    #[test]
    fn subscription_on_transport_without_a_subscribe_arm_rejected() {
        // The fail-closed gate, exercised on the transport that most
        // invites a false positive among those that still lack the arm:
        // `local` is implemented and its descriptor lists `PubSub`, so
        // "the mechanism looks generic" would let a subscription through
        // — but in-process direct dispatch has no subscription lifetime
        // to speak of, and a declaration pointed at it would build and
        // then silently deliver nothing, which is the §mesh-13
        // "delivered" claim going quietly false.
        //
        // DDS used to be this case and is deliberately no longer: its
        // subscribe and unsubscribe create and destroy the notification
        // reader, and `mesh_dds_machine_lifetime_subscribe_runtime` now
        // drives both from a deploy.yaml declaration. SOME/IP left for
        // the same reason earlier, covered on the success side by
        // `tests/mesh_someip_machine_lifetime_subscribe.rs`. The gate is
        // registry-driven, so this test follows the registry rather than
        // pinning any particular transport.
        let scxml = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="brake" initial="idle">
    <state id="idle">
        <transition event="event.notification.heartbeat" target="idle"/>
    </state>
</scxml>"##;
        let yaml = r##"version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: b.scxml
        bindings:
          "#motor":
            transport: local
        subscriptions:
          - event: event.notification.heartbeat
            source: "#motor"
      motor: { source: m.scxml }
"##;
        let deploy = parse_deploy_str(yaml).unwrap();
        let model = parse_model(scxml, "brake");
        let external = super::super::external::ExternalResolution::default();
        let subs = deploy.topology["ecu1"].machines["brake"]
            .subscriptions
            .clone();
        let err = build_resolved_targets(
            &TargetContributions {
                send_summary: &summary_for(&model),
                subscriptions: &subs,
            },
            &deploy,
            "brake",
            &external,
        )
        .expect_err("a transport with no subscribe arm must reject at topology");
        match err {
            TopologyError::MachineLifetimeSubscriptionUnsupported {
                machine,
                source_target,
                event,
                transport,
                realised_transports,
            } => {
                assert_eq!(machine, "brake");
                assert_eq!(source_target.as_str(), "#motor");
                assert_eq!(event, "event.notification.heartbeat");
                assert_eq!(transport, "local");
                // The alternatives clause is registry-derived, so the
                // rejected transport can never appear in its own repair
                // advice — the failure mode a hand-maintained list has.
                assert_eq!(
                    realised_transports,
                    crate::mesh::transport::machine_lifetime_subscribe_alternatives()
                );
                assert!(!realised_transports.contains("'local'"));
            }
            other => panic!("expected MachineLifetimeSubscriptionUnsupported, got {other:?}"),
        }
    }

    // ── Child sessions (SCE_MESH.md, Child Sessions in Mesh) ──

    /// A planner whose `list` invoke starts an inline child that sends to
    /// `#server`, and whose `idle` invoke starts one that sends to no peer.
    /// With `nested`, the list child talks to nobody itself and starts a
    /// grandchild, `inner`, that does.
    fn planner(nested: bool) -> SCXMLModel {
        let list_child = if nested {
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="run">
                 <state id="run">
                   <invoke type="scxml" id="inner">
                     <content>
                       <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="go">
                         <state id="go">
                           <onentry><send target="#server" event="hello"/></onentry>
                         </state>
                       </scxml>
                     </content>
                   </invoke>
                 </state>
               </scxml>"##
        } else {
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="run">
                 <state id="run">
                   <onentry><send target="#server" event="hello"/></onentry>
                 </state>
               </scxml>"##
        };
        let document = format!(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="work" name="planner">
                 <state id="work">
                   <invoke type="scxml" id="list"><content>{list_child}</content></invoke>
                   <invoke type="scxml" id="idle">
                     <content>
                       <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                         <state id="s"/>
                       </scxml>
                     </content>
                   </invoke>
                 </state>
               </scxml>"##
        );
        crate::parser::SCXMLParser::new()
            .parse_string(&document, "planner")
            .expect("the planner parses")
    }

    fn deploy_naming(children: &str) -> DeployConfig {
        parse_deploy_str(&format!(
            "version: \"1.0\"\ntopology:\n  phone:\n    machines:\n      planner: {{ source: planner.scxml }}\n{children}"
        ))
        .expect("the deploy parses")
    }

    #[test]
    fn a_site_whose_child_talks_is_read_from_the_child() {
        let sites = crate::host_processor_analyzer::child_mesh_sites(&planner(false));
        let ids: Vec<&str> = sites.iter().map(|s| s.invoke_id.as_str()).collect();
        assert_eq!(ids, vec!["list", "idle"]);
        assert!(sites[0].literal_id);
        assert_eq!(sites[0].documents, vec![String::new()]);
        assert!(sites[0].child.talks);
        assert!(sites[0].child.needs_router());
        assert!(!sites[1].child.needs_router());
    }

    #[test]
    fn a_talking_child_the_deploy_names_is_accepted() {
        let deploy =
            deploy_naming("      alice:\n        invoked_by: { machine: planner, invoke: list }\n");
        let sites = crate::host_processor_analyzer::child_mesh_sites(&planner(false));
        validate_child_session_sites(&deploy, "planner", &sites).expect("named");
    }

    #[test]
    fn a_talking_child_the_deploy_does_not_name_is_refused() {
        let deploy = deploy_naming("");
        let sites = crate::host_processor_analyzer::child_mesh_sites(&planner(false));
        match validate_child_session_sites(&deploy, "planner", &sites) {
            Err(crate::mesh::error::DeployError::ChildUndeclared { parent, invoke }) => {
                assert_eq!((parent.as_str(), invoke.as_str()), ("planner", "list"));
            }
            other => panic!("expected ChildUndeclared, got {other:?}"),
        }
    }

    #[test]
    fn an_entry_naming_an_invoke_the_parent_does_not_have_is_refused() {
        let deploy =
            deploy_naming("      alice:\n        invoked_by: { machine: planner, invoke: lst }\n");
        let sites = crate::host_processor_analyzer::child_mesh_sites(&planner(false));
        match validate_child_session_sites(&deploy, "planner", &sites) {
            Err(crate::mesh::error::DeployError::ChildUnknownInvoke {
                machine,
                invoke,
                candidates,
                ..
            }) => {
                assert_eq!(machine, "alice");
                assert_eq!(invoke, "lst");
                assert_eq!(candidates, vec!["list".to_string(), "idle".to_string()]);
            }
            other => panic!("expected ChildUnknownInvoke, got {other:?}"),
        }
    }

    #[test]
    fn an_entry_naming_an_invoke_with_a_generated_id_is_refused() {
        let deploy = deploy_naming(
            "      alice:\n        invoked_by: { machine: planner, invoke: _invoke_0 }\n",
        );
        let sites = [crate::model::ChildMeshSite {
            invoke_id: "_invoke_0".into(),
            literal_id: false,
            documents: vec![String::new()],
            child: crate::model::ChildMesh {
                talks: true,
                sites: Vec::new(),
            },
        }];
        match validate_child_session_sites(&deploy, "planner", &sites) {
            Err(crate::mesh::error::DeployError::ChildGeneratedId {
                machine, invoke, ..
            }) => {
                assert_eq!(machine, "alice");
                assert_eq!(invoke, "_invoke_0");
            }
            other => panic!("expected ChildGeneratedId, got {other:?}"),
        }
    }

    #[test]
    fn a_child_that_starts_a_talking_grandchild_needs_a_name_and_so_does_the_grandchild() {
        let sites = crate::host_processor_analyzer::child_mesh_sites(&planner(true));
        assert!(!sites[0].child.talks);
        assert!(sites[0].child.needs_router());

        // The child is unnamed: refused at the planner's site.
        match validate_child_session_sites(&deploy_naming(""), "planner", &sites) {
            Err(crate::mesh::error::DeployError::ChildUndeclared { parent, invoke }) => {
                assert_eq!((parent.as_str(), invoke.as_str()), ("planner", "list"));
            }
            other => panic!("expected ChildUndeclared at the planner, got {other:?}"),
        }
        // The child is named, the grandchild is not: refused at the child's.
        let child_only =
            deploy_naming("      alice:\n        invoked_by: { machine: planner, invoke: list }\n");
        match validate_child_session_sites(&child_only, "planner", &sites) {
            Err(crate::mesh::error::DeployError::ChildUndeclared { parent, invoke }) => {
                assert_eq!((parent.as_str(), invoke.as_str()), ("alice", "inner"));
            }
            other => panic!("expected ChildUndeclared at the child, got {other:?}"),
        }
        // Both are named.
        let both = deploy_naming(
            "      alice:\n        invoked_by: { machine: planner, invoke: list }\n      \
             inner:\n        invoked_by: { machine: alice, invoke: inner }\n",
        );
        validate_child_session_sites(&both, "planner", &sites).expect("both named");
    }

    // ── Keyed session pool (SCE_MESH.md section 14.4) ───────────

    /// A machine that serves `service.request.join` and `service.request.leave`,
    /// and answers neither by a schema until a test gives it some.
    const ROOMS_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="rooms" initial="open">
    <state id="open">
        <transition event="service.request.join" target="open"/>
        <transition event="service.request.leave service.request" target="open"/>
        <transition event="ping" target="open"/>
    </state>
</scxml>"##;

    /// A field `id` of an event schema, of `sce_type`.
    fn schema_field(
        id: &str,
        sce_type: crate::forge::value_type::ValueType,
    ) -> crate::forge::model::ForgeField<crate::forge::value_type::ValueType> {
        crate::forge::model::ForgeField {
            id: id.to_string(),
            sce_type,
            direction: crate::forge::model::Direction::In,
            expr: None,
            expr_spelling: None,
            expr_splices: None,
            quantity: None,
            max_size: None,
            limit: None,
            default_covers: Vec::new(),
            retain: None,
            initial: None,
            initial_spelling: None,
            since: None,
            optional_since: None,
            default: None,
            default_spelling: None,
            sensitivity: None,
            valid_time: false,
            link: None,
            lent: false,
            line: None,
        }
    }

    /// Give `model` the schema of `event` that declares `fields`, as an
    /// import of it would.
    fn import_schema(
        model: &mut SCXMLModel,
        event: &str,
        fields: Vec<crate::forge::model::ForgeField<crate::forge::value_type::ValueType>>,
    ) {
        model.imported_event_schemas.insert(
            event.to_string(),
            crate::forge::model::EventSchemaModel {
                name: event.replace('.', "_"),
                event_name: event.to_string(),
                fields,
                payload_none: false,
                datamodel_markers: Vec::new(),
                revision: None,
                source_location: None,
            },
        );
    }

    /// [`ROOMS_SCXML`] with `fields` as the schema of each of the two
    /// requests it serves; `None` leaves a request without one.
    fn rooms_with(
        join: Option<Vec<crate::forge::model::ForgeField<crate::forge::value_type::ValueType>>>,
        leave: Option<Vec<crate::forge::model::ForgeField<crate::forge::value_type::ValueType>>>,
    ) -> SCXMLModel {
        let mut model = parse_model(ROOMS_SCXML, "rooms");
        for (event, fields) in [
            ("service.request.join", join),
            ("service.request.leave", leave),
        ] {
            if let Some(fields) = fields {
                import_schema(&mut model, event, fields);
            }
        }
        model
    }

    fn text(max: u32) -> crate::forge::value_type::ValueType {
        crate::forge::value_type::TypeOf::Text {
            max: crate::forge::value_type::Bound::of(max),
        }
    }

    fn scalar(sce_type: crate::forge::model::SceType) -> crate::forge::value_type::ValueType {
        crate::forge::value_type::TypeOf::Scalar(sce_type)
    }

    fn sessions(key_from: &str) -> crate::mesh::deploy::SessionsConfig {
        crate::mesh::deploy::SessionsConfig {
            key_from: key_from.to_string(),
            idle_ms: 60_000,
            max_live: 500,
            max_inbox: 8,
            commit_delay_us: 250,
            position_from: None,
            tables: None,
        }
    }

    /// A pool keyed by a field reads it from every request the machine
    /// serves, by its full name (a descriptor that matches many is not one),
    /// and a key holds as many bytes as the widest of its types: a text's
    /// bound, an integer's digits with its sign.
    #[test]
    fn a_keyed_pool_holds_the_widest_key_its_requests_carry() {
        use crate::forge::model::SceType;
        let model = rooms_with(
            Some(vec![
                schema_field("who", text(8)),
                schema_field("room", text(12)),
            ]),
            Some(vec![schema_field("room", scalar(SceType::Int32))]),
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &sessions("data.room"), &model)
                .expect("a key of every request"),
            KeyedPool {
                key_from: crate::mesh::deploy::SessionKeySource::Field("room".to_string()),
                max_key_bytes: 12,
                idle_ms: 60_000,
                max_live: 500,
                max_inbox: 8,
                commit_delay_us: 250,
                follows: Vec::new(),
                followed: Vec::new(),
                position_field: None,
                observes: None,
                tables_by_rows: false,
            }
        );
        let model = rooms_with(
            Some(vec![schema_field("room", text(4))]),
            Some(vec![schema_field("room", scalar(SceType::Uint64))]),
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &sessions("data.room"), &model)
                .expect("a key of every request")
                .max_key_bytes,
            20
        );
        // A pool keyed by its client's name reads nothing of the document.
        assert_eq!(
            resolve_keyed_pool("rooms", &sessions("client"), &rooms_with(None, None))
                .expect("a client's name"),
            KeyedPool {
                key_from: crate::mesh::deploy::SessionKeySource::Client,
                max_key_bytes: crate::mesh::deploy::MAX_SESSION_KEY_BYTES,
                idle_ms: 60_000,
                max_live: 500,
                max_inbox: 8,
                commit_delay_us: 250,
                follows: Vec::new(),
                followed: Vec::new(),
                position_field: None,
                observes: None,
                tables_by_rows: false,
            }
        );
    }

    /// Each way the key field fails to be a key of every request is refused
    /// by name, against the first request it fails for.
    #[test]
    fn a_key_field_that_is_not_a_key_of_every_request_is_refused() {
        use crate::forge::model::SceType;
        use crate::mesh::error::{DeployError, SessionKeyFault};
        let refused =
            |model: &SCXMLModel| match resolve_keyed_pool("rooms", &sessions("data.room"), model) {
                Err(DeployError::SessionKeyNotInRequest {
                    machine,
                    field,
                    fault,
                }) => {
                    assert_eq!((machine.as_str(), field.as_str()), ("rooms", "room"));
                    fault
                }
                other => panic!("expected SessionKeyNotInRequest, got {other:?}"),
            };
        let room = || Some(vec![schema_field("room", text(8))]);
        assert_eq!(
            refused(&rooms_with(room(), None)),
            SessionKeyFault::NoSchema {
                event: "service.request.leave".to_string()
            }
        );
        assert_eq!(
            refused(&rooms_with(
                room(),
                Some(vec![schema_field("who", text(8))])
            )),
            SessionKeyFault::NoField {
                event: "service.request.leave".to_string()
            }
        );
        assert_eq!(
            refused(&rooms_with(
                room(),
                Some(vec![schema_field("room", scalar(SceType::Float64))])
            )),
            SessionKeyFault::NotAKey {
                event: "service.request.leave".to_string(),
                written_type: scalar(SceType::Float64).to_string(),
            }
        );
        assert_eq!(
            refused(&rooms_with(
                room(),
                Some(vec![schema_field(
                    "room",
                    crate::forge::value_type::TypeOf::Optional {
                        elem: Box::new(text(8))
                    }
                )])
            )),
            SessionKeyFault::NotAKey {
                event: "service.request.leave".to_string(),
                written_type: crate::forge::value_type::TypeOf::Optional {
                    elem: Box::new(text(8))
                }
                .to_string(),
            }
        );
        assert_eq!(
            refused(&rooms_with(
                room(),
                Some(vec![schema_field("room", text(257))])
            )),
            SessionKeyFault::TooLong {
                event: "service.request.leave".to_string(),
                max: 257,
            }
        );
        let serves_none = parse_model(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="rooms" initial="open">
    <state id="open"><transition event="ping" target="open"/></state>
</scxml>"##,
            "rooms",
        );
        assert_eq!(refused(&serves_none), SessionKeyFault::NoRequest);
        // A key source the parse refused is refused here the same way.
        assert!(matches!(
            resolve_keyed_pool("rooms", &sessions("room"), &serves_none),
            Err(DeployError::InvalidSessions { .. })
        ));
    }

    /// docs/adr/0116, D5: a pool's position field is read from the requests it
    /// serves that declare it, a `uint64` or an `optional<uint64>` in each, and
    /// a request that does not declare it carries none. Refused when no request
    /// declares it, when one declares it of another type, and on a pool keyed by
    /// its clients' names. Red if the field is not carried to the peer table or
    /// its type is not read.
    #[test]
    fn a_position_field_is_a_position_in_every_request_that_declares_it() {
        use crate::forge::model::SceType;
        use crate::mesh::error::DeployError;
        let positioned = |key_from: &str| crate::mesh::deploy::SessionsConfig {
            position_from: Some("data.after".to_string()),
            ..sessions(key_from)
        };
        let room = || schema_field("room", text(12));
        let model = rooms_with(
            Some(vec![room(), schema_field("after", scalar(SceType::Uint64))]),
            Some(vec![room()]),
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &positioned("data.room"), &model)
                .expect("a position of one request")
                .position_field,
            Some("after".to_string())
        );
        let model = rooms_with(
            Some(vec![
                room(),
                schema_field(
                    "after",
                    crate::forge::value_type::TypeOf::Optional {
                        elem: Box::new(scalar(SceType::Uint64)),
                    },
                ),
            ]),
            Some(vec![room(), schema_field("after", scalar(SceType::Uint64))]),
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &positioned("data.room"), &model)
                .expect("a position, or none, of every request")
                .position_field,
            Some("after".to_string())
        );
        let refused = |model: &SCXMLModel, key_from: &str| match resolve_keyed_pool(
            "rooms",
            &positioned(key_from),
            model,
        ) {
            Err(DeployError::InvalidSessions { machine, reason }) => {
                assert_eq!(machine, "rooms");
                reason
            }
            other => panic!("expected InvalidSessions, got {other:?}"),
        };
        let unpositioned = rooms_with(Some(vec![room()]), Some(vec![room()]));
        assert!(refused(&unpositioned, "data.room").contains("which no request the machine serves"));
        let narrow = rooms_with(
            Some(vec![room(), schema_field("after", scalar(SceType::Uint32))]),
            Some(vec![room()]),
        );
        assert!(refused(&narrow, "data.room").contains("which 'service.request.join' declares as"));
        assert!(refused(&unpositioned, "client").contains("keyed by its clients' names"));
        // docs/adr/0114, D4: a pool that keeps one session reads the position field of the
        // requests it serves as a pool keyed by a field does.
        let model = rooms_with(
            Some(vec![schema_field("after", scalar(SceType::Uint64))]),
            None,
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &positioned("none"), &model)
                .expect("a position of one request, and no key")
                .position_field,
            Some("after".to_string())
        );
        assert!(refused(&rooms_with(None, None), "none")
            .contains("which no request the machine serves"));
        // docs/adr/0116, "Amendment of 2026-12-25": an event a machine bound over the store sends
        // is read for a position as a request is, and holds one of a position's type.
        let told = |fields| {
            let mut model = rooms_with(None, None);
            model.imported_event_schemas.insert(
                "ask".to_string(),
                crate::forge::model::EventSchemaModel {
                    name: "ask".to_string(),
                    event_name: "ask".to_string(),
                    fields,
                    payload_none: false,
                    datamodel_markers: Vec::new(),
                    revision: None,
                    source_location: None,
                },
            );
            resolve_keyed_pool_following(
                "rooms",
                &positioned("none"),
                &model,
                &BTreeSet::new(),
                &StoredEvents {
                    sent: BTreeSet::from(["ask".to_string()]),
                    ..StoredEvents::default()
                },
                &BTreeSet::new(),
            )
        };
        assert_eq!(
            told(vec![schema_field("after", scalar(SceType::Uint64))])
                .expect("a position of an event over the store")
                .position_field,
            Some("after".to_string())
        );
        match told(vec![schema_field("after", text(8))]) {
            Err(DeployError::InvalidSessions { reason, .. }) => {
                assert!(reason.contains("which 'ask' declares as"), "{reason}");
            }
            other => panic!("expected InvalidSessions, got {other:?}"),
        }
    }

    /// docs/adr/0182, D2: what the machines bound to a pool over the store send it by its name
    /// is keyed by its `key_from`, as a request is. A pool that serves no request and is sent
    /// such events is keyed by them, its key as wide as the widest of theirs, and one of them
    /// that is no key refuses it. Red if what is sent by its name is not among what the key is
    /// read from.
    #[test]
    fn a_pool_is_keyed_by_what_is_sent_it_over_the_store() {
        use crate::mesh::error::{DeployError, SessionKeyFault};
        let mut model = parse_model(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="stock" initial="open">
    <state id="open"><transition event="stock.reserve stock.release" target="open"/></state>
</scxml>"##,
            "stock",
        );
        import_schema(
            &mut model,
            "stock.reserve",
            vec![schema_field("item", text(12))],
        );
        import_schema(
            &mut model,
            "stock.release",
            vec![schema_field("item", text(20))],
        );
        let sent: BTreeSet<String> = ["stock.reserve", "stock.release"]
            .map(str::to_string)
            .into_iter()
            .collect();
        let resolve = |model: &SCXMLModel, sent: &BTreeSet<String>| {
            resolve_keyed_pool_following(
                "stock",
                &sessions("data.item"),
                model,
                &BTreeSet::new(),
                &StoredEvents {
                    by_name: sent.clone(),
                    sent: sent.clone(),
                },
                &BTreeSet::new(),
            )
        };
        let pool = resolve(&model, &sent).expect("a key of every event sent it");
        assert_eq!(pool.max_key_bytes, 20);
        assert!(pool.followed.is_empty(), "{pool:?}");

        let fault = |model: &SCXMLModel, sent: &BTreeSet<String>| match resolve(model, sent) {
            Err(DeployError::SessionKeyNotInRequest { fault, .. }) => fault,
            other => panic!("expected SessionKeyNotInRequest, got {other:?}"),
        };
        assert_eq!(fault(&model, &BTreeSet::new()), SessionKeyFault::NoRequest);
        import_schema(
            &mut model,
            "stock.release",
            vec![schema_field("order", text(20))],
        );
        assert_eq!(
            fault(&model, &sent),
            SessionKeyFault::NoField {
                event: "stock.release".to_string()
            }
        );
    }

    /// docs/adr/0114, D4 (amended 2026-11-28): a pool whose `key_from` is `none` keeps one
    /// session, whose key is the empty key, so it reads no field of a request or of a followed
    /// entry: requests with no schema, and a document that serves none, are no refusal, and its
    /// key holds no byte. An entry it follows whose schema the document does not import is
    /// refused, since nothing says the record it is read by. Red if the pool is held to a key
    /// field, or a followed entry is let through without its record.
    #[test]
    fn a_pool_that_keeps_one_session_reads_no_key() {
        use crate::mesh::error::DeployError;
        let one = KeyedPool {
            key_from: crate::mesh::deploy::SessionKeySource::One,
            max_key_bytes: 0,
            idle_ms: 60_000,
            max_live: 500,
            max_inbox: 8,
            commit_delay_us: 250,
            follows: Vec::new(),
            followed: Vec::new(),
            position_field: None,
            observes: None,
            tables_by_rows: false,
        };
        assert_eq!(
            resolve_keyed_pool("rooms", &sessions("none"), &rooms_with(None, None))
                .expect("requests with no schema, and no key read from them"),
            one
        );
        let serves_none = parse_model(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="rooms" initial="open">
    <state id="open"><transition event="ping" target="open"/></state>
</scxml>"##,
            "rooms",
        );
        assert_eq!(
            resolve_keyed_pool("rooms", &sessions("none"), &serves_none)
                .expect("a document that serves no request"),
            one
        );
        let followed: BTreeSet<String> = ["room.booked".to_string()].into_iter().collect();
        match resolve_keyed_pool_following(
            "rooms",
            &sessions("none"),
            &serves_none,
            &followed,
            &StoredEvents::default(),
            &BTreeSet::new(),
        ) {
            Err(DeployError::InvalidSessions { machine, reason }) => {
                assert_eq!(machine, "rooms");
                assert!(
                    reason.contains("'room.booked', which no event schema the document imports"),
                    "{reason}"
                );
            }
            other => panic!("expected InvalidSessions, got {other:?}"),
        }
    }

    /// docs/adr/0249, D1 and D8: a pool keeps the tables of its machine by their rows where the
    /// deployment says so of a `sce-static` document that declares a map or a set, wherever it stands
    /// among its variables, and is refused by name on every other document. Red if a deployment that
    /// asks it of a document with no table is taken, whose sessions would then be kept whole unsaid.
    #[test]
    fn a_pool_keeps_the_tables_its_document_declares_by_their_rows() {
        use crate::mesh::error::DeployError;
        let by_rows = crate::mesh::deploy::SessionsConfig {
            tables: Some(crate::mesh::deploy::SessionTables::Rows),
            ..sessions("none")
        };
        let document = |datamodel: &str, variables: &str| {
            parse_model(
                &format!(
                    r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       datamodel="{datamodel}" name="rooms" initial="open">
  {variables}
  <state id="open"/>
</scxml>"##
                ),
                "rooms",
            )
        };
        let of_static = |variables: &str| {
            document(
                "sce-static",
                &format!("<datamodel>{COUNT}{variables}</datamodel>"),
            )
        };
        const COUNT: &str = r#"<data id="count" sce:type="uint32" expr="0"/>"#;
        const SEATS: &str = r#"<data id="seats" sce:type="map&lt;uint32, uint32&gt;[4]"/>"#;
        const NAMES: &str = r#"<data id="names" sce:type="set&lt;string[8]&gt;[4]"/>"#;
        const LOG: &str = r#"<data id="log" sce:type="list&lt;uint32&gt;[4]"/>"#;
        // docs/adr/0153, D4: a table whose rows hold a reference to a blob stays in the
        // state, which names every blob it reaches.
        const SHOWN: &str = r#"<data id="shown" sce:type="map&lt;uint32, record:Photo&gt;[4]"
            sce:max-size="photo_bytes=10"/>"#;
        let of_photos = |variables: &str| {
            let dir = tempfile::tempdir().expect("a directory");
            let path = dir.path().join("rooms.scxml");
            let text = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       datamodel="sce-static" name="rooms" initial="open">
  <sce:import kind="event-schema" src="sce:std/host/blob_ref.scxml" as="Photo"/>
  <datamodel>{COUNT}{variables}</datamodel>
  <state id="open"/>
</scxml>"#
            );
            std::fs::write(&path, text).expect("the document is written");
            crate::parser::SCXMLParser::new()
                .parse_file(path.to_str().expect("a UTF-8 path"))
                .expect("parse")
        };
        let mixed = of_photos(&format!("{SHOWN}{SEATS}"));
        let rows: Vec<_> = mixed.row_tables().map(|var| var.id.as_str()).collect();
        assert_eq!(rows, ["seats"]);
        assert!(
            resolve_keyed_pool("rooms", &by_rows, &mixed)
                .expect("a document of a table kept by its rows")
                .tables_by_rows
        );
        for table in [SEATS, NAMES] {
            let model = of_static(table);
            let pool =
                resolve_keyed_pool("rooms", &by_rows, &model).expect("a document of a table");
            assert!(pool.tables_by_rows, "{table}");
            let pool = resolve_keyed_pool("rooms", &sessions("none"), &model).expect("kept whole");
            assert!(!pool.tables_by_rows, "{table}");
        }
        for (model, said) in [
            (
                of_static(LOG),
                "declares no `map` and no `set` variable; take",
            ),
            (
                of_photos(SHOWN),
                "no `set` variable but one that holds a reference to a blob",
            ),
            (document("null", ""), "data model is 'null'"),
        ] {
            match resolve_keyed_pool("rooms", &by_rows, &model) {
                Err(DeployError::InvalidSessions { machine, reason }) => {
                    assert_eq!(machine, "rooms");
                    assert!(reason.contains(said), "{reason}");
                }
                other => panic!("{said}: expected InvalidSessions, got {other:?}"),
            }
        }
    }

    /// docs/adr/0114, D4 and D6: the events of the entries of the observed
    /// streams a machine follows are those of the streams' schemas, and a
    /// machine it follows gives none of them: no machine of the deployment
    /// writes an observed stream. Turns red if a fact of a followed machine
    /// is read as an entry of an observed stream, a schema of a stream is
    /// left out, or a machine that follows no stream is given an entry of
    /// one.
    #[test]
    fn the_entries_of_an_observed_stream_are_of_no_machine() {
        let fixtures = Path::new(crate::PACKAGE_DIR).join("tests/fixtures/formal_properties");
        let deploy = parse_deploy_str(
            r#"
version: "1.0"
streams:
  receipts:
    schemas: [shelf_voided.scxml, shelf_added.scxml]
topology:
  store:
    machines:
      stock:
        source: shelf_stock.scxml
        sessions: { key_from: none, idle_ms: 60000 }
        journal: true
      tally:
        source: shelf_tally.scxml
        sessions: { key_from: none, idle_ms: 60000 }
        follows: [stock, receipts]
"#,
        )
        .expect("a journal, its follower and a stream");
        let observed = |machine: &str| -> Vec<String> {
            observed_entry_events(machine, &deploy, &fixtures)
                .expect("each schema of the stream is read")
                .into_iter()
                .collect()
        };
        // The stock says `shelf.removed` too, which no stream holds.
        assert_eq!(observed("tally"), ["shelf.added", "shelf.voided"]);
        assert!(observed("stock").is_empty());
        assert!(observed("nobody").is_empty());
        assert_eq!(followed_names("tally", &deploy), ["stock", "receipts"]);
        assert!(followed_names("nobody", &deploy).is_empty());

        // docs/adr/0243, D5: the same entries by the journal each is of, and
        // their union is what the machine follows.
        let reading = crate::DocumentReading::default();
        let journals = followed_journal_entries("tally", &deploy, &fixtures, &reading)
            .expect("each followed journal is read");
        let named = |events: &[&str]| -> BTreeSet<String> {
            events.iter().map(|event| event.to_string()).collect()
        };
        assert_eq!(
            journals,
            BTreeMap::from([
                (
                    "receipts".to_string(),
                    named(&["shelf.added", "shelf.voided"])
                ),
                (
                    "stock".to_string(),
                    named(&["shelf.added", "shelf.removed", "shelf.voided"])
                ),
            ])
        );
        assert_eq!(
            followed_entry_events("tally", &deploy, &fixtures, &reading)
                .expect("each followed journal is read"),
            named(&["shelf.added", "shelf.removed", "shelf.voided"])
        );
        assert!(
            followed_journal_entries("nobody", &deploy, &fixtures, &reading)
                .expect("nothing is followed")
                .is_empty()
        );
    }

    /// docs/adr/0238, step 8: a stream may name an event schema of the standard
    /// library, which no file beside deploy.yaml has to hold. Red where the
    /// schema is looked for in the deployment's folder.
    #[test]
    fn a_stream_may_hold_the_records_of_a_schema_of_the_library() {
        let deploy = parse_deploy_str(
            r#"
version: "1.0"
streams:
  lists:
    schemas: [sce:std/shared/record_member.scxml]
topology:
  store:
    machines:
      view:
        source: view.scxml
        sessions: { key_from: none, idle_ms: 60000 }
        follows: [lists]
"#,
        )
        .expect("a stream of a schema of the library");
        let entries = observed_entry_events("view", &deploy, Path::new("/no/such/folder"))
            .expect("the schema is read from the library");
        assert_eq!(
            entries.into_iter().collect::<Vec<_>>(),
            ["record_list.member"]
        );
    }
}
