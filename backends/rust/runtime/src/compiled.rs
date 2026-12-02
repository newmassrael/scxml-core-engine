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
//! A document that takes eventless transitions or raises events for itself
//! completes Appendix D's macrostep after each microstep (docs/adr/0168,
//! stage 2): the printed body takes the eventless transitions enabled, then
//! the internal queue's events, until neither is left, and the run holds a
//! [`CompiledQueue`], the internal queue of the policy's own type and the
//! macrostep's budget the engine keeps. Every other document's run holds
//! [`Unqueued`], which is of no size.
//!
//! A document a `<final>` of which carries `<donedata>` evaluates it as the
//! `<final>` is entered (docs/adr/0168, stage 2, step 4): a `<final>` below a
//! state hands it to the `done.state` event it raises on the internal queue,
//! and a child of the `<scxml>` element keeps it as the run's done data, in
//! the slot of the policy's own type the engine keeps it in, which the run
//! answers by the engine's name.
//!
//! The generated machine derefs to a [`CompiledRun`], as an `Engine` derefs
//! to its [`EngineState`], so a host reads both by the same names. The methods
//! marked hidden are the printed body's own and are not a host's to call.
//!
//! [`EngineState`]: crate::EngineState

use core::time::Duration;

use crate::clock::SceClock;
use crate::donedata_storage::{DoneDataStorage, NoDoneData};
#[cfg(feature = "std")]
use crate::engine::ScheduledAct;
use crate::engine::{
    EngineState, SchedTimePoint, MAX_EXTERNAL_EVENTS_PER_CALL, MAX_MACROSTEP_MICROSTEPS,
};
use crate::event::EventWithMetadata;
use crate::hal::Hal;
use crate::helpers::event_queue::EventQueueStorage;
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
    /// An event the machine raised for itself, taken off its internal queue:
    /// counted as nothing, as the engine counts an internal event no
    /// transition takes (docs/adr/0168, stage 2).
    Internal,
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
/// part of [`EngineState`] such a machine has, read by the
/// same names.
///
/// `S` and `E` are the machine's own state and event types. `T` is what the
/// run keeps of time: [`Untimed`], of no size, for a document that arms no
/// delayed send and samples no turn, and [`CompiledClock`] for one that does.
/// `Q` is what it keeps of the macrostep: [`Unqueued`], of no size, for a
/// document of the reactive class (docs/adr/0148), and [`CompiledQueue`] for
/// one that takes eventless transitions or raises events for itself. `D` is
/// where it keeps the done data of a top-level `<final>`: the policy's
/// [`DoneData`](StatePolicy::DoneData), [`NoDoneData`], of no size, for a
/// document none of whose top-level `<final>`s carries `<donedata>`.
pub struct CompiledRun<S, E, T = Untimed, Q = Unqueued, D = NoDoneData> {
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
    /// What the run keeps of the macrostep.
    macrostep: Q,
    /// The payload of the `<donedata>` of the top-level `<final>` the run
    /// entered last, as `EngineState` keeps it.
    donedata_at_final: D,
}

impl<S: Copy, E: Copy, T: RunClock, Q: RunQueue, D: DoneDataStorage> CompiledRun<S, E, T, Q, D> {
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
            macrostep: Q::NEW,
            donedata_at_final: D::EMPTY,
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

    /// The payload of the `<donedata>` of the top-level `<final>` the run
    /// entered last, or the empty string when none was kept, as
    /// [`EngineState::donedata_at_final`] answers: what a host reads of a run
    /// that ended, and what a parent lifts onto `done.invoke.<id>`. A start
    /// keeps it, as `Engine::initialize` keeps it.
    ///
    /// [`EngineState::donedata_at_final`]: crate::EngineState::donedata_at_final
    pub fn donedata_at_final(&self) -> &str {
        self.donedata_at_final.read()
    }

