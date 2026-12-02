// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every pair of an atomic state and an event does to a machine of the
//! compiled class, computed once when the document is built (docs/adr/0159).
//!
//! A document whose tables carry the row walk (docs/adr/0125) has one atomic
//! state and that state's ancestors as its configuration, the transitions a
//! selection tries from a state for an event are the state's candidate rows
//! (docs/adr/0135), the null event's among them, and what a transition exits
//! and enters from a state is a fact of the pair. Nothing of the appendix is
//! left to decide when the machine runs but the guards and the order of its
//! macrostep: a document of the reactive class (docs/adr/0148) leaves Appendix
//! D's main loop one microstep per external event, and any other completes
//! each macrostep on its eventless transitions and the events it raised for
//! itself, whose queue has a depth the generator proved
//! ([`crate::internal_queue_bound`], docs/adr/0168, stage 2), the
//! `done.state` events of a `<final>` below a state among them (step 4).
//! Where every
//! executable content is one a printed body runs with no engine and every
//! guard is one the machine's policy answers without an engine, reading at
//! most the typed payload of the event its transition takes, the data
//! model's variables, the inputs its host provides and the turn's instant
//! (docs/adr/0168, stage 2; docs/adr/0172), the document is of the compiled
//! class, and its machine is printed as its own transition body: for each
//! atomic state and each event, the null event among them, the candidates in
//! the order the selection asks them, and for each its effect, which is the
//! exits in exit order, the transition's content, the entries in entry order,
//! the atomic state the machine is in afterwards and whether the run ends
//! there.
//!
//! A state may invoke (docs/adr/0168, stage 2, step 5): a local `<invoke
//! type="scxml">` whose start can raise nothing is of the class, its start
//! deferred by the state's entry to the macrostep's end and cancelled by its
//! exit, as the engine's hooks do, and its child hosted by an `Engine` of its
//! own document in both forms of its parent.
//!
//! The ONE producer of that body, beside [`crate::transition_function`]. It is
//! made from the rows the Rust template writes, [`DocumentTables`] with its
//! entry paths and candidate rows, by the rule the runtime's row walk reads
//! them by, so the printed body and the tables cannot disagree, and
//! `sce-build/tests/the_effect_plan_does_what_the_class_walker_does.rs` holds
//! the two to each other over every pair of every document of the class. The
//! template prints the plan and derives nothing of its own.

use std::collections::BTreeSet;

use crate::document_tables::{DocumentTables, PathStep, Selection, StateKind, TransitionOrigin};
use crate::internal_queue_bound::InternalQueueBound;
use crate::model::{
    Action, Datamodel, DoneData, DoneDataContent, Invoke, SCXMLModel, State, Transition,
};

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
    /// Whether the machine keeps time (docs/adr/0168, stage 2): its content
    /// arms or cancels a delayed send to the machine itself, or it samples a
    /// turn, an input its host provides or the turn's instant `_x.now_ms`
    /// (docs/adr/0172). Such a machine reads a clock as each turn opens and
    /// keeps the delayed-send queue its policy names; any other keeps neither.
    pub keeps_time: bool,
    /// Whether the machine completes Appendix D's macrostep after each
    /// microstep (docs/adr/0168, stage 2): a state of it answers the null
    /// event, or its content raises events for itself, whose internal queue
    /// the generator proved deeper than zero. Such a machine takes the
    /// eventless transitions enabled and then the internal queue's events
    /// until neither is left, and keeps the internal queue its policy names
    /// and the macrostep's budget; any other is of the reactive class
    /// (docs/adr/0148) and keeps neither.
    pub macrostep: bool,
    /// Every `<final>` whose entry does more than its `<onentry>`, in
    /// document order (docs/adr/0168, stage 2, step 4): what Appendix D's
    /// enterStates does after a `<final>`'s onentry, which the printed body
    /// does in the same function as it, after it.
    pub finals: Vec<PlanFinal>,
    /// Whether the run keeps the done data of a top-level `<final>`: one of
    /// them carries `<donedata>`, which its entry evaluates and keeps for the
    /// host and for a parent that lifts it onto `done.invoke.<id>`, in the
    /// slot of the policy's own type the engine keeps it in.
    pub keeps_done_data: bool,
    /// Every state that invokes, by `StateId`, in document order
    /// (docs/adr/0168, stage 2, step 5): its entry defers the start of its
    /// invocations to the end of the macrostep, after its `<onentry>` and its
    /// `<initial>` content, and its exit cancels them after its `<onexit>`, as
    /// the engine's entry and exit hooks do. A machine with one keeps time and
    /// completes macrosteps: a child reads its parent's clock and is ticked by
    /// it, and starts once the macrostep that entered its state is complete.
    pub invoking: Vec<u16>,
    /// Whether one of those invocations forwards to its child a copy of every
    /// external event the machine takes (`autoforward`).
    pub autoforward: bool,
}

/// Why an `<invoke>` keeps its document out of the compiled class
/// (docs/adr/0168, stage 2, step 5): the printed body starts an invocation by
/// the policy's own start, which both forms share, so what it refuses is an
/// invocation whose start can raise an error on the internal queue, which the
/// printed body does not account for at a macrostep's end, or one the engine
/// alone serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedInvocation {
    /// A host runs it: a type the host declared, or a Mesh request. The
    /// engine starts, ends and expires it, and its `done.invoke` is accepted
    /// only through the engine.
    HostRun,
    /// Its `type` names no processor the platform implements: its whole
    /// effect is `error.execution` at the macrostep's end.
    Unsupported,
    /// Its child is chosen by a value computed as it starts, which can name no
    /// document and raise `error.execution`.
    Computed,
    /// Its child is a Mesh peer: no local session.
    MeshPeer,
    /// Its child runs a script engine, whose start can fail and raise
    /// `error.execution`.
    ScriptChild,
    /// An argument whose value the static lowering does not prove computed,
    /// which raises `error.execution` as the child starts.
    FailingArgument,
    /// An `idlocation` the static lowering did not write, which a script
    /// engine evaluates.
    UnloweredIdlocation,
    /// A `<finalize>` with a body, which a script engine runs before an
    /// event from the child is taken.
    Finalize,
}

