// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The pages of a maintained view, compiled and run (docs/adr/0194, step 5 of its
//! order of work, D4, D5 and D9).
//!
//! `build.rs` Step 11 generates the views of `sce-build/tests/fixtures/view/` that
//! are read by pages. After every change of a table the circuit answers a read of a
//! page with the bytes of the page `sce-view-reference` answers from the whole
//! tables, by the query with the values in place, which keeps no arrangement.
//!
//! - `a_maintained_page_equals_its_reference_after_every_change`: the events of one
//!   resource up to a time, the same ordered by the resource first, and the events of
//!   one resource counted by name, over random changes and random reads.
//! - `the_generated_pages_are_read_as_the_model_answers`: the cases an independent
//!   model wrote, `tests/forge/conformance/view_page_cases.json`.
//! - `a_view_paged_without_a_parameter_has_its_first_page_as_its_value`: its value
//!   is that page, and a change is given to a reader where that page changes.
//! - `a_page_of_a_viewer_is_of_the_rows_it_may_read`: a view with a viewer and two
//!   parameters, over random relations, viewers kept and let go: each reads and
//!   counts its own rows alone.
//! - `a_key_of_another_viewers_row_shows_none_of_its_rows`: the key a page is read
//!   after is a client's, and is only a place in the order.
//! - `a_page_read_costs_its_rows_not_the_tables`: the work of a read is the same at
//!   ten and at twenty thousand events, and so is the work of one change.
#![cfg(feature = "alloc")]

