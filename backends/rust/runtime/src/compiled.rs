// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a machine printed as its own transition body keeps beside its policy
//! (docs/adr/0159).
//!
//! A document of the compiled class leaves nothing of Appendix D to decide when
//! it runs but its guards: one external event is one microstep, the
//! configuration is one atomic state and its ancestors, and what each pair of a
//! state and an event exits, runs and enters was computed when the document was
//! built. The generator prints such a machine as a `match` of its own, which
//! links none of the engine, its queues or its procedures. What the run still
//! keeps is this: the state it is in, whether it goes on, the top-level
//! `<final>` it ended in, the counts and the last events [`EngineState`] keeps
//! of the events no transition took, of those it never looked at and of the
//! error events no transition answered, and, with the `transition-observer`
//! feature, the observer it tells each transition taken (docs/adr/0089).
//!
//! An event that carries data meets the door `Engine` holds it to before any
//! guard reads the data (`door`, docs/adr/0086, section 4.2; docs/adr/0124,
//! D2), the same function of the runtime for both forms, so a delivery whose
//! data does not fit its type is answered alike in both.
//!
//! A document whose content arms or cancels a delayed send to the machine
//! itself, or that samples a turn (an input its host provides, the turn's
//! instant `_x.now_ms`; docs/adr/0172), keeps time as well (docs/adr/0168,
//! stage 2): the run holds a [`CompiledClock`], the clock the engine would
//! read, the reading latched while a turn is open and the delayed-send queue
//! of the policy's own type, and answers the engine's names for them. Every
//! other document's run holds [`Untimed`], which is of no size.
//!
//! The generated machine derefs to a [`CompiledRun`], as an `Engine` derefs
//! to its [`EngineState`], so a host reads both by the same names. The methods
//! marked hidden are the printed body's own and are not a host's to call.
//!
//! [`EngineState`]: crate::EngineState

use core::time::Duration;

use crate::clock::SceClock;
#[cfg(feature = "std")]
use crate::engine::ScheduledAct;
use crate::engine::{SchedTimePoint, MAX_EXTERNAL_EVENTS_PER_CALL};
use crate::hal::Hal;
use crate::policy::{CurrentEventData, StatePolicy};
use crate::scheduler_storage::sealed::SchedulerOps;

/// What an event no transition takes is counted as by a machine printed as its
/// own transition body (`CompiledRun::untaken`). The printed body's.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Untaken {
    /// A delivery: counted as discarded.
    Discarded,
    /// An `error.execution` the door took in a refused delivery's place: counted
    /// as unhandled.
    Unhandled,
}

/// The form a generated machine is printed in, which the generator writes
/// beside it as a constant (docs/adr/0159).
///
/// A document of the compiled class is printed in both forms, and a host names
/// the compiled one through the machine's alias; any other document is printed
/// over its tables alone. A form a host does not name is not linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineForm {
    /// `Engine<P>` over the document's tables (docs/adr/0064).
    Tables,
    /// The machine's own transition body (docs/adr/0159).
    Compiled,
}

/// What the run of a machine printed as its own transition body keeps: the
/// part of [`EngineState`](crate::EngineState) such a machine has, read by the
/// same names.
///
/// `S` and `E` are the machine's own state and event types. `T` is what the
/// run keeps of time: [`Untimed`], of no size, for a document that arms no
/// delayed send and samples no turn, and [`CompiledClock`] for one that does.
pub struct CompiledRun<S, E, T = Untimed> {
    /// The atomic state the machine is in: the default state before it starts,
    /// and the top-level `<final>` it ended in once it has ended.
    current: S,
    /// Whether the run goes on: from the start until it ends or is stopped.
    running: bool,
    /// The top-level `<final>` the run entered, which ended it.
    ended_in: Option<S>,
    discarded_external_events: u32,
    last_discarded_event: Option<E>,
    unseen_external_events: u32,
    last_unseen_event: Option<E>,
    /// Only a `std` build's door refuses a delivery, so only there is an error
    /// taken in a refused delivery's place to be left unanswered.
    #[cfg(feature = "std")]
    unhandled_error_events: u32,
    #[cfg(feature = "std")]
    last_unhandled_error: Option<E>,
    #[cfg(feature = "transition-observer")]
    transition_observer: Option<crate::transition_observer::Observer<S>>,
    /// What the run keeps of time.
    time: T,
}