impl std::fmt::Display for RefusedInvocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::HostRun => "a host runs it",
            Self::Unsupported => "its type names no processor this platform implements",
            Self::Computed => "its child is chosen by a value computed as it starts",
            Self::MeshPeer => "its child is a Mesh peer",
            Self::ScriptChild => "its child runs a script engine, whose start can fail",
            Self::FailingArgument => "an argument it hands its child can fail",
            Self::UnloweredIdlocation => "a script engine writes its idlocation",
            Self::Finalize => "it has a <finalize> body",
        })
    }
}

/// A `<final>` whose entry does more than its `<onentry>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanFinal {
    /// Its `StateId`.
    pub state: u16,
    /// The `StateId` of the compound state whose `done.state` event its entry
    /// raises on the internal queue after its `<onentry>`, carrying its
    /// `<donedata>`'s payload when it has one: its parent, for a `<final>`
    /// below a state whose `done.state` event the machine numbers. `None` for
    /// a child of the `<scxml>` element, whose entry ends the run.
    pub done_of: Option<u16>,
    /// Whether it carries `<donedata>`, evaluated as it is entered: the data
    /// of the done event it raises, or, for a child of the `<scxml>` element,
    /// the run's done data.
    pub donedata: bool,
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
    /// No depth is proven for the internal queue (docs/adr/0076): what the
    /// document raises for itself is not bounded by the analysis.
    #[error("no depth is proven for its internal queue (docs/adr/0076)")]
    InternalQueue,
    /// A state invokes in a form the printed body does not start
    /// (docs/adr/0168, stage 2, step 5).
    #[error("state `{state}` has <invoke id=\"{invoke}\">, and {form} (docs/adr/0168)")]
    Invocation {
        /// The state.
        state: String,
        /// The `<invoke>`'s id.
        invoke: String,
        /// What keeps it out.
        form: RefusedInvocation,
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
    /// Its content or a guard reads what the engine binds for the event being
    /// processed (its name, its metadata, the person it was said for), the
    /// guard of an eventless transition reads an event's payload, or its
    /// content reaches the engine itself, which a printed body keeps none of.
    #[error(
        "it reads what the engine binds for the event being processed (_event's name or \
         metadata, _x.principal, an event's payload in an eventless guard), or its content \
         reaches the engine"
    )]
    EventBinding,
    /// A state holds data of its own.
    #[error("state `{state}` holds data of its own")]
    StateData {
        /// The state.
        state: String,
    },
    /// A `<final>`'s `<donedata>` can fail, which raises `error.execution`
    /// on the internal queue as the `<final>` is entered: a `<param>` or a
    /// `<content expr>` whose value the static data model does not prove it
    /// computes, a `<param>` with an empty location, or content a script
    /// engine evaluates (docs/adr/0168, stage 2, step 4).
    #[error(
        "the <donedata> of <final> `{state}` can fail: a <param> or a <content expr> whose \
         value is not proven to be computed, a <param> with an empty location, or content a \
         script engine evaluates"
    )]
    DoneData {
        /// The `<final>`.
        state: String,
    },
    /// Executable content a printed body does not run: content that can fail,
    /// which raises `error.execution` on the internal queue; a `<foreach>`; a
    /// `<raise>` of an error event; a `<send>` that is neither delayed to the
    /// machine itself by a delay always a time nor sent at once to
    /// `#_internal`, a send at once with no target among them, which reaches
    /// the external queue; a send that carries data, computes an argument or
    /// names an error event; an `<sce:action>` call with arguments; or
    /// content that reads the payload of the event being taken.
    #[error(
        "state `{state}` has executable content a printed body does not run: content that can \
         fail, a <foreach>, a <raise> of an error event, a <send> that is neither delayed to \
         the machine itself by a delay always a time nor sent at once to #_internal, a <send> \
         with data, a computed argument or an error event, an <sce:action> call with \
         arguments, or content that reads the event's payload"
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
    /// [`DocumentTables::compiled_class`] of the runtime answers (the row
    /// walk), and its model's part is the policy's (an internal queue of a
    /// proven depth, the `done.state` events of a `<final>` below a state
    /// among what it holds, and invocations whose start raises nothing,
    /// [`refused_invocation`]) and what a printed body can run
    /// with no engine
    /// ([`admitted`]): every executable content one that cannot fail and
    /// reaches nothing but the machine's own variables, its host's calls without
    /// arguments, its own delayed-send queue and its own internal queue, and
    /// every guard one that cannot fail, reads nothing of the configuration and
    /// reads of an event's data only the typed payload of the event its
    /// transition takes, which the printed body hands it as the engine hands the
    /// policy's `guard_holds` (docs/adr/0168, stage 2). Eventless transitions
    /// and events the document raises for itself are of the class: the printed
    /// body completes each macrostep on them as the engine's main loop does
    /// ([`EffectPlan::macrostep`]). A document that samples a turn is of the
    /// class as well: the printed body opens each turn as the engine does, and
    /// its policy takes the sample there (docs/adr/0172, D5). A compiled machine
    /// asserts the runtime's answer as it is built, so the two cannot part in
    /// silence. A `<final>`'s `<donedata>` is of the class where it cannot
    /// fail ([`donedata_admitted`]): the printed entry of the `<final>`
    /// evaluates it as the engine's hook does, after its `<onentry>`, and hands
    /// it to the `done.state` event it raises or keeps it as the run's done
    /// data (docs/adr/0168, stage 2, step 4).
    ///
    /// [`DocumentTables::compiled_class`]: sce_rust_runtime::helpers::tables::DocumentTables::compiled_class
    pub fn of(
        model: &SCXMLModel,
        tables: &DocumentTables,
        selection: &Selection,
        null_event: u16,
    ) -> Result<Self, OutsideClass> {
        let paths = tables.entry_paths().ok_or(OutsideClass::NotRowWalk)?;
        let cells = tables.candidates(selection, null_event);
        let internal_depth = judge_model(model)?;
        let eventless = cells
            .iter()
            .any(|state_cells| state_cells.iter().any(|cell| cell.event == null_event));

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
        let finals = finals_of(model, tables)?;
        let keeps_done_data = finals
            .iter()
            .any(|plan_final| plan_final.donedata && plan_final.done_of.is_none());
        // docs/adr/0168, stage 2, step 5: the states whose entry defers an
        // invocation and whose exit cancels it, in document order.
        let invoking: Vec<u16> = tables
            .states
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                model
                    .states
                    .get(&row.id)
                    .is_some_and(|state| !state.invokes.is_empty())
            })
            .filter_map(|(number, _)| u16::try_from(number).ok())
            .collect();
        let autoforward = model
            .states
            .values()
            .flat_map(|state| &state.invokes)
            .any(Invoke::autoforward);
        let invokes = !invoking.is_empty();
        Ok(Self {
            initial,
            states,
            effects,
            keeps_time: keeps_time(model) || invokes,
            macrostep: eventless || internal_depth > 0 || invokes,
            finals,
            keeps_done_data,
            invoking,
            autoforward,
        })
    }

    /// The state the machine can be in whose `StateId` is `state`.
    pub fn state(&self, state: u16) -> Option<&PlanState> {
        self.states.iter().find(|plan| plan.state == state)
    }

    /// The `<final>` whose `StateId` is `state`, when its entry does more
    /// than its `<onentry>`.
    pub fn final_entry(&self, state: u16) -> Option<&PlanFinal> {
        self.finals.iter().find(|plan| plan.state == state)
    }
}

