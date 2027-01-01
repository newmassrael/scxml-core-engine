// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The decisions of the HTTPS binding's dialing side (SCE_MESH.md section 22), as a state machine
//! that moves nothing: it has no thread, lock, clock, timer, random source or transport. A shell
//! gives [`ClientCore::step`] what happened, as an [`Input`], and carries out what it answers, as
//! [`Effect`]s; the native shell is the client of the module `client`.
//!
//! A step is a function of the core and its input alone, and both sides of it are plain data, so
//! the inputs of a run with the effects each gave are the run's trace, and the same inputs give
//! the same effects again. A trace holds each request whole, its `Authorization` among it: it is
//! as secret as the credential.
//!
//! **What the shell owes the core.** It gives one input at a time. It tells its host the
//! [`Effect`]s of a step in their order, and those of one step before those of the next. It does
//! what a lane is asked ([`Effect::Ask`]) one task at a time in the order asked, and gives back the
//! input each [`Task`] names. A [`Task::Stop`] ends a [`Task::Wake`] still being waited out, another
//! [`Task::Wake`] takes its place, and a [`Task::Within`] shortens a [`Task::Carry`]; nothing else
//! is asked of a lane that has a task unanswered.
//!
//! **The freshness step** (docs/adr/0117, D4). A client of the `key` authenticator signs, with
//! each request, the last value of the freshness step its server gave it (`Sce-Mesh-Fresh`), and
//! takes a value from a `200` it took and from a `401` that refuses a request for its freshness,
//! each verified under `verify:` when the binding verifies. A refusal took nothing in: what the
//! request carried goes again, at once when the client now holds a value other than the one
//! refused, and after the lane's backoff when it does not. The values are in the trace, in the
//! requests that sign them and the answers that give them.
//!
//! **A status the server answered** (docs/adr/0181, D13). Each status is of one class
//! (`StatusClass`, which `tests/mesh/https_status_classes.json` holds the C++ core to as well),
//! and the class says what becomes of what the request carried: taken in, sent again after load
//! shed, handed back to go again under the retry policy, sent again once after a refusal of the
//! credential, sent again one envelope to an exchange after a body too large, or refused for good
//! ([`LinkEvent::Refused`]), each envelope with the attempts it was transmitted with.
//!
//! **A request's deadline** (docs/adr/0248, D5, the amendment of 2026-12-28). Before the send lane
//! makes an exchange while a request with a deadline waits, it asks for the moment
//! ([`Task::Draw`]), and what is at or past its deadline is told ([`LinkEvent::Expired`]) and
//! carried by no exchange. The moment is in the trace, in the [`Drawn`] that says it.
//!
//! **What its server did not take in** (docs/adr/0248, D5, the amendment of 2026-12-28) is the
//! module `left_out`'s: a `200` may name some of what its request carried as not taken in, which
//! the send lane carries again after the wait the server asks, and goes on with the rest.
//!
//! **An instance of an open machine** (docs/adr/0113, D4 and D5; docs/formal/OpenInstances.tla).
//! A client whose URL names the pair `<machine>/<instance>` joins before it carries anything: the
//! poll lane's exchange is a join, which names no incarnation and carries a nonce, the same one
//! while a join is repeated, and the send lane waits. It takes the incarnation the join is offered
//! (`ETag`), and makes every other exchange under it (`If-Match`) with its low-water mark
//! (`Sce-Mesh-Mark`): the lowest number of what it carried that no `200` it took covered, or of
//! what waits to be carried. A fence of that incarnation (`412`) tells the host every envelope
//! the server had not acknowledged (`LinkEvent::Fenced`), carries none of it again, and joins
//! anew. The incarnation and the mark are in the trace, in the requests that carry them.
//!
//! **A membership the shell's store keeps** (docs/adr/0117, D5; docs/formal/BrowserNode.tla).
//! Several pages of one browser share one store, and a page may go on as the instance after
//! another took its lock, so the nonce of a join and the incarnation are the store's
//! ([`CoreSettings::kept`]), each changed in one transaction of it ([`Task::Keep`]), which answers
//! what the store holds after it ([`Input::Kept`]): a join carries the nonce the store holds,
//! drawn by whichever page wrote it first, so that two pages that join are offered the same
//! incarnation; an offer is written only where the store holds no incarnation and waits on the
//! join it answers, so that a page that did not notice does not bring back an incarnation that
//! ended; a fence lets go of the incarnation only where the store still holds it. The core goes on
//! under what the store answered, which may be another page's.
//!
//! **The person behind an instance** (docs/adr/0117, the amendment of 2026-12-27;
//! docs/formal/BrowserPerson.tla) is the module `trip`'s: the join that announces a proof and the
//! proof itself, on the lane that carries, what the server answers them, and the leave.
//!
//! The blob routes of the https binding: SCE_MESH.md §mesh-22.10.

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::mem;
use core::time::Duration;

use sce_rust_crypto::cose::TrustedKey;
use sce_rust_metrics::ExchangeOutcome;

use super::client_mailbox::{Mailbox, Mark, Numbering};
use super::fresh_step::Held;
use super::freshness::{step_of, FRESH_HEADER};
use super::partly::{Untaken, PARTIAL, PARTIAL_HEADER, UNTAKEN_HEADER};
use super::principal::PersonProof;
use super::signature::{
    content_digest, field_value, verify_refusal, verify_response, Answered, Refusal,
    CONTENT_DIGEST_HEADER, NONCE_HEADER,
};
use super::transfer::{Standing, Way};
use super::{
    entity_tag, incarnation_of, is_epoch, join_sequence, read_retry_after, split_sequence,
    HttpsFailure, HttpsRequest, HttpsResponse, LinkEvent, RequestMethod, RetryAfter, ACK_HEADER,
    CONTENT_TYPE, EPOCH_HEADER, ETAG_HEADER, FIRST_HEADER, HOLD_HEADER, IF_MATCH_HEADER,
    JOINING_FRESH_PROOF, JOINING_HEADER, JOINING_PROOF, MARK_HEADER,
};
use crate::frame::{self, LinkVersion, Unframed};
use crate::generated::envelope::Envelope;
use crate::link::{EndedBy, PersonEvent};
use crate::outbound::Attempts;
use crate::reconnect::Backoff;
use crate::values::holding::{Holding, Taken};
use crate::values::wire::{read_envelope, Cursor, Value, WireError};
use crate::values::ONE_ROW;
use sce_forge_runtime::codec::SceCursor;
use sce_rust_runtime::record_cbor;

mod left_out;
mod trip;

use left_out::LeftOut;
pub(super) use trip::PersonSettings;
use trip::Trip;

/// Headers, in order, each a name and its value.
pub(super) type Fields = Vec<(String, String)>;

/// What a core decides by: one client's binding, as the shell read it from its settings.
pub(super) struct CoreSettings {
    /// The server machine's name: the peer every [`LinkEvent`] is of.
    pub(super) server: String,
    /// The URL every exchange posts to.
    pub(super) url: String,
    /// The same URL as a signature covers it (`@target-uri`, SCE_MESH.md section 22.9).
    pub(super) target_uri: String,
    /// The `Authorization` header, when the credential is one.
    pub(super) authorization: Option<String>,
    /// Whether the client signs its requests (the `key` authenticator). The key is the shell's.
    pub(super) signs: bool,
    /// The keys a `200` is verified under, when the binding verifies what its server sends.
    pub(super) verify: Option<Vec<TrustedKey>>,
    /// How long a poll asks the server to hold it while nothing waits.
    pub(super) hold: Duration,
    /// How long an exchange may take beyond the hold it asks for before it is a timeout.
    pub(super) exchange_timeout: Duration,
    /// The most bytes of envelopes one exchange carries; a larger envelope is carried alone.
    pub(super) max_body_bytes: usize,
    /// The waits of a lane between exchanges after a failed one.
    pub(super) backoff: Backoff,
    /// deploy.yaml's `receipt: durable` (docs/adr/0109, D10; SCE_MESH.md section 10.11).
    pub(super) durable: bool,
    /// Whether the client is an instance of an open machine (docs/adr/0113, D1), whose URL names
    /// the pair: it joins before it carries anything, and makes every other exchange under the
    /// incarnation its server offered it.
    pub(super) instance: bool,
    /// The machine the client speaks as, and its instance when it is one: the sender each
    /// `valueSubscribe` it sends names (docs/adr/0152, D4).
    pub(super) own: String,
    pub(super) own_instance: Option<String>,
    /// The values of the server the client may subscribe to (docs/adr/0152, D1 and D6), each
    /// with the record it is presented as. Empty for a binding that carries no subscription.
    pub(super) subscribed: Vec<Subscribable>,
    /// What the client held of its subscriptions when its host last kept it (docs/adr/0152,
    /// D7): the subscriptions the machine made and their cursors, which the client names again
    /// from its first request, so that it is owed the change since them and the machine, which
    /// holds the values it was told, is told nothing twice. Empty for a client that holds none.
    pub(super) values: Holding,
    /// Where an instance keeps its membership (docs/adr/0117, D5): `None` in the core, as a
    /// native instance does; `Some` in the shell's store, which the pages of one browser share,
    /// with what the store held when the shell started. Read only of an instance.
    pub(super) kept: Option<Kept>,
    /// What an instance that may act for a person is held to (docs/adr/0117, the amendment of
    /// 2026-12-27); `None` for a client that knows of no people. Read only of an instance.
    pub(super) person: Option<PersonSettings>,
}

impl CoreSettings {
    /// How a transfer of a blob reaches the server (docs/adr/0153, D6).
    pub(super) fn way(&self) -> Way {
        Way {
            url: self.url.clone(),
            target_uri: self.target_uri.clone(),
            authorization: self.authorization.clone(),
            signs: self.signs,
            verify: self.verify.clone(),
            instance: self.instance,
        }
    }
}

/// A value of the server the client may subscribe to (docs/adr/0152, D1 and D6): the id of the
/// publisher's variable it is, and the description of the record of `field.notify.<value>` it is
/// presented to the machine as (`sce_rust_runtime::record_cbor::decode`). Where its session's
/// key is read is the shell's, which gives the core the key of each subscribe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subscribable {
    pub(super) value: String,
    pub(super) record: String,
}

impl From<&crate::peers::Subscribed> for Subscribable {
    fn from(subscribed: &crate::peers::Subscribed) -> Self {
        Subscribable {
            value: subscribed.value.to_string(),
            record: subscribed.record.to_string(),
        }
    }
}

/// What the shell's store holds of an instance's membership (docs/adr/0117, D5;
/// docs/formal/BrowserNode.tla, the variables `sinc` and `sjn`): the incarnation it took, and the
/// nonce of the join it waits on while it holds none, and whether the incarnation was confirmed by
/// a proof of a person (docs/formal/BrowserPerson.tla, `sfor`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "browser"),
    allow(
        dead_code,
        reason = "only the browser shell keeps a membership in its store (docs/adr/0117, D5)"
    )
)]
pub(super) struct Kept {
    pub(super) incarnation: Option<u64>,
    pub(super) nonce: Option<String>,
    pub(super) person: bool,
}

/// A change of an instance's membership that the shell makes in one transaction of its store
/// (docs/adr/0117, D5), which answers what the store holds after it: [`Input::Kept`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(feature = "browser"),
    allow(
        dead_code,
        reason = "only the browser shell keeps a membership in its store (docs/adr/0117, D5)"
    )
)]
pub(super) enum Keep {
    /// Keep `nonce`, drawn for a join, where the store holds neither an incarnation nor the nonce
    /// of a join (`PNonce`).
    Nonce(String),
    /// Keep `incarnation`, which the join that carried `nonce` was offered, where the store holds
    /// no incarnation and waits on that join (`PTake`); what was accepted while it held none is
    /// accepted under it.
    Offer { incarnation: u64, nonce: String },
    /// Let go of `incarnation`, which its server fenced, where the store holds it, and delete in
    /// the same transaction what was kept under it (`PFenced`; docs/adr/0117, D6).
    Fenced(u64),
    /// Keep the incarnation a proof of a person confirmed, where the store's trip is of it, in
    /// place of the one before, and delete in the same transaction what was kept under that one
    /// (docs/formal/BrowserPerson.tla, `PConfirmed`).
    Confirmed(u64),
}

/// One of the client's two lines of exchanges, each with at most one in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
    /// One held exchange after another, carrying nothing.
    Poll,
    /// An exchange that asks for no hold whenever the outbox holds something.
    Send,
}

/// What happened, as the shell tells the core. One that a lane is not waiting for gives no effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Input {
    /// The shell started: it carries out what it is asked from now on.
    Started,
    /// The core of the machine transmitted an envelope to the server.
    Transmitted(Transmission),
    /// [`Task::Draw`] is done: what was drawn, or `None` when the random source gave nothing.
    Drawn(Lane, Option<Drawn>),
    /// [`Task::Sign`] is done: the fields that sign the request, or `None` when they could not be
    /// made.
    Signed(Lane, Option<Fields>),
    /// [`Task::Carry`] is done: what the exchange ended as.
    Answered(Lane, Result<HttpsResponse, HttpsFailure>),
    /// [`Task::Wake`] is done: the moment the lane waited for has come.
    Woken(Lane),
    /// [`Task::Keep`] is done: what the store holds of the membership after it.
    #[cfg_attr(
        not(feature = "browser"),
        allow(
            dead_code,
            reason = "only the browser shell keeps a membership in its store (docs/adr/0117, D5)"
        )
    )]
    Kept(Lane, Kept),
    /// The host reported what a durable checkpoint of its own holds (docs/adr/0109, D10).
    Held(Received),
    /// The machine asked to subscribe to, or to end its subscription to, the value `value` of
    /// the server, of the session `session_key` (docs/adr/0152, D6).
    Subscribe {
        value: String,
        session_key: Option<String>,
        ends: bool,
    },
    /// The host asks for an offer a proof of a person is made for, by a join of `nonce`, or of one
    /// drawn for it, that asks for a new authentication where `fresh` (docs/adr/0117, points 1 and
    /// 9 of the amendment of 2026-12-27).
    SignIn { nonce: Option<String>, fresh: bool },
    /// The host gives the proof made for the offer of `incarnation`, at `moment` since the Unix
    /// epoch: it is sent until the server says what became of it.
    Prove {
        incarnation: u64,
        proof: Vec<u8>,
        moment: Duration,
    },
    /// The person's time is over by the host's clock (point 7).
    #[cfg_attr(
        not(feature = "browser"),
        allow(
            dead_code,
            reason = "only the browser shell shows a person's values, and so keeps their time"
        )
    )]
    Lapsed,
    /// The instance leaves, and each of these incarnations is given up at the server (point 9).
    Leave(Vec<u64>),
    /// The client stops.
    Stop,
}

/// An envelope the core of the machine transmitted to the server: the link frame an exchange
/// carries it in (SCE_MESH.md section 22.2), which the shell made, for every other member of the
/// group the server realises or for one alone, and the attempts the core made to send it before
/// this one (section 16.7 row 3). The client keeps the attempts with the frame and hands them back
/// with its envelope when an exchange did not deliver it ([`LinkEvent::Unsent`]) or its server
/// refused it for good ([`LinkEvent::Refused`]), so that the core counts on from them. The one
/// send the client makes again of its own that it counts is the one after a refusal of the
/// credential (docs/adr/0181, D13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Transmission {
    pub(super) message: Vec<u8>,
    pub(super) attempts: Attempts,
    /// Its server refused the credential of an exchange that carried it, and it goes again once
    /// under the credential as it stands: a second refusal is final.
    pub(super) credential_refused: bool,
    /// An exchange of several envelopes carried it in a body its server found too large: it goes
    /// again in an exchange of its own, where a `413` is final.
    pub(super) alone: bool,
    /// Its server left it out of what it took in of an exchange that carried it, and it goes again
    /// after the wait its server asked (docs/adr/0248, D5).
    pub(super) left_out: bool,
    /// The deadline of the request it is (`deadline_unix_ms`), in milliseconds since the Unix
    /// epoch, past which no exchange carries it ([`LinkEvent::Expired`]); none for an envelope
    /// that has none.
    pub(super) deadline: Option<u64>,
}

impl Transmission {
    /// `message`, transmitted with the attempts made to send it before.
    pub(super) fn new(message: Vec<u8>, attempts: Attempts) -> Self {
        let deadline = deadline_of(&message);
        Transmission {
            message,
            attempts,
            credential_refused: false,
            alone: false,
            left_out: false,
            deadline,
        }
    }
}

/// What a status the server answered says of the request it answers, and so of what the request
/// carried (SCE_MESH.md section 22.4; docs/adr/0181, D13). One table, which both cores are held
/// to by `tests/mesh/https_status_classes.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusClass {
    /// `200`: taken in (section 22.3).
    Taken,
    /// `429` and `503`: the server sheds load. What was carried goes again after the wait it
    /// asks, and no attempt is counted (RFC 6585 section 4; RFC 9110 section 15.6.4).
    Shed,
    /// `408`, `421`, `425`, and every `5xx` but `501`, `503` and `505`: the server did not
    /// take the request, and may when it is asked again. What was carried is handed back to go
    /// again under the retry policy (RFC 9110 sections 15.5.9, 15.5.20 and 15.6; RFC 8470
    /// section 5.2).
    Retry,
    /// `401`: the credential was refused. What was carried goes again once under the credential
    /// as it stands, that send counted, and a second refusal is final (RFC 9110 section 15.5.2).
    Credential,
    /// `413`: the body was larger than the server takes. What several envelopes made goes again
    /// one to an exchange, and a `413` of one alone is final (RFC 9110 section 15.5.14).
    Smaller,
    /// `412`: the fence of an exchange made under an incarnation (docs/adr/0113, D4); of an
    /// exchange that named none, final (RFC 9110 section 15.5.13).
    Fence,
    /// Every other status: the server's final answer to the request, which asking again does not
    /// change. What was carried is given up (RFC 9110 sections 15.5 and 15.6.2, 15.6.6).
    Final,
}

/// The class of the status `status`.
fn class_of(status: u16) -> StatusClass {
    match status {
        200 => StatusClass::Taken,
        401 => StatusClass::Credential,
        408 | 421 | 425 => StatusClass::Retry,
        412 => StatusClass::Fence,
        413 => StatusClass::Smaller,
        429 | 503 => StatusClass::Shed,
        500 | 502 | 504 | 506..=599 => StatusClass::Retry,
        _ => StatusClass::Final,
    }
}

/// What a lane's request needs that a core without a random source and a clock cannot make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Drawn {
    /// A fresh nonce (`draw_nonce` of the module `signature`).
    pub(super) nonce: String,
    /// The moment, since the Unix epoch.
    pub(super) moment: Duration,
}

/// What the shell does, in the order a step gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Effect {
    /// Report an exchange by the status its server answered, or none (docs/adr/0109, D16).
    Count(ExchangeOutcome),
    /// Tell the host.
    Tell(LinkEvent),
    /// Do this for a lane.
    Ask(Lane, Task),
}

/// What a lane needs done, and the [`Input`] that says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Task {
    /// Draw a nonce and read the moment, for a request that is verified against or signed, or before
    /// one is made of what waits, where a request with a deadline or something its server left out
    /// does: [`Input::Drawn`].
    Draw,
    /// Make the fields that sign the request of `method` and of these `headers` to `target_uri`, as
    /// made at `created` (seconds since the Unix epoch): [`Input::Signed`].
    Sign {
        method: RequestMethod,
        target_uri: String,
        headers: Fields,
        created: i64,
    },
    /// Carry this exchange: [`Input::Answered`].
    Carry(HttpsRequest),
    /// The exchange the lane carries takes no longer than this from now, unless its own bound comes
    /// first; it then ended as any exchange past its bound did. A shell that cannot shorten an
    /// exchange under way leaves it its own bound. Nothing answers this.
    Within(Duration),
    /// Wait: [`Input::Woken`]. A wait of no time lets what the host is doing go on first, so that
    /// what it transmits together is carried together. One asked of a lane that still waits takes the
    /// place of that wait.
    Wake(Wait),
    /// Make this change of the membership in one transaction of the store: [`Input::Kept`].
    Keep(Keep),
    /// The lane is over: it makes no exchange any more, and no input of it is awaited.
    Stop,
}

/// What a lane waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wait {
    /// This long, from now.
    For(Duration),
    /// This long, from now, spread as [`Backoff::delay`] spreads a wait with `jitter`.
    Spread(Duration),
    /// This moment, since the Unix epoch; one already past is no wait.
    Until(Duration),
}

/// Where a client stands in its server's mailbox (SCE_MESH.md section 22.3): the incarnation
/// the mailbox numbers in (`None` before the first `200`) and the highest number the client
/// handed its host. Read by a host that checkpoints under `receipt: durable` before it applies
/// what the client handed it, and reported back once a checkpoint that holds it is durable
/// (`HttpsClient::received`, `HttpsClient::held`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Received {
    pub epoch: Option<String>,
    pub number: u64,
}

/// What a request was sent with that its response is read against: where its acknowledgement
/// stood, the generation of the value of the freshness step it signed (0 for none), and, when the
/// client verifies, what of it the response's signature covers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    /// How many envelopes it carried, whose places its response names what it left out by.
    carried: usize,
    mark: Mark,
    fresh: u64,
    answered: Option<Answered>,
    /// What the request asked of an instance's membership (docs/adr/0113, D4): nothing, for a
    /// client that is no instance.
    asked: Asked,
    /// The cursor the request named of each subscription, by number (docs/adr/0152, D7): what
    /// a page of its response is read against.
    named: Vec<(u64, Cursor)>,
    /// The nonce a join carried: what an offer that answers it is kept for (docs/adr/0117, D5).
    nonce: Option<String>,
}

/// What an instance's request asked of its membership (docs/adr/0113, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Nothing: the client is no instance.
    Nothing,
    /// To be offered an incarnation: a join, which names none and carries nothing.
    Join,
    /// To be taken in under this incarnation.
    Under(u64),
    /// To be offered an incarnation a proof of a person confirms, of a new authentication where
    /// `fresh`: a join that says so (docs/adr/0117, point 5 of the amendment of 2026-12-27).
    Announced { fresh: bool },
    /// To be taken in for a person, under this incarnation, by the proof the request is.
    Proof(u64),
    /// To end this incarnation; `again` when a refusal of its freshness had it asked once more.
    Leave { incarnation: u64, again: bool },
}

impl Asked {
    /// Whether a request that asks this is a join, whose nonce its offer is kept for.
    fn joins(self) -> bool {
        match self {
            Asked::Join | Asked::Announced { .. } => true,
            Asked::Nothing | Asked::Under(_) | Asked::Proof(_) | Asked::Leave { .. } => false,
        }
    }

    /// Whether a request that asks this carries what waits, acknowledges what arrived and names the
    /// subscriptions: one that is about the membership alone does none of it.
    fn exchanges(self) -> bool {
        match self {
            Asked::Nothing | Asked::Under(_) => true,
            Asked::Join | Asked::Announced { .. } | Asked::Proof(_) | Asked::Leave { .. } => false,
        }
    }
}

