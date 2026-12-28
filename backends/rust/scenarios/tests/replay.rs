// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The replay itself, held to what it makes of a scenario before a machine sees
// it: how it reads a byte string, a wait, a deployment and an open, what it
// refuses, and how it tells the children of a machine apart.
//
// These are no unit tests of the library, which has no test target of its own
// (its manifest says why): each asks what the library offers its callers.

use std::sync::{Arc, Mutex};

use sce_rust_runtime::{ChildMeshRouter, HostSendRequest};
use sce_rust_scenarios::child_mesh::Children;
use sce_rust_scenarios::{
    bytes_as_wire, deployment_of, no_deployment, no_open, open_of, scenario_value, step_wait_us,
};
use serde_json::{json, Value};

/// A byte string is handed to the machine as the wire's text of its bytes, read
/// in either case, wherever the scenario states one; a text, and a record of more
/// than one member, stay as they are; and the `deployment` is a configuration's
/// text, left as the file would hold it.
#[test]
fn a_byte_string_is_read_as_the_wire_writes_it_and_the_deployment_is_not() {
    let text = r#"{"machine": "m", "inputs": {"seed": {"hex": "0A"}},
        "deployment": {"key": {"hex": "00"}},
        "steps": [{"event": "e", "data": {"frame": {"hex": "00ff41"}, "label": "hex",
                   "pair": {"hex": "00", "more": 1}},
                   "expect": {"variables": {"frames": [{"hex": ""}, {"hex": "E9"}]}}}]}"#;
    assert_eq!(
        scenario_value(text),
        json!({"machine": "m", "inputs": {"seed": "\n"},
               "deployment": {"key": {"hex": "00"}},
               "steps": [{"event": "e", "data": {"frame": "\u{0}\u{ff}A", "label": "hex",
                          "pair": {"hex": "00", "more": 1}},
                          "expect": {"variables": {"frames": ["", "\u{e9}"]}}}]})
    );
}

/// A step's wait is its microseconds whichever member states it: `advance_us`
/// as written, `advance_ms` a thousand to one and held at the largest count,
/// and none for a step that moves no time.
#[test]
fn a_wait_is_read_as_microseconds_from_either_member() {
    assert_eq!(
        step_wait_us(&json!({"advance_us": 199_999}), "s"),
        Some(199_999)
    );
    assert_eq!(step_wait_us(&json!({"advance_ms": 5}), "s"), Some(5_000));
    assert_eq!(
        step_wait_us(&json!({"advance_ms": u64::MAX}), "s"),
        Some(u64::MAX)
    );
    assert_eq!(step_wait_us(&json!({"event": "go"}), "s"), None);
}

#[test]
#[should_panic(expected = "step 3: the step states its wait twice")]
fn a_wait_stated_in_both_units_fails_the_replay() {
    step_wait_us(&json!({"advance_ms": 1, "advance_us": 1_000}), "step 3");
}

#[test]
#[should_panic(expected = "an odd number of digits")]
fn an_odd_number_of_digits_fails_the_replay() {
    bytes_as_wire(json!({"hex": "abc"}));
}

#[test]
#[should_panic(expected = "no hexadecimal byte")]
fn a_pair_that_is_no_hexadecimal_byte_fails_the_replay() {
    bytes_as_wire(json!({"hex": "0g"}));
}

/// A machine built from its deployment's values is given the scenario's
/// `deployment` as the text a configuration file holds, and a scenario that
/// gives none, or gives one a machine reads nothing of, fails the replay.
#[test]
fn the_deployment_is_handed_to_the_reader_as_a_configuration_text() {
    let read = |text: &str| -> Result<String, ()> { Ok(text.to_string()) };
    let given = r#"{"machine": "m", "deployment": {"hosts": ["a"]}, "steps": []}"#;
    assert_eq!(deployment_of(given, read), r#"{"hosts":["a"]}"#);
    no_deployment(r#"{"machine": "m", "steps": []}"#);
    let none = std::panic::catch_unwind(|| deployment_of(r#"{"steps": []}"#, read));
    assert!(
        none.is_err(),
        "a scenario that gives no deployment builds nothing"
    );
    let refused = std::panic::catch_unwind(|| {
        deployment_of(given, |_: &str| -> Result<(), &str> { Err("too many") })
    });
    assert!(
        refused.is_err(),
        "a deployment the reader refuses fails the replay"
    );
    let unread = std::panic::catch_unwind(|| no_deployment(given));
    assert!(
        unread.is_err(),
        "a deployment nothing reads fails the replay"
    );
}

/// A machine opened with values is given the scenario's `open` as the text
/// its opener reads them from, apart from a `deployment` the same scenario
/// gives; and a scenario that gives none, or gives one a machine reads
/// nothing of, fails the replay (docs/adr/0206, D3).
#[test]
fn the_open_is_handed_to_the_reader_apart_from_the_deployment() {
    let read = |text: &str| -> Result<String, ()> { Ok(text.to_string()) };
    let given = r#"{"machine": "m", "open": {"rooms": 3}, "deployment": {"hosts": ["a"]},
        "steps": []}"#;
    assert_eq!(open_of(given, read), r#"{"rooms":3}"#);
    assert_eq!(deployment_of(given, read), r#"{"hosts":["a"]}"#);
    no_open(r#"{"machine": "m", "deployment": {"hosts": ["a"]}, "steps": []}"#);
    let none = std::panic::catch_unwind(|| {
        open_of(r#"{"deployment": {"hosts": ["a"]}, "steps": []}"#, read)
    });
    assert!(none.is_err(), "a scenario that gives no open opens nothing");
    let refused = std::panic::catch_unwind(|| {
        open_of(given, |_: &str| -> Result<(), &str> { Err("too many") })
    });
    assert!(
        refused.is_err(),
        "an open the reader refuses fails the replay"
    );
    let unread = std::panic::catch_unwind(|| no_open(given));
    assert!(unread.is_err(), "an open nothing reads fails the replay");
}

/// What the children sent, oldest first.
type Sent = Arc<Mutex<Vec<Value>>>;

fn greet(router: &mut dyn ChildMeshRouter) {
    router.send(HostSendRequest {
        target: "#server".to_string(),
        event_name: "list.hello".to_string(),
        ..HostSendRequest::default()
    });
}

fn starts(sent: &Sent) -> Vec<u64> {
    sent.lock()
        .expect("the record of what was sent")
        .iter()
        .map(|send| send["start"].as_u64().expect("a start"))
        .collect()
}

/// A child a restore resumed is told by the start it had, and what a step
/// delivers to its path reaches it; the path's next start counts on.
#[test]
fn a_resumed_child_keeps_its_start_and_a_later_start_counts_on() {
    let sent: Sent = Arc::default();
    let children = Children::new(Arc::clone(&sent));
    let mut factory = children.factory();
    let mut first = factory("list", "").expect("a router");
    greet(first.as_mut());

    // A restore registers the factory again, and it is asked for the child
    // that was running: the same session, told by the same start.
    let mut registered = children.factory();
    let mut resumed = children
        .resuming(|| registered("list", ""))
        .expect("a router");
    greet(resumed.as_mut());
    assert!(
        children.deliver("list", "list.ping", ""),
        "the resumed child is the one the path runs"
    );
    assert_eq!(
        resumed.take_calls().len(),
        1,
        "a step's event reaches the resumed child's router"
    );

    // A start after the restore is the path's second.
    let mut again = registered("list", "").expect("a router");
    greet(again.as_mut());
    assert_eq!(starts(&sent), [1, 1, 2]);
}
