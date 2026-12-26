// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The credentials an outbound exchange presents (`sce-host-http-exchange`,
// docs/SCE_HOST_FEATURES.md section 5; docs/adr/0150, D5), against a scripted
// resource server and a scripted token endpoint that numbers the access
// tokens it issues (`a1`, `a2`, ...) and rotates the refresh token with each
// (`r2` with `a1`, ...): a credential is sent only to its origins, never
// written by a document nor handed back in a result, refreshed once less than
// its `refresh_before_s` remains or once a server rejects its token, and a
// rotating refresh token is redeemed once by the processes that share its
// store.

use std::collections::VecDeque;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sce_rust_host_features::{
    keep_credential_provisioned, provision_credential, ClockSource, CredentialKind, ExchangePolicy,
    ExchangeStore, HttpRequest, HttpResponse, Invocation, MemoryStore, OutboundCredential,
    OutboundCredentialStore, Outcome, Params, Reading, ReferenceHost, ScriptedClock, Secret,
    TokenEndpoint, Transport, TransportFailure, Zone, CLAIM_MS, HTTP_EXCHANGE,
};
use sce_rust_session_store::{OutboundWrite, OutboundWritten, SqliteStore};
use serde_json::{json, Value};

/// 2026-01-01T00:00:00Z, the time the scripted clock starts at.
const START_MS: i64 = 1_767_225_600_000;

/// The origin the credentials are presented to, and a URL of it.
const API: &str = "https://api.example.com";
const ORDERS: &str = "https://api.example.com/orders";

/// The token endpoint of the credentials that obtain an access token.
const TOKEN_URL: &str = "https://auth.example.com/token";

/// The refusal of an argument the operation does not accept.
const INVALID_ARGUMENT: &str = r#"{"reason":"invalid_argument"}"#;

/// The resource server and the token endpoint every host of a test reaches.
#[derive(Default)]
struct Servers {
    /// Every request the resource server took, in order.
    api: Vec<HttpRequest>,
    /// Every request the token endpoint took, in order.
    token: Vec<HttpRequest>,
    /// What the resource server answers next, before its own `200`.
    api_script: VecDeque<HttpResponse>,
    /// What the token endpoint answers next, before a token it issues.
    token_script: VecDeque<HttpResponse>,
    /// The access tokens the endpoint issued.
    issued: u32,
    /// How long the endpoint takes to answer, in real time, and whom it tells
    /// it was called.
    slow: Option<(Duration, mpsc::Sender<()>)>,
}

/// A response of `status` with `headers` and `body`.
fn response(status: u16, headers: &[(&str, &str)], body: &str) -> HttpResponse {
    HttpResponse {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        body: body.as_bytes().to_vec(),
    }
}

/// The wire between a host and the servers.
struct Wire(Arc<Mutex<Servers>>);

impl Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        if request.url == TOKEN_URL {
            let slow = {
                let mut servers = self.0.lock().expect("the servers");
                servers.token.push(request.clone());
                servers.slow.clone()
            };
            if let Some((delay, told)) = slow {
                let _ = told.send(());
                std::thread::sleep(delay);
            }
            let mut servers = self.0.lock().expect("the servers");
            if let Some(answer) = servers.token_script.pop_front() {
                return Ok(Some(answer));
            }
            servers.issued += 1;
            let n = servers.issued;
            let issued = json!({
                "access_token": format!("a{n}"),
                "token_type": "Bearer",
                "expires_in": 3600,
                "refresh_token": format!("r{}", n + 1),
            });
            return Ok(Some(response(200, &[], &issued.to_string())));
        }
        let mut servers = self.0.lock().expect("the servers");
        servers.api.push(request.clone());
        Ok(Some(
            servers
                .api_script
                .pop_front()
                .unwrap_or_else(|| response(200, &[], "ok")),
        ))
    }
}

/// A clock that reads the scripted clock every host of a test reads, and
/// waits in real time without moving it: a process that waits for another's
/// write while the other runs.
struct WaitsInRealTime(Arc<Mutex<ScriptedClock>>);

impl ClockSource for WaitsInRealTime {
    fn read(&mut self) -> Option<Reading> {
        self.0.read()
    }

    fn zone(&mut self) -> Option<Zone> {
        self.0.zone()
    }

