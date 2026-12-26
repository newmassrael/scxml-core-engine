// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust units of the tables of a test (docs/SCE_TEST_PROFILE.md §11.6 to
//! §11.8, §12.2): a test configuration's `configuration`, `machine` and
//! `module_parameters`, a test case's `test_case`, and a test suite's `suite`,
//! each the data the profile's runtime and its runner read
//! (`sce_rust_runtime::test`, `run_suite`).
//!
//! Which rows each unit holds, and what is refused, is decided by the rows
//! every backend shares ([`super::test_tables`]); this file spells them in
//! Rust, and the templates (`forge/rust/test_{configuration,case,suite}.rs.jinja2`)
//! write the declarations around them.
//!
//! A unit names each unit it reads through the module of that unit as the import
//! identity resolves it: its document's sibling (`super::<snake>`), or the path
//! the build names for it (docs/adr/0174, as amended 2026-12-22); and a
//! component's machine through the module its statechart is generated as
//! (`super::<name>_sm`), as every generated Rust file reaches its siblings, so
//! no unit has an import line to leave unread.

use super::rust_test_template::{
    rust_literal as literal, rust_octets_read, rust_octets_written, RustCanonical, RustReading,
    CANONICAL,
};
use super::test_tables::{
    configuration_rows, execute_rows, module_parameter_rows, selection_body,
    test_case_configuration, trace_records, EndpointRow,
};
use super::test_template_walk::{
    canonical_form, canonical_value, hex_octets, integer_literal, CanonicalForm, CanonicalSpelling,
};
use super::*;
use crate::forge::schema_unit_type::rust_record_type;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// `text` as an owned Rust `String`.
fn owned(text: &str) -> String {
    format!("{}.to_string()", literal(text))
}

/// The component the profile's runtime drives for `component`, generated
/// beside its machine (`<Machine>Component`, docs/SCE_TEST_PROFILE.md §12.3).
fn component_path(component: &TestComponentImport) -> String {
    format!(
        "super::{}_sm::{}Component",
        component.machine,
        filters::to_pascal_case(component.machine.clone())
    )
}

// ── §11.6: the configuration ───────────────────────────────────

/// The unit of the test configuration `m`, whose imports are `imports`: the
/// configuration the runtime reads, the factory of the machines of its
/// component types and the module parameters those components read.
///
/// Each record and codec another document declares is named under `options`:
/// through its sibling, or the path the build names for its unit, which the unit
/// holds to the document it was generated against (docs/adr/0174, as amended
/// 2026-12-22).
pub(super) fn render_test_configuration_rust(
    env: &minijinja::Environment,
    m: &TestConfigurationModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let rows = configuration_rows(m, imports, Language::Rust)?;
    let ptcs: Vec<String> = rows
        .ptcs
        .iter()
        .map(|(id, component)| format!("({}, {})", owned(id), owned(&component.machine)))
        .collect();
    // A type that declares no port, or no timer, has no entry in that table,
    // as the runtime reads an absent entry as none.
    let entry = |machine: &str, ids: &[String]| -> Option<String> {
        if ids.is_empty() {
            return None;
        }
        let ids: Vec<String> = ids.iter().map(|id| owned(id)).collect();
        Some(format!("({}, vec![{}])", owned(machine), ids.join(", ")))
    };
    let ports_of_type: Vec<String> = rows
        .component_types
        .iter()
        .filter_map(|ty| entry(&ty.machine, &ty.ports))
        .collect();
    let timers_of_type: Vec<String> = rows
        .component_types
        .iter()
        .filter_map(|ty| entry(&ty.machine, &ty.timers))
        .collect();
    let machines: Vec<serde_json::Value> = rows
        .component_types
        .iter()
        .map(|ty| {
            serde_json::json!({
                "name": literal(&ty.machine),
                "component": component_path(ty),
            })
        })
        .collect();
    let endpoint = |row: EndpointRow<'_>| {
        format!(
            "::sce_rust_runtime::test::Endpoint::new({}, {})",
            literal(row.component),
            literal(row.port)
        )
    };
    let connections: Vec<String> = rows
        .connections
        .iter()
        .map(|(a, b)| format!("({}, {})", endpoint(*a), endpoint(*b)))
        .collect();
    let mappings: Vec<String> = rows
        .mappings
        .iter()
        .map(|(port, system_port)| format!("({}, {})", endpoint(*port), owned(system_port)))
        .collect();
    let module_parameters: Vec<String> =
        rows.module_parameters.iter().map(|id| owned(id)).collect();
    let (system_ports, inputs, readers) = trace_inputs(m, imports, options)?;
    let doors = door_types(m, imports, options);
    let octets = octets_types(m, imports);
    let door_items = super::rust_codec_door::rust_door_items(&doors, &octets);
    let (door_decode, door_encode) = super::rust_codec_door::rust_door_dispatch(&doors, &octets);

    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("system_ports".into(), serde_json::json!(system_ports));
    ctx.insert("inputs".into(), serde_json::Value::Array(inputs));
    ctx.insert("readers".into(), serde_json::Value::Array(readers));
    ctx.insert("door_items".into(), serde_json::json!(door_items));
    ctx.insert(
        "extern_checks".into(),
        serde_json::json!(options.extern_units.rust_checks()),
    );
    if !doors.is_empty() || !octets.is_empty() {
        ctx.insert("door_decode".into(), serde_json::json!(door_decode));
        ctx.insert("door_encode".into(), door_encode.into());
    }
    ctx.insert("configuration_name".into(), m.name.clone().into());
    ctx.insert("mtc_type".into(), owned(&rows.mtc.machine).into());
    ctx.insert("ptc_types".into(), serde_json::json!(ptcs));
    ctx.insert("ports_of_type".into(), serde_json::json!(ports_of_type));
    ctx.insert("timers_of_type".into(), serde_json::json!(timers_of_type));
    ctx.insert("connections".into(), serde_json::json!(connections));
    ctx.insert("mappings".into(), serde_json::json!(mappings));
    ctx.insert("machines".into(), serde_json::Value::Array(machines));
    ctx.insert(
        "module_parameters".into(),
        serde_json::json!(module_parameters),
    );
    l.render(env, "test_configuration", ctx)
}

