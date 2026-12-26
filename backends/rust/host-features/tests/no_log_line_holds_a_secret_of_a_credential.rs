// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the reference host logs of an outbound credential (docs/adr/0150, D5):
// the name of the credential and what went wrong, never a secret of it. The
// token endpoint of these runs hands back what it was sent, as one that is
// misconfigured does, and every failure that writes a line is met. A binary of
// its own: the log's sink is the whole process's.

use std::sync::{Arc, Mutex};

use sce_rust_host_features::{
    provision_credential, CredentialKind, ExchangePolicy, HttpRequest, HttpResponse, Invocation,
    MemoryStore, OutboundCredential, Outcome, Params, Reading, ReferenceHost, ScriptedClock,
    Secret, TokenEndpoint, Transport, TransportFailure, HTTP_EXCHANGE,
};
use sce_rust_runtime::log;

const TOKEN_URL: &str = "https://auth.example.com/token";

/// The secrets of the credential, each a text no other part of a line holds.
const CLIENT_SECRET: &str = "swordfish-client";
const REFRESH_TOKEN: &str = "swordfish-grant";

/// Every line the process logs.
struct Lines(Mutex<Vec<String>>);

static LINES: Lines = Lines(Mutex::new(Vec::new()));

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        self.0
            .lock()
            .expect("the lines")
            .push(record.args().to_string());
    }

    fn flush(&self) {}
}

/// What the token endpoint of a run answers.
#[derive(Clone, Copy)]
enum Answer {
    /// No answer.
    Silent,
    /// `400` by this code, described by the request it was sent.
    Refused(&'static str),
    /// `400`, with the request it was sent as its `error`.
    Echoed,
    /// `200`, with the request it was sent and no JSON.
    NoJson,
    /// `200`, a token of another type than `Bearer`.
    NoBearer,
}

struct Wire(Answer);

impl Transport for Wire {
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        assert_eq!(request.url, TOKEN_URL, "no request is presented a token");
        assert!(request.body.contains(REFRESH_TOKEN));
        let answered = |status: u16, body: String| {
            Ok(Some(HttpResponse {
                status,
                headers: Vec::new(),
                body: body.into_bytes(),
            }))
        };
        match self.0 {
            Answer::Silent => Err(TransportFailure::Network),
            Answer::Refused(code) => answered(
                400,
                serde_json::json!({ "error": code, "error_description": request.body }).to_string(),
            ),
            Answer::Echoed => answered(
                400,
                serde_json::json!({ "error": request.body }).to_string(),
            ),
            Answer::NoJson => answered(200, request.body.clone()),
            Answer::NoBearer => answered(
                200,
                serde_json::json!({ "access_token": REFRESH_TOKEN, "token_type": "mac" })
                    .to_string(),
            ),
        }
    }
}

/// The lines an exchange that presents the credential logs, its endpoint
/// answering `answer`.
fn lines_of(answer: Answer) -> Vec<String> {
    let store = Arc::new(MemoryStore::new());
    let clock = Arc::new(Mutex::new(ScriptedClock {
        reading: Some(Reading {
            utc_ms: 1_767_225_600_000,
            monotonic_ms: 0,
        }),
        ..ScriptedClock::new()
    }));
    let secret = Secret::new(CLIENT_SECRET);
    let given = Secret::new(REFRESH_TOKEN);
    provision_credential(&*store, "tracker", &secret, Some(&given)).expect("provisioned");
    let mut host = ReferenceHost::new(Box::new(clock), Wire(answer));
    host.set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));
    host.set_outbound_credential_store(store);
    let kind = CredentialKind::Refresh {
        endpoint: TokenEndpoint {
            url: TOKEN_URL.to_string(),
            client_id: "desk".to_string(),
            refresh_before_s: 60,
        },
    };
    host.set_outbound_credentials(OutboundCredential::new(
        "tracker",
        kind,
        &["https://tracker.example.com"],
    ));
    let request: Params = [
        ("method", "GET"),
        ("url", "https://tracker.example.com/items"),
        ("headers", ""),
        ("body", ""),
        ("retry_max", "0"),
        ("retry_initial_ms", "100"),
        ("retry_max_ms", "100"),
        ("retry_multiplier_milli", "1000"),
        ("idempotent", "false"),
        ("credential", "tracker"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect();
    let started = Invocation::new("session-1", "read", 1).incarnated([0x11; 16]);
    let Some(Outcome::Done(record)) = host.start(HTTP_EXCHANGE, &started, &request) else {
        panic!("the exchange completes");
    };
    assert!(record.contains("credential_unavailable"), "{record}");
    assert!(!record.contains("swordfish"), "{record}");
    std::mem::take(&mut *LINES.0.lock().expect("the lines"))
}

/// Red if a line repeats what the endpoint wrote where a code of OAuth 2.0
/// belongs, or a secret the host sent.
#[test]
fn a_refresh_that_fails_is_logged_by_the_credentials_name() {
    log::set_logger(&LINES).expect("nothing else of this binary logs");
    log::set_max_level(log::LevelFilter::Trace);
    for (answer, said) in [
        (Answer::Silent, "did not answer"),
        (Answer::Refused("invalid_grant"), "400 invalid_grant"),
        (Answer::Echoed, "400 and no error code"),
        (Answer::NoJson, "no JSON object"),
        (Answer::NoBearer, "no bearer token"),
    ] {
        let lines = lines_of(answer);
        assert!(
            lines
                .iter()
                .any(|line| line.contains("tracker") && line.contains(said)),
            "{said}: {lines:?}"
        );
        assert!(
            lines.iter().all(|line| !line.contains("swordfish")),
            "{lines:?}"
        );
    }
}
