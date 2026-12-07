// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Regression: `Engine::schedule_event` / `tick` / `has_ready_events` must
// resolve "now" through `<P::Hal as Hal>::now_ticks_ms()` under both std and
// no_std. Pre-fix the std path read `Instant::now()` directly and the Hal
// trait was decorative on host builds — a consumer-supplied synthetic-clock
// `Hal` impl had no effect on scheduler resolution, blocking deterministic
// timer-driven SCXML tests under host CI.
//
// This fixture wires a `MockHal` whose tick comes from an `AtomicU64` the
// test advances by hand, then asserts that a delayed `<send>`-equivalent
// schedule fires exactly when the mock clock crosses the ready-time. If
// `sched_now` regresses to reading `Instant::now()` directly, step (3)
// below fails because the real wall clock never reaches the synthetic
// ready-time during the test's wall-clock lifetime (and conversely the
// scheduler would fire as soon as the real clock advanced past the synthetic
// 0-anchored ready-time, which would also fail step (2)).

use core::time::Duration;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use sce_rust_runtime::helpers::hierarchy::BoundedVec;
use sce_rust_runtime::{
    state_scratch, state_words, DocumentTables, Engine, EngineState, EventId, Hal, HistoryId,
    NoHistory, RunStore, SceClock, StateId, StateKind, StatePolicy, StateRow, Target, TransitionId,
    TransitionRow, Workspace,
};

// ─────────────────────────────────────────────────────────────
// MockHal: process-global tick the test drives by hand
// ─────────────────────────────────────────────────────────────

static MOCK_TICK_MS: AtomicU64 = AtomicU64::new(0);

// `MOCK_TICK_MS` is one process-global clock, but cargo runs the `#[test]`
// functions in this binary on PARALLEL threads. Two tests that drive the
// clock (`scheduler_consults_hal_under_std`,
// `a_delay_below_a_tick_is_due_at_the_next_tick`) therefore race: one test's
// `mock_set_ticks` can interleave between the other's anchor and its
// `schedule_event`, so `ready_at` is computed against the wrong epoch and a
// later assertion observes a clock below it. The race only manifests under
// load (workspace `cargo test`), not in isolation. Serialize every
// clock-driving test on this lock so each runs with exclusive ownership of
// the global tick. `into_inner` ignores poisoning: a failing assertion in
// one test must surface as that test's failure, not cascade into a panic in
// the next test's `lock()`.
static CLOCK_LOCK: Mutex<()> = Mutex::new(());

fn lock_clock() -> MutexGuard<'static, ()> {
    CLOCK_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn mock_set_ticks(ms: u64) {
    MOCK_TICK_MS.store(ms, Ordering::SeqCst);
}

#[derive(Debug, Clone, Copy, Default)]
struct MockHal;

impl Hal for MockHal {
    fn now_ticks_ms() -> u64 {
        MOCK_TICK_MS.load(Ordering::SeqCst)
    }
    fn wake() {}
    fn irq_save<F, R>(f: F) -> R
    where
        F: FnOnce() -> R,
    {
        f()
    }
}

// ─────────────────────────────────────────────────────────────
// Minimal StatePolicy — enough surface for Engine::new / schedule_event /
// has_ready_events. No transitions exercised; we only need the scheduler
// path to read MockHal.
// ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum St {
    S0,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Ev {
    Null,
    Delayed,
}

struct MockPolicy;

impl MockPolicy {
    fn new() -> Self {
        Self
    }
}

impl StatePolicy for MockPolicy {
    type State = St;
    type Event = Ev;
    type History = NoHistory;
    type Payload = ();
    // docs/adr/0124: its events carry no data.
    type EventData<'e> = ();
    type Hal = MockHal;
    type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload>;
    type ExternalQueue = sce_rust_runtime::EventQueue<Self::Payload>;
    // It reads no person, and holds none (docs/adr/0116).
    type Principal = sce_rust_runtime::NoPrincipal;
    type ScheduledSendId = sce_rust_runtime::SceString;
    // The tests below arm delayed events, so this policy keeps the queue they
    // wait in.
    type Scheduler = sce_rust_runtime::PullScheduler<Self::ScheduledSendId>;
    type DoneData = sce_rust_runtime::NoDoneData;
    type Workspace = Workspace<{ state_scratch(1) }, 1, 6, 0>;
    type RunStore = RunStore<{ state_words(1) }, 0, 0>;
    type Configuration = BoundedVec<St, 1>;
    type StartFailure = core::convert::Infallible;

