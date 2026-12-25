// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A run whose save failed ends there, and the host's next tick, or the pool's stop, saves what it
//! left (docs/adr/0248, D2). What a save the store failed holds may be in the store all the same.

use super::*;

/// A pool of the rooms over `store`, in a process that starts under the name every other of these
/// tests' has.
fn pool_on(store: &Arc<Flaky>, clock: &Clock) -> (Pool<Rooms, Wire, Clock>, Wire) {
    let shared: Arc<dyn SessionStore> = Arc::clone(store) as Arc<dyn SessionStore>;
    pool_over("p1", shared, clock, &Arc::new(Probe::default()))
}

/// The room `r1`, saved once with one member, whose answer left.
fn one_member() -> (Arc<Flaky>, Clock, Pool<Rooms, Wire, Clock>, Wire) {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let (pool, wire) = pool_on(&store, &clock);
    deliver(&pool, join("r1", 1));
    assert_eq!(stored_members(&store.inner, "r1"), 1);
    assert_eq!(wire.take().len(), 1);
    (store, clock, pool, wire)
}

/// [`one_member`], over a store that then fails each save it is asked for: two more joins wait in
/// the room's inbox.
fn two_joins_and_a_store_that_fails() -> (Arc<Flaky>, Pool<Rooms, Wire, Clock>, Wire) {
    let (store, _, pool, wire) = one_member();
    store.failing.store(true, Ordering::SeqCst);
    for n in [2, 3] {
        assert_eq!(
            pool.receive("client", join("r1", n)),
            Some("r1".to_string())
        );
    }
    (store, pool, wire)
}

/// How many inputs wait in the inbox of `r1`.
fn waiting(pool: &Pool<Rooms, Wire, Clock>) -> usize {
    let slot = hold(&pool.table).get("r1").cloned().expect("r1's slot");
    let inbox = hold(&slot.inbox);
    inbox.queue.len()
}

/// How many writes of `r1` the pool told its host the store failed, since this was last asked.
fn failed_writes(pool: &Pool<Rooms, Wire, Clock>) -> usize {
    pool.take_errors()
        .iter()
        .filter(|error| matches!(error, PoolError::Store { key: Some(key), .. } if key == "r1"))
        .count()
}

/// What `answered` tells the client of its request `n`, each copy of the answer.
fn told(answered: &[Sent], n: u32) -> Vec<&str> {
    answered
        .iter()
        .filter(|reply| reply.wire_id == Some(id(0x22, n)))
        .map(|reply| reply.data.as_str())
        .collect()
}

/// Both joins are held by the store, and each was answered once.
fn assert_both_joined(store: &Flaky, wire: &Wire) {
    assert_eq!(stored_members(&store.inner, "r1"), 3);
    let answered: Vec<_> = wire.take().iter().map(|reply| reply.wire_id).collect();
    assert_eq!(answered, [Some(id(0x22, 2)), Some(id(0x22, 3))]);
}

/// A run asks a store that fails for one write and no second: what the first input did stays in
/// memory, the second stays in the inbox, and the run the next tick brings saves both. Red while a
/// run goes on past a save that failed: it asks for three, one after each input and one as it ends,
/// and each may wait as long as the store does.
#[test]
fn a_run_ends_at_its_first_save_that_failed() {
    let (store, pool, wire) = two_joins_and_a_store_that_fails();
    pool.run("r1");
    assert_eq!(
        (failed_writes(&pool), waiting(&pool)),
        (1, 1),
        "the writes a run asked a failing store for, and the inputs it left"
    );
    assert!(pool.is_live("r1"), "an unsaved session stays in memory");
    assert!(wire.take().is_empty(), "nothing leaves unsaved");

    store.failing.store(false, Ordering::SeqCst);
    for key in pool.tick() {
        pool.run(&key);
    }
    assert_eq!(waiting(&pool), 0);
    assert_both_joined(&store, &wire);
}

/// However many ticks come before a run takes one, one waits: a run that ends at a save that failed
/// takes one input, and no bound counts a tick, so a store that stays locked would fill the inbox
/// with them. Red while each tick is an input of its own.
#[test]
fn ticks_that_no_run_took_are_one() {
    let (_store, pool, _wire) = two_joins_and_a_store_that_fails();
    for _ in 0..3 {
        assert_eq!(pool.tick(), ["r1".to_string()]);
    }
    assert_eq!(waiting(&pool), 3, "two joins and one tick");
}

