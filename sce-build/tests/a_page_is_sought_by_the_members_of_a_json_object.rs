// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A page of the rows whose JSON object has the members a read names (docs/adr/0194,
//! the amendment of 2026-12-31): a conjunct `contains(col, $p)` is taken out of its
//! where, and the plan carries the object from one row to one row and states how many
//! rows a read looks at (B1 and B2); every document that asks what no such page
//! answers is refused by its code; and the reference evaluator answers a read as the
//! sentences of B2 say it, which each test here states of its own rows, and as the
//! independent model of `tests/forge/conformance/view_model.py` does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::forge::view::plan::{
    carried_column, Operator, ParameterRole, PlanBody, PlanBound, PlanDefect, PlanPage, QueryPlan,
    ViewPlan,
};
use sce_build::DocumentLabel;
use sce_view_reference::types::encode;
use sce_view_reference::{
    arranged_page, evaluate_page, input_from_json, page_read_from_json, Plan, Value,
};
use serde_json::{json, Value as Json};

const VIEW: &str = "labelled_entries.scxml";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The plan of `text`, read as the document at `path` is.
fn read_text(text: &str, path: &Path) -> Result<ViewPlan, Box<Located<ForgeError>>> {
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: "labelled_entries",
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(text, label)
        .map_err(Box::new)?
        .expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    view::plan(&parsed, dir, &document)
        .map(|plan| plan.expect("a view document has a plan"))
        .map_err(Box::new)
}

/// `text` with `from`, which it holds once, written `to`.
fn with(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "the text holds {from} once");
    text.replace(from, to)
}

/// The plan of the view with each of `changes` made in turn, and each of `others`,
/// a document it imports by its name, changed so too.
fn planned(
    changes: &[(&str, &str)],
    others: &[(&str, &str, &str)],
) -> Result<ViewPlan, Box<Located<ForgeError>>> {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    for name in [
        "entry.scxml",
        "entry_line.scxml",
        "entry_after.scxml",
        "entry_page.scxml",
    ] {
        let mut text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
        for (_, from, to) in others.iter().filter(|(of, _, _)| *of == name) {
            text = with(&text, from, to);
        }
        std::fs::write(dir.path().join(name), text).expect("the document is written");
    }
    let mut text = std::fs::read_to_string(fixture(VIEW)).expect("the fixture reads");
    for (from, to) in changes {
        text = with(&text, from, to);
    }
    read_text(&text, &dir.path().join(VIEW))
}

/// The code and the sentence the view so changed is refused by.
fn refused(changes: &[(&str, &str)], others: &[(&str, &str, &str)]) -> (DiagnosticCode, String) {
    match planned(changes, others) {
        Ok(_) => panic!("a refusal was expected of {changes:?}, {others:?}"),
        Err(refusal) => (
            refusal.error.to_diagnostics()[0].code,
            refusal.error.to_string(),
        ),
    }
}

fn query(plan: &ViewPlan) -> &QueryPlan {
    match &plan.body {
        PlanBody::Query(query) => query,
        PlanBody::Relations(_) => panic!("{} is a query", plan.view),
    }
}

fn query_mut(plan: &mut ViewPlan) -> &mut QueryPlan {
    match &mut plan.body {
        PlanBody::Query(query) => query,
        PlanBody::Relations(_) => panic!("a query"),
    }
}

