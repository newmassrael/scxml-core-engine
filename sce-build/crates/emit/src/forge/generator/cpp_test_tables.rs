// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ units of the tables of a test (docs/SCE_TEST_PROFILE.md §11.6 to
//! §11.8, §12.2): a test configuration's `configuration()` and `machine`, a
//! test case's `testCase()`, and a test suite's `suite()`, each the data the
//! profile's runtime and its runner read (`sce/include/test/TestCaseRun.h`,
//! `sce/include/test/Suite.h`). A configuration's unit also says its system
//! ports, names the C++ type of the values of each message type that crosses
//! them and makes a message of one, for who writes a system adapter
//! (docs/adr/0247, D6), and reads the inputs of a recorded trace (`input`,
//! docs/SCE_TTCN3_LANE.md §10.5); and a suite's declares the `main` of its
//! runner program (§4, `sce/include/test/Runner.h`).
//!
//! Which rows each unit holds, and what is refused, is decided by the rows
//! every backend shares ([`super::test_tables`]); this file spells them in
//! C++, and the templates (`forge/cpp/test_{configuration,case,suite}.h.jinja2`)
//! write the declarations around them.

use super::cpp_test_template::{cpp_literal as literal, cpp_record_type, CppCanonical, CppReading};
use super::test_tables::{
    configuration_rows, execute_rows, map_param_rows, module_parameter_rows, selection_expr,
    suite_features, test_case_configuration, trace_records, DeclaredType, EndpointRow,
    TraceRecords,
};
use super::test_template_walk::{
    canonical_form, canonical_value, hex_octets, CanonicalForm, CanonicalSpelling,
};
use super::*;
use crate::forge::import_identity::ImportIdentity;
use crate::forge::value_type::{ScopedRecord, TypeOf, ValueType};
use crate::generator::Language;

/// `text` as the initializer of a C++ `std::optional<std::string>`: none for
/// what the document does not say.
fn optional(text: Option<&str>) -> String {
    match text {
        None => "::std::nullopt".to_string(),
        Some(text) => filters::cpp_text_expression(text),
    }
}

/// The elements of a list of texts, each of `names` as a literal.
fn strings<'n>(names: impl Iterator<Item = &'n String>) -> String {
    names
        .map(|name| literal(name))
        .collect::<Vec<_>>()
        .join(", ")
}

// ── §11.6: the configuration ───────────────────────────────────

