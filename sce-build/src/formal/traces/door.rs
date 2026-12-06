// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a door's run (docs/adr/0111, D3, as amended 2026-12-06): the
//! steps of a door's tables of host handles a run trace says (its `handles`),
//! judged a behaviour of the model of the door, `docs/formal/HostHandle.tla`,
//! as a recorded run is judged a behaviour of its document's model.
//!
//! The model names two kinds of entry, the sessions `1..Cs` and the
//! subscribers taken in them `Cs+1..Cs+Cb`, its configuration giving both, and
//! a declaration names the kind of the document's tables each is: the slot of
//! a handle of the sessions' kind is its session, the slot of one of the
//! subscribers' kind its subscriber. Each step is the action of the model its
//! op names (`take` is `Take`, `take-end` is `TakeEnd` of the end at the head of
//! the inbox, `drop` is `HostDropHandle`, `run-end` is `RunEnd`, ...), and a
//! `run-refused`, which is no action, is a step where `StartRun` is not enabled
//! for the handle's entry: its value is not live, or its delivery has ended.
//! What a step says beside its op is held to the state the action makes: the
//! session a take names, and the end, how it came about and how many ended
//! with it a `take-end` or a `flush` says.
//!
//! The model has no generations; the judge holds each step to them itself, as
//! a table gives them: an entry is taken at generation 0 first and one past
//! its last take after, every other step of a handle names the generation its
//! entry was last taken at, and a take in a scope names its session's. A step
//! the judge cannot write as the model's, one that breaks these or names a
//! table the declaration does not or a slot past the entries the configuration
//! gives, refuses the run at that step with no checker.
//!
//! TLC alone judges the trace module: the model holds no integer past TLC's and
//! gives no type Apalache reads, and its configurations are checked by TLC
//! (`docs/formal/models.json`). Each state of the run is held, beside the
//! invariant that the run is not finished, to the invariants of the
//! configuration the declaration names, so a run TLC accepts is one where each
//! holds at every step, and one that breaks one is refused at the step that
//! broke it. A run may instead be declared to be no behaviour of the model,
//! refused at the step it names. Every op that says a field has an altered run,
//! a field given another value or the op another that says the same fields
//! (a run started where it was refused), and each must be refused at the step
//! altered. A step's `after`, its place among the machine's steps, is no
//! state of the door's model, and the judge reads none. A step of a link
//! table beside the door's, which the door's model has no action of, is a step
//! where the door stays as it was ([`OTHER`]): its own judge holds it to the
//! link's model ([`super::link`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use super::{
    altered_in, beside, constants_section, model_problems, refused_as_declared,
    refused_where_altered, tla_string, Alteration, Checkers, Judged, Tally, UNFINISHED,
};
use crate::formal::models::{constants_of, invariants_of, listed, unknown_keys, Report};
use crate::formal::{tlc, FormalError};
use crate::run_trace::{handle_fields_of, DoorStep, HandleOp, RunTrace, HANDLE_OPS};

const DOOR_KEYS: &[&str] = &[
    "trace",
    "module",
    "config",
    "sessions",
    "subscribers",
    "invariants",
    "altered",
    "refused_at",
];
const ALTERED_DOOR_KEYS: &[&str] = &["step", "op", "field", "value"];

/// The constant of the door's model that gives its sessions, `1..Cs`.
pub const SESSIONS: &str = "Cs";

/// The constant of the door's model that gives its subscribers,
/// `Cs+1..Cs+Cb`.
pub const SUBSCRIBERS: &str = "Cb";

/// The suffix of the name of a door's trace module, after the model's.
pub const DOOR_SUFFIX: &str = "Door";

/// The op of a row of a trace module for a step of the run's `handles` that
/// is no action of the model it extends (a step of a link table, for the
/// door's; a step of a door, for a link's): a step where that model stays as
/// it was, so each row stays at the place of its step.
pub const OTHER: &str = "other";

/// What a declaration of a run's `handles` says whichever model judges them
/// (a door's, [`DoorDecl`]; a link table's, [`super::link::LinkDecl`]).
pub(super) struct Handles<'a> {
    pub trace: &'a str,
    pub module: &'a str,
    pub config: &'a str,
    pub invariants: &'a [String],
    pub altered: &'a [AlteredDoor],
    pub refused_at: Option<usize>,
    pub other: &'a BTreeMap<String, Value>,
}

/// The model a run's `handles` are judged against as its declaration and its
/// report name it: the keys the declaration has, the ops of the steps the
/// model takes, and what those steps are of (`door`, `link table`).
pub(super) struct HandlesModel<'a> {
    pub keys: &'a [&'a str],
    pub ops: &'a [&'a str],
    pub what: &'a str,
}

const DOOR_MODEL: HandlesModel<'static> = HandlesModel {
    keys: DOOR_KEYS,
    ops: HANDLE_OPS,
    what: "door",
};

