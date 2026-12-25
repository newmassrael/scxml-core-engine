// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A pool renews the lease of every session it holds before the first runs out, however many it
//! holds, and what the store answers of a lease moves that lease's clock alone (docs/adr/0248, D3).

use super::*;

/// How many sessions the pool holds in memory, each under a lease of its own.
const SESSIONS: u32 = 200;

/// How long the store takes to make one transaction durable. No disk's number: it is chosen for the
/// arithmetic, so that a transaction for each session takes longer than a lease lasts, and one for
/// them all is a small part of it.
const COMMIT_MS: u64 = 100;

/// How long after it was granted a lease comes due for renewal, as `pool_over` gives it.
const RENEW_EVERY_MS: u64 = 3_000;

/// What is left of a lease when its renewal comes due.
const LEFT_MS: u64 = LEASE_TTL_MS - RENEW_EVERY_MS;

/// One transaction of renewals a store was asked for: at which moment by the pool's clock, and of
/// which keys, in their order.
struct Asked {
    now_ms: u64,
    keys: Vec<String>,
}

/// A store whose renewals take [`Timed::commit_ms`] of the pool's clock for each transaction they
/// are made in: the clock moves, and nothing waits.
pub(super) struct Timed {
    pub(super) inner: MemoryStore,
    clock: Clock,
    /// How long a transaction takes, one that fails included.
    pub(super) commit_ms: AtomicU64,
    /// Whether a transaction fails, and renews nothing.
    failing: AtomicBool,
    /// Whether the next transaction is refused as a whole, and renews nothing.
    refusing: AtomicBool,
    /// Every transaction it was asked for.
    asked: Mutex<Vec<Asked>>,
    /// The moment each renewal was durable.
    renewed_at: Mutex<Vec<u64>>,
    /// What the process does between asking for the next transaction and its being made.
    meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Timed {
    /// A store on `clock` whose transactions take no time, until it is told otherwise.
    pub(super) fn on(clock: &Clock) -> Arc<Self> {
        Arc::new(Self {
            inner: MemoryStore::new(),
            clock: clock.clone(),
            commit_ms: AtomicU64::new(0),
            failing: AtomicBool::new(false),
            refusing: AtomicBool::new(false),
            asked: Mutex::new(Vec::new()),
            renewed_at: Mutex::new(Vec::new()),
            meanwhile: Mutex::new(None),
        })
    }

    /// Until when `owner` holds the lease on `key`.
    fn held_until(&self, key: &str, owner: &str) -> u64 {
        match self.inner.acquire(key, "another", 1, self.clock.at()) {
            Err(AcquireError::Held(held)) if held.owner == owner => held.expires_ms,
            other => panic!("{owner} does not hold the lease on {key}: {other:?}"),
        }
    }
}

impl SessionStore for Timed {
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

    /// A transaction of one renewal.
    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.renew_many(&[HeldLease { key, fence }], ttl_ms, now_ms)?
            .pop()
            .expect("the answer of the one lease")
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        lock(&self.asked).push(Asked {
            now_ms,
            keys: held.iter().map(|lease| lease.key.to_string()).collect(),
        });
        let meanwhile = lock(&self.meanwhile).take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        self.clock.advance(self.commit_ms.load(Ordering::SeqCst));
        if self.failing.load(Ordering::SeqCst) {
            return Err(Failure::new("the store did not answer within its bound"));
        }
        if self.refusing.swap(false, Ordering::SeqCst) {
            return Err(Failure::refused("it does not make this transaction"));
        }
        let decided = self.inner.renew_many(held, ttl_ms, now_ms)?;
        let renewed = decided.iter().filter(|decided| decided.is_ok());
        lock(&self.renewed_at).extend(renewed.map(|_| self.clock.at()));
        Ok(decided)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.inner.release(key, fence)
    }
}

/// The pool of the process `p1` over `store`, on `clock`.
fn renewing_pool(store: &Arc<Timed>, clock: &Clock) -> (Pool<Rooms, Wire, Clock>, Wire) {
    pool_over(
        "p1",
        Arc::clone(store) as Arc<dyn SessionStore>,
        clock,
        &Arc::new(Probe::default()),
    )
}