/// The unit of the test configuration `m`, whose imports are `imports`: the
/// configuration the runtime reads, its system ports among it, as what makes a
/// system adapter is told of them; the factory of the machines of its component
/// types; the module parameters those components read; and the C++ type and the
/// maker of each message type an adapter writes.
pub(super) fn render_test_configuration_cpp(
    env: &minijinja::Environment,
    m: &TestConfigurationModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let rows = configuration_rows(m, imports, Language::Cpp)?;
    let ptcs: Vec<serde_json::Value> = rows
        .ptcs
        .iter()
        .map(|(id, component)| {
            serde_json::json!({
                "id": literal(id),
                "component_type": literal(&component.machine),
            })
        })
        .collect();
    let endpoint = |row: EndpointRow<'_>| {
        format!(
            "::SCE::Test::Endpoint{{{}, {}}}",
            literal(row.component),
            literal(row.port)
        )
    };
    let connections: Vec<String> = rows
        .connections
        .iter()
        .map(|(a, b)| format!("{{{}, {}}}", endpoint(*a), endpoint(*b)))
        .collect();
    let mappings: Vec<String> = rows
        .mappings
        .iter()
        .map(|(port, system_port)| format!("{{{}, {}}}", endpoint(*port), literal(system_port)))
        .collect();
    let types_json: Vec<serde_json::Value> = rows
        .component_types
        .iter()
        .map(|ty| {
            serde_json::json!({
                "name": literal(&ty.machine),
                "component": format!("::SCE::Generated::{0}::{0}Component", ty.machine),
                "ports": (!ty.ports.is_empty()).then(|| strings(ty.ports.iter())),
                "timers": (!ty.timers.is_empty()).then(|| strings(ty.timers.iter())),
                "capacities": (!ty.capacities.is_empty()).then(|| {
                    let entries: Vec<String> = ty
                        .capacities
                        .iter()
                        .map(|(port, capacity)| format!("{{{}, {capacity}}}", literal(port)))
                        .collect();
                    entries.join(", ")
                }),
            })
        })
        .collect();
    let mut headers: Vec<String> = rows
        .component_types
        .iter()
        .map(|ty| format!("{}_sm.h", ty.machine))
        .collect();
    headers.sort();
    headers.dedup();
    let traced = trace_records(m, imports, Language::Cpp)?;
    let carried = carried_records(m, &traced)?;
    let ports = system_ports(m, imports, &traced)?;
    let (port_ids, inputs, readers) = trace_inputs(m, &traced)?;
    let mut record_includes: Vec<String> = Vec::new();
    for (_, record) in &carried {
        let include = record_unit(&record.name).include_stmt;
        if !record_includes.contains(&include) {
            record_includes.push(include);
        }
    }
    let values: Vec<serde_json::Value> = carried
        .iter()
        .map(|(type_name, record)| {
            serde_json::json!({
                "type": type_name,
                "alias": value_alias(type_name),
                "payload": cpp_record_type(record),
            })
        })
        .collect();

    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("system_ports".into(), serde_json::json!(port_ids));
    ctx.insert("ports".into(), serde_json::Value::Array(ports));
    ctx.insert("values".into(), serde_json::Value::Array(values));
    ctx.insert("record_includes".into(), serde_json::json!(record_includes));
    ctx.insert("inputs".into(), serde_json::Value::Array(inputs));
    ctx.insert("readers".into(), serde_json::Value::Array(readers));
    ctx.insert("configuration_name".into(), m.name.clone().into());
    ctx.insert("mtc_type".into(), literal(&rows.mtc.machine).into());
    ctx.insert("ptcs".into(), serde_json::Value::Array(ptcs));
    ctx.insert(
        "component_types".into(),
        serde_json::Value::Array(types_json),
    );
    ctx.insert("connections".into(), serde_json::json!(connections));
    ctx.insert("mappings".into(), serde_json::json!(mappings));
    ctx.insert(
        "module_parameters".into(),
        serde_json::json!(rows
            .module_parameters
            .iter()
            .map(|id| literal(id))
            .collect::<Vec<_>>()),
    );
    ctx.insert("machine_headers".into(), serde_json::json!(headers));
    l.render(env, "test_configuration", ctx)
}

/// The unit of the record `name`: what names it in C++.
fn record_unit(name: &str) -> ImportIdentity {
    forge_import_identity(
        name,
        &Language::Cpp,
        false,
        &crate::ForgeCompileOptions::default(),
    )
}

/// Each record the system ports of `m` carry, in or out, once, by the name of
/// its type in the test log, in the order `traced` first names it. Two that the
/// unit would give one name ([`value_alias`]) are refused by name: the adapter
/// would be told that a message of one is of the other's type.
fn carried_records<'a>(
    m: &TestConfigurationModel,
    traced: &TraceRecords<'a>,
) -> Result<Vec<(String, &'a ScopedRecord)>, ForgeError> {
    let taken = traced.arms.iter().map(|arm| (&arm.type_name, arm.record));
    let sent = traced
        .outputs
        .iter()
        .filter_map(|arm| Some((&arm.type_name, arm.record?)));
    let mut carried: Vec<(String, &'a ScopedRecord)> = Vec::new();
    for (type_name, record) in taken.chain(sent) {
        let alias = value_alias(type_name);
        match carried.iter().find(|(held, _)| value_alias(held) == alias) {
            None => carried.push((type_name.clone(), record)),
            Some((_, held)) if held.identity == record.identity => {}
            Some((_, held)) => {
                return Err(super::test_tables::refused(
                    ForgeKind::TestConfiguration,
                    &m.name,
                    m.source_location.as_ref(),
                    format!(
                        "two records its system ports carry have the one name '{alias}' in \
                         C++: {} and {}",
                        held.identity, record.identity
                    ),
                ));
            }
        }
    }
    Ok(carried)
}

/// The name the unit gives the C++ type of the values of the message type
/// `type_name`: `<Type>Value`.
fn value_alias(type_name: &str) -> String {
    format!("{}Value", filters::to_pascal_case(type_name.to_string()))
}

/// Each system port of the test configuration `m` as its unit says it to what
/// makes a system adapter (`SCE::Test::SystemPort`; docs/adr/0247, D6 and D12),
/// in document order: its id, the message types of the two lists of its type,
/// which are the ones `traced` says a trace may carry on it, each with the C++
/// type of its values, and what its map hands over.
fn system_ports(
    m: &TestConfigurationModel,
    imports: &[ImportContext],
    traced: &TraceRecords<'_>,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    let message = |type_name: &str| {
        format!(
            "::SCE::Test::PortMessage::value<{}>({})",
            value_alias(type_name),
            literal(type_name)
        )
    };
    traced
        .system_ports
        .iter()
        .map(|id| {
            let inputs: Vec<String> = traced
                .arms
                .iter()
                .filter(|arm| arm.port == *id)
                .map(|arm| message(&arm.type_name))
                .collect();
            let outputs: Vec<String> = traced
                .outputs
                .iter()
                .filter(|arm| arm.port == *id)
                .map(|arm| message(&arm.type_name))
                .collect();
            let params = map_param_rows(m, imports, id)?
                .into_iter()
                .map(|param| {
                    let given = match param.given {
                        TestMapValue::ModuleParameter(parameter) => {
                            format!("::SCE::Test::FromModuleParameter{{{}}}", literal(parameter))
                        }
                        TestMapValue::Value(value) => {
                            let held = value_literal(param.ty, value).ok_or_else(|| {
                                super::test_tables::refused(
                                    ForgeKind::TestConfiguration,
                                    &m.name,
                                    m.source_location.as_ref(),
                                    format!(
                                        "the map parameter '{}' of type {} has no C++ value for \
                                         '{value}'",
                                        param.name, param.ty
                                    ),
                                )
                            })?;
                            format!("::SCE::Test::FixedValue{{{}}}", held.saved())
                        }
                    };
                    Ok(format!(
                        "::SCE::Test::MapParam{{{}, {given}}}",
                        literal(param.name)
                    ))
                })
                .collect::<Result<Vec<String>, ForgeError>>()?;
            Ok(serde_json::json!({
                "id": literal(id),
                "inputs": inputs,
                "outputs": outputs,
                "params": params,
            }))
        })
        .collect()
}

