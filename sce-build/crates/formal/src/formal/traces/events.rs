// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of an event run (docs/adr/0211, D9 to D12): a run of code that
//! is no document's, as the events its recorder kept
//! ([`crate::formal::event_run`]), judged a behaviour of a model a person
//! wrote, as a recorded run is judged a behaviour of its document's.
//!
//! The judge knows nothing of the model. The repository writes a map module
//! beside its manifest, which extends the model, and the manifest's `map`
//! names its operators: the predicate the run starts in, the action an event
//! is, the steps the run does not record that may be taken before an event,
//! and the model's next-state relation and the tuple of its variables. The
//! judge writes the trace module over the map module ([`cursor::module`]),
//! with the events as they are for rows and its own cursor, and TLC alone
//! judges it: a model a person wrote gives no types for Apalache to read.
//!
//! Every step the checker takes is held to the model's next-state relation or
//! leaves the model's variables as they were (D10), so a run TLC accepts is a
//! behaviour of the model whatever the map says: a map can make the judge
//! refuse too much and never accept too much. The map may hold variables of
//! its own, which the model's relation does not read.
//!
//! What the run gives the model is a definition of the trace module,
//! substituted for a constant in the configuration: each constant of the
//! run's header, the events as a sequence for the constant `map.events`
//! names, and, where the entry names a `project`, the value of the field the
//! run is being read for (D11). A constant given twice, or one no module the
//! map reads declares, is refused before any checker runs.
//!
//! A run is declared as every other kind is (D12): accepted, with an altered
//! run of each kind of event it holds, or a line of `unaltered` for a kind
//! that is no step of the model; or refused at the event it names. An altered
//! run is refused at the event altered, or at the later event its
//! `refused_at` names, where the field altered is first read.
//!
//! The modules of the directories an entry's `library` names are read beside
//! those of the manifest's directory (D2): a repository keeps its models in
//! one place and the maps of its runs in another.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;

use super::{
    beside, constants_section, cursor, refused_as_declared, refused_where_altered, Checkers,
    Judged, Tally, UNFINISHED,
};
use crate::formal::document_model::{is_tla_identifier, SEMANTICS_MODULES};
use crate::formal::event_run::{Event, EventRun, EventValue};
use crate::formal::models::{files_with, listed, unknown_keys, Report};
use crate::formal::{semantics_problems, tla_lex, FormalError};

const EVENTS_KEYS: &[&str] = &[
    "trace",
    "module",
    "config",
    "library",
    "map",
    "project",
    "altered",
    "unaltered",
    "refused_at",
    // The obligations an accepted run discharges, read by
    // `crate::formal::discharges`.
    "discharges",
];
const MAP_KEYS: &[&str] = &["init", "step", "hidden", "next", "vars", "events"];
const PROJECT_KEYS: &[&str] = &["field", "constant"];
const ALTERED_EVENT_KEYS: &[&str] = &["at", "event", "field", "value", "refused_at", "why"];

/// The suffix of the name of an event run's trace module, after the map
/// module's.
pub const RUN_SUFFIX: &str = "Run";

/// What opens the name of a definition of the trace module that holds what
/// the run gives a constant, after it the constant's name.
pub const GIVEN_PREFIX: &str = "TraceGiven_";

/// The name the trace module gives an event where it applies the map's step.
const ROW: &str = "traceRow";

/// The names of the trace module that are the judge's ([`cursor::module`]),
/// which no module the map reads may define or declare.
const JUDGE_NAMES: &[&str] = &[
    "traceCursor",
    ROW,
    "TraceSteps",
    "TraceStep",
    "TraceInit",
    "TraceNext",
    UNFINISHED,
];

/// A name a configuration's CONSTANTS section gives a value or substitutes.
static GIVEN_BY_CONFIG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\w+)\s*(?:<-|=)").expect("a valid expression"));

