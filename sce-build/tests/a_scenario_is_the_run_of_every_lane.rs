// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Each scenario of the properties judge's turnstile is the run of every lane
//! that replays it (docs/adr/0115, D15 and the converse of D8). A scenario is
//! the run TLC gave of a violation or a witness
//! (`sce-codegen formal properties --scenarios`); each lane's harness gives the
//! machine the scenario's inputs and records the run its trace port is told
//! beside it, `<name>.<lane>.json`:
//!
//! - `rust`: `backends/rust/generator-judged/tests/judged/a_scenario_of_the_turnstile_is_its_run.rs`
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
//!
//! The same harnesses replay the turnstile's paths, the suite
//! `sce-codegen formal paths --suite` chose of its model as its tests
//! (docs/adr/0156, D16), in `paths/` beside the scenarios; a lane that
//! replayed none of them is refused by name.
//!
//! An event the environment of a child brings it (docs/adr/0261, D5) comes to
//! the child's session and not to the machine. The placard's scenarios, in
//! `child_scenarios/`, hold each lane to that:
//!
//! - `rust`: `backends/rust/generator-judged/tests/judged/a_scenario_hands_a_child_what_a_peer_sent_it.rs`
//! - `c11`: `backends/c/tests/integration/test_a_scenario_hands_a_child_what_a_peer_sent_it.c`
//! - `cpp`: `tests/integration/AScenarioHandsAChildWhatAPeerSentItTest.cpp`
//! - `go`: `backends/go/tests/run_trace/a_scenario_hands_a_child_what_a_peer_sent_it_test.go`
//! - `kotlin`: `backends/kotlin/tests/src/test/kotlin/com/sce/formal/AScenarioHandsAChildWhatAPeerSentItTest.kt`
//! - `python`: `backends/python/tests/trace_port/test_a_scenario_hands_a_child_what_a_peer_sent_it.py`
//! - `swift`: `backends/swift/tests/Tests/StaticDatamodelTests/AScenarioHandsAChildWhatAPeerSentItTests.swift`

use std::path::{Path, PathBuf};

use sce_build::formal::coverage::Alteration;
use sce_build::formal::document_model;
use sce_build::formal::paths::{judge_replays, Digests};
use sce_build::formal::replay::judge_dir;
use sce_build::generator::Language;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/formal_properties")
}

fn scenarios_dir() -> PathBuf {
    fixtures_dir().join("scenarios")
}

/// Every backend's harness replays a scenario, under its canonical name.
fn lanes() -> Vec<&'static str> {
    Language::ALL
        .iter()
        .map(|lang| lang.canonical_name())
        .collect()
}

#[test]
fn every_scenario_of_the_turnstile_is_the_run_of_every_lane() {
    let problems = judge_dir(&scenarios_dir(), &lanes());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// docs/adr/0261, D5: an event a peer sent a child reaches the child on every
/// lane, and what the child then tells its machine is what the model's copy of
/// it does. `BROKEN-PEER-1` is the run TLC gave of the violation of
/// `placard_peer_broken_properties.scxml`; `TWO-LABELS`, where the machine has
/// written a label of its own before the peer's comes, is worked out from the
/// two documents by hand. Turns red if a lane stops replaying one of the two, or
/// hands the event to the machine.
#[test]
fn every_scenario_of_the_placards_child_is_the_run_of_every_lane() {
    let problems = judge_dir(&fixtures_dir().join("child_scenarios"), &lanes());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// docs/adr/0156, D16: every path of the turnstile's suite is the run of every
/// lane, the suite is of the documents as they are, and no lane replayed none
/// of it. Turns red if a lane's harness stops replaying the suite, a path's
/// run parts from the model's, or the turnstile, its properties or its
/// exploration move without the paths chosen again.
#[test]
fn every_path_of_the_turnstile_is_the_run_of_every_lane() {
    let documents = sce_build::formal::properties::read(
        &fixtures_dir().join("turnstile_properties.scxml"),
        &fixtures_dir().join("turnstile_exploration.scxml"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|_| panic!("the turnstile's documents read"));
    let lanes = lanes();
    let judged = judge_replays(
        &fixtures_dir().join("paths"),
        &Digests::of(&documents),
        &lanes,
    )
    .unwrap_or_else(|refused| panic!("{refused}"));
    assert!(judged >= lanes.len(), "{judged} runs judged");
}

/// The model of a document of the fixtures, written under one label and one
/// module name so two documents' models compare by what they say: a machine
/// is named by its file's stem, and the altered turnstile's file is its own.
/// Both modules are read, since the flat one holds the document's tables
/// (docs/adr/0156, D17): a transition taken out moves only that one.
fn model_of(model: &sce_build::model::SCXMLModel) -> String {
    let options = document_model::Options {
        module: Some("turnstile"),
        ..document_model::Options::default()
    };
    let written = document_model::write(model, "turnstile.scxml", options)
        .unwrap_or_else(|e| panic!("the turnstile's model is written: {e}"));
    format!("{}\n{}", written.text, written.flat)
}

/// docs/adr/0156, D16: the altered turnstile the Rust lane replays the paths
/// on (backends/rust/generator-judged/tests/judged/a_scenario_of_the_turnstile_is_its_run.rs) is
/// the turnstile with transition 1 of `unlocked` taken out, as the coverage
/// judge takes it out, so a path that parts there finds that alteration and no
/// other. Turns red if the fixture and the alteration say different machines.
#[test]
fn the_altered_turnstile_is_the_coverage_judges_alteration_of_it() {
    let read = |name: &str| {
        let path = fixtures_dir().join(name);
        document_model::read_document(
            path.to_str().expect("a UTF-8 path"),
            document_model::Reading::default(),
        )
        .unwrap_or_else(|_| panic!("{} is read", path.display()))
    };
    let taken_out = Alteration::TakenOut {
        state: "unlocked".to_string(),
        index: 1,
    }
    .apply(&read("turnstile.scxml"));
    assert_eq!(
        model_of(&read("turnstile_altered.scxml")),
        model_of(&taken_out)
    );
    assert_ne!(model_of(&read("turnstile.scxml")), model_of(&taken_out));
}
