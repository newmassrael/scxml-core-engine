// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server suite of docs/adr/0152, step 5, as far as a server and its native clients carry
//! it: instances no list names, each subscribing to five values through the client a machine's
//! router hands its subscribe to, and a change kept by the pool's write told to the server as the
//! pool tells it (`PublishedValues::changed`, which is the crate's). Run in the crate for that
//! call: what a pool writes and restores is the pool's own suite.

use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::collections::HashSet;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_session_store::{
    Edit, Markers, MembershipStore, MemoryStore, Published, PublishingStore, Row, SessionStore,
    ValueWrite, Write, LATEST_MOMENT,
};
use tokio::net::TcpListener;

use super::{
    Authenticator, Durability, HttpsServer, Judgement, KeyPins, MemoryCredentials, ResponseSigner,
    ServerHost, ServerSettings,
};
use crate::endpoint::{Transport, ValueAsk};
use crate::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use crate::https::client::{ClientSettings, HttpsClient};
use crate::https::signature::RequestSigner;
use crate::https::Credential;
use crate::inbound::Delivery;
use crate::link::LinkEvent;
use crate::peers::{
    instance_of, EdgeRates, Follows, HttpsAuthenticator, Instances, KeyFrom, Machine, Members,
    OpenPeer, Peer, PeerLink, Receipt, Sessions, Subscribable, Subscribed,
};
use crate::reconnect::Backoff;
use crate::router::{PeerConfig, Responders};
use crate::values::{PublishedValues, ONE_ROW};

/// The record of each value: one unsigned field `id`.
const RECORD: &str = r#"{"record":[["id",false,{"uint":32},null]]}"#;

/// The five values the pool's one session publishes, each to every instance of `phone`.
const VALUES: [&str; 5] = ["a", "b", "c", "d", "e"];

/// How long a client asks to be held, and the server holds it at most.
const HOLD: Duration = Duration::from_secs(5);

/// The id of the key the server signs its responses with.
const SIGNING: &str = "server-2026";

const fn published(value: &'static str) -> Subscribable {
    Subscribable {
        value,
        audience: &["phone"],
        tombstones: 8,
        tombstone_retention_ms: 60_000,
        record: RECORD,
    }
}

const fn subscribed(value: &'static str) -> Subscribed {
    Subscribed {
        value,
        key_from: KeyFrom::One,
        record: RECORD,
    }
}

/// What a client of `phone` may subscribe to: every value of `VALUES`.
const SUBSCRIBED: [Subscribed; 5] = [
    subscribed(VALUES[0]),
    subscribed(VALUES[1]),
    subscribed(VALUES[2]),
    subscribed(VALUES[3]),
    subscribed(VALUES[4]),
];

/// The machine `cloud`: a keyed pool of one session that publishes `VALUES` to the instances
/// of the open machine `phone`, any number of them, each holding at most five subscriptions.
const CLOUD: Machine = Machine {
    name: "cloud",
    dedup_window: 64,
    gap_timeout_ms: 50,
    peers: &[],
    open_peers: &[OpenPeer {
        peer: Peer {
            name: "phone",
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
                max_hold_ms: 5_000,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 64,
                max_clients: 100_000,
                max_response_bytes: 1_048_576,
                rate: EdgeRates::NONE,
                trusted_proxies: &[],
                sign: Some(SIGNING),
                max_skew_ms: 300_000,
                fresh_ms: None,
                receipt: Receipt::Transport,
                retain_ms: 60_000,
            },
        },
        members: Members {
            lease_ms: 600_000,
            provisional_ms: 600_000,
            max_instances: 1_000,
            max_subscriptions: 5,
        },
    }],
    instances: Instances::One,
    sessions: Some(Sessions {
        key_from: KeyFrom::One,
        max_key_bytes: 0,
        idle_ms: 60_000,
        max_live: 8,
        max_inbox: 64,
        commit_delay_us: 0,
        follows: Follows::NONE,
        position_from: None,
        subscribable: &[
            published(VALUES[0]),
            published(VALUES[1]),
            published(VALUES[2]),
            published(VALUES[3]),
            published(VALUES[4]),
        ],
    }),
};

/// A host that takes in every exchange: the instances carry nothing but their subscriptions.
struct Taking;

impl ServerHost for Taking {
    fn deliver(&self, _: Vec<LinkEvent>) -> Durability {
        Durability::Now
    }

    fn deliver_member(&self, _: &str, _: Vec<LinkEvent>, _: Judgement) -> Durability {
        Durability::Now
    }
}

