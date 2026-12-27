// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a host kept for an invocation of a session goes with the invocation (docs/adr/0150, the
//! amendment of 2026-12-27): the write that keeps a state no restore starts it again from deletes
//! its request, and none before, the one that removes the session deletes those of every call it
//! made, and neither is raced by a call the session waits for no more. A session of a machine that
//! never ends would otherwise keep the request of every call it ever made.

use super::*;
use sce_rust_runtime::saved_state::SavedHostInvoke;
use sce_rust_session_store::{
    ExchangeStore, Identity, Keeping, KeptIdentity, KeptRequest, Operation, OperationIdentity,
};

/// The `<invoke>` a poster makes its calls by.
const POST: &str = "post";

/// The machine, by its name in the deployment.
const POSTER: &str = "posters";

/// What the threads that run the posters' calls hold, and what they were handed.
#[derive(Default)]
struct Bodies {
    /// The start of each call whose body has not returned.
    running: Vec<Operation>,
    /// The tenure of each time a poster was loaded, in order.
    tenures: Vec<Arc<Tenure>>,
}

/// The bodies of one process.
type SharedBodies = Arc<Mutex<Bodies>>;

/// A machine that makes a call on `post`, whose body keeps its request at once, as an outbound
/// exchange does, and returns when the call is `answered` or when the test lets it; `cancel` gives
/// the call up while its body runs on, `delegate` has a child make a call and end, whose body
/// returned, `stay` does nothing, and `end` ends the session. Written by hand in the shape a
/// generated one has to the pool.
struct Poster {
    store: MemoryStore,
    tenure: Arc<Tenure>,
    bodies: SharedBodies,
    starts: u64,
    running: Option<u64>,
    over: bool,
}

/// The identity of the `start`th call of the poster.
fn call(start: u64) -> OperationIdentity<'static> {
    OperationIdentity::Invocation(Identity {
        session: "poster",
        incarnation: None,
        invoke: POST,
        start,
    })
}

/// The identity of the one call of the child a poster ran.
const DELEGATED: OperationIdentity<'static> = OperationIdentity::Invocation(Identity {
    session: "poster.posting.1.child",
    incarnation: None,
    invoke: POST,
    start: 1,
});

/// The request a call posts.
fn request() -> KeptRequest {
    KeptRequest {
        request: b"POST /items".to_vec(),
        kept_ms: 1,
    }
}

impl Poster {
    /// Hand the body of the call `start` to its thread, which keeps its request.
    fn call(&self, start: u64, restarted: bool) {
        let begun = self.tenure.begin(KeptIdentity::of(&call(start)), restarted);
        let kept = self
            .tenure
            .keep_request(&self.store, &call(start), &request())
            .expect("a keep");
        match kept {
            Keeping::Kept => assert!(!restarted),
            Keeping::Held(_) => assert!(restarted),
            Keeping::Superseded => panic!("the session is this process's"),
        }
        lock(&self.bodies).running.push(begun);
    }
}

