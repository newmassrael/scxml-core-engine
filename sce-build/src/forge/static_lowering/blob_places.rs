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

use super::{records_held, starts_child, SavedHeldStep};
use crate::forge::blob_ref::BLOB_REF_DOCUMENT;
use crate::forge::standard_host::host_invokes;
use crate::forge::typed_invoke::completion_of;
use crate::forge::value_path::{statechart_scope, variable_place};
use crate::forge::value_type::{TypeScope, ValueType};
use crate::model::{Datamodel, SCXMLModel};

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
    /// Each place below the request of a typed host-run `<invoke>`, by its `type`,
    /// the first step its `<param>`, ordered by both: what the state keeps while the
    /// invocation runs.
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
    // By the event, so that an event two aliases name is listed once.
    let mut events: BTreeMap<String, &str> = model
        .imported_records
        .iter()
        .map(|(alias, schema)| (schema.event_name.clone(), alias.as_str()))
        .collect();
    // Two invocations of one type may ask with two records, as one whose schema the
    // document names does.
    let mut requests: BTreeSet<(&str, &str)> = BTreeSet::new();
    for info in host_invokes(model) {
        if model.imported_records.contains_key(info.request_record()) {
            requests.insert((&info.invoke_type, info.request_record()));
        }
        if model.imported_records.contains_key(info.result_record()) {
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
    for place in requests
        .into_iter()
        .flat_map(|(invoke_type, alias)| below_record(invoke_type, alias))
    {
        if !asked.contains(&place) {
            asked.push(place);
        }
    }
    StaticBlobPlaces {
        variables,
        events,
        requests: asked,
    }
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
