// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A run that ended leaves nothing for the next run its engine starts. Appendix
// D's exitInterpreter ends a run, and the events its internal queue still held
// are that run's own, as the delayed sends it left waiting are (docs/adr/0132):
// a host that starts the machine again is delivered none of them. And the
// macrostep the new start begins has its whole budget, whatever the macrostep
// the ended run was stopped in had spent, while the count of macrosteps stopped
// at the budget is the engine's over its life. What the start itself raises
// before its first state is entered (a `<data>` that fails raises
// `error.execution` there) is the new run's own, and the new run takes it.
//
// Topology, written by hand (no script engine, no hierarchy):
//     boot (initial)   eventless -> idle
//     idle             finish -> done, raising leftover on the way
//                      leftover -> moved
//                      spin -> spin_a
//     spin_a           eventless -> spin_b
//     spin_b           eventless -> spin_a
//     moved
//     done (final)

use sce_rust_runtime::helpers::hierarchy::BoundedVec;
use sce_rust_runtime::{
    state_scratch, state_words, DocumentTables, Engine, EngineState, EventId, EventWithMetadata,
    HistoryId, NoHistory, RunStore, StateId, StateKind, StatePolicy, StateRow, Target,
    TransitionId, TransitionRow, Workspace,
};

// Declared in document order, so a variant's discriminant is its `StateId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum St {
    Boot,
    Idle,
    SpinA,
    SpinB,
    Moved,
    Done,
}

// Declared in the order of `EVENTS`, so a variant's discriminant is its
// `EventId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Ev {
    Null,
    Finish,
    Leftover,
    Spin,
}

/// The written transitions, by `TransitionId`: grouped by source in state
/// order, as the tables number them, the document's initial transition last.
const BOOT_ONWARD: TransitionId = TransitionId(0);
const IDLE_ON_FINISH: TransitionId = TransitionId(1);
const IDLE_ON_LEFTOVER: TransitionId = TransitionId(2);
const IDLE_ON_SPIN: TransitionId = TransitionId(3);
const SPIN_A_ONWARD: TransitionId = TransitionId(4);
const SPIN_B_ONWARD: TransitionId = TransitionId(5);

/// `raise_at_start` has the datamodel's initialisation raise `leftover`, as a
/// `<data>` whose expression fails raises `error.execution` there.
struct LeftoverPolicy {
    raise_at_start: bool,
}

impl StatePolicy for LeftoverPolicy {
    type State = St;
    type Event = Ev;
    type History = NoHistory;
    type Payload = ();
    // docs/adr/0124: its events carry no data.
    type EventData<'e> = ();
    type Hal = sce_rust_runtime::StdHal;
    type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload>;
    type ExternalQueue = sce_rust_runtime::EventQueue<Self::Payload>;
    // It reads no person, and holds none (docs/adr/0116).
    type Principal = sce_rust_runtime::NoPrincipal;
    type ScheduledSendId = sce_rust_runtime::SceString;
    // No delayed send, no `<cancel>` and no `<donedata>`.
    type Scheduler = sce_rust_runtime::NoDelayedSends;
    type DoneData = sce_rust_runtime::NoDoneData;
    // Six flat states and no history: one transition is enabled at a time.
    type Workspace = Workspace<{ state_scratch(6) }, 1, 6, 0>;
    type RunStore = RunStore<{ state_words(6) }, 0, 0>;
    type Configuration = BoundedVec<St, 1>;
    type StartFailure = core::convert::Infallible;

    const NEEDS_DATA_MODEL_INIT: bool = true;

