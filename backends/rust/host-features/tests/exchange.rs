// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An outbound exchange retried under its invocation's key
// (`sce-host-http-exchange`, docs/SCE_HOST_FEATURES.md section 5;
// docs/adr/0150, D3 and D6), against a scripted server that keeps the key of
// each request it applied and counts its writes: one write for one
// invocation, whether its response was lost or its process stopped after it
// sent, and nothing sent where the host cannot tell what was.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use sce_rust_crypto::keyring::{Keyring, MemoryKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_host_features::{
    CallIdentity, ExchangePolicy, ExchangeStore, Exchanged, HttpRequest, HttpResponse, Invocation,
    MemoryStore, Outcome, Params, Reading, ReferenceHost, ScriptedClock, Tenure, Transport,
    TransportFailure, HTTP_EXCHANGE,
};
use sce_rust_runtime::{seam_call_identity, CarriedEntry, HostInvokeRequest};
use sce_rust_session_store::SessionStore;
use serde_json::Value;

/// 2026-01-01T00:00:00Z, the time the scripted clock starts at.
const START_MS: i64 = 1_767_225_600_000;

/// How long the scripted servers keep a key.
const WINDOW_MS: u64 = 60_000;

/// What a server answers a request it applied.
const CREATED: u16 = 201;

/// The refusal of an argument the operation does not accept.
const INVALID_ARGUMENT: &str = r#"{"reason":"invalid_argument"}"#;

/// What the next request meets before the server's own answer.
enum Step {
    /// The server applies it and its response is lost: no response reaches
    /// the host.
    LoseResponse,
    /// The server applies it and the host's process stops before the
    /// response is taken: the transport has not answered.
    StopAfterSending,
    /// The server answers `status` with `headers`, and applies nothing.
    Answer(u16, Vec<(String, String)>),
}

/// A server that applies each request once per idempotency key.
#[derive(Default)]
struct Server {
    /// Every request that reached it, in order.
    seen: Vec<HttpRequest>,
    /// The writes it applied.
    writes: u32,
    /// The status it answered each key it applied a request under.
    applied: BTreeMap<String, u16>,
    /// What each next request meets, before the server's own answer.
    script: VecDeque<Step>,
}

impl Server {
    /// Apply `request`: answer the status kept under its key when it carries
    /// one the server applied, and otherwise write once and keep the status
    /// under its key.
    fn apply(&mut self, request: &HttpRequest) -> u16 {
        let key = key_of(request);
        if let Some(status) = key.as_ref().and_then(|key| self.applied.get(key)) {
            return *status;
        }
        self.writes += 1;
        if let Some(key) = key {
            self.applied.insert(key, CREATED);
        }
        CREATED
    }
}

/// The value of the idempotency key `request` carries, if it carries one.
fn key_of(request: &HttpRequest) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("idempotency-key"))
        .map(|(_, value)| value.clone())
}

/// The wire between a host and the one server every host of a test reaches.
struct Wire(Arc<Mutex<Server>>);

impl Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        let mut server = self.0.lock().expect("the server");
        server.seen.push(request.clone());
        let answered = |status: u16, headers: Vec<(String, String)>| HttpResponse {
            status,
            headers,
            body: format!("answered {status}").into_bytes(),
        };
        match server.script.pop_front() {
            Some(Step::LoseResponse) => {
                server.apply(request);
                Err(TransportFailure::Network)
            }
            Some(Step::StopAfterSending) => {
                server.apply(request);
                Ok(None)
            }
            Some(Step::Answer(status, headers)) => Ok(Some(answered(status, headers))),
            None => {
                let status = server.apply(request);
                Ok(Some(answered(status, Vec::new())))
            }
        }
    }
}

/// What the hosts of one test share, as two processes over one store share
/// it: the server, the store that keeps the sessions' checkpoints, the key
/// store and the clock.
struct World {
    server: Arc<Mutex<Server>>,
    store: Arc<MemoryStore>,
    keys: MemoryKeys,
    clock: Arc<Mutex<ScriptedClock>>,
}

impl World {
    fn new() -> Self {
        let clock = ScriptedClock {
            reading: Some(Reading {
                utc_ms: START_MS,
                monotonic_ms: 0,
            }),
            ..ScriptedClock::new()
        };
        Self {
            server: Arc::default(),
            store: Arc::new(MemoryStore::new()),
            keys: MemoryKeys::new(),
            clock: Arc::new(Mutex::new(clock)),
        }
    }