    fn sleep(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// The token endpoint of the two kinds that obtain an access token, which
/// obtain the next one once less than 300 seconds of it remain.
fn endpoint() -> TokenEndpoint {
    TokenEndpoint {
        url: TOKEN_URL.to_string(),
        client_id: "sce client".to_string(),
        refresh_before_s: 300,
    }
}

/// One credential of each kind, each presented to [`API`], and one never
/// provisioned.
fn configured() -> Vec<OutboundCredential> {
    [
        ("static", CredentialKind::Bearer),
        (
            "basic",
            CredentialKind::Basic {
                user: "alice".to_string(),
            },
        ),
        (
            "key",
            CredentialKind::Header {
                field: "X-Api-Key".to_string(),
            },
        ),
        (
            "client",
            CredentialKind::ClientCredentials {
                endpoint: endpoint(),
                scope: Some("orders:write".to_string()),
                resource: Some("https://api.example.com/".to_string()),
            },
        ),
        (
            "refresh",
            CredentialKind::Refresh {
                endpoint: endpoint(),
            },
        ),
        ("unprovisioned", CredentialKind::Bearer),
    ]
    .into_iter()
    .map(|(name, kind)| OutboundCredential::new(name, kind, &[API]).expect("a credential"))
    .collect()
}

/// Provision every credential but `unprovisioned` in `store`, the refresh
/// token of `refresh` being `r1`.
fn provision(store: &dyn OutboundCredentialStore) {
    for (name, secret) in [
        ("static", "static-token-0001"),
        ("basic", "wonderland"),
        ("key", "key-0001"),
        ("client", "client-secret-0001"),
    ] {
        provision_credential(store, name, &Secret::new(secret), None).expect("a provisioning");
    }
    provision_credential(
        store,
        "refresh",
        &Secret::new("client-secret-0001"),
        Some(&Secret::new("r1")),
    )
    .expect("a provisioning");
}

/// What the hosts of one test share: the servers, the store of credentials
/// and the clock.
struct World {
    servers: Arc<Mutex<Servers>>,
    credentials: Arc<dyn OutboundCredentialStore>,
    clock: Arc<Mutex<ScriptedClock>>,
}

impl World {
    /// The servers, the clock, and every credential provisioned in `store`.
    fn over(store: Arc<dyn OutboundCredentialStore>) -> Self {
        provision(&*store);
        let clock = ScriptedClock {
            reading: Some(Reading {
                utc_ms: START_MS,
                monotonic_ms: 0,
            }),
            ..ScriptedClock::new()
        };
        Self {
            servers: Arc::default(),
            credentials: store,
            clock: Arc::new(Mutex::new(clock)),
        }
    }

    fn new() -> Self {
        Self::over(Arc::new(MemoryStore::new()))
    }

    /// A process's host: reading `clock`, every credential configured, its
    /// secrets in `store`.
    fn host_with(
        &self,
        clock: Box<dyn ClockSource + Send>,
        store: Arc<dyn OutboundCredentialStore>,
    ) -> ReferenceHost<Wire> {
        let mut host = ReferenceHost::new(clock, Wire(Arc::clone(&self.servers)));
        host.set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));
        host.set_outbound_credential_store(store);
        host.set_outbound_credentials(configured());
        host
    }

    /// A host over the world's clock and store.
    fn host(&self) -> ReferenceHost<Wire> {
        self.host_with(
            Box::new(Arc::clone(&self.clock)),
            Arc::clone(&self.credentials),
        )
    }

    fn api(&self) -> Vec<HttpRequest> {
        self.servers.lock().expect("the servers").api.clone()
    }

    fn token(&self) -> Vec<HttpRequest> {
        self.servers.lock().expect("the servers").token.clone()
    }

    fn script_api(&self, answers: Vec<HttpResponse>) {
        self.servers.lock().expect("the servers").api_script = answers.into();
    }

