// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A world: several generated machines, each on its own Mesh endpoint, joined by
//! a network this crate owns.
//!
//! The scenarios every backend replays judge one machine at a time. They cannot
//! say whether machines that talk to each other still agree once the network
//! between them is slow, loses a link, delivers twice, or a machine is
//! restarted. A [`World`] runs them together in one process so that can be
//! asked, and so that the answer is the same every time it is asked:
//!
//! * **Time is virtual.** Every engine runs on `SceClock::Manual` and every
//!   endpoint reads one shared [`Clock`]. Nothing waits; the world jumps to the
//!   next thing that happens.
//! * **Every random choice is drawn from the seed** ([`Rng`]): delays, losses,
//!   duplicates, the ids and retry jitter of each endpoint. A failing run is
//!   replayed by its seed.
//! * **The seams are the ones the machines already have.** A `<send>` to a peer
//!   reaches the endpoint as the runtime's `HostSendRequest`; what the endpoint
//!   transmits goes through the host core's `Transport` and `Environment`, which
//!   it leaves open for a host to supply. This crate adds no seam and changes no
//!   machine: a machine in a world is the machine that ships.
//!
//! What a link does is the Mesh core's to answer, not this crate's. A link that is
//! down refuses a transmission as a transport does (retryable), so the core backs
//! off and sends again (§mesh-10.10); an envelope in flight when its link goes
//! down is failed back to its sender as a closed link fails one (§mesh-18.3).
//! A link may also lose or duplicate an envelope silently, as a transport that
//! does not order or deliver once does, which is what the core's duplicate
//! suppression (§mesh-10.5) answers. A link keeps the order its envelopes were
//! sent in, as a WebSocket does, however much their delays are spread; one that
//! does not ([`World::reorder`]) is the case the Mesh core orders for. A topic
//! ([`World::topic`]) is the one-to-many a machine sends to by one name, and a group
//! ([`World::group`]) the many-to-many every member sends to and reads by one name, as
//! the group of a causal binding is (docs/adr/0085, section 3.2). The host of a causal
//! binding is the world's: it starts the layer ([`World::start_causal`]), commits each
//! change the layer accepts, and wakes for the vector a layer with work is owed.
//!
//! Machines whose sessions are kept in one store send to each other through it
//! (docs/adr/0182), and the store is no link. A session of a keyed pool is an actor named as the
//! store names it ([`World::add_session`]); the world keeps its checkpoint after each drive, and
//! the write appends what it sent a machine bound over the store to the queue of the two, from
//! which the session the envelope names takes it in. A queue loses, repeats and reorders nothing,
//! and no partition reaches it: when each envelope is taken in is drawn from the seed
//! ([`World::store_delay`]), and that is all the promise of the binding leaves the store
//! (docs/formal/ReceiptService.tla, and docs/formal/OrderService.tla durable). A monitor is shown
//! each envelope appended and each taken in, as [`Fate::Queued`] and [`Fate::Taken`].
//!
//! A machine's host may also stand in front of what the machine sends ([`World::set_host`],
//! a [`Host`]): every `<send>` the machine makes to a Mesh route is shown to it first, and a
//! route the host serves itself is answered there and never reaches the network. That is
//! where a host that keeps a journal is put (docs/adr/0093, section 3.1): a copy of a shared
//! list offers each change it makes on the route `#journal`, and its host gives the change
//! to the layer, commits it with the verdict, and gives the copy the verdict back, in the
//! one call. A verdict that host took is not committed again by the world.
//!
//! An actor need not be a Rust machine. [`World::add_external`] hosts one that runs in
//! another process, such as a generated Kotlin machine in a JVM, behind the same Mesh
//! endpoint: the world owns time, the network and the endpoint, and the process owns the
//! machine and is driven over a line protocol ([`external`]). Copies in different
//! languages then exchange real traffic through the one simulated network, and the
//! oracles that read that network judge them together.
//!
//! What the network does is shown to the monitors a test sets ([`World::watch`]), as a
//! runtime-verification monitor is shown the events of the system it observes: each
//! envelope handed to a link, lost, cut, delivered or delivered again is one [`Event`], and
//! each monitor keeps the state its property needs and no more (the changes a list was
//! sent, once each; how many envelopes of a kind the network carried). The whole record, every
//! line with its bytes, is one such monitor, a [`Recorder`], which a world keeps only when a
//! test asks for it ([`World::keep_record`]): a run of many machines carries traffic that
//! grows faster than what its properties need, and a world that kept every envelope for the
//! life of its run would hold all of it.
//!
//! ⚠ The Mesh core takes the first sequence number it sees from a sender as the
//! start of that sender's stream. An envelope cut in flight before any other has
//! arrived, and sent again later, is below that start by then and is dropped for
//! good, so a run that orders its bindings begins by delivering one envelope each
//! way (the row tests do).
//!
//! A run can be read back one machine at a time ([`World::add_read`],
//! [`World::record_of`]): every event a machine was given from outside, by its host
//! or by a peer, in the order it took them, with what it held and what it sent its
//! peers after each. That is the form of the scenarios every backend replays
//! (docs/SCE_ACCEPTED_SUBSET.md §2.15), so a run of several machines becomes one
//! scenario for each of them, and the engines that cannot run in this world are
//! held to what the machines did in it.
//!
//! A machine that waits on a clock is recorded with the time that passed: the
//! world's time that moved between two events a machine took is a step of its own
//! (`advance_ms`), so a delayed send that came due in it is replayed by the same
//! wait. ⚠ A wait is one step however many times the world's time moved in it, as
//! a scenario cannot say more, so a delayed send whose delivery arms another that
//! falls due in the same wait is not replayed as the world ran it; the machines of
//! this world arm one delayed send from an event, and none from a delivery.
//!
//! ⚠ Not modelled yet: a request's deadline and an ordering gap's timeout are
//! observed when the world's time reaches them by another thing happening; a
//! world that is otherwise quiet does not wake for them.
//!
//! Beside a world stands the simulation host of docs/adr/0178 ([`sim::Host`]):
//! generated machines and the posters to their doors, run in one thread on a
//! clock the host owns, each step chosen from a seed or named by a script, and
//! every run written as a schedule that the C11 lane's host writes byte for
//! byte of the same run.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use sce_rust_mesh::causal::{CausalLayer, Start};
use sce_rust_mesh::checkpoint::Append;
use sce_rust_mesh::endpoint::{
    self, Admission, CausalVerdict, Endpoint, EngineCall, Environment, Sealer, Sending,
    SharedEndpoint, Transport, TransportFailure,
};
use sce_rust_mesh::outbound::Attempts;
use sce_rust_mesh::peers::{store_session, store_session_of};
use sce_rust_mesh::router::Router;
use sce_rust_runtime::{Engine, HostSendRequest, HostSendResponse, SceClock, StatePolicy};

pub mod external;
use external::{ExternalActor, ExternalMachine};

pub mod sim;

/// How many times a machine's queues and its endpoint are drained in a row
/// before the world calls the machine a loop. A machine that answers itself
/// without end is a defect to report, not a world to hang.
const PUMP_LIMIT: usize = 10_000;

/// The ticks a machine with a scheduler is given to settle: one round to take
/// what arrived and one to report a child's end, with margin. The same number the
/// scenarios replay with.
const SETTLE_TICKS: usize = 5;

/// The wall-clock time at the world's origin, in milliseconds since the Unix
/// epoch. A request's deadline is written on this clock (§mesh-9.5); the value
/// only has to be one every endpoint agrees on.
const UNIX_ORIGIN_MS: u64 = 1_700_000_000_000;

/// A deterministic generator: the same seed draws the same sequence on every
/// platform. Its draws are those of the simulation host's generator
/// ([`sim::SplitMix64`]), which is the one SplitMix64 of this crate.
#[derive(Debug, Clone)]
pub struct Rng(sim::SplitMix64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(sim::SplitMix64::new(seed))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0.draw()
    }

    /// A number in `0..n`, the remainder of one draw; `0` for an `n` of zero.
    ///
    /// Not [`sim::SplitMix64::below`], which refuses the draws a remainder
    /// favours: every world run and every test that drew from a seed drew
    /// these numbers, and a failing run is replayed by its seed, so they stay
    /// the numbers that seed gives. A world's choices of its network are the
    /// rows `link` and `mesh` of docs/adr/0178, D2, whose hosts come in later
    /// order steps of that record and draw as the simulation host draws.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            0
        } else {
            self.next_u64() % n
        }
    }
}

/// The world's time, in milliseconds from its origin. Shared by every endpoint.
#[derive(Debug, Clone, Default)]
pub struct Clock(Arc<AtomicI64>);

