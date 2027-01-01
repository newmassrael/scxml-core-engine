// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server suite of docs/adr/0152, step 5, as far as a server and its native clients carry
//! it: instances no list names, each subscribing to five values through the client a machine's
//! router hands its subscribe to, and a change kept by the pool's write told to the server as the
//! pool tells it (`PublishedValues::changed`, which is the crate's). Run in the crate for that
//! call: what a pool writes and restores is the pool's own suite. Beside the many, one client
//! that reads its responses one byte at a time, the server stopped and started again over the
//! store it kept, and a client absent while its value's floor passed the cursor it held.

use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::{AtomicUsize, Ordering};
use std::collections::HashMap;
use std::io::{Read, Write as _};
use std::net::{SocketAddr, TcpStream};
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
use crate::https::{Credential, HttpsFailure, HttpsRequest, HttpsResponse, HttpsTransport};
use crate::inbound::Delivery;
use crate::link::LinkEvent;
use crate::peers::{
    instance_of, EdgeRates, Follows, HttpsAuthenticator, Instances, KeyFrom, Machine, Members,
    OpenPeer, Peer, PeerLink, Receipt, Sessions, Subscribable, Subscribed,
};
use crate::reconnect::Backoff;
use crate::router::{PeerConfig, Responders};
use crate::values::holding::Holding;
use crate::values::{PublishedValues, ONE_ROW};

/// The record of each value: one unsigned field `id`.
const RECORD: &str = r#"{"record":[["id",false,{"uint":32},null]]}"#;

/// The five values the pool's one session publishes, each to every instance of `phone`.
const VALUES: [&str; 5] = ["a", "b", "c", "d", "e"];

/// How long a client asks to be held, and the server holds it at most.
const HOLD: Duration = Duration::from_secs(5);

/// The id of the key the server signs its responses with.
const SIGNING: &str = "server-2026";

/// The seed of that key, which a server started again signs with too.
const SIGNING_SEED: [u8; 32] = [3; 32];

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
                blobs: None,
            },
        },
        members: Members {
            lease_ms: 600_000,
            provisional_ms: 600_000,
            max_instances: 1_000,
            max_subscriptions: 5,
            person: None,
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
        observes: None,
        subscribable: &[
            published(VALUES[0]),
            published(VALUES[1]),
            published(VALUES[2]),
            published(VALUES[3]),
            published(VALUES[4]),
        ],
        readable: &[],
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
    /// The server's runtime: held so that the server runs for as long as the test does, and
    /// dropped to stop it at once. `None` while it is stopped.
    runtime: Option<tokio::runtime::Runtime>,
    address: SocketAddr,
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
    /// What was read from `events` and not yet looked at: what a client told while the suite
    /// waited on others.
    backlog: RefCell<VecDeque<(usize, LinkEvent)>>,
    /// What each client last told its machine it holds of its subscriptions.
    held: RefCell<HashMap<usize, Holding>>,
}

/// A server of `CLOUD` over `store`, on `listen`, signing with the suite's key: its runtime, the
/// values it serves, and the address it took.
fn serve(
    store: &Arc<MemoryStore>,
    listen: &str,
) -> (tokio::runtime::Runtime, Arc<PublishedValues>, SocketAddr) {
    let server = HttpsServer::new(
        ServerSettings {
            max_hold: HOLD,
            rates: EdgeRates::NONE,
            // Every client of the suite connects from the loopback address.
            max_connections_per_address: 2_000,
            signer: Some(ResponseSigner::new(
                SIGNING,
                KeyPair::from_seed(&SIGNING_SEED),
            )),
            ..ServerSettings::default()
        },
        Authenticator::Key(KeyPins::first_use(Arc::new(MemoryCredentials::new()))),
        |name: &str| instance_of(name).is_some_and(|(machine, _)| machine == "phone"),
        Taking,
    )
    .expect("a server");
    server.keep_members(Arc::clone(store) as Arc<dyn MembershipStore>, &CLOUD);
    let values = Arc::new(PublishedValues::new(
        Arc::clone(store) as Arc<dyn PublishingStore>
    ));
    server.keep_subscriptions(Arc::clone(&values), &CLOUD);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("a runtime");
    let listener = runtime
        .block_on(TcpListener::bind(listen))
        .expect("a loopback port");
    let address = listener.local_addr().expect("its address");
    runtime.spawn(async move {
        let _ = server.serve(listener, None).await;
    });
    (runtime, values, address)
}

