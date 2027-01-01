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
//! of the policy's own type, and answers the engine's names for them. Where the
//! generator allocated each of the document's delayed sends a slot, the run
//! holds [`DueSlots`] in that queue's place, one instant for each slot
//! (docs/adr/0168, the amendment of 2026-12-17). Every other document's run
//! holds [`Untimed`], which is of no size.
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
//! A document that invokes (docs/adr/0168, stage 2, step 5) starts the
//! invocations of the states a macrostep entered once the macrostep is
//! complete, and takes the events its children send it and their
//! `done.invoke` events off an external queue, as the engine's main loop does:
//! the run holds a `CompiledInvokes` (a `std` build's: a `no_std` build
//! invokes nothing), that queue and the engine's count of the error chains it
//! cut off, and answers what the policy's invocations ask of the session that
//! invoked a child by the engine's names (`InvokingSession`). The children
//! themselves are the policy's, each hosted by an `Engine` of its own
//! document. Every other document's run holds [`Uninvoked`], which is of no
//! size.
//!
//! A document with a `<parallel>` or a `<history>` (docs/adr/0168, stage 3)
//! has a configuration of more than one path down the tree: the run holds it
//! as a [`Configured`] bit set of the document's states, one bit per state in
//! document order, and what each `<history>` recorded, a bit set each. The
//! printed selection asks each active atomic state's candidates, the run's
//! [`Enabled`] set removes the conflicting transitions by the relation the
//! generator computed, and the printed microstep exits, records, runs the
//! content and enters over the bit set, keeping it as the engine keeps its
//! configuration. Every other document's run holds [`Unconfigured`], which is
//! of no size.
//!
//! A machine at rest is put down as a small value and taken up again
//! (docs/adr/0252): what its run keeps beside the configuration is the storage
//! of one macrostep and the reports of a life, and a machine that is not at
//! rest says why ([`NotAtRest`]).
//!
//! The generated machine derefs to a [`CompiledRun`], as an `Engine` derefs
//! to its [`EngineState`], so a host reads both by the same names. The methods
//! marked hidden are the printed body's own and are not a host's to call.
//!
//! The types a run keeps are its policy's own, and none of them depends on the
//! host of the machine's `<sce:action>`s, so a machine whose policy holds
//! [`LentHost`] in place of its host is stored apart from any host and is lent
//! one by each call (docs/adr/0235).
//!
//! [`EngineState`]: crate::EngineState

use core::marker::PhantomData;
use core::time::Duration;

use crate::clock::SceClock;
use crate::donedata_storage::{DoneDataStorage, NoDoneData};
#[cfg(feature = "std")]
use crate::engine::ScheduledAct;
#[cfg(feature = "std")]
use crate::engine::MAX_ERROR_CASCADE_DEPTH;
use crate::engine::{
    EngineState, SchedTimePoint, MAX_EXTERNAL_EVENTS_PER_CALL, MAX_MACROSTEP_MICROSTEPS,
};
use crate::event::EventWithMetadata;
use crate::hal::Hal;
use crate::helpers::event_queue::EventQueueStorage;
#[cfg(feature = "std")]
use crate::helpers::invoke_processing::{InvokingSession, ParentEventQueue, SessionEvent};
use crate::helpers::send::delay_ticks_us;
use crate::helpers::tables::EventId;
use crate::policy::{CurrentEventData, StatePolicy};
use crate::scheduler_storage::sealed::SchedulerOps;

mod due_slots;
mod held;

pub use due_slots::DueSlots;
#[doc(hidden)]
pub use held::{case_at, number_of};
pub use held::{HeldReader, HeldWriter, NotAtRest};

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

/// The host slot of a machine printed as its own transition body whose host is
/// lent to each call (docs/adr/0235): the policy holds this, of no size, where
/// a machine that owns its host holds the host, and each call of the machine
/// is handed the host it reaches. The generator names such a machine
/// `<Machine>Run`, and its type names no host, so a host that keeps many
/// machines, each beside the parts its own host is made of, keeps them in a
/// type that names no host either, and lends each call a host borrowed from
/// those parts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LentHost;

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
/// document none of whose top-level `<final>`s carries `<donedata>`. `I` is
/// what it keeps of invocations: [`Uninvoked`], of no size, for a document
/// that invokes nothing, and `CompiledInvokes` for one that does. `C` is what
/// it keeps of the configuration: [`Unconfigured`], of no size, for a document
/// with no `<parallel>` and no `<history>`, whose configuration is its atomic
/// state and that state's ancestors, and [`Configured`] for one with either
/// (docs/adr/0168, stage 3).
pub struct CompiledRun<
    S,
    E,
    T = Untimed,
    Q = Unqueued,
    D = NoDoneData,
    I = Uninvoked,
    C = Unconfigured,
> {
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
    /// What the run keeps of the invocations it starts.
    invokes: I,
    /// What the run keeps of the configuration.
    configuration: C,
}