/// Every `<final>` of `tables` whose entry does more than its `<onentry>`
/// ([`EffectPlan::finals`]), read from `model` as the template that writes
/// the engine's entry hook reads it: a `<final>` below a state raises its
/// parent's `done.state` event where the machine numbers that event, and one
/// that carries `<donedata>` evaluates it.
fn finals_of(model: &SCXMLModel, tables: &DocumentTables) -> Result<Vec<PlanFinal>, OutsideClass> {
    let mut finals: Vec<PlanFinal> = Vec::new();
    for (number, row) in tables.states.iter().enumerate() {
        if row.kind != StateKind::Final {
            continue;
        }
        let state = u16::try_from(number).map_err(|_| OutsideClass::NotRowWalk)?;
        let done_of = row.parent.filter(|&parent| {
            tables
                .states
                .get(usize::from(parent))
                .is_some_and(|parent_row| {
                    model
                        .events
                        .contains(format!("done.state.{}", parent_row.id).as_str())
                })
        });
        let donedata = model
            .states
            .get(&row.id)
            .is_some_and(|written| written.donedata.is_some());
        if done_of.is_some() || donedata {
            finals.push(PlanFinal {
                state,
                done_of,
                donedata,
            });
        }
    }
    Ok(finals)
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
/// printed with no engine can run; the depth proven for the internal queue.
fn judge_model(model: &SCXMLModel) -> Result<usize, OutsideClass> {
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
    // `guard_holds`. Content that reads the payload binds it from that data,
    // which no content of the printed body is handed, and is refused below.
    if !model.on_sample_links.is_empty() {
        return Err(OutsideClass::Samples);
    }
    // docs/adr/0172, D5: an input and `_x.now_ms` keep no document out. The
    // printed body opens each turn where the engine does, from one reading of
    // the same clock, and the policy takes the turn's sample there
    // (`StatePolicy::open_turn`).
    //
    // What the engine binds as it takes an event, `_event`'s name and the
    // metadata the sender wrote, the printed body binds none of.
    if model.needs_event_name
        || model.needs_event_type
        || model.needs_event_sendid
        || model.needs_event_origin
        || model.needs_event_origintype
        || model.needs_event_invokeid
    {
        return Err(OutsideClass::EventBinding);
    }
    // The invocations a `<send>` of the printed body may name as its target
    // (docs/adr/0168, stage 2, step 5).
    let invoked = invoked_sessions(model);
    let mut states: Vec<&State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        let id = || state.id.clone();
        for invoke in &state.invokes {
            if let Some(form) = refused_invocation(invoke) {
                return Err(OutsideClass::Invocation {
                    state: id(),
                    invoke: invoke.base().invoke_id.clone(),
                    form,
                });
            }
        }
        if !state.datamodel.is_empty() {
            return Err(OutsideClass::StateData { state: id() });
        }
        if state
            .donedata
            .as_ref()
            .is_some_and(|done| !donedata_admitted(done, model.datamodel))
        {
            return Err(OutsideClass::DoneData { state: id() });
        }
        if !state.on_sample_blocks.is_empty() {
            return Err(OutsideClass::Samples);
        }
        let content = || {
            state
                .on_entry_blocks
                .iter()
                .flatten()
                .chain(state.on_exit_blocks.iter().flatten())
                .chain(&state.initial_transition_actions)
                .chain(&state.initial_history_default_actions)
                .chain(state.transitions.iter().flat_map(|t| &t.actions))
        };
        // Content that can fail is refused first: its lowered code raises
        // through the engine, which is no reading of the event.
        if !content().all(|action| admitted(action, &invoked)) {
            return Err(OutsideClass::Content { state: id() });
        }
        if content().any(binds_the_event) {
            return Err(OutsideClass::EventBinding);
        }
        for (index, transition) in state.transitions.iter().enumerate() {
            if transition.is_pure_in_predicate {
                return Err(OutsideClass::InPredicate);
            }
            if transition.native_guard_fails {
                return Err(OutsideClass::Guard { state: id(), index });
            }
            if reaches_the_engine(&transition.native_guard) {
                return Err(OutsideClass::EventBinding);
            }
            // An eventless transition takes no event, so its guard has no
            // payload of its own to read: the engine hands it the data of
            // whichever event the turn took last, which the printed body
            // keeps none of.
            if transition.event.trim().is_empty() && reads_the_payload(&transition.native_guard) {
                return Err(OutsideClass::EventBinding);
            }
            // Content that reads the payload binds it from the event's data
            // before it runs, and the printed body hands its content none.
            if transition.content_reads_payload {
                return Err(OutsideClass::Content { state: id() });
            }
        }
    }
    // Last: the analysis walks every statement, and a document refused above
    // need not pay for it. The printed body keeps the policy's internal queue,
    // whose depth is the one proven here (docs/adr/0076).
    InternalQueueBound::of(model)
        .depth()
        .ok_or(OutsideClass::InternalQueue)
}

