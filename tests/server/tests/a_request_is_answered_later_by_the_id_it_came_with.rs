// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generated machine answers a request in a later macrostep, by the id the request came with
//! (docs/adr/0240; SCE_MESH.md section 10.7).
//!
//! The machine is `tests/server/documents/server_answers_later.scxml`, served by the library's
//! adapter (`sce_rust_mesh::served`) in a pool in the test's own process. It keeps the
//! `_event.invokeid` of the client's request in its datamodel and names it on the send that
//! answers it, `sce:answers`, while it processes another request of the same client, after its
//! process stopped and another restored the session from the store.

use std::mem::MaybeUninit;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::Engine;
use sce_rust_session_store::{MemoryStore, Tenure};
use sce_server_suite::clock::WallClock;
use sce_server_suite::ledger::{key_data, pooled, CLIENT, PIPE};
use sce_server_suite::machines::generated::server_answers_later_sm::ServerAnswersLaterPolicy;
use sce_server_suite::wire::{self, Ids, Recording, Request, Seen};

const RELAY: &str = "service.request.relay";
const RELAYED: &str = "service.response.relay";
const RELEASE: &str = "service.request.release";
const RELEASED: &str = "service.response.release";
const REFUSED: &str = "refused";

/// The key of the one session the client asks.
const KEY: &str = "k";

/// A host that gives a session its machine and nothing beside it.
struct Bare;

impl SessionHost<ServerAnswersLaterPolicy> for Bare {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<ServerAnswersLaterPolicy>,
    ) -> Result<&'s mut ServerAnswersLaterPolicy, String> {
        Ok(ServerAnswersLaterPolicy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<ServerAnswersLaterPolicy>) {}
}

type AnswersPool = Pool<Served<ServerAnswersLaterPolicy, Bare>, Recording, WallClock>;

/// The machine's pool as the process `owner` serves it over `store`, its client's link up, and
/// the transport it sends through.
fn process(owner: &str, store: &Arc<MemoryStore>) -> (AnswersPool, Recording) {
    let recording = Recording::default();
    let pool = Pool::new(
        pooled("answers", &[RELAYED, RELEASED], PIPE, 600_000),
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: 600_000,
            renew_every_ms: 300_000,
        },
        Served::new(Bare),
        PoolStores::of(Arc::clone(store)),
        recording.clone(),
        WallClock::default(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready(CLIENT);
    (pool, recording)
}

/// Hand `request` to the pool, run the session it names, and answer what the pool sent the client.
fn ask(pool: &AnswersPool, recording: &Recording, request: &Request) -> Vec<Seen> {
    let key = pool
        .receive(CLIENT, request.bytes.clone())
        .unwrap_or_else(|| panic!("placed in no session: {:?}", pool.take_errors()));
    pool.run(&key);
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    recording
        .take()
        .into_iter()
        .map(|(peer, seen)| {
            assert_eq!(peer, CLIENT, "{seen:?}");
            seen
        })
        .collect()
}

/// Each envelope of `seen` as its event, its pattern and the request it answers.
fn answers(seen: &[Seen]) -> Vec<(&str, PatternKind, Option<[u8; 16]>)> {
    seen.iter()
        .map(|seen| (seen.event.as_str(), seen.pattern, seen.wire_id))
        .collect()
}

/// The request is taken in one process and answered in the next, while the session processes the
/// release: the answer carries the relay's own wire id and the release's answer the release's. A
/// second release answers the relay again, which is refused as `error.communication`: the client
/// receives no second answer, and is told `refused` with the answer to its third release. Red if the send template carries out the invokeid
/// of the event being processed for a send that names another (the answer then names the release),
/// if `_event.invokeid` is not kept across the checkpoint, or if the router takes an answer to a
/// request already answered.
#[test]
fn a_generated_machine_answers_the_request_it_names_and_answers_it_once() {
    let store = Arc::new(MemoryStore::new());
    let mut ids = Ids::new(7);
    let relay = wire::request(&mut ids, RELAY, &key_data(KEY));
    let release = wire::request(&mut ids, RELEASE, &key_data(KEY));
    let again = wire::request(&mut ids, RELEASE, &key_data(KEY));
    let last = wire::request(&mut ids, RELEASE, &key_data(KEY));

    let (first, first_wire) = process("p1", &store);
    assert_eq!(answers(&ask(&first, &first_wire, &relay)), []);
    let stopped = first.stop(Instant::now() + Duration::from_secs(30));
    assert!(stopped.not_saved.is_empty(), "{:?}", stopped.not_saved);

    let (second, second_wire) = process("p2", &store);
    assert_eq!(
        answers(&ask(&second, &second_wire, &release)),
        [
            (RELAYED, PatternKind::RpcReply, Some(relay.wire_id)),
            (RELEASED, PatternKind::RpcReply, Some(release.wire_id)),
        ]
    );
    assert_eq!(
        answers(&ask(&second, &second_wire, &again)),
        [(RELEASED, PatternKind::RpcReply, Some(again.wire_id))]
    );
    assert_eq!(
        answers(&ask(&second, &second_wire, &last)),
        [
            (REFUSED, PatternKind::FireForget, None),
            (RELEASED, PatternKind::RpcReply, Some(last.wire_id)),
        ]
    );
}
