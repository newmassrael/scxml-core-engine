// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A page is a seek in the total order (docs/adr/0194, step 3 of its order of
//! work): the reference evaluator answers a read of a page of a view, its
//! parameters' values, the seek key it is read after and a limit, and keeps the
//! laws of D4, each held here by a property the test states of its own, not by
//! the evaluator's code:
//!
//! - a page is the rows of the binding whose seek key is after the key read,
//!   two rows that tie on the order the document writes told apart by the
//!   result's key;
//! - `next` is the seek key of the last row read, absent where no row follows;
//! - a walk, each read after the `next` of the one before, over changes made
//!   between its reads, reads every row that no change moves exactly once, in
//!   the order (T4);
//! - a limit past the result's bound reads the bound, and a limit of 0 reads no
//!   row and counts them all;
//! - the arrangement the build keeps, every binding's rows at once, answers a
//!   read as the query with the values in place does (T3);
//! - the cases `tests/forge/conformance/gen_cases.py` writes from its recorded
//!   seeds (an independent model, `view_model.py`) are answered as the model
//!   answers them;
//! - `sce-codegen view eval` reads a page on the command line as the evaluator
//!   does.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_view_reference::types::encode;
use sce_view_reference::{
    arranged_page, evaluate_page, input_from_json, page_read_from_json, Plan, Value,
};
use serde_json::{json, Value as Json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The fixture view `name`, planned as the build plans it and lowered into the
/// reference evaluator's form.
fn reference_plan(name: &str) -> Plan {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name.trim_end_matches(".scxml"),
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

/// An event: the resource it is of, when it happened, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Event {
    resource: String,
    at: u64,
    name: String,
}

fn event(resource: &str, at: u64, name: &str) -> Event {
    Event {
        resource: resource.into(),
        at,
        name: name.into(),
    }
}

/// The events, by their key.
type Events = BTreeMap<String, Event>;

/// A row of `resource_events`: when it happened, its key and its name.
type Line = (u64, String, String);

/// The tables of `events`, in the value form.
fn tables(events: &Events) -> Json {
    let rows: Vec<Json> = events
        .iter()
        .map(|(key, e)| {
            json!({"key": key, "row": {"resource": e.resource, "at": e.at, "name": e.name}})
        })
        .collect();
    json!({"tables": {"events": rows}})
}

/// The page `read` of `plan` over `events`, answered by the query with the
/// values in place; and held to the page the arrangement answers, every
/// binding's rows at once (T3).
fn page(plan: &Plan, events: &Events, read: &Json) -> Value {
    let input = input_from_json(plan, &tables(events)).expect("the tables read");
    let read = page_read_from_json(plan, read).expect("the read reads");
    let pages = evaluate_page(plan, &input, &read).expect("the page is answered");
    let arranged = arranged_page(plan, &input, &read).expect("the arrangement answers it");
    assert_eq!(
        pages, arranged,
        "T3: the arrangement answers {read:?} as the query does"
    );
    assert_eq!(pages.len(), 1, "a view with no viewer has one page");
    pages.into_iter().next().expect("one page")
}

/// A read of `resource_events`: the events of `resource` up to `until`, after
/// `after`, at most `limit` of them.
fn events_read(resource: &str, until: u64, after: Option<(u64, &str)>, limit: u64) -> Json {
    json!({
        "params": {"resource": resource, "until": until},
        "after": after.map(|(at, id)| json!({"at": at, "id": id})),
        "limit": limit,
    })
}

/// The rows of a page, each as a line.
fn lines(page: &Value) -> Vec<Line> {
    let Value::List(rows) = page.field("rows") else {
        panic!("a page holds its rows: {page:?}");
    };
    rows.iter()
        .map(|row| {
            let (Value::Int(at), Value::Text(id), Value::Text(name)) =
                (row.field("at"), row.field("id"), row.field("name"))
            else {
                panic!("a row of the events is a line: {row:?}");
            };
            (u64::try_from(at).expect("a time"), id, name)
        })
        .collect()
}

fn total(page: &Value) -> i128 {
    match page.field("total") {
        Value::Int(total) => total,
        other => panic!("a page counts its rows: {other:?}"),
    }
}

/// The seek key `next` names, where it names one.
fn next(page: &Value) -> Option<(u64, String)> {
    match page.field("next") {
        Value::Absent => None,
        Value::Record(fields) => {
            let names: Vec<&str> = fields.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, ["at", "id"], "next is a record of the seek key");
            let (Value::Int(at), Value::Text(id)) = (&fields[0].1, &fields[1].1) else {
                panic!("a seek key of the events: {fields:?}");
            };
            Some((u64::try_from(*at).expect("a time"), id.clone()))
        }
        other => panic!("next is a seek key or absent: {other:?}"),
    }
}

