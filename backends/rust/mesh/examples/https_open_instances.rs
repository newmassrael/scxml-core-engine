// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server of the HTTPS binding (SCE_MESH.md section 22) for the instances of an open machine
//! (docs/adr/0113): the machine `cloud`, bound to any number of instances of `phone` that no
//! deployment lists, each bound by its membership in a store in memory. It is the server of the
//! cross-language test of docs/adr/0181, step 7 (`tests/mesh/open_instances`), which runs a Rust
//! instance and a C++ instance against it in turn.
//!
//! `https_open_instances <bearer|install|key>` serves under that authenticator: `bearer` takes the
//! token it prints, `install` pins each name to the first installation secret it brings, and `key`
//! pins each name to the first key that signs for it and holds each request to the freshness step
//! of [`FRESH_MS`] (docs/adr/0117, D4). It listens on a loopback port without TLS, under the base
//! path [`BASE_PATH`], and prints one line of JSON before it serves: `{"port", "base_path",
//! "token"}`.
//!
//! What it is handed follows, a line of JSON each, in the order it is handed it:
//! `{"confirmed": {"member", "incarnation"}}` for an exchange that confirmed the incarnation its
//! member was offered, and `{"saw": {"member", "incarnation", "event", "pattern", "instance",
//! "sequence_no"}}` for each envelope an exchange of an instance carried. It answers a request
//! `service.request.<name>` with `service.response.<name>` into the mailbox of the instance that
//! sent it, but for the name [`LEFT_WAITING`], which it never answers.
//!
//! A line `end <member>` on its standard input ends the incarnation `<member>` is a member under,
//! in the store, as a lease that runs out ends it (`end_revoked(Revocation::Instance(..))`), and
//! prints `{"ended", "incarnations"}`: the member, and how many incarnations ended. It stops when
//! its standard input ends.

use std::io::BufRead;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use sce_forge_runtime::codec::{Bounded, SceCursor};
use sce_rust_mesh::endpoint::Transport;
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::rpc_status::RpcStatus;
use sce_rust_mesh::https::server::{
    Authenticator, Durability, HttpsServer, Judgement, KeyPins, MailboxTransport,
    MemoryCredentials, ServerHost, ServerSettings,
};
use sce_rust_mesh::https::LinkEvent;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{
    instance_of, EdgeRates, HttpsAuthenticator, Instances, Machine, Members, OpenPeer, Peer,
    PeerLink, Receipt,
};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_session_store::{MembershipStore, MemoryStore, Revocation};
use serde_json::json;
use tokio::net::TcpListener;

/// The machine this server is.
const SERVER: &str = "cloud";

/// The open machine whose instances it binds.
const OPEN: &str = "phone";

/// The path the binding is served under, before `/sce-mesh/`.
const BASE_PATH: &str = "/api";

/// The token a `bearer` client proves its name with.
const TOKEN: &str = "open-instances-token";

/// The freshness step a request is held to under `key` (deploy.yaml's `fresh_ms`), the one
/// `tests/mesh/open_instances/deploy_key.yaml` declares.
const FRESH_MS: u32 = 2_000;

/// The name of the request this server never answers, so that the instance that sent it still
/// waits for it when its incarnation ends.
const LEFT_WAITING: &str = "wait";

/// The prefix of a request's event, and of the reply's.
const REQUEST: &str = "service.request.";
const RESPONSE: &str = "service.response.";

/// Print `value` as one line of what the server saw.
fn say(value: &serde_json::Value) {
    println!("{value}");
}

/// The machine `cloud` bound to the instances of `phone`, proving their names under
/// `authenticator`, whose memberships the server keeps (`HttpsServer::keep_members`).
fn machine(authenticator: HttpsAuthenticator) -> Machine {
    let open: &'static [OpenPeer] = Box::leak(Box::new([OpenPeer {
        peer: Peer {
            name: OPEN,
            config: PeerConfig {
                transport: "https",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Instance,
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::HttpsAccept {
                listen: "127.0.0.1:0",
                authenticator,
                max_hold_ms: 200,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 64,
                max_clients: 64,
                max_response_bytes: 1_048_576,
                rate: EdgeRates::NONE,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: matches!(authenticator, HttpsAuthenticator::Key).then_some(FRESH_MS),
                receipt: Receipt::Transport,
                retain_ms: 60_000,
                blobs: None,
            },
        },
        members: Members {
            lease_ms: 600_000,
            provisional_ms: 600_000,
            max_instances: 8,
            max_subscriptions: 0,
            person: None,
        },
    }]));
    Machine {
        name: SERVER,
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: &[],
        open_peers: open,
        instances: Instances::One,
        sessions: None,
    }
}

/// The host the server tells what an exchange of an instance carried: it prints each envelope, and
/// answers each request but the one it leaves waiting.
struct Answering {
    /// The mailboxes the answers wait in: the server's own transport, set once it is built.
    mailboxes: Arc<OnceLock<MailboxTransport>>,
}

