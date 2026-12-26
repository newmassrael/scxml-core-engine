// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A deployment and another system are kept in step both ways (docs/adr/0243, D7, and step 7 of its
//! order of work; tests/server/deployments/outside).
//!
//! A client places orders. Each becomes an item of a tracker, another system reached over HTTP
//! under a credential, and what the tracker's own people do to the items and beside them is read
//! back into a stream a read model follows. The server is killed with `SIGKILL` at points of load,
//! checkpoint and delivery and wherever it is on the clock, and started again on its sealed store,
//! while the tracker is busy, drops requests and loses answers it owes.
//!
//! At the end the tracker holds one item for each order, the stream holds each change of the
//! tracker's log once and in its order, and the read model equals the tracker's state. No request
//! of the server went out without its token, and nothing it left on the disk or said holds that
//! token in the clear.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use sce_rust_crypto::secret_file;
use sce_rust_session_store::KeptIdentity;
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::draw::seed_for;
use sce_server_suite::outside::{
    place_data, seam_values, Board, Change, Item, Kept, TrackerServer, CREDENTIAL, ORDER_OUT,
    PLACE, SEAM,
};
use sce_server_suite::process::{Program, ServerOptions};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::{count_from, KILLS_VARIABLE};

const SERVER: Program = sce_server_suite::program!(outside);

/// How many orders the client places.
const PLACED: usize = 24;

/// How many times the server is killed, unless the environment says otherwise.
const KILLS: u64 = 12;

/// How long the last life may take to bring both sides in step.
const PATIENCE: Duration = Duration::from_secs(180);

/// What the tracker takes a request with, a text no other part of a run holds.
const TOKEN: &str = "swordfish-of-the-tracker";
/// The file that holds it, which the configuration names.
const TOKEN_FILE: &str = "tracker.token";

/// The key the server's keys are wrapped under.
const WRAPPING: [u8; 32] = [0x4b; 32];

