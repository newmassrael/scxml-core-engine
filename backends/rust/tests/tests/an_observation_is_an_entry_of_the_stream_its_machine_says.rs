// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A generated machine that says observations (docs/adr/0238, step 8): a
//! `<send type="sce:journal" sce:origin sce:version>` makes an entry of the
//! observed stream its host names it, of the thing and the version the machine
//! computed, raises nothing, and goes the way a pulled change goes, with the
//! state that said it. Driven first by hand, then as the one session of a keyed
//! pool (docs/adr/0112) whose store keeps an entry said again once.
//!
//! Fixture: tests/integration/observing/steward.scxml, with the records it
//! imports beside it. It is outside `integration_resources/` for the reason
//! `tools/codegen/trees/rust-integration.toml` states.
//!
//! Regeneration: none by hand. The crate's build script (build.rs) writes the
//!   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sce_forge_runtime::codec::Bounded;
use sce_rust_mesh::checkpoint::{self, Checkpoint};
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{Follows, Instances, KeyFrom, Machine, Peer, PeerLink, Sessions};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::json::Value;
use sce_rust_runtime::{journal, record_cbor, Engine, SceClock};
use sce_rust_session_store::{JournalStore, MemoryStore, StreamName, Tenure};
use sce_rust_tests::integration::steward::StewardPolicy as Policy;

/// The machine's name in its deployment, which its session is kept under.
const STEWARD: &str = "steward";

/// The observed stream it says the entries of.
const DIRECTORY: &str = "directory";

/// The key of the one session of a pool that keeps one.
const KEY: &str = "";

/// The wall clock every test starts at, the moment the steward's own account is
/// said to hold from.
const START_MS: u64 = 1_767_225_600_000;

/// How long a process holds the session's lease at a time.
const LEASE_MS: u64 = 10_000;

/// The description of the record of a changed account
/// (`sce_build::forge::payload_record::describe`).
const CHANGED_RECORD: &str = r#"{"record":[["at",false,{"int":64},null],["active",false,{"bool":{}},null],["account",false,{"text":300},null]]}"#;

/// The description of the record of a removed account.
const REMOVED_RECORD: &str =
    r#"{"record":[["at",false,{"int":64},null],["account",false,{"text":300},null]]}"#;

/// What an entry says: its stream, the thing and the version it is of, its
/// schema, and the moment it holds from.
type Said = (String, String, String, String, Option<i64>);

/// The entry of the stream [`DIRECTORY`] that says `version` of `account`.
fn of(account: &str, version: &str, schema: &str, at: i64) -> Said {
    (
        DIRECTORY.to_string(),
        account.to_string(),
        version.to_string(),
        schema.to_string(),
        Some(at),
    )
}

/// What the machine says of its own account as it starts.
fn its_own() -> Said {
    of("steward", "1", "account.changed", 1_767_225_600_000)
}

/// `version` as the text the document said.
fn text(version: &[u8]) -> String {
    String::from_utf8(version.to_vec()).expect("a version the document wrote as a text")
}

/// The machine, started, whose host names it the stream `stream` where it names
/// one.
fn started(stream: Option<&'static str>) -> Engine<Policy> {
    let mut engine = Engine::new(Policy::new());
    engine.set_clock(SceClock::Manual(0));
    if let Some(stream) = stream {
        engine.observe_into(stream);
    }
    let Ok(()) = engine.initialize();
    engine
}

/// Tell `engine` that the other system holds `account` at `version`.
fn put(engine: &mut Engine<Policy>, account: &str, version: &str, at: i64) {
    engine.raise_external_by_name("account.put", &put_data(account, version, at));
    engine.step();
}