impl<
        S: Copy,
        E: Copy,
        T: RunClock,
        Q: RunQueue,
        D: DoneDataStorage,
        I: RunInvokes,
        C: RunConfiguration,
    > CompiledRun<S, E, T, Q, D, I, C>
{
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
            invokes: I::NEW,
            configuration: C::NEW,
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

    /// The data of an event as it is: a compiled machine has no host that keeps
    /// blobs, so it opens no door its references pass, as an engine whose host
    /// opened none ([`EngineState::blobs_sent`]).
    ///
    /// # Errors
    ///
    /// None.
    ///
    /// [`EngineState::blobs_sent`]: crate::EngineState::blobs_sent
    #[cfg(feature = "std")]
    #[doc(hidden)]
    pub fn blobs_sent(
        &self,
        _session: &str,
        _event: &str,
        _data: &str,
    ) -> Result<Option<String>, &'static str> {
        Ok(None)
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
    /// macrostep the start begins has its whole budget, and no error chain is
    /// under way; no state is active, and what each `<history>` recorded is
    /// kept, as `Engine::initialize` keeps it. The printed body's.
    #[doc(hidden)]
    pub fn start(&mut self) {
        self.running = true;
        self.ended_in = None;
        self.time.restart();
        self.macrostep.restart();
        self.invokes.restart();
        self.configuration.restart();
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

/// The seal of [`RunClock`], [`RunQueue`], [`RunInvokes`],
/// [`RunConfiguration`] and [`ConfigurationBits`]: no type of another crate
/// implements any of them.
mod sealed {
    /// Implemented by [`Untimed`](super::Untimed),
    /// [`CompiledClock`](super::CompiledClock), [`Unqueued`](super::Unqueued),
    /// [`CompiledQueue`](super::CompiledQueue), [`Uninvoked`](super::Uninvoked),
    /// `CompiledInvokes`, [`Unconfigured`](super::Unconfigured),
    /// [`Configured`](super::Configured) and the unsigned integers from `u8`
    /// to `u128` alone.
    pub trait Sealed {}

    /// What a [`CompiledClock`](super::CompiledClock) keeps the sends that
    /// wait in: the policy's own queue, or [`DueSlots`](super::DueSlots) where
    /// the generator allocated each send a slot. Nothing else implements it.
    pub trait WaitingSends {
        /// None waits, as a constant.
        const EMPTY: Self;

        /// When the earliest comes due, ready or not.
        fn next_due(&self) -> Option<super::SchedTimePoint>;

        /// The most that have waited at once.
        #[cfg(debug_assertions)]
        fn most_held(&self) -> usize;
    }
}

/// The policy's delayed-send queue.
impl<T: SchedulerOps> sealed::WaitingSends for T {
    const EMPTY: Self = <T as SchedulerOps>::EMPTY;

    #[inline]
    fn next_due(&self) -> Option<SchedTimePoint> {
        self.next_ready_at()
    }

    #[cfg(debug_assertions)]
    fn most_held(&self) -> usize {
        self.high_water()
    }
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
/// taken by the queue's own operations. A machine whose delayed sends the
/// generator allocated to slots keeps `W`, [`DueSlots`], in its place
/// (docs/adr/0168, the amendment of 2026-12-17), and links no queue.
pub struct CompiledClock<P: StatePolicy, W = <P as StatePolicy>::Scheduler> {
    /// Where the machine reads "now" from, as `EngineState::clock` answers.
    clock: SceClock,
    /// The reading the open turn latched, or `None` between turns.
    turn_now: Option<SchedTimePoint>,
    /// The delayed sends waiting for their deadline.
    waiting: W,
    /// Whether the host has ticked the machine, as `EngineCore` keeps it.
    tick_has_run: bool,
    /// Steps the host asked for before any tick, as `EngineCore` counts them.
    unattended_scheduler_steps: u32,
    /// The policy whose clock this is, which holds none of it.
    policy: PhantomData<fn() -> P>,
}

impl<P: StatePolicy, W> sealed::Sealed for CompiledClock<P, W> {}

impl<P: StatePolicy, W: sealed::WaitingSends> RunClock for CompiledClock<P, W> {
    const NEW: Self = Self {
        clock: SceClock::START,
        turn_now: None,
        waiting: W::EMPTY,
        tick_has_run: false,
        unattended_scheduler_steps: 0,
        policy: PhantomData,
    };

    /// `Engine::initialize` empties the delayed-send queue: what an ended run
    /// left is that run's own (docs/adr/0132).
    #[inline]
    fn restart(&mut self) {
        self.waiting = W::EMPTY;
    }
}

impl<P: StatePolicy, W: sealed::WaitingSends> CompiledClock<P, W> {
    /// What the machine's HAL answers for [`SceClock::Hal`].
    const HAL_NOW: fn() -> SchedTimePoint = <P::Hal as Hal>::now_ticks_us;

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
            let held = self.waiting.most_held();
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
            crate::log_seam::log_event!(COMPILED_UNATTENDED_STEP);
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

    /// The turn's reading, against which a send that comes due first at `due`
    /// is judged due, or `None` when the engine's budget of events due at the
    /// reading itself is spent: `due_now` counts the entries taken that came due
    /// AT the reading, as `Engine::tick` counts them (ARCHITECTURE.md
    /// "External-Event Budget", rule 5).
    #[inline]
    fn within_budget(
        now: SchedTimePoint,
        due: Option<SchedTimePoint>,
        due_now: &mut u32,
    ) -> Option<SchedTimePoint> {
        if due == Some(now) {
            if *due_now >= MAX_EXTERNAL_EVENTS_PER_CALL {
                return None;
            }
            *due_now += 1;
        }
        Some(now)
    }
}

impl<P: StatePolicy, const N: usize> CompiledClock<P, DueSlots<N>> {
    /// Arm `slot` to come due `delay_us` microseconds after the turn's
    /// reading: the call a printed `<send>` to the machine itself makes where
    /// the generator allocated it a slot. The printed body's.
    #[doc(hidden)]
    pub fn arm_slot(&mut self, slot: usize, delay_us: u64) {
        let due = self.now().saturating_add(delay_us);
        self.waiting.arm(slot, due);
    }

    /// Empty `slot`, whether or not it waits: the call a printed `<cancel>`
    /// makes for each slot its id can have armed. The printed body's.
    #[doc(hidden)]
    pub fn cancel_slot(&mut self, slot: usize) {
        self.waiting.cancel(slot);
    }

    /// The next slot the open turn delivers, emptied: the one due first at the
    /// turn's reading, those due in the same microsecond in the order they were
    /// armed, or `None` when none is due; one at a time and within the engine's
    /// budget, as [`pop_due`](CompiledClock::pop_due) takes the events of a
    /// queue. The printed body's.
    #[doc(hidden)]
    pub fn take_due_slot(&mut self, due_now: &mut u32) -> Option<usize> {
        let (due, slot) = self.waiting.earliest()?;
        let now = Self::within_budget(self.now(), Some(due), due_now)?;
        if due > now {
            return None;
        }
        self.waiting.cancel(slot);
        Some(slot)
    }
}

impl<P: StatePolicy> CompiledClock<P> {
    /// The next delayed event the open turn delivers, taken off the queue: the
    /// one due first at the turn's reading, entries due in the same microsecond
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
        let now = self.due_reading(due_now)?;
        #[cfg(feature = "std")]
        let popped = match self.waiting.pop_ready_act_at(now)? {
            ScheduledAct::Raise { event, .. } => event,
            _ => unreachable!(
                "a machine printed as its own transition body arms only its own events \
                 (CompiledClock::schedule_event_as)"
            ),
        };
        #[cfg(not(feature = "std"))]
        let popped = {
            let (popped, internal) = self.waiting.pop_ready_event_at(now)?;
            debug_assert!(
                !internal,
                "a machine printed as its own transition body arms only its own external events \
                 (CompiledClock::schedule_event_as)"
            );
            popped
        };
        Some(P::event_of(popped))
    }

    /// [`pop_due`](Self::pop_due), for a machine that takes its delayed
    /// events off an external queue (docs/adr/0168, stage 2, step 5): the event
    /// with the metadata `Engine::tick` queues it with, the send's id, its
    /// sender, the name it was sent under and its data, which an
    /// `autoforward` child is handed a copy of. The printed body's.
    #[doc(hidden)]
    #[cfg(feature = "std")]
    pub fn pop_due_arrival(
        &mut self,
        due_now: &mut u32,
    ) -> Option<EventWithMetadata<P::Event, P::Payload>> {
        let now = self.due_reading(due_now)?;
        match self.waiting.pop_ready_act_at(now)? {
            ScheduledAct::Raise {
                event,
                event_data,
                send_id,
                sender,
                name,
            } => Some(EngineState::<P>::delayed_arrival(
                event,
                &event_data,
                &send_id,
                &sender,
                name,
            )),
            _ => unreachable!(
                "a machine printed as its own transition body arms only its own events \
                 (CompiledClock::schedule_event_as)"
            ),
        }
    }

    /// The turn's reading, against which the next delayed event of the queue
    /// is judged due ([`within_budget`](Self::within_budget)).
    #[inline]
    fn due_reading(&mut self, due_now: &mut u32) -> Option<SchedTimePoint> {
        let now = self.now();
        let due = self.waiting.next_ready_at_with_event(now);
        Self::within_budget(now, due.map(|(due, _)| due), due_now)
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
        let ready_at = self.now().saturating_add(delay_ticks_us(delay));
        self.waiting.schedule_event_as(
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
        self.waiting.cancel_event(send_id)
    }
}

impl<S, E, P: StatePolicy, W: sealed::WaitingSends, Q, D, I, C>
    CompiledRun<S, E, CompiledClock<P, W>, Q, D, I, C>
{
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

    /// This machine's reading of its clock, in microseconds since that clock's
    /// origin: the turn's latched instant inside a turn, a live reading
    /// between turns, as [`EngineState::now_us`](crate::EngineState::now_us)
    /// answers.
    pub fn now_us(&self) -> u64 {
        self.time.now()
    }

    /// [`now_us`](Self::now_us) in whole milliseconds, as
    /// [`EngineState::now_ms`](crate::EngineState::now_ms) answers.
    pub fn now_ms(&self) -> u64 {
        self.time.now() / 1_000
    }

    /// The instant, in microseconds on the machine's clock, the earliest
    /// delayed send waiting in this machine's queue comes due, whether or not
    /// it is due yet; `None` when nothing waits, as
    /// [`EngineState::next_ready_at`](crate::EngineState::next_ready_at)
    /// answers.
    pub fn next_ready_at(&self) -> Option<SchedTimePoint> {
        self.time.waiting.next_due()
    }

    /// How long, in microseconds, until the earliest delayed send comes due,
    /// `Some(0)` when one is due already and `None` when nothing waits, as
    /// `Engine::time_until_next_scheduled_us` answers for a machine that
    /// invokes nothing.
    pub fn time_until_next_scheduled_us(&self) -> Option<u64> {
        self.next_ready_at()
            .map(|next| next.saturating_sub(self.now_us()))
    }

    /// [`time_until_next_scheduled_us`](Self::time_until_next_scheduled_us)
    /// in whole milliseconds, rounded up, as
    /// `Engine::time_until_next_scheduled_ms` answers.
    pub fn time_until_next_scheduled_ms(&self) -> Option<u64> {
        self.time_until_next_scheduled_us()
            .map(|us| us.div_ceil(1_000))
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
        self.time.waiting.most_held()
    }

    /// What the run keeps of time, for the printed body's turns to open and
    /// close and its ticks to take what came due. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn clock_mut(&mut self) -> &mut CompiledClock<P, W> {
        &mut self.time
    }

    /// Move a host-owned clock forward by `us` microseconds, the first half
    /// of `advance_time_us`, whose tick the printed body runs. The printed
    /// body's.
    ///
    /// # Panics
    ///
    /// If the clock is not [`SceClock::Manual`], as `Engine::advance_time_us`
    /// panics: the caller believes it owns time and it does not.
    #[doc(hidden)]
    pub fn advance_clock_us(&mut self, us: u64) {
        let SceClock::Manual(now) = self.time.clock else {
            panic!(
                "advance_time_us needs SceClock::Manual; this machine has a clock whose time the \
                 host does not own. Call set_clock(SceClock::Manual(0)) before initialize(), or \
                 drive this machine with tick() and time_until_next_scheduled_us()"
            );
        };
        self.time.clock = SceClock::Manual(now.saturating_add(us));
    }
}

impl<S, E, P: StatePolicy, const N: usize, Q, D, I, C>
    CompiledRun<S, E, CompiledClock<P, DueSlots<N>>, Q, D, I, C>
{
    /// Arm `slot` as [`CompiledClock::arm_slot`] arms it: the call a printed
    /// `<send>` to the machine itself after a delay makes, whose content is
    /// handed the run as the engine it calls. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn arm_slot(&mut self, slot: usize, delay_us: u64) {
        self.time.arm_slot(slot, delay_us);
    }

    /// Empty `slot` as [`CompiledClock::cancel_slot`] empties it: the call a
    /// printed `<cancel>` makes. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn cancel_slot(&mut self, slot: usize) {
        self.time.cancel_slot(slot);
    }
}

