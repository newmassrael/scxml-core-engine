// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One machine that accepts an open machine, is bound over the store and keeps a journal is served
//! from one sealed store, with no value published, and what it does is one write in all of them,
//! whatever kills its server (docs/adr/0107, D3; docs/adr/0113, 0114 and 0182).
//!
//! An instance no deployment lists places orders while its server is killed with `SIGKILL` at points
//! of load, checkpoint, the instance's acknowledgement and a reader's mark
//! ([`protocol::QUEUED`]) and started again on the same store, and while its road loses answers and
//! has it go away. Each order is answered at once, asks an item of the stock for a unit over the
//! store, and, once the stock answered, says how it ended into its journal and sends it to its
//! instance. A write that kept one of these and not another would leave the four places an order is
//! in apart, and [`joined::audit`] holds them to each other.
//!
//! The deployment lists no value, which its server is started without and asked for by nothing.

use std::cell::Cell;
use std::time::{Duration, Instant};

use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::joined::{self, HOLD, INSTANCE};
use sce_server_suite::process::{Program, ServerOptions};
use sce_server_suite::protocol;
use sce_server_suite::saga::{self, ITEMS, SETTLED, UNITS};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::sealed::{self, SealedFile};
use sce_server_suite::{count_from, KILLS_VARIABLE};

/// The server killed (tests/server/deployments/joined).
const SERVER: Program = sce_server_suite::program!(joined);

/// How many orders the instance places: twice as many of each item as it holds units.
const ORDERS: usize = 2 * UNITS * ITEMS.len();

/// How many times the server is killed, unless the environment says otherwise.
const KILLS: u64 = 8;

/// Red if the server is refused for a part the others stand beside, or for the values it does not
/// publish; if an order is held, told or said twice or not at all; or if one of them is kept
/// without the others.
#[test]
fn a_machine_of_every_part_is_served_from_one_sealed_store() {
    let name = "a_machine_of_every_part_is_served_from_one_sealed_store";
    assert!(SERVER.declared.sealed, "the store of the deployment");
    let seed = seed_for(name);
    let scratch = Scratch::new("joined-killed");
    let options = ServerOptions {
        speaker: INSTANCE,
        members: vec![sealed::wrapped_in(&scratch)],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let mut campaign = Campaign::new(options, seed);
    campaign.durable(4, (150, 900), 10);
    campaign.halts_from(&protocol::QUEUED);
    campaign.expect_notices(&[SETTLED]);
    let placed: Vec<(String, String)> = (0..ORDERS)
        .map(|n| (format!("o{n}"), ITEMS[n % ITEMS.len()].to_string()))
        .collect();
    for (order, item) in &placed {
        campaign.ask_of(HOLD, order, order, &joined::hold_data(order, item));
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
    // The last life runs until the store holds every order ended, which is looked at now and then:
    // a reading opens the store.
    let looked = Cell::new(Instant::now());
    let finished = |campaign: &Campaign| {
        if !campaign.all_answered() || looked.get().elapsed() < Duration::from_millis(250) {
            return false;
        }
        looked.set(Instant::now());
        saga::settled(campaign.notices()).is_ok_and(|settled| {
            settled.len() == ORDERS
                && SealedFile::open(&scratch.store())
                    .and_then(|store| joined::audit(&store, &placed, &settled))
                    .is_ok()
        })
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
            first.data.contains(r#""placed":1"#),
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
        "the server sent what the instance never asked for: {:?}; {summary}",
        campaign.strays()
    );
    let settled =
        saga::settled(campaign.notices()).unwrap_or_else(|error| panic!("{error}; {summary}"));
    let confirmed = SealedFile::open(&scratch.store())
        .and_then(|store| joined::audit(&store, &placed, &settled))
        .unwrap_or_else(|error| panic!("{error}; {summary}"));
    assert_eq!(
        confirmed,
        ORDERS / 2,
        "each item holds all its units; {summary}"
    );
    let (lost, absences, _) = campaign.durable_counts();
    assert!(
        lost > 0 && absences > 0,
        "the instance lost {lost} answers and went away {absences} times; {summary}"
    );
    eprintln!(
        "{name}: {ORDERS} orders, {confirmed} confirmed, halts {:?}",
        campaign.halts()
    );
}
