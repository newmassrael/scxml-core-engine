// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every pair of an atomic state and an event does to a machine of the
//! compiled class, computed once when the document is built (docs/adr/0159).
//!
//! A document of the reactive class (docs/adr/0148) leaves Appendix D's main
//! loop one microstep per external event. Its tables carry the row walk
//! (docs/adr/0125), so its configuration is one atomic state and that state's
//! ancestors, the transitions a selection tries from a state for an event are
//! the state's candidate rows (docs/adr/0135), and what a transition exits and
//! enters from a state is a fact of the pair. Nothing of the appendix is left
//! to decide when the machine runs but the guards. Where every executable
//! content is an `<sce:action>` call and every guard is one the machine's
//! policy answers without an engine, reading at most the typed payload of the
//! event its transition takes (docs/adr/0168, stage 2), the document is of the
//! compiled class,
//! and its machine is printed as its own transition body: for each atomic state
//! and each event, the candidates in the order the selection asks them, and
//! for each its effect, which is the exits in exit order, the transition's
//! content, the entries in entry order, the atomic state the machine is in
//! afterwards and whether the run ends there.
//!
//! The ONE producer of that body, beside [`crate::transition_function`]. It is
//! made from the rows the Rust template writes, [`DocumentTables`] with its
//! entry paths and candidate rows, by the rule the runtime's row walk reads
//! them by, so the printed body and the tables cannot disagree, and
//! `sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs` holds
//! the two to each other over every pair of every document of the class. The
//! template prints the plan and derives nothing of its own.

use crate::document_tables::{DocumentTables, PathStep, Selection, StateKind, TransitionOrigin};
use crate::internal_queue_bound::InternalQueueBound;
use crate::model::{Action, SCXMLModel, State, Transition};

/// The machine of a document of the compiled class, as its printed body takes
/// each event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectPlan {
    /// The entry into the initial configuration: the effect of the document's
    /// own initial transition, which exits nothing and runs no content.
    pub initial: Effect,
    /// Every state the machine can be in, by `StateId`: each atomic `<state>`
    /// and each `<final>`.
    pub states: Vec<PlanState>,
    /// The effect classes: every distinct effect of a candidate, each once, in
    /// the order a walk of [`states`](Self::states) meets them. A candidate
    /// names its effect by its position here, so the cells whose effect is the
    /// same share one.
    pub effects: Vec<Effect>,
}

/// One state the machine can be in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanState {
    /// Its `StateId`.
    pub state: u16,
    /// Its cells, one for each event some transition of it or of an ancestor
    /// answers, in ascending order of the event.
    pub cells: Vec<PlanCell>,
    /// What stopping the machine in this state exits: the state and each of
    /// its ancestors, in exit order, which is Appendix D's exitInterpreter.
    pub stop_exits: Vec<u16>,
}

/// One event a state answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanCell {
    /// The event's number, as the machine numbers its events.
    pub event: u16,
    /// The candidates the selection asks, in the order it asks them: the
    /// state's candidate row for the event up to the first transition with no
    /// guard, which holds and ends the selection, and no further.
    pub candidates: Vec<PlanCandidate>,
}

/// One transition the selection asks for an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanCandidate {
    /// Its `TransitionId`.
    pub transition: u16,
    /// The `StateId` of the state it is written in.
    pub source: u16,
    /// Its position among that state's own transitions in document order: the
    /// row of the emitted transition table an observer is told (docs/adr/0089).
    pub index_in_source: u16,
    /// Whether it carries a guard ([`is_guarded`]). One without holds.
    pub guarded: bool,
    /// Its effect from the state the cell is of, by its position in
    /// [`EffectPlan::effects`].
    pub effect: usize,
}

/// What taking one transition from one atomic state does, in Appendix D's
/// order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    /// The states exited, in exit order: every active state below the
    /// transition's domain, none for a transition with no target.
    pub exits: Vec<u16>,
    /// The transition whose content runs, when it has content.
    pub content: Option<u16>,
    /// The states entered, in entry order, each with whether it is entered by
    /// default: the transition's entry path (docs/adr/0125).
    pub entries: Vec<PathStep>,
    /// The atomic state the machine is in afterwards.
    pub next: u16,
    /// Whether [`next`](Self::next) is a `<final>` child of the `<scxml>`
    /// element, whose entry ends the run.
    pub ends: bool,
}