/// The rows the view of D4 has for the binding `resource`, `until`, in the
/// order: newest first, then by key. Written from the document, not from the
/// evaluator.
fn binding(events: &Events, resource: &str, until: u64) -> Vec<Line> {
    let mut rows: Vec<Line> = events
        .iter()
        .filter(|(_, e)| e.resource == resource && e.at <= until)
        .map(|(key, e)| (e.at, key.clone(), e.name.clone()))
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    rows
}

/// Events of resource r1 at 5, 5, 5, 3, 3, 1, 9 and 2, and two of r2.
fn audit() -> Events {
    [
        ("e01", event("r1", 5, "open")),
        ("e02", event("r1", 5, "read")),
        ("e03", event("r1", 5, "read")),
        ("e04", event("r1", 3, "write")),
        ("e05", event("r1", 3, "read")),
        ("e06", event("r1", 1, "open")),
        ("e07", event("r1", 9, "close")),
        ("e08", event("r1", 2, "close")),
        ("e09", event("r2", 5, "open")),
        ("e10", event("r2", 4, "read")),
    ]
    .into_iter()
    .map(|(key, e)| (key.to_string(), e))
    .collect()
}

/// SplitMix64, a stream of numbers from a seed.
struct SplitMix64(u64);

impl SplitMix64 {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.draw() % bound
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        let at = usize::try_from(self.below(items.len() as u64)).expect("an index");
        items[at]
    }
}

#[test]
fn a_page_is_the_rows_after_the_key_read() {
    let plan = reference_plan("resource_events.scxml");
    let events = audit();
    let whole = binding(&events, "r1", 6);
    // The rows of r1 up to 6, newest first: the three at 5 by their keys.
    let keys: Vec<&str> = whole.iter().map(|(_, id, _)| id.as_str()).collect();
    assert_eq!(keys, ["e01", "e02", "e03", "e04", "e05", "e08", "e06"]);

    let first = page(&plan, &events, &events_read("r1", 6, None, 2));
    assert_eq!(lines(&first), whole[..2]);
    assert_eq!(total(&first), 7);

    // The rows at 5 are split across two pages: the second begins with the
    // third of them, told apart from the second by its key.
    let second = page(&plan, &events, &events_read("r1", 6, Some((5, "e02")), 2));
    assert_eq!(lines(&second), whole[2..4]);
    assert_eq!(total(&second), 7);

    // A seek key need not be a row's: the rows after it are the page.
    let between = page(&plan, &events, &events_read("r1", 6, Some((4, "zz")), 3));
    assert_eq!(lines(&between), whole[3..6]);

    // The last rows, and nothing after the last.
    let last = page(&plan, &events, &events_read("r1", 6, Some((2, "e08")), 5));
    assert_eq!(lines(&last), whole[6..]);
    let past = page(&plan, &events, &events_read("r1", 6, Some((1, "e06")), 5));
    assert!(lines(&past).is_empty());
    assert_eq!(total(&past), 7);

    // Another binding reads its own rows.
    let other = page(&plan, &events, &events_read("r2", 4, None, 10));
    assert_eq!(lines(&other), binding(&events, "r2", 4));
    assert_eq!(total(&other), 1);
}

#[test]
fn next_is_the_seek_key_of_the_last_row_read() {
    let plan = reference_plan("resource_events.scxml");
    let events = audit();
    let first = page(&plan, &events, &events_read("r1", 6, None, 2));
    assert_eq!(next(&first), Some((5, "e02".to_string())));
    assert_eq!(
        first.field("next"),
        Value::Record(vec![
            ("at".to_string(), Value::Int(5)),
            ("id".to_string(), Value::Text("e02".into())),
        ])
    );
    let fourth = page(&plan, &events, &events_read("r1", 6, Some((3, "e05")), 1));
    assert_eq!(next(&fourth), Some((2, "e08".to_string())));
    // No row follows the last read: next is absent, though the page is full.
    let whole = page(&plan, &events, &events_read("r1", 6, None, 7));
    assert_eq!(lines(&whole).len(), 7);
    assert_eq!(next(&whole), None);
    let tail = page(&plan, &events, &events_read("r1", 6, Some((2, "e08")), 1));
    assert_eq!(next(&tail), None);
}

