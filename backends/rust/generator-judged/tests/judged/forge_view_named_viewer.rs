// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A viewer whose identity is a text (docs/adr/0151, D5 and D9; docs/adr/0194, D7),
//! in the Rust lane: the fixture `named_tasks`, whose relations name each person and
//! each title by a text, held to the reference evaluator.
//!
//! - `a_viewer_named_by_a_text_reads_the_pages_it_may`: random tasks and tuples, put
//!   and taken as viewers are kept and let go; every page is the reference's.
//! - `the_subject_of_a_principal_is_the_viewer_it_names`: which viewer a principal's
//!   subject is, for a text identity and for a number.

use std::collections::{BTreeMap, BTreeSet};

use sce_forge_runtime::view_maintenance::{Atom, ViewWork};
use sce_portable_bytes::Heap;
use sce_view_reference::{evaluate_page, Input, PageRead, Value};

use crate::forge_view_everyone::{
    assert_same, int, page_value, place, record, reference_plan, text, Draw,
};
use crate::view_modules::named_tasks::NamedTasks;
use crate::view_modules::named_tuple::NamedTuplePayload;
use crate::view_modules::open_tasks::OpenTasks;
use crate::view_modules::task::TaskPayload;
use crate::view_modules::task_due_after::TaskDueAfterPayload;
use crate::view_modules::task_due_page::TaskDuePagePayload;

/// People, two of whom differ in what follows a shared beginning and one of whom is
/// named by no letter of ASCII, in the order of their bytes.
const PEOPLE: [&str; 4] = ["ann", "anna", "bob", "\u{c548}\u{b098}"];
const TITLES: [&str; 3] = ["", "ann", "plan"];

/// A task: its title and when it is due.
type Task = (&'static str, u32);
/// `title:<title>#reader@person:<person>`.
type Grant = (&'static str, &'static str);

fn task_payload(&(title, due): &Task) -> TaskPayload<Heap> {
    TaskPayload {
        project: 0,
        assignee: 0,
        open: true,
        due,
        title: text(title),
        points: 1,
        hours: 1.0,
        relations_at: 0,
    }
}

fn task_value(&(title, due): &Task) -> Value {
    record(vec![
        ("project", int(0u64)),
        ("assignee", int(0u64)),
        ("open", Value::Bool(true)),
        ("due", int(due)),
        ("title", Value::Text(title.to_string())),
        ("points", int(1u32)),
        ("hours", Value::f32(1.0)),
        ("relations_at", int(0u64)),
    ])
}

fn grant_payload(&(title, person): &Grant) -> NamedTuplePayload<Heap> {
    NamedTuplePayload {
        object_type: text("title"),
        object_id: text(title),
        relation: text("reader"),
        subject_type: text("person"),
        subject_id: text(person),
        subject_relation: text(""),
    }
}

fn grant_value(&(title, person): &Grant) -> Value {
    let said = |text: &str| Value::Text(text.to_string());
    record(vec![(
        "key",
        record(vec![
            ("object_type", said("title")),
            ("object_id", said(title)),
            ("relation", said("reader")),
            ("subject_type", said("person")),
            ("subject_id", said(person)),
            ("subject_relation", said("")),
        ]),
    )])
}

/// Red if a viewer named by a text is given another's rows, as one whose name the
/// other's begins with, or a page that is not the reference's.
#[test]
fn a_viewer_named_by_a_text_reads_the_pages_it_may() {
    let plan = reference_plan("named_tasks");
    let mut draw = Draw(0x0194_A2A2_0000_0001);
    let mut circuit = NamedTasks::new();
    let mut tasks = BTreeMap::<u64, Task>::new();
    let mut grants = BTreeSet::<Grant>::new();
    let mut kept = BTreeSet::<&'static str>::new();
    let mut read_rows = 0;
    for step in 0..400 {
        match draw.below(8) {
            0 | 1 => {
                let person = *draw.pick(&PEOPLE);
                let viewer = NamedTasks::viewer_atom(person);
                if kept.remove(person) {
                    circuit.release(&viewer);
                } else {
                    kept.insert(person);
                    circuit.keep(viewer);
                }
            }
            2..=4 => {
                let grant = (*draw.pick(&TITLES), *draw.pick(&PEOPLE));
                let held = !grants.remove(&grant);
                if held {
                    grants.insert(grant);
                }
                circuit.access_tuples(&grant_payload(&grant), !held, held);
            }
            _ => {
                let key = draw.below(20);
                let new = (draw.below(4) != 0).then(|| (*draw.pick(&TITLES), draw.below(5) as u32));
                let old = match new {
                    Some(task) => tasks.insert(key, task),
                    None => tasks.remove(&key),
                };
                circuit.tasks(
                    &key,
                    old.as_ref().map(task_payload).as_ref(),
                    new.as_ref().map(task_payload).as_ref(),
                );
            }
        }
        let mut input = Input::default();
        input.tables.insert(
            "tasks".to_string(),
            tasks
                .iter()
                .map(|(key, task)| record(vec![("key", int(*key)), ("row", task_value(task))]))
                .collect(),
        );
        input.tables.insert(
            "Access.tuples".to_string(),
            grants.iter().map(grant_value).collect(),
        );
        input.viewers = kept
            .iter()
            .map(|person| Value::Text(person.to_string()))
            .collect();
        let after = (draw.below(2) == 0).then(|| (draw.below(5) as u32, draw.below(20)));
        let limit = *draw.pick(&[1u32, 2, 100]);
        let asked = PageRead {
            limit: u64::from(limit),
            after: after.map(place),
            ..PageRead::default()
        };
        let pages = evaluate_page(&plan, &input, &asked).expect("the reference answers");
        assert_eq!(pages.len(), kept.len(), "one page per viewer kept");
        for (person, page) in kept.iter().zip(&pages) {
            let answered: TaskDuePagePayload<Heap> = circuit.page(
                &NamedTasks::viewer_atom(person),
                after
                    .map(|(due, task)| TaskDueAfterPayload { due, task })
                    .as_ref(),
                limit,
                &mut ViewWork::default(),
            );
            read_rows += answered.rows.as_slice().len();
            assert_same(
                &page_value(&answered),
                page,
                &format!("change {step}, viewer {person}, after {after:?}, at most {limit}"),
            );
        }
    }
    assert!(read_rows > 200, "the viewers read rows: {read_rows}");
}

/// Red if the subject of a principal is another viewer than the one a host holds by
/// that identity, or a subject that is no identity is a viewer.
#[test]
fn the_subject_of_a_principal_is_the_viewer_it_names() {
    for person in PEOPLE {
        assert_eq!(
            NamedTasks::viewer_of_subject(person),
            Some(NamedTasks::viewer_atom(person))
        );
    }
    let longest = "a".repeat(64);
    assert_eq!(
        NamedTasks::viewer_of_subject(&longest),
        Some(Atom::text(&longest))
    );
    assert_eq!(NamedTasks::viewer_of_subject(&"a".repeat(65)), None);
    assert_eq!(
        OpenTasks::viewer_of_subject("7"),
        Some(OpenTasks::viewer_atom(&7))
    );
    assert_eq!(OpenTasks::viewer_of_subject("07"), None);
    assert_eq!(OpenTasks::viewer_of_subject("ann"), None);
}
