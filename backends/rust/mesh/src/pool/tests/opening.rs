// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one session of a machine that keeps one starts with its process (docs/adr/0114, D4): at
//! the pool's first look at what is due, where nobody started it before, and not at its first
//! input.

use super::*;

/// A pool of the one room as the process `owner` serves it over `store`, and what its rooms
/// report.
fn one_room(
    owner: &str,
    store: &MemoryStore,
    clock: &Clock,
) -> (Pool<Rooms, Wire, Clock>, Arc<Probe>) {
    let probe = Arc::new(Probe::default());
    let (pool, _) = pool_of(ONE_ROOM, owner, Arc::new(store.clone()), clock, &probe);
    (pool, probe)
}

/// Run what `pool` says is due, and answer the keys.
fn run_due(pool: &Pool<Rooms, Wire, Clock>) -> Vec<String> {
    let due = pool.due();
    for key in &due {
        pool.run(key);
    }
    due
}

/// The first look names the one session, though it was sent nothing, and its run starts and saves
/// it. From then on it comes due as any other does: let go as idle, it is not brought back, and
/// the next process, which finds it in the store, does not load it for nothing. Red if the pool
/// waits for an input: a machine that pulls an outside source, or sends after a delay, never
/// begins. Red if a pool names it after it was started, or while the store holds it.
#[test]
fn the_one_session_of_a_machine_starts_with_its_process() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (first, probe) = one_room("p1", &store, &clock);
    assert_eq!(first.next_due_ms(), Some(checkpoint::DUE_AT_ONCE));
    assert_eq!(first.due(), [String::new()]);
    assert_eq!(first.next_due_ms(), None, "its run is to come");
    assert!(first.due().is_empty(), "named once");
    first.run("");
    assert!(first.is_live(""));
    assert_eq!(probe.started.load(Ordering::SeqCst), 1);
    assert!(
        store.get("").expect("read").is_some(),
        "what its start made is saved"
    );

    clock.advance(1_000);
    assert_eq!(first.evict_idle(), [String::new()]);
    assert!(first.due().is_empty(), "it waits for nothing");
    assert_eq!(first.next_due_ms(), None);

    let (second, probe) = one_room("p2", &store, &clock);
    assert!(second.due().is_empty(), "the store holds it");
    assert_eq!(second.next_due_ms(), None);
    assert_eq!(probe.restored.load(Ordering::SeqCst), 0);
    assert!(second.take_errors().is_empty());
}

/// A session an input started before the first look is not started again, and one that ended is not
/// either: it starts again at its next input, or with the next process. Red if the pool names the
/// one session whenever the store holds none: a machine that ends at once would be started again
/// without end.
#[test]
fn the_one_session_that_ended_starts_again_with_the_next_process() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (first, probe) = one_room("p1", &store, &clock);
    deliver(&first, join("any", 1));
    assert!(first.due().is_empty(), "its input started it");
    deliver(&first, from_client("close", "{}", 2, false));
    assert!(store.get("").expect("read").is_none(), "it ended");
    assert!(first.due().is_empty());
    assert_eq!(first.next_due_ms(), None);
    assert_eq!(probe.started.load(Ordering::SeqCst), 1);

    let (second, probe) = one_room("p2", &store, &clock);
    assert_eq!(run_due(&second), [String::new()]);
    assert_eq!(probe.started.load(Ordering::SeqCst), 1);
}

/// A process that was killed after it took the lease of the one session and before it saved it
/// leaves it to the next, which starts it once the lease ran out. Red if a start the lease refused
/// is not tried again, or is tried at every look until then.
#[test]
fn the_one_session_starts_once_the_lease_of_a_process_that_is_gone_ran_out() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    store
        .acquire("", "gone", LEASE_TTL_MS, clock.at())
        .expect("a lease");
    let (pool, probe) = one_room("p1", &store, &clock);
    assert_eq!(run_due(&pool), [String::new()]);
    assert!(matches!(
        pool.take_errors().as_slice(),
        [PoolError::LeaseHeld { key, held }] if key.is_empty() && held.owner == "gone"
    ));
    assert!(pool.due().is_empty(), "leased until its end");
    assert_eq!(pool.next_due_ms(), Some(T0 + LEASE_TTL_MS));
    assert_eq!(probe.started.load(Ordering::SeqCst), 0);

    clock.advance(LEASE_TTL_MS);
    assert_eq!(run_due(&pool), [String::new()]);
    assert!(pool.is_live(""));
    assert_eq!(probe.started.load(Ordering::SeqCst), 1);
}

/// A machine that cannot be built is told to the host once, and its session is tried again by an
/// input and by no look. Red if a refusal that does not pass leaves the session to be started: the
/// host is then told of it at every pass of its clock.
#[test]
fn the_one_session_that_cannot_be_built_is_tried_once() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (pool, probe) = one_room("p1", &store, &clock);
    probe.refuses_start.store(true, Ordering::SeqCst);
    assert_eq!(run_due(&pool), [String::new()]);
    assert!(matches!(
        pool.take_errors().as_slice(),
        [PoolError::NotBuilt { key, .. }] if key.is_empty()
    ));
    assert!(pool.due().is_empty());
    assert_eq!(pool.next_due_ms(), None);
    assert_eq!(probe.started.load(Ordering::SeqCst), 1);
}
