// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a document with a `<parallel>` or a `<history>`, whose
//! configuration is more than one path down the tree (docs/adr/0168, stage 3).
//!
//! The configuration of such a document is a set of states, which the
//! printed body keeps as a bit set, one bit per `StateId`, and what each
//! `<history>` recorded is a set of the same kind. Everything Appendix D
//! computes of a microstep that depends on the document alone is computed
//! here, by Appendix D's own procedures over the document's tables: which
//! transitions each atomic state asks for each event, in the order asked;
//! which pairs of transitions two states active together can select conflict,
//! and which of the two wins; what each transition exits (every active state
//! below its domain) and enters, the states its targets enter with their
//! default completions, the ancestors below the domain and the regions of a
//! `<parallel>` among them, and which compound states are entered by default;
//! what each `<history>` records; and isInFinalState of each compound state
//! and `<parallel>` as a test of bits. What depends on the run is left to the
//! printed body: which atomic states are active, what the guards answer, and
//! what a `<history>` recorded, which decides what a transition to it enters
//! below its parent ([`PlanRestore`]).
//!
//! A document is of the class where stage 2 admits its model ([`judge_model`])
//! and where every domain is a fact of the document: a transition to a
//! `<history>` whose source lies below the history's parent has a domain that
//! depends on what the history recorded, and is refused by name, as are the
//! shapes this plan does not reduce to one history per transition
//! ([`RefusedConfiguration`]).

use std::collections::{BTreeMap, BTreeSet};

use super::{
    finals_of, forwards, invoking_states, is_guarded, judge_model, keeps_time, OutsideClass,
    PlanFinal,
};
use crate::document_tables::{
    DocumentTables, Selection, StateKind, TargetRef, TransitionOrigin, TransitionRow,
};
use crate::model::SCXMLModel;

/// The most states, and the most `<history>` elements, a document of the
/// class has: the bits of the widest set the printed body keeps, a `u128`.
pub const MOST_BITS: usize = 128;

/// The machine of a document with a `<parallel>` or a `<history>`, as its
/// printed body takes each event (docs/adr/0168, stage 3). Every set of states
/// is a `u128` of one bit per `StateId`, and every set of `<history>`
/// elements one of one bit per `HistoryId`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredPlan {
    /// The bits of the unsigned integer the printed body keeps a set in: the
    /// fewest of 8, 16, 32, 64 and 128 that hold a bit for every state and
    /// every `<history>`.
    pub width: u32,
    /// The atomic states, `<final>`s among them: those a configuration's
    /// current state is read from.
    pub atomic: u128,
    /// The `<final>` children of the `<scxml>` element, whose entry ends the
    /// run.
    pub top_finals: u128,
    /// The entry into the initial configuration: what the document's own
    /// initial transition enters, which exits nothing and runs no content.
    pub initial: PlanEntry,
    /// The selection: each event some atomic state answers, the null event
    /// among them, in ascending order, with what each asks.
    pub cells: Vec<ConfiguredCell>,
    /// Every transition a selection can enable, in `TransitionId` order: what
    /// its microstep does.
    pub transitions: Vec<PlanTransition>,
    /// The conflicts of Appendix D's removeConflictingTransitions between two
    /// transitions two atomic states active together can enable for one
    /// event, each ordered pair once, in ascending order: a pair not listed is
    /// apart.
    pub conflicts: Vec<PlanConflict>,
    /// Every `<history>`, by `HistoryId`.
    pub histories: Vec<PlanHistory>,
    /// Appendix D's isInFinalState of every compound state and `<parallel>`,
    /// in document order.
    pub in_final: Vec<PlanInFinal>,
    /// The most transitions one selection enables: the most atomic states one
    /// configuration holds.
    pub capacity: usize,
    /// As [`EffectPlan::keeps_time`](super::EffectPlan::keeps_time).
    pub keeps_time: bool,
    /// As [`EffectPlan::macrostep`](super::EffectPlan::macrostep).
    pub macrostep: bool,
    /// As [`EffectPlan::finals`](super::EffectPlan::finals), the `<parallel>`
    /// a `<final>` may complete among what its entry does.
    pub finals: Vec<PlanFinal>,
    /// As [`EffectPlan::keeps_done_data`](super::EffectPlan::keeps_done_data).
    pub keeps_done_data: bool,
    /// As [`EffectPlan::invoking`](super::EffectPlan::invoking).
    pub invoking: Vec<u16>,
    /// As [`EffectPlan::autoforward`](super::EffectPlan::autoforward).
    pub autoforward: bool,
}

