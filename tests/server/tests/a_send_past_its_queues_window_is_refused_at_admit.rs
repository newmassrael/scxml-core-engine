// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A send past its queue's window is refused at admit, and a send is admitted again once the
//! reader passed what the queue held (docs/adr/0182, D6).
//!
//! The orders' queue to the stock holds one envelope not yet taken in ([`saga::NARROW`]). A client
//! places a burst of orders at once, each of one item: the first reserve is appended, and each
//! made before the stock's reader passed it finds the window full, is refused at admit and told to
//! its order as `error.communication`, which ends the order unsent. Nothing refused was appended,
//! so the store holds each order ended as its client was told and each item a reserve of exactly
//! the orders admitted. Once the reader passed what the queue held, an order placed alone is
//! admitted and confirmed.

use std::path::Path;
use std::time::Duration;

use sce_rust_session_store::SqliteStore;
use sce_server_suite::desk::Desk;
use sce_server_suite::draw::seed_for;
use sce_server_suite::protocol::{Build, ServerOptions};
use sce_server_suite::saga::{self, Outcome};
use sce_server_suite::scratch::Scratch;

/// How many orders the burst places: as many of each item as it has units less one, so that the
/// order placed after it finds a unit whatever was admitted.
const BURST: usize = (saga::UNITS - 1) * saga::ITEMS.len();

/// How long the client waits for any one thing it expects.
const PATIENCE: Duration = Duration::from_secs(60);

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn a_send_past_its_queues_window_is_refused_at_admit_until_the_reader_passes() {
    let seed =
        seed_for("a_send_past_its_queues_window_is_refused_at_admit_until_the_reader_passes");
    let scratch = Scratch::new("saga-window");
    let store = SqliteStore::open(scratch.store()).expect("the store the server keeps");
    let options = ServerOptions {
        store: scratch.store(),
        owner: "server".to_string(),
        idle_ms: 600_000,
        lease_ttl_ms: 600_000,
        renew_every_ms: 300_000,
        halt: None,
        durable: None,
        build: Build::NarrowSaga,
    };
    let mut desk = Desk::start(server(), &[options], seed).unwrap_or_else(|why| panic!("{why}"));
    for n in 0..BURST {
        let item = saga::ITEMS[n % saga::ITEMS.len()].to_string();
        desk.place(0, &format!("o{n}"), &[item]);
    }
    desk.await_that(
        "every order of the burst answered and settled",
        PATIENCE,
        |desk| desk.all_answered() && desk.all_settled(),
    )
    .unwrap_or_else(|why| panic!("{why}"));
    let burst = desk.settled().unwrap_or_else(|why| panic!("{why}"));
    let unsent = burst
        .values()
        .filter(|outcome| **outcome == Outcome::Unsent)
        .count();
    assert!(
        unsent > 0,
        "no reserve of a burst of {BURST} found a window of {} full; {}",
        saga::NARROW,
        desk.summary()
    );
    assert!(
        burst.values().any(|outcome| *outcome == Outcome::Confirmed),
        "no order of the burst was admitted; {}",
        desk.summary()
    );

    desk.await_that("both queues emptied", PATIENCE, |_| {
        saga::queues_empty(&store)
    })
    .unwrap_or_else(|why| panic!("{why}"));
    desk.place(0, "late", &[saga::ITEMS[0].to_string()]);
    desk.await_that("the order placed alone settled", PATIENCE, |desk| {
        desk.all_answered() && desk.all_settled()
    })
    .unwrap_or_else(|why| panic!("{why}"));
    desk.await_that("both queues emptied again", PATIENCE, |_| {
        saga::queues_empty(&store)
    })
    .unwrap_or_else(|why| panic!("{why}"));
    desk.stop();
    let summary = desk.summary();
    let settled = desk
        .settled()
        .unwrap_or_else(|why| panic!("{why}; {summary}"));
    assert_eq!(
        settled.get("late"),
        Some(&Outcome::Confirmed),
        "the reader passed what the queue held, and a send alone was still refused; {summary}"
    );
    for placed in desk.placed() {
        assert!(
            placed.differing.is_empty(),
            "the order {} was answered again with another reply; {summary}",
            placed.key
        );
    }
    let tally = saga::audit(&store, &desk.orders(), &settled)
        .unwrap_or_else(|why| panic!("{why}; {summary}"));
    assert_eq!(tally.unsent, unsent, "{summary}");
    assert_eq!(
        (tally.refused, tally.compensated),
        (0, 0),
        "no item ran out and no order named two; {summary}"
    );
    eprintln!("window: {BURST} placed at once, {tally:?}; {summary}");
}
