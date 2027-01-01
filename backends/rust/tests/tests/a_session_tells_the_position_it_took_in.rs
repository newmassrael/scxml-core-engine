// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The position a session has taken in, `_x.position` (docs/adr/0116,
//! "Amendment of 2026-12-25", item 9), read by a generated machine: the greatest
//! position of the entries of the journals it follows that its session took in,
//! told by the host before the turn an entry begins and again to a restored
//! session. Driven first by hand, then as the one session of a keyed pool
//! (docs/adr/0112) that follows a journal of a store, over two processes.
//!
//! Fixture: tests/integration/a_session_tells_the_position_it_took_in.scxml. It is
//! outside `integration_resources/` for the reason
//! `tools/codegen/trees/rust-integration.toml` states.
//!
//! Regeneration: none by hand. The crate's build script (build.rs) writes the
//!   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sce_forge_runtime::codec::Bounded;
use sce_rust_mesh::checkpoint::{self, Checkpoint};
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{
    FollowedEntry, Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions,
};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::json::Value;
use sce_rust_runtime::{record_cbor, Engine, SceClock, StatePolicy};
use sce_rust_session_store::{Fact, FactData, JournalStore, MemoryStore, Tenure};
use sce_rust_tests::integration::a_session_tells_the_position_it_took_in::ASessionTellsThePositionItTookInPolicy as Policy;

/// The follower's name in its deployment, which its session is kept under.
const TELLER: &str = "teller";

/// The journal it follows.
const ORDERS: &str = "orders";

/// The key of the one session of a pool that keeps one.
const KEY: &str = "";

/// The wall clock every test starts at.
const START_MS: u64 = 1_767_225_600_000;

/// How long a process holds the session's lease at a time.
const LEASE_MS: u64 = 10_000;

/// The description of the record of a placed order
/// (`sce_build::forge::payload_record::describe`).
const ORDER_RECORD: &str = r#"{"record":[["order",false,{"int":64},null]]}"#;

/// The machine, started, with no host around it.
fn started() -> Engine<Policy> {
    let mut engine = Engine::new(Policy::new());
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    engine
}

/// Tell `engine` the event `name`.
fn tell(engine: &mut Engine<Policy>, name: &str) {
    engine.process_event(
        <Policy as StatePolicy>::get_event_from_name(name).expect("the machine numbers the event"),
    );
}

/// The turn that takes an entry reads its position in every microstep, a turn no
/// entry begins reads the position the session holds, and an entry of another
/// journal at a lower position lowers nothing. Red if the policy keeps the last
/// position it was told and not the greatest, or a read is of anything but what
/// it was told.
#[test]
fn a_turn_reads_the_greatest_position_its_session_was_told() {
    let mut engine = started();
    tell(&mut engine, "ask");
    assert_eq!(engine.policy().asked(), 0, "it has taken nothing in");

    engine.took_entry(ORDERS, 5);
    tell(&mut engine, "order.placed");
    assert_eq!(engine.policy().taken(), 5, "the entry's own transition");
    assert_eq!(engine.policy().told(), 5, "a later microstep of its turn");
    tell(&mut engine, "ask");
    assert_eq!(engine.policy().asked(), 5, "a turn no entry begins");

    engine.took_entry("refunds", 3);
    tell(&mut engine, "order.placed");
    assert_eq!(engine.policy().taken(), 5, "a position never goes down");
    assert_eq!(engine.policy().sum(), 10);
}

