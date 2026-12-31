// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A machine whose deployment lists a view with a viewer `readable:` answers each person the page of
//! the rows that person may read (docs/adr/0194, D7): who asks is what its host was told, never what
//! the request says, and the machine holds the viewer from its first read until `read_hold_ms` past
//! its last. A host reaches the three steps by the functions of every machine
//! (`PersistentPolicy::hold_reader`, `let_readers_go`, `answer_read`), so what it does with them is
//! told apart from them (crate `sce-rust-mesh`, `pool::tests::reading_pages`).
//!
//! The machine is the module `readable_by_person` of the tree `rust-integration`, generated for
//! `sce-build/tests/fixtures/readable_by_person/deploy.yaml`, which keeps two persons a second each.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{PersistentPolicy, ReadRefused, Reader, StateRefusal};
use sce_rust_runtime::Engine;
use sce_rust_tests::integration::readable_by_person::seen_tasks_sm::SeenTasksPolicy as Policy;
use serde_json::{json, Value};

const LIST: &str = "service.request.list.mine";

fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(Policy::new_in_place(slot))
}

fn told(engine: &mut Engine<Policy>, event: &str, data: &Value) {
    engine.raise_external_by_name(event, &data.to_string());
    engine.step();
}

/// The machine started, with three tasks of the project plan, which alice reads, and one of the
/// project bill, which bob reads.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    for (key, project, due) in [
        (10, "plan", 50),
        (11, "plan", 20),
        (12, "plan", 30),
        (20, "bill", 25),
    ] {
        let task = json!({"key": key, "project": project, "due": due, "title": format!("t{key}")});
        told(&mut engine, "mine.task_put", &task);
    }
    for (project, person) in [("plan", "alice"), ("bill", "bob")] {
        let grant = json!({"project": project, "person": person});
        told(&mut engine, "mine.granted", &grant);
    }
    engine
}

fn person(subject: &str) -> Reader<'_> {
    Reader {
        person: Some(subject),
        instance: Some("a1"),
        ..Reader::default()
    }
}

/// The page `engine` answers `reader` at `now_ms` for the request `data`, held first as a host
/// does.
fn ask(
    engine: &mut Engine<Policy>,
    reader: &Reader<'_>,
    data: &Value,
    now_ms: u64,
) -> Result<Value, ReadRefused> {
    Policy::hold_reader(engine, LIST, reader, now_ms)?;
    Policy::answer_read(engine, LIST, reader, &data.to_string())
        .expect("the deployment lists the view under the request")
        .map(|page| serde_json::from_str(&page).expect("a page is JSON"))
}

fn first() -> Value {
    json!({"after": null, "limit": 2})
}

/// The keys of the rows of `page`.
fn keys(page: &Value) -> Vec<&str> {
    let rows = page["rows"].as_array().expect("rows");
    rows.iter()
        .map(|row| row["task"].as_str().expect("the digits of a key"))
        .collect()
}

/// Each person is answered the rows that person may read and no other, walks them by the key each
/// page ends with, and sees at the next read what changed since. Red if a page is another person's,
/// or is one the first read kept.
#[test]
fn each_person_walks_the_rows_that_person_may_read() {
    let mut engine = started();
    let page = ask(&mut engine, &person("alice"), &first(), 0).expect("a page");
    assert_eq!(
        page,
        json!({
            "rows": [
                {"task": "11", "due": 20, "title": "t11"},
                {"task": "12", "due": 30, "title": "t12"},
            ],
            "total": 3,
            "next": {"due": 30, "task": "12"},
        })
    );
    let rest = json!({"after": page["next"], "limit": 2});
    let page = ask(&mut engine, &person("alice"), &rest, 1).expect("a page");
    assert_eq!((keys(&page), &page["next"]), (vec!["10"], &Value::Null));
    let page = ask(&mut engine, &person("bob"), &first(), 2).expect("a page");
    assert_eq!((keys(&page), &page["total"]), (vec!["20"], &json!(1)));

    told(
        &mut engine,
        "mine.granted",
        &json!({"project": "plan", "person": "bob"}),
    );
    let page = ask(&mut engine, &person("bob"), &first(), 3).expect("a page");
    assert_eq!((keys(&page), &page["total"]), (vec!["11", "20"], &json!(4)));
}

/// One the host was told of no person for, one whose subject is no identity of the view's viewers,
/// and one the machine does not hold are each no viewer, and a person who may read nothing is one,
/// of an empty page. Red if any reads as another, or if the read holds one by itself.
#[test]
fn nobody_is_answered_as_another() {
    let mut engine = started();
    let nobody = Reader {
        person: None,
        instance: Some("alice"),
        ..Reader::default()
    };
    for reader in [nobody, person("a subject past eight bytes")] {
        assert_eq!(
            ask(&mut engine, &reader, &first(), 0),
            Err(ReadRefused::NoViewer)
        );
    }
    assert_eq!(
        Policy::answer_read(&engine, LIST, &person("alice"), &first().to_string()),
        Some(Err(ReadRefused::NoViewer)),
        "no read holds her"
    );
    let page = ask(&mut engine, &person("carol"), &first(), 0).expect("a page");
    assert_eq!(page, json!({"rows": [], "total": 0, "next": null}));
}

/// Two persons are held at once, a third is refused and neither let go of for it; each is held for a
/// second past its own last read, and once one's is over the third takes its place. Red if a read
/// puts another out, if a second read holds twice, or if one is held past its time.
#[test]
fn a_person_is_held_for_a_second_past_the_last_read() {
    let mut engine = started();
    assert_eq!(Policy::let_readers_go(&mut engine, 0), None);
    let mut read = |person_: &str, now| ask(&mut engine, &person(person_), &first(), now).map(drop);
    let full = Err(ReadRefused::ViewersFull { max_viewers: 2 });
    assert_eq!(read("alice", 0), Ok(()));
    assert_eq!(read("bob", 100), Ok(()));
    assert_eq!(read("carol", 200), full);
    assert_eq!(read("alice", 600), Ok(()), "held still");
    assert_eq!(read("carol", 1_099), full);
    assert_eq!(read("carol", 1_100), Ok(()), "bob's second is over");
    assert_eq!(read("bob", 1_101), full);

    assert_eq!(Policy::let_readers_go(&mut engine, 1_599), Some(1_600));
    assert_eq!(Policy::let_readers_go(&mut engine, 1_600), Some(2_100));
    assert_eq!(Policy::let_readers_go(&mut engine, 2_100), None);
}

/// A viewer held is derived from what the machine holds and is no part of it: what it saves is the
/// same before and after a read. Red if a hold is saved.
#[test]
fn a_viewer_held_is_not_saved() {
    let mut engine = started();
    let saved = |engine: &Engine<Policy>| Policy::save_at(engine, 0).expect("saves").to_json();
    let before = saved(&engine);
    ask(&mut engine, &person("alice"), &first(), 0).expect("a page");
    assert_eq!(saved(&engine), before);
}
