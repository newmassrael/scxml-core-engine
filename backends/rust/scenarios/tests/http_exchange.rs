// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `sce-host-http-exchange` (docs/SCE_HOST_FEATURES.md section 5; docs/adr/0150,
// D3 and D6) as a generated Rust machine runs it through the reference host:
// a session restored from a checkpoint taken before its exchange started, its
// data changed, starts the exchange again under the number it had, and the host
// sends the request it kept, under the key it sent it with, so a server that
// keeps the key writes once; and a machine that names a credential (D5) keeps
// none of its secrets in what it saves.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use sce_rust_host_features::{
    provision_credential, serve, ClockSource, CredentialKind, ExchangePolicy, ExchangeStore,
    HttpRequest, HttpResponse, MemoryStore, OutboundCredential, OutboundCredentialStore,
    ReferenceHost, ScriptedClock, Secret, Shared, TokenEndpoint, Transport, TransportFailure,
};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{Engine, SceClock, StatePolicy};
use sce_rust_scenarios::integration::static_datamodel::static_host_exchange_sm::{
    StaticHostExchangePersist, StaticHostExchangePolicy,
};
use serde_json::Value;

/// A server that applies each request once per idempotency key, and whose
/// next answer may be held, as a process that stops after it sent leaves it.
#[derive(Default)]
struct Server {
    seen: Vec<HttpRequest>,
    writes: u32,
    applied: BTreeMap<String, u16>,
    hold_next: bool,
}

/// The value of the idempotency key `request` carries, if it carries one.
fn key_of(request: &HttpRequest) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("idempotency-key"))
        .map(|(_, value)| value.clone())
}

struct Wire(Arc<Mutex<Server>>);

impl Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        let mut server = self.0.lock().expect("the server");
        server.seen.push(request.clone());
        let key = key_of(request);
        let status = match key.as_ref().and_then(|key| server.applied.get(key)) {
            Some(status) => *status,
            None => {
                server.writes += 1;
                if let Some(key) = key {
                    server.applied.insert(key, 201);
                }
                201
            }
        };
        if std::mem::take(&mut server.hold_next) {
            return Ok(None);
        }
        Ok(Some(HttpResponse {
            status,
            headers: Vec::new(),
            body: b"ordered".to_vec(),
        }))
    }
}

/// Run the machine's due work.
fn settle<P: StatePolicy>(engine: &mut Engine<P>) {
    if P::NEEDS_EVENT_SCHEDULER {
        for _ in 0..5 {
            engine.tick();
        }
    } else {
        engine.step();
    }
}

/// The variables a saved state holds.
fn published(saved: &SavedState) -> Value {
    let state: Value = serde_json::from_str(&saved.to_json()).expect("a saved state is JSON");
    state["variables"].clone()
}

/// The request the document makes: a keyed `POST` of `body`, sent again up
/// to three times.
fn order(body: &str) -> String {
    order_with(body, "")
}

/// [`order`], presenting the credential `credential`.
fn order_with(body: &str, credential: &str) -> String {
    serde_json::json!({
        "method": "POST",
        "url": "https://api.example.com/orders",
        "headers": "Content-Type: text/plain",
        "body": body,
        "body_blob": {"handle": "", "size": 0, "sha256": "", "media_type": "", "name": ""},
        "form": "",
        "form_parts": "",
        "response_to_blob": false,
        "retry_max": 3,
        "retry_initial_ms": 100,
        "retry_max_ms": 1000,
        "retry_multiplier_milli": 2000,
        "idempotent": true,
        "credential": credential,
    })
    .to_string()
}

/// docs/adr/0150, D6: a checkpoint taken before the exchange started is
/// restored after the first process sent the request and stopped; the
/// document orders again with other data, which takes the number the first
/// start had, and the host sends the request it kept under the key it sent it
/// with. The server writes once, and the machine reads the server's answer.
/// Red if the host sent the restored start's own body, or another key.
#[test]
fn a_restored_exchange_sends_the_request_it_kept_and_the_server_writes_once() {
    let server: Arc<Mutex<Server>> = Arc::default();
    let host: Shared<Wire> = Arc::new(Mutex::new(ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Wire(Arc::clone(&server)),
    )));
    host.lock()
        .expect("the host")
        .set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));

    let checkpoint = {
        let mut first = Engine::new(StaticHostExchangePolicy::new());
        serve(&mut first, &host);
        first.set_clock(SceClock::Manual(0));
        first.initialize().expect("the machine starts");
        settle(&mut first);
        let checkpoint = first.save_at(0).expect("saves");
        server.lock().expect("the server").hold_next = true;
        first.raise_external_by_name("host.http.exchange.request", &order("one pizza"));
        settle(&mut first);
        assert_eq!(server.lock().expect("the server").writes, 1);
        checkpoint
    };
    assert!(
        checkpoint.host_invokes.is_empty(),
        "the checkpoint was taken before the exchange started"
    );

    let mut second = Engine::<StaticHostExchangePolicy>::restore_with(
        StaticHostExchangePolicy::new(),
        &checkpoint,
        SceClock::Manual(0),
        0,
    )
    .expect("restores");
    serve(&mut second, &host);
    settle(&mut second);
    second.raise_external_by_name("host.http.exchange.request", &order("two pizzas"));
    settle(&mut second);
    let variables = published(&second.save_at(0).expect("saves"));
    assert_eq!(variables["outcome"], "done");
    assert_eq!(variables["status"], 201);
    assert_eq!(variables["attempts"], 1);
    assert_eq!(variables["response_body"], "ordered");

    let server = server.lock().expect("the server");
    assert_eq!(
        server.writes, 1,
        "the second request was answered from the record"
    );
    let [first, again] = server.seen.as_slice() else {
        panic!("two requests: {:?}", server.seen)
    };
    assert_eq!(first, again, "the same bytes under the same key");
    assert_eq!(
        again.body, "one pizza",
        "the kept request, not the restored data"
    );
    assert!(key_of(again).is_some());
}