/// Whether `action` is content a printed body runs with no engine and that
/// cannot fail (docs/adr/0168, stage 2), each through the action template the
/// engine's hooks are written from:
///
/// - an `<sce:action>` call without arguments, a call of the host the policy
///   holds, which reads nothing of the event;
/// - an `<assign>` or a `<log>` of the static data model that the lowering
///   proved total, which writes or reads only the machine's own variables, the
///   inputs its host provides and the turn's instant;
/// - an `<if>` whose every condition the lowering proved total, of such
///   content;
/// - a `<send>` of a named event to the machine itself after a written delay,
///   or a `delayexpr` the lowering proved a time wherever it runs, carrying no
///   data and computing no other argument, armed on the machine's own
///   delayed-send queue;
/// - a `<cancel>` of a written id, or of one the lowering computes and proved
///   total, which drops what that queue holds under it;
/// - a `<raise>` of a named event that is no error event, put on the
///   machine's own internal queue;
/// - a `<send>` at once of such an event to `#_internal`, carrying no data and
///   computing no argument, which raises it as `<raise>` does;
/// - a `<send>` at once of a named event to `#_<id>`, one of `invoked`, the
///   document's invocations a printed body starts, carrying no data and
///   computing no argument: delivered to the child, or, where the child is not
///   running, `error.communication` raised on the internal queue, which the
///   run of a machine that invokes answers as the engine does
///   (docs/adr/0168, stage 2, step 5).
///
/// Anything that can fail raises `error.execution` on the internal queue, and
/// a `<foreach>`, a send at once with no target, which reaches the external
/// queue, and an error event raised by the document, which the engine counts
/// and cuts off while an error is answered (`Engine::raise`), are not run by
/// the printed body yet: each is refused, and its document is printed over
/// its tables.
fn admitted(action: &Action, invoked: &BTreeSet<&str>) -> bool {
    match action.action_type.as_str() {
        "native_action" => action.params.is_empty(),
        "assign" => !action.native_code.is_empty() && !action.native_fails,
        "log" => !action.native_fails && (!action.native_code.is_empty() || action.expr.is_empty()),
        "if" => {
            !action.native_cond_fails
                && !action.is_pure_in_predicate
                && action.nested_blocks().iter().all(|block| {
                    !block.cond_fails
                        && !block.cond_is_pure_in
                        && block.actions.iter().all(|nested| admitted(nested, invoked))
                })
        }
        "raise" => raised_for_itself(&action.event),
        "send" => {
            delayed_to_itself(action)
                || raised_by_a_send(action)
                || sent_to_an_invocation(action, invoked)
        }
        "cancel" => {
            !action.native_sendid_fails
                && (!action.sendid.is_empty() || !action.native_sendid.is_empty())
        }
        _ => false,
    }
}

/// Whether `done`, a `<final>`'s `<donedata>` in a document of the data
/// model `datamodel`, is one the entry of its `<final>` evaluates with no
/// engine and that cannot fail (docs/adr/0168, stage 2, step 4), each through
/// the template the engine's entry hook is written from:
///
/// - every `<param>` a value the static lowering wrote as native code and
///   proved computed (`DoneDataParam::native_value`, not `native_fails`);
/// - a `<content expr>` the lowering wrote as one value and proved computed
///   (`DoneData::native_content_value`, not `native_content_value_fails`);
/// - inline `<content>`, the text the build finished
///   (`DoneData::native_content`), or, in a data model that evaluates no
///   expression, the text as written, which the engine reads as it stands.
///
/// Any other `<donedata>` raises `error.execution` where a value cannot be
/// computed (a `<param>` with an empty location among them), or asks a script
/// engine, and is refused by name ([`OutsideClass::DoneData`]).
fn donedata_admitted(done: &DoneData, datamodel: Datamodel) -> bool {
    let params = done
        .params
        .iter()
        .all(|param| !param.native_value.is_empty() && !param.native_fails);
    let content = if !done.native_content.is_empty() {
        true
    } else if !done.native_content_value.is_empty() {
        !done.native_content_value_fails
    } else {
        match done.content {
            DoneDataContent::None => true,
            DoneDataContent::InlineText(_) => datamodel != Datamodel::EcmaScript,
            DoneDataContent::Expression(_) => false,
        }
    };
    params && content
}

/// Whether `action` is a `<send>` of a named event to the machine's own
/// external queue after a written delay or one proven a time, carrying no data
/// and computing none of its other arguments: what the printed body arms on
/// its delayed-send queue, as the engine arms it, and what cannot fail.
fn delayed_to_itself(action: &Action) -> bool {
    // A written delay, or a `delayexpr` the lowering proved a time wherever the
    // send runs (`Action::native_delay_ms_total`): any other computed delay can
    // be no time, which raises `error.execution` on the internal queue.
    let delay_cannot_fail = if action.delayexpr.is_empty() {
        !action.delay_is_native()
    } else {
        action.native_delay_ms_total && action.native_delay.is_empty()
    };
    action.delays()
        && delay_cannot_fail
        && !action.delay_invalid
        && !action.event.is_empty()
        && action.eventexpr.is_empty()
        && action.native_event.is_empty()
        && action.target.is_empty()
        && action.native_target.is_empty()
        && crate::scxml_self_send::sends_to_itself(action)
        && !action.send_type_host_served
        && !action.send_type_unsupported
        && !action.target_unsupported
        && !crate::forge::journal::is_journal_send(action)
        && action.params.is_empty()
        && action.namelist.trim().is_empty()
        && action.content.is_empty()
        && action.contentexpr.is_empty()
        && action.native_content_value.is_empty()
        && action.idlocation.is_empty()
        && action.native_idlocation.is_empty()
}

