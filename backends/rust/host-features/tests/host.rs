// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the reference host holds apart from the scenarios the lanes share
// (docs/SCE_HOST_FEATURES.md): its system clock, what it refuses, and what it does
// not serve.

use sce_rust_host_features::{
    AnswerSchema, ExhaustiveProvider, HttpRequest, HttpResponse, Invocation, ModelProvider,
    NamedBounds, Outcome, OutcomeClass, Params, ReferenceHost, ScriptedAnswer, ScriptedClock,
    ScriptedProvider, SystemClock, Transport, TransportFailure, ANSWER_MAX_BYTES, MODEL_GENERATE,
};

struct Unreachable;

impl Transport for Unreachable {
    fn exchange(&mut self, _: &HttpRequest) -> Result<Option<HttpResponse>, TransportFailure> {
        Err(TransportFailure::Network)
    }
}

/// A transport that fails every exchange as it was told.
struct Failing(TransportFailure);

impl Transport for Failing {
    fn exchange(&mut self, _: &HttpRequest) -> Result<Option<HttpResponse>, TransportFailure> {
        Err(self.0)
    }
}

fn done(outcome: Option<Outcome>) -> serde_json::Value {
    match outcome.expect("a standard type is served") {
        Outcome::Done(data) => serde_json::from_str(&data).expect("a result is JSON"),
        other => panic!("the host did not complete: {other:?}"),
    }
}

/// The first start of the `<invoke>` `id` of one session.
fn invocation(id: &str) -> Invocation {
    Invocation::new("session", id, 1)
}

/// A put-if's request.
fn put_if(key: &str, value: &str, expected_version: &str) -> Params {
    [
        ("key".to_string(), key.to_string()),
        ("value".to_string(), value.to_string()),
        ("expected_version".to_string(), expected_version.to_string()),
    ]
    .into()
}

/// docs/adr/0107, D4: a put-if started again under the identity it had is
/// answered with its first result and writes nothing, and a start of another
/// number, of another session or of another `<invoke>` is an operation of its
/// own.
#[test]
fn a_put_if_repeated_under_its_identity_is_answered_with_its_first_result() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    let first = Invocation::new("s1", "putif", 1);
    let wrote = done(host.start("sce-host-kv-put-if", &first, &put_if("k", "a", "0")));
    assert_eq!(wrote["written"], true);
    assert_eq!(wrote["version"], "1");

    // The repeat finds the key at version 1, which would answer `written`
    // false; it is answered as the first start was, and the store is as it was.
    let again = done(host.start("sce-host-kv-put-if", &first, &put_if("k", "a", "0")));
    assert_eq!(again, wrote);
    assert_eq!(
        host.store_entries().expect("the store in memory"),
        [("k".to_string(), "a".to_string())]
    );

    // Each of these is a new identity, judged against the store as it is.
    for other in [
        Invocation::new("s1", "putif", 2),
        Invocation::new("s2", "putif", 1),
        Invocation::new("s1", "other", 1),
    ] {
        let lost = done(host.start("sce-host-kv-put-if", &other, &put_if("k", "b", "0")));
        assert_eq!(lost["written"], false, "{other:?}");
        assert_eq!(lost["version"], "1", "{other:?}");
    }
    let next = Invocation::new("s1", "putif", 3);
    let wrote_again = done(host.start("sce-host-kv-put-if", &next, &put_if("k", "c", "1")));
    assert_eq!(wrote_again["version"], "2");

    // The host was told every start, the repeat among them, with its identity.
    let starts = host.take_starts();
    assert_eq!(starts.len(), 6);
    assert_eq!(
        (
            starts[1].session_id.as_str(),
            starts[1].id.as_str(),
            starts[1].start
        ),
        ("s1", "putif", 1)
    );
}

/// A refusal is no result: a put-if refused and asked again under the same
/// identity is judged again, and a failure is a result the repeat answers.
#[test]
fn a_put_if_keeps_its_failure_and_not_its_refusal() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    let refused = Invocation::new("s1", "putif", 1);
    assert!(matches!(
        host.start("sce-host-kv-put-if", &refused, &put_if("", "a", "0")),
        Some(Outcome::Refuse(_))
    ));
    assert!(matches!(
        host.start("sce-host-kv-put-if", &refused, &put_if("", "a", "0")),
        Some(Outcome::Refuse(_))
    ));

    host.set_quota(0);
    let failed = Invocation::new("s1", "putif", 2);
    let first = done(host.start("sce-host-kv-put-if", &failed, &put_if("k", "a", "0")));
    assert_eq!(first["error"], "quota_exceeded");
    host.set_quota(8);
    let again = done(host.start("sce-host-kv-put-if", &failed, &put_if("k", "a", "0")));
    assert_eq!(again, first, "the repeat is answered with the failure");
    assert!(host
        .store_entries()
        .expect("the store in memory")
        .is_empty());
}