/// What an instance of an open machine holds of its membership of its server (docs/adr/0113, D4
/// and D5; docs/formal/OpenInstances.tla, the variables `cinc`, `cjn` and `slot`).
#[derive(Debug, Default)]
struct Membership {
    /// The incarnation its server offered it and it took, which every exchange names in
    /// `If-Match`; `None` while it joins.
    incarnation: Option<u64>,
    /// The nonce of the join it waits on: drawn by its first join and carried again by a join
    /// repeated, so that the server offers it the same incarnation (D4, `SameOffer`).
    nonce: Option<String>,
    /// Whether the incarnation and the nonce are the shell's store's (docs/adr/0117, D5), which
    /// the core changes only through [`Task::Keep`] and takes as the store answers.
    kept: bool,
    /// What exchanges carried under the incarnation that no `200` it took covered yet, each
    /// once, oldest first: what a fence reports as of unknown outcome.
    uncovered: Vec<Vec<u8>>,
    /// One past the highest number an exchange carried, 1 before any: the low-water mark while
    /// nothing is uncovered or waits to be carried.
    next: u64,
    /// Whether the incarnation was confirmed by a proof of a person.
    person: bool,
    /// Whether the server took an exchange under the incarnation since the client started, or since
    /// the person's time was over by the host's clock.
    answered: bool,
    /// Whether the instance joins for nobody while it holds no incarnation.
    joins: bool,
    /// Whether an incarnation ended here otherwise than an instance that acts for nobody is fenced:
    /// an answer under it that comes later is somebody else's.
    parted: bool,
}

/// The number a sender gave the envelope `message` carries in its stream (`sequence_no`), when
/// it is an envelope that carries one. A message is a link frame (SCE_MESH.md section 22.2), and
/// bytes that are no frame are read as they are.
fn number_of(message: &[u8]) -> Option<u64> {
    field_of(message, |envelope| envelope.sequence_no)
}

/// The deadline of the envelope `message` carries (`deadline_unix_ms`), when it is an envelope that
/// has one, read as [`number_of`] reads its number.
fn deadline_of(message: &[u8]) -> Option<u64> {
    field_of(message, |envelope| envelope.deadline_unix_ms)
}