/// One run of a door's tables, the model of the door it is a behaviour of, and
/// its altered runs; or, for a run declared to be no behaviour of the model,
/// the step it is refused at.
#[derive(Debug, Clone, Deserialize)]
pub struct DoorDecl {
    /// The run trace's file, whose `handles` are judged.
    pub trace: String,
    /// The model of the door, beside the manifest.
    pub module: String,
    /// A configuration of that module whose constants the run is judged
    /// under.
    pub config: String,
    /// The kind, as the document's `<sce:host-handle kind>` names it, whose
    /// table is the model's sessions.
    pub sessions: String,
    /// The kind whose table is the model's subscribers, each taken in a
    /// handle of the sessions' kind.
    pub subscribers: String,
    /// The invariants of the configuration each state of the run is held to.
    #[serde(default)]
    pub invariants: Vec<String>,
    #[serde(default)]
    pub altered: Vec<AlteredDoor>,
    /// The place in the run's `handles`, from 0, of the step no behaviour of
    /// the model explains, for a run declared to be refused there.
    #[serde(default)]
    pub refused_at: Option<usize>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl DoorDecl {
    fn handles(&self) -> Handles<'_> {
        Handles {
            trace: &self.trace,
            module: &self.module,
            config: &self.config,
            invariants: &self.invariants,
            altered: &self.altered,
            refused_at: self.refused_at,
            other: &self.other,
        }
    }
}

/// One altered run of a run's `handles`, a door's or a link table's: the run
/// with one field of one step given another value, or the step's op another
/// that says the same fields.
#[derive(Debug, Clone, Deserialize)]
pub struct AlteredDoor {
    /// The step's place in the run's `handles`, from 0.
    pub step: usize,
    /// The step's op, which the step at that place must be.
    pub op: String,
    /// The field given another value, one the op says, or `op`.
    pub field: String,
    /// The value it is given, as the run trace format writes that field.
    pub value: Value,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// The entries of the door's model the configuration whose text is
/// `config_text` gives: how many sessions and how many subscribers.
pub fn entries_of(config_text: &str) -> Option<(u32, u32)> {
    let constants = constants_of(config_text);
    let count = |name: &str| constants.get(name)?.trim().parse::<u32>().ok();
    Some((count(SESSIONS)?, count(SUBSCRIBERS)?))
}

/// What is wrong with a door's declaration, each as one line.
pub fn door_problems(dir: &Path, decl: &DoorDecl) -> Vec<String> {
    let mut problems = handles_problems(dir, &decl.handles(), &DOOR_MODEL);
    let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
    if entries_of(&config_text).is_none() {
        problems.push(format!(
            "{} gives no whole {SESSIONS} and {SUBSCRIBERS}, the sessions and the subscribers \
             of the model the judge writes the run's tables as",
            decl.config
        ));
    }
    if decl.sessions == decl.subscribers {
        problems.push(format!(
            "the kind {} is named both the sessions and the subscribers",
            decl.sessions
        ));
    }
    problems
}

/// What is wrong with a declaration of a run's `handles` whichever `model`
/// judges them, each as one line: a key the model's declaration does not
/// have, a model or a configuration that cannot be read, an invariant the
/// configuration does not list, a run that cannot be read or says no step the
/// model takes, a step declared refused that the run does not have or with
/// altered runs or invariants beside it, an op of the model's that says a
/// field and has no altered run, and an altered run that is none.
pub(super) fn handles_problems(
    dir: &Path,
    decl: &Handles<'_>,
    model: &HandlesModel<'_>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let unknown = unknown_keys(decl.other, model.keys);
    if !unknown.is_empty() {
        problems.push(format!(
            "unknown keys {}",
            listed(&unknown.into_iter().collect())
        ));
    }
    problems.extend(model_problems(dir, decl.module, decl.config, None, None));
    let config_text = std::fs::read_to_string(beside(dir, decl.config)).unwrap_or_default();
    let lists = invariants_of(&config_text);
    for invariant in decl.invariants {
        if !lists.contains(invariant) {
            problems.push(format!(
                "{} lists no invariant {invariant}, which the run is held to",
                decl.config
            ));
        }
    }
    let text = match std::fs::read_to_string(beside(dir, decl.trace)) {
        Ok(text) => text,
        Err(e) => {
            problems.push(format!("cannot be read: {e}"));
            return problems;
        }
    };
    let trace = match RunTrace::from_json(&text) {
        Ok(trace) => trace,
        Err(e) => {
            problems.push(e.to_string());
            return problems;
        }
    };
    let taken = |op: &str| model.ops.contains(&op);
    if !trace.handles.iter().any(|told| taken(told.step.op())) {
        problems.push(format!(
            "the run says no step of a {}, which judges nothing",
            model.what
        ));
    }
    match decl.refused_at {
        Some(at) => {
            if at >= trace.handles.len() {
                problems.push(format!(
                    "refused_at {at} names no step of the {}: the run has {}",
                    model.what,
                    trace.handles.len()
                ));
            }
            if !decl.altered.is_empty() {
                problems.push(
                    "a run declared to be refused has no altered run: it is refused where it \
                     is declared to be, and an alteration would be judged against a run no \
                     behaviour makes"
                        .to_string(),
                );
            }
            if !decl.invariants.is_empty() {
                problems.push(
                    "a run declared to be refused is held to no invariant: no behaviour of the \
                     model is the run, so no state of one is judged"
                        .to_string(),
                );
            }
        }
        None => {
            let ops: BTreeSet<&str> = trace
                .handles
                .iter()
                .map(|told| told.step.op())
                .filter(|&op| {
                    taken(op) && handle_fields_of(op).is_some_and(|fields| !fields.is_empty())
                })
                .collect();
            let altered_ops: BTreeSet<&str> = decl
                .altered
                .iter()
                .map(|altered| altered.op.as_str())
                .collect();
            for op in ops.difference(&altered_ops) {
                problems.push(format!(
                    "no altered run of a {op} step, so nothing shows the judge refuses a wrong \
                     one (docs/adr/0115, D4)"
                ));
            }
        }
    }
    for altered in decl.altered {
        let unknown = unknown_keys(&altered.other, ALTERED_DOOR_KEYS);
        if !unknown.is_empty() {
            problems.push(format!(
                "handles[{}] altered: unknown keys {}",
                altered.step,
                listed(&unknown.into_iter().collect())
            ));
        }
        if let Err(problem) = altered_door_run(&text, altered) {
            problems.push(problem);
        }
    }
    problems
}

/// `trace_text` with `altered` applied, read back as a run; or why it is no
/// altered run: a place past the door's steps, a step of another op, a field
/// the op does not say, an op that says other fields, a value that changes
/// nothing, or one that leaves no run.
pub fn altered_door_run(trace_text: &str, altered: &AlteredDoor) -> Result<RunTrace, String> {
    let field = altered.field.as_str();
    let alteration = Alteration {
        list: "handles",
        at: altered.step,
        kind_key: "op",
        kind: &altered.op,
        field,
        value: &altered.value,
    };
    altered_in(trace_text, alteration, |op| {
        let fields = handle_fields_of(op).unwrap_or_default();
        if field == "op" {
            let same = altered
                .value
                .as_str()
                .and_then(handle_fields_of)
                .is_some_and(|other| other == fields);
            return if same {
                Ok(())
            } else {
                Err(format!(
                    "a {op} step is given the op {}, which says other fields than a {op} step",
                    altered.value
                ))
            };
        }
        if fields.contains(&field) {
            Ok(())
        } else {
            Err(format!("a {op} step does not say `{field}`"))
        }
    })
}

/// A step of a door's run as its trace module holds it: the op, the model's
/// entry of its handle (0 for the run's end), the session entry a take names
/// (0 for none), and the end a `take-end` or a `flush` says, how it came
/// about and how many ended with it (`""` and 0 for none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoorRow {
    pub op: &'static str,
    pub entry: u32,
    pub scope: u32,
    pub end: &'static str,
    pub how: &'static str,
    pub scoped: u32,
}

