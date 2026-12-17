// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The machine the runtime's procedures drive in the suites that hold a
//! document's walks to each other: its run store, the internal queue its entry
//! hooks raise into, and the journal of every call a walker makes of it (the
//! guards asked and what each answered, every exit, every transition's
//! content, every entry).
//!
//! Two suites drive it: the class walker against the general interpreter
//! (docs/adr/0135, decision 4), whose guards answer from a seed, and the plan
//! of a compiled machine against the class walker (docs/adr/0159), whose
//! guards answer from a list that the suite runs through every value of. The
//! second also holds the plan of a document with a `<parallel>` or a
//! `<history>` against the general interpreter (docs/adr/0168, stage 3), for
//! which the machine keeps what each `<history>` recorded and journals the
//! default content of a `<history>` it runs.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::mem::MaybeUninit;

use sce_build::document_tables::{DocumentTables, StateKind};
use sce_rust_runtime::helpers::microstep::{is_in_final_state, Behaviour, Scratch, WalkStep};
use sce_rust_runtime::helpers::run_store::{RunStoreMut, RunStoreRef};
use sce_rust_runtime::helpers::state_set::Word;
use sce_rust_runtime::helpers::tables as rt;
use sce_rust_runtime::{state_scratch, state_words};

/// A small xorshift generator: a run is a function of its seed alone, so a
/// failure names the seed that reproduces it.
pub struct Rng(pub u64);

impl Rng {
    pub fn draw(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.draw() % n as u64) as usize
    }
}

/// One call a walker made of the machine, in the order it made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// A guard asked, and what it answered.
    Guard(rt::TransitionId, bool),
    /// A state's `<onexit>`.
    Exit(rt::StateId),
    /// A transition's content.
    Content(rt::TransitionId),
    /// A state's `<onentry>`, and whether it was entered by default.
    Enter(rt::StateId, bool),
    /// A `<history>`'s default content, run after its parent's entry.
    HistoryContent(rt::HistoryId),
}

/// Where what a guarded transition's guard answers comes from.
pub enum Answers {
    /// Drawn from the seed: a function of the seed, the transition and how
    /// many guards were asked before it.
    Seeded(u64),
    /// The `n`-th guard asked answers the `n`-th value, and `false` past the
    /// end. An unguarded transition is asked too, and holds whatever its value.
    Listed(Vec<bool>),
}

/// What the document's behaviour does that the walkers can see, the same for
/// every run it is handed to.
pub struct Hooks {
    /// For each transition, whether it is guarded: an unguarded transition's
    /// guard holds, as the generated `guard_holds` answers it.
    pub guarded: Vec<bool>,
    /// For each transition, what its guard is in the configuration the run is
    /// in where the configuration alone settles it (`In()`, docs/adr/0168, the
    /// amendment of 2026-12-17): one that holds is as an unguarded one, and one
    /// that does not is asked unseen, since a plan made for the configuration
    /// does not list it. Empty where none is read so.
    pub settled: Vec<Option<bool>>,
    /// For each state, the event its entry raises: `done.state.<parent>` for
    /// a `<final>` child of a compound state, where the machine numbers it.
    pub raises: Vec<Option<u16>>,
    /// For each state, the `<parallel>` its entry may complete and that
    /// state's done event: a `<final>` whose grandparent is a `<parallel>`
    /// whose `done.state` event the machine numbers, raised after its
    /// parent's when every region of the `<parallel>` is in a final state
    /// (`parallel_completions`). Empty where nothing is asked of it.
    pub completes: Vec<Option<(u16, u16)>>,
    /// The tables Appendix D's isInFinalState is read from, for a document
    /// with a `completes` entry.
    pub tables: Option<&'static rt::DocumentTables<'static>>,
    /// What every guarded transition's guard answers.
    pub answers: Answers,
}

impl Hooks {
    /// What `transition`'s guard answers when it is the `asked`-th guard of
    /// the run, so two runs that ask the same guards in the same order are
    /// answered alike.
    pub fn answer(&self, transition: rt::TransitionId, asked: u64) -> bool {
        match &self.answers {
            Answers::Seeded(seed) => {
                let mut rng = Rng((seed ^ (u64::from(transition.0) << 32) ^ asked) | 1);
                rng.draw() & 1 == 0
            }
            Answers::Listed(values) => usize::try_from(asked)
                .ok()
                .and_then(|position| values.get(position))
                .copied()
                .unwrap_or(false),
        }
    }
}

/// The machine the walks drive: its run store, the internal queue its entry
/// hooks raise into, and the journal of every call.
pub struct Machine<'h> {
    pub hooks: &'h Hooks,
    pub configuration: Vec<Word>,
    /// What each `<history>` recorded, one set after another: none for a
    /// machine made by [`Machine::new`], whose document has no `<history>`.
    pub records: Vec<Word>,
    pub recorded: Vec<bool>,
    pub internal: VecDeque<u16>,
    pub journal: Vec<Call>,
    pub asked: u64,
}

impl<'h> Machine<'h> {
    pub fn new(hooks: &'h Hooks, states: usize) -> Self {
        Self {
            hooks,
            configuration: vec![0; state_words(states)],
            records: Vec::new(),
            recorded: Vec::new(),
            internal: VecDeque::new(),
            journal: Vec::new(),
            asked: 0,
        }
    }

    /// A machine of `hooks` over a document of `states` states and
    /// `histories` `<history>` elements, none of which has recorded.
    pub fn with_histories(hooks: &'h Hooks, states: usize, histories: usize) -> Self {
        Self {
            records: vec![0; state_words(states) * histories],
            recorded: vec![false; histories],
            ..Self::new(hooks, states)
        }
    }