impl<S: Copy, E: Copy, T: RunClock> CompiledRun<S, E, T> {
    /// A run that has not started, naming `default_state` as its state, as an
    /// engine that has not started names its tables' default state.
    pub const fn new(default_state: S) -> Self {
        Self {
            current: default_state,
            running: false,
            ended_in: None,
            discarded_external_events: 0,
            last_discarded_event: None,
            unseen_external_events: 0,
            last_unseen_event: None,
            #[cfg(feature = "std")]
            unhandled_error_events: 0,
            #[cfg(feature = "std")]
            last_unhandled_error: None,
            #[cfg(feature = "transition-observer")]
            transition_observer: None,
            time: T::NEW,
        }
    }

    /// The atomic state the machine is in.
    pub fn get_current_state(&self) -> S {
        self.current
    }

    /// Whether the run goes on: it has started, and has neither ended in a
    /// top-level `<final>` nor been stopped.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Whether the run has ended in a `<final>` child of the `<scxml>`
    /// element: the answer [`EngineState::is_in_final_state`] gives.
    ///
    /// [`EngineState::is_in_final_state`]: crate::EngineState::is_in_final_state
    pub fn is_in_final_state(&self) -> bool {
        self.ended_in.is_some()
    }

    /// The top-level `<final>` the run ended in, or `None` while it runs or
    /// before it starts.
    pub fn terminal_state(&self) -> Option<S> {
        self.ended_in
    }

    /// How many external events the running machine was told that took no
    /// transition: no transition of its state is enabled by the event, or the
    /// guard of every one that is failed. The count
    /// [`EngineState::discarded_external_events`] keeps.
    ///
    /// [`EngineState::discarded_external_events`]: crate::EngineState::discarded_external_events
    pub fn discarded_external_events(&self) -> u32 {
        self.discarded_external_events
    }

    /// The most recent event
    /// [`discarded_external_events`](Self::discarded_external_events) counted.
    pub fn last_discarded_event(&self) -> Option<E> {
        self.last_discarded_event
    }

    /// How many external events the machine was told while it was not running:
    /// before its start, after its end, or after it was stopped. The count
    /// [`EngineState::unseen_external_events`] keeps.
    ///
    /// [`EngineState::unseen_external_events`]: crate::EngineState::unseen_external_events
    pub fn unseen_external_events(&self) -> u32 {
        self.unseen_external_events
    }

    /// The most recent event
    /// [`unseen_external_events`](Self::unseen_external_events) counted.
    pub fn last_unseen_event(&self) -> Option<E> {
        self.last_unseen_event
    }

    /// How many error events the machine took that no transition answered:
    /// the `error.execution` its door took in the place of a delivery it
    /// refused, in a state that takes no transition for it (docs/adr/0086,
    /// section 4.2). The count [`EngineState::unhandled_error_events`] keeps.
    ///
    /// [`EngineState::unhandled_error_events`]: crate::EngineState::unhandled_error_events
    #[cfg(feature = "std")]
    pub fn unhandled_error_events(&self) -> u32 {
        self.unhandled_error_events
    }

    /// How many error events the machine took that no transition answered:
    /// none on a `no_std` build, whose door refuses nothing.
    #[cfg(not(feature = "std"))]
    pub fn unhandled_error_events(&self) -> u32 {
        0
    }

    /// The most recent error event
    /// [`unhandled_error_events`](Self::unhandled_error_events) counted.
    #[cfg(feature = "std")]
    pub fn last_unhandled_error(&self) -> Option<E> {
        self.last_unhandled_error
    }

