// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The symbolic runs of a models manifest (docs/adr/0156, D17): a holding run
//! of TLC whose invariants Apalache checks too, at the same parameters, over
//! every execution of at most as many steps as the depth of the run's search,
//! less one.
//!
//! TLC searches the state graph breadth first and, where the search is
//! complete, reports its depth: an initial state is at depth 1, and a state
//! first reached by a step from a state at depth n is at depth n + 1, so every
//! reachable state is the last of an execution from an initial state of at
//! most the depth less one steps. An invariant is a property of each reachable
//! state, so a bounded search to that length checks it of every state: the
//! bound is a completeness threshold of bounded model checking, for
//! invariants the eccentricity of the initial states, where the reachability
//! diameter is the threshold of every property (Biere, Cimatti, Clarke and
//! Zhu, "Symbolic model checking without BDDs", TACAS 1999; Kroening and
//! Strichman, VMCAI 2003). Only a search by one worker is breadth first
//! exactly: with more, a state may be reached first along a longer path, and
//! the depth TLC reports is only an upper bound, which moves from run to run.
//! So TLC searches a run a symbolic run names by one worker whatever the judge
//! was given ([`models::run_resources`]), and only such a run records a
//! depth. So Apalache, which
//! encodes the module as constraints and reads it as its own type checker
//! types it, judges the same invariants over the same states TLC enumerated:
//! the two tools agree on what the model is, or the module says something one
//! of them reads otherwise.
//!
//! The count of distinct states less one bounds the same executions, since a
//! shortest execution to a state visits no state twice, and was the bound
//! before the depth. It is loose by as many steps as the graph is wide, and
//! each step is another copy of the transition relation Apalache encodes: on
//! the W3C flat modules, at 16, 18 and 12 steps (17, 19 and 13 states),
//! Apalache ran past 40 minutes, past 40 minutes and about 39 minutes.
//!
//! The bound is the depth the holding run records, so it moves with it
//! (`--record`), and a symbolic run is a unit of its own in the shards.
//!
//! A symbolic run may name the module and the configuration Apalache reads in
//! place of the run's: a document's flat module, Appendix D evaluated over the
//! document's tables ahead of the checker, which the run's module extends and
//! checks step by step against Appendix D (`Refines`, docs/adr/0156, D17).
//! The run's module declares no variable of its own, so the two have the same
//! states, and the depth of the run's search bounds the flat module's
//! executions as it bounds its own. The configuration gives the run's constants, and checks
//! only invariants the run checks, so Apalache is asked what TLC found
//! holding.
//!
//! The solver holds the larger part of what a symbolic run uses: every step is
//! one more copy of the step relation in the formula Z3 holds, in Apalache's
//! process and outside its virtual machine's heap, and the heap holds the
//! terms Apalache translates it from. So a symbolic run's memory is split for
//! a virtual machine beside a solver ([`tlc::Memory::solver_first`]). The
//! split TLC is given leaves the heap two thirds of what the overhead leaves,
//! and a virtual machine frees no memory until its heap reaches its limit, as
//! Apalache's launcher warns, so the solver is left the rest: given that heap,
//! the W3CTest388 run on a hosted runner of 16 GB ended on a signal
//! (docs/adr/0156, D17).
//!
//! A transition a step cannot take is left out of a symbolic run
//! ([`apalache::Disabled::Discarded`]), as Apalache leaves it out unless told
//! otherwise. Apalache checks every invariant of a step on each transition's
//! successor apart: kept, a transition that cannot be taken is asked every
//! invariant at every step, each query proving again that no execution takes
//! it, and is joined into the state every later step starts from. A run TLC
//! searched reaches few states at each depth (W3CTest388's 17 over a depth of
//! 9), so at each step most of the module's transitions cannot be taken: left
//! out, each costs one query of whether it can, and the formula of every later
//! step holds only the transitions taken. Leaving out what cannot be taken
//! leaves every execution, so the run checks the same states.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use super::apalache;
use super::document_flat::NO_OVERFLOW;
use super::kept_runs::{self, KeptRuns};
use super::models::{self, Model, RunDecl};
use super::tlc;
use super::FormalError;

