// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A behaviour TLC reports of a machine's properties module, read back as the
//! run every lane replays (docs/adr/0115, D15 and the converse of D8).
//!
//! TLC prints a behaviour that breaks a property as its states, each a
//! message of its tool mode with the action that reached it and the value of
//! every variable: `n: <Action line .. of module ..>` and then one
//! `/\ name = value` line per variable, continued on the lines after it
//! where the value is long. A temporal property's behaviour ends in a cycle
//! (`n: Back to state: <Action ..>`) or in the machine waiting for ever
//! (`n: Stuttering`). The properties module
//! names each kind of step by an action of its own (`PStart`, ..., `PArrive`,
//! `PDue`), so the action says which step of Appendix D a state was
//! reached by, and its variables say what the step did: `told`, `active`
//! (the configuration, as the record of one flag a state the machine's flat
//! module holds it as, docs/adr/0156, D17), `currentEvent` and `outcome` as
//! a lane's trace port tells them, and the external queue an event from the
//! environment joined, a record of slots.
//!
//! The run is written in the run trace format, with the events the
//! environment put on the queue as its inputs and the cycle it ends in, if any
//! ([`crate::run_trace`]): a scenario. A machine is deterministic in its
//! events, its moments and its host's answers, so each lane that replays the
//! inputs must take the same steps; one that does not is a defect of the
//! model, the generator or the lane, and is not a verdict about the document.
//!
//! Each step says the data too (docs/adr/0156, D17), in the saved form, read
//! by the kinds the document's model holds them in ([`ModelTables`]): the
//! datamodel after it, of a `sce-static` document, whose lanes write it; the
//! data of the event it took, and of each event the environment put on a
//! queue; and the calls of the host it made, from `told`.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};

use super::document_flat::ACTIVE;
use super::document_model::{
    call_of_tag, case_of_tag, event_of_tag, state_of_field, Chosen, Held, LiftReadings,
    ModelTables, INVOKED_DATA_PREFIX, LIFT_DATA_PREFIX, LIFT_READ_FIELD, LIFT_REFUSAL_FIELD,
    LIFT_TAKEN_FIELD, SEND_INSTANCE_TAG, SEND_TAG, SESSION_DATA,
};
use super::properties::{
    invoke_path, ChildModel, CALL_ACTION, CHILD_ACTION, CHILD_ARRIVE_ACTION, CHILD_DUE_ACTION,
    HAND_ACTION,
};
use super::tla_value::UNIT;
use super::tlc;
use crate::run_trace::{
    Called, Fired, Given, Input, InputKind, Microstep, RunTrace, Said, Sampled, Step,
};

/// The lane a scenario names: the model made the run, and no lane did.
pub const MODEL_LANE: &str = "model";

/// What a step of a behaviour of a properties module did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Taken {
    Start,
    Eventless,
    Internal,
    External,
    Stop,
    /// An event came from outside.
    Arrive,
    /// A delayed send came due.
    Due,
    /// A step inside the machine, of a child it composes or between it and
    /// one (docs/adr/0214, the amendment of 2026-12-09, S27): the lane
    /// drives its children as the model does, so a scenario says none.
    Inside,
    /// A delayed send of a child came due: a scenario gives no child a
    /// moment, so a behaviour that takes one is no run a lane replays (S27).
    ChildDue,
    /// An event came from outside to a child (docs/adr/0261, D4): a scenario
    /// says it as an input that names the child (D5).
    ChildArrive,
}

/// Each action of a properties module a step of a behaviour is reached by,
/// as TLC names it, and what the step did. TLC names a step by the innermost
/// operator it reached the step through: a delayed send that came due by
/// `PDue(i)`, which `PDueAny` only quantifies, and so never by `PDueAny`.
pub(super) const ACTIONS: [(&str, Taken); 7] = [
    ("PStart", Taken::Start),
    ("PEventless", Taken::Eventless),
    ("PInternal", Taken::Internal),
    ("PExternal", Taken::External),
    ("PStop", Taken::Stop),
    ("PArrive", Taken::Arrive),
    ("PDue", Taken::Due),
];

/// What the step a behaviour reached by the action TLC names `name` did:
/// an action of [`ACTIONS`], or one of the composition of the machine's
/// children, each of which TLC names by its own operator.
fn taken_by(name: &str) -> Option<Taken> {
    if let Some((_, taken)) = ACTIONS.iter().find(|(action, _)| *action == name) {
        return Some(*taken);
    }
    if name.starts_with(CHILD_DUE_ACTION) {
        return Some(Taken::ChildDue);
    }
    if name.starts_with(CHILD_ARRIVE_ACTION) {
        return Some(Taken::ChildArrive);
    }
    (name == CALL_ACTION || name.starts_with(HAND_ACTION) || name.starts_with(CHILD_ACTION))
        .then_some(Taken::Inside)
}

/// The variables of the two queues, as the machine's flat module names them.
const EXTERNAL_QUEUE: &str = "externalQueue";
const INTERNAL_QUEUE: &str = "internalQueue";

/// What `currentEvent` and `outcome` hold before there is one: AppendixD's
/// `None`, which is no XML name.
const NO_OUTCOME: &str = "<none>";

/// A value as TLC prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Str(String),
    /// A sequence, or a function of `1..n`, which TLC prints as one.
    Seq(Vec<Value>),
    Set(Vec<Value>),
    Record(Vec<(String, Value)>),
    /// A function of another domain, which TLC prints as its pairs:
    /// `(a :> 1 @@ b :> 2)`.
    Function(Vec<(Value, Value)>),
    /// A name TLC prints bare: a model value.
    Name(String),
}

/// One state of a behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The action that reached it, by its name; none for the first state.
    pub action: Option<String>,
    /// Each variable's value, as TLC printed it.
    pub variables: BTreeMap<String, String>,
}

/// A behaviour TLC reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behaviour {
    /// Its states, in order. A behaviour that ends in a cycle ends with the
    /// state the cycle returns to, reached again by the action that closes it.
    pub states: Vec<State>,
    /// The place, from 0, of the state the cycle returns to, for a behaviour
    /// that ends in one.
    pub back_to: Option<usize>,
}

/// The behaviour in a report of TLC, or why there is none to read. Each
/// state is a message of TLC's tool mode ([`tlc::messages`]) and is read by
/// its code (docs/adr/0217, D5): a state with the action that reached it
/// (`STATE_PRINT2`) or with none (`STATE_PRINT1`), the machine waiting for
/// ever (`STATE_PRINT3`), and the state a cycle returns to
/// (`BACK_TO_STATE`).
pub fn read(output: &str) -> Result<Behaviour, String> {
    let mut states: Vec<State> = Vec::new();
    let mut back_to: Option<(usize, Option<String>)> = None;
    for message in tlc::messages(output) {
        let printed = matches!(
            message.code,
            tlc::code::STATE_PRINT1 | tlc::code::STATE_PRINT2 | tlc::code::BACK_TO_STATE
        );
        if !printed {
            continue;
        }
        let Some(params) = message.params() else {
            return Err(format!(
                "TLC printed a state, message {}, in no form of it the judge reads: {:?}",
                message.code, message.body
            ));
        };
        let number: usize = params
            .get(&1)
            .and_then(|number| number.trim().parse().ok())
            .ok_or_else(|| format!("TLC printed a state with no number: {:?}", message.body))?;
        if message.code == tlc::code::BACK_TO_STATE {
            back_to = Some((
                number,
                params.get(&2).map(String::as_str).and_then(action_of),
            ));
            continue;
        }
        if number != states.len() + 1 {
            return Err(format!(
                "TLC's state {number} follows {} states of the behaviour",
                states.len()
            ));
        }
        let (header, text) = if message.code == tlc::code::STATE_PRINT2 {
            (params.get(&2), params.get(&3))
        } else {
            (None, params.get(&2))
        };
        states.push(State {
            action: header.map(String::as_str).and_then(action_of),
            variables: variables(number, text.map_or("", String::as_str))?,
        });
    }
    if states.is_empty() {
        return Err("TLC's report holds no behaviour".to_string());
    }
    let back_to = match back_to {
        None => None,
        Some((number, action)) => {
            if number == 0 || number > states.len() {
                return Err(format!(
                    "TLC's cycle returns to state {number}, of {} states",
                    states.len()
                ));
            }
            let returned = states[number - 1].variables.clone();
            states.push(State {
                action,
                variables: returned,
            });
            Some(number - 1)
        }
    };
    Ok(Behaviour { states, back_to })
}

/// The variables of the state numbered `number` TLC printed as `text`: one
/// `/\ name = value` line for each, its value continued on the lines after
/// it where it is long.
fn variables(number: usize, text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut variables: BTreeMap<String, String> = BTreeMap::new();
    // The variable the last `/\ ` line began.
    let mut open: Option<String> = None;
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("/\\ ") {
            let Some((name, value)) = rest.split_once(" = ") else {
                return Err(format!(
                    "state {number}: a variable TLC printed with no value: {line:?}"
                ));
            };
            let name = name.trim().to_string();
            variables.insert(name.clone(), value.trim().to_string());
            open = Some(name);
        } else if let Some(name) = &open {
            let value = variables.get_mut(name).expect("the open variable");
            value.push(' ');
            value.push_str(line.trim());
        } else {
            return Err(format!(
                "state {number}: a line that is no variable: {line:?}"
            ));
        }
    }
    Ok(variables)
}

/// The name of the action a state's header names, `<PStart line 3, col 1 to
/// ... of module M>`; none for the initial predicate.
fn action_of(header: &str) -> Option<String> {
    let inner = header.trim().strip_prefix('<')?;
    let name: String = inner
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty() && !inner.starts_with("Initial predicate")).then_some(name)
}

