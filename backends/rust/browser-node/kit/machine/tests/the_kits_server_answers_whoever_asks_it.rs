// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kit's server (`src/server.rs`), run as the kit runs it, and the machine of its page before it
//! on the binding's native client: whoever an instance acts for, a person or nobody, the server
//! answers what the machine asks (docs/adr/0117, D11 and the amendment of 2026-12-27). The same
//! server is behind the pages of `kit/kit.mjs`, whose cases run under Node and in browsers.

#![cfg(not(target_arch = "wasm32"))]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use sce_browser_node_kit::machines::generated::kit_page_sm::KitPagePolicy;
use sce_browser_node_kit::peers::{BOARD, BOARD_RECORD, OPEN, SERVER, VIEWER};
use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::endpoint::{Sending, Transport, ValueAsk};
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::client::{ClientSettings, HttpsClient};
use sce_rust_mesh::https::signature::RequestSigner;
use sce_rust_mesh::https::{Credential, LinkEvent, PersonEvent};
use sce_rust_mesh::page::Page;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// How long an answer of the server is waited for: several polls of the binding.
const WITHIN: Duration = Duration::from_secs(20);

/// The kit's server, and its commands (`src/server.rs`).
struct Kit {
    process: Child,
    commands: ChildStdin,
    lines: BufReader<ChildStdout>,
    base: String,
    trusted: TrustedKey,
}

impl Kit {
    fn started() -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_sce-browser-node-kit-server"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the kit's server starts");
        let commands = process.stdin.take().expect("its standard input");
        let mut lines = BufReader::new(process.stdout.take().expect("its standard output"));
        let said = line_of(&mut lines);
        let public_key = URL_SAFE_NO_PAD
            .decode(said["public_key"].as_str().expect("the server's key"))
            .expect("base64url")
            .try_into()
            .expect("a key of 32 bytes");
        Kit {
            process,
            commands,
            lines,
            base: format!("http://127.0.0.1:{}", said["port"]),
            trusted: TrustedKey {
                id: said["key_id"].as_str().expect("the key's id").to_string(),
                public_key,
            },
        }
    }

    fn ask(&mut self, command: &str) -> Value {
        writeln!(self.commands, "{command}").expect("the server reads its commands");
        line_of(&mut self.lines)
    }
}

impl Drop for Kit {
    fn drop(&mut self) {
        // A server that ended by itself was reported where it was asked.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn line_of(lines: &mut BufReader<ChildStdout>) -> Value {
    let mut line = String::new();
    lines
        .read_line(&mut line)
        .expect("the server writes a line");
    serde_json::from_str(&line).unwrap_or_else(|why| panic!("{why}: {line:?}"))
}

/// The machine of a page, an instance of `viewer`, on the native client in the node's place.
struct Asking {
    machine: Page<KitPagePolicy>,
    client: HttpsClient,
    events: Receiver<LinkEvent>,
    /// The incarnation of the person it acts for, `None` for nobody.
    acts: Option<u64>,
    snapshot: Value,
    /// What the client told, the beginning of each, for a test that waits in vain.
    heard: Vec<String>,
}

impl Asking {
    fn at(kit: &Kit, instance: &str, seed: u8) -> Self {
        let signer = RequestSigner::new(KeyPair::from_seed(&[seed; 32]));
        let mut settings =
            ClientSettings::from_peer(OPEN, &VIEWER.peers[0], Credential::Key(signer), None)
                .expect("the binding is of this credential");
        // As the page's settings do (`pageOf`, `kit/kit.mjs`): the kit draws its server's key as it
        // starts, so its table names no trust set.
        settings.verify = Some(vec![kit.trusted.clone()]);
        settings.base.clone_from(&kit.base);
        settings.instance = Some(instance.to_string());
        let port = HyperTransport::new(
            AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            },
            sce_rust_mesh::tls::default_provider(),
        )
        .expect("the reference adapter");
        let (told, events) = channel();
        let client = HttpsClient::start(settings, Arc::new(port), move |event| {
            // A test that is over reads no more of what its client still says.
            let _ = told.send(event);
        })
        .expect("the client of the binding");
        let machine = Page::start(
            &VIEWER,
            &json!({
                "server": SERVER,
                "instance": instance,
                "person": "accepted",
                "subscribed": [{ "value": BOARD, "record": BOARD_RECORD }],
            })
            .to_string(),
            [seed; 32],
            |slot, session_id, incarnation| {
                KitPagePolicy::new_with_identity_in_place(slot, session_id, incarnation)
                    .map_err(|refusal| refusal.to_string())
            },
            |_| {},
            wall_ms(),
        )
        .expect("the page's machine");
        let mut asking = Asking {
            machine,
            client,
            events,
            acts: None,
            snapshot: Value::Null,
            heard: Vec::new(),
        };
        let effects = asking.machine.woken(wall_ms());
        asking.carry_out(&effects);
        asking
    }