/// Whether `event`, which the document raises for itself, is one the printed
/// body raises: a named event, and no error event, whose raise the engine
/// counts and refuses past a depth while an error is answered.
fn raised_for_itself(event: &str) -> bool {
    !event.is_empty() && !event.starts_with("error.")
}

/// Whether `action` is a `<send>` at once of a named event to `#_internal`
/// ([`raised_for_itself`]), carrying no data and computing none of its
/// arguments: what the printed body raises on its internal queue, as the
/// engine raises it, and what cannot fail.
fn raised_by_a_send(action: &Action) -> bool {
    !action.delays()
        && !action.delay_invalid
        && raised_for_itself(&action.event)
        && action.eventexpr.is_empty()
        && action.native_event.is_empty()
        && action.native_target.is_empty()
        && crate::scxml_self_send::sends_to_internal_queue(action)
        && !action.send_type_host_served
        && !action.send_type_unsupported
        && !action.target_unsupported
        && !crate::forge::journal::is_journal_send(action)
        && action.params.is_empty()
        && action.namelist.trim().is_empty()
        && action.content.is_empty()
        && action.contentexpr.is_empty()
        && action.native_content_value.is_empty()
        && action.idlocation.is_empty()
        && action.native_idlocation.is_empty()
}

/// The ids of `model`'s invocations of a local child session, which a
/// `<send>` names as `#_<id>`: every `<invoke type="scxml">` whose child is
/// no Mesh peer (docs/adr/0168, stage 2, step 5).
fn invoked_sessions(model: &SCXMLModel) -> BTreeSet<&str> {
    model
        .states
        .values()
        .flat_map(|state| &state.invokes)
        .filter_map(|invoke| match invoke {
            Invoke::Scxml(info) if info.remote_mesh_target.is_none() => {
                Some(info.common.base.invoke_id.as_str())
            }
            _ => None,
        })
        .collect()
}

/// What keeps `invoke` out of the compiled class, or `None` for one the
/// printed body starts (docs/adr/0168, stage 2, step 5): a local `<invoke
/// type="scxml">` whose start can raise nothing on the internal queue. Its
/// child needs no script engine, whose start can fail; every argument it hands
/// the child is one the static lowering proved computed; its `idlocation`, if
/// it has one, is the statement the static lowering wrote, which writes an id
/// the variable is proven to hold; and it has no `<finalize>` body (the static
/// data model runs none). `autoforward` keeps nothing out: the copy reaches
/// the child's own queue. Its start, its cancel and the events its child sends
/// are the policy's own code in both forms, and the child is hosted by an
/// `Engine` of its document in both.
fn refused_invocation(invoke: &Invoke) -> Option<RefusedInvocation> {
    let info = match invoke {
        Invoke::Scxml(info) => info,
        Invoke::Hybrid(_) => return Some(RefusedInvocation::Computed),
        Invoke::MeshRpc(_) => return Some(RefusedInvocation::HostRun),
        Invoke::Unsupported(info) if info.host_served => return Some(RefusedInvocation::HostRun),
        Invoke::Unsupported(_) => return Some(RefusedInvocation::Unsupported),
    };
    let common = &info.common;
    if info.remote_mesh_target.is_some() {
        Some(RefusedInvocation::MeshPeer)
    } else if common.child_needs_script_engine {
        Some(RefusedInvocation::ScriptChild)
    } else if common.base.params.iter().any(|param| param.native_fails) {
        Some(RefusedInvocation::FailingArgument)
    } else if !common.base.idlocation.is_empty() && common.native_idlocation.is_empty() {
        Some(RefusedInvocation::UnloweredIdlocation)
    } else if !info.finalize_content.trim().is_empty() {
        Some(RefusedInvocation::Finalize)
    } else {
        None
    }
}

/// Whether `action` is a `<send>` at once of a named event to `#_<id>`, where
/// `<id>` is one of `invoked`, carrying no data and computing none of its
/// arguments: what the printed body delivers to the child by the policy's own
/// code, as the engine's content does, or answers with `error.communication`
/// where the child is not running (docs/adr/0168, stage 2, step 5). A delayed
/// one waits in the engine's queue of routed sends, which a printed body keeps
/// none of.
fn sent_to_an_invocation(action: &Action, invoked: &BTreeSet<&str>) -> bool {
    !action.delays()
        && !action.delay_invalid
        && !action.event.is_empty()
        && action.eventexpr.is_empty()
        && action.native_event.is_empty()
        && action.targetexpr.is_empty()
        && action.native_target.is_empty()
        && action
            .target
            .strip_prefix("#_")
            .is_some_and(|id| invoked.contains(id))
        && (action.send_type.is_empty()
            || action.send_type == crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE)
        && action.typeexpr.is_empty()
        && !action.send_type_host_served
        && !action.send_type_unsupported
        && !action.target_unsupported
        && !crate::forge::journal::is_journal_send(action)
        && action.params.is_empty()
        && action.namelist.trim().is_empty()
        && action.content.is_empty()
        && action.contentexpr.is_empty()
        && action.native_content_value.is_empty()
        && action.idlocation.is_empty()
        && action.native_idlocation.is_empty()
}

/// Whether `action`, or content nested in it, reads what the engine binds for
/// the event being processed, or reaches the engine itself
/// ([`reaches_the_engine`]).
fn binds_the_event(action: &Action) -> bool {
    [
        &action.native_code,
        &action.native_cond,
        &action.native_sendid,
        &action.native_action_rendered,
    ]
    .into_iter()
    .any(|text| reaches_the_engine(text))
        || action
            .branch_conditions()
            .any(|branch| reaches_the_engine(&branch.native_cond))
        || action
            .nested_blocks()
            .iter()
            .any(|block| block.actions.iter().any(binds_the_event))
}

