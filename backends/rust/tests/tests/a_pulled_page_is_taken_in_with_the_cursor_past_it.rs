// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A call of an operation that pulls (docs/adr/0243, D2) reads where it starts
//! the cursor its session keeps for the observed stream it names, and its
//! completion hands the engine the page its body wrote: each change becomes the
//! entry of that stream its record makes, held until the host takes it to
//! append with the state, and the cursor moves to `next` after `pulled`, to
//! empty after `cursor_expired`, and stays where it was after any other
//! outcome. A page its outcome does not admit is a breach of the contract, and
//! nothing of it is taken in.
//!
//! The machine under `src/integration/pulling_seam/` is generated from
//! `backends/rust/seam-conformance/documents/watcher.scxml` by the crate's
//! build script (tree `rust-integration`), beside the unit of the seam
//! `tracker` it calls. The body here answers what each case scripts, one page
//! a call, and records the cursor of each call it is handed; the runner holds
//! each call until the test runs it.
//!
//! Driven on `SceClock::Manual`: no case sleeps.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use sce_portable_bytes::{Inline, SceBytes, SceString};
use sce_rust_runtime::{
    seam_call_identity, Engine, HostInvokeRequest, SceClock, SeamCall, SeamCallCancel,
    SeamCallRunner,
};
use sce_rust_tests::integration::pulling_seam::item_changed::ItemChangedPayload;
use sce_rust_tests::integration::pulling_seam::item_removed::ItemRemovedPayload;
use sce_rust_tests::integration::pulling_seam::pull_outcome::PullOutcome;
use sce_rust_tests::integration::pulling_seam::pulled::PulledPayload;
use sce_rust_tests::integration::pulling_seam::tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerCaller, TrackerCalls, TrackerChangesChange,
    TrackerChangesEntry, TrackerChangesPage, TrackerWorld,
};
use sce_rust_tests::integration::pulling_seam::{
    WatcherActions, WatcherPolicy, WatcherSeams, WatcherState,
};

/// The session id the machine is made with.
const SESSION: &str = "watcher-root";

/// The incarnation the machine is made with, which the identity of its calls
/// names (docs/adr/0150, D6).
const INCARNATION: [u8; 16] = [0x5C; 16];

/// The observed stream the machine's call names.
const STREAM: &str = "tickets";

/// The other system, which the body reads nothing of here: it only makes the
/// handle of a call.
struct Source;

impl TrackerWorld for Source {
    type Call = Vec<u8>;

    fn call(&mut self, identity: &[u8]) -> Self::Call {
        identity.to_vec()
    }
}

/// What one call of `changes` answers: the changes it writes into its page,
/// and the record it answers.
type Answer = (Vec<TrackerChangesEntry>, PulledPayload<Inline>);

/// A body that answers each call with the next answer it is scripted with,
/// and records the cursor and the handle of each call it is handed.
#[derive(Default)]
struct Scripted {
    script: VecDeque<Answer>,
    cursors: Vec<Vec<u8>>,
    calls: Vec<Vec<u8>>,
}

impl Tracker<Source> for Scripted {
    fn changes(
        &mut self,
        _world: &mut Source,
        call: Vec<u8>,
        page: &mut TrackerChangesPage,
        cursor: &TrackerBytesJournalCursor,
        _most: u16,
    ) -> PulledPayload<Inline> {
        self.cursors.push(cursor.as_slice().to_vec());
        self.calls.push(call);
        let (entries, answer) = self
            .script
            .pop_front()
            .expect("the case scripts an answer for each call");
        for entry in entries {
            page.push(entry).expect("the script holds a page's worth");
        }
        answer
    }
}

/// The clock the checked caller times a call that does not wait by: a call
/// that waits is timed by the engine.
fn still() -> u64 {
    0
}

/// The machine's host: the checked caller of the seam over the scripted body.
struct Host {
    tracker: TrackerCaller<Scripted, Source, fn() -> u64>,
}

impl Host {
    fn scripted(script: Vec<Answer>) -> Self {
        let body = Scripted {
            script: script.into(),
            cursors: Vec::new(),
            calls: Vec::new(),
        };
        Self {
            tracker: TrackerCaller::new(body, Source, still as fn() -> u64),
        }
    }
}

impl WatcherSeams for Host {
    fn tracker(&mut self) -> &mut dyn TrackerCalls {
        &mut self.tracker
    }
}

impl WatcherActions for Host {}

type Policy = WatcherPolicy<Host>;

/// A runner that holds each call it is given until the test runs it.
#[derive(Clone, Default)]
struct Holding(Arc<Mutex<Vec<SeamCall>>>);

