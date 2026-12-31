// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a compiled machine at rest is put down as (docs/adr/0252): how large the
// value is, that its constant first value is what a start leaves, when a machine
// has no such value and why, and what a machine taken up from one is.
//
// That a machine put down and taken up between every two calls runs as one that
// never is stands in a_compiled_machine_runs_as_its_engine_does.rs, over every
// document of its walk that has a value.
//
// An action cannot put down the machine that runs it: every call borrows the
// machine whole and exclusively for as long as its actions run, and `held` needs a
// borrow. So there is no answer to test for it.
//
// Fixtures: tests/integration/static_class/{bench_rig,door_minder,eventless_budget,
//   history_in_region,in_beside_data,raise_at_end}.scxml.
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::mem::{align_of, size_of};

use sce_rust_runtime::compiled::LentHost;
use sce_rust_runtime::{NotAtRest, SceClock, StatePolicy};
use sce_rust_tests::integration::bench_rig::{
    BenchRigActionsCall, BenchRigEvent, BenchRigHeld, BenchRigMachine, BenchRigPieceCountedRef,
    BenchRigPolicy, BenchRigState, RecordingBenchRigActions, BENCH_RIG_HELD_BYTES,
};
use sce_rust_tests::integration::door_minder::{
    DoorMinderActions, DoorMinderHeld, DoorMinderMachine, DoorMinderPolicy, DOOR_MINDER_HELD_BYTES,
};
use sce_rust_tests::integration::eventless_budget::{
    EventlessBudgetEvent, EventlessBudgetMachine, EventlessBudgetPolicy, EventlessBudgetState,
};
use sce_rust_tests::integration::history_in_region::{
    HistoryInRegionHeld, HistoryInRegionPolicy, HistoryInRegionRun, RecordingHistoryInRegionActions,
};
use sce_rust_tests::integration::in_beside_data::{
    InBesideDataHeld, InBesideDataMachine, InBesideDataPolicy,
};
use sce_rust_tests::integration::raise_at_end::{
    RaiseAtEndEvent, RaiseAtEndPolicy, RaiseAtEndRun, RecordingRaiseAtEndActions,
};

/// A rig of a host that records the duties and performs none.
fn rig() -> BenchRigMachine<RecordingBenchRigActions> {
    BenchRigMachine::new(BenchRigPolicy::new_simulated(
        RecordingBenchRigActions::default(),
    ))
}

/// A door that is shut.
struct Shut;

impl DoorMinderActions for Shut {
    fn note_shut(&mut self) {}

    fn complain(&mut self) {}

    fn open(&self) -> bool {
        false
    }
}

#[test]
fn a_machine_of_flags_and_counts_is_put_down_as_a_few_bytes() {
    // Regions of three and four atomic states, which of the two active ones is
    // the current one, nine bools and two uint8s: 2 + 2 + 1 + 9 + 16 bits.
    assert_eq!(size_of::<BenchRigHeld>(), 4);
    assert_eq!(size_of::<BenchRigHeld>(), BENCH_RIG_HELD_BYTES);
    assert_eq!(align_of::<BenchRigHeld>(), 1, "it packs into any row");
    // One of two atomic states, for a run does not rest in the third, and every
    // variable at the width of its type: 1 + 64 + 16 + 64 + 2 + 9 + 3 + 16 bits.
    assert_eq!(size_of::<DoorMinderHeld>(), 22);
    assert_eq!(size_of::<DoorMinderHeld>(), DOOR_MINDER_HELD_BYTES);
    // It is a value of its own: copied, shared between threads, and naming no
    // host.
    fn is_a_plain_value<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>() {}
    is_a_plain_value::<BenchRigHeld>();
    is_a_plain_value::<DoorMinderHeld>();
    // A table of rows is written as a constant.
    const ROWS: [BenchRigHeld; 8] = [BenchRigHeld::INITIAL; 8];
    assert_eq!(size_of_val(&ROWS), 32);
}

#[test]
fn the_constant_first_value_is_what_a_start_leaves() {
    let mut machine = rig();
    let Ok(()) = machine.initialize();
    assert_eq!(machine.held(), Ok(BenchRigHeld::INITIAL));
    assert!(
        machine.actions().calls().is_empty(),
        "the start ran no content for the constant to skip"
    );

    let mut machine = DoorMinderMachine::new(DoorMinderPolicy::new(Shut));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.held(), Ok(DoorMinderHeld::INITIAL));

    let mut machine = InBesideDataMachine::new(InBesideDataPolicy::new());
    let Ok(()) = machine.initialize();
    assert_eq!(machine.held(), Ok(InBesideDataHeld::INITIAL));

    // A `<history>` has recorded nothing.
    let mut run = HistoryInRegionRun::new(HistoryInRegionPolicy::new(LentHost));
    let Ok(()) = run.initialize_in(&mut RecordingHistoryInRegionActions::default());
    assert_eq!(run.held(), Ok(HistoryInRegionHeld::INITIAL));
}

