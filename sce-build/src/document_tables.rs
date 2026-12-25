// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document's state tree as the tables the Rust runtime's one Appendix D
//! core reads (ADR 0064).
//!
//! The core is compiled once for a program and runs every machine in it, so it
//! names no type of any machine: a state, a `<history>` and a transition reach
//! it as numbers, and the tree as rows of plain data indexed by them. This is
//! the one function from the model to those rows, beside
//! [`MicrostepBounds::of`] and read from the same model the generator lowers,
//! so every template that emits the tables emits the same rows.
//!
//! The numbering is the contract the core relies on:
//!
//! - a state's number (`StateId`) is its position in document order, the order
//!   the parser ranks `<state>`, `<parallel>` and `<final>` elements in
//!   ([`State::document_order`]). Document order is a pre-order walk of the
//!   tree, so a parent's number is below each of its children's, and a state's
//!   subtree is the contiguous range from its own number to
//!   [`StateRow::last_descendant`]. Its children are therefore not stored: the
//!   first is the number after its own, and each further one the number after
//!   the subtree of the one before. Entry order is ascending order and exit
//!   order descending. A model numbered otherwise is refused rather than
//!   tabled, since a core reading its rows would answer wrongly in silence;
//! - a `<history>`'s number (`HistoryId`) is its position among the
//!   document's histories in the order the generated `History` enum declares
//!   them, which is their ids' order: the model ranks no `<history>` in
//!   document order, because a history is not a state;
//! - a transition's number (`TransitionId`) counts first every written
//!   transition, grouped by source state in `StateId` order and within a state
//!   in the order it is written there (the generator's `transition_index`),
//!   then one initial transition for each compound state in `StateId` order,
//!   then the default transition of each `<history>` in `HistoryId` order, and
//!   last the document's own initial transition. A written transition's number
//!   less the number of its source's first is its index in that source;
//! - a target is as written: a token naming a `<history>` stays a history, for
//!   the entry procedures to dereference at run time.
//!
//! Every number is a `u16`, and every id fits the 14 bits the runtime's rows
//! give it (docs/adr/0067): the runtime keeps the two bits above an id for what
//! the row would otherwise spend a byte on, and the largest 14-bit number for an
//! absent state or transition. So a document with more than [`MAX_IDS`] states,
//! histories or transitions, or more than [`MAX_TARGETS`] targets, is refused,
//! and the refusal names the table.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Range;

use crate::event_descriptor;
use crate::microstep_bounds::MicrostepBounds;
use crate::model::{HistoryInfo, SCXMLModel, State};

/// The most states, histories or transitions one table numbers: every 14-bit
/// number but the largest, which the runtime's rows hold where a state or a
/// transition is absent (docs/adr/0067).
pub const MAX_IDS: usize = (1 << 14) - 1;

/// The most targets the pool holds: a transition names its targets as a
/// [`Span`] of two `u16`s.
pub const MAX_TARGETS: usize = u16::MAX as usize;

/// A document's tables: every row the core reads, indexed by the numbers
/// the module documentation defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTables {
    /// One row per state, indexed by `StateId`.
    pub states: Vec<StateRow>,
    /// One row per `<history>`, indexed by `HistoryId`.
    pub histories: Vec<HistoryRow>,
    /// One row per transition, indexed by `TransitionId`.
    pub transitions: Vec<TransitionRow>,
    /// The pool of targets that [`TransitionRow::targets`] spans into, laid out
    /// transition by transition in `TransitionId` order.
    pub targets: Vec<TargetRef>,
    /// The `TransitionId` of the document's own initial transition.
    pub initial: u16,
    /// The bounds of the microstep's buffers, carried with the rows whose
    /// procedures they size. The tables themselves hold none of them: the
    /// generator writes them as the sizes of the machine's workspace and
    /// configuration types.
    pub bounds: MicrostepBounds,
}

/// A slice of a pool: `len` entries from `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u16,
    pub len: u16,
}

impl Span {
    /// The entries of the pool this span covers.
    pub fn range(self) -> Range<usize> {
        let start = usize::from(self.start);
        start..start + usize::from(self.len)
    }
}

/// What kind of state a row is, as the generator decides it today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateKind {
    /// A `<state>` with no child states.
    Atomic,
    /// A `<state>` with child states: the states that have an initial
    /// transition.
    Compound,
    /// A `<parallel>`.
    Parallel,
    /// A `<final>`.
    Final,
}

/// One state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRow {
    /// The state's id, as written or as the parser generated it.
    pub id: String,
    /// The `StateId` of the state it is declared in; `None` for a child of the
    /// `<scxml>` element. Always below this row's own number.
    pub parent: Option<u16>,
    pub kind: StateKind,
    /// The `TransitionId` of its initial transition: `Some` exactly for a
    /// [`StateKind::Compound`] state.
    pub initial: Option<u16>,
    /// The largest `StateId` in its subtree, its own when it has no child
    /// states: a state `s` is a proper descendant of this one exactly when
    /// this row's number is below `s` and `s` is at most this. Its child
    /// states, which no row lists, follow from it: the first is this row's
    /// number plus one, and each further one is one past the
    /// `last_descendant` of the one before, up to this. A `<history>` is not
    /// among them.
    pub last_descendant: u16,
}

/// One `<history>`. What it records is kept by the engine as one set of the
/// document's states, as every set the core keeps is, so its row says nothing
/// of how many states that can be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The `<history>`'s id.
    pub id: String,
    /// The `StateId` of the state it is declared in.
    pub parent: u16,
    /// Whether it records the deep configuration (`type="deep"`) rather
    /// than its parent's active children.
    pub deep: bool,
    /// The `TransitionId` of its default transition.
    pub default: u16,
}

/// One transition: a written `<transition>`, a compound state's initial
/// transition, a `<history>`'s default transition, or the document's own
/// initial transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransitionRow {
    /// The `StateId` the transition leaves: the state it is written in, the
    /// compound state an initial transition belongs to, or the state a
    /// `<history>` is declared in. `None` for the document's own initial
    /// transition, which the `<scxml>` element takes.
    pub source: Option<u16>,
    pub origin: TransitionOrigin,
    /// Its targets as written, as a span of [`DocumentTables::targets`];
    /// empty for a targetless transition.
    pub targets: Span,
    /// Whether it is written with `type="internal"` and the analyzer kept it
    /// so; false for every transition that is not written.
    pub internal: bool,
    /// Whether it carries executable content: that of the `<transition>`, of
    /// the `<initial>` element's transition, or of the `<history>`'s default
    /// transition, or the statement a branch of a test component runs before
    /// its content (docs/SCE_TEST_PROFILE.md §12.3). False for the document's
    /// own initial transition, which has none.
    pub has_content: bool,
}

