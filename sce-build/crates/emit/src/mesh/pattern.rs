// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Mesh Communication Pattern Semantics (SCE_MESH.md Section 8.1).
//
// Transport-agnostic event vocabulary that SCXML authors use. Each transport
// template maps these patterns to native API calls. Pattern detection from
// `<send event="...">` enables build-time validation that the bound transport
// supports the required communication pattern (Section 8.2).

pub use crate::communication_pattern::{detect_pattern, CommunicationPattern, SomeipFieldKind};
use std::fmt;

use super::transport::TransportCapability;

// ── SOME/IP field kinds ─────────────────────────────────────

// ── Communication patterns ──────────────────────────────────

/// Derive the paired unsubscribe event name from a subscribe event name.
///
/// `event.subscribe.X` → `Some("event.unsubscribe.X")`
/// `event.subscribe`   → `Some("event.unsubscribe")`
/// anything else        → `None`
///
/// SCE_MESH.md §mesh-13 auto-symmetry: the topology analyzer uses this to
/// synthesize `<onexit>` unsubscribe sends from `<onentry>` subscribe sends.
pub fn subscribe_to_unsubscribe(event: &str) -> Option<String> {
    let suffix = CommunicationPattern::Subscribe.match_suffix(event)?;
    let unsub = CommunicationPattern::Unsubscribe.prefix_str();
    Some(if suffix.is_empty() {
        unsub.to_string()
    } else {
        format!("{unsub}.{suffix}")
    })
}

// ── Wire value constants (C++ PatternKind.h mirror) ─────────
//
// Wire-stable values used by codegen for pattern category detection. Mirrors
// PatternKind.h exactly. Never reuse once shipped. Use these instead of
// literal magic numbers when comparing against encoded wire values.

/// `PatternKind::FireForget` wire value.
pub const WIRE_FIRE_FORGET: u16 = 1;
/// `PatternKind::RpcRequest` wire value.
pub const WIRE_RPC_REQUEST: u16 = 2;
/// `PatternKind::RpcReply` wire value.
pub const WIRE_RPC_REPLY: u16 = 3;
/// `PatternKind::EventSubscribe` wire value.
pub const WIRE_EVENT_SUBSCRIBE: u16 = 4;
/// `PatternKind::EventUnsubscribe` wire value.
pub const WIRE_EVENT_UNSUBSCRIBE: u16 = 5;
/// `PatternKind::EventNotify` wire value.
pub const WIRE_EVENT_NOTIFY: u16 = 6;
/// `PatternKind::FieldRead` wire value.
pub const WIRE_FIELD_READ: u16 = 7;
/// `PatternKind::FieldWrite` wire value.
pub const WIRE_FIELD_WRITE: u16 = 8;
/// `PatternKind::FieldNotify` wire value.
pub const WIRE_FIELD_NOTIFY: u16 = 9;

// ── Pattern detection ───────────────────────────────────────

// ── Pattern violation ───────────────────────────────────────

/// A single pattern/transport capability mismatch detected at build time.
///
/// Produced by `validate_pattern_capability()` in topology.rs. When non-empty,
/// the mesh pipeline emits a build error (not a warning) per SCE_MESH.md §mesh-8.2.
#[derive(Debug, Clone)]
pub struct PatternViolation {
    /// The state containing the `<send>`.
    pub state: String,
    /// The target of the `<send>` (e.g. "#motor").
    pub target: super::target::TargetId,
    /// The event name of the `<send>`.
    pub event: String,
    /// The detected communication pattern.
    pub pattern: CommunicationPattern,
    /// The required capability that the transport lacks.
    pub required: TransportCapability,
    /// The transport type from deploy.yaml.
    pub transport: String,
}

impl fmt::Display for PatternViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "send target=\"{}\" event=\"{}\" uses pattern '{}' (requires {} capability), \
             but transport '{}' does not support it",
            self.target, self.event, self.pattern, self.required, self.transport
        )
    }
}

