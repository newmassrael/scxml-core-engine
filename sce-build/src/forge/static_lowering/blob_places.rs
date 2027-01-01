// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where the saved state of a machine holds its references to blobs
//! (docs/adr/0153, D4): what a host walks to name, beside the state it keeps,
//! every blob that state reaches.
//!
//! The places are read off the types the saved state is written from, by the walk
//! that finds each record a restore grows ([`super::records_held`]): a reference is
//! the record of one document, wherever a type names it. A variable is saved by its
//! id and an event by the JSON of its data, so a place is named by either and the
//! steps below it. A child session is saved inside its parent's state with its own
//! variables and events, so its places are its own document's: a parent names the
//! children that have any.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{records_held, starts_child, SavedHeldStep};
use crate::forge::blob_ref::BLOB_REF_DOCUMENT;
use crate::forge::http_form::FORM_FIELD;
use crate::forge::standard_host::{self, host_invokes};
use crate::forge::typed_invoke::completion_of;
use crate::forge::value_path::{statechart_scope, variable_place};
use crate::forge::value_type::{TypeScope, ValueType};
use crate::model::{Datamodel, SCXMLModel, UnsupportedInvokeInfo};

/// The places of a machine's own variables and events and of what it asks a host, each
/// by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct StaticBlobPlaces {
    /// Each place below a variable, by the variable's id, in document order.
    pub variables: Vec<StaticBlobPlace>,
    /// Each place below the data of an event the document has a schema for, by
    /// the event's name, ordered by it: an event the machine is sent, and one it
    /// sends, which waits in its state where the send is delayed. What a host
    /// completes a typed invocation with is the event `done.invoke.<id>`'s.
    pub events: Vec<StaticBlobPlace>,
    /// Each place below a `<param>` of a typed host-run `<invoke>`, by its `type`, the
    /// first step the name of the `<param>`, ordered by both: what the state keeps
    /// while the invocation runs.
    pub requests: Vec<StaticBlobPlace>,
}

/// A place a reference stands in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StaticBlobPlace {
    /// The variable, the event, or the type of the invocation.
    pub of: String,
    /// The steps from its value to the reference.
    pub path: Vec<SavedHeldStep>,
}

impl StaticBlobPlaces {
    fn is_empty(&self) -> bool {
        self.variables.is_empty() && self.events.is_empty() && self.requests.is_empty()
    }
}

/// The places of `model`, or `None` where neither its own types nor those of a
/// child it starts reach a reference: such a machine keeps no blob, and is
/// generated as it was before there were any.
pub(super) fn of(model: &SCXMLModel) -> Option<StaticBlobPlaces> {
    let own = own(model);
    (!own.is_empty() || starts_one(model)).then_some(own)
}

/// Whether the state of a machine of `model`, or of a child it starts, may hold a
/// reference to a blob. A child's answer is the one the parse recorded on its
/// `<invoke>` ([`crate::model::InvokeSessionCommon::child_keeps_blobs`]).
pub fn kept_in_tree(model: &SCXMLModel) -> bool {
    !own(model).is_empty() || starts_one(model)
}

/// The type of the first host operation `model` starts that may make a blob for its
/// session: a put, or an exchange that may stream its answer into one. What the
/// machines `model` carries start is their own documents'.
pub fn makes_one(model: &SCXMLModel) -> Option<&'static str> {
    host_invokes(model).find_map(|info| match info.invoke_type.as_str() {
        standard_host::BLOB_PUT => Some(standard_host::BLOB_PUT),
        standard_host::HTTP_EXCHANGE => {
            answers_with_blobs(info).then_some(standard_host::HTTP_EXCHANGE)
        }
        _ => None,
    })
}

fn starts_one(model: &SCXMLModel) -> bool {
    starts_child(model, &|common| common.child_keeps_blobs, &|candidate| {
        candidate.child_keeps_blobs
    })
}

