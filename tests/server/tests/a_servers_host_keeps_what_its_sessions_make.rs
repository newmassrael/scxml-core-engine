// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a generated server does of the blobs its sessions make (docs/adr/0150, D2 to D4;
//! docs/adr/0153): the operations of its host are served over the store its sessions are kept in, and
//! the exchange streams to and from it.
//!
//! A darkroom (tests/server/deployments/darkroom) keeps a few bytes as a blob, posts that blob to a
//! laboratory in the scenario's process and keeps the answer, of more than two chunks, as another. Its
//! server is killed there. The one started on its store shows the print the first kept, is refused a
//! second one, which is past what the deployment lets a session have, mails the first as a part of a
//! form, and lets it go.
//!
//! How each operation and its failures are done is the host's own suite's
//! (backends/rust/host-features/tests/blobs.rs): what is asked here is that the program the generator
//! wrote puts the store, the handles, the quota and the host together.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sce_rust_runtime::json::{self, Value};
use sce_server_suite::album::Photos;
use sce_server_suite::clock::wall_ms;
use sce_server_suite::draw::seed_for;
use sce_server_suite::incoming::{Answer, Incoming, Request};
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::protocol::Report;
use sce_server_suite::scratch::Scratch;
use sce_server_suite::sealed;
use sce_server_suite::wire::{self, Ids, Seen};

const SERVER: Program = sce_server_suite::program!(darkroom);

/// Where the deployment's laboratory is.
const LABORATORY: &str = "127.0.0.1:9462";

/// How long the server may take to serve, to do what it is asked, and to stop.
const PATIENCE: Duration = Duration::from_secs(60);

const NEGATIVE: &str = "a negative, dark where it is light";

/// How many bytes a print has: two chunks of the store and a half, and of two of them more than the
/// `blob_bytes` of the deployment.
const PRINT_BYTES: usize = 2_621_440;

/// How many bytes the darkroom shows of a print at once, and where one range begins that two chunks
/// hold.
const SHOWN: usize = 32;
const ACROSS: usize = 1_048_576 - SHOWN / 2;

/// The `n`th print the laboratory makes, whose bytes no other has and are letters, so that what a
/// machine shows of it is read in a JSON text as it is.
fn print(n: usize) -> Vec<u8> {
    (0..PRINT_BYTES)
        .map(|at| b'a' + u8::try_from((at / 7 + at % 7 + n) % 26).expect("a letter"))
        .collect()
}

/// The laboratory: it answers a negative with a print, another each time, and takes mail.
fn laboratory() -> (Incoming, Arc<Mutex<Vec<Request>>>) {
    let taken = Arc::new(Mutex::new(Vec::new()));
    let books = Arc::clone(&taken);
    let serving = Incoming::open(LABORATORY, move |request| {
        let mut taken = books.lock().expect("its books");
        taken.push(request.clone());
        let prints = taken.iter().filter(|one| one.path == "/prints").count();
        Some(Answer {
            status: 200,
            content_type: "image/png",
            body: match request.path.as_str() {
                "/prints" => print(prints),
                _ => Vec::new(),
            },
        })
    });
    (serving, taken)
}

/// What the darkroom told of one request.
struct Developed {
    outcome: String,
    size: String,
    bytes: String,
}

/// The text or the digits `name` of the payload of `seen`.
fn member(seen: &Seen, name: &str) -> String {
    let payload = json::parse(&seen.data).expect("a JSON payload");
    match payload.member(name) {
        Some(Value::Text(text) | Value::Number(text)) => text.clone(),
        other => panic!("{} holds {other:?} as {name}", seen.data),
    }
}

/// The client of the darkroom, whichever life of its server it asks.
struct Client {
    ids: Ids,
    /// What it took in: a server that was killed before it learned so sends it again.
    told: BTreeSet<[u8; 16]>,
}

