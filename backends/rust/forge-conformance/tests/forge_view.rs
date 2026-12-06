// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The maintained circuit of a view, held to the reference evaluator
//! (docs/adr/0151, step 5 of its order of work, D4 and D11).
//!
//! `build.rs` Step 11 generates the views with no viewer of
//! `sce-build/tests/fixtures/view/`, and the records they read and write, into
//! sibling modules; each test here changes the tables a row at a time, gives
//! each change to the circuit, and compares the value the circuit keeps with
//! the value `sce-view-reference` computes from the whole tables, byte for byte
//! in the one deterministic form of a value (D7). The changes are drawn from
//! recorded seeds, so a failure is replayed by running the test again.
//!
//! - `a_maintained_view_equals_its_reference_after_every_change`: the board of
//!   D1 with no viewer (two joins, one of them left, a filter, a group with a
//!   count and a nest, an order and a cut) over ten thousand tasks.
//! - `a_changed_row_costs_work_in_proportion_to_the_change`: the work of one
//!   changed task is the same at ten and at twenty thousand tasks (D4); a
//!   circuit that computed the view again would read every row.
//! - `a_floating_sum_has_the_same_bytes_maintained_and_recomputed`: a floating sum
//!   kept exactly under insertions and deletions, where a running sum rounded
//!   at each step is seen to differ.
//! - `a_selection_in_order_equals_its_reference_after_every_change`: a select, an
//!   order and a cut, without a join or a group.
//!
//! A view with a viewer is not printed on the Rust lane yet (the lane refuses
//! it by name), so D7's test of a change outside a viewer's relations is held
//! on the reference alone, by
//! `sce-build/tests/a_change_outside_a_viewers_relations_leaves_its_value_byte_identical.rs`.
//!
//! Gated on `alloc`, which turns on the runtime's `view-maintenance`: the
//! circuit's operators are compiled under it, and keep their state on the heap.
#![cfg(feature = "alloc")]

