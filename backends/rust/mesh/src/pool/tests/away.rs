// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What asks the store for one session or one client after another ends at a store that is away,
//! after one wait, and goes on after it the next time; and it goes on at once past what the store
//! refuses (docs/adr/0248, D4).

use super::*;
use sce_rust_session_store::{
    Appended, AsOf, AsOfCursor, AsOfError, Expiry, JournalPage, Observation, Stream,
};

/// How long a call waits for a store that is away, on the pool's clock. No store's number: it tells
/// one wait from two.
pub(super) const BOUND_MS: u64 = 100;

/// What a store that is away says.
const AWAY: &str = "it did not answer within its bound";

/// How long a stop is given that is to end by itself.
const PATIENCE: Duration = Duration::from_secs(30);

/// A store that can be away, or refuse chosen sessions. It is a store in memory otherwise.
pub(super) struct Fickle {
    inner: MemoryStore,
    clock: Clock,
    /// Whether it is away. Each call that writes, and the reading of a key, then takes
    /// [`BOUND_MS`] of the clock and fails.
    away: AtomicBool,
    /// Whether it is away when a lease is given back, and at no other call.
    away_at_release: AtomicBool,
    /// Whether it goes away as the next session is read.
    leaves_at_read: AtomicBool,
    /// The sessions it does not save and the clients whose outboxes it does not expire.
    refused: Mutex<BTreeSet<String>>,
    /// What it was asked for since this was last taken, in order: each session to save or to name,
    /// and each client whose outbox is to expire.
    asked: Mutex<Vec<String>>,
}

impl Fickle {
    /// A store over `inner` that answers, until it is told otherwise.
    pub(super) fn over(inner: MemoryStore, clock: &Clock) -> Arc<Self> {
        Arc::new(Self {
            inner,
            clock: clock.clone(),
            away: AtomicBool::new(false),
            away_at_release: AtomicBool::new(false),
            leaves_at_read: AtomicBool::new(false),
            refused: Mutex::new(BTreeSet::new()),
            asked: Mutex::new(Vec::new()),
        })
    }

    /// Go away, or come back.
    pub(super) fn go(&self, away: bool) {
        self.away.store(away, Ordering::SeqCst);
    }

    /// Refuse `refused`, and nothing else, from here on.
    fn refuse(&self, refused: &[&str]) {
        *lock(&self.refused) = refused.iter().map(ToString::to_string).collect();
    }

    /// What it was asked for since this was last taken.
    pub(super) fn asked(&self) -> Vec<String> {
        core::mem::take(&mut *lock(&self.asked))
    }

    /// Wait as long as a call does, and fail, when the store is away.
    fn answers(&self) -> Result<(), Failure> {
        if !self.away.load(Ordering::SeqCst) {
            return Ok(());
        }
        self.clock.advance(BOUND_MS);
        Err(Failure::new(AWAY))
    }

    /// [`Self::answers`] of a call for `name`, which it notes, and refuses when it is one it does.
    fn answers_for(&self, name: &str) -> Result<(), Failure> {
        lock(&self.asked).push(name.to_string());
        self.answers()?;
        if lock(&self.refused).contains(name) {
            return Err(Failure::refused("it cannot hold this one"));
        }
        Ok(())
    }
}

impl SessionStore for Fickle {
    fn machine(&self) -> &str {
        self.inner.machine()
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        if self.leaves_at_read.swap(false, Ordering::SeqCst) {
            self.go(true);
            self.answers()?;
        }
        SessionStore::get(&self.inner, key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.answers_for(key)?;
        self.inner.write(key, write)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.inner.due_before(ms, limit)
    }

    fn indexed(&self, key: &str) -> String {
        self.inner.indexed(key)
    }

    fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
        self.answers_for(indexed)?;
        self.inner.key_of(indexed)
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
        self.answers()?;
        self.inner.acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.answers()?;
        self.inner.renew(key, fence, ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.answers()?;
        if self.away_at_release.load(Ordering::SeqCst) {
            self.clock.advance(BOUND_MS);
            return Err(LeaseError::Failed(Failure::new(AWAY)));
        }
        self.inner.release(key, fence)
    }

    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        self.answers_for(client)?;
        self.inner.expire(client, before_ms, limit)
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        self.answers()?;
        self.inner.append(appends, now_ms)
    }
}

