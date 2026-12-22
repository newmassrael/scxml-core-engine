// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A pulled entry holds from the source's time of change (docs/adr/0243, D4).
//!
//! A session pulls a source that shows its changes out of the order of the moments it made them,
//! as a source whose writers commit out of order does. Each entry of the observed stream holds
//! from the moment its change was made, the field its schema marks `sce:valid-time="from"`, and
//! not from the moment it was pulled or appended: the stream's order is the order the source
//! showed, and its valid times are the source's.

use std::path::Path;
use std::time::Duration;

use sce_rust_session_store::SqliteStore;
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::ledger::key_data;
use sce_server_suite::protocol::{Build, ServerOptions};
use sce_server_suite::pulling::{is_entry_of, log_of, read_stream, CHANGES, PAGE, PULL};
use sce_server_suite::scratch::Scratch;

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn a_pulled_entry_holds_from_the_sources_time_of_change() {
    let name = "a_pulled_entry_holds_from_the_sources_time_of_change";
    let scratch = Scratch::new("valid");
    let options = ServerOptions {
        store: scratch.store(),
        owner: "server".to_string(),
        idle_ms: 300,
        lease_ttl_ms: 600_000,
        renew_every_ms: 300_000,
        halt: None,
        durable: None,
        build: Build::Pulling,
    };
    let mut campaign = Campaign::new(server(), options, seed_for(name));
    let key = "k0";
    for pull in 0..CHANGES / PAGE {
        campaign.ask_of(PULL, key, &format!("{key}.p{pull}"), &key_data(key));
    }
    let plan = Plan {
        kills: 0,
        life_ms: (200, 1_500),
        halt_reach: 40,
        pace: 1,
        retry_answered_percent: 0,
        patience: Duration::from_secs(60),
    };
    if let Err(error) = campaign.run(&plan, |campaign| campaign.all_answered()) {
        panic!("{error}; {}", campaign.summary());
    }
    let summary = campaign.summary();
    assert!(
        campaign.all_answered(),
        "a request was never answered; {summary}"
    );

    let file = SqliteStore::open(scratch.store()).expect("the store the server kept");
    let stream = read_stream(&file).unwrap_or_else(|error| panic!("{error}; {summary}"));
    let log = log_of(key);
    assert_eq!(stream.len(), log.len(), "{stream:?}; {summary}");
    for (kept, change) in stream.iter().zip(&log) {
        assert!(
            is_entry_of(kept, change),
            "the entry {kept:?} does not hold from {}, when the source made {change:?}; {summary}",
            change.at_ms
        );
    }
    let valid: Vec<i64> = stream.iter().filter_map(|kept| kept.valid_ms).collect();
    assert!(
        valid.windows(2).any(|pair| pair[1] < pair[0]),
        "the stream's valid times {valid:?} follow its order, so the source's order was not \
         kept; {summary}"
    );
}
