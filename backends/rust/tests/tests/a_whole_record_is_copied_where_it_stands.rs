// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0086, section 6.1, and docs/adr/0175, D2: a record that holds lists, and a
// list, taken whole out of a place that holds one, is copied into the variable it is
// written to where that variable stands. A Rust machine reads each such place through a
// borrow and holds the record in a type that is no `Copy` type, so an assignment of
// the place would move the value out of the borrow and not compile; the copy writes
// each field into the one it replaces, a list element by element.
//
// The machine of the module `static_datamodel` is generated from
// `sce-build/tests/fixtures/in_place/copied_where_it_stands.scxml` by the build
// script of `sce-rust-scenarios` (tree `rust-static-datamodel`), with every document
// it imports, so it is really type-checked. Each delivery is copied over what the one
// before left, once into longer lists and once into shorter ones, so every place is
// written both ways.

use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState};
use sce_rust_runtime::Engine;
use sce_rust_scenarios::integration::static_datamodel::copied_where_it_stands_sm::CopiedWhereItStandsPolicy as Policy;

/// A record of `copied_scope.scxml` as a delivery carries it and a saved state
/// holds it: its label, its names and its counts.
type Scope<'a> = (&'a str, &'a [&'a str], &'a [u32]);

/// A record as a wire carries it.
fn scope_wire((label, names, counts): Scope<'_>) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    let counts: Vec<String> = counts.iter().map(u32::to_string).collect();
    format!(
        r#"{{"label":"{label}","names":[{}],"counts":[{}]}}"#,
        names.join(","),
        counts.join(",")
    )
}

/// The data of `scope.given`: `scope`, `held` inside `holder`, and `scopes`.
fn delivery(scope: Scope<'_>, held: Scope<'_>, scopes: &[Scope<'_>]) -> String {
    let scopes: Vec<String> = scopes.iter().copied().map(scope_wire).collect();
    format!(
        r#"{{"scope":{},"holder":{{"id":7,"scope":{}}},"scopes":[{}]}}"#,
        scope_wire(scope),
        scope_wire(held),
        scopes.join(",")
    )
}

/// The texts a saved list holds.
fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Text(text) => text.clone(),
                other => panic!("a text: {other:?}"),
            })
            .collect(),
        other => panic!("a list: {other:?}"),
    }
}

/// The numbers a saved list holds, as they are spelled.
fn numbers(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Number(number) => number.clone(),
                other => panic!("a number: {other:?}"),
            })
            .collect(),
        other => panic!("a list: {other:?}"),
    }
}

/// The record the machine saved as `variable`, as its label, its names and its
/// counts.
fn saved_scope(saved: &SavedState, variable: &str) -> (String, Vec<String>, Vec<String>) {
    let record = saved
        .variable(variable)
        .unwrap_or_else(|_| panic!("`{variable}` is saved"));
    let member = |name: &str| {
        record
            .member(name)
            .unwrap_or_else(|| panic!("`{variable}` has `{name}`: {record:?}"))
    };
    let label = match member("label") {
        Value::Text(label) => label.clone(),
        other => panic!("`{variable}.label` is a text: {other:?}"),
    };
    (label, texts(member("names")), numbers(member("counts")))
}

/// What a saved state holds for `scope` as it was given.
fn expected((label, names, counts): Scope<'_>) -> (String, Vec<String>, Vec<String>) {
    (
        label.to_string(),
        names.iter().map(|name| name.to_string()).collect(),
        counts.iter().map(u32::to_string).collect(),
    )
}

/// Deliver `scope.given` and save what the machine then holds.
fn given(engine: &mut Engine<Policy>, data: &str) -> SavedState {
    engine.raise_external_by_name("scope.given", data);
    engine.step();
    <Policy as PersistentPolicy>::save_at(engine, 0)
        .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

/// Every place the machine writes holds what it was copied from, after a delivery
/// that lengthens each list and after one that shortens each.
#[test]
fn a_whole_record_is_copied_out_of_each_place_that_holds_one() {
    let mut engine = Engine::new(Policy::new());
    assert!(engine.initialize().is_ok(), "the machine starts");

    let scope: Scope<'_> = ("first", &["a", "b"], &[1, 2, 3]);
    let held: Scope<'_> = ("inner", &["c"], &[]);
    let scopes: [Scope<'_>; 2] = [("x", &[], &[4]), ("y", &["d", "e", "f"], &[5, 6])];
    let saved = given(&mut engine, &delivery(scope, held, &scopes));
    assert_eq!(
        saved_scope(&saved, "scope"),
        expected(scope),
        "out of the payload"
    );
    assert_eq!(
        saved_scope(&saved, "nested"),
        expected(held),
        "out of a record the payload holds"
    );
    assert_eq!(
        saved_scope(&saved, "kept"),
        expected(("first", &["c"], &[1, 2, 3])),
        "out of another variable, then its list out of the nested record"
    );
    assert_eq!(
        saved_scope(&saved, "last"),
        expected(scopes[1]),
        "out of each item of a loop"
    );
    assert_eq!(
        texts(saved.variable("names").expect("`names` is saved")),
        vec!["a".to_string(), "b".to_string()],
        "a list out of the payload's record"
    );

    let scope: Scope<'_> = ("second", &["z"], &[]);
    let held: Scope<'_> = ("deep", &["p", "q", "r", "s"], &[9]);
    let scopes: [Scope<'_>; 1] = [("only", &["o"], &[])];
    let saved = given(&mut engine, &delivery(scope, held, &scopes));
    assert_eq!(
        saved_scope(&saved, "scope"),
        expected(scope),
        "shortened in place"
    );
    assert_eq!(
        saved_scope(&saved, "nested"),
        expected(held),
        "lengthened in place"
    );
    assert_eq!(
        saved_scope(&saved, "kept"),
        expected(("second", &["p", "q", "r", "s"], &[])),
        "copied over what it held"
    );
    assert_eq!(saved_scope(&saved, "last"), expected(scopes[0]));
    assert_eq!(
        texts(saved.variable("names").expect("`names` is saved")),
        vec!["z".to_string()]
    );
}