/// The search is carried by the select as a column of its own, after the lookup's,
/// and keys neither the order nor the result: a page is sought without it, and what
/// the view keeps of the members is a part of its state.
#[test]
fn the_object_searched_is_carried_and_keys_nothing() {
    let plan = planned(&[], &[]).expect("the view is planned");
    assert_eq!(plan.verify(), Ok(()));
    let query = query(&plan);
    let roles: Vec<(&str, &ParameterRole)> = query
        .parameters
        .iter()
        .map(|parameter| (parameter.name.as_str(), &parameter.role))
        .collect();
    let carried = |name: &str| carried_column(name);
    assert_eq!(
        roles,
        [
            (
                "environment",
                &ParameterRole::Lookup {
                    carried: carried("environment")
                }
            ),
            (
                "labels",
                &ParameterRole::Contains {
                    carried: carried("labels")
                }
            ),
        ]
    );
    let labels = &query.parameters[1];
    assert_eq!(labels.ty, "json_object[128, depth 3, members 8]");
    assert_eq!(labels.column.text, "e.row.labels");
    // Both conjuncts are taken out of the where, so there is none.
    let shape: Vec<&Operator> = query.operators.iter().map(|node| &node.op).collect();
    let [Operator::Scan { .. }, Operator::Filter { .. }, Operator::Select { fields, .. }, Operator::Order { by, .. }] =
        shape.as_slice()
    else {
        panic!("a scan, its filter, a select and an order: {shape:?}");
    };
    let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(
        names,
        ["_param_environment", "_param_labels", "id", "at", "labels"]
    );
    let keys: Vec<&str> = by.iter().map(|key| key.expr.text.as_str()).collect();
    assert_eq!(keys, ["_param_environment", "at", "id"]);
    assert_eq!(query.operators[3].key, ["_param_environment", "id"]);
    assert_eq!(
        query.page,
        Some(PlanPage {
            record: "EntryPage".into(),
            after: "EntryAfter".into(),
            fixed: 1,
            written: 1,
            examines: Some(PlanBound {
                name: Some("entries_examined".into()),
                max: 2,
            }),
        })
    );
    let kept: Vec<(&str, u128)> = query
        .state
        .iter()
        .map(|part| (part.part.as_str(), part.size.most()))
        .collect();
    assert_eq!(
        kept,
        [
            ("table entries", 100_000),
            ("result", 100_000),
            ("members", 600_000)
        ]
    );
}

/// The plan's own check of a search (`ViewPlan::verify`): each plan the build does not
/// make is named.
#[test]
fn a_plan_that_breaks_the_rule_of_a_search_is_not_one_the_build_makes() {
    let broken = |change: &dyn Fn(&mut QueryPlan)| {
        let mut plan = planned(&[], &[]).expect("the view is planned");
        change(query_mut(&mut plan));
        plan.verify().expect_err("the plan is refused")
    };
    let labels = || "labels".to_string();
    assert_eq!(
        broken(&|query| {
            let Operator::Select { fields, .. } = &mut query.operators[2].op else {
                panic!("operator 2 is the select");
            };
            fields.retain(|field| field.name != "_param_labels");
        }),
        PlanDefect::SearchNotCarried {
            name: labels(),
            at: 2
        }
    );
    assert_eq!(
        broken(&|query| query.page.as_mut().expect("a page").examines = None),
        PlanDefect::SearchWithoutItsBound
    );
    assert_eq!(
        broken(&|query| query
            .parameters
            .retain(|parameter| parameter.name != "labels")),
        PlanDefect::SearchWithoutItsBound
    );
    assert_eq!(
        broken(&|query| {
            let second = query.parameters[1].clone();
            query.parameters.push(second);
        }),
        PlanDefect::SecondSearch { name: labels() }
    );
}

const SEARCH: &str = "contains(e.row.labels, $labels)";
const ASKED: &str = "type=\"json_object[128, depth 3, members 8]\"";

/// B1: each conjunct that is no search a page answers is refused where it stands.
#[test]
fn a_search_no_page_answers_is_refused_as_one_not_keyed() {
    for (to, says) in [
        // The parameter's members are sought in the row's, and not the other way.
        (
            "contains($labels, e.row.labels)",
            "neither a lookup `col === $p`, a seek bound nor a search",
        ),
        (
            "contains(e.row.labels, $labels, 1)",
            "neither a lookup `col === $p`, a seek bound nor a search",
        ),
        (
            "member(e.row.labels, $labels)",
            "neither a lookup `col === $p`, a seek bound nor a search",
        ),
        ("!contains(e.row.labels, $labels)", "neither a lookup"),
        (
            "contains(e.row.labels, $labels) &amp;&amp; contains(e.row.labels, $labels)",
            "stands in a second conjunct",
        ),
        (
            "contains(e.row.nothing, $labels)",
            "no column of a relation",
        ),
    ] {
        let (code, said) = refused(&[(SEARCH, to)], &[]);
        assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed, "{said}");
        assert!(said.contains(says), "{to}: {said}");
    }
}