/// A restored session is told the position its host kept beside the saved state,
/// before it runs. Red if `Engine::restore_position` does not reach the policy.
#[test]
fn a_restored_position_is_read_before_an_entry_is_taken() {
    let mut engine = started();
    engine.restore_position(7);
    tell(&mut engine, "ask");
    assert_eq!(engine.policy().asked(), 7);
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
/// follows the orders, whose one peer is the client.
const DEPLOYED: Machine = Machine {
    name: TELLER,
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

/// What a deployment gives each session: its machine, and nothing else.
struct Telling;

impl SessionHost<Policy> for Telling {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<Policy>,
    ) -> Result<&'s mut Policy, String> {
        Ok(Policy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<Policy>) {}
}

/// One process that serves the follower. Dropped where it stands, it is killed:
/// nothing is saved, and its lease runs out.
type Process = Pool<Served<Policy, Telling>, Silent, Clock>;

/// What outlives a process: the store that keeps the session and the journal, and
/// the clock.
struct World {
    store: MemoryStore,
    clock: Clock,
}

impl World {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            clock: Clock {
                now: Arc::new(AtomicU64::new(START_MS)),
                ids: Arc::new(AtomicU64::new(0)),
            },
        }
    }

    /// The process `owner`: a pool of the follower over the world's store.
    fn process(&self, owner: &str) -> Process {
        let pool = Pool::new(
            DEPLOYED,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_MS,
                renew_every_ms: LEASE_MS / 2,
            },
            Served::new(Telling),
            PoolStores::of(Arc::new(self.store.of_machine(TELLER))).journal(),
            Silent,
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        pool
    }

    /// The order `order` is placed: a fact of the journal the follower follows.
    fn place(&self, order: i64) {
        let data = record_cbor::encode(&format!(r#"{{"order":{order}}}"#), ORDER_RECORD)
            .unwrap_or_else(|refusal| panic!("a record of an order: {refusal:?}"));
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

    /// The session's durable checkpoint.
    fn saved(&self) -> Checkpoint {
        checkpoint::load(&self.store.of_machine(TELLER), KEY)
            .expect("the store is read")
            .expect("the session was saved")
            .checkpoint
    }

    /// The position the saved session keeps in its variable `id`.
    fn kept(&self, id: &str) -> u64 {
        match self.saved().state.variable(id) {
            Ok(Value::Number(digits) | Value::Text(digits)) => {
                digits.parse().expect("a position in digits")
            }
            other => panic!("`{id}` holds a position: {other:?}"),
        }
    }
}

/// Read the journal once, running the session it hands entries to.
fn follow_once(process: &Process) {
    for key in process.follow() {
        process.run(&key);
    }
}

/// The client asks the session of `process`, its `n`th event.
fn ask(process: &Process, n: u8) {
    let id = [n; 16];
    let envelope = Envelope {
        id: (&id).into(),
        source: Bounded::try_from("client").expect("a peer's name fits an envelope"),
        event_type: Bounded::try_from("ask").expect("an event's name fits an envelope"),
        pattern: PatternKind::FireForget,
        datacontenttype: PayloadCodec::Json,
        ..Envelope::new()
    };
    let key = process.receive("client", envelope.encode_to_vec());
    assert_eq!(key.as_deref(), Some(KEY), "placed in the one session");
    process.run(KEY);
}

/// The pool tells its machine the position of each entry before the turn that
/// takes it, one entry at a time though the reader handed two, and tells the
/// machine the next process restores the greatest position the checkpoint keeps.
/// Red if the entries of one run are told together (the sum is then 4), if the
/// pool does not tell the machine, or if a restored session reads `0`
/// (`SessionMachine::restore_position`).
#[test]
fn a_pooled_session_reads_the_position_of_each_entry_and_of_its_checkpoint() {
    let world = World::new();
    world.place(7);
    world.place(8);
    let first = world.process("p1");
    follow_once(&first);
    assert_eq!(world.saved().followed.get(ORDERS), Some(&2));
    assert_eq!(world.kept("taken"), 2);
    assert_eq!(world.kept("told"), 2);
    assert_eq!(world.kept("sum"), 3, "each entry read its own position");
    assert_eq!(world.kept("asked"), 0);
    assert!(first.take_errors().is_empty());
    drop(first);

    world.clock.now.fetch_add(LEASE_MS, Ordering::SeqCst);
    let next = world.process("p2");
    ask(&next, 1);
    assert_eq!(
        world.kept("asked"),
        2,
        "the restored session holds the position it had taken in"
    );
    assert!(next.take_errors().is_empty());
}
