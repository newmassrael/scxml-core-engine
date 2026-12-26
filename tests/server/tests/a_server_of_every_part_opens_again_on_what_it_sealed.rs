// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server program of the parts the suite's other deployments leave out
//! (tests/server/deployments/whole; docs/adr/0238, D1): a sealed store, an address of each of the
//! authenticators `install`, `key` and `mtls`, a signed answer, registered keys, the host
//! operations with the destinations, the exchanges and the audit log they are held to, metrics,
//! and values its deployment gives, embedded and in a file.
//!
//! Each is conformance-tested where it is built; what is asked here is that the program the
//! generator wrote puts them together: it serves, does what its declaration says of the one
//! machine asked, stops in order, and opens what it sealed when it is started again.

use std::path::Path;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_crypto::secret_file;
use sce_rust_mesh::https::conformance::TestAuthority;
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::{ExchangeStore, SqliteStore};
use sce_server_suite::draw::seed_for;
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::protocol::Report;
use sce_server_suite::scratch::Scratch;
use sce_server_suite::wire::{self, Ids, Seen};

const SERVER: Program = sce_server_suite::program!(whole);

/// How long the server may take to say it serves, to answer, and to stop.
const PATIENCE: Duration = Duration::from_secs(60);

/// How many lives the server has, and how many notes each files.
const LIVES: usize = 2;
const NOTES: usize = 3;

/// What every note begins with: a text the store's file holds nowhere, since it is sealed.
const NOTE: &str = "a note only the store's key opens";

/// `der` between the markers of a PEM section named `label`, in lines of 64.
fn pem(label: &str, der: &[u8]) -> String {
    let digits = STANDARD.encode(der);
    let mut text = format!("-----BEGIN {label}-----\n");
    for line in digits.as_bytes().chunks(64) {
        text.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        text.push('\n');
    }
    text.push_str(&format!("-----END {label}-----\n"));
    text
}

