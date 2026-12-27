// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A session of one machine asks a session of another over the store, at a position of the
//! journals the other follows (docs/adr/0116, "Amendment of 2026-12-25"): the envelope waits until
//! the pool's reader has passed the position, as one a client sent does, and one that carries a
//! position that will not come is refused by the session it was sent to, which tells the session
//! that asked.

use super::queuing::{over_store_to, queue};
use super::reading::{
    ask, decided, deciders_machine, decisions, follow_all, say, tellers_through, Deciders,
};
use super::*;
use crate::queues::Queues;
use sce_rust_session_store::{AsOf, AsOfCursor, AsOfError, JournalPage, Observation, Stream};

/// The client of both machines, over `wss`.
const FROM_CLIENT: Peer = Peer {
    name: "client",
    config: CLIENT,
    link: PeerLink::WssAccept { keepalive_ms: None },
};

/// The lobby: rooms of its own, which ask the deciders over the store.
const LOBBY: Machine = Machine {
    name: "lobby",
    peers: &[FROM_CLIENT, over_store_to("deciders", 1_024)],
    ..ROOMS
};

/// The lobby, its queue to the deciders two envelopes wide.
const NARROW_LOBBY: Machine = Machine {
    peers: &[FROM_CLIENT, over_store_to("deciders", 2)],
    ..LOBBY
};

/// What the deciders are bound to.
const TO_LOBBY: &[Peer] = &[FROM_CLIENT, over_store_to("lobby", 1_024)];

/// What the deciders are bound to, their queue to the lobby one envelope wide.
const NARROW_TO_LOBBY: &[Peer] = &[FROM_CLIENT, over_store_to("lobby", 1)];

/// The deciders, which read the position of what they are asked from its `after`, bound to
/// `peers`.
fn asked_deciders(peers: &'static [Peer]) -> Machine {
    Machine {
        peers,
        ..deciders_machine(Some("after"), 64)
    }
}

/// One process: the store its machines share, the store bindings of its pools, and its clock.
struct Process {
    store: MemoryStore,
    queues: Arc<Queues>,
    clock: Clock,
    probe: Arc<Probe>,
}

impl Process {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            queues: Queues::new(),
            clock: Clock::new(),
            probe: Arc::new(Probe::default()),
        }
    }

    /// A pool of `machine`, its sessions made by `factory`, over the store.
    fn pool<F: SessionFactory<Wire, Clock>>(
        &self,
        machine: Machine,
        factory: F,
    ) -> Pool<F, Wire, Clock> {
        Pool::over_store(
            machine,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            factory,
            Arc::new(self.store.of_machine(machine.name)),
            Arc::clone(&self.queues),
            Wire::default(),
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pool over the store: {error:?}"))
    }

    fn rooms(&self, machine: Machine) -> Pool<Rooms, Wire, Clock> {
        self.pool(
            machine,
            Rooms {
                probe: Arc::clone(&self.probe),
            },
        )
    }

    /// A pool of the deciders bound to `peers`, reading the store's journal.
    fn deciders(&self, peers: &'static [Peer]) -> Pool<Deciders, Wire, Clock> {
        self.pool(asked_deciders(peers), Deciders)
            .follow_from(Arc::new(self.store.clone()))
    }

    /// Make the room `room` of `pool` ask, by the client's `n`th envelope and a send whose id is
    /// `s<n>`, the session `join` of the machine `to` at the position `after`, a JSON value.
    fn ask(
        &self,
        pool: &Pool<Rooms, Wire, Clock>,
        (room, n): (&str, u32),
        (to, join): (&str, &str),
        after: &str,
    ) {
        let data = alloc::format!(
            r#"{{"room":"{room}","to":"{to}","join":"{join}","id":"s{n}","at":{after}}}"#
        );
        let key = pool
            .receive("client", from_client("ask.after", &data, n, false))
            .expect("a session of the asking machine");
        pool.run(&key);
    }

    /// How many envelopes the queue from `sender` to `receiver` holds.
    fn depth(&self, sender: &str, receiver: &str) -> u64 {
        self.store
            .queue_depth(queue(sender, receiver))
            .expect("the queue's depth")
    }

    /// The `error.communication` events the rooms were told since the last call, each its room,
    /// its `_event.sendid`, and its data's `reason`, `status` and `detail`.
    fn failures(&self) -> Vec<[String; 5]> {
        core::mem::take(&mut *lock(&self.probe.failed))
            .into_iter()
            .map(|(room, send_id, data)| {
                let data = json::parse(&data).expect("the event's data");
                let text = |name: &str| match data.member(name) {
                    Some(Value::Text(text)) => text.clone(),
                    _ => String::new(),
                };
                [
                    room,
                    send_id,
                    text("reason"),
                    text("status"),
                    text("detail"),
                ]
            })
            .collect()
    }
}

