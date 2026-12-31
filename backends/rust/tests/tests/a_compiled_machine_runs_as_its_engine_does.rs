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
// A document whose machine can be lent its host by each call is printed with
// that run too (`<Machine>Run`, docs/adr/0235), and is driven a third time,
// as that run beside the host each call lends it, against the engine: the
// walk and the seeded runs must show what they showed of the machine that
// owns its host, call for call.
//
// A document whose machine at rest is a small value (`<Machine>Held`,
// docs/adr/0252) is driven once more, the machine put down after every call and
// taken up before the next, against the engine that is never put down. The two
// must show the same after every call, the counts of the machines let go taken
// together with those of the one that is there; each published variable must read
// the same from the value as from the policy; and a machine that is not started,
// is stopped or has ended must say which.
//
// The documents: the consumer-shaped session of the class, whose every effect
// is a host call, the flat and nested lifecycles of integration_resources,
// which reach the selection rules with no content at all, and two scouting
// machines whose guards read the typed payload of the event their transition
// takes (docs/adr/0168, stage 2). Those two are told their events with no data
// and with data lent for the call, within its bound and past it, so the door
// a delivery meets (docs/adr/0086, section 4.2; docs/adr/0124, D2) is held to
// the engine's in both of its answers: nothing taken in a refused delivery's
// place, and the document's `error.execution` taken there, answered or
// counted as unhandled. One document outside the class is held to be printed
// over its tables alone.
//
// Three documents of the class keep time (docs/adr/0168, stage 2): a lease
// re-armed lazily from an input and the turn's instant (docs/adr/0172), a
// keep-alive that re-arms itself and is cancelled on exit, and a settle timer
// whose cancel races a due event, and the settle timer of integration_resources
// that holds every channel's scheduler to the same race. Both forms run on a
// manual clock from 0 and
// are told the same events, ticks, advances of the clock and words of the
// host's row, and after every call they must show, besides the above, the same
// instant, the same next deadline and wait for it, and the same count of steps
// taken before any tick; the reads of the host's input are host calls, so the
// turns that read it are compared too.
//
// A second lease reads its length as an input too, declared within the largest
// delay (docs/adr/0172, D1a): its host answers it in the runtime's ranged integer,
// and the two forms are held alike over it as over the lease above.
//
// Two documents keep each delayed send in a slot of the machine's own, for none
// is armed while it waits (docs/adr/0168, the amendment of 2026-12-17), as the
// keep-alive does: four sends in three slots, two of them due at one instant, and
// a lease beside a keep-alive, armed by a compound state over four inputs and
// ended by each of its children. The engine keeps the same sends in its scheduler,
// so the two forms are held to the same deadlines, and to take what is due in the
// same order.
//
// Two documents ask `In()` (the same amendment): in guards of a compound state, in
// the content of transitions, of entries and of exits, and beside a variable. The
// engine asks its configuration and the printed body has the answer written in.
//
// Six documents of the class complete Appendix D's macrostep (docs/adr/0168,
// stage 2): an eventless chain, events raised and answered in the turn that
// raised them, in the order raised, a raise inside an eventless transition, an
// eventless transition a raised event's content enables, an eventless loop the
// macrostep's budget stops, whose two forms must also show the same answers
// about the macrosteps stopped at the budget, and a run that ends with an event
// it raised still queued, which a new start delivers to neither form. One
// document whose internal queue has no proven depth is held to be printed over
// its tables.
//
// Four documents of the class enter a <final> below a state or carry
// <donedata> (docs/adr/0168, stage 2, step 4): a final whose done event is
// raised after what its transition's content and its own <onentry> raised, and
// taken in that order; a chain of done events, the transition on one entering
// another final; <donedata> by params, by a <content expr> and by inline
// content on finals below a state, with a guard on the done event reading what
// the final's <onentry> wrote; and <donedata> on top-level finals, which both
// forms keep as the run's done data and must show alike after every call,
// across a new start too. One document whose <donedata> can fail is held to be
// printed over its tables.
//
// Four documents of the class invoke child sessions (docs/adr/0168, stage 2,
// step 5), each child an Engine of its own document in both forms of its
// parent: a child heard from as it starts and as it ends, handed an argument
// and named by the id its start writes; children cancelled by the exit of
// their state, after they started and before; a child talked to, forwarded a
// copy of every external event and ticked on its parent's manual clock, whose
// deadline is its parent's, with sends to it once it ended raising
// error.communication, answered in one state and counted as unhandled in
// another, and whose word ends its parent's run while another of its words
// waits, counted as never looked at; and children started in the order their states were entered. Both
// forms run on a manual clock from 0, and after every call they must show the
// same instant, deadlines and counts besides the host calls. One document
// whose invocation's argument can fail as its child starts is held to be
// printed over its tables.
//
// Five documents of the class have a <parallel> or a <history>
// (docs/adr/0168, stage 3), whose printed body keeps the configuration as a
// set of bits and what each <history> recorded as another: two regions taking
// one event in one microstep, the events their contents raise taken in the
// order raised; a region's transition against one that leaves its
// <parallel>, each way Appendix D's removeConflictingTransitions settles it; a
// <parallel> its regions complete, whose done event follows its last region's,
// and a run that ends there after; a shallow and a deep <history> of one
// state, each restored and each taking its default before it recorded; and a
// <history> inside a region, whose default transition's content runs after
// its parent's entry. After every call the two forms must also show the same
// active states, by which the walk over every reachable pair tells two
// configurations with one current state apart.
//
// Two documents are written for the machine put down (docs/adr/0252): a bench rig
// of two regions, flags and counts, whose effects are duties, driven as the
// machine that owns a performing host; and a door's minder with a value of each
// width, which reads an input and the turn's instant and arms nothing.
//
// Fixtures: tests/integration/static_class/{reactive_session,payload_scout,
// payload_scout_answered,lease_keeper,lease_ranged,keep_alive,settle_timer,
// eventless_chain,raise_in_turn,eventless_raise,eventless_after_raise,
// eventless_budget,raise_at_end,raise_unproven,done_in_order,done_chain,
// done_nested_data,done_top_data,done_data_fails,invoke_done,invoke_cancel,
// invoke_talk,invoke_order,invoke_argument_fails,regions_step_together,
// region_preempts_leaving,parallel_completes,history_restores,
// history_in_region,due_slots,lease_and_beat,in_ladder,
// in_beside_data,bench_rig,door_minder}.scxml and
// integration_resources/{flat_lifecycle,nested_lifecycle,
// late_tick_honours_cancel}/*.scxml.
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::compiled::LentHost;
use sce_rust_runtime::{
    ActionRealization, Engine, MachineForm, NotAtRest, RangedU64, SceClock, StatePolicy,
    TransitionTaken,
};
use sce_rust_tests::integration::bench_rig::{
    BenchRigActions, BenchRigHeld, BenchRigInject, BenchRigMachine, BenchRigPieceCountedRef,
    BenchRigPolicy, BenchRigState, BENCH_RIG_FORM,
};
use sce_rust_tests::integration::done_chain::{
    DoneChainActionsCall, DoneChainHeld, DoneChainMachine, DoneChainPolicy, DoneChainRun,
    DoneChainState, RecordingDoneChainActions, DONE_CHAIN_FORM,
};
use sce_rust_tests::integration::done_data_fails::DONE_DATA_FAILS_FORM;
use sce_rust_tests::integration::done_in_order::{
    DoneInOrderActionsCall, DoneInOrderHeld, DoneInOrderMachine, DoneInOrderPolicy, DoneInOrderRun,
    DoneInOrderState, RecordingDoneInOrderActions, DONE_IN_ORDER_FORM,
};
use sce_rust_tests::integration::done_nested_data::{
    DoneNestedDataActionsCall, DoneNestedDataMachine, DoneNestedDataPolicy, DoneNestedDataRun,
    DoneNestedDataState, RecordingDoneNestedDataActions, DONE_NESTED_DATA_FORM,
};
use sce_rust_tests::integration::done_top_data::{
    DoneTopDataActionsCall, DoneTopDataMachine, DoneTopDataPolicy, DoneTopDataRun,
    DoneTopDataState, RecordingDoneTopDataActions, DONE_TOP_DATA_FORM,
};
use sce_rust_tests::integration::door_minder::{
    DoorMinderActions, DoorMinderDoorFaultEnum as DoorFault, DoorMinderHeld, DoorMinderMachine,
    DoorMinderPolicy, DoorMinderRun, DoorMinderState, DOOR_MINDER_FORM,
};
use sce_rust_tests::integration::due_slots::{
    DueSlotsActionsCall, DueSlotsMachine, DueSlotsPolicy, DueSlotsRun, DueSlotsState,
    RecordingDueSlotsActions, DUE_SLOTS_DUE_SLOTS, DUE_SLOTS_FORM,
};
use sce_rust_tests::integration::eventless_after_raise::{
    EventlessAfterRaiseActionsCall, EventlessAfterRaiseHeld, EventlessAfterRaiseMachine,
    EventlessAfterRaisePolicy, EventlessAfterRaiseRun, EventlessAfterRaiseState,
    RecordingEventlessAfterRaiseActions, EVENTLESS_AFTER_RAISE_FORM,
};
use sce_rust_tests::integration::eventless_budget::{
    EventlessBudgetMachine, EventlessBudgetPolicy, EventlessBudgetState, EVENTLESS_BUDGET_FORM,
};
use sce_rust_tests::integration::eventless_chain::{
    EventlessChainActionsCall, EventlessChainHeld, EventlessChainMachine, EventlessChainPolicy,
    EventlessChainRun, EventlessChainState, RecordingEventlessChainActions, EVENTLESS_CHAIN_FORM,
};
use sce_rust_tests::integration::eventless_macrostep_is_bounded::EVENTLESS_MACROSTEP_IS_BOUNDED_FORM;
use sce_rust_tests::integration::eventless_raise::{
    EventlessRaiseActionsCall, EventlessRaiseHeld, EventlessRaiseMachine, EventlessRaisePolicy,
    EventlessRaiseRun, EventlessRaiseState, RecordingEventlessRaiseActions, EVENTLESS_RAISE_FORM,
};
use sce_rust_tests::integration::flat_lifecycle::{
    FlatLifecycleHeld, FlatLifecycleMachine, FlatLifecyclePolicy, FLAT_LIFECYCLE_FORM,
};
use sce_rust_tests::integration::history_in_region::{
    HistoryInRegionActionsCall, HistoryInRegionHeld, HistoryInRegionMachine, HistoryInRegionPolicy,
    HistoryInRegionRun, HistoryInRegionState, RecordingHistoryInRegionActions,
    HISTORY_IN_REGION_FORM,
};
use sce_rust_tests::integration::history_restores::{
    HistoryRestoresActionsCall, HistoryRestoresHeld, HistoryRestoresMachine, HistoryRestoresPolicy,
    HistoryRestoresRun, HistoryRestoresState, RecordingHistoryRestoresActions,
    HISTORY_RESTORES_FORM,
};
use sce_rust_tests::integration::in_beside_data::{
    InBesideDataHeld, InBesideDataMachine, InBesideDataPolicy, InBesideDataState,
    IN_BESIDE_DATA_FORM,
};
use sce_rust_tests::integration::in_ladder::{
    InLadderHeld, InLadderMachine, InLadderPolicy, InLadderState, IN_LADDER_FORM,
};
use sce_rust_tests::integration::invoke_argument_fails::INVOKE_ARGUMENT_FAILS_FORM;
use sce_rust_tests::integration::invoke_cancel::{
    InvokeCancelActionsCall, InvokeCancelMachine, InvokeCancelPolicy, InvokeCancelState,
    RecordingInvokeCancelActions, INVOKE_CANCEL_FORM,
};
use sce_rust_tests::integration::invoke_done::{
    InvokeDoneActionsCall, InvokeDoneMachine, InvokeDonePolicy, InvokeDoneState,
    RecordingInvokeDoneActions, INVOKE_DONE_FORM,
};
use sce_rust_tests::integration::invoke_order::{
    InvokeOrderActionsCall, InvokeOrderMachine, InvokeOrderPolicy, InvokeOrderState,
    RecordingInvokeOrderActions, INVOKE_ORDER_FORM,
};
use sce_rust_tests::integration::invoke_talk::{
    InvokeTalkActionsCall, InvokeTalkMachine, InvokeTalkPolicy, InvokeTalkState,
    RecordingInvokeTalkActions, INVOKE_TALK_FORM,
};
use sce_rust_tests::integration::keep_alive::{
    KeepAliveActionsCall, KeepAliveMachine, KeepAlivePolicy, KeepAliveRun, KeepAliveState,
    RecordingKeepAliveActions, KEEP_ALIVE_DUE_SLOTS, KEEP_ALIVE_FORM,
};
use sce_rust_tests::integration::late_tick_honours_cancel::{
    LateTickHonoursCancelMachine, LateTickHonoursCancelPolicy, LateTickHonoursCancelState,
    LATE_TICK_HONOURS_CANCEL_FORM,
};
use sce_rust_tests::integration::lease_and_beat::{
    LeaseAndBeatActions, LeaseAndBeatMachine, LeaseAndBeatPolicy, LeaseAndBeatRun,
    LeaseAndBeatState, LEASE_AND_BEAT_DUE_SLOTS, LEASE_AND_BEAT_FORM,
};
use sce_rust_tests::integration::lease_keeper::{
    LeaseKeeperActions, LeaseKeeperMachine, LeaseKeeperPolicy, LeaseKeeperRun, LeaseKeeperState,
    LEASE_KEEPER_FORM,
};
use sce_rust_tests::integration::lease_ranged::{
    LeaseRangedActions, LeaseRangedMachine, LeaseRangedPolicy, LeaseRangedRun, LeaseRangedState,
    LEASE_RANGED_FORM,
};
use sce_rust_tests::integration::lease_unproven::LEASE_UNPROVEN_FORM;
use sce_rust_tests::integration::lease_unranged::LEASE_UNRANGED_FORM;
use sce_rust_tests::integration::nested_lifecycle::{
    NestedLifecycleHeld, NestedLifecycleMachine, NestedLifecyclePolicy, NESTED_LIFECYCLE_FORM,
};
use sce_rust_tests::integration::parallel_completes::{
    ParallelCompletesActionsCall, ParallelCompletesHeld, ParallelCompletesMachine,
    ParallelCompletesPolicy, ParallelCompletesRun, ParallelCompletesState,
    RecordingParallelCompletesActions, PARALLEL_COMPLETES_FORM,
};
use sce_rust_tests::integration::payload_scout::{
    PayloadScoutActionsCall, PayloadScoutEventData, PayloadScoutHeld, PayloadScoutInject,
    PayloadScoutMachine, PayloadScoutPolicy, PayloadScoutRun, PayloadScoutScoutStartRef,
    PayloadScoutState, RecordingPayloadScoutActions, PAYLOAD_SCOUT_FORM,
};
use sce_rust_tests::integration::payload_scout_answered::{
    PayloadScoutAnsweredActionsCall, PayloadScoutAnsweredEventData, PayloadScoutAnsweredHeld,
    PayloadScoutAnsweredInject, PayloadScoutAnsweredMachine, PayloadScoutAnsweredPolicy,
    PayloadScoutAnsweredRun, PayloadScoutAnsweredScoutStartRef, PayloadScoutAnsweredState,
    RecordingPayloadScoutAnsweredActions, PAYLOAD_SCOUT_ANSWERED_FORM,
};
use sce_rust_tests::integration::raise_at_end::{
    RaiseAtEndActionsCall, RaiseAtEndHeld, RaiseAtEndMachine, RaiseAtEndPolicy, RaiseAtEndRun,
    RaiseAtEndState, RecordingRaiseAtEndActions, RAISE_AT_END_FORM,
};
use sce_rust_tests::integration::raise_in_turn::{
    RaiseInTurnActionsCall, RaiseInTurnHeld, RaiseInTurnMachine, RaiseInTurnPolicy, RaiseInTurnRun,
    RaiseInTurnState, RecordingRaiseInTurnActions, RAISE_IN_TURN_FORM,
};
use sce_rust_tests::integration::raise_unproven::RAISE_UNPROVEN_FORM;
use sce_rust_tests::integration::reactive_session::{
    ReactiveSessionActionsCall, ReactiveSessionHeld, ReactiveSessionMachine, ReactiveSessionPolicy,
    ReactiveSessionRun, RecordingReactiveSessionActions, REACTIVE_SESSION_FORM,
};
use sce_rust_tests::integration::region_preempts_leaving::{
    RecordingRegionPreemptsLeavingActions, RegionPreemptsLeavingActionsCall,
    RegionPreemptsLeavingHeld, RegionPreemptsLeavingMachine, RegionPreemptsLeavingPolicy,
    RegionPreemptsLeavingRun, RegionPreemptsLeavingState, REGION_PREEMPTS_LEAVING_FORM,
};
use sce_rust_tests::integration::regions_step_together::{
    RecordingRegionsStepTogetherActions, RegionsStepTogetherActionsCall, RegionsStepTogetherHeld,
    RegionsStepTogetherMachine, RegionsStepTogetherPolicy, RegionsStepTogetherRun,
    RegionsStepTogetherState, REGIONS_STEP_TOGETHER_FORM,
};
use sce_rust_tests::integration::settle_timer::{
    RecordingSettleTimerActions, SettleTimerActionsCall, SettleTimerMachine, SettleTimerPolicy,
    SettleTimerRun, SettleTimerState, SETTLE_TIMER_FORM,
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
    unhandled: u32,
    last_unhandled: Option<E>,
    /// What a machine that keeps time shows of it; `None` for one that keeps
    /// none.
    time: Option<Clock>,
    /// Every active state, in document order, of a machine whose document has
    /// a `<parallel>` or a `<history>` (docs/adr/0168, stage 3); `None` for
    /// one whose configuration is its current state and that state's
    /// ancestors.
    configuration: Option<Vec<S>>,
}