/// Where a transition row comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionOrigin {
    /// A `<transition>`, the `index_in_source`-th written in its source.
    Written { index_in_source: u16 },
    /// A compound state's initial transition: its `<initial>` element's, its
    /// `initial` attribute's, or its first child's when it names none.
    Initial,
    /// The default transition of the `<history>` of this `HistoryId`.
    HistoryDefault(u16),
    /// The document's own initial transition.
    Document,
}

/// What enables each written transition of a document (ADR 0127): the rows the
/// runtime's one selection reads in place of a machine's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// For each state, by `StateId`, the `TransitionId` of its first written
    /// transition, and one entry past the last state: the number of written
    /// transitions. A state's own written transitions are the numbers from its
    /// entry up to the next one's, in the order they are written.
    pub first_written: Vec<u16>,
    /// For each transition, by `TransitionId`, the numbers of the events that
    /// enable it, in ascending order: for a written transition with an event,
    /// each named event its descriptor matches; for an eventless one, the null
    /// event alone; for any other transition, and for a written one whose
    /// descriptor matches no event, none.
    pub triggers: Vec<Vec<u16>>,
}

/// One cell of the candidate rows of a document the row walk serves (ADR 0135):
/// an event an atomic state answers, and the transitions the selection tries
/// for it in a configuration whose atomic state that is, in the order it tries
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateCell {
    /// The event's number, the null event's for the eventless selection.
    pub event: u16,
    /// The `TransitionId`s of the written transitions the event enables, the
    /// atomic state's own in the order they are written, then each ancestor's,
    /// outward. Never empty: an event that enables none has no cell.
    pub candidates: Vec<u16>,
}

/// One state of a transition's entry path (ADR 0125): a state the transition
/// enters, and whether it is entered by default (Appendix D's
/// statesForDefaultEntry), so its initial transition's content runs after its
/// onentry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PathStep {
    /// The `StateId` of the state.
    pub state: u16,
    /// Whether it is entered by default.
    pub by_default: bool,
}

/// One target of a transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRef {
    /// A state, by `StateId`.
    State(u16),
    /// A `<history>`, by `HistoryId`.
    History(u16),
}

/// The table a refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    States,
    Histories,
    Transitions,
    Targets,
    /// The events a machine numbers, the null event after them (ADR 0127).
    Events,
}

impl Table {
    /// The most rows the table holds: [`MAX_IDS`] for a table whose rows
    /// are ids, [`MAX_TARGETS`] for the pool of targets.
    pub const fn max_rows(self) -> usize {
        match self {
            Table::States | Table::Histories | Table::Transitions => MAX_IDS,
            Table::Targets => MAX_TARGETS,
            // The null event is numbered after the last, and is a `u16` too.
            Table::Events => u16::MAX as usize,
        }
    }
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Table::States => "states",
            Table::Histories => "<history> elements",
            Table::Transitions => "transitions (written, initial and history default)",
            Table::Targets => "transition targets",
            Table::Events => "events before the null event",
        })
    }
}

/// Why a model has no tables.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TablesError {
    /// A table would hold more rows than its numbers count.
    #[error(
        "the document has {count} {table}, and a table numbers at most {max} of them \
         (ADR 0064)",
        max = .table.max_rows()
    )]
    TooMany { table: Table, count: usize },
    /// A reference names neither a state nor a `<history>` of the document.
    #[error("{referrer} names `{id}`, which is no state or <history> of the document")]
    Unknown { referrer: String, id: String },
    /// The model's document order is not a pre-order walk of its tree at this
    /// state: it follows one of its descendants, or its subtree is not one
    /// contiguous run of the order.
    #[error(
        "state `{state}` is not numbered in document order: it precedes its parent, or its \
         subtree is not the run of states that follows it"
    )]
    NotDocumentOrder { state: String },
    /// The tables name a written transition the model does not have: they were
    /// built from another model than the one they are read with.
    #[error(
        "the tables name transition {index} of state `{state}`, which the model does not have: \
         they are not this model's tables"
    )]
    NotOfModel { state: String, index: u16 },
}

/// `count` as a `u16` when `table` holds that many rows, or the refusal that
/// names `table`.
fn fits(count: usize, table: Table) -> Result<u16, TablesError> {
    if count > table.max_rows() {
        return Err(TablesError::TooMany { table, count });
    }
    u16::try_from(count).map_err(|_| TablesError::TooMany { table, count })
}

/// The span of a pool from `start` to `end`, both of which must be numbers of
/// `table`.
fn span(start: usize, end: usize, table: Table) -> Result<Span, TablesError> {
    fits(end, table)?;
    Ok(Span {
        start: fits(start, table)?,
        len: fits(end - start, table)?,
    })
}

/// The numbers of a document's states and histories, by id.
struct Names<'m> {
    states: BTreeMap<&'m str, u16>,
    histories: BTreeMap<&'m str, u16>,
}

impl Names<'_> {
    fn state(&self, id: &str, referrer: impl FnOnce() -> String) -> Result<u16, TablesError> {
        self.states
            .get(id)
            .copied()
            .ok_or_else(|| TablesError::Unknown {
                referrer: referrer(),
                id: id.to_string(),
            })
    }

    fn target(&self, id: &str, referrer: &dyn Fn() -> String) -> Result<TargetRef, TablesError> {
        if let Some(state) = self.states.get(id) {
            return Ok(TargetRef::State(*state));
        }
        if let Some(history) = self.histories.get(id) {
            return Ok(TargetRef::History(*history));
        }
        Err(TablesError::Unknown {
            referrer: referrer(),
            id: id.to_string(),
        })
    }

    /// Append `tokens` to the target pool and return their span.
    fn push_targets(
        &self,
        pool: &mut Vec<TargetRef>,
        tokens: &[String],
        referrer: &dyn Fn() -> String,
    ) -> Result<Span, TablesError> {
        let start = pool.len();
        for token in tokens {
            pool.push(self.target(token, referrer)?);
        }
        span(start, pool.len(), Table::Targets)
    }
}