/// Whether `text`, code the static lowering wrote for a statement or a guard,
/// reaches the engine (`engine.`, the name every lowering spells it by) or
/// reads a field the engine fills as it takes an event (`pending_event_`:
/// `_event`'s name and metadata, the person it was said for). A printed body
/// keeps neither.
fn reaches_the_engine(text: &str) -> bool {
    text.contains("engine.") || text.contains("self.pending_event_")
}

/// Whether `text`, a guard the static lowering wrote, reads the typed payload
/// of an event: the data both forms hand a guard, under the one name the
/// guard macro spells it (`sce_event_data`).
fn reads_the_payload(text: &str) -> bool {
    text.contains("sce_event_data")
}

/// Whether `model`'s machine keeps time ([`EffectPlan::keeps_time`]): it
/// samples a turn (docs/adr/0172), or its content arms or cancels a delayed
/// send. A send at once to `#_internal` arms nothing.
fn keeps_time(model: &SCXMLModel) -> bool {
    crate::forge::turn_sample::samples(model)
        || model.states.values().any(|state| {
            state
                .on_entry_blocks
                .iter()
                .flatten()
                .chain(state.on_exit_blocks.iter().flatten())
                .chain(&state.initial_transition_actions)
                .chain(&state.initial_history_default_actions)
                .chain(state.transitions.iter().flat_map(|t| &t.actions))
                .any(arms_or_cancels)
        })
}

