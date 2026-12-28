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
//! "fresh_ms"}`.
//!
//! An instance of `viewer` may act for a person (docs/adr/0117, the amendment of 2026-12-27),
//! whose proof is the code of an identity provider of the kit's own, which is this program too: it
//! gives a code for what a page's address asked, redeems it once, and answers the server of whom
//! and of when it was given.
//!
//! Each line on its standard input is a command, answered by one line of JSON:
//!
//! - `end <member>` ends the incarnation `<member>` (`viewer/<id>`) is a member under, as a lease
//!   that runs out ends it: `{"ended", "incarnations"}`;
//! - `authorize <nonce> <code_challenge> <person> <ago_ms>` has the provider answer an address of
//!   these two parameters for `<person>`, whom it asked `<ago_ms>` ago: `{"code"}`;
//! - `provider away` and `provider here`: the server does not reach its provider, or does again:
//!   `{"provider"}`.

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
    use std::collections::BTreeMap;
    use std::io::{BufRead, Write};
    use std::mem::MaybeUninit;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex, OnceLock, PoisonError};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;
    use sce_browser_node_kit::machines::generated::kit_server_sm::KitServerPolicy;
    use sce_browser_node_kit::peers::{KIT, OPEN};
    use sce_rust_crypto::ed25519::KeyPair;
    use sce_rust_crypto::random::SystemRandom;
    use sce_rust_mesh::endpoint::Environment;
    use sce_rust_mesh::https::principal::{
        AddressKey, Awaited, IdentityProof, Login, PersonProof, ProofError, ProofRefused, SignIn,
        Unjudged,
    };
    use sce_rust_mesh::https::server::{
        Authenticator, Durability, HttpsServer, InPart, Judgement, KeyPins, MailboxTransport,
        MemoryCredentials, ResponseSigner, ServerHost, ServerSettings,
    };
    use sce_rust_mesh::https::LinkEvent;
    use sce_rust_mesh::peers::instance_of;
    use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
    use sce_rust_mesh::served::{Served, SessionHost};
    use sce_rust_runtime::Engine;
    use sce_rust_session_store::{MembershipStore, MemoryStore, Person, Revocation, Tenure};
    use sha2::{Digest, Sha256};
    use tokio::net::TcpListener;

    /// The freshness step every request is held to, as the echo server's.
    const FRESH_MS: u32 = 2_000;

    /// How often the instances that ended are looked for, as a generated server's clock does.
    const SWEEP_EVERY: Duration = Duration::from_millis(100);

    /// The id a client's trust set knows the server's key by.
    const KEY_ID: &str = "kit";

    /// How long an offer waits for its proof, and how long a person then stands: longer than a case
    /// of the kit, and shorter than the skew of a clock the server takes, so that a page whose clock
    /// is set forward by either still speaks.
    const LOGIN: Login = Login {
        login_ms: 60_000,
        person_ttl_ms: 120_000,
        proof: PersonProof::Accepted,
    };

    /// How old an authentication the server takes of a person who was not asked anew.
    const MAX_AGE_MS: u64 = 86_400_000;

    /// The identity provider of the kit, and the server's port of it.
    #[derive(Default)]
    struct Provider {
        away: AtomicBool,
        given: Mutex<BTreeMap<String, Given>>,
    }

    /// What a code was given for.
    struct Given {
        nonce: String,
        code_challenge: String,
        person: String,
        proved_ms: u64,
    }

    impl Provider {
        /// The code for an address of `nonce` and `code_challenge`, answered by `person`, who was
        /// asked `ago_ms` ago.
        fn authorize(
            &self,
            nonce: &str,
            code_challenge: &str,
            person: &str,
            ago_ms: u64,
        ) -> String {
            let mut given = self.given.lock().unwrap_or_else(PoisonError::into_inner);
            let code = format!("code-{}-{}", wall_ms(), given.len());
            given.insert(
                code.clone(),
                Given {
                    nonce: nonce.to_string(),
                    code_challenge: code_challenge.to_string(),
                    person: person.to_string(),
                    proved_ms: wall_ms().saturating_sub(ago_ms),
                },
            );
            code
        }

        fn reached(&self) -> Result<(), Unjudged> {
            if self.away.load(Ordering::Relaxed) {
                return Err(Unjudged::Unreachable);
            }
            Ok(())
        }
    }

    impl IdentityProof for Provider {
        fn verify(
            &self,
            proof: &[u8],
            awaited: &Awaited<'_>,
            now_ms: u64,
        ) -> Result<Person, ProofError> {
            self.reached().map_err(ProofError::Unavailable)?;
            let proof: serde_json::Value =
                serde_json::from_slice(proof).map_err(|_| ProofRefused::Malformed)?;
            let (Some(code), Some(verifier)) =
                (proof["code"].as_str(), proof["code_verifier"].as_str())
            else {
                return Err(ProofRefused::Malformed.into());
            };
            // RFC 6749, section 4.1.2: a code is redeemed once, whatever comes of it.
            let given = self
                .given
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(code)
                .ok_or(ProofRefused::Code)?;
            if URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)) != given.code_challenge {
                return Err(ProofRefused::Code.into());
            }
            if given.nonce != awaited.challenge.text() {
                return Err(ProofRefused::Challenge.into());
            }
            if !awaited.takes(given.proved_ms, MAX_AGE_MS, 0, now_ms) {
                return Err(ProofRefused::NotFresh.into());
            }
            Ok(Person {
                issuer: "https://id.example".to_string(),
                subject: given.person,
                proved_ms: given.proved_ms,
                method: "code".to_string(),
            })
        }

        fn sign_in(&self, _now_ms: u64) -> Result<Option<SignIn>, Unjudged> {
            self.reached()?;
            Ok(Some(SignIn {
                authorization_endpoint: "https://id.example/authorize?tenant=kit".to_string(),
                parameters: vec![
                    ("response_type", "code".to_string()),
                    ("client_id", KEY_ID.to_string()),
                    ("code_challenge_method", "S256".to_string()),
                    ("max_age", (MAX_AGE_MS / 1_000).to_string()),
                ],
                logout: Some("https://id.example/end?client_id=kit".to_string()),
            }))
        }
    }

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
            self.take(member, events, judged, false).durability
        }

        fn deliver_in_part(
            &self,
            events: Vec<LinkEvent>,
            member: Option<(&str, Judgement)>,
        ) -> InPart {
            match member {
                None => self.deliver(events).into(),
                Some((member, judged)) => self.take(member, events, judged, true),
            }
        }
    }

    impl Instances {
        /// Take in what the exchange of `member` carried, and say what its `200` may acknowledge:
        /// where `partly` says its client goes on without some of it, the rest.
        fn take(
            &self,
            member: &str,
            events: Vec<LinkEvent>,
            judged: Judgement,
            partly: bool,
        ) -> InPart {
            let Some(pool) = self.pool.get() else {
                return Durability::NotDurable.into();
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
            if partly {
                pool.acknowledge_in_part(&receipts).into()
            } else {
                Durability::from(pool.acknowledge(&receipts)).into()
            }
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
        let provider = Arc::new(Provider::default());
        server.keep_principals(
            Arc::clone(&provider) as Arc<dyn IdentityProof>,
            [(OPEN.to_string(), LOGIN)],
            AddressKey::keep(&*store, &mut SystemRandom)
                .expect("the store keeps a secret")
                .0,
        );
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
            let words: Vec<&str> = line.split_whitespace().collect();
            let answer = match words.as_slice() {
                ["end", member] => {
                    let ended = store
                        .end_revoked(Revocation::Instance(member))
                        .map(|ended| ended.len());
                    serde_json::json!({ "ended": member, "incarnations": ended.ok() })
                }
                ["authorize", nonce, code_challenge, person, ago_ms] => {
                    let ago_ms = ago_ms.parse().unwrap_or(0);
                    let code = provider.authorize(nonce, code_challenge, person, ago_ms);
                    serde_json::json!({ "code": code })
                }
                ["provider", word @ ("away" | "here")] => {
                    provider.away.store(*word == "away", Ordering::Relaxed);
                    serde_json::json!({ "provider": word })
                }
                _ => {
                    // Answered all the same, so that whoever asks by this line does not wait.
                    eprintln!("not a command: {line}");
                    serde_json::Value::Null
                }
            };
            println!("{answer}");
            std::io::stdout().flush().expect("stdout is open");
        }
        match runtime.block_on(serving) {
            Ok(stopped) => eprintln!("the server stopped: {stopped}"),
            Err(error) => eprintln!("the server's task ended: {error}"),
        }
    }
}
