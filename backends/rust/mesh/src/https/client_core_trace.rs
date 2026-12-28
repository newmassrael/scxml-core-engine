// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The trace of the client's core ([`super::client_core`]) as its own tests drive it, as
//! `tests/mesh_corpora/https_client_core_corpus.json` holds it for the C++ restatement
//! (`SCE::Mesh::Https::ClientCore`, `tests/mesh/HttpsClientCoreCorpusTest.cpp`; docs/adr/0181,
//! D7). A step is a function of the core and its input alone, so the inputs of a run with the
//! effects each gave are the run; a C++ core given the same inputs gives the same effects, or is
//! red where it does not.
//!
//! The tests named in the core's `SCENARIOS` run once more with a recorder on their thread: every
//! core one of them makes is a run, and every step of it is recorded. Under `UPDATE_GOLDEN` the
//! test writes the file; otherwise it fails when the file holds other than what the tests drive
//! the core through, so a change of the core writes the file again in the same commit and turns
//! the C++ replay red until C++ follows.
//!
//! A message is recorded as the envelope it carries (`frame::envelope_of`), and a body as the
//! envelopes it carries: the frame of an envelope that names no member is the rule of the link's
//! version (SCE_MESH.md sections 18.2 and 22.2), not a decision of the core, and the C++ client's
//! link is of the version before frames (docs/adr/0181, D1). A link event is recorded without its
//! peer, which is the binding's server in every one. A proof of a person is recorded as the bytes it
//! is, and a request of another method than `POST` names it.

use core::cell::RefCell;
use core::time::Duration;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::client_core::{CoreSettings, Drawn, Effect, Input, Keep, Kept, Lane, Task, Wait};
use super::principal::PersonProof;
use super::{split_sequence, HttpsFailure, HttpsRequest, HttpsResponse, LinkEvent, RequestMethod};
use crate::frame::envelope_of;
use crate::link::{EndedBy, PersonEvent};
use crate::outbound::Attempts;

/// What the file says of itself.
const ABOUT: [&str; 10] = [
    "The runs of the Rust client core's own tests (docs/adr/0181, D7): for each",
    "test, every core it made, as the settings it was made with and each input",
    "it was given with the effects that input gave. Written by the Rust test",
    "https::client_core::tests::the_trace_corpus_is_what_these_tests_drive_the_core_through",
    "under UPDATE_GOLDEN, which otherwise fails when this file differs from what",
    "the tests drive the core through; replayed by the C++ core's test",
    "(tests/mesh/HttpsClientCoreCorpusTest.cpp). Bytes are lowercase hexadecimal,",
    "a body the list of the envelopes it carries, a duration in milliseconds, a",
    "moment drawn in milliseconds since the Unix epoch, and the attempts carried",
    "with an envelope as the sends made and the wait last chosen, in milliseconds.",
];

thread_local! {
    /// The runs recorded on this thread, while a recording is on.
    static RECORDER: RefCell<Option<Vec<Value>>> = const { RefCell::new(None) };
}

/// Begin a run of a core made with `settings`, when a recording is on on this thread: the run's
/// index, which [`record`] is given back.
pub(super) fn begin(settings: &CoreSettings) -> Option<usize> {
    RECORDER.with(|recorder| {
        let mut recorder = recorder.borrow_mut();
        let runs = recorder.as_mut()?;
        runs.push(json!({ "settings": settings_of(settings), "steps": [] }));
        Some(runs.len() - 1)
    })
}

/// Record that the core of run `run` was given `input` and gave `effects`.
pub(super) fn record(run: usize, input: &Input, effects: &[Effect]) {
    RECORDER.with(|recorder| {
        let mut recorder = recorder.borrow_mut();
        let steps = recorder
            .as_mut()
            .and_then(|runs| runs.get_mut(run))
            .and_then(|recorded| recorded["steps"].as_array_mut());
        if let Some(steps) = steps {
            let effects: Vec<Value> = effects.iter().map(effect_of).collect();
            steps.push(json!({ "input": input_of(input), "effects": effects }));
        }
    });
}

/// The runs of each of `scenarios`, each run on this thread with the recorder on.
fn corpus(scenarios: &[(&str, fn())]) -> Value {
    let mut recorded = Vec::new();
    for (name, scenario) in scenarios {
        RECORDER.with(|recorder| *recorder.borrow_mut() = Some(Vec::new()));
        scenario();
        let runs = RECORDER
            .with(|recorder| recorder.borrow_mut().take())
            .unwrap_or_default();
        recorded.push(json!({ "name": name, "runs": runs }));
    }
    json!({ "about": ABOUT, "scenarios": recorded })
}