    /// A process's host: over the world's store, key store and clock, serving
    /// the exchange under a window of [`WINDOW_MS`] and waits not spread.
    fn host(&self) -> ReferenceHost<Wire> {
        let mut host = ReferenceHost::new(
            Box::new(Arc::clone(&self.clock)),
            Wire(Arc::clone(&self.server)),
        );
        host.set_exchange_store(Arc::clone(&self.store) as Arc<dyn ExchangeStore>);
        host.set_keyring(Keyring::new(
            Box::new(self.keys.clone()),
            Box::new(KeyEncryptionKey::new([7; 32])),
        ));
        host.set_exchange_policy(ExchangePolicy::new(WINDOW_MS, 0).expect("a policy"));
        host
    }

    /// The server's next requests meet `steps`.
    fn script(&self, steps: Vec<Step>) {
        self.server.lock().expect("the server").script = steps.into();
    }

    fn seen(&self) -> Vec<HttpRequest> {
        self.server.lock().expect("the server").seen.clone()
    }

    fn writes(&self) -> u32 {
        self.server.lock().expect("the server").writes
    }

    /// The monotonic milliseconds the clock moved since the test began.
    fn waited(&self) -> i64 {
        self.clock
            .lock()
            .expect("the clock")
            .reading
            .expect("a reading")
            .monotonic_ms
    }

    fn advance(&self, ms: u64) {
        self.clock.lock().expect("the clock").advance(ms);
    }
}

/// The invocation that orders, the first start of its `<invoke>`.
fn order() -> Invocation {
    Invocation::new("session-1", "order", 1).incarnated([0x11; 16])
}

/// A request of `method` with `body`, retried `retry_max` times from 100 ms,
/// doubling up to 1000 ms, under a key when `idempotent`.
fn request(method: &str, body: &str, retry_max: u8, idempotent: bool) -> Params {
    [
        ("method", method),
        ("url", "https://api.example.com/orders"),
        ("headers", "Content-Type: application/json"),
        ("body", body),
        ("retry_max", &retry_max.to_string()),
        ("retry_initial_ms", "100"),
        ("retry_max_ms", "1000"),
        ("retry_multiplier_milli", "2000"),
        ("idempotent", if idempotent { "true" } else { "false" }),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect()
}

/// `params` with `name` given `value`.
fn with(mut params: Params, name: &str, value: &str) -> Params {
    params.insert(name.to_string(), value.to_string());
    params
}

/// The result record a completion carries.
fn done(outcome: Option<Outcome>) -> Value {
    match outcome {
        Some(Outcome::Done(data)) => serde_json::from_str(&data).expect("a record is JSON"),
        other => panic!("not a completion: {other:?}"),
    }
}

/// docs/adr/0150, D6, the test of step 5. A response lost after the server
/// applied the request is sent again under the same key and answered from the
/// server's record; a process that stops after it sent, whose session is
/// restored with its data changed and its invocation started again under its
/// number, sends the request it kept, not the one the start hands it. One
/// write in each case, every attempt with one key and the same body. Red if
/// the key were drawn per attempt or per process, or the restored start sent
/// its own parameters.
#[test]
fn a_lost_response_does_not_write_twice() {
    let world = World::new();
    let mut host = world.host();
    world.script(vec![Step::LoseResponse]);
    let answered = done(host.start(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "one pizza", 3, true),
    ));
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], CREATED);
    assert_eq!(answered["attempts"], 2);
    assert_eq!(
        world.writes(),
        1,
        "the second attempt is answered from the record"
    );
    assert_eq!(world.waited(), 100, "one wait, the first, not spread");
    let seen = world.seen();
    assert_eq!(seen.len(), 2);
    let key = key_of(&seen[0]).expect("a keyed request carries its key");
    assert!(
        key.len() == 45 && key.starts_with('"') && key.ends_with('"'),
        "a String of 43 base64url digits: {key}"
    );
    for attempt in &seen {
        assert_eq!(key_of(attempt).as_ref(), Some(&key));
        assert_eq!(attempt.body, "one pizza");
    }

    let world = World::new();
    let started = order();
    world.script(vec![Step::StopAfterSending]);
    let mut first = world.host();
    assert_eq!(
        first.start(
            HTTP_EXCHANGE,
            &started,
            &request("POST", "one pizza", 3, true)
        ),
        Some(Outcome::Hold)
    );
    drop(first);
    assert_eq!(world.writes(), 1);
    let mut restored = world.host();
    let answered = done(restored.restart(
        HTTP_EXCHANGE,
        &started,
        &request("POST", "two pizzas", 3, true),
    ));
    assert_eq!(answered["status"], CREATED);
    assert_eq!(answered["attempts"], 1);
    assert_eq!(
        world.writes(),
        1,
        "the restored start was answered from the record"
    );
    let seen = world.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0], seen[1], "the same bytes, the same key");
    assert_eq!(
        seen[1].body, "one pizza",
        "the kept request, not the restored data"
    );

    let mut later = world.host();
    later.start(
        HTTP_EXCHANGE,
        &Invocation::new("session-1", "order", 2).incarnated([0x11; 16]),
        &request("POST", "three pizzas", 0, true),
    );
    let seen = world.seen();
    assert_ne!(
        key_of(&seen[2]),
        key_of(&seen[0]),
        "another start sends another key"
    );
    assert_eq!(world.writes(), 2);
}

