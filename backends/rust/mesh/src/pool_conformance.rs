// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The contract of a keyed pool over the store it is given (docs/adr/0107, D3): a kit of functions
//! over a [`PooledStore`], run for every combination of the parts a machine may need its store to
//! keep ([`StorePart`]), so that no combination is one nobody ran.
//!
//! The machine of the kit is a tally: it keeps the name of everything it is told, in the order it
//! was told it. It is told by a client, and, as the combination says, by an instance of an open
//! machine, by a machine bound over the store, which it answers for each name, and by an entry of
//! a journal; it publishes how many names it holds; and it keeps the blob a name comes with, from
//! the store alone, which its answer for the name carries on.
//!
//! * [`every_combination_serves_as_it_is_killed`]: the process that serves the tally is killed
//!   after each of its steps in turn, and another serves on from what the store keeps: every name
//!   is taken in once, and at every step of either the parts of the store agree: the names the
//!   checkpoint holds, the answers in the queue, the number published, how far the journal and the
//!   queue were read, and who holds which blob are of one write. [`serves_as_it_is_killed`] does so for one combination.
//! * [`a_refused_write_keeps_nothing_of_any_part`]: a write the store refuses, since an incarnation
//!   it was made under ended, keeps none of that, and what it took in is taken in once by a later one.
//! * [`a_machine_that_needs_more_than_the_store_keeps_is_refused`]: the pool is not made, and the
//!   refusal names every part that is missing.
//!
//! Each function panics, naming what it found, when the contract is broken. A test target calls
//! each from a `#[test]` of its own.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError};

use sce_forge_runtime::codec::SceCursor;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::record_cbor;
use sce_rust_runtime::saved_state::{BlobPlace, BlobPlaces, HeldStep, SavedInvokes, SavedState};
use sce_rust_runtime::{BlobInTransit, HostSendRequest};
use sce_rust_session_store::blob::{
    named_by, session_envelope, BlobStore, GrantChange, Holder, HolderKind,
};
use sce_rust_session_store::blob_conformance::keep_one;
use sce_rust_session_store::{
    Address, Admission, Cursor, Enqueue, Fact, FactData, JournalStore, MembershipStore, Owed,
    Published, Queue, QueueStore, SessionStore, Tenure, Write,
};
use sha2::{Digest, Sha256};

use crate::checkpoint;
use crate::endpoint::{EngineCall, MESH_PROCESSOR_TYPE};
use crate::generated::envelope::Envelope;
use crate::generated::pattern_kind::PatternKind;
use crate::generated::payload_codec::PayloadCodec;
use crate::inbound::{Delivery, Standing};
use crate::peers::{
    EdgeRates, FollowedEntry, Follows, HttpsAuthenticator, Instances, KeyFrom, Machine, Members,
    OpenPeer, Peer, PeerLink, Receipt as Receives, Sessions, Subscribable,
};
use crate::pool::{
    Fate, Pool, PoolConfig, PoolConfigError, PoolError, PoolStores, Receipt, SessionEndpoint,
    SessionFactory, SessionMachine, StorePart,
};
use crate::queues::Queues;
use crate::router::{within, PeerConfig, Responders};
use crate::session_conformance::{KitClock, KitWire};

/// The kit's machine.
const TALLY: &str = "tally";
/// Its one client that is no instance and is bound over no store.
const CLIENT: &str = "client";
/// The machine bound to it over the store.
const FEEDER: &str = "feeder";
/// The open machine, and its instance.
const PHONE: &str = "phone";
const INSTANCE: &str = "a1";
const MEMBER: &str = "phone/a1";
/// The observed stream it follows.
const STREAM: &str = "directory";
/// What it is told, and what it answers the feeder.
const TELL: &str = "tell";
const TOLD: &str = "told";
/// The value it publishes: how many names it holds.
const COUNT: &str = "count";
const COUNT_RECORD: &str = r#"{"uint":32}"#;
/// The session every name of a run is told to, and the session of the feeder that tells it some.
const ROOM: &str = "r1";
const FEEDING: &str = "f1";

/// The record of an entry of [`STREAM`] (`sce_build::forge::payload_record::describe`).
const TELL_RECORD: &str = r#"{"record":[["blob",true,{"record":[["handle",false,{"text":64},null],["size",false,{"uint":64},null],["sha256",false,{"text":64},null]]},null],["name",false,{"text":32},null],["room",false,{"text":16},null]]}"#;

/// Where the tally holds the blobs it was told of, and where what it is told and answers names one.
static BLOBS: BlobPlaces = BlobPlaces {
    variables: &[BlobPlace {
        of: "blobs",
        path: &[HeldStep::Items],
    }],
    events: &[
        BlobPlace {
            of: TELL,
            path: &[HeldStep::Field("blob")],
        },
        BlobPlace {
            of: TOLD,
            path: &[HeldStep::Field("blob")],
        },
    ],
    children: &[],
};