impl Suite {
    /// The server, its session's values started at `id` 0 by the pool's first write.
    fn new() -> Self {
        let trusted = TrustedKey {
            id: SIGNING.to_string(),
            public_key: KeyPair::from_seed(&SIGNING_SEED).public_key(),
        };
        let store = Arc::new(MemoryStore::new());
        let fence = SessionStore::acquire(&*store, "", "pool", LATEST_MOMENT, 0)
            .expect("a lease on the session")
            .fence;
        let (runtime, values, address) = serve(&store, "127.0.0.1:0");
        let port = Arc::new(
            HyperTransport::new(
                AdapterSettings {
                    proxy: ProxyPolicy::Direct,
                    ..AdapterSettings::default()
                },
                sce_rust_tls::default_provider(),
            )
            .expect("an adapter"),
        );
        let (told, events) = mpsc::channel();
        let mut suite = Suite {
            runtime: Some(runtime),
            address,
            base: alloc::format!("http://{address}"),
            store,
            values,
            fence,
            version: 0,
            trusted,
            port,
            events,
            told,
            backlog: RefCell::new(VecDeque::new()),
            held: RefCell::new(HashMap::new()),
        };
        let start: Vec<Vec<u8>> = VALUES.iter().map(|_| row(0)).collect();
        let rows: Vec<[Row<'_>; 1]> = start
            .iter()
            .map(|bytes| [Row::new(ONE_ROW, bytes, &[])])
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

    /// Stop the server at once, as a process killed between two writes stops: every exchange it
    /// held or was answering ends with its connection, and nothing it kept in memory is kept.
    fn kill(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
    }

    /// Start the server again over the store it kept, on the address its clients post to.
    fn restart(&mut self) {
        let (runtime, values, address) = serve(&self.store, &self.address.to_string());
        assert_eq!(address, self.address);
        self.runtime = Some(runtime);
        self.values = values;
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

    /// The instance `a<number>` of `phone`, started over `port` holding `values` of its
    /// subscriptions, telling the suite what it tells its machine.
    fn start(&self, number: usize, port: Arc<dyn HttpsTransport>, values: Holding) -> HttpsClient {
        let mut seed = [0u8; 32];
        seed[..8].copy_from_slice(&(number as u64).to_le_bytes());
        seed[31] = 1;
        let told = self.told.clone();
        HttpsClient::start(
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
                values,
                ..ClientSettings::new(
                    self.base.clone(),
                    "phone",
                    "cloud",
                    Credential::Key(RequestSigner::new(KeyPair::from_seed(&seed))),
                )
            },
            port,
            move |event| {
                let _ = told.send((number, event));
            },
        )
        .expect("a client")
    }

    /// The instance `a<number>` of `phone`, started, subscribed to every value of `VALUES`
    /// through its transport, telling the suite what it tells its machine.
    fn client(&self, number: usize) -> HttpsClient {
        let client = self.start(
            number,
            Arc::clone(&self.port) as Arc<dyn HttpsTransport>,
            Holding::new(),
        );
        subscribe_all(&client);
        client
    }

    /// The next thing a client told its machine, within `within`: what waited first. What a
    /// client holds is noted as it is told.
    fn next(&self, within: Duration) -> Option<(usize, LinkEvent)> {
        if let Some(told) = self.backlog.borrow_mut().pop_front() {
            return Some(told);
        }
        let (client, event) = self.events.recv_timeout(within).ok()?;
        if let LinkEvent::ValuesHeld(_, held) = &event {
            self.held.borrow_mut().insert(client, held.clone());
        }
        Some((client, event))
    }

    /// What `client` told its machine it holds, once everything it told within `settle` is
    /// read: what its host would have kept last.
    fn held_by(&self, client: usize, settle: Duration) -> Holding {
        let mut kept = VecDeque::new();
        let started = Instant::now();
        while let Some(told) = self.next(settle.saturating_sub(started.elapsed())) {
            kept.push_back(told);
            if started.elapsed() >= settle {
                break;
            }
        }
        self.backlog.borrow_mut().extend(kept);
        self.held
            .borrow()
            .get(&client)
            .cloned()
            .expect("the client told what it holds")
    }

    /// Wait until each client of `clients` told its machine each value of `values` holds its
    /// `id`, once, or `within` passed: how long it took. What other clients told meanwhile waits
    /// for a later look. Panics on a subscription that ended, a value told twice or with another
    /// `id`, or what was not told in time.
    fn told_within(
        &self,
        clients: core::ops::Range<usize>,
        values: &[(&str, u32)],
        within: Duration,
    ) -> Duration {
        let started = Instant::now();
        let mut owed: HashMap<(usize, String), u32> = clients
            .clone()
            .flat_map(|client| {
                values
                    .iter()
                    .map(move |(value, id)| ((client, value.to_string()), *id))
            })
            .collect();
        let mut others = VecDeque::new();
        while !owed.is_empty() {
            let left = within.saturating_sub(started.elapsed());
            let Some((client, event)) = self.next(left) else {
                panic!(
                    "{} values were not told within {within:?}, among them {:?}",
                    owed.len(),
                    owed.keys().next()
                );
            };
            if !clients.contains(&client) {
                others.push_back((client, event));
                continue;
            }
            match event {
                LinkEvent::Notified(peer, value, told) => {
                    assert_eq!(peer, "cloud");
                    let Some(id) = owed.remove(&(client, value.clone())) else {
                        panic!("client {client} was told {value} again, or one not owed: {told}");
                    };
                    assert_eq!(told, data(id), "client {client}, value {value}");
                }
                LinkEvent::Unsubscribed(_, value, why) => {
                    panic!("client {client}: the subscription to {value} ended: {why}")
                }
                _ => {}
            }
        }
        let took = started.elapsed();
        let mut backlog = self.backlog.borrow_mut();
        for told in others.into_iter().rev() {
            backlog.push_front(told);
        }
        took
    }

    /// Nothing the clients tell their machines of a value for `quiet`.
    fn told_nothing(&self, quiet: Duration) {
        let started = Instant::now();
        while let Some((client, event)) = self.next(quiet.saturating_sub(started.elapsed())) {
            assert!(
                !matches!(event, LinkEvent::Notified(..) | LinkEvent::Unsubscribed(..)),
                "client {client}: {event:?}"
            );
            if started.elapsed() >= quiet {
                break;
            }
        }
    }
}

/// Hand `client` the subscribe of its machine to `value`, or its end of that subscription.
fn ask(client: &HttpsClient, value: &str, ends: bool) {
    let asked = ValueAsk {
        value,
        ends,
        data: "{}",
    };
    assert!(
        matches!(client.transport().subscribe("cloud", &asked), Some(Ok(()))),
        "the client takes what is asked of {value}"
    );
}

/// Hand `client` the subscribe of its machine to every value of `VALUES`.
fn subscribe_all(client: &HttpsClient) {
    for value in VALUES {
        ask(client, value, false);
    }
}

/// Every value of `VALUES` holding `id`.
fn every(id: u32) -> Vec<(&'static str, u32)> {
    VALUES.iter().map(|&value| (value, id)).collect()
}

/// A port that counts the exchanges begun on it.
struct Counting {
    port: Arc<HyperTransport>,
    begun: AtomicUsize,
}

impl HttpsTransport for Counting {
    fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure> {
        self.begun.fetch_add(1, Ordering::Relaxed);
        self.port.exchange(request)
    }
}

/// A port that carries each exchange over a connection of its own, as HTTP/1.1, and reads the
/// response one byte at a time, `pause` after each: a client on a link that slow, or one that
/// does not read what it asked for.
struct Trickling {
    pause: Duration,
}

impl HttpsTransport for Trickling {
    fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure> {
        let other = |words: &str| HttpsFailure::Other(words.to_string());
        let rest = request
            .url
            .strip_prefix("http://")
            .ok_or_else(|| other("not an http URL"))?;
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let mut stream = TcpStream::connect(authority).map_err(|_| HttpsFailure::Connect)?;
        stream
            .set_read_timeout(Some(request.timeout))
            .map_err(|error| other(&error.to_string()))?;
        let mut head = alloc::format!(
            "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Length: {}\r\nConnection: close\r\n",
            request.body.len()
        );
        for (name, value) in &request.headers {
            head.push_str(&alloc::format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&request.body))
            .map_err(|error| other(&error.to_string()))?;
        let mut read = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            match stream.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => read.push(byte[0]),
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Err(HttpsFailure::Timeout)
                }
                Err(error) => return Err(other(&error.to_string())),
            }
            std::thread::sleep(self.pause);
        }
        response_of(&read).ok_or_else(|| other("a response that is not HTTP/1.1"))
    }
}