impl<S, E, P: StatePolicy, Q, D, I, C> CompiledRun<S, E, CompiledClock<P>, Q, D, I, C> {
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

    /// Whether the last macrostep was completed: it was not stopped at its
    /// budget, and nothing the machine raised waits (docs/adr/0252, D4).
    fn is_complete(&self) -> bool;
}

impl sealed::Sealed for Unqueued {}

impl RunQueue for Unqueued {
    const NEW: Self = Unqueued;

    #[inline]
    fn restart(&mut self) {}

    #[inline]
    fn is_complete(&self) -> bool {
        true
    }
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

    #[inline]
    fn is_complete(&self) -> bool {
        !self.truncated && !self.queue.has_events()
    }
}

impl<S: Copy, E: Copy, T, P, D, I: RunInvokes, C> CompiledRun<S, E, T, CompiledQueue<P>, D, I, C>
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
    /// whose content is handed the run as the engine it calls. An error event
    /// raised while an error is answered is refused once the chain is
    /// `MAX_ERROR_CASCADE_DEPTH` long, as the engine refuses it, by a run that
    /// answers errors: one of a document that invokes, whose sends to an
    /// invocation that is not running raise `error.communication`
    /// (docs/adr/0168, stage 2, step 5). Any other compiled machine's document
    /// raises no error event, and its run has nothing to refuse. The printed
    /// body's.
    #[doc(hidden)]
    pub fn raise(&mut self, event: EventWithMetadata<E, P::Payload>) {
        if I::ANSWERS_ERRORS {
            let id = P::event_id(event.event);
            if self.invokes.refuses_error(P::TABLES.is_error_event(id), id) {
                return;
            }
        }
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

    /// Raise `event`, an `error.*` event the processor raises, with the
    /// `reason` and the `detail` [`EventWithMetadata::platform_error`]
    /// records, the event built in this call's frame as
    /// [`EngineState::raise_platform_error`] builds it (docs/adr/0175, D8) and
    /// queued by [`raise`](Self::raise), which refuses it past the depth of an
    /// error cascade: the call printed content raises a platform error by. The
    /// printed body's.
    #[doc(hidden)]
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_platform_error(&mut self, event: E, reason: crate::ErrorReason, detail: &str) {
        self.raise(EventWithMetadata::platform_error(event, reason, detail));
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
            crate::log_seam::log_event!(
                COMPILED_MACROSTEP_TRUNCATED,
                U32(crate::log_seam::count(MAX_MACROSTEP_MICROSTEPS))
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

/// What the run of a machine whose document invokes nothing keeps of
/// invocations: nothing. It starts no child, so its run holds no external
/// queue for what children send and raises no error event for one, and is no
/// larger for the invocations a document of the same form may start
/// (docs/adr/0168, stage 2, step 5).
#[derive(Debug, Clone, Copy, Default)]
pub struct Uninvoked;

/// What a [`CompiledRun`] keeps of invocations: [`Uninvoked`] or, on a `std`
/// build, `CompiledInvokes`, the only two types that implement it. The
/// printed body's.
#[doc(hidden)]
pub trait RunInvokes: sealed::Sealed {
    /// What a run that has not started keeps, as a constant: a bare-metal
    /// program places a machine in a `static`.
    const NEW: Self;

    /// Whether the run answers error events its document raises: whether
    /// [`refuses_error`](Self::refuses_error) is asked at each raise. A
    /// constant, so a run that answers none has the question folded away.
    const ANSWERS_ERRORS: bool;

    /// A run starts: no error chain is under way.
    fn restart(&mut self);

    /// `event`, an error event when `is_error`, is about to be raised for the
    /// machine itself: whether it is refused, as `Engine::raise` refuses an
    /// error an error handler raises once the chain is
    /// `MAX_ERROR_CASCADE_DEPTH` long.
    fn refuses_error(&mut self, is_error: bool, event: EventId) -> bool;
}

impl sealed::Sealed for Uninvoked {}

impl RunInvokes for Uninvoked {
    const NEW: Self = Uninvoked;
    const ANSWERS_ERRORS: bool = false;

    #[inline]
    fn restart(&mut self) {}

    #[inline]
    fn refuses_error(&mut self, _is_error: bool, _event: EventId) -> bool {
        false
    }
}

/// What the run of a machine printed as its own transition body keeps of the
/// invocations its document starts (docs/adr/0168, stage 2, step 5): the
/// external queue the events its children send it and their `done.invoke`
/// events wait on, and the engine's account of the error events it answers.
///
/// The children are the policy's, each in a slot of its own, hosted by an
/// `Engine` of its document as the table form hosts it, so what a child does
/// is its engine's in both forms of its parent. A host hands the machine
/// events one call at a time, so the queue holds only what children sent and
/// what a call's budget of external events left (`Engine`'s
/// `MAX_EXTERNAL_EVENTS_PER_CALL`), each with the metadata the engine queues
/// it with. A start keeps the queue, as `Engine::initialize` keeps its
/// external queue, and clears the error chain under way; the counts of chains
/// cut off are kept over the machine's life, as the engine keeps them.
#[cfg(feature = "std")]
pub struct CompiledInvokes<P: StatePolicy> {
    /// The external events waiting to be taken, oldest first.
    external: std::collections::VecDeque<EventWithMetadata<P::Event, P::Payload>>,
    /// Whether the event being answered is an error event: one taken off the
    /// internal queue, or the `error.execution` a door took in a refused
    /// delivery's place.
    handling_error: bool,
    /// The errors raised while errors were answered, since the internal queue
    /// last emptied.
    cascade_depth: u32,
    /// The error events refused at the end of such a chain.
    cascade_events: u32,
    /// The error event refused last.
    last_cascade_event: Option<EventId>,
}

#[cfg(feature = "std")]
impl<P: StatePolicy> sealed::Sealed for CompiledInvokes<P> {}

#[cfg(feature = "std")]
impl<P: StatePolicy> RunInvokes for CompiledInvokes<P> {
    const NEW: Self = Self {
        external: std::collections::VecDeque::new(),
        handling_error: false,
        cascade_depth: 0,
        cascade_events: 0,
        last_cascade_event: None,
    };
    const ANSWERS_ERRORS: bool = true;

    /// `Engine::initialize` clears the error chain; it keeps the external
    /// queue and the counts.
    #[inline]
    fn restart(&mut self) {
        self.handling_error = false;
        self.cascade_depth = 0;
    }

    /// `Engine::raise`'s refusal, read on the same three facts: an error
    /// raised while an error is answered lengthens the chain, and one that
    /// makes it `MAX_ERROR_CASCADE_DEPTH` long is refused and counted.
    fn refuses_error(&mut self, is_error: bool, event: EventId) -> bool {
        if !(self.handling_error && is_error) {
            return false;
        }
        self.cascade_depth = self.cascade_depth.saturating_add(1);
        if self.cascade_depth < MAX_ERROR_CASCADE_DEPTH {
            return false;
        }
        self.cascade_events = self.cascade_events.saturating_add(1);
        self.last_cascade_event = Some(event);
        if self.cascade_events == 1 {
            crate::log_seam::log_event!(COMPILED_ERROR_CASCADE, U32(MAX_ERROR_CASCADE_DEPTH));
        }
        true
    }
}

/// The run of a machine whose document invokes: it keeps time (a child reads
/// its parent's clock and is ticked by it), completes macrosteps (a child
/// starts once one is complete) and keeps its invocations' external queue.
#[cfg(feature = "std")]
impl<S: Copy, E: Copy, P, D, C>
    CompiledRun<S, E, CompiledClock<P>, CompiledQueue<P>, D, CompiledInvokes<P>, C>
where
    P: StatePolicy<State = S, Event = E>,
    D: DoneDataStorage,
    C: RunConfiguration,
{
    /// How many error events the machine refused because an error handler
    /// kept raising errors, as [`EngineState::error_cascade_events`] counts
    /// them.
    pub fn error_cascade_events(&self) -> u32 {
        self.invokes.cascade_events
    }

    /// The most recent error event
    /// [`error_cascade_events`](Self::error_cascade_events) counted, as
    /// [`EngineState::last_error_cascade_event`] answers.
    pub fn last_error_cascade_event(&self) -> Option<E> {
        self.invokes.last_cascade_event.map(P::event_of)
    }

    /// Queue `event`, which its host told the machine with no data or with
    /// data lent for the call, behind what already waits, with the metadata
    /// `Engine::process_event` and `Engine::process_event_with` queue it
    /// with: no data on the wire and naming no party. The printed body's.
    #[doc(hidden)]
    pub fn queue_delivery(&mut self, event: E) {
        self.invokes
            .external
            .push_back(EngineState::<P>::external_arrived_as(event, "", ""));
    }

    /// Queue `event`, a delayed event that came due, with the metadata the
    /// send armed it with ([`CompiledClock::pop_due_arrival`]). The printed
    /// body's.
    #[doc(hidden)]
    pub fn queue_arrival(&mut self, event: EventWithMetadata<E, P::Payload>) {
        self.invokes.external.push_back(event);
    }

    /// How many external events wait to be taken. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn external_waiting(&self) -> usize {
        self.invokes.external.len()
    }

    /// The next external event Appendix D's main event loop takes, or `None`
    /// when none waits or `taken`, the external events this call took, has
    /// reached the engine's budget of one call, which leaves the rest waiting
    /// for the next (ARCHITECTURE.md "External-Event Budget"). The printed
    /// body's.
    #[doc(hidden)]
    pub fn take_external(&mut self, taken: &mut u32) -> Option<EventWithMetadata<E, P::Payload>> {
        if self.invokes.external.is_empty() || *taken >= MAX_EXTERNAL_EVENTS_PER_CALL {
            return None;
        }
        *taken += 1;
        self.invokes.external.pop_front()
    }

    /// The run ended or was stopped: every external event still waiting is
    /// counted as never looked at and dropped, as `Engine`'s main loop drops
    /// its external queue where the run ends. The printed body's.
    #[doc(hidden)]
    pub fn refuse_waiting(&mut self) {
        while let Some(waiting) = self.invokes.external.pop_front() {
            self.refuse(waiting.event);
        }
    }

    /// Whether an event waits on the internal queue: what the invocations
    /// started at a macrostep's end raised, which the main event loop takes
    /// before it looks at the external queue. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn has_internal(&self) -> bool {
        self.macrostep.queue.has_events()
    }

    /// The internal queue is empty where the macrostep ends: the error chain
    /// under way, refused or merely finished, is over, as `Engine` ends it
    /// there. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn end_error_chain(&mut self) {
        self.invokes.cascade_depth = 0;
    }

    /// `event` was taken off the internal queue, to be answered as `untaken`
    /// says where no transition takes it: an error event is answered by an
    /// error handler, whose errors lengthen the chain, and is counted as
    /// unhandled where nothing takes it, as `Engine` counts it. The printed
    /// body's.
    #[doc(hidden)]
    pub fn handle_internal(&mut self, event: E, untaken: Untaken) -> Untaken {
        let is_error = P::TABLES.is_error_event(P::event_id(event));
        self.invokes.handling_error = is_error;
        if is_error {
            Untaken::Unhandled
        } else {
            untaken
        }
    }

    /// The `error.execution` a door took in a refused external delivery's
    /// place is answered, by an error handler as one off the internal queue
    /// is. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn handle_in_place(&mut self) {
        self.invokes.handling_error = true;
    }

    /// The event [`handle_internal`](Self::handle_internal) or
    /// [`handle_in_place`](Self::handle_in_place) began answering is
    /// answered. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn end_internal(&mut self) {
        self.invokes.handling_error = false;
    }
}

