// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A follower whose calls are made for the entries it takes (docs/adr/0243, D6): the pool names the
//! store and the machine to the session's machine, tells it each entry before the run that raises
//! the entry's event, and gives a restored one the entries its checkpoint keeps, so a call it makes
//! is named by the entry the session took last, in this process and the next. What such a call kept
//! under the entry is let go of by the write that leaves the entry, and by no write before it.

use super::following::say;
use super::journal::{SAID, SAID_RECORD};
use super::*;
use crate::peers::{FollowedEntry, Follows};
use sce_rust_session_store::{
    ExchangeStore, FactIdentity, Keeping, KeptRequest, OperationIdentity,
};

/// The journal the carriers follow.
const TELLERS: &str = "tellers";

/// The machine, by its name in the deployment.
const CARRIER: &str = "carriers";

/// The calls the carriers made, in order: the position of the entry each was made for, and
/// whether a call for that entry had kept its request before.
type Made = Arc<Mutex<Vec<(u64, bool)>>>;

/// A follower of the tellers that makes a call for each fact it takes, and makes it again on
/// `again` from the client; its session ends on `end`. Written by hand in the shape a generated one
/// has to the pool: the call keeps its request as a host's exchange does, under the identity the
/// engine names it by.
struct Carrier {
    store: MemoryStore,
    made: Made,
    follower: Option<Follower>,
    over: bool,
}

/// The identity of the call the machine makes for the entry at `position` of the store `store`.
fn call_for(store: &str, position: u64) -> OperationIdentity<'_> {
    OperationIdentity::Fact(FactIdentity {
        store,
        position,
        machine: CARRIER,
        seam: "tracker",
        operation: "create",
    })
}

impl Carrier {
    /// Make the call for the entry the session took last.
    fn carry(&self) {
        let follower = self.follower.as_ref().expect("the pool names its calls");
        assert_eq!(follower.machine, CARRIER);
        let position = *follower
            .taken
            .get(TELLERS)
            .expect("a call made before an entry was taken");
        let kept = self
            .store
            .keep_request(
                &call_for(&follower.store, position),
                &KeptRequest {
                    request: b"POST /items".to_vec(),
                    kept_ms: 1,
                },
            )
            .expect("a keep");
        lock(&self.made).push((position, matches!(kept, Keeping::Held(_))));
    }
}

impl SessionMachine for Carrier {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            stepped = true;
            match event.name.as_str() {
                "end" => self.over = true,
                SAID | "again" => self.carry(),
                other => panic!("no event of a carrier: {other}"),
            }
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(SavedState {
            shape: "carrier".to_string(),
            configuration: vec!["carrying".to_string()],
            current: "carrying".to_string(),
            variables: Vec::new(),
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "carrier".to_string(),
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
        self.over
    }

    fn carries(&self) -> &'static [&'static str] {
        &[TELLERS]
    }

    fn follow(&mut self, follower: Follower) {
        self.follower = Some(follower);
    }

    fn took_entry(&mut self, journal: &str, position: u64) {
        self.follower
            .as_mut()
            .expect("named before it takes an entry")
            .taken
            .insert(journal.to_string(), position);
    }
}

/// The factory of carriers, each keeping its requests in `store` and telling `made` its calls.
struct Carriers {
    store: MemoryStore,
    made: Made,
}

impl Carriers {
    fn carrier(&self) -> Carrier {
        Carrier {
            store: self.store.clone(),
            made: Arc::clone(&self.made),
            follower: None,
            over: false,
        }
    }
}

impl SessionFactory<Wire, Clock> for Carriers {
    type Machine = Carrier;

