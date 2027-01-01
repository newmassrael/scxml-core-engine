// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server killed at the writes of runs that take, keep and hand on photos keeps every blob that
//! something it kept names, and no other (docs/adr/0153, D4).
//!
//! An instance uploads photos and asks albums to keep them, let go of them, publish them, say them
//! into their journal and send them on (tests/server/deployments/album), while its server is killed
//! with `SIGKILL` at points of load, checkpoint, the instance's acknowledgement and a reader's mark
//! ([`protocol::QUEUED`]) and started again on the same store. A grant is written by the write that
//! keeps what names its blob, so whatever the kills cut, the grants of the store, read once the last
//! server stopped and the instance let go of what it had, are those its checkpoints, its journal and
//! its outbox work out to, and every other blob is deleted.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use sce_rust_session_store::blob::{Holder, HolderKind};
use sce_server_suite::album::{
    act_data, door_in, held_by, look_data, name_of, Named, Photos, ACT, ALBUMS, FRAMES, LOOK,
    PHONE, REMINDED,
};
use sce_server_suite::campaign::{Campaign, Plan};
use sce_server_suite::clock::wall_ms;
use sce_server_suite::draw::seed_for;
use sce_server_suite::process::{Program, ServerOptions};
use sce_server_suite::protocol;
use sce_server_suite::scratch::Scratch;
use sce_server_suite::sealed;
use sce_server_suite::wire::Seen;
use sce_server_suite::{count_from, KILLS_VARIABLE};

/// The server killed (tests/server/deployments/album).
const SERVER: Program = sce_server_suite::program!(album);

/// The albums that stay, those that are closed, the frames, and how often each act is asked.
const STAYING: usize = 5;
const CLOSED: usize = 3;
const FRAMES_ASKED: usize = 3;
const ROUNDS: usize = 8;
/// What a round asks of an album that stays; `look` is a request of its own.
const ACTS: [&str; 7] = ["keep", "hang", "note", "remind", "lend", "show", "look"];

/// How many times the server is killed, unless the environment says otherwise.
const KILLS: u64 = 8;

/// How long the instance has what it uploaded or was told of: past the end of the campaign.
const GRANT_MS: u64 = 3_600_000;

