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
//! - `a_viewer_of_one_of_several_kinds_reads_the_pages_its_kind_may`: the same, of the
//!   fixture `principal_tasks`, whose viewers are users and licenses (docs/adr/0194,
//!   A2), over tuples that name those, a kind the view has no viewer of, and everyone.
//! - `a_principal_is_the_viewer_of_its_kind_and_its_subject`: which viewer that is.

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
use crate::view_modules::principal_tasks::{PrincipalTasks, PrincipalTasksViewer};
use crate::view_modules::task::TaskPayload;
use crate::view_modules::task_due_after::TaskDueAfterPayload;
use crate::view_modules::task_due_page::TaskDuePagePayload;

/// People, two of whom differ in what follows a shared beginning and one of whom is
/// named by no letter of ASCII, in the order of their bytes.
const PEOPLE: [&str; 4] = ["ann", "anna", "bob", "\u{c548}\u{b098}"];
const TITLES: [&str; 3] = ["", "ann", "plan"];

/// A task: its title and when it is due.
type Task = (&'static str, u32);
/// `title:<title>#reader@<kind>:<subject>`.
type Grant = (&'static str, &'static str, &'static str);
/// One who reads: a kind and an identity.
type Who = (&'static str, &'static str);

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

fn grant_payload(&(title, kind, subject): &Grant) -> NamedTuplePayload<Heap> {
    NamedTuplePayload {
        object_type: text("title"),
        object_id: text(title),
        relation: text("reader"),
        subject_type: text(kind),
        subject_id: text(subject),
        subject_relation: text(""),
    }
}

fn grant_value(&(title, kind, subject): &Grant) -> Value {
    let said = |text: &str| Value::Text(text.to_string());
    record(vec![(
        "key",
        record(vec![
            ("object_type", said("title")),
            ("object_id", said(title)),
            ("relation", said("reader")),
            ("subject_type", said(kind)),
            ("subject_id", said(subject)),
            ("subject_relation", said("")),
        ]),
    )])
}

/// The circuit of a view of tasks and grants, as a test drives it.
trait Tasks {
    fn viewer(viewer: &Who) -> Atom;
    /// The viewer as the reference evaluator is given it.
    fn viewer_value(viewer: &Who) -> Value;
    fn keep(&mut self, viewer: Atom);
    fn release(&mut self, viewer: &Atom);
    fn grant(&mut self, grant: &Grant, held: bool);
    fn task(&mut self, key: u64, old: Option<&Task>, new: Option<&Task>);
    fn page(
        &self,
        viewer: &Atom,
        after: Option<&TaskDueAfterPayload>,
        limit: u32,
    ) -> TaskDuePagePayload<Heap>;
}

macro_rules! tasks {
    ($circuit:ty, $atom:expr, $value:expr) => {
        impl Tasks for $circuit {
            fn viewer(viewer: &Who) -> Atom {
                $atom(viewer)
            }

            fn viewer_value(viewer: &Who) -> Value {
                $value(viewer)
            }

            fn keep(&mut self, viewer: Atom) {
                <$circuit>::keep(self, viewer);
            }

            fn release(&mut self, viewer: &Atom) {
                <$circuit>::release(self, viewer);
            }

            fn grant(&mut self, grant: &Grant, held: bool) {
                self.access_tuples(&grant_payload(grant), !held, held);
            }

            fn task(&mut self, key: u64, old: Option<&Task>, new: Option<&Task>) {
                self.tasks(
                    &key,
                    old.map(task_payload).as_ref(),
                    new.map(task_payload).as_ref(),
                );
            }

            fn page(
                &self,
                viewer: &Atom,
                after: Option<&TaskDueAfterPayload>,
                limit: u32,
            ) -> TaskDuePagePayload<Heap> {
                <$circuit>::page(self, viewer, after, limit, &mut ViewWork::default())
            }
        }
    };
}

tasks!(
    NamedTasks,
    |(_, person): &Who| NamedTasks::viewer_atom(person),
    |(_, person): &Who| Value::Text(person.to_string())
);
tasks!(
    PrincipalTasks,
    |(kind, id): &Who| PrincipalTasks::viewer_atom(
        &PrincipalTasksViewer::of(kind, id).expect("a kind of the view")
    ),
    |(kind, id): &Who| record(vec![
        ("kind", Value::Text(kind.to_string())),
        ("id", Value::Text(id.to_string())),
    ])
);

/// Random tasks, and grants to one of `subjects`, put and taken as `viewers` are kept
/// and let go: every page of `circuit` is the reference evaluator's of the fixture
/// `name`.
fn every_page_is_the_references<C: Tasks>(
    mut circuit: C,
    name: &str,
    viewers: &[Who],
    subjects: &[Who],
) {
    let plan = reference_plan(name);
    let mut draw = Draw(0x0194_A2A2_0000_0001);
    let mut tasks = BTreeMap::<u64, Task>::new();
    let mut grants = BTreeSet::<Grant>::new();
    let mut kept = BTreeSet::<Who>::new();
    let mut read_rows = 0;
    for step in 0..400 {
        match draw.below(8) {
            0 | 1 => {
                let who = *draw.pick(viewers);
                let viewer = C::viewer(&who);
                if kept.remove(&who) {
                    circuit.release(&viewer);
                } else {
                    kept.insert(who);
                    circuit.keep(viewer);
                }
            }
            2..=4 => {
                let (kind, subject) = *draw.pick(subjects);
                let grant = (*draw.pick(&TITLES), kind, subject);
                let held = !grants.remove(&grant);
                if held {
                    grants.insert(grant);
                }
                circuit.grant(&grant, held);
            }
            _ => {
                let key = draw.below(20);
                let new = (draw.below(4) != 0).then(|| (*draw.pick(&TITLES), draw.below(5) as u32));
                let old = match new {
                    Some(task) => tasks.insert(key, task),
                    None => tasks.remove(&key),
                };
                circuit.task(key, old.as_ref(), new.as_ref());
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
        input.viewers = kept.iter().map(C::viewer_value).collect();
        let after = (draw.below(2) == 0).then(|| (draw.below(5) as u32, draw.below(20)));
        let limit = *draw.pick(&[1u32, 2, 100]);
        let asked = PageRead {
            limit: u64::from(limit),
            after: after.map(place),
            ..PageRead::default()
        };
        let pages = evaluate_page(&plan, &input, &asked).expect("the reference answers");
        assert_eq!(pages.len(), kept.len(), "one page per viewer kept");
        for (who, page) in kept.iter().zip(&pages) {
            let answered = circuit.page(
                &C::viewer(who),
                after
                    .map(|(due, task)| TaskDueAfterPayload { due, task })
                    .as_ref(),
                limit,
            );
            read_rows += answered.rows.as_slice().len();
            assert_same(
                &page_value(&answered),
                page,
                &format!("change {step}, viewer {who:?}, after {after:?}, at most {limit}"),
            );
        }
    }
    assert!(read_rows > 200, "the viewers read rows: {read_rows}");
}

/// Red if a viewer named by a text is given another's rows, as one whose name the
/// other's begins with, or a page that is not the reference's.
#[test]
fn a_viewer_named_by_a_text_reads_the_pages_it_may() {
    let people = PEOPLE.map(|person| ("person", person));
    every_page_is_the_references(NamedTasks::new(), "named_tasks", &people, &people);
}

/// Red if two principals of one identity and two kinds are given each other's rows, if
/// a tuple of a kind the view has no viewer of shows one of them a row, if what
/// everyone may read is kept from a viewer of either kind, or if a page is not the
/// reference's.
#[test]
fn a_viewer_of_one_of_several_kinds_reads_the_pages_its_kind_may() {
    let viewers = [
        ("license", "ann"),
        ("user", "ann"),
        ("user", "anna"),
        ("license", "7"),
    ];
    let mut subjects = viewers.to_vec();
    subjects.extend([("person", "ann"), ("everyone", "")]);
    every_page_is_the_references(
        PrincipalTasks::new(),
        "principal_tasks",
        &viewers,
        &subjects,
    );
}

/// Red if a principal is another viewer than the one a host holds by its kind and its
/// identity, or one of a kind the view does not name is a viewer.
#[test]
fn a_principal_is_the_viewer_of_its_kind_and_its_subject() {
    let held = |kind, id| {
        PrincipalTasksViewer::of(kind, id).map(|viewer| PrincipalTasks::viewer_atom(&viewer))
    };
    for kind in ["user", "license"] {
        let ann = PrincipalTasks::viewer_of_subject(kind, "ann");
        assert!(ann.is_some(), "{kind}");
        assert_eq!(ann, held(kind, "ann"));
        assert_eq!(PrincipalTasks::viewer_of_subject(kind, ""), None);
        assert_eq!(
            PrincipalTasks::viewer_of_subject(kind, &"a".repeat(65)),
            None
        );
    }
    assert_ne!(held("user", "ann"), held("license", "ann"));
    assert_eq!(PrincipalTasks::viewer_of_subject("person", "ann"), None);
    assert_eq!(held("person", "ann"), None);
    assert_eq!(PrincipalTasks::VIEWER_KINDS.0, ["license", "user"]);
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