    /// The most recent error event
    /// [`unhandled_error_events`](Self::unhandled_error_events) counted:
    /// none on a `no_std` build, whose door refuses nothing.
    #[cfg(not(feature = "std"))]
    pub fn last_unhandled_error(&self) -> Option<E> {
        None
    }

    /// Tell `observer` each transition this machine takes from now on, by the
    /// row of its emitted transition table (docs/adr/0089), as
    /// [`EngineState::set_transition_observer`] tells it: after the selection
    /// and before the first exit.
    ///
    /// [`EngineState::set_transition_observer`]: crate::EngineState::set_transition_observer
    #[cfg(all(feature = "transition-observer", feature = "std"))]
    pub fn set_transition_observer<F>(&mut self, observer: F)
    where
        F: FnMut(crate::transition_observer::TransitionTaken<S>) + Send + 'static,
    {
        self.transition_observer = Some(Box::new(observer));
    }

    /// Tell `observer` each transition this machine takes from now on, by the
    /// row of its emitted transition table (docs/adr/0089). The bare-metal
    /// profile has no allocator to box a closure in, so it is a `fn` pointer.
    #[cfg(all(feature = "transition-observer", not(feature = "std")))]
    pub fn set_transition_observer(
        &mut self,
        observer: fn(crate::transition_observer::TransitionTaken<S>),
    ) {
        self.transition_observer = Some(observer);
    }

    /// Stop telling an observer anything (docs/adr/0089).
    #[cfg(feature = "transition-observer")]
    pub fn clear_transition_observer(&mut self) {
        self.transition_observer = None;
    }

    /// The run starts: it goes on, and has not ended, and nothing an earlier
    /// run armed waits for it, as `Engine::initialize` empties the delayed-send
    /// queue (docs/adr/0132). The printed body's.
    #[doc(hidden)]
    pub fn start(&mut self) {
        self.running = true;
        self.ended_in = None;
        self.time.restart();
    }

    /// The microstep brought the machine into `state`. The printed body's.
    #[doc(hidden)]
    pub fn enter(&mut self, state: S) {
        self.current = state;
    }

    /// The microstep entered `state`, a top-level `<final>`, and the run is
    /// over: what the run still has active is exited next. The printed body's.
    #[doc(hidden)]
    pub fn end_in(&mut self, state: S) {
        self.ended_in = Some(state);
    }

    /// The interpreter is exited: the run goes on no more. The printed body's.
    #[doc(hidden)]
    pub fn exit(&mut self) {
        self.running = false;
    }

    /// `event` was told a machine that was not running. The printed body's.
    #[doc(hidden)]
    pub fn refuse(&mut self, event: E) {
        self.unseen_external_events = self.unseen_external_events.saturating_add(1);
        self.last_unseen_event = Some(event);
    }

    /// `event` took no transition, and `untaken` says what that makes it: a
    /// delivery no transition takes is discarded, and an `error.execution` the
    /// door took in a delivery's place is unhandled. The selection's own
    /// fall-through, with the constant its caller states, so that the arms that
    /// take a transition return nothing and share no tail with this one: a
    /// selection that answered whether it took one had its arms' returns
    /// merged into one tail per dispatch, 20 B more in one machine of the
    /// consumer's (docs/adr/0168, stage 2, step 1). The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn untaken(&mut self, event: E, untaken: Untaken) {
        match untaken {
            Untaken::Discarded => self.discard(event),
            Untaken::Unhandled => self.unhandled(event),
        }
    }

    /// `event` took no transition. The printed body's.
    #[doc(hidden)]
    pub fn discard(&mut self, event: E) {
        self.discarded_external_events = self.discarded_external_events.saturating_add(1);
        self.last_discarded_event = Some(event);
    }

    /// `error`, taken in the place of a delivery its door refused, took no
    /// transition. The printed body's.
    #[doc(hidden)]
    #[cfg(feature = "std")]
    pub fn unhandled(&mut self, error: E) {
        self.unhandled_error_events = self.unhandled_error_events.saturating_add(1);
        self.last_unhandled_error = Some(error);
    }

    /// `error`, taken in the place of a delivery its door refused, took no
    /// transition: never on a `no_std` build, whose door refuses nothing. The
    /// printed body's.
    #[doc(hidden)]
    #[cfg(not(feature = "std"))]
    pub fn unhandled(&mut self, _error: E) {}

    /// The selection took the `index`-th transition written in `source`: the
    /// observer, if one is set, is told. Without the `transition-observer`
    /// feature it is nothing. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn observe(&mut self, source: S, index: u32) {
        #[cfg(feature = "transition-observer")]
        if let Some(observer) = self.transition_observer.as_mut() {
            observer(crate::transition_observer::TransitionTaken { source, index });
        }
        #[cfg(not(feature = "transition-observer"))]
        let _ = (source, index);
    }
}

