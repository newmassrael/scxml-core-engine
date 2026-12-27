// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A session let go before a durable checkpoint held what it took in: the entries of the journals
//! it took in since are handed again, and none behind them reaches the key's next session first.
//! It is the action `Drop` of docs/formal/StoreQueue.tla with its part `InOrder`: a dropped
//! session's key is handed again from the mark. A session keeps one position of each stream it
//! reads, so an entry that overtakes a lost one makes a repeat of it, and it is never taken in.
//! [`every_way_a_session_is_let_go_unsaved_hands_its_entries_again_in_order`] runs each
//! [`LetGo`] there is.

use super::asking::Outage;
use super::following::{follow_all, view_of, views_machine, Viewers, CLOSES};
use super::half_down::{open_pool_over, HalfDown};
use super::reading::say;
use super::*;

/// The views, bound to the instances of [`PHONE`] as well as to the client.
fn open_views() -> Machine {
    Machine {
        open_peers: &[PHONE],
        ..views_machine(64)
    }
}

/// What one test's processes share: the store of every machine, the views' handle on it, which
/// fails what a test has it fail, and the journal the views read.
struct Views {
    store: MemoryStore,
    kept: Arc<HalfDown>,
    journal: Arc<Outage>,
    clock: Clock,
}

impl Views {
    /// The view of r1, which took in and saved the fact `a`, and the pool that serves it.
    fn of_one_fact() -> (Self, Pool<Viewers, Wire, Clock>) {
        let store = MemoryStore::new();
        let views = Self {
            kept: Arc::new(HalfDown {
                inner: store.of_machine("views"),
                ..HalfDown::default()
            }),
            journal: Arc::new(Outage {
                inner: store.clone(),
                ..Outage::default()
            }),
            store,
            clock: Clock::new(),
        };
        let pool = views.pool("p1");
        views.say(1, &["a"]);
        follow_all(&pool);
        assert_eq!(views.taken(), ["a"]);
        (views, pool)
    }

