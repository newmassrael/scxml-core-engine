// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The half of the HTTPS binding's browser shell that runs in the page's WebAssembly module
//! (docs/adr/0117, D2). The other half is the page's script (`backends/rust/browser-node/js`),
//! which carries an exchange with `fetch`, signs with a key of the Web Cryptography API, keeps
//! what the node accepted in IndexedDB, waits with the page's timers and holds the node's Web
//! Lock. Neither half decides anything of the binding: every decision is the client core's, the
//! one the native shell of the module `client` steps, so the browser is held to the same rules
//! by being the same code.
//!
//! [`BrowserClient`] holds the core. The script gives it what happened through one method per
//! input and carries out the effects each answers, a JSON array of objects, in their order:
//!
//! * `{"count": "<label>"}`: an exchange, by the status its server answered (docs/adr/0109,
//!   D16), as the label of `ExchangeOutcome`.
//! * `{"tell": "ready" | "restarted", "peer"}`, `{"tell": "lost" | "interrupted" |
//!   "unauthenticated", "peer", "words"}`, `{"tell": "arrived" | "unsent" | "expired", "peer",
//!   "envelope"}`, `{"tell": "refused", "peer", "envelope", "status"}`, `{"tell": "carried" | "fenced",
//!   "peer", "envelopes"}`, `{"tell": "notified", "peer", "value", "data"}` (the value as JSON
//!   text, read under the record its settings give it) and `{"tell": "unsubscribed", "peer",
//!   "value", "words"}`: a [`LinkEvent`], each envelope in standard base64.
//! * `{"tell": "person_needed" | "provider_away", "peer"}`, `{"tell": "offered", "peer", "nonce",
//!   "incarnation", "challenge"}`, `{"tell": "signed_in" | "proof_refused" | "not_fresh" |
//!   "offer_ended", "peer", "incarnation"}` and `{"tell": "person_ended", "peer", "by"}`: a
//!   [`PersonEvent`] (docs/adr/0117, the amendment of 2026-12-27), each incarnation the text of its
//!   digits. The page keeps the trip of an offer in its store and brings the proof
//!   ([`BrowserClient::prove`]).
//! * `{"tell": "held", "peer", "held"}`: what the client holds of its subscriptions now, as text
//!   (docs/adr/0152, D7), which the page keeps under the incarnation in one write with the values
//!   told before it, and gives back as the settings' `values` when it starts the client again.
//! * `{"ask": "draw", "lane", "bytes"}`: draw that many random bytes and read the moment, then
//!   [`BrowserClient::drawn`].
//! * `{"ask": "sign", "lane", "base"}`: sign the base (standard base64 of its bytes) with the
//!   node's Ed25519 key, then [`BrowserClient::signed`] with the 64 bytes of the signature. The
//!   base is RFC 9421's, made here by the profile's own code (`signature::RequestKey`), so the
//!   key never leaves the platform and nothing of the profile is written in the script.
//! * `{"ask": "carry", "lane", "method", "url", "headers", "body", "timeout_ms"}`: send `body`
//!   (standard base64) to `url` by `method` with `headers` (pairs of a name and a value), then
//!   [`BrowserClient::answered`] with what the server answered, or [`BrowserClient::failed`]
//!   when no response came within `timeout_ms`. One of `DELETE` is a leave, which is to outlive the
//!   page.
//! * `{"ask": "within", "lane", "ms"}`: the exchange the lane carries takes no longer than that from
//!   now, unless its own bound comes first.
//! * `{"ask": "wake", "lane", "ms"}` or `{"ask": "wake", "lane", "until_ms"}`: wait that long, or
//!   until that moment since the Unix epoch, then [`BrowserClient::woken`]; in place of a wait the
//!   lane still has.
//! * `{"ask": "stop", "lane"}`: the lane is over; a wait it has is not waited out.
//! * `{"ask": "keep", "lane", "keep": "nonce", "nonce"}`, `{"ask": "keep", "lane", "keep":
//!   "offer", "incarnation", "nonce"}` and `{"ask": "keep", "lane", "keep": "fenced" | "confirmed",
//!   "incarnation"}`: change the instance's membership in one transaction of the store
//!   (docs/adr/0117, D5), each incarnation the text of its digits: keep the nonce of a join where
//!   the store holds neither an incarnation nor a nonce; keep the incarnation the join of the
//!   nonce was offered where the store holds none and waits on that nonce, what was accepted
//!   while it held none then accepted under it; let go of the incarnation its server fenced where
//!   the store holds it, deleting in the same transaction what was kept under it (D6); keep the
//!   incarnation a proof of a person confirmed where the store's trip is of it, in place of the one
//!   before and of what was kept under that one. Then [`BrowserClient::kept`] with what the store holds after it.
//!
//! What the script owes the core is what the native shell owes it (`client_core`): one input at a
//! time, each lane's tasks one at a time in the order asked, and the input each names.
//!
//! The store of an instance accepts a request only while it holds an incarnation, and numbers it
//! within that incarnation from one in the transaction that accepts it ([`numbered`] writes the
//! number into the envelope): docs/formal/BrowserNode.tla's `PAccept` and `PTake`.
//!
//! A browser node's binding is `receipt: durable`: what the page accepted is kept in its store
//! until its server's `200` says a durable checkpoint holds it (`{"tell": "carried"}`,
//! docs/adr/0109, D10), which is the promise of docs/adr/0117, D6. Its credential is the `key`
//! authenticator's (D3), and its server is of the origin that served the page (D9); settings of
//! any other kind are refused when the client is made.

use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use core::time::Duration;

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::{PUBLIC_KEY_BYTES, SIGNATURE_BYTES};
use sce_rust_crypto::random::RandomSource;

use super::client::{base_is_allowed, exchange_url, ClientSettings};
use super::client_core::{
    ClientCore, CoreSettings, Drawn, Effect, Input, Keep, Kept, Lane, PersonSettings, Received,
    Subscribable, Task, Transmission, Wait,
};
use super::principal::PersonProof;
use super::signature::{
    draw_nonce, normalize_target_uri, RequestKey, UnsignedRequest, NONCE_BYTES,
};
use super::{
    is_path_segment, Credential, EndedBy, HttpsFailure, HttpsResponse, LinkEvent, PersonEvent,
};
use crate::frame;
use crate::generated::envelope::Envelope;
use crate::inbound::sequenced;
use crate::outbound::Attempts;
use crate::peers::is_instance_id;
use crate::reconnect::Backoff;
use crate::values::holding::Holding;
use sce_forge_runtime::codec::SceCursor;

mod blobs;

pub use blobs::BrowserTransfer;

/// Why a browser client was not made, or an input was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserError {
    /// The settings are not JSON of the shape [`BrowserClient::start`] reads; the words say what.
    Settings(String),
    /// The machine name is not a path segment as it stands (SCE_MESH.md section 22.1).
    NotAPathSegment(String),
    /// The instance id is not 1 to 64 characters of `A-Z a-z 0-9 . _ -` (docs/adr/0113, D1).
    NotAnInstanceId(String),
    /// The base is not an `https://` URL, or an `http://` one for a loopback host, or carries a
    /// query or a fragment.
    BadBase(String),
    /// The base is not of the origin that served the page (docs/adr/0117, D9).
    OtherOrigin { base: String, origin: String },
    /// The binding is not `receipt: durable`, so what the page accepted could not be kept until
    /// its server holds it (docs/adr/0117, D6).
    NotDurable,
    /// The seed of the spread of a backoff is not 32 bytes.
    Seed,
    /// An input names no lane, or is not of the shape its method reads; the words say what.
    Input(String),
}

impl fmt::Display for BrowserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrowserError::Settings(words) => write!(f, "the settings are refused: {words}"),
            BrowserError::NotAPathSegment(own) => {
                write!(f, "the machine name {own:?} is not a path segment")
            }
            BrowserError::NotAnInstanceId(instance) => write!(
                f,
                "the instance id {instance:?} is not 1 to 64 characters of A-Z a-z 0-9 . _ -"
            ),
            BrowserError::BadBase(base) => write!(
                f,
                "the base {base:?} is not https://, or http:// of a loopback host, without query or fragment"
            ),
            BrowserError::OtherOrigin { base, origin } => write!(
                f,
                "the base {base:?} is not of the origin {origin:?} that served the page"
            ),
            BrowserError::NotDurable => f.write_str(
                "a browser node keeps what it accepted until its server holds it: its binding is receipt: durable",
            ),
            BrowserError::Seed => f.write_str("the seed is not 32 bytes"),
            BrowserError::Input(words) => write!(f, "the input is refused: {words}"),
        }
    }
}

