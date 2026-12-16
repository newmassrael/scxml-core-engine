// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine that talks to itself over a wire that brings back what it sends
//! runs the same in every lane that couples a link (docs/adr/0111, D2 and D3,
//! order step 5).
//!
//! `tests/forge/conformance/link_events/link_events_talker.scxml` sends a
//! turn over an instance of the link it imports and answers each turn a row of
//! that link raises. Each lane's host stands the instances on such wires twice,
//! once posting each row's event and once processing it under the drive, with
//! the machine's trace port on, and records the run the port is told beside
//! the document, `link_events_talker.<run>.<lane>.json`:
//!
//! - `rust`: `backends/rust/forge-conformance/tests/forge_link_loopback.rs`
//! - `c11`: `backends/c/tests/integration/test_a_machine_talks_to_itself_over_a_loopback_link.c`
//! - `cpp`: `tests/link_cpp/a_machine_talks_to_itself_over_a_loopback_link.cpp`
//!   (docs/adr/0233, D9 step 2)
//!
//! Each lane holds its own run to its recorded file byte for byte, so the
//! files are the lanes' runs as they are. Here every lane's recorded run of
//! a conversation is held to be one run with the Rust lane's, step for step and in what each step
//! says of the data (`sce_build::formal::replay::parting`), and each to be the
//! conversation the document describes, so a lane whose coupling or whose send
//! parts from the other's is seen without either lane's toolchain.
//!
//! Recording again, after a change that moves a run on purpose, is each
//! lane's test run with `UPDATE_EXPECT=1` set.

use std::path::{Path, PathBuf};

use sce_build::formal::replay::parting;
use sce_build::run_trace::{Microstep, RunTrace, Step};

/// The conversations each lane records: its rows posted, off the drive, and
/// processed under it.
const RUNS: [&str; 2] = ["posted", "driven"];

/// The lanes that couple a link and send over one.
const LANES: [&str; 3] = ["rust", "c11", "cpp"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// The run `lane` recorded of the conversation `run`.
fn recorded(run: &str, lane: &str) -> RunTrace {
    let path = fixtures().join(format!("link_events_talker.{run}.{lane}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{} cannot be read ({e}): record it by running the {lane} lane's test of the \
             conversation with UPDATE_EXPECT=1 set",
            path.display()
        )
    });
    let read = RunTrace::from_json(&text)
        .unwrap_or_else(|e| panic!("{} is no run trace: {e}", path.display()));
    assert_eq!(
        read.lane,
        lane,
        "{} names the lane that ran it",
        path.display()
    );
    read
}