/// Who uploaded each blob, which lets go of it once what tells the tally of it holds it.
const UPLOADER: Holder<'static> = Holder {
    kind: HolderKind::Client,
    id: "kit-uploader",
};

/// The blob `name` comes with.
fn blob_of(name: &str) -> Address {
    Sha256::digest(name.as_bytes()).into()
}

/// How long a lease of the kit's pools lasts, and an instance's membership: past every lease a run
/// waits out.
const LEASE_TTL_MS: u64 = 10_000;
const MEMBER_LEASE_MS: u64 = 1_000_000_000;

const CLIENT_CONFIG: PeerConfig = PeerConfig {
    transport: "wss",
    buffer: None,
    retry: None,
    stamp_sequence: false,
    delivery: Delivery {
        dedup: true,
        ordered: false,
    },
    responders: Responders::Named(&[CLIENT]),
    deadline_ms: None,
    reply_events: &[],
    causal: None,
};

const BY_LINK: Peer = Peer {
    name: CLIENT,
    config: CLIENT_CONFIG,
    link: PeerLink::WssAccept { keepalive_ms: None },
};

const OVER_STORE: Peer = Peer {
    name: FEEDER,
    config: PeerConfig {
        transport: "store",
        delivery: Delivery {
            dedup: false,
            ordered: false,
        },
        responders: Responders::Named(&[FEEDER]),
        ..CLIENT_CONFIG
    },
    link: PeerLink::Store {
        window: 1_024,
        key_from: KeyFrom::Field("room"),
        max_key_bytes: 16,
    },
};

const PHONES: OpenPeer = OpenPeer {
    peer: Peer {
        name: PHONE,
        config: PeerConfig {
            transport: "https",
            responders: Responders::Instance,
            ..CLIENT_CONFIG
        },
        link: PeerLink::HttpsAccept {
            listen: "0.0.0.0:8443",
            authenticator: HttpsAuthenticator::Key,
            max_hold_ms: 30_000,
            max_body_bytes: 1_048_576,
            absence_ms: 120_000,
            mailbox: 1_024,
            max_clients: 1_024,
            max_response_bytes: 1_048_576,
            rate: EdgeRates::DEFAULT,
            trusted_proxies: &[],
            sign: None,
            max_skew_ms: 300_000,
            fresh_ms: None,
            receipt: Receives::Durable {
                window: 1_024,
                retry_ms: 1_000,
            },
            retain_ms: 60_000,
            blobs: None,
        },
    },
    members: Members {
        lease_ms: MEMBER_LEASE_MS,
        provisional_ms: 60_000,
        max_instances: 4,
        max_subscriptions: 4,
        person: None,
    },
};

/// The tally as a deployment that needs its store to keep `needs` declares it.
fn machine(needs: &[StorePart]) -> Machine {
    let needs = |part: StorePart| needs.contains(&part);
    Machine {
        name: TALLY,
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: if needs(StorePart::Queues) {
            &[BY_LINK, OVER_STORE]
        } else {
            &[BY_LINK]
        },
        open_peers: if needs(StorePart::Members) {
            &[PHONES]
        } else {
            &[]
        },
        instances: Instances::One,
        sessions: Some(Sessions {
            key_from: KeyFrom::Field("room"),
            max_key_bytes: 16,
            idle_ms: 1_000,
            max_live: 64,
            max_inbox: 64,
            commit_delay_us: 0,
            follows: if needs(StorePart::Journal) {
                Follows {
                    journals: &[STREAM],
                    entries: &[FollowedEntry {
                        event: TELL,
                        record: TELL_RECORD,
                    }],
                }
            } else {
                Follows::NONE
            },
            position_from: None,
            observes: None,
            subscribable: if needs(StorePart::Values) {
                &[Subscribable {
                    value: COUNT,
                    audience: &[PHONE],
                    tombstones: 4,
                    tombstone_retention_ms: 60_000,
                    record: COUNT_RECORD,
                }]
            } else {
                &[]
            },
            readable: &[],
        }),
    }
}

/// The store under test, as the processes of one deployment open it.
pub trait PooledStore {
    /// One machine's handle on it.
    type Handle: JournalStore + QueueStore + MembershipStore + BlobStore + 'static;

    /// The handle of `machine`, as a process that starts opens it.
    fn open(&self, machine: &str) -> Self::Handle;

    /// The parts it keeps beside the sessions, each once: what [`Self::stores`] names of it.
    fn keeps(&self) -> &'static [StorePart];

    /// Every part it keeps, of `handle`, as a server gives them to a pool.
    fn stores(&self, handle: Arc<Self::Handle>, queues: Arc<Queues>) -> PoolStores;
}