#[test]
fn a_machine_that_is_not_between_two_events_of_its_run_says_why() {
    // It was never started; it was stopped.
    let mut machine = rig();
    assert_eq!(machine.held(), Err(NotAtRest::NotRunning));
    let Ok(()) = machine.initialize();
    assert!(machine.held().is_ok());
    machine.stop();
    assert_eq!(machine.held(), Err(NotAtRest::NotRunning));

    // Its run ended, with an event it raised still queued; a new start puts it
    // at rest again.
    let mut host = RecordingRaiseAtEndActions::default();
    let mut run = RaiseAtEndRun::new(RaiseAtEndPolicy::new(LentHost));
    let Ok(()) = run.initialize_in(&mut host);
    let first = run.held().expect("the machine is at rest");
    run.process_event_in(RaiseAtEndEvent::Finish, &mut host);
    assert_eq!(run.held(), Err(NotAtRest::Ended));
    let Ok(()) = run.initialize_in(&mut host);
    assert_eq!(run.held(), Ok(first));

    // Its macrostep was stopped at its budget with an eventless transition still
    // enabled: a value of it would be a configuration the next event is not taken
    // against. The machine itself goes on, and once an event leaves the loop it is
    // at rest.
    let mut machine = EventlessBudgetMachine::new(EventlessBudgetPolicy::new());
    let Ok(()) = machine.initialize();
    let idle = machine.held().expect("the machine is at rest");
    machine.process_event(EventlessBudgetEvent::Spin);
    assert!(machine.last_macrostep_truncated());
    assert_eq!(machine.held(), Err(NotAtRest::CutOff));
    machine.process_event(EventlessBudgetEvent::Reset);
    assert_eq!(machine.get_current_state(), EventlessBudgetState::Idle);
    assert_eq!(machine.held(), Ok(idle));
}

#[test]
fn a_machine_taken_up_runs_on_and_is_no_start() {
    let mut machine = rig();
    let Ok(()) = machine.initialize();
    machine.process_event(BenchRigEvent::Load);
    machine.process_piece_counted_with(BenchRigPieceCountedRef { weight: 9 });
    machine.process_event(BenchRigEvent::Clear);
    assert_eq!(machine.discarded_external_events(), 1);
    let held = machine.held().expect("the machine is at rest");
    // It is left as it was, so its host is read after it was put down.
    assert_eq!(machine.actions().calls().len(), 3);

    // The one taken up runs, has run nothing, and has counted nothing. A host that
    // simulates the duties is handed through the door that says so (docs/adr/0038).
    let mut again = BenchRigMachine::from_held_simulated(held, RecordingBenchRigActions::default());
    assert!(again.is_running());
    assert!(again.actions().calls().is_empty());
    assert_eq!(again.discarded_external_events(), 0);
    assert_eq!(again.get_active_states(), machine.get_active_states());
    assert_eq!(again.get_current_state(), machine.get_current_state());
    again.process_event(BenchRigEvent::CoverOpen);
    assert_eq!(again.actions().calls(), [BenchRigActionsCall::StopMotor]);
    assert!(again.is_active(BenchRigState::Parked) && again.is_active(BenchRigState::Dark));

    // Two machines at rest alike are equal, whatever led to them, and one that is
    // not is another value.
    let parked = again.held().expect("the machine is at rest");
    assert_ne!(parked, held);
    let mut other = rig();
    let Ok(()) = other.initialize();
    other.process_event(BenchRigEvent::Load);
    other.process_piece_counted_with(BenchRigPieceCountedRef { weight: 200 });
    other.process_event(BenchRigEvent::Pause);
    other.process_event(BenchRigEvent::Pause);
    other.process_event(BenchRigEvent::CoverOpen);
    assert_eq!(other.held(), Ok(parked));
}

#[test]
fn a_machine_taken_up_has_no_session_id() {
    let mut machine = InBesideDataMachine::new(InBesideDataPolicy::new());
    let Ok(()) = machine.initialize();
    assert!(!machine.policy().own_session_id().is_empty());
    let again = InBesideDataMachine::from_held(InBesideDataHeld::INITIAL);
    assert_eq!(again.policy().own_session_id(), "");
}

#[test]
fn a_machine_that_samples_its_turn_is_taken_up_on_its_hosts_clock() {
    let machine =
        DoorMinderMachine::from_held(DoorMinderHeld::INITIAL, SceClock::Manual(7_000), Shut);
    assert_eq!(machine.now_us(), 7_000);
    assert_eq!(machine.next_ready_at(), None, "it arms nothing");
}