/// The value `id` as the client tells its machine: the record read back as JSON.
fn data(id: u32) -> String {
    alloc::format!(r#"{{"id":{id}}}"#)
}

/// The value `id` as the session keeps it: the record's deterministic CBOR.
fn row(id: u32) -> Vec<u8> {
    sce_rust_runtime::record_cbor::encode(&data(id), RECORD).expect("a value of the record")
}

/// A server of `CLOUD` on a loopback port and the store its pool keeps the session, its members
/// and its changelogs in, with the clients it serves and what each told its machine.
struct Suite {
    // Held so that the server runs for as long as the test does.
    _runtime: tokio::runtime::Runtime,
    base: String,
    store: Arc<MemoryStore>,
    values: Arc<PublishedValues>,
    /// The fence of the pool's lease on its one session.
    fence: u64,
    /// The session's version the last write made.
    version: u64,
    trusted: TrustedKey,
    port: Arc<HyperTransport>,
    events: mpsc::Receiver<(usize, LinkEvent)>,
    told: mpsc::Sender<(usize, LinkEvent)>,
}

impl Suite {
    /// The server, its session's values started at `id` 0 by the pool's first write.
    fn new() -> Self {
        let key = KeyPair::from_seed(&[3u8; 32]);
        let trusted = TrustedKey {
            id: SIGNING.to_string(),
            public_key: key.public_key(),
        };
        let server = HttpsServer::new(
            ServerSettings {
                max_hold: HOLD,
                rates: EdgeRates::NONE,
                // Every client of the suite connects from the loopback address.
                max_connections_per_address: 2_000,
                signer: Some(ResponseSigner::new(SIGNING, key)),
                ..ServerSettings::default()
            },
            Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
            |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
            Taking,
        )
        .expect("a server");
        let store = Arc::new(MemoryStore::new());
        server.keep_members(Arc::clone(&store) as Arc<dyn MembershipStore>, &CLOUD);
        let values = Arc::new(PublishedValues::new(
            Arc::clone(&store) as Arc<dyn PublishingStore>
        ));
        server.keep_subscriptions(Arc::clone(&values), &CLOUD);
        let fence = SessionStore::acquire(&*store, "", "pool", LATEST_MOMENT, 0)
            .expect("a lease on the session")
            .fence;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a runtime");
        let listener = runtime
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .expect("a loopback port");
        let address = listener.local_addr().expect("its address");
        runtime.spawn(async move {
            let _ = server.serve(listener, None).await;
        });
        let port = Arc::new(
            HyperTransport::new(AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            })
            .expect("an adapter"),
        );
        let (told, events) = mpsc::channel();
        let mut suite = Suite {
            _runtime: runtime,
            base: alloc::format!("http://{address}"),
            store,
            values,
            fence,
            version: 0,
            trusted,
            port,
            events,
            told,
        };
        let start: Vec<Vec<u8>> = VALUES.iter().map(|_| row(0)).collect();
        let rows: Vec<[Row<'_>; 1]> = start
            .iter()
            .map(|bytes| {
                [Row {
                    key: ONE_ROW,
                    bytes,
                    blobs: &[],
                }]
            })
            .collect();
        let edits: Vec<ValueWrite<'_>> = VALUES
            .iter()
            .zip(&rows)
            .map(|(&value, rows)| ValueWrite {
                of: Published { value, viewer: "" },
                edit: Edit::Start {
                    generation: &[1; 16],
                    rows,
                },
            })
            .collect();
        suite.write(&edits);
        suite
    }

    /// Keep `edits` with the session's next checkpoint, and tell the server of each value they
    /// move, as the pool does once its write answered.
    fn write(&mut self, edits: &[ValueWrite<'_>]) {
        self.version = self
            .store
            .write(
                "",
                &Write {
                    values: edits,
                    now_ms: 1_000,
                    ..Write::put(b"state", None, self.version, self.fence)
                },
            )
            .expect("a write the store keeps")
            .version;
        for edit in edits {
            self.values.changed("", edit.of.value, self.version);
        }
    }

    /// The instance `a<number>` of `phone`, started, subscribed to every value of `VALUES`
    /// through its transport, telling the suite what it tells its machine.
    fn client(&self, number: usize) -> HttpsClient {
        let mut seed = [0u8; 32];
        seed[..8].copy_from_slice(&(number as u64).to_le_bytes());
        seed[31] = 1;
        let told = self.told.clone();
        let client = HttpsClient::start(
            ClientSettings {
                hold: HOLD,
                exchange_timeout: Duration::from_secs(15),
                backoff: Backoff {
                    initial: Duration::from_millis(50),
                    max: Duration::from_millis(500),
                    factor: 2,
                    jitter: false,
                },
                verify: Some(alloc::vec![self.trusted.clone()]),
                instance: Some(alloc::format!("a{number}")),
                subscribed: SUBSCRIBED.to_vec(),
                ..ClientSettings::new(
                    self.base.clone(),
                    "phone",
                    "cloud",
                    Credential::Key(RequestSigner::new(KeyPair::from_seed(&seed))),
                )
            },
            Arc::clone(&self.port) as Arc<dyn crate::https::HttpsTransport>,
            move |event| {
                let _ = told.send((number, event));
            },
        )
        .expect("a client");
        let mut transport = client.transport();
        for value in VALUES {
            let ask = ValueAsk {
                value,
                ends: false,
                data: "{}",
            };
            assert!(
                matches!(transport.subscribe("cloud", &ask), Some(Ok(()))),
                "the client takes the subscribe to {value}"
            );
        }
        client
    }

    /// Wait until each client of `clients` told its machine `value` holds `id` once for each
    /// value of `values`, or `within` passed: how long it took. Panics on a subscription that
    /// ended, a value told twice, or what was not told in time.
    fn told_within(
        &self,
        clients: core::ops::Range<usize>,
        values: &[&str],
        id: u32,
        within: Duration,
    ) -> Duration {
        let started = Instant::now();
        let mut owed: HashSet<(usize, String)> = clients
            .flat_map(|client| values.iter().map(move |value| (client, value.to_string())))
            .collect();
        let expected = data(id);
        while !owed.is_empty() {
            let left = within.saturating_sub(started.elapsed());
            let Ok((client, event)) = self.events.recv_timeout(left) else {
                panic!(
                    "{} values were not told within {within:?}, among them {:?}",
                    owed.len(),
                    owed.iter().next()
                );
            };
            match event {
                LinkEvent::Notified(peer, value, told) => {
                    assert_eq!(peer, "cloud");
                    assert_eq!(told, expected, "client {client}, value {value}");
                    assert!(
                        owed.remove(&(client, value.clone())),
                        "client {client} was told {value} again"
                    );
                }
                LinkEvent::Unsubscribed(_, value, why) => {
                    panic!("client {client}: the subscription to {value} ended: {why}")
                }
                _ => {}
            }
        }
        started.elapsed()
    }

    /// Nothing the clients tell their machines of a value for `quiet`.
    fn told_nothing(&self, quiet: Duration) {
        let started = Instant::now();
        while let Ok((client, event)) = self
            .events
            .recv_timeout(quiet.saturating_sub(started.elapsed()))
        {
            assert!(
                !matches!(event, LinkEvent::Notified(..) | LinkEvent::Unsubscribed(..)),
                "client {client}: {event:?}"
            );
        }
    }
}

/// The edit that gives `value` the rows `rows`, as a later checkpoint of the session does.
fn changed<'a>(value: &'a str, rows: &'a [Row<'a>]) -> ValueWrite<'a> {
    ValueWrite {
        of: Published { value, viewer: "" },
        edit: Edit::Change {
            rows,
            removed: &[],
            markers: Markers {
                tombstones: 8,
                retention_ms: 60_000,
            },
        },
    }
}