/// What the run of a machine whose document keeps no time keeps of it:
/// nothing. Its document arms no delayed send, cancels none and samples no
/// turn, so its run reads no clock and holds no queue, and is no larger for
/// the time a document of the same class may keep (docs/adr/0168, stage 2).
#[derive(Debug, Clone, Copy, Default)]
pub struct Untimed;

/// What a [`CompiledRun`] keeps of time: [`Untimed`] or [`CompiledClock`],
/// the only two types that implement it. The printed body's.
#[doc(hidden)]
pub trait RunClock: sealed::Sealed {
    /// What a run that has not started keeps, as a constant: a bare-metal
    /// program places a machine in a `static`.
    const NEW: Self;

    /// A run starts: nothing an earlier run armed waits for it.
    fn restart(&mut self);
}

/// The seal of [`RunClock`]: no type of another crate implements it.
mod sealed {
    /// Implemented by [`Untimed`](super::Untimed) and
    /// [`CompiledClock`](super::CompiledClock) alone.
    pub trait Sealed {}
}

impl sealed::Sealed for Untimed {}

impl RunClock for Untimed {
    const NEW: Self = Untimed;

    #[inline]
    fn restart(&mut self) {}
}

/// What the run of a machine printed as its own transition body keeps of
/// time, when its document keeps any (docs/adr/0168, stage 2): the clock the
/// engine would read, the reading latched while a turn is open, the
/// delayed-send queue, and whether a host has ticked the machine.
///
/// The turn is the engine's (docs/adr/0172, D2 and D3): one reading of the
/// clock when a host call opens it, against which every deadline of the turn
/// is judged and from which every delay it arms is measured, and the policy's
/// sample taken from that reading. The queue is the policy's
/// [`Scheduler`](StatePolicy::Scheduler), so it is the type and the capacity
/// `Engine` over the same policy keeps, and an entry is armed, cancelled and
/// taken by the queue's own operations.
pub struct CompiledClock<P: StatePolicy> {
    /// Where the machine reads "now" from, as `EngineState::clock` answers.
    clock: SceClock,
    /// The reading the open turn latched, or `None` between turns.
    turn_now: Option<SchedTimePoint>,
    /// The delayed sends waiting for their deadline.
    scheduler: P::Scheduler,
    /// Whether the host has ticked the machine, as `EngineCore` keeps it.
    tick_has_run: bool,
    /// Steps the host asked for before any tick, as `EngineCore` counts them.
    unattended_scheduler_steps: u32,
}

impl<P: StatePolicy> sealed::Sealed for CompiledClock<P> {}

impl<P: StatePolicy> RunClock for CompiledClock<P> {
    const NEW: Self = Self {
        clock: SceClock::START,
        turn_now: None,
        scheduler: <P::Scheduler as SchedulerOps>::EMPTY,
        tick_has_run: false,
        unattended_scheduler_steps: 0,
    };

    /// `Engine::initialize` empties the delayed-send queue: what an ended run
    /// left is that run's own (docs/adr/0132).
    #[inline]
    fn restart(&mut self) {
        self.scheduler = <P::Scheduler as SchedulerOps>::EMPTY;
    }
}

