// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The simulated world of a seam (docs/adr/0178, D6), generated from the
//! seam's document by `forge/rust/seam_sim_world.rs.jinja2`: an
//! implementation of the seam's `<Seam>World` whose every call answers a
//! value its host chooses among those the call's postcondition admits, and
//! updates the world state as the contract says.
//!
//! Each call reads its contracts as the Kani harness's world reads them
//! (`seam_world`), and writes that reading another way: it asserts its
//! precondition, then tries every result and every value of each field its
//! postcondition names, keeps each answer the postcondition holds of, and
//! hands the texts of the answers it kept to its host, which answers the
//! index of the one it chose (a draw of its seed, or the answer a script
//! names). A field the postcondition does not name keeps its value, the frame
//! the harness asserts.
//!
//! The values tried of a type are those the seam's contract module explores
//! (`formal::seam_model`), so a run's answers are the module's where its
//! arguments are: `false` and `true`; each variant of an enumeration; the
//! integers of `IntValues` within the type's range; the byte strings over
//! `ByteValues` of length up to `MaxBytesLength` and the bound, which the
//! data-independence argument of docs/adr/0156, D5 lets stand for all; and,
//! of a fixed array, the arrays of one value of its element's domain. Beside
//! them each candidate is tried at the call's arguments and at the world
//! state's fields before the call, of its type, so an answer that copies one
//! is among them. A handle is a fresh one, numbered by the world, or none
//! where the result is optional.
//!
//! The unit is a sibling module of the seam's own unit, which it brings in
//! whole; only a native build writes it, for a host that runs on `std`.

use std::collections::BTreeSet;

use super::seam_contract::Translator;
use super::seam_interface::{byte_bounds, refused, snake, RustNames, Scope};
use super::seam_world::{literal_text, message, world_calls, world_state_fields, Units};
use super::*;
use crate::forge::contract::{OLD, RESULT};
use crate::forge::seam::{Below, Enumeration};
use crate::forge::value_type::ValueType;
use crate::formal::seam_model::{
    DEFAULT_BYTE_VALUES, DEFAULT_INT_VALUES, DEFAULT_MAX_BYTES_LENGTH,
};
use crate::generator::Language;

/// The names the simulated world takes at the level of its module.
const MODULE_NAMES: &[(&str, &str)] = &[
    (
        "SimAnswer",
        "the simulated world's trait of an answer's text",
    ),
    (
        "SimDomain",
        "the simulated world's trait of the values it tries",
    ),
    (
        "sim_among",
        "the simulated world's values of a type and its witnesses",
    ),
    (
        "SIM_MODULE",
        "the contract module the simulated world's choices name",
    ),
    ("SIM_INT_VALUES", "the integers the simulated world tries"),
    ("SIM_BYTE_VALUES", "the bytes the simulated world tries"),
    (
        "SIM_MAX_BYTES_LENGTH",
        "the longest byte string the simulated world tries",
    ),
];

/// The names a call of the simulated world takes for its own locals, beside
/// its parameters, `old` and `result`.
const LOCAL_NAMES: &[(&str, &str)] = &[
    ("answers", "the simulated world's admitted answers"),
    ("answer", "the simulated world's chosen answer"),
    (
        "offered",
        "the texts of the simulated world's admitted answers",
    ),
    ("at", "the answer the simulated world's host chose"),
    ("text", "the text of an answer of the simulated world"),
];

/// The integers the simulated world tries: the contract module's
/// `IntValues`, those around zero and every integer an initial value of the
/// seam writes.
fn int_values(m: &SeamModel) -> BTreeSet<i128> {
    let mut ints: BTreeSet<i128> = DEFAULT_INT_VALUES.iter().copied().collect();
    for f in m.state.iter().chain(&m.world.state) {
        literal_ints(&f.initial, &mut ints);
    }
    ints
}