impl SeamCallRunner for Holding {
    fn start(&mut self, call: SeamCall) {
        self.0.lock().unwrap().push(call);
    }

    fn cancel(&mut self, _cancel: SeamCallCancel) {}
}

/// A machine whose body answers `script`, one answer a call, served by a
/// runner that holds each call.
fn watching(script: Vec<Answer>) -> (Engine<Policy>, Holding) {
    let runner = Holding::default();
    let mut engine = Engine::new(
        Policy::new_with_identity(SESSION, INCARNATION, Host::scripted(script))
            .expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
    let Ok(()) = engine.initialize();
    (engine, runner)
}

/// One pull: the machine is told `pull`, its call is run and its completion
/// taken in.
fn pull(engine: &mut Engine<Policy>, runner: &Holding) {
    engine.raise_external_by_name("pull", "");
    engine.tick();
    let call = {
        let mut held = runner.0.lock().unwrap();
        assert_eq!(held.len(), 1, "one call: {held:?}");
        held.remove(0)
    };
    assert!(call.run(), "the inbox takes the completion");
    engine.tick();
}

/// The cursor of each call the body was handed, in order.
fn handed(engine: &Engine<Policy>) -> Vec<Vec<u8>> {
    engine.policy().actions().tracker.body().cursors.clone()
}

/// The cursors the machine keeps.
fn cursors(engine: &Engine<Policy>) -> BTreeMap<String, Vec<u8>> {
    engine.cursors().clone()
}

/// The change of the item `origin` to the title `title`, made at `at`.
fn changed(origin: &str, title: &str, at: i64) -> TrackerChangesEntry {
    TrackerChangesEntry {
        origin: SceString::from_text(origin).expect("an origin within its bound"),
        version: SceBytes::new(),
        change: TrackerChangesChange::Changed(ItemChangedPayload {
            title: SceString::from_text(title).expect("a title within its bound"),
            at,
        }),
    }
}

/// The removal of the item `origin` at `at`, of the source's version
/// `version`.
fn removed(origin: &str, version: &[u8], at: i64) -> TrackerChangesEntry {
    TrackerChangesEntry {
        origin: SceString::from_text(origin).expect("an origin within its bound"),
        version: SceBytes::from_slice(version).expect("a version within its bound"),
        change: TrackerChangesChange::Removed(ItemRemovedPayload { at }),
    }
}

/// The record a call answers: `outcome`, the cursor `next` and the count
/// `changes`.
fn answer(outcome: PullOutcome, next: &[u8], changes: u16) -> PulledPayload<Inline> {
    PulledPayload {
        outcome,
        next: SceBytes::from_slice(next).expect("a cursor within its bound"),
        more: false,
        changes,
    }
}

/// The page of a call: each change's stream, origin, version, schema and the
/// moment it holds from.
type Taken = Vec<(&'static str, String, Vec<u8>, &'static str, Option<i64>)>;

/// What the machine took in since the last take, leaving none.
fn taken(engine: &mut Engine<Policy>) -> Taken {
    engine
        .take_observed()
        .into_iter()
        .map(|observed| {
            (
                observed.stream,
                observed.change.origin,
                observed.change.version,
                observed.change.entry.schema,
                observed.change.entry.valid_ms,
            )
        })
        .collect()
}

/// docs/adr/0243, D2: the first call reads the empty cursor, the page of
/// `pulled` is taken in as the entries of the stream the call names, in the
/// source's order, each holding from the source's time of change, and the
/// cursor moves to `next`, which the next call reads. Red if the start site
/// gives the call no cursor of its session (`pull_cursor_field`), if the
/// completion's page is dropped (`take_in_pulled` not called), or if the
/// cursor stays.
#[test]
fn a_pulled_page_is_taken_in_with_the_cursor_past_it() {
    let (mut engine, runner) = watching(vec![
        (
            vec![
                changed("item-7", "Draft", 1_700_000_000_000),
                removed("item-3", b"v9", 1_700_000_000_500),
            ],
            answer(PullOutcome::Pulled, b"c2", 2),
        ),
        (Vec::new(), answer(PullOutcome::Pulled, b"c2", 0)),
    ]);
    pull(&mut engine, &runner);
    assert_eq!(
        engine.get_active_states().into_iter().collect::<Vec<_>>(),
        [WatcherState::Idle]
    );
    assert_eq!(
        taken(&mut engine),
        vec![
            (
                STREAM,
                "item-7".to_string(),
                Vec::new(),
                "tracker.item_changed",
                Some(1_700_000_000_000),
            ),
            (
                STREAM,
                "item-3".to_string(),
                b"v9".to_vec(),
                "tracker.item_removed",
                Some(1_700_000_000_500),
            ),
        ]
    );
    assert!(taken(&mut engine).is_empty(), "a take leaves none");
    assert_eq!(
        cursors(&engine),
        BTreeMap::from([(STREAM.to_string(), b"c2".to_vec())])
    );

    pull(&mut engine, &runner);
    assert_eq!(handed(&engine), [Vec::new(), b"c2".to_vec()]);
}

/// docs/adr/0243, D2: a call the source answers `cursor_expired` empties the
/// cursor, so the next call reads the whole state again, and an outcome that
/// neither pulled nor expired leaves the cursor where it was. Red if the
/// completion of `cursor_expired` keeps the cursor, or if one of
/// `unavailable` moves it.
#[test]
fn a_cursor_the_source_no_longer_serves_is_read_from_the_start_again() {
    let (mut engine, runner) = watching(vec![
        (Vec::new(), answer(PullOutcome::Pulled, b"c2", 0)),
        (Vec::new(), answer(PullOutcome::Unavailable, b"", 0)),
        (Vec::new(), answer(PullOutcome::CursorExpired, b"", 0)),
        (Vec::new(), answer(PullOutcome::Pulled, b"c1", 0)),
    ]);
    pull(&mut engine, &runner);
    pull(&mut engine, &runner);
    assert_eq!(
        cursors(&engine),
        BTreeMap::from([(STREAM.to_string(), b"c2".to_vec())]),
        "an unavailable source leaves the cursor"
    );
    pull(&mut engine, &runner);
    assert_eq!(
        cursors(&engine),
        BTreeMap::from([(STREAM.to_string(), Vec::new())])
    );
    pull(&mut engine, &runner);
    assert_eq!(
        handed(&engine),
        [Vec::new(), b"c2".to_vec(), b"c2".to_vec(), Vec::new()]
    );
    assert!(taken(&mut engine).is_empty());
}

/// docs/adr/0243, D2: a page its outcome does not admit breaks the contract;
/// the machine is told `error.seam.contract`, and neither the page nor its
/// cursor is taken in. Red if the completion of a breach hands on its page.
#[test]
fn a_page_its_outcome_does_not_admit_is_taken_in_by_no_stream() {
    let (mut engine, runner) = watching(vec![
        (Vec::new(), answer(PullOutcome::Pulled, b"c2", 0)),
        (
            vec![changed("item-7", "Draft", 1)],
            answer(PullOutcome::Refused, b"", 1),
        ),
    ]);
    pull(&mut engine, &runner);
    pull(&mut engine, &runner);
    assert_eq!(engine.terminal_state(), Some(WatcherState::Broken));
    assert!(taken(&mut engine).is_empty());
    assert_eq!(
        cursors(&engine),
        BTreeMap::from([(STREAM.to_string(), b"c2".to_vec())])
    );
}

/// docs/adr/0243, D2: a machine restored with the cursors its host kept
/// beside the saved state reads them. Red if `restore_cursors` keeps the
/// cursors the machine held.
#[test]
fn a_machine_given_its_kept_cursors_reads_them() {
    let (mut engine, runner) = watching(vec![(Vec::new(), answer(PullOutcome::Pulled, b"c8", 0))]);
    engine.restore_cursors(BTreeMap::from([(STREAM.to_string(), b"c7".to_vec())]));
    pull(&mut engine, &runner);
    assert_eq!(handed(&engine), [b"c7".to_vec()]);
    assert_eq!(
        cursors(&engine),
        BTreeMap::from([(STREAM.to_string(), b"c8".to_vec())])
    );
}

/// docs/adr/0243, D1 and D2; docs/adr/0150, D6: a pull is a call that waits, so
/// the source is handed the identity of its start, which names the session's
/// incarnation, and the next pull is another start. Red if the engine starts
/// the call with no incarnation (`perform_seam_call`), or if the identity
/// leaves it out (`seam_call_identity`).
#[test]
fn a_pull_is_named_by_the_incarnation_of_its_session() {
    let (mut engine, runner) = watching(vec![
        (Vec::new(), answer(PullOutcome::Pulled, b"c2", 0)),
        (Vec::new(), answer(PullOutcome::Pulled, b"c3", 0)),
    ]);
    pull(&mut engine, &runner);
    pull(&mut engine, &runner);
    let named = |start| {
        seam_call_identity(&HostInvokeRequest {
            session_id: SESSION.to_string(),
            incarnation: Some(INCARNATION),
            invoke_id: "pull".to_string(),
            start,
            ..HostInvokeRequest::default()
        })
    };
    assert_eq!(
        engine.policy().actions().tracker.body().calls,
        [named(1), named(2)]
    );
}
