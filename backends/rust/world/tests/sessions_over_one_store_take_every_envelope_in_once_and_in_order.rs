// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The store connector of a world (docs/adr/0182): the sessions of two keyed pools whose
// checkpoints are kept in one store, `echo_client` and `echo_server` (backends/rust/world/machines),
// each bound to the other over the store, with no link between them. What a session sends is
// appended to the queue of the two machines by the write that keeps its checkpoint, and taken in
// by the session it names.
//
// What this holds is the promise of the binding, which the world's queues keep whatever the seed
// draws (docs/formal/ReceiptService.tla, and docs/formal/OrderService.tla durable): every
// envelope appended is taken in, once, and each stream of (sending session, receiving session)
// in the order it was sent; and that the one thing the promise leaves the store, when each
// envelope is taken in, is drawn from the seed, so the streams interleave differently from one
// seed to another and alike for one seed.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::KeyFrom;
use sce_rust_mesh::router::{PeerConfig, Responders, Router, StoreKeying};
use sce_rust_world::{Event, Fate, Monitor, Outcome, Traced, World};

include!(concat!(env!("OUT_DIR"), "/machines.rs"));

use echo_client::EchoClientPolicy as Client;
use echo_server::EchoServerPolicy as Server;

/// The session `responders[0]` is bound over the store (docs/adr/0182, D1): the receiving
/// session drops a repeat by the position of the queue it keeps, so the core's window does not
/// run, and nothing is sent again, since nothing crosses a transport.
fn over_store(responders: &'static [&'static str]) -> PeerConfig {
    PeerConfig {
        transport: "store",
        buffer: None,
        retry: None,
        stamp_sequence: false,
        delivery: Delivery {
            dedup: false,
            ordered: false,
        },
        responders: Responders::Named(responders),
        deadline_ms: None,
        reply_events: &[],
        causal: None,
    }
}

/// A router for a session of `machine`, bound over the store to the machine `other[0]`, whose
/// pool keeps one session: every envelope to it is for the session of the empty key.
fn router(machine: &str, other: &'static [&'static str]) -> Router {
    let mut router = Router::new(machine, 64, 50).expect("a window the core can hold");
    router.add_peer(other[0], over_store(other));
    router
        .store_machine(
            other[0],
            StoreKeying {
                key_from: KeyFrom::One,
                max_key_bytes: 0,
            },
        )
        .expect("a peer the router holds");
    router
}

/// The promise of a binding over the store, checked as the run goes: each envelope taken in is
/// the oldest its stream holds that was appended and not yet taken in.
#[derive(Default)]
struct Promise {
    /// For each stream, by its sending and its receiving session, what was appended to it and not
    /// yet taken in, oldest first.
    waiting: BTreeMap<(String, String), VecDeque<Vec<u8>>>,
    taken: usize,
    /// What the promise forbids that happened, a line each.
    broken: Vec<String>,
}

impl Monitor for Promise {
    fn observe(&mut self, event: &Event<'_>) {
        let stream = (event.from.to_string(), event.to.to_string());
        match event.fate {
            Fate::Queued { .. } => self
                .waiting
                .entry(stream)
                .or_default()
                .push_back(event.bytes.to_vec()),
            Fate::Taken => match self.waiting.get_mut(&stream).and_then(VecDeque::pop_front) {
                Some(oldest) if oldest == event.bytes => self.taken += 1,
                Some(_) => self.broken.push(format!(
                    "{} took in an envelope of {} before one sent ahead of it",
                    event.to, event.from
                )),
                None => self.broken.push(format!(
                    "{} took in an envelope of {} that was never appended, or once more",
                    event.to, event.from
                )),
            },
            _ => {}
        }
    }
}

impl Promise {
    /// How many envelopes were appended and never taken in.
    fn lost(&self) -> usize {
        self.waiting.values().map(VecDeque::len).sum()
    }
}

/// `client/a` and `client/b` ask, `server/` answers, and every answer goes to `client/`, the
/// session the server's `#client` names: two streams into the server, one out of it.
fn sessions(seed: u64) -> World {
    let mut world = World::new(seed);
    for key in ["a", "b", ""] {
        world.add_session("client", key, Client::new(), router("client", &["server"]));
    }
    world.add_session("server", "", Server::new(), router("server", &["client"]));
    world
}

/// The same ask, twelve times from each of the two asking sessions, five milliseconds apart.
fn ask_from_both(world: &mut World) {
    for _ in 0..12 {
        world.raise("client/a", "ask", "");
        world.raise("client/b", "ask", "");
        world.advance_ms(5);
    }
}