/// The HTTP/1.1 response `read` holds whole, its body read by `Transfer-Encoding: chunked` when
/// it says so and else as everything after the head.
fn response_of(read: &[u8]) -> Option<HttpsResponse> {
    let end = read.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = core::str::from_utf8(&read[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .collect();
    let mut body = read[end + 4..].to_vec();
    let chunked = headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("transfer-encoding") && value.eq_ignore_ascii_case("chunked")
    });
    if chunked {
        let mut whole = Vec::new();
        let mut at = 0;
        loop {
            let line_end = at + body[at..].windows(2).position(|window| window == b"\r\n")?;
            let size_text = core::str::from_utf8(&body[at..line_end]).ok()?;
            let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
            at = line_end + 2;
            if size == 0 {
                break;
            }
            whole.extend_from_slice(body.get(at..at + size)?);
            at += size + 2;
        }
        body = whole;
    }
    Some(HttpsResponse {
        status,
        headers,
        body,
    })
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

/// The edit that removes the one row of `value`, keeping one removal marker: two of them move the
/// value's floor past every version before the first (docs/adr/0152, D3).
fn removed(value: &str) -> ValueWrite<'_> {
    ValueWrite {
        of: Published { value, viewer: "" },
        edit: Edit::Change {
            rows: &[],
            removed: &[ONE_ROW],
            markers: Markers {
                tombstones: 1,
                retention_ms: 60_000,
            },
        },
    }
}

