// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a suite image (docs/adr/0242, D3): the configurations, the
//! test cases and the suite as data, a selection as its condition over the
//! suite's features.

use crate::presence_condition::PresenceExpr;

use super::types::ImageValue;

/// A component type of a configuration: which component of the image it is, and
/// its ports, their stated capacities and its timers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageComponentType {
    /// The component, by its number in the image.
    pub component: u32,
    pub ports: Vec<String>,
    pub capacities: Vec<(String, u32)>,
    pub timers: Vec<String>,
}

/// A port of a component of a configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEndpoint {
    /// `mtc` or a PTC's id.
    pub component: String,
    pub port: String,
}

/// A message type that crosses a system port: its name in the test log, and the
/// record's descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageMessage {
    /// The record's name in the test log.
    pub name: String,
    /// The event name the record's schema declares.
    pub event: String,
    pub record: u32,
}

/// Where the value a map hands a system adapter is from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageGiven {
    ModuleParameter(String),
    Value(ImageValue),
}

/// A value a map hands a system adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageMapParameter {
    pub name: String,
    /// Its type's descriptor.
    pub ty: u32,
    pub given: ImageGiven,
}

/// A system port of a configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSystemPort {
    pub id: String,
    pub inputs: Vec<ImageMessage>,
    pub outputs: Vec<ImageMessage>,
    /// The bound of the octets message type on the `in` list, if it lists one.
    pub octets_in: Option<u32>,
    pub octets_out: Option<u32>,
    pub parameters: Vec<ImageMapParameter>,
}

/// A test configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageConfiguration {
    pub name: String,
    /// The MTC's component type, by its position in `component_types`.
    pub mtc: u32,
    /// Each PTC's id and its component type.
    pub ptcs: Vec<(String, u32)>,
    pub component_types: Vec<ImageComponentType>,
    pub connections: Vec<(ImageEndpoint, ImageEndpoint)>,
    /// A component port and the system port it is mapped to.
    pub mappings: Vec<(ImageEndpoint, String)>,
    pub module_parameters: Vec<String>,
    pub system_ports: Vec<ImageSystemPort>,
}

/// A test case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTestCase {
    pub name: String,
    pub description: Option<String>,
    /// The configuration, by its number in the image.
    pub configuration: u32,
}

/// A module parameter of a suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageModuleParameter {
    pub id: String,
    /// Its type's descriptor.
    pub ty: u32,
    pub default: Option<ImageValue>,
    pub description: Option<String>,
    pub secret: bool,
}

/// A feature of the suite's feature model, with what it requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageFeature {
    pub name: String,
    pub requires: Vec<String>,
}

/// A selection (ADR 0057's grammar) over the suite's features.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSelection {
    /// A feature, by its number in the suite's list.
    Feature(u32),
    All(Vec<ImageSelection>),
    Any(Vec<ImageSelection>),
}

impl ImageSelection {
    /// `condition` over `features`, its names turned into their numbers; `None`
    /// where it names a feature the list has not.
    pub fn of(condition: &PresenceExpr, features: &[ImageFeature]) -> Option<Self> {
        let all = |parts: &[PresenceExpr]| {
            parts
                .iter()
                .map(|part| Self::of(part, features))
                .collect::<Option<Vec<_>>>()
        };
        match condition {
            PresenceExpr::Feature { name, .. } => features
                .iter()
                .position(|feature| &feature.name == name)
                .and_then(|number| u32::try_from(number).ok())
                .map(Self::Feature),
            PresenceExpr::All(parts) => all(parts).map(Self::All),
            PresenceExpr::Any(parts) => all(parts).map(Self::Any),
        }
    }
}

/// One `<sce:execute>` of a suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageExecute {
    /// The test case, by its number in the image.
    pub test_case: u32,
    /// Its guard, in microseconds.
    pub guard: Option<i64>,
    pub max_rounds: Option<u32>,
    pub selection: Option<ImageSelection>,
}

/// A test suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSuiteTable {
    pub name: String,
    pub version: Option<String>,
    pub parameters: Vec<ImageModuleParameter>,
    pub features: Vec<ImageFeature>,
    pub executes: Vec<ImageExecute>,
}