    fn pool(&self, owner: &str) -> Pool<Viewers, Wire, Clock> {
        Pool::with_members(
            open_views(),
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Viewers::default(),
            Arc::clone(&self.kept) as Arc<dyn MembershipStore>,
            Wire::default(),
            self.clock.clone(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"))
        .follow_from(self.journal.clone())
    }

    /// Have the teller of r1 say `facts`, its client's envelopes numbered from `first`.
    fn say(&self, first: u32, facts: &[&str]) {
        let said: Vec<(&str, &str)> = facts.iter().map(|fact| ("r1", *fact)).collect();
        say(&self.store, &self.clock, first, &said);
    }

    /// What the view of r1 took in, as the store keeps it.
    fn taken(&self) -> Vec<String> {
        view_of(&self.store, "r1").0
    }

    fn fails(&self, down: &AtomicBool, fails: bool) {
        down.store(fails, Ordering::SeqCst);
    }
}

/// No row waits in an inbox of `pool`: every one it handed is the reader's to hand again.
fn assert_no_row_waits(pool: &Pool<Viewers, Wire, Clock>) {
    for slot in pool.slots() {
        let inbox = hold(&slot.inbox);
        assert!(
            inbox.queue.iter().all(|input| input.row().is_none()),
            "an entry waits behind one that was lost"
        );
    }
}

/// The action `Drop` with `InOrder` holds of every reason a pool lets a session go unsaved for: the
/// entries handed to it are handed again, the lost one first, and each is taken in once. A reason
/// added to [`LetGo`] is run here, or this does not compile. Red if [`Pool::let_go`] leaves the
/// rows of one in its inbox.
#[test]
fn every_way_a_session_is_let_go_unsaved_hands_its_entries_again_in_order() {
    let mut why = Some(LetGo::Fenced);
    while let Some(way) = why {
        why = match way {
            LetGo::Fenced => {
                fenced();
                Some(LetGo::NotRemoved)
            }
            LetGo::NotRemoved => {
                not_removed();
                Some(LetGo::KeyLost)
            }
            LetGo::KeyLost => {
                key_lost();
                Some(LetGo::Stopped)
            }
            LetGo::Stopped => {
                stopped();
                None
            }
        };
    }
}

/// Another process took the key over while the entries waited: the one taken in is refused, and
/// both are handed again once the key is this process's to serve.
fn key_lost() {
    let (views, pool) = Views::of_one_fact();
    views.say(2, &["b", "c"]);
    assert_eq!(pool.follow(), ["r1"]);
    views.clock.advance(LEASE_TTL_MS + 1);
    let handle = &views.kept.inner;
    let taken_over = handle
        .acquire("r1", "another", 1_000, views.clock.at())
        .expect("a lease that ran out");
    pool.run("r1");
    assert!(!pool.is_live("r1"), "its key is another process's");
    assert_no_row_waits(&pool);

    handle
        .release("r1", taken_over.fence)
        .expect("the other process lets it go");
    views.clock.advance(2_000);
    follow_all(&pool);
    assert_eq!(views.taken(), ["a", "b", "c"]);
}

/// The pool stopped while the store failed its saves: the next process hands both entries.
fn stopped() {
    let (views, pool) = Views::of_one_fact();
    views.say(2, &["b", "c"]);
    assert_eq!(pool.follow(), ["r1"]);
    views.fails(&views.kept.unsaved, true);
    let report = pool.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(report.not_saved.len(), 1, "{:?}", report.not_saved);
    assert_no_row_waits(&pool);

    views.fails(&views.kept.unsaved, false);
    views.clock.advance(LEASE_TTL_MS + 1);
    follow_all(&views.pool("p2"));
    assert_eq!(views.taken(), ["a", "b", "c"]);
}

/// The machine finished at an entry, and the store did not make the removal of its session: the
/// view goes on from the checkpoint before it, is ended by the same entry again, and the one
/// behind it starts the next view. Red if that one is left in the inbox: the restored view takes
/// it in first, and the entry that ends it is dropped as a repeat.
fn not_removed() {
    let (views, pool) = Views::of_one_fact();
    views.say(2, &[CLOSES, "c"]);
    assert_eq!(pool.follow(), ["r1"]);
    views.fails(&views.kept.unremoved, true);
    pool.run("r1");
    assert!(!pool.is_live("r1"), "its machine finished");
    assert_no_row_waits(&pool);

    views.fails(&views.kept.unremoved, false);
    follow_all(&pool);
    assert_eq!(views.taken(), ["c"], "of the view after the one that ended");
}

/// docs/adr/0113, D5: a save that failed left the session with a run made under an incarnation,
/// which ended before the next entry's save: that save is refused, and the session is let go with
/// both runs. Red if the entry behind stays in its inbox: the session restored in the same run
/// takes it in, and the one lost is dropped as a repeat.
fn fenced() {
    let (views, pool) = Views::of_one_fact();
    let first = joined(&views.kept.inner, "phone/a1", "n1", &views.clock);
    pool.peer_ready("phone/a1");
    let standing = Standing {
        incarnation: first,
        mark: 1,
    };
    let note = Envelope {
        id: (&id(0x33, 1)).into(),
        source: within("phone").unwrap(),
        instance: Some(within("a1").unwrap()),
        event_type: within("note").unwrap(),
        pattern: PatternKind::FireForget,
        datacontenttype: PayloadCodec::Json,
        data: within(&br#"{"room":"r1"}"#[..]).unwrap(),
        sequence_no: Some(1),
        ..Envelope::new()
    }
    .encode_to_vec();
    let (key, noted) = pool.receive_member("phone/a1", first, standing, note);
    assert_eq!(key.as_deref(), Some("r1"));
    views.say(2, &["b", "c"]);
    assert_eq!(pool.follow(), ["r1"]);
    views.fails(&views.kept.unsaved, true);
    pool.run("r1");
    assert_eq!(noted.fate(), Fate::Pending, "its save failed");

    joined(&views.kept.inner, "phone/a1", "n2", &views.clock);
    views.fails(&views.kept.unsaved, false);
    pool.run("r1");
    assert_eq!(noted.fate(), Fate::Lost, "the run was refused");
    assert_no_row_waits(&pool);
    follow_all(&pool);
    assert_eq!(views.taken(), ["a", "b", "c"]);
}

/// The reader reads on while another thread's run lets the session go, whose slot stays in the
/// table for what else waits in its inbox: the reader judged the lost entry to be out before it
/// was lost, so the entry it reads next waits for a later call. Red if that slot is taken for the
/// one the lost entry is out in: the entry read reaches the key's next session first.
#[test]
fn an_entry_read_as_its_session_is_let_go_waits_for_the_one_lost() {
    let (views, pool) = Views::of_one_fact();
    let pool = Arc::new(pool);
    views.say(2, &[CLOSES]);
    assert_eq!(pool.follow(), ["r1"]);
    assert_eq!(pool.tick(), ["r1"], "what else waits in its inbox");
    views.say(3, &["c"]);
    views.fails(&views.kept.unremoved, true);
    let runs = Arc::clone(&pool);
    *lock(&views.journal.meanwhile) = Some(Box::new(move || {
        runs.run("r1");
    }));
    pool.follow();
    assert!(!pool.is_live("r1"), "its machine finished meanwhile");

    views.fails(&views.kept.unremoved, false);
    pool.run("r1");
    follow_all(&pool);
    assert_eq!(views.taken(), ["c"], "of the view after the one that ended");
}

/// docs/adr/0109, D10: what a session sent a durable client takes a place in the client's window
/// until a write appends it. A session that finished in its first run is let go with its removal,
/// which appends its answer: made, the answer holds its place in the client's outbox; failed, the
/// answer is lost with the session and its place given back. Red if a removal that failed keeps
/// the place, which nothing gives back afterwards.
#[test]
fn a_removal_that_failed_gives_the_places_of_what_its_session_sent_back() {
    for (unremoved, places) in [(true, 1_024), (false, 1_023)] {
        let store = Arc::new(HalfDown::default());
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let pool = open_pool_over(&store, &clock, &probe);
        let first = joined(&store.inner, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let standing = Standing {
            incarnation: first,
            mark: 1,
        };
        let asked = from_instance("a1", "r1", 1);
        let (key, _) = pool.receive_member("phone/a1", first, standing, asked);
        assert_eq!(key.as_deref(), Some("r1"));
        let closed = from_client("close", r#"{"room":"r1"}"#, 1, false);
        assert!(pool.receive("client", closed).is_some());
        store.unremoved.store(unremoved, Ordering::SeqCst);
        pool.run("r1");
        assert!(!pool.is_live("r1"), "its machine finished");

        let window = pool
            .outboxes()
            .and_then(|outboxes| outboxes.window("phone/a1"))
            .expect("the instance's binding keeps an outbox");
        let free = (0..2_048).take_while(|_| window.reserve().is_ok()).count();
        assert_eq!(free, places, "its removal failed: {unremoved}");
    }
}