/// The one row of a value holding `id`, for an edit: `bytes` is `row(id)`.
fn one_row(bytes: &[u8]) -> [Row<'_>; 1] {
    [Row::new(ONE_ROW, bytes, &[])]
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
    suite.told_within(0..CLIENTS, &every(0), Duration::from_secs(60));

    let bytes = row(1);
    let rows = [Row::new(ONE_ROW, &bytes, &[])];
    suite.write(&[changed(VALUES[0], &rows)]);
    let took = suite.told_within(0..CLIENTS, &[(VALUES[0], 1)], HOLD);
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
    suite.told_within(0..GONE, &every(0), Duration::from_secs(30));
    drop(gone);
    let live: Vec<HttpsClient> = (GONE..GONE + LIVE)
        .map(|number| suite.client(number))
        .collect();
    suite.told_within(GONE..GONE + LIVE, &every(0), Duration::from_secs(30));

    let bytes = row(2);
    let rows = [Row::new(ONE_ROW, &bytes, &[])];
    let writing = Instant::now();
    suite.write(&[changed(VALUES[2], &rows)]);
    assert!(
        writing.elapsed() < Duration::from_secs(1),
        "the write waited on its subscribers"
    );
    let took = suite.told_within(GONE..GONE + LIVE, &[(VALUES[2], 2)], HOLD);
    assert!(took < HOLD, "{took:?}");
    drop(live);
}