/// One event, and what each atomic state that answers it asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredCell {
    /// The event's number, the null event's for the eventless selection.
    pub event: u16,
    /// Each atomic state that answers the event, in document order: the order
    /// Appendix D's selection asks the states of a configuration in.
    pub asks: Vec<ConfiguredAsk>,
}

/// What one atomic state asks for one event when it is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredAsk {
    /// The atomic state's `StateId`.
    pub state: u16,
    /// The candidates it asks, in the order asked: its own transitions the
    /// event enables, then each ancestor's, outward, up to the first with no
    /// guard, which holds and ends its walk. The first whose guard holds is
    /// enabled.
    pub candidates: Vec<ConfiguredCandidate>,
}

/// One transition an atomic state asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfiguredCandidate {
    /// Its `TransitionId`.
    pub transition: u16,
    /// Whether it carries a guard ([`is_guarded`]). One without holds.
    pub guarded: bool,
}

/// What a transition a selection can enable does in a microstep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTransition {
    /// Its `TransitionId`.
    pub transition: u16,
    /// The `StateId` of the state it is written in.
    pub source: u16,
    /// Its position among that state's own transitions in document order: the
    /// row of the emitted transition table an observer is told (docs/adr/0089).
    pub index_in_source: u16,
    /// Whether it carries content, which runs in selection order between the
    /// exits and the entries.
    pub content: bool,
    /// Its exit scope: every state it exits when the state is active, the
    /// states below its domain, every state when its domain is the `<scxml>`
    /// element, none when it has no target.
    pub exits: u128,
    /// What it enters.
    pub entry: TransitionEntry,
}

/// What a transition enters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionEntry {
    /// Nothing: it has no target.
    Nothing,
    /// What its targets enter, a fact of the document.
    Fixed(PlanEntry),
    /// What its one target, the `<history>` numbered `history`, enters: with
    /// nothing recorded, `default`, its default transition's entry, whose
    /// content it owes; with a record, `above`, what it enters outside the
    /// history's parent, and below the parent what the record restores
    /// ([`PlanHistory::restore`]).
    History {
        /// The `<history>`'s `HistoryId`.
        history: u16,
        /// The entry with nothing recorded.
        default: PlanEntry,
        /// The entry outside the history's parent with a record; its
        /// `from` is the parent's proper descendants, which the current
        /// state is read from.
        above: PlanEntry,
    },
}

/// What one transition enters, in Appendix D's computeEntrySet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanEntry {
    /// The states it enters.
    pub enter: u128,
    /// The compound states among them entered by default, whose initial
    /// transition's content runs after their `<onentry>`.
    pub by_default: u128,
    /// The `<history>` elements, by `HistoryId`, whose default transition's
    /// content runs after their parent's entry.
    pub owed: u128,
    /// The states the machine's current state is read from afterwards: the
    /// subtree of its first effective target, whose first active atomic state
    /// it is.
    pub from: u128,
}

/// One ordered pair of conflicting transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlanConflict {
    /// The `TransitionId` of the transition kept so far.
    pub kept: u16,
    /// The `TransitionId` of the later candidate.
    pub candidate: u16,
    /// Whether the kept one preempts the candidate: the candidate's source
    /// does not lie below the kept one's. Otherwise the kept one is removed.
    pub kept_wins: bool,
}

/// One `<history>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanHistory {
    /// Its `HistoryId`.
    pub history: u16,
    /// The `StateId` of the state it is declared in.
    pub parent: u16,
    /// Whether it records the deep configuration.
    pub deep: bool,
    /// The states it records of those active as its parent is exited: the
    /// parent's children for a shallow history, the atomic states below it for
    /// a deep one.
    pub records: u128,
    /// What a transition to it enters below its parent when it recorded
    /// something: each step whose `when` meets the record enters its states.
    pub restore: Vec<PlanRestore>,
}

