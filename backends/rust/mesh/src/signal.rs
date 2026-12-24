// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the router core tells the engine besides the envelopes themselves:
//! the `error.communication` rows of SCE_MESH.md §mesh-16.7 that the core,
//! rather than a transport, is in a position to observe.
//!
//! One enum for both halves because they are rows of one table and reach
//! the document as one event, `error.communication`, told apart by reason.
//! The core names the row and carries its extras; [`Signal::event_data`]
//! renders the `_event.data` the document reads, and raising the event is
//! the host's, since only the host holds the engine.

use alloc::string::String;

use sce_rust_runtime::helpers::event_data::escape_json_string;
use sce_rust_runtime::ErrorReason;

use crate::generated::rpc_status::RpcStatus;

/// One §mesh-16.7 row, with the extras the row carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// `orderingGap`: `source`'s sequences `lost_lo..=lost_hi` waited out the
    /// gap timeout and will not be delivered.
    OrderingGap {
        source: String,
        lost_lo: u64,
        lost_hi: u64,
    },
    /// `dedupWindowOverflow` (row 7): a novel id from `source` was admitted
    /// to a full window of `window_size` ids, so its oldest id is no longer
    /// remembered.
    DedupWindowOverflow { source: String, window_size: u32 },
    /// `envelopeCorrupt` (row 4): what arrived could not be read. `codec` is
    /// the row's field: `"cbor"` when the bytes are not an envelope the
    /// standard document accepts, or the payload's own codec when the
    /// envelope decoded but its payload is not one the engine can be handed
    /// — in which case the envelope also named its `source`.
    EnvelopeCorrupt {
        source: Option<String>,
        codec: &'static str,
    },
    /// `missingSequence` (row 11): an envelope reached an ordered binding
    /// without a `sequence_no`, so it cannot be placed (§mesh-10.6.3).
    MissingSequence { source: String },
    /// `backpressureDrop`: an envelope that could not be sent at once found
    /// its target's queue already holding `depth` envelopes, and was dropped.
    BackpressureDrop { depth: u32 },
    /// `outboundStaleDrop` (row 15): a queued envelope had waited `age_ms`
    /// when its transport became ready, past the bound of `max_age_ms`.
    OutboundStaleDrop { age_ms: i64, max_age_ms: i64 },
    /// `transportUnavailable` (row 1): a ready target stopped being ready.
    TransportUnavailable,
    /// `sendFailed` (row 2): the transport declined a send and no retry is
    /// configured, so the envelope is gone. `transport_error` is the
    /// transport's own words, when it gave any.
    SendFailed { transport_error: Option<String> },
    /// `deliveryExhausted` (row 3): a send was given up after `attempts`
    /// sends, because the failure was terminal or the retries ran out.
    DeliveryExhausted {
        attempts: u32,
        transport_error: Option<String>,
    },
    /// `rpcReplyFromUndeclaredPeer` (row 14): a reply from `source` named
    /// the live request `invoke_id` (the wire id, RFC 4122 text) but arrived on a
    /// binding outside that request's responder set (§mesh-14.6). The
    /// request stays answerable.
    RpcReplyFromUndeclaredPeer { source: String, invoke_id: String },
    /// `invokeChildLost` (row 5): the link to `target` was lost while the
    /// request `invoke_id` (the wire id, RFC 4122 text) waited on it. The request is
    /// forgotten, as a cancel forgets it (§mesh-9.5), since no reply can
    /// arrive on a link that is gone.
    InvokeChildLost { invoke_id: String, target: String },
    /// `causalViewMismatch` (row 18): an envelope from `source` on a causal
    /// route was tagged with `epoch`, another than the receiver's view, or by
    /// the replica `replica` (RFC 4122 text) the view does not hold
    /// (docs/adr/0085, section 3.2). It was not delivered.
    CausalViewMismatch {
        source: String,
        epoch: u64,
        replica: String,
    },
    /// `restored` (row 17): the machine was restored from a checkpoint, and
    /// what `source` sent it after that checkpoint was durable may have been
    /// admitted and lost with the process (SCE_MESH.md section 10.11).
    Restored { source: String },
    /// `responseUnauthenticated` (row 19): a binding that verifies what its
    /// peer sends (an `https` client under `verify:`, SCE_MESH.md section
    /// 22.9) was answered with a response whose signature did not verify,
    /// and took nothing of it. Raised once per edge, on the dialing side.
    ResponseUnauthenticated,
    /// `outcomeUnknown` (row 20): an instance of an open machine was
    /// fenced (docs/adr/0113, D4): its server answered an exchange made
    /// under the incarnation it held `412`, that incarnation having ended
    /// with what the server kept of it; or it was restored from a checkpoint
    /// of its own, a recovery that ends the incarnation the checkpoint's
    /// contents were said under, and every envelope the checkpoint held for
    /// its server may have left. Raised on the dialing side once for
    /// the request `invoke_id` (the wire id, RFC 4122 text) that waited on
    /// the server, which is forgotten as row 5 forgets one, and once for
    /// each other envelope `envelope_id` (RFC 4122 text) the server had not
    /// acknowledged, which is not sent again: whether either took effect is
    /// not known, and the document decides whether to ask again.
    OutcomeUnknown {
        invoke_id: Option<String>,
        envelope_id: Option<String>,
    },
    /// `sendRefused` (row 21): the session of a machine bound over the store
    /// that the envelope `envelope_id` (RFC 4122 text) reached refused it, by
    /// `status` and for `detail` (docs/adr/0116, "Amendment of
    /// 2026-12-25"). `send_id` is the id of the `<send>` that sent it, the
    /// raised event's `_event.sendid`, when it has one.
    SendRefused {
        send_id: Option<String>,
        envelope_id: String,
        status: RpcStatus,
        detail: String,
    },
}

