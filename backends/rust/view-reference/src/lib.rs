// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reference evaluator of a view (docs/adr/0151, D11): the plan of a view
//! evaluated on tables given in the language-neutral value form, from scratch
//! and naively, every join a nested loop, every group a full pass, every order
//! a sort. It is the specification a runtime is held to: the build answers
//! `sce-codegen view eval` by it, and the conformance kit holds every lane's
//! maintained value to its value.
//!
//! - [`value`]: a value, its one total comparison (D2) and its one
//!   deterministic CBOR form (docs/adr/0101), whose bytes D7 is a statement of.
//! - [`float`]: IEEE 754-2019 totalOrder, and the exact sum of floating
//!   numbers in a long accumulator rounded once (D1).
//! - [`expr`]: an expression of a view and its value over one row.
//! - [`plan`]: the plan, as the build lowers it for this crate.
//! - [`relations`]: a document of relations, its perfect model (D5).
//! - [`lifted`]: the viewer's rules of a lifted plan, proved by Verus with T1
//!   (D7) against `backends/rust/formal-spec/view.rs`.
//! - [`page`]: the rule a parameter's column passes an operator by and the
//!   seek of a page (docs/adr/0194), proved by Verus with T3 and T4 against the
//!   same specification.
//! - [`eval`]: the evaluation.
//! - [`types`]: the types a plan names and the value form of a table.

pub mod eval;
pub mod expr;
pub mod float;
pub mod lifted;
pub mod page;
pub mod plan;
pub mod relations;
pub mod types;
pub mod value;

use serde_json::{json, Value as Json};

pub use eval::{
    admits, arranged_page, evaluate, evaluate_page, readable, EvalError, PageRead, Readable, VIEWER,
};
pub use expr::Expr;
pub use plan::{Input, Plan};
pub use value::Value;

use plan::{Body, Source};
use types::{decode, Type};

/// What `plan` is evaluated over, read from its JSON form: `tables`, each
/// table's rows by its name (a table of an imported view by the import's alias,
/// a dot and its name), a map's row an object of `key` and `row` and a set's
/// an object of `key`; `viewers`, the identities of the viewers kept; and
/// `followed`, the position each document of relations was followed to, by
/// its alias.
pub fn input_from_json(plan: &Plan, json: &Json) -> Result<Input, EvalError> {
    let mut input = Input::default();
    let tables = &json["tables"];
    read_tables(plan, "", tables, &mut input)?;
    if let Some(viewers) = json["viewers"].as_array() {
        let identity = Type::Int {
            signed: false,
            bits: 64,
        };
        for viewer in viewers {
            input
                .viewers
                .push(decode(viewer, &identity, &plan.records).map_err(EvalError)?);
        }
    }
    if let Some(followed) = json["followed"].as_object() {
        for (alias, position) in followed {
            let position = position
                .as_u64()
                .ok_or_else(|| EvalError(format!("the position of {alias} is no position")))?;
            input.followed.insert(alias.clone(), position);
        }
    }
    Ok(input)
}

/// A read of a page of `plan` (docs/adr/0194, D4), from its JSON form:
/// `params`, the value of each of the view's parameters by its name, in the
/// value form of its type; `after`, a record of the view's `after` record, or
/// `null` or left out for the first page; and `limit`, the most rows asked for.
pub fn page_read_from_json(plan: &Plan, json: &Json) -> Result<PageRead, EvalError> {
    let Body::Query(query) = &plan.body else {
        return Err(EvalError(format!(
            "{} is a document of relations, read by no page",
            plan.view
        )));
    };
    let page = query
        .page
        .as_ref()
        .ok_or_else(|| EvalError(format!("{} declares no page", plan.view)))?;
    let mut read = PageRead::default();
    for parameter in &query.parameters {
        let given = json["params"].get(&parameter.name).ok_or_else(|| {
            EvalError(format!(
                "no value of the parameter {} is given",
                parameter.name
            ))
        })?;
        read.values.insert(
            parameter.name.clone(),
            decode(given, &parameter.ty, &plan.records).map_err(EvalError)?,
        );
    }
    let stray = json["params"].as_object().and_then(|names| {
        names
            .keys()
            .find(|name| !query.parameters.iter().any(|p| p.name == **name))
    });
    if let Some(stray) = stray {
        return Err(EvalError(format!(
            "{} declares no parameter {stray}",
            plan.view
        )));
    }
    read.after = match &json["after"] {
        Json::Null => None,
        after => Some(
            decode(after, &Type::Record(page.after.clone()), &plan.records).map_err(EvalError)?,
        ),
    };
    read.limit = json["limit"]
        .as_u64()
        .ok_or_else(|| EvalError("the limit of a page is no unsigned integer".into()))?;
    Ok(read)
}

/// Read the rows of every table of `plan` and of the views it reads that
/// `tables` gives, each by its name under `prefix`.
fn read_tables(
    plan: &Plan,
    prefix: &str,
    tables: &Json,
    input: &mut Input,
) -> Result<(), EvalError> {
    let mut wanted: Vec<(String, Option<Type>, Type)> = Vec::new();
    match &plan.body {
        Body::Query(query) => {
            for table in &query.tables {
                match &table.source {
                    Source::Map { key, value } => {
                        wanted.push((table.name.clone(), Some(value.clone()), key.clone()))
                    }
                    Source::Set { key } => wanted.push((table.name.clone(), None, key.clone())),
                    Source::View { .. } => {}
                }
            }
        }
        Body::Relations(relations) => wanted.push((
            relations.tuples.clone(),
            None,
            Type::Record(relations.record.clone()),
        )),
    }
    for (name, row, key) in wanted {
        let full = format!("{prefix}{name}");
        let Some(given) = tables.get(&full) else {
            continue;
        };
        let items = given
            .as_array()
            .ok_or_else(|| EvalError(format!("the table {full} is no list of rows")))?;
        let mut rows = Vec::with_capacity(items.len());
        for item in items {
            let key_value = decode(&item["key"], &key, &plan.records).map_err(EvalError)?;
            let mut fields = vec![("key".to_string(), key_value.clone())];
            if let Some(row) = &row {
                fields.push((
                    "row".to_string(),
                    decode(&item["row"], row, &plan.records).map_err(EvalError)?,
                ));
            }
            if rows
                .iter()
                .any(|held: &Value| held.field("key") == key_value)
            {
                return Err(EvalError(format!(
                    "the table {full} holds two rows of the key {key_value:?}: a table holds one \
                     row per key"
                )));
            }
            rows.push(Value::Record(fields));
        }
        input.tables.insert(full, rows);
    }
    for (alias, read) in &plan.reads {
        read_tables(read, &format!("{prefix}{alias}."), tables, input)?;
    }
    Ok(())
}

/// The answer of `values`, the value of `plan` over `input`, as JSON: for each
/// viewer kept, its identity, its value in the value form, and the value's
/// deterministic CBOR bytes in hexadecimal; for a view with no viewer, one
/// value and its bytes.
pub fn answer_json(plan: &Plan, input: &Input, values: &[Value]) -> Json {
    let one = |value: &Value| {
        json!({
            "value": types::encode(value),
            "cbor": value.cbor().iter().map(|b| format!("{b:02x}")).collect::<String>(),
        })
    };
    if plan.viewer.is_none() {
        return values.first().map(one).unwrap_or(Json::Null);
    }
    Json::Array(
        input
            .viewers
            .iter()
            .zip(values)
            .map(|(viewer, value)| {
                let mut answer = one(value);
                answer["viewer"] = types::encode(viewer);
                answer
            })
            .collect(),
    )
}