impl DoorRow {
    /// The row of a step that names no entry: the run's end, or a step that
    /// is no action of the door's.
    fn of_no_entry(op: &'static str) -> Self {
        Self {
            op,
            entry: 0,
            scope: 0,
            end: "",
            how: "",
            scoped: 0,
        }
    }

    /// The row as a record of the trace module's `TraceSteps`.
    fn tla(&self) -> String {
        format!(
            "[op |-> {}, e |-> {}, scope |-> {}, ev |-> {}, how |-> {}, scoped |-> {}]",
            tla_string(self.op),
            self.entry,
            self.scope,
            tla_string(self.end),
            tla_string(self.how),
            self.scoped
        )
    }
}

/// The entry of the door's model, under a configuration of `entries`, of the
/// slot `slot` of the table of `kind`; or why it has none.
fn entry_of(decl: &DoorDecl, entries: (u32, u32), kind: &str, slot: u32) -> Result<u32, String> {
    let (sessions, subscribers) = entries;
    let (first, count) = if kind == decl.sessions {
        (1, sessions)
    } else if kind == decl.subscribers {
        (sessions.saturating_add(1), subscribers)
    } else {
        return Err(format!(
            "its table {kind} is neither the sessions' kind {} nor the subscribers' kind {} the \
             declaration names",
            decl.sessions, decl.subscribers
        ));
    };
    if slot >= count {
        return Err(format!(
            "it names slot {slot} of {kind}, and {} gives the model {count} of its entries",
            decl.config
        ));
    }
    Ok(first + slot)
}