/// docs/adr/0152, D5: a value subscribed to while a poll is held is told its next change when it
/// is kept, and not when that poll's hold runs out. The poll named what the client held as it
/// began, the subscribe went out beside it, and a change of the new value is owed to nothing the
/// poll named. Red if a held poll goes on waiting once the client subscribed to more than it names.
#[test]
fn a_value_subscribed_to_beside_a_held_poll_is_told_its_next_change_at_once() {
    let mut suite = Suite::new();
    let client = suite.start(
        0,
        Arc::clone(&suite.port) as Arc<dyn HttpsTransport>,
        Holding::new(),
    );
    ask(&client, VALUES[0], false);
    suite.told_within(0..1, &[(VALUES[0], 0)], Duration::from_secs(30));
    // The poll that names the first value is held by now.
    std::thread::sleep(Duration::from_millis(500));
    ask(&client, VALUES[2], false);
    suite.told_within(0..1, &[(VALUES[2], 0)], Duration::from_secs(30));

    let bytes = row(2);
    suite.write(&[changed(VALUES[2], &one_row(&bytes))]);
    let took = suite.told_within(0..1, &[(VALUES[2], 2)], HOLD * 2);
    assert!(
        took < HOLD / 2,
        "the change waited {took:?} for the poll's hold to run out"
    );
    drop(client);
}

/// docs/adr/0152, D5: a client that subscribed to a value and gave it up polls as one that never
/// did: over two holds with nothing owed it begins no more exchanges than the holds that ran out.
/// Red if a poll is answered at once for as long as it names less than the client once did.
#[test]
fn a_client_that_gave_a_value_up_is_held_as_before() {
    let suite = Suite::new();
    let port = Arc::new(Counting {
        port: Arc::clone(&suite.port),
        begun: AtomicUsize::new(0),
    });
    let client = suite.start(
        0,
        Arc::clone(&port) as Arc<dyn HttpsTransport>,
        Holding::new(),
    );
    ask(&client, VALUES[0], false);
    ask(&client, VALUES[2], false);
    suite.told_within(
        0..1,
        &[(VALUES[0], 0), (VALUES[2], 0)],
        Duration::from_secs(30),
    );
    ask(&client, VALUES[2], true);
    // The end is asked, answered, and the poll beside it begun again.
    std::thread::sleep(Duration::from_secs(1));

    let before = port.begun.load(Ordering::Relaxed);
    std::thread::sleep(HOLD * 2);
    let begun = port.begun.load(Ordering::Relaxed) - before;
    assert!(
        begun <= 3,
        "{begun} exchanges were begun over two holds with nothing owed"
    );
    drop(client);
}

/// docs/adr/0152, step 5: a subscriber that reads each response one byte at a time costs the
/// others nothing: twenty clients that read as fast as they can are told a change within the
/// hold, beside it as without it, and the write that keeps it waits for none; the slow one is
/// told every value too, each once. Red if a response is written to its client under a lock the
/// others' responses or the write wait on, or if a slow client's exchange holds the due map.
#[test]
fn a_subscriber_that_reads_one_byte_at_a_time_delays_no_other() {
    const LIVE: usize = 20;
    const SLOW: usize = LIVE;
    let mut suite = Suite::new();
    let live: Vec<HttpsClient> = (0..LIVE).map(|number| suite.client(number)).collect();
    suite.told_within(0..LIVE, &every(0), Duration::from_secs(30));
    let first = row(1);
    suite.write(&[changed(VALUES[0], &one_row(&first))]);
    let alone = suite.told_within(0..LIVE, &[(VALUES[0], 1)], HOLD);

    let slow = suite.start(
        SLOW,
        Arc::new(Trickling {
            pause: Duration::from_millis(2),
        }),
        Holding::new(),
    );
    subscribe_all(&slow);
    let mut told_first = every(0);
    told_first[0] = (VALUES[0], 1);
    suite.told_within(SLOW..SLOW + 1, &told_first, Duration::from_secs(120));

    let second = row(2);
    let writing = Instant::now();
    suite.write(&[changed(VALUES[1], &one_row(&second))]);
    assert!(
        writing.elapsed() < Duration::from_secs(1),
        "the write waited on its subscribers"
    );
    let beside = suite.told_within(0..LIVE, &[(VALUES[1], 2)], HOLD);
    assert!(
        beside < HOLD,
        "told {beside:?} after the write beside the slow client, {alone:?} without it"
    );
    suite.told_within(SLOW..SLOW + 1, &[(VALUES[1], 2)], Duration::from_secs(120));
    suite.told_nothing(Duration::from_millis(500));
    drop(slow);
    drop(live);
}