/// docs/adr/0150, D6: a `POST` stated to be sent again without a key is
/// refused before anything is sent, as is a retry past ten, a multiplier
/// below 1000, a longest wait below the first, and a keyed request whose
/// document writes the key's field. Red if any of them reached the server.
#[test]
fn a_request_that_cannot_be_repeated_safely_is_refused_before_it_is_sent() {
    let world = World::new();
    let mut host = world.host();
    for params in [
        request("POST", "one pizza", 1, false),
        request("PATCH", "one pizza", 1, false),
        request("GET", "", 11, false),
        with(
            request("GET", "", 1, false),
            "retry_multiplier_milli",
            "999",
        ),
        with(request("GET", "", 1, false), "retry_max_ms", "99"),
        with(request("GET", "", 1, false), "retry_initial_ms", "0"),
        with(request("GET", "", 1, false), "idempotent", "yes"),
        with(
            request("POST", "one pizza", 0, true),
            "headers",
            "Idempotency-Key: \"mine\"",
        ),
    ] {
        assert_eq!(
            host.start(HTTP_EXCHANGE, &order(), &params),
            Some(Outcome::Refuse(INVALID_ARGUMENT)),
            "{params:?}"
        );
    }
    assert!(world.seen().is_empty());
    let answered = done(host.start(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "one pizza", 0, false),
    ));
    assert_eq!(answered["status"], CREATED, "a POST sent once needs no key");
    assert_eq!(key_of(&world.seen()[0]), None);
}

/// docs/adr/0150, D6: a keyless `POST` whose process stopped after it sent,
/// started again by a restore, is not sent again and completes
/// `outcome_unknown`; a `GET` in the same place sends the request it kept.
/// Red if the host sent the `POST` again.
#[test]
fn a_keyless_post_restored_completes_outcome_unknown() {
    let world = World::new();
    world.script(vec![Step::StopAfterSending]);
    let mut first = world.host();
    assert_eq!(
        first.start(
            HTTP_EXCHANGE,
            &order(),
            &request("POST", "one pizza", 0, false)
        ),
        Some(Outcome::Hold)
    );
    let answered = done(world.host().restart(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "two pizzas", 0, false),
    ));
    assert_eq!(answered["error"], "outcome_unknown");
    assert_eq!(answered["attempts"], 0);
    assert_eq!(world.seen().len(), 1, "one request seen");

    let world = World::new();
    world.script(vec![Step::StopAfterSending]);
    let read = Invocation::new("session-1", "read", 1);
    world
        .host()
        .start(HTTP_EXCHANGE, &read, &request("GET", "", 0, false));
    let answered = done(world.host().restart(
        HTTP_EXCHANGE,
        &read,
        &with(
            request("GET", "", 0, false),
            "url",
            "https://api.example.com/other",
        ),
    ));
    assert_eq!(answered["attempts"], 1);
    let seen = world.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[1].url, "https://api.example.com/orders",
        "the kept request"
    );
}

/// docs/adr/0150, D6: a keyed request restored later than
/// `idempotency_window_ms` after it was kept completes `outcome_unknown` and
/// sends nothing, since the server may no longer hold its key. Red if the
/// window were not read, or read from the restore's time.
#[test]
fn a_restore_past_the_window_sends_nothing() {
    let world = World::new();
    world.script(vec![Step::StopAfterSending]);
    world.host().start(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "one pizza", 3, true),
    );
    world.advance(WINDOW_MS + 1);
    let answered = done(world.host().restart(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "one pizza", 3, true),
    ));
    assert_eq!(answered["error"], "outcome_unknown");
    assert_eq!(answered["attempts"], 0);
    assert_eq!(world.seen().len(), 1, "nothing sent");
}