/// The deployment binding a row is observed on: the peer it names and the
/// transport kind that carries it (`"wss"`, `"custom_tcp"`, ...). A send to
/// a peer the deployment never bound names the peer and no transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding<'a> {
    pub peer: &'a str,
    pub transport: Option<&'a str>,
}

impl Signal {
    /// The row's code, a member of the engines' one vocabulary
    /// (sce:std/engine/error_reason.scxml, docs/adr/0106 #111), whose
    /// communication half is §mesh-16.7 row by row.
    pub fn code(&self) -> ErrorReason {
        match self {
            Signal::OrderingGap { .. } => ErrorReason::OrderingGap,
            Signal::DedupWindowOverflow { .. } => ErrorReason::DedupWindowOverflow,
            Signal::EnvelopeCorrupt { .. } => ErrorReason::EnvelopeCorrupt,
            Signal::MissingSequence { .. } => ErrorReason::MissingSequence,
            Signal::BackpressureDrop { .. } => ErrorReason::BackpressureDrop,
            Signal::OutboundStaleDrop { .. } => ErrorReason::OutboundStaleDrop,
            Signal::TransportUnavailable => ErrorReason::TransportUnavailable,
            Signal::SendFailed { .. } => ErrorReason::SendFailed,
            Signal::DeliveryExhausted { .. } => ErrorReason::DeliveryExhausted,
            Signal::RpcReplyFromUndeclaredPeer { .. } => ErrorReason::RpcReplyFromUndeclaredPeer,
            Signal::InvokeChildLost { .. } => ErrorReason::InvokeChildLost,
            Signal::CausalViewMismatch { .. } => ErrorReason::CausalViewMismatch,
            Signal::Restored { .. } => ErrorReason::Restored,
            Signal::ResponseUnauthenticated => ErrorReason::ResponseUnauthenticated,
            Signal::OutcomeUnknown { .. } => ErrorReason::OutcomeUnknown,
            Signal::SendRefused { .. } => ErrorReason::SendRefused,
        }
    }

    /// The send the row is of, which is the `_event.sendid` of the event it
    /// raises: row 21's alone, since the refusal names the send it answers;
    /// empty for every other row, and for a send that has no id.
    pub fn send_id(&self) -> &str {
        match self {
            Signal::SendRefused {
                send_id: Some(send_id),
                ..
            } => send_id,
            _ => "",
        }
    }