/// A step as this test reads it: its kind, the event it took, and the
/// transitions its microstep took, each by its source and its position among
/// the source's own.
type Taken = (&'static str, Option<String>, Vec<(String, u32)>);

fn rows(microstep: &Microstep) -> Vec<(String, u32)> {
    microstep
        .fired
        .iter()
        .map(|fired| (fired.source.clone(), fired.index))
        .collect()
}

fn taken(run: &RunTrace) -> Vec<Taken> {
    run.steps
        .iter()
        .map(|step| {
            let (event, fired) = match step {
                Step::Start { .. } | Step::Stop { .. } => (None, Vec::new()),
                Step::Eventless(microstep) => (None, rows(microstep)),
                Step::Internal { event, microstep } | Step::External { event, microstep } => {
                    (Some(event.clone()), rows(microstep))
                }
            };
            (step.kind(), event, fired)
        })
        .collect()
}

/// An external step on `event` that took the transition `index` of `source`.
fn on(event: &str, source: &str, index: u32) -> Taken {
    (
        "external",
        Some(event.to_string()),
        vec![(source.to_string(), index)],
    )
}

/// How many steps a run takes before `begin`: its start, and one for each
/// instance its host opens, one where the wire loops back and two where a
/// pair's wires cross.
fn steps_before_begin(run: &str) -> usize {
    match run {
        "posted" => 2,
        _ => 3,
    }
}

/// The steps of the conversation `run`, as the document describes it: the
/// start; the first instance opened, which the machine keeps, and under the
/// drive the second, which it counts; the turn `begin` sends; three turns
/// each answered, and the frame of each; the turn with none left, which quiets
/// the machine, and its frame; the stop; and the exit of the interpreter.
fn described(run: &str) -> Vec<Taken> {
    let mut steps = vec![
        ("start", None, Vec::new()),
        on("talked.opened", "waiting", 0),
    ];
    if steps_before_begin(run) == 3 {
        steps.push(on("talked.opened", "joined", 0));
    }
    steps.push(on("begin", "talking", 0));
    for _ in 0..3 {
        steps.push(on("talked.turn", "talking", 1));
        steps.push(on("talked.frame", "joined", 1));
    }
    steps.push(on("talked.turn", "talking", 2));
    steps.push(on("talked.frame", "joined", 1));
    steps.push(on("stop", "joined", 4));
    steps.push(("stop", None, Vec::new()));
    steps
}

/// docs/adr/0111, D2 and D3, and docs/adr/0233, D9 step 2: every lane's
/// recorded run of each conversation is one run with the Rust lane's, in the
/// steps they take and in what each step says of the data. Turns red if a
/// lane's coupling raises a row's events in another order, its send encodes
/// another frame, or its machine holds another datamodel after a step than
/// the Rust lane's.
#[test]
fn each_conversation_is_one_run_in_every_lane() {
    for run in RUNS {
        let rust = recorded(run, "rust");
        for lane in LANES.into_iter().filter(|lane| *lane != "rust") {
            if let Some(parted) = parting(&rust, &recorded(run, lane)) {
                panic!(
                    "the {lane} lane's conversation {run}, held to the Rust lane's run: {parted}"
                );
            }
        }
    }
}

/// Each recorded run is the conversation the document describes, so the lanes
/// agree on that run and on no other. Turns red if a recorded run takes a step
/// the document does not describe, such as an `error.communication` a failed
/// send raised, or misses one.
#[test]
fn each_recorded_run_is_the_conversation_the_document_describes() {
    for run in RUNS {
        for lane in LANES {
            assert_eq!(
                taken(&recorded(run, lane)),
                described(run),
                "the {lane} lane's run of the conversation {run}"
            );
        }
    }
}

/// From `begin` on, a lane takes the same steps whether its rows are posted
/// and taken at the next step or processed under the drive, within the pump's
/// call: the states it exits and enters and the configuration each step
/// leaves, beside the rows. Turns red if a lane's drive takes a row's event
/// through another step than its inbox does.
#[test]
fn a_lane_takes_the_same_steps_under_the_drive_as_off_it() {
    for lane in LANES {
        let (posted, driven) = (recorded("posted", lane), recorded("driven", lane));
        assert_eq!(
            posted.steps[steps_before_begin("posted")..],
            driven.steps[steps_before_begin("driven")..],
            "the {lane} lane's conversation from `begin` on"
        );
    }
}

/// The count each turn carried, as the step that took the turn says its data
/// (docs/adr/0156, D17): three, and one fewer each turn, to none. The data is
/// the record the row's codec decoded of the frame a send encoded, so the
/// frame sent is the frame heard. Turns red if a row decodes another byte than
/// the send before it encoded, or a lane's step says no data of a row's event.
#[test]
fn each_turn_carries_one_fewer_than_the_turn_before_it() {
    for run in RUNS {
        for lane in LANES {
            let told = recorded(run, lane);
            let turns: Vec<Option<u64>> = told
                .steps
                .iter()
                .zip(&told.said)
                .filter(|(step, _)| {
                    matches!(step, Step::External { event, .. } if event == "talked.turn")
                })
                .map(|(_, said)| {
                    said.data
                        .as_ref()
                        .and_then(|data| data.get("left"))
                        .and_then(serde_json::Value::as_u64)
                })
                .collect();
            assert_eq!(
                turns,
                [Some(3), Some(2), Some(1), Some(0)],
                "the turns of the {lane} lane's run of the conversation {run}"
            );
        }
    }
}

/// Each run ends with what four turns leave in the machine's variables, which
/// every step says in the saved form: four said and four heard, a frame for
/// each, none left, no send failed, and the instances its host opened. Turns
/// red if a recorded run says no datamodel, or a lane counted a turn twice or
/// not at all.
#[test]
fn each_run_ends_with_the_counts_of_four_turns() {
    for run in RUNS {
        for lane in LANES {
            let told = recorded(run, lane);
            let datamodel = told
                .said
                .last()
                .and_then(|said| said.datamodel.as_ref())
                .unwrap_or_else(|| {
                    panic!("the {lane} lane's run of {run} says its datamodel at every step")
                });
            let ends = steps_before_begin(run) - 1;
            for (variable, value) in [
                ("ends", ends),
                ("said", 4),
                ("heard", 4),
                ("left", 0),
                ("frames", 4),
                ("failed", 0),
            ] {
                assert_eq!(
                    datamodel.get(variable).and_then(serde_json::Value::as_u64),
                    u64::try_from(value).ok(),
                    "`{variable}` once the {lane} lane's run of {run} is over"
                );
            }
        }
    }
}