/// The keys of a symbolic run that names what Apalache reads.
const OVER_KEYS: &[&str] = &["run", "module", "config"];

/// One symbolic run of a model, as `schemas/sce-formal-models.v1.schema.json`
/// describes it: the holding run of TLC it is of, by that run's
/// configuration, and what Apalache reads for it.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Symbolic {
    /// The run's configuration: Apalache reads the model's module under it.
    Run(String),
    /// The run, and the module and the configuration Apalache reads in its
    /// place.
    Over(Over),
}

/// A symbolic run that names the module and the configuration Apalache
/// reads: a document's flat module and a configuration of it at the run's
/// parameters.
#[derive(Debug, Clone, Deserialize)]
pub struct Over {
    /// The configuration of the holding run whose depth of search bounds the
    /// executions.
    pub run: String,
    /// The module Apalache checks.
    pub module: String,
    /// The configuration Apalache reads its constants and invariants from.
    pub config: String,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl Symbolic {
    /// The configuration of the holding run it is of.
    pub fn run(&self) -> &str {
        match self {
            Symbolic::Run(config) => config,
            Symbolic::Over(over) => &over.run,
        }
    }

    /// The configuration Apalache reads.
    pub fn config(&self) -> &str {
        match self {
            Symbolic::Run(config) => config,
            Symbolic::Over(over) => &over.config,
        }
    }

    /// The module Apalache checks: `model`'s own, or the one named.
    pub fn module<'a>(&'a self, model: &'a Model) -> &'a str {
        match self {
            Symbolic::Run(_) => &model.module,
            Symbolic::Over(over) => &over.module,
        }
    }

    /// The unit it is in the shards and in the report.
    pub fn unit(&self) -> String {
        unit_name(self.config())
    }
}

/// The unit a symbolic run under `config` is in the shards and in the report.
pub fn unit_name(config: &str) -> String {
    format!("{config} [symbolic]")
}

/// The configurations the symbolic runs of `model` name in place of a run's:
/// declared by being named, as a TLC run's are.
pub fn configs(model: &Model) -> impl Iterator<Item = &str> {
    model.symbolic.iter().filter_map(|symbolic| match symbolic {
        Symbolic::Run(_) => None,
        Symbolic::Over(over) => Some(over.config.as_str()),
    })
}

/// The modules the symbolic runs of `model` name: declared by being named.
pub fn modules(model: &Model) -> impl Iterator<Item = &str> {
    model.symbolic.iter().filter_map(|symbolic| match symbolic {
        Symbolic::Run(_) => None,
        Symbolic::Over(over) => Some(over.module.as_str()),
    })
}

/// Whether a symbolic run of `model` names the run of `config`: the one run
/// whose depth is recorded, judged and searched by one worker
/// ([`models::run_resources`]).
pub fn names_run(model: &Model, config: &str) -> bool {
    model
        .symbolic
        .iter()
        .any(|symbolic| symbolic.run() == config)
}

/// The steps Apalache explores for `run`: the recorded depth of its search,
/// less one. None where it records none, a depth of 0, or more than Apalache
/// is given a length for.
pub fn length(run: &RunDecl) -> Option<u32> {
    run.recorded_depth().and_then(length_of)
}

/// The steps Apalache explores for a run whose complete search TLC reports
/// of `depth`: every reachable state is reached in at most that many steps
/// less one.
pub fn length_of(depth: u64) -> Option<u32> {
    u32::try_from(depth.checked_sub(1)?).ok()
}

/// What is wrong with the symbolic runs `model` declares, each as one line:
/// one that names no holding run of the model that records the depth of its
/// search, one whose configuration checks no invariant, one declared twice,
/// and any of an abstract module, which has no step of its own; and of one
/// that names what Apalache reads, a key it does not know, a configuration
/// that is not there, one that gives other constants than the run's, and an
/// invariant the run does not check; and of a module Apalache reads that
/// defines `NoOverflow` (a document's flat module), a run that does not check
/// it. A depth is no problem where `records` says the judgement writes it.
pub fn declared(model: &Model, formal: &Path, records: models::Records) -> Vec<String> {
    let mut problems = Vec::new();
    let name = &model.module;
    if model.is_abstract && !model.symbolic.is_empty() {
        problems.push(format!(
            "{name}: an abstract module has no step for Apalache to take; what refines it has"
        ));
    }
    let mut seen = BTreeSet::new();
    for symbolic in &model.symbolic {
        let unit = symbolic.unit();
        let config = symbolic.config();
        if !seen.insert(config) {
            problems.push(format!("{name}: {unit}: declared twice"));
        }
        if let Symbolic::Over(over) = symbolic {
            let unknown = models::unknown_keys(&over.other, OVER_KEYS);
            if !unknown.is_empty() {
                problems.push(format!(
                    "{name}: {unit}: unknown keys {}",
                    models::listed(&unknown.into_iter().collect())
                ));
            }
            if !formal.join(config).is_file() {
                problems.push(format!("{name}: {unit}: declared, and no such file"));
            }
        }
        let Some(run) = model.runs.iter().find(|run| run.config == symbolic.run()) else {
            problems.push(format!(
                "{name}: {unit}: no run of the model has that configuration"
            ));
            continue;
        };
        if run.expect != "holds" {
            problems.push(format!(
                "{name}: {unit}: the run does not hold, and Apalache is asked of what TLC found \
                 holding"
            ));
            continue;
        }
        if records == models::Records::Read && length(run).is_none() {
            problems.push(format!(
                "{name}: {unit}: the run records no depth of its search, which bounds the \
                 executions Apalache checks"
            ));
        }
        let run_path = formal.join(&run.config);
        let module = symbolic.module(model);
        // docs/adr/0156, D17: a document's flat module holds its queues in
        // records of slots at a capacity the run chooses, and the run's
        // behaviours are those of every larger capacity only where it finds
        // no queue passing its own. Apalache is given the run's constants, so
        // the run at the same capacity must be the one that finds it.
        if defines(
            &models::read(&formal.join(format!("{module}.tla"))),
            NO_OVERFLOW,
        ) && run_path.is_file()
            && !models::invariants_of(&models::read(&run_path)).contains(NO_OVERFLOW)
        {
            problems.push(format!(
                "{name}: {unit}: {module} holds its queues at the capacities its constants \
                 give, and {} does not check {NO_OVERFLOW} at them, so no run finds that no \
                 queue passes the capacities Apalache is given",
                run.config
            ));
        }
        let path = formal.join(config);
        if !path.is_file() {
            continue;
        }
        let read = models::read(&path);
        let invariants = models::invariants_of(&read);
        if invariants.is_empty() {
            problems.push(format!(
                "{name}: {unit}: the configuration checks no invariant for Apalache to agree on"
            ));
        }
        if config == run.config || !run_path.is_file() {
            continue;
        }
        let run_read = models::read(&run_path);
        if models::constants_config(&read) != models::constants_config(&run_read) {
            problems.push(format!(
                "{name}: {unit}: the configuration gives other constants than {}, whose search \
                 bounds the executions",
                run.config
            ));
        }
        let checked = models::invariants_of(&run_read);
        let unchecked: Vec<&str> = invariants
            .difference(&checked)
            .map(String::as_str)
            .collect();
        if !unchecked.is_empty() {
            problems.push(format!(
                "{name}: {unit}: {} checks no {}, so Apalache would be asked what TLC never found \
                 holding",
                run.config,
                unchecked.join(", ")
            ));
        }
    }
    problems
}

/// Whether `module`, the text of a module, defines the operator `name` of
/// no argument at the start of a line.
fn defines(module: &str, name: &str) -> bool {
    module.lines().any(|line| {
        line.strip_prefix(name)
            .is_some_and(|rest| rest.trim_start().starts_with("=="))
    })
}

/// What Apalache is asked of a symbolic run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The module it checks.
    pub module: String,
    /// The modules written beside the sources for it (name, text).
    pub extra: Vec<(String, String)>,
    /// The CONSTANTS of the run's configuration, alone.
    pub constants: String,
    /// The invariants the configuration checks.
    pub invariants: Vec<String>,
}