impl<P: StatePolicy> CompiledClock<P> {
    /// What the machine's HAL answers for [`SceClock::Hal`].
    const HAL_NOW: fn() -> SchedTimePoint = <P::Hal as Hal>::now_ticks_ms;

    /// What time it is for the turn the machine is in: the latched reading
    /// inside one, a live reading between them, as the engine answers.
    #[inline]
    fn now(&self) -> SchedTimePoint {
        self.clock.now_in_turn(self.turn_now, Self::HAL_NOW)
    }

    /// Open a turn: take the one reading of the clock everything inside it
    /// uses, latch it, and answer it, for the policy's sample
    /// (`StatePolicy::open_turn`). Each entry point of the printed body opens
    /// one turn and calls no other entry point, so no turn is open when it is
    /// called. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn open_turn(&mut self) -> SchedTimePoint {
        let now = self.clock.read(Self::HAL_NOW);
        self.turn_now = Some(now);
        now
    }

    /// Close the turn [`open_turn`](Self::open_turn) opened. A build with
    /// debug assertions holds the most entries the queue has held to the
    /// capacity the generator proved, as `Engine` holds it as each turn closes
    /// (docs/adr/0132). The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn close_turn(&mut self) {
        #[cfg(debug_assertions)]
        if let Some(bound) = P::SCHEDULER_BOUND {
            let held = self.scheduler.high_water();
            assert!(
                held <= bound,
                "the delayed-send queue held {held} entries at once, more than the capacity the \
                 generator proved for this document ({bound}): the analysis undercounts \
                 (docs/adr/0132)"
            );
        }
        self.turn_now = None;
    }

    /// The host asked the running machine to take an event: counted, and said
    /// once, while no tick has run on a machine whose delayed events only a
    /// tick delivers, as `Engine::step` counts it
    /// ([`unattended_scheduler_steps`](CompiledRun::unattended_scheduler_steps)).
    /// The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn note_step(&mut self) {
        if !P::NEEDS_EVENT_SCHEDULER || self.tick_has_run {
            return;
        }
        self.unattended_scheduler_steps = self.unattended_scheduler_steps.saturating_add(1);
        if self.unattended_scheduler_steps == 1 {
            crate::sce_log_error!(
                "process_event: this machine has delayed sends and no tick() has run; \
                 delayed events will never fire: drive it with tick()"
            );
        }
    }

    /// A host ticked the machine: it owns a clock, whatever the run's
    /// lifecycle says, and the count of unattended steps stops. The printed
    /// body's.
    #[doc(hidden)]
    #[inline]
    pub fn note_tick(&mut self) {
        self.tick_has_run = true;
    }

    /// The next delayed event the open turn delivers, taken off the queue: the
    /// one due first at the turn's reading, entries due in the same millisecond
    /// in the order they were armed, or `None` when none is due. One at a time,
    /// so the transitions one takes may cancel a later one before it is taken,
    /// as `Engine::tick` takes them.
    ///
    /// `due_now` counts the entries taken that came due AT the reading, which
    /// a handler can arm during the turn that takes them; at the engine's
    /// budget of external events for one call no more are taken, so a re-arm
    /// with no delay cannot hold the turn open (ARCHITECTURE.md "External-Event
    /// Budget", rule 5). The turn's reading is latched, so every entry this
    /// turn takes is judged against one instant. The printed body's.
    #[doc(hidden)]
    pub fn pop_due(&mut self, due_now: &mut u32) -> Option<P::Event> {
        let now = self.now();
        if let Some((due, _)) = self.scheduler.next_ready_at_with_event(now) {
            if due == now {
                if *due_now >= MAX_EXTERNAL_EVENTS_PER_CALL {
                    return None;
                }
                *due_now += 1;
            }
        }
        #[cfg(feature = "std")]
        let popped = match self.scheduler.pop_ready_act_at(now)? {
            ScheduledAct::Raise { event, .. } => event,
            _ => unreachable!(
                "a machine printed as its own transition body arms only its own events \
                 (CompiledClock::schedule_event_as)"
            ),
        };
        #[cfg(not(feature = "std"))]
        let popped = self.scheduler.pop_ready_event_at(now)?;
        Some(P::event_of(popped))
    }

    /// Arm `event` to come due `delay` after the turn's reading, under
    /// `send_id`, as `EngineState::schedule_event_as` arms the same send: the
    /// call a printed `<send>` to the machine itself makes, with the arguments
    /// the action template hands the engine. The printed body's.
    #[doc(hidden)]
    pub fn schedule_event_as(
        &mut self,
        event: P::Event,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        let ready_at = self.now().saturating_add(delay.as_millis() as u64);
        self.scheduler.schedule_event_as(
            P::event_id(event),
            ready_at,
            send_id,
            event_data,
            sender,
            "",
        );
    }

    /// Drop every waiting send armed under `send_id`, as
    /// `EngineState::cancel_event` drops it; whether one was. The call a
    /// printed `<cancel>` makes. The printed body's.
    #[doc(hidden)]
    pub fn cancel_event(&mut self, send_id: &str) -> bool {
        self.scheduler.cancel_event(send_id)
    }
}

