// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A slot lent on (docs/adr/0111, D7): what a statechart does with a byte
//! string that holds the slot a pool lent it in.
//!
//! Two fields of the data of an event hold such a slot:
//!
//! - **a lent field**, one an imported event schema declares `sce:lent="true"`
//!   ([`lent_fields`]): a host hands the machine a view of bytes that lie in a
//!   slot, which holds the slot by a hold of its own;
//! - **a row's byte string an argument lends** ([`rows_lent_on`]): a byte string
//!   the record of a row of a link pumped over its rx-pool carries as a field of
//!   its own, whose event holds the frame's slot (D4).
//!
//! Either is read by an `<sce:arg lent="true">` of an `<sce:action>` that names
//! it whole, which hands the host the view in place of the bytes, and by
//! nothing else ([`check`]): the machine routes the slot and never reads it. An
//! event whose schema declares a lent field is its host's to make, so no
//! `<send>` or `<raise>` makes one, and a statechart of any data model but
//! `sce-static`, or one whose own readers read the text of every event, imports
//! no such schema: a lent field has no form as text.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::{ForgeError, Located};
use crate::forge::link_handle::carried_field;
use crate::forge::value_type::ValueType;
use crate::model::{Action, Datamodel, Param, SCXMLModel};
use crate::scxml_semantic::ScxmlSemanticError;

/// The action type of an `<sce:action>`, the one statement an argument lends
/// from.
const HOST_ACTION: &str = "native_action";

/// Why a byte string that holds a slot is read only where it is lent on.
pub const READ_RULE: &str = "a byte string that holds the slot a pool lent it in \
     is read by an <sce:arg lent=\"true\"> that hands it to the host whole, and by \
     nothing else: the machine routes the slot and never reads its bytes; a machine \
     that reads them declares the field bytes[N] and is handed them (docs/adr/0111, \
     D7)";

/// What the door of a machine says of a delivery of an event whose schema holds
/// a lent field and that carries no payload (docs/adr/0111, D7): text a host or
/// a peer handed the machine under the event's name, an entry of a save. Such
/// an event is its host's to make, and a view of a slot has no form as text, so
/// no delivery's text is lifted into one; the lanes say it behind the event's
/// name, as they say [`crate::forge::link_coupling::NO_RECORD_OF_ITS_LINK`].
pub const NO_TEXT_OF_A_LENT_SLOT: &str =
    "the event holds a slot lent on, which its host hands the machine, and this delivery \
     carries no view of one";

/// The lent fields of the data of each event an imported event schema types,
/// in the order the schema declares them, by the event: each field the schema
/// declares `sce:lent="true"`. An event whose schema declares none is not here.
pub fn lent_fields(model: &SCXMLModel) -> BTreeMap<String, Vec<String>> {
    model
        .imported_event_schemas
        .iter()
        .filter_map(|(event, schema)| {
            let fields: Vec<String> = schema
                .fields
                .iter()
                .filter(|field| field.lent)
                .map(|field| field.id.clone())
                .collect();
            (!fields.is_empty()).then(|| (event.clone(), fields))
        })
        .collect()
}

/// Whether `field` of the data of `event` is a byte string a row of a link the
/// statechart imports carries as a field of its own record, of a link pumped
/// over its rx-pool: a field whose event holds its frame's slot where the lane
/// holds one, which an argument may lend on.
fn row_byte_string(model: &SCXMLModel, event: &str, field: &str) -> bool {
    let pumped = model
        .link_kinds
        .iter()
        .any(|kind| kind.frames_pool.is_some() && kind.rows.iter().any(|row| row == event));
    pumped
        && model
            .imported_event_schemas
            .get(event)
            .and_then(|record| record.fields.iter().find(|f| f.id == field))
            .is_some_and(|f| matches!(f.sce_type, ValueType::Bytes { .. }))
}

/// The events a block's content is run for: those its transition names, none
/// for content no transition holds.
fn events_of(block: &crate::model::ContentBlock<'_>) -> Vec<String> {
    block
        .transition()
        .map(|transition| {
            transition
                .event
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Each argument that lends, with the events the content it stands in is run
/// for, in document order.
fn lending_arguments(model: &SCXMLModel) -> Vec<(Vec<String>, &str, &Action, &Param)> {
    let mut found = Vec::new();
    for block in model.content_blocks_in_document_order() {
        let events = events_of(&block);
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == HOST_ACTION {
                    for param in action.params.iter().filter(|param| param.lent) {
                        found.push((events.clone(), block.state, action, param));
                    }
                }
            });
        }
    }
    found
}

/// The byte strings of rows an argument lends, by the row's event: each field
/// `f` of `_event.data.f` an `<sce:arg lent="true">` names in content run for
/// an event a row of a link raises. Read once [`check`] has held each argument
/// to what it may lend.
pub fn rows_lent_on(model: &SCXMLModel) -> BTreeMap<String, BTreeSet<String>> {
    let mut lent: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (events, _, _, param) in lending_arguments(model) {
        let Some(field) = carried_field(&param.expr) else {
            continue;
        };
        for event in events.iter().filter(|event| model.is_link_row(event)) {
            lent.entry(event.clone())
                .or_default()
                .insert(field.to_string());
        }
    }
    lent
}