/// What `field` reads of the envelope `message` carries.
fn field_of(message: &[u8], field: impl Fn(&Envelope<'_>) -> Option<u64>) -> Option<u64> {
    let envelope = frame::unframe(message).map_or(message, |unframed| unframed.envelope);
    Envelope::decode(&mut SceCursor::new(envelope))
        .ok()
        .and_then(|envelope| field(&envelope))
}

/// The value a message of a response carries (docs/adr/0152, D4), read as its frame's envelope:
/// `None` for a message of the mailbox.
fn value_of(message: &[u8]) -> Option<Result<Value, WireError>> {
    read_envelope(&frame::envelope_of(message)).map(|(_, value)| value)
}

/// What of a message an exchange carried the host is told back (unsent, carried, fenced): the
/// envelope of a frame for the group, and bytes that are no frame as they are. An answer to one
/// member of a causal group is not told back: it is never sent again nor raised, since the
/// member's next vector asks again (docs/adr/0085, section 3.4).
fn told_of(message: Vec<u8>) -> Option<Vec<u8>> {
    match frame::unframe(&message) {
        Ok(Unframed {
            member: Some(_), ..
        }) => None,
        Ok(Unframed { envelope, .. }) => Some(envelope.to_vec()),
        Err(_) => Some(message),
    }
}

/// What of the messages an exchange carried the host is told back, each as [`told_of`] says.
fn told_back(messages: impl IntoIterator<Item = Vec<u8>>) -> Vec<Vec<u8>> {
    messages.into_iter().filter_map(told_of).collect()
}

/// The messages of `transmissions`, in order.
fn messages(transmissions: Vec<Transmission>) -> impl Iterator<Item = Vec<u8>> {
    transmissions
        .into_iter()
        .map(|transmission| transmission.message)
}

/// One of the profile's checks of a signed answer: `verify_response` of a `200`, `verify_refusal`
/// of a refusal for freshness.
type Verifier = fn(
    &[TrustedKey],
    u16,
    &dyn Fn(&str) -> Option<String>,
    &[u8],
    &Answered,
) -> Result<(), Refusal>;

/// The number an incarnation's 32 hexadecimal digits spell, and none for any other text.
fn epoch_number(text: &str) -> Option<u128> {
    if is_epoch(text) {
        u128::from_str_radix(text, 16).ok()
    } else {
        None
    }
}

/// The 32 digits of an incarnation, as [`epoch_number`] reads them.
fn epoch_text(epoch: u128) -> String {
    alloc::format!("{epoch:032x}")
}

/// An exchange from the moment its lane began it: the envelopes its request carries, and what the
/// request was sent with.
struct Exchange {
    carried: Vec<Transmission>,
    sent: Sent,
}

/// Where a lane is.
enum Phase {
    /// It waits for something to carry, or for the shell to start.
    Idle,
    /// It waits for [`Input::Woken`].
    Waiting,
    /// It waits for [`Input::Woken`], for what its server left out, and for something to carry as an
    /// idle lane does ([`ClientCore::rest`]).
    Resting,
    /// It waits for [`Input::Drawn`], by whose moment what is past its deadline is withdrawn
    /// before an exchange is made of what waits ([`ClientCore::reads_the_moment`]).
    Reading,
    /// It waits for [`Input::Drawn`], which this request needs.
    Drawing(Exchange, HttpsRequest),
    /// It waits for [`Input::Signed`], which this request needs.
    Signing(Exchange, HttpsRequest),
    /// It waits for [`Input::Answered`].
    InFlight(Exchange),
    /// It waits for [`Input::Kept`], and then goes on as this says.
    Keeping(Keeping),
    /// It makes no exchange any more.
    Stopped,
}

/// What a lane does once the store answered a change of the membership (docs/adr/0117, D5).
enum Keeping {
    /// Make the join, with the nonce the store holds; or none, where the store holds an
    /// incarnation. Boxed: a join carries its whole exchange and request, which [`Self::Resume`]
    /// does not.
    Join(Box<Joining>),
    /// Go on under what the store holds, after an offer or a fence.
    Resume,
    /// The proof of this incarnation was taken: go on under what the store holds, the person's
    /// where it kept it.
    Confirmed(u64),
}

/// A join that waits for the store's nonce: the join `request` of `exchange`, its moment drawn
/// as `moment`.
struct Joining {
    exchange: Exchange,
    request: HttpsRequest,
    moment: Duration,
}

struct LaneState {
    phase: Phase,
    /// The exchanges since the lane's last `200` that ended otherwise, which its backoff grows by.
    failures: u32,
    /// Whether the wait the lane is in is one its server asked for (`Retry-After`).
    asked_to_wait: bool,
}

impl LaneState {
    fn new() -> Self {
        LaneState {
            phase: Phase::Idle,
            failures: 0,
            asked_to_wait: false,
        }
    }
}

/// Whether the moment was read before an exchange was made, and with what was drawn beside it,
/// which the exchange uses where it needs it.
enum Moment {
    Unread,
    Read(Option<Drawn>),
}

/// What an exchange's outcome asks of the lane that made it.
enum Then {
    /// Go on at once.
    Continue,
    /// Wait at least this long first: the server asked (`Retry-After`) or the exchange failed.
    Wait(Wait),
    /// Wait for the store's answer to a change of the membership the step asked
    /// ([`Task::Keep`]), and then go on under what it holds, as this says.
    Keep(Keeping),
    /// Make no exchange any more: the client stopped.
    Stop,
}

/// The client's state, and the one function that moves it ([`ClientCore::step`]).
pub(super) struct ClientCore {
    settings: CoreSettings,
    /// What the core of the machine transmitted and the next exchanges carry, oldest first.
    outbox: VecDeque<Transmission>,
    /// What the server left out of what it took in, oldest first, until its wait is over.
    left_out: VecDeque<LeftOut>,
    /// Where the client stands in its server's mailbox, which every request acknowledges.
    mailbox: Mailbox,
    ready: bool,
    stopped: bool,
    /// Whether the last `200` did not verify under `verify:`, so that a run of them is told once
    /// (SCE_MESH.md section 16.7 row 19, once per edge).
    unauthenticated: bool,
    /// What the client knows of the value of the freshness step it signs (docs/adr/0117, D4), and
    /// the value's text; read only by a client that signs.
    fresh: Held,
    fresh_value: Option<String>,
    poll: LaneState,
    send: LaneState,
    /// What the client holds of its membership, when it is an instance of an open machine.
    membership: Option<Membership>,
    /// Where the client is on the way to its next person, and the incarnations it gives up at its
    /// server, each with whether it was asked before (docs/adr/0117, the amendment of 2026-12-27).
    trip: Option<Trip>,
    leaving: VecDeque<(u64, bool)>,
    /// What the client holds of the values it subscribes to (docs/adr/0152, D3 and D7), and
    /// whether a subscription was made or ended since a request last named them.
    values: Holding,
    values_moved: bool,
    /// The run of the trace this core's steps are recorded in, while its tests record one
    /// ([`super::client_core_trace`]).
    #[cfg(test)]
    run: Option<usize>,
}

impl ClientCore {
    pub(super) fn new(mut settings: CoreSettings) -> Self {
        let mailbox = Mailbox::new(settings.durable);
        // docs/adr/0117, D5: an instance whose membership the shell's store keeps starts from
        // what the store holds.
        let membership = settings.instance.then(|| {
            let kept = settings.kept.clone();
            Membership {
                incarnation: kept.as_ref().and_then(|kept| kept.incarnation),
                nonce: kept.as_ref().and_then(|kept| kept.nonce.clone()),
                kept: kept.is_some(),
                next: 1,
                person: kept.as_ref().is_some_and(|kept| kept.person),
                // Where every instance acts for a person, none joins for nobody.
                joins: !matches!(
                    settings.person.as_ref().map(|person| person.proof),
                    Some(PersonProof::Required)
                ),
                ..Membership::default()
            }
        });
        #[cfg(test)]
        let run = super::client_core_trace::begin(&settings);
        let values = core::mem::take(&mut settings.values);
        ClientCore {
            settings,
            outbox: VecDeque::new(),
            left_out: VecDeque::new(),
            mailbox,
            ready: false,
            stopped: false,
            unauthenticated: false,
            fresh: Held::new(),
            fresh_value: None,
            poll: LaneState::new(),
            send: LaneState::new(),
            membership,
            trip: None,
            leaving: VecDeque::new(),
            values,
            values_moved: false,
            #[cfg(test)]
            run,
        }
    }

    /// Whether the client stopped: it takes no envelope from the core of the machine any more.
    pub(super) fn stopped(&self) -> bool {
        self.stopped
    }

    /// Where the client stands in its server's mailbox.
    pub(super) fn received(&self) -> Received {
        Received {
            epoch: self.mailbox.epoch.map(epoch_text),
            number: self.mailbox.ack,
        }
    }

    /// What a transfer of a blob begun now takes of the client (docs/adr/0153, D6): how it reaches
    /// its server, and where the client stands. It moves nothing of the core.
    pub(super) fn blobs_by(&self) -> (Way, Standing) {
        let membership = self.membership.as_ref();
        let standing = Standing {
            incarnation: membership.and_then(|membership| membership.incarnation),
            fresh: self.fresh_value.clone(),
        };
        (self.settings.way(), standing)
    }

    /// Take `input`, and answer what the shell does now.
    pub(super) fn step(&mut self, input: Input) -> Vec<Effect> {
        #[cfg(test)]
        let traced = self.run.map(|run| (run, input.clone()));
        let mut effects = Vec::new();
        match input {
            Input::Started => self.start(&mut effects),
            Input::Transmitted(transmission) => self.transmit(transmission, &mut effects),
            Input::Drawn(lane, drawn) => self.take_drawn(lane, drawn, &mut effects),
            Input::Signed(lane, fields) => self.take_signed(lane, fields, &mut effects),
            Input::Answered(lane, outcome) => self.take_answer(lane, outcome, &mut effects),
            Input::Woken(lane) => self.wake(lane, &mut effects),
            Input::Kept(lane, kept) => self.take_kept(lane, kept, &mut effects),
            Input::Held(received) => self.hold(&received),
            Input::Subscribe {
                value,
                session_key,
                ends,
            } => self.subscribe(&value, session_key.as_deref(), ends, &mut effects),
            Input::SignIn { nonce, fresh } => self.sign_in(nonce, fresh, &mut effects),
            Input::Prove {
                incarnation,
                proof,
                moment,
            } => self.prove(incarnation, proof, moment, &mut effects),
            Input::Lapsed => self.lapse(),
            Input::Leave(incarnations) => self.leave_server(&incarnations, &mut effects),
            Input::Stop => self.stop(&mut effects),
        }
        #[cfg(test)]
        if let Some((run, input)) = traced {
            super::client_core_trace::record(run, &input, &effects);
        }
        effects
    }

    /// The first poll is made at once, unless the client can do nothing before its host brings it a
    /// person, which the host is told.
    fn start(&mut self, effects: &mut Vec<Effect>) {
        if self.needs_a_person() {
            self.tell_of_person(PersonEvent::Needed, effects);
        } else if matches!(self.poll.phase, Phase::Idle) {
            self.wait(Lane::Poll, Wait::For(Duration::ZERO), effects);
        }
    }

    /// What the core of the machine transmits waits for the send lane's next exchange. A client
    /// that stopped hands it back.
    fn transmit(&mut self, transmission: Transmission, effects: &mut Vec<Effect>) {
        if self.stopped {
            self.hand_back(alloc::vec![transmission], effects);
            return;
        }
        self.outbox.push_back(transmission);
        if self.rests(Lane::Send) {
            self.wait(Lane::Send, Wait::For(Duration::ZERO), effects);
        }
    }

    /// Whether the binding lists the value `value` of the server among those the client may
    /// subscribe to (docs/adr/0152, D6): what the browser shell asks before it steps the core,
    /// as the native shell reads its own list for where a session's key is read.
    #[cfg_attr(
        not(feature = "browser"),
        allow(
            dead_code,
            reason = "only the browser shell asks the core which values its binding lists"
        )
    )]
    pub(super) fn subscribes_to(&self, value: &str) -> bool {
        self.subscribable(value).is_some()
    }

    /// The value the server publishes that this client may subscribe to by the name `value`
    /// (docs/adr/0152, D6), when its binding lists it.
    fn subscribable(&self, value: &str) -> Option<&Subscribable> {
        self.settings
            .subscribed
            .iter()
            .find(|subscribable| subscribable.value == value)
    }

    /// Subscribe to the value `value` of the session `session_key`, or end the subscription
    /// (docs/adr/0152, D6): the next request names it, and the send lane makes one now, so that
    /// a held poll does not keep it waiting. A client that stopped makes no request any more.
    fn subscribe(
        &mut self,
        value: &str,
        session_key: Option<&str>,
        ends: bool,
        effects: &mut Vec<Effect>,
    ) {
        if self.stopped {
            return;
        }
        let moved = if ends {
            self.values.unsubscribe(value, session_key)
        } else {
            self.values.subscribe(value, session_key)
        };
        if moved {
            self.values_moved = true;
            self.tell_held(effects);
            if self.rests(Lane::Send) {
                self.wait(Lane::Send, Wait::For(Duration::ZERO), effects);
            }
        }
    }

    /// Tell the host what the client holds of its subscriptions now (docs/adr/0152, D7), after
    /// what it told of the values that moved it: the host keeps it with the checkpoint that holds
    /// what the machine did with them, as one write.
    fn tell_held(&self, effects: &mut Vec<Effect>) {
        effects.push(Effect::Tell(LinkEvent::ValuesHeld(
            self.settings.server.clone(),
            self.values.clone(),
        )));
    }

    fn wake(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        if matches!(self.lane(lane).phase, Phase::Waiting | Phase::Resting) {
            self.begin(lane, effects);
        }
    }

    /// A durable checkpoint of the host holds every envelope up to `received` (docs/adr/0109,
    /// D10). Text that spells no incarnation is of no mailbox the client knew.
    fn hold(&mut self, received: &Received) {
        let epoch = match &received.epoch {
            None => None,
            Some(text) => match epoch_number(text) {
                Some(epoch) => Some(epoch),
                None => return,
            },
        };
        self.mailbox.hold(epoch, received.number);
    }

    /// No exchange is begun after this, what waits, what the server left out before the rest, is
    /// handed back as not sent, and the server is lost. A lane with an exchange begun is over once
    /// that exchange ended; but an instance that leaves is not kept from it by its host's end, and
    /// the lane that carries ends after it. A person the instance acted for is over with the client that holds their membership
    /// ([`Self::end_with_client`]).
    fn stop(&mut self, effects: &mut Vec<Effect>) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.end_with_client(effects);
        let left: Vec<Transmission> = self
            .left_out
            .drain(..)
            .map(|left| left.transmission)
            .chain(self.outbox.drain(..))
            .collect();
        self.hand_back(left, effects);
        // A request waiting on the server can be answered only by an exchange this client makes,
        // and it makes none from now on: the link is lost whether or not it was ready.
        self.ready = false;
        effects.push(Effect::Tell(LinkEvent::Lost(
            self.settings.server.clone(),
            "the HTTPS client stopped".to_string(),
        )));
        for lane in [Lane::Poll, Lane::Send] {
            let leaves = lane == Lane::Send && !self.leaving.is_empty() && !self.send.asked_to_wait;
            let over = match self.lane(lane).phase {
                Phase::Idle => true,
                Phase::Waiting | Phase::Resting => !leaves,
                Phase::Reading
                | Phase::Drawing(..)
                | Phase::Signing(..)
                | Phase::InFlight(_)
                | Phase::Keeping(_)
                | Phase::Stopped => false,
            };
            if over {
                self.end(lane, effects);
            }
        }
    }

    /// Begin the lane's next exchange: a poll carries nothing and is held; a send carries what the
    /// outbox holds, up to the bound of one exchange, and asks for no hold, and waits when the
    /// outbox holds nothing.
    ///
    /// An instance of an open machine (docs/adr/0113, D4) joins first: while it holds no
    /// incarnation the poll lane's exchange is a join, which names none, carries nothing and asks
    /// for no hold, and the send lane waits. Every other exchange names the incarnation in
    /// `If-Match` and carries the instance's low-water mark ([`Self::carrying`]).
    ///
    /// One that has a person, or is to have one, does on the send lane what is about them first
    /// ([`Self::next_of_person`]), and joins for nobody only where it may
    /// ([`Self::joins_for_nobody`]).
    ///
    /// Where a request with a deadline waits, or something its server left out, the send lane reads
    /// the moment first: what is past its deadline is carried by no exchange
    /// ([`Self::withdraw_expired`]), and what was left out is once its wait is over
    /// ([`Self::bring_back`]).
    fn begin(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        self.lane(lane).asked_to_wait = false;
        if lane == Lane::Send && self.reads_the_moment() {
            self.lane(lane).phase = Phase::Reading;
            effects.push(Effect::Ask(lane, Task::Draw));
            return;
        }
        self.make(lane, Moment::Unread, effects);
    }

    /// Whether what waits to be carried has to be judged by the moment first.
    fn reads_the_moment(&self) -> bool {
        !self.left_out.is_empty()
            || self
                .outbox
                .iter()
                .any(|transmission| transmission.deadline.is_some())
    }

    /// Withdraw what waits and whose deadline is at or before `moment`: a request that nobody waits
    /// for any more, which each exchange until its server took it in would carry again. Its host is
    /// told each, and answers it with the deadline's error unless it did ([`LinkEvent::Expired`]).
    /// Its answer is no more an answer the instance has not, so the low-water mark may pass it.
    fn withdraw_expired(&mut self, moment: Duration, effects: &mut Vec<Effect>) {
        let now = u64::try_from(moment.as_millis()).unwrap_or(u64::MAX);
        let is_past = |transmission: &Transmission| {
            transmission
                .deadline
                .is_some_and(|deadline| deadline <= now)
        };
        let (left_out, waiting): (VecDeque<LeftOut>, VecDeque<LeftOut>) =
            mem::take(&mut self.left_out)
                .into_iter()
                .partition(|left| is_past(&left.transmission));
        self.left_out = waiting;
        let (expired, waiting): (VecDeque<Transmission>, VecDeque<Transmission>) =
            mem::take(&mut self.outbox).into_iter().partition(is_past);
        self.outbox = waiting;
        let left_out = left_out.into_iter().map(|left| left.transmission);
        for Transmission { message, .. } in left_out.chain(expired) {
            if let Some(membership) = self.membership.as_mut() {
                membership.uncovered.retain(|envelope| *envelope != message);
            }
            if let Some(envelope) = told_of(message) {
                effects.push(Effect::Tell(LinkEvent::Expired(
                    self.settings.server.clone(),
                    envelope,
                )));
            }
        }
    }

    /// Make the lane's next exchange, if it has one to make, with what was drawn as the `moment`
    /// was read.
    fn make(&mut self, lane: Lane, moment: Moment, effects: &mut Vec<Effect>) {
        let Some(asked) = self.next_asked(lane) else {
            if self.stopped {
                self.end(lane, effects);
            } else {
                self.rest(lane, effects);
            }
            return;
        };
        let carried = if lane == Lane::Send && asked.exchanges() {
            self.take_outbox()
        } else {
            Vec::new()
        };
        let hold = if lane == Lane::Poll && asked.exchanges() {
            self.settings.hold
        } else {
            Duration::ZERO
        };
        let mark = match asked {
            Asked::Nothing | Asked::Join | Asked::Under(_) => self.mailbox.acknowledging(),
            // What is about another incarnation acknowledges nothing of this one's mailbox.
            Asked::Announced { .. } | Asked::Proof(_) | Asked::Leave { .. } => Mark {
                ack: 0,
                epoch: None,
            },
        };
        // §mesh-22.1: what every request carries besides its body, the media type of the
        // §mesh-22.2 framing, the acknowledgement and the incarnation it counts in (none before
        // the first `200`), the hold, and the credential.
        let mut headers = alloc::vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), mark.ack.to_string()),
            (HOLD_HEADER.to_string(), hold.as_millis().to_string()),
        ];
        // docs/adr/0248, D5: the client goes on without some of what it carried.
        if !carried.is_empty() {
            headers.push((PARTIAL_HEADER.to_string(), PARTIAL.to_string()));
        }
        if let Some(epoch) = mark.epoch {
            headers.push((EPOCH_HEADER.to_string(), epoch_text(epoch)));
        }
        // docs/adr/0117, D4: a client that signs signs the last value of the freshness step its
        // server gave it, and records which, so that a refusal of it is told from one of another.
        let mut fresh = 0;
        if self.settings.signs {
            if let Some(value) = &self.fresh_value {
                headers.push((FRESH_HEADER.to_string(), value.clone()));
                fresh = self.fresh.generation;
            }
        }
        // docs/adr/0113, D4 and D5: an exchange under an incarnation names it, and carries the
        // lowest number whose answer the instance has not; a join names none.
        let under = match asked {
            Asked::Nothing | Asked::Join | Asked::Announced { .. } => None,
            Asked::Under(under) => Some((under, self.carrying(&carried))),
            // Nothing was carried under an incarnation that is to be confirmed, and nothing of one
            // that is given up is asked again.
            Asked::Proof(under)
            | Asked::Leave {
                incarnation: under, ..
            } => Some((under, 1)),
        };
        if let Some((under, low_water)) = under {
            headers.push((IF_MATCH_HEADER.to_string(), entity_tag(under)));
            headers.push((MARK_HEADER.to_string(), low_water.to_string()));
        }
        if let Asked::Announced { fresh } = asked {
            let joining = if fresh {
                JOINING_FRESH_PROOF
            } else {
                JOINING_PROOF
            };
            headers.push((JOINING_HEADER.to_string(), joining.to_string()));
        }
        if let Some(authorization) = &self.settings.authorization {
            headers.push(("Authorization".to_string(), authorization.clone()));
        }
        let mut body = join_sequence(
            carried
                .iter()
                .map(|transmission| transmission.message.as_slice()),
        );
        if let Asked::Proof(_) = asked {
            body = self.proof();
        }
        // docs/adr/0152, D3 and D4: every request but one about the membership alone, which carries
        // nothing, names each subscription with the cursor the client holds of it, after what it
        // carries.
        let named = if !asked.exchanges() {
            Vec::new()
        } else {
            self.values_moved = false;
            for subscribe in self.values.subscribes() {
                if let Some(message) = self.value_message(Value::Subscribe(subscribe)) {
                    body.extend_from_slice(&message);
                }
            }
            self.values.named()
        };
        let method = match asked {
            Asked::Leave { .. } => RequestMethod::Delete,
            Asked::Nothing
            | Asked::Join
            | Asked::Under(_)
            | Asked::Announced { .. }
            | Asked::Proof(_) => RequestMethod::Post,
        };
        let request = HttpsRequest {
            method,
            url: self.settings.url.clone(),
            headers,
            body,
            timeout: hold.saturating_add(self.settings.exchange_timeout),
        };
        let exchange = Exchange {
            sent: Sent {
                carried: carried.len(),
                mark,
                fresh,
                answered: None,
                asked,
                named,
                nonce: None,
            },
            carried,
        };
        // §mesh-22.9: a client that verifies or signs draws a nonce for each
        // exchange, which a response's signature covers so that it answers this request and no
        // other; a client of the `key` authenticator signs the request over its body's digest.
        // A join carries a nonce whatever the binding, which its offer is kept for (docs/adr/0113,
        // D4).
        if !(self.settings.verify.is_some() || self.settings.signs || asked.joins()) {
            self.carry(lane, exchange, request, effects);
            return;
        }
        match moment {
            Moment::Read(drawn) => self.draw(lane, exchange, request, drawn, effects),
            Moment::Unread => {
                self.lane(lane).phase = Phase::Drawing(exchange, request);
                effects.push(Effect::Ask(lane, Task::Draw));
            }
        }
    }

    /// What the next exchange of `lane` asks, or `None` while it has none to make. A client that
    /// stopped makes none but its leaves.
    fn next_asked(&mut self, lane: Lane) -> Option<Asked> {
        if self.stopped {
            return (lane == Lane::Send)
                .then(|| self.leaving.pop_front())
                .flatten()
                .map(|(incarnation, again)| Asked::Leave { incarnation, again });
        }
        if lane == Lane::Send {
            if let Some(asked) = self.next_of_person() {
                return Some(asked);
            }
        }
        let under = match &self.membership {
            None => Asked::Nothing,
            Some(membership) => match (lane, membership.incarnation) {
                (_, Some(incarnation)) => Asked::Under(incarnation),
                (Lane::Poll, None) => return self.joins_for_nobody().then_some(Asked::Join),
                (Lane::Send, None) => return None,
            },
        };
        let goes = match lane {
            Lane::Poll => true,
            Lane::Send => self.may_carry() || self.values_moved,
        };
        goes.then_some(under)
    }

    /// `value` as a request carries it: an envelope from the machine the client speaks as, in a
    /// link frame for the group (SCE_MESH.md section 22.2). `None` for one past the bounds of an
    /// envelope, which no cursor of a deployment the build took is (docs/adr/0152, D4 and D9).
    fn value_message(&self, value: Value) -> Option<Vec<u8>> {
        let envelope = value
            .envelope(&self.settings.own, self.settings.own_instance.as_deref())
            .ok()?;
        frame::frame(&envelope, None).ok()
    }

    /// The envelopes the next exchange carries, oldest first: as many as its bound holds, and at
    /// least one; one that goes alone, alone; and none past the bound of what its server left out
    /// ([`Self::within_the_bound`]).
    fn take_outbox(&mut self) -> Vec<Transmission> {
        let mut carried = Vec::new();
        let mut size = 0usize;
        let lowest = self.lowest_left_out();
        while let Some((length, alone)) = self
            .outbox
            .front()
            .filter(|next| self.within_the_bound(next, carried.len(), lowest))
            .map(|transmission| (transmission.message.len(), transmission.alone))
        {
            // What a body too large carried goes again one envelope to an exchange (docs/adr/0181,
            // D13).
            if alone && !carried.is_empty() {
                break;
            }
            let grown = size.saturating_add(length);
            if !carried.is_empty() && grown > self.settings.max_body_bytes {
                break;
            }
            size = grown;
            if let Some(transmission) = self.outbox.pop_front() {
                carried.push(transmission);
            }
            if alone {
                break;
            }
        }
        carried
    }

    /// The nonce and the moment: for the request the lane made, or for the one it makes now that
    /// what is past its deadline is withdrawn and what its server left out is due.
    fn take_drawn(&mut self, lane: Lane, drawn: Option<Drawn>, effects: &mut Vec<Effect>) {
        match self.leave(lane) {
            Phase::Drawing(exchange, request) => {
                self.draw(lane, exchange, request, drawn, effects);
            }
            Phase::Reading => {
                if let Some(drawn) = &drawn {
                    self.withdraw_expired(drawn.moment, effects);
                    self.bring_back(drawn.moment);
                }
                self.make(lane, Moment::Read(drawn), effects);
            }
            other => self.lane(lane).phase = other,
        }
    }

    /// Go on with `request` and what was `drawn` for it. A request it could not be drawn for ends
    /// as a failure at the transport.
    fn draw(
        &mut self,
        lane: Lane,
        exchange: Exchange,
        mut request: HttpsRequest,
        drawn: Option<Drawn>,
        effects: &mut Vec<Effect>,
    ) {
        let Some(Drawn { nonce, moment }) = drawn else {
            let failure = HttpsFailure::Other("the random source could not be read".to_string());
            self.settle(lane, exchange, Err(failure), effects);
            return;
        };
        // docs/adr/0117, point 8 of the amendment of 2026-12-27: what waits is carried before a proof
        // is sent, but only for so long.
        if lane == Lane::Send && matches!(exchange.sent.asked, Asked::Under(_)) {
            match self.before_the_proof(moment) {
                Some(Some(left)) => request.timeout = request.timeout.min(left),
                Some(None) => {
                    for transmission in exchange.carried.into_iter().rev() {
                        self.outbox.push_front(transmission);
                    }
                    self.begin(lane, effects);
                    return;
                }
                None => {}
            }
        }
        // docs/adr/0113, D4: a join repeated carries the nonce of the first, so that an answer lost
        // and asked for again is the same offer.
        let nonce = match (exchange.sent.asked, self.membership.as_mut()) {
            (Asked::Announced { .. }, _) => self.nonce_announced(nonce),
            // docs/adr/0117, D5: the nonce of a join is the store's, drawn by whichever page wrote
            // it first; the store is asked to keep this one, and the join waits for its answer.
            (Asked::Join, Some(membership)) if membership.kept => {
                effects.push(Effect::Ask(lane, Task::Keep(Keep::Nonce(nonce))));
                self.lane(lane).phase = Phase::Keeping(Keeping::Join(Box::new(Joining {
                    exchange,
                    request,
                    moment,
                })));
                return;
            }
            (Asked::Join, Some(membership)) => membership.nonce.get_or_insert(nonce).clone(),
            _ => nonce,
        };
        self.prepare(lane, exchange, request, nonce, moment, effects);
    }

    /// Make the lane's request with `nonce`, as made at `moment`: carry it, or ask for the
    /// fields that sign it first.
    fn prepare(
        &mut self,
        lane: Lane,
        mut exchange: Exchange,
        mut request: HttpsRequest,
        nonce: String,
        moment: Duration,
        effects: &mut Vec<Effect>,
    ) {
        if exchange.sent.asked.joins() {
            exchange.sent.nonce = Some(nonce.clone());
        }
        request
            .headers
            .push((NONCE_HEADER.to_string(), nonce.clone()));
        if self.settings.verify.is_some() {
            exchange.sent.answered = Some(Answered {
                method: request.method,
                target_uri: self.settings.target_uri.clone(),
                ack: exchange.sent.mark.ack.to_string(),
                nonce,
                // docs/adr/0152, D3: a signed request carries its body's digest, which the
                // response covers, so it is taken as the answer to this body alone.
                content_digest: self.settings.signs.then(|| content_digest(&request.body)),
                if_match: field_value(&request.headers, IF_MATCH_HEADER),
            });
        }
        if !self.settings.signs {
            self.carry(lane, exchange, request, effects);
            return;
        }
        request.headers.push((
            CONTENT_DIGEST_HEADER.to_string(),
            content_digest(&request.body),
        ));
        effects.push(Effect::Ask(
            lane,
            Task::Sign {
                method: request.method,
                target_uri: self.settings.target_uri.clone(),
                headers: request.headers.clone(),
                created: i64::try_from(moment.as_secs()).unwrap_or(i64::MAX),
            },
        ));
        self.lane(lane).phase = Phase::Signing(exchange, request);
    }

    /// The fields that sign the lane's request. A request they could not be made for ends as a
    /// failure at the transport.
    fn take_signed(&mut self, lane: Lane, fields: Option<Fields>, effects: &mut Vec<Effect>) {
        let (exchange, mut request) = match self.leave(lane) {
            Phase::Signing(exchange, request) => (exchange, request),
            other => {
                self.lane(lane).phase = other;
                return;
            }
        };
        let Some(fields) = fields else {
            let failure =
                HttpsFailure::Other("the request lacks a field its signature covers".to_string());
            self.settle(lane, exchange, Err(failure), effects);
            return;
        };
        request.headers.extend(fields);
        self.carry(lane, exchange, request, effects);
    }

    fn take_answer(
        &mut self,
        lane: Lane,
        outcome: Result<HttpsResponse, HttpsFailure>,
        effects: &mut Vec<Effect>,
    ) {
        match self.leave(lane) {
            Phase::InFlight(exchange) => self.settle(lane, exchange, outcome, effects),
            other => self.lane(lane).phase = other,
        }
    }

    /// The exchange of `lane` ended as `outcome`: take it, and go on as it asks.
    fn settle(
        &mut self,
        lane: Lane,
        exchange: Exchange,
        outcome: Result<HttpsResponse, HttpsFailure>,
        effects: &mut Vec<Effect>,
    ) {
        let asked = exchange.sent.asked;
        let then = self.take_outcome(lane, exchange, outcome, effects);
        match self.hurried(lane, asked, then) {
            Then::Continue => self.begin(lane, effects),
            Then::Wait(wait) => self.wait(lane, wait, effects),
            Then::Keep(keeping) => self.lane(lane).phase = Phase::Keeping(keeping),
            Then::Stop => self.end(lane, effects),
        }
    }

    /// Take what an exchange returned: the envelopes its request carried and what it was sent
    /// with are `exchange`'s. Returns what the lane does next; a response the server shed puts
    /// what was carried back at the front of the outbox, to go again after the wait.
    fn take_outcome(
        &mut self,
        lane: Lane,
        exchange: Exchange,
        outcome: Result<HttpsResponse, HttpsFailure>,
        effects: &mut Vec<Effect>,
    ) -> Then {
        let Exchange { carried, sent } = exchange;
        // docs/adr/0109, D16: every exchange, by the status its server answered, or none.
        effects.push(Effect::Count(match &outcome {
            Ok(response) => ExchangeOutcome::of_status(response.status),
            Err(_) => ExchangeOutcome::NoResponse,
        }));
        if let Asked::Leave { incarnation, again } = sent.asked {
            return self.take_left((incarnation, again), &sent, outcome.as_ref().ok());
        }
        // docs/adr/0113, D4: what an exchange under an incarnation the instance has left carried
        // was reported by the fence that ended it, and is the core's no more.
        let carried = if self.left(sent.asked) {
            Vec::new()
        } else {
            carried
        };
        if self.stopped {
            // The client stopped while the exchange was in flight: it has told the host its server
            // is lost, and takes nothing more in. What the mailbox sent stays there,
            // unacknowledged.
            self.hand_back(carried, effects);
            // A leave that waits goes out all the same.
            return if lane == Lane::Send && !self.leaving.is_empty() {
                Then::Continue
            } else {
                Then::Stop
            };
        }
        // docs/adr/0117, points 8 and 9 of the amendment of 2026-12-27: an exchange that is about
        // whoever was here before, or about a trip that is over, tells whoever is here nothing.
        if self.superseded(&sent) {
            return Then::Continue;
        }
        let response = match outcome {
            Ok(response) => response,
            // §mesh-22.4: a failure at the transport hands the envelopes back as not sent and ends
            // readiness until the next `200`.
            Err(failure) => {
                self.hand_back(carried, effects);
                // A failure at the transport ends readiness and loses nothing (section 22.4): the
                // server keeps the mailbox, a reply to a request this client waits on among it,
                // and a later exchange carries it, so the link is interrupted, not lost.
                if self.ready {
                    self.ready = false;
                    effects.push(Effect::Tell(LinkEvent::Interrupted(
                        self.settings.server.clone(),
                        failure.to_string(),
                    )));
                }
                return Then::Wait(self.back_off(lane));
            }
        };
        // docs/adr/0181, D13: what the server answered, by the class of its status. A status
        // other than a `200` leaves the client as ready as it was, since the server is there
        // (§mesh-22.4).
        if let Asked::Proof(incarnation) = sent.asked {
            return self.take_proof_answer(lane, incarnation, &sent, &response, effects);
        }
        match class_of(response.status) {
            StatusClass::Taken if matches!(sent.asked, Asked::Announced { .. }) => {
                self.take_announced(lane, &sent, &response, effects)
            }
            // docs/adr/0113, D4: the answer to a join.
            StatusClass::Taken if sent.asked == Asked::Join => {
                self.take_offer(lane, &sent, &response, effects)
            }
            StatusClass::Taken => self.take_ok(lane, carried, &sent, &response, effects),
            // docs/adr/0117, D4: a refusal of the request for its freshness, which gives the
            // present value of the step.
            StatusClass::Credential
                if self.settings.signs && response.header(FRESH_HEADER).is_some() =>
            {
                self.take_refusal(lane, carried, &sent, &response, effects)
            }
            StatusClass::Credential
                if sent.asked == Asked::Join && self.is_told_a_proof_is_required(&response) =>
            {
                self.take_proof_required(lane, effects)
            }
            StatusClass::Credential => {
                self.take_credential_refusal(lane, carried, response.status, effects)
            }
            StatusClass::Shed => self.take_shed(lane, carried, &response),
            // docs/adr/0113, D4: the fence of an exchange made under an incarnation.
            StatusClass::Fence if matches!(sent.asked, Asked::Under(_)) => {
                self.take_fence(lane, carried, &sent, &response, effects)
            }
            // The server did not take the request, and may when it is asked again: what the
            // request carried is handed back, to go again under the retry policy.
            StatusClass::Retry => {
                self.hand_back(carried, effects);
                Then::Wait(self.back_off(lane))
            }
            // What several envelopes made was larger than the server takes: each goes again, at
            // once and first, in an exchange of its own.
            StatusClass::Smaller if carried.len() > 1 => {
                for mut transmission in carried.into_iter().rev() {
                    transmission.alone = true;
                    self.outbox.push_front(transmission);
                }
                Then::Continue
            }
            // The server's final answer: a body of one envelope still too large, a `412` of an
            // exchange that named no incarnation, and every status of no other class.
            StatusClass::Smaller | StatusClass::Fence | StatusClass::Final => {
                self.refuse(carried, response.status, effects);
                Then::Wait(self.back_off(lane))
            }
        }
    }

    /// A `200` that is no answer to a join: taken in, when it verifies (SCE_MESH.md section 22.3).
    fn take_ok(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        // §mesh-22.9: a `200` that did not verify proves nothing of the server.
        if let Some(why) = self.unverified(sent, response, verify_response) {
            return self.distrust(lane, carried, why, effects);
        }
        // docs/adr/0248, D5: what the server did not take in is no more of this exchange. An answer
        // that says it in words the client does not know says of nothing that it was taken in.
        let carried = match response.header(UNTAKEN_HEADER) {
            None => carried,
            Some(text) => match Untaken::read(text, sent.carried) {
                Some(untaken) => self.leave_out(carried, &untaken),
                None => {
                    self.hand_back(carried, effects);
                    return Then::Wait(self.back_off(lane));
                }
            },
        };
        self.lane(lane).failures = 0;
        self.unauthenticated = false;
        // docs/adr/0113, D5: a `200` the client took covers what its exchange carried and the
        // server took in, which it keeps the answer to, so the low-water mark may pass it.
        if let Some(membership) = self.membership.as_mut() {
            membership.uncovered.retain(|envelope| {
                !carried
                    .iter()
                    .any(|transmission| transmission.message == *envelope)
            });
        }
        // docs/adr/0117, D4: the present value of the freshness step, which the next request
        // signs.
        if self.settings.signs {
            self.take_fresh(response);
        }
        self.take_standing(lane, sent, effects);
        if !self.ready {
            self.ready = true;
            effects.push(Effect::Tell(LinkEvent::Ready(self.settings.server.clone())));
        }
        // docs/adr/0109, D10: under `receipt: durable` the server answers `200` only once a
        // durable checkpoint holds what the request carried, which is the binding's
        // acknowledgement of it: the host's core holds it no more.
        if self.settings.durable {
            let carried = told_back(messages(carried));
            if !carried.is_empty() {
                effects.push(Effect::Tell(LinkEvent::Carried(
                    self.settings.server.clone(),
                    carried,
                )));
            }
        }
        self.take_mailbox(&sent.mark, response, effects);
        self.take_values(&sent.named, response, effects);
        Then::Continue
    }

    /// Take what a `200` owed the subscriptions its request named, `named`, by the rules of
    /// D7 (docs/adr/0152; [`Holding::take`]), after its mailbox: tell the host of each value it
    /// changed, whole, and of each end the client did not ask for.
    fn take_values(
        &mut self,
        named: &[(u64, Cursor)],
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) {
        if self.values.is_empty() {
            return;
        }
        let values: Vec<Value> = split_sequence(&response.body)
            .iter()
            .filter_map(|message| value_of(message))
            .filter_map(Result::ok)
            .collect();
        if values.is_empty() {
            return;
        }
        let before = self.values.clone();
        for taken in self.values.take(named, values) {
            let event = match taken {
                Taken::Changed { value, rows, .. } => self.notified(value, &rows),
                Taken::Ended { value, reason, .. } => LinkEvent::Unsubscribed(
                    self.settings.server.clone(),
                    value,
                    reason.declared_name().to_string(),
                ),
            };
            effects.push(Effect::Tell(event));
        }
        if self.values != before {
            self.tell_held(effects);
        }
    }

    /// What the host is told of the value `value` whose rows are now `rows` (docs/adr/0152,
    /// D6): its one row read under the record the binding presents it as, the data of
    /// `field.notify.<value>`; or, when it cannot be read so, why, as an end.
    fn notified(&self, value: String, rows: &[(Vec<u8>, Vec<u8>)]) -> LinkEvent {
        let server = self.settings.server.clone();
        let record = self
            .subscribable(&value)
            .map(|subscribable| subscribable.record.as_str());
        let bytes = rows
            .iter()
            .find(|(key, _)| key.as_slice() == ONE_ROW)
            .map(|(_, bytes)| bytes.as_slice());
        let why = match (record, bytes) {
            (Some(record), Some(bytes)) => match record_cbor::decode(bytes, record) {
                Ok(data) => return LinkEvent::Notified(server, value, data),
                Err(refusal) => alloc::format!("its value does not decode: {refusal}"),
            },
            (None, _) => "the binding lists no such value".to_string(),
            (_, None) => "its value holds no row".to_string(),
        };
        LinkEvent::Unsubscribed(server, value, why)
    }

    /// §mesh-22.4: load shed is neither a failure nor a lost server. What the request carried goes
    /// again, first, after at least the wait `Retry-After` asks for, and no attempt of it is
    /// counted.
    fn take_shed(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        response: &HttpsResponse,
    ) -> Then {
        for transmission in carried.into_iter().rev() {
            self.outbox.push_front(transmission);
        }
        let backed_off = self.back_off(lane);
        let asked = response
            .header("Retry-After")
            .and_then(read_retry_after)
            .map(|asked| match asked {
                RetryAfter::Delay(delay) => Wait::For(delay),
                RetryAfter::Date(moment) => Wait::Until(moment),
            });
        self.lane(lane).asked_to_wait = asked.is_some();
        Then::Wait(asked.unwrap_or(backed_off))
    }

    /// RFC 9110 section 15.5.2 (docs/adr/0181, D13): the server refused the credential the
    /// request was made with, and a request made again with the same one is refused again. What
    /// it carried goes again once, first, after the lane's backoff, under the credential as it
    /// stands then (a token its host renewed, a signature made anew), and that send is counted as
    /// an attempt of each envelope it carries. One refused again, or whose count cannot go on, is
    /// refused for good: a credential that stays wrong ends each send rather than repeating it.
    fn take_credential_refusal(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        status: u16,
        effects: &mut Vec<Effect>,
    ) -> Then {
        let mut again = Vec::new();
        let mut refused = Vec::new();
        for mut transmission in carried {
            if !transmission.credential_refused && transmission.attempts.failed().is_some() {
                transmission.credential_refused = true;
                again.push(transmission);
            } else {
                refused.push(transmission);
            }
        }
        self.refuse(refused, status, effects);
        for transmission in again.into_iter().rev() {
            self.outbox.push_front(transmission);
        }
        Then::Wait(self.back_off(lane))
    }

    /// Hand the core the envelopes of a `200` response, in mailbox order and each once, and move
    /// the acknowledgement past them (§mesh-22.3). `sent` is what the response's request
    /// acknowledged.
    ///
    /// The response's incarnation (`Sce-Mesh-Epoch`) says which numbering its numbers count in:
    ///
    /// * the one the client last saw: what is at or below the client's acknowledgement (which the
    ///   other lane's response may already have handed on) is passed over;
    /// * another, which the request was sent in: an incarnation the client has left since, because
    ///   the other lane's response named a newer one. What is above the request's acknowledgement
    ///   is handed on, the section 10.5 window dropping what reached the core before, and the
    ///   client's acknowledgement stays with the newer incarnation;
    /// * any other: a mailbox that numbers anew (a server that started again with its mailboxes
    ///   empty). The acknowledgement starts over at 0 in it, so all of the response is new. When it
    ///   replaces an incarnation the client knew, what that mailbox held is gone, a reply among it:
    ///   the host is told the server restarted ([`LinkEvent::Restarted`]) before the response's
    ///   envelopes, so the core asks again what it waits on. The first incarnation the client
    ///   learns replaces none.
    ///
    /// A response that names no incarnation says nothing of what its numbers count in, and a body
    /// without a first number, or whose numbers would pass the last one there is, cannot be
    /// acknowledged: what a server that breaks the binding sends is not taken.
    fn take_mailbox(&mut self, sent: &Mark, response: &HttpsResponse, effects: &mut Vec<Effect>) {
        // §mesh-22.2: a client takes nothing of a `200` without `Sce-Mesh-Epoch`, reads the body
        // as a CBOR sequence, and numbers it from `Sce-Mesh-First`.
        let Some(epoch) = response
            .header(EPOCH_HEADER)
            .and_then(|epoch| epoch_number(epoch.trim()))
        else {
            return;
        };
        let numbering = self.mailbox.enter(sent, epoch);
        if numbering == (Numbering::Anew { replaced: true }) {
            effects.push(Effect::Tell(LinkEvent::Restarted(
                self.settings.server.clone(),
            )));
        }
        // docs/adr/0152, D4: the value envelopes after the mailbox's are numbered by nothing.
        let envelopes: Vec<Vec<u8>> = split_sequence(&response.body)
            .into_iter()
            .filter(|message| value_of(message).is_none())
            .collect();
        let Some(first) = response
            .header(FIRST_HEADER)
            .and_then(|value| value.trim().parse::<u64>().ok())
        else {
            return;
        };
        let count = envelopes.len() as u64;
        let Some(passed) = self.mailbox.take(sent, numbering, first, count) else {
            return;
        };
        // §mesh-22.2: each item is a link frame, whose envelope is handed on with the member it
        // names, if any; bytes that are no frame are handed on as they are, for the core to report
        // as an envelope that does not decode.
        for (index, message) in (0..count).zip(envelopes) {
            if index >= passed {
                effects.push(Effect::Tell(frame::arrived(
                    &self.settings.server,
                    LinkVersion::Framed,
                    message,
                )));
            }
        }
    }

    /// Why `response` is not one the client may take, by the check `verify` of its kind: `None`
    /// when the binding does not verify or the response verifies (SCE_MESH.md section 22.9).
    fn unverified(
        &self,
        sent: &Sent,
        response: &HttpsResponse,
        verify: Verifier,
    ) -> Option<String> {
        let trusted = self.settings.verify.as_ref()?;
        let Some(answered) = &sent.answered else {
            return Some("the request was sent without a nonce".to_string());
        };
        let field = |name: &str| field_value(&response.headers, name);
        verify(trusted, response.status, &field, &response.body, answered)
            .err()
            .map(|refusal| refusal.to_string())
    }

    /// §mesh-22.9: an answer that did not verify proves nothing of the server. The client takes
    /// nothing of it and acknowledges nothing, so what the mailbox holds stays there for a
    /// response that verifies; what the request carried is handed back as not sent, since nothing
    /// says the server took it; readiness stands as it was; and the host is told once per edge
    /// (section 16.7 row 19). The client tries again on its backoff.
    fn distrust(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        why: String,
        effects: &mut Vec<Effect>,
    ) -> Then {
        self.hand_back(carried, effects);
        if !self.unauthenticated {
            self.unauthenticated = true;
            effects.push(Effect::Tell(LinkEvent::Unauthenticated(
                self.settings.server.clone(),
                why,
            )));
        }
        Then::Wait(self.back_off(lane))
    }

    /// Take the value of the freshness step `response` gives (docs/adr/0117, D4), when it gives
    /// one of the profile: the client signs it from now on unless it holds a later one
    /// (`Held::give`). Whether the response gave one.
    fn take_fresh(&mut self, response: &HttpsResponse) -> bool {
        let Some(value) = response.header(FRESH_HEADER).map(str::trim) else {
            return false;
        };
        let Some(step) = step_of(value) else {
            return false;
        };
        let other = self.fresh_value.as_deref() != Some(value);
        if self.fresh.give(step, other) {
            self.fresh_value = Some(value.to_string());
        }
        true
    }

    /// docs/adr/0117, D4: the server refused the request for the value of the freshness step it
    /// signed, or for signing none, before it took anything of it in, and gave the present value.
    /// A refusal that does not verify is distrusted as a `200` that does not verify is, and one
    /// that gives no value of the profile refuses the credential as any `401` does
    /// ([`Self::take_credential_refusal`]). Otherwise the value is taken, what the request
    /// carried goes again first, and the lane begins again at once when the client now holds a
    /// value other than the one refused (`Held::again_at_once`), and after its backoff when it
    /// does not.
    fn take_refusal(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        if let Some(why) = self.unverified(sent, response, verify_refusal) {
            return self.distrust(lane, carried, why, effects);
        }
        if !self.take_fresh(response) {
            return self.take_credential_refusal(lane, carried, response.status, effects);
        }
        for transmission in carried.into_iter().rev() {
            self.outbox.push_front(transmission);
        }
        if self.fresh.again_at_once(sent.fresh) {
            Then::Continue
        } else {
            Then::Wait(self.back_off(lane))
        }
    }

    /// An instance's exchange under its incarnation carries `carried` (docs/adr/0113, D5), each
    /// uncovered from now until a `200` the client takes answers it. Answers the low-water mark
    /// the exchange carries: the lowest number of what is uncovered or waits in the outbox, and
    /// one past the highest number carried when nothing is (`Mark(i)` of
    /// docs/formal/OpenInstances.tla). What the exchange carries is among the uncovered, so it
    /// carries no number below its own mark; so is what the server left out, however long it waits;
    /// and since a `200` covers only what the server took in, whose answer it keeps, the mark passes
    /// nothing whose answer is lost.
    fn carrying(&mut self, carried: &[Transmission]) -> u64 {
        let Some(membership) = self.membership.as_mut() else {
            return 1;
        };
        for Transmission { message, .. } in carried {
            if let Some(number) = number_of(message) {
                membership.next = membership.next.max(number.saturating_add(1));
            }
            if !membership.uncovered.contains(message) {
                membership.uncovered.push(message.clone());
            }
        }
        membership
            .uncovered
            .iter()
            .map(Vec::as_slice)
            .chain(
                self.outbox
                    .iter()
                    .map(|transmission| transmission.message.as_slice()),
            )
            .filter_map(number_of)
            .min()
            .unwrap_or(membership.next)
    }

    /// Whether `asked` names an incarnation the instance holds no more: a fence ended it.
    fn left(&self, asked: Asked) -> bool {
        match (asked, &self.membership) {
            (Asked::Under(under), Some(membership)) => membership.incarnation != Some(under),
            _ => false,
        }
    }

    /// docs/adr/0113, D4: the server answered the join the poll lane waited on `200`. One that
    /// does not verify is distrusted as any `200` is; the incarnation one offers (`ETag`) is
    /// taken while the instance holds none, and the lane goes on at once with the exchange that
    /// confirms it, the send lane with what waits to be carried. A `200` that offers none takes
    /// nothing, and the join is made again on the lane's backoff, with its nonce.
    fn take_offer(
        &mut self,
        lane: Lane,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        if let Some(why) = self.unverified(sent, response, verify_response) {
            return self.distrust(lane, Vec::new(), why, effects);
        }
        let Some(offered) = response.header(ETAG_HEADER).and_then(incarnation_of) else {
            return Then::Wait(self.back_off(lane));
        };
        self.lane(lane).failures = 0;
        self.unauthenticated = false;
        if let Some(membership) = self.membership.as_mut() {
            match (membership.incarnation, membership.kept) {
                // docs/adr/0117, D5: the store writes the offer only where it holds no incarnation
                // and waits on the join that carried this nonce, and the lane goes on under what
                // it holds then.
                (None, true) => {
                    let nonce = sent.nonce.clone().unwrap_or_default();
                    effects.push(Effect::Ask(
                        lane,
                        Task::Keep(Keep::Offer {
                            incarnation: offered,
                            nonce,
                        }),
                    ));
                    return Then::Keep(Keeping::Resume);
                }
                (None, false) => {
                    membership.incarnation = Some(offered);
                    membership.nonce = None;
                }
                (Some(_), _) => {}
            }
        }
        self.wake_send(effects);
        Then::Continue
    }

    /// The send lane, at rest, goes on at once when the outbox holds something.
    fn wake_send(&mut self, effects: &mut Vec<Effect>) {
        if !self.outbox.is_empty() && self.rests(Lane::Send) {
            self.wait(Lane::Send, Wait::For(Duration::ZERO), effects);
        }
    }

    /// docs/adr/0117, D5: the store answered the change of the membership the lane asked, and
    /// the core holds what it holds now, which may be what another page wrote. A join goes on with
    /// the store's nonce, or is not made where the store holds an incarnation, under which the
    /// lane goes on; after an offer or a fence the lane goes on under what the store holds, the
    /// send lane with what waits to be carried. A client that stopped ends the lane.
    fn take_kept(&mut self, lane: Lane, kept: Kept, effects: &mut Vec<Effect>) {
        let keeping = match self.leave(lane) {
            Phase::Keeping(keeping) => keeping,
            other => {
                self.lane(lane).phase = other;
                return;
            }
        };
        if self.stopped {
            self.begin(lane, effects);
            return;
        }
        self.hold_kept(kept.clone(), effects);
        match (keeping, kept) {
            (
                Keeping::Join(joining),
                Kept {
                    incarnation: None,
                    nonce: Some(nonce),
                    ..
                },
            ) => {
                let Joining {
                    exchange,
                    request,
                    moment,
                } = *joining;
                self.prepare(lane, exchange, request, nonce, moment, effects);
            }
            (
                Keeping::Join(joining),
                Kept {
                    incarnation: None,
                    nonce: None,
                    ..
                },
            ) => {
                let Joining { exchange, .. } = *joining;
                let failure =
                    HttpsFailure::Other("the store kept no nonce for the join".to_string());
                self.settle(lane, exchange, Err(failure), effects);
            }
            (Keeping::Join(..), Kept { .. }) => self.begin(lane, effects),
            (Keeping::Confirmed(incarnation), _) => {
                self.take_confirmed(lane, incarnation, effects);
                self.begin(lane, effects);
            }
            (Keeping::Resume, _) => {
                if lane == Lane::Poll {
                    self.wake_send(effects);
                }
                self.begin(lane, effects);
            }
        }
    }

    /// docs/adr/0113, D4, and docs/formal/OpenInstances.tla, `CFenced`: the server answered an
    /// exchange made under an incarnation `412`. A fence that does not verify is distrusted as a
    /// `200` that does not verify is (SCE_MESH.md section 22.9: it may be an intermediary's). One
    /// of the incarnation the instance holds ends it: what the instance holds that its server had
    /// not acknowledged, what exchanges carried under it and what waits in the outbox, is told the
    /// host as of unknown outcome ([`LinkEvent::Fenced`]), none of it is carried again, and the
    /// lane goes on at once, the poll lane with a join under a nonce of its own. One of an
    /// incarnation the instance left was told with the fence that ended it, and changes nothing.
    /// docs/adr/0117, D5: where the shell's store keeps the membership, the store lets go of the
    /// incarnation, if it still holds it, before the lane goes on under what it holds.
    fn take_fence(
        &mut self,
        lane: Lane,
        carried: Vec<Transmission>,
        sent: &Sent,
        response: &HttpsResponse,
        effects: &mut Vec<Effect>,
    ) -> Then {
        if let Some(why) = self.unverified(sent, response, verify_response) {
            return self.distrust(lane, carried, why, effects);
        }
        let holds = self
            .membership
            .as_ref()
            .and_then(|membership| membership.incarnation);
        if holds.map(Asked::Under) != Some(sent.asked) {
            return Then::Continue;
        }
        let Some(membership) = self.membership.as_mut() else {
            return Then::Continue;
        };
        let kept = membership.kept;
        let person = membership.person;
        if person {
            membership.joins = false;
        }
        let unknown = self.let_go(carried);
        self.lane(lane).failures = 0;
        effects.push(Effect::Tell(LinkEvent::Fenced(
            self.settings.server.clone(),
            told_back(unknown),
        )));
        // docs/adr/0117, point 8 of the amendment of 2026-12-27: the person's time is over, and the
        // instance goes on for nobody in their place only where its host starts it again.
        if person {
            let by = EndedBy::Server;
            self.tell_of_person(PersonEvent::Ended { by }, effects);
            self.part(effects);
        }
        match (kept, holds) {
            (true, Some(fenced)) => {
                effects.push(Effect::Ask(lane, Task::Keep(Keep::Fenced(fenced))));
                Then::Keep(Keeping::Resume)
            }
            _ => Then::Continue,
        }
    }

    /// The envelopes were not sent: hand them back, oldest first, each with the attempts it was
    /// transmitted with.
    fn hand_back(&self, transmissions: Vec<Transmission>, effects: &mut Vec<Effect>) {
        for Transmission {
            message, attempts, ..
        } in transmissions
        {
            if let Some(envelope) = told_of(message) {
                effects.push(Effect::Tell(LinkEvent::Unsent(
                    self.settings.server.clone(),
                    envelope,
                    attempts,
                )));
            }
        }
    }

    /// The server answered what `transmissions` carried with `status`, its final answer
    /// (docs/adr/0181, D13): tell each refused, oldest first, with the attempts it was transmitted
    /// with, from which the host's core counts the refusal and gives the envelope up (SCE_MESH.md
    /// section 16.7 row 3, or row 2 without a retry policy).
    fn refuse(&self, transmissions: Vec<Transmission>, status: u16, effects: &mut Vec<Effect>) {
        for Transmission {
            message, attempts, ..
        } in transmissions
        {
            if let Some(envelope) = told_of(message) {
                effects.push(Effect::Tell(LinkEvent::Refused(
                    self.settings.server.clone(),
                    envelope,
                    attempts,
                    status,
                )));
            }
        }
    }

    /// The wait the lane's exchanges since its last `200` ask for, this one the last of them.
    fn back_off(&mut self, lane: Lane) -> Wait {
        let backoff = self.settings.backoff;
        let failures = &mut self.lane(lane).failures;
        let delay = backoff.base_delay(*failures);
        *failures = failures.saturating_add(1);
        if backoff.jitter {
            Wait::Spread(delay)
        } else {
            Wait::For(delay)
        }
    }

    fn lane(&mut self, lane: Lane) -> &mut LaneState {
        match lane {
            Lane::Poll => &mut self.poll,
            Lane::Send => &mut self.send,
        }
    }

    /// Take the lane out of its phase, which the caller gives it again or replaces.
    fn leave(&mut self, lane: Lane) -> Phase {
        mem::replace(&mut self.lane(lane).phase, Phase::Idle)
    }

    fn carry(
        &mut self,
        lane: Lane,
        exchange: Exchange,
        request: HttpsRequest,
        effects: &mut Vec<Effect>,
    ) {
        self.lane(lane).phase = Phase::InFlight(exchange);
        effects.push(Effect::Ask(lane, Task::Carry(request)));
    }

    fn wait(&mut self, lane: Lane, wait: Wait, effects: &mut Vec<Effect>) {
        self.lane(lane).phase = Phase::Waiting;
        effects.push(Effect::Ask(lane, Task::Wake(wait)));
    }

    fn end(&mut self, lane: Lane, effects: &mut Vec<Effect>) {
        self.lane(lane).phase = Phase::Stopped;
        effects.push(Effect::Ask(lane, Task::Stop));
    }
}

