// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A request for a page may say how far its session must have followed first
//! (docs/adr/0116, D5): the one who asks was told a position of a journal, and is
//! answered from a state that holds what stands there (docs/adr/0194, A7). It waits
//! in the pool while the session has not come so far, and holds back nobody else's.
//!
//! Two generated machines in a pool each, over one store and by the peer tables of
//! `sce-build/tests/fixtures/readable_by_person/behind_deploy.yaml` (the module
//! `read_behind` of the tree `rust-integration`): `behind_teller` says each task
//! of a board into its journal, and `behind_tasks` follows it and answers each
//! person the page of the tasks that person may read. What a pool does of the reads
//! that wait, at their bounds and past them, is held where the pool is
//! (`sce_rust_mesh::pool::tests::reading_pages`), over a machine written by hand;
//! here the request, the position in it, the terms and the page are the
//! generator's. A pool times its store's writes by the host's clock, which
//! `wasm32-unknown-unknown` lacks, so no wasm32 module runs one.

use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sce_forge_runtime::codec::{Bounded, SceCursor};
use sce_rust_mesh::endpoint::{Environment, Transport, TransportFailure};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::generated::rpc_status::RpcStatus;
use sce_rust_mesh::inbound::Standing;
use sce_rust_mesh::peers::Machine;
use sce_rust_mesh::pool::{Acknowledgement, Fate, Pool, PoolConfig, PoolStores, Receipt};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::{Engine, Principal};
use sce_rust_session_store::{
    Admission, JournalStore, MembershipStore, MemoryStore, SessionStore, Tenure,
};
use sce_rust_tests::integration::read_behind::behind_tasks_sm::BehindTasksPolicy;
use sce_rust_tests::integration::read_behind::behind_teller_sm::BehindTellerPolicy;
use serde_json::{json, Value};

// The modules `behind_tasks_mesh_peers` and `behind_teller_mesh_peers`, from the files the tree
// placed in OUT_DIR.
include!(concat!(env!("OUT_DIR"), "/read_behind.rs"));

use behind_tasks_mesh_peers::MACHINE as TASKS;
use behind_teller_mesh_peers::MACHINE as TELLER;

const CONSOLE: &str = "behind_console";
const LIST: &str = "service.request.list.mine";

/// The moment every pool and store of a test stands at.
const NOW_MS: u64 = 1_700_000_000_000;

/// The incarnation each instance of the console is a member under.
type Members = HashMap<&'static str, u64>;

/// Make each instance of the console a member of `store`, whose machines its members are members
/// of alike: the offer its join drew, confirmed by the exchange that names it.
fn joined(store: &MemoryStore) -> Members {
    let console = TASKS.open_peer(CONSOLE).expect("the console is open");
    let terms = console.members.terms();
    let join = |instance: &'static str| {
        let member = format!("{CONSOLE}/{instance}");
        let offered = store
            .offer(&member, "n1", terms.provisional_ms, NOW_MS)
            .expect("a join is answered");
        let admitted = store.admit(&member, offered.incarnation, 1, terms, NOW_MS);
        assert!(
            matches!(admitted, Ok(Admission::Confirmed { .. })),
            "{member}: {admitted:?}"
        );
        (instance, offered.incarnation)
    };
    ["a1", "a2"].into_iter().map(join).collect()
}

/// What the deployment gives each session: the machine as its document writes it.
struct Plain;

macro_rules! built_plain {
    ($($policy:ty),*) => {$(
        impl SessionHost<$policy> for Plain {
            fn build_policy<'s>(
                &self,
                _tenure: &Arc<Tenure>,
                slot: &'s mut MaybeUninit<$policy>,
            ) -> Result<&'s mut $policy, String> {
                Ok(<$policy>::new_in_place(slot))
            }

            fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<$policy>) {}
        }
    )*};
}

built_plain!(BehindTellerPolicy, BehindTasksPolicy);