/// One step of what a record restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanRestore {
    /// The states the record must hold one of: a state below the parent and
    /// its descendants, for a deep record, which enters that state when it
    /// leads to it; a child of the parent, for a shallow one.
    pub when: u128,
    /// The states entered.
    pub enter: u128,
    /// The compound states among them entered by default.
    pub by_default: u128,
}

/// Appendix D's isInFinalState of one compound state or `<parallel>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanInFinal {
    /// Its `StateId`.
    pub state: u16,
    /// The sets a configuration must meet each of for the state to be in a
    /// final state: the `<final>` children of the state, or of each compound
    /// region a chain of `<parallel>`s leads to from it. `None` where it
    /// never is: a region that is atomic, or a compound state with no
    /// `<final>` child.
    pub groups: Option<Vec<u128>>,
}

/// What keeps a document with a `<parallel>` or a `<history>` out of the
/// compiled class (docs/adr/0168, stage 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusedConfiguration {
    /// More states or `<history>` elements than the widest set holds.
    TooWide {
        /// How many it has, the more numerous of the two.
        count: usize,
    },
    /// A transition targets a `<history>` of a state its source lies below:
    /// its domain depends on what the history recorded.
    HistoryBelowSource {
        /// The state the transition is written in.
        state: String,
        /// Its position among that state's transitions.
        index: usize,
    },
    /// A transition names a `<history>` among other targets.
    HistoryAmongTargets {
        /// The state the transition is written in.
        state: String,
        /// Its position among that state's transitions.
        index: usize,
    },
    /// The initial transition of a compound state or of the document, or a
    /// `<history>`'s default transition, targets a `<history>` or a state
    /// outside what it enters.
    UnfixedDefault {
        /// The state the transition belongs to, `<scxml>` for the document's.
        state: String,
    },
}

impl std::fmt::Display for RefusedConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooWide { count } => write!(
                f,
                "it has {count} states or <history> elements, and a configuration's set holds \
                 {MOST_BITS}"
            ),
            Self::HistoryBelowSource { state, index } => write!(
                f,
                "transition {index} of state `{state}` targets a <history> of a state it lies \
                 below, whose domain depends on what the history recorded"
            ),
            Self::HistoryAmongTargets { state, index } => write!(
                f,
                "transition {index} of state `{state}` names a <history> among other targets"
            ),
            Self::UnfixedDefault { state } => write!(
                f,
                "the initial or default transition of `{state}` targets a <history> or a state \
                 outside what it enters"
            ),
        }
    }
}

