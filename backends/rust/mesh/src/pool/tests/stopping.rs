// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A pool that stops saves its sessions many in one transaction, gives their leases back in the
//! next, and asks for neither once its deadline passed (docs/adr/0248, D6).

use core::cell::{Cell, RefCell};

use super::*;
use sce_rust_session_store::{Batched, Decided};

/// More sessions than two transactions save.
const SESSIONS: usize = 2 * SAVED_TOGETHER + 50;

/// A transaction a store was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// One that saves this many sessions.
    Saves(usize),
    /// One that gives back this many leases.
    Releases(usize),
}

/// A store in memory that notes the transactions it is asked for.
#[derive(Default)]
struct Noted {
    inner: MemoryStore,
    asked: Mutex<Vec<Asked>>,
}

impl Noted {
    /// What it was asked for since this was last taken, in order.
    fn asked(&self) -> Vec<Asked> {
        core::mem::take(&mut *lock(&self.asked))
    }

    /// Whether it was asked to save a session since [`Self::asked`] was last taken.
    fn saves(&self) -> bool {
        lock(&self.asked)
            .iter()
            .any(|asked| matches!(asked, Asked::Saves(_)))
    }

    /// Whether the key `room` is another process's to take now.
    fn is_free(&self, room: &str, clock: &Clock) -> bool {
        self.inner
            .acquire(room, "p2", LEASE_TTL_MS, clock.at())
            .is_ok()
    }
}

impl SessionStore for Noted {
    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        SessionStore::get(&self.inner, key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        lock(&self.asked).push(Asked::Saves(1));
        self.inner.write(key, write)
    }

    fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        lock(&self.asked).push(Asked::Saves(batch.len()));
        self.inner.write_many(batch)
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
        lock(&self.asked).push(Asked::Releases(1));
        self.inner.release(key, fence)
    }

    fn release_many(&self, held: &[HeldLease<'_>]) -> Result<Vec<Result<(), LeaseError>>, Failure> {
        lock(&self.asked).push(Asked::Releases(held.len()));
        self.inner.release_many(held)
    }
}

/// A pool that holds `rooms` in memory, saved, over a [`Noted`] store that was asked for nothing
/// since.
fn holding(rooms: &[String]) -> (Arc<Noted>, Clock, Pool<Rooms, Wire, Clock>, Wire) {
    let (store, clock) = (Arc::new(Noted::default()), Clock::new());
    let (pool, wire) = pool_over(
        "p1",
        Arc::clone(&store) as Arc<dyn SessionStore>,
        &clock,
        &Arc::new(Probe::default()),
    );
    for (n, room) in (1..).zip(rooms) {
        deliver(&pool, join(room, n));
    }
    wire.take();
    store.asked();
    (store, clock, pool, wire)
}

/// `count` rooms, in the order of their names.
fn rooms(count: usize) -> Vec<String> {
    (0..count).map(|n| alloc::format!("r{n:03}")).collect()
}

/// The rooms `report` says were not saved, and the reasons it gives, each once.
fn unsaved(report: &StopReport) -> (Vec<String>, BTreeSet<&str>) {
    (
        report
            .not_saved
            .iter()
            .map(|(key, _)| key.clone())
            .collect(),
        report
            .not_saved
            .iter()
            .map(|(_, reason)| reason.as_str())
            .collect(),
    )
}

/// Every session is saved, [`SAVED_TOGETHER`] at most in one transaction, and the leases of those a
/// transaction saved are given back in the next one: another process may take each key at once. Red
/// while a session is saved, or a lease given back, in a transaction of its own.
#[test]
fn a_stop_saves_its_sessions_together_and_gives_their_leases_back_together() {
    let rooms = rooms(SESSIONS);
    let (store, clock, pool, _wire) = holding(&rooms);
    let report = pool.stop(Instant::now() + Duration::from_secs(30));
    assert_eq!(report.saved, rooms, "{:?}", report.not_saved);
    assert!(report.not_saved.is_empty(), "{:?}", report.not_saved);
    assert_eq!(
        store.asked(),
        [
            Asked::Saves(SAVED_TOGETHER),
            Asked::Releases(SAVED_TOGETHER),
            Asked::Saves(SAVED_TOGETHER),
            Asked::Releases(SAVED_TOGETHER),
            Asked::Saves(50),
            Asked::Releases(50),
        ]
    );
    assert!(pool.slots().is_empty(), "a session was left in memory");
    assert!(rooms.iter().all(|room| store.is_free(room, &clock)));
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
}