/// Whether `action`, or content nested in it, is a `<send>` that waits for a
/// delay or a `<cancel>`.
fn arms_or_cancels(action: &Action) -> bool {
    let arms = match action.action_type.as_str() {
        "send" => action.delays(),
        "cancel" => true,
        _ => false,
    };
    arms || action
        .nested_blocks()
        .iter()
        .any(|block| block.actions.iter().any(arms_or_cancels))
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
    fn a_delayed_send_to_itself_and_a_cancel_keep_time_and_the_class() {
        let model = model_of(
            r#"<state id="idle">
                <onentry><send event="beat" id="beat" delay="25ms"/></onentry>
                <onexit><cancel sendid="beat"/></onexit>
                <transition event="beat" target="idle"/>
                <transition event="stop" target="done"/>
            </state>
            <final id="done"/>"#,
        );
        let plan = plan_of(&model).expect("of the class");
        assert!(plan.keeps_time, "it arms and cancels a delayed send");
        // The self-transition exits and enters `idle` again: its onexit
        // cancels, its onentry arms anew.
        let beat = effect(&plan, 0, event(&model, "beat"), 0);
        assert_eq!(beat.exits, [0]);
        assert_eq!(beat.entries, [step(0, false)]);
        assert!(
            !plan_of(&model_of(NESTED)).expect("of the class").keeps_time,
            "a machine of host calls alone keeps no time"
        );
    }

    #[test]
    fn a_computed_delay_is_of_the_class_only_where_it_is_proven_a_time() {
        let mut model = model_of(
            r#"<state id="idle">
                <onentry><send event="beat" delay="25ms"/></onentry>
                <transition event="beat" target="idle"/>
            </state>"#,
        );
        // The delay as the static lowering writes a `delayexpr` of a count
        // joined to its unit, which can be no time unless it is proven one.
        let send = &mut model.states.get_mut("idle").expect("idle").on_entry_blocks[0][0];
        send.delay.clear();
        send.delay_ms = 0;
        send.delayexpr = "wait + 'ms'".to_string();
        send.native_delay_ms = "delay_of_count(self.wait, DelayUnit::Milliseconds)".to_string();
        assert_eq!(
            plan_of(&model).expect_err("a delay that can be no time"),
            OutsideClass::Content {
                state: "idle".to_string()
            }
        );
        model.states.get_mut("idle").expect("idle").on_entry_blocks[0][0].native_delay_ms_total =
            true;
        let plan = plan_of(&model).expect("a delay proven a time is of the class");
        assert!(plan.keeps_time);
    }

    #[test]
    fn an_eventless_transition_is_of_the_class_in_the_null_events_cell() {
        let model =
            model_of(r#"<state id="idle"><transition target="next"/></state><state id="next"/>"#);
        let plan = plan_of(&model).expect("of the class");
        assert!(
            plan.macrostep,
            "an eventless transition completes a macrostep"
        );
        let null_event =
            u16::try_from(crate::generator::rust_numbered_events(&model).len()).expect("a u16");
        assert_eq!(
            *effect(&plan, 0, null_event, 0),
            Effect {
                exits: vec![0],
                content: None,
                entries: vec![step(1, false)],
                next: 1,
                ends: false,
            }
        );
        assert!(
            !plan_of(&model_of(NESTED)).expect("of the class").macrostep,
            "a machine of host calls alone is of the reactive class"
        );
    }

    #[test]
    fn a_raise_and_a_send_to_the_internal_queue_answered_in_turn_are_of_the_class() {
        let model = model_of(
            r##"<state id="idle">
                <transition event="go" target="busy">
                    <raise event="first"/><send event="second" target="#_internal"/>
                </transition>
            </state>
            <state id="busy"><transition event="first" target="half"/></state>
            <state id="half"><transition event="second" target="idle"/></state>"##,
        );
        let plan = plan_of(&model).expect("of the class");
        assert!(plan.macrostep, "it raises events for itself");
        assert!(
            !plan.keeps_time,
            "a send at once to #_internal arms nothing"
        );
        // The transition that raises runs its content: the raises are its own.
        let go = effect(&plan, 0, event(&model, "go"), 0);
        assert_eq!(go.content, Some(0));
        assert_eq!(effect(&plan, 1, event(&model, "first"), 0).next, 2);
    }

    #[test]
    fn an_eventless_guard_that_reads_a_payload_keeps_its_document_out() {
        let mut model =
            model_of(r#"<state id="idle"><transition target="next"/></state><state id="next"/>"#);
        // The guard as the static lowering writes one that reads a payload,
        // set on the analysed model as the generator's lowering sets it.
        model.states.get_mut("idle").expect("idle").transitions[0].native_guard =
            "matches!(sce_event_data, ProbeEventData::Go(ev) if ev.ready)".to_string();
        assert_eq!(
            plan_of(&model).expect_err("an eventless guard has no payload to read"),
            OutsideClass::EventBinding
        );
    }

    #[test]
    fn a_send_the_printed_body_does_not_arm_keeps_its_document_out() {
        // At once: an event put on the external queue in a macrostep, which the
        // printed body keeps none of.
        assert_eq!(
            plan_of(&model_of(
                r#"<state id="idle"><onentry><send event="go"/></onentry>
                   <transition event="go" target="idle"/></state>"#
            ))
            .expect_err("outside the class"),
            OutsideClass::Content {
                state: "idle".to_string()
            }
        );
    }

    /// StateIds: idle 0, work 1, first 2, finished 3.
    const DONE: &str = r#"
        <state id="idle"><transition event="go" target="work"/></state>
        <state id="work" initial="first">
            <state id="first"><transition event="finish" target="finished"/></state>
            <final id="finished"/>
            <transition event="done.state.work" target="idle"/>
        </state>"#;

    #[test]
    fn a_final_below_a_state_raises_its_parents_done_event_in_the_class() {
        let model = model_of(DONE);
        let plan = plan_of(&model).expect("of the class");
        assert_eq!(
            plan.finals,
            [PlanFinal {
                state: 3,
                done_of: Some(1),
                donedata: false,
            }]
        );
        assert_eq!(plan.final_entry(3), Some(&plan.finals[0]));
        assert!(
            plan.macrostep,
            "the done event is taken off the internal queue in the macrostep"
        );
        assert!(!plan.keeps_done_data);
        // Entering the final: its entry raises the done event, which its
        // ancestor's transition takes from the final, exiting it and `work`.
        let finish = effect(&plan, 2, event(&model, "finish"), 0);
        assert_eq!(finish.entries, [step(3, false)]);
        assert_eq!((finish.next, finish.ends), (3, false));
        let done = effect(&plan, 3, event(&model, "done.state.work"), 0);
        assert_eq!(done.exits, [3, 1]);
        assert_eq!(done.next, 0);
    }

    /// The model of a document whose `idle` state's `go` enters `done`, a
    /// top-level `<final>` (StateId 1), carrying `donedata`, as the static
    /// lowering leaves it.
    fn with_donedata(donedata: DoneData) -> SCXMLModel {
        let mut model = model_of(
            r#"<state id="idle"><transition event="go" target="done"/></state><final id="done"/>"#,
        );
        model.states.get_mut("done").expect("done").donedata = Some(donedata);
        model
    }

    #[test]
    fn a_donedata_that_cannot_fail_is_of_the_class_and_kept_for_the_run() {
        let param = |native_fails: bool| crate::model::DoneDataParam {
            name: "n".to_string(),
            native_value: "ScriptValue::Integer(i64::from(self.n))".to_string(),
            native_fails,
            ..crate::model::DoneDataParam::default()
        };
        let admitted = [
            DoneData {
                params: vec![param(false), param(false)],
                ..DoneData::default()
            },
            DoneData {
                content: DoneDataContent::InlineText("finished".to_string()),
                ..DoneData::default()
            },
            DoneData {
                content: DoneDataContent::InlineText("finished".to_string()),
                native_content: "\"finished\"".to_string(),
                ..DoneData::default()
            },
            DoneData {
                native_content_value: "ScriptValue::Integer(i64::from(self.n))".to_string(),
                ..DoneData::default()
            },
        ];
        for donedata in admitted {
            let plan = plan_of(&with_donedata(donedata.clone()))
                .unwrap_or_else(|refused| panic!("{donedata:?}: {refused}"));
            assert!(plan.keeps_done_data, "{donedata:?}");
            assert_eq!(
                plan.finals,
                [PlanFinal {
                    state: 1,
                    done_of: None,
                    donedata: true,
                }]
            );
        }
        let refused = [
            DoneData {
                params: vec![param(false), param(true)],
                ..DoneData::default()
            },
            DoneData {
                params: vec![crate::model::DoneDataParam {
                    name: "n".to_string(),
                    location: Some(String::new()),
                    ..crate::model::DoneDataParam::default()
                }],
                ..DoneData::default()
            },
            DoneData {
                native_content_value: "ScriptValue::Integer(i64::from(self.n))".to_string(),
                native_content_value_fails: true,
                ..DoneData::default()
            },
            DoneData {
                content: DoneDataContent::Expression("n".to_string()),
                ..DoneData::default()
            },
        ];
        for donedata in refused {
            assert_eq!(
                plan_of(&with_donedata(donedata.clone())).expect_err("it can fail"),
                OutsideClass::DoneData {
                    state: "done".to_string()
                },
                "{donedata:?}"
            );
        }
        // Inline text is an expression an ECMAScript data model evaluates.
        let mut evaluated = with_donedata(DoneData {
            content: DoneDataContent::InlineText("finished".to_string()),
            ..DoneData::default()
        });
        evaluated.datamodel = Datamodel::EcmaScript;
        assert_eq!(
            plan_of(&evaluated).expect_err("a script engine evaluates it"),
            OutsideClass::DoneData {
                state: "done".to_string()
            }
        );
    }

    /// StateIds: idle 0, busy 1. `busy` invokes `job`, forwarding it every
    /// external event, and sends its child `ping`; `job` ends on `ping`, which
    /// its parent hears as `done.invoke.job`.
    const INVOKING: &str = r##"
        <state id="idle"><transition event="go" target="busy"/></state>
        <state id="busy">
            <invoke type="scxml" id="job" autoforward="true">
                <content>
                    <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                           datamodel="null" initial="work">
                        <state id="work"><transition event="ping" target="end"/></state>
                        <final id="end"/>
                    </scxml>
                </content>
            </invoke>
            <transition event="poke"><send event="ping" target="#_job"/></transition>
            <transition event="done.invoke.job" target="idle"/>
        </state>"##;

    /// The model of `INVOKING` with its `<invoke>` changed by `change`, as the
    /// static lowering or the parser would have left it.
    fn invoking_with(change: impl Fn(&mut crate::model::ScxmlInvokeInfo)) -> SCXMLModel {
        let mut model = model_of(INVOKING);
        for invoke in model
            .states
            .values_mut()
            .flat_map(|state| state.invokes.iter_mut())
        {
            if let Invoke::Scxml(info) = invoke {
                change(info);
            }
        }
        model
    }

    #[test]
    fn an_invocation_whose_start_raises_nothing_is_of_the_class() {
        let model = model_of(INVOKING);
        let plan = plan_of(&model).expect("of the class");
        assert_eq!(plan.invoking, [1], "busy's entry defers, its exit cancels");
        assert!(plan.autoforward);
        assert!(
            plan.keeps_time,
            "a child reads its parent's clock and is ticked by it"
        );
        assert!(
            plan.macrostep,
            "a child starts once the macrostep that entered its state is complete"
        );
        // Taking the child's done event leaves `busy`, whose exit cancels it.
        let done = effect(&plan, 1, event(&model, "done.invoke.job"), 0);
        assert_eq!((done.exits.as_slice(), done.next), (&[1u16][..], 0));
        // The send to the child is the content of the transition that makes it.
        assert!(effect(&plan, 1, event(&model, "poke"), 0).content.is_some());
        // No invocation, no autoforward, nothing forced.
        let plain = plan_of(&model_of(NESTED)).expect("of the class");
        assert!(plain.invoking.is_empty() && !plain.autoforward);
    }

    #[test]
    fn an_invocation_whose_start_can_raise_keeps_its_document_out() {
        let refused = |model: &SCXMLModel, form: RefusedInvocation| {
            assert_eq!(
                plan_of(model).expect_err("outside the class"),
                OutsideClass::Invocation {
                    state: "busy".to_string(),
                    invoke: "job".to_string(),
                    form,
                }
            );
        };
        refused(
            &invoking_with(|info| info.common.child_needs_script_engine = true),
            RefusedInvocation::ScriptChild,
        );
        refused(
            &invoking_with(|info| {
                info.common.base.params.push(crate::model::Param {
                    name: "n".to_string(),
                    expr: "big + 1".to_string(),
                    native_seed: "self.big.checked_add(1)?".to_string(),
                    native_fails: true,
                    ..crate::model::Param::default()
                })
            }),
            RefusedInvocation::FailingArgument,
        );
        refused(
            &invoking_with(|info| info.common.base.idlocation = "where".to_string()),
            RefusedInvocation::UnloweredIdlocation,
        );
        refused(
            &invoking_with(|info| info.finalize_content = "seen = 1".to_string()),
            RefusedInvocation::Finalize,
        );
        refused(
            &invoking_with(|info| info.remote_mesh_target = Some("peer".to_string())),
            RefusedInvocation::MeshPeer,
        );
        // An argument the lowering proved computed, and an idlocation it wrote,
        // keep nothing out.
        let admitted = invoking_with(|info| {
            info.common.base.params.push(crate::model::Param {
                name: "n".to_string(),
                expr: "1".to_string(),
                native_seed: "1".to_string(),
                ..crate::model::Param::default()
            });
            info.common.base.idlocation = "where".to_string();
            info.common.native_idlocation = "self.write_where(&generated_invoke_id)".to_string();
        });
        assert!(plan_of(&admitted).is_ok());
        // A type no processor implements starts no session.
        assert_eq!(
            plan_of(&model_of(
                r#"<state id="idle"><invoke type="x-sce-nothing" id="none"/></state>"#
            ))
            .expect_err("outside the class"),
            OutsideClass::Invocation {
                state: "idle".to_string(),
                invoke: "none".to_string(),
                form: RefusedInvocation::Unsupported,
            }
        );
    }

    #[test]
    fn a_send_to_an_invocation_is_of_the_class_only_at_once_and_bare() {
        let outside = |model: &SCXMLModel, what: &str| {
            assert_eq!(
                plan_of(model).expect_err("outside the class"),
                OutsideClass::Content {
                    state: "busy".to_string()
                },
                "{what}"
            );
        };
        for send in [
            r##"<send event="ping" target="#_job" delay="10ms"/>"##,
            r##"<send event="ping" target="#_nobody"/>"##,
        ] {
            outside(
                &model_of(&INVOKING.replace(r##"<send event="ping" target="#_job"/>"##, send)),
                send,
            );
        }
        // A send that carries data: the null data model admits no `<param>`, so
        // the argument is the one the static lowering would have left on it.
        let mut carrying = model_of(INVOKING);
        for send in carrying
            .states
            .values_mut()
            .flat_map(|state| state.transitions.iter_mut())
            .flat_map(|transition| transition.actions.iter_mut())
            .filter(|action| action.action_type == "send")
        {
            send.params.push(crate::model::Param {
                name: "n".to_string(),
                expr: "1".to_string(),
                native_seed: "1".to_string(),
                ..crate::model::Param::default()
            });
        }
        outside(&carrying, "a send to #_job carrying n");
    }

    #[test]
    fn a_document_outside_the_class_is_refused_with_its_reason() {
        let refused = |body: &str| plan_of(&model_of(body)).expect_err("outside the class");
        // An error event the document raises for itself, which the engine
        // counts and cuts off while an error is answered.
        assert_eq!(
            refused(r#"<state id="idle"><onentry><raise event="error.mine"/></onentry></state>"#),
            OutsideClass::Content {
                state: "idle".to_string()
            }
        );
        // A raise whose answer raises again, which no depth bounds.
        assert_eq!(
            refused(
                r#"<state id="idle"><onentry><raise event="again"/></onentry>
                   <transition event="again" target="idle"/></state>"#
            ),
            OutsideClass::InternalQueue
        );
        assert_eq!(
            refused(r#"<parallel id="idle"><state id="a"/><state id="b"/></parallel>"#),
            OutsideClass::NotRowWalk
        );
    }
}