/// The client core of a browser node, and what of a lane's request waits for the page's key.
pub struct BrowserClient {
    core: ClientCore,
    key: RequestKey,
    /// This machine's name: a node forwards nothing, so it takes the envelope of a frame only when
    /// the frame names no member or names it (SCE_MESH.md section 22.2).
    own: String,
    /// The server machine's name: the peer of an envelope handed back before the core took it.
    server: String,
    /// The request each lane asked the page to sign, by `lane_index`, until it is signed.
    signing: [Option<UnsignedRequest>; 2],
    /// What the spread of a backoff is drawn from: the seed the page drew, and how many draws
    /// were made of it.
    seed: [u8; 32],
    draws: u64,
}

/// Random bytes the page drew, handed to the profile's nonce as a source that gives exactly them.
struct Given<'a>(&'a [u8]);

impl RandomSource for Given<'_> {
    fn fill(&mut self, out: &mut [u8]) -> bool {
        if self.0.len() != out.len() {
            return false;
        }
        out.copy_from_slice(self.0);
        true
    }
}

impl BrowserClient {
    /// A client with `settings`, a JSON object:
    ///
    /// * `origin`: the origin that served the page (`location.origin`), which `base` must be of;
    /// * `base`, `own`, `server`: the server's base, this machine's name and the server
    ///   machine's, as [`ClientSettings`] has them;
    /// * `public_key`: the node's Ed25519 public key, 32 bytes in base64url without padding;
    /// * `durable`: `true`, the binding's `receipt: durable`;
    /// * optionally `hold_ms`, `exchange_timeout_ms`, `max_body_bytes`, `backoff` (an object of
    ///   `initial_ms`, `max_ms`, `factor` and `jitter`) and `verify` (an array of objects of
    ///   `id` and `public_key`, the keys of the trust set `verify:` names), each as
    ///   [`ClientSettings::new`] defaults it when absent;
    /// * optionally `instance`, the instance id the page gives when the node is an instance of
    ///   the open machine `own` (docs/adr/0113, D1), which posts under the pair and joins, and
    ///   then `kept`, an object of `incarnation` (the text of its digits) and `nonce`, each
    ///   `null` for none, and of `person`, whether a proof of a person confirmed the incarnation,
    ///   `false` when absent: what the page's store held of the membership when the page took the
    ///   node's lock (docs/adr/0117, D5);
    /// * optionally, of an instance, `person`, `"required"` where every instance of its machine acts
    ///   for a person and `"accepted"` where one may act for nobody (the deployment's
    ///   `members.person.proof`); `null` or absent for a machine whose server keeps no people;
    /// * optionally, of an instance, `subscribed`, the values of the server it may subscribe to,
    ///   each an object of `value` and `record`, the description of the record of
    ///   `field.notify.<value>` its data is read under; and `values`, the text of the last
    ///   `{"tell": "held"}` the page's store kept under the incarnation it holds, or `null`
    ///   (docs/adr/0152, D6 and D7).
    ///
    /// `seed` is 32 random bytes the page drew, which the spread of each backoff is drawn from.
    /// The client asks nothing until [`Self::started`].
    pub fn start(settings: &str, seed: &[u8]) -> Result<BrowserClient, BrowserError> {
        let seed: [u8; 32] = seed.try_into().map_err(|_| BrowserError::Seed)?;
        let (core, key, own) = read_settings(settings)?;
        let server = core.server.clone();
        Ok(BrowserClient {
            core: ClientCore::new(core),
            key,
            own,
            server,
            signing: [None, None],
            seed,
            draws: 0,
        })
    }

    /// The `keyid` the node's requests are signed under: the thumbprint of its public key.
    pub fn key_id(&self) -> String {
        self.key.key_id().to_string()
    }

    /// The last value of the freshness step the server gave, which a transfer of a blob signs
    /// ([`BrowserTransfer::begin`]).
    pub fn fresh(&self) -> Option<String> {
        self.core.blobs_by().1.fresh
    }

    /// The page carries out what it is asked from now on: the first poll is made at once.
    pub fn started(&mut self) -> String {
        self.run(Input::Started)
    }

    /// The node gives the server `envelope`, which its store holds already, in a link frame for
    /// the group the server realises (SCE_MESH.md section 22.2). One larger than a frame holds is
    /// handed back unsent at once. The node's binding is durable (section 10.11): its store sends
    /// again what was not acknowledged, and no retry policy counts attempts of it, so every
    /// envelope is given as one never tried.
    pub fn transmitted(&mut self, envelope: &[u8]) -> String {
        match frame::frame(envelope, None) {
            Ok(message) => self.run(Input::Transmitted(Transmission::new(
                message,
                Attempts::default(),
            ))),
            Err(_) => Value::Array(alloc::vec![told(LinkEvent::Unsent(
                self.server.clone(),
                envelope.to_vec(),
                Attempts::default(),
            ))])
            .to_string(),
        }
    }