    // One child of the `<scxml>` element and no transition of its own: the
    // only row of the transitions table is the document's initial transition.
    const TABLES: &'static DocumentTables<'static> = &DocumentTables {
        states: &[StateRow::new(None, StateKind::Atomic, StateId(0), None)],
        histories: &[],
        transitions: &[TransitionRow::new(
            None,
            Target::state(StateId(0)),
            false,
            false,
        )],
        targets: &[],
        initial: TransitionId(0),
        default_state: StateId(St::S0 as u16),
        null_event: EventId(0),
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
    const STATES: &'static [St] = &[St::S0];
    const HISTORIES: &'static [NoHistory] = &[];
    const EVENTS: &'static [Ev] = &[Ev::Null, Ev::Delayed];

    fn state_id(s: Self::State) -> StateId {
        StateId(s as u16)
    }
    fn history_id(h: Self::History) -> HistoryId {
        match h {}
    }
    fn event_id(e: Self::Event) -> EventId {
        EventId(e as u16)
    }

    fn null_event() -> Self::Event {
        Ev::Null
    }

    fn get_event_name(e: Self::Event) -> &'static str {
        match e {
            Ev::Null => "",
            Ev::Delayed => "delayed",
        }
    }
    fn get_event_from_name(name: &str) -> Option<Self::Event> {
        match name {
            "delayed" => Some(Ev::Delayed),
            _ => None,
        }
    }
    fn get_state_name(_s: Self::State) -> &'static str {
        "s0"
    }
    fn get_state_from_name(name: &str) -> Option<Self::State> {
        match name {
            "s0" => Some(St::S0),
            _ => None,
        }
    }

    // `_is_default_entry` is unused: this policy has no compound states.
    fn event_data<'a>(
        _held: &'a sce_rust_runtime::CurrentEventData<'_, Self>,
    ) -> Self::EventData<'a> {
    }

    fn execute_entry_actions(
        &mut self,
        _s: StateId,
        _event_data: Self::EventData<'_>,
        _eng: &mut EngineState<Self>,
        _is_default_entry: bool,
    ) {
    }
    fn execute_exit_actions(
        &mut self,
        _s: StateId,
        _event_data: Self::EventData<'_>,
        _eng: &mut EngineState<Self>,
    ) {
    }
    fn first_enabled_transition(
        &mut self,
        _s: StateId,
        _e: EventId,
        _event_data: Self::EventData<'_>,
        _eng: &mut EngineState<Self>,
    ) -> Option<TransitionId> {
        None
    }
    fn execute_transition_content(
        &mut self,
        _t: TransitionId,
        _event_data: Self::EventData<'_>,
        _eng: &mut EngineState<Self>,
    ) {
    }
}

// ─────────────────────────────────────────────────────────────
// Regression: schedule_event / has_ready_events route through Hal
// ─────────────────────────────────────────────────────────────

#[test]
fn scheduler_consults_hal_under_std() {
    // Exclusive ownership of the process-global mock clock for this test's
    // duration — no parallel test may mutate `MOCK_TICK_MS` between the
    // anchor below and the assertions.
    let _clock = lock_clock();

    // Anchor mock clock at a known epoch so the test is independent of any
    // prior mutation.
    mock_set_ticks(1_000_000);

    let mut engine = Engine::<MockPolicy>::new(MockPolicy::new());
    let Ok(()) = engine.initialize();

    // (1) Schedule a 5s delayed event. ready_at = now_ticks_ms() + 5000.
    let _send_id = engine.schedule_event(Ev::Delayed, Duration::from_secs(5), "sid1", "", "");

    // (2) Clock still at 1_000_000 → not ready.
    assert!(
        !engine.has_ready_events(),
        "scheduler must not fire before Hal-reported clock crosses ready_at \
         (regression: pre-fix std path read Instant::now() directly, which would \
         have started at a fresh wall-clock anchor and never compared against \
         the synthetic ready_at)"
    );

    // (3) Advance mock to one tick past ready_at → must be ready. If sched_now
    // regresses to Instant::now(), this assertion fails because real wall-clock
    // milliseconds since process start are nowhere near 1_005_001.
    mock_set_ticks(1_005_001);
    assert!(
        engine.has_ready_events(),
        "scheduler must observe Hal clock advancing past ready_at \
         (regression: pre-fix std path was Hal-blind)"
    );
}

#[test]
fn a_delay_below_a_tick_is_due_at_the_next_tick() {
    // Serialize against the other clock-driving test (see `CLOCK_LOCK`).
    let _clock = lock_clock();

    // The deadline is 500us after the turn's reading, to the microsecond; this
    // HAL ticks in whole milliseconds, so its clock reaches the deadline at the
    // tick after the one the send was made in, never at that one.
    mock_set_ticks(2_000_000);

    let mut engine = Engine::<MockPolicy>::new(MockPolicy::new());
    let Ok(()) = engine.initialize();

    let _ = engine.schedule_event(Ev::Delayed, Duration::from_micros(500), "sid2", "", "");

    // ready_at = 2_000_000_000us + 500us; the HAL reads 2_000_000_000us now.
    assert!(
        !engine.has_ready_events(),
        "a 500us delay waits one whole tick; it is not due at the tick it was sent in"
    );
    mock_set_ticks(2_000_001);
    assert!(
        engine.has_ready_events(),
        "a 500us delay is due at the next tick"
    );
}

/// On a clock the host owns, a delay below a millisecond comes due exactly
/// when its microseconds have passed: not a microsecond before, and with no
/// millisecond between the delay and its deadline.
#[test]
fn a_delay_below_a_millisecond_is_due_at_its_microsecond() {
    let mut engine = Engine::<MockPolicy>::new(MockPolicy::new());
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();

    let _ = engine.schedule_event(Ev::Delayed, Duration::from_micros(300), "sid3", "", "");
    assert_eq!(engine.next_ready_at(), Some(300));
    assert_eq!(engine.time_until_next_scheduled_us(), Some(300));
    assert_eq!(
        engine.time_until_next_scheduled_ms(),
        Some(1),
        "a host whose timer counts milliseconds sleeps past the deadline, never short of it"
    );

    engine.advance_time_us(299);
    assert_eq!(
        engine.next_ready_at(),
        Some(300),
        "299us after a 300us delay, the event still waits"
    );
    engine.advance_time_us(1);
    assert_eq!(
        engine.next_ready_at(),
        None,
        "300us after a 300us delay, the tick took the event"
    );
    assert_eq!(engine.now_us(), 300);
    assert_eq!(engine.now_ms(), 0);
}