    fn advance(&self, ms: u64) {
        self.clock.lock().expect("the clock").advance(ms);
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
}

/// Start `n` of the `<invoke>` `fetch`.
fn invocation(n: u64) -> Invocation {
    Invocation::new("session-1", "fetch", n).incarnated([0x22; 16])
}

/// A `GET` of `url` with `headers`, sent once, presenting `credential`.
fn exchange_with(url: &str, headers: &str, credential: &str) -> Params {
    [
        ("method", "GET"),
        ("url", url),
        ("headers", headers),
        ("body", ""),
        ("retry_max", "0"),
        ("retry_initial_ms", "100"),
        ("retry_max_ms", "1000"),
        ("retry_multiplier_milli", "1000"),
        ("idempotent", "false"),
        ("credential", credential),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect()
}

/// A `GET` of `url`, presenting `credential`.
fn exchange(url: &str, credential: &str) -> Params {
    exchange_with(url, "", credential)
}

/// The result record a completion carries.
fn done(outcome: Option<Outcome>) -> Value {
    match outcome {
        Some(Outcome::Done(data)) => serde_json::from_str(&data).expect("a record is JSON"),
        other => panic!("not a completion: {other:?}"),
    }
}

/// The value of the header `name` in `request`.
fn header_of(request: &HttpRequest, name: &str) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(field, _)| field.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

/// The `Authorization` of `request`.
fn authorization(request: &HttpRequest) -> Option<String> {
    header_of(request, "authorization")
}

/// docs/adr/0150, D5: a credential goes to the origins it names, scheme, host
/// and port, and to no other; an exchange that names it for another origin,
/// or names a credential no deployment configured, fails
/// `credential_refused` with nothing sent and nothing kept. Red if an origin
/// were compared by its host alone, or by a prefix of the URL.
#[test]
fn a_credential_is_sent_only_to_its_origins() {
    let world = World::new();
    let mut host = world.host();
    let exchanges = Arc::new(MemoryStore::new());
    host.set_exchange_store(Arc::clone(&exchanges) as Arc<dyn ExchangeStore>);
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "static")));
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], 200);
    assert_eq!(
        authorization(&world.api()[0]).as_deref(),
        Some("Bearer static-token-0001")
    );
    for (n, url, credential) in [
        (2, "https://evil.example.com/orders", "static"),
        (3, "http://api.example.com/orders", "static"),
        (4, "https://api.example.com:8443/orders", "static"),
        (5, "https://api.example.com.evil.example/orders", "static"),
        (
            6,
            "https://evil.example.com/?to=https://api.example.com",
            "static",
        ),
        (7, ORDERS, "nobody"),
    ] {
        let answered = done(host.start(HTTP_EXCHANGE, &invocation(n), &exchange(url, credential)));
        assert_eq!(
            answered["error"], "credential_refused",
            "{url} {credential}"
        );
        assert_eq!(answered["attempts"], 0);
        assert_eq!(
            exchanges
                .kept_request(&invocation(n).identity().into())
                .expect("a read"),
            None,
            "a refused exchange keeps no request, the mark that it may have been sent"
        );
    }
    assert_eq!(world.api().len(), 1, "nothing was sent past the first");
    let answered = done(host.start(
        HTTP_EXCHANGE,
        &invocation(8),
        &exchange("https://evil.example.com/orders", ""),
    ));
    assert_eq!(answered["error"], "");
    assert_eq!(
        authorization(&world.api()[1]),
        None,
        "a request that names no credential carries none"
    );
}