/// The file the corpus is kept in.
fn corpus_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/mesh_corpora/https_client_core_corpus.json")
}

/// Write the corpus of `scenarios` under `UPDATE_GOLDEN`; otherwise fail, naming the first
/// scenario whose runs differ, when the file holds other than they record.
pub(super) fn check(scenarios: &[(&str, fn())]) {
    let path = corpus_path();
    let expected = corpus(scenarios);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let text = serde_json::to_string_pretty(&expected).expect("the corpus is JSON") + "\n";
        std::fs::write(&path, text)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        return;
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let on_disk: Value = serde_json::from_str(&text).expect("the corpus on disk is JSON");
    assert_eq!(
        on_disk["about"],
        expected["about"],
        "{} says other than it is",
        path.display()
    );
    let empty = Vec::new();
    let written = on_disk["scenarios"].as_array().unwrap_or(&empty);
    let recorded = expected["scenarios"].as_array().unwrap_or(&empty);
    for (at, scenario) in recorded.iter().enumerate() {
        assert_eq!(
            written.get(at),
            Some(scenario),
            "{} does not hold the runs of {}: run this test with UPDATE_GOLDEN=1 and read the diff",
            path.display(),
            scenario["name"]
        );
    }
    assert_eq!(
        written.len(),
        recorded.len(),
        "{} holds a scenario the tests do not drive",
        path.display()
    );
}

fn hex(bytes: &[u8]) -> String {
    use core::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// A body, as the list of the envelopes it carries.
fn body_of(body: &[u8]) -> Value {
    let items: Vec<String> = split_sequence(body)
        .iter()
        .map(|item| hex(&envelope_of(item)))
        .collect();
    json!(items)
}

fn messages_of(messages: &[Vec<u8>]) -> Value {
    let items: Vec<String> = messages
        .iter()
        .map(|message| hex(&envelope_of(message)))
        .collect();
    json!(items)
}

fn fields_of(fields: &[(String, String)]) -> Value {
    let pairs: Vec<Value> = fields
        .iter()
        .map(|(name, value)| json!([name, value]))
        .collect();
    json!(pairs)
}

fn ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn lane_of(lane: Lane) -> &'static str {
    match lane {
        Lane::Poll => "poll",
        Lane::Send => "send",
    }
}

fn settings_of(settings: &CoreSettings) -> Value {
    let verify = settings.verify.as_ref().map(|keys| {
        keys.iter()
            .map(|key| json!({ "id": key.id, "public_key": hex(&key.public_key) }))
            .collect::<Vec<Value>>()
    });
    let mut written = json!({
        "server": settings.server,
        "url": settings.url,
        "target_uri": settings.target_uri,
        "authorization": settings.authorization,
        "signs": settings.signs,
        "verify": verify,
        "hold_ms": ms(settings.hold),
        "exchange_timeout_ms": ms(settings.exchange_timeout),
        "max_body_bytes": settings.max_body_bytes,
        "backoff": {
            "initial_ms": ms(settings.backoff.initial),
            "max_ms": ms(settings.backoff.max),
            "factor": settings.backoff.factor,
            "jitter": settings.backoff.jitter,
        },
        "durable": settings.durable,
        "instance": settings.instance,
    });
    if let Some(person) = &settings.person {
        written["person"] = json!({
            "proof": match person.proof {
                PersonProof::Required => "required",
                PersonProof::Accepted => "accepted",
            },
            "key": person.key,
            "own": settings.own,
            "own_instance": settings.own_instance,
        });
    }
    written
}

/// The attempts made to send an envelope before, which the core carries and hands back with it.
fn attempts_of(attempts: &Attempts) -> Value {
    json!({ "made": attempts.made(), "last_backoff_ms": attempts.last_backoff_ms() })
}

fn drawn_of(drawn: &Drawn) -> Value {
    json!({ "nonce": drawn.nonce, "moment_ms": ms(drawn.moment) })
}

fn response_of(response: &HttpsResponse) -> Value {
    json!({
        "status": response.status,
        "headers": fields_of(&response.headers),
        "body": body_of(&response.body),
    })
}

