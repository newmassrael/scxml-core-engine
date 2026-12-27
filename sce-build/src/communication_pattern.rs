// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How two peers talk over a binding of a mesh, which its scheme and its options
//! say, and what the transport of a pattern has to be able to do.

use std::fmt;

/// The family of SOME/IP numeric slot a pattern binds to.
///
/// Every recognized pattern maps to exactly one kind (see
/// [`CommunicationPattern::someip_field`]). The kind is what
/// resolution, validation, and codegen dispatch on — not the raw
/// pattern, and not the probing of which `Option` field happens
/// to be populated.
///
/// `EventGroup` additionally requires a contained `event_id`; the
/// tagged-enum per-event value type (`topology::SomeipEventIds`)
/// carries both as part of the same variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SomeipFieldKind {
    /// RPC/FireForget methods (`services[*].methods[*]`).
    Method,
    /// Subscribe/Notification event groups (`services[*].eventgroups[*]`).
    EventGroup,
    /// Field read (`services[*].methods[*]` treated as getter).
    Getter,
    /// Field write (`services[*].methods[*]` treated as setter).
    Setter,
}

/// Communication patterns recognized from SCXML `<send event="...">` names.
///
/// Convention: the event name prefix determines the pattern. For example,
/// `service.request.brake_status` has prefix `service.request` and is
/// recognized as `ServiceRequest`. Events without a known prefix are
/// application-specific and not subject to pattern capability validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommunicationPattern {
    /// `service.request` — Request/Response, expects reply (method call, RPC).
    ServiceRequest,
    /// `service.response` — Reply to a prior request (method return).
    ServiceResponse,
    /// `service.fire_forget` — One-way send, no reply expected.
    FireForget,
    /// `event.subscribe` — Register interest in a topic/event group (Pub/Sub setup).
    Subscribe,
    /// `event.unsubscribe` — Cancel interest in a topic/event group (Pub/Sub teardown).
    /// Lifecycle-emitted by codegen for auto-symmetry (`<onexit>` unsubscribe
    /// paired with `<onentry>` subscribe — SCE_MESH.md §mesh-13). Authors may also
    /// write explicit `<send event="event.unsubscribe.*">` when auto-symmetry
    /// does not apply (conditional subscribe, manual lifecycle management).
    Unsubscribe,
    /// `event.notification` — Received event from subscription (Pub/Sub delivery).
    Notification,
    /// `field.get` — Read a named data field (property access).
    FieldGet,
    /// `field.set` — Write a named data field (property access).
    FieldSet,
    /// `field.notify` — Reply to a prior `field.get`/`field.set` (paired response).
    /// SCE_MESH.md §mesh-8.3: server-role machines emit `<raise event="field.notify.X">`
    /// after handling a field access request. The build-time
    /// `inject_server_response_sends` appends a synthetic `<send>` alongside
    /// the raise so the transport layer routes the response through
    /// `handleServerResponse` (SOME/IP `create_response`, Zenoh `Query::reply`).
    /// From the client's perspective the event arrives inbound-only — it is
    /// never authored as a `<send>` in client SCXML.
    FieldNotify,
}

