// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every binding that moves bytes for the router core tells its host, and the one place that
//! hands it to the core.
//!
//! A binding keeps no decision. It moves envelope bytes and readiness between a medium and the
//! core: a peer became ready, bytes arrived from it, it was lost, an envelope was queued for it
//! and never written; and, on a binding whose peer keeps what it sends until it is taken (the
//! HTTPS mailbox, SCE_MESH.md section 22.3), the link was interrupted with nothing lost, or the
//! peer started again without what it kept, or an answer did not prove it came from the peer
//! (section 22.9). The host feeds those, as [`LinkEvent`]s, to its
//! [`Endpoint`] with
//! [`deliver`], on the thread that steps the engine. The WebSocket binding (`wss`) and the Zenoh
//! binding (`zenoh_inbox`, SCE_MESH.md §mesh-20) differ in the medium and agree on this, so a host moves
//! from one to the other by changing what produces the events.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::endpoint::{Endpoint, Environment, Transport, TransportFailure};
use crate::outbound::Attempts;

/// What a link tells its host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// `peer`'s binding is ready.
    Ready(String),
    /// A binary message from `peer`: one envelope's bytes. On a link of version `framed`
    /// (SCE_MESH.md sections 18.2 and 22.2) the envelope of a frame that names no member.
    Received(String, Vec<u8>),
    /// The envelope of a link frame from `peer` that names `member` (SCE_MESH.md sections 18.2
    /// and 22.2): one envelope's bytes, which a relay forwards to that member alone
    /// ([`crate::relay::GroupRelay`]). An endpoint forwards nothing, and takes it only when
    /// `member` is its own machine.
    Addressed(String, String, Vec<u8>),
    /// An envelope queued for `peer` that the link closed before writing, or that an HTTPS
    /// exchange did not deliver, with the attempts made to send it before the one that failed: the
    /// ones the endpoint handed the transport with it ([`Transport::transmit_attempt`]), so that
    /// the endpoint counts the failure on from them (SCE_MESH.md section 16.7 row 3).
    Unsent(String, Vec<u8>, Attempts),
    /// An envelope queued for `peer` that `peer` refused for good: an HTTPS exchange that carried
    /// it was answered with a status that asking again does not change (SCE_MESH.md section 22.4;
    /// docs/adr/0181, D13), which is given. With the attempts made to send it before the one
    /// refused, as [`Self::Unsent`] carries them, so that the endpoint counts the refusal on from
    /// them and gives the envelope up: section 16.7 row 3 under a retry policy, row 2 without one.
    /// Under durable receipt the envelope is a dead letter besides, held no more
    /// ([`Endpoint::peer_refused`]).
    Refused(String, Vec<u8>, Attempts, u16),
    /// A request queued for `peer` whose deadline passed before an exchange that `peer` answered
    /// took it in: the HTTPS client carries it no more (SCE_MESH.md section 22.4). Whether an
    /// exchange before took effect is not known, as of any request its deadline ended. The endpoint
    /// ends the request with the deadline's error, unless it did already
    /// ([`Endpoint::peer_expired`]).
    Expired(String, Vec<u8>),
    /// The link to `peer` closed, failed, or stopped answering; the words say which. What `peer`
    /// held for this machine cannot reach it any more, so a request waiting on `peer` is lost.
    Lost(String, String),
    /// The link to `peer` stopped being ready while `peer` keeps what it holds for this machine,
    /// which reaches it once the link is ready again: an HTTPS exchange that failed at the
    /// transport (SCE_MESH.md section 22.4); the words say how. A request waiting on `peer` stays
    /// waiting.
    Interrupted(String, String),
    /// `peer` started again without what it held for this machine: the HTTPS server's mailbox
    /// numbers in a new incarnation (SCE_MESH.md section 22.3). A request waiting on `peer` is
    /// sent again.
    Restarted(String),
    /// What arrived as `peer`'s answer did not prove it came from `peer`: an HTTPS response whose
    /// signature did not verify under the binding's `verify:` (SCE_MESH.md section 22.9). Nothing
    /// of it was taken in; the words say why. Told once per edge, from the first such answer after
    /// one that verified, and raised as section 16.7 row 19.
    Unauthenticated(String, String),
    /// An exchange `peer` answered `200` carried these envelopes, which `peer` answers only once
    /// a durable checkpoint of its own holds them: the HTTPS binding's acknowledgement under
    /// `receipt: durable` (docs/adr/0109, D10; SCE_MESH.md section 10.11). Told only on such a
    /// binding; the core holds them no more.
    Carried(String, Vec<Vec<u8>>),
    /// `peer` fenced this machine, an instance of an open machine that dials it (docs/adr/0113,
    /// D4): it answered an exchange made under the incarnation the instance held `412`, that
    /// incarnation having ended, and with it what `peer` kept for this machine. These are the
    /// envelopes the link held that `peer` had not acknowledged: whether each took effect is not
    /// known, and none is sent again. Each request waiting on `peer` that left ends with that
    /// outcome, raised as SCE_MESH.md section 16.7 row 20, and the link joins anew. An instance that
    /// acted for a person, or that its host has leave, does not join by itself
    /// ([`Self::Person`]).
    Fenced(String, Vec<Vec<u8>>),
    /// A value `peer` publishes, which this machine subscribed to over the binding, changed
    /// (docs/adr/0152, D6): the value's name and the whole value, as the JSON data of the event
    /// `field.notify.<value>` the machine is told. Told by the client core for each unit, or
    /// completed reset, it took in that changed the value.
    Notified(String, String, String),
    /// `peer` ended this machine's subscription to a value, which this machine did not ask it to
    /// end, or what it sent of the value could not be read (docs/adr/0152, D6): the value's name
    /// and why, which the machine is told as `error.communication`.
    Unsubscribed(String, String, String),
    /// What this machine holds now of its subscriptions to values `peer` publishes, after what
    /// the link told of them before (docs/adr/0152, D7): their numbers, cursors and rows. The
    /// endpoint keeps the last one in its section of the machine's checkpoint, with what the
    /// machine did with the values, so that a link started again from a restore names the
    /// cursors the machine held and is owed only the change since them.
    ValuesHeld(String, crate::values::holding::Holding),
    /// What becomes of the person this machine, an instance of an open machine that dials `peer`,
    /// acts for (docs/adr/0117, the amendment of 2026-12-27). The host brings the proof of a person
    /// and shows what is theirs; the machine's endpoint takes who acts from it, so that nothing it
    /// sent for one is carried for another ([`Endpoint::act_under`]), and a host hands it on as it
    /// hands on every other event ([`deliver`]).
    Person(String, PersonEvent),
}