/// docs/SCE_HOST_FEATURES.md, section 5: each failure a transport reports is
/// the code of the operation's closed set it names, with every other field at
/// its zero (docs/adr/0109, D4, for `destination_refused`).
#[test]
fn a_transport_failure_is_answered_with_its_own_code() {
    for (why, code) in [
        (TransportFailure::Network, "network"),
        (TransportFailure::DestinationRefused, "destination_refused"),
        (TransportFailure::ResponseTooLarge, "response_too_large"),
    ] {
        let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Failing(why));
        let request: Params = [
            ("method".to_string(), "GET".to_string()),
            (
                "url".to_string(),
                "https://api.example.com/items".to_string(),
            ),
            ("headers".to_string(), String::new()),
            ("body".to_string(), String::new()),
        ]
        .into();
        let answered = done(host.start("sce-host-http-fetch", &invocation("fetch"), &request));
        assert_eq!(answered["error"], code, "{why:?}");
        assert_eq!(answered["status"], 0, "{why:?}");
        assert_eq!(answered["body"], "", "{why:?}");
    }
}

/// A transport that answers every exchange `200` and keeps each request it was
/// given, in order.
#[derive(Default)]
struct Kept {
    sent: Vec<HttpRequest>,
}

impl Transport for Kept {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        self.sent.push(request.clone());
        Ok(Some(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: b"done".to_vec(),
        }))
    }
}

/// An exchange's request of `method` to `url`, with a body.
fn exchange(method: &str, url: &str) -> Params {
    [
        ("method".to_string(), method.to_string()),
        ("url".to_string(), url.to_string()),
        (
            "headers".to_string(),
            "Content-Type: text/plain".to_string(),
        ),
        ("body".to_string(), "one".to_string()),
    ]
    .into()
}

/// docs/adr/0150, D6: a `POST` or a `PATCH` started again by a restore may
/// follow one the server applied, and the host keeps nothing to tell, so it is
/// not sent a second time: it completes `outcome_unknown` with every other
/// field at its zero. A refusal is judged first, as for any start.
#[test]
fn a_post_or_a_patch_started_again_by_a_restore_is_not_sent_again() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Kept::default());
    for (n, method) in ["POST", "PATCH"].into_iter().enumerate() {
        let started = Invocation::new("session", "fetch", n as u64 + 1);
        let request = exchange(method, "https://api.example.com/items");
        let sent = done(host.start("sce-host-http-fetch", &started, &request));
        assert_eq!(
            (sent["error"].as_str(), sent["status"].as_u64()),
            (Some(""), Some(200))
        );
        let again = done(host.restart("sce-host-http-fetch", &started, &request));
        assert_eq!(again["error"], "outcome_unknown", "{method}");
        assert_eq!(again["status"], 0, "{method}");
        assert_eq!(again["headers"], "", "{method}");
        assert_eq!(again["body"], "", "{method}");
    }
    assert!(matches!(
        host.restart(
            "sce-host-http-fetch",
            &Invocation::new("session", "fetch", 3),
            &exchange("POST", "ftp://api.example.com/items"),
        ),
        Some(Outcome::Refuse(_))
    ));
    let sent: Vec<&str> = host
        .transport_mut()
        .sent
        .iter()
        .map(|request| request.method.as_str())
        .collect();
    assert_eq!(
        sent,
        ["POST", "PATCH"],
        "each sent once, by its first start"
    );
    assert_eq!(host.take_starts().len(), 5, "every start is recorded");
}

/// docs/adr/0150, D6: a request of an idempotent method (RFC 9110 section
/// 9.2.2) started again by a restore is sent again, as its first start sent it.
#[test]
fn a_request_of_an_idempotent_method_started_again_by_a_restore_is_sent_again() {
    for method in ["GET", "HEAD", "PUT", "DELETE", "OPTIONS"] {
        let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Kept::default());
        let request = exchange(method, "https://api.example.com/items");
        let again = done(host.restart(
            "sce-host-http-fetch",
            &Invocation::new("session", "fetch", 1),
            &request,
        ));
        assert_eq!(again["error"], "", "{method}");
        assert_eq!(again["status"], 200, "{method}");
        let sent: Vec<&str> = host
            .transport_mut()
            .sent
            .iter()
            .map(|request| request.method.as_str())
            .collect();
        assert_eq!(sent, [method]);
    }
}