/// The token endpoint of the credential the document names.
const TOKEN_URL: &str = "https://auth.example.com/token";

/// The secrets of the credential, each of which no record of the machine
/// holds: the client's, the refresh token the operator provisioned, and the
/// access token and the rotated refresh token the endpoint issues.
const SECRETS: [&str; 4] = [
    "client-secret-0001",
    "refresh-token-0001",
    "access-token-0001",
    "refresh-token-0002",
];

/// A token endpoint that issues one access token and rotates the refresh
/// token, and a server that takes every other request; each request kept.
struct Issuing(Arc<Mutex<Vec<HttpRequest>>>);

impl Transport for Issuing {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        self.0.lock().expect("the requests").push(request.clone());
        let body = if request.url == TOKEN_URL {
            serde_json::json!({
                "access_token": SECRETS[2],
                "token_type": "Bearer",
                "expires_in": 3600,
                "refresh_token": SECRETS[3],
            })
            .to_string()
        } else {
            "ordered".to_string()
        };
        Ok(Some(HttpResponse {
            status: 200,
            headers: vec![("Set-Cookie".to_string(), format!("session={}", SECRETS[2]))],
            body: body.into_bytes(),
        }))
    }
}

/// docs/adr/0150, D5: a machine names a credential, and the host presents it,
/// refreshed from its token endpoint; neither the machine's saved state, nor
/// the request the host kept for a restore, nor what the host records of the
/// start, holds a secret of it, the cookie the server set among them. Red if
/// the host wrote a credential's header into the request it keeps, or handed
/// the machine a `Set-Cookie`.
#[test]
fn no_saved_state_log_or_snapshot_holds_a_credential() {
    let requests: Arc<Mutex<Vec<HttpRequest>>> = Arc::default();
    let mut reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Issuing(Arc::clone(&requests)),
    );
    reference.set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));
    let credentials = Arc::new(MemoryStore::new());
    provision_credential(
        &*credentials,
        "orders",
        &Secret::new(SECRETS[0]),
        Some(&Secret::new(SECRETS[1])),
    )
    .expect("a provisioning");
    reference
        .set_outbound_credential_store(Arc::clone(&credentials) as Arc<dyn OutboundCredentialStore>);
    reference.set_outbound_credentials([OutboundCredential::new(
        "orders",
        CredentialKind::Refresh {
            endpoint: TokenEndpoint {
                url: TOKEN_URL.to_string(),
                client_id: "orders-client".to_string(),
                refresh_before_s: 300,
            },
        },
        &["https://api.example.com"],
    )
    .expect("a credential")]);
    let exchanges = Arc::new(MemoryStore::new());
    reference.set_exchange_store(Arc::clone(&exchanges) as Arc<dyn ExchangeStore>);
    let host: Shared<Issuing> = Arc::new(Mutex::new(reference));

    let mut engine = Engine::new(StaticHostExchangePolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    engine.raise_external_by_name(
        "host.http.exchange.request",
        &order_with("one pizza", "orders"),
    );
    settle(&mut engine);
    let saved = engine.save_at(0).expect("saves");
    let variables = published(&saved);
    assert_eq!(variables["outcome"], "done");
    assert_eq!(variables["status"], 200);

    let requests = requests.lock().expect("the requests");
    let [refresh, sent] = requests.as_slice() else {
        panic!("a refresh and the order: {} requests", requests.len())
    };
    assert_eq!(refresh.url, TOKEN_URL);
    assert!(
        sent.headers
            .iter()
            .any(|(name, value)| name == "Authorization"
                && value == &format!("Bearer {}", SECRETS[2]))
    );

    let snapshot = saved.to_json();
    let kept = exchanges
        .requests_after(None, 10)
        .expect("the kept requests");
    assert_eq!(kept.len(), 1);
    let starts = format!("{:?}", host.lock().expect("the host").take_starts());
    for secret in SECRETS {
        assert!(!snapshot.contains(secret), "the saved state holds {secret}");
        assert!(!starts.contains(secret), "a start holds {secret}");
        assert!(
            !kept[0]
                .1
                .request
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()),
            "the kept request holds {secret}"
        );
    }
}
