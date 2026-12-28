// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A call of a seam that waits (docs/adr/0243, D1), made by a generated machine
//! served as the session of a keyed pool (docs/adr/0112): what the call
//! answered reaches the machine through its inbox and not through the pool, so
//! the pool learns of it from the run that takes it in. That run is saved as
//! any other is, and with it the page a pull took and the cursor past it (D2).
//! Until it, the pool keeps the session in memory, however long the call runs,
//! since the answer reaches no other machine.
//!
//! The machine is the `watcher` of
//! `a_pulled_page_is_taken_in_with_the_cursor_past_it.rs`, generated under
//! `src/integration/pulling_seam/`. The runner holds each call until the test
//! runs it, and the waker of the inbox is the host's: it names the key to run.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sce_forge_runtime::codec::Bounded;
use sce_portable_bytes::{Inline, SceBytes, SceString};
use sce_rust_mesh::checkpoint::{self, Checkpoint};
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::{Engine, SeamCall, SeamCallCancel, SeamCallRunner};
use sce_rust_session_store::{JournalStore, MemoryStore, Stream, Tenure};
use sce_rust_tests::integration::pulling_seam::item_changed::ItemChangedPayload;
use sce_rust_tests::integration::pulling_seam::pull_outcome::PullOutcome;
use sce_rust_tests::integration::pulling_seam::pulled::PulledPayload;
use sce_rust_tests::integration::pulling_seam::tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerCaller, TrackerCalls, TrackerChangesChange,
    TrackerChangesEntry, TrackerChangesPage, TrackerWorld,
};
use sce_rust_tests::integration::pulling_seam::{WatcherActions, WatcherPolicy, WatcherSeams};

/// The machine's name in its deployment, which its sessions are kept under.
const WATCHER: &str = "watcher";

/// The observed stream its call names.
const STREAM: &str = "tickets";

/// The key of the one session of a pool that keeps one.
const KEY: &str = "";

/// The wall clock every test starts at.
const T0: u64 = 1_700_000_000_000;

/// How long a session with nothing pending stays in memory.
const IDLE_MS: u64 = 1_000;

/// How long a process that ended still leases its sessions: less than the
/// `within` of the seam's operation.
const LEASE_TTL_MS: u64 = 4_000;

/// The other system, which only makes the handle of a call.
struct Source;

impl TrackerWorld for Source {
    type Call = Vec<u8>;

    fn call(&mut self, identity: &[u8]) -> Self::Call {
        identity.to_vec()
    }
}

/// A body that answers every call with one change of one item and the cursor
/// past it.
struct OneChange;

impl Tracker<Source> for OneChange {
    fn changes(
        &mut self,
        _world: &mut Source,
        _call: Vec<u8>,
        page: &mut TrackerChangesPage,
        _cursor: &TrackerBytesJournalCursor,
        _most: u16,
    ) -> PulledPayload<Inline> {
        let entry = TrackerChangesEntry {
            origin: SceString::from_text("item-7").expect("an origin within its bound"),
            version: SceBytes::from_slice(b"v1").expect("a version within its bound"),
            change: TrackerChangesChange::Changed(ItemChangedPayload {
                title: SceString::from_text("Draft").expect("a title within its bound"),
                at: 1_699_999_000_000,
            }),
        };
        page.push(entry).expect("a page holds one change");
        PulledPayload {
            outcome: PullOutcome::Pulled,
            next: SceBytes::from_slice(b"c2").expect("a cursor within its bound"),
            more: false,
            changes: 1,
        }
    }
}

/// The clock the checked caller times a call that does not wait by.
fn still() -> u64 {
    0
}

/// The machine's host: the checked caller of the seam over the body.
struct Host {
    tracker: TrackerCaller<OneChange, Source, fn() -> u64>,
}

impl WatcherSeams for Host {
    fn tracker(&mut self) -> &mut dyn TrackerCalls {
        &mut self.tracker
    }
}

impl WatcherActions for Host {}

type Policy = WatcherPolicy<Host>;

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
}

/// What the deployment gives each session: its host, the runner of its calls,
/// and a waker that counts the times the key is to be run.
struct Watching {
    runner: Holding,
    woken: Arc<AtomicUsize>,
}