/// The run of a machine whose document invokes answers what its policy's
/// invocations ask of the session that invoked a child by the engine's names
/// (docs/adr/0168, stage 2, step 5).
#[cfg(feature = "std")]
impl<S: Copy, E: Copy, P, D, C> InvokingSession
    for CompiledRun<S, E, CompiledClock<P>, CompiledQueue<P>, D, CompiledInvokes<P>, C>
where
    P: StatePolicy<State = S, Event = E>,
    D: DoneDataStorage,
{
    type Policy = P;

    /// An error an invocation raised, on the internal queue.
    fn raise(&mut self, event: SessionEvent<Self>) {
        CompiledRun::<S, E, CompiledClock<P>, CompiledQueue<P>, D, CompiledInvokes<P>, C>::raise(
            self, event,
        );
    }

    /// What a child sent `#_parent`, or its `done.invoke`, on the external
    /// queue, behind what waits there.
    fn raise_external_with_meta(&mut self, event: SessionEvent<Self>) {
        self.invokes.external.push_back(event);
    }

    /// An error an invocation raised, built and queued as the run's own.
    fn raise_platform_error(&mut self, event: E, reason: crate::ErrorReason, detail: &str) {
        CompiledRun::<S, E, CompiledClock<P>, CompiledQueue<P>, D, CompiledInvokes<P>, C>::raise_platform_error(
            self, event, reason, detail,
        );
    }

    /// The run's clock, which a child started now reads.
    fn clock(&self) -> SceClock {
        self.time.clock
    }

    /// A new buffer, as `EngineState::get_external_queue_handle` makes one.
    fn get_external_queue_handle(&self) -> ParentEventQueue {
        crate::helpers::invoke_processing::new_parent_event_queue()
    }

    /// A compiled machine holds no factory of its children's Mesh routers, so
    /// a child it starts is given none, as an engine whose host registered no
    /// factory gives none.
    fn start_child_mesh<Q: StatePolicy>(
        &mut self,
        _child: &mut crate::Engine<Q>,
        _invoke_id: &str,
        _document: &str,
    ) {
    }

    /// A compiled machine holds no host invokers, so a child it starts is
    /// handed none, as an engine whose host registered none hands an empty set.
    fn share_host_invokers_with<Q: StatePolicy>(&self, _child: &mut crate::Engine<Q>) {}

    /// A compiled machine has no inbox, so its tree has no directory for the
    /// child's to enter, as an engine whose host made no inbox opens none a
    /// host can reach.
    fn share_tree_inboxes_with<Q: StatePolicy>(&self, _child: &mut crate::Engine<Q>) {}
}