/// docs/adr/0150, D5: each kind writes its own header, from the secret the
/// operator provisioned; the two that obtain an access token present it as a
/// bearer token, obtained from the endpoint by the client's credentials sent
/// by HTTP Basic, each part form-encoded (RFC 6749 section 2.3.1). Red if a
/// kind wrote another's header, or the token request left out the scope or
/// the resource.
#[test]
fn each_kind_writes_its_header() {
    let world = World::new();
    let mut host = world.host();
    for (n, credential) in ["static", "basic", "key", "client"].into_iter().enumerate() {
        let answered = done(host.start(
            HTTP_EXCHANGE,
            &invocation(n as u64 + 1),
            &exchange(ORDERS, credential),
        ));
        assert_eq!(answered["error"], "", "{credential}");
    }
    let api = world.api();
    assert_eq!(
        authorization(&api[0]).as_deref(),
        Some("Bearer static-token-0001")
    );
    assert_eq!(
        authorization(&api[1]).as_deref(),
        Some("Basic YWxpY2U6d29uZGVybGFuZA==")
    );
    assert_eq!(authorization(&api[2]), None);
    assert_eq!(header_of(&api[2], "x-api-key").as_deref(), Some("key-0001"));
    assert_eq!(authorization(&api[3]).as_deref(), Some("Bearer a1"));
    let token = world.token();
    assert_eq!(token.len(), 1);
    assert_eq!(token[0].method, "POST");
    assert_eq!(
        authorization(&token[0]).as_deref(),
        Some("Basic c2NlJTIwY2xpZW50OmNsaWVudC1zZWNyZXQtMDAwMQ==")
    );
    assert_eq!(
        header_of(&token[0], "content-type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        token[0].body,
        "grant_type=client_credentials&scope=orders%3Awrite\
         &resource=https%3A%2F%2Fapi.example.com%2F"
    );
}

/// docs/adr/0150, D5: within one process, exchanges that need the same
/// refresh wait for the one in flight and use the token it obtained: the
/// token endpoint is called once, with the refresh token the operator
/// provisioned. Red if each exchange obtained a token of its own.
#[test]
fn one_refresh_serves_every_exchange_that_waits_on_it() {
    let world = World::new();
    let (told, at_the_endpoint) = mpsc::channel();
    world.servers.lock().expect("the servers").slow = Some((Duration::from_millis(200), told));
    let host = Arc::new(Mutex::new(world.host()));
    let started = |n: u64| {
        let host = Arc::clone(&host);
        std::thread::spawn(move || {
            done(host.lock().expect("the host").start(
                HTTP_EXCHANGE,
                &invocation(n),
                &exchange(ORDERS, "refresh"),
            ))
        })
    };
    let first = started(1);
    at_the_endpoint
        .recv()
        .expect("the first exchange reaches the token endpoint");
    let second = started(2);
    for answered in [
        first.join().expect("the first exchange"),
        second.join().expect("the second exchange"),
    ] {
        assert_eq!(answered["error"], "");
        assert_eq!(answered["attempts"], 1);
    }
    let token = world.token();
    assert_eq!(token.len(), 1, "one refresh");
    assert_eq!(token[0].body, "grant_type=refresh_token&refresh_token=r1");
    let api = world.api();
    assert_eq!(api.len(), 2);
    for request in &api {
        assert_eq!(authorization(request).as_deref(), Some("Bearer a1"));
    }
}

/// docs/adr/0150, D5: two processes over one store need a refresh at once.
/// The first claims the credential and calls the token endpoint; the second
/// finds the claim, waits for the first's write and uses the token it wrote,
/// so the rotating refresh token is redeemed once; and the next refresh, in
/// either process, redeems the token the endpoint rotated it to. Red if the
/// second redeemed the token the first was redeeming (RFC 9700 section 4.14.2
/// would revoke the grant), or the rotation were not kept.
#[test]
fn two_processes_redeem_a_refresh_token_once() {
    let dir = std::env::temp_dir().join(format!(
        "sce-host-features-outbound-{}-{}",
        std::process::id(),
        line!()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let database = dir.join("credentials.db");
    let handle = || -> Arc<dyn OutboundCredentialStore> {
        Arc::new(SqliteStore::open(&database).expect("a handle on the store"))
    };
    let world = World::over(handle());
    let (told, at_the_endpoint) = mpsc::channel();
    world.servers.lock().expect("the servers").slow = Some((Duration::from_millis(300), told));
    let mut first = world.host_with(Box::new(Arc::clone(&world.clock)), handle());
    let mut second = world.host_with(
        Box::new(WaitsInRealTime(Arc::clone(&world.clock))),
        handle(),
    );
    let first = std::thread::spawn(move || {
        done(first.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "refresh")))
    });
    at_the_endpoint
        .recv()
        .expect("the first process reaches the token endpoint under its claim");
    let answered = done(second.start(HTTP_EXCHANGE, &invocation(2), &exchange(ORDERS, "refresh")));
    assert_eq!(answered["error"], "");
    assert_eq!(first.join().expect("the first process")["error"], "");
    assert_eq!(
        world.token().len(),
        1,
        "the refresh token was redeemed once"
    );
    for request in world.api() {
        assert_eq!(authorization(&request).as_deref(), Some("Bearer a1"));
    }

    world.servers.lock().expect("the servers").slow = None;
    world.advance(3_600_000);
    let answered = done(second.start(HTTP_EXCHANGE, &invocation(3), &exchange(ORDERS, "refresh")));
    assert_eq!(answered["error"], "");
    let token = world.token();
    assert_eq!(token.len(), 2);
    assert_eq!(
        token[1].body, "grant_type=refresh_token&refresh_token=r2",
        "the token the endpoint rotated to, which the first process wrote"
    );
    assert_eq!(authorization(&world.api()[2]).as_deref(), Some("Bearer a2"));
    drop((second, world));
    let _ = std::fs::remove_dir_all(&dir);
}

/// docs/adr/0150, D5: a claim a process left when it stopped holds the
/// credential up until it lapses, [`CLAIM_MS`] after it was written, and the
/// next refresh then takes it; a wait for it ends at the invocation's
/// deadline, `credential_unavailable`. Red if a claim were never taken over,
/// or a wait outlived the deadline.
#[test]
fn a_claim_left_by_a_stopped_process_lapses() {
    let world = World::new();
    let row = world
        .credentials
        .outbound_credential("refresh")
        .expect("a read")
        .expect("the credential");
    assert!(matches!(
        world
            .credentials
            .write_outbound(
                "refresh",
                row.generation,
                &OutboundWrite {
                    secrets: None,
                    expires_ms: 0,
                    claimed_until_ms: u64::try_from(START_MS).expect("a moment") + CLAIM_MS,
                },
            )
            .expect("a claim"),
        OutboundWritten::Written { .. }
    ));
    let mut host = world.host();
    let answered = done(host.start_within(
        HTTP_EXCHANGE,
        &invocation(1),
        &exchange(ORDERS, "refresh"),
        1_000,
    ));
    assert_eq!(answered["error"], "credential_unavailable");
    assert_eq!(answered["attempts"], 0);
    assert_eq!(world.waited(), 1_000, "the wait ended at the deadline");
    assert!(world.token().is_empty());
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(2), &exchange(ORDERS, "refresh")));
    assert_eq!(answered["error"], "");
    assert_eq!(
        world.waited(),
        i64::try_from(CLAIM_MS).expect("a wait"),
        "the claim was waited out and taken over"
    );
    assert_eq!(world.token().len(), 1);
}