/// The steps of `trace`'s door as its trace module holds them, under a
/// configuration of `entries`; or the place of the first step the judge
/// cannot write as the model's, and why.
pub fn door_rows(
    trace: &RunTrace,
    decl: &DoorDecl,
    entries: (u32, u32),
) -> Result<Vec<DoorRow>, (usize, String)> {
    // The generation each entry was last taken at, by its kind and its slot.
    let mut taken: BTreeMap<(&str, u32), u64> = BTreeMap::new();
    let mut rows = Vec::with_capacity(trace.handles.len());
    for (at, told) in trace.handles.iter().enumerate() {
        let (table, handle, op) = match &told.step {
            DoorStep::Handle { table, handle, op } => (table, handle, op),
            DoorStep::RunEnd => {
                rows.push(DoorRow::of_no_entry(told.step.op()));
                continue;
            }
            // A step of a link table is an action of LinkChannel.tla, which
            // the link's judge holds the run to: the door stays as it was.
            DoorStep::Link { .. } => {
                rows.push(DoorRow::of_no_entry(OTHER));
                continue;
            }
        };
        let refused = |why: String| (at, why);
        let entry = entry_of(decl, entries, table, handle.slot).map_err(refused)?;
        let last = taken.get(&(table.as_str(), handle.slot)).copied();
        let scope = match op {
            HandleOp::Take { scope } => {
                let next = last.map_or(0, |generation| generation.saturating_add(1));
                if handle.generation != next {
                    return Err(refused(format!(
                        "it takes slot {} of {table} at generation {}, and the table takes it \
                         at {next}",
                        handle.slot, handle.generation
                    )));
                }
                let session = match scope {
                    None => 0,
                    Some(index) => {
                        let session =
                            entry_of(decl, entries, &decl.sessions, index.slot).map_err(refused)?;
                        let held = taken.get(&(decl.sessions.as_str(), index.slot));
                        if held != Some(&index.generation) {
                            return Err(refused(format!(
                                "it is taken in slot {} of {} at generation {}, which no take of \
                                 that slot made last",
                                index.slot, decl.sessions, index.generation
                            )));
                        }
                        session
                    }
                };
                taken.insert((table.as_str(), handle.slot), handle.generation);
                session
            }
            _ => {
                if last != Some(handle.generation) {
                    return Err(refused(format!(
                        "it names slot {} of {table} at generation {}, which no take of that \
                         slot made last",
                        handle.slot, handle.generation
                    )));
                }
                0
            }
        };
        let (end, how, scoped) = match op {
            HandleOp::TakeEnd(end) | HandleOp::Flush(end) => {
                (end.event.as_str(), end.how.as_str(), end.scoped)
            }
            _ => ("", "", 0),
        };
        rows.push(DoorRow {
            op: told.step.op(),
            entry,
            scope,
            end,
            how,
            scoped,
        });
    }
    Ok(rows)
}

/// The trace module of a door's run over `module`, the model of the door:
/// each of `rows` the action of the model its op names, constrained to what
/// the step says, and a cursor that moves on with each.
pub fn door_module(module: &str, rows: &[DoorRow]) -> String {
    let steps: Vec<String> = rows.iter().map(DoorRow::tla).collect();
    format!(
        r#"---- MODULE {module}{DOOR_SUFFIX} ----
\* A run of a door's tables as a behaviour {module} must have (docs/adr/0111,
\* D3), written by sce-codegen formal traces and not kept: each step is the
\* action of the model its op names, and what it says beside is what that
\* action makes of the scope taken in and of the end the machine takes.
EXTENDS {module}

VARIABLE traceCursor

TraceSteps == <<
    {steps}
>>

TraceStep(d) ==
    \/ /\ d.op = "take"
       /\ Take(d.e)
       /\ scope'[d.e] = d.scope
    \/ /\ d.op = "release"
       /\ Release(d.e)
    \/ /\ d.op = "let-go"
       /\ LetGo(d.e)
    \/ /\ d.op = "end-delivery"
       /\ EndDelivery(d.e)
    \/ /\ d.op = "machine-end"
       /\ MachineEnd(d.e)
    \/ /\ d.op = "take-end"
       /\ inbox # <<>>
       /\ Head(inbox) = End(d.e, d.ev, d.how, d.scoped)
       /\ TakeEnd
    \/ /\ d.op = "flush"
       /\ held[d.e] # <<>>
       /\ Head(held[d.e]) = End(d.e, d.ev, d.how, d.scoped)
       /\ Flush(d.e)
    \/ /\ d.op = "start-run"
       /\ StartRun(d.e)
    \/ /\ d.op = "run-refused"
       /\ ~(host[d.e] = "live" /\ ~dlv[d.e])
       /\ UNCHANGED vars
    \/ /\ d.op = "finish-run"
       /\ FinishRun(d.e)
    \/ /\ d.op = "drop"
       /\ HostDropHandle(d.e)
    \/ /\ d.op = "run-end"
       /\ RunEnd
    \/ /\ d.op = "{OTHER}"
       /\ UNCHANGED vars

TraceInit == Init /\ traceCursor = 1

TraceNext ==
    /\ traceCursor <= Len(TraceSteps)
    /\ TraceStep(TraceSteps[traceCursor])
    /\ traceCursor' = traceCursor + 1

\* Violated by a behaviour that is the whole run: the run accepted.
{UNFINISHED} == traceCursor <= Len(TraceSteps)
====
"#,
        steps = steps.join(",\n    "),
    )
}

/// The configuration a door's trace module is checked under: the constants of
/// the model's own configuration (`config_text`), the trace module's initial
/// predicate and next-state relation, the `invariants` the run is held to,
/// and after them the invariant whose violation is the run accepted, so a
/// state that breaks one of them is found as that.
pub fn door_config(config_text: &str, invariants: &[String]) -> String {
    let held: Vec<String> = invariants
        .iter()
        .map(String::as_str)
        .chain([UNFINISHED])
        .map(|name| format!("    {name}"))
        .collect();
    format!(
        "{}\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n{}\nCHECK_DEADLOCK FALSE\n",
        constants_section(config_text),
        held.join("\n")
    )
}