/// Why a document is not of the compiled class.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OutsideClass {
    /// Its tables carry the general walk.
    #[error(
        "its tables do not carry the row walk: it has a <history>, a <parallel>, a transition \
         of more than one target or a set that is not one path down the tree (docs/adr/0125)"
    )]
    NotRowWalk,
    /// A state answers the null event.
    #[error("state `{state}` takes an eventless transition (docs/adr/0148)")]
    Eventless {
        /// The atomic state that answers it.
        state: String,
    },
    /// A `<final>` whose entry raises `done.state`.
    #[error("<final> `{state}` is not a child of the <scxml> element (docs/adr/0148)")]
    NestedFinal {
        /// The `<final>`.
        state: String,
    },
    /// No depth of zero is proven for the internal queue.
    #[error("its internal queue is not proven empty (docs/adr/0148)")]
    InternalQueue,
    /// A state invokes.
    #[error("state `{state}` invokes (docs/adr/0148)")]
    Invocation {
        /// The state.
        state: String,
    },
    /// The document needs a script engine.
    #[error("it needs a script engine")]
    ScriptEngine,
    /// A guard or a statement asks `In()` of the configuration.
    #[error("it asks In() of the configuration")]
    InPredicate,
    /// The document is a test component.
    #[error("it is a test component")]
    TestComponent,
    /// The document answers samples of a link.
    #[error("it answers the samples of a link")]
    Samples,
    /// The document has an input or reads `_x.now_ms`, which its policy samples as
    /// each turn opens: the compiled form keeps no sample of a turn until ADR 0168's
    /// stage 2 gives it one, read through the same policy at the same point
    /// (docs/adr/0172, D5).
    #[error(
        "it has an input or reads _x.now_ms, of which the compiled form keeps no sample \
         of a turn yet (docs/adr/0172, D5)"
    )]
    TurnSample,
    /// A state holds data of its own or `<donedata>`.
    #[error("state `{state}` holds data of its own or <donedata>")]
    StateData {
        /// The state.
        state: String,
    },
    /// Executable content that is not an `<sce:action>` call without
    /// arguments.
    #[error(
        "state `{state}` has executable content that is not an <sce:action> call without \
         arguments"
    )]
    Content {
        /// The state the content is written in.
        state: String,
    },
    /// A guard that can fail.
    #[error("transition {index} of state `{state}` has a guard that can fail")]
    Guard {
        /// The state the transition is written in.
        state: String,
        /// Its position among that state's transitions.
        index: usize,
    },
}