/// What the unit of a configuration writes of the inputs a recorded trace may
/// carry ([`trace_inputs`]): each system port's id as a literal, an arm of
/// `input` per port and record, and each record's reader, writer and maker once.
type TraceInputs = (Vec<String>, Vec<serde_json::Value>, Vec<serde_json::Value>);

/// The name of the unit's function that reads, writes or makes a message of the
/// record whose type in the test log is `type_name`: `read<Record>`,
/// `canonical<Record>`, `message<Record>`.
fn record_function(verb: &str, type_name: &str) -> String {
    format!("{verb}{}", filters::to_pascal_case(type_name.to_string()))
}

/// The inputs a recorded trace may carry on the system ports of the test
/// configuration `m` (docs/SCE_TTCN3_LANE.md §10.2, §10.5), as every backend
/// reads them (`traced`, its [`trace_records`]): each system port's id; an arm
/// of the unit's `input` per port and record its type's `in` list names, in
/// document order; and each record's reader and writer of its canonical form, once, both over
/// the one walk of the form ([`canonical_form`]), so the value a trace hands
/// the run and the value the test log writes of it are the same bytes. Each
/// record is named by its type in the test log, which names its functions, the
/// maker of its message among them, which an adapter hands the run an input by.
fn trace_inputs(
    m: &TestConfigurationModel,
    traced: &TraceRecords<'_>,
) -> Result<TraceInputs, ForgeError> {
    let refused = |why: String| {
        super::test_tables::refused(
            ForgeKind::TestConfiguration,
            &m.name,
            m.source_location.as_ref(),
            why,
        )
    };
    let readers = traced
        .records
        .iter()
        .map(|record| {
            let row = &record.row;
            let reading = CppReading {
                payload: cpp_record_type(row.record),
                what: record.type_name.clone(),
            };
            let read_expr = canonical_form(&reading, &row.record_type, &reading.root(), row.scope)
                .map_err(refused)?;
            let canonical_expr = canonical_value(
                &CppCanonical,
                &row.record_type,
                &CppCanonical.root(),
                row.scope,
            )
            .map_err(refused)?;
            Ok(serde_json::json!({
                "type": record.type_name,
                "read": record_function("read", &record.type_name),
                "canonical": record_function("canonical", &record.type_name),
                "message": record_function("message", &record.type_name),
                "type_literal": literal(&record.type_name),
                "event": format!("::{}::EVENT_NAME", record_unit(&row.record.name).namespace),
                "alias": value_alias(&record.type_name),
                "read_expr": read_expr,
                "canonical_expr": canonical_expr,
            }))
        })
        .collect::<Result<Vec<_>, ForgeError>>()?;
    let inputs = traced
        .arms
        .iter()
        .map(|arm| {
            serde_json::json!({
                "port": literal(arm.port),
                "type": literal(&arm.type_name),
                "read": record_function("read", &arm.type_name),
                "message": record_function("message", &arm.type_name),
            })
        })
        .collect();
    let system_ports = traced.system_ports.iter().map(|id| literal(id)).collect();
    Ok((system_ports, inputs, readers))
}