/// What the run of a machine printed as its own transition body keeps of its
/// configuration, when its document has no `<parallel>` and no `<history>`:
/// nothing apart from its state. Such a configuration is one atomic state and
/// that state's ancestors, which the run's state names (docs/adr/0168, stage
/// 2), and the run is no larger for the configuration a document of another
/// form keeps.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unconfigured;

/// What a [`CompiledRun`] keeps of the configuration: [`Unconfigured`] or
/// [`Configured`], the only two types that implement it. The printed body's.
#[doc(hidden)]
pub trait RunConfiguration: sealed::Sealed {
    /// What a run that has not started keeps, as a constant: a bare-metal
    /// program places a machine in a `static`.
    const NEW: Self;

    /// A run starts: no state is active, and what each `<history>` recorded
    /// is kept, as `Engine::initialize` keeps it.
    fn restart(&mut self);
}

impl sealed::Sealed for Unconfigured {}

impl RunConfiguration for Unconfigured {
    const NEW: Self = Unconfigured;

    #[inline]
    fn restart(&mut self) {}
}

/// A set of a document's states, one bit for each state at the position of its
/// `StateId`, in the smallest unsigned integer that holds a bit for every state
/// and every `<history>` of the document, which the generator chooses
/// (docs/adr/0168, stage 3). Implemented by `u8`, `u16`, `u32`, `u64` and
/// `u128` alone, so a document of more than 128 states or `<history>`
/// elements has no compiled form.
pub trait ConfigurationBits: Copy + Eq + sealed::Sealed {
    /// The empty set.
    const EMPTY: Self;