/// docs/adr/0152, step 5 and D3: the server killed between two writes, the second kept while it
/// is down, and started again over the store it kept: every client resumes from the cursor it holds, is told
/// the change it missed once, and is given no reset, which would tell it the four values that
/// did not move again; a change kept after reaches every one within the hold. Red if what a
/// subscription is owed is read from anything the server kept in memory and not from the cursor
/// and the changelog.
#[test]
fn every_subscriber_resumes_without_a_reset_after_the_server_restarts() {
    const CLIENTS: usize = 20;
    let mut suite = Suite::new();
    let clients: Vec<HttpsClient> = (0..CLIENTS).map(|number| suite.client(number)).collect();
    suite.told_within(0..CLIENTS, &every(0), Duration::from_secs(30));

    suite.kill();
    let first = row(1);
    suite.write(&[changed(VALUES[0], &one_row(&first))]);
    suite.restart();
    suite.told_within(0..CLIENTS, &[(VALUES[0], 1)], Duration::from_secs(30));
    suite.told_nothing(Duration::from_secs(1));

    let third = row(3);
    suite.write(&[changed(VALUES[2], &one_row(&third))]);
    let took = suite.told_within(0..CLIENTS, &[(VALUES[2], 3)], HOLD);
    assert!(took < HOLD, "{took:?}");
    suite.told_nothing(Duration::from_millis(500));
    drop(clients);
}

/// docs/adr/0152, step 5 and D3: a client stopped while its value removed its row twice, one
/// marker kept, so the value's floor passed the cursor it held, and started again from what its
/// host kept (`ClientSettings::values`), subscribing to nothing anew: it is given the value
/// whose floor it fell below once, as a reset, the four whose cursors still stand nothing, and
/// then each change as it comes. Red if a cursor below the floor is answered with a unit, or the
/// restarted client does not name the cursors it was given.
#[test]
fn a_subscriber_absent_past_its_floor_is_given_one_reset_and_then_its_changes() {
    let mut suite = Suite::new();
    let absent = suite.client(0);
    suite.told_within(0..1, &every(0), Duration::from_secs(30));
    absent.stop();
    let held = suite.held_by(0, Duration::from_millis(200));

    let (one, two) = (row(1), row(2));
    suite.write(&[removed(VALUES[0])]);
    suite.write(&[changed(VALUES[0], &one_row(&one))]);
    suite.write(&[removed(VALUES[0])]);
    suite.write(&[changed(VALUES[0], &one_row(&two))]);

    let back = suite.start(0, Arc::clone(&suite.port) as Arc<dyn HttpsTransport>, held);
    suite.told_within(0..1, &[(VALUES[0], 2)], Duration::from_secs(30));
    suite.told_nothing(Duration::from_secs(1));

    let three = row(3);
    suite.write(&[changed(VALUES[0], &one_row(&three))]);
    let took = suite.told_within(0..1, &[(VALUES[0], 3)], HOLD);
    assert!(took < HOLD, "{took:?}");
    drop(back);
}
