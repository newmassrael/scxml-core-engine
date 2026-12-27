// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two keyed pools whose sessions are kept in one store, bound to each other over it
//! (docs/adr/0182): a session sends the other machine through their queue, by the write that keeps
//! the checkpoint that sent it, and the session it names takes it in once, told it as sent by the
//! sending session, which it answers at that session's origin.

use super::*;
use crate::queues::Queues;
use sce_rust_metrics::recording::Recording;
use sce_rust_metrics::{Counter, Gauge};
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

/// The other end of a binding over the store whose queue holds at most `window` envelopes,
/// keyed by its `room` field as [`ROOMS`] is.
pub(super) const fn over_store_to(name: &'static str, window: u32) -> Peer {
    Peer {
        name,
        config: OVER_STORE,
        link: PeerLink::Store {
            window,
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
        over_store_to("rooms", 1_024),
    ],
    ..ROOMS
};

/// The lobby, its queue to the rooms one envelope wide.
const NARROW_LOBBY: Machine = Machine {
    peers: &[
        Peer {
            name: "client",
            config: CLIENT,
            link: PeerLink::WssAccept { keepalive_ms: None },
        },
        over_store_to("rooms", 1),
    ],
    ..LOBBY
};

/// The rooms, reached by the lobby's sessions alone, over the store.
const STORE_ROOMS: Machine = Machine {
    name: "rooms",
    peers: &[over_store_to("lobby", 1_024)],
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
    let pool = Pool::new(
        machine,
        PoolConfig {
            owner: owner.to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(probe),
        },
        PoolStores::of(Arc::new(store.of_machine(machine.name))).queues(Arc::clone(queues)),
        wire.clone(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pool over the store: {error:?}"));
    (pool, wire)
}

/// The queue from `sender` to `receiver`.
pub(super) fn queue<'a>(sender: &'a str, receiver: &'a str) -> Queue<'a> {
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

/// A client's `forward` to the lobby session `room`: ask the rooms to admit to `r9`.
fn forward(room: &str, n: u32) -> Vec<u8> {
    let data = alloc::format!(r#"{{"room":"{room}","to":"rooms","join":"r9"}}"#);
    from_client("forward", &data, n, false)
}

/// A client's request to the lobby session `room`, which the lobby answers once the rooms answered
/// the question it asks them for it: admit to `r9`.
fn relay(room: &str, n: u32) -> Vec<u8> {
    let data = alloc::format!(r#"{{"room":"{room}","to":"rooms","join":"r9"}}"#);
    from_client("service.request.relay", &data, n, true)
}

/// SCE_MESH.md section 10.7: a request answered in a later macrostep, by the id it came with. The
/// lobby session takes the client's request, keeps its origin and its `_event.invokeid` in its
/// state and asks the rooms over the store (docs/adr/0182). Its process stops, and another
/// restores the session from its checkpoint, whose window keeps the request as handled: a copy of
/// it carried again is dropped and asks nothing more. When the rooms' answer comes, a send that
/// carries no invokeid of its own, the session answers the client under the id it kept, and the
/// reply leaves as the `RpcReply` of the request, with the request's wire `invoke_id`. Red if the
/// reply carries the invokeid of the event being handled, if the window does not cross the
/// checkpoint (the copy asks again), or if the reply leaves as anything but the request's reply.
#[test]
fn a_request_is_answered_in_a_later_macrostep_by_the_id_it_came_with() {
    let (store, queues) = (MemoryStore::new(), Queues::new());
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let (lobby, lobby_wire) = over_store(LOBBY, "p1", &store, &queues, &clock, &probe);
    let (rooms, _) = over_store(STORE_ROOMS, "p1", &store, &queues, &clock, &probe);
    let to_rooms = queue("lobby", "rooms");

    let key = lobby
        .receive("client", relay("r1", 1))
        .expect("a lobby session");
    lobby.run(&key);
    assert_eq!(
        store.queue_depth(to_rooms).expect("read"),
        1,
        "the question asked"
    );
    assert!(lobby_wire.take().is_empty(), "nothing answered yet");
    let stopped = lobby.stop(Instant::now() + Duration::from_secs(5));
    assert!(stopped.not_saved.is_empty(), "{:?}", stopped.not_saved);

    let (again, again_wire) = over_store(LOBBY, "p2", &store, &queues, &clock, &probe);
    again.peer_ready("client");
    if let Some(key) = again.receive("client", relay("r1", 1)) {
        again.run(&key);
    }
    assert_eq!(
        store.queue_depth(to_rooms).expect("read"),
        1,
        "the copy asks nothing more"
    );
    assert!(
        again_wire.take().is_empty(),
        "a copy of a request still handled is dropped"
    );

    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    assert_eq!(again.read_queues(), ["r1"]);
    again.run("r1");
    let replies = again_wire.take();
    let [reply] = replies.as_slice() else {
        panic!("one reply, got {replies:?}");
    };
    assert_eq!(
        (reply.peer.as_str(), reply.event.as_str()),
        ("client", "service.response.relay")
    );
    assert_eq!(reply.pattern, PatternKind::RpcReply);
    assert_eq!(reply.status, Some(RpcStatus::Ok));
    assert_eq!(reply.wire_id, Some(id(0x22, 1)), "the request's own id");
    assert!(reply.data.contains(r#""admitted":true"#), "{}", reply.data);
    let unhandled = lock(&probe.unhandled).clone();
    assert!(unhandled.is_empty(), "{unhandled:?}");
    assert!(again.take_errors().is_empty() && rooms.take_errors().is_empty());
}

/// docs/adr/0182, D6: a send that finds its queue's window full is refused at admit, told to the
/// session as `error.communication` and appended to nothing; once the rooms' reader passed what
/// the queue held, the window has room again. The process's metrics count the refusal and the
/// depth of both queues. Red if the window admits past its one place, or the reader's mark gives
/// no place back.
#[test]
fn a_send_past_its_queues_window_is_refused_at_admit_until_the_reader_passes() {
    let metrics = Arc::new(Recording::new());
    let (store, queues) = (MemoryStore::new(), Queues::observed(metrics.clone()));
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let (lobby, _) = over_store(NARROW_LOBBY, "p1", &store, &queues, &clock, &probe);
    let (rooms, _) = over_store(STORE_ROOMS, "p1", &store, &queues, &clock, &probe);
    let to_rooms = queue("lobby", "rooms");

    let first = lobby.receive("client", forward("r1", 1)).expect("r1");
    lobby.run(&first);
    assert_eq!(store.queue_depth(to_rooms).expect("read"), 1);
    let second = lobby.receive("client", forward("r2", 2)).expect("r2");
    lobby.run(&second);
    assert_eq!(store.queue_depth(to_rooms).expect("read"), 1, "refused");
    assert_eq!(*lock(&probe.unhandled), ["error.communication"]);
    assert_eq!(metrics.counted(Counter::QueueRefusals), 1);

    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    assert!(rooms.read_queues().is_empty(), "the mark kept");
    assert_eq!(store.queue_depth(to_rooms).expect("read"), 0);

    let again = lobby.receive("client", forward("r2", 3)).expect("r2");
    lobby.run(&again);
    assert_eq!(store.queue_depth(to_rooms).expect("read"), 1, "admitted");
    assert_eq!(*lock(&probe.unhandled), ["error.communication"]);
    assert_eq!(metrics.counted(Counter::QueueRefusals), 1);
    // One envelope in each queue: the lobby's second send, and the rooms' answer to the first.
    assert_eq!(metrics.level(Gauge::QueueDepth), 2);
}

/// docs/adr/0182, D7: once the write that appended to a queue is durable, the receiving
/// machine's watcher is told the sending machine, and a queue nothing watches wakes nobody. Red
/// if the committer's append wakes no watcher, or wakes the watcher of another machine.
#[test]
fn a_durable_append_wakes_the_receiving_machines_watcher() {
    let (store, queues) = (MemoryStore::new(), Queues::new());
    let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
    let woken: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = Arc::clone(&woken);
    queues.watch(
        "rooms",
        Arc::new(move |sender: &str| lock(&told).push(sender.to_string())),
    );
    let (lobby, _) = over_store(LOBBY, "p1", &store, &queues, &clock, &probe);
    let (rooms, _) = over_store(STORE_ROOMS, "p1", &store, &queues, &clock, &probe);
    let key = lobby.receive("client", forward("r1", 1)).expect("r1");
    assert!(lock(&woken).is_empty(), "nothing appended yet");
    lobby.run(&key);
    assert_eq!(*lock(&woken), ["lobby"]);

    // The rooms' answer is appended to the queue to the lobby, which nothing watches.
    assert_eq!(rooms.read_queues(), ["r9"]);
    rooms.run("r9");
    assert_eq!(store.queue_depth(queue("rooms", "lobby")).expect("read"), 1);
    assert_eq!(*lock(&woken), ["lobby"]);
}

/// docs/adr/0182, D1: a machine bound over the store is pooled only with the store's queues, and a
/// pool given a handle of another store than the one the process joined is refused before it sends
/// anything. Red if `StorePart::needed_by` leaves the queues out, or `Pool::new` takes any store.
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
        PoolStores::of(Arc::new(MemoryStore::new().of_machine("lobby"))),
        Wire::default(),
        clock.clone(),
        sce_rust_metrics::none(),
    );
    assert!(
        matches!(refused, Err(PoolConfigError::Missing { ref machine, ref parts }) if machine == "lobby" && *parts == [StorePart::Queues]),
        "{:?}",
        refused.err()
    );

    let queues = Queues::new();
    let (first, other) = (MemoryStore::new(), MemoryStore::new());
    let _joined = over_store(LOBBY, "p1", &first, &queues, &clock, &probe);
    let refused = Pool::new(
        STORE_ROOMS,
        PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 3_000,
        },
        Rooms {
            probe: Arc::clone(&probe),
        },
        PoolStores::of(Arc::new(other.of_machine("rooms"))).queues(Arc::clone(&queues)),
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