/// docs/adr/0150, D6: a `409` is repeated for a keyed request, by which a
/// server says the key's request is still being processed, and a `422` is
/// its answer; a `409` to a request without a key is an answer. Red if `409`
/// were repeated without a key, or `422` repeated.
#[test]
fn a_409_is_repeated_for_a_keyed_request_and_a_422_answered() {
    let world = World::new();
    world.script(vec![
        Step::Answer(409, Vec::new()),
        Step::Answer(422, Vec::new()),
    ]);
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &order(),
        &request("POST", "one pizza", 3, true),
    ));
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], 422);
    assert_eq!(answered["attempts"], 2);

    let world = World::new();
    world.script(vec![Step::Answer(409, Vec::new())]);
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &order(),
        &request("PUT", "one pizza", 3, false),
    ));
    assert_eq!(answered["status"], 409);
    assert_eq!(answered["attempts"], 1);
}

/// docs/adr/0150, D6: each wait is the one before times the multiplier, up to
/// the longest, and a transient outcome after the last retry is the
/// operation's; a `Retry-After` longer than the wait and within the longest
/// is waited. Red if the waits did not grow, passed the longest, or ignored
/// the server's advice.
#[test]
fn the_waits_grow_by_the_multiplier_up_to_the_longest() {
    let world = World::new();
    world.script((0..4).map(|_| Step::Answer(503, Vec::new())).collect());
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &order(),
        &with(request("GET", "", 3, false), "retry_max_ms", "300"),
    ));
    assert_eq!(answered["status"], 503);
    assert_eq!(answered["attempts"], 4);
    assert_eq!(world.waited(), 100 + 200 + 300);

    let world = World::new();
    world.script(vec![Step::Answer(
        503,
        vec![("Retry-After".to_string(), "1".to_string())],
    )]);
    let answered = done(
        world
            .host()
            .start(HTTP_EXCHANGE, &order(), &request("GET", "", 3, false)),
    );
    assert_eq!(answered["attempts"], 2);
    assert_eq!(
        world.waited(),
        1000,
        "the server's second, not the first wait"
    );
}

/// docs/adr/0150, D6: a `Retry-After` past `retry_max_ms` is not waited, and
/// the exchange completes with that attempt's status. Red if it were waited.
#[test]
fn a_retry_after_past_retry_max_ms_completes_with_that_attempt() {
    let world = World::new();
    world.script(vec![Step::Answer(
        503,
        vec![("Retry-After".to_string(), "5".to_string())],
    )]);
    let answered = done(
        world
            .host()
            .start(HTTP_EXCHANGE, &order(), &request("GET", "", 3, false)),
    );
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], 503);
    assert_eq!(answered["attempts"], 1);
    assert_eq!(world.waited(), 0);
}

/// docs/adr/0150, D6: a wait that would end past the invocation's deadline is
/// not made, and the exchange completes with the attempt before it; no
/// response after the last retry fails `network`, its attempts counted. Red
/// if the deadline were not read.
#[test]
fn a_wait_past_the_deadline_is_not_made() {
    let world = World::new();
    world.script((0..3).map(|_| Step::Answer(503, Vec::new())).collect());
    let answered = done(world.host().start_within(
        HTTP_EXCHANGE,
        &order(),
        &request("GET", "", 3, false),
        150,
    ));
    assert_eq!(answered["status"], 503);
    assert_eq!(
        answered["attempts"], 2,
        "the second wait, 200 ms, ends past 150"
    );
    assert_eq!(world.waited(), 100);

    let world = World::new();
    world.script(vec![Step::LoseResponse, Step::LoseResponse]);
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &order(),
        &request("PUT", "x", 1, false),
    ));
    assert_eq!(answered["error"], "network");
    assert_eq!(answered["attempts"], 2);
    assert_eq!(answered["status"], 0);
}

