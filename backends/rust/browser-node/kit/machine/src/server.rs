// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server of the kit's chain (docs/adr/0117, D11): `kit` (`kit_server.scxml`), a keyed pool
//! of one session behind the HTTPS binding's server (SCE_MESH.md section 22), bound to the
//! instances of the open machine `viewer`, whose memberships, sessions and published values it
//! keeps in a store in memory (docs/adr/0113, docs/adr/0152). Each request of an instance is
//! answered at its origin, and the value `board` it publishes is presented to every instance
//! that subscribes to it.
//!
//! It runs as the binding's echo server does for the kit (`sce-rust-mesh`'s example
//! `https_echo`): it serves under the `key` authenticator, pinning each name to the key of its
//! first exchange answered `200`, holds each request to the freshness step of `FRESH_MS`, signs
//! every answer as `kit` with a key it draws when it starts, listens on a loopback port without
//! TLS and prints one line of JSON before it serves: `{"port", "key_id", "public_key",
//! "fresh_ms"}`. A line `end <member>` on its standard input ends the incarnation `<member>`
//! (`viewer/<id>`) is a member under, as a lease that runs out ends it, and prints `{"ended",
//! "incarnations"}`.

// A page's build of this crate (wasm32) is the module the page loads, and has no server.
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    host::main();
}

/// The server, on the host.
#[cfg(not(target_arch = "wasm32"))]
mod host {
    use std::io::{BufRead, Write};
    use std::mem::MaybeUninit;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;
    use sce_browser_node_kit::machines::generated::kit_server_sm::KitServerPolicy;
    use sce_browser_node_kit::peers::{KIT, OPEN};
    use sce_rust_crypto::ed25519::KeyPair;
    use sce_rust_crypto::random::SystemRandom;
    use sce_rust_mesh::endpoint::Environment;
    use sce_rust_mesh::https::server::{
        Authenticator, Durability, HttpsServer, Judgement, KeyPins, MailboxTransport,
        MemoryCredentials, ResponseSigner, ServerHost, ServerSettings,
    };
    use sce_rust_mesh::https::LinkEvent;
    use sce_rust_mesh::peers::instance_of;
    use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
    use sce_rust_mesh::served::{Served, SessionHost};
    use sce_rust_runtime::Engine;
    use sce_rust_session_store::{MembershipStore, MemoryStore, Revocation, Tenure};
    use tokio::net::TcpListener;

    /// The freshness step every request is held to, as the echo server's.
    const FRESH_MS: u32 = 2_000;

    /// How often the instances that ended are looked for, as a generated server's clock does.
    const SWEEP_EVERY: Duration = Duration::from_millis(100);

    /// The id a client's trust set knows the server's key by.
    const KEY_ID: &str = "kit";

    /// What the session of `kit` is given: nothing but its machine, which serves no operation of a
    /// host.
    struct Kit;