    /// The page drew `random` (empty when its source gave nothing) and read `moment_ms`, in
    /// milliseconds since the Unix epoch, for `lane`'s request.
    pub fn drawn(
        &mut self,
        lane: &str,
        random: &[u8],
        moment_ms: f64,
    ) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        let moment = moment_of(moment_ms);
        let drawn = draw_nonce(&mut Given(random)).map(|nonce| Drawn { nonce, moment });
        Ok(self.run(Input::Drawn(lane, drawn)))
    }

    /// The node's key signed the base `lane`'s request asked for: `signature` is its 64 bytes,
    /// or empty when the key could not sign.
    pub fn signed(&mut self, lane: &str, signature: &[u8]) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        let fields = self.signing[lane_index(lane)]
            .take()
            .filter(|_| signature.len() == SIGNATURE_BYTES)
            .map(|unsigned| Vec::from(unsigned.fields(signature)));
        Ok(self.run(Input::Signed(lane, fields)))
    }

    /// `lane`'s exchange was answered `status`, with `headers` (a JSON array of pairs of a name
    /// and a value) and `body`.
    pub fn answered(
        &mut self,
        lane: &str,
        status: u16,
        headers: &str,
        body: &[u8],
    ) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        let headers = read_pairs(headers)?;
        let response = HttpsResponse {
            status,
            headers,
            body: body.to_vec(),
        };
        Ok(self.run(Input::Answered(lane, Ok(response))))
    }

    /// `lane`'s exchange got no response: `kind` is `timeout` when it took longer than its
    /// `timeout_ms`, and anything else is a failure the platform said no more of than `words`
    /// (`fetch` tells a refused connection, a failed TLS handshake and a proxy's refusal apart
    /// from none of the others).
    pub fn failed(&mut self, lane: &str, kind: &str, words: &str) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        let failure = match kind {
            "timeout" => HttpsFailure::Timeout,
            _ => HttpsFailure::Other(words.to_string()),
        };
        Ok(self.run(Input::Answered(lane, Err(failure))))
    }

    /// The store made the change of the membership `lane` asked (`{"ask": "keep"}`), and holds
    /// `kept` after it: an object of `incarnation` (the text of its digits) and `nonce`, each
    /// `null` for none (docs/adr/0117, D5).
    pub fn kept(&mut self, lane: &str, kept: &str) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        let value: Value =
            serde_json::from_str(kept).map_err(|error| BrowserError::Input(error.to_string()))?;
        let kept = read_kept(&value).map_err(BrowserError::Input)?;
        Ok(self.run(Input::Kept(lane, kept)))
    }

    /// The machine asked to subscribe to the value `value` of the server, or to end its
    /// subscription to it when `ends`, of the session `session_key` where the publisher keys its
    /// sessions by a field of the subscribe's data, which the page read (docs/adr/0152, D6). A
    /// value the settings do not list is refused, and the core is not stepped.
    pub fn subscribe(
        &mut self,
        value: &str,
        session_key: Option<String>,
        ends: bool,
    ) -> Result<String, BrowserError> {
        if !self.core.subscribes_to(value) {
            return Err(BrowserError::Input(alloc::format!(
                "the binding to {} carries no subscription to {value}",
                self.server
            )));
        }
        Ok(self.run(Input::Subscribe {
            value: value.to_string(),
            session_key,
            ends,
        }))
    }

    /// The page asks for an offer a proof of a person is made for, by the join of `nonce`, which its
    /// store keeps, that asks for a new authentication where `fresh` (docs/adr/0117, points 1 and 9
    /// of the amendment of 2026-12-27).
    pub fn sign_in(&mut self, nonce: &str, fresh: bool) -> Result<String, BrowserError> {
        self.acts_for_people()?;
        Ok(self.run(Input::SignIn {
            nonce: Some(nonce.to_string()),
            fresh,
        }))
    }

    /// The page gives `proof`, the bytes made for the offer of `incarnation` (the text of its
    /// digits), at `moment_ms` since the Unix epoch (point 5): a JSON object, as the server reads
    /// one.
    pub fn prove(
        &mut self,
        incarnation: &str,
        proof: &[u8],
        moment_ms: f64,
    ) -> Result<String, BrowserError> {
        self.acts_for_people()?;
        let incarnation = digits_of(incarnation).map_err(BrowserError::Input)?;
        Ok(self.run(Input::Prove {
            incarnation,
            proof: proof.to_vec(),
            moment: moment_of(moment_ms),
        }))
    }

    /// The person's time is over by the page's clock (point 7).
    pub fn lapsed(&mut self) -> String {
        self.run(Input::Lapsed)
    }

    /// The page's store let go of `incarnations`, a JSON array of the text of each one's digits:
    /// the node gives each up at its server (point 9).
    pub fn leave(&mut self, incarnations: &str) -> Result<String, BrowserError> {
        let value: Value = serde_json::from_str(incarnations)
            .map_err(|error| BrowserError::Input(error.to_string()))?;
        let incarnations = value
            .as_array()
            .ok_or_else(|| BrowserError::Input("the incarnations are not an array".to_string()))?
            .iter()
            .map(|entry| digits_of(entry.as_str().unwrap_or_default()))
            .collect::<Result<Vec<u64>, String>>()
            .map_err(BrowserError::Input)?;
        Ok(self.run(Input::Leave(incarnations)))
    }

    /// Whether the settings say that the instance may act for a person; otherwise why nobody signs
    /// in at it.
    fn acts_for_people(&self) -> Result<(), BrowserError> {
        if self.core.has_people() {
            return Ok(());
        }
        Err(BrowserError::Input(alloc::format!(
            "the instances of {} act for nobody at {}",
            self.own,
            self.server
        )))
    }

    /// The moment `lane` waited for has come.
    pub fn woken(&mut self, lane: &str) -> Result<String, BrowserError> {
        let lane = lane_of(lane)?;
        Ok(self.run(Input::Woken(lane)))
    }

    /// Where the node stands in its server's mailbox, as JSON: `{"epoch", "number"}`, the
    /// incarnation (`null` before the first `200`) and the highest number handed to the page.
    pub fn received(&self) -> String {
        let Received { epoch, number } = self.core.received();
        json!({ "epoch": epoch, "number": number }).to_string()
    }

    /// The page's store holds every envelope up to `received`, read with [`Self::received`]
    /// before the page kept what it was handed (docs/adr/0109, D10).
    pub fn held(&mut self, received: &str) -> Result<String, BrowserError> {
        let value: Value = serde_json::from_str(received)
            .map_err(|error| BrowserError::Input(error.to_string()))?;
        let epoch = match value.get("epoch") {
            None | Some(Value::Null) => None,
            Some(Value::String(epoch)) => Some(epoch.clone()),
            Some(_) => return Err(BrowserError::Input("`epoch` is not a text".to_string())),
        };
        let number = value
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| BrowserError::Input("`number` is not a count".to_string()))?;
        Ok(self.run(Input::Held(Received { epoch, number })))
    }

    /// The node stops: no exchange is begun after this, and the server is lost.
    pub fn stop(&mut self) -> String {
        self.run(Input::Stop)
    }

    /// Whether the node stopped.
    pub fn stopped(&self) -> bool {
        self.core.stopped()
    }

    /// Give the core `input` and every input its effects make here at once, and answer the
    /// effects the page carries out, in their order, as JSON.
    fn run(&mut self, input: Input) -> String {
        let mut effects: Vec<Value> = Vec::new();
        let mut inputs = VecDeque::from([input]);
        while let Some(input) = inputs.pop_front() {
            for effect in self.core.step(input) {
                if let Some(next) = self.effect(effect, &mut effects) {
                    inputs.push_back(next);
                }
            }
        }
        Value::Array(effects).to_string()
    }

    /// Write `effect` for the page, or answer the input it makes at once: a request whose
    /// signature cannot be prepared, since a field it covers is missing, is not signed.
    fn effect(&mut self, effect: Effect, effects: &mut Vec<Value>) -> Option<Input> {
        match effect {
            Effect::Count(outcome) => effects.push(json!({ "count": outcome.value() })),
            // A node forwards nothing: the envelope of a frame that names another member is not
            // its to take (SCE_MESH.md section 22.2).
            Effect::Tell(LinkEvent::Addressed(_, member, _)) if member != self.own => {}
            Effect::Tell(event) => effects.push(told(event)),
            Effect::Ask(lane, Task::Draw) => effects.push(json!({
                "ask": "draw",
                "lane": lane_name(lane),
                "bytes": NONCE_BYTES,
            })),
            Effect::Ask(
                lane,
                Task::Sign {
                    method,
                    target_uri,
                    headers,
                    created,
                },
            ) => match self.key.prepare(method, &target_uri, &headers, created) {
                Some(unsigned) => {
                    effects.push(json!({
                        "ask": "sign",
                        "lane": lane_name(lane),
                        "base": STANDARD.encode(unsigned.base()),
                    }));
                    self.signing[lane_index(lane)] = Some(unsigned);
                }
                None => return Some(Input::Signed(lane, None)),
            },
            Effect::Ask(lane, Task::Carry(request)) => {
                let headers: Vec<Value> = request
                    .headers
                    .iter()
                    .map(|(name, value)| json!([name, value]))
                    .collect();
                effects.push(json!({
                    "ask": "carry",
                    "lane": lane_name(lane),
                    "method": request.method.name(),
                    "url": request.url,
                    "headers": headers,
                    "body": STANDARD.encode(&request.body),
                    "timeout_ms": millis(request.timeout),
                }));
            }
            Effect::Ask(lane, Task::Within(bound)) => effects.push(json!({
                "ask": "within",
                "lane": lane_name(lane),
                "ms": millis(bound),
            })),
            Effect::Ask(lane, Task::Wake(wait)) => {
                let mut asked = json!({ "ask": "wake", "lane": lane_name(lane) });
                match wait {
                    Wait::For(delay) => asked["ms"] = json!(millis(delay)),
                    Wait::Spread(delay) => {
                        let draw = self.draw();
                        asked["ms"] = json!(millis(Backoff::spread(delay, draw)));
                    }
                    Wait::Until(moment) => asked["until_ms"] = json!(millis(moment)),
                }
                effects.push(asked);
            }
            Effect::Ask(lane, Task::Keep(keep)) => {
                let mut asked = json!({ "ask": "keep", "lane": lane_name(lane) });
                match keep {
                    Keep::Nonce(nonce) => {
                        asked["keep"] = json!("nonce");
                        asked["nonce"] = json!(nonce);
                    }
                    Keep::Offer { incarnation, nonce } => {
                        asked["keep"] = json!("offer");
                        asked["incarnation"] = json!(incarnation.to_string());
                        asked["nonce"] = json!(nonce);
                    }
                    Keep::Fenced(incarnation) => {
                        asked["keep"] = json!("fenced");
                        asked["incarnation"] = json!(incarnation.to_string());
                    }
                    Keep::Confirmed(incarnation) => {
                        asked["keep"] = json!("confirmed");
                        asked["incarnation"] = json!(incarnation.to_string());
                    }
                }
                effects.push(asked);
            }
            Effect::Ask(lane, Task::Stop) => {
                self.signing[lane_index(lane)] = None;
                effects.push(json!({ "ask": "stop", "lane": lane_name(lane) }));
            }
        }
        None
    }

    /// The next number the spread of a backoff is drawn from: the first eight bytes of the
    /// SHA-256 of the seed and the count of draws before it.
    fn draw(&mut self) -> u64 {
        let mut hasher = Sha256::new();
        hasher.update(self.seed);
        hasher.update(self.draws.to_be_bytes());
        self.draws = self.draws.wrapping_add(1);
        let digest = hasher.finalize();
        let mut word = [0u8; 8];
        word.copy_from_slice(&digest[..8]);
        u64::from_be_bytes(word)
    }
}