/// What Apalache is asked of `symbolic`, of `run` of `model`, in the
/// directory `formal`: the module it names, with the module that states the
/// events from outside the run states where it states any
/// (`super::outside`), the constants of its configuration and its
/// invariants.
pub fn asked(formal: &Path, model: &Model, symbolic: &Symbolic, run: &RunDecl) -> Asked {
    let config = symbolic.config();
    let checked = symbolic.module(model);
    let read_config = models::read(&formal.join(config));
    let staged = run
        .outside
        .as_deref()
        .map(|outside| super::outside::stage(checked, config, &read_config, outside));
    let (module, extra, config_text) = match staged {
        Some(staged) => (staged.module, vec![staged.file], staged.config),
        None => (checked.to_string(), Vec::new(), read_config),
    };
    Asked {
        module,
        extra,
        constants: models::constants_config(&config_text),
        invariants: models::invariants_of(&config_text).into_iter().collect(),
    }
}

/// What is wrong with Apalache's `answer` to `symbolic`, or None where it
/// holds, as TLC found. A run that did not judge is told by how it ended
/// ([`apalache::Answer::ending`]): a signal, and the memory it was given.
pub fn judged(symbolic: &Symbolic, answer: &apalache::Answer) -> Option<String> {
    let run = symbolic.run();
    let config = symbolic.config();
    match answer.status {
        apalache::HOLDS => None,
        apalache::VIOLATED => Some(format!(
            "TLC finds every invariant of {run} holding and Apalache finds one of {config} \
             violated"
        )),
        _ => Some(format!(
            "TLC finds every invariant of {run} holding and Apalache did not judge {config}: \
             {}",
            answer.ending()
        )),
    }
}