/// The step at `at` of `trace`'s `handles` as a line of the report names it.
pub(super) fn door_step_named(trace: &RunTrace, at: usize) -> String {
    let Some(told) = trace.handles.get(at) else {
        return format!("handles[{at}]");
    };
    match &told.step {
        DoorStep::Handle { table, handle, .. } => format!(
            "handles[{at}] ({} of {table} {}/{})",
            told.step.op(),
            handle.slot,
            handle.generation
        ),
        DoorStep::RunEnd => format!("handles[{at}] ({})", told.step.op()),
        DoorStep::Link { table, op } => match op.handle() {
            Some(handle) => format!(
                "handles[{at}] ({} of {table} {}/{})",
                op.name(),
                handle.slot,
                handle.generation
            ),
            None => format!(
                "handles[{at}] ({} of {table} dial {})",
                op.name(),
                op.dial().unwrap_or_default()
            ),
        },
    }
}

/// The verdict on `trace`, a run `decl` declares or an alteration of it,
/// under the configuration whose text is `config_text`, what was printed of
/// it, and whether a checker judged it: a step the judge cannot write as the
/// model's refuses the run there with no checker.
fn judge_door(
    checkers: Checkers<'_>,
    decl: &DoorDecl,
    config_text: &str,
    trace: &RunTrace,
) -> Result<(Judged, String, bool), FormalError> {
    let Some(entries) = entries_of(config_text) else {
        let why = format!("{} gives the model no entries", decl.config);
        return Ok((Judged::NoVerdict(why.clone()), why, false));
    };
    let rows = match door_rows(trace, decl, entries) {
        Ok(rows) => rows,
        Err((at, why)) => return Ok((Judged::RefusedAt(at), why, false)),
    };
    judge_rows(
        checkers,
        &format!("{}{DOOR_SUFFIX}", decl.module),
        &door_module(&decl.module, &rows),
        &door_config(config_text, &decl.invariants),
    )
}

/// The verdict of TLC on the trace module `carried`, whose text is
/// `module_text`, under the configuration whose text is `config`, and what
/// it printed: the last part of the judgement of a run's `handles`, a
/// door's or a link table's.
pub(super) fn judge_rows(
    checkers: Checkers<'_>,
    carried: &str,
    module_text: &str,
    config: &str,
) -> Result<(Judged, String, bool), FormalError> {
    let extra = vec![(format!("{carried}.tla"), module_text.to_string())];
    let config_name = format!("{carried}.cfg");
    let run = tlc::Run {
        tools: checkers.tools,
        sources: checkers.dir,
        module: carried,
        config_name: &config_name,
        config_text: config,
        extra: &extra,
        resources: checkers.resources,
        write_graph: true,
    };
    let (verdict, output) = checkers.answers.tlc(&run)?;
    Ok((verdict, output, true))
}

/// The invariants a run is held to, as the line of the report that accepts it
/// says them.
fn held_shown(invariants: &[String]) -> String {
    if invariants.is_empty() {
        "held to no invariant of its configuration".to_string()
    } else {
        format!("holding {} at every step", invariants.join(", "))
    }
}

/// Judge one door's run and its altered runs, or the run declared to be
/// refused.
pub(super) fn check_door(
    checkers: Checkers<'_>,
    decl: &DoorDecl,
    manifest: &str,
    report: &mut Report<'_>,
    tally: &mut Tally,
) -> Result<(), FormalError> {
    let judge =
        |config_text: &str, trace: &RunTrace| judge_door(checkers, decl, config_text, trace);
    check_handles(
        checkers,
        &decl.handles(),
        DOOR_MODEL.what,
        manifest,
        report,
        tally,
        &judge,
    )
}

/// How a run's `handles` are judged: the configuration's text and the run,
/// to the verdict, what was printed and whether a checker judged it.
pub(super) type JudgeHandles<'a> =
    dyn Fn(&str, &RunTrace) -> Result<(Judged, String, bool), FormalError> + 'a;

