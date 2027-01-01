// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a suite image (docs/adr/0242, D3), made of the rows every
//! backend's units are spelled from ([`super::test_tables`]), so the image and
//! the printed units hold one table.

use std::collections::BTreeMap;

use super::test_tables::{
    configuration_rows, declared_type, execute_rows, map_param_rows, refused, suite_features,
    test_case_configuration, trace_records,
};
use super::test_template_walk::{hex_octets, log_type_name};
use super::*;
use crate::forge::value_type::{TypeOf, TypeScope, ValueType};
use crate::generator::Language;
use crate::suite_image::tables::{
    ImageComponentType, ImageConfiguration, ImageEndpoint, ImageExecute, ImageFeature, ImageGiven,
    ImageMapParameter, ImageMessage, ImageModuleParameter, ImageSelection, ImageSuiteTable,
    ImageSystemPort, ImageTestCase,
};
use crate::suite_image::types::{ImageValue, TypeTable};
use crate::suite_image::ImageError;

/// The value a document writes as `text`, of the type `ty`; `None` for a type
/// no module parameter and no map parameter has, and for a literal that is none
/// of its type.
fn image_value(ty: &ValueType, text: &str) -> Option<ImageValue> {
    match ty {
        TypeOf::Scalar(SceType::Bool) => match text.trim() {
            "true" => Some(ImageValue::Bool(true)),
            "false" => Some(ImageValue::Bool(false)),
            _ => None,
        },
        TypeOf::Scalar(SceType::Enum(_)) => Some(ImageValue::Variant(text.trim().to_string())),
        TypeOf::Scalar(scalar) => {
            let (lowest, highest) = scalar.int_value_range()?;
            let number = crate::forge::test_profile::decimal_integer(text)?;
            (lowest..=highest)
                .contains(&number)
                .then_some(ImageValue::Integer(number))
        }
        TypeOf::Text { .. } => Some(ImageValue::Text(text.to_string())),
        TypeOf::Bytes { .. } => hex_octets(text)?
            .iter()
            .map(|pair| u8::from_str_radix(pair, 16).ok())
            .collect::<Option<Vec<u8>>>()
            .map(ImageValue::Bytes),
        TypeOf::Regexp { .. }
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. }
        | TypeOf::Param { .. } => None,
    }
}

/// `error` as the refusal of the document `kind` `name`.
fn refused_for<'a>(
    kind: ForgeKind,
    name: &'a str,
    at: Option<&'a crate::forge::error::SourceLocation>,
) -> impl Fn(ImageError) -> ForgeError + 'a {
    move |error| refused(kind, name, at, error)
}

