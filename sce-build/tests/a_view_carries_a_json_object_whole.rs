// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of no schema in a view (docs/adr/0163, "Amendment (2026-12-27)"): a
//! record that carries one is the value of a map a table is, a row of the result and of
//! a nest carries one whole, and an optional one is tested for null. Every use that
//! would compare one or read a part of it is refused by name, and so is a place whose
//! bounds do not hold every value of the one it is read from. The value a view gives is
//! the canonical text of the object, whatever text its table spelled it by.
//!
//! The maintained circuit is held to the reference evaluator by
//! `backends/rust/generator-judged/tests/judged/forge_view_json_object.rs`.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::forge::view::plan::ViewPlan;
use sce_build::formal::document_model;
use sce_build::DocumentLabel;
use sce_view_reference::{evaluate, input_from_json, Value};
use serde_json::json;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

fn written(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("the fixture reads")
}

/// The fixture `name` with `from` written `to`.
fn changed(name: &str, from: &str, to: &str) -> String {
    let text = written(name);
    assert_eq!(text.matches(from).count(), 1, "{name} holds {from} once");
    text.replace(from, to)
}

/// The plan of `text`, read as the document `name` beside the fixtures it imports.
fn read(name: &str, text: &str) -> Result<ViewPlan, Box<Located<ForgeError>>> {
    let path = fixture(name);
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name.trim_end_matches(".scxml"),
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

/// The code and the sentence `text`, read as the document `name`, is refused by.
fn refused(name: &str, text: &str) -> (DiagnosticCode, String) {
    match read(name, text) {
        Ok(_) => panic!("a refusal was expected of:\n{text}"),
        Err(refusal) => (
            refusal.error.to_diagnostics()[0].code,
            refusal.error.to_string(),
        ),
    }
}

/// Each asset of the list with its note, as text: an object spelled two ways is one
/// value, a number past what a double holds is itself, and an asset with no note, or a
/// null one, is no row.
#[test]
fn a_view_gives_the_canonical_text_of_the_object_its_row_carries() {
    let plan = read("asset_list.scxml", &written("asset_list.scxml")).expect("the view is planned");
    let plan = view::reference::plan(&plan).expect("the plan is lowered");
    let asset = |name: &str, extra: &str, note: Option<&str>| json!({"owner": 1, "name": name, "extra": extra, "note": note});
    let contents = json!({"tables": {"assets": [
        {"key": 1, "row": asset("b", r#"{"z": 1.0, "a": {"y": 9007199254740993, "x": null}}"#, Some("{}"))},
        {"key": 2, "row": asset("a", r#"{"a":{"x":null,"y":9007199254740993},"z":1}"#, Some(r#"{ "k" : "v" }"#))},
        {"key": 3, "row": asset("c", "{}", None)},
    ]}});
    let input = input_from_json(&plan, &contents).expect("the contents read");
    let value = &evaluate(&plan, &input).expect("the view is answered")[0];
    let Value::List(rows) = value.field("rows") else {
        panic!("a value holds its rows");
    };
    let text = |text: &str| Value::Text(text.to_string());
    let same = r#"{"a":{"x":null,"y":9007199254740993},"z":1}"#;
    let carried: Vec<_> = rows
        .iter()
        .map(|row| (row.field("asset"), row.field("extra"), row.field("note")))
        .collect();
    assert_eq!(
        carried,
        [
            (Value::Int(2), text(same), text(r#"{"k":"v"}"#)),
            (Value::Int(1), text(same), text("{}")),
        ]
    );
    assert_eq!(value.field("total"), Value::Int(2));
}

/// A table holds a value of the type or of none: a text past a bound is no row.
#[test]
fn a_table_holds_no_text_past_a_bound_of_the_type() {
    let plan = read("asset_list.scxml", &written("asset_list.scxml")).expect("the view is planned");
    let plan = view::reference::plan(&plan).expect("the plan is lowered");
    let nested = r#"{"a":{"b":{"c":{"d":{}}}}}"#;
    let contents = json!({"tables": {"assets": [
        {"key": 1, "row": {"owner": 1, "name": "a", "extra": nested, "note": null}},
    ]}});
    let refusal = input_from_json(&plan, &contents).expect_err("five levels are past four");
    assert!(refusal.0.contains("TooDeep"), "{refusal}");
}

/// Every use of an object that compares one or reads a part of it, refused where the
/// document is read, naming the view, what is written, the type and what it would do.
#[test]
fn a_view_compares_no_json_object_and_reads_no_member_of_one() {
    let list = |from: &str, to: &str| ("asset_list.scxml", changed("asset_list.scxml", from, to));
    let owners = |from: &str, to: &str| {
        (
            "asset_owners.scxml",
            changed("asset_owners.scxml", from, to),
        )
    };
    let condition = r#"cond="a.row.note !== null""#;
    let extra = "json_object[256, depth 4, members 8]";
    let note = "json_object[64, depth 2, members 4]";
    for ((name, text), written, ty, used) in [
        (
            list(r#"by="name asc""#, r#"by="extra asc, name asc""#),
            "extra",
            "json_object[512, depth 4, members 16]",
            "rows are ordered by it",
        ),
        (
            list(r#"by="name asc""#, r#"by="note asc absent last""#),
            "note",
            note,
            "rows are ordered by it",
        ),
        (
            list(r#"key="asset""#, r#"key="asset extra""#),
            "extra",
            "json_object[512, depth 4, members 16]",
            "rows of the result are told apart by it",
        ),
        (
            list(condition, r#"cond="a.row.extra === a.row.note""#),
            "a.row.extra === a.row.note",
            extra,
            "it is compared with another",
        ),
        (
            list(condition, r#"cond="!(a.row.extra !== a.row.extra)""#),
            "!(a.row.extra !== a.row.extra)",
            extra,
            "it is compared with another",
        ),
        (
            list(condition, r#"cond="member(a.row.extra, 'state') === '1'""#),
            "member(a.row.extra, 'state') === '1'",
            extra,
            "a member of it is read",
        ),
        (
            owners(
                r#"<sce:group by="a.row.owner">"#,
                r#"<sce:group by="a.row.owner, a.row.extra">"#,
            ),
            "a.row.extra",
            extra,
            "a group is keyed by it",
        ),
        (
            owners(
                r#"on="o.key === a.row.owner""#,
                r#"on="o.key === a.row.owner &amp;&amp; o.row.extra === a.row.extra""#,
            ),
            "o.key === a.row.owner && o.row.extra === a.row.extra",
            extra,
            "it is compared with another",
        ),
        (
            owners(
                r#"<sce:field name="extra" expr="o.row.extra"/>"#,
                r#"<sce:min name="extra" expr="o.row.extra"/>"#,
            ),
            "o.row.extra",
            extra,
            "a minimum and a maximum compare the values of a group",
        ),
        (
            owners(
                r#"order="a.row.name asc" bound="per_owner=2""#,
                r#"order="a.row.extra asc" bound="per_owner=2""#,
            ),
            "a.row.extra",
            extra,
            "rows are ordered by it",
        ),
    ] {
        let (code, said) = refused(name, &text);
        assert_eq!(code, DiagnosticCode::GenerateUnsupportedFeature, "{said}");
        for part in [
            format!("view '{}': `{written}`", name.trim_end_matches(".scxml")),
            ty.to_string(),
            used.to_string(),
        ] {
            assert!(said.contains(&part), "{said}\nnames no `{part}`");
        }
    }
}

/// No parameter is compared with a column of the type: one asks for members of it by
/// `contains(col, $p)` (docs/adr/0194, the amendment of 2026-12-31).
#[test]
fn a_parameter_is_compared_with_no_json_object() {
    let table = r#"  <sce:table name="assets""#;
    let of = |ty: &str| {
        changed(
            "asset_list.scxml",
            table,
            &format!("  <sce:param name=\"wanted\" type=\"{ty}\"/>\n{table}"),
        )
        // A view with a parameter is read by pages (docs/adr/0194, D4).
        .replace(
            "</scxml>",
            "  <sce:page type=\"record:AssetLine\" after=\"record:AssetLine\"/>\n</scxml>",
        )
        .replace(
            r#"cond="a.row.note !== null""#,
            r#"cond="a.row.extra === $wanted""#,
        )
    };
    let (code, said) = refused(
        "asset_list.scxml",
        &of("json_object[256, depth 4, members 8]"),
    );
    assert_eq!(code, DiagnosticCode::GenerateUnsupportedFeature, "{said}");
    assert!(
        said.contains("`a.row.extra` holds a JSON object of no schema")
            && said.contains("the parameter 'wanted' is compared with it"),
        "{said}"
    );
}

/// A place holds an object read from another where each of its bounds is at least the
/// other's, in the result and in a nest.
#[test]
fn a_view_stores_an_object_only_where_its_bounds_fit() {
    for (name, text) in [
        (
            "asset_list.scxml",
            changed(
                "asset_list.scxml",
                r#"<sce:field name="note" expr="a.row.note"/>"#,
                r#"<sce:field name="note" expr="a.row.extra"/>"#,
            ),
        ),
        (
            "asset_owners.scxml",
            changed(
                "asset_owners.scxml",
                r#"<sce:field name="note" expr="a.row.note"/>"#,
                r#"<sce:field name="note" expr="a.row.name === 'x' ? a.row.note : a.row.extra"/>"#,
            ),
        ),
    ] {
        let (code, said) = refused(name, &text);
        assert_eq!(code, DiagnosticCode::ViewExpressionMayFail, "{said}");
        assert!(
            said.contains(
                "a value of json_object[256, depth 4, members 8] is stored in \
                 json_object[64, depth 2, members 4]"
            ),
            "{said}"
        );
    }
}

/// The formal model holds a map whose records carry one (docs/adr/0163, "Amendment
/// (2026-12-27)", V5): what is left without a translation in the machine is the view
/// itself, which has no viewer (docs/adr/0151, D9), and neither the map nor its records.
#[test]
fn the_formal_model_holds_the_table_and_refuses_the_view_alone() {
    let path = fixture("asset_desk.scxml");
    let model = document_model::read_document(
        path.to_str().expect("a UTF-8 path"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|e| panic!("the machine reads: {e:?}"));
    let refused = document_model::write(&model, "asset_desk.scxml", Default::default())
        .expect_err("a view with no viewer has no translation")
        .to_string();
    assert!(
        refused.contains("`listed` holds the value of a view with no viewer"),
        "{refused}"
    );
    for held in ["`assets`", "JSON object"] {
        assert!(
            !refused.contains(held),
            "the model refuses {held}:\n{refused}"
        );
    }
}
