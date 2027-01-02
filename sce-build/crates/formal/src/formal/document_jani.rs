// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A document's second encoding (docs/adr/0119, D2): the JANI model (Budde,
//! Dehnert, Hahn, Hartmanns, Junges and Turrini, TACAS 2017) of the document
//! whose TLA+ module `super::document_model` writes, from the same tables and
//! operators ([`ModelTables`]), for Storm to read.
//!
//! JANI holds variables of bounded type, guards and assignments, and no set,
//! sequence or recursion, so Appendix D cannot be written in it once and given
//! tables, as `docs/formal/AppendixD.tla` is. The model is Appendix D
//! specialised to the document instead: the control of a run (the
//! configuration, the history recorded, the two queues and the delayed sends,
//! the current event, the phase, what the last step told, the events that came
//! from outside and the outcome) is evaluated here, step by step, by the
//! operators of AppendixD.tla written again over the tables, and the datamodel
//! is left to the model, each step an edge whose guard is the values of the
//! conditions that select it and whose assignments are what its blocks write.
//! It is partial evaluation of the semantics with the data held symbolic
//! (Jones, Gomard and Sestoft, *Partial Evaluation and Automatic Program
//! Generation*, 1993), and its output is checked rather than the generator
//! proved: the state graph Storm builds of it must be the graph TLC writes of
//! the TLA+ module, state by state (D4.1), and every run TLC accepts must be a
//! path of it (D4.2), which `super::quantities` judges.
//!
//! The control is one bounded variable, `control`, whose values are the
//! controls the evaluation reached, in the order it reached them; each
//! `<data>` is a variable `data_<id>`. [`Encoding::state`] gives a state of
//! the model as the state of the TLA+ module it stands for, over the module's
//! own variables.
//!
//! The machine is deterministic: given the values of its conditions, at most
//! one step of the interpreter is enabled, as in AppendixD.tla with every part
//! in. The environment's choices are edges of their own: a delayed send coming
//! due (`Due`) and an event arriving from outside (`Arrive`), at any moment
//! the interpreter is running, as the TLA+ module takes them. No distribution
//! is given to any choice yet: every edge is taken with probability one, and
//! the model is the Markov decision process whose every choice is the
//! environment's or the interleaving of the environment with the machine. A
//! distribution is an assumption of a properties document (D2) and weighs only
//! these edges, never the machine's, which has no choice to weigh.
//!
//! What the TLA+ generator refuses has no model here either (D5): the tables
//! are the ones it writes, so a refused document is refused before anything is
//! evaluated. A document whose control takes more values than
//! [`LARGEST_CONTROL`], or one step of which is selected under more sets of
//! condition values than [`LARGEST_PATHS`], is refused by name, never written
//! in part.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Map, Value as Json};

use super::document_flat::{ACTIVE, RECORDED};
use super::document_index::Doc;
use super::document_model::{
    self, state_field, Arithmetic, Capacities, Comparison, Held, ModelTables, Term, Timer, Ty,
};
use super::tla_value::{State, Value};
use super::FormalError;
use crate::model::SCXMLModel;

/// The most values the control of a run may take in a model. Each is a value
/// of the variable `control` and a set of edges, so the bound is what keeps a
/// document whose control does not end (a queue that grows on every step) from
/// being enumerated for ever.
pub const LARGEST_CONTROL: usize = 100_000;

/// The most sets of condition values one step of one control may be selected
/// under: each is an edge, and their count doubles with each condition a
/// selection consults.
pub const LARGEST_PATHS: usize = 4096;

/// The variable of the model that holds the control of a run.
pub const CONTROL: &str = "control";

/// The one location of the model's automaton: the control is a variable.
const LOCATION: &str = "run";

/// The automaton's name.
const AUTOMATON: &str = "machine";

/// What AppendixD.tla's `outcome` is before the session ends (`None`).
pub const NO_OUTCOME: &str = "<none>";

/// The operators of JANI this model writes that are not ASCII: conjunction,
/// disjunction, negation, inequality and the order that admits equality.
/// Greater-than and greater-or-equal are JANI's derived operators, which a
/// model must declare as a feature; they are written as less-than and
/// less-or-equal with their operands swapped.
const AND: &str = "\u{2227}";
const OR: &str = "\u{2228}";
const NOT: &str = "\u{ac}";
const NOT_EQUAL: &str = "\u{2260}";
const LESS_OR_EQUAL: &str = "\u{2264}";

/// An event's name as the sequence of its tokens; the empty one is no event.
pub type Event = Vec<String>;

/// A delayed send pending (Effects.tla's `$pending`): its event, the id it
/// was made under or none, and the mark that tells it apart from every other
/// send pending.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pending {
    pub event: Event,
    pub id: Option<String>,
    pub mark: u32,
}

/// The variable of the model a `<data>` is held in.
pub fn data_variable(name: &str) -> String {
    format!("data_{name}")
}

/// AppendixD.tla's `phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    Start,
    Loop,
    Exit,
    End,
}

impl Phase {
    /// The phase as AppendixD.tla spells it.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Start => "start",
            Phase::Loop => "loop",
            Phase::Exit => "exit",
            Phase::End => "end",
        }
    }
}

/// AppendixD.tla's `told`: what the last step exited, which rows it took and
/// what it entered, in order. States are numbered by their place in the
/// document order, rows from 1. The calls of the host the step made
/// (`told.called`) are not held: a call changes no value and puts nothing on
/// a queue, and `super::quantities` compares TLC's states without them.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Told {
    pub exited: Vec<usize>,
    pub fired: Vec<usize>,
    pub entered: Vec<usize>,
}

/// The control of a run: every variable of AppendixD.tla but the datamodel.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Control {
    pub configuration: BTreeSet<usize>,
    /// The value recorded of each `<history>`, every one of the document.
    pub history: BTreeMap<usize, BTreeSet<usize>>,
    pub internal: Vec<Event>,
    pub external: Vec<Event>,
    pub delayed: Vec<Pending>,
    /// Whether the delayed sends were ever more than their capacity at once
    /// (the flat module's `over`), which no state the module checks holds.
    pub delayed_over: bool,
    pub event: Event,
    pub phase: Phase,
    pub told: Told,
    pub arrived: u32,
    pub outcome: Option<usize>,
}

/// The kind of a step, the action of its edge: the interpreter's five and the
/// environment's two, as AppendixD.tla names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    Start,
    Eventless,
    Internal,
    External,
    Stop,
    Due,
    Arrive,
}

impl Action {
    pub const ALL: [Action; 7] = [
        Action::Start,
        Action::Eventless,
        Action::Internal,
        Action::External,
        Action::Stop,
        Action::Due,
        Action::Arrive,
    ];

    /// The action's name in the model, which is the kind of step a run trace
    /// names for the interpreter's (`crate::run_trace`).
    pub fn name(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Eventless => "eventless",
            Action::Internal => "internal",
            Action::External => "external",
            Action::Stop => "stop",
            Action::Due => "due",
            Action::Arrive => "arrive",
        }
    }

    /// The action named `name`.
    pub fn named(name: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|action| action.name() == name)
    }

    /// Whether the step is the environment's, which no run says.
    pub fn of_environment(self) -> bool {
        matches!(self, Action::Due | Action::Arrive)
    }
}

/// The environment the model is of: what a TLC configuration of the TLA+
/// module gives `Outside` and `MaxOutside`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Environment {
    /// The events that may come from outside, each the sequence of its tokens.
    pub outside: Vec<Event>,
    /// The most of them that come.
    pub max_outside: u32,
}

/// A document's JANI model: its name, its text, and how its states read as the
/// TLA+ module's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JaniModel {
    pub name: String,
    pub text: String,
    pub encoding: Encoding,
}

/// How a state of the JANI model reads as a state of the TLA+ module: the
/// controls by their value of `control`, and the names of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoding {
    order: Vec<String>,
    histories: Vec<usize>,
    data: Vec<(String, Ty)>,
    controls: Vec<Control>,
    /// The rows of each source's own transitions, in document order
    /// (AppendixD.tla's `TransitionsOf`).
    transitions_of: BTreeMap<String, Vec<usize>>,
    /// The slots of each queue the TLA+ module holds (docs/adr/0156, D17).
    capacities: Capacities,
}

impl Encoding {
    /// How many values the control takes.
    pub fn control_count(&self) -> usize {
        self.controls.len()
    }

    /// The row of the transition a run trace names by its source and its
    /// position among that source's transitions, or 0, which is no row, as
    /// the trace module's `TraceRow` reads it.
    pub fn trace_row(&self, source: &str, index: u32) -> i64 {
        self.transitions_of
            .get(source)
            .and_then(|rows| rows.get(usize::try_from(index).ok()?))
            .map_or(0, |&row| i64::try_from(row).unwrap_or(0))
    }

    /// `states` as the record of one flag a state a configuration may hold
    /// (the flat module's `FlatStates`, each by its field,
    /// `document_model::state_field`, docs/adr/0156, D17): how the TLA+
    /// module holds the configuration and each history's value.
    fn held(&self, states: &BTreeSet<usize>) -> Value {
        Value::function(
            (0..self.order.len())
                .filter(|s| !self.histories.contains(s))
                .map(|s| {
                    (
                        Value::string(&state_field(&self.order[s])),
                        Value::Bool(states.contains(&s)),
                    )
                })
                .collect(),
        )
    }

