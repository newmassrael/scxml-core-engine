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
//! of the events no transition took and of those it never looked at, and,
//! with the `transition-observer` feature, the observer it tells each
//! transition taken (docs/adr/0089).
//!
//! The generated machine derefs to a [`CompiledRun`], as an `Engine` derefs
//! to its [`EngineState`], so a host reads both by the same names. The methods
//! marked hidden are the printed body's own and are not a host's to call.
//!
//! [`EngineState`]: crate::EngineState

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
/// `S` and `E` are the machine's own state and event types.
pub struct CompiledRun<S, E> {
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
    #[cfg(feature = "transition-observer")]
    transition_observer: Option<crate::transition_observer::Observer<S>>,
}

impl<S: Copy, E: Copy> CompiledRun<S, E> {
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
            #[cfg(feature = "transition-observer")]
            transition_observer: None,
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

    /// The run starts: it goes on, and has not ended. The printed body's.
    #[doc(hidden)]
    pub fn start(&mut self) {
        self.running = true;
        self.ended_in = None;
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

    /// `event` took no transition. The printed body's.
    #[doc(hidden)]
    pub fn discard(&mut self, event: E) {
        self.discarded_external_events = self.discarded_external_events.saturating_add(1);
        self.last_discarded_event = Some(event);
    }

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
