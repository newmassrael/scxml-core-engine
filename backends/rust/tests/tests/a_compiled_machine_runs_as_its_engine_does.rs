// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine printed as its own transition body runs as `Engine` runs the same
// policy (docs/adr/0159, decision 5).
//
// A document of the compiled class is printed in both forms: `Engine<P>` over
// its tables, and `<Machine>Compiled`, a `match` of its own made from the plan
// of its effects. Both are driven here side by side, from every state the
// machine reaches (each by its shortest path from the start) with every event
// it numbers, the null event among them, and then over seeded random
// sequences of events, stops and starts. After every call the two must show
// the same: the host calls made so far, in order; the current state; whether
// the run ended in a top-level final; the discarded and unseen counts and the
// last event of each; and every transition the observer was told
// (docs/adr/0089).
//
// The documents: the consumer-shaped session of the class, whose every effect
// is a host call, and the flat and nested lifecycles of integration_resources,
// which reach the selection rules with no content at all. One document outside
// the class is held to be printed over its tables alone.
//
// Fixtures: tests/integration/static_class/reactive_session.scxml and
// integration_resources/{flat_lifecycle,nested_lifecycle}/*.scxml.
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::fmt::Debug;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::{Engine, MachineForm, StatePolicy, TransitionTaken};
use sce_rust_tests::integration::eventless_macrostep_is_bounded::EVENTLESS_MACROSTEP_IS_BOUNDED_FORM;
use sce_rust_tests::integration::flat_lifecycle::{
    FlatLifecycleMachine, FlatLifecyclePolicy, FLAT_LIFECYCLE_FORM,
};
use sce_rust_tests::integration::nested_lifecycle::{
    NestedLifecycleMachine, NestedLifecyclePolicy, NESTED_LIFECYCLE_FORM,
};
use sce_rust_tests::integration::reactive_session::{
    ReactiveSessionActionsCall, ReactiveSessionMachine, ReactiveSessionPolicy,
    RecordingReactiveSessionActions, REACTIVE_SESSION_FORM,
};

/// The seeds each document is driven with.
const SEEDS: u64 = 8;

/// The calls of one seeded run.
const STEPS: usize = 96;

/// Every transition an observer was told, in order.
type Log<S> = Arc<Mutex<Vec<TransitionTaken<S>>>>;

/// What a machine shows a host after a call.
#[derive(Debug, Clone, PartialEq)]
struct Seen<S, E, C> {
    calls: Vec<C>,
    state: S,
    ended: bool,
    discarded: u32,
    last_discarded: Option<E>,
    unseen: u32,
    last_unseen: Option<E>,
}

/// How one form of one document is built, driven and read.
struct Form<M, S, E, C> {
    build: fn() -> M,
    initialize: fn(&mut M),
    tell: fn(&mut M, E),
    stop: fn(&mut M),
    seen: fn(&M) -> Seen<S, E, C>,
    observe: fn(&mut M, Log<S>),
}

/// The `Form` of a machine of type `$machine` built by `$build`, whose host
/// calls so far `$calls` reads from `$m`. One spelling for both forms: each
/// call resolves on the type it is made on, `Engine` or the printed body.
macro_rules! form {
    ($machine:ty, $build:expr, |$m:ident| $calls:expr) => {
        Form::<$machine, _, _, _> {
            build: || $build,
            initialize: |machine| {
                let Ok(()) = machine.initialize();
            },
            tell: |machine, event| machine.process_event(event),
            stop: |machine| machine.stop(),
            seen: |$m| Seen {
                calls: $calls,
                state: $m.get_current_state(),
                ended: $m.is_in_final_state(),
                discarded: $m.discarded_external_events(),
                last_discarded: $m.last_discarded_event(),
                unseen: $m.unseen_external_events(),
                last_unseen: $m.last_unseen_event(),
            },
            observe: |machine, log| {
                machine.set_transition_observer(move |taken| {
                    log.lock().expect("the log is not poisoned").push(taken)
                })
            },
        }
    };
}

/// A small xorshift generator: a run is a function of its seed alone, so a
/// failure names the seed that reproduces it.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % n as u64) as usize
    }
}