/// Whether `model` holds a slot lent on anywhere: a lent field of a schema it
/// imports, or an argument that lends.
pub fn lends(model: &SCXMLModel) -> bool {
    !lent_fields(model).is_empty() || !lending_arguments(model).is_empty()
}

/// Where a param or an action was written, for a refusal of it.
fn written_at(
    location: Option<&crate::forge::error::SourceLocation>,
) -> (Option<u32>, Option<u32>) {
    (
        location.and_then(|at| at.line),
        location.and_then(|at| at.col),
    )
}

/// The refusal `rule` of `construct`, observing `observed`, in the content of
/// `state`, where it was written.
fn refusal(
    construct: String,
    rule: String,
    state: &str,
    observed: String,
    at: (Option<u32>, Option<u32>),
    diag_label: &str,
) -> Located<ForgeError> {
    Located::new(
        ScxmlSemanticError::StaticDatamodelRule {
            construct,
            datamodel: Datamodel::SceStatic.as_str().to_string(),
            rule,
            state: state.to_string(),
            observed: Some(observed),
        }
        .into(),
        diag_label,
        at.0,
        at.1,
    )
}

/// What `param`, an argument that lends, in content run for `events`, is
/// refused for: its `expr` names a field of the event's data whole, which
/// every event the content is run for carries as a lent field or as a row's
/// byte string of a link pumped over its rx-pool. None where it keeps that.
fn lending_refusal(
    model: &SCXMLModel,
    schema: &BTreeMap<String, Vec<String>>,
    events: &[String],
    param: &Param,
) -> Option<String> {
    let written = param.expr.trim();
    let Some(field) = carried_field(written) else {
        return Some(format!(
            "an argument that lends names a field of the event's data whole, \
             _event.data.<field>, and `{written}` is no such place (docs/adr/0111, D7)"
        ));
    };
    if events.is_empty() {
        return Some(format!(
            "{written} is a field of the event a transition takes, and this content is run for \
             no event, so it names no slot (docs/adr/0111, D7)"
        ));
    }
    for event in events {
        let lent = schema
            .get(event)
            .is_some_and(|fields| fields.iter().any(|f| f == field));
        if !lent && !row_byte_string(model, event, field) {
            return Some(format!(
                "the event {event} carries in {field} no slot to lend: an argument that lends \
                 names a field an imported event schema declares sce:lent=\"true\", or a byte \
                 string the record of a row of a link pumped over its rx-pool carries, in every \
                 event its transition takes (docs/adr/0111, D7)"
            ));
        }
    }
    None
}

/// Each text of `action` an expression is written in, by the attribute that
/// holds it: what a read of a slot that does not lend it is found in. An
/// argument that lends is judged apart, and is not here.
fn read_texts(action: &Action) -> Vec<(String, &str)> {
    let mut texts: Vec<(String, &str)> = [
        ("expr", action.expr.as_str()),
        ("cond", action.cond.as_str()),
        ("array", action.array.as_str()),
        ("location", action.location.as_str()),
        ("contentexpr", action.contentexpr.as_str()),
        ("eventexpr", action.eventexpr.as_str()),
        ("targetexpr", action.targetexpr.as_str()),
        ("typeexpr", action.typeexpr.as_str()),
        ("delayexpr", action.delayexpr.as_str()),
        ("sendidexpr", action.sendidexpr.as_str()),
        ("namelist", action.namelist.as_str()),
        ("sce:answers", action.answers.as_str()),
        ("sce:origin", action.observed_origin.as_str()),
        ("sce:version", action.observed_version.as_str()),
    ]
    .into_iter()
    .filter(|(_, text)| !text.trim().is_empty())
    .map(|(attribute, text)| (attribute.to_string(), text))
    .collect();
    for param in action.params.iter().filter(|param| !param.lent) {
        let element = if action.action_type == HOST_ACTION {
            "sce:arg"
        } else {
            "param"
        };
        if !param.expr.trim().is_empty() {
            texts.push((
                format!("<{element} name=\"{}\"> expr", param.name),
                param.expr.as_str(),
            ));
        }
        if !param.location.trim().is_empty() {
            texts.push((
                format!("<{element} name=\"{}\"> location", param.name),
                param.location.as_str(),
            ));
        }
    }
    texts
}

/// The element `action` is written as, for a refusal of it.
fn element_of(action: &Action) -> String {
    match action.action_type.as_str() {
        HOST_ACTION => format!("<sce:action name=\"{}\">", action.native_action_name),
        other => format!("<{other}>"),
    }
}