/// B1: a view searches one object of a row.
#[test]
fn a_second_search_of_a_view_is_refused() {
    let (code, said) = refused(
        &[
            (
                "  <sce:table",
                "  <sce:param name=\"others\" type=\"json_object[128, depth 2, members 8]\"/>\n  <sce:table",
            ),
            (
                SEARCH,
                "contains(e.row.labels, $labels) &amp;&amp; contains(e.row.labels, $others)",
            ),
        ],
        &[],
    );
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed, "{said}");
    assert!(
        said.contains("the parameter 'others'") && said.contains("the parameter 'labels' stands"),
        "{said}"
    );
}

/// B1: whether a row without an object has every member of `{}` has two answers, so
/// an object that may be absent is not searched.
#[test]
fn an_object_that_may_be_absent_is_not_searched() {
    let labels = "sce:type=\"json_object[256, depth 3, members 6]\"";
    let optional = "sce:type=\"optional&lt;json_object[256, depth 3, members 6]&gt;\"";
    let (code, said) = refused(
        &[],
        &[
            ("entry.scxml", labels, optional),
            ("entry_line.scxml", labels, optional),
        ],
    );
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed, "{said}");
    assert!(said.contains("has two answers"), "{said}");
}

/// B1: a row of a group is made of several, whose objects are of none of them.
#[test]
fn a_search_before_a_group_is_refused() {
    let (code, said) = refused(
        &[
            ("<sce:select>", "<sce:group by=\"e.key, e.row.at\">"),
            ("</sce:select>", "</sce:group>"),
        ],
        &[],
    );
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed, "{said}");
    assert!(said.contains("a <sce:group> follows it"), "{said}");
}

/// B1: `$p` is an object of at most 8 members, no deeper than its column's.
#[test]
fn a_parameter_that_is_no_such_object_is_refused_by_its_type() {
    for (ty, says) in [
        (
            "type=\"string[64]\"",
            "a JSON object of no schema has the members",
        ),
        (
            "type=\"json_object[128, depth 2, members 9]\"",
            "at most 8 members",
        ),
        (
            "type=\"json_object[128, depth 4, members 8]\"",
            "one deeper than the column's",
        ),
    ] {
        let (code, said) = refused(&[(ASKED, ty)], &[]);
        assert_eq!(code, DiagnosticCode::ViewParameterTypeMismatch, "{said}");
        assert!(said.contains(says), "{ty}: {said}");
    }
    // The column is one too.
    let (code, said) = refused(&[(SEARCH, "contains(e.row.at, $labels)")], &[]);
    assert_eq!(code, DiagnosticCode::ViewParameterTypeMismatch, "{said}");
    assert!(
        said.contains("`e.row.at` it stands against is uint64"),
        "{said}"
    );
    // No deeper than the column, and at the most members, it is one.
    planned(
        &[(ASKED, "type=\"json_object[128, depth 1, members 8]\"")],
        &[],
    )
    .expect("the view is planned");
}

/// B2: the page states how many rows a read looks at exactly where there is a search,
/// and its record holds no count.
#[test]
fn a_page_of_a_search_states_its_bound_and_no_total() {
    let examines = " examines=\"entries_examined=2\"";
    let (code, said) = refused(&[(examines, "")], &[]);
    assert_eq!(code, DiagnosticCode::ViewPageMismatch, "{said}");
    assert!(said.contains("its page states no `examines`"), "{said}");

    // Without the search the same page is refused for the bound.
    let (code, said) = refused(
        &[
            (&format!(" &amp;&amp; {SEARCH}"), ""),
            (&format!("  <sce:param name=\"labels\" {ASKED}/>\n"), ""),
        ],
        &[],
    );
    assert_eq!(code, DiagnosticCode::ViewPageMismatch, "{said}");
    assert!(
        said.contains("searches the members of no JSON object"),
        "{said}"
    );

    let next = "    <data id=\"next\"";
    let total =
        format!("    <data id=\"total\" sce:type=\"uint32\" sce:direction=\"in\"/>\n{next}");
    let (code, said) = refused(&[], &[("entry_page.scxml", next, &total)]);
    assert_eq!(code, DiagnosticCode::ViewPageMismatch, "{said}");
    assert!(said.contains("a record of two fields"), "{said}");

    let (code, said) = refused(&[(examines, " examines=\"0\"")], &[]);
    assert_eq!(
        code,
        DiagnosticCode::ValidationAttributeRuleViolated,
        "{said}"
    );
    assert!(said.contains("a count from 1 to"), "{said}");
}