/// The core's settings and the node's public key, read from `text` as [`BrowserClient::start`]
/// says.
fn read_settings(text: &str) -> Result<(CoreSettings, RequestKey, String), BrowserError> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| BrowserError::Settings(error.to_string()))?;
    let text_of = |name: &str| -> Result<String, BrowserError> {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| BrowserError::Settings(alloc::format!("`{name}` is not a text")))
    };
    let count_of = |name: &str| -> Result<Option<u64>, BrowserError> {
        match value.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(count) => count
                .as_u64()
                .map(Some)
                .ok_or_else(|| BrowserError::Settings(alloc::format!("`{name}` is not a count"))),
        }
    };
    let origin = text_of("origin")?;
    let base = text_of("base")?;
    let own = text_of("own")?;
    let server = text_of("server")?;
    let public_key = key_of(&text_of("public_key")?).ok_or_else(|| {
        BrowserError::Settings("`public_key` is not 32 bytes in base64url".to_string())
    })?;
    if value.get("durable").and_then(Value::as_bool) != Some(true) {
        return Err(BrowserError::NotDurable);
    }
    // SCE_MESH.md section 22.1: every exchange posts to `<base>/sce-mesh/2/<client>`, the one
    // rule both shells hold a base and a name to.
    if !is_path_segment(&own) {
        return Err(BrowserError::NotAPathSegment(own));
    }
    let trimmed = base.trim_end_matches('/');
    if !base_is_allowed(trimmed) {
        return Err(BrowserError::BadBase(base));
    }
    // docs/adr/0117, D9: the binding in a browser is to the origin that served the page.
    let of_origin = match (
        normalize_target_uri(&alloc::format!("{trimmed}/")),
        normalize_target_uri(&alloc::format!("{}/", origin.trim_end_matches('/'))),
    ) {
        (Some(base_uri), Some(origin_uri)) => base_uri.starts_with(&origin_uri),
        _ => false,
    };
    if !of_origin {
        return Err(BrowserError::OtherOrigin { base, origin });
    }
    // docs/adr/0113, D1 and D2: the node of a page may be an instance of the open machine `own`,
    // whose id the page gives; it posts under the pair, and joins before it carries anything.
    // docs/adr/0117, D5: its membership is the page's store's, which held `kept` when the page
    // took the node's lock.
    let instance = match value.get("instance") {
        None | Some(Value::Null) => None,
        Some(Value::String(instance)) if is_instance_id(instance) => Some(instance.clone()),
        Some(Value::String(instance)) => {
            return Err(BrowserError::NotAnInstanceId(instance.clone()))
        }
        Some(_) => {
            return Err(BrowserError::Settings(
                "`instance` is not a text".to_string(),
            ))
        }
    };
    let kept = match &instance {
        None => None,
        Some(_) => {
            let kept = value.get("kept").ok_or_else(|| {
                BrowserError::Settings(
                    "an instance's settings carry `kept`, what its store holds of its membership"
                        .to_string(),
                )
            })?;
            Some(read_kept(kept).map_err(BrowserError::Settings)?)
        }
    };
    // docs/adr/0117, point 1 of the amendment of 2026-12-27: what the deployment asks of the people
    // behind the instances.
    let proof = match value.get("person") {
        None | Some(Value::Null) => None,
        Some(_) if instance.is_none() => return Err(BrowserError::Settings(
            "a node acts for a person as an instance of an open machine: `person` needs `instance`"
                .to_string(),
        )),
        Some(Value::String(word)) if word == "required" => Some(PersonProof::Required),
        Some(Value::String(word)) if word == "accepted" => Some(PersonProof::Accepted),
        Some(_) => {
            return Err(BrowserError::Settings(
                "`person` is neither \"required\" nor \"accepted\"".to_string(),
            ))
        }
    };
    // docs/adr/0152, D9: an audience lists the instances of open machines, so a node subscribes
    // as an instance; D7: it starts from what its store kept of its subscriptions.
    let subscribed = match value.get("subscribed") {
        None | Some(Value::Null) => Vec::new(),
        Some(_) if instance.is_none() => {
            return Err(BrowserError::Settings(
                "a node subscribes to values as an instance of an open machine: `subscribed` needs `instance`"
                    .to_string(),
            ))
        }
        Some(listed) => read_subscribed(listed)?,
    };
    let values = match value.get("values") {
        None | Some(Value::Null) => Holding::new(),
        Some(Value::String(held)) if instance.is_some() => {
            Holding::restored(held).map_err(|why| {
                BrowserError::Settings(alloc::format!("`values` is no holding: {why}"))
            })?
        }
        Some(_) => {
            return Err(BrowserError::Settings(
                "`values` is the text of a holding an instance's store kept".to_string(),
            ))
        }
    };
    let url = exchange_url(trimmed, &own, instance.as_deref());
    let target_uri =
        normalize_target_uri(&url).ok_or_else(|| BrowserError::BadBase(base.clone()))?;
    let defaults = ClientSettings::new(trimmed, own.clone(), server, Credential::Mtls);
    let backoff = match value.get("backoff") {
        None | Some(Value::Null) => defaults.backoff,
        Some(backoff) => read_backoff(backoff, defaults.backoff)?,
    };
    let verify = match value.get("verify") {
        None | Some(Value::Null) => None,
        Some(keys) => Some(read_trust(keys)?),
    };
    let key = RequestKey::new(&public_key);
    let settings = CoreSettings {
        server: defaults.server,
        url,
        target_uri,
        authorization: None,
        signs: true,
        verify,
        hold: count_of("hold_ms")?.map_or(defaults.hold, Duration::from_millis),
        exchange_timeout: count_of("exchange_timeout_ms")?
            .map_or(defaults.exchange_timeout, Duration::from_millis),
        max_body_bytes: match count_of("max_body_bytes")? {
            Some(bytes) => usize::try_from(bytes).unwrap_or(usize::MAX),
            None => defaults.max_body_bytes,
        },
        backoff,
        durable: true,
        instance: instance.is_some(),
        own: own.clone(),
        own_instance: instance,
        subscribed,
        values,
        kept,
        person: proof.map(|proof| PersonSettings {
            proof,
            key: key.key_id().to_string(),
        }),
    };
    Ok((settings, key, own))
}

/// The values of the server a node may subscribe to (docs/adr/0152, D6): an array of objects of
/// `value` and `record`, each a text.
fn read_subscribed(listed: &Value) -> Result<Vec<Subscribable>, BrowserError> {
    let refused = || {
        BrowserError::Settings(
            "`subscribed` is not an array of objects of `value` and `record`".to_string(),
        )
    };
    listed
        .as_array()
        .ok_or_else(refused)?
        .iter()
        .map(|entry| match (entry.get("value"), entry.get("record")) {
            (Some(Value::String(value)), Some(Value::String(record))) => Ok(Subscribable {
                value: value.clone(),
                record: record.clone(),
            }),
            _ => Err(refused()),
        })
        .collect()
}

/// What a store holds of an instance's membership (docs/adr/0117, D5): an object of
/// `incarnation`, the text of its digits, and `nonce`, each `null` for none, and of `person`,
/// `false` when absent; or why `value` is none.
fn read_kept(value: &Value) -> Result<Kept, String> {
    let incarnation = match value.get("incarnation") {
        Some(Value::Null) => None,
        Some(Value::String(digits)) => {
            Some(digits_of(digits).map_err(|why| alloc::format!("`kept.incarnation`: {why}"))?)
        }
        _ => return Err("`kept.incarnation` is neither null nor the text of digits".to_string()),
    };
    let nonce = match value.get("nonce") {
        Some(Value::Null) => None,
        Some(Value::String(nonce)) => Some(nonce.clone()),
        _ => return Err("`kept.nonce` is neither null nor a text".to_string()),
    };
    let person = match value.get("person") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(person)) => *person,
        Some(_) => return Err("`kept.person` is neither true nor false".to_string()),
    };
    Ok(Kept {
        incarnation,
        nonce,
        person,
    })
}

