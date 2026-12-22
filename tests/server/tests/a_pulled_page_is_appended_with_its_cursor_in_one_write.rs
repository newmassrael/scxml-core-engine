// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A pulled page is appended with its cursor in one write (docs/adr/0243, D2 and D3).
//!
//! Sessions pull a scripted source into one observed stream, a page for each request the client
//! sends, while their server is killed with `SIGKILL` at points of load, checkpoint and delivery
//! and started again on the same store. The changes a run took in are appended by the write of the
//! checkpoint that keeps the cursor past them, so a kill leaves both or neither: a page whose
//! checkpoint was lost is pulled again from the cursor the last durable one kept, and a change
//! pulled twice is one entry, by the version the source stated or the one its record names. At the
//! end each session's cursor is past the whole log, and every change of the log is one entry of
//! the stream, in the order the source showed them; no entry is of a change past a cursor.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use sce_rust_session_store::SqliteStore;
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::ledger::key_data;
use sce_server_suite::protocol::{Build, ServerOptions};
use sce_server_suite::pulling::{
    cursor_at, is_entry_of, log_of, read_cursor_of, read_stream, CHANGES, PAGE, PULL, PULLER,
};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::{count_from, KILLS_VARIABLE};

/// How many sessions pull.
const SESSIONS: u64 = 8;

/// How many pulls the client asks of each session: two more than the log's pages.
const PULLS_PER_SESSION: usize = CHANGES / PAGE + 2;

/// How many times the server is killed, unless the environment says otherwise.
const KILLS: u64 = 10;

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn a_pulled_page_is_appended_with_its_cursor_in_one_write() {
    let name = "a_pulled_page_is_appended_with_its_cursor_in_one_write";
    let seed = seed_for(name);
    let scratch = Scratch::new("pulled");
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
    let mut campaign = Campaign::new(server(), options, seed);
    let mut order: Vec<(u64, usize)> = (0..SESSIONS)
        .flat_map(|session| (0..PULLS_PER_SESSION).map(move |pull| (session, pull)))
        .collect();
    for at in (1..order.len()).rev() {
        let other = usize::try_from(campaign.draw().below(at as u64 + 1)).unwrap_or(0);
        order.swap(at, other);
    }
    for (session, pull) in order {
        let key = format!("k{session}");
        let tag = format!("{key}.p{pull}");
        campaign.ask_of(PULL, &key, &tag, &key_data(&key));
    }

    let kills = count_from(KILLS_VARIABLE, KILLS);
    let plan = Plan {
        kills,
        life_ms: (200, 1_500),
        halt_reach: 40,
        pace: 2,
        retry_answered_percent: 30,
        patience: Duration::from_secs(120),
    };
    if let Err(error) = campaign.run(&plan, |campaign| campaign.all_answered()) {
        panic!("{error}; {}", campaign.summary());
    }
    let summary = campaign.summary();
    eprintln!("{name}: {summary}");
    assert_eq!(campaign.kills(), kills, "{summary}");
    assert!(
        campaign.all_answered(),
        "a request was never answered; {summary}"
    );

    let file = SqliteStore::open(scratch.store()).expect("the store the servers kept");
    let sessions = file.of_machine(PULLER);
    let stream = read_stream(&file).unwrap_or_else(|error| panic!("{error}; {summary}"));
    let keys: BTreeSet<String> = campaign
        .asked()
        .iter()
        .map(|asked| asked.key.clone())
        .collect();
    for key in &keys {
        let cursor =
            read_cursor_of(&sessions, key).unwrap_or_else(|error| panic!("{error}; {summary}"));
        assert_eq!(
            cursor,
            Some(cursor_at(0, CHANGES)),
            "the cursor {key} keeps is not past its whole log; {summary}"
        );
        let prefix = format!("{key}.");
        let kept: Vec<_> = stream
            .iter()
            .filter(|kept| kept.origin.starts_with(&prefix))
            .collect();
        let log = log_of(key);
        assert_eq!(
            kept.len(),
            log.len(),
            "the stream holds {} entries of {key}'s {} changes: {kept:?}; {summary}",
            kept.len(),
            log.len()
        );
        for (kept, change) in kept.iter().zip(&log) {
            assert!(
                is_entry_of(kept, change),
                "the entry {kept:?} is not of the change {change:?}; {summary}"
            );
        }
    }
    assert!(
        stream.iter().all(|kept| keys
            .iter()
            .any(|key| kept.origin.starts_with(&format!("{key}.")))),
        "the stream holds an entry of a key never asked of; {summary}"
    );
    eprintln!(
        "{name}: {} pulls, {} entries, each change once beside the cursor past it",
        campaign.asked().len(),
        stream.len()
    );
}