/// The journal of it, which answers while it is away: what waits for it is counted by the calls
/// that write.
impl JournalStore for Fickle {
    fn store_identity(&self) -> Result<String, Failure> {
        self.inner.store_identity()
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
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
        self.answers()?;
        self.inner.keep_read(reader, position)
    }
}

/// A pool of `machine` over a [`Fickle`] store that holds each of `rooms` in memory, saved, each a
/// millisecond more idle than the next; what it reports, and the clock.
struct Held {
    store: Arc<Fickle>,
    clock: Clock,
    pool: Pool<Rooms, Wire, Clock>,
    wire: Wire,
    recording: Arc<Recording>,
}

impl Held {
    fn new(machine: Machine, rooms: &[&str]) -> Self {
        let clock = Clock::new();
        let store = Fickle::over(MemoryStore::new(), &clock);
        let (pool, wire, recording) = pool_recorded(
            machine,
            "p1",
            Arc::clone(&store),
            &clock,
            &Arc::new(Probe::default()),
        );
        for (n, room) in (1..).zip(rooms) {
            deliver(&pool, join(room, n));
            clock.advance(1);
        }
        wire.take();
        store.asked();
        assert!(pool.take_errors().is_empty());
        Self {
            store,
            clock,
            pool,
            wire,
            recording,
        }
    }

    /// How many times `call` waited for the store, and what it answered.
    fn waits<R>(&self, call: impl FnOnce() -> R) -> (u64, R) {
        let began = self.clock.at();
        let answered = call();
        let waited = self.clock.at() - began;
        assert_eq!(waited % BOUND_MS, 0, "the clock moved by {waited} ms");
        (waited / BOUND_MS, answered)
    }

    /// Whether the pool holds each of `rooms` in memory.
    fn live(&self, rooms: &[&str]) -> Vec<bool> {
        rooms.iter().map(|room| self.pool.is_live(room)).collect()
    }
}

/// A run says whether the store was away for it, which a host that runs several sessions for one
/// client ends by, and has waited for it once: whether the session could not be saved, its lease
/// taken or its checkpoint read. A store that refuses the session was not away, and the next one is
/// run. Red if a run says one for the other, and red if one whose session could not be read asks the
/// store to take the lease back, a second wait.
#[test]
fn a_run_says_whether_the_store_was_away_and_waited_for_it_once() {
    let held = Held::new(ROOMS, &["r1"]);
    let run = |room: &str, n: u32| {
        let posted = held.pool.receive("client", join(room, n));
        assert_eq!(posted.as_deref(), Some(room));
        held.waits(|| held.pool.run(room))
    };
    assert_eq!(run("r1", 2), (0, Ran::Done));
    held.store.refuse(&["r1"]);
    assert_eq!(run("r1", 3), (0, Ran::Done), "refused");

    held.store.refuse(&[]);
    held.store.go(true);
    assert_eq!(run("r1", 4), (1, Ran::StoreAway), "not saved");
    assert_eq!(run("r2", 5), (1, Ran::StoreAway), "no lease");

    held.store.go(false);
    held.store.leaves_at_read.store(true, Ordering::SeqCst);
    assert_eq!(run("r3", 6), (1, Ran::StoreAway), "not read");
    held.store.go(false);
    for (room, n) in [("r1", 7), ("r2", 8), ("r3", 9)] {
        assert_eq!(run(room, n), (0, Ran::Done), "{room}");
    }
}