/// The names `state`, a saved tally, holds.
fn names_of(state: &SavedState) -> Result<Vec<String>, String> {
    match state.variable("names") {
        Ok(Value::Array(names)) => names
            .iter()
            .map(|name| match name {
                Value::Text(name) => Ok(name.clone()),
                other => Err(alloc::format!("a name that is {other:?}")),
            })
            .collect(),
        other => Err(alloc::format!("its names are {other:?}")),
    }
}

/// The member `name` of the JSON object `data`, a text.
fn text_in(data: &str, name: &str) -> String {
    match json::parse(data)
        .ok()
        .and_then(|data| data.member(name).cloned())
    {
        Some(Value::Text(text)) => text,
        other => panic!("the member '{name}' of {data} is {other:?}"),
    }
}

/// The data that tells the session of the kit `name`, with `blob`, where it comes with one, in
/// transit.
fn telling(name: &str, blob: Option<&BlobInTransit>) -> String {
    let blob = blob.map_or_else(|| "null".to_string(), |blob| reference("", blob));
    alloc::format!(
        r#"{{"blob":{blob},"name":{},"room":{}}}"#,
        json::quote(name),
        json::quote(ROOM)
    )
}

/// A reference to `blob`, which its holder has by `handle`.
fn reference(handle: &str, blob: &BlobInTransit) -> String {
    alloc::format!(
        r#"{{"handle":{},"size":"{}","sha256":{}}}"#,
        json::quote(handle),
        blob.size,
        json::quote(&blob.sha256)
    )
}

/// The blob `reference`, one [`reference`] wrote, names, and its handle.
fn referred(reference: &str) -> (String, BlobInTransit) {
    let size = text_in(reference, "size");
    let blob = BlobInTransit {
        size: size.parse().expect("a number of bytes"),
        sha256: text_in(reference, "sha256"),
    };
    (text_in(reference, "handle"), blob)
}

/// The tally of one session, written by hand in the shape a generated machine has to the pool.
struct Tally {
    names: Vec<String>,
    /// The references it holds, as its state is saved with them.
    blobs: Vec<Value>,
    endpoint: SessionEndpoint<KitWire, KitClock>,
}

impl Tally {
    /// Take in the blob `data` names, as a generated machine takes one in (docs/adr/0153, D3), and
    /// answer it as it leaves again.
    fn keep_blob(&mut self, data: &str) -> Option<BlobInTransit> {
        let told = json::parse(data).expect("what it is told is JSON");
        let blob = told.member("blob").filter(|blob| **blob != Value::Null)?;
        let (_, blob) = referred(&json::write(blob));
        let door = self
            .endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .blob_door()
            .expect("a machine that holds blobs is given a door");
        let handle = door
            .take(TALLY, &blob)
            .unwrap_or_else(|| panic!("what told it of {blob:?} holds it"));
        self.blobs
            .push(json::parse(&reference(&handle, &blob)).expect("a reference is JSON"));
        let leaves = door.held(TALLY, &handle);
        assert_eq!(leaves, Some(blob), "the tally holds what it took");
        leaves
    }
}

impl SessionMachine for Tally {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let event = match call {
                EngineCall::Raise(event) => event,
                other => panic!("the tally invokes nothing: {other:?}"),
            };
            stepped = true;
            if event.name == "error.communication" {
                // SCE_MESH.md section 16.7, row 17: what the client sent the process that was
                // killed may be lost, and the tally is told so as it is restored. It asks for
                // nothing again, since the client carries what it was not told is taken in. No
                // other way it is told by loses anything, so no other source is named.
                let data = &event.metadata.data;
                assert_eq!(
                    [text_in(data, "reason"), text_in(data, "source")],
                    ["restored", CLIENT],
                    "{event:?}"
                );
                continue;
            }
            assert_eq!(event.name, TELL, "{event:?}");
            let name = text_in(&event.metadata.data, "name");
            let blob = self.keep_blob(&event.metadata.data);
            if event
                .metadata
                .origin_address()
                .starts_with("mesh://feeder/")
            {
                self.endpoint
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .send(&HostSendRequest {
                        processor_type: MESH_PROCESSOR_TYPE.to_string(),
                        event_name: TOLD.to_string(),
                        target: alloc::format!("#{FEEDER}"),
                        event_data: telling(&name, blob.as_ref()),
                        ..HostSendRequest::default()
                    });
            }
            self.names.push(name);
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(SavedState {
            shape: TALLY.to_string(),
            configuration: alloc::vec!["counting".to_string()],
            current: "counting".to_string(),
            variables: alloc::vec![
                (
                    "names".to_string(),
                    Value::Array(self.names.iter().cloned().map(Value::Text).collect()),
                ),
                (
                    COUNT.to_string(),
                    Value::Number(self.names.len().to_string()),
                ),
                ("blobs".to_string(), Value::Array(self.blobs.clone())),
            ],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: TALLY.to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: Vec::new(),
            host_invoke_starts: Vec::new(),
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        })
    }

    fn finished(&self) -> bool {
        false
    }
}

