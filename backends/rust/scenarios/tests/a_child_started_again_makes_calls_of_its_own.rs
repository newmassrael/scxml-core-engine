// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The identity of a host-run invocation of a child session
// (docs/SCE_HOST_FEATURES.md, section 1, "Identity"; docs/adr/0150, D6), as a
// generated Rust machine runs it through the reference host: a child started a
// second time under the id its document gives it, and the child of that child,
// each asks the host for operations of its own, which the host does not take
// for the ones the first start asked for. The identity of a start never comes
// again, which is what lets what a host kept under it be deleted once the
// session is done with it (the amendment of 2026-12-27).

use std::sync::{Arc, Mutex};

use sce_rust_host_features::{
    serve, serve_under, ClockSource, ExchangePolicy, HttpRequest, HttpResponse, MemoryStore,
    ReferenceHost, ScriptedClock, Shared, Tenure, Transport, TransportFailure,
};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{Engine, SceClock, StatePolicy};
use sce_rust_scenarios::integration::static_datamodel::{
    static_child_calls_sm::{StaticChildCallsPersist, StaticChildCallsPolicy},
    static_child_exchange_sm::{StaticChildExchangePersist, StaticChildExchangePolicy},
};
use sce_rust_session_store::{
    ExchangeStore, OperationIdentity, SessionStore, Write, LATEST_MOMENT,
};
use serde_json::Value;

/// A server that takes every request, which it keeps.
struct Wire(Arc<Mutex<Vec<HttpRequest>>>);

impl Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        self.0.lock().expect("the requests").push(request.clone());
        Ok(Some(HttpResponse {
            status: 201,
            headers: Vec::new(),
            body: Vec::new(),
        }))
    }
}

/// A host that reaches the server `seen` keeps the requests of, and keeps those
/// it is to send again in `store`.
fn host(seen: &Arc<Mutex<Vec<HttpRequest>>>, store: &MemoryStore) -> Shared<Wire> {
    let mut reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Wire(Arc::clone(seen)),
    );
    reference.set_exchange_store(Arc::new(store.clone()));
    reference.set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));
    Arc::new(Mutex::new(reference))
}

/// Run the tree's due work: each level takes what the one below it sent.
fn settle<P: StatePolicy>(engine: &mut Engine<P>) {
    for _ in 0..8 {
        if P::NEEDS_EVENT_SCHEDULER {
            engine.tick();
        } else {
            engine.step();
        }
    }
}

/// The variables a saved state holds.
fn published(saved: &SavedState) -> Value {
    let state: Value = serde_json::from_str(&saved.to_json()).expect("a saved state is JSON");
    state["variables"].clone()
}

/// docs/adr/0150, D6: `worker` is started twice, and it and its own child
/// `carrier` each write once a start, so the host carries out four writes. Red
/// if a child's session id left the number of its start out
/// (`helpers::session_id`), or the identity of an invocation its session: the
/// host would answer both of the second round's writes as it answered the
/// first's, "written", and write nothing.
#[test]
fn the_second_start_of_a_child_writes_what_it_was_told_it_wrote() {
    let host = host(&Arc::default(), &MemoryStore::new());
    let mut engine = Engine::new(StaticChildCallsPolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    for data in [
        r#"{"key":"a","value":"b","expected_version":"0"}"#,
        r#"{"key":"c","value":"d","expected_version":"0"}"#,
    ] {
        engine.raise_external_by_name("host.kv.put_if.request", data);
        settle(&mut engine);
    }
    let variables = published(&engine.save_at(0).expect("saves"));
    assert_eq!(variables["rounds"], 2);
    assert_eq!(variables["kept"], 4);
    assert_eq!(variables["lost"], 0);
    let entries = host
        .lock()
        .expect("the host")
        .store_entries()
        .expect("the store in memory");
    let written: Vec<(&str, &str)> = entries
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        written,
        [("a", "b"), ("b", "a"), ("c", "d"), ("d", "c")],
        "each write answered as written is in the store"
    );
}

/// docs/adr/0150, D6, and the amendment of 2026-12-27: `worker` is started twice
/// and posts once a start, so the server is sent two bodies under two keys, and
/// each start keeps a request of its own, which the tenure of the session names
/// for deletion once the saved state runs neither. Red if a child's session id
/// left the number of its start out, or the identity of an invocation its
/// session: the host would find the first's kept request under the second's
/// identity and send that body again under its key. Red too if `serve_under`
/// keeps a request without telling the tenure, or leaves a start in hand that
/// was answered: the request would stay as long as the session.
#[test]
fn the_second_start_of_a_child_posts_its_own_body_under_a_key_of_its_own() {
    let seen: Arc<Mutex<Vec<HttpRequest>>> = Arc::default();
    let store = MemoryStore::new();
    let lease = store
        .acquire("orders-1", "p1", LATEST_MOMENT, 0)
        .expect("the session's lease");
    let tenure = Arc::new(Tenure::new("orders-1", lease.fence));
    let host = host(&seen, &store);
    let mut engine = Engine::new(StaticChildExchangePolicy::new());
    serve_under(&mut engine, &host, &tenure);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    for body in ["one pizza", "two pizzas"] {
        let request = serde_json::json!({
            "method": "", "url": "", "headers": "", "body": body, "retry_max": 0,
            "body_blob": {"handle": "", "size": 0, "sha256": "", "media_type": "", "name": ""},
            "form": "", "form_parts": "", "response_to_blob": false,
            "retry_initial_ms": 0, "retry_max_ms": 0, "retry_multiplier_milli": 0,
            "idempotent": true, "credential": "",
        });
        engine.raise_external_by_name("host.http.exchange.request", &request.to_string());
        settle(&mut engine);
    }
    let saved = engine.save_at(0).expect("saves");
    assert_eq!(
        published(&saved)["rounds"],
        2,
        "each start of the child ended"
    );
    let seen = seen.lock().expect("the requests");
    let bodies: Vec<&str> = seen.iter().map(|request| request.body.as_str()).collect();
    assert_eq!(bodies, ["one pizza", "two pizzas"]);
    let keys: Vec<&str> = seen
        .iter()
        .flat_map(|request| &request.headers)
        .filter(|(name, _)| name.eq_ignore_ascii_case("idempotency-key"))
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(keys.len(), 2, "every request carries a key");
    assert_ne!(keys[0], keys[1], "two operations are two keys");

    let kept = |store: &MemoryStore| {
        store
            .requests_after(None, 16)
            .expect("the kept requests are listed")
            .len()
    };
    assert_eq!(kept(&store), 2, "a request for each start");
    let over = tenure.over(|operation| match operation {
        OperationIdentity::Invocation(made) => {
            saved.runs_host_invoke(made.session, made.invoke, made.start)
        }
        OperationIdentity::Fact(made) => panic!("a call of no entry: {made:?}"),
    });
    assert_eq!(over.len(), 2, "neither start is run again: {over:?}");
    store
        .write(
            "orders-1",
            &Write {
                over: &over,
                ..Write::put(saved.to_json().as_bytes(), None, 0, lease.fence)
            },
        )
        .expect("the write that keeps the state");
    assert_eq!(kept(&store), 0);
}