/// A request whose session cannot be loaded from a store that is away is answered by nothing for a
/// host that reads its receipt: the exchange that carried it is refused, and it comes again and is
/// served. On a binding that acknowledges nothing it is answered with what the store said. Red if the
/// first is answered as well: its client is told that a request failed which the pool then serves.
#[test]
fn a_request_the_store_was_away_for_is_answered_only_where_it_does_not_come_again() {
    let held = Held::new(ROOMS, &[]);
    held.store.go(true);
    let (_, carried) = held.pool.receive_with_receipt("client", join("r1", 1));
    assert_eq!(held.pool.run("r1"), Ran::StoreAway);
    assert_eq!(carried.fate(), Fate::Lost);
    assert!(held.wire.take().is_empty(), "nothing tells its client");

    deliver(&held.pool, join("r1", 2));
    let replies = held.wire.take();
    let [reply] = replies.as_slice() else {
        panic!("one reply, got {replies:?}");
    };
    assert_eq!(
        (reply.status, reply.wire_id),
        (Some(RpcStatus::Unavailable), Some(id(0x22, 2)))
    );
    let reason = reply.reason.as_deref().unwrap_or_default();
    assert!(reason.contains(AWAY), "{reason:?}");

    held.store.go(false);
    let (_, again) = held.pool.receive_with_receipt("client", join("r1", 1));
    assert_eq!(held.pool.run("r1"), Ran::Done);
    assert_eq!(again.fate(), Fate::Settled);
    assert_eq!(held.wire.take().len(), 1, "answered once");
}