mod view_modules {
    // The generated modules open with `#![allow(...)]`, which `build.rs` strips
    // because an inner attribute cannot sit at an `include!` point; each module
    // carries them as outer attributes. `dead_code` is added: a generated
    // module's items are its public contract, unused only because this test
    // includes it into a private module.
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task {
        include!(concat!(env!("OUT_DIR"), "/view/task.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod project {
        include!(concat!(env!("OUT_DIR"), "/view/project.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod person {
        include!(concat!(env!("OUT_DIR"), "/view/person.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_line {
        include!(concat!(env!("OUT_DIR"), "/view/task_line.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_lines {
        include!(concat!(env!("OUT_DIR"), "/view/task_lines.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod board_row {
        include!(concat!(env!("OUT_DIR"), "/view/board_row.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod hours_row {
        include!(concat!(env!("OUT_DIR"), "/view/hours_row.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task_due {
        include!(concat!(env!("OUT_DIR"), "/view/task_due.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod open_board {
        include!(concat!(env!("OUT_DIR"), "/view/open_board.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod floating_hours {
        include!(concat!(env!("OUT_DIR"), "/view/floating_hours.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod top_tasks {
        include!(concat!(env!("OUT_DIR"), "/view/top_tasks.rs"));
    }
}

use std::collections::BTreeMap;
use std::path::Path;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_forge_runtime::view_maintenance::ViewWork;
use sce_portable_bytes::{Heap, SceString};
use sce_view_reference::{evaluate, Input, Plan, Value};

use view_modules::board_row::BoardRowPayload;
use view_modules::floating_hours::{FloatingHours, FloatingHoursValue};
use view_modules::hours_row::HoursRowPayload;
use view_modules::open_board::{OpenBoard, OpenBoardValue};
use view_modules::person::PersonPayload;
use view_modules::project::ProjectPayload;
use view_modules::task::TaskPayload;
use view_modules::task_due::TaskDuePayload;
use view_modules::task_line::TaskLinePayload;
use view_modules::top_tasks::{TopTasks, TopTasksValue};

/// The seeds the random changes are drawn from, recorded so that a failure is
/// the same failure when it is run again.
const SEEDS: [u64; 3] = [
    0x0151_5EED_0000_0001,
    0x0151_5EED_0000_0002,
    0x0151_5EED_0000_0003,
];

/// The fixture view `name`, planned as the build plans it and lowered into
/// the reference evaluator's form.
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

/// A splitmix64 sequence (Steele, Lea and Flood 2014): small, and the same on
/// every machine.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// One of `items`.
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_string(), value)
}

fn text<const N: usize>(value: &str) -> SceString<N, Heap> {
    SceString::from_text(value).expect("a text within its bound")
}

/// A task as the tests hold it, apart from the storage of its payload.
#[derive(Debug, Clone)]
struct Task {
    project: u64,
    assignee: u64,
    open: bool,
    due: u32,
    title: String,
    hours: f32,
}

impl Task {
    fn payload(&self) -> TaskPayload<Heap> {
        TaskPayload {
            project: self.project,
            assignee: self.assignee,
            open: self.open,
            due: self.due,
            title: text(&self.title),
            points: 1,
            hours: self.hours,
            relations_at: 0,
        }
    }

    /// The row in the value form, its fields in the order its schema declares.
    fn value(&self) -> Value {
        Value::Record(vec![
            field("project", Value::Int(i128::from(self.project))),
            field("assignee", Value::Int(i128::from(self.assignee))),
            field("open", Value::Bool(self.open)),
            field("due", Value::Int(i128::from(self.due))),
            field("title", Value::Text(self.title.clone())),
            field("points", Value::Int(1)),
            field("hours", Value::f32(self.hours)),
            field("relations_at", Value::Int(0)),
        ])
    }
}

fn project_payload(title: &str) -> ProjectPayload<Heap> {
    ProjectPayload {
        title: text(title),
        relations_at: 0,
    }
}

fn project_value(title: &str) -> Value {
    Value::Record(vec![
        field("title", Value::Text(title.to_string())),
        field("relations_at", Value::Int(0)),
    ])
}

fn person_payload(name: &str) -> PersonPayload<Heap> {
    PersonPayload { name: text(name) }
}

fn person_value(name: &str) -> Value {
    Value::Record(vec![field("name", Value::Text(name.to_string()))])
}

/// The rows of a map table in the value form, each its key and its row.
fn table<T>(rows: &BTreeMap<u64, T>, row: impl Fn(&T) -> Value) -> Vec<Value> {
    rows.iter()
        .map(|(key, held)| {
            Value::Record(vec![
                field("key", Value::Int(i128::from(*key))),
                field("row", row(held)),
            ])
        })
        .collect()
}

/// The row under `key` of `rows` made `row`, or taken out where it is none,
/// and the change given to the circuit as its payloads before and after.
fn change<T, P>(
    rows: &mut BTreeMap<u64, T>,
    key: u64,
    row: Option<T>,
    payload: impl Fn(&T) -> P,
    circuit: impl FnOnce(&u64, Option<&P>, Option<&P>),
) {
    let old = rows.get(&key).map(&payload);
    let new = row.as_ref().map(&payload);
    circuit(&key, old.as_ref(), new.as_ref());
    match row {
        Some(row) => {
            rows.insert(key, row);
        }
        None => {
            rows.remove(&key);
        }
    }
}

/// The value of a view in the value form: its first rows and its total.
fn view_value(rows: Vec<Value>, total: i128) -> Value {
    Value::Record(vec![
        field("rows", Value::List(rows)),
        field("total", Value::Int(total)),
    ])
}

/// The one value of `plan` over `input`, a view with no viewer.
fn reference_value(plan: &Plan, input: &Input) -> Value {
    evaluate(plan, input)
        .expect("the reference answers the view")
        .into_iter()
        .next()
        .expect("a view with no viewer has one value")
}

/// The value the circuit keeps has the bytes of the value the reference
/// computes from the whole tables.
fn assert_same(maintained: &Value, reference: &Value, when: &str) {
    assert_eq!(
        maintained.cbor(),
        reference.cbor(),
        "{when}: the maintained value\n{maintained:?}\nis not the reference's\n{reference:?}"
    );
}

/// The board's tables: tasks, projects by their titles, people by their
/// names.
#[derive(Default)]
struct Board {
    tasks: BTreeMap<u64, Task>,
    projects: BTreeMap<u64, String>,
    people: BTreeMap<u64, String>,
}

impl Board {
    fn input(&self) -> Input {
        let mut input = Input::default();
        input
            .tables
            .insert("tasks".to_string(), table(&self.tasks, Task::value));
        input.tables.insert(
            "projects".to_string(),
            table(&self.projects, |title| project_value(title)),
        );
        input.tables.insert(
            "people".to_string(),
            table(&self.people, |name| person_value(name)),
        );
        input
    }

    fn task(&mut self, circuit: &mut OpenBoard, key: u64, task: Option<Task>) {
        change(
            &mut self.tasks,
            key,
            task,
            Task::payload,
            |key, old, new| {
                circuit.tasks(key, old, new);
            },
        );
    }

    fn project(&mut self, circuit: &mut OpenBoard, key: u64, title: Option<String>) {
        change(
            &mut self.projects,
            key,
            title,
            |title| project_payload(title),
            |key, old, new| {
                circuit.projects(key, old, new);
            },
        );
    }

    fn person(&mut self, circuit: &mut OpenBoard, key: u64, name: Option<String>) {
        change(
            &mut self.people,
            key,
            name,
            |name| person_payload(name),
            |key, old, new| {
                circuit.people(key, old, new);
            },
        );
    }
}

fn task_line_value(line: &TaskLinePayload<Heap>) -> Value {
    Value::Record(vec![
        field("title", Value::Text(line.title.as_str().to_string())),
        field(
            "assignee",
            match &line.assignee {
                Some(name) => Value::Text(name.as_str().to_string()),
                None => Value::Absent,
            },
        ),
    ])
}

fn board_row_value(row: &BoardRowPayload<Heap>) -> Value {
    Value::Record(vec![
        field("project", Value::Int(i128::from(row.project))),
        field("title", Value::Text(row.title.as_str().to_string())),
        field("open", Value::Int(i128::from(row.open))),
        field(
            "next",
            view_value(
                row.next
                    .rows
                    .as_slice()
                    .iter()
                    .map(task_line_value)
                    .collect(),
                i128::from(row.next.total),
            ),
        ),
    ])
}

fn board_value(value: &OpenBoardValue<Heap>) -> Value {
    view_value(
        value.rows.as_slice().iter().map(board_row_value).collect(),
        i128::from(value.total),
    )
}

/// The projects and the people of the random board: one key of each is never
/// in its table until a change puts it there, so a task can name a project
/// the inner join drops it for and a person the left join leaves absent.
const PROJECTS: u64 = 6;
const PEOPLE: u64 = 4;

fn random_task(draw: &mut Draw) -> Task {
    Task {
        project: draw.below(PROJECTS + 1),
        assignee: draw.below(PEOPLE + 1),
        open: draw.below(4) != 0,
        // Few dates, so that tasks tie on them and the nest's order is
        // completed by the key.
        due: draw.below(50) as u32,
        title: format!("task {}", draw.below(1000)),
        hours: 1.0,
    }
}

/// Ten thousand tasks over six projects and four people, then random changes
/// of every table: after the fill and after each change, the board the
/// circuit keeps is the board the reference computes.
#[test]
fn a_maintained_view_equals_its_reference_after_every_change() {
    const TASKS: u64 = 10_000;
    const CHANGES: usize = 16;
    let plan = reference_plan("open_board");
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut circuit = OpenBoard::new();
        let mut board = Board::default();
        for key in 0..PEOPLE {
            board.person(&mut circuit, key, Some(format!("person {key}")));
        }
        for key in 0..PROJECTS {
            board.project(&mut circuit, key, Some(format!("project {key}")));
        }
        for key in 0..TASKS {
            let task = random_task(&mut draw);
            board.task(&mut circuit, key, Some(task));
        }
        assert_same(
            &board_value(&circuit.value::<Heap>()),
            &reference_value(&plan, &board.input()),
            &format!("seed {seed:#x}, filled"),
        );
        for step in 0..CHANGES {
            let what = match draw.below(10) {
                0..=4 => {
                    // A task put: a new one, or one changed in place.
                    let key = draw.below(TASKS + 100);
                    let task = random_task(&mut draw);
                    board.task(&mut circuit, key, Some(task));
                    format!("task {key} put")
                }
                5..=6 => {
                    let keys: Vec<u64> = board.tasks.keys().copied().collect();
                    let key = *draw.pick(&keys);
                    board.task(&mut circuit, key, None);
                    format!("task {key} taken out")
                }
                7..=8 => {
                    let key = draw.below(PROJECTS + 1);
                    if draw.below(3) == 0 {
                        board.project(&mut circuit, key, None);
                        format!("project {key} taken out")
                    } else {
                        let title = format!("project {key} {}", draw.below(100));
                        board.project(&mut circuit, key, Some(title));
                        format!("project {key} put")
                    }
                }
                _ => {
                    let key = draw.below(PEOPLE + 1);
                    if draw.below(3) == 0 {
                        board.person(&mut circuit, key, None);
                        format!("person {key} taken out")
                    } else {
                        let name = format!("person {key} {}", draw.below(100));
                        board.person(&mut circuit, key, Some(name));
                        format!("person {key} put")
                    }
                }
            };
            assert_same(
                &board_value(&circuit.value::<Heap>()),
                &reference_value(&plan, &board.input()),
                &format!("seed {seed:#x}, change {step}: {what}"),
            );
        }
    }
}

/// The task under `key` of a board whose projects hold four tasks each.
fn task_at(key: u64) -> Task {
    Task {
        project: key / 4,
        assignee: key % PEOPLE,
        open: true,
        due: (key % 4) as u32,
        title: format!("task {key}"),
        hours: 1.0,
    }
}

/// The work of changing one task's date and title, on a board of `tasks` tasks
/// in projects of four tasks each.
fn work_of_one_changed_task(tasks: u64) -> ViewWork {
    let mut circuit = OpenBoard::new();
    let mut board = Board::default();
    for key in 0..PEOPLE {
        board.person(&mut circuit, key, Some(format!("person {key}")));
    }
    for key in 0..tasks / 4 {
        board.project(&mut circuit, key, Some(format!("project {key}")));
    }
    for key in 0..tasks {
        board.task(&mut circuit, key, Some(task_at(key)));
    }
    let before = circuit.work();
    let moved = Task {
        due: 9,
        title: "task 0 moved".to_string(),
        ..task_at(0)
    };
    board.task(&mut circuit, 0, Some(moved));
    circuit.work().since(before)
}

/// D4: the work of a change is its delta and the rows it meets, never of the
/// size of the tables. One task changed, its project of four tasks at both
/// sizes, costs the same at ten and at twenty thousand tasks.
#[test]
fn a_changed_row_costs_work_in_proportion_to_the_change() {
    let small = work_of_one_changed_task(10_000);
    let large = work_of_one_changed_task(20_000);
    assert!(
        small.read > 0 && small.written > 0,
        "a changed task is read and written through the circuit: {small:?}"
    );
    assert_eq!(
        small, large,
        "the work of one changed task grew with the tables: {small:?} at 10 000 tasks, \
         {large:?} at 20 000"
    );
}

fn hours_row_value(row: &HoursRowPayload) -> Value {
    Value::Record(vec![
        field("project", Value::Int(i128::from(row.project))),
        field("hours", Value::f64(row.hours)),
        field("fewest", Value::f32(row.fewest)),
        field("most", Value::f32(row.most)),
    ])
}

fn hours_value(value: &FloatingHoursValue<Heap>) -> Value {
    view_value(
        value.rows.as_slice().iter().map(hours_row_value).collect(),
        i128::from(value.total),
    )
}

/// The tasks table alone in the value form.
fn tasks_input(tasks: &BTreeMap<u64, Task>) -> Input {
    let mut input = Input::default();
    input
        .tables
        .insert("tasks".to_string(), table(tasks, Task::value));
    input
}

/// Hours whose sums, rounded at each step, lose what the exact sum keeps: a
/// large value and its negation around small ones, and both zeros, whose
/// order a least and a greatest value keep by totalOrder.
const HOURS: [f32; 10] = [
    1.0e30, -1.0e30, 1.0, 0.1, -2.5, 3.0e-8, 0.0, -0.0, 7.0e20, 65504.0,
];

/// D1: a floating sum is kept exactly and rounded once when it is read, so
/// the value maintained through insertions and deletions has the bytes of the
/// one computed from the rows there. A sum rounded at each step, beside it,
/// is seen to come apart from it.
#[test]
fn a_floating_sum_has_the_same_bytes_maintained_and_recomputed() {
    const PROJECTS_HERE: u64 = 3;
    const CHANGES: usize = 300;
    let plan = reference_plan("floating_hours");
    let mut rounded_apart = 0usize;
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut circuit = FloatingHours::new();
        let mut tasks: BTreeMap<u64, Task> = BTreeMap::new();
        // The running sum of each project, rounded to binary64 at each step.
        let mut running: BTreeMap<u64, f64> = BTreeMap::new();
        let mut next_key = 0u64;
        // A large value, a small one, and the large one taken out again: the
        // running sum has lost the small one, the exact sum has not.
        let scripted: [(Option<u64>, f32); 3] = [(None, 1.0e30), (None, 1.0), (Some(0), 0.0)];
        for step in 0..scripted.len() + CHANGES {
            let (out, hours) = match scripted.get(step) {
                Some(&given) => given,
                None if !tasks.is_empty() && draw.below(3) == 0 => {
                    let keys: Vec<u64> = tasks.keys().copied().collect();
                    (Some(*draw.pick(&keys)), 0.0)
                }
                None => (None, *draw.pick(&HOURS)),
            };
            let what = match out {
                Some(key) => {
                    let Some(task) = tasks.get(&key).cloned() else {
                        continue;
                    };
                    *running.entry(task.project).or_insert(0.0) -= f64::from(task.hours);
                    change(&mut tasks, key, None, Task::payload, |key, old, new| {
                        circuit.tasks(key, old, new);
                    });
                    format!("task {key} taken out")
                }
                None => {
                    let key = next_key;
                    next_key += 1;
                    let project = if step < scripted.len() {
                        0
                    } else {
                        draw.below(PROJECTS_HERE)
                    };
                    let task = Task {
                        project,
                        assignee: 0,
                        open: true,
                        due: 0,
                        title: format!("task {key}"),
                        hours,
                    };
                    *running.entry(project).or_insert(0.0) += f64::from(hours);
                    change(
                        &mut tasks,
                        key,
                        Some(task),
                        Task::payload,
                        |key, old, new| {
                            circuit.tasks(key, old, new);
                        },
                    );
                    format!("task {key} of {hours:e} hours put")
                }
            };
            let reference = reference_value(&plan, &tasks_input(&tasks));
            assert_same(
                &hours_value(&circuit.value::<Heap>()),
                &reference,
                &format!("seed {seed:#x}, step {step}: {what}"),
            );
            let Value::List(rows) = reference.field("rows") else {
                panic!("a value holds its rows");
            };
            for row in rows {
                let Value::Int(project) = row.field("project") else {
                    panic!("a row holds its project");
                };
                let project = u64::try_from(project).expect("a project is a uint64");
                let rounded = running.get(&project).copied().unwrap_or(0.0);
                if Value::f64(rounded).cbor() != row.field("hours").cbor() {
                    rounded_apart += 1;
                }
            }
        }
    }
    assert!(
        rounded_apart > 0,
        "no sum rounded at each step came apart from the exact sum: the values do not \
         test what the exact sum is for"
    );
}

fn task_due_value(row: &TaskDuePayload<Heap>) -> Value {
    Value::Record(vec![
        field("task", Value::Int(i128::from(row.task))),
        field("title", Value::Text(row.title.as_str().to_string())),
        field("due", Value::Int(i128::from(row.due))),
    ])
}

fn top_value(value: &TopTasksValue<Heap>) -> Value {
    view_value(
        value.rows.as_slice().iter().map(task_due_value).collect(),
        i128::from(value.total),
    )
}

/// A select, an order by a date many tasks share and a cut at three: after
/// every change the first three tasks and the count of them all are the
/// reference's, ties told apart by the key.
#[test]
fn a_selection_in_order_equals_its_reference_after_every_change() {
    const KEYS: u64 = 400;
    const CHANGES: usize = 400;
    let plan = reference_plan("top_tasks");
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut circuit = TopTasks::new();
        let mut tasks: BTreeMap<u64, Task> = BTreeMap::new();
        for step in 0..CHANGES {
            let key = draw.below(KEYS);
            let task = (draw.below(4) != 0).then(|| Task {
                due: draw.below(20) as u32,
                ..random_task(&mut draw)
            });
            let what = format!(
                "task {key} {}",
                if task.is_some() { "put" } else { "taken out" }
            );
            change(&mut tasks, key, task, Task::payload, |key, old, new| {
                circuit.tasks(key, old, new);
            });
            assert_same(
                &top_value(&circuit.value::<Heap>()),
                &reference_value(&plan, &tasks_input(&tasks)),
                &format!("seed {seed:#x}, change {step}: {what}"),
            );
        }
    }
}