/// `behaviour` as a scenario: its steps with what each says of the data, the
/// inputs its environment gave and the cycle it ends in. A behaviour in which
/// a lift took what the model chose for it to read is none (docs/adr/0163,
/// D15): its violation is not reported until a text is shown to read so. So
/// is one in which the session runs under an id a target of its document
/// names (docs/adr/0214, S12): no scenario gives a session's id.
/// `rows` is each row of the machine's transitions, from 1, as
/// [`super::properties::PropertiesModule::rows`] names it, and `tables` the
/// machine's model, whose kinds the data are written by; `children` is the
/// children that model composes, each of which an event from outside may come
/// to (docs/adr/0261, D5).
pub fn scenario(
    behaviour: &Behaviour,
    rows: &[Option<Fired>],
    tables: &ModelTables,
    children: &[ChildModel],
) -> Result<RunTrace, String> {
    // docs/adr/0163, D15: what a lift read in the run is the model's choice
    // of it, and no text is shown to read so, so a run that took one is no
    // run a lane replays.
    for (at, state) in behaviour.states.iter().enumerate() {
        Reading {
            state,
            place: at + 1,
        }
        .lifts_untaken(tables)?;
    }
    // docs/adr/0214, S12: the session's id is chosen as it starts, and held
    // from the first state on.
    if let (Some(unnamed), Some(first)) = (&tables.unnamed_session, behaviour.states.first()) {
        Reading {
            state: first,
            place: 1,
        }
        .session_unnamed(unnamed)?;
    }
    let mut steps: Vec<Step> = Vec::new();
    let mut said: Vec<Said> = Vec::new();
    let mut inputs: Vec<Input> = Vec::new();
    // docs/adr/0115, D15: what the environment gave the data as the session
    // started, and each set of the inputs it gave as a turn opened.
    let mut given = Given::default();
    if let Some(first) = behaviour.states.first() {
        let start = Reading {
            state: first,
            place: 1,
        };
        given.deployed = start.given(tables, Chosen::Deployed)?;
        let inputs_held = start.given(tables, Chosen::Sampled)?;
        if !inputs_held.is_empty() {
            given.sampled.push(Sampled {
                after: 0,
                inputs: inputs_held,
            });
        }
    }
    let mut cycle = (behaviour.back_to == Some(0)).then_some(0);
    for (at, state) in behaviour.states.iter().enumerate().skip(1) {
        let place = at + 1;
        let read = Reading { state, place };
        let name = state
            .action
            .as_deref()
            .ok_or_else(|| format!("state {place} is reached by no action TLC names"))?;
        let taken = taken_by(name).ok_or_else(|| {
            format!("state {place} is reached by `{name}`, no action of a properties module")
        })?;
        match taken {
            Taken::Inside => {}
            Taken::ChildDue => {
                return Err(format!(
                    "state {place}: a delayed send of a child the machine invokes came due, and \
                     a scenario gives no child a moment (docs/adr/0214, the amendment of \
                     2026-12-09, S27)"
                ));
            }
            Taken::ChildArrive => {
                if steps.is_empty() {
                    return Err(format!(
                        "state {place}: an event came to a child before the interpreter started"
                    ));
                }
                let child = name
                    .strip_prefix(CHILD_ARRIVE_ACTION)
                    .and_then(|number| number.parse::<usize>().ok())
                    .and_then(|number| children.iter().find(|child| child.number == number))
                    .ok_or_else(|| {
                        format!(
                            "state {place} is reached by `{name}`, and the machine's model \
                             composes no such child"
                        )
                    })?;
                // The event is the child's, so its data are of the kinds its
                // own model holds them in.
                let (event, data) = read.last_queued(
                    &format!("c{}_{EXTERNAL_QUEUE}", child.number),
                    &child.model.tables,
                )?;
                inputs.push(Input {
                    kind: InputKind::Arrive,
                    invoke: Some(invoke_path(children, child)),
                    after: steps.len(),
                    event,
                    data,
                });
            }
            Taken::Start => {
                steps.push(Step::Start {
                    entered: read.told("entered")?,
                    configuration: read.configuration()?,
                });
                said.push(read.said(tables, false)?);
            }
            Taken::Eventless => {
                steps.push(Step::Eventless(read.microstep(rows)?));
                said.push(read.said(tables, false)?);
            }
            Taken::Internal => {
                steps.push(Step::Internal {
                    event: read.event()?,
                    microstep: read.microstep(rows)?,
                });
                said.push(read.said(tables, true)?);
            }
            Taken::External => {
                steps.push(Step::External {
                    event: read.event()?,
                    microstep: read.microstep(rows)?,
                });
                said.push(read.said(tables, true)?);
            }
            Taken::Stop => {
                steps.push(Step::Stop {
                    exited: read.told("exited")?,
                    outcome: read.outcome()?,
                });
                said.push(read.said(tables, false)?);
            }
            Taken::Arrive | Taken::Due => {
                if steps.is_empty() {
                    return Err(format!(
                        "state {place}: an event came before the interpreter started"
                    ));
                }
                let before = Reading {
                    state: &behaviour.states[at - 1],
                    place: at,
                };
                let (kind, queue) = if taken == Taken::Arrive {
                    (InputKind::Arrive, EXTERNAL_QUEUE)
                } else {
                    (InputKind::Due, read.queue_grown(&before)?)
                };
                let (event, data) = read.last_queued(queue, tables)?;
                inputs.push(Input {
                    kind,
                    invoke: None,
                    after: steps.len(),
                    event,
                    data,
                });
                // A turn the input opened read the inputs the host holds
                // from here on (docs/adr/0172, D2 and D6).
                let held = read.given(tables, Chosen::Sampled)?;
                match given.sampled.last_mut() {
                    Some(last) if last.inputs == held => {}
                    Some(last) if last.after == steps.len() => last.inputs = held,
                    _ if held.is_empty() => {}
                    _ => given.sampled.push(Sampled {
                        after: steps.len(),
                        inputs: held,
                    }),
                }
            }
        }
        if behaviour.back_to == Some(at) {
            cycle = Some(steps.len());
        }
    }
    if steps.is_empty() {
        return Err("the behaviour takes no step of the interpreter".to_string());
    }
    if cycle.is_some_and(|start| start >= steps.len()) {
        return Err(
            "the behaviour's cycle takes no step of the interpreter, which TLC reports as \
             stuttering and never as a cycle"
                .to_string(),
        );
    }
    Ok(RunTrace {
        lane: MODEL_LANE.to_string(),
        steps,
        said,
        handles: Vec::new(),
        inputs,
        given,
        cycle,
    })
}

/// The variables of one state, read as a step says them.
struct Reading<'a> {
    state: &'a State,
    /// Its place in the behaviour, from 1, as TLC numbers it.
    place: usize,
}