/// The view's plan in the reference evaluator's form, with `examines` in its place.
fn reference(examines: u32) -> Plan {
    let written = format!(" examines=\"entries_examined={examines}\"");
    let plan = planned(&[(" examines=\"entries_examined=2\"", &written)], &[])
        .expect("the view is planned");
    view::reference::plan(&plan).expect("the plan is lowered")
}

/// The page `read` of `plan` over `tables`, by the meaning of the query and as the
/// arrangement answers it (T3).
fn page(plan: &Plan, tables: &Json, read: &Json) -> Json {
    let input = input_from_json(plan, tables).expect("the tables read");
    let read = page_read_from_json(plan, read).expect("the read reads");
    let pages = evaluate_page(plan, &input, &read).expect("the page is answered");
    let arranged = arranged_page(plan, &input, &read).expect("the arrangement answers it");
    assert_eq!(pages, arranged, "T3, of {read:?}");
    let [page] = pages.as_slice() else {
        panic!("a view with no viewer has one page: {pages:?}");
    };
    assert!(matches!(page, Value::Record(fields) if fields.len() == 2));
    encode(page)
}

/// The entries of environment 1 in the order: each put a moment after the next, its
/// labels in their place.
fn entries(labels: &[&str]) -> Json {
    let rows: Vec<Json> = labels
        .iter()
        .enumerate()
        .map(|(at, labels)| {
            json!({"key": at + 1, "row": {"environment": 1, "at": 100 - at, "labels": labels}})
        })
        .collect();
    json!({"tables": {"entries": rows}})
}

/// The entries the page of `labels` shows, by their key, and the entry `next` stands at.
fn shown(
    plan: &Plan,
    tables: &Json,
    labels: &str,
    after: Option<u64>,
    limit: u64,
) -> (Vec<u64>, Option<u64>) {
    let after = after.map(|id| json!({"at": 101 - id, "id": id}));
    let page = page(
        plan,
        tables,
        &json!({"params": {"environment": 1, "labels": labels}, "after": after, "limit": limit}),
    );
    let rows = page["rows"].as_array().expect("a page holds its rows");
    (
        rows.iter()
            .map(|row| row["id"].as_u64().expect("an entry's key"))
            .collect(),
        page["next"]["id"].as_u64(),
    )
}