impl<S, E, P: StatePolicy> CompiledRun<S, E, CompiledClock<P>> {
    /// Where this machine reads "now" from, as
    /// [`EngineState::clock`](crate::EngineState::clock) answers.
    pub fn clock(&self) -> SceClock {
        self.time.clock
    }

    /// Install the clock this machine measures its delays and reads its
    /// turn's instant against, as
    /// [`EngineState::set_clock`](crate::EngineState::set_clock) installs it.
    ///
    /// # Panics
    ///
    /// If the run has started: its entry may have armed a delay against the
    /// clock it had, and deadlines read from two clocks do not compare.
    pub fn set_clock(&mut self, clock: SceClock) {
        assert!(
            !self.running,
            "set_clock must be called before initialize(): this machine has already armed its \
             entry configuration against the previous clock, and deadlines from two clocks do \
             not compare"
        );
        self.time.clock = clock;
    }

    /// This machine's reading of its clock, in milliseconds since that clock's
    /// origin: the turn's latched instant inside a turn, a live reading
    /// between turns, as [`EngineState::now_ms`](crate::EngineState::now_ms)
    /// answers.
    pub fn now_ms(&self) -> u64 {
        self.time.now()
    }

    /// The instant the earliest delayed send waiting in this machine's queue
    /// comes due, whether or not it is due yet; `None` when nothing waits, as
    /// [`EngineState::next_ready_at`](crate::EngineState::next_ready_at)
    /// answers.
    pub fn next_ready_at(&self) -> Option<SchedTimePoint> {
        self.time.scheduler.next_ready_at()
    }

    /// How long until the earliest delayed send comes due, `Some(0)` when one
    /// is due already and `None` when nothing waits, as
    /// `Engine::time_until_next_scheduled_ms` answers for a machine that
    /// invokes nothing.
    pub fn time_until_next_scheduled_ms(&self) -> Option<u64> {
        self.next_ready_at()
            .map(|next| next.saturating_sub(self.now_ms()))
    }

    /// How many events the host told the running machine before it ticked it,
    /// on a machine whose delayed events only a tick delivers, as
    /// [`EngineState::unattended_scheduler_steps`](crate::EngineState::unattended_scheduler_steps)
    /// counts them.
    pub fn unattended_scheduler_steps(&self) -> u32 {
        self.time.unattended_scheduler_steps
    }

    /// The most delayed events the queue has held at once since it was built
    /// empty, as `EngineState::scheduled_high_water` answers (docs/adr/0132).
    /// Kept only by a build with debug assertions.
    #[cfg(debug_assertions)]
    pub fn scheduled_high_water(&self) -> usize {
        self.time.scheduler.high_water()
    }

