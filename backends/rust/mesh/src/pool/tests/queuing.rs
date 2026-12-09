// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two keyed pools whose sessions are kept in one store, bound to each other over it
//! (docs/adr/0182): a session sends the other machine through their queue, by the write that keeps
//! the checkpoint that sent it, and the session it names takes it in once, told it as sent by the
//! sending session, which it answers at that session's origin.

use super::*;
use crate::queues::Queues;
use sce_rust_session_store::{Queue, QueueStore};

/// A binding over the store (docs/adr/0182, D1): the receiving session drops a repeat by the
/// position it keeps, so the core's window does not run, and nothing is a reply.
const OVER_STORE: PeerConfig = PeerConfig {
    transport: "store",
    buffer: None,
    retry: None,
    stamp_sequence: false,
    delivery: Delivery {
        dedup: false,
        ordered: false,
    },
    responders: Responders::Named(&["rooms", "lobby"]),
    deadline_ms: None,
    reply_events: &[],
    causal: None,
};

/// The other end of a binding over the store, keyed by its `room` field as [`ROOMS`] is.
const fn over_store_to(name: &'static str) -> Peer {
    Peer {
        name,
        config: OVER_STORE,
        link: PeerLink::Store {
            window: 1_024,
            key_from: KeyFrom::Field("room"),
            max_key_bytes: 16,
        },
    }
}

/// The lobby: rooms of its own, which its clients reach, bound to [`STORE_ROOMS`] over the store.
const LOBBY: Machine = Machine {
    name: "lobby",
    peers: &[
        Peer {
            name: "client",
            config: CLIENT,
            link: PeerLink::WssAccept { keepalive_ms: None },
        },
        over_store_to("rooms"),
    ],
    ..ROOMS
};

/// The rooms, reached by the lobby's sessions alone, over the store.
const STORE_ROOMS: Machine = Machine {
    name: "rooms",
    peers: &[over_store_to("lobby")],
    ..ROOMS
};