impl Client {
    /// Have `server` do `act`, with `bytes` and from `offset`, and wait for what became of it.
    fn develop(
        &mut self,
        server: &ServerProcess,
        act: &str,
        bytes: &str,
        offset: usize,
    ) -> Developed {
        let data = format!(
            r#"{{"key": "k1", "act": "{act}", "bytes": {}, "offset": "{offset}"}}"#,
            json::quote(bytes)
        );
        let asked = wire::request(&mut self.ids, "service.request.develop", &data);
        server.send(&asked.bytes);
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "nothing became of `{act}` in time");
            let Some(reported) = server.report_within(left) else {
                continue;
            };
            match reported.report {
                Report::Sent(envelope) => {
                    let seen = wire::read(envelope).expect("the server sends envelopes");
                    if self.told.insert(seen.id) && seen.event == "developed" {
                        assert_eq!(member(&seen, "act"), act);
                        return Developed {
                            outcome: member(&seen, "outcome"),
                            size: member(&seen, "size"),
                            bytes: member(&seen, "bytes"),
                        };
                    }
                }
                Report::Error(text) => panic!("`{act}`: {text}"),
                _ => {}
            }
        }
    }
}

fn started(options: &ServerOptions) -> ServerProcess {
    let server = ServerProcess::start(options).expect("a server process");
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
    server
}

/// Red if the generated server gives its host no blobs, other handles than its pool's or another
/// quota than the deployment's: the operations are then `unavailable` or `refused`, and the second
/// print is kept. Red too if what an operation leaves in the store is let go by nobody.
#[test]
fn a_servers_host_keeps_what_its_sessions_make() {
    let scratch = Scratch::new("darkroom");
    let options = ServerOptions {
        members: vec![sealed::wrapped_in(&scratch)],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let mut client = Client {
        ids: Ids::new(seed_for("a_servers_host_keeps_what_its_sessions_make")),
        told: BTreeSet::new(),
    };
    let (_serving, taken) = laboratory();
    let first = print(1);
    let range = |from: usize| std::str::from_utf8(&first[from..from + SHOWN]).expect("letters");

    let server = started(&options);
    let kept = client.develop(&server, "keep", NEGATIVE, 0);
    assert_eq!(
        (kept.outcome.as_str(), kept.size),
        ("", NEGATIVE.len().to_string())
    );
    let printed = client.develop(&server, "print", "", 0);
    assert_eq!(
        (printed.outcome.as_str(), printed.size),
        ("", PRINT_BYTES.to_string())
    );
    {
        let taken = taken.lock().expect("the laboratory's books");
        let [asked] = taken.as_slice() else {
            panic!("the laboratory was asked {} times", taken.len());
        };
        assert_eq!(asked.line(), "POST /prints?");
        assert_eq!(asked.text(), NEGATIVE);
    }
    server.kill();

    let server = started(&options);
    let shown = client.develop(&server, "show", "", ACROSS);
    assert_eq!(
        (shown.outcome.as_str(), shown.bytes.as_str()),
        ("", range(ACROSS))
    );

    let again = client.develop(&server, "print", "", 0);
    assert_eq!(again.outcome, "quota_exceeded");
    let shown = client.develop(&server, "show", "", 0);
    assert_eq!(
        (shown.outcome.as_str(), shown.bytes.as_str()),
        ("", range(0))
    );

    let mailed = client.develop(&server, "mail", "", 0);
    assert_eq!(mailed.outcome, "");
    {
        let taken = taken.lock().expect("the laboratory's books");
        let mail = taken.last().expect("the mail");
        assert_eq!(mail.line(), "POST /mail?");
        let form = mail.header("content-type").unwrap_or_default();
        assert!(form.starts_with("multipart/form-data; boundary="), "{form}");
        let body = mail.text();
        assert!(body.contains("name=\"title\""), "{}", &body[..200]);
        let print = std::str::from_utf8(&first).expect("letters");
        assert!(body.contains(print), "the mail holds no whole print");
    }

    let dropped = client.develop(&server, "drop", "", 0);
    assert_eq!(dropped.outcome, "");
    let shown = client.develop(&server, "show", "", 0);
    assert_eq!(
        (shown.outcome.as_str(), shown.bytes.as_str()),
        ("refused", ""),
        "a print let go is shown"
    );
    let reports = server.stop(PATIENCE).reported();
    let errors: Vec<&Report> = reports
        .iter()
        .map(|reported| &reported.report)
        .filter(|report| matches!(report, Report::Error(_)))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");

    // The negative is what the session still holds. The first print was let go and the second one
    // never kept, and neither waits for a lease to end.
    let photos = Photos::open(&scratch.store()).unwrap_or_else(|why| panic!("{why}"));
    photos.sweep(wall_ms());
    assert_eq!(photos.count(), 1, "{:?}", photos.grants());
}
