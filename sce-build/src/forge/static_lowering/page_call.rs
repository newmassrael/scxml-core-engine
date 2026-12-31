// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A page a statechart reads of a view it holds (docs/adr/0194, D6), an
//! `<assign>` whose `expr` is `events.page(…, after, limit)`, lowered into the
//! statement that reads it out of the view's circuit.
//!
//! The judge ([`crate::forge::static_datamodel`]) held the call to the view.
//! Each argument is lowered as a value assigned to a variable of its parameter's
//! type, held to its bound, and crosses with the seek key into the types the
//! view's unit declares, and the page crosses back into the record the machine
//! holds, as the values of a request for a page do ([`super::page_read`]). A text
//! past a parameter's bound, or an argument whose computation fails, writes
//! nothing and ends its block.

use std::collections::HashMap;

use super::{
    crossed_from_unit, execution_failure, fitting_text_bound, held_enum_documents, is_null_literal,
    optional_place, optional_whole_value, place_text, write_place, FieldValue, HeldValue,
    PresentElem, Receiving, Rewrites,
};
use crate::forge::composed_lowering::{self as composed, Held, RecordEnv};
use crate::forge::error::GenerateError;
use crate::forge::model::{AlgorithmValueType, SceType};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::ValueType;
use crate::forge::view::page_call::{argument_type, whole_call};
use crate::model::Action;

/// The name the page is bound to, as the view gives it.
pub(super) const PAGE: &str = "sce_page";

/// A page a statement reads, as the walks over its types give it to a target
/// ([`super::StaticTarget::page_call`]).
pub struct CalledPage<'a> {
    /// The name of the view's document, which names its unit.
    pub view: &'a str,
    /// The field that holds the view's circuit.
    pub circuit: &'a str,
    /// Each argument that gives a parameter its value, in their order.
    pub arguments: Vec<Argument<'a>>,
    /// The seek key the page is read after.
    pub after: After,
    /// The most rows the page shows, an unsigned integer of 32 bits.
    pub limit: String,
    /// The page as the machine holds its record, made of [`PAGE`].
    pub page: String,
}

/// The value an argument gives a parameter of a view.
pub struct Argument<'a> {
    /// The parameter.
    pub parameter: &'a str,
    /// The local the value is held in, and its type, the machine's.
    pub local: String,
    pub ty: String,
    pub value: String,
    /// The local as the view's unit takes it.
    pub crossed: String,
}

/// The seek key a page is read after, in the type the view's unit declares.
pub enum After {
    /// None: the first page.
    None,
    /// One that is always there.
    Present(String),
    /// One that may be absent.
    Optional(String),
}

