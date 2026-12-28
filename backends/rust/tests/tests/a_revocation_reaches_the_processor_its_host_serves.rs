// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A generated machine that says that a person stands no more (docs/adr/0238,
//! step 8; docs/adr/0116, D6): a `<send type="sce:revocation">` hands the person
//! to the processor its host serves for it, which nothing declared, and is
//! `error.execution` where the host serves none. Driven first by hand, then as
//! the one session of a keyed pool (docs/adr/0112), whose write ends every
//! incarnation that acts for them.
//!
//! Fixture: tests/integration/revoking/doorkeeper.scxml, with the records it is
//! told beside it. It is outside `integration_resources/` for the reason
//! `tools/codegen/trees/rust-integration.toml` states.
//!
//! Regeneration: none by hand. The crate's build script (build.rs) writes the
//!   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sce_forge_runtime::codec::Bounded;
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::{Engine, RevokedPerson, SceClock};
use sce_rust_session_store::{
    Admission, Delegation, Exchange, MembershipStore, MemoryStore, Person, Tenure, Terms,
};
use sce_rust_tests::integration::doorkeeper::DoorkeeperPolicy as Policy;

/// The machine's name in its deployment, which its session is kept under.
const DOORKEEPER: &str = "doorkeeper";

/// The key of the one session of a pool that keeps one.
const KEY: &str = "";

/// Who the persons are known to.
const ISSUER: &str = "https://id.example";

/// The wall clock every test starts at.
const START_MS: u64 = 1_767_225_600_000;

/// How long a process holds the session's lease at a time.
const LEASE_MS: u64 = 10_000;

/// The terms the members stand under: longer than any test takes.
const TERMS: Terms = Terms {
    lease_ms: 600_000,
    provisional_ms: 600_000,
    max_members: 8,
    proof_required: false,
};

/// The data of a `person.out` of `subject`.
fn out(subject: &str) -> String {
    format!(r#"{{"issuer":"{ISSUER}","subject":"{subject}"}}"#)
}

/// The data of a `person.merged` of `was` into `subject`.
fn merged(was: &str, subject: &str) -> String {
    format!(r#"{{"issuer":"{ISSUER}","was":"{was}","subject":"{subject}"}}"#)
}

/// The machine, started, without a host for anything it says.
fn started() -> Engine<Policy> {
    let mut engine = Engine::new(Policy::new());
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    engine
}

/// The processor is handed the person each send names, in the order said, and the
/// machine is told nothing of it: no event, no error. Red if the send does not reach
/// the processor of its type, or hands it another field than the document gave.
#[test]
fn the_processor_is_handed_each_person_the_machine_names() {
    let mut engine = started();
    let said = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&said);
    engine.register_revocation_processor(move |person| {
        kept.lock().expect("kept").push(person);
    });
    let person = |subject: &str| RevokedPerson {
        issuer: ISSUER.to_string(),
        subject: subject.to_string(),
    };

    engine.raise_external_by_name("person.out", &out("ada"));
    engine.step();
    assert_eq!(*said.lock().expect("kept"), [person("ada")]);

    engine.raise_external_by_name("person.merged", &merged("countess", "ada"));
    engine.step();
    assert_eq!(
        *said.lock().expect("kept"),
        [person("ada"), person("countess"), person("ada")]
    );
    assert_eq!(engine.policy().answered(), 2);
    assert_eq!(engine.policy().refused(), 0);
}

/// A host that ends nobody serves no processor, and the machine is told: each send is
/// `error.execution`, so the document is not left believing that a person was turned
/// out. Red if the send is dropped in silence.
#[test]
fn a_host_that_serves_no_revocation_is_an_error_of_the_send() {
    let mut engine = started();
    engine.raise_external_by_name("person.out", &out("ada"));
    engine.step();
    assert_eq!(engine.policy().refused(), 1);
    assert_eq!(engine.policy().answered(), 1);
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

/// A transport the doorkeeper sends nothing through.
struct Silent;

impl Transport for Silent {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("the doorkeeper answers no request, so nothing is sent to {peer}")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("the doorkeeper binds no causal group: nothing goes to {member} of {peer}")
    }
}

/// The doorkeeper as deploy.yaml would declare it: a pool of one session, whose one
/// peer is who tells it of persons.
const DEPLOYED: Machine = Machine {
    name: DOORKEEPER,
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
        follows: Follows::NONE,
        position_from: None,
        observes: None,
        subscribable: &[],
        readable: &[],
    }),
};

/// What a deployment gives each session: its machine, and nothing else.
struct Serving;