impl SessionMachine for Poster {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            stepped = true;
            match event.name.as_str() {
                POST => {
                    self.starts += 1;
                    self.running = Some(self.starts);
                    self.call(self.starts, false);
                }
                "answered" => {
                    lock(&self.bodies).running.clear();
                    self.running = None;
                }
                "cancel" => self.running = None,
                "delegate" => {
                    let _begun = self.tenure.begin(KeptIdentity::of(&DELEGATED), false);
                    let kept = self
                        .tenure
                        .keep_request(&self.store, &DELEGATED, &request())
                        .expect("a keep");
                    assert_eq!(kept, Keeping::Kept);
                }
                "stay" => {}
                "end" => self.over = true,
                // What a poster that another process left hears first (SCE_MESH.md section 16.7,
                // row 17): what its client sent meanwhile may be lost. It is of the link, and of
                // no call.
                "error.communication" if event.metadata.data.contains(r#""reason":"restored""#) => {
                }
                other => panic!("no event of a poster: {other} {}", event.metadata.data),
            }
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(SavedState {
            shape: "poster".to_string(),
            configuration: vec!["posting".to_string()],
            current: "posting".to_string(),
            variables: Vec::new(),
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "poster".to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: self
                .running
                .iter()
                .map(|start| SavedHostInvoke {
                    processor_type: "x-host".to_string(),
                    invoke_id: POST.to_string(),
                    start: *start,
                    ..SavedHostInvoke::default()
                })
                .collect(),
            host_invoke_starts: vec![(POST.to_string(), self.starts)],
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
}

/// The factory of the posters of one process, which keep their requests in `store`.
struct Posters {
    store: MemoryStore,
    bodies: SharedBodies,
}

impl Posters {
    fn poster(&self, tenure: &Arc<Tenure>, starts: u64, running: Option<u64>) -> Poster {
        lock(&self.bodies).tenures.push(Arc::clone(tenure));
        Poster {
            store: self.store.clone(),
            tenure: Arc::clone(tenure),
            bodies: Arc::clone(&self.bodies),
            starts,
            running,
            over: false,
        }
    }
}

impl SessionFactory<Wire, Clock> for Posters {
    type Machine = Poster;

    fn start(
        &self,
        tenure: &Arc<Tenure>,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Poster, String> {
        Ok(self.poster(tenure, 0, None))
    }

    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Poster, String> {
        let starts = state.host_invoke_starts.first().map_or(0, |(_, of)| *of);
        let running = state.host_invokes.first().map(|call| call.start);
        let poster = self.poster(tenure, starts, running);
        if let Some(start) = running {
            poster.call(start, true);
        }
        Ok(poster)
    }
}

/// The posters, keyed by the `room` field of what the client sends.
const POSTERS: Machine = Machine {
    name: POSTER,
    ..ROOMS
};

/// The pool of the posters kept in `store` that the process `owner` runs, its links up, and the
/// bodies of its calls.
fn posters(
    owner: &str,
    store: &MemoryStore,
    clock: &Clock,
) -> (Pool<Posters, Wire, Clock>, SharedBodies) {
    let bodies = SharedBodies::default();
    let pool = Pool::new(
        POSTERS,
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Posters {
            store: store.of_machine(POSTER),
            bodies: Arc::clone(&bodies),
        },
        PoolStores::of(Arc::new(store.of_machine(POSTER))),
        Wire::default(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready("client");
    (pool, bodies)
}

/// Tell the poster of r1 `events`, the client's envelopes from the `n`th on, in one run.
fn tell(pool: &Pool<Posters, Wire, Clock>, events: &[&str], n: u32) {
    let mut keys: Vec<String> = (n..)
        .zip(events)
        .map(|(n, event)| {
            pool.receive("client", from_client(event, r#"{"room":"r1"}"#, n, false))
                .expect("placed in a session")
        })
        .collect();
    keys.dedup();
    assert_eq!(keys.len(), 1);
    pool.run(&keys[0]);
}

/// The starts, of the first to the third, `store` keeps a request for.
fn kept(store: &MemoryStore) -> Vec<u64> {
    (1..=3)
        .filter(|start| store.kept_request(&call(*start)).expect("a read").is_some())
        .collect()
}

/// The request of a call stays while the state the store holds runs it, and goes with the first
/// write that keeps its end, in the process that restored the session too, which made no keep of
/// its own. Red if a write deletes the request of a call that runs: a restore starts it again and
/// sends it a second time. Red if the write that keeps the end deletes nothing, or a restored
/// session forgets what the process before it kept: the request then stays as long as the session.
#[test]
fn a_calls_request_goes_with_the_write_that_keeps_its_end() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (pool, bodies) = posters("p1", &store, &clock);
    tell(&pool, &[POST], 1);
    assert_eq!(kept(&store), [1]);
    tell(&pool, &["stay"], 2);
    assert_eq!(kept(&store), [1], "the call runs on");
    tell(&pool, &["answered"], 3);
    assert_eq!(kept(&store), [0; 0]);
    tell(&pool, &[POST], 4);
    assert_eq!(kept(&store), [2]);

    drop(pool);
    drop(bodies);
    clock.advance(LEASE_TTL_MS);
    let (pool, _bodies) = posters("p2", &store, &clock);
    tell(&pool, &["stay"], 5);
    assert_eq!(kept(&store), [2], "started again by the restore");
    tell(&pool, &["answered"], 6);
    assert_eq!(kept(&store), [0; 0]);

    tell(&pool, &["delegate"], 7);
    assert_eq!(store.kept_request(&DELEGATED).expect("a read"), None);
    assert!(pool.take_errors().is_empty());
}

/// A call given up while its body runs keeps its request, and its session stays in memory, until the
/// body returned; the write that lets go of the session then deletes it. Red if the write that keeps
/// the end of the call deletes the request while the body may still ask for it, or if the session is
/// let go of meanwhile, after which nothing deletes it. Red too if a call given up counts as running
/// while the next start of its `<invoke>` does: a session that is never without one deletes none.
#[test]
fn a_request_of_a_call_still_in_hand_goes_once_its_body_returned() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (pool, bodies) = posters("p1", &store, &clock);
    tell(&pool, &[POST], 1);
    tell(&pool, &["cancel"], 2);
    assert_eq!(kept(&store), [1], "its body runs on");
    clock.advance(ROOMS_SESSIONS.idle_ms);
    assert_eq!(pool.evict_idle(), [""; 0], "and so its session stays");
    assert_eq!(kept(&store), [1]);

    lock(&bodies).running.clear();
    assert_eq!(pool.evict_idle(), ["r1"]);
    assert_eq!(kept(&store), [0; 0]);

    tell(&pool, &[POST, "cancel", POST], 3);
    assert_eq!(kept(&store), [2, 3]);
    lock(&bodies).running.clear();
    tell(&pool, &["stay"], 6);
    assert_eq!(kept(&store), [3], "the next start runs on");
    assert!(pool.take_errors().is_empty());
}

/// The write that removes a session deletes the requests of its calls, whose bodies run on too, and
/// a session that ends in its first run, which the store never held, is removed for them, those of a
/// child that ended before it among them, whom nothing else of the session names. A body that comes
/// to keep its request after that keeps none and sends nothing. Red if the removal leaves the
/// requests of the calls it did not wait for, or a later keep is taken: no write of the session
/// follows to delete either.
#[test]
fn a_removed_session_leaves_no_request_of_a_call() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (pool, bodies) = posters("p1", &store, &clock);
    tell(&pool, &[POST, "end"], 1);
    assert_eq!(kept(&store), [0; 0], "a session of one run");
    tell(&pool, &["delegate", "end"], 3);
    assert_eq!(store.kept_request(&DELEGATED).expect("a read"), None);
    tell(&pool, &[POST, "cancel", POST], 5);
    assert_eq!(kept(&store), [1, 2]);
    tell(&pool, &["end"], 8);
    assert_eq!(kept(&store), [0; 0]);
    let tenures = lock(&bodies).tenures.clone();
    assert_eq!(tenures.len(), 3, "one for each session");
    for tenure in tenures {
        let late = tenure
            .keep_request(&store.of_machine(POSTER), &call(3), &request())
            .expect("a keep");
        assert_eq!(late, Keeping::Superseded);
    }
    assert_eq!(kept(&store), [0; 0]);
    assert!(pool.take_errors().is_empty());
}

/// A process whose session another took over keeps no request for it, whatever the other did
/// meanwhile: it is refused by the lease its pool loaded the session under. Red if the pool hands
/// its machines another fence, or none: a call the first process was suspended in would keep its
/// request again once the second deleted it, and send it a second time.
#[test]
fn a_call_of_a_session_another_process_took_over_keeps_no_request() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (first, first_bodies) = posters("p1", &store, &clock);
    tell(&first, &[POST], 1);
    clock.advance(LEASE_TTL_MS);
    let (second, _bodies) = posters("p2", &store, &clock);
    tell(&second, &["answered"], 2);
    assert_eq!(kept(&store), [0; 0]);

    let suspended = Arc::clone(&lock(&first_bodies).tenures[0]);
    let late = suspended
        .keep_request(&store.of_machine(POSTER), &call(1), &request())
        .expect("a keep");
    assert_eq!(late, Keeping::Superseded);
    assert_eq!(kept(&store), [0; 0]);
    assert!(second.take_errors().is_empty());
}