/// Lower `action`, an `<assign>`, where it takes a page of a view the machine
/// holds; `false`, and nothing written, for any other.
pub(super) fn lower(
    action: &mut Action,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
    rewrites: &Rewrites<'_>,
) -> Result<bool, GenerateError> {
    let Some(call) = whole_call(&action.expr, rewrites.held_views) else {
        return Ok(false);
    };
    let written = action.expr.trim().to_string();
    let location = action.location.trim().to_string();
    let construct = format!("<assign location='{location}' expr='{written}'>");
    let refused = |why: String| GenerateError::unsupported(format!("{construct}: {why}"));
    let target = rewrites.target();
    let unlowered = || {
        refused(format!(
            "a page of a view has no {} lowering yet (docs/adr/0194, D6)",
            target.name()
        ))
    };
    let (Some(view), Some(circuit)) = (
        call.held.resolved.as_ref(),
        rewrites.view_circuits.get(&call.held.id),
    ) else {
        return Err(unlowered());
    };
    let (Some(page), Some(names), Some(spelling)) = (
        view.page.as_ref(),
        rewrites.composed.as_ref(),
        target.composed_spelling(rewrites.machine),
    ) else {
        return Err(unlowered());
    };
    let alias = rewrites
        .scope
        .variables
        .iter()
        .find(|variable| variable.id == location)
        .and_then(|variable| variable.value_type.as_ref())
        .and_then(AlgorithmValueType::record_alias)
        .ok_or_else(|| refused("its location is no record variable".to_string()))?;
    let [arguments @ .., after, limit] = call.args.as_slice() else {
        return Err(refused("it names no seek key and no limit".to_string()));
    };
    let documents = held_enum_documents(rewrites);

    let mut can_fail = false;
    let mut held = Vec::with_capacity(arguments.len());
    for (at, ((name, ty), argument)) in page.parameters.iter().zip(arguments).enumerate() {
        let ty = argument_type(ty, page, &rewrites.type_scope).map_err(refused)?;
        let argument = &written[argument.clone()];
        let value = held_argument(argument, &ty, ctx, renames, rewrites, &construct)?;
        can_fail |= value.can_fail;
        let local = format!("sce_arg{at}");
        crossed_from_unit(&ty, None, names, &*spelling, rewrites).map_err(refused)?;
        held.push(Argument {
            parameter: name,
            ty: composed::machine_type(&ty, None, &names.records, &names.enums, &*spelling)
                .map_err(refused)?,
            value: value.text,
            crossed: composed::into_unit(
                &ty,
                None,
                &names.records,
                &names.enums,
                &documents,
                &*spelling,
                &Held::place(local.clone()),
            )
            .map_err(refused)?,
            local,
        });
    }

    let after = &written[after.clone()];
    let after = if is_null_literal(after) {
        After::None
    } else {
        let (path, place) = crate::forge::expr::written_place(after)
            .and_then(|path| ctx.value_of(&path).map(|place| (path, place)))
            .ok_or_else(|| refused(format!("`{after}` names no place this build typed")))?;
        let key = composed::held_place(&place, &names.records).map_err(refused)?;
        let within = key.within.as_deref();
        let at = place_text(&path, ctx, renames, target, &*spelling).map_err(refused)?;
        let crossed = composed::into_unit(
            &key.ty,
            within,
            &names.records,
            &names.enums,
            &documents,
            &*spelling,
            &at,
        )
        .map_err(refused)?;
        crossed_from_unit(&key.ty, within, names, &*spelling, rewrites).map_err(refused)?;
        // The seek key is the one value made in a unit's record.
        let mut sought = composed::Reached::default();
        composed::held_records(&key.ty, within, &names.records, &mut sought).map_err(refused)?;
        for record in &sought.records {
            let schema = names.records.record(None, record).map_err(refused)?.schema;
            rewrites
                .crossed_imports
                .borrow_mut()
                .extend(target.schema_import(&schema.name));
        }
        match key.ty {
            ValueType::Optional { .. } => After::Optional(crossed),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => After::Present(crossed),
        }
    };

    let limit = held_argument(
        &written[limit.clone()],
        &ValueType::Scalar(SceType::Uint32),
        ctx,
        renames,
        rewrites,
        &construct,
    )?;
    can_fail |= limit.can_fail;

    let taken = ValueType::Record {
        alias: alias.to_string(),
    };
    let made = composed::from_unit(
        &taken,
        None,
        &names.records,
        &names.enums,
        &documents,
        &*spelling,
        &Held::place(PAGE),
    )
    .map_err(refused)?;
    crossed_from_unit(&taken, None, names, &*spelling, rewrites).map_err(refused)?;
    let value = target
        .page_call(&CalledPage {
            view: &view.document,
            circuit,
            arguments: held,
            after,
            limit: limit.text,
            page: made,
        })
        .ok_or_else(unlowered)?;

    let write = |v: &str| write_place(rewrites, renames, &location, v, FieldValue::Plain);
    (action.native_code, action.native_fails) = if can_fail {
        (
            target.receiving_write_of(
                &write,
                &value,
                &target.record_type(rewrites.machine, alias),
                &execution_failure(rewrites, &construct),
            ),
            true,
        )
    } else {
        (write(&value), false)
    };
    Ok(true)
}