/// One event run, the map module that reads it as a behaviour of a model, and
/// its altered runs; or, for a run declared to be no behaviour of the model,
/// the event it is refused at.
#[derive(Debug, Clone, Deserialize)]
pub struct EventsDecl {
    /// The event run, a `.jsonl` file.
    pub trace: String,
    /// The map module, beside the manifest: it extends the model.
    pub module: String,
    /// A configuration of the map module, whose CONSTANTS the run is judged
    /// under; the judge writes the rest.
    pub config: String,
    /// Directories, relative to the manifest's, whose modules the map module
    /// reads beside those of the manifest's directory.
    #[serde(default)]
    pub library: Vec<String>,
    /// The names of the map's operators.
    pub map: MapDecl,
    /// The field the run is read once for each value of.
    #[serde(default)]
    pub project: Option<ProjectDecl>,
    #[serde(default)]
    pub altered: Vec<AlteredEvent>,
    /// The kinds of event no change of which is refused, each with why: a
    /// kind that is no step of the model.
    #[serde(default)]
    pub unaltered: BTreeMap<String, String>,
    /// The place in the run, from 0, of the event no behaviour of the model
    /// explains, for a run declared to be refused there.
    #[serde(default)]
    pub refused_at: Option<usize>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// The operators of a map module, by their names, each defined by the map
/// module or by a module it extends.
#[derive(Debug, Clone, Deserialize)]
pub struct MapDecl {
    /// The predicate the run starts in.
    pub init: String,
    /// The action an event is, of one argument, the event.
    pub step: String,
    /// The steps the run does not record that may be taken before an event,
    /// of one argument, that event.
    #[serde(default)]
    pub hidden: Option<String>,
    /// The model's next-state relation.
    pub next: String,
    /// The tuple of the model's variables.
    pub vars: String,
    /// A constant the judge gives the run's events, as a sequence.
    #[serde(default)]
    pub events: Option<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// A run of several sessions read against a model of one (docs/adr/0211,
/// D11): the field whose values name the sessions, and the constant that is
/// given each in turn.
#[derive(Debug, Clone, Deserialize)]
pub struct ProjectDecl {
    pub field: String,
    pub constant: String,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One altered run of an event run: the run with one field of one event
/// given another value.
#[derive(Debug, Clone, Deserialize)]
pub struct AlteredEvent {
    /// The event's place in the run, from 0.
    pub at: usize,
    /// The event's kind, which the event at that place must be.
    pub event: String,
    /// The field given another value, one the event says.
    pub field: String,
    /// The value it is given, as the event run format writes one.
    pub value: Value,
    /// The place of the later event the altered run is refused at, where the
    /// field is first read there and not at the event altered.
    #[serde(default)]
    pub refused_at: Option<usize>,
    /// Where the field is read, for an altered run refused at a later event.
    #[serde(default)]
    pub why: Option<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// The name of the trace module the judge writes of a run `decl` declares.
pub fn run_module_name(decl: &EventsDecl) -> String {
    format!("{}{RUN_SUFFIX}", decl.module)
}

/// The keys of `other` that are none of `known`, as one problem that opens
/// with `place`; none where there is none.
fn unknown_in(place: &str, other: &BTreeMap<String, Value>, known: &[&str]) -> Option<String> {
    let unknown = unknown_keys(other, known);
    (!unknown.is_empty()).then(|| {
        format!(
            "{place}unknown keys {}",
            listed(&unknown.into_iter().collect())
        )
    })
}

/// The modules of the directories `decl` names beside the manifest's (its
/// `library`), each its file's name and its text, in the order of the
/// directories and of the names, and what is wrong with them, each as one
/// line: a path that is not relative or is no directory, a module of the
/// semantics there that is not the judge's ([`semantics_problems`]), and a
/// module that is in two places, the manifest's directory or another library.
/// A module of the semantics there that is the judge's is left out: the judge
/// stages its own.
fn library_of(dir: &Path, decl: &EventsDecl) -> (Vec<(String, String)>, Vec<String>) {
    let mut modules: Vec<(String, String)> = Vec::new();
    let mut problems = Vec::new();
    let named = |file: &Path| file.file_name().map(|n| n.to_string_lossy().into_owned());
    let mut found: BTreeMap<String, String> = files_with(dir, "tla")
        .iter()
        .filter_map(|file| Some((named(file)?, "the manifest's directory".to_string())))
        .collect();
    for library in &decl.library {
        let path = beside(dir, library);
        if Path::new(library).is_absolute() {
            problems.push(format!(
                "library {library:?} is no path relative to the manifest's directory"
            ));
            continue;
        }
        if !path.is_dir() {
            problems.push(format!("library {library:?} is no directory"));
            continue;
        }
        problems.extend(
            semantics_problems(&path)
                .into_iter()
                .map(|problem| format!("library {library}: {problem}")),
        );
        for file in files_with(&path, "tla") {
            let Some(name) = named(&file) else {
                continue;
            };
            let carried = SEMANTICS_MODULES
                .iter()
                .any(|(module, _)| name.strip_suffix(".tla") == Some(*module));
            if carried {
                continue;
            }
            if let Some(other) = found.get(&name) {
                problems.push(format!(
                    "{name} is in {other} and in the library {library}: a module is read from \
                     one place"
                ));
                continue;
            }
            match std::fs::read_to_string(&file) {
                Ok(text) => {
                    found.insert(name.clone(), format!("the library {library}"));
                    modules.push((name, text));
                }
                Err(e) => problems.push(format!("library {library}: {name} cannot be read: {e}")),
            }
        }
    }
    (modules, problems)
}

/// What the judge reads of the words of every module a run over `dir` and
/// `library` is staged with, by the modules' names: those of the manifest's
/// directory, those of its libraries, and the semantics the judge carries.
fn modules_read(dir: &Path, library: &[(String, String)]) -> BTreeMap<String, tla_lex::Module> {
    let beside_manifest = files_with(dir, "tla").into_iter().filter_map(|file| {
        let name = file.file_stem()?.to_string_lossy().into_owned();
        Some((name, crate::formal::models::read(&file)))
    });
    let of_libraries = library
        .iter()
        .filter_map(|(name, text)| Some((name.strip_suffix(".tla")?.to_string(), text.clone())));
    let carried = SEMANTICS_MODULES
        .iter()
        .map(|(module, text)| ((*module).to_string(), (*text).to_string()));
    beside_manifest
        .chain(of_libraries)
        .chain(carried)
        .map(|(name, text)| (name, tla_lex::read(&text)))
        .collect()
}

/// The constants the CONSTANTS sections of the configuration whose text is
/// `config_text` give a value or substitute, by their names.
fn given_by_config(config_text: &str) -> BTreeSet<String> {
    let section = constants_section(config_text);
    section
        .lines()
        .map(|line| line.split("\\*").next().unwrap_or(""))
        .flat_map(|line| GIVEN_BY_CONFIG.captures_iter(line))
        .map(|found| found[1].to_string())
        .collect()
}

/// The constants the judge gives for a run `decl` declares, each with what
/// gives it: the constant of the map's `events`, the constant of a
/// projection, and each constant of the header of `run`.
fn given_by_run(decl: &EventsDecl, run: Option<&EventRun>) -> Vec<(String, &'static str)> {
    let mut given: Vec<(String, &'static str)> = Vec::new();
    if let Some(events) = &decl.map.events {
        given.push((events.clone(), "map.events"));
    }
    if let Some(project) = &decl.project {
        given.push((project.constant.clone(), "project.constant"));
    }
    if let Some(run) = run {
        given.extend(
            run.constants
                .keys()
                .map(|name| (name.clone(), "the run's header")),
        );
    }
    given
}

/// What is wrong with the map module of `decl` and what the run gives it,
/// each as one line: a map module that is no module beside the manifest, a
/// file of the name of the module the judge writes, an operator the manifest
/// names that the map module and the modules it reads with no prefix do not
/// define or define of another number of arguments, a constant the judge
/// gives that they do not declare, that the configuration gives too or that
/// is given twice, and a name of theirs that is the judge's in the module it
/// writes.
fn map_problems(
    dir: &Path,
    decl: &EventsDecl,
    library: &[(String, String)],
    config_text: &str,
    run: Option<&EventRun>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let module = decl.module.as_str();
    if !is_tla_identifier(module) {
        problems.push(format!(
            "its map module {module:?} is named by no identifier of TLA+"
        ));
        return problems;
    }
    if !beside(dir, &format!("{module}.tla")).is_file() {
        problems.push(format!(
            "its map module {module} has no .tla beside the manifest"
        ));
        return problems;
    }
    let modules = modules_read(dir, library);
    let written = run_module_name(decl);
    if modules.contains_key(&written) {
        problems.push(format!(
            "{written}.tla is the module the judge writes of the run: no file of the manifest's \
             directory or of its libraries has that name"
        ));
    }
    let scope = tla_lex::in_scope(module, &modules);
    let read: Vec<(&str, &tla_lex::Module)> = scope
        .iter()
        .filter_map(|name| Some((name.as_str(), modules.get(name)?)))
        .collect();
    let arity_of = |name: &str| {
        read.iter()
            .find_map(|(_, module)| module.definitions.get(name))
            .map(|definition| definition.arity)
    };
    let declares_constant = |name: &str| {
        read.iter()
            .any(|(_, module)| module.constants.iter().any(|declared| declared == name))
    };
    let declares_variable = |name: &str| {
        read.iter()
            .any(|(_, module)| module.variables.iter().any(|declared| declared == name))
    };
    let operators = [
        ("init", Some(&decl.map.init), 0),
        ("step", Some(&decl.map.step), 1),
        ("hidden", decl.map.hidden.as_ref(), 1),
        ("next", Some(&decl.map.next), 0),
        ("vars", Some(&decl.map.vars), 0),
    ];
    for (key, name, takes) in operators {
        let Some(name) = name else {
            continue;
        };
        if !is_tla_identifier(name) {
            problems.push(format!(
                "map.{key} names {name:?}, which is no identifier of TLA+: it names an operator \
                 {module} or a module it extends defines"
            ));
            continue;
        }
        // The tuple of the model's variables may be one variable.
        if key == "vars" && declares_variable(name) {
            continue;
        }
        match arity_of(name) {
            None => problems.push(format!(
                "map.{key} names {name}, which neither {module} nor a module it extends defines"
            )),
            Some(arity) if arity != takes => problems.push(format!(
                "map.{key} names {name}, which takes {arity} argument(s), and the judge applies \
                 it to {}",
                if takes == 0 { "none" } else { "one, the event" }
            )),
            Some(_) => {}
        }
    }
    let by_config = given_by_config(config_text);
    let mut given: BTreeMap<&str, &str> = BTreeMap::new();
    let by_run = given_by_run(decl, run);
    for (name, by) in &by_run {
        if !is_tla_identifier(name) {
            problems.push(format!(
                "{by} names {name:?}, which is no identifier of TLA+: it names a constant"
            ));
            continue;
        }
        if !declares_constant(name) {
            problems.push(format!(
                "{by} gives {name}, which neither {module} nor a module it extends declares a \
                 constant"
            ));
        }
        if by_config.contains(name) {
            problems.push(format!(
                "{by} gives {name}, which {} gives too: a constant is given once",
                decl.config
            ));
        }
        if let Some(other) = given.insert(name, by) {
            problems.push(format!(
                "{other} and {by} both give {name}: a constant is given once"
            ));
        }
    }
    for (name, module) in &read {
        let named = module
            .definitions
            .keys()
            .chain(&module.variables)
            .chain(&module.constants);
        for word in named {
            if JUDGE_NAMES.contains(&word.as_str()) || word.starts_with(GIVEN_PREFIX) {
                problems.push(format!(
                    "{name}.tla names {word}, which is the judge's in the module it writes of \
                     the run"
                ));
            }
        }
    }
    problems
}

/// What is wrong with what `decl` declares of `run`, each as one line: a run
/// whose recorder lost an event, a projection by a field no event says, a
/// run declared refused at no event of it or with altered runs beside it, a
/// kind of event with neither an altered run nor a line of `unaltered` or
/// with both, a line of `unaltered` for no kind of the run or that says
/// nothing, and an altered run that is none.
fn run_problems(decl: &EventsDecl, run: &EventRun) -> Vec<String> {
    let mut problems = Vec::new();
    let events = run.events.len();
    if run.lost != 0 {
        problems.push(format!(
            "its recorder lost {} event(s): a gap may hide the event that breaks the model, so \
             the run judges nothing",
            run.lost
        ));
    }
    if let Some(project) = &decl.project {
        if readings(run, &project.field).is_empty() {
            problems.push(format!(
                "project: no event of the run says `{}`, so there is nothing to read it once for",
                project.field
            ));
        }
    }
    match decl.refused_at {
        Some(at) => {
            if at >= events {
                problems.push(format!(
                    "refused_at {at} names no event: the run has {events}"
                ));
            }
            if !decl.altered.is_empty() || !decl.unaltered.is_empty() {
                problems.push(
                    "a run declared to be refused has no altered run and no line of \
                     `unaltered`: it is refused where it is declared to be, and an alteration \
                     would be judged against a run no behaviour makes"
                        .to_string(),
                );
            }
        }
        None => {
            let kinds: BTreeSet<&str> = run.events.iter().map(Event::kind).collect();
            let altered: BTreeSet<&str> = decl
                .altered
                .iter()
                .map(|altered| altered.event.as_str())
                .collect();
            for kind in &kinds {
                match (altered.contains(kind), decl.unaltered.contains_key(*kind)) {
                    (true, true) => problems.push(format!(
                        "a {kind} event has an altered run and a line of `unaltered`: a kind is \
                         a step of the model or it is none"
                    )),
                    (false, false) => problems.push(format!(
                        "no altered run of a {kind} event and no line of `unaltered` for it, so \
                         nothing shows the judge refuses a wrong one (docs/adr/0115, D4)"
                    )),
                    _ => {}
                }
            }
            for (kind, why) in &decl.unaltered {
                if !kinds.contains(kind.as_str()) {
                    problems.push(format!(
                        "`unaltered` names {kind}, and the run holds no event of that kind"
                    ));
                } else if why.trim().is_empty() {
                    problems.push(format!(
                        "`unaltered` says nothing of why no change of a {kind} event is refused"
                    ));
                }
            }
        }
    }
    for altered in &decl.altered {
        let at = altered.at;
        let place = format!("events[{at}] altered: ");
        problems.extend(unknown_in(&place, &altered.other, ALTERED_EVENT_KEYS));
        if let Err(problem) = run.altered(at, &altered.event, &altered.field, &altered.value) {
            problems.push(problem);
        }
        let says_why = altered
            .why
            .as_deref()
            .is_some_and(|why| !why.trim().is_empty());
        match altered.refused_at {
            Some(later) if later <= at => problems.push(format!(
                "{place}refused_at {later} is not after the event altered: an altered run \
                 refused where it was altered names none"
            )),
            Some(later) if later >= events => problems.push(format!(
                "{place}refused_at {later} names no event: the run has {events}"
            )),
            Some(later) if !says_why => problems.push(format!(
                "{place}it is refused at events[{later}] and not where it was altered, and \
                 `why` does not say where `{}` is read",
                altered.field
            )),
            None if altered.why.is_some() => problems.push(format!(
                "{place}`why` says where a later event reads the field, and no `refused_at` \
                 names one"
            )),
            _ => {}
        }
    }
    problems
}

/// What is wrong with an event run's declaration, each as one line: a key
/// the judge does not know, a run that is no `.jsonl` file, cannot be read
/// or is no event run, a configuration that cannot be read, a library that
/// is no directory of modules read from one place, a map whose operators and
/// constants the modules do not have as the manifest names them, and a run
/// that is not declared with its altered runs or its refusal.
pub fn events_problems(dir: &Path, decl: &EventsDecl) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    problems.extend(unknown_in("", &decl.other, EVENTS_KEYS));
    problems.extend(unknown_in("map: ", &decl.map.other, MAP_KEYS));
    if let Some(project) = &decl.project {
        problems.extend(unknown_in("project: ", &project.other, PROJECT_KEYS));
    }
    if !decl.trace.ends_with(".jsonl") {
        problems.push("an event run is a file of JSON Lines, named `.jsonl`".to_string());
    }
    let (library, library_problems) = library_of(dir, decl);
    problems.extend(library_problems);
    let config_text = match std::fs::read_to_string(beside(dir, &decl.config)) {
        Ok(text) => text,
        Err(e) => {
            problems.push(format!("{} cannot be read: {e}", decl.config));
            String::new()
        }
    };
    let run = match std::fs::read_to_string(beside(dir, &decl.trace)) {
        Ok(text) => match EventRun::from_jsonl(&text) {
            Ok(run) => Some(run),
            Err(problem) => {
                problems.push(problem);
                None
            }
        },
        Err(e) => {
            problems.push(format!("cannot be read: {e}"));
            None
        }
    };
    problems.extend(map_problems(
        dir,
        decl,
        &library,
        &config_text,
        run.as_ref(),
    ));
    if let Some(run) = &run {
        problems.extend(run_problems(decl, run));
    }
    problems
}

/// The values the events of `run` give `field`, each once as TLA+ reads it,
/// in the order they first appear: what a run projected by that field is
/// read once for each of.
fn readings<'a>(run: &'a EventRun, field: &str) -> Vec<&'a EventValue> {
    let mut seen: Vec<&EventValue> = Vec::new();
    for value in run.events.iter().filter_map(|event| event.get(field)) {
        if !seen.iter().any(|before| before.tla() == value.tla()) {
            seen.push(value);
        }
    }
    seen
}

/// What `run` gives the constants of its model under `decl`, each the
/// constant's name and its value as TLA+ writes it: the constants of its
/// header, and the constant of the projection where the run is read for
/// `projected`.
fn given_values(
    decl: &EventsDecl,
    run: &EventRun,
    projected: Option<&EventValue>,
) -> Vec<(String, String)> {
    let mut given: Vec<(String, String)> = run
        .constants
        .iter()
        .map(|(name, value)| (name.clone(), value.tla()))
        .collect();
    if let (Some(project), Some(value)) = (&decl.project, projected) {
        given.push((project.constant.clone(), value.tla()));
    }
    given
}

/// The trace module of `run` over the map module `decl` names: each event a
/// row as it is, the step the map makes of it, the steps the map leaves
/// unrecorded before it, and every step held to the model's next-state
/// relation; read for `projected` where the run is projected.
pub fn run_module(decl: &EventsDecl, run: &EventRun, projected: Option<&EventValue>) -> String {
    let module = &decl.module;
    let map = &decl.map;
    let given: Vec<String> = given_values(decl, run, projected)
        .iter()
        .map(|(name, value)| format!("{GIVEN_PREFIX}{name} == {value}"))
        .collect();
    let rows: Vec<String> = run.events.iter().map(Event::tla).collect();
    cursor::module(&cursor::TraceModule {
        name: &run_module_name(decl),
        about: &format!(
            "An event run as a behaviour the model {module} maps it to must have\n\
             (docs/adr/0211, D9), written by sce-codegen formal traces and not kept: each\n\
             event is the step {} makes of it, and every step is one of {} or\n\
             leaves {} as it was.",
            map.step, map.next, map.vars
        ),
        extends: &format!("{module}, Integers, Sequences"),
        given: &given,
        rows: &rows,
        step: &format!("TraceStep({ROW}) == {}({ROW})", map.step),
        init: &map.init,
        hidden: map.hidden.as_deref(),
        within: Some(cursor::Within {
            next: &map.next,
            vars: &map.vars,
        }),
    })
}

/// The configuration the trace module of `run` is checked under: the
/// CONSTANTS of the map module's own configuration (`config_text`), a
/// substitution for each constant the run gives, and what the judge writes
/// of every trace module ([`cursor::config`]).
pub fn run_config(
    decl: &EventsDecl,
    config_text: &str,
    run: &EventRun,
    projected: Option<&EventValue>,
) -> String {
    let mut substituted: Vec<String> = given_values(decl, run, projected)
        .iter()
        .map(|(name, _)| format!("    {name} <- {GIVEN_PREFIX}{name}"))
        .collect();
    if let Some(events) = &decl.map.events {
        substituted.push(format!("    {events} <- TraceSteps"));
    }
    let mut constants = constants_section(config_text);
    if !substituted.is_empty() {
        if !constants.is_empty() {
            constants.push('\n');
        }
        constants.push_str("CONSTANTS\n");
        constants.push_str(&substituted.join("\n"));
    }
    cursor::config(&constants, &[])
}

/// What the judge made of one event run: the verdict, what the checker
/// printed of it, and, for a run read once for each value of a field, the
/// reading that refused it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Verdict {
    judged: Judged,
    output: String,
    reading: Option<String>,
}

/// How one reading of a run is judged: the value the run is read for, or
/// none for a run that is not projected, to the verdict and what was printed.
type ReadingJudge<'a> =
    dyn FnMut(Option<&EventValue>) -> Result<(Judged, String), FormalError> + 'a;

/// The place a verdict refuses a run at; none for a run accepted or not
/// judged.
fn refused_place(judged: &Judged) -> Option<usize> {
    match judged {
        Judged::RefusedAt(at) | Judged::ArrivalUnsettled(at) | Judged::Violated { at, .. } => {
            Some(*at)
        }
        Judged::Accepted | Judged::NoVerdict(_) => None,
    }
}

/// The verdict on a run read once for each of `values`, the constant
/// `constant` given each in turn (docs/adr/0211, D11): accepted where every
/// reading accepts it, refused at the earliest event any reading refuses,
/// and not judged where a reading is not.
fn judged_by_readings(
    constant: &str,
    values: &[&EventValue],
    ask: &mut ReadingJudge<'_>,
) -> Result<Verdict, FormalError> {
    let mut refused: Option<(usize, Verdict)> = None;
    let mut printed = String::new();
    if values.is_empty() {
        let why = format!("no event of the run says the field {constant} is given the values of");
        return Ok(Verdict {
            judged: Judged::NoVerdict(why.clone()),
            output: why,
            reading: None,
        });
    }
    for value in values {
        let (judged, output) = ask(Some(*value))?;
        if judged == Judged::Accepted {
            printed = output;
            continue;
        }
        let verdict = Verdict {
            reading: Some(format!("{constant} = {}", value.tla())),
            judged,
            output,
        };
        let Some(at) = refused_place(&verdict.judged) else {
            return Ok(verdict);
        };
        if refused.as_ref().is_none_or(|(earliest, _)| at < *earliest) {
            refused = Some((at, verdict));
        }
    }
    Ok(match refused {
        Some((_, verdict)) => verdict,
        None => Verdict {
            judged: Judged::Accepted,
            output: printed,
            reading: None,
        },
    })
}

/// The verdict of TLC on `run`, a run `decl` declares or an alteration of
/// it, under the configuration whose text is `config_text` and with the
/// modules of `library` beside those of the manifest's directory.
fn judge_events(
    checkers: Checkers<'_>,
    decl: &EventsDecl,
    config_text: &str,
    library: &[(String, String)],
    run: &EventRun,
) -> Result<Verdict, FormalError> {
    let carried = run_module_name(decl);
    let mut ask = |projected: Option<&EventValue>| -> Result<(Judged, String), FormalError> {
        let (judged, output, _) = cursor::judge(
            checkers,
            &carried,
            &run_module(decl, run, projected),
            &run_config(decl, config_text, run, projected),
            library,
        )?;
        Ok((judged, output))
    };
    match &decl.project {
        None => {
            let (judged, output) = ask(None)?;
            Ok(Verdict {
                judged,
                output,
                reading: None,
            })
        }
        Some(project) => {
            judged_by_readings(&project.constant, &readings(run, &project.field), &mut ask)
        }
    }
}

/// The event at `at` of `run` as a line of the report names it.
fn event_named(run: &EventRun, at: usize) -> String {
    match run.events.get(at) {
        Some(event) => format!("events[{at}] ({})", event.kind()),
        None => format!("events[{at}]"),
    }
}

/// What is wrong with the verdict on a run declared to be a behaviour of the
/// model of `decl`, each event named by `named`; none where it is accepted.
fn not_accepted(
    decl: &EventsDecl,
    verdict: Verdict,
    named: &dyn Fn(usize) -> String,
) -> Option<String> {
    let read = verdict
        .reading
        .map_or(String::new(), |reading| format!(", read with {reading}"));
    let module = &decl.module;
    match verdict.judged {
        Judged::Accepted => None,
        Judged::RefusedAt(at) => Some(format!(
            "the run is no behaviour of {module}{read}: neither the step {} makes of it nor a \
             step the run does not record explains {}",
            decl.map.step,
            named(at)
        )),
        Judged::Violated { invariant, at } => Some(format!(
            "the run breaks {invariant} of {module}{read} at {}",
            named(at)
        )),
        Judged::ArrivalUnsettled(at) => Some(format!(
            "refused at {} for an arrival, which no event run says",
            named(at)
        )),
        Judged::NoVerdict(why) => Some(why),
    }
}

/// Judge one event run and its altered runs, or the run declared to be
/// refused; each line to `report` and `tally`, the manifest shown as
/// `manifest`.
pub(super) fn check_events(
    checkers: Checkers<'_>,
    decl: &EventsDecl,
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
    let (library, _) = library_of(dir, decl);
    let run = EventRun::from_jsonl(&run_text).map_err(declaration)?;
    let shown = format!("{name} under {}", decl.config);
    let verdict = judge_events(checkers, decl, &config_text, &library, &run)?;
    let output = verdict.output.clone();
    let named = |at: usize| event_named(&run, at);
    let (wrong, ok) = match decl.refused_at {
        Some(at) => (
            refused_as_declared(verdict.judged, at, &named),
            format!("refused at {}, as declared", named(at)),
        ),
        None => {
            let read = decl.project.as_ref().map_or(String::new(), |project| {
                format!(
                    ", read once for each of the {} value(s) of `{}`",
                    readings(&run, &project.field).len(),
                    project.field
                )
            });
            (
                not_accepted(decl, verdict, &named),
                format!(
                    "a behaviour of {} ({} events{read}), to TLC",
                    decl.module,
                    run.events.len()
                ),
            )
        }
    };
    tally.judged(report, checkers.answers, &shown, wrong, &ok, &output);
    for altered in &decl.altered {
        let at = altered.at;
        let shown_alteration = format!("{shown} with events[{at}] `{}` altered", altered.field);
        let altered_run = run
            .altered(at, &altered.event, &altered.field, &altered.value)
            .map_err(declaration)?;
        let verdict = judge_events(checkers, decl, &config_text, &library, &altered_run)?;
        let named = |at: usize| event_named(&altered_run, at);
        let (wrong, ok) = match altered.refused_at {
            Some(later) => (
                refused_as_declared(verdict.judged, later, &named),
                format!(
                    "refused at {}, where `{}` is read",
                    named(later),
                    altered.field
                ),
            ),
            None => (
                refused_where_altered(verdict.judged, at, "event", "recorded", &named),
                "refused there".to_string(),
            ),
        };
        tally.judged(
            report,
            checkers.answers,
            &shown_alteration,
            wrong,
            &ok,
            &verdict.output,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A model of the tokens each party holds, in a library beside the map.
    const MODEL: &str = "---- MODULE Model ----\nEXTENDS Naturals\nCONSTANTS Parties, Quota\n\
        VARIABLE held\nvars == <<held>>\nInit == held = [p \\in Parties |-> 0]\n\
        Next == \\E p \\in Parties : held' = [held EXCEPT ![p] = @ + 1]\n====\n";

    /// Its map: a take is a step of the party it names.
    const MAP: &str = "---- MODULE DeskMap ----\nEXTENDS Model\nCONSTANTS Events, Self\n\
        Seen == {Events[i].who : i \\in DOMAIN Events}\n\
        Recorded(e) == held' = [held EXCEPT ![e.who] = @ + 1]\n\
        Unrecorded(e) == UNCHANGED vars\nBoth(a, b) == a = b\n====\n";

    const CONFIG: &str = "CONSTANTS\n    Parties <- Seen\n";

    const RUN: &str = "{\"v\": 1, \"lost\": 0, \"constants\": {\"Quota\": 2}}\n\
        {\"event\": \"take\", \"who\": \"p1\"}\n\
        {\"event\": \"note\", \"text\": \"between\"}\n\
        {\"event\": \"take\", \"who\": \"p2\"}\n";

    fn entry() -> Value {
        json!({
            "trace": "runs/a.jsonl", "module": "DeskMap", "config": "DeskMap.cfg",
            "library": ["lib"],
            "map": {
                "init": "Init", "step": "Recorded", "hidden": "Unrecorded",
                "next": "Next", "vars": "vars", "events": "Events",
            },
            "altered": [{"at": 0, "event": "take", "field": "who", "value": "p2"}],
            "unaltered": {"note": "a note is no step of the model"},
        })
    }

    fn decl() -> EventsDecl {
        serde_json::from_value(entry()).expect("a declaration")
    }

    /// The declaration's checks, judged here with no TLC.
    struct Fixture {
        dir: crate::formal::WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: crate::formal::WorkDir::new("test-events").expect("a working directory"),
            };
            for folder in ["lib", "runs"] {
                std::fs::create_dir_all(fixture.dir.path().join(folder)).expect("a directory");
            }
            fixture.put("lib/Model.tla", MODEL);
            fixture.put("DeskMap.tla", MAP);
            fixture.put("DeskMap.cfg", CONFIG);
            fixture.put("runs/a.jsonl", RUN);
            fixture
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.dir.path().join(name), text).expect("written");
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "events": [entry()]})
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