impl Answering {
    /// Print `bytes`, an envelope `member` sent under `incarnation`, and put the answer it asks
    /// for in the mailbox of `peer`.
    fn take(&self, member: &str, incarnation: u64, peer: &str, bytes: &[u8]) {
        let Ok(envelope) = Envelope::decode(&mut SceCursor::new(bytes)) else {
            say(&json!({ "undecodable": { "member": member, "incarnation": incarnation } }));
            return;
        };
        let event = envelope.event_type.to_string();
        say(&json!({
            "saw": {
                "member": member,
                "incarnation": incarnation,
                "event": event,
                "pattern": format!("{:?}", envelope.pattern),
                "instance": envelope.instance.map(|instance| instance.to_string()),
                "sequence_no": envelope.sequence_no,
            }
        }));
        let Some(name) = event.strip_prefix(REQUEST) else {
            return;
        };
        if envelope.pattern != PatternKind::RpcRequest || name == LEFT_WAITING {
            return;
        }
        let Some(answer) = reply(&envelope, name) else {
            return;
        };
        if let Some(mailboxes) = self.mailboxes.get() {
            // A full mailbox refuses the answer, which the instance sees as a request never
            // answered and the comparison as a difference.
            let _ = mailboxes.clone().transmit(peer, &answer);
        }
    }
}

/// The answer `service.response.<name>` to `request`. SCE_MESH.md section 10.7: it carries the
/// request's correlation, by whichever of its ids the requester keeps it under, and an id of its
/// own, the request's with its last byte flipped.
fn reply(request: &Envelope<'_>, name: &str) -> Option<Vec<u8>> {
    let answer = format!("{RESPONSE}{name}");
    let mut id = <[u8; 16]>::from(request.id);
    id[15] ^= 0xFF;
    Some(
        Envelope {
            id: (&id).into(),
            source: Bounded::try_from(SERVER).ok()?,
            event_type: Bounded::try_from(answer.as_str()).ok()?,
            pattern: PatternKind::RpcReply,
            correlation_id: request.correlation_id,
            invoke_id: request.invoke_id,
            rpc_status: Some(RpcStatus::Ok),
            ..Envelope::new()
        }
        .encode_to_vec(),
    )
}

impl ServerHost for Answering {
    fn deliver(&self, _: Vec<LinkEvent>) -> Durability {
        // Only instances post here, and each exchange of one is told with its judgement.
        Durability::Now
    }

    fn deliver_member(
        &self,
        member: &str,
        events: Vec<LinkEvent>,
        judged: Judgement,
    ) -> Durability {
        if judged.confirmed {
            say(&json!({ "confirmed": { "member": member, "incarnation": judged.incarnation } }));
        }
        for event in events {
            if let LinkEvent::Received(peer, bytes) = event {
                self.take(member, judged.incarnation, &peer, &bytes);
            }
        }
        Durability::Now
    }
}

fn main() {
    let named = std::env::args().nth(1).unwrap_or_default();
    let (authenticator, kind, fresh) = match named.as_str() {
        "bearer" => (
            Authenticator::Bearer(Arc::new(|_: &str, token: &str| token == TOKEN)),
            HttpsAuthenticator::Bearer,
            None,
        ),
        "install" => (
            Authenticator::Install(Arc::new(MemoryCredentials::new())),
            HttpsAuthenticator::Install,
            None,
        ),
        "key" => (
            Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
            HttpsAuthenticator::Key,
            Some(Duration::from_millis(u64::from(FRESH_MS))),
        ),
        _ => {
            eprintln!("usage: https_open_instances <bearer|install|key>");
            std::process::exit(2);
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("a runtime");
    let mailboxes: Arc<OnceLock<MailboxTransport>> = Arc::new(OnceLock::new());
    let host = Answering {
        mailboxes: Arc::clone(&mailboxes),
    };
    let server = HttpsServer::new(
        ServerSettings {
            base_path: BASE_PATH.to_string(),
            max_hold: Duration::from_millis(200),
            rates: EdgeRates::NONE,
            fresh,
            ..ServerSettings::default()
        },
        authenticator,
        |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == OPEN),
        host,
    )
    .expect("a server");
    let store = Arc::new(MemoryStore::new());
    server.keep_members(
        Arc::clone(&store) as Arc<dyn MembershipStore>,
        &machine(kind),
    );
    let _ = mailboxes.set(server.transport());
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    say(&json!({ "port": port, "base_path": BASE_PATH, "token": TOKEN }));
    runtime.spawn(async move {
        let stopped = server.serve(listener, None).await;
        eprintln!("the server stopped: {stopped}");
    });
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let Some(member) = line.trim().strip_prefix("end ") else {
            eprintln!("not a command: {line}");
            continue;
        };
        match store.end_revoked(Revocation::Instance(member)) {
            Ok(ended) => say(&json!({ "ended": member, "incarnations": ended.len() })),
            Err(_) => say(&json!({ "ended": member, "incarnations": null })),
        }
    }
    // Held exchanges end with the runtime; none outlives the second the server is given.
    runtime.shutdown_timeout(Duration::from_secs(1));
}