/// docs/adr/0150, D6: a host the deployment gave no window serves no exchange,
/// and a policy of no window or a spread past 100 percent is none. Red if a
/// host served the exchange without knowing how long its servers keep a key.
#[test]
fn a_host_without_a_policy_does_not_serve_the_exchange() {
    let world = World::new();
    let mut host = ReferenceHost::new(
        Box::new(ScriptedClock::new()),
        Wire(Arc::clone(&world.server)),
    );
    assert!(!host.serves(HTTP_EXCHANGE));
    assert!(host.serves("sce-host-http-fetch"));
    assert_eq!(
        host.start(HTTP_EXCHANGE, &order(), &request("GET", "", 0, false)),
        None
    );
    assert!(world.seen().is_empty());
    assert_eq!(ExchangePolicy::new(0, 0), None);
    assert_eq!(ExchangePolicy::new(1, 101), None);
    host.set_exchange_policy(ExchangePolicy::new(1, 100).expect("a policy"));
    assert!(host.serves(HTTP_EXCHANGE));
}

/// The call the engine hands the world of a seam for start `start` of the
/// `<invoke>` `create` in the session `session`, made for the entry at
/// `position` of the journal it follows.
fn carrying(session: &str, start: u64, position: u64) -> CallIdentity {
    let identity = seam_call_identity(&HostInvokeRequest {
        session_id: session.to_string(),
        incarnation: Some([0x11; 16]),
        invoke_id: "create".to_string(),
        start,
        carried: Some(Box::new(CarriedEntry {
            store: "store-1".to_string(),
            position,
            machine: "order_out".to_string(),
            seam: "tracker".to_string(),
            operation: "create".to_string(),
        })),
        ..HostInvokeRequest::default()
    });
    CallIdentity::read(&identity).expect("the engine names a call")
}

/// docs/adr/0243, D6: every start of a call made for one entry is one
/// operation. After the host's retries are spent the document's next start, and
/// the start of a session made again, send the request the first kept under the
/// key it carried, whatever they are given now, so the server applies it once;
/// the next entry's call is another. Red if the exchange of a call is kept or
/// keyed by the invocation (`ReferenceHost::exchange_for`), or if a repeat sends
/// the request it is handed.
#[test]
fn a_call_made_for_an_entry_is_one_operation_whatever_start_makes_it() {
    let world = World::new();
    let once = |body: &str| request("POST", body, 0, true);
    world.script(vec![Step::Answer(503, Vec::new()), Step::LoseResponse]);
    let mut host = world.host();
    let busy = done(host.exchange_for(&carrying("s-1", 1, 7), None, &once("item 7"), None));
    assert_eq!(busy["status"], 503, "the host's retries are spent");
    let lost =
        done(host.exchange_for(&carrying("s-1", 2, 7), None, &once("evaluated again"), None));
    assert_eq!(lost["error"], "network");
    drop(host);
    let mut host = world.host();
    let answered = done(host.exchange_for(&carrying("s-2", 1, 7), None, &once("made again"), None));
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], CREATED);
    let seen = world.seen();
    assert_eq!(seen.len(), 3);
    assert!(
        seen.iter().all(|sent| sent.body == "item 7"),
        "the bytes the first start kept: {seen:?}"
    );
    let keys: Vec<Option<String>> = seen.iter().map(key_of).collect();
    assert!(keys[0].is_some());
    assert!(keys.iter().all(|key| *key == keys[0]), "one key: {keys:?}");
    assert_eq!(world.writes(), 1, "applied once");

    let next = done(host.exchange_for(&carrying("s-1", 3, 8), None, &once("item 8"), None));
    assert_eq!(next["status"], CREATED);
    let seen = world.seen();
    assert_eq!(seen[3].body, "item 8");
    assert_ne!(key_of(&seen[3]), keys[0], "another entry, another key");
    assert_eq!(world.writes(), 2);
}

/// docs/adr/0243, D6; docs/adr/0150, D6: a start of a call for an entry later
/// than the window after its request was kept sends nothing and completes
/// `outcome_unknown`, which the document decides on. Red if the window is
/// measured from the start and not from the kept request.
#[test]
fn a_call_for_an_entry_past_the_window_sends_nothing() {
    let world = World::new();
    world.script(vec![Step::LoseResponse]);
    let mut host = world.host();
    let item = request("POST", "item 7", 0, true);
    host.exchange_for(&carrying("s-1", 1, 7), None, &item, None);
    world.advance(WINDOW_MS + 1);
    let late = done(host.exchange_for(&carrying("s-1", 2, 7), None, &item, None));
    assert_eq!(late["error"], "outcome_unknown");
    assert_eq!(late["attempts"], 0);
    assert_eq!(world.seen().len(), 1, "nothing sent");
}

