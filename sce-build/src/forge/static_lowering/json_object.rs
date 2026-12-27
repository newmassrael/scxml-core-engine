// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a statechart holds a JSON object of no schema (docs/adr/0163, "Amendment
//! (2026-12-25)", A1), on a target that holds one
//! ([`StaticTarget::holds_json_objects`]).
//!
//! A value is copied, read out of an event's data and written into a send by the
//! one walk over a composed value ([`crate::forge::composed_lowering`]), so what
//! is here is a variable's field, which no other variable's rule declares, the
//! absent value of a place that may hold none, and the depths the parts of a text
//! are held to before it is read (A4).

use crate::literal_escape::escape_rust;
use std::collections::BTreeMap;

use super::{absent_value, Rewrites, StaticField, StaticTarget};

use crate::forge::composed_lowering::{machine_type, Copied, StatechartRecords};
use crate::forge::error::GenerateError;
use crate::forge::value_type::{
    json_object_places, own_container_depth, JsonObjectPlace, JsonStep, SizeError, TypeScope,
    ValueType, JSON_OBJECT_LANDING,
};
use crate::model::{SCXMLModel, Variable};

/// The name a saved state's description gives the present value of an optional
/// JSON object of no schema ([`StaticField::saved_elem`]).
const SAVED_ELEM: &str = "json_object";

/// The field a variable of `optional<json_object[...]>` is held in, or `None`
/// for a variable of any other type: the value in the type the target holds one
/// in, absent where the machine starts. The rules were held where the document
/// was judged ([`crate::forge::static_datamodel::check`]), a variable that is
/// never absent among them, so a refusal here names a model the judge never
/// read.
pub(super) fn variable_field(
    var: &Variable,
    model: &SCXMLModel,
    target: &dyn StaticTarget,
    machine: &str,
) -> Result<Option<StaticField>, GenerateError> {
    let Some(written) = var
        .value_type
        .as_ref()
        .filter(|ty| ty.json_object().is_some())
    else {
        return Ok(None);
    };
    let what = format!(
        "<data id=\"{}\" sce:type=\"{}\">",
        var.id,
        written.as_attr()
    );
    let refused = |why: String| {
        GenerateError::unsupported_at(
            format!("{what}: {why} ({JSON_OBJECT_LANDING})"),
            var.source_location.clone(),
        )
    };
    let ty = written
        .clone()
        .bounded()
        .map_err(|_| refused("it states no bound".to_string()))?;
    let ValueType::Optional { elem } = &ty else {
        return Err(refused(
            "nothing writes the value it would start at".to_string(),
        ));
    };
    let spelling = target
        .composed_spelling(machine)
        .ok_or_else(|| refused(format!("{} spells none", target.name())))?;
    let held = StatechartRecords::of(model);
    let typed = |ty: &ValueType| {
        machine_type(ty, None, &held, &BTreeMap::new(), &*spelling).map_err(refused)
    };
    let (present, field) = (typed(elem)?, typed(&ty)?);
    Ok(Some(StaticField {
        start: None,
        id: var.id.clone(),
        name: target.field_name(&var.id),
        ty: field.clone(),
        init: absent_value(target, &present, &what)?,
        published: var.is_published(),
        // Its text is its own, so a host is lent it and the snapshot clones it,
        // as a union is.
        view: target.whole_value_view(&field),
        read: None,
        bound: None,
        saved_kind: "optional",
        saved_type: present,
        saved_elem: Some(SAVED_ELEM),
        saved_map: None,
        elem_ty: None,
        elem_bound: None,
        reader: None,
        holds_bytes: false,
        regexp_states: None,
        seeded: false,
        module_parameter: false,
        starts_empty: false,
        starts_maps: None,
        parts: Vec::new(),
        open: None,
        rows: false,
    }))
}

