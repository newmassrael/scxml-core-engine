// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The paths of one machine's model, chosen as its tests (docs/adr/0156, D16):
//! every row of the machine's transition table a goal, a path that meets each
//! goal chosen from the model, and the suite written as scenarios every lane
//! replays, so no expected value of a test is written by hand.
//!
//! Each goal has a trap, the invariant that the goal is never met where the
//! machine is quiet (Gargantini and Heitmeyer, ESEC/FSE 1999). TLC searches
//! breadth first with one worker, so the run it gives of a trap's violation is
//! a shortest path that meets the goal, and the same on every machine. The
//! goals are taken in the order of the table, and a goal a path already chosen
//! meets gets no search: the suite is chosen greedily, and is not said to be
//! the smallest. A path ends where the machine is quiet, since each lane's
//! harness runs the machine to rest after the last input; what it meets is
//! kept by the history variable `met` of the properties module
//! ([`super::properties::write_meeting`]).
//!
//! The search runs over the properties module, under the assumptions the
//! properties document names and within the exploration of the same machine. A
//! trap that holds is the answer that no path within the exploration meets its
//! goal: the goal is named with each bound the search reached, as a verdict
//! names one ([`super::verdicts`]), or as met by no path of the whole space.
//!
//! The suite is a directory: [`SUITE_FILE`], the record of each goal and of
//! each path (`schemas/sce-formal-paths.v1.schema.json`), and each path as
//! `<name>.scenario.json`, in the run trace form ([`super::behaviour`]).
//! Each lane's harness replays every path and writes its run beside it as
//! `<name>.<lane>.json`, and [`judge_replays`] judges the runs as
//! [`super::replay`] judges a scenario's. A suite that runs nothing shows
//! nothing: a selection that came back empty, or a lane that replayed none of
//! the suite, is refused by name (`formal/no-paths`).
//!
//! A goal is of a kind, a row now; the clauses of a promise a refinement
//! declares (docs/adr/0156, D6) join as a kind of their own, a variant of
//! [`Goal`] and a field of `met` ([`Met`]), which changes nothing of the rows.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::models::Report;
use super::properties::{self, Check, Documents, Met, Spec, QUIET};
use super::replay::{self, SCENARIO_SUFFIX};
use super::verdicts::{self, Runner, Verdict};
use super::{tlc, toolchain, FormalError, WorkDir};
use crate::run_trace::{Fired, RunTrace, Step};

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-formal-paths.v1.schema.json` repeats.
pub const PATHS_SCHEMA_STATUS: &str = "pre-release";

/// What a suite's record names itself.
pub const RECORD: &str = "sce-formal-paths";

/// The version of the record's format this generator writes and reads.
pub const VERSION: u32 = 1;

/// The name of the record of a suite in its directory.
pub const SUITE_FILE: &str = "suite.json";

/// Why a machine with no written transition has no path: no row is a goal.
pub const NO_ROW: &str = "the machine has no written transition, so no row is a goal";

/// The digests a suite is of: the lowercase hex sha256 of the machine (with the
/// features it is built with where the exploration names them), of the
/// properties document with each observer's and the modules of the promise it
/// declares refined (docs/adr/0156, D6), and of the exploration, as a
/// judgement of the properties names them ([`verdicts::Digests`]). A suite
/// names no digest of the generator that chose it: it is kept beside the
/// documents, and would move with every change of the generator's sources
/// though no path moved; a generator that chooses other paths is found by
/// choosing them again and holding the suite to the one kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Digests {
    pub machine: String,
    pub properties: String,
    pub exploration: String,
}

impl Digests {
    /// The digests of `documents`.
    pub fn of(documents: &Documents) -> Self {
        let observers: Vec<(&str, &str)> = documents
            .observers
            .iter()
            .map(|observer| (observer.id.as_str(), observer.document.text.as_str()))
            .collect();
        let promise: Vec<(&str, &str)> = documents
            .promise
            .iter()
            .flat_map(|promise| &promise.modules)
            .map(|(module, text)| (module.as_str(), text.as_str()))
            .collect();
        Self {
            machine: verdicts::machine_digest(
                &documents.machine.text,
                documents.exploration.model.features.as_deref(),
                &documents.exploration.model.host_processors,
            ),
            properties: verdicts::properties_digest(
                &documents.properties.text,
                &observers,
                &promise,
            ),
            exploration: verdicts::digest(&[documents.exploration.text.as_bytes()]),
        }
    }
}

/// What a path is chosen to meet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Goal {
    /// A row of the transition table taken: a written transition, by its
    /// source and its place among that source's own, from 0
    /// (docs/SCE_TRANSITION_TABLE.md), as a run trace names it.
    Row { source: String, index: u32 },
}

impl Goal {
    /// The name of the path chosen by the goal's own trap, which its scenario's
    /// file and each lane's run of it are named by.
    pub fn path_name(&self) -> String {
        match self {
            Goal::Row { source, index } => format!("row-{source}-{index}"),
        }
    }
}

impl std::fmt::Display for Goal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Goal::Row { source, index } => write!(f, "row `{source}` {index}"),
        }
    }
}

/// What became of a goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Outcome {
    /// The path `path` of the suite meets it: chosen by the goal's own trap
    /// where `shortest`, so that no path meets it in fewer steps, or chosen
    /// for an earlier goal otherwise.
    Taken { path: String, shortest: bool },
    /// No path meets it: every reachable state was explored, and no bound was
    /// reached.
    UnreachedInTheWholeSpace,
    /// No path within the exploration meets it, and these bounds of the
    /// exploration were reached, so a path beyond them may.
    UnreachedWithin { bounds: Vec<String> },
}

/// One goal and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalOutcome {
    pub goal: Goal,
    pub outcome: Outcome,
}

/// One path of the suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathRecord {
    /// Its name, which its scenario's file is named by.
    pub name: String,
    /// Its steps of the interpreter and the inputs its environment gave, the
    /// count of the search's steps that reached its end.
    pub length: usize,
    /// Each goal a step of it meets, in their order.
    pub meets: Vec<Goal>,
}

/// A suite of the paths of one machine, as it is recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suite {
    /// [`RECORD`].
    pub record: String,
    /// [`VERSION`].
    pub v: u32,
    pub digests: Digests,
    /// Each goal, in the order of the table, and what became of it.
    pub goals: Vec<GoalOutcome>,
    /// Each path chosen, in the order it was chosen.
    pub paths: Vec<PathRecord>,
}

impl Suite {
    /// The record's text: the suite as pretty JSON, one newline at the end.
    pub fn to_text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("a suite serialises");
        text.push('\n');
        text
    }

    /// The suite recorded as `text`, when it is of the documents `current`
    /// names; else every reason it is not read: a suite of other documents is
    /// none of these.
    pub fn read(text: &str, current: &Digests) -> Result<Suite, Vec<String>> {
        let suite: Suite = serde_json::from_str(text)
            .map_err(|e| vec![format!("is no record of a suite of paths: {e}")])?;
        let mut problems = Vec::new();
        if suite.record != RECORD {
            problems.push(format!(
                "names itself {:?}, and a suite of paths is {RECORD:?}",
                suite.record
            ));
        }
        if suite.v != VERSION {
            problems.push(format!(
                "is of version {}, and this generator reads {VERSION}",
                suite.v
            ));
        }
        let recorded = &suite.digests;
        for (what, was, is) in [
            ("machine", &recorded.machine, &current.machine),
            ("properties", &recorded.properties, &current.properties),
            ("exploration", &recorded.exploration, &current.exploration),
        ] {
            if was != is {
                problems.push(format!(
                    "was chosen for the {what} of digest {was}, and the {what} is now of digest \
                     {is}: choose the paths again with `sce-codegen formal paths`"
                ));
            }
        }
        if problems.is_empty() {
            Ok(suite)
        } else {
            Err(problems)
        }
    }

    /// The line a goal's outcome is reported on.
    pub fn line(&self, goal: &GoalOutcome) -> String {
        match &goal.outcome {
            Outcome::Taken { path, shortest } => {
                let length = self
                    .paths
                    .iter()
                    .find(|chosen| &chosen.name == path)
                    .map_or(0, |chosen| chosen.length);
                if *shortest {
                    format!(
                        "{}: taken by {path}, {length} steps, a shortest path to it",
                        goal.goal
                    )
                } else {
                    format!("{}: taken by {path} ({length} steps)", goal.goal)
                }
            }
            Outcome::UnreachedInTheWholeSpace => format!(
                "{}: not reached: no path takes it in the whole space",
                goal.goal
            ),
            Outcome::UnreachedWithin { bounds } => format!(
                "{}: not reached within: {} reached",
                goal.goal,
                bounds.join("; ")
            ),
        }
    }

    /// The line that ends a report of the suite.
    pub fn summary(&self) -> String {
        let taken = self
            .goals
            .iter()
            .filter(|goal| matches!(goal.outcome, Outcome::Taken { .. }))
            .count();
        format!(
            "{} path(s) take {taken} of {} row(s)",
            self.paths.len(),
            self.goals.len()
        )
    }
}

/// The paths chosen of one machine: the suite and each path's scenario, by the
/// path's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub suite: Suite,
    pub scenarios: BTreeMap<String, RunTrace>,
}

/// One goal's trap in the paths module.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Trap {
    goal: Goal,
    /// The operator that states it.
    operator: String,
    /// What it states: that the goal is never met where the machine is quiet.
    predicate: String,
}

/// The trap of each written row of `rows`, numbered from 1 as the model
/// numbers them, in the order of the table: an initial or a default transition
/// is no goal.
fn traps(rows: &[Option<Fired>]) -> Vec<Trap> {
    rows.iter()
        .enumerate()
        .filter_map(|(at, row)| {
            let fired = row.as_ref()?;
            let number = at + 1;
            Some(Trap {
                goal: Goal::Row {
                    source: fired.source.clone(),
                    index: fired.index,
                },
                operator: format!("Row{number}Trap"),
                predicate: format!("~({QUIET} /\\ {number} \\in met.{})", Met::Rows.field()),
            })
        })
        .collect()
}

/// The text of the paths module `module`: one trap per goal, over the
/// properties module `properties` of the machine `machine`, which it extends.
fn paths_module(module: &str, properties: &str, machine: &str, traps: &[Trap]) -> String {
    let mut text = format!("---- MODULE {module} ----\n");
    for comment in [
        format!("\\* The traps of the paths of the machine {machine} (docs/adr/0156, D16),"),
        "\\* written by `sce-codegen formal paths`: regenerate it, never edit it.".to_string(),
        "\\* A trap states that a goal is never met where the machine is quiet; the".to_string(),
        "\\* shortest run TLC gives of its violation is a path that meets the goal.".to_string(),
    ] {
        text.push_str(&comment);
        text.push('\n');
    }
    text.push_str(&format!("EXTENDS {properties}\n\n"));
    for trap in traps {
        text.push_str(&format!(
            "\\* {}\n{} == {}\n\n",
            trap.goal, trap.operator, trap.predicate
        ));
    }
    text.push_str("====\n");
    text
}

/// Each goal a step of `run` meets: every row a microstep of it takes.
fn meets(run: &RunTrace) -> BTreeSet<Goal> {
    run.steps
        .iter()
        .filter_map(|step| match step {
            Step::Eventless(microstep)
            | Step::Internal { microstep, .. }
            | Step::External { microstep, .. } => Some(&microstep.fired),
            Step::Start { .. } | Step::Stop { .. } => None,
        })
        .flatten()
        .map(|fired| Goal::Row {
            source: fired.source.clone(),
            index: fired.index,
        })
        .collect()
}

/// The count of the search's steps that reached the end of `run`: its steps
/// of the interpreter and the inputs its environment gave.
fn length(run: &RunTrace) -> usize {
    run.steps.len() + run.inputs.len()
}

/// What the search for a path to one goal answered.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Search {
    /// The trap is violated, by this run.
    Found(Box<RunTrace>),
    /// The trap holds: no path within the exploration meets the goal.
    Holds,
    /// The search did not answer, for this reason.
    Unanswered(String),
}

/// Choose a path for each goal of `traps` not met already, in their order,
/// with `search`; `holding` is what a trap that holds shows (the whole space,
/// or the bounds the search reached). `subject` names the properties document.
fn select(
    subject: &str,
    digests: Digests,
    traps: &[Trap],
    holding: &Verdict,
    mut search: impl FnMut(&Trap) -> Result<Search, FormalError>,
    report_to: &mut Report<'_>,
) -> Result<Chosen, FormalError> {
    let mut suite = Suite {
        record: RECORD.to_string(),
        v: VERSION,
        digests,
        goals: Vec::new(),
        paths: Vec::new(),
    };
    let mut scenarios = BTreeMap::new();
    let mut failures = Vec::new();
    for trap in traps {
        let earlier = suite
            .paths
            .iter()
            .find(|chosen| chosen.meets.contains(&trap.goal))
            .map(|chosen| chosen.name.clone());
        let outcome = match earlier {
            Some(path) => Outcome::Taken {
                path,
                shortest: false,
            },
            None => match search(trap)? {
                Search::Found(run) => {
                    let met: Vec<Goal> = meets(&run).into_iter().collect();
                    if !met.contains(&trap.goal) {
                        failures.push(format!(
                            "{}: the run TLC gave of its trap does not take it",
                            trap.goal
                        ));
                        continue;
                    }
                    let name = trap.goal.path_name();
                    suite.paths.push(PathRecord {
                        name: name.clone(),
                        length: length(&run),
                        meets: met,
                    });
                    scenarios.insert(name.clone(), *run);
                    Outcome::Taken {
                        path: name,
                        shortest: true,
                    }
                }
                Search::Holds => match holding {
                    Verdict::HoldsOfTheWholeSpace => Outcome::UnreachedInTheWholeSpace,
                    Verdict::HoldsWithin { bounds } => Outcome::UnreachedWithin {
                        bounds: bounds.clone(),
                    },
                    other => {
                        failures.push(format!("{}: {other}", trap.goal));
                        continue;
                    }
                },
                Search::Unanswered(why) => {
                    failures.push(format!("{}: not judged: {why}", trap.goal));
                    continue;
                }
            },
        };
        let judged = GoalOutcome {
            goal: trap.goal.clone(),
            outcome,
        };
        (report_to.out)(&suite.line(&judged));
        suite.goals.push(judged);
    }
    if !failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: subject.to_string(),
            runs: traps.len(),
            failures,
        });
    }
    if suite.paths.is_empty() {
        return Err(FormalError::NoPaths {
            subject: subject.to_string(),
            why: suite.goals.iter().map(|goal| suite.line(goal)).collect(),
        });
    }
    Ok(Chosen { suite, scenarios })
}

/// Choose the paths of the machine of `documents` with the pinned TLC, given
/// `memory` and one worker, so each path is a shortest one and the same on
/// every machine, and report each goal's outcome. A machine with no row, and a
/// selection that came back empty, are `formal/no-paths`; a trap the search
/// did not answer is `formal/verdict`.
pub fn choose(
    documents: &Documents,
    memory: tlc::Memory,
    report_to: &mut Report<'_>,
) -> Result<Chosen, FormalError> {
    let subject = documents.properties.path.display().to_string();
    let written = properties::write_meeting(documents, &[Met::Rows])?;
    let traps = traps(&written.rows);
    if traps.is_empty() {
        return Err(FormalError::NoPaths {
            subject,
            why: vec![NO_ROW.to_string()],
        });
    }
    // The model of the machine reads the semantics, whose values are the
    // pinned Apalache's (docs/adr/0156, D17), as the properties judge's does:
    // the runs here read what its runs read (`verdicts::reads`).
    let admitted = tlc::Admitted::pinned(&toolchain::pinned(), verdicts::reads(&written).apalache)?;
    let stage = WorkDir::new("paths")?;
    verdicts::stage_modules(stage.path(), &written)?;
    let module = format!("{}Paths", written.machine.module);
    let staged = stage.path().join(format!("{module}.tla"));
    std::fs::write(
        &staged,
        paths_module(&module, &written.module, &written.machine.module, &traps),
    )
    .map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot write {}: {e}", staged.display()),
    })?;
    let runner = Runner {
        tools: admitted.tools(),
        sources: stage.path(),
        written: &written,
        resources: tlc::Resources {
            workers: NonZeroUsize::MIN,
            memory,
        },
        stored: None,
    };
    let (holding, _) = runner.bounds()?;
    select(
        &subject,
        Digests::of(documents),
        &traps,
        &holding,
        |trap| {
            let answer =
                runner.run_module(&module, Spec::Safe, Check::Invariant(&trap.operator))?;
            Ok(match answer.status {
                tlc::SAFETY => match verdicts::scenario_of(
                    &answer.output,
                    &written.rows,
                    &written.machine.tables,
                    &written.children,
                ) {
                    Ok(run) => Search::Found(Box::new(run)),
                    Err(why) => Search::Unanswered(format!(
                        "the run TLC gave of its trap is not read as a scenario every lane \
                         replays: {why}"
                    )),
                },
                tlc::HOLDS => Search::Holds,
                status => Search::Unanswered(verdicts::not_answered(
                    &format!("a path to {}", trap.goal),
                    status,
                    &answer.output,
                )),
            })
        },
        report_to,
    )
}

/// Write `chosen` into `dir`: the record and each path's scenario. A
/// scenario a suite written there before chose, and this one does not, is
/// removed, so the directory holds the suite and no other path; a lane's run
/// of it stays, and the replay judge names it.
pub fn write_suite(dir: &Path, chosen: &Chosen) -> Result<(), FormalError> {
    let failed = |e: std::io::Error| FormalError::ToolUnavailable {
        tool: "the suite's directory".to_string(),
        detail: format!("cannot write into {}: {e}", dir.display()),
    };
    std::fs::create_dir_all(dir).map_err(failed)?;
    if dir.join(SUITE_FILE).is_file() {
        for entry in std::fs::read_dir(dir).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            let stale = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(SCENARIO_SUFFIX))
                .is_some_and(|stem| !chosen.scenarios.contains_key(stem));
            if stale {
                std::fs::remove_file(&path).map_err(failed)?;
            }
        }
    }
    std::fs::write(dir.join(SUITE_FILE), chosen.suite.to_text()).map_err(failed)?;
    for (name, run) in &chosen.scenarios {
        std::fs::write(dir.join(format!("{name}{SCENARIO_SUFFIX}")), run.to_json())
            .map_err(failed)?;
    }
    Ok(())
}

/// Judge each lane's replay of the suite in `dir`, chosen for the documents
/// `current` names: the suite is of them and chose a path, every scenario is a
/// path of it and meets what it says, each lane of `lanes` replayed some of
/// it, and every run is its scenario's ([`replay::judge_files`]). The count of
/// runs judged where all hold. A suite of other documents is
/// `formal/declaration`; a suite of no path, or a lane that replayed none of
/// it, `formal/no-paths`; any other problem `formal/verdict`.
pub fn judge_replays(dir: &Path, current: &Digests, lanes: &[&str]) -> Result<usize, FormalError> {
    let shown = dir.display().to_string();
    let declaration = |problems: Vec<String>| FormalError::Declaration {
        manifest: shown.clone(),
        problems,
    };
    let (mut files, mut problems) =
        replay::read_dir(dir).map_err(|unread| declaration(vec![unread]))?;
    let text = files
        .remove(SUITE_FILE)
        .ok_or_else(|| declaration(vec![format!("holds no {SUITE_FILE}")]))?;
    let suite = Suite::read(&text, current).map_err(declaration)?;
    if suite.paths.is_empty() {
        return Err(FormalError::NoPaths {
            subject: shown,
            why: vec![format!("{SUITE_FILE} chose no path")],
        });
    }
    let mut silent: Vec<String> = lanes
        .iter()
        .filter(|lane| {
            !suite
                .paths
                .iter()
                .any(|path| files.contains_key(&format!("{}.{lane}.json", path.name)))
        })
        .map(|lane| {
            format!(
                "the lane {lane} replayed none of the {} path(s)",
                suite.paths.len()
            )
        })
        .collect();
    if lanes.is_empty() {
        silent.push("no lane was given to replay the suite".to_string());
    }
    if !silent.is_empty() {
        return Err(FormalError::NoPaths {
            subject: shown,
            why: silent,
        });
    }
    for path in &suite.paths {
        let name = format!("{}{SCENARIO_SUFFIX}", path.name);
        let Some(text) = files.get(&name) else {
            problems.push(format!(
                "{name}: the path {} of {SUITE_FILE} has no scenario",
                path.name
            ));
            continue;
        };
        // A scenario that is no run trace is named by the judge of the runs.
        if let Ok(run) = RunTrace::from_json(text) {
            let met: Vec<Goal> = meets(&run).into_iter().collect();
            if met != path.meets || length(&run) != path.length {
                problems.push(format!(
                    "{name} meets {:?} in {} steps, and {SUITE_FILE} says {:?} in {}",
                    met,
                    length(&run),
                    path.meets,
                    path.length
                ));
            }
        }
    }
    let unchosen = files.keys().filter(|name| {
        name.strip_suffix(SCENARIO_SUFFIX)
            .is_some_and(|stem| !suite.paths.iter().any(|path| path.name == stem))
    });
    for name in unchosen {
        problems.push(format!("{name} is no path of {SUITE_FILE}"));
    }
    problems.extend(replay::judge_files(dir, &files, lanes));
    let runs = suite.paths.len() * lanes.len();
    if problems.is_empty() {
        Ok(runs)
    } else {
        Err(FormalError::Verdict {
            manifest: shown,
            runs,
            failures: problems,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::diagnostic::{DiagnosticCode, SingleDiagnostic, ToDiagnostics};

    /// One change of a valid record the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut serde_json::Value));

    fn schema() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-paths.v1.schema.json"
        ))
        .expect("the paths schema is JSON")
    }

    fn digests() -> Digests {
        Digests {
            machine: "a".repeat(64),
            properties: "b".repeat(64),
            exploration: "c".repeat(64),
        }
    }

    fn fired(source: &str, index: u32) -> Option<Fired> {
        Some(Fired {
            source: source.to_string(),
            index,
        })
    }

    /// The rows of the turnstile: its initial transition, then the coin it
    /// takes locked, and the coin, the push and the relock it takes unlocked.
    fn rows() -> Vec<Option<Fired>> {
        vec![
            None,
            fired("locked", 0),
            fired("unlocked", 0),
            fired("unlocked", 1),
            fired("unlocked", 2),
        ]
    }

    /// A run of the turnstile: the start, then each event in `taken` come
    /// from outside after the steps before it and taken, with the rows it fired.
    fn run(taken: &[(&str, &[(&str, u32)])]) -> RunTrace {
        let mut steps = vec![
            r#"{"kind": "start", "entered": ["locked"], "configuration": ["locked"], "datamodel": null, "called": []}"#.to_string(),
        ];
        let mut inputs = Vec::new();
        for (at, (event, rows)) in taken.iter().enumerate() {
            let fired: Vec<String> = rows
                .iter()
                .map(|(source, index)| format!(r#"{{"source": "{source}", "index": {index}}}"#))
                .collect();
            steps.push(format!(
                r#"{{"kind": "external", "event": "{event}", "data": null, "fired": [{}], "exited": [], "entered": [], "configuration": ["locked"], "datamodel": null, "called": []}}"#,
                fired.join(", ")
            ));
            inputs.push(format!(
                r#"{{"kind": "arrive", "after": {}, "event": "{event}", "data": null}}"#,
                at + 1
            ));
        }
        RunTrace::from_json(&format!(
            r#"{{"version": 3, "lane": "model", "steps": [{}], "inputs": [{}]}}"#,
            steps.join(", "),
            inputs.join(", ")
        ))
        .expect("a run trace")
    }

    /// The path to the coin taken locked: three steps of the search.
    fn to_the_coin() -> RunTrace {
        run(&[("coin", &[("locked", 0)])])
    }

    /// A path to the coin taken unlocked, which takes the push besides: seven
    /// steps of the search.
    fn to_the_second_coin() -> RunTrace {
        run(&[
            ("coin", &[("locked", 0)]),
            ("coin", &[("unlocked", 0)]),
            ("push", &[("unlocked", 1)]),
        ])
    }

    /// A path to the relock, after the coin that arms it.
    fn to_the_relock() -> RunTrace {
        run(&[("coin", &[("locked", 0)]), ("relock", &[("unlocked", 2)])])
    }

    /// What `select` chose of the turnstile's traps with `search`, the
    /// traps it searched, and the lines it reported.
    fn chosen_with(
        holding: &Verdict,
        answers: impl Fn(&str) -> Search,
    ) -> (Result<Chosen, FormalError>, Vec<String>, Vec<String>) {
        let mut lines = Vec::new();
        let mut searched = Vec::new();
        let mut out = |line: &str| lines.push(line.to_string());
        let mut detail = |_: &str| {};
        let mut report = Report {
            out: &mut out,
            detail: &mut detail,
        };
        let chosen = select(
            "turnstile_properties.scxml",
            digests(),
            &traps(&rows()),
            holding,
            |trap| {
                searched.push(trap.operator.clone());
                Ok(answers(trap.operator.as_str()))
            },
            &mut report,
        );
        (chosen, searched, lines)
    }

    /// The turnstile's suite: the coin taken locked, then the coin taken
    /// unlocked with the push, and the relock beyond the bound.
    fn turnstile_suite() -> Chosen {
        let within = Verdict::HoldsWithin {
            bounds: vec!["the most events from outside (1)".to_string()],
        };
        let (chosen, _, _) = chosen_with(&within, |operator| match operator {
            "Row2Trap" => Search::Found(Box::new(to_the_coin())),
            "Row3Trap" => Search::Found(Box::new(to_the_second_coin())),
            _ => Search::Holds,
        });
        chosen.expect("the turnstile has paths")
    }

    /// docs/adr/0156, D16: a goal is each written row, in the order of the
    /// table, and its trap states that the row is never taken where the
    /// machine is quiet. Turns red if an initial transition is made a goal, a
    /// trap names another row's number, or the paths module stops extending
    /// the properties module.
    #[test]
    fn a_trap_is_written_for_each_written_row() {
        let traps = traps(&rows());
        let named: Vec<(&str, &str)> = traps
            .iter()
            .map(|trap| (trap.operator.as_str(), trap.predicate.as_str()))
            .collect();
        assert_eq!(
            named,
            [
                ("Row2Trap", "~(Quiet /\\ 2 \\in met.rows)"),
                ("Row3Trap", "~(Quiet /\\ 3 \\in met.rows)"),
                ("Row4Trap", "~(Quiet /\\ 4 \\in met.rows)"),
                ("Row5Trap", "~(Quiet /\\ 5 \\in met.rows)"),
            ]
        );
        assert_eq!(
            traps[0].goal,
            Goal::Row {
                source: "locked".to_string(),
                index: 0
            }
        );
        let text = paths_module("turnstilePaths", "turnstileProperties", "turnstile", &traps);
        assert!(
            text.starts_with("---- MODULE turnstilePaths ----\n"),
            "{text}"
        );
        assert!(text.contains("\nEXTENDS turnstileProperties\n\n"), "{text}");
        assert!(
            text.contains("\\* row `unlocked` 2\nRow5Trap == ~(Quiet /\\ 5 \\in met.rows)\n"),
            "{text}"
        );
        assert!(text.ends_with("====\n"), "{text}");
        assert!(super::traps(&[None]).is_empty());
    }

    /// docs/adr/0156, D16: each goal not met already is searched, in the
    /// order of the table; a path is named by the goal its trap was of and
    /// meets every row it takes; a goal no path within the exploration meets
    /// is named with the bound that cut it. Turns red if a goal an earlier
    /// path meets is searched again, a path's length is not its steps and its
    /// inputs, or an unreached goal loses its bound.
    #[test]
    fn a_goal_an_earlier_path_meets_is_not_searched_again() {
        let within = Verdict::HoldsWithin {
            bounds: vec!["the most events from outside (1)".to_string()],
        };
        let (chosen, searched, lines) = chosen_with(&within, |operator| match operator {
            "Row2Trap" => Search::Found(Box::new(to_the_coin())),
            "Row3Trap" => Search::Found(Box::new(to_the_second_coin())),
            "Row5Trap" => Search::Holds,
            other => panic!("{other} is met by a path chosen before it, and is not searched"),
        });
        let chosen = chosen.expect("the turnstile has paths");
        assert_eq!(searched, ["Row2Trap", "Row3Trap", "Row5Trap"]);
        assert_eq!(
            lines,
            [
                "row `locked` 0: taken by row-locked-0, 3 steps, a shortest path to it",
                "row `unlocked` 0: taken by row-unlocked-0, 7 steps, a shortest path to it",
                "row `unlocked` 1: taken by row-unlocked-0 (7 steps)",
                "row `unlocked` 2: not reached within: the most events from outside (1) reached",
            ]
        );
        let suite = &chosen.suite;
        assert_eq!(suite.summary(), "2 path(s) take 3 of 4 row(s)");
        let paths: Vec<(&str, usize, usize)> = suite
            .paths
            .iter()
            .map(|path| (path.name.as_str(), path.length, path.meets.len()))
            .collect();
        assert_eq!(paths, [("row-locked-0", 3, 1), ("row-unlocked-0", 7, 3)]);
        assert_eq!(
            chosen.scenarios.keys().collect::<Vec<_>>(),
            ["row-locked-0", "row-unlocked-0"]
        );
        assert_eq!(
            suite.goals[3].outcome,
            Outcome::UnreachedWithin {
                bounds: vec!["the most events from outside (1)".to_string()]
            }
        );
    }

    /// docs/adr/0156, D16: a selection that came back empty runs nothing, and
    /// is refused by name with every goal and why it was not met; a machine
    /// with no written transition has no goal. Turns red if an empty suite is
    /// written, or its refusal is another code or class of exit.
    #[test]
    fn an_empty_selection_is_refused_by_name() {
        let (chosen, _, _) = chosen_with(&Verdict::HoldsOfTheWholeSpace, |_| Search::Holds);
        let refused = chosen.expect_err("no path was chosen");
        match &refused {
            FormalError::NoPaths { subject, why } => {
                assert_eq!(subject, "turnstile_properties.scxml");
                assert_eq!(why.len(), 4, "{why:?}");
                assert_eq!(
                    why[0],
                    "row `locked` 0: not reached: no path takes it in the whole space"
                );
            }
            other => panic!("expected formal/no-paths, got {other:?}"),
        }
        assert_eq!(
            refused.diagnostic_payload().code.as_str(),
            DiagnosticCode::FormalNoPaths.as_str()
        );
        assert_eq!(refused.exit_code(), FormalError::EXIT_ANSWER_NO);
    }

    /// Turns red if a trap the search did not answer, or one that holds where
    /// the bounds could not be read, is taken for a goal not met rather than
    /// refused as a verdict not given. Every other trap is answered with a
    /// run that takes its goal, so the one failure is the unanswered trap's.
    #[test]
    fn a_trap_not_answered_is_no_suite() {
        let (chosen, _, _) =
            chosen_with(&Verdict::HoldsOfTheWholeSpace, |operator| match operator {
                "Row2Trap" => Search::Unanswered("TLC answered 75".to_string()),
                "Row3Trap" => Search::Found(Box::new(to_the_second_coin())),
                "Row5Trap" => Search::Found(Box::new(to_the_relock())),
                other => panic!("{other} is met by a path chosen before it, and is not searched"),
            });
        match chosen {
            Err(FormalError::Verdict { failures, .. }) => {
                assert_eq!(failures, ["row `locked` 0: not judged: TLC answered 75"])
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }
        let unread = Verdict::NotJudged {
            why: "TLC answered 75".to_string(),
        };
        let (chosen, _, _) = chosen_with(&unread, |operator| match operator {
            "Row2Trap" => Search::Found(Box::new(to_the_coin())),
            _ => Search::Holds,
        });
        assert!(
            matches!(chosen, Err(FormalError::Verdict { ref failures, .. }) if failures.len() == 3),
            "{chosen:?}"
        );
        let (chosen, _, _) = chosen_with(&Verdict::HoldsOfTheWholeSpace, |_| {
            Search::Found(Box::new(to_the_coin()))
        });
        assert!(
            matches!(chosen, Err(FormalError::Verdict { ref failures, .. })
                if failures[0] == "row `unlocked` 0: the run TLC gave of its trap does not take it"),
            "{chosen:?}"
        );
    }

    /// A directory of its own for one test, removed first if a run before
    /// left it.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sce-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// The run `lane` made of each path of `chosen`, the model's own steps,
    /// written beside it.
    fn replayed(dir: &Path, chosen: &Chosen, lane: &str) {
        for (name, scenario) in &chosen.scenarios {
            let run = RunTrace {
                lane: lane.to_string(),
                steps: scenario.steps.clone(),
                said: scenario.said.clone(),
                handles: Vec::new(),
                inputs: Vec::new(),
                given: crate::run_trace::Given::default(),
                cycle: None,
            };
            std::fs::write(dir.join(format!("{name}.{lane}.json")), run.to_json())
                .expect("written");
        }
    }

    /// docs/adr/0156, D16: a lane that replayed none of a suite is refused by
    /// name, and a suite every lane replayed is judged run by run as a
    /// scenario's replays are. Turns red if a lane with no run passes, a suite
    /// of other documents is read, a run that parts from its path passes, or
    /// a scenario no path of the suite names passes.
    #[test]
    fn a_lane_that_replayed_none_of_the_suite_is_refused() {
        let dir = scratch("replays");
        let chosen = turnstile_suite();
        write_suite(&dir, &chosen).expect("the suite is written");
        replayed(&dir, &chosen, "rust");
        let one_silent = judge_replays(&dir, &digests(), &["rust", "c11"]);
        let no_lane = judge_replays(&dir, &digests(), &[]);
        replayed(&dir, &chosen, "c11");
        let holding = judge_replays(&dir, &digests(), &["rust", "c11"]);
        let moved = judge_replays(
            &dir,
            &Digests {
                machine: "e".repeat(64),
                ..digests()
            },
            &["rust", "c11"],
        );
        let mut parted = chosen.scenarios["row-locked-0"].clone();
        parted.lane = "c11".to_string();
        parted.inputs.clear();
        parted.steps.pop();
        std::fs::write(dir.join("row-locked-0.c11.json"), parted.to_json()).expect("written");
        std::fs::write(
            dir.join(format!("row-unlocked-2{SCENARIO_SUFFIX}")),
            to_the_coin().to_json(),
        )
        .expect("written");
        let refused = judge_replays(&dir, &digests(), &["rust", "c11"]);
        let _ = std::fs::remove_dir_all(&dir);

        match one_silent {
            Err(FormalError::NoPaths { why, .. }) => {
                assert_eq!(why, ["the lane c11 replayed none of the 2 path(s)"]);
            }
            other => panic!("expected formal/no-paths, got {other:?}"),
        }
        assert!(
            matches!(no_lane, Err(FormalError::NoPaths { .. })),
            "{no_lane:?}"
        );
        assert_eq!(holding.expect("every run is its path's"), 4);
        assert!(
            matches!(moved, Err(FormalError::Declaration { ref problems, .. })
                if problems.len() == 1 && problems[0].starts_with("was chosen for the machine of digest ")),
            "{moved:?}"
        );
        match refused {
            Err(FormalError::Verdict { failures, .. }) => {
                assert!(
                    failures.iter().any(|failure| failure
                        == "row-unlocked-2.scenario.json is no path of suite.json"),
                    "{failures:?}"
                );
                assert!(
                    failures.iter().any(|failure| failure
                        .starts_with("row-locked-0.c11.json is not the run of row-locked-0")),
                    "{failures:?}"
                );
            }
            other => panic!("expected formal/verdict, got {other:?}"),
        }
    }

    /// Turns red if a suite written again keeps the scenario of a path it no
    /// longer chose, or a suite of no path is read as one that runs.
    #[test]
    fn a_suite_written_again_holds_only_its_own_paths() {
        let dir = scratch("again");
        let chosen = turnstile_suite();
        write_suite(&dir, &chosen).expect("the suite is written");
        let mut fewer = chosen.clone();
        fewer.scenarios.remove("row-unlocked-0");
        fewer
            .suite
            .paths
            .retain(|path| path.name != "row-unlocked-0");
        write_suite(&dir, &fewer).expect("the suite is written again");
        let left = dir
            .join(format!("row-unlocked-0{SCENARIO_SUFFIX}"))
            .exists();
        let mut none = fewer.clone();
        none.scenarios.clear();
        none.suite.paths.clear();
        write_suite(&dir, &none).expect("the suite is written again");
        let empty = judge_replays(&dir, &digests(), &["rust"]);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!left, "the scenario of a path no longer chosen is left");
        assert!(
            matches!(empty, Err(FormalError::NoPaths { ref why, .. }) if why == &["suite.json chose no path"]),
            "{empty:?}"
        );
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(PATHS_SCHEMA_STATUS),
            "schemas/sce-formal-paths.v1.schema.json x-sce-schema-status disagrees with \
             PATHS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if the record leaves its schema: a field renamed, an outcome
    /// spelled otherwise, or the version moved on one side alone; and if a
    /// record is read for documents it was not chosen for.
    #[test]
    fn a_suite_validates_against_the_wire_schema() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the paths schema compiles");
        let mut suite = turnstile_suite().suite;
        suite.goals[3].outcome = Outcome::UnreachedInTheWholeSpace;
        let text = suite.to_text();
        let instance: serde_json::Value = serde_json::from_str(&text).expect("the record is JSON");
        let found: Vec<String> = match validator.validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
        assert_eq!(Suite::read(&text, &digests()), Ok(suite));
        assert!(Suite::read("{}", &digests()).is_err());
    }

    /// Turns red if the schema accepts a record this generator never writes:
    /// each case changes one field of a record first shown valid.
    #[test]
    fn the_paths_schema_rejects_what_the_generator_does_not_write() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the paths schema compiles");
        let valid: serde_json::Value =
            serde_json::from_str(&turnstile_suite().suite.to_text()).expect("the record is JSON");
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 7] = [
            ("a record of another name", |record| {
                record["record"] = serde_json::json!("sce-formal-verdicts");
            }),
            ("a digest that is no sha256", |record| {
                record["digests"]["machine"] = serde_json::json!("abc");
            }),
            ("a digest of the judge", |record| {
                record["digests"]["tool"] = serde_json::json!("d".repeat(64));
            }),
            ("a goal of a kind no path meets", |record| {
                record["goals"][0]["goal"]["kind"] = serde_json::json!("state");
            }),
            ("a path taken by no path", |record| {
                record["goals"][0]["outcome"]
                    .as_object_mut()
                    .expect("an outcome is an object")
                    .remove("path");
            }),
            ("a goal unreached within no bound", |record| {
                record["goals"][3]["outcome"]["bounds"] = serde_json::json!([]);
            }),
            ("a member the record does not have", |record| {
                record["generator"] = serde_json::json!("e".repeat(64));
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused"
            );
        }
    }
}