/// The kind of `state`, from the facts the generator emits
/// `is_final_state`, `is_parallel_state` and `is_compound_state` from: a
/// `<state>` is compound when it has an initial transition, which the parser
/// gives exactly the `<state>`s that have child states.
fn kind_of(state: &State) -> StateKind {
    if state.is_parallel {
        StateKind::Parallel
    } else if state.is_final {
        StateKind::Final
    } else if !state.initial_targets.is_empty() {
        StateKind::Compound
    } else {
        StateKind::Atomic
    }
}

impl DocumentTables {
    /// Whether the document has a `<history>`: its tables then carry the
    /// runtime's `HISTORY` procedures, and only then (docs/adr/0066).
    pub fn uses_history(&self) -> bool {
        !self.histories.is_empty()
    }

    /// Whether the document has a `<parallel>`: its tables then carry the
    /// runtime's `PARALLEL` procedures, and only then.
    pub fn uses_parallel(&self) -> bool {
        self.states
            .iter()
            .any(|row| row.kind == StateKind::Parallel)
    }

    /// Whether the document fixes its microsteps' exit and entry sets itself
    /// (ADR 0125): it has no `<history>`, whose record decides what a
    /// transition to it enters; no `<parallel>`, whose regions make a
    /// configuration more than one path down the tree; and no transition,
    /// written or initial, of more than one target. A transition's domain and
    /// what it enters are then the transition's alone, and what it exits is
    /// every active state below its domain.
    pub fn fixes_its_sets(&self) -> bool {
        !self.uses_history()
            && !self.uses_parallel()
            && self.transitions.iter().all(|row| row.targets.len <= 1)
    }

    /// For each transition, by `TransitionId`, its entry path: the states it
    /// enters in entry order, each with whether it is entered by default,
    /// which is Appendix D's computeEntrySet for that transition alone,
    /// computed here when the document is built so the runtime's row walk reads
    /// it rather than computing it again (ADR 0125). Empty for a transition
    /// with no target, and for a compound state's initial transition, which no
    /// microstep takes: what it enters is part of the path of whatever enters
    /// its state.
    ///
    /// `None` for a document that does not [fix its sets](Self::fixes_its_sets),
    /// and for one where a set is not a single path down the tree from the
    /// child of the transition's domain to an atomic state, which a compound
    /// state whose initial transition does not target one of its own
    /// descendants would make: its sets are the general walk's to compute.
    pub fn entry_paths(&self) -> Option<Vec<Vec<PathStep>>> {
        if !self.fixes_its_sets() {
            return None;
        }
        self.transitions
            .iter()
            .map(|row| match row.origin {
                TransitionOrigin::Initial => Some(Vec::new()),
                _ => self.entry_path(row),
            })
            .collect()
    }

    /// What enables each of these tables' transitions (ADR 0127), numbered by
    /// `events`: the names a machine answers for its named events, in the order
    /// it numbers them, the null event numbered after the last.
    ///
    /// The events a written transition answers are asked of every name in
    /// `events` with the one descriptor match of this crate
    /// ([`event_descriptor::attribute_matches`]), whatever was added to the
    /// model's events after its analysis, so the lists are made from the set
    /// the machine numbers. A build and a run cannot disagree about a name:
    /// the function a machine matches descriptors with at run time
    /// (`sce_rust_runtime::helpers::event_matching::matches_event_descriptor`)
    /// answers as these lists do, of each name and each descriptor the
    /// documents of this repository write
    /// (`a_transitions_enabling_events_are_the_rows_its_event_enum_numbers`).
    ///
    /// `model` is the model these tables were built from
    /// ([`DocumentTables::of`]); its written transitions are read by the rows'
    /// sources and indices.
    pub fn selection(&self, model: &SCXMLModel, events: &[&str]) -> Result<Selection, TablesError> {
        let null = fits(events.len(), Table::Events)?;
        let mut first_written: Vec<u16> = Vec::with_capacity(self.states.len() + 1);
        let mut triggers: Vec<Vec<u16>> = Vec::with_capacity(self.transitions.len());
        for (number, row) in self.transitions.iter().enumerate() {
            let (TransitionOrigin::Written { index_in_source }, Some(source)) =
                (row.origin, row.source)
            else {
                triggers.push(Vec::new());
                continue;
            };
            // The written rows come first, grouped by source in state order:
            // every state up to this row's source begins at or before it.
            while first_written.len() <= usize::from(source) {
                first_written.push(fits(number, Table::Transitions)?);
            }
            let id = &self.state_row(source).id;
            let transition = model
                .states
                .get(id)
                .and_then(|state| state.transitions.get(usize::from(index_in_source)))
                .ok_or_else(|| TablesError::NotOfModel {
                    state: id.clone(),
                    index: index_in_source,
                })?;
            triggers.push(if transition.event.is_empty() {
                vec![null]
            } else {
                (0..null)
                    .filter(|&event| {
                        event_descriptor::attribute_matches(
                            &transition.event,
                            events[usize::from(event)],
                        )
                    })
                    .collect()
            });
        }
        let written = self
            .transitions
            .iter()
            .take_while(|row| matches!(row.origin, TransitionOrigin::Written { .. }))
            .count();
        let written = fits(written, Table::Transitions)?;
        first_written.resize(self.states.len() + 1, written);
        Ok(Selection {
            first_written,
            triggers,
        })
    }