/// docs/adr/0182, D2 and D3: a ping crosses the store, from the write that keeps the asking
/// session to the answering session, and the pong comes back the same way, with no link between
/// the two; each waits the store's delay of 1 ms and no more. Red if the world does not keep a
/// checkpointing session's checkpoint (the ping stays held, `(1, 0, 0)`), carries it over the
/// network (there is no link to carry it), or waits otherwise.
#[test]
fn a_ping_crosses_the_store_with_no_link_and_its_pong_comes_back() {
    let mut world = World::new(1);
    world.keep_record();
    let client = world.add_session("client", "", Client::new(), router("client", &["server"]));
    let server = world.add_session("server", "", Server::new(), router("server", &["client"]));
    assert_eq!((client.as_str(), server.as_str()), ("client/", "server/"));
    world.raise("client/", "ask", "");

    assert_eq!(world.run_until_quiet(10_000), Outcome::Quiet);

    let client = world.actor::<Client>("client/").policy();
    assert_eq!((client.asked(), client.heard()), (1, 1));
    assert_eq!(world.actor::<Server>("server/").policy().served(), 1);
    assert_eq!(world.now_ms(), 2);
    assert_eq!(world.queued(), 0);
    let fates: Vec<(String, String, Fate)> = world
        .trace()
        .into_iter()
        .map(|line| (line.from, line.to, line.fate))
        .collect();
    assert_eq!(
        fates,
        [
            ("client/", "server/", Fate::Queued { due_ms: 1 }),
            ("client/", "server/", Fate::Taken),
            ("server/", "client/", Fate::Queued { due_ms: 2 }),
            ("server/", "client/", Fate::Taken),
        ]
        .map(|(from, to, fate)| (from.to_string(), to.to_string(), fate))
    );
    assert!(world.host_errors().is_empty(), "{:?}", world.host_errors());
}

/// The promise of the binding (docs/formal/ReceiptService.tla, docs/formal/OrderService.tla
/// durable): whatever the seed draws, every envelope appended is taken in once, and each stream
/// in the order it was sent, though the jitter would take a later envelope in before an earlier
/// one. And what the seed draws is when each is taken in: for some seed the server takes the two
/// streams in in an order other than the one they were appended in, and not every seed takes
/// them in in one order. Red if a queue takes an envelope in twice or out of its stream's order,
/// loses one, or the world draws no delay.
#[test]
fn every_envelope_two_sessions_send_is_taken_in_once_and_in_the_order_each_sent_it() {
    let mut orders = BTreeSet::new();
    let mut reordered = 0;
    for seed in 0..16 {
        let mut world = sessions(seed);
        world.store_delay(1, 40);
        world.keep_record();
        let promise = world.watch(Promise::default());
        ask_from_both(&mut world);

        assert_eq!(world.run_until_quiet(60_000), Outcome::Quiet, "seed {seed}");

        let promise = promise.lock();
        assert!(
            promise.broken.is_empty(),
            "seed {seed}: {:?}",
            promise.broken
        );
        assert_eq!(
            promise.lost(),
            0,
            "seed {seed}: appended and never taken in"
        );
        assert_eq!(promise.taken, 48, "seed {seed}: 24 pings and 24 pongs");
        drop(promise);
        assert_eq!(world.queued(), 0, "seed {seed}");
        for key in ["client/a", "client/b"] {
            let asking = world.actor::<Client>(key).policy();
            assert_eq!(
                (asking.asked(), asking.heard()),
                (12, 0),
                "seed {seed}: {key}"
            );
        }
        assert_eq!(
            world.actor::<Client>("client/").policy().heard(),
            24,
            "seed {seed}"
        );
        assert_eq!(
            world.actor::<Server>("server/").policy().served(),
            24,
            "seed {seed}"
        );
        assert!(world.host_errors().is_empty(), "seed {seed}");

        let into_server = |wanted: fn(&Fate) -> bool| -> Vec<String> {
            world
                .trace()
                .into_iter()
                .filter(|line| line.to == "server/" && wanted(&line.fate))
                .map(|line| line.from)
                .collect()
        };
        let appended = into_server(|fate| matches!(fate, Fate::Queued { .. }));
        let taken = into_server(|fate| *fate == Fate::Taken);
        if taken != appended {
            reordered += 1;
        }
        orders.insert(taken);
    }
    assert!(
        reordered > 0,
        "no seed took the streams in out of the order they were appended"
    );
    assert!(
        orders.len() > 1,
        "every seed took the streams in in one order"
    );
}

/// A run over the store is a function of its seed: two worlds built alike, driven alike, leave
/// the same record down to the bytes and the moments. Red if a draw of the store is not the
/// seed's.
#[test]
fn the_same_seed_takes_the_same_envelopes_in_at_the_same_moments() {
    fn run(seed: u64) -> Vec<Traced> {
        let mut world = sessions(seed);
        world.store_delay(2, 30);
        world.keep_record();
        ask_from_both(&mut world);
        assert_eq!(world.run_until_quiet(60_000), Outcome::Quiet);
        world.trace()
    }
    assert_eq!(run(5), run(5));
    assert_ne!(run(5), run(6));
}

/// docs/adr/0182, D4: what a machine sends over the store is sent by one session of its pool, so
/// a machine the world holds under a name that is no session's is told that what it sent there
/// is lost, and nothing is taken in. Red if the world appends it as from some session, or loses
/// it and says nothing.
#[test]
fn a_machine_not_added_as_a_session_is_told_what_it_sent_over_the_store_is_lost() {
    let mut world = World::new(1);
    world.add("client", Client::new(), router("client", &["server"]));
    world.add_session("server", "", Server::new(), router("server", &["client"]));
    world.raise("client", "ask", "");

    assert_eq!(world.run_until_quiet(10_000), Outcome::Quiet);

    assert_eq!(world.actor::<Server>("server/").policy().served(), 0);
    assert_eq!(world.queued(), 0);
    let errors = world.host_errors();
    assert!(
        errors
            .iter()
            .any(|error| error.starts_with("client: ") && error.contains("no session of a pool")),
        "{errors:?}"
    );
}