// ── Tests ───────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── detect_pattern (convention-only) ──────────────────

    #[test]
    fn detect_exact_service_request() {
        assert_eq!(
            detect_pattern("service.request"),
            Some(CommunicationPattern::ServiceRequest)
        );
    }

    #[test]
    fn detect_prefixed_service_request() {
        assert_eq!(
            detect_pattern("service.request.brake_status"),
            Some(CommunicationPattern::ServiceRequest)
        );
    }

    #[test]
    fn detect_service_response() {
        assert_eq!(
            detect_pattern("service.response"),
            Some(CommunicationPattern::ServiceResponse)
        );
        assert_eq!(
            detect_pattern("service.response.brake_status"),
            Some(CommunicationPattern::ServiceResponse)
        );
    }

    #[test]
    fn detect_fire_forget() {
        assert_eq!(
            detect_pattern("service.fire_forget"),
            Some(CommunicationPattern::FireForget)
        );
        assert_eq!(
            detect_pattern("service.fire_forget.motor_cmd"),
            Some(CommunicationPattern::FireForget)
        );
    }

    #[test]
    fn detect_subscribe() {
        assert_eq!(
            detect_pattern("event.subscribe"),
            Some(CommunicationPattern::Subscribe)
        );
        assert_eq!(
            detect_pattern("event.subscribe.speed_updates"),
            Some(CommunicationPattern::Subscribe)
        );
    }

    #[test]
    fn detect_unsubscribe() {
        assert_eq!(
            detect_pattern("event.unsubscribe"),
            Some(CommunicationPattern::Unsubscribe)
        );
        assert_eq!(
            detect_pattern("event.unsubscribe.speed_updates"),
            Some(CommunicationPattern::Unsubscribe)
        );
    }

    #[test]
    fn detect_notification() {
        assert_eq!(
            detect_pattern("event.notification"),
            Some(CommunicationPattern::Notification)
        );
        assert_eq!(
            detect_pattern("event.notification.speed_changed"),
            Some(CommunicationPattern::Notification)
        );
    }

    #[test]
    fn detect_field_get() {
        assert_eq!(
            detect_pattern("field.get"),
            Some(CommunicationPattern::FieldGet)
        );
        assert_eq!(
            detect_pattern("field.get.vehicle_speed"),
            Some(CommunicationPattern::FieldGet)
        );
    }

    #[test]
    fn detect_field_set() {
        assert_eq!(
            detect_pattern("field.set"),
            Some(CommunicationPattern::FieldSet)
        );
        assert_eq!(
            detect_pattern("field.set.target_speed"),
            Some(CommunicationPattern::FieldSet)
        );
    }

    #[test]
    fn detect_none_for_application_events() {
        assert_eq!(detect_pattern("brake.activate"), None);
        assert_eq!(detect_pattern("motor.start"), None);
        assert_eq!(detect_pattern("error.communication"), None);
    }

    #[test]
    fn detect_none_for_partial_prefix() {
        assert_eq!(detect_pattern("service.requestX"), None);
        assert_eq!(detect_pattern("field.getAll"), None);
        assert_eq!(detect_pattern("event.subscribeNow"), None);
    }

    #[test]
    fn detect_none_for_empty_event() {
        assert_eq!(detect_pattern(""), None);
    }

    // ── CommunicationPattern::infer_reply_event ────────────

    #[test]
    fn infer_reply_event_from_request_prefix() {
        assert_eq!(
            CommunicationPattern::ServiceRequest
                .infer_reply_event("service.request.compute_force")
                .as_deref(),
            Some("service.response.compute_force")
        );
    }

    #[test]
    fn infer_reply_event_exact_prefix() {
        assert_eq!(
            CommunicationPattern::ServiceRequest
                .infer_reply_event("service.request")
                .as_deref(),
            Some("service.response")
        );
    }

    #[test]
    fn infer_reply_event_none_for_non_request_pattern() {
        // The method is only meaningful on ServiceRequest; every other
        // variant returns None regardless of the event string.
        for p in [
            CommunicationPattern::ServiceResponse,
            CommunicationPattern::FireForget,
            CommunicationPattern::Subscribe,
            CommunicationPattern::Unsubscribe,
            CommunicationPattern::Notification,
            CommunicationPattern::FieldGet,
            CommunicationPattern::FieldSet,
            CommunicationPattern::FieldNotify,
        ] {
            assert_eq!(
                p.infer_reply_event("service.request.x"),
                None,
                "pattern {p:?} must not produce a reply"
            );
        }
    }

    #[test]
    fn infer_reply_event_none_for_non_request_event_name() {
        let req = CommunicationPattern::ServiceRequest;
        assert_eq!(req.infer_reply_event("service.response.x"), None);
        assert_eq!(req.infer_reply_event("event.subscribe.status"), None);
        assert_eq!(req.infer_reply_event("brake.activate"), None);
    }

    #[test]
    fn infer_reply_event_none_for_partial_prefix_match() {
        // "service.requestX" is not a valid request event (no dot separator).
        let req = CommunicationPattern::ServiceRequest;
        assert_eq!(req.infer_reply_event("service.requestX"), None);
    }

    // ── required_capability ─────────────────────────────────

    #[test]
    fn request_response_capability() {
        assert_eq!(
            CommunicationPattern::ServiceRequest.required_capability(),
            TransportCapability::RequestReply
        );
        assert_eq!(
            CommunicationPattern::ServiceResponse.required_capability(),
            TransportCapability::RequestReply
        );
    }

    #[test]
    fn fire_forget_capability() {
        assert_eq!(
            CommunicationPattern::FireForget.required_capability(),
            TransportCapability::FireForget
        );
    }

    #[test]
    fn pubsub_capability() {
        assert_eq!(
            CommunicationPattern::Subscribe.required_capability(),
            TransportCapability::PubSub
        );
        assert_eq!(
            CommunicationPattern::Unsubscribe.required_capability(),
            TransportCapability::PubSub
        );
        assert_eq!(
            CommunicationPattern::Notification.required_capability(),
            TransportCapability::PubSub
        );
    }

    #[test]
    fn field_access_capability() {
        assert_eq!(
            CommunicationPattern::FieldGet.required_capability(),
            TransportCapability::FieldAccess
        );
        assert_eq!(
            CommunicationPattern::FieldSet.required_capability(),
            TransportCapability::FieldAccess
        );
        assert_eq!(
            CommunicationPattern::FieldNotify.required_capability(),
            TransportCapability::FieldAccess
        );
    }

    // ── someip_field ────────────────────────────────────────

    #[test]
    fn someip_field_method_family() {
        use SomeipFieldKind::Method;
        assert_eq!(
            CommunicationPattern::FireForget.someip_field(),
            Some(Method)
        );
        assert_eq!(
            CommunicationPattern::ServiceRequest.someip_field(),
            Some(Method)
        );
        assert_eq!(
            CommunicationPattern::ServiceResponse.someip_field(),
            Some(Method)
        );
    }

    #[test]
    fn someip_field_event_group_family() {
        use SomeipFieldKind::EventGroup;
        assert_eq!(
            CommunicationPattern::Subscribe.someip_field(),
            Some(EventGroup)
        );
        assert_eq!(
            CommunicationPattern::Unsubscribe.someip_field(),
            Some(EventGroup)
        );
        assert_eq!(
            CommunicationPattern::Notification.someip_field(),
            Some(EventGroup)
        );
    }

    #[test]
    fn someip_field_getter_setter_family() {
        use SomeipFieldKind::{Getter, Setter};
        assert_eq!(CommunicationPattern::FieldGet.someip_field(), Some(Getter));
        assert_eq!(CommunicationPattern::FieldSet.someip_field(), Some(Setter));
    }

    #[test]
    fn someip_field_none_for_field_notify() {
        // FieldNotify rides the getter/setter reply path
        // (`create_response` / `Query::reply`) and does not reserve a
        // dedicated SOME/IP slot. The `None` return lets callers short-
        // circuit binding/validation logic instead of probing placeholder
        // slot kinds that would mislead future readers.
        assert_eq!(CommunicationPattern::FieldNotify.someip_field(), None);
    }

    #[test]
    fn someip_field_exhaustive_across_all_variants() {
        // Exercise the call on every variant in the ALL catalogue so a
        // future variant added to `ALL` without a match arm in
        // `someip_field` fails compilation (and thus this test) instead of
        // panicking in prod.
        for p in CommunicationPattern::ALL.iter().copied() {
            let _ = p.someip_field();
        }
    }

    // ── Display ─────────────────────────────────────────────

    // ── subscribe_to_unsubscribe ──────────────────────────────

    #[test]
    fn subscribe_to_unsubscribe_with_suffix() {
        assert_eq!(
            subscribe_to_unsubscribe("event.subscribe.brake_status"),
            Some("event.unsubscribe.brake_status".to_string())
        );
    }

    #[test]
    fn subscribe_to_unsubscribe_bare_prefix() {
        assert_eq!(
            subscribe_to_unsubscribe("event.subscribe"),
            Some("event.unsubscribe".to_string())
        );
    }

    #[test]
    fn subscribe_to_unsubscribe_none_for_non_subscribe() {
        assert_eq!(subscribe_to_unsubscribe("event.notification.x"), None);
        assert_eq!(subscribe_to_unsubscribe("service.request.x"), None);
        assert_eq!(subscribe_to_unsubscribe("brake.activate"), None);
    }

    // ── Display ─────────────────────────────────────────────

    #[test]
    fn pattern_display() {
        assert_eq!(
            CommunicationPattern::ServiceRequest.to_string(),
            "service.request"
        );
        assert_eq!(
            CommunicationPattern::Unsubscribe.to_string(),
            "event.unsubscribe"
        );
        assert_eq!(CommunicationPattern::FieldSet.to_string(), "field.set");
    }

    #[test]
    fn violation_display() {
        let v = PatternViolation {
            state: "braking".to_string(),
            target: super::super::target::TargetId::new("#motor").unwrap(),
            event: "service.request.brake_status".to_string(),
            pattern: CommunicationPattern::ServiceRequest,
            required: TransportCapability::RequestReply,
            transport: "can".to_string(),
        };
        let s = v.to_string();
        assert!(s.contains("service.request"));
        assert!(s.contains("request/reply"));
        assert!(s.contains("can"));
    }
}