/// Run Apalache as `tools` says, given `memory`, on `symbolic`, of `run` of
/// `model`, for `length` steps, the configurations and modules in `formal`,
/// those of its unit, a module the manifest imports among them
/// (`super::units`, docs/adr/0220 and docs/adr/0226). None where it agrees
/// with TLC; otherwise what is wrong and what Apalache printed. The answer is
/// asked of `kept` first, the runs a lane keeps, where the judgement is given
/// them.
pub fn check_run(
    (tools, kept): (apalache::Tools<'_>, Option<&KeptRuns>),
    memory: tlc::Memory,
    formal: &Path,
    model: &Model,
    symbolic: &Symbolic,
    run: &RunDecl,
    length: u32,
) -> Result<Option<(String, String)>, FormalError> {
    let asked = asked(formal, model, symbolic, run);
    let answer =
        kept_runs::apalache_run(kept, &apalache_run(tools, memory, formal, &asked, length))?;
    Ok(judged(symbolic, &answer).map(|why| (why, answer.output)))
}

/// The run of Apalache that asks `asked`, by `tools`, for `length` steps from
/// the module's start by its step, the modules in `formal`: given the
/// `memory` the judge was given split so that the solver holds the larger
/// part ([`tlc::Memory::solver_first`]), and leaving out a transition a step
/// cannot take ([`apalache::Disabled::Discarded`]).
fn apalache_run<'a>(
    tools: apalache::Tools<'a>,
    memory: tlc::Memory,
    formal: &'a Path,
    asked: &'a Asked,
    length: u32,
) -> apalache::Run<'a> {
    apalache::Run {
        tools,
        memory: memory.solver_first(),
        sources: formal,
        extra: &asked.extra,
        module: &asked.module,
        constants: &asked.constants,
        init: "Init",
        next: "Next",
        invariants: &asked.invariants,
        length,
        disabled: apalache::Disabled::Discarded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(value: serde_json::Value) -> Model {
        serde_json::from_value(value).expect("a model")
    }

    /// Turns red if the length is not the recorded depth of the search less
    /// one (the count of distinct states less one among them), or a run that
    /// records no depth, or none past zero, is given one.
    #[test]
    fn the_length_is_the_recorded_depth_less_one() {
        let m = model(json!({"module": "M", "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 17, "depth": 9},
            {"config": "N.cfg", "expect": "holds", "states": 17},
            {"config": "O.cfg", "expect": "holds", "states": 17, "depth": 0}]}));
        assert_eq!(length(&m.runs[0]), Some(8));
        assert_eq!(length(&m.runs[1]), None);
        assert_eq!(length(&m.runs[2]), None);
        assert_eq!(length_of(1), Some(0));
        assert_eq!(length_of(u64::MAX), None);
    }

    /// Turns red if a symbolic run of no run, of a violating run, of a run
    /// that records no depth of its search (though it records its states), of
    /// a configuration with no invariant, of an abstract module, or declared
    /// twice passes; or a whole one does not.
    #[test]
    fn a_symbolic_run_is_of_a_holding_run_that_records_its_depth() {
        let dir = crate::formal::WorkDir::new("test-symbolic").expect("a working directory");
        std::fs::write(
            dir.path().join("M.cfg"),
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Safe\n",
        )
        .expect("written");
        std::fs::write(dir.path().join("P.cfg"), "SPECIFICATION Spec\n").expect("written");
        let whole = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}]}));
        assert_eq!(
            declared(&whole, dir.path(), models::Records::Read),
            Vec::<String>::new()
        );
        let wrong = model(json!({"module": "M", "abstract": true,
            "symbolic": ["X.cfg", "V.cfg", "N.cfg", "P.cfg", "P.cfg"], "runs": [
            {"config": "V.cfg", "expect": "violates", "invariant": "Safe"},
            {"config": "N.cfg", "expect": "holds", "states": 5},
            {"config": "P.cfg", "expect": "holds", "states": 3, "depth": 2}]}));
        let problems = declared(&wrong, dir.path(), models::Records::Read);
        let unrecorded = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7}]}));
        assert_eq!(
            declared(&unrecorded, dir.path(), models::Records::Written),
            Vec::<String>::new(),
            "a judgement that writes the depth needs none recorded"
        );
        for expected in [
            "M: an abstract module has no step for Apalache to take",
            "M: X.cfg [symbolic]: no run of the model has that configuration",
            "M: V.cfg [symbolic]: the run does not hold",
            "M: N.cfg [symbolic]: the run records no depth of its search",
            "M: P.cfg [symbolic]: the configuration checks no invariant",
            "M: P.cfg [symbolic]: declared twice",
        ] {
            assert!(
                problems.iter().any(|problem| problem.starts_with(expected)),
                "missing {expected:?} in {problems:#?}"
            );
        }
    }

    /// Apalache is asked from the module's own start and step, the
    /// configuration's constants alone and every invariant it checks. Turns
    /// red if another section of the configuration is given, an invariant is
    /// left out, or the events from outside the run states are not staged.
    #[test]
    fn apalache_is_asked_the_invariants_of_the_configuration_at_its_constants() {
        let dir = crate::formal::WorkDir::new("test-symbolic-asked").expect("a working directory");
        std::fs::write(
            dir.path().join("M.cfg"),
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Safe\n    Legal\nPROPERTIES\n    Ends\n",
        )
        .expect("written");
        std::fs::write(
            dir.path().join("MFlat.cfg"),
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Safe\n",
        )
        .expect("written");
        let m = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}]}));
        let plain = asked(dir.path(), &m, &m.symbolic[0], &m.runs[0]);
        assert_eq!(plain.module, "M");
        assert!(plain.extra.is_empty());
        assert_eq!(plain.constants, "CONSTANTS\nPart = TRUE\n");
        assert_eq!(plain.invariants, ["Legal", "Safe"]);
        let staged = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4, "outside": ["go"]}]}));
        let outside = asked(dir.path(), &staged, &staged.symbolic[0], &staged.runs[0]);
        assert_eq!(outside.module, "M_Outside");
        assert_eq!(outside.extra.len(), 1);
        assert!(
            outside.constants.contains("Outside <- OutsideEvents"),
            "{}",
            outside.constants
        );
        let over = model(json!({"module": "M",
            "symbolic": [{"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"}],
            "runs": [{"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4, "outside": ["go"]}]}));
        let flat = asked(dir.path(), &over, &over.symbolic[0], &over.runs[0]);
        assert_eq!(flat.module, "MFlat_Outside");
        assert!(
            flat.extra[0].1.contains("\nEXTENDS MFlat\n"),
            "{}",
            flat.extra[0].1
        );
        assert_eq!(flat.invariants, ["Safe"]);
    }

    /// A symbolic run is the name of a run's configuration, or names the run
    /// and the module and the configuration Apalache reads in its place.
    /// Turns red if either form is read otherwise, or an object that names
    /// no run is read at all.
    #[test]
    fn a_symbolic_run_names_a_run_and_what_apalache_reads() {
        let m = model(json!({"module": "M", "symbolic": [
            "M.cfg", {"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"}]}));
        let (plain, over) = (&m.symbolic[0], &m.symbolic[1]);
        assert_eq!(
            (plain.run(), plain.config(), plain.module(&m)),
            ("M.cfg", "M.cfg", "M")
        );
        assert_eq!(
            (over.run(), over.config(), over.module(&m)),
            ("M.cfg", "MFlat.cfg", "MFlat")
        );
        assert_eq!(over.unit(), "MFlat.cfg [symbolic]");
        assert_eq!(configs(&m).collect::<Vec<_>>(), ["MFlat.cfg"]);
        assert_eq!(modules(&m).collect::<Vec<_>>(), ["MFlat"]);
        assert!(names_run(&m, "M.cfg"));
        assert!(!names_run(&m, "MFlat.cfg"));
        assert!(serde_json::from_value::<Model>(
            json!({"module": "M", "symbolic": [{"module": "MFlat", "config": "MFlat.cfg"}]})
        )
        .is_err());
    }

    /// A symbolic run over another module is asked at the run's parameters
    /// and of the invariants the run checks. Turns red if a configuration
    /// that gives other constants, checks an invariant the run does not, is
    /// not there, or carries a key the judge does not know passes; or the
    /// flat module's own configuration does not.
    #[test]
    fn a_symbolic_run_over_another_module_is_asked_what_the_run_found() {
        let dir = crate::formal::WorkDir::new("test-symbolic-over").expect("a working directory");
        let put = |name: &str, text: &str| {
            std::fs::write(dir.path().join(name), text).expect("written");
        };
        put(
            "M.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Safe\n    Legal\nPROPERTIES\n    Refines\n",
        );
        put(
            "MFlat.cfg",
            "\\* the flat module at the run's parameters\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Legal\n",
        );
        put(
            "MOther.cfg",
            "CONSTANTS\n    Part = FALSE\nINVARIANTS\n    Legal\n    Fresh\n",
        );
        let runs = json!([{"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}]);
        let whole = model(json!({"module": "M", "runs": runs,
            "symbolic": [{"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"}]}));
        assert_eq!(
            declared(&whole, dir.path(), models::Records::Read),
            Vec::<String>::new()
        );
        let wrong = model(json!({"module": "M", "runs": runs, "symbolic": [
            {"run": "M.cfg", "module": "MFlat", "config": "MOther.cfg"},
            {"run": "M.cfg", "module": "MFlat", "config": "Absent.cfg", "note": "x"}]}));
        let problems = declared(&wrong, dir.path(), models::Records::Read);
        for expected in [
            "M: MOther.cfg [symbolic]: the configuration gives other constants than M.cfg",
            "M: MOther.cfg [symbolic]: M.cfg checks no Fresh, so Apalache would be asked",
            "M: Absent.cfg [symbolic]: unknown keys",
            "M: Absent.cfg [symbolic]: declared, and no such file",
        ] {
            assert!(
                problems.iter().any(|problem| problem.starts_with(expected)),
                "missing {expected:?} in {problems:#?}"
            );
        }
        assert_eq!(problems.len(), 4, "{problems:#?}");
    }

    /// A symbolic run of a module that holds its queues at the capacities its
    /// constants give is of a run that checks `NoOverflow` at the same
    /// constants (docs/adr/0156, D17). Turns red if a run that does not check
    /// it passes, one that does is refused, or a line that only names the
    /// operator is read as its definition.
    #[test]
    fn a_capacity_apalache_is_given_is_one_a_run_finds_no_queue_passing() {
        let dir =
            crate::formal::WorkDir::new("test-symbolic-capacity").expect("a working directory");
        let put = |name: &str, text: &str| {
            std::fs::write(dir.path().join(name), text).expect("written");
        };
        put(
            "MFlat.tla",
            "---- MODULE MFlat ----\nNoOverflow == TRUE\nLegal == TRUE\n====\n",
        );
        put(
            "M.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    QueueCapacity = 1\nINVARIANTS\n    Legal\n    NoOverflow\n",
        );
        put(
            "MBare.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    QueueCapacity = 1\nINVARIANTS\n    Legal\n",
        );
        put(
            "MFlat.cfg",
            "CONSTANTS\n    QueueCapacity = 1\nINVARIANTS\n    Legal\n",
        );
        let checks = model(json!({"module": "M",
            "runs": [{"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}],
            "symbolic": [{"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"}]}));
        assert_eq!(
            declared(&checks, dir.path(), models::Records::Read),
            Vec::<String>::new()
        );
        let bare = model(json!({"module": "M",
            "runs": [{"config": "MBare.cfg", "expect": "holds", "states": 7, "depth": 4}],
            "symbolic": [{"run": "MBare.cfg", "module": "MFlat", "config": "MFlat.cfg"}]}));
        let problems = declared(&bare, dir.path(), models::Records::Read);
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(
            problems[0].starts_with(
                "M: MFlat.cfg [symbolic]: MFlat holds its queues at the capacities its constants \
                 give, and MBare.cfg does not check NoOverflow at them"
            ),
            "{problems:#?}"
        );
        assert!(defines("A == 1\nNoOverflow == TRUE\n", NO_OVERFLOW));
        assert!(!defines(
            "NoOverflowed == TRUE\n\\* NoOverflow == TRUE\n",
            NO_OVERFLOW
        ));
    }

    /// A symbolic run is asked from the module's start by its step, for its
    /// length, gives the solver the larger part of the memory the judge was
    /// given, and leaves out a transition a step cannot take. Turns red if
    /// the heap is the judge's split for TLC, the total moves, a transition
    /// that cannot be taken is kept, or the run asks another module, start,
    /// step, length or invariant than it was asked.
    #[test]
    fn a_symbolic_run_gives_the_solver_its_memory_and_no_step_it_cannot_take() {
        let asked = Asked {
            module: "MFlat".to_string(),
            extra: Vec::new(),
            constants: "CONSTANTS\nPart = TRUE\n".to_string(),
            invariants: vec!["Safe".to_string()],
        };
        let memory = tlc::Memory::of_total(24576);
        let tools = apalache::Tools {
            tool: Path::new("apalache-mc"),
            java_home: Path::new("/opt/jre"),
        };
        let run = apalache_run(tools, memory, Path::new("."), &asked, 8);
        assert_eq!(run.memory, memory.solver_first());
        assert_eq!(
            (run.memory.heap_mb(), run.memory.total_mb()),
            (7373, 24576),
            "a third of what the overhead of 2457 leaves of 24576"
        );
        assert_eq!(
            (run.module, run.init, run.next, run.length),
            ("MFlat", "Init", "Next", 8)
        );
        assert_eq!(run.constants, "CONSTANTS\nPart = TRUE\n");
        assert_eq!(run.invariants, ["Safe"]);
        assert_eq!(run.disabled, apalache::Disabled::Discarded);
    }

    /// Turns red if Apalache's finding a violation, or not judging, passes as
    /// its agreeing with TLC, or a run a signal ended is not told by the
    /// signal and the memory it was given.
    #[test]
    fn apalache_agrees_only_by_finding_every_invariant_holding() {
        let m = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}]}));
        let answer = |status: i32, signal: Option<i32>| apalache::Answer {
            status,
            signal,
            output: String::new(),
            given: tlc::Memory::of_total(16384),
        };
        assert_eq!(judged(&m.symbolic[0], &answer(apalache::HOLDS, None)), None);
        assert!(judged(&m.symbolic[0], &answer(apalache::VIOLATED, None))
            .expect("refused")
            .contains("Apalache finds one of M.cfg violated"));
        assert!(judged(&m.symbolic[0], &answer(120, None))
            .expect("no verdict")
            .contains("status 120"));
        let killed = judged(&m.symbolic[0], &answer(apalache::ENDED_BY_SIGNAL, Some(9)))
            .expect("no verdict");
        assert!(
            killed.contains("did not judge M.cfg: it ended on signal 9 (SIGKILL: "),
            "{killed}"
        );
        assert!(
            killed.contains("a heap of 9830 megabytes of a total of 16384"),
            "{killed}"
        );
    }
}