/// docs/adr/0150, D5: a server that starts again on the configuration it had
/// writes nothing: the access token stays, and the next refresh redeems the
/// token the endpoint rotated the given one to. Another secret of the client
/// alone keeps that token too, and another refresh token replaces it. Red if a
/// start wrote the given refresh token again: `r1` is spent, and redeeming it
/// ends the grant.
#[test]
fn a_start_takes_back_nothing_a_refresh_obtained() {
    let world = World::new();
    let start = |secret: &str, refresh: &str| {
        keep_credential_provisioned(
            &*world.credentials,
            &mut Arc::clone(&world.clock),
            "refresh",
            &Secret::new(secret),
            Some(&Secret::new(refresh)),
        )
        .expect("a start")
    };
    let mut host = world.host();
    let mut exchanged = |n: u64| {
        let answered =
            done(host.start(HTTP_EXCHANGE, &invocation(n), &exchange(ORDERS, "refresh")));
        assert_eq!(answered["error"], "");
    };
    assert!(
        start("client-secret-0001", "r1"),
        "the row an operator provisioned says not what a configuration gave"
    );
    assert!(!start("client-secret-0001", "r1"));
    exchanged(1);
    assert!(!start("client-secret-0001", "r1"));
    exchanged(2);
    assert_eq!(world.token().len(), 1, "the access token is kept");
    world.advance(3_600_000);
    assert!(!start("client-secret-0001", "r1"));
    exchanged(3);
    assert!(start("client-secret-0002", "r1"));
    exchanged(4);
    assert!(start("client-secret-0002", "given-again"));
    exchanged(5);
    let token = world.token();
    let redeemed: Vec<&str> = token
        .iter()
        .filter_map(|request| request.body.rsplit_once('=').map(|(_, token)| token))
        .collect();
    assert_eq!(redeemed, ["r1", "r2", "r3", "given-again"]);
    assert_eq!(authorization(&token[0]), authorization(&token[1]));
    assert_ne!(
        authorization(&token[1]),
        authorization(&token[2]),
        "the client proves itself by the secret given last"
    );
    assert_eq!(authorization(&token[2]), authorization(&token[3]));
}