impl Reading<'_> {
    fn value(&self, name: &str) -> Result<Value, String> {
        let text = self
            .state
            .variables
            .get(name)
            .ok_or_else(|| format!("state {}: TLC printed no `{name}`", self.place))?;
        value(text).map_err(|why| format!("state {}: `{name}` {why}", self.place))
    }

    fn refuse(&self, what: &str, value: &Value) -> String {
        format!("state {}: {what}, and TLC printed {value:?}", self.place)
    }

    /// That no lift has taken, by this state, what the model chose for it to
    /// read (docs/adr/0163, D15): each choice the datamodel holds for a
    /// variable's lifts (`Chosen::Lifted`) says whether a lift of the turn
    /// took it. A lift of a text the build knows the reading of takes none
    /// ("A violation through a lift"), so a run that took one read a text as
    /// the model chose, a value or a refusal no text is shown to read as,
    /// and is refused by the variable, with what was taken, the texts the
    /// build knows the reading of for it and what it writes no text of
    /// ([`ModelTables::lifts`]); so is a datamodel that holds no such
    /// choice.
    fn lifts_untaken(&self, tables: &ModelTables) -> Result<(), String> {
        let lifted = || {
            tables
                .chosen
                .iter()
                .filter(|(_, chosen)| *chosen == Chosen::Lifted)
                .map(|(id, _)| id)
        };
        if lifted().next().is_none() {
            return Ok(());
        }
        let datamodel = self.value("datamodel")?;
        for id in lifted() {
            let choice = field_of(&datamodel, id);
            let taken = choice.and_then(|choice| field_of(choice, LIFT_TAKEN_FIELD));
            match taken {
                Some(Value::Bool(false)) => {}
                Some(Value::Bool(true)) => {
                    return Err(format!(
                        "state {}: the run takes what a lift reads into `{}` as the model chose \
                         it, {}, and no text is shown to read so (docs/adr/0163, D15): {}",
                        self.place,
                        id.strip_prefix(LIFT_DATA_PREFIX).unwrap_or(id.as_str()),
                        choice.map_or_else(|| "a value or a refusal".to_string(), lift_taken),
                        readings_known(tables.lifts.get(id))
                    ))
                }
                _ => {
                    return Err(self.refuse(
                        &format!("`datamodel.{id}` holds no choice of what a lift reads"),
                        &datamodel,
                    ))
                }
            }
        }
        Ok(())
    }

    /// That the session runs, in this state, under `unnamed`, the id no
    /// target of the document names (docs/adr/0214, S12): no scenario gives
    /// a session's id, so a lane's session runs under one its runtime draws,
    /// which no target names. A behaviour in which the model chose an id a
    /// target names is refused by that id; so is a datamodel that holds none.
    fn session_unnamed(&self, unnamed: &str) -> Result<(), String> {
        let datamodel = self.value("datamodel")?;
        let id = field_of(&datamodel, SESSION_DATA)
            .and_then(|held| saved(&Held::Text { bound: u32::MAX }, held));
        match id {
            Some(Json::String(id)) if id == unnamed => Ok(()),
            Some(Json::String(id)) => Err(format!(
                "state {}: the session runs under the id `{id}`, which a target of the document \
                 names, and no scenario gives a session's id: a lane's session runs under one no \
                 target names (docs/adr/0214, S12)",
                self.place
            )),
            _ => Err(self.refuse(
                &format!("`datamodel.{SESSION_DATA}` holds no session's id"),
                &datamodel,
            )),
        }
    }

    /// The values the datamodel holds of each `<data>` the environment gives
    /// `when` (docs/adr/0115, D15), in the saved form, by their ids; none
    /// where the machine reads no such value. The turn's instant is given
    /// as a turn opens, as an input is, by its name `_x.now_ms`
    /// (docs/adr/0172, D6).
    fn given(&self, tables: &ModelTables, when: Chosen) -> Result<Map<String, Json>, String> {
        let given_when = |chosen: Chosen| {
            chosen == when || (when == Chosen::Sampled && chosen == Chosen::Instant)
        };
        let mut given = Map::new();
        let (Some(typed), true) = (
            &tables.typed,
            tables.chosen.iter().any(|(_, chosen)| given_when(*chosen)),
        ) else {
            return Ok(given);
        };
        let datamodel = self.value("datamodel")?;
        for (id, chosen) in tables
            .chosen
            .iter()
            .filter(|(_, chosen)| given_when(*chosen))
        {
            let value = typed
                .iter()
                .find(|(field, _)| field == id)
                .and_then(|(_, held)| saved(held, field_of(&datamodel, id)?))
                .ok_or_else(|| {
                    self.refuse(
                        &format!("`datamodel.{id}` is no value of the kind of its <data>"),
                        &datamodel,
                    )
                })?;
            let name = if *chosen == Chosen::Instant {
                crate::forge::expr::TURN_INSTANT.to_string()
            } else {
                id.clone()
            };
            given.insert(name, value);
        }
        Ok(given)
    }

    /// A field of `told`, a sequence of states.
    fn told(&self, field: &str) -> Result<Vec<String>, String> {
        let told = self.value("told")?;
        let found = field_of(&told, field)
            .ok_or_else(|| self.refuse(&format!("`told` has no field `{field}`"), &told))?;
        strings(found)
            .ok_or_else(|| self.refuse(&format!("`told.{field}` is no sequence of states"), found))
    }

    /// The configuration: the state of each field of `active` that holds
    /// TRUE, read back from the field's name
    /// (`document_model::state_of_field`), in the order of the states' ids.
    fn configuration(&self) -> Result<Vec<String>, String> {
        let active = self.value(ACTIVE)?;
        let refused = || self.refuse("`active` is no record of a flag of each state", &active);
        let Value::Record(fields) = &active else {
            return Err(refused());
        };
        let mut configuration = Vec::new();
        for (field, held) in fields {
            let state = state_of_field(field).ok_or_else(refused)?;
            match held {
                Value::Bool(true) => configuration.push(state),
                Value::Bool(false) => {}
                _ => return Err(refused()),
            }
        }
        configuration.sort();
        Ok(configuration)
    }

    /// What the step's microstep did: the rows it took, as a run trace names
    /// them, what it exited and entered, and the configuration after it.
    fn microstep(&self, rows: &[Option<Fired>]) -> Result<Microstep, String> {
        let told = self.value("told")?;
        let fired = field_of(&told, "fired")
            .ok_or_else(|| self.refuse("`told` has no field `fired`", &told))?;
        let Value::Seq(taken) = fired else {
            return Err(self.refuse("`told.fired` is no sequence of rows", fired));
        };
        let fired = taken
            .iter()
            .map(|row| match row {
                Value::Int(number) => usize::try_from(*number)
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .and_then(|index| rows.get(index))
                    .and_then(Option::clone)
                    .ok_or_else(|| {
                        format!(
                            "state {}: the step took row {number}, which is no written \
                             transition of the machine",
                            self.place
                        )
                    }),
                other => Err(self.refuse("`told.fired` holds what is no row", other)),
            })
            .collect::<Result<Vec<Fired>, String>>()?;
        Ok(Microstep {
            fired,
            exited: self.told("exited")?,
            entered: self.told("entered")?,
            configuration: self.configuration()?,
        })
    }

    /// The event the step took: `currentEvent` after it.
    fn event(&self) -> Result<String, String> {
        let event = self.value("currentEvent")?;
        event_name(&event).ok_or_else(|| self.refuse("`currentEvent` is no event", &event))
    }

    fn outcome(&self) -> Result<Option<String>, String> {
        match self.value("outcome")? {
            Value::Str(state) if state == NO_OUTCOME => Ok(None),
            Value::Str(state) => Ok(Some(state)),
            other => Err(self.refuse("`outcome` is no state", &other)),
        }
    }

    /// The event the environment put last on the external queue: the one in
    /// the slot its count names, of the record of slots the flat module
    /// holds it as. A queue given more than its capacity holds no last event.
    /// The count of the events `queue` holds, a record of slots within its
    /// capacity.
    fn queued_count(&self, queue: &str) -> Result<i64, String> {
        let value = self.value(queue)?;
        if field_of(&value, "over") != Some(&Value::Bool(false)) {
            return Err(self.refuse(
                &format!("`{queue}` is no record of slots within its capacity"),
                &value,
            ));
        }
        match field_of(&value, "len") {
            Some(Value::Int(count)) => Ok(*count),
            _ => Err(self.refuse(&format!("`{queue}` holds no count"), &value)),
        }
    }

    /// The queue a delayed send that came due put its event on, from the
    /// state `before` the step: the internal queue for a send to
    /// `#_internal`, which a step that comes due grows (docs/adr/0156, D17),
    /// and the external queue for any other.
    fn queue_grown(&self, before: &Reading) -> Result<&'static str, String> {
        let grown = self.queued_count(INTERNAL_QUEUE)? > before.queued_count(INTERNAL_QUEUE)?;
        Ok(if grown {
            INTERNAL_QUEUE
        } else {
            EXTERNAL_QUEUE
        })
    }

    /// The event `queue` ends in, by its name, with its data in the saved
    /// form: the one a step that put an event on it put there.
    fn last_queued(
        &self,
        queue: &str,
        tables: &ModelTables,
    ) -> Result<(String, Option<Json>), String> {
        let count = self.queued_count(queue)?;
        let value = self.value(queue)?;
        let refused = || self.refuse(&format!("`{queue}` ends in no event"), &value);
        let event = field_of(&value, &format!("s{count}")).ok_or_else(refused)?;
        let name = event_name(event).ok_or_else(refused)?;
        Ok((name, self.data_of(tables, event)?))
    }

    /// What the step says of the data (docs/adr/0156, D17), in the saved form:
    /// the datamodel after it where the machine's lanes write one
    /// (`tables.data_saved`), by the kinds of its `<data>` (`tables.typed`),
    /// the data of the event it took where it `took` one, and the calls of the
    /// host it made, from `told`.
    fn said(&self, tables: &ModelTables, took: bool) -> Result<Said, String> {
        let datamodel = match (&tables.typed, tables.data_saved) {
            (None, _) | (Some(_), false) => None,
            (Some(typed), true) => {
                let value = self.value("datamodel")?;
                // A `<data>` the environment gives is no variable a step
                // writes, and no saved state holds it.
                // Whether a child runs is the model's own, and no saved state
                // holds it either (docs/adr/0214, the amendment of 2026-12-09,
                // S22).
                let unsaved = |id: &str| {
                    tables.chosen.iter().any(|(chosen, _)| chosen == id)
                        || id.starts_with(INVOKED_DATA_PREFIX)
                };
                let written: Vec<(String, Held)> = typed
                    .iter()
                    .filter(|(id, _)| !unsaved(id))
                    .cloned()
                    .collect();
                let value = match value {
                    Value::Record(fields) => {
                        Value::Record(fields.into_iter().filter(|(id, _)| !unsaved(id)).collect())
                    }
                    other => other,
                };
                let saved = saved_fields(&written, &value).ok_or_else(|| {
                    self.refuse(
                        "`datamodel` is no value of the kinds of its `<data>`",
                        &value,
                    )
                })?;
                Some(saved)
            }
        };
        let data = if took {
            self.data_of(tables, &self.value("currentEvent")?)?
        } else {
            None
        };
        let told = self.value("told")?;
        let called = field_of(&told, "called")
            .ok_or_else(|| self.refuse("`told` has no field `called`", &told))?;
        let Value::Seq(calls) = called else {
            return Err(self.refuse("`told.called` is no sequence of calls", called));
        };
        // docs/adr/0214, D11: a scenario says the calls of the host a lane's
        // run makes; a send out of the session is an output of the model
        // that no lane's run trace says, and is left out of it.
        let called = calls
            .iter()
            .filter(|call| {
                !variant_of(call)
                    .is_some_and(|(tag, _)| tag == SEND_TAG || tag == SEND_INSTANCE_TAG)
            })
            .map(|call| self.called(tables, call))
            .collect::<Result<Vec<Called>, String>>()?;
        Ok(Said {
            datamodel,
            data,
            called,
        })
    }

    /// The data `event`, a value of the machine's events, carries, one value
    /// in the saved form; none for an event that carries none.
    fn data_of(&self, tables: &ModelTables, event: &Value) -> Result<Option<Json>, String> {
        let refused = || self.refuse("an event is no value of the machine's events", event);
        let (tag, carried) = variant_of(event).ok_or_else(refused)?;
        let name = event_of_tag(tag).ok_or_else(refused)?;
        if is_unit(carried) {
            return Ok(None);
        }
        // docs/adr/0214, D2: an event a send carries one value of carries it
        // in the saved form of its kind.
        if let Some(kind) = tables.one_values.get(&name) {
            return saved(kind, carried).map(Some).ok_or_else(|| {
                self.refuse(
                    &format!("the data of the event {name} are no value of the kind it carries"),
                    event,
                )
            });
        }
        let fields = tables.payloads.get(&name).ok_or_else(|| {
            self.refuse(
                &format!("the event {name} carries data of kinds the model does not hold"),
                event,
            )
        })?;
        saved_fields(fields, carried)
            .map(|fields| Some(Json::Object(fields)))
            .ok_or_else(|| {
                self.refuse(
                    &format!("the data of the event {name} are no value of its schema's fields"),
                    event,
                )
            })
    }

    /// A call of the host as `told.called` holds it: the operation's name and
    /// its arguments in the saved form, none for a call of no argument. A
    /// literal or the value of an operation is held at the parameter its host
    /// declares ([`Held::of_argument`]); a call one of whose arguments' kinds
    /// the model holds no value of is refused: no scenario can say it in the
    /// saved form every lane writes.
    fn called(&self, tables: &ModelTables, call: &Value) -> Result<Called, String> {
        let refused = || self.refuse("`told.called` holds what is no call of the host", call);
        let (tag, carried) = variant_of(call).ok_or_else(refused)?;
        let name = call_of_tag(tag).ok_or_else(refused)?;
        if is_unit(carried) {
            return Ok(Called {
                name,
                arguments: None,
            });
        }
        let Some(Some(kinds)) = tables.call_arguments.get(&name) else {
            return Err(self.refuse(
                &format!(
                    "the call {name} takes an argument of a kind the model holds no value of, \
                     so no scenario says it in the saved form"
                ),
                call,
            ));
        };
        let arguments = saved_fields(kinds, carried).ok_or_else(|| {
            self.refuse(
                &format!("the arguments of the call {name} are no value of their kinds"),
                call,
            )
        })?;
        Ok(Called {
            name,
            arguments: Some(arguments),
        })
    }
}

/// What a lift took of `choice`, the choice of a turn as the datamodel
/// holds it (docs/adr/0163, D15): a value, or the refusal of the code it
/// names.
fn lift_taken(choice: &Value) -> String {
    let code = field_of(choice, LIFT_REFUSAL_FIELD)
        .and_then(|refusal| field_of(refusal, crate::forge::lift::REFUSAL_CODE_FIELD));
    match (field_of(choice, LIFT_READ_FIELD), code) {
        (Some(Value::Bool(true)), _) => "a value".to_string(),
        (Some(Value::Bool(false)), Some(Value::Str(code))) => format!("the refusal `{code}`"),
        _ => "a refusal".to_string(),
    }
}

/// What the build knows of the texts the lifts into a variable read, as a
/// verdict that is not judged says it (docs/adr/0163, D15, "A violation
/// through a lift"): the texts it knows the reading of, which the lift of
/// the run read none of, by what reads them, a schema or each text codec,
/// each text the build writes as JSON writes a text and those the
/// exploration names by their count, and what it writes no text of, each by
/// its name and why.
fn readings_known(readings: Option<&LiftReadings>) -> String {
    let nothing = LiftReadings::default();
    let readings = readings.unwrap_or(&nothing);
    let written = |texts: &[String]| {
        let quoted: Vec<String> = texts
            .iter()
            .map(|text| Json::String(text.clone()).to_string())
            .collect();
        format!("the {} it writes ({})", texts.len(), quoted.join(", "))
    };
    let mut readers = Vec::new();
    if !readings.known.is_empty() {
        readers.push(format!("by schema, {}", written(&readings.known)));
    }
    for (codec, texts) in &readings.through {
        let mut read = Vec::new();
        if !texts.written.is_empty() {
            read.push(written(&texts.written));
        }
        if texts.named > 0 {
            read.push(format!("the {} the exploration names", texts.named));
        }
        if !read.is_empty() {
            readers.push(format!(
                "through the text codec `{codec}`, {}",
                read.join(" and ")
            ));
        }
    }
    let known = if readers.is_empty() {
        "the build knows the reading of no text for it".to_string()
    } else {
        format!(
            "the lift read a text the build does not know the reading of: it knows, {}",
            readers.join("; ")
        )
    };
    if readings.unprinted.is_empty() {
        known
    } else {
        format!(
            "{known}; it writes no text of {}",
            readings.unprinted.join("; nor of ")
        )
    }
}