/// Red if a grant is written beside the checkpoint that names its blob and not by its write, if one
/// outlives what named it, or if a blob somebody holds is deleted or one nobody holds is kept.
#[test]
fn a_killed_server_keeps_every_referenced_blob_and_no_other() {
    let name = "a_killed_server_keeps_every_referenced_blob_and_no_other";
    let seed = seed_for(name);
    let scratch = Scratch::new("photos-killed");
    let options = ServerOptions {
        speaker: PHONE,
        members: vec![sealed::wrapped_in(&scratch), door_in(&scratch)],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let mut campaign = Campaign::new(options, seed);
    campaign.durable(4, (150, 900), 10);
    campaign.halts_from(&protocol::QUEUED);
    campaign.expect_notices(&[REMINDED]);

    // Every photo is uploaded before the first server starts: an upload is the instance's own, and
    // is no part of what is killed.
    let photos = Photos::open(&scratch.store()).unwrap_or_else(|error| panic!("{error}"));
    let phone = name_of(PHONE);
    let mut uploaded: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut photo = || {
        let bytes = format!("photo {}", uploaded.len()).into_bytes();
        let photo = photos.upload(&phone, &bytes, GRANT_MS, wall_ms());
        let named = Named::of(&photo).expect("a reference");
        uploaded.insert(named.sha256, bytes);
        photo
    };
    let staying: Vec<String> = (0..STAYING).map(|n| format!("a{n}")).collect();
    let closed: Vec<String> = (0..CLOSED).map(|n| format!("c{n}")).collect();
    let frames: Vec<String> = (0..FRAMES_ASKED).map(|n| format!("f{n}")).collect();
    let mut reminders = 0;
    for round in 0..ROUNDS {
        for (n, album) in staying.iter().enumerate() {
            let act = ACTS[(round + n) % ACTS.len()];
            let frame = campaign.draw().pick(&frames).clone();
            let tag = format!("{album} {round} {act}");
            if act == "look" {
                campaign.ask_of(LOOK, album, &tag, &look_data(album, &photo()));
            } else {
                let data = act_data(album, act, Some(&photo()), &frame, "");
                campaign.ask_of(ACT, album, &tag, &data);
            }
            reminders += usize::from(act == "remind");
        }
    }
    for album in &closed {
        for act in ["show", "note", "close"] {
            let data = act_data(album, act, Some(&photo()), &frames[0], "");
            campaign.ask_of(ACT, album, act, &data);
        }
    }
    // One album lets go of what it kept last.
    campaign.ask_of(ACT, "a0", "drop", &act_data("a0", "drop", None, "", ""));

    let kills = count_from(KILLS_VARIABLE, KILLS);
    let plan = Plan {
        kills,
        life_ms: (200, 1_500),
        halt_reach: 20,
        pace: 1,
        retry_answered_percent: 30,
        patience: Duration::from_secs(120),
    };
    let albums: Vec<String> = staying.iter().chain(&closed).cloned().collect();
    // The last life runs until nothing is on its way, which is looked at now and then: a reading
    // opens every album.
    let looked = Cell::new(Instant::now());
    let finished = |campaign: &Campaign| {
        if !campaign.all_answered()
            || reminded(campaign.notices()).len() < reminders
            || looked.get().elapsed() < Duration::from_millis(250)
        {
            return false;
        }
        looked.set(Instant::now());
        photos.at_rest(&albums)
    };
    if let Err(error) = campaign.run(&plan, finished) {
        panic!("{error}; {}", campaign.summary());
    }
    let summary = campaign.summary();
    eprintln!("{name}: {summary}");
    assert_eq!(campaign.kills(), kills, "{summary}");
    for asked in campaign.asked() {
        assert!(
            !asked.answers.is_empty(),
            "{} of {} was never answered; {summary}",
            asked.tag,
            asked.key
        );
    }

    // What the instance was told of it reads, by the handle it was told.
    let of_phone = Holder {
        kind: HolderKind::Client,
        id: &phone,
    };
    let reminded = reminded(campaign.notices());
    assert_eq!(reminded.len(), reminders, "{summary}");
    let answers = campaign.asked().iter().flat_map(|asked| &asked.answers);
    let told: BTreeSet<Named> = answers
        .filter_map(|answer| Named::in_data(&answer.data))
        .chain(reminded)
        .collect();
    for named in told {
        let read = photos.read(of_phone, &named.handle, wall_ms());
        let read = read.unwrap_or_else(|error| panic!("{named:?}: {error}; {summary}"));
        assert_eq!(read, uploaded[&named.sha256], "{summary}");
    }

    photos.let_go(&phone);
    photos.sweep(wall_ms());
    let held = photos.held();
    let expected = photos
        .named(&albums, &frames, &phone)
        .unwrap_or_else(|error| panic!("{error}; {summary}"));
    assert_eq!(held, expected, "{summary}");
    assert_eq!(
        photos.count(),
        held.len(),
        "a blob is kept that nobody holds; {summary}"
    );
    for (machine, keys) in [(ALBUMS, &albums), (FRAMES, &frames)] {
        for key in keys {
            let Some(state) = photos.state(machine, key) else {
                continue;
            };
            let session = Holder {
                kind: HolderKind::Session,
                id: &state.session_id,
            };
            for named in held_by(&state).into_values().flatten() {
                let read = photos.read(session, &named.handle, wall_ms());
                let read = read.unwrap_or_else(|error| {
                    panic!("{machine} {key} reads {named:?}: {error}; {summary}")
                });
                assert_eq!(read, uploaded[&named.sha256], "{summary}");
            }
        }
    }

    // What the run asked the store for.
    let kinds: BTreeSet<HolderKind> = held.values().flatten().map(|(kind, _)| *kind).collect();
    for kind in [
        HolderKind::Session,
        HolderKind::JournalEntry,
        HolderKind::ChangelogRow,
    ] {
        assert!(kinds.contains(&kind), "no {kind:?} holds one; {summary}");
    }
    assert!(held.len() < uploaded.len(), "nothing was let go; {summary}");
    eprintln!(
        "{name}: {} photos uploaded, {} held by {kinds:?}",
        uploaded.len(),
        held.len()
    );
}

/// The photos the reminders `notices` name, one reminder told twice counted once.
fn reminded(notices: &[Seen]) -> BTreeSet<Named> {
    notices
        .iter()
        .filter_map(|notice| Named::in_data(&notice.data))
        .collect()
}
