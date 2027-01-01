// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A follower that carries each fact of a journal out to another system
//! (docs/adr/0243, D6): the call it makes for a fact is named by the fact, so
//! the host's retries, the document's next start, the start a restore makes
//! again and the start of a session made again are one operation to the server,
//! under one key and with one body, applied once, and the answer is said once
//! in the follower's own journal.
//!
//! The machine is `backends/rust/seam-conformance/documents/carrier.scxml`,
//! generated under `src/integration/carrying_seam/` with the seam `outside` it
//! calls, and served as the one session of a keyed pool. The world of the seam
//! makes the reference host's exchange under the identity the engine hands it
//! (`ReferenceHost::exchange_for`), against a scripted server that keeps the key
//! of each request it applied and counts its writes. The store, the key store,
//! the server and the clocks outlive a process: each process of a case is a pool
//! and a host of its own over them, and one that is killed is dropped where it
//! stands. The runner holds each call until the test runs it.

use std::collections::VecDeque;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sce_rust_crypto::keyring::{Keyring, MemoryKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_host_features::{
    CallIdentity, ExchangePolicy, HttpRequest, HttpResponse, Outcome, Params, Reading,
    ReferenceHost, ScriptedClock,
};
use sce_rust_mesh::checkpoint::{self, Checkpoint};
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{
    FollowedEntry, Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions,
};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::{
    record_cbor, Engine, SceClock, SeamCall, SeamCallCancel, SeamCallRunner, StatePolicy,
};
use sce_rust_session_store::{
    ExchangeStore, Fact, FactData, JournalStore, KeptIdentity, MemoryStore, SessionStore, Stream,
    Tenure, Write,
};
use sce_rust_tests::integration::carrying_seam::carry_outcome::CarryOutcome;
use sce_rust_tests::integration::carrying_seam::outside::{
    Outside, OutsideCaller, OutsideCalls, OutsideWorld,
};
use sce_rust_tests::integration::carrying_seam::{
    CarrierActions, CarrierPolicy, CarrierSeams, CarrierState,
};
use serde_json::Value;

/// The follower's name in its deployment, which its sessions are kept under.
const ORDER_OUT: &str = "order_out";

/// The journal it follows.
const ORDERS: &str = "orders";

/// The key of the one session of a pool that keeps one.
const KEY: &str = "";

/// 2026-01-01T00:00:00Z, the time every clock starts at.
const START_MS: u64 = 1_767_225_600_000;

/// How long the server keeps a key.
const WINDOW_MS: u64 = 60_000;

/// How long a process holds the session's lease unless a case says otherwise.
const LEASE_MS: u64 = 10_000;

/// The description of the record of every fact here: the number of an order
/// (`sce_build::forge::payload_record::describe`).
const ORDER_RECORD: &str = r#"{"record":[["order",false,{"int":64},null]]}"#;

/// The record of a fact of the order `order`.
fn record_of(order: i64) -> Vec<u8> {
    record_cbor::encode(&format!(r#"{{"order":{order}}}"#), ORDER_RECORD)
        .unwrap_or_else(|refusal| panic!("a record of an order: {refusal:?}"))
}

/// What a request meets before the server's own answer.
#[derive(Clone, Copy)]
enum Step {
    /// The server says it is busy, and applies nothing.
    Busy,
    /// The server applies the request, and its response is lost.
    LoseResponse,
}

/// The other system: it applies a request once per idempotency key, and answers
/// a repeat from its record.
#[derive(Default)]
struct Server {
    /// Every request that reached it, in order.
    seen: Vec<HttpRequest>,
    /// The writes it applied.
    writes: u32,
    /// The keys it applied a request under.
    applied: Vec<String>,
    /// What each next request meets.
    script: VecDeque<Step>,
}

impl Server {
    /// Apply `request` unless it applied one under its key.
    fn apply(&mut self, request: &HttpRequest) {
        let key = key_of(request);
        if !self.applied.contains(&key) {
            self.writes += 1;
            self.applied.push(key);
        }
    }
}

/// The value of the idempotency key `request` carries.
fn key_of(request: &HttpRequest) -> String {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("idempotency-key"))
        .map(|(_, value)| value.clone())
        .expect("every request of the follower is keyed")
}

/// The wire between a host and the server.
struct Wire(Arc<Mutex<Server>>);

impl sce_rust_host_features::Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, sce_rust_host_features::TransportFailure> {
        let mut server = self.0.lock().unwrap();
        server.seen.push(request.clone());
        let status = match server.script.pop_front() {
            Some(Step::Busy) => 503,
            Some(Step::LoseResponse) => {
                server.apply(request);
                return Err(sce_rust_host_features::TransportFailure::Network);
            }
            None => {
                server.apply(request);
                201
            }
        };
        Ok(Some(HttpResponse {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }))
    }
}

/// The world of the seam: the exchange of one process's host.
struct Exchanging {
    host: ReferenceHost<Wire>,
    /// The holding of the session whose calls it makes.
    tenure: Arc<Tenure>,
    /// How many times the worlds of every process were asked, which each
    /// request one evaluates states, so the bytes a later start sends say which
    /// start wrote them.
    asked: Arc<AtomicU64>,
}

impl OutsideWorld for Exchanging {
    type Call = CallIdentity;

    fn call(&mut self, identity: &[u8]) -> CallIdentity {
        CallIdentity::read(identity).expect("the engine names every call it makes")
    }

    fn post(&mut self, asked: CallIdentity, order: i64) -> CarryOutcome {
        let nth = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let body = format!(r#"{{"order":{order},"asked":{nth}}}"#);
        let request: Params = [
            ("method", "POST"),
            ("url", "https://tracker.example.com/items"),
            ("headers", "Content-Type: application/json"),
            ("body", body.as_str()),
            ("retry_max", "1"),
            ("retry_initial_ms", "100"),
            ("retry_max_ms", "1000"),
            ("retry_multiplier_milli", "2000"),
            ("idempotent", "true"),
            ("credential", ""),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
        let answered = self
            .host
            .exchange_for(&asked, Some(&self.tenure), &request, None);
        let Some(Outcome::Done(record)) = answered else {
            panic!("the host serves the exchange and answers it")
        };
        let record: Value = serde_json::from_str(&record).expect("a result record is JSON");
        match (record["error"].as_str(), record["status"].as_u64()) {
            (Some("outcome_unknown"), _) => CarryOutcome::Unknown,
            (Some("network"), _) | (Some(""), Some(408 | 409 | 429 | 502..=504)) => {
                CarryOutcome::Unavailable
            }
            (Some(""), Some(200..=299)) => CarryOutcome::Created,
            _ => CarryOutcome::Refused,
        }
    }
}

/// The body: it posts the order under the call it was handed.
struct Posting;

impl<W: OutsideWorld> Outside<W> for Posting {
    fn create(&mut self, world: &mut W, call: W::Call, order: i64) -> CarryOutcome {
        world.post(call, order)
    }
}

/// The clock the checked caller times a call that does not wait by.
fn still() -> u64 {
    0
}

/// The machine's host: the checked caller of the seam over the exchange.
struct Host {
    outside: OutsideCaller<Posting, Exchanging, fn() -> u64>,
}

impl CarrierSeams for Host {
    fn outside(&mut self) -> &mut dyn OutsideCalls {
        &mut self.outside
    }
}

impl CarrierActions for Host {}

type Policy = CarrierPolicy<Host>;

/// A runner that holds each call it is given until the test runs it.
#[derive(Clone, Default)]
struct Holding(Arc<Mutex<Vec<SeamCall>>>);

impl SeamCallRunner for Holding {
    fn start(&mut self, call: SeamCall) {
        self.0.lock().unwrap().push(call);
    }

    fn cancel(&mut self, cancel: SeamCallCancel) {
        self.0.lock().unwrap().retain(|call| !cancel.names(call));
    }
}

impl Holding {
    /// The one call the runner holds, taken out of it.
    fn take_one(&self) -> SeamCall {
        let mut held = self.0.lock().unwrap();
        assert_eq!(held.len(), 1, "one call: {held:?}");
        held.remove(0)
    }

    fn is_idle(&self) -> bool {
        self.0.lock().unwrap().is_empty()
    }
}

/// The pool's clock, which its clones share.
#[derive(Clone)]
struct Clock {
    now: Arc<AtomicU64>,
    ids: Arc<AtomicU64>,
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.now.load(Ordering::SeqCst)).expect("a moment an i64 counts")
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    fn envelope_id(&mut self) -> [u8; 16] {
        let mut id = [0xA5; 16];
        id[8..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// A transport the follower sends nothing through.
struct Silent;

impl Transport for Silent {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("the follower answers no request, so nothing is sent to {peer}")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("the follower binds no causal group: nothing goes to {member} of {peer}")
    }
}

/// The follower as deploy.yaml would declare it: a pool of one session that
/// follows the orders.
const DEPLOYED: Machine = Machine {
    name: ORDER_OUT,
    dedup_window: 64,
    gap_timeout_ms: 50,
    peers: &[Peer {
        name: "client",
        config: PeerConfig {
            transport: "custom_pipe",
            buffer: None,
            retry: None,
            stamp_sequence: false,
            delivery: Delivery {
                dedup: true,
                ordered: false,
            },
            responders: Responders::Named(&["client"]),
            deadline_ms: None,
            reply_events: &[],
            causal: None,
        },
        link: PeerLink::WssAccept { keepalive_ms: None },
    }],
    open_peers: &[],
    instances: Instances::One,
    sessions: Some(Sessions {
        key_from: KeyFrom::One,
        max_key_bytes: 0,
        idle_ms: 1_000,
        max_live: 8,
        max_inbox: 8,
        commit_delay_us: 0,
        follows: Follows {
            journals: &[ORDERS],
            entries: &[FollowedEntry {
                event: "order.placed",
                record: ORDER_RECORD,
            }],
        },
        position_from: None,
        observes: None,
        subscribable: &[],
        readable: &[],
    }),
};

/// What outlives a process: the server, the store that keeps the sessions, the
/// journal and the exchanges' requests, the key store and the clocks.
struct World {
    server: Arc<Mutex<Server>>,
    store: MemoryStore,
    keys: MemoryKeys,
    host_clock: Arc<Mutex<ScriptedClock>>,
    clock: Clock,
    asked: Arc<AtomicU64>,
}

impl World {
    fn new() -> Self {
        let host_clock = ScriptedClock {
            reading: Some(Reading {
                utc_ms: START_MS as i64,
                monotonic_ms: 0,
            }),
            ..ScriptedClock::new()
        };
        Self {
            server: Arc::default(),
            store: MemoryStore::new(),
            keys: MemoryKeys::new(),
            host_clock: Arc::new(Mutex::new(host_clock)),
            clock: Clock {
                now: Arc::new(AtomicU64::new(START_MS)),
                ids: Arc::new(AtomicU64::new(0)),
            },
            asked: Arc::default(),
        }
    }

    /// The host of the session a process holds in `tenure`: over the world's key
    /// store, exchange store, server and clock.
    fn host(&self, tenure: &Arc<Tenure>) -> Host {
        let mut host = ReferenceHost::new(
            Box::new(Arc::clone(&self.host_clock)),
            Wire(Arc::clone(&self.server)),
        );
        host.set_exchange_store(Arc::new(self.store.of_machine(ORDER_OUT)));
        host.set_keyring(Keyring::new(
            Box::new(self.keys.clone()),
            Box::new(KeyEncryptionKey::new([7; 32])),
        ));
        host.set_exchange_policy(ExchangePolicy::new(WINDOW_MS, 0).expect("a policy"));
        Host {
            outside: OutsideCaller::new(
                Posting,
                Exchanging {
                    host,
                    tenure: Arc::clone(tenure),
                    asked: Arc::clone(&self.asked),
                },
                still as fn() -> u64,
            ),
        }
    }

    /// The process `owner`: a pool of the follower over the world's store,
    /// holding the session's lease for `lease_ms` at a time.
    fn process(self: &Arc<Self>, owner: &str, lease_ms: u64) -> Process {
        let runner = Holding::default();
        let pool = Pool::new(
            DEPLOYED,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: lease_ms,
                renew_every_ms: lease_ms / 2,
            },
            Served::new(Carrying {
                world: Arc::clone(self),
                runner: runner.clone(),
            }),
            PoolStores::of(Arc::new(self.store.of_machine(ORDER_OUT))).journal(),
            Silent,
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        Process { pool, runner }
    }

    /// The order `order` is placed: a fact of the journal the follower follows.
    fn place(&self, order: i64) {
        let data = record_of(order);
        self.store
            .observe(
                ORDERS,
                &format!("o-{order}"),
                b"",
                &Fact {
                    schema: "order.placed",
                    revision: 1,
                    data: FactData::Bytes(&data),
                    valid_ms: None,
                    actor: None,
                    read: &[],
                    blobs: &[],
                },
                START_MS,
            )
            .expect("the fact is kept");
    }

    /// Every clock moves on by `ms`.
    fn advance(&self, ms: u64) {
        self.clock.now.fetch_add(ms, Ordering::SeqCst);
        self.host_clock.lock().unwrap().advance(ms);
    }

    /// The server's next requests meet `steps`.
    fn script(&self, steps: &[Step]) {
        self.server.lock().unwrap().script = steps.iter().copied().collect();
    }

    fn seen(&self) -> Vec<HttpRequest> {
        self.server.lock().unwrap().seen.clone()
    }

    fn writes(&self) -> u32 {
        self.server.lock().unwrap().writes
    }

    /// The session's durable checkpoint.
    fn saved(&self) -> Checkpoint {
        checkpoint::load(&self.store.of_machine(ORDER_OUT), KEY)
            .expect("the store is read")
            .expect("the session was saved")
            .checkpoint
    }

    /// What the follower said back into its own journal: each fact's event, with
    /// its record.
    fn answers(&self) -> Vec<(String, Vec<u8>)> {
        self.store
            .stream(
                Stream::Session {
                    machine: ORDER_OUT,
                    key: KEY,
                },
                0,
                16,
            )
            .expect("its journal is read")
            .entries
            .into_iter()
            .map(|entry| (entry.schema, entry.data))
            .collect()
    }

    /// The positions of the entries a call kept a request for.
    fn kept(&self) -> Vec<u64> {
        self.store
            .requests_after(None, 16)
            .expect("the kept requests are listed")
            .into_iter()
            .map(|(identity, _)| match identity {
                KeptIdentity::Fact {
                    position, machine, ..
                } => {
                    assert_eq!(machine, ORDER_OUT);
                    position
                }
                other => panic!("a request kept under no entry: {other:?}"),
            })
            .collect()
    }
}

/// What a deployment gives the follower's session: its host and the runner of
/// its calls.
struct Carrying {
    world: Arc<World>,
    runner: Holding,
}

impl SessionHost<Policy> for Carrying {
    fn build_policy<'s>(
        &self,
        tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<Policy>,
    ) -> Result<&'s mut Policy, String> {
        Ok(Policy::new_in_place(slot, self.world.host(tenure)))
    }

    fn register(&self, _tenure: &Arc<Tenure>, engine: &mut Engine<Policy>) {
        engine.serve_seam_calls(self.runner.clone());
    }
}

/// One process that serves the follower. Dropped where it stands, it is killed:
/// nothing is saved, and its lease runs out.
struct Process {
    pool: Pool<Served<Policy, Carrying>, Silent, Clock>,
    runner: Holding,
}

impl Process {
    /// Read the journal once, running the session it hands entries to.
    fn follow_once(&self) {
        for key in self.pool.follow() {
            self.pool.run(&key);
        }
    }

    /// Run the session for what its call answered.
    fn take_answer(&self) {
        self.pool.run(KEY);
    }

    /// Run the sessions whose delayed sends came due.
    fn take_due(&self) {
        for key in self.pool.due() {
            self.pool.run(&key);
        }
    }
}

/// The bodies and the keys of `requests`, each once.
fn sent(requests: &[HttpRequest]) -> (Vec<&str>, Vec<String>) {
    let mut bodies: Vec<&str> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for request in requests {
        if !bodies.contains(&request.body.as_str()) {
            bodies.push(&request.body);
        }
        let key = key_of(request);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    (bodies, keys)
}

/// docs/adr/0243, D6. The host's retries are spent on a busy server and the
/// document starts the call again after its own wait; the server then applies
/// the request and the process is killed before the answer reaches the machine;
/// the next process restores the session, whose call starts again. Every start is
/// named by the entry the session took, so the server sees one key and the bytes
/// the first start kept, applies them once, and the follower says one answer. The
/// next order is held meanwhile, and carried out as another operation once the
/// answer is said, by the write that lets go of what the first call kept. Red if
/// a start is named by its invocation (`EngineState::entry_carried`,
/// `seam_call_identity`), if a repeat sends what it evaluated, if the next entry
/// is taken while the call runs, or if the write that leaves an entry keeps its
/// request (`Write::left`).
#[test]
fn a_fact_is_carried_out_once_under_its_positions_key() {
    let world = Arc::new(World::new());
    world.place(7);
    world.place(8);

    let first = world.process("p1", LEASE_MS);
    first.follow_once();
    let call = first.runner.take_one();
    let named = call.identity().to_vec();
    world.script(&[Step::Busy, Step::Busy]);
    assert!(call.run(), "the inbox takes the answer");
    first.take_answer();
    assert_eq!(world.seen().len(), 2, "the host's retries are spent");
    assert_eq!(world.saved().state.current, "waiting");
    assert_eq!(
        world.kept(),
        [1],
        "the request is kept until the entry is left"
    );

    world.advance(1_000);
    first.take_due();
    let again = first.runner.take_one();
    assert!(!again.restarted(), "the document's next start");
    assert_eq!(again.identity(), named, "the same call");
    world.script(&[Step::LoseResponse, Step::Busy]);
    let never_delivered = again.perform();
    drop(first);
    drop(never_delivered);
    assert_eq!(world.writes(), 1, "applied, and nobody was told");
    assert!(world.answers().is_empty());

    world.advance(LEASE_MS);
    let next = world.process("p2", LEASE_MS);
    next.follow_once();
    let restarted = next.runner.take_one();
    assert!(restarted.restarted(), "a restore's start");
    assert_eq!(restarted.identity(), named, "the same call");
    assert_eq!(
        world.saved().followed.get(ORDERS),
        Some(&1),
        "the next order waits while the call runs"
    );
    assert!(restarted.run(), "the inbox takes the answer");
    next.take_answer();
    let seen = world.seen();
    let (bodies, keys) = sent(&seen);
    assert_eq!(seen.len(), 5);
    assert_eq!(bodies, [r#"{"order":7,"asked":1}"#], "the bytes kept first");
    assert_eq!(keys.len(), 1, "one key: {keys:?}");
    assert_eq!(world.writes(), 1, "applied once");
    assert_eq!(
        world.answers(),
        [("item.created".to_string(), record_of(7))],
        "the answer is said once"
    );

    let second = next.runner.take_one();
    assert_eq!(world.saved().followed.get(ORDERS), Some(&2));
    assert_ne!(second.identity(), named, "another entry, another call");
    assert!(
        world.kept().is_empty(),
        "the write that took the next order let go of the first's request"
    );
    assert!(second.run(), "the inbox takes the answer");
    next.take_answer();
    assert_eq!(world.writes(), 2);
    assert_eq!(world.kept(), [2]);
    assert_eq!(
        world.answers(),
        [
            ("item.created".to_string(), record_of(7)),
            ("item.created".to_string(), record_of(8)),
        ]
    );
    assert!(next.runner.is_idle(), "nothing is left to carry out");
    assert!(next.pool.take_errors().is_empty());
}

/// docs/adr/0243, D6: a session made again, whose incarnation and starts are its
/// own, sends the key the first one sent for the fact it takes again. The
/// store's session is lost with the process that made the call, so the reader
/// hands the entry to a session that never took it. Red if the call's identity
/// holds the session, its incarnation or its start, which ADR 0150's holds: the
/// server would apply the fact twice.
#[test]
fn a_session_made_again_sends_the_key_the_first_one_sent() {
    let world = Arc::new(World::new());
    world.place(7);
    let first = world.process("p1", LEASE_MS);
    first.follow_once();
    let call = first.runner.take_one();
    let named = call.identity().to_vec();
    let incarnation = world.saved().state.incarnation;
    assert!(incarnation.is_some(), "a root draws one");
    world.script(&[Step::LoseResponse, Step::Busy]);
    let never_delivered = call.perform();
    drop(first);
    drop(never_delivered);

    world.advance(LEASE_MS);
    let sessions = world.store.of_machine(ORDER_OUT);
    let now = world.clock.now.load(Ordering::SeqCst);
    let lease = sessions
        .acquire(KEY, "operator", 1, now)
        .expect("the killed process's lease ran out");
    let held = sessions
        .get(KEY)
        .expect("the store is read")
        .expect("the session was saved");
    sessions
        .write(KEY, &Write::delete(held.version, lease.fence))
        .expect("the session is lost");
    sessions
        .release(KEY, lease.fence)
        .expect("the lease is given back");

    let next = world.process("p2", LEASE_MS);
    next.follow_once();
    let made_again = next.runner.take_one();
    assert!(!made_again.restarted(), "a start of the session's own");
    assert_ne!(
        world.saved().state.incarnation,
        incarnation,
        "another session"
    );
    assert_eq!(made_again.identity(), named, "the same call");
    assert!(made_again.run(), "the inbox takes the answer");
    next.take_answer();
    let seen = world.seen();
    let (bodies, keys) = sent(&seen);
    assert_eq!(bodies, [r#"{"order":7,"asked":1}"#], "the bytes kept first");
    assert_eq!(keys.len(), 1, "one key: {keys:?}");
    assert_eq!(world.writes(), 1, "applied once");
    assert_eq!(
        world.answers(),
        [("item.created".to_string(), record_of(7))]
    );
    assert!(next.pool.take_errors().is_empty());
}

/// docs/adr/0243, D6; docs/adr/0150, D6: a start later than the window after the
/// request was kept sends nothing and answers that its outcome is unknown, which
/// the document says back as it decides to. Red if the window is measured from
/// the start, whose request the kept one stands for.
#[test]
fn a_fact_past_the_window_is_asked_no_more() {
    let world = Arc::new(World::new());
    world.place(7);
    let process = world.process("p1", 10 * WINDOW_MS);
    process.follow_once();
    world.script(&[Step::LoseResponse, Step::Busy]);
    assert!(process.runner.take_one().run());
    process.take_answer();
    assert_eq!(world.saved().state.current, "waiting");

    world.advance(WINDOW_MS + 1);
    process.take_due();
    assert!(process.runner.take_one().run());
    process.take_answer();
    assert_eq!(world.seen().len(), 2, "nothing is sent past the window");
    assert_eq!(
        world.answers(),
        [("item.not_created".to_string(), record_of(7))]
    );
    assert!(process.pool.take_errors().is_empty());
}

/// docs/adr/0243, D6: a call made for an entry the session took none of carries
/// nothing out, so it raises `error.execution` and hands the runner nothing.
/// Driven with no pool, which would have named the entry. Red if the start names
/// the call by its invocation where no entry names it.
#[test]
fn a_call_made_for_no_entry_taken_is_not_started() {
    assert_eq!(<Policy as StatePolicy>::CARRIES, [ORDERS]);
    let world = World::new();
    let tenure = Arc::new(Tenure::new("carrier-root", 1));
    let runner = Holding::default();
    let mut engine = Engine::new(
        Policy::new_with_identity("carrier-root", [0x5C; 16], world.host(&tenure))
            .expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("order.placed", r#"{"order":7}"#);
    engine.tick();
    assert!(engine.is_active(CarrierState::Carrying));
    assert!(runner.is_idle(), "nothing was started");
    assert!(!engine.runs_seam_calls());
}