    /// The configuration `ids` as the TLA+ module holds it: the record of
    /// one flag a state, those of the states of those ids TRUE.
    pub fn active(&self, ids: &[String]) -> Value {
        let states = (0..self.order.len())
            .filter(|&s| ids.contains(&self.order[s]))
            .collect();
        self.held(&states)
    }

    /// The state of the TLA+ module that the state of the JANI model whose
    /// variables have `valuation` stands for, over the module's variables.
    pub fn state(&self, valuation: &Map<String, Json>) -> Result<State, String> {
        let control = valuation
            .get(CONTROL)
            .and_then(Json::as_u64)
            .and_then(|control| usize::try_from(control).ok())
            .ok_or_else(|| format!("the valuation gives no {CONTROL}: {valuation:?}"))?;
        let c = self
            .controls
            .get(control)
            .ok_or_else(|| format!("{CONTROL} = {control}, which the model gives no control"))?;
        let mut data = BTreeMap::new();
        for (name, ty) in &self.data {
            let variable = data_variable(name);
            let value = match (ty, valuation.get(&variable)) {
                (Ty::Int, Some(Json::Number(number))) => Value::Int(
                    number
                        .as_i64()
                        .ok_or_else(|| format!("{variable} = {number}, which is no integer"))?,
                ),
                (Ty::Bool, Some(Json::Bool(value))) => Value::Bool(*value),
                (_, other) => {
                    return Err(format!(
                        "the valuation gives {variable} as {other:?}, not {}",
                        ty.word()
                    ))
                }
            };
            data.insert(Value::string(name), value);
        }
        let name = |state: usize| Value::string(&self.order[state]);
        let names = |states: &[usize]| Value::Seq(states.iter().map(|&s| name(s)).collect());
        let event = |event: &Event| document_model::event_state(&event.join("."));
        let empty = BTreeSet::new();
        let mut state = State::new();
        state.insert(ACTIVE.to_string(), self.held(&c.configuration));
        state.insert(
            RECORDED.to_string(),
            Value::function(
                self.histories
                    .iter()
                    .map(|&h| {
                        (
                            Value::string(&state_field(&self.order[h])),
                            self.held(c.history.get(&h).unwrap_or(&empty)),
                        )
                    })
                    .collect(),
            ),
        );
        state.insert("datamodel".to_string(), Value::function(data));
        let events = self.capacities.events.slots;
        let delayed = self.capacities.delayed.slots;
        state.insert(
            "internalQueue".to_string(),
            slots(&c.internal, events, "the internal queue")?,
        );
        state.insert(
            "externalQueue".to_string(),
            slots(&c.external, events, "the external queue")?,
        );
        if c.delayed_over {
            return Err(format!(
                "the delayed sends were more than their capacity of {delayed} at once"
            ));
        }
        state.insert("delayed".to_string(), pending_slots(&c.delayed, delayed)?);
        state.insert("currentEvent".to_string(), event(&c.event));
        state.insert("phase".to_string(), Value::string(c.phase.name()));
        state.insert(
            "told".to_string(),
            Value::record([
                ("exited", names(&c.told.exited)),
                (
                    "fired",
                    Value::Seq(
                        c.told
                            .fired
                            .iter()
                            .map(|&row| Value::Int(i64::try_from(row).unwrap_or(i64::MAX)))
                            .collect(),
                    ),
                ),
                ("entered", names(&c.told.entered)),
            ]),
        );
        state.insert("arrived".to_string(), Value::Int(i64::from(c.arrived)));
        state.insert(
            "outcome".to_string(),
            Value::string(c.outcome.map_or(NO_OUTCOME, |s| self.order[s].as_str())),
        );
        // No state this encoding holds is left to invoke, no seam is called
        // and no completion of a call is held: a document that calls one is a
        // `sce-static` document, whose typed data this encoding refuses
        // (`typed_refusals`).
        state.insert("invoking".to_string(), Value::Set(BTreeSet::new()));
        state.insert("services".to_string(), Value::function(BTreeMap::new()));
        state.insert("awaited".to_string(), Value::Seq(Vec::new()));
        Ok(state)
    }
}

/// `events` as the TLA+ module holds a queue of `capacity` slots
/// (docs/adr/0156, D17): their count, that the queue was never given more
/// than its capacity, and a slot an event, the event of no name past the
/// count; or why the module holds no such state, where the events are more
/// than the capacity.
fn slots(events: &[Event], capacity: usize, queue: &str) -> Result<Value, String> {
    if events.len() > capacity {
        return Err(format!(
            "{queue} holds {} events, past its capacity of {capacity}",
            events.len()
        ));
    }
    let mut fields = BTreeMap::new();
    fields.insert(
        Value::string("len"),
        Value::Int(i64::try_from(events.len()).unwrap_or(i64::MAX)),
    );
    fields.insert(Value::string("over"), Value::Bool(false));
    for slot in 1..=capacity {
        let held = events.get(slot - 1).map_or_else(
            || document_model::event_state(""),
            |event| document_model::event_state(&event.join(".")),
        );
        fields.insert(Value::string(&format!("s{slot}")), held);
    }
    Ok(Value::function(fields))
}

/// `pending` as the TLA+ module holds the delayed sends in `capacity` slots
/// (docs/adr/0156, D17): their count, that they were never more than the
/// capacity, and a slot a send pending, past the count the one of the event
/// of no name, of no id and of the mark 0; or why the module holds no such
/// state. Every send is due onto the external queue and tells no output:
/// the second encoding reads no document of a typed datamodel, and only
/// such a document's `<send>` is made to `#_internal` or out of the
/// session (`document_model::write` refuses the target of any other).
fn pending_slots(pending: &[Pending], capacity: usize) -> Result<Value, String> {
    if pending.len() > capacity {
        return Err(format!(
            "the delayed sends hold {} sends, past their capacity of {capacity}",
            pending.len()
        ));
    }
    let absent = || Value::record([("Absent", Value::string(document_model::UNIT_VALUE))]);
    let held = |send: Option<&Pending>| match send {
        Some(send) => Value::record([
            ("event", document_model::event_state(&send.event.join("."))),
            (
                "id",
                send.id.as_ref().map_or_else(absent, |id| {
                    Value::record([(
                        "Present",
                        Value::Seq(
                            id.chars()
                                .map(|c| Value::Int(i64::from(u32::from(c))))
                                .collect(),
                        ),
                    )])
                }),
            ),
            ("mark", Value::Int(i64::from(send.mark))),
            ("internal", Value::Bool(false)),
            ("out", Value::Seq(Vec::new())),
        ]),
        None => Value::record([
            ("event", document_model::event_state("")),
            ("id", absent()),
            ("mark", Value::Int(0)),
            ("internal", Value::Bool(false)),
            ("out", Value::Seq(Vec::new())),
        ]),
    };
    let mut fields = BTreeMap::new();
    fields.insert(
        Value::string("len"),
        Value::Int(i64::try_from(pending.len()).unwrap_or(i64::MAX)),
    );
    fields.insert(Value::string("over"), Value::Bool(false));
    for slot in 1..=capacity {
        fields.insert(
            Value::string(&format!("s{slot}")),
            held(pending.get(slot - 1)),
        );
    }
    Ok(Value::function(fields))
}

/// The least mark from 1 that no send of `armed`, the marks of the sends
/// pending as the step began, and none of `now` holds (Effects.tla's
/// `FreeMark`).
fn free_mark(armed: &[u32], now: &[Pending]) -> u32 {
    (1..)
        .find(|mark| !armed.contains(mark) && !now.iter().any(|send| send.mark == *mark))
        .unwrap_or(u32::MAX)
}

/// The interpreter's global variables as one value, as AppendixD.tla's
/// `Machine` holds them, the datamodel as a term over the data of the state
/// the step starts from.
#[derive(Debug, Clone)]
struct Machine {
    conf: BTreeSet<usize>,
    hist: BTreeMap<usize, BTreeSet<usize>>,
    data: BTreeMap<String, Term>,
    intq: Vec<Event>,
    extq: Vec<Event>,
    delayed: Vec<Pending>,
    /// The marks of the sends pending as the step began.
    armed: Vec<u32>,
    delayed_over: bool,
    event: Event,
    phase: Phase,
}

/// What one step of the interpreter made: its kind, the machine after it,
/// what it told, and the outcome, which only `Stop` moves.
struct Moved {
    action: Action,
    machine: Machine,
    told: Told,
    outcome: Option<Option<usize>>,
}

/// The entry of a microstep, accumulated: `statesToEnter`,
/// `statesForDefaultEntry` and `defaultHistoryContent` by the parent of the
/// history.
#[derive(Debug, Clone, Default)]
struct Entry {
    enter: BTreeSet<usize>,
    default_entry: BTreeSet<usize>,
    history_content: BTreeMap<usize, Option<String>>,
}

