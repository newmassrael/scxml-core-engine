// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The machine a page's node hosts, and the port it serves it by (docs/adr/0117, D11).
//!
//! A page reaches its machine through the surface its document generates (D7), and the surface
//! through a port, `MachinePort`, that the node gives. The node serves it: the machine runs in the
//! page's WebAssembly module beside the node's client core, on the endpoint of the Rust lane, so
//! that writing each envelope, correlating a request with its answer and keeping the order of what
//! arrives are the endpoint's, as they are for a native host, and holding the values the machine
//! subscribes to is the node's store's (docs/adr/0152, D7). No application writes any of it.
//!
//! [`Page`] holds the machine, built from its peer table (`peers::Machine`, the deployment's
//! table of the open machine whose instance the page is) and the node's settings. The script
//! gives it what happened through one method per input, each answering the effects of the step as
//! a JSON array of objects, in their order:
//!
//! * `{"send": "<envelope>"}`: an envelope the machine sent its server, in standard base64, for
//!   the node to accept (`node.accept`), in the order given.
//! * `{"subscribe": {"value", "session_key", "ends"}}`: the machine subscribed to a value of its
//!   server, or ended the subscription (D6), the session's key read where the publisher keys its
//!   sessions by a field of the event's data, `null` where it does not; for `node.subscribe` or
//!   `node.unsubscribe`.
//! * `{"snapshot": "<json>"}`: what the machine publishes after the step, when it changed: every
//!   state it is in, in document order, its published variables in their saved form, and whether
//!   the last macrostep stopped at the microstep ceiling, as the surface's `Snapshot` reads it.
//! * `{"wake": <ms>}` or `{"wake": null}`: how long until something of the machine or its
//!   endpoint is due, the page's one timer, which calls [`Page::woken`]; `null` when nothing is.
//!
//! The inputs are the page's own events, [`Page::raise`], what the node told, [`Page::told`], each
//! in the JSON the client core tells it ([`crate::https::browser`]), and the timer,
//! [`Page::woken`]. Every input names the wall clock's reading, the one clock a page has.
//!
//! The machine's state is the speaking page's: the page that takes the node's lock after it
//! starts the machine again. A binding under `receipt: durable`, whose router holds what it sends
//! until a checkpoint of the machine is durable, is refused by name, since no checkpoint of the
//! machine is kept in the node's store. So is a machine with an `outbound_buffer:` (SCE_MESH.md
//! section 10.10): the node's store is what holds a send while the server is not reached, and the
//! one place that counts what is not carried yet, which a person who signs out is asked about.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use core::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use sce_rust_runtime::json::{self, Value as Saved};
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::Engine;

use crate::endpoint::{
    Endpoint, Environment, SharedEndpoint, Transport, TransportFailure, ValueAsk,
};
use crate::key::key_in;
use crate::link::{deliver, LinkEvent};
use crate::outbound::Attempts;
use crate::peers::{KeyFrom, Machine, PeerLink, PersonProof, Receipt, Subscribed};
use crate::rpc::{uuid_text, uuid_v7};
use crate::served::{ServedMachine, TICKS_PER_RUN};

/// The most rounds one input takes of what the endpoint tells the machine and the machine sends
/// back at one instant; what is left waits for the next input, as a run of a pool leaves it.
const ROUNDS_PER_INPUT: usize = TICKS_PER_RUN;

/// Why a page's machine was not made, or an input was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageError {
    /// The settings are not JSON of the shape [`Page::start`] reads; the words say what.
    Settings(String),
    /// The peer table binds no server the node dials, or more than one: a node dials one.
    NoServer(&'static str),
    /// The settings' server is not the one the peer table dials.
    OtherServer {
        table: &'static str,
        settings: String,
    },
    /// The binding to the server is `receipt: durable`, whose router holds what it sends until a
    /// checkpoint of the machine is durable, and the node keeps no checkpoint of the machine.
    Durable(&'static str),
    /// The machine named has an `outbound_buffer:`, whose sends would wait in its router, where the
    /// node counts none of them: what holds them is the node's store.
    Buffered(&'static str),
    /// The router of the peer table, or the instance it speaks as, was refused; the words say why.
    Router(String),
    /// The machine did not start; the words say why.
    Start(String),
    /// An input is not of the shape its method reads; the words say what.
    Input(String),
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PageError::Settings(words) => write!(f, "the settings are refused: {words}"),
            PageError::NoServer(machine) => write!(
                f,
                "the peer table of {machine} dials no one server over https, which a page's node \
                 is a client of"
            ),
            PageError::OtherServer { table, settings } => write!(
                f,
                "the node's server {settings:?} is not {table:?}, the server the peer table dials"
            ),
            PageError::Durable(server) => write!(
                f,
                "the binding to {server} is receipt: durable, whose router holds what it sends \
                 until a checkpoint of the machine is durable, and a page's node keeps no \
                 checkpoint of its machine"
            ),
            PageError::Buffered(machine) => write!(
                f,
                "the machine {machine} has an outbound_buffer, whose sends would wait in its \
                 router while the server is not reached; a page's node holds them in its store, \
                 which accepts them without a network and counts them as a person signs out: \
                 remove `outbound_buffer:` from {machine} in deploy.yaml"
            ),
            PageError::Router(words) => write!(f, "the router is refused: {words}"),
            PageError::Start(words) => write!(f, "the machine did not start: {words}"),
            PageError::Input(words) => write!(f, "the input is refused: {words}"),
        }
    }
}