/// What a machine that keeps time shows a host of it: its instant, when its
/// earliest delayed event comes due and how long until then, and how many
/// events it was told before any tick (docs/adr/0168, stage 2; docs/adr/0172,
/// D5).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Clock {
    now_ms: u64,
    next_ready_at: Option<u64>,
    until_next: Option<u64>,
    unattended: u32,
}

/// The `Clock` of `$m`, a machine that keeps time: one spelling for both
/// forms, each call resolving on the type it is made on.
macro_rules! clock_of {
    ($m:expr) => {
        Clock {
            now_ms: $m.now_ms(),
            next_ready_at: $m.next_ready_at(),
            until_next: $m.time_until_next_scheduled_ms(),
            unattended: $m.unattended_scheduler_steps(),
        }
    };
}

/// How one form of one document is built, driven and read. `I` is what a
/// host hands it: an event, or an event with data.
struct Form<M, S, E, C, I> {
    build: fn() -> M,
    initialize: fn(&mut M),
    tell: fn(&mut M, I),
    stop: fn(&mut M),
    seen: fn(&M) -> Seen<S, E, C>,
    observe: fn(&mut M, Log<S>),
}

/// The `Form` of a machine of type `$machine` built by `$build`, whose host
/// calls so far `$calls` reads from `$m`, and which is told what a host hands
/// it by `$tell`, or, without one, told an event with no data; for a machine
/// that keeps time, `$time` reads its `Clock` from `$t`; for one whose
/// document has a `<parallel>` or a `<history>`, `$active` reads its active
/// states from `$a`. One spelling for both forms: each call resolves on the
/// type it is made on, `Engine` or the printed body.
macro_rules! form {
    ($machine:ty, $build:expr, |$m:ident| $calls:expr) => {
        form!($machine, $build, |$m| $calls, |machine, event| {
            machine.process_event(event)
        })
    };
    ($machine:ty, $build:expr, |$m:ident| $calls:expr, $tell:expr) => {
        form!($machine, $build, |$m| $calls, $tell, |_untimed| None)
    };
    ($machine:ty, $build:expr, |$m:ident| $calls:expr, $tell:expr, |$t:ident| $time:expr) => {
        form!(
            $machine,
            $build,
            |$m| $calls,
            $tell,
            |$t| $time,
            |_unconfigured| None
        )
    };
    (
        $machine:ty,
        $build:expr,
        |$m:ident| $calls:expr,
        $tell:expr,
        |$t:ident| $time:expr,
        |$a:ident| $active:expr
    ) => {
        form!(
            $machine,
            $build,
            |$m| $calls,
            $tell,
            |$t| $time,
            |$a| $active,
            |machine| {
                let Ok(()) = machine.initialize();
            },
            |machine| machine.stop()
        )
    };
    (
        $machine:ty,
        $build:expr,
        |$m:ident| $calls:expr,
        $tell:expr,
        |$t:ident| $time:expr,
        |$a:ident| $active:expr,
        $initialize:expr,
        $stop:expr
    ) => {
        Form::<$machine, _, _, _, _> {
            build: || $build,
            initialize: $initialize,
            tell: $tell,
            stop: $stop,
            seen: |$m| Seen {
                calls: $calls,
                state: $m.get_current_state(),
                ended: $m.is_in_final_state(),
                discarded: $m.discarded_external_events(),
                last_discarded: $m.last_discarded_event(),
                unseen: $m.unseen_external_events(),
                last_unseen: $m.last_unseen_event(),
                unhandled: $m.unhandled_error_events(),
                last_unhandled: $m.last_unhandled_error(),
                time: {
                    let $t = $m;
                    $time
                },
                configuration: {
                    let $a = $m;
                    $active
                },
            },
            observe: |machine, log| {
                machine.set_transition_observer(move |taken| {
                    log.lock().expect("the log is not poisoned").push(taken)
                })
            },
        }
    };
}

/// A machine's run lent its host by each call (docs/adr/0235), kept beside
/// the host a test lends it: the run names no host, and each call borrows the
/// host for that call alone. It reads as its run reads.
struct Lent<R, H> {
    run: R,
    host: H,
}

impl<R, H> std::ops::Deref for Lent<R, H> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.run
    }
}

impl<R, H> std::ops::DerefMut for Lent<R, H> {
    fn deref_mut(&mut self) -> &mut R {
        &mut self.run
    }
}

/// The run `$run` (`<Machine>Run`) over a policy built by `$policy::new`,
/// beside `$host`, the host each call lends it.
macro_rules! lent {
    ($run:ident, $policy:ident, $host:expr) => {
        Lent {
            run: $run::new($policy::new(LentHost)),
            host: $host,
        }
    };
}

/// The `Form` of `$run`, a machine's run lent `$host` by each call
/// (docs/adr/0235), built by `$build` and read and told as `form!` reads and
/// tells a machine, `$m` being the `Lent` that holds both: each call that
/// runs content is the run's `_in` call, lent the host the `Lent` holds.
macro_rules! lent_form {
    ($run:ty, $host:ty, $build:expr, |$m:ident| $calls:expr) => {
        lent_form!(
            $run,
            $host,
            $build,
            |$m| $calls,
            |lent: &mut Lent<$run, $host>, event| lent.run.process_event_in(event, &mut lent.host)
        )
    };
    ($run:ty, $host:ty, $build:expr, |$m:ident| $calls:expr, $tell:expr) => {
        lent_form!($run, $host, $build, |$m| $calls, $tell, |_untimed| None)
    };
    ($run:ty, $host:ty, $build:expr, |$m:ident| $calls:expr, $tell:expr, |$t:ident| $time:expr) => {
        lent_form!(
            $run,
            $host,
            $build,
            |$m| $calls,
            $tell,
            |$t| $time,
            |_unconfigured| None
        )
    };
    (
        $run:ty,
        $host:ty,
        $build:expr,
        |$m:ident| $calls:expr,
        $tell:expr,
        |$t:ident| $time:expr,
        |$a:ident| $active:expr
    ) => {
        form!(
            Lent<$run, $host>,
            $build,
            |$m| $calls,
            $tell,
            |$t| $time,
            |$a| $active,
            |lent| {
                let Ok(()) = lent.run.initialize_in(&mut lent.host);
            },
            |lent| lent.run.stop_in(&mut lent.host)
        )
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

/// A machine whose state at rest is a small value (docs/adr/0252), as the walk
/// puts it down and takes it up: the `held` and the `from_held` its generated
/// type has, and the variables its document publishes.
trait PutDown {
    /// What the machine is put down as.
    type Held: Copy + PartialEq + Debug;

    /// The machine put down.
    fn held(&self) -> Result<Self::Held, NotAtRest>;

    /// The machine becomes the one taken up from `held`, beside the host it
    /// had.
    fn take_up(&mut self, held: Self::Held);

    /// Each published variable reads the same from `held` as from the machine's
    /// policy.
    fn reads_as(&self, held: Self::Held);
}

/// `PutDown` for the run `$run` lent `$host` by each call, or for the machine
/// `$machine` of a document with no host, put down as `$held`, whose published
/// variables are `$reader`s.
macro_rules! puts_down {
    (lent $run:ident, $host:ty, $held:ident $(, $reader:ident)*) => {
        puts_down!(
            @ Lent<$run, $host>, $held, |machine| machine.run,
            |held| $run::from_held(held, LentHost) $(, $reader)*
        );
    };
    ($machine:ident, $held:ident $(, $reader:ident)*) => {
        puts_down!(
            @ $machine, $held, |machine| *machine,
            |held| $machine::from_held(held) $(, $reader)*
        );
    };
    (
        @ $form:ty, $held:ident, |$m:ident| $place:expr,
        |$h:ident| $taken_up:expr $(, $reader:ident)*
    ) => {
        impl PutDown for $form {
            type Held = $held;

            fn held(&self) -> Result<$held, NotAtRest> {
                let $m = self;
                $place.held()
            }

            fn take_up(&mut self, $h: $held) {
                let $m = self;
                $place = $taken_up;
            }

            fn reads_as(&self, _held: $held) {
                $(
                    assert_eq!(
                        _held.$reader(),
                        self.policy().$reader(),
                        stringify!($reader)
                    );
                )*
            }
        }
    };
}

puts_down!(lent ReactiveSessionRun, RecordingReactiveSessionActions, ReactiveSessionHeld);
puts_down!(lent PayloadScoutRun, RecordingPayloadScoutActions, PayloadScoutHeld);
puts_down!(lent PayloadScoutAnsweredRun, RecordingPayloadScoutAnsweredActions, PayloadScoutAnsweredHeld);
puts_down!(lent EventlessChainRun, RecordingEventlessChainActions, EventlessChainHeld);
puts_down!(lent RaiseInTurnRun, RecordingRaiseInTurnActions, RaiseInTurnHeld);
puts_down!(lent EventlessRaiseRun, RecordingEventlessRaiseActions, EventlessRaiseHeld);
puts_down!(lent EventlessAfterRaiseRun, RecordingEventlessAfterRaiseActions, EventlessAfterRaiseHeld);
puts_down!(lent RaiseAtEndRun, RecordingRaiseAtEndActions, RaiseAtEndHeld);
puts_down!(lent DoneInOrderRun, RecordingDoneInOrderActions, DoneInOrderHeld);
puts_down!(lent DoneChainRun, RecordingDoneChainActions, DoneChainHeld);
puts_down!(lent RegionsStepTogetherRun, RecordingRegionsStepTogetherActions, RegionsStepTogetherHeld);
puts_down!(lent RegionPreemptsLeavingRun, RecordingRegionPreemptsLeavingActions, RegionPreemptsLeavingHeld);
puts_down!(lent ParallelCompletesRun, RecordingParallelCompletesActions, ParallelCompletesHeld);
puts_down!(lent HistoryRestoresRun, RecordingHistoryRestoresActions, HistoryRestoresHeld);
puts_down!(lent HistoryInRegionRun, RecordingHistoryInRegionActions, HistoryInRegionHeld);
puts_down!(FlatLifecycleMachine, FlatLifecycleHeld);
puts_down!(NestedLifecycleMachine, NestedLifecycleHeld);
puts_down!(
    InLadderMachine,
    InLadderHeld,
    climbing_enters_with_low,
    climbing_exits_with_a_child,
    low_enters_in_climbing,
    low_exits_in_low,
    leaves_in_climbing,
    rung
);
puts_down!(InBesideDataMachine, InBesideDataHeld, armed);

/// A machine put down and taken up again, or why it cannot be put down now. What
/// it is put down as reads as the machine does, and the machine taken up is put
/// down as the same.
fn put_down<M: PutDown>(machine: &mut M) -> Result<(), NotAtRest> {
    let held = machine.held()?;
    machine.reads_as(held);
    machine.take_up(held);
    assert_eq!(machine.held(), Ok(held), "taken up and put down again");
    machine.reads_as(held);
    Ok(())
}

/// The counts a machine that is put down does not keep (docs/adr/0252, D5): what
/// the machines the walk let go had counted.
#[derive(Debug)]
struct LetGo<E> {
    discarded: u32,
    last_discarded: Option<E>,
    unseen: u32,
    last_unseen: Option<E>,
    unhandled: u32,
    last_unhandled: Option<E>,
}

impl<E: Copy> LetGo<E> {
    /// No machine was let go.
    fn nothing() -> Self {
        Self {
            discarded: 0,
            last_discarded: None,
            unseen: 0,
            last_unseen: None,
            unhandled: 0,
            last_unhandled: None,
        }
    }

    /// What was counted in all once the machine that showed `seen` is let go.
    fn after<S, C>(seen: &Seen<S, E, C>) -> Self {
        Self {
            discarded: seen.discarded,
            last_discarded: seen.last_discarded,
            unseen: seen.unseen,
            last_unseen: seen.last_unseen,
            unhandled: seen.unhandled,
            last_unhandled: seen.last_unhandled,
        }
    }

    /// `seen` of the machine that is there, with what those before it counted.
    fn beside<S, C>(&self, seen: Seen<S, E, C>) -> Seen<S, E, C> {
        Seen {
            discarded: self.discarded + seen.discarded,
            last_discarded: seen.last_discarded.or(self.last_discarded),
            unseen: self.unseen + seen.unseen,
            last_unseen: seen.last_unseen.or(self.last_unseen),
            unhandled: self.unhandled + seen.unhandled,
            last_unhandled: seen.last_unhandled.or(self.last_unhandled),
            ..seen
        }
    }
}

/// What the walk does to the compiled form after every call it shows: nothing,
/// or put it down and take it up again ([`put_down`]).
type BetweenCalls<M> = Option<fn(&mut M) -> Result<(), NotAtRest>>;

/// The two forms of one document, built alike and driven alike.
struct Pair<'f, M1, M2, S, E, C, I> {
    engine_form: &'f Form<M1, S, E, C, I>,
    compiled_form: &'f Form<M2, S, E, C, I>,
    engine: M1,
    compiled: M2,
    engine_log: Log<S>,
    compiled_log: Log<S>,
    calls: usize,
    /// Whether the run was started and not stopped.
    running: bool,
    between: BetweenCalls<M2>,
    let_go: LetGo<E>,
}

impl<'f, M1, M2, S, E, C, I> Pair<'f, M1, M2, S, E, C, I>
where
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
    I: Copy + Debug,
{
    fn new(
        engine_form: &'f Form<M1, S, E, C, I>,
        compiled_form: &'f Form<M2, S, E, C, I>,
        between: BetweenCalls<M2>,
    ) -> Self {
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
            running: false,
            between,
            let_go: LetGo::nothing(),
        }
    }

    /// What both show after a call, held to be the same.
    fn agree(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        self.calls += 1;
        let engine = (self.engine_form.seen)(&self.engine);
        let compiled = self
            .let_go
            .beside((self.compiled_form.seen)(&self.compiled));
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
        if let Some(between) = self.between {
            // A machine is at rest while its run goes on, and says why where it
            // is not (docs/adr/0252, D4).
            let expected = if engine.ended {
                Err(NotAtRest::Ended)
            } else if self.running {
                Ok(())
            } else {
                Err(NotAtRest::NotRunning)
            };
            let put_down = between(&mut self.compiled);
            assert_eq!(put_down, expected, "{}: put down", what());
            if put_down.is_ok() {
                self.let_go = LetGo::after(&engine);
                (self.compiled_form.observe)(&mut self.compiled, Arc::clone(&self.compiled_log));
            }
        }
        engine
    }

    fn initialize(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.initialize)(&mut self.engine);
        (self.compiled_form.initialize)(&mut self.compiled);
        self.running = true;
        self.agree(&|| format!("{}, started", what()))
    }

    fn tell(&mut self, input: I, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.tell)(&mut self.engine, input);
        (self.compiled_form.tell)(&mut self.compiled, input);
        self.agree(&|| format!("{}, told {input:?}", what()))
    }

    fn stop(&mut self, what: &dyn Fn() -> String) -> Seen<S, E, C> {
        (self.engine_form.stop)(&mut self.engine);
        (self.compiled_form.stop)(&mut self.compiled);
        self.running = false;
        self.agree(&|| format!("{}, stopped", what()))
    }
}

/// What driving one document showed, summed over its runs.
#[derive(Debug, Default, PartialEq)]
struct Driven {
    pairs: usize,
    calls: usize,
    host_calls: usize,
    ended: usize,
    discarded: u32,
    unseen: u32,
    unhandled: u32,
}

impl Driven {
    /// Count what a run of `calls` calls showed last.
    fn note<S, E, C>(&mut self, calls: usize, seen: &Seen<S, E, C>) {
        self.calls += calls;
        self.host_calls = self.host_calls.max(seen.calls.len());
        self.ended += usize::from(seen.ended);
        self.discarded = self.discarded.max(seen.discarded);
        self.unseen = self.unseen.max(seen.unseen);
        self.unhandled = self.unhandled.max(seen.unhandled);
    }
}

