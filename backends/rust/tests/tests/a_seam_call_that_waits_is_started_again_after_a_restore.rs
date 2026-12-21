// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A call of a seam operation that waits (docs/adr/0243, D1) is a host-run
//! invocation of the saved state: its start hands it to the runner the host
//! gave the engine, a restore starts it again with `restarted` set under the
//! identity it had, its completion is taken once, a cancel tells the runner and
//! drops what the call answers after it, and its `<sce:returns within>` is its
//! deadline on the engine's clock.
//!
//! The machine under `src/integration/waiting_seam_call/` is generated from
//! `backends/rust/seam-conformance/documents/asker.scxml` by the crate's build
//! script (tree `rust-integration`), beside the unit of the seam `lookup` it
//! calls. The world here is a ledger that answers `key + 2` and records the
//! identity of each call it is handed; the runner holds each call it is given
//! until the test runs it, so a call can be running when the machine is saved.
//!
//! Driven on `SceClock::Manual`: no case sleeps.

use std::sync::{Arc, Mutex};

use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{
    seam_call_identity, Engine, HostInvokeCancel, HostInvokeRequest, SceClock, SeamCall,
    SeamCallOutcome, SeamCallRunner, SEAM_INVOKE_TYPE,
};
use sce_rust_tests::integration::waiting_seam_call::lookup::{
    Lookup, LookupCaller, LookupCalls, LookupWorld,
};
use sce_rust_tests::integration::waiting_seam_call::{
    asker_seam_call_bodies, AskerActions, AskerPersist as _, AskerPolicy, AskerSeams, AskerState,
};

/// The session id the machine is made with, which the identity of its call
/// names.
const SESSION: &str = "asker-root";

/// The wall-clock moment the machine is saved at.
const SAVED_AT_MS: u64 = 1_700_000_000_000;

/// The world below the seam: a ledger that answers `key + 2` and records the
/// identity of each call it answers for.
#[derive(Debug, Default)]
struct Ledger {
    seen: Vec<Vec<u8>>,
}

/// The world's handle of a call: the call's identity, which the body only
/// moves.
#[derive(Debug)]
struct CallOf(Vec<u8>);

impl LookupWorld for Ledger {
    type Call = CallOf;

    fn call(&mut self, identity: &[u8]) -> CallOf {
        CallOf(identity.to_vec())
    }

    fn answer(&mut self, asked: CallOf, key: u16) -> u16 {
        self.seen.push(asked.0);
        key.saturating_add(2)
    }
}

/// The body: it asks the world for the call it was handed.
#[derive(Debug)]
struct Asking;

impl<W: LookupWorld> Lookup<W> for Asking {
    fn fetch(&mut self, world: &mut W, call: W::Call, key: u16) -> u16 {
        world.answer(call, key)
    }
}

/// The clock the checked caller times a call that does not wait by: a call
/// that waits is timed by the engine.
fn still() -> u64 {
    0
}

/// The machine's host: the checked caller of the seam over the ledger.
struct Host {
    lookup: LookupCaller<Asking, Ledger, fn() -> u64>,
}

impl Host {
    fn new() -> Self {
        Self {
            lookup: LookupCaller::new(Asking, Ledger::default(), still as fn() -> u64),
        }
    }
}

impl AskerSeams for Host {
    fn lookup(&mut self) -> &mut dyn LookupCalls {
        &mut self.lookup
    }
}

impl AskerActions for Host {}

type Policy = AskerPolicy<Host>;

/// What the runner was handed, in order.
#[derive(Default)]
struct Handed {
    calls: Vec<SeamCall>,
    cancels: Vec<HostInvokeCancel>,
}

/// A runner that holds each call it is given until the test runs it.
#[derive(Clone, Default)]
struct Holding(Arc<Mutex<Handed>>);

impl SeamCallRunner for Holding {
    fn start(&mut self, call: SeamCall) {
        self.0.lock().unwrap().calls.push(call);
    }

    fn cancel(&mut self, cancel: HostInvokeCancel) {
        self.0.lock().unwrap().cancels.push(cancel);
    }
}

impl Holding {
    /// The one call the runner holds, taken out of it.
    fn take_one(&self) -> SeamCall {
        let mut handed = self.0.lock().unwrap();
        assert_eq!(handed.calls.len(), 1, "one call: {:?}", handed.calls);
        handed.calls.remove(0)
    }

    fn cancels(&self) -> Vec<(String, u64)> {
        self.0
            .lock()
            .unwrap()
            .cancels
            .iter()
            .map(|cancel| (cancel.invoke_id.clone(), cancel.token))
            .collect()
    }
}

/// The seams the runner's calls run over, shared with the test.
type Seams = Arc<Mutex<Host>>;

/// What the ledger has seen.
fn seen(seams: &Seams) -> Vec<Vec<u8>> {
    seams.lock().unwrap().lookup.world().seen.clone()
}

/// A machine that was asked, so its call of `fetch` was started, served by a
/// runner over `seams`.
fn asking(seams: &Seams) -> (Engine<Policy>, Holding) {
    let runner = Holding::default();
    let mut engine =
        Engine::new(Policy::new_with_session_id(SESSION, Host::new()).expect("an Nmtoken"));
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(
        Arc::clone(seams),
        asker_seam_call_bodies::<Host>,
        runner.clone(),
    );
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("ask", "");
    engine.tick();
    (engine, runner)
}

fn standing_in(engine: &Engine<Policy>) -> Vec<AskerState> {
    engine.get_active_states().into_iter().collect()
}

/// The identity of start `start` of the call in the machine's session.
fn identity(start: u64) -> Vec<u8> {
    seam_call_identity(&HostInvokeRequest {
        session_id: SESSION.to_string(),
        invoke_id: "fetch".to_string(),
        start,
        ..HostInvokeRequest::default()
    })
}