/// The values of the conditions one evaluation of a step is given: those it
/// is told, and true for each other it asks, each recorded in the order asked.
struct Oracle {
    told: BTreeMap<String, bool>,
    decided: Vec<(String, bool)>,
}

impl Oracle {
    fn ask(&mut self, key: &str) -> bool {
        if let Some((_, value)) = self.decided.iter().find(|(known, _)| known == key) {
            return *value;
        }
        let value = self.told.get(key).copied().unwrap_or(true);
        self.decided.push((key.to_string(), value));
        value
    }
}

/// The conditions decided on one path of a step, each with its value.
type Path = Vec<(String, bool)>;

/// `run` evaluated on every path of the conditions it asks, depth first: each
/// path with the values it was given and what `run` answered there. The paths
/// partition the values of the conditions, so for any datamodel exactly one of
/// them holds. `Err` with the count reached past [`LARGEST_PATHS`].
fn every_path<T>(mut run: impl FnMut(&mut Oracle) -> T) -> Result<Vec<(Path, T)>, usize> {
    let mut found = Vec::new();
    let mut told: Path = Vec::new();
    loop {
        let mut oracle = Oracle {
            told: told.iter().cloned().collect(),
            decided: Vec::new(),
        };
        let answer = run(&mut oracle);
        let mut next = oracle.decided;
        found.push((next.clone(), answer));
        if found.len() > LARGEST_PATHS {
            return Err(found.len());
        }
        loop {
            match next.pop() {
                None => return Ok(found),
                Some((key, true)) => {
                    next.push((key, false));
                    break;
                }
                Some((_, false)) => {}
            }
        }
        told = next;
    }
}