/// What the endpoint hands the node, as the effects of the step that sent it.
type Outgoing = Arc<Mutex<Vec<Value>>>;

const HELD: &str = "a page's queue of effects is never left mid-update: nothing panics holding it";

/// The transport of a page's endpoint: what the machine sends its server, and each subscription
/// it asks of a value of the server, are effects the node carries out. The node reaches its
/// server alone.
pub struct PageLink {
    server: String,
    subscribed: &'static [Subscribed],
    out: Outgoing,
}

impl PageLink {
    fn effect(&self, effect: Value) {
        self.out.lock().expect(HELD).push(effect);
    }

    fn refused(message: String) -> TransportFailure {
        TransportFailure {
            retryable: false,
            message: Some(message),
            queue_full: None,
        }
    }

    /// The ask `ask` of a value of the server, its session's key read from its data where the
    /// publisher keys its sessions by a field of it, as the native client reads it.
    fn ask(&self, ask: &ValueAsk<'_>) -> Result<(), TransportFailure> {
        let server = &self.server;
        let value = ask.value;
        let Some(subscribed) = self
            .subscribed
            .iter()
            .find(|subscribed| subscribed.value == value)
        else {
            return Err(Self::refused(alloc::format!(
                "the binding to {server} carries no subscription to {value}"
            )));
        };
        let session_key = match subscribed.key_from {
            KeyFrom::Field(field) => Some(key_in(ask.data, field).map_err(|why| {
                Self::refused(alloc::format!(
                    "the subscribe to {value} names no session of {server}: {why}"
                ))
            })?),
            KeyFrom::Client | KeyFrom::One => None,
        };
        self.effect(json!({
            "subscribe": { "value": value, "session_key": session_key, "ends": ask.ends }
        }));
        Ok(())
    }
}

impl Transport for PageLink {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        if peer != self.server {
            return Err(Self::refused(alloc::format!(
                "a page's node reaches its server {} alone, and no {peer}",
                self.server
            )));
        }
        self.effect(json!({ "send": STANDARD.encode(bytes) }));
        Ok(())
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        _member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        Err(Self::refused(alloc::format!(
            "a page's node is a member of no causal group, and reaches no member of {peer}"
        )))
    }

    fn subscribe(
        &mut self,
        peer: &str,
        ask: &ValueAsk<'_>,
    ) -> Option<Result<(), TransportFailure>> {
        (peer == self.server).then(|| self.ask(ask))
    }
}

/// The clocks and the ids of a page's endpoint. The page has one clock, the wall clock its script
/// reads with each input ([`PageTime`]).
pub struct PageClock {
    time: PageTime,
    /// What the random part of each id is drawn from: the seed the page drew, and how many ids
    /// were drawn of it.
    seed: [u8; 32],
    drawn: u64,
}

/// The wall clock's reading the script gave with the input being taken, and the monotonic clock
/// read from it, which a wall clock set back does not move back: shared between the page and its
/// endpoint's environment.
#[derive(Clone, Default)]
pub struct PageTime {
    wall: Arc<AtomicU64>,
    monotonic: Arc<AtomicU64>,
}

impl PageTime {
    /// The wall clock reads `wall_now_ms`; the monotonic clock is the latest reading given.
    pub fn set(&self, wall_now_ms: u64) {
        self.wall.store(wall_now_ms, Ordering::SeqCst);
        self.monotonic.fetch_max(wall_now_ms, Ordering::SeqCst);
    }

    /// The wall clock's reading, in milliseconds since the Unix epoch.
    pub fn wall_ms(&self) -> u64 {
        self.wall.load(Ordering::SeqCst)
    }

    /// The monotonic clock's reading, in milliseconds.
    pub fn monotonic_ms(&self) -> i64 {
        i64::try_from(self.monotonic.load(Ordering::SeqCst)).unwrap_or(i64::MAX)
    }
}

impl PageClock {
    /// A clock that reads `time`, whose ids are drawn from `seed`.
    pub fn new(time: PageTime, seed: [u8; 32]) -> Self {
        Self {
            time,
            seed,
            drawn: 0,
        }
    }

    /// The incarnation of the page's machine (docs/adr/0150, D6): drawn from the seed its
    /// session's id is drawn from, apart from every id's draw, so it moves no id and two pages
    /// share one only if they share their seed.
    pub fn incarnation(&self) -> sce_rust_runtime::helpers::session_id::Incarnation {
        let mut drawing = Sha256::new();
        drawing.update(self.seed);
        drawing.update(b"incarnation");
        let drawn = drawing.finalize();
        let mut incarnation = [0u8; 16];
        incarnation.copy_from_slice(&drawn[..16]);
        incarnation
    }
}