    /// The row's `reason`, the code's declared name.
    pub fn reason(&self) -> &'static str {
        self.code().declared_name()
    }

    /// The `_event.data` of the `error.communication` this row raises, as
    /// §mesh-10.7.1 and the row's own columns shape it.
    ///
    /// Byte for byte what the C++ core's `CommunicationError::toJsonBytes`
    /// (sce/include/mesh/CommunicationError.h) writes for the same row:
    /// `errorName`, `reason`, then each present field in that header's
    /// declaration order, absent ones omitted rather than `null`. A
    /// document reading `_event.data` must not be able to tell which core
    /// raised it.
    ///
    /// `binding` supplies `target` and `transport` to the rows whose columns
    /// name them; a row observed with no binding (a gap ended by a tick)
    /// has neither column.
    pub fn event_data(&self, binding: Option<Binding<'_>>) -> String {
        let mut json = Json::new("communication", self.reason());
        let (source, sending, transport_row) = match self {
            Signal::OrderingGap { source, .. }
            | Signal::DedupWindowOverflow { source, .. }
            | Signal::MissingSequence { source }
            | Signal::RpcReplyFromUndeclaredPeer { source, .. }
            | Signal::CausalViewMismatch { source, .. }
            | Signal::Restored { source } => (Some(source.as_str()), false, false),
            Signal::EnvelopeCorrupt { source, .. } => (source.as_deref(), false, true),
            Signal::BackpressureDrop { .. }
            | Signal::OutboundStaleDrop { .. }
            | Signal::TransportUnavailable
            | Signal::SendFailed { .. }
            | Signal::DeliveryExhausted { .. }
            | Signal::ResponseUnauthenticated => (None, true, true),
            // Rows 5, 20 and 21 name their own `target` column below, after
            // what they are of, where the C++ core's field order puts it.
            Signal::InvokeChildLost { .. }
            | Signal::OutcomeUnknown { .. }
            | Signal::SendRefused { .. } => (None, false, false),
        };
        if let Some(source) = source {
            json.string("source", source);
        }
        if let Some(binding) = binding {
            if sending {
                json.string("target", binding.peer);
            }
            if let (true, Some(transport)) = (transport_row, binding.transport) {
                json.string("transport", transport);
            }
        }
        match self {
            Signal::SendFailed { transport_error } => {
                if let Some(error) = transport_error {
                    json.string("transport_error", error);
                }
            }
            Signal::DeliveryExhausted {
                attempts,
                transport_error,
            } => {
                if let Some(error) = transport_error {
                    json.string("transport_error", error);
                }
                json.number("attempts", *attempts);
            }
            Signal::EnvelopeCorrupt { codec, .. } => json.string("codec", codec),
            Signal::BackpressureDrop { depth } => json.number("queue_depth", *depth),
            Signal::DedupWindowOverflow { window_size, .. } => {
                json.number("window_size", *window_size)
            }
            Signal::OutboundStaleDrop { age_ms, max_age_ms } => {
                json.number("age_ms", *age_ms);
                json.number("max_age_ms", *max_age_ms);
            }
            Signal::OrderingGap {
                lost_lo, lost_hi, ..
            } => {
                json.number("lost_seq_lo", *lost_lo);
                json.number("lost_seq_hi", *lost_hi);
            }
            // §mesh-16.7 row 14's columns: `source`, then the request it
            // tried to retire. The C++ core's order puts `invoke_id` right
            // after `source` as well.
            Signal::RpcReplyFromUndeclaredPeer { invoke_id, .. } => {
                json.string("invoke_id", invoke_id)
            }
            Signal::InvokeChildLost { invoke_id, target } => {
                json.string("invoke_id", invoke_id);
                json.string("target", target);
            }
            // Row 20's columns in the C++ core's field order: the envelope
            // or the request whose outcome is unknown, then the binding it
            // was sent on.
            Signal::OutcomeUnknown {
                invoke_id,
                envelope_id,
            } => {
                if let Some(envelope_id) = envelope_id {
                    json.string("envelope_id", envelope_id);
                }
                if let Some(invoke_id) = invoke_id {
                    json.string("invoke_id", invoke_id);
                }
                if let Some(binding) = binding {
                    json.string("target", binding.peer);
                    if let Some(transport) = binding.transport {
                        json.string("transport", transport);
                    }
                }
            }
            // Row 21's columns: why, the send and the envelope refused, the
            // binding it was sent on, and the class of the refusal.
            Signal::SendRefused {
                send_id,
                envelope_id,
                status,
                detail,
            } => {
                json.string("detail", detail);
                if let Some(send_id) = send_id {
                    json.string("sendid", send_id);
                }
                json.string("envelope_id", envelope_id);
                if let Some(binding) = binding {
                    json.string("target", binding.peer);
                    if let Some(transport) = binding.transport {
                        json.string("transport", transport);
                    }
                }
                json.string("status", status.declared_name());
            }
            // Row 18's columns: `source`, then the epoch the envelope was
            // tagged with and the replica that tagged it.
            Signal::CausalViewMismatch { epoch, replica, .. } => {
                json.number("epoch", *epoch);
                json.string("replica", replica);
            }
            Signal::MissingSequence { .. }
            | Signal::TransportUnavailable
            | Signal::Restored { .. }
            | Signal::ResponseUnauthenticated => {}
        }
        json.finish()
    }
}