impl ConfiguredPlan {
    /// The plan of `model`'s machine, made from `tables`, the model's tables
    /// ([`DocumentTables::of`]), and `selection`, their selection rows over
    /// the events the machine numbers, whose null event is `null_event`; or
    /// why the document is not of the compiled class.
    ///
    /// The model's part of the class is stage 2's, judged by the same
    /// function. The tables' part is the runtime's
    /// `DocumentTables::configured_class` (a `<history>` or a `<parallel>`,
    /// and selection rows) and what [`RefusedConfiguration`] names. Any
    /// document can be planned so; [`Plan::of`](super::Plan::of) plans one
    /// with neither a `<parallel>` nor a `<history>` by
    /// [`EffectPlan::of`](super::EffectPlan::of).
    pub fn of(
        model: &SCXMLModel,
        tables: &DocumentTables,
        selection: &Selection,
        null_event: u16,
    ) -> Result<Self, OutsideClass> {
        let count = tables.states.len().max(tables.histories.len());
        if count > MOST_BITS {
            return Err(OutsideClass::Configuration(RefusedConfiguration::TooWide {
                count,
            }));
        }
        let tree = Tree { tables };
        tree.judge()?;
        let internal_depth = judge_model(model, false)?;

        let mut cells: BTreeMap<u16, Vec<ConfiguredAsk>> = BTreeMap::new();
        let mut enabled: BTreeSet<u16> = BTreeSet::new();
        for (number, state_cells) in tables.candidates(selection, null_event).iter().enumerate() {
            let Ok(state) = u16::try_from(number) else {
                continue;
            };
            for cell in state_cells {
                let mut candidates: Vec<ConfiguredCandidate> = Vec::new();
                for &transition in &cell.candidates {
                    let guarded = is_guarded(model, tables, transition);
                    candidates.push(ConfiguredCandidate {
                        transition,
                        guarded,
                    });
                    enabled.insert(transition);
                    // A transition with no guard holds, so the state asks
                    // nothing after it.
                    if !guarded {
                        break;
                    }
                }
                cells
                    .entry(cell.event)
                    .or_default()
                    .push(ConfiguredAsk { state, candidates });
            }
        }
        let cells: Vec<ConfiguredCell> = cells
            .into_iter()
            .map(|(event, asks)| ConfiguredCell { event, asks })
            .collect();

        let mut transitions: Vec<PlanTransition> = Vec::with_capacity(enabled.len());
        let mut domains: BTreeMap<u16, Option<Option<u16>>> = BTreeMap::new();
        for &transition in &enabled {
            let row = tree.row_of(transition);
            let (TransitionOrigin::Written { index_in_source }, Some(source)) =
                (row.origin, row.source)
            else {
                return Err(OutsideClass::NotRowWalk);
            };
            let (domain, entry) = tree.transition_entry(transition);
            domains.insert(transition, domain);
            transitions.push(PlanTransition {
                transition,
                source,
                index_in_source,
                content: row.has_content,
                exits: match domain {
                    None => 0,
                    Some(None) => tree.all(),
                    Some(Some(domain)) => tree.below(domain),
                },
                entry,
            });
        }
        let conflicts = tree.conflicts(&cells, &domains);
        let initial = match tree.transition_entry(tables.initial) {
            (_, TransitionEntry::Fixed(entry)) => entry,
            _ => PlanEntry::default(),
        };
        let histories = (0..tables.histories.len())
            .filter_map(|history| u16::try_from(history).ok())
            .map(|history| tree.history(history))
            .collect();
        let in_final = (0..tables.states.len())
            .filter_map(|state| u16::try_from(state).ok())
            .filter(|&state| matches!(tree.kind(state), StateKind::Compound | StateKind::Parallel))
            .map(|state| PlanInFinal {
                state,
                groups: tree.final_groups(state),
            })
            .collect();
        let eventless = cells.iter().any(|cell| cell.event == null_event);
        let finals = finals_of(model, tables)?;
        let keeps_done_data = finals
            .iter()
            .any(|plan_final| plan_final.donedata && plan_final.done_of.is_none());
        let invoking = invoking_states(model, tables);
        let invokes = !invoking.is_empty();
        Ok(Self {
            width: [8, 16, 32, 64]
                .into_iter()
                .find(|&bits| count <= bits as usize)
                .unwrap_or(128),
            atomic: tree.matching(|kind| matches!(kind, StateKind::Atomic | StateKind::Final)),
            top_finals: tree.top_finals(),
            initial,
            cells,
            transitions,
            conflicts,
            histories,
            in_final,
            capacity: tables.bounds.enabled.max(1),
            keeps_time: keeps_time(model) || invokes,
            macrostep: eventless || internal_depth > 0 || invokes,
            finals,
            keeps_done_data,
            invoking,
            autoforward: forwards(model),
        })
    }

    /// What the transition numbered `transition` does in a microstep, when a
    /// selection can enable it.
    pub fn transition(&self, transition: u16) -> Option<&PlanTransition> {
        self.transitions
            .iter()
            .find(|plan| plan.transition == transition)
    }

    /// The `<final>` whose `StateId` is `state`, when its entry does more
    /// than its `<onentry>`.
    pub fn final_entry(&self, state: u16) -> Option<&PlanFinal> {
        self.finals.iter().find(|plan| plan.state == state)
    }

    /// Whether the pair (`kept`, `candidate`) conflicts, and if so whether
    /// the kept one wins.
    pub fn conflict(&self, kept: u16, candidate: u16) -> Option<bool> {
        self.conflicts
            .iter()
            .find(|pair| pair.kept == kept && pair.candidate == candidate)
            .map(|pair| pair.kept_wins)
    }
}

/// The bit of the state, or the `<history>`, numbered `id`.
fn bit(id: u16) -> u128 {
    1u128 << id
}