/// docs/adr/0150, D5: a start that brings another secret of the client while
/// another process redeems the refresh token waits for the token the endpoint
/// answers. Red if it wrote over the claim: the process that redeemed `r1`
/// would find its write refused, `r2` would be kept nowhere, and `r1` be
/// redeemed again.
#[test]
fn a_start_waits_for_the_refresh_of_another_process() {
    let world = World::new();
    let first = Secret::new("client-secret-0001");
    let given = Secret::new("r1");
    let mut clock = WaitsInRealTime(Arc::clone(&world.clock));
    let mut start = |secret: &Secret| {
        keep_credential_provisioned(
            &*world.credentials,
            &mut clock,
            "refresh",
            secret,
            Some(&given),
        )
        .expect("a start")
    };
    assert!(start(&first));
    let (told, at_the_endpoint) = mpsc::channel();
    world.servers.lock().expect("the servers").slow = Some((Duration::from_millis(200), told));
    let mut refreshing = world.host();
    let refreshing = std::thread::spawn(move || {
        done(refreshing.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "refresh")))
    });
    at_the_endpoint
        .recv()
        .expect("the refresh reaches the token endpoint under its claim");
    assert!(start(&Secret::new("client-secret-0002")));
    assert_eq!(refreshing.join().expect("the refresh")["error"], "");
    world.servers.lock().expect("the servers").slow = None;
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &invocation(2),
        &exchange(ORDERS, "refresh"),
    ));
    assert_eq!(answered["error"], "");
    let token = world.token();
    assert_eq!(token.len(), 2);
    assert_eq!(token[1].body, "grant_type=refresh_token&refresh_token=r2");
}

/// docs/adr/0150, D5: a secret with no refresh token is the one the
/// configuration gives from the start that brings it on. Red if a start left
/// the old one in the store.
#[test]
fn a_start_brings_the_secret_the_configuration_gives() {
    let world = World::new();
    let start = |secret: &str| {
        keep_credential_provisioned(
            &*world.credentials,
            &mut Arc::clone(&world.clock),
            "static",
            &Secret::new(secret),
            None,
        )
        .expect("a start")
    };
    assert!(!start("static-token-0001"), "the one it holds");
    assert!(start("static-token-0002"));
    assert!(!start("static-token-0002"));
    let answered = done(world.host().start(
        HTTP_EXCHANGE,
        &invocation(1),
        &exchange(ORDERS, "static"),
    ));
    assert_eq!(answered["error"], "");
    assert_eq!(
        authorization(&world.api()[0]).as_deref(),
        Some("Bearer static-token-0002")
    );
}

/// docs/adr/0150, D5, and RFC 6750 section 3.1: a `401` whose challenge says
/// the token is not valid makes the host obtain another and send the request
/// once more, which `attempts` counts and `retry_max` does not; a second such
/// `401` is the answer. Red if the resend were counted against `retry_max`
/// (a request of `retry_max` 0 would end at the first `401`), or made more
/// than once.
#[test]
fn a_401_with_invalid_token_is_sent_once_more_under_another_token() {
    let world = World::new();
    let mut host = world.host();
    let rejected = || {
        response(
            401,
            &[(
                "WWW-Authenticate",
                r#"Bearer realm="api", error="invalid_token""#,
            )],
            "",
        )
    };
    world.script_api(vec![rejected()]);
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "client")));
    assert_eq!(answered["error"], "");
    assert_eq!(answered["status"], 200);
    assert_eq!(answered["attempts"], 2);
    let api = world.api();
    assert_eq!(authorization(&api[0]).as_deref(), Some("Bearer a1"));
    assert_eq!(authorization(&api[1]).as_deref(), Some("Bearer a2"));
    assert_eq!(world.token().len(), 2);

    world.script_api(vec![rejected(), rejected()]);
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(2), &exchange(ORDERS, "client")));
    assert_eq!(answered["status"], 401, "a second 401 is the answer");
    assert_eq!(answered["attempts"], 2);
    assert_eq!(world.token().len(), 3);
    assert_eq!(world.api().len(), 4);

    world.script_api(vec![rejected()]);
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(3), &exchange(ORDERS, "static")));
    assert_eq!(
        (answered["status"].clone(), answered["attempts"].clone()),
        (json!(401), json!(1)),
        "a static token is not refreshed"
    );
}

