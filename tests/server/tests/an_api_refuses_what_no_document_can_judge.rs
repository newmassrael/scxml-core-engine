// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE-VERIFIES: mesh-23.2 mesh-23.4

//! What a server answers a client of HTTP by itself, without telling the machine (SCE_MESH.md
//! section 23.4): every request of its table a client can make, asked of the program the generator
//! writes for tests/server/deployments/register_limited.
//!
//! The table is an order, and the first of it that refuses is the answer. So each request here is
//! at fault in what stands below its own row as well, as far as one request can be: a check that is
//! left out, or asked in another place, answers with another status. The machine is a register that
//! would carry out what it is told, so at the end it is seen to have been told nothing.

use std::net::{Ipv4Addr, SocketAddr};
use std::thread;
use std::time::{Duration, Instant};

use sce_rust_crypto::secret_file;
use sce_server_suite::api::{Answer, Api};
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::protocol::{Halt, Report, Stage};
use sce_server_suite::scratch::Scratch;

/// The server (tests/server/deployments/register_limited).
const SERVER: Program = sce_server_suite::program!(register_limited);

/// The address its deployment declares, and what the deployment holds a client to: how many
/// requests of one address it takes, how many of them without its token, and how long a body is.
const LISTEN: &str = "127.0.0.1:9441";
const REQUESTS: usize = 8;
const FAILURES: usize = 2;
const BODY_BYTES: usize = 64;

/// The token its configuration places.
const TOKEN: &str = "the-token";

/// How long a server may take to say it serves and to stop, and an exchange to be answered.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the server of the table gives a body to arrive: longer than the other requests of its
/// scenario take while two bodies are waited for.
const BODY_WITHIN: Duration = Duration::from_secs(5);

/// How many requests that server takes at once.
const AT_ONCE: usize = 2;

/// The headers a request carries, each a name and a value.
type Headers<'a> = &'a [(&'a str, &'a str)];

/// The server over the store of `scratch`, which serves until `halt`, with `bounds` beside its
/// token, as JSON writes members.
fn start(scratch: &Scratch, halt: Option<Halt>, bounds: &str) -> ServerProcess {
    let token = scratch.path().join("token");
    // A server started again over a store reads the file the first one was given.
    if !token.exists() {
        secret_file::create(&token, "token", TOKEN.as_bytes())
            .unwrap_or_else(|error| panic!("{error}"));
    }
    let server = ServerProcess::start(&ServerOptions {
        halt,
        listeners: vec![(
            LISTEN,
            format!(r#""tokens": [{{"file": "token"}}]{bounds}"#),
        )],
        ..ServerOptions::new(SERVER, scratch.store())
    })
    .expect("the server");
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|error| panic!("{error}"));
    server
}

/// Clients of one server, each with an address of its own.
struct Clients {
    server: SocketAddr,
    made: u32,
}

/// One of them: the address the proxy names it by, and the token it shows.
struct Client {
    api: Api,
    forwarded: String,
}

impl Clients {
    fn of(server: &ServerProcess) -> Clients {
        Clients {
            server: server
                .address(LISTEN)
                .unwrap_or_else(|error| panic!("{error}")),
            made: 0,
        }
    }

    /// A client no request came from yet, which shows `token`.
    fn showing(&mut self, token: Option<&str>) -> Client {
        self.made += 1;
        Client {
            api: Api {
                address: self.server,
                token: token.map(str::to_string),
                patience: PATIENCE,
            },
            // One of 198.18.0.0/15, kept for tests of a network (RFC 2544), where the deployment
            // has no proxy.
            forwarded: format!("for={}", Ipv4Addr::from(0xc612_0000 + self.made)),
        }
    }

    /// A client the server takes.
    fn known(&mut self) -> Client {
        self.showing(Some(TOKEN))
    }
}

impl Client {
    fn ask(&self, request: &str, headers: Headers<'_>, body: &str) -> Answer {
        let mut all = vec![("forwarded", self.forwarded.as_str())];
        all.extend_from_slice(headers);
        self.api
            .ask(request, &all, body)
            .unwrap_or_else(|error| panic!("{request}: {error}"))
    }