/// What it is for an entry to have the labels asked for (B1): by name and by canonical
/// text, at the first level alone.
#[test]
fn an_entry_has_a_label_by_its_name_and_its_whole_canonical_text() {
    let plan = reference(100);
    let tables = entries(&[
        r#"{"a": 1, "b": null}"#,
        r#"{"a": 1.0, "c": {"y": [1, 2], "x": "é"}}"#,
        r#"{"a": "1", "b": 2}"#,
        "{}",
        r#"{"d": {"a": 1}}"#,
    ]);
    for (labels, expected) in [
        // Every entry has every label of none.
        ("{}", vec![1, 2, 3]),
        // A number however it is written, and never the text of its digits.
        (r#"{"a":1}"#, vec![1, 2]),
        (r#"{"a":10e-1}"#, vec![1, 2]),
        (r#"{"a":"1"}"#, vec![3]),
        // A null is a member, and the lack of one is not.
        (r#"{"b":null}"#, vec![1]),
        // An object is had whole, in whatever order it is written.
        (r#"{"c":{"x":"\u00e9","y":[1,2]}}"#, vec![2]),
        (r#"{"c":{"y":[1,2]}}"#, vec![]),
        (r#"{"c":{"x":"é","y":[2,1]}}"#, vec![]),
        // Every one of several, wherever it stands.
        (r#"{"b":2,"a":"1"}"#, vec![3]),
        (r#"{"a":1,"b":2}"#, vec![]),
    ] {
        let (ids, _) = shown(&plan, &tables, labels, None, 3);
        assert_eq!(ids, expected, "{labels}");
    }
}

/// B2: a read looks at the shortest of the lists of the labels asked for, shows those of
/// it that have them all, and says where it stopped, though it showed none.
#[test]
fn a_read_looks_at_the_shortest_list_and_says_how_far_it_came() {
    // `app` stands on 7 entries, `tier` on 5, of which the last is the only one with
    // both.
    let tables = entries(&[
        r#"{"tier":1}"#,
        r#"{"app":1}"#,
        r#"{"tier":1}"#,
        r#"{"app":1}"#,
        r#"{"app":1}"#,
        r#"{"tier":1}"#,
        r#"{"app":1}"#,
        r#"{"tier":1}"#,
        r#"{"app":1}"#,
        r#"{"app":1}"#,
        r#"{"app":1,"tier":1}"#,
    ]);
    let both = r#"{"app":1,"tier":1}"#;
    let plan = reference(2);
    // The list of `tier` is 1, 3, 6, 8, 11: two of it a read.
    assert_eq!(shown(&plan, &tables, both, None, 3), (vec![], Some(3)));
    assert_eq!(shown(&plan, &tables, both, Some(3), 3), (vec![], Some(8)));
    // The list ends with the entry shown, so the walk does.
    assert_eq!(shown(&plan, &tables, both, Some(8), 3), (vec![11], None));
    // Which list is the shortest is asked of what follows the key: after 6 there are
    // two of `tier` and four of `app`; after 8, one and three.
    assert_eq!(shown(&plan, &tables, both, Some(6), 3), (vec![11], None));
    // One label alone is looked at no further than it is shown.
    let app = r#"{"app":1}"#;
    assert_eq!(shown(&plan, &tables, app, None, 1), (vec![2], Some(2)));
    assert_eq!(shown(&plan, &tables, app, None, 3), (vec![2, 4], Some(4)));
    // A limit of none looks at none, and has no next.
    assert_eq!(shown(&plan, &tables, app, None, 0), (vec![], None));
    assert_eq!(shown(&plan, &tables, "{}", None, 0), (vec![], None));
}

/// B2: of two lists as short, the read is of the one whose label is named first.
#[test]
fn of_two_lists_as_short_the_first_named_is_read() {
    let tables = entries(&[
        r#"{"b":1}"#,
        r#"{"a":1}"#,
        r#"{"b":1}"#,
        r#"{"a":1,"b":1}"#,
        r#"{"a":1}"#,
    ]);
    let plan = reference(1);
    for asked in [r#"{"a":1,"b":1}"#, r#"{"b":1,"a":1}"#] {
        assert_eq!(
            shown(&plan, &tables, asked, None, 3),
            (vec![], Some(2)),
            "the list of a is 2, 4, 5"
        );
    }
}

/// T4 of B2's page: a walk over changes made between its reads shows each entry that has
/// the labels and that no change moves exactly once, in the order.
#[test]
fn a_walk_over_changes_shows_each_entry_no_change_moves_once() {
    let plan = reference(1);
    let kinds = [
        r#"{"a":1}"#,
        r#"{"b":1}"#,
        r#"{"a":1,"b":1}"#,
        r#"{"a":1,"b":1,"c":1}"#,
        "{}",
    ];
    let mut labels: BTreeMap<usize, &str> = (0..60).map(|at| (at, kinds[at * 7 % 5])).collect();
    let table = |labels: &BTreeMap<usize, &str>| {
        let rows: Vec<Json> = labels
            .iter()
            .map(|(at, labels)| {
                json!({"key": at + 1, "row": {"environment": 1, "at": 100 - at, "labels": labels}})
            })
            .collect();
        json!({"tables": {"entries": rows}})
    };
    let has = |labels: &str| labels.contains("\"a\":1") && labels.contains("\"b\":1");
    // The entries whose key is a multiple of 4 are moved between the reads, so that the
    // shortest list is now of one label and now of the other.
    let unmoved: Vec<u64> = labels
        .iter()
        .filter(|(at, labels)| (*at + 1) % 4 != 0 && has(labels))
        .map(|(at, _)| *at as u64 + 1)
        .collect();
    assert!(unmoved.len() > 10, "{unmoved:?}");
    let (mut walked, mut after, mut reads, mut empty) = (Vec::new(), None, 0, 0);
    loop {
        let (ids, next) = shown(&plan, &table(&labels), r#"{"a":1,"b":1}"#, after, 2);
        empty += usize::from(ids.is_empty());
        walked.extend(ids);
        reads += 1;
        assert!(reads <= 60, "a walk ends");
        let Some(next) = next else { break };
        assert!(after < Some(next), "each read decides one row at least");
        after = Some(next);
        for at in (3..60).step_by(4) {
            labels.insert(at, if reads % 2 == 0 { kinds[0] } else { kinds[1] });
        }
    }
    let kept: Vec<u64> = walked.iter().copied().filter(|id| id % 4 != 0).collect();
    assert_eq!(kept, unmoved);
    assert!(empty > 0, "a read that shows none has a next");
}

/// The cases `tests/forge/conformance/gen_cases.py` writes from its recorded seeds.
#[test]
fn the_generated_searches_are_answered_as_the_model_answers() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/conformance/view_page_cases.json");
    let cases: Json =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the cases read"))
            .expect("JSON");
    let plan = reference(2);
    let (mut answered, mut short) = (0, 0);
    for case in cases["searches"].as_array().expect("a list of searches") {
        assert_eq!(case["view"], VIEW);
        let mut rows: BTreeMap<u64, Json> = BTreeMap::new();
        let steps = case["steps"].as_array().expect("steps");
        let values = case["values"].as_array().expect("values");
        assert_eq!(steps.len(), values.len());
        for (at, (step, expected)) in steps.iter().zip(values).enumerate() {
            if let Some(key) = step["remove"].as_u64() {
                rows.remove(&key);
            } else {
                let key = step["put"]["key"].as_u64().expect("a key");
                rows.insert(key, step["put"].clone());
            }
            let tables = json!({"tables": {"entries": rows.values().collect::<Vec<_>>()}});
            let value = page(&plan, &tables, &step["read"]);
            assert_eq!(&value, expected, "seed {}, after step {at}", case["seed"]);
            answered += 1;
            let limit = step["read"]["limit"].as_u64().expect("a limit").min(3);
            let shown = value["rows"].as_array().expect("rows").len() as u64;
            short += usize::from(shown < limit && value.get("next").is_some());
        }
    }
    assert!(answered >= 6 * 72, "{answered} pages");
    assert!(short > 0, "a read stops at the rows it may look at");
}

/// `sce-codegen view eval` reads such a page: the object is a parameter's value like
/// another, in its value form, a text.
#[test]
fn view_eval_reads_a_page_of_a_search_on_the_command_line() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    let tables = dir.path().join("entries.json");
    let contents = entries(&[r#"{"a":1}"#, r#"{"b":2,"a":1}"#, r#"{"b":2}"#]);
    std::fs::write(&tables, contents.to_string()).expect("the tables are written");
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["view", "eval"])
        .arg(fixture(VIEW))
        .arg(&tables)
        .args([
            "--param",
            "environment=1",
            "--param",
            r#"labels="{\"b\":2.0}""#,
            "--page-limit",
            "1",
        ])
        .output()
        .expect("sce-codegen runs");
    assert!(
        ran.status.success(),
        "view eval: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed: Json = serde_json::from_slice(&ran.stdout).expect("the answer is JSON");
    assert_eq!(
        printed["value"],
        json!({
            "rows": [{"id": 2, "at": 99, "labels": r#"{"a":1,"b":2}"#}],
            "next": {"at": 99, "id": 2},
        })
    );
}