/// The data of an `account.put`.
fn put_data(account: &str, version: &str, at: i64) -> String {
    format!(r#"{{"account":"{account}","version":"{version}","active":true,"at":{at}}}"#)
}

/// What the machine said since the last take, leaving none.
fn said(engine: &mut Engine<Policy>) -> Vec<Said> {
    engine
        .take_observed()
        .into_iter()
        .map(|observed| {
            (
                observed.stream.to_string(),
                observed.change.origin,
                text(&observed.change.version),
                observed.change.entry.schema.to_string(),
                observed.change.entry.valid_ms,
            )
        })
        .collect()
}

/// The runtime judges an origin and a version by the bounds every store holds
/// them to, so what the machine is let say no store refuses. Red if one of the
/// two numbers moves alone.
#[test]
fn an_observation_is_held_to_the_bounds_of_the_store() {
    assert_eq!(
        (journal::ORIGIN_BYTES, journal::VERSION_BYTES),
        (
            sce_rust_session_store::ORIGIN_BYTES,
            sce_rust_session_store::VERSION_BYTES
        )
    );
}

/// An observation is the entry its send wrote: the thing and the version its
/// attributes compute, the schema of its event, the record's bytes and the time
/// the schema marks. It is no fact of the machine's own journal and no event it
/// takes, though the document has a transition for each it says, and one said in
/// the initial configuration is said as any other. Red if the send raises its
/// event or keeps its entry as a fact (the generated journal send), if the two
/// texts are not the ones the attributes compute, or if the engine hands them
/// over in another order.
#[test]
fn an_observation_is_the_entry_its_send_wrote_and_raises_nothing() {
    let mut engine = started(Some(DIRECTORY));
    assert_eq!(said(&mut engine), [its_own()], "the initial configuration");

    engine.raise_external_by_name("account.put", &put_data("ada", "7", 1_767_225_700_000));
    engine.step();
    let observed = engine.take_observed();
    assert_eq!(observed.len(), 1);
    assert_eq!(
        observed[0].change.entry.data,
        record_cbor::encode(
            r#"{"account":"ada","active":true,"at":1767225700000}"#,
            CHANGED_RECORD
        )
        .unwrap_or_else(|refusal| panic!("a record of an account: {refusal:?}"))
    );
    assert_eq!(observed[0].change.entry.revision, 1);

    engine.raise_external_by_name(
        "account.renamed",
        r#"{"was":"ada","account":"lovelace","version":"8","at":1767225800000}"#,
    );
    engine.step();
    assert_eq!(
        said(&mut engine),
        [
            of("ada", "8", "account.removed", 1_767_225_800_000),
            of("lovelace", "8", "account.changed", 1_767_225_800_000),
        ],
        "the two of one block, in the order they are written"
    );
    assert!(said(&mut engine).is_empty(), "a take leaves none");

    assert!(engine.take_journal().is_empty(), "no fact of its own");
    assert_eq!(engine.policy().heard(), 0, "nothing was raised");
    assert_eq!(engine.policy().answered(), 2);
    assert_eq!(engine.policy().refused(), 0);
}

/// A machine whose host named it no stream has none to say an observation into:
/// the send is the argument error, which ends its block, and nothing is kept.
/// Red if the engine keeps an observation of no stream, or drops one in
/// silence.
#[test]
fn a_machine_that_is_no_streams_inbound_is_refused_what_it_says() {
    let mut engine = started(None);
    assert_eq!(engine.policy().refused(), 1, "the initial configuration's");
    put(&mut engine, "ada", "7", 1);
    assert_eq!(engine.policy().refused(), 2);
    assert_eq!(engine.policy().answered(), 0, "the block ended at the send");
    assert!(said(&mut engine).is_empty());
}

/// An origin or a version that is empty, or past what a store keeps, names no
/// entry: each is the argument error of the send that says it, before a store
/// would refuse the session's whole write for it, and the longest of each is
/// said. Red if one of the four is let through.
#[test]
fn an_observation_named_by_nothing_or_by_too_much_is_refused() {
    let mut engine = started(Some(DIRECTORY));
    said(&mut engine);
    let account = "a".repeat(journal::ORIGIN_BYTES);
    let version = "v".repeat(journal::VERSION_BYTES);
    for (refused, (account, version)) in [
        (String::new(), version.clone()),
        (format!("{account}a"), version.clone()),
        (account.clone(), String::new()),
        (account.clone(), format!("{version}v")),
    ]
    .into_iter()
    .enumerate()
    {
        put(&mut engine, &account, &version, 1);
        assert!(said(&mut engine).is_empty(), "case {refused}");
        assert_eq!(
            u64::from(engine.policy().refused()),
            u64::try_from(refused).expect("a case an u64 counts") + 1
        );
    }
    assert_eq!(engine.policy().answered(), 0);
    put(&mut engine, &account, &version, 1);
    assert_eq!(
        said(&mut engine),
        [of(&account, &version, "account.changed", 1)]
    );
}

/// The pool's clock, which its clones share.
#[derive(Clone)]
struct Clock {
    now: Arc<AtomicU64>,
    ids: Arc<AtomicU64>,
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.now.load(Ordering::SeqCst)).expect("a moment an i64 counts")
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    fn envelope_id(&mut self) -> [u8; 16] {
        let mut id = [0xA5; 16];
        id[8..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// A transport the steward sends nothing through.
struct Silent;

impl Transport for Silent {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("the steward answers no request, so nothing is sent to {peer}")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("the steward binds no causal group: nothing goes to {member} of {peer}")
    }
}

/// The steward as deploy.yaml would declare it: a pool of one session, whose one
/// peer is the other system, named the `inbound` of `observes`.
fn deployed(observes: Option<&'static str>) -> Machine {
    Machine {
        name: STEWARD,
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: &[Peer {
            name: "client",
            config: PeerConfig {
                transport: "custom_pipe",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&["client"]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
            link: PeerLink::WssAccept { keepalive_ms: None },
        }],
        open_peers: &[],
        instances: Instances::One,
        sessions: Some(Sessions {
            key_from: KeyFrom::One,
            max_key_bytes: 0,
            idle_ms: 1_000,
            max_live: 8,
            max_inbox: 8,
            commit_delay_us: 0,
            follows: Follows::NONE,
            position_from: None,
            observes,
            subscribable: &[],
            readable: &[],
        }),
    }
}

/// What a deployment gives each session: its machine, and nothing else.
struct Serving;

impl SessionHost<Policy> for Serving {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<Policy>,
    ) -> Result<&'s mut Policy, String> {
        Ok(Policy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<Policy>) {}
}

/// One process that serves the steward. Dropped where it stands, it is killed:
/// nothing is saved, and its lease runs out.
type Process = Pool<Served<Policy, Serving>, Silent, Clock>;

/// What outlives a process: the store that keeps the session and the journal, and
/// the clock; and how many envelopes the client sent.
struct World {
    store: MemoryStore,
    clock: Clock,
    sent: u8,
}

impl World {
    fn new() -> Self {
        Self {
            store: MemoryStore::new(),
            clock: Clock {
                now: Arc::new(AtomicU64::new(START_MS)),
                ids: Arc::new(AtomicU64::new(0)),
            },
            sent: 0,
        }
    }

    /// The process `owner`: a pool of the steward over the world's store, the
    /// `inbound` of `observes`.
    fn process(&self, owner: &str, observes: Option<&'static str>) -> Process {
        let pool = Pool::new(
            deployed(observes),
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_MS,
                renew_every_ms: LEASE_MS / 2,
            },
            Served::new(Serving),
            PoolStores::of(Arc::new(self.store.of_machine(STEWARD))),
            Silent,
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        pool
    }

    /// The other system tells `process` that it holds `account` at `version`: a
    /// request of its own each time, whatever it says.
    fn put(&mut self, process: &Process, account: &str, version: &str) {
        self.sent += 1;
        let id = [self.sent; 16];
        let data = put_data(account, version, 1_767_225_700_000);
        let envelope = Envelope {
            id: (&id).into(),
            source: Bounded::try_from("client").expect("a peer's name fits an envelope"),
            event_type: Bounded::try_from("account.put").expect("an event's name fits an envelope"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            data: Bounded::try_from(data.as_bytes()).expect("the event's data fits an envelope"),
            ..Envelope::new()
        };
        let key = process.receive("client", envelope.encode_to_vec());
        assert_eq!(key.as_deref(), Some(KEY), "placed in the one session");
        process.run(KEY);
    }

    /// Every entry the store's journal holds, in the order of their positions:
    /// an entry of a session's own stream would be the first difference read.
    fn journal(&self) -> Vec<Said> {
        self.store
            .after(0, usize::MAX)
            .expect("a read of the journal")
            .entries
            .into_iter()
            .map(|entry| {
                let stream = match entry.stream {
                    StreamName::Observed { name } => name,
                    StreamName::Session { machine, key } => {
                        panic!("a fact of the session {key:?} of {machine}")
                    }
                };
                let record = match entry.schema.as_str() {
                    "account.changed" => CHANGED_RECORD,
                    "account.removed" => REMOVED_RECORD,
                    other => panic!("an entry of {other}"),
                };
                record_cbor::decode(&entry.data, record)
                    .unwrap_or_else(|refusal| panic!("a record of its schema: {refusal:?}"));
                (
                    stream,
                    entry.origin.expect("the thing an observation is of"),
                    text(&entry.version),
                    entry.schema,
                    entry.valid_ms,
                )
            })
            .collect()
    }

    /// The session's durable checkpoint.
    fn saved(&self) -> Checkpoint {
        checkpoint::load(&self.store.of_machine(STEWARD), KEY)
            .expect("the store is read")
            .expect("the session was saved")
            .checkpoint
    }

    /// The count the saved session keeps in its variable `id`.
    fn kept(&self, id: &str) -> u64 {
        match self.saved().state.variable(id) {
            Ok(Value::Number(digits) | Value::Text(digits)) => {
                digits.parse().expect("a count in digits")
            }
            other => panic!("`{id}` holds a count: {other:?}"),
        }
    }
}

/// The pool names each session the stream its deployment names the machine the
/// `inbound` of, before the machine's first step and again to one it restores,
/// and appends what the session said with the state that said it. The same
/// version of the same thing told again, by a request of its own and to another
/// process, is one entry. Red if the endpoint does not hand the stream to the
/// engine before it starts (the first entry is then refused), if a restored
/// session is named none, or if a repeat appends.
#[test]
fn a_pooled_session_appends_what_it_says_of_a_version_once() {
    let mut world = World::new();
    let first = world.process("p1", Some(DIRECTORY));
    let ada = |version: &str| of("ada", version, "account.changed", 1_767_225_700_000);
    world.put(&first, "ada", "7");
    assert_eq!(world.journal(), [its_own(), ada("7")]);
    world.put(&first, "ada", "7");
    assert_eq!(world.kept("answered"), 2, "the repeat ran");
    assert_eq!(world.journal(), [its_own(), ada("7")], "and appended none");
    world.put(&first, "ada", "8");
    assert_eq!(world.journal(), [its_own(), ada("7"), ada("8")]);
    assert!(first.take_errors().is_empty());
    drop(first);

    world.clock.now.fetch_add(LEASE_MS, Ordering::SeqCst);
    let next = world.process("p2", Some(DIRECTORY));
    world.put(&next, "ada", "8");
    world.put(&next, "ada", "9");
    assert_eq!(world.kept("answered"), 5);
    assert_eq!(world.kept("refused"), 0);
    assert_eq!(world.journal(), [its_own(), ada("7"), ada("8"), ada("9")]);
    assert!(next.take_errors().is_empty());
}

/// A pool that is the `inbound` of no stream names its sessions none, so what
/// they say is refused where they say it, and the journal holds nothing. Red if
/// the pool appends an observation the deployment gave no stream.
#[test]
fn a_pool_of_no_stream_appends_no_observation() {
    let mut world = World::new();
    let process = world.process("p1", None);
    world.put(&process, "ada", "7");
    assert_eq!(
        world.kept("refused"),
        2,
        "as it started, and what it was told"
    );
    assert_eq!(world.kept("answered"), 0);
    assert!(world.journal().is_empty());
}