    /// The head of `request` with the client's own headers, without its end.
    fn head(&self, request: &str) -> String {
        format!(
            "{request} HTTP/1.1\r\nhost: {}\r\nforwarded: {}\r\nauthorization: Bearer {TOKEN}\r\n",
            self.api.address, self.forwarded
        )
    }
}

/// Assert that `answer` is one of the server's own: of `status`, with an empty body, the scheme the
/// server takes beside a `401` alone, and how long to wait beside a `429` and a `503` alone.
fn own(answer: &Answer, status: u16, asked: &str) {
    assert_eq!(answer.status, status, "{asked}: {answer:?}");
    assert_eq!(answer.header("content-length"), Some("0"), "{asked}");
    assert_eq!(answer.body, "", "{asked}");
    assert_eq!(
        answer.header("www-authenticate"),
        (status == 401).then_some("Bearer"),
        "{asked}"
    );
    let wait = answer.header("retry-after").map(|wait| {
        wait.parse::<u64>()
            .unwrap_or_else(|error| panic!("{asked}: Retry-After {wait}: {error}"))
    });
    assert_eq!(
        wait.is_some_and(|seconds| seconds > 0),
        matches!(status, 429 | 503),
        "{asked}: {answer:?}"
    );
}

/// Every row of the table but a server that is stopping, in its order. Red if a row is left
/// out, answered by another status or asked before one that stands above it, if an answer says no
/// wait or no scheme, or if the machine is told a request the server refused.
#[test]
fn each_request_is_refused_by_the_first_row_at_fault() {
    let scratch = Scratch::new("register-limited");
    let server = start(
        &scratch,
        None,
        &format!(
            r#", "max_requests": {AT_ONCE}, "body_timeout_ms": {}"#,
            BODY_WITHIN.as_millis()
        ),
    );
    server.await_begun(PATIENCE);
    let mut clients = Clients::of(&server);

    // What is at fault in each row, for the requests of the rows above it.
    let method = "M".repeat(17);
    let segment = "s".repeat(257);
    let tag = format!("\"{}\"", "t".repeat(127));
    let long_type = "t".repeat(129);
    // A change the register would make, were it told, and one longer than the server takes.
    let open = r#"{"state": "open"}"#;
    let long_body = format!("{open}{}", " ".repeat(BODY_BYTES));
    let no_list: Headers<'_> = &[("if-match", "7")];
    let everything = format!("{method} /register/%zz");

    // The rate of an address: counted for whatever it asks, and refused before the path is looked
    // at.
    let many = clients.showing(None);
    for n in 0..REQUESTS {
        own(&many.ask("GET /elsewhere", &[], ""), 404, &format!("{n}"));
    }
    let elsewhere = format!("{method} /elsewhere/%zz");
    own(&many.ask(&elsewhere, no_list, &long_body), 429, "a rate");

    // A path that is not the binding's: told to a client without a token too.
    let stranger = clients.showing(None);
    for path in ["/elsewhere/%zz", "/", "/registers", "/Register/items/a"] {
        let request = format!("{method} {path}");
        own(&stranger.ask(&request, no_list, &long_body), 404, &request);
    }

    // As many requests as the server takes at once, each held by the body it says it has: one is
    // counted once the server waits for that body, which it says (RFC 9110, section 10.1.1).
    let mut held = Vec::new();
    for _ in 0..AT_ONCE {
        let client = clients.known();
        let mut connection = client.api.connect().expect("a connection");
        let head = client.head("PUT /register/items/a");
        connection
            .say(&format!(
                "{head}content-length: {}\r\nexpect: 100-continue\r\n\r\n",
                open.len()
            ))
            .expect("the head of a request");
        let interim = connection.answer().expect("the word to go on");
        assert_eq!(interim.status, 100, "{interim:?}");
        connection.say(&open[1..]).expect("a part of the body");
        held.push(connection);
    }
    let one_more = clients.showing(None);
    own(
        &one_more.ask(&everything, no_list, &long_body),
        503,
        "one more in flight",
    );
    // Neither body arrives in its time.
    for connection in &mut held {
        let answer = connection.answer().expect("an answer to half a body");
        own(&answer, 408, "half a body");
    }
    drop(held);

    // The rate of an address's failed authentications, past which its good token is not looked at.
    let guesser = clients.showing(Some("a-guess"));
    for n in 0..FAILURES {
        let failed = guesser.ask(&everything, no_list, &long_body);
        own(&failed, 401, &format!("guess {n}"));
    }
    let guessed = Client {
        api: Api {
            token: Some(TOKEN.to_string()),
            ..guesser.api.clone()
        },
        ..guesser
    };
    own(
        &guessed.ask("PUT /register/items/a", &[], open),
        429,
        "the token after the guesses",
    );

    // None of the tokens.
    for token in [None, Some("another"), Some("the-token2")] {
        let failed = clients.showing(token).ask(&everything, no_list, &long_body);
        own(&failed, 401, &format!("{token:?}"));
    }
    let basic = clients.showing(None).ask(
        &everything,
        &[("authorization", &format!("Basic {TOKEN}"))],
        &long_body,
    );
    own(&basic, 401, "another scheme");

    // What a method, a target and a header say, in the order the server reads them, each before
    // the length of the body.
    let item = "PUT /register/items/a";
    let with = |target: &str| format!("PUT /register/{target}");
    let parameters = |count: usize| with(&format!("a?{}", vec!["n=v"; count].join("&")));
    let two_types: Headers<'_> = &[("content-type", "a/b"), ("content-type", "a/b")];
    let rows: [(String, Headers<'_>, u16); 26] = [
        (everything.clone(), no_list, 501),
        (with("1/2/3/4/5/6/7/8/%zz"), no_list, 414),
        (with(&format!("{segment}/%zz")), no_list, 414),
        (parameters(17), no_list, 414),
        (with(&format!("a?{}=v&%zz", "n".repeat(65))), no_list, 414),
        (with(&format!("a?n={}&%zz", "v".repeat(2049))), no_list, 414),
        // A target that is no text, before a header past the record.
        (with("%zz"), &[("if-match", &tag)], 400),
        (with("a%2"), &[("if-match", &tag)], 400),
        (with("%ff"), &[("if-match", &tag)], 400),
        (with("a%00b"), &[("if-match", &tag)], 400),
        (with("a?%zz"), &[("if-match", &tag)], 400),
        (with("a?n=%ff"), &[("if-match", &tag)], 400),
        // A conditional header that is no list of entity tags, before the one read after it.
        (
            item.to_string(),
            &[("if-match", "7"), ("if-none-match", &tag)],
            400,
        ),
        (
            item.to_string(),
            &[("if-match", "*, \"1\""), ("if-none-match", &tag)],
            400,
        ),
        (
            item.to_string(),
            &[("if-match", ""), ("if-none-match", &tag)],
            400,
        ),
        (
            item.to_string(),
            &[("if-none-match", "\"1"), ("content-type", &long_type)],
            400,
        ),
        // One past the record, before one read after it that is no text.
        (
            item.to_string(),
            &[("if-match", &tag), ("if-none-match", "7")],
            431,
        ),
        (
            item.to_string(),
            &[
                (
                    "if-match",
                    "\"1\",\"2\",\"3\",\"4\",\"5\",\"6\",\"7\",\"8\",\"9\"",
                ),
                ("if-none-match", "7"),
            ],
            431,
        ),
        (
            item.to_string(),
            &[
                ("if-none-match", &tag),
                ("content-type", "a/b"),
                ("content-type", "a/b"),
            ],
            431,
        ),
        // The media type, before the length of the body.
        (item.to_string(), two_types, 400),
        (item.to_string(), &[("content-type", "a/\u{e9}")], 400),
        (item.to_string(), &[("content-type", &long_type)], 431),
        // The length of the body alone: what one byte less is answered is the machine's.
        (item.to_string(), &[], 413),
        (with("items"), &[], 413),
        (with("shelves/a"), &[("if-match", "*")], 413),
        (with("items/a?n=v"), &[("content-type", "a/b")], 413),
    ];
    for rows in rows.chunks(REQUESTS) {
        let client = clients.known();
        for (request, headers, status) in rows {
            let answer = client.ask(request, headers, &long_body);
            own(&answer, *status, &format!("{request} {headers:?}"));
        }
    }
    // A body whose length is said by its chunks alone.
    let client = clients.known();
    let mut streamed = client.api.connect().expect("a connection");
    let head = client.head(item);
    streamed
        .say(&format!(
            "{head}transfer-encoding: chunked\r\n\r\n{:x}\r\n{long_body}\r\n",
            long_body.len()
        ))
        .expect("a request in chunks");
    let answer = streamed.answer().expect("an answer to it");
    own(&answer, 413, "a body in chunks");

    // The machine was told none of them: the first change it makes is this one.
    let first = clients.known().ask(item, &[], open);
    assert_eq!((first.status, first.header("etag")), (201, Some("\"1\"")));
    let written = server.written(PATIENCE);
    assert_eq!(written.len(), 1, "the one change: {written:?}");
    server.stop(PATIENCE);
}

/// A machine that says nothing within `answer_ms` is answered for by the server, which gives no
/// answer the machine did not keep: here the run is done and its write, the second after the one the
/// register's session started with, is about to be made. The client learns what became of its
/// request by asking again. Red if the client is left to wait, or is told what the run said before
/// it is kept.
#[test]
fn a_machine_that_says_nothing_in_its_time_is_answered_for() {
    let scratch = Scratch::new("register-unanswered");
    let open = r#"{"state": "open"}"#;
    let halt = Halt {
        stage: Stage::CheckpointBefore,
        at: 2,
    };
    let server = start(&scratch, Some(halt), "");
    server.await_begun(PATIENCE);
    let answer = Clients::of(&server)
        .known()
        .ask("PUT /register/items/a", &[], open);
    own(&answer, 503, "no answer in its time");
    assert_eq!(server.halted(), Some(halt));
    server.kill();

    let server = start(&scratch, None, "");
    let client = Clients::of(&server).known();
    assert_eq!(client.ask("GET /register/items/a", &[], "").status, 404);
    let again = client.ask("PUT /register/items/a", &[], open);
    assert_eq!((again.status, again.header("etag")), (201, Some("\"1\"")));
    server.stop(PATIENCE);
}

/// A server that is stopping refuses what comes over a connection it holds open, before anything is
/// asked of the request, and answers the one it had taken in. Red if a stopping server takes a
/// request, whose answer its end would cut off, or leaves the client without the word to wait.
#[test]
fn a_server_that_is_stopping_takes_no_request() {
    let scratch = Scratch::new("register-stopping");
    let server = start(&scratch, None, "");
    let mut clients = Clients::of(&server);
    let open = r#"{"state": "open"}"#;

    // The request that keeps the server from its end: its body has not come.
    let client = clients.known();
    let mut held = client.api.connect().expect("a connection");
    let head = client.head("PUT /register/items/a");
    held.say(&format!(
        "{head}content-length: {}\r\nexpect: 100-continue\r\n\r\n",
        open.len()
    ))
    .expect("the head of a request");
    assert_eq!(held.answer().expect("the word to go on").status, 100);
    // A connection open before the stop, since the server accepts none after it.
    let mut kept = client.api.connect().expect("a connection");

    thread::scope(|scope| {
        let stopping = scope.spawn(|| server.stop(PATIENCE));
        let deadline = Instant::now() + PATIENCE;
        loop {
            // Until the signal reached the server the request is one of a client without a token,
            // from an address of its own each time.
            let stranger = clients.showing(None);
            let head = stranger
                .head("PUT /register/%zz")
                .replace(TOKEN, "another-token");
            kept.say(&format!("{head}content-length: 0\r\n\r\n"))
                .expect("a request over the connection");
            let answer = kept.answer().expect("an answer over the connection");
            if answer.status == 503 {
                own(&answer, 503, "a server that is stopping");
                break;
            }
            own(&answer, 401, "a server that is not stopping yet");
            assert!(Instant::now() < deadline, "the server did not stop");
            thread::sleep(Duration::from_millis(50));
        }
        held.say(open).expect("the body");
        let answer = held.answer().expect("an answer to what was taken in");
        assert_eq!(answer.status, 201, "{answer:?}");
        let reports = stopping.join().expect("the stop").reported();
        assert!(
            !reports
                .iter()
                .any(|reported| matches!(reported.report, Report::Error(_))),
            "{reports:?}"
        );
    });
}
