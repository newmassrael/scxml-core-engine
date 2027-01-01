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
use super::test_template_walk::{
    hex_octets, log_type_name, Held, Op, Position, TemplateFunction, TemplateSpelling,
    TemplateWalk, Use,
};
use super::*;
use crate::forge::expr::program_tree::{Class, Instr};
use crate::forge::value_type::{ScopedRecord, ScopedUnion, TypeOf, TypeScope, ValueType};
use crate::generator::Language;
use crate::suite_image::tables::{
    ImageComponentType, ImageConfiguration, ImageEndpoint, ImageExecute, ImageFeature, ImageGiven,
    ImageMapParameter, ImageMessage, ImageModuleParameter, ImageSelection, ImageSuiteTable,
    ImageSystemPort, ImageTestCase,
};
use crate::suite_image::template::{Comparison, ImageTemplate, Matcher};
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

/// A position of a matcher, as the image spells it: the instruction that reads
/// it, written as the program's instructions are.
#[derive(Clone)]
struct ImageAt(Instr);

/// The image's spelling of what the shared walk of a template's matchers
/// decides ([`TemplateSpelling`]): a position, a literal, a parameter and a
/// part of a value as the text of an instruction, which [`matcher_of`] reads
/// back.
struct ImageSpelling<'a> {
    /// The name of each referenced template's unit, by the alias it is
    /// imported as.
    unit_of: &'a dyn Fn(&str) -> Option<String>,
}

impl ImageSpelling<'_> {
    /// The unit of the referenced template `import`; the alias where none is
    /// known, which the image's own check refuses.
    fn unit(&self, import: &ImportContext) -> String {
        (self.unit_of)(&import.alias).unwrap_or_else(|| import.alias.clone())
    }
}

/// The instruction an integer of the type of `at` holds.
fn class_of(ty: &ValueType) -> Option<Class> {
    match ty {
        TypeOf::Scalar(scalar) => scalar.int_bit_width().and_then(|bits| {
            u8::try_from(bits).ok().map(|bits| Class::Int {
                signed: scalar.is_signed(),
                bits,
            })
        }),
        _ => None,
    }
}

