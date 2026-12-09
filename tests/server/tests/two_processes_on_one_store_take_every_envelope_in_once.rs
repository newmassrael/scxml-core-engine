// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two server processes serve the orders and the stock from one store, and every envelope between
//! the two machines is taken in once, whichever process holds the session it is for
//! (docs/adr/0182, D1 and D3; docs/adr/0107, D6).
//!
//! A client places orders with both servers. Each server's reader of a queue hands a row to the
//! session its key names when the server holds the key, and leaves it to the other when the other
//! does. Then the server that holds an item stalls past its lease (it serves nothing and renews no
//! lease) while orders of that item are placed with the other: their reserves wait in the queue
//! while the lease is held elsewhere, and once it ran out the other server takes the item over
//! and takes them in. The stalled server, serving again, is placed an order of the item too,
//! which its pool may first hand to the item it still holds in memory: the store refuses that
//! write by its fence, and with it the answer it would append. The store, read when both stopped,
//! holds every order ended as its client was told, every reserve and release taken in once, and
//! both queues empty.

use std::path::Path;
use std::time::{Duration, Instant};

use sce_rust_session_store::{Queue, QueueStore, SqliteStore};
use sce_server_suite::desk::Desk;
use sce_server_suite::draw::{seed_for, Draw};
use sce_server_suite::protocol::{Build, ServerOptions};
use sce_server_suite::saga;
use sce_server_suite::scratch::Scratch;

/// How long a lease lasts unless it is renewed.
const LEASE_TTL_MS: u64 = 1_500;

/// How long the server that holds the item stalls: well past its lease, so that the other takes
/// the item over before the stall ends.
const STALL_MS: u64 = 4_000;

/// How long the client waits for any one thing it expects.
const PATIENCE: Duration = Duration::from_secs(60);

/// The two servers' lease owners.
const OWNERS: [&str; 2] = ["a", "b"];

/// How many orders the client places with both servers before the stall.
const ORDERS: usize = 24;

/// The item the stall is about: no order before it names it, so its first reserve decides which
/// server holds it.
const CONTESTED: &str = "i3";

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn two_processes_on_one_store_take_every_envelope_in_once() {
    let seed = seed_for("two_processes_on_one_store_take_every_envelope_in_once");
    let scratch = Scratch::new("saga-two");
    let store = SqliteStore::open(scratch.store()).expect("the store both servers keep");
    let options: Vec<ServerOptions> = OWNERS
        .iter()
        .map(|owner| ServerOptions {
            store: scratch.store(),
            owner: owner.to_string(),
            // Longer than the run: a session stays in memory, and its lease is renewed, until its
            // server stalls.
            idle_ms: 600_000,
            lease_ttl_ms: LEASE_TTL_MS,
            renew_every_ms: 500,
            halt: None,
            durable: None,
            build: Build::Saga,
        })
        .collect();
    let mut desk = Desk::start(server(), &options, seed).unwrap_or_else(|why| panic!("{why}"));
    let settled_all = |desk: &Desk| desk.all_answered() && desk.all_settled();

    // Orders of the other items, with both servers at random: their readers race for each item.
    let mut draw = Draw::new(seed);
    let others = &saga::ITEMS[..saga::ITEMS.len() - 1];
    for n in 0..ORDERS {
        let count = draw.between(1, 2);
        let mut items: Vec<String> = Vec::new();
        while (items.len() as u64) < count {
            let item = draw.pick(others).to_string();
            if !items.contains(&item) {
                items.push(item);
            }
        }
        let to = usize::from(draw.chance(50));
        desk.place(to, &format!("o{n}"), &items);
        desk.pump(Duration::from_millis(20));
    }
    desk.await_that("every order answered and settled", PATIENCE, settled_all)
        .unwrap_or_else(|why| panic!("{why}"));

    // The contested item's first reserve: whichever server's reader took it in holds the item.
    desk.place(0, "h0", &[CONTESTED.to_string()]);
    desk.await_that(
        "the first order of the contested item settled",
        PATIENCE,
        settled_all,
    )
    .unwrap_or_else(|why| panic!("{why}"));
    let holder = desk
        .writes()
        .iter()
        .find(|(_, key)| key == CONTESTED)
        .map(|(server, _)| *server)
        .unwrap_or_else(|| panic!("no server wrote the item {CONTESTED}; {}", desk.summary()));
    let other = 1 - holder;

    desk.stall(holder, STALL_MS);
    let resumes = Instant::now() + Duration::from_millis(STALL_MS + 300);
    for n in 1..=3 {
        desk.place(other, &format!("h{n}"), &[CONTESTED.to_string()]);
    }
    // The holder renewed its lease at most half a second before it stalled, so the lease is its
    // for a second more: the reserves wait in the queue meanwhile.
    let to_stock = Queue {
        sender: saga::ORDERS,
        receiver: saga::STOCK,
    };
    desk.await_that(
        "a reserve of the contested item waiting in the queue",
        Duration::from_millis(LEASE_TTL_MS / 2),
        |_| store.queue_depth(to_stock).is_ok_and(|depth| depth > 0),
    )
    .unwrap_or_else(|why| panic!("{why}"));
    desk.await_that(
        "the orders of the contested item placed with the other server settled",
        PATIENCE,
        settled_all,
    )
    .unwrap_or_else(|why| panic!("{why}"));
    assert!(
        desk.writes()
            .iter()
            .any(|(server, key)| *server == other && key == CONTESTED),
        "the server {} never wrote the item {CONTESTED}, so it was never taken over; {}",
        OWNERS[other],
        desk.summary()
    );

    // The stalled server serves again, and is placed an order of the item.
    desk.pump(resumes.saturating_duration_since(Instant::now()));
    desk.place(holder, "h4", &[CONTESTED.to_string()]);
    desk.await_that(
        "everything answered, settled and taken in",
        PATIENCE,
        |desk| settled_all(desk) && saga::queues_empty(&store),
    )
    .unwrap_or_else(|why| panic!("{why}"));
    desk.stop();
    let summary = desk.summary();
    eprintln!("two processes: {summary}");

    for placed in desk.placed() {
        assert!(
            placed.differing.is_empty(),
            "the order {} was answered again with another reply; {summary}",
            placed.key
        );
    }
    let settled = desk
        .settled()
        .unwrap_or_else(|why| panic!("{why}; {summary}"));
    let tally = saga::audit(&store, &desk.orders(), &settled)
        .unwrap_or_else(|why| panic!("{why}; {summary}"));
    assert!(
        tally.confirmed > 0 && tally.refused > 0,
        "the run confirmed {} and refused {} orders, so it never asked both of the store; \
         {summary}",
        tally.confirmed,
        tally.refused
    );
    let held: Vec<&String> = settled
        .iter()
        .filter(|(key, _)| key.starts_with('h'))
        .map(|(key, _)| key)
        .collect();
    assert!(
        settled
            .iter()
            .filter(|(key, _)| key.starts_with('h'))
            .all(|(_, outcome)| *outcome == saga::Outcome::Confirmed),
        "an order of the contested item, which has a unit for each of {held:?}, was not \
         confirmed; {summary}"
    );
    eprintln!("two processes: {tally:?}, fenced {:?}", desk.refused());
}