#[cfg(test)]
mod tests {
    use super::super::signature::{ResponseSigner, SIGNATURE_HEADER};
    use super::*;
    use sce_rust_crypto::ed25519::KeyPair;

    /// The person behind an instance (docs/adr/0117, the amendment of 2026-12-27).
    mod person;

    /// The incarnation the server's mailbox numbers in, and one it numbered in before it started
    /// again.
    const EPOCH: &str = "0123456789abcdef0123456789abcdef";
    const EARLIER: &str = "fedcba9876543210fedcba9876543210";

    /// What a step that does nothing answers.
    const NOTHING: [Effect; 0] = [];

    const URL: &str = "https://cal.example/api/sce-mesh/1/phone";

    fn settings() -> CoreSettings {
        CoreSettings {
            server: "cloud".to_string(),
            url: URL.to_string(),
            target_uri: URL.to_string(),
            authorization: Some("Bearer t".to_string()),
            signs: false,
            verify: None,
            hold: Duration::from_millis(500),
            exchange_timeout: Duration::from_secs(30),
            max_body_bytes: 1024,
            backoff: Backoff {
                initial: Duration::from_millis(250),
                max: Duration::from_secs(1),
                factor: 2,
                jitter: false,
            },
            durable: false,
            instance: false,
            own: "phone".to_string(),
            own_instance: None,
            subscribed: Vec::new(),
            values: Holding::new(),
            kept: None,
            person: None,
        }
    }

    /// A client of the `key` authenticator.
    fn signing() -> CoreSettings {
        CoreSettings {
            authorization: None,
            signs: true,
            ..settings()
        }
    }

    /// A core whose shell started it and whose first poll was begun.
    fn begun(settings: CoreSettings) -> ClientCore {
        let mut core = ClientCore::new(settings);
        core.step(Input::Started);
        core.step(Input::Woken(Lane::Poll));
        core
    }

    /// [`begun`], ready: its first poll was answered `200` with nothing, and its second is in
    /// flight.
    fn ready(settings: CoreSettings) -> ClientCore {
        let mut core = begun(settings);
        let effects = core.step(answered(Lane::Poll, ok(None, &[])));
        assert!(effects.contains(&told(LinkEvent::Ready("cloud".to_string()))));
        core
    }

    /// A `200` of the mailbox incarnation `epoch`, its body's first number `first`.
    fn ok_in(epoch: &str, first: Option<u64>, body: &[u8]) -> HttpsResponse {
        let mut headers = alloc::vec![(EPOCH_HEADER.to_string(), epoch.to_string())];
        if let Some(first) = first {
            headers.push((FIRST_HEADER.to_string(), first.to_string()));
        }
        HttpsResponse {
            status: 200,
            headers,
            body: body.to_vec(),
        }
    }

    fn ok(first: Option<u64>, body: &[u8]) -> HttpsResponse {
        ok_in(EPOCH, first, body)
    }

    fn status(code: u16, headers: &[(&str, &str)]) -> HttpsResponse {
        HttpsResponse {
            status: code,
            headers: headers
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: Vec::new(),
        }
    }

    /// A `200` that carries nothing and names what of its request was not taken in, `untaken`.
    fn ok_but(untaken: &str) -> HttpsResponse {
        let mut response = ok(None, &[]);
        response
            .headers
            .push((UNTAKEN_HEADER.to_string(), untaken.to_string()));
        response
    }