impl SessionHost<Policy> for Serving {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<Policy>,
    ) -> Result<&'s mut Policy, String> {
        Ok(Policy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<Policy>) {}
}

/// One process that serves the doorkeeper. Dropped where it stands, it is killed:
/// nothing is saved, and its lease runs out.
type Process = Pool<Served<Policy, Serving>, Silent, Clock>;

/// What outlives a process: the store that keeps the session and the members of the
/// deployment's open machines, and the clock; and how many envelopes the client sent.
struct World {
    store: MemoryStore,
    clock: Clock,
    sent: u8,
}

impl World {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            clock: Clock {
                now: Arc::new(AtomicU64::new(START_MS)),
                ids: Arc::new(AtomicU64::new(0)),
            },
            sent: 0,
        }
    }

    /// The process `owner`: a pool of the doorkeeper over the world's store.
    fn process(&self, owner: &str) -> Process {
        let pool = Pool::new(
            DEPLOYED,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_MS,
                renew_every_ms: LEASE_MS / 2,
            },
            Served::new(Serving),
            PoolStores::of(Arc::new(self.store.of_machine(DOORKEEPER))),
            Silent,
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        pool
    }

    /// The client tells `process` the event `event` with `data`.
    fn tell(&mut self, process: &Process, event: &str, data: &str) {
        self.sent += 1;
        let id = [self.sent; 16];
        let envelope = Envelope {
            id: (&id).into(),
            source: Bounded::try_from("client").expect("a peer's name fits an envelope"),
            event_type: Bounded::try_from(event).expect("an event's name fits an envelope"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            data: Bounded::try_from(data.as_bytes()).expect("the event's data fits an envelope"),
            ..Envelope::new()
        };
        let key = process.receive("client", envelope.encode_to_vec());
        assert_eq!(key.as_deref(), Some(KEY), "placed in the one session");
        process.run(KEY);
    }

    /// `member` of an open machine made to stand for the person `subject`: its
    /// incarnation.
    fn join(&self, member: &str, subject: &str) -> u64 {
        let now = self.clock.now.load(Ordering::SeqCst);
        let offered = self
            .store
            .offer(member, "n1", TERMS.provisional_ms, now)
            .expect("a join is answered");
        let delegation = Delegation {
            person: Person {
                issuer: ISSUER.to_string(),
                subject: subject.to_string(),
                proved_ms: now,
                method: "pwd".to_string(),
            },
            until_ms: now + TERMS.lease_ms,
            sealed: Vec::new(),
            tag: None,
        };
        let confirming = Exchange {
            incarnation: offered.incarnation,
            mark: 1,
            credential: None,
            delegation: Some(&delegation),
        };
        self.store
            .admit_as(member, &confirming, TERMS, now)
            .expect("an offer is judged");
        assert!(self.stands(member, offered.incarnation), "{member} joined");
        offered.incarnation
    }

    /// Whether `member` stands under `incarnation`.
    fn stands(&self, member: &str, incarnation: u64) -> bool {
        let now = self.clock.now.load(Ordering::SeqCst);
        let judged = self
            .store
            .admit(member, incarnation, 1, TERMS, now)
            .expect("an exchange is judged");
        matches!(judged, Admission::Current { .. })
    }
}

/// The pool serves its sessions the processor, one it starts and one it restores alike,
/// and the write of the run that says a person ends every incarnation that acts for
/// them, of any open machine of the store, and no other's. Red if the pool does not tell
/// the endpoint to serve it, whose session is then answered `error.execution`, if it
/// tells only the endpoint of a new session, or if the write names nobody.
#[test]
fn a_pooled_session_ends_whom_it_names_with_its_write() {
    let mut world = World::new();
    let ada_phone = world.join("phone/a1", "ada");
    let ada_desk = world.join("desk/a2", "ada");
    let grace = world.join("phone/g1", "grace");
    let first = world.process("p1");
    world.tell(&first, "person.out", &out("ada"));
    assert!(!world.stands("phone/a1", ada_phone));
    assert!(!world.stands("desk/a2", ada_desk));
    assert!(world.stands("phone/g1", grace));
    assert!(first.take_errors().is_empty());
    drop(first);

    world.clock.now.fetch_add(LEASE_MS, Ordering::SeqCst);
    let next = world.process("p2");
    let ada_again = world.join("phone/a1", "ada");
    let countess = world.join("phone/c1", "countess");
    world.tell(&next, "person.merged", &merged("countess", "ada"));
    assert!(!world.stands("phone/a1", ada_again));
    assert!(!world.stands("phone/c1", countess));
    assert!(world.stands("phone/g1", grace));
    assert!(next.take_errors().is_empty());
}
