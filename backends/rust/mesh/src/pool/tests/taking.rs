// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A follower is handed an entry only where its configuration takes it (docs/adr/0243, D5): an
//! entry of a journal the session's configuration does not take waits, unread, with every later
//! one of its key, so the session's position and the reader's mark stay below it; it is handed at
//! the first macrostep after which the configuration takes the journal again.

use super::following::say;
use super::journal::{SAID, SAID_RECORD};
use super::*;
use crate::peers::{FollowedEntry, Follows};
use sce_rust_metrics::recording::Recording;
use sce_rust_metrics::Gauge;
use sce_rust_session_store::JournalStore;

/// The journal the takers follow.
const TELLERS: &str = "tellers";

/// A follower of the tellers that leaves its taking state on each fact it takes in, and returns
/// to it on `back` from the client: for each room, the facts it took in, in the order taken.
/// Written by hand in the shape a generated one has to the pool, whose `takes` is its
/// configuration's.
struct Taker {
    taken: Vec<String>,
    taking: bool,
    /// What was posted to its inbox, which it takes in before what a run hands it.
    posted: Arc<Mutex<Posted>>,
    /// The greatest position of the entries it was told it takes.
    position: u64,
    /// How long after a fact it returns to its taking state by itself, as a machine whose delayed
    /// send comes due does; `None` for one that waits for the client.
    rests_ms: Option<u64>,
    /// When it returns, once it rests.
    back_ms: Option<u64>,
}

/// An answer posted to a taker from another thread, as a call of a seam that waits posts one: it
/// leaves the taking state, and says at which position of what it follows it did.
#[derive(Default)]
struct Posted {
    leave: bool,
    left_at: Vec<u64>,
}

impl SessionMachine for Taker {
    fn run(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool {
        let mut stepped = false;
        {
            let mut posted = lock(&self.posted);
            if core::mem::take(&mut posted.leave) {
                posted.left_at.push(self.position);
                self.taking = false;
                stepped = true;
            }
        }
        if self.back_ms.is_some_and(|back| back <= wall_now_ms) {
            self.back_ms = None;
            self.taking = true;
            stepped = true;
        }
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            if event.name == "back" {
                stepped = true;
                self.taking = true;
                continue;
            }
            if event.name != SAID {
                continue;
            }
            assert!(self.taking, "an entry handed to a state that takes none");
            stepped = true;
            match json::parse(&event.metadata.data)
                .ok()
                .and_then(|data| data.member("fact").cloned())
            {
                Some(Value::Text(fact)) => self.taken.push(fact),
                other => panic!("an entry's data holds its fact: {other:?}"),
            }
            self.taking = false;
            self.back_ms = self.rests_ms.map(|rests| wall_now_ms + rests);
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        let current = if self.taking { "taking" } else { "away" };
        Ok(SavedState {
            shape: "taker".to_string(),
            configuration: vec![current.to_string()],
            current: current.to_string(),
            variables: vec![(
                "taken".to_string(),
                Value::Array(self.taken.iter().cloned().map(Value::Text).collect()),
            )],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "taker".to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: Vec::new(),
            host_invoke_starts: Vec::new(),
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        })
    }

    fn finished(&self) -> bool {
        false
    }

    fn takes(&self, journal: &str) -> bool {
        journal != TELLERS || self.taking
    }

    fn took_entry(&mut self, _journal: &str, position: u64) {
        self.position = self.position.max(position);
    }

    fn restore_position(&mut self, position: u64) {
        self.position = self.position.max(position);
    }
}

/// What a saved taker took in.
fn taken_in(state: &SavedState) -> Vec<String> {
    match state.variable("taken") {
        Ok(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Text(fact) => fact.clone(),
                other => panic!("a fact that is {other:?}"),
            })
            .collect(),
        other => panic!("what it took is {other:?}"),
    }
}

/// The factory of takers, each returning to its taking state as `rests_ms` says and taking in what
/// is `posted`.
struct Takers {
    rests_ms: Option<u64>,
    posted: Arc<Mutex<Posted>>,
}

impl SessionFactory<Wire, Clock> for Takers {
    type Machine = Taker;

