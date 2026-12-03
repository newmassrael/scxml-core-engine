// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text codec printed for the lanes that serve it (docs/adr/0163, D6): the
//! plan [`crate::forge::grammar::plan`] folds from its grammar, printed as the
//! `'static` tables of the runtime's `sce_forge_runtime::grammar::text::Plan`,
//! which one walker reads for every codec. No code is printed per rule; what
//! binds a token to the value it is read into is the binder a statement that
//! reads the text prints for the codec's type.

use crate::forge::error::ForgeError;
use crate::forge::generator::{import_type_scope, ImportContext, LangCtx};
use crate::forge::grammar::{PlanNode, PlanPoint, TextPlan, END};
use crate::forge::model::CodecModel;
use crate::generator::Language;

/// The Rust unit of the text codec `m`: the scanner of each point of its plan,
/// the plan's nodes, and `PLAN`, the plan a read walks. A grammar that fails a
/// check of docs/adr/0163, D2 or D3 is refused by the check's own code before
/// anything is printed.
pub fn render_rust(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let plan = crate::forge::grammar::plan(m, &import_type_scope(imports))?;
    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("codec_name".into(), m.name.clone().into());
    ctx.insert("state_type".into(), plan.state_type().into());
    ctx.insert(
        "unicode_version".into(),
        sce_rust_regexp::UNICODE_VERSION.into(),
    );
    ctx.insert("points".into(), points(&plan).into());
    ctx.insert("nodes".into(), nodes(&plan).into());
    ctx.insert("root".into(), plan.root.into());
    ctx.insert("depth".into(), plan.depth.into());
    ctx.insert("tabulated_states".into(), plan.tabulated_states.into());
    ctx.insert("tabulated".into(), plan.tabulated.into());
    l.render(env, "codec_grammar", ctx)
}

/// A terminal as the template prints it: its number, or `END` for the end of
/// the text, which the runtime names by that constant.
fn terminal(terminal: u32) -> String {
    if terminal == END {
        "END".to_string()
    } else {
        terminal.to_string()
    }
}

/// Terminals, as the elements of an array.
fn terminals(list: &[u32]) -> String {
    list.iter()
        .map(|t| terminal(*t))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `values` written one after another, as the elements of an array.
fn listed<T: std::fmt::Display>(values: impl Iterator<Item = T>) -> String {
    values
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Each point of `plan`, as the template prints it: its scanner's parts, the
/// terminal each of its states reads, where its Reps's table is kept and
/// whether the text may end there.
fn points(plan: &TextPlan) -> Vec<serde_json::Value> {
    plan.points
        .iter()
        .enumerate()
        .map(|(index, point)| point_context(index, point))
        .collect()
}

fn point_context(index: usize, point: &PlanPoint) -> serde_json::Value {
    let table = point.table.as_ref().map(|printed| {
        serde_json::json!({
            "classes": listed(printed.classes().iter()),
            "next": listed(printed.transitions().iter()),
            "next_len": printed.transitions().len(),
            "accepting": listed(printed.accepting().iter()),
            "states": printed.accepting().len(),
            "start": printed.start(),
            "dead": match printed.dead() {
                Some(dead) => format!("Some({dead})"),
                None => "None".to_string(),
            },
        })
    });
    let tabulation = point.tabulation.map(|(states_before, before)| {
        serde_json::json!({ "states_before": states_before, "index": before })
    });
    serde_json::json!({
        "index": index,
        "table": table,
        "ends": terminals(&point.ends),
        "ends_len": point.ends.len(),
        "tabulation": tabulation,
        "end": point.end,
    })
}

/// Each node of `plan`, as the template prints it: its kind and the numbers it
/// holds, a list of terminals as the elements of an array.
fn nodes(plan: &TextPlan) -> Vec<serde_json::Value> {
    plan.nodes
        .iter()
        .map(|node| match node {
            PlanNode::Seq(parts) => serde_json::json!({
                "kind": "seq",
                "parts": listed(parts.iter()),
            }),
            PlanNode::Literal { point, terminal: t } => serde_json::json!({
                "kind": "literal",
                "point": point,
                "terminal": terminal(*t),
            }),
            PlanNode::Token {
                point,
                terminal: t,
                site,
            } => serde_json::json!({
                "kind": "token",
                "point": point,
                "terminal": terminal(*t),
                "site": site,
            }),
            PlanNode::Field { member, body } => serde_json::json!({
                "kind": "field",
                "member": member,
                "body": body,
            }),
            PlanNode::Optional {
                point,
                starts,
                site,
                body,
            } => serde_json::json!({
                "kind": "optional",
                "point": point,
                "starts": terminals(starts),
                "site": site,
                "body": body,
            }),
            PlanNode::List(list) => serde_json::json!({
                "kind": "list",
                "first": list.first,
                "next": list.next,
                "starts": terminals(&list.starts),
                "prefix": list.prefix.map(terminal),
                "separator": list.separator.map(terminal),
                "site": list.site,
                "body": list.body,
                "min": list.min,
                "max": list.max,
            }),
            PlanNode::Choice {
                point,
                alternatives,
            } => serde_json::json!({
                "kind": "choice",
                "point": point,
                "alternatives": alternatives
                    .iter()
                    .map(|alternative| serde_json::json!({
                        "starts": terminals(&alternative.starts),
                        "site": alternative.site,
                        "body": alternative.body,
                    }))
                    .collect::<Vec<_>>(),
            }),
            PlanNode::End { point } => serde_json::json!({
                "kind": "end",
                "point": point,
            }),
        })
        .collect()
}