impl Clock {
    pub fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn set(&self, ms: i64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

/// What happened to an envelope on the network, for a run to be read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// Handed to the network by `from`, to arrive at `due_ms`.
    Sent { due_ms: i64 },
    /// Arrived at `to`.
    Delivered,
    /// Never arrived: the link lost it silently.
    Lost,
    /// In flight when its link went down; failed back to its sender.
    Cut,
    /// Delivered a second time by the link.
    Duplicated { due_ms: i64 },
    /// Appended by the write that kept the checkpoint of the session `from` to the queue of a
    /// binding over the store, for the session `to`, which takes it in at `due_ms`
    /// (docs/adr/0182, D2). A queue loses, repeats and reorders nothing.
    Queued { due_ms: i64 },
    /// Taken in from its queue by the session `to` (docs/adr/0182, D3).
    Taken,
}

/// One line of a run's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traced {
    pub at_ms: i64,
    pub from: String,
    pub to: String,
    pub fate: Fate,
    pub bytes: Vec<u8>,
}

impl Traced {
    /// This line as a monitor is shown it, so that a property a monitor checks as a run goes
    /// can be checked again over a record kept of it.
    pub fn event(&self) -> Event<'_> {
        Event {
            at_ms: self.at_ms,
            from: &self.from,
            to: &self.to,
            fate: &self.fate,
            bytes: &self.bytes,
        }
    }
}

/// One thing that happened to an envelope on the network, as a [`Monitor`] is shown it: a
/// line of the run's record, borrowed for the moment it is shown.
#[derive(Debug, Clone, Copy)]
pub struct Event<'a> {
    pub at_ms: i64,
    pub from: &'a str,
    pub to: &'a str,
    pub fate: &'a Fate,
    pub bytes: &'a [u8],
}

impl Event<'_> {
    /// This event as a line of the record, owning what it borrows.
    pub fn to_traced(self) -> Traced {
        Traced {
            at_ms: self.at_ms,
            from: self.from.to_string(),
            to: self.to.to_string(),
            fate: self.fate.clone(),
            bytes: self.bytes.to_vec(),
        }
    }
}

/// A monitor of a world's network: it is shown every [`Event`] from the moment it is set
/// ([`World::watch`]), in the order they happen, and keeps what the property it checks needs.
/// What it keeps is read between runs, through the handle the world gave back.
pub trait Monitor: Send {
    fn observe(&mut self, event: &Event<'_>);
}

/// A monitor a world shows its network to, as the test that set it holds it.
pub struct Watched<M>(Arc<Mutex<M>>);

impl<M> Clone for Watched<M> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<M> Watched<M> {
    /// The monitor, to read what it kept. Held while the world runs, it would keep the world
    /// from showing the monitor what happens; read it between runs.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, M> {
        self.0.lock().expect("a monitor is never left mid-update")
    }
}

/// The monitor that keeps every line, bytes and all: the run's record, which a test reads back
/// whole, replays envelopes from, or compares with another run's ([`World::keep_record`]).
#[derive(Debug, Default)]
pub struct Recorder {
    lines: Vec<Traced>,
}

impl Recorder {
    /// Every line kept, in the order it happened.
    pub fn lines(&self) -> &[Traced] {
        &self.lines
    }
}

impl Monitor for Recorder {
    fn observe(&mut self, event: &Event<'_>) {
        self.lines.push(event.to_traced());
    }
}

/// A monitor as the network shows it each event, and as the world finds it again by its type.
struct Watch {
    monitor: Arc<Mutex<dyn Monitor>>,
    handle: Box<dyn Any + Send>,
}

/// An envelope on its way.
struct Flight {
    from: String,
    to: String,
    /// The binding the receiver's endpoint knows it by: the sender's name, or the
    /// name of the group it was sent to, which every member binds and reads.
    via: String,
    due_ms: i64,
    seq: u64,
    bytes: Vec<u8>,
    /// What a cut in flight fails back to the sender: for a transmission to a peer, the
    /// attempts made to send it before this one, which the sender's endpoint counts on
    /// from (SCE_MESH.md section 16.7 row 3). `None` for one copy of what was published to
    /// a topic or a group, which a cut loses, as a datagram is lost: the publisher sent to
    /// the topic, not to this receiver, and has nothing to send again to it.
    back: Option<Attempts>,
}

/// What one direction of a link does.
#[derive(Debug, Clone, Copy)]
struct Link {
    up: bool,
    latency_ms: i64,
    jitter_ms: i64,
    /// Whether envelopes arrive in the order they were sent, however much the delay
    /// of each is spread: a WebSocket does, and so does any transport that is one
    /// ordered stream. A link that does not is one a deployment has to tell the Mesh
    /// core to order for it.
    fifo: bool,
    /// Percent of envelopes lost silently.
    loss_pct: u64,
    /// Percent of envelopes delivered twice.
    duplicate_pct: u64,
}

/// An envelope in the queue of a binding over the store (docs/adr/0182): appended by the write
/// that kept the checkpoint of the session `from`, and taken in by the session `to` at `due_ms`.
/// The sessions are named as the world names their actors, `<machine>/<key>`.
struct Row {
    from: String,
    to: String,
    /// The machine and the key of the sending session, which the receiving session is told the
    /// envelope is from (docs/adr/0182, D4).
    machine: String,
    key: String,
    due_ms: i64,
    seq: u64,
    bytes: Vec<u8>,
}

/// How long an envelope waits in a queue of the store before it is taken in
/// ([`World::store_delay`]).
#[derive(Debug, Clone, Copy)]
struct StoreDelay {
    latency_ms: i64,
    jitter_ms: i64,
}

impl Default for StoreDelay {
    fn default() -> Self {
        Self {
            latency_ms: 1,
            jitter_ms: 0,
        }
    }
}

impl Default for Link {
    fn default() -> Self {
        Self {
            up: true,
            latency_ms: 1,
            jitter_ms: 0,
            fifo: true,
            loss_pct: 0,
            duplicate_pct: 0,
        }
    }
}

struct NetState {
    flights: Vec<Flight>,
    links: BTreeMap<(String, String), Link>,
    /// When the last envelope put on each directed link is due, so the next one on a
    /// link that keeps order is due no earlier.
    last_due: BTreeMap<(String, String), i64>,
    /// The topics, by publisher and name: who each is delivered to.
    topics: BTreeMap<(String, String), Vec<String>>,
    /// The groups, by name: their members, each of which sends to the group and
    /// reads it ([`World::group`]).
    groups: BTreeMap<String, Vec<String>>,
    /// The envelopes in the queues of the store that no session has taken in yet.
    rows: Vec<Row>,
    /// When the last envelope of each stream of the store, by its sending and its receiving
    /// session, is taken in, so the next one of the stream is taken in no earlier.
    last_taken: BTreeMap<(String, String), i64>,
    store_delay: StoreDelay,
    rng: Rng,
    next_seq: u64,
    /// The monitors, in the order they were set.
    monitors: Vec<Watch>,
}

/// The network every transport of a world sends into.
#[derive(Clone)]
struct Network(Arc<Mutex<NetState>>);

impl Network {
    fn new(seed: u64) -> Self {
        Self(Arc::new(Mutex::new(NetState {
            flights: Vec::new(),
            links: BTreeMap::new(),
            last_due: BTreeMap::new(),
            topics: BTreeMap::new(),
            groups: BTreeMap::new(),
            rows: Vec::new(),
            last_taken: BTreeMap::new(),
            store_delay: StoreDelay::default(),
            rng: Rng::new(seed),
            next_seq: 0,
            monitors: Vec::new(),
        })))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, NetState> {
        self.0.lock().expect("the network is never left mid-update")
    }
}

/// An actor's way onto the network: what its endpoint transmits is queued as a
/// flight, after the link's latency, unless the link is down.
pub struct SimTransport {
    from: String,
    net: Network,
    clock: Clock,
}

impl NetState {
    /// Show every monitor what happened to the envelope `bytes` from `from` to `to`.
    fn emit(&self, at_ms: i64, from: &str, to: &str, fate: &Fate, bytes: &[u8]) {
        let event = Event {
            at_ms,
            from,
            to,
            fate,
            bytes,
        };
        for watch in &self.monitors {
            watch
                .monitor
                .lock()
                .expect("a monitor is never left mid-update")
                .observe(&event);
        }
    }