/// A session that ended, its removal kept, gives its lease up, and a store that is away then ends the
/// run: what waits for the key's next session is left to the next run, which waits for nothing. Red
/// if the run goes on to load that session, for which a store that is away takes a second wait.
#[test]
fn a_run_ends_at_a_lease_the_store_did_not_take_back() {
    let held = Held::new(ROOMS, &["r1"]);
    held.store.away_at_release.store(true, Ordering::SeqCst);
    let close = from_client("close", r#"{"room":"r1"}"#, 2, false);
    for input in [close, join("r1", 3)] {
        assert_eq!(held.pool.receive("client", input).as_deref(), Some("r1"));
    }
    assert_eq!(held.waits(|| held.pool.run("r1")), (1, Ran::StoreAway));
    assert_eq!(held.live(&["r1"]), [false]);
    assert_eq!(held.waits(|| held.pool.run("r1")), (0, Ran::Done));
    assert_eq!(held.live(&["r1"]), [true]);
}

/// A pass over idle sessions waits once for a store that is away, however many it would save, and is
/// told so once. The next one goes on after the session it tried, and the one the store is back for
/// lets every session go, the ones that were tried last. Red while a pass goes on past a store that
/// is away, which waits four times, and red if each pass begins at the first session, which asks for
/// `r1` twice and lets `r1` go first.
#[test]
fn a_pass_over_idle_sessions_waits_once_and_the_next_goes_on_after_it() {
    let held = Held::new(ROOMS, &["r1", "r2", "r3", "r4"]);
    held.clock.advance(ROOMS_SESSIONS.idle_ms);
    held.store.go(true);
    for tried in ["r1", "r2"] {
        assert_eq!(held.waits(|| held.pool.evict_idle()), (1, Vec::new()));
        assert_eq!(held.store.asked(), [tried]);
        let errors = held.pool.take_errors();
        assert!(
            matches!(errors.as_slice(), [PoolError::Store { key: Some(key), .. }] if key == tried),
            "told once: {errors:?}"
        );
    }
    assert_eq!(held.live(&["r1", "r2", "r3", "r4"]), [true; 4]);

    held.store.go(false);
    assert_eq!(held.pool.evict_idle(), ["r3", "r4", "r1", "r2"]);
    assert!(held.pool.take_errors().is_empty());
}

/// A session whose own save the store refuses stays in memory and holds up no other: the pass goes
/// on past it, and the next pass, which nothing ended early, tries every session again. Red if a
/// save that was refused ends the pass as a store that is away does.
#[test]
fn a_session_the_store_refuses_holds_up_no_other() {
    let held = Held::new(ROOMS, &["r1", "r2", "r3"]);
    held.clock.advance(ROOMS_SESSIONS.idle_ms);
    held.store.refuse(&["r1", "r2"]);
    assert_eq!(
        held.waits(|| held.pool.evict_idle()),
        (0, vec!["r3".into()])
    );
    assert_eq!(held.store.asked(), ["r1", "r2", "r3"]);
    assert_eq!(held.live(&["r1", "r2", "r3"]), [true, true, false]);
    held.pool.evict_idle();
    assert_eq!(held.store.asked(), ["r1", "r2"]);
}

/// A client whose envelope needs room waits for a store that is away once, whatever the number of
/// sessions that could be saved to make it, and is answered with what that store says, and not that
/// the pool is full: nothing is counted as shed. A host that reads the receipt answers its exchange
/// as not kept, so the client sends it again. The next client's session is tried after the one tried
/// before it, and once the store is back the pool makes room, from there on by which session has been
/// idle longest.
///
/// Red while the pool tries every quiet session before it answers, three waits; if each client's
/// envelope asks for the same session; and if the answer says that no session is quiet enough.
#[test]
fn a_client_that_needs_room_waits_for_a_store_once_and_is_told_it_is_away() {
    let held = Held::new(rooms_bounded(3, 64), &["r1", "r2", "r3"]);
    held.store.go(true);

    let (waited, (key, receipt)) =
        held.waits(|| held.pool.receive_with_receipt("client", join("r4", 4)));
    assert_eq!((waited, key, receipt.fate()), (1, None, Fate::Lost));
    assert!(receipt.store_away(), "what its exchange hands on ends here");
    assert!(held.wire.take().is_empty(), "its binding refuses it");
    let errors = held.pool.take_errors();
    assert!(
        matches!(
            errors.as_slice(),
            [
                PoolError::Store { key: Some(saved), .. },
                PoolError::Dropped { key, reason, .. },
            ] if saved == "r1" && key == "r4" && reason.contains(AWAY)
        ),
        "{errors:?}"
    );

    let (waited, key) = held.waits(|| held.pool.receive("client", join("r5", 5)));
    assert_eq!((waited, key), (1, None));
    let replies = held.wire.take();
    let [reply] = replies.as_slice() else {
        panic!("one reply, got {replies:?}");
    };
    assert_eq!(
        (reply.status, reply.wire_id),
        (Some(RpcStatus::Unavailable), Some(id(0x22, 5)))
    );
    let reason = reply.reason.as_deref().unwrap_or_default();
    assert!(reason.contains(AWAY), "{reason:?}");
    assert_eq!(held.store.asked(), ["r1", "r2"]);
    assert_eq!(
        held.recording.counted(Counter::PoolSheds {
            reason: PoolShed::MaxLive
        }),
        0
    );

    held.store.go(false);
    deliver(&held.pool, join("r4", 6));
    assert_eq!(
        held.live(&["r1", "r2", "r3", "r4"]),
        [true, true, false, true]
    );
    deliver(&held.pool, join("r5", 7));
    assert_eq!(
        held.live(&["r1", "r2", "r4", "r5"]),
        [false, true, true, true]
    );
}

/// Room made by a session whose lease the store then does not take back is room, and the envelope it
/// was made for is answered all the same: its session's load would wait for the store a second time.
/// What comes next finds the room, and waits for nothing. Red if the envelope is let in after that
/// first wait.
#[test]
fn a_client_does_not_wait_again_once_the_lease_of_who_made_room_was_waited_for() {
    let held = Held::new(rooms_bounded(1, 64), &["r1"]);
    held.store.away_at_release.store(true, Ordering::SeqCst);
    let (waited, (key, receipt)) =
        held.waits(|| held.pool.receive_with_receipt("client", join("r2", 2)));
    assert_eq!((waited, key, receipt.fate()), (1, None, Fate::Lost));
    assert_eq!(held.live(&["r1", "r2"]), [false, false], "r1 was saved");

    let (waited, key) = held.waits(|| deliver(&held.pool, join("r2", 3)));
    assert_eq!((waited, key.as_str()), (0, "r2"));
    assert_eq!(held.live(&["r1", "r2"]), [false, true]);
}

/// A session the store refuses to save makes no room, and the next that has been idle longest does,
/// without a wait. Red if the refusal ends the search, which sheds an envelope there is room for.
#[test]
fn a_session_the_store_refuses_does_not_keep_another_from_making_room() {
    let held = Held::new(rooms_bounded(2, 64), &["r1", "r2"]);
    held.store.refuse(&["r1"]);
    let (waited, _) = held.waits(|| deliver(&held.pool, join("r3", 3)));
    assert_eq!(waited, 0);
    assert_eq!(held.live(&["r1", "r2", "r3"]), [true, false, true]);
}

/// A stop waits for a store that is away once for its runs and once for its saves, however many
/// sessions the pool holds: each session is then let go of unsaved, all for the one reason, which
/// the host is told once more of the transaction (docs/adr/0248, D6). Red while the stop waits once
/// a session, and if the store is asked again for a write of a batch it was away for.
#[test]
fn a_stop_waits_once_for_its_runs_and_once_for_its_saves() {
    for (posted, waits) in [(&[][..], 1), (&["r1", "r2"][..], 2)] {
        let held = Held::new(ROOMS, &["r1", "r2", "r3"]);
        for (n, room) in (4..).zip(posted) {
            let key = held.pool.receive("client", join(room, n));
            assert_eq!(key.as_deref(), Some(*room));
        }
        held.store.go(true);
        let (waited, report) = held.waits(|| held.pool.stop(Instant::now() + PATIENCE));
        assert_eq!(waited, waits, "with {posted:?} to run");
        assert!(report.saved.is_empty(), "{:?}", report.saved);
        let (rooms, reasons): (Vec<&str>, BTreeSet<&str>) = report
            .not_saved
            .iter()
            .map(|(room, reason)| (room.as_str(), reason.as_str()))
            .unzip();
        assert_eq!(rooms, ["r1", "r2", "r3"]);
        let reasons: Vec<&str> = reasons.into_iter().collect();
        assert!(
            matches!(reasons.as_slice(), [reason] if reason.contains(AWAY)),
            "{reasons:?}"
        );
        let errors = held.pool.take_errors();
        let told = errors
            .iter()
            .filter(|error| matches!(error, PoolError::Store { key: None, .. }))
            .count();
        assert_eq!(told, 1, "told once of the saves: {errors:?}");
        assert_eq!(held.live(&["r1", "r2", "r3"]), [false; 3]);
    }
}

/// Sessions that were saved are, whether or not the store then takes their leases back, which is
/// asked for once: the leases run out by themselves. Red while each lease is waited for.
#[test]
fn the_leases_of_a_stop_are_asked_for_once() {
    let held = Held::new(ROOMS, &["r1", "r2", "r3"]);
    held.store.away_at_release.store(true, Ordering::SeqCst);
    let (waited, report) = held.waits(|| held.pool.stop(Instant::now() + PATIENCE));
    assert_eq!(waited, 1);
    assert_eq!(report.saved, ["r1", "r2", "r3"], "{:?}", report.not_saved);
    let errors = held.pool.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
        "told once: {errors:?}"
    );
}

