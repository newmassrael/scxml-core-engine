// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requester's half of `<invoke type="sce:mesh-rpc">` (SCE_MESH.md
//! §mesh-9.5): the correlation table a request is kept in until its reply,
//! its deadline or its cancellation retires it, and the `_event.data` the
//! engine is handed when it ends in an error.
//!
//! The engine already carries the SCXML invocation — started once, cancelled
//! when its state exits, ended by exactly one `done.invoke.<id>` or
//! `error.invoke.<id>` (§mesh-19). What this module adds is what only the
//! router knows: which wire id answers which invocation, who may answer it
//! (§mesh-14.6), and when it stops waiting.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use sce_rust_runtime::ErrorReason;

use crate::generated::rpc_status::RpcStatus;
use crate::router::Responders;
use crate::signal::Json;

/// The `<param>` a lowered Mesh request carries its event name in.
pub const MESH_EVENT_PARAM: &str = "_mesh_event";
/// The `<param>` a lowered Mesh request carries its own deadline in, when the
/// document gave one (§mesh-9.5 deadline precedence).
pub const MESH_DEADLINE_PARAM: &str = "_mesh_deadline_ms";

/// One request waiting for its answer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pending {
    /// The SCXML invoke id the answer ends (`done.invoke.<id>`).
    pub invoke_id: String,
    /// Which start of that invoke this is (the engine's token).
    pub token: u64,
    /// The peer it was sent to, whose link carries its reply.
    pub target: String,
    /// Whose reply may answer it.
    pub responders: Responders,
    /// The monotonic time it stops waiting, if it has a deadline.
    pub expires_ms: Option<i64>,
    /// The request envelope as it was written, what is sent again when the
    /// peer it waits on started again without the reply it held.
    pub request: Vec<u8>,
}

/// Every request this router has sent and not yet retired, keyed by the
/// wire `invoke_id` the requester minted for it (§mesh-9.5: not the SCXML
/// invoke id, which never crosses the wire).
#[derive(Debug, Default)]
pub(crate) struct Correlation {
    pending: BTreeMap<[u8; 16], Pending>,
}

/// How a reply that names a live request stands against it.
pub(crate) enum Answer {
    /// No request is waiting on that id: it was answered, cancelled or
    /// expired already, and what arrives for it now is dropped (§mesh-9.5).
    Unknown,
    /// The request is waiting and the binding the reply arrived on may
    /// answer it.
    Admitted,
    /// The request is waiting but that binding is not in its responder set
    /// (§mesh-16.7 row 14). The request stays answerable.
    Undeclared,
}

impl Correlation {
    pub fn register(&mut self, wire_id: [u8; 16], pending: Pending) {
        self.pending.insert(wire_id, pending);
    }

    /// Whether a reply for `wire_id` that arrived on `peer` may retire it.
    /// The binding a reply arrived on is what identifies its responder,
    /// never the envelope's `source`, which the sender writes (§mesh-9.5).
    pub fn check(&self, wire_id: &[u8; 16], peer: &str) -> Answer {
        match self.pending.get(wire_id) {
            None => Answer::Unknown,
            Some(pending) if pending.responders.admits(peer, &pending.target) => Answer::Admitted,
            Some(_) => Answer::Undeclared,
        }
    }

    /// Whether a request is still waiting on `wire_id`.
    pub fn is_waiting(&self, wire_id: &[u8; 16]) -> bool {
        self.pending.contains_key(wire_id)
    }

    /// Whether no request is waiting at all.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Retire the request `wire_id`, returning it if it was still waiting.
    pub fn retire(&mut self, wire_id: &[u8; 16]) -> Option<Pending> {
        self.pending.remove(wire_id)
    }

    /// Forget the request for the start `token` of `invoke_id`: its state
    /// exited, and nothing goes on the wire for it (§mesh-9.5, `<cancel>`).
    pub fn cancel(&mut self, invoke_id: &str, token: u64) {
        self.pending
            .retain(|_, p| !(p.invoke_id == invoke_id && p.token == token));
    }