    /// The request of a client that neither verifies nor signs.
    fn request(ack: u64, epoch: Option<&str>, hold_ms: u64, body: &[u8]) -> HttpsRequest {
        let mut headers = alloc::vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), ack.to_string()),
            (HOLD_HEADER.to_string(), hold_ms.to_string()),
        ];
        // One that carries an envelope, and not subscribes alone, may be taken in part.
        if split_sequence(body)
            .iter()
            .any(|message| value_of(message).is_none())
        {
            headers.push((PARTIAL_HEADER.to_string(), PARTIAL.to_string()));
        }
        if let Some(epoch) = epoch {
            headers.push((EPOCH_HEADER.to_string(), epoch.to_string()));
        }
        headers.push(("Authorization".to_string(), "Bearer t".to_string()));
        HttpsRequest {
            method: RequestMethod::Post,
            url: URL.to_string(),
            headers,
            body: body.to_vec(),
            timeout: Duration::from_millis(hold_ms) + Duration::from_secs(30),
        }
    }

    fn answered(lane: Lane, response: HttpsResponse) -> Input {
        Input::Answered(lane, Ok(response))
    }

    fn failed(lane: Lane) -> Input {
        Input::Answered(lane, Err(HttpsFailure::Connect))
    }

    /// The core of the machine transmitted `message`, a new envelope: no attempt made before.
    fn transmitted(message: Vec<u8>) -> Input {
        Input::Transmitted(Transmission::new(message, Attempts::default()))
    }

    /// The moment [`drawn`] reads, in milliseconds since the Unix epoch.
    const MOMENT_MS: u64 = 1_700_000_000_900;

    /// A nonce and a moment drawn for a request of `lane`.
    fn drawn(lane: Lane, nonce: &str) -> Input {
        drawn_at(lane, nonce, MOMENT_MS)
    }

    /// [`drawn`], at `moment_ms`.
    fn drawn_at(lane: Lane, nonce: &str, moment_ms: u64) -> Input {
        Input::Drawn(
            lane,
            Some(Drawn {
                nonce: nonce.to_string(),
                moment: Duration::from_millis(moment_ms),
            }),
        )
    }

    fn expired(envelope: &[u8]) -> Effect {
        told(LinkEvent::Expired("cloud".to_string(), envelope.to_vec()))
    }

    fn told(event: LinkEvent) -> Effect {
        Effect::Tell(event)
    }

    fn refused(envelope: &[u8], attempts: Attempts, status: u16) -> Effect {
        told(LinkEvent::Refused(
            "cloud".to_string(),
            envelope.to_vec(),
            attempts,
            status,
        ))
    }

    fn unsent(envelope: &[u8]) -> Effect {
        told(LinkEvent::Unsent(
            "cloud".to_string(),
            envelope.to_vec(),
            Attempts::default(),
        ))
    }

    fn arrived(envelope: &[u8]) -> Effect {
        told(LinkEvent::Received("cloud".to_string(), envelope.to_vec()))
    }

    fn interrupted(words: &str) -> Effect {
        told(LinkEvent::Interrupted(
            "cloud".to_string(),
            words.to_string(),
        ))
    }

    fn lost() -> Effect {
        told(LinkEvent::Lost(
            "cloud".to_string(),
            "the HTTPS client stopped".to_string(),
        ))
    }

    fn counted(outcome: ExchangeOutcome) -> Effect {
        Effect::Count(outcome)
    }

    fn carry(lane: Lane, request: HttpsRequest) -> Effect {
        Effect::Ask(lane, Task::Carry(request))
    }

    fn wait_ms(lane: Lane, ms: u64) -> Effect {
        Effect::Ask(lane, Task::Wake(Wait::For(Duration::from_millis(ms))))
    }

    /// The one request the effects of a step carry.
    fn carried(effects: &[Effect]) -> HttpsRequest {
        let mut requests = effects.iter().filter_map(|effect| match effect {
            Effect::Ask(_, Task::Carry(request)) => Some(request.clone()),
            _ => None,
        });
        let request = requests.next().expect("an exchange to carry");
        assert_eq!(requests.next(), None, "one exchange to carry");
        request
    }

    /// The lane begins with a poll at once, held as the settings say and carrying nothing; its
    /// answer makes the server ready once, hands on what the mailbox held, and the next poll
    /// acknowledges it. Red if `start` asks for no wake, or `begin` holds a send or not a poll.
    #[test]
    fn a_poll_is_held_and_the_next_acknowledges_what_it_brought() {
        let mut core = ClientCore::new(settings());
        assert_eq!(core.step(Input::Started), [wait_ms(Lane::Poll, 0)]);
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [carry(Lane::Poll, request(0, None, 500, &[]))]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, ok(Some(1), &[0x01, 0x02]))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Ready("cloud".to_string())),
                arrived(&[0x01]),
                arrived(&[0x02]),
                carry(Lane::Poll, request(2, Some(EPOCH), 500, &[])),
            ]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                carry(Lane::Poll, request(2, Some(EPOCH), 500, &[])),
            ],
            "ready once"
        );
    }

    /// What is transmitted before the send lane is woken is carried together, up to the bound of
    /// one exchange, the rest by the next, and an envelope larger than the bound alone; a lane
    /// with nothing to carry waits. Red if `take_outbox` passes its bound or `transmit` wakes a
    /// lane that is not idle.
    #[test]
    fn a_send_carries_what_the_outbox_holds_up_to_its_bound() {
        let mut core = ready(CoreSettings {
            max_body_bytes: 4,
            ..settings()
        });
        assert_eq!(
            core.step(transmitted(alloc::vec![1, 2, 3])),
            [wait_ms(Lane::Send, 0)]
        );
        assert_eq!(core.step(transmitted(alloc::vec![4])), NOTHING);
        assert_eq!(core.step(transmitted(alloc::vec![5])), NOTHING);
        assert_eq!(core.step(transmitted(alloc::vec![6, 7, 8, 9, 10])), NOTHING);
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [sent(&[1, 2, 3, 4])],
            "as many as the bound holds"
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok), sent(&[5])]
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok), sent(&[6, 7, 8, 9, 10])],
            "larger than the bound, alone"
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok)],
            "nothing to carry"
        );
        assert_eq!(
            core.step(transmitted(alloc::vec![11])),
            [wait_ms(Lane::Send, 0)]
        );
    }

    /// Load shed puts what the exchange carried back before what was transmitted meanwhile, tells
    /// the host nothing, and waits what `Retry-After` asks, seconds or a date, or the backoff when
    /// it asks nothing. Red if `take_outcome` hands a shed envelope back, or puts it at the end of
    /// the outbox.
    #[test]
    fn a_shed_exchange_goes_again_in_order_after_the_wait_it_is_asked() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(transmitted(alloc::vec![2]));
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2])]);
        assert_eq!(core.step(transmitted(alloc::vec![3])), NOTHING);
        assert_eq!(
            core.step(answered(Lane::Send, status(503, &[("Retry-After", "2")]))),
            [
                counted(ExchangeOutcome::ServiceUnavailable),
                wait_ms(Lane::Send, 2000),
            ]
        );
        assert_eq!(
            core.step(transmitted(alloc::vec![4])),
            NOTHING,
            "the lane waits out what it was asked"
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2, 3, 4])]);
        let dated = status(429, &[("Retry-After", "Sun, 06 Nov 1994 08:49:37 GMT")]);
        assert_eq!(
            core.step(answered(Lane::Send, dated)),
            [
                counted(ExchangeOutcome::TooManyRequests),
                Effect::Ask(
                    Lane::Send,
                    Task::Wake(Wait::Until(Duration::from_secs(784_111_777)))
                ),
            ]
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2, 3, 4])]);
        assert_eq!(
            core.step(answered(Lane::Send, status(503, &[]))),
            [
                counted(ExchangeOutcome::ServiceUnavailable),
                wait_ms(Lane::Send, 1000),
            ],
            "the third in a row, on the backoff"
        );
    }

    /// A request of `phone` numbered `number` that waits for its answer until `deadline`, in
    /// milliseconds since the Unix epoch.
    fn asking_until(number: u8, deadline: u64) -> Vec<u8> {
        use crate::generated::pattern_kind::PatternKind;
        use crate::generated::payload_codec::PayloadCodec;
        use crate::router::within;
        Envelope {
            id: (&[number; 16]).into(),
            source: within("phone").unwrap(),
            event_type: within("ask").unwrap(),
            pattern: PatternKind::RpcRequest,
            datacontenttype: PayloadCodec::None,
            invoke_id: Some((&[number; 16]).into()),
            deadline_unix_ms: Some(deadline),
            sequence_no: Some(u64::from(number)),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// SCE_MESH.md section 22.4: a request its server keeps shedding is carried until its deadline
    /// and by no exchange after, and its host is told of it once. The moment is read again before
    /// each exchange while a request with a deadline waits, and not read where none does. Red if
    /// `begin` carries a request past its deadline, or withdraws one before it.
    #[test]
    fn a_request_past_its_deadline_is_withdrawn_and_carried_no_more() {
        let mut core = ready(settings());
        let asked = asking_until(1, MOMENT_MS + 1);
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        let reads = || Effect::Ask(Lane::Send, Task::Draw);
        core.step(transmitted(asked.clone()));
        core.step(transmitted(alloc::vec![2]));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [reads()]);
        assert_eq!(
            core.step(drawn(Lane::Send, "n1")),
            [sent(&[asked.as_slice(), &[2]].concat())],
            "a millisecond is left"
        );
        assert_eq!(
            core.step(answered(Lane::Send, status(503, &[("Retry-After", "2")]))),
            [
                counted(ExchangeOutcome::ServiceUnavailable),
                wait_ms(Lane::Send, 2000),
            ]
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [reads()]);
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n2", MOMENT_MS + 1)),
            [expired(&asked), sent(&[2])],
            "what waited beside it goes on"
        );
        assert_eq!(
            core.step(answered(Lane::Send, status(503, &[("Retry-After", "2")]))),
            [
                counted(ExchangeOutcome::ServiceUnavailable),
                wait_ms(Lane::Send, 2000),
            ]
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[2])]);
    }

    /// A lane whose every request is past its deadline makes no exchange and waits for the next
    /// that is transmitted; one stopped as it read the moment ends once it is read, with what
    /// waited handed back at the stop; and a moment that could not be read withdraws nothing. Red
    /// if `take_drawn` carries an empty exchange, or leaves the lane where it was.
    #[test]
    fn a_lane_that_read_the_moment_rests_ends_or_goes_on() {
        let late = asking_until(1, MOMENT_MS);
        let reads = || Effect::Ask(Lane::Send, Task::Draw);
        let mut core = ready(settings());
        core.step(transmitted(late.clone()));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [reads()]);
        assert_eq!(core.step(drawn(Lane::Send, "n1")), [expired(&late)]);
        assert_eq!(
            core.step(transmitted(alloc::vec![2])),
            [wait_ms(Lane::Send, 0)],
            "the lane rests"
        );

        let mut core = ready(settings());
        core.step(transmitted(late.clone()));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(core.step(Input::Stop), [unsent(&late), lost()]);
        assert_eq!(
            core.step(drawn(Lane::Send, "n1")),
            [Effect::Ask(Lane::Send, Task::Stop)]
        );

        let mut core = ready(settings());
        core.step(transmitted(late.clone()));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(Input::Drawn(Lane::Send, None)),
            [carry(Lane::Send, request(0, Some(EPOCH), 0, &late))]
        );
    }

    /// The wait of the send lane until `after_ms` past [`MOMENT_MS`].
    fn until(after_ms: u64) -> Effect {
        let moment = Duration::from_millis(MOMENT_MS + after_ms);
        Effect::Ask(Lane::Send, Task::Wake(Wait::Until(moment)))
    }

    /// docs/adr/0248, D5: what its server did not take in goes again after the wait the server
    /// asked, counted from the first moment the lane read after the answer, and what was carried
    /// beside it or is transmitted meanwhile does not wait for it. Red if `take_ok` takes the whole
    /// exchange for taken in, if the lane waits before it carries what is new, or if a wait begins
    /// again at each exchange.
    #[test]
    fn what_a_server_left_out_goes_again_after_its_wait_and_holds_up_nothing() {
        let mut core = ready(settings());
        for n in 1..=3 {
            core.step(transmitted(alloc::vec![n]));
        }
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        let reads = || Effect::Ask(Lane::Send, Task::Draw);
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2, 3])]);
        assert_eq!(
            core.step(answered(Lane::Send, ok_but("1;after=1000"))),
            [counted(ExchangeOutcome::Ok), reads()]
        );
        assert_eq!(core.step(drawn(Lane::Send, "n1")), [until(1000)]);

        assert_eq!(
            core.step(transmitted(alloc::vec![4])),
            [wait_ms(Lane::Send, 0)],
            "the lane rests"
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [reads()]);
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n2", MOMENT_MS + 10)),
            [sent(&[4])]
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok), reads()]
        );
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n3", MOMENT_MS + 20)),
            [until(1000)]
        );

        core.step(transmitted(alloc::vec![5]));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [reads()]);
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n4", MOMENT_MS + 1000)),
            [sent(&[2, 5])],
            "due, and before what is new"
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok)]
        );
    }

    /// A clock set back does not make the wait longer than was asked, and one that cannot be read
    /// has the lane try again after its backoff. Red if `bring_back` keeps the moment it reckoned
    /// first, or `rest` waits for a moment it does not know.
    #[test]
    fn the_wait_for_what_was_left_out_is_no_longer_than_asked() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(Input::Woken(Lane::Send));
        core.step(answered(Lane::Send, ok_but("0;after=1000")));
        assert_eq!(
            core.step(Input::Drawn(Lane::Send, None)),
            [wait_ms(Lane::Send, 250)]
        );
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n1", MOMENT_MS + 5000)),
            [until(6000)]
        );
        core.step(Input::Woken(Lane::Send));
        assert_eq!(core.step(drawn(Lane::Send, "n2")), [until(1000)]);
    }

    /// A request its server left out is withdrawn at its deadline, before its wait is over, and
    /// what was left out is handed back at a stop, before what waits. Red if `withdraw_expired` or
    /// `stop` looks at the outbox alone, or `rest` waits past the deadline.
    #[test]
    fn what_was_left_out_ends_at_its_deadline_and_at_a_stop() {
        let mut core = ready(settings());
        let late = asking_until(1, MOMENT_MS + 500);
        core.step(transmitted(late.clone()));
        core.step(Input::Woken(Lane::Send));
        core.step(drawn(Lane::Send, "n1"));
        core.step(answered(Lane::Send, ok_but("0;after=1000")));
        assert_eq!(core.step(drawn(Lane::Send, "n2")), [until(500)]);
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n3", MOMENT_MS + 500)),
            [expired(&late)]
        );

        core.step(transmitted(alloc::vec![2]));
        core.step(Input::Woken(Lane::Send));
        core.step(answered(Lane::Send, ok_but("0;after=1000")));
        core.step(drawn(Lane::Send, "n4"));
        core.step(transmitted(alloc::vec![3]));
        assert_eq!(
            core.step(Input::Stop),
            [
                unsent(&[2]),
                unsent(&[3]),
                lost(),
                Effect::Ask(Lane::Send, Task::Stop),
            ]
        );
    }

    /// An answer that names a place its request did not have says of nothing that it was taken in:
    /// what was carried is handed back, to go again under the retry policy. Red if `take_ok` takes
    /// what it could not read as nothing left out.
    #[test]
    fn an_answer_that_names_what_was_not_carried_takes_nothing_in() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(answered(Lane::Send, ok_but("1;after=1000"))),
            [
                counted(ExchangeOutcome::Ok),
                unsent(&[1]),
                wait_ms(Lane::Send, 250),
            ]
        );
    }

    /// As many envelopes as a client carries at once may be left out, and no more: the lane then
    /// carries nothing new until one is due. No scenario of the trace corpus, for its size. Red if
    /// `within_the_bound` counts what an exchange carries and not what was left out.
    #[test]
    fn no_more_is_left_out_than_the_bound() {
        use crate::https::partly::PARTIAL_MOST;
        let mut core = ready(settings());
        for _ in 0..=PARTIAL_MOST {
            core.step(transmitted(alloc::vec![1]));
        }
        assert_eq!(
            carried(&core.step(Input::Woken(Lane::Send))).body.len(),
            PARTIAL_MOST
        );
        let all = alloc::format!("0-{};after=1000", PARTIAL_MOST - 1);
        core.step(answered(Lane::Send, ok_but(&all)));
        assert_eq!(
            core.step(drawn(Lane::Send, "n1")),
            [until(1000)],
            "what is new waits"
        );
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            carried(&core.step(drawn_at(Lane::Send, "n2", MOMENT_MS + 1000)))
                .body
                .len(),
            PARTIAL_MOST
        );
        assert_eq!(
            carried(&core.step(answered(Lane::Send, ok(None, &[])))).body,
            [1]
        );
    }

    /// A client that signs draws once for an exchange before which it read the moment: the nonce
    /// drawn with it is the request's. Red if `make` asks for a second.
    #[test]
    fn a_client_that_signs_draws_once_for_an_exchange_it_read_the_moment_for() {
        let mut core = ClientCore::new(signing());
        core.step(Input::Started);
        core.step(transmitted(asking_until(1, MOMENT_MS + 1)));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [Effect::Ask(Lane::Send, Task::Draw)]
        );
        let effects = core.step(drawn(Lane::Send, "n1"));
        let [Effect::Ask(
            Lane::Send,
            Task::Sign {
                headers, created, ..
            },
        )] = effects.as_slice()
        else {
            panic!("the request is signed next, not {effects:?}");
        };
        assert_eq!(field_value(headers, NONCE_HEADER), Some("n1".to_string()));
        assert_eq!(*created, 1_700_000_000);
    }

    /// RFC 9110 section 15.5.14: a `413` says the body was larger than the server takes, not that
    /// what it carried is refused. What an exchange of several envelopes carried goes again at once,
    /// first, each envelope in an exchange of its own, and what was transmitted meanwhile waits
    /// behind them; a `413` of one envelope alone is final. Red if a `413` of several envelopes
    /// hands them back or carries them together again, or one of a single envelope is not final.
    #[test]
    fn a_body_too_large_goes_again_one_envelope_to_an_exchange() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(transmitted(alloc::vec![2]));
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2])]);
        assert_eq!(core.step(transmitted(alloc::vec![3])), NOTHING);
        assert_eq!(
            core.step(answered(Lane::Send, status(413, &[]))),
            [counted(ExchangeOutcome::of_status(413)), sent(&[1])],
            "each again alone, at once"
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok), sent(&[2])]
        );
        assert_eq!(
            core.step(answered(Lane::Send, status(413, &[]))),
            [
                counted(ExchangeOutcome::of_status(413)),
                refused(&[2], Attempts::default(), 413),
                wait_ms(Lane::Send, 250),
            ],
            "alone and still too large: final"
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[3])]);
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [counted(ExchangeOutcome::Ok)],
            "what waited behind them"
        );
    }

    /// RFC 9110 section 15.5: a status of no other class is the server's final answer to the
    /// request, so what the request carried is refused, oldest first, each with the attempts it
    /// was transmitted with, and the lane waits its backoff; a `501` and a `412` of an exchange
    /// that named no incarnation are among them. Red if `take_outcome` hands a final answer back
    /// to be sent again, or `refuse` drops the attempts.
    #[test]
    fn a_final_status_refuses_what_was_carried_with_its_attempts() {
        let mut core = ready(settings());
        let tried = Attempts::resumed(2, Some(20));
        core.step(Input::Transmitted(Transmission::new(alloc::vec![1], tried)));
        core.step(transmitted(alloc::vec![2]));
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2])]);
        assert_eq!(
            core.step(answered(Lane::Send, status(404, &[]))),
            [
                counted(ExchangeOutcome::of_status(404)),
                refused(&[1], tried, 404),
                refused(&[2], Attempts::default(), 404),
                wait_ms(Lane::Send, 250),
            ]
        );
        for code in [501, 412] {
            core.step(transmitted(alloc::vec![3]));
            core.step(Input::Woken(Lane::Send));
            assert_eq!(
                core.step(answered(Lane::Send, status(code, &[]))),
                [
                    counted(ExchangeOutcome::of_status(code)),
                    refused(&[3], Attempts::default(), code),
                    wait_ms(Lane::Send, if code == 501 { 500 } else { 1000 }),
                ],
                "{code}"
            );
        }
        assert!(core.ready, "the server answered");
    }

    /// RFC 9110 section 15.5.2: a `401` refused the credential the request was made with. What
    /// it carried goes again once, after the lane's backoff, that send counted as an attempt; a
    /// second refusal of it is final, with the attempts counted so far. What was transmitted
    /// between them goes with the second exchange, and has its own one retry left. Red if a
    /// refusal of the credential hands what was carried back, refuses it at once, or sends it
    /// again without counting the send.
    #[test]
    fn a_refused_credential_goes_again_once_counted_and_then_is_refused() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![9]));
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[9])]);
        assert_eq!(
            core.step(answered(
                Lane::Send,
                status(401, &[("WWW-Authenticate", "Bearer")])
            )),
            [
                counted(ExchangeOutcome::Unauthorized),
                wait_ms(Lane::Send, 250),
            ],
            "again once, after the backoff"
        );
        assert_eq!(core.step(transmitted(alloc::vec![10])), NOTHING);
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[9, 10])]);
        assert_eq!(
            core.step(answered(Lane::Send, status(401, &[]))),
            [
                counted(ExchangeOutcome::Unauthorized),
                refused(&[9], Attempts::resumed(1, None), 401),
                wait_ms(Lane::Send, 500),
            ],
            "refused again: final, its retry counted"
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[10])]);
        assert_eq!(
            core.step(answered(Lane::Send, status(401, &[]))),
            [
                counted(ExchangeOutcome::Unauthorized),
                refused(&[10], Attempts::resumed(1, None), 401),
                wait_ms(Lane::Send, 1000),
            ]
        );
        assert!(core.ready, "the server answered");
    }

    /// The statuses of `tests/mesh/https_status_classes.json` (docs/adr/0181, D13), which the C++
    /// core is held to as well (tests/mesh/HttpsClientCoreCorpusTest.cpp), are each of the class
    /// the vector gives. Red if `class_of` and the vector part.
    #[test]
    fn every_status_is_of_the_class_the_shared_vector_gives() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/mesh/https_status_classes.json");
        let text = std::fs::read_to_string(&path).expect("the status vector");
        let vector: serde_json::Value = serde_json::from_str(&text).expect("the vector is JSON");
        let cases = vector["cases"].as_array().expect("a list of cases");
        assert!(!cases.is_empty());
        for case in cases {
            let status = case["status"]
                .as_u64()
                .and_then(|status| u16::try_from(status).ok())
                .expect("a status");
            let class = match case["class"].as_str().expect("a class") {
                "taken" => StatusClass::Taken,
                "shed" => StatusClass::Shed,
                "retry" => StatusClass::Retry,
                "credential" => StatusClass::Credential,
                "smaller" => StatusClass::Smaller,
                "fence" => StatusClass::Fence,
                "final" => StatusClass::Final,
                other => panic!("a class the vector does not define: {other}"),
            };
            assert_eq!(class_of(status), class, "{status}");
        }
    }

    /// Each lane's waits grow from its own failures, whatever they are, up to the longest, and
    /// start over at its next `200`. Red if `take_outcome` leaves the count at a `200`, or the
    /// lanes share one.
    #[test]
    fn a_lanes_backoff_grows_with_its_failures_and_starts_over_at_a_200() {
        let mut core = begun(settings());
        core.step(transmitted(alloc::vec![9]));
        for ms in [250, 500, 1000, 1000] {
            assert_eq!(
                core.step(failed(Lane::Poll)),
                [
                    counted(ExchangeOutcome::NoResponse),
                    wait_ms(Lane::Poll, ms),
                ]
            );
            core.step(Input::Woken(Lane::Poll));
        }
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(answered(Lane::Send, status(502, &[]))),
            [
                counted(ExchangeOutcome::Other),
                unsent(&[9]),
                wait_ms(Lane::Send, 250),
            ],
            "the other lane's own first"
        );
        core.step(answered(Lane::Poll, ok(None, &[])));
        assert_eq!(
            core.step(answered(Lane::Poll, status(502, &[]))),
            [counted(ExchangeOutcome::Other), wait_ms(Lane::Poll, 250)]
        );
    }

    /// A backoff with jitter asks the shell to spread the wait, which a core without a random
    /// source cannot. Red if `back_off` passes over `jitter`.
    #[test]
    fn a_backoff_with_jitter_is_spread_by_the_shell() {
        let mut core = begun(CoreSettings {
            backoff: Backoff {
                jitter: true,
                ..settings().backoff
            },
            ..settings()
        });
        assert_eq!(
            core.step(failed(Lane::Poll)),
            [
                counted(ExchangeOutcome::NoResponse),
                Effect::Ask(
                    Lane::Poll,
                    Task::Wake(Wait::Spread(Duration::from_millis(250)))
                ),
            ]
        );
    }

    /// What signs as the server does.
    fn signer() -> ResponseSigner {
        ResponseSigner::new("server-2026", KeyPair::from_seed(&[3u8; 32]))
    }

    /// A `200` the server signed that answers `request` with `body`, numbered from `first`.
    fn signed(request: &HttpsRequest, first: Option<u64>, body: &[u8]) -> HttpsResponse {
        let field = |name: &str| field_value(&request.headers, name).unwrap_or_default();
        let answered = Answered {
            method: RequestMethod::Post,
            target_uri: request.url.clone(),
            ack: field(ACK_HEADER),
            nonce: field(NONCE_HEADER),
            content_digest: field_value(&request.headers, CONTENT_DIGEST_HEADER),
            if_match: None,
        };
        let digest = content_digest(body);
        let first = first.map(|first| first.to_string());
        let mut response = ok(None, body);
        if let Some(first) = &first {
            response
                .headers
                .push((FIRST_HEADER.to_string(), first.clone()));
        }
        response
            .headers
            .push((CONTENT_DIGEST_HEADER.to_string(), digest.clone()));
        response
            .headers
            .extend(signer().sign(&digest, EPOCH, first.as_deref(), None, &answered));
        response
    }

    /// Under `verify:` every request draws a nonce, a `200` that does not verify is taken nothing
    /// of and hands back what its request carried, a run of them on either lane is told once, and
    /// the next that verifies is taken and starts another run. Red if `take_outcome` takes an
    /// unverified `200`, tells each one, or leaves `unauthenticated` at one that verifies.
    #[test]
    fn a_200_that_does_not_verify_is_taken_nothing_of_and_told_once_per_edge() {
        let mut core = begun(CoreSettings {
            verify: Some(alloc::vec![TrustedKey {
                id: "server-2026".to_string(),
                public_key: KeyPair::from_seed(&[3u8; 32]).public_key(),
            }]),
            ..settings()
        });
        let unauthenticated = told(LinkEvent::Unauthenticated(
            "cloud".to_string(),
            Refusal::Digest.to_string(),
        ));
        let asked = carried(&core.step(drawn(Lane::Poll, "n1")));
        assert_eq!(
            field_value(&asked.headers, NONCE_HEADER).as_deref(),
            Some("n1")
        );
        assert_eq!(
            core.step(answered(Lane::Poll, ok(Some(1), &[0x05]))),
            [
                counted(ExchangeOutcome::Ok),
                unauthenticated.clone(),
                wait_ms(Lane::Poll, 250),
            ],
            "no Ready, no envelope"
        );
        core.step(transmitted(alloc::vec![9]));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [Effect::Ask(Lane::Send, Task::Draw)]
        );
        core.step(drawn(Lane::Send, "n2"));
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                unsent(&[9]),
                wait_ms(Lane::Send, 250),
            ],
            "told once"
        );
        core.step(Input::Woken(Lane::Poll));
        let asked = carried(&core.step(drawn(Lane::Poll, "n3")));
        assert_eq!(
            field_value(&asked.headers, ACK_HEADER).as_deref(),
            Some("0"),
            "nothing is acknowledged before a response verified"
        );
        assert_eq!(
            core.step(answered(Lane::Poll, signed(&asked, Some(1), &[0x05]))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Ready("cloud".to_string())),
                arrived(&[0x05]),
                Effect::Ask(Lane::Poll, Task::Draw),
            ]
        );
        let replayed = signed(&asked, Some(2), &[0x06]);
        core.step(drawn(Lane::Poll, "n4"));
        assert_eq!(
            core.step(answered(Lane::Poll, replayed)),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Unauthenticated(
                    "cloud".to_string(),
                    Refusal::Signature.to_string(),
                )),
                wait_ms(Lane::Poll, 250),
            ],
            "it answers the earlier request; another run, told"
        );
    }

    /// A client of the `key` authenticator draws a nonce and a moment for a request, has its
    /// fields signed over the body's digest, and carries it with the signature's fields last.
    /// Red if `take_drawn` carries a request it signs unsigned, or signs it without a field.
    #[test]
    fn a_request_is_drawn_for_and_signed_before_it_is_carried() {
        let mut core = begun(signing());
        core.step(transmitted(alloc::vec![9]));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [Effect::Ask(Lane::Send, Task::Draw)]
        );
        let headers: Fields = [
            ("Content-Type", CONTENT_TYPE),
            (ACK_HEADER, "0"),
            (HOLD_HEADER, "0"),
            (PARTIAL_HEADER, "1"),
            (NONCE_HEADER, "n1"),
            (CONTENT_DIGEST_HEADER, content_digest(&[9]).as_str()),
        ]
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
        assert_eq!(
            core.step(drawn(Lane::Send, "n1")),
            [Effect::Ask(
                Lane::Send,
                Task::Sign {
                    method: RequestMethod::Post,
                    target_uri: URL.to_string(),
                    headers: headers.clone(),
                    created: 1_700_000_000,
                }
            )]
        );
        let signature = (SIGNATURE_HEADER.to_string(), "sce=:AA==:".to_string());
        let sent = carried(&core.step(Input::Signed(
            Lane::Send,
            Some(alloc::vec![signature.clone()]),
        )));
        assert_eq!(sent.body, [9]);
        assert_eq!(sent.headers[..6], headers[..]);
        assert_eq!(sent.headers[6..], [signature]);
    }

    /// A request no nonce could be drawn for, and one that could not be signed, end as a failure
    /// at the transport: counted as no response, what it carried handed back, the link
    /// interrupted when it was ready, and tried again on the backoff. Red if either drops what
    /// the lane carried or leaves the lane where it was.
    #[test]
    fn a_failure_to_draw_or_to_sign_is_a_failure_at_the_transport() {
        let mut core = begun(signing());
        core.step(drawn(Lane::Poll, "n1"));
        core.step(Input::Signed(Lane::Poll, Some(Vec::new())));
        core.step(answered(Lane::Poll, ok(None, &[])));
        core.step(transmitted(alloc::vec![9]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(Input::Drawn(Lane::Send, None)),
            [
                counted(ExchangeOutcome::NoResponse),
                unsent(&[9]),
                interrupted("the random source could not be read"),
                wait_ms(Lane::Send, 250),
            ]
        );
        // The poll the first answer began: drawn for, and not signed.
        core.step(drawn(Lane::Poll, "n2"));
        assert_eq!(
            core.step(Input::Signed(Lane::Poll, None)),
            [
                counted(ExchangeOutcome::NoResponse),
                wait_ms(Lane::Poll, 250),
            ],
            "interrupted already"
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [Effect::Ask(Lane::Poll, Task::Draw)]
        );
        core.step(drawn(Lane::Poll, "n3"));
        core.step(Input::Signed(Lane::Poll, Some(Vec::new())));
        core.step(answered(Lane::Poll, ok(None, &[])));
        core.step(drawn(Lane::Poll, "n4"));
        assert_eq!(
            core.step(Input::Signed(Lane::Poll, None)),
            [
                counted(ExchangeOutcome::NoResponse),
                interrupted("the request lacks a field its signature covers"),
                wait_ms(Lane::Poll, 250),
            ]
        );
    }

    /// Section 16.7 row 3: an envelope is handed back with the attempts it was transmitted with,
    /// and keeps them while it waits in the outbox to go again after load shed, so that the core
    /// of the machine counts on from them; one transmitted new is handed back as never tried. Red
    /// if `hand_back` tells an envelope back as one never tried, or a shed envelope loses its
    /// count.
    #[test]
    fn an_envelope_is_handed_back_with_the_attempts_it_was_transmitted_with() {
        let mut core = ready(settings());
        let tried = Attempts::resumed(2, Some(20));
        let sent = |body: &[u8]| carry(Lane::Send, request(0, Some(EPOCH), 0, body));
        assert_eq!(
            core.step(Input::Transmitted(Transmission::new(alloc::vec![1], tried))),
            [wait_ms(Lane::Send, 0)]
        );
        core.step(transmitted(alloc::vec![2]));
        assert_eq!(core.step(Input::Woken(Lane::Send)), [sent(&[1, 2])]);
        core.step(answered(Lane::Send, status(503, &[("Retry-After", "1")])));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [sent(&[1, 2])],
            "shed, and carried again"
        );
        let effects = core.step(answered(Lane::Send, status(408, &[])));
        assert_eq!(
            effects[..3],
            [
                counted(ExchangeOutcome::of_status(408)),
                told(LinkEvent::Unsent(
                    "cloud".to_string(),
                    alloc::vec![1],
                    tried
                )),
                unsent(&[2]),
            ]
        );
    }

    /// A failure at the transport interrupts a ready link once, on whichever lane, hands back what
    /// was carried, and the next `200` makes it ready again; a status the server answered leaves
    /// it ready. Red if `take_outcome` tells every failure, or a status ends readiness.
    #[test]
    fn a_link_is_interrupted_once_per_edge_and_only_by_the_transport() {
        let mut core = ready(settings());
        core.step(transmitted(alloc::vec![9]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(failed(Lane::Poll)),
            [
                counted(ExchangeOutcome::NoResponse),
                interrupted("no connection could be opened"),
                wait_ms(Lane::Poll, 250),
            ]
        );
        assert_eq!(
            core.step(Input::Answered(Lane::Send, Err(HttpsFailure::Timeout))),
            [
                counted(ExchangeOutcome::NoResponse),
                unsent(&[9]),
                wait_ms(Lane::Send, 250),
            ],
            "told once"
        );
        core.step(Input::Woken(Lane::Poll));
        assert_eq!(
            core.step(answered(Lane::Poll, ok(None, &[])))[1],
            told(LinkEvent::Ready("cloud".to_string()))
        );
        assert_eq!(
            core.step(answered(Lane::Poll, status(401, &[]))),
            [
                counted(ExchangeOutcome::Unauthorized),
                wait_ms(Lane::Poll, 250),
            ],
            "the server answered"
        );
        core.step(Input::Woken(Lane::Poll));
        assert_eq!(
            core.step(Input::Answered(
                Lane::Poll,
                Err(HttpsFailure::Other("closed".to_string()))
            ))[1],
            interrupted("closed"),
            "the next edge"
        );
    }

    /// docs/adr/0109, D10: under `receipt: durable` a request acknowledges what the host reported
    /// a checkpoint holds, never above what it was handed, a mark of another incarnation moves
    /// nothing, a `200` that carried envelopes is told, and a new incarnation starts what is held
    /// over. Red if `acknowledging` answers `mark` alone or `take_mailbox` leaves `held`.
    #[test]
    fn a_durable_client_acknowledges_only_what_a_checkpoint_holds() {
        let mut core = ready(CoreSettings {
            durable: true,
            ..settings()
        });
        let poll = |ack, epoch| carry(Lane::Poll, request(ack, Some(epoch), 500, &[]));
        assert_eq!(
            core.step(answered(Lane::Poll, ok(Some(1), &[0x01, 0x02, 0x03]))),
            [
                counted(ExchangeOutcome::Ok),
                arrived(&[0x01]),
                arrived(&[0x02]),
                arrived(&[0x03]),
                poll(0, EPOCH),
            ],
            "nothing a checkpoint holds yet"
        );
        let received = core.received();
        assert_eq!(
            received,
            Received {
                epoch: Some(EPOCH.to_string()),
                number: 3,
            }
        );
        let earlier = Received {
            epoch: Some(EARLIER.to_string()),
            number: 3,
        };
        assert_eq!(core.step(Input::Held(earlier)), NOTHING);
        let empty = || answered(Lane::Poll, ok(None, &[]));
        assert_eq!(core.step(empty())[1], poll(0, EPOCH));
        assert_eq!(core.step(Input::Held(received.clone())), NOTHING);
        assert_eq!(core.step(empty())[1], poll(3, EPOCH));
        let beyond = Received {
            number: 9,
            ..received
        };
        assert_eq!(core.step(Input::Held(beyond)), NOTHING);
        assert_eq!(
            core.step(empty())[1],
            poll(3, EPOCH),
            "never above the mark"
        );

        core.step(transmitted(alloc::vec![9]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Carried(
                    "cloud".to_string(),
                    alloc::vec![alloc::vec![9]]
                )),
            ]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, ok_in(EARLIER, Some(1), &[0x04]))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Restarted("cloud".to_string())),
                arrived(&[0x04]),
                poll(0, EARLIER),
            ],
            "what was held counted in the numbering that is gone"
        );
    }

    /// On a binding that is not durable a report of a checkpoint moves nothing. Red if `hold`
    /// makes a client durable.
    #[test]
    fn a_client_that_is_not_durable_acknowledges_what_it_handed_on() {
        let mut core = ready(settings());
        assert_eq!(core.step(Input::Held(core.received())), NOTHING);
        let effects = core.step(answered(Lane::Poll, ok(Some(1), &[0x01])));
        assert_eq!(
            carried(&effects),
            request(1, Some(EPOCH), 500, &[]),
            "what was handed on, not what was held"
        );
    }

    /// A stop hands back the outbox, oldest first, then tells the server lost, once, though the
    /// link was never ready, and ends each lane that has no exchange begun; nothing moves the
    /// core after. Red if `stop` tells `Lost` before what it hands back, or a lane that waits
    /// begins again.
    #[test]
    fn a_stop_hands_back_the_outbox_and_tells_the_server_lost_once() {
        let mut core = begun(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(transmitted(alloc::vec![2]));
        assert!(!core.stopped());
        assert_eq!(
            core.step(Input::Stop),
            [
                unsent(&[1]),
                unsent(&[2]),
                lost(),
                Effect::Ask(Lane::Send, Task::Stop),
            ]
        );
        assert!(core.stopped());
        assert_eq!(core.step(Input::Stop), NOTHING);
        assert_eq!(core.step(Input::Woken(Lane::Send)), NOTHING);
        assert_eq!(
            core.step(transmitted(alloc::vec![3])),
            [unsent(&[3])],
            "taken by no exchange, and not lost unseen"
        );

        let mut unstarted = ClientCore::new(settings());
        assert_eq!(
            unstarted.step(Input::Stop),
            [
                lost(),
                Effect::Ask(Lane::Poll, Task::Stop),
                Effect::Ask(Lane::Send, Task::Stop),
            ]
        );
        assert_eq!(unstarted.step(Input::Started), NOTHING);
    }

    /// An exchange in flight at the stop is counted when it ends, is taken nothing of, though a
    /// `200` that carries envelopes, hands back what it carried, and is its lane's last. Red if
    /// `take_outcome` takes an answer in after the stop, or a lane goes on.
    #[test]
    fn an_answer_after_a_stop_is_taken_nothing_of() {
        let mut core = begun(settings());
        core.step(transmitted(alloc::vec![1]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(core.step(Input::Stop), [lost()], "both lanes in flight");
        assert_eq!(
            core.step(answered(Lane::Poll, ok(Some(1), &[0x05]))),
            [
                counted(ExchangeOutcome::Ok),
                Effect::Ask(Lane::Poll, Task::Stop),
            ]
        );
        assert_eq!(core.received(), Received::default());
        assert_eq!(
            core.step(answered(Lane::Send, status(503, &[("Retry-After", "0")]))),
            [
                counted(ExchangeOutcome::ServiceUnavailable),
                unsent(&[1]),
                Effect::Ask(Lane::Send, Task::Stop),
            ],
            "shed or not, it does not go again"
        );
    }

    /// An exchange whose request was being made at the stop was begun before it: it goes on, and
    /// is its lane's last. Red if `stop` ends a lane that has an exchange begun, whose envelopes
    /// would be dropped.
    #[test]
    fn a_request_being_made_at_a_stop_is_carried_and_is_the_last() {
        let mut core = begun(signing());
        core.step(transmitted(alloc::vec![1]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(core.step(Input::Stop), [lost()]);
        core.step(drawn(Lane::Send, "n1"));
        let sent = carried(&core.step(Input::Signed(Lane::Send, Some(Vec::new()))));
        assert_eq!(sent.body, [1]);
        assert_eq!(
            core.step(failed(Lane::Send)),
            [
                counted(ExchangeOutcome::NoResponse),
                unsent(&[1]),
                Effect::Ask(Lane::Send, Task::Stop),
            ]
        );
        assert_eq!(
            core.step(Input::Drawn(Lane::Poll, None)),
            [
                counted(ExchangeOutcome::NoResponse),
                Effect::Ask(Lane::Poll, Task::Stop),
            ]
        );
    }

    /// An input a lane is not waiting for moves nothing, and the lane goes on waiting for the one
    /// it is. Red if `take_drawn`, `take_signed` or `take_answer` leaves the lane out of its phase.
    #[test]
    fn an_input_no_lane_waits_for_moves_nothing() {
        let mut core = ready(settings());
        for input in [
            Input::Started,
            Input::Woken(Lane::Poll),
            Input::Woken(Lane::Send),
            drawn(Lane::Poll, "n"),
            Input::Drawn(Lane::Send, None),
            Input::Signed(Lane::Poll, None),
            Input::Signed(Lane::Send, Some(Vec::new())),
            answered(Lane::Send, ok(Some(1), &[0x01])),
        ] {
            assert_eq!(core.step(input.clone()), NOTHING, "{input:?}");
        }
        assert_eq!(
            core.step(answered(Lane::Poll, ok(Some(1), &[0x01]))),
            [
                counted(ExchangeOutcome::Ok),
                arrived(&[0x01]),
                carry(Lane::Poll, request(1, Some(EPOCH), 500, &[])),
            ]
        );
    }

    /// Two cores given the same inputs give the same effects at each: the list of both is a
    /// run's whole trace. Red if a step reads a clock, a random source or a hash's order.
    #[test]
    fn the_same_inputs_give_the_same_effects() {
        let inputs = [
            Input::Started,
            Input::Woken(Lane::Poll),
            transmitted(alloc::vec![1]),
            drawn(Lane::Poll, "n1"),
            Input::Woken(Lane::Send),
            Input::Signed(Lane::Poll, Some(Vec::new())),
            Input::Drawn(Lane::Send, None),
            answered(Lane::Poll, ok(Some(1), &[0x01, 0x02])),
            transmitted(alloc::vec![2]),
            Input::Held(Received {
                epoch: Some(EPOCH.to_string()),
                number: 1,
            }),
            Input::Woken(Lane::Send),
            drawn(Lane::Send, "n2"),
            Input::Signed(Lane::Send, Some(Vec::new())),
            answered(Lane::Send, status(429, &[])),
            drawn(Lane::Poll, "n3"),
            Input::Signed(Lane::Poll, Some(Vec::new())),
            failed(Lane::Poll),
            Input::Stop,
        ];
        let run = || -> Vec<(Input, Vec<Effect>)> {
            let mut core = ClientCore::new(CoreSettings {
                durable: true,
                backoff: Backoff {
                    jitter: true,
                    ..settings().backoff
                },
                ..signing()
            });
            inputs
                .iter()
                .map(|input| (input.clone(), core.step(input.clone())))
                .collect()
        };
        let trace = run();
        assert_eq!(trace, run());
        let effects: Vec<Effect> = trace.into_iter().flat_map(|(_, effects)| effects).collect();
        for expected in [
            unsent(&[1]),
            unsent(&[2]),
            arrived(&[0x02]),
            interrupted("no connection could be opened"),
            lost(),
        ] {
            assert!(effects.contains(&expected), "{expected:?}");
        }
        assert!(
            effects.iter().any(|effect| matches!(
                effect,
                Effect::Ask(Lane::Send, Task::Wake(Wait::Spread(_)))
            )),
            "the shed send waits"
        );
    }

    /// Where a request's acknowledgement stood, in `epoch`.
    fn mark(ack: u64, epoch: Option<&str>) -> Mark {
        Mark {
            ack,
            epoch: epoch.and_then(epoch_number),
        }
    }

    /// Let the client stand at `mark`.
    fn at(core: &mut ClientCore, mark: Mark) {
        core.mailbox.ack = mark.ack;
        core.mailbox.epoch = mark.epoch;
    }

    /// What [`ClientCore::take_mailbox`] tells of `response` to a request sent with `sent`.
    fn take(core: &mut ClientCore, sent: &Mark, response: &HttpsResponse) -> Vec<Effect> {
        let mut effects = Vec::new();
        core.take_mailbox(sent, response, &mut effects);
        effects
    }

    /// Three one-byte CBOR items (the unsigned integers 1, 2 and 3), which split as three.
    const THREE: [u8; 3] = [0x01, 0x02, 0x03];

    #[test]
    fn a_response_that_continues_the_numbering_is_taken_once() {
        let mut core = ClientCore::new(settings());
        at(&mut core, mark(4, Some(EPOCH)));
        let sent = core.mailbox.acknowledging();
        // The request acknowledged 4; the mailbox answers 5, 6, 7.
        assert_eq!(
            take(&mut core, &sent, &ok(Some(5), &THREE)),
            [arrived(&[1]), arrived(&[2]), arrived(&[3])]
        );
        assert_eq!(core.mailbox.acknowledging(), mark(7, Some(EPOCH)));
        // The other lane's request also acknowledged 4 and was answered 5 to 8: only 8 is new.
        assert_eq!(
            take(&mut core, &sent, &ok(Some(5), &[0x01, 0x02, 0x03, 0x04])),
            [arrived(&[4])]
        );
        assert_eq!(core.mailbox.acknowledging(), mark(8, Some(EPOCH)));
    }

    /// A server that started again with its mailboxes empty numbers them from 1 in a new
    /// incarnation: the acknowledgement starts over in it, so what it sends is all new though its
    /// numbers are below what the client acknowledged. The other lane's response to a request
    /// sent in the earlier incarnation, answered in the new one, is taken from where the new
    /// numbering stands; one answered in the earlier incarnation is handed on above what its
    /// request acknowledged, and leaves the acknowledgement in the new one. The host is told the
    /// server restarted once, when the new incarnation replaces the one the client knew, and
    /// before what it sends: neither the other lane's response in the new one nor the late one
    /// in the earlier one is a restart.
    #[test]
    fn a_new_incarnation_starts_the_acknowledgement_over() {
        let mut core = ClientCore::new(settings());
        at(&mut core, mark(57, Some(EARLIER)));
        let sent = core.mailbox.acknowledging();
        assert_eq!(
            take(&mut core, &sent, &ok(Some(1), &THREE)),
            [
                told(LinkEvent::Restarted("cloud".to_string())),
                arrived(&[1]),
                arrived(&[2]),
                arrived(&[3]),
            ],
            "the mailbox the client knew is gone"
        );
        assert_eq!(core.mailbox.acknowledging(), mark(3, Some(EPOCH)));

        assert_eq!(
            take(&mut core, &sent, &ok(Some(1), &[0x01, 0x02, 0x03, 0x04])),
            [arrived(&[4])],
            "taken once in the new numbering"
        );
        assert_eq!(core.mailbox.acknowledging(), mark(4, Some(EPOCH)));

        assert_eq!(
            take(&mut core, &sent, &ok_in(EARLIER, Some(57), &[0x09, 0x0a])),
            [arrived(&[0x0a])],
            "above what the request acknowledged"
        );
        assert_eq!(
            core.mailbox.acknowledging(),
            mark(4, Some(EPOCH)),
            "the newer incarnation stays"
        );
    }

    #[test]
    fn a_body_without_a_number_or_an_incarnation_is_not_taken() {
        let mut core = ClientCore::new(settings());
        assert_eq!(take(&mut core, &mark(0, None), &ok(None, &THREE)), NOTHING);
        assert_eq!(
            core.mailbox.acknowledging(),
            mark(0, Some(EPOCH)),
            "the incarnation is learnt"
        );
        assert_eq!(
            take(&mut core, &mark(0, None), &ok(Some(0), &THREE)),
            NOTHING,
            "mailbox numbers start at 1"
        );
        let unnamed = HttpsResponse {
            status: 200,
            headers: alloc::vec![(FIRST_HEADER.to_string(), "1".to_string())],
            body: THREE.to_vec(),
        };
        assert_eq!(
            take(&mut core, &mark(0, None), &unnamed),
            NOTHING,
            "no incarnation names the numbers"
        );
        assert_eq!(core.mailbox.acknowledging(), mark(0, Some(EPOCH)));
    }

    /// A response numbered up to the last number there is is taken, and one whose numbers would
    /// pass it is not, whatever its server meant: the numbers are counted and never wrap.
    #[test]
    fn a_response_that_numbers_past_the_last_number_is_not_taken() {
        let mut core = ClientCore::new(settings());
        at(&mut core, mark(4, Some(EPOCH)));
        let sent = core.mailbox.acknowledging();
        assert_eq!(
            take(&mut core, &sent, &ok(Some(u64::MAX - 1), &THREE)),
            NOTHING
        );
        assert_eq!(core.mailbox.acknowledging(), mark(4, Some(EPOCH)));
        assert_eq!(
            take(&mut core, &sent, &ok(Some(u64::MAX), &[0x01])),
            [arrived(&[1])]
        );
        assert_eq!(core.mailbox.acknowledging(), mark(u64::MAX, Some(EPOCH)));
    }

    /// An incarnation is kept as the number its digits spell, and named by the same digits again.
    #[test]
    fn an_incarnation_is_named_by_the_digits_it_was_read_from() {
        for text in [EPOCH, EARLIER, "00000000000000000000000000000000"] {
            assert_eq!(epoch_number(text).map(epoch_text).as_deref(), Some(text));
        }
        for text in [
            "",
            "0123",
            "0123456789ABCDEF0123456789abcdef",
            "+123456789abcdef0123456789abcdef",
        ] {
            assert_eq!(epoch_number(text), None, "{text}");
        }
    }

    /// A value of the freshness step made for `step` (docs/adr/0117, D4).
    fn fresh(step: u64) -> String {
        alloc::format!("{step}.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8")
    }

    /// A refusal for freshness that gives `value`.
    fn stale(value: &str) -> HttpsResponse {
        status(
            401,
            &[
                ("WWW-Authenticate", "SCE-Signature error=\"use_fresh\""),
                (FRESH_HEADER, value),
            ],
        )
    }

    /// Draw for and sign the request `lane` began, and the request carried then.
    fn signed_with(core: &mut ClientCore, lane: Lane, nonce: &str) -> HttpsRequest {
        core.step(drawn(lane, nonce));
        carried(&core.step(Input::Signed(lane, Some(Vec::new()))))
    }

    /// The value of the freshness step `request` signs.
    fn signs(request: &HttpsRequest) -> Option<String> {
        field_value(&request.headers, FRESH_HEADER)
    }

    /// docs/adr/0117, D4: a client of the `key` authenticator signs the last value its server
    /// gave it. A refusal for freshness gives the present value: the lane signs again at once with
    /// it when it is another than the one refused, and waits its backoff when it is the same; what
    /// a refused request carried goes again, handed back to nobody. A `200` gives the present
    /// value, and one that arrives late gives back no older value. Red if `take_refusal` hands
    /// back what was carried or waits while it holds a value it has not tried, or `begin` signs
    /// another value than the last given.
    #[test]
    fn a_refusal_for_freshness_is_signed_again_at_once_with_the_value_it_gives() {
        let mut core = begun(signing());
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Poll, "n1")),
            None,
            "no value was given yet"
        );
        assert_eq!(
            core.step(answered(Lane::Poll, stale(&fresh(5)))),
            [
                counted(ExchangeOutcome::Unauthorized),
                Effect::Ask(Lane::Poll, Task::Draw),
            ],
            "signed again at once"
        );
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Poll, "n2")),
            Some(fresh(5))
        );
        assert_eq!(
            core.step(answered(Lane::Poll, stale(&fresh(5)))),
            [
                counted(ExchangeOutcome::Unauthorized),
                wait_ms(Lane::Poll, 250),
            ],
            "the value refused is the one held: the lane waits"
        );

        core.step(transmitted(alloc::vec![9]));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [Effect::Ask(Lane::Send, Task::Draw)]
        );
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Send, "n3")),
            Some(fresh(5))
        );
        assert_eq!(
            core.step(answered(Lane::Send, stale(&fresh(6)))),
            [
                counted(ExchangeOutcome::Unauthorized),
                Effect::Ask(Lane::Send, Task::Draw),
            ],
            "nothing handed back"
        );
        let again = signed_with(&mut core, Lane::Send, "n4");
        assert_eq!(signs(&again), Some(fresh(6)));
        assert_eq!(
            again.body,
            [9],
            "what the refused request carried goes again"
        );

        let mut given = ok(None, &[]);
        given.headers.push((FRESH_HEADER.to_string(), fresh(7)));
        core.step(answered(Lane::Send, given));
        core.step(Input::Woken(Lane::Poll));
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Poll, "n5")),
            Some(fresh(7)),
            "a `200` gives the present value"
        );
        let mut late = ok(None, &[]);
        late.headers.push((FRESH_HEADER.to_string(), fresh(6)));
        assert_eq!(
            core.step(answered(Lane::Poll, late)),
            [
                counted(ExchangeOutcome::Ok),
                Effect::Ask(Lane::Poll, Task::Draw),
            ]
        );
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Poll, "n6")),
            Some(fresh(7)),
            "an older value arrived late"
        );
    }

    /// A refusal for freshness that answers `request` and gives `value`, signed as the server
    /// signs one.
    fn signed_refusal(request: &HttpsRequest, value: &str) -> HttpsResponse {
        let field = |name: &str| field_value(&request.headers, name).unwrap_or_default();
        let answered = Answered {
            method: RequestMethod::Post,
            target_uri: request.url.clone(),
            ack: field(ACK_HEADER),
            nonce: field(NONCE_HEADER),
            content_digest: field_value(&request.headers, CONTENT_DIGEST_HEADER),
            if_match: None,
        };
        let digest = content_digest(&[]);
        let mut response = stale(value);
        response
            .headers
            .push((CONTENT_DIGEST_HEADER.to_string(), digest.clone()));
        response
            .headers
            .extend(signer().sign_refusal(&digest, value, &answered));
        response
    }

    /// docs/adr/0117, D4: under `verify:` a refusal for freshness changes what the client signs
    /// only when it verifies: one that does not is distrusted as a `200` that does not verify is,
    /// and gives no value; one the server signed is taken and signed again at once. Red if
    /// `take_refusal` takes a value before it verifies the refusal.
    #[test]
    fn a_refusal_for_freshness_is_taken_only_when_it_verifies() {
        let mut core = begun(CoreSettings {
            verify: Some(alloc::vec![TrustedKey {
                id: "server-2026".to_string(),
                public_key: KeyPair::from_seed(&[3u8; 32]).public_key(),
            }]),
            ..signing()
        });
        signed_with(&mut core, Lane::Poll, "n1");
        assert_eq!(
            core.step(answered(Lane::Poll, stale(&fresh(5)))),
            [
                counted(ExchangeOutcome::Unauthorized),
                told(LinkEvent::Unauthenticated(
                    "cloud".to_string(),
                    Refusal::Digest.to_string(),
                )),
                wait_ms(Lane::Poll, 250),
            ]
        );
        core.step(Input::Woken(Lane::Poll));
        let asked = signed_with(&mut core, Lane::Poll, "n2");
        assert_eq!(
            signs(&asked),
            None,
            "a refusal that did not verify gave nothing"
        );
        assert_eq!(
            core.step(answered(Lane::Poll, signed_refusal(&asked, &fresh(5)))),
            [
                counted(ExchangeOutcome::Unauthorized),
                Effect::Ask(Lane::Poll, Task::Draw),
            ]
        );
        assert_eq!(
            signs(&signed_with(&mut core, Lane::Poll, "n3")),
            Some(fresh(5))
        );
    }

    // ── docs/adr/0113, D4 and D5: an instance of an open machine ──

    /// The settings of an instance of an open machine.
    fn instance() -> CoreSettings {
        CoreSettings {
            instance: true,
            ..settings()
        }
    }

    /// An envelope of the instance `a1` of `phone`, numbered `number` in its stream.
    fn numbered(number: u8) -> Vec<u8> {
        numbered_far(u64::from(number))
    }

    /// [`numbered`], of a number past a byte.
    fn numbered_far(number: u64) -> Vec<u8> {
        use crate::generated::pattern_kind::PatternKind;
        use crate::generated::payload_codec::PayloadCodec;
        use crate::router::within;
        Envelope {
            id: (&[number.to_le_bytes()[0]; 16]).into(),
            source: within("phone").unwrap(),
            instance: Some(within("a1").unwrap()),
            event_type: within("note").unwrap(),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::None,
            sequence_no: Some(number),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// A join of an instance that carries `nonce`, acknowledging `ack` of the mailbox `epoch`.
    fn join(nonce: &str, ack: u64, epoch: Option<&str>) -> HttpsRequest {
        let mut asked = request(ack, epoch, 0, &[]);
        asked
            .headers
            .push((NONCE_HEADER.to_string(), nonce.to_string()));
        asked
    }

    /// The request of an instance under `incarnation` with the low-water mark `mark`.
    fn under(
        incarnation: u64,
        mark: u64,
        epoch: Option<&str>,
        hold_ms: u64,
        body: &[u8],
    ) -> HttpsRequest {
        let mut asked = request(0, epoch, hold_ms, body);
        let authorization = asked.headers.pop().expect("the credential, last");
        asked
            .headers
            .push((IF_MATCH_HEADER.to_string(), entity_tag(incarnation)));
        asked
            .headers
            .push((MARK_HEADER.to_string(), mark.to_string()));
        asked.headers.push(authorization);
        asked
    }

    /// The server's answer to a join: a `200` that offers `incarnation`.
    fn offer(incarnation: u64) -> HttpsResponse {
        HttpsResponse {
            status: 200,
            headers: alloc::vec![(ETAG_HEADER.to_string(), entity_tag(incarnation))],
            body: Vec::new(),
        }
    }

    fn fenced() -> Effect {
        counted(ExchangeOutcome::of_status(412))
    }

    /// An instance that joined with the nonce `j1` and took the incarnation 7: the poll that
    /// confirms it is in flight.
    fn joined() -> ClientCore {
        let mut core = ClientCore::new(instance());
        core.step(Input::Started);
        core.step(Input::Woken(Lane::Poll));
        core.step(drawn(Lane::Poll, "j1"));
        assert_eq!(
            core.step(answered(Lane::Poll, offer(7))),
            [
                counted(ExchangeOutcome::Ok),
                carry(Lane::Poll, under(7, 1, None, 500, &[])),
            ]
        );
        core
    }

    /// The low-water mark of an instance passes a request that was withdrawn past its deadline,
    /// whose answer it no longer waits for. Red if `withdraw_expired` leaves it among what no
    /// `200` covered: the mark would stand below it as long as the incarnation does.
    #[test]
    fn an_instances_mark_passes_a_request_withdrawn_past_its_deadline() {
        let mut core = joined();
        let late = asking_until(1, MOMENT_MS);
        let two = numbered(2);
        core.step(transmitted(late.clone()));
        core.step(transmitted(two.clone()));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(drawn(Lane::Send, "n2")),
            [
                expired(&late),
                carry(Lane::Send, under(7, 2, None, 0, &two)),
            ]
        );
    }

    /// docs/adr/0113, D5, and docs/adr/0248, D5: the low-water mark of an instance stands at what
    /// its server left out, which a fence tells with the rest; and nothing numbered
    /// [`PARTIAL_MOST`] past it is carried until it was taken in, since the server keeps what it
    /// knows of each request past the mark. Red if a `200` covers what it left out, or if
    /// `within_the_bound` lets the numbers run on.
    #[test]
    fn an_instances_mark_stands_at_what_its_server_left_out() {
        let mut core = joined();
        let (one, two, last, past) = (
            numbered(1),
            numbered(2),
            numbered_far(1024),
            numbered_far(1025),
        );
        for envelope in [&one, &two] {
            core.step(transmitted(envelope.clone()));
        }
        core.step(Input::Woken(Lane::Send));
        core.step(answered(Lane::Send, ok_but("0;after=1000")));
        core.step(drawn(Lane::Send, "n2"));
        for envelope in [&last, &past] {
            core.step(transmitted(envelope.clone()));
        }
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(drawn(Lane::Send, "n3")),
            [carry(Lane::Send, under(7, 1, Some(EPOCH), 0, &last))]
        );
        core.step(answered(Lane::Send, ok(None, &[])));
        assert_eq!(core.step(drawn(Lane::Send, "n4")), [until(1000)]);
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(drawn_at(Lane::Send, "n5", MOMENT_MS + 1000)),
            [carry(Lane::Send, under(7, 1, Some(EPOCH), 0, &one))],
            "it goes again though the last is past it"
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                carry(Lane::Send, under(7, 1025, Some(EPOCH), 0, &past)),
            ]
        );
        core.step(answered(Lane::Send, ok_but("0;after=1000")));
        assert_eq!(
            core.step(answered(Lane::Poll, status(412, &[]))).get(1),
            Some(&told(LinkEvent::Fenced(
                "cloud".to_string(),
                alloc::vec![past]
            )))
        );
    }

    /// Under `receipt: durable` the host is told carried what the server took in, and not what it
    /// left out. Red if `take_ok` tells the exchange.
    #[test]
    fn a_durable_client_is_told_carried_only_what_was_taken_in() {
        let mut core = ready(CoreSettings {
            durable: true,
            ..settings()
        });
        core.step(transmitted(alloc::vec![1]));
        core.step(transmitted(alloc::vec![2]));
        core.step(Input::Woken(Lane::Send));
        assert_eq!(
            core.step(answered(Lane::Send, ok_but("0;after=1000"))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Carried(
                    "cloud".to_string(),
                    alloc::vec![alloc::vec![2]]
                )),
                Effect::Ask(Lane::Send, Task::Draw),
            ]
        );
    }

    /// docs/adr/0113, D4 and D5, and docs/formal/OpenInstances.tla, `CJoin`, `COffer` and
    /// `CSend`: an instance joins first, with a nonce whatever the binding, carrying nothing and
    /// asking for no hold, while what it transmits waits; it takes the incarnation the join is
    /// offered, confirms it with its next exchange, and makes every exchange under it with its
    /// low-water mark, the lowest number whose answer it has not, which passes a number once a
    /// `200` covered it. Red if `begin` carries before the join, names no incarnation or mark,
    /// or `carrying` holds the mark below what a `200` covered or above what it carries.
    #[test]
    fn an_instance_joins_takes_its_offer_and_carries_under_it_with_its_mark() {
        let mut core = ClientCore::new(instance());
        assert_eq!(core.step(Input::Started), [wait_ms(Lane::Poll, 0)]);
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [Effect::Ask(Lane::Poll, Task::Draw)],
            "a join carries a nonce"
        );
        let five = numbered(5);
        assert_eq!(
            core.step(transmitted(five.clone())),
            [wait_ms(Lane::Send, 0)]
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            NOTHING,
            "nothing is carried before the join"
        );
        assert_eq!(
            core.step(drawn(Lane::Poll, "j1")),
            [carry(Lane::Poll, join("j1", 0, None))]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, offer(7))),
            [
                counted(ExchangeOutcome::Ok),
                wait_ms(Lane::Send, 0),
                carry(Lane::Poll, under(7, 5, None, 500, &[])),
            ],
            "the mark is the lowest number waiting to be carried"
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [carry(Lane::Send, under(7, 5, None, 0, &five))]
        );
        assert_eq!(
            core.step(answered(Lane::Send, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Ready("cloud".to_string())),
            ]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, ok(None, &[]))),
            [
                counted(ExchangeOutcome::Ok),
                carry(Lane::Poll, under(7, 6, Some(EPOCH), 500, &[])),
            ],
            "a 200 covered 5: the mark passes it"
        );
    }

    /// docs/adr/0113, D4: a join repeated after its answer was lost carries the nonce of the first,
    /// so that the server offers the same incarnation. Red if `take_drawn` gives a repeated join
    /// the nonce drawn for it.
    #[test]
    fn a_join_repeated_carries_the_nonce_of_the_first() {
        let mut core = begun(instance());
        core.step(drawn(Lane::Poll, "j1"));
        assert_eq!(
            core.step(failed(Lane::Poll)),
            [
                counted(ExchangeOutcome::NoResponse),
                wait_ms(Lane::Poll, 250)
            ]
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [Effect::Ask(Lane::Poll, Task::Draw)]
        );
        assert_eq!(
            core.step(drawn(Lane::Poll, "j2")),
            [carry(Lane::Poll, join("j1", 0, None))]
        );
    }

    /// docs/adr/0113, D4, and docs/formal/OpenInstances.tla, `CFenced`: a fence of the incarnation
    /// the instance holds tells the host every envelope its server had not acknowledged, what
    /// exchanges carried and what waits alike, carries none of it again, and joins anew under a
    /// nonce of its own; the fence of the other lane's exchange under the same incarnation
    /// changes nothing more. Red if `take_fence` keeps the incarnation, hands what was carried
    /// back to be carried again, or tells a fence twice.
    #[test]
    fn a_fence_tells_what_was_not_acknowledged_and_the_instance_joins_anew() {
        let mut core = joined();
        let (five, six, seven) = (numbered(5), numbered(6), numbered(7));
        core.step(transmitted(five.clone()));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [carry(Lane::Send, under(7, 5, None, 0, &five))]
        );
        assert_eq!(core.step(transmitted(six.clone())), NOTHING);
        assert_eq!(
            core.step(answered(Lane::Send, status(412, &[]))),
            [
                fenced(),
                told(LinkEvent::Fenced(
                    "cloud".to_string(),
                    alloc::vec![five, six]
                )),
            ]
        );
        assert_eq!(
            core.step(answered(Lane::Poll, status(412, &[]))),
            [fenced(), Effect::Ask(Lane::Poll, Task::Draw)],
            "told once; the poll lane joins"
        );
        assert_eq!(
            core.step(drawn(Lane::Poll, "j2")),
            [carry(Lane::Poll, join("j2", 0, None))]
        );
        assert_eq!(
            core.step(transmitted(seven.clone())),
            [wait_ms(Lane::Send, 0)]
        );
        assert_eq!(core.step(Input::Woken(Lane::Send)), NOTHING);
        assert_eq!(
            core.step(answered(Lane::Poll, offer(8))),
            [
                counted(ExchangeOutcome::Ok),
                wait_ms(Lane::Send, 0),
                carry(Lane::Poll, under(8, 7, None, 500, &[])),
            ]
        );
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [carry(Lane::Send, under(8, 7, None, 0, &seven))],
            "only what the next incarnation's instance transmitted"
        );
    }

    // ── docs/adr/0117, D5: a membership the shell's store keeps ──

    /// An instance whose membership the shell's store keeps, which held `kept` when it started.
    fn kept_instance(kept: Kept) -> CoreSettings {
        CoreSettings {
            instance: true,
            kept: Some(kept),
            ..settings()
        }
    }

    fn kept(incarnation: Option<u64>, nonce: Option<&str>) -> Input {
        Input::Kept(
            Lane::Poll,
            Kept {
                incarnation,
                nonce: nonce.map(str::to_string),
                person: false,
            },
        )
    }

    /// docs/formal/BrowserNode.tla, `PNonce`, `PJoin` and `PTake`: a join asks the store to
    /// keep the nonce it drew and carries the one the store holds, which another page may have
    /// written first; its offer is kept by the store, and the lane goes on under the incarnation
    /// the store then holds. Red if `take_drawn` gives the join the nonce it drew, or
    /// `take_offer` takes the offer without the store.
    #[test]
    fn a_join_carries_the_nonce_the_store_keeps_and_goes_on_under_what_it_writes() {
        let mut core = begun(kept_instance(Kept::default()));
        assert_eq!(
            core.step(drawn(Lane::Poll, "j1")),
            [Effect::Ask(
                Lane::Poll,
                Task::Keep(Keep::Nonce("j1".to_string()))
            )]
        );
        assert_eq!(
            core.step(kept(None, Some("s1"))),
            [carry(Lane::Poll, join("s1", 0, None))],
            "the nonce another page kept first"
        );
        assert_eq!(
            core.step(answered(Lane::Poll, offer(7))),
            [
                counted(ExchangeOutcome::Ok),
                Effect::Ask(
                    Lane::Poll,
                    Task::Keep(Keep::Offer {
                        incarnation: 7,
                        nonce: "s1".to_string(),
                    })
                ),
            ]
        );
        assert_eq!(
            core.step(kept(Some(7), None)),
            [carry(Lane::Poll, under(7, 1, None, 500, &[]))]
        );
    }

    /// docs/adr/0117, D5: an offer the store did not write, since it waits on another join, is
    /// not taken, and the join is made again with the store's nonce; a join whose store holds an
    /// incarnation another page took is not made, and the lane goes on under that incarnation.
    /// Red if `take_kept` keeps an incarnation the store did not answer, or makes a join where
    /// the store holds one.
    #[test]
    fn an_instance_goes_on_under_what_the_store_holds_and_not_what_it_was_offered() {
        let mut core = begun(kept_instance(Kept::default()));
        core.step(drawn(Lane::Poll, "j1"));
        core.step(kept(None, Some("j1")));
        core.step(answered(Lane::Poll, offer(7)));
        assert_eq!(
            core.step(kept(None, Some("s2"))),
            [Effect::Ask(Lane::Poll, Task::Draw)],
            "the store waits on another join: the offer is not taken"
        );
        assert_eq!(
            core.step(drawn(Lane::Poll, "j2")),
            [Effect::Ask(
                Lane::Poll,
                Task::Keep(Keep::Nonce("j2".to_string()))
            )]
        );
        assert_eq!(
            core.step(kept(Some(9), None)),
            [carry(Lane::Poll, under(9, 1, None, 500, &[]))],
            "another page took 9: no join is made"
        );
    }

    /// docs/formal/BrowserNode.tla, `PLead` and `PFenced`: an instance starts under the
    /// incarnation its store holds; a fence of it tells what was not acknowledged and asks the
    /// store to let go of it, and the lane goes on under what the store holds then, an
    /// incarnation another page took among them, so that the fence of the other lane's exchange
    /// under the one that ended changes nothing more; its low-water mark starts at one, as the
    /// store numbers each incarnation's requests (`PTake`). Red if `ClientCore::new` reads no
    /// incarnation of the store, `take_fence` goes on without the store, or `take_kept` keeps
    /// the mark of the incarnation before.
    #[test]
    fn a_fence_lets_go_of_the_stores_incarnation_and_the_lanes_go_on_under_what_it_holds() {
        let mut core = ClientCore::new(kept_instance(Kept {
            incarnation: Some(7),
            nonce: None,
            person: false,
        }));
        core.step(Input::Started);
        assert_eq!(
            core.step(Input::Woken(Lane::Poll)),
            [carry(Lane::Poll, under(7, 1, None, 500, &[]))],
            "the incarnation the store held"
        );
        let five = numbered(5);
        core.step(transmitted(five.clone()));
        assert_eq!(
            core.step(Input::Woken(Lane::Send)),
            [carry(Lane::Send, under(7, 5, None, 0, &five))]
        );
        assert_eq!(
            core.step(answered(Lane::Send, status(412, &[]))),
            [
                fenced(),
                told(LinkEvent::Fenced("cloud".to_string(), alloc::vec![five])),
                Effect::Ask(Lane::Send, Task::Keep(Keep::Fenced(7))),
            ]
        );
        assert_eq!(
            core.step(Input::Kept(
                Lane::Send,
                Kept {
                    incarnation: Some(8),
                    nonce: None,
                    person: false,
                }
            )),
            NOTHING,
            "nothing waits to be carried"
        );
        assert_eq!(
            core.step(answered(Lane::Poll, status(412, &[]))),
            [fenced(), carry(Lane::Poll, under(8, 1, None, 500, &[]))],
            "the poll goes on under the incarnation another page took, whose numbers start at one"
        );
    }

    /// A client that stopped while the store answers a change of its membership ends the lane
    /// once it answers. Red if `take_kept` goes on after a stop.
    #[test]
    fn a_lane_waiting_on_the_store_ends_once_it_answers_after_a_stop() {
        let mut core = begun(kept_instance(Kept::default()));
        core.step(drawn(Lane::Poll, "j1"));
        assert_eq!(
            core.step(Input::Stop),
            [
                told(LinkEvent::Lost(
                    "cloud".to_string(),
                    "the HTTPS client stopped".to_string()
                )),
                Effect::Ask(Lane::Send, Task::Stop),
            ]
        );
        assert_eq!(
            core.step(kept(None, Some("j1"))),
            [Effect::Ask(Lane::Poll, Task::Stop)]
        );
    }

    /// docs/adr/0113, D4 and SCE_MESH.md section 22.9: under `verify:` a join's offer is taken
    /// only signed for the join, and a fence that does not verify proves nothing: it is told as
    /// row 19 once, and the incarnation stands. Red if `take_fence` reads a fence before it
    /// verifies it.
    #[test]
    fn a_fence_that_does_not_verify_ends_nothing() {
        let mut core = begun(CoreSettings {
            verify: Some(alloc::vec![TrustedKey {
                id: "server-2026".to_string(),
                public_key: KeyPair::from_seed(&[3u8; 32]).public_key(),
            }]),
            ..instance()
        });
        core.step(drawn(Lane::Poll, "j1"));
        let answered_join = Answered {
            method: RequestMethod::Post,
            target_uri: URL.to_string(),
            ack: "0".to_string(),
            nonce: "j1".to_string(),
            content_digest: None,
            if_match: None,
        };
        let mut headers = alloc::vec![
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(&[])),
            (ETAG_HEADER.to_string(), entity_tag(7)),
        ];
        let signature = signer()
            .sign_answer(200, &headers, &answered_join)
            .expect("an offer is signed");
        headers.extend(signature);
        let offered = HttpsResponse {
            status: 200,
            headers,
            body: Vec::new(),
        };
        assert_eq!(
            core.step(answered(Lane::Poll, offered)),
            [
                counted(ExchangeOutcome::Ok),
                Effect::Ask(Lane::Poll, Task::Draw)
            ]
        );
        let asked = carried(&core.step(drawn(Lane::Poll, "n2")));
        assert_eq!(
            field_value(&asked.headers, IF_MATCH_HEADER),
            Some(entity_tag(7))
        );
        let effects = core.step(answered(Lane::Poll, status(412, &[])));
        assert!(
            matches!(
                effects.as_slice(),
                [
                    _,
                    Effect::Tell(LinkEvent::Unauthenticated(..)),
                    Effect::Ask(Lane::Poll, Task::Wake(_))
                ]
            ),
            "{effects:?}"
        );
        core.step(Input::Woken(Lane::Poll));
        let again = carried(&core.step(drawn(Lane::Poll, "n3")));
        assert_eq!(
            field_value(&again.headers, IF_MATCH_HEADER),
            Some(entity_tag(7)),
            "the incarnation stands"
        );
    }
    /// The tests above that drive the core by its steps alone, each a scenario of the trace corpus
    /// (docs/adr/0181, D7). One that reads what the core holds between steps
    /// (`take`, `at`) drives no step and is none of them.
    const SCENARIOS: [(&str, fn()); 42] = [
        (
            "a_poll_is_held_and_the_next_acknowledges_what_it_brought",
            a_poll_is_held_and_the_next_acknowledges_what_it_brought,
        ),
        (
            "a_send_carries_what_the_outbox_holds_up_to_its_bound",
            a_send_carries_what_the_outbox_holds_up_to_its_bound,
        ),
        (
            "a_shed_exchange_goes_again_in_order_after_the_wait_it_is_asked",
            a_shed_exchange_goes_again_in_order_after_the_wait_it_is_asked,
        ),
        (
            "a_request_past_its_deadline_is_withdrawn_and_carried_no_more",
            a_request_past_its_deadline_is_withdrawn_and_carried_no_more,
        ),
        (
            "a_lane_that_read_the_moment_rests_ends_or_goes_on",
            a_lane_that_read_the_moment_rests_ends_or_goes_on,
        ),
        (
            "what_a_server_left_out_goes_again_after_its_wait_and_holds_up_nothing",
            what_a_server_left_out_goes_again_after_its_wait_and_holds_up_nothing,
        ),
        (
            "the_wait_for_what_was_left_out_is_no_longer_than_asked",
            the_wait_for_what_was_left_out_is_no_longer_than_asked,
        ),
        (
            "what_was_left_out_ends_at_its_deadline_and_at_a_stop",
            what_was_left_out_ends_at_its_deadline_and_at_a_stop,
        ),
        (
            "an_answer_that_names_what_was_not_carried_takes_nothing_in",
            an_answer_that_names_what_was_not_carried_takes_nothing_in,
        ),
        (
            "an_instances_mark_stands_at_what_its_server_left_out",
            an_instances_mark_stands_at_what_its_server_left_out,
        ),
        (
            "a_client_that_signs_draws_once_for_an_exchange_it_read_the_moment_for",
            a_client_that_signs_draws_once_for_an_exchange_it_read_the_moment_for,
        ),
        (
            "an_instances_mark_passes_a_request_withdrawn_past_its_deadline",
            an_instances_mark_passes_a_request_withdrawn_past_its_deadline,
        ),
        (
            "an_envelope_is_handed_back_with_the_attempts_it_was_transmitted_with",
            an_envelope_is_handed_back_with_the_attempts_it_was_transmitted_with,
        ),
        (
            "a_lanes_backoff_grows_with_its_failures_and_starts_over_at_a_200",
            a_lanes_backoff_grows_with_its_failures_and_starts_over_at_a_200,
        ),
        (
            "a_backoff_with_jitter_is_spread_by_the_shell",
            a_backoff_with_jitter_is_spread_by_the_shell,
        ),
        (
            "a_200_that_does_not_verify_is_taken_nothing_of_and_told_once_per_edge",
            a_200_that_does_not_verify_is_taken_nothing_of_and_told_once_per_edge,
        ),
        (
            "a_request_is_drawn_for_and_signed_before_it_is_carried",
            a_request_is_drawn_for_and_signed_before_it_is_carried,
        ),
        (
            "a_failure_to_draw_or_to_sign_is_a_failure_at_the_transport",
            a_failure_to_draw_or_to_sign_is_a_failure_at_the_transport,
        ),
        (
            "a_link_is_interrupted_once_per_edge_and_only_by_the_transport",
            a_link_is_interrupted_once_per_edge_and_only_by_the_transport,
        ),
        (
            "a_durable_client_acknowledges_only_what_a_checkpoint_holds",
            a_durable_client_acknowledges_only_what_a_checkpoint_holds,
        ),
        (
            "a_client_that_is_not_durable_acknowledges_what_it_handed_on",
            a_client_that_is_not_durable_acknowledges_what_it_handed_on,
        ),
        (
            "a_stop_hands_back_the_outbox_and_tells_the_server_lost_once",
            a_stop_hands_back_the_outbox_and_tells_the_server_lost_once,
        ),
        (
            "an_answer_after_a_stop_is_taken_nothing_of",
            an_answer_after_a_stop_is_taken_nothing_of,
        ),
        (
            "a_request_being_made_at_a_stop_is_carried_and_is_the_last",
            a_request_being_made_at_a_stop_is_carried_and_is_the_last,
        ),
        (
            "an_input_no_lane_waits_for_moves_nothing",
            an_input_no_lane_waits_for_moves_nothing,
        ),
        (
            "the_same_inputs_give_the_same_effects",
            the_same_inputs_give_the_same_effects,
        ),
        (
            "a_refusal_for_freshness_is_signed_again_at_once_with_the_value_it_gives",
            a_refusal_for_freshness_is_signed_again_at_once_with_the_value_it_gives,
        ),
        (
            "a_refusal_for_freshness_is_taken_only_when_it_verifies",
            a_refusal_for_freshness_is_taken_only_when_it_verifies,
        ),
        (
            "an_instance_joins_takes_its_offer_and_carries_under_it_with_its_mark",
            an_instance_joins_takes_its_offer_and_carries_under_it_with_its_mark,
        ),
        (
            "a_join_repeated_carries_the_nonce_of_the_first",
            a_join_repeated_carries_the_nonce_of_the_first,
        ),
        (
            "a_fence_tells_what_was_not_acknowledged_and_the_instance_joins_anew",
            a_fence_tells_what_was_not_acknowledged_and_the_instance_joins_anew,
        ),
        (
            "a_fence_that_does_not_verify_ends_nothing",
            a_fence_that_does_not_verify_ends_nothing,
        ),
        (
            "a_body_too_large_goes_again_one_envelope_to_an_exchange",
            a_body_too_large_goes_again_one_envelope_to_an_exchange,
        ),
        (
            "a_final_status_refuses_what_was_carried_with_its_attempts",
            a_final_status_refuses_what_was_carried_with_its_attempts,
        ),
        (
            "a_refused_credential_goes_again_once_counted_and_then_is_refused",
            a_refused_credential_goes_again_once_counted_and_then_is_refused,
        ),
        (
            "an_instance_that_needs_a_person_joins_when_its_host_asks",
            person::an_instance_that_needs_a_person_joins_when_its_host_asks,
        ),
        (
            "each_answer_to_a_proof_is_told_and_only_the_server_says_what_became_of_it",
            person::each_answer_to_a_proof_is_told_and_only_the_server_says_what_became_of_it,
        ),
        (
            "a_confirmation_over_a_person_ends_them_after_what_waited_was_carried",
            person::a_confirmation_over_a_person_ends_them_after_what_waited_was_carried,
        ),
        (
            "what_a_server_left_out_holds_no_proof_up",
            person::what_a_server_left_out_holds_no_proof_up,
        ),
        (
            "a_lane_that_is_broken_holds_no_proof_up",
            person::a_lane_that_is_broken_holds_no_proof_up,
        ),
        (
            "an_instance_whose_person_is_over_joins_for_nobody_by_itself",
            person::an_instance_whose_person_is_over_joins_for_nobody_by_itself,
        ),
        (
            "a_leave_gives_up_each_incarnation_once_and_outlives_a_stop",
            person::a_leave_gives_up_each_incarnation_once_and_outlives_a_stop,
        ),
    ];

    /// The record of the value `board` the tests subscribe to: one unsigned field `id`.
    const BOARD_RECORD: &str = r#"{"record":[["id",false,{"uint":32},null]]}"#;

    /// A client whose binding lists the value `board` of the server's one session.
    fn subscribing() -> CoreSettings {
        CoreSettings {
            subscribed: alloc::vec![Subscribable {
                value: "board".to_string(),
                record: BOARD_RECORD.to_string(),
            }],
            ..settings()
        }
    }

    /// `values` as the server writes them after a mailbox: each an envelope from `cloud` in a
    /// link frame for the group.
    fn value_body(values: &[Value]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|value| {
                frame::frame(&value.envelope("cloud", None).expect("an envelope"), None)
                    .expect("a frame")
            })
            .collect()
    }

    /// The value envelopes a body carries.
    fn values_in(body: &[u8]) -> Vec<Value> {
        split_sequence(body)
            .iter()
            .filter_map(|message| value_of(message))
            .map(|value| value.expect("a value that decodes"))
            .collect()
    }

    fn named(cursor: Cursor) -> Value {
        Value::Subscribe(crate::values::wire::Subscribe {
            number: 1,
            asked: Some(crate::values::wire::Asked {
                value: "board".to_string(),
                session_key: None,
                cursor,
            }),
        })
    }

    /// docs/adr/0152, D3, D6 and D7: a subscribe wakes the send lane, and every request after it
    /// names the subscription with the cursor held; a reset's last page and its unit tell the
    /// machine the value, whole, read under its record, once; a first page answering a request
    /// that named another cursor is dropped. Red if `begin` leaves the subscribes out of a
    /// request, if `take_values` is not called on a `200`, or if a value envelope is numbered
    /// as the mailbox's.
    #[test]
    fn a_subscription_is_named_by_every_request_and_its_value_told_once_taken() {
        use crate::values::wire::{Change, Move, Reset, Row};

        let mut core = ready(subscribing());
        let mut subscribed = Holding::new();
        subscribed.subscribe("board", None);
        assert_eq!(
            core.step(Input::Subscribe {
                value: "board".to_string(),
                session_key: None,
                ends: false,
            }),
            [
                told(LinkEvent::ValuesHeld("cloud".to_string(), subscribed)),
                wait_ms(Lane::Send, 0),
            ]
        );
        let request = carried(&core.step(Input::Woken(Lane::Send)));
        assert_eq!(values_in(&request.body), [named(Cursor::Nothing)]);
        let row = record_cbor::encode(r#"{"id":5}"#, BOARD_RECORD).expect("a record");
        let reset = |first: u64, last: bool| {
            Value::Reset(Reset {
                number: 1,
                generation: [3; 16],
                version: first,
                first,
                after: None,
                through: Some(ONE_ROW.to_vec()),
                rows: alloc::vec![Row {
                    key: ONE_ROW.to_vec(),
                    bytes: row.clone(),
                }],
                last,
            })
        };
        let unit = Value::Change(Change {
            version: 4,
            moves: alloc::vec![Move {
                number: 1,
                from: 4,
                rows: Vec::new(),
                removed: Vec::new(),
            }],
        });
        let effects = core.step(answered(
            Lane::Send,
            ok(None, &value_body(&[reset(4, true), unit.clone()])),
        ));
        assert_eq!(
            effects,
            [
                counted(ExchangeOutcome::Ok),
                told(LinkEvent::Notified(
                    "cloud".to_string(),
                    "board".to_string(),
                    r#"{"id":5}"#.to_string(),
                )),
                told(LinkEvent::ValuesHeld(
                    "cloud".to_string(),
                    core.values.clone()
                )),
            ]
        );
        // The poll in flight was sent before the subscribe, and named no cursor: what answers it
        // is of no read the client holds.
        let effects = core.step(answered(
            Lane::Poll,
            ok(None, &value_body(&[reset(9, true), unit])),
        ));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::Tell(LinkEvent::Notified(..)))),
            "{effects:?}"
        );
        assert_eq!(
            values_in(&carried(&effects).body),
            [named(Cursor::Whole {
                generation: [3; 16],
                version: 4,
            })]
        );
    }

    /// docs/adr/0152, D4 and D6: the value envelopes after a mailbox are numbered by nothing, so
    /// the mailbox before them is taken as it is numbered; an end the client did not ask for is
    /// told with its reason; and an end asked for names the number alone until it arrives. Red if
    /// `take_mailbox` counts the value envelopes, or an unasked end is not told.
    #[test]
    fn an_end_not_asked_for_is_told_after_the_mailbox_it_follows() {
        use crate::values::wire::{End, ValueEndReason};

        let mut core = ready(subscribing());
        core.step(Input::Subscribe {
            value: "board".to_string(),
            session_key: None,
            ends: false,
        });
        carried(&core.step(Input::Woken(Lane::Send)));
        let ended = Value::End(End {
            number: 1,
            reason: ValueEndReason::NotInAudience,
        });
        let mut body = alloc::vec![0x01];
        body.extend(value_body(&[ended]));
        let effects = core.step(answered(Lane::Send, ok(Some(1), &body)));
        assert!(core.values.is_empty(), "an ended subscription is held");
        assert_eq!(
            effects,
            [
                counted(ExchangeOutcome::Ok),
                arrived(&[0x01]),
                told(LinkEvent::Unsubscribed(
                    "cloud".to_string(),
                    "board".to_string(),
                    ValueEndReason::NotInAudience.declared_name().to_string(),
                )),
                told(LinkEvent::ValuesHeld(
                    "cloud".to_string(),
                    core.values.clone()
                )),
            ]
        );
        assert_eq!(core.received().number, 1, "the value envelope was numbered");

        core.step(Input::Subscribe {
            value: "board".to_string(),
            session_key: None,
            ends: false,
        });
        carried(&core.step(Input::Woken(Lane::Send)));
        core.step(answered(Lane::Send, ok(None, &[])));
        core.step(Input::Subscribe {
            value: "board".to_string(),
            session_key: None,
            ends: true,
        });
        let request = carried(&core.step(Input::Woken(Lane::Send)));
        assert_eq!(
            values_in(&request.body),
            [Value::Subscribe(crate::values::wire::Subscribe {
                number: 2,
                asked: None,
            })]
        );
    }

    /// docs/adr/0152, D7: the answers of the client's two lanes, each to a request that named the
    /// cursor held when it left, arrive in either order and may carry the same change twice. A
    /// unit is taken only from the version held, so the value is told once for each version it
    /// moves to, never one put together from two answers, and the next request names the cursor
    /// the client holds, from which what it missed is owed. No answer reaches the client twice or
    /// for another request over the wire: its signature covers the request (D3), so the two lanes
    /// are where answers cross. Red if `takes_move` takes a unit whose `from` is not the version
    /// held, or `begin` names a cursor other than the one held.
    #[test]
    fn answers_of_the_two_lanes_in_either_order_tell_each_version_once() {
        use crate::values::wire::{Change, Move, Reset, Row};

        let text = |id: u32| alloc::format!(r#"{{"id":{id}}}"#);
        let row = |id: u32| Row {
            key: ONE_ROW.to_vec(),
            bytes: record_cbor::encode(&text(id), BOARD_RECORD).expect("a record"),
        };
        let unit = |from: u64, version: u64, rows: Vec<Row>| {
            Value::Change(Change {
                version,
                moves: alloc::vec![Move {
                    number: 1,
                    from,
                    rows,
                    removed: Vec::new(),
                }],
            })
        };
        let told_of = |effects: &[Effect]| -> Vec<String> {
            effects
                .iter()
                .filter_map(|effect| match effect {
                    Effect::Tell(LinkEvent::Notified(_, value, data)) => {
                        assert_eq!(value, "board");
                        Some(data.clone())
                    }
                    _ => None,
                })
                .collect()
        };
        let whole = |version: u64| {
            named(Cursor::Whole {
                generation: [3; 16],
                version,
            })
        };
        // The send lane carries an envelope the machine sent, and the subscriptions after it.
        let send = |core: &mut ClientCore| -> HttpsRequest {
            let effects = core.step(transmitted(alloc::vec![0x01]));
            if effects
                .iter()
                .any(|effect| matches!(effect, Effect::Ask(_, Task::Carry(_))))
            {
                carried(&effects)
            } else {
                carried(&core.step(Input::Woken(Lane::Send)))
            }
        };

        let mut core = ready(subscribing());
        core.step(Input::Subscribe {
            value: "board".to_string(),
            session_key: None,
            ends: false,
        });
        carried(&core.step(Input::Woken(Lane::Send)));
        let reset = Value::Reset(Reset {
            number: 1,
            generation: [3; 16],
            version: 4,
            first: 4,
            after: None,
            through: Some(ONE_ROW.to_vec()),
            rows: alloc::vec![row(4)],
            last: true,
        });
        let effects = core.step(answered(
            Lane::Send,
            ok(None, &value_body(&[reset, unit(4, 4, Vec::new())])),
        ));
        assert_eq!(told_of(&effects), [text(4)]);
        // The poll sent before the subscribe is answered, and the next names the version held.
        let poll = carried(&core.step(answered(Lane::Poll, ok(None, &[]))));
        assert_eq!(values_in(&poll.body), [whole(4)]);
        let sent = send(&mut core);
        assert_eq!(values_in(&sent.body), [whole(4)]);

        // The later answer arrives first: the change to 6 is told; the earlier one, to 5, after
        // it, moves from a version the client no longer holds and is dropped.
        let effects = core.step(answered(
            Lane::Send,
            ok(None, &value_body(&[unit(4, 6, alloc::vec![row(6)])])),
        ));
        assert_eq!(told_of(&effects), [text(6)]);
        let effects = core.step(answered(
            Lane::Poll,
            ok(None, &value_body(&[unit(4, 5, alloc::vec![row(5)])])),
        ));
        assert_eq!(told_of(&effects), Vec::<String>::new());
        assert_eq!(values_in(&carried(&effects).body), [whole(6)]);

        // The earlier answer arrives first: the change to 7 is told; the later one, from 6 to 8,
        // is dropped, and the next request names 7, whose answer brings 8, told once.
        let sent = send(&mut core);
        assert_eq!(values_in(&sent.body), [whole(6)]);
        let effects = core.step(answered(
            Lane::Poll,
            ok(None, &value_body(&[unit(6, 7, alloc::vec![row(7)])])),
        ));
        assert_eq!(told_of(&effects), [text(7)]);
        let poll = carried(&effects);
        assert_eq!(values_in(&poll.body), [whole(7)]);
        let effects = core.step(answered(
            Lane::Send,
            ok(None, &value_body(&[unit(6, 8, alloc::vec![row(8)])])),
        ));
        assert_eq!(told_of(&effects), Vec::<String>::new());
        let effects = core.step(answered(
            Lane::Poll,
            ok(None, &value_body(&[unit(7, 8, alloc::vec![row(8)])])),
        ));
        assert_eq!(told_of(&effects), [text(8)]);
        // The same change again, as a repeat of the answer before, tells nothing.
        let effects = core.step(answered(
            Lane::Poll,
            ok(None, &value_body(&[unit(7, 8, alloc::vec![row(8)])])),
        ));
        assert_eq!(told_of(&effects), Vec::<String>::new());
    }

    /// docs/adr/0152, D7: a client given what it held when its host last kept it names those
    /// subscriptions and their cursors from its first poll, so that it is owed the change since
    /// them and not a reset, and a repeat of what it took before is told to nothing. Red if
    /// `ClientCore::new` starts from an empty holding in place of `CoreSettings::values`.
    #[test]
    fn a_client_started_again_names_the_cursors_it_held() {
        use crate::values::wire::{Change, Move};

        let held = Holding::restored(concat!(
            r#"{"next":"2","held":[{"number":"1","value":"board","session":null,"#,
            r#""cursor":{"generation":"03030303030303030303030303030303","version":"4"},"#,
            r#""rows":[],"pending":false,"ending":false}]}"#,
        ))
        .expect("a holding");
        let mut core = ClientCore::new(CoreSettings {
            values: held.clone(),
            ..subscribing()
        });
        core.step(Input::Started);
        let request = carried(&core.step(Input::Woken(Lane::Poll)));
        assert_eq!(
            values_in(&request.body),
            [named(Cursor::Whole {
                generation: [3; 16],
                version: 4,
            })]
        );
        let repeat = Value::Change(Change {
            version: 4,
            moves: alloc::vec![Move {
                number: 1,
                from: 3,
                rows: Vec::new(),
                removed: Vec::new(),
            }],
        });
        let effects = core.step(answered(Lane::Poll, ok(None, &value_body(&[repeat]))));
        assert!(
            !effects.iter().any(|effect| matches!(
                effect,
                Effect::Tell(LinkEvent::Notified(..) | LinkEvent::ValuesHeld(..))
            )),
            "{effects:?}"
        );
        assert_eq!(core.values, held);
    }

    /// `tests/mesh_corpora/https_client_core_corpus.json` holds the runs of every scenario as the core
    /// takes them now, which the C++ core is held to (tests/mesh/HttpsClientCoreCorpusTest.cpp).
    /// Red when a step of the core changes and the file is not written again; under
    /// `UPDATE_GOLDEN` it writes the file.
    #[test]
    fn the_trace_corpus_is_what_these_tests_drive_the_core_through() {
        super::super::client_core_trace::check(&SCENARIOS);
    }
}