/// The two forms of one document, built alike and driven alike.
struct Pair<'f, M1, M2, S, E, C> {
    engine_form: &'f Form<M1, S, E, C>,
    compiled_form: &'f Form<M2, S, E, C>,
    engine: M1,
    compiled: M2,
    engine_log: Log<S>,
    compiled_log: Log<S>,
    calls: usize,
}

impl<'f, M1, M2, S, E, C> Pair<'f, M1, M2, S, E, C>
where
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
{
    fn new(engine_form: &'f Form<M1, S, E, C>, compiled_form: &'f Form<M2, S, E, C>) -> Self {
        let mut engine = (engine_form.build)();
        let mut compiled = (compiled_form.build)();
        let engine_log: Log<S> = Arc::default();
        let compiled_log: Log<S> = Arc::default();
        (engine_form.observe)(&mut engine, Arc::clone(&engine_log));
        (compiled_form.observe)(&mut compiled, Arc::clone(&compiled_log));
        Self {
            engine_form,
            compiled_form,
            engine,
            compiled,
            engine_log,
            compiled_log,
            calls: 0,
        }
    }

    /// What both show after a call, held to be the same.
    fn agree(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        self.calls += 1;
        let engine = (self.engine_form.seen)(&self.engine);
        let compiled = (self.compiled_form.seen)(&self.compiled);
        assert_eq!(compiled, engine, "{}", what());
        let engine_told = self
            .engine_log
            .lock()
            .expect("the log is not poisoned")
            .clone();
        let compiled_told = self
            .compiled_log
            .lock()
            .expect("the log is not poisoned")
            .clone();
        assert_eq!(
            compiled_told,
            engine_told,
            "{}: the transitions told",
            what()
        );
        engine
    }

    fn initialize(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.initialize)(&mut self.engine);
        (self.compiled_form.initialize)(&mut self.compiled);
        self.agree(&|| format!("{}, started", what()))
    }

    fn tell(&mut self, event: E, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.tell)(&mut self.engine, event);
        (self.compiled_form.tell)(&mut self.compiled, event);
        self.agree(&|| format!("{}, told {event:?}", what()))
    }

    fn stop(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.stop)(&mut self.engine);
        (self.compiled_form.stop)(&mut self.compiled);
        self.agree(&|| format!("{}, stopped", what()))
    }
}

/// What driving one document showed, summed over its runs.
#[derive(Debug, Default)]
struct Driven {
    pairs: usize,
    calls: usize,
    host_calls: usize,
    ended: usize,
    discarded: u32,
    unseen: u32,
}

impl Driven {
    /// Count what a run of `calls` calls showed last.
    fn note<S, E, C>(&mut self, calls: usize, seen: &Seen<S, E, C>) {
        self.calls += calls;
        self.host_calls = self.host_calls.max(seen.calls.len());
        self.ended += usize::from(seen.ended);
        self.discarded = self.discarded.max(seen.discarded);
        self.unseen = self.unseen.max(seen.unseen);
    }
}

/// Drive the two forms of `name` over `events`: every reachable pair of a
/// state and an event, then the seeded runs.
fn drive<M1, M2, S, E, C>(
    name: &str,
    engine_form: &Form<M1, S, E, C>,
    compiled_form: &Form<M2, S, E, C>,
    events: &[E],
) -> Driven
where
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
{
    let mut driven = Driven::default();

    // Every state the run reaches, with whether it ended there, each by its
    // shortest path of events from the start.
    let mut reached: Vec<(S, bool, Vec<E>)> = Vec::new();
    {
        let mut pair = Pair::new(engine_form, compiled_form);
        // An event told a machine that has not started is unseen by both.
        if let Some(&first) = events.first() {
            pair.tell(first, &|| format!("{name}: before the start"));
        }
        let start = pair.initialize(&|| name.to_string());
        reached.push((start.state, start.ended, Vec::new()));
    }
    let mut next = 0;
    while next < reached.len() {
        let path = reached[next].2.clone();
        next += 1;
        for &event in events {
            let mut pair = Pair::new(engine_form, compiled_form);
            let what = || format!("{name}: after {path:?}");
            pair.initialize(&what);
            for &step in &path {
                pair.tell(step, &what);
            }
            let seen = pair.tell(event, &what);
            driven.pairs += 1;
            if !reached
                .iter()
                .any(|(state, ended, _)| *state == seen.state && *ended == seen.ended)
            {
                let mut longer = path.clone();
                longer.push(event);
                reached.push((seen.state, seen.ended, longer));
            }
            pair.stop(&what);
            // A machine told an event after it stopped looks at it no more.
            let after = pair.tell(event, &what);
            driven.note(pair.calls, &after);
        }
    }

    // Seeded runs: an event most of the time, and now and then a stop and a
    // new start.
    for seed in 1..=SEEDS {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut pair = Pair::new(engine_form, compiled_form);
        let what = || format!("{name}, seed {seed}");
        let mut seen = pair.initialize(&what);
        for _ in 0..STEPS {
            seen = if rng.below(16) == 0 {
                pair.stop(&what);
                pair.initialize(&what)
            } else {
                pair.tell(events[rng.below(events.len())], &what)
            };
        }
        driven.note(pair.calls, &seen);
    }
    driven
}

