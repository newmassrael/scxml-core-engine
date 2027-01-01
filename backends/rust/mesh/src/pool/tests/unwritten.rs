// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a session answers without a write (docs/adr/0238, step 8, item 18): a run that leaves the
//! session as the store keeps it, and has nothing to say beside it, is answered under the lease
//! the process holds; every other one is written before anything it made leaves.

use super::journal::{fact_of, SAID, SAID_RECORD};
use super::renewing::Timed;
use super::*;
use crate::peers::{EdgeRates, HttpRequestBounds};
use sce_rust_session_store::JournalStore;

/// A machine that shows a number and is asked over HTTP: `show` of what it is asked sets the
/// number, `say` says a fact, `tell` tells the client, `revoke` says that the person of
/// [`ISSUER`] it names stands no more, `end` ends the board, and each request is answered with the
/// number shown. `look`, which the client sends it, does nothing.
pub(super) struct Board {
    shown: u32,
    ended: bool,
    fresh: Vec<JournalEntry>,
    endpoint: SessionEndpoint<Wire, Clock>,
}

/// Who the persons a board revokes are known to.
pub(super) const ISSUER: &str = "https://id.example";

impl Board {
    fn send(&self, peer: &str, event: &str, data: &str, invoke_id: &str) {
        send(&self.endpoint, peer, event, data, invoke_id);
    }
}

/// Send `peer` the event `event` with `data` through `endpoint`, under `invoke_id` when it answers
/// a request.
pub(super) fn send(
    endpoint: &SessionEndpoint<Wire, Clock>,
    peer: &str,
    event: &str,
    data: &str,
    invoke_id: &str,
) {
    lock(endpoint).send(&HostSendRequest {
        processor_type: MESH_PROCESSOR_TYPE.to_string(),
        event_name: event.to_string(),
        target: alloc::format!("#{peer}"),
        event_data: data.to_string(),
        invoke_id: invoke_id.to_string(),
        ..HostSendRequest::default()
    });
}

