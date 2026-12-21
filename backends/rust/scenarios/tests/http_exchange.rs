// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `sce-host-http-exchange` (docs/SCE_HOST_FEATURES.md section 5; docs/adr/0150,
// D3 and D6) as a generated Rust machine runs it through the reference host:
// a session restored from a checkpoint taken before its exchange started, its
// data changed, starts the exchange again under the number it had, and the host
// sends the request it kept, under the key it sent it with, so a server that
// keeps the key writes once.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use sce_rust_host_features::{
    serve, ClockSource, ExchangePolicy, HttpRequest, HttpResponse, ReferenceHost, ScriptedClock,
    Shared, Transport, TransportFailure,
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
    serde_json::json!({
        "method": "POST",
        "url": "https://api.example.com/orders",
        "headers": "Content-Type: text/plain",
        "body": body,
        "retry_max": 3,
        "retry_initial_ms": 100,
        "retry_max_ms": 1000,
        "retry_multiplier_milli": 2000,
        "idempotent": true,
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
