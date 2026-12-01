// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Each scenario of the properties judge's turnstile is the run of every lane
//! that replays it (docs/adr/0115, D15 and the converse of D8). A scenario is
//! the run TLC gave of a violation or a witness
//! (`sce-codegen formal properties --scenarios`); each lane's harness gives the
//! machine the scenario's inputs and records the run its trace port is told
//! beside it, `<name>.<lane>.json`:
//!
//! - `rust`: `backends/rust/tests/tests/a_scenario_of_the_turnstile_is_its_run.rs`
//! - `c11`: `backends/c/tests/integration/test_a_scenario_of_the_turnstile_is_its_run.c`
//! - `cpp`: `tests/w3c/run_traces/AScenarioOfTheTurnstileIsItsRunTest.cpp`
//! - `go`: `backends/go/tests/run_trace/a_scenario_of_the_turnstile_is_its_run_test.go`
//! - `kotlin`: `backends/kotlin/tests/src/test/kotlin/com/sce/formal/AScenarioOfTheTurnstileIsItsRunTest.kt`
//! - `python`: `backends/python/tests/trace_port/test_a_scenario_of_the_turnstile_is_its_run.py`
//! - `swift`: `backends/swift/tests/Tests/EcmaScriptMachinesTests/AScenarioOfTheTurnstileIsItsRunTests.swift`
//!
//! Here every recorded run is held to be its scenario's, step for step, and
//! every scenario to have a run of each lane, so a scenario added without its
//! replays, or a replay that parts from the model, is seen without TLC.

use std::path::{Path, PathBuf};

use sce_build::formal::replay::judge_dir;
use sce_build::generator::Language;

fn scenarios_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/formal_properties/scenarios")
}

#[test]
fn every_scenario_of_the_turnstile_is_the_run_of_every_lane() {
    // Every backend's harness replays a scenario, under its canonical name.
    let lanes: Vec<&str> = Language::ALL
        .iter()
        .map(|lang| lang.canonical_name())
        .collect();
    let problems = judge_dir(&scenarios_dir(), &lanes);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