    /// Forget every request sent to `peer`, whose link is gone, in wire-id
    /// order: no reply can come back on it (§mesh-16.7 row 5).
    pub fn forget_sent_to(&mut self, peer: &str) -> Vec<[u8; 16]> {
        let lost: Vec<[u8; 16]> = self
            .pending
            .iter()
            .filter(|(_, p)| p.target == peer)
            .map(|(id, _)| *id)
            .collect();
        for id in &lost {
            self.pending.remove(id);
        }
        lost
    }

    /// Forget every request sent to `peer` whose envelope `left` says left
    /// this machine, in wire-id order: `peer` fenced it, and no reply to one
    /// that left will come (docs/adr/0113, D4; SCE_MESH.md section 16.7 row
    /// 20). One that has not left waits on.
    pub fn forget_left_for(&mut self, peer: &str, left: impl Fn(&[u8]) -> bool) -> Vec<[u8; 16]> {
        let lost: Vec<[u8; 16]> = self
            .pending
            .iter()
            .filter(|(_, p)| p.target == peer && left(&p.request))
            .map(|(id, _)| *id)
            .collect();
        for id in &lost {
            self.pending.remove(id);
        }
        lost
    }

    /// The wire `invoke_id` of every request still waiting on `peer`, in
    /// wire-id order.
    pub fn waiting_on<'a>(&'a self, peer: &'a str) -> impl Iterator<Item = [u8; 16]> + 'a {
        self.pending
            .iter()
            .filter(move |(_, p)| p.target == peer)
            .map(|(id, _)| *id)
    }

    /// The envelope of every request still waiting on `peer`, in wire-id
    /// order.
    pub fn sent_to<'a>(&'a self, peer: &'a str) -> impl Iterator<Item = &'a [u8]> + 'a {
        self.pending
            .values()
            .filter(move |p| p.target == peer)
            .map(|p| p.request.as_slice())
    }

    /// Retire every request whose deadline is at or before `now_ms`, in
    /// wire-id order.
    pub fn expire(&mut self, now_ms: i64) -> Vec<([u8; 16], Pending)> {
        let expired: Vec<[u8; 16]> = self
            .pending
            .iter()
            .filter(|(_, p)| p.expires_ms.is_some_and(|at| at <= now_ms))
            .map(|(id, _)| *id)
            .collect();
        expired
            .into_iter()
            .filter_map(|id| self.pending.remove(&id).map(|p| (id, p)))
            .collect()
    }
}

/// The `_event.data` of an `error.invoke.<id>` (§mesh-10.7.1,
/// `errorName: "invoke"`): `status` by the name `rpc_status.scxml` declares
/// for it, the reply's message as `detail`, the machine that answered as
/// `source` — absent for a deadline the requester synthesised — and the wire
/// `invoke_id`.
pub fn invoke_error_data(
    status: RpcStatus,
    detail: Option<&str>,
    source: Option<&str>,
    wire_id: &[u8; 16],
) -> String {
    let mut json = Json::new("invoke", status.declared_name());
    if let Some(detail) = detail {
        json.string("detail", detail);
    }
    if let Some(source) = source {
        json.string("source", source);
    }
    json.string("invoke_id", &uuid_text(wire_id));
    json.finish()
}

/// The `_event.data` of the `error.execution` a request that cannot reach
/// the wire raises instead of starting (§mesh-9.5's pre-envelope tier):
/// reason `invokeSrcNotFound`, with what the target was.
pub fn src_not_found_data(detail: &str) -> String {
    let mut json = Json::new("execution", ErrorReason::InvokeSrcNotFound.declared_name());
    json.string("detail", detail);
    json.finish()
}

/// Where RFC 4122 §3's canonical text puts its dashes.
const UUID_DASHES: [usize; 4] = [8, 13, 18, 23];

/// A 16-byte id — an envelope's, or a request's wire `invoke_id` — as
/// RFC 4122 §3's canonical text (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`,
/// lowercase): the form §mesh-10.7 gives `_event.invokeid` and §mesh-10.7.1
/// an `invoke_id` field, and the one the C++ core writes
/// (`SCE::uuid::to_string`), so a document cannot tell which core it runs
/// beside.
pub fn uuid_text(id: &[u8; 16]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(36);
    for (i, byte) in id.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    out
}