/// A transport that answers every exchange `200` with the header lines and
/// the body it holds.
struct Answering {
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Transport for Answering {
    fn exchange(&mut self, _: &HttpRequest) -> Result<Option<HttpResponse>, TransportFailure> {
        Ok(Some(HttpResponse {
            status: 200,
            headers: self.headers.clone(),
            body: self.body.clone(),
        }))
    }
}

/// A `GET` of `url` with the header lines `headers` and the body `body`.
fn get(url: &str, headers: &str, body: &str) -> Params {
    [
        ("method".to_string(), "GET".to_string()),
        ("url".to_string(), url.to_string()),
        ("headers".to_string(), headers.to_string()),
        ("body".to_string(), body.to_string()),
    ]
    .into()
}

/// docs/adr/0150, D1: a host judges an exchange by the named bounds of its
/// records as the build of its machine resolved them, given as
/// `NamedBounds`, in place of numbers of its own. A response of a body of
/// 20000 bytes, past the library's `http_response_body` of 16384, fails
/// `response_too_large` at the library's numbers and is answered whole by a
/// host given `http_response_body=65536`; so are header lines past
/// `http_response_headers`, and a request past `http_url`,
/// `http_request_headers` or `http_request_body` is refused at the library's
/// numbers and sent at the moved ones. Red if `http::fetch` or
/// `http::acceptable` reads a literal in place of the host's bounds.
#[test]
fn a_build_moves_the_http_bounds_and_the_host_judges_by_them() {
    let body = "b".repeat(20000);
    let line = ("x-long".to_string(), "v".repeat(5000));
    let url = "https://api.example.com/items";
    let respond = |headers: Vec<(String, String)>| Answering {
        headers,
        body: body.as_bytes().to_vec(),
    };

    let mut library = ReferenceHost::new(Box::new(ScriptedClock::new()), respond(Vec::new()));
    let answered = done(library.start(
        "sce-host-http-fetch",
        &invocation("fetch"),
        &get(url, "", ""),
    ));
    assert_eq!(answered["error"], "response_too_large", "{answered}");
    assert_eq!(answered["body"], "", "{answered}");

    let mut moved = ReferenceHost::new(Box::new(ScriptedClock::new()), respond(Vec::new()));
    moved.set_named_bounds(NamedBounds {
        http_response_body: 65536,
        ..NamedBounds::LIBRARY
    });
    let answered = done(moved.start(
        "sce-host-http-fetch",
        &invocation("fetch"),
        &get(url, "", ""),
    ));
    assert_eq!(answered["error"], "", "{answered}");
    assert_eq!(answered["status"], 200, "{answered}");
    assert_eq!(answered["body"], body.as_str(), "{answered}");

    // Header lines of 5008 bytes, past the library's 4096.
    let mut library =
        ReferenceHost::new(Box::new(ScriptedClock::new()), respond(vec![line.clone()]));
    library.set_named_bounds(NamedBounds {
        http_response_body: 65536,
        ..NamedBounds::LIBRARY
    });
    let answered = done(library.start(
        "sce-host-http-fetch",
        &invocation("fetch"),
        &get(url, "", ""),
    ));
    assert_eq!(answered["error"], "response_too_large", "{answered}");
    let mut moved = ReferenceHost::new(Box::new(ScriptedClock::new()), respond(vec![line]));
    moved.set_named_bounds(NamedBounds {
        http_response_body: 65536,
        http_response_headers: 8192,
        ..NamedBounds::LIBRARY
    });
    let answered = done(moved.start(
        "sce-host-http-fetch",
        &invocation("fetch"),
        &get(url, "", ""),
    ));
    assert_eq!(answered["error"], "", "{answered}");
    assert_eq!(
        answered["headers"].as_str().map(str::len),
        Some("x-long: ".len() + 5000),
        "{answered}"
    );

    // A request one byte past each of its three bounds.
    let long_url = format!("{url}?q={}", "u".repeat(2049 - url.len() - 3));
    let long_headers = format!("X-Long: {}", "h".repeat(2049 - "X-Long: ".len()));
    let long_body = "r".repeat(16385);
    let requests = [
        (
            get(&long_url, "", ""),
            NamedBounds {
                http_url: 4096,
                ..NamedBounds::LIBRARY
            },
        ),
        (
            get(url, &long_headers, ""),
            NamedBounds {
                http_request_headers: 4096,
                ..NamedBounds::LIBRARY
            },
        ),
        (
            get(url, "", &long_body),
            NamedBounds {
                http_request_body: 32768,
                ..NamedBounds::LIBRARY
            },
        ),
    ];
    for (request, bounds) in requests {
        let mut library = ReferenceHost::new(Box::new(ScriptedClock::new()), Kept::default());
        assert!(
            matches!(
                library.start("sce-host-http-fetch", &invocation("fetch"), &request),
                Some(Outcome::Refuse(_))
            ),
            "{bounds:?}"
        );
        assert!(library.transport_mut().sent.is_empty(), "{bounds:?}");
        let mut moved = ReferenceHost::new(Box::new(ScriptedClock::new()), Kept::default());
        moved.set_named_bounds(bounds);
        let answered = done(moved.start("sce-host-http-fetch", &invocation("fetch"), &request));
        assert_eq!(answered["error"], "", "{bounds:?}");
        assert_eq!(moved.transport_mut().sent.len(), 1, "{bounds:?}");
    }
}

/// The system clock's monotonic reading never goes below one already answered.
#[test]
fn the_system_clock_answers_a_monotonic_reading_that_does_not_decrease() {
    let mut host = ReferenceHost::new(Box::new(SystemClock::new()), Unreachable);
    let mut last = -1i64;
    for _ in 0..50 {
        let fields = done(host.start("sce-host-clock-now", &invocation("now"), &Params::new()));
        assert_eq!(fields["error"], "");
        let mono: i64 = fields["monotonic_ms"]
            .as_str()
            .expect("digits")
            .parse()
            .expect("a number");
        assert!(
            mono >= last,
            "the monotonic reading went from {last} to {mono}"
        );
        last = mono;
    }
    #[cfg(unix)]
    assert_eq!(
        done(host.start("sce-host-clock-zone", &invocation("zone"), &Params::new()))["error"],
        ""
    );
}

#[test]
fn an_operation_outside_the_standard_set_is_not_served() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    assert!(host
        .start("x-app-host", &invocation("id"), &Params::new())
        .is_none());
}