    const TABLES: &'static DocumentTables<'static> = &DocumentTables {
        states: &[
            StateRow::new(None, StateKind::Atomic, StateId(0), None),
            StateRow::new(None, StateKind::Atomic, StateId(1), None),
            StateRow::new(None, StateKind::Atomic, StateId(2), None),
            StateRow::new(None, StateKind::Atomic, StateId(3), None),
            StateRow::new(None, StateKind::Atomic, StateId(4), None),
            StateRow::new(None, StateKind::Final, StateId(5), None),
        ],
        histories: &[],
        transitions: &[
            // boot: eventless -> idle
            TransitionRow::new(Some(StateId(0)), Target::state(StateId(1)), false, false),
            // idle: finish -> done, raising leftover
            TransitionRow::new(Some(StateId(1)), Target::state(StateId(5)), false, true),
            // idle: leftover -> moved
            TransitionRow::new(Some(StateId(1)), Target::state(StateId(4)), false, false),
            // idle: spin -> spin_a
            TransitionRow::new(Some(StateId(1)), Target::state(StateId(2)), false, false),
            // spin_a: eventless -> spin_b
            TransitionRow::new(Some(StateId(2)), Target::state(StateId(3)), false, false),
            // spin_b: eventless -> spin_a
            TransitionRow::new(Some(StateId(3)), Target::state(StateId(2)), false, false),
            // <scxml initial="boot">
            TransitionRow::new(None, Target::state(StateId(0)), false, false),
        ],
        // Every transition has one target, which its row holds.
        targets: &[],
        initial: TransitionId(6),
        default_state: StateId(St::Boot as u16),
        null_event: EventId(Ev::Null as u16),
        error_events: &[],
        // Appendix D's sets computed as the appendix writes them, which serves
        // any document (docs/adr/0125).
        walk: &sce_rust_runtime::GENERAL_WALK,
        entry_rows: &[],
        entry_paths: &[],
        history: None,
        parallel: None,
        candidates: None,
        selection: None,
    };
    const STATES: &'static [St] = &[
        St::Boot,
        St::Idle,
        St::SpinA,
        St::SpinB,
        St::Moved,
        St::Done,
    ];
    const HISTORIES: &'static [NoHistory] = &[];
    const EVENTS: &'static [Ev] = &[Ev::Null, Ev::Finish, Ev::Leftover, Ev::Spin];

    fn state_id(state: Self::State) -> StateId {
        StateId(state as u16)
    }

    fn history_id(history: Self::History) -> HistoryId {
        match history {}
    }

    fn event_id(event: Self::Event) -> EventId {
        EventId(event as u16)
    }

    fn null_event() -> Self::Event {
        Ev::Null
    }

    fn get_event_name(event: Self::Event) -> &'static str {
        match event {
            Ev::Null => "",
            Ev::Finish => "finish",
            Ev::Leftover => "leftover",
            Ev::Spin => "spin",
        }
    }

    fn get_event_from_name(name: &str) -> Option<Self::Event> {
        match name {
            "finish" => Some(Ev::Finish),
            "leftover" => Some(Ev::Leftover),
            "spin" => Some(Ev::Spin),
            _ => None,
        }
    }

    fn get_state_name(state: Self::State) -> &'static str {
        match state {
            St::Boot => "boot",
            St::Idle => "idle",
            St::SpinA => "spin_a",
            St::SpinB => "spin_b",
            St::Moved => "moved",
            St::Done => "done",
        }
    }

    fn get_state_from_name(name: &str) -> Option<Self::State> {
        Self::STATES
            .iter()
            .copied()
            .find(|&state| Self::get_state_name(state) == name)
    }

    fn event_data<'a>(
        _held: &'a sce_rust_runtime::CurrentEventData<'_, Self>,
    ) -> Self::EventData<'a> {
    }

    fn initialize_data_model(
        &mut self,
        engine: &mut EngineState<Self>,
    ) -> Result<(), Self::StartFailure> {
        if self.raise_at_start {
            engine.raise(EventWithMetadata::new(Ev::Leftover));
        }
        Ok(())
    }

    fn execute_entry_actions(
        &mut self,
        _state: StateId,
        _event_data: Self::EventData<'_>,
        _engine: &mut EngineState<Self>,
        _is_default_entry: bool,
    ) {
    }

    fn execute_exit_actions(
        &mut self,
        _state: StateId,
        _event_data: Self::EventData<'_>,
        _engine: &mut EngineState<Self>,
    ) {
    }

    fn first_enabled_transition(
        &mut self,
        state: StateId,
        event: EventId,
        _event_data: Self::EventData<'_>,
        _engine: &mut EngineState<Self>,
    ) -> Option<TransitionId> {
        match (Self::state_of(state), Self::event_of(event)) {
            (St::Boot, Ev::Null) => Some(BOOT_ONWARD),
            (St::Idle, Ev::Finish) => Some(IDLE_ON_FINISH),
            (St::Idle, Ev::Leftover) => Some(IDLE_ON_LEFTOVER),
            (St::Idle, Ev::Spin) => Some(IDLE_ON_SPIN),
            (St::SpinA, Ev::Null) => Some(SPIN_A_ONWARD),
            (St::SpinB, Ev::Null) => Some(SPIN_B_ONWARD),
            _ => None,
        }
    }

    fn execute_transition_content(
        &mut self,
        transition: TransitionId,
        _event_data: Self::EventData<'_>,
        engine: &mut EngineState<Self>,
    ) {
        // `finish`'s transition raises `leftover` and enters the top-level
        // final: the run ends before its internal queue is read again.
        if transition == IDLE_ON_FINISH {
            engine.raise(EventWithMetadata::new(Ev::Leftover));
        }
    }
}