/// The id a request's `_event.invokeid` names: [`uuid_text`] read back,
/// either case, as the C++ core's `SCE::uuid::from_string` reads it. `None`
/// for text that is not one — an event raised by something other than a
/// Mesh request.
pub fn parse_uuid_text(text: &str) -> Option<[u8; 16]> {
    let chars = text.as_bytes();
    if chars.len() != 36 || UUID_DASHES.iter().any(|&i| chars[i] != b'-') {
        return None;
    }
    let mut digits = chars
        .iter()
        .enumerate()
        .filter(|(i, _)| !UUID_DASHES.contains(i))
        .map(|(_, &d)| char::from(d).to_digit(16).map(|v| v as u8));
    let mut out = [0u8; 16];
    for byte in &mut out {
        *byte = digits.next()?? << 4 | digits.next()??;
    }
    Some(out)
}

/// The UUID of version 7 (RFC 9562 section 5.7) made at `unix_ms` of the random bytes `drawn`: the
/// moment in the first 48 bits, the version and the variant in their places, and every other bit
/// random. What an envelope's id is, so that ids order by the time they were drawn.
pub fn uuid_v7(unix_ms: u64, drawn: [u8; 16]) -> [u8; 16] {
    let mut id = drawn;
    id[..6].copy_from_slice(&unix_ms.to_be_bytes()[2..]);
    versioned(id, 7)
}

/// The UUID of version 4 (RFC 9562 section 5.4) made of the random bytes `drawn`: every bit but the
/// version's and the variant's is random, so it tells nothing of when it was drawn.
pub fn uuid_v4(drawn: [u8; 16]) -> [u8; 16] {
    versioned(drawn, 4)
}