/// The incarnation `text` spells in digits, or why it spells none.
fn digits_of(text: &str) -> Result<u64, String> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(alloc::format!("{text:?} is not the text of digits"));
    }
    text.parse::<u64>()
        .map_err(|_| alloc::format!("{text} is past 64 bits"))
}

/// A moment the page read, in milliseconds since the Unix epoch; the epoch for what is none.
fn moment_of(moment_ms: f64) -> Duration {
    if moment_ms.is_finite() && moment_ms > 0.0 {
        Duration::from_millis(moment_ms as u64)
    } else {
        Duration::ZERO
    }
}

/// A backoff object, each field absent taken from `defaults`.
fn read_backoff(value: &Value, defaults: Backoff) -> Result<Backoff, BrowserError> {
    let millis_of = |name: &str, default: Duration| -> Result<Duration, BrowserError> {
        match value.get(name) {
            None | Some(Value::Null) => Ok(default),
            Some(count) => count.as_u64().map(Duration::from_millis).ok_or_else(|| {
                BrowserError::Settings(alloc::format!("`backoff.{name}` is not a count"))
            }),
        }
    };
    let factor = match value.get("factor") {
        None | Some(Value::Null) => defaults.factor,
        Some(factor) => factor
            .as_u64()
            .and_then(|factor| u32::try_from(factor).ok())
            .ok_or_else(|| BrowserError::Settings("`backoff.factor` is not a count".to_string()))?,
    };
    let jitter = match value.get("jitter") {
        None | Some(Value::Null) => defaults.jitter,
        Some(jitter) => jitter.as_bool().ok_or_else(|| {
            BrowserError::Settings("`backoff.jitter` is not true or false".to_string())
        })?,
    };
    Ok(Backoff {
        initial: millis_of("initial_ms", defaults.initial)?,
        max: millis_of("max_ms", defaults.max)?,
        factor,
        jitter,
    })
}

/// The keys of a trust set, an array of objects of `id` and `public_key`.
fn read_trust(value: &Value) -> Result<Vec<TrustedKey>, BrowserError> {
    let keys = value
        .as_array()
        .ok_or_else(|| BrowserError::Settings("`verify` is not an array".to_string()))?;
    keys.iter()
        .map(|key| {
            let id = key.get("id").and_then(Value::as_str);
            let public_key = key
                .get("public_key")
                .and_then(Value::as_str)
                .and_then(key_of);
            match (id, public_key) {
                (Some(id), Some(public_key)) => Ok(TrustedKey {
                    id: id.to_string(),
                    public_key,
                }),
                _ => Err(BrowserError::Settings(
                    "a key of `verify` is not an `id` and a `public_key` of 32 bytes".to_string(),
                )),
            }
        })
        .collect()
}

/// An Ed25519 public key in base64url without padding.
fn key_of(text: &str) -> Option<[u8; PUBLIC_KEY_BYTES]> {
    URL_SAFE_NO_PAD.decode(text.trim()).ok()?.try_into().ok()
}

/// Pairs of a name and a value, from a JSON array of two-element arrays of text.
fn read_pairs(text: &str) -> Result<Vec<(String, String)>, BrowserError> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| BrowserError::Input(error.to_string()))?;
    let pairs = value
        .as_array()
        .ok_or_else(|| BrowserError::Input("the headers are not an array".to_string()))?;
    pairs
        .iter()
        .map(|pair| match pair.as_array().map(Vec::as_slice) {
            Some([Value::String(name), Value::String(field)]) => Ok((name.clone(), field.clone())),
            _ => Err(BrowserError::Input(
                "a header is not a pair of a name and a value".to_string(),
            )),
        })
        .collect()
}

/// `envelope` with the number `number` the page's store gave it within the incarnation it holds,
/// in the transaction that accepts it (docs/formal/BrowserNode.tla, `PAccept`; docs/adr/0113,
/// D5: an instance numbers its requests within its incarnation): its `sequence_no`, as the router
/// stamps one on a durable binding. `None` for an envelope of a pattern a durable binding does
/// not number, which takes no number; refused when `envelope` is no envelope.
pub fn numbered(envelope: &[u8], number: u64) -> Result<Option<Vec<u8>>, BrowserError> {
    let mut read = Envelope::decode(&mut SceCursor::new(envelope)).map_err(|error| {
        BrowserError::Input(alloc::format!("the envelope does not decode: {error:?}"))
    })?;
    if !sequenced(read.pattern, true) {
        return Ok(None);
    }
    read.sequence_no = Some(number);
    Ok(Some(read.encode_to_vec()))
}

fn lane_of(name: &str) -> Result<Lane, BrowserError> {
    match name {
        "poll" => Ok(Lane::Poll),
        "send" => Ok(Lane::Send),
        other => Err(BrowserError::Input(alloc::format!(
            "{other:?} is not a lane"
        ))),
    }
}

fn lane_name(lane: Lane) -> &'static str {
    match lane {
        Lane::Poll => "poll",
        Lane::Send => "send",
    }
}

