// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The symbolic runs of a models manifest (docs/adr/0156, D17): a holding run
//! of TLC whose invariants Apalache checks too, at the same parameters, over
//! every execution of at most as many steps as the run records distinct
//! states, less one.
//!
//! Every state TLC reached is the last of a path from an initial state that
//! visits no state twice, and such a path has at most as many steps as there
//! are states, less one: the bound covers every reachable state, which is the
//! completeness threshold of bounded model checking at the reachability
//! diameter (Biere, Cimatti, Clarke and Zhu, "Symbolic model checking without
//! BDDs", TACAS 1999; Kroening and Strichman, VMCAI 2003). So Apalache, which
//! encodes the module as constraints and reads it as its own type checker
//! types it, judges the same invariants over the same states TLC enumerated:
//! the two tools agree on what the model is, or the module says something one
//! of them reads otherwise.
//!
//! The bound is the count the holding run records, so it moves with it
//! (`--record`), and a symbolic run is a unit of its own in the shards.

use std::collections::BTreeSet;
use std::path::Path;

use super::apalache;
use super::models::{self, Model, RunDecl};
use super::FormalError;

/// The unit a symbolic run is in the shards and in the report.
pub fn unit_name(config: &str) -> String {
    format!("{config} [symbolic]")
}

/// The steps Apalache explores for `run`: its recorded distinct states, less
/// one. None where it records none, or more than Apalache is given a length
/// for.
pub fn length(run: &RunDecl) -> Option<u32> {
    run.recorded_states().and_then(length_of)
}

/// The steps Apalache explores for a run of `states` distinct states.
pub fn length_of(states: u64) -> Option<u32> {
    u32::try_from(states.checked_sub(1)?).ok()
}