impl EffectPlan {
    /// The plan of `model`'s machine, made from `tables`, the model's tables
    /// ([`DocumentTables::of`]), and `selection`, their selection rows over the
    /// events the machine numbers, whose null event is `null_event`; or why the
    /// document is not of the compiled class.
    ///
    /// The class is judged here and nowhere else. Its tables' part is the one
    /// [`DocumentTables::reactive_class`] of the runtime answers (the row walk,
    /// no cell of the null event, every `<final>` a child of the `<scxml>`
    /// element), and its model's part is the policy's (an internal queue proven
    /// empty, no invocation) and what a printed body can run with no engine:
    /// every executable content an `<sce:action>` call without arguments, and
    /// every guard one that cannot fail, reads nothing of the configuration and
    /// reads of an event's data only the typed payload of the event its
    /// transition takes, which the printed body hands it as the engine hands
    /// the policy's `guard_holds` (docs/adr/0168, stage 2). A compiled machine
    /// asserts the runtime's answer as it is built, so the two cannot part in
    /// silence.
    ///
    /// [`DocumentTables::reactive_class`]: sce_rust_runtime::helpers::tables::DocumentTables::reactive_class
    pub fn of(
        model: &SCXMLModel,
        tables: &DocumentTables,
        selection: &Selection,
        null_event: u16,
    ) -> Result<Self, OutsideClass> {
        let paths = tables.entry_paths().ok_or(OutsideClass::NotRowWalk)?;
        if let Some(row) = tables
            .states
            .iter()
            .find(|row| row.kind == StateKind::Final && row.parent.is_some())
        {
            return Err(OutsideClass::NestedFinal {
                state: row.id.clone(),
            });
        }
        let cells = tables.candidates(selection, null_event);
        if let Some(number) = cells
            .iter()
            .position(|state_cells| state_cells.iter().any(|cell| cell.event == null_event))
        {
            return Err(OutsideClass::Eventless {
                state: tables.states[number].id.clone(),
            });
        }
        judge_model(model)?;

        let initial =
            effect_of(tables, &paths, None, tables.initial).ok_or(OutsideClass::NotRowWalk)?;
        let mut effects: Vec<Effect> = Vec::new();
        let mut states: Vec<PlanState> = Vec::new();
        for (number, state_cells) in cells.iter().enumerate() {
            let row = &tables.states[number];
            if !matches!(row.kind, StateKind::Atomic | StateKind::Final) {
                continue;
            }
            let state = u16::try_from(number).map_err(|_| OutsideClass::NotRowWalk)?;
            let mut plan_cells: Vec<PlanCell> = Vec::with_capacity(state_cells.len());
            for cell in state_cells {
                let mut candidates: Vec<PlanCandidate> = Vec::new();
                for &transition in &cell.candidates {
                    let row = &tables.transitions[usize::from(transition)];
                    let (TransitionOrigin::Written { index_in_source }, Some(source)) =
                        (row.origin, row.source)
                    else {
                        return Err(OutsideClass::NotRowWalk);
                    };
                    let effect = effect_of(tables, &paths, Some(state), transition)
                        .ok_or(OutsideClass::NotRowWalk)?;
                    let guarded = is_guarded(model, tables, transition);
                    candidates.push(PlanCandidate {
                        transition,
                        source,
                        index_in_source,
                        guarded,
                        effect: class_of(&mut effects, effect),
                    });
                    // A transition with no guard holds, so the selection asks
                    // nothing after it.
                    if !guarded {
                        break;
                    }
                }
                plan_cells.push(PlanCell {
                    event: cell.event,
                    candidates,
                });
            }
            states.push(PlanState {
                state,
                cells: plan_cells,
                stop_exits: active_from(tables, state),
            });
        }
        Ok(Self {
            initial,
            states,
            effects,
        })
    }

    /// The state the machine can be in whose `StateId` is `state`.
    pub fn state(&self, state: u16) -> Option<&PlanState> {
        self.states.iter().find(|plan| plan.state == state)
    }
}

/// Whether the transition `transition` of `tables` carries a guard, read from
/// `model` as the template that writes `guard_holds` reads it: a `cond`, or a
/// guard the backend lowered for it. `false` for a transition that is not
/// written, which no selection asks.
pub fn is_guarded(model: &SCXMLModel, tables: &DocumentTables, transition: u16) -> bool {
    written(model, tables, transition)
        .is_some_and(|written| !written.cond.is_empty() || !written.native_guard.is_empty())
}

/// The written transition `transition` of `tables`, as `model` holds it.
fn written<'m>(
    model: &'m SCXMLModel,
    tables: &DocumentTables,
    transition: u16,
) -> Option<&'m Transition> {
    let row = tables.transitions.get(usize::from(transition))?;
    let (TransitionOrigin::Written { index_in_source }, Some(source)) = (row.origin, row.source)
    else {
        return None;
    };
    let id = &tables.states.get(usize::from(source))?.id;
    model
        .states
        .get(id)?
        .transitions
        .get(usize::from(index_in_source))
}

/// The position of `effect` among `effects`, added at the end when it is not
/// there yet.
fn class_of(effects: &mut Vec<Effect>, effect: Effect) -> usize {
    match effects.iter().position(|known| *known == effect) {
        Some(position) => position,
        None => {
            effects.push(effect);
            effects.len() - 1
        }
    }
}