/// A configuration the walk of `drive` reached: the run's state, whether
/// it ended there and, for a document with a `<parallel>` or a `<history>`,
/// every active state, with the shortest path of events from the start that
/// reaches it.
struct Reached<S, I> {
    state: S,
    ended: bool,
    configuration: Option<Vec<S>>,
    path: Vec<I>,
}

impl<S: PartialEq, I> Reached<S, I> {
    /// Whether `seen` stands where this was reached.
    fn is<E, C>(&self, seen: &Seen<S, E, C>) -> bool {
        self.state == seen.state
            && self.ended == seen.ended
            && self.configuration == seen.configuration
    }
}

/// Drive the two forms of `name` over `events`, what a host hands them:
/// every reachable pair of a state and an input, then the seeded runs.
fn drive<M1, M2, S, E, C, I>(
    name: &str,
    engine_form: &Form<M1, S, E, C, I>,
    compiled_form: &Form<M2, S, E, C, I>,
    events: &[I],
) -> Driven
where
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
    I: Copy + Debug,
{
    walk(name, engine_form, compiled_form, events, None)
}

/// `drive` with the compiled form put down after every call and taken up before
/// the next (docs/adr/0252): it must show what the engine shows, as the one that
/// is never put down does.
fn drive_put_down<M1, M2, S, E, C, I>(
    name: &str,
    engine_form: &Form<M1, S, E, C, I>,
    compiled_form: &Form<M2, S, E, C, I>,
    events: &[I],
) -> Driven
where
    M2: PutDown,
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
    I: Copy + Debug,
{
    let name = format!("{name}, put down");
    walk(
        &name,
        engine_form,
        compiled_form,
        events,
        Some(put_down::<M2>),
    )
}