    /// Whether the set holds the state numbered `index`.
    fn has(self, index: u16) -> bool;
}

/// [`ConfigurationBits`] for each unsigned integer named.
macro_rules! configuration_bits {
    ($($bits:ty),*) => {$(
        impl sealed::Sealed for $bits {}

        impl ConfigurationBits for $bits {
            const EMPTY: Self = 0;

            #[inline]
            fn has(self, index: u16) -> bool {
                self.checked_shr(u32::from(index))
                    .is_some_and(|bits| bits & 1 != 0)
            }
        }
    )*};
}

configuration_bits!(u8, u16, u32, u64, u128);

/// The states of a document whose machine is printed with a configuration of
/// its own (docs/adr/0168, stage 3), as the machine names them: implemented by
/// the generated state type of such a document, so its run answers what the
/// engine answers of a configuration.
pub trait ConfiguredStates: Copy {
    /// The bit set one configuration of the document is held in.
    type Bits: ConfigurationBits;

    /// The state's `StateId`: the position of its bit.
    fn index(self) -> u16;

    /// Appendix D's isInFinalState of the state over `active`: for a
    /// compound state, whether one of its `<final>` children is in `active`;
    /// for a `<parallel>`, whether every one of its child states is in a final
    /// state, a child that is a `<parallel>` once all of its own are; never for
    /// any other state. The answer the engine gives over its configuration,
    /// computed by the generator as one test of bits for each state.
    fn is_in_final_state(self, active: Self::Bits) -> bool;
}