    fn start(
        &self,
        _tenure: &Arc<Tenure>,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Taker, String> {
        Ok(Taker {
            taken: Vec::new(),
            taking: true,
            posted: Arc::clone(&self.posted),
            position: 0,
            rests_ms: self.rests_ms,
            back_ms: None,
        })
    }

    fn restore(
        &self,
        _tenure: &Arc<Tenure>,
        state: &SavedState,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Taker, String> {
        Ok(Taker {
            taken: taken_in(state),
            taking: state.current == "taking",
            posted: Arc::clone(&self.posted),
            position: 0,
            rests_ms: self.rests_ms,
            back_ms: None,
        })
    }
}

/// The takers, keyed by the `room` field of the entries they follow, following the tellers.
const TAKERS: Machine = Machine {
    name: "takers",
    sessions: Some(Sessions {
        follows: Follows {
            journals: &[TELLERS],
            entries: &[FollowedEntry {
                event: SAID,
                record: SAID_RECORD,
            }],
        },
        ..ROOMS_SESSIONS
    }),
    ..ROOMS
};

/// A pool of the takers kept in `store`, reading its journal, its links up, reporting to
/// `metrics`.
fn takers(
    store: &MemoryStore,
    clock: &Clock,
    metrics: &Arc<Recording>,
) -> Pool<Takers, Wire, Clock> {
    takers_resting(store, clock, metrics, None)
}

/// [`takers`] whose machines return to their taking state `rests_ms` after a fact.
fn takers_resting(
    store: &MemoryStore,
    clock: &Clock,
    metrics: &Arc<Recording>,
    rests_ms: Option<u64>,
) -> Pool<Takers, Wire, Clock> {
    let factory = Takers {
        rests_ms,
        posted: Arc::default(),
    };
    takers_of(store, clock, metrics, factory)
}

/// [`takers`] whose machines `factory` builds.
fn takers_of(
    store: &MemoryStore,
    clock: &Clock,
    metrics: &Arc<Recording>,
    factory: Takers,
) -> Pool<Takers, Wire, Clock> {
    let pool = Pool::observed(
        TAKERS,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        factory,
        Arc::new(store.of_machine("takers")),
        Wire::default(),
        clock.clone(),
        metrics.clone(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"))
    .follow_from(Arc::new(store.clone()));
    pool.peer_ready("client");
    pool
}

/// Follow until the reader hands nothing more, running each session it names.
fn follow_all(pool: &Pool<Takers, Wire, Clock>) {
    for _ in 0..64 {
        let keys = pool.follow();
        if keys.is_empty() {
            return;
        }
        for key in keys {
            pool.run(&key);
        }
    }
    panic!("the reader never stopped handing entries");
}

/// What the durable checkpoint of the taker of `room` holds: the facts it took, and the position
/// of the tellers' journal it took in.
fn taker_of(store: &MemoryStore, room: &str) -> (Vec<String>, Option<u64>) {
    let loaded = checkpoint::load(&store.of_machine("takers"), room)
        .expect("read")
        .expect("a taker saved");
    (
        taken_in(&loaded.checkpoint.state),
        loaded.checkpoint.followed.get(TELLERS).copied(),
    )
}

/// D5: the taker of r1 leaves its taking state on the first fact, so the second is not handed:
/// it is not discarded, the session's position and the reader's mark stay below it, and the
/// entries of another room go on; once the client brings r1 back to its taking state, the second
/// is handed at that macrostep's end. The entry that waits is counted held while it waits. Red if
/// the pool hands an entry to a configuration that does not take its journal, drops one it held,
/// or does not count it.
#[test]
fn a_follower_is_handed_an_entry_only_where_its_configuration_takes_it() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a"), ("r1", "b"), ("r2", "c")]);
    let metrics = Arc::new(Recording::new());
    let pool = takers(&store, &clock, &metrics);
    follow_all(&pool);
    assert_eq!(
        metrics.level(Gauge::HeldEntries),
        1,
        "the second fact waits"
    );
    assert_eq!(taker_of(&store, "r1"), (vec!["a".to_string()], Some(1)));
    assert_eq!(taker_of(&store, "r2"), (vec!["c".to_string()], Some(3)));
    assert_eq!(
        store.read_through("takers").expect("the mark"),
        1,
        "the mark stays below the entry that waits"
    );

    let key = pool
        .receive("client", from_client("back", r#"{"room":"r1"}"#, 1, false))
        .expect("placed in a session");
    pool.run(&key);
    follow_all(&pool);
    assert_eq!(
        taker_of(&store, "r1"),
        (vec!["a".to_string(), "b".to_string()], Some(2))
    );
    assert_eq!(store.read_through("takers").expect("the mark"), 3);
    assert_eq!(metrics.level(Gauge::HeldEntries), 0, "nothing waits");
    assert!(pool.take_errors().is_empty());
}

/// D5: a pool that stops lets go of the entry a session holds and does not run for it; the
/// session is saved where it stands, and the reader of the next process hands the entry again from
/// the mark, where it waits again until the configuration takes its journal. Red if a stopping pool
/// keeps counting what it let go of, or the entry is lost with the process.
#[test]
fn an_entry_that_waits_is_handed_again_by_the_next_process() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a"), ("r1", "b")]);
    let metrics = Arc::new(Recording::new());
    let pool = takers(&store, &clock, &metrics);
    follow_all(&pool);
    assert_eq!(
        metrics.level(Gauge::HeldEntries),
        1,
        "the second fact waits"
    );
    let report = pool.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(report.saved, vec!["r1".to_string()], "{report:?}");
    assert_eq!(
        metrics.level(Gauge::HeldEntries),
        0,
        "let go of with the inbox"
    );
    assert_eq!(store.read_through("takers").expect("the mark"), 1);

    let next = Arc::new(Recording::new());
    let pool = takers(&store, &clock, &next);
    follow_all(&pool);
    assert_eq!(taker_of(&store, "r1"), (vec!["a".to_string()], Some(1)));
    assert_eq!(
        next.level(Gauge::HeldEntries),
        1,
        "handed again, and it waits again"
    );
    let key = pool
        .receive("client", from_client("back", r#"{"room":"r1"}"#, 1, false))
        .expect("placed in a session");
    pool.run(&key);
    follow_all(&pool);
    assert_eq!(
        taker_of(&store, "r1"),
        (vec!["a".to_string(), "b".to_string()], Some(2))
    );
    assert_eq!(next.level(Gauge::HeldEntries), 0, "nothing waits");
    assert!(pool.take_errors().is_empty());
}

/// D5: a session that holds an entry its configuration does not take is kept in memory past
/// `idle_ms`, and the pool names no moment to let it go, while the session of another room, which
/// holds nothing, is let go of. Red if `next_wake_ms` names the idle moment of the session it
/// keeps: past it, a host that sleeps by the answer is woken without end.
#[test]
fn a_session_that_holds_an_entry_names_no_idle_moment() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a"), ("r1", "b"), ("r2", "c")]);
    let metrics = Arc::new(Recording::new());
    let pool = takers(&store, &clock, &metrics);
    follow_all(&pool);
    assert_eq!(
        metrics.level(Gauge::HeldEntries),
        1,
        "the second fact waits"
    );
    clock.advance(2_000);
    assert_eq!(
        pool.evict_idle(),
        ["r2".to_string()],
        "only r2 holds nothing"
    );
    let next = pool.next_wake_ms().expect("a lease to renew");
    assert!(
        next > clock.at(),
        "nothing is to be done now: woken at {next}, and it is {}",
        clock.at()
    );
    assert!(pool.take_errors().is_empty());
}

/// D5: what was posted to a session's machine before its entry is handed runs before the
/// configuration is asked, so an answer that leaves the taking state leaves the entry waiting, unread
/// and not passed, and reads the position the session had taken in, not the entry's (docs/adr/0116,
/// "Amendment of 2026-12-25"). The next process tells the machine it restores that position. Red if
/// the pool asks the configuration before that run (`Pool::serve_turn`), tells the machine the entry
/// before it, or tells a restored machine no position (`SessionMachine::restore_position`).
#[test]
fn an_entry_waits_when_what_was_posted_before_it_leaves_the_taking_state() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a"), ("r1", "b")]);
    let posted: Arc<Mutex<Posted>> = Arc::default();
    let process = |metrics: &Arc<Recording>| {
        let factory = Takers {
            rests_ms: None,
            posted: Arc::clone(&posted),
        };
        takers_of(&store, &clock, metrics, factory)
    };
    let back = |pool: &Pool<Takers, Wire, Clock>, n: u32| {
        let key = pool
            .receive("client", from_client("back", r#"{"room":"r1"}"#, n, false))
            .expect("placed in a session");
        pool.run(&key);
    };
    let metrics = Arc::new(Recording::new());
    let pool = process(&metrics);
    lock(&posted).leave = true;
    follow_all(&pool);
    assert_eq!(lock(&posted).left_at, [0], "it left before the first fact");
    assert_eq!(taker_of(&store, "r1"), (Vec::new(), None), "the fact waits");
    assert_eq!(metrics.level(Gauge::HeldEntries), 2, "and the next with it");

    back(&pool, 1);
    follow_all(&pool);
    assert_eq!(taker_of(&store, "r1"), (vec!["a".to_string()], Some(1)));
    pool.stop(Instant::now() + Duration::from_secs(5));

    let pool = process(&Arc::new(Recording::new()));
    lock(&posted).leave = true;
    back(&pool, 2);
    assert_eq!(
        lock(&posted).left_at,
        [0, 1],
        "the restored machine is told the position its checkpoint keeps"
    );
    follow_all(&pool);
    assert_eq!(
        taker_of(&store, "r1"),
        (vec!["a".to_string(), "b".to_string()], Some(2))
    );
    assert!(pool.take_errors().is_empty());
}

/// D5: an entry that waits is handed in the run that brings the session back to a state that takes
/// its journal, whatever brings it: here a delayed send of its own, which no input of the inbox is.
/// Red if a run takes what its inbox holds only before it drives the machine (`Pool::serve`): the
/// entry then waits for a later input of the key, which a follower that carries its entries out
/// one at a time never has.
#[test]
fn an_entry_that_waits_is_handed_in_the_run_that_returns_to_its_taking_state() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a"), ("r1", "b")]);
    let metrics = Arc::new(Recording::new());
    let pool = takers_resting(&store, &clock, &metrics, Some(500));
    follow_all(&pool);
    assert_eq!(taker_of(&store, "r1"), (vec!["a".to_string()], Some(1)));
    assert_eq!(
        metrics.level(Gauge::HeldEntries),
        1,
        "the second fact waits"
    );
    clock.advance(500);
    pool.run("r1");
    assert_eq!(
        taker_of(&store, "r1"),
        (vec!["a".to_string(), "b".to_string()], Some(2)),
        "one run returns it and hands the entry"
    );
    assert_eq!(metrics.level(Gauge::HeldEntries), 0, "nothing waits");
    assert!(pool.take_errors().is_empty());
}
