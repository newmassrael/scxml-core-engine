// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The system ports of a test configuration as a generated unit says them
//! (docs/SCE_TEST_PROFILE.md §11.3, §11.6; docs/adr/0247, D6 and D12): the
//! message types that cross each, and what the `<sce:map>` of it hands the
//! system adapter. The runner makes a [`super::TestBedPort`] of each, for the
//! maker of the adapter; the run reads none of it.

use super::module_parameters::{ModuleParameterValue, ModuleParameters};

/// A message type on a list of a system port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortMessage {
    /// The name of the type, as a [`super::Crossing`], the test log and a
    /// trace give it.
    pub type_name: String,
    /// Whether a message of it crosses the system adapter as its octets, as one
    /// of a codec type and one of the octets message type does, or as its
    /// value, as one of an event schema does (docs/adr/0102, section 2.2).
    pub as_octets: bool,
}

impl PortMessage {
    /// The type `type_name`, whose messages cross as their values.
    pub fn value(type_name: impl Into<String>) -> Self {
        PortMessage {
            type_name: type_name.into(),
            as_octets: false,
        }
    }

    /// The type `type_name`, whose messages cross as their octets.
    pub fn octets(type_name: impl Into<String>) -> Self {
        PortMessage {
            type_name: type_name.into(),
            as_octets: true,
        }
    }
}

/// Where the value of a map parameter is from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapValue {
    /// The document fixes it: the saved form of a value of the parameter's
    /// type, as a module parameter's is held.
    Fixed(ModuleParameterValue),
    /// The module parameter of the suite, by its id.
    ModuleParameter(String),
}

/// One `<sce:map-param>` (§11.6): what a map gives one parameter the type of
/// its system port declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapParam {
    /// The parameter's name, the port type's.
    pub name: String,
    /// Its value.
    pub given: MapValue,
}

impl MapParam {
    /// The parameter `name`, which the document gives `value`.
    pub fn fixed(name: impl Into<String>, value: ModuleParameterValue) -> Self {
        MapParam {
            name: name.into(),
            given: MapValue::Fixed(value),
        }
    }

    /// The parameter `name`, which the suite's module parameter `id` gives its
    /// value.
    pub fn module_parameter(name: impl Into<String>, id: impl Into<String>) -> Self {
        MapParam {
            name: name.into(),
            given: MapValue::ModuleParameter(id.into()),
        }
    }
}

/// A `<sce:system-port>` of a configuration (§11.6), with what its adapter is
/// told of it. The component port it is mapped to is the one
/// [`super::Configuration::mappings`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemPort {
    /// The port's id.
    pub id: String,
    /// The message types an input on it may have: the `in` list of its type.
    pub inputs: Vec<PortMessage>,
    /// The message types the test case may send on it: the `out` list.
    pub outputs: Vec<PortMessage>,
    /// What its map gives each parameter its type declares.
    pub map_params: Vec<MapParam>,
}

impl SystemPort {
    /// The module parameters its map reads, by id, in the map's order.
    pub(super) fn module_parameters(&self) -> impl Iterator<Item = &str> {
        self.map_params
            .iter()
            .filter_map(|param| match &param.given {
                MapValue::Fixed(_) => None,
                MapValue::ModuleParameter(id) => Some(id.as_str()),
            })
    }

    /// What its map hands over, by the names the port type declares, a value of
    /// a module parameter the one `parameters` holds. A module parameter with
    /// none there is left out, which is none of a run that was judged
    /// ([`super::Suite::judged`]).
    pub(super) fn values(&self, parameters: &ModuleParameters) -> ModuleParameters {
        let mut values = ModuleParameters::default();
        for param in &self.map_params {
            let given = match &param.given {
                MapValue::Fixed(value) => Some(value),
                MapValue::ModuleParameter(id) => parameters.values().get(id),
            };
            if let Some(value) = given {
                values.set(param.name.clone(), value.clone());
            }
        }
        values
    }
}
