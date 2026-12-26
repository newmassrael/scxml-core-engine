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
//! A step says the data the model holds too (docs/adr/0156, D17): the
//! datamodel after it, the data of the event it took and the calls of the
//! host it made, each value in the saved form every lane writes. The judge
//! writes each as the model's value of the type the model gives it (the
//! aliases `$data`, `$event` and `$call` of its flat module), and the trace
//! module holds `datamodel`, `currentEvent` and `told.called` to them, so a
//! lane whose data are not the model's is refused at the step they part. A
//! model that tells its sends out of the session among its calls
//! (docs/adr/0214, D11) is held by the calls of the host among them, which
//! are all a run says; an observed run sees those sends, and each is held to
//! the next output of the step that told it, by the event it carries. A
//! value of no type the model gives refuses the run at its step with no
//! checker. A run of a document whose lanes write no saved form of its
//! variables says no datamodel, and the model says so (`DocDataSaved`); a run
//! that says one there, or none of a `sce-static` document, is no run the
//! judge reads.
//!
//! The judge, not the manifest, chooses the checker. A run that holds an
//! integer TLC cannot hold, past a signed 32-bit integer, is read by Apalache
//! alone, the cut withheld (`CutToTLC` FALSE): it is accepted where a
//! behaviour of at most as many steps as the run and the environment's steps
//! it can need is the whole run, and refused at the first step no such
//! behaviour reaches past, which a search over the place of the cursor finds.
//!
//! A run TLC accepts is asked of Apalache too (docs/adr/0156, D17), as a
//! violation witness is validated (Beyer, Dangl, Dietsch, Heizmann and
//! Stahlbauer, FSE 2015): Apalache is given the behaviour TLC printed, every
//! variable at every state, in a module that holds the trace module to those
//! states ([`super::witness`]), and decides that each of its steps is a step
//! of `TraceNext` and that it is the whole run. It chooses no state of its
//! own: a search of its own must construct each part of every state the run
//! does not say, and grows exponentially with the steps, where a validation
//! evaluates the step relation at given states. Apalache refusing the
//! behaviour, or the behaviour being no witness of the module it reads, is the
//! two tools disagreeing, never the run accepted. Where the manifest names a
//! run's `symbolic` module and configuration, as a models manifest's symbolic
//! run does, Apalache reads the trace module over that module in place of the
//! run's: a document's flat module, which the document's module extends with
//! no variable of its own, at the same constants, so each state TLC printed is
//! a state of the module Apalache reads.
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
//! A run seen from outside (docs/adr/0190) is judged the same way. An observed
//! run ([`crate::observed_run`]) states what was seen at the chart's boundary:
//! the events it received, the calls of its host it made, and the events it
//! sent out. The trace module of an observed run moves its cursor only on what
//! can be seen: a step of the interpreter is hidden but for its calls, which are
//! shown one at a time before anything else happens, each the observation at the
//! cursor; an event from outside is the receive at the cursor; a delayed send
//! coming due is hidden. TLC chooses the hidden steps, and the model's finite
//! state space bounds them (D3). Under a configuration that gives the model a
//! clock (`DelayUnit`), an observation that states a time is taken only at the
//! tick its time falls in (D6). An observed run may instead be declared to be
//! no behaviour of its model, refused at the observation it names.
//!
//! The paths of a manifest are read relative to its directory, which holds the
//! models it names (as a models manifest's do), and every file of the directory
//! of a declared run is declared, so a run dropped from the manifest is seen.
//!
//! Every lane records the same run of a document, and each lane's run is a
//! declaration of its own, so a judgement asks the same runs of its checkers
//! once for each lane. Each run of TLC or of Apalache is made once in a
//! judgement for everything that decides its answer (`Answers`), which the
//! lane is not, and each run's line goes to the report's `detail` as soon as
//! it is judged, with the time each run of a checker took or that an identical
//! run answered it, so a judgement cut off shows how far it came.
//!
//! The steps of a door's tables of host handles a run says (its `handles`,
//! docs/adr/0111, D3) are judged the same way against the model of the door,
//! `docs/formal/HostHandle.tla`, and not a document's ([`door`]): a run the
//! manifest's `doors` declares names which of its tables is the model's
//! sessions and which its subscribers, each step is the action of the model its
//! op names, and TLC alone judges the trace module, each of its states held to
//! the invariants of the configuration the declaration names. A door's run may
//! be declared to be no behaviour of the model, refused at the step it names:
//! a run whose host dropped a handle without its end, under the assumption
//! `HostEndsExplicitly`. The steps of a machine's link tables a run says
//! among its `handles` (docs/adr/0111, D1) are judged so against the model of
//! the link, `docs/formal/LinkChannel.tla` ([`link`]): a run the manifest's
//! `links` declares names the tables whose steps the model takes, and the
//! judge numbers the model's dials and instances in the order the run makes
//! them.
//!
//! A run of code that is no document's (docs/adr/0211, D9) is judged the same
//! way against a model a person wrote ([`events`]): a run the manifest's
//! `events` declares is a file of the events a recorder kept
//! ([`super::event_run`]), and the repository's map module, which extends the
//! model, says what step of the model each event is. The judge writes the
//! trace module over the map, holds every step to the model's next-state
//! relation, and TLC alone judges it.
//!
//! In shards (ADR 0120, D3), `--shard k/N` judges the k-th of N parts of the
//! runs ([`shard_runs`]), and every part checks the manifest whole first. A
//! unit of the parts is every run, recorded, observed, of a door, of a link
//! table or of events, of one model under one of its configurations: every
//! lane's run of a document is in one part, so the checkers' runs they ask
//! alike are made once there, as in a judgement whole.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::apalache;
use super::document_flat::NO_OVERFLOW;
use super::document_model::{self, CUT_TO_TLC, DATA_SAVED, DOCUMENT_PREFIX};
use super::models::{constants_of, files_with, listed, unknown_keys, Report, UnitName};
use super::observed;
use super::properties::ARRIVAL_SETTLED;
use super::shards;
use super::snowcat::{self, Snowcat};
use super::tlc;
use super::toolchain;
use super::witness;
use super::FormalError;
use crate::observed_run::{Observed, ObservedRun};
use crate::run_trace::{fields_of, Fired, Microstep, RunTrace, Said, Step};