/// The field `name` of a record.
fn field_of<'v>(record: &'v Value, name: &str) -> Option<&'v Value> {
    match record {
        Value::Record(fields) => fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value),
        _ => None,
    }
}

/// A sequence of strings.
fn strings(value: &Value) -> Option<Vec<String>> {
    match value {
        Value::Seq(items) => items
            .iter()
            .map(|item| match item {
                Value::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// An event's name, read from the variant Appendix D holds it as
/// (`document_model::event_value`): a function of its one tag, which TLC
/// prints as a record (`[Ev_coin |-> "U_OF_UNIT"]`), or as its one pair. None
/// for a value that is no event's, and for `NoEvent`, the event of no name.
fn event_name(value: &Value) -> Option<String> {
    let (tag, _) = variant_of(value)?;
    event_of_tag(tag).filter(|name| !name.is_empty())
}

/// A value of a variant type, as TLC prints it: a function of its one tag,
/// printed as a record (`[Ev_coin |-> "U_OF_UNIT"]`) or as its one pair, read
/// as the tag and what it carries.
fn variant_of(value: &Value) -> Option<(&str, &Value)> {
    match value {
        Value::Record(fields) => match fields.as_slice() {
            [(tag, carried)] => Some((tag.as_str(), carried)),
            _ => None,
        },
        Value::Function(pairs) => match pairs.as_slice() {
            [(Value::Str(tag), carried)] => Some((tag.as_str(), carried)),
            _ => None,
        },
        _ => None,
    }
}

fn is_unit(value: &Value) -> bool {
    matches!(value, Value::Str(text) if text == UNIT)
}

/// The text whose code points `value` is, as TLC prints one; none where it is
/// no text.
fn text_of(value: &Value) -> Option<String> {
    let Value::Seq(points) = value else {
        return None;
    };
    points
        .iter()
        .map(|point| match point {
            Value::Int(code) => u32::try_from(*code).ok().and_then(char::from_u32),
            _ => None,
        })
        .collect()
}

/// `value`, a value of the kind `held` as TLC prints it, in the saved form
/// (`schemas/sce-saved-state.v4.schema.json`, docs/adr/0156, D17): an integer
/// of up to 32 bits as a number and one of 64 as the text of its digits, a
/// decimal from its coefficient as its canonical text (docs/adr/0162, D9), a
/// boolean as itself, an enum's value as its variant's name, a text from its
/// code points, a byte string as the Latin-1 text of its bytes, each byte the
/// character of that code point, as every lane's saved state writes it and
/// the wire carries it (docs/adr/0005, decision 2), a record as the object of
/// its fields, a union's value as one object of its tag beside its case's fields, an optional value as `null`
/// or the value it holds, a JSON object of no schema as itself, a list as the
/// array of its elements, a set as the
/// array of its keys and a map as the array of its entries, each `[key,
/// value]`, in the order the keys were first put (docs/adr/0108, D8). None
/// where it is no value of the kind.
fn saved(held: &Held, value: &Value) -> Option<Json> {
    match (held, value) {
        (Held::Integer(width), Value::Int(number)) => Some(if width.bits > 32 {
            Json::String(number.to_string())
        } else {
            Json::from(*number)
        }),
        // docs/adr/0162, D9: the canonical text of the number the coefficient is.
        (Held::Decimal(ty), Value::Int(coefficient)) => {
            Some(Json::String(ty.text(i128::from(*coefficient))))
        }
        (Held::Boolean, Value::Bool(truth)) => Some(Json::Bool(*truth)),
        (Held::Enum { variants, .. }, Value::Str(name)) => variants
            .iter()
            .any(|(variant, _)| variant == name)
            .then(|| Json::String(name.clone())),
        (Held::Text { .. }, points) => text_of(points).map(Json::String),
        (Held::Bytes { .. }, Value::Seq(bytes)) => bytes
            .iter()
            .map(|byte| match byte {
                Value::Int(byte) => u8::try_from(*byte).ok().map(char::from),
                _ => None,
            })
            .collect::<Option<String>>()
            .map(Json::String),
        (Held::Record { fields, .. }, _) => saved_fields(fields, value).map(Json::Object),
        (Held::Union { tag, cases, .. }, _) => {
            let (case, carried) = variant_of(value)?;
            let variant = case_of_tag(case)?;
            let chosen = cases.iter().find(|case| case.variant == variant)?;
            let mut object = match &chosen.fields {
                Some(fields) => saved_fields(fields, carried)?,
                None if is_unit(carried) => Map::new(),
                None => return None,
            };
            object.insert(tag.clone(), Json::String(variant));
            Some(Json::Object(object))
        }
        (Held::Optional(inner), _) => match variant_of(value)? {
            ("Absent", carried) if is_unit(carried) => Some(Json::Null),
            ("Present", carried) => saved(inner, carried),
            _ => None,
        },
        (Held::List { elem: of, .. } | Held::Set { key: of, .. }, Value::Seq(items)) => items
            .iter()
            .map(|item| saved(of, item))
            .collect::<Option<Vec<Json>>>()
            .map(Json::Array),
        (
            Held::Map {
                key, value: held, ..
            },
            Value::Seq(entries),
        ) => entries
            .iter()
            .map(|entry| match entry {
                Value::Seq(pair) => match pair.as_slice() {
                    [at, of] => Some(Json::Array(vec![saved(key, at)?, saved(held, of)?])),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Option<Vec<Json>>>()
            .map(Json::Array),
        (Held::JsonObject { .. }, value) => {
            // TLC prints the function of no member as the empty sequence.
            let members: &[(Value, Value)] = match value {
                Value::Function(members) => members,
                Value::Seq(items) if items.is_empty() => &[],
                _ => return None,
            };
            let members = members
                .iter()
                .map(|(name, of)| Some((text_of(name)?, text_of(of)?)))
                .collect::<Option<Vec<(String, String)>>>()?;
            super::json_object::saved(members)
        }
        _ => None,
    }
}

/// `value`, a record of `fields` as TLC prints it, as the object of its
/// fields in the saved form; a record of no field TLC prints as the empty
/// function. None where it is not exactly a record of the fields.
fn saved_fields(fields: &[(String, Held)], value: &Value) -> Option<Map<String, Json>> {
    let printed: &[(String, Value)] = match value {
        Value::Record(printed) => printed,
        Value::Seq(items) if items.is_empty() => &[],
        _ => return None,
    };
    if printed.len() != fields.len() {
        return None;
    }
    fields
        .iter()
        .map(|(name, held)| {
            let (_, field) = printed.iter().find(|(printed, _)| printed == name)?;
            Some((name.clone(), saved(held, field)?))
        })
        .collect()
}

/// A value as TLC prints it, or why it is none this reader reads.
pub fn value(text: &str) -> Result<Value, String> {
    let mut cursor = Cursor {
        text: text.as_bytes(),
        at: 0,
    };
    let read = cursor.value()?;
    cursor.space();
    if cursor.at != cursor.text.len() {
        return Err(format!(
            "is no value TLC prints: {:?} follows one",
            &text[cursor.at..]
        ));
    }
    Ok(read)
}

/// A place in the text of a value.
struct Cursor<'t> {
    text: &'t [u8],
    at: usize,
}

impl Cursor<'_> {
    fn space(&mut self) {
        while self.text.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    /// Whether the text goes on with `token`, which is then taken.
    fn take(&mut self, token: &str) -> bool {
        self.space();
        if self.text[self.at..].starts_with(token.as_bytes()) {
            self.at += token.len();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<(), String> {
        if self.take(token) {
            Ok(())
        } else {
            Err(format!(
                "is no value TLC prints: {token:?} is wanted at byte {}",
                self.at
            ))
        }
    }

    /// The items of a sequence or a set, up to `close`.
    fn items(&mut self, close: &str) -> Result<Vec<Value>, String> {
        let mut items = Vec::new();
        if self.take(close) {
            return Ok(items);
        }
        loop {
            items.push(self.value()?);
            if self.take(close) {
                return Ok(items);
            }
            self.expect(",")?;
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        self.space();
        if self.take("<<") {
            return self.items(">>").map(Value::Seq);
        }
        if self.take("{") {
            return self.items("}").map(Value::Set);
        }
        if self.take("[") {
            let mut fields = Vec::new();
            if self.take("]") {
                return Ok(Value::Record(fields));
            }
            loop {
                let name = self.word();
                if name.is_empty() {
                    return Err(format!(
                        "is no value TLC prints: a field with no name at byte {}",
                        self.at
                    ));
                }
                self.expect("|->")?;
                fields.push((name, self.value()?));
                if self.take("]") {
                    return Ok(Value::Record(fields));
                }
                self.expect(",")?;
            }
        }
        if self.take("(") {
            let mut pairs = Vec::new();
            loop {
                let key = self.value()?;
                self.expect(":>")?;
                pairs.push((key, self.value()?));
                if self.take(")") {
                    return Ok(Value::Function(pairs));
                }
                self.expect("@@")?;
            }
        }
        match self.text.get(self.at) {
            Some(b'"') => self.string().map(Value::Str),
            Some(c) if c.is_ascii_digit() || *c == b'-' => self.integer().map(Value::Int),
            _ => match self.word().as_str() {
                "" => Err(format!(
                    "is no value TLC prints: nothing at byte {}",
                    self.at
                )),
                "TRUE" => Ok(Value::Bool(true)),
                "FALSE" => Ok(Value::Bool(false)),
                name => Ok(Value::Name(name.to_string())),
            },
        }
    }

    /// A name: letters, digits and `_`.
    fn word(&mut self) -> String {
        self.space();
        let from = self.at;
        while self
            .text
            .get(self.at)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
        {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[from..self.at]).into_owned()
    }

    fn integer(&mut self) -> Result<i64, String> {
        let from = self.at;
        if self.text.get(self.at) == Some(&b'-') {
            self.at += 1;
        }
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        let digits = String::from_utf8_lossy(&self.text[from..self.at]).into_owned();
        digits
            .parse()
            .map_err(|_| format!("is no value TLC prints: {digits:?} is no integer"))
    }

    /// A string, its escapes undone.
    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut bytes = Vec::new();
        loop {
            match self.text.get(self.at) {
                None => {
                    return Err("is no value TLC prints: a string that does not end".to_string())
                }
                Some(b'"') => {
                    self.at += 1;
                    return String::from_utf8(bytes)
                        .map_err(|_| "is no value TLC prints: a string of no text".to_string());
                }
                Some(b'\\') => {
                    let escaped = match self.text.get(self.at + 1) {
                        Some(b'n') => b'\n',
                        Some(b't') => b'\t',
                        Some(b'r') => b'\r',
                        Some(other) => *other,
                        None => {
                            return Err(
                                "is no value TLC prints: a string that does not end".to_string()
                            )
                        }
                    };
                    bytes.push(escaped);
                    self.at += 2;
                }
                Some(byte) => {
                    bytes.push(*byte);
                    self.at += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::document_model::{state_field, CodecTexts, HeldCase, Width};
    use super::super::tlc::said;
    use super::*;

    /// The turnstile's states, the domain of `active`.
    const STATES: [&str; 2] = ["locked", "unlocked"];

    /// `active` as TLC prints it where the states `held` are active: a
    /// record of one flag a state.
    fn active(held: &[&str]) -> String {
        let pairs: Vec<String> = STATES
            .iter()
            .map(|state| {
                format!(
                    "{} |-> {}",
                    state_field(state),
                    if held.contains(state) {
                        "TRUE"
                    } else {
                        "FALSE"
                    }
                )
            })
            .collect();
        format!("[{}]", pairs.join(", "))
    }

    /// One state as TLC prints it in its tool mode, with the variables a
    /// scenario reads:
    /// `told` with no calls where it names none.
    fn state(
        header: &str,
        told: &str,
        held: &[&str],
        event: &str,
        [external, internal]: [&str; 2],
    ) -> String {
        let told = if told.contains("called |->") {
            told.to_string()
        } else {
            let open = told.trim_end().strip_suffix(']').expect("a record");
            format!("{open}, called |-> <<>>]")
        };
        said::message(
            tlc::code::STATE_PRINT2,
            tlc::CLASS_STATE,
            &format!(
                "{header}\n\
                 /\\ active = {}\n\
                 /\\ arrived = 0\n\
                 /\\ currentEvent = {event}\n\
                 /\\ externalQueue = {external}\n\
                 /\\ internalQueue = {internal}\n\
                 /\\ outcome = \"<none>\"\n\
                 /\\ told = {told}\n",
                active(held)
            ),
        )
    }

    /// The external queue as TLC prints it where it holds `events`: a record
    /// of its count, its overflow and two slots, the slots past the count
    /// holding the event of no name.
    fn queue(events: &[&str]) -> String {
        let slot = |at: usize| events.get(at).copied().unwrap_or(NO_EVENT);
        format!(
            "[len |-> {}, over |-> FALSE, s1 |-> {}, s2 |-> {}]",
            events.len(),
            slot(0),
            slot(1)
        )
    }

    /// A report of a violated invariant whose behaviour is its initial state
    /// alone, the variables `variables`.
    fn one_state(variables: &str) -> String {
        format!(
            "{}{}{}",
            said::invariant_violated("G"),
            said::behaviour_follows(),
            said::state(1, "<Initial predicate>", variables)
        )
    }

    const NO_TOLD: &str = "[exited |-> <<>>, fired |-> <<>>, entered |-> <<>>]";

    /// Appendix D's `NoEvent`, as TLC prints the variant of the empty tag.
    const NO_EVENT: &str = "[Ev_ |-> \"U_OF_UNIT\"]";

    /// The rows of the turnstile of the fixture: `locked`'s coin, then
    /// `unlocked`'s coin, push and relock, then the document's own.
    fn rows() -> Vec<Option<Fired>> {
        let fired = |source: &str, index: u32| {
            Some(Fired {
                source: source.to_string(),
                index,
            })
        };
        vec![
            fired("locked", 0),
            fired("unlocked", 0),
            fired("unlocked", 1),
            fired("unlocked", 2),
            None,
        ]
    }

    /// A report of a violated invariant: the start, a coin from outside, the
    /// coin taken, and a delayed send come due.
    fn invariant_report() -> String {
        let mut text = format!(
            "{}{}",
            said::invariant_violated("Guarantee1"),
            said::behaviour_follows()
        );
        text.push_str(&state(
            "1: <Initial predicate>",
            NO_TOLD,
            &[],
            NO_EVENT,
            [&queue(&[]), &queue(&[])],
        ));
        text.push_str(&state(
            "2: <PStart line 40, col 1 to line 40, col 48 of module turnstileProperties>",
            "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>]",
            &["locked"],
            NO_EVENT,
            [&queue(&[]), &queue(&[])],
        ));
        text.push_str(&state(
            "3: <PArrive line 50, col 1 to line 50, col 80 of module turnstileProperties>",
            NO_TOLD,
            &["locked"],
            NO_EVENT,
            [&queue(&["[Ev_coin |-> \"U_OF_UNIT\"]"]), &queue(&[])],
        ));
        // A value TLC breaks over lines, as it does a long one.
        text.push_str(&state(
            "4: <PExternal line 44, col 1 to line 44, col 54 of module turnstileProperties>",
            "[ exited |-> <<\"locked\">>,\n  fired |-> <<1>>,\n  entered |-> <<\"unlocked\">> ]",
            &["unlocked"],
            "[Ev_coin |-> \"U_OF_UNIT\"]",
            [&queue(&[]), &queue(&[])],
        ));
        text.push_str(&state(
            "5: <PDue line 52, col 1 to line 52, col 40 of module turnstileProperties>",
            "[exited |-> <<\"locked\">>, fired |-> <<1>>, entered |-> <<\"unlocked\">>]",
            &["unlocked"],
            "[Ev_coin |-> \"U_OF_UNIT\"]",
            [&queue(&["[Ev_relock |-> \"U_OF_UNIT\"]"]), &queue(&[])],
        ));
        text.push_str(&said::stats(6, 5, 0));
        text
    }

    /// Turns red if a step of the interpreter is read as another kind, its
    /// rows otherwise than a run trace names them, or an event from the
    /// environment is lost or placed after another step.
    #[test]
    fn a_violation_is_read_as_its_steps_and_its_inputs() {
        let behaviour = read(&invariant_report()).expect("a behaviour");
        assert_eq!(behaviour.states.len(), 5);
        assert_eq!(behaviour.back_to, None);
        assert_eq!(behaviour.states[0].action, None);
        assert_eq!(behaviour.states[3].action.as_deref(), Some("PExternal"));
        let run = scenario(&behaviour, &rows(), &ModelTables::default(), &[]).expect("a scenario");
        assert_eq!(run.lane, MODEL_LANE);
        assert_eq!(
            run.steps,
            vec![
                Step::Start {
                    entered: vec!["locked".to_string()],
                    configuration: vec!["locked".to_string()],
                },
                Step::External {
                    event: "coin".to_string(),
                    microstep: Microstep {
                        fired: vec![Fired {
                            source: "locked".to_string(),
                            index: 0,
                        }],
                        exited: vec!["locked".to_string()],
                        entered: vec!["unlocked".to_string()],
                        configuration: vec!["unlocked".to_string()],
                    },
                },
            ]
        );
        assert_eq!(
            run.inputs,
            vec![
                Input {
                    kind: InputKind::Arrive,
                    invoke: None,
                    after: 1,
                    event: "coin".to_string(),
                    data: None,
                },
                Input {
                    kind: InputKind::Due,
                    invoke: None,
                    after: 2,
                    event: "relock".to_string(),
                    data: None,
                },
            ]
        );
        assert_eq!(run.cycle, None);
        assert_eq!(
            RunTrace::from_json(&run.to_json()).expect("the scenario reads"),
            run,
            "a scenario is a run trace"
        );
    }

    /// Turns red if a cycle loses the step that closes it or is said to
    /// start at another step.
    #[test]
    fn a_cycle_is_closed_by_its_step_and_starts_where_it_returns() {
        let mut text = invariant_report().replace(&said::stats(6, 5, 0), "");
        text.push_str(&said::back_to(
            4,
            "<PExternal line 44, col 1 to line 44, col 54 of module turnstileProperties>",
        ));
        let behaviour = read(&text).expect("a behaviour");
        assert_eq!(behaviour.back_to, Some(3));
        assert_eq!(behaviour.states.len(), 6);
        assert_eq!(behaviour.states[5].action.as_deref(), Some("PExternal"));
        assert_eq!(behaviour.states[5].variables, behaviour.states[3].variables);
        let run = scenario(&behaviour, &rows(), &ModelTables::default(), &[]).expect("a scenario");
        assert_eq!(run.steps.len(), 3);
        assert_eq!(
            run.cycle,
            Some(2),
            "the cycle starts after the coin is taken"
        );
        assert_eq!(run.steps[2].kind(), "external");
    }

    /// Turns red if a machine that waits for ever is read as a cycle, or
    /// what follows its stuttering is read as a state.
    #[test]
    fn a_behaviour_that_stutters_ends_where_it_waits() {
        let stats = said::stats(6, 5, 0);
        let text = invariant_report().replace(&stats, &format!("{}{stats}", said::stuttering(6)));
        let behaviour = read(&text).expect("a behaviour");
        assert_eq!(behaviour.states.len(), 5);
        assert_eq!(behaviour.back_to, None);
    }

    /// Turns red if a behaviour that cannot be the run of a properties module
    /// is written as a scenario.
    #[test]
    fn what_is_no_step_of_a_properties_module_is_refused() {
        let renamed = invariant_report().replace("<PExternal line", "<Next line");
        let refused = scenario(
            &read(&renamed).expect("a behaviour"),
            &rows(),
            &ModelTables::default(),
            &[],
        )
        .expect_err("no action of a properties module");
        assert!(
            refused.contains("`Next`, no action of a properties module"),
            "{refused}"
        );
        // TLC names a delayed send that came due by `PDue`, the operator
        // `PDueAny` quantifies, and never by `PDueAny`.
        let quantifier = invariant_report().replace("<PDue line", "<PDueAny line");
        let refused = scenario(
            &read(&quantifier).expect("a behaviour"),
            &rows(),
            &ModelTables::default(),
            &[],
        )
        .expect_err("the quantifier is no step TLC names");
        assert!(
            refused.contains("`PDueAny`, no action of a properties module"),
            "{refused}"
        );
        let unwritten = invariant_report().replace("fired |-> <<1>>,\n", "fired |-> <<5>>,\n");
        let refused = scenario(
            &read(&unwritten).expect("a behaviour"),
            &rows(),
            &ModelTables::default(),
            &[],
        )
        .expect_err("a row that is no written transition");
        assert!(
            refused.contains("row 5, which is no written transition"),
            "{refused}"
        );
        assert!(read("Model checking completed. No error has been found.").is_err());
        let skipped = invariant_report().replace("\n3: <PArrive", "\n4: <PArrive");
        assert!(read(&skipped).is_err(), "a state skipped is no behaviour");
    }

    /// An event is read from the variant TLC prints, as a record of its one
    /// tag or as its one pair, and the event of no name is no event. Turns red
    /// if the tag is not read back as the name it was written from, or a
    /// value of another shape, the sequence of tokens an event once was among
    /// them, is read as an event.
    #[test]
    fn an_event_is_read_from_the_variant_tlc_prints() {
        let read = |text: &str| event_name(&value(text).expect("a value"));
        assert_eq!(
            read("[Ev_session_2eopen |-> \"U_OF_UNIT\"]").as_deref(),
            Some("session.open")
        );
        assert_eq!(read("(\"Ev_go\" :> [n |-> 7])").as_deref(), Some("go"));
        assert_eq!(read(NO_EVENT), None);
        assert_eq!(read("<<\"coin\">>"), None);
        assert_eq!(read("[Call_log |-> \"U_OF_UNIT\"]"), None);
        assert_eq!(read("[Ev_a |-> 1, Ev_b |-> 2]"), None);
    }

    /// Turns red if a value TLC prints is read as another.
    #[test]
    fn each_value_tlc_prints_is_read() {
        assert_eq!(
            value("[a |-> <<1, -2>>, b |-> {\"x\", \"y\\\"z\"}, c |-> TRUE]"),
            Ok(Value::Record(vec![
                (
                    "a".to_string(),
                    Value::Seq(vec![Value::Int(1), Value::Int(-2)])
                ),
                (
                    "b".to_string(),
                    Value::Set(vec![
                        Value::Str("x".to_string()),
                        Value::Str("y\"z".to_string())
                    ])
                ),
                ("c".to_string(), Value::Bool(true)),
            ]))
        );
        assert_eq!(
            value("(\"h1\" :> {} @@ \"h2\" :> {\"a\"})"),
            Ok(Value::Function(vec![
                (Value::Str("h1".to_string()), Value::Set(Vec::new())),
                (
                    Value::Str("h2".to_string()),
                    Value::Set(vec![Value::Str("a".to_string())])
                ),
            ]))
        );
        assert_eq!(value("<<>>"), Ok(Value::Seq(Vec::new())));
        assert_eq!(value("m1"), Ok(Value::Name("m1".to_string())));
        for refused in ["<<1, 2", "[a 1]", "\"open", "<<1>> 2", ""] {
            assert!(value(refused).is_err(), "{refused:?}");
        }
    }

    /// The configuration is read from `active`, the record of one flag a
    /// state, each state by its field's name read back, in the order of the
    /// ids. Turns red if a state whose flag is FALSE is read as active, a
    /// field is read as another state than the one it names, or a value that
    /// is no such record (the set or the function of strings the
    /// configuration once was, a field that names no state) is read at all.
    #[test]
    fn the_configuration_is_read_from_its_record() {
        let configuration = |active: &str| {
            let text = one_state(&format!("/\\ active = {active}"));
            let behaviour = read(&text).expect("a behaviour");
            let reading = Reading {
                state: &behaviour.states[0],
                place: 1,
            };
            reading.configuration()
        };
        assert_eq!(
            configuration("[s_locked |-> FALSE, s_unlocked |-> TRUE]"),
            Ok(vec!["unlocked".to_string()])
        );
        assert_eq!(
            configuration("[s_unlocked |-> TRUE, s_a__b |-> TRUE, s_locked |-> TRUE]"),
            Ok(vec![
                "a_b".to_string(),
                "locked".to_string(),
                "unlocked".to_string()
            ])
        );
        assert!(configuration("(\"locked\" :> TRUE @@ \"unlocked\" :> TRUE)").is_err());
        assert!(configuration("[locked |-> TRUE]").is_err());
        assert!(configuration("<<>>").is_err());
        assert!(configuration("{\"locked\"}").is_err());
        assert!(configuration("[s_locked |-> 1]").is_err());
    }

    /// A delayed send to `#_internal` that came due is read from the internal
    /// queue it joined, and one to the session from the external queue.
    /// Turns red if a send that came due is read from the external queue
    /// whatever queue it joined: the event the external queue ends in, an
    /// event from outside still waiting there, then stands for it.
    #[test]
    fn a_send_that_came_due_is_read_from_the_queue_it_joined() {
        let tick = "[Ev_tick |-> \"U_OF_UNIT\"]";
        let tock = "[Ev_tock |-> \"U_OF_UNIT\"]";
        let came_due = |queues: [&str; 2]| {
            let mut text = format!(
                "{}{}",
                said::invariant_violated("G"),
                said::behaviour_follows()
            );
            text.push_str(&state(
                "1: <Initial predicate>",
                NO_TOLD,
                &[],
                NO_EVENT,
                [&queue(&[]), &queue(&[])],
            ));
            text.push_str(&state(
                "2: <PStart line 40, col 1 to line 40, col 48 of module M>",
                "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>]",
                &["locked"],
                NO_EVENT,
                [&queue(&[tick]), &queue(&[])],
            ));
            text.push_str(&state(
                "3: <PDue line 52, col 1 to line 52, col 40 of module M>",
                NO_TOLD,
                &["locked"],
                NO_EVENT,
                queues,
            ));
            let run = scenario(
                &read(&text).expect("a behaviour"),
                &rows(),
                &ModelTables::default(),
                &[],
            )
            .expect("a scenario");
            assert_eq!(run.inputs.len(), 1, "{run:?}");
            assert_eq!(run.inputs[0].kind, InputKind::Due, "{run:?}");
            run.inputs[0].event.clone()
        };
        assert_eq!(came_due([&queue(&[tick]), &queue(&[tock])]), "tock");
        assert_eq!(came_due([&queue(&[tick, tock]), &queue(&[])]), "tock");
    }

    /// The event the environment put last on the external queue is read from
    /// the slot the queue's count names, with the data it carries in the
    /// saved form, none for an event that carries none. Turns red if another
    /// slot is read (the first, or the last of the record), the data of the
    /// event are dropped or are another slot's, or a queue given more than its
    /// capacity is read as though it held its events.
    #[test]
    fn the_last_event_queued_is_in_the_slot_its_count_names() {
        let last = |queue: &str| {
            let text = one_state(&format!("/\\ externalQueue = {queue}"));
            let behaviour = read(&text).expect("a behaviour");
            let reading = Reading {
                state: &behaviour.states[0],
                place: 1,
            };
            reading.last_queued(EXTERNAL_QUEUE, &typed_tables())
        };
        let coin = "[Ev_coin |-> [amount |-> 200]]";
        let push = "[Ev_push |-> \"U_OF_UNIT\"]";
        let amount = Some(serde_json::json!({"amount": 200}));
        assert_eq!(last(&queue(&[coin, push])), Ok(("push".to_string(), None)));
        assert_eq!(last(&queue(&[coin])), Ok(("coin".to_string(), amount)));
        assert!(
            last(&queue(&[])).is_err(),
            "an empty queue ends in no event"
        );
        let over = queue(&[coin, push]).replace("over |-> FALSE", "over |-> TRUE");
        assert!(last(&over).is_err(), "{over}");
        assert!(last(&format!("<<{coin}>>")).is_err());
    }

    /// docs/adr/0214, D2: an event a send carries one value of is read with
    /// that value in the saved form of its kind, a byte string as the Latin-1
    /// text of its bytes and an integer of 64 bits as the text of its digits
    /// among them. Turns red if the value is dropped, read as the fields of a
    /// record, written in another form than its kind's, or a value of another
    /// kind is read as one.
    #[test]
    fn the_one_value_an_event_carries_is_read_in_the_saved_form() {
        let mut tables = typed_tables();
        tables
            .one_values
            .insert("frame".to_string(), Held::Bytes { bound: 4 });
        tables.one_values.insert(
            "stamp".to_string(),
            Held::Integer(Width {
                signed: false,
                bits: 64,
            }),
        );
        let last = |event: &str| {
            let text = one_state(&format!("/\\ externalQueue = {}", queue(&[event])));
            let behaviour = read(&text).expect("a behaviour");
            let reading = Reading {
                state: &behaviour.states[0],
                place: 1,
            };
            reading.last_queued(EXTERNAL_QUEUE, &tables)
        };
        assert_eq!(
            last("[Ev_seat |-> <<65, 49>>]"),
            Ok(("seat".to_string(), Some(serde_json::json!("A1"))))
        );
        assert_eq!(
            last("[Ev_frame |-> <<2, 62, 128>>]"),
            Ok(("frame".to_string(), Some(serde_json::json!("\u{2}>\u{80}"))))
        );
        assert_eq!(
            last("[Ev_stamp |-> 7]"),
            Ok(("stamp".to_string(), Some(serde_json::json!("7"))))
        );
        assert_eq!(
            last("[Ev_level |-> -3]"),
            Ok(("level".to_string(), Some(serde_json::json!(-3))))
        );
        assert!(last("[Ev_level |-> TRUE]").is_err());
        assert!(last("[Ev_seat |-> [n |-> 1]]").is_err());
    }

    /// The kinds of the turnstile's data, as the model of a `sce-static`
    /// document holds them: a count of 32 bits, a total of 64, a name, the
    /// amount a coin carries, and the line a call of `log` takes; `beep`
    /// takes an argument whose kind the model does not hold.
    fn typed_tables() -> ModelTables {
        let int = |signed: bool, bits: u8| Held::Integer(Width { signed, bits });
        let mut tables = ModelTables {
            typed: Some(vec![
                ("count".to_string(), int(true, 32)),
                ("total".to_string(), int(false, 64)),
                ("name".to_string(), Held::Text { bound: 8 }),
            ]),
            data_saved: true,
            ..ModelTables::default()
        };
        tables.payloads.insert(
            "coin".to_string(),
            vec![("amount".to_string(), int(false, 8))],
        );
        tables
            .one_values
            .insert("seat".to_string(), Held::Text { bound: 8 });
        tables.one_values.insert("level".to_string(), int(true, 8));
        tables.call_arguments.insert(
            "log".to_string(),
            Some(vec![("line".to_string(), Held::Text { bound: 8 })]),
        );
        tables.call_arguments.insert("beep".to_string(), None);
        tables
    }

    /// `state` with the datamodel TLC printed of it.
    fn with_datamodel(state: &str, datamodel: &str) -> String {
        state.replacen(
            "\n/\\ active",
            &format!("\n/\\ datamodel = {datamodel}\n/\\ active"),
            1,
        )
    }

    /// A report of the turnstile's model that says its data: the start,
    /// which logs, a coin of an amount from outside, and the coin taken.
    fn typed_report(started: &str) -> String {
        let data = |count: i64, total: i64| {
            format!("[count |-> {count}, total |-> {total}, name |-> <<104, 105>>]")
        };
        let coin = "[Ev_coin |-> [amount |-> 200]]";
        let quiet = [queue(&[]), queue(&[])];
        let mut text = format!(
            "{}{}",
            said::invariant_violated("Guarantee1"),
            said::behaviour_follows()
        );
        text.push_str(&with_datamodel(
            &state(
                "1: <Initial predicate>",
                NO_TOLD,
                &[],
                NO_EVENT,
                [&quiet[0], &quiet[1]],
            ),
            &data(0, 0),
        ));
        text.push_str(&with_datamodel(
            &state(
                "2: <PStart line 40, col 1 to line 40, col 48 of module turnstileProperties>",
                started,
                &["locked"],
                NO_EVENT,
                [&quiet[0], &quiet[1]],
            ),
            &data(0, 0),
        ));
        text.push_str(&with_datamodel(
            &state(
                "3: <PArrive line 50, col 1 to line 50, col 80 of module turnstileProperties>",
                NO_TOLD,
                &["locked"],
                NO_EVENT,
                [&queue(&[coin]), &quiet[1]],
            ),
            &data(0, 0),
        ));
        text.push_str(&with_datamodel(
            &state(
                "4: <PExternal line 44, col 1 to line 44, col 54 of module turnstileProperties>",
                "[exited |-> <<\"locked\">>, fired |-> <<1>>, entered |-> <<\"unlocked\">>]",
                &["unlocked"],
                coin,
                [&quiet[0], &quiet[1]],
            ),
            &data(1, 200),
        ));
        text.push_str(&said::stats(5, 4, 0));
        text
    }

    /// docs/adr/0115, D15: a scenario says what its environment gave the data
    /// apart from what each step says of it: the value the deployment
    /// supplied, chosen as the session started, and each set of the inputs
    /// the host held from a moment on, the start's and the one a turn opened
    /// with where it changed; a step's datamodel says neither. Turns red if a
    /// value given the data is said as a variable a step writes, dropped, or
    /// said again where it did not change.
    #[test]
    fn a_scenario_says_what_its_environment_gave_the_data() {
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Call_log |-> [line |-> <<104, 105>>]]>>]";
        let report = typed_report(logged)
            .replacen(
                "name |-> <<104, 105>>]",
                "name |-> <<104, 105>>, limit |-> 3, ready |-> FALSE]",
                2,
            )
            .replace(
                "name |-> <<104, 105>>]",
                "name |-> <<104, 105>>, limit |-> 3, ready |-> TRUE]",
            );
        let mut tables = typed_tables();
        if let Some(typed) = tables.typed.as_mut() {
            typed.push((
                "limit".to_string(),
                Held::Integer(Width {
                    signed: false,
                    bits: 8,
                }),
            ));
            typed.push(("ready".to_string(), Held::Boolean));
        }
        tables.chosen = vec![
            ("limit".to_string(), Chosen::Deployed),
            ("ready".to_string(), Chosen::Sampled),
        ];
        let run = scenario(&read(&report).expect("a behaviour"), &rows(), &tables, &[])
            .expect("a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert_eq!(run.given.deployed, object(serde_json::json!({"limit": 3})));
        assert_eq!(
            run.given.sampled,
            [
                Sampled {
                    after: 0,
                    inputs: object(serde_json::json!({"ready": false})),
                },
                Sampled {
                    after: 1,
                    inputs: object(serde_json::json!({"ready": true})),
                },
            ]
        );
        assert_eq!(
            run.said[0].datamodel,
            Some(object(
                serde_json::json!({"count": 0, "total": "0", "name": "hi"})
            ))
        );
        assert_eq!(
            RunTrace::from_json(&run.to_json()).expect("the scenario reads"),
            run,
            "a scenario with what its environment gave is a run trace"
        );
    }

    /// docs/adr/0172, D6: the turn's instant the model chose is said as the
    /// inputs are, by its name `_x.now_ms`, from the start and again where a
    /// turn opened at another moment, and a step's datamodel says it not.
    /// Turns red if the instant is said under the field the model holds it
    /// in, dropped, or said as data a step writes.
    #[test]
    fn a_scenario_says_the_moment_each_turn_opened_at() {
        let instant = super::super::static_terms::INSTANT_DATA;
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Call_log |-> [line |-> <<104, 105>>]]>>]";
        let report = typed_report(logged)
            .replacen(
                "name |-> <<104, 105>>]",
                &format!("name |-> <<104, 105>>, {instant} |-> 0]"),
                2,
            )
            .replace(
                "name |-> <<104, 105>>]",
                &format!("name |-> <<104, 105>>, {instant} |-> 100]"),
            );
        let mut tables = typed_tables();
        if let Some(typed) = tables.typed.as_mut() {
            typed.push((
                instant.to_string(),
                Held::Integer(Width {
                    signed: false,
                    bits: 64,
                }),
            ));
        }
        tables.chosen = vec![(instant.to_string(), Chosen::Instant)];
        let run = scenario(&read(&report).expect("a behaviour"), &rows(), &tables, &[])
            .expect("a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert!(run.given.deployed.is_empty());
        assert_eq!(
            run.given.sampled,
            [
                Sampled {
                    after: 0,
                    inputs: object(serde_json::json!({"_x.now_ms": "0"})),
                },
                Sampled {
                    after: 1,
                    inputs: object(serde_json::json!({"_x.now_ms": "100"})),
                },
            ]
        );
        assert_eq!(
            run.said[0].datamodel,
            Some(object(
                serde_json::json!({"count": 0, "total": "0", "name": "hi"})
            ))
        );
    }

    /// docs/adr/0163, D15: what a variable's lifts read is the model's choice,
    /// held under a field of its own that says whether a lift took it. A run
    /// in which none did is a scenario, which says the choice neither as an
    /// input nor as data a step writes; a run in which one did reads a text
    /// as no text is shown to read, and is no scenario, by the variable,
    /// with what it took and what the build knows of the variable's texts;
    /// and a datamodel that holds no such choice is refused. Turns red if a
    /// run through a lift is written as a scenario a lane would replay, if a
    /// run through none is refused, if the choice is said as an input or as
    /// data, or if the refusal of a run that took one does not say what it
    /// took, the texts the build knows the reading of and what it writes no
    /// text of.
    #[test]
    fn a_run_that_takes_a_lifts_choice_is_no_scenario() {
        let field = format!("{LIFT_DATA_PREFIX}answer");
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Call_log |-> [line |-> <<104, 105>>]]>>]";
        let choice = |taken: &str| {
            format!(
                "name |-> <<104, 105>>, {field} |-> [{LIFT_TAKEN_FIELD} |-> {taken}, \
                 read |-> TRUE, value |-> 7, refusal |-> 0]]"
            )
        };
        let mut tables = typed_tables();
        let int = Held::Integer(Width {
            signed: false,
            bits: 8,
        });
        if let Some(typed) = tables.typed.as_mut() {
            typed.push((
                field.clone(),
                Held::Record {
                    alias: field.clone(),
                    identity: field.clone(),
                    fields: vec![
                        (LIFT_TAKEN_FIELD.to_string(), Held::Boolean),
                        ("read".to_string(), Held::Boolean),
                        ("value".to_string(), int.clone()),
                        ("refusal".to_string(), int),
                    ],
                },
            ));
        }
        tables.chosen = vec![(field.clone(), Chosen::Lifted)];
        let untaken = typed_report(logged).replace("name |-> <<104, 105>>]", &choice("FALSE"));
        let run = scenario(&read(&untaken).expect("a behaviour"), &rows(), &tables, &[])
            .expect("a run through no lift is a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert!(run.given.deployed.is_empty() && run.given.sampled.is_empty());
        assert_eq!(
            run.said[0].datamodel,
            Some(object(
                serde_json::json!({"count": 0, "total": "0", "name": "hi"})
            ))
        );
        let taken = typed_report(logged)
            .replacen("name |-> <<104, 105>>]", &choice("FALSE"), 2)
            .replace("name |-> <<104, 105>>]", &choice("TRUE"));
        let why = scenario(&read(&taken).expect("a behaviour"), &rows(), &tables, &[])
            .expect_err("a run through a lift is no scenario");
        assert_eq!(
            why,
            "state 3: the run takes what a lift reads into `answer` as the model chose it, a \
             value, and no text is shown to read so (docs/adr/0163, D15): the build knows the \
             reading of no text for it"
        );
        // What the build knows of the variable's texts is said, each text as
        // JSON writes one, and the refusal taken by its code.
        tables.lifts.insert(
            field.clone(),
            LiftReadings {
                known: vec!["{\"id\":7}".to_string(), String::new()],
                through: BTreeMap::from([(
                    "VersionText".to_string(),
                    CodecTexts {
                        written: vec!["1.0.0".to_string()],
                        named: 2,
                    },
                )]),
                unprinted: vec![
                    "the refusals of `tooDeep` that name no place and no bound: the build \
                     writes no text that is refused so"
                        .to_string(),
                    "the refusal `tooFew` through the text codec `VersionText`: no text"
                        .to_string(),
                ],
            },
        );
        let refused = taken.replace(
            "read |-> TRUE, value |-> 7, refusal |-> 0]",
            "read |-> FALSE, value |-> 7, refusal |-> [code |-> \"tooDeep\"]]",
        );
        let why = scenario(&read(&refused).expect("a behaviour"), &rows(), &tables, &[])
            .expect_err("a run through a lift is no scenario");
        assert_eq!(
            why,
            "state 3: the run takes what a lift reads into `answer` as the model chose it, the \
             refusal `tooDeep`, and no text is shown to read so (docs/adr/0163, D15): the lift \
             read a text the build does not know the reading of: it knows, by schema, the 2 it \
             writes (\"{\\\"id\\\":7}\", \"\"); through the text codec `VersionText`, the 1 it \
             writes (\"1.0.0\") and the 2 the exploration names; it writes no text of the \
             refusals of `tooDeep` that name no place and no bound: the build writes no text \
             that is refused so; nor of the refusal `tooFew` through the text codec \
             `VersionText`: no text"
        );
        let unheld = scenario(
            &read(&typed_report(logged)).expect("a behaviour"),
            &rows(),
            &tables,
            &[],
        )
        .expect_err("a datamodel that holds no choice is refused");
        assert!(
            unheld.starts_with(&format!(
                "state 1: `datamodel.{field}` holds no choice of what a lift reads"
            )),
            "{unheld}"
        );
    }

    /// docs/adr/0214, S12: the session's id is the model's choice, held under
    /// a field of its own from the first state. A run under the id no target
    /// names is a scenario, which says the id neither as an input nor as data
    /// a step writes; a run under an id a target names is none, by that id,
    /// since no scenario gives a session's id; and a datamodel that holds no
    /// id is refused. Turns red if a run under a named id is written as a
    /// scenario a lane would replay, if a run under the unnamed one is
    /// refused, or if the id is said as data.
    #[test]
    fn a_run_under_an_id_a_target_names_is_no_scenario() {
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Call_log |-> [line |-> <<104, 105>>]]>>]";
        let unnamed = "00000000-0000-4000-8000-000000000000";
        let points = |id: &str| {
            let each: Vec<String> = id.chars().map(|c| u32::from(c).to_string()).collect();
            format!("<<{}>>", each.join(", "))
        };
        let under = |id: &str| {
            typed_report(logged).replace(
                "name |-> <<104, 105>>]",
                &format!("name |-> <<104, 105>>, {SESSION_DATA} |-> {}]", points(id)),
            )
        };
        let mut tables = typed_tables();
        if let Some(typed) = tables.typed.as_mut() {
            typed.push((SESSION_DATA.to_string(), Held::Text { bound: 36 }));
        }
        tables.chosen = vec![(SESSION_DATA.to_string(), Chosen::Session)];
        tables.unnamed_session = Some(unnamed.to_string());
        let run = scenario(
            &read(&under(unnamed)).expect("a behaviour"),
            &rows(),
            &tables,
            &[],
        )
        .expect("a run under the unnamed id is a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert!(run.given.deployed.is_empty() && run.given.sampled.is_empty());
        assert_eq!(
            run.said[0].datamodel,
            Some(object(
                serde_json::json!({"count": 0, "total": "0", "name": "hi"})
            ))
        );
        let why = scenario(
            &read(&under("desk")).expect("a behaviour"),
            &rows(),
            &tables,
            &[],
        )
        .expect_err("a run under a named id is no scenario");
        assert_eq!(
            why,
            "state 1: the session runs under the id `desk`, which a target of the document \
             names, and no scenario gives a session's id: a lane's session runs under one no \
             target names (docs/adr/0214, S12)"
        );
        let unheld = scenario(
            &read(&typed_report(logged)).expect("a behaviour"),
            &rows(),
            &tables,
            &[],
        )
        .expect_err("a datamodel that holds no id is refused");
        assert!(
            unheld.starts_with(&format!(
                "state 1: `datamodel.{SESSION_DATA}` holds no session's id"
            )),
            "{unheld}"
        );
    }

    /// docs/adr/0156, D17: a scenario says each step's data in the saved form
    /// every lane writes, by the kinds the model holds them in: the
    /// datamodel after it, an integer of 64 bits as the text of its digits and
    /// a text from its code points, the data of the event it took and of the
    /// one the environment gave, and the calls of the host it made. Turns red
    /// if a step's data are dropped or written in another form, or a call
    /// whose argument's kind the model does not hold is written at all.
    #[test]
    fn a_scenario_says_the_data_in_the_saved_form() {
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Call_log |-> [line |-> <<104, 105>>]]>>]";
        let run = scenario(
            &read(&typed_report(logged)).expect("a behaviour"),
            &rows(),
            &typed_tables(),
            &[],
        )
        .expect("a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert_eq!(run.said.len(), run.steps.len());
        assert_eq!(
            run.said[0].datamodel,
            Some(object(
                serde_json::json!({"count": 0, "total": "0", "name": "hi"})
            ))
        );
        assert_eq!(
            run.said[0].called,
            vec![Called {
                name: "log".to_string(),
                arguments: Some(object(serde_json::json!({"line": "hi"}))),
            }]
        );
        assert_eq!(run.said[0].data, None, "the start takes no event");
        let amount = Some(serde_json::json!({"amount": 200}));
        assert_eq!(run.said[1].data, amount);
        assert_eq!(
            run.said[1].datamodel,
            Some(object(
                serde_json::json!({"count": 1, "total": "200", "name": "hi"})
            ))
        );
        assert!(run.said[1].called.is_empty());
        assert_eq!(run.inputs[0].data, amount);
        assert_eq!(
            RunTrace::from_json(&run.to_json()).expect("the scenario reads"),
            run,
            "a scenario with its data is a run trace"
        );
        let unsaved = ModelTables {
            data_saved: false,
            ..typed_tables()
        };
        let run = scenario(
            &read(&typed_report(logged)).expect("a behaviour"),
            &rows(),
            &unsaved,
            &[],
        )
        .expect("a scenario");
        assert!(
            run.said.iter().all(|said| said.datamodel.is_none()),
            "a machine whose lanes write no saved form says no datamodel"
        );
        assert_eq!(run.said[1].data, amount, "its events' data it says");
        let beeped = logged.replace(
            "[Call_log |-> [line |-> <<104, 105>>]]",
            "[Call_beep |-> [n |-> 3]]",
        );
        let refused = scenario(
            &read(&typed_report(&beeped)).expect("a behaviour"),
            &rows(),
            &typed_tables(),
            &[],
        )
        .expect_err("an argument of no kind the model holds");
        assert!(
            refused.contains("the call beep takes an argument"),
            "{refused}"
        );
    }

    /// docs/adr/0214, D11: a send out of the session is an output a step
    /// tells among its calls, and a scenario, which says the calls of the
    /// host a lane's run makes, leaves it out. Turns red if a scenario says
    /// a send as a call, or is refused for one.
    #[test]
    fn a_scenario_leaves_out_a_send_out_of_the_session() {
        let logged = "[exited |-> <<>>, fired |-> <<5>>, entered |-> <<\"locked\">>, \
                      called |-> <<[Send |-> [to |-> \"#ledger\", via |-> \"\", \
                      event |-> [Ev_coin |-> \"U_OF_UNIT\"]]], \
                      [Call_log |-> [line |-> <<104, 105>>]]>>]";
        let run = scenario(
            &read(&typed_report(logged)).expect("a behaviour"),
            &rows(),
            &typed_tables(),
            &[],
        )
        .expect("a scenario");
        let object = |value: serde_json::Value| value.as_object().cloned().expect("an object");
        assert_eq!(
            run.said[0].called,
            vec![Called {
                name: "log".to_string(),
                arguments: Some(object(serde_json::json!({"line": "hi"}))),
            }]
        );
    }

    /// The saved form of each kind the model holds, from the value TLC prints
    /// of it. Turns red if a kind is written in another form than the saved
    /// form's, or a value that is none of the kind is written.
    #[test]
    fn each_kind_is_written_in_the_saved_form() {
        let printed = |text: &str| value(text).expect("a value");
        let int = |signed: bool, bits: u8| Held::Integer(Width { signed, bits });
        assert_eq!(
            saved(&int(true, 32), &printed("-5")),
            Some(serde_json::json!(-5))
        );
        assert_eq!(
            saved(&int(true, 64), &printed("-5")),
            Some(serde_json::json!("-5"))
        );
        assert_eq!(
            saved(&int(false, 32), &printed("7")),
            Some(serde_json::json!(7))
        );
        // docs/adr/0162, D9: a decimal is the canonical text of the number.
        let price =
            Held::Decimal(crate::forge::value_type::DecimalType::new(9, 2).expect("a decimal"));
        assert_eq!(
            saved(&price, &printed("-5")),
            Some(serde_json::json!("-0.05"))
        );
        assert_eq!(
            saved(&price, &printed("0")),
            Some(serde_json::json!("0.00"))
        );
        assert_eq!(saved(&price, &printed("TRUE")), None);
        assert_eq!(
            saved(&Held::Boolean, &printed("TRUE")),
            Some(serde_json::json!(true))
        );
        assert_eq!(saved(&Held::Boolean, &printed("1")), None);
        let colour = Held::Enum {
            alias: "Colour".to_string(),
            identity: "Colour".to_string(),
            variants: vec![("red".to_string(), 0), ("green".to_string(), 1)],
        };
        assert_eq!(
            saved(&colour, &printed("\"green\"")),
            Some(serde_json::json!("green"))
        );
        assert_eq!(saved(&colour, &printed("\"blue\"")), None);
        assert_eq!(
            saved(&Held::Text { bound: 8 }, &printed("<<128512>>")),
            Some(serde_json::json!("\u{1F600}"))
        );
        assert_eq!(
            saved(&Held::Text { bound: 8 }, &printed("<<>>")),
            Some(serde_json::json!(""))
        );
        assert_eq!(
            saved(&Held::Bytes { bound: 8 }, &printed("<<2, 62, 128>>")),
            Some(serde_json::json!("\u{2}>\u{80}"))
        );
        assert_eq!(
            saved(&Held::Bytes { bound: 8 }, &printed("<<>>")),
            Some(serde_json::json!(""))
        );
        assert_eq!(saved(&Held::Bytes { bound: 8 }, &printed("<<256>>")), None);
        // docs/adr/0163, "Amendment (2026-12-27)", V5: the object itself, of
        // each member's text, and the object of no member, the function TLC
        // prints as a sequence of nothing.
        let object = Held::JsonObject {
            bytes: 32,
            depth: 3,
            members: 4,
        };
        assert_eq!(
            saved(
                &object,
                &printed("(<<97>> :> <<49>> @@ <<98, 99>> :> <<91, 123, 125, 93>>)")
            ),
            Some(serde_json::json!({"a": 1, "bc": [{}]}))
        );
        assert_eq!(
            saved(&object, &printed("<<>>")),
            Some(serde_json::json!({}))
        );
        assert_eq!(saved(&object, &printed("(<<97>> :> <<120>>)")), None);
        assert_eq!(saved(&object, &printed("<<1>>")), None);
        let picked = Held::List {
            elem: Box::new(int(false, 8)),
            least: 0,
            bound: 3,
        };
        assert_eq!(
            saved(&picked, &printed("<<4, 9>>")),
            Some(serde_json::json!([4, 9]))
        );
        assert_eq!(saved(&picked, &printed("<<TRUE>>")), None);
        let tags = Held::Set {
            key: Box::new(Held::Text { bound: 8 }),
            bound: 3,
        };
        assert_eq!(
            saved(&tags, &printed("<<<<114>>, <<>>>>")),
            Some(serde_json::json!(["r", ""]))
        );
        let amounts = Held::Map {
            key: Box::new(int(false, 32)),
            value: Box::new(int(true, 64)),
            bound: 3,
        };
        assert_eq!(
            saved(&amounts, &printed("<<<<7, -2>>, <<1, 5>>>>")),
            Some(serde_json::json!([[7, "-2"], [1, "5"]]))
        );
        assert_eq!(
            saved(&amounts, &printed("<<>>")),
            Some(serde_json::json!([]))
        );
        assert_eq!(saved(&amounts, &printed("<<<<7>>>>")), None);
        assert_eq!(saved(&amounts, &printed("<<7, -2>>")), None);
        let shape = Held::Union {
            alias: "Shape".to_string(),
            identity: "Shape".to_string(),
            tag: "kind".to_string(),
            tag_enum: "ShapeKind".to_string(),
            tag_identity: "ShapeKind".to_string(),
            cases: vec![
                HeldCase {
                    variant: "circle".to_string(),
                    value: 0,
                    fields: Some(vec![("r".to_string(), int(true, 32))]),
                },
                HeldCase {
                    variant: "none".to_string(),
                    value: 1,
                    fields: None,
                },
            ],
        };
        assert_eq!(
            saved(&shape, &printed("[Case_circle |-> [r |-> 2]]")),
            Some(serde_json::json!({"kind": "circle", "r": 2}))
        );
        assert_eq!(
            saved(&shape, &printed("[Case_none |-> \"U_OF_UNIT\"]")),
            Some(serde_json::json!({"kind": "none"}))
        );
        assert_eq!(saved(&shape, &printed("[Case_none |-> [r |-> 2]]")), None);
        assert_eq!(saved(&shape, &printed("[Case_square |-> [r |-> 2]]")), None);
        let maybe = Held::Optional(Box::new(int(true, 64)));
        assert_eq!(
            saved(&maybe, &printed("[Absent |-> \"U_OF_UNIT\"]")),
            Some(serde_json::Value::Null)
        );
        assert_eq!(
            saved(&maybe, &printed("[Present |-> 9]")),
            Some(serde_json::json!("9"))
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S27: a step inside the
    /// machine, of its calls, a hand-off or a child's interpreter, is the
    /// lane's own and no step of a scenario, and a child's delayed send
    /// coming due is no run a lane replays; every other action is read by its
    /// exact name. Turns red if a step inside is read as the machine's, a
    /// child's delayed send as a step inside, or a name no action has is
    /// read as one.
    #[test]
    fn a_step_inside_the_machine_is_the_lanes_own_and_a_childs_due_send_no_scenario() {
        for (name, taken) in [
            ("PStart", Some(Taken::Start)),
            ("PDue", Some(Taken::Due)),
            ("PCall", Some(Taken::Inside)),
            ("PHand1Start", Some(Taken::Inside)),
            ("PHand2Late", Some(Taken::Inside)),
            ("PChild1Macrostep", Some(Taken::Inside)),
            ("PChild3Call", Some(Taken::Inside)),
            ("PChildDue1", Some(Taken::ChildDue)),
            ("PChildDueAny2", Some(Taken::ChildDue)),
            ("PChildArrive1", Some(Taken::ChildArrive)),
            ("PDueAny", None),
            ("PCalls", None),
            ("Step1", None),
        ] {
            assert_eq!(taken_by(name), taken, "{name}");
        }
    }
}