/// The value `written` computes for a parameter of the type `ty`, in the type
/// the machine holds one in: held to its bound where it has one, which a text
/// not proven to fit can fail, as a store into a variable of the type is.
fn held_argument(
    written: &str,
    ty: &ValueType,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
    rewrites: &Rewrites<'_>,
    construct: &str,
) -> Result<Receiving, GenerateError> {
    let target = rewrites.target();
    let unlowered = |why: String| {
        GenerateError::unsupported(format!(
            "{construct}: `{written}` has no {} lowering: {why}",
            target.name()
        ))
    };
    let bounded = |slot: InferredType| {
        rewrites
            .bounded_value(written, ctx, renames, slot)
            .map_err(|refusal| unlowered(refusal.error.to_string()))
    };
    match ty {
        ValueType::Scalar(scalar) => rewrites
            .receiving(written, ctx, renames, InferredType::from_sce_type(scalar))
            .map_err(|refusal| unlowered(refusal.error.to_string())),
        ValueType::Text { max } => {
            let proven = fitting_text_bound(written, ctx, max.max);
            let capacity = max.max;
            Ok(HeldValue::Text { capacity, proven }.hold(target, bounded(InferredType::Str)?))
        }
        ValueType::Bytes { max } => {
            Ok(HeldValue::Bytes { capacity: max.max }.hold(target, bounded(InferredType::Bytes)?))
        }
        ValueType::JsonObject(_) => {
            held_object(written, ty, ctx, renames, rewrites).map_err(unlowered)
        }
        ValueType::Optional { elem } => {
            let (elem, bound) = match &**elem {
                ValueType::Scalar(scalar) => (scalar.clone(), None),
                ValueType::Text { max } => (SceType::String, Some(max.max)),
                ValueType::Bytes { max } => (SceType::Bytes, Some(max.max)),
                ValueType::Regexp { .. }
                | ValueType::Optional { .. }
                | ValueType::Record { .. }
                | ValueType::Union { .. }
                | ValueType::List { .. }
                | ValueType::Map { .. }
                | ValueType::Set { .. }
                | ValueType::Decimal(_)
                | ValueType::Param { .. }
                | ValueType::JsonObject(_)
                | ValueType::Inductive { .. } => return Err(unlowered(format!("it is a `{ty}`"))),
            };
            let place = optional_place(target, rewrites.machine, PresentElem::Scalar(elem), bound);
            optional_whole_value(written, &place, ctx, renames, rewrites, construct)
        }
        ValueType::Regexp { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => Err(unlowered(format!("it is a `{ty}`"))),
    }
}

/// The JSON object of no schema the place `written` names, copied into the type
/// `ty` the machine holds a parameter's in, whose bounds the judge proved are at
/// least its own, so the copy cannot fail (docs/adr/0163, "Amendment
/// (2026-12-25)", A1). `Err` says why there is none.
fn held_object(
    written: &str,
    ty: &ValueType,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
    rewrites: &Rewrites<'_>,
) -> Result<Receiving, String> {
    let target = rewrites.target();
    let (Some(names), Some(spelling)) = (
        rewrites.composed.as_ref(),
        target.composed_spelling(rewrites.machine),
    ) else {
        return Err(format!("{} spells none", target.name()));
    };
    let (path, place) = crate::forge::expr::written_place(written)
        .and_then(|path| ctx.value_of(&path).map(|place| (path, place)))
        .ok_or_else(|| "it names no place this build typed".to_string())?;
    let held = composed::held_place(&place, &names.records)?;
    let copy = composed::copier(
        &held.ty,
        held.within.as_deref(),
        ty,
        None,
        &names.records,
        &names.enums,
        &*spelling,
        &place_text(&path, ctx, renames, target, &*spelling)?,
    )?;
    Ok(Receiving::cannot_fail(copy))
}