/// A stop whose deadline passes between two transactions gives back the leases of what it saved and
/// saves no more: the rest are named, each for the one reason, and their keys wait for their leases
/// to run out. Red while the deadline is read only while the inboxes are run: every session is
/// saved, however long after it.
#[test]
fn a_stop_saves_nothing_after_its_deadline() {
    let rooms = rooms(SESSIONS);
    let (store, clock, pool, _wire) = holding(&rooms);
    // The deadline passes while the first transaction is made.
    let report = pool.stop_while(&|| !store.saves());
    let (saved, left) = rooms.split_at(SAVED_TOGETHER);
    assert_eq!(report.saved, saved);
    let (not_saved, reasons) = unsaved(&report);
    assert_eq!(not_saved, left);
    assert_eq!(
        reasons,
        BTreeSet::from(["the deadline of the stop passed"]),
        "a host that counts them by reason says one line"
    );
    assert_eq!(
        store.asked(),
        [
            Asked::Saves(SAVED_TOGETHER),
            Asked::Releases(SAVED_TOGETHER)
        ]
    );
    assert!(pool.slots().is_empty(), "a session was left in memory");
    assert!(saved.iter().all(|room| store.is_free(room, &clock)));
    assert!(!left.iter().any(|room| store.is_free(room, &clock)));
}

/// A stop reads its deadline before each run of what the inboxes hold, and one that passed before
/// the stop leaves it nothing to ask the store for. What was not run is lost to its sender, who
/// carries it again, and what a run saved is settled. Red while a stop runs every inbox once it has
/// begun, or saves what it did not run for.
#[test]
fn a_stop_runs_nothing_after_its_deadline() {
    for (runs, members, fates) in [
        (0, [1, 1], [Fate::Lost, Fate::Lost]),
        (1, [2, 1], [Fate::Settled, Fate::Lost]),
    ] {
        let rooms = rooms(2);
        let (store, _clock, pool, _wire) = holding(&rooms);
        let receipts: Vec<Receipt> = (11..)
            .zip(&rooms)
            .map(|(n, room)| pool.receive_with_receipt("client", join(room, n)).1)
            .collect();
        let report = if runs == 0 {
            pool.stop(Instant::now())
        } else {
            let asked = Cell::new(0);
            pool.stop_while(&|| asked.replace(asked.get() + 1) < runs)
        };
        assert!(report.saved.is_empty(), "{:?}", report.saved);
        assert_eq!(unsaved(&report).0, rooms);
        assert_eq!(store.asked(), vec![Asked::Saves(1); runs]);
        let stored = [0, 1].map(|n| stored_members(&store.inner, &rooms[n]));
        assert_eq!(stored, members);
        let told: Vec<Fate> = receipts.iter().map(Receipt::fate).collect();
        assert_eq!(told, fates);
    }
}

/// A session another thread runs holds up the save of no other, and is saved once its run ended.
/// Red if the stop waits for it before it saves the ones after it: the deadline then passes, and it
/// saved none.
#[test]
fn a_stop_saves_the_others_while_a_session_runs() {
    let rooms = rooms(3);
    let (store, _clock, pool, _wire) = holding(&rooms);
    let slot = hold(&pool.table).get(&rooms[0]).cloned().expect("a slot");
    let running = RefCell::new(Some(hold(&slot.live)));
    // How often the stop reads its deadline, which passes should it wait for the run for ever.
    let reads = Cell::new(0);
    let report = pool.stop_while(&|| {
        if store.saves() {
            running.borrow_mut().take();
        }
        reads.replace(reads.get() + 1) < 2_000
    });
    let order = [1, 2, 0].map(|n| rooms[n].clone());
    assert_eq!(report.saved, order, "{:?}", report.not_saved);
}

/// A run that waited for a session while the stop saved it finds it gone, and does not load it
/// again: its lease was given back, and its key is another process's to take. Red if the stop lets
/// go of the session before it closed its inbox.
#[test]
fn a_run_that_waited_for_a_stop_loads_nothing() {
    let rooms = rooms(1);
    let (store, clock, pool, _wire) = holding(&rooms);
    let slot = hold(&pool.table).get(&rooms[0]).cloned().expect("a slot");
    let report = pool.stop(Instant::now() + Duration::from_secs(30));
    assert_eq!(report.saved, rooms, "{:?}", report.not_saved);
    // The run took the slot from the table before the stop, and has its lock only now.
    let ran = pool.run_held(&slot, &mut hold(&slot.live), &no_deadline);
    assert_eq!(ran, Ran::Done);
    assert!(hold(&slot.live).is_none(), "the session was loaded again");
    assert!(store.is_free(&rooms[0], &clock));
}
