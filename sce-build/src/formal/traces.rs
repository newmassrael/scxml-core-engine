// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a traces manifest (docs/adr/0115, D4 and D8; docs/adr/0146, D1):
//! every recorded run of the code a behaviour of the model it names, and every
//! altered run refused where it was altered.
//!
//! A run is a file of the run trace format ([`crate::run_trace`]) a lane's
//! trace port wrote. It is judged by trace validation (Cirstea, Kuppe, Loillier
//! and Merz, SEFM 2024): the judge writes a TLA+ module that holds the run's
//! steps as a sequence and a cursor into it, and whose next-state relation is
//! the model's, constrained to the step the cursor names, which then moves on.
//! Each step is the action of AppendixD it names (`Start`, `Eventless`,
//! `Internal`, `External`, `Stop`), and what the step says must be what the
//! action made of `told`, `configuration`, `currentEvent` and `outcome`. The
//! environment's steps (`Due`, `Arrive`) are not in a run, since no runtime can
//! tell where an event on its external queue came from; they may come between
//! any two steps and leave the cursor where it is, and the external step that
//! takes an event says which.
//!
//! TLC explores that module whole with the invariant that the cursor has not
//! passed the last step. A behaviour that passes it is a behaviour of the model
//! that is the run, so TLC finding the invariant violated is the run ACCEPTED;
//! TLC finding it holds is the run REFUSED, and the furthest the cursor got in
//! the state graph TLC writes names the first step no behaviour explains. Any
//! other answer judged nothing.
//!
//! A run TLC accepts is asked of Apalache too (docs/adr/0156, D17): the same
//! module, every execution of at most as many steps as TLC's behaviour that is
//! the whole run has. Apalache must find one, so the two tools agree that the
//! run is a behaviour of the model, and the model is read alike by both. Where
//! the manifest names a run's `symbolic` module and configuration, as a
//! models manifest's symbolic run does, Apalache reads the trace module over
//! that module in place of the run's: a document's flat module, whose steps
//! are the document's module's (it extends it), at the same constants.
//!
//! A trace that says too little is accepted though the run was wrong (D4), so
//! the format makes every step say every field its kind has, and the manifest
//! declares, for every kind of step a recorded run holds, an altered run: one
//! field of one step of that kind given another value. Each must be refused at
//! the very step that was altered; refused later, it was explained where it was
//! altered, and the step says less than the judge needs.
//!
//! A model judged with the environment that waits (its configuration gives
//! `ArriveSettled` TRUE, docs/adr/0115, D15) lets an event come from outside,
//! and a delayed send come due, only to a settled machine. A run it refuses is
//! judged again with events arriving at any moment; where that run goes past
//! the step, the host broke the assumption there, and the run is reported so
//! and judged no further, which is the meaning of an assumption.
//!
//! The paths of a manifest are read relative to its directory, which holds the
//! models it names (as a models manifest's do), and every file of the directory
//! of a declared run is declared, so a run dropped from the manifest is seen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::apalache;
use super::document_flat::NO_OVERFLOW;
use super::document_model::{self, DOCUMENT_PREFIX};
use super::models::{constants_of, files_with, listed, unknown_keys, Report};
use super::properties::ARRIVAL_SETTLED;
use super::tlc;
use super::toolchain::{self, TlcPin};
use super::FormalError;
use crate::run_trace::{fields_of, Fired, Microstep, RunTrace, Step};

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-traces.v1.schema.json` repeats.
pub const TRACES_SCHEMA_STATUS: &str = "pre-release";

const TRACE_KEYS: &[&str] = &[
    "trace", "module", "config", "outside", "symbolic", "altered",
];
const SYMBOLIC_KEYS: &[&str] = &["module", "config"];
const ALTERED_KEYS: &[&str] = &["step", "kind", "field", "value"];

/// The invariant of a trace module that its run has not been consumed whole.
pub const UNFINISHED: &str = "TraceUnfinished";

/// A traces manifest, as `schemas/sce-formal-traces.v1.schema.json` describes
/// it. A key the judge does not know is kept in `other` and refused by
/// [`declared`], with every other problem, rather than failing the read.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    /// The version of the format; this judge reads 1.
    #[serde(default)]
    pub v: Option<Value>,
    #[serde(default)]
    pub traces: Vec<TraceDecl>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One recorded run, the model it is a run of, and its altered runs.
#[derive(Debug, Clone, Deserialize)]
pub struct TraceDecl {
    /// The run trace's file.
    pub trace: String,
    /// The module the run is of, beside the manifest.
    pub module: String,
    /// A configuration of that module whose constants the run is judged under.
    pub config: String,
    /// The events that may come from outside, each as the document spells
    /// its name, which the judge gives the model as `Outside` in place of the
    /// configuration (`super::outside`).
    #[serde(default)]
    pub outside: Option<Vec<String>>,
    /// The module and the configuration Apalache reads the run over in place
    /// of `module` and `config`; Apalache reads those where none is named.
    #[serde(default)]
    pub symbolic: Option<SymbolicDecl>,
    #[serde(default)]
    pub altered: Vec<Altered>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// The module and the configuration Apalache reads a recorded run over
/// (docs/adr/0156, D17): a document's flat module, which the module the run
/// names extends, and a configuration of it that gives the run's constants,
/// as a models manifest's symbolic run names them.
#[derive(Debug, Clone, Deserialize)]
pub struct SymbolicDecl {
    /// The module, beside the manifest.
    pub module: String,
    /// A configuration of that module.
    pub config: String,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl TraceDecl {
    /// The module and the configuration Apalache reads the run over: the
    /// symbolic ones where the manifest names them, the run's own otherwise.
    fn read_by_apalache(&self) -> (&str, &str) {
        match &self.symbolic {
            Some(symbolic) => (&symbolic.module, &symbolic.config),
            None => (&self.module, &self.config),
        }
    }
}

/// One altered run: the run with one field of one step given another value.
#[derive(Debug, Clone, Deserialize)]
pub struct Altered {
    /// The step's place in the run's `steps`, from 0.
    pub step: usize,
    /// The step's kind, which the step at that place must be.
    pub kind: String,
    /// The field given another value, one the kind says.
    pub field: String,
    /// The value it is given, as the run trace format writes that field.
    pub value: Value,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// Read a manifest's text. A text that is no manifest is one problem of the
/// declaration.
pub fn parse(text: &str) -> Result<Manifest, String> {
    serde_json::from_str(text).map_err(|e| format!("not a traces manifest: {e}"))
}

/// The head of a section of a configuration.
static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(CONSTANTS?|INIT|NEXT|SPECIFICATION|INVARIANTS?|PROPERT(?:Y|IES)|CHECK_DEADLOCK|SYMMETRY|VIEW|ALIAS|POSTCONDITION|(?:ACTION_)?CONSTRAINTS?)\b",
    )
    .expect("a valid expression")
});

/// A state of the graph TLC writes, by the cursor of the trace module.
static CURSOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"traceCursor = (\d+)").expect("a valid expression"));

/// The CONSTANTS section of a configuration, its head and its lines, and
/// nothing else of it: what the trace module of the same module is given.
pub fn constants_section(config_text: &str) -> String {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in config_text.lines() {
        if SECTION.is_match(line) {
            inside = line.starts_with("CONSTANT");
        }
        if inside {
            kept.push(line);
        }
    }
    kept.join("\n")
}

/// The configuration a trace module is checked under: the constants of the
/// model's own configuration, the trace module's initial predicate and
/// next-state relation, the invariant whose violation is the run accepted,
/// and the one whose violation is a queue of the model given more events
/// than its capacity (docs/adr/0156, D17), past which no behaviour of the
/// model is Appendix D's.
pub fn trace_config(config_text: &str) -> String {
    format!(
        "{}\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    {UNFINISHED}\n    {NO_OVERFLOW}\n\
         CHECK_DEADLOCK FALSE\n",
        constants_section(config_text)
    )
}

/// A TLA+ string literal of `text`.
fn tla_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn tla_sequence(items: impl Iterator<Item = String>) -> String {
    let items: Vec<String> = items.collect();
    if items.is_empty() {
        "<<>>".to_string()
    } else {
        format!("<< {} >>", items.join(", "))
    }
}

fn tla_names(names: &[String]) -> String {
    tla_sequence(names.iter().map(|name| tla_string(name)))
}

fn tla_set(names: &[String]) -> String {
    let items: Vec<String> = names.iter().map(|name| tla_string(name)).collect();
    format!("{{{}}}", items.join(", "))
}

fn tla_fired(fired: &[Fired]) -> String {
    tla_sequence(
        fired
            .iter()
            .map(|row| format!("<< {}, {} >>", tla_string(&row.source), row.index)),
    )
}

/// The event of no name, as a document's module names it.
fn no_event() -> String {
    format!("{DOCUMENT_PREFIX}NoEvent")
}

/// One step as a record of the trace module, with every field, so the
/// sequence is of one shape; a field the step's kind does not say holds a
/// value the trace module never reads.
fn tla_step(step: &Step) -> String {
    let none = || "None".to_string();
    let (event, microstep, entered, configuration, exited, outcome) = match step {
        Step::Start {
            entered,
            configuration,
        } => (
            no_event(),
            None,
            tla_names(entered),
            tla_set(configuration),
            "<<>>".to_string(),
            none(),
        ),
        Step::Eventless(said) => (
            no_event(),
            Some(said),
            String::new(),
            String::new(),
            String::new(),
            none(),
        ),
        Step::Internal { event, microstep } | Step::External { event, microstep } => (
            document_model::event_value(event),
            Some(microstep),
            String::new(),
            String::new(),
            String::new(),
            none(),
        ),
        Step::Stop { exited, outcome } => (
            no_event(),
            None,
            "<<>>".to_string(),
            "{}".to_string(),
            tla_names(exited),
            outcome.as_deref().map_or_else(none, tla_string),
        ),
    };
    let (fired, exited, entered, configuration) = match microstep {
        Some(Microstep {
            fired,
            exited,
            entered,
            configuration,
        }) => (
            tla_fired(fired),
            tla_names(exited),
            tla_names(entered),
            tla_set(configuration),
        ),
        None => ("<<>>".to_string(), exited, entered, configuration),
    };
    format!(
        "[kind |-> {}, event |-> {event}, fired |-> {fired}, exited |-> {exited}, \
         entered |-> {entered}, configuration |-> {configuration}, outcome |-> {outcome}]",
        tla_string(step.kind())
    )
}

/// The trace module of `trace`, a run of `module`: its steps, a cursor into
/// them, and `module`'s next-state relation constrained to the step the cursor
/// names, with the environment's steps between any two.
pub fn trace_module(module: &str, trace: &RunTrace) -> String {
    let steps: Vec<String> = trace.steps.iter().map(tla_step).collect();
    format!(
        r#"---- MODULE {module}Trace ----
(***************************************************************************)
(* A run of the lane {lane} as a behaviour {module} must have (docs/adr/0115, *)
(* D4 and D8), written by sce-codegen formal traces and not kept: each step *)
(* is the action of AppendixD it names, and what it says is what that      *)
(* action makes of told, configuration, currentEvent and outcome.          *)
(***************************************************************************)
EXTENDS {module}

VARIABLE
    \* @type: Int;
    traceCursor

\* @type: Seq({STEP_TYPE});
TraceSteps == <<
    {steps}
>>

\* The row of a transition a step names by its source and its position among
\* that source's own transitions (docs/adr/0089); 0, which is no row, when the
\* source has no such transition.
\* @type: <<Str, Int>> => Int;
TraceRow(f) ==
    IF f[2] + 1 <= Len(TransitionsOf(f[1])) THEN TransitionsOf(f[1])[f[2] + 1] ELSE 0

\* The rows of the transitions a step names, in order: a fold, which TLC and
\* Apalache both read.
\* @type: Seq(<<Str, Int>>) => Seq(Int);
TraceRows(fs) ==
    LET \* @type: (Seq(Int), <<Str, Int>>) => Seq(Int);
        Row(rows, f) == Append(rows, TraceRow(f))
    IN ApaFoldSeqLeft(Row, <<>>, fs)

\* @type: {STEP_TYPE} => {SAID_TYPE};
TraceTold(s) == [exited |-> s.exited, fired |-> TraceRows(s.fired), entered |-> s.entered]

\* What a step of the run says of told: the run trace format states no call
\* of the host, so a run is not judged on the calls (told.called).
\* @type: {TOLD_TYPE} => {SAID_TYPE};
TraceSaid(t) == [exited |-> t.exited, fired |-> t.fired, entered |-> t.entered]

TraceInit == Init /\ traceCursor = 1

TraceStep(s) ==
    \/ /\ s.kind = "start"
       /\ Start
       /\ told'.entered = s.entered
       /\ configuration' = s.configuration
    \/ /\ s.kind = "eventless"
       /\ Eventless
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
    \/ /\ s.kind = "internal"
       /\ Internal
       /\ currentEvent' = s.event
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
    \/ /\ s.kind = "external"
       /\ External
       /\ currentEvent' = s.event
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
    \/ /\ s.kind = "stop"
       /\ Stop
       /\ told'.exited = s.exited
       /\ outcome' = s.outcome

\* A step of the run, or a step of the environment, which no run says.
TraceNext ==
    \/ /\ traceCursor <= Len(TraceSteps)
       /\ TraceStep(TraceSteps[traceCursor])
       /\ traceCursor' = traceCursor + 1
    \/ /\ \/ \E i \in 1..DelayedCapacity : Due(i)
          \/ \E e \in Outside : Arrive(e)
       /\ UNCHANGED traceCursor

\* Violated by a behaviour that is the whole run: the run accepted.
{UNFINISHED} == traceCursor <= Len(TraceSteps)
====
"#,
        lane = trace.lane,
        steps = steps.join(",\n    "),
    )
}

/// The type of a step of the trace module ([`tla_step`]), in Apalache's
/// notation, so a run of no step, an empty sequence of rows and a tuple of a
/// source and a position are each read as the one shape they are.
const STEP_TYPE: &str = "{kind: Str, event: $event, fired: Seq(<<Str, Int>>), exited: Seq(Str), \
                         entered: Seq(Str), configuration: Set(Str), outcome: Str}";

/// The type of what a step of the model tells (AppendixD.tla's `told`), and of
/// what a step of a run says of it, in Apalache's notation: each operator of
/// the trace module that takes a record names its row, which Apalache's type
/// system does not infer of a parameter it reads fields of.
const TOLD_TYPE: &str =
    "{exited: Seq(Str), fired: Seq(Int), entered: Seq(Str), called: Seq($call)}";
const SAID_TYPE: &str = "{exited: Seq(Str), fired: Seq(Int), entered: Seq(Str)}";

/// What TLC made of one trace module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    /// A behaviour of the model is the whole run.
    Accepted,
    /// No behaviour explains the step at this place of the run's `steps`.
    RefusedAt(usize),
    /// Judged with the environment that waits, no behaviour explains the step
    /// at this place, and one does where events arrive at any moment: an event
    /// came from outside, or a delayed send came due, before it while the
    /// machine was not settled, so the run broke the assumption there and is
    /// judged no further (docs/adr/0115, D15).
    ArrivalUnsettled(usize),
    /// TLC did not judge: what it answered.
    NoVerdict(String),
}

/// The furthest place of the run a behaviour reached, from the graph TLC
/// wrote: the place of the first step it did not explain.
pub fn first_unexplained(dot: &str) -> Option<usize> {
    CURSOR
        .captures_iter(dot)
        .filter_map(|found| found[1].parse::<usize>().ok())
        .max()
        .map(|cursor| cursor.saturating_sub(1))
}

/// What TLC's answer to a trace module says of the run.
pub fn judged(answer: &tlc::Answer) -> Judged {
    match answer.status {
        tlc::SAFETY if tlc::violated_invariants(&answer.output) == [UNFINISHED] => Judged::Accepted,
        tlc::SAFETY if tlc::violated_invariants(&answer.output) == [NO_OVERFLOW] => {
            Judged::NoVerdict(
                "a behaviour of the run gives a queue more events than the capacity the model \
                 holds, past which the model is not Appendix D's"
                    .to_string(),
            )
        }
        tlc::HOLDS => match answer.graph.as_deref().and_then(first_unexplained) {
            Some(at) => Judged::RefusedAt(at),
            None => Judged::NoVerdict("TLC wrote no graph of the run's states".to_string()),
        },
        status => Judged::NoVerdict(format!(
            "TLC answered {status}, which judges nothing of a run"
        )),
    }
}

/// Whether a configuration gives `ArriveSettled` TRUE: its model lets an
/// event come from outside, and a delayed send come due, only to a settled
/// machine (docs/adr/0115, D15).
pub fn arrives_settled(config_text: &str) -> bool {
    constants_of(config_text)
        .get("ArriveSettled")
        .is_some_and(|value| value == "TRUE")
}

/// `config_text` with `ArriveSettled` FALSE: events arrive at any moment.
pub fn arriving_anytime(config_text: &str) -> String {
    let mut text: String = config_text
        .lines()
        .map(|line| {
            let code = line.split("\\*").next().unwrap_or("");
            match code.split_once('=') {
                Some((name, value)) if name.trim() == "ArriveSettled" && value.trim() == "TRUE" => {
                    "    ArriveSettled = FALSE".to_string()
                }
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    text
}

/// What a run refused under the environment that waits (`waiting`) is,
/// given what the same run is where events arrive at any moment
/// (`anytime`): where that run goes past the step refused, the refusal was
/// of an arrival the assumption does not let come there, and the assumption
/// is broken at that step; else the refusal is the run's.
pub fn under_arrival(waiting: Judged, anytime: Judged) -> Judged {
    match (waiting, anytime) {
        (Judged::RefusedAt(at), Judged::Accepted) => Judged::ArrivalUnsettled(at),
        (Judged::RefusedAt(at), Judged::RefusedAt(later)) if later > at => {
            Judged::ArrivalUnsettled(at)
        }
        (waiting, _) => waiting,
    }
}

/// `trace_text` with `altered` applied, read back as a run; or why it is no
/// altered run: a place past the run, a step of another kind, a field the kind
/// does not say, a value that changes nothing, or one that leaves no run.
pub fn altered_run(trace_text: &str, altered: &Altered) -> Result<RunTrace, String> {
    let mut document: Value =
        serde_json::from_str(trace_text).map_err(|e| format!("not a run trace: {e}"))?;
    let at = altered.step;
    let Some(step) = document
        .get_mut("steps")
        .and_then(Value::as_array_mut)
        .and_then(|steps| steps.get_mut(at))
    else {
        return Err(format!("the run has no steps[{at}]"));
    };
    let kind = step.get("kind").and_then(Value::as_str).unwrap_or_default();
    if kind != altered.kind {
        return Err(format!(
            "steps[{at}] is a {kind} step, and the alteration is of a {} step",
            altered.kind
        ));
    }
    if !fields_of(kind).is_some_and(|fields| fields.contains(&altered.field.as_str())) {
        return Err(format!("a {kind} step does not say `{}`", altered.field));
    }
    let recorded = step.get(&altered.field).cloned().unwrap_or(Value::Null);
    if recorded == altered.value || same_set(&altered.field, &recorded, &altered.value) {
        return Err(format!(
            "steps[{at}] `{}` is given what the run says: the alteration changes nothing",
            altered.field
        ));
    }
    step[altered.field.as_str()] = altered.value.clone();
    RunTrace::from_json(&document.to_string())
        .map_err(|e| format!("the altered run is no run: {e}"))
}

/// Whether two values of a field are the same configuration in another order:
/// a configuration is a set.
fn same_set(field: &str, a: &Value, b: &Value) -> bool {
    if field != "configuration" {
        return false;
    }
    let as_set = |value: &Value| -> Option<BTreeSet<String>> {
        value
            .as_array()?
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect()
    };
    matches!((as_set(a), as_set(b)), (Some(a), Some(b)) if a == b)
}

/// Where a path the manifest names is: relative to the manifest's directory.
fn beside(dir: &Path, rel: &str) -> PathBuf {
    dir.join(rel)
}

/// What is wrong with the module and the configuration a run names for
/// Apalache: a key the judge does not know, a module with no `.tla`, and a
/// configuration that cannot be read or gives other constants than the run's,
/// so Apalache would search behaviours TLC never judged.
fn symbolic_problems(dir: &Path, decl: &TraceDecl, symbolic: &SymbolicDecl) -> Vec<String> {
    let mut problems = Vec::new();
    let unknown = unknown_keys(&symbolic.other, SYMBOLIC_KEYS);
    if !unknown.is_empty() {
        problems.push(format!(
            "unknown keys {}",
            listed(&unknown.into_iter().collect())
        ));
    }
    if !beside(dir, &format!("{}.tla", symbolic.module)).is_file() {
        problems.push(format!("its module {} has no .tla", symbolic.module));
    }
    match std::fs::read_to_string(beside(dir, &symbolic.config)) {
        Ok(read) => {
            let run = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
            if super::models::constants_config(&read) != super::models::constants_config(&run) {
                problems.push(format!(
                    "{} gives other constants than {}, under which TLC judges the run",
                    symbolic.config, decl.config
                ));
            }
        }
        Err(e) => problems.push(format!("{} cannot be read: {e}", symbolic.config)),
    }
    problems
}

/// What is wrong with the declaration itself, each as one line.
pub fn declared(manifest: &Manifest, dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    if manifest.v != Some(Value::from(1)) {
        let given = manifest
            .v
            .as_ref()
            .map_or("none".to_string(), Value::to_string);
        problems.push(format!(
            "the manifest is of version {given}, and this judge reads version 1 (\"v\": 1)"
        ));
    }
    for key in manifest.other.keys() {
        problems.push(format!(
            "the manifest names {key:?}, which it does not declare: a tool is pinned by the judge (docs/adr/0146, D3)"
        ));
    }
    if manifest.traces.is_empty() {
        problems.push("the manifest declares no run, which judges nothing".to_string());
    }
    problems.extend(super::semantics_problems(dir));
    let mut declared_runs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut run_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for decl in &manifest.traces {
        let name = &decl.trace;
        let unknown = unknown_keys(&decl.other, TRACE_KEYS);
        if !unknown.is_empty() {
            problems.push(format!(
                "{name}: unknown keys {}",
                listed(&unknown.into_iter().collect())
            ));
        }
        let path = beside(dir, name);
        if !declared_runs.insert(path.clone()) {
            problems.push(format!("{name}: declared twice"));
        }
        if let Some(parent) = path.parent() {
            run_dirs.insert(parent.to_path_buf());
        }
        if !beside(dir, &format!("{}.tla", decl.module)).is_file() {
            problems.push(format!("{name}: its model {} has no .tla", decl.module));
        }
        match std::fs::read_to_string(beside(dir, &decl.config)) {
            Ok(config) if constants_section(&config).trim().is_empty() => problems.push(format!(
                "{name}: {} gives the model no constants",
                decl.config
            )),
            Ok(config) => {
                if let Some(outside) = &decl.outside {
                    let module_text = super::outside::module_text(dir, &decl.module);
                    let found = super::outside::problems(
                        outside,
                        &decl.module,
                        module_text.as_deref(),
                        &decl.config,
                        &config,
                    );
                    problems.extend(
                        found
                            .into_iter()
                            .map(|problem| format!("{name}: {problem}")),
                    );
                }
            }
            Err(e) => problems.push(format!("{name}: {} cannot be read: {e}", decl.config)),
        }
        if let Some(symbolic) = &decl.symbolic {
            problems.extend(
                symbolic_problems(dir, decl, symbolic)
                    .into_iter()
                    .map(|problem| format!("{name}: symbolic: {problem}")),
            );
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                problems.push(format!("{name}: cannot be read: {e}"));
                continue;
            }
        };
        let trace = match RunTrace::from_json(&text) {
            Ok(trace) => trace,
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                continue;
            }
        };
        let kinds: BTreeSet<&str> = trace.steps.iter().map(Step::kind).collect();
        let altered_kinds: BTreeSet<&str> = decl
            .altered
            .iter()
            .map(|altered| altered.kind.as_str())
            .collect();
        for kind in kinds.difference(&altered_kinds) {
            problems.push(format!(
                "{name}: no altered run of a {kind} step, so nothing shows the judge refuses a \
                 wrong one (docs/adr/0115, D4)"
            ));
        }
        for altered in &decl.altered {
            let unknown = unknown_keys(&altered.other, ALTERED_KEYS);
            if !unknown.is_empty() {
                problems.push(format!(
                    "{name}: steps[{}] altered: unknown keys {}",
                    altered.step,
                    listed(&unknown.into_iter().collect())
                ));
            }
            if let Err(problem) = altered_run(&text, altered) {
                problems.push(format!("{name}: {problem}"));
            }
        }
    }
    for run_dir in &run_dirs {
        for file in files_with(run_dir, "json") {
            if !declared_runs.contains(&file) {
                problems.push(format!(
                    "{}: a recorded run the manifest does not declare",
                    file.display()
                ));
            }
        }
    }
    problems
}

/// What a run of a checker that judges `trace` as a run of `module` under
/// its configuration `config`, whose text is `config_text`, is given: the
/// module it checks, the modules written beside the sources, and its
/// configuration. The events from outside the manifest states (`outside`)
/// are given the model by a module that extends it (`super::outside`), which
/// the trace module then extends.
fn trace_run(
    module: &str,
    config: &str,
    outside: Option<&[String]>,
    config_text: &str,
    trace: &RunTrace,
) -> (String, Vec<(String, String)>, String) {
    let staged = outside.map(|outside| super::outside::stage(module, config, config_text, outside));
    let (model, config_text) = match &staged {
        Some(staged) => (staged.module.as_str(), staged.config.as_str()),
        None => (module, config_text),
    };
    let carried = format!("{model}Trace");
    let mut extra = vec![(format!("{carried}.tla"), trace_module(model, trace))];
    extra.extend(staged.as_ref().map(|staged| staged.file.clone()));
    let config = trace_config(config_text);
    (carried, extra, config)
}

/// Judge `trace`, a run of `decl`'s model, by TLC.
fn judge_run(
    tools: tlc::Tools<'_>,
    dir: &Path,
    decl: &TraceDecl,
    config_text: &str,
    trace: &RunTrace,
    resources: tlc::Resources,
) -> Result<(Judged, String), FormalError> {
    let (carried, extra, config) = trace_run(
        &decl.module,
        &decl.config,
        decl.outside.as_deref(),
        config_text,
        trace,
    );
    let answer = tlc::run(&tlc::Run {
        tools,
        sources: dir,
        module: &carried,
        config_name: &format!("{carried}.cfg"),
        config_text: &config,
        extra: &extra,
        resources,
        write_graph: true,
    })?;
    Ok((judged(&answer), answer.output))
}

/// Judge `trace` as [`judge_run`] does, and, where the configuration gives
/// the environment that waits and the run is refused, again with events
/// arriving at any moment, to tell the assumption broken from a run the model
/// does not have ([`under_arrival`]).
fn judge_assumed(
    tools: tlc::Tools<'_>,
    dir: &Path,
    decl: &TraceDecl,
    config_text: &str,
    trace: &RunTrace,
    resources: tlc::Resources,
) -> Result<(Judged, String), FormalError> {
    let (verdict, output) = judge_run(tools, dir, decl, config_text, trace, resources)?;
    if !matches!(verdict, Judged::RefusedAt(_)) || !arrives_settled(config_text) {
        return Ok((verdict, output));
    }
    let anytime = arriving_anytime(config_text);
    let (without, _) = judge_run(tools, dir, decl, &anytime, trace, resources)?;
    Ok((under_arrival(verdict, without), output))
}

/// The pinned Apalache and the Java runtime it runs on.
#[derive(Clone, Copy)]
struct Symbolic<'a> {
    tool: &'a Path,
    java_home: &'a Path,
}

/// The steps of the behaviour TLC printed in `tlc_output` when it found the
/// whole run (a violation of [`UNFINISHED`]): one fewer than its states.
fn behaviour_steps(tlc_output: &str) -> Result<usize, String> {
    let behaviour = super::behaviour::read(tlc_output)?;
    Ok(behaviour.states.len().saturating_sub(1))
}

/// What Apalache is asked of `trace`, a run TLC accepted: the trace module
/// over the module the declaration has Apalache read
/// ([`TraceDecl::read_by_apalache`]), whose configuration's text is
/// `config_text`, and the modules beside it, its constants, and a search
/// for a violation of [`UNFINISHED`] over every execution of at most `steps`
/// steps of `TraceNext` from `TraceInit`, as many as TLC's behaviour that is
/// the whole run has. Every behaviour of that length is in the search, TLC's
/// among them, so Apalache must find one (docs/adr/0156, D17).
fn symbolic_run(
    decl: &TraceDecl,
    config_text: &str,
    trace: &RunTrace,
    steps: usize,
) -> (String, Vec<(String, String)>, String, u32) {
    let (module, config) = decl.read_by_apalache();
    let (carried, extra, config) =
        trace_run(module, config, decl.outside.as_deref(), config_text, trace);
    let constants = super::models::constants_config(&config);
    (
        carried,
        extra,
        constants,
        u32::try_from(steps).unwrap_or(u32::MAX),
    )
}

/// Whether Apalache accepts `trace` as TLC did, `tlc_output` what TLC printed
/// when it accepted it, `config_text` the text of the configuration Apalache
/// reads. None where it does; otherwise why not and what was printed of it.
fn apalache_accepts(
    symbolic: Symbolic<'_>,
    dir: &Path,
    decl: &TraceDecl,
    config_text: &str,
    trace: &RunTrace,
    tlc_output: &str,
) -> Result<Option<(String, String)>, FormalError> {
    let steps = match behaviour_steps(tlc_output) {
        Ok(steps) => steps,
        Err(why) => {
            return Ok(Some((
                format!("TLC's behaviour that is the whole run cannot be read: {why}"),
                tlc_output.to_string(),
            )))
        }
    };
    let (module, extra, constants, length) = symbolic_run(decl, config_text, trace, steps);
    let answer = apalache::run(&apalache::Run {
        tool: symbolic.tool,
        java_home: symbolic.java_home,
        sources: dir,
        extra: &extra,
        module: &module,
        constants: &constants,
        init: "TraceInit",
        next: "TraceNext",
        invariants: &[UNFINISHED.to_string()],
        length,
    })?;
    let (read, _) = decl.read_by_apalache();
    Ok(apalache_judged(answer.status, read, steps).map(|why| (why, answer.output)))
}

/// What is wrong with Apalache's answer to a run TLC accepted in `steps`
/// steps of `module`, or None where it accepted it too.
fn apalache_judged(status: i32, module: &str, steps: usize) -> Option<String> {
    match status {
        apalache::VIOLATED => None,
        apalache::HOLDS => Some(format!(
            "TLC accepts the run and Apalache does not: no behaviour of {module} of at most \
             {steps} steps, as many as TLC's, is the whole run"
        )),
        other => Some(format!(
            "TLC accepts the run and Apalache did not judge it (status {other})"
        )),
    }
}

/// What a step of `trace` is, for a line of the report.
fn step_named(trace: &RunTrace, at: usize) -> String {
    match trace.steps.get(at) {
        Some(Step::Internal { event, .. } | Step::External { event, .. }) => {
            format!("steps[{at}] ({} {event})", trace.steps[at].kind())
        }
        Some(step) => format!("steps[{at}] ({})", step.kind()),
        None => format!("steps[{at}]"),
    }
}

/// Check every run `manifest_path` declares, against the models beside it, as
/// it declares them. Each run's line goes to `report` as it is judged. Each
/// run of TLC is given the `resources` the judge was, one run after another.
pub fn check(
    manifest_path: &Path,
    resources: tlc::Resources,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    let text = std::fs::read_to_string(manifest_path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    let manifest = parse(&text).map_err(|problem| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    })?;
    let dir = manifest_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let problems = declared(&manifest, dir);
    if !problems.is_empty() {
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(FormalError::Declaration {
            manifest: shown,
            problems,
        });
    }
    let pins = toolchain::pinned();
    let pin: TlcPin = pins.tlc.clone();
    let jar = toolchain::admitted_tlc(&pin)?;
    // TLC and Apalache run on the pinned Java runtime, never the machine's.
    let java_home = toolchain::admitted_java(&pins.java)?;
    let java = toolchain::java_program(&java_home);
    // A model beside the traces that extends Apalache is read with the pinned
    // Apalache's module, as the models judge reads it.
    let library = if super::models::modules_extend_apalache(dir) {
        Some(toolchain::admitted_apalache_modules(&pins.apalache)?)
    } else {
        None
    };
    // Every run TLC accepts is asked of Apalache too, at the same length.
    let apalache_tool = toolchain::admitted_apalache(&pins.apalache)?;
    let symbolic = Symbolic {
        tool: &apalache_tool,
        java_home: &java_home,
    };
    let tools = tlc::Tools {
        java: &java,
        jar: &jar,
        library: library.as_deref(),
    };
    let mut failures = Vec::new();
    let mut judged_runs = 0usize;
    for decl in &manifest.traces {
        let name = &decl.trace;
        let trace_text = std::fs::read_to_string(beside(dir, name)).unwrap_or_default();
        let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
        let trace = RunTrace::from_json(&trace_text).map_err(|e| FormalError::Declaration {
            manifest: shown.clone(),
            problems: vec![format!("{name}: {e}")],
        })?;
        judged_runs += 1;
        let (verdict, output) = judge_assumed(tools, dir, decl, &config_text, &trace, resources)?;
        let mut shown_output = output.clone();
        let wrong = match verdict {
            Judged::Accepted => {
                let (_, read_config) = decl.read_by_apalache();
                let symbolic_text =
                    std::fs::read_to_string(beside(dir, read_config)).unwrap_or_default();
                let refused =
                    apalache_accepts(symbolic, dir, decl, &symbolic_text, &trace, &output)?;
                refused.map(|(why, printed)| {
                    shown_output = printed;
                    why
                })
            }
            Judged::RefusedAt(at) => Some(format!(
                "the run of the lane {} is no behaviour of {}: no step of the model explains {}",
                trace.lane,
                decl.module,
                step_named(&trace, at)
            )),
            Judged::ArrivalUnsettled(at) => Some(format!(
                "the run of the lane {} breaks the assumption {ARRIVAL_SETTLED} of {}: an \
                 event came from outside, or a delayed send came due, while the machine was \
                 not settled, before {}, so the run is judged no further",
                trace.lane,
                decl.module,
                step_named(&trace, at)
            )),
            Judged::NoVerdict(why) => Some(why),
        };
        match wrong {
            None => (report.out)(&format!(
                "ok   {name}: a behaviour of {} ({} steps), to TLC and to Apalache",
                decl.module,
                trace.steps.len()
            )),
            Some(why) => {
                (report.out)(&format!("FAIL {name}: {why}"));
                (report.detail)(&tlc::reported(&shown_output, 25));
                failures.push(format!("{name}: {why}"));
            }
        }
        for altered in &decl.altered {
            judged_runs += 1;
            let shown_alteration = format!(
                "{name} with steps[{}] `{}` altered",
                altered.step, altered.field
            );
            let altered_trace =
                altered_run(&trace_text, altered).map_err(|problem| FormalError::Declaration {
                    manifest: shown.clone(),
                    problems: vec![format!("{name}: {problem}")],
                })?;
            let (verdict, output) =
                judge_assumed(tools, dir, decl, &config_text, &altered_trace, resources)?;
            let wrong = match verdict {
                Judged::RefusedAt(at) if at == altered.step => None,
                Judged::RefusedAt(at) => Some(format!(
                    "refused at {} and not where it was altered: the altered step is explained, \
                     so the step says less than the judge needs (docs/adr/0115, D4)",
                    step_named(&altered_trace, at)
                )),
                Judged::ArrivalUnsettled(at) => Some(format!(
                    "refused at {} for an event that came while the machine was not settled, \
                     and not for the alteration",
                    step_named(&altered_trace, at)
                )),
                Judged::Accepted => Some(
                    "accepted: the judge takes a run the recorded one is not as a behaviour of \
                     the model"
                        .to_string(),
                ),
                Judged::NoVerdict(why) => Some(why),
            };
            match wrong {
                None => (report.out)(&format!("ok   {shown_alteration}: refused there")),
                Some(why) => {
                    (report.out)(&format!("FAIL {shown_alteration}: {why}"));
                    (report.detail)(&tlc::reported(&output, 25));
                    failures.push(format!("{shown_alteration}: {why}"));
                }
            }
        }
    }
    if !failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown,
            runs: judged_runs,
            failures,
        });
    }
    (report.out)("every run is a behaviour of its model, and every altered run is refused");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const RUN: &str = r#"{
  "version": 1,
  "lane": "rust",
  "steps": [
    {"kind": "start", "entered": ["s0", "s01"], "configuration": ["s0", "s01"]},
    {"kind": "internal", "event": "go.on", "fired": [{"source": "s0", "index": 1}], "exited": ["s01", "s0"], "entered": ["pass"], "configuration": ["pass"]},
    {"kind": "stop", "exited": ["pass"], "outcome": "pass"}
  ]
}
"#;

    const CONFIG: &str = "SPECIFICATION Spec\nCONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 0\nINVARIANTS\n    LegalConfiguration\nPROPERTIES\n    Refines\nCHECK_DEADLOCK FALSE\n";

    /// The declaration's checks, judged here with no TLC.
    struct Fixture {
        dir: crate::formal::WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: crate::formal::WorkDir::new("test-traces").expect("a working directory"),
            };
            fixture.put("M.tla", "");
            fixture.put("M.cfg", CONFIG);
            std::fs::create_dir_all(fixture.dir.path().join("traces")).expect("a directory");
            fixture.put("traces/M.rust.json", RUN);
            fixture
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.dir.path().join(name), text).expect("written");
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "traces": [{
                "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
                "altered": [
                    {"step": 0, "kind": "start", "field": "entered", "value": ["s01", "s0"]},
                    {"step": 1, "kind": "internal", "field": "event", "value": "go"},
                    {"step": 2, "kind": "stop", "field": "outcome", "value": null},
                ],
            }]})
        }

        fn declared(&self, manifest: &Value) -> Vec<String> {
            declared(
                &serde_json::from_value(manifest.clone()).expect("a manifest"),
                self.dir.path(),
            )
        }
    }

    fn one_problem(problems: &[String], phrase: &str) {
        assert!(
            problems.len() == 1 && problems[0].contains(phrase),
            "expected one problem saying {phrase:?}, got {problems:?}"
        );
    }

    #[test]
    fn a_complete_declaration_has_no_problem() {
        let fixture = Fixture::new();
        assert_eq!(fixture.declared(&fixture.manifest()), Vec::<String>::new());
    }

    #[test]
    fn every_kind_a_run_holds_has_an_altered_run() {
        let fixture = Fixture::new();
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"]
            .as_array_mut()
            .expect("a list")
            .remove(1);
        one_problem(
            &fixture.declared(&manifest),
            "no altered run of a internal step",
        );
    }

    #[test]
    fn an_alteration_names_a_step_of_its_kind_and_a_field_of_that_kind() {
        let fixture = Fixture::new();
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][1]["kind"] = json!("eventless");
        let problems = fixture.declared(&manifest);
        assert!(
            problems.iter().any(|p| p.contains(
                "steps[1] is a internal step, and the alteration is of a eventless step"
            )),
            "{problems:?}"
        );
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][0]["field"] = json!("event");
        one_problem(
            &fixture.declared(&manifest),
            "a start step does not say `event`",
        );
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][0]["step"] = json!(9);
        let problems = fixture.declared(&manifest);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("the run has no steps[9]")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_alteration_that_changes_nothing_is_refused() {
        let fixture = Fixture::new();
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][1]["value"] = json!("go.on");
        one_problem(
            &fixture.declared(&manifest),
            "the alteration changes nothing",
        );
        // A configuration is a set: the same states in another order are the
        // same configuration.
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][1] =
            json!({"step": 0, "kind": "start", "field": "configuration", "value": ["s01", "s0"]});
        let problems = fixture.declared(&manifest);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("the alteration changes nothing")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_alteration_that_leaves_no_run_is_refused() {
        let fixture = Fixture::new();
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["altered"][1]["value"] = json!("a..b");
        one_problem(&fixture.declared(&manifest), "the altered run is no run");
    }

    /// The judge supplies the semantics, so a manifest's directory needs no
    /// copy and a copy there must be the judge's. Turns red if a copy that
    /// differs passes the declaration.
    #[test]
    fn a_copy_of_the_semantics_beside_the_manifest_is_the_judges() {
        let fixture = Fixture::new();
        for (module, text) in crate::formal::document_model::SEMANTICS_MODULES {
            fixture.put(&format!("{module}.tla"), text);
        }
        assert_eq!(fixture.declared(&fixture.manifest()), Vec::<String>::new());
        fixture.put("AppendixD.tla", "---- MODULE AppendixD ----\n====\n");
        one_problem(
            &fixture.declared(&fixture.manifest()),
            "AppendixD.tla is not the semantics this judge carries",
        );
    }

    /// A generated model's written transitions, for the events a manifest
    /// states may come from outside.
    const GENERATED: &str = "---- MODULE M ----\nEXTENDS DocumentTables, Effects\n\nDocTransitions == <<\n    Transition(\"s0\", {<<\"go\", \"on\">>}, NoCond, <<\"pass\">>, NoContent),\n    Initial(Root, <<\"s0\">>, NoContent)\n>>\n\nDocEventTags == {\"Ev_\", \"Ev_go_2eon\"}\n====\n";

    /// Turns red if `outside` is not read, a name the model does not know or
    /// a configuration that gives Outside too passes, or a known name is
    /// refused.
    #[test]
    fn the_events_from_outside_are_ones_the_model_knows() {
        let fixture = Fixture::new();
        fixture.put("M.tla", GENERATED);
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["outside"] = json!(["go.on"]);
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
        manifest["traces"][0]["outside"] = json!(["stop"]);
        one_problem(
            &fixture.declared(&manifest),
            "traces/M.rust.json: the event \"stop\" from outside is no event M knows",
        );
        manifest["traces"][0]["outside"] = json!(["go.on"]);
        fixture.put(
            "M.cfg",
            &CONFIG.replace(
                "    MaxOutside = 0\n",
                "    MaxOutside = 0\n    Outside = {}\n",
            ),
        );
        one_problem(
            &fixture.declared(&manifest),
            "M.cfg gives Outside, and the manifest states `outside` too",
        );
    }

    /// Turns red if a run whose manifest states `outside` is checked over the
    /// model itself, or its configuration loses the substitution of
    /// `Outside`; or if a run that states none is given anything new.
    #[test]
    fn a_run_with_events_from_outside_is_checked_over_the_module_that_states_them() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let mut decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
            "outside": ["go.on"], "altered": [],
        }))
        .expect("a declaration");
        let (carried, extra, config) = trace_run(
            &decl.module,
            &decl.config,
            decl.outside.as_deref(),
            CONFIG,
            &trace,
        );
        assert_eq!(carried, "M_OutsideTrace");
        let names: Vec<&str> = extra.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["M_OutsideTrace.tla", "M_Outside.tla"]);
        assert!(
            extra[0].1.contains("\nEXTENDS M_Outside\n"),
            "{}",
            extra[0].1
        );
        assert!(
            extra[1]
                .1
                .contains("OutsideEvents == {Variant(\"Ev_go_2eon\", UNIT)}"),
            "{}",
            extra[1].1
        );
        assert!(
            config.starts_with("CONSTANTS\n    Outside <- OutsideEvents\n"),
            "{config}"
        );
        decl.outside = None;
        let (carried, extra, config) = trace_run(
            &decl.module,
            &decl.config,
            decl.outside.as_deref(),
            CONFIG,
            &trace,
        );
        assert_eq!(carried, "MTrace");
        assert_eq!(extra.len(), 1);
        assert_eq!(config, trace_config(CONFIG));
    }

    #[test]
    fn every_recorded_run_beside_a_declared_one_is_declared() {
        let fixture = Fixture::new();
        fixture.put("traces/Other.rust.json", RUN);
        one_problem(
            &fixture.declared(&fixture.manifest()),
            "a recorded run the manifest does not declare",
        );
    }

    #[test]
    fn the_manifest_is_of_version_1_names_nothing_else_and_a_model_that_is_there() {
        let fixture = Fixture::new();
        let mut manifest = fixture.manifest();
        manifest["v"] = json!(2);
        one_problem(&fixture.declared(&manifest), "this judge reads version 1");
        let mut manifest = fixture.manifest();
        manifest["tlc"] = json!("1.8.0");
        one_problem(
            &fixture.declared(&manifest),
            "a tool is pinned by the judge",
        );
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["note"] = json!("x");
        one_problem(&fixture.declared(&manifest), "unknown keys ['note']");
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["module"] = json!("Missing");
        one_problem(
            &fixture.declared(&manifest),
            "its model Missing has no .tla",
        );
        fixture.put("M.cfg", "SPECIFICATION Spec\n");
        one_problem(
            &fixture.declared(&fixture.manifest()),
            "gives the model no constants",
        );
        let empty = json!({"v": 1, "traces": []});
        one_problem(&fixture.declared(&empty), "declares no run");
    }

    #[test]
    fn a_trace_module_holds_each_step_as_appendix_d_holds_its_values() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let module = trace_module("M", &trace);
        assert!(module.starts_with("---- MODULE MTrace ----"), "{module}");
        assert!(module.contains("EXTENDS M\n"));
        assert!(module.contains(
            r#"[kind |-> "start", event |-> DocNoEvent, fired |-> <<>>, exited |-> <<>>, entered |-> << "s0", "s01" >>, configuration |-> {"s0", "s01"}, outcome |-> None]"#
        ), "{module}");
        assert!(module.contains(
            r#"[kind |-> "internal", event |-> Variant("Ev_go_2eon", UNIT), fired |-> << << "s0", 1 >> >>, exited |-> << "s01", "s0" >>, entered |-> << "pass" >>, configuration |-> {"pass"}, outcome |-> None]"#
        ), "{module}");
        assert!(module.contains(
            r#"[kind |-> "stop", event |-> DocNoEvent, fired |-> <<>>, exited |-> << "pass" >>, entered |-> <<>>, configuration |-> {}, outcome |-> "pass"]"#
        ), "{module}");
        assert!(module.contains(&format!("{UNFINISHED} == traceCursor <= Len(TraceSteps)")));
        assert!(module.trim_end().ends_with("===="));
        // Apalache reads the module as TLC does: no recursion, the cursor typed.
        assert!(!module.contains("RECURSIVE"), "{module}");
        assert!(
            module.contains("    IN ApaFoldSeqLeft(Row, <<>>, fs)\n"),
            "{module}"
        );
        assert!(
            module.contains(&format!("\\* @type: Seq({STEP_TYPE});\nTraceSteps == <<\n")),
            "{module}"
        );
        assert!(
            module.contains("VARIABLE\n    \\* @type: Int;\n    traceCursor\n"),
            "{module}"
        );
        // A step's record is a row, as type system 1.2 reads a record.
        assert!(
            STEP_TYPE.starts_with("{kind: Str, ") && !STEP_TYPE.contains('['),
            "{STEP_TYPE}"
        );
    }

    /// A step names its event by the name it was taken under, which the run
    /// trace format defines the field as (`_event.name`), however short the
    /// descriptor that selected it. The trace module holds that name whole and
    /// equal to the model's `currentEvent`, the event the model took, and leaves
    /// the matching of descriptors to AppendixD's `NameMatch`: no step's name
    /// is compared with a descriptor. Turns red if the name is cut to a prefix
    /// or the step is held to the transitions' descriptors.
    #[test]
    fn a_step_names_its_event_whole_and_is_held_to_the_event_taken() {
        let run = RunTrace::from_json(
            r#"{"version": 1, "lane": "c11", "steps": [
                {"kind": "start", "entered": ["s1"], "configuration": ["s1"]},
                {"kind": "internal", "event": "request.new", "fired": [{"source": "s1", "index": 0}], "exited": ["s1"], "entered": ["s2"], "configuration": ["s2"]},
                {"kind": "stop", "exited": ["s2"], "outcome": null}
            ]}"#,
        )
        .expect("a run");
        let module = trace_module("M", &run);
        assert!(
            module
                .contains(r#"[kind |-> "internal", event |-> Variant("Ev_request_2enew", UNIT),"#),
            "{module}"
        );
        assert!(
            module.contains("       /\\ currentEvent' = s.event\n"),
            "{module}"
        );
        assert!(!module.contains("NameMatch"), "{module}");
    }

    /// The run trace format states no call of the host
    /// (docs/adr/0156, D17), so each step is held to what `told` says
    /// of its exits, rows and entries, and never to `told` whole, whose calls
    /// a run that states none would contradict. Turns red if a step compares
    /// `told` whole again.
    #[test]
    fn a_step_is_not_held_to_the_calls_a_run_does_not_state() {
        let module = trace_module("M", &RunTrace::from_json(RUN).expect("a run"));
        assert_eq!(
            module
                .matches("       /\\ TraceSaid(told') = TraceTold(s)\n")
                .count(),
            3,
            "{module}"
        );
        assert!(!module.contains("/\\ told' = TraceTold(s)"), "{module}");
        assert!(
            module.contains(
                "TraceSaid(t) == [exited |-> t.exited, fired |-> t.fired, entered |-> t.entered]"
            ),
            "{module}"
        );
    }

    #[test]
    fn a_trace_is_judged_under_the_constants_of_its_model_alone() {
        assert_eq!(
            trace_config(CONFIG),
            "CONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 0\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    TraceUnfinished\n    NoOverflow\nCHECK_DEADLOCK FALSE\n"
        );
    }

    /// TLC's behaviour that is the whole run, as TLC prints a violation of
    /// `TraceUnfinished`: its start and two steps.
    const ACCEPTED: &str = "Error: Invariant TraceUnfinished is violated.\n\
        Error: The behavior up to this point is:\n\
        State 1: <Initial predicate>\n\
        /\\ traceCursor = 1\n\
        \n\
        State 2: <TraceNext line 60, col 5 to line 62, col 40 of module MTrace>\n\
        /\\ traceCursor = 2\n\
        \n\
        State 3: <TraceNext line 60, col 5 to line 62, col 40 of module MTrace>\n\
        /\\ traceCursor = 3\n\
        \n\
        4 states generated, 3 distinct states found, 0 states left on queue.\n";

    /// Apalache is asked of a run TLC accepted for as many steps as TLC's
    /// behaviour has, from the trace module's start and step, with the
    /// constants of the run's configuration alone, over the symbolic module
    /// where the declaration names one. Turns red if the length is not TLC's,
    /// or the search starts or steps elsewhere, or reads the configuration's
    /// other sections, or reads the run's module where a symbolic one is
    /// named.
    #[test]
    fn apalache_searches_as_far_as_the_behaviour_tlc_found() {
        assert_eq!(behaviour_steps(ACCEPTED), Ok(2));
        assert!(behaviour_steps("Model checking completed. No error has been found.").is_err());
        let trace = RunTrace::from_json(RUN).expect("a run");
        let decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        let (module, extra, constants, length) = symbolic_run(&decl, CONFIG, &trace, 2);
        assert_eq!(module, "MTrace");
        assert_eq!(extra.len(), 1);
        assert_eq!(length, 2);
        assert_eq!(constants, "CONSTANTS\nRoot = \"scxml\"\nMaxOutside = 0\n");
        let over: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
            "symbolic": {"module": "MFlat", "config": "MFlat.cfg"}, "altered": [],
        }))
        .expect("a declaration");
        let (module, extra, _, _) = symbolic_run(&over, CONFIG, &trace, 2);
        assert_eq!(module, "MFlatTrace");
        assert_eq!(extra.len(), 1);
        assert!(extra[0].1.contains("EXTENDS MFlat\n"), "{}", extra[0].1);
    }

    /// A run may name the module and the configuration Apalache reads it over
    /// (docs/adr/0156, D17), as a models manifest's symbolic run does. Turns
    /// red if a whole pair is refused, or one is taken whose module has no
    /// `.tla`, whose configuration gives other constants than the run's, or
    /// that has a key the judge does not know.
    #[test]
    fn a_symbolic_module_is_read_at_the_runs_constants() {
        let fixture = Fixture::new();
        fixture.put("MFlat.tla", "");
        fixture.put(
            "MFlat.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 0\nINVARIANTS\n    LegalConfiguration\n",
        );
        fixture.put(
            "MOther.cfg",
            "CONSTANTS\n    Root = \"other\"\n    MaxOutside = 0\n",
        );
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["symbolic"] = json!({"module": "MFlat", "config": "MFlat.cfg"});
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
        let mut missing = manifest.clone();
        missing["traces"][0]["symbolic"]["module"] = json!("MNone");
        one_problem(
            &fixture.declared(&missing),
            "symbolic: its module MNone has no .tla",
        );
        let mut other = manifest.clone();
        other["traces"][0]["symbolic"]["config"] = json!("MOther.cfg");
        one_problem(
            &fixture.declared(&other),
            "symbolic: MOther.cfg gives other constants than M.cfg",
        );
        let mut unknown = manifest;
        unknown["traces"][0]["symbolic"]["note"] = json!("x");
        one_problem(
            &fixture.declared(&unknown),
            "symbolic: unknown keys ['note']",
        );
    }

    /// Apalache's type system infers no record row of an operator's parameter
    /// it reads fields of, so each operator of the trace module that takes a
    /// record names its type: a step, and what a step of the model tells.
    /// Turns red if `TraceTold` or `TraceSaid` loses its annotation, or
    /// `told`'s row loses the calls the model tells.
    #[test]
    fn every_operator_of_a_trace_module_that_takes_a_record_is_typed() {
        let module = trace_module("M", &RunTrace::from_json(RUN).expect("a run"));
        for typed in [
            format!("\\* @type: {STEP_TYPE} => {SAID_TYPE};\nTraceTold(s) =="),
            format!("\\* @type: {TOLD_TYPE} => {SAID_TYPE};\nTraceSaid(t) =="),
        ] {
            assert!(module.contains(&typed), "{typed}\n{module}");
        }
        assert!(TOLD_TYPE.ends_with("called: Seq($call)}"), "{TOLD_TYPE}");
    }

    /// Turns red if Apalache's finding no behaviour that is the whole run, or
    /// a run it did not judge, passes as its accepting the run.
    #[test]
    fn apalache_accepts_a_run_only_by_finding_it() {
        assert_eq!(apalache_judged(apalache::VIOLATED, "M", 2), None);
        let refused = apalache_judged(apalache::HOLDS, "M", 2).expect("refused");
        assert!(refused.contains("Apalache does not"), "{refused}");
        assert!(refused.contains("at most 2 steps"), "{refused}");
        let unjudged = apalache_judged(120, "M", 2).expect("no verdict");
        assert!(unjudged.contains("status 120"), "{unjudged}");
    }

    #[test]
    fn a_name_is_a_tla_string() {
        assert_eq!(tla_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    fn answer(status: i32, output: &str, graph: Option<&str>) -> tlc::Answer {
        tlc::Answer {
            status,
            output: output.to_string(),
            graph: graph.map(str::to_string),
        }
    }

    #[test]
    fn tlcs_answer_is_read_as_a_verdict_on_the_run() {
        assert_eq!(
            judged(&answer(
                tlc::SAFETY,
                "Error: Invariant TraceUnfinished is violated.",
                None
            )),
            Judged::Accepted
        );
        assert!(matches!(
            judged(&answer(
                tlc::SAFETY,
                "Error: Invariant LegalConfiguration is violated.",
                None
            )),
            Judged::NoVerdict(_)
        ));
        match judged(&answer(
            tlc::SAFETY,
            "Error: Invariant NoOverflow is violated.",
            None,
        )) {
            Judged::NoVerdict(why) => {
                assert!(why.contains("more events than the capacity"), "{why}")
            }
            other => panic!("a queue passed judges nothing of the run, not {other:?}"),
        }
        let graph = "strict digraph DiskGraph {\n1 [label=\"/\\\\ traceCursor = 1\"]\n2 [label=\"/\\\\ traceCursor = 3\"]\n3 [label=\"/\\\\ traceCursor = 2\"]\n}";
        assert_eq!(first_unexplained(graph), Some(2));
        assert_eq!(
            judged(&answer(tlc::HOLDS, "", Some(graph))),
            Judged::RefusedAt(2)
        );
        assert!(matches!(
            judged(&answer(tlc::HOLDS, "", None)),
            Judged::NoVerdict(_)
        ));
        assert!(matches!(
            judged(&answer(255, "", None)),
            Judged::NoVerdict(_)
        ));
    }

    #[test]
    fn an_altered_run_reads_with_the_one_field_changed() {
        let altered: Altered = serde_json::from_value(
            json!({"step": 1, "kind": "internal", "field": "fired", "value": [{"source": "s0", "index": 0}]}),
        )
        .expect("an alteration");
        let run = altered_run(RUN, &altered).expect("an altered run");
        let recorded = RunTrace::from_json(RUN).expect("a run");
        assert_eq!(run.steps[0], recorded.steps[0]);
        assert_eq!(run.steps[2], recorded.steps[2]);
        let Step::Internal { microstep, .. } = &run.steps[1] else {
            panic!("the altered step keeps its kind");
        };
        assert_eq!(
            microstep.fired,
            vec![Fired {
                source: "s0".to_string(),
                index: 0
            }]
        );
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../schemas/sce-formal-traces.v1.schema.json"
        ))
        .expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(TRACES_SCHEMA_STATUS)
        );
    }

    /// docs/adr/0115, D15: a configuration of the environment that waits is
    /// known by its constant, and the same run is judged again with arrivals at
    /// any moment. Turns red if ArriveSettled is read from another section or
    /// value, if taking it away moves anything else, or if a refusal the
    /// arrivals explain is told as the run's, or one they do not as the
    /// assumption's.
    #[test]
    fn a_run_refused_only_for_an_unsettled_arrival_breaks_the_assumption() {
        let waiting = "SPECIFICATION Spec\nCONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 0\n    ArriveSettled = TRUE\n    RunToCompletion = TRUE\nINVARIANTS\n    LegalConfiguration\n";
        assert!(arrives_settled(waiting));
        let anytime = arriving_anytime(waiting);
        assert!(!arrives_settled(&anytime));
        assert_eq!(
            anytime,
            waiting.replace("ArriveSettled = TRUE", "ArriveSettled = FALSE")
        );
        assert!(!arrives_settled(CONFIG));
        assert!(!arrives_settled(
            "CONSTANTS\n    ArriveSettled = FALSE\nINVARIANTS\n    ArriveSettled\n"
        ));
        assert_eq!(
            under_arrival(Judged::RefusedAt(2), Judged::Accepted),
            Judged::ArrivalUnsettled(2)
        );
        assert_eq!(
            under_arrival(Judged::RefusedAt(2), Judged::RefusedAt(4)),
            Judged::ArrivalUnsettled(2)
        );
        assert_eq!(
            under_arrival(Judged::RefusedAt(2), Judged::RefusedAt(2)),
            Judged::RefusedAt(2)
        );
        assert_eq!(
            under_arrival(Judged::RefusedAt(2), Judged::NoVerdict("75".to_string())),
            Judged::RefusedAt(2)
        );
        assert_eq!(
            under_arrival(Judged::Accepted, Judged::Accepted),
            Judged::Accepted
        );
    }
}