    /// Keep `data`, the payload of the `<donedata>` of the top-level `<final>`
    /// being entered, as [`EngineState::stash_donedata_at_final`] keeps it: the
    /// call the entry of such a `<final>` makes, whose content is handed the
    /// run as the engine it calls. The printed body's.
    ///
    /// [`EngineState::stash_donedata_at_final`]: crate::EngineState::stash_donedata_at_final
    #[doc(hidden)]
    pub fn stash_donedata_at_final(&mut self, data: crate::SceString) {
        self.donedata_at_final.stash(data);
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
    /// run armed or raised waits for it, as `Engine::initialize` empties the
    /// delayed-send queue (docs/adr/0132) and the internal queue; the
    /// macrostep the start begins has its whole budget. The printed body's.
    #[doc(hidden)]
    pub fn start(&mut self) {
        self.running = true;
        self.ended_in = None;
        self.time.restart();
        self.macrostep.restart();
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
            Untaken::Internal => {}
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

/// The seal of [`RunClock`] and [`RunQueue`]: no type of another crate
/// implements either.
mod sealed {
    /// Implemented by [`Untimed`](super::Untimed),
    /// [`CompiledClock`](super::CompiledClock), [`Unqueued`](super::Unqueued)
    /// and [`CompiledQueue`](super::CompiledQueue) alone.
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

impl<S, E, P: StatePolicy, Q, D> CompiledRun<S, E, CompiledClock<P>, Q, D> {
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

    /// What the run keeps of time, for the printed body's turns to open and
    /// close and its ticks to take what came due. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn clock_mut(&mut self) -> &mut CompiledClock<P> {
        &mut self.time
    }

    /// Arm `event` as [`CompiledClock::schedule_event_as`] arms it: the call a
    /// printed `<send>` to the machine itself after a delay makes, whose
    /// content is handed the run as the engine it calls. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn schedule_event_as(
        &mut self,
        event: P::Event,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        self.time
            .schedule_event_as(event, delay, send_id, event_data, sender);
    }

    /// Drop every waiting send armed under `send_id`, as
    /// [`CompiledClock::cancel_event`] drops it; whether one was. The call a
    /// printed `<cancel>` makes. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn cancel_event(&mut self, send_id: &str) -> bool {
        self.time.cancel_event(send_id)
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

/// What the run of a machine whose document completes no macrostep keeps of
/// one: nothing. Its document is of the reactive class (docs/adr/0148): it
/// takes no eventless transition and raises nothing for itself, so each
/// external event is one microstep, and its run holds no internal queue and no
/// budget, and is no larger for the macrostep a document of the same form may
/// complete (docs/adr/0168, stage 2).
#[derive(Debug, Clone, Copy, Default)]
pub struct Unqueued;

/// What a [`CompiledRun`] keeps of Appendix D's macrostep: [`Unqueued`] or
/// [`CompiledQueue`], the only two types that implement it. The printed body's.
#[doc(hidden)]
pub trait RunQueue: sealed::Sealed {
    /// What a run that has not started keeps, as a constant: a bare-metal
    /// program places a machine in a `static`.
    const NEW: Self;

    /// A run starts: nothing an earlier run raised waits for it, and the
    /// macrostep its start begins has its whole budget.
    fn restart(&mut self);
}

impl sealed::Sealed for Unqueued {}

impl RunQueue for Unqueued {
    const NEW: Self = Unqueued;

    #[inline]
    fn restart(&mut self) {}
}

/// What the run of a machine printed as its own transition body keeps of
/// Appendix D's macrostep, when its document completes one (docs/adr/0168,
/// stage 2): the internal queue, and the macrostep's budget of microsteps.
///
/// The queue is the policy's [`InternalQueue`](StatePolicy::InternalQueue),
/// so it is the type and the depth `Engine` over the same policy keeps, the
/// depth the generator proved from the document (docs/adr/0076), and an event
/// is put on it by the function `Engine::raise` puts one by. The budget is
/// the engine's, as its main loop keeps it: one count of the microsteps the
/// eventless and the internal branch of the macrostep took, cleared where a
/// macrostep begins, which is where an external event is taken, and a
/// macrostep stopped at it stays stopped until then. Both are emptied when a
/// run starts, as `Engine::initialize` empties both: what an ended run left
/// is that run's own. The counts of macrosteps stopped at the budget are kept
/// over the machine's life, as the engine keeps them.
pub struct CompiledQueue<P: StatePolicy> {
    /// The events the machine raised for itself and has not taken yet.
    queue: P::InternalQueue,
    /// The microsteps the macrostep now running took, against
    /// `MAX_MACROSTEP_MICROSTEPS`.
    microsteps_taken: usize,
    /// Whether the macrostep now running was stopped at that budget.
    truncated: bool,
    /// The macrosteps stopped at the budget.
    #[cfg(feature = "macrostep-diagnostics")]
    truncated_macrosteps: u32,
    /// The state the machine stood in when one was last stopped.
    #[cfg(feature = "macrostep-diagnostics")]
    last_truncated_macrostep_state: Option<P::State>,
}

impl<P: StatePolicy> sealed::Sealed for CompiledQueue<P> {}

impl<P: StatePolicy> RunQueue for CompiledQueue<P> {
    const NEW: Self = Self {
        queue: <P::InternalQueue as EventQueueStorage<P::Payload>>::EMPTY,
        microsteps_taken: 0,
        truncated: false,
        #[cfg(feature = "macrostep-diagnostics")]
        truncated_macrosteps: 0,
        #[cfg(feature = "macrostep-diagnostics")]
        last_truncated_macrostep_state: None,
    };

    /// `Engine::initialize` empties the internal queue and clears the
    /// budget: what an ended run raised is that run's own, as its delayed
    /// sends are (docs/adr/0132). The counts of macrosteps stopped are the
    /// machine's over its life, and are kept.
    #[inline]
    fn restart(&mut self) {
        self.queue = <P::InternalQueue as EventQueueStorage<P::Payload>>::EMPTY;
        self.microsteps_taken = 0;
        self.truncated = false;
    }
}

impl<S: Copy, E: Copy, T, P, D> CompiledRun<S, E, T, CompiledQueue<P>, D>
where
    P: StatePolicy<State = S, Event = E>,
{
    /// Whether the macrostep the last host call drove was stopped at the
    /// microstep ceiling rather than reaching a stable configuration, as
    /// [`EngineState::last_macrostep_truncated`] answers.
    pub fn last_macrostep_truncated(&self) -> bool {
        self.macrostep.truncated
    }

    /// How many macrosteps were stopped at the microstep ceiling, as
    /// [`EngineState::truncated_macrosteps`] counts them.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn truncated_macrosteps(&self) -> u32 {
        self.macrostep.truncated_macrosteps
    }

    /// The state the machine stood in when it last stopped a macrostep at the
    /// ceiling, or `None` while none was, as
    /// [`EngineState::last_truncated_macrostep_state`] answers.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn last_truncated_macrostep_state(&self) -> Option<S> {
        self.macrostep.last_truncated_macrostep_state
    }

    /// Put `event`, which the machine raises for itself, on its
    /// internal queue, by the function [`EngineState::raise`] queues it by: the
    /// call a printed `<raise>` and a printed `<send>` to `#_internal` make,
    /// whose content is handed the run as the engine it calls. The engine's
    /// refusal of an error raised by a failing error handler has nothing to
    /// refuse here: the document of a compiled machine raises no error event.
    /// The printed body's.
    #[doc(hidden)]
    pub fn raise(&mut self, event: EventWithMetadata<E, P::Payload>) {
        EngineState::<P>::enqueue_internal(&mut self.macrostep.queue, event);
    }

    /// [`raise_with`](Self::raise_with) with nothing to fill: the call a
    /// printed `<raise>` makes, as [`EngineState::raise_event`] is the
    /// engine's. The printed body's.
    #[doc(hidden)]
    pub fn raise_event(&mut self, event: E) {
        self.raise_with(event, |_| {});
    }

    /// Put `event` on the internal queue with the metadata `fill` writes,
    /// the event built in this call's frame and out of line in a build with
    /// debug assertions, as [`EngineState::raise_with`] builds it, so the
    /// printed content that raises holds none (docs/adr/0175, D8): the call a
    /// printed `<send>` to `#_internal` makes. The printed body's.
    #[doc(hidden)]
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_with(
        &mut self,
        event: E,
        fill: impl FnOnce(&mut EventWithMetadata<E, P::Payload>),
    ) {
        let mut raised = EventWithMetadata::new(event);
        fill(&mut raised);
        self.raise(raised);
    }

    /// Whether the macrostep now running was stopped at the budget: the inner
    /// loop takes nothing more until an external event begins the next one.
    /// The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn macrostep_stopped(&self) -> bool {
        self.macrostep.truncated
    }