/// docs/adr/0152, step 5: 200 instances no list names, each subscribed to five values, are each
/// told every value whole once; then one change of one value reaches every one of them within
/// the hold, as the value whole, and moves none of the other four. Red if the server's watch does
/// not wake the held exchanges (`Subscriptions::new`), if a unit tells a value whose rows did
/// not move (`Holding::take`), or if a response leaves out a session owed.
#[test]
fn a_value_reaches_every_subscriber_within_the_hold() {
    const CLIENTS: usize = 200;
    let mut suite = Suite::new();
    let clients: Vec<HttpsClient> = (0..CLIENTS).map(|number| suite.client(number)).collect();
    suite.told_within(0..CLIENTS, &VALUES, 0, Duration::from_secs(60));

    let bytes = row(1);
    let rows = [Row {
        key: ONE_ROW,
        bytes: &bytes,
        blobs: &[],
    }];
    suite.write(&[changed(VALUES[0], &rows)]);
    let took = suite.told_within(0..CLIENTS, &VALUES[..1], 1, HOLD);
    assert!(took < HOLD, "{took:?}");
    suite.told_nothing(Duration::from_millis(500));
    drop(clients);
}

/// docs/adr/0152, D5: a subscriber that stops polling costs the others nothing: twenty clients
/// subscribe and are told their values, then stop; a change kept after reaches twenty that poll
/// within the hold, and the write that kept it is told to the server without waiting for any.
/// Red if a change waits on a client that is absent (the due map), or delivers to none past it.
#[test]
fn a_subscriber_that_stops_polling_delays_no_other() {
    const GONE: usize = 20;
    const LIVE: usize = 20;
    let mut suite = Suite::new();
    let gone: Vec<HttpsClient> = (0..GONE).map(|number| suite.client(number)).collect();
    suite.told_within(0..GONE, &VALUES, 0, Duration::from_secs(30));
    drop(gone);
    let live: Vec<HttpsClient> = (GONE..GONE + LIVE)
        .map(|number| suite.client(number))
        .collect();
    suite.told_within(GONE..GONE + LIVE, &VALUES, 0, Duration::from_secs(30));

    let bytes = row(2);
    let rows = [Row {
        key: ONE_ROW,
        bytes: &bytes,
        blobs: &[],
    }];
    let writing = Instant::now();
    suite.write(&[changed(VALUES[2], &rows)]);
    assert!(
        writing.elapsed() < Duration::from_secs(1),
        "the write waited on its subscribers"
    );
    let took = suite.told_within(GONE..GONE + LIVE, &VALUES[2..3], 2, HOLD);
    assert!(took < HOLD, "{took:?}");
    drop(live);
}
