// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input of a scenario that names a child (docs/adr/0261, D5), replayed by
// the Rust lane on the placard of the properties judge's fixtures, whose child
// is the standard record list: the event reaches the child through the router
// the machine's host gave it, and the child tells its parent, as the model the
// judge composes has it.

use sce_gen_emit::run_trace::{Input, InputKind, RunTrace as Scenario};
use serde_json::{json, Map, Value};

use super::a_scenario_of_the_turnstile_is_its_run::{
    each_scenario_is_its_run, fixture_dir, replay_on,
};
use placards::placard_sm::PlacardPolicy;

/// The placard with what it and its list import, which `build.rs` generates.
mod placards {
    include!(concat!(env!("OUT_DIR"), "/placard.rs"));
}

/// The data of the placard once the run of `inputs` is over.
fn at_the_end(inputs: &[Input]) -> Map<String, Value> {
    let trace = replay_on(PlacardPolicy::new(), "the placard", inputs);
    let run = Scenario::from_json(&trace.to_json()).expect("the lane writes the run trace form");
    run.said
        .last()
        .and_then(|last| last.datamodel.clone())
        .expect("a static machine's run says its data at every step")
}

fn came(invoke: Option<&str>, after: usize, event: &str, data: Option<Value>) -> Input {
    Input {
        kind: InputKind::Arrive,
        invoke: invoke.map(str::to_string),
        after,
        event: event.to_string(),
        data,
    }
}

/// The change placard_peer_exploration.scxml names, in the saved form a
/// scenario writes: another member's label of 9, written over none.
fn change(after: usize) -> Input {
    let data = json!({
        "by": "2", "wallTime": "10", "counter": 0,
        "ops": [{"kind": 0, "id": 1, "field": 1, "value": "9", "text": "",
                 "wallTime": "0", "counter": 0, "nodeId": "0"}]
    });
    came(Some("list"), after, "record_list.change", Some(data))
}

/// Each scenario of `child_scenarios` is the run this lane takes, step for step
/// and with its data, and the recorded run the every-lane judge reads
/// (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), which says where
/// each scenario comes from. Turns red if the lane's child tells its parent
/// another event or other data than the model's copy does, or the placard takes
/// what it is told otherwise.
#[test]
fn each_scenario_of_the_placards_child_is_its_run_on_the_rust_lane() {
    each_scenario_is_its_run(
        &fixture_dir("child_scenarios"),
        "the placard's two documents and by hand",
        |name, inputs| replay_on(PlacardPolicy::new(), name, inputs),
    );
}

/// The placard that opened shows 9 once its list was handed the change, and 0
/// without it. Turns red if the change is handed to the machine, to no child,
/// or is not taken by the time the machine settles.
#[test]
fn a_change_handed_to_the_list_reaches_the_placard_on_the_rust_lane() {
    let open = came(None, 1, "open", None);
    let alone = at_the_end(std::slice::from_ref(&open));
    assert_eq!(alone["shown"], json!("0"), "{alone:?}");
    let told = at_the_end(&[open, change(2)]);
    assert_eq!(told["shown"], json!("9"), "{told:?}");
    assert_eq!(told["standing"], json!(1), "{told:?}");
}

/// A scenario whose input names a child the machine does not run is not
/// replayed in part. Turns red if the event is dropped.
#[test]
#[should_panic(expected = "no child of `lists` is running")]
fn an_event_for_a_child_that_does_not_run_is_refused_on_the_rust_lane() {
    at_the_end(&[came(Some("lists"), 1, "record_list.close", None)]);
}