impl TemplateSpelling for ImageSpelling<'_> {
    type At = ImageAt;

    fn language(&self) -> Language {
        Language::Cpp
    }

    fn root(&self) -> ImageAt {
        ImageAt(Instr::Subject)
    }

    /// An optional value is the value itself where it is present.
    fn present(&self, at: &ImageAt) -> ImageAt {
        at.clone()
    }

    fn element(&self, at: &ImageAt, index: usize) -> ImageAt {
        let class = Class::Int {
            signed: false,
            bits: 64,
        };
        ImageAt(Instr::Index(
            Box::new(at.0.clone()),
            Box::new(Instr::Int(class, index as i128)),
        ))
    }

    fn field(&self, at: &ImageAt, _record: &ScopedRecord, id: &str, _ty: &ValueType) -> ImageAt {
        ImageAt(Instr::Member(Box::new(at.0.clone()), id.to_string()))
    }

    fn case(&self, at: &ImageAt, _union: &ScopedUnion, _variant: &str) -> Result<ImageAt, String> {
        Ok(ImageAt(Instr::Member(
            Box::new(at.0.clone()),
            "value".to_string(),
        )))
    }

    fn parameter(
        &self,
        name: &str,
        _ty: &ValueType,
        _at: &Position<'_, ImageAt>,
        _purpose: Use,
    ) -> String {
        Instr::Parameter(name.to_string()).to_string()
    }

    fn literal(
        &self,
        text: &str,
        at: &Position<'_, ImageAt>,
        _purpose: Use,
    ) -> Result<String, String> {
        let refused = || format!("'{text}' is no literal of {}", at.ty);
        let instr = match &at.ty {
            TypeOf::Scalar(SceType::Bool) => match text.trim() {
                "true" => Instr::Bool(true),
                "false" => Instr::Bool(false),
                _ => return Err(refused()),
            },
            // A variant is the number it stands for, at its enum's width.
            TypeOf::Scalar(SceType::Enum(reference)) => {
                let declared = at.scope.enums.get(&reference.alias).ok_or_else(refused)?;
                let value = declared
                    .variants
                    .iter()
                    .find(|variant| variant.name == text.trim())
                    .ok_or_else(refused)?
                    .value;
                let class =
                    class_of(&TypeOf::Scalar(declared.underlying.clone())).ok_or_else(refused)?;
                Instr::Int(class, value)
            }
            TypeOf::Scalar(_) => {
                let class = class_of(&at.ty).ok_or_else(refused)?;
                let value =
                    crate::forge::test_profile::decimal_integer(text).ok_or_else(refused)?;
                Instr::Int(class, value)
            }
            TypeOf::Text { .. } | TypeOf::Regexp { .. } => Instr::Text(text.to_string()),
            TypeOf::Bytes { .. } => Instr::Bytes(
                hex_octets(text)
                    .ok_or_else(refused)?
                    .iter()
                    .map(|pair| u8::from_str_radix(pair, 16).map_err(|_| refused()))
                    .collect::<Result<Vec<u8>, String>>()?,
            ),
            TypeOf::Optional { .. }
            | TypeOf::Record { .. }
            | TypeOf::Union { .. }
            | TypeOf::List { .. }
            | TypeOf::Map { .. }
            | TypeOf::Set { .. }
            | TypeOf::Decimal(_)
            | TypeOf::Param { .. }
            | TypeOf::JsonObject(_)
            | TypeOf::Inductive { .. } => return Err(refused()),
        };
        Ok(instr.to_string())
    }

    fn call(
        &self,
        import: &ImportContext,
        _function: TemplateFunction,
        first: Option<&ImageAt>,
        args: &[String],
    ) -> String {
        let args = first
            .map(|at| at.0.clone())
            .into_iter()
            .chain(args.iter().map(|arg| Instr::Parameter(arg.clone())))
            .collect();
        Instr::Apply(self.unit(import), args).to_string()
    }

    fn replaced(
        &self,
        name: &str,
        _ty: &ValueType,
        _at: &Position<'_, ImageAt>,
        index: u32,
        octets: &[String],
        _purpose: Use,
    ) -> String {
        let octets = octets
            .iter()
            .filter_map(|pair| u8::from_str_radix(pair, 16).ok())
            .collect();
        Instr::Replaced {
            source: Box::new(Instr::Parameter(name.to_string())),
            index,
            octets,
        }
        .to_string()
    }

    fn absent(&self, _at: &Position<'_, ImageAt>) -> String {
        Instr::Null.to_string()
    }

    fn present_value(&self, _at: &Position<'_, ImageAt>, value: String) -> String {
        value
    }

    fn record_value(
        &self,
        _at: &Position<'_, ImageAt>,
        _record: &ScopedRecord,
        fields: Vec<(String, String)>,
    ) -> String {
        let fields: String = fields
            .into_iter()
            .map(|(id, value)| {
                format!(
                    " ({} {value})",
                    crate::forge::expr::program_tree::quoted_text(&id)
                )
            })
            .collect();
        format!("(record{fields})")
    }

    fn list_value(&self, _at: &Position<'_, ImageAt>, elements: Vec<String>) -> String {
        let elements: String = elements.iter().map(|e| format!(" {e}")).collect();
        format!("(list{elements})")
    }

    fn case_value(
        &self,
        _at: &Position<'_, ImageAt>,
        _union: &ScopedUnion,
        variant: &str,
        record: Option<String>,
    ) -> Result<String, String> {
        let record = record.map(|r| format!(" {r}")).unwrap_or_default();
        Ok(format!(
            "(variant {}{record})",
            crate::forge::expr::program_tree::quoted_text(variant)
        ))
    }
}

