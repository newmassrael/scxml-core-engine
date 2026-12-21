// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The standard host features (docs/SCE_HOST_FEATURES.md) as a generated Rust
// machine sees them through the reference host: every scenario of
// `tests/host_features/scenarios` replayed against the machine it names, with
// `sce_rust_host_features::ReferenceHost` registered as the invoker of every
// standard type.
//
// A scenario's `host` directives set what the host is like before a step; its
// `expect.host_invokes` and `expect.host_state` are what the host was asked and
// what it holds afterwards. The expected values are derived from the
// specification, not observed from the host.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use sce_rust_host_features::{
    cose, serve, AnswerSchema, AuditStreams, AuditVerdict, ClockSource, CoseKeys,
    ExhaustiveProvider, HttpRequest, HttpResponse, Invocation, KvStore, MemoryCredentials,
    MemoryStore, NamedBounds, OutcomeClass, Params, Personal, Reading, ReferenceHost,
    ScriptedAnswer, ScriptedClock, ScriptedProvider, ScriptedRandom, Shared, StreamPolicy,
    TokenStore, Transport, TransportFailure, TrustedKey, Zone,
};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{Engine, HostInvokeEvent, SceClock, StatePolicy, TransitionTaken};
use sce_rust_scenarios::integration::static_datamodel::{
    static_host_clock_sm::{StaticHostClockPersist, StaticHostClockPolicy},
    static_host_cose_sm::{StaticHostCosePersist, StaticHostCosePolicy},
    static_host_http_sm::{StaticHostHttpPersist, StaticHostHttpPolicy},
    static_host_kv_sm::{StaticHostKvPersist, StaticHostKvPolicy},
    static_host_model_sm::{StaticHostModelPersist, StaticHostModelPolicy, ANSWER_SCHEMAS},
    static_host_notify_sm::{StaticHostNotifyPersist, StaticHostNotifyPolicy},
    static_model_harness_sm::{
        StaticModelHarnessPersist, StaticModelHarnessPolicy, StaticModelHarnessState,
        StaticModelHarnessTransition, ANSWER_SCHEMAS as HARNESS_ANSWER_SCHEMAS,
    },
};
use sce_rust_session_store::SqliteStore;
use serde_json::{json, Map, Value};

fn scenario(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/host_features/scenarios")
        .join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).expect("the scenario file is readable");
    sce_rust_scenarios::scenario_value(&text)
}

/// What a scenario says the transport answers, and what it was given.
#[derive(Default)]
struct Script {
    answer: Option<Result<Option<HttpResponse>, TransportFailure>>,
    log: Vec<HttpRequest>,
}

struct Scripted(Arc<Mutex<Script>>);

impl Transport for Scripted {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        let mut script = self.0.lock().expect("the script is not left mid-update");
        script.log.push(request.clone());
        script
            .answer
            .clone()
            .unwrap_or(Err(TransportFailure::Network))
    }
}

fn pairs(value: &Value) -> Vec<(String, String)> {
    value
        .as_array()
        .expect("headers are a list of pairs")
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().expect("a name").to_string(),
                pair[1].as_str().expect("a value").to_string(),
            )
        })
        .collect()
}

/// The answer an `http` directive describes.
fn answer(directive: &Value) -> Result<Option<HttpResponse>, TransportFailure> {
    if directive.get("hold").and_then(Value::as_bool) == Some(true) {
        return Ok(None);
    }
    if directive.get("fail").is_some() {
        return Err(TransportFailure::Network);
    }
    let body = if let Some(text) = directive.get("body").and_then(Value::as_str) {
        text.as_bytes().to_vec()
    } else if let Some(hex) = directive.get("body_hex").and_then(Value::as_str) {
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
            .collect()
    } else if let Some(repeat) = directive.get("body_repeat") {
        repeat[0]
            .as_str()
            .expect("a text")
            .repeat(repeat[1].as_u64().expect("a count") as usize)
            .into_bytes()
    } else {
        Vec::new()
    };
    Ok(Some(HttpResponse {
        status: directive["status"].as_u64().expect("a status") as u16,
        headers: pairs(&directive["headers"]),
        body,
    }))
}

type Clock = Arc<Mutex<ScriptedClock>>;

/// The text a `model` answer gives: `text`, or `text_repeat` as a text and a
/// count.
fn answer_text(answer: &Value) -> String {
    if let Some(text) = answer.get("text").and_then(Value::as_str) {
        return text.to_string();
    }
    let repeat = &answer["text_repeat"];
    repeat[0]
        .as_str()
        .expect("a text")
        .repeat(repeat[1].as_u64().expect("a count") as usize)
}

/// Apply a `model` directive to the scripted provider: each member it names.
fn script_model(provider: &mut ScriptedProvider, directive: &Value) {
    if let Some(answers) = directive.get("answers").and_then(Value::as_array) {
        provider.answers = answers
            .iter()
            .map(|answer| ScriptedAnswer {
                text: answer_text(answer),
                finish: answer
                    .get("finish")
                    .and_then(Value::as_str)
                    .unwrap_or("stop")
                    .to_string(),
            })
            .collect();
    }
    if let Some(constrained) = directive.get("constrained").and_then(Value::as_bool) {
        provider.constrained = constrained;
    }
    if let Some(name) = directive.get("name").and_then(Value::as_str) {
        provider.name = name.to_string();
    }
    if let Some(context) = directive.get("context").and_then(Value::as_u64) {
        provider.context = context;
    }
    if let Some(hold) = directive.get("hold").and_then(Value::as_bool) {
        provider.hold = hold;
    }
}

/// A key a `cose_keys` directive writes: 32 bytes in hexadecimal.
fn key_of(hex: &Value) -> [u8; 32] {
    bytes_of_hex(hex).try_into().expect("a key is 32 bytes")
}