impl Doc<'_> {
    /// AppendixD.tla's `Handed`: whether `event` from outside comes to the
    /// control `c`. An entry of a journal a state takes comes only while a
    /// state that takes it is active (`DocTakers`, docs/adr/0243, D5).
    fn handed(&self, c: &Control, event: &Event) -> bool {
        self.tables
            .takers
            .get(&event.join("."))
            .is_none_or(|takers| {
                c.configuration
                    .iter()
                    .any(|&s| takers.contains(&self.ids[s]))
            })
    }

    /// The event the done event of `s` is (the table `Done`).
    fn done_event(&self, s: usize) -> Event {
        vec!["done".to_string(), "state".to_string(), self.ids[s].clone()]
    }

    /// `RunBlock`: the datamodel after each `<assign>`, read from the one
    /// before it, and the events the block makes on their queues.
    fn run_block(&self, block: Option<&str>, m: &mut Machine) {
        let Some(effect) = block.and_then(|name| self.tables.blocks.get(name)) else {
            return;
        };
        for (location, term) in &effect.assigns {
            let value = term.substitute(&|name: &str| m.data.get(name).cloned());
            m.data.insert(location.clone(), value);
        }
        m.intq.extend(effect.raised.iter().cloned());
        m.extq.extend(effect.sent.iter().cloned());
        // Effects.tla's Timed, each timer in the order set, and the most
        // sends pending at once held to the capacity (TimedPeak).
        for timer in &effect.timers {
            match timer {
                Timer::Delay { event, id, .. } => {
                    let mark = free_mark(&m.armed, &m.delayed);
                    m.delayed.push(Pending {
                        event: event.clone(),
                        id: id.clone(),
                        mark,
                    });
                    m.delayed_over |= m.delayed.len() > self.tables.capacities.delayed.slots;
                }
                Timer::Cancel(id) => m.delayed.retain(|send| send.id.as_ref() != Some(id)),
            }
        }
    }

    /// Whether the row `t` is enabled by `event`, as `FirstEnabled` tests each
    /// row (`NameMatch`, then `ConditionOf`), asking the condition last.
    fn enabled_by(&self, t: usize, event: &[String], oracle: &mut Oracle) -> bool {
        let row = self.row(t);
        let named = if event.is_empty() {
            row.events.is_empty()
        } else {
            !row.events.is_empty() && Self::name_match(&row.events, event)
        };
        named && row.cond.as_deref().is_none_or(|key| oracle.ask(key))
    }

    /// `FirstEnabled`: the first transition in document order of the first
    /// state of `ss` that has one enabled, or 0.
    fn first_enabled(&self, ss: &[usize], event: &[String], oracle: &mut Oracle) -> usize {
        for &s in ss {
            for &t in &self.transitions_of[s] {
                if self.enabled_by(t, event, oracle) {
                    return t;
                }
            }
        }
        0
    }

    /// `EffectiveTargets`.
    fn effective_targets(&self, targets: &[usize], m: &Machine) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        for &s in targets {
            if !self.is_history(s) {
                found.insert(s);
                continue;
            }
            match m.hist.get(&s) {
                Some(recorded) if !recorded.is_empty() => found.extend(recorded.iter().copied()),
                _ => {
                    if let Some(&default) = self.default_of.get(&s) {
                        found.extend(self.effective_targets(&self.row(default).targets, m));
                    }
                }
            }
        }
        found
    }

    /// `FindLCCA`.
    fn find_lcca(&self, source: usize, targets: &BTreeSet<usize>) -> usize {
        self.proper_ancestors(source, self.none)
            .into_iter()
            .find(|&a| {
                self.is_compound_or_scxml(a) && targets.iter().all(|&s| self.is_descendant(s, a))
            })
            .unwrap_or(self.root)
    }

    /// `TransitionDomain`.
    fn transition_domain(&self, t: usize, m: &Machine) -> usize {
        let row = self.row(t);
        let tstates = self.effective_targets(&row.targets, m);
        if tstates.is_empty() {
            self.none
        } else if row.source == self.root {
            self.root
        } else if row.internal
            && self.is_compound(row.source)
            && tstates.iter().all(|&s| self.is_descendant(s, row.source))
        {
            row.source
        } else {
            self.find_lcca(row.source, &tstates)
        }
    }

    /// `ComputeExitSet`.
    fn exit_set(&self, ts: &[usize], m: &Machine) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        for &t in ts {
            if self.row(t).targets.is_empty() {
                continue;
            }
            let domain = self.transition_domain(t, m);
            found.extend(
                m.conf
                    .iter()
                    .copied()
                    .filter(|&s| self.is_descendant(s, domain)),
            );
        }
        found
    }

    /// `Conflict`.
    fn conflict(&self, t1: usize, t2: usize, m: &Machine) -> bool {
        !self
            .exit_set(&[t1], m)
            .is_disjoint(&self.exit_set(&[t2], m))
    }

    /// `RemoveConflictingTransitions` (its fold, `Keep`).
    fn remove_conflicting(&self, ts: &[usize], m: &Machine) -> Vec<usize> {
        let mut kept: Vec<usize> = Vec::new();
        for &t1 in ts {
            let preempted = kept.iter().any(|&t2| {
                self.conflict(t1, t2, m)
                    && !self.is_descendant(self.row(t1).source, self.row(t2).source)
            });
            if !preempted {
                kept.retain(|&t2| !self.conflict(t1, t2, m));
                kept.push(t1);
            }
        }
        kept
    }

    /// `Select`: for each atomic state in document order, the first enabled
    /// transition of it and then of its ancestors, conflicts removed.
    fn select(&self, event: &[String], m: &Machine, oracle: &mut Oracle) -> Vec<usize> {
        let mut picked: Vec<usize> = Vec::new();
        for &atomic in m.conf.iter().filter(|&&s| self.is_atomic(s)) {
            let mut chain = vec![atomic];
            chain.extend(self.proper_ancestors(atomic, self.none));
            let t = self.first_enabled(&chain, event, oracle);
            if t != 0 && !picked.contains(&t) {
                picked.push(t);
            }
        }
        self.remove_conflicting(&picked, m)
    }

    /// `Recorded`.
    fn recorded(&self, h: usize, conf: &BTreeSet<usize>) -> BTreeSet<usize> {
        let up = self.parent[h];
        if self.deep.contains(&h) {
            conf.iter()
                .copied()
                .filter(|&s| self.is_atomic(s) && self.is_descendant(s, up))
                .collect()
        } else {
            conf.iter()
                .copied()
                .filter(|&s| self.parent.get(s) == Some(&up))
                .collect()
        }
    }

    /// `ExitStates`: the history of each exited state recorded from the
    /// configuration before any is exited, then each runs its onexit and
    /// leaves the configuration right after it (`ExitOneByOne`). What was
    /// exited, in exit order.
    fn exit_states(&self, ts: &[usize], m: &mut Machine) -> Vec<usize> {
        let to_exit = self.exit_set(ts, m);
        let order: Vec<usize> = to_exit.iter().rev().copied().collect();
        let before = m.conf.clone();
        for &h in &self.histories {
            if to_exit.contains(&self.parent[h]) {
                m.hist.insert(h, self.recorded(h, &before));
            }
        }
        for &s in &order {
            self.run_block(self.on_exit[s].as_deref(), m);
            m.conf.remove(&s);
        }
        order
    }

    /// Each of `ancestors` entered, as the recommendation's
    /// addAncestorStatesToEnter adds them, a parallel one with its children.
    fn add_each(&self, ancestors: &[usize], acc: &mut Entry, m: &Machine) {
        for &ancestor in ancestors {
            acc.enter.insert(ancestor);
            if ancestor != self.root && self.is_parallel(ancestor) {
                self.fill_children(&self.children[ancestor], acc, m);
            }
        }
    }

    /// addAncestorStatesToEnter for each of `ss`, up to `ancestor`.
    fn add_ancestors_of(&self, ss: &[usize], ancestor: usize, acc: &mut Entry, m: &Machine) {
        for &s in ss {
            let up = self.proper_ancestors(s, ancestor);
            self.add_each(&up, acc, m);
        }
    }

    /// addAncestorStatesToEnter for each of `ss`, up to `ancestor`, as
    /// docs/adr/0191 amends it: an ancestor active in `m` is no state to
    /// enter, nor a parallel one to fill (AppendixD.tla's `EntryUpToActive`
    /// and `HistoryEntryInactive`).
    fn add_inactive_ancestors_of(
        &self,
        ss: &[usize],
        ancestor: usize,
        acc: &mut Entry,
        m: &Machine,
    ) {
        for &s in ss {
            let up: Vec<usize> = self
                .proper_ancestors(s, ancestor)
                .into_iter()
                .filter(|a| !m.conf.contains(a))
                .collect();
            self.add_each(&up, acc, m);
        }
    }

    /// addDescendantStatesToEnter for each of `ss`.
    fn add_descendants_of(&self, ss: &[usize], acc: &mut Entry, m: &Machine) {
        for &s in ss {
            self.add_descendants(s, acc, m);
        }
    }

    /// The children `cs` of an entered parallel state that nothing entered
    /// yet descends into, each entered as addDescendantStatesToEnter fills
    /// them.
    fn fill_children(&self, cs: &[usize], acc: &mut Entry, m: &Machine) {
        for &c in cs {
            if !acc.enter.iter().any(|&s| self.is_descendant(s, c)) {
                self.add_descendants(c, acc, m);
            }
        }
    }

    /// The recommendation's addDescendantStatesToEnter.
    fn add_descendants(&self, s: usize, acc: &mut Entry, m: &Machine) {
        if self.is_history(s) {
            let up = self.parent[s];
            match m.hist.get(&s).filter(|recorded| !recorded.is_empty()) {
                Some(recorded) => {
                    let values: Vec<usize> = recorded.iter().copied().collect();
                    self.add_descendants_of(&values, acc, m);
                    self.add_inactive_ancestors_of(&values, up, acc, m);
                }
                None => {
                    if let Some(&default) = self.default_of.get(&s) {
                        let row = self.row(default);
                        acc.history_content.insert(up, row.content.clone());
                        self.add_descendants_of(&row.targets, acc, m);
                        self.add_inactive_ancestors_of(&row.targets, up, acc, m);
                    }
                }
            }
            return;
        }
        acc.enter.insert(s);
        if self.is_compound(s) {
            acc.default_entry.insert(s);
            if let Some(&initial) = self.initial_of.get(&s) {
                let targets = &self.row(initial).targets;
                self.add_descendants_of(targets, acc, m);
                self.add_ancestors_of(targets, s, acc, m);
            }
        } else if self.is_parallel(s) {
            self.fill_children(&self.children[s], acc, m);
        }
    }

    /// `InFinalState`.
    fn in_final_state(&self, s: usize, conf: &BTreeSet<usize>) -> bool {
        if self.is_compound(s) {
            self.children[s]
                .iter()
                .any(|&c| self.is_final(c) && conf.contains(&c))
        } else if self.is_parallel(s) {
            self.children[s]
                .iter()
                .all(|&c| self.in_final_state(c, conf))
        } else {
            false
        }
    }

    /// `EnteredFinal`.
    fn entered_final(&self, s: usize, m: &mut Machine) {
        let up = self.parent[s];
        if up == self.root {
            m.phase = Phase::Exit;
            return;
        }
        m.intq.push(self.done_event(up));
        let above = self.parent[up];
        if above != self.root
            && self.is_parallel(above)
            && self.children[above]
                .iter()
                .all(|&c| self.in_final_state(c, &m.conf))
        {
            m.intq.push(self.done_event(above));
        }
    }

    /// `EnterStates`: the entry set by the recursion of the recommendation's
    /// computeEntrySet, which AppendixD.tla computes in closed form
    /// (`ComputeEntrySet`), the ancestors of the targets those not active up
    /// to the scxml element (docs/adr/0191), then each state entered in entry
    /// order.
    /// What was entered, in entry order.
    fn enter_states(&self, ts: &[usize], m: &mut Machine) -> Vec<usize> {
        let mut acc = Entry::default();
        for &t in ts {
            let row = self.row(t);
            self.add_descendants_of(&row.targets, &mut acc, m);
            let targets: Vec<usize> = self
                .effective_targets(&row.targets, m)
                .into_iter()
                .collect();
            self.add_inactive_ancestors_of(&targets, self.root, &mut acc, m);
        }
        let order: Vec<usize> = acc.enter.iter().copied().collect();
        for &s in &order {
            m.conf.insert(s);
            self.run_block(self.on_entry.get(s).and_then(Option::as_deref), m);
            if acc.default_entry.contains(&s) {
                if let Some(&initial) = self.initial_of.get(&s) {
                    self.run_block(self.row(initial).content.as_deref(), m);
                }
            }
            if let Some(content) = acc.history_content.get(&s) {
                self.run_block(content.as_deref(), m);
            }
            if self.is_final(s) {
                self.entered_final(s, m);
            }
        }
        order
    }

    /// `Microstep`: exit, the transitions' content, enter.
    fn microstep(&self, ts: Vec<usize>, m: &mut Machine) -> Told {
        let exited = self.exit_states(&ts, m);
        for &t in &ts {
            self.run_block(self.row(t).content.as_deref(), m);
        }
        let entered = self.enter_states(&ts, m);
        Told {
            exited,
            fired: ts,
            entered,
        }
    }

    /// `TakeEvent` of the event the machine holds.
    fn take_event(&self, m: &mut Machine, oracle: &mut Oracle) -> Told {
        let ts = self.select(&m.event, m, oracle);
        if ts.is_empty() {
            Told::default()
        } else {
            self.microstep(ts, m)
        }
    }

    /// The machine of `c`, its datamodel each `<data>` itself.
    fn machine(&self, c: &Control) -> Machine {
        Machine {
            conf: c.configuration.clone(),
            hist: c.history.clone(),
            data: self
                .tables
                .data
                .iter()
                .map(|(name, _, _)| (name.clone(), Term::Var(name.clone())))
                .collect(),
            intq: c.internal.clone(),
            extq: c.external.clone(),
            delayed: c.delayed.clone(),
            armed: c.delayed.iter().map(|send| send.mark).collect(),
            delayed_over: c.delayed_over,
            event: c.event.clone(),
            phase: c.phase,
        }
    }

    /// The step of the interpreter from `c` under the conditions `oracle`
    /// gives, or none (`Step`, every part in): `Start`, then in the loop an
    /// eventless microstep, else an internal event, else, the macrostep done,
    /// an external one, and `Stop` once a top-level final state is entered.
    fn interpreter_step(&self, c: &Control, oracle: &mut Oracle) -> Option<Moved> {
        let mut m = self.machine(c);
        match c.phase {
            Phase::Start => {
                let initial = self.initial_of.get(&self.root).copied()?;
                m.phase = Phase::Loop;
                let entered = self.enter_states(&[initial], &mut m);
                Some(Moved {
                    action: Action::Start,
                    machine: m,
                    told: Told {
                        fired: vec![initial],
                        entered,
                        ..Told::default()
                    },
                    outcome: None,
                })
            }
            Phase::Loop => {
                let eventless = self.select(&[], &m, oracle);
                let (action, told) = if !eventless.is_empty() {
                    (Action::Eventless, self.microstep(eventless, &mut m))
                } else if !m.intq.is_empty() {
                    m.event = m.intq.remove(0);
                    (Action::Internal, self.take_event(&mut m, oracle))
                } else if !m.extq.is_empty() {
                    m.event = m.extq.remove(0);
                    (Action::External, self.take_event(&mut m, oracle))
                } else {
                    return None;
                };
                Some(Moved {
                    action,
                    machine: m,
                    told,
                    outcome: None,
                })
            }
            Phase::Exit => {
                let outcome = m
                    .conf
                    .iter()
                    .copied()
                    .find(|&s| self.is_final(s) && self.parent[s] == self.root);
                let order: Vec<usize> = m.conf.iter().rev().copied().collect();
                for &s in &order {
                    self.run_block(self.on_exit[s].as_deref(), &mut m);
                    m.conf.remove(&s);
                }
                m.phase = Phase::End;
                Some(Moved {
                    action: Action::Stop,
                    machine: m,
                    told: Told {
                        exited: order,
                        ..Told::default()
                    },
                    outcome: Some(outcome),
                })
            }
            Phase::End => None,
        }
    }

    /// The environment's steps from `c`: each delayed send coming due, and
    /// each event of `Outside` arriving while fewer than `MaxOutside` have,
    /// where it is handed (AppendixD.tla's `Handed`, docs/adr/0243, D5).
    fn environment_steps(&self, c: &Control, environment: &Environment) -> Vec<(Action, Control)> {
        let mut steps = Vec::new();
        if c.phase != Phase::Loop {
            return steps;
        }
        for at in 0..c.delayed.len() {
            let mut next = c.clone();
            let due = next.delayed.remove(at);
            next.external.push(due.event);
            next.told = Told::default();
            steps.push((Action::Due, next));
        }
        if c.arrived < environment.max_outside {
            for event in environment
                .outside
                .iter()
                .filter(|event| self.handed(c, event))
            {
                let mut next = c.clone();
                next.external.push(event.clone());
                next.arrived += 1;
                next.told = Told::default();
                steps.push((Action::Arrive, next));
            }
        }
        steps
    }

    /// The control after `moved`, a step from `c`, and the assignments of the
    /// data it moved.
    fn after(&self, c: &Control, moved: Moved) -> (Action, Control, Vec<(String, Term)>) {
        let m = moved.machine;
        let assigns = self
            .tables
            .data
            .iter()
            .filter_map(|(name, _, _)| {
                let value = m.data.get(name)?;
                (*value != Term::Var(name.clone())).then(|| (name.clone(), value.clone()))
            })
            .collect();
        let control = Control {
            configuration: m.conf,
            history: m.hist,
            internal: m.intq,
            external: m.extq,
            delayed: m.delayed,
            delayed_over: m.delayed_over,
            event: m.event,
            phase: m.phase,
            told: moved.told,
            arrived: c.arrived,
            outcome: moved.outcome.unwrap_or(c.outcome),
        };
        (moved.action, control, assigns)
    }

    /// The control a run starts in (`Init`).
    fn initial(&self) -> Control {
        Control {
            configuration: BTreeSet::new(),
            history: self
                .histories
                .iter()
                .map(|&h| (h, BTreeSet::new()))
                .collect(),
            internal: Vec::new(),
            external: Vec::new(),
            delayed: Vec::new(),
            delayed_over: false,
            event: Vec::new(),
            phase: Phase::Start,
            told: Told::default(),
            arrived: 0,
            outcome: None,
        }
    }
}

