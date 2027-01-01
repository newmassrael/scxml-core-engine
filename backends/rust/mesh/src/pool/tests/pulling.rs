// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a session of the pool takes in from a pull (docs/adr/0243, D2 and D3): each change is
//! appended to its observed stream by the write that keeps the state that took it in, with the
//! cursor past it in the same checkpoint, and a change the source stated no version of is
//! appended under the SHA-256 of its record, so a record pulled again unchanged is one entry and
//! a changed one another.

use super::journal::{fact_of, SAID, SAID_RECORD};
use super::*;
use sce_rust_runtime::{NoPrincipal, ObservedChange, PulledChange};
use sce_rust_session_store::{JournalStore, StreamName};

/// The observed stream a puller's pages are appended to.
const STREAM: &str = "tickets";

/// The description of a record that holds a JSON object of no schema beside its room
/// (`sce_build::forge::payload_record::describe`; docs/adr/0163, "Amendment (2026-12-25)", A6).
const OBJECT_RECORD: &str = r#"{"record":[["room",false,{"text":16},null],["extra",false,{"json_object":{"bytes":64,"depth":3,"members":8}},null]]}"#;

/// The entry data of the record of [`OBJECT_RECORD`] whose object the source spelled `extra`.
fn object_entry(extra: &str) -> Vec<u8> {
    let record = alloc::format!(r#"{{"extra":{extra},"room":"r1"}}"#);
    sce_rust_runtime::record_cbor::encode(&record, OBJECT_RECORD)
        .unwrap_or_else(|refusal| panic!("an object of its record: {refusal:?}"))
}

/// A machine that, for each `pull` it is told, takes in one change of the item its data's
/// `origin` names, the record of [`SAID`] whose fact is its data's `fact`, or that of
/// [`OBJECT_RECORD`] whose object its data's `extra` spells, under the version its data's
/// `version` gives (none where it is empty), and moves the cursor of [`STREAM`] to its data's
/// `cursor`. Written by hand in the shape a generated one has to the pool, as the tellers
/// are.
struct Puller {
    pulls: u32,
    fresh: Vec<ObservedChange>,
    cursors: BTreeMap<String, Vec<u8>>,
}

/// The text of the member `name` of the JSON `data`, empty where it holds none.
fn text_of(data: &str, name: &str) -> String {
    match json::parse(data)
        .ok()
        .and_then(|data| data.member(name).cloned())
    {
        Some(Value::Text(text)) => text,
        _ => String::new(),
    }
}

impl SessionMachine for Puller {
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            stepped = true;
            if event.name != "pull" {
                continue;
            }
            let data = &event.metadata.data;
            let extra = text_of(data, "extra");
            let record = if extra.is_empty() {
                let fact = alloc::format!(
                    r#"{{"fact":{},"room":"r1"}}"#,
                    json::quote(&text_of(data, "fact"))
                );
                sce_rust_runtime::record_cbor::encode(&fact, SAID_RECORD)
                    .unwrap_or_else(|refusal| panic!("a fact of its record: {refusal:?}"))
            } else {
                object_entry(&extra)
            };
            self.pulls += 1;
            self.fresh.push(ObservedChange {
                stream: STREAM,
                change: PulledChange {
                    origin: text_of(data, "origin"),
                    version: text_of(data, "version").into_bytes(),
                    entry: sce_rust_runtime::journal::JournalEntry {
                        schema: SAID,
                        revision: 1,
                        data: record,
                        valid_ms: None,
                        principal: NoPrincipal,
                        blobs: Vec::new(),
                    },
                },
            });
            self.cursors
                .insert(STREAM.to_string(), text_of(data, "cursor").into_bytes());
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(SavedState {
            shape: "puller".to_string(),
            configuration: vec!["pulling".to_string()],
            current: "pulling".to_string(),
            variables: vec![("pulls".to_string(), Value::Number(self.pulls.to_string()))],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "puller".to_string(),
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

    fn take_observed(&mut self) -> Vec<ObservedChange> {
        core::mem::take(&mut self.fresh)
    }

    fn cursors(&self) -> BTreeMap<String, Vec<u8>> {
        self.cursors.clone()
    }

    fn restore_cursors(&mut self, cursors: BTreeMap<String, Vec<u8>>) {
        self.cursors = cursors;
    }
}

/// The factory of pullers.
struct Pullers;

impl SessionFactory<Wire, Clock> for Pullers {
    type Machine = Puller;

    fn start(
        &self,
        _tenure: &Arc<Tenure>,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Puller, String> {
        Ok(Puller {
            pulls: 0,
            fresh: Vec::new(),
            cursors: BTreeMap::new(),
        })
    }

    fn restore(
        &self,
        _tenure: &Arc<Tenure>,
        _state: &SavedState,
        _endpoint: &SessionEndpoint<Wire, Clock>,
        _wall_now_ms: u64,
    ) -> Result<Puller, String> {
        Ok(Puller {
            pulls: 0,
            fresh: Vec::new(),
            cursors: BTreeMap::new(),
        })
    }
}

/// The pullers: one session per room, keyed by the `room` field of what a client sends.
const PULLERS: Machine = Machine {
    name: "pullers",
    ..ROOMS
};

/// A pool of [`PULLERS`] kept in `store`, its links up.
fn pullers(store: Arc<impl SessionStore + 'static>, clock: &Clock) -> Pool<Pullers, Wire, Clock> {
    let pool = Pool::new(
        PULLERS,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Pullers,
        PoolStores::of(store),
        Wire::default(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready("client");
    pool
}

/// The `n`th thing the client tells the room `r1`: `event`, with `origin`, `fact`, `version`
/// and `cursor` as its data's members.
fn told(event: &str, origin: &str, fact: &str, version: &str, cursor: &str, n: u32) -> Vec<u8> {
    from_client(
        event,
        &alloc::format!(
            r#"{{"room":"r1","origin":"{origin}","fact":"{fact}","version":"{version}","cursor":"{cursor}"}}"#
        ),
        n,
        false,
    )
}

/// One run of the room `r1` after the `n`th pull the client tells it.
fn pull(pool: &Pool<Pullers, Wire, Clock>, origin: &str, fact: &str, version: &str, n: u32) {
    let cursor = alloc::format!("c{n}");
    let key = pool
        .receive("client", told("pull", origin, fact, version, &cursor, n))
        .expect("placed in a session");
    pool.run(&key);
}

/// The origin, version and fact of every entry of [`STREAM`] `store`'s journal holds, in the
/// order of their positions.
fn observed(store: &impl JournalStore) -> Vec<(String, Vec<u8>, String)> {
    store
        .after(0, usize::MAX)
        .expect("a read of the journal")
        .entries
        .into_iter()
        .filter(|entry| {
            entry.stream
                == StreamName::Observed {
                    name: STREAM.to_string(),
                }
        })
        .map(|entry| {
            (
                entry.origin.unwrap_or_default(),
                entry.version,
                fact_of(&entry.data),
            )
        })
        .collect()
}

/// The cursors the durable checkpoint of the room `r1` keeps.
fn kept_cursors(store: &MemoryStore) -> BTreeMap<String, Vec<u8>> {
    checkpoint::load(store, "r1")
        .expect("read")
        .expect("saved")
        .checkpoint
        .pulled
}

/// The sequence of the durable checkpoint of the room `r1`.
fn sequence_of(store: &MemoryStore) -> u64 {
    checkpoint::load(store, "r1")
        .expect("read")
        .expect("saved")
        .checkpoint
        .sequence
}

/// D2: a change a run took in is appended to its observed stream by the write that keeps the
/// state that took it in, under the version the source stated, and the checkpoint of that write
/// keeps the cursor past it. Red if the pool's write of a checkpoint carries no observation, or
/// its checkpoint no cursor.
#[test]
fn a_pulled_change_is_appended_with_its_cursor_in_one_write() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let pool = pullers(Arc::new(store.clone()), &clock);
    pull(&pool, "item-7", "drafted", "v1", 1);
    assert_eq!(
        observed(&store),
        [("item-7".to_string(), b"v1".to_vec(), "drafted".to_string())]
    );
    assert_eq!(
        kept_cursors(&store),
        BTreeMap::from([(STREAM.to_string(), b"c1".to_vec())])
    );
}

/// D3, as building decided it: a record the source stated no version of is appended under the
/// SHA-256 of its deterministic CBOR, so the same record pulled again is a repeat, which keeps
/// one entry. Red if the pool hands the store the empty version, whose rule keeps one entry per
/// origin, or hashes anything but the record.
#[test]
fn an_unchanged_record_pulled_twice_keeps_one_entry() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let pool = pullers(Arc::new(store.clone()), &clock);
    pull(&pool, "item-7", "drafted", "", 1);
    pull(&pool, "item-7", "drafted", "", 2);
    let record =
        sce_rust_runtime::record_cbor::encode(r#"{"fact":"drafted","room":"r1"}"#, SAID_RECORD)
            .expect("a fact of its record");
    assert_eq!(
        observed(&store),
        [(
            "item-7".to_string(),
            Sha256::digest(&record).to_vec(),
            "drafted".to_string()
        )]
    );
    assert_eq!(
        kept_cursors(&store),
        BTreeMap::from([(STREAM.to_string(), b"c2".to_vec())]),
        "the repeat's cursor is kept"
    );
}

/// D3, as building decided it: a record of an origin that changed, with no version stated, is a
/// new entry of the origin. Red if the pool hands the store the empty version, which would
/// answer the change as a repeat of the origin's first entry.
#[test]
fn a_changed_record_with_no_version_appends_a_second_entry() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let pool = pullers(Arc::new(store.clone()), &clock);
    pull(&pool, "item-7", "drafted", "", 1);
    pull(&pool, "item-7", "published", "", 2);
    let facts: Vec<String> = observed(&store)
        .into_iter()
        .map(|(origin, _, fact)| {
            assert_eq!(origin, "item-7");
            fact
        })
        .collect();
    assert_eq!(facts, ["drafted", "published"]);
}

/// D3 and docs/adr/0163, "Amendment (2026-12-25)", A6: an item whose record holds a JSON object of
/// no schema, pulled again as the source spells it another way (its members in another order, a
/// number written `1.0` where `1` stood), is the version the stream already holds, and one whose
/// object holds another value is a new version; the version is the SHA-256 of the entry's CBOR,
/// whose bytes for the field are the object's canonical text. Red if the entry holds the text the
/// source spelled, so that each spelling is a version of its own.
#[test]
fn an_object_spelled_another_way_is_the_version_the_stream_holds() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let pool = pullers(Arc::new(store.clone()), &clock);
    let spelled = [
        r#"{"b":[1.0,{"n":9007199254740993}],"a":2}"#,
        r#"{ "a" : 2, "b" : [ 1, { "n" : 9007199254740993.0 } ] }"#,
        r#"{"b":[1.0,{"n":9007199254740992}],"a":2}"#,
    ];
    for (n, extra) in (1u32..).zip(spelled) {
        let data = alloc::format!(
            r#"{{"room":"r1","origin":"item-7","extra":{},"cursor":"c{n}"}}"#,
            json::quote(extra)
        );
        let key = pool
            .receive("client", from_client("pull", &data, n, false))
            .expect("placed in a session");
        pool.run(&key);
    }
    let held: Vec<(Vec<u8>, Vec<u8>)> = store
        .after(0, usize::MAX)
        .expect("a read of the journal")
        .entries
        .into_iter()
        .map(|entry| {
            assert_eq!(entry.origin.as_deref(), Some("item-7"));
            (entry.version, entry.data)
        })
        .collect();
    let first = object_entry(r#"{"a":2,"b":[1,{"n":9007199254740993}]}"#);
    let changed = object_entry(r#"{"a":2,"b":[1,{"n":9007199254740992}]}"#);
    assert_eq!(
        held,
        [
            (Sha256::digest(&first).to_vec(), first),
            (Sha256::digest(&changed).to_vec(), changed),
        ]
    );
    assert_eq!(
        kept_cursors(&store),
        BTreeMap::from([(STREAM.to_string(), b"c3".to_vec())]),
        "each pull's cursor is kept, the repeat's among them"
    );
}

/// D2: a session built again from its checkpoint, once it was dropped idle, holds the cursors the
/// checkpoint kept, so the next write keeps them though no page moved them. Red if the pool builds a session from a
/// checkpoint without handing the machine its cursors (`restore_cursors`).
#[test]
fn a_session_built_from_its_checkpoint_keeps_its_cursors() {
    let (store, clock) = (MemoryStore::new(), Clock::new());
    let pool = pullers(Arc::new(store.clone()), &clock);
    pull(&pool, "item-7", "drafted", "v1", 1);
    clock.advance(1_000);
    assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
    let evicted = sequence_of(&store);

    let key = pool
        .receive("client", told("stay", "", "", "", "", 2))
        .expect("placed in a session");
    pool.run(&key);
    assert!(
        sequence_of(&store) > evicted,
        "the run after the build wrote"
    );
    assert_eq!(
        kept_cursors(&store),
        BTreeMap::from([(STREAM.to_string(), b"c1".to_vec())])
    );
}
