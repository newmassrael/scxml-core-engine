// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Rows every viewer may read, by a relation tuple whose subject is everyone
//! (docs/adr/0194, the amendment of 2026-12-27, A3), in the Rust lane: the fixtures
//! `open_tasks`, a page of a join of two tables each of which may be open to
//! everyone, and `open_counts`, a group of the rows of one viewer, over the
//! relations of `open_access`, each held to the reference evaluator.
//!
//! - `what_everyone_may_read_each_viewer_reads_and_counts_once`: random tasks,
//!   projects and tuples, those of everyone among those of a person, a group and
//!   a parent, put and taken as viewers are kept and let go; after every change
//!   each viewer's page and counts are the reference's for it.
//! - `a_walk_goes_on_across_a_project_that_opens_and_closes`: a row that is
//!   everyone's in one read and the viewer's own in the next is read once.
//! - `a_viewer_that_comes_to_what_everyone_may_read_costs_nothing`: those rows are
//!   kept once, whoever is kept.
//! - `a_value_a_viewer_may_not_name_is_as_one_nothing_is_of`: a parameter that states
//!   who may name a value of it (A4), read with every value, by random changes of
//!   who may, against the reference.
//! - `a_value_a_viewer_may_not_name_costs_what_one_nothing_is_of_costs`: the work of a
//!   read does not tell the two apart.
#![cfg(feature = "alloc")]