/// Judge one run's `handles` by `judge`, the steps of a `what` (`door`,
/// `link table`) and their altered runs, or the run declared to be refused;
/// each line to `report` and `tally`, the manifest shown as `manifest`.
pub(super) fn check_handles(
    checkers: Checkers<'_>,
    decl: &Handles<'_>,
    what: &str,
    manifest: &str,
    report: &mut Report<'_>,
    tally: &mut Tally,
    judge: &JudgeHandles<'_>,
) -> Result<(), FormalError> {
    let dir = checkers.dir;
    let name = decl.trace;
    let declaration = |problem: String| FormalError::Declaration {
        manifest: manifest.to_string(),
        problems: vec![format!("{name}: {problem}")],
    };
    let trace_text = std::fs::read_to_string(beside(dir, name)).unwrap_or_default();
    let config_text = std::fs::read_to_string(beside(dir, decl.config)).unwrap_or_default();
    let trace = RunTrace::from_json(&trace_text).map_err(|e| declaration(e.to_string()))?;
    let (verdict, output, checked) = judge(&config_text, &trace)?;
    let named = |at: usize| door_step_named(&trace, at);
    let shown = format!("{name} under {}", decl.config);
    let (wrong, ok) = match decl.refused_at {
        Some(at) => (
            refused_as_declared(verdict, at, &named),
            format!("refused at {}, as declared", named(at)),
        ),
        None => {
            let wrong = match verdict {
                Judged::Accepted => None,
                Judged::RefusedAt(at) if !checked => Some(format!(
                    "the {what}'s run of the lane {} is no behaviour of {}: at {}, {output}",
                    trace.lane,
                    decl.module,
                    named(at)
                )),
                Judged::RefusedAt(at) => Some(format!(
                    "the {what}'s run of the lane {} is no behaviour of {}: no step of the model \
                     explains {}",
                    trace.lane,
                    decl.module,
                    named(at)
                )),
                Judged::Violated { invariant, at } => Some(format!(
                    "the {what}'s run of the lane {} breaks {invariant} of {} at {}",
                    trace.lane,
                    decl.module,
                    named(at)
                )),
                Judged::ArrivalUnsettled(at) => Some(format!(
                    "refused at {} for an arrival, which no {what}'s run says",
                    named(at)
                )),
                Judged::NoVerdict(why) => Some(why),
            };
            let ok = format!(
                "a behaviour of {} ({} steps of its {what}), to TLC, {}",
                decl.module,
                trace.handles.len(),
                held_shown(decl.invariants)
            );
            (wrong, ok)
        }
    };
    tally.judged(report, checkers.answers, &shown, wrong, &ok, &output);
    for altered in decl.altered {
        let shown_alteration = format!(
            "{shown} with handles[{}] `{}` altered",
            altered.step, altered.field
        );
        let altered_trace = altered_door_run(&trace_text, altered).map_err(declaration)?;
        let (verdict, output, _) = judge(&config_text, &altered_trace)?;
        let wrong = refused_where_altered(verdict, altered.step, "step", "recorded", &|at| {
            door_step_named(&altered_trace, at)
        });
        tally.judged(
            report,
            checkers.answers,
            &shown_alteration,
            wrong,
            "refused there",
            &output,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A door's run of a session and a subscriber taken in it: the
    /// subscriber's delivery ended, an output for it refused, the session
    /// released and the subscriber with it, its value let go of, the session's
    /// slot taken again, and the run's end.
    const RUN: &str = r#"{
  "version": 3,
  "lane": "rust",
  "steps": [],
  "handles": [
    {"after": 0, "op": "take", "table": "peer", "handle": {"slot": 0, "generation": 0}, "scope": null},
    {"after": 0, "op": "take", "table": "subscriber", "handle": {"slot": 1, "generation": 0}, "scope": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "end-delivery", "table": "subscriber", "handle": {"slot": 1, "generation": 0}},
    {"after": 0, "op": "take-end", "table": "subscriber", "handle": {"slot": 1, "generation": 0}, "end": "delivery-ended", "how": "explicit", "scoped": 0},
    {"after": 0, "op": "run-refused", "table": "subscriber", "handle": {"slot": 1, "generation": 0}},
    {"after": 0, "op": "release", "table": "peer", "handle": {"slot": 0, "generation": 0}},
    {"after": 0, "op": "take-end", "table": "peer", "handle": {"slot": 0, "generation": 0}, "end": "released", "how": "explicit", "scoped": 1},
    {"after": 0, "op": "let-go", "table": "subscriber", "handle": {"slot": 1, "generation": 0}},
    {"after": 0, "op": "take", "table": "peer", "handle": {"slot": 0, "generation": 1}, "scope": null},
    {"after": 0, "op": "run-end"}
  ]
}
"#;

    const CONFIG: &str = "SPECIFICATION Spec\nCONSTANTS\n    Cs = 1\n    Cb = 2\n    Q = 1\nINVARIANTS\n    Safe\n    Ends\n";

    fn decl() -> DoorDecl {
        serde_json::from_value(json!({
            "trace": "traces/H.rust.json", "module": "H", "config": "H.cfg",
            "sessions": "peer", "subscribers": "subscriber",
        }))
        .expect("a declaration")
    }

    /// The rows of [`RUN`] as `edit` leaves it, under one session and two
    /// subscribers.
    fn rows_of(edit: impl FnOnce(&mut Value)) -> Result<Vec<DoorRow>, (usize, String)> {
        let mut document: Value = serde_json::from_str(RUN).expect("JSON");
        edit(&mut document);
        let trace = RunTrace::from_json(&document.to_string()).expect("a run");
        door_rows(&trace, &decl(), (1, 2))
    }

    fn row(op: &'static str, entry: u32, scope: u32) -> DoorRow {
        DoorRow {
            op,
            entry,
            scope,
            end: "",
            how: "",
            scoped: 0,
        }
    }

    /// docs/adr/0111, D3: each step of a door is the action its op names at
    /// the entry of its handle. Turns red if a subscriber's slot is not counted
    /// past the sessions, a take in a scope does not name its session's entry,
    /// an end taken is not held to what its step says, or the trace module and
    /// its configuration lose the action, the invariants or the cursor.
    #[test]
    fn each_step_of_a_door_is_the_action_its_op_names_at_its_entry() {
        let rows = rows_of(|_| {}).expect("a run the judge writes");
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[0], row("take", 1, 0));
        assert_eq!(rows[1], row("take", 3, 1));
        assert_eq!(rows[4], row("run-refused", 3, 0));
        assert_eq!(
            rows[6],
            DoorRow {
                op: "take-end",
                entry: 1,
                scope: 0,
                end: "released",
                how: "explicit",
                scoped: 1,
            }
        );
        assert_eq!(rows[9], row("run-end", 0, 0));
        let module = door_module("H", &rows);
        for said in [
            "---- MODULE HDoor ----",
            "EXTENDS H",
            r#"[op |-> "take", e |-> 3, scope |-> 1, ev |-> "", how |-> "", scoped |-> 0]"#,
            r#"[op |-> "take-end", e |-> 1, scope |-> 0, ev |-> "released", how |-> "explicit", scoped |-> 1]"#,
            "/\\ Head(inbox) = End(d.e, d.ev, d.how, d.scoped)",
            "/\\ ~(host[d.e] = \"live\" /\\ ~dlv[d.e])",
            "/\\ HostDropHandle(d.e)",
            "/\\ RunEnd",
            "TraceUnfinished == traceCursor <= Len(TraceSteps)",
        ] {
            assert!(module.contains(said), "{said:?} in\n{module}");
        }
        assert_eq!(
            door_config(CONFIG, &["Safe".to_string()]),
            "CONSTANTS\n    Cs = 1\n    Cb = 2\n    Q = 1\nINIT TraceInit\nNEXT TraceNext\n\
             INVARIANTS\n    Safe\n    TraceUnfinished\nCHECK_DEADLOCK FALSE\n"
        );
        assert_eq!(entries_of(CONFIG), Some((1, 2)));
    }

    /// A run's `handles` hold a link table's steps beside the door's: each is
    /// a row where the door stays as it was, at the place of its step, so a
    /// refusal names the step it is at. Turns red if a step of a link table is
    /// left out of the rows, moves the door, or the module has no step that
    /// stays.
    #[test]
    fn a_step_of_a_link_table_is_a_step_where_the_door_stays() {
        let rows = rows_of(|document| {
            let link = json!({"after": 0, "op": "start-dial", "table": "dialed", "dial": "dial"});
            document["handles"]
                .as_array_mut()
                .expect("a list")
                .insert(1, link);
        })
        .expect("a run the judge writes");
        assert_eq!(rows.len(), 11);
        assert_eq!(rows[1], row(OTHER, 0, 0));
        assert_eq!(rows[2], row("take", 3, 1));
        let module = door_module("H", &rows);
        assert!(
            module.contains("\\/ /\\ d.op = \"other\"\n       /\\ UNCHANGED vars"),
            "{module}"
        );
    }

    /// The generations a table gives, which the model has none of. Turns red
    /// if a step may name a generation its entry was not last taken at, an
    /// entry may be taken again at the generation it was, a take may name a
    /// scope's old generation, or a step may name a table or a slot the model
    /// has no entry of; each refuses the run at that step.
    #[test]
    fn a_step_the_door_cannot_have_is_refused_there_with_no_checker() {
        fn refused(edit: &dyn Fn(&mut Value), at: usize, phrase: &str) {
            let (found, why) = rows_of(|document| edit(document)).expect_err("refused");
            assert_eq!(found, at, "{why}");
            assert!(why.contains(phrase), "{phrase:?} in {why:?}");
        }
        refused(
            &|d| d["handles"][2]["handle"]["generation"] = json!(1),
            2,
            "which no take of that slot made last",
        );
        refused(
            &|d| d["handles"][8]["handle"]["generation"] = json!(0),
            8,
            "and the table takes it at 1",
        );
        refused(
            &|d| d["handles"][1]["scope"]["generation"] = json!(1),
            1,
            "it is taken in slot 0 of peer at generation 1",
        );
        refused(
            &|d| d["handles"][1]["handle"]["slot"] = json!(2),
            1,
            "it names slot 2 of subscriber, and H.cfg gives the model 2 of its entries",
        );
        refused(
            &|d| d["handles"][0]["table"] = json!("query"),
            0,
            "its table query is neither the sessions' kind peer",
        );
    }

    /// The declaration's checks, judged here with no TLC.
    struct Fixture {
        dir: crate::formal::WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: crate::formal::WorkDir::new("test-doors").expect("a working directory"),
            };
            fixture.put("H.tla", "");
            fixture.put("H.cfg", CONFIG);
            std::fs::create_dir_all(fixture.dir.path().join("traces")).expect("a directory");
            fixture.put("traces/H.rust.json", RUN);
            fixture
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.dir.path().join(name), text).expect("written");
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "doors": [{
                "trace": "traces/H.rust.json", "module": "H", "config": "H.cfg",
                "sessions": "peer", "subscribers": "subscriber", "invariants": ["Safe"],
                "altered": [
                    {"step": 1, "op": "take", "field": "scope", "value": null},
                    {"step": 2, "op": "end-delivery", "field": "table", "value": "peer"},
                    {"step": 3, "op": "take-end", "field": "how", "value": "dropped"},
                    {"step": 4, "op": "run-refused", "field": "op", "value": "start-run"},
                    {"step": 5, "op": "release", "field": "op", "value": "let-go"},
                    {"step": 7, "op": "let-go", "field": "op", "value": "release"},
                ],
            }]})
        }

        fn declared(&self, manifest: &Value) -> Vec<String> {
            crate::formal::traces::declared(
                &serde_json::from_value(manifest.clone()).expect("a manifest"),
                self.dir.path(),
            )
        }

        fn one_problem(&self, manifest: &Value, phrase: &str) {
            let problems = self.declared(manifest);
            assert!(
                problems.len() == 1 && problems[0].contains(phrase),
                "expected one problem saying {phrase:?}, got {problems:?}"
            );
        }
    }

    /// docs/adr/0111, D3; docs/adr/0115, D4. Turns red if a door's run may
    /// leave an op that says a field with no altered run, be held to an
    /// invariant its configuration does not list, be judged under a
    /// configuration that gives no entries, be declared refused with altered
    /// runs or past its last step, or twice under one configuration.
    #[test]
    fn a_doors_run_is_declared_with_an_altered_run_of_each_op_and_its_invariants() {
        let fixture = Fixture::new();
        let manifest = fixture.manifest();
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
        let mut wrong = manifest.clone();
        wrong["doors"][0]["altered"]
            .as_array_mut()
            .expect("a list")
            .pop();
        fixture.one_problem(&wrong, "no altered run of a let-go step");
        let mut wrong = manifest.clone();
        wrong["doors"][0]["note"] = json!("x");
        fixture.one_problem(&wrong, "unknown keys ['note']");
        let mut wrong = manifest.clone();
        wrong["doors"][0]["invariants"] = json!(["Safe", "Missing"]);
        fixture.one_problem(&wrong, "H.cfg lists no invariant Missing");
        let mut wrong = manifest.clone();
        wrong["doors"][0]["subscribers"] = json!("peer");
        fixture.one_problem(&wrong, "the kind peer is named both");
        let mut wrong = manifest.clone();
        wrong["doors"][0]["refused_at"] = json!(9);
        let problems = fixture.declared(&wrong);
        for phrase in ["has no altered run", "is held to no invariant"] {
            assert!(
                problems.iter().any(|p| p.contains(phrase)),
                "{phrase:?} in {problems:?}"
            );
        }
        let mut refused = manifest.clone();
        refused["doors"][0] = json!({
            "trace": "traces/H.rust.json", "module": "H", "config": "H.cfg",
            "sessions": "peer", "subscribers": "subscriber", "refused_at": 10,
        });
        fixture.one_problem(
            &refused,
            "refused_at 10 names no step of the door: the run has 10",
        );
        let mut twice = manifest.clone();
        let again = twice["doors"][0].clone();
        twice["doors"].as_array_mut().expect("a list").push(again);
        fixture.one_problem(&twice, "declared twice under H.cfg");
        fixture.put("H.cfg", "CONSTANTS\n    Cs = 1\nINVARIANTS\n    Safe\n");
        fixture.one_problem(&manifest, "H.cfg gives no whole Cs and Cb");
    }

    /// Turns red if an altered step of a door may change its op to one that
    /// says other fields, alter a field its op does not say, or change
    /// nothing; and if the alteration of a field or of the op is not read
    /// back with that one change.
    #[test]
    fn an_altered_step_of_a_door_changes_one_field_its_op_says() {
        let altered = |value: Value| -> Result<RunTrace, String> {
            altered_door_run(RUN, &serde_json::from_value(value).expect("an alteration"))
        };
        let started =
            altered(json!({"step": 4, "op": "run-refused", "field": "op", "value": "start-run"}))
                .expect("an altered run");
        assert_eq!(started.handles[4].step.op(), "start-run");
        let wrong =
            altered(json!({"step": 4, "op": "run-refused", "field": "op", "value": "take-end"}))
                .expect_err("refused");
        assert!(
            wrong.contains("which says other fields than a run-refused step"),
            "{wrong}"
        );
        let wrong = altered(json!({"step": 5, "op": "release", "field": "scope", "value": null}))
            .expect_err("refused");
        assert!(
            wrong.contains("a release step does not say `scope`"),
            "{wrong}"
        );
        let wrong = altered(json!({"step": 3, "op": "take-end", "field": "scoped", "value": 0}))
            .expect_err("refused");
        assert!(wrong.contains("the alteration changes nothing"), "{wrong}");
        let wrong = altered(json!({"step": 3, "op": "take", "field": "scoped", "value": 1}))
            .expect_err("refused");
        assert!(wrong.contains("handles[3] is a take-end step"), "{wrong}");
    }
}