/// docs/adr/0150, D5: an access token is used while more than
/// `refresh_before_s` of it remains, and obtained again from then on. Red if
/// the host refreshed at expiry, or at every exchange.
#[test]
fn a_token_is_obtained_again_once_less_than_refresh_before_s_remains() {
    let world = World::new();
    let mut host = world.host();
    done(host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "refresh")));
    world.advance(3_600_000 - 300_000 - 1);
    done(host.start(HTTP_EXCHANGE, &invocation(2), &exchange(ORDERS, "refresh")));
    assert_eq!(world.token().len(), 1, "more than 300 s remain");
    world.advance(1);
    done(host.start(HTTP_EXCHANGE, &invocation(3), &exchange(ORDERS, "refresh")));
    let token = world.token();
    assert_eq!(token.len(), 2, "300 s remain");
    assert_eq!(token[1].body, "grant_type=refresh_token&refresh_token=r2");
    let api = world.api();
    assert_eq!(authorization(&api[1]).as_deref(), Some("Bearer a1"));
    assert_eq!(authorization(&api[2]).as_deref(), Some("Bearer a2"));
}

/// docs/adr/0150, D5: a token endpoint that answers `invalid_grant` leaves the
/// credential `credential_unavailable`, with nothing sent to the server, and
/// its claim given up, so the next refresh does not wait; a credential never
/// provisioned is unavailable too. Red if the claim were kept, or the request
/// were sent without its credential.
#[test]
fn an_invalid_grant_leaves_the_credential_unavailable() {
    let world = World::new();
    let mut host = world.host();
    world
        .servers
        .lock()
        .expect("the servers")
        .token_script
        .push_back(response(400, &[], r#"{"error":"invalid_grant"}"#));
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "refresh")));
    assert_eq!(answered["error"], "credential_unavailable");
    assert_eq!(answered["attempts"], 0);
    assert!(world.api().is_empty());
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(2), &exchange(ORDERS, "refresh")));
    assert_eq!(answered["error"], "");
    assert_eq!(world.waited(), 0, "the refused refresh left no claim");
    let answered = done(host.start(
        HTTP_EXCHANGE,
        &invocation(3),
        &exchange(ORDERS, "unprovisioned"),
    ));
    assert_eq!(answered["error"], "credential_unavailable");
    assert_eq!(world.api().len(), 1);
}

/// docs/adr/0150, D5: a document writes no header a credential carries
/// (`Authorization`, `Proxy-Authorization`, `Cookie`, and the field of the
/// `header` credential its request names), and names no credential longer
/// than 64 bytes; the field of a `header` credential the request does not
/// name is the document's. Red if a document could set the header the host
/// writes, or a refusal were sent.
#[test]
fn a_document_writes_no_header_a_credential_carries() {
    let world = World::new();
    let mut host = world.host();
    let long = "c".repeat(65);
    for (n, headers, credential) in [
        (1, "Authorization: Bearer mine", ""),
        (2, "authorization: Bearer mine", "static"),
        (3, "Proxy-Authorization: Basic eA==", ""),
        (4, "Cookie: session=mine", ""),
        (5, "X-Api-Key: mine", "key"),
        (6, "", long.as_str()),
    ] {
        assert_eq!(
            host.start(
                HTTP_EXCHANGE,
                &invocation(n),
                &exchange_with(ORDERS, headers, credential),
            ),
            Some(Outcome::Refuse(INVALID_ARGUMENT)),
            "{headers} {credential}"
        );
    }
    assert!(world.api().is_empty());
    let answered = done(host.start(
        HTTP_EXCHANGE,
        &invocation(7),
        &exchange_with(ORDERS, "X-Api-Key: mine", "static"),
    ));
    assert_eq!(answered["error"], "");
    let sent = &world.api()[0];
    assert_eq!(header_of(sent, "x-api-key").as_deref(), Some("mine"));
    assert_eq!(
        authorization(sent).as_deref(),
        Some("Bearer static-token-0001")
    );
}