/// The tables of the test configuration `m`, whose imports are `imports`.
/// `component_numbers` is the number of each component of the image by its
/// machine's name.
pub(crate) fn image_configuration(
    m: &TestConfigurationModel,
    imports: &[ImportContext],
    component_numbers: &BTreeMap<String, u32>,
    types: &mut TypeTable,
) -> Result<ImageConfiguration, ForgeError> {
    let kind = ForgeKind::TestConfiguration;
    let at = m.source_location.as_ref();
    let refuse = |why: String| refused(kind, &m.name, at, why);
    let rows = configuration_rows(m, imports, Language::Cpp)?;
    // The refusals a configuration's unit gives of what its ports carry.
    trace_records(m, imports, Language::Cpp)?;

    let type_number = |machine: &str| {
        rows.component_types
            .iter()
            .position(|ty| ty.machine == machine)
            .and_then(|number| u32::try_from(number).ok())
            .ok_or_else(|| refuse(format!("the component '{machine}' is of no type")))
    };
    let component_types = rows
        .component_types
        .iter()
        .map(|ty| {
            let component = *component_numbers.get(&ty.machine).ok_or_else(|| {
                refuse(format!(
                    "the component '{}' is not in the image",
                    ty.machine
                ))
            })?;
            Ok(ImageComponentType {
                component,
                ports: ty.ports.clone(),
                capacities: ty.capacities.clone(),
                timers: ty.timers.clone(),
            })
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    let mtc = type_number(&rows.mtc.machine)?;
    let ptcs = rows
        .ptcs
        .iter()
        .map(|(id, component)| Ok((id.to_string(), type_number(&component.machine)?)))
        .collect::<Result<Vec<_>, ForgeError>>()?;
    let endpoint = |component: &str, port: &str| ImageEndpoint {
        component: component.to_string(),
        port: port.to_string(),
    };
    let connections = rows
        .connections
        .iter()
        .map(|(a, b)| (endpoint(a.component, a.port), endpoint(b.component, b.port)))
        .collect();
    let mappings = rows
        .mappings
        .iter()
        .map(|(port, system_port)| (endpoint(port.component, port.port), system_port.to_string()))
        .collect();

    let mut system_ports = Vec::new();
    for port in &m.system_ports {
        let port_type = imports
            .iter()
            .find(|i| i.alias == port.port_type && i.kind == ForgeKind::TestPortType.as_attr())
            .and_then(|i| i.test_port_type.as_ref())
            .ok_or_else(|| {
                refuse(format!(
                    "the system port '{}' is of '{}', which names no test port type the \
                     configuration imports",
                    port.id, port.port_type
                ))
            })?;
        let mut messages = |aliases: &[String]| {
            aliases
                .iter()
                .map(|alias| {
                    let record = port_type.scope.records.get(alias).ok_or_else(|| {
                        refuse(format!(
                            "the system port '{}' names '{alias}', which is no event schema",
                            port.id
                        ))
                    })?;
                    let number = types
                        .intern(
                            &ValueType::Record {
                                alias: alias.clone(),
                            },
                            &port_type.scope,
                        )
                        .map_err(refused_for(kind, &m.name, at))?;
                    Ok(ImageMessage {
                        name: log_type_name(record),
                        record: number,
                    })
                })
                .collect::<Result<Vec<_>, ForgeError>>()
        };
        let inputs = messages(&port_type.inputs)?;
        let outputs = messages(&port_type.outputs)?;
        let parameters = map_param_rows(m, imports, &port.id)?
            .into_iter()
            .map(|param| {
                let ty = types
                    .intern(param.ty, &port_type.scope)
                    .map_err(refused_for(kind, &m.name, at))?;
                let given = match param.given {
                    TestMapValue::ModuleParameter(id) => ImageGiven::ModuleParameter(id.clone()),
                    TestMapValue::Value(value) => {
                        ImageGiven::Value(image_value(param.ty, value).ok_or_else(|| {
                            refuse(format!(
                                "the map parameter '{}' of type {} has no value for '{value}'",
                                param.name, param.ty
                            ))
                        })?)
                    }
                };
                Ok(ImageMapParameter {
                    name: param.name.to_string(),
                    ty,
                    given,
                })
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        system_ports.push(ImageSystemPort {
            id: port.id.clone(),
            inputs,
            outputs,
            octets_in: port_type.octets_in(),
            octets_out: port_type.octets_out(),
            parameters,
        });
    }

    Ok(ImageConfiguration {
        name: m.name.clone(),
        mtc,
        ptcs,
        component_types,
        connections,
        mappings,
        module_parameters: rows
            .module_parameters
            .iter()
            .map(|id| id.to_string())
            .collect(),
        system_ports,
    })
}

/// The tables of the test case `m`, whose imports are `imports`;
/// `configuration_number` answers the number of a configuration of the image
/// by the alias the test case imports it as.
pub(crate) fn image_test_case(
    m: &TestCaseModel,
    imports: &[ImportContext],
    configuration_number: impl Fn(&str) -> Option<u32>,
) -> Result<ImageTestCase, ForgeError> {
    test_case_configuration(m, imports)?;
    let configuration = configuration_number(&m.configuration).ok_or_else(|| {
        refused(
            ForgeKind::TestCase,
            &m.name,
            m.source_location.as_ref(),
            format!(
                "the configuration '{}' is not in the image",
                m.configuration
            ),
        )
    })?;
    Ok(ImageTestCase {
        name: m.name.clone(),
        description: m.description.clone(),
        configuration,
    })
}

/// The tables of the test suite `m`, whose imports are `imports`;
/// `case_number` answers the number of a test case of the image by the alias
/// the suite imports it as.
pub(crate) fn image_suite(
    m: &TestSuiteModel,
    imports: &[ImportContext],
    case_number: impl Fn(&str) -> Option<u32>,
    types: &mut TypeTable,
) -> Result<ImageSuiteTable, ForgeError> {
    let kind = ForgeKind::TestSuite;
    let at = m.source_location.as_ref();
    let refuse = |why: String| refused(kind, &m.name, at, why);
    let scope: TypeScope = crate::forge::import_context::import_type_scope(imports);
    let parameters = m
        .module_parameters
        .iter()
        .map(|parameter| {
            let ty = &parameter.parameter_type;
            if declared_type(ty, imports).is_none() {
                return Err(refuse(format!(
                    "the module parameter '{}' of type {ty} has no form in a suite image",
                    parameter.id
                )));
            }
            let default = parameter
                .value
                .as_deref()
                .map(|value| {
                    image_value(ty, value).ok_or_else(|| {
                        refuse(format!(
                            "the module parameter '{}' of type {ty} has no value for its \
                             default '{value}'",
                            parameter.id
                        ))
                    })
                })
                .transpose()?;
            Ok(ImageModuleParameter {
                id: parameter.id.clone(),
                ty: types
                    .intern(ty, &scope)
                    .map_err(refused_for(kind, &m.name, at))?,
                default,
                description: parameter.description.clone(),
                secret: parameter.secret,
            })
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    let features: Vec<ImageFeature> = suite_features(imports)
        .map(|feature| ImageFeature {
            name: feature.name.clone(),
            requires: feature.requires.clone(),
        })
        .collect();
    let rows = execute_rows(m, imports)?;
    let executes = rows
        .iter()
        .zip(&m.executes)
        .map(|(row, execute)| {
            let test_case = case_number(&execute.test_case).ok_or_else(|| {
                refuse(format!(
                    "the test case '{}' is not in the image",
                    execute.test_case
                ))
            })?;
            let selection = row
                .selection
                .as_ref()
                .map(|condition| {
                    ImageSelection::of(condition, &features).ok_or_else(|| {
                        refuse(format!(
                            "the selection of '{}' names a feature the suite has not",
                            execute.test_case
                        ))
                    })
                })
                .transpose()?;
            Ok(ImageExecute {
                test_case,
                guard: row.guard,
                max_rounds: row.max_rounds,
                selection,
            })
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    Ok(ImageSuiteTable {
        name: m.name.clone(),
        version: m.version.clone(),
        parameters,
        features,
        executes,
    })
}