mod view_modules {
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task {
        include!(concat!(env!("OUT_DIR"), "/view/task.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod project {
        include!(concat!(env!("OUT_DIR"), "/view/project.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_due {
        include!(concat!(env!("OUT_DIR"), "/view/task_due.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_due_after {
        include!(concat!(env!("OUT_DIR"), "/view/task_due_after.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_due_page {
        include!(concat!(env!("OUT_DIR"), "/view/task_due_page.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod tuple {
        include!(concat!(env!("OUT_DIR"), "/view/tuple.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod open_count {
        include!(concat!(env!("OUT_DIR"), "/view/open_count.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod open_access {
        include!(concat!(env!("OUT_DIR"), "/view/open_access.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod open_tasks {
        include!(concat!(env!("OUT_DIR"), "/view/open_tasks.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod open_counts {
        include!(concat!(env!("OUT_DIR"), "/view/open_counts.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod seats {
        include!(concat!(env!("OUT_DIR"), "/view/seats.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod seated_tasks {
        include!(concat!(env!("OUT_DIR"), "/view/seated_tasks.rs"));
    }
}

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_forge_runtime::view_maintenance::ViewWork;
use sce_portable_bytes::{Heap, SceString};
use sce_view_reference::{evaluate, evaluate_page, Input, PageRead, Plan, Value};

use view_modules::open_counts::{OpenCounts, OpenCountsValue};
use view_modules::open_tasks::{OpenTasks, OpenTasksParams};
use view_modules::project::ProjectPayload;
use view_modules::seated_tasks::{SeatedTasks, SeatedTasksParams};
use view_modules::task::TaskPayload;
use view_modules::task_due_after::TaskDueAfterPayload;
use view_modules::task_due_page::TaskDuePagePayload;
use view_modules::tuple::TuplePayload;

/// The seeds the random changes are drawn from, recorded so that a failure is the
/// same failure when it is run again.
const SEEDS: [u64; 3] = [
    0x0194_A3A3_0000_0001,
    0x0194_A3A3_0000_0002,
    0x0194_A3A3_0000_0003,
];

/// A splitmix64 sequence (Steele, Lea and Flood 2014).
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

/// The fixture view `name`, planned as the build plans it and lowered into the
/// reference evaluator's form.
fn reference_plan(name: &str) -> Plan {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/view")
        .join(format!("{name}.scxml"));
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name,
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} reads: {e:?}"))
        .expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    let plan = view::plan(&parsed, dir, &document)
        .unwrap_or_else(|e| panic!("{name} is planned: {e:?}"))
        .expect("a view has a plan");
    view::reference::plan(&plan).unwrap_or_else(|e| panic!("{name} is lowered: {e}"))
}

fn text<const N: usize>(value: &str) -> SceString<N, Heap> {
    SceString::from_text(value).expect("a text within its bound")
}

fn int(value: impl Into<i128>) -> Value {
    Value::Int(value.into())
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Record(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

/// A task: the project it is of and when it is due.
type Task = (u64, u32);

fn task_payload(&(project, due): &Task) -> TaskPayload<Heap> {
    TaskPayload {
        project,
        assignee: 0,
        open: true,
        due,
        title: text(""),
        points: 1,
        hours: 1.0,
        relations_at: 0,
    }
}

fn task_value(&(project, due): &Task) -> Value {
    record(vec![
        ("project", int(project)),
        ("assignee", int(0u64)),
        ("open", Value::Bool(true)),
        ("due", int(due)),
        ("title", Value::Text(String::new())),
        ("points", int(1u32)),
        ("hours", Value::f32(1.0)),
        ("relations_at", int(0u64)),
    ])
}

fn project_payload(title: &str) -> ProjectPayload<Heap> {
    ProjectPayload {
        title: text(title),
        relations_at: 0,
    }
}

/// A relation tuple: `object#relation@subject`, of a set where `set` is not empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Grant {
    object: (&'static str, u64),
    relation: &'static str,
    subject: (&'static str, u64),
    set: &'static str,
}

impl Grant {
    fn payload(&self) -> TuplePayload<Heap> {
        TuplePayload {
            object_type: text(self.object.0),
            object_id: self.object.1,
            relation: text(self.relation),
            subject_type: text(self.subject.0),
            subject_id: self.subject.1,
            subject_relation: text(self.set),
        }
    }

    fn value(&self) -> Value {
        let said = |text: &str| Value::Text(text.to_string());
        record(vec![(
            "key",
            record(vec![
                ("object_type", said(self.object.0)),
                ("object_id", int(self.object.1)),
                ("relation", said(self.relation)),
                ("subject_type", said(self.subject.0)),
                ("subject_id", int(self.subject.1)),
                ("subject_relation", said(self.set)),
            ]),
        )])
    }
}

/// `project#relation@everyone`.
fn open(project: u64, relation: &'static str) -> Grant {
    Grant {
        object: ("project", project),
        relation,
        subject: ("everyone", 0),
        set: "",
    }
}

/// `project#relation@person`.
fn own(project: u64, relation: &'static str, person: u64) -> Grant {
    Grant {
        object: ("project", project),
        relation,
        subject: ("person", person),
        set: "",
    }
}

const PEOPLE: [u64; 4] = [1, 2, 3, 4];
const PROJECTS: u64 = 4;
const GROUPS: u64 = 2;

/// A tuple of every kind `open_access` reads, one of everyone in three, and some
/// that say everyone where no term admits it or by an identity that is not the
/// blank one, which derive nothing.
fn random_grant(draw: &mut Draw) -> Grant {
    let project = draw.below(PROJECTS);
    let person = *draw.pick(&PEOPLE);
    let group = 10 + draw.below(GROUPS);
    match draw.below(12) {
        0..=2 => open(project, "viewer"),
        3 => open(project, "lister"),
        4 => own(project, "viewer", person),
        5 => own(project, "lister", person),
        6 => own(project, "owner", person),
        7 => Grant {
            object: ("project", project),
            relation: "parent",
            subject: ("project", draw.below(PROJECTS)),
            set: "",
        },
        8 => Grant {
            object: ("project", project),
            relation: "viewer",
            subject: ("group", group),
            set: "member",
        },
        9 => Grant {
            object: ("group", group),
            relation: "member",
            subject: ("person", person),
            set: "",
        },
        10 => open(project, "owner"),
        _ => Grant {
            subject: ("everyone", 5),
            ..open(project, "viewer")
        },
    }
}

/// The two circuits, and what they were given as the test holds it.
struct Board {
    tasks_of: OpenTasks,
    counts_of: OpenCounts,
    tasks: BTreeMap<u64, Task>,
    projects: BTreeMap<u64, String>,
    grants: BTreeSet<Grant>,
    kept: BTreeSet<u64>,
}

impl Board {
    fn new() -> Self {
        Self {
            tasks_of: OpenTasks::new(),
            counts_of: OpenCounts::new(),
            tasks: BTreeMap::new(),
            projects: BTreeMap::new(),
            grants: BTreeSet::new(),
            kept: BTreeSet::new(),
        }
    }

    fn task(&mut self, key: u64, task: Option<Task>) {
        let old = self.tasks.get(&key).map(task_payload);
        let new = task.as_ref().map(task_payload);
        self.tasks_of.tasks(&key, old.as_ref(), new.as_ref());
        self.counts_of.tasks(&key, old.as_ref(), new.as_ref());
        match task {
            Some(task) => self.tasks.insert(key, task),
            None => self.tasks.remove(&key),
        };
    }

    fn project(&mut self, key: u64, title: Option<String>) {
        let old = self.projects.get(&key).map(|title| project_payload(title));
        let new = title.as_deref().map(project_payload);
        self.tasks_of.projects(&key, old.as_ref(), new.as_ref());
        match title {
            Some(title) => self.projects.insert(key, title),
            None => self.projects.remove(&key),
        };
    }

    /// Put the tuple `grant`, or take it where `!held`.
    fn grant(&mut self, grant: Grant, held: bool) {
        let was = self.grants.contains(&grant);
        let tuple = grant.payload();
        self.tasks_of.access_tuples(&tuple, was, held);
        self.counts_of.access_tuples(&tuple, was, held);
        if held {
            self.grants.insert(grant);
        } else {
            self.grants.remove(&grant);
        }
    }

    fn keep(&mut self, person: u64, kept: bool) {
        let (tasks, counts) = (
            OpenTasks::viewer_atom(&person),
            OpenCounts::viewer_atom(&person),
        );
        if kept {
            self.tasks_of.keep(tasks);
            self.counts_of.keep(counts);
            self.kept.insert(person);
        } else {
            self.tasks_of.release(&tasks);
            self.counts_of.release(&counts);
            self.kept.remove(&person);
        }
    }

    fn input(&self) -> Input {
        let mut input = Input::default();
        let row = |key: u64, row: Value| record(vec![("key", int(key)), ("row", row)]);
        input.tables.insert(
            "tasks".to_string(),
            self.tasks
                .iter()
                .map(|(key, task)| row(*key, task_value(task)))
                .collect(),
        );
        input.tables.insert(
            "projects".to_string(),
            self.projects
                .iter()
                .map(|(key, title)| {
                    row(
                        *key,
                        record(vec![
                            ("title", Value::Text(title.clone())),
                            ("relations_at", int(0u64)),
                        ]),
                    )
                })
                .collect(),
        );
        input.tables.insert(
            "Access.tuples".to_string(),
            self.grants.iter().map(Grant::value).collect(),
        );
        input.viewers = self.kept.iter().map(|person| int(*person)).collect();
        input
    }

    fn page(&self, person: u64, read: &Read) -> TaskDuePagePayload<Heap> {
        self.tasks_of.page(
            &OpenTasks::viewer_atom(&person),
            &OpenTasksParams {
                project: read.project,
            },
            read.after
                .map(|(due, task)| TaskDueAfterPayload { due, task })
                .as_ref(),
            read.limit,
            &mut ViewWork::default(),
        )
    }

    fn counts(&self, person: u64) -> Value {
        let value: OpenCountsValue<Heap> = self.counts_of.value(&OpenCounts::viewer_atom(&person));
        record(vec![
            (
                "rows",
                Value::List(
                    value
                        .rows
                        .as_slice()
                        .iter()
                        .map(|row| {
                            record(vec![
                                ("project", int(row.project)),
                                ("tasks", int(row.tasks)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("total", int(value.total)),
        ])
    }
}

/// One read of `open_tasks`.
#[derive(Debug, Clone, Copy)]
struct Read {
    project: u64,
    after: Option<(u32, u64)>,
    limit: u32,
}

impl Read {
    fn asked(&self) -> PageRead {
        let mut asked = PageRead {
            limit: u64::from(self.limit),
            ..PageRead::default()
        };
        asked
            .values
            .insert("project".to_string(), int(self.project));
        asked.after = self.after.map(place);
        asked
    }
}

/// A place in the order of `open_tasks`.
fn place((due, task): (u32, u64)) -> Value {
    record(vec![("due", int(due)), ("task", int(task))])
}

fn page_value(page: &TaskDuePagePayload<Heap>) -> Value {
    record(vec![
        (
            "rows",
            Value::List(
                page.rows
                    .as_slice()
                    .iter()
                    .map(|row| {
                        record(vec![
                            ("task", int(row.task)),
                            ("title", Value::Text(row.title.as_str().to_string())),
                            ("due", int(row.due)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("total", int(page.total)),
        (
            "next",
            page.next
                .as_ref()
                .map_or(Value::Absent, |next| place((next.due, next.task))),
        ),
    ])
}

/// What is kept has the bytes of what the reference answers.
fn assert_same(kept: &Value, reference: &Value, when: &str) {
    assert_eq!(
        kept.cbor(),
        reference.cbor(),
        "{when}: what is kept\n{kept:?}\nis not the reference's\n{reference:?}"
    );
}

/// Red if a viewer kept is not given what everyone may read, or loses it with a tuple
/// of its own; if a row that is both is counted twice; or if a tuple that says
/// everyone where no term admits it is read.
#[test]
fn what_everyone_may_read_each_viewer_reads_and_counts_once() {
    const CHANGES: usize = 240;
    let tasks_plan = reference_plan("open_tasks");
    let counts_plan = reference_plan("open_counts");
    // Reads in which some row stood by a tuple of everyone and by one of the viewer.
    let mut both = 0;
    let mut read_rows = 0;
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut board = Board::new();
        for key in 0..PROJECTS {
            board.project(key, Some(format!("project {key}")));
        }
        for step in 0..CHANGES {
            let what = match draw.below(10) {
                0 | 1 => {
                    let person = *draw.pick(&PEOPLE);
                    let kept = !board.kept.contains(&person);
                    board.keep(person, kept);
                    format!("viewer {person} kept: {kept}")
                }
                2..=5 => {
                    let grant = random_grant(&mut draw);
                    let held = !board.grants.contains(&grant);
                    let what = format!("{grant:?} put: {held}");
                    board.grant(grant, held);
                    what
                }
                6 => {
                    let key = draw.below(PROJECTS);
                    let title = (draw.below(3) != 0).then(|| format!("title {step}"));
                    board.project(key, title);
                    format!("project {key}")
                }
                _ => {
                    let key = draw.below(30);
                    let task =
                        (draw.below(4) != 0).then(|| (draw.below(PROJECTS), draw.below(5) as u32));
                    board.task(key, task);
                    format!("task {key}")
                }
            };
            let read = Read {
                project: draw.below(PROJECTS),
                after: (draw.below(2) == 0).then(|| (draw.below(5) as u32, draw.below(30))),
                limit: *draw.pick(&[1, 2, 100]),
            };
            let input = board.input();
            let pages =
                evaluate_page(&tasks_plan, &input, &read.asked()).expect("the reference answers");
            let counts = evaluate(&counts_plan, &input).expect("the reference answers");
            assert_eq!(pages.len(), board.kept.len(), "one page per viewer kept");
            for ((person, page), counts) in board.kept.iter().zip(&pages).zip(&counts) {
                let when = format!("seed {seed:#x}, change {step}: {what}, viewer {person}");
                let kept = board.page(*person, &read);
                read_rows += kept.rows.as_slice().len();
                let of_both = board.grants.contains(&open(read.project, "viewer"))
                    && board.grants.contains(&own(read.project, "viewer", *person));
                both += usize::from(of_both && kept.total > 0);
                assert_same(&page_value(&kept), page, &format!("{when}, {read:?}"));
                assert_same(&board.counts(*person), counts, &when);
            }
            // A viewer that is not kept is told of nothing, not even what everyone
            // may read.
            for person in PEOPLE.iter().filter(|p| !board.kept.contains(p)) {
                let page = board.page(*person, &read);
                assert_eq!((page.rows.as_slice().len(), page.total), (0, 0), "{what}");
            }
        }
    }
    assert!(read_rows > 200, "the viewers read rows: {read_rows}");
    assert!(both > 5, "some rows are everyone's and a viewer's: {both}");
}

/// A viewer walks the tasks of a project two at a time, and the project is opened to
/// everyone, and closed again, between the reads: the walk reads each task once and
/// every total is the six there are.
///
/// Red if a page of one part of the rows stops, or starts over, where the other has
/// rows left.
#[test]
fn a_walk_goes_on_across_a_project_that_opens_and_closes() {
    let mut board = Board::new();
    board.project(1, Some("one".to_string()));
    board.grant(own(1, "viewer", 7), true);
    board.grant(own(1, "lister", 7), true);
    board.keep(7, true);
    board.keep(8, true);
    for key in 0..6 {
        board.task(key, Some((1, (key % 3) as u32)));
    }
    let mut read = Read {
        project: 1,
        after: None,
        limit: 2,
    };
    let mut walked = Vec::new();
    for opened in [true, false, true] {
        let page = board.page(7, &read);
        assert_eq!(page.total, 6);
        walked.extend(page.rows.as_slice().iter().map(|row| row.task));
        read.after = page.next.as_ref().map(|next| (next.due, next.task));
        // Person 8, no tuple of whom names the project, reads it while it is open.
        board.grant(open(1, "viewer"), opened);
        assert_eq!(
            board
                .page(
                    8,
                    &Read {
                        after: None,
                        ..read
                    }
                )
                .total,
            if opened { 6 } else { 0 }
        );
    }
    assert_eq!(walked, [0, 3, 1, 4, 2, 5]);
    assert_eq!(read.after, None, "the walk is over");
}

/// What everyone may read is kept once: a viewer no tuple names comes to a list of
/// ten and of a thousand tasks everyone may read, and nothing is read, written or
/// given for it; its page is of all of them at the cost of the page.
///
/// Red if the rows of everyone are copied to a viewer that is kept.
#[test]
fn a_viewer_that_comes_to_what_everyone_may_read_costs_nothing() {
    let cost = |tasks: u64| {
        let mut circuit = OpenTasks::new();
        circuit.projects(&1, None, Some(&project_payload("one")));
        circuit.access_tuples(&open(1, "viewer").payload(), false, true);
        for key in 0..tasks {
            circuit.tasks(&key, None, Some(&task_payload(&(1, key as u32))));
        }
        let before = circuit.work();
        let viewer = OpenTasks::viewer_atom(&9);
        assert!(circuit.keep(viewer.clone()).is_empty());
        assert_eq!(circuit.work().since(before), ViewWork::default());
        let mut work = ViewWork::default();
        let page: TaskDuePagePayload<Heap> =
            circuit.page(&viewer, &OpenTasksParams { project: 1 }, None, 4, &mut work);
        assert_eq!(u64::from(page.total), tasks);
        assert_eq!(page.rows.as_slice().len(), 4);
        work
    };
    assert_eq!(cost(10), cost(1000));
}

/// `project#seat@…`, of a person or, where `person` is none, of everyone.
fn seat(project: u64, person: Option<u64>) -> Grant {
    match person {
        Some(person) => own(project, "seat", person),
        None => open(project, "seat"),
    }
}

fn seated_page(
    circuit: &SeatedTasks,
    person: u64,
    read: &Read,
    work: &mut ViewWork,
) -> TaskDuePagePayload<Heap> {
    circuit.page(
        &SeatedTasks::viewer_atom(&person),
        &SeatedTasksParams {
            project: read.project,
        },
        read.after
            .map(|(due, task)| TaskDueAfterPayload { due, task })
            .as_ref(),
        read.limit,
        work,
    )
}

/// Every person reads every project's tasks while the seats and what each may view
/// come and go, and each page is the reference's.
///
/// Red if a page of a project the person has no seat at shows a row, a count or a
/// place to read on from; or if a seat everyone has is not a person's.
#[test]
fn a_value_a_viewer_may_not_name_is_as_one_nothing_is_of() {
    const CHANGES: usize = 200;
    let plan = reference_plan("seated_tasks");
    // Reads of rows the person may view of a project it has no seat at.
    let mut withheld = 0;
    let mut read_rows = 0;
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut circuit = SeatedTasks::new();
        let mut board = Board::new();
        let mut seats: BTreeSet<Grant> = BTreeSet::new();
        for person in PEOPLE {
            circuit.keep(SeatedTasks::viewer_atom(&person));
            board.keep(person, true);
        }
        for step in 0..CHANGES {
            match draw.below(4) {
                0 => {
                    let person = (draw.below(4) != 0).then(|| *draw.pick(&PEOPLE));
                    let seat = seat(draw.below(PROJECTS), person);
                    let held = !seats.contains(&seat);
                    circuit.seats_tuples(&seat.payload(), !held, held);
                    if held {
                        seats.insert(seat);
                    } else {
                        seats.remove(&seat);
                    }
                }
                1 => {
                    let grant = random_grant(&mut draw);
                    let held = !board.grants.contains(&grant);
                    circuit.access_tuples(&grant.payload(), !held, held);
                    board.grant(grant, held);
                }
                _ => {
                    let key = draw.below(30);
                    let task = (draw.below(PROJECTS), draw.below(5) as u32);
                    let old = board.tasks.get(&key).map(task_payload);
                    circuit.tasks(&key, old.as_ref(), Some(&task_payload(&task)));
                    board.task(key, Some(task));
                }
            }
            let mut input = board.input();
            input.tables.insert(
                "Seats.tuples".to_string(),
                seats.iter().map(Grant::value).collect(),
            );
            let read = Read {
                project: draw.below(PROJECTS),
                after: (draw.below(2) == 0).then(|| (draw.below(5) as u32, draw.below(30))),
                limit: *draw.pick(&[1, 2, 100]),
            };
            let pages = evaluate_page(&plan, &input, &read.asked()).expect("the reference answers");
            for (person, page) in PEOPLE.iter().zip(&pages) {
                let kept = seated_page(&circuit, *person, &read, &mut ViewWork::default());
                assert_same(
                    &page_value(&kept),
                    page,
                    &format!("seed {seed:#x}, change {step}, viewer {person}, {read:?}"),
                );
                read_rows += kept.rows.as_slice().len();
                let seated = [Some(*person), None]
                    .into_iter()
                    .any(|who| seats.contains(&seat(read.project, who)));
                let views = board.grants.contains(&open(read.project, "viewer"))
                    && board.tasks.values().any(|task| task.0 == read.project);
                if !seated && views {
                    assert_eq!((kept.rows.as_slice().len(), kept.total), (0, 0));
                    withheld += 1;
                }
            }
        }
    }
    assert!(read_rows > 200, "the viewers read rows: {read_rows}");
    assert!(withheld > 50, "some rows are withheld: {withheld}");
}

/// A person with no seat at a project of a hundred tasks everyone may view reads it, and
/// a project that is not there, at one cost and with one answer, read from the start
/// and after a place alike.
///
/// Red if the read stops at the relation, or reads the rows it does not show.
#[test]
fn a_value_a_viewer_may_not_name_costs_what_one_nothing_is_of_costs() {
    let mut circuit = SeatedTasks::new();
    circuit.keep(SeatedTasks::viewer_atom(&9));
    circuit.access_tuples(&open(1, "viewer").payload(), false, true);
    for key in 0..100 {
        circuit.tasks(&key, None, Some(&task_payload(&(1, key as u32))));
    }
    for after in [None, Some((50, 50))] {
        let answer = |project: u64| {
            let mut work = ViewWork::default();
            let read = Read {
                project,
                after,
                limit: 4,
            };
            let page = seated_page(&circuit, 9, &read, &mut work);
            (page_value(&page).cbor(), work)
        };
        let withheld = answer(1);
        assert_eq!(withheld, answer(2), "read after {after:?}");
        assert!(withheld.1.read > 0, "the descents are counted");
    }
    circuit.seats_tuples(&seat(1, Some(9)).payload(), false, true);
    let read = Read {
        project: 1,
        after: None,
        limit: 4,
    };
    let page = seated_page(&circuit, 9, &read, &mut ViewWork::default());
    assert_eq!((page.rows.as_slice().len(), page.total), (4, 100));
}