#[test]
fn a_walk_over_changes_reads_each_row_no_change_moves_once() {
    let plan = reference_plan("resource_events.scxml");
    let ids: Vec<String> = (1..=24).map(|n| format!("e{n:02}")).collect();
    let resources = ["r1", "r2"];
    let names = ["open", "read", "write", "close"];
    let mut unmoved_read = 0;
    let mut ties_split = 0;
    for seed in [194_501_u64, 194_502, 194_503, 194_504, 194_505, 194_506] {
        for limit in [1, 2, 3] {
            let mut rng = SplitMix64(seed * 10 + limit);
            let mut events = Events::new();
            for id in &ids {
                if rng.below(3) != 0 {
                    let e = event(rng.pick(&resources), rng.below(5), rng.pick(&names));
                    events.insert(id.clone(), e);
                }
            }
            // The rows of the binding at every read, and the rows read.
            let mut held: Vec<BTreeSet<Line>> = Vec::new();
            let mut read: Vec<Line> = Vec::new();
            let mut after: Option<(u64, String)> = None;
            for reads in 0.. {
                assert!(
                    reads < 400,
                    "seed {seed}, limit {limit}: the walk does not end"
                );
                let at = after.as_ref().map(|(at, id)| (*at, id.as_str()));
                let value = page(&plan, &events, &events_read("r1", 4, at, limit));
                let rows = binding(&events, "r1", 4);
                assert_eq!(total(&value), rows.len() as i128);
                held.push(rows.into_iter().collect());
                let got = lines(&value);
                if let (Some(last), Some(first)) = (read.last(), got.first()) {
                    if last.0 == first.0 {
                        ties_split += 1;
                    }
                }
                read.extend(got);
                after = next(&value);
                if after.is_none() {
                    break;
                }
                // Between the reads of the first part of the walk, a change or
                // two: a row put, one removed, or one moved in time.
                if reads < 12 {
                    for _ in 0..=rng.below(2) {
                        let id = ids
                            [usize::try_from(rng.below(ids.len() as u64)).expect("an index")]
                        .clone();
                        match rng.below(3) {
                            0 => {
                                events.remove(&id);
                            }
                            1 => {
                                let e = event(rng.pick(&resources), rng.below(5), rng.pick(&names));
                                events.insert(id, e);
                            }
                            _ => {
                                if let Some(e) = events.get_mut(&id) {
                                    e.at = rng.below(5);
                                }
                            }
                        }
                    }
                }
            }
            // The seek keys read are strictly ascending in the order.
            for pair in read.windows(2) {
                assert!(
                    (Reverse(pair[0].0), &pair[0].1) < (Reverse(pair[1].0), &pair[1].1),
                    "seed {seed}, limit {limit}: {:?} is read before {:?}",
                    pair[0],
                    pair[1]
                );
            }
            // A row of the binding at every read, unchanged, is read once.
            let mut unmoved = held[0].clone();
            for rows in &held[1..] {
                unmoved = unmoved.intersection(rows).cloned().collect();
            }
            for row in &unmoved {
                let times = read.iter().filter(|line| *line == row).count();
                assert_eq!(
                    times, 1,
                    "seed {seed}, limit {limit}: {row:?} is read {times} times"
                );
                unmoved_read += 1;
            }
        }
    }
    // The walks reach what the law is of: rows no change moves, and pages that
    // split rows tied on when they happened.
    assert!(unmoved_read >= 50, "{unmoved_read} unmoved rows read");
    assert!(ties_split >= 10, "{ties_split} pages split a tie");
}

#[test]
fn a_limit_past_the_bound_reads_the_bound() {
    let plan = reference_plan("resource_events.scxml");
    let events: Events = (0..120_u64)
        .map(|n| (format!("e{n:03}"), event("r1", n % 7, "read")))
        .collect();
    let whole = binding(&events, "r1", 10);
    assert_eq!(whole.len(), 120);
    for limit in [101, 1000, u64::MAX] {
        let value = page(&plan, &events, &events_read("r1", 10, None, limit));
        // The result's bound is event_page=100.
        assert_eq!(lines(&value), whole[..100], "limit {limit}");
        assert_eq!(total(&value), 120);
        let (at, id, _) = &whole[99];
        assert_eq!(next(&value), Some((*at, id.clone())));
    }
    // The rest is the next page.
    let (at, id, _) = &whole[99];
    let rest = page(
        &plan,
        &events,
        &events_read("r1", 10, Some((*at, id)), 1000),
    );
    assert_eq!(lines(&rest), whole[100..]);
    assert_eq!(next(&rest), None);
}

#[test]
fn a_limit_of_0_reads_no_row_and_counts_them() {
    let plan = reference_plan("resource_events.scxml");
    let events = audit();
    let value = page(&plan, &events, &events_read("r1", 6, None, 0));
    assert!(lines(&value).is_empty());
    assert_eq!(total(&value), 7);
    assert_eq!(next(&value), None);
    // After a key too, the count is of the binding's rows.
    let value = page(&plan, &events, &events_read("r1", 6, Some((5, "e02")), 0));
    assert!(lines(&value).is_empty());
    assert_eq!(total(&value), 7);
    assert_eq!(next(&value), None);
}