/// The bytes a directive writes in hexadecimal.
fn bytes_of_hex(hex: &Value) -> Vec<u8> {
    let hex = hex.as_str().expect("hexadecimal text");
    assert_eq!(hex.len() % 2, 0, "{hex} is not hex");
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// The keys a `cose_keys` directive gives the host: `sign` (key id to an Ed25519
/// seed), `aead` (key id to a ChaCha20/Poly1305 key), `mac` (key id to an
/// HMAC-SHA-256 key of any length) and `trust` (a set's name to the ids of the
/// signing keys whose public keys it holds), a table it does not name empty.
fn cose_keys(directive: &Value) -> CoseKeys {
    for member in directive
        .as_object()
        .expect("cose_keys is an object")
        .keys()
    {
        assert!(
            ["sign", "aead", "mac", "trust"].contains(&member.as_str()),
            "`{member}` is not a table of `cose_keys`"
        );
    }
    let mac = directive
        .get("mac")
        .and_then(Value::as_object)
        .map(|keys| {
            keys.iter()
                .map(|(id, hex)| (id.clone(), bytes_of_hex(hex)))
                .collect()
        })
        .unwrap_or_default();
    let table = |name: &str| -> Vec<(String, [u8; 32])> {
        directive
            .get(name)
            .and_then(Value::as_object)
            .map(|keys| {
                keys.iter()
                    .map(|(id, hex)| (id.clone(), key_of(hex)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let signing: std::collections::BTreeMap<String, [u8; 32]> = table("sign").into_iter().collect();
    let trust = directive
        .get("trust")
        .and_then(Value::as_object)
        .map(|sets| {
            sets.iter()
                .map(|(set, ids)| {
                    let signers = ids
                        .as_array()
                        .expect("a trust set lists key ids")
                        .iter()
                        .map(|id| {
                            let id = id.as_str().expect("a key id");
                            let seed = signing.get(id).unwrap_or_else(|| {
                                panic!("`{id}` is no signing key of the directive")
                            });
                            TrustedKey {
                                id: id.to_string(),
                                public_key: cose::public_key_of(seed),
                            }
                        })
                        .collect();
                    (set.clone(), signers)
                })
                .collect()
        })
        .unwrap_or_default();
    CoseKeys {
        symmetric: table("aead").into_iter().collect(),
        mac,
        trust,
        signing,
    }
}

/// The request fields a scenario writes as numbers; every other is text.
const INTEGER_FIELDS: [&str; 5] = [
    "at_ms",
    "length",
    "max_tokens",
    "temperature_milli",
    "ttl_s",
];

struct Rig {
    host: Shared<Scripted>,
    clock: Clock,
    script: Arc<Mutex<Script>>,
    model: Arc<Mutex<ScriptedProvider>>,
    /// The host's random source: the bytes a `random` directive queues, then
    /// the operating system's.
    random: Arc<Mutex<ScriptedRandom>>,
    /// The host's credential store, which `host_state.credentials` reads.
    credentials: MemoryCredentials,
}

/// The `credentials` member of `host_state`: each name the host issued a token
/// for, to its tokens as `{issued_ms, expires_ms, revoked}`, in the order of
/// those three. A token's digest depends on the session's id, which differs by
/// lane, so a token is named by what the store keeps beside it.
fn credential_state(store: &MemoryCredentials) -> Value {
    let mut by_name: std::collections::BTreeMap<String, Vec<(u64, u64, bool)>> =
        std::collections::BTreeMap::new();
    for row in store.tokens().expect("the credential store in memory") {
        by_name
            .entry(row.name)
            .or_default()
            .push((row.issued_ms, row.expires_ms, row.revoked));
    }
    Value::Object(
        by_name
            .into_iter()
            .map(|(name, mut tokens)| {
                tokens.sort_unstable();
                let list = tokens
                    .into_iter()
                    .map(|(issued_ms, expires_ms, revoked)| {
                        json!({
                            "issued_ms": issued_ms,
                            "expires_ms": expires_ms,
                            "revoked": revoked,
                        })
                    })
                    .collect();
                (name, Value::Array(list))
            })
            .collect(),
    )
}

/// The streams an `audit` directive keeps: `streams`, each a name to its
/// `checkpoint_every`, its `retain_days` and, optionally, `personal`
/// (`pseudonymised`, or `clear`), replacing those kept before.
fn audit_streams(directive: &Value) -> AuditStreams {
    directive["streams"]
        .as_object()
        .expect("an audit directive names its streams")
        .iter()
        .map(|(name, policy)| {
            let personal = match policy.get("personal").and_then(Value::as_str) {
                None | Some("pseudonymised") => Personal::Pseudonymised,
                Some("clear") => Personal::Clear,
                Some(other) => panic!("`{other}` is no way a stream writes a personal value"),
            };
            (
                name.clone(),
                StreamPolicy {
                    checkpoint_every: policy["checkpoint_every"].as_u64().expect("a count"),
                    retain_days: policy["retain_days"].as_u64().expect("a count") as u32,
                    personal,
                },
            )
        })
        .collect()
}

/// The `audit` member of `host_state`, for each stream `wanted` names: its rows
/// as `{sequence, at_ms, entry}`, the sequences of its checkpoints, and whether
/// a reader verifies it under the host's audit key (docs/SCE_HOST_FEATURES.md
/// section 15). A stream with no checkpoint verifies under any key.
fn audit_state(host: &ReferenceHost<Scripted>, wanted: &Value) -> Value {
    let store = host.audit_store();
    Value::Object(
        wanted
            .as_object()
            .expect("the audit state names its streams")
            .keys()
            .map(|stream| {
                let rows: Vec<Value> = store
                    .audit_rows(stream, 0, usize::MAX)
                    .expect("the rows of the log")
                    .into_iter()
                    .map(|row| {
                        json!({
                            "sequence": row.sequence,
                            "at_ms": row.at_ms,
                            "entry": String::from_utf8(row.entry).expect("an entry is text"),
                        })
                    })
                    .collect();
                let checkpoints: Vec<u64> = store
                    .audit_checkpoints(stream)
                    .expect("the checkpoints of the log")
                    .iter()
                    .map(|checkpoint| checkpoint.sequence)
                    .collect();
                let verified = matches!(
                    host.audit_verify(stream).expect("a reading"),
                    AuditVerdict::Verified { .. }
                );
                (
                    stream.clone(),
                    json!({ "rows": rows, "checkpoints": checkpoints, "verified": verified }),
                )
            })
            .collect(),
    )
}

impl Rig {
    fn directives(&self, directives: &Value) {
        let mut host = self.host.lock().expect("the host is not left mid-update");
        for (name, value) in directives
            .as_object()
            .expect("host directives are an object")
        {
            match name.as_str() {
                "clock" => {
                    let mut clock = self.clock.lock().expect("the clock");
                    let mut reading = clock.reading.unwrap_or(Reading {
                        utc_ms: 0,
                        monotonic_ms: 0,
                    });
                    let mut zone = clock.zone.clone().unwrap_or(Zone {
                        id: String::new(),
                        utc_offset_s: 0,
                    });
                    if let Some(n) = value.get("utc_ms").and_then(Value::as_i64) {
                        reading.utc_ms = n;
                    }
                    if let Some(n) = value.get("monotonic_ms").and_then(Value::as_i64) {
                        reading.monotonic_ms = n;
                    }
                    if let Some(id) = value.get("zone_id").and_then(Value::as_str) {
                        zone.id = id.to_string();
                    }
                    if let Some(n) = value.get("utc_offset_s").and_then(Value::as_i64) {
                        zone.utc_offset_s = n as i32;
                    }
                    clock.reading = Some(reading);
                    clock.zone = Some(zone);
                }
                "permission" => host.set_permission(value.as_str().expect("a state")),
                "user_decision" => host.set_user_decision(value.as_str().expect("a decision")),
                "quota" => host.set_quota(value.as_u64().expect("a count") as usize),
                "fail" => host.set_faults(
                    value
                        .as_object()
                        .expect("failures are an object")
                        .iter()
                        .map(|(operation, code)| {
                            (
                                operation.clone(),
                                code.as_str().expect("a code").to_string(),
                            )
                        })
                        .collect(),
                ),
                "http" => self.script.lock().expect("the script").answer = Some(answer(value)),
                "model" => script_model(&mut self.model.lock().expect("the provider"), value),
                "cose_keys" => host
                    .set_cose_keys(cose_keys(value))
                    .expect("a scenario configures no id of a generated or derived key"),
                "random" => self
                    .random
                    .lock()
                    .expect("the random source")
                    .set(&bytes_of_hex(value)),
                "audit" => host.set_audit_streams(audit_streams(value)),
                other => panic!("`{other}` is not a host directive"),
            }
        }
    }

    /// What the host was started with since the last step, as a scenario writes
    /// it: the request as its record, the integer fields as numbers.
    fn starts(&self) -> Value {
        let starts = self.host.lock().expect("the host").take_starts();
        Value::Array(
            starts
                .into_iter()
                .map(|start| {
                    let mut request = Map::new();
                    for (name, text) in start.params {
                        let value = if INTEGER_FIELDS.contains(&name.as_str()) {
                            json!(text.parse::<i64>().expect("digits"))
                        } else {
                            Value::String(text)
                        };
                        request.insert(name, value);
                    }
                    json!({ "type": start.operation, "id": start.id, "request": request })
                })
                .collect(),
        )
    }

    fn host_state(&self, wanted: &Value) -> Value {
        let host = self.host.lock().expect("the host");
        let mut state = Map::new();
        for name in wanted.as_object().expect("host_state is an object").keys() {
            let value = match name.as_str() {
                "store" => Value::Object(
                    host.store_entries()
                        .expect("the host's key-value store lists its values")
                        .into_iter()
                        .map(|(key, value)| (key, Value::String(value)))
                        .collect(),
                ),
                "waiting" => json!(host.waiting()),
                "shown" => json!(host.shown()),
                "cancelled" => json!(host.cancelled()),
                "http" => Value::Array(
                    self.script
                        .lock()
                        .expect("the script")
                        .log
                        .iter()
                        .map(|r| {
                            json!({
                                "method": r.method,
                                "url": r.url,
                                "headers": r.headers.iter()
                                    .map(|(n, v)| json!({ "name": n, "value": v }))
                                    .collect::<Vec<_>>(),
                                "body": r.body,
                            })
                        })
                        .collect(),
                ),
                "credentials" => credential_state(&self.credentials),
                "audit" => audit_state(&host, &wanted["audit"]),
                other => panic!("`{other}` is not host state"),
            };
            state.insert(name.clone(), value);
        }
        Value::Object(state)
    }
}

const SETTLE_TICKS: usize = 5;

fn settle<P: StatePolicy>(engine: &mut Engine<P>) {
    if P::NEEDS_EVENT_SCHEDULER {
        for _ in 0..SETTLE_TICKS {
            engine.tick();
        }
    } else {
        engine.step();
    }
}

fn holds(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::String(text), Value::Number(n)) => {
            (n.is_i64() || n.is_u64()) && *text == n.to_string()
        }
        _ => got == want,
    }
}

/// The machine a saved state restores, built as the test built the first one:
/// what a step that `restore`s drives on.
type Restorer<'a, P> = &'a dyn Fn(&SavedState) -> Engine<P>;

/// Replay the scenario of `machine`'s own name against it.
fn replay<P: StatePolicy>(
    engine: Engine<P>,
    save: impl Fn(&Engine<P>) -> SavedState,
    restore: Option<Restorer<'_, P>>,
    machine: &str,
    answer_schemas: &[AnswerSchema],
) {
    replay_scenario(
        engine,
        save,
        restore,
        machine,
        machine,
        answer_schemas,
        Arc::new(MemoryStore::new()),
    );
}

/// Replay the scenario `stem` against `machine`, the machine the scenario names: a
/// machine whose run ends has one scenario a run (the reference harness's cases).
/// The host keeps its key-value store in `kv`.
///
/// A step that restores (`restore`) saves the machine, discards it and drives on
/// the one `restore` makes of the saved text, served by the same host, after the
/// step's directives and before its time and event: the host and its transport
/// stand for what a process that stops finds again when it starts (its server,
/// its store, its clock), and the restore starts each invocation that was running
/// again with `restarted` set (SCE Accepted Subset §2.15). A replay given no
/// `restore` fails a step that restores.
fn replay_scenario<P: StatePolicy>(
    mut engine: Engine<P>,
    save: impl Fn(&Engine<P>) -> SavedState,
    restore: Option<Restorer<'_, P>>,
    stem: &str,
    machine: &str,
    answer_schemas: &[AnswerSchema],
    kv: Arc<dyn KvStore>,
) {
    let scenario = scenario(stem);
    assert_eq!(
        scenario["machine"], machine,
        "the scenario {stem} names its machine"
    );
    let clock: Clock = Arc::new(Mutex::new(ScriptedClock::new()));
    let script = Arc::new(Mutex::new(Script::default()));
    let model = Arc::new(Mutex::new(ScriptedProvider::default()));
    let random = Arc::new(Mutex::new(ScriptedRandom::new()));
    let credentials = MemoryCredentials::new();
    let mut reference = ReferenceHost::with_kv_store(
        Box::new(Arc::clone(&clock)) as Box<dyn ClockSource + Send>,
        Scripted(Arc::clone(&script)),
        kv,
    );
    reference.set_answer_schemas(answer_schemas);
    reference.set_model_provider(Box::new(Arc::clone(&model)));
    reference.set_random_source(Box::new(Arc::clone(&random)));
    reference.set_credentials(Arc::new(credentials.clone()));
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    serve(&mut engine, &host);
    let rig = Rig {
        host,
        clock,
        script,
        model,
        random,
        credentials,
    };
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    let steps = scenario["steps"].as_array().expect("steps");
    assert!(!steps.is_empty(), "a scenario with no steps judges nothing");
    for (n, step) in steps.iter().enumerate() {
        let note = step.get("note").and_then(Value::as_str).unwrap_or("");
        if let Some(directives) = step.get("host") {
            rig.directives(directives);
        }
        if step.get("restore").and_then(Value::as_bool) == Some(true) {
            let restore = restore.unwrap_or_else(|| {
                panic!("{stem} step {n} ({note}): the step restores, and this replay was given no restorer")
            });
            let text = save(&engine).to_json();
            let saved = SavedState::from_json(&text).unwrap_or_else(|refusal| {
                panic!("{stem} step {n}: the saved text reads back: {refusal}")
            });
            engine = restore(&saved);
            serve(&mut engine, &rig.host);
            settle(&mut engine);
        }
        if let Some(us) = sce_rust_scenarios::step_wait_us(step, &format!("{stem} step {n}")) {
            engine.advance_time_us(us);
            settle(&mut engine);
        }
        if let Some(event) = step.get("event").and_then(Value::as_str) {
            assert!(
                P::resolve_event_by_name(event).is_some(),
                "{stem} step {n}: the machine's events do not match `{event}`"
            );
            let data = step.get("data").map(Value::to_string).unwrap_or_default();
            engine.raise_external_by_name(event, &data);
            settle(&mut engine);
        }
        let expect = &step["expect"];
        let started = rig.starts();
        if let Some(want) = expect.get("host_invokes") {
            assert_eq!(
                &started, want,
                "{stem} step {n} ({note}): what the host was asked"
            );
        }
        if let Some(want) = expect.get("host_state") {
            assert_eq!(
                &rig.host_state(want),
                want,
                "{stem} step {n} ({note}): what the host holds"
            );
        }
        let saved: Value =
            serde_json::from_str(&save(&engine).to_json()).expect("a saved state is JSON");
        if let Some(state) = expect.get("state") {
            assert_eq!(
                &saved["current"], state,
                "{stem} step {n} ({note}): the current state"
            );
        }
        if let Some(variables) = expect.get("variables").and_then(Value::as_object) {
            for (name, want) in variables {
                let got = &saved["variables"][name];
                assert!(
                    holds(got, want),
                    "{stem} step {n} ({note}): variable `{name}` is {got}, not {want}"
                );
            }
        }
    }
}

#[test]
fn a_machine_asks_the_key_value_store_of_its_host() {
    replay(
        Engine::new(StaticHostKvPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_kv",
        &[],
    );
}

/// The variables `saved` holds, by name, as it writes them.
fn published(saved: &SavedState) -> Value {
    let state: Value = serde_json::from_str(&saved.to_json()).expect("a saved state is JSON");
    state["variables"].clone()
}

/// docs/adr/0107, D4: a put-if the host carried out, saved before its answer
/// was taken, is started again by the restore under the identity it had, and
/// the host answers it with the first result rather than judging the store a
/// second time; a start the document makes afterwards takes the next number
/// and is an operation of its own.
#[test]
fn a_restored_put_if_is_answered_with_the_first_result_of_its_invocation() {
    let reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Scripted(Arc::default()),
    );
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));

    // The first process: the host writes, and its answer is lost with the
    // process before the machine takes it.
    let mut first = Engine::new(StaticHostKvPolicy::new());
    serve(&mut first, &host);
    let carried_out = Arc::clone(&host);
    first.register_invoker("sce-host-kv-put-if", move |event| {
        if let HostInvokeEvent::Start(request) = event {
            let params: Params = request
                .params
                .iter()
                .filter_map(|(name, values)| Some((name.clone(), values.first()?.clone())))
                .collect();
            // docs/adr/0150, D6: under the identity `serve` names it by, its
            // root's incarnation among it, which the restore keeps.
            let invocation = Invocation {
                incarnation: request.incarnation,
                ..Invocation::new(&request.session_id, &request.invoke_id, request.start)
            };
            carried_out
                .lock()
                .expect("the host")
                .start("sce-host-kv-put-if", &invocation, &params);
        }
        None
    });
    first.set_clock(SceClock::Manual(0));
    first.initialize().expect("the machine starts");
    settle(&mut first);
    first.raise_external_by_name(
        "host.kv.put_if.request",
        r#"{"key":"k","value":"a","expected_version":"0"}"#,
    );
    settle(&mut first);
    let saved = first.save_at(0).expect("saves");
    let [running] = saved.host_invokes.as_slice() else {
        panic!("the put-if is running: {:?}", saved.host_invokes)
    };
    assert_eq!((running.invoke_id.as_str(), running.start), ("putif", 1));
    assert!(
        saved.incarnation.is_some(),
        "the root drew an incarnation with its id, which the saved state holds"
    );
    assert_eq!(
        host.lock()
            .expect("the host")
            .store_entries()
            .expect("the store answers"),
        [("k".to_string(), "a".to_string())],
        "the host wrote once"
    );
    drop(first);

    // The second process: the restore starts it again, and the host answers it
    // as it answered the first time, where the store alone would now answer
    // `written` false at version 1.
    let mut second = Engine::<StaticHostKvPolicy>::restore_with(
        StaticHostKvPolicy::new(),
        &saved,
        SceClock::Manual(0),
        0,
    )
    .expect("restores");
    serve(&mut second, &host);
    settle(&mut second);
    let variables = published(&second.save_at(0).expect("saves"));
    assert_eq!(variables["outcome"], "done");
    assert_eq!(variables["written"], true, "the first result");
    assert_eq!(variables["put_version"], "1");
    assert_eq!(
        host.lock()
            .expect("the host")
            .store_entries()
            .expect("the store answers"),
        [("k".to_string(), "a".to_string())],
        "nothing written twice"
    );

    // A start the document makes now is the second start of `putif`.
    second.raise_external_by_name(
        "host.kv.put_if.request",
        r#"{"key":"k","value":"b","expected_version":"0"}"#,
    );
    settle(&mut second);
    let variables = published(&second.save_at(0).expect("saves"));
    assert_eq!(
        variables["written"], false,
        "judged against the store as it is"
    );
    assert_eq!(variables["put_version"], "1");
    let starts = host.lock().expect("the host").take_starts();
    let numbers: Vec<(&str, u64)> = starts
        .iter()
        .map(|start| (start.id.as_str(), start.start))
        .collect();
    assert_eq!(numbers, [("putif", 1), ("putif", 1), ("putif", 2)]);
    assert!(starts
        .iter()
        .all(|start| start.session_id == saved.session_id));
}

/// A directory of its own for a test's database, removed with everything in
/// it when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce-host-features-{name}-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }

    /// The store in the directory's database file, opened as a process that
    /// starts opens it.
    fn store(&self) -> Arc<SqliteStore> {
        Arc::new(SqliteStore::open(self.0.join("host.db")).expect("opening the store"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// docs/adr/0109, D13: section 3's scenario replayed against a host whose
/// key-value store is the session store's SQLite file: the durable reference
/// store answers as the store in memory does, versions included.
#[test]
fn a_machine_asks_the_durable_key_value_store_of_its_host() {
    let scratch = Scratch::new("kv-scenario");
    replay_scenario(
        Engine::new(StaticHostKvPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_kv",
        "static_host_kv",
        &[],
        scratch.store(),
    );
}

/// docs/adr/0109, D13: a put-if whose process stopped after the host wrote and
/// before the machine took the answer is started again by the restore under
/// its identity, and a host of the next process, built on the same durable
/// store, answers it with the first result and writes nothing; a start the
/// document makes afterwards is judged against the store as it is.
#[test]
fn a_put_if_stopped_before_its_completion_is_answered_with_its_first_result_after_a_restart() {
    let scratch = Scratch::new("kv-restart");

    // The first process: its host writes, and the process goes before the
    // machine takes the answer.
    let saved = {
        let host: Shared<Scripted> = Arc::new(Mutex::new(ReferenceHost::with_kv_store(
            Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
            Scripted(Arc::default()),
            scratch.store(),
        )));
        let mut first = Engine::new(StaticHostKvPolicy::new());
        serve(&mut first, &host);
        let carried_out = Arc::clone(&host);
        first.register_invoker("sce-host-kv-put-if", move |event| {
            if let HostInvokeEvent::Start(request) = event {
                let params: Params = request
                    .params
                    .iter()
                    .filter_map(|(name, values)| Some((name.clone(), values.first()?.clone())))
                    .collect();
                // docs/adr/0150, D6: under the identity `serve` names it by,
                // its root's incarnation among it, which the restore keeps.
                let invocation = Invocation {
                    incarnation: request.incarnation,
                    ..Invocation::new(&request.session_id, &request.invoke_id, request.start)
                };
                carried_out.lock().expect("the host").start(
                    "sce-host-kv-put-if",
                    &invocation,
                    &params,
                );
            }
            None
        });
        first.set_clock(SceClock::Manual(0));
        first.initialize().expect("the machine starts");
        settle(&mut first);
        first.raise_external_by_name(
            "host.kv.put_if.request",
            r#"{"key":"k","value":"a","expected_version":"0"}"#,
        );
        settle(&mut first);
        first.save_at(0).expect("saves")
    };
    let [running] = saved.host_invokes.as_slice() else {
        panic!("the put-if is running: {:?}", saved.host_invokes)
    };
    assert_eq!((running.invoke_id.as_str(), running.start), ("putif", 1));

    // The second process: a host of its own on the store the first one wrote.
    let host: Shared<Scripted> = Arc::new(Mutex::new(ReferenceHost::with_kv_store(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Scripted(Arc::default()),
        scratch.store(),
    )));
    assert_eq!(
        host.lock()
            .expect("the host")
            .store_entries()
            .expect("the durable store"),
        [("k".to_string(), "a".to_string())],
        "the first process wrote once"
    );
    let mut second = Engine::<StaticHostKvPolicy>::restore_with(
        StaticHostKvPolicy::new(),
        &saved,
        SceClock::Manual(0),
        0,
    )
    .expect("restores");
    serve(&mut second, &host);
    settle(&mut second);
    let variables = published(&second.save_at(0).expect("saves"));
    assert_eq!(variables["outcome"], "done");
    assert_eq!(
        variables["written"], true,
        "the first result, kept by the store with the write"
    );
    assert_eq!(variables["put_version"], "1");
    assert_eq!(
        host.lock()
            .expect("the host")
            .store_entries()
            .expect("the durable store"),
        [("k".to_string(), "a".to_string())],
        "nothing written twice"
    );

    second.raise_external_by_name(
        "host.kv.put_if.request",
        r#"{"key":"k","value":"b","expected_version":"0"}"#,
    );
    settle(&mut second);
    let variables = published(&second.save_at(0).expect("saves"));
    assert_eq!(
        variables["written"], false,
        "the next start is judged against the store as it is"
    );
    assert_eq!(variables["put_version"], "1");
}

#[test]
fn a_machine_reads_the_clock_of_its_host() {
    replay(
        Engine::new(StaticHostClockPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_clock",
        &[],
    );
}

#[test]
fn a_machine_posts_notifications_through_its_host() {
    replay(
        Engine::new(StaticHostNotifyPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_notify",
        &[],
    );
}

#[test]
fn a_machine_makes_an_http_exchange_through_its_host() {
    replay(
        Engine::new(StaticHostHttpPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        Some(&|saved: &SavedState| {
            Engine::<StaticHostHttpPolicy>::restore_with(
                StaticHostHttpPolicy::new(),
                saved,
                SceClock::Manual(0),
                0,
            )
            .expect("restores")
        }),
        "static_host_http",
        &[],
    );
}

#[test]
fn a_machine_asks_its_host_for_a_text_under_an_answer_schema() {
    replay(
        Engine::new(StaticHostModelPolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_model",
        ANSWER_SCHEMAS,
    );
}

#[test]
fn a_machine_signs_verifies_seals_and_opens_through_its_host() {
    replay(
        Engine::new(StaticHostCosePolicy::new()),
        |engine| engine.save_at(0).expect("saves"),
        None,
        "static_host_cose",
        &[],
    );
}

/// Raise `event` with `data` on `engine`, run it to completion, and answer what
/// the machine publishes afterwards.
/// `save` is the machine's own saving, as [`replay`] is handed one, since the
/// engine saves only a machine whose policy can.
fn told<P: StatePolicy>(
    engine: &mut Engine<P>,
    save: impl Fn(&Engine<P>) -> SavedState,
    event: &str,
    data: &Value,
) -> Value {
    assert!(
        P::resolve_event_by_name(event).is_some(),
        "the machine's events do not match `{event}`"
    );
    engine.raise_external_by_name(event, &data.to_string());
    settle(engine);
    published(&save(engine))
}

/// docs/adr/0183: a statechart keeps a person's password as the hash its host
/// makes of it, and later asks its host whether an attempt is that password.
/// The host computes and compares; the machine holds the password only until
/// the request it hands it to has started, and keeps the PHC string.
#[test]
fn a_machine_hashes_a_password_and_later_verifies_an_attempt_against_it() {
    use sce_rust_host_features::password::{Cost, PasswordPolicy, PASSWORD_HASH};
    use sce_rust_host_features::Begun;
    use sce_rust_scenarios::integration::static_datamodel::static_host_password_sm::{
        StaticHostPasswordPersist as _, StaticHostPasswordPolicy,
    };
    // Costs Argon2id computes in a moment, so the case judges the machine and
    // its host rather than the hash, which `sce-rust-crypto` holds to its known
    // answers.
    const MADE: Cost = Cost {
        memory_kib: 256,
        passes: 2,
        lanes: 1,
    };
    const RAISED: Cost = Cost {
        memory_kib: 512,
        ..MADE
    };
    // One hash or verification at a time, so a held one fills the bound.
    let policy = |cost| PasswordPolicy::new(cost, Cost::CEILING, 1).expect("a policy it computes");
    let random = Arc::new(Mutex::new(ScriptedRandom::new()));
    random.lock().expect("the random source").set(&[0x11; 16]);
    let mut reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Scripted(Arc::default()),
    );
    reference.set_random_source(Box::new(Arc::clone(&random)));
    reference.set_password_policy(policy(MADE));
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    let mut engine = Engine::new(StaticHostPasswordPolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    // A closure that captures nothing, so each call takes a copy of it.
    let save = |engine: &Engine<StaticHostPasswordPolicy>| engine.save_at(0).expect("saves");
    let right = json!({ "password": "correct horse battery staple" });
    let wrong = json!({ "password": "correct horse battery stapler" });

    // A person the machine keeps no hash of: the host verifies against the
    // empty hash, which costs a verification and is not valid.
    let unknown = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(unknown["outcome"], "done", "{unknown}");
    assert_eq!(unknown["valid"], false, "{unknown}");
    assert_eq!(unknown["rehash"], false, "{unknown}");

    // The password is hashed under the salt the host drew, at its cost, and
    // the machine keeps the PHC string and not the password.
    let set = told(&mut engine, save, "host.password.hash.request", &right);
    assert_eq!(set["outcome"], "done", "{set}");
    let kept = set["account"]["hash"]
        .as_str()
        .expect("the hash is text")
        .to_string();
    assert!(
        kept.starts_with("$argon2id$v=19$m=256,t=2,p=1$EREREREREREREREREREREQ$"),
        "{kept}"
    );
    assert_eq!(
        set["given"]["password"], "",
        "the password is cleared: {set}"
    );
    let starts = host.lock().expect("the host").take_starts();
    assert_eq!(starts.len(), 2, "the two starts so far");
    assert!(
        starts
            .iter()
            .all(|start| start.params["password"] == "sce-secret"),
        "a start records no password"
    );

    // The right attempt is valid, a wrong one is not, and neither stays.
    let valid = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(valid["outcome"], "done", "{valid}");
    assert_eq!(valid["valid"], true, "{valid}");
    assert_eq!(valid["rehash"], false, "{valid}");
    assert_eq!(valid["attempt"]["password"], "", "the attempt is cleared");
    let invalid = told(&mut engine, save, "password.attempt", &wrong);
    assert_eq!(invalid["outcome"], "done", "{invalid}");
    assert_eq!(invalid["valid"], false, "{invalid}");

    // The host's cost moved: the right attempt is valid and its hash is to be
    // made again, which the machine does by hashing the password once more.
    host.lock()
        .expect("the host")
        .set_password_policy(policy(RAISED));
    let moved = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(moved["valid"], true, "{moved}");
    assert_eq!(moved["rehash"], true, "{moved}");
    let again = told(&mut engine, save, "host.password.hash.request", &right);
    assert_eq!(again["outcome"], "done", "{again}");
    assert!(
        again["account"]["hash"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("$argon2id$v=19$m=512,t=2,p=1$")),
        "{again}"
    );
    let current = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(current["valid"], true, "{current}");
    assert_eq!(current["rehash"], false, "{current}");

    // A hash in flight elsewhere fills the bound: the attempt fails `busy` at
    // once, and is verified once that hash is done.
    let params: Params = [("password".to_string(), "other".to_string())]
        .into_iter()
        .collect();
    let held = host
        .lock()
        .expect("the host")
        .begin(PASSWORD_HASH, &Invocation::new("other", "held", 1), &params)
        .expect("a standard type");
    assert!(
        matches!(held, Begun::Started(_)),
        "the hash is computed later"
    );
    let busy = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(busy["outcome"], "busy", "{busy}");
    drop(held);
    let freed = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(freed["outcome"], "done", "{freed}");
    assert_eq!(freed["valid"], true, "{freed}");

    // A stored hash the host cannot use is not valid, and is no failure.
    let broken = told(
        &mut engine,
        save,
        "password.account",
        &json!({ "hash": "$argon2id$v=19$m=512,t=2,p=1$AAAA$AAAA" }),
    );
    assert_eq!(
        broken["account"]["hash"], "$argon2id$v=19$m=512,t=2,p=1$AAAA$AAAA",
        "{broken}"
    );
    let unusable = told(&mut engine, save, "password.attempt", &right);
    assert_eq!(unusable["outcome"], "done", "{unusable}");
    assert_eq!(unusable["valid"], false, "{unusable}");
    assert_eq!(unusable["rehash"], false, "{unusable}");
}

/// docs/adr/0193, D8: a statechart imports RFC 6238 Appendix B's HMAC-SHA-1
/// seed into its host's key ring and, at each of the appendix's times, takes
/// the step of the time, asks its host for the tag of the step and the steps
/// beside it, truncates each tag itself and holds the attempt to the eight
/// digits. A code of the step before or after is accepted, one two steps away
/// is not, and the code of a step at or before the last accepted is used. The
/// codes of the appendix's times are its own; the codes of the steps beside
/// them are the HMAC-SHA-1 of RFC 4226 section 5.3 under the same seed,
/// computed apart from SCE.
#[test]
fn a_machine_accepts_the_codes_of_rfc_6238_within_one_step_and_each_step_once() {
    use sce_rust_scenarios::integration::static_datamodel::static_host_totp_sm::{
        StaticHostTotpPersist as _, StaticHostTotpPolicy,
    };
    // (seconds since 1970, the code given, the verdict, why)
    const ATTEMPTS: [(i64, u32, &str, &str); 13] = [
        (59, 94_287_082, "accepted", "the appendix's code at 59 s"),
        (59, 94_287_082, "used", "the same step a second time"),
        (
            1_111_111_109,
            7_081_804,
            "accepted",
            "the appendix's code at 1111111109 s",
        ),
        (
            1_111_111_111,
            14_050_471,
            "accepted",
            "the appendix's code at 1111111111 s",
        ),
        (
            1_234_567_890,
            66_186_057,
            "rejected",
            "the code of two steps before",
        ),
        (
            1_234_567_890,
            76_240_500,
            "rejected",
            "the code of two steps after",
        ),
        (
            1_234_567_890,
            39_980_357,
            "accepted",
            "the code of the step before",
        ),
        (
            1_234_567_890,
            89_005_924,
            "accepted",
            "the appendix's code at 1234567890 s",
        ),
        (
            2_000_000_000,
            91_637_009,
            "accepted",
            "the code of the step after",
        ),
        (
            2_000_000_000,
            69_279_037,
            "used",
            "a step before the last accepted",
        ),
        (20_000_000_000, 12_345_678, "rejected", "a code of no step"),
        (
            20_000_000_000,
            65_353_130,
            "accepted",
            "the appendix's code at 20000000000 s",
        ),
        (
            20_000_000_000,
            65_353_130,
            "used",
            "the last step accepted, again",
        ),
    ];
    let clock: Clock = Arc::new(Mutex::new(ScriptedClock::new()));
    let host: Shared<Scripted> = Arc::new(Mutex::new(ReferenceHost::new(
        Box::new(Arc::clone(&clock)) as Box<dyn ClockSource + Send>,
        Scripted(Arc::default()),
    )));
    let mut engine = Engine::new(StaticHostTotpPolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    let save = |engine: &Engine<StaticHostTotpPolicy>| engine.save_at(0).expect("saves");

    // The seed is imported as an HMAC-SHA-1 key; the machine keeps its id and
    // not the seed, and the start records no seed.
    let enrolled = told(
        &mut engine,
        save,
        "totp.enrol",
        &json!({ "seed": "12345678901234567890" }),
    );
    assert_eq!(enrolled["outcome"], "done", "{enrolled}");
    assert!(
        enrolled["key_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("imported:")),
        "{enrolled}"
    );
    assert_eq!(
        enrolled["enrolment"]["seed"], "",
        "the seed is cleared: {enrolled}"
    );
    let starts = host.lock().expect("the host").take_starts();
    assert_eq!(starts.len(), 1, "the import alone");
    assert_eq!(starts[0].operation, "sce-host-key-import");
    assert_eq!(starts[0].params["material"], "sce-secret");

    for (seconds, code, verdict, why) in ATTEMPTS {
        clock.lock().expect("the clock").reading = Some(Reading {
            utc_ms: seconds * 1000,
            monotonic_ms: 0,
        });
        let judged = told(&mut engine, save, "totp.attempt", &json!({ "code": code }));
        assert_eq!(judged["outcome"], "done", "{why}: {judged}");
        assert_eq!(judged["verdict"], verdict, "{why}: {judged}");
    }
    let last = published(&save(&engine));
    assert!(
        holds(&last["next_step"], &json!(666_666_667u64)),
        "the step after 20000000000 s is the first still accepted: {last}"
    );
}

/// docs/adr/0188, D8 over docs/adr/0183: a statechart hands its host the NFKC
/// of a password, and of each attempt at it, so a password typed in another
/// form of the same characters verifies: full-width letters and the
/// ideographic space, a ligature, the ohm sign for the capital omega. A text
/// holding a code point the pinned data leaves unassigned is refused before
/// anything is hashed, and so is a normal form past the request's 1024 bytes.
/// Turns red if either path hands its host the text as typed (an
/// `nfkc(_event.data.password)` of sce-build/tests/fixtures/normal_forms/
/// password_nfkc.scxml made the bare payload), or if `is_stabilized` answers
/// true of an unassigned code point.
#[test]
fn a_machine_hashes_and_verifies_the_nfkc_of_a_password() {
    use sce_rust_host_features::password::{Cost, PasswordPolicy};
    use sce_rust_scenarios::integration::static_datamodel::password_nfkc_sm::{
        PasswordNfkcPersist as _, PasswordNfkcPolicy,
    };
    // A cost Argon2id computes in a moment, as the case above takes.
    const MADE: Cost = Cost {
        memory_kib: 256,
        passes: 2,
        lanes: 1,
    };
    /// The full-width form of a text of lower-case letters and spaces.
    fn full_width(text: &str) -> String {
        text.chars()
            .map(|c| match c {
                'a'..='z' => char::from_u32(0xFF41 + (c as u32 - 'a' as u32)).expect("a letter"),
                ' ' => '\u{3000}',
                other => panic!("`{other}` has no full-width form here"),
            })
            .collect()
    }
    let random = Arc::new(Mutex::new(ScriptedRandom::new()));
    random.lock().expect("the random source").set(&[0x11; 16]);
    let mut reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Scripted(Arc::default()),
    );
    reference.set_random_source(Box::new(Arc::clone(&random)));
    reference.set_password_policy(
        PasswordPolicy::new(MADE, Cost::CEILING, 1).expect("a policy it computes"),
    );
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    let mut engine = Engine::new(PasswordNfkcPolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    let save = |engine: &Engine<PasswordNfkcPolicy>| engine.save_at(0).expect("saves");
    let password = |text: &str| json!({ "password": text });

    // A password set as typed in ASCII verifies when typed in full width,
    // and a wrong one typed so does not.
    let set = told(
        &mut engine,
        save,
        "password.set",
        &password("correct horse battery staple"),
    );
    assert_eq!(set["outcome"], "done", "{set}");
    assert!(
        set["account"]["hash"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("$argon2id$v=19$m=256,t=2,p=1$")),
        "{set}"
    );
    assert_eq!(
        set["normal"]["password"], "",
        "the normal form is cleared: {set}"
    );
    assert_eq!(
        set["given"]["password"], "",
        "the request is cleared: {set}"
    );
    let wide = told(
        &mut engine,
        save,
        "password.attempt",
        &password(&full_width("correct horse battery staple")),
    );
    assert_eq!(wide["outcome"], "done", "{wide}");
    assert_eq!(wide["valid"], true, "{wide}");
    assert_eq!(wide["normal"]["password"], "", "{wide}");
    let wrong = told(
        &mut engine,
        save,
        "password.attempt",
        &password(&full_width("correct horse battery stapler")),
    );
    assert_eq!(wrong["outcome"], "done", "{wrong}");
    assert_eq!(wrong["valid"], false, "{wrong}");

    // A password set with the ohm sign and a ligature is hashed as the omega
    // and the letters, so the plain text verifies.
    let marked = told(
        &mut engine,
        save,
        "password.set",
        &password("\u{2126} \u{FB01}ne"),
    );
    assert_eq!(marked["outcome"], "done", "{marked}");
    let plain = told(
        &mut engine,
        save,
        "password.attempt",
        &password("\u{3A9} fine"),
    );
    assert_eq!(plain["outcome"], "done", "{plain}");
    assert_eq!(plain["valid"], true, "{plain}");
    let starts = host.lock().expect("the host").take_starts();
    assert_eq!(
        starts.len(),
        5,
        "each set and attempt so far reached the host"
    );

    // An unassigned code point: the password is refused and the hash kept is
    // the one before; the attempt answers not valid. Neither reaches the host.
    let kept = marked["account"]["hash"].clone();
    let unstable = told(&mut engine, save, "password.set", &password("fine\u{378}"));
    assert_eq!(unstable["outcome"], "unstable", "{unstable}");
    assert_eq!(unstable["account"]["hash"], kept, "{unstable}");
    let doubtful = told(
        &mut engine,
        save,
        "password.attempt",
        &password("fine\u{378}"),
    );
    assert_eq!(doubtful["outcome"], "unstable", "{doubtful}");
    assert_eq!(doubtful["valid"], false, "{doubtful}");

    // Eighty-five of the character NFKC grows the most: 255 bytes typed, 2805
    // normalised, past the request's 1024, refused before the host and cleared.
    let long = "\u{FDFA}".repeat(85);
    let past = told(&mut engine, save, "password.set", &password(&long));
    assert_eq!(past["outcome"], "too_long", "{past}");
    assert_eq!(past["account"]["hash"], kept, "{past}");
    assert_eq!(past["normal"]["password"], "", "{past}");
    let past_attempt = told(&mut engine, save, "password.attempt", &password(&long));
    assert_eq!(past_attempt["outcome"], "too_long", "{past_attempt}");
    assert_eq!(past_attempt["valid"], false, "{past_attempt}");
    assert!(
        host.lock().expect("the host").take_starts().is_empty(),
        "a refused text reaches no host"
    );
}

/// docs/adr/0109, D17: the signing and sealing machine built with its records'
/// bounds moved (`static_datamodel_large`, built with `--limit
/// cose_payload=8192` and its neighbours) signs a payload at the moved bound and
/// verifies the object, and seals a plaintext at the moved bound and opens it,
/// through a host given the build's constants, the machine's
/// `StaticHostCoseLimits`.
#[test]
fn a_build_with_larger_bounds_signs_and_seals_at_them_through_its_host() {
    use sce_rust_scenarios::integration::static_datamodel_large::static_host_cose_sm::{
        StaticHostCoseLimits as Limits, StaticHostCosePersist as _,
        StaticHostCosePolicy as LargePolicy,
    };
    let bounds = NamedBounds {
        cose_payload: Limits::COSE_PAYLOAD as usize,
        cose_signed: Limits::COSE_SIGNED as usize,
        cose_plaintext: Limits::COSE_PLAINTEXT as usize,
        cose_sealed: Limits::COSE_SEALED as usize,
        mac_message: Limits::MAC_MESSAGE as usize,
        random_bytes: Limits::RANDOM_BYTES as usize,
        // The machine reads no journal, so its build names neither bound.
        ..NamedBounds::LIBRARY
    };
    assert_eq!(
        (
            bounds.cose_payload,
            bounds.cose_signed,
            bounds.cose_plaintext,
            bounds.cose_sealed
        ),
        (8192, 8448, 8448, 8576),
        "the tree built the machine with its bounds moved"
    );
    let mut reference = ReferenceHost::new(
        Box::new(ScriptedClock::new()) as Box<dyn ClockSource + Send>,
        Scripted(Arc::new(Mutex::new(Script::default()))),
    );
    reference
        .set_cose_keys(cose_keys(&json!({
            "sign": { "k": "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60" },
            "aead": { "box": "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f" },
            "trust": { "mine": ["k"] },
        })))
        .expect("no id of a generated or derived key");
    reference.set_named_bounds(bounds);
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    let mut engine = Engine::new(LargePolicy::new());
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    engine.initialize().expect("the machine starts");
    settle(&mut engine);
    // A closure that captures nothing, so each call takes a copy of it.
    let save = |engine: &Engine<LargePolicy>| engine.save_at(0).expect("saves");

    let payload = "p".repeat(bounds.cose_payload);
    let signed = told(
        &mut engine,
        save,
        "host.cose.sign1.request",
        &json!({ "key_id": "k", "payload": payload, "external_aad": "" }),
    );
    assert_eq!(signed["outcome"], "done", "{signed}");
    let object = signed["signed_object"]
        .as_str()
        .expect("a byte string is its text")
        .to_string();
    let object_bytes = object.chars().count();
    assert!(
        object_bytes > bounds.cose_payload && object_bytes <= bounds.cose_signed,
        "a signed object of {object_bytes} bytes"
    );
    let verified = told(
        &mut engine,
        save,
        "host.cose.verify1.request",
        &json!({ "trust_set": "mine", "cose": object, "external_aad": "" }),
    );
    assert_eq!(verified["outcome"], "done", "{verified}");
    assert_eq!(verified["valid"], true);
    assert_eq!(verified["signer"], "k");
    assert_eq!(verified["payload"], payload.as_str());

    let plaintext = "q".repeat(bounds.cose_plaintext);
    let sealed = told(
        &mut engine,
        save,
        "host.cose.encrypt0.request",
        &json!({ "key_id": "box", "plaintext": plaintext, "external_aad": "" }),
    );
    assert_eq!(sealed["outcome"], "done", "{sealed}");
    let sealed_bytes = sealed["sealed_object"]
        .as_str()
        .expect("a byte string is its text")
        .chars()
        .count();
    assert!(
        sealed_bytes > bounds.cose_plaintext && sealed_bytes <= bounds.cose_sealed,
        "a sealed object of {sealed_bytes} bytes"
    );
    let opened = told(
        &mut engine,
        save,
        "cose.held.open",
        &json!({ "key_id": "box", "external_aad": "" }),
    );
    assert_eq!(opened["outcome"], "done", "{opened}");
    assert_eq!(opened["opened"], true);
    assert_eq!(opened["plaintext"], plaintext.as_str());
}

/// The cases of the reference harness's scenario (docs/adr/0087, section 9.1 item
/// 8), one scenario each: a run of the harness ends at one of its finals, so each
/// case is a run of its own.
const HARNESS_SCENARIOS: [&str; 5] = [
    "static_model_harness_accepted",
    "static_model_harness_exhausted",
    "static_model_harness_not_offered",
    "static_model_harness_repaired",
    "static_model_harness_timeout",
];

#[test]
fn the_reference_harness_runs_each_case_of_its_scenario() {
    for stem in HARNESS_SCENARIOS {
        replay_scenario(
            Engine::new(StaticModelHarnessPolicy::new()),
            |engine| engine.save_at(0).expect("saves"),
            None,
            stem,
            "static_model_harness",
            HARNESS_ANSWER_SCHEMAS,
            Arc::new(MemoryStore::new()),
        );
    }
}

/// The table of the outcome classes of one generation every lane reads
/// (docs/adr/0087, section 9.4).
fn outcome_classes() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/host_features/model_outcome_classes.json");
    let text = std::fs::read_to_string(&path).expect("the class table is readable");
    serde_json::from_str(&text).expect("the class table is JSON")
}

/// What the exhaustive provider answers for `class`.
fn outcome_class(class: &Value) -> OutcomeClass {
    match class["end"].as_str().expect("an end") {
        "answer" => OutcomeClass::Answer {
            text: class["text"].as_str().expect("a text").to_string(),
            finish: class["finish"].as_str().expect("a finish").to_string(),
        },
        "failure" => OutcomeClass::Failure(class["error"].as_str().expect("a code").to_string()),
        "refusal" => OutcomeClass::Refusal,
        "hold" => OutcomeClass::Hold,
        other => panic!("`{other}` is not an end"),
    }
}

/// Every sequence of `count` indices below `classes`, in lexicographic order.
fn sequences(classes: usize, count: usize) -> Vec<Vec<usize>> {
    let mut all: Vec<Vec<usize>> = vec![Vec::new()];
    for _ in 0..count {
        all = all
            .into_iter()
            .flat_map(|prefix| {
                (0..classes).map(move |next| {
                    let mut longer = prefix.clone();
                    longer.push(next);
                    longer
                })
            })
            .collect();
    }
    all
}

/// Run `static_host_model` against the exhaustive provider answering the classes
/// `sequence` names, one call a class, and hold what the machine publishes after
/// each call to what its class says.
fn run_sequence(table: &Value, sequence: &[usize]) {
    let classes = table["classes"].as_array().expect("classes");
    let named: Vec<&str> = sequence
        .iter()
        .map(|&i| classes[i]["class"].as_str().expect("a class name"))
        .collect();
    let mut engine = Engine::new(StaticHostModelPolicy::new());
    let clock: Clock = Arc::new(Mutex::new(ScriptedClock::new()));
    let mut reference = ReferenceHost::new(
        Box::new(Arc::clone(&clock)) as Box<dyn ClockSource + Send>,
        Scripted(Arc::new(Mutex::new(Script::default()))),
    );
    reference.set_answer_schemas(ANSWER_SCHEMAS);
    reference.set_model_provider(Box::new(ExhaustiveProvider::new(
        sequence
            .iter()
            .map(|&i| outcome_class(&classes[i]))
            .collect(),
    )));
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    settle(&mut engine);
    let ask = &table["ask"];
    let event = ask["event"].as_str().expect("the ask event");
    let deadline_ms = table["deadline_ms"].as_u64().expect("a deadline");
    let leave = table["leave"].as_str().expect("the leave event");
    let mut answer = Value::Null;
    for (n, &i) in sequence.iter().enumerate() {
        let class = &classes[i];
        engine.raise_external_by_name(event, &ask["data"].to_string());
        settle(&mut engine);
        match class.get("then").and_then(Value::as_str) {
            Some("advance") => {
                engine.advance_time_ms(deadline_ms);
                settle(&mut engine);
            }
            Some("leave") => {
                engine.raise_external_by_name(leave, "");
                settle(&mut engine);
            }
            Some(other) => panic!("`{other}` is not how a held call ends"),
            None => {}
        }
        let expect = &class["expect"];
        if let Some(read) = expect.get("answer") {
            answer = read.clone();
        }
        let saved: Value = serde_json::from_str(&engine.save_at(0).expect("saves").to_json())
            .expect("a saved state is JSON");
        let at = format!("{named:?}, call {}", n + 1);
        assert_eq!(saved["current"], "idle", "{at}: the machine is idle");
        let variables = &saved["variables"];
        for name in ["outcome", "why", "finish"] {
            assert!(
                holds(&variables[name], &expect[name]),
                "{at}: `{name}` is {}, not {}",
                variables[name],
                expect[name]
            );
        }
        assert!(
            holds(&variables["answer"], &answer),
            "{at}: `answer` is {}, not {answer}",
            variables["answer"]
        );
        assert!(
            holds(&variables["calls"], &json!(n + 1)),
            "{at}: `calls` is {}",
            variables["calls"]
        );
    }
}

/// The machine around a model is tested exhaustively (docs/adr/0087, section
/// 9.4): every sequence of outcome classes up to the table's bound, each call
/// read as its class says, and every refusal code of the library either reached
/// by a class or named as deferred with its reason.
#[test]
fn every_sequence_of_outcome_classes_is_read_as_its_classes_say() {
    let table = outcome_classes();
    assert_eq!(table["machine"], "static_host_model");
    assert_eq!(
        table["answer_schema"].as_str(),
        ANSWER_SCHEMAS.first().map(|schema| schema.id),
        "the table's answer schema is the machine's"
    );
    let classes = table["classes"].as_array().expect("classes").len();
    let bound = table["bound"].as_u64().expect("a bound") as usize;
    assert!(
        classes > 0 && bound > 0,
        "a table that names nothing judges nothing"
    );
    let mut runs = 0usize;
    for count in 1..=bound {
        for sequence in sequences(classes, count) {
            run_sequence(&table, &sequence);
            runs += 1;
        }
    }
    let expected: usize = (1..=bound).map(|k| classes.pow(k as u32)).sum();
    assert_eq!(runs, expected, "every sequence up to the bound was run");
    let reached: std::collections::BTreeSet<&str> = table["classes"]
        .as_array()
        .expect("classes")
        .iter()
        .filter_map(|class| class["expect"]["why"]["code"].as_str())
        .chain(
            table["deferred"]
                .as_array()
                .expect("deferred")
                .iter()
                .filter_map(|deferred| deferred["code"].as_str()),
        )
        .collect();
    // The eighteen codes, `regexpTooLarge` the last (docs/adr/0149, D3).
    assert_eq!(
        reached.len(),
        18,
        "every code of sce:std/lift/refusal_code.scxml is reached or deferred: {reached:?}"
    );
}

/// A row of the reference harness's transition table, as the table and the
/// transition observer name it: the state it is written in and its index there.
type HarnessRow = (StaticModelHarnessState, u32);

/// The rows a transition observer is told, in the order it is told them.
type HarnessSeen = Arc<Mutex<Vec<HarnessRow>>>;

/// The codes of the application's own checks, after the eighteen of the lift
/// that its enum repeats (enum_harness_code.scxml), each named for the class that
/// reaches it.
const APPLICATION_CODES: [&str; 1] = ["notOffered"];

/// The ticks a harness run is given after each event: a run may make its calls
/// and take each completion within one event, a call a round.
const HARNESS_SETTLE_TICKS: usize = 8;

fn settle_harness(engine: &mut Engine<StaticModelHarnessPolicy>) {
    for _ in 0..HARNESS_SETTLE_TICKS {
        engine.tick();
    }
}

/// The end of the host operation a class gives a call (docs/adr/0087, section
/// 9.4): an answer by its `finish`, a failure by its code, the refusal, and a held
/// call, whichever way it is left.
fn host_outcome(class: &Value) -> String {
    match class["end"].as_str().expect("an end") {
        "answer" => format!("answer:{}", class["finish"].as_str().expect("a finish")),
        "failure" => class["error"].as_str().expect("a code").to_string(),
        "refusal" => "invalid_argument".to_string(),
        "hold" => "hold".to_string(),
        other => panic!("`{other}` is not an end"),
    }
}

/// What one run of the harness against the exhaustive provider showed.
struct HarnessRun {
    /// Every row the transition observer was told, in order.
    rows: Vec<HarnessRow>,
    /// How many calls the host was asked to start.
    calls: usize,
    /// The state the run ended in.
    ended: &'static str,
    /// The code of each refusal the harness kept, in order.
    codes: Vec<String>,
}

/// Run the reference harness against the exhaustive provider answering the
/// classes `sequence` names, one call a class: offer it the table's ids, start
/// it, and leave each call it holds as the table's harness section says, until
/// it ends.
fn run_harness(table: &Value, sequence: &[usize]) -> HarnessRun {
    let classes = table["classes"].as_array().expect("classes");
    let harness = &table["harness"];
    let bound = harness["bound"].as_u64().expect("a bound") as usize;
    let deadline_ms = harness["deadline_ms"].as_u64().expect("a deadline");
    assert_eq!(
        harness["then"], "advance",
        "a held call of the harness is left by its own deadline"
    );
    let seen = HarnessSeen::default();
    let mut engine = Engine::new(StaticModelHarnessPolicy::new());
    let sink = Arc::clone(&seen);
    engine.set_transition_observer(move |taken: TransitionTaken<StaticModelHarnessState>| {
        sink.lock()
            .expect("the observer's list is not poisoned")
            .push((taken.source, taken.index));
    });
    let clock: Clock = Arc::new(Mutex::new(ScriptedClock::new()));
    let mut reference = ReferenceHost::new(
        Box::new(Arc::clone(&clock)) as Box<dyn ClockSource + Send>,
        Scripted(Arc::new(Mutex::new(Script::default()))),
    );
    reference.set_answer_schemas(HARNESS_ANSWER_SCHEMAS);
    reference.set_model_provider(Box::new(ExhaustiveProvider::new(
        sequence
            .iter()
            .map(|&i| outcome_class(&classes[i]))
            .collect(),
    )));
    let host: Shared<Scripted> = Arc::new(Mutex::new(reference));
    serve(&mut engine, &host);
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    settle_harness(&mut engine);
    let offer = harness["offer"].as_str().expect("the offer event");
    for id in harness["offered"].as_array().expect("the offered ids") {
        engine.raise_external_by_name(offer, &json!({ "id": id }).to_string());
        settle_harness(&mut engine);
    }
    let start = harness["start"].as_str().expect("the start event");
    engine.raise_external_by_name(start, &harness["data"].to_string());
    settle_harness(&mut engine);
    let ended = |engine: &Engine<StaticModelHarnessPolicy>| {
        matches!(
            StaticModelHarnessPolicy::get_state_name(engine.get_current_state()),
            "accepted" | "gave_up"
        )
    };
    let mut waits = 0usize;
    while !ended(&engine) {
        assert!(
            waits <= bound,
            "{sequence:?}: the run neither ended nor held a call it could be moved past"
        );
        engine.advance_time_ms(deadline_ms);
        settle_harness(&mut engine);
        waits += 1;
    }
    let calls = host.lock().expect("the host").take_starts().len();
    let saved: Value = serde_json::from_str(&engine.save_at(0).expect("saves").to_json())
        .expect("a saved state is JSON");
    let codes = saved["variables"]["refusals"]
        .as_array()
        .expect("the refusals are a list")
        .iter()
        .map(|refusal| refusal["code"].as_str().expect("a code").to_string())
        .collect();
    let rows = seen.lock().expect("not poisoned").clone();
    HarnessRun {
        rows,
        calls,
        ended: StaticModelHarnessPolicy::get_state_name(engine.get_current_state()),
        codes,
    }
}

/// `row` as a failure names it: its state's id and its index.
fn harness_row_name(row: &HarnessRow) -> String {
    format!(
        "{}[{}]",
        StaticModelHarnessPolicy::get_state_name(row.0),
        row.1
    )
}

/// The reference harness is tested exhaustively, and its coverage is measured
/// (docs/adr/0087, section 9.4 item 1, Landing order item 7): every sequence of
/// `bound` outcome classes is a run, the transition observer of docs/adr/0089
/// tells each row of the emitted transition table the run takes, and the runs
/// together take every row of the table, reach every refusal code, and reach every
/// host outcome at every call site (a row that enters the state whose invoke is the
/// call).
///
/// The harness makes at most `bound` calls and the provider answers a call by its
/// position alone, so every sequence of fewer classes the harness can consume is a
/// prefix of a sequence run here, and none is asked past.
#[test]
fn every_sequence_of_outcome_classes_takes_every_row_of_the_reference_harness() {
    let table = outcome_classes();
    let harness = &table["harness"];
    assert_eq!(harness["machine"], "static_model_harness");
    assert_eq!(
        table["answer_schema"].as_str(),
        HARNESS_ANSWER_SCHEMAS.first().map(|schema| schema.id),
        "the table's answer schema is the harness's"
    );
    let classes = table["classes"].as_array().expect("classes");
    let bound = harness["bound"].as_u64().expect("a bound") as usize;
    let call = harness["call"].as_str().expect("the call's state");
    assert!(
        !classes.is_empty() && bound > 0,
        "a table that names nothing judges nothing"
    );
    let rows: Vec<HarnessRow> = StaticModelHarnessTransition::ALL
        .iter()
        .map(|row| (row.from, row.index))
        .collect();
    let sites: Vec<HarnessRow> = StaticModelHarnessTransition::ALL
        .iter()
        .filter(|row| row.targets == call)
        .map(|row| (row.from, row.index))
        .collect();
    assert!(!sites.is_empty(), "no row of the table enters `{call}`");
    let outcomes: BTreeSet<String> = classes.iter().map(host_outcome).collect();

    let mut taken: HashSet<HarnessRow> = HashSet::new();
    let mut codes: BTreeSet<String> = BTreeSet::new();
    let mut reached: HashSet<(HarnessRow, String)> = HashSet::new();
    let mut runs = 0usize;
    for sequence in sequences(classes.len(), bound) {
        let named: Vec<&str> = sequence
            .iter()
            .map(|&i| classes[i]["class"].as_str().expect("a class name"))
            .collect();
        let run = run_harness(&table, &sequence);
        assert!(
            run.ended == "accepted" || run.ended == "gave_up",
            "{named:?}: the run ended in `{}`, not a final",
            run.ended
        );
        let called: Vec<HarnessRow> = run
            .rows
            .iter()
            .copied()
            .filter(|row| sites.contains(row))
            .collect();
        assert_eq!(
            called.len(),
            run.calls,
            "{named:?}: each call is made by one row that enters `{call}`"
        );
        assert!(
            run.calls <= bound,
            "{named:?}: {} calls, past the bound",
            run.calls
        );
        for (site, &class) in called.iter().zip(&sequence) {
            reached.insert((*site, host_outcome(&classes[class])));
        }
        taken.extend(run.rows);
        codes.extend(run.codes);
        runs += 1;
    }
    assert_eq!(
        runs,
        classes.len().pow(bound as u32),
        "every sequence was run"
    );

    let told_no_row: Vec<String> = taken
        .iter()
        .filter(|row| !rows.contains(*row))
        .map(harness_row_name)
        .collect();
    assert!(
        told_no_row.is_empty(),
        "the observer was told pairs that are no row of the table: {told_no_row:?}"
    );
    let never_taken: Vec<String> = rows
        .iter()
        .filter(|row| !taken.contains(*row))
        .map(harness_row_name)
        .collect();
    assert!(
        never_taken.is_empty(),
        "every row of the harness's transition table is taken; never taken: {never_taken:?}"
    );

    let deferred: BTreeSet<String> = table["deferred"]
        .as_array()
        .expect("deferred")
        .iter()
        .map(|entry| entry["code"].as_str().expect("a code").to_string())
        .collect();
    let mut expected: BTreeSet<String> = classes
        .iter()
        .filter_map(|class| class["expect"]["why"]["code"].as_str())
        .map(str::to_string)
        .chain(APPLICATION_CODES.iter().map(|code| code.to_string()))
        .collect();
    expected.extend(deferred.iter().cloned());
    assert_eq!(
        expected.len(),
        19,
        "the eighteen lift codes and the application's own: {expected:?}"
    );
    let never_reached: Vec<&String> = expected
        .iter()
        .filter(|code| !codes.contains(*code) && !deferred.contains(*code))
        .collect();
    assert!(
        never_reached.is_empty(),
        "every refusal code is reached; never reached: {never_reached:?}"
    );
    let unknown: Vec<&String> = codes
        .iter()
        .filter(|code| !expected.contains(*code))
        .collect();
    assert!(
        unknown.is_empty(),
        "the harness kept codes no class reaches: {unknown:?}"
    );

    let mut not_at_every_site: Vec<String> = Vec::new();
    for site in &sites {
        for outcome in &outcomes {
            if !reached.contains(&(*site, outcome.clone())) {
                not_at_every_site.push(format!("{} {outcome}", harness_row_name(site)));
            }
        }
    }
    assert!(
        not_at_every_site.is_empty(),
        "every host outcome is reached at every call site; never reached: {not_at_every_site:?}"
    );
}

/// The scenarios the lanes replay are the ones the directory holds, and this
/// lane replays each of them.
#[test]
fn every_scenario_of_the_directory_is_replayed_here() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/host_features/scenarios");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
        .expect("the scenario directory")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            p.file_stem()
                .expect("a stem")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    on_disk.sort();
    let mut replayed = vec![
        "static_host_clock",
        "static_host_cose",
        "static_host_http",
        "static_host_kv",
        "static_host_model",
        "static_host_notify",
    ];
    replayed.extend(HARNESS_SCENARIOS);
    replayed.sort_unstable();
    assert_eq!(on_disk, replayed);
}