/// A §mesh-10.7.1 `_event.data` object, written in the order its fields are
/// added: `errorName` and `reason` first, then what the caller adds.
pub(crate) struct Json(String);

impl Json {
    pub(crate) fn new(error_name: &str, reason: &str) -> Self {
        let mut json = Json(String::from("{"));
        json.string("errorName", error_name);
        json.string("reason", reason);
        json
    }

    fn field(&mut self, key: &str) {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        self.0.push('"');
        self.0.push_str(key);
        self.0.push_str("\":");
    }

    pub(crate) fn string(&mut self, key: &str, value: &str) {
        self.field(key);
        self.0.push('"');
        self.0.push_str(&escape_json_string(value));
        self.0.push('"');
    }

    fn number(&mut self, key: &str, value: impl core::fmt::Display) {
        use core::fmt::Write;
        self.field(key);
        // Writing to a String cannot fail.
        let _ = write!(self.0, "{value}");
    }

    pub(crate) fn finish(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    const WSS_TO_HMI: Option<Binding<'static>> = Some(Binding {
        peer: "hmi",
        transport: Some("wss"),
    });

    // Each expectation is what the C++ core's CommunicationError renders for
    // the same row, fields in that header's declaration order.

    #[test]
    fn a_sending_row_names_its_target_then_its_transport() {
        assert_eq!(
            Signal::TransportUnavailable.event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"transportUnavailable","target":"hmi","transport":"wss"}"#
        );
        assert_eq!(
            Signal::OutboundStaleDrop {
                age_ms: 900,
                max_age_ms: 500
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"outboundStaleDrop","target":"hmi","transport":"wss","age_ms":900,"max_age_ms":500}"#
        );
        assert_eq!(
            Signal::BackpressureDrop { depth: 4 }.event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"backpressureDrop","target":"hmi","transport":"wss","queue_depth":4}"#
        );
    }

    /// Row 19 names the binding the response arrived on, as row 1 does,
    /// and nothing else. Red if it is rendered as a receiving row (a
    /// `source` and no `target`).
    #[test]
    fn a_response_that_did_not_verify_names_its_target_then_its_transport() {
        let https = Some(Binding {
            peer: "cloud",
            transport: Some("https"),
        });
        assert_eq!(
            Signal::ResponseUnauthenticated.event_data(https),
            r#"{"errorName":"communication","reason":"responseUnauthenticated","target":"cloud","transport":"https"}"#
        );
    }

    #[test]
    fn a_transport_error_precedes_the_attempt_count() {
        assert_eq!(
            Signal::DeliveryExhausted {
                attempts: 3,
                transport_error: Some("closed \"early\"".to_string()),
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"deliveryExhausted","target":"hmi","transport":"wss","transport_error":"closed \"early\"","attempts":3}"#
        );
        assert_eq!(
            Signal::SendFailed {
                transport_error: None
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"sendFailed","target":"hmi","transport":"wss"}"#
        );
    }

    #[test]
    fn a_receiving_row_names_its_source_and_no_target() {
        assert_eq!(
            Signal::EnvelopeCorrupt {
                source: None,
                codec: "cbor"
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"envelopeCorrupt","transport":"wss","codec":"cbor"}"#
        );
        assert_eq!(
            Signal::EnvelopeCorrupt {
                source: Some("ecu".to_string()),
                codec: "typed"
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"envelopeCorrupt","source":"ecu","transport":"wss","codec":"typed"}"#
        );
        assert_eq!(
            Signal::MissingSequence {
                source: "ecu".to_string()
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"missingSequence","source":"ecu"}"#
        );
        assert_eq!(
            Signal::DedupWindowOverflow {
                source: "ecu".to_string(),
                window_size: 256
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"dedupWindowOverflow","source":"ecu","window_size":256}"#
        );
    }

    /// Row 14 carries the columns §mesh-16.7 names for it and no binding:
    /// the binding it arrived on is the one the reply was refused for.
    #[test]
    fn an_undeclared_responder_names_its_source_and_the_request() {
        assert_eq!(
            Signal::RpcReplyFromUndeclaredPeer {
                source: "mallory".to_string(),
                invoke_id: "01920000-0000-7000-8000-0000000000ab".to_string(),
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"rpcReplyFromUndeclaredPeer","source":"mallory","invoke_id":"01920000-0000-7000-8000-0000000000ab"}"#
        );
    }

    /// Row 5 carries the request and the peer it waited on, in the C++
    /// core's field order, and no transport column.
    #[test]
    fn a_request_whose_link_is_lost_names_it_and_its_target() {
        assert_eq!(
            Signal::InvokeChildLost {
                invoke_id: "01920000-0000-7000-8000-0000000000ab".to_string(),
                target: "hmi".to_string(),
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"invokeChildLost","invoke_id":"01920000-0000-7000-8000-0000000000ab","target":"hmi"}"#
        );
    }

    /// Row 17 names the source whose envelopes a restore may have lost, and
    /// nothing of the binding.
    #[test]
    fn a_restore_names_the_source_it_may_have_lost_envelopes_of() {
        assert_eq!(
            Signal::Restored {
                source: "ecu".to_string()
            }
            .event_data(WSS_TO_HMI),
            r#"{"errorName":"communication","reason":"restored","source":"ecu"}"#
        );
    }

    /// Row 20 names the request or the envelope whose outcome a fence
    /// left unknown, then the binding it was sent on, in the C++ core's
    /// field order. Red if it is rendered as a sending row (`target`
    /// before the ids) or drops the transport.
    #[test]
    fn an_outcome_a_fence_left_unknown_names_what_and_where_it_was_sent() {
        let https = Some(Binding {
            peer: "cloud",
            transport: Some("https"),
        });
        assert_eq!(
            Signal::OutcomeUnknown {
                invoke_id: Some("01920000-0000-7000-8000-0000000000ab".to_string()),
                envelope_id: None,
            }
            .event_data(https),
            r#"{"errorName":"communication","reason":"outcomeUnknown","invoke_id":"01920000-0000-7000-8000-0000000000ab","target":"cloud","transport":"https"}"#
        );
        assert_eq!(
            Signal::OutcomeUnknown {
                invoke_id: None,
                envelope_id: Some("01920000-0000-7000-8000-0000000000cd".to_string()),
            }
            .event_data(https),
            r#"{"errorName":"communication","reason":"outcomeUnknown","envelope_id":"01920000-0000-7000-8000-0000000000cd","target":"cloud","transport":"https"}"#
        );
    }

    /// Row 21 names why, the send and the envelope refused, then the binding
    /// it was sent on and the class of the refusal; a send without an id has
    /// no `sendid` column. Red if a column is dropped, moved, or written for
    /// a send that has no id.
    #[test]
    fn a_refused_send_names_why_and_what_was_refused() {
        let store = Some(Binding {
            peer: "deciders",
            transport: Some("store"),
        });
        let refused = |send_id: Option<&str>| Signal::SendRefused {
            send_id: send_id.map(str::to_string),
            envelope_id: "01920000-0000-7000-8000-0000000000ef".to_string(),
            status: RpcStatus::InvalidArgument,
            detail: "no entry of the journal is at position 9".to_string(),
        };
        let named = refused(Some("s1"));
        assert_eq!(
            named.event_data(store),
            r#"{"errorName":"communication","reason":"sendRefused","detail":"no entry of the journal is at position 9","sendid":"s1","envelope_id":"01920000-0000-7000-8000-0000000000ef","target":"deciders","transport":"store","status":"invalidArgument"}"#
        );
        assert_eq!(named.send_id(), "s1");
        let unnamed = refused(None);
        assert_eq!(
            unnamed.event_data(store),
            r#"{"errorName":"communication","reason":"sendRefused","detail":"no entry of the journal is at position 9","envelope_id":"01920000-0000-7000-8000-0000000000ef","target":"deciders","transport":"store","status":"invalidArgument"}"#
        );
        assert_eq!(unnamed.send_id(), "");
        assert_eq!(Signal::TransportUnavailable.send_id(), "");
    }

    #[test]
    fn a_gap_ended_by_a_tick_has_no_binding_to_name() {
        assert_eq!(
            Signal::OrderingGap {
                source: "ecu".to_string(),
                lost_lo: 4,
                lost_hi: 6
            }
            .event_data(None),
            r#"{"errorName":"communication","reason":"orderingGap","source":"ecu","lost_seq_lo":4,"lost_seq_hi":6}"#
        );
    }
}
