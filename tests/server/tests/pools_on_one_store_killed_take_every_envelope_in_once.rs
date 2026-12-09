// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two pools of one server, bound to each other over its store, take every envelope in once and
//! lose none while the server is killed again and again (docs/adr/0182, D2 and D3).
//!
//! A client places orders, each of a few items drawn for the run, while its server is killed with
//! `SIGKILL` at points of load, checkpoint, delivery and a reader's mark ([`Stage::QUEUED`]) and
//! started again on the same store. Each order is answered at once, and is told how it ended by a
//! send of its own, later ([`saga::SETTLED`]): a command answered by a later send. The items run
//! out, so some orders are refused, and an order that reserved an item before its refusal
//! releases it: a compensation sent after a refusal. Every reserve, answer and release is appended
//! to its queue by the write that keeps the state that sent it, and taken in by a session that
//! keeps the queue's position with what it did. So whatever the kills cut, the store, read once
//! the last server stopped, holds each order ended as its client was told, each item having taken
//! in each reserve and release of it once, and both queues empty ([`saga::audit`]).

use std::path::Path;
use std::time::Duration;

use sce_rust_session_store::SqliteStore;
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::protocol::{Build, ServerOptions, Stage};
use sce_server_suite::saga::{self, ORDER, SETTLED};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::{count_from, KILLS_VARIABLE};

/// How many orders the client places.
const ORDERS: usize = 40;

/// The most items one order names.
const MOST_ITEMS: u64 = 3;

/// How many times the server is killed, unless the environment says otherwise.
const KILLS: u64 = 8;

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn pools_on_one_store_killed_take_every_envelope_in_once() {
    let name = "pools_on_one_store_killed_take_every_envelope_in_once";
    let seed = seed_for(name);
    let scratch = Scratch::new("saga-killed");
    // Made before the first server opens it, so that the client can read the queues' depths
    // while the servers run.
    let store = SqliteStore::open(scratch.store()).expect("the store the servers keep");
    let options = ServerOptions {
        store: scratch.store(),
        owner: "server".to_string(),
        idle_ms: 300,
        lease_ttl_ms: 600_000,
        renew_every_ms: 300_000,
        halt: None,
        durable: None,
        build: Build::Saga,
    };
    let mut campaign = Campaign::new(server(), options, seed);
    campaign.halts_from(&Stage::QUEUED);
    campaign.expect_notices(&[SETTLED]);
    let mut placed: Vec<(String, Vec<String>)> = Vec::new();
    for n in 0..ORDERS {
        let key = format!("o{n}");
        let count = campaign.draw().between(1, MOST_ITEMS);
        let mut items: Vec<String> = Vec::new();
        while (items.len() as u64) < count {
            let item = campaign.draw().pick(&saga::ITEMS).to_string();
            if !items.contains(&item) {
                items.push(item);
            }
        }
        campaign.ask_of(ORDER, &key, &key, &saga::order_data(&key, &items));
        placed.push((key, items));
    }

    let kills = count_from(KILLS_VARIABLE, KILLS);
    let plan = Plan {
        kills,
        life_ms: (200, 1_500),
        halt_reach: 30,
        pace: 1,
        retry_answered_percent: 30,
        patience: Duration::from_secs(120),
    };
    let finished = |campaign: &Campaign| {
        campaign.all_answered()
            && saga::settled(campaign.notices()).is_ok_and(|settled| settled.len() == ORDERS)
            && saga::queues_empty(&store)
    };
    if let Err(error) = campaign.run(&plan, finished) {
        panic!("{error}; {}", campaign.summary());
    }
    let summary = campaign.summary();
    eprintln!("{name}: {summary}");
    assert_eq!(campaign.kills(), kills, "{summary}");

    for asked in campaign.asked() {
        let Some(first) = asked.answers.first() else {
            panic!("the order {} was never answered; {summary}", asked.key);
        };
        assert!(
            first.data.contains(r#""accepted":true"#),
            "the order {} was answered {}; {summary}",
            asked.key,
            first.data
        );
        for copy in &asked.answers[1..] {
            assert_eq!(
                copy.bytes, first.bytes,
                "the order {} was answered {:?} and later {:?}; {summary}",
                asked.key, first.data, copy.data
            );
        }
    }
    assert!(
        campaign.strays().is_empty(),
        "the server sent what the client never asked for: {:?}; {summary}",
        campaign.strays()
    );
    let settled =
        saga::settled(campaign.notices()).unwrap_or_else(|error| panic!("{error}; {summary}"));
    let tally =
        saga::audit(&store, &placed, &settled).unwrap_or_else(|error| panic!("{error}; {summary}"));
    assert_eq!(
        tally.unsent, 0,
        "a reserve was refused at admit by a window wider than every order sent; {summary}"
    );
    assert!(
        tally.confirmed > 0 && tally.refused > 0 && tally.compensated > 0,
        "the run confirmed {}, refused {} and compensated {} orders, so it never asked the store \
         for one of the three; {summary}",
        tally.confirmed,
        tally.refused,
        tally.compensated
    );
    eprintln!(
        "{name}: {} orders, {tally:?}, halts {:?}",
        placed.len(),
        campaign.halts()
    );
}