fn started() -> Engine<LeftoverPolicy> {
    let mut engine = Engine::<LeftoverPolicy>::new(LeftoverPolicy {
        raise_at_start: false,
    });
    let Ok(()) = engine.initialize();
    engine
}

#[test]
fn the_tables_keep_the_rules_the_procedures_assume() {
    assert_eq!(LeftoverPolicy::TABLES.check(), Ok(()));
}

/// A run that ended in a top-level final with an event it raised still queued
/// leaves that event to no one: started again, the machine takes `boot`'s
/// eventless transition and rests in `idle`, where `leftover` would have
/// moved it.
#[test]
fn a_new_run_is_delivered_none_of_the_events_an_ended_run_raised() {
    let mut engine = started();
    assert_eq!(engine.get_current_state(), St::Idle);
    engine.process_event(Ev::Finish);
    assert_eq!(engine.terminal_state(), Some(St::Done));

    let Ok(()) = engine.initialize();
    assert_eq!(
        engine.get_current_state(),
        St::Idle,
        "the new run took the event the ended run raised"
    );
    assert!(!engine.is_in_final_state());

    // The event is one the new run takes when it is its own.
    engine.process_event(Ev::Leftover);
    assert_eq!(engine.get_current_state(), St::Moved);
}

/// A run stopped inside a macrostep its budget cut short starts again with
/// the budget whole: the start's own macrostep takes `boot`'s eventless
/// transition and is not reported as stopped, and the count of macrosteps
/// stopped at the budget is kept.
#[test]
fn a_new_run_begins_its_macrostep_with_the_whole_budget() {
    let mut engine = started();
    engine.process_event(Ev::Spin);
    assert!(engine.last_macrostep_truncated());
    #[cfg(feature = "macrostep-diagnostics")]
    assert_eq!(engine.truncated_macrosteps(), 1);

    engine.stop();
    let Ok(()) = engine.initialize();
    assert_eq!(
        engine.get_current_state(),
        St::Idle,
        "the start's macrostep was refused by the budget the stopped run spent"
    );
    assert!(!engine.last_macrostep_truncated());
    #[cfg(feature = "macrostep-diagnostics")]
    assert_eq!(
        engine.truncated_macrosteps(),
        1,
        "the count is the engine's over its life"
    );
}

/// What a start raises while it initialises the datamodel is that run's own:
/// the start empties what an ended run left before the datamodel, so the event
/// is taken, at the first start and at a start after a run. The macrostep the
/// start begins takes `boot`'s eventless transition and then `leftover`, which
/// moves the machine from `idle` to `moved`.
#[test]
fn a_new_run_takes_what_its_own_start_raised() {
    let mut engine = Engine::<LeftoverPolicy>::new(LeftoverPolicy {
        raise_at_start: true,
    });
    let Ok(()) = engine.initialize();
    assert_eq!(
        engine.get_current_state(),
        St::Moved,
        "the first start dropped the event its datamodel raised"
    );

    engine.stop();
    let Ok(()) = engine.initialize();
    assert_eq!(
        engine.get_current_state(),
        St::Moved,
        "a start after a run dropped the event its own datamodel raised"
    );
}
