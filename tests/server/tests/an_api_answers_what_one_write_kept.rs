// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine that speaks its own protocol to another system's client over HTTP (docs/adr/0238,
//! step 8): the register (tests/server/documents/register.scxml), served by the program the
//! generator writes for tests/server/deployments/register, which holds no code beside it.
//!
//! What it holds is that the change a request makes and the observation that says it are one
//! write, that the client is answered after that write and never before, and that a request which
//! changes nothing is answered with no write at all.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sce_rust_crypto::secret_file;
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::SqliteStore;
use sce_server_suite::api::{Answer, Api};
use sce_server_suite::draw::{seed_for, Draw};
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::protocol::{Halt, Report, Stage, TRANSPORT};
use sce_server_suite::pulling::{read_stream, Kept};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::{count_from, KILLS_VARIABLE};

/// The server (tests/server/deployments/register).
const SERVER: Program = sce_server_suite::program!(register);

/// The address its deployment declares, and the observed stream the register says its changes into.
const LISTEN: &str = "127.0.0.1:9441";
const STREAM: &str = "tracked";

/// The tokens its configuration places: the client is changed over from the first to the second.
const TOKENS: [&str; 2] = ["the-old-token", "the-new-token"];

/// How long a server may take to say it serves, to report what it did, and to stop.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long an exchange may take before the client gives up on it. A server that halted answers
/// nothing, and the scenario asks the same again of the next one.
const EXCHANGE: Duration = Duration::from_secs(2);

/// How many times the server is killed, unless the environment says otherwise: at each stage of a
/// session's work twice.
const KILLS: u64 = 10;

/// How many items the campaign changes, in turn.
const ITEMS: usize = 3;

/// How many changes the last server takes, after those the killed ones took.
const LAST: usize = 6;