/// One edge of the model: from a control, under the conditions of a path, to
/// a control, with the data it assigns.
struct Edge {
    from: usize,
    action: Action,
    path: Path,
    to: usize,
    assigns: Vec<(String, Term)>,
}

/// The place of `control` among those reached, reaching it if it is new, or
/// none when that would pass [`LARGEST_CONTROL`].
fn reach(
    control: Control,
    index: &mut BTreeMap<Control, usize>,
    controls: &mut Vec<Control>,
) -> Option<usize> {
    if let Some(&at) = index.get(&control) {
        return Some(at);
    }
    if controls.len() >= LARGEST_CONTROL {
        return None;
    }
    let at = controls.len();
    index.insert(control.clone(), at);
    controls.push(control);
    Some(at)
}

/// A term as a JANI expression over the model's variables.
fn jani_term(term: &Term) -> Json {
    let binary = |op: &str, left: &Term, right: &Term| json!({"op": op, "left": jani_term(left), "right": jani_term(right)});
    match term {
        Term::Int(value) => json!(value),
        Term::Bool(value) => json!(value),
        Term::Var(name) => json!(data_variable(name)),
        Term::Not(inner) => json!({"op": NOT, "exp": jani_term(inner)}),
        Term::Negate(inner) => json!({"op": "-", "left": 0, "right": jani_term(inner)}),
        Term::Compare(op, left, right) => match op {
            Comparison::Equal => binary("=", left, right),
            Comparison::NotEqual => binary(NOT_EQUAL, left, right),
            Comparison::Less => binary("<", left, right),
            Comparison::LessOrEqual => binary(LESS_OR_EQUAL, left, right),
            Comparison::Greater => binary("<", right, left),
            Comparison::GreaterOrEqual => binary(LESS_OR_EQUAL, right, left),
        },
        Term::Arithmetic(op, left, right) => binary(
            match op {
                Arithmetic::Add => "+",
                Arithmetic::Subtract => "-",
                Arithmetic::Multiply => "*",
            },
            left,
            right,
        ),
        Term::And(left, right) => binary(AND, left, right),
        Term::Or(left, right) => binary(OR, left, right),
    }
}

/// The conjunction of `parts`, of which there is at least one.
fn conjunction(parts: Vec<Json>) -> Json {
    let mut parts = parts.into_iter();
    let first = parts.next().unwrap_or(Json::Bool(true));
    parts.fold(
        first,
        |left, right| json!({"op": AND, "left": left, "right": right}),
    )
}

/// `text` with every character past ASCII written as a JSON escape, which
/// reads back as the same string: the operators of JANI are not ASCII, and a
/// file of the repository spells them so.
fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

/// Why a `sce-static` document, whose `<data>` hold the kinds `typed` names,
/// has no second encoding (docs/adr/0156, D17). The encoding holds a bounded
/// integer of its width's range, a boolean and an enum as the position of its
/// variant; a `uint64`, whose range passes a signed 64-bit integer, is
/// refused by the name of its kind until an amendment of ADR 0119 writes it,
/// and so are a decimal, a record, a union, an optional value, a text, a byte
/// string, a list, a map, a set and a JSON object of no schema, which no
/// variable of it holds.
/// A document whose data it would hold is refused for its computations, each
/// checked at its width (`docs/formal/Checked.tla`), which the encoding
/// writes at a step of its own.
fn typed_refusals(typed: &[(String, Held)]) -> Vec<String> {
    let unheld: Vec<String> = typed
        .iter()
        .filter_map(|(data, held)| match held {
            Held::Integer(width) if width.bits == 64 && !width.signed => Some(format!(
                "the <data> `{data}`: a uint64, whose range passes a signed 64-bit integer, \
                 which no variable of the second encoding holds until an amendment of ADR 0119 \
                 (docs/adr/0156, D17)"
            )),
            Held::Decimal(_) => Some(unheld_composite(data, "a decimal")),
            Held::Record { .. } => Some(unheld_composite(data, "a record")),
            Held::Union { .. } => Some(unheld_composite(data, "a union")),
            Held::Optional(_) => Some(unheld_composite(data, "an optional value")),
            Held::Text { .. } => Some(unheld_composite(data, "a text")),
            Held::Bytes { .. } => Some(unheld_composite(data, "a byte string")),
            Held::JsonObject { .. } => Some(unheld_composite(data, "a JSON object of no schema")),
            Held::List { .. } => Some(unheld_composite(data, "a list")),
            Held::Map { .. } => Some(unheld_composite(data, "a map")),
            Held::Set { .. } => Some(unheld_composite(data, "a set")),
            Held::Integer(_) | Held::Boolean | Held::Enum { .. } => None,
        })
        .collect();
    if unheld.is_empty() {
        vec![CHECKED_COMPUTATIONS.to_string()]
    } else {
        unheld
    }
}

/// Why the second encoding holds no `<data>` `data` of the kind `kind` names:
/// it has variables of integers and booleans alone, which no such value is.
fn unheld_composite(data: &str, kind: &str) -> String {
    format!(
        "the <data> `{data}`: {kind}, which no variable of the second encoding holds \
         (docs/adr/0156, D17)"
    )
}

/// Why a `sce-static` document whose data the second encoding would hold has
/// none yet: its computations, each checked at its width.
const CHECKED_COMPUTATIONS: &str = "the document: the computations of a sce-static document, \
     each checked at its width (docs/formal/Checked.tla), which the second encoding writes at \
     a step of its own (docs/adr/0156, D17)";