/// Hold every slot `model` is lent to what D7 admits (docs/adr/0111): a
/// statechart that imports a schema with a lent field is `sce-static` and
/// autoforwards no event; each argument that lends names a field that holds a
/// slot in every event its transition takes; nothing else reads such a field,
/// a transition's `cond` among them; and no `<send>` or `<raise>` makes an
/// event whose schema declares one. Each refusal is
/// `scxml/static-datamodel-rule`, where the statement is written. Run once the
/// statechart's imports resolve and the rows of its links are bound.
pub fn check(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let schema = lent_fields(model);
    let lending = lending_arguments(model);
    if schema.is_empty() && lending.is_empty() {
        return Ok(());
    }
    if model.datamodel != Datamodel::SceStatic {
        let observed = schema
            .iter()
            .next()
            .map(|(event, fields)| format!("{event}: {}", fields[0]))
            .or_else(|| {
                lending
                    .first()
                    .map(|(_, _, _, param)| param.expr.trim().to_string())
            })
            .unwrap_or_default();
        return Err(refusal(
            "<scxml datamodel>".to_string(),
            format!(
                "a statechart that is lent a slot is datamodel=\"sce-static\": a byte string \
                 that holds a slot has no form as text, and the readers of every other data \
                 model read the text of an event's data (docs/adr/0111, D7); this one is \
                 datamodel=\"{}\"",
                model.datamodel.as_str()
            ),
            "",
            observed,
            (None, None),
            diag_label,
        ));
    }
    if let Some((event, fields)) = schema.iter().next() {
        let field = &fields[0];
        let held = format!(
            "the event {event} carries in {field} a slot a pool lent, which has no form as text"
        );
        if let Some(invoke) = model.invokes.iter().find(|invoke| invoke.autoforward()) {
            return Err(refusal(
                "<invoke autoforward=\"true\">".to_string(),
                format!(
                    "{held}, and an autoforwarded child is handed the text of every event the \
                     machine takes (docs/adr/0111, D7)"
                ),
                "",
                invoke.base().invoke_id.clone(),
                (None, None),
                diag_label,
            ));
        }
    }
    for (events, state, action, param) in &lending {
        if let Some(rule) = lending_refusal(model, &schema, events, param) {
            return Err(refusal(
                format!("<sce:arg name=\"{}\" lent=\"true\">", param.name),
                rule,
                state,
                param.expr.trim().to_string(),
                written_at(
                    param
                        .source_location
                        .as_ref()
                        .or(action.source_location.as_ref()),
                ),
                diag_label,
            ));
        }
    }
    let rows = rows_lent_on(model);
    for block in model.content_blocks_in_document_order() {
        let events = events_of(&block);
        let held: BTreeSet<&str> = events
            .iter()
            .flat_map(|event| {
                schema
                    .get(event)
                    .into_iter()
                    .flatten()
                    .chain(rows.get(event).into_iter().flatten())
                    .map(String::as_str)
            })
            .collect();
        if let Some(transition) = block.transition() {
            if let Some(field) = held.iter().find(|field| {
                crate::forge::expr::references_event_data_field_lexically(&transition.cond, field)
            }) {
                let at = transition
                    .cond_spelling
                    .as_ref()
                    .map_or((None, None), |at| (Some(at.row()), Some(at.col())));
                return Err(refusal(
                    "<transition cond>".to_string(),
                    READ_RULE.to_string(),
                    block.state,
                    format!("_event.data.{field}"),
                    at,
                    diag_label,
                ));
            }
        }
        let mut refused: Option<Located<ForgeError>> = None;
        for action in block.actions() {
            action.walk(&mut |action| {
                if refused.is_some() {
                    return;
                }
                // An event whose schema declares a lent field is made by its
                // host alone.
                if matches!(action.action_type.as_str(), "send" | "raise") {
                    if let Some(fields) = schema.get(action.event.trim()) {
                        refused = Some(refusal(
                            format!("<{} event=\"{}\">", action.action_type, action.event),
                            format!(
                                "the event {} carries in {} a slot a pool lent, which no \
                                 statement makes: its host hands the machine the view that \
                                 holds the slot, and a statement holds none (docs/adr/0111, D7)",
                                action.event, fields[0]
                            ),
                            block.state,
                            action.event.clone(),
                            written_at(action.source_location.as_ref()),
                            diag_label,
                        ));
                        return;
                    }
                }
                if held.is_empty() {
                    return;
                }
                for (attribute, text) in read_texts(action) {
                    if let Some(field) = held.iter().find(|field| {
                        crate::forge::expr::references_event_data_field_lexically(text, field)
                    }) {
                        refused = Some(refusal(
                            format!("{} {attribute}", element_of(action)),
                            READ_RULE.to_string(),
                            block.state,
                            format!("_event.data.{field}"),
                            written_at(action.source_location.as_ref()),
                            diag_label,
                        ));
                        return;
                    }
                }
            });
        }
        if let Some(refused) = refused {
            return Err(refused);
        }
    }
    Ok(())
}