    /// With the macrostep's budget of `MAX_MACROSTEP_MICROSTEPS` spent, stop
    /// it, say so, and answer `true`: the microstep the inner loop was about
    /// to take is refused, as `Engine` refuses it, from either branch. The
    /// printed body's.
    #[doc(hidden)]
    pub fn refuse_spent_macrostep(&mut self) -> bool {
        if self.macrostep.microsteps_taken < MAX_MACROSTEP_MICROSTEPS {
            return false;
        }
        self.macrostep.truncated = true;
        #[cfg(feature = "macrostep-diagnostics")]
        {
            self.macrostep.truncated_macrosteps =
                self.macrostep.truncated_macrosteps.saturating_add(1);
            self.macrostep.last_truncated_macrostep_state = Some(self.current);
            crate::sce_log_error!(
                "CompiledRun: macrostep still going after {} microsteps; stopped",
                MAX_MACROSTEP_MICROSTEPS
            );
        }
        true
    }

    /// The selection took a transition: one microstep of the macrostep's
    /// budget is spent. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn count_microstep(&mut self) {
        self.macrostep.microsteps_taken += 1;
    }

    /// An external event was taken, which begins a macrostep: its budget is
    /// whole again and nothing of it is stopped, as `Engine` clears both where
    /// it takes an external event. Called once that event's microstep is
    /// taken, which reads neither. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn begin_macrostep(&mut self) {
        self.macrostep.microsteps_taken = 0;
        self.macrostep.truncated = false;
    }

    /// The next event the inner loop of Appendix D's main event loop takes off
    /// the internal queue, or `None` when the queue is empty or the macrostep's
    /// budget is spent, which stops the macrostep and leaves the event queued
    /// for the next one ([`refuse_spent_macrostep`](Self::refuse_spent_macrostep)).
    /// What it carries is taken off with it. The printed body's.
    #[doc(hidden)]
    pub fn take_internal(&mut self) -> Option<E> {
        if !self.macrostep.queue.has_events() || self.refuse_spent_macrostep() {
            return None;
        }
        let queued = self.macrostep.queue.events().pop()?;
        if core::mem::size_of::<P::Payload>() != 0 {
            let _ = self.macrostep.queue.pop_carried();
        }
        Some(P::event_of(queued.event))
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