/// What the unit of a configuration writes of the inputs a recorded trace may
/// carry ([`trace_inputs`]): each system port's id as a literal, an arm of
/// `input` per port and record, and each record's reader and writer once.
type TraceInputs = (Vec<String>, Vec<serde_json::Value>, Vec<serde_json::Value>);

/// The inputs a recorded trace may carry on the system ports of the test
/// configuration `m` (docs/SCE_TTCN3_LANE.md §10.2, §10.5), as every backend
/// reads them ([`trace_records`]): each system port's id; an arm of the unit's
/// `input` per port and record its type's `in` list names, in document order;
/// and each record's reader and writer of its canonical form, once, both over
/// the one walk of the form ([`canonical_form`]), so the value a trace hands
/// the run and the value the test log writes of it are the same bytes. Each
/// record is named by its type in the test log, which names its functions.
fn trace_inputs(
    m: &TestConfigurationModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<TraceInputs, ForgeError> {
    let refused = |why: String| {
        super::test_tables::refused(
            ForgeKind::TestConfiguration,
            &m.name,
            m.source_location.as_ref(),
            why,
        )
    };
    let traced = trace_records(m, imports, Language::Rust)?;
    let mut readers = traced
        .records
        .iter()
        .map(|record| {
            let row = &record.row;
            let reading = RustReading {
                what: record.type_name.clone(),
                options,
            };
            let read_expr = canonical_form(&reading, &row.record_type, &reading.root(), row.scope)
                .map_err(refused)?;
            let canonical = RustCanonical { options };
            let canonical_expr =
                canonical_value(&canonical, &row.record_type, &canonical.root(), row.scope)
                    .map_err(refused)?;
            Ok(serde_json::json!({
                "what": "record",
                "type": record.type_name,
                "read": format!("read_{}", record.type_name),
                "canonical": format!("canonical_{}", record.type_name),
                "payload": rust_record_type(row.record, options),
                "read_result": format!("Ok({read_expr})"),
                "canonical_expr": canonical_expr,
            }))
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    // docs/adr/0102, amendment of 2026-12-23: the canonical form of the octets
    // message type is a byte string's.
    for held in octets_types(m, imports).iter().filter(|held| held.decoded) {
        let type_name = &held.type_name;
        readers.push(serde_json::json!({
            "what": "octets message type",
            "type": type_name,
            "read": format!("read_{type_name}"),
            "canonical": format!("canonical_{type_name}"),
            "payload": held.value_type(),
            "read_result": rust_octets_read(type_name, held.max),
            "canonical_expr": rust_octets_written(),
        }));
    }
    let records = traced.arms.iter().map(|arm| {
        serde_json::json!({
            "port": literal(arm.port),
            "type": literal(&arm.type_name),
            "event": event_name(arm.record, options),
            "read": format!("read_{}", arm.type_name),
            "canonical": format!("canonical_{}", arm.type_name),
            "octets": arm.octets,
        })
    });
    let octets = traced.octets.iter().map(|arm| {
        serde_json::json!({
            "port": literal(arm.port),
            "type": literal(&arm.type_name),
            "event": literal(&arm.type_name),
            "read": format!("read_{}", arm.type_name),
            "canonical": format!("canonical_{}", arm.type_name),
            "octets": true,
        })
    });
    let inputs = records.chain(octets).collect();
    let system_ports = traced.system_ports.iter().map(|id| literal(id)).collect();
    Ok((system_ports, inputs, readers))
}

/// The event a message of the record `record` travels under, as the unit it is
/// generated as declares it ([`crate::forge::record_view::record_unit`]), named
/// through the module of that unit under `options`.
fn event_name(
    record: &crate::forge::value_type::ScopedRecord,
    options: &crate::ForgeCompileOptions,
) -> String {
    format!(
        "{}::EVENT_NAME",
        crate::forge::schema_unit_type::rust_unit_module(
            &crate::forge::record_view::record_unit(record),
            options
        )
    )
}

/// Each codec message type the system ports of the configuration `m` carry,
/// once, in document order, with its door, which the import enrichment
/// planned for the port type that carries it (docs/adr/0102, section 2.2):
/// decoded where a port takes it in, and encoded wherever it is carried.
fn door_types<'a>(
    m: &TestConfigurationModel,
    imports: &'a [ImportContext],
    options: &'a crate::ForgeCompileOptions,
) -> Vec<super::rust_codec_door::DoorType<'a>> {
    let mut types: Vec<super::rust_codec_door::DoorType<'a>> = Vec::new();
    for port in &m.system_ports {
        let Some(port_type) = imports
            .iter()
            .find(|import| import.alias == port.port_type)
            .and_then(|import| import.test_port_type.as_ref())
        else {
            continue;
        };
        for (alias, door) in &port_type.doors {
            let Some(record) = port_type.scope.records.get(alias) else {
                continue;
            };
            let type_name = super::test_template_walk::log_type_name(record);
            let decoded = port_type.inputs.iter().any(|input| input == alias);
            match types.iter_mut().find(|held| held.type_name == type_name) {
                Some(held) => held.decoded |= decoded,
                None => types.push(super::rust_codec_door::DoorType {
                    type_name,
                    door,
                    event: event_name(record, options),
                    decoded,
                    options,
                }),
            }
        }
    }
    types
}

/// Each octets message type the system ports of the configuration `m` carry,
/// once, in document order (docs/adr/0102, amendment of 2026-12-23): decoded
/// where a port takes it in, and encoded wherever it is carried, each as the
/// octets it is.
fn octets_types(
    m: &TestConfigurationModel,
    imports: &[ImportContext],
) -> Vec<super::rust_codec_door::OctetsType> {
    let mut types: Vec<super::rust_codec_door::OctetsType> = Vec::new();
    for port in &m.system_ports {
        let Some((message, max)) = imports
            .iter()
            .find(|import| import.alias == port.port_type)
            .and_then(|import| import.test_port_type.as_ref())
            .and_then(|port_type| port_type.octets.as_ref())
            .and_then(|message| Some((message, message.octets()?)))
        else {
            continue;
        };
        let decoded = message.direction.is_in();
        match types.iter_mut().find(|held| held.max == max) {
            Some(held) => held.decoded |= decoded,
            None => types.push(super::rust_codec_door::OctetsType {
                type_name: crate::forge::model::octets_type_name(max),
                max,
                decoded,
            }),
        }
    }
    types
}

// ── §11.7: the test case ───────────────────────────────────────

/// The unit of the test case `m`: its name, and its configuration's tables.
pub(super) fn render_test_case_rust(
    env: &minijinja::Environment,
    m: &TestCaseModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let configuration = test_case_configuration(m, imports)?;
    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("case_name".into(), m.name.clone().into());
    ctx.insert("name_literal".into(), literal(&m.name).into());
    ctx.insert(
        "configuration".into(),
        format!("super::{}", configuration.namespace).into(),
    );
    l.render(env, "test_case", ctx)
}

// ── §11.8: the suite ───────────────────────────────────────────

/// The unit of the test suite `m`, whose imports are `imports`: the features of
/// its feature model, each with what it requires; its module parameters, each
/// with its type and its default; and its test cases in run order, each with
/// its guard and its selection.
pub(super) fn render_test_suite_rust(
    env: &minijinja::Environment,
    m: &TestSuiteModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let rows = module_parameter_rows(m, "Rust", canonical_default, |ty| {
        declared_type(ty, imports)
    })?;
    let parameters: Vec<serde_json::Value> =
        rows.iter().map(|row| row.json(literal(row.id))).collect();
    let features: Vec<serde_json::Value> = imports
        .iter()
        .flat_map(|import| &import.feature_declarations)
        .map(|feature| {
            let requires: Vec<String> = feature.requires.iter().map(|name| owned(name)).collect();
            serde_json::json!({ "name": literal(&feature.name), "requires": requires.join(", ") })
        })
        .collect();
    let executes: Vec<serde_json::Value> = execute_rows(m, imports)?
        .into_iter()
        .map(|execute| {
            let guard = match execute.guard {
                None => "None".to_string(),
                Some(us) => format!("Some({us})"),
            };
            let selection = match &execute.selection {
                None => "None".to_string(),
                Some(expr) => format!(
                    "Some(|world: &::sce_rust_runtime::test::Features| {})",
                    selection_body(expr, &|feature: &str| format!(
                        "::sce_rust_runtime::test::enabled(world, {})",
                        literal(feature)
                    ))
                ),
            };
            serde_json::json!({
                "test_case": format!("super::{}::test_case()", execute.test_case.namespace),
                "guard": guard,
                "selection": selection,
            })
        })
        .collect();
    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("suite_name".into(), m.name.clone().into());
    ctx.insert("name_literal".into(), literal(&m.name).into());
    ctx.insert("features".into(), serde_json::Value::Array(features));
    ctx.insert("parameters".into(), serde_json::Value::Array(parameters));
    ctx.insert("executes".into(), serde_json::Value::Array(executes));
    l.render(env, "test_suite", ctx)
}

/// The default `value` of a module parameter of type `ty`, a literal of
/// docs/SCE_TEST_PROFILE.md §11.4, in the canonical form of its type (§12.5),
/// by the writers a message's value is written by. `None` for a type a suite
/// declares no module parameter of, and for a literal that is none of its type.
fn canonical_default(ty: &ValueType, value: &str) -> Option<String> {
    let write = |form: &str, held: String| Some(format!("{CANONICAL}::{form}({held})"));
    match ty {
        TypeOf::Scalar(SceType::Bool) => match value.trim() {
            held @ ("true" | "false") => write("boolean", held.to_string()),
            _ => None,
        },
        TypeOf::Scalar(SceType::Enum(_)) => write("enumerated", literal(value.trim())),
        TypeOf::Scalar(scalar) if scalar.int_value_range().is_some() => write(
            "integer",
            format!(
                "{}_{}",
                integer_literal(Language::Rust, value)?,
                rust_type(scalar)
            ),
        ),
        TypeOf::Text { .. } => write("text", literal(value)),
        TypeOf::Bytes { .. } => {
            let octets: String = hex_octets(value)?
                .into_iter()
                .map(|pair| format!("\\x{pair}"))
                .collect();
            write("bytes", format!("b\"{octets}\""))
        }
        TypeOf::Scalar(_)
        | TypeOf::Regexp { .. }
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => None,
        TypeOf::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The type `ty` of a module parameter as the suite's table declares it to the
/// runtime (`sce_rust_runtime::test::ModuleParameterType`), which judges every
/// value of the parameter by it: an integer's type, the bound of a text or a
/// byte string, and an enum's name with the names of its variants, read from the
/// import of `imports` that names it. `None` for a type a suite declares no
/// module parameter of, and for an enum of no import.
fn declared_type(ty: &ValueType, imports: &[ImportContext]) -> Option<String> {
    let integer = |name: &str| format!("Integer(::sce_rust_runtime::test::IntegerType::{name})");
    let declared = match ty {
        TypeOf::Scalar(scalar) => match scalar {
            SceType::Bool => "Bool".to_string(),
            SceType::Int8 => integer("Int8"),
            SceType::Int16 => integer("Int16"),
            SceType::Int32 => integer("Int32"),
            SceType::Int64 => integer("Int64"),
            SceType::Uint8 => integer("Uint8"),
            SceType::Uint16 => integer("Uint16"),
            SceType::Uint32 => integer("Uint32"),
            SceType::Uint64 => integer("Uint64"),
            SceType::Enum(reference) => {
                let import = imports
                    .iter()
                    .find(|import| import.kind == "enum" && import.alias == reference.alias)?;
                let variants: Vec<String> = import.enum_variants.iter().map(|v| owned(v)).collect();
                format!(
                    "Enum {{ name: {}, variants: vec![{}] }}",
                    owned(&import.enum_source_name),
                    variants.join(", ")
                )
            }
            SceType::Float32 | SceType::Float64 | SceType::String | SceType::Bytes => return None,
        },
        TypeOf::Text { max } => format!("Text {{ bound: {} }}", max.max),
        TypeOf::Bytes { max } => format!("Bytes {{ bound: {} }}", max.max),
        TypeOf::Regexp { .. }
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => return None,
        TypeOf::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    };
    Some(format!(
        "::sce_rust_runtime::test::ModuleParameterType::{declared}"
    ))
}