impl SessionHost<Policy> for Watching {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<Policy>,
    ) -> Result<&'s mut Policy, String> {
        let host = Host {
            tracker: TrackerCaller::new(OneChange, Source, still as fn() -> u64),
        };
        Ok(Policy::new_in_place(slot, host))
    }

    fn register(&self, _tenure: &Arc<Tenure>, engine: &mut Engine<Policy>) {
        engine.serve_seam_calls(self.runner.clone());
        let woken = Arc::clone(&self.woken);
        engine.inbox().wake_with(Some(Arc::new(move || {
            woken.fetch_add(1, Ordering::SeqCst);
        })));
    }
}

/// The clock of a test, which its clones share.
#[derive(Clone)]
struct Clock {
    now: Arc<AtomicU64>,
    ids: Arc<AtomicU64>,
}

impl Clock {
    fn new() -> Self {
        Self {
            now: Arc::new(AtomicU64::new(T0)),
            ids: Arc::new(AtomicU64::new(0)),
        }
    }

    fn at(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    fn advance(&self, ms: u64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.at()).expect("a moment an i64 counts")
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.at()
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

/// A transport the machine sends nothing through.
struct Silent;

impl Transport for Silent {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("the watcher answers no request, so nothing is sent to {peer}")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("the watcher binds no causal group, so nothing is sent to {member} of {peer}")
    }
}

/// The watcher as deploy.yaml would declare it: a pool of one session whose one
/// peer is the client.
const DEPLOYED: Machine = Machine {
    name: WATCHER,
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
        idle_ms: IDLE_MS,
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

/// The pool, its store and clock, the runner that holds its calls, and how
/// often its key was to be run for what the inbox took.
struct Watched {
    pool: Pool<Served<Policy, Watching>, Silent, Clock>,
    store: MemoryStore,
    clock: Clock,
    runner: Holding,
    woken: Arc<AtomicUsize>,
}

/// A pool of the watcher over a store of its own, its link up.
fn watched() -> Watched {
    watched_over("p1", MemoryStore::new(), Clock::new())
}

/// A pool of the watcher as the process `owner` serves it over `store`, its
/// link up.
fn watched_over(owner: &str, store: MemoryStore, clock: Clock) -> Watched {
    let (runner, woken) = (Holding::default(), Arc::new(AtomicUsize::new(0)));
    let pool = Pool::new(
        DEPLOYED,
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Served::new(Watching {
            runner: runner.clone(),
            woken: Arc::clone(&woken),
        }),
        PoolStores::of(Arc::new(store.of_machine(WATCHER))),
        Silent,
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready("client");
    Watched {
        pool,
        store,
        clock,
        runner,
        woken,
    }
}

impl Watched {
    /// The client tells the session to pull, its `n`th event, and the session
    /// is run: its call is handed to the runner.
    fn ask(&self, n: u8) -> SeamCall {
        let id = [n; 16];
        let envelope = Envelope {
            id: (&id).into(),
            source: Bounded::try_from("client").expect("a peer's name fits an envelope"),
            event_type: Bounded::try_from("pull").expect("an event's name fits an envelope"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            ..Envelope::new()
        };
        let key = self.pool.receive("client", envelope.encode_to_vec());
        assert_eq!(key.as_deref(), Some(KEY), "placed in the one session");
        self.pool.run(KEY);
        self.runner.take_one()
    }

    /// The session's durable checkpoint.
    fn saved(&self) -> Checkpoint {
        checkpoint::load(&self.store.of_machine(WATCHER), KEY)
            .expect("the store is read")
            .expect("the session was saved")
            .checkpoint
    }

    /// How many entries the observed stream holds.
    fn entries(&self) -> usize {
        self.store
            .stream(Stream::Observed { name: STREAM }, 0, 16)
            .expect("the stream is read")
            .entries
            .len()
    }
}

/// docs/adr/0243, D2: the run that takes the completion of a pull in is saved
/// by the write that appends the page and keeps the cursor past it, though the
/// pool handed the machine nothing and no delayed send came due. The waker of
/// the inbox tells the host there is such a run to make. Red if a run that took
/// in only what was posted to the engine's inbox is no run to save
/// (`ServedMachine::drive` not reading `EngineState::inputs_taken`): the state,
/// the page and the cursor then wait in memory for a later input.
#[test]
fn the_run_that_takes_a_calls_answer_in_is_saved_with_the_page_it_took() {
    let watched = watched();
    let call = watched.ask(1);
    let asked = watched.saved();
    assert_eq!(asked.state.current, "pulling");
    assert_eq!(asked.state.host_invokes.len(), 1, "the call is running");
    assert!(asked.pulled.is_empty(), "no page moved the cursor yet");

    let told = watched.woken.load(Ordering::SeqCst);
    assert!(call.run(), "the inbox takes the answer");
    assert_eq!(
        watched.woken.load(Ordering::SeqCst),
        told + 1,
        "the host is told to run the key"
    );
    assert_eq!(watched.entries(), 0, "nothing is taken in before the run");
    watched.pool.run(KEY);

    let answered = watched.saved();
    assert_eq!(answered.state.current, "idle");
    assert!(answered.state.host_invokes.is_empty(), "the call is over");
    assert_eq!(
        answered.pulled.get(STREAM).map(Vec::as_slice),
        Some(b"c2".as_slice()),
        "the cursor past the page"
    );
    assert_eq!(watched.entries(), 1, "the page's one change");

    // A run that takes nothing in writes nothing.
    watched.pool.run(KEY);
    assert_eq!(watched.saved().sequence, answered.sequence);
    assert!(watched.pool.take_errors().is_empty());
}

/// docs/adr/0243, D1: a session whose call runs is not idle, so the pool keeps
/// it past `idle_ms` and names no moment to let it go, and once the answer was
/// taken in it is let go as any idle session is. Red if the pool lets the
/// session go while its call runs (`Pool::is_quiet` not reading
/// `runs_seam_calls`): the answer then finds no engine, and the call is made
/// again by the restore that follows, and let go again. Red if `Pool::next_wake_ms` names
/// the idle moment of a session `evict_idle` keeps, for a host that sleeps by it
/// is woken without end.
#[test]
fn a_session_stays_in_memory_while_its_call_runs() {
    let watched = watched();
    let call = watched.ask(1);
    watched.clock.advance(2 * IDLE_MS);
    assert!(watched.pool.evict_idle().is_empty(), "its call runs");
    assert!(watched.pool.is_live(KEY));
    let next = watched.pool.next_wake_ms().expect("a lease to renew");
    assert!(
        next > watched.clock.at(),
        "nothing is to be done now: woken at {next}, and it is {}",
        watched.clock.at()
    );

    assert!(
        call.run(),
        "the inbox of the session it kept takes the answer"
    );
    watched.pool.run(KEY);
    assert_eq!(watched.saved().state.current, "idle");
    assert_eq!(watched.entries(), 1);
    watched.clock.advance(IDLE_MS);
    assert_eq!(watched.pool.evict_idle(), [KEY.to_string()], "idle now");
    assert!(watched.pool.take_errors().is_empty());
}

/// docs/adr/0243, D1: a session whose process ended while its call ran is
/// loaded by the next process at its first look at what is due, though nobody
/// asks anything of the session and the call's deadline is ahead, and its
/// restore makes the call again under the identity it had: after a stop, and
/// after a kill once the lease of the process that is gone ran out. Red if the
/// checkpoint that holds a running call is due at the call's deadline
/// (`Checkpoint::earliest_due` not reading `SavedState::runs_seam_calls`): the
/// one session of a machine that pulls a source then stands still until then.
#[test]
fn a_call_its_process_left_running_is_made_again_by_the_next_process() {
    for stopped in [true, false] {
        let first = watched();
        let left = first.ask(1);
        if stopped {
            let within = Instant::now() + Duration::from_secs(60);
            let report = first.pool.stop(within);
            assert_eq!(report.saved, [KEY.to_string()], "saved with its call");
        } else {
            first.clock.advance(LEASE_TTL_MS);
        }
        let Watched {
            pool, store, clock, ..
        } = first;
        drop(pool);

        let second = watched_over("p2", store, clock);
        assert_eq!(second.pool.next_due_ms(), Some(checkpoint::DUE_AT_ONCE));
        assert_eq!(second.pool.due(), [KEY.to_string()], "stopped: {stopped}");
        second.pool.run(KEY);
        let again = second.runner.take_one();
        assert!(again.restarted(), "a restore's start");
        assert_eq!(again.identity(), left.identity(), "the same call");
        assert!(again.run(), "the inbox takes the answer");
        second.pool.run(KEY);
        assert_eq!(second.saved().state.current, "idle");
        assert_eq!(second.entries(), 1, "the page's one change");
        assert!(second.pool.take_errors().is_empty());
    }
}