    /// The candidate rows of a document the row walk serves (ADR 0135): for
    /// each state, by `StateId`, its cells in ascending order of the event,
    /// from `selection`, these tables' selection rows
    /// ([`selection`](Self::selection)), whose null event is `null_event`.
    ///
    /// The cell of an atomic state `s` for an event `e` lists every written
    /// transition of `s` that `e` enables in the order written, then of
    /// `s`'s parent, and so on to the root: the order Appendix D's
    /// selectTransitions tries them in for a configuration whose atomic state
    /// is `s`, since that walk tries a state's transitions in document order and
    /// goes on to the parent only when none of them is enabled. So the two
    /// selections are made from one list of the events each transition answers.
    /// A state that is not atomic is never the atomic state of a configuration
    /// and has no cell, and an event that enables nothing from `s` has none.
    pub fn candidates(&self, selection: &Selection, null_event: u16) -> Vec<Vec<CandidateCell>> {
        self.states
            .iter()
            .enumerate()
            .map(|(number, row)| {
                if !matches!(row.kind, StateKind::Atomic | StateKind::Final) {
                    return Vec::new();
                }
                // The atomic state, then each ancestor, outward.
                let mut chain: Vec<u16> = Vec::new();
                let mut state = Some(number as u16);
                while let Some(current) = state {
                    chain.push(current);
                    state = self.state_row(current).parent;
                }
                (0..=null_event)
                    .filter_map(|event| {
                        let mut candidates: Vec<u16> = Vec::new();
                        for &source in &chain {
                            let first = selection.first_written[usize::from(source)];
                            let end = selection.first_written[usize::from(source) + 1];
                            candidates.extend((first..end).filter(|&transition| {
                                selection.triggers[usize::from(transition)].contains(&event)
                            }));
                        }
                        (!candidates.is_empty()).then_some(CandidateCell { event, candidates })
                    })
                    .collect()
            })
            .collect()
    }

    /// The entry path of one transition of a document that fixes its sets, or
    /// `None` when its entry set is not one path down the tree.
    fn entry_path(&self, row: &TransitionRow) -> Option<Vec<PathStep>> {
        let target = match &self.targets[row.targets.range()] {
            [] => return Some(Vec::new()),
            [TargetRef::State(target)] => *target,
            _ => return None,
        };
        let domain = self.domain(row, target);
        // computeEntrySet: the target and the states it enters by default,
        // then its ancestors below the domain, which were never exited.
        let mut states_to_enter = BTreeSet::new();
        let mut states_for_default_entry = BTreeSet::new();
        self.add_descendants(target, &mut states_to_enter, &mut states_for_default_entry)?;
        self.add_ancestors(target, domain, &mut states_to_enter);
        // Entry order is document order, the order of the numbers.
        let path: Vec<PathStep> = states_to_enter
            .iter()
            .map(|&state| PathStep {
                state,
                by_default: states_for_default_entry.contains(&state),
            })
            .collect();
        let first = path.first()?;
        let last = path.last()?;
        let down_the_tree = self.state_row(first.state).parent == domain
            && path
                .windows(2)
                .all(|pair| self.state_row(pair[1].state).parent == Some(pair[0].state))
            && matches!(
                self.state_row(last.state).kind,
                StateKind::Atomic | StateKind::Final
            );
        down_the_tree.then_some(path)
    }

    fn state_row(&self, state: u16) -> &StateRow {
        &self.states[usize::from(state)]
    }

    /// Whether `state` lies strictly below `ancestor`: a subtree is the run of
    /// numbers from its root to its last descendant.
    fn is_descendant(&self, state: u16, ancestor: u16) -> bool {
        ancestor < state && state <= self.state_row(ancestor).last_descendant
    }

    /// getTransitionDomain of a transition whose one target is the state
    /// `target`, in a document with no `<history>`, so its effective target is
    /// its target. `None` for the `<scxml>` element.
    fn domain(&self, row: &TransitionRow, target: u16) -> Option<u16> {
        let source = row.source?;
        if row.internal
            && self.state_row(source).kind == StateKind::Compound
            && self.is_descendant(target, source)
        {
            return Some(source);
        }
        // findLCCA of the source and the target: the first proper ancestor of
        // the source that is a compound state and holds the target.
        let mut current = self.state_row(source).parent;
        while let Some(ancestor) = current {
            if self.state_row(ancestor).kind == StateKind::Compound
                && self.is_descendant(target, ancestor)
            {
                return Some(ancestor);
            }
            current = self.state_row(ancestor).parent;
        }
        None
    }

    /// addDescendantStatesToEnter of the state `state` in a document with no
    /// `<history>` and no `<parallel>`: the state, and a compound state entered
    /// by default with what its initial transition enters. `None` when that
    /// transition does not target exactly one of the state's descendants.
    fn add_descendants(
        &self,
        state: u16,
        states_to_enter: &mut BTreeSet<u16>,
        states_for_default_entry: &mut BTreeSet<u16>,
    ) -> Option<()> {
        states_to_enter.insert(state);
        let row = self.state_row(state);
        if row.kind != StateKind::Compound {
            return Some(());
        }
        states_for_default_entry.insert(state);
        let initial = &self.transitions[usize::from(row.initial?)];
        let [TargetRef::State(child)] = &self.targets[initial.targets.range()] else {
            return None;
        };
        if !self.is_descendant(*child, state) {
            return None;
        }
        self.add_descendants(*child, states_to_enter, states_for_default_entry)?;
        self.add_ancestors(*child, Some(state), states_to_enter);
        Some(())
    }

    /// addAncestorStatesToEnter of `state` up to `stop` (`None`: the `<scxml>`
    /// element) in a document with no `<parallel>`: the proper ancestors of
    /// `state` below `stop`, none when `stop` is not above it.
    fn add_ancestors(&self, state: u16, stop: Option<u16>, states_to_enter: &mut BTreeSet<u16>) {
        if stop.is_some_and(|stop| !self.is_descendant(state, stop)) {
            return;
        }
        let mut current = self.state_row(state).parent;
        while let Some(ancestor) = current {
            if Some(ancestor) == stop {
                return;
            }
            states_to_enter.insert(ancestor);
            current = self.state_row(ancestor).parent;
        }
    }