#[test]
fn a_key_with_a_nul_is_refused() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    let params: Params = [("key".to_string(), "a\0b".to_string())].into();
    assert!(matches!(
        host.start("sce-host-kv-get", &invocation("id"), &params),
        Some(Outcome::Refuse(_))
    ));
}

/// A put-if is refused for a key with U+0000 as a get is, and writes nothing,
/// which a scenario cannot say, since a C string cannot hold the key.
#[test]
fn a_put_if_with_a_nul_in_its_key_is_refused() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    let params: Params = [
        ("key".to_string(), "a\0b".to_string()),
        ("value".to_string(), "v".to_string()),
        ("expected_version".to_string(), "0".to_string()),
    ]
    .into();
    assert!(matches!(
        host.start("sce-host-kv-put-if", &invocation("putif"), &params),
        Some(Outcome::Refuse(_))
    ));
    assert!(host
        .store_entries()
        .expect("the store in memory")
        .is_empty());
}

/// Keys are ordered by their UTF-8 bytes.
#[test]
fn keys_are_ordered_by_their_utf8_bytes() {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    for key in ["\u{FF5E}", "\u{1F600}"] {
        let params: Params = [
            ("key".to_string(), key.to_string()),
            ("value".to_string(), "v".to_string()),
        ]
        .into();
        host.start("sce-host-kv-put", &invocation("put"), &params);
    }
    let walk: Params = [
        ("after".to_string(), String::new()),
        ("prefix".to_string(), String::new()),
    ]
    .into();
    assert_eq!(
        done(host.start("sce-host-kv-next-key", &invocation("walk"), &walk))["key"],
        "\u{FF5E}"
    );
}

// ── Generated text (docs/SCE_HOST_FEATURES.md, section 6) ──

/// The table of answer schemas a machine would hand its host.
const SCHEMAS: &[AnswerSchema] = &[AnswerSchema {
    id: "urn:sce:schema:answer:1",
    json_schema: "{}",
    gbnf: "root ::= \"{}\"",
}];

/// A generation's request.
fn ask(prompt: &str, answer_schema: &str, max_tokens: &str, temperature: &str) -> Params {
    [
        ("prompt".to_string(), prompt.to_string()),
        ("answer_schema".to_string(), answer_schema.to_string()),
        ("max_tokens".to_string(), max_tokens.to_string()),
        ("temperature_milli".to_string(), temperature.to_string()),
    ]
    .into()
}

fn model_host(provider: impl ModelProvider + Send + 'static) -> ReferenceHost<Unreachable> {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    host.set_answer_schemas(SCHEMAS);
    host.set_model_provider(Box::new(provider));
    host
}