    /// What the run keeps of time, for the printed body's content to arm and
    /// cancel delayed sends on and its turns to open and close. The printed
    /// body's.
    #[doc(hidden)]
    #[inline]
    pub fn clock_mut(&mut self) -> &mut CompiledClock<P> {
        &mut self.time
    }

    /// Move a host-owned clock forward by `ms`, the first half of
    /// `advance_time_ms`, whose tick the printed body runs. The printed
    /// body's.
    ///
    /// # Panics
    ///
    /// If the clock is not [`SceClock::Manual`], as `Engine::advance_time_ms`
    /// panics: the caller believes it owns time and it does not.
    #[doc(hidden)]
    pub fn advance_clock(&mut self, ms: u64) {
        let SceClock::Manual(now) = self.time.clock else {
            panic!(
                "advance_time_ms needs SceClock::Manual; this machine has a clock whose time the \
                 host does not own. Call set_clock(SceClock::Manual(0)) before initialize(), or \
                 drive this machine with tick() and time_until_next_scheduled_ms()"
            );
        };
        self.time.clock = SceClock::Manual(now.saturating_add(ms));
    }
}

/// What the door of a delivery made of it, for a machine printed as its own
/// transition body: the event its body takes and the data its guards read, as
/// `Engine` binds them (docs/adr/0086, section 4.2; docs/adr/0124, D2). The
/// printed body's.
#[doc(hidden)]
pub enum Door<'d, P: StatePolicy> {
    /// The event is taken, with the data its readers read: the data its host
    /// lent, or the payload the door read for it.
    Delivered(CurrentEventData<'d, P>),
    /// It is refused whole, and the document's `error.execution` is taken in
    /// its place, with the data that error carries: the engine's own error,
    /// counted as unhandled where no transition takes it. Only a `std` build
    /// refuses.
    InPlace(P::Event, CurrentEventData<'d, P>),
    /// It is refused whole, and the document declares no `error.execution`:
    /// nothing is taken, and the delivery is counted as discarded. Only a
    /// `std` build refuses.
    Refused,
}

/// The door of `event`, told a running machine printed as its own transition
/// body with `lent`, the data its host lent for the call, or with none: the
/// door `Engine` holds the same delivery to, one function for both forms, so
/// they answer it alike. A delivery that carries no data is read from the wire
/// `Engine::process_event` queues it with, which is empty. The printed body's.
#[doc(hidden)]
#[cfg(feature = "std")]
#[inline]
pub fn door<'d, P: StatePolicy>(event: P::Event, lent: Option<P::EventData<'d>>) -> Door<'d, P> {
    use crate::door::Admission;
    let mut payload = P::Payload::default();
    match crate::door::admit::<P>(event, lent, "", &mut payload) {
        Admission::Admitted => Door::Delivered(match lent {
            Some(event_data) => CurrentEventData::Lent(event_data),
            None => CurrentEventData::Queued(payload),
        }),
        Admission::Replaced { error, refusal } => Door::InPlace(
            error,
            CurrentEventData::Queued(crate::door::in_place::<P>(error, &refusal).payload),
        ),
        Admission::Refused => Door::Refused,
    }
}

/// The door of `event`, told a running machine printed as its own transition
/// body with `lent`, the data its host lent for the call, or with none, on a
/// `no_std` build: the door `Engine` holds the same delivery to, which lifts
/// no wire and refuses nothing, so lent data the policy does not admit is taken
/// as none. The printed body's.
#[doc(hidden)]
#[cfg(not(feature = "std"))]
#[inline]
pub fn door<'d, P: StatePolicy>(_event: P::Event, lent: Option<P::EventData<'d>>) -> Door<'d, P> {
    Door::Delivered(match crate::door::admitted_lent::<P>(lent) {
        Some(event_data) => CurrentEventData::Lent(event_data),
        None => CurrentEventData::Queued(P::Payload::default()),
    })
}