#[test]
fn the_documents_of_the_class_are_printed_as_their_own_transition_body() {
    assert_eq!(REACTIVE_SESSION_FORM, MachineForm::Compiled);
    assert_eq!(FLAT_LIFECYCLE_FORM, MachineForm::Compiled);
    assert_eq!(NESTED_LIFECYCLE_FORM, MachineForm::Compiled);
    // Its eventless transitions keep a document out of the class.
    assert_eq!(EVENTLESS_MACROSTEP_IS_BOUNDED_FORM, MachineForm::Tables);
}

#[test]
fn a_compiled_session_makes_the_host_calls_its_engine_makes() {
    type Host = RecordingReactiveSessionActions;
    let engine = form!(
        Engine<ReactiveSessionPolicy<Host>>,
        Engine::new(ReactiveSessionPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        ReactiveSessionMachine<Host>,
        ReactiveSessionMachine::new(ReactiveSessionPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <ReactiveSessionPolicy<Host> as StatePolicy>::EVENTS;
    let driven = drive("reactive_session", &engine, &compiled, events);
    // Every state was reached, the host was called, and runs ended, discarded
    // events and were told events they never looked at.
    assert!(driven.pairs >= 60, "{driven:?}");
    assert!(driven.host_calls >= 10, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // The order of one run, written out: the default entry of `established`
    // runs its onentry, then its <initial> content, then the child's entry.
    let mut machine = ReactiveSessionMachine::new(ReactiveSessionPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    let names = <ReactiveSessionPolicy<Host> as StatePolicy>::get_event_from_name;
    for event in ["open", "ack", "confirmed", "close"] {
        machine.process_event(names(event).expect("the machine numbers the event"));
    }
    use ReactiveSessionActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::NoteIdle,
            Call::Dial,
            Call::ArmTimer,
            Call::SendInit,
            Call::SendOpen,
            Call::LeftConfirming,
            Call::DisarmTimer,
            Call::NoteEstablished,
            Call::StartLease,
            Call::StopLease,
            Call::SendClose,
            Call::NoteClosed,
            Call::Release,
        ]
    );
    assert!(machine.is_in_final_state());
}

#[test]
fn a_compiled_lifecycle_takes_the_transitions_its_engine_takes() {
    let engine = form!(
        Engine<FlatLifecyclePolicy>,
        Engine::new(FlatLifecyclePolicy::new()),
        |m| Vec::<()>::new()
    );
    let compiled = form!(
        FlatLifecycleMachine,
        FlatLifecycleMachine::new(FlatLifecyclePolicy::new()),
        |m| Vec::<()>::new()
    );
    let events = <FlatLifecyclePolicy as StatePolicy>::EVENTS;
    let flat = drive("flat_lifecycle", &engine, &compiled, events);
    assert!(flat.pairs >= 3 * 6, "{flat:?}");
    assert!(flat.discarded >= 1, "{flat:?}");

    let engine = form!(
        Engine<NestedLifecyclePolicy>,
        Engine::new(NestedLifecyclePolicy::new()),
        |m| Vec::<()>::new()
    );
    let compiled = form!(
        NestedLifecycleMachine,
        NestedLifecycleMachine::new(NestedLifecyclePolicy::new()),
        |m| Vec::<()>::new()
    );
    let events = <NestedLifecyclePolicy as StatePolicy>::EVENTS;
    let nested = drive("nested_lifecycle", &engine, &compiled, events);
    assert!(nested.pairs >= 6 * 8, "{nested:?}");
    assert!(nested.ended >= 1, "{nested:?}");
}