    /// The tables of `model`'s state tree.
    pub fn of(model: &SCXMLModel) -> Result<Self, TablesError> {
        // The order the generator sorts states in. The sort is stable over the
        // map's id order, which settles a tie only in a model no parser built.
        let mut ordered: Vec<(&str, &State)> = model
            .states
            .iter()
            .map(|(id, state)| (id.as_str(), state))
            .collect();
        ordered.sort_by_key(|(_, state)| state.document_order);
        fits(ordered.len(), Table::States)?;
        // The order the generated `History` enum declares its variants in.
        let histories: Vec<(&str, &HistoryInfo)> = model
            .history_states
            .iter()
            .map(|(id, info)| (id.as_str(), info))
            .collect();
        fits(histories.len(), Table::Histories)?;

        let names = Names {
            states: ordered.iter().map(|(id, _)| *id).zip(0u16..).collect(),
            histories: histories.iter().map(|(id, _)| *id).zip(0u16..).collect(),
        };

        let compound = ordered
            .iter()
            .filter(|(_, state)| kind_of(state) == StateKind::Compound)
            .count();
        let written: usize = ordered.iter().map(|(_, s)| s.transitions.len()).sum();
        fits(written + compound + histories.len() + 1, Table::Transitions)?;

        // The states, each with its parent.
        let mut states: Vec<StateRow> = Vec::with_capacity(ordered.len());
        for ((id, state), number) in ordered.iter().zip(0u16..) {
            let parent = match state.parent.as_deref() {
                Some(parent) => {
                    let parent = names.state(parent, || format!("the parent of state `{id}`"))?;
                    if parent >= number {
                        return Err(TablesError::NotDocumentOrder {
                            state: (*id).to_string(),
                        });
                    }
                    Some(parent)
                }
                None => None,
            };
            states.push(StateRow {
                id: (*id).to_string(),
                parent,
                kind: kind_of(state),
                initial: None,
                last_descendant: number,
            });
        }

        // A subtree is the run of numbers from its root to its last
        // descendant only if it holds as many states as that run does, and
        // only then are its children where the runtime looks for them. Every
        // child is numbered above its parent (checked above), so a walk from
        // the last state back meets each child before its parent.
        let mut subtree: Vec<usize> = vec![1; states.len()];
        let parents: Vec<Option<u16>> = states.iter().map(|row| row.parent).collect();
        for (index, parent) in parents.iter().enumerate().rev() {
            if let Some(parent) = parent {
                let parent = usize::from(*parent);
                let last = states[index].last_descendant;
                states[parent].last_descendant = states[parent].last_descendant.max(last);
                subtree[parent] += subtree[index];
            }
        }
        for (index, (row, size)) in states.iter().zip(&subtree).enumerate() {
            if usize::from(row.last_descendant) + 1 != index + size {
                return Err(TablesError::NotDocumentOrder {
                    state: row.id.clone(),
                });
            }
        }

        let mut transitions: Vec<TransitionRow> = Vec::new();
        let mut targets: Vec<TargetRef> = Vec::new();

        // Every written transition, by source in `StateId` order.
        for ((id, state), number) in ordered.iter().zip(0u16..) {
            for (index, transition) in state.transitions.iter().enumerate() {
                let referrer = || format!("transition {index} of state `{id}`");
                transitions.push(TransitionRow {
                    source: Some(number),
                    origin: TransitionOrigin::Written {
                        index_in_source: fits(index, Table::Transitions)?,
                    },
                    targets: names.push_targets(&mut targets, &transition.targets, &referrer)?,
                    internal: transition.transition_type == "internal",
                    // docs/SCE_TEST_PROFILE.md §4.4 (P4 step 1), §12.3: the
                    // statement taking a branch of a test component is the
                    // policy's take, run before the microstep's exits, and
                    // no part of the branch's content.
                    has_content: !transition.actions.is_empty(),
                });
            }
        }

        // One initial transition for each compound state.
        for ((id, state), number) in ordered.iter().zip(0u16..) {
            if kind_of(state) != StateKind::Compound {
                continue;
            }
            let referrer = || format!("the initial transition of state `{id}`");
            states[usize::from(number)].initial =
                Some(fits(transitions.len(), Table::Transitions)?);
            transitions.push(TransitionRow {
                source: Some(number),
                origin: TransitionOrigin::Initial,
                targets: names.push_targets(&mut targets, &state.initial_targets, &referrer)?,
                internal: false,
                has_content: !state.initial_transition_actions.is_empty(),
            });
        }

        // One default transition for each `<history>`.
        let mut history_rows: Vec<HistoryRow> = Vec::with_capacity(histories.len());
        for ((id, info), number) in histories.iter().zip(0u16..) {
            let parent = names.state(&info.parent, || format!("the parent of <history> `{id}`"))?;
            let default = fits(transitions.len(), Table::Transitions)?;
            let referrer = || format!("the default transition of <history> `{id}`");
            transitions.push(TransitionRow {
                source: Some(parent),
                origin: TransitionOrigin::HistoryDefault(number),
                targets: names.push_targets(&mut targets, &info.default_targets, &referrer)?,
                internal: false,
                has_content: !info.default_actions.is_empty(),
            });
            history_rows.push(HistoryRow {
                id: (*id).to_string(),
                parent,
                deep: info.history_type == "deep",
                default,
            });
        }

        // The document's own initial transition, last.
        let initial = fits(transitions.len(), Table::Transitions)?;
        let referrer = || "the document's initial transition".to_string();
        transitions.push(TransitionRow {
            source: None,
            origin: TransitionOrigin::Document,
            targets: names.push_targets(&mut targets, &model.initial_targets, &referrer)?,
            internal: false,
            has_content: false,
        });

        Ok(Self {
            states,
            histories: history_rows,
            transitions,
            targets,
            initial,
            bounds: MicrostepBounds::of(model),
        })
    }

    /// The `StateId` of the state `id`.
    pub fn state_id(&self, id: &str) -> Option<u16> {
        let index = self.states.iter().position(|row| row.id == id)?;
        u16::try_from(index).ok()
    }

    /// The `HistoryId` of the `<history>` `id`.
    pub fn history_id(&self, id: &str) -> Option<u16> {
        let index = self.histories.iter().position(|row| row.id == id)?;
        u16::try_from(index).ok()
    }