impl Environment for PageClock {
    fn now_ms(&mut self) -> i64 {
        self.time.monotonic_ms()
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.time.wall_ms()
    }

    /// A UUID v7 (SCE_MESH.md section 7.5, RFC 9562 section 5.7): the wall clock's milliseconds
    /// in its first 48 bits, and the rest drawn from the page's seed and the count of ids drawn,
    /// which no two draws of one seed share.
    fn envelope_id(&mut self) -> [u8; 16] {
        self.drawn = self.drawn.wrapping_add(1);
        let mut drawing = Sha256::new();
        drawing.update(self.seed);
        drawing.update(self.drawn.to_be_bytes());
        let random = drawing.finalize();
        let mut drawn = [0u8; 16];
        drawn[6..].copy_from_slice(&random[..10]);
        uuid_v7(self.time.wall_ms(), drawn)
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// The endpoint of a page's machine.
type PageEndpoint = SharedEndpoint<PageLink, PageClock>;

/// What a page's script asks of the machine its node hosts, whatever its document: the face of
/// [`Page`] the browser node's module exports, one class for every document.
pub trait PageMachine {
    /// [`Page::raise`].
    fn raise(&mut self, name: &str, data: &str, wall_now_ms: u64) -> String;
    /// [`Page::told`].
    fn told(&mut self, tell: &str, wall_now_ms: u64) -> Result<String, PageError>;
    /// [`Page::woken`].
    fn woken(&mut self, wall_now_ms: u64) -> String;
    /// [`Page::snapshot`].
    fn snapshot(&self) -> String;
}

/// The machine of `P`'s document a page's node hosts, on an endpoint whose link is the node.
pub struct Page<P: PersistentPolicy> {
    machine: ServedMachine<P>,
    endpoint: PageEndpoint,
    out: Outgoing,
    time: PageTime,
    /// The snapshot the page was last given.
    shown: Option<String>,
}

impl<P: PersistentPolicy> Page<P> {
    /// The machine of `P`'s document, bound as `table` binds it, built around the policy
    /// `build` writes and served by the operations `register` registers, started at the wall
    /// clock's `wall_now_ms` on an endpoint whose ids are drawn from `seed`. `build` is given the
    /// session's id, drawn from the same seed before any envelope's, and its incarnation, drawn
    /// from the seed too ([`PageClock::incarnation`]): a page's module has no source of
    /// randomness the runtime reads, so a machine there is built under the identity its host
    /// gives (docs/adr/0045; docs/adr/0150, D6), as by the generated
    /// `<Machine>Policy::new_with_identity_in_place`.
    /// `settings` are the node's (JSON): its `server`, which must be the one server the table
    /// dials over `https`, and, for an instance of an open machine, its `instance`, which the
    /// router speaks as. The values it lists as `subscribed` are the ones the binding lists, each
    /// by its record; and `person` asks for people as the binding does.
    /// The effects of the start are the first input's ([`Self::woken`]).
    pub fn start(
        table: &'static Machine,
        settings: &str,
        seed: [u8; 32],
        build: impl for<'s> FnOnce(
            &'s mut MaybeUninit<P>,
            &str,
            sce_rust_runtime::helpers::session_id::Incarnation,
        ) -> Result<&'s mut P, String>,
        register: impl FnOnce(&mut Engine<P>),
        wall_now_ms: u64,
    ) -> Result<Self, PageError> {
        let settings: Value = serde_json::from_str(settings)
            .map_err(|error| PageError::Settings(error.to_string()))?;
        let text = |name: &str| -> Result<Option<String>, PageError> {
            match settings.get(name) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(text)) => Ok(Some(text.clone())),
                Some(_) => Err(PageError::Settings(alloc::format!(
                    "`{name}` is not a text"
                ))),
            }
        };
        let server = text("server")?
            .ok_or_else(|| PageError::Settings("`server` is missing".to_string()))?;
        let instance = text("instance")?;
        let Dialed {
            server: name,
            person,
            subscribed,
        } = dialed(table)?;
        if name != server {
            return Err(PageError::OtherServer {
                table: name,
                settings: server,
            });
        }
        same_subscriptions(&settings, name, subscribed)?;
        asks_for_people(text("person")?.as_deref(), name, person)?;
        let mut router = table
            .router()
            .map_err(|error| PageError::Router(alloc::format!("{error:?}")))?;
        if let Some(instance) = &instance {
            router
                .speak_as_instance(instance)
                .map_err(|error| PageError::Router(alloc::format!("{error:?}")))?;
        }
        let out: Outgoing = Arc::default();
        let time = PageTime::default();
        time.set(wall_now_ms);
        let mut clock = PageClock::new(time.clone(), seed);
        let session_id = uuid_text(&clock.envelope_id());
        let incarnation = clock.incarnation();
        let link = PageLink {
            server,
            subscribed,
            out: Arc::clone(&out),
        };
        let endpoint: PageEndpoint = Arc::new(Mutex::new(Endpoint::new(router, link, clock)));
        let whom = instance.map_or_else(
            || table.name.to_string(),
            |instance| alloc::format!("{}/{instance}", table.name),
        );
        let machine = ServedMachine::start(
            &whom,
            |slot| build(slot, &session_id, incarnation),
            &endpoint,
            register,
            wall_now_ms,
        )
        .map_err(PageError::Start)?;
        Ok(Self {
            machine,
            endpoint,
            out,
            time,
            shown: None,
        })
    }

    /// Raise the event `name` with `data`, its JSON text, as the page's surface hands it: the
    /// effects of the step. An event the document takes from no one is not taken; the surface
    /// offers none.
    pub fn raise(&mut self, name: &str, data: &str, wall_now_ms: u64) -> String {
        self.time.set(wall_now_ms);
        self.machine.raise(name, data, wall_now_ms);
        self.settle(wall_now_ms)
    }

    /// What the node told, `tell`, an object of the JSON its client core tells
    /// ([`crate::https::browser`]), given to the endpoint as the link's event it is: the effects
    /// of the step. A tell of the node's own (`leading`, `joined`, `held`, `persisted`, ...)
    /// says nothing to the endpoint, and is taken with none.
    pub fn told(&mut self, tell: &str, wall_now_ms: u64) -> Result<String, PageError> {
        self.time.set(wall_now_ms);
        if let Some(event) = link_event(tell)? {
            let calls = {
                let mut endpoint = self.endpoint.lock().expect(HELD);
                deliver(&mut endpoint, event);
                endpoint.tick();
                endpoint.take_calls()
            };
            self.machine.drive(calls, wall_now_ms);
        }
        Ok(self.settle(wall_now_ms))
    }

    /// The page's timer came due, or the machine was just made: what is due now is done, and the
    /// effects of the step answered, the start's among them on the first call.
    pub fn woken(&mut self, wall_now_ms: u64) -> String {
        self.time.set(wall_now_ms);
        self.machine.drive(Vec::new(), wall_now_ms);
        self.settle(wall_now_ms)
    }

    /// What the machine publishes now, as the surface's `Snapshot` reads it.
    pub fn snapshot(&self) -> String {
        snapshot_of(self.machine.engine())
    }

    /// Hand the machine what its endpoint has for it until the endpoint has nothing, at most
    /// [`ROUNDS_PER_INPUT`] times, and answer the effects of the step: what the link was given,
    /// the snapshot when it changed, and when the page's timer is due.
    fn settle(&mut self, wall_now_ms: u64) -> String {
        for _ in 0..ROUNDS_PER_INPUT {
            let calls = {
                let mut endpoint = self.endpoint.lock().expect(HELD);
                endpoint.tick();
                endpoint.take_calls()
            };
            if calls.is_empty() {
                break;
            }
            self.machine.drive(calls, wall_now_ms);
        }
        let mut effects = core::mem::take(&mut *self.out.lock().expect(HELD));
        let snapshot = self.snapshot();
        if self.shown.as_ref() != Some(&snapshot) {
            effects.push(json!({ "snapshot": snapshot }));
            self.shown = Some(snapshot);
        }
        effects.push(json!({ "wake": self.due_ms() }));
        Value::Array(effects).to_string()
    }

    /// How long until the machine or its endpoint has something due, in milliseconds.
    fn due_ms(&self) -> Option<u64> {
        let machine = self.machine.engine().time_until_next_scheduled_ms();
        let now = self.time.monotonic_ms();
        let endpoint = self
            .endpoint
            .lock()
            .expect(HELD)
            .next_retry_due_ms()
            .map(|due| u64::try_from(due.saturating_sub(now)).unwrap_or(0));
        match (machine, endpoint) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

impl<P: PersistentPolicy> PageMachine for Page<P> {
    fn raise(&mut self, name: &str, data: &str, wall_now_ms: u64) -> String {
        Page::raise(self, name, data, wall_now_ms)
    }

    fn told(&mut self, tell: &str, wall_now_ms: u64) -> Result<String, PageError> {
        Page::told(self, tell, wall_now_ms)
    }

    fn woken(&mut self, wall_now_ms: u64) -> String {
        Page::woken(self, wall_now_ms)
    }

    fn snapshot(&self) -> String {
        Page::snapshot(self)
    }
}

/// What a page's node is a client of, as the one `https` binding its machine dials says it.
#[derive(Debug, PartialEq, Eq)]
struct Dialed {
    server: &'static str,
    /// Whether an instance may act for nobody; `None` where none acts for a person.
    person: Option<PersonProof>,
    /// The values of the server the binding may subscribe to.
    subscribed: &'static [Subscribed],
}

/// The one server `table` dials over `https`, by a binding whose sends the node's store holds.
fn dialed(table: &'static Machine) -> Result<Dialed, PageError> {
    let mut dialed = table.peers.iter().filter_map(|peer| match &peer.link {
        PeerLink::HttpsDial {
            receipt,
            person,
            subscribed,
            ..
        } => Some((
            Dialed {
                server: peer.name,
                person: *person,
                subscribed,
            },
            matches!(receipt, Receipt::Durable { .. }),
            peer.config.buffer.is_some(),
        )),
        _ => None,
    });
    let (Some((dialed, durable, buffered)), None) = (dialed.next(), dialed.next()) else {
        return Err(PageError::NoServer(table.name));
    };
    if durable {
        return Err(PageError::Durable(dialed.server));
    }
    if buffered {
        return Err(PageError::Buffered(table.name));
    }
    Ok(dialed)
}

/// Whether `stated`, the node's setting `person`, asks for people as the deployment of the binding
/// to `server` does (docs/adr/0117, D11 and the amendment of 2026-12-27). A node may ask more of
/// whoever sits before it than its deployment, a person where one is only accepted, and never less:
/// one that joins for nobody where a person is required is taken by no server, and one that asks for
/// a person where nobody's proof is judged finds nothing to sign them in with.
fn asks_for_people(
    stated: Option<&str>,
    server: &str,
    bound: Option<PersonProof>,
) -> Result<(), PageError> {
    let deployed = match bound {
        None => "acts for no person",
        Some(PersonProof::Required) => "has to prove a person",
        Some(PersonProof::Accepted) => "may prove a person",
    };
    let agrees = match bound {
        None => stated.is_none(),
        Some(PersonProof::Required) => stated == Some("required"),
        Some(PersonProof::Accepted) => true,
    };
    if agrees {
        return Ok(());
    }
    Err(PageError::Settings(alloc::format!(
        "the node's settings say {} of `person`, and by the binding to {server} an instance \
         {deployed} (`members.person.proof`)",
        stated.map_or_else(|| "nothing".to_string(), |word| alloc::format!("{word:?}")),
    )))
}

/// Whether the node's `settings` list as `subscribed` the values the binding to `server` lists,
/// each by the same record: the node presents a value by the record its settings give it, and
/// the machine reads it by the binding's, so the two are one list or the node is refused.
fn same_subscriptions(
    settings: &Value,
    server: &str,
    bound: &[Subscribed],
) -> Result<(), PageError> {
    let mut listed: Vec<(String, String)> = Vec::new();
    match settings.get("subscribed") {
        None | Some(Value::Null) => {}
        Some(Value::Array(entries)) => {
            for entry in entries {
                let field =
                    |name: &str| entry.get(name).and_then(Value::as_str).map(str::to_string);
                let (Some(value), Some(record)) = (field("value"), field("record")) else {
                    return Err(PageError::Settings(
                        "`subscribed` is not an array of objects of `value` and `record`"
                            .to_string(),
                    ));
                };
                listed.push((value, record));
            }
        }
        Some(_) => {
            return Err(PageError::Settings(
                "`subscribed` is not an array of objects of `value` and `record`".to_string(),
            ))
        }
    }
    let mut binding: Vec<(String, String)> = bound
        .iter()
        .map(|subscribed| (subscribed.value.to_string(), subscribed.record.to_string()))
        .collect();
    listed.sort();
    binding.sort();
    if listed != binding {
        let names = |list: &[(String, String)]| -> Vec<String> {
            list.iter().map(|(value, _)| value.clone()).collect()
        };
        return Err(PageError::Settings(alloc::format!(
            "the node's settings subscribe to {:?} and the binding to {server} lists {:?}, each \
             by the record the machine reads it by: a node presents a value by the record its \
             settings give it, so the two are one list",
            names(&listed),
            names(&binding)
        )));
    }
    Ok(())
}

/// What the engine of `P` publishes now, as the surface's `Snapshot` reads it: every state it is
/// in, in document order, its published variables in their saved form, which is their wire form,
/// and whether the last macrostep stopped at the microstep ceiling.
pub fn snapshot_of<P: PersistentPolicy>(engine: &Engine<P>) -> String {
    let mut active = engine.get_active_states();
    active.sort_by_key(|state| P::get_document_order(*state));
    let configuration = active
        .iter()
        .map(|state| Saved::Text(P::get_state_name(*state).to_string()))
        .collect();
    json::write(&Saved::Object(alloc::vec![
        ("configuration".to_string(), Saved::Array(configuration)),
        ("variables".to_string(), Saved::Object(P::published(engine))),
        (
            "truncated".to_string(),
            Saved::Bool(engine.last_macrostep_truncated())
        ),
    ]))
}

/// The link's event a tell of the node is, or `None` for one of the node's own, which says
/// nothing to the endpoint.
pub fn link_event(tell: &str) -> Result<Option<LinkEvent>, PageError> {
    let tell: Value =
        serde_json::from_str(tell).map_err(|error| PageError::Input(error.to_string()))?;
    let text = |name: &str| -> Result<String, PageError> {
        tell.get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| PageError::Input(alloc::format!("the tell has no text `{name}`")))
    };
    let bytes = |text: &str| -> Result<Vec<u8>, PageError> {
        STANDARD
            .decode(text)
            .map_err(|error| PageError::Input(alloc::format!("an envelope is not base64: {error}")))
    };
    let envelopes = || -> Result<Vec<Vec<u8>>, PageError> {
        tell.get("envelopes")
            .and_then(Value::as_array)
            .ok_or_else(|| PageError::Input("the tell has no array `envelopes`".to_string()))?
            .iter()
            .map(|envelope| {
                envelope
                    .as_str()
                    .ok_or_else(|| PageError::Input("an envelope is not a text".to_string()))
                    .and_then(&bytes)
            })
            .collect()
    };
    let kind = text("tell")?;
    Ok(Some(match kind.as_str() {
        "ready" => LinkEvent::Ready(text("peer")?),
        "restarted" => LinkEvent::Restarted(text("peer")?),
        "lost" => LinkEvent::Lost(text("peer")?, text("words")?),
        "interrupted" => LinkEvent::Interrupted(text("peer")?, text("words")?),
        "unauthenticated" => LinkEvent::Unauthenticated(text("peer")?, text("words")?),
        "arrived" => LinkEvent::Received(text("peer")?, bytes(&text("envelope")?)?),
        "refused" => {
            let status = tell
                .get("status")
                .and_then(Value::as_u64)
                .and_then(|status| u16::try_from(status).ok())
                .ok_or_else(|| PageError::Input("the tell has no status".to_string()))?;
            LinkEvent::Refused(
                text("peer")?,
                bytes(&text("envelope")?)?,
                Attempts::default(),
                status,
            )
        }
        "expired" => LinkEvent::Expired(text("peer")?, bytes(&text("envelope")?)?),
        "carried" => LinkEvent::Carried(text("peer")?, envelopes()?),
        "fenced" => LinkEvent::Fenced(text("peer")?, envelopes()?),
        "notified" => LinkEvent::Notified(text("peer")?, text("value")?, text("data")?),
        "unsubscribed" => LinkEvent::Unsubscribed(text("peer")?, text("value")?, text("words")?),
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbound::Delivery;
    use crate::outbound::OutboundBuffer;
    use crate::peers::{HttpsAuthenticator, Instances, Peer};
    use crate::router::{PeerConfig, Responders};

    /// The record of the value `board`: one unsigned field `count`.
    const RECORD: &str = r#"{"record":[["count",false,{"uint":32},null]]}"#;

    /// `board`, the one session's; `list`, keyed by the field `owner` of the subscribe's data.
    const SUBSCRIBED: &[Subscribed] = &[
        Subscribed {
            value: "board",
            key_from: KeyFrom::One,
            record: RECORD,
        },
        Subscribed {
            value: "list",
            key_from: KeyFrom::Field("owner"),
            record: RECORD,
        },
    ];

    fn link() -> PageLink {
        PageLink {
            server: "kit".to_string(),
            subscribed: SUBSCRIBED,
            out: Arc::default(),
        }
    }

    fn effects(link: &PageLink) -> Vec<Value> {
        core::mem::take(&mut *link.out.lock().expect(HELD))
    }

    const CONFIG: PeerConfig = PeerConfig {
        transport: "https",
        buffer: None,
        retry: None,
        stamp_sequence: false,
        delivery: Delivery {
            dedup: true,
            ordered: false,
        },
        responders: Responders::Named(&["kit"]),
        deadline_ms: None,
        reply_events: &[],
        causal: None,
    };

    /// `phone`, dialing `kit` under `receipt` and each server of `more` besides.
    fn table(receipt: Receipt, more: &[&'static str]) -> &'static Machine {
        table_with(CONFIG, receipt, more)
    }

    /// [`table`], each server reached as `config` says.
    fn table_with(config: PeerConfig, receipt: Receipt, more: &[&'static str]) -> &'static Machine {
        let dial = |name: &'static str| Peer {
            name,
            config,
            link: PeerLink::HttpsDial {
                url: "http://127.0.0.1:4100",
                authenticator: HttpsAuthenticator::Key,
                hold_ms: 2_000,
                verify: None,
                receipt,
                person: Some(PersonProof::Accepted),
                subscribed: SUBSCRIBED,
            },
        };
        let peers: Vec<Peer> = core::iter::once("kit")
            .chain(more.iter().copied())
            .map(dial)
            .collect();
        Box::leak(Box::new(Machine {
            name: "phone",
            dedup_window: 64,
            gap_timeout_ms: 50,
            peers: Box::leak(peers.into_boxed_slice()),
            open_peers: &[],
            instances: Instances::One,
            sessions: None,
        }))
    }

    /// docs/adr/0117, D11: what the machine sends its server is an envelope the node accepts,
    /// as it was written, and what it would send any other peer is refused, since the node
    /// reaches its server alone. Red if `transmit` hands the node an envelope for another
    /// peer, or hands it the bytes in any spelling but standard base64.
    #[test]
    fn the_node_carries_what_the_machine_sends_its_server_and_nothing_else() {
        let mut link = link();
        assert_eq!(link.transmit("kit", &[1, 2, 255]), Ok(()));
        assert_eq!(effects(&link), [json!({ "send": "AQL/" })]);
        let refused = link
            .transmit("other", &[1])
            .expect_err("another peer is refused");
        assert!(!refused.retryable, "sending again reaches no other peer");
        assert!(
            effects(&link).is_empty(),
            "nothing is carried to another peer"
        );
        assert!(link.transmit_to("kit", "a", &[1]).is_err());
    }

    /// docs/adr/0152, D6: a subscribe the machine sends its server is the node's, with the
    /// session's key read from the data where the publisher keys its sessions by a field of it,
    /// and none where it does not; one of a value the binding does not list, or whose data names
    /// no session, is refused, and the endpoint raises it as a failed send. A subscribe to
    /// another peer is not the node's. Red if `ask` names a key for `KeyFrom::One`, reads no key
    /// for `KeyFrom::Field`, or hands the node a value the binding does not list.
    #[test]
    fn a_subscribe_is_the_nodes_with_the_key_of_its_session() {
        let mut link = link();
        let board = ValueAsk::of("event.subscribe.board", "{}").expect("an ask");
        assert_eq!(link.subscribe("kit", &board), Some(Ok(())));
        let ends = ValueAsk::of("event.unsubscribe.list", r#"{"owner":"ann"}"#).expect("an ask");
        assert_eq!(link.subscribe("kit", &ends), Some(Ok(())));
        assert_eq!(
            effects(&link),
            [
                json!({ "subscribe": { "value": "board", "session_key": null, "ends": false } }),
                json!({ "subscribe": { "value": "list", "session_key": "ann", "ends": true } }),
            ]
        );
        let unlisted = ValueAsk::of("event.subscribe.chat", "{}").expect("an ask");
        assert!(matches!(link.subscribe("kit", &unlisted), Some(Err(_))));
        let keyless = ValueAsk::of("event.subscribe.list", "{}").expect("an ask");
        assert!(matches!(link.subscribe("kit", &keyless), Some(Err(_))));
        assert!(
            effects(&link).is_empty(),
            "a refused subscribe reaches the node"
        );
        assert_eq!(link.subscribe("other", &board), None);
    }

    /// What the node tells is the link's event it is, each envelope read from standard base64,
    /// and a tell of the node's own says nothing to the endpoint. Red if `link_event` reads an
    /// arrival as anything but `Received`, drops a fence's envelopes, or refuses a tell of the
    /// node's own.
    #[test]
    fn each_tell_of_the_node_is_the_link_event_it_is() {
        let told = |tell: Value| link_event(&tell.to_string()).expect("a tell");
        assert_eq!(
            told(json!({ "tell": "arrived", "peer": "kit", "envelope": "AQL/" })),
            Some(LinkEvent::Received(
                "kit".to_string(),
                alloc::vec![1, 2, 255]
            ))
        );
        assert_eq!(
            told(json!({ "tell": "fenced", "peer": "kit", "envelopes": ["AQ==", "Ag=="] })),
            Some(LinkEvent::Fenced(
                "kit".to_string(),
                alloc::vec![alloc::vec![1], alloc::vec![2]]
            ))
        );
        assert_eq!(
            told(json!({ "tell": "notified", "peer": "kit", "value": "board", "data": "{}" })),
            Some(LinkEvent::Notified(
                "kit".to_string(),
                "board".to_string(),
                "{}".to_string()
            ))
        );
        assert_eq!(
            told(json!({ "tell": "refused", "peer": "kit", "envelope": "AQ==", "status": 404 })),
            Some(LinkEvent::Refused(
                "kit".to_string(),
                alloc::vec![1],
                Attempts::default(),
                404
            ))
        );
        assert_eq!(
            told(json!({ "tell": "expired", "peer": "kit", "envelope": "AQ==" })),
            Some(LinkEvent::Expired("kit".to_string(), alloc::vec![1]))
        );
        assert_eq!(
            told(json!({ "tell": "lost", "peer": "kit", "words": "gone" })),
            Some(LinkEvent::Lost("kit".to_string(), "gone".to_string()))
        );
        assert_eq!(
            told(json!({ "tell": "ready", "peer": "kit" })),
            Some(LinkEvent::Ready("kit".to_string()))
        );
        for own in ["leading", "joined", "persisted", "held"] {
            assert_eq!(
                told(json!({ "tell": own })),
                None,
                "{own} reached the endpoint"
            );
        }
        assert!(link_event(r#"{"tell":"arrived","peer":"kit","envelope":"%%"}"#).is_err());
        assert!(link_event(r#"{"tell":"fenced","peer":"kit"}"#).is_err());
        assert!(link_event("not json").is_err());
    }

    /// SCE_MESH.md section 7.5: each id the endpoint draws is a UUID v7 of the wall clock the
    /// page gave, and none repeats; the monotonic clock never goes back when the wall clock does.
    /// Red if `envelope_id` writes no version or variant, or draws the same id twice of one seed,
    /// or `PageTime::set` moves the monotonic clock back.
    #[test]
    fn an_id_is_a_uuid_v7_of_the_wall_clock_and_never_repeats() {
        let time = PageTime::default();
        time.set(0x0123_4567_89ab);
        let mut clock = PageClock::new(time.clone(), [7; 32]);
        let first = clock.envelope_id();
        let second = clock.envelope_id();
        assert_ne!(first, second);
        for id in [first, second] {
            assert_eq!(&id[..6], &[0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
            assert_eq!(id[6] >> 4, 7, "the version is 7");
            assert_eq!(id[8] >> 6, 0b10, "the variant is RFC 9562's");
        }
        time.set(0x0123_4567_0000);
        assert_eq!(clock.now_unix_ms(), 0x0123_4567_0000);
        assert_eq!(
            clock.now_ms(),
            0x0123_4567_89ab,
            "the monotonic clock went back"
        );
    }

    /// docs/adr/0117, D11: a page's node is the client of one server, the one its peer table
    /// dials, and keeps no checkpoint of its machine, so a table that dials none or more than
    /// one, or dials under `receipt: durable`, is refused by name. Red if `dialed` takes the
    /// first of two servers, or a durable binding.
    #[test]
    fn a_page_dials_one_server_and_no_durable_binding() {
        assert_eq!(
            dialed(table(Receipt::Transport, &[])),
            Ok(Dialed {
                server: "kit",
                person: Some(PersonProof::Accepted),
                subscribed: SUBSCRIBED,
            })
        );
        assert_eq!(
            dialed(table(Receipt::Transport, &["other"])),
            Err(PageError::NoServer("phone"))
        );
        let durable = Receipt::Durable {
            window: 256,
            retry_ms: 1_000,
        };
        assert_eq!(dialed(table(durable, &[])), Err(PageError::Durable("kit")));
    }

    /// docs/adr/0117, point 9 of the amendment of 2026-12-27: what a page's machine sends while the
    /// server is not reached waits in the node's store alone, so a machine whose router would hold it
    /// is refused, and the words say what to remove. Red if `dialed` takes a binding with a buffer.
    #[test]
    fn a_page_takes_no_machine_that_holds_its_sends_itself() {
        let buffered = PeerConfig {
            buffer: Some(OutboundBuffer {
                max_pending: 8,
                max_age_ms: 0,
            }),
            ..CONFIG
        };
        let refused = dialed(table_with(buffered, Receipt::Transport, &[]))
            .expect_err("a buffer would hold what the node counts");
        assert_eq!(refused, PageError::Buffered("phone"));
        assert!(refused
            .to_string()
            .contains("remove `outbound_buffer:` from phone in deploy.yaml"));
    }

    /// docs/adr/0117, D11 and the amendment of 2026-12-27: a page's node asks for people as its
    /// machine's deployment does, or for a person where one may act for nobody. Red if a node that
    /// joins for nobody is taken where a person is required, or one that asks for a person where no
    /// server judges a proof.
    #[test]
    fn the_nodes_settings_ask_for_people_as_the_deployment_does() {
        use PersonProof::{Accepted, Required};
        let (required, accepted) = (Some("required"), Some("accepted"));
        for (bound, stated, taken) in [
            (None, None, true),
            (None, accepted, false),
            (None, required, false),
            (Some(Accepted), None, true),
            (Some(Accepted), accepted, true),
            (Some(Accepted), required, true),
            (Some(Required), None, false),
            (Some(Required), accepted, false),
            (Some(Required), required, true),
        ] {
            let judged = asks_for_people(stated, "kit", bound);
            assert_eq!(
                judged.is_ok(),
                taken,
                "{stated:?} under {bound:?}: {judged:?}"
            );
        }
    }

    /// docs/adr/0152, D6 and D7: the node presents each value by the record its settings give
    /// it, and the machine reads it by its binding's, so the two lists are one. Red if
    /// `same_subscriptions` compares the names alone, admits a value the binding does not list,
    /// or refuses the same list given in another order.
    #[test]
    fn the_nodes_settings_subscribe_to_what_the_binding_lists() {
        let entry = |value: &str, record: &str| json!({ "value": value, "record": record });
        let both = json!({ "subscribed": [entry("list", RECORD), entry("board", RECORD)] });
        assert_eq!(same_subscriptions(&both, "kit", SUBSCRIBED), Ok(()));
        assert_eq!(same_subscriptions(&json!({}), "kit", &[]), Ok(()));
        let other_record = json!({ "subscribed": [entry("board", "{}"), entry("list", RECORD)] });
        assert!(matches!(
            same_subscriptions(&other_record, "kit", SUBSCRIBED),
            Err(PageError::Settings(_))
        ));
        let one_more = json!({
            "subscribed": [entry("board", RECORD), entry("list", RECORD), entry("chat", RECORD)]
        });
        assert!(same_subscriptions(&one_more, "kit", SUBSCRIBED).is_err());
        assert!(same_subscriptions(&json!({}), "kit", SUBSCRIBED).is_err());
        let malformed = json!({ "subscribed": [{ "value": "board" }] });
        assert!(same_subscriptions(&malformed, "kit", SUBSCRIBED).is_err());
    }
}