/// The configuration of the server in `scratch`, the secrets it names written beside it.
fn configured(scratch: &Scratch) -> ServerOptions {
    for (name, contents) in [
        ("wrapping.key", &WRAPPING[..]),
        (TOKEN_FILE, TOKEN.as_bytes()),
    ] {
        secret_file::create(&scratch.path().join(name), name, contents)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    ServerOptions {
        members: vec![
            (
                "key_encryption_key",
                r#"{"file": "wrapping.key"}"#.to_string(),
            ),
            (
                "credentials",
                format!(r#"{{"{CREDENTIAL}": {{"secret": {{"file": "{TOKEN_FILE}"}}}}}}"#),
            ),
        ],
        seams: vec![(SEAM, seam_values())],
        ..ServerOptions::new(SERVER, scratch.store())
    }
}

/// What the read model holds once both sides are in step: every order placed, the item the tracker
/// made for each, and every item as it stands.
fn in_step(titles: &BTreeMap<String, String>, items: &[Item]) -> Board {
    Board {
        orders: titles.clone(),
        carried: items
            .iter()
            .filter(|item| !item.order.is_empty())
            .map(|item| (item.order.clone(), item.item.clone()))
            .collect(),
        not_carried: Vec::new(),
        items: items
            .iter()
            .map(|item| (item.item.clone(), item.clone()))
            .collect(),
    }
}

/// Red if a kill loses an order or carries one out twice, if a change of the tracker is missed or
/// taken in twice, or if a call that ended leaves its request in the store, where one session that
/// never ends would leave one for every pull.
#[test]
fn an_outside_store_is_kept_in_step_both_ways() {
    let name = "an_outside_store_is_kept_in_step_both_ways";
    let seed = seed_for(name);
    let scratch = Scratch::new("outside");
    let tracker = TrackerServer::open(seed, TOKEN);
    let mut campaign = Campaign::new(configured(&scratch), seed);
    let titles: BTreeMap<String, String> = (0..PLACED)
        .map(|n| (format!("o{n:02}"), format!("the order {n}")))
        .collect();
    for (order, title) in &titles {
        campaign.ask_of(PLACE, order, order, &place_data(order, title));
    }

    let kills = count_from(KILLS_VARIABLE, KILLS);
    let plan = Plan {
        kills,
        life_ms: (300, 1_500),
        halt_reach: 40,
        pace: 1,
        retry_answered_percent: 30,
        patience: PATIENCE,
    };
    // The last life runs until the tracker settled and the read model equals its state, which is
    // looked at now and then: a reading opens the store.
    let looked = Cell::new(Instant::now());
    let finished = |campaign: &Campaign| {
        tracker.settle();
        if looked.get().elapsed() < Duration::from_millis(250) {
            return false;
        }
        looked.set(Instant::now());
        let settled = tracker.is_settled();
        let items = tracker.items();
        let board = in_step(&titles, &items);
        campaign.all_answered()
            && settled
            && board.carried.len() == titles.len()
            && Kept::open(&scratch.store(), WRAPPING)
                .and_then(|kept| kept.board())
                .is_ok_and(|kept| kept == board)
    };
    if let Err(error) = campaign.run(&plan, finished) {
        panic!("{error}; {}", campaign.summary());
    }
    let summary = campaign.summary();
    eprintln!("{name}: {summary}; the tracker: {:?}", tracker.tally());
    assert_eq!(campaign.kills(), kills, "{summary}");
    assert!(
        campaign.all_answered(),
        "an order was never answered; {summary}"
    );
    assert_eq!(tracker.wrongs(), Vec::<String>::new(), "{summary}");

    // Out: one item for each order, and one answer said back.
    let items = tracker.items();
    let made: Vec<(&str, &str)> = {
        let mut made: Vec<_> = items
            .iter()
            .filter(|item| !item.order.is_empty())
            .map(|item| (item.order.as_str(), item.title.as_str()))
            .collect();
        made.sort_unstable();
        made
    };
    let placed: Vec<(&str, &str)> = titles
        .iter()
        .map(|(order, title)| (order.as_str(), title.as_str()))
        .collect();
    assert_eq!(made, placed, "one item for each order; {summary}");
    let kept = Kept::open(&scratch.store(), WRAPPING).expect("the store the server kept");
    for item in items.iter().filter(|item| !item.order.is_empty()) {
        assert_eq!(
            kept.said_of(&item.order),
            Ok(vec![item.item.clone()]),
            "what came of {} is said once; {summary}",
            item.order
        );
    }

    // In: each change once, in the order of the tracker's log.
    let log: Vec<Change> = tracker.log();
    assert_eq!(kept.changes(), Ok(log.clone()), "{summary}");

    // The read model equals the tracker's state.
    assert_eq!(kept.board(), Ok(in_step(&titles, &items)), "{summary}");

    // What a call kept is let go of with its end: the pull the stop met alone may have one, and
    // the last entry each session carried out has its own until the session takes another.
    let requests = kept.requests().expect("the kept requests");
    let (facts, pulls): (Vec<&KeptIdentity>, Vec<&KeptIdentity>) = requests
        .iter()
        .partition(|identity| matches!(identity, KeptIdentity::Fact { .. }));
    assert!(pulls.len() <= 1, "{pulls:?}; {summary}");
    assert!(
        facts.len() <= titles.len()
            && facts.iter().all(|identity| {
                matches!(identity, KeptIdentity::Fact { machine, .. } if machine == ORDER_OUT)
            }),
        "{facts:?}; {summary}"
    );

    // The token is where the configuration says it is, and nowhere else.
    drop(kept);
    for error in campaign.errors() {
        assert!(!error.contains(TOKEN), "{error}");
    }
    for entry in std::fs::read_dir(scratch.path()).expect("the server's directory") {
        let path = entry.expect("an entry of it").path();
        if path.file_name().is_some_and(|name| name == TOKEN_FILE) {
            continue;
        }
        let bytes = std::fs::read(&path).expect("a file of it");
        assert!(
            !bytes
                .windows(TOKEN.len())
                .any(|window| window == TOKEN.as_bytes()),
            "{} holds the token in the clear",
            path.display()
        );
    }
    eprintln!(
        "{name}: {} orders, {} items, {} changes, each once on both sides",
        titles.len(),
        items.len(),
        log.len()
    );
}