/// The factory of tallies.
struct Tallies {
    /// Where its machine holds references to blobs.
    places: &'static BlobPlaces,
}

impl SessionFactory<KitWire, KitClock> for Tallies {
    type Machine = Tally;

    fn blobs(&self) -> &'static BlobPlaces {
        self.places
    }

    fn start(
        &self,
        _tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<KitWire, KitClock>,
        _wall_now_ms: u64,
    ) -> Result<Tally, String> {
        Ok(Tally {
            names: Vec::new(),
            blobs: Vec::new(),
            endpoint: Arc::clone(endpoint),
        })
    }

    fn restore(
        &self,
        _tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<KitWire, KitClock>,
        _wall_now_ms: u64,
    ) -> Result<Tally, String> {
        Ok(Tally {
            names: names_of(state)?,
            blobs: match state.variable("blobs") {
                Ok(Value::Array(blobs)) => blobs.clone(),
                other => return Err(alloc::format!("its blobs are {other:?}")),
            },
            endpoint: Arc::clone(endpoint),
        })
    }
}

/// The process of a run was killed.
struct Killed;

/// How many steps the process that serves now has left, if it is to be killed.
struct Life {
    left: Option<u32>,
}

/// An envelope its sender has not been told is taken in.
struct Outstanding {
    name: String,
    /// The incarnation it is sent under, for one of the instance's.
    under: Option<u64>,
    bytes: Vec<u8>,
}

/// One run of the kit: a store, the combination it is run for, the wall clock, and what the
/// senders of the tally hold.
struct Run<O: PooledStore> {
    store: O,
    needs: Vec<StorePart>,
    clock: KitClock,
    /// How many envelopes were made, each numbered by it.
    made: u32,
    outstanding: Vec<Outstanding>,
    /// The position each name was put at in the queue, and in the journal, in order.
    queued: Vec<(u64, String)>,
    observed: Vec<(u64, String)>,
}

/// One process serving the run's store.
struct Process<O: PooledStore> {
    pool: Pool<Tallies, KitWire, KitClock>,
    handle: Arc<O::Handle>,
}

impl<O: PooledStore> Run<O> {
    fn new(store: O, needs: &[StorePart]) -> Self {
        Self {
            store,
            needs: needs.to_vec(),
            clock: KitClock::new(),
            made: 0,
            outstanding: Vec::new(),
            queued: Vec::new(),
            observed: Vec::new(),
        }
    }

    fn needs(&self, part: StorePart) -> bool {
        self.needs.contains(&part)
    }

