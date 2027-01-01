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

use super::{records_held, starts_child, SavedHeldStep};
use crate::forge::blob_ref::BLOB_REF_DOCUMENT;
use crate::forge::value_path::{statechart_scope, variable_place};
use crate::forge::value_type::{TypeScope, ValueType};
use crate::model::{Datamodel, SCXMLModel};

/// The places of a machine's own variables and events, each by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct StaticBlobPlaces {
    /// Each place below a variable, by the variable's id, in document order.
    pub variables: Vec<StaticBlobPlace>,
    /// Each place below the data of an event the document has a schema for, by
    /// the event's name, ordered by it: an event the machine is sent, and one it
    /// sends, which waits in its state where the send is delayed.
    pub events: Vec<StaticBlobPlace>,
}

/// A place a reference stands in.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StaticBlobPlace {
    /// The variable or the event.
    pub of: String,
    /// The steps from its value to the reference.
    pub path: Vec<SavedHeldStep>,
}

impl StaticBlobPlaces {
    fn is_empty(&self) -> bool {
        self.variables.is_empty() && self.events.is_empty()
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
pub(crate) fn kept_in_tree(model: &SCXMLModel) -> bool {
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
    let events: std::collections::BTreeMap<&str, &str> = model
        .imported_records
        .iter()
        .map(|(alias, schema)| (schema.event_name.as_str(), alias.as_str()))
        .collect();
    let events = events
        .into_iter()
        .flat_map(|(event, alias)| {
            let data = ValueType::Record {
                alias: alias.to_string(),
            };
            below(event, &data, &scope)
        })
        .collect();
    StaticBlobPlaces { variables, events }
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