/// Every integer `literal` writes, into `into`.
fn literal_ints(literal: &SeamLiteral, into: &mut BTreeSet<i128>) {
    match literal {
        SeamLiteral::Int(value) => {
            into.insert(*value);
        }
        SeamLiteral::Array(items) => {
            for item in items {
                literal_ints(item, into);
            }
        }
        SeamLiteral::Bool(_) | SeamLiteral::Variant(_) | SeamLiteral::EmptyBytes => {}
    }
}

/// The values a candidate of the type `ty` is tried at beside its type's
/// domain: each parameter of `call` of that type, then each field of the
/// world state before the call of that type, in the order the document
/// declares them.
fn witnesses(m: &SeamModel, call: &SeamCall, ty: &ValueType) -> Vec<String> {
    let params = call
        .params
        .iter()
        .filter(|p| p.sce_type.value() == Some(ty))
        .map(|p| format!("{}.clone()", snake(&p.name)));
    let fields = m
        .world
        .state
        .iter()
        .filter(|f| &f.sce_type == ty)
        .map(|f| format!("{OLD}.{}.clone()", snake(&f.name)));
    params.chain(fields).collect()
}

/// The key of a member of an answer's text, after the members before it.
fn key(name: &str, first: bool) -> String {
    let quoted = serde_json::Value::from(name).to_string();
    let lead = if first { "" } else { ", " };
    literal_text(&format!("{lead}{quoted}: "))
}

