// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server machine on the WebSocket binding (SCE_MESH.md §mesh-18), for a
//! peer written in another language to talk to.
//!
//! It listens on a loopback port it prints as `LISTENING <port>`, accepts one
//! client named `client`, and answers every `ping` it is delivered with a
//! `pong` carrying the same `_event.data` and the send id `reply-<n>`. When
//! the link ends it prints `DONE <pings answered>` and exits — 0 when it
//! answered at least one, 1 otherwise.
//!
//! The Kotlin module's `CrossLanguageLoopbackTest` runs it: the Rust core
//! decodes what the Kotlin core encoded and the other way round, over one real
//! socket, which is the claim two cores held to the same bytes have to make
//! good on.
//!
//! Its router is the one `tests/mesh/wss_loopback/deploy.yaml` describes: the
//! crate's build script generates the peer table below from it (SCE_MESH.md
//! §mesh-19, the tree `mesh-rust`), and the Kotlin side reads its own table
//! from the same deployment.

use std::io::Write;
use std::time::Duration;

use sce_rust_mesh::endpoint::{Endpoint, EngineCall, Environment, MESH_PROCESSOR_TYPE};
use sce_rust_mesh::peers::PeerLink;
use sce_rust_mesh::wss::{accept, deliver, LinkEvent, WssTransport, DEFAULT_KEEPALIVE};

use sce_rust_runtime::HostSendRequest;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

// The module `server_mesh_peers`, from the file the tree placed in OUT_DIR.
include!(concat!(env!("OUT_DIR"), "/peers.rs"));

/// A counting clock and counting ids: this peer's ids need only differ.
#[derive(Default)]
struct Counting {
    now: i64,
    ids: u8,
}

impl Environment for Counting {
    fn now_ms(&mut self) -> i64 {
        self.now += 1;
        self.now
    }
    fn now_unix_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            })
    }
    fn envelope_id(&mut self) -> [u8; 16] {
        self.ids = self.ids.wrapping_add(1);
        [0xA0 ^ self.ids; 16]
    }
    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    println!(
        "LISTENING {}",
        listener.local_addr().expect("a bound address").port()
    );
    std::io::stdout().flush().expect("stdout is open");

    let machine = server_mesh_peers::MACHINE;
    let router = machine
        .router()
        .expect("the deployment is one the core can hold");
    let client = machine
        .peer("client")
        .expect("the deployment binds #client");
    let keepalive = match client.link {
        PeerLink::WssAccept { keepalive_ms } => {
            keepalive_ms.map_or(DEFAULT_KEEPALIVE, |ms| Duration::from_millis(u64::from(ms)))
        }
        other => panic!("the server accepts its client, but the deployment says {other:?}"),
    };
    let transport = WssTransport::new();
    let mut endpoint = Endpoint::new(router, transport.clone(), Counting::default());

    let (tx, mut events) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("one client");
        // §mesh-18.1: a client names itself in the path, and a name the
        // deployment binds no peer for is refused.
        let _ = accept(
            stream,
            move |name| machine.peer(name).is_some(),
            transport,
            tx,
            keepalive,
        )
        .await;
    });

    let mut answered = 0u32;
    while let Some(event) = events.recv().await {
        let lost = matches!(event, LinkEvent::Lost(..));
        deliver(&mut endpoint, event);
        for call in endpoint.take_calls() {
            let EngineCall::Raise(delivered) = call else {
                continue;
            };
            // What tests/mesh/wss_loopback/server.scxml says: `ping` is
            // answered with `pong`, and the request `service.request.echo`
            // with its reply — sent while the request's invokeid is current,
            // as the engine hands it to a `<send>` (§mesh-10.7), so the core
            // stamps it as that request's RpcReply.
            let reply = match delivered.name.as_str() {
                "ping" => "pong",
                "service.request.echo" => "service.response.echo",
                _ => continue,
            };
            answered += 1;
            endpoint.send(&HostSendRequest {
                processor_type: MESH_PROCESSOR_TYPE.to_string(),
                event_name: reply.to_string(),
                target: "#client".to_string(),
                send_id: format!("reply-{answered}"),
                event_data: delivered.metadata.data.clone(),
                invoke_id: delivered.metadata.invoke_id.clone(),
                ..HostSendRequest::default()
            });
        }
        for error in endpoint.take_host_errors() {
            eprintln!("host error: {error:?}");
        }
        if lost {
            break;
        }
    }
    println!("DONE {answered}");
    std::process::exit(if answered > 0 { 0 } else { 1 });
}