/// The states numbered `first` to `last`, both included.
fn range(first: u16, last: u16) -> u128 {
    let up_to_last = if last >= 127 {
        u128::MAX
    } else {
        (1u128 << (last + 1)) - 1
    };
    up_to_last & !(bit(first) - 1)
}

/// The numbers whose bits `set` holds, in ascending order.
pub fn members(set: u128) -> impl Iterator<Item = u16> {
    (0..128u16).filter(move |&id| set & bit(id) != 0)
}

/// Appendix D's procedures over the tables of a document of at most
/// [`MOST_BITS`] states, each set a `u128`.
struct Tree<'t> {
    tables: &'t DocumentTables,
}

/// What Appendix D's computeEntrySet gathers for one transition.
#[derive(Debug, Clone, Copy, Default)]
struct Gathered {
    enter: u128,
    by_default: u128,
    owed: u128,
}

impl Tree<'_> {
    fn kind(&self, state: u16) -> StateKind {
        self.tables.states[usize::from(state)].kind
    }

    fn parent(&self, state: u16) -> Option<u16> {
        self.tables.states[usize::from(state)].parent
    }

    fn last(&self, state: u16) -> u16 {
        self.tables.states[usize::from(state)].last_descendant
    }

    fn row_of(&self, transition: u16) -> &TransitionRow {
        &self.tables.transitions[usize::from(transition)]
    }

    fn targets(&self, transition: u16) -> &[TargetRef] {
        &self.tables.targets[self.row_of(transition).targets.range()]
    }

    /// Every state.
    fn all(&self) -> u128 {
        match u16::try_from(self.tables.states.len()) {
            Ok(0) | Err(_) => 0,
            Ok(count) => range(0, count - 1),
        }
    }

    /// The states of the kinds `pick` answers for.
    fn matching(&self, pick: impl Fn(StateKind) -> bool) -> u128 {
        self.tables
            .states
            .iter()
            .enumerate()
            .filter(|(_, row)| pick(row.kind))
            .filter_map(|(number, _)| u16::try_from(number).ok())
            .fold(0, |set, state| set | bit(state))
    }

    /// The `<final>` children of the `<scxml>` element.
    fn top_finals(&self) -> u128 {
        self.tables
            .states
            .iter()
            .enumerate()
            .filter(|(_, row)| row.kind == StateKind::Final && row.parent.is_none())
            .filter_map(|(number, _)| u16::try_from(number).ok())
            .fold(0, |set, state| set | bit(state))
    }

    /// `state` and every state below it.
    fn subtree(&self, state: u16) -> u128 {
        range(state, self.last(state))
    }

    /// Every state below `state`.
    fn below(&self, state: u16) -> u128 {
        self.subtree(state) & !bit(state)
    }

    fn is_descendant(&self, state: u16, ancestor: u16) -> bool {
        ancestor < state && state <= self.last(ancestor)
    }

    /// The child states of `state`, in document order: the first is the
    /// number after it, each further one the number after the subtree of the
    /// one before.
    fn children(&self, state: u16) -> Vec<u16> {
        let last = self.last(state);
        let mut children = Vec::new();
        let mut child = state + 1;
        while child <= last {
            children.push(child);
            child = self.last(child) + 1;
        }
        children
    }

    /// The written transition `transition`'s source id and position, for a
    /// refusal that names it.
    fn written(&self, transition: u16) -> (String, usize) {
        let row = self.row_of(transition);
        let state = row
            .source
            .map(|source| self.tables.states[usize::from(source)].id.clone())
            .unwrap_or_default();
        let index = match row.origin {
            TransitionOrigin::Written { index_in_source } => usize::from(index_in_source),
            _ => 0,
        };
        (state, index)
    }

    /// The tables' part of the class: every domain a fact of the document,
    /// every target of a transition no microstep takes inside what it enters,
    /// one `<history>` per transition that names one.
    fn judge(&self) -> Result<(), OutsideClass> {
        let refused = |refusal| Err(OutsideClass::Configuration(refusal));
        for (number, row) in self.tables.transitions.iter().enumerate() {
            let Ok(transition) = u16::try_from(number) else {
                continue;
            };
            let targets = self.targets(transition);
            let history = targets.iter().find_map(|target| match target {
                TargetRef::History(history) => Some(*history),
                TargetRef::State(_) => None,
            });
            match row.origin {
                TransitionOrigin::Written { .. } => {
                    let Some(history) = history else {
                        continue;
                    };
                    let (state, index) = self.written(transition);
                    if targets.len() > 1 {
                        return refused(RefusedConfiguration::HistoryAmongTargets { state, index });
                    }
                    let parent = self.tables.histories[usize::from(history)].parent;
                    if row
                        .source
                        .is_some_and(|source| self.is_descendant(source, parent))
                    {
                        return refused(RefusedConfiguration::HistoryBelowSource { state, index });
                    }
                }
                origin => {
                    // What the transition enters lies below the state it
                    // belongs to: a compound state's children, a history's
                    // parent's descendants. The document's enters anything.
                    let within = match origin {
                        TransitionOrigin::Initial => row.source,
                        TransitionOrigin::HistoryDefault(history) => self
                            .tables
                            .histories
                            .get(usize::from(history))
                            .map(|row| row.parent),
                        _ => None,
                    };
                    let outside = targets.iter().any(|target| match *target {
                        TargetRef::History(_) => true,
                        TargetRef::State(state) => {
                            within.is_some_and(|within| !self.is_descendant(state, within))
                        }
                    });
                    if outside {
                        let state = row
                            .source
                            .map(|source| self.tables.states[usize::from(source)].id.clone())
                            .unwrap_or_else(|| "<scxml>".to_string());
                        return refused(RefusedConfiguration::UnfixedDefault { state });
                    }
                }
            }
        }
        Ok(())
    }

    /// addDescendantStatesToEnter of the state `state`.
    fn descend(&self, state: u16, gathered: &mut Gathered) {
        gathered.enter |= bit(state);
        match self.kind(state) {
            StateKind::Compound => {
                // A compound state entered as a target is entered by default,
                // and its initial transition names what it enters.
                gathered.by_default |= bit(state);
                let Some(initial) = self.tables.states[usize::from(state)].initial else {
                    return;
                };
                let targets = self.state_targets(initial);
                for &target in &targets {
                    self.descend(target, gathered);
                }
                for &target in &targets {
                    self.ascend(target, Some(state), gathered);
                }
            }
            StateKind::Parallel => self.regions(state, gathered),
            StateKind::Atomic | StateKind::Final => {}
        }
    }

    /// The targets of `transition` that name states: every one of a
    /// transition no microstep takes, which [`judge`](Self::judge) holds.
    fn state_targets(&self, transition: u16) -> Vec<u16> {
        self.targets(transition)
            .iter()
            .filter_map(|target| match *target {
                TargetRef::State(state) => Some(state),
                TargetRef::History(_) => None,
            })
            .collect()
    }

    /// Every region of the `<parallel>` `parallel` that nothing gathered so
    /// far lies below, entered by default, in document order.
    fn regions(&self, parallel: u16, gathered: &mut Gathered) {
        for child in self.children(parallel) {
            if gathered.enter & self.below(child) == 0 {
                self.descend(child, gathered);
            }
        }
    }

    /// addAncestorStatesToEnter of `state` up to `stop`, not including it
    /// (`None`: the `<scxml>` element): every proper ancestor below `stop`,
    /// and the regions of each `<parallel>` among them; none when `stop` is
    /// not above `state`'s parent.
    fn ascend(&self, state: u16, stop: Option<u16>, gathered: &mut Gathered) {
        let Some(first) = self.parent(state) else {
            return;
        };
        if stop.is_some_and(|stop| !self.is_descendant(first, stop)) {
            return;
        }
        let mut current = Some(first);
        while let Some(ancestor) = current {
            if Some(ancestor) == stop {
                return;
            }
            gathered.enter |= bit(ancestor);
            if self.kind(ancestor) == StateKind::Parallel {
                self.regions(ancestor, gathered);
            }
            current = self.parent(ancestor);
        }
    }

    /// Appendix D's getTransitionDomain of the transition `row`, whose
    /// effective targets are `effective`: `None` for the `<scxml>` element.
    fn domain(&self, row: &TransitionRow, effective: u128) -> Option<u16> {
        let source = row.source?;
        let first = u16::try_from(effective.trailing_zeros()).ok()?;
        let last = u16::try_from(127 - effective.leading_zeros()).ok()?;
        let holds =
            |state: u16| self.is_descendant(first, state) && self.is_descendant(last, state);
        if row.internal && self.kind(source) == StateKind::Compound && holds(source) {
            return Some(source);
        }
        // findLCCA: the first proper ancestor of the source that is a
        // compound state and holds every effective target.
        let mut current = self.parent(source);
        while let Some(ancestor) = current {
            if self.kind(ancestor) == StateKind::Compound && holds(ancestor) {
                return Some(ancestor);
            }
            current = self.parent(ancestor);
        }
        None
    }

    /// Appendix D's computeEntrySet for `transition` alone, a `<history>`
    /// among its targets having recorded `record` (none when it is empty):
    /// what it gathers, its domain and its first effective target. `None` for
    /// a transition with no target.
    fn gather(&self, transition: u16, record: u128) -> Option<(Gathered, Option<u16>, u16)> {
        let targets = self.targets(transition);
        if targets.is_empty() {
            return None;
        }
        let mut gathered = Gathered::default();
        let mut effective = 0u128;
        let mut first: Option<u16> = None;
        for target in targets {
            match *target {
                TargetRef::State(state) => {
                    self.descend(state, &mut gathered);
                    effective |= bit(state);
                    first.get_or_insert(state);
                }
                TargetRef::History(history) => {
                    let row = &self.tables.histories[usize::from(history)];
                    let listed: Vec<u16> = if record == 0 {
                        gathered.owed |= bit(history);
                        self.state_targets(row.default)
                    } else {
                        members(record).collect()
                    };
                    for &state in &listed {
                        self.descend(state, &mut gathered);
                    }
                    for &state in &listed {
                        self.ascend(state, Some(row.parent), &mut gathered);
                    }
                    for &state in &listed {
                        effective |= bit(state);
                        first.get_or_insert(state);
                    }
                }
            }
        }
        let first = first?;
        let domain = self.domain(self.row_of(transition), effective);
        for state in members(effective) {
            self.ascend(state, domain, &mut gathered);
        }
        Some((gathered, domain, first))
    }

    /// The domain and the entry of `transition`: `None` as its domain for one
    /// with no target, `Some(None)` for the `<scxml>` element.
    fn transition_entry(&self, transition: u16) -> (Option<Option<u16>>, TransitionEntry) {
        let history = self
            .targets(transition)
            .iter()
            .find_map(|target| match target {
                TargetRef::History(history) => Some(*history),
                TargetRef::State(_) => None,
            });
        let Some((gathered, domain, first)) = self.gather(transition, 0) else {
            return (None, TransitionEntry::Nothing);
        };
        let default = PlanEntry {
            enter: gathered.enter,
            by_default: gathered.by_default,
            owed: gathered.owed,
            from: self.subtree(first),
        };
        let Some(history) = history else {
            return (Some(domain), TransitionEntry::Fixed(default));
        };
        // With a record, what it enters outside the parent is what any record
        // makes it enter there: the record lies below the parent, and the
        // domain is no deeper than the parent. The default's own record is one.
        let row = &self.tables.histories[usize::from(history)];
        let below = self.below(row.parent);
        let record = gathered.enter & below & self.recorded_by(history);
        let above = match self.gather(transition, record) {
            Some((recorded, _, _)) => PlanEntry {
                enter: recorded.enter & !below,
                by_default: recorded.by_default & !below,
                owed: 0,
                from: below,
            },
            None => PlanEntry::default(),
        };
        (
            Some(domain),
            TransitionEntry::History {
                history,
                default,
                above,
            },
        )
    }

    /// The states the `<history>` numbered `history` records of those active
    /// as its parent is exited.
    fn recorded_by(&self, history: u16) -> u128 {
        let row = &self.tables.histories[usize::from(history)];
        if row.deep {
            self.below(row.parent)
                & self.matching(|kind| matches!(kind, StateKind::Atomic | StateKind::Final))
        } else {
            self.children(row.parent)
                .into_iter()
                .fold(0, |set, child| set | bit(child))
        }
    }

    /// The `<history>` numbered `history`: what it records, and what a
    /// record restores below its parent.
    fn history(&self, history: u16) -> PlanHistory {
        let row = &self.tables.histories[usize::from(history)];
        let restore = if row.deep {
            // Each recorded atomic state, and every state between it and the
            // parent: a state below the parent is entered where the record
            // holds it or a state below it.
            members(self.below(row.parent))
                .map(|state| PlanRestore {
                    when: self.subtree(state),
                    enter: bit(state),
                    by_default: 0,
                })
                .collect()
        } else {
            // Each recorded child, entered with its default completion.
            self.children(row.parent)
                .into_iter()
                .map(|child| {
                    let mut gathered = Gathered::default();
                    self.descend(child, &mut gathered);
                    PlanRestore {
                        when: bit(child),
                        enter: gathered.enter,
                        by_default: gathered.by_default,
                    }
                })
                .collect()
        };
        PlanHistory {
            history,
            parent: row.parent,
            deep: row.deep,
            records: self.recorded_by(history),
            restore,
        }
    }

    /// The sets isInFinalState of `state` asks to be met each, or `None`
    /// where it is never in a final state.
    fn final_groups(&self, state: u16) -> Option<Vec<u128>> {
        match self.kind(state) {
            StateKind::Compound => {
                let finals = self
                    .children(state)
                    .into_iter()
                    .filter(|&child| self.kind(child) == StateKind::Final)
                    .fold(0, |set, child| set | bit(child));
                (finals != 0).then(|| vec![finals])
            }
            StateKind::Parallel => {
                let mut groups = Vec::new();
                for region in self.children(state) {
                    groups.extend(self.final_groups(region)?);
                }
                Some(groups)
            }
            StateKind::Atomic | StateKind::Final => None,
        }
    }

    /// Whether two atomic states can be active together: their nearest common
    /// ancestor is a `<parallel>`.
    fn together(&self, a: u16, b: u16) -> bool {
        let mut current = self.parent(a);
        while let Some(ancestor) = current {
            if self.is_descendant(b, ancestor) {
                return self.kind(ancestor) == StateKind::Parallel;
            }
            current = self.parent(ancestor);
        }
        false
    }

    /// Every ordered pair of transitions two atomic states active together
    /// can enable for one event whose exit sets, read off one configuration
    /// that holds both sources, meet: both have targets, and their domains are
    /// one state, one lies below the other, or one is the `<scxml>` element.
    fn conflicts(
        &self,
        cells: &[ConfiguredCell],
        domains: &BTreeMap<u16, Option<Option<u16>>>,
    ) -> Vec<PlanConflict> {
        let meet = |t1: u16, t2: u16| match (domains.get(&t1), domains.get(&t2)) {
            (Some(Some(d1)), Some(Some(d2))) => match (d1, d2) {
                (None, _) | (_, None) => true,
                (Some(a), Some(b)) => {
                    a == b || self.is_descendant(*a, *b) || self.is_descendant(*b, *a)
                }
            },
            _ => false,
        };
        let source = |transition: u16| self.row_of(transition).source;
        // Whether the candidate's source lies below the kept one's.
        let below = |candidate: u16, kept: u16| match (source(candidate), source(kept)) {
            (Some(candidate), Some(kept)) => self.is_descendant(candidate, kept),
            _ => false,
        };
        let mut pairs: BTreeSet<PlanConflict> = BTreeSet::new();
        for cell in cells {
            for (position, one) in cell.asks.iter().enumerate() {
                for other in &cell.asks[position + 1..] {
                    if !self.together(one.state, other.state) {
                        continue;
                    }
                    for c1 in &one.candidates {
                        for c2 in &other.candidates {
                            let (t1, t2) = (c1.transition, c2.transition);
                            if t1 == t2 || !meet(t1, t2) {
                                continue;
                            }
                            pairs.insert(PlanConflict {
                                kept: t1,
                                candidate: t2,
                                kept_wins: !below(t2, t1),
                            });
                            pairs.insert(PlanConflict {
                                kept: t2,
                                candidate: t1,
                                kept_wins: !below(t1, t2),
                            });
                        }
                    }
                }
            }
        }
        pairs.into_iter().collect()
    }
}