/// The Rust simulated world of the seam `m` (the module comment).
pub(super) fn render_seam_sim_world_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
    enums: &std::collections::BTreeMap<String, Enumeration>,
    below: &[Below],
) -> Result<String, ForgeError> {
    if let Some(one) = below.first() {
        return Err(refused(
            m,
            format!(
                "its simulated world (docs/adr/0178, D6) answers its own world's calls, and the \
                 seam below imported as `{}` is a world of seams it does not simulate",
                one.alias
            ),
        ));
    }
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m);
    let world_trait = names.world_trait();
    let pascal = names.operations_trait();
    let state_type = format!("{pascal}SimWorldState");
    let world_type = format!("{pascal}SimWorld");
    let interface = format!("super::{}", snake(&m.name));
    let enum_aliases: BTreeSet<String> = enums.keys().cloned().collect();
    let translator = Translator::new(m, &l, &enum_aliases);

    // The module's names: the seam's unit's, brought in whole, the units of
    // its enumerations, and the simulated world's own.
    let mut module = Scope::new(m, Language::Rust);
    for name in [
        names.operations_trait(),
        world_trait.clone(),
        names.state_type(),
        names.abstraction_trait(),
        names.fault_type(),
        names.calls_trait(),
        names.caller_type(),
    ] {
        module.take(&name, format!("`{name}` of the seam's unit"))?;
    }
    for bound in byte_bounds(m) {
        module.take(
            &names.bytes(&bound),
            format!("the type of a `bytes[{}]`", bound.written()),
        )?;
    }
    for (name, what) in MODULE_NAMES {
        module.take(name, what.to_string())?;
    }
    module.take(&state_type, "the simulated world's state".to_string())?;
    module.take(&world_type, "the simulated world".to_string())?;
    let mut units = Units::default();
    units.enumerations(&mut module, &interface, m, &l, imports, enums)?;

    // The handles, each a type of the simulated world's own.
    let mut handles = Vec::with_capacity(m.world.handles.len());
    for handle in &m.world.handles {
        let assoc = names.handle(&handle.name);
        let ident = format!("{assoc}Handle");
        module.take(
            &ident,
            format!("the simulated world's type of the handle `{}`", handle.name),
        )?;
        handles.push(serde_json::json!({
            "name": handle.name,
            "assoc": assoc,
            "ident": ident,
        }));
    }

    // The calls.
    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in world_calls(m, &l, &names, &translator)? {
        let what = format!("the world call `{}`", call.call.name);
        let mut locals = Scope::new(m, Language::Rust);
        locals.hold("self", "the world".to_string());
        locals.hold(OLD, "the world state before the call".to_string());
        locals.hold(RESULT, "the call's result".to_string());
        for (name, role) in LOCAL_NAMES {
            locals.take(name, role.to_string())?;
        }
        for p in &call.call.params {
            locals.take(
                &snake(&p.name),
                format!("the parameter `{}` of {what}", p.name),
            )?;
        }
        let mut writes = Vec::new();
        let (candidates, fresh_handle) = match &call.call.result {
            None => (None, false),
            Some(SeamType::Value(ty)) => (
                Some(format!(
                    "sim_among::<{}>(&[{}])",
                    names.value(&l, ty),
                    witnesses(m, call.call, ty).join(", ")
                )),
                false,
            ),
            Some(SeamType::Handle { handle }) => (
                Some(format!(
                    "vec![{}Handle(self.handles)]",
                    names.handle(handle)
                )),
                true,
            ),
            Some(SeamType::OptionalHandle { optional_handle }) => (
                Some(format!(
                    "vec![None, Some({}Handle(self.handles))]",
                    names.handle(optional_handle)
                )),
                true,
            ),
        };
        if candidates.is_some() {
            writes.push(serde_json::json!({
                "key": key(RESULT, true),
                "value": RESULT,
            }));
        }
        // The fields the postcondition names, in the order the document
        // declares them: the order they are tried in, and written in.
        let mut fields = Vec::with_capacity(call.chosen.len());
        for field in m
            .world
            .state
            .iter()
            .filter(|f| call.chosen.contains(&f.name))
        {
            let name = &field.name;
            let ident = snake(name);
            let local = format!("chosen_{ident}");
            locals.take(
                &local,
                format!("the simulated world's value of the field `{name}` in {what}"),
            )?;
            writes.push(serde_json::json!({
                "key": key(name, writes.is_empty()),
                "value": format!("self.state.{ident}"),
            }));
            fields.push(serde_json::json!({
                "ident": ident,
                "local": local,
                "ty": names.value(&l, &field.sce_type),
                "witnesses": witnesses(m, call.call, &field.sce_type),
            }));
        }
        let admitted = if call.ensures.is_empty() {
            "true".to_string()
        } else {
            call.ensures
                .iter()
                .map(|clause| format!("({clause})"))
                .collect::<Vec<_>>()
                .join(" && ")
        };
        calls.push(serde_json::json!({
            "ident": call.ident,
            "params": call.params,
            "result": call.result,
            "requires": call.requires,
            "candidates": candidates,
            "fields": fields,
            "admitted": admitted,
            "writes": writes,
            "action": literal_text(&call.call.name),
            "none_admitted": message(format!(
                "{what} of the seam `{}` admits no answer the simulated world tries",
                m.name
            )),
            "out_of_range": message(format!(
                "the host chose no answer {what} of the seam `{}` admits",
                m.name
            )),
            "fresh_handle": fresh_handle,
        }));
    }

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("interface".into(), interface.into());
    ctx.insert("enum_uses".into(), serde_json::json!(units.lines));
    ctx.insert("enum_any".into(), serde_json::json!(units.enum_any));
    ctx.insert(
        "int_values".into(),
        serde_json::json!(int_values(m)
            .iter()
            .map(i128::to_string)
            .collect::<Vec<_>>()),
    );
    ctx.insert(
        "byte_values".into(),
        serde_json::json!(DEFAULT_BYTE_VALUES
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()),
    );
    ctx.insert("max_bytes_length".into(), DEFAULT_MAX_BYTES_LENGTH.into());
    ctx.insert("module".into(), literal_text(&pascal).into());
    ctx.insert("handles".into(), serde_json::json!(handles));
    ctx.insert("world_trait".into(), world_trait.into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert("world_type".into(), world_type.into());
    ctx.insert(
        "world_state_fields".into(),
        serde_json::json!(world_state_fields(m, &l, &names)),
    );
    ctx.insert("calls".into(), serde_json::json!(calls));
    l.render(env, "seam_sim_world", ctx)
}