/// docs/adr/0243, D1: a call made for no entry is named by its invocation, so
/// its exchange is the one an exchange a document starts under that invocation
/// is. Red if the two are kept or keyed apart.
#[test]
fn a_call_made_for_no_entry_is_an_exchange_of_its_invocation() {
    let world = World::new();
    world.script(vec![Step::LoseResponse]);
    let mut host = world.host();
    let once = |body: &str| request("POST", body, 0, true);
    host.start(HTTP_EXCHANGE, &order(), &once("one pizza"));
    let identity = seam_call_identity(&HostInvokeRequest {
        session_id: "session-1".to_string(),
        incarnation: Some([0x11; 16]),
        invoke_id: "order".to_string(),
        start: 1,
        ..HostInvokeRequest::default()
    });
    let call = CallIdentity::read(&identity).expect("the engine names a call");
    let answered = done(host.exchange_for(&call, None, &once("another"), None));
    assert_eq!(answered["status"], CREATED);
    let seen = world.seen();
    assert_eq!(seen[1].body, "one pizza");
    assert_eq!(key_of(&seen[1]), key_of(&seen[0]));
    assert_eq!(world.writes(), 1);
    assert_eq!(CallIdentity::read(b"not an identity"), None);
}

/// docs/adr/0243, step 7: what the world of a seam reads of the exchange it made
/// is the record's fields: an answer of the server's, a failure after what was
/// sent, a request the host refused to start, and one whose transport has not
/// answered. Red if a failure is read as an answer, which the world would hand
/// its body as the other system's word.
#[test]
fn a_world_reads_the_fields_of_the_exchange_it_made() {
    let world = World::new();
    world.script(vec![
        Step::Answer(201, vec![("ETag".to_string(), "\"v1\"".to_string())]),
        Step::LoseResponse,
        Step::StopAfterSending,
    ]);
    let mut host = world.host();
    let mut made = |position: u64, retry_max: u8| {
        let params = request("POST", "item", retry_max, true);
        let outcome = host.exchange_for(&carrying("s-1", position, position), None, &params, None);
        Exchanged::of(outcome.expect("a host that serves the exchange"))
    };
    let answered = made(1, 0);
    assert_eq!((answered.error.as_str(), answered.status), ("", 201));
    assert_eq!(answered.body, "answered 201");
    assert!(answered.headers.contains("\"v1\""), "{answered:?}");
    assert_eq!(answered.attempts, 1);
    let nothing = |code: &str, attempts| Exchanged {
        error: code.to_string(),
        status: 0,
        headers: String::new(),
        body: String::new(),
        attempts,
    };
    assert_eq!(made(2, 0), nothing("network", 1));
    assert_eq!(made(3, 0), nothing("network", 1), "not answered");
    assert_eq!(
        made(4, 11),
        nothing("invalid_argument", 0),
        "a retry past ten"
    );
    assert_eq!(world.seen().len(), 3, "the refused one was not sent");
}

/// docs/adr/0150, the amendment of 2026-12-27: the request of a call is kept
/// under the lease of the session that makes it, so a call whose session
/// another process took over meanwhile is not sent, where that process deleted
/// what the call had kept as well as where nothing was. Red if the host keeps
/// the request whoever holds the session: the server is then asked a second
/// time for what the session's new holder is done with.
#[test]
fn a_call_of_a_session_another_process_took_over_is_not_sent() {
    let world = World::new();
    let order = request("POST", "one pizza", 0, false);
    let lease = |owner: &str, ttl_ms, now_ms| {
        let lease = world
            .store
            .acquire("order-1", owner, ttl_ms, now_ms)
            .expect("a lease");
        Tenure::new("order-1", lease.fence)
    };
    let lost = lease("p1", 10, 0);
    let held = lease("p2", 1_000, 10);
    let mut host = world.host();
    let late = done(host.exchange_for(&carrying("s-1", 1, 7), Some(&lost), &order, None));
    assert_eq!(late["error"], "unavailable");
    assert_eq!(late["attempts"], 0);
    assert!(world.seen().is_empty(), "nothing sent");

    let made = done(host.exchange_for(&carrying("s-1", 1, 7), Some(&held), &order, None));
    assert_eq!(made["status"], CREATED);
    assert_eq!(world.writes(), 1);
}