/// The JANI model of `model`, read from `document`, in `environment`: the
/// tables are the TLA+ module's, written by `super::document_model::write`
/// with `options`, and a document it refuses is refused here with the same
/// refusals.
pub fn write(
    model: &SCXMLModel,
    document: &str,
    options: document_model::Options<'_>,
    environment: &Environment,
) -> Result<JaniModel, FormalError> {
    let refused = |refusal: String| FormalError::NoTranslation {
        document: document.to_string(),
        refusals: vec![refusal],
    };
    for event in &environment.outside {
        if event.is_empty() || event.iter().any(String::is_empty) {
            return Err(refused(format!(
                "the environment: the event `{}` from outside has an empty token",
                event.join(".")
            )));
        }
    }
    let written = document_model::write(model, document, options)?;
    let tables = &written.tables;
    if let Some(typed) = &tables.typed {
        return Err(FormalError::NoTranslation {
            document: document.to_string(),
            refusals: typed_refusals(typed),
        });
    }
    let mut variables = Vec::with_capacity(tables.data.len());
    for (data, ty, initial) in &tables.data {
        let Some(type_name) = jani_type(ty) else {
            return Err(refused(format!(
                "the <data> `{data}`: {}, which no variable of the second encoding holds",
                ty.word()
            )));
        };
        variables.push(Variable {
            name: data,
            jani_type: type_name,
            initial,
        });
    }
    let doc = Doc::new(tables).map_err(|why| refused(format!("the tables: {why}")))?;
    let too_many = || {
        refused(format!(
            "the document: the control of a run takes more than {LARGEST_CONTROL} values, \
             which the second encoding does not enumerate"
        ))
    };
    let mut index = BTreeMap::new();
    let mut controls = Vec::new();
    reach(doc.initial(), &mut index, &mut controls).ok_or_else(too_many)?;
    let mut edges = Vec::new();
    let mut at = 0;
    while at < controls.len() {
        let c = controls[at].clone();
        let paths = every_path(|oracle| doc.interpreter_step(&c, oracle)).map_err(|count| {
            refused(format!(
                "the document: a step is selected under {count} sets of condition values, \
                 past the {LARGEST_PATHS} the second encoding writes"
            ))
        })?;
        for (path, moved) in paths {
            let Some(moved) = moved else {
                continue;
            };
            let (action, next, assigns) = doc.after(&c, moved);
            let to = reach(next, &mut index, &mut controls).ok_or_else(too_many)?;
            edges.push(Edge {
                from: at,
                action,
                path,
                to,
                assigns,
            });
        }
        for (action, next) in doc.environment_steps(&c, environment) {
            let to = reach(next, &mut index, &mut controls).ok_or_else(too_many)?;
            edges.push(Edge {
                from: at,
                action,
                path: Vec::new(),
                to,
                assigns: Vec::new(),
            });
        }
        at += 1;
    }
    let text = jani_text(&written.module, tables, &variables, controls.len(), &edges);
    let transitions_of = doc
        .ids
        .iter()
        .enumerate()
        .map(|(s, id)| (id.clone(), doc.transitions_of[s].clone()))
        .collect();
    let encoding = Encoding {
        order: doc.ids.clone(),
        histories: doc.histories.clone(),
        data: tables
            .data
            .iter()
            .map(|(name, ty, _)| (name.clone(), ty.clone()))
            .collect(),
        controls,
        transitions_of,
        capacities: tables.capacities,
    };
    Ok(JaniModel {
        name: written.module.clone(),
        text,
        encoding,
    })
}

/// A `<data>` as a variable of the model: its name, its JANI type and the
/// value it starts as.
struct Variable<'t> {
    name: &'t str,
    jani_type: &'static str,
    initial: &'t Term,
}

/// The JANI type of a variable that holds a `<data>` of type `ty`, or none
/// for a type no variable of the second encoding holds: an event name is a
/// value a property reads, never one of the model's data, and a value of a
/// `sce-static` document's other kinds has no JANI type.
fn jani_type(ty: &Ty) -> Option<&'static str> {
    match ty {
        Ty::Int => Some("int"),
        Ty::Bool => Some("bool"),
        Ty::Name | Ty::Value(_) | Ty::Absent => None,
    }
}

