// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A machine whose view has viewers of several kinds answers each the page of the rows that a
//! principal of its kind and its subject may read (docs/adr/0194, the amendment of 2026-12-27, A2):
//! the user 7 is one viewer and the license 7 another. A host says which kind one is of by the
//! issuer that proved it (crate `sce-rust-mesh`, `pool::tests::reading_pages`), so here it is told.
//!
//! The machine is the module `readable_by_kind` of the tree `rust-integration`, generated for
//! `sce-build/tests/fixtures/readable_by_person/kind_deploy.yaml`, which keeps two viewers.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{
    PersistentPolicy, ReadPrincipal, ReadRefused, Reader, StateRefusal,
};
use sce_rust_runtime::Engine;
use sce_rust_tests::integration::readable_by_kind::kind_tasks_sm::KindTasksPolicy as Policy;
use serde_json::{json, Value};

const LIST: &str = "service.request.list.mine";

fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(Policy::new_in_place(slot))
}

fn told(engine: &mut Engine<Policy>, event: &str, data: &Value) {
    engine.raise_external_by_name(event, &data.to_string());
    engine.step();
}

/// The machine started, with one task of each of three projects: the user 7 reads plan, the license
/// 7 reads bill, and both read news.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    for (key, project) in [(1, "plan"), (2, "bill"), (3, "news")] {
        let task = json!({"key": key, "project": project, "due": key, "title": project});
        told(&mut engine, "mine.task_put", &task);
    }
    for (project, kind) in [
        ("plan", "user"),
        ("bill", "license"),
        ("news", "user"),
        ("news", "license"),
    ] {
        let grant = json!({"project": project, "kind": kind, "subject": "7"});
        told(&mut engine, "kind.granted", &grant);
    }
    engine
}

/// The keys of the first page `reader` is answered, held first as a host does.
fn read(engine: &mut Engine<Policy>, reader: &Reader<'_>) -> Result<Vec<String>, ReadRefused> {
    Policy::hold_reader(engine, LIST, reader, 0)?;
    let first = json!({"after": null, "limit": 2}).to_string();
    let page = Policy::answer_read(engine, LIST, reader, &first)
        .expect("the deployment lists the view under the request")?;
    let page: Value = serde_json::from_str(&page).expect("a page is JSON");
    let rows = page["rows"].as_array().expect("rows");
    Ok(rows
        .iter()
        .map(|row| {
            row["task"]
                .as_str()
                .expect("the digits of a key")
                .to_string()
        })
        .collect())
}

fn principal<'a>(kind: &'a str, subject: &'a str) -> Reader<'a> {
    Reader {
        principal: Some(ReadPrincipal { kind, subject }),
        ..Reader::default()
    }
}

/// Each reads the rows of its own kind and subject, and the two are the two viewers the deployment
/// keeps, so a third is refused. Red if a viewer is told by its subject alone.
#[test]
fn one_subject_of_two_kinds_is_two_viewers() {
    let mut engine = started();
    let mut keys = |kind| read(&mut engine, &principal(kind, "7"));
    assert_eq!(keys("user"), Ok(vec!["1".to_string(), "3".to_string()]));
    assert_eq!(keys("license"), Ok(vec!["2".to_string(), "3".to_string()]));
    assert_eq!(keys("user"), Ok(vec!["1".to_string(), "3".to_string()]));
    assert_eq!(
        read(&mut engine, &principal("user", "8")),
        Err(ReadRefused::ViewersFull { max_viewers: 2 })
    );
}

/// A principal of a kind the view does not name, a subject that is no identity of a viewer, and one
/// the host was told of without a kind are each no viewer. Red if one is read as a principal of
/// another kind.
#[test]
fn who_is_of_no_kind_of_the_view_is_no_viewer() {
    let mut engine = started();
    let person = Reader {
        person: Some("7"),
        ..Reader::default()
    };
    for reader in [
        principal("product", "7"),
        principal("user", "a subject past eight bytes"),
        person,
    ] {
        assert_eq!(read(&mut engine, &reader), Err(ReadRefused::NoViewer));
    }
}