mod view_modules {
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event {
        include!(concat!(env!("OUT_DIR"), "/view/event.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_line {
        include!(concat!(env!("OUT_DIR"), "/view/event_line.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_after {
        include!(concat!(env!("OUT_DIR"), "/view/event_after.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_page {
        include!(concat!(env!("OUT_DIR"), "/view/event_page.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_entry {
        include!(concat!(env!("OUT_DIR"), "/view/event_entry.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_entry_after {
        include!(concat!(env!("OUT_DIR"), "/view/event_entry_after.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod event_entry_page {
        include!(concat!(env!("OUT_DIR"), "/view/event_entry_page.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod name_count {
        include!(concat!(env!("OUT_DIR"), "/view/name_count.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod name_count_after {
        include!(concat!(env!("OUT_DIR"), "/view/name_count_after.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod name_count_page {
        include!(concat!(env!("OUT_DIR"), "/view/name_count_page.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod task {
        include!(concat!(env!("OUT_DIR"), "/view/task.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod tuple {
        include!(concat!(env!("OUT_DIR"), "/view/tuple.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod access {
        include!(concat!(env!("OUT_DIR"), "/view/access.rs"));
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
    pub mod resource_events {
        include!(concat!(env!("OUT_DIR"), "/view/resource_events.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod resource_log {
        include!(concat!(env!("OUT_DIR"), "/view/resource_log.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod resource_names {
        include!(concat!(env!("OUT_DIR"), "/view/resource_names.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod latest_events {
        include!(concat!(env!("OUT_DIR"), "/view/latest_events.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod project_tasks {
        include!(concat!(env!("OUT_DIR"), "/view/project_tasks.rs"));
    }
}

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_forge_runtime::view_maintenance::ViewWork;
use sce_portable_bytes::{Heap, SceString};
use sce_view_reference::types::encode;
use sce_view_reference::{evaluate, evaluate_page, Input, PageRead, Plan, Value};
use serde_json::Value as Json;

use view_modules::event::EventPayload;
use view_modules::event_after::EventAfterPayload;
use view_modules::event_entry_after::EventEntryAfterPayload;
use view_modules::event_entry_page::EventEntryPagePayload;
use view_modules::event_page::EventPagePayload;
use view_modules::latest_events::LatestEvents;
use view_modules::name_count_after::NameCountAfterPayload;
use view_modules::name_count_page::NameCountPagePayload;
use view_modules::project_tasks::{ProjectTasks, ProjectTasksParams};
use view_modules::resource_events::{ResourceEvents, ResourceEventsParams};
use view_modules::resource_log::{ResourceLog, ResourceLogParams};
use view_modules::resource_names::{ResourceNames, ResourceNamesParams};
use view_modules::task::TaskPayload;
use view_modules::task_due_after::TaskDueAfterPayload;
use view_modules::task_due_page::TaskDuePagePayload;
use view_modules::tuple::TuplePayload;

/// The seeds the random changes are drawn from, recorded so that a failure is the
/// same failure when it is run again.
const SEEDS: [u64; 3] = [
    0x0194_5EED_0000_0001,
    0x0194_5EED_0000_0002,
    0x0194_5EED_0000_0003,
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

fn said<const N: usize>(value: &SceString<N, Heap>) -> Value {
    Value::Text(value.as_str().to_string())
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

/// A page in the value form.
fn page_value(rows: Vec<Value>, total: u32, next: Option<Value>) -> Value {
    record(vec![
        ("rows", Value::List(rows)),
        ("total", int(total)),
        ("next", next.unwrap_or(Value::Absent)),
    ])
}

/// The page kept has the bytes of the page the reference answers.
fn assert_same(kept: &Value, reference: &Value, when: &str) {
    assert_eq!(
        kept.cbor(),
        reference.cbor(),
        "{when}: the page kept\n{kept:?}\nis not the reference's\n{reference:?}"
    );
}

/// An event: the resource it is of, when it happened, and its name.
#[derive(Debug, Clone, PartialEq)]
struct Event {
    resource: String,
    at: u64,
    name: String,
}

impl Event {
    fn payload(&self) -> EventPayload<Heap> {
        EventPayload {
            resource: text(&self.resource),
            at: self.at,
            name: text(&self.name),
        }
    }

    fn value(&self) -> Value {
        record(vec![
            ("resource", Value::Text(self.resource.clone())),
            ("at", int(self.at)),
            ("name", Value::Text(self.name.clone())),
        ])
    }
}

/// A read of a page of the events: of one resource, up to a time, after a row, at
/// most so many rows.
#[derive(Debug, Clone)]
struct Read {
    resource: String,
    until: u64,
    /// The row it is read after: its time, how often its name was seen, and its
    /// key or its name.
    after: Option<(u64, u32, String)>,
    /// The resource that key names, where the seek key has one: a client gives the
    /// key, so it need not be the resource read.
    after_resource: String,
    limit: u32,
}

/// The seek key `next` names, of whichever view.
fn follows(page: &Value) -> Option<(u64, u32, String)> {
    let Value::Record(next) = page.field("next") else {
        return None;
    };
    let next = Value::Record(next);
    let number = |name: &str| match next.field(name) {
        Value::Int(n) => u64::try_from(n).expect("a number of the key"),
        _ => 0,
    };
    let ((Value::Text(name), _) | (_, Value::Text(name))) = (next.field("id"), next.field("name"))
    else {
        panic!("a seek key ends with the key of a row: {next:?}");
    };
    let seen = u32::try_from(number("seen")).expect("a count");
    Some((number("at"), seen, name))
}

/// The events and the circuits that read them, each given every change.
struct Audit {
    events: BTreeMap<String, Event>,
    newest: ResourceEvents,
    log: ResourceLog,
    names: ResourceNames,
    latest: LatestEvents,
}

impl Audit {
    fn new() -> Self {
        Self {
            events: BTreeMap::new(),
            newest: ResourceEvents::new(),
            log: ResourceLog::new(),
            names: ResourceNames::new(),
            latest: LatestEvents::new(),
        }
    }

    /// The event under `key` made `event`, or taken out; whether the first page of
    /// `latest_events` was given as changed.
    fn change(&mut self, key: &str, event: Option<Event>) -> bool {
        let id = text::<36>(key);
        let old = self.events.get(key).map(Event::payload);
        let new = event.as_ref().map(Event::payload);
        self.newest.events(&id, old.as_ref(), new.as_ref());
        self.log.events(&id, old.as_ref(), new.as_ref());
        self.names.events(&id, old.as_ref(), new.as_ref());
        let given = self.latest.events(&id, old.as_ref(), new.as_ref());
        match event {
            Some(event) => {
                self.events.insert(key.to_string(), event);
            }
            None => {
                self.events.remove(key);
            }
        }
        !given.is_empty()
    }

    fn input(&self) -> Input {
        let rows = self
            .events
            .iter()
            .map(|(key, event)| {
                record(vec![
                    ("key", Value::Text(key.clone())),
                    ("row", event.value()),
                ])
            })
            .collect();
        let mut input = Input::default();
        input.tables.insert("events".to_string(), rows);
        input
    }

    /// The page `read` of the view `view` as its circuit answers it.
    fn page(&self, view: &str, read: &Read) -> Value {
        self.page_counted(view, read, &mut ViewWork::default())
    }

    /// [`Self::page`], its work added to `work`.
    fn page_counted(&self, view: &str, read: &Read, work: &mut ViewWork) -> Value {
        let resource = text(&read.resource);
        match view {
            "resource_events" => {
                let after = read.after.as_ref().map(|(at, _, id)| EventAfterPayload {
                    at: *at,
                    id: text(id),
                });
                let params = ResourceEventsParams {
                    resource,
                    until: read.until,
                };
                events_page(&self.newest.page(&params, after.as_ref(), read.limit, work))
            }
            "resource_log" => {
                let after = read
                    .after
                    .as_ref()
                    .map(|(at, _, id)| EventEntryAfterPayload {
                        resource: text(&read.after_resource),
                        at: *at,
                        id: text(id),
                    });
                let params = ResourceLogParams {
                    resource,
                    until: read.until,
                };
                log_page(&self.log.page(&params, after.as_ref(), read.limit, work))
            }
            "resource_names" => {
                let after = read
                    .after
                    .as_ref()
                    .map(|(_, seen, name)| NameCountAfterPayload {
                        seen: *seen,
                        name: text(name),
                    });
                let params = ResourceNamesParams { resource };
                names_page(&self.names.page(&params, after.as_ref(), read.limit, work))
            }
            "latest_events" => {
                let after = read.after.as_ref().map(|(at, _, id)| EventAfterPayload {
                    at: *at,
                    id: text(id),
                });
                events_page(&self.latest.page(after.as_ref(), read.limit, work))
            }
            other => panic!("no circuit of {other}"),
        }
    }

    /// The same page as the reference answers it from the whole table.
    fn reference(&self, plan: &Plan, view: &str, read: &Read) -> Value {
        let mut asked = PageRead {
            limit: u64::from(read.limit),
            ..PageRead::default()
        };
        if view != "latest_events" {
            asked
                .values
                .insert("resource".to_string(), Value::Text(read.resource.clone()));
        }
        if matches!(view, "resource_events" | "resource_log") {
            asked.values.insert("until".to_string(), int(read.until));
        }
        asked.after = read.after.as_ref().map(|(at, seen, name)| {
            let name = Value::Text(name.clone());
            match view {
                "resource_names" => record(vec![("seen", int(*seen)), ("name", name)]),
                "resource_log" => record(vec![
                    ("resource", Value::Text(read.after_resource.clone())),
                    ("at", int(*at)),
                    ("id", name),
                ]),
                _ => record(vec![("at", int(*at)), ("id", name)]),
            }
        });
        evaluate_page(plan, &self.input(), &asked)
            .expect("the reference answers the page")
            .into_iter()
            .next()
            .expect("a view with no viewer has one page")
    }
}

fn events_page(page: &EventPagePayload<Heap>) -> Value {
    page_value(
        page.rows
            .as_slice()
            .iter()
            .map(|row| {
                record(vec![
                    ("id", said(&row.id)),
                    ("at", int(row.at)),
                    ("name", said(&row.name)),
                ])
            })
            .collect(),
        page.total,
        page.next
            .as_ref()
            .map(|next| record(vec![("at", int(next.at)), ("id", said(&next.id))])),
    )
}

fn log_page(page: &EventEntryPagePayload<Heap>) -> Value {
    page_value(
        page.rows
            .as_slice()
            .iter()
            .map(|row| {
                record(vec![
                    ("resource", said(&row.resource)),
                    ("at", int(row.at)),
                    ("id", said(&row.id)),
                    ("name", said(&row.name)),
                ])
            })
            .collect(),
        page.total,
        page.next.as_ref().map(|next| {
            record(vec![
                ("resource", said(&next.resource)),
                ("at", int(next.at)),
                ("id", said(&next.id)),
            ])
        }),
    )
}

fn names_page(page: &NameCountPagePayload<Heap>) -> Value {
    page_value(
        page.rows
            .as_slice()
            .iter()
            .map(|row| record(vec![("name", said(&row.name)), ("seen", int(row.seen))]))
            .collect(),
        page.total,
        page.next
            .as_ref()
            .map(|next| record(vec![("seen", int(next.seen)), ("name", said(&next.name))])),
    )
}

const RESOURCES: [&str; 3] = ["r1", "r2", "r3"];
const NAMES: [&str; 4] = ["open", "read", "write", "close"];

fn random_event(draw: &mut Draw) -> Event {
    Event {
        resource: draw.pick(&RESOURCES).to_string(),
        // Few times, so that many rows tie on the column the order names.
        at: draw.below(12),
        name: draw.pick(&NAMES).to_string(),
    }
}

/// A read after the `next` of the last read of the view, after a key that need be
/// no row's, or of the first page.
fn random_read(draw: &mut Draw, view: &str, last: Option<(Read, Value)>) -> Read {
    if let Some((read, page)) = last {
        if let (Some(after), true) = (follows(&page), draw.below(3) != 0) {
            return Read {
                after: Some(after),
                after_resource: read.resource.clone(),
                ..read
            };
        }
    }
    let after = (draw.below(3) == 0).then(|| {
        let last = if view == "resource_names" {
            draw.pick(&NAMES).to_string()
        } else {
            format!("e{:02}", draw.below(60))
        };
        (draw.below(13), draw.below(9) as u32, last)
    });
    Read {
        resource: draw.pick(&["r1", "r2", "r3", "none"]).to_string(),
        until: draw.below(14),
        after,
        after_resource: draw.pick(&RESOURCES).to_string(),
        limit: *draw.pick(&[0, 1, 2, 3, 7, 200]),
    }
}

/// D4 and D5: after every change of the table, the page each circuit answers has the
/// bytes of the page of the query with the values in place, read from the whole
/// table: its rows, the count of the binding's rows, and the key the next page is
/// read after. A read follows the `next` of the one before it over the changes made
/// between them.
///
/// Red if the arrangement seeks after another row, counts another binding's rows,
/// keeps a row of before the change, or a seek bound leaves in a row it excludes.
#[test]
fn a_maintained_page_equals_its_reference_after_every_change() {
    const KEYS: u64 = 60;
    const CHANGES: usize = 250;
    let views = ["resource_events", "resource_log", "resource_names"];
    let plans = views.map(reference_plan);
    let mut shown = 0;
    let mut followed = 0;
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut audit = Audit::new();
        let mut last: [Option<(Read, Value)>; 3] = [None, None, None];
        for step in 0..CHANGES {
            let key = format!("e{:02}", draw.below(KEYS));
            let event = (draw.below(4) != 0).then(|| random_event(&mut draw));
            audit.change(&key, event);
            for ((view, plan), last) in views.iter().zip(&plans).zip(&mut last) {
                let read = random_read(&mut draw, view, last.take());
                let page = audit.page(view, &read);
                assert_same(
                    &page,
                    &audit.reference(plan, view, &read),
                    &format!("seed {seed:#x}, change {step} of {key}, {view}, {read:?}"),
                );
                if let Value::List(rows) = page.field("rows") {
                    shown += rows.len();
                }
                followed += usize::from(follows(&page).is_some());
                *last = Some((read, page));
            }
        }
    }
    assert!(
        shown > 1000 && followed > 100,
        "the reads show rows and have pages after them: {shown} rows, {followed} follow"
    );
}

/// The cases of `view_page_cases.json`, which an independent model answers: each
/// step's page, read of the circuit.
///
/// Red if the circuit answers a page of a generated case otherwise than the model.
#[test]
fn the_generated_pages_are_read_as_the_model_answers() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/forge/conformance/view_page_cases.json");
    let cases: Json =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the cases read"))
            .expect("JSON");
    let mut answered = 0;
    for case in cases["cases"].as_array().expect("a list of cases") {
        let view = case["view"]
            .as_str()
            .expect("a view")
            .trim_end_matches(".scxml");
        let mut audit = Audit::new();
        let steps = case["steps"].as_array().expect("steps");
        let values = case["values"].as_array().expect("values");
        assert_eq!(steps.len(), values.len());
        for (at, (step, expected)) in steps.iter().zip(values).enumerate() {
            match step["remove"].as_str() {
                Some(key) => {
                    audit.change(key, None);
                }
                None => {
                    let row = &step["put"]["row"];
                    let event = Event {
                        resource: row["resource"].as_str().expect("a resource").to_string(),
                        at: row["at"].as_u64().expect("a time"),
                        name: row["name"].as_str().expect("a name").to_string(),
                    };
                    audit.change(step["put"]["key"].as_str().expect("a key"), Some(event));
                }
            }
            let read = &step["read"];
            let after = &read["after"];
            let last = after["id"].as_str().or(after["name"].as_str());
            let read = Read {
                resource: read["params"]["resource"]
                    .as_str()
                    .expect("a resource")
                    .to_string(),
                until: read["params"]["until"].as_u64().unwrap_or(0),
                after: last.map(|last| {
                    let seen = after["seen"].as_u64().unwrap_or(0);
                    (
                        after["at"].as_u64().unwrap_or(0),
                        u32::try_from(seen).expect("a count"),
                        last.to_string(),
                    )
                }),
                after_resource: read["params"]["resource"]
                    .as_str()
                    .expect("a resource")
                    .to_string(),
                limit: u32::try_from(read["limit"].as_u64().expect("a limit")).expect("a limit"),
            };
            assert_eq!(
                &encode(&audit.page(view, &read)),
                expected,
                "{view}, seed {}, after step {at}, {read:?}",
                case["seed"]
            );
            answered += 1;
        }
    }
    assert!(answered >= 7 * 24, "{answered} pages");
}

/// D4: a view with no parameter has its first page as its value, and its circuit
/// gives a reader a change where a row of that page changed, and none where a row
/// after it did.
///
/// Red if the value is read past the bound, or the change of a row no reader of the
/// value sees is given as one.
#[test]
fn a_view_paged_without_a_parameter_has_its_first_page_as_its_value() {
    let plan = reference_plan("latest_events");
    let mut audit = Audit::new();
    let mut draw = Draw(SEEDS[0]);
    let mut unseen = 0;
    let first_rows = |audit: &Audit| -> Value {
        let value = audit.latest.value::<Heap>();
        let rows = value
            .rows
            .as_slice()
            .iter()
            .map(|row| {
                record(vec![
                    ("id", said(&row.id)),
                    ("at", int(row.at)),
                    ("name", said(&row.name)),
                ])
            })
            .collect();
        record(vec![
            ("rows", Value::List(rows)),
            ("total", int(value.total)),
        ])
    };
    // Past the bound of a hundred, so that rows stand after the first page.
    for step in 0..400 {
        let key = format!("e{:03}", if step < 130 { step } else { draw.below(150) });
        let event = (step < 130 || draw.below(4) != 0).then(|| random_event(&mut draw));
        let before = first_rows(&audit).field("rows").cbor();
        let given = audit.change(&key, event);
        let value = first_rows(&audit);
        let reference = evaluate(&plan, &audit.input())
            .expect("the reference answers the view")
            .remove(0);
        assert_same(&value, &reference, &format!("change {step} of {key}"));
        assert_eq!(
            given,
            value.field("rows").cbor() != before,
            "change {step} of {key}: a change is given where the first page has one"
        );
        unseen += usize::from(!given);
        let read = random_read(&mut draw, "latest_events", None);
        assert_same(
            &audit.page("latest_events", &read),
            &audit.reference(&plan, "latest_events", &read),
            &format!("change {step} of {key}, {read:?}"),
        );
    }
    assert!(unseen > 0, "some change is of a row after the first page");
}

/// A task of the lifted view as the test holds it.
#[derive(Debug, Clone, PartialEq)]
struct Task {
    project: u64,
    due: u32,
    title: String,
}

impl Task {
    fn payload(&self) -> TaskPayload<Heap> {
        TaskPayload {
            project: self.project,
            assignee: 0,
            open: true,
            due: self.due,
            title: text(&self.title),
            points: 1,
            hours: 1.0,
            relations_at: 0,
        }
    }

    fn value(&self) -> Value {
        record(vec![
            ("project", int(self.project)),
            ("assignee", int(0u64)),
            ("open", Value::Bool(true)),
            ("due", int(self.due)),
            ("title", Value::Text(self.title.clone())),
            ("points", int(1u32)),
            ("hours", Value::f32(1.0)),
            ("relations_at", int(0u64)),
        ])
    }
}

/// The person `person` made an editor of the project `project`, who may view it.
fn editor(project: u64, person: u64) -> TuplePayload<Heap> {
    TuplePayload {
        object_type: text("project"),
        object_id: project,
        relation: text("editor"),
        subject_type: text("person"),
        subject_id: person,
        subject_relation: text(""),
    }
}

fn tuple_value(tuple: &TuplePayload<Heap>) -> Value {
    record(vec![(
        "key",
        record(vec![
            ("object_type", said(&tuple.object_type)),
            ("object_id", int(tuple.object_id)),
            ("relation", said(&tuple.relation)),
            ("subject_type", said(&tuple.subject_type)),
            ("subject_id", int(tuple.subject_id)),
            ("subject_relation", said(&tuple.subject_relation)),
        ]),
    )])
}

fn tasks_page(page: &TaskDuePagePayload<Heap>) -> Value {
    page_value(
        page.rows
            .as_slice()
            .iter()
            .map(|row| {
                record(vec![
                    ("task", int(row.task)),
                    ("title", said(&row.title)),
                    ("due", int(row.due)),
                ])
            })
            .collect(),
        page.total,
        page.next
            .as_ref()
            .map(|next| record(vec![("due", int(next.due)), ("task", int(next.task))])),
    )
}

/// D3 and D9: the pages of a view with a viewer, over random tasks, grants and
/// viewers kept and let go: each viewer's page of a project is the reference's for
/// it, its total the rows it may read, and a viewer let go, or never kept, reads no
/// row and is told of none.
///
/// Red if the viewer is left out of the binding a read seeks, or a viewer let go
/// leaves its rows in the arrangement.
#[test]
fn a_page_of_a_viewer_is_of_the_rows_it_may_read() {
    const PEOPLE: [u64; 3] = [1, 2, 3];
    const PROJECTS: u64 = 3;
    const CHANGES: usize = 200;
    let plan = reference_plan("project_tasks");
    let mut read_rows = 0;
    let mut work = ViewWork::default();
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut circuit = ProjectTasks::new();
        let mut tasks: BTreeMap<u64, Task> = BTreeMap::new();
        let mut grants: BTreeSet<(u64, u64)> = BTreeSet::new();
        let mut kept: BTreeSet<u64> = BTreeSet::new();
        for step in 0..CHANGES {
            let person = *draw.pick(&PEOPLE);
            let what = match draw.below(8) {
                0 => {
                    if kept.insert(person) {
                        circuit.keep(ProjectTasks::viewer_atom(&person));
                    } else {
                        kept.remove(&person);
                        circuit.release(&ProjectTasks::viewer_atom(&person));
                    }
                    format!("viewer {person} kept or let go")
                }
                1 => {
                    let grant = (draw.below(PROJECTS), person);
                    let was = !grants.insert(grant);
                    if was {
                        grants.remove(&grant);
                    }
                    circuit.access_tuples(&editor(grant.0, grant.1), was, !was);
                    format!("{grant:?} granted or taken back")
                }
                _ => {
                    let key = draw.below(40);
                    let task = (draw.below(4) != 0).then(|| Task {
                        project: draw.below(PROJECTS),
                        due: draw.below(6) as u32,
                        title: format!("task {key}"),
                    });
                    let old = tasks.get(&key).map(Task::payload);
                    let new = task.as_ref().map(Task::payload);
                    circuit.tasks(&key, old.as_ref(), new.as_ref());
                    match task {
                        Some(task) => tasks.insert(key, task),
                        None => tasks.remove(&key),
                    };
                    format!("task {key}")
                }
            };
            let mut input = Input::default();
            input.tables.insert(
                "tasks".to_string(),
                tasks
                    .iter()
                    .map(|(key, task)| record(vec![("key", int(*key)), ("row", task.value())]))
                    .collect(),
            );
            input.tables.insert(
                "Access.tuples".to_string(),
                grants
                    .iter()
                    .map(|&(project, person)| tuple_value(&editor(project, person)))
                    .collect(),
            );
            input.viewers = kept.iter().map(|person| int(*person)).collect();
            input.followed.insert("Access".to_string(), 0);
            let params = ProjectTasksParams {
                project: draw.below(PROJECTS),
                since: draw.below(4) as u32,
            };
            let after = (draw.below(2) == 0).then(|| TaskDueAfterPayload {
                due: draw.below(6) as u32,
                task: draw.below(40),
            });
            let limit = *draw.pick(&[1, 3, 100]);
            let mut asked = PageRead {
                limit: u64::from(limit),
                ..PageRead::default()
            };
            asked
                .values
                .insert("project".to_string(), int(params.project));
            asked.values.insert("since".to_string(), int(params.since));
            asked.after = after
                .as_ref()
                .map(|after| record(vec![("due", int(after.due)), ("task", int(after.task))]));
            let pages = evaluate_page(&plan, &input, &asked).expect("the reference answers");
            assert_eq!(pages.len(), kept.len(), "one page per viewer kept");
            let mut references = pages.into_iter();
            for person in PEOPLE {
                let viewer = ProjectTasks::viewer_atom(&person);
                let page: TaskDuePagePayload<Heap> =
                    circuit.page(&viewer, &params, after.as_ref(), limit, &mut work);
                let reference = if kept.contains(&person) {
                    references.next().expect("a page of the viewer kept")
                } else {
                    page_value(Vec::new(), 0, None)
                };
                read_rows += page.rows.as_slice().len();
                assert_same(
                    &tasks_page(&page),
                    &reference,
                    &format!("seed {seed:#x}, change {step}: {what}, viewer {person}"),
                );
            }
        }
    }
    assert!(read_rows > 100, "the viewers read rows: {read_rows}");
}

/// D8: the key a page is read after comes from a client, so it is only a place in the
/// order: given the key of a row another viewer reads, or a key of no row, a viewer
/// reads the rows it may read after that place, and is told of them alone.
///
/// Red if the key is sought in the whole arrangement and not in the viewer's part.
#[test]
fn a_key_of_another_viewers_row_shows_none_of_its_rows() {
    let mut circuit = ProjectTasks::new();
    for person in [1u64, 2, 3] {
        circuit.keep(ProjectTasks::viewer_atom(&person));
    }
    // Person 1 may view project 1 and person 2 project 2; person 3 views neither.
    for (project, person) in [(1, 1), (2, 2)] {
        circuit.access_tuples(&editor(project, person), false, true);
    }
    for (key, project) in [(10u64, 1), (11, 2), (12, 1), (13, 2), (14, 1)] {
        let task = Task {
            project,
            due: 5,
            title: format!("task {key}"),
        };
        circuit.tasks(&key, None, Some(&task.payload()));
    }
    let read = |person: u64, project: u64, after: Option<(u32, u64)>| {
        let after = after.map(|(due, task)| TaskDueAfterPayload { due, task });
        let page: TaskDuePagePayload<Heap> = circuit.page(
            &ProjectTasks::viewer_atom(&person),
            &ProjectTasksParams { project, since: 0 },
            after.as_ref(),
            4,
            &mut ViewWork::default(),
        );
        let keys: Vec<u64> = page.rows.as_slice().iter().map(|row| row.task).collect();
        (keys, page.total)
    };
    assert_eq!(read(1, 1, None), (vec![10, 12, 14], 3));
    // After task 11, which is of project 2 and of person 2 alone.
    assert_eq!(read(1, 1, Some((5, 11))), (vec![12, 14], 3));
    // Before every row there is, and after every one.
    assert_eq!(read(1, 1, Some((0, 0))), (vec![10, 12, 14], 3));
    assert_eq!(read(1, 1, Some((9, 0))), (vec![], 3));
    // A project the viewer may not view, whatever the key.
    for after in [None, Some((5, 11)), Some((0, 0))] {
        assert_eq!(read(1, 2, after), (vec![], 0));
        assert_eq!(read(3, 1, after), (vec![], 0));
    }
}

/// The work of a read of ten rows, deep in a resource of a fixed number of events
/// beside `others` events of other resources, and of one change of an event of it.
fn work_beside(others: u64) -> (ViewWork, ViewWork) {
    let mut audit = Audit::new();
    let of = |resource: String, at: u64| Event {
        resource,
        at,
        name: "read".to_string(),
    };
    for at in 0..500 {
        audit.change(&format!("own{at}"), Some(of("own".to_string(), at)));
    }
    for at in 0..others {
        audit.change(&format!("other{at}"), Some(of(format!("r{}", at % 50), at)));
    }
    let read = Read {
        resource: "own".to_string(),
        until: 400,
        after: Some((300, 0, "own300".to_string())),
        after_resource: "own".to_string(),
        limit: 10,
    };
    let mut work = ViewWork::default();
    let page = audit.page_counted("resource_events", &read, &mut work);
    assert_eq!(page.field("total"), int(401u32), "the rows up to the time");
    assert!(
        matches!(page.field("rows"), Value::List(rows) if rows.len() == 10),
        "{page:?}"
    );
    let before = audit.newest.work();
    audit.change("own250", Some(of("own".to_string(), 251)));
    (work, audit.newest.work().since(before))
}

/// D5's cost promise: the rows a read of a page reads are its own and one of each
/// descent, not the table's; and a change of one event reads and writes as many rows
/// beside ten thousand others as beside twenty thousand.
///
/// Red if a read walks the rows before its page, or counts them one by one.
#[test]
fn a_page_read_costs_its_rows_not_the_tables() {
    let small = work_beside(10_000);
    let large = work_beside(20_000);
    assert_eq!(small, large, "the work grew with the table");
    assert!(
        (10..=20).contains(&small.0.read),
        "ten rows and the descents to them: {:?}",
        small.0
    );
}