/// Read the queues of `pool` once and run each session it names.
fn take_in<F: SessionFactory<Wire, Clock>>(pool: &Pool<F, Wire, Clock>) -> Vec<String> {
    let keys = pool.read_queues();
    for key in &keys {
        pool.run(key);
    }
    keys
}

/// Items 1 and 2: an envelope of the store that carries a position waits in its session's inbox
/// until the reader has passed it, the later envelope of the same queue behind it, while a
/// client's envelope is taken in; the reader's mark then answers the session, which takes both in
/// their order, on every entry at or below the position. Red if the position is not read (the
/// first decision is made on nothing), or if the later envelope is taken past the one that waits,
/// which is then below the session's position of the queue and dropped as a repeat.
#[test]
fn an_envelope_over_the_store_waits_until_the_reader_has_passed_its_position() {
    let process = Process::new();
    let (store, clock) = (&process.store, &process.clock);
    say(store, clock, 1, &[("r1", "a"), ("r1", "b"), ("r2", "c")]);
    let lobby = process.rooms(LOBBY);
    let deciders = process.deciders(TO_LOBBY);
    process.ask(&lobby, ("l1", 1), ("deciders", "r1"), "2");
    process.ask(&lobby, ("l1", 2), ("deciders", "r1"), "null");
    assert_eq!(take_in(&deciders), ["r1"]);
    assert!(decisions(store, "r1").is_empty(), "both wait");
    let key = deciders
        .receive("client", ask(r#"{"room":"r1"}"#, 3))
        .expect("placed in a session");
    deciders.run(&key);
    assert_eq!(
        decisions(store, "r1"),
        [("0".to_string(), Vec::new())],
        "the client's is taken past them"
    );
    assert!(take_in(&deciders).is_empty(), "both are out");
    assert_eq!(process.depth("lobby", "deciders"), 2, "neither passed");

    follow_all(&deciders);
    assert_eq!(
        decisions(store, "r1")[1..],
        [
            ("2".to_string(), tellers_through(2)),
            ("2".to_string(), tellers_through(2)),
        ]
    );
    assert!(take_in(&deciders).is_empty());
    assert_eq!(process.depth("lobby", "deciders"), 0);
    assert_eq!(process.depth("deciders", "lobby"), 0, "nothing refused");
    assert!(lobby.take_errors().is_empty() && deciders.take_errors().is_empty());
}

/// Items 2 and 3: an envelope whose position is above the journal's horizon, or is no position,
/// is refused by the session it was sent to: its document is told nothing and its envelope leaves
/// the queue; the session that sent it is told `error.communication` with the reason
/// `sendRefused`, by its own send's id. Red if the envelope is held for a position that never
/// comes, taken in as if it carried none, dropped without the sender being told, or told without
/// the send's id.
#[test]
fn a_position_that_will_not_come_is_refused_to_the_session_that_asked() {
    let process = Process::new();
    let store = &process.store;
    say(store, &process.clock, 1, &[("r1", "a")]);
    let lobby = process.rooms(LOBBY);
    let deciders = process.deciders(TO_LOBBY);
    let long = "7".repeat(300_000);
    for (n, after, detail) in [
        (1, "2", "above the journal's horizon, 1"),
        (2, "-1", "'after' is -1, which is no position"),
        (3, r#""one""#, r#"'after' is "one", which is no position"#),
        (4, long.as_str(), "a number of 300000 characters"),
    ] {
        process.ask(&lobby, ("l1", n), ("deciders", "r1"), after);
        assert_eq!(take_in(&deciders), ["r1"], "{detail}");
        assert_eq!(take_in(&lobby), ["l1"], "{detail}");
        let failures = process.failures();
        let [[room, send_id, reason, status, told]] = failures.as_slice() else {
            panic!("one refusal: {failures:?}");
        };
        assert_eq!(
            [room, send_id, reason, status],
            [
                "l1",
                &alloc::format!("s{n}"),
                "sendRefused",
                "invalidArgument"
            ]
        );
        assert!(told.contains(detail), "{told}");
    }
    assert!(decided(store, "r1").is_empty(), "its document told nothing");
    assert!(take_in(&deciders).is_empty() && take_in(&lobby).is_empty());
    assert_eq!(process.depth("lobby", "deciders"), 0);
    assert_eq!(process.depth("deciders", "lobby"), 0);
    assert_eq!(
        *lock(&process.probe.unhandled),
        ["error.communication"; 4],
        "no notice is an event of its own"
    );
    assert!(lobby.take_errors().is_empty() && deciders.take_errors().is_empty());
}

/// An envelope whose data is nothing but opening brackets carries no position and is refused as
/// one whose data is no JSON is, on an eighth of the stack a Rust thread has unless it is told
/// another: the pool reads a sender's data for its position before its machine does. Red, by the
/// end of the process, if `position_in` reads it by a reader with no bound.
#[test]
fn data_of_brackets_carries_no_position_and_spends_no_stack() {
    const SMALL_STACK: usize = 256 * 1024;
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(|| {
            for text in ["[".repeat(200_000), r#"{"after":"#.repeat(200_000)] {
                assert_eq!(
                    position_in(&text, "after"),
                    Err(
                        "its data is nested deeper than the 64 levels a JSON text is read to"
                            .to_string()
                    )
                );
            }
        })
        .expect("a thread of a small stack")
        .join()
        .expect("the data was answered");
}

/// Item 2: a pool given no journal passes no position of one, and refuses as its own failure. Red
/// if the envelope waits for a reader that never reads.
#[test]
fn a_pool_given_no_journal_refuses_a_position_as_its_own_failure() {
    let process = Process::new();
    let lobby = process.rooms(LOBBY);
    let deciders = process.pool(asked_deciders(TO_LOBBY), Deciders);
    process.ask(&lobby, ("l1", 1), ("deciders", "r1"), "1");
    assert_eq!(take_in(&deciders), ["r1"]);
    assert_eq!(take_in(&lobby), ["l1"]);
    let failures = process.failures();
    let [[_, _, reason, status, detail]] = failures.as_slice() else {
        panic!("one refusal: {failures:?}");
    };
    assert_eq!([reason, status], ["sendRefused", "internalError"]);
    assert!(detail.contains("reads no journal"), "{detail}");
}

/// Item 7: a sender that asks at positions that will not come, more often than its window holds
/// envelopes, is told of each and finds a place for the next: a refused envelope leaves its queue.
/// Red if a refused envelope keeps its place: the third send then finds the window full, and is
/// told `backpressureDrop`.
#[test]
fn repeated_bogus_positions_give_the_senders_places_back() {
    let process = Process::new();
    let lobby = process.rooms(NARROW_LOBBY);
    let deciders = process.deciders(TO_LOBBY);
    let mut told = Vec::new();
    for n in 1..=6 {
        process.ask(&lobby, ("l1", n), ("deciders", "r1"), "1000000");
        take_in(&deciders);
        take_in(&lobby);
        told.extend(process.failures());
    }
    let expected: Vec<(String, &str)> = (1..=6)
        .map(|n| (alloc::format!("s{n}"), "sendRefused"))
        .collect();
    let told: Vec<(String, &str)> = told
        .iter()
        .map(|[_, send_id, reason, ..]| (send_id.clone(), reason.as_str()))
        .collect();
    assert_eq!(told, expected);
    assert!(take_in(&deciders).is_empty() && take_in(&lobby).is_empty());
    assert_eq!(process.depth("lobby", "deciders"), 0);
    assert!(lobby.take_errors().is_empty() && deciders.take_errors().is_empty());
}

/// Item 5: an envelope to refuse whose notice finds no place in the queue back, twice its window
/// being counted there, stays in its queue and is refused once the sender took notices in; none of
/// them is lost. Red if it is refused with no notice, or handed past the bound.
#[test]
fn a_refusal_whose_notice_has_no_place_waits_in_its_queue() {
    let process = Process::new();
    let lobby = process.rooms(LOBBY);
    let deciders = process.deciders(NARROW_TO_LOBBY);
    for (n, room) in (1..).zip(["r1", "r1", "r1", "r2"]) {
        process.ask(&lobby, ("l1", n), ("deciders", room), "9");
    }
    assert_eq!(take_in(&deciders), ["r1"], "the places of two notices");
    assert_eq!(process.depth("deciders", "lobby"), 2);
    assert!(take_in(&deciders).is_empty(), "no place for the third");
    assert_eq!(
        process.depth("lobby", "deciders"),
        2,
        "it and the fourth stay"
    );

    assert_eq!(take_in(&lobby), ["l1"]);
    assert!(take_in(&lobby).is_empty(), "the notices passed");
    assert_eq!(take_in(&deciders), ["r1", "r2"]);
    assert_eq!(take_in(&lobby), ["l1"]);
    let send_ids: Vec<String> = process
        .failures()
        .into_iter()
        .map(|[_, send_id, ..]| send_id)
        .collect();
    assert_eq!(send_ids, ["s1", "s2", "s3", "s4"]);
    assert!(lobby.take_errors().is_empty() && deciders.take_errors().is_empty());
}

/// Items 4 and 5: two machines, the window of each to the other full of an envelope the other
/// refuses, both tell each other: a notice has a place where a send has none, and taking one in
/// needs none. Red if a notice is admitted as a send is: each machine then waits for the place the
/// other's refused envelope holds.
#[test]
fn two_machines_that_refuse_each_other_both_tell() {
    const NORTH: Machine = Machine {
        name: "north",
        peers: &[FROM_CLIENT, over_store_to("south", 1)],
        sessions: Some(Sessions {
            position_from: Some("after"),
            observes: None,
            ..ROOMS_SESSIONS
        }),
        ..ROOMS
    };
    const SOUTH: Machine = Machine {
        name: "south",
        peers: &[FROM_CLIENT, over_store_to("north", 1)],
        ..NORTH
    };
    let process = Process::new();
    let journal: Arc<dyn JournalStore> = Arc::new(process.store.clone());
    let north = process.rooms(NORTH).follow_from(Arc::clone(&journal));
    let south = process.rooms(SOUTH).follow_from(journal);
    process.ask(&north, ("n1", 1), ("south", "s1"), "9");
    process.ask(&south, ("s2", 2), ("north", "n2"), "9");
    assert_eq!(process.depth("north", "south"), 1);
    assert_eq!(process.depth("south", "north"), 1);
    for _ in 0..4 {
        take_in(&north);
        take_in(&south);
    }
    let mut told: Vec<(String, String, String)> = process
        .failures()
        .into_iter()
        .map(|[room, send_id, reason, ..]| (room, send_id, reason))
        .collect();
    told.sort();
    let refused = |room: &str, send_id: &str| {
        (
            room.to_string(),
            send_id.to_string(),
            "sendRefused".to_string(),
        )
    };
    assert_eq!(told, [refused("n1", "s1"), refused("s2", "s2")]);
    assert_eq!(process.depth("north", "south"), 0);
    assert_eq!(process.depth("south", "north"), 0);
}

/// Item 5: the place a notice was given is given back when its session never sends it: here the
/// session's key is another process's by the time it runs. Red if the place is kept, and the
/// queue's bound shrinks by one for each refusal another process makes.
#[test]
fn a_notice_that_is_never_sent_gives_its_place_back() {
    let process = Process::new();
    let lobby = process.rooms(LOBBY);
    let deciders = process.deciders(NARROW_TO_LOBBY);
    process.ask(&lobby, ("l1", 1), ("deciders", "r1"), "9");
    assert_eq!(deciders.read_queues(), ["r1"]);
    let of_deciders = process.store.of_machine("deciders");
    of_deciders
        .acquire("r1", "p2", LEASE_TTL_MS, process.clock.at())
        .expect("free until now");
    deciders.run("r1");
    let reserve = || {
        process
            .queues
            .reserve_notice(&of_deciders, queue("deciders", "lobby"), 1)
            .expect("the depth read")
    };
    assert!(reserve() && reserve(), "both places are free");
    assert!(!reserve());
}

/// Item 6: while the store does not answer the journal's horizon, an envelope is neither handed
/// nor refused, nor is a later one of its session handed past it, and the host is told; both are
/// judged once the store answers. Red if the envelope is refused for an outage, or taken in on
/// whatever its session had read.
#[test]
fn an_envelope_is_judged_once_the_store_answers_the_horizon() {
    let process = Process::new();
    let store = &process.store;
    say(store, &process.clock, 1, &[("r1", "a")]);
    let lobby = process.rooms(LOBBY);
    let journal = Arc::new(Outage {
        inner: store.clone(),
        down: AtomicBool::new(true),
        ..Outage::default()
    });
    let deciders = process
        .pool(asked_deciders(TO_LOBBY), Deciders)
        .follow_from(journal.clone());
    process.ask(&lobby, ("l1", 1), ("deciders", "r1"), "1");
    process.ask(&lobby, ("l1", 2), ("deciders", "r1"), "null");
    assert!(take_in(&deciders).is_empty(), "nothing handed");
    let errors = deciders.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
        "{errors:?}"
    );
    assert_eq!(process.depth("deciders", "lobby"), 0, "nothing refused");

    journal.down.store(false, Ordering::SeqCst);
    assert_eq!(take_in(&deciders), ["r1"]);
    follow_all(&deciders);
    assert_eq!(
        decisions(store, "r1"),
        [
            ("1".to_string(), tellers_through(1)),
            ("1".to_string(), tellers_through(1)),
        ]
    );
    assert!(deciders.take_errors().is_empty());
}

/// docs/adr/0248, D4: a journal that is away is asked for its horizon once a reading, whatever the
/// number of envelopes that carry a position, and each is judged once it answers. A client's envelope
/// that carries one is not kept, and its receipt says that the store was away, so a host hands on
/// nothing more of the exchange that carried it. Red if the reading goes on past the first envelope,
/// which asks three times, and if the receipt says nothing.
#[test]
fn a_journal_that_is_away_is_asked_for_its_horizon_once_a_reading() {
    let process = Process::new();
    let store = &process.store;
    say(store, &process.clock, 1, &[("r1", "a")]);
    let lobby = process.rooms(LOBBY);
    let journal = Arc::new(Outage {
        inner: store.clone(),
        down: AtomicBool::new(true),
        ..Outage::default()
    });
    let deciders = process
        .pool(asked_deciders(TO_LOBBY), Deciders)
        .follow_from(journal.clone());
    for (n, room) in (1..).zip(["r1", "r2", "r3"]) {
        process.ask(&lobby, ("l1", n), ("deciders", room), "1");
    }
    assert!(take_in(&deciders).is_empty(), "nothing handed");
    let errors = deciders.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
        "asked once: {errors:?}"
    );
    let asked = |n| deciders.receive_with_receipt("client", ask(r#"{"room":"r4","after":1}"#, n));
    let (key, receipt) = asked(4);
    assert_eq!((key, receipt.fate()), (None, Fate::Lost));
    assert!(receipt.store_away());

    journal.down.store(false, Ordering::SeqCst);
    assert_eq!(take_in(&deciders), ["r1", "r2", "r3"]);
    let (key, receipt) = asked(5);
    assert_eq!(key.as_deref(), Some("r4"));
    assert!(!receipt.store_away());
}

/// What another thread does while a journal is read.
type Meanwhile = Box<dyn FnOnce() + Send>;

/// A store whose journal does not answer while it is `down`, and during whose next reading
/// `meanwhile` runs, as what another thread does then.
#[derive(Default)]
pub(super) struct Outage {
    pub(super) inner: MemoryStore,
    pub(super) down: AtomicBool,
    pub(super) meanwhile: Mutex<Option<Meanwhile>>,
}

impl SessionStore for Outage {
    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        SessionStore::get(&self.inner, key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.inner.write(key, write)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.inner.due_before(ms, limit)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.inner.acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.inner.renew(key, fence, ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.inner.release(key, fence)
    }
}

impl JournalStore for Outage {
    fn store_identity(&self) -> Result<String, Failure> {
        self.inner.store_identity()
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
        if self.down.load(Ordering::SeqCst) {
            return Err(Failure::new("the journal is unavailable"));
        }
        let meanwhile = lock(&self.meanwhile).take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        JournalStore::after(&self.inner, position, limit)
    }

    fn stream(&self, stream: Stream<'_>, after: u64, limit: usize) -> Result<JournalPage, Failure> {
        self.inner.stream(stream, after, limit)
    }

    fn position_at(&self, ms: u64) -> Result<u64, Failure> {
        self.inner.position_at(ms)
    }

    fn as_of(
        &self,
        stream: Stream<'_>,
        as_of: &AsOf,
        after: AsOfCursor,
        limit: usize,
    ) -> Result<JournalPage, AsOfError> {
        self.inner.as_of(stream, as_of, after, limit)
    }

    fn observe(
        &self,
        name: &str,
        origin: &str,
        version: &[u8],
        fact: &Fact<'_>,
        now_ms: u64,
    ) -> Result<Observation, Failure> {
        self.inner.observe(name, origin, version, fact, now_ms)
    }

    fn reseal_journaled(&self, position: u64, held: &[u8], data: &[u8]) -> Result<bool, Failure> {
        self.inner.reseal_journaled(position, held, data)
    }

    fn read_through(&self, reader: &str) -> Result<u64, Failure> {
        self.inner.read_through(reader)
    }

    fn keep_read(&self, reader: &str, position: u64) -> Result<u64, Failure> {
        self.inner.keep_read(reader, position)
    }
}
