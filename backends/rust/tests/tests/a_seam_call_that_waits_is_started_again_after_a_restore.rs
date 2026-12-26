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
//! The host is handed to the machine once: the bodies of its calls run over
//! the host the machine holds, and the test reads the ledger through it.
//!
//! The same machine is the child of `relay.scxml` beside it, whose runner,
//! given to the root of the tree, serves the child's call too (docs/adr/0045).
//!
//! Driven on `SceClock::Manual`: no case sleeps.

use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use sce_rust_host_features::{SeamCallThreads, Tenure};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{
    seam_call_identity, Engine, HostInvokeRequest, SceClock, SeamCall, SeamCallCancel,
    SeamCallOutcome, SeamCallRunner, SEAM_INVOKE_TYPE,
};
use sce_rust_session_store::KeptIdentity;
use sce_rust_tests::integration::waiting_seam_call::lookup::{
    Lookup, LookupCaller, LookupCalls, LookupWorld,
};
use sce_rust_tests::integration::waiting_seam_call::{
    AskerActions, AskerPersist as _, AskerPolicy, AskerSeams, AskerState, RelayActions,
    RelayPersist as _, RelayPolicy, RelayState,
};

/// The session id the machine is made with, which the identity of its call
/// names.
const SESSION: &str = "asker-root";

/// The incarnation every machine here is made with, which the identity of its
/// call names beside its session's id, and which a child holds as its root's
/// (docs/adr/0150, D6).
const INCARNATION: [u8; 16] = [0x5C; 16];

/// The wall-clock moment the machine is saved at.
const SAVED_AT_MS: u64 = 1_700_000_000_000;

/// The world below the seam: a ledger that answers `key + 2` and records the
/// identity of each call it answers for, and, when it is gated, holds each
/// answer until the gate opens.
#[derive(Debug, Default)]
struct Ledger {
    seen: Vec<Vec<u8>>,
    gate: Option<Arc<Gate>>,
}

/// A world that outlives the process: the hosts of a machine and of its
/// restore share it. It records each call it is asked, and holds each answer
/// until it is opened, so a body waits on it as one waits on a slow service.
#[derive(Debug, Default)]
struct Gate {
    state: Mutex<GateState>,
    moved: Condvar,
}

#[derive(Debug, Default)]
struct GateState {
    asked: Vec<Vec<u8>>,
    open: bool,
}

impl Gate {
    /// Record that the call `identity` names was asked, and wait until the
    /// gate is open.
    fn ask(&self, identity: &[u8]) {
        let mut state = self.state.lock().unwrap();
        state.asked.push(identity.to_vec());
        self.moved.notify_all();
        while !state.open {
            state = self.moved.wait(state).unwrap();
        }
    }

    /// Let every answer held, and every later one, go.
    fn open(&self) {
        self.state.lock().unwrap().open = true;
        self.moved.notify_all();
    }

    /// The calls asked, once there are `count` of them: a body runs on a
    /// thread of its own, so the test waits for it, at most ten seconds.
    fn asked(&self, count: usize) -> Vec<Vec<u8>> {
        let state = self.state.lock().unwrap();
        let (state, _) = self
            .moved
            .wait_timeout_while(state, Duration::from_secs(10), |state| {
                state.asked.len() < count
            })
            .unwrap();
        state.asked.clone()
    }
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
        if let Some(gate) = &self.gate {
            gate.ask(&asked.0);
        }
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