/// The server over the store of `scratch`, its tokens in files of their own beside it.
fn options(scratch: &Scratch) -> ServerOptions {
    let files: Vec<String> = TOKENS
        .iter()
        .map(|token| {
            let name = format!("{token}.secret");
            secret_file::create(&scratch.path().join(&name), &name, token.as_bytes())
                .unwrap_or_else(|error| panic!("{error}"));
            format!(r#"{{"file": "{name}"}}"#)
        })
        .collect();
    ServerOptions {
        listeners: vec![(LISTEN, format!(r#""tokens": [{}]"#, files.join(", ")))],
        ..ServerOptions::new(SERVER, scratch.store())
    }
}

/// The client of `server` once it serves, which shows `token`.
fn client_of(server: &ServerProcess, token: &str) -> Api {
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|error| panic!("{error}"));
    Api {
        address: server
            .address(LISTEN)
            .unwrap_or_else(|error| panic!("{error}")),
        token: Some(token.to_string()),
        patience: EXCHANGE,
    }
}

/// The text `answer`'s body holds as `name`.
fn text_of(answer: &Answer, name: &str) -> String {
    match json::parse(&answer.body).map(|body| body.member(name).cloned()) {
        Ok(Some(Value::Text(text))) => text,
        other => panic!("{answer:?} holds {other:?} as {name}"),
    }
}

/// The headers a request carries, each a name and a value.
type Headers<'a> = &'a [(&'a str, &'a str)];

/// The answer of a server that is well.
fn asked(api: &Api, request: &str, headers: Headers<'_>, body: &str) -> Answer {
    api.ask(request, headers, body)
        .unwrap_or_else(|error| panic!("{request}: {error}"))
}

/// The change `n` of the campaign: the item, the state it gives it, and the version it makes.
fn change(n: usize) -> (String, String, usize) {
    (format!("i{}", n % ITEMS), format!("s{n}"), n / ITEMS + 1)
}

/// Whether `server` reported that it reached its halt, of what it reported and was not read yet.
fn halted(server: &ServerProcess) -> Option<Halt> {
    std::iter::from_fn(|| server.report_within(Duration::ZERO)).find_map(|reported| match reported
        .report
    {
        Report::Halted(halt) => Some(halt),
        _ => None,
    })
}

/// The entries of the stream in the store of `scratch`, whose server was ended.
fn entries(scratch: &Scratch) -> Vec<Kept> {
    let file = SqliteStore::open(scratch.store()).expect("the store the servers kept");
    read_stream(&file, STREAM).unwrap_or_else(|error| panic!("{error}"))
}

/// Assert that `entries` are the first changes of the campaign, each once and in its order.
fn hold_the_first_changes(entries: &[Kept], context: &str) {
    for (n, kept) in entries.iter().enumerate() {
        let (item, state, version) = change(n);
        assert_eq!(
            (&kept.origin, &kept.change.item, &kept.change.state),
            (&item, &item, &state),
            "entry {n}; {context}"
        );
        assert_eq!(
            kept.version,
            version.to_string().into_bytes(),
            "entry {n}; {context}"
        );
        assert_eq!(
            kept.valid_ms,
            Some(kept.change.at_ms),
            "entry {n}; {context}"
        );
    }
}

/// A server killed at every stage of a session's work: what its client was answered is in the
/// stream, what the stream holds is the state the next server serves, and a request asked again
/// adds no entry. Red if the observation and the state are two writes, if the answer leaves before
/// the write is durable, or if a request that comes again is said again.
#[test]
fn a_change_and_its_observation_are_one_write_a_client_is_answered_after() {
    let name = "a_change_and_its_observation_are_one_write_a_client_is_answered_after";
    let seed = seed_for(name);
    let mut draw = Draw::new(seed);
    let scratch = Scratch::new("register");
    let options = options(&scratch);
    let kills = count_from(KILLS_VARIABLE, KILLS);

    // How many changes the client was answered, and the halts the servers reached.
    let mut answered = 0;
    let mut reached: Vec<Halt> = Vec::new();
    for life in 0..kills {
        let stage = TRANSPORT[usize::try_from(life).unwrap_or(0) % TRANSPORT.len()];
        let halt = Halt {
            stage,
            // The one session is loaded once in the life of a server.
            at: match stage {
                Stage::Load => 1,
                _ => draw.between(1, 7),
            },
        };
        let context = format!("life {life}, halted at {halt}, seed {seed}");
        let before = entries_if_any(&scratch, life);
        let server = ServerProcess::start(&ServerOptions {
            halt: Some(halt),
            ..options.clone()
        })
        .unwrap_or_else(|error| panic!("{error}; {context}"));
        let api = client_of(&server, TOKENS[0]);
        let deadline = Instant::now() + PATIENCE;

        // What the server restored is what the stream says, item by item.
        let mut shown = 0;
        // The change being asked for may have been carried out by an exchange that was not answered.
        let mut unsure = false;
        let reached_now = loop {
            assert!(Instant::now() < deadline, "no halt in time; {context}");
            let answer = if shown < ITEMS {
                let item = format!("i{shown}");
                api.ask(&format!("GET /register/items/{item}"), &[], "")
                    .map(|answer| {
                        shows_the_last_entry(&answer, &item, &before, &context);
                        shown += 1;
                    })
            } else {
                let (item, state, version) = change(answered);
                api.ask(
                    &format!("PUT /register/items/{item}"),
                    &[],
                    &format!(r#"{{"state": "{state}"}}"#),
                )
                .map(|answer| {
                    let kept = answered < before.len();
                    let made = if version == 1 && !kept { 201 } else { 200 };
                    assert!(
                        answer.status == made || (unsure && answer.status == 200),
                        "{answer:?} to change {answered}; {context}"
                    );
                    assert_eq!(text_of(&answer, "state"), state, "{context}");
                    assert_eq!(
                        answer.header("etag"),
                        Some(format!("\"{version}\"").as_str()),
                        "{context}"
                    );
                    answered += 1;
                    unsure = false;
                })
            };
            if answer.is_err() {
                unsure = true;
                if let Some(halt) = halted(&server) {
                    break halt;
                }
            }
        };
        reached.push(reached_now);
        server.kill();

        let kept = entries(&scratch);
        hold_the_first_changes(&kept, &context);
        assert!(
            (answered..=answered + 1).contains(&kept.len()),
            "{answered} changes were answered, and the stream holds {}; {context}",
            kept.len()
        );
    }
    for stage in TRANSPORT.iter().take(usize::try_from(kills).unwrap_or(0)) {
        assert!(
            reached.iter().any(|halt| halt.stage == *stage),
            "no server was killed at {}: {reached:?}; seed {seed}",
            stage.name()
        );
    }

    let server = ServerProcess::start(&options).expect("the last server");
    let api = client_of(&server, TOKENS[0]);
    let total = answered + LAST;
    for n in answered..total {
        let (item, state, _) = change(n);
        let answer = asked(
            &api,
            &format!("PUT /register/items/{item}"),
            &[],
            &format!(r#"{{"state": "{state}"}}"#),
        );
        assert!(
            matches!(answer.status, 200 | 201),
            "{answer:?}; seed {seed}"
        );
    }
    let reports = server.stop(PATIENCE).reported();
    assert!(
        !reports
            .iter()
            .any(|reported| matches!(reported.report, Report::Error(_))),
        "{reports:?}"
    );
    let kept = entries(&scratch);
    hold_the_first_changes(&kept, &format!("seed {seed}"));
    assert_eq!(kept.len(), total, "each change once; seed {seed}");
}

/// The entries the store holds before the life `life` starts: none before the first, which makes
/// the store.
fn entries_if_any(scratch: &Scratch, life: u64) -> Vec<Kept> {
    if life == 0 {
        Vec::new()
    } else {
        entries(scratch)
    }
}

/// Assert that `answer` shows `item` as the last of its entries in `before` left it, or says that
/// there is none.
fn shows_the_last_entry(answer: &Answer, item: &str, before: &[Kept], context: &str) {
    let last: BTreeMap<&str, &Kept> = before
        .iter()
        .map(|kept| (kept.origin.as_str(), kept))
        .collect();
    match last.get(item) {
        None => assert_eq!(answer.status, 404, "{answer:?}; {context}"),
        Some(kept) => {
            assert_eq!(answer.status, 200, "{answer:?}; {context}");
            assert_eq!(text_of(answer, "item"), item, "{context}");
            assert_eq!(text_of(answer, "state"), kept.change.state, "{context}");
            let version = String::from_utf8_lossy(&kept.version);
            assert_eq!(
                answer.header("etag"),
                Some(format!("\"{version}\"").as_str()),
                "{context}"
            );
        }
    }
}

/// The versions of the checkpoints `server` says it wrote: waits for the first, and then for a
/// quiet moment. A server says a write before it lets go what waited for it, so what it wrote for
/// an answer the client has is said already.
fn written(server: &ServerProcess) -> Vec<u64> {
    let mut versions = Vec::new();
    while let Some(reported) = server.report_within(if versions.is_empty() {
        PATIENCE
    } else {
        Duration::from_millis(300)
    }) {
        match reported.report {
            Report::Wrote { version, .. } => versions.push(version),
            Report::Error(text) => panic!("{text}"),
            _ => {}
        }
    }
    versions
}

/// A client looks an item up, asks again for what is so already, and asks for what it is refused:
/// each is answered, the store is written by none of them, and the stream gains nothing. Red if a
/// run that changed nothing is written, or if the document leaves anything of a request behind.
#[test]
fn a_request_that_changes_nothing_is_answered_with_no_write() {
    let scratch = Scratch::new("register-unwritten");
    let server = ServerProcess::start(&options(&scratch)).expect("the server");
    let api = client_of(&server, TOKENS[0]);
    let open = r#"{"state": "open"}"#;

    assert_eq!(asked(&api, "PUT /register/items/a", &[], open).status, 201);
    let first = written(&server);
    assert_eq!(first.len(), 1, "one request, one write: {first:?}");

    for _ in 0..5 {
        let looked = asked(&api, "GET /register/items/a", &[], "");
        assert_eq!(looked.status, 200);
        assert_eq!(text_of(&looked, "state"), "open");
        assert_eq!(asked(&api, "PUT /register/items/a", &[], open).status, 200);
        assert_eq!(asked(&api, "GET /register/items/b", &[], "").status, 404);
    }
    let closed = r#"{"state": "closed"}"#;
    let long = format!("GET /register/items/{}", "a".repeat(33));
    let refused: [(&str, Headers<'_>, &str, u16); 9] = [
        // The register holds the first version, and the client names another.
        (
            "PUT /register/items/a",
            &[("if-match", "\"2\"")],
            closed,
            412,
        ),
        // No version of an item that is not there is met, and neither is that there is one.
        ("PUT /register/items/b", &[("if-match", "*")], closed, 412),
        ("PUT /register/items/a", &[], r#"{"state": 7}"#, 400),
        ("PUT /register/items/a", &[], r#"{"state": "#, 400),
        ("PUT /register/items/a", &[], "", 400),
        ("DELETE /register/items/a", &[], "", 405),
        ("GET /register/items", &[], "", 404),
        ("GET /register/shelves/a", &[], "", 404),
        (long.as_str(), &[], "", 404),
    ];
    for (request, headers, body, status) in refused {
        let answer = asked(&api, request, headers, body);
        assert_eq!(answer.status, status, "{request} {body}: {answer:?}");
        assert_eq!(answer.body, "", "{request} {body}");
    }

    let met = asked(
        &api,
        "PUT /register/items/a",
        &[("if-match", "\"7\", \"1\"")],
        closed,
    );
    assert_eq!((met.status, met.header("etag")), (200, Some("\"2\"")));
    let then = written(&server);
    assert_eq!(
        then,
        [first[0] + 1],
        "the one change after {first:?} is the one write"
    );

    server.stop(PATIENCE);
    let kept: Vec<(String, String)> = entries(&scratch)
        .into_iter()
        .map(|kept| (kept.origin, kept.change.state))
        .collect();
    let said = |state: &str| ("a".to_string(), state.to_string());
    assert_eq!(kept, [said("open"), said("closed")]);
}

/// The register holds eight items, the bound its document names `register_items`: a ninth is
/// refused `507`, the eight stay as they were, and one of them is still changed. Red if the item
/// is dropped without a word, or if a full register refuses more than it has to.
#[test]
fn an_item_past_the_registers_bound_is_refused_and_said_nowhere() {
    let scratch = Scratch::new("register-full");
    let server = ServerProcess::start(&options(&scratch)).expect("the server");
    let api = client_of(&server, TOKENS[0]);
    let put = |item: usize, state: &str| {
        asked(
            &api,
            &format!("PUT /register/items/i{item}"),
            &[],
            &format!(r#"{{"state": "{state}"}}"#),
        )
        .status
    };
    for item in 0..8 {
        assert_eq!(put(item, "open"), 201);
    }
    assert_eq!(put(8, "open"), 507);
    assert_eq!(put(8, "open"), 507);
    assert_eq!(asked(&api, "GET /register/items/i8", &[], "").status, 404);
    assert_eq!(put(7, "closed"), 200);
    server.stop(PATIENCE);
    let kept = entries(&scratch);
    assert_eq!(kept.len(), 9, "{kept:?}");
    assert!(kept.iter().all(|kept| kept.origin != "i8"), "{kept:?}");
}

/// A client is taken with either token the configuration places, so that it is changed over from
/// the old to the new while the server runs, and with no other. Red if one token alone is read, or
/// if a client that shows none is asked nothing.
#[test]
fn a_client_is_taken_with_each_token_the_configuration_places() {
    let scratch = Scratch::new("register-tokens");
    let server = ServerProcess::start(&options(&scratch)).expect("the server");
    let api = client_of(&server, TOKENS[0]);
    let look = |token: Option<&str>| {
        let api = Api {
            token: token.map(str::to_string),
            ..api.clone()
        };
        asked(&api, "GET /register/items/a", &[], "")
    };
    for token in TOKENS {
        assert_eq!(look(Some(token)).status, 404, "{token}");
    }
    for token in [None, Some("another-token"), Some("the-old-token2")] {
        let refused = look(token);
        assert_eq!(refused.status, 401, "{token:?}");
        assert_eq!(refused.header("www-authenticate"), Some("Bearer"));
    }
    server.stop(PATIENCE);
}