impl CommunicationPattern {
    /// Every variant, in a stable order suitable for iteration.
    ///
    /// Consumers that want to scan every pattern (e.g. `detect_pattern`) do
    /// so through this constant instead of rewriting match arms — there is
    /// one place to add a variant when the vocabulary grows.
    pub const ALL: &'static [Self] = &[
        Self::FireForget,
        Self::ServiceRequest,
        Self::ServiceResponse,
        Self::Subscribe,
        Self::Unsubscribe,
        Self::Notification,
        Self::FieldGet,
        Self::FieldSet,
        Self::FieldNotify,
    ];

    /// The reserved event-name prefix that identifies this pattern.
    ///
    /// Single source of truth for the pattern vocabulary — `Display`,
    /// `match_suffix`, and `infer_reply_event` all derive from this value.
    /// `const fn` so the compiler can fold it at call sites.
    pub const fn prefix_str(self) -> &'static str {
        match self {
            Self::FireForget => "service.fire_forget",
            Self::ServiceRequest => "service.request",
            Self::ServiceResponse => "service.response",
            Self::Subscribe => "event.subscribe",
            Self::Unsubscribe => "event.unsubscribe",
            Self::Notification => "event.notification",
            Self::FieldGet => "field.get",
            Self::FieldSet => "field.set",
            Self::FieldNotify => "field.notify",
        }
    }

    /// The transport capability category this pattern requires.
    pub fn required_capability(self) -> TransportCapability {
        match self {
            Self::ServiceRequest | Self::ServiceResponse => TransportCapability::RequestReply,
            Self::FireForget => TransportCapability::FireForget,
            Self::Subscribe | Self::Unsubscribe | Self::Notification => TransportCapability::PubSub,
            Self::FieldGet | Self::FieldSet | Self::FieldNotify => TransportCapability::FieldAccess,
        }
    }

    /// Which SOME/IP numeric-ID slot this pattern requires at runtime, or
    /// `None` if the pattern addresses no dedicated slot.
    ///
    /// Single source of truth for "pattern → required SOME/IP field" —
    /// resolution fan-out, validation, and codegen dispatch all read this
    /// instead of duplicating a `match` over `CommunicationPattern` (or
    /// worse, over `PatternKind` wire values). Adding a new pattern variant
    /// is a single edit here.
    ///
    /// Returns `None` for patterns whose transport realisation piggybacks on
    /// another pattern's slot rather than reserving one of its own. Currently
    /// only `FieldNotify`: it is emitted as the reply to a FieldGet/FieldSet
    /// request and rides the transport's reply channel (SOME/IP
    /// `create_response`, Zenoh `Query::reply`) — no getter/setter/method
    /// slot is required or consulted. Callers that previously relied on the
    /// infallible return consult `Option::expect` with a context-specific
    /// message when the pattern is provably slot-bearing at the call site
    /// (e.g. after a `detect_pattern` match that excludes `FieldNotify`).
    pub fn someip_field(self) -> Option<SomeipFieldKind> {
        use crate::communication_pattern::SomeipFieldKind::*;
        Some(match self {
            Self::FireForget | Self::ServiceRequest | Self::ServiceResponse => Method,
            Self::Subscribe | Self::Unsubscribe | Self::Notification => EventGroup,
            Self::FieldGet => Getter,
            Self::FieldSet => Setter,
            Self::FieldNotify => return None,
        })
    }

    /// If `event` belongs to this pattern — either the bare prefix or
    /// `<prefix>.<suffix>` — return the suffix (empty for the bare form).
    /// Otherwise `None`. Boundary check is strict: `service.requestX`
    /// does not match `ServiceRequest` because `X` is not preceded by `.`.
    pub fn match_suffix(self, event: &str) -> Option<&str> {
        let prefix = self.prefix_str();
        if event == prefix {
            return Some("");
        }
        event.strip_prefix(prefix)?.strip_prefix('.')
    }

    /// Wire value corresponding to the C++ `SCE::Mesh::PatternKind` enum.
    ///
    /// Single source of truth for the Rust → C++ wire value mapping.
    /// Values MUST match `sce/include/mesh/PatternKind.h`; any drift is caught
    /// by the C++ static_asserts in that header.
    ///
    /// `CommunicationPattern` covers every C++ `PatternKind` variant 1:1.
    /// `FieldNotify` is paired with `FieldGet`/`FieldSet` on the server side —
    /// the server-role machine raises `field.notify.X` after handling a
    /// field access request, mirroring the `ServiceRequest` →
    /// `ServiceResponse` relationship.
    pub fn wire_value(self) -> u16 {
        match self {
            Self::FireForget => 1,
            Self::ServiceRequest => 2,
            Self::ServiceResponse => 3,
            Self::Subscribe => 4,
            Self::Unsubscribe => 5,
            Self::Notification => 6,
            Self::FieldGet => 7,
            Self::FieldSet => 8,
            Self::FieldNotify => 9,
        }
    }

    /// Inverse of [`Self::wire_value`]. Returns `None` for wire values that are
    /// not recognized.
    ///
    /// Consumers that need to recover the symbolic pattern from a cached
    /// `pattern_kind_value` (e.g. validators) go through this — no open-coded
    /// wire → variant `match` elsewhere.
    pub fn from_wire(v: u16) -> Option<Self> {
        Self::ALL.iter().copied().find(|p| p.wire_value() == v)
    }

    /// Derive the paired reply event name for an RPC request by convention
    /// (SCE_MESH.md §mesh-13 path B). Returns `None` for patterns that have no
    /// reply semantics or for events that do not match this variant's prefix.
    ///
    /// Only `ServiceRequest` has a paired reply under path B — other
    /// patterns either never reply (`FireForget`, `FieldSet`, `Subscribe`,
    /// `Unsubscribe`) or ARE the reply themselves (`ServiceResponse`,
    /// `Notification`, `FieldGet`).  The paired reply is built from
    /// `ServiceResponse.prefix_str()`; no literal strings are duplicated.
    pub fn infer_reply_event(self, event: &str) -> Option<String> {
        if self != Self::ServiceRequest {
            return None;
        }
        let suffix = self.match_suffix(event)?;
        let resp = Self::ServiceResponse.prefix_str();
        Some(if suffix.is_empty() {
            resp.to_string()
        } else {
            format!("{resp}.{suffix}")
        })
    }
}

impl fmt::Display for CommunicationPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.prefix_str())
    }
}

/// Detect communication pattern from event name prefix convention.
///
/// SCE_MESH.md §mesh-13 path B (SCXML purity): pattern annotations are no longer
/// carried as `sce:pattern` attributes. The event name itself is the pattern
/// declaration — the reserved prefixes returned by `prefix_str` form the
/// stable vocabulary that SCXML authors commit to.
///
/// Matching rules (delegated to `CommunicationPattern::match_suffix`):
///   - Exact match: `"service.request"` → Some(ServiceRequest)
///   - Prefix + dot: `"service.request.brake_status"` → Some(ServiceRequest)
///   - No match: `"brake.activate"` → None (application-specific event)
///
/// No two reserved prefixes share a common prefix, so variant iteration
/// order is irrelevant for correctness.
pub fn detect_pattern(event: &str) -> Option<CommunicationPattern> {
    CommunicationPattern::ALL
        .iter()
        .copied()
        .find(|p| p.match_suffix(event).is_some())
}

/// Transport capability categories (SCE_MESH.md Section 8.2).
///
/// Each transport declares which capability categories it supports.
/// Pattern validation checks that the detected pattern's required
/// capability is in the transport's supported set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportCapability {
    /// Request/Response: method call, RPC, service invocation.
    RequestReply,
    /// Fire-and-forget: one-way send. Supported by every transport between two machines; the
    /// client of an HTTP API is sent nothing but the answer to its request.
    FireForget,
    /// Pub/Sub: topic subscription and event notification.
    PubSub,
    /// Field access: named data field read/write.
    FieldAccess,
}

impl fmt::Display for TransportCapability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RequestReply => write!(f, "request/reply"),
            Self::FireForget => write!(f, "fire-and-forget"),
            Self::PubSub => write!(f, "pub/sub"),
            Self::FieldAccess => write!(f, "field access"),
        }
    }
}