    /// A host whose world is `gate`'s.
    fn gated(gate: &Arc<Gate>) -> Self {
        let ledger = Ledger {
            seen: Vec::new(),
            gate: Some(Arc::clone(gate)),
        };
        Self {
            lookup: LookupCaller::new(Asking, ledger, still as fn() -> u64),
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
    cancels: Vec<SeamCallCancel>,
}

/// A runner that holds each call it is given until the test runs it.
#[derive(Clone, Default)]
struct Holding(Arc<Mutex<Handed>>);

impl SeamCallRunner for Holding {
    fn start(&mut self, call: SeamCall) {
        self.0.lock().unwrap().calls.push(call);
    }

    fn cancel(&mut self, cancel: SeamCallCancel) {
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

/// What the ledger of the machine's host has seen.
fn seen(engine: &Engine<Policy>) -> Vec<Vec<u8>> {
    engine.policy().actions().lookup.world().seen.clone()
}

/// A machine that was asked, so its call of `fetch` was started, served by a
/// runner over the host the machine holds.
fn asking() -> (Engine<Policy>, Holding) {
    let runner = Holding::default();
    let mut engine = Engine::new(
        Policy::new_with_identity(SESSION, INCARNATION, Host::new()).expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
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
        incarnation: Some(INCARNATION),
        invoke_id: "fetch".to_string(),
        start,
        ..HostInvokeRequest::default()
    })
}

/// docs/adr/0243, D1, the order of work's step 3: the session is saved while
/// the call runs and restored; the world sees a second start under the same
/// identity, its session's incarnation in it; the completion is taken once. Red
/// if the engine names the call by no incarnation (`perform_seam_call`), if a
/// restore draws another, if the restore tells the
/// document the call was interrupted (`start_restored_host_invokes` reading a
/// call of a seam as a request SCE sent), if the identity reads the token, if
/// a second completion of the start is taken, or if the body runs over a host
/// other than the one the machine holds (`SharedHost::seam_calls`).
#[test]
fn a_seam_call_that_waits_is_started_again_after_a_restore() {
    let (engine, runner) = asking();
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
    assert_eq!(seen(&engine), [identity(1)]);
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
    engine.serve_seam_calls(runner.clone());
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
        seen(&engine),
        [identity(1)],
        "the world of the restored machine's host sees the identity the first had"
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
    let (mut engine, runner) = asking();
    let call = runner.take_one();
    let token = call.token();
    engine.raise_external_by_name("leave", "");
    engine.tick();
    assert_eq!(standing_in(&engine), [AskerState::Away]);
    assert_eq!(runner.cancels(), [("fetch".to_string(), token)]);
    assert!(
        runner.0.lock().unwrap().cancels[0].names(&call),
        "the cancel names the call, in the session that made it"
    );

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
    let (mut engine, runner) = asking();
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
    let runner = Holding::default();
    let mut engine = Engine::new(
        Policy::new_with_identity(SESSION, INCARNATION, Host::new()).expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("blank", "");
    engine.tick();
    assert!(runner.0.lock().unwrap().calls.is_empty());
    assert_eq!(engine.terminal_state(), Some(AskerState::Broken));
    assert!(seen(&engine).is_empty());
}

/// The session id the root of the tree, `relay`, is made with.
const ROOT: &str = "relay-root";

/// The session id of the child `relay` starts, as the root names it: its own,
/// and what the child was started under.
const CHILD: &str = "relay-root.relaying.1.asker";

/// The host of `relay`, which builds the host of the child it starts: a
/// child's host is its parent's host's to choose (docs/adr/0005, decision 6).
struct Front;

impl RelayActions for Front {
    type ActionsForAsker = Host;

    fn actions_for_asker(&mut self) -> Host {
        Host::new()
    }
}

type Relay = RelayPolicy<Front>;

/// The identity of start `start` of the call in the child's session.
fn child_identity(start: u64) -> Vec<u8> {
    seam_call_identity(&HostInvokeRequest {
        session_id: CHILD.to_string(),
        incarnation: Some(INCARNATION),
        invoke_id: "fetch".to_string(),
        start,
        ..HostInvokeRequest::default()
    })
}

/// A tree whose child was asked, so the child's call of `fetch` was started,
/// served by a runner the host gave the root.
fn relaying() -> (Engine<Relay>, Holding) {
    let runner = Holding::default();
    let mut engine =
        Engine::new(Relay::new_with_identity(ROOT, INCARNATION, Front).expect("an Nmtoken"));
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(runner.clone());
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("ask", "");
    // The root's step forwards the event to the child, which takes it as the
    // root next ticks its children.
    settle(&mut engine);
    (engine, runner)
}

/// Tick the tree until what reached one session has reached the next: an event
/// the root forwards reaches the child as the root next ticks it, and the
/// child's end reaches the root as it next steps. A few ticks, each a no-op
/// once the tree is settled.
fn settle(engine: &mut Engine<Relay>) {
    for _ in 0..3 {
        engine.tick();
    }
}

/// docs/adr/0243, D1, with docs/adr/0045: a child session's call of an
/// operation that waits is served by the runner the host gave the root of the
/// tree, under the child's identity, and its answer reaches the child, which
/// ends, and so the root. Red if a child is not served by the tree's runner
/// (`Engine::adopt_host_invokers` registering no invoker for its calls, so the
/// runner is handed nothing), or if the answer is posted to the root's own
/// session and not the child's (`Engine::serve_seam_calls` naming no session).
#[test]
fn a_child_sessions_call_that_waits_is_served_by_the_runner_its_root_was_given() {
    let (mut engine, runner) = relaying();
    let call = runner.take_one();
    assert!(!call.restarted(), "the child's own start");
    assert_eq!(call.session_id(), CHILD);
    assert_eq!(
        call.identity(),
        child_identity(1).as_slice(),
        "the call is the child's session's"
    );
    let made = call.perform();
    assert!(
        matches!(made.outcome(), SeamCallOutcome::Done(_)),
        "{:?}",
        made.outcome()
    );
    assert!(made.deliver(), "the root's inbox takes the answer");
    settle(&mut engine);
    assert_eq!(engine.terminal_state(), Some(RelayState::Relayed));
}

/// docs/adr/0243, D1, with docs/adr/0045: the tree is saved while its child's
/// call runs and restored; the runner given to the restored root starts the
/// child's call again, under the identity it had. Red if the root's runner is
/// not handed to the children a restore resumed before it was given
/// (`Engine::serve_seam_calls` not calling `adopt_host_invokers_in_children`),
/// so the child's restart finds no invoker and the runner is handed nothing.
#[test]
fn a_child_sessions_call_is_started_again_through_the_runner_of_a_restored_root() {
    let (engine, runner) = relaying();
    let first = runner.take_one();
    assert_eq!(first.identity(), child_identity(1).as_slice());
    let text = engine.save_at(SAVED_AT_MS).expect("saves").to_json();
    drop(engine);
    drop(first);

    let restored = SavedState::from_json(&text).expect("reads");
    let mut engine = Engine::<Relay>::restore_with(
        Relay::new(Front),
        &restored,
        SceClock::Manual(0),
        SAVED_AT_MS + 1,
    )
    .expect("restores");
    let runner = Holding::default();
    engine.serve_seam_calls(runner.clone());
    settle(&mut engine);
    let again = runner.take_one();
    assert!(again.restarted(), "a restore's start");
    assert_eq!(
        again.identity(),
        child_identity(1).as_slice(),
        "the child's call, under the identity it had"
    );
    assert!(again.run(), "the root's inbox takes the answer");
    settle(&mut engine);
    assert_eq!(engine.terminal_state(), Some(RelayState::Relayed));
}

/// docs/adr/0243, D10: the reference host's threads run a call of a seam that
/// waits off the engine's thread; the machine is saved while its body waits on
/// the world and restored, and the threads, given to the restored engine,
/// start the call again under the identity it had, and its answer reaches the
/// restored machine. Red if `SeamCallQueue::start` drops a call it is handed or
/// runs it on the engine's thread (`tick` would wait on the closed gate), or if
/// the threads stop taking calls after the first. Red too if the tenure the
/// restored session is held in is not told that a restore made the start
/// (docs/adr/0150, the amendment of 2026-12-27): what an earlier process kept
/// for the call would not be deleted with its end.
#[test]
fn the_reference_hosts_threads_start_a_call_again_after_a_restore() {
    let threads = SeamCallThreads::new(NonZeroUsize::new(2).expect("two"));
    let gate = Arc::new(Gate::default());
    let mut engine = Engine::new(
        Policy::new_with_identity(SESSION, INCARNATION, Host::gated(&gate)).expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(threads.runner());
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("ask", "");
    engine.tick();
    assert_eq!(
        gate.asked(1),
        [identity(1)],
        "a thread runs the body, which waits on the world"
    );
    let text = engine
        .save_at(SAVED_AT_MS)
        .expect("saves while the body waits")
        .to_json();
    drop(engine);

    let restored = SavedState::from_json(&text).expect("reads");
    let mut engine = Engine::<Policy>::restore_with(
        Policy::new(Host::gated(&gate)),
        &restored,
        SceClock::Manual(0),
        SAVED_AT_MS + 1,
    )
    .expect("restores");
    let tenure = Arc::new(Tenure::new("asker-1", 1));
    engine.serve_seam_calls(threads.runner().under(&tenure));
    engine.tick();
    assert_eq!(
        gate.asked(2),
        [identity(1), identity(1)],
        "the threads start the call again, under the identity it had"
    );
    gate.open();
    assert!(
        engine.run_until_completion(Duration::from_secs(10), Duration::from_millis(1)),
        "the answer reaches the restored machine"
    );
    assert_eq!(engine.terminal_state(), Some(AskerState::Answered));
    assert_eq!(
        tenure.over(|_| false),
        [KeptIdentity::Invocation {
            session: SESSION.to_string(),
            incarnation: Some(INCARNATION),
            invoke: "fetch".to_string(),
            start: 1,
        }],
        "the session is done with the call its first process kept for"
    );
}

/// docs/adr/0150, the amendment of 2026-12-27: a call is in hand from the
/// moment the machine starts it until its body returned, though the machine
/// left the state that made it meanwhile, and one cancelled before a thread
/// began it is in hand no more. Red if the start is told when a thread takes
/// it (a call that waits for one would be taken for over), if a cancel of a
/// call that runs ends it (its body may still keep a request, which nothing
/// then deletes), or if a call taken out of the queue stays in hand (its
/// session is then never let go of).
#[test]
fn a_call_is_in_hand_until_its_body_returned() {
    let threads = SeamCallThreads::new(NonZeroUsize::new(1).expect("one"));
    let gate = Arc::new(Gate::default());
    let [running, waiting] = ["asker-running", "asker-waiting"].map(|session| {
        let tenure = Arc::new(Tenure::new(session, 1));
        let mut engine = Engine::new(
            Policy::new_with_identity(session, INCARNATION, Host::gated(&gate))
                .expect("an Nmtoken"),
        );
        engine.set_clock(SceClock::Manual(0));
        engine.serve_seam_calls(threads.runner().under(&tenure));
        let Ok(()) = engine.initialize();
        assert!(!tenure.has_one_in_hand());
        engine.raise_external_by_name("ask", "");
        engine.tick();
        assert!(tenure.has_one_in_hand(), "{session} started its call");
        (engine, tenure)
    });
    assert_eq!(
        gate.asked(1),
        [identity_in("asker-running")],
        "the one thread runs the first call, which waits on the world"
    );
    for (mut engine, tenure, in_hand) in [
        (running.0, &running.1, true),
        (waiting.0, &waiting.1, false),
    ] {
        engine.raise_external_by_name("leave", "");
        engine.tick();
        assert_eq!(standing_in(&engine), [AskerState::Away]);
        assert_eq!(tenure.has_one_in_hand(), in_hand);
    }

    gate.open();
    // Every call a thread began has returned by then.
    drop(threads);
    assert!(!running.1.has_one_in_hand());
    assert_eq!(gate.asked(1), [identity_in("asker-running")]);
}

/// The identity of the first start of the call in the session `session`.
fn identity_in(session: &str) -> Vec<u8> {
    seam_call_identity(&HostInvokeRequest {
        session_id: session.to_string(),
        incarnation: Some(INCARNATION),
        invoke_id: "fetch".to_string(),
        start: 1,
        ..HostInvokeRequest::default()
    })
}

/// A machine of the session `session` over `gate`'s world, asked, so its call
/// is handed to `threads`.
fn asking_on(threads: &SeamCallThreads, gate: &Arc<Gate>, session: &str) -> Engine<Policy> {
    let mut engine = Engine::new(
        Policy::new_with_identity(session, INCARNATION, Host::gated(gate)).expect("an Nmtoken"),
    );
    engine.set_clock(SceClock::Manual(0));
    engine.serve_seam_calls(threads.runner());
    let Ok(()) = engine.initialize();
    engine.raise_external_by_name("ask", "");
    engine.tick();
    engine
}

/// docs/adr/0243, D10: a call whose start is cancelled before a thread begins
/// it is never run, and the cancel takes out the call of the session it names
/// alone: two sessions number their starts each on its own, so two calls of
/// one `<invoke>` may carry one token. One thread, held by a first call whose
/// body waits on the world; two more calls wait for it; the third session
/// leaves the state that makes its call. Red if `SeamCallQueue::cancel` keeps
/// the cancelled call (the world is asked for the third session), or takes out
/// a call of another session with the same `<invoke>` and token
/// (`SeamCallCancel::names` reading no session).
#[test]
fn a_call_cancelled_before_a_thread_begins_it_is_never_run() {
    let threads = SeamCallThreads::new(NonZeroUsize::new(1).expect("one"));
    let gate = Arc::new(Gate::default());
    let mut first = asking_on(&threads, &gate, "asker-first");
    assert_eq!(
        gate.asked(1),
        [identity_in("asker-first")],
        "the one thread runs the first call, which waits on the world"
    );
    let mut second = asking_on(&threads, &gate, "asker-second");
    let mut third = asking_on(&threads, &gate, "asker-third");
    third.raise_external_by_name("leave", "");
    third.tick();
    assert_eq!(standing_in(&third), [AskerState::Away]);

    gate.open();
    for engine in [&mut first, &mut second] {
        assert!(
            engine.run_until_completion(Duration::from_secs(10), Duration::from_millis(1)),
            "the call reaches its machine"
        );
        assert_eq!(engine.terminal_state(), Some(AskerState::Answered));
    }
    // Every call handed before the threads end is run or taken out by then.
    drop(threads);
    assert_eq!(
        gate.asked(2),
        [identity_in("asker-first"), identity_in("asker-second")],
        "the cancelled call is never run, and no other is taken out with it"
    );
}