pub mod cursor;
pub mod door;
pub mod events;
pub mod link;

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-traces.v1.schema.json` repeats.
pub const TRACES_SCHEMA_STATUS: &str = "pre-release";

const TRACE_KEYS: &[&str] = &[
    "trace",
    "module",
    "config",
    "outside",
    "arrival",
    "symbolic",
    "altered",
    "without",
    "refused_at",
    // The obligations an accepted run discharges, read by
    // `super::discharges`, as the other kinds of run name them.
    "discharges",
];
const SYMBOLIC_KEYS: &[&str] = &["module", "config"];
const ALTERED_KEYS: &[&str] = &["step", "kind", "field", "value"];
const OBSERVED_KEYS: &[&str] = &[
    "trace",
    "module",
    "config",
    "outside",
    "symbolic",
    "altered",
    "refused_at",
    "discharges",
];
const ALTERED_OBSERVATION_KEYS: &[&str] = &["observation", "kind", "field", "value"];

/// The one value a recorded run's `arrival` takes: its host gave each event
/// from outside to a settled machine (docs/adr/0115, D8 and D15).
pub const ARRIVED_SETTLED: &str = "settled";

/// The invariant of a trace module that its run has not been consumed whole.
pub const UNFINISHED: &str = "TraceUnfinished";

/// The invariant of a trace module that its cursor has not passed the place
/// `TraceStop` names: violated by a behaviour that explains every step
/// before it, which the search of a run Apalache alone reads asks for.
pub const WITHIN: &str = "TraceWithin";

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
    /// The runs seen from outside (docs/adr/0190).
    #[serde(default)]
    pub observed: Vec<ObservedDecl>,
    /// The runs of a door's tables of host handles (docs/adr/0111, D3).
    #[serde(default)]
    pub doors: Vec<door::DoorDecl>,
    /// The runs of a machine's link tables (docs/adr/0111, D1).
    #[serde(default)]
    pub links: Vec<link::LinkDecl>,
    /// The runs of code that is no document's, as the events a recorder kept,
    /// each read by a map module as a behaviour of a model a person wrote
    /// (docs/adr/0211, D9).
    #[serde(default)]
    pub events: Vec<events::EventsDecl>,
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
    /// How the run's host gave it each event from outside, a fact of the run
    /// (docs/adr/0115, D8 and D15): [`ARRIVED_SETTLED`] where each was given
    /// to a settled machine, as a lane's driver of a scenario gives it, and the
    /// judge gives the model `ArriveSettled` TRUE in every configuration it
    /// judges the run under; absent, as the configuration gives it.
    #[serde(default)]
    pub arrival: Option<String>,
    /// The module and the configuration Apalache reads the run over in place
    /// of `module` and `config`; Apalache reads those where none is named.
    #[serde(default)]
    pub symbolic: Option<SymbolicDecl>,
    #[serde(default)]
    pub altered: Vec<Altered>,
    /// The part of the model, a constant, that `config` takes out, for a run
    /// declared to be refused without it (docs/adr/0156, D17): the same run is
    /// declared holding under a configuration that keeps the part in and
    /// differs in nothing else, so the refusal shows what the part does.
    #[serde(default)]
    pub without: Option<String>,
    /// The place in the run's `steps`, from 0, of the step no behaviour of
    /// the model without the part `without` explains.
    #[serde(default)]
    pub refused_at: Option<usize>,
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
    /// The run `trace` as the checkers are given it, its trace module written
    /// by `written` over the module it extends.
    fn judging<'a>(&'a self, trace: &RunTrace, written: &'a dyn Fn(&str) -> String) -> Judging<'a> {
        Judging {
            module: &self.module,
            config: &self.config,
            outside: self.outside.as_deref(),
            symbolic: self.symbolic.as_ref(),
            max_outside: self.arrivals(trace),
            settled: self.arrived_settled(),
            suffix: "Trace",
            written,
        }
    }

    /// Whether the run's host gave each event from outside to a settled
    /// machine ([`TraceDecl::arrival`]).
    fn arrived_settled(&self) -> bool {
        self.arrival.as_deref() == Some(ARRIVED_SETTLED)
    }

    /// The most events that come from outside the run `trace`, which the
    /// judge gives the model as `MaxOutside` where the declaration states
    /// events from outside, as it gives an observed run its receives
    /// (docs/adr/0190, D2): one for each of the run's external steps, each an
    /// event that arrived or a delayed send that came due, so a run of any
    /// length is judged under the configuration a model's own runs are. None
    /// where it states none, and the configuration's `MaxOutside` judges it.
    fn arrivals(&self, trace: &RunTrace) -> Option<usize> {
        self.outside.as_ref().map(|_| {
            trace
                .steps
                .iter()
                .filter(|step| matches!(step, Step::External { .. }))
                .count()
        })
    }
}

/// One run seen from outside (docs/adr/0190, D7), the model it is judged
/// against, and its altered runs; or, for a run declared to be no behaviour of
/// the model, the observation it must be refused at.
#[derive(Debug, Clone, Deserialize)]
pub struct ObservedDecl {
    /// The observed run's file.
    pub trace: String,
    /// The module the run is judged against, beside the manifest.
    pub module: String,
    /// A configuration of that module whose constants the run is judged
    /// under, `MaxOutside` aside, which the judge gives the number of the
    /// run's receives (D2).
    pub config: String,
    /// The events that may come from outside, as a recorded run's
    /// [`TraceDecl::outside`].
    #[serde(default)]
    pub outside: Option<Vec<String>>,
    /// The module and the configuration Apalache reads the run over, as a
    /// recorded run's [`TraceDecl::symbolic`].
    #[serde(default)]
    pub symbolic: Option<SymbolicDecl>,
    #[serde(default)]
    pub altered: Vec<AlteredObservation>,
    /// The place in the run's `observations`, from 0, of the observation no
    /// behaviour makes, for a run declared to be refused there.
    #[serde(default)]
    pub refused_at: Option<usize>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl ObservedDecl {
    /// The run as the checkers are given it, its trace module written by
    /// `written` over the module it extends, and `receives` the most events
    /// that come from outside.
    fn judging<'a>(&'a self, written: &'a dyn Fn(&str) -> String, receives: usize) -> Judging<'a> {
        Judging {
            module: &self.module,
            config: &self.config,
            outside: self.outside.as_deref(),
            symbolic: self.symbolic.as_ref(),
            max_outside: Some(receives),
            settled: false,
            suffix: "Observed",
            written,
        }
    }
}

/// One altered observed run: the run with one field of one observation given
/// another value (docs/adr/0190, D5).
#[derive(Debug, Clone, Deserialize)]
pub struct AlteredObservation {
    /// The observation's place in the run's `observations`, from 0.
    pub observation: usize,
    /// The observation's kind, which the observation at that place must be.
    pub kind: String,
    /// The field given another value, one the kind has.
    pub field: String,
    /// The value it is given, as the observed run's form writes that field.
    pub value: Value,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// A run as the checkers are given it: the module and the configuration it is
/// judged over, the events from outside, the module Apalache reads in their
/// place, the number `MaxOutside` is given where the judge gives it one,
/// whether the run's host gave each event from outside to a settled machine,
/// and the trace module of the run, named by its suffix and written by
/// `written` over the module it extends.
#[derive(Clone, Copy)]
struct Judging<'a> {
    module: &'a str,
    config: &'a str,
    outside: Option<&'a [String]>,
    symbolic: Option<&'a SymbolicDecl>,
    max_outside: Option<usize>,
    settled: bool,
    suffix: &'a str,
    written: &'a dyn Fn(&str) -> String,
}

impl<'a> Judging<'a> {
    /// The module and the configuration Apalache reads the run over: the
    /// symbolic ones where the manifest names them, the run's own otherwise.
    fn read_by_apalache(&self) -> (&'a str, &'a str) {
        match self.symbolic {
            Some(symbolic) => (&symbolic.module, &symbolic.config),
            None => (self.module, self.config),
        }
    }

    /// The configuration whose text is `config_text` as the run is judged
    /// under it: in the environment its host drove it in ([`with_arrival`]).
    fn environment(&self, config_text: &str) -> String {
        with_arrival(config_text, self.settled)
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

/// A step of a run as the trace module holds its values (docs/adr/0156,
/// D17): the event it took as the model's variant of it with its data (the
/// event of no name for a step that takes none), the datamodel after it
/// where the run says one, and the sequence of the calls of the host it made,
/// each written as the model's value of the type the model gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepValues {
    pub event: String,
    pub datamodel: Option<String>,
    pub called: String,
}

/// What a run's values are as the model's ([`step_values`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// Each step's values, whether one of them is an integer TLC cannot
    /// hold, and the fields of the model's datamodel no run says, which a
    /// step's datamodel leaves to the model ([`unsaid_fields`]).
    Values {
        steps: Vec<StepValues>,
        past_tlc: bool,
        unsaid: Vec<String>,
    },
    /// A value the step at this place says is no value of the type the
    /// model gives it, so no behaviour of the model is the run there: why.
    NoValueAt(usize, String),
}

/// What a recorded run's values are written against: the types the model
/// gives its datamodel, its events and its calls, the aliases its flat module
/// declares, and whether every lane writes its document's variables in the
/// saved form (docs/adr/0156, D17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedModel {
    pub data: Snowcat,
    pub types: observed::ModelTypes,
    pub saved: bool,
}

/// The model a recorded run is judged against, `module` in `dir`; or why no
/// run can be written against it: a module with no type the judge reads, or
/// one that does not say whether its lanes write the variables, a model
/// written before runs said their data.
pub fn recorded_model(dir: &Path, module: &str) -> Result<RecordedModel, String> {
    let module_text = super::outside::module_text(dir, module)
        .ok_or_else(|| format!("its model {module} has no .tla"))?;
    let types = observed::ModelTypes::of(module, &module_text)?;
    let data = snowcat::alias_text(&module_text, "data")
        .ok_or_else(|| {
            format!(
                "{module} declares no type of its datamodel (`@typeAlias: data`), so no step's \
                 datamodel can be written as its value"
            )
        })
        .and_then(|text| {
            snowcat::parse_type(text).map_err(|why| {
                format!("the type of the datamodel of {module} cannot be read: {why}")
            })
        })?;
    let saved = document_model::written_data_saved(&module_text).ok_or_else(|| {
        format!(
            "{module} does not say whether its lanes write the document's variables \
             ({DOCUMENT_PREFIX}{DATA_SAVED}): write the model again with this generator"
        )
    })?;
    Ok(RecordedModel { data, types, saved })
}

/// The fields of a model's datamodel of type `ty` that are the model's own
/// (docs/adr/0214, S12): the session's id, the turn's instant and what a lift
/// reads, none of which a run says, in the order of the type.
pub fn unsaid_fields(ty: &Snowcat) -> Vec<String> {
    match ty {
        Snowcat::Record(fields) => fields
            .iter()
            .filter(|(name, _)| document_model::is_model_own(name))
            .map(|(name, _)| name.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// The type of what a run says of a datamodel of type `ty`: the record of
/// its fields but the model's own ([`unsaid_fields`]), or the type itself.
fn said_type(ty: &Snowcat) -> Snowcat {
    match ty {
        Snowcat::Record(fields) => Snowcat::Record(
            fields
                .iter()
                .filter(|(name, _)| !document_model::is_model_own(name))
                .cloned()
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The datamodel a step says, as the model's value of `ty`, and what writing
/// it found; none where it is no value of the type. A document of no `<data>`
/// holds the function of no field, which its type is (`Str -> Int`). Where
/// the model holds fields of its own, which no run says (docs/adr/0214,
/// S12), the value is the model's start datamodel with each field the run
/// says, the trace module holding the model to those alone.
fn datamodel_value(
    ty: &Snowcat,
    fields: &serde_json::Map<String, Value>,
) -> Option<(String, observed::Found)> {
    match ty {
        Snowcat::Fun(..) if fields.is_empty() => {
            Some(("[v \\in {} |-> 0]".to_string(), observed::Found::default()))
        }
        Snowcat::Record(all)
            if all
                .iter()
                .any(|(name, _)| document_model::is_model_own(name)) =>
        {
            let Snowcat::Record(said) = said_type(ty) else {
                return None;
            };
            if said.len() != fields.len() {
                return None;
            }
            let mut found = observed::Found::default();
            let mut excepts = Vec::with_capacity(said.len());
            for (name, field_ty) in &said {
                let (text, field_found) = observed::saved_written(field_ty, fields.get(name)?)?;
                found.past_tlc |= field_found.past_tlc;
                excepts.push(format!("!.{name} = {text}"));
            }
            let start = format!("{DOCUMENT_PREFIX}Data0");
            let value = if excepts.is_empty() {
                start
            } else {
                format!("[{start} EXCEPT {}]", excepts.join(", "))
            };
            Some((value, found))
        }
        _ => observed::saved_written(ty, &Value::Object(fields.clone())),
    }
}

/// What each step of `trace` says as the values of `model`
/// ([`Written`]); or why the run is no run the judge reads against it: a
/// datamodel said of a document whose lanes write none, none said of one
/// whose lanes write it, and a type of the model no value of the saved form
/// is written as.
pub fn step_values(model: &RecordedModel, trace: &RunTrace) -> Result<Written, String> {
    match (trace.says_datamodel(), model.saved) {
        (true, false) => {
            return Err(
                "the run says the datamodel, and the model's lanes write no saved form of its \
                 document's variables"
                    .to_string(),
            )
        }
        (false, true) => {
            return Err(
                "the run says no datamodel, and every lane writes the variables of the model's \
                 document, a sce-static one: record the run again"
                    .to_string(),
            )
        }
        (true, true) => observed::saved_writable(&said_type(&model.data))
            .or_else(|why| match &model.data {
                Snowcat::Fun(..) => Ok(()),
                _ => Err(why),
            })
            .map_err(|why| format!("the type of the model's datamodel holds {why}"))?,
        (false, false) => {}
    }
    let nothing = Said::default();
    let mut past_tlc = false;
    let mut steps = Vec::with_capacity(trace.steps.len());
    for (at, step) in trace.steps.iter().enumerate() {
        let said = trace.said.get(at).unwrap_or(&nothing);
        let event = match step {
            Step::Internal { event, .. } | Step::External { event, .. } => {
                let tag = document_model::event_tag(event);
                match observed::saved_variant(&model.types.event, &tag, said.data.as_ref())
                    .map_err(|why| format!("the type the model gives its events holds {why}"))?
                {
                    Some((value, found)) => {
                        past_tlc |= found.past_tlc;
                        value
                    }
                    None => {
                        return Ok(Written::NoValueAt(
                            at,
                            format!(
                                "the event {event} with the data {} is no event of the model",
                                said.data.as_ref().unwrap_or(&Value::Null)
                            ),
                        ))
                    }
                }
            }
            _ => no_event(),
        };
        let datamodel = match &said.datamodel {
            None => None,
            Some(fields) => match datamodel_value(&model.data, fields) {
                Some((value, found)) => {
                    past_tlc |= found.past_tlc;
                    Some(value)
                }
                None => {
                    return Ok(Written::NoValueAt(
                        at,
                        format!(
                            "the datamodel {} is no value of the model's",
                            said_json(Some(fields))
                        ),
                    ))
                }
            },
        };
        let mut calls = Vec::with_capacity(said.called.len());
        for call in &said.called {
            let tag = document_model::call_tag(&call.name);
            let arguments = call.arguments.clone().map(Value::Object);
            match observed::saved_variant(&model.types.call, &tag, arguments.as_ref())
                .map_err(|why| format!("the type the model gives its calls holds {why}"))?
            {
                Some((value, found)) => {
                    past_tlc |= found.past_tlc;
                    calls.push(value);
                }
                None => {
                    return Ok(Written::NoValueAt(
                        at,
                        format!(
                            "the call {} with the arguments {} is no call of the model",
                            call.name,
                            said_json(call.arguments.as_ref())
                        ),
                    ))
                }
            }
        }
        steps.push(StepValues {
            event,
            datamodel,
            called: tla_sequence(calls.into_iter()),
        });
    }
    Ok(Written::Values {
        steps,
        past_tlc,
        unsaid: unsaid_fields(&model.data),
    })
}

/// Values said by name, as the run trace writes them, for a line of the
/// report.
fn said_json(fields: Option<&serde_json::Map<String, Value>>) -> String {
    fields.map_or_else(
        || "null".to_string(),
        |fields| Value::Object(fields.clone()).to_string(),
    )
}

/// One step as a record of the trace module, with every field, so the
/// sequence is of one shape; a field the step's kind does not say holds a
/// value the trace module never reads, and a datamodel the run does not say
/// is the one the model starts from, which `stated` FALSE leaves unread.
fn tla_step(step: &Step, values: &StepValues) -> String {
    let none = || "None".to_string();
    let (microstep, entered, configuration, exited, outcome) = match step {
        Step::Start {
            entered,
            configuration,
        } => (
            None,
            tla_names(entered),
            tla_set(configuration),
            "<<>>".to_string(),
            none(),
        ),
        Step::Eventless(said) => (
            Some(said),
            String::new(),
            String::new(),
            String::new(),
            none(),
        ),
        Step::Internal { microstep, .. } | Step::External { microstep, .. } => (
            Some(microstep),
            String::new(),
            String::new(),
            String::new(),
            none(),
        ),
        Step::Stop { exited, outcome } => (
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
    let (stated, datamodel) = match &values.datamodel {
        Some(datamodel) => ("TRUE", datamodel.clone()),
        None => ("FALSE", format!("{DOCUMENT_PREFIX}Data0")),
    };
    format!(
        "[kind |-> {}, event |-> {}, fired |-> {fired}, exited |-> {exited}, \
         entered |-> {entered}, configuration |-> {configuration}, outcome |-> {outcome}, \
         stated |-> {stated}, datamodel |-> {datamodel}, called |-> {}]",
        tla_string(step.kind()),
        values.event,
        values.called,
    )
}

/// What the calls a step of a model tells are, beside the calls a run says,
/// which are the host's alone (docs/adr/0214, D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldCalls {
    /// The host's calls alone, as a run says them.
    Host,
    /// The host's calls and the sends out of the session, which a run
    /// trace does not say.
    WithSends,
    /// The host's calls, the sends out of the session and the sends to an
    /// instance of an open machine (docs/adr/0214, the amendment of
    /// 2026-12-09, S17), neither of which a run trace says.
    WithInstanceSends,
}

impl ToldCalls {
    /// What the calls of a model of `types` are.
    pub fn of(types: &observed::ModelTypes) -> Self {
        if types.tells_instance_sends() {
            Self::WithInstanceSends
        } else if types.tells_sends() {
            Self::WithSends
        } else {
            Self::Host
        }
    }
}

/// The trace module of `trace`, a run of `module`, whose values are
/// `values` ([`step_values`]), whose datamodel holds the fields `unsaid` no
/// run says ([`unsaid_fields`]) and whose steps tell the calls `told`
/// names: its steps, a cursor into them, and `module`'s next-state relation
/// constrained to the step the cursor names, with the environment's steps
/// between any two. It names no lane: the lane that recorded a run changes
/// nothing the module means, so the runs every lane recorded of the same
/// steps are one module, and each checker is asked of it once (`Answers`).
pub fn trace_module(
    module: &str,
    trace: &RunTrace,
    values: &[StepValues],
    unsaid: &[String],
    told: ToldCalls,
) -> String {
    trace_module_to(module, trace, values, unsaid, told, trace.steps.len())
}

/// [`trace_module`], with [`WITHIN`] violated once the cursor passes the
/// place `stop`, from 0: a behaviour that explains each of the run's first
/// `stop` steps.
pub fn trace_module_to(
    module: &str,
    trace: &RunTrace,
    values: &[StepValues],
    unsaid: &[String],
    told: ToldCalls,
    stop: usize,
) -> String {
    let steps: Vec<String> = trace
        .steps
        .iter()
        .zip(values)
        .map(|(step, values)| tla_step(step, values))
        .collect();
    // docs/adr/0214, D11: a run says the calls of the host a step made and
    // not the sends out of the session, so a step of a model that tells its
    // sends among its calls is held to the host's among them, in order.
    let sent = match told {
        ToldCalls::WithInstanceSends => format!(
            "\\in {{{}, {}}}",
            tla_string(document_model::SEND_TAG),
            tla_string(document_model::SEND_INSTANCE_TAG)
        ),
        _ => format!("= {}", tla_string(document_model::SEND_TAG)),
    };
    let (host_calls, host_calls_said) = match told {
        ToldCalls::Host => (String::new(), "told'.called"),
        ToldCalls::WithSends | ToldCalls::WithInstanceSends => (
            format!(
                r#"\* The calls of the host among the calls a step told, in order: a send out
\* of the session it told is no call a run says (docs/adr/0214, D11).
\* @type: Seq($call) => Seq($call);
TraceHostCalls(traceCalls) ==
    LET \* @type: (Seq($call), $call) => Seq($call);
        TraceKeptHost(traceKept, traceCall) ==
            IF VariantTag(traceCall) {sent} THEN traceKept ELSE Append(traceKept, traceCall)
    IN FoldSeqLeftStrict(TraceKeptHost, <<>>, traceCalls)

"#
            ),
            "TraceHostCalls(told'.called)",
        ),
    };
    // docs/adr/0214, S12: a field of the model's own is no variable a run
    // says, so the model's value of it is kept, and the datamodel held to
    // the run over the fields the saved form has.
    let stated = if unsaid.is_empty() {
        "s.datamodel".to_string()
    } else {
        let kept: Vec<String> = unsaid
            .iter()
            .map(|field| format!("!.{field} = datamodel'.{field}"))
            .collect();
        format!("[s.datamodel EXCEPT {}]", kept.join(", "))
    };
    format!(
        r#"---- MODULE {module}Trace ----
(***************************************************************************)
(* A recorded run as a behaviour {module} must have (docs/adr/0115,       *)
(* D4 and D8), written by sce-codegen formal traces and not kept: each step *)
(* is the action of AppendixD it names, and what it says is what that      *)
(* action makes of told, configuration, currentEvent, outcome and, where   *)
(* the run says it, datamodel (docs/adr/0156, D17).                        *)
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
\* Apalache both read, as every fold of a model is, Values.tla's strict one.
\* @type: Seq(<<Str, Int>>) => Seq(Int);
TraceRows(fs) ==
    LET \* @type: (Seq(Int), <<Str, Int>>) => Seq(Int);
        Row(rows, f) == Append(rows, TraceRow(f))
    IN FoldSeqLeftStrict(Row, <<>>, fs)

\* @type: {STEP_TYPE} => {SAID_TYPE};
TraceTold(s) == [exited |-> s.exited, fired |-> TraceRows(s.fired), entered |-> s.entered]

\* What a step of the run says of told's exits, rows and entries; its calls
\* are held apart, as the sequence of values they are.
\* @type: {TOLD_TYPE} => {SAID_TYPE};
TraceSaid(t) == [exited |-> t.exited, fired |-> t.fired, entered |-> t.entered]

{host_calls}\* What a step says of the data (docs/adr/0156, D17): the calls of the host
\* it made, and the datamodel after it where the run says one.
\* @type: {STEP_TYPE} => Bool;
TraceData(s) ==
    /\ {host_calls_said} = s.called
    /\ s.stated => datamodel' = {stated}

TraceInit == Init /\ traceCursor = 1

TraceStep(s) ==
    \/ /\ s.kind = "start"
       /\ Start
       /\ told'.entered = s.entered
       /\ configuration' = s.configuration
       /\ TraceData(s)
    \/ /\ s.kind = "eventless"
       /\ Eventless
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
       /\ TraceData(s)
    \/ /\ s.kind = "internal"
       /\ Internal
       /\ currentEvent' = s.event
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
       /\ TraceData(s)
    \/ /\ s.kind = "external"
       /\ External
       /\ currentEvent' = s.event
       /\ TraceSaid(told') = TraceTold(s)
       /\ configuration' = s.configuration
       /\ TraceData(s)
    \/ /\ s.kind = "stop"
       /\ Stop
       /\ told'.exited = s.exited
       /\ outcome' = s.outcome
       /\ TraceData(s)

\* A step of the run, or a step of the environment, which no run says: a
\* delayed send come due, an event from outside, the calls of seams a
\* macrostep left to make, or the completion of a call that waits
\* (docs/adr/0243, D1), which the run trace format states no step of.
TraceNext ==
    \/ /\ traceCursor <= Len(TraceSteps)
       /\ TraceStep(TraceSteps[traceCursor])
       /\ traceCursor' = traceCursor + 1
    \/ /\ \/ \E i \in 1..DelayedCapacity : Due(i)
          \/ \E e \in Outside : Arrive(e)
          \/ Call
          \/ Completes
       /\ UNCHANGED traceCursor

\* Violated by a behaviour that is the whole run: the run accepted.
{UNFINISHED} == traceCursor <= Len(TraceSteps)

\* The place a search of the run asks a behaviour to pass.
\* @type: Int;
TraceStop == {stop}

\* Violated by a behaviour that explains each step before TraceStop.
{WITHIN} == traceCursor <= TraceStop
====
"#,
        steps = steps.join(",\n    "),
    )
}

/// The type of a step of the trace module ([`tla_step`]), in Apalache's
/// notation, so a run of no step, an empty sequence of rows and a tuple of a
/// source and a position are each read as the one shape they are.
const STEP_TYPE: &str = "{kind: Str, event: $event, fired: Seq(<<Str, Int>>), exited: Seq(Str), \
                         entered: Seq(Str), configuration: Set(Str), outcome: Str, \
                         stated: Bool, datamodel: $data, called: Seq($call)}";

/// The type of what a step of the model tells (AppendixD.tla's `told`), and of
/// what a step of a run says of its exits, rows and entries, in Apalache's
/// notation: each operator of the trace module that takes a record names its
/// row, which Apalache's type system does not infer of a parameter it reads
/// fields of.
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
    /// A behaviour of the model explains the run up to the step at this place,
    /// and the state that step leaves breaks `invariant`, an invariant of the
    /// configuration the run is held to (a door's run, [`door`]).
    Violated { invariant: String, at: usize },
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

/// The place of the step whose state broke an invariant, from the behaviour TLC
/// printed of the violation: the cursor of its last state, which counts the
/// run's steps from 1 and moves on with each, is two past it.
pub fn violated_at(output: &str) -> Option<usize> {
    CURSOR
        .captures_iter(output)
        .filter_map(|found| found[1].parse::<usize>().ok())
        .max()
        .and_then(|cursor| cursor.checked_sub(2))
}

/// What TLC's answer to a trace module says of the run.
pub fn judged(answer: &tlc::Answer) -> Judged {
    match answer.status {
        tlc::SAFETY => {
            let violated = tlc::violated_invariants(&answer.output);
            match violated.as_slice() {
                [only] if only.as_str() == UNFINISHED => Judged::Accepted,
                [only] if only.as_str() == NO_OVERFLOW => Judged::NoVerdict(
                    "a behaviour of the run gives a queue more events than the capacity the \
                     model holds, past which the model is not Appendix D's"
                        .to_string(),
                ),
                [invariant] => match violated_at(&answer.output) {
                    Some(at) => Judged::Violated {
                        invariant: invariant.clone(),
                        at,
                    },
                    None => Judged::NoVerdict(format!(
                        "TLC found {invariant} violated in no state past the run's start"
                    )),
                },
                _ => Judged::NoVerdict(format!(
                    "TLC answered {}, which judges nothing of a run",
                    answer.status
                )),
            }
        }
        tlc::HOLDS => match answer.graph.as_deref().and_then(first_unexplained) {
            Some(at) => Judged::RefusedAt(at),
            None => Judged::NoVerdict("TLC wrote no graph of the run's states".to_string()),
        },
        // A module SANY refused, the model's or the one written of the run:
        // what SANY said of it (docs/adr/0211, D5).
        tlc::SANY_REFUSED => Judged::NoVerdict(tlc::sany_refusal(&answer.output)),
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
    with_constant(config_text, "ArriveSettled", "FALSE")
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
    let field = altered.field.as_str();
    let alteration = Alteration {
        list: "steps",
        at: altered.step,
        kind_key: "kind",
        kind: &altered.kind,
        field,
        value: &altered.value,
    };
    altered_in(trace_text, alteration, |kind| {
        if fields_of(kind).is_some_and(|fields| fields.contains(&field)) {
            Ok(())
        } else {
            Err(format!("a {kind} step does not say `{field}`"))
        }
    })
}

/// One field of one step of a run given another value: the step's place in
/// the run's list `list` (its `steps`, or its door's `handles`), the key
/// that names what the step is (`kind`, or `op`) and what the alteration
/// says it is, the field, and the value it is given.
struct Alteration<'a> {
    list: &'a str,
    at: usize,
    kind_key: &'a str,
    kind: &'a str,
    field: &'a str,
    value: &'a Value,
}

/// `trace_text` with `alteration` applied, read back as a run; or why it is
/// no altered run: a place past the list, a step that is not what the
/// alteration says, a field `admits` refuses of what the step is, a value
/// that changes nothing, or one that leaves no run.
fn altered_in(
    trace_text: &str,
    alteration: Alteration<'_>,
    admits: impl Fn(&str) -> Result<(), String>,
) -> Result<RunTrace, String> {
    let Alteration {
        list,
        at,
        kind_key,
        kind,
        field,
        value,
    } = alteration;
    let mut document: Value =
        serde_json::from_str(trace_text).map_err(|e| format!("not a run trace: {e}"))?;
    let Some(step) = document
        .get_mut(list)
        .and_then(Value::as_array_mut)
        .and_then(|steps| steps.get_mut(at))
    else {
        return Err(format!("the run has no {list}[{at}]"));
    };
    let found = step
        .get(kind_key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if found != kind {
        return Err(format!(
            "{list}[{at}] is a {found} step, and the alteration is of a {kind} step"
        ));
    }
    admits(&found)?;
    let recorded = step.get(field).cloned().unwrap_or(Value::Null);
    if recorded == *value || same_set(field, &recorded, value) {
        return Err(format!(
            "{list}[{at}] `{field}` is given what the run says: the alteration changes nothing"
        ));
    }
    step[field] = value.clone();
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
/// configuration that cannot be read or gives other constants than the run's
/// (`run_config`), so Apalache would search behaviours TLC never judged.
fn symbolic_problems(dir: &Path, run_config: &str, symbolic: &SymbolicDecl) -> Vec<String> {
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
            let run = std::fs::read_to_string(beside(dir, run_config)).unwrap_or_default();
            if super::models::constants_config(&read) != super::models::constants_config(&run) {
                problems.push(format!(
                    "{} gives other constants than {run_config}, under which TLC judges the run",
                    symbolic.config
                ));
            }
        }
        Err(e) => problems.push(format!("{} cannot be read: {e}", symbolic.config)),
    }
    problems
}

/// What is wrong with the model a run names: a module with no `.tla`, a
/// configuration that cannot be read or gives no constants, events from
/// outside the model does not know, and a symbolic pair that is not the
/// run's ([`symbolic_problems`]).
fn model_problems(
    dir: &Path,
    module: &str,
    config: &str,
    outside: Option<&[String]>,
    symbolic: Option<&SymbolicDecl>,
) -> Vec<String> {
    let mut problems = Vec::new();
    if !beside(dir, &format!("{module}.tla")).is_file() {
        problems.push(format!("its model {module} has no .tla"));
    }
    match std::fs::read_to_string(beside(dir, config)) {
        Ok(text) if constants_section(&text).trim().is_empty() => {
            problems.push(format!("{config} gives the model no constants"))
        }
        Ok(text) => {
            if let Some(outside) = outside {
                let module_text = super::outside::module_text(dir, module);
                problems.extend(super::outside::problems(
                    outside,
                    module,
                    module_text.as_deref(),
                    config,
                    &text,
                ));
            }
        }
        Err(e) => problems.push(format!("{config} cannot be read: {e}")),
    }
    if let Some(symbolic) = symbolic {
        problems.extend(
            symbolic_problems(dir, config, symbolic)
                .into_iter()
                .map(|problem| format!("symbolic: {problem}")),
        );
    }
    problems
}

/// What is wrong with a recorded run's `arrival`, each as one line: a value
/// other than [`ARRIVED_SETTLED`], or a configuration that gives no
/// `ArriveSettled` for the judge to give TRUE.
fn arrival_problems(dir: &Path, decl: &TraceDecl) -> Vec<String> {
    let Some(arrival) = decl.arrival.as_deref() else {
        return Vec::new();
    };
    if arrival != ARRIVED_SETTLED {
        return vec![format!(
            "arrival {arrival:?} is no environment a host drives a run in: \
             {ARRIVED_SETTLED:?}, where it gave each event from outside to a settled machine, \
             or none, where events arrive as {} gives them",
            decl.config
        )];
    }
    let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
    if constants_of(&config_text).contains_key("ArriveSettled") {
        Vec::new()
    } else {
        vec![format!(
            "{} gives no ArriveSettled, which the judge gives TRUE for a run whose host gave \
             each event from outside to a settled machine",
            decl.config
        )]
    }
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
    if manifest.traces.is_empty()
        && manifest.observed.is_empty()
        && manifest.doors.is_empty()
        && manifest.links.is_empty()
        && manifest.events.is_empty()
    {
        problems.push("the manifest declares no run, which judges nothing".to_string());
    }
    problems.extend(super::semantics_problems(dir));
    let mut declared_runs: BTreeSet<PathBuf> = BTreeSet::new();
    // A recorded run is declared once holding and once more for each part
    // taken out of its model.
    let mut declared_recorded: BTreeSet<(PathBuf, Option<&str>)> = BTreeSet::new();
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
        if !declared_recorded.insert((path.clone(), decl.without.as_deref())) {
            problems.push(format!("{name}: declared twice"));
        }
        declared_runs.insert(path.clone());
        if decl.without.is_some() != decl.refused_at.is_some() {
            problems.push(format!(
                "{name}: a run declared to be refused names both the part taken out \
                 (`without`) and the step it is refused at (`refused_at`), and this names one"
            ));
        }
        if let Some(parent) = path.parent() {
            run_dirs.insert(parent.to_path_buf());
        }
        problems.extend(
            model_problems(
                dir,
                &decl.module,
                &decl.config,
                decl.outside.as_deref(),
                decl.symbolic.as_ref(),
            )
            .into_iter()
            .map(|problem| format!("{name}: {problem}")),
        );
        problems.extend(
            arrival_problems(dir, decl)
                .into_iter()
                .map(|problem| format!("{name}: {problem}")),
        );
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
        if let Some(at) = decl.refused_at {
            if at >= trace.steps.len() {
                problems.push(format!(
                    "{name}: refused_at {at} names no step: the run has {}",
                    trace.steps.len()
                ));
            }
        }
        if decl.without.is_none() {
            let kinds: BTreeSet<&str> = trace.steps.iter().map(Step::kind).collect();
            let altered_kinds: BTreeSet<&str> = decl
                .altered
                .iter()
                .map(|altered| altered.kind.as_str())
                .collect();
            for kind in kinds.difference(&altered_kinds) {
                problems.push(format!(
                    "{name}: no altered run of a {kind} step, so nothing shows the judge \
                     refuses a wrong one (docs/adr/0115, D4)"
                ));
            }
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
    let holding: BTreeMap<PathBuf, &TraceDecl> = manifest
        .traces
        .iter()
        .filter(|decl| decl.without.is_none())
        .map(|decl| (beside(dir, &decl.trace), decl))
        .collect();
    for decl in &manifest.traces {
        if let Some(part) = &decl.without {
            let held = holding.get(&beside(dir, &decl.trace)).copied();
            problems.extend(
                without_problems(dir, decl, part, held)
                    .into_iter()
                    .map(|problem| format!("{}: {problem}", decl.trace)),
            );
        }
    }
    for decl in &manifest.observed {
        let path = beside(dir, &decl.trace);
        if !declared_runs.insert(path.clone()) {
            problems.push(format!("{}: declared twice", decl.trace));
        }
        if let Some(parent) = path.parent() {
            run_dirs.insert(parent.to_path_buf());
        }
        problems.extend(
            observed_problems(dir, decl)
                .into_iter()
                .map(|problem| format!("{}: {problem}", decl.trace)),
        );
    }
    // A door's run is declared once under each configuration it is judged
    // under: holding under one, refused under another that holds the host to
    // an assumption the run breaks.
    let mut declared_doors: BTreeSet<(PathBuf, &str)> = BTreeSet::new();
    for decl in &manifest.doors {
        let path = beside(dir, &decl.trace);
        if !declared_doors.insert((path.clone(), decl.config.as_str())) {
            problems.push(format!(
                "{}: declared twice under {}",
                decl.trace, decl.config
            ));
        }
        declared_runs.insert(path.clone());
        if let Some(parent) = path.parent() {
            run_dirs.insert(parent.to_path_buf());
        }
        problems.extend(
            door::door_problems(dir, decl)
                .into_iter()
                .map(|problem| format!("{}: {problem}", decl.trace)),
        );
    }
    // A link table's run likewise, under each configuration it is judged
    // under.
    let mut declared_links: BTreeSet<(PathBuf, &str)> = BTreeSet::new();
    for decl in &manifest.links {
        let path = beside(dir, &decl.trace);
        if !declared_links.insert((path.clone(), decl.config.as_str())) {
            problems.push(format!(
                "{}: declared twice under {}",
                decl.trace, decl.config
            ));
        }
        declared_runs.insert(path.clone());
        if let Some(parent) = path.parent() {
            run_dirs.insert(parent.to_path_buf());
        }
        problems.extend(
            link::link_problems(dir, decl)
                .into_iter()
                .map(|problem| format!("{}: {problem}", decl.trace)),
        );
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
    // An event run likewise, under each configuration it is judged under: a
    // run of several sessions is read by the map of the whole and by the map
    // of one session. Every event run of its directory is declared.
    let mut declared_events: BTreeSet<(PathBuf, &str)> = BTreeSet::new();
    let mut event_runs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut event_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for decl in &manifest.events {
        let path = beside(dir, &decl.trace);
        if !declared_events.insert((path.clone(), decl.config.as_str())) {
            problems.push(format!(
                "{}: declared twice under {}",
                decl.trace, decl.config
            ));
        }
        if let Some(parent) = path.parent() {
            event_dirs.insert(parent.to_path_buf());
        }
        event_runs.insert(path);
        problems.extend(
            events::events_problems(dir, decl)
                .into_iter()
                .map(|problem| format!("{}: {problem}", decl.trace)),
        );
    }
    for event_dir in &event_dirs {
        for file in files_with(event_dir, "jsonl") {
            if !event_runs.contains(&file) {
                problems.push(format!(
                    "{}: an event run the manifest does not declare",
                    file.display()
                ));
            }
        }
    }
    problems
}

/// What is wrong with a recorded run declared to be refused without the part
/// `part` of its model, each as one line, `holding` the declaration of the
/// same run that holds, if there is one: a refusal with no holding run beside
/// it, or beside one of another model, other events from outside or a
/// configuration that differs in more than the part, shows nothing the part
/// does (docs/adr/0156, D17); and such a run takes no altered run and no
/// symbolic module, since it is no behaviour of the model it is judged by.
fn without_problems(
    dir: &Path,
    decl: &TraceDecl,
    part: &str,
    holding: Option<&TraceDecl>,
) -> Vec<String> {
    let mut problems = Vec::new();
    if !decl.altered.is_empty() {
        problems.push(format!(
            "a run declared to be refused without {part} has no altered run: it is refused \
             where it is declared to be, and an alteration would be judged against a run no \
             behaviour makes"
        ));
    }
    if decl.symbolic.is_some() {
        problems.push(format!(
            "a run declared to be refused without {part} names no symbolic module: it is the \
             holding run that Apalache reads"
        ));
    }
    let Some(holding) = holding else {
        problems.push(format!(
            "it is declared to be refused without {part} and declared holding nowhere, so the \
             refusal shows nothing the part does (docs/adr/0156, D17)"
        ));
        return problems;
    };
    if holding.module != decl.module {
        problems.push(format!(
            "it holds of {} and is declared to be refused without {part} of {}: a part is \
             taken out of the model the run holds of",
            holding.module, decl.module
        ));
    }
    if holding.outside != decl.outside {
        problems.push(format!(
            "it is declared to be refused without {part} with other events from outside than \
             it holds with, so the refusal is not of {part} alone"
        ));
    }
    if holding.arrival != decl.arrival {
        problems.push(format!(
            "it is declared to be refused without {part} in another environment than it holds \
             in (its `arrival`), so the refusal is not of {part} alone"
        ));
    }
    let constants = |config: &str| {
        constants_of(&std::fs::read_to_string(beside(dir, config)).unwrap_or_default())
    };
    let kept = constants(&holding.config);
    let taken = constants(&decl.config);
    match (kept.get(part), taken.get(part)) {
        (Some(whole), Some(out)) if whole != out => {}
        _ => problems.push(format!(
            "{} and {} do not give {part} two values, so {} takes out no part {} keeps in",
            holding.config, decl.config, decl.config, holding.config
        )),
    }
    let other: BTreeSet<String> = kept
        .keys()
        .chain(taken.keys())
        .filter(|name| name.as_str() != part && kept.get(*name) != taken.get(*name))
        .cloned()
        .collect();
    if !other.is_empty() {
        problems.push(format!(
            "{} gives {} other values than {}, so the refusal is not of {part} alone",
            decl.config,
            listed(&other),
            holding.config
        ));
    }
    problems
}

/// What an observed run's trace module is written with: the types the model
/// gives its calls and its events, and the milliseconds of a tick where the
/// configuration gives the model a clock (docs/adr/0190, D4 and D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedModel {
    pub types: observed::ModelTypes,
    pub tick: Option<u64>,
}

/// The model an observed run is judged against, by the module `module` in
/// `dir` and the text of its configuration `config` (`config_text`); or why
/// no observed run can be written against it: a module with no type of its
/// calls or events that the judge reads, a tick that is no whole number of
/// milliseconds above 0, and a clock given a module that is no timed one.
pub fn observed_model(
    dir: &Path,
    module: &str,
    config: &str,
    config_text: &str,
) -> Result<ObservedModel, String> {
    let module_text = super::outside::module_text(dir, module)
        .ok_or_else(|| format!("its model {module} has no .tla"))?;
    let types = observed::ModelTypes::of(module, &module_text)?;
    let tick = match constants_of(config_text).get(DELAY_UNIT) {
        None => None,
        Some(given) => {
            let tick = given
                .parse::<u64>()
                .ok()
                .filter(|tick| *tick > 0)
                .ok_or_else(|| {
                    format!(
                        "{config} gives {DELAY_UNIT} {given}, and a tick is a whole number of \
                     milliseconds above 0"
                    )
                })?;
            if !is_timed(&module_text) {
                return Err(format!(
                    "{config} gives {DELAY_UNIT}, and {module} is no timed module: it defines no \
                     TimedInit, so its runs have no clock to judge a time by (docs/adr/0190, D6)"
                ));
            }
            Some(tick)
        }
    };
    Ok(ObservedModel { types, tick })
}

/// The constant of a timed module that gives the milliseconds of a tick.
const DELAY_UNIT: &str = "DelayUnit";

/// Whether the text of a module and of those it extends is of a timed module:
/// one that defines the clock's start, `TimedInit`.
fn is_timed(module_text: &str) -> bool {
    module_text
        .lines()
        .any(|line| line.starts_with("TimedInit =="))
}

/// What is wrong with the observed run `run` against `model`, under the
/// configuration `config`, each as one line: a call that states what it
/// answered, which no behaviour says (docs/adr/0156, D17), a time where the
/// model has no clock, and an observation whose type the judge cannot write.
pub fn run_problems(run: &ObservedRun, model: &ObservedModel, config: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (place, observation) in run.observations.iter().enumerate() {
        if matches!(
            observation.observed,
            Observed::Call {
                result: Some(_),
                ..
            }
        ) {
            problems.push(format!(
                "{} states a `result`: a call of the host is an output with no answer in the \
                 model (docs/adr/0156, D17), so no behaviour says what it answered, and the \
                 judge would accept an answer it holds to nothing (docs/adr/0190, D4)",
                observed::named(run, place)
            ));
        }
    }
    if model.tick.is_none() {
        if let Some(place) = run.observations.iter().position(|o| o.at.is_some()) {
            problems.push(format!(
                "{} states a time, and {config} gives the model no clock ({DELAY_UNIT}), so the \
                 time would pass unjudged (docs/adr/0190, D6)",
                observed::named(run, place)
            ));
        }
    }
    if let Err(problem) = observed::values(run, &model.types) {
        problems.push(problem);
    }
    problems
}

/// What is wrong with the declaration of one observed run, each as one line.
fn observed_problems(dir: &Path, decl: &ObservedDecl) -> Vec<String> {
    let mut problems = Vec::new();
    let unknown = unknown_keys(&decl.other, OBSERVED_KEYS);
    if !unknown.is_empty() {
        problems.push(format!(
            "unknown keys {}",
            listed(&unknown.into_iter().collect())
        ));
    }
    problems.extend(model_problems(
        dir,
        &decl.module,
        &decl.config,
        decl.outside.as_deref(),
        decl.symbolic.as_ref(),
    ));
    let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
    if !constants_of(&config_text).contains_key("MaxOutside") {
        problems.push(format!(
            "{} gives no MaxOutside, which the judge gives the number of the run's receives \
             (docs/adr/0190, D2)",
            decl.config
        ));
    }
    let text = match std::fs::read_to_string(beside(dir, &decl.trace)) {
        Ok(text) => text,
        Err(e) => {
            problems.push(format!("cannot be read: {e}"));
            return problems;
        }
    };
    let run = match ObservedRun::from_json(&text) {
        Ok(run) => run,
        Err(e) => {
            problems.push(e.to_string());
            return problems;
        }
    };
    // A module that is not there is a problem the model's checks named.
    let model = if beside(dir, &format!("{}.tla", decl.module)).is_file() {
        match observed_model(dir, &decl.module, &decl.config, &config_text) {
            Ok(model) => Some(model),
            Err(problem) => {
                problems.push(problem);
                None
            }
        }
    } else {
        None
    };
    if let (Some(model), Some(symbolic)) = (&model, &decl.symbolic) {
        let symbolic_text = super::outside::module_text(dir, &symbolic.module).unwrap_or_default();
        if model.tick.is_some() && !is_timed(&symbolic_text) {
            problems.push(format!(
                "symbolic: {} is no timed module, and {} gives the run a clock",
                symbolic.module, decl.config
            ));
        }
    }
    // What is wrong with the run is said of it once, and of an altered run
    // only what the alteration made wrong.
    let run_wrong = model
        .as_ref()
        .map(|model| run_problems(&run, model, &decl.config))
        .unwrap_or_default();
    problems.extend(run_wrong.iter().cloned());
    match decl.refused_at {
        Some(at) => {
            if at >= run.observations.len() {
                problems.push(format!(
                    "refused_at {at} names no observation: the run has {}",
                    run.observations.len()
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
        }
        None => {
            let kinds: BTreeSet<&str> = run
                .observations
                .iter()
                .map(|observation| observation.observed.kind())
                .collect();
            let altered_kinds: BTreeSet<&str> = decl
                .altered
                .iter()
                .map(|altered| altered.kind.as_str())
                .collect();
            for kind in kinds.difference(&altered_kinds) {
                problems.push(format!(
                    "no altered run of a {kind} observation, so nothing shows the judge refuses \
                     a wrong one (docs/adr/0190, D5)"
                ));
            }
        }
    }
    for altered in &decl.altered {
        let shown = format!("observations[{}] altered", altered.observation);
        let unknown = unknown_keys(&altered.other, ALTERED_OBSERVATION_KEYS);
        if !unknown.is_empty() {
            problems.push(format!(
                "{shown}: unknown keys {}",
                listed(&unknown.into_iter().collect())
            ));
        }
        match observed::altered_run(&text, altered) {
            Ok(altered_run) => {
                if let Some(model) = &model {
                    problems.extend(
                        run_problems(&altered_run, model, &decl.config)
                            .into_iter()
                            .filter(|problem| !run_wrong.contains(problem))
                            .map(|problem| format!("{shown}: {problem}")),
                    );
                }
            }
            Err(problem) => problems.push(problem),
        }
    }
    problems
}

/// What a run of a checker that judges a run (`judging`) as a run of `module`
/// under its configuration `config`, whose text is `config_text`, is given:
/// the module it checks, the modules written beside the sources, and its
/// configuration. The events from outside the manifest states (`outside`)
/// are given the model by a module that extends it (`super::outside`), which
/// the trace module then extends; where the judge gives `MaxOutside` a number
/// (an observed run's receives), the configuration gives it that number.
fn trace_run(
    judging: Judging<'_>,
    module: &str,
    config: &str,
    config_text: &str,
) -> (String, Vec<(String, String)>, String) {
    let config_text = match judging.max_outside {
        Some(most) => with_max_outside(config_text, most),
        None => config_text.to_string(),
    };
    let staged = judging
        .outside
        .map(|outside| super::outside::stage(module, config, &config_text, outside));
    let (model, config_text) = match &staged {
        Some(staged) => (staged.module.as_str(), staged.config.as_str()),
        None => (module, config_text.as_str()),
    };
    let carried = format!("{model}{}", judging.suffix);
    let mut extra = vec![(format!("{carried}.tla"), (judging.written)(model))];
    extra.extend(staged.as_ref().map(|staged| staged.file.clone()));
    let config = trace_config(config_text);
    (carried, extra, config)
}

/// `config_text` with `ArriveSettled` TRUE where `settled`, the run's host
/// having given each event from outside to a settled machine (docs/adr/0115,
/// D8 and D15), and as it is otherwise. The run is judged under it, and, where
/// it is refused there, again with events arriving at any moment
/// (`judge_assumed`).
pub fn with_arrival(config_text: &str, settled: bool) -> String {
    if settled {
        with_constant(config_text, "ArriveSettled", "TRUE")
    } else {
        config_text.to_string()
    }
}

/// `config_text` with `MaxOutside` given `most`, every other line as it is.
pub fn with_max_outside(config_text: &str, most: usize) -> String {
    with_constant(config_text, "MaxOutside", &most.to_string())
}

/// `config_text` with the constant `name` given `value` on the line that
/// gives it one, every other line as it is.
fn with_constant(config_text: &str, name: &str, value: &str) -> String {
    let mut text: String = config_text
        .lines()
        .map(|line| {
            let code = line.split("\\*").next().unwrap_or("");
            match code.split_once('=') {
                Some((given, _)) if given.trim() == name => format!("    {name} = {value}"),
                _ => line.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    text
}

/// Judge a run (`judging`) by TLC, under the configuration whose text is
/// `config_text`.
fn judge_run(
    checkers: Checkers<'_>,
    judging: Judging<'_>,
    config_text: &str,
) -> Result<(Judged, String), FormalError> {
    tlc_asked(checkers, judging, config_text, |run| {
        checkers.answers.tlc(run)
    })
}

/// The run of TLC by `checkers` that judges a run (`judging`) under the
/// configuration whose text is `config_text`, handed to `ask`.
fn tlc_asked<R>(
    checkers: Checkers<'_>,
    judging: Judging<'_>,
    config_text: &str,
    ask: impl FnOnce(&tlc::Run<'_>) -> R,
) -> R {
    let (carried, extra, config) = trace_run(judging, judging.module, judging.config, config_text);
    let config_name = format!("{carried}.cfg");
    let run = tlc::Run {
        tools: checkers.tools,
        sources: checkers.dir,
        module: &carried,
        config_name: &config_name,
        config_text: &config,
        extra: &extra,
        resources: checkers.resources,
        graph: tlc::Graph::Whole,
    };
    ask(&run)
}

/// What a run of Apalache is asked of the module it checks: the predicate it
/// starts from, the step it takes, the invariant whose violation it looks
/// for, the most steps it takes, and what it does with a transition of a
/// step that cannot be taken.
#[derive(Clone, Copy)]
struct Asking<'a> {
    init: &'a str,
    next: &'a str,
    invariant: &'a str,
    steps: usize,
    disabled: apalache::Disabled,
}

impl<'a> Asking<'a> {
    /// A search of the trace module, from `TraceInit` by `TraceNext`, for a
    /// violation of `invariant` in at most `steps` steps, every transition
    /// kept for the solver to choose among.
    fn search(invariant: &'a str, steps: usize) -> Self {
        Self {
            init: "TraceInit",
            next: "TraceNext",
            invariant,
            steps,
            disabled: apalache::Disabled::Kept,
        }
    }

    /// The validation of the behaviour of `steps` steps a witness module
    /// holds ([`witness::module`]): from its start by its step, for a
    /// violation of [`UNFINISHED`], the behaviour being the whole run. A
    /// transition that cannot be taken between two states TLC printed is
    /// left out at its step ([`apalache::Disabled::Discarded`]), so each
    /// query is a step evaluated at known states and the last one chooses
    /// none.
    fn validation(steps: usize) -> Self {
        Self {
            init: witness::INIT,
            next: witness::NEXT,
            invariant: UNFINISHED,
            steps,
            disabled: apalache::Disabled::Discarded,
        }
    }
}

/// The run of Apalache by `checkers` over `symbolic` that `asking` says,
/// handed to `ask`.
fn apalache_asked<R>(
    checkers: Checkers<'_>,
    symbolic: &Symbolic,
    asking: Asking<'_>,
    ask: impl FnOnce(&apalache::Run<'_>) -> R,
) -> R {
    let invariants = [asking.invariant.to_string()];
    let run = apalache::Run {
        tools: checkers.symbolic,
        memory: checkers.resources.memory,
        sources: checkers.dir,
        extra: &symbolic.extra,
        module: &symbolic.module,
        constants: &symbolic.constants,
        init: asking.init,
        next: asking.next,
        invariants: &invariants,
        length: u32::try_from(asking.steps).unwrap_or(u32::MAX),
        disabled: asking.disabled,
    };
    ask(&run)
}

/// A judge of one run, given the text of its configuration: what TLC said of
/// it, and the output it printed.
type RunJudge<'a> = dyn FnMut(&str) -> Result<(Judged, String), FormalError> + 'a;

/// Judge a run by `judge`, given the text of its configuration, and, where
/// `config_text` gives the environment that waits and the run is refused,
/// again with events arriving at any moment, to tell the assumption broken
/// from a run the model does not have ([`under_arrival`]).
fn judge_assumed(
    config_text: &str,
    judge: &mut RunJudge<'_>,
) -> Result<(Judged, String), FormalError> {
    let (verdict, output) = judge(config_text)?;
    if !matches!(verdict, Judged::RefusedAt(_)) || !arrives_settled(config_text) {
        return Ok((verdict, output));
    }
    let (without, _) = judge(&arriving_anytime(config_text))?;
    Ok((under_arrival(verdict, without), output))
}

/// What Apalache reads of a run: the module it checks, the modules written
/// beside the sources, and the constants of its configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Symbolic {
    module: String,
    extra: Vec<(String, String)>,
    constants: String,
}

/// What Apalache reads of a run (`judging`): the trace module over the
/// module the declaration has Apalache read
/// ([`Judging::read_by_apalache`]), whose configuration's text is
/// `config_text`, the modules beside it, and its constants.
fn symbolic_run(judging: Judging<'_>, config_text: &str) -> Symbolic {
    let (module, config) = judging.read_by_apalache();
    let (carried, extra, config) = trace_run(judging, module, config, config_text);
    Symbolic {
        module: carried,
        extra,
        constants: super::models::constants_config(&config),
    }
}

/// `symbolic`, what Apalache reads of a run TLC accepted, with the module
/// that holds its trace module to the behaviour TLC printed in `tlc_output`
/// ([`witness::module`]) checked in its place, and the steps of that
/// behaviour; or why the behaviour is no witness of it. The variables are
/// the ones the modules written beside the sources declare, and the module
/// Apalache reads (`read`) and each it extends in `dir`; the aliases of
/// their types are read there and in the semantics.
fn witnessed(
    dir: &Path,
    read: &str,
    symbolic: Symbolic,
    tlc_output: &str,
) -> Result<(Symbolic, usize), String> {
    let behaviour = super::behaviour::read(tlc_output)?;
    let model = super::outside::module_text(dir, read)
        .ok_or_else(|| format!("{read}.tla cannot be read"))?;
    let declaring = {
        let mut texts: Vec<&str> = symbolic
            .extra
            .iter()
            .map(|(_, text)| text.as_str())
            .collect();
        texts.push(&model);
        texts.join("\n")
    };
    let semantics = document_model::SEMANTICS_MODULES
        .map(|(_, text)| text)
        .join("\n");
    let aliases = format!("{declaring}\n{semantics}");
    let variables = witness::variables(&declaring, &aliases)?;
    let (module, text) = witness::module(&symbolic.module, &behaviour, &variables)?;
    let steps = behaviour.states.len() - 1;
    let mut extra = symbolic.extra;
    extra.push((format!("{module}.tla"), text));
    let witnessed = Symbolic {
        module,
        extra,
        constants: symbolic.constants,
    };
    Ok((witnessed, steps))
}

/// Whether Apalache, run as `checkers` say, accepts a run (`judging`) as
/// TLC did, `tlc_output` what TLC printed when it accepted it: whether the
/// behaviour TLC printed, which is the whole run, is a behaviour of the module
/// the declaration has Apalache read, under the configuration it has it read
/// beside the manifest ([`witnessed`]). None where it is; otherwise why not
/// and what was printed of it.
fn apalache_accepts(
    checkers: Checkers<'_>,
    judging: Judging<'_>,
    tlc_output: &str,
) -> Result<Option<(String, String)>, FormalError> {
    let (read, read_config) = judging.read_by_apalache();
    let config_text = judging.environment(
        &std::fs::read_to_string(beside(checkers.dir, read_config)).unwrap_or_default(),
    );
    let symbolic = symbolic_run(judging, &config_text);
    let (symbolic, steps) = match witnessed(checkers.dir, read, symbolic, tlc_output) {
        Ok(witnessed) => witnessed,
        Err(why) => {
            return Ok(Some((
                format!(
                    "TLC accepts the run, and the behaviour it printed is no witness Apalache \
                     can be given: {why}"
                ),
                tlc_output.to_string(),
            )))
        }
    };
    let answer = apalache_asked(checkers, &symbolic, Asking::validation(steps), |run| {
        checkers.answers.apalache(run)
    })?;
    Ok(apalache_judged(answer.status, read, steps).map(|why| (why, answer.output)))
}

/// What is wrong with Apalache's answer to the behaviour of `steps` steps
/// TLC printed of a run it accepted, of the module `module`, or None where
/// Apalache accepted it too: it found the behaviour the whole run.
fn apalache_judged(status: i32, module: &str, steps: usize) -> Option<String> {
    match status {
        apalache::VIOLATED => None,
        apalache::HOLDS => Some(format!(
            "TLC accepts the run and Apalache does not: the behaviour of {steps} steps TLC \
             printed is no behaviour of {module} that is the whole run"
        )),
        other => Some(format!(
            "TLC accepts the run and Apalache did not judge it (status {other})"
        )),
    }
}

/// A recorded run Apalache alone judges (docs/adr/0156, D17): one that holds
/// an integer TLC cannot hold, its steps' values `steps`, read over the module
/// and the configuration the declaration has Apalache read, each behaviour of
/// at most `length` steps of `TraceNext`, by the Apalache of `checkers`.
#[derive(Clone, Copy)]
struct AlonePlan<'a> {
    checkers: Checkers<'a>,
    decl: &'a TraceDecl,
    trace: &'a RunTrace,
    steps: &'a [StepValues],
    unsaid: &'a [String],
    told: ToldCalls,
    length: usize,
}

/// The most steps of `TraceNext` a behaviour that is `trace` takes: each of
/// its steps, and before each event taken, internal or external, two of the
/// environment's (the calls the last macrostep left to make, and the event come
/// from outside or the delayed send come due), and one more.
fn alone_length(trace: &RunTrace) -> usize {
    let events = trace
        .steps
        .iter()
        .filter(|step| matches!(step, Step::Internal { .. } | Step::External { .. }))
        .count();
    trace.steps.len() + 2 * events + 1
}

/// Whether Apalache finds a behaviour of `plan`'s run, under the
/// configuration whose text is `config_text`, that explains each of its first
/// `stop` steps (a violation of [`WITHIN`]); none where it judged nothing,
/// with its status. What it printed, either way.
fn alone_reaches(
    plan: AlonePlan<'_>,
    config_text: &str,
    stop: usize,
) -> Result<(Result<bool, i32>, String), FormalError> {
    let written = |module: &str| {
        trace_module_to(module, plan.trace, plan.steps, plan.unsaid, plan.told, stop)
    };
    let judging = plan.decl.judging(plan.trace, &written);
    let checkers = plan.checkers;
    let symbolic = symbolic_run(judging, config_text);
    let asking = Asking::search(WITHIN, plan.length);
    let answer = apalache_asked(checkers, &symbolic, asking, |run| {
        checkers.answers.apalache(run)
    })?;
    let reached = match answer.status {
        apalache::VIOLATED => Ok(true),
        apalache::HOLDS => Ok(false),
        other => Err(other),
    };
    Ok((reached, answer.output))
}

/// Where a run of `len` steps is refused, given `reaches` (whether a
/// behaviour explains each of the first so many steps, which holds of fewer
/// where it holds of more): none where a behaviour explains it whole, else the
/// place of the first step none explains, found by halving, first on either
/// side of the place `hint` where the run is expected to be refused. An
/// error of `reaches` ends the search.
fn refusal<E>(
    len: usize,
    hint: Option<usize>,
    reaches: &mut dyn FnMut(usize) -> Result<bool, E>,
) -> Result<Option<usize>, E> {
    if reaches(len)? {
        return Ok(None);
    }
    // A behaviour explains the first `lo` steps, none the first `hi`.
    let (mut lo, mut hi) = (0, len);
    for probe in hint.into_iter().flat_map(|at| [at + 1, at]) {
        if lo < probe && probe < hi {
            if reaches(probe)? {
                lo = probe;
            } else {
                hi = probe;
            }
        }
    }
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if reaches(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(Some(lo))
}

/// Why a search of a run by Apalache alone stopped before its verdict: a
/// run of Apalache that failed, or one that judged nothing, by its status.
enum AloneStopped {
    Failed(FormalError),
    Unjudged(i32),
}

/// Judge `plan`'s run by Apalache alone, under the configuration whose text
/// is `config_text` with the cut withheld (`CutToTLC` FALSE): accepted where
/// a behaviour is the whole run, refused at the first step no behaviour
/// explains, the search starting about `hint`. What Apalache printed last.
fn judge_alone(
    plan: AlonePlan<'_>,
    config_text: &str,
    hint: Option<usize>,
) -> Result<(Judged, String), FormalError> {
    if !constants_of(config_text).contains_key(CUT_TO_TLC) {
        return Ok((
            Judged::NoVerdict(format!(
                "the run holds an integer TLC cannot hold, and its configuration gives no \
                 {CUT_TO_TLC} to withhold the cut by, so Apalache cannot judge it alone"
            )),
            String::new(),
        ));
    }
    let uncut = with_constant(config_text, CUT_TO_TLC, "FALSE");
    let mut printed = String::new();
    let mut reaches = |stop: usize| -> Result<bool, AloneStopped> {
        let (reached, output) = alone_reaches(plan, &uncut, stop).map_err(AloneStopped::Failed)?;
        printed = output;
        reached.map_err(AloneStopped::Unjudged)
    };
    let verdict = match refusal(plan.trace.steps.len(), hint, &mut reaches) {
        Ok(None) => Judged::Accepted,
        Ok(Some(at)) => Judged::RefusedAt(at),
        Err(AloneStopped::Unjudged(status)) => Judged::NoVerdict(format!(
            "Apalache answered {status}, which judges nothing of a run"
        )),
        Err(AloneStopped::Failed(error)) => return Err(error),
    };
    Ok((verdict, printed))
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

/// What is wrong with the verdict on a run altered at the place `at` of its
/// `what`s (a recorded run's steps, an observed run's observations), each
/// named by `named`; none where it is refused there. Refused later, the
/// altered one was explained, and says less than the judge needs.
fn refused_where_altered(
    verdict: Judged,
    at: usize,
    what: &str,
    original: &str,
    named: &dyn Fn(usize) -> String,
) -> Option<String> {
    match verdict {
        Judged::RefusedAt(found) if found == at => None,
        Judged::RefusedAt(found) => Some(format!(
            "refused at {} and not where it was altered: the altered {what} is explained, \
             so the {what} says less than the judge needs (docs/adr/0115, D4)",
            named(found)
        )),
        // A behaviour reaches the step altered, and the state it leaves breaks
        // an invariant the run is held to: the judge refuses the run there.
        Judged::Violated { at: found, .. } if found == at => None,
        Judged::Violated {
            invariant,
            at: found,
        } => Some(format!(
            "breaks {invariant} at {} and is not refused where it was altered: the altered \
             {what} is explained, so the {what} says less than the judge needs \
             (docs/adr/0115, D4)",
            named(found)
        )),
        Judged::ArrivalUnsettled(found) => Some(format!(
            "refused at {} for an event that came while the machine was not settled, \
             and not for the alteration",
            named(found)
        )),
        Judged::Accepted => Some(format!(
            "accepted: the judge takes a run the {original} one is not as a behaviour of the \
             model"
        )),
        Judged::NoVerdict(why) => Some(why),
    }
}

/// What is wrong with the verdict on a run declared to be refused at the place
/// `at` of its observations or its steps, each named by `named`; none where
/// it is refused there.
fn refused_as_declared(
    verdict: Judged,
    at: usize,
    named: &dyn Fn(usize) -> String,
) -> Option<String> {
    match verdict {
        Judged::RefusedAt(found) if found == at => None,
        Judged::RefusedAt(found) => Some(format!(
            "refused at {} and not at {}, where it is declared to be",
            named(found),
            named(at)
        )),
        Judged::ArrivalUnsettled(found) => Some(format!(
            "refused at {} for an event that came while the machine was not settled, and not \
             at {} for what was seen there",
            named(found),
            named(at)
        )),
        Judged::Violated {
            invariant,
            at: found,
        } => Some(format!(
            "breaks {invariant} at {}, and it is declared to be refused at {}: a behaviour of \
             the model makes it as far as that",
            named(found),
            named(at)
        )),
        Judged::Accepted => Some(format!(
            "accepted, and it is declared to be refused at {}: a behaviour of the model makes \
             what the manifest says none makes",
            named(at)
        )),
        Judged::NoVerdict(why) => Some(why),
    }
}

/// Why no behaviour makes the observation at `at` of `run` where it is a
/// send and the model of `types` tells none (docs/adr/0190, D4); nothing
/// more otherwise, a send of a model that tells its sends being refused as
/// a call is (docs/adr/0214, D11).
fn sent_out(run: &ObservedRun, at: usize, types: &observed::ModelTypes) -> &'static str {
    match run.observations.get(at) {
        Some(observation)
            if matches!(observation.observed, Observed::Send { .. }) && !types.tells_sends() =>
        {
            ": the model sends nothing out of the session, so no behaviour sends it \
             (docs/adr/0190, D4)"
        }
        _ => "",
    }
}

/// The checkers a manifest's runs are judged by, where, and what they have
/// answered so far in the judgement.
#[derive(Clone, Copy)]
struct Checkers<'a> {
    tools: tlc::Tools<'a>,
    symbolic: apalache::Tools<'a>,
    dir: &'a Path,
    resources: tlc::Resources,
    answers: &'a Answers,
}

/// How a run of a checker came by its answer: made, in the time the clock
/// gives, or answered by an identical run made before it in the same
/// judgement ([`Memo`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Took {
    Ran(Duration),
    Kept,
}

/// One run of a checker a judgement asked for: the checker, and how its
/// answer came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Asked {
    tool: &'static str,
    took: Took,
}

impl Asked {
    /// The run as a line of the report shows it: the checker and the time it
    /// took, or that an identical run answered it.
    fn shown(self) -> String {
        match self.took {
            Took::Ran(took) => format!("{} {:.1} s", self.tool, took.as_secs_f64()),
            Took::Kept => format!("{} answered by an identical run", self.tool),
        }
    }
}

/// The answers of one checker within one judgement, each kept under the key
/// of everything that decides it, so a run asked again is answered by the one
/// made. A run's answer is a function of what it is given (TLC's random
/// choices are fixed, `super::tlc`), and the lanes record the same run of a
/// document step for step, each lane's run a declaration of its own: without
/// it, every run of a checker is made once for each lane.
struct Memo<K, V> {
    kept: RefCell<BTreeMap<K, V>>,
}

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Self {
            kept: RefCell::new(BTreeMap::new()),
        }
    }
}

impl<K: Ord, V: Clone> Memo<K, V> {
    /// The answer kept under `key`, or else the answer of `run`, kept where
    /// `run` says it decided what was asked. A run that ended for want of
    /// what it was given, its memory or a signal that stopped it, decided
    /// nothing: a run given more may answer, so its answer is not kept.
    fn answer(
        &self,
        key: K,
        run: impl FnOnce() -> Result<(V, bool), FormalError>,
    ) -> Result<(V, Took), FormalError> {
        let kept = self.kept.borrow().get(&key).cloned();
        if let Some(value) = kept {
            return Ok((value, Took::Kept));
        }
        let started = Instant::now();
        let (value, decided) = run()?;
        let took = Took::Ran(started.elapsed());
        if decided {
            self.kept.borrow_mut().insert(key, value.clone());
        }
        Ok((value, took))
    }
}

/// Everything that decides what a run of TLC answers: the pinned tools, the
/// directory of the sources (every module there, which the judge never
/// writes, so within one judgement the directory names its modules), the
/// module checked, every module and the configuration written for it,
/// whether its graph is written, and the workers, which can change the
/// behaviour TLC prints of a violation and so the length Apalache is asked
/// of. Not the memory: a run that runs out of it is no answer
/// (`tlc::run`), so the memory decides only whether there is one. Not the
/// lane, which no trace module names ([`trace_module`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct TlcKey {
    java: PathBuf,
    jar: PathBuf,
    library: Option<PathBuf>,
    sources: PathBuf,
    module: String,
    config_name: String,
    config_text: String,
    extra: Vec<(String, String)>,
    graph: tlc::Graph,
    workers: NonZeroUsize,
}

impl TlcKey {
    fn of(run: &tlc::Run<'_>) -> Self {
        Self {
            java: run.tools.java.to_path_buf(),
            jar: run.tools.jar.to_path_buf(),
            library: run.tools.library.map(Path::to_path_buf),
            sources: run.sources.to_path_buf(),
            module: run.module.to_string(),
            config_name: run.config_name.to_string(),
            config_text: run.config_text.to_string(),
            extra: run.extra.to_vec(),
            graph: run.graph.clone(),
            workers: run.resources.workers,
        }
    }
}

/// Everything that decides what a run of Apalache answers: the pinned
/// Apalache and the Java runtime it runs on, the directory of the sources (as
/// a run of TLC's, [`TlcKey`]), every module written for it, the module
/// checked, its constants, where it starts, its step, the invariants, the
/// length of the search and what it does with a transition that cannot be
/// taken. Not the memory, for the reason a run of TLC's is
/// not: a run that runs out of it is not kept ([`apalache::exhausted`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ApalacheKey {
    tool: PathBuf,
    java_home: PathBuf,
    sources: PathBuf,
    extra: Vec<(String, String)>,
    module: String,
    constants: String,
    init: String,
    next: String,
    invariants: Vec<String>,
    length: u32,
    disabled: apalache::Disabled,
}

impl ApalacheKey {
    fn of(run: &apalache::Run<'_>) -> Self {
        Self {
            tool: run.tools.tool.to_path_buf(),
            java_home: run.tools.java_home.to_path_buf(),
            sources: run.sources.to_path_buf(),
            extra: run.extra.to_vec(),
            module: run.module.to_string(),
            constants: run.constants.to_string(),
            init: run.init.to_string(),
            next: run.next.to_string(),
            invariants: run.invariants.to_vec(),
            length: run.length,
            disabled: run.disabled,
        }
    }
}

/// The answers of the checkers within one judgement, and the runs asked for
/// since the last line of the report, which the next line shows.
#[derive(Default)]
struct Answers {
    tlc: Memo<TlcKey, (Judged, String)>,
    apalache: Memo<ApalacheKey, apalache::Answer>,
    asked: RefCell<Vec<Asked>>,
}

impl Answers {
    /// What the run of TLC `run` says of the run it judges, and what TLC
    /// printed: kept unless a signal ended it (a run that ran out of memory
    /// is no answer, `tlc::run`).
    fn tlc(&self, run: &tlc::Run<'_>) -> Result<(Judged, String), FormalError> {
        let (read, took) = self.tlc.answer(TlcKey::of(run), || {
            let answer = tlc::run(run)?;
            let decided = answer.status != tlc::ENDED_BY_SIGNAL;
            Ok(((judged(&answer), answer.output), decided))
        })?;
        self.note("TLC", took);
        Ok(read)
    }

    /// What the run of Apalache `run` answered: kept unless it ran out of
    /// what it was given ([`apalache::exhausted`]).
    fn apalache(&self, run: &apalache::Run<'_>) -> Result<apalache::Answer, FormalError> {
        let (answer, took) = self.apalache.answer(ApalacheKey::of(run), || {
            let answer = apalache::run(run)?;
            let decided = !apalache::exhausted(&answer);
            Ok((answer, decided))
        })?;
        self.note("Apalache", took);
        Ok(answer)
    }

    fn note(&self, tool: &'static str, took: Took) {
        self.asked.borrow_mut().push(Asked { tool, took });
    }

    /// The runs asked for since this was last asked.
    fn taken(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.asked.borrow_mut())
    }
}

/// `line` with the runs of the checkers `asked` for it, as the report shows
/// a judgement as it goes.
fn progress(line: &str, asked: &[Asked]) -> String {
    if asked.is_empty() {
        return line.to_string();
    }
    let runs: Vec<String> = asked.iter().map(|run| run.shown()).collect();
    format!("{line} [{}]", runs.join(", "))
}

/// The runs judged so far and what was wrong with them.
#[derive(Default)]
struct Tally {
    runs: usize,
    failures: Vec<String>,
}

impl Tally {
    /// Report the run `shown` judged: `ok` where nothing is wrong, and what
    /// is, with what the checker printed (`output`), otherwise. The line goes
    /// to `detail` as soon as it is reached, with the runs of the checkers
    /// `answers` was asked for it ([`progress`]), so a judgement cut off
    /// shows how far it came and which run took the time; `out` keeps it for
    /// the judgement's answer (`super::models::reported`).
    fn judged(
        &mut self,
        report: &mut Report<'_>,
        answers: &Answers,
        shown: &str,
        wrong: Option<String>,
        ok: &str,
        output: &str,
    ) {
        self.runs += 1;
        let line = match &wrong {
            None => format!("ok   {shown}: {ok}"),
            Some(why) => format!("FAIL {shown}: {why}"),
        };
        (report.detail)(&progress(&line, &answers.taken()));
        (report.out)(&line);
        if let Some(why) = wrong {
            (report.detail)(&tlc::reported(output, 25));
            self.failures.push(format!("{shown}: {why}"));
        }
    }
}

/// How a recorded run is judged: by TLC, then by Apalache as far as TLC's
/// behaviour; by Apalache alone where it holds an integer TLC cannot hold
/// (docs/adr/0156, D17); or by no checker where a step says a value that is
/// none of the model's.
enum RecordedJudge {
    Tlc,
    Alone,
    Unwritten,
}

/// The verdict on `trace`, a run `decl` declares or an alteration of it,
/// whose values `written` gives and whose model's steps tell the calls
/// `told` names (and `config_text` the text of the configuration TLC reads
/// it under), what was printed of it, and how it was judged; a refusal by
/// Apalache alone is looked for about `hint`.
fn judge_recorded(
    checkers: Checkers<'_>,
    decl: &TraceDecl,
    config_text: &str,
    trace: &RunTrace,
    told: ToldCalls,
    written: &Written,
    hint: Option<usize>,
) -> Result<(Judged, String, RecordedJudge), FormalError> {
    let (steps, past_tlc, unsaid) = match written {
        Written::Values {
            steps,
            past_tlc,
            unsaid,
        } => (steps.as_slice(), *past_tlc, unsaid.as_slice()),
        Written::NoValueAt(at, why) => {
            return Ok((
                Judged::RefusedAt(*at),
                why.clone(),
                RecordedJudge::Unwritten,
            ))
        }
    };
    let module_of = |module: &str| trace_module(module, trace, steps, unsaid, told);
    let judging = decl.judging(trace, &module_of);
    if past_tlc {
        let plan = AlonePlan {
            checkers,
            decl,
            trace,
            steps,
            unsaid,
            told,
            length: alone_length(trace),
        };
        let (_, read_config) = judging.read_by_apalache();
        let read_text = judging.environment(
            &std::fs::read_to_string(beside(checkers.dir, read_config)).unwrap_or_default(),
        );
        let (verdict, output) =
            judge_assumed(&read_text, &mut |text| judge_alone(plan, text, hint))?;
        return Ok((verdict, output, RecordedJudge::Alone));
    }
    let (verdict, output) =
        judge_assumed(config_text, &mut |text| judge_run(checkers, judging, text))?;
    Ok((verdict, output, RecordedJudge::Tlc))
}

/// Judge one recorded run and its altered runs.
fn check_recorded(
    checkers: Checkers<'_>,
    decl: &TraceDecl,
    manifest: &str,
    report: &mut Report<'_>,
    tally: &mut Tally,
) -> Result<(), FormalError> {
    let dir = checkers.dir;
    let name = &decl.trace;
    let declaration = |problem: String| FormalError::Declaration {
        manifest: manifest.to_string(),
        problems: vec![format!("{name}: {problem}")],
    };
    let trace_text = std::fs::read_to_string(beside(dir, name)).unwrap_or_default();
    let config_text = with_arrival(
        &std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default(),
        decl.arrived_settled(),
    );
    let trace = RunTrace::from_json(&trace_text).map_err(|e| declaration(e.to_string()))?;
    let model = recorded_model(dir, &decl.module).map_err(declaration)?;
    let told = ToldCalls::of(&model.types);
    let written = step_values(&model, &trace).map_err(declaration)?;
    if let (Some(part), Some(at)) = (&decl.without, decl.refused_at) {
        let (verdict, output, _) = judge_recorded(
            checkers,
            decl,
            &config_text,
            &trace,
            told,
            &written,
            Some(at),
        )?;
        let named = |step: usize| step_named(&trace, step);
        let wrong = refused_as_declared(verdict, at, &named);
        let ok = format!("refused at {} without {part}, as declared", named(at));
        tally.judged(
            report,
            checkers.answers,
            &format!("{name} without {part}"),
            wrong,
            &ok,
            &output,
        );
        return Ok(());
    }
    let (verdict, output, judge) =
        judge_recorded(checkers, decl, &config_text, &trace, told, &written, None)?;
    let mut shown_output = output.clone();
    let wrong = match (verdict, &judge) {
        (Judged::Accepted, RecordedJudge::Tlc) => {
            let Written::Values { steps, unsaid, .. } = &written else {
                unreachable!("TLC judges only a run whose values are written")
            };
            let module_of = |module: &str| trace_module(module, &trace, steps, unsaid, told);
            apalache_accepts(checkers, decl.judging(&trace, &module_of), &output)?.map(
                |(why, printed)| {
                    shown_output = printed;
                    why
                },
            )
        }
        (Judged::Accepted, _) => None,
        (Judged::RefusedAt(at), RecordedJudge::Unwritten) => Some(format!(
            "the run of the lane {} is no behaviour of {}: at {}, {output}",
            trace.lane,
            decl.module,
            step_named(&trace, at)
        )),
        (Judged::RefusedAt(at), _) => Some(format!(
            "the run of the lane {} is no behaviour of {}: no step of the model explains {}",
            trace.lane,
            decl.module,
            step_named(&trace, at)
        )),
        (Judged::Violated { invariant, at }, _) => Some(format!(
            "the run of the lane {} breaks {invariant} of {} at {}",
            trace.lane,
            decl.module,
            step_named(&trace, at)
        )),
        (Judged::ArrivalUnsettled(at), _) => Some(format!(
            "the run of the lane {} breaks the assumption {ARRIVAL_SETTLED} of {}: an \
             event came from outside, or a delayed send came due, while the machine was \
             not settled, before {}, so the run is judged no further",
            trace.lane,
            decl.module,
            step_named(&trace, at)
        )),
        (Judged::NoVerdict(why), _) => Some(why),
    };
    let ok = match judge {
        RecordedJudge::Alone => format!(
            "a behaviour of {} ({} steps), to Apalache alone, the cut withheld: it holds an \
             integer TLC cannot hold",
            decl.module,
            trace.steps.len()
        ),
        _ => format!(
            "a behaviour of {} ({} steps), to TLC and to Apalache",
            decl.module,
            trace.steps.len()
        ),
    };
    tally.judged(report, checkers.answers, name, wrong, &ok, &shown_output);
    for altered in &decl.altered {
        let shown_alteration = format!(
            "{name} with steps[{}] `{}` altered",
            altered.step, altered.field
        );
        let altered_trace = altered_run(&trace_text, altered).map_err(declaration)?;
        let written = step_values(&model, &altered_trace).map_err(declaration)?;
        let (verdict, output, _) = judge_recorded(
            checkers,
            decl,
            &config_text,
            &altered_trace,
            told,
            &written,
            Some(altered.step),
        )?;
        let wrong = refused_where_altered(verdict, altered.step, "step", "recorded", &|at| {
            step_named(&altered_trace, at)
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

/// Judge one observed run and its altered runs, or the observed run declared
/// to be refused (docs/adr/0190).
fn check_observed(
    checkers: Checkers<'_>,
    decl: &ObservedDecl,
    manifest: &str,
    report: &mut Report<'_>,
    tally: &mut Tally,
) -> Result<(), FormalError> {
    let dir = checkers.dir;
    let name = &decl.trace;
    let declaration = |problem: String| FormalError::Declaration {
        manifest: manifest.to_string(),
        problems: vec![format!("{name}: {problem}")],
    };
    let run_text = std::fs::read_to_string(beside(dir, name)).unwrap_or_default();
    let config_text = std::fs::read_to_string(beside(dir, &decl.config)).unwrap_or_default();
    let run = ObservedRun::from_json(&run_text).map_err(|e| declaration(e.to_string()))?;
    let model =
        observed_model(dir, &decl.module, &decl.config, &config_text).map_err(declaration)?;
    let values = observed::values(&run, &model.types).map_err(declaration)?;
    let instances = model.types.tells_instance_sends();
    let written =
        |module: &str| observed::observed_module(module, &run, &values, model.tick, instances);
    let judging = decl.judging(&written, observed::receives(&run));
    let (verdict, output) =
        judge_assumed(&config_text, &mut |text| judge_run(checkers, judging, text))?;
    let named = |at: usize| observed::named(&run, at);
    let mut shown_output = output.clone();
    let (wrong, ok) = match decl.refused_at {
        Some(at) => (
            refused_as_declared(verdict, at, &named),
            format!("refused at {}, as declared", named(at)),
        ),
        None => {
            let wrong = match verdict {
                Judged::Accepted => {
                    apalache_accepts(checkers, judging, &output)?.map(|(why, printed)| {
                        shown_output = printed;
                        why
                    })
                }
                Judged::RefusedAt(at) => Some(format!(
                    "what {} saw is no behaviour of {}: no behaviour makes {}{}",
                    run.observer,
                    decl.module,
                    named(at),
                    sent_out(&run, at, &model.types)
                )),
                Judged::Violated { invariant, at } => Some(format!(
                    "what {} saw breaks {invariant} of {} at {}",
                    run.observer,
                    decl.module,
                    named(at)
                )),
                Judged::ArrivalUnsettled(at) => Some(format!(
                    "what {} saw breaks the assumption {ARRIVAL_SETTLED} of {}: an event came \
                     from outside, or a delayed send came due, while the machine was not \
                     settled, before {}, so the run is judged no further",
                    run.observer,
                    decl.module,
                    named(at)
                )),
                Judged::NoVerdict(why) => Some(why),
            };
            let ok = format!(
                "made by a behaviour of {} ({} observations), to TLC and to Apalache",
                decl.module,
                run.observations.len()
            );
            (wrong, ok)
        }
    };
    tally.judged(report, checkers.answers, name, wrong, &ok, &shown_output);
    for altered in &decl.altered {
        let shown_alteration = format!(
            "{name} with observations[{}] `{}` altered",
            altered.observation, altered.field
        );
        let altered_observed = observed::altered_run(&run_text, altered).map_err(declaration)?;
        let values = observed::values(&altered_observed, &model.types).map_err(declaration)?;
        let written = |module: &str| {
            observed::observed_module(module, &altered_observed, &values, model.tick, instances)
        };
        let judging = decl.judging(&written, observed::receives(&altered_observed));
        let (verdict, output) =
            judge_assumed(&config_text, &mut |text| judge_run(checkers, judging, text))?;
        let wrong = refused_where_altered(
            verdict,
            altered.observation,
            "observation",
            "observed",
            &|at| observed::named(&altered_observed, at),
        );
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

/// The unit of a judgement in parts that holds the runs of `module` judged
/// under `config` ([`shard_runs`]).
fn unit_of(module: &str, config: &str) -> UnitName {
    (module.to_string(), config.to_string())
}

/// The model and the configuration of every run `manifest` declares, recorded,
/// observed, of a door, of a link table and of events, one triple per run in
/// the manifest's order, with what the run weighs in a plan of parts
/// ([`shard_runs`]): one for a run Apalache validates, none for a door's, a
/// link table's or an event run, which TLC alone judges.
fn runs_declared(manifest: &Manifest) -> impl Iterator<Item = (&str, &str, u64)> {
    let recorded = manifest
        .traces
        .iter()
        .map(|decl| (decl.module.as_str(), decl.config.as_str(), 1));
    let observed = manifest
        .observed
        .iter()
        .map(|decl| (decl.module.as_str(), decl.config.as_str(), 1));
    let doors = manifest
        .doors
        .iter()
        .map(|decl| (decl.module.as_str(), decl.config.as_str(), 0));
    let links = manifest
        .links
        .iter()
        .map(|decl| (decl.module.as_str(), decl.config.as_str(), 0));
    let events = manifest
        .events
        .iter()
        .map(|decl| (decl.module.as_str(), decl.config.as_str(), 0));
    recorded
        .chain(observed)
        .chain(doors)
        .chain(links)
        .chain(events)
}

/// Every unit of `manifest` once, each with its weight, the most any of its
/// runs weighs, and the key that orders units of one weight ([`shard_runs`]
/// says what a unit is and what it weighs).
fn units_of(manifest: &Manifest) -> Vec<(u64, String, UnitName)> {
    let mut weights: BTreeMap<UnitName, u64> = BTreeMap::new();
    for (module, config, weight) in runs_declared(manifest) {
        let unit = weights.entry(unit_of(module, config)).or_default();
        *unit = (*unit).max(weight);
    }
    weights
        .into_iter()
        .map(|(unit, weight)| (weight, format!("{}/{}", unit.0, unit.1), unit))
        .collect()
}

/// The units each of `count` parts of a judgement of `manifest` takes, each
/// the module of a model and one of its configurations ([`UnitName`]), spread
/// by [`shards::plan`] as the parts of a models manifest are.
///
/// A unit is every run, recorded, observed, of a door, of a link's table or of events, of that
/// model judged under that configuration, each with its altered runs. The lanes record the same run of
/// a document, each a declaration of its own, and a judgement makes each run of
/// a checker once for everything that decides it (`Answers`): a plan that put
/// the lanes' runs of one document in parts of their own would make the same
/// runs of TLC and of Apalache once in each. So a part makes them once, as a
/// judgement whole does. A unit of a document weighs one: what it costs is
/// Apalache's validation of the behaviour TLC printed of its run, which follows
/// no count the manifest records. A unit of a door's runs alone weighs none:
/// TLC alone judges them, in a second or two, so they ride in a part beside a
/// document's and take no part of their own. Measured 2026-12-06 on build machines (Apalache
/// 0.63.0), one run of a document alone, it took about 400 s for
/// `W3CTest388`, 530 to 1300 s for `W3CTest570`, 180 to 290 s for
/// `W3CTest403c`, 93 to 125 s for `StaticOverflow`, 296 to 407 s for
/// `StaticWrappingCounter` and 150 to 210 s for `StaticHostCall`, where a run
/// of TLC takes a second or two.
pub fn shard_runs(manifest: &Manifest, count: usize) -> Result<Vec<Vec<UnitName>>, String> {
    shards::plan(units_of(manifest), count)
}

/// The units a judgement takes: every unit where `shard` names no part
/// (`None`), or else the units of the part `shard` (`(k, N)`) names.
fn taken_units(
    manifest: &Manifest,
    shard: Option<(usize, usize)>,
) -> Result<Option<BTreeSet<UnitName>>, String> {
    let Some((index, count)) = shard else {
        return Ok(None);
    };
    let part = shards::part(shard_runs(manifest, count)?, (index, count))?;
    Ok(Some(part.into_iter().collect()))
}

/// The line of the report that says which part a judgement took: the part, and
/// how many of the runs `manifest` declares are of its units `part`.
fn shard_shown(
    manifest: &Manifest,
    (index, count): (usize, usize),
    part: &BTreeSet<UnitName>,
) -> String {
    let taken = runs_declared(manifest)
        .filter(|&(module, config, _)| part.contains(&unit_of(module, config)))
        .count();
    let declared = runs_declared(manifest).count();
    format!("shard {index} of {count}, {taken} of {declared} run(s)")
}

/// Check every run `manifest_path` declares, against the models beside it, as
/// it declares them. Each run's line goes to `report` as it is judged. Each
/// run of TLC is given the `resources` the judge was, and each run of
/// Apalache their memory, one run after another. Where `shard` names a part
/// (`(k, N)`), the runs of that part alone are judged ([`shard_runs`]), after
/// the whole manifest's declaration.
pub fn check(
    manifest_path: &Path,
    resources: tlc::Resources,
    shard: Option<(usize, usize)>,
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
    let mine = taken_units(&manifest, shard).map_err(|problem| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    })?;
    if let (Some(named), Some(part)) = (shard, &mine) {
        (report.out)(&shard_shown(&manifest, named, part));
    }
    let taken = |module: &str, config: &str| {
        mine.as_ref()
            .is_none_or(|part| part.contains(&unit_of(module, config)))
    };
    let pins = toolchain::pinned();
    // A model beside the traces, or in a library an event run reads, that
    // extends Apalache is read with the pinned Apalache's module, as the
    // models judge reads it.
    let reads_apalache = super::models::modules_extend_apalache(dir)
        || manifest
            .events
            .iter()
            .flat_map(|decl| &decl.library)
            .any(|library| super::models::modules_extend_apalache(&beside(dir, library)));
    let admitted = tlc::Admitted::pinned(&pins, reads_apalache)?;
    // Every run TLC accepts is asked of Apalache too, at the same length.
    let apalache_tool = toolchain::admitted_apalache(&pins.apalache)?;
    // Each run of a checker is made once for what decides it: the lanes'
    // runs of one document ask the same runs.
    let answers = Answers::default();
    let checkers = Checkers {
        tools: admitted.tools(),
        symbolic: apalache::Tools {
            tool: &apalache_tool,
            java_home: admitted.java_home(),
        },
        dir,
        resources,
        answers: &answers,
    };
    let mut tally = Tally::default();
    for decl in &manifest.traces {
        if taken(&decl.module, &decl.config) {
            check_recorded(checkers, decl, &shown, report, &mut tally)?;
        }
    }
    for decl in &manifest.observed {
        if taken(&decl.module, &decl.config) {
            check_observed(checkers, decl, &shown, report, &mut tally)?;
        }
    }
    for decl in &manifest.doors {
        if taken(&decl.module, &decl.config) {
            door::check_door(checkers, decl, &shown, report, &mut tally)?;
        }
    }
    for decl in &manifest.links {
        if taken(&decl.module, &decl.config) {
            link::check_link(checkers, decl, &shown, report, &mut tally)?;
        }
    }
    for decl in &manifest.events {
        if taken(&decl.module, &decl.config) {
            events::check_events(checkers, decl, &shown, report, &mut tally)?;
        }
    }
    if !tally.failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown,
            runs: tally.runs,
            failures: tally.failures,
        });
    }
    (report.out)(
        "every run is a behaviour of its model, every observed run is made by one or refused \
         where it is declared to be, every door's, every link table's and every event run is \
         one or refused where it is declared to be, and every altered run is refused",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::tlc::said;
    use serde_json::json;

    const RUN: &str = r#"{
  "version": 3,
  "lane": "rust",
  "steps": [
    {"kind": "start", "entered": ["s0", "s01"], "configuration": ["s0", "s01"], "datamodel": null, "called": []},
    {"kind": "internal", "event": "go.on", "data": null, "fired": [{"source": "s0", "index": 1}], "exited": ["s01", "s0"], "entered": ["pass"], "configuration": ["pass"], "datamodel": null, "called": []},
    {"kind": "stop", "exited": ["pass"], "outcome": "pass", "datamodel": null, "called": []}
  ]
}
"#;

    /// The model the runs of these tests are of: the events `go.on` and
    /// `request.new`, of no data, no call, and a document whose variables no
    /// lane writes.
    fn plain_model() -> RecordedModel {
        RecordedModel {
            data: Snowcat::Fun(Box::new(Snowcat::Str), Box::new(Snowcat::Int)),
            types: observed::ModelTypes {
                call: Snowcat::Str,
                event: Snowcat::Variants(vec![
                    (document_model::event_tag("go.on"), Snowcat::Unit),
                    (document_model::event_tag("request.new"), Snowcat::Unit),
                ]),
            },
            saved: false,
        }
    }

    /// The values of `trace`, a run of [`plain_model`].
    fn values_of(trace: &RunTrace) -> Vec<StepValues> {
        match step_values(&plain_model(), trace).expect("a run the judge reads") {
            Written::Values { steps, .. } => steps,
            Written::NoValueAt(at, why) => panic!("no value at steps[{at}]: {why}"),
        }
    }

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
        let values = values_of(&trace);
        let written = |module: &str| trace_module(module, &trace, &values, &[], ToldCalls::Host);
        let (carried, extra, config) =
            trace_run(decl.judging(&trace, &written), "M", "M.cfg", CONFIG);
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
        let (carried, extra, config) =
            trace_run(decl.judging(&trace, &written), "M", "M.cfg", CONFIG);
        assert_eq!(carried, "MTrace");
        assert_eq!(extra.len(), 1);
        assert_eq!(config, trace_config(CONFIG));
    }

    /// The fixture's run declared holding under `M.cfg`, which keeps the part
    /// `AdditionChecked` in, and refused at steps[1] under `M.wraps.cfg`,
    /// which takes it out and differs in nothing else.
    fn without_fixture() -> (Fixture, Value) {
        let fixture = Fixture::new();
        let whole = CONFIG.replace(
            "    MaxOutside = 0\n",
            "    MaxOutside = 0\n    AdditionChecked = TRUE\n",
        );
        fixture.put("M.cfg", &whole);
        fixture.put("M.wraps.cfg", &whole.replace("= TRUE", "= FALSE"));
        let mut manifest = fixture.manifest();
        manifest["traces"]
            .as_array_mut()
            .expect("a list")
            .push(json!({
                "trace": "traces/M.rust.json", "module": "M", "config": "M.wraps.cfg",
                "without": "AdditionChecked", "refused_at": 1,
            }));
        (fixture, manifest)
    }

    /// docs/adr/0156, D17. Turns red if a run declared to be refused without a
    /// part is refused by the declaration, or one may name a step past the
    /// run, carry altered runs or name one of its two keys alone.
    #[test]
    fn a_run_declared_refused_without_a_part_names_a_step_and_is_altered_no_more() {
        let (fixture, manifest) = without_fixture();
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
        let mut wrong = manifest.clone();
        wrong["traces"][1]["refused_at"] = json!(9);
        one_problem(
            &fixture.declared(&wrong),
            "refused_at 9 names no step: the run has 3",
        );
        let mut wrong = manifest.clone();
        wrong["traces"][1]["altered"] =
            json!([{"step": 1, "kind": "internal", "field": "event", "value": "go"}]);
        one_problem(
            &fixture.declared(&wrong),
            "a run declared to be refused without AdditionChecked has no altered run",
        );
        let mut wrong = manifest.clone();
        wrong["traces"][1]
            .as_object_mut()
            .expect("a declaration")
            .remove("refused_at");
        one_problem(
            &fixture.declared(&wrong),
            "names both the part taken out (`without`) and the step it is refused at",
        );
        let mut wrong = manifest;
        wrong["traces"][1]["symbolic"] = json!({"module": "M", "config": "M.cfg"});
        let problems = fixture.declared(&wrong);
        assert!(
            problems.iter().any(|p| p.contains(
                "a run declared to be refused without AdditionChecked names no symbolic"
            )),
            "{problems:?}"
        );
    }

    /// docs/adr/0156, D17. Turns red if a refusal without a part is declared
    /// with no holding run of the same model beside it, or under a
    /// configuration that keeps the part in or changes more than it, or twice.
    #[test]
    fn a_run_refused_without_a_part_holds_under_a_configuration_that_differs_in_it_alone() {
        let (fixture, manifest) = without_fixture();
        let mut alone = manifest.clone();
        alone["traces"].as_array_mut().expect("a list").remove(0);
        one_problem(
            &fixture.declared(&alone),
            "declared to be refused without AdditionChecked and declared holding nowhere",
        );
        let mut kept = manifest.clone();
        kept["traces"][1]["config"] = json!("M.cfg");
        one_problem(
            &fixture.declared(&kept),
            "M.cfg and M.cfg do not give AdditionChecked two values",
        );
        fixture.put(
            "M.more.cfg",
            &CONFIG.replace(
                "    MaxOutside = 0\n",
                "    MaxOutside = 1\n    AdditionChecked = FALSE\n",
            ),
        );
        let mut more = manifest.clone();
        more["traces"][1]["config"] = json!("M.more.cfg");
        one_problem(
            &fixture.declared(&more),
            "M.more.cfg gives ['MaxOutside'] other values than M.cfg",
        );
        let mut twice = manifest;
        let refused = twice["traces"][1].clone();
        twice["traces"]
            .as_array_mut()
            .expect("a list")
            .push(refused);
        one_problem(&fixture.declared(&twice), "declared twice");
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
        let module = trace_module("M", &trace, &values_of(&trace), &[], ToldCalls::Host);
        assert!(module.starts_with("---- MODULE MTrace ----"), "{module}");
        assert!(module.contains("EXTENDS M\n"));
        assert!(module.contains(
            r#"[kind |-> "start", event |-> DocNoEvent, fired |-> <<>>, exited |-> <<>>, entered |-> << "s0", "s01" >>, configuration |-> {"s0", "s01"}, outcome |-> None, stated |-> FALSE, datamodel |-> DocData0, called |-> <<>>]"#
        ), "{module}");
        assert!(module.contains(
            r#"[kind |-> "internal", event |-> Variant("Ev_go_2eon", UNIT), fired |-> << << "s0", 1 >> >>, exited |-> << "s01", "s0" >>, entered |-> << "pass" >>, configuration |-> {"pass"}, outcome |-> None, stated |-> FALSE, datamodel |-> DocData0, called |-> <<>>]"#
        ), "{module}");
        assert!(module.contains(
            r#"[kind |-> "stop", event |-> DocNoEvent, fired |-> <<>>, exited |-> << "pass" >>, entered |-> <<>>, configuration |-> {}, outcome |-> "pass", stated |-> FALSE, datamodel |-> DocData0, called |-> <<>>]"#
        ), "{module}");
        assert!(module.contains(&format!("{UNFINISHED} == traceCursor <= Len(TraceSteps)")));
        assert!(module.trim_end().ends_with("===="));
        // Apalache reads the module as TLC does: no recursion, the cursor typed.
        assert!(!module.contains("RECURSIVE"), "{module}");
        assert!(
            module.contains("    IN FoldSeqLeftStrict(Row, <<>>, fs)\n"),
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
            r#"{"version": 3, "lane": "c11", "steps": [
                {"kind": "start", "entered": ["s1"], "configuration": ["s1"], "datamodel": null, "called": []},
                {"kind": "internal", "event": "request.new", "data": null, "fired": [{"source": "s1", "index": 0}], "exited": ["s1"], "entered": ["s2"], "configuration": ["s2"], "datamodel": null, "called": []},
                {"kind": "stop", "exited": ["s2"], "outcome": null, "datamodel": null, "called": []}
            ]}"#,
        )
        .expect("a run");
        let module = trace_module("M", &run, &values_of(&run), &[], ToldCalls::Host);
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

    /// A run says the calls of the host each step made and, of a document
    /// whose lanes write its variables, the datamodel after it
    /// (docs/adr/0156, D17): each step is held to what `told` says of its
    /// exits, rows and entries, to the calls it says, and to the datamodel
    /// where it says one. Turns red if a step is held to `told` whole, or no
    /// longer to its calls, or to a datamodel the run does not say.
    #[test]
    fn a_step_is_held_to_the_calls_and_the_datamodel_it_says() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let module = trace_module("M", &trace, &values_of(&trace), &[], ToldCalls::Host);
        assert_eq!(
            module
                .matches("       /\\ TraceSaid(told') = TraceTold(s)\n")
                .count(),
            3,
            "{module}"
        );
        assert!(!module.contains("/\\ told' = TraceTold(s)"), "{module}");
        assert_eq!(
            module.matches("       /\\ TraceData(s)\n").count(),
            5,
            "{module}"
        );
        assert!(
            module.contains(
                "TraceData(s) ==\n    /\\ told'.called = s.called\n    /\\ s.stated => datamodel' = s.datamodel\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceSaid(t) == [exited |-> t.exited, fired |-> t.fired, entered |-> t.entered]"
            ),
            "{module}"
        );
        assert!(!module.contains("TraceHostCalls"), "{module}");
    }

    /// docs/adr/0214, D11: a run says the calls of the host a step made and
    /// not the sends out of the session, so a step of a model that tells its
    /// sends among its calls is held to the host's calls among them, in the
    /// order told, and the sends are left out. Turns red if such a step is
    /// held to every call it told, a send is kept among the host's calls, a
    /// call of the host is dropped or the calls are reordered.
    #[test]
    fn a_step_of_a_model_that_sends_is_held_to_the_host_calls_it_told() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let module = trace_module("M", &trace, &values_of(&trace), &[], ToldCalls::WithSends);
        assert!(
            module.contains(
                "\\* @type: Seq($call) => Seq($call);\nTraceHostCalls(traceCalls) ==\n    LET \
                 \\* @type: (Seq($call), $call) => Seq($call);\n        \
                 TraceKeptHost(traceKept, traceCall) ==\n            IF VariantTag(traceCall) = \
                 \"Send\" THEN traceKept ELSE Append(traceKept, traceCall)\n    IN \
                 FoldSeqLeftStrict(TraceKeptHost, <<>>, traceCalls)\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceData(s) ==\n    /\\ TraceHostCalls(told'.called) = s.called\n    /\\ \
                 s.stated => datamodel' = s.datamodel\n"
            ),
            "{module}"
        );
        assert!(
            module.find("TraceHostCalls(traceCalls) ==") < module.find("TraceData(s) =="),
            "{module}"
        );
        let types = observed::ModelTypes {
            call: snowcat::parse_type(&format!(
                "{}(UNIT) | {}({{to: Str, via: Str, event: $event}})",
                document_model::call_tag("log"),
                document_model::SEND_TAG
            ))
            .expect("a type"),
            event: Snowcat::Str,
        };
        assert_eq!(ToldCalls::of(&types), ToldCalls::WithSends);
        assert_eq!(ToldCalls::of(&saved_model().types), ToldCalls::Host);
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S17: a send to an
    /// instance of an open machine is no call a run says either, so a step of
    /// a model that tells one is held to the host's calls without it. Turns
    /// red if a send to an instance is kept among the host's calls, or a model
    /// that tells one is read as telling none.
    #[test]
    fn a_step_of_a_model_that_sends_to_an_instance_is_held_to_the_host_calls() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let module = trace_module(
            "M",
            &trace,
            &values_of(&trace),
            &[],
            ToldCalls::WithInstanceSends,
        );
        assert!(
            module.contains(
                "IF VariantTag(traceCall) \\in {\"Send\", \"SendInstance\"} THEN traceKept ELSE \
                 Append(traceKept, traceCall)"
            ),
            "{module}"
        );
        let types = observed::ModelTypes {
            call: snowcat::parse_type(&format!(
                "{}(UNIT) | {}({{machine: Str, instance: Seq(Int), event: $event}})",
                document_model::call_tag("log"),
                document_model::SEND_INSTANCE_TAG
            ))
            .expect("a type"),
            event: Snowcat::Str,
        };
        assert_eq!(ToldCalls::of(&types), ToldCalls::WithInstanceSends);
    }

    /// The types a saved model's tests give their datamodel, their events and
    /// their calls.
    fn saved_model() -> RecordedModel {
        let read = |text: &str| snowcat::parse_type(text).expect("a type");
        RecordedModel {
            data: read("{count: Int, big: Int}"),
            types: observed::ModelTypes {
                call: read(&format!(
                    "{}({{line: Seq(Int)}})",
                    document_model::call_tag("log")
                )),
                event: read(&format!(
                    "{}({{amount: Int}}) | {}(UNIT)",
                    document_model::event_tag("go.on"),
                    document_model::event_tag("stop")
                )),
            },
            saved: true,
        }
    }

    /// A run of [`saved_model`] whose last datamodel holds `big`, the
    /// argument of its call `line`.
    fn saved_run(big: &str, line: &str) -> String {
        format!(
            r#"{{"version": 3, "lane": "rust", "steps": [
                {{"kind": "start", "entered": ["s"], "configuration": ["s"], "datamodel": {{"count": 0, "big": "0"}}, "called": []}},
                {{"kind": "external", "event": "go.on", "data": {{"amount": 3}}, "fired": [{{"source": "s", "index": 0}}], "exited": ["s"], "entered": ["s"], "configuration": ["s"], "datamodel": {{"count": 3, "big": {big}}}, "called": [{{"name": "log", "arguments": {{"line": {line}}}}}]}},
                {{"kind": "stop", "exited": ["s"], "outcome": null, "datamodel": {{"count": 3, "big": {big}}}, "called": []}}
            ]}}"#
        )
    }

    /// Each step's data are the model's values of the types it gives them
    /// (docs/adr/0156, D17): the datamodel a record, a 64-bit integer read
    /// from the text of its digits, the event the variant of its data, and a
    /// text the sequence of its code points, U+1F600 one point and not the
    /// two units UTF-16 writes it in. Turns red if a step's datamodel, its
    /// event's data or its calls are dropped, or a text is read by its units.
    #[test]
    fn a_step_says_its_data_as_the_models_values() {
        let trace = RunTrace::from_json(&saved_run("\"9007199254740993\"", "\"a\\ud83d\\ude00\""))
            .expect("a run");
        let Ok(Written::Values {
            steps, past_tlc, ..
        }) = step_values(&saved_model(), &trace)
        else {
            panic!("a run the judge reads");
        };
        assert!(past_tlc, "a 64-bit integer is past TLC's");
        assert_eq!(steps[0].event, "DocNoEvent");
        assert_eq!(
            steps[0].datamodel.as_deref(),
            Some("[count |-> 0, big |-> 0]")
        );
        assert_eq!(steps[0].called, "<<>>");
        assert_eq!(steps[1].event, r#"Variant("Ev_go_2eon", [amount |-> 3])"#);
        assert_eq!(
            steps[1].datamodel.as_deref(),
            Some("[count |-> 3, big |-> 9007199254740993]")
        );
        assert_eq!(
            steps[1].called,
            r#"<< Variant("Call_log", [line |-> << 97, 128512 >>]) >>"#
        );
        let module = trace_module("M", &trace, &steps, &[], ToldCalls::Host);
        assert!(
            module
                .contains("stated |-> TRUE, datamodel |-> [count |-> 3, big |-> 9007199254740993]"),
            "{module}"
        );
        let held = RunTrace::from_json(&saved_run("\"5\"", "\"a\"")).expect("a run");
        let Ok(Written::Values { past_tlc, .. }) = step_values(&saved_model(), &held) else {
            panic!("a run the judge reads");
        };
        assert!(!past_tlc, "an integer of 32 bits is TLC's");
    }

    /// docs/adr/0214, S12: a field of the model's own, the session's id
    /// here, is no variable a run says, so a step's datamodel is the model's
    /// start with each field the run says, and the trace module keeps the
    /// model's value of its own field where it holds the datamodel to the
    /// run's. A run that says the field, or leaves out one it does say, is
    /// no value of the model's. Turns red if the own field is written from
    /// the run or compared with it, if a field the run says is dropped, or
    /// if a datamodel of the wrong fields is read.
    #[test]
    fn a_step_is_held_to_the_datamodel_over_the_fields_a_run_says() {
        let own = document_model::SESSION_DATA;
        let model = RecordedModel {
            data: snowcat::parse_type(&format!("{{count: Int, big: Int, {own}: Seq(Int)}}"))
                .expect("a type"),
            ..saved_model()
        };
        let trace = RunTrace::from_json(&saved_run("\"5\"", "\"a\"")).expect("a run");
        let Ok(Written::Values { steps, unsaid, .. }) = step_values(&model, &trace) else {
            panic!("a run the judge reads");
        };
        assert_eq!(unsaid, [own.to_string()]);
        assert_eq!(
            steps[1].datamodel.as_deref(),
            Some(format!("[{DOCUMENT_PREFIX}Data0 EXCEPT !.count = 3, !.big = 5]").as_str())
        );
        let module = trace_module("M", &trace, &steps, &unsaid, ToldCalls::Host);
        assert!(
            module.contains(&format!(
                "    /\\ s.stated => datamodel' = [s.datamodel EXCEPT !.{own} = datamodel'.{own}]\n"
            )),
            "{module}"
        );
        let said = saved_run("\"5\"", "\"a\"").replace(
            "\"datamodel\": {\"count\": 0, \"big\": \"0\"}",
            &format!("\"datamodel\": {{\"count\": 0, \"big\": \"0\", \"{own}\": \"x\"}}"),
        );
        let said = RunTrace::from_json(&said).expect("a run");
        assert!(
            matches!(step_values(&model, &said), Ok(Written::NoValueAt(0, _))),
            "a run that says the model's own field"
        );
        let short = saved_run("\"5\"", "\"a\"").replace(
            "\"datamodel\": {\"count\": 0, \"big\": \"0\"}",
            "\"datamodel\": {\"count\": 0}",
        );
        let short = RunTrace::from_json(&short).expect("a run");
        assert!(
            matches!(step_values(&model, &short), Ok(Written::NoValueAt(0, _))),
            "a run that leaves out a field it says"
        );
    }

    /// A step whose data are no value of the model's type is refused there,
    /// with no checker: no behaviour of the model holds a value it has not.
    /// Turns red if such a step is written into the trace module, or is
    /// refused at another step.
    #[test]
    fn a_value_that_is_none_of_the_models_refuses_its_step() {
        let refused_at = |text: &str| match step_values(
            &saved_model(),
            &RunTrace::from_json(text).expect("a run"),
        ) {
            Ok(Written::NoValueAt(at, why)) => (at, why),
            other => panic!("refused, not {other:?}"),
        };
        let (at, why) = refused_at(&saved_run("\"9\"", "7"));
        assert_eq!(at, 1);
        assert!(why.contains("the call log"), "{why}");
        let (at, why) = refused_at(&saved_run("true", "\"a\""));
        assert_eq!(at, 1);
        assert!(why.contains("the datamodel"), "{why}");
        let (at, why) = refused_at(&saved_run("\"09\"", "\"a\""));
        assert_eq!(at, 1, "a number's text is its digits, no 0 before them");
        assert!(why.contains("the datamodel"), "{why}");
        let other_event = saved_run("\"9\"", "\"a\"").replace(r#""amount": 3"#, r#""amount": "x""#);
        let (at, why) = refused_at(&other_event);
        assert_eq!(at, 1);
        assert!(why.contains("the event go.on"), "{why}");
    }

    /// A run says the datamodel where its model's lanes write the document's
    /// variables, and only there. Turns red if a run recorded before the
    /// datamodel was said is judged against a model that has one, or the
    /// reverse.
    #[test]
    fn a_run_says_the_datamodel_where_the_lanes_write_it() {
        let saved = RunTrace::from_json(&saved_run("\"9\"", "\"a\"")).expect("a run");
        let why = step_values(&plain_model(), &saved).expect_err("refused");
        assert!(why.contains("write no saved form"), "{why}");
        let plain = RunTrace::from_json(RUN).expect("a run");
        let why = step_values(&saved_model(), &plain).expect_err("refused");
        assert!(why.contains("record the run again"), "{why}");
    }

    /// A run Apalache alone judges is refused at the first step no behaviour
    /// explains, found by halving, and first on either side of the step an
    /// altered run was altered at. Turns red if the search names another
    /// step, accepts a run no behaviour explains whole, or asks more than the
    /// hint needs.
    #[test]
    fn a_search_by_apalache_alone_finds_the_first_step_unexplained() {
        let search = |len: usize, explained: usize, hint: Option<usize>| {
            let mut asked = Vec::new();
            let found = refusal::<()>(len, hint, &mut |stop| {
                asked.push(stop);
                Ok(stop <= explained)
            })
            .expect("no error");
            (found, asked)
        };
        assert_eq!(search(5, 5, None), (None, vec![5]));
        for explained in 0..5 {
            assert_eq!(search(5, explained, None).0, Some(explained), "{explained}");
            assert_eq!(
                search(5, explained, Some(4)).0,
                Some(explained),
                "{explained}"
            );
        }
        assert_eq!(search(9, 3, Some(3)), (Some(3), vec![9, 4, 3]));
        assert_eq!(search(1, 0, Some(0)), (Some(0), vec![1]));
    }

    /// A run Apalache alone judges is searched with the cut withheld, every
    /// other constant as its configuration gives it, and over as many steps as
    /// the run and the environment's steps before its events. Turns red if
    /// the cut stays, another constant moves, or the length leaves no room
    /// for the environment.
    #[test]
    fn apalache_alone_reads_the_run_uncut_and_long_enough() {
        let given = |cut: &str| {
            CONFIG.replace(
                "    MaxOutside = 0\n",
                &format!("    MaxOutside = 0\n    CutToTLC = {cut}\n"),
            )
        };
        assert_eq!(
            with_constant(&given("TRUE"), CUT_TO_TLC, "FALSE"),
            given("FALSE")
        );
        let trace = RunTrace::from_json(RUN).expect("a run");
        assert_eq!(alone_length(&trace), 3 + 2 + 1);
        let module = trace_module_to("M", &trace, &values_of(&trace), &[], ToldCalls::Host, 1);
        assert!(module.contains("TraceStop == 1\n"), "{module}");
        assert!(
            module.contains(&format!("{WITHIN} == traceCursor <= TraceStop\n")),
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
    /// `TraceUnfinished`: its start and two steps, of a module with a variable
    /// of its own, `x`.
    fn accepted() -> String {
        let step = "<TraceNext line 60, col 5 to line 62, col 40 of module MTrace>";
        format!(
            "{}{}{}{}{}{}",
            said::invariant_violated("TraceUnfinished"),
            said::behaviour_follows(),
            said::state(
                1,
                "<Initial predicate>",
                "/\\ traceCursor = 1\n/\\ x = <<0, \"a\">>"
            ),
            said::state(2, step, "/\\ traceCursor = 2\n/\\ x = <<1, \"b\">>"),
            said::state(3, step, "/\\ traceCursor = 3\n/\\ x = <<2, \"c\">>"),
            said::stats(4, 3, 0)
        )
    }

    /// The module `M` TLC's behaviour [`accepted`] is of: one variable, of
    /// an alias it declares.
    const TYPED_MODULE: &str = "---- MODULE M ----\n\
        (*\n  @typeAlias: pair = <<Int, Str>>;\n*)\n\
        VARIABLE\n    \\* @type: $pair;\n    x\n====\n";

    /// Apalache reads a run's trace module with the constants of the run's
    /// configuration alone, over the symbolic module where the declaration
    /// names one, and a search of it starts and steps as the trace module
    /// does. Turns red if the constants are read from the configuration's
    /// other sections, the run's module is read where a symbolic one is
    /// named, or a search starts, steps or looks for a violation elsewhere,
    /// or goes another length.
    #[test]
    fn apalache_reads_the_trace_module_at_the_runs_constants() {
        let trace = RunTrace::from_json(RUN).expect("a run");
        let decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        let values = values_of(&trace);
        let written = |module: &str| trace_module(module, &trace, &values, &[], ToldCalls::Host);
        let symbolic = symbolic_run(decl.judging(&trace, &written), CONFIG);
        assert_eq!(symbolic.module, "MTrace");
        assert_eq!(symbolic.extra.len(), 1);
        assert_eq!(
            symbolic.constants,
            "CONSTANTS\nRoot = \"scxml\"\nMaxOutside = 0\n"
        );
        let over: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
            "symbolic": {"module": "MFlat", "config": "MFlat.cfg"}, "altered": [],
        }))
        .expect("a declaration");
        let symbolic = symbolic_run(over.judging(&trace, &written), CONFIG);
        assert_eq!(symbolic.module, "MFlatTrace");
        assert_eq!(symbolic.extra.len(), 1);
        assert!(
            symbolic.extra[0].1.contains("EXTENDS MFlat\n"),
            "{}",
            symbolic.extra[0].1
        );
        let answers = Answers::default();
        let asking = Asking::search(WITHIN, 6);
        let key = apalache_asked(named_checkers(&answers), &symbolic, asking, ApalacheKey::of);
        assert_eq!(
            (key.module.as_str(), key.init.as_str(), key.next.as_str()),
            ("MFlatTrace", "TraceInit", "TraceNext")
        );
        assert_eq!(
            (key.invariants, key.length, key.disabled),
            (vec![WITHIN.to_string()], 6, apalache::Disabled::Kept)
        );
    }

    /// Apalache is given the behaviour TLC printed of a run it accepted to
    /// validate (docs/adr/0156, D17): the run's trace module held to TLC's
    /// states, each variable of the trace module and of the module Apalache
    /// reads typed by its annotation, checked from the witness's start by
    /// its step for a violation of `TraceUnfinished`, as many steps as TLC's
    /// behaviour has. Turns red if a variable of the module beside the
    /// manifest or of the trace module is left out of the states, the
    /// witness is not checked in the trace module's place, the length is not
    /// TLC's, Apalache searches from the trace module's own start, keeps a
    /// transition that cannot be taken between two states TLC printed for its
    /// last query to choose among, or is given a behaviour TLC did not print
    /// every variable of.
    #[test]
    fn apalache_is_given_the_behaviour_tlc_printed_to_validate() {
        let fixture = Fixture::new();
        fixture.put("M.tla", TYPED_MODULE);
        let trace = RunTrace::from_json(RUN).expect("a run");
        let decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        let values = values_of(&trace);
        let written = |module: &str| trace_module(module, &trace, &values, &[], ToldCalls::Host);
        let symbolic = symbolic_run(decl.judging(&trace, &written), CONFIG);
        let dir = fixture.dir.path();
        let (validated, steps) =
            witnessed(dir, "M", symbolic.clone(), &accepted()).expect("a witness");
        assert_eq!(steps, 2);
        assert_eq!(validated.module, "MTraceWitness");
        assert_eq!(validated.constants, symbolic.constants);
        assert_eq!(validated.extra.len(), 2);
        assert_eq!(validated.extra[0], symbolic.extra[0]);
        let (file, text) = &validated.extra[1];
        assert_eq!(file, "MTraceWitness.tla");
        for held in [
            "\nEXTENDS MTrace, Apalache\n",
            "\\* @type: Seq({traceCursor: Int, x: $pair});\n",
            "    [traceCursor |-> 1, x |-> <<0, \"a\">>],\n    \
             [traceCursor |-> 2, x |-> <<1, \"b\">>],\n    \
             [traceCursor |-> 3, x |-> <<2, \"c\">>]\n>>\n",
        ] {
            assert!(text.contains(held), "{held}\n{text}");
        }
        let answers = Answers::default();
        let asking = Asking::validation(steps);
        let key = apalache_asked(
            named_checkers(&answers),
            &validated,
            asking,
            ApalacheKey::of,
        );
        assert_eq!(
            (key.module.as_str(), key.init.as_str(), key.next.as_str()),
            ("MTraceWitness", witness::INIT, witness::NEXT)
        );
        assert_eq!(
            (key.invariants, key.length, key.disabled),
            (
                vec![UNFINISHED.to_string()],
                2,
                apalache::Disabled::Discarded
            )
        );
        let partial = accepted().replace("/\\ x = <<1, \"b\">>\n", "");
        let why = witnessed(dir, "M", symbolic.clone(), &partial).expect_err("no x at state 2");
        assert!(
            why.contains("TLC's state 2 holds the variables traceCursor, and"),
            "{why}"
        );
        let unread = witnessed(dir, "MNone", symbolic, &accepted()).expect_err("no module");
        assert!(unread.contains("MNone.tla cannot be read"), "{unread}");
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
        let trace = RunTrace::from_json(RUN).expect("a run");
        let module = trace_module("M", &trace, &values_of(&trace), &[], ToldCalls::Host);
        for typed in [
            format!("\\* @type: {STEP_TYPE} => {SAID_TYPE};\nTraceTold(s) =="),
            format!("\\* @type: {TOLD_TYPE} => {SAID_TYPE};\nTraceSaid(t) =="),
        ] {
            assert!(module.contains(&typed), "{typed}\n{module}");
        }
        assert!(TOLD_TYPE.ends_with("called: Seq($call)}"), "{TOLD_TYPE}");
    }

    /// Turns red if Apalache's refusing the behaviour TLC printed, or a run
    /// it did not judge, passes as its accepting the run.
    #[test]
    fn apalache_accepts_a_run_only_by_validating_the_behaviour_tlc_printed() {
        assert_eq!(apalache_judged(apalache::VIOLATED, "M", 2), None);
        let refused = apalache_judged(apalache::HOLDS, "M", 2).expect("refused");
        assert!(refused.contains("Apalache does not"), "{refused}");
        assert!(
            refused.contains("the behaviour of 2 steps TLC printed is no behaviour of M"),
            "{refused}"
        );
        let unjudged = apalache_judged(120, "M", 2).expect("no verdict");
        assert!(unjudged.contains("status 120"), "{unjudged}");
    }

    #[test]
    fn a_name_is_a_tla_string() {
        assert_eq!(tla_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    fn answer(status: i32, output: &str, graph: Option<&str>) -> tlc::Answer {
        tlc::Answer {
            run: 1,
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
                &said::invariant_violated("TraceUnfinished"),
                None
            )),
            Judged::Accepted
        );
        assert!(
            matches!(
                judged(&answer(
                    tlc::SAFETY,
                    "Error: Invariant TraceUnfinished is violated.",
                    None
                )),
                Judged::NoVerdict(_)
            ),
            "words outside a message of TLC's are no violation"
        );
        assert!(matches!(
            judged(&answer(
                tlc::SAFETY,
                &said::invariant_violated("LegalConfiguration"),
                None
            )),
            Judged::NoVerdict(_)
        ));
        match judged(&answer(
            tlc::SAFETY,
            &said::invariant_violated("NoOverflow"),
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
        let refused = "Parsing file /tmp/t/MTrace.tla\n***Parse Error***\n\
                       Encountered \"==\" at line 4, column 9\n\nResidual stack trace follows:\n";
        assert_eq!(
            judged(&answer(tlc::SANY_REFUSED, refused, None)),
            Judged::NoVerdict(
                "SANY refused a module, so TLC checked nothing: Parsing file /tmp/t/MTrace.tla; \
                 ***Parse Error***; Encountered \"==\" at line 4, column 9"
                    .to_string()
            )
        );
        let broken = format!(
            "{}{}{}{}",
            said::invariant_violated("NoRunAfterDeliveryEnded"),
            said::state(1, "<Initial predicate>", "/\\ traceCursor = 1"),
            said::state(2, "<TraceNext>", "/\\ traceCursor = 2"),
            said::state(3, "<TraceNext>", "/\\ traceCursor = 3")
        );
        assert_eq!(violated_at(&broken), Some(1));
        assert_eq!(
            judged(&answer(tlc::SAFETY, &broken, None)),
            Judged::Violated {
                invariant: "NoRunAfterDeliveryEnded".to_string(),
                at: 1
            },
            "the state the second step left broke it"
        );
    }

    /// ADR 0120, D3: a door's runs weigh nothing in a plan of parts. Turns red
    /// if a unit of a door's runs alone weighs one, or a unit of a document
    /// that a door's run shares weighs less than one, so a door's runs would
    /// take a part a document's Apalache validation needs.
    #[test]
    fn the_runs_of_a_door_ride_in_a_part_beside_a_documents() {
        let mut manifest = manifest_in_parts();
        manifest.doors = serde_json::from_value(json!([
            {"trace": "traces/H.rust.json", "module": "H", "config": "H.cfg",
             "sessions": "peer", "subscribers": "subscriber"},
            {"trace": "traces/H.rust.json", "module": "H", "config": "H_with_drops.cfg",
             "sessions": "peer", "subscribers": "subscriber", "refused_at": 2},
            {"trace": "traces/A.rust.json", "module": "A", "config": "A.cfg",
             "sessions": "peer", "subscribers": "subscriber"},
        ]))
        .expect("doors");
        let weights: BTreeMap<String, u64> = units_of(&manifest)
            .into_iter()
            .map(|(weight, key, _)| (key, weight))
            .collect();
        assert_eq!(weights["H/H.cfg"], 0);
        assert_eq!(weights["H/H_with_drops.cfg"], 0);
        assert_eq!(weights["A/A.cfg"], 1);
        let parts = shard_runs(&manifest, 4).expect("a plan");
        let documents: BTreeSet<UnitName> = [
            unit_of("A", "A.cfg"),
            unit_of("A", "A_without.cfg"),
            unit_of("B", "B.cfg"),
            unit_of("O", "O.cfg"),
        ]
        .into_iter()
        .collect();
        for part in &parts {
            assert_eq!(
                part.iter().filter(|unit| documents.contains(*unit)).count(),
                1,
                "{parts:?}"
            );
        }
        assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), 6);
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
            "../../../../../schemas/sce-formal-traces.v1.schema.json"
        ))
        .expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(TRACES_SCHEMA_STATUS)
        );
    }

    /// docs/adr/0115, D8 and D15: a run whose host gave each event from
    /// outside to a settled machine is judged under ArriveSettled TRUE, in
    /// TLC's configuration and the one Apalache reads alike, and judged again
    /// with arrivals at any moment where it is refused there, which names the
    /// assumption broken; a run declared with no `arrival` is judged as its
    /// configuration gives it. Turns red if the key is not read, the constant
    /// is not given TRUE, a refusal under the waiting environment is not
    /// judged again, another value or a configuration with no ArriveSettled
    /// is declared, or a run and its refusal without a part are declared in
    /// two environments.
    #[test]
    fn a_run_whose_host_waited_is_judged_in_the_environment_that_waits() {
        let anytime = CONFIG.replace(
            "    MaxOutside = 0\n",
            "    MaxOutside = 0\n    ArriveSettled = FALSE\n",
        );
        let fixture = Fixture::new();
        fixture.put("M.cfg", &anytime);
        let mut manifest = fixture.manifest();
        manifest["traces"][0]["arrival"] = json!(ARRIVED_SETTLED);
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());

        let trace = RunTrace::from_json(RUN).expect("a run");
        let values = values_of(&trace);
        let written = |module: &str| trace_module(module, &trace, &values, &[], ToldCalls::Host);
        let mut decl: TraceDecl =
            serde_json::from_value(manifest["traces"][0].clone()).expect("a declaration");
        let waiting = decl.judging(&trace, &written).environment(&anytime);
        assert_eq!(
            waiting,
            anytime.replace("ArriveSettled = FALSE", "ArriveSettled = TRUE")
        );
        let mut given = Vec::new();
        let (verdict, _) = judge_assumed(&waiting, &mut |text| {
            given.push(arrives_settled(text));
            let verdict = if arrives_settled(text) {
                Judged::RefusedAt(1)
            } else {
                Judged::Accepted
            };
            Ok::<_, FormalError>((verdict, String::new()))
        })
        .expect("judged");
        assert_eq!(verdict, Judged::ArrivalUnsettled(1));
        assert_eq!(given, [true, false]);
        decl.arrival = None;
        assert_eq!(
            decl.judging(&trace, &written).environment(&anytime),
            anytime
        );

        let mut other = manifest.clone();
        other["traces"][0]["arrival"] = json!("anytime");
        one_problem(
            &fixture.declared(&other),
            "arrival \"anytime\" is no environment",
        );
        fixture.put("M.cfg", CONFIG);
        one_problem(&fixture.declared(&manifest), "M.cfg gives no ArriveSettled");

        let (fixture, mut manifest) = without_fixture();
        for config in ["M.cfg", "M.wraps.cfg"] {
            let text = std::fs::read_to_string(fixture.dir.path().join(config)).expect("read");
            fixture.put(
                config,
                &text.replace(
                    "    MaxOutside = 0\n",
                    "    MaxOutside = 0\n    ArriveSettled = FALSE\n",
                ),
            );
        }
        manifest["traces"][0]["arrival"] = json!(ARRIVED_SETTLED);
        one_problem(
            &fixture.declared(&manifest),
            "refused without AdditionChecked in another environment than it holds in",
        );
        manifest["traces"][1]["arrival"] = json!(ARRIVED_SETTLED);
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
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

    /// A model's flat module, as far as an observed run reads it: the types
    /// of its calls and of its events.
    const TYPED: &str = "---- MODULE M ----\n(*\n  @typeAlias: event =\n          Ev_(UNIT)\n        | Ev_go(UNIT);\n  @typeAlias: call =\n          Call_close(UNIT)\n        | Call_open(UNIT)\n        | Call_show({big: Bool, count: Int});\n*)\n====\n";

    const SEEN: &str = r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
        {"kind": "call", "name": "open"},
        {"kind": "receive", "event": "go"},
        {"kind": "call", "name": "show", "arguments": {"count": 2, "big": false}},
        {"kind": "call", "name": "close"}
    ]}"#;

    /// The fixture with a model that types its calls, and a run seen from
    /// outside beside it.
    fn observed_fixture() -> Fixture {
        let fixture = Fixture::new();
        fixture.put("M.tla", TYPED);
        std::fs::create_dir_all(fixture.dir.path().join("observed")).expect("a directory");
        fixture.put("observed/M.seen.json", SEEN);
        fixture
    }

    fn observed_manifest() -> Value {
        json!({"v": 1, "observed": [{
            "trace": "observed/M.seen.json", "module": "M", "config": "M.cfg",
            "altered": [
                {"observation": 2, "kind": "call", "field": "name", "value": "close"},
                {"observation": 1, "kind": "receive", "field": "event", "value": "stop"},
            ],
        }]})
    }

    /// Turns red if a manifest of observed runs alone is refused, or one that
    /// declares no run of either kind is taken.
    #[test]
    fn a_complete_observed_declaration_has_no_problem() {
        let fixture = observed_fixture();
        assert_eq!(fixture.declared(&observed_manifest()), Vec::<String>::new());
        one_problem(
            &fixture.declared(&json!({"v": 1, "traces": [], "observed": []})),
            "declares no run",
        );
    }

    /// docs/adr/0190, D4 and D6. Turns red if an answer of a call, a time
    /// under a model with no clock, a clock given a module that has none, or a
    /// tick of no milliseconds passes the declaration.
    #[test]
    fn an_observed_run_states_no_answer_and_no_time_the_model_cannot_judge() {
        let fixture = observed_fixture();
        let mut run: Value = serde_json::from_str(SEEN).expect("JSON");
        run["observations"][3]["result"] = json!(1);
        fixture.put("observed/M.seen.json", &run.to_string());
        one_problem(
            &fixture.declared(&observed_manifest()),
            "observations[3] (call close) states a `result`",
        );
        let mut run: Value = serde_json::from_str(SEEN).expect("JSON");
        run["observations"][0]["at"] = json!(5);
        fixture.put("observed/M.seen.json", &run.to_string());
        one_problem(
            &fixture.declared(&observed_manifest()),
            "observations[0] (call open) states a time, and M.cfg gives the model no clock",
        );
        fixture.put("observed/M.seen.json", SEEN);
        fixture.put(
            "M.cfg",
            &CONFIG.replace(
                "    MaxOutside = 0\n",
                "    MaxOutside = 0\n    DelayUnit = 100\n",
            ),
        );
        one_problem(
            &fixture.declared(&observed_manifest()),
            "M.cfg gives DelayUnit, and M is no timed module",
        );
        fixture.put(
            "M.cfg",
            &CONFIG.replace(
                "    MaxOutside = 0\n",
                "    MaxOutside = 0\n    DelayUnit = 0\n",
            ),
        );
        one_problem(
            &fixture.declared(&observed_manifest()),
            "a tick is a whole number of milliseconds above 0",
        );
        fixture.put("M.tla", &format!("{TYPED}\nTimedInit == TRUE\n"));
        fixture.put(
            "M.cfg",
            &CONFIG.replace(
                "    MaxOutside = 0\n",
                "    MaxOutside = 0\n    DelayUnit = 100\n",
            ),
        );
        assert_eq!(fixture.declared(&observed_manifest()), Vec::<String>::new());
    }

    /// Turns red if a configuration that gives no MaxOutside is taken: the
    /// judge gives it the number of the run's receives (docs/adr/0190, D2).
    #[test]
    fn an_observed_runs_configuration_gives_the_most_events_from_outside() {
        let fixture = observed_fixture();
        fixture.put("M.cfg", &CONFIG.replace("    MaxOutside = 0\n", ""));
        one_problem(
            &fixture.declared(&observed_manifest()),
            "M.cfg gives no MaxOutside",
        );
    }

    /// docs/adr/0190, D5. Turns red if an observed run with a kind of
    /// observation no alteration shows refused passes, or an alteration that
    /// is no alteration of the run does.
    #[test]
    fn every_kind_an_observed_run_holds_has_an_altered_run() {
        let fixture = observed_fixture();
        let mut manifest = observed_manifest();
        manifest["observed"][0]["altered"]
            .as_array_mut()
            .expect("a list")
            .remove(1);
        one_problem(
            &fixture.declared(&manifest),
            "no altered run of a receive observation",
        );
        let mut manifest = observed_manifest();
        manifest["observed"][0]["altered"][0]["value"] = json!("show");
        one_problem(
            &fixture.declared(&manifest),
            "the alteration changes nothing",
        );
        let mut manifest = observed_manifest();
        manifest["observed"][0]["altered"][0]["note"] = json!("x");
        one_problem(
            &fixture.declared(&manifest),
            "observations[2] altered: unknown keys ['note']",
        );
    }

    /// docs/adr/0190, D9. Turns red if a run declared to be refused may name
    /// a place past the run or carry altered runs, or a run declared so with
    /// none is refused by the declaration.
    #[test]
    fn a_run_declared_refused_names_an_observation_and_is_altered_no_more() {
        let fixture = observed_fixture();
        let mut manifest = observed_manifest();
        manifest["observed"][0]["refused_at"] = json!(9);
        let problems = fixture.declared(&manifest);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("refused_at 9 names no observation: the run has 4")),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("a run declared to be refused has no altered run")),
            "{problems:?}"
        );
        manifest["observed"][0]["refused_at"] = json!(0);
        manifest["observed"][0]["altered"] = json!([]);
        assert_eq!(fixture.declared(&manifest), Vec::<String>::new());
    }

    /// Turns red if a file beside a declared observed run is not seen, or a
    /// run declared twice passes.
    #[test]
    fn every_observed_run_beside_a_declared_one_is_declared() {
        let fixture = observed_fixture();
        fixture.put("observed/Other.json", SEEN);
        one_problem(
            &fixture.declared(&observed_manifest()),
            "a recorded run the manifest does not declare",
        );
        std::fs::remove_file(fixture.dir.path().join("observed/Other.json")).expect("removed");
        let mut manifest = observed_manifest();
        let twice = manifest["observed"][0].clone();
        manifest["observed"]
            .as_array_mut()
            .expect("a list")
            .push(twice);
        let problems = fixture.declared(&manifest);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("observed/M.seen.json: declared twice")),
            "{problems:?}"
        );
    }

    /// docs/adr/0190, D2. Turns red if an observed run is checked with the
    /// configuration's MaxOutside and not its receives, or over a module that
    /// is not its trace module, or a recorded run is given a MaxOutside.
    #[test]
    fn an_observed_run_is_given_as_many_events_from_outside_as_it_received() {
        let decl: ObservedDecl = serde_json::from_value(json!({
            "trace": "observed/M.seen.json", "module": "M", "config": "M.cfg",
            "outside": ["go"],
        }))
        .expect("a declaration");
        let written = |module: &str| format!("---- MODULE {module}Observed ----\n====\n");
        let (carried, extra, config) = trace_run(decl.judging(&written, 3), "M", "M.cfg", CONFIG);
        assert_eq!(carried, "M_OutsideObserved");
        assert_eq!(extra[0].0, "M_OutsideObserved.tla");
        assert!(config.contains("\n    MaxOutside = 3\n"), "{config}");
        assert!(!config.contains("MaxOutside = 0"), "{config}");
        assert_eq!(
            with_max_outside(CONFIG, 2),
            CONFIG.replace("MaxOutside = 0", "MaxOutside = 2")
        );
        let trace = RunTrace::from_json(RUN).expect("a run");
        let recorded: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        let values = values_of(&trace);
        let written = |module: &str| trace_module(module, &trace, &values, &[], ToldCalls::Host);
        let (_, _, config) = trace_run(recorded.judging(&trace, &written), "M", "M.cfg", CONFIG);
        assert!(config.contains("\n    MaxOutside = 0\n"), "{config}");
    }

    /// docs/adr/0190, D2, as a recorded run takes it: a run whose declaration
    /// states events from outside is given as many as it has external steps,
    /// whatever its configuration gives, and one that states none keeps the
    /// configuration's. Turns red if a recorded run of more events than its
    /// model's configuration allows is judged under that bound.
    #[test]
    fn a_recorded_run_with_events_from_outside_is_given_as_many_as_it_took() {
        let taken = RUN.replace(r#""kind": "internal""#, r#""kind": "external""#);
        let trace = RunTrace::from_json(&taken).expect("a run");
        let decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
            "outside": ["go.on"], "altered": [],
        }))
        .expect("a declaration");
        assert_eq!(decl.arrivals(&trace), Some(1));
        let written = |module: &str| format!("---- MODULE {module}Trace ----\n====\n");
        let (_, _, config) = trace_run(decl.judging(&trace, &written), "M", "M.cfg", CONFIG);
        assert!(config.contains("\n    MaxOutside = 1\n"), "{config}");
        let unstated: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        assert_eq!(unstated.arrivals(&trace), None);
        let (_, _, config) = trace_run(unstated.judging(&trace, &written), "M", "M.cfg", CONFIG);
        assert!(config.contains("\n    MaxOutside = 0\n"), "{config}");
    }

    /// Turns red if an observed run declared refused passes where it is
    /// refused elsewhere, or accepted, or an altered run where it is refused
    /// elsewhere than its alteration.
    #[test]
    fn a_run_is_refused_where_it_is_declared_or_altered_and_nowhere_else() {
        let named = |at: usize| format!("observations[{at}]");
        assert_eq!(refused_as_declared(Judged::RefusedAt(1), 1, &named), None);
        let elsewhere = refused_as_declared(Judged::RefusedAt(2), 1, &named).expect("wrong");
        assert!(
            elsewhere.contains("refused at observations[2] and not at observations[1]"),
            "{elsewhere}"
        );
        let accepted = refused_as_declared(Judged::Accepted, 1, &named).expect("wrong");
        assert!(
            accepted.contains("accepted, and it is declared"),
            "{accepted}"
        );
        assert_eq!(
            refused_where_altered(Judged::RefusedAt(3), 3, "observation", "observed", &named),
            None
        );
        let later =
            refused_where_altered(Judged::RefusedAt(4), 3, "observation", "observed", &named)
                .expect("wrong");
        assert!(
            later.contains("the altered observation is explained"),
            "{later}"
        );
        let accepted =
            refused_where_altered(Judged::Accepted, 3, "step", "recorded", &named).expect("wrong");
        assert!(accepted.contains("the recorded one is not"), "{accepted}");
        let broken = |at: usize| Judged::Violated {
            invariant: "NoDroppedEnd".to_string(),
            at,
        };
        assert_eq!(
            refused_where_altered(broken(3), 3, "step", "recorded", &named),
            None,
            "a state that breaks an invariant the run is held to refuses it there"
        );
        let later = refused_where_altered(broken(4), 3, "step", "recorded", &named).expect("wrong");
        assert!(
            later.contains("breaks NoDroppedEnd at observations[4]"),
            "{later}"
        );
        let made = refused_as_declared(broken(1), 1, &named).expect("wrong");
        assert!(
            made.contains("a behaviour of the model makes it as far as that"),
            "{made}"
        );
    }

    /// docs/adr/0190, D4: the model sends nothing out of its session. Turns
    /// red if a send refused is reported without why, another observation
    /// with that reason, or a send refused by a model that tells its sends
    /// (docs/adr/0214, D11) with it.
    #[test]
    fn a_send_refused_says_the_model_sends_nothing_out() {
        let run = ObservedRun::from_json(
            r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
                {"kind": "call", "name": "open"},
                {"kind": "send", "event": "done"}
            ]}"#,
        )
        .expect("an observed run");
        let host = observed::ModelTypes {
            call: Snowcat::Str,
            event: Snowcat::Str,
        };
        assert!(sent_out(&run, 1, &host).contains("sends nothing out of the session"));
        assert_eq!(sent_out(&run, 0, &host), "");
        let sending = observed::ModelTypes {
            call: Snowcat::Variants(vec![(
                document_model::SEND_TAG.to_string(),
                Snowcat::Record(vec![("event".to_string(), Snowcat::Str)]),
            )]),
            event: Snowcat::Str,
        };
        assert_eq!(sent_out(&run, 1, &sending), "");
    }

    /// The checkers of a judgement as a test names them: no run is made of
    /// them.
    fn named_checkers(answers: &Answers) -> Checkers<'_> {
        Checkers {
            tools: tlc::Tools {
                java: Path::new("jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            symbolic: apalache::Tools {
                tool: Path::new("apalache/bin/apalache-mc"),
                java_home: Path::new("jre"),
            },
            dir: Path::new("."),
            resources: tlc::Resources {
                workers: NonZeroUsize::MIN,
                memory: tlc::Memory::of_total(4096),
            },
            answers,
        }
    }

    /// The lanes record the same run of a document, each lane's run a
    /// declaration of its own: the run of each checker is one for them all,
    /// and answered once. Turns red if the trace module names the lane
    /// again, if a key leaves out the steps, the configuration or the length
    /// of Apalache's search, or if a run asked again is made again.
    #[test]
    fn the_runs_two_lanes_recorded_of_the_same_steps_ask_each_checker_once() {
        let answers = Answers::default();
        let checkers = named_checkers(&answers);
        let decl: TraceDecl = serde_json::from_value(json!({
            "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg", "altered": [],
        }))
        .expect("a declaration");
        let rust = RunTrace::from_json(RUN).expect("a run");
        let c11 = RunTrace::from_json(&RUN.replace(r#""lane": "rust""#, r#""lane": "c11""#))
            .expect("a run");
        assert_eq!((rust.lane.as_str(), c11.lane.as_str()), ("rust", "c11"));
        let alteration: Altered = serde_json::from_value(
            json!({"step": 2, "kind": "stop", "field": "outcome", "value": null}),
        )
        .expect("an alteration");
        let altered = altered_run(RUN, &alteration).expect("an altered run");
        let keys = |trace: &RunTrace, config_text: &str, steps: usize| {
            let values = values_of(trace);
            let written = |module: &str| trace_module(module, trace, &values, &[], ToldCalls::Host);
            let judging = decl.judging(trace, &written);
            (
                tlc_asked(checkers, judging, config_text, TlcKey::of),
                apalache_asked(
                    checkers,
                    &symbolic_run(judging, config_text),
                    Asking::search(UNFINISHED, steps),
                    ApalacheKey::of,
                ),
            )
        };
        let (tlc_rust, apalache_rust) = keys(&rust, CONFIG, 6);
        let (tlc_c11, apalache_c11) = keys(&c11, CONFIG, 6);
        assert_eq!(tlc_rust, tlc_c11);
        assert_eq!(apalache_rust, apalache_c11);
        let (tlc_altered, apalache_altered) = keys(&altered, CONFIG, 6);
        assert_ne!(tlc_rust, tlc_altered);
        assert_ne!(apalache_rust, apalache_altered);
        let other = CONFIG.replace(r#"Root = "scxml""#, r#"Root = "other""#);
        let (tlc_other, apalache_other) = keys(&rust, &other, 6);
        assert_ne!(tlc_rust, tlc_other);
        assert_ne!(apalache_rust, apalache_other);
        let (tlc_longer, apalache_longer) = keys(&rust, CONFIG, 7);
        assert_eq!(tlc_rust, tlc_longer);
        assert_ne!(apalache_rust, apalache_longer);
        let made = std::cell::Cell::new(0);
        let memo: Memo<TlcKey, u32> = Memo::default();
        let ask = |key: &TlcKey| {
            memo.answer(key.clone(), || {
                made.set(made.get() + 1);
                Ok((made.get(), true))
            })
            .expect("an answer")
        };
        let (first, took) = ask(&tlc_rust);
        assert!(matches!(took, Took::Ran(_)), "{took:?}");
        assert_eq!(ask(&tlc_c11), (first, Took::Kept));
        assert_eq!(made.get(), 1);
        assert!(matches!(ask(&tlc_altered).1, Took::Ran(_)));
        assert_eq!(made.get(), 2);
    }

    /// Turns red if the answer of a run that ran out of what it was given is
    /// kept for the same run asked again, or a run that decided is made again.
    #[test]
    fn the_answer_of_a_run_that_decided_nothing_is_not_kept() {
        let memo: Memo<u8, &str> = Memo::default();
        let made = std::cell::Cell::new(0);
        let ask = |decided: bool| {
            memo.answer(1, || {
                made.set(made.get() + 1);
                Ok(("answered", decided))
            })
            .expect("an answer")
            .1
        };
        assert!(matches!(ask(false), Took::Ran(_)));
        assert!(matches!(ask(true), Took::Ran(_)));
        assert_eq!(ask(true), Took::Kept);
        assert_eq!(made.get(), 2);
    }

    /// Turns red if the line of a run judged waits for the judgement's end
    /// (`out` is kept until then), does not show how long each run of a
    /// checker took or that an identical run answered one, shows a run asked
    /// for an earlier line again, or changes the line of the answer.
    #[test]
    fn each_run_judged_is_shown_at_once_with_the_runs_of_its_checkers() {
        let answers = Answers::default();
        let (mut out, mut detail) = (Vec::new(), Vec::new());
        let mut tally = Tally::default();
        {
            let mut held = |line: &str| out.push(line.to_string());
            let mut shown = |line: &str| detail.push(line.to_string());
            let mut report = Report {
                out: &mut held,
                detail: &mut shown,
            };
            answers.note("TLC", Took::Ran(Duration::from_millis(1500)));
            answers.note("Apalache", Took::Kept);
            tally.judged(
                &mut report,
                &answers,
                "traces/M.rust.json",
                None,
                "a behaviour of M (3 steps), to TLC and to Apalache",
                "",
            );
            tally.judged(
                &mut report,
                &answers,
                "traces/M.c11.json",
                Some("refused".to_string()),
                "",
                "what TLC printed",
            );
        }
        assert_eq!(
            out,
            [
                "ok   traces/M.rust.json: a behaviour of M (3 steps), to TLC and to Apalache",
                "FAIL traces/M.c11.json: refused",
            ]
        );
        assert_eq!(
            detail[0],
            "ok   traces/M.rust.json: a behaviour of M (3 steps), to TLC and to Apalache \
             [TLC 1.5 s, Apalache answered by an identical run]"
        );
        assert_eq!(detail[1], "FAIL traces/M.c11.json: refused");
        assert_eq!(detail.len(), 3, "{detail:?}");
        assert_eq!(tally.runs, 2);
        assert_eq!(tally.failures, ["traces/M.c11.json: refused"]);
    }

    /// A manifest of the shapes a plan of parts meets: two lanes' runs of one
    /// document, the same run declared without a part under another
    /// configuration, a run of another document, and two observed runs of one
    /// model.
    fn manifest_in_parts() -> Manifest {
        serde_json::from_value(json!({"v": 1, "traces": [
            {"trace": "traces/A.rust.json", "module": "A", "config": "A.cfg"},
            {"trace": "traces/B.rust.json", "module": "B", "config": "B.cfg"},
            {"trace": "traces/A.c11.json", "module": "A", "config": "A.cfg"},
            {"trace": "traces/A.rust.json", "module": "A", "config": "A_without.cfg",
             "without": "Part", "refused_at": 1},
        ], "observed": [
            {"trace": "observed/O.host.json", "module": "O", "config": "O.cfg"},
            {"trace": "observed/O.early.json", "module": "O", "config": "O.cfg", "refused_at": 0},
        ]}))
        .expect("a manifest")
    }

    /// ADR 0120, D3: the parts of a traces manifest. Turns red if a unit is
    /// not every run of one model under one configuration (the lanes' runs of
    /// `A` under `A.cfg` parted, or a run under another configuration taken
    /// with them), a part misses a unit or holds one twice, a part is not the
    /// one its index names, a part that does not exist is answered, or the
    /// report does not say which part was judged and how many runs of how many.
    #[test]
    fn the_parts_hold_every_run_of_a_model_under_a_configuration_together_and_once() {
        let manifest = manifest_in_parts();
        let every: BTreeSet<UnitName> = [
            unit_of("A", "A.cfg"),
            unit_of("A", "A_without.cfg"),
            unit_of("B", "B.cfg"),
            unit_of("O", "O.cfg"),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            taken_units(&manifest, None),
            Ok(None),
            "no part is every run"
        );
        for count in 1..=5 {
            let parts = shard_runs(&manifest, count).expect("a plan");
            assert_eq!(parts.len(), count);
            let held: Vec<UnitName> = parts.iter().flatten().cloned().collect();
            let once: BTreeSet<UnitName> = held.iter().cloned().collect();
            assert_eq!(held.len(), once.len(), "{count}: a unit in two parts");
            assert_eq!(once, every, "{count}");
            for index in 1..=count {
                let part = taken_units(&manifest, Some((index, count)))
                    .expect("a part")
                    .expect("a part is named");
                assert_eq!(
                    part,
                    parts[index - 1].iter().cloned().collect::<BTreeSet<_>>(),
                    "{index}/{count}"
                );
            }
        }
        let one_each = shard_runs(&manifest, 4).expect("a plan");
        assert!(one_each.iter().all(|part| part.len() == 1), "{one_each:?}");
        assert!(taken_units(&manifest, Some((5, 4))).is_err());
        assert!(taken_units(&manifest, Some((0, 4))).is_err());
        let lanes: BTreeSet<UnitName> = [unit_of("A", "A.cfg")].into_iter().collect();
        assert_eq!(
            shard_shown(&manifest, (2, 4), &lanes),
            "shard 2 of 4, 2 of 6 run(s)"
        );
        let observed: BTreeSet<UnitName> = [unit_of("O", "O.cfg"), unit_of("B", "B.cfg")]
            .into_iter()
            .collect();
        assert_eq!(
            shard_shown(&manifest, (1, 2), &observed),
            "shard 1 of 2, 3 of 6 run(s)"
        );
    }
}