/// What the run of a machine printed as its own transition body keeps of the
/// configuration of a document with a `<parallel>` or a `<history>`
/// (docs/adr/0168, stage 3): the active states, as a bit set of `S`'s, and for
/// each of the document's `H` `<history>` elements, by `HistoryId`, what it
/// recorded when its parent was last exited, the empty set before that.
///
/// The printed body keeps the active states as the engine keeps its
/// configuration at every point a state's content runs: a state is added
/// before its `<onentry>` runs, and removed after its `<onexit>` has run. A
/// start empties them, and keeps what the histories recorded, as
/// `Engine::initialize` does.
pub struct Configured<S: ConfiguredStates, const H: usize> {
    active: S::Bits,
    records: [S::Bits; H],
}

impl<S: ConfiguredStates, const H: usize> sealed::Sealed for Configured<S, H> {}

impl<S: ConfiguredStates, const H: usize> RunConfiguration for Configured<S, H> {
    const NEW: Self = Self {
        active: <S::Bits as ConfigurationBits>::EMPTY,
        records: [<S::Bits as ConfigurationBits>::EMPTY; H],
    };

    #[inline]
    fn restart(&mut self) {
        self.active = <S::Bits as ConfigurationBits>::EMPTY;
    }
}

/// The run of a machine whose document has a `<parallel>` or a `<history>`
/// answers the engine's questions of its configuration from its bit set
/// (docs/adr/0168, stage 3).
impl<S: ConfiguredStates, E, T, Q, D, I, const H: usize>
    CompiledRun<S, E, T, Q, D, I, Configured<S, H>>
{
    /// Whether `state` is active, as `Engine::is_active` answers: what
    /// `In()` of the state reads.
    pub fn is_active(&self, state: S) -> bool {
        self.configuration.active.has(state.index())
    }

    /// Appendix D's isInFinalState for `state` over the configuration, as
    /// `Engine::is_state_in_final_state` answers: what the entry of a
    /// `<final>` asks of the `<parallel>` it may complete.
    pub fn is_state_in_final_state(&self, state: S) -> bool {
        state.is_in_final_state(self.configuration.active)
    }

    /// The active states, as a bit set. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn configuration_bits(&self) -> S::Bits {
        self.configuration.active
    }

    /// The active states are `active` from now on. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn set_configuration_bits(&mut self, active: S::Bits) {
        self.configuration.active = active;
    }

    /// What the `<history>` numbered `history` recorded when its parent was
    /// last exited, the empty set before that. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn history_record(&self, history: usize) -> S::Bits {
        self.configuration.records[history]
    }

    /// The `<history>` numbered `history` records `record`, as its parent is
    /// exited. The printed body's.
    #[doc(hidden)]
    #[inline]
    pub fn set_history_record(&mut self, history: usize, record: S::Bits) {
        self.configuration.records[history] = record;
    }
}

/// How two transitions one selection enabled stand to each other in Appendix
/// D's removeConflictingTransitions, the one kept so far and a later
/// candidate (docs/adr/0168, stage 3): the relation the generator computed
/// for the pair. The printed body's.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// Their exit sets are apart: both are kept.
    Apart,
    /// Their exit sets meet and the candidate's source does not lie below the
    /// kept one's: the candidate is preempted.
    KeptWins,
    /// Their exit sets meet and the candidate's source lies below the kept
    /// one's: the kept one is removed, unless another preempts the candidate.
    CandidateWins,
}

/// The transitions one selection of a machine printed with a configuration of
/// its own enabled (docs/adr/0168, stage 3), by `TransitionId`, in selection
/// order and each once: at most `N`, the most atomic states one configuration
/// of its document holds. The printed body's.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct Enabled<const N: usize> {
    transitions: [u16; N],
    len: usize,
}

impl<const N: usize> Default for Enabled<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Enabled<N> {
    /// No transition enabled.
    pub const fn new() -> Self {
        Self {
            transitions: [0; N],
            len: 0,
        }
    }

    /// The transitions enabled, in selection order.
    #[inline]
    pub fn as_slice(&self) -> &[u16] {
        &self.transitions[..self.len]
    }

    /// Whether no transition is enabled.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `transition` is enabled, unless it already is: Appendix D's enabled set
    /// is ordered and a set, and two atomic states under one ancestor both reach
    /// its transition, which is one transition, taken once.
    ///
    /// # Panics
    ///
    /// When `N` transitions are enabled already: the generator sized the set
    /// by the most atomic states one configuration holds, each of which
    /// enables one transition at most.
    pub fn add_once(&mut self, transition: u16) {
        if !self.as_slice().contains(&transition) {
            self.transitions[self.len] = transition;
            self.len += 1;
        }
    }

    /// Appendix D's removeConflictingTransitions, over the set itself, with
    /// `conflict` the relation of a kept transition to a later candidate: a
    /// candidate is preempted by a kept transition that wins against it, and
    /// otherwise every kept transition it conflicts with is removed and the
    /// candidate kept. What remains is in selection order, as the engine's
    /// `remove_conflicting_transitions` leaves it.
    pub fn remove_conflicting(&mut self, conflict: fn(u16, u16) -> Conflict) {
        // The kept transitions are the front of the array the candidates are
        // read from: a candidate is read before the slot a kept one is
        // written to, which is never past it.
        let mut kept = 0;
        let mut next = 0;
        while next < self.len {
            let t1 = self.transitions[next];
            next += 1;
            let preempted = self.transitions[..kept]
                .iter()
                .any(|&t2| conflict(t2, t1) == Conflict::KeptWins);
            if preempted {
                continue;
            }
            let mut surviving = 0;
            let mut index = 0;
            while index < kept {
                let t2 = self.transitions[index];
                index += 1;
                if conflict(t2, t1) == Conflict::Apart {
                    self.transitions[surviving] = t2;
                    surviving += 1;
                }
            }
            self.transitions[surviving] = t1;
            kept = surviving + 1;
        }
        self.len = kept;
    }
}

