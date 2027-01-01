// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server of the HTTPS binding (SCE_MESH.md section 22) that answers every envelope a client
//! sends with the same envelope, for the browser node's kit (`backends/rust/browser-node/kit`) to
//! hold the browser shell to the binding's own server (docs/adr/0117, D2).
//!
//! It serves any name that is a path segment under the `key` authenticator, pinning each to the
//! key of its first exchange answered `200` (trust on first use, in memory), holds each request to
//! the freshness step of `FRESH_MS` (D4), and signs every answer under `sign:` with a key it draws
//! when it starts, as `kit`. It binds the instances of the open machine [`OPEN`] too
//! (docs/adr/0113), each by its membership in a store in memory, so that a node that is an
//! instance joins, is offered an incarnation and is fenced as a deployment's server does it
//! (docs/adr/0117, D5); and such an instance uploads and downloads blobs (docs/adr/0153, D6), which the
//! same store keeps. It listens on a loopback port without TLS and prints one line of JSON
//! before it serves: `{"port", "key_id", "public_key", "fresh_ms"}`, the public key in base64url
//! without padding, for a client's `verify:`.
//!
//! A line `end <member>` on its standard input ends the incarnation `<member>` (`<machine>/<id>`)
//! is a member under, in the store, as a lease that runs out ends it, and prints `{"ended",
//! "incarnations"}`: the member, and how many incarnations ended. It serves until it is stopped,
//! whether or not its standard input ends.

use std::io::{BufRead, Write};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sce_rust_crypto::blobs::HandleKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_crypto::random::{RandomSource as _, SystemRandom};
use sce_rust_mesh::endpoint::Transport;
use sce_rust_mesh::https::server::{
    Authenticator, Durability, HttpsServer, Judgement, KeyPins, MailboxTransport,
    MemoryCredentials, ResponseSigner, ServerHost, ServerSettings,
};
use sce_rust_mesh::https::{is_path_segment, LinkEvent};
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{
    instance_of, ClientBlobs, ClientUploads, EdgeRates, HttpsAuthenticator, Instances, Machine,
    Members, OpenPeer, Peer, PeerLink, Receipt,
};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_session_store::{BlobStore, MembershipStore, MemoryStore, Revocation};
use tokio::net::TcpListener;

/// The freshness step every request is held to: short, so that a value a node signed goes stale
/// within a case of the kit.
const FRESH_MS: u32 = 2_000;

/// The id a client's trust set knows the server's key by.
const KEY_ID: &str = "kit";

/// The machine this server is, to the instances it binds.
const SERVER: &str = "kit";

/// The open machine whose instances it binds.
const OPEN: &str = "phone";

/// What an instance may do with blobs: an upload of a mebibyte, and room for a few of them.
const BLOBS: ClientBlobs = ClientBlobs {
    grant_ms: 600_000,
    blob_timeout_ms: 30_000,
    blob_streams: 8,
    uploads: Some(ClientUploads {
        bound: 1_048_576,
        client_blobs: 16,
        client_blob_bytes: 16_777_216,
        new_blobs: None,
    }),
};

/// The machine `kit` bound to the instances of [`OPEN`], proving their names under the `key`
/// authenticator, whose memberships the server keeps (`HttpsServer::keep_members`).
fn machine() -> Machine {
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
                authenticator: HttpsAuthenticator::Key,
                max_hold_ms: 2_000,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 64,
                max_clients: 64,
                max_response_bytes: 1_048_576,
                rate: EdgeRates::NONE,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: Some(FRESH_MS),
                receipt: Receipt::Transport,
                retain_ms: 60_000,
                blobs: Some(BLOBS),
            },
        },
        members: Members {
            lease_ms: 600_000,
            provisional_ms: 600_000,
            max_instances: 64,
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

/// The host that sends every envelope back to the mailbox of the client that sent it, a listed
/// client's or an instance's.
struct Echo {
    /// The mailboxes it answers into: the server's own transport, set once it is built.
    mailboxes: Arc<OnceLock<MailboxTransport>>,
}

impl Echo {
    fn echo(&self, events: Vec<LinkEvent>) {
        let Some(transport) = self.mailboxes.get() else {
            return;
        };
        for event in events {
            if let LinkEvent::Received(client, envelope) = event {
                // A full mailbox refuses the echo, which the kit sees as an envelope that never
                // comes back.
                let _ = transport.clone().transmit(&client, &envelope);
            }
        }
    }
}

impl ServerHost for Echo {
    fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
        self.echo(events);
        Durability::Now
    }

    fn deliver_member(&self, _: &str, events: Vec<LinkEvent>, _: Judgement) -> Durability {
        self.echo(events);
        Durability::Now
    }
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("a runtime");
    let mailboxes: Arc<OnceLock<MailboxTransport>> = Arc::new(OnceLock::new());
    let host = Echo {
        mailboxes: Arc::clone(&mailboxes),
    };
    let key = KeyPair::generate(&mut SystemRandom).expect("the random source");
    let public_key = key.public_key();
    let server = HttpsServer::new(
        ServerSettings {
            max_hold: Duration::from_secs(2),
            signer: Some(ResponseSigner::new(KEY_ID, key)),
            fresh: Some(Duration::from_millis(u64::from(FRESH_MS))),
            ..ServerSettings::default()
        },
        Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
        |name: &str| {
            is_path_segment(name) || instance_of(name).is_some_and(|(machine, _)| machine == OPEN)
        },
        host,
    )
    .expect("a server");
    let store = Arc::new(MemoryStore::new());
    server.keep_members(Arc::clone(&store) as Arc<dyn MembershipStore>, &machine());
    let mut handles = [0; 32];
    assert!(SystemRandom.fill(&mut handles), "the random source");
    server.keep_blobs(
        Arc::clone(&store) as Arc<dyn BlobStore>,
        &HandleKey::new(handles),
        &machine(),
    );
    let _ = mailboxes.set(server.transport());
    let listener = runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    println!(
        "{{\"port\":{port},\"key_id\":\"{KEY_ID}\",\"public_key\":\"{}\",\"fresh_ms\":{FRESH_MS}}}",
        URL_SAFE_NO_PAD.encode(public_key)
    );
    std::io::stdout().flush().expect("stdout is open");
    let serving = runtime.spawn(async move { server.serve(listener, None).await });
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let Some(member) = line.trim().strip_prefix("end ") else {
            eprintln!("not a command: {line}");
            continue;
        };
        let ended = store
            .end_revoked(Revocation::Instance(member))
            .map(|ended| ended.len());
        println!(
            "{}",
            serde_json::json!({ "ended": member, "incarnations": ended.ok() })
        );
        std::io::stdout().flush().expect("stdout is open");
    }
    match runtime.block_on(serving) {
        Ok(stopped) => eprintln!("the server stopped: {stopped}"),
        Err(error) => eprintln!("the server's task ended: {error}"),
    }
}
