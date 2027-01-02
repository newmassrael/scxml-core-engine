// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view is answered by its plan (docs/adr/0151, step 3 of its order of work):
//! the reference evaluator, over the plan the build makes, keeps the laws of
//! the record, each held here by a property the test states of its own, not by
//! the evaluator's code:
//!
//! - a join is the product of what the viewer may read, filtered by its
//!   condition, a left row with no match kept once with its right side absent;
//! - a count is the rows of its group, and a nest's total the same;
//! - the order is D2's comparison for every type: -0 before +0, the NaN after
//!   the positive infinity, a text by its code points, an absent value where
//!   the order puts it, and rows that tie told apart by the result's key;
//! - a cut keeps the count of every row as total;
//! - a floating sum is the exact sum rounded once, whatever the order of its
//!   terms, and a sum of decimals their exact sum (docs/adr/0162, D11);
//! - decimals of two scales are joined, grouped and ordered by the numbers they
//!   denote (docs/adr/0162, D2);
//! - the cases `tests/forge/conformance/gen_cases.py` writes from its recorded
//!   seeds (an independent model, `view_model.py`) are answered as the model
//!   answers them, after every change;
//! - `sce-codegen view eval` answers a view on the command line as the
//!   evaluator does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_view_reference::types::encode;
use sce_view_reference::{
    answer_json, evaluate, evaluate_page, input_from_json, readable, PageRead, Plan, Value,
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

/// The value of `plan` over the contents `contents`, one per viewer kept.
fn answer(plan: &Plan, contents: &Json) -> Vec<Value> {
    let input = input_from_json(plan, contents).expect("the contents read");
    evaluate(plan, &input).expect("the view is answered")
}

/// The rows of a value.
fn rows(value: &Value) -> Vec<Value> {
    match value.field("rows") {
        Value::List(rows) => rows,
        other => panic!("a value holds its rows, not {other:?}"),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn task(project: u64, open: bool, due: u64, title: &str, hours: Json, at: u64) -> Json {
    json!({"project": project, "assignee": 1, "open": open, "due": due, "title": title,
           "points": 1, "hours": hours, "relations_at": at})
}

/// Tasks, projects and the relations of three people: person 1 views projects
/// 1 and 2 directly; person 2 is a member of group 1, which views project 1;
/// person 3 edits project 1 and is banned from it. Project 2 was written under
/// relations past the position they were followed to, so nobody may read it yet.
fn contents() -> Json {
    let tuple = |ot: &str, oi: u64, r: &str, st: &str, si: u64, sr: &str| {
        json!({"key": {"object_type": ot, "object_id": oi, "relation": r,
                       "subject_type": st, "subject_id": si, "subject_relation": sr}})
    };
    json!({
        "tables": {
            "tasks": [
                {"key": 1, "row": task(1, true, 4, "plan", json!(0.5), 0)},
                {"key": 2, "row": task(2, true, 2, "build", json!(1.0), 0)},
                {"key": 3, "row": task(9, true, 1, "test", json!(1.5), 0)},
                {"key": 4, "row": task(1, true, 3, "ship", json!(2.0), 0)},
                {"key": 5, "row": task(1, false, 0, "write", json!(2.5), 0)},
            ],
            "projects": [
                {"key": 1, "row": {"title": "alpha", "relations_at": 3}},
                {"key": 2, "row": {"title": "beta", "relations_at": 20}},
            ],
            "people": [
                {"key": 1, "row": {"name": "Ann"}},
            ],
            "Access.tuples": [
                tuple("project", 1, "viewer", "person", 1, ""),
                tuple("project", 2, "viewer", "person", 1, ""),
                tuple("group", 1, "member", "person", 2, ""),
                tuple("project", 1, "viewer", "group", 1, "member"),
                tuple("project", 1, "editor", "person", 3, ""),
                tuple("project", 1, "banned", "person", 3, ""),
            ],
        },
        "viewers": [1, 2, 3],
        "followed": {"Access": 10},
    })
}

#[test]
fn a_join_is_the_filtered_product() {
    let plan = reference_plan("task_projects.scxml");
    let contents = contents();
    let input = input_from_json(&plan, &contents).expect("the contents read");
    let read = readable(&plan, &input).expect("what each viewer reads");
    let values = evaluate(&plan, &input).expect("the view is answered");
    for (k, value) in values.iter().enumerate() {
        // The product of the tasks and the projects viewer k may read, each task
        // with the projects whose key is its project, alone where none is.
        let mut expected = Vec::new();
        for t in &read[k]["tasks"] {
            let matched: Vec<&Value> = read[k]["projects"]
                .iter()
                .filter(|p| p.field("key") == t.field("row").field("project"))
                .collect();
            let project =
                |p: Option<&&Value>| p.map_or(Value::Absent, |p| p.field("row").field("title"));
            if matched.is_empty() {
                expected.push((t.field("key"), project(None)));
            }
            for p in &matched {
                expected.push((t.field("key"), project(Some(p))));
            }
        }
        expected.sort();
        let got: Vec<(Value, Value)> = rows(value)
            .iter()
            .map(|row| (row.field("task"), row.field("project")))
            .collect();
        assert_eq!(got, expected, "viewer {}", k + 1);
        assert_eq!(value.field("total"), Value::Int(expected.len() as i128));
    }
    // Person 1 and person 2 (through its group) read project 1; nobody reads
    // project 2 yet, and person 3 is banned from project 1.
    let titled = |k: usize| -> Vec<Value> {
        rows(&values[k])
            .iter()
            .map(|r| r.field("project"))
            .collect()
    };
    let alpha = Value::Text("alpha".into());
    assert_eq!(
        titled(0),
        [
            alpha.clone(),
            Value::Absent,
            Value::Absent,
            alpha.clone(),
            alpha.clone()
        ]
    );
    assert_eq!(titled(1), titled(0));
    assert!(titled(2).iter().all(|title| !title.is_present()));
}

#[test]
fn a_count_is_the_rows_of_its_group() {
    let plan = reference_plan("board.scxml");
    let contents = contents();
    let input = input_from_json(&plan, &contents).expect("the contents read");
    let read = readable(&plan, &input).expect("what each viewer reads");
    let values = evaluate(&plan, &input).expect("the view is answered");
    for (k, value) in values.iter().enumerate() {
        // The open tasks viewer k may read whose project it may read, by project.
        let projects: Vec<Value> = read[k]["projects"].iter().map(|p| p.field("key")).collect();
        let mut open: BTreeMap<Value, i128> = BTreeMap::new();
        for t in &read[k]["tasks"] {
            let project = t.field("row").field("project");
            if t.field("row").field("open") == Value::Bool(true) && projects.contains(&project) {
                *open.entry(project).or_default() += 1;
            }
        }
        let got: BTreeMap<Value, i128> = rows(value)
            .iter()
            .map(|row| {
                let Value::Int(count) = row.field("open") else {
                    panic!("a count is an integer: {row:?}");
                };
                // A nest's total is its group's rows too.
                assert_eq!(row.field("next").field("total"), Value::Int(count));
                (row.field("project"), count)
            })
            .collect();
        assert_eq!(got, open, "viewer {}", k + 1);
        assert_eq!(value.field("total"), Value::Int(open.len() as i128));
    }
    // Person 1 reads project 1 and its two open tasks; the nest holds them by
    // when they are due.
    let first = &rows(&values[0])[0];
    assert_eq!(first.field("open"), Value::Int(2));
    let next: Vec<Value> = match first.field("next").field("rows") {
        Value::List(lines) => lines.iter().map(|line| line.field("title")).collect(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        next,
        [Value::Text("ship".into()), Value::Text("plan".into())]
    );
}

#[test]
fn the_order_is_d2s_for_every_type() {
    // Floating numbers by totalOrder: -0 before +0, the NaN after +inf.
    let plan = reference_plan("ordered_reals.scxml");
    let xs = [
        json!(1.0),
        json!("-0"),
        json!("nan"),
        json!("-inf"),
        json!(0.0),
        json!("inf"),
        json!(-1.0),
    ];
    let samples: Vec<Json> = xs
        .iter()
        .enumerate()
        .map(|(at, x)| json!({"key": at + 1, "row": {"x": x}}))
        .collect();
    let value = &answer(&plan, &json!({"tables": {"samples": samples}}))[0];
    let ids: Vec<Value> = rows(value).iter().map(|r| r.field("id")).collect();
    let expected: Vec<Value> = [4, 7, 2, 5, 1, 6, 3]
        .iter()
        .map(|n| Value::Int(*n))
        .collect();
    assert_eq!(ids, expected);
    // The signed zero and the NaN keep their one form.
    let xs: Vec<String> = rows(value)
        .iter()
        .map(|r| hex(&r.field("x").cbor()))
        .collect();
    assert_eq!(
        xs,
        ["f9fc00", "f9bc00", "f98000", "f90000", "f93c00", "f97c00", "f97e00"]
    );

    // A text by its code points, and an absent value last where the order says
    // absent last.
    let plan = reference_plan("absent_last.scxml");
    let names = ["anna", "Zoe", "\u{c9}mile"];
    let people: Vec<Json> = names
        .iter()
        .enumerate()
        .map(|(at, name)| json!({"key": at + 1, "row": {"name": name}}))
        .collect();
    let tasks: Vec<Json> = [1, 2, 3, 9]
        .iter()
        .enumerate()
        .map(|(at, who)| {
            let mut row = task(1, true, 1, "t", json!(0.0), 0);
            row["assignee"] = json!(who);
            json!({"key": at + 1, "row": row})
        })
        .collect();
    let value = &answer(
        &plan,
        &json!({"tables": {"tasks": tasks, "people": people}}),
    )[0];
    let order: Vec<Value> = rows(value).iter().map(|r| r.field("task")).collect();
    let expected: Vec<Value> = [2, 1, 3, 4].iter().map(|n| Value::Int(*n)).collect();
    assert_eq!(order, expected);
    assert!(!rows(value)[3].field("assignee").is_present());
}

#[test]
fn a_cut_keeps_total_and_rows_that_tie_are_told_apart_by_the_key() {
    let plan = reference_plan("top_tasks.scxml");
    let contents: Json = serde_json::from_str(
        &std::fs::read_to_string(fixture("top_tasks.tables.json")).expect("reads"),
    )
    .expect("JSON");
    let value = &answer(&plan, &contents)[0];
    let tasks: Vec<Value> = rows(value).iter().map(|r| r.field("task")).collect();
    // Due 0, then the two due 1 by their keys; five tasks in all.
    let expected: Vec<Value> = [4, 2, 3].iter().map(|n| Value::Int(*n)).collect();
    assert_eq!(tasks, expected);
    assert_eq!(value.field("total"), Value::Int(5));
}

#[test]
fn a_floating_sum_is_the_exact_sum_rounded_once() {
    let plan = reference_plan("floating_hours.scxml");
    let big = f64::from(1e30f32);
    let tasks = |order: [u64; 3]| -> Json {
        let hours = [json!(big), json!(1.0), json!(-big)];
        let mut rows: Vec<Json> = order
            .iter()
            .zip(hours)
            .map(|(key, hours)| json!({"key": key, "row": task(1, true, 1, "a", hours, 0)}))
            .collect();
        rows.push(json!({"key": 10, "row": task(2, true, 1, "b", json!(0.0), 0)}));
        rows.push(json!({"key": 11, "row": task(2, true, 1, "c", json!("-0"), 0)}));
        rows.push(json!({"key": 12, "row": task(3, true, 1, "d", json!(1.0), 0)}));
        rows.push(json!({"key": 13, "row": task(3, true, 1, "e", json!("nan"), 0)}));
        json!({"tables": {"tasks": rows}})
    };
    let value = &answer(&plan, &tasks([1, 2, 3]))[0];
    let by_project: BTreeMap<Value, Value> = rows(value)
        .iter()
        .map(|r| (r.field("project"), r.clone()))
        .collect();
    let one = &by_project[&Value::Int(1)];
    // Rounded at each addition, 1e30 + 1 - 1e30 is 0; kept exactly, it is 1.
    assert_eq!((big + 1.0) - big, 0.0);
    assert_eq!(
        hex(&one.field("hours").cbor()),
        hex(&Value::f64(1.0).cbor())
    );
    assert_eq!(one.field("fewest").cbor(), Value::f32(-1e30).cbor());
    assert_eq!(one.field("most").cbor(), Value::f32(1e30).cbor());
    // An exact zero is +0; -0 is the fewest by totalOrder.
    let zero = &by_project[&Value::Int(2)];
    assert_eq!(hex(&zero.field("hours").cbor()), "f90000");
    assert_eq!(hex(&zero.field("fewest").cbor()), "f98000");
    assert_eq!(hex(&zero.field("most").cbor()), "f90000");
    // A NaN among the terms is the sum, and the most.
    let nan = &by_project[&Value::Int(3)];
    assert_eq!(hex(&nan.field("hours").cbor()), "f97e00");
    assert_eq!(hex(&nan.field("most").cbor()), "f97e00");
    // The most hours first by totalOrder: the NaN, then 1, then 0.
    let order: Vec<Value> = rows(value).iter().map(|r| r.field("project")).collect();
    assert_eq!(order, [Value::Int(3), Value::Int(1), Value::Int(2)]);
    // The terms in any order are one sum.
    for keys in [[3, 2, 1], [2, 3, 1], [1, 3, 2]] {
        assert_eq!(answer(&plan, &tasks(keys))[0].cbor(), value.cbor());
    }
}

/// A decimal as the contents write it and as a value holds it.
fn decimal(coefficient: i128, scale: u8) -> Value {
    Value::Decimal { coefficient, scale }
}

/// A value with the scale a comparison of decimals leaves out.
fn exactly(value: &Value) -> (i128, u8) {
    match value {
        Value::Decimal { coefficient, scale } => (*coefficient, *scale),
        other => panic!("{other:?} is no decimal"),
    }
}

/// docs/adr/0162, D11: a sum of decimals is the sum of their coefficients at the scale
/// of its field, whatever the order of its terms, an absent one adding nothing; a
/// minimum and a maximum are of the numbers, each at the scale of its field. Red if a
/// term is added at another scale, or if the sum passes through a floating number:
/// 0.1 + 0.2 - 0.3 is not 0 of one.
#[test]
fn a_decimal_sum_is_exact_whatever_the_order_of_its_terms() {
    assert_ne!(0.1 + 0.2 - 0.3, 0.0);
    let plan = reference_plan("shop_totals.scxml");
    let sales = |order: [u64; 5]| -> Json {
        let sales = [
            (1, "0.10", 1, json!("0.30")),
            (1, "0.20", 1, Json::Null),
            (1, "-0.30", 1, json!("0.03")),
            (2, "9999999.99", 65535, Json::Null),
            (2, "0.01", 3, Json::Null),
        ];
        let rows: Vec<Json> = order
            .iter()
            .zip(sales)
            .map(|(key, (shop, price, pieces, off))| {
                json!({"key": key, "row": {"shop": shop, "price": price, "pieces": pieces, "off": off}})
            })
            .collect();
        json!({"tables": {"sales": rows}})
    };
    let value = &answer(&plan, &sales([1, 2, 3, 4, 5]))[0];
    let of = |row: &Value, name: &str| exactly(&row.field(name));
    let held = rows(value);
    // The shop that took most first.
    assert_eq!(held[0].field("shop"), Value::Int(2));
    assert_eq!(of(&held[0], "total"), (999_999_999 * 65_535 + 3, 2));
    assert_eq!(of(&held[0], "off"), (0, 2));
    assert_eq!(of(&held[0], "least"), (1, 2));
    assert_eq!(of(&held[0], "most"), (99_999_999_900, 4));
    assert_eq!(held[1].field("shop"), Value::Int(1));
    assert_eq!(of(&held[1], "total"), (0, 2));
    assert_eq!(of(&held[1], "off"), (33, 2));
    assert_eq!(of(&held[1], "least"), (-30, 2));
    assert_eq!(of(&held[1], "most"), (2000, 4));
    for keys in [[5, 4, 3, 2, 1], [2, 5, 1, 3, 4], [3, 1, 2, 5, 4]] {
        assert_eq!(answer(&plan, &sales(keys))[0].cbor(), value.cbor());
    }
}

/// docs/adr/0162, D2: a join of two columns of two scales relates the numbers they
/// denote, a condition and an order the same, and a product is rounded once in the mode
/// it names. Red if two decimals are compared by their coefficients: 1.250 is then the
/// price 12.50 of no sale.
#[test]
fn decimals_of_two_scales_are_related_by_their_numbers() {
    let plan = reference_plan("sale_fees.scxml");
    let sale = |key: u64, price: &str, off: Json| json!({"key": key, "row": {"shop": 1, "price": price, "pieces": 1, "off": off}});
    let contents = json!({"tables": {
        "sales": [
            sale(1, "1.25", Json::Null),
            sale(2, "12.50", json!("12.00")),
            sale(3, "0.12", Json::Null),
            sale(4, "0.13", Json::Null),
            sale(5, "7.00", Json::Null),
            sale(6, "1.25", json!("0.25")),
        ],
        "rates": [
            {"key": 1, "row": {"price": "1.250", "rate": "0.1000"}},
            {"key": 2, "row": {"price": "12.500", "rate": "0.0100"}},
            {"key": 3, "row": {"price": "0.120", "rate": "0.1000"}},
            {"key": 4, "row": {"price": "0.130", "rate": "0.5000"}},
            {"key": 5, "row": {"price": "7.001", "rate": "0.1000"}},
        ],
    }});
    let value = &answer(&plan, &contents)[0];
    // 7.00 is not 7.001, and 0.12 is no more than 0.125; the fourth row is cut.
    assert_eq!(value.field("total"), Value::Int(4));
    let got: Vec<(Value, (i128, u8), (i128, u8))> = rows(value)
        .iter()
        .map(|row| {
            (
                row.field("sale"),
                exactly(&row.field("fee")),
                exactly(&row.field("left")),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            // 0.125 is a tie, which goes to the even cent.
            (Value::Int(1), (12, 2), (125, 2)),
            (Value::Int(6), (12, 2), (100, 2)),
            (Value::Int(2), (12, 2), (50, 2)),
        ]
    );
}

/// docs/adr/0162, D2: a group of a price is known by the number it is, and its key is
/// that number in the type the result declares for it.
#[test]
fn a_decimal_is_the_key_of_its_group() {
    let plan = reference_plan("price_counts.scxml");
    let sales: Vec<Json> = ["2.50", "-0.10", "2.50", "0.00", "10.00"]
        .iter()
        .enumerate()
        .map(|(at, price)| {
            json!({"key": at, "row": {"shop": 1, "price": price, "pieces": 1, "off": null}})
        })
        .collect();
    let value = &answer(&plan, &json!({"tables": {"sales": sales}}))[0];
    let got: Vec<((i128, u8), Value)> = rows(value)
        .iter()
        .map(|row| (exactly(&row.field("price")), row.field("sales")))
        .collect();
    assert_eq!(
        got,
        [
            ((-100, 3), Value::Int(1)),
            ((0, 3), Value::Int(1)),
            ((2_500, 3), Value::Int(2)),
            ((10_000, 3), Value::Int(1)),
        ]
    );
    assert_eq!(rows(value)[2].field("price"), decimal(25, 1));
}

#[test]
fn the_generated_cases_are_answered_as_the_model_answers() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/conformance/view_cases.json");
    let cases: Json =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the cases read"))
            .expect("JSON");
    let cases = cases["cases"].as_array().expect("a list of cases");
    assert!(cases.len() >= 7, "{} cases", cases.len());
    let mut answered = 0;
    for case in cases {
        let view = case["view"].as_str().expect("a view");
        let plan = reference_plan(view);
        let mut tasks: BTreeMap<u64, Json> = BTreeMap::new();
        let steps = case["steps"].as_array().expect("steps");
        let values = case["values"].as_array().expect("values");
        assert_eq!(steps.len(), values.len());
        for (at, (step, expected)) in steps.iter().zip(values).enumerate() {
            if let Some(key) = step["remove"].as_u64() {
                tasks.remove(&key);
            } else {
                let put = &step["put"];
                tasks.insert(put["key"].as_u64().expect("a key"), put["row"].clone());
            }
            let rows: Vec<Json> = tasks
                .iter()
                .map(|(key, row)| json!({"key": key, "row": row}))
                .collect();
            let value = &answer(&plan, &json!({"tables": {"tasks": rows}}))[0];
            assert_eq!(
                &encode(value),
                expected,
                "{view}, seed {}, after step {at}",
                case["seed"]
            );
            answered += 1;
        }
    }
    assert!(answered >= 7 * 24, "{answered} values");
}

/// docs/adr/0194, the amendment of 2026-12-27, A2: a viewer of one of several kinds is
/// given as its kind and its identity, of the type a tuple's subject is, and answered
/// as that. Red if a principal is answered as another of its identity, or one of a kind
/// the view does not name is answered.
#[test]
fn a_viewer_of_one_of_several_kinds_is_given_with_its_kind() {
    let plan = reference_plan("principal_tasks.scxml");
    let reader = |title: &str, kind: &str, id: &str| {
        json!({"key": {"object_type": "title", "object_id": title, "relation": "reader",
                       "subject_type": kind, "subject_id": id, "subject_relation": ""}})
    };
    let task = |key: u64, title: &str| {
        json!({"key": key, "row": {"project": 1, "assignee": 1, "open": true, "due": key,
                                   "title": title, "points": 1, "hours": 1.0,
                                   "relations_at": 0}})
    };
    let contents = |viewers: Json| {
        json!({
            "tables": {
                "tasks": [task(1, "plan"), task(2, "bill"), task(3, "news")],
                "Access.tuples": [reader("plan", "user", "ann"), reader("bill", "license", "ann"),
                                  reader("bill", "person", "bob"), reader("news", "everyone", "")],
            },
            "viewers": viewers,
        })
    };
    let ann = |kind: &str| json!({"kind": kind, "id": "ann"});
    let contents_of_ann = contents(json!([ann("user"), ann("license")]));
    let input = input_from_json(&plan, &contents_of_ann).expect("the viewers read");
    let read = PageRead {
        limit: 9,
        ..PageRead::default()
    };
    let pages = evaluate_page(&plan, &input, &read).expect("the pages are answered");
    let keys: Vec<Vec<Value>> = pages
        .iter()
        .map(|page| rows(page).iter().map(|row| row.field("task")).collect())
        .collect();
    assert_eq!(
        keys,
        [
            vec![Value::Int(1), Value::Int(3)],
            vec![Value::Int(2), Value::Int(3)]
        ]
    );
    let printed = answer_json(&plan, &input, &pages);
    assert_eq!(printed[0]["viewer"], ann("user"));

    for viewer in [
        ann("person"),
        json!("ann"),
        json!({"kind": "user", "id": 7}),
    ] {
        assert!(
            input_from_json(&plan, &contents(json!([viewer]))).is_err(),
            "{viewer}"
        );
    }
}

#[test]
fn view_eval_answers_a_view_on_the_command_line_as_the_evaluator_does() {
    let document = fixture("top_tasks.scxml");
    let tables = fixture("top_tasks.tables.json");
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["view", "eval"])
        .arg(&document)
        .arg(&tables)
        .output()
        .expect("sce-codegen runs");
    assert!(
        ran.status.success(),
        "view eval: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed: Json = serde_json::from_slice(&ran.stdout).expect("the answer is JSON");
    let plan = reference_plan("top_tasks.scxml");
    let contents: Json =
        serde_json::from_str(&std::fs::read_to_string(&tables).expect("reads")).expect("JSON");
    let value = &answer(&plan, &contents)[0];
    assert_eq!(printed["value"], encode(value));
    assert_eq!(printed["cbor"], json!(hex(&value.cbor())));
}