/// A session the store refuses to save is named with its reason, and the others are saved. Its lease
/// is given back with theirs, since this process serves its key no more: the next restores it at
/// once from its last durable checkpoint. Red if the refusal ends the saves, or if the key waits for
/// the lease to run out.
#[test]
fn a_stop_gives_back_the_lease_of_a_session_the_store_refuses() {
    let held = Held::new(ROOMS, &["r1", "r2", "r3"]);
    held.store.refuse(&["r2"]);
    let (waited, report) = held.waits(|| held.pool.stop(Instant::now() + PATIENCE));
    assert_eq!(waited, 0);
    assert_eq!(report.saved, ["r1", "r3"]);
    assert_eq!(
        report.not_saved,
        [(
            "r2".to_string(),
            "the store refused its checkpoint".to_string()
        )]
    );
    for room in ["r1", "r2", "r3"] {
        let taken = held
            .store
            .inner
            .acquire(room, "p2", LEASE_TTL_MS, held.clock.at());
        assert!(taken.is_ok(), "{room}: {taken:?}");
    }
}

/// The rooms, whose clients `names` are each reached over a binding with an outbox of its own.
fn rooms_with_durable_clients(names: &[&'static str]) -> Machine {
    let client = rooms_durable(8, 1_000).peers[0];
    let peers: Vec<Peer> = names.iter().map(|&name| Peer { name, ..client }).collect();
    Machine {
        peers: Box::leak(peers.into_boxed_slice()),
        ..ROOMS
    }
}

/// The outboxes of a pool's clients expire as its idle sessions are saved: one wait for a store that
/// is away, the next pass after the client it was asked for, and a client whose outbox the store
/// refuses holds up no other. Red while a pass waits once a client, or begins at the first client
/// each time.
#[test]
fn an_expiry_waits_once_and_the_next_goes_on_after_the_client_it_asked_for() {
    let held = Held::new(rooms_with_durable_clients(&["a", "b", "c"]), &[]);
    held.store.go(true);
    for tried in ["a", "b"] {
        assert_eq!(held.waits(|| held.pool.expire()), (1, Vec::new()));
        assert_eq!(held.store.asked(), [tried]);
        let errors = held.pool.take_errors();
        assert!(
            matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
            "told once: {errors:?}"
        );
    }

    held.store.go(false);
    held.pool.expire();
    assert_eq!(held.store.asked(), ["c", "a", "b"]);
    held.store.refuse(&["a"]);
    assert_eq!(held.waits(|| held.pool.expire()), (0, Vec::new()));
    assert_eq!(held.store.asked(), ["a", "b", "c"]);
}

/// The sessions that came due out of memory are named one after another by a store that keeps each
/// key as a digest: one wait when it is away, and each of them is named once it is back. Red while
/// the pool waits once a session.
#[test]
fn the_naming_of_what_came_due_waits_once() {
    let held = Held::new(ROOMS, &[]);
    for (n, room) in (1..).zip(["r1", "r2", "r3"]) {
        let remind = alloc::format!(r#"{{"room":"{room}","after_ms":60000}}"#);
        deliver(&held.pool, from_client("remind", &remind, n, false));
    }
    held.clock.advance(ROOMS_SESSIONS.idle_ms);
    assert_eq!(held.pool.evict_idle(), ["r1", "r2", "r3"]);
    held.clock.advance(60_000);
    held.store.asked();

    held.store.go(true);
    assert_eq!(held.waits(|| held.pool.due()), (1, Vec::new()));
    assert_eq!(held.store.asked().len(), 1);
    held.store.go(false);
    assert_eq!(held.pool.due(), ["r1", "r2", "r3"]);
}

/// docs/adr/0114, D4: the one session of a machine is started at a later look when the store was
/// away at the first, as it was read whether it holds one. Red if a store that did not answer is
/// read as one that holds the session, or as one that holds none.
#[test]
fn the_one_session_is_started_once_the_store_is_back() {
    let clock = Clock::new();
    let store = Fickle::over(MemoryStore::new(), &clock);
    let probe = Arc::new(Probe::default());
    let shared = Arc::clone(&store);
    let (pool, _) = pool_of(ONE_ROOM, "p1", shared, &clock, &probe);
    store.leaves_at_read.store(true, Ordering::SeqCst);
    assert!(pool.due().is_empty(), "the store did not say");
    assert!(matches!(
        pool.take_errors().as_slice(),
        [PoolError::Store { key: Some(key), .. }] if key.is_empty()
    ));
    store.go(false);
    assert_eq!(pool.due(), [String::new()]);
    pool.run("");
    assert!(pool.is_live(""));
}