// ── §11.7: the test case ───────────────────────────────────────

/// The unit of the test case `m`: its name, what it is to show, and its
/// configuration's tables.
pub(super) fn render_test_case_cpp(
    env: &minijinja::Environment,
    m: &TestCaseModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let configuration = test_case_configuration(m, imports)?;
    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("case_name".into(), m.name.clone().into());
    ctx.insert("name_literal".into(), literal(&m.name).into());
    ctx.insert(
        "description".into(),
        optional(m.description.as_deref()).into(),
    );
    ctx.insert(
        "configuration_include".into(),
        configuration.include_stmt.clone().into(),
    );
    ctx.insert(
        "configuration".into(),
        format!("::{}", configuration.namespace).into(),
    );
    l.render(env, "test_case", ctx)
}

// ── §11.8: the suite ───────────────────────────────────────────

/// The unit of the test suite `m`, whose imports are `imports`: its version and
/// the digest of the documents it is generated from, by which its program says
/// to a test manager which suite it is (docs/adr/0247, D3); the features of its
/// feature model, each with what it requires; its module parameters, each with
/// its type, its default and what its document says of it; and its test cases in
/// run order, each with its guard and its selection.
///
/// The digest is the one `options` gives the unit
/// ([`crate::ForgeCompileOptions::source_hash`]); a run that has none writes a
/// unit with none.
pub(super) fn render_test_suite_cpp(
    env: &minijinja::Environment,
    m: &TestSuiteModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let rows = module_parameter_rows(
        m,
        "C++",
        |ty, value| value_literal(ty, value).map(|held| held.canonical()),
        |ty| declared_type(ty, imports),
    )?;
    let parameters: Vec<serde_json::Value> = rows
        .iter()
        .zip(&m.module_parameters)
        .map(|(row, declared)| {
            let mut held = row.json(literal(row.id));
            held["description"] = optional(declared.description.as_deref()).into();
            held["secret"] = declared.secret.into();
            held
        })
        .collect();
    let features: Vec<serde_json::Value> = suite_features(imports)
        .map(|feature| {
            serde_json::json!({
                "name": literal(&feature.name),
                "required": strings(feature.requires.iter()),
            })
        })
        .collect();
    let mut includes: Vec<String> = Vec::new();
    let mut executes: Vec<serde_json::Value> = Vec::new();
    for execute in execute_rows(m, imports)? {
        let case = execute.test_case;
        if !includes.contains(&case.include_stmt) {
            includes.push(case.include_stmt.clone());
        }
        let guard = match execute.guard {
            None => "::std::nullopt".to_string(),
            Some(us) => format!("::SCE::Test::Duration{{{us}}}"),
        };
        let selection = match &execute.selection {
            None => "nullptr".to_string(),
            Some(expr) => format!(
                "[](const ::SCE::Test::Features &world) {{ return {}; }}",
                selection_expr(expr, &|feature: &str| format!(
                    "::SCE::Test::enabled(world, {})",
                    literal(feature)
                ))
            ),
        };
        executes.push(serde_json::json!({
            "test_case": format!("::{}::testCase()", case.namespace),
            "guard": guard,
            "max_rounds": execute.max_rounds,
            "selection": selection,
        }));
    }
    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("suite_name".into(), m.name.clone().into());
    ctx.insert("name_literal".into(), literal(&m.name).into());
    ctx.insert("version".into(), optional(m.version.as_deref()).into());
    ctx.insert(
        "source_hash".into(),
        optional(options.source_hash.as_deref()).into(),
    );
    ctx.insert("features".into(), serde_json::Value::Array(features));
    ctx.insert("parameters".into(), serde_json::Value::Array(parameters));
    ctx.insert("executes".into(), serde_json::Value::Array(executes));
    ctx.insert("case_includes".into(), serde_json::json!(includes));
    l.render(env, "test_suite", ctx)
}