    /// Put one envelope on the link from `from` to `to`, as the link treats it: lost,
    /// delivered once, or delivered twice, each after its latency and a jitter drawn
    /// from the seed. `via` is the binding the receiver knows it by, and `back` is what a
    /// cut fails back to the sender ([`Flight::back`]).
    fn carry(
        &mut self,
        now: i64,
        from: &str,
        to: &str,
        via: &str,
        bytes: &[u8],
        back: Option<Attempts>,
    ) {
        let direction = (from.to_string(), to.to_string());
        // Only a topic gets here with a link that is missing or down: a transmission to
        // a peer is refused before it, so the link is there and up.
        let Some(link) = self.links.get(&direction).copied().filter(|link| link.up) else {
            self.emit(now, from, to, &Fate::Lost, bytes);
            return;
        };
        if self.rng.below(100) < link.loss_pct {
            self.emit(now, from, to, &Fate::Lost, bytes);
            return;
        }
        let deliveries = if self.rng.below(100) < link.duplicate_pct {
            2
        } else {
            1
        };
        for copy in 0..deliveries {
            let jitter = i64::try_from(
                self.rng
                    .below(u64::try_from(link.jitter_ms + 1).unwrap_or(1)),
            )
            .unwrap_or(0);
            let mut due_ms = now + link.latency_ms + jitter;
            if link.fifo {
                due_ms = due_ms.max(self.last_due.get(&direction).copied().unwrap_or(0));
            }
            self.last_due.insert(direction.clone(), due_ms);
            let seq = self.next_seq;
            self.next_seq += 1;
            self.flights.push(Flight {
                from: from.to_string(),
                to: to.to_string(),
                via: via.to_string(),
                due_ms,
                seq,
                bytes: bytes.to_vec(),
                back,
            });
            let fate = if copy == 0 {
                Fate::Sent { due_ms }
            } else {
                Fate::Duplicated { due_ms }
            };
            self.emit(now, from, to, &fate, bytes);
        }
    }

    /// Append to the queues of the store what the write that kept the checkpoint of the session
    /// `from` appends, `appends` (docs/adr/0182, D2), each to be taken in by the session it names
    /// after the store's delay and a jitter drawn from the seed, and no earlier than what the same
    /// stream holds before it (D8). When each envelope is taken in is what the promise of the
    /// binding leaves the store (docs/formal/ReceiptService.tla, and docs/formal/OrderService.tla
    /// durable): every envelope committed is taken in once, in the order its stream was sent, and
    /// none is lost. That is all the world draws. Refused, with nothing appended, when `from` is
    /// not named as a session is.
    fn append(&mut self, now: i64, from: &str, appends: Vec<Append>) -> Result<(), String> {
        if appends.is_empty() {
            return Ok(());
        }
        let Some((machine, key)) = store_session_of(from) else {
            return Err(
                "it sent over the store and is no session of a pool (add it with add_session), \
                 so the envelopes it sent are lost"
                    .to_string(),
            );
        };
        let delay = self.store_delay;
        for append in appends {
            let to = store_session(&append.receiver, &append.key);
            let jitter = i64::try_from(
                self.rng
                    .below(u64::try_from(delay.jitter_ms + 1).unwrap_or(1)),
            )
            .unwrap_or(0);
            let stream = (from.to_string(), to.clone());
            let due_ms = (now + delay.latency_ms + jitter)
                .max(self.last_taken.get(&stream).copied().unwrap_or(0));
            self.last_taken.insert(stream, due_ms);
            let seq = self.next_seq;
            self.next_seq += 1;
            self.emit(now, from, &to, &Fate::Queued { due_ms }, &append.envelope);
            self.rows.push(Row {
                from: from.to_string(),
                to,
                machine: machine.to_string(),
                key: key.clone(),
                due_ms,
                seq,
                bytes: append.envelope,
            });
        }
        Ok(())
    }
}

impl Transport for SimTransport {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        self.transmit_attempt(peer, Sending::new(bytes))
    }

    /// A transmission to a peer is queued as a flight with its attempts, which a cut fails
    /// back with it; a copy published to a topic or a group keeps none.
    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        let Sending {
            bytes, attempts, ..
        } = sending;
        let now = self.clock.now_ms();
        let mut net = self.net.lock();
        // A group the sender is a member of is a topic every member publishes to: each
        // other member is reached over its own link, and reads the copy by the group's
        // name, the one binding a member reads the group by.
        let members = net
            .groups
            .get(peer)
            .filter(|members| members.contains(&self.from))
            .cloned();
        if let Some(members) = members {
            for member in members.iter().filter(|member| **member != self.from) {
                net.carry(now, &self.from, member, peer, bytes, None);
            }
            return Ok(());
        }
        let topic = (self.from.clone(), peer.to_string());
        if let Some(subscribers) = net.topics.get(&topic).cloned() {
            // A topic is not one link: each subscriber is reached by its own, which
            // loses, repeats and delays its copy as it does anything else it carries,
            // and a subscriber whose link is down is not reached at all. Nothing is
            // refused and nothing is sent again, since what is published to a topic
            // is not addressed to anyone in particular.
            for subscriber in subscribers {
                net.carry(now, &self.from, &subscriber, &self.from, bytes, None);
            }
            return Ok(());
        }
        let link = net
            .links
            .get(&topic)
            .copied()
            .ok_or_else(|| TransportFailure {
                retryable: false,
                message: Some(format!("no link from {} to {peer}", self.from)),
                queue_full: None,
            })?;
        if !link.up {
            return Err(TransportFailure {
                retryable: true,
                message: Some(format!("the link from {} to {peer} is down", self.from)),
                queue_full: None,
            });
        }
        net.carry(now, &self.from, peer, &self.from, bytes, Some(attempts));
        Ok(())
    }

    /// One member of a group, reached over the one link between the two and read by the
    /// group's name, as the member reads what the group carries: the answer to a vector, which
    /// goes to the member that sent it alone (docs/adr/0085, section 3.4). Like a copy of what
    /// the group carries it is lost on a link that is down, and not failed back. A member that
    /// is not another member of a group the sender is in is refused.
    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        let now = self.clock.now_ms();
        let mut net = self.net.lock();
        let reaches = member != self.from
            && net.groups.get(peer).is_some_and(|members| {
                members.contains(&self.from) && members.iter().any(|other| other == member)
            });
        if !reaches {
            return Err(TransportFailure {
                retryable: false,
                message: Some(format!(
                    "{member} is no other member of a group {} sends to as {peer}",
                    self.from
                )),
                queue_full: None,
            });
        }
        net.carry(now, &self.from, member, peer, bytes, None);
        Ok(())
    }
}

/// An actor's time and randomness: the world's clock, and ids and jitter drawn
/// from the seed and the actor's name.
pub struct SimEnvironment {
    clock: Clock,
    rng: Rng,
}

impl Environment for SimEnvironment {
    fn now_ms(&mut self) -> i64 {
        self.clock.now_ms()
    }

    fn now_unix_ms(&mut self) -> u64 {
        UNIX_ORIGIN_MS.saturating_add(u64::try_from(self.clock.now_ms()).unwrap_or(0))
    }

    /// A UUID v7 (§mesh-7.5): the millisecond clock, then drawn bits.
    fn envelope_id(&mut self) -> [u8; 16] {
        let ms = u64::try_from(self.clock.now_ms()).unwrap_or(0);
        let (a, b) = (self.rng.next_u64(), self.rng.next_u64());
        let mut id = [0u8; 16];
        id[..6].copy_from_slice(&ms.to_be_bytes()[2..]);
        id[6..14].copy_from_slice(&a.to_be_bytes());
        id[14..].copy_from_slice(&b.to_be_bytes()[..2]);
        id[6] = 0x70 | (id[6] & 0x0F);
        id[8] = 0x80 | (id[8] & 0x3F);
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        i64::try_from(self.rng.next_u64() >> 1).unwrap_or(0)
    }
}