fn own(model: &SCXMLModel) -> StaticBlobPlaces {
    if model.datamodel != Datamodel::SceStatic {
        return StaticBlobPlaces::default();
    }
    let scope = statechart_scope(model);
    let variables = model
        .variables
        .iter()
        .chain(model.states.values().flat_map(|s| s.datamodel.iter()))
        .filter_map(|var| Some((var.id.as_str(), variable_place(var)?.ty)))
        .flat_map(|(id, ty)| below(id, &ty, &scope))
        .collect();
    // By the event, so that an event two aliases name is listed once. The library's
    // record of a host operation is the data of an event only in a document that
    // names the event.
    let mut events: BTreeMap<String, &str> = model
        .imported_records
        .iter()
        .filter(|(alias, schema)| {
            !is_operation_record(model, alias) || model.events.contains(&schema.event_name)
        })
        .map(|(alias, schema)| (schema.event_name.clone(), alias.as_str()))
        .collect();
    // Two invocations of one type may ask with two records, as one whose schema the
    // document names does. A field no `<param>` supplies names nothing.
    let mut requests: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
    let mut forms: BTreeSet<(&str, &str)> = BTreeSet::new();
    for info in host_invokes(model) {
        // The form an exchange sends is a record of its own schema in the
        // request's one field (docs/adr/0150, D4).
        if model.imported_records.contains_key(&info.form_schema) {
            forms.insert((info.invoke_type.as_str(), info.form_schema.as_str()));
        }
        if model.imported_records.contains_key(info.request_record()) {
            requests.extend(info.base.params.iter().map(|param| {
                (
                    info.invoke_type.as_str(),
                    info.request_record(),
                    param.name.as_str(),
                )
            }));
        }
        if model.imported_records.contains_key(info.result_record()) && answers_with_blobs(info) {
            events.insert(completion_of(&info.base.invoke_id), info.result_record());
        }
    }
    let below_record = |of: &str, alias: &str| {
        let record = ValueType::Record {
            alias: alias.to_string(),
        };
        below(of, &record, &scope)
    };
    let events = events
        .iter()
        .flat_map(|(event, alias)| below_record(event, alias))
        .collect();
    let mut asked: Vec<StaticBlobPlace> = Vec::new();
    for (invoke_type, alias, param) in requests {
        for place in below_record(invoke_type, alias) {
            let of_param =
                matches!(place.path.first(), Some(SavedHeldStep::Field { id }) if id == param);
            if of_param && !asked.contains(&place) {
                asked.push(place);
            }
        }
    }
    for (invoke_type, alias) in forms {
        for mut place in below_record(invoke_type, alias) {
            let form = SavedHeldStep::Field {
                id: FORM_FIELD.to_string(),
            };
            place.path.insert(0, form);
            if !asked.contains(&place) {
                asked.push(place);
            }
        }
    }
    StaticBlobPlaces {
        variables,
        events,
        requests: asked,
    }
}

/// Whether the record `model` imports as `alias` is the library's of a standard host
/// operation, its request or its result.
fn is_operation_record(model: &SCXMLModel, alias: &str) -> bool {
    let Some(import) = model.forge_imports.iter().find(|i| i.alias == alias) else {
        return false;
    };
    let identity = crate::forge::stdlib::identity(Path::new(&import.src));
    standard_host::TYPES.iter().any(|operation| {
        operation
            .request
            .into_iter()
            .chain(Some(operation.result))
            .any(|record| standard_host::document(record) == identity)
    })
}

/// Whether the host may complete the invocation `info` with a blob: not where it is
/// an exchange whose document says in writing that its answer is none.
fn answers_with_blobs(info: &UnsupportedInvokeInfo) -> bool {
    info.invoke_type != standard_host::HTTP_EXCHANGE
        || !info.base.params.iter().any(|param| {
            param.name == standard_host::RESPONSE_TO_BLOB && param.expr.trim() == "false"
        })
}

/// Each place a reference stands in below a value of `ty` that `of` names.
fn below(of: &str, ty: &ValueType, scope: &TypeScope) -> Vec<StaticBlobPlace> {
    let mut held = Vec::new();
    records_held(ty, scope, &mut Vec::new(), 0, &mut held);
    held.into_iter()
        .filter(|(record, _)| record.identity == BLOB_REF_DOCUMENT)
        .map(|(_, path)| StaticBlobPlace {
            of: of.to_string(),
            path,
        })
        .collect()
}