/// The type `ty` of a module parameter as the suite's table declares it to the
/// runtime (`SCE::Test::ModuleParameterType`), as the shared rows read it
/// ([`super::test_tables::declared_type`]).
fn declared_type(ty: &ValueType, imports: &[ImportContext]) -> Option<String> {
    let declared = match super::test_tables::declared_type(ty, imports)? {
        DeclaredType::Bool => "Bool{}".to_string(),
        DeclaredType::Integer(name) => format!("Integer::{name}"),
        DeclaredType::Text(bound) => format!("Text{{{bound}u}}"),
        DeclaredType::Bytes(bound) => format!("Bytes{{{bound}u}}"),
        DeclaredType::Enum { name, variants } => format!(
            "Enum{{{}, ::std::vector<::std::string>{{{}}}}}",
            literal(name),
            strings(variants.iter())
        ),
    };
    Some(format!("::SCE::Test::ParameterType::{declared}"))
}

/// A literal of docs/SCE_TEST_PROFILE.md §11.4 of a type a module parameter or
/// a map parameter may have, by its form, each value as C++ spells it.
enum ValueLiteral {
    /// A truth value.
    Bool(&'static str),
    /// The number, a value of its C++ type, and the type's name in the names of
    /// the writers of the saved values, `Uint32`.
    Integer(String, String),
    /// The text.
    Text(String),
    /// The name of a variant.
    Variant(String),
    /// The byte string.
    Bytes(String),
}

/// The literal `value` of the type `ty`. `None` for a type no module parameter
/// and no map parameter has, and for a literal that is none of its type.
fn value_literal(ty: &ValueType, value: &str) -> Option<ValueLiteral> {
    match ty {
        TypeOf::Scalar(SceType::Bool) => match value.trim() {
            "true" => Some(ValueLiteral::Bool("true")),
            "false" => Some(ValueLiteral::Bool("false")),
            _ => None,
        },
        TypeOf::Scalar(SceType::Enum(_)) => Some(ValueLiteral::Variant(literal(value.trim()))),
        TypeOf::Scalar(scalar) if scalar.int_value_range().is_some() => {
            let digits = super::cpp_test_template::cpp_integer_literal(value)?;
            let name = scalar.as_attr();
            let (first, rest) = name.split_at(1);
            Some(ValueLiteral::Integer(
                format!("{}{{{digits}}}", cpp_type(scalar)),
                format!("{}{rest}", first.to_uppercase()),
            ))
        }
        TypeOf::Text { .. } => Some(ValueLiteral::Text(filters::cpp_text_expression(value))),
        TypeOf::Bytes { .. } => {
            let octets: Vec<String> = hex_octets(value)?
                .iter()
                .map(|pair| format!("0x{pair}"))
                .collect();
            Some(ValueLiteral::Bytes(format!(
                "::std::vector<::std::uint8_t>{{{}}}",
                octets.join(", ")
            )))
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

impl ValueLiteral {
    /// The value in the canonical form of its type (docs/SCE_TEST_PROFILE.md
    /// §12.5), by the writers a message's value is written by
    /// (`sce/include/test/Canonical.h`): how a suite's table holds a default,
    /// which the runtime judges as it judges a value given in its place.
    fn canonical(&self) -> String {
        const CANONICAL: &str = "::SCE::Test::Canonical";
        match self {
            ValueLiteral::Bool(held) => format!("{CANONICAL}::boolean({held})"),
            ValueLiteral::Integer(number, _) => format!("{CANONICAL}::integer({number})"),
            ValueLiteral::Text(text) => format!("{CANONICAL}::text({text})"),
            ValueLiteral::Variant(name) => format!("{CANONICAL}::enumerated({name})"),
            ValueLiteral::Bytes(octets) => format!("{CANONICAL}::bytes({octets})"),
        }
    }

    /// The value as a run holds a module parameter's
    /// (`SCE::Test::ModuleParameterValue`), by the writer of its type
    /// (`sce/include/saved/SavedValues.h`): how a configuration's table holds
    /// what its map fixes, which the system adapter reads beside the values of
    /// module parameters.
    fn saved(&self) -> String {
        const SAVED: &str = "::SCE::Saved";
        match self {
            ValueLiteral::Bool(held) => format!("{SAVED}::savedWriteBool({held})"),
            ValueLiteral::Integer(number, ty) => format!("{SAVED}::savedWrite{ty}({number})"),
            ValueLiteral::Text(text) => format!("{SAVED}::savedWriteString({text})"),
            ValueLiteral::Variant(name) => format!("{SAVED}::JsonValue({name})"),
            ValueLiteral::Bytes(octets) => format!("{SAVED}::savedWriteBytes({octets})"),
        }
    }
}