/// When each lease the pool holds comes due for renewal by the pool's own clock of it, in the order
/// of their keys.
fn due_at(pool: &Pool<Rooms, Wire, Clock>) -> Vec<Option<u64>> {
    pool.slots()
        .iter()
        .map(|slot| hold(&slot.lease).next_renewal_ms(RENEW_EVERY_MS))
        .collect()
}

/// Two hundred sessions were given their leases at one moment, and every lease comes due for
/// renewal at one: each is renewed, durably, before it runs out, and a second process finds none it
/// may take. Red while each lease is renewed in a transaction of its own: two hundred commits of
/// 100 ms are 20 s, and 7 s were left, so the first 69 are in time and the other 131 had run out;
/// and since all are renewed to the moment the pool read the clock at, before the first commit,
/// every lease has run out again by the last one, and the second process may take every session.
#[test]
fn every_lease_is_renewed_before_the_first_runs_out() {
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let (pool, _wire) = renewing_pool(&store, &clock);
    let rooms: Vec<String> = (0..SESSIONS)
        .map(|n| deliver(&pool, join(&alloc::format!("r{n}"), n)))
        .collect();
    assert_eq!(clock.at(), T0, "every lease was granted at one moment");

    clock.advance(RENEW_EVERY_MS);
    store.commit_ms.store(COMMIT_MS, Ordering::SeqCst);
    assert!(pool.renew_leases().is_empty(), "no lease was taken over");

    let in_time = lock(&store.renewed_at)
        .iter()
        .filter(|at| **at < T0 + LEASE_TTL_MS)
        .count();
    let taken = rooms
        .iter()
        .filter(|room| {
            store
                .inner
                .acquire(room, "p2", LEASE_TTL_MS, clock.at())
                .is_ok()
        })
        .count();
    assert_eq!(
        (in_time, taken),
        (rooms.len(), 0),
        "{in_time} of {SESSIONS} leases were renewed before the first ran out, and another process \
         may then take {taken}: a commit takes {COMMIT_MS} ms, and {LEFT_MS} ms were left of each \
         lease when they came due"
    );
}

/// One lease more than a transaction renews: two are made, the lease that runs out first is in the
/// first though its key is the last, and what each renews counts from the moment that transaction
/// was asked for. Red if a pass renews in the order of the keys, or reads the clock once, which
/// renews what comes last to a moment that has gone by.
#[test]
fn the_leases_that_run_out_first_are_renewed_first_each_from_its_own_transaction() {
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let (pool, _wire) = renewing_pool(&store, &clock);
    deliver(&pool, join("z", 0));
    clock.advance(500);
    for n in 1..=u32::try_from(RENEWED_TOGETHER).expect("a count of sessions") {
        deliver(&pool, join(&alloc::format!("r{n}"), n));
    }

    clock.advance(RENEW_EVERY_MS);
    store.commit_ms.store(COMMIT_MS, Ordering::SeqCst);
    let first = clock.at();
    assert!(pool.renew_leases().is_empty(), "no lease was taken over");

    let asked = lock(&store.asked);
    let [one, other] = asked.as_slice() else {
        panic!("{} transactions, where two were due", asked.len());
    };
    assert_eq!((one.keys.len(), other.keys.len()), (RENEWED_TOGETHER, 1));
    assert_eq!((one.now_ms, other.now_ms), (first, first + COMMIT_MS));
    assert_eq!(one.keys[0], "z");
    assert_eq!(store.held_until("z", "p1"), first + LEASE_TTL_MS);
    assert_eq!(
        store.held_until(&other.keys[0], "p1"),
        first + COMMIT_MS + LEASE_TTL_MS
    );
}

