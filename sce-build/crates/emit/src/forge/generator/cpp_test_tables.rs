// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ units of the tables of a test (docs/SCE_TEST_PROFILE.md §11.6 to
//! §11.8, §12.2): a test configuration's `configuration()` and `machine`, a
//! test case's `testCase()`, and a test suite's `suite()`, each the data the
//! profile's runtime and its runner read (`sce/include/test/TestCaseRun.h`,
//! `sce/include/test/Suite.h`). A configuration's unit also reads the inputs
//! of a recorded trace (`input`, docs/SCE_TTCN3_LANE.md §10.5), and a suite's
//! declares the `main` of its runner program (§4, `sce/include/test/Runner.h`).
//!
//! Which rows each unit holds, and what is refused, is decided by the rows
//! every backend shares ([`super::test_tables`]); this file spells them in
//! C++, and the templates (`forge/cpp/test_{configuration,case,suite}.h.jinja2`)
//! write the declarations around them.

use super::cpp_test_template::{cpp_literal as literal, cpp_record_type, CppCanonical, CppReading};
use super::test_tables::{
    configuration_rows, execute_rows, module_parameter_rows, selection_expr, suite_features,
    test_case_configuration, trace_records, DeclaredType, EndpointRow,
};
use super::test_template_walk::{
    canonical_form, canonical_value, hex_octets, CanonicalForm, CanonicalSpelling,
};
use super::*;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// The elements of a list of texts, each of `names` as a literal.
fn strings<'n>(names: impl Iterator<Item = &'n String>) -> String {
    names
        .map(|name| literal(name))
        .collect::<Vec<_>>()
        .join(", ")
}

// ── §11.6: the configuration ───────────────────────────────────

/// The unit of the test configuration `m`, whose imports are `imports`: the
/// configuration the runtime reads, the factory of the machines of its
/// component types and the module parameters those components read.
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
    let (system_ports, inputs, readers) = trace_inputs(m, imports)?;

    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("system_ports".into(), serde_json::json!(system_ports));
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

/// What the unit of a configuration writes of the inputs a recorded trace may
/// carry ([`trace_inputs`]): each system port's id as a literal, an arm of
/// `input` per port and record, and each record's reader and writer once.
type TraceInputs = (Vec<String>, Vec<serde_json::Value>, Vec<serde_json::Value>);

/// The name of the unit's function that reads, or writes, the record whose
/// type in the test log is `type_name`: `read<Record>`, `canonical<Record>`.
fn record_function(verb: &str, type_name: &str) -> String {
    format!("{verb}{}", filters::to_pascal_case(type_name.to_string()))
}

/// The inputs a recorded trace may carry on the system ports of the test
/// configuration `m` (docs/SCE_TTCN3_LANE.md §10.2, §10.5), as every backend
/// reads them ([`trace_records`]): each system port's id; an arm of the unit's
/// `input` per port and record its type's `in` list names, in document order;
/// and each record's reader and writer of its canonical form, once, both over
/// the one walk of the form ([`canonical_form`]), so the value a trace hands
/// the run and the value the test log writes of it are the same bytes. Each
/// record is named by its type in the test log, which names its functions,
/// and its unit is included, through which the enums and records it holds are.
fn trace_inputs(
    m: &TestConfigurationModel,
    imports: &[ImportContext],
) -> Result<TraceInputs, ForgeError> {
    let refused = |why: String| {
        super::test_tables::refused(
            ForgeKind::TestConfiguration,
            &m.name,
            m.source_location.as_ref(),
            why,
        )
    };
    let unit = |name: &str| {
        forge_import_identity(
            name,
            &Language::Cpp,
            false,
            &crate::ForgeCompileOptions::default(),
        )
    };
    let traced = trace_records(m, imports, Language::Cpp)?;
    let readers = traced
        .records
        .iter()
        .map(|record| {
            let row = &record.row;
            let payload = cpp_record_type(row.record);
            let reading = CppReading {
                payload: payload.clone(),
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
                "payload": payload,
                "read_expr": read_expr,
                "canonical_expr": canonical_expr,
                "include": unit(&row.record.name).include_stmt,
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
                "event": format!("::{}::EVENT_NAME", unit(&arm.record.name).namespace),
                "read": record_function("read", &arm.type_name),
                "canonical": record_function("canonical", &arm.type_name),
            })
        })
        .collect();
    let system_ports = traced.system_ports.iter().map(|id| literal(id)).collect();
    Ok((system_ports, inputs, readers))
}

// ── §11.7: the test case ───────────────────────────────────────

/// The unit of the test case `m`: its name, and its configuration's tables.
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

/// The unit of the test suite `m`, whose imports are `imports`: the features of
/// its feature model, each with what it requires; its module parameters, each
/// with its type and its default; and its test cases in run order, each with its
/// guard and its selection.
pub(super) fn render_test_suite_cpp(
    env: &minijinja::Environment,
    m: &TestSuiteModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let rows = module_parameter_rows(m, "C++", canonical_default, |ty| declared_type(ty, imports))?;
    let parameters: Vec<serde_json::Value> =
        rows.iter().map(|row| row.json(literal(row.id))).collect();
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
            "selection": selection,
        }));
    }
    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    ctx.insert("suite_name".into(), m.name.clone().into());
    ctx.insert("name_literal".into(), literal(&m.name).into());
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

/// The default `value` of a module parameter of type `ty`, a literal of
/// docs/SCE_TEST_PROFILE.md §11.4, in the canonical form of its type (§12.5), by
/// the writers a message's value is written by (`sce/include/test/Canonical.h`):
/// the runtime judges it as it judges a value given in its place. `None` for a
/// type a suite declares no module parameter of, and for a literal that is none
/// of its type.
fn canonical_default(ty: &ValueType, value: &str) -> Option<String> {
    const CANONICAL: &str = "::SCE::Test::Canonical";
    match ty {
        TypeOf::Scalar(SceType::Bool) => match value.trim() {
            held @ ("true" | "false") => Some(format!("{CANONICAL}::boolean({held})")),
            _ => None,
        },
        TypeOf::Scalar(SceType::Enum(_)) => Some(format!(
            "{CANONICAL}::enumerated({})",
            literal(value.trim())
        )),
        TypeOf::Scalar(scalar) if scalar.int_value_range().is_some() => Some(format!(
            "{CANONICAL}::integer({}{{{}}})",
            cpp_type(scalar),
            super::cpp_test_template::cpp_integer_literal(value)?
        )),
        TypeOf::Text { .. } => Some(format!(
            "{CANONICAL}::text({})",
            filters::cpp_text_expression(value)
        )),
        TypeOf::Bytes { .. } => {
            let octets: Vec<String> = hex_octets(value)?
                .iter()
                .map(|pair| format!("0x{pair}"))
                .collect();
            Some(format!(
                "{CANONICAL}::bytes(::std::vector<::std::uint8_t>{{{}}})",
                octets.join(", ")
            ))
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