/// The image's matcher of the tests `held`; the `Err` is what it could not
/// read.
fn matcher_of(held: &Held<'_, ImageAt>) -> Result<Matcher, String> {
    let read = |text: &str| {
        Instr::parse(text).ok_or_else(|| format!("'{text}' is no instruction of a suite image"))
    };
    let parts = |parts: &[Held<'_, ImageAt>]| {
        parts
            .iter()
            .map(matcher_of)
            .collect::<Result<Vec<_>, String>>()
    };
    let comparison = |op: Op| match op {
        Op::Eq => Comparison::Equal,
        Op::Ge => Comparison::AtLeast,
        Op::Le => Comparison::AtMost,
    };
    Ok(match held {
        Held::True => Matcher::True,
        Held::Compare { at, op, rhs } => Matcher::Compare {
            at: at.at.0.clone(),
            comparison: comparison(*op),
            with: read(rhs)?,
        },
        Held::Count { at, op, n } => Matcher::Count {
            at: at.at.0.clone(),
            comparison: comparison(*op),
            count: *n,
            characters: matches!(at.ty, TypeOf::Text { .. } | TypeOf::Regexp { .. }),
        },
        Held::Call(call) => match read(call)? {
            Instr::Apply(unit, mut args) if !args.is_empty() => {
                let at = args.remove(0);
                Matcher::Template { unit, at, args }
            }
            _ => return Err(format!("'{call}' is no reference to a template")),
        },
        Held::Absent(at) => Matcher::Absent(at.at.0.clone()),
        Held::Present { at, then, .. } => {
            Matcher::Present(at.at.0.clone(), Box::new(matcher_of(then)?))
        }
        Held::AbsentOr { at, then, .. } => {
            Matcher::AbsentOr(at.at.0.clone(), Box::new(matcher_of(then)?))
        }
        Held::Case {
            at,
            variant,
            record,
            ..
        } => Matcher::Case {
            at: at.at.0.clone(),
            variant: variant.clone(),
            record: record
                .as_ref()
                .map(|(_, then)| matcher_of(then).map(Box::new))
                .transpose()?,
        },
        Held::All(held) => Matcher::All(parts(held)?),
        Held::Any(held) => Matcher::Any(parts(held)?),
        Held::Not(part) => Matcher::Not(Box::new(matcher_of(part)?)),
    })
}

/// The image's form of the test template `m`, named `name` as its unit is,
/// whose imports are `imports`; `unit_of` answers the unit of a referenced
/// template by the alias it is imported as.
pub(crate) fn image_template(
    m: &TestTemplateModel,
    name: &str,
    imports: &[ImportContext],
    unit_of: &dyn Fn(&str) -> Option<String>,
    types: &mut TypeTable,
) -> Result<ImageTemplate, ForgeError> {
    let scope = crate::forge::import_context::import_type_scope(imports);
    let spelling = ImageSpelling { unit_of };
    let walk = TemplateWalk {
        template: m,
        imports,
        spelling: &spelling,
    };
    walk.refuse_codec_messages(Language::Cpp)?;
    walk.refuse_unlowered_unions(&scope)?;
    let refused_here = |error: ImageError| {
        refused_for(ForgeKind::TestTemplate, &m.name, m.source_location.as_ref())(error)
    };
    let ty = types
        .intern(&m.template_type, &scope)
        .map_err(refused_here)?;
    let parameters = m
        .parameters
        .iter()
        .map(|p| {
            Ok((
                p.id.clone(),
                types
                    .intern(&p.parameter_type, &scope)
                    .map_err(refused_here)?,
            ))
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    let root = walk.root(&scope);
    let matcher = matcher_of(&walk.matches(&m.matcher, &root)?).map_err(|why| walk.refused(why))?;
    let value =
        if walk.specific() {
            let text = walk.value(&m.matcher, &root)?;
            Some(Instr::parse(&text).ok_or_else(|| {
                walk.refused(format!("'{text}' is no instruction of a suite image"))
            })?)
        } else {
            None
        };
    Ok(ImageTemplate {
        name: name.to_string(),
        ty,
        parameters,
        matcher,
        value,
    })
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
                        event: record.lineage.event.clone(),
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