    /// Do what the machine's step asks of its node.
    fn carry_out(&mut self, effects: &str) {
        let effects: Vec<Value> = serde_json::from_str(effects).expect("effects");
        for effect in effects {
            if let Some(envelope) = effect.get("send").and_then(Value::as_str) {
                let bytes = STANDARD.decode(envelope).expect("an envelope in base64");
                let sending = Sending {
                    under: self.acts,
                    ..Sending::new(&bytes)
                };
                self.client
                    .transport()
                    .transmit_attempt(SERVER, sending)
                    .expect("the client takes what the machine sends");
            } else if let Some(subscribe) = effect.get("subscribe") {
                let ask = ValueAsk {
                    value: subscribe["value"].as_str().expect("a value"),
                    ends: subscribe["ends"] == json!(true),
                    data: "{}",
                };
                self.client
                    .transport()
                    .subscribe(SERVER, &ask)
                    .expect("the client carries the subscriptions")
                    .expect("a value of the binding");
            } else if let Some(snapshot) = effect.get("snapshot").and_then(Value::as_str) {
                self.snapshot = serde_json::from_str(snapshot).expect("a snapshot");
            }
        }
    }

    /// Ask the server, and wait until the machine has `answered` answers.
    fn look(&mut self, answered: u64) {
        let effects = self.machine.raise("look", "", wall_ms());
        self.carry_out(&effects);
        let late = Instant::now() + WITHIN;
        while self.snapshot["variables"]["answered"] != json!(answered) {
            self.next(late, "answer");
        }
        assert_eq!(self.snapshot["variables"]["failed"], json!(0));
    }

    /// Have `person` proved for the instance, whoever it acts for till then.
    fn sign_in(&mut self, kit: &mut Kit, person: &str) {
        self.client.sign_in(false);
        let late = Instant::now() + WITHIN;
        let (incarnation, challenge) = loop {
            if let LinkEvent::Person(
                _,
                PersonEvent::Offered {
                    incarnation,
                    challenge,
                    ..
                },
            ) = self.next(late, "offer")
            {
                break (incarnation, challenge);
            }
        };
        let verifier = format!("verifier-of-{person}");
        let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        let given = kit.ask(&format!(
            "authorize {challenge} {code_challenge} {person} 0"
        ));
        let proof = json!({ "code": given["code"], "code_verifier": verifier });
        self.client
            .prove(incarnation, proof.to_string().into_bytes());
        while self.acts != Some(incarnation) {
            self.next(late, "word that the person stands");
        }
    }

    /// The next event of the client, given to the machine first where it is the machine's.
    fn next(&mut self, late: Instant, what: &str) -> LinkEvent {
        let left = late.saturating_duration_since(Instant::now());
        let event = self.events.recv_timeout(left).unwrap_or_else(|_| {
            panic!(
                "no {what} within {WITHIN:?}: {}, told {:#?}",
                self.snapshot, self.heard
            )
        });
        self.heard
            .push(format!("{event:?}").chars().take(200).collect());
        let tell = match &event {
            LinkEvent::Received(peer, envelope) => Some(json!({
                "tell": "arrived",
                "peer": peer,
                "envelope": STANDARD.encode(envelope),
            })),
            LinkEvent::Notified(peer, value, data) => Some(json!({
                "tell": "notified",
                "peer": peer,
                "value": value,
                "data": data,
            })),
            LinkEvent::Ready(peer) => Some(json!({ "tell": "ready", "peer": peer })),
            LinkEvent::Person(_, person) => {
                if let Some(acts) = person.acts() {
                    self.acts = acts;
                }
                None
            }
            _ => None,
        };
        if let Some(tell) = tell {
            let effects = self
                .machine
                .told(&tell.to_string(), wall_ms())
                .expect("the machine takes what its node tells");
            self.carry_out(&effects);
        }
        event
    }
}

fn wall_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("a clock after the epoch");
    u64::try_from(since.as_millis()).expect("a time of 64 bits")
}

/// docs/adr/0117, the amendment of 2026-12-27: where an instance may act for nobody, what its machine
/// asks before anybody signs in is answered. Red if the server or the client withholds an answer of
/// an instance no proof was judged of.
#[test]
fn an_instance_that_acts_for_nobody_is_answered() {
    let kit = Kit::started();
    let mut nobody = Asking::at(&kit, "a1", 1);
    nobody.look(1);
    nobody.look(2);
}

/// The next person's confirmation reaches the session that answered the one before: it answers them,
/// and every other instance, from then on. Red if a session that binds an instance is left unable to
/// answer once another incarnation of it is confirmed.
#[test]
fn a_session_goes_on_answering_after_the_next_person_is_confirmed() {
    let mut kit = Kit::started();
    let mut ann = Asking::at(&kit, "a1", 1);
    ann.sign_in(&mut kit, "ann");
    ann.look(1);
    ann.sign_in(&mut kit, "bob");
    let mut nobody = Asking::at(&kit, "a2", 2);
    nobody.look(1);
    ann.look(2);
}
