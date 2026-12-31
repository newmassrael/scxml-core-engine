// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A machine whose deployment lists a view of it `readable:` answers the request for a page of the
//! view itself (docs/adr/0194, D7): the request's data read as a payload is, the page as the JSON of
//! the record its document names, and nothing of the machine changed by it. Its host asks it by one
//! function that names no type of the document (`PersistentPolicy::answer_read`), so what a host does
//! with the answer is told apart from it (crate `sce-rust-mesh`, `pool::tests::reading_pages`).
//!
//! The machine is the module `readable_view` of the tree `rust-integration`, generated for
//! `sce-build/tests/fixtures/readable_view/deploy.yaml`.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{PersistentPolicy, ReadRefused, Reader, StateRefusal};
use sce_rust_runtime::Engine;
use sce_rust_tests::integration::readable_view::readable_tasks_sm::ReadableTasksPolicy as Policy;
use serde_json::{json, Value};

const LIST: &str = "service.request.list.tasks";

fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(Policy::new_in_place(slot))
}

/// The machine started, with four open tasks of project 1, one done, and one of project 2.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    for (key, project, state, due) in [
        (10, 1, "open", 50),
        (11, 1, "open", 20),
        (12, 1, "done", 10),
        (13, 1, "open", 20),
        (14, 1, "open", 30),
        (20, 2, "open", 25),
    ] {
        let task = json!({
            "key": key, "project": project, "state": state, "due": due, "title": format!("t\"{key}")
        });
        engine.raise_external_by_name("task.put", &task.to_string());
        engine.step();
    }
    engine
}

/// The page `engine` answers the request `data` with, or the place and the reason it refuses it for.
fn ask(engine: &Engine<Policy>, data: &Value) -> Result<Value, (String, String)> {
    Policy::answer_read(engine, LIST, &Reader::default(), &data.to_string())
        .expect("the deployment lists the view under the request")
        .map(|page| serde_json::from_str(&page).expect("a page is JSON"))
        .map_err(|refused| match refused {
            ReadRefused::Payload(refusal) => {
                (refusal.pointer().to_string(), refusal.reason().to_string())
            }
            other => panic!("a view everyone reads alike: {other}"),
        })
}

/// Each parameter selects, the enumeration by its name; a page holds the rows the view declares and
/// in its order, their texts as JSON writes them and a 64-bit key as the text of its digits, the
/// count of every row, and the key the next page is read after, which the client sends back as it was
/// told it. Red if a parameter, the seek key or the limit is not the request's own.
#[test]
fn a_client_walks_a_view_with_the_key_each_page_ends_with() {
    let engine = started();
    let first = ask(
        &engine,
        &json!({"project": 1, "state": "open", "after": null, "limit": 2}),
    )
    .expect("a page");
    assert_eq!(
        first,
        json!({
            "rows": [
                {"task": "11", "state": "open", "due": 20, "title": "t\"11"},
                {"task": "13", "state": "open", "due": 20, "title": "t\"13"},
            ],
            "total": 4,
            "next": {"due": 20, "task": "13"},
        })
    );
    let second = ask(
        &engine,
        &json!({"project": 1, "state": "open", "after": first["next"], "limit": 60000}),
    )
    .expect("a page");
    assert_eq!(
        second,
        json!({
            "rows": [
                {"task": "14", "state": "open", "due": 30, "title": "t\"14"},
                {"task": "10", "state": "open", "due": 50, "title": "t\"10"},
            ],
            "total": 4,
            "next": null,
        }),
        "a limit past the view's bound reads the bound"
    );
    let done = ask(
        &engine,
        &json!({"project": 1, "state": "done", "after": null, "limit": 2}),
    )
    .expect("a page");
    assert_eq!(done["rows"][0]["task"], json!("12"));
    assert_eq!(done["total"], json!(1));
    let count = ask(
        &engine,
        &json!({"project": 2, "state": "open", "after": null, "limit": 0}),
    )
    .expect("a page");
    assert_eq!(
        count,
        json!({"rows": [], "total": 1, "next": null}),
        "a limit of 0 reads the count alone"
    );
}

/// A request whose data is no value of its schema is refused by the reader every payload is read by,
/// with the place in it: the first page is asked for with a null `after`, and a request without the
/// key is not one. An event the deployment lists no view under is none of the machine's. Red if a
/// value out of its type is read as another, or another event is answered.
#[test]
fn a_request_that_is_no_value_of_its_schema_is_refused_with_the_place() {
    let engine = started();
    for (data, place) in [
        (
            json!({"project": 256, "state": "open", "after": null, "limit": 2}),
            "/project",
        ),
        (
            json!({"project": 1, "state": "shut", "after": null, "limit": 2}),
            "/state",
        ),
        (
            json!({"project": 1, "state": "open", "after": {"due": 1, "task": "x"}, "limit": 2}),
            "/after/task",
        ),
        (
            json!({"project": 1, "state": "open", "after": null, "limit": -1}),
            "/limit",
        ),
        (json!({"project": 1, "state": "open", "limit": 2}), "/after"),
    ] {
        let (pointer, reason) = ask(&engine, &data).expect_err("no value of the schema");
        assert_eq!(pointer, place, "{data}: {reason}");
        assert!(!reason.is_empty(), "{data}");
    }
    for event in ["task.put", "service.request.list"] {
        assert!(Policy::answer_read(&engine, event, &Reader::default(), "{}").is_none());
    }
}

/// A read changes nothing of the machine: what it saves is the same before and after one. Red if the
/// answer is made through anything the machine keeps.
#[test]
fn a_read_leaves_the_machine_as_it_was() {
    let engine = started();
    let saved = || Policy::save_at(&engine, 0).expect("saves").to_json();
    let before = saved();
    ask(
        &engine,
        &json!({"project": 1, "state": "open", "after": null, "limit": 2}),
    )
    .expect("a page");
    assert_eq!(saved(), before);
}