    /// The pool of the tally over `handle`, as the process `owner` makes it.
    fn pool(
        &self,
        owner: &str,
        handle: &Arc<O::Handle>,
    ) -> Result<Pool<Tallies, KitWire, KitClock>, PoolConfigError> {
        Pool::new(
            machine(&self.needs),
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: LEASE_TTL_MS / 3,
            },
            Tallies {
                places: if self.needs(StorePart::Blobs) {
                    &BLOBS
                } else {
                    &BlobPlaces::NONE
                },
            },
            self.store.stores(Arc::clone(handle), Queues::new()),
            KitWire::default(),
            self.clock.clone(),
            sce_rust_metrics::none(),
        )
    }

    /// A process that starts, every lease of the one before run out.
    fn process(&self, owner: &str) -> Process<O> {
        self.clock.advance(LEASE_TTL_MS + 1);
        let handle = Arc::new(self.store.open(TALLY));
        let pool = self.pool(owner, &handle).unwrap_or_else(|error| {
            panic!(
                "a machine that needs {:?} is not served: {error:?}",
                self.needs
            )
        });
        pool.peer_ready(CLIENT);
        if self.needs(StorePart::Members) {
            pool.peer_ready(MEMBER);
        }
        Process { pool, handle }
    }

    /// Upload to `store` the blob `name` comes with, where the combination keeps blobs, and answer how
    /// what tells the tally of it says it, and what it holds.
    fn uploaded(&self, store: &O::Handle, name: &str) -> (Option<BlobInTransit>, Vec<Address>) {
        if !self.needs(StorePart::Blobs) {
            return (None, Vec::new());
        }
        let address = blob_of(name);
        keep_one(store, &address, UPLOADER, name);
        let held = store
            .held_blob(UPLOADER, name, self.clock.at())
            .unwrap_or_else(|failure| panic!("the store does not answer: {failure}"))
            .expect("the blob just uploaded");
        let blob = BlobInTransit {
            size: held.size,
            sha256: named_by(&address),
        };
        (Some(blob), alloc::vec![address])
    }

    /// The uploader lets go of the blob `name` comes with, which what tells the tally of it holds by
    /// then.
    fn let_go(&self, store: &O::Handle, name: &str) {
        let end = GrantChange::End {
            holder: UPLOADER,
            handle: name,
        };
        if self.needs(StorePart::Blobs) {
            assert!(store
                .change_grants(&[end])
                .unwrap_or_else(|failure| panic!("the store does not answer: {failure}")));
        }
    }

    /// An envelope of `source`, by its instance if it is one's, that tells `name`, with `blob` where it
    /// comes with one.
    fn envelope(
        &mut self,
        source: &str,
        instance: Option<&str>,
        name: &str,
        blob: Option<&BlobInTransit>,
    ) -> Vec<u8> {
        self.made += 1;
        let mut id = [0x11; 16];
        id[12..].copy_from_slice(&self.made.to_be_bytes());
        Envelope {
            id: (&id).into(),
            source: within(source).expect("a machine's name within its bound"),
            instance: instance
                .map(|instance| within(instance).expect("an instance's name within its bound")),
            event_type: within(TELL).expect("an event's name within its bound"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::Json,
            data: within(telling(name, blob).as_bytes()).expect("data within its bound"),
            sequence_no: instance.map(|_| u64::from(self.made)),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// The client tells `name`.
    fn client_tells(&mut self, name: &str) {
        let bytes = self.envelope(CLIENT, None, name, None);
        self.outstanding.push(Outstanding {
            name: name.to_string(),
            under: None,
            bytes,
        });
    }

    /// The instance tells `name` under the incarnation `under`.
    fn instance_tells(&mut self, name: &str, under: u64) {
        let bytes = self.envelope(PHONE, Some(INSTANCE), name, None);
        self.outstanding.push(Outstanding {
            name: name.to_string(),
            under: Some(under),
            bytes,
        });
    }

    /// The incarnation the instance joins under, by the nonce `nonce`.
    fn joined(&self, nonce: &str) -> u64 {
        let (store, terms) = (self.store.open(TALLY), PHONES.members.terms());
        let now = self.clock.at();
        let offered = store
            .offer(MEMBER, nonce, terms.provisional_ms, now)
            .unwrap_or_else(|failure| panic!("a join is not answered: {failure}"));
        match store.admit(MEMBER, offered.incarnation, 1, terms, now) {
            Ok(Admission::Confirmed { .. }) => offered.incarnation,
            other => panic!("the offer of {MEMBER} was not confirmed: {other:?}"),
        }
    }

    /// A session of the feeder tells `name` over the store.
    fn feeder_tells(&mut self, name: &str) {
        let (store, now) = (self.store.open(FEEDER), self.clock.at());
        let (blob, held) = self.uploaded(&store, name);
        let bytes = self.envelope(FEEDER, None, name, blob.as_ref());
        let lease = store
            .acquire(FEEDING, "kit-feeder", LEASE_TTL_MS, now)
            .unwrap_or_else(|error| panic!("no lease on {FEEDING}: {error:?}"));
        let version = store
            .get(FEEDING)
            .unwrap_or_else(|failure| panic!("the store does not answer: {failure}"))
            .map_or(0, |stored| stored.version);
        let written = store
            .write(
                FEEDING,
                &Write {
                    now_ms: now,
                    queue: &[Enqueue {
                        receiver: TALLY,
                        key: ROOM,
                        envelope: FactData::Bytes(&bytes),
                        blobs: &held,
                    }],
                    ..Write::put(b"feeding", None, version, lease.fence)
                },
            )
            .unwrap_or_else(|error| panic!("the queue takes no envelope: {error:?}"));
        self.let_go(&store, name);
        store
            .release(FEEDING, lease.fence)
            .unwrap_or_else(|error| panic!("the store does not release {FEEDING}: {error:?}"));
        self.queued
            .push((written.queued[0].position, name.to_string()));
    }

    /// The observed stream says `name`.
    fn stream_says(&mut self, name: &str) {
        let store = self.store.open("");
        let (blob, held) = self.uploaded(&store, name);
        let data = record_cbor::encode(&telling(name, blob.as_ref()), TELL_RECORD)
            .unwrap_or_else(|refusal| panic!("an entry of its record: {refusal:?}"));
        let observation = store
            .observe(
                STREAM,
                name,
                b"",
                &Fact {
                    schema: TELL,
                    revision: 1,
                    data: FactData::Bytes(&data),
                    valid_ms: None,
                    actor: None,
                    read: &[],
                    blobs: &held,
                },
                self.clock.at(),
            )
            .unwrap_or_else(|failure| panic!("the journal takes no entry: {failure}"));
        self.let_go(&store, name);
        self.observed
            .push((observation.position(), name.to_string()));
    }

    /// Tell the tally two names by each way the combination has, and answer them in the order of
    /// each way.
    fn told(&mut self) -> Vec<Vec<String>> {
        let mut told = Vec::new();
        let mut twice = |run: &mut Self, way: &str, tell: &mut dyn FnMut(&mut Self, &str)| {
            let names: Vec<String> = (1..=2).map(|n| alloc::format!("{way}{n}")).collect();
            for name in &names {
                tell(run, name);
            }
            told.push(names);
        };
        twice(self, "client", &mut Self::client_tells);
        if self.needs(StorePart::Members) {
            let under = self.joined("n1");
            twice(self, "instance", &mut |run, name| {
                run.instance_tells(name, under)
            });
        }
        if self.needs(StorePart::Queues) {
            twice(self, "feeder", &mut Self::feeder_tells);
        }
        if self.needs(StorePart::Journal) {
            twice(self, "stream", &mut Self::stream_says);
        }
        told
    }

    /// Hand `process` what its senders hold.
    fn hand(&self, process: &Process<O>) -> (BTreeSet<String>, Vec<(String, Receipt)>) {
        let (mut keys, mut receipts) = (BTreeSet::new(), Vec::new());
        for sent in &self.outstanding {
            let bytes = sent.bytes.clone();
            let (key, receipt) = match sent.under {
                None => process.pool.receive_with_receipt(CLIENT, bytes),
                Some(incarnation) => {
                    let standing = Standing {
                        incarnation,
                        mark: 1,
                        behind: None,
                    };
                    process
                        .pool
                        .receive_member(MEMBER, incarnation, standing, bytes)
                }
            };
            keys.extend(key);
            receipts.push((sent.name.clone(), receipt));
        }
        (keys, receipts)
    }

    /// Whether the process of `life` lives past the step it just made, after which the parts of
    /// the store agree.
    fn step(&self, process: &Process<O>, life: &mut Life) -> Result<(), Killed> {
        self.agree(process);
        match &mut life.left {
            None => Ok(()),
            Some(0) => Err(Killed),
            Some(left) => {
                *left -= 1;
                Ok(())
            }
        }
    }

    /// Serve as `process` until nothing is left to do.
    fn serve(&mut self, process: &Process<O>, life: &mut Life) -> Result<(), Killed> {
        self.step(process, life)?;
        let (mut keys, receipts) = self.hand(process);
        self.step(process, life)?;
        for _ in 0..16 {
            keys.extend(process.pool.read_queues());
            self.step(process, life)?;
            keys.extend(process.pool.follow());
            self.step(process, life)?;
            if keys.is_empty() {
                let errors = process.pool.take_errors();
                assert!(errors.is_empty(), "{:?}: {errors:?}", self.needs);
                assert!(self.outstanding.is_empty(), "what was sent is taken in");
                return Ok(());
            }
            for key in core::mem::take(&mut keys) {
                process.pool.run(&key);
                self.step(process, life)?;
            }
            // The senders are told what is taken in for good, and hold the rest.
            self.outstanding.retain(|sent| {
                !receipts
                    .iter()
                    .any(|(name, receipt)| *name == sent.name && receipt.fate() == Fate::Settled)
            });
            self.step(process, life)?;
        }
        panic!("{:?}: the pool was never done", self.needs)
    }

    /// The names the store keeps the tally as holding, after every part of the store it needs was
    /// found to say what those names are.
    fn agree(&self, process: &Process<O>) -> Vec<String> {
        let loaded = checkpoint::load(&*process.handle, ROOM)
            .unwrap_or_else(|error| panic!("the checkpoint does not read: {error}"))
            .map(|loaded| loaded.checkpoint);
        let names = loaded.as_ref().map_or_else(Vec::new, |checkpoint| {
            names_of(&checkpoint.state).unwrap_or_else(|why| panic!("no tally: {why}"))
        });
        let through = |marks: Option<u64>, put: &[(u64, String)]| -> Vec<String> {
            put.iter()
                .filter(|(position, _)| *position <= marks.unwrap_or(0))
                .map(|(_, name)| name.clone())
                .collect()
        };
        let held = |put: &[(u64, String)]| -> Vec<String> {
            names
                .iter()
                .filter(|name| put.iter().any(|(_, of)| of == *name))
                .cloned()
                .collect()
        };
        if self.needs(StorePart::Queues) {
            let mark = loaded
                .as_ref()
                .and_then(|checkpoint| checkpoint.queues.get(FEEDER).copied());
            assert_eq!(
                held(&self.queued),
                through(mark, &self.queued),
                "{:?}: the names held of the queue are those read through {mark:?}",
                self.needs
            );
            assert_eq!(
                self.answers(process),
                held(&self.queued),
                "{:?}: each name of the feeder's is answered by the write that keeps it",
                self.needs
            );
        }
        if self.needs(StorePart::Journal) {
            let mark = loaded
                .as_ref()
                .and_then(|checkpoint| checkpoint.followed.get(STREAM).copied());
            assert_eq!(
                held(&self.observed),
                through(mark, &self.observed),
                "{:?}: the names held of the journal are those read through {mark:?}",
                self.needs
            );
        }
        if self.needs(StorePart::Blobs) {
            let (queued, observed) = (held(&self.queued), held(&self.observed));
            let brought = queued.iter().chain(&observed);
            let tally = Holder {
                kind: HolderKind::Session,
                id: TALLY,
            };
            assert_eq!(
                self.held_by(process, tally),
                brought.map(|name| blob_of(name)).collect(),
                "{:?}: the tally holds the blob of each name its state holds, and no other",
                self.needs
            );
        }
        if self.needs(StorePart::Values) {
            assert_eq!(
                self.published(process),
                loaded.is_some().then(|| names.len().to_string()),
                "{:?}: what is published is of the write that keeps the names",
                self.needs
            );
        }
        names
    }

    /// The names the tally answered the feeder, as their queue holds the answers.
    fn answers(&self, process: &Process<O>) -> Vec<String> {
        let to_feeder = Queue {
            sender: TALLY,
            receiver: FEEDER,
        };
        process
            .handle
            .queued(to_feeder, 0, 64)
            .unwrap_or_else(|failure| panic!("the queue does not read: {failure}"))
            .entries
            .into_iter()
            .map(|row| {
                assert_eq!((row.sender.as_str(), row.key.as_str()), (ROOM, ROOM));
                let envelope = Envelope::decode(&mut SceCursor::new(&row.envelope))
                    .unwrap_or_else(|error| panic!("a row that is no envelope: {error:?}"));
                assert_eq!(envelope.event_type.to_string(), TOLD);
                let name = text_in(&String::from_utf8_lossy(envelope.data.as_slice()), "name");
                if self.needs(StorePart::Blobs) {
                    let row = session_envelope(TALLY, FEEDER, row.position);
                    let answer = Holder {
                        kind: HolderKind::SessionEnvelope,
                        id: &row,
                    };
                    assert_eq!(
                        self.held_by(process, answer),
                        BTreeSet::from([blob_of(&name)]),
                        "{:?}: an answer holds the blob it carries on",
                        self.needs
                    );
                }
                name
            })
            .collect()
    }

    /// The blobs `holder` has a grant of in the store.
    fn held_by(&self, process: &Process<O>, holder: Holder<'_>) -> BTreeSet<Address> {
        process
            .handle
            .blob_grants_of(holder)
            .unwrap_or_else(|failure| panic!("the grants do not read: {failure}"))
            .into_iter()
            .map(|grant| grant.address)
            .collect()
    }

    /// The number published, or `None` before the first.
    fn published(&self, process: &Process<O>) -> Option<String> {
        let values = process
            .pool
            .values()
            .unwrap_or_else(|| panic!("{:?}: the pool publishes no value", self.needs));
        let count = Published {
            value: COUNT,
            viewer: "",
        };
        let owed = values
            .store()
            .owed(ROOM, count, Cursor::Nothing, 64)
            .unwrap_or_else(|failure| panic!("the changelog does not read: {failure}"))?;
        let Owed::Page {
            rows, last: true, ..
        } = owed
        else {
            panic!("a client that holds nothing is owed the one page: {owed:?}");
        };
        let [row] = rows.as_slice() else {
            panic!("the value is one row: {rows:?}");
        };
        Some(
            record_cbor::decode(&row.bytes, COUNT_RECORD)
                .unwrap_or_else(|refusal| panic!("no number: {refusal:?}")),
        )
    }

    /// Every name of `told` is held once, and nothing else is, in the order of each way.
    fn holds(&self, process: &Process<O>, told: &[Vec<String>]) {
        let names = self.agree(process);
        for way in told {
            let held: Vec<&String> = names.iter().filter(|name| way.contains(name)).collect();
            assert_eq!(
                held,
                way.iter().collect::<Vec<_>>(),
                "{:?}: each name is held once, in the order told: {names:?}",
                self.needs
            );
        }
        assert_eq!(
            names.len(),
            told.iter().map(Vec::len).sum::<usize>(),
            "{:?}: nothing else is held: {names:?}",
            self.needs
        );
        if self.needs(StorePart::Queues) {
            let depth = process
                .handle
                .queue_depth(Queue {
                    sender: FEEDER,
                    receiver: TALLY,
                })
                .unwrap_or_else(|failure| panic!("the queue does not read: {failure}"));
            assert_eq!(depth, 0, "{:?}: the queue is read through", self.needs);
        }
    }
}

/// Every set of the parts of `parts`.
fn combinations(parts: &[StorePart]) -> Vec<Vec<StorePart>> {
    let mut sets = alloc::vec![Vec::new()];
    for part in parts {
        let with: Vec<Vec<StorePart>> = sets
            .iter()
            .map(|set| set.iter().copied().chain([*part]).collect())
            .collect();
        sets.extend(with);
    }
    sets
}

/// The tally of a machine that needs `needs` of the store `make` answers, a fresh one at each
/// call, is served by a process killed after its first step, and by another; then so with one
/// killed after its second, and so on until one ends by itself. Red if any part of the store is
/// written apart from the others, or if what a killed process left is lost or taken in twice.
pub fn serves_as_it_is_killed<O: PooledStore>(make: &dyn Fn() -> O, needs: &[StorePart]) {
    for steps in 0..256 {
        let mut run = Run::new(make(), needs);
        let told = run.told();
        let process = run.process("p1");
        let mut life = Life { left: Some(steps) };
        let served = run.serve(&process, &mut life);
        if served.is_ok() {
            run.holds(&process, &told);
            assert!(steps > 3, "it was killed at every step of its serving");
            return;
        }
        drop(process);
        let process = run.process("p2");
        let mut unhurt = Life { left: None };
        if run.serve(&process, &mut unhurt).is_err() {
            unreachable!("nothing kills the second process");
        }
        run.holds(&process, &told);
    }
    panic!("{needs:?}: the pool was never done");
}

/// [`serves_as_it_is_killed`] for every combination of the parts the store of `make` keeps.
pub fn every_combination_serves_as_it_is_killed<O: PooledStore>(make: &dyn Fn() -> O) {
    for needs in combinations(make().keeps()) {
        serves_as_it_is_killed(make, &needs);
    }
}

/// A run that took in something by every way the combination has, and that the store refuses to
/// keep since the instance's incarnation ended under it (docs/adr/0113, D5), leaves the store as
/// it was in every part: no name is held, none is answered or published, and neither the queue nor
/// the journal is passed. What it took in is handed to it again, or sent again by its sender, and
/// is held once. For every combination with an open machine the store of `make` keeps. Red if a
/// part is written outside the write that was refused, or if a row the refused run took is passed.
pub fn a_refused_write_keeps_nothing_of_any_part<O: PooledStore>(make: &dyn Fn() -> O) {
    let mut held_to_it = 0;
    for needs in combinations(make().keeps()) {
        if !needs.contains(&StorePart::Members) {
            continue;
        }
        held_to_it += 1;
        let mut run = Run::new(make(), &needs);
        let mut told = run.told();
        let process = run.process("p1");
        let (mut keys, receipts) = run.hand(&process);
        keys.extend(process.pool.read_queues());
        keys.extend(process.pool.follow());
        assert_eq!(keys.into_iter().collect::<Vec<_>>(), [ROOM]);
        // The instance joins anew, which ends the incarnation its envelopes were taken in under.
        let under = run.joined("n2");
        process.pool.run(ROOM);
        assert_eq!(run.agree(&process), Vec::<String>::new(), "{needs:?}");
        let errors = process.pool.take_errors();
        assert!(
            matches!(errors.as_slice(), [PoolError::Fenced { key, .. }] if key == ROOM),
            "{needs:?}: {errors:?}"
        );
        for (name, receipt) in &receipts {
            assert_eq!(receipt.fate(), Fate::Lost, "{needs:?}: {name}");
        }
        // An instance does not carry on under a new incarnation what it sent under one that ended:
        // what it sends then is new.
        run.outstanding.retain(|sent| sent.under.is_none());
        for way in &mut told {
            if way.iter().any(|name| name.starts_with("instance")) {
                *way = alloc::vec!["again".to_string()];
            }
        }
        run.instance_tells("again", under);
        process.pool.peer_ready(MEMBER);
        let mut unhurt = Life { left: None };
        if run.serve(&process, &mut unhurt).is_err() {
            unreachable!("nothing kills the process");
        }
        run.holds(&process, &told);
    }
    assert!(held_to_it > 0, "the store keeps members");
}

/// A machine that needs parts the store of `make` does not keep is refused as its pool is made, by
/// the name of the machine and of every part missing, and one that needs none of them is not. Red
/// if the pool is made, and what the machine sends or publishes is lost, or if the refusal names
/// the first part alone.
pub fn a_machine_that_needs_more_than_the_store_keeps_is_refused<O: PooledStore>(
    make: &dyn Fn() -> O,
) {
    for needs in combinations(&StorePart::EVERY) {
        let run = Run::new(make(), &needs);
        let keeps = run.store.keeps();
        let missing: Vec<StorePart> = StorePart::EVERY
            .into_iter()
            .filter(|part| needs.contains(part) && !keeps.contains(part))
            .collect();
        let handle = Arc::new(run.store.open(TALLY));
        match run.pool("p1", &handle) {
            Ok(_) => assert!(
                missing.is_empty(),
                "{needs:?} was served without {missing:?}"
            ),
            Err(PoolConfigError::Missing { machine, parts }) => {
                assert_eq!((machine.as_str(), parts), (TALLY, missing), "{needs:?}");
            }
            Err(error) => panic!("{needs:?}: {error:?}"),
        }
    }
}