/// A store that does not answer within its bound renews nothing. The host is told once, however many
/// leases it was asked for, and no clock moves: both leases stay due from when they were granted, and
/// the pool asks again at its next call. That one waits its whole bound as well, and by its end both
/// leases have run out (docs/adr/0248, "Where D2 meets an answer that needs no write", 5). Another
/// process takes one of the two keys, not a moment before, and the holder's next save of it is
/// refused, so what it did is answered to nobody; the other is refused as run out when its renewal is
/// asked for at last.
///
/// Red if a renewal that failed counts as one made: the pool then holds a lease good that the store
/// lets another process take.
#[test]
fn a_renewal_that_failed_moves_no_clock() {
    /// The bound the store gives up at: two of them are what is left of a lease as it comes due.
    const BOUND_MS: u64 = LEFT_MS / 2;
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let (pool, wire) = renewing_pool(&store, &clock);
    for (room, n) in [("r1", 1), ("r2", 2)] {
        deliver(&pool, join(room, n));
    }
    wire.take();
    clock.advance(RENEW_EVERY_MS);
    store.commit_ms.store(BOUND_MS, Ordering::SeqCst);
    store.failing.store(true, Ordering::SeqCst);

    for asked in 1..=2 {
        assert_eq!(store.held_until("r1", "p1"), T0 + LEASE_TTL_MS);
        assert!(pool.renew_leases().is_empty(), "no lease was taken over");
        assert_eq!(lock(&store.asked).len(), asked, "asked at each call");
        let errors = pool.take_errors();
        assert!(
            matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
            "told once for both leases: {errors:?}"
        );
        assert_eq!(due_at(&pool), [Some(T0 + RENEW_EVERY_MS); 2]);
    }

    assert_eq!(clock.at(), T0 + LEASE_TTL_MS);
    store
        .inner
        .acquire("r1", "p2", LEASE_TTL_MS, clock.at())
        .expect("a lease that ran out is another's to take");
    let (_, joined) = pool.receive_with_receipt("client", join("r1", 3));
    pool.run("r1");
    assert_eq!(joined.fate(), Fate::Lost);
    let answered = wire.take();
    assert!(
        answered
            .iter()
            .all(|reply| reply.status != Some(RpcStatus::Ok)),
        "answered under a lease another process holds: {answered:?}"
    );
    assert_eq!(stored_members(&store.inner, "r1"), 1);

    store.failing.store(false, Ordering::SeqCst);
    assert_eq!(pool.renew_leases(), ["r2"], "refused as run out");
}

/// A transaction of renewals the store refuses, and is not away for, is told once and holds up none of
/// the others: the pass makes the next, and the leases of the one refused stay due (docs/adr/0248,
/// D4). Red if a pass ends at a refusal as it does at a store that is away.
#[test]
fn a_transaction_of_renewals_that_is_refused_ends_no_pass() {
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let (pool, _wire) = renewing_pool(&store, &clock);
    for n in 0..=u32::try_from(RENEWED_TOGETHER).expect("a count of sessions") {
        deliver(&pool, join(&alloc::format!("r{n}"), n));
    }
    clock.advance(RENEW_EVERY_MS);
    store.refusing.store(true, Ordering::SeqCst);
    assert!(pool.renew_leases().is_empty(), "no lease was taken over");

    let made: Vec<usize> = lock(&store.asked)
        .iter()
        .map(|one| one.keys.len())
        .collect();
    assert_eq!(made, [RENEWED_TOGETHER, 1]);
    let errors = pool.take_errors();
    assert!(
        matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
        "told once: {errors:?}"
    );
    let due = due_at(&pool)
        .into_iter()
        .filter(|due| *due == Some(clock.at()))
        .count();
    assert_eq!(due, RENEWED_TOGETHER, "still due");
}

/// A session let go while the store is asked to renew its lease has given that lease up, so the
/// store refuses the renewal, which is no loss of a key: nothing is told of it and nobody is asked
/// to run the session. Red if the answer of a renewal is given to a session that no longer holds
/// the lease it was asked for; and a pool that locks a lease while the store works never answers.
#[test]
fn a_lease_given_up_while_its_renewal_is_asked_for_is_not_lost() {
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let (pool, _wire) = renewing_pool(&store, &clock);
    let pool = Arc::new(pool);
    deliver(&pool, join("r1", 1));
    clock.advance(RENEW_EVERY_MS);
    let idling = Arc::clone(&pool);
    *lock(&store.meanwhile) = Some(Box::new(move || {
        assert_eq!(idling.evict_idle(), ["r1"]);
    }));

    assert!(pool.renew_leases().is_empty());
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!pool.is_live("r1"));
    store
        .inner
        .acquire("r1", "p2", LEASE_TTL_MS, clock.at())
        .expect("a lease given up is another's to take at once");
}