/// A stop saves what a save that failed left, with no tick between, which a stopping pool is given
/// none of. Red if the stop leaves such a session to a tick.
#[test]
fn a_stop_saves_what_a_failed_save_left() {
    let (store, pool, wire) = two_joins_and_a_store_that_fails();
    pool.run("r1");
    assert_eq!(stored_members(&store.inner, "r1"), 1, "nothing was saved");

    store.failing.store(false, Ordering::SeqCst);
    let report = pool.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(report.saved, ["r1".to_string()]);
    assert!(report.not_saved.is_empty(), "{:?}", report.not_saved);
    assert_both_joined(&store, &wire);
}

/// A session whose machine finished is over once its removal was asked for: a store that fails the
/// removal is asked for nothing more by the run, which leaves the input behind the end for the next,
/// and what ended the session is lost to its sender, who sends it again. Red if the run goes on to
/// give up the lease, or to load a session for what waits, each another wait for the store.
#[test]
fn a_run_ends_at_a_removal_that_failed() {
    let (store, clock, pool, wire) = one_member();
    store.failing_removals.store(true, Ordering::SeqCst);
    let (_, ended) =
        pool.receive_with_receipt("client", from_client("close", r#"{"room":"r1"}"#, 2, false));
    assert_eq!(
        pool.receive("client", join("r1", 3)),
        Some("r1".to_string())
    );
    pool.run("r1");
    assert_eq!((failed_writes(&pool), waiting(&pool)), (1, 1));
    assert!(!pool.is_live("r1"), "its machine finished");
    assert_eq!(ended.fate(), Fate::Lost);
    assert!(
        matches!(
            store.inner.acquire("r1", "another", 1, clock.at()),
            Err(AcquireError::Held(_))
        ),
        "the store was asked to take the lease back"
    );

    store.failing_removals.store(false, Ordering::SeqCst);
    for key in pool.tick() {
        pool.run(&key);
    }
    assert_eq!(waiting(&pool), 0);
    assert_eq!(
        stored_members(&store.inner, "r1"),
        2,
        "from the last save, whose room had one member"
    );
    let answered = wire.take();
    assert_eq!(told(&answered, 3).len(), 1, "answered once: {answered:?}");
}

/// A save that failed may be in the store all the same, its answer lost, so a state the pool saved
/// before that one is not known to be what the store holds. The room has one member, saved; a
/// second joins, and the store keeps that and does not say so; it leaves again, and the room is as
/// it was last known saved, while the store holds two members. The pool answers neither request: it
/// asks for the save, which is refused as made over a version that is gone, and lets the session go.
/// The process that serves the room next goes on from the two members, and answers what the client
/// sends again as the store has it.
///
/// Red if a run answers without a save a state equal to the last one it knows saved while a later
/// save failed (docs/adr/0238, item 18): the client is then told of one member by a pool whose
/// restart has two.
#[test]
fn a_state_saved_before_a_save_that_failed_is_not_taken_for_the_one_stored() {
    let (store, clock, pool, wire) = one_member();
    store.failing.store(true, Ordering::SeqCst);
    store.unanswered.store(true, Ordering::SeqCst);
    let (_, joined) = pool.receive_with_receipt("client", join("r1", 2));
    pool.run("r1");
    assert_eq!(
        stored_members(&store.inner, "r1"),
        2,
        "kept, and not said so"
    );
    assert_eq!(joined.fate(), Fate::Pending);

    store.failing.store(false, Ordering::SeqCst);
    let leave = || from_client("service.request.leave", r#"{"room":"r1"}"#, 3, true);
    let (_, left) = pool.receive_with_receipt("client", leave());
    pool.run("r1");
    let answered = wire.take();
    assert!(
        answered.is_empty(),
        "an answer left that no save the pool knows of holds: {answered:?}"
    );
    assert_eq!((joined.fate(), left.fate()), (Fate::Lost, Fate::Lost));
    assert!(!pool.is_live("r1"));

    let (next, wire) = pool_on(&store, &clock);
    deliver(&next, join("r1", 2));
    deliver(&next, leave());
    let answered = wire.take();
    for (n, members) in [(2, r#""members":2"#), (3, r#""members":1"#)] {
        let told = told(&answered, n);
        assert!(
            !told.is_empty() && told.iter().all(|data| data.contains(members)),
            "the request {n} was answered {told:?}"
        );
    }
    assert_eq!(stored_members(&store.inner, "r1"), 1);
}