/// What the client of an instance tells its host of the person behind it (docs/adr/0117, point 6 of
/// the amendment of 2026-12-27). Each incarnation is the one the event is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonEvent {
    /// The instance can do nothing before its host brings it a person: it holds no incarnation, and
    /// its server takes none that acts for nobody.
    Needed,
    /// The server offered the incarnation to the join of `nonce` that said a proof follows. The proof
    /// is to be made for `challenge`, the text of `https::principal::Challenge`.
    Offered {
        nonce: String,
        incarnation: u64,
        challenge: String,
    },
    /// The server holds the person of the incarnation: it took their proof, or, of a client that
    /// started under it, the first exchange.
    SignedIn { incarnation: u64 },
    /// The server refused the proof, and the offer stands for another.
    ProofRefused { incarnation: u64 },
    /// The proof was good, and of an older authentication than was asked for; the offer stands.
    NotFresh { incarnation: u64 },
    /// The server cannot have the proof judged now, and is asked again. Told once.
    ProviderAway,
    /// The offer the proof was made for is over: another is to be asked for.
    OfferEnded { incarnation: u64 },
    /// The person's incarnation is over. What the server had not acknowledged of what was sent
    /// under it was told just before, as [`LinkEvent::Fenced`].
    Ended { by: EndedBy },
}

impl PersonEvent {
    /// Who acts once this is told, where it changes who does: the person of the incarnation, or
    /// nobody (`Some(None)`). What is told of a trip changes nothing, since whoever stands goes on
    /// until the next is confirmed.
    pub fn acts(&self) -> Option<Option<u64>> {
        match self {
            PersonEvent::SignedIn { incarnation } => Some(Some(*incarnation)),
            PersonEvent::Ended { .. } => Some(None),
            PersonEvent::Needed
            | PersonEvent::Offered { .. }
            | PersonEvent::ProofRefused { .. }
            | PersonEvent::NotFresh { .. }
            | PersonEvent::ProviderAway
            | PersonEvent::OfferEnded { .. } => None,
        }
    }
}

/// Who ended a person's incarnation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndedBy {
    /// The server: their time was over, the host took them out, or the lease ran out.
    Server,
    /// The confirmation of the next person on this instance.
    Confirmation,
    /// The host, which had the instance leave, or stopped the client that held the incarnation.
    Leave,
}

/// Hand a link's event to the endpoint it concerns.
pub fn deliver<T: Transport, E: Environment>(endpoint: &mut Endpoint<T, E>, event: LinkEvent) {
    match event {
        LinkEvent::Ready(peer) => endpoint.peer_ready(&peer),
        LinkEvent::Received(peer, bytes) => endpoint.receive(&peer, bytes),
        LinkEvent::Addressed(peer, member, bytes) => {
            endpoint.receive_addressed(&peer, &member, bytes);
        }
        LinkEvent::Unsent(peer, bytes, attempts) => endpoint.transmit_failed(
            &peer,
            bytes,
            attempts,
            TransportFailure {
                retryable: true,
                message: Some("the link closed before the envelope was written".to_string()),
                queue_full: None,
            },
        ),
        LinkEvent::Refused(peer, bytes, attempts, status) => {
            endpoint.peer_refused(&peer, bytes, attempts, alloc::format!("HTTP {status}"));
        }
        LinkEvent::Expired(peer, bytes) => endpoint.peer_expired(&peer, &bytes),
        LinkEvent::Lost(peer, _) => endpoint.peer_not_ready(&peer),
        LinkEvent::Interrupted(peer, _) => endpoint.peer_interrupted(&peer),
        LinkEvent::Restarted(peer) => endpoint.peer_restarted(&peer),
        LinkEvent::Unauthenticated(peer, _) => endpoint.peer_unauthenticated(&peer),
        LinkEvent::Carried(peer, envelopes) => endpoint.peer_carried(&peer, &envelopes),
        LinkEvent::Fenced(peer, envelopes) => endpoint.peer_fenced(&peer, &envelopes),
        LinkEvent::Notified(peer, value, data) => endpoint.peer_notified(&peer, &value, data),
        LinkEvent::Unsubscribed(peer, value, why) => {
            endpoint.peer_unsubscribed(&peer, &value, &why);
        }
        LinkEvent::ValuesHeld(peer, held) => endpoint.peer_values_held(&peer, held),
        LinkEvent::Person(peer, event) => {
            if let Some(person) = event.acts() {
                endpoint.act_under(&peer, person);
            }
        }
    }
}

/// Whether `name` is a path segment as it stands: RFC 3986's unreserved characters, so no
/// encoding can make two names one. It is also a key expression chunk as it stands, which is why
/// the Zenoh binding asks the same question of a machine name. The runtime's, which reads an
/// instance's origin by it too (docs/adr/0113, D2).
pub use sce_rust_runtime::helpers::send::is_path_segment;