/// What the door of a delivery made of it, for a machine printed as its own
/// transition body: the event its body takes and the data its guards read, as
/// `Engine` binds them (docs/adr/0086, section 4.2; docs/adr/0124, D2). The
/// printed body's.
#[doc(hidden)]
pub enum Door<'d, P: StatePolicy + 'd> {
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
    door_from_wire::<P>(event, lent, "")
}

/// [`door`], for an event that carries `wire`, the data on the wire it was
/// queued with: what a child sent its parent, a child's `done.invoke` with
/// its done data, and a delayed send's data, which the engine's door reads the
/// payload from where no data is lent (docs/adr/0168, stage 2, step 5). The
/// printed body's.
#[doc(hidden)]
#[cfg(feature = "std")]
#[inline]
pub fn door_from_wire<'d, P: StatePolicy>(
    event: P::Event,
    lent: Option<P::EventData<'d>>,
    wire: &str,
) -> Door<'d, P> {
    use crate::door::Admission;
    let mut payload = P::Payload::default();
    match crate::door::admit::<P>(event, lent, wire, &mut payload) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bit_set_holds_the_states_whose_bits_are_set_and_none_past_its_width() {
        assert!(0b101u8.has(0));
        assert!(!0b101u8.has(1));
        assert!(0b101u8.has(2));
        assert!(!u8::MAX.has(8), "a u8 holds no ninth state");
        assert!((1u128 << 127).has(127));
        assert!(!u128::MAX.has(128), "a u128 holds no 129th state");
    }

    #[test]
    fn a_transition_two_atomic_states_reach_is_enabled_once_in_selection_order() {
        let mut enabled = Enabled::<3>::new();
        assert!(enabled.is_empty());
        enabled.add_once(7);
        enabled.add_once(2);
        enabled.add_once(7);
        assert_eq!(enabled.as_slice(), [7, 2]);
        assert!(!enabled.is_empty());
    }

    /// `transitions` enabled in this order, with conflicts removed by
    /// `conflict`.
    fn without_conflicts(transitions: &[u16], conflict: fn(u16, u16) -> Conflict) -> Enabled<4> {
        let mut enabled = Enabled::<4>::new();
        for &transition in transitions {
            enabled.add_once(transition);
        }
        enabled.remove_conflicting(conflict);
        enabled
    }

    #[test]
    fn a_conflict_is_removed_as_appendix_d_removes_it() {
        // Apart: both stay, in selection order.
        assert_eq!(
            without_conflicts(&[10, 20], |_, _| Conflict::Apart).as_slice(),
            [10, 20]
        );
        // The one selected first wins over a candidate that does not lie
        // below it.
        assert_eq!(
            without_conflicts(&[10, 20], |kept, candidate| match (kept, candidate) {
                (10, 20) => Conflict::KeptWins,
                _ => Conflict::Apart,
            })
            .as_slice(),
            [10]
        );
        // A candidate whose source lies below the kept one's replaces it.
        assert_eq!(
            without_conflicts(&[10, 20], |kept, candidate| match (kept, candidate) {
                (10, 20) => Conflict::CandidateWins,
                _ => Conflict::Apart,
            })
            .as_slice(),
            [20]
        );
        // What survives keeps its order, the candidate after it.
        assert_eq!(
            without_conflicts(&[10, 20, 30], |kept, candidate| match (kept, candidate) {
                (10, 30) => Conflict::CandidateWins,
                _ => Conflict::Apart,
            })
            .as_slice(),
            [20, 30]
        );
        // A candidate any kept transition preempts removes nothing, even one
        // it would have won against.
        assert_eq!(
            without_conflicts(&[10, 20, 30], |kept, candidate| match (kept, candidate) {
                (10, 30) => Conflict::CandidateWins,
                (20, 30) => Conflict::KeptWins,
                _ => Conflict::Apart,
            })
            .as_slice(),
            [10, 20]
        );
    }

    /// Two states of a document: `A`, a compound state whose `<final>` child is
    /// `B`.
    #[derive(Clone, Copy)]
    enum Two {
        A,
        B,
    }

    impl ConfiguredStates for Two {
        type Bits = u8;

        fn index(self) -> u16 {
            self as u16
        }

        fn is_in_final_state(self, active: u8) -> bool {
            matches!(self, Two::A) && active & 0b10 != 0
        }
    }

    /// The run of a machine of `Two` with one `<history>`.
    type TwoRun =
        CompiledRun<Two, u8, Untimed, Unqueued, NoDoneData, Uninvoked, Configured<Two, 1>>;

    #[test]
    fn a_start_empties_the_configuration_and_keeps_what_each_history_recorded() {
        let mut run = TwoRun::new(Two::A);
        assert!(!run.is_active(Two::A), "nothing is active before the start");
        run.set_configuration_bits(0b11);
        run.set_history_record(0, 0b10);
        assert!(run.is_active(Two::A) && run.is_active(Two::B));
        assert!(run.is_state_in_final_state(Two::A));
        assert!(!run.is_state_in_final_state(Two::B));
        run.start();
        assert!(!run.is_active(Two::A) && !run.is_active(Two::B));
        assert_eq!(run.configuration_bits(), 0);
        assert_eq!(run.history_record(0), 0b10, "a start keeps the record");
    }
}