/// `id` with the version `version` and RFC 9562's variant in their places.
fn versioned(mut id: [u8; 16], version: u8) -> [u8; 16] {
    id[6] = (version << 4) | (id[6] & 0x0f);
    id[8] = 0x80 | (id[8] & 0x3f);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 9562 sections 5.4 and 5.7: the version nibble and the variant bits `10` are the
    /// version's, whatever was drawn, and version 7 begins with its moment. Red if a drawn bit
    /// reaches the version or the variant, so that an id is no UUID.
    #[test]
    fn an_id_holds_its_version_whatever_was_drawn() {
        for fill in [0x00, 0xff] {
            let timed = uuid_v7(0x0123_4567_89ab, [fill; 16]);
            assert_eq!(timed[..6], [0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
            let random = uuid_v4([fill; 16]);
            assert_eq!(random[..6], [fill; 6]);
            for (id, version) in [(timed, 7), (random, 4)] {
                assert_eq!(id[6] >> 4, version, "the version");
                assert_eq!(id[8] >> 6, 0b10, "the variant");
                assert_eq!(id[6] & 0x0f, fill & 0x0f, "the drawn bits beside it");
                assert_eq!(id[8] & 0x3f, fill & 0x3f);
                assert_eq!(id[15], fill);
            }
        }
    }

    const WIRE: [u8; 16] = [
        0x01, 0x92, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xab,
    ];

    // Each expectation is the literal the Kotlin core's test pins too, so the
    // two cores cannot drift apart without one of them failing.

    #[test]
    fn a_failed_reply_names_its_status_by_the_declared_name() {
        assert_eq!(
            invoke_error_data(RpcStatus::Unavailable, Some("busy"), Some("cloud"), &WIRE),
            r#"{"errorName":"invoke","reason":"unavailable","detail":"busy","source":"cloud","invoke_id":"01920000-0000-7000-8000-0000000000ab"}"#
        );
    }

    #[test]
    fn a_synthesised_deadline_has_no_source() {
        assert_eq!(
            invoke_error_data(RpcStatus::DeadlineExceeded, None, None, &WIRE),
            r#"{"errorName":"invoke","reason":"deadlineExceeded","invoke_id":"01920000-0000-7000-8000-0000000000ab"}"#
        );
    }

    #[test]
    fn a_request_with_no_route_is_src_not_found() {
        assert_eq!(
            src_not_found_data("no binding for '#cloud'"),
            r#"{"errorName":"execution","reason":"invokeSrcNotFound","detail":"no binding for '#cloud'"}"#
        );
    }

    fn pending(invoke_id: &str, token: u64, expires_ms: Option<i64>) -> Pending {
        Pending {
            invoke_id: invoke_id.into(),
            token,
            target: "cloud".into(),
            responders: Responders::Named(&["cloud"]),
            expires_ms,
            request: invoke_id.as_bytes().to_vec(),
        }
    }

    /// What is sent again when a peer started again is the envelope of each
    /// request waiting on that peer, and only of those.
    #[test]
    fn the_requests_sent_to_a_peer_are_its_own() {
        let mut table = Correlation::default();
        let mut other = WIRE;
        other[15] = 0xac;
        table.register(WIRE, pending("ask", 1, None));
        table.register(
            other,
            Pending {
                target: "hmi".into(),
                ..pending("look", 2, None)
            },
        );
        let to_cloud: Vec<&[u8]> = table.sent_to("cloud").collect();
        assert_eq!(to_cloud, [b"ask".as_slice()]);
        assert!(table.retire(&WIRE).is_some());
        assert_eq!(table.sent_to("cloud").count(), 0);
    }

    /// §mesh-16.7 row 5: a lost link forgets what was sent on it, and only
    /// that.
    #[test]
    fn a_lost_link_forgets_only_the_requests_sent_on_it() {
        let mut table = Correlation::default();
        let mut other = WIRE;
        other[15] = 0xac;
        table.register(WIRE, pending("ask", 1, Some(100)));
        table.register(
            other,
            Pending {
                target: "hmi".into(),
                ..pending("look", 2, None)
            },
        );
        assert_eq!(table.forget_sent_to("cloud"), alloc::vec![WIRE]);
        assert!(!table.is_waiting(&WIRE));
        assert!(table.is_waiting(&other));
        assert!(
            table.expire(1000).is_empty(),
            "a forgotten request has no deadline"
        );
    }

    /// §mesh-14.6: only a declared responder retires a request, and a
    /// rejected reply leaves it answerable.
    #[test]
    fn only_a_declared_responder_is_admitted() {
        let mut table = Correlation::default();
        table.register(WIRE, pending("ask", 1, None));
        assert!(matches!(table.check(&WIRE, "mallory"), Answer::Undeclared));
        assert!(matches!(table.check(&WIRE, "cloud"), Answer::Admitted));
        assert!(table.retire(&WIRE).is_some());
        assert!(matches!(table.check(&WIRE, "cloud"), Answer::Unknown));
    }

    /// docs/adr/0113, D3: a request to an instance is answered by the instance
    /// it was sent to and by no other, so neither a machine's bare name nor
    /// another instance of it answers. Red if an empty list, the machine's name
    /// or any instance is read for it.
    #[test]
    fn only_the_instance_asked_answers_a_request_to_an_instance() {
        let mut table = Correlation::default();
        table.register(
            WIRE,
            Pending {
                target: "phone/a1".into(),
                responders: Responders::Instance,
                ..pending("ask", 1, None)
            },
        );
        for other in ["phone", "phone/b2", "cloud"] {
            assert!(
                matches!(table.check(&WIRE, other), Answer::Undeclared),
                "{other}"
            );
        }
        assert!(table.is_waiting(&WIRE), "the request stays answerable");
        assert!(matches!(table.check(&WIRE, "phone/a1"), Answer::Admitted));
    }

    /// A cancel forgets only the start it names: a state entered again
    /// starts the same invoke id under a new token.
    #[test]
    fn a_cancel_forgets_only_its_own_start() {
        let mut table = Correlation::default();
        let mut second = WIRE;
        second[15] = 0xac;
        table.register(WIRE, pending("ask", 1, None));
        table.register(second, pending("ask", 2, None));
        table.cancel("ask", 1);
        assert!(matches!(table.check(&WIRE, "cloud"), Answer::Unknown));
        assert!(matches!(table.check(&second, "cloud"), Answer::Admitted));
    }

    #[test]
    fn a_deadline_expires_at_its_instant_and_not_before() {
        let mut table = Correlation::default();
        table.register(WIRE, pending("ask", 1, Some(100)));
        assert!(table.expire(99).is_empty());
        let expired = table.expire(100);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].1.invoke_id, "ask");
        assert!(table.expire(1000).is_empty());
    }
}