/// docs/adr/0243, D1, the order of work's step 3: the session is saved while
/// the call runs and restored; the world sees a second start under the same
/// identity; the completion is taken once. Red if the restore tells the
/// document the call was interrupted (`start_restored_host_invokes` reading a
/// call of a seam as a request SCE sent), if the identity reads the token, or
/// if a second completion of the start is taken.
#[test]
fn a_seam_call_that_waits_is_started_again_after_a_restore() {
    let seams: Seams = Arc::new(Mutex::new(Host::new()));
    let (engine, runner) = asking(&seams);
    let first = runner.take_one();
    assert!(!first.restarted(), "the document's own start");
    assert_eq!(first.invoke_id(), "fetch");
    assert_eq!(first.identity(), identity(1).as_slice());

    // The world is asked, and the process ends before the answer reaches the
    // machine: what the call made is held and never delivered to it.
    let made = first.perform();
    assert!(
        matches!(made.outcome(), SeamCallOutcome::Done(_)),
        "{:?}",
        made.outcome()
    );
    assert_eq!(seen(&seams), [identity(1)]);
    let saved = engine.save_at(SAVED_AT_MS).expect("saves");
    let [running] = saved.host_invokes.as_slice() else {
        panic!("one running invocation: {:?}", saved.host_invokes)
    };
    assert_eq!(running.processor_type, SEAM_INVOKE_TYPE);
    assert_eq!(running.invoke_id, "fetch");
    assert_eq!(running.start, 1);
    let text = saved.to_json();
    drop(engine);
    assert!(!made.deliver(), "the engine that started it is gone");

    let restored = SavedState::from_json(&text).expect("reads");
    let mut engine = Engine::<Policy>::restore_with(
        Policy::new(Host::new()),
        &restored,
        SceClock::Manual(0),
        SAVED_AT_MS + 1,
    )
    .expect("restores");
    let runner = Holding::default();
    engine.serve_seam_calls(
        Arc::clone(&seams),
        asker_seam_call_bodies::<Host>,
        runner.clone(),
    );
    engine.tick();
    let again = runner.take_one();
    assert!(again.restarted(), "a restore's start");
    assert_eq!(
        again.identity(),
        identity(1).as_slice(),
        "the same call, under the identity it had"
    );
    let token = again.token();
    let made = again.perform();
    let SeamCallOutcome::Done(answer) = made.outcome().clone() else {
        panic!("the call answers: {:?}", made.outcome())
    };
    assert!(made.deliver(), "the inbox takes the answer");
    assert_eq!(
        seen(&seams),
        [identity(1), identity(1)],
        "the world sees the same identity twice"
    );
    engine.tick();
    assert_eq!(engine.terminal_state(), Some(AskerState::Answered));

    // The start ended with its completion, so a second one finds nothing.
    assert!(!engine.complete_host_invoke(SEAM_INVOKE_TYPE, "fetch", token, &answer));
}

/// docs/adr/0243, D1: the exit of the state that makes the call cancels it,
/// the runner is told, and what the call answers after it is dropped. Red if
/// the exit does not cancel a call of a seam that waits (`invoke_cancel`
/// leaving it out), or if the ending is taken after the cancel.
#[test]
fn a_completion_after_a_cancel_is_dropped() {
    let seams: Seams = Arc::new(Mutex::new(Host::new()));
    let (mut engine, runner) = asking(&seams);
    let call = runner.take_one();
    let token = call.token();
    engine.raise_external_by_name("leave", "");
    engine.tick();
    assert_eq!(standing_in(&engine), [AskerState::Away]);
    assert_eq!(runner.cancels(), [("fetch".to_string(), token)]);

    assert!(call.run(), "the inbox takes it, and the engine refuses it");
    engine.tick();
    assert_eq!(
        standing_in(&engine),
        [AskerState::Away],
        "a completion taken after the cancel would end the machine in answered"
    );
}

/// docs/adr/0243, D1: `<sce:returns within>` is the call's deadline on the
/// engine's clock. A call not completed within it ends with
/// `error.seam.timeout` and is cancelled. Red if the start site arms no
/// deadline (`Engine::perform_seam_call`), or if the deadline raises
/// `error.invoke.fetch` in place of the seam's event.
#[test]
fn a_call_not_completed_within_its_bound_is_late() {
    let seams: Seams = Arc::new(Mutex::new(Host::new()));
    let (mut engine, runner) = asking(&seams);
    let call = runner.take_one();
    engine.advance_time_ms(4);
    assert_eq!(standing_in(&engine), [AskerState::Asking], "not due yet");
    engine.advance_time_ms(1);
    assert_eq!(engine.terminal_state(), Some(AskerState::Late));
    assert_eq!(runner.cancels(), [("fetch".to_string(), call.token())]);
}

/// docs/adr/0243, D1: a call is refused where it starts when a precondition
/// clause that reads only its parameters does not hold, before any runner is
/// handed it, and the machine is told `error.seam.contract`. Red if the start
/// site hands the runner a call whose precondition does not hold.
#[test]
fn a_call_whose_precondition_fails_is_never_handed_to_the_runner() {
    let seams: Seams = Arc::new(Mutex::new(Host::new()));
    let runner = Holding::default();
    let mut engine =
        Engine::new(Policy::new_with_session_id(SESSION, Host::new()).expect("an Nmtoken"));
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(
        Arc::clone(&seams),
        asker_seam_call_bodies::<Host>,
        runner.clone(),
    );
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("blank", "");
    engine.tick();
    assert!(runner.0.lock().unwrap().calls.is_empty());
    assert_eq!(engine.terminal_state(), Some(AskerState::Broken));
    assert!(seen(&seams).is_empty());
}