/// What is wrong with the symbolic runs `model` declares, each as one line:
/// one that names no holding run of the model that records its states, one
/// whose configuration checks no invariant, one declared twice, and any of an
/// abstract module, which has no step of its own.
pub fn declared(model: &Model, formal: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let name = &model.module;
    if model.is_abstract && !model.symbolic.is_empty() {
        problems.push(format!(
            "{name}: an abstract module has no step for Apalache to take; what refines it has"
        ));
    }
    let mut seen = BTreeSet::new();
    for config in &model.symbolic {
        let unit = unit_name(config);
        if !seen.insert(config.as_str()) {
            problems.push(format!("{name}: {unit}: declared twice"));
        }
        let Some(run) = model.runs.iter().find(|run| &run.config == config) else {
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
        if length(run).is_none() {
            problems.push(format!(
                "{name}: {unit}: the run records no count of distinct states, which bounds the \
                 executions Apalache checks"
            ));
        }
        let path = formal.join(config);
        if path.is_file() && models::invariants_of(&models::read(&path)).is_empty() {
            problems.push(format!(
                "{name}: {unit}: the configuration checks no invariant for Apalache to agree on"
            ));
        }
    }
    problems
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

/// What Apalache is asked of `run` of `model` in the directory `formal`: the
/// module TLC checks for it, with the module that states the events from
/// outside the run states where it states any (`super::outside`), the
/// constants of its configuration and its invariants.
pub fn asked(formal: &Path, model: &Model, run: &RunDecl) -> Asked {
    let read_config = models::read(&formal.join(&run.config));
    let staged = run
        .outside
        .as_deref()
        .map(|outside| super::outside::stage(&model.module, &run.config, &read_config, outside));
    let (module, extra, config_text) = match staged {
        Some(staged) => (staged.module, vec![staged.file], staged.config),
        None => (model.module.clone(), Vec::new(), read_config),
    };
    Asked {
        module,
        extra,
        constants: models::constants_config(&config_text),
        invariants: models::invariants_of(&config_text).into_iter().collect(),
    }
}

/// What is wrong with Apalache's answer to the symbolic run of `run`, or None
/// where it holds, as TLC found.
pub fn judged(run: &RunDecl, status: i32) -> Option<String> {
    match status {
        apalache::HOLDS => None,
        apalache::VIOLATED => Some(format!(
            "TLC finds every invariant of {} holding and Apalache finds one violated",
            run.config
        )),
        other => Some(format!(
            "TLC finds every invariant of {} holding and Apalache did not judge (status {other})",
            run.config
        )),
    }
}

/// Run Apalache on the symbolic run of `run` of `model`, for `length`
/// steps, the configurations and modules in `formal`. None where it agrees
/// with TLC; otherwise what is wrong and what Apalache printed.
pub fn check_run(
    tool: &Path,
    java_home: &Path,
    formal: &Path,
    model: &Model,
    run: &RunDecl,
    length: u32,
) -> Result<Option<(String, String)>, FormalError> {
    let asked = asked(formal, model, run);
    let answer = apalache::run(&apalache::Run {
        tool,
        java_home,
        sources: formal,
        extra: &asked.extra,
        module: &asked.module,
        constants: &asked.constants,
        init: "Init",
        next: "Next",
        invariants: &asked.invariants,
        length,
    })?;
    Ok(judged(run, answer.status).map(|why| (why, answer.output)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(value: serde_json::Value) -> Model {
        serde_json::from_value(value).expect("a model")
    }

    /// Turns red if the length is not the recorded states less one, or a run
    /// that records none, or none past zero, is given one.
    #[test]
    fn the_length_is_the_recorded_states_less_one() {
        let m = model(json!({"module": "M", "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 17},
            {"config": "N.cfg", "expect": "holds"},
            {"config": "O.cfg", "expect": "holds", "states": 0}]}));
        assert_eq!(length(&m.runs[0]), Some(16));
        assert_eq!(length(&m.runs[1]), None);
        assert_eq!(length(&m.runs[2]), None);
        assert_eq!(length_of(1), Some(0));
        assert_eq!(length_of(u64::MAX), None);
    }

    /// Turns red if a symbolic run of no run, of a violating run, of a run
    /// that records no states, of a configuration with no invariant, of an
    /// abstract module, or declared twice passes; or a whole one does not.
    #[test]
    fn a_symbolic_run_is_of_a_holding_run_that_records_its_states() {
        let dir = crate::formal::WorkDir::new("test-symbolic").expect("a working directory");
        std::fs::write(
            dir.path().join("M.cfg"),
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nINVARIANTS\n    Safe\n",
        )
        .expect("written");
        std::fs::write(dir.path().join("P.cfg"), "SPECIFICATION Spec\n").expect("written");
        let whole = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7}]}));
        assert_eq!(declared(&whole, dir.path()), Vec::<String>::new());
        let wrong = model(json!({"module": "M", "abstract": true,
            "symbolic": ["X.cfg", "V.cfg", "N.cfg", "P.cfg", "P.cfg"], "runs": [
            {"config": "V.cfg", "expect": "violates", "invariant": "Safe"},
            {"config": "N.cfg", "expect": "holds"},
            {"config": "P.cfg", "expect": "holds", "states": 3}]}));
        let problems = declared(&wrong, dir.path());
        for expected in [
            "M: an abstract module has no step for Apalache to take",
            "M: X.cfg [symbolic]: no run of the model has that configuration",
            "M: V.cfg [symbolic]: the run does not hold",
            "M: N.cfg [symbolic]: the run records no count of distinct states",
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
        let m = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7}]}));
        let plain = asked(dir.path(), &m, &m.runs[0]);
        assert_eq!(plain.module, "M");
        assert!(plain.extra.is_empty());
        assert_eq!(plain.constants, "CONSTANTS\nPart = TRUE\n");
        assert_eq!(plain.invariants, ["Legal", "Safe"]);
        let staged = model(json!({"module": "M", "symbolic": ["M.cfg"], "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7, "outside": ["go"]}]}));
        let outside = asked(dir.path(), &staged, &staged.runs[0]);
        assert_eq!(outside.module, "M_Outside");
        assert_eq!(outside.extra.len(), 1);
        assert!(
            outside.constants.contains("Outside <- OutsideEvents"),
            "{}",
            outside.constants
        );
    }

    /// Turns red if Apalache's finding a violation, or not judging, passes as
    /// its agreeing with TLC.
    #[test]
    fn apalache_agrees_only_by_finding_every_invariant_holding() {
        let m = model(json!({"module": "M", "runs": [
            {"config": "M.cfg", "expect": "holds", "states": 7}]}));
        assert_eq!(judged(&m.runs[0], apalache::HOLDS), None);
        assert!(judged(&m.runs[0], apalache::VIOLATED)
            .expect("refused")
            .contains("Apalache finds one violated"));
        assert!(judged(&m.runs[0], 120)
            .expect("no verdict")
            .contains("status 120"));
    }
}