/// A clock that stands, and ids that never repeat, which every pool of a test shares.
#[derive(Clone, Default)]
struct Clock {
    ids: Arc<AtomicU64>,
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        1_000
    }

    fn now_unix_ms(&mut self) -> u64 {
        NOW_MS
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

/// The link of a pool every peer of which is bound under `receipt: durable`: what it says to one is
/// appended to the peer's outbox in the store, and nothing is handed here.
struct Nowhere;

impl Transport for Nowhere {
    fn transmit(&mut self, peer: &str, _bytes: &[u8]) -> Result<(), TransportFailure> {
        unreachable!("{peer} is bound under a durable receipt")
    }

    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        _bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        unreachable!("neither machine binds a causal group: {member} of {peer}")
    }
}

/// A pool of the machine whose policy is `P`, and what it sent.
struct Kept<P: PersistentPolicy>
where
    Plain: SessionHost<P>,
    Engine<P>: Send,
{
    pool: Pool<Served<P, Plain>, Nowhere, Clock>,
    members: Members,
}

impl<P: PersistentPolicy> Kept<P>
where
    Plain: SessionHost<P>,
    Engine<P>: Send,
{
    /// The machine's pool over `store`, whose console's instances are `members` of it.
    fn new(machine: Machine, store: &MemoryStore, clock: &Clock, members: &Members) -> Self {
        let pool = Pool::new(
            machine,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: 60_000,
                renew_every_ms: 30_000,
            },
            Served::new(Plain),
            PoolStores::of(Arc::new(store.of_machine(machine.name)))
                .journal()
                .members(),
            Nowhere,
            clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        Self {
            pool,
            members: members.clone(),
        }
    }

    /// Hand the pool the `n`th envelope of the instance `instance`, which acts for `person`: the
    /// request or the event `event` with `data`. The session it is placed in is run. Panics where
    /// the pool refuses it.
    fn hand(&self, instance: &str, person: &str, event: &str, data: &Value, n: u64) -> Receipt {
        let numbered = |tag: u8| {
            let mut id = [tag; 16];
            id[8..].copy_from_slice(&n.to_be_bytes());
            id
        };
        let (id, wire_id) = (numbered(0x33), numbered(0x44));
        let request = event.starts_with("service.request.");
        let bytes = Envelope {
            id: (&id).into(),
            source: Bounded::try_from(CONSOLE).expect("a machine's name fits"),
            instance: Some(Bounded::try_from(instance).expect("an instance's id fits")),
            event_type: Bounded::try_from(event).expect("an event's name fits"),
            pattern: if request {
                PatternKind::RpcRequest
            } else {
                PatternKind::FireForget
            },
            datacontenttype: PayloadCodec::Json,
            data: Bounded::try_from(data.to_string().as_bytes()).expect("the data fits"),
            invoke_id: request.then(|| (&wire_id).into()),
            sequence_no: Some(n),
            ..Envelope::new()
        }
        .encode_to_vec();
        let incarnation = self.members[instance];
        let standing = Standing {
            incarnation,
            mark: 1,
            behind: None,
        };
        let acting = Principal {
            issuer: "https://id.example".to_string(),
            subject: person.to_string(),
            proved_ms: NOW_MS,
            method: "pwd".to_string(),
            instance: instance.to_string(),
        };
        let (key, receipt) = self.pool.receive_member_for(
            &format!("{CONSOLE}/{instance}"),
            incarnation,
            standing,
            Some(acting),
            bytes,
        );
        if let Some(key) = key {
            self.pool.run(&key);
        }
        let errors = self.pool.take_errors();
        assert!(errors.is_empty(), "{event}: {errors:?}");
        receipt
    }

    /// The page the instance `instance` is answered with once the exchange that carried `receipt`
    /// is acknowledged: the keys of its rows, with the count of all. It is the last the instance's
    /// outbox in `store` holds.
    fn answered(&self, store: &MemoryStore, instance: &str, receipt: Receipt) -> (Vec<u64>, Value) {
        assert_eq!(self.pool.acknowledge(&[receipt]), Acknowledgement::Given);
        let peer = format!("{CONSOLE}/{instance}");
        let outbox = store.outbox(&peer).expect("the outbox is read");
        let last = outbox.and_then(|outbox| outbox.entries.last().cloned());
        let bytes = last.expect("the instance is answered").envelope;
        let reply = Envelope::decode(&mut SceCursor::new(&bytes)).expect("an envelope");
        let data = String::from_utf8_lossy(reply.data.as_slice()).into_owned();
        let reason = reply.rpc_error_message.map(|said| said.to_string());
        assert_eq!(reply.rpc_status, Some(RpcStatus::Ok), "{peer}: {reason:?}");
        let page: Value = serde_json::from_str(&data).expect("a page is JSON");
        let key = |row: &Value| row["task"].as_str()?.parse().ok();
        let rows = page["rows"].as_array().expect("rows").iter();
        let tasks = rows.map(|row| key(row).expect("a key's digits")).collect();
        (tasks, page["total"].clone())
    }
}