/// The configuration of the server in `scratch`, every file it names written beside it.
fn configured(scratch: &Scratch) -> ServerOptions {
    let directory: &Path = scratch.path();
    let secret = |name: &str, contents: &[u8]| {
        secret_file::create(&directory.join(name), name, contents)
            .unwrap_or_else(|error| panic!("{error}"));
    };
    let plain = |name: &str, text: &str| {
        std::fs::write(directory.join(name), text)
            .unwrap_or_else(|error| panic!("{name} was not written: {error}"));
    };
    secret("wrapping.key", &[0x4b; 32]);
    secret("signing.key", &[0x51; 32]);
    plain("lobby.json", r#"{"greeting": "good morning"}"#);
    let authority = TestAuthority::new("SCE server suite authority");
    let (chain, key) = authority.issue("127.0.0.1");
    let chain: String = chain.iter().map(|der| pem("CERTIFICATE", der)).collect();
    plain("chain.pem", &chain);
    plain("clients.pem", &pem("CERTIFICATE", &authority.der()));
    secret("chain.key", pem("PRIVATE KEY", &key).as_bytes());

    let certificate = r#""certificate": {"chain": "chain.pem", "key": "chain.key"}"#;
    let registered = wire::hex(&KeyPair::from_seed(&[0x33; 32]).public_key());
    let thumbprint = "5a".repeat(32);
    ServerOptions {
        members: vec![
            (
                "key_encryption_key",
                r#"{"file": "wrapping.key"}"#.to_string(),
            ),
            (
                "keys",
                r#"{"signing": {"whole-lobby": {"file": "signing.key"}}}"#.to_string(),
            ),
            ("metrics", r#"{"address": "127.0.0.1:0"}"#.to_string()),
        ],
        listeners: vec![
            (
                "127.0.0.1:9442",
                format!(
                    r#"{certificate}, "client_authorities": "clients.pem", "certificates": {{"client": "{thumbprint}"}}, "max_exchanges": 8"#
                ),
            ),
            (
                "127.0.0.1:9443",
                format!(r#"{certificate}, "registered_keys": {{"visitor": "{registered}"}}"#),
            ),
        ],
        ..ServerOptions::new(SERVER, scratch.store())
    }
}

/// The next envelope of `server` whose event is `event`, waiting at most [`PATIENCE`] for it.
fn await_event(server: &ServerProcess, event: &str) -> Seen {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "the server sent no {event} in time");
        let Some(reported) = server.report_within(left) else {
            continue;
        };
        match reported.report {
            Report::Sent(bytes) => {
                let seen = wire::read(bytes).expect("the server sends envelopes");
                if seen.event == event {
                    return seen;
                }
            }
            Report::Error(text) => panic!("{text}"),
            _ => {}
        }
    }
}

/// The text `name` of the payload of `seen`.
fn text_of(seen: &Seen, name: &str) -> String {
    let payload = json::parse(&seen.data).expect("a JSON payload");
    match payload.member(name) {
        Some(Value::Text(text)) => text.clone(),
        other => panic!("{} holds {other:?} as {name}", seen.data),
    }
}

/// Red if a part the declaration names is not put together, if the second life does not open the
/// store the first sealed, or if the audit log numbers its entries anew. Red too if a request the
/// exchanges kept outlives them (docs/adr/0150, the amendment of 2026-12-27), whose sessions go on:
/// the host was not handed the holding of the session it serves.
#[test]
fn a_server_of_every_part_opens_again_on_what_it_sealed() {
    let scratch = Scratch::new("whole");
    let options = configured(&scratch);
    let mut ids = Ids::new(seed_for(
        "a_server_of_every_part_opens_again_on_what_it_sealed",
    ));
    let mut sequences: Vec<u64> = Vec::new();
    for life in 0..LIVES {
        let server = ServerProcess::start(&options).expect("a server process");
        server
            .await_ready(PATIENCE)
            .unwrap_or_else(|why| panic!("life {life}: {why}"));
        for n in 0..NOTES {
            let data = format!(
                r#"{{"key": "k{n}", "who": "ada", "note": {}}}"#,
                json::quote(&format!("{NOTE}: {life}.{n}"))
            );
            let asked = wire::request(&mut ids, "service.request.file", &data);
            server.send(&asked.bytes);
            let taken = await_event(&server, "service.response.file");
            assert!(taken.is_ok_reply(), "{taken:?}");
            assert_eq!(text_of(&taken, "by"), "the front desk");
            let filed = await_event(&server, "filed");
            assert_eq!(text_of(&filed, "key"), format!("k{n}"));
            assert_eq!(
                text_of(&filed, "archived"),
                "destination_refused",
                "the server's one destination is not the archive's address"
            );
            let sequence = text_of(&filed, "sequence");
            sequences.push(
                sequence
                    .parse()
                    .unwrap_or_else(|_| panic!("the audit log numbered the entry {sequence:?}")),
            );
        }
        let reports = server.stop(PATIENCE).reported();
        let errors: Vec<&Report> = reports
            .iter()
            .map(|reported| &reported.report)
            .filter(|report| matches!(report, Report::Error(_)))
            .collect();
        assert!(errors.is_empty(), "life {life}: {errors:?}");
    }
    assert!(
        sequences.windows(2).all(|pair| pair[0] < pair[1]),
        "one stream of the audit log grows across the lives: {sequences:?}"
    );

    // Each note's exchange kept its request before it was refused the archive, and the state its
    // session was saved in is past it.
    {
        let store = SqliteStore::open(scratch.store()).expect("the server's store opens");
        let kept = store.requests_after(None, 16).expect("the kept requests");
        assert_eq!(kept, []);
    }

    // The store's file, and what its journal left beside it.
    for entry in std::fs::read_dir(scratch.path()).expect("the server's directory") {
        let path = entry.expect("an entry of it").path();
        let kept = std::fs::read(&path).expect("a file of it");
        assert!(
            !kept
                .windows(NOTE.len())
                .any(|window| window == NOTE.as_bytes()),
            "{} holds a note in the clear",
            path.display()
        );
    }
}