/// docs/adr/0150, D5: the result leaves out what a server hands back of a
/// session or an authentication (`Set-Cookie`, `Authentication-Info`,
/// `Proxy-Authentication-Info`), and keeps every other field. Red if one of
/// the three reached the machine.
#[test]
fn the_result_leaves_out_what_a_server_hands_back_of_a_session() {
    let world = World::new();
    let mut host = world.host();
    world.script_api(vec![response(
        200,
        &[
            ("Content-Type", "application/json"),
            ("Set-Cookie", "session=s3cr3t"),
            ("Authentication-Info", r#"nextnonce="n""#),
            ("Proxy-Authentication-Info", r#"nextnonce="p""#),
        ],
        "{}",
    )]);
    let answered = done(host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "")));
    let headers = answered["headers"].as_str().expect("the header lines");
    assert_eq!(headers, "content-type: application/json");
}

/// docs/adr/0150, D5: neither the request an exchange keeps, nor its result,
/// nor what the host records of its start holds a secret, and a secret's
/// `Debug` is `sce-secret`. Red if a credential's header were kept with the
/// request, which a restore sends again.
#[test]
fn no_kept_request_result_or_start_holds_a_secret() {
    let world = World::new();
    let mut host = world.host();
    let exchanges = Arc::new(MemoryStore::new());
    host.set_exchange_store(Arc::clone(&exchanges) as Arc<dyn ExchangeStore>);
    let answered = host.start(HTTP_EXCHANGE, &invocation(1), &exchange(ORDERS, "refresh"));
    let answered = format!("{answered:?}");
    let kept = exchanges
        .requests_after(None, 10)
        .expect("the kept requests");
    assert_eq!(kept.len(), 1);
    let starts = format!("{:?}", host.take_starts());
    for secret in ["client-secret-0001", "r1", "r2", "a1"] {
        assert!(!answered.contains(secret), "the result holds {secret}");
        assert!(!starts.contains(secret), "the start holds {secret}");
        assert!(
            !kept[0]
                .1
                .request
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()),
            "the kept request holds {secret}"
        );
    }
    assert_eq!(format!("{:?}", Secret::new("a1")), "sce-secret");
    assert!(!format!(
        "{:?}",
        world
            .credentials
            .outbound_credential("refresh")
            .expect("a read")
    )
    .contains("client-secret"));
}

/// docs/adr/0150, D5: a configuration that would send a credential where its
/// deployment did not mean it is not made: a name empty or past 64 bytes, no
/// origin, an origin with a path or of another scheme, a `header` field the
/// host writes or no field name, a `basic` user with a colon, a token
/// endpoint that is not `https`.
#[test]
fn a_credential_that_could_go_astray_is_not_configured() {
    let long = "c".repeat(65);
    let header = |field: &str| CredentialKind::Header {
        field: field.to_string(),
    };
    let refresh_at = |url: &str| CredentialKind::Refresh {
        endpoint: TokenEndpoint {
            url: url.to_string(),
            ..endpoint()
        },
    };
    for (name, kind, origins) in [
        ("", CredentialKind::Bearer, vec![API]),
        (long.as_str(), CredentialKind::Bearer, vec![API]),
        ("orders", CredentialKind::Bearer, vec![]),
        ("orders", CredentialKind::Bearer, vec![ORDERS]),
        (
            "orders",
            CredentialKind::Bearer,
            vec!["ftp://api.example.com"],
        ),
        ("orders", header("Authorization"), vec![API]),
        ("orders", header("cookie"), vec![API]),
        ("orders", header("X Api Key"), vec![API]),
        (
            "orders",
            CredentialKind::Basic {
                user: "a:b".to_string(),
            },
            vec![API],
        ),
        (
            "orders",
            refresh_at("http://auth.example.com/token"),
            vec![API],
        ),
    ] {
        assert_eq!(
            OutboundCredential::new(name, kind.clone(), &origins),
            None,
            "{name} {kind:?} {origins:?}"
        );
    }
    let made = OutboundCredential::new(
        "orders",
        CredentialKind::Bearer,
        &[
            API,
            "https://api.example.com:8443/",
            "http://localhost:8000",
        ],
    )
    .expect("origins of a scheme, a host and a port");
    assert_eq!(made.name(), "orders");
}