fn lane_index(lane: Lane) -> usize {
    match lane {
        Lane::Poll => 0,
        Lane::Send => 1,
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// A [`LinkEvent`] as the page is told it.
fn told(event: LinkEvent) -> Value {
    match event {
        LinkEvent::Ready(peer) => json!({ "tell": "ready", "peer": peer }),
        LinkEvent::Received(peer, envelope) | LinkEvent::Addressed(peer, _, envelope) => {
            json!({ "tell": "arrived", "peer": peer, "envelope": STANDARD.encode(envelope) })
        }
        LinkEvent::Unsent(peer, envelope, _) => {
            json!({ "tell": "unsent", "peer": peer, "envelope": STANDARD.encode(envelope) })
        }
        LinkEvent::Refused(peer, envelope, _, status) => json!({
            "tell": "refused",
            "peer": peer,
            "envelope": STANDARD.encode(envelope),
            "status": status,
        }),
        LinkEvent::Expired(peer, envelope) => {
            json!({ "tell": "expired", "peer": peer, "envelope": STANDARD.encode(envelope) })
        }
        LinkEvent::Lost(peer, words) => json!({ "tell": "lost", "peer": peer, "words": words }),
        LinkEvent::Interrupted(peer, words) => {
            json!({ "tell": "interrupted", "peer": peer, "words": words })
        }
        LinkEvent::Restarted(peer) => json!({ "tell": "restarted", "peer": peer }),
        LinkEvent::Unauthenticated(peer, words) => {
            json!({ "tell": "unauthenticated", "peer": peer, "words": words })
        }
        LinkEvent::Carried(peer, envelopes) => {
            let envelopes: Vec<String> = envelopes
                .iter()
                .map(|envelope| STANDARD.encode(envelope))
                .collect();
            json!({ "tell": "carried", "peer": peer, "envelopes": envelopes })
        }
        LinkEvent::Fenced(peer, envelopes) => {
            let envelopes: Vec<String> = envelopes
                .iter()
                .map(|envelope| STANDARD.encode(envelope))
                .collect();
            json!({ "tell": "fenced", "peer": peer, "envelopes": envelopes })
        }
        LinkEvent::Notified(peer, value, data) => {
            json!({ "tell": "notified", "peer": peer, "value": value, "data": data })
        }
        LinkEvent::Unsubscribed(peer, value, words) => {
            json!({ "tell": "unsubscribed", "peer": peer, "value": value, "words": words })
        }
        // docs/adr/0152, D7: the page keeps it in IndexedDB under the incarnation, as one write
        // with what it did with the values told before it.
        LinkEvent::ValuesHeld(peer, held) => {
            json!({ "tell": "held", "peer": peer, "held": held.saved() })
        }
        LinkEvent::Person(peer, event) => told_of_person(&peer, event),
    }
}

/// A [`PersonEvent`] as the page is told it.
fn told_of_person(peer: &str, event: PersonEvent) -> Value {
    let about = |tell: &str, incarnation: u64| json!({ "tell": tell, "peer": peer, "incarnation": incarnation.to_string() });
    match event {
        PersonEvent::Needed => json!({ "tell": "person_needed", "peer": peer }),
        PersonEvent::Offered {
            nonce,
            incarnation,
            challenge,
        } => {
            let mut told = about("offered", incarnation);
            told["nonce"] = json!(nonce);
            told["challenge"] = json!(challenge);
            told
        }
        PersonEvent::SignedIn { incarnation } => about("signed_in", incarnation),
        PersonEvent::ProofRefused { incarnation } => about("proof_refused", incarnation),
        PersonEvent::NotFresh { incarnation } => about("not_fresh", incarnation),
        PersonEvent::ProviderAway => json!({ "tell": "provider_away", "peer": peer }),
        PersonEvent::OfferEnded { incarnation } => about("offer_ended", incarnation),
        PersonEvent::Ended { by } => json!({
            "tell": "person_ended",
            "peer": peer,
            "by": match by {
                EndedBy::Server => "server",
                EndedBy::Confirmation => "confirmation",
                EndedBy::Leave => "leave",
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::super::signature::{field_value, RequestSignature, RequestSigner};
    use super::super::RequestMethod;
    use super::*;
    use sce_rust_crypto::ed25519::KeyPair;

    const ORIGIN: &str = "http://127.0.0.1:4100";
    const TARGET: &str = "http://127.0.0.1:4100/sce-mesh/2/phone";
    const EPOCH: &str = "0123456789abcdef0123456789abcdef";
    /// 2027-01-15, in seconds and in milliseconds since the Unix epoch.
    const NOW_S: i64 = 1_800_000_000;
    const NOW_MS: f64 = 1_800_000_000_000.0;

    fn key() -> KeyPair {
        KeyPair::from_seed(&[7u8; 32])
    }

    /// The settings of `phone`, served by `list` at the page's own origin, with `changes`
    /// written over them.
    fn settings_with(changes: Value) -> String {
        let mut settings = json!({
            "origin": ORIGIN,
            "base": ORIGIN,
            "own": "phone",
            "server": "list",
            "public_key": URL_SAFE_NO_PAD.encode(key().public_key()),
            "durable": true,
            "backoff": { "initial_ms": 1000, "max_ms": 8000, "factor": 2, "jitter": true },
        });
        if let (Some(settings), Some(changes)) = (settings.as_object_mut(), changes.as_object()) {
            for (name, value) in changes {
                settings.insert(name.clone(), value.clone());
            }
        }
        settings.to_string()
    }

    fn started(seed: u8) -> BrowserClient {
        BrowserClient::start(&settings_with(json!({})), &[seed; 32])
            .expect("the settings are taken")
    }

    fn effects(text: String) -> Value {
        serde_json::from_str(&text).expect("the effects are JSON")
    }

    /// The pairs of a `carry` effect's headers.
    fn headers_of(carry: &Value) -> Vec<(String, String)> {
        carry["headers"]
            .as_array()
            .expect("the headers are an array")
            .iter()
            .map(|pair| {
                (
                    pair[0].as_str().expect("a name").to_string(),
                    pair[1].as_str().expect("a value").to_string(),
                )
            })
            .collect()
    }

    /// Draw and sign `lane`'s request as the page does, with the node's key, and answer the one
    /// effect it then asks: the exchange to carry.
    fn signed_request(client: &mut BrowserClient, lane: &str) -> Value {
        let drawn = effects(client.drawn(lane, &[3u8; 16], NOW_MS).expect("a lane"));
        assert_eq!(drawn.as_array().map(Vec::len), Some(1), "{drawn}");
        assert_eq!(drawn[0]["ask"], "sign", "{drawn}");
        let base = STANDARD
            .decode(drawn[0]["base"].as_str().expect("a base"))
            .expect("base64");
        let carried = effects(client.signed(lane, &key().sign(&base)).expect("a lane"));
        assert_eq!(carried.as_array().map(Vec::len), Some(1), "{carried}");
        assert_eq!(carried[0]["ask"], "carry", "{carried}");
        carried[0].clone()
    }

    /// The page's key signs the base the module prepares, and the request it then carries is
    /// signed exactly as the native signer signs it, and verifies as the server verifies one.
    /// Red if `RequestKey::prepare` and `RequestSigner::sign` part, or the module carries the
    /// request before it is signed.
    #[test]
    fn the_page_signs_what_the_native_signer_signs_and_the_server_takes_it() {
        let mut client = started(1);
        assert_eq!(
            effects(client.started()),
            json!([{ "ask": "wake", "lane": "poll", "ms": 0 }])
        );
        assert_eq!(
            effects(client.woken("poll").expect("a lane")),
            json!([{ "ask": "draw", "lane": "poll", "bytes": NONCE_BYTES }])
        );
        let carry = signed_request(&mut client, "poll");
        assert_eq!(carry["url"], TARGET);
        let headers = headers_of(&carry);
        let (unsigned, fields) = headers.split_at(headers.len() - 3);
        let native = RequestSigner::new(key())
            .sign(RequestMethod::Post, TARGET, unsigned, NOW_S)
            .expect("every field the signature covers");
        assert_eq!(fields, native.as_slice());
        let field = |name: &str| field_value(&headers, name);
        let read = RequestSignature::read(&field).expect("a signature of the profile");
        assert_eq!(read.key_id(), client.key_id());
        assert_eq!(
            read.verify(
                &key().public_key(),
                RequestMethod::Post,
                TARGET,
                &field,
                NOW_S,
                300
            ),
            Ok(())
        );
    }

    /// A failed exchange waits its backoff spread by a number drawn from the page's seed, the
    /// same for the same seed; a `200` makes the server ready and hands the page what it carried;
    /// and the next request acknowledges only what the page reported its store holds. Red if the
    /// module waits the backoff unspread, or `held` reaches no core.
    #[test]
    fn a_backoff_is_spread_from_the_seed_and_a_request_acknowledges_what_is_held() {
        let failed_wait = |seed: u8| -> u64 {
            let mut client = started(seed);
            client.started();
            client.woken("poll").expect("a lane");
            signed_request(&mut client, "poll");
            let after = effects(
                client
                    .failed("poll", "other", "fetch failed")
                    .expect("a lane"),
            );
            assert_eq!(after[0], json!({ "count": "none" }), "{after}");
            assert_eq!(after[1]["ask"], "wake", "{after}");
            after[1]["ms"].as_u64().expect("a wait in milliseconds")
        };
        // The first draw of a seed of 32 bytes `s` is the first eight bytes of SHA-256(s, 0), read
        // as Backoff::spread reads a draw: 1265 and 1367 ten-thousandths above the base here.
        assert_eq!(
            failed_wait(1),
            1126,
            "1000 spread by the first draw of the seed"
        );
        assert_eq!(failed_wait(1), 1126, "the same seed draws the same spread");
        assert_eq!(failed_wait(2), 1136, "another seed draws another spread");

        let mut client = started(1);
        client.started();
        client.woken("poll").expect("a lane");
        signed_request(&mut client, "poll");
        let headers = json!([["Sce-Mesh-Epoch", EPOCH], ["Sce-Mesh-First", "1"]]).to_string();
        assert_eq!(
            effects(
                client
                    .answered("poll", 200, &headers, &[0x01])
                    .expect("a lane")
            ),
            json!([
                { "count": "200" },
                { "tell": "ready", "peer": "list" },
                { "tell": "arrived", "peer": "list", "envelope": "AQ==" },
                { "ask": "draw", "lane": "poll", "bytes": NONCE_BYTES },
            ])
        );
        let received = client.received();
        assert_eq!(
            effects(received.clone()),
            json!({ "epoch": EPOCH, "number": 1 })
        );
        let ack = |carry: &Value| field_value(&headers_of(carry), "Sce-Mesh-Ack");
        assert_eq!(
            ack(&signed_request(&mut client, "poll")),
            Some("0".to_string()),
            "a durable binding acknowledges nothing its page has not reported held"
        );
        // A request's acknowledgement is read when the lane begins it, which is when the
        // exchange before it is answered (docs/adr/0109, D10): the page reports what it holds
        // first, and the request begun after carries it.
        assert_eq!(effects(client.held(&received).expect("a mark")), json!([]));
        client
            .answered("poll", 200, &headers, &[0x01])
            .expect("a lane");
        assert_eq!(
            ack(&signed_request(&mut client, "poll")),
            Some("1".to_string())
        );
    }

    /// A stop loses the server and ends each lane that waits; the client takes it as stopped.
    #[test]
    fn a_stop_loses_the_server_and_ends_each_waiting_lane() {
        let mut client = started(1);
        client.started();
        assert!(!client.stopped());
        assert_eq!(
            effects(client.stop()),
            json!([
                { "tell": "lost", "peer": "list", "words": "the HTTPS client stopped" },
                { "ask": "stop", "lane": "poll" },
                { "ask": "stop", "lane": "send" },
            ])
        );
        assert!(client.stopped());
    }

    /// Settings of another kind than a browser node's are refused when the client is made: a
    /// server of another origin (D9), a binding that is not durable (D6), a name or a base the
    /// binding cannot post under, and a seed or a key of the wrong length. Red if `read_settings`
    /// takes one of them.
    #[test]
    fn settings_of_another_kind_than_a_browser_nodes_are_refused() {
        let refused =
            |changes: Value| BrowserClient::start(&settings_with(changes), &[1u8; 32]).err();
        assert_eq!(refused(json!({})), None);
        assert_eq!(
            refused(json!({ "base": "http://127.0.0.1:4100/api/" })),
            None
        );
        assert_eq!(
            refused(
                json!({ "origin": "https://cal.example", "base": "https://Cal.Example:443/api" })
            ),
            None,
            "an origin is compared as the binding normalizes a target"
        );
        assert_eq!(
            refused(json!({ "base": "http://127.0.0.1:8081" })),
            Some(BrowserError::OtherOrigin {
                base: "http://127.0.0.1:8081".to_string(),
                origin: ORIGIN.to_string(),
            })
        );
        assert!(matches!(
            refused(
                json!({ "origin": "https://cal.example", "base": "https://cal.example.org/api" })
            ),
            Some(BrowserError::OtherOrigin { .. })
        ));
        assert_eq!(
            refused(json!({ "durable": false })),
            Some(BrowserError::NotDurable)
        );
        assert_eq!(
            refused(json!({ "durable": null })),
            Some(BrowserError::NotDurable)
        );
        assert_eq!(
            refused(json!({ "own": "a b" })),
            Some(BrowserError::NotAPathSegment("a b".to_string()))
        );
        assert_eq!(
            refused(json!({ "origin": "http://example.org", "base": "http://example.org" })),
            Some(BrowserError::BadBase("http://example.org".to_string()))
        );
        assert!(matches!(
            refused(json!({ "public_key": "AAAA" })),
            Some(BrowserError::Settings(_))
        ));
        assert_eq!(
            BrowserClient::start(&settings_with(json!({})), &[1u8; 31]).err(),
            Some(BrowserError::Seed)
        );
    }

    /// An input of no lane, or headers that are not pairs, are refused, and the core is not
    /// stepped.
    #[test]
    fn an_input_the_module_cannot_read_is_refused() {
        let mut client = started(1);
        assert!(matches!(client.woken("push"), Err(BrowserError::Input(_))));
        assert!(matches!(
            client.answered("poll", 200, "[[\"a\"]]", &[]),
            Err(BrowserError::Input(_))
        ));
        assert!(matches!(client.held("{}"), Err(BrowserError::Input(_))));
        assert!(matches!(
            client.kept("poll", "{}"),
            Err(BrowserError::Input(_))
        ));
        assert!(matches!(
            client.kept("poll", r#"{"incarnation": 7, "nonce": null}"#),
            Err(BrowserError::Input(_))
        ));
    }

    /// The settings of the instance `a1` of `phone` whose store held `kept`.
    fn instance_settings(kept: Value) -> String {
        settings_with(json!({ "instance": "a1", "kept": kept }))
    }

    /// docs/adr/0117, D5: a page's node that is an instance posts under its pair, asks its store
    /// to keep the nonce it drew for its join and carries the one the store holds, asks the store
    /// to keep the incarnation the join is offered, and goes on under what the store holds. Red
    /// if `read_settings` reads no instance, or the module does not ask the store or carries a
    /// join with a nonce the store did not answer.
    #[test]
    fn an_instance_joins_with_the_nonce_its_store_keeps_and_goes_on_under_what_it_writes() {
        let mut client = BrowserClient::start(
            &instance_settings(json!({ "incarnation": null, "nonce": null })),
            &[1u8; 32],
        )
        .expect("the settings are taken");
        client.started();
        client.woken("poll").expect("a lane");
        let asked = effects(client.drawn("poll", &[3u8; 16], NOW_MS).expect("a lane"));
        assert_eq!(asked.as_array().map(Vec::len), Some(1), "{asked}");
        assert_eq!(asked[0]["ask"], "keep", "{asked}");
        assert_eq!(asked[0]["keep"], "nonce", "{asked}");
        assert!(asked[0]["nonce"].is_string(), "{asked}");
        let signing = effects(
            client
                .kept("poll", r#"{"incarnation": null, "nonce": "s1"}"#)
                .expect("a lane"),
        );
        assert_eq!(signing[0]["ask"], "sign", "{signing}");
        let base = STANDARD
            .decode(signing[0]["base"].as_str().expect("a base"))
            .expect("base64");
        let carried = effects(client.signed("poll", &key().sign(&base)).expect("a lane"));
        assert_eq!(carried[0]["ask"], "carry", "{carried}");
        assert_eq!(carried[0]["url"], alloc::format!("{TARGET}/a1"));
        let headers = headers_of(&carried[0]);
        assert_eq!(
            field_value(&headers, super::super::signature::NONCE_HEADER),
            Some("s1".to_string()),
            "the join carries the nonce the store holds"
        );
        assert_eq!(field_value(&headers, super::super::IF_MATCH_HEADER), None);
        let offer = json!([[super::super::ETAG_HEADER, super::super::entity_tag(7)]]).to_string();
        assert_eq!(
            effects(client.answered("poll", 200, &offer, &[]).expect("a lane")),
            json!([
                { "count": "200" },
                { "ask": "keep", "lane": "poll", "keep": "offer", "incarnation": "7", "nonce": "s1" },
            ])
        );
        assert_eq!(
            effects(
                client
                    .kept("poll", r#"{"incarnation": "7", "nonce": null}"#)
                    .expect("a lane")
            ),
            json!([{ "ask": "draw", "lane": "poll", "bytes": NONCE_BYTES }]),
            "the poll that confirms the incarnation the store wrote"
        );
    }

    /// An instance's settings are refused without what its store holds, or with an instance id
    /// the binding does not take. Red if `read_settings` makes an instance whose membership no
    /// store holds.
    #[test]
    fn an_instance_without_what_its_store_holds_is_refused() {
        let refused =
            |changes: Value| BrowserClient::start(&settings_with(changes), &[1u8; 32]).err();
        assert!(matches!(
            refused(json!({ "instance": "a1" })),
            Some(BrowserError::Settings(_))
        ));
        assert!(matches!(
            refused(json!({ "instance": "a1", "kept": { "incarnation": "x", "nonce": null } })),
            Some(BrowserError::Settings(_))
        ));
        assert_eq!(
            refused(json!({ "instance": "a b", "kept": { "incarnation": null, "nonce": null } })),
            Some(BrowserError::NotAnInstanceId("a b".to_string()))
        );
    }

    /// docs/adr/0117, points 1 and 5 of the amendment of 2026-12-27: a page whose store holds no
    /// incarnation, where a proof is required, is told that it needs a person and carries nothing;
    /// the offer it asked for is told with the challenge of this node's own key; the proof goes as
    /// it was given; the store is asked to keep what it confirmed; and an incarnation the store let
    /// go of ends its person, told as by a leave, and is given up by a `DELETE`. Red if the module
    /// reads the settings' word, the store's or a proof as another, ends a person untold, or signs a
    /// leave as an exchange.
    #[test]
    fn a_page_brings_the_proof_of_a_person_and_gives_the_incarnation_up() {
        use super::super::principal::{Challenge, Offering};

        let mut settings = settings_with(json!({
            "instance": "a1",
            "kept": { "incarnation": null, "nonce": null, "person": false },
            "person": "required",
        }));
        let mut client =
            BrowserClient::start(&settings, &[1u8; 32]).expect("the settings are taken");
        assert_eq!(
            effects(client.started()),
            json!([{ "tell": "person_needed", "peer": "list" }])
        );
        let wakes = json!([{ "ask": "wake", "lane": "send", "ms": 0 }]);
        assert_eq!(
            effects(client.sign_in("s1", true).expect("a page of people")),
            wakes
        );
        client.woken("send").expect("a lane");
        let joining = signed_request(&mut client, "send");
        assert_eq!(joining["method"], "POST");
        assert_eq!(
            field_value(&headers_of(&joining), super::super::JOINING_HEADER).as_deref(),
            Some("fresh-proof")
        );
        let offer = json!([[super::super::ETAG_HEADER, super::super::entity_tag(7)]]).to_string();
        let challenge = Challenge::of(&Offering {
            server: "list",
            machine: "phone",
            instance: "a1",
            key: &client.key_id(),
            incarnation: 7,
        });
        assert_eq!(
            effects(client.answered("send", 200, &offer, &[]).expect("a lane")),
            json!([
                { "count": "200" },
                {
                    "tell": "offered",
                    "peer": "list",
                    "nonce": "s1",
                    "incarnation": "7",
                    "challenge": challenge.text(),
                },
            ])
        );
        let proof = br#"{"code":"c1"}"#;
        assert_eq!(
            effects(client.prove("7", proof, NOW_MS).expect("a page of people")),
            wakes
        );
        client.woken("send").expect("a lane");
        let proving = signed_request(&mut client, "send");
        assert_eq!(proving["body"], STANDARD.encode(proof));
        assert_eq!(
            effects(client.answered("send", 200, "[]", &[]).expect("a lane")),
            json!([
                { "count": "200" },
                { "ask": "keep", "lane": "send", "keep": "confirmed", "incarnation": "7" },
            ])
        );
        assert_eq!(
            effects(
                client
                    .kept(
                        "send",
                        r#"{"incarnation": "7", "nonce": null, "person": true}"#
                    )
                    .expect("a lane")
            ),
            json!([
                { "tell": "signed_in", "peer": "list", "incarnation": "7" },
                { "ask": "wake", "lane": "poll", "ms": 0 },
            ])
        );
        assert_eq!(client.lapsed(), "[]");
        assert_eq!(
            effects(client.leave(r#"["7"]"#).expect("incarnations")),
            json!([
                { "tell": "fenced", "peer": "list", "envelopes": [] },
                { "tell": "person_ended", "peer": "list", "by": "leave" },
                { "ask": "wake", "lane": "send", "ms": 0 },
            ])
        );
        client.woken("send").expect("a lane");
        let leaving = signed_request(&mut client, "send");
        assert_eq!(leaving["method"], "DELETE");
        let field = |name: &str| field_value(&headers_of(&leaving), name);
        assert_eq!(
            RequestSignature::read(&field)
                .expect("a signature of the profile")
                .verify(
                    &key().public_key(),
                    RequestMethod::Delete,
                    &alloc::format!("{TARGET}/a1"),
                    &field,
                    NOW_S,
                    300
                ),
            Ok(())
        );
        assert!(matches!(
            client.leave(r#"[7]"#),
            Err(BrowserError::Input(_))
        ));

        settings = instance_settings(json!({ "incarnation": null, "nonce": null }));
        let mut nobodys =
            BrowserClient::start(&settings, &[1u8; 32]).expect("the settings are taken");
        assert!(matches!(
            nobodys.sign_in("s1", false),
            Err(BrowserError::Input(_))
        ));
        assert!(matches!(
            nobodys.prove("7", proof, NOW_MS),
            Err(BrowserError::Input(_))
        ));
        for changes in [
            json!({ "person": "required" }),
            json!({
                "instance": "a1",
                "kept": { "incarnation": null, "nonce": null },
                "person": "asked",
            }),
            json!({
                "instance": "a1",
                "kept": { "incarnation": null, "nonce": null, "person": "yes" },
            }),
        ] {
            assert!(matches!(
                BrowserClient::start(&settings_with(changes), &[1u8; 32]).err(),
                Some(BrowserError::Settings(_))
            ));
        }
    }

    /// The record of the value `board`: one unsigned integer `id`.
    const BOARD_RECORD: &str = r#"{"record":[["id",false,{"uint":32},null]]}"#;

    /// The settings of the instance `a1`, which may subscribe to `board`, with `changes`
    /// written over them.
    fn subscribing_with(changes: Value) -> String {
        let mut settings = json!({
            "instance": "a1",
            "kept": { "incarnation": null, "nonce": null },
            "subscribed": [{ "value": "board", "record": BOARD_RECORD }],
        });
        if let (Some(settings), Some(changes)) = (settings.as_object_mut(), changes.as_object()) {
            for (name, value) in changes {
                settings.insert(name.clone(), value.clone());
            }
        }
        settings_with(settings)
    }

    /// docs/adr/0152, D6 and D7: a subscribe of a value the settings list is the core's, which
    /// tells the page what it holds now, to keep under the incarnation, and makes a request at
    /// once; a client started again from what the page kept holds that subscription already.
    /// Red if `BrowserClient::subscribe` does not step the core, or `read_settings` starts the
    /// core from no holding.
    #[test]
    fn a_subscribe_is_told_to_be_kept_and_a_client_started_again_holds_it() {
        let mut client = BrowserClient::start(&subscribing_with(json!({})), &[1u8; 32])
            .expect("the settings are taken");
        client.started();
        let mut held = Holding::new();
        held.subscribe("board", None);
        assert_eq!(
            effects(
                client
                    .subscribe("board", None, false)
                    .expect("a listed value")
            ),
            json!([
                { "tell": "held", "peer": "list", "held": held.saved() },
                { "ask": "wake", "lane": "send", "ms": 0 },
            ])
        );
        let mut again = BrowserClient::start(
            &subscribing_with(json!({ "values": held.saved() })),
            &[1u8; 32],
        )
        .expect("the settings are taken");
        again.started();
        assert_eq!(
            effects(
                again
                    .subscribe("board", None, false)
                    .expect("a listed value")
            ),
            json!([]),
            "the subscription it was started with is not made again"
        );
    }

    /// A subscribe of a value the settings do not list is refused, and so are the settings of a
    /// node that subscribes and is no instance, or that start from what is no holding. Red if
    /// `subscribe` steps the core for an unlisted value, or `read_settings` takes `subscribed`
    /// without `instance`.
    #[test]
    fn a_subscription_the_settings_do_not_carry_is_refused() {
        let mut client = BrowserClient::start(&subscribing_with(json!({})), &[1u8; 32])
            .expect("the settings are taken");
        assert!(matches!(
            client.subscribe("other", None, false),
            Err(BrowserError::Input(_))
        ));
        let refused = |settings: String| BrowserClient::start(&settings, &[1u8; 32]).err();
        assert!(matches!(
            refused(settings_with(
                json!({ "subscribed": [{ "value": "board", "record": BOARD_RECORD }] })
            )),
            Some(BrowserError::Settings(_))
        ));
        assert!(matches!(
            refused(subscribing_with(json!({ "values": "not a holding" }))),
            Some(BrowserError::Settings(_))
        ));
        assert!(matches!(
            refused(subscribing_with(
                json!({ "subscribed": [{ "value": "board" }] })
            )),
            Some(BrowserError::Settings(_))
        ));
    }

    /// docs/formal/BrowserNode.tla, `PAccept`, and docs/adr/0113, D5: the number the page's store
    /// gives a request within its incarnation is the envelope's `sequence_no`; a pattern a
    /// durable binding does not number takes none, and what is no envelope is refused. Red if
    /// `numbered` leaves the number out, numbers a subscription's pattern, or takes bytes that
    /// do not decode.
    #[test]
    fn the_number_the_store_gives_a_request_is_its_sequence() {
        use crate::generated::pattern_kind::PatternKind;
        use crate::router::within;
        let note = Envelope {
            id: (&[5u8; 16]).into(),
            source: within("phone").unwrap(),
            event_type: within("note").unwrap(),
            pattern: PatternKind::FireForget,
            ..Envelope::new()
        }
        .encode_to_vec();
        let stamped = numbered(&note, 3)
            .expect("an envelope")
            .expect("a pattern a durable binding numbers");
        let read = Envelope::decode(&mut SceCursor::new(&stamped)).expect("an envelope");
        assert_eq!(read.sequence_no, Some(3));
        assert_eq!(<[u8; 16]>::from(read.id), [5u8; 16]);
        let subscribe = Envelope {
            id: (&[6u8; 16]).into(),
            source: within("phone").unwrap(),
            event_type: within("board").unwrap(),
            pattern: PatternKind::ValueSubscribe,
            ..Envelope::new()
        }
        .encode_to_vec();
        assert_eq!(numbered(&subscribe, 4), Ok(None));
        assert!(matches!(
            numbered(&[1, 2, 3], 1),
            Err(BrowserError::Input(_))
        ));
    }
}