/// The teller says the task `key` of the project plan, due at `due`, as its `n`th envelope: the
/// fact stands in its journal once this returns.
fn tell(teller: &Kept<BehindTellerPolicy>, key: u64, due: u32, n: u64) {
    let task = json!({
        "board": "b1", "key": key, "project": "plan", "due": due, "title": format!("t{key}")
    });
    let told = teller.hand("a1", "alice", "task.put", &task, n);
    assert_eq!(told.fate(), Fate::Settled);
}

/// The position of the last fact that stands in the journals of `store`, which an answer tells who
/// asked for it.
fn stands_at(store: &MemoryStore) -> u64 {
    let teller = store.of_machine(TELLER.name);
    let page = teller.after(0, 64).expect("the journal is read");
    page.entries.last().expect("a fact stands").position
}

/// The first page of the board, once its session has followed through `seen`.
fn page_at(seen: Option<u64>) -> Value {
    json!({
        "board": "b1", "seen": seen.map(|at| at.to_string()), "after": null, "limit": 2
    })
}

/// The one who asks at a position not yet followed waits, is answered once the session has read what
/// stands there, and from a state that holds it; another who names none is answered meanwhile from
/// what is kept. Red if the position is not read out of the request, if the read is answered from
/// before it, or if it holds back another's.
#[test]
fn a_read_under_position_from_waits_until_the_session_has_followed_that_far() {
    let (store, clock) = (MemoryStore::new(), Clock::default());
    let members = joined(&store);
    let teller = Kept::<BehindTellerPolicy>::new(TELLER, &store, &clock, &members);
    let tasks = Kept::<BehindTasksPolicy>::new(TASKS, &store, &clock, &members);
    let follow_all = || loop {
        let keys = tasks.pool.follow();
        if keys.is_empty() {
            break;
        }
        for key in keys {
            tasks.pool.run(&key);
        }
    };

    // Two readers and a task, followed.
    for (n, person) in (1..).zip(["alice", "bob"]) {
        let reader = json!({"board": "b1", "project": "plan", "person": person});
        let told = teller.hand("a1", "alice", "reader.put", &reader, n);
        assert_eq!(told.fate(), Fate::Settled);
    }
    tell(&teller, 10, 50, 3);
    follow_all();
    let first = tasks.hand("a1", "alice", LIST, &page_at(Some(stands_at(&store))), 1);
    assert_eq!(first.fate(), Fate::Answered, "its position is passed");
    assert_eq!(tasks.answered(&store, "a1", first), (vec![10], json!(1)));

    // One task more, not followed yet.
    tell(&teller, 11, 20, 4);
    let waiting = tasks.hand("a1", "alice", LIST, &page_at(Some(stands_at(&store))), 2);
    assert_eq!(waiting.fate(), Fate::Pending);
    let meanwhile = tasks.hand("a2", "bob", LIST, &page_at(None), 1);
    assert_eq!(
        tasks.answered(&store, "a2", meanwhile),
        (vec![10], json!(1)),
        "bob asked for no position"
    );

    follow_all();
    assert_eq!(waiting.fate(), Fate::Answered);
    assert_eq!(
        tasks.answered(&store, "a1", waiting),
        (vec![11, 10], json!(2))
    );
    assert!(tasks.pool.take_errors().is_empty());
    assert!(teller.pool.take_errors().is_empty());
}