    /// The `TransitionId` of the `index_in_source`-th transition written in
    /// the state `source_state`.
    pub fn transition_id(&self, source_state: &str, index_in_source: usize) -> Option<u16> {
        let source = self.state_id(source_state)?;
        let index_in_source = u16::try_from(index_in_source).ok()?;
        let index = self.transitions.iter().position(|row| {
            row.source == Some(source)
                && row.origin == TransitionOrigin::Written { index_in_source }
        })?;
        u16::try_from(index).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Transition;
    use crate::parser::SCXMLParser;

    /// `body` as a document of the null data model, parsed and analysed as
    /// the generator receives it.
    fn tables_of(body: &str) -> (SCXMLModel, DocumentTables) {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null"{body}</scxml>"#
        );
        let mut model = SCXMLParser::new()
            .parse_string(&text, "document_tables")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "");
        let tables = DocumentTables::of(&model).expect("tables");
        (model, tables)
    }

    fn row(
        id: &str,
        parent: Option<u16>,
        kind: StateKind,
        initial: Option<u16>,
        last_descendant: u16,
    ) -> StateRow {
        StateRow {
            id: id.to_string(),
            parent,
            kind,
            initial,
            last_descendant,
        }
    }

    /// The child states of `state` as the runtime reads them from the rows:
    /// the next number, then each number past the subtree of the one before,
    /// up to the end of `state`'s subtree.
    fn children_of(tables: &DocumentTables, state: u16) -> Vec<u16> {
        let last = tables.states[usize::from(state)].last_descendant;
        let mut children = Vec::new();
        let mut next = state + 1;
        while next <= last {
            children.push(next);
            next = tables.states[usize::from(next)].last_descendant + 1;
        }
        children
    }

    fn transition(
        source: Option<u16>,
        origin: TransitionOrigin,
        targets: (u16, u16),
        internal: bool,
        has_content: bool,
    ) -> TransitionRow {
        TransitionRow {
            source,
            origin,
            targets: Span {
                start: targets.0,
                len: targets.1,
            },
            internal,
            has_content,
        }
    }

    fn written(index_in_source: u16) -> TransitionOrigin {
        TransitionOrigin::Written { index_in_source }
    }

    #[test]
    fn a_flat_document_numbers_its_states_in_the_order_they_are_written() {
        // Written idle, busy, done: their ids sort busy, done, idle, which is
        // not the order the numbers follow.
        let (model, tables) = tables_of(
            r#" initial="idle">
  <state id="idle"><transition event="go" target="busy"/></state>
  <state id="busy">
    <transition event="back" target="idle"><raise event="again"/></transition>
    <transition event="stay"/>
  </state>
  <final id="done"/>
"#,
        );
        use StateKind::*;
        use TargetRef::State as S;
        assert_eq!(
            tables,
            DocumentTables {
                states: vec![
                    row("idle", None, Atomic, None, 0),
                    row("busy", None, Atomic, None, 1),
                    row("done", None, Final, None, 2),
                ],
                histories: vec![],
                transitions: vec![
                    transition(Some(0), written(0), (0, 1), false, false),
                    transition(Some(1), written(0), (1, 1), false, true),
                    transition(Some(1), written(1), (2, 0), false, false),
                    transition(None, TransitionOrigin::Document, (2, 1), false, false),
                ],
                targets: vec![S(1), S(0), S(0)],
                initial: 3,
                bounds: MicrostepBounds::of(&model),
            }
        );
        assert_eq!(tables.state_id("busy"), Some(1));
        assert_eq!(tables.state_id("nowhere"), None);
        assert_eq!(tables.transition_id("busy", 1), Some(2));
        assert_eq!(tables.transition_id("busy", 2), None);
        assert_eq!(tables.transition_id("done", 0), None);
    }

    /// docs/SCE_TEST_PROFILE.md §4.4 (P4 step 1), §12.3: a branch of a test
    /// component, lowered for generation, has content only where the document
    /// wrote some: the statement taking it is the policy's take, which runs
    /// before the microstep's exits and is no part of the content.
    #[test]
    fn a_branch_of_a_test_component_has_content_only_where_some_is_written() {
        let (mut model, tables) = tables_of(
            r#" initial="idle">
  <state id="idle"><transition event="go" target="done"/></state>
  <final id="done"/>
"#,
        );
        let written = tables.transition_id("idle", 0).expect("the transition") as usize;
        assert!(!tables.transitions[written].has_content);
        model.states.get_mut("idle").expect("idle").transitions[0].snapshot_branch =
            Some(crate::test_component::snapshot::SnapshotBranch::Timeout {
                timer: "patience".to_string(),
            });
        let tables = DocumentTables::of(&model).expect("tables");
        assert!(!tables.transitions[written].has_content);
        model.states.get_mut("idle").expect("idle").transitions[0]
            .actions
            .push(crate::model::Action::default());
        let tables = DocumentTables::of(&model).expect("tables");
        assert!(tables.transitions[written].has_content);
    }

    #[test]
    fn a_compound_state_has_its_initial_transition_after_every_written_one() {
        // `reset` is internal and targets a child, so the analyzer keeps it
        // internal; `leave` is written internal and targets a state outside,
        // so it is external, and the row says what the analyzer decided.
        let (model, tables) = tables_of(
            r#">
  <state id="outer">
    <initial><transition target="second"><raise event="entered"/></transition></initial>
    <transition event="reset" type="internal" target="first"/>
    <transition event="leave" type="internal" target="gone"/>
    <state id="first"><transition event="next" target="second"/></state>
    <state id="second"/>
  </state>
  <final id="gone"/>
"#,
        );
        use StateKind::*;
        use TargetRef::State as S;
        assert_eq!(
            tables,
            DocumentTables {
                states: vec![
                    row("outer", None, Compound, Some(3), 2),
                    row("first", Some(0), Atomic, None, 1),
                    row("second", Some(0), Atomic, None, 2),
                    row("gone", None, Final, None, 3),
                ],
                histories: vec![],
                transitions: vec![
                    transition(Some(0), written(0), (0, 1), true, false),
                    transition(Some(0), written(1), (1, 1), false, false),
                    transition(Some(1), written(0), (2, 1), false, false),
                    transition(Some(0), TransitionOrigin::Initial, (3, 1), false, true),
                    transition(None, TransitionOrigin::Document, (4, 1), false, false),
                ],
                targets: vec![S(1), S(3), S(2), S(2), S(0)],
                initial: 4,
                bounds: MicrostepBounds::of(&model),
            }
        );
        assert_eq!(tables.transition_id("outer", 1), Some(1));
        assert_eq!(tables.transition_id("first", 0), Some(2));
        assert_eq!(children_of(&tables, 0), [1u16, 2]);
        assert!(children_of(&tables, 3).is_empty());
    }

    /// ADR 0135: the candidate rows list, for each atomic state and each event,
    /// the written transitions the selection tries from it, in order: the
    /// state's own as written, then each ancestor's. A state that is not
    /// atomic, and an event that enables nothing from a state, have no cell.
    #[test]
    fn an_atomic_states_candidates_are_its_own_transitions_then_its_ancestors() {
        let (model, tables) = tables_of(
            r#" initial="first">
  <state id="outer">
    <transition event="tick" target="gone"/>
    <transition event="go" target="first"/>
    <state id="first">
      <transition event="tick" target="second"/>
      <transition target="second"/>
    </state>
    <state id="second"/>
  </state>
  <state id="gone"/>
"#,
        );
        // `go` is 0, `tick` 1 and the null event 2; `outer`'s rows are 0
        // (`tick`) and 1 (`go`), `first`'s 2 (`tick`) and 3 (eventless).
        let selection = tables
            .selection(&model, &["go", "tick"])
            .expect("selection");
        let cell = |event: u16, candidates: &[u16]| CandidateCell {
            event,
            candidates: candidates.to_vec(),
        };
        assert_eq!(
            tables.candidates(&selection, 2),
            vec![
                vec![],
                vec![cell(0, &[1]), cell(1, &[2, 0]), cell(2, &[3])],
                vec![cell(0, &[1]), cell(1, &[0])],
                vec![],
            ]
        );
    }

    /// ADR 0125: a document with no `<history>`, no `<parallel>` and no
    /// transition of more than one target fixes its microsteps' sets, and each
    /// transition's entry path is what Appendix D's computeEntrySet enters for
    /// it alone, in entry order: the ancestors below its domain, its target,
    /// and down the initial transitions, entered by default where the target,
    /// or a state the walk down enters, is a compound state.
    #[test]
    fn a_document_that_fixes_its_sets_has_the_entry_path_of_each_transition() {
        // The document of the test above: `reset` is internal and stays below
        // `outer`, `leave` leaves it, `next` moves between its children, and
        // the document's initial transition enters it by default.
        let (_, tables) = tables_of(
            r#">
  <state id="outer">
    <initial><transition target="second"><raise event="entered"/></transition></initial>
    <transition event="reset" type="internal" target="first"/>
    <transition event="leave" type="internal" target="gone"/>
    <state id="first"><transition event="next" target="second"/></state>
    <state id="second"/>
  </state>
  <final id="gone"/>
"#,
        );
        assert!(tables.fixes_its_sets());
        let step = |state: u16, by_default: bool| PathStep { state, by_default };
        assert_eq!(
            tables.entry_paths(),
            Some(vec![
                vec![step(1, false)],
                vec![step(3, false)],
                vec![step(2, false)],
                // `outer`'s initial transition, which no microstep takes.
                vec![],
                vec![step(0, true), step(2, false)],
            ])
        );
    }

    /// ADR 0125: with a `<parallel>`, a `<history>` or a transition of more
    /// than one target, a transition's sets are not one path its row could
    /// hold, and the general walk computes them.
    #[test]
    fn a_document_with_a_parallel_a_history_or_a_target_set_has_no_entry_paths() {
        for body in [
            r#" initial="p"><parallel id="p"><state id="a"/><state id="b"/></parallel>"#,
            r#" initial="s"><state id="s"><history id="h"><transition target="s1"/></history><state id="s1"/></state>"#,
            r#" initial="s"><state id="s"><transition event="go" target="s1 s2"/><state id="s1"/><state id="s2"/></state>"#,
        ] {
            let (_, tables) = tables_of(body);
            assert!(!tables.fixes_its_sets(), "{body}");
            assert_eq!(tables.entry_paths(), None, "{body}");
        }
    }

    #[test]
    fn histories_are_numbered_by_id_and_children_follow_from_the_subtrees() {
        // machine (compound, initial is the history `resume`)
        //   resume: deep history of machine, with content
        //   panel (parallel)
        //     regions: shallow history of panel
        //     everything: deep history of panel
        //     left > l1 l2
        //     right
        //   off, whose transition targets `resume`
        let (model, tables) = tables_of(
            r#" initial="machine">
  <state id="machine" initial="resume">
    <history id="resume" type="deep"><transition target="panel"><raise event="restored"/></transition></history>
    <parallel id="panel">
      <history id="regions" type="shallow"><transition target="left right"/></history>
      <history id="everything" type="deep"><transition target="l2 right"/></history>
      <state id="left">
        <state id="l1"><transition event="flip" target="l2"/></state>
        <state id="l2"/>
      </state>
      <state id="right"/>
    </parallel>
    <state id="off"><transition event="on" target="resume"/></state>
  </state>
"#,
        );
        use StateKind::*;
        use TargetRef::{History as H, State as S};
        // The largest configuration is machine, panel, left, a leaf of left
        // and right.
        assert_eq!(tables.bounds.configuration, 5);
        assert_eq!(
            tables,
            DocumentTables {
                states: vec![
                    row("machine", None, Compound, Some(2), 6),
                    row("panel", Some(0), Parallel, None, 5),
                    row("left", Some(1), Compound, Some(3), 4),
                    row("l1", Some(2), Atomic, None, 3),
                    row("l2", Some(2), Atomic, None, 4),
                    row("right", Some(1), Atomic, None, 5),
                    row("off", Some(0), Atomic, None, 6),
                ],
                histories: vec![
                    HistoryRow {
                        id: "everything".to_string(),
                        parent: 1,
                        deep: true,
                        default: 4,
                    },
                    HistoryRow {
                        id: "regions".to_string(),
                        parent: 1,
                        deep: false,
                        default: 5,
                    },
                    HistoryRow {
                        id: "resume".to_string(),
                        parent: 0,
                        deep: true,
                        default: 6,
                    },
                ],
                transitions: vec![
                    transition(Some(3), written(0), (0, 1), false, false),
                    transition(Some(6), written(0), (1, 1), false, false),
                    transition(Some(0), TransitionOrigin::Initial, (2, 1), false, false),
                    transition(Some(2), TransitionOrigin::Initial, (3, 1), false, false),
                    transition(
                        Some(1),
                        TransitionOrigin::HistoryDefault(0),
                        (4, 2),
                        false,
                        false
                    ),
                    transition(
                        Some(1),
                        TransitionOrigin::HistoryDefault(1),
                        (6, 2),
                        false,
                        false
                    ),
                    transition(
                        Some(0),
                        TransitionOrigin::HistoryDefault(2),
                        (8, 1),
                        false,
                        true
                    ),
                    transition(None, TransitionOrigin::Document, (9, 1), false, false),
                ],
                targets: vec![S(4), H(2), H(2), S(3), S(4), S(5), S(2), S(5), S(1), S(0),],
                initial: 7,
                bounds: MicrostepBounds::of(&model),
            }
        );
        assert_eq!(tables.history_id("resume"), Some(2));
        assert_eq!(tables.history_id("machine"), None);
        // No row lists a state's children: machine's are panel and, past
        // panel's subtree, off; panel's regions are left and, past left's
        // subtree, right; a history is none of them.
        for (state, children) in [(0u16, vec![1u16, 6]), (1, vec![2, 5]), (2, vec![3, 4])] {
            assert_eq!(children_of(&tables, state), children, "children of {state}");
            let id = &tables.states[usize::from(state)].id;
            let named: Vec<&str> = children
                .iter()
                .map(|child| tables.states[usize::from(*child)].id.as_str())
                .collect();
            assert_eq!(named, model.states[id].children, "children of `{id}`");
        }
        for leaf in [3, 4, 5, 6] {
            assert!(children_of(&tables, leaf).is_empty(), "{leaf} is a leaf");
        }
    }

    #[test]
    fn a_document_with_no_states_has_only_its_own_initial_transition() {
        let model = SCXMLModel::default();
        assert_eq!(
            DocumentTables::of(&model),
            Ok(DocumentTables {
                states: vec![],
                histories: vec![],
                transitions: vec![transition(
                    None,
                    TransitionOrigin::Document,
                    (0, 0),
                    false,
                    false
                )],
                targets: vec![],
                initial: 0,
                bounds: MicrostepBounds::of(&model),
            })
        );
    }

    /// A model of the given states, `(id, parent, document_order)`, built
    /// without a parser so that its numbering can be wrong.
    fn model_of(states: &[(&str, Option<&str>, u32)]) -> SCXMLModel {
        let mut model = SCXMLModel::default();
        for (id, parent, document_order) in states {
            model.states.insert(
                (*id).to_string(),
                State {
                    id: (*id).to_string(),
                    parent: parent.map(str::to_string),
                    document_order: *document_order,
                    ..State::default()
                },
            );
        }
        model
    }

    #[test]
    fn a_state_numbered_before_its_parent_is_refused() {
        let model = model_of(&[("a1", Some("a"), 0), ("a", None, 1)]);
        assert_eq!(
            DocumentTables::of(&model),
            Err(TablesError::NotDocumentOrder {
                state: "a1".to_string()
            })
        );
    }

    #[test]
    fn a_subtree_split_by_a_state_outside_it_is_refused() {
        // b sits between a and a's child a1.
        let model = model_of(&[("a", None, 0), ("b", None, 1), ("a1", Some("a"), 2)]);
        assert_eq!(
            DocumentTables::of(&model),
            Err(TablesError::NotDocumentOrder {
                state: "a".to_string()
            })
        );
    }

    #[test]
    fn a_reference_to_nothing_is_refused_with_who_made_it() {
        let mut model = model_of(&[("a", None, 0)]);
        model
            .states
            .get_mut("a")
            .expect("a")
            .transitions
            .push(Transition {
                targets: vec!["ghost".to_string()],
                ..Transition::default()
            });
        assert_eq!(
            DocumentTables::of(&model),
            Err(TablesError::Unknown {
                referrer: "transition 0 of state `a`".to_string(),
                id: "ghost".to_string()
            })
        );

        let orphan = model_of(&[("a", Some("nowhere"), 0)]);
        assert_eq!(
            DocumentTables::of(&orphan),
            Err(TablesError::Unknown {
                referrer: "the parent of state `a`".to_string(),
                id: "nowhere".to_string()
            })
        );

        let mut stray = model_of(&[("a", None, 0)]);
        stray.history_states.insert(
            "h".to_string(),
            HistoryInfo {
                parent: "gone".to_string(),
                history_type: "shallow".to_string(),
                ..HistoryInfo::default()
            },
        );
        assert_eq!(
            DocumentTables::of(&stray),
            Err(TablesError::Unknown {
                referrer: "the parent of <history> `h`".to_string(),
                id: "gone".to_string()
            })
        );
    }

    #[test]
    fn a_count_past_what_its_table_numbers_names_its_table() {
        for (table, max) in [
            (Table::States, MAX_IDS),
            (Table::Histories, MAX_IDS),
            (Table::Transitions, MAX_IDS),
            (Table::Targets, MAX_TARGETS),
        ] {
            assert_eq!(table.max_rows(), max, "{table}");
            assert_eq!(fits(max, table), Ok(max as u16), "{table}");
            assert_eq!(
                fits(max + 1, table),
                Err(TablesError::TooMany {
                    table,
                    count: max + 1
                })
            );
        }
        // Every id fits the 14 bits a runtime row gives it, and none is the
        // largest 14-bit number, which stands for an absent state or transition.
        assert_eq!(MAX_IDS, (1 << 14) - 1);
        let message = TablesError::TooMany {
            table: Table::Transitions,
            count: 40_000,
        }
        .to_string();
        assert!(message.contains("40000 transitions"), "{message}");
        assert!(message.contains("16383"), "{message}");
        let message = TablesError::TooMany {
            table: Table::Targets,
            count: 70_000,
        }
        .to_string();
        assert!(message.contains("70000 transition targets"), "{message}");
        assert!(message.contains("65535"), "{message}");
    }

    #[test]
    fn a_document_of_more_states_than_ids_is_refused_for_its_states() {
        let mut model = SCXMLModel::default();
        for order in 0..=(MAX_IDS as u32) {
            let id = format!("s{order}");
            model.states.insert(
                id.clone(),
                State {
                    id,
                    document_order: order,
                    ..State::default()
                },
            );
        }
        assert_eq!(
            DocumentTables::of(&model),
            Err(TablesError::TooMany {
                table: Table::States,
                count: MAX_IDS + 1
            })
        );
    }
}