/// The absent value an `<assign>` of `null` puts into `location`, a place of
/// `to`, as the copy a whole value is; `None` where `to` holds no optional JSON
/// object of no schema.
pub(super) fn absent_copy(
    to: &ValueType,
    location: &str,
    rewrites: &Rewrites<'_>,
) -> Result<Option<Copied>, GenerateError> {
    let Some(elem) = to
        .optional_elem()
        .filter(|elem| elem.json_object().is_some())
    else {
        return Ok(None);
    };
    let target = rewrites.target();
    let refused = |why: String| {
        GenerateError::unsupported(format!(
            "<assign location=\"{location}\" expr=\"null\">: {why} ({JSON_OBJECT_LANDING})"
        ))
    };
    let (Some(names), Some(spelling)) = (
        rewrites.composed.as_ref(),
        target.composed_spelling(rewrites.machine),
    ) else {
        return Err(refused(format!("{} spells none", target.name())));
    };
    let present =
        machine_type(elem, None, &names.records, &names.enums, &*spelling).map_err(refused)?;
    Ok(Some(Copied {
        value: absent_value(target, &present, location)?,
        source: None,
    }))
}

/// How a saved state's shape spells `shaped`, the type a present value of a
/// variable is: as a document writes it, but for a JSON object of no schema, whose
/// three bounds are its type's own and are spelled by their numbers, so a bound
/// moved is another shape and the name a build moves one by is none (docs/adr/0163,
/// "Amendment (2026-12-25)", A6).
pub(super) fn shape_spelling(shaped: &crate::forge::model::AlgorithmValueType) -> String {
    match shaped.json_object() {
        Some(object) => object.by_numbers().to_string(),
        None => shaped.as_attr(),
    }
}

/// What the text a `<sce:lift>` reads as the record or union `alias` is held to
/// before it is read: the levels of the value's own types, and each place that
/// holds a JSON object of no schema, whose part is held to that object's own
/// (docs/adr/0163, "Amendment (2026-12-25)", A4).
pub(super) fn lifted_depths(
    alias: &str,
    scope: &TypeScope,
) -> Result<(u32, Vec<JsonObjectPlace>), SizeError> {
    let lifted = crate::forge::lift::lifted_type(alias, scope);
    Ok((
        own_container_depth(&lifted, scope)?,
        json_object_places(&lifted, scope)?,
    ))
}

/// `places` as the Rust runtime reads them
/// (`::sce_rust_runtime::event_payload::JsonPlace`).
pub(super) fn rust_places(places: &[JsonObjectPlace]) -> String {
    const PAYLOAD: &str = "::sce_rust_runtime::event_payload";
    let said = |text: &str| escape_rust(text.to_string());
    let places: Vec<String> = places
        .iter()
        .map(|place| {
            let way: Vec<String> = place
                .way
                .iter()
                .map(|step| match step {
                    JsonStep::Member(name) => format!("{PAYLOAD}::Way::Member(\"{}\")", said(name)),
                    JsonStep::Each => format!("{PAYLOAD}::Way::Each"),
                    JsonStep::Case { tag, variant } => format!(
                        "{PAYLOAD}::Way::Case {{ tag: \"{}\", variant: \"{}\" }}",
                        said(tag),
                        said(variant)
                    ),
                })
                .collect();
            format!(
                "{PAYLOAD}::JsonPlace {{ way: &[{}], depth: {} }}",
                way.join(", "),
                place.ty.depth.max
            )
        })
        .collect();
    format!("&[{}]", places.join(", "))
}

/// The statement that holds the delivery `data` of `event` to the depth of each
/// JSON object of no schema its record holds, before the Rust machine reads it
/// (docs/adr/0163, "Amendment (2026-12-25)", A4); empty where it holds none. The
/// record is the one the event's schema is held under, a derived one of a
/// completion or a journal's page among them.
pub fn rust_delivery_depths(model: &SCXMLModel, event: &str) -> String {
    let Some(schema) = model.imported_event_schemas.get(event) else {
        return String::new();
    };
    let Some(place) = crate::forge::value_path::payload_place(model, &schema.name) else {
        return String::new();
    };
    // A type with no depth is refused where its record is read.
    let scope = crate::forge::value_path::statechart_scope(model);
    let places = json_object_places(&place.ty, &scope).unwrap_or_default();
    if places.is_empty() {
        return String::new();
    }
    format!(
        "::sce_rust_runtime::event_payload::held_to_depths(data, {})?;\n                ",
        rust_places(&places)
    )
}