fn failure_of(failure: &HttpsFailure) -> Value {
    match failure {
        HttpsFailure::Connect => json!({ "failure": "connect" }),
        HttpsFailure::Tls => json!({ "failure": "tls" }),
        HttpsFailure::Proxy => json!({ "failure": "proxy" }),
        HttpsFailure::Timeout => json!({ "failure": "timeout" }),
        HttpsFailure::Other(words) => json!({ "failure": "other", "words": words }),
    }
}

fn input_of(input: &Input) -> Value {
    match input {
        Input::Started => json!({ "kind": "started" }),
        Input::Transmitted(transmission) => json!({
            "kind": "transmitted",
            "message": hex(&envelope_of(&transmission.message)),
            "attempts": attempts_of(&transmission.attempts),
        }),
        Input::Drawn(lane, drawn) => json!({
            "kind": "drawn",
            "lane": lane_of(*lane),
            "drawn": drawn.as_ref().map(drawn_of),
        }),
        Input::Signed(lane, fields) => json!({
            "kind": "signed",
            "lane": lane_of(*lane),
            "fields": fields.as_deref().map(fields_of),
        }),
        Input::Answered(lane, outcome) => json!({
            "kind": "answered",
            "lane": lane_of(*lane),
            "outcome": match outcome {
                Ok(response) => json!({ "response": response_of(response) }),
                Err(failure) => failure_of(failure),
            },
        }),
        Input::Woken(lane) => json!({ "kind": "woken", "lane": lane_of(*lane) }),
        Input::Kept(lane, kept) => json!({
            "kind": "kept",
            "lane": lane_of(*lane),
            "kept": kept_of(kept),
        }),
        Input::Held(received) => json!({
            "kind": "held",
            "epoch": received.epoch,
            "number": received.number,
        }),
        Input::Subscribe {
            value,
            session_key,
            ends,
        } => json!({
            "kind": "subscribe",
            "value": value,
            "session_key": session_key,
            "ends": ends,
        }),
        Input::SignIn { nonce, fresh } => json!({
            "kind": "sign_in",
            "nonce": nonce,
            "fresh": fresh,
        }),
        Input::Prove {
            incarnation,
            proof,
            moment,
        } => json!({
            "kind": "prove",
            "incarnation": incarnation,
            "proof": hex(proof),
            "moment_ms": ms(*moment),
        }),
        Input::Lapsed => json!({ "kind": "lapsed" }),
        Input::Leave(incarnations) => json!({ "kind": "leave", "incarnations": incarnations }),
        Input::Stop => json!({ "kind": "stop" }),
    }
}

/// A request, with its method where it is not `POST`, and the body of one that is a proof of a
/// person, a JSON object, as the bytes it is.
fn request_of(request: &HttpsRequest) -> Value {
    let mut written = json!({
        "url": request.url,
        "headers": fields_of(&request.headers),
        "timeout_ms": ms(request.timeout),
    });
    if request.body.first() == Some(&b'{') {
        written["proof"] = json!(hex(&request.body));
    } else {
        written["body"] = body_of(&request.body);
    }
    if request.method != RequestMethod::Post {
        written["method"] = json!(request.method.name());
    }
    written
}

fn wait_of(wait: &Wait) -> Value {
    match wait {
        Wait::For(duration) => json!({ "kind": "for", "ms": ms(*duration) }),
        Wait::Spread(duration) => json!({ "kind": "spread", "ms": ms(*duration) }),
        Wait::Until(moment) => json!({ "kind": "until", "ms": ms(*moment) }),
    }
}

fn task_of(task: &Task) -> Value {
    match task {
        Task::Draw => json!({ "kind": "draw" }),
        Task::Sign {
            method,
            target_uri,
            headers,
            created,
        } => {
            let mut written = json!({
                "kind": "sign",
                "target_uri": target_uri,
                "headers": fields_of(headers),
                "created": created,
            });
            if *method != RequestMethod::Post {
                written["method"] = json!(method.name());
            }
            written
        }
        Task::Carry(request) => json!({ "kind": "carry", "request": request_of(request) }),
        Task::Within(bound) => json!({ "kind": "within", "ms": ms(*bound) }),
        Task::Wake(wait) => json!({ "kind": "wake", "wait": wait_of(wait) }),
        Task::Keep(keep) => json!({ "kind": "keep", "keep": keep_of(keep) }),
        Task::Stop => json!({ "kind": "stop" }),
    }
}

/// What the store holds of an instance's membership (docs/adr/0117, D5).
fn kept_of(kept: &Kept) -> Value {
    json!({ "incarnation": kept.incarnation, "nonce": kept.nonce, "person": kept.person })
}