    fn start(
        &self,
        _key: &str,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Carrier, String> {
        Ok(self.carrier())
    }

    fn restore(
        &self,
        _key: &str,
        _state: &SavedState,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Carrier, String> {
        Ok(self.carrier())
    }
}

/// The carriers, keyed by the `room` field of the entries they follow, following the tellers.
const CARRIERS: Machine = Machine {
    name: CARRIER,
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

/// A pool of the carriers kept in `store`, reading its journal, its links up, and the calls they
/// make.
fn carriers(store: &MemoryStore, clock: &Clock) -> (Pool<Carriers, Wire, Clock>, Made) {
    let made = Made::default();
    let pool = Pool::new(
        CARRIERS,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Carriers {
            store: store.clone(),
            made: Arc::clone(&made),
        },
        Arc::new(store.of_machine(CARRIER)),
        Wire::default(),
        clock.clone(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"))
    .follow_from(Arc::new(store.clone()));
    pool.peer_ready("client");
    (pool, made)
}

/// Follow until the reader hands nothing more, running each session it names.
fn follow_all(pool: &Pool<Carriers, Wire, Clock>) {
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

/// Tell the session of r1 `event`, the client's `n`th envelope, and run it.
fn tell(pool: &Pool<Carriers, Wire, Clock>, event: &str, n: u32) {
    let key = pool
        .receive("client", from_client(event, r#"{"room":"r1"}"#, n, false))
        .expect("placed in a session");
    pool.run(&key);
}

/// The positions of the entries of `store` a call kept a request for, of 1 to 3.
fn kept(store: &MemoryStore) -> Vec<u64> {
    let own = JournalStore::store_identity(store).expect("the store's identity");
    (1..=3)
        .filter(|position| {
            store
                .kept_request(&call_for(&own, *position))
                .expect("a read")
                .is_some()
        })
        .collect()
}

/// D6: the call a session makes is named by the entry it took last, a call made again for the
/// entry, in the next process too, finds the request the first kept, and the write that takes the
/// next entry of the session's key deletes the request of the one before, as the write that removes
/// the session deletes the last. The other session's stays. Red if the pool tells the machine the
/// entry after the run that takes it, does not give a restored machine the entries its checkpoint
/// keeps, or leaves an entry without letting go of what its call kept.
#[test]
fn what_a_call_kept_for_an_entry_is_let_go_of_by_the_write_that_leaves_it() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    say(&store, &clock, &[("r1", "a")]);
    let (pool, made) = carriers(&store, &clock);
    follow_all(&pool);
    tell(&pool, "again", 1);
    assert_eq!(
        *lock(&made),
        [(1, false), (1, true)],
        "one call, made twice"
    );
    assert_eq!(kept(&store), [1], "kept while the session stands at it");
    pool.stop(Instant::now() + Duration::from_secs(5));
    assert_eq!(kept(&store), [1], "a stop leaves no entry");

    let (pool, made) = carriers(&store, &clock);
    tell(&pool, "again", 2);
    assert_eq!(
        *lock(&made),
        [(1, true)],
        "the next process makes the same call"
    );
    say_more(&store, &clock, &[("r1", "b"), ("r2", "c")]);
    follow_all(&pool);
    let mut calls = lock(&made).clone();
    calls.sort_unstable();
    assert_eq!(calls, [(1, true), (2, false), (3, false)]);
    assert_eq!(kept(&store), [2, 3], "the entry r1 left is let go of");

    tell(&pool, "end", 3);
    assert_eq!(kept(&store), [3], "r1 is over, and r2 stands at its entry");
    assert!(pool.take_errors().is_empty());
}

/// Make the tellers of `store` say `said` after what [`say`] made them say: its envelopes are
/// numbered past those of [`say`], whose numbers the tellers' windows hold.
fn say_more(store: &MemoryStore, clock: &Clock, said: &[(&str, &str)]) {
    let pool = super::journal::tellers(Arc::new(store.of_machine("tellers")), clock);
    for (n, (room, fact)) in said.iter().enumerate() {
        let key = pool
            .receive(
                "client",
                super::journal::told(room, "say", fact, n as u32 + 101),
            )
            .expect("placed in a session");
        pool.run(&key);
    }
    assert!(pool.take_errors().is_empty());
}