/// The effect of taking `transition` while `from` is the machine's atomic
/// state, or, `from` being `None`, while nothing is active: what the row
/// walk's exitStates, executeTransitionContent and enterStates do with it.
/// `None` for a transition with no target taken while nothing is active,
/// which no selection takes.
fn effect_of(
    tables: &DocumentTables,
    paths: &[Vec<PathStep>],
    from: Option<u16>,
    transition: u16,
) -> Option<Effect> {
    let row = tables.transitions.get(usize::from(transition))?;
    let path = paths.get(usize::from(transition))?;
    let content = row.has_content.then_some(transition);
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        // No target: nothing exits or enters, and the machine stays in its
        // state.
        return Some(Effect {
            exits: Vec::new(),
            content,
            entries: Vec::new(),
            next: from?,
            ends: false,
        });
    };
    // Every active state below the domain, which is the parent of the first
    // state the path enters, last first; every active state when the path
    // starts at a top-level state. The active states are `from` and its
    // ancestors.
    let domain = tables.states.get(usize::from(first.state))?.parent;
    let exits = from
        .map(|from| {
            active_from(tables, from)
                .into_iter()
                .filter(|&state| {
                    domain.is_none_or(|domain| {
                        domain < state
                            && state <= tables.states[usize::from(domain)].last_descendant
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let end = tables.states.get(usize::from(last.state))?;
    Some(Effect {
        exits,
        content,
        entries: path.clone(),
        next: last.state,
        ends: end.kind == StateKind::Final && end.parent.is_none(),
    })
}

/// `state` and each of its ancestors, in exit order: the configuration of a
/// machine whose atomic state is `state`, last first.
fn active_from(tables: &DocumentTables, state: u16) -> Vec<u16> {
    let mut active: Vec<u16> = Vec::new();
    let mut current = Some(state);
    while let Some(id) = current {
        // A parent is numbered below its child, so the walk ends.
        active.push(id);
        current = tables
            .states
            .get(usize::from(id))
            .and_then(|row| row.parent);
    }
    active
}

/// The model's part of the class: what the policy proves, and what a body
/// printed with no engine can run.
fn judge_model(model: &SCXMLModel) -> Result<(), OutsideClass> {
    if model.needs_script_engine {
        return Err(OutsideClass::ScriptEngine);
    }
    if model.uses_in_predicate {
        return Err(OutsideClass::InPredicate);
    }
    if model.test_component.is_some() {
        return Err(OutsideClass::TestComponent);
    }
    // An imported event schema keeps no document out (docs/adr/0168, stage 2):
    // a guard that reads the typed payload is lowered against the event its
    // transition names (`Transition::payload_event`) and holds only for a
    // delivery of that event that carried its payload, and the printed body
    // hands every guard the data the door delivered, as the engine hands its
    // `guard_holds`. Content that reads the payload is no call without
    // arguments, and is refused below as content.
    if !model.on_sample_links.is_empty() {
        return Err(OutsideClass::Samples);
    }
    // docs/adr/0172, D5: a turn's sample is the table form's until the compiled
    // form takes one of its own (docs/adr/0168, stage 2).
    if crate::forge::turn_sample::samples(model) {
        return Err(OutsideClass::TurnSample);
    }
    let mut states: Vec<&State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        let id = || state.id.clone();
        if !state.invokes.is_empty() {
            return Err(OutsideClass::Invocation { state: id() });
        }
        if !state.datamodel.is_empty() || state.donedata.is_some() {
            return Err(OutsideClass::StateData { state: id() });
        }
        if !state.on_sample_blocks.is_empty() {
            return Err(OutsideClass::Samples);
        }
        let mut content = state
            .on_entry_blocks
            .iter()
            .flatten()
            .chain(state.on_exit_blocks.iter().flatten())
            .chain(&state.initial_transition_actions)
            .chain(&state.initial_history_default_actions)
            .chain(state.transitions.iter().flat_map(|t| &t.actions));
        if !content.all(is_call) {
            return Err(OutsideClass::Content { state: id() });
        }
        for (index, transition) in state.transitions.iter().enumerate() {
            if transition.is_pure_in_predicate {
                return Err(OutsideClass::InPredicate);
            }
            if transition.native_guard_fails {
                return Err(OutsideClass::Guard { state: id(), index });
            }
        }
    }
    // Last: the analysis walks every statement, and a document refused above
    // need not pay for it.
    if InternalQueueBound::of(model).depth() != Some(0) {
        return Err(OutsideClass::InternalQueue);
    }
    Ok(())
}

/// Whether `action` is an `<sce:action>` call without arguments: a call of
/// the host the policy holds, which cannot fail and reads nothing of the event.
fn is_call(action: &Action) -> bool {
    action.action_type == "native_action" && action.params.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    /// `body` as a document of the null data model, parsed and analysed as the
    /// generator receives it.
    fn model_of(body: &str) -> SCXMLModel {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                      version="1.0" datamodel="null" initial="idle">{body}</scxml>"#
        );
        let mut model = SCXMLParser::new()
            .parse_string(&text, "effect_plan")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "");
        model
    }

    /// The plan of `model`, over the events the Rust machine numbers.
    fn plan_of(model: &SCXMLModel) -> Result<EffectPlan, OutsideClass> {
        let tables = DocumentTables::of(model).expect("tables");
        let events = crate::generator::rust_numbered_events(model);
        let selection = tables.selection(model, &events).expect("selection");
        let null_event = u16::try_from(events.len()).expect("events");
        EffectPlan::of(model, &tables, &selection, null_event)
    }

    /// The number the Rust machine of `model` gives the event `name`.
    fn event(model: &SCXMLModel, name: &str) -> u16 {
        let events = crate::generator::rust_numbered_events(model);
        let position = events
            .iter()
            .position(|event| *event == name)
            .expect("an event");
        u16::try_from(position).expect("a u16")
    }

    /// The effect a state's cell for `event` takes by its candidate `at`.
    fn effect(plan: &EffectPlan, state: u16, event: u16, at: usize) -> &Effect {
        let cell = plan
            .state(state)
            .and_then(|state| state.cells.iter().find(|cell| cell.event == event))
            .expect("a cell");
        &plan.effects[cell.candidates[at].effect]
    }

    fn step(state: u16, by_default: bool) -> PathStep {
        PathStep { state, by_default }
    }

    /// StateIds: idle 0, work 1, first 2, second 3, done 4. TransitionIds:
    /// idle's go 0 and ping 1, work's stop 2, first's next 3.
    const NESTED: &str = r#"
        <state id="idle">
            <transition event="go" target="work"><sce:action name="dial" effect="notice"/></transition>
            <transition event="ping"/>
        </state>
        <state id="work" initial="first">
            <onexit><sce:action name="left" effect="notice"/></onexit>
            <transition event="stop" target="done"/>
            <state id="first"><transition event="next" target="second"/></state>
            <state id="second"/>
        </state>
        <final id="done"/>"#;

    #[test]
    fn the_states_are_the_atomic_states_and_the_finals() {
        let model = model_of(NESTED);
        let plan = plan_of(&model).expect("of the class");
        let states: Vec<u16> = plan.states.iter().map(|state| state.state).collect();
        assert_eq!(states, [0, 2, 3, 4]);
        let mut answered: Vec<u16> = plan
            .state(0)
            .unwrap()
            .cells
            .iter()
            .map(|c| c.event)
            .collect();
        let mut written = vec![event(&model, "go"), event(&model, "ping")];
        answered.sort_unstable();
        written.sort_unstable();
        assert_eq!(answered, written);
        assert!(
            plan.state(4).unwrap().cells.is_empty(),
            "a final takes no event"
        );
    }

    #[test]
    fn the_initial_entry_enters_the_documents_initial_state() {
        let plan = plan_of(&model_of(NESTED)).expect("of the class");
        assert_eq!(
            plan.initial,
            Effect {
                exits: vec![],
                content: None,
                entries: vec![step(0, false)],
                next: 0,
                ends: false,
            }
        );
    }

    #[test]
    fn a_transition_into_a_compound_state_enters_it_by_default() {
        let model = model_of(NESTED);
        let plan = plan_of(&model).expect("of the class");
        assert_eq!(
            *effect(&plan, 0, event(&model, "go"), 0),
            Effect {
                exits: vec![0],
                content: Some(0),
                entries: vec![step(1, true), step(2, false)],
                next: 2,
                ends: false,
            }
        );
    }

    #[test]
    fn an_ancestors_transition_exits_the_atomic_state_first_and_may_end_the_run() {
        let model = model_of(NESTED);
        let plan = plan_of(&model).expect("of the class");
        let stop = event(&model, "stop");
        let from_first = effect(&plan, 2, stop, 0);
        assert_eq!(from_first.exits, [2, 1]);
        assert_eq!(from_first.entries, [step(4, false)]);
        assert_eq!((from_first.next, from_first.ends), (4, true));
        // From the other child the exits differ, so the effect is another.
        assert_eq!(effect(&plan, 3, stop, 0).exits, [3, 1]);
        assert_ne!(from_first, effect(&plan, 3, stop, 0));
    }

    #[test]
    fn a_transition_inside_its_domain_exits_only_below_it() {
        let model = model_of(NESTED);
        let plan = plan_of(&model).expect("of the class");
        let next = effect(&plan, 2, event(&model, "next"), 0);
        assert_eq!(next.exits, [2], "work, the domain, stays active");
        assert_eq!(next.entries, [step(3, false)]);
        assert_eq!(next.next, 3);
    }

    #[test]
    fn a_targetless_transition_exits_and_enters_nothing() {
        let model = model_of(NESTED);
        let plan = plan_of(&model).expect("of the class");
        assert_eq!(
            *effect(&plan, 0, event(&model, "ping"), 0),
            Effect {
                exits: vec![],
                content: None,
                entries: vec![],
                next: 0,
                ends: false,
            }
        );
    }

    #[test]
    fn stopping_exits_the_atomic_state_and_its_ancestors() {
        let plan = plan_of(&model_of(NESTED)).expect("of the class");
        assert_eq!(plan.state(2).unwrap().stop_exits, [2, 1]);
        assert_eq!(plan.state(4).unwrap().stop_exits, [4]);
    }

    #[test]
    fn the_candidates_end_at_the_first_without_a_guard() {
        let body = r#"
            <state id="idle">
                <transition event="go" target="a"/>
                <transition event="go" target="b"/>
                <transition event="go" target="c"/>
            </state>
            <state id="a"/><state id="b"/><state id="c"/>"#;
        let mut model = model_of(body);
        let go = event(&model, "go");
        let unguarded = plan_of(&model).expect("of the class");
        let cell = &unguarded.state(0).unwrap().cells[0];
        assert_eq!(cell.event, go);
        assert_eq!(cell.candidates.len(), 1, "the first holds");
        assert!(!cell.candidates[0].guarded);

        // A guard on the first: the selection asks it, then the second, which
        // holds; the third is never asked.
        model.states.get_mut("idle").unwrap().transitions[0].cond = "held".to_string();
        let guarded = plan_of(&model).expect("of the class");
        let cell = &guarded.state(0).unwrap().cells[0];
        let asked: Vec<(u16, bool)> = cell
            .candidates
            .iter()
            .map(|candidate| (candidate.transition, candidate.guarded))
            .collect();
        assert_eq!(asked, [(0, true), (1, false)]);
        assert_eq!(guarded.effects[cell.candidates[1].effect].next, 2);
    }

    #[test]
    fn cells_with_one_effect_share_it() {
        // Both events take the same transition's effect from `idle`.
        let plan = plan_of(&model_of(
            r#"<state id="idle"><transition event="a b" target="idle"/></state>"#,
        ))
        .expect("of the class");
        let cells = &plan.state(0).unwrap().cells;
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].candidates[0].effect, cells[1].candidates[0].effect);
        assert_eq!(plan.effects.len(), 1);
    }

    #[test]
    fn a_document_outside_the_class_is_refused_with_its_reason() {
        let refused = |body: &str| plan_of(&model_of(body)).expect_err("outside the class");
        assert_eq!(
            refused(r#"<state id="idle"><transition target="next"/></state><state id="next"/>"#),
            OutsideClass::Eventless {
                state: "idle".to_string()
            }
        );
        assert_eq!(
            refused(
                r#"<state id="idle"><state id="inner"><transition event="go" target="end"/></state>
                   <final id="end"/></state>"#
            ),
            OutsideClass::NestedFinal {
                state: "end".to_string()
            }
        );
        assert_eq!(
            refused(r#"<state id="idle"><onentry><raise event="go"/></onentry></state>"#),
            OutsideClass::Content {
                state: "idle".to_string()
            }
        );
        assert_eq!(
            refused(r#"<parallel id="idle"><state id="a"/><state id="b"/></parallel>"#),
            OutsideClass::NotRowWalk
        );
    }
}