/// A name hashed to a number, so two actors of one world draw different ids from
/// one seed (FNV-1a).
fn hash_name(name: &str) -> u64 {
    name.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

type ActorEndpoint = SharedEndpoint<SimTransport, SimEnvironment>;

/// A machine's Mesh endpoint in a world, as a [`Host`] is handed it.
pub type MeshEndpoint = Endpoint<SimTransport, SimEnvironment>;

/// What a machine's host does with a `<send>` the machine makes to a Mesh route, before
/// the machine's endpoint is given it ([`World::set_host`]).
///
/// A route the host serves itself, such as the `#journal` a copy of a shared list offers
/// its changes on (docs/adr/0093, section 3.1), is answered here: the host may act on the
/// machine's endpoint (send in the machine's name, take the verdicts of its causal layers,
/// report a journal record committed) and answers with the events the machine is given
/// back, in order, on its external queue. A send to any other route the host hands to
/// `endpoint.send` as it came, and answers with nothing.
pub trait Host: Send {
    fn send(
        &mut self,
        request: HostSendRequest,
        endpoint: &mut MeshEndpoint,
    ) -> Vec<HostSendResponse>;
}

/// A host as the machine's send handler and the world share it.
type SharedHost = Arc<Mutex<Box<dyn Host>>>;

/// Serve the machine of `engine` with `endpoint`, as `endpoint::register` does: its Mesh
/// requests, and its sends, each of which is first written down in the record's `log`
/// when the machine keeps one, and then shown to its `host` when it has one, which serves
/// it or hands it on, or else given to the endpoint. The record holds what the machine
/// asked to be sent, whatever the host and the network then do with it.
fn connect<P: StatePolicy>(
    engine: &mut Engine<P>,
    endpoint: &ActorEndpoint,
    log: Option<Arc<Mutex<Vec<Sent>>>>,
    host: Option<SharedHost>,
) {
    endpoint::register(engine, endpoint);
    if log.is_none() && host.is_none() {
        return;
    }
    let sender = Arc::clone(endpoint);
    engine.register_mesh_router(move |request| {
        if let Some(log) = &log {
            log.lock()
                .expect("the list of what was sent is never left mid-update")
                .push(Sent {
                    target: request.target.clone(),
                    event: request.event_name.clone(),
                    data: request.event_data.clone(),
                });
        }
        let mut endpoint = sender
            .lock()
            .expect("a Mesh endpoint is never left mid-update");
        match &host {
            Some(host) => host
                .lock()
                .expect("a host is never left mid-update")
                .send(request, &mut endpoint),
            None => {
                endpoint.send(&request);
                Vec::new()
            }
        }
    });
}

/// What a machine sent a peer: the target and the event as its document writes them,
/// and the data as the engine serialised it for the event (JSON, or empty).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub target: String,
    pub event: String,
    pub data: String,
}

/// One step of a machine's record: an event it was given from outside, or time that
/// moved, and what the machine was once the macrostep that started had run to
/// quiescence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The event's name and its data (JSON, or empty); `None` for a step that moves
    /// time, and for the first step, which is the machine as its start left it.
    pub event: Option<(String, String)>,
    /// How far the world's time moved, in milliseconds, since the step before, for a
    /// step that moves time; `0` for every other. Only a machine that runs on the
    /// event scheduler has such steps: one that does not cannot tell that time moved.
    /// A step of this kind is not an event and carries none, as a scenario's step
    /// states one or the other.
    pub advance_ms: u64,
    /// How long after the step the machine's scheduler has something next to deliver,
    /// in milliseconds; `None` when it has nothing waiting. A replay on a real clock
    /// reads a step correctly only when this is well clear of the time it waits.
    pub next_due_ms: Option<u64>,
    /// Whether the machine dropped the event because none of its events matches the
    /// name (§scxml-3.12.1).
    pub dropped: bool,
    /// What the machine sent its peers in this step, oldest first.
    pub sent: Vec<Sent>,
    /// The machine as its reader gave it back after the step: its saved state.
    pub saved: String,
}

/// How a recorded machine is read back after each step.
type Reader<P> = Box<dyn Fn(&Engine<P>) -> String>;

/// The record of one machine: how it is read, what it sent since it was last read,
/// the time that moved since its last step, and the steps so far.
struct Record<P: StatePolicy> {
    read: Reader<P>,
    sent: Arc<Mutex<Vec<Sent>>>,
    /// Milliseconds the world's time has moved since the last step was written. It
    /// is written as a step of its own when the machine is next given an event, or
    /// when the record is read, and not each time the world's time moves: with no
    /// event between them the moves are one wait, and the machine does the same on
    /// every engine whether it is told so at once or in parts.
    waited_ms: u64,
    steps: Vec<Taken>,
}

/// One machine of a world: its engine, and the Mesh endpoint it is served by.
pub struct Actor<P: StatePolicy> {
    name: String,
    engine: Engine<P>,
    endpoint: ActorEndpoint,
    /// What the host gave the machine that it has not taken yet, oldest first.
    given: Vec<(String, String)>,
    record: Option<Record<P>>,
    /// The host in front of what the machine sends, once one is set ([`World::set_host`]).
    host: Option<SharedHost>,
}

impl<P: StatePolicy + 'static> Actor<P> {
    /// The machine's engine, to read it by.
    pub fn engine(&self) -> &Engine<P> {
        &self.engine
    }

    /// The machine's policy: its fields.
    pub fn policy(&self) -> &P {
        self.engine.policy()
    }

    /// Run the machine until it has nothing more to do at the present time. The
    /// generator says which call a machine needs: `step` drains the queues and
    /// nothing else, and a machine with a delayed send or a child session is driven
    /// by `tick`.
    fn rest(&mut self) {
        if P::NEEDS_EVENT_SCHEDULER {
            for _ in 0..SETTLE_TICKS {
                self.engine.tick();
            }
        } else {
            self.engine.step();
        }
    }

    /// Write the step that just ran into the machine's record, when it keeps one.
    fn note(&mut self, event: Option<(String, String)>) {
        self.write_step(event, 0);
    }

    /// Write the time that moved since the machine's last step as a step of its
    /// own, if any did. Called when the machine is about to be given an event, so
    /// the step reads the machine as the wait left it and the event is then judged
    /// on top of that.
    fn note_wait(&mut self) {
        let Some(record) = &mut self.record else {
            return;
        };
        let waited = std::mem::take(&mut record.waited_ms);
        if waited > 0 {
            self.write_step(None, waited);
        }
    }

    fn write_step(&mut self, event: Option<(String, String)>, advance_ms: u64) {
        let Some(record) = &mut self.record else {
            return;
        };
        let dropped = event
            .as_ref()
            .is_some_and(|(name, _)| P::resolve_event_by_name(name).is_none());
        let sent = std::mem::take(
            &mut *record
                .sent
                .lock()
                .expect("the list of what was sent is never left mid-update"),
        );
        let saved = (record.read)(&self.engine);
        let next_due_ms = self.engine.time_until_next_scheduled_ms();
        record.steps.push(Taken {
            event,
            advance_ms,
            next_due_ms,
            dropped,
            sent,
            saved,
        });
    }

    /// Let the machine take what it was given, one event at a time and each to
    /// quiescence before the next, as the steps of a scenario are replayed: first
    /// what its host gave it, then its endpoint's news, and again until neither has
    /// more.
    fn pump(&mut self) {
        for _ in 0..PUMP_LIMIT {
            self.rest();
            let given = std::mem::take(&mut self.given);
            let calls = self.lock_endpoint().take_calls();
            if given.is_empty() && calls.is_empty() {
                return;
            }
            self.note_wait();
            for (event, data) in given {
                self.engine.raise_external_by_name(&event, &data);
                self.rest();
                self.note(Some((event, data)));
            }
            for call in calls {
                let event = match &call {
                    EngineCall::Raise(event) => {
                        Some((event.name.clone(), event.metadata.data.to_string()))
                    }
                    EngineCall::EndInvoke { .. } => {
                        assert!(
                            self.record.is_none(),
                            "{} is recorded, and the end of a Mesh request is not an event a scenario can give a machine",
                            self.name
                        );
                        None
                    }
                };
                endpoint::apply_to(&mut self.engine, vec![call]);
                self.rest();
                if event.is_some() {
                    self.note(event);
                }
            }
        }
        panic!(
            "{} did not come to rest after {PUMP_LIMIT} rounds: it answers itself without end",
            self.name
        );
    }
}

/// What the world asks of an actor, whatever its machine and wherever it runs.
///
/// An actor is a machine and the Mesh endpoint that serves it. What concerns the
/// endpoint is the same for every machine, so it is answered here once; what an actor
/// brings is the machine's side.
trait Participant {
    fn name(&self) -> &str;
    /// The actor's Mesh endpoint.
    fn endpoint(&self) -> &ActorEndpoint;
    fn raise(&mut self, event: &str, data: &str);
    fn pump(&mut self);
    fn advance(&mut self, ms: u64);
    /// When the machine's own scheduler next has something to deliver, in the world's
    /// milliseconds.
    fn engine_due_ms(&self, now_ms: i64) -> Option<i64>;
    fn as_any(&mut self) -> &mut dyn Any;

    /// The machine's saved state, for an actor whose machine is another process's and
    /// cannot be reached through a typed engine; `None` for one that can.
    fn saved_state(&mut self) -> Option<String> {
        None
    }

    /// Stop the machine and start it again from `saved`, or from what it saved of
    /// itself when none is given, if it is another process's; whether it was.
    fn restart_external(&mut self, _saved: Option<&str>) -> bool {
        false
    }