fn scripted(texts: &[&str]) -> ScriptedProvider {
    ScriptedProvider {
        answers: texts
            .iter()
            .map(|text| ScriptedAnswer {
                text: (*text).to_string(),
                finish: "stop".to_string(),
            })
            .collect(),
        constrained: true,
        ..ScriptedProvider::default()
    }
}

/// Each argument the operation does not accept is refused before the provider
/// is asked, so the answer it would give stays.
#[test]
fn a_generation_the_operation_does_not_accept_is_refused() {
    let mut host = model_host(scripted(&["kept"]));
    for (why, params) in [
        ("an empty prompt", ask("", "", "8", "0")),
        ("max_tokens zero", ask("p", "", "0", "0")),
        ("a temperature past 2000", ask("p", "", "8", "2001")),
        (
            "an id the table does not hold",
            ask("p", "urn:sce:schema:other:1", "8", "0"),
        ),
    ] {
        assert!(
            matches!(
                host.start(MODEL_GENERATE, &invocation("gen"), &params),
                Some(Outcome::Refuse(_))
            ),
            "{why} was not refused"
        );
    }
    let fields = done(host.start(
        MODEL_GENERATE,
        &invocation("gen"),
        &ask("p", "", "8", "2000"),
    ));
    assert_eq!(fields["text"], "kept", "a refusal took an answer");
}

/// A constrained provider says so only for a request that names an answer
/// schema; its tokens are bytes.
#[test]
fn a_scripted_provider_is_constrained_only_under_an_answer_schema() {
    let mut host = model_host(scripted(&["one", "two"]));
    let free = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("ab", "", "8", "0")));
    assert_eq!(free["constrained"], false);
    assert_eq!(free["error"], "");
    let held = done(host.start(
        MODEL_GENERATE,
        &invocation("gen"),
        &ask("abc", "urn:sce:schema:answer:1", "8", "0"),
    ));
    assert_eq!(held["constrained"], true);
    assert_eq!(held["prompt_tokens"], 3);
    assert_eq!(held["answer_tokens"], 3);
    assert_eq!(held["finish"], "stop");
    assert_eq!(held["model"], "scripted");
    let none = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("ab", "", "8", "0")));
    assert_eq!(none["error"], "unavailable", "no answer left");
    assert_eq!(none["text"], "");
}

/// An answer past the bound of `text` is never cut.
#[test]
fn an_answer_past_its_bound_fails_whole() {
    let long = "a".repeat(ANSWER_MAX_BYTES + 1);
    let fits = "a".repeat(ANSWER_MAX_BYTES);
    let mut host = model_host(scripted(&[&long, &fits]));
    let past = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")));
    assert_eq!(past["error"], "answer_too_large");
    let whole = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")));
    assert_eq!(whole["text"].as_str().map(str::len), Some(ANSWER_MAX_BYTES));
}

/// A prompt and `max_tokens` past the context fail and take no answer.
#[test]
fn a_generation_past_the_context_fails_and_keeps_the_answer() {
    let mut host = model_host(ScriptedProvider {
        context: 10,
        ..scripted(&["kept"])
    });
    let past = done(host.start(
        MODEL_GENERATE,
        &invocation("gen"),
        &ask("abc", "", "8", "0"),
    ));
    assert_eq!(past["error"], "context_exceeded");
    let within = done(host.start(
        MODEL_GENERATE,
        &invocation("gen"),
        &ask("abc", "", "7", "0"),
    ));
    assert_eq!(within["text"], "kept");
}

/// The exhaustive provider answers each class it is named, in order, behind the
/// host's own judgement of the request.
#[test]
fn the_exhaustive_provider_answers_each_class_in_turn() {
    let mut host = model_host(ExhaustiveProvider::new(vec![
        OutcomeClass::Answer {
            text: "t".to_string(),
            finish: "length".to_string(),
        },
        OutcomeClass::Failure("busy".to_string()),
        OutcomeClass::Refusal,
        OutcomeClass::Hold,
    ]));
    let answer = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")));
    assert_eq!(
        (answer["text"].as_str(), answer["finish"].as_str()),
        (Some("t"), Some("length"))
    );
    assert_eq!(answer["model"], "exhaustive");
    assert_eq!(answer["constrained"], false);
    let failed = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")));
    assert_eq!(failed["error"], "busy");
    assert!(matches!(
        host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")),
        Some(Outcome::Refuse(_))
    ));
    assert_eq!(
        host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")),
        Some(Outcome::Hold)
    );
    let past = done(host.start(MODEL_GENERATE, &invocation("gen"), &ask("p", "", "8", "0")));
    assert_eq!(past["error"], "unavailable", "asked past the sequence");
}
