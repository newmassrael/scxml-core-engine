// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A cursor the source no longer serves reads the whole state again (docs/adr/0243, D2).
//!
//! Sessions pull a source that compacts the log of a key after two pulls of it, so the cursor a
//! session holds after its second page is no longer served: the pull answers `cursor_expired`,
//! the session's cursor goes back to empty, and its next pull reads the whole state, the last
//! change of each item, in the next epoch. The stream then holds the two pages the session read
//! and the whole state, each change once, and none of the changes the compaction took away; the
//! cursor each session keeps is past the whole log in the next epoch.

use std::path::Path;
use std::time::Duration;

use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::SqliteStore;
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::ledger::key_data;
use sce_server_suite::protocol::{Build, ServerOptions};
use sce_server_suite::pulling::{
    cursor_at, is_entry_of, log_of, read_cursor_of, read_stream, whole_state, CHANGES,
    COMPACT_AFTER, PAGE, PULL, PULLER,
};
use sce_server_suite::scratch::Scratch;

/// How many sessions pull.
const SESSIONS: u64 = 3;

/// How many pulls the client asks of each session: the pages before the compaction, the one the
/// source no longer serves, the whole state, and two more.
const PULLS_PER_SESSION: u64 = COMPACT_AFTER + 4;

fn server() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sce-suite-server"))
}

#[test]
fn a_cursor_the_source_no_longer_serves_reads_the_whole_state_again() {
    let name = "a_cursor_the_source_no_longer_serves_reads_the_whole_state_again";
    let scratch = Scratch::new("compacted");
    let options = ServerOptions {
        store: scratch.store(),
        owner: "server".to_string(),
        idle_ms: 300,
        lease_ttl_ms: 600_000,
        renew_every_ms: 300_000,
        halt: None,
        durable: None,
        build: Build::PullingCompacting,
    };
    let mut campaign = Campaign::new(server(), options, seed_for(name));
    for pull in 0..PULLS_PER_SESSION {
        for session in 0..SESSIONS {
            let key = format!("k{session}");
            let tag = format!("{key}.p{pull}");
            campaign.ask_of(PULL, &key, &tag, &key_data(&key));
        }
    }
    // One life, never killed: the source is the server process's, and a source does not take
    // back its compaction.
    let plan = Plan {
        kills: 0,
        life_ms: (200, 1_500),
        halt_reach: 40,
        pace: 2,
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
    let expired = campaign
        .asked()
        .iter()
        .filter(|asked| {
            asked.answers.first().is_some_and(|answer| {
                json::parse(&answer.data)
                    .ok()
                    .and_then(|data| data.member("outcome").cloned())
                    == Some(Value::Text("cursor_expired".to_string()))
            })
        })
        .count();
    assert_eq!(
        expired,
        usize::try_from(SESSIONS).unwrap_or(usize::MAX),
        "each session's cursor expires once; {summary}"
    );

    let file = SqliteStore::open(scratch.store()).expect("the store the server kept");
    let sessions = file.of_machine(PULLER);
    let stream = read_stream(&file).unwrap_or_else(|error| panic!("{error}; {summary}"));
    let read_before = usize::try_from(COMPACT_AFTER).unwrap_or(usize::MAX) * PAGE;
    for session in 0..SESSIONS {
        let key = format!("k{session}");
        assert_eq!(
            read_cursor_of(&sessions, &key).unwrap_or_else(|error| panic!("{error}; {summary}")),
            Some(cursor_at(1, CHANGES)),
            "the cursor {key} keeps is not past the whole state; {summary}"
        );
        let log = log_of(&key);
        let held: Vec<_> = log[..read_before]
            .iter()
            .chain(whole_state(&log).iter())
            .cloned()
            .collect();
        let prefix = format!("{key}.");
        let kept: Vec<_> = stream
            .iter()
            .filter(|kept| kept.origin.starts_with(&prefix))
            .collect();
        assert_eq!(
            kept.len(),
            held.len(),
            "the stream holds {kept:?} of {key}, and the pages read and the whole state are \
             {held:?}; {summary}"
        );
        for (kept, change) in kept.iter().zip(&held) {
            assert!(
                is_entry_of(kept, change),
                "the entry {kept:?} is not of the change {change:?}; {summary}"
            );
        }
    }
}