    /// What `history` recorded, in document order; `None` before its parent
    /// was ever exited.
    pub fn record_of(&self, history: u16) -> Option<Vec<u16>> {
        RunStoreRef::new(&self.configuration, &self.records, &self.recorded)
            .history_value(rt::HistoryId(history))
            .map(|record| record.iter().map(|state| state.0).collect())
    }

    /// Make `states` what `history` recorded.
    pub fn record(&mut self, history: u16, states: &[u16]) {
        let mut store = self.store();
        let (_, mut record) = store.record_history(rt::HistoryId(history));
        for &state in states {
            record.insert(rt::StateId(state));
        }
    }

    /// The active states, in document order.
    pub fn active(&mut self, states: usize) -> Vec<u16> {
        let store = self.store();
        (0..states as u16)
            .filter(|&state| store.as_ref().is_active(rt::StateId(state)))
            .collect()
    }
}

impl Behaviour for Machine<'_> {
    fn store(&mut self) -> RunStoreMut<'_> {
        RunStoreMut::new(
            &mut self.configuration,
            &mut self.records,
            &mut self.recorded,
        )
    }

    fn first_enabled_transition(
        &mut self,
        _state: rt::StateId,
        _event: rt::EventId,
    ) -> Option<rt::TransitionId> {
        panic!("tables that carry selection or candidate rows never ask the machine to select")
    }

    fn guard_holds(&mut self, transition: rt::TransitionId) -> bool {
        let settled = self
            .hooks
            .settled
            .get(transition.index())
            .copied()
            .flatten();
        if settled == Some(false) {
            return false;
        }
        let holds = settled.is_some()
            || !self.hooks.guarded[transition.index()]
            || self.hooks.answer(transition, self.asked);
        self.asked += 1;
        self.journal.push(Call::Guard(transition, holds));
        holds
    }

    fn exit_state(&mut self, state: rt::StateId) {
        self.journal.push(Call::Exit(state));
    }

    fn execute_transition_content(&mut self, transition: rt::TransitionId) {
        self.journal.push(Call::Content(transition));
    }

    fn enter_state(&mut self, state: rt::StateId, is_default_entry: bool) {
        self.journal.push(Call::Enter(state, is_default_entry));
        if let Some(event) = self.hooks.raises[state.index()] {
            self.internal.push_back(event);
        }
        // Appendix D's enterStates: a `<final>` whose grandparent is a
        // `<parallel>` raises that state's done event once every region of
        // it is in a final state, the configuration read with the `<final>`
        // in it, as a generated entry hook asks the engine.
        if let Some(&Some((parallel, event))) = self.hooks.completes.get(state.index()) {
            let tables = self
                .hooks
                .tables
                .expect("a machine asked to complete a <parallel> has its tables");
            let configuration =
                RunStoreRef::new(&self.configuration, &self.records, &self.recorded)
                    .configuration();
            if is_in_final_state(tables, rt::StateId(parallel), configuration) {
                self.internal.push_back(event);
            }
        }
    }

    fn execute_history_default_content(&mut self, history: rt::HistoryId) {
        self.journal.push(Call::HistoryContent(history));
    }
}

/// For each state of `doc`, the event its entry raises: `done.state.<parent>`
/// for a `<final>` child of a compound state, as the machine whose events are
/// `names` numbers that event among them, and `None` where it numbers none.
pub fn done_state_events(doc: &DocumentTables, names: &[String]) -> Vec<Option<u16>> {
    doc.states
        .iter()
        .map(|row| {
            let parent = row.parent?;
            if row.kind != StateKind::Final
                || doc.states[usize::from(parent)].kind != StateKind::Compound
            {
                return None;
            }
            let done = format!("done.state.{}", doc.states[usize::from(parent)].id);
            names
                .iter()
                .position(|name| *name == done)
                .map(|event| event as u16)
        })
        .collect()
}

/// For each state of `doc`, the `<parallel>` its entry may complete and that
/// state's done event: a `<final>` whose grandparent is a `<parallel>`, where
/// the machine whose events are `names` numbers `done.state.<parallel>`.
pub fn parallel_completions(doc: &DocumentTables, names: &[String]) -> Vec<Option<(u16, u16)>> {
    doc.states
        .iter()
        .map(|row| {
            if row.kind != StateKind::Final {
                return None;
            }
            let grandparent = doc.states[usize::from(row.parent?)].parent?;
            if doc.states[usize::from(grandparent)].kind != StateKind::Parallel {
                return None;
            }
            let done = format!("done.state.{}", doc.states[usize::from(grandparent)].id);
            let event = names.iter().position(|name| *name == done)?;
            Some((grandparent, event as u16))
        })
        .collect()
}

/// The buffers a call into the procedures borrows, of the document's sizes.
pub struct Buffers {
    pub sets: Vec<Word>,
    pub walk: Vec<MaybeUninit<WalkStep>>,
    pub defaults: Vec<MaybeUninit<(rt::StateId, rt::HistoryId)>>,
    pub enabled: Vec<MaybeUninit<rt::TransitionId>>,
}

impl Buffers {
    pub fn of(doc: &DocumentTables) -> Self {
        Self {
            sets: vec![0; state_scratch(doc.states.len())],
            walk: vec![MaybeUninit::uninit(); doc.bounds.entry_walk.max(1)],
            defaults: vec![MaybeUninit::uninit(); doc.bounds.history_defaults.max(1)],
            enabled: vec![MaybeUninit::uninit(); doc.bounds.enabled.max(1)],
        }
    }

    pub fn scratch(&mut self) -> Scratch<'_> {
        Scratch {
            sets: &mut self.sets,
            walk: &mut self.walk,
            history_defaults: &mut self.defaults,
        }
    }
}