impl SessionMachine for Board {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            stepped = true;
            if event.name != "service.request.http" {
                continue;
            }
            let asked = json::parse(&event.metadata.data).expect("what is asked");
            if let Some(Value::Number(shown)) = asked.member("show") {
                self.shown = shown.parse().expect("a number to show");
            }
            if let Some(Value::Text(fact)) = asked.member("say") {
                let said = alloc::format!(r#"{{"fact":{},"room":"r1"}}"#, json::quote(fact));
                self.fresh.push(JournalEntry {
                    schema: SAID,
                    revision: 1,
                    data: sce_rust_runtime::record_cbor::encode(&said, SAID_RECORD)
                        .unwrap_or_else(|refusal| panic!("a fact of its record: {refusal:?}")),
                    valid_ms: None,
                    principal: None,
                    blobs: Vec::new(),
                });
            }
            if asked.member("tell").is_some() {
                self.send("client", "told", "{}", "");
            }
            if let Some(Value::Text(subject)) = asked.member("revoke") {
                lock(&self.endpoint).revoke(RevokedPerson {
                    issuer: ISSUER.to_string(),
                    subject: subject.clone(),
                });
            }
            self.ended |= asked.member("end").is_some();
            self.send(
                "requester",
                "service.response.http",
                &alloc::format!(r#"{{"shown":{}}}"#, self.shown),
                &event.metadata.invoke_id,
            );
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(SavedState {
            shape: "board".to_string(),
            configuration: vec!["showing".to_string()],
            current: "showing".to_string(),
            variables: vec![("shown".to_string(), Value::Number(self.shown.to_string()))],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "board".to_string(),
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
        self.ended
    }

    fn take_journal(&mut self) -> Vec<JournalEntry> {
        core::mem::take(&mut self.fresh)
    }
}

/// The number the saved board `state` shows.
fn shown_of(state: &SavedState) -> Result<u32, String> {
    match state.variable("shown") {
        Ok(Value::Number(digits)) => digits.parse().map_err(|_| "not a number".to_string()),
        other => Err(alloc::format!("it shows {other:?}")),
    }
}

/// The factory of boards, each showing 0 at first.
pub(super) struct Boards;

impl SessionFactory<Wire, Clock> for Boards {
    type Machine = Board;

    fn start(
        &self,
        _tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Board, String> {
        Ok(Board {
            shown: 0,
            ended: false,
            fresh: Vec::new(),
            endpoint: Arc::clone(endpoint),
        })
    }

    fn restore(
        &self,
        _tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Board, String> {
        Ok(Board {
            shown: shown_of(state)?,
            ended: false,
            fresh: Vec::new(),
            endpoint: Arc::clone(endpoint),
        })
    }
}

/// The boards: one session per room, asked over HTTP, and told by the client of the rooms.
const BOARDS: Machine = Machine {
    name: "boards",
    peers: &[
        Peer {
            name: "requester",
            config: PeerConfig {
                transport: "http_api",
                delivery: Delivery {
                    dedup: false,
                    ordered: false,
                },
                responders: Responders::Named(&["requester"]),
                reply_events: &["service.response.http"],
                ..CLIENT
            },
            link: PeerLink::HttpApi {
                listen: "0.0.0.0:8443",
                path: "/boards",
                max_body_bytes: 4096,
                answer_ms: 2500,
                rate: EdgeRates::NONE,
                trusted_proxies: &[],
                request: HttpRequestBounds {
                    method: 7,
                    segments: 3,
                    segment: 12,
                    parameters: 2,
                    parameter_name: 10,
                    parameter: 24,
                    tags: 2,
                    tag: 8,
                    media_type: 24,
                    body_nodes: 8,
                    body_name: 8,
                    body_text: 16,
                },
            },
        },
        Peer {
            name: "client",
            config: CLIENT,
            link: PeerLink::WssAccept { keepalive_ms: None },
        },
    ],
    ..ROOMS
};

/// A pool of [`BOARDS`] as the process `owner` serves it over `store`, its links up, and the
/// transport it sends through.
pub(super) fn boards(
    owner: &str,
    store: Arc<impl SessionStore + 'static>,
    clock: &Clock,
) -> (Pool<Boards, Wire, Clock>, Wire) {
    sessions_of(Boards, owner, store, clock)
}

/// [`boards`], whose sessions `factory` builds.
pub(super) fn sessions_of<F: SessionFactory<Wire, Clock>>(
    factory: F,
    owner: &str,
    store: Arc<impl SessionStore + 'static>,
    clock: &Clock,
) -> (Pool<F, Wire, Clock>, Wire) {
    let wire = Wire::default();
    let pool = Pool::new(
        BOARDS,
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        factory,
        PoolStores::of(store),
        wire.clone(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready("requester");
    pool.peer_ready("client");
    (pool, wire)
}

/// Ask the board of `r1` what `asked`, the members of an object after `room`, says, as the `n`th
/// request, and run it: what became of the request.
fn put<F: SessionFactory<Wire, Clock>>(pool: &Pool<F, Wire, Clock>, asked: &str, n: u32) -> Fate {
    let data = alloc::format!(r#"{{"room":"r1"{asked}}}"#);
    let bytes = Envelope {
        id: (&id(0x33, n)).into(),
        source: within("requester").unwrap(),
        event_type: within("service.request.http").unwrap(),
        pattern: PatternKind::RpcRequest,
        datacontenttype: PayloadCodec::Json,
        data: within(data.as_bytes()).unwrap(),
        invoke_id: Some((&id(0x44, n)).into()),
        ..Envelope::new()
    }
    .encode_to_vec();
    let (key, receipt) = pool.receive_with_receipt("requester", bytes);
    pool.run(&key.expect("placed in a session"));
    receipt.fate()
}

/// What clients of the door were answered since the last call.
pub(super) fn answers(wire: &Wire) -> Vec<String> {
    wire.take()
        .into_iter()
        .filter(|sent| sent.peer == "requester")
        .map(|sent| sent.data)
        .collect()
}

/// [`put`], and [`answers`].
pub(super) fn ask<F: SessionFactory<Wire, Clock>>(
    pool: &Pool<F, Wire, Clock>,
    wire: &Wire,
    asked: &str,
    n: u32,
) -> Vec<String> {
    put(pool, asked, n);
    answers(wire)
}

/// The answer of a board that shows `n`.
pub(super) fn shows(n: u32) -> Vec<String> {
    vec![alloc::format!(r#"{{"shown":{n}}}"#)]
}

/// How many checkpoints `store` kept of the board of `r1`, the one session here, and the number
/// its last one shows.
pub(super) fn kept(store: &Counting) -> (u64, u32) {
    let loaded = checkpoint::load(store, "r1").expect("read").expect("saved");
    let shown = shown_of(&loaded.checkpoint.state).expect("a board");
    (store.puts.load(Ordering::SeqCst), shown)
}

/// What the session of `r1` said into the journal of `store`.
fn said(store: &MemoryStore) -> Vec<String> {
    store
        .after(0, usize::MAX)
        .expect("a read of the journal")
        .entries
        .iter()
        .map(|entry| fact_of(&entry.data))
        .collect()
}

/// A request that leaves the board as it was is answered, and the store is asked for nothing: one
/// that reads it, and one that sets what is set. One that changes it is written. Red if the pool
/// writes whatever ran, and red if it leaves out the write of a change, whose answer would then be
/// lost with the process.
#[test]
fn a_request_that_changed_nothing_is_answered_without_a_write() {
    let (store, clock) = (Counting::over(Arc::new(MemoryStore::new())), Clock::new());
    let (pool, wire) = boards("p1", store.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    assert_eq!(kept(&store), (1, 1));
    assert_eq!(ask(&pool, &wire, "", 2), shows(1));
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 3), shows(1));
    assert_eq!(put(&pool, "", 6), Fate::Settled, "its exchange may end");
    assert_eq!(answers(&wire), shows(1));
    assert_eq!(kept(&store), (1, 1), "nothing was to be kept");
    assert_eq!(ask(&pool, &wire, r#","show":2"#, 4), shows(2));
    assert_eq!(kept(&store), (2, 2));
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 5), shows(1));
    assert_eq!(kept(&store), (3, 1), "what was kept before is a change");
    assert!(pool.take_errors().is_empty());
}

/// The answer the endpoint holds until the write answered is in no checkpoint: nobody waits for it
/// once the process ended. Red if the checkpoint holds it: the session would be due at once for
/// whoever restores it, and no two checkpoints would be equal.
#[test]
fn an_answer_to_a_client_of_the_door_is_in_no_checkpoint() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let (pool, wire) = boards("p1", Arc::new(store.clone()), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    let loaded = checkpoint::load(&store, "r1")
        .expect("read")
        .expect("saved");
    assert_eq!(loaded.checkpoint.earliest_due(), None);
    for section in &loaded.checkpoint.endpoints {
        let held = &section.router.unreleased;
        assert!(held.is_empty(), "{}: {held:?}", section.machine);
    }
}

/// While the last save failed, a session that came back to what was kept before is written (ADR
/// 0248, D2): the store may hold what it did not answer. Red if the digest of the last write that
/// was answered decides alone.
#[test]
fn a_change_undone_after_a_save_that_failed_is_written() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let counted = Counting::over(store.clone());
    let (pool, wire) = boards("p1", counted.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    store.failing.store(true, Ordering::SeqCst);
    assert_eq!(ask(&pool, &wire, r#","show":2"#, 2), Vec::<String>::new());
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 3), Vec::<String>::new());
    assert_eq!(kept(&counted), (1, 1));
    store.failing.store(false, Ordering::SeqCst);
    assert_eq!(
        ask(&pool, &wire, "", 4),
        [shows(2), shows(1), shows(1)].concat(),
        "each is answered once the session is saved"
    );
    assert_eq!(kept(&counted), (2, 1));
    assert_eq!(ask(&pool, &wire, "", 5), shows(1));
    assert_eq!(kept(&counted), (2, 1));
}

/// A fact is owed to the journal though the state is as it was, and still is when the run that
/// said it was not saved. Red if the write is left out whenever the checkpoints are equal: the
/// client would be answered that a fact was said that nobody will read.
#[test]
fn a_fact_is_written_whatever_the_state_says() {
    let (store, clock) = (Arc::new(Flaky::default()), Clock::new());
    let counted = Counting::over(store.clone());
    let (pool, wire) = boards("p1", counted.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    assert_eq!(ask(&pool, &wire, r#","say":"first""#, 2), shows(1));
    assert_eq!(kept(&counted), (2, 1));
    store.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        ask(&pool, &wire, r#","say":"second""#, 3),
        Vec::<String>::new()
    );
    store.failing.store(false, Ordering::SeqCst);
    assert_eq!(ask(&pool, &wire, "", 4), [shows(1), shows(1)].concat());
    assert_eq!(kept(&counted), (3, 1));
    assert_eq!(ask(&pool, &wire, "", 5), shows(1));
    assert_eq!(kept(&counted), (3, 1));
    assert_eq!(said(&store.inner), ["first", "second"]);
}

/// What another peer is sent is in the checkpoint until it left, and so is what tells that peer's
/// envelopes apart: both are written. Red if the envelope leaves with no checkpoint that holds it,
/// so that a process that ends meanwhile sent nothing and nobody sends it again, or if a repeat of
/// what the client sent would be taken for news after a restart.
#[test]
fn what_passes_between_the_session_and_another_peer_is_written() {
    let (store, clock) = (Counting::over(Arc::new(MemoryStore::new())), Clock::new());
    let (pool, wire) = boards("p1", store.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    assert_eq!(ask(&pool, &wire, r#","tell":true"#, 2), shows(1));
    assert_eq!(kept(&store), (2, 1));
    let loaded = checkpoint::load(&*store, "r1")
        .expect("read")
        .expect("saved");
    assert_eq!(
        loaded.checkpoint.endpoints[0].router.unreleased.len(),
        1,
        "what the client is told"
    );
    assert_eq!(ask(&pool, &wire, "", 3), shows(1));
    assert_eq!(kept(&store), (3, 1), "it left, which is kept too");
    assert_eq!(ask(&pool, &wire, "", 4), shows(1));
    assert_eq!(kept(&store), (3, 1));
    let key = pool
        .receive("client", from_client("look", r#"{"room":"r1"}"#, 9, false))
        .expect("placed");
    pool.run(&key);
    assert_eq!(kept(&store), (4, 1), "an envelope the client numbered");
}

/// What a session loaded from the store left is not known to be kept: its first run is written,
/// and the next that changes nothing is not. Red if a restore counts what it read as what its last
/// write kept, or if no run after one is ever answered without a write.
#[test]
fn the_first_run_after_a_restore_is_written() {
    let (store, clock) = (Counting::over(Arc::new(MemoryStore::new())), Clock::new());
    let (pool, wire) = boards("p1", store.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    clock.advance(LEASE_TTL_MS + 1);
    let (taker, taken) = boards("p2", store.clone(), &clock);
    assert_eq!(ask(&taker, &taken, "", 2), shows(1));
    assert_eq!(kept(&store), (2, 1));
    assert_eq!(ask(&taker, &taken, "", 3), shows(1));
    assert_eq!(kept(&store), (2, 1));
}

/// A process answers from its memory for nine tenths of its lease, counted from when it last asked
/// for it and got it, however long the store took to answer. Past that the run is written, and the
/// store decides whose the key is. Red if the lease is not asked about, if a renewal lengthens
/// nothing, or if it counts from when the store answered.
#[test]
fn an_answer_is_written_where_the_lease_may_have_run_out() {
    let clock = Clock::new();
    let store = Timed::on(&clock);
    let counted = Counting::over(store.clone());
    let (pool, wire) = boards("p1", counted.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    clock.advance(3_000);
    store.commit_ms.store(2_000, Ordering::SeqCst);
    assert!(pool.renew_leases().is_empty());
    clock.advance(6_999);
    assert_eq!(ask(&pool, &wire, "", 2), shows(1));
    assert_eq!(kept(&counted), (1, 1), "within nine tenths of the term");
    clock.advance(1);
    assert_eq!(ask(&pool, &wire, "", 3), shows(1));
    assert_eq!(kept(&counted), (2, 1), "past them");
    assert!(pool.take_errors().is_empty(), "the lease was still held");
}

/// The lease lapses between the last renewal and the answer, and another process takes the key and
/// changes the board: the process that held it writes its answer, is refused, and tells its client
/// to ask again. Red if it answers from what it remembers: the client would be shown a number that
/// is the board's no more.
#[test]
fn a_process_whose_key_was_taken_over_answers_nothing_it_remembers() {
    let (store, clock) = (Counting::over(Arc::new(MemoryStore::new())), Clock::new());
    let (pool, wire) = boards("p1", store.clone(), &clock);
    assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
    clock.advance(LEASE_TTL_MS + 1);
    let (taker, taken) = boards("p2", store.clone(), &clock);
    assert_eq!(ask(&taker, &taken, r#","show":2"#, 2), shows(2));
    assert_eq!(put(&pool, "", 3), Fate::Lost, "the door answers 503");
    assert_eq!(answers(&wire), Vec::<String>::new());
    assert_eq!(kept(&store), (2, 2));
    assert!(
        pool.take_errors()
            .iter()
            .any(|error| matches!(error, PoolError::LeaseLost { key, .. } if key == "r1")),
        "the host is told"
    );
}

/// A wall clock set back lengthens no lease, and one set forward ends it: another process may take
/// the key by either. Red if one of the two clocks is not read.
#[test]
fn a_wall_clock_that_was_set_lengthens_no_answer_from_memory() {
    for (set, passed, why) in [
        (T0 - 60_000, 9_000, "set back, and the term has run"),
        (T0 + 9_000, 1, "set forward, to where another reads the end"),
    ] {
        let (store, clock) = (Counting::over(Arc::new(MemoryStore::new())), Clock::new());
        let (pool, wire) = boards("p1", store.clone(), &clock);
        assert_eq!(ask(&pool, &wire, r#","show":1"#, 1), shows(1));
        assert_eq!(ask(&pool, &wire, "", 2), shows(1));
        assert_eq!(kept(&store), (1, 1));
        clock.advance(passed);
        clock.set_wall(set);
        assert_eq!(ask(&pool, &wire, "", 3), shows(1));
        assert_eq!(kept(&store), (2, 1), "{why}");
    }
}