/// A change of an instance's membership the store is asked to make (docs/adr/0117, D5).
fn keep_of(keep: &Keep) -> Value {
    match keep {
        Keep::Nonce(nonce) => json!({ "kind": "nonce", "nonce": nonce }),
        Keep::Offer { incarnation, nonce } => {
            json!({ "kind": "offer", "incarnation": incarnation, "nonce": nonce })
        }
        Keep::Fenced(incarnation) => json!({ "kind": "fenced", "incarnation": incarnation }),
        Keep::Confirmed(incarnation) => {
            json!({ "kind": "confirmed", "incarnation": incarnation })
        }
    }
}

/// What a client tells of the person behind its instance.
fn person_of(event: &PersonEvent) -> Value {
    match event {
        PersonEvent::Needed => json!({ "kind": "person_needed" }),
        PersonEvent::Offered {
            nonce,
            incarnation,
            challenge,
        } => json!({
            "kind": "offered",
            "nonce": nonce,
            "incarnation": incarnation,
            "challenge": challenge,
        }),
        PersonEvent::SignedIn { incarnation } => {
            json!({ "kind": "signed_in", "incarnation": incarnation })
        }
        PersonEvent::ProofRefused { incarnation } => {
            json!({ "kind": "proof_refused", "incarnation": incarnation })
        }
        PersonEvent::NotFresh { incarnation } => {
            json!({ "kind": "not_fresh", "incarnation": incarnation })
        }
        PersonEvent::ProviderAway => json!({ "kind": "provider_away" }),
        PersonEvent::OfferEnded { incarnation } => {
            json!({ "kind": "offer_ended", "incarnation": incarnation })
        }
        PersonEvent::Ended { by } => json!({
            "kind": "person_ended",
            "by": match by {
                EndedBy::Server => "server",
                EndedBy::Confirmation => "confirmation",
                EndedBy::Leave => "leave",
            },
        }),
    }
}

fn event_of(event: &LinkEvent) -> Value {
    match event {
        LinkEvent::Ready(_) => json!({ "kind": "ready" }),
        LinkEvent::Received(_, message) => {
            json!({ "kind": "received", "message": hex(&envelope_of(message)) })
        }
        LinkEvent::Addressed(_, member, message) => json!({
            "kind": "addressed",
            "member": member,
            "message": hex(&envelope_of(message)),
        }),
        LinkEvent::Unsent(_, message, attempts) => json!({
            "kind": "unsent",
            "message": hex(&envelope_of(message)),
            "attempts": attempts_of(attempts),
        }),
        LinkEvent::Refused(_, message, attempts, status) => json!({
            "kind": "refused",
            "message": hex(&envelope_of(message)),
            "attempts": attempts_of(attempts),
            "status": status,
        }),
        LinkEvent::Expired(_, message) => {
            json!({ "kind": "expired", "message": hex(&envelope_of(message)) })
        }
        LinkEvent::Lost(_, words) => json!({ "kind": "lost", "words": words }),
        LinkEvent::Interrupted(_, words) => json!({ "kind": "interrupted", "words": words }),
        LinkEvent::Restarted(_) => json!({ "kind": "restarted" }),
        LinkEvent::Unauthenticated(_, words) => {
            json!({ "kind": "unauthenticated", "words": words })
        }
        LinkEvent::Carried(_, messages) => {
            json!({ "kind": "carried", "messages": messages_of(messages) })
        }
        LinkEvent::Fenced(_, messages) => {
            json!({ "kind": "fenced", "messages": messages_of(messages) })
        }
        LinkEvent::Notified(_, value, data) => {
            json!({ "kind": "notified", "value": value, "data": data })
        }
        LinkEvent::Unsubscribed(_, value, why) => {
            json!({ "kind": "unsubscribed", "value": value, "words": why })
        }
        LinkEvent::ValuesHeld(_, held) => json!({ "kind": "held", "held": held.saved() }),
        LinkEvent::Person(_, event) => person_of(event),
    }
}

fn effect_of(effect: &Effect) -> Value {
    match effect {
        Effect::Count(outcome) => json!({ "count": outcome.value() }),
        Effect::Tell(event) => json!({ "tell": event_of(event) }),
        Effect::Ask(lane, task) => {
            json!({ "ask": { "lane": lane_of(*lane), "task": task_of(task) } })
        }
    }
}
