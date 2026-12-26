// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a machine keeps the places its deployment names (docs/adr/0086, sections 16.1
//! and 16.12).
//!
//! A deployment gives the storage of a variable of a machine's document, or of the
//! payload of one of its events, by name (`variables.<id>.storage`,
//! `events.<event>.storage`), and the bound of the place's type stays as the document
//! writes it. The names are the document's, so they are read against it, where the
//! deployment is applied to the model: a key that names a place there is none of, or
//! one that holds nothing a storage keeps, is refused, as is a place let grow on a
//! platform whose machines allocate nothing. Whether a backend reads the choice at all
//! is the backend's to say ([`crate::model::GrownPlaces::named`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::schema_unit_type::holds_storage;
use crate::forge::type_ctx::StaticScope;
use crate::forge::value_path::{payload_place, record_of, statechart_scope, variable_place};
use crate::mesh::deploy::{DeployConfig, MachineConfig, PlaceConfig, PlaceStorage, PlatformClass};
use crate::mesh::error::{DeployError, StorageFault, StorageSection};
use crate::model::{GrownPlaces, NamedPlace, SCXMLModel};

/// The variables of `model` that hold a text, a byte string or a list at any depth, the
/// document's and each state's, in the order they are declared. A document under another
/// data model declares no variable of a type.
fn kept_variables(model: &SCXMLModel) -> Vec<String> {
    let scope = statechart_scope(model);
    StaticScope::of(model)
        .map(|scope| scope.variables)
        .unwrap_or_default()
        .iter()
        .filter(|variable| {
            variable_place(variable).is_some_and(|place| holds_storage(&place.ty, &scope))
        })
        .map(|variable| variable.id.clone())
        .collect()
}

/// The events of `model` whose payload holds a text, a byte string or a list at any
/// depth. A byte string the payload lends (docs/adr/0111, D7) lies in the slot of the
/// host that made it, and no storage of the machine holds it.
fn kept_events(model: &SCXMLModel) -> Vec<String> {
    let scope = statechart_scope(model);
    let lent_on = crate::forge::lent::rows_lent_on(model);
    model
        .imported_event_schemas
        .iter()
        .filter(|(event, schema)| {
            let lent = |id: &str| {
                schema
                    .fields
                    .iter()
                    .any(|field| field.lent && field.id == id)
                    || lent_on
                        .get(*event)
                        .is_some_and(|fields| fields.contains(id))
            };
            payload_place(model, &schema.name)
                .and_then(|place| record_of(Some(&scope), &place))
                .is_some_and(|record| {
                    record
                        .fields
                        .iter()
                        .any(|(id, ty)| !lent(id) && holds_storage(ty, &record.scope))
                })
        })
        .map(|(event, _)| event.clone())
        .collect()
}

/// Whether `cfg` names the storage of a place of the machine that the document called
/// `machine` is generated as. What a run asks of a child it generates from a file of its
/// own, whose names are judged, and held to, only where its generation is given the
/// deployment.
pub fn names_a_place_of(cfg: &DeployConfig, machine: &str) -> bool {
    cfg.machine_entry_for(machine)
        .is_some_and(|(_, entry)| !entry.variables.is_empty() || !entry.events.is_empty())
}

/// Whether `entry`, the deployment's entry of a machine, lets `place` of it grow. What the
/// deployment of a machine asks of the children it starts, whose documents check the
/// names where each is generated ([`grown_places`]).
pub fn lets_grow(entry: &MachineConfig, place: &NamedPlace) -> bool {
    let named = match place {
        NamedPlace::Variable(id) => entry.variables.get(id),
        NamedPlace::Event(event) => entry.events.get(event),
    };
    named.is_some_and(|config| config.storage == PlaceStorage::Grown)
}

/// The places of `model` that `entry`, the deployment's entry of the machine
/// `machine`, lets grow, with every storage it names. The first key that names no such
/// place, or lets one grow where a machine allocates nothing, is the refusal.
pub fn grown_places(
    machine: &str,
    entry: &MachineConfig,
    model: &SCXMLModel,
) -> Result<GrownPlaces, DeployError> {
    if entry.variables.is_empty() && entry.events.is_empty() {
        return Ok(GrownPlaces::default());
    }
    let (variables, events) = (kept_variables(model), kept_events(model));
    let on_mcu = entry
        .platform
        .as_ref()
        .is_some_and(|platform| platform.class == PlatformClass::Mcu);
    let mut named = Vec::new();
    let mut read = |section: StorageSection,
                    keys: &BTreeMap<String, PlaceConfig>,
                    declared: Vec<String>,
                    name: fn(String) -> NamedPlace| {
        let mut grown = BTreeSet::new();
        for (place, config) in keys {
            let refused = |fault| DeployError::StorageInvalid {
                machine: machine.to_string(),
                section,
                place: place.clone(),
                fault,
            };
            if !declared.contains(place) {
                let candidates = declared
                    .iter()
                    .filter(|name| !keys.contains_key(*name))
                    .cloned()
                    .collect();
                return Err(refused(StorageFault::NoPlace {
                    declared,
                    candidates,
                }));
            }
            named.push(name(place.clone()));
            match config.storage {
                PlaceStorage::Fixed => {}
                PlaceStorage::Grown if on_mcu => return Err(refused(StorageFault::GrownOnMcu)),
                PlaceStorage::Grown => {
                    grown.insert(place.clone());
                }
            }
        }
        Ok(grown)
    };
    let variables = read(
        StorageSection::Variables,
        &entry.variables,
        variables,
        NamedPlace::Variable,
    )?;
    let events = read(
        StorageSection::Events,
        &entry.events,
        events,
        NamedPlace::Event,
    )?;
    Ok(GrownPlaces {
        variables,
        events,
        named,
    })
}