        fn some_problem(&self, manifest: &Value, phrase: &str) {
            let problems = self.declared(manifest);
            assert!(
                problems.iter().any(|problem| problem.contains(phrase)),
                "expected a problem saying {phrase:?}, got {problems:?}"
            );
        }

        /// The manifest with `edit` made of its one entry has the one
        /// problem `phrase`.
        fn refused(&self, phrase: &str, edit: &dyn Fn(&mut Value)) {
            let mut manifest = self.manifest();
            edit(&mut manifest["events"][0]);
            self.one_problem(&manifest, phrase);
        }
    }

    /// docs/adr/0211, D9. Turns red if an entry that is whole is refused, a
    /// key the judge does not know is taken, or an operator of the map is
    /// taken that the modules do not define, define of another number of
    /// arguments, or that is no name.
    #[test]
    fn an_event_run_is_declared_with_a_map_the_modules_define() {
        let fixture = Fixture::new();
        assert_eq!(fixture.declared(&fixture.manifest()), Vec::<String>::new());
        fixture.refused("runs/a.jsonl: unknown keys ['note']", &|entry| {
            entry["note"] = json!("x")
        });
        fixture.refused("map: unknown keys ['skip']", &|entry| {
            entry["map"]["skip"] = json!("x")
        });
        fixture.refused(
            "its map module Absent has no .tla beside the manifest",
            &|entry| entry["module"] = json!("Absent"),
        );
        fixture.refused(
            "its map module \"Desk-Map\" is named by no identifier",
            &|entry| entry["module"] = json!("Desk-Map"),
        );
        fixture.refused("Absent.cfg cannot be read", &|entry| {
            entry["config"] = json!("Absent.cfg")
        });
        fixture.refused(
            "map.step names Recrded, which neither DeskMap nor a module it extends defines",
            &|entry| entry["map"]["step"] = json!("Recrded"),
        );
        fixture.refused(
            "map.step names Both, which takes 2 argument(s), and the judge applies it to one, \
             the event",
            &|entry| entry["map"]["step"] = json!("Both"),
        );
        fixture.refused(
            "map.init names Recorded, which takes 1 argument(s), and the judge applies it to none",
            &|entry| entry["map"]["init"] = json!("Recorded"),
        );
        fixture.refused(
            "map.hidden names Init, which takes 0 argument(s)",
            &|entry| entry["map"]["hidden"] = json!("Init"),
        );
        fixture.refused(
            "map.next names \"M!Next\", which is no identifier of TLA+",
            &|entry| entry["map"]["next"] = json!("M!Next"),
        );
        // The tuple of the model's variables may be its one variable.
        let mut one_variable = fixture.manifest();
        one_variable["events"][0]["map"]["vars"] = json!("held");
        assert_eq!(fixture.declared(&one_variable), Vec::<String>::new());
        // A map with no step unrecorded and no use for the events names
        // neither.
        let mut bare = fixture.manifest();
        let map = bare["events"][0]["map"].as_object_mut().expect("a map");
        map.remove("hidden");
        map.remove("events");
        assert_eq!(fixture.declared(&bare), Vec::<String>::new());
    }

    /// docs/adr/0211, D9. Turns red if the judge gives a constant no module
    /// declares, one the configuration gives too, or one twice; or writes its
    /// module over a name a module of the repository has.
    #[test]
    fn what_a_run_gives_is_a_constant_the_modules_declare_given_once() {
        let fixture = Fixture::new();
        fixture.refused(
            "map.events gives Seen, which neither DeskMap nor a module it extends declares a \
             constant",
            &|entry| entry["map"]["events"] = json!("Seen"),
        );
        fixture.refused(
            "map.events and project.constant both give Events: a constant is given once",
            &|entry| entry["project"] = json!({"field": "who", "constant": "Events"}),
        );
        fixture.refused("project: unknown keys ['note']", &|entry| {
            entry["project"] = json!({"field": "who", "constant": "Self", "note": 1})
        });
        fixture.refused("project: no event of the run says `whom`", &|entry| {
            entry["project"] = json!({"field": "whom", "constant": "Self"})
        });
        let mut projected = fixture.manifest();
        projected["events"][0]["project"] = json!({"field": "who", "constant": "Self"});
        assert_eq!(fixture.declared(&projected), Vec::<String>::new());

        fixture.put(
            "DeskMap.cfg",
            "CONSTANTS\n    Parties <- Seen\n    Quota = 3\n",
        );
        fixture.one_problem(
            &fixture.manifest(),
            "the run's header gives Quota, which DeskMap.cfg gives too: a constant is given once",
        );
        fixture.put("DeskMap.cfg", CONFIG);
        fixture.put("runs/a.jsonl", &RUN.replace("Quota", "Limit"));
        fixture.one_problem(
            &fixture.manifest(),
            "the run's header gives Limit, which neither DeskMap nor a module it extends declares",
        );
        fixture.put("runs/a.jsonl", RUN);

        fixture.put("DeskMap.tla", &MAP.replace("Both(a, b)", "TraceSteps"));
        fixture.one_problem(
            &fixture.manifest(),
            "DeskMap.tla names TraceSteps, which is the judge's in the module it writes",
        );
        fixture.put("DeskMap.tla", MAP);
        fixture.put("DeskMapRun.tla", "");
        fixture.one_problem(
            &fixture.manifest(),
            "DeskMapRun.tla is the module the judge writes of the run",
        );
    }

    /// docs/adr/0211, D2. Turns red if a library may be named by a path that
    /// is not relative or is no directory, a module may be in two places, or
    /// a module of the semantics there may be another than the judge's.
    #[test]
    fn a_library_is_a_directory_beside_the_manifest_whose_modules_are_in_one_place() {
        let fixture = Fixture::new();
        let absolute = fixture.dir.path().join("lib");
        let mut manifest = fixture.manifest();
        manifest["events"][0]["library"] = json!([absolute.to_string_lossy()]);
        fixture.some_problem(&manifest, "is no path relative to the manifest's directory");
        manifest["events"][0]["library"] = json!(["nolib"]);
        fixture.some_problem(&manifest, "library \"nolib\" is no directory");
        // Without its library the map module reads no model.
        fixture.some_problem(
            &manifest,
            "map.next names Next, which neither DeskMap nor a module it extends defines",
        );
        fixture.put("lib/DeskMap.tla", MAP);
        fixture.one_problem(
            &fixture.manifest(),
            "DeskMap.tla is in the manifest's directory and in the library lib: a module is \
             read from one place",
        );
        std::fs::remove_file(fixture.dir.path().join("lib/DeskMap.tla")).expect("removed");
        fixture.put("lib/Values.tla", "---- MODULE Values ----\n====\n");
        fixture.one_problem(
            &fixture.manifest(),
            "library lib: Values.tla is not the semantics this judge carries",
        );
    }

    /// docs/adr/0211, D8 and D12. Turns red if a run that lost an event is
    /// judged, a kind of event may be left with neither an altered run nor a
    /// reason for none or have both, a run declared refused may name no event
    /// or have altered runs, an altered run may be refused later with no
    /// reason said, or a run may be declared twice or left undeclared.
    #[test]
    fn an_event_run_is_declared_with_an_altered_run_of_each_kind_or_why_it_has_none() {
        let fixture = Fixture::new();
        fixture.refused(
            "no altered run of a take event and no line of `unaltered` for it",
            &|entry| entry["altered"] = json!([]),
        );
        fixture.refused(
            "a take event has an altered run and a line of `unaltered`",
            &|entry| entry["unaltered"]["take"] = json!("x"),
        );
        fixture.refused(
            "`unaltered` names gone, and the run holds no event of that kind",
            &|entry| entry["unaltered"]["gone"] = json!("x"),
        );
        fixture.refused(
            "`unaltered` says nothing of why no change of a note event is refused",
            &|entry| entry["unaltered"]["note"] = json!(" "),
        );
        fixture.refused(
            "a run declared to be refused has no altered run and no line of `unaltered`",
            &|entry| entry["refused_at"] = json!(1),
        );
        fixture.refused("refused_at 3 names no event: the run has 3", &|entry| {
            let declared = entry.as_object_mut().expect("an entry");
            declared.remove("altered");
            declared.remove("unaltered");
            declared.insert("refused_at".to_string(), json!(3));
        });
        fixture.refused("events[0] altered: unknown keys ['note']", &|entry| {
            entry["altered"][0]["note"] = json!("x")
        });
        fixture.refused("the alteration changes nothing", &|entry| {
            entry["altered"][0]["value"] = json!("p1")
        });
        fixture.refused(
            "events[0] altered: refused_at 0 is not after the event altered",
            &|entry| {
                entry["altered"][0]["refused_at"] = json!(0);
                entry["altered"][0]["why"] = json!("x");
            },
        );
        fixture.refused(
            "events[0] altered: refused_at 3 names no event: the run has 3",
            &|entry| {
                entry["altered"][0]["refused_at"] = json!(3);
                entry["altered"][0]["why"] = json!("x");
            },
        );
        fixture.refused(
            "it is refused at events[2] and not where it was altered, and `why` does not say \
             where `who` is read",
            &|entry| entry["altered"][0]["refused_at"] = json!(2),
        );
        fixture.refused(
            "`why` says where a later event reads the field, and no `refused_at` names one",
            &|entry| entry["altered"][0]["why"] = json!("x"),
        );
        let mut later = fixture.manifest();
        later["events"][0]["altered"][0]["refused_at"] = json!(2);
        later["events"][0]["altered"][0]["why"] = json!("the party is read at its next take");
        assert_eq!(fixture.declared(&later), Vec::<String>::new());

        let mut twice = fixture.manifest();
        twice["events"]
            .as_array_mut()
            .expect("a list")
            .push(entry());
        fixture.one_problem(&twice, "runs/a.jsonl: declared twice under DeskMap.cfg");
        let none = json!({"v": 1, "events": []});
        fixture.one_problem(&none, "the manifest declares no run");

        fixture.put("runs/a.jsonl", &RUN.replace("\"lost\": 0", "\"lost\": 2"));
        fixture.one_problem(&fixture.manifest(), "its recorder lost 2 event(s)");
        fixture.put("runs/a.jsonl", "{\"v\": 1, \"lost\": 0}\n");
        fixture.some_problem(
            &fixture.manifest(),
            "an event run of no event shows nothing",
        );
        fixture.put("runs/a.jsonl", RUN);
        fixture.put("runs/b.jsonl", RUN);
        fixture.one_problem(
            &fixture.manifest(),
            "b.jsonl: an event run the manifest does not declare",
        );
        fixture.put("runs/a.json", RUN);
        let mut named = fixture.manifest();
        named["events"][0]["trace"] = json!("runs/a.json");
        fixture.some_problem(
            &named,
            "an event run is a file of JSON Lines, named `.jsonl`",
        );
    }

    /// docs/adr/0211, D7, D9 and D10. Turns red if the trace module loses an
    /// event or a field of one, the map's step or its unrecorded steps, the
    /// model's next-state relation every step is held to, or what the run
    /// gives a constant; or the configuration loses a substitution or keeps
    /// more of the map's own than its constants.
    #[test]
    fn the_trace_module_of_an_event_run_is_its_events_under_the_map_and_within_the_model() {
        let decl = decl();
        let run = EventRun::from_jsonl(RUN).expect("a run");
        let module = run_module(&decl, &run, None);
        for said in [
            "---- MODULE DeskMapRun ----",
            "EXTENDS DeskMap, Integers, Sequences",
            "VARIABLE traceCursor",
            "TraceGiven_Quota == 2",
            "TraceSteps == <<\n    [event |-> \"take\", who |-> \"p1\"],\n    \
             [event |-> \"note\", text |-> \"between\"],\n    \
             [event |-> \"take\", who |-> \"p2\"]\n>>",
            "TraceStep(traceRow) == Recorded(traceRow)",
            "TraceInit == Init /\\ traceCursor = 1",
            "\\/ /\\ Unrecorded(TraceSteps[traceCursor])\n          /\\ UNCHANGED traceCursor",
            "    /\\ (Next \\/ UNCHANGED vars)\n",
            "TraceUnfinished == traceCursor <= Len(TraceSteps)",
        ] {
            assert!(module.contains(said), "{said:?} in\n{module}");
        }
        assert_eq!(
            run_config(
                &decl,
                &format!("SPECIFICATION Spec\n{CONFIG}INVARIANTS\n    Safe\n"),
                &run,
                None
            ),
            "CONSTANTS\n    Parties <- Seen\nCONSTANTS\n    Quota <- TraceGiven_Quota\n    \
             Events <- TraceSteps\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    \
             TraceUnfinished\nCHECK_DEADLOCK FALSE\n"
        );

        let mut bare = decl.clone();
        bare.map.hidden = None;
        bare.map.events = None;
        let one = EventRun::from_jsonl("{\"v\": 1, \"lost\": 0}\n{\"event\": \"take\"}\n")
            .expect("a run");
        let module = run_module(&bare, &one, None);
        assert!(
            module.contains(
                "    /\\ TraceStep(TraceSteps[traceCursor])\n    \
                 /\\ traceCursor' = traceCursor + 1\n    /\\ (Next \\/ UNCHANGED vars)\n"
            ),
            "{module}"
        );
        assert!(!module.contains("TraceGiven_"), "{module}");
        assert_eq!(
            run_config(&bare, "SPECIFICATION Spec\n", &one, None),
            "\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    TraceUnfinished\n\
             CHECK_DEADLOCK FALSE\n"
        );
    }

    /// docs/adr/0211, D11. Turns red if a projected run is not read once for
    /// each value of its field in the order they first appear, a reading is
    /// not given its value, a run one reading refuses is accepted, the
    /// refusal is not the earliest, or a reading that judged nothing is read
    /// as one that accepted.
    #[test]
    fn a_projected_run_is_read_once_for_each_value_and_refused_at_the_earliest() {
        let mut decl = decl();
        decl.project = Some(
            serde_json::from_value(json!({"field": "who", "constant": "Self"}))
                .expect("a projection"),
        );
        let text = format!("{RUN}{{\"event\": \"take\", \"who\": \"p1\"}}\n");
        let run = EventRun::from_jsonl(&text).expect("a run");
        let values = readings(&run, "who");
        let shown: Vec<String> = values.iter().map(|value| value.tla()).collect();
        assert_eq!(shown, ["\"p1\"", "\"p2\""]);
        let module = run_module(&decl, &run, Some(values[1]));
        assert!(module.contains("TraceGiven_Self == \"p2\""), "{module}");
        let config = run_config(&decl, CONFIG, &run, Some(values[1]));
        assert!(
            config.contains(
                "CONSTANTS\n    Quota <- TraceGiven_Quota\n    Self <- TraceGiven_Self\n    \
                 Events <- TraceSteps\n"
            ),
            "{config}"
        );

        let answered = |answers: &[Judged]| -> (Verdict, usize) {
            let mut asked = 0;
            let mut next = answers.iter().cloned();
            let verdict =
                judged_by_readings("Self", &values, &mut |projected: Option<&EventValue>| {
                    asked += 1;
                    assert_eq!(
                        projected.map(EventValue::tla),
                        Some(shown[asked - 1].clone())
                    );
                    Ok((next.next().expect("an answer"), format!("printed {asked}")))
                })
                .expect("judged");
            (verdict, asked)
        };
        let reading = |value: &str| Some(format!("Self = \"{value}\""));
        let verdict = |judged: Judged, printed: usize, read: Option<String>| Verdict {
            judged,
            output: format!("printed {printed}"),
            reading: read,
        };
        assert_eq!(
            answered(&[Judged::Accepted, Judged::Accepted]),
            (verdict(Judged::Accepted, 2, None), 2)
        );
        assert_eq!(
            answered(&[Judged::Accepted, Judged::RefusedAt(3)]),
            (verdict(Judged::RefusedAt(3), 2, reading("p2")), 2)
        );
        assert_eq!(
            answered(&[Judged::RefusedAt(2), Judged::RefusedAt(1)]),
            (verdict(Judged::RefusedAt(1), 2, reading("p2")), 2)
        );
        assert_eq!(
            answered(&[Judged::RefusedAt(1), Judged::RefusedAt(1)]),
            (verdict(Judged::RefusedAt(1), 1, reading("p1")), 2)
        );
        let unjudged = Judged::NoVerdict("TLC answered 150".to_string());
        assert_eq!(
            answered(&[unjudged.clone(), Judged::Accepted]),
            (verdict(unjudged, 1, reading("p1")), 1)
        );
        let none = judged_by_readings("Self", &[], &mut |_: Option<&EventValue>| {
            panic!("a run of no reading asks no checker")
        })
        .expect("judged");
        assert!(matches!(none.judged, Judged::NoVerdict(_)), "{none:?}");

        let named = |at: usize| event_named(&run, at);
        assert_eq!(
            not_accepted(&decl, verdict(Judged::Accepted, 2, None), &named),
            None
        );
        let refused = not_accepted(
            &decl,
            verdict(Judged::RefusedAt(2), 2, reading("p2")),
            &named,
        )
        .expect("a run refused is not accepted");
        assert!(
            refused.contains(
                "the run is no behaviour of DeskMap, read with Self = \"p2\": neither the step \
                 Recorded makes of it nor a step the run does not record explains events[2] (take)"
            ),
            "{refused}"
        );
        assert_eq!(event_named(&run, 9), "events[9]");
    }
}