    fn lock_endpoint(&self) -> std::sync::MutexGuard<'_, Endpoint<SimTransport, SimEnvironment>> {
        self.endpoint()
            .lock()
            .expect("a Mesh endpoint is never left mid-update")
    }

    fn receive(&mut self, from: &str, bytes: Vec<u8>) {
        self.lock_endpoint().receive(from, bytes);
    }

    /// Whether the actor's endpoint binds `peer`: a member of a group binds the group
    /// and not the members it reaches through it.
    fn binds(&self, peer: &str) -> bool {
        self.lock_endpoint().has_peer(peer)
    }

    fn peer_ready(&mut self, peer: &str) {
        self.lock_endpoint().peer_ready(peer);
    }

    fn peer_not_ready(&mut self, peer: &str) {
        self.lock_endpoint().peer_not_ready(peer);
    }

    /// Act on the verdicts of the actor's causal layers on what its machine sent, as a
    /// host does (docs/adr/0085, section 3, "offer and verdict"): an accepted change is
    /// committed at once, the world keeping no journal a crash could lose a record of,
    /// and so leaves; each refusal is given back, for the world to report it as a fault
    /// only a host can act on.
    fn commit_verdicts(&mut self) -> Vec<String> {
        let mut endpoint = self.lock_endpoint();
        let mut refused = Vec::new();
        for verdict in endpoint.take_verdicts() {
            match verdict {
                CausalVerdict::Accepted { peer, dot } => endpoint.committed(&peer, dot),
                CausalVerdict::Refused { peer, refusal } => {
                    refused.push(format!(
                        "the causal layer of {peer} refused a change: {refusal:?}"
                    ));
                }
            }
        }
        refused
    }

    /// Envelope `bytes` the session `key` of the machine `machine` sent the actor's session
    /// over the store, taken in from their queue (docs/adr/0182, D3).
    fn receive_stored(&mut self, machine: &str, key: &str, bytes: Vec<u8>) {
        self.lock_endpoint().receive_stored(machine, key, bytes);
    }

    /// Keep the machine's checkpoint, when its endpoint checkpoints, as a host that keeps a
    /// session after each drive does, and make it durable at once: what the machine sent the
    /// sessions of a machine bound over the store is taken out as the appends of that write
    /// (docs/adr/0182, D2), and the rest is released to the network. Nothing for an endpoint that
    /// does not checkpoint.
    fn keep(&mut self) -> Result<Vec<Append>, String> {
        let mut endpoint = self.lock_endpoint();
        if !endpoint.is_checkpointed() {
            return Ok(Vec::new());
        }
        let sequence = endpoint.sealed_through() + 1;
        let mut section = endpoint.seal(sequence).map_err(|error| error.to_string())?;
        let appends = section.take_appends(|machine| endpoint.binds_over_store(machine));
        endpoint.durable(sequence);
        Ok(appends)
    }

    fn transmit_failed(&mut self, peer: &str, bytes: Vec<u8>, attempts: Attempts) {
        self.lock_endpoint().transmit_failed(
            peer,
            bytes,
            attempts,
            TransportFailure {
                retryable: true,
                message: Some(format!(
                    "the link to {peer} closed with the envelope in flight"
                )),
                queue_full: None,
            },
        );
    }

    fn tick(&mut self) {
        self.lock_endpoint().tick();
    }

    /// When this actor next needs the world's time to have reached, in the
    /// world's milliseconds: its engine's next scheduled thing, its endpoint's
    /// next retry, or the next vector a causal layer with work is owed.
    fn next_due_ms(&self, now_ms: i64) -> Option<i64> {
        let engine = self.engine_due_ms(now_ms);
        let endpoint = self.lock_endpoint();
        [
            engine,
            endpoint.next_retry_due_ms(),
            endpoint.next_announce_due_ms(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn host_errors(&mut self) -> Vec<String> {
        self.lock_endpoint()
            .take_host_errors()
            .into_iter()
            .map(|error| format!("{error:?}"))
            .collect()
    }
}

impl<P: StatePolicy + 'static> Participant for Actor<P> {
    fn name(&self) -> &str {
        &self.name
    }

    fn endpoint(&self) -> &ActorEndpoint {
        &self.endpoint
    }

    fn raise(&mut self, event: &str, data: &str) {
        self.given.push((event.to_string(), data.to_string()));
    }

    fn pump(&mut self) {
        Actor::pump(self);
    }

    fn advance(&mut self, ms: u64) {
        self.engine.advance_time_ms(ms);
        // A machine that does not run on the scheduler cannot tell that time moved, so
        // its record does not hold it.
        if P::NEEDS_EVENT_SCHEDULER {
            if let Some(record) = &mut self.record {
                record.waited_ms = record.waited_ms.saturating_add(ms);
            }
        }
    }

    fn engine_due_ms(&self, now_ms: i64) -> Option<i64> {
        self.engine
            .time_until_next_scheduled_ms()
            .map(|wait| now_ms.saturating_add(i64::try_from(wait).unwrap_or(i64::MAX)))
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

/// How a run of the world ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing was left to happen: no envelope in flight, nothing waiting on a
    /// timer. The world stands at the time of the last thing that did.
    Quiet,
    /// The time limit came first, with something still to happen.
    Limit,
}

/// Several machines and the network between them.
pub struct World {
    seed: u64,
    clock: Clock,
    net: Network,
    actors: Vec<Box<dyn Participant>>,
    /// What the causal layers refused of what their machines sent, since it was last
    /// read with the hosts' errors ([`World::host_errors`]).
    refused: Vec<String>,
}

impl World {
    /// An empty world whose every random choice is drawn from `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            clock: Clock::default(),
            net: Network::new(seed),
            actors: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// The world's time.
    pub fn now_ms(&self) -> i64 {
        self.clock.now_ms()
    }

    /// Add the session `key` of the keyed pool `machine` as [`add`](Self::add) adds a machine,
    /// under the name the store gives it, `<machine>/<key>` ([`store_session`]), which it is
    /// answered as. A machine that sends to a machine bound over the store
    /// ([`Router::store_machine`]), or is sent to by one, is a session of this kind
    /// (docs/adr/0182, D4): the world keeps its checkpoint after each drive and makes it durable
    /// at once, the write that appends what it sent over the store to the queue of the two
    /// machines, and the session the envelope names takes it in after the store's delay
    /// ([`store_delay`](Self::store_delay)). Answers the name. Every session an envelope names is
    /// one the world holds: an envelope for one it does not is a fault of the test, and stops the
    /// run.
    pub fn add_session<P: StatePolicy + 'static>(
        &mut self,
        machine: &str,
        key: &str,
        policy: P,
        router: Router,
    ) -> String {
        let name = store_session(machine, key);
        self.add(&name, policy, router);
        name
    }

    /// How long an envelope waits in a queue of the store before the session it names takes it
    /// in: `latency_ms`, and up to `jitter_ms` more drawn from the seed for each, though never
    /// before what its sending session sent the same session before it (docs/adr/0182, D8). A
    /// queue loses, repeats and reorders nothing, whatever this is. Every queue has 1 ms and no
    /// jitter until this is called.
    pub fn store_delay(&mut self, latency_ms: i64, jitter_ms: i64) {
        self.net.lock().store_delay = StoreDelay {
            latency_ms,
            jitter_ms,
        };
    }

    /// How many envelopes the queues of the store hold that no session has taken in yet.
    pub fn queued(&self) -> usize {
        self.net.lock().rows.len()
    }

    /// Add the machine `policy` under `name`, served by an endpoint that holds
    /// `router`. The machine is started and left at rest.
    pub fn add<P: StatePolicy + 'static>(&mut self, name: &str, policy: P, router: Router) {
        self.add_actor(name, policy, router, None);
    }

    /// [`add`](Self::add), keeping a record of the machine
    /// ([`record_of`](Self::record_of)): `read` gives the machine back after each
    /// step, as the text it saves of itself. A generated machine saves through a
    /// trait of its own, which is why the reader is the caller's to write.
    ///
    /// A machine that runs on the event scheduler is recorded too: the time the
    /// world's clock moves between two events it takes is a step of its own
    /// ([`Taken::advance_ms`]), which is how a scenario states a wait.
    pub fn add_read<P: StatePolicy + 'static>(
        &mut self,
        name: &str,
        policy: P,
        router: Router,
        read: impl Fn(&Engine<P>) -> String + 'static,
    ) {
        self.add_actor(name, policy, router, Some(Box::new(read)));
    }

    /// The record of the machine `name`, which was added by
    /// [`add_read`](Self::add_read): every step so far, the start first. Time that
    /// moved since the machine last took an event is the last step.
    pub fn record_of<P: StatePolicy + 'static>(&mut self, name: &str) -> Vec<Taken> {
        let actor = self.actor::<P>(name);
        assert!(
            actor.record.is_some(),
            "{name} keeps no record: it was not added to be read"
        );
        actor.note_wait();
        actor
            .record
            .as_ref()
            .expect("a record was asserted above")
            .steps
            .clone()
    }

    /// Stop the machine `name` and start it again from what it saved of itself, the
    /// way a process that is killed and comes back does. `restore` is given the
    /// machine as it stands and the world's clock, and gives back the machine a
    /// restore of its saved state makes, measuring time by that clock: a generated
    /// machine restores through a trait of its own, which is why the call is the
    /// caller's to write (`|engine, clock| Engine::restore_with(TodoPeer::new(),
    /// &engine.save_at(0).unwrap(), clock, 0).unwrap()`).
    ///
    /// What is kept is the machine's connection to its peers — the endpoint, its
    /// links and what it was already told — and what is lost is whatever the machine
    /// had been given and not yet taken, as a process loses what it had not read. The
    /// Mesh router and the world's clock are set on the new machine as `add` sets
    /// them, behind the host set before ([`set_host`](Self::set_host)), which is the
    /// host's and outlives the machine; no `<onentry>` runs and no `<data>` is
    /// evaluated, as the restore says.
    ///
    /// # Panics
    ///
    /// For a machine that keeps a record: what a restored machine did is not what a
    /// record of the events its first run was given would replay.
    pub fn restart<P: StatePolicy + 'static>(
        &mut self,
        name: &str,
        restore: impl FnOnce(&Engine<P>, SceClock) -> Engine<P>,
    ) {
        let now_ms = u64::try_from(self.clock.now_ms()).unwrap_or(0);
        let actor = self.actor::<P>(name);
        assert!(
            actor.record.is_none(),
            "{name} is recorded, and a restart is not an event a scenario can give a machine"
        );
        // The engine's clock counts microseconds; the world's, milliseconds.
        let mut engine = restore(
            &actor.engine,
            SceClock::Manual(now_ms.saturating_mul(1_000)),
        );
        connect(&mut engine, &actor.endpoint, None, actor.host.clone());
        actor.engine = engine;
        actor.given.clear();
    }

    /// The host of the machine `name` stands in front of what it sends: every `<send>` the
    /// machine makes to a Mesh route is shown to `host`, which serves the routes that are
    /// the host's own and hands the others to the machine's endpoint (see [`Host`]).
    /// Replaces the host set before, and is kept across a [`restart`](Self::restart). A
    /// machine that keeps a record still records what it asked to be sent.
    ///
    /// # Panics
    ///
    /// When `name` is not a machine of type `P` in this process.
    pub fn set_host<P: StatePolicy + 'static>(&mut self, name: &str, host: Box<dyn Host>) {
        let host: SharedHost = Arc::new(Mutex::new(host));
        let actor = self.actor::<P>(name);
        let log = actor.record.as_ref().map(|record| Arc::clone(&record.sent));
        connect(
            &mut actor.engine,
            &actor.endpoint,
            log,
            Some(Arc::clone(&host)),
        );
        actor.host = Some(host);
    }

    /// Add an actor whose machine runs in another process, `machine`, under `name`,
    /// served by an endpoint that holds `router` as any actor is. The machine is started
    /// afresh, at the world's time, and left at rest. A world is not given a handle that
    /// another world is using: see [`ExternalMachine`].
    ///
    /// Everything the world does to an actor it does to this one: links, partitions and
    /// the rest act on its endpoint, and what the machine sends goes to that endpoint
    /// as what a Rust machine sends does. What it cannot do is be recorded
    /// ([`add_read`](Self::add_read)): the record is what the Rust engine did.
    pub fn add_external(&mut self, name: &str, machine: &ExternalMachine, router: Router) {
        let endpoint = self.endpoint_for(name, router);
        let actor = ExternalActor::begin(name, machine, endpoint, self.clock.clone());
        self.actors.push(Box::new(actor));
    }

    /// Stop the machine of the external actor `name` and start it again from what it
    /// saved of itself, as [`restart`](Self::restart) does a Rust machine: the endpoint
    /// and its links are kept, and what the machine had been given and not yet taken is
    /// lost.
    ///
    /// # Panics
    ///
    /// When `name` is not an external actor.
    pub fn restart_external(&mut self, name: &str) {
        self.restart_external_from(name, None);
    }

    /// Stop the machine of the external actor `name` and start it again from `saved`,
    /// text it saved earlier ([`external_saved`](Self::external_saved)) and that is older
    /// than what it holds now: a copy that comes back from an old save has lost what it
    /// learned since, which the endpoint's retries do not give back.
    ///
    /// # Panics
    ///
    /// When `name` is not an external actor, or `saved` is not a state it can restore.
    pub fn restore_external(&mut self, name: &str, saved: &str) {
        self.restart_external_from(name, Some(saved));
    }

    fn restart_external_from(&mut self, name: &str, saved: Option<&str>) {
        let mut external = false;
        self.with_actor(name, |actor| external = actor.restart_external(saved));
        assert!(external, "{name} is not hosted by another process");
    }

    /// What the machine of the external actor `name` saves of itself, as the text it
    /// saves; `None` for an actor that is not external, whose machine is read through
    /// [`actor`](Self::actor).
    pub fn external_saved(&mut self, name: &str) -> Option<String> {
        let mut saved = None;
        self.with_actor(name, |actor| saved = actor.saved_state());
        saved
    }

    /// The endpoint for the actor `name`, on the world's network and clock, and its own
    /// randomness drawn from the seed and its name.
    fn endpoint_for(&self, name: &str, router: Router) -> ActorEndpoint {
        assert!(
            self.actors.iter().all(|actor| actor.name() != name),
            "the world already holds an actor named {name}"
        );
        let transport = SimTransport {
            from: name.to_string(),
            net: self.net.clone(),
            clock: self.clock.clone(),
        };
        let environment = SimEnvironment {
            clock: self.clock.clone(),
            rng: Rng::new(self.seed ^ hash_name(name)),
        };
        Arc::new(Mutex::new(Endpoint::new(router, transport, environment)))
    }

    fn add_actor<P: StatePolicy + 'static>(
        &mut self,
        name: &str,
        policy: P,
        router: Router,
        read: Option<Reader<P>>,
    ) {
        let endpoint = self.endpoint_for(name, router);
        let mut engine = Engine::new(policy);
        // The engine's clock counts microseconds; the world's, milliseconds.
        engine.set_clock(SceClock::Manual(
            u64::try_from(self.clock.now_ms())
                .unwrap_or(0)
                .saturating_mul(1_000),
        ));
        let record = read.map(|read| Record {
            read,
            sent: Arc::new(Mutex::new(Vec::new())),
            waited_ms: 0,
            steps: Vec::new(),
        });
        connect(
            &mut engine,
            &endpoint,
            record.as_ref().map(|record| Arc::clone(&record.sent)),
            None,
        );
        engine.initialize().expect("the machine starts");
        let mut actor = Actor {
            name: name.to_string(),
            engine,
            endpoint,
            given: Vec::new(),
            record,
            host: None,
        };
        actor.pump();
        actor.note(None);
        self.actors.push(Box::new(actor));
    }

    /// Join `a` and `b` by a link up in both directions, `latency_ms` each way. Each
    /// side that binds the other is told its peer is ready, as a transport tells its
    /// endpoint when a connection is made: an endpoint that keeps what it sends while a
    /// peer is not ready would otherwise keep it for good. A side that binds no peer by
    /// the other's name (a member of a group, which binds the group) is told nothing.
    pub fn link(&mut self, a: &str, b: &str, latency_ms: i64) {
        {
            let mut net = self.net.lock();
            for key in [(a, b), (b, a)] {
                net.links.insert(
                    (key.0.to_string(), key.1.to_string()),
                    Link {
                        latency_ms,
                        ..Link::default()
                    },
                );
            }
        }
        self.tell_ready(a, b);
        self.tell_ready(b, a);
    }

    /// Tell `actor` its link to `peer` is up, when it binds `peer`.
    fn tell_ready(&mut self, actor: &str, peer: &str) {
        self.with_actor(actor, |actor| {
            if actor.binds(peer) {
                actor.peer_ready(peer);
            }
        });
    }

    /// Tell `actor` its link to `peer` is down, when it binds `peer`.
    fn tell_not_ready(&mut self, actor: &str, peer: &str) {
        self.with_actor(actor, |actor| {
            if actor.binds(peer) {
                actor.peer_not_ready(peer);
            }
        });
    }

    /// Make `name` a group of `members`: one name every member sends to and reads, as a
    /// causal binding's group is (`delivery: causal`, SCE_MESH.md, docs/adr/0085 section
    /// 3.2), each member's router binding a peer by that name. What a member sends to it
    /// reaches every other member over the link between the two ([`link`](Self::link)
    /// first), delayed, lost and repeated as that link does, and arrives as from the
    /// group, the binding the member reads it by; a member whose link is down is not
    /// reached, and nothing is sent again, as for a topic. Each member is told the group
    /// is ready.
    ///
    /// A link between two members that comes back ([`heal`](Self::heal)) tells each that
    /// the group is ready again, which a causal binding answers with its vector, and a
    /// link that goes down tells neither anything: the group is still reached over the
    /// links that are up.
    ///
    /// # Panics
    ///
    /// When two members have no link between them, or the group is already declared.
    pub fn group(&mut self, name: &str, members: &[&str]) {
        {
            let mut net = self.net.lock();
            for a in members {
                for b in members.iter().filter(|b| *b != a) {
                    assert!(
                        net.links
                            .contains_key(&((*a).to_string(), (*b).to_string())),
                        "no link from {a} to {b}: link the members before the group"
                    );
                }
            }
            assert!(
                !net.groups.contains_key(name),
                "the world already holds a group named {name}"
            );
            net.groups.insert(
                name.to_string(),
                members.iter().map(|member| (*member).to_string()).collect(),
            );
        }
        for member in members {
            self.tell_ready(member, name);
        }
    }

    /// The groups both `a` and `b` are members of.
    fn groups_of(&self, a: &str, b: &str) -> Vec<String> {
        self.net
            .lock()
            .groups
            .iter()
            .filter(|(_, members)| {
                members.iter().any(|member| member == a) && members.iter().any(|member| member == b)
            })
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Start the causal layer of `actor`'s causal binding `peer` (docs/adr/0085, sections
    /// 3.2 and 3.3), as its host does when the copy starts: `start` is the incarnation the
    /// host read from the copy's journal, or a new one; `room` the most changes the layer
    /// may hold not yet stable; `announce_every_ms` the period of its `causalVector`. A
    /// layer started again replaces the one before, with what it held.
    ///
    /// # Panics
    ///
    /// When `actor` does not bind `peer`, or binds it by a binding that is not causal.
    pub fn start_causal(
        &mut self,
        actor: &str,
        peer: &str,
        start: Start,
        room: usize,
        announce_every_ms: i64,
    ) {
        self.with_actor(actor, |participant| {
            participant
                .lock_endpoint()
                .start_causal(peer, start, room, announce_every_ms)
                .unwrap_or_else(|error| {
                    panic!("the causal layer of {peer} does not start: {error:?}")
                });
        });
    }

    /// The causal layer of `actor`'s causal binding `peer` as it stands, once started.
    pub fn causal_layer(&mut self, actor: &str, peer: &str) -> Option<CausalLayer<Vec<u8>>> {
        let mut layer = None;
        self.with_actor(actor, |participant| {
            layer = participant.lock_endpoint().causal_layer(peer).cloned();
        });
        layer
    }

    /// Make `topic` a name `publisher` can send to, that every one of `subscribers`
    /// receives: a Zenoh key a machine puts to and others have declared a subscriber
    /// on, or a DDS topic, where the publisher does not list its readers
    /// (SCE_MESH.md, "SCE does not enumerate peers"). The publisher's router binds the
    /// topic as a peer, and each subscriber's binds the publisher, since that is
    /// whom the copy it receives is from.
    ///
    /// Each copy travels the link from the publisher to its subscriber
    /// ([`link`](Self::link) first), so it is delayed, lost and repeated as that link
    /// does, and a subscriber whose link is down receives nothing: a publication is
    /// not addressed, so it is not failed back and not sent again. A machine whose
    /// state is soft, which the next publication repairs, is what that suits.
    ///
    /// # Panics
    ///
    /// When a subscriber has no link from the publisher, or the topic is already
    /// declared.
    pub fn topic(&mut self, publisher: &str, topic: &str, subscribers: &[&str]) {
        {
            let mut net = self.net.lock();
            for subscriber in subscribers {
                assert!(
                    net.links
                        .contains_key(&(publisher.to_string(), (*subscriber).to_string())),
                    "no link from {publisher} to {subscriber}: link them before the topic"
                );
            }
            let key = (publisher.to_string(), topic.to_string());
            assert!(
                !net.topics.contains_key(&key),
                "{publisher} already has a topic named {topic}"
            );
            net.topics.insert(
                key,
                subscribers
                    .iter()
                    .map(|subscriber| (*subscriber).to_string())
                    .collect(),
            );
        }
        self.with_actor(publisher, |actor| actor.peer_ready(topic));
    }

    /// Spread the delay of every envelope between `a` and `b` over
    /// `0..=jitter_ms` more, drawn from the seed, in both directions. A link keeps
    /// the order its envelopes were sent in unless it is told otherwise
    /// ([`reorder`](Self::reorder)): a later envelope waits for the one before.
    pub fn jitter(&mut self, a: &str, b: &str, jitter_ms: i64) {
        self.edit_both(a, b, |link| link.jitter_ms = jitter_ms);
    }

    /// Let the link between `a` and `b` deliver envelopes out of the order they were
    /// sent in, as a transport that is more than one stream or datagrams do.
    pub fn reorder(&mut self, a: &str, b: &str) {
        self.edit_both(a, b, |link| link.fifo = false);
    }

    /// Make the link between `a` and `b` lose `loss_pct` percent of envelopes
    /// silently and deliver `duplicate_pct` percent twice, in both directions.
    pub fn degrade(&mut self, a: &str, b: &str, loss_pct: u64, duplicate_pct: u64) {
        self.edit_both(a, b, |link| {
            link.loss_pct = loss_pct;
            link.duplicate_pct = duplicate_pct;
        });
    }

    fn edit_both(&mut self, a: &str, b: &str, edit: impl Fn(&mut Link)) {
        let mut net = self.net.lock();
        for key in [(a, b), (b, a)] {
            let link = net
                .links
                .get_mut(&(key.0.to_string(), key.1.to_string()))
                .unwrap_or_else(|| panic!("no link from {} to {}", key.0, key.1));
            edit(link);
        }
    }

    /// Cut the link between `a` and `b`. An envelope in flight on it fails back
    /// to its sender as one on a closed link does, and each side is told its peer
    /// is no longer ready.
    pub fn partition(&mut self, a: &str, b: &str) {
        let now = self.clock.now_ms();
        let cut: Vec<Flight> = {
            let mut net = self.net.lock();
            for key in [(a, b), (b, a)] {
                if let Some(link) = net.links.get_mut(&(key.0.to_string(), key.1.to_string())) {
                    link.up = false;
                }
            }
            let (kept, cut): (Vec<_>, Vec<_>) = std::mem::take(&mut net.flights)
                .into_iter()
                .partition(|flight| {
                    !((flight.from == a && flight.to == b) || (flight.from == b && flight.to == a))
                });
            net.flights = kept;
            for flight in &cut {
                net.emit(now, &flight.from, &flight.to, &Fate::Cut, &flight.bytes);
            }
            cut
        };
        self.tell_not_ready(a, b);
        self.tell_not_ready(b, a);
        for flight in cut {
            let Some(attempts) = flight.back else {
                continue;
            };
            let (from, to, bytes) = (flight.from, flight.to, flight.bytes);
            self.with_actor(&from, |actor| actor.transmit_failed(&to, bytes, attempts));
        }
    }

    /// Restore the link between `a` and `b`; each side is told its peer is ready, and,
    /// for each group both are members of, that the group is.
    pub fn heal(&mut self, a: &str, b: &str) {
        {
            let mut net = self.net.lock();
            for key in [(a, b), (b, a)] {
                if let Some(link) = net.links.get_mut(&(key.0.to_string(), key.1.to_string())) {
                    link.up = true;
                }
            }
        }
        self.tell_ready(a, b);
        self.tell_ready(b, a);
        for group in self.groups_of(a, b) {
            self.tell_ready(a, &group);
            self.tell_ready(b, &group);
        }
    }

    /// Deliver to `to` once more the envelope `bytes` it was sent by `from` and reads by the
    /// binding `via` (the sender's name, or a group's), at the world's present time: what a
    /// link that holds a copy of what it carried and lets it go late does, long after the
    /// first was taken in. The envelope is recorded as a duplicate on the network, and its
    /// receiver's endpoint answers it as any envelope that arrives.
    pub fn deliver_again(&mut self, from: &str, to: &str, via: &str, bytes: Vec<u8>) {
        let now = self.clock.now_ms();
        {
            let net = self.net.lock();
            net.emit(now, from, to, &Fate::Duplicated { due_ms: now }, &bytes);
            net.emit(now, from, to, &Fate::Delivered, &bytes);
        }
        self.with_actor(to, |actor| actor.receive(via, bytes));
    }

    /// Give the machine `actor` an external event, as its host would.
    pub fn raise(&mut self, actor: &str, event: &str, data: &str) {
        self.with_actor(actor, |actor| actor.raise(event, data));
    }

    /// The host of `actor` forbids the link `peer` to deliver the events `events` to the machine
    /// (an empty list lifts it): what arrives on that link under one of those names is dropped
    /// before the machine is told ([`Endpoint::forbid_events_from`]).
    pub fn forbid_events_from(&mut self, actor: &str, peer: &str, events: &[&str]) {
        self.with_actor(actor, |actor| {
            actor.lock_endpoint().forbid_events_from(peer, events)
        });
    }

    /// The host of `actor` puts `admission` in front of the machine: what arrives is shown to
    /// it and dropped when it is not admitted ([`Endpoint::set_admission`]).
    pub fn set_admission(&mut self, actor: &str, admission: Box<dyn Admission>) {
        self.with_actor(actor, |actor| {
            actor.lock_endpoint().set_admission(admission)
        });
    }

    /// The host of `actor` puts `sealer` behind the machine: what the machine sends leaves with
    /// the data it answers with ([`Endpoint::set_sealer`]).
    pub fn set_sealer(&mut self, actor: &str, sealer: Box<dyn Sealer>) {
        self.with_actor(actor, |actor| actor.lock_endpoint().set_sealer(sealer));
    }

    /// The actor `name`, as the machine it was added as.
    pub fn actor<P: StatePolicy + 'static>(&mut self, name: &str) -> &mut Actor<P> {
        self.actors
            .iter_mut()
            .find(|actor| actor.name() == name)
            .unwrap_or_else(|| panic!("the world holds no actor named {name}"))
            .as_any()
            .downcast_mut::<Actor<P>>()
            .unwrap_or_else(|| panic!("{name} is not the machine it was asked for"))
    }

    /// What went wrong that only a host can act on, from every endpoint, since
    /// it was last asked, and every change a causal layer refused. A run that expects
    /// none asserts this empty.
    pub fn host_errors(&mut self) -> Vec<String> {
        let mut errors: Vec<String> = self
            .actors
            .iter_mut()
            .flat_map(|actor| {
                let name = actor.name().to_string();
                actor
                    .host_errors()
                    .into_iter()
                    .map(move |error| format!("{name}: {error}"))
            })
            .collect();
        errors.append(&mut self.refused);
        errors
    }

    /// Show `monitor` everything that happens on the network from now on, in the order it
    /// does; the handle reads what it kept. A world shows its monitors each envelope once for
    /// each thing that happens to it, and keeps nothing of it itself.
    pub fn watch<M: Monitor + 'static>(&mut self, monitor: M) -> Watched<M> {
        let shared = Arc::new(Mutex::new(monitor));
        let watched = Watched(Arc::clone(&shared));
        let monitor: Arc<Mutex<dyn Monitor>> = shared;
        self.net.lock().monitors.push(Watch {
            monitor,
            handle: Box::new(watched.clone()),
        });
        watched
    }

    /// The first monitor of the type `M` this world was set to show its network to, if any.
    pub fn watched<M: Monitor + 'static>(&self) -> Option<Watched<M>> {
        self.net
            .lock()
            .monitors
            .iter()
            .find_map(|watch| watch.handle.downcast_ref::<Watched<M>>().cloned())
    }

    /// Keep the record of the network from now on: every line, with the bytes of its envelope,
    /// for the life of the world ([`trace`](Self::trace)). A world keeps none unless asked: a
    /// test that reads the record back, replays what the network carried or compares two runs
    /// asks for it, and a test of many machines sets the monitors its properties need instead.
    pub fn keep_record(&mut self) {
        if !self.keeps_record() {
            self.watch(Recorder::default());
        }
    }

    /// Whether this world keeps the record of its network ([`keep_record`](Self::keep_record)).
    pub fn keeps_record(&self) -> bool {
        self.watched::<Recorder>().is_some()
    }

    /// Everything that happened on the network since the world began to keep its record, in
    /// the order it did.
    ///
    /// # Panics
    ///
    /// When the world keeps no record: a test that reads it asks for it first.
    pub fn trace(&self) -> Vec<Traced> {
        self.watched::<Recorder>()
            .expect("the world keeps no record of its network: ask for it with keep_record")
            .lock()
            .lines()
            .to_vec()
    }

    fn with_actor(&mut self, name: &str, body: impl FnOnce(&mut dyn Participant)) {
        let actor = self
            .actors
            .iter_mut()
            .find(|actor| actor.name() == name)
            .unwrap_or_else(|| panic!("the world holds no actor named {name}"));
        body(actor.as_mut());
    }

    /// Hand every envelope that is due to its receiver; how many.
    fn deliver_due(&mut self) -> usize {
        let now = self.clock.now_ms();
        let due: Vec<Flight> = {
            let mut net = self.net.lock();
            let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut net.flights)
                .into_iter()
                .partition(|flight| flight.due_ms <= now);
            net.flights = waiting;
            let mut due = due;
            due.sort_by_key(|flight| (flight.due_ms, flight.seq));
            for flight in &due {
                net.emit(
                    now,
                    &flight.from,
                    &flight.to,
                    &Fate::Delivered,
                    &flight.bytes,
                );
            }
            due
        };
        let taken: Vec<Row> = {
            let mut net = self.net.lock();
            let (taken, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut net.rows)
                .into_iter()
                .partition(|row| row.due_ms <= now);
            net.rows = waiting;
            let mut taken = taken;
            taken.sort_by_key(|row| (row.due_ms, row.seq));
            for row in &taken {
                net.emit(now, &row.from, &row.to, &Fate::Taken, &row.bytes);
            }
            taken
        };
        let delivered = due.len() + taken.len();
        for flight in due {
            let (via, to, bytes) = (flight.via, flight.to, flight.bytes);
            self.with_actor(&to, |actor| actor.receive(&via, bytes));
        }
        for row in taken {
            let (machine, key, to, bytes) = (row.machine, row.key, row.to, row.bytes);
            self.with_actor(&to, |actor| actor.receive_stored(&machine, &key, bytes));
        }
        delivered
    }

    /// Run everything that can happen at the world's present time. What a machine sent
    /// to a causal binding leaves once its host has acted on the layer's verdict.
    fn settle(&mut self) {
        loop {
            for actor in &mut self.actors {
                actor.tick();
                actor.pump();
                let refused = actor.commit_verdicts();
                let name = actor.name().to_string();
                self.refused
                    .extend(refused.into_iter().map(|why| format!("{name}: {why}")));
                let appended = actor.keep().and_then(|appends| {
                    self.net.lock().append(self.clock.now_ms(), &name, appends)
                });
                if let Err(why) = appended {
                    self.refused.push(format!("{name}: {why}"));
                }
            }
            if self.deliver_due() == 0 {
                return;
            }
        }
    }

    /// The earliest time at which something is due.
    fn next_due_ms(&self) -> Option<i64> {
        let now = self.clock.now_ms();
        let (flight, row) = {
            let net = self.net.lock();
            (
                net.flights.iter().map(|f| f.due_ms).min(),
                net.rows.iter().map(|row| row.due_ms).min(),
            )
        };
        self.actors
            .iter()
            .filter_map(|actor| actor.next_due_ms(now))
            .chain(flight)
            .chain(row)
            .min()
    }

    fn advance_to(&mut self, to_ms: i64) {
        let delta = u64::try_from(to_ms - self.clock.now_ms()).unwrap_or(0);
        self.clock.set(to_ms);
        for actor in &mut self.actors {
            actor.advance(delta);
        }
    }

    /// Let `ms` of virtual time pass, running everything that falls due in it. Unlike
    /// [`run_until_quiet`](Self::run_until_quiet) it does not stop early when nothing
    /// is left to happen: an edit made later by the clock needs the time to have gone.
    pub fn advance_ms(&mut self, ms: i64) {
        let deadline = self.clock.now_ms() + ms;
        loop {
            self.settle();
            match self.next_due_ms() {
                Some(at) if at <= deadline => self.advance_to(at.max(self.clock.now_ms())),
                _ => {
                    self.advance_to(deadline);
                    self.settle();
                    return;
                }
            }
        }
    }

    /// Run until nothing is left to happen, or `limit_ms` of virtual time has
    /// passed.
    pub fn run_until_quiet(&mut self, limit_ms: i64) -> Outcome {
        let deadline = self.clock.now_ms() + limit_ms;
        loop {
            self.settle();
            match self.next_due_ms() {
                None => return Outcome::Quiet,
                Some(at) if at > deadline => {
                    self.advance_to(deadline);
                    self.settle();
                    return Outcome::Limit;
                }
                Some(at) => self.advance_to(at.max(self.clock.now_ms())),
            }
        }
    }
}