/// A pool of `machine` as the process `owner` serves it over its handle on `store`, joined to
/// the store bindings of the process by `queues`, and the transport it sends through.
fn over_store(
    machine: Machine,
    owner: &str,
    store: &MemoryStore,
    queues: &Arc<Queues>,
    clock: &Clock,
    probe: &Arc<Probe>,
) -> (Pool<Rooms, Wire, Clock>, Wire) {
    let wire = Wire::default();
    let pool = Pool::over_store(
        machine,
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(probe),
        },
        Arc::new(store.of_machine(machine.name)),
        Arc::clone(queues),
        wire.clone(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pool over the store: {error:?}"));
    (pool, wire)
}

/// The queue from `sender` to `receiver`.
fn queue<'a>(sender: &'a str, receiver: &'a str) -> Queue<'a> {
    Queue { sender, receiver }
}

/// docs/adr/0182, D2 to D4: a lobby session's send to the rooms is appended to their queue by the
/// write that keeps it, under the session the rooms' keying names and the lobby session that sent
/// it, and reaches no transport; the rooms' reader hands it to that session, which takes it in and
/// answers the lobby session at its origin, `mesh://lobby/r1`, through the other queue; the lobby
/// session is told the answer as sent by `rooms/r9`; and each queue is emptied once its reader's
/// mark passed what was taken in. Red if the send is transmitted, held in the checkpoint, keyed by
/// another session, or told as the machine's.
#[test]
fn a_send_over_the_store_reaches_its_session_and_is_answered_at_its_origin() {
    let (store, queues) = (MemoryStore::new(), Queues::new());
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let (lobby, lobby_wire) = over_store(LOBBY, "p1", &store, &queues, &clock, &probe);
    let (rooms, rooms_wire) = over_store(STORE_ROOMS, "p1", &store, &queues, &clock, &probe);
    let forward = from_client(
        "forward",
        r#"{"room":"r1","to":"rooms","join":"r9"}"#,
        1,
        false,
    );
    let key = lobby.receive("client", forward).expect("a lobby session");
    lobby.run(&key);

    let sent = store.queued(queue("lobby", "rooms"), 0, 8).expect("read");
    let [row] = sent.entries.as_slice() else {
        panic!("one envelope queued: {sent:?}");
    };
    assert_eq!((row.sender.as_str(), row.key.as_str()), ("r1", "r9"));
    let lobby_state = checkpoint::load(&store.of_machine("lobby"), "r1")
        .expect("read")
        .expect("saved");
    assert!(
        lobby_state.checkpoint.endpoints[0]
            .router
            .unreleased
            .is_empty(),
        "the queue holds it, not the checkpoint"
    );

    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    assert_eq!(stored_members(&store.of_machine("rooms"), "r9"), 1);
    let stored = checkpoint::load(&store.of_machine("rooms"), "r9")
        .expect("read")
        .expect("saved");
    assert_eq!(stored.checkpoint.queues.get("lobby"), Some(&row.position));

    assert_eq!(lobby.read_queues(), ["r1"]);
    lobby.run("r1");
    assert_eq!(*lock(&probe.unhandled), ["service.response.join"]);
    assert_eq!(*lock(&probe.unhandled_from), ["rooms/r9"]);

    // Each reader keeps its mark at its next read, and the queue holds nothing taken in.
    assert!(rooms.read_queues().is_empty());
    assert!(lobby.read_queues().is_empty());
    for (sender, receiver) in [("lobby", "rooms"), ("rooms", "lobby")] {
        let depth = store.queue_depth(queue(sender, receiver)).expect("read");
        assert_eq!(depth, 0, "{sender} to {receiver}");
    }
    assert!(lobby_wire.take().is_empty() && rooms_wire.take().is_empty());
    assert!(lobby.take_errors().is_empty() && rooms.take_errors().is_empty());
}

/// docs/adr/0182, D3: an envelope the reader hands again, its mark not yet kept when the process
/// that took it in stopped, is a repeat to the session whose checkpoint holds its position, and is
/// dropped: the room admits once and answers once. Red if the session takes it in again.
#[test]
fn an_envelope_handed_again_is_taken_in_once() {
    let (store, queues) = (MemoryStore::new(), Queues::new());
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let (lobby, _) = over_store(LOBBY, "p1", &store, &queues, &clock, &probe);
    let (rooms, _) = over_store(STORE_ROOMS, "p1", &store, &queues, &clock, &probe);
    let forward = from_client(
        "forward",
        r#"{"room":"r1","to":"rooms","join":"r9"}"#,
        1,
        false,
    );
    let key = lobby.receive("client", forward).expect("a lobby session");
    lobby.run(&key);
    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    let stopped = rooms.stop(Instant::now() + Duration::from_secs(5));
    assert!(stopped.not_saved.is_empty(), "{:?}", stopped.not_saved);

    let (again, _) = over_store(STORE_ROOMS, "p2", &store, &queues, &clock, &probe);
    assert_eq!(
        again.read_queues(),
        ["r9"],
        "read from the mark the store keeps"
    );
    again.run("r9");
    assert_eq!(stored_members(&store.of_machine("rooms"), "r9"), 1);
    let answers = store.queue_depth(queue("rooms", "lobby")).expect("read");
    assert_eq!(answers, 1, "one answer");
    assert!(again.take_errors().is_empty());
}

/// docs/adr/0182, D1: a machine bound over the store is pooled only with the store's queues, and a
/// pool given a handle of another store than the one the process joined is refused before it sends
/// anything. Red if `Pool::new` pools a machine bound over the store, or `Pool::over_store` takes
/// any store.
#[test]
fn a_pool_bound_over_the_store_joins_one_store() {
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let refused = Pool::new(
        LOBBY,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(&probe),
        },
        Arc::new(MemoryStore::new().of_machine("lobby")),
        Wire::default(),
        clock.clone(),
    );
    assert!(
        matches!(refused, Err(PoolConfigError::NoQueues { ref machine }) if machine == "lobby"),
        "{:?}",
        refused.err()
    );

    let queues = Queues::new();
    let (first, other) = (MemoryStore::new(), MemoryStore::new());
    let _joined = over_store(LOBBY, "p1", &first, &queues, &clock, &probe);
    let refused = Pool::over_store(
        STORE_ROOMS,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(&probe),
        },
        Arc::new(other.of_machine("rooms")),
        Arc::clone(&queues),
        Wire::default(),
        clock.clone(),
        sce_rust_metrics::none(),
    );
    assert!(
        matches!(refused, Err(PoolConfigError::StoreNotJoined { ref machine, .. }) if machine == "rooms"),
        "{:?}",
        refused.err()
    );
}