/// The walk of `drive`, `between` being what is done to the compiled form after
/// every call.
fn walk<M1, M2, S, E, C, I>(
    name: &str,
    engine_form: &Form<M1, S, E, C, I>,
    compiled_form: &Form<M2, S, E, C, I>,
    events: &[I],
    between: BetweenCalls<M2>,
) -> Driven
where
    S: Copy + PartialEq + Debug + Send + 'static,
    E: Copy + PartialEq + Debug,
    C: Clone + PartialEq + Debug,
    I: Copy + Debug,
{
    let mut driven = Driven::default();

    // Every configuration the run reaches, each by its shortest path of
    // events from the start.
    let mut reached: Vec<Reached<S, I>> = Vec::new();
    {
        let mut pair = Pair::new(engine_form, compiled_form, between);
        // An event told a machine that has not started is unseen by both.
        if let Some(&first) = events.first() {
            pair.tell(first, &|| format!("{name}: before the start"));
        }
        let start = pair.initialize(&|| name.to_string());
        reached.push(Reached {
            state: start.state,
            ended: start.ended,
            configuration: start.configuration,
            path: Vec::new(),
        });
    }
    let mut next = 0;
    while next < reached.len() {
        let path = reached[next].path.clone();
        next += 1;
        for &event in events {
            let mut pair = Pair::new(engine_form, compiled_form, between);
            let what = || format!("{name}: after {path:?}");
            pair.initialize(&what);
            for &step in &path {
                pair.tell(step, &what);
            }
            let seen = pair.tell(event, &what);
            driven.pairs += 1;
            if !reached.iter().any(|at| at.is(&seen)) {
                let mut longer = path.clone();
                longer.push(event);
                reached.push(Reached {
                    state: seen.state,
                    ended: seen.ended,
                    configuration: seen.configuration,
                    path: longer,
                });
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
        let mut pair = Pair::new(engine_form, compiled_form, between);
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
    // Guards that read the typed payload of the event their transition takes
    // keep no document out (docs/adr/0168, stage 2).
    assert_eq!(PAYLOAD_SCOUT_FORM, MachineForm::Compiled);
    assert_eq!(PAYLOAD_SCOUT_ANSWERED_FORM, MachineForm::Compiled);
    // Content of the static data model, delayed sends to the machine itself,
    // their cancels and a turn's sample keep no document out (docs/adr/0168,
    // stage 2; docs/adr/0172, D5).
    assert_eq!(LEASE_KEEPER_FORM, MachineForm::Compiled);
    assert_eq!(KEEP_ALIVE_FORM, MachineForm::Compiled);
    assert_eq!(SETTLE_TIMER_FORM, MachineForm::Compiled);
    assert_eq!(LATE_TICK_HONOURS_CANCEL_FORM, MachineForm::Compiled);
    // A delay the build does not prove a time can raise `error.execution` on
    // the internal queue, which the printed body does not run: the lease
    // written over `uint64` values, whose count can pass the largest delay.
    assert_eq!(LEASE_UNPROVEN_FORM, MachineForm::Tables);
    // An input read at the range it declares proves the lease's re-arm a time
    // (docs/adr/0172, D1a); the same lease over the whole `uint64` does not.
    assert_eq!(LEASE_RANGED_FORM, MachineForm::Compiled);
    assert_eq!(LEASE_UNRANGED_FORM, MachineForm::Tables);
    // Delayed sends that are never armed while they wait are kept in slots of
    // the machine's own, two of them in one where they never wait together: the
    // four of `due_slots` in three (docs/adr/0168, the amendment of
    // 2026-12-17).
    assert_eq!(DUE_SLOTS_FORM, MachineForm::Compiled);
    assert_eq!(DUE_SLOTS_DUE_SLOTS, 3);
    assert_eq!(LEASE_AND_BEAT_FORM, MachineForm::Compiled);
    assert_eq!(LEASE_AND_BEAT_DUE_SLOTS, 2);
    assert_eq!(KEEP_ALIVE_DUE_SLOTS, 1);
    // `In()` keeps no document of one path out: what it answers is known where
    // the printed body asks it (docs/adr/0168, the amendment of 2026-12-17).
    assert_eq!(IN_LADDER_FORM, MachineForm::Compiled);
    assert_eq!(IN_BESIDE_DATA_FORM, MachineForm::Compiled);
    // Eventless transitions, and events a document raises for itself where
    // its internal queue has a proven depth, keep no document out: the
    // printed body completes Appendix D's macrostep (docs/adr/0168, stage 2).
    assert_eq!(EVENTLESS_CHAIN_FORM, MachineForm::Compiled);
    assert_eq!(RAISE_IN_TURN_FORM, MachineForm::Compiled);
    assert_eq!(EVENTLESS_RAISE_FORM, MachineForm::Compiled);
    assert_eq!(EVENTLESS_AFTER_RAISE_FORM, MachineForm::Compiled);
    assert_eq!(EVENTLESS_BUDGET_FORM, MachineForm::Compiled);
    assert_eq!(RAISE_AT_END_FORM, MachineForm::Compiled);
    // A raised event whose microstep raises what leads back to it through a
    // transition with a condition leaves the internal queue's depth unproven
    // (docs/adr/0076); with no condition the machine is refused (docs/adr/0169,
    // D2 item 4).
    assert_eq!(RAISE_UNPROVEN_FORM, MachineForm::Tables);
    // A script engine keeps a document out of the class, eventless
    // transitions and all.
    assert_eq!(EVENTLESS_MACROSTEP_IS_BOUNDED_FORM, MachineForm::Tables);
    // A <final> below a state, whose entry raises its parent's done event, and
    // <donedata> that cannot fail keep no document out: the printed entry of a
    // <final> does what the engine's does (docs/adr/0168, stage 2, step 4).
    assert_eq!(DONE_IN_ORDER_FORM, MachineForm::Compiled);
    assert_eq!(DONE_CHAIN_FORM, MachineForm::Compiled);
    assert_eq!(DONE_NESTED_DATA_FORM, MachineForm::Compiled);
    assert_eq!(DONE_TOP_DATA_FORM, MachineForm::Compiled);
    // A <donedata> whose value can fail raises error.execution as its final is
    // entered, which the printed body does not run.
    assert_eq!(DONE_DATA_FAILS_FORM, MachineForm::Tables);
    // An invocation of a child session whose start raises nothing keeps no
    // document out: the printed body defers, starts and cancels it by the
    // policy's own code (docs/adr/0168, stage 2, step 5).
    assert_eq!(INVOKE_DONE_FORM, MachineForm::Compiled);
    assert_eq!(INVOKE_CANCEL_FORM, MachineForm::Compiled);
    assert_eq!(INVOKE_TALK_FORM, MachineForm::Compiled);
    assert_eq!(INVOKE_ORDER_FORM, MachineForm::Compiled);
    // An argument that can fail raises error.execution as the child starts.
    assert_eq!(INVOKE_ARGUMENT_FAILS_FORM, MachineForm::Tables);
    // A <parallel> or a <history> keeps no document out: the printed body
    // keeps the configuration as a set of bits, and what each <history>
    // recorded as another (docs/adr/0168, stage 3).
    assert_eq!(REGIONS_STEP_TOGETHER_FORM, MachineForm::Compiled);
    assert_eq!(REGION_PREEMPTS_LEAVING_FORM, MachineForm::Compiled);
    assert_eq!(PARALLEL_COMPLETES_FORM, MachineForm::Compiled);
    assert_eq!(HISTORY_RESTORES_FORM, MachineForm::Compiled);
    assert_eq!(HISTORY_IN_REGION_FORM, MachineForm::Compiled);
    // Duties, a sampled turn that arms nothing and data of each small width
    // keep no document out.
    assert_eq!(BENCH_RIG_FORM, MachineForm::Compiled);
    assert_eq!(DOOR_MINDER_FORM, MachineForm::Compiled);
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
    // docs/adr/0235: the run lent its host by each call makes the same calls
    // of the host it is lent, and shows the same, after every call.
    let lent = lent_form!(
        ReactiveSessionRun,
        Host,
        lent!(ReactiveSessionRun, ReactiveSessionPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(
        drive("reactive_session, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("reactive_session", &engine, &lent, events),
        driven
    );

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
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("flat_lifecycle", &engine, &compiled, events),
        flat
    );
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
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("nested_lifecycle", &engine, &compiled, events),
        nested
    );
    assert!(nested.pairs >= 6 * 8, "{nested:?}");
    assert!(nested.ended >= 1, "{nested:?}");
}

/// What a host hands a scouting machine: an event with no data, or
/// `scout.start` with its data lent for the call, through the event's own
/// entry (`process_scout_start_with`) or the generic one
/// (`process_event_with`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scout<E> {
    /// The event, with no data.
    Bare(E),
    /// `scout.start` through its own entry: whether the scout ends at the
    /// first peer, and the peer it looks for.
    Start {
        exit_on_first: u8,
        peer: &'static str,
    },
    /// `scout.start` through `process_event_with`.
    StartWith {
        exit_on_first: u8,
        peer: &'static str,
    },
}

/// What a scouting machine is told: each event it numbers with no data,
/// `scout.start` among them, and `scout.start` with data that each guard
/// answers both ways, and with a peer past the eight bytes its type declares,
/// which the door refuses (docs/adr/0124, D2).
fn scout_inputs<E: Copy>(events: &[E]) -> Vec<Scout<E>> {
    let mut inputs: Vec<Scout<E>> = events.iter().map(|&event| Scout::Bare(event)).collect();
    inputs.extend([
        Scout::Start {
            exit_on_first: 0,
            peer: "home",
        },
        Scout::Start {
            exit_on_first: 1,
            peer: "home",
        },
        Scout::Start {
            exit_on_first: 0,
            peer: "away",
        },
        Scout::Start {
            exit_on_first: 7,
            peer: "away",
        },
        Scout::Start {
            exit_on_first: 0,
            peer: "far-away-peer",
        },
        Scout::StartWith {
            exit_on_first: 1,
            peer: "home",
        },
        Scout::StartWith {
            exit_on_first: 0,
            peer: "ninebytes",
        },
    ]);
    inputs
}

#[test]
fn a_compiled_scout_reads_the_payload_its_engine_reads() {
    type Host = RecordingPayloadScoutActions;
    type Input = Scout<<PayloadScoutPolicy<Host> as StatePolicy>::Event>;
    let engine = form!(
        Engine<PayloadScoutPolicy<Host>>,
        Engine::new(PayloadScoutPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec(),
        |machine: &mut Engine<PayloadScoutPolicy<Host>>, input: Input| match input {
            Scout::Bare(event) => machine.process_event(event),
            Scout::Start {
                exit_on_first,
                peer,
            } => machine.process_scout_start_with(PayloadScoutScoutStartRef {
                exit_on_first,
                peer,
            }),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => machine.process_event_with(
                <PayloadScoutPolicy<Host> as StatePolicy>::get_event_from_name("scout.start")
                    .expect("the machine numbers scout.start"),
                PayloadScoutEventData::ScoutStart(PayloadScoutScoutStartRef {
                    exit_on_first,
                    peer,
                }),
            ),
        }
    );
    let compiled = form!(
        PayloadScoutMachine<Host>,
        PayloadScoutMachine::new(PayloadScoutPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec(),
        |machine: &mut PayloadScoutMachine<Host>, input: Input| match input {
            Scout::Bare(event) => machine.process_event(event),
            Scout::Start {
                exit_on_first,
                peer,
            } => machine.process_scout_start_with(PayloadScoutScoutStartRef {
                exit_on_first,
                peer,
            }),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => machine.process_event_with(
                <PayloadScoutPolicy<Host> as StatePolicy>::get_event_from_name("scout.start")
                    .expect("the machine numbers scout.start"),
                PayloadScoutEventData::ScoutStart(PayloadScoutScoutStartRef {
                    exit_on_first,
                    peer,
                }),
            ),
        }
    );
    let inputs = scout_inputs(<PayloadScoutPolicy<Host> as StatePolicy>::EVENTS);
    let driven = drive("payload_scout", &engine, &compiled, &inputs);
    // Every state was reached, each guard answered both ways and the host was
    // called, runs ended, and deliveries the door refused were discarded.
    assert!(driven.pairs >= 4 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 5, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    assert_eq!(driven.unhandled, 0, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call reads the payload, and
    // is answered at the door, as the machine that owns its host is.
    let lent = lent_form!(
        PayloadScoutRun,
        Host,
        lent!(PayloadScoutRun, PayloadScoutPolicy, Host::default()),
        |m| m.host.calls().to_vec(),
        |lent: &mut Lent<PayloadScoutRun, Host>, input: Input| match input {
            Scout::Bare(event) => lent.run.process_event_in(event, &mut lent.host),
            Scout::Start {
                exit_on_first,
                peer,
            } => lent.run.process_scout_start_with_in(
                PayloadScoutScoutStartRef {
                    exit_on_first,
                    peer,
                },
                &mut lent.host,
            ),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => lent.run.process_event_with_in(
                <PayloadScoutPolicy<Host> as StatePolicy>::get_event_from_name("scout.start")
                    .expect("the machine numbers scout.start"),
                PayloadScoutEventData::ScoutStart(PayloadScoutScoutStartRef {
                    exit_on_first,
                    peer,
                }),
                &mut lent.host,
            ),
        }
    );
    assert_eq!(
        drive("payload_scout, lent", &engine, &lent, &inputs),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("payload_scout", &engine, &lent, &inputs),
        driven
    );

    // One run, written out. A guard that reads the payload splits on it; a
    // delivery the door refuses, with no data or with a peer past its bound,
    // takes no transition, the unguarded one of `sweep` included, and is
    // counted as discarded, since the document declares no `error.execution`.
    let names = <PayloadScoutPolicy<Host> as StatePolicy>::get_event_from_name;
    let start = names("scout.start").expect("the machine numbers scout.start");
    let mut machine = PayloadScoutMachine::new(PayloadScoutPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    let away = PayloadScoutScoutStartRef {
        exit_on_first: 0,
        peer: "away",
    };
    machine.process_scout_start_with(away);
    machine.process_scout_start_with(away);
    machine.process_event(start);
    machine.process_scout_start_with(PayloadScoutScoutStartRef {
        exit_on_first: 0,
        peer: "far-away-peer",
    });
    machine.process_scout_start_with(PayloadScoutScoutStartRef {
        exit_on_first: 0,
        peer: "home",
    });
    use PayloadScoutActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::NoteIdle,
            Call::StartSweep,
            Call::NoteRestart,
            Call::Narrow,
            Call::ProbeOnce,
        ]
    );
    assert_eq!(machine.get_current_state(), PayloadScoutState::Once);
    assert_eq!(machine.discarded_external_events(), 2);
    assert_eq!(machine.last_discarded_event(), Some(start));
    assert_eq!(machine.unhandled_error_events(), 0);
}

#[test]
fn a_compiled_scout_answers_a_refused_delivery_as_its_engine_does() {
    type Host = RecordingPayloadScoutAnsweredActions;
    type Input = Scout<<PayloadScoutAnsweredPolicy<Host> as StatePolicy>::Event>;
    let engine = form!(
        Engine<PayloadScoutAnsweredPolicy<Host>>,
        Engine::new(PayloadScoutAnsweredPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec(),
        |machine: &mut Engine<PayloadScoutAnsweredPolicy<Host>>, input: Input| match input {
            Scout::Bare(event) => machine.process_event(event),
            Scout::Start {
                exit_on_first,
                peer,
            } => machine.process_scout_start_with(PayloadScoutAnsweredScoutStartRef {
                exit_on_first,
                peer,
            }),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => machine.process_event_with(
                <PayloadScoutAnsweredPolicy<Host> as StatePolicy>::get_event_from_name(
                    "scout.start",
                )
                .expect("the machine numbers scout.start"),
                PayloadScoutAnsweredEventData::ScoutStart(PayloadScoutAnsweredScoutStartRef {
                    exit_on_first,
                    peer,
                }),
            ),
        }
    );
    let compiled = form!(
        PayloadScoutAnsweredMachine<Host>,
        PayloadScoutAnsweredMachine::new(PayloadScoutAnsweredPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec(),
        |machine: &mut PayloadScoutAnsweredMachine<Host>, input: Input| match input {
            Scout::Bare(event) => machine.process_event(event),
            Scout::Start {
                exit_on_first,
                peer,
            } => machine.process_scout_start_with(PayloadScoutAnsweredScoutStartRef {
                exit_on_first,
                peer,
            }),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => machine.process_event_with(
                <PayloadScoutAnsweredPolicy<Host> as StatePolicy>::get_event_from_name(
                    "scout.start",
                )
                .expect("the machine numbers scout.start"),
                PayloadScoutAnsweredEventData::ScoutStart(PayloadScoutAnsweredScoutStartRef {
                    exit_on_first,
                    peer,
                }),
            ),
        }
    );
    let inputs = scout_inputs(<PayloadScoutAnsweredPolicy<Host> as StatePolicy>::EVENTS);
    let driven = drive("payload_scout_answered", &engine, &compiled, &inputs);
    // Every state was reached, and a refused delivery's error was answered
    // where a transition takes it and counted as unhandled where none does.
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 2, "{driven:?}");
    assert!(driven.unhandled >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call answers a refused
    // delivery as the machine that owns its host answers it.
    let lent = lent_form!(
        PayloadScoutAnsweredRun,
        Host,
        lent!(
            PayloadScoutAnsweredRun,
            PayloadScoutAnsweredPolicy,
            Host::default()
        ),
        |m| m.host.calls().to_vec(),
        |lent: &mut Lent<PayloadScoutAnsweredRun, Host>, input: Input| match input {
            Scout::Bare(event) => lent.run.process_event_in(event, &mut lent.host),
            Scout::Start {
                exit_on_first,
                peer,
            } => lent.run.process_scout_start_with_in(
                PayloadScoutAnsweredScoutStartRef {
                    exit_on_first,
                    peer,
                },
                &mut lent.host,
            ),
            Scout::StartWith {
                exit_on_first,
                peer,
            } => lent.run.process_event_with_in(
                <PayloadScoutAnsweredPolicy<Host> as StatePolicy>::get_event_from_name(
                    "scout.start",
                )
                .expect("the machine numbers scout.start"),
                PayloadScoutAnsweredEventData::ScoutStart(PayloadScoutAnsweredScoutStartRef {
                    exit_on_first,
                    peer,
                }),
                &mut lent.host,
            ),
        }
    );
    assert_eq!(
        drive("payload_scout_answered, lent", &engine, &lent, &inputs),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("payload_scout_answered", &engine, &lent, &inputs),
        driven
    );

    // One run, written out: in `idle` the error taken in the place of a
    // delivery with no data is answered by its targetless transition; in
    // `once`, which answers none, it is counted as unhandled and named.
    let names = <PayloadScoutAnsweredPolicy<Host> as StatePolicy>::get_event_from_name;
    let start = names("scout.start").expect("the machine numbers scout.start");
    let error = names("error.execution").expect("the machine numbers error.execution");
    let mut machine =
        PayloadScoutAnsweredMachine::new(PayloadScoutAnsweredPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(start);
    machine.process_scout_start_with(PayloadScoutAnsweredScoutStartRef {
        exit_on_first: 1,
        peer: "home",
    });
    machine.process_scout_start_with(PayloadScoutAnsweredScoutStartRef {
        exit_on_first: 1,
        peer: "far-away-peer",
    });
    use PayloadScoutAnsweredActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::NoteRefused, Call::StartOnce]
    );
    assert_eq!(machine.get_current_state(), PayloadScoutAnsweredState::Once);
    assert_eq!(machine.discarded_external_events(), 0);
    assert_eq!(machine.unhandled_error_events(), 1);
    assert_eq!(machine.last_unhandled_error(), Some(error));
}

/// What a host does to a machine that keeps time: tell it an event, tick it,
/// move its manual clock forward (which ticks it), or move the word its row
/// holds for an input, which calls nothing of the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Timed<E> {
    Event(E),
    Tick,
    Advance(u64),
    Hold(u64),
}

/// What a machine that keeps time is told: each event it numbers, a tick, the
/// clock moved short of every deadline, onto one and past several at once, and
/// each of `holds`, the words its row may hold for its input.
fn timed_inputs<E: Copy>(events: &[E], holds: &[u64]) -> Vec<Timed<E>> {
    let mut inputs: Vec<Timed<E>> = events.iter().map(|&event| Timed::Event(event)).collect();
    inputs.extend([
        Timed::Tick,
        Timed::Advance(10),
        Timed::Advance(25),
        Timed::Advance(40),
        Timed::Advance(130),
    ]);
    inputs.extend(holds.iter().map(|&word| Timed::Hold(word)));
    inputs
}

/// How a machine of type `$machine` that keeps time is told a `Timed` step,
/// `$hold` being what a word `$word` of its row does. One spelling for both
/// forms.
macro_rules! timed_tell {
    ($machine:ty, |$m:ident, $word:ident| $hold:expr) => {
        |$m: &mut $machine, step: Timed<_>| match step {
            Timed::Event(event) => $m.process_event(event),
            Timed::Tick => $m.tick(),
            Timed::Advance(ms) => $m.advance_time_ms(ms),
            Timed::Hold($word) => $hold,
        }
    };
}

/// How a run `$run` lent `$host` by each call (docs/adr/0235) is told a
/// `Timed` step, `$hold` being what a word `$word` of its row does to the
/// `Lent` `$m`: each step that runs content is the run's `_in` call, lent
/// the host the `Lent` holds.
macro_rules! lent_timed_tell {
    ($run:ty, $host:ty, |$m:ident, $word:ident| $hold:expr) => {
        |$m: &mut Lent<$run, $host>, step: Timed<_>| match step {
            Timed::Event(event) => $m.run.process_event_in(event, &mut $m.host),
            Timed::Tick => $m.run.tick_in(&mut $m.host),
            Timed::Advance(ms) => $m.run.advance_time_ms_in(ms, &mut $m.host),
            Timed::Hold($word) => $hold,
        }
    };
}

/// `$build`, a machine of either form, on a manual clock at 0, as a host that
/// owns time builds it before it starts it.
macro_rules! on_manual_clock {
    ($build:expr) => {{
        let mut machine = $build;
        machine.set_clock(SceClock::Manual(0));
        machine
    }};
}

/// One call the lease's machine made of its host: a read of its input, with
/// the word it read, or an act. `Fields` is no call: what the machine's
/// published variables hold after the call, read beside the calls so that the
/// two forms are held to the same data.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LeaseCall {
    Read(u64),
    NoteHeld,
    Expire,
    Fields {
        checked_at: u64,
        renewed: bool,
        renewal_seen: bool,
    },
}

/// The lease's host: the instant its row says the peer was last heard, which a
/// receipt moves with no call into the machine, and the calls the machine made
/// of it, the reads of the input among them (docs/adr/0172, D2: one read as
/// each turn opens).
#[derive(Debug, Default)]
struct LeaseRow {
    heard: Cell<u64>,
    calls: RefCell<Vec<LeaseCall>>,
}

impl LeaseKeeperActions for LeaseRow {
    fn note_held(&mut self) {
        self.calls.get_mut().push(LeaseCall::NoteHeld);
    }

    fn expire(&mut self) {
        self.calls.get_mut().push(LeaseCall::Expire);
    }

    fn heard_ms(&self) -> u64 {
        let word = self.heard.get();
        self.calls.borrow_mut().push(LeaseCall::Read(word));
        word
    }
}

/// What the lease's machine shows of its host and its data: the calls it made
/// of `host`, the host it owns or the one its run is lent (docs/adr/0235),
/// and what its published variables hold.
fn lease_seen<A>(policy: &LeaseKeeperPolicy<A>, host: &LeaseRow) -> Vec<LeaseCall> {
    let mut seen = host.calls.borrow().clone();
    seen.push(LeaseCall::Fields {
        checked_at: policy.checked_at(),
        renewed: policy.renewed(),
        renewal_seen: policy.renewal_seen(),
    });
    seen
}

#[test]
fn a_compiled_lease_reads_its_input_and_instant_as_its_engine_does() {
    type Policy = LeaseKeeperPolicy<LeaseRow>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(LeaseKeeperPolicy::new(LeaseRow::default()))),
        |m| lease_seen(m.policy(), m.policy().actions()),
        timed_tell!(Engine<Policy>, |machine, word| machine
            .policy()
            .actions()
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        LeaseKeeperMachine<LeaseRow>,
        on_manual_clock!(LeaseKeeperMachine::new(LeaseKeeperPolicy::new(
            LeaseRow::default()
        ))),
        |m| lease_seen(m.policy(), m.policy().actions()),
        timed_tell!(LeaseKeeperMachine<LeaseRow>, |machine, word| machine
            .policy()
            .actions()
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    // Receipts in the past, at the instant of a step and in the future, which
    // the saturating elapsed time reads as none.
    let mut inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[0, 60, 500]);
    inputs.push(Timed::Advance(100));
    let driven = drive("lease_keeper", &engine, &compiled, &inputs);
    // Every state was reached, the input was read and the host called, runs
    // ended, and checks that came due where nothing takes them were discarded.
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 6, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call reads the input of the
    // host it is lent as each turn opens, and arms the same checks.
    let lent = lent_form!(
        LeaseKeeperRun,
        LeaseRow,
        on_manual_clock!(lent!(
            LeaseKeeperRun,
            LeaseKeeperPolicy,
            LeaseRow::default()
        )),
        |m| lease_seen(m.run.policy(), &m.host),
        lent_timed_tell!(LeaseKeeperRun, LeaseRow, |lent, word| lent
            .host
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    assert_eq!(drive("lease_keeper, lent", &engine, &lent, &inputs), driven);

    // One run, written out. The check is armed for the time the lease has left
    // from the turn's instant, so it comes due one lease after the last receipt
    // however late the turn that armed it ran; every turn reads the host's word
    // once, as it opens, and a word the host moves between turns is read by the
    // next one.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let heard = names("heard").expect("the machine numbers heard");
    let mut machine = on_manual_clock!(LeaseKeeperMachine::new(LeaseKeeperPolicy::new(
        LeaseRow::default()
    )));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.next_ready_at(), Some(100_000));
    machine.advance_time_ms(60);
    machine.policy().actions().heard.set(60);
    machine.advance_time_ms(40);
    assert_eq!(machine.policy().checked_at(), 100);
    assert!(
        !machine.policy().renewal_seen(),
        "no renewal was marked yet"
    );
    assert_eq!(
        machine.next_ready_at(),
        Some(160_000),
        "re-armed for one lease after the receipt at 60"
    );
    machine.process_event(heard);
    assert!(machine.policy().renewed());
    machine.advance_time_ms(50);
    machine.policy().actions().heard.set(150);
    machine.advance_time_ms(20);
    assert_eq!(machine.policy().checked_at(), 170);
    assert_eq!(
        machine.next_ready_at(),
        Some(250_000),
        "re-armed for one lease after the receipt at 150, not after the turn's 170"
    );
    assert_eq!(machine.time_until_next_scheduled_ms(), Some(80));
    assert!(
        machine.policy().renewal_seen(),
        "the held check took the renewal"
    );
    assert!(!machine.policy().renewed());
    machine.advance_time_ms(100);
    assert_eq!(machine.get_current_state(), LeaseKeeperState::Expired);
    assert_eq!(machine.policy().checked_at(), 270);
    assert_eq!(machine.next_ready_at(), None);
    assert_eq!(
        *machine.policy().actions().calls.borrow(),
        [
            LeaseCall::Read(0),
            LeaseCall::Read(0),
            LeaseCall::Read(60),
            LeaseCall::NoteHeld,
            LeaseCall::Read(60),
            LeaseCall::Read(60),
            LeaseCall::Read(150),
            LeaseCall::NoteHeld,
            LeaseCall::Read(150),
            LeaseCall::Expire,
        ]
    );
}

/// The lease of a ranged lease's host: any value of its declared range, from one
/// millisecond to the largest delay in whole milliseconds (docs/adr/0172, D1a).
type Lease = RangedU64<1, 9_223_372_036_854_775>;

/// One call the ranged lease's machine made of its host: a read of each of its
/// inputs, with what it read, or an act.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RangedLeaseCall {
    Heard(u64),
    Lease(u64),
    NoteHeld,
    Expire,
}

/// The ranged lease's host: the instant its row says the peer was last heard and
/// the lease of the session, which it can hold only as a value of the lease's
/// range, and the calls the machine made of it, the reads of both inputs among
/// them (docs/adr/0172, D2: each read once as each turn opens).
#[derive(Debug)]
struct RangedLeaseRow {
    heard: Cell<u64>,
    lease: Cell<Lease>,
    calls: RefCell<Vec<RangedLeaseCall>>,
}

impl Default for RangedLeaseRow {
    fn default() -> Self {
        Self {
            heard: Cell::new(0),
            lease: Cell::new(Lease::of::<100>()),
            calls: RefCell::default(),
        }
    }
}

impl LeaseRangedActions for RangedLeaseRow {
    fn note_held(&mut self) {
        self.calls.get_mut().push(RangedLeaseCall::NoteHeld);
    }

    fn expire(&mut self) {
        self.calls.get_mut().push(RangedLeaseCall::Expire);
    }

    fn heard_ms(&self) -> u64 {
        let word = self.heard.get();
        self.calls.borrow_mut().push(RangedLeaseCall::Heard(word));
        word
    }

    fn lease_ms(&self) -> Lease {
        let lease = self.lease.get();
        self.calls
            .borrow_mut()
            .push(RangedLeaseCall::Lease(lease.get()));
        lease
    }
}

#[test]
fn a_compiled_ranged_lease_reads_its_inputs_as_its_engine_does() {
    type Policy = LeaseRangedPolicy<RangedLeaseRow>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(LeaseRangedPolicy::new(
            RangedLeaseRow::default()
        ))),
        |m| m.policy().actions().calls.borrow().clone(),
        timed_tell!(Engine<Policy>, |machine, word| machine
            .policy()
            .actions()
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        LeaseRangedMachine<RangedLeaseRow>,
        on_manual_clock!(LeaseRangedMachine::new(LeaseRangedPolicy::new(
            RangedLeaseRow::default()
        ))),
        |m| m.policy().actions().calls.borrow().clone(),
        timed_tell!(LeaseRangedMachine<RangedLeaseRow>, |machine, word| machine
            .policy()
            .actions()
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    // Receipts in the past, at the instant of a step and in the future, which
    // the saturating elapsed time reads as none.
    let mut inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[0, 60, 500]);
    inputs.push(Timed::Advance(100));
    let driven = drive("lease_ranged", &engine, &compiled, &inputs);
    // Every state was reached, both inputs were read and the host called, runs
    // ended, and checks told where nothing takes them were discarded.
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 6, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call reads both inputs of
    // the host it is lent, the ranged one in its range.
    let lent = lent_form!(
        LeaseRangedRun,
        RangedLeaseRow,
        on_manual_clock!(lent!(
            LeaseRangedRun,
            LeaseRangedPolicy,
            RangedLeaseRow::default()
        )),
        |m| m.host.calls.borrow().clone(),
        lent_timed_tell!(LeaseRangedRun, RangedLeaseRow, |lent, word| lent
            .host
            .heard
            .set(word)),
        |t| Some(clock_of!(t))
    );
    assert_eq!(drive("lease_ranged, lent", &engine, &lent, &inputs), driven);

    // One run, written out. Each turn reads both inputs once, as it opens, in
    // the order the document declares them; a lease the host moves between
    // turns, as a value of its range, is read by the next turn, which re-arms
    // the check for the time the new lease has left.
    let mut machine = on_manual_clock!(LeaseRangedMachine::new(LeaseRangedPolicy::new(
        RangedLeaseRow::default()
    )));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.next_ready_at(), Some(100_000));
    machine.advance_time_ms(60);
    machine.policy().actions().heard.set(60);
    machine.advance_time_ms(40);
    assert_eq!(
        machine.next_ready_at(),
        Some(160_000),
        "re-armed for one lease after the receipt at 60"
    );
    let longer = Lease::new(150).expect("150 ms lies in the lease's range");
    machine.policy().actions().lease.set(longer);
    machine.advance_time_ms(60);
    assert_eq!(
        machine.next_ready_at(),
        Some(210_000),
        "re-armed for the longer lease after the receipt at 60"
    );
    assert_eq!(machine.get_current_state(), LeaseRangedState::Open);
    machine.advance_time_ms(50);
    assert_eq!(machine.get_current_state(), LeaseRangedState::Expired);
    assert_eq!(machine.next_ready_at(), None);
    assert_eq!(
        *machine.policy().actions().calls.borrow(),
        [
            RangedLeaseCall::Heard(0),
            RangedLeaseCall::Lease(100),
            RangedLeaseCall::Heard(0),
            RangedLeaseCall::Lease(100),
            RangedLeaseCall::Heard(60),
            RangedLeaseCall::Lease(100),
            RangedLeaseCall::NoteHeld,
            RangedLeaseCall::Heard(60),
            RangedLeaseCall::Lease(150),
            RangedLeaseCall::NoteHeld,
            RangedLeaseCall::Heard(60),
            RangedLeaseCall::Lease(150),
            RangedLeaseCall::Expire,
        ]
    );
}

#[test]
fn a_compiled_keep_alive_beats_as_its_engine_does() {
    type Host = RecordingKeepAliveActions;
    type Policy = KeepAlivePolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(KeepAlivePolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        KeepAliveMachine<Host>,
        on_manual_clock!(KeepAliveMachine::new(KeepAlivePolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(KeepAliveMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("keep_alive", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call beats as the machine
    // that owns its host beats.
    let lent = lent_form!(
        KeepAliveRun,
        Host,
        on_manual_clock!(lent!(KeepAliveRun, KeepAlivePolicy, Host::default())),
        |m| m.host.calls().to_vec(),
        lent_timed_tell!(KeepAliveRun, Host, |lent, _word| {}),
        |t| Some(clock_of!(t))
    );
    assert_eq!(drive("keep_alive, lent", &engine, &lent, &inputs), driven);

    // One run, written out. A host that wakes three periods late is answered
    // with one beat, re-armed from the turn's instant; traffic re-arms the beat
    // and sends nothing; leaving the state cancels it. The event told before
    // any tick is counted as told to a machine its host does not tick.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine =
        on_manual_clock!(KeepAliveMachine::new(KeepAlivePolicy::new(Host::default())));
    let Ok(()) = machine.initialize();
    machine.process_event(event("start"));
    assert_eq!(machine.unattended_scheduler_steps(), 1);
    assert_eq!(machine.next_ready_at(), Some(25_000));
    machine.advance_time_ms(25);
    assert_eq!(machine.next_ready_at(), Some(50_000));
    machine.advance_time_ms(100);
    assert_eq!(machine.now_ms(), 125);
    assert_eq!(machine.next_ready_at(), Some(150_000));
    machine.advance_time_ms(10);
    machine.process_event(event("traffic"));
    assert_eq!(machine.next_ready_at(), Some(160_000));
    machine.process_event(event("pause"));
    assert_eq!(machine.get_current_state(), KeepAliveState::Idle);
    assert_eq!(machine.next_ready_at(), None);
    assert_eq!(machine.unattended_scheduler_steps(), 1);
    use KeepAliveActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::SendKeepalive,
            Call::SendKeepalive,
            Call::SendKeepalive
        ]
    );
}

#[test]
fn a_compiled_machine_keeps_its_delayed_sends_in_slots_as_its_engine_keeps_them_queued() {
    type Host = RecordingDueSlotsActions;
    type Policy = DueSlotsPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(DueSlotsPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        DueSlotsMachine<Host>,
        on_manual_clock!(DueSlotsMachine::new(DueSlotsPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(DueSlotsMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("due_slots", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 4 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    let lent = lent_form!(
        DueSlotsRun,
        Host,
        on_manual_clock!(lent!(DueSlotsRun, DueSlotsPolicy, Host::default())),
        |m| m.host.calls().to_vec(),
        lent_timed_tell!(DueSlotsRun, Host, |lent, _word| {}),
        |t| Some(clock_of!(t))
    );
    assert_eq!(drive("due_slots, lent", &engine, &lent, &inputs), driven);

    use DueSlotsActionsCall as Call;
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let started = || {
        let mut machine =
            on_manual_clock!(DueSlotsMachine::new(DueSlotsPolicy::new(Host::default())));
        let Ok(()) = machine.initialize();
        assert_eq!(machine.next_ready_at(), None, "nothing waits in idle");
        machine.process_event(event("open"));
        assert_eq!(
            machine.next_ready_at(),
            Some(25_000),
            "the earliest of the three the entry armed"
        );
        machine
    };

    // `probe` and `give_up` come due at one instant and are taken in the order
    // they were armed: the probe is noted, and armed again, before `give_up`
    // leaves the state, whose exit cancels it.
    let mut machine = started();
    machine.advance_time_ms(25);
    assert_eq!(machine.get_current_state(), DueSlotsState::Steady);
    assert_eq!(
        machine.next_ready_at(),
        Some(65_000),
        "`rest`, 40 ms after the turn, in the slot `probe` left"
    );
    machine.advance_time_ms(40);
    assert_eq!(machine.get_current_state(), DueSlotsState::Probing);
    assert_eq!(
        machine.next_ready_at(),
        Some(80_000),
        "`retire`, armed as the run left idle, before `probe` at 90"
    );
    machine.advance_time_ms(15);
    assert!(machine.is_in_final_state());
    assert_eq!(
        machine.next_ready_at(),
        None,
        "the exits cancelled the rest"
    );
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::NoteProbe, Call::NoteGaveUp, Call::NoteRested]
    );

    // A re-arm is armed last, so the two due at one instant change places, and
    // the exit of `give_up` cancels the probe before it is taken.
    let mut machine = started();
    machine.process_event(event("nudge"));
    assert_eq!(machine.next_ready_at(), Some(25_000));
    machine.advance_time_ms(25);
    assert_eq!(machine.get_current_state(), DueSlotsState::Steady);
    assert_eq!(machine.policy().actions().calls(), [Call::NoteGaveUp]);

    // A host that wakes after every deadline at once has each taken once, the
    // earliest first, and what a turn arms is measured from that turn.
    let mut machine = started();
    machine.advance_time_ms(500);
    assert!(machine.is_in_final_state());
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::NoteProbe, Call::NoteGaveUp],
        "one probe of the twenty periods that passed"
    );
    assert_eq!(machine.next_ready_at(), None);

    // Leaving the compound state cancels what it and its child armed, and a
    // deadline that has passed by the next start is of no run.
    let mut machine = started();
    machine.process_event(event("answer"));
    assert_eq!(machine.next_ready_at(), Some(40_000));
    machine.process_event(event("close"));
    assert_eq!(machine.get_current_state(), DueSlotsState::Idle);
    assert_eq!(machine.next_ready_at(), None);
    machine.advance_time_ms(500);
    assert_eq!(machine.get_current_state(), DueSlotsState::Idle);
    assert!(machine.policy().actions().calls().is_empty());
}

/// One call the machine of a lease and a keep-alive made of its host: a read of
/// each of its inputs, with what it read, or an act.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LeaseAndBeatCall {
    Heard(u64),
    Sent(u64),
    Lease(u64),
    Beat(u64),
    NoteHeld,
    SendBeat,
    NeverSettled,
    Expire,
}

/// The lease of that machine's host: one millisecond less at most than the
/// largest delay, for the one its delay adds.
type StrictLease = RangedU64<1, 9_223_372_036_854_774>;

/// The period of its keep-alive.
type Beat = RangedU64<1, 60_000>;

/// The host of a lease and a keep-alive: the instants its row says the peer was
/// last heard and last sent to, the two bounds it agreed, and the calls the
/// machine made of it.
#[derive(Debug)]
struct LeaseAndBeatRow {
    heard: Cell<u64>,
    sent: Cell<u64>,
    lease: StrictLease,
    beat: Beat,
    calls: RefCell<Vec<LeaseAndBeatCall>>,
}

impl Default for LeaseAndBeatRow {
    fn default() -> Self {
        Self {
            heard: Cell::new(0),
            sent: Cell::new(0),
            lease: StrictLease::of::<100>(),
            beat: Beat::of::<40>(),
            calls: RefCell::default(),
        }
    }
}

impl LeaseAndBeatRow {
    /// What the machine told the host to do, its reads apart.
    fn acts(&self) -> Vec<LeaseAndBeatCall> {
        let mut acts = self.calls.borrow().clone();
        acts.retain(|call| {
            !matches!(
                call,
                LeaseAndBeatCall::Heard(_)
                    | LeaseAndBeatCall::Sent(_)
                    | LeaseAndBeatCall::Lease(_)
                    | LeaseAndBeatCall::Beat(_)
            )
        });
        acts
    }

    /// Hold `word` as the instant the peer was last heard, and half of it as
    /// the instant it was last sent to.
    fn hold(&self, word: u64) {
        self.heard.set(word);
        self.sent.set(word / 2);
    }
}

impl LeaseAndBeatActions for LeaseAndBeatRow {
    fn note_held(&mut self) {
        self.calls.get_mut().push(LeaseAndBeatCall::NoteHeld);
    }

    fn send_beat(&mut self) {
        self.calls.get_mut().push(LeaseAndBeatCall::SendBeat);
    }

    fn never_settled(&mut self) {
        self.calls.get_mut().push(LeaseAndBeatCall::NeverSettled);
    }

    fn expire(&mut self) {
        self.calls.get_mut().push(LeaseAndBeatCall::Expire);
    }

    fn heard_ms(&self) -> u64 {
        let word = self.heard.get();
        self.calls.borrow_mut().push(LeaseAndBeatCall::Heard(word));
        word
    }

    fn sent_ms(&self) -> u64 {
        let word = self.sent.get();
        self.calls.borrow_mut().push(LeaseAndBeatCall::Sent(word));
        word
    }

    fn lease_ms(&self) -> StrictLease {
        self.calls
            .borrow_mut()
            .push(LeaseAndBeatCall::Lease(self.lease.get()));
        self.lease
    }

    fn beat_ms(&self) -> Beat {
        self.calls
            .borrow_mut()
            .push(LeaseAndBeatCall::Beat(self.beat.get()));
        self.beat
    }
}

#[test]
fn a_compiled_lease_beside_a_keep_alive_is_timed_as_its_engine_times_it() {
    type Policy = LeaseAndBeatPolicy<LeaseAndBeatRow>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(LeaseAndBeatPolicy::new(
            LeaseAndBeatRow::default()
        ))),
        |m| m.policy().actions().calls.borrow().clone(),
        timed_tell!(Engine<Policy>, |machine, word| machine
            .policy()
            .actions()
            .hold(word)),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        LeaseAndBeatMachine<LeaseAndBeatRow>,
        on_manual_clock!(LeaseAndBeatMachine::new(LeaseAndBeatPolicy::new(
            LeaseAndBeatRow::default()
        ))),
        |m| m.policy().actions().calls.borrow().clone(),
        timed_tell!(LeaseAndBeatMachine<LeaseAndBeatRow>, |machine, word| {
            machine.policy().actions().hold(word)
        }),
        |t| Some(clock_of!(t))
    );
    let mut inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[0, 60, 500]);
    inputs.push(Timed::Advance(101));
    let driven = drive("lease_and_beat", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 4 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 12, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    let lent = lent_form!(
        LeaseAndBeatRun,
        LeaseAndBeatRow,
        on_manual_clock!(lent!(
            LeaseAndBeatRun,
            LeaseAndBeatPolicy,
            LeaseAndBeatRow::default()
        )),
        |m| m.host.calls.borrow().clone(),
        lent_timed_tell!(LeaseAndBeatRun, LeaseAndBeatRow, |lent, word| lent
            .host
            .hold(word)),
        |t| Some(clock_of!(t))
    );
    assert_eq!(
        drive("lease_and_beat, lent", &engine, &lent, &inputs),
        driven
    );

    // One run, written out: a lease of 100 ms that expires once strictly more
    // has passed, and a keep-alive every 40 ms.
    use LeaseAndBeatCall as Call;
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(LeaseAndBeatMachine::new(LeaseAndBeatPolicy::new(
        LeaseAndBeatRow::default()
    )));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.next_ready_at(), Some(40_000), "the keep-alive");
    machine.advance_time_ms(40);
    assert_eq!(machine.next_ready_at(), Some(80_000), "armed again");
    // The peer was heard at 1: no event and no timer is moved for it.
    machine.policy().actions().heard.set(1);
    machine.advance_time_ms(61);
    assert_eq!(
        machine.next_ready_at(),
        Some(102_000),
        "100 ms passed, which the lease still holds: checked again in one more"
    );
    machine.process_event(event("settled"));
    assert_eq!(machine.get_current_state(), LeaseAndBeatState::Steady);
    assert_eq!(
        machine.next_ready_at(),
        Some(102_000),
        "the compound state's timers wait across its children"
    );
    machine.advance_time_ms(1);
    assert_eq!(machine.get_current_state(), LeaseAndBeatState::Lost);
    assert_eq!(
        machine.next_ready_at(),
        None,
        "both were cancelled on the exit"
    );
    assert_eq!(
        machine.policy().actions().acts(),
        [Call::SendBeat, Call::SendBeat, Call::NoteHeld, Call::Expire],
        "the keep-alive due at 80 was taken before the check due at 101"
    );
    // Entered again, each is armed for the time the host's words leave it.
    machine.policy().actions().heard.set(90);
    machine.policy().actions().sent.set(100);
    machine.process_event(event("settled"));
    assert_eq!(machine.get_current_state(), LeaseAndBeatState::Fresh);
    assert_eq!(machine.next_ready_at(), Some(140_000));
    machine.process_event(event("close"));
    assert!(machine.is_in_final_state());
    assert_eq!(machine.next_ready_at(), None);
}

/// What the ladder's machine shows of what its `In()`s answered, each a variable it
/// publishes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LadderSeen {
    climbing_enters_with_low: bool,
    climbing_exits_with_a_child: bool,
    low_enters_in_climbing: bool,
    low_exits_in_low: bool,
    leaves_in_climbing: bool,
    rung: u8,
}

fn ladder_seen(policy: &InLadderPolicy) -> LadderSeen {
    LadderSeen {
        climbing_enters_with_low: policy.climbing_enters_with_low(),
        climbing_exits_with_a_child: policy.climbing_exits_with_a_child(),
        low_enters_in_climbing: policy.low_enters_in_climbing(),
        low_exits_in_low: policy.low_exits_in_low(),
        leaves_in_climbing: policy.leaves_in_climbing(),
        rung: policy.rung(),
    }
}

#[test]
fn a_compiled_machine_answers_in_as_its_engine_does() {
    let engine = form!(
        Engine<InLadderPolicy>,
        Engine::new(InLadderPolicy::new()),
        |m| vec![ladder_seen(m.policy())]
    );
    let compiled = form!(
        InLadderMachine,
        InLadderMachine::new(InLadderPolicy::new()),
        |m| vec![ladder_seen(m.policy())]
    );
    let events = <InLadderPolicy as StatePolicy>::EVENTS;
    let driven = drive("in_ladder", &engine, &compiled, events);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("in_ladder", &engine, &compiled, events),
        driven
    );
    // Every state was reached but the one its eventless transitions leave in
    // the turn that enters it.
    assert!(driven.pairs >= 5 * events.len(), "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // One run, written out: the same transition and the same content answer
    // otherwise in each child.
    let names = <InLadderPolicy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = InLadderMachine::new(InLadderPolicy::new());
    let Ok(()) = machine.initialize();
    for (told, state, rung) in [
        ("start", InLadderState::Low, 0),
        ("note", InLadderState::Low, 1),
        ("leave", InLadderState::Low, 1),
        ("step", InLadderState::Middle, 1),
        ("note", InLadderState::Middle, 2),
        ("slip", InLadderState::Low, 2),
        ("step", InLadderState::Middle, 2),
        ("step", InLadderState::High, 2),
        ("note", InLadderState::High, 3),
    ] {
        machine.process_event(event(told));
        assert_eq!(machine.get_current_state(), state, "after `{told}`");
        assert_eq!(machine.policy().rung(), rung, "after `{told}`");
    }
    assert_eq!(
        machine.discarded_external_events(),
        1,
        "`leave` is not taken in `low`"
    );
    assert!(
        machine.policy().climbing_exits_with_a_child() && machine.policy().leaves_in_climbing(),
        "the compound state was not left yet"
    );
    machine.process_event(event("leave"));
    assert_eq!(machine.get_current_state(), InLadderState::Resting);
    assert_eq!(
        ladder_seen(machine.policy()),
        LadderSeen {
            climbing_enters_with_low: false,
            climbing_exits_with_a_child: false,
            low_enters_in_climbing: true,
            low_exits_in_low: true,
            leaves_in_climbing: false,
            rung: 3,
        }
    );
    for told in ["start", "step", "step", "step"] {
        machine.process_event(event(told));
    }
    assert!(machine.is_in_final_state());
}

#[test]
fn a_compiled_machine_answers_in_beside_its_data_as_its_engine_does() {
    let engine = form!(
        Engine<InBesideDataPolicy>,
        Engine::new(InBesideDataPolicy::new()),
        |m| vec![m.policy().armed()]
    );
    let compiled = form!(
        InBesideDataMachine,
        InBesideDataMachine::new(InBesideDataPolicy::new()),
        |m| vec![m.policy().armed()]
    );
    let events = <InBesideDataPolicy as StatePolicy>::EVENTS;
    let driven = drive("in_beside_data", &engine, &compiled, events);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("in_beside_data", &engine, &compiled, events),
        driven
    );
    // The walk tells configurations apart by their state alone, so it starts
    // from `left` unarmed and the seeded runs reach `right`, as the run below.
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1, "{driven:?}");

    // One run, written out. `arm` writes what `In('left')` answers in the child
    // it is taken in, and `go` asks the variable only where `In()` leaves it to.
    let names = <InBesideDataPolicy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = InBesideDataMachine::new(InBesideDataPolicy::new());
    let Ok(()) = machine.initialize();
    for (told, state) in [
        ("go", InBesideDataState::Left),
        ("arm", InBesideDataState::Left),
        ("end", InBesideDataState::Left),
        ("go", InBesideDataState::Right),
        ("arm", InBesideDataState::Right),
        ("go", InBesideDataState::Left),
        ("go", InBesideDataState::Left),
        ("end", InBesideDataState::Ended),
    ] {
        machine.process_event(event(told));
        assert_eq!(machine.get_current_state(), state, "after `{told}`");
    }
    assert!(machine.is_in_final_state());
}

#[test]
fn a_compiled_settle_timer_lets_a_cancel_win_the_race_its_engine_lets_win() {
    type Host = RecordingSettleTimerActions;
    type Policy = SettleTimerPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(SettleTimerPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        SettleTimerMachine<Host>,
        on_manual_clock!(SettleTimerMachine::new(SettleTimerPolicy::new(
            Host::default()
        ))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(SettleTimerMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("settle_timer", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 2, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call lets the same cancel
    // win the same race.
    let lent = lent_form!(
        SettleTimerRun,
        Host,
        on_manual_clock!(lent!(SettleTimerRun, SettleTimerPolicy, Host::default())),
        |m| m.host.calls().to_vec(),
        lent_timed_tell!(SettleTimerRun, Host, |lent, _word| {}),
        |t| Some(clock_of!(t))
    );
    assert_eq!(drive("settle_timer, lent", &engine, &lent, &inputs), driven);

    // One run, written out. A host that wakes after both deadlines holds two
    // due events: `settle`, due first, is taken first, and its transition
    // cancels `give_up` before `give_up` is taken, so `settled` never answers
    // it. After a reset, a `signal` cancels `settle` and `give_up` ends the run.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(SettleTimerMachine::new(SettleTimerPolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.next_ready_at(), Some(50_000));
    machine.advance_time_ms(100);
    assert_eq!(machine.get_current_state(), SettleTimerState::Settled);
    assert_eq!(machine.next_ready_at(), None);
    machine.process_event(event("reset"));
    assert_eq!(machine.next_ready_at(), Some(150_000));
    machine.process_event(event("signal"));
    assert_eq!(machine.next_ready_at(), Some(180_000));
    machine.advance_time_ms(100);
    assert!(machine.is_in_final_state());
    assert_eq!(machine.next_ready_at(), None);
    use SettleTimerActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::NoteSettled, Call::NoteSignal, Call::NoteGaveUp]
    );
}

#[test]
fn a_compiled_late_tick_honours_the_cancel_its_engine_honours() {
    type Policy = LateTickHonoursCancelPolicy;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(LateTickHonoursCancelPolicy::new())),
        |m| Vec::<()>::new(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        LateTickHonoursCancelMachine,
        on_manual_clock!(LateTickHonoursCancelMachine::new(
            LateTickHonoursCancelPolicy::new()
        )),
        |m| Vec::<()>::new(),
        timed_tell!(LateTickHonoursCancelMachine, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    // A host that wakes after both of the waiting state's deadlines.
    let mut inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    inputs.push(Timed::Advance(250));
    let driven = drive("late_tick_honours_cancel", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");

    // One run, written out: woken after both deadlines, the machine takes
    // `poke` first, whose entry cancels `settle`, so the run passes.
    let mut machine = on_manual_clock!(LateTickHonoursCancelMachine::new(
        LateTickHonoursCancelPolicy::new()
    ));
    let Ok(()) = machine.initialize();
    machine.advance_time_ms(250);
    assert_eq!(
        machine.get_current_state(),
        LateTickHonoursCancelState::Active
    );
    assert_eq!(machine.next_ready_at(), Some(350_000));
    machine.advance_time_ms(100);
    assert_eq!(
        machine.terminal_state(),
        Some(LateTickHonoursCancelState::Pass)
    );
}

#[test]
fn a_compiled_eventless_chain_runs_to_its_rest_as_its_engine_does() {
    type Host = RecordingEventlessChainActions;
    type Policy = EventlessChainPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(EventlessChainPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        EventlessChainMachine<Host>,
        EventlessChainMachine::new(EventlessChainPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("eventless_chain", &engine, &compiled, events);
    // Every state was reached, the host was called, runs ended, discarded
    // events and were told events they never looked at.
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 6, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call runs the same chain to
    // the same rest.
    let lent = lent_form!(
        EventlessChainRun,
        Host,
        lent!(EventlessChainRun, EventlessChainPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(
        drive("eventless_chain, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("eventless_chain", &engine, &lent, events),
        driven
    );

    // One run, written out. The start takes `boot`'s eventless transition
    // before `initialize` returns; `go` is followed in the same call by the
    // eventless transitions of `first` and of `second`, an ancestor of the
    // atomic state, each microstep's exits and entries in order.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = EventlessChainMachine::new(EventlessChainPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.get_current_state(), EventlessChainState::Idle);
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), EventlessChainState::Rest);
    assert!(!machine.last_macrostep_truncated());
    use EventlessChainActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::Booted,
            Call::NoteGo,
            Call::EnterFirst,
            Call::EnterSecond,
            Call::LeaveSecond,
            Call::EnterRest,
        ]
    );
}

#[test]
fn a_compiled_machine_takes_the_events_it_raised_in_the_order_its_engine_does() {
    type Host = RecordingRaiseInTurnActions;
    type Policy = RaiseInTurnPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(RaiseInTurnPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        RaiseInTurnMachine<Host>,
        RaiseInTurnMachine::new(RaiseInTurnPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("raise_in_turn", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call takes what it raised in
    // the same order.
    let lent = lent_form!(
        RaiseInTurnRun,
        Host,
        lent!(RaiseInTurnRun, RaiseInTurnPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(drive("raise_in_turn, lent", &engine, &lent, events), driven);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("raise_in_turn", &engine, &lent, events),
        driven
    );

    // One run, written out. `go` raises `first` and sends `second` to
    // `#_internal`; both are taken in the call that raised them, in the order
    // raised, and the machine is `idle` again when it returns.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = RaiseInTurnMachine::new(RaiseInTurnPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), RaiseInTurnState::Idle);
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), RaiseInTurnState::Idle);
    assert_eq!(machine.discarded_external_events(), 0);
    use RaiseInTurnActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::RaisedBoth,
            Call::TookFirst,
            Call::TookSecond,
            Call::RaisedBoth,
            Call::TookFirst,
            Call::TookSecond,
        ]
    );
}

#[test]
fn a_compiled_eventless_transition_raises_as_its_engine_does() {
    type Host = RecordingEventlessRaiseActions;
    type Policy = EventlessRaisePolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(EventlessRaisePolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        EventlessRaiseMachine<Host>,
        EventlessRaiseMachine::new(EventlessRaisePolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("eventless_raise", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call raises in an eventless
    // transition as the machine that owns its host does.
    let lent = lent_form!(
        EventlessRaiseRun,
        Host,
        lent!(EventlessRaiseRun, EventlessRaisePolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(
        drive("eventless_raise, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("eventless_raise", &engine, &lent, events),
        driven
    );

    // One run, written out. `busy`'s eventless transition raises `note`,
    // which no transition takes: it is taken off the internal queue and moves
    // nothing, and counts as no discarded external event.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = EventlessRaiseMachine::new(EventlessRaisePolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), EventlessRaiseState::Settled);
    assert_eq!(machine.discarded_external_events(), 0);
    use EventlessRaiseActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::EnterBusy, Call::RaisedNote, Call::EnterSettled]
    );
}

#[test]
fn a_compiled_eventless_guard_reads_what_a_raised_event_wrote_as_its_engine_does() {
    type Host = RecordingEventlessAfterRaiseActions;
    type Policy = EventlessAfterRaisePolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(EventlessAfterRaisePolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        EventlessAfterRaiseMachine<Host>,
        EventlessAfterRaiseMachine::new(EventlessAfterRaisePolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("eventless_after_raise", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call reads what a raised
    // event wrote as the machine that owns its host does.
    let lent = lent_form!(
        EventlessAfterRaiseRun,
        Host,
        lent!(
            EventlessAfterRaiseRun,
            EventlessAfterRaisePolicy,
            Host::default()
        ),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(
        drive("eventless_after_raise, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("eventless_after_raise", &engine, &lent, events),
        driven
    );

    // One run, written out. `go` enters `waiting` with `arm` raised; no
    // eventless transition is enabled until `arm`'s content sets `ready`, and
    // the one it enables is taken in the same call. Entered again by `go`
    // from `primed`, `waiting` waits, and an `arm` its host sends does the
    // same as the raised one.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine =
        EventlessAfterRaiseMachine::new(EventlessAfterRaisePolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(
        machine.get_current_state(),
        EventlessAfterRaiseState::Primed
    );
    machine.process_event(event("go"));
    assert_eq!(
        machine.get_current_state(),
        EventlessAfterRaiseState::Waiting
    );
    machine.process_event(event("arm"));
    assert_eq!(
        machine.get_current_state(),
        EventlessAfterRaiseState::Primed
    );
    use EventlessAfterRaiseActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::EnterWaiting,
            Call::Armed,
            Call::EnterPrimed,
            Call::EnterWaiting,
            Call::Armed,
            Call::EnterPrimed,
        ]
    );
}

/// What a machine that completes a macrostep shows a host of its budget:
/// whether its last macrostep was stopped at the ceiling of microsteps, how
/// many were, and the state it stood in when one last was.
#[derive(Debug, Clone, PartialEq)]
struct Budget<S> {
    truncated: bool,
    count: u32,
    last: Option<S>,
}

/// The `Budget` of `$m`, as the one host call a run shows, read by the same
/// names in both forms.
macro_rules! budget_of {
    ($m:expr) => {
        vec![Budget {
            truncated: $m.last_macrostep_truncated(),
            count: $m.truncated_macrosteps(),
            last: $m.last_truncated_macrostep_state(),
        }]
    };
}

#[test]
fn a_compiled_eventless_loop_is_stopped_at_the_budget_its_engine_stops_it_at() {
    type Policy = EventlessBudgetPolicy;
    let engine = form!(
        Engine<Policy>,
        Engine::new(EventlessBudgetPolicy::new()),
        |m| budget_of!(m)
    );
    let compiled = form!(
        EventlessBudgetMachine,
        EventlessBudgetMachine::new(EventlessBudgetPolicy::new()),
        |m| budget_of!(m)
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("eventless_budget", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // One run, written out. The loop takes the thousand microsteps the budget
    // allows, which leave it where it began, and the next is refused and
    // counted. `spin` told inside the loop takes no transition, and the
    // macrostep it begins walks the loop to the budget again; the null event
    // told there takes the loop's transition; `reset` begins one of its own
    // that leaves it.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = EventlessBudgetMachine::new(EventlessBudgetPolicy::new());
    let Ok(()) = machine.initialize();
    assert!(!machine.last_macrostep_truncated());
    machine.process_event(event("spin"));
    assert_eq!(machine.get_current_state(), EventlessBudgetState::SpinA);
    assert!(machine.last_macrostep_truncated());
    assert_eq!(machine.truncated_macrosteps(), 1);
    assert_eq!(
        machine.last_truncated_macrostep_state(),
        Some(EventlessBudgetState::SpinA)
    );
    machine.process_event(event("spin"));
    assert_eq!(machine.discarded_external_events(), 1);
    assert_eq!(machine.truncated_macrosteps(), 2);
    // The null event a host delivers selects the eventless transition, as the
    // engine selects for it: one microstep of the delivery's own, then the
    // budget's thousand, which leave the loop one state on.
    machine.process_event(<Policy as StatePolicy>::null_event());
    assert_eq!(machine.get_current_state(), EventlessBudgetState::SpinB);
    assert_eq!(machine.discarded_external_events(), 1);
    assert_eq!(machine.truncated_macrosteps(), 3);
    machine.process_event(event("reset"));
    assert_eq!(machine.get_current_state(), EventlessBudgetState::Idle);
    assert!(!machine.last_macrostep_truncated());
    assert_eq!(machine.truncated_macrosteps(), 3);
}

#[test]
fn a_compiled_machine_starts_again_with_none_of_the_events_an_ended_run_raised() {
    type Host = RecordingRaiseAtEndActions;
    type Policy = RaiseAtEndPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(RaiseAtEndPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        RaiseAtEndMachine<Host>,
        RaiseAtEndMachine::new(RaiseAtEndPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("raise_at_end", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 2, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call starts again with none
    // of what an ended run raised.
    let lent = lent_form!(
        RaiseAtEndRun,
        Host,
        lent!(RaiseAtEndRun, RaiseAtEndPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(drive("raise_at_end, lent", &engine, &lent, events), driven);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("raise_at_end", &engine, &lent, events),
        driven
    );

    // One run, written out. `finish` raises `leftover` and ends the run in
    // `done` with the event still queued. Started again, the machine rests in
    // `idle`, where the ended run's `leftover` would have moved it: the new
    // run is delivered none of it. A `leftover` its host sends is taken.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = RaiseAtEndMachine::new(RaiseAtEndPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("finish"));
    assert_eq!(machine.terminal_state(), Some(RaiseAtEndState::Done));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.get_current_state(), RaiseAtEndState::Idle);
    assert!(!machine.is_in_final_state());
    machine.process_event(event("leftover"));
    assert_eq!(machine.get_current_state(), RaiseAtEndState::Moved);
    use RaiseAtEndActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::Finished, Call::TookLeftover]
    );
}

#[test]
fn a_compiled_final_raises_its_done_event_after_its_entry_as_its_engine_does() {
    type Host = RecordingDoneInOrderActions;
    type Policy = DoneInOrderPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(DoneInOrderPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        DoneInOrderMachine<Host>,
        DoneInOrderMachine::new(DoneInOrderPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("done_in_order", &engine, &compiled, events);
    assert!(driven.pairs >= 3 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 5, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call raises its done event
    // after its entry.
    let lent = lent_form!(
        DoneInOrderRun,
        Host,
        lent!(DoneInOrderRun, DoneInOrderPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(drive("done_in_order, lent", &engine, &lent, events), driven);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("done_in_order", &engine, &lent, events),
        driven
    );

    // One run, written out. `finish` raises `from_content` in its content and
    // enters `finished`, whose <onentry> raises `from_entry`; the entry of the
    // <final> raises `done.state.work` after it. The three are taken in the
    // order raised, in the call that delivered `finish`, and the last leaves
    // for `idle`.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = DoneInOrderMachine::new(DoneInOrderPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), DoneInOrderState::Step);
    machine.process_event(event("finish"));
    assert_eq!(machine.get_current_state(), DoneInOrderState::Idle);
    assert_eq!(machine.discarded_external_events(), 0);
    use DoneInOrderActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::Finishing,
            Call::EnteredFinished,
            Call::TookContent,
            Call::TookEntry,
            Call::WorkDone,
        ]
    );
}

#[test]
fn a_compiled_chain_of_done_events_runs_as_its_engines_does() {
    type Host = RecordingDoneChainActions;
    type Policy = DoneChainPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(DoneChainPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        DoneChainMachine<Host>,
        DoneChainMachine::new(DoneChainPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("done_chain", &engine, &compiled, events);
    assert!(driven.pairs >= 3 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 5, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call runs the same chain of
    // done events.
    let lent = lent_form!(
        DoneChainRun,
        Host,
        lent!(DoneChainRun, DoneChainPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(drive("done_chain, lent", &engine, &lent, events), driven);
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(drive_put_down("done_chain", &engine, &lent, events), driven);

    // One run, written out. `finish` enters `inner_done`, whose done event
    // `outer`'s internal transition takes into `outer_done`, whose done event
    // leaves for `after`: three microsteps in the call that delivered it.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = DoneChainMachine::new(DoneChainPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), DoneChainState::Working);
    machine.process_event(event("finish"));
    assert_eq!(machine.get_current_state(), DoneChainState::After);
    assert!(!machine.last_macrostep_truncated());
    use DoneChainActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::InnerFinished,
            Call::InnerReported,
            Call::OuterFinished,
            Call::OuterReported,
            Call::EnteredAfter,
        ]
    );
}

#[test]
fn a_compiled_final_below_a_state_carries_its_donedata_as_its_engine_does() {
    type Host = RecordingDoneNestedDataActions;
    type Policy = DoneNestedDataPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(DoneNestedDataPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let compiled = form!(
        DoneNestedDataMachine<Host>,
        DoneNestedDataMachine::new(DoneNestedDataPolicy::new(Host::default())),
        |m| m.policy().actions().calls().to_vec()
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("done_nested_data", &engine, &compiled, events);
    assert!(driven.pairs >= 2 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call carries the same done
    // data.
    let lent = lent_form!(
        DoneNestedDataRun,
        Host,
        lent!(DoneNestedDataRun, DoneNestedDataPolicy, Host::default()),
        |m| m.host.calls().to_vec()
    );
    assert_eq!(
        drive("done_nested_data, lent", &engine, &lent, events),
        driven
    );

    // One run, written out. Each <final> evaluates its <donedata> as it is
    // entered and raises `done.state.job`; the guard of the first transition
    // on it reads `passed`, which `succeeded`'s <onentry> wrote before the
    // event was raised, and that transition clears it again.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = DoneNestedDataMachine::new(DoneNestedDataPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("tick"));
    for ending in ["pass", "fail", "skip"] {
        machine.process_event(event("go"));
        assert_eq!(machine.get_current_state(), DoneNestedDataState::Working);
        machine.process_event(event(ending));
        assert_eq!(machine.get_current_state(), DoneNestedDataState::Idle);
    }
    assert_eq!(machine.discarded_external_events(), 0);
    use DoneNestedDataActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::JobPassed, Call::JobEnded, Call::JobEnded]
    );
}

/// What a machine whose top-level `<final>`s carry `<donedata>` shows a host:
/// each host call it made, and the done data its run keeps.
#[derive(Debug, Clone, PartialEq)]
enum Shown<C> {
    Call(C),
    DoneData(String),
}

/// `calls`, then `done_data`, as a `Shown` each.
fn shown<C: Clone>(calls: &[C], done_data: &str) -> Vec<Shown<C>> {
    calls
        .iter()
        .cloned()
        .map(Shown::Call)
        .chain([Shown::DoneData(done_data.to_string())])
        .collect()
}

/// `text`, a done data, read as the JSON it is.
fn json_of(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{text:?} is no JSON: {error}"))
}

#[test]
fn a_compiled_run_keeps_its_top_level_donedata_as_its_engine_does() {
    type Host = RecordingDoneTopDataActions;
    type Policy = DoneTopDataPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(DoneTopDataPolicy::new(Host::default())),
        |m| shown(m.policy().actions().calls(), m.donedata_at_final())
    );
    let compiled = form!(
        DoneTopDataMachine<Host>,
        DoneTopDataMachine::new(DoneTopDataPolicy::new(Host::default())),
        |m| shown(m.policy().actions().calls(), m.donedata_at_final())
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("done_top_data", &engine, &compiled, events);
    // Every event a running machine is told is taken, so none is discarded.
    assert!(driven.pairs >= 5 * events.len(), "{driven:?}");
    assert!(driven.ended >= 4, "{driven:?}");
    assert!(driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same done
    // data.
    let lent = lent_form!(
        DoneTopDataRun,
        Host,
        lent!(DoneTopDataRun, DoneTopDataPolicy, Host::default()),
        |m| shown(m.host.calls(), m.donedata_at_final())
    );
    assert_eq!(drive("done_top_data, lent", &engine, &lent, events), driven);

    // One run, written out. `done`'s <donedata> pairs are read from the
    // machine's fields as it is entered, after its <onentry>; a new start and a
    // <final> with no <donedata> keep them, as the engine keeps them; inline
    // <content> is the string it spells.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = DoneTopDataMachine::new(DoneTopDataPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    assert_eq!(machine.donedata_at_final(), "");
    machine.process_event(event("tick"));
    machine.process_event(event("finish"));
    assert_eq!(machine.terminal_state(), Some(DoneTopDataState::Done));
    let kept = serde_json::json!({ "total": 7, "name": "tally", "ok": true });
    assert_eq!(json_of(machine.donedata_at_final()), kept);
    let Ok(()) = machine.initialize();
    machine.process_event(event("abandon"));
    assert_eq!(machine.terminal_state(), Some(DoneTopDataState::Abandoned));
    assert_eq!(json_of(machine.donedata_at_final()), kept);
    let Ok(()) = machine.initialize();
    machine.process_event(event("finish_text"));
    assert_eq!(machine.terminal_state(), Some(DoneTopDataState::Named));
    assert_eq!(
        json_of(machine.donedata_at_final()),
        serde_json::json!("finished")
    );
    use DoneTopDataActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [Call::Ticked, Call::EnteredDone]
    );
}

#[test]
fn a_compiled_parent_hears_its_child_start_and_end_as_its_engine_does() {
    type Host = RecordingInvokeDoneActions;
    type Policy = InvokeDonePolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(InvokeDonePolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        InvokeDoneMachine<Host>,
        on_manual_clock!(InvokeDoneMachine::new(InvokeDonePolicy::new(
            Host::default()
        ))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(InvokeDoneMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("invoke_done", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 2 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 2, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // One run, written out. Entering `working` starts `job` once the
    // macrostep is complete, handing it the 7 it ends on; its `job.ready` and
    // then its `done.invoke.job` are taken in the call that entered
    // `working`. The first start is `working.1.job`, which the first
    // transition on the done event reads; the second is `working.2.job`.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(InvokeDoneMachine::new(InvokeDonePolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), InvokeDoneState::Idle);
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), InvokeDoneState::Idle);
    assert_eq!(machine.discarded_external_events(), 0);
    use InvokeDoneActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::HeardReady,
            Call::FirstDone,
            Call::HeardReady,
            Call::LaterDone,
        ]
    );
}

#[test]
fn a_compiled_parent_cancels_its_children_with_their_state_as_its_engine_does() {
    type Host = RecordingInvokeCancelActions;
    type Policy = InvokeCancelPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(InvokeCancelPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        InvokeCancelMachine<Host>,
        on_manual_clock!(InvokeCancelMachine::new(InvokeCancelPolicy::new(
            Host::default()
        ))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(InvokeCancelMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("invoke_cancel", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 2 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 2, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // One run, written out. `abandon` exits `working` and the running child
    // with it, whose `job.left` is dropped with it; `passing` is left in the
    // macrostep that entered it, so `passer` never starts; a new entry of
    // `working` starts a new child, which a stop exits.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(InvokeCancelMachine::new(InvokeCancelPolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), InvokeCancelState::Working);
    machine.process_event(event("abandon"));
    machine.process_event(event("pass"));
    assert_eq!(machine.get_current_state(), InvokeCancelState::Idle);
    machine.process_event(event("go"));
    machine.stop();
    assert_eq!(machine.discarded_external_events(), 0);
    use InvokeCancelActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::HeardStarted,
            Call::Abandoned,
            Call::Passed,
            Call::HeardStarted,
        ]
    );
}

#[test]
fn a_compiled_parent_talks_with_its_child_as_its_engine_does() {
    type Host = RecordingInvokeTalkActions;
    type Policy = InvokeTalkPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(InvokeTalkPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        InvokeTalkMachine<Host>,
        on_manual_clock!(InvokeTalkMachine::new(InvokeTalkPolicy::new(
            Host::default()
        ))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(InvokeTalkMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("invoke_talk", &engine, &compiled, &inputs);
    // Every input in each of the three states the walk reaches by the parent's
    // state: `idle`, `talking` and `gone`, where `quitting` ends the run.
    // Whether the child has ended is no part of the parent's state, so
    // `talking` after `finish` is reached by the seeded runs alone.
    assert!(driven.pairs >= 3 * inputs.len(), "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.host_calls >= 4, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    assert!(driven.unhandled >= 1, "{driven:?}");

    // One run, written out. The child's 50 ms are its parent's deadline.
    // `ask` sends `ping` and its `pong` is taken in the same call; `poke` is
    // the parent's own and its copy waits in the child until the tick at 50,
    // which takes it before the beat that came due. Once the child ended, a
    // send to it raises error.communication, answered in `talking` and
    // counted as unhandled in `idle`.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(InvokeTalkMachine::new(InvokeTalkPolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), InvokeTalkState::Talking);
    assert_eq!(machine.time_until_next_scheduled_ms(), Some(50));
    assert_eq!(
        machine.next_ready_at(),
        None,
        "the parent arms nothing of its own"
    );
    machine.process_event(event("ask"));
    machine.process_event(event("poke"));
    machine.advance_time_ms(50);
    assert_eq!(machine.time_until_next_scheduled_ms(), None);
    machine.process_event(event("finish"));
    machine.process_event(event("ask"));
    assert_eq!(machine.get_current_state(), InvokeTalkState::Talking);
    assert_eq!(machine.unhandled_error_events(), 0);
    machine.process_event(event("leave"));
    machine.process_event(event("ask"));
    assert_eq!(machine.get_current_state(), InvokeTalkState::Idle);
    assert_eq!(machine.unhandled_error_events(), 1);
    assert_eq!(machine.error_cascade_events(), 0);
    use InvokeTalkActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::HeardPong,
            Call::PokedSelf,
            Call::HeardPoked,
            Call::HeardBeat,
            Call::EchoDone,
            Call::Unreachable,
        ]
    );

    // A second run: `close` has the child answer `quitting` and then `pong`,
    // both queued in the same call. `quitting` ends the run in `gone`, and
    // `pong`, still waiting, is counted as never looked at.
    let mut machine = on_manual_clock!(InvokeTalkMachine::new(InvokeTalkPolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    machine.process_event(event("close"));
    assert_eq!(machine.terminal_state(), Some(InvokeTalkState::Gone));
    assert_eq!(machine.unseen_external_events(), 1);
    assert_eq!(machine.discarded_external_events(), 0);
    assert!(machine.policy().actions().calls().is_empty());
}

#[test]
fn a_compiled_parent_starts_its_children_in_the_order_its_engine_does() {
    type Host = RecordingInvokeOrderActions;
    type Policy = InvokeOrderPolicy<Host>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(InvokeOrderPolicy::new(Host::default()))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(Engine<Policy>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let compiled = form!(
        InvokeOrderMachine<Host>,
        on_manual_clock!(InvokeOrderMachine::new(InvokeOrderPolicy::new(
            Host::default()
        ))),
        |m| m.policy().actions().calls().to_vec(),
        timed_tell!(InvokeOrderMachine<Host>, |machine, _word| {}),
        |t| Some(clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[]);
    let driven = drive("invoke_order", &engine, &compiled, &inputs);
    assert!(driven.pairs >= 2 * inputs.len(), "{driven:?}");
    assert!(driven.host_calls >= 5, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");

    // One run, written out. `outer`'s child starts before `inner`'s, and
    // `inner`'s two in document order; each one's hello is taken before the
    // done event of the one that ended, and both before the next child's.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = on_manual_clock!(InvokeOrderMachine::new(InvokeOrderPolicy::new(
        Host::default()
    )));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    assert_eq!(machine.get_current_state(), InvokeOrderState::Inner);
    machine.process_event(event("reset"));
    assert_eq!(machine.get_current_state(), InvokeOrderState::Idle);
    assert_eq!(machine.discarded_external_events(), 0);
    use InvokeOrderActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::HeardA,
            Call::HeardB,
            Call::BDone,
            Call::HeardC,
            Call::CDone,
        ]
    );
}

/// The three forms of a document with a `<parallel>` or a `<history>`
/// (docs/adr/0168, stage 3), `Engine<$policy<$host>>`, `$machine<$host>` and
/// `$run`, the run lent its host by each call (docs/adr/0235): told events
/// with no data, keeping no time, and read for every active state besides
/// their host calls.
macro_rules! configured_forms {
    ($policy:ident, $machine:ident, $run:ident, $host:ty) => {
        (
            form!(
                Engine<$policy<$host>>,
                Engine::new($policy::new(<$host>::default())),
                |m| m.policy().actions().calls().to_vec(),
                |machine, event| machine.process_event(event),
                |_untimed| None,
                |a| Some(a.get_active_states())
            ),
            form!(
                $machine<$host>,
                $machine::new($policy::new(<$host>::default())),
                |m| m.policy().actions().calls().to_vec(),
                |machine, event| machine.process_event(event),
                |_untimed| None,
                |a| Some(a.get_active_states())
            ),
            lent_form!(
                $run,
                $host,
                lent!($run, $policy, <$host>::default()),
                |m| m.host.calls().to_vec(),
                |lent: &mut Lent<$run, $host>, event| lent
                    .run
                    .process_event_in(event, &mut lent.host),
                |_untimed| None,
                |a| Some(a.get_active_states())
            ),
        )
    };
}

#[test]
fn compiled_regions_take_one_event_together_as_their_engine_does() {
    type Host = RecordingRegionsStepTogetherActions;
    type Policy = RegionsStepTogetherPolicy<Host>;
    let (engine, compiled, lent) = configured_forms!(
        RegionsStepTogetherPolicy,
        RegionsStepTogetherMachine,
        RegionsStepTogetherRun,
        Host
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("regions_step_together", &engine, &compiled, events);
    assert!(driven.pairs >= 4 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 9, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same
    // configuration and makes the same calls.
    assert_eq!(
        drive("regions_step_together, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("regions_step_together", &engine, &lent, events),
        driven
    );

    // One run, written out. `step` in `left_a` and `right_a` takes a
    // transition in each region in one microstep: the two atomic states are
    // exited last first, the two contents run in the order selected, the two
    // targets are entered in document order, and the machine is in the target
    // of the last. The events the contents raised are taken in the order
    // raised, each once by `both`, which both regions reach.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine =
        RegionsStepTogetherMachine::new(RegionsStepTogetherPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    machine.process_event(event("go"));
    use RegionsStepTogetherState as S;
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftA, S::Right, S::RightA]
    );
    machine.process_event(event("step"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftB, S::Right, S::RightB]
    );
    assert_eq!(machine.get_current_state(), S::RightB);
    assert!(machine.is_active(S::LeftB) && !machine.is_active(S::LeftA));
    use RegionsStepTogetherActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::EnteredBoth,
            Call::RightAExited,
            Call::LeftAExited,
            Call::LeftStepped,
            Call::RightStepped,
            Call::LeftBEntered,
            Call::RightBEntered,
            Call::HeardLeft,
            Call::HeardRight,
        ]
    );
}

#[test]
fn a_compiled_region_and_a_transition_leaving_its_parallel_conflict_as_in_its_engine() {
    type Host = RecordingRegionPreemptsLeavingActions;
    type Policy = RegionPreemptsLeavingPolicy<Host>;
    let (engine, compiled, lent) = configured_forms!(
        RegionPreemptsLeavingPolicy,
        RegionPreemptsLeavingMachine,
        RegionPreemptsLeavingRun,
        Host
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("region_preempts_leaving", &engine, &compiled, events);
    assert!(driven.pairs >= 4 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 4, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same
    // configuration and makes the same calls.
    assert_eq!(
        drive("region_preempts_leaving, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("region_preempts_leaving", &engine, &lent, events),
        driven
    );

    // One run, written out. `split`: `left_a`'s own transition, selected
    // first, preempts `both`'s, which `right_a` reached. `quit`: `both`'s,
    // reached from `left_b` first, is removed by `right_a`'s own, whose
    // source lies below it. `split` again: no region answers it, both reach
    // `both`'s transition, and it leaves the <parallel>.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine =
        RegionPreemptsLeavingMachine::new(RegionPreemptsLeavingPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    use RegionPreemptsLeavingState as S;
    machine.process_event(event("split"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftB, S::Right, S::RightA]
    );
    machine.process_event(event("quit"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftB, S::Right, S::RightB]
    );
    machine.process_event(event("split"));
    assert_eq!(machine.get_active_states(), [S::Out]);
    assert_eq!(machine.get_current_state(), S::Out);
    use RegionPreemptsLeavingActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::LeftSplit,
            Call::RightQuit,
            Call::LeftBothOnSplit,
            Call::EnteredOut,
        ]
    );
}

#[test]
fn a_compiled_parallel_completes_as_its_engine_does() {
    type Host = RecordingParallelCompletesActions;
    type Policy = ParallelCompletesPolicy<Host>;
    let (engine, compiled, lent) = configured_forms!(
        ParallelCompletesPolicy,
        ParallelCompletesMachine,
        ParallelCompletesRun,
        Host
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("parallel_completes", &engine, &compiled, events);
    assert!(driven.pairs >= 4 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 5, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same
    // configuration and makes the same calls.
    assert_eq!(
        drive("parallel_completes, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("parallel_completes", &engine, &lent, events),
        driven
    );

    // One run, written out. `finish_left` enters `left_done`, whose done
    // event `both` notes; `finish_right` enters `right_done`, which
    // completes `both`, whose done event leaves for `after`. `quit` enters
    // `end`, which ends the run and exits every state.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = ParallelCompletesMachine::new(ParallelCompletesPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    use ParallelCompletesState as S;
    machine.process_event(event("go"));
    machine.process_event(event("finish_left"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftDone, S::Right, S::RightWork]
    );
    assert!(machine.is_state_in_final_state(S::Left));
    assert!(!machine.is_state_in_final_state(S::Both));
    machine.process_event(event("finish_right"));
    assert_eq!(machine.get_active_states(), [S::After]);
    machine.process_event(event("quit"));
    assert!(machine.is_in_final_state());
    assert!(machine.get_active_states().is_empty());
    use ParallelCompletesActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::LeftFinished,
            Call::LeftReported,
            Call::RightFinished,
            Call::BothReported,
            Call::EnteredAfter,
            Call::Ended,
        ]
    );
}

#[test]
fn a_compiled_history_restores_what_it_recorded_as_its_engine_does() {
    type Host = RecordingHistoryRestoresActions;
    type Policy = HistoryRestoresPolicy<Host>;
    let (engine, compiled, lent) = configured_forms!(
        HistoryRestoresPolicy,
        HistoryRestoresMachine,
        HistoryRestoresRun,
        Host
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("history_restores", &engine, &compiled, events);
    assert!(driven.pairs >= 4 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same
    // configuration and makes the same calls.
    assert_eq!(
        drive("history_restores, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("history_restores", &engine, &lent, events),
        driven
    );

    // One run, written out. Before `work` was exited, `resume_shallow` takes
    // its default transition. Each `pause` records the child of `work` that
    // was active and the atomic state below it; `resume_deep` enters the
    // atomic state, `resume_shallow` the child, by default.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = HistoryRestoresMachine::new(HistoryRestoresPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    use HistoryRestoresState as S;
    machine.process_event(event("resume_shallow"));
    assert_eq!(
        machine.get_active_states(),
        [S::Work, S::PhaseOne, S::OneStart]
    );
    machine.process_event(event("next"));
    machine.process_event(event("pause"));
    machine.process_event(event("resume_deep"));
    assert_eq!(
        machine.get_active_states(),
        [S::Work, S::PhaseOne, S::OneEnd]
    );
    machine.process_event(event("next"));
    machine.process_event(event("next"));
    machine.process_event(event("pause"));
    machine.process_event(event("resume_deep"));
    assert_eq!(
        machine.get_active_states(),
        [S::Work, S::PhaseTwo, S::TwoEnd]
    );
    assert_eq!(machine.get_current_state(), S::TwoEnd);
    machine.process_event(event("pause"));
    machine.process_event(event("resume_shallow"));
    assert_eq!(
        machine.get_active_states(),
        [S::Work, S::PhaseTwo, S::TwoStart]
    );
    assert_eq!(machine.get_current_state(), S::TwoStart);
    use HistoryRestoresActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::EnteredOneEnd,
            Call::EnteredOneEnd,
            Call::EnteredPhaseTwo,
            Call::EnteredTwoStart,
            Call::EnteredTwoEnd,
            Call::EnteredPhaseTwo,
            Call::EnteredTwoEnd,
            Call::EnteredPhaseTwo,
            Call::EnteredTwoStart,
        ]
    );
}

#[test]
fn a_compiled_history_in_a_region_runs_its_default_as_its_engine_does() {
    type Host = RecordingHistoryInRegionActions;
    type Policy = HistoryInRegionPolicy<Host>;
    let (engine, compiled, lent) = configured_forms!(
        HistoryInRegionPolicy,
        HistoryInRegionMachine,
        HistoryInRegionRun,
        Host
    );
    let events = <Policy as StatePolicy>::EVENTS;
    let driven = drive("history_in_region", &engine, &compiled, events);
    assert!(driven.pairs >= 4 * events.len(), "{driven:?}");
    assert!(driven.host_calls >= 3, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0235: the run lent its host by each call keeps the same
    // configuration and makes the same calls.
    assert_eq!(
        drive("history_in_region, lent", &engine, &lent, events),
        driven
    );
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("history_in_region", &engine, &lent, events),
        driven
    );

    // One run, written out. With nothing recorded, `resume` takes the
    // default transition of `left_memory`, whose content runs after `left`'s
    // entry and before `left_two`'s, and enters `right` by default. Once
    // `away` recorded `left_one`, `resume` enters it, with no content.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let mut machine = HistoryInRegionMachine::new(HistoryInRegionPolicy::new(Host::default()));
    let Ok(()) = machine.initialize();
    use HistoryInRegionState as S;
    machine.process_event(event("resume"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftTwo, S::Right, S::RightOne]
    );
    assert_eq!(machine.get_current_state(), S::LeftTwo);
    machine.process_event(event("flip"));
    machine.process_event(event("turn"));
    machine.process_event(event("away"));
    assert_eq!(machine.get_active_states(), [S::Idle]);
    machine.process_event(event("resume"));
    assert_eq!(
        machine.get_active_states(),
        [S::Both, S::Left, S::LeftOne, S::Right, S::RightOne]
    );
    assert_eq!(machine.get_current_state(), S::LeftOne);
    use HistoryInRegionActionsCall as Call;
    assert_eq!(
        machine.policy().actions().calls(),
        [
            Call::LeftRememberedNothing,
            Call::EnteredLeftTwo,
            Call::EnteredRight,
            Call::EnteredRight,
        ]
    );
}

/// One duty of the bench rig, as its host performed it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RigCall {
    OpenChute,
    CloseChute,
    StartMotor,
    StopMotor,
    SoundAlarm,
}

/// The bench rig's host: it performs the duties, which here is to write them
/// into the rig's one log. A machine taken up is handed another of these over
/// the same log, as a host hands each a value that reaches its one device.
#[derive(Debug, Clone, Default)]
struct RigHost {
    log: Arc<Mutex<Vec<RigCall>>>,
}

impl RigHost {
    fn write(&self, call: RigCall) {
        self.log.lock().expect("the log is not poisoned").push(call);
    }

    fn calls(&self) -> Vec<RigCall> {
        self.log.lock().expect("the log is not poisoned").clone()
    }
}

impl BenchRigActions for RigHost {
    const REALIZATION: ActionRealization = ActionRealization::Performs;

    fn open_chute(&mut self) {
        self.write(RigCall::OpenChute);
    }

    fn close_chute(&mut self) {
        self.write(RigCall::CloseChute);
    }

    fn start_motor(&mut self) {
        self.write(RigCall::StartMotor);
    }

    fn stop_motor(&mut self) {
        self.write(RigCall::StopMotor);
    }

    fn sound_alarm(&mut self) {
        self.write(RigCall::SoundAlarm);
    }
}

puts_down!(
    @ BenchRigMachine<RigHost>, BenchRigHeld, |machine| *machine,
    |held| BenchRigMachine::from_held(held, machine.actions().clone()), attention, faults
);

/// What the bench rig is told: an event with no data, or a piece of a weight.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rig<E> {
    Bare(E),
    Piece(u8),
}

/// How a rig of type `$machine` is told a `Rig` step: one spelling for both
/// forms.
macro_rules! rig_tell {
    ($machine:ty) => {
        |machine: &mut $machine, step: Rig<_>| match step {
            Rig::Bare(event) => machine.process_event(event),
            Rig::Piece(weight) => {
                machine.process_piece_counted_with(BenchRigPieceCountedRef { weight })
            }
        }
    };
}

/// What a rig shows of its host and its data, both forms by one spelling: the
/// duties performed, and what its published variables hold.
fn rig_seen(policy: &BenchRigPolicy<RigHost>) -> Vec<(Vec<RigCall>, bool, u8)> {
    vec![(
        policy.actions().calls(),
        policy.attention(),
        policy.faults(),
    )]
}

#[test]
fn a_compiled_machine_of_regions_flags_and_duties_runs_as_its_engine_does() {
    type Policy = BenchRigPolicy<RigHost>;
    let engine = form!(
        Engine<Policy>,
        Engine::new(BenchRigPolicy::new(RigHost::default())),
        |m| rig_seen(m.policy()),
        rig_tell!(Engine<Policy>),
        |_untimed| None,
        |a| Some(a.get_active_states())
    );
    let compiled = form!(
        BenchRigMachine<RigHost>,
        BenchRigMachine::new(BenchRigPolicy::new(RigHost::default())),
        |m| rig_seen(m.policy()),
        rig_tell!(BenchRigMachine<RigHost>),
        |_untimed| None,
        |a| Some(a.get_active_states())
    );
    let mut inputs: Vec<Rig<_>> = <Policy as StatePolicy>::EVENTS
        .iter()
        .map(|&event| Rig::Bare(event))
        .collect();
    inputs.extend([Rig::Piece(0), Rig::Piece(40), Rig::Piece(240)]);
    let driven = drive("bench_rig", &engine, &compiled, &inputs);
    // Each region was moved through its states, and a piece with no data was
    // refused at the door.
    assert!(driven.pairs >= 5 * inputs.len(), "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    // docs/adr/0252: put down between two calls, it shows the same.
    assert_eq!(
        drive_put_down("bench_rig", &engine, &compiled, &inputs),
        driven
    );

    // One run, written out, each step taken by a machine that stands for that
    // step alone.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let bare = |name: &str| Rig::Bare(names(name).expect("the machine numbers the event"));
    let host = RigHost::default();
    let mut row = BenchRigHeld::INITIAL;
    use BenchRigState as S;
    for (step, feeder, lamp) in [
        (bare("cover.close"), S::Parked, S::Dark),
        (bare("power.on"), S::Parked, S::Dark),
        (bare("load"), S::Loading, S::Dark),
        (Rig::Piece(0), S::Loading, S::Dark),
        (Rig::Piece(40), S::Running, S::Green),
        (Rig::Piece(40), S::Running, S::Green),
        (bare("pause"), S::Running, S::Amber),
        (bare("pause"), S::Running, S::Green),
        (Rig::Piece(240), S::Parked, S::Red),
        (bare("load"), S::Parked, S::Red),
        (bare("clear"), S::Parked, S::Dark),
        (bare("load"), S::Loading, S::Dark),
    ] {
        let mut machine = BenchRigMachine::from_held(row, host.clone());
        (rig_tell!(BenchRigMachine<RigHost>))(&mut machine, step);
        assert_eq!(
            machine.get_active_states(),
            [S::Rig, S::Feeder, feeder, S::Lamp, lamp],
            "after {step:?}"
        );
        row = machine.held().expect("the machine is at rest");
    }
    assert_eq!((row.attention(), row.faults()), (false, 1));
    use RigCall as Call;
    assert_eq!(
        host.calls(),
        [
            Call::OpenChute,
            Call::CloseChute,
            Call::StartMotor,
            Call::StopMotor,
            Call::SoundAlarm,
            Call::OpenChute,
        ]
    );
}

/// One call the door's minder made of its host, or, as `Fields`, what its
/// published variables hold.
#[derive(Debug, Clone, Copy, PartialEq)]
enum DoorCall {
    Open(bool),
    NoteShut,
    Complain,
    Fields {
        opened_at: u64,
        chill: i16,
        share: f64,
        fault: DoorFault,
        grace: Option<u8>,
        last_fault: Option<DoorFault>,
    },
}

/// The door's host: whether its row says the door is open, and the calls the
/// machine made of it.
#[derive(Debug, Default)]
struct DoorRow {
    open: Cell<bool>,
    calls: RefCell<Vec<DoorCall>>,
}

impl DoorMinderActions for DoorRow {
    fn note_shut(&mut self) {
        self.calls.get_mut().push(DoorCall::NoteShut);
    }

    fn complain(&mut self) {
        self.calls.get_mut().push(DoorCall::Complain);
    }

    fn open(&self) -> bool {
        let open = self.open.get();
        self.calls.borrow_mut().push(DoorCall::Open(open));
        open
    }
}

/// What the minder shows of its host and its data.
fn door_seen<A>(policy: &DoorMinderPolicy<A>, host: &DoorRow) -> Vec<DoorCall> {
    let mut seen = host.calls.borrow().clone();
    seen.push(DoorCall::Fields {
        opened_at: policy.opened_at(),
        chill: policy.chill(),
        share: policy.share(),
        fault: policy.fault(),
        grace: policy.grace(),
        last_fault: policy.last_fault(),
    });
    seen
}

// A minder taken up reads the clock the one put down read: the host's.
puts_down!(
    @ Lent<DoorMinderRun, DoorRow>, DoorMinderHeld, |machine| machine.run,
    |held| DoorMinderRun::from_held(held, machine.run.clock(), LentHost),
    opened_at, chill, share, fault, grace, last_fault
);

/// The `Clock` of `$m`, a machine that keeps time and arms nothing, but for the
/// steps it took before any tick, which a machine put down does not keep
/// (docs/adr/0252, D5).
macro_rules! armless_clock_of {
    ($m:expr) => {
        Clock {
            unattended: 0,
            ..clock_of!($m)
        }
    };
}

#[test]
fn a_compiled_machine_that_samples_its_turn_is_put_down_between_two_events() {
    type Policy = DoorMinderPolicy<DoorRow>;
    let engine = form!(
        Engine<Policy>,
        on_manual_clock!(Engine::new(DoorMinderPolicy::new(DoorRow::default()))),
        |m| door_seen(m.policy(), m.policy().actions()),
        timed_tell!(Engine<Policy>, |machine, word| machine
            .policy()
            .actions()
            .open
            .set(word != 0)),
        |t| Some(armless_clock_of!(t))
    );
    let lent = lent_form!(
        DoorMinderRun,
        DoorRow,
        on_manual_clock!(lent!(DoorMinderRun, DoorMinderPolicy, DoorRow::default())),
        |m| door_seen(m.run.policy(), &m.host),
        lent_timed_tell!(DoorMinderRun, DoorRow, |lent, word| lent
            .host
            .open
            .set(word != 0)),
        |t| Some(armless_clock_of!(t))
    );
    let inputs = timed_inputs(<Policy as StatePolicy>::EVENTS, &[0, 1]);
    let driven = drive("door_minder, lent", &engine, &lent, &inputs);
    assert!(driven.host_calls >= 4, "{driven:?}");
    assert!(driven.ended >= 1, "{driven:?}");
    assert!(driven.discarded >= 1 && driven.unseen >= 1, "{driven:?}");
    assert_eq!(
        drive_put_down("door_minder", &engine, &lent, &inputs),
        driven
    );

    // One run, written out: every width is read back as it was written, a
    // negative number and an absent value among them.
    let names = <Policy as StatePolicy>::get_event_from_name;
    let event = |name: &str| names(name).expect("the machine numbers the event");
    let first = DoorMinderHeld::INITIAL;
    assert_eq!(
        (first.opened_at(), first.chill(), first.share()),
        (0, -300, 0.5)
    );
    assert_eq!(
        (first.fault(), first.grace(), first.last_fault()),
        (DoorFault::Sound, Some(2), None)
    );
    let mut host = DoorRow::default();
    host.open.set(true);
    let mut minder =
        DoorMinderMachine::<LentHost>::from_held(first, SceClock::Manual(5_000_000), LentHost);
    minder.process_event_in(event("check"), &mut host);
    let ajar = minder.held().expect("the machine is at rest");
    assert_eq!((ajar.opened_at(), ajar.chill()), (5_000, 1200));
    let mut minder =
        DoorMinderMachine::<LentHost>::from_held(ajar, SceClock::Manual(5_100_000), LentHost);
    assert_eq!(minder.get_current_state(), DoorMinderState::Ajar);
    minder.process_event_in(event("check"), &mut host);
    let late = minder.held().expect("the machine is at rest");
    assert_eq!(
        (late.fault(), late.grace(), late.last_fault()),
        (DoorFault::LeftOpen, Some(9), Some(DoorFault::LeftOpen))
    );
    host.open.set(false);
    minder.process_event_in(event("check"), &mut host);
    let shut = minder.held().expect("the machine is at rest");
    assert_eq!((shut.chill(), shut.share()), (-1, 0.25));
    assert_eq!(
        (shut.fault(), shut.grace(), shut.last_fault()),
        (DoorFault::Sound, None, Some(DoorFault::LeftOpen))
    );
}