    impl SessionHost<KitServerPolicy> for Kit {
        fn build_policy<'s>(
            &self,
            _tenure: &Arc<Tenure>,
            slot: &'s mut MaybeUninit<KitServerPolicy>,
        ) -> Result<&'s mut KitServerPolicy, String> {
            Ok(KitServerPolicy::new_in_place(slot))
        }

        fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<KitServerPolicy>) {}
    }

    /// The wall clock, in milliseconds since the Unix epoch.
    fn wall_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }

    /// The real clocks, and envelope ids of the wall clock, the process and a count of its own.
    #[derive(Clone)]
    struct Clock {
        started: Instant,
    }

    impl Environment for Clock {
        fn now_ms(&mut self) -> i64 {
            i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
        }

        fn now_unix_ms(&mut self) -> u64 {
            wall_ms()
        }

        fn envelope_id(&mut self) -> [u8; 16] {
            static NEXT: AtomicU32 = AtomicU32::new(1);
            let mut id = [0u8; 16];
            id[..8].copy_from_slice(&wall_ms().to_be_bytes());
            id[8..12].copy_from_slice(&std::process::id().to_be_bytes());
            id[12..].copy_from_slice(&NEXT.fetch_add(1, Ordering::Relaxed).to_be_bytes());
            id
        }

        fn jitter_draw(&mut self) -> i64 {
            0
        }
    }

    /// The pool of `kit`, answering through the server's mailboxes.
    type KitPool = Pool<Served<KitServerPolicy, Kit>, MailboxTransport, Clock>;

    /// The host the binding tells what an instance's exchange carried: it hands each envelope to
    /// the pool with the edge's judgement and runs the session it names, and answers `200` once
    /// each is settled, `412` when the session found its incarnation fenced.
    struct Instances {
        pool: Arc<OnceLock<Arc<KitPool>>>,
    }

    impl Instances {
        fn run(pool: &KitPool, keys: Vec<String>) {
            for key in keys {
                pool.run(&key);
            }
        }
    }

    impl ServerHost for Instances {
        fn deliver(&self, events: Vec<LinkEvent>) -> Durability {
            let Some(pool) = self.pool.get() else {
                return Durability::NotDurable;
            };
            for event in events {
                match event {
                    LinkEvent::Ready(peer) => Self::run(pool, pool.peer_ready(&peer)),
                    LinkEvent::Lost(peer, _) => Self::run(pool, pool.peer_not_ready(&peer)),
                    // Only instances post here, and each exchange of one is told with its
                    // judgement.
                    _ => {}
                }
            }
            Durability::Now
        }

        fn deliver_member(
            &self,
            member: &str,
            events: Vec<LinkEvent>,
            judged: Judgement,
        ) -> Durability {
            let Some(pool) = self.pool.get() else {
                return Durability::NotDurable;
            };
            if judged.confirmed {
                Self::run(pool, pool.stand(member, judged.standing));
            }
            let mut receipts = Vec::new();
            for event in events {
                let keys = match event {
                    LinkEvent::Ready(peer) => pool.peer_ready(&peer),
                    LinkEvent::Lost(peer, _) => pool.peer_not_ready(&peer),
                    LinkEvent::Received(peer, bytes) => {
                        let (key, receipt) = pool.receive_member_for(
                            &peer,
                            judged.incarnation,
                            judged.standing,
                            judged.acting.clone(),
                            bytes,
                        );
                        receipts.push(receipt);
                        key.into_iter().collect()
                    }
                    _ => Vec::new(),
                };
                Self::run(pool, keys);
            }
            pool.acknowledge(&receipts).into()
        }
    }

    pub(crate) fn main() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a runtime");
        let cell: Arc<OnceLock<Arc<KitPool>>> = Arc::new(OnceLock::new());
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
            |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == OPEN),
            Instances {
                pool: Arc::clone(&cell),
            },
        )
        .expect("a server");
        let store = Arc::new(MemoryStore::new());
        server.keep_members(Arc::clone(&store) as Arc<dyn MembershipStore>, &KIT);
        let pool = Pool::new(
            KIT,
            PoolConfig {
                owner: "kit".to_string(),
                lease_ttl_ms: 600_000,
                renew_every_ms: 300_000,
            },
            Served::new(Kit),
            PoolStores::of(Arc::clone(&store)).members().values(),
            server.transport(),
            Clock {
                started: Instant::now(),
            },
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("the pool of kit: {error:?}"));
        let pool = Arc::new(pool);
        if let Some(outboxes) = pool.outboxes() {
            server.keep_outboxes(Arc::clone(outboxes));
        }
        let values = pool
            .values()
            .expect("a pool that publishes keeps the changelogs of its values");
        server.keep_subscriptions(Arc::clone(values), &KIT);
        let _ = cell.set(Arc::clone(&pool));
        // The part of a server's clock loop the kit needs: the sessions that bind an instance are
        // told of its end, whether it left, was revoked or stayed away.
        let swept = Arc::clone(&pool);
        std::thread::spawn(move || loop {
            std::thread::sleep(SWEEP_EVERY);
            Instances::run(&swept, swept.end_members());
        });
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
}