#[test]
fn a_page_of_a_group_is_sought_in_its_counts() {
    let plan = reference_plan("resource_names.scxml");
    let events = audit();
    // The names of r1's events, most first, then by the name.
    let expected: Vec<(String, i128)> = vec![
        ("read".into(), 3),
        ("close".into(), 2),
        ("open".into(), 2),
        ("write".into(), 1),
    ];
    let counts = |value: &Value| -> Vec<(String, i128)> {
        let Value::List(rows) = value.field("rows") else {
            panic!("a page holds its rows: {value:?}");
        };
        rows.iter()
            .map(|row| match (row.field("name"), row.field("seen")) {
                (Value::Text(name), Value::Int(seen)) => (name, seen),
                other => panic!("a row of the counts: {other:?}"),
            })
            .collect()
    };
    let read = |after: Option<(u32, &str)>, limit: u64| {
        json!({
            "params": {"resource": "r1"},
            "after": after.map(|(seen, name)| json!({"seen": seen, "name": name})),
            "limit": limit,
        })
    };
    let first = page(&plan, &events, &read(None, 2));
    assert_eq!(counts(&first), expected[..2]);
    assert_eq!(total(&first), 4);
    // The two names seen twice are split across the pages, told apart by name.
    assert_eq!(
        first.field("next"),
        Value::Record(vec![
            ("seen".to_string(), Value::Int(2)),
            ("name".to_string(), Value::Text("close".into())),
        ])
    );
    let second = page(&plan, &events, &read(Some((2, "close")), 2));
    assert_eq!(counts(&second), expected[2..]);
    assert_eq!(second.field("next"), Value::Absent);
    // Another resource's names are another binding's.
    let r2 = page(
        &plan,
        &events,
        &json!({"params": {"resource": "r2"}, "after": null, "limit": 10}),
    );
    assert_eq!(
        counts(&r2),
        [("open".to_string(), 1), ("read".to_string(), 1)]
    );
}

#[test]
fn the_generated_cases_are_answered_as_the_model_answers() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/conformance/view_page_cases.json");
    let cases: Json =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the cases read"))
            .expect("JSON");
    let cases = cases["cases"].as_array().expect("a list of cases");
    assert!(cases.len() >= 7, "{} cases", cases.len());
    let mut answered = 0;
    for case in cases {
        let view = case["view"].as_str().expect("a view");
        let plan = reference_plan(view);
        let mut events = Events::new();
        let steps = case["steps"].as_array().expect("steps");
        let values = case["values"].as_array().expect("values");
        assert_eq!(steps.len(), values.len());
        for (at, (step, expected)) in steps.iter().zip(values).enumerate() {
            if let Some(key) = step["remove"].as_str() {
                events.remove(key);
            } else {
                let put = &step["put"];
                let row = &put["row"];
                events.insert(
                    put["key"].as_str().expect("a key").to_string(),
                    event(
                        row["resource"].as_str().expect("a resource"),
                        row["at"].as_u64().expect("a time"),
                        row["name"].as_str().expect("a name"),
                    ),
                );
            }
            let value = page(&plan, &events, &step["read"]);
            assert_eq!(
                &encode(&value),
                expected,
                "{view}, seed {}, after step {at}",
                case["seed"]
            );
            answered += 1;
        }
    }
    assert!(answered >= 7 * 24, "{answered} pages");
}

#[test]
fn view_eval_reads_a_page_on_the_command_line_as_the_evaluator_does() {
    let document = fixture("resource_events.scxml");
    let tables_path = fixture("resource_events.tables.json");
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["view", "eval"])
        .arg(&document)
        .arg(&tables_path)
        .args([
            "--param",
            "resource=\"r1\"",
            "--param",
            "until=6",
            "--after",
            r#"{"at": 5, "id": "e02"}"#,
            "--page-limit",
            "2",
        ])
        .output()
        .expect("sce-codegen runs");
    assert!(
        ran.status.success(),
        "view eval: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed: Json = serde_json::from_slice(&ran.stdout).expect("the answer is JSON");
    let contents: Json =
        serde_json::from_str(&std::fs::read_to_string(&tables_path).expect("reads")).expect("JSON");
    let plan = reference_plan("resource_events.scxml");
    let input = input_from_json(&plan, &contents).expect("the tables read");
    let read = page_read_from_json(&plan, &events_read("r1", 6, Some((5, "e02")), 2))
        .expect("the read reads");
    let value = &evaluate_page(&plan, &input, &read).expect("the page is answered")[0];
    assert_eq!(printed["value"], encode(value));
    assert_eq!(
        printed["value"]["rows"].as_array().map(Vec::len),
        Some(2),
        "{printed}"
    );

    // A parameter is a value of a page's read: without a limit it is refused.
    let refused = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["view", "eval"])
        .arg(&document)
        .arg(&tables_path)
        .args(["--param", "resource=\"r1\""])
        .output()
        .expect("sce-codegen runs");
    assert!(!refused.status.success());
}
