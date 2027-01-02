// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input of a scenario that names a child (docs/adr/0261, D5), replayed by
// the Rust lane on the placard of the properties judge's fixtures, whose child
// is the standard record list: the event reaches the child through the router
// the machine's host gave it, and the child tells its parent, as the model the
// judge composes has it.

use sce_gen_emit::run_trace::{Input, InputKind, RunTrace as Scenario};
use sce_gen_formal::formal::replay::parting;
use serde_json::{json, Map, Value};

use super::a_scenario_of_the_turnstile_is_its_run::replay_on;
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

/// The run TLC gives of BROKEN-PEER-1 (placard_peer_broken_properties.scxml):
/// the change comes before anything comes to the placard, which then shows a
/// label it did not write. It is the run this lane takes, step for step and
/// with its data. Turns red if the lane's child tells its parent another
/// event or other data than the model's copy does, or the placard takes what
/// it is told otherwise.
#[test]
fn the_run_a_peers_change_breaks_a_promise_by_is_the_rust_lanes() {
    let data = |shown: &str, standing: u32| json!({"joined": false, "written": 0, "shown": shown, "standing": standing});
    let text = json!({
        "version": 3,
        "lane": "model",
        "steps": [
            {"kind": "start", "entered": ["holding"], "configuration": ["holding"],
             "datamodel": data("0", 0), "called": []},
            {"kind": "external", "event": "record_list.register",
             "data": {"id": 1, "field": 1, "count": 1, "value": "9", "text": "",
                      "wallTime": "10", "counter": 0, "nodeId": "2"},
             "fired": [{"source": "holding", "index": 2}], "exited": [], "entered": [],
             "configuration": ["holding"], "datamodel": data("9", 1), "called": []}
        ],
        "inputs": [
            {"kind": "arrive", "invoke": "list", "after": 1, "event": "record_list.change",
             "data": change(1).data}
        ]
    })
    .to_string();
    let scenario = Scenario::from_json(&text).expect("the scenario is a run trace");
    assert_eq!(scenario.inputs, [change(1)]);
    let trace = replay_on(PlacardPolicy::new(), "BROKEN-PEER-1", &scenario.inputs);
    let run = Scenario::from_json(&trace.to_json()).expect("the lane writes the run trace form");
    assert_eq!(parting(&scenario, &run), None);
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

/// PEER-2 of placard_peer_properties.scxml: where the placard wrote its label
/// before the change came, two stand, and it shows its own, the first by its
/// stamp. Turns red if this lane tells the later one first, which the model
/// does not.
#[test]
fn a_placard_shows_its_own_of_two_labels_on_the_rust_lane() {
    let told = at_the_end(&[
        came(None, 1, "open", None),
        came(None, 2, "relabel", None),
        change(3),
    ]);
    assert_eq!(told["standing"], json!(2), "{told:?}");
    assert_eq!(told["shown"], json!("1"), "{told:?}");
}

/// A scenario whose input names a child the machine does not run is not
/// replayed in part. Turns red if the event is dropped.
#[test]
#[should_panic(expected = "no child of `lists` is running")]
fn an_event_for_a_child_that_does_not_run_is_refused_on_the_rust_lane() {
    at_the_end(&[came(Some("lists"), 1, "record_list.close", None)]);
}