/// The text of the model: one automaton of one location, the control and the
/// data its `variables`, and an edge per step.
fn jani_text(
    name: &str,
    tables: &ModelTables,
    variables: &[Variable<'_>],
    controls: usize,
    edges: &[Edge],
) -> String {
    let mut declared = vec![json!({
        "name": CONTROL,
        "type": {
            "kind": "bounded",
            "base": "int",
            "lower-bound": 0,
            "upper-bound": controls.saturating_sub(1),
        },
        "initial-value": 0,
    })];
    for variable in variables {
        declared.push(json!({
            "name": data_variable(variable.name),
            "type": variable.jani_type,
            "initial-value": jani_term(variable.initial),
        }));
    }
    let edges: Vec<Json> = edges
        .iter()
        .map(|edge| {
            let mut guard = vec![json!({"op": "=", "left": CONTROL, "right": edge.from})];
            for (key, value) in &edge.path {
                if let Some(term) = tables.guards.get(key) {
                    let condition = jani_term(term);
                    guard.push(if *value {
                        condition
                    } else {
                        json!({"op": NOT, "exp": condition})
                    });
                }
            }
            let mut assignments = vec![json!({"ref": CONTROL, "value": edge.to})];
            for (data, value) in &edge.assigns {
                assignments.push(json!({"ref": data_variable(data), "value": jani_term(value)}));
            }
            json!({
                "location": LOCATION,
                "action": edge.action.name(),
                "guard": {"exp": conjunction(guard)},
                "destinations": [{
                    "location": LOCATION,
                    "probability": {"exp": 1},
                    "assignments": assignments,
                }],
            })
        })
        .collect();
    let actions: Vec<Json> = Action::ALL
        .iter()
        .map(|action| json!({"name": action.name()}))
        .collect();
    let syncs: Vec<Json> = Action::ALL
        .iter()
        .map(|action| json!({"synchronise": [action.name()], "result": action.name()}))
        .collect();
    let model = json!({
        "jani-version": 1,
        "name": name,
        "type": "mdp",
        "actions": actions,
        "variables": declared,
        "properties": [],
        "automata": [{
            "name": AUTOMATON,
            "locations": [{"name": LOCATION}],
            "initial-locations": [LOCATION],
            "edges": edges,
        }],
        "system": {
            "elements": [{"automaton": AUTOMATON}],
            "syncs": syncs,
        },
    });
    let pretty = serde_json::to_string_pretty(&model).expect("a JSON value built here serializes");
    format!("{}\n", ascii(&pretty))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    fn model_of(text: &str) -> SCXMLModel {
        let mut model = SCXMLParser::new().parse_string(text, "doc").expect("parse");
        crate::analyzer::analyze(&mut model, "");
        model
    }

    fn written(text: &str, environment: &Environment) -> JaniModel {
        write(
            &model_of(text),
            "doc.scxml",
            document_model::Options::default(),
            environment,
        )
        .expect("a model")
    }

    /// The edges of a written model, each as its action, the control it
    /// leaves and the control it reaches.
    fn edges(model: &JaniModel) -> Vec<(String, u64, u64)> {
        let json: Json = serde_json::from_str(&model.text).expect("the model is JSON");
        let control_of = |exp: &Json| -> u64 {
            let mut at = exp;
            while at["op"] == json!(AND) {
                at = &at["left"];
            }
            at["right"]
                .as_u64()
                .expect("the guard opens with control = k")
        };
        json["automata"][0]["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|edge| {
                let to = edge["destinations"][0]["assignments"][0]["value"]
                    .as_u64()
                    .expect("the first assignment is of control");
                (
                    edge["action"].as_str().expect("an action").to_string(),
                    control_of(&edge["guard"]["exp"]),
                    to,
                )
            })
            .collect()
    }

    fn valuation(pairs: &[(&str, Json)]) -> Map<String, Json> {
        pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect()
    }

    const ARRIVES: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" initial="a">
        <state id="a"><transition event="go" target="pass"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// Turns red if a step of the interpreter or of the environment is lost,
    /// added, or taken out of AppendixD.tla's order: start, nothing until an
    /// event arrives, the external step it enables, and the stop.
    #[test]
    fn the_steps_are_the_interpreters_and_the_environments() {
        let environment = Environment {
            outside: vec![vec!["go".to_string()]],
            max_outside: 1,
        };
        let model = written(ARRIVES, &environment);
        assert_eq!(model.encoding.control_count(), 5);
        let named = |action: &str, from, to| (action.to_string(), from, to);
        assert_eq!(
            edges(&model),
            vec![
                named("start", 0, 1),
                named("arrive", 1, 2),
                named("external", 2, 3),
                named("stop", 3, 4),
            ]
        );
        let none = Environment::default();
        assert_eq!(
            written(ARRIVES, &none).encoding.control_count(),
            2,
            "with nothing from outside the session waits after its start"
        );
    }

    /// docs/adr/0243, D5: an entry of a journal a state takes comes from
    /// outside only while a state that takes the journal is active, as
    /// AppendixD.tla's `Handed` holds it. After its start the machine is in
    /// `busy`, which takes no journal, so of the two events only `free`
    /// arrives there; the same document taking nothing is given both. Turns
    /// red if the environment's steps hand an entry to a configuration that
    /// does not take its journal.
    #[test]
    fn an_entry_of_a_journal_comes_only_where_a_state_takes_it() {
        const TAKING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="null" initial="busy">
            <state id="busy"><transition event="free" target="open"/></state>
            <state id="open" sce:takes="tellers"><transition event="told" target="pass"/></state>
            <final id="pass"/>
        </scxml>"#;
        let environment = Environment {
            outside: vec![vec!["free".to_string()], vec!["told".to_string()]],
            max_outside: 1,
        };
        let arrivals_after_start = |model: &JaniModel| {
            edges(model)
                .iter()
                .filter(|(action, from, _)| action == "arrive" && *from == 1)
                .count()
        };
        let mut taking = model_of(TAKING);
        taking.followed_journals = Some(BTreeMap::from([(
            "tellers".to_string(),
            BTreeSet::from(["told".to_string()]),
        )]));
        let held = write(
            &taking,
            "doc.scxml",
            document_model::Options::default(),
            &environment,
        )
        .expect("a model");
        assert_eq!(held.encoding.order[..2], ["busy", "open"]);
        assert_eq!(arrivals_after_start(&held), 1, "{:?}", edges(&held));
        let handed = written(&TAKING.replace(r#" sce:takes="tellers""#, ""), &environment);
        assert_eq!(arrivals_after_start(&handed), 2, "{:?}", edges(&handed));
    }

    /// A call of the host changes no value and puts nothing on a queue
    /// (docs/adr/0156, D17), so the second encoding writes nothing of
    /// it: a document whose content calls the host has the model of the same
    /// document without the calls. Turns red if a call is refused here, or
    /// changes a control or an edge.
    #[test]
    fn a_call_of_the_host_is_no_part_of_the_second_encoding() {
        let calling = ARRIVES
            .replace(
                r#"xmlns="http://www.w3.org/2005/07/scxml" version"#,
                r#"xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version"#,
            )
            .replace(
                r#"<transition event="go" target="pass"/>"#,
                r#"<onentry><sce:action name="open" effect="duty"/></onentry>
                   <transition event="go" target="pass">
                       <sce:action name="note" effect="notice"/>
                   </transition>"#,
            );
        assert!(calling.contains("sce:action") && calling.contains("xmlns:sce"));
        let environment = Environment {
            outside: vec![vec!["go".to_string()]],
            max_outside: 1,
        };
        let with_calls = written(&calling, &environment);
        let without = written(ARRIVES, &environment);
        assert_eq!(edges(&with_calls), edges(&without));
        assert_eq!(with_calls.encoding, without.encoding);
        assert_eq!(with_calls.text, without.text);
    }

    /// Turns red if a state of the model is read otherwise than as the TLA+
    /// module's state it stands for, over the module's own variables: the
    /// configuration and the history values as records of one flag a state,
    /// and each queue as a record of as many slots as its capacity, as the
    /// flat module holds them.
    #[test]
    fn a_state_reads_as_the_modules_state() {
        let environment = Environment {
            outside: vec![vec!["go".to_string()]],
            max_outside: 1,
        };
        let model = written(ARRIVES, &environment);
        let state = model
            .encoding
            .state(&valuation(&[(CONTROL, json!(3))]))
            .expect("a state");
        let empty = |slots: usize| {
            let mut fields = vec!["len |-> 0".to_string(), "over |-> FALSE".to_string()];
            fields.extend((1..=slots).map(|k| format!("s{k} |-> [Ev_ |-> \"U_OF_UNIT\"]")));
            format!("[{}]", fields.join(", "))
        };
        let events = empty(sce_rust_runtime::MAX_EVENT_QUEUE_DEPTH);
        let delayed = {
            let mut fields = vec!["len |-> 0".to_string(), "over |-> FALSE".to_string()];
            fields.extend((1..=sce_rust_runtime::MAX_SCHEDULED_EVENTS).map(|k| {
                format!(
                    "s{k} |-> [event |-> [Ev_ |-> \"U_OF_UNIT\"], \
                     id |-> [Absent |-> \"U_OF_UNIT\"], mark |-> 0, internal |-> FALSE, out |-> <<>>]"
                )
            }));
            format!("[{}]", fields.join(", "))
        };
        let parsed = super::super::tla_value::parse_state(&format!(
            r#"/\ active = [s_a |-> FALSE, s_pass |-> TRUE, s_fail |-> FALSE]
               /\ recorded = <<>>
               /\ datamodel = <<>>
               /\ internalQueue = {events}
               /\ externalQueue = {events}
               /\ delayed = {delayed}
               /\ currentEvent = [Ev_go |-> "U_OF_UNIT"]
               /\ phase = "exit"
               /\ told = [exited |-> <<"a">>, fired |-> <<1>>, entered |-> <<"pass">>]
               /\ arrived = 1
               /\ outcome = "<none>"
               /\ invoking = {{}}
               /\ services = <<>>
               /\ awaited = <<>>"#,
        ))
        .expect("a state");
        assert_eq!(state, parsed);
        assert_eq!(model.encoding.trace_row("a", 0), 1);
        assert_eq!(model.encoding.trace_row("a", 1), 0);
        assert_eq!(model.encoding.trace_row("nowhere", 0), 0);
        assert!(model
            .encoding
            .state(&valuation(&[(CONTROL, json!(99))]))
            .is_err());
    }

    /// A queue reads as the record of slots the TLA+ module holds it as, and
    /// one that holds more events than its capacity reads as no state of the
    /// module. Turns red if a slot past the count holds other than the event
    /// of no name, the count is not the events', or a queue past its capacity
    /// is cut to it in place of being refused.
    #[test]
    fn a_queue_reads_as_its_slots_and_past_its_capacity_as_none() {
        let go = vec!["go".to_string()];
        let held = slots(std::slice::from_ref(&go), 2, "the external queue").expect("a queue");
        assert_eq!(held.field("len"), Some(&Value::Int(1)));
        assert_eq!(held.field("over"), Some(&Value::Bool(false)));
        assert_eq!(held.field("s1"), Some(&document_model::event_state("go")));
        assert_eq!(held.field("s2"), Some(&document_model::event_state("")));
        assert_eq!(held.field("s3"), None);
        assert_eq!(
            slots(&[go.clone(), go], 1, "the external queue"),
            Err("the external queue holds 2 events, past its capacity of 1".to_string())
        );
    }

    /// docs/adr/0156, D17: a send made takes the least mark that no send
    /// pending as the step began holds and none made since does (Effects.tla's
    /// `FreeMark`), so a send cancelled and made again in one step is a new
    /// entry. Turns red if a mark of a send pending as the step began is taken
    /// again, or one past the least free one is.
    #[test]
    fn a_send_takes_the_least_mark_nothing_holds() {
        let pending = |mark: u32| Pending {
            event: vec!["e".to_string()],
            id: None,
            mark,
        };
        assert_eq!(free_mark(&[], &[]), 1);
        assert_eq!(free_mark(&[2], &[pending(1)]), 3);
        assert_eq!(free_mark(&[2], &[]), 1);
        assert_eq!(free_mark(&[1], &[pending(2)]), 3);
    }

    /// docs/adr/0156, D17: the delayed sends read as the record of slots the
    /// TLA+ module holds them as, each send its event, its id, its mark and
    /// the external queue it comes due onto, telling no output, a slot past
    /// the count the event of no name, no id and the mark 0, and more sends
    /// than the capacity as no state of the module. Turns red if a send is
    /// read without its id, its mark, its queue or the output it tells, an
    /// id is read as other than its code points, or sends past the capacity
    /// are cut to it.
    #[test]
    fn a_send_pending_reads_as_its_event_its_id_and_its_mark() {
        let parse = |text: &str| super::super::tla_value::parse_value(text).expect("a value");
        let sends = [
            Pending {
                event: vec!["tick".to_string()],
                id: Some("ab".to_string()),
                mark: 2,
            },
            Pending {
                event: vec!["tock".to_string()],
                id: None,
                mark: 1,
            },
        ];
        let held = pending_slots(&sends, 3).expect("the sends");
        assert_eq!(held.field("len"), Some(&Value::Int(2)));
        assert_eq!(held.field("over"), Some(&Value::Bool(false)));
        let slot = |at: &str| held.field(at).expect("a slot");
        assert_eq!(
            slot("s1").field("event"),
            Some(&document_model::event_state("tick"))
        );
        assert_eq!(
            slot("s1").field("id"),
            Some(&parse("[Present |-> <<97, 98>>]"))
        );
        assert_eq!(slot("s1").field("mark"), Some(&Value::Int(2)));
        assert_eq!(slot("s1").field("internal"), Some(&Value::Bool(false)));
        assert_eq!(slot("s1").field("out"), Some(&parse("<<>>")));
        assert_eq!(
            slot("s2").field("event"),
            Some(&document_model::event_state("tock"))
        );
        assert_eq!(
            slot("s2").field("id"),
            Some(&parse("[Absent |-> \"U_OF_UNIT\"]"))
        );
        assert_eq!(slot("s2").field("mark"), Some(&Value::Int(1)));
        assert_eq!(
            slot("s3").field("event"),
            Some(&document_model::event_state(""))
        );
        assert_eq!(
            slot("s3").field("id"),
            Some(&parse("[Absent |-> \"U_OF_UNIT\"]"))
        );
        assert_eq!(slot("s3").field("mark"), Some(&Value::Int(0)));
        assert_eq!(slot("s3").field("internal"), Some(&Value::Bool(false)));
        assert_eq!(slot("s3").field("out"), Some(&Value::Seq(Vec::new())));
        assert_eq!(held.field("s4"), None);
        assert_eq!(
            pending_slots(&sends, 1),
            Err("the delayed sends hold 2 sends, past their capacity of 1".to_string())
        );
    }

    const GUARDED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="a">
        <datamodel><data id="x" expr="0"/></datamodel>
        <state id="a">
            <onentry><assign location="x" expr="x + 1"/></onentry>
            <transition cond="x &gt; 1" target="fail"/>
            <transition target="pass"/>
        </state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// Turns red if a condition is decided by the generator rather than left
    /// to the model, or an assignment is not written as the edge's: the
    /// eventless step is two edges, one under the condition and one under its
    /// negation, and the start assigns what the onentry block computes.
    #[test]
    fn conditions_are_guards_and_blocks_are_assignments() {
        let model = written(GUARDED, &Environment::default());
        assert_eq!(model.encoding.control_count(), 6);
        let found = edges(&model);
        let from_one: Vec<&(String, u64, u64)> =
            found.iter().filter(|(_, from, _)| *from == 1).collect();
        assert_eq!(from_one.len(), 2, "{found:?}");
        assert!(from_one.iter().all(|(action, _, _)| action == "eventless"));
        let json: Json = serde_json::from_str(&model.text).expect("JSON");
        let all = json["automata"][0]["edges"].as_array().expect("edges");
        let greater = json!({"op": "<", "left": 1, "right": "data_x"});
        let guards: Vec<&Json> = all
            .iter()
            .filter(|edge| edge["action"] == json!("eventless"))
            .map(|edge| &edge["guard"]["exp"]["right"])
            .collect();
        assert_eq!(guards[0], &greater, "x > 1 as 1 < x: {guards:?}");
        assert_eq!(guards[1], &json!({"op": NOT, "exp": greater}));
        let start = &all[0];
        assert_eq!(start["action"], json!("start"));
        assert_eq!(
            start["destinations"][0]["assignments"][1],
            json!({"ref": "data_x", "value": {"op": "+", "left": "data_x", "right": 1}})
        );
        let x = &json["variables"][1];
        assert_eq!(x["name"], json!("data_x"));
        assert_eq!(x["type"], json!("int"));
        assert_eq!(x["initial-value"], json!(0));
    }

    const DELAYED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" initial="a">
        <state id="a">
            <onentry><send event="t" delay="1s"/></onentry>
            <transition event="t" target="pass"/>
        </state>
        <final id="pass"/>
    </scxml>"#;

    /// Turns red if a delayed send stops being the environment's choice of
    /// when it comes due.
    #[test]
    fn a_delayed_send_comes_due_by_the_environment() {
        let model = written(DELAYED, &Environment::default());
        let actions: Vec<String> = edges(&model).into_iter().map(|(a, _, _)| a).collect();
        assert_eq!(actions, ["start", "due", "external", "stop"]);
        assert!(Action::Due.of_environment());
        assert!(!Action::External.of_environment());
        assert_eq!(Action::named("due"), Some(Action::Due));
    }

    /// Turns red if a document the TLA+ generator refuses is given a second
    /// encoding, or an event from outside with an empty token is let in.
    #[test]
    fn what_the_module_refuses_has_no_model() {
        let logged = ARRIVES.replace(
            r#"<state id="a">"#,
            r#"<state id="a"><onentry><log label="seen"/></onentry>"#,
        );
        let refused = write(
            &model_of(&logged),
            "doc.scxml",
            document_model::Options::default(),
            &Environment::default(),
        );
        assert!(
            matches!(refused, Err(FormalError::NoTranslation { .. })),
            "{refused:?}"
        );
        let environment = Environment {
            outside: vec![vec!["go".to_string(), String::new()]],
            max_outside: 1,
        };
        let refused = write(
            &model_of(ARRIVES),
            "doc.scxml",
            document_model::Options::default(),
            &environment,
        );
        assert!(
            matches!(&refused, Err(FormalError::NoTranslation { refusals, .. })
                if refusals[0].contains("empty token")),
            "{refused:?}"
        );
    }

    /// Turns red if the model is written with a character past ASCII, or with
    /// an escape that does not read back as the operator.
    #[test]
    fn the_operators_are_written_as_ascii_escapes() {
        let model = written(GUARDED, &Environment::default());
        assert!(model.text.is_ascii());
        assert!(model.text.contains("\\u2227"), "conjunction escaped");
        assert_eq!(ascii("a\u{2264}b"), "a\\u2264b");
    }

    /// Turns red if a variable of the model is given a type JANI does not
    /// declare, or a `<data>` an event name, which no variable holds.
    #[test]
    fn a_variable_holds_an_integer_or_a_boolean() {
        assert_eq!(jani_type(&Ty::Int), Some("int"));
        assert_eq!(jani_type(&Ty::Bool), Some("bool"));
        assert_eq!(jani_type(&Ty::Name), None);
    }

    /// A `sce-static` document of two uint64 data and a uint32 counter.
    const STATIC_COUNTER: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <datamodel>
            <data id="heard" sce:type="uint64" expr="0"/>
            <data id="armed" sce:type="uint64" expr="0"/>
            <data id="count" sce:type="uint32" expr="0"/>
        </datamodel>
        <state id="a">
            <transition event="hear" type="internal">
                <assign location="heard" expr="heard + 1"/>
                <assign location="count" expr="count + 1"/>
            </transition>
            <transition event="arm" cond="heard !== armed" type="internal">
                <assign location="armed" expr="heard"/>
            </transition>
        </state>
    </scxml>"#;

    /// The refusals of the document `text`, which the second encoding refuses.
    fn jani_refusals(text: &str) -> Vec<String> {
        match write(
            &model_of(text),
            "doc.scxml",
            document_model::Options::default(),
            &Environment::default(),
        ) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        }
    }

    /// docs/adr/0156, D17: no variable of the second encoding holds a uint64,
    /// so a `sce-static` document that declares one is refused naming each,
    /// in the order they are bound. Turns red if a uint64 is given a variable
    /// whose range it passes, or one is left unnamed.
    #[test]
    fn a_uint64_is_refused_by_name_by_the_second_encoding() {
        let uint64 = |data: &str| {
            format!(
                "the <data> `{data}`: a uint64, whose range passes a signed 64-bit integer, \
                 which no variable of the second encoding holds until an amendment of ADR 0119 \
                 (docs/adr/0156, D17)"
            )
        };
        assert_eq!(
            jani_refusals(STATIC_COUNTER),
            [uint64("heard"), uint64("armed")]
        );
    }

    /// docs/adr/0156, D17: a `sce-static` document whose every datum a
    /// variable of the second encoding would hold is refused for its
    /// computations, each checked at its width, which the second encoding
    /// writes at a step of its own. Turns red if such a document is written
    /// with its computations unchecked.
    #[test]
    fn a_sce_static_document_waits_for_its_checked_computations_in_the_second_encoding() {
        let narrow = STATIC_COUNTER.replace("sce:type=\"uint64\"", "sce:type=\"uint32\"");
        assert_eq!(jani_refusals(&narrow), [CHECKED_COMPUTATIONS]);
    }

    /// docs/adr/0156, D17: the second encoding has variables of integers and
    /// booleans alone, so a `sce-static` document with an optional value the
    /// first encoding holds is refused naming the `<data>` and its kind, beside
    /// a uint64, in the order they are bound. Turns red if an optional value is
    /// given a variable, refused as another kind, or left unnamed.
    #[test]
    fn a_composite_value_is_refused_by_its_kind_by_the_second_encoding() {
        let text = STATIC_COUNTER.replace(
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>",
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>\n            \
             <data id=\"due\" sce:type=\"optional&lt;uint8&gt;\" expr=\"null\"/>",
        );
        let refused = jani_refusals(&text);
        assert_eq!(refused.len(), 3, "{refused:#?}");
        assert_eq!(
            refused[2],
            "the <data> `due`: an optional value, which no variable of the second encoding \
             holds (docs/adr/0156, D17)"
        );
    }

    /// docs/adr/0156, D17: a text the first encoding holds as its code points
    /// has no variable of the second encoding, which holds integers and
    /// booleans alone, so it is refused by its kind as a record is. Turns red
    /// if the text is given a variable, refused as another kind, or left
    /// unnamed.
    #[test]
    fn a_text_is_refused_by_its_kind_by_the_second_encoding() {
        let text = STATIC_COUNTER.replace(
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>",
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>\n            \
             <data id=\"said\" sce:type=\"string[8]\" expr=\"'hi'\"/>",
        );
        let refused = jani_refusals(&text);
        assert_eq!(refused.len(), 3, "{refused:#?}");
        assert_eq!(
            refused[2],
            "the <data> `said`: a text, which no variable of the second encoding holds \
             (docs/adr/0156, D17)"
        );
    }

    /// docs/adr/0156, D17: a list, a map and a set the first encoding holds
    /// as sequences have no variable of the second encoding, so each is
    /// refused by its kind. Turns red if one is given a variable, refused as
    /// another kind, or left unnamed.
    #[test]
    fn a_list_a_map_and_a_set_are_refused_by_kind_by_the_second_encoding() {
        let text = STATIC_COUNTER.replace(
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>",
            "<data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>\n            \
             <data id=\"picked\" sce:type=\"list&lt;uint8&gt;[2]\"/>\n            \
             <data id=\"amounts\" sce:type=\"map&lt;uint32, int32&gt;[2]\"/>\n            \
             <data id=\"seen\" sce:type=\"set&lt;uint8&gt;[2]\"/>",
        );
        let refused = jani_refusals(&text);
        let unheld = |data: &str, kind: &str| {
            format!(
                "the <data> `{data}`: {kind}, which no variable of the second encoding holds \
                 (docs/adr/0156, D17)"
            )
        };
        assert_eq!(refused.len(), 5, "{refused:#?}");
        assert_eq!(
            refused[2..],
            [
                unheld("picked", "a list"),
                unheld("amounts", "a map"),
                unheld("seen", "a set")
            ]
        );
    }
}
