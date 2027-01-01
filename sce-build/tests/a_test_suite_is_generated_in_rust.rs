// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a test generated in Rust (docs/SCE_TEST_PROFILE.md §11.6 to
//! §11.9, §12.2, §12.6 slice 6): a test configuration's unit declares the
//! configuration the profile's runtime reads, the factory of its components'
//! machines, the module parameters they read and the system ports with what
//! their maps hand over; a test case's unit its entry of the runner, through its configuration's unit; a suite's unit the features
//! its test cases are selected by, its module parameters, each with its type and
//! its default, and its test cases in run order, each with its guard and its
//! selection. A port type writes no file. The twin of `a_test_suite_is_generated_in_cpp.rs`, over the
//! same fixtures.
//!
//! What the generated tables do when they run is held by
//! `backends/rust/suite-runners/tests/a_test_suite_runs_through_its_runner.rs`, which
//! runs the suite through `sce_rust_runtime::test::run_suite` over the machines
//! compiled from the same fixtures (the tree `rust-static-datamodel`, which the
//! build script of `sce-rust-scenarios` writes).

use crate::common;

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located};
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The directory of the documents the runtime's end-to-end tests run.
fn runtime_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/runtime")
}

/// The directory of the documents over imported records and enums.
fn imports_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/imports")
}

fn generate(path: &Path) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    sce_build::compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .map(|output| output.files)
}

/// The one file the document at `path`, named `name`, generates on Rust,
/// `<name>.rs`.
fn file_at(path: &Path, name: &str) -> String {
    let files = generate(path).unwrap_or_else(|e| panic!("{name} generates on Rust: {e:?}"));
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(names, [format!("{name}.rs").as_str()], "{name}");
    files[0].1.clone()
}

/// The one file the runtime fixture `name` generates on Rust.
fn unit(name: &str) -> String {
    file_at(&runtime_dir().join(format!("{name}.scxml")), name)
}

/// Where `needle` first stands in `haystack`, which holds it.
fn at(haystack: &str, needle: &str) -> usize {
    haystack
        .find(needle)
        .unwrap_or_else(|| panic!("the generated code holds `{needle}`:\n{haystack}"))
}

/// The text of `code` from `from` up to `to`, both of which it holds in that
/// order.
fn between<'c>(code: &'c str, from: &str, to: &str) -> &'c str {
    let start = at(code, from);
    let end = start + at(&code[start..], to);
    &code[start..end]
}

/// §11.6, §12.2: a configuration is the table the runtime reads, its
/// components' machines named by their documents, and the module parameters
/// those components read.
#[test]
fn a_configuration_is_its_table_its_machines_and_what_they_read() {
    let asking = unit("asking_configuration");
    for needle in [
        "pub fn configuration() -> ::sce_rust_runtime::test::Configuration {",
        "mtc_type: \"param_asker\".to_string(),",
        "ptc_types: ::std::collections::BTreeMap::new(),",
        "connections: Vec::new(),",
        "(::sce_rust_runtime::test::Endpoint::new(\"mtc\", \"sut\"), \"sut\".to_string()),",
        "pub fn machine(component_type: &str) -> \
         Option<Box<dyn ::sce_rust_runtime::test::ComponentMachine>> {",
        "\"param_asker\" => Box::<super::param_asker_sm::ParamAskerComponent>::default(),",
        "_ => return None,",
        "pub fn module_parameters() -> Vec<String> {",
        "vec![\"job\".to_string()]",
    ] {
        assert!(
            asking.contains(needle),
            "asking_configuration holds `{needle}`"
        );
    }
    let ports = between(&asking, "ports_of_type:", "timers_of_type:");
    assert!(
        ports.contains("(\"param_asker\".to_string(), vec![\"sut\".to_string()]),"),
        "{ports}"
    );
    let timers = between(&asking, "timers_of_type:", "connections:");
    assert!(
        timers.contains("(\"param_asker\".to_string(), vec![\"deadline\".to_string()]),"),
        "{timers}"
    );
    assert!(
        !asking.contains("exchange_port"),
        "a port type writes no unit, so none is named"
    );
    assert!(
        !asking.contains("\nuse "),
        "every unit is named through its sibling module"
    );

    let serving = unit("serving_configuration");
    for needle in [
        "mtc_type: \"coordinator\".to_string(),",
        "(\"answerer\".to_string(), \"answerer\".to_string()),",
        "(::sce_rust_runtime::test::Endpoint::new(\"mtc\", \"peer\"), \
         ::sce_rust_runtime::test::Endpoint::new(\"answerer\", \"peer\")),",
        "mappings: Vec::new(),",
        "timers_of_type: ::std::collections::BTreeMap::new(),",
        "\"answerer\" => Box::<super::answerer_sm::AnswererComponent>::default(),",
    ] {
        assert!(
            serving.contains(needle),
            "serving_configuration holds `{needle}`"
        );
    }
    assert!(
        at(
            &serving,
            "\"coordinator\" => Box::<super::coordinator_sm::CoordinatorComponent>"
        ) < at(
            &serving,
            "\"answerer\" => Box::<super::answerer_sm::AnswererComponent>"
        ),
        "the MTC's type comes first"
    );
    let reads = &serving[at(&serving, "pub fn module_parameters() -> Vec<String> {")..];
    assert!(
        reads.contains("Vec::new()") && !reads.contains("vec!["),
        "a configuration whose components read none lists none: {reads}"
    );

    let keeping = unit("keeping_configuration");
    for needle in [
        "(\"ptc_keeper\".to_string(), vec![\"patience\".to_string(), \"linger\".to_string()]),",
        "(\"idler\".to_string(), vec![\"peer\".to_string()]),",
        "(::sce_rust_runtime::test::Endpoint::new(\"idler\", \"peer\"), \"quiet\".to_string()),",
    ] {
        assert!(
            keeping.contains(needle),
            "keeping_configuration holds `{needle}`"
        );
    }
    let ports = between(&keeping, "ports_of_type:", "timers_of_type:");
    assert!(
        !ports.contains("\"ptc_keeper\""),
        "a type that declares no port has no entry: {ports}"
    );
}

/// docs/SCE_TTCN3_LANE.md §10.2, §10.5: a configuration reads the inputs of a
/// recorded trace. Each record on the `in` list of a system port's type is read
/// back from its canonical form and written in it, once, through the sibling
/// module of its event schema; an input on a port the configuration does not
/// have, or of a type its port does not take, is refused by name, and a
/// record only sent to the system under test is not read.
#[test]
fn a_configuration_reads_the_inputs_of_a_recorded_trace() {
    let asking = unit("asking_configuration");
    for needle in [
        "fn read_job_reply(value: &::sce_rust_runtime::json::Value) -> \
         Result<super::job_reply::JobReplyPayload, ::sce_rust_runtime::test::TraceRefusal> {",
        "let record_0 = ::sce_rust_runtime::test::from_canonical::record(value, \
         &[\"job\", \"code\"], \"job_reply\")?;",
        "super::job_reply::JobReplyPayload { job: \
         ::sce_rust_runtime::test::from_canonical::integer(\
         ::sce_rust_runtime::test::from_canonical::field(record_0, \"job\", \"job_reply.job\")?, \
         \"job_reply.job\")?, code: ",
        "fn canonical_job_reply(value: &super::job_reply::JobReplyPayload) -> \
         ::sce_rust_runtime::json::Value {",
        "::sce_rust_runtime::test::canonical::integer(value.code)",
        "pub fn input(system_port: &str, type_name: &str, payload: \
         &::sce_rust_runtime::test::TracePayload) -> Result<::sce_rust_runtime::test::Crossing, \
         ::sce_rust_runtime::test::TraceRefusal> {",
        "(\"sut\", \"job_reply\") => Ok(::sce_rust_runtime::test::Crossing::Value(\
         ::sce_rust_runtime::test::Message::new(super::job_reply::EVENT_NAME, \
         read_job_reply(payload.value_of(type_name)?)?, \"job_reply\", canonical_job_reply))),",
        "pub const CODECS: ::sce_rust_runtime::test::Codecs = ::sce_rust_runtime::test::Codecs::NONE;",
        "_ => Err(::sce_rust_runtime::test::TraceRefusal::not_an_input(system_port, type_name, \
         &[\"sut\"])),",
    ] {
        assert!(
            asking.contains(needle),
            "asking_configuration holds `{needle}`:\n{asking}"
        );
    }
    assert!(
        !asking.contains("read_job_request"),
        "a record the components only send is not read: {asking}"
    );
    assert_eq!(
        asking.matches("fn read_job_reply(").count(),
        1,
        "a record is read by one function"
    );

    let keeping = unit("keeping_configuration");
    assert!(
        keeping.contains(
            "(\"quiet\", \"job_reply\") => Ok(::sce_rust_runtime::test::Crossing::Value(\
             ::sce_rust_runtime::test::Message::new(super::job_reply::EVENT_NAME, \
             read_job_reply(payload.value_of(type_name)?)?, \"job_reply\", canonical_job_reply))),"
        ),
        "{keeping}"
    );

    let serving = unit("serving_configuration");
    assert!(
        serving.contains(
            "pub fn input(system_port: &str, type_name: &str, _payload: \
             &::sce_rust_runtime::test::TracePayload) -> Result<::sce_rust_runtime::test::Crossing, \
             ::sce_rust_runtime::test::TraceRefusal> {\n    \
             Err(::sce_rust_runtime::test::TraceRefusal::not_an_input(system_port, type_name, \
             &[]))\n}"
        ),
        "a configuration with no system port refuses every input: {serving}"
    );
    assert!(!serving.contains("fn read_"), "{serving}");
}

/// docs/SCE_TTCN3_LANE.md §10.3: the configuration whose system port takes a
/// record of every form of the canonical value generates a public reader and
/// writer of each, which `backends/rust/tests/tests/a_record_reads_back_the_form_it_writes.rs`
/// compiles and round-trips, in shapes clippy's `-D warnings` does not refuse.
#[test]
fn a_configuration_reads_a_record_of_every_form() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/trace_forms/forms_configuration.scxml");
    let forms = file_at(&path, "forms_configuration");
    for record in ["order_placed", "job_status", "form_extras"] {
        for needle in [
            format!("pub fn read_{record}(value: &::sce_rust_runtime::json::Value)"),
            format!("pub fn canonical_{record}(value: &"),
            format!(
                "(\"sut\", \"{record}\") => Ok(::sce_rust_runtime::test::Crossing::Value(\
                 ::sce_rust_runtime::test::Message::new("
            ),
        ] {
            assert!(forms.contains(&needle), "`{needle}` in\n{forms}");
        }
    }
    for needle in [
        "::sce_rust_runtime::test::from_canonical::open_enumerated(",
        "::sce_rust_runtime::test::from_canonical::nullable(",
        "::sce_rust_runtime::test::from_canonical::union_case(",
        "::sce_rust_runtime::test::from_canonical::bytes(",
        ".transpose()?",
    ] {
        assert!(forms.contains(needle), "`{needle}` in\n{forms}");
    }
    // The readers and writers stand between the factory of the machines, whose
    // `return None` is the template's, and `input`.
    let readers = between(&forms, "pub fn read_", "pub fn input(");
    for refused in ["return ", "None => None", "while let", "Ok(read?)"] {
        assert!(!readers.contains(refused), "`{refused}` in\n{readers}");
    }
}

/// §11.7: a test case is its name and its configuration's tables, reached
/// through the configuration's unit.
#[test]
fn a_test_case_names_its_configurations_tables() {
    let case = unit("answers_the_job");
    for needle in [
        "pub const NAME: &str = \"answers_the_job\";",
        "pub fn test_case() -> ::sce_rust_runtime::test::TestCase {",
        "name: NAME.to_string(),",
        "configuration: super::asking_configuration::configuration(),",
        "machines: ::std::sync::Arc::new(super::asking_configuration::machine),",
        "module_parameters: super::asking_configuration::module_parameters(),",
        "system_ports: super::asking_configuration::system_ports(),",
        "inputs: super::asking_configuration::input,",
        "codecs: super::asking_configuration::CODECS,",
    ] {
        assert!(case.contains(needle), "answers_the_job holds `{needle}`");
    }
}

/// The text of one `<sce:execute>` of a suite's unit: its test case, its
/// guard and its selection.
fn execute(test_case: &str, guard: &str, selection: &str) -> String {
    format!(
        "test_case: super::{test_case}::test_case(),\n                guard: {guard},\n                \
         selection: {selection},"
    )
}

/// The selection that holds in a world that enables what `body` tests.
fn selects(body: &str) -> String {
    format!("Some(|world: &::sce_rust_runtime::test::Features| {body})")
}

/// The test of a world that enables `feature`.
fn enabled(feature: &str) -> String {
    format!("::sce_rust_runtime::test::enabled(world, \"{feature}\")")
}

/// The entry of the feature `name` in a suite's table, which requires
/// `requires`, the expression of a list.
fn feature(name: &str, requires: &str) -> String {
    format!(
        "::sce_rust_runtime::test::Feature {{\n                \
         name: \"{name}\".to_string(),\n                requires: {requires},\n            }},"
    )
}

/// The entry of the module parameter `id` in a suite's table: its type
/// `parameter_type`, a variant of `ModuleParameterType`, and its default, the
/// expression of an optional. Its document says nothing else of it.
fn parameter(id: &str, parameter_type: &str, default: &str) -> String {
    parameter_saying(id, parameter_type, default, "None", false)
}

/// The entry [`parameter`] writes, of one whose document says what it is, the
/// expression `description` of an optional, and whether it is a `secret`.
fn parameter_saying(
    id: &str,
    parameter_type: &str,
    default: &str,
    description: &str,
    secret: bool,
) -> String {
    format!(
        "::sce_rust_runtime::test::ModuleParameter {{\n                \
         id: \"{id}\".to_string(),\n                \
         parameter_type: ::sce_rust_runtime::test::ModuleParameterType::{parameter_type},\n                \
         default: {default},\n                \
         description: {description},\n                \
         secret: {secret},\n            }},"
    )
}

/// The type of an integer module parameter, by the runtime's name for it.
fn integer(name: &str) -> String {
    format!("Integer(::sce_rust_runtime::test::IntegerType::{name})")
}

/// A default written by the writer `form` of the canonical form of a value.
fn written(form: &str, value: &str) -> String {
    format!("Some(::sce_rust_runtime::test::canonical::{form}({value}))")
}

/// §11.8, §12.4, P11: a suite holds the features of its feature model, each
/// with what it requires, its module parameters with their types and defaults,
/// and its test cases in run order, each with its guard and its selection over
/// the features, the outermost join of a selection bare as a closure body is;
/// the feature model writes no unit, so none is named.
#[test]
fn a_suite_holds_its_cases_in_order_with_guards_and_selections() {
    let suite = unit("runtime_suite");
    for needle in [
        "pub fn suite() -> ::sce_rust_runtime::test::Suite {".to_string(),
        "name: \"runtime_suite\".to_string(),".to_string(),
        feature("ptcs", "Vec::new()"),
        feature("removal", "vec![\"ptcs\".to_string()]"),
        feature("guard", "Vec::new()"),
        parameter("job", &integer("Uint32"), &written("integer", "7_u32")),
    ] {
        assert!(
            suite.contains(&needle),
            "runtime_suite holds `{needle}`:\n{suite}"
        );
    }
    assert!(!suite.contains("runtime_features"), "{suite}");
    let executes = [
        execute("answers_the_job", "Some(10000000)", "None"),
        execute("serves_a_ptc", "None", &selects(&enabled("ptcs"))),
        execute(
            "keeps_a_ptc",
            "None",
            &selects(&format!("{} && {}", enabled("ptcs"), enabled("removal"))),
        ),
        execute(
            "answers_before_the_guard",
            "Some(100)",
            &selects(&format!("{} || {}", enabled("guard"), enabled("removal"))),
        ),
    ];
    let mut last = 0;
    for execute in executes {
        let found = at(&suite, &execute);
        assert!(found > last, "the test cases are in run order: `{execute}`");
        last = found;
    }
}

/// docs/adr/0247, D3 and D12: what a test manager tells a person of a suite is
/// in its tables: the version its author gave it, the digest of the documents
/// its unit is generated from, where the run of the generator has one, what
/// each module parameter is and whether it is a secret, and what a test case is
/// to show. What a document does not say is none, and no empty text.
#[test]
fn a_suite_says_what_its_documents_tell_a_person() {
    let bench = runtime_dir().with_file_name("bench");
    let path = bench.join("bench_suite.scxml");
    let digest = "5e".repeat(32);
    let options = ForgeCompileOptions {
        source_hash: Some(digest.clone()),
        ..ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_file(&path, Language::Rust, &[], &options)
        .unwrap_or_else(|e| panic!("bench_suite generates on Rust: {e:?}"));
    let suite = &output.files[0].1;
    for needle in [
        "version: Some(\"1.2.0\".to_string()),".to_string(),
        format!("source_hash: Some(\"{digest}\".to_string()),"),
        parameter_saying(
            "access_key",
            "Bytes { bound: 16 }",
            "None",
            "Some(\"The key the device was given.\".to_string())",
            true,
        ),
        parameter_saying(
            "answer_limit_ms",
            &integer("Uint32"),
            &written("integer", "500_u32"),
            "Some(\"The longest an answer may take, in milliseconds.\".to_string())",
            false,
        ),
    ] {
        at(suite, &needle);
    }
    let unversioned = unit("runtime_suite");
    for needle in ["version: None,", "source_hash: None,"] {
        at(&unversioned, needle);
    }
    let described = file_at(&bench.join("answers_in_time.scxml"), "answers_in_time");
    at(
        &described,
        "description: Some(\"The device answers a request within the limit while it stays in \
         the mode it is expected in.\".to_string()),",
    );
    at(&unit("answers_the_job"), "description: None,");
}

/// docs/SCE_TTCN3_LANE.md §4: a suite's unit is the runner program's: its
/// `main` hands the runner the suite, whose table says all a value given on the
/// command line is judged by, so the unit writes no reader of one.
#[test]
fn a_suite_is_the_runner_program_of_its_traces() {
    let suite = unit("runtime_suite");
    for needle in [
        "pub fn main() -> ::std::process::ExitCode {",
        "::sce_rust_runtime::test::runner::main(&suite(), ::std::env::args().skip(1))",
    ] {
        assert!(
            suite.contains(needle),
            "runtime_suite holds `{needle}`:\n{suite}"
        );
    }
    assert!(!suite.contains("fn module_parameter"), "{suite}");
}

/// A suite whose selection joins a join keeps the inner one in parentheses,
/// and one that declares no module parameter and runs no test case holds the
/// empty tables.
#[test]
fn a_selection_keeps_its_inner_joins_and_an_empty_suite_its_empty_tables() {
    let dir = tempfile::tempdir().expect("a directory");
    let nested = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="nested">
  <sce:import kind="feature-model" src="{runtime}/runtime_features.scxml" as="Features"/>
  <sce:import kind="test-case" src="{runtime}/serves_a_ptc.scxml" as="ServesAPtc"/>
  <sce:execute test-case="ServesAPtc" requires="all(ptcs, any(guard, removal))"/>
</scxml>
"#,
        runtime = runtime_dir().display()
    );
    let path = dir.path().join("nested.scxml");
    std::fs::write(&path, nested).expect("the suite is written");
    let text = file_at(&path, "nested");
    let body = format!(
        "{} && ({} || {})",
        enabled("ptcs"),
        enabled("guard"),
        enabled("removal")
    );
    assert!(
        text.contains(&execute("serves_a_ptc", "None", &selects(&body))),
        "{text}"
    );
    assert!(
        text.contains("module_parameters: Vec::new(),"),
        "a suite that declares no module parameter holds none: {text}"
    );

    let empty = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="empty_suite">
</scxml>
"#;
    let path = dir.path().join("empty_suite.scxml");
    std::fs::write(&path, empty).expect("the suite is written");
    let text = file_at(&path, "empty_suite");
    for table in ["features", "module_parameters", "executes"] {
        assert!(
            text.contains(&format!("        {table}: Vec::new(),")),
            "an empty suite has no {table}: {text}"
        );
    }
}

/// §11.8, §12.2, §12.5: each module parameter has its type, by which the runtime
/// judges every value of it, an enum with the names of its variants in the
/// order its document declares them; and its default in the canonical form of
/// that type, by the writer a message's value of it is written by.
#[test]
fn a_module_parameter_has_its_type_and_the_canonical_form_of_its_default() {
    let dir = tempfile::tempdir().expect("a directory");
    let suite = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="typed_defaults">
  <sce:import kind="enum" src="{imports}/paint_color.scxml" as="Paint"/>
  <sce:import kind="test-case" src="{runtime}/answers_the_job.scxml" as="AnswersTheJob"/>
  <sce:module-parameter id="job" type="uint32" value="7"/>
  <sce:module-parameter id="armed" type="bool" value="true"/>
  <sce:module-parameter id="offset" type="int8" value="-5"/>
  <sce:module-parameter id="widest" type="uint64" value="18446744073709551615"/>
  <sce:module-parameter id="label" type="string[8]" value="nightly"/>
  <sce:module-parameter id="key" type="bytes[2]" value="0aff"/>
  <sce:module-parameter id="color" type="enum:Paint" value="green"/>
  <sce:execute test-case="AnswersTheJob"/>
</scxml>
"#,
        imports = imports_dir().display(),
        runtime = runtime_dir().display()
    );
    let path = dir.path().join("typed_defaults.scxml");
    std::fs::write(&path, suite).expect("the suite is written");
    let text = file_at(&path, "typed_defaults");
    for needle in [
        parameter("job", &integer("Uint32"), &written("integer", "7_u32")),
        parameter("armed", "Bool", &written("boolean", "true")),
        parameter("offset", &integer("Int8"), &written("integer", "-5_i8")),
        parameter(
            "widest",
            &integer("Uint64"),
            &written("integer", "18446744073709551615_u64"),
        ),
        parameter(
            "label",
            "Text { bound: 8 }",
            &written("text", "\"nightly\""),
        ),
        parameter(
            "key",
            "Bytes { bound: 2 }",
            &written("bytes", "b\"\\x0a\\xff\""),
        ),
        parameter(
            "color",
            "Enum { name: \"paint_color\".to_string(), variants: vec![\"red\".to_string(), \
             \"green\".to_string(), \"blue\".to_string()] }",
            &written("enumerated", "\"green\""),
        ),
        execute("answers_the_job", "None", "None"),
    ] {
        assert!(
            text.contains(&needle),
            "typed_defaults holds `{needle}`:\n{text}"
        );
    }
    assert!(
        !text.contains("super::paint_color"),
        "an enum is known by its names, so its unit is not read"
    );
}

/// §11.8, docs/adr/0247, D12: a module parameter with no default has none in the
/// suite's table, which says what a value given for it is judged by, what the
/// document says it is and whether it is a secret as it says them of any other.
#[test]
fn a_module_parameter_with_no_default_has_none_in_the_table() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = common::profile_suite::write_suite_without_defaults(dir.path(), &runtime_dir());
    let text = file_at(&path, "no_defaults");
    for needle in [
        parameter_saying(
            "job",
            &integer("Uint32"),
            "None",
            "Some(\"The job the device is asked for.\".to_string())",
            false,
        ),
        parameter(
            "run_label",
            "Text { bound: 8 }",
            &written("text", "\"nightly\""),
        ),
        parameter_saying("key", "Bytes { bound: 2 }", "None", "None", true),
    ] {
        assert!(
            text.contains(&needle),
            "no_defaults holds `{needle}`:\n{text}"
        );
    }
}

/// The entry of the system port `id` in a configuration's table: the expressions
/// of the lists of its message types and of what its map hands over.
fn system_port(id: &str, inputs: &str, outputs: &str, map_params: &str) -> String {
    format!(
        "::sce_rust_runtime::test::SystemPort {{\n            \
         id: \"{id}\".to_string(),\n            inputs: {inputs},\n            \
         outputs: {outputs},\n            map_params: {map_params},\n        }},"
    )
}

/// The list of the one message type `type_name`, which crosses as `crosses`
/// says, `value` or `octets`.
fn one_message(crosses: &str, type_name: &str) -> String {
    format!("vec![::sce_rust_runtime::test::PortMessage::{crosses}(\"{type_name}\")]")
}

/// The list of what a map hands over, each the call of a constructor of
/// `MapParam`.
fn handed_over(params: &[&str]) -> String {
    let lines: String = params
        .iter()
        .map(|param| format!("                ::sce_rust_runtime::test::MapParam::{param},\n"))
        .collect();
    format!("vec![\n{lines}            ]")
}

/// §11.6, docs/adr/0247, D6 and D12: a configuration says each of its system
/// ports, in document order, to what makes the system adapter: the message
/// types of the two lists of the port's type, by their names in the test log and
/// by whether they cross as octets, and what the port's map hands over, in the
/// map's order: a module parameter by its id, and a value the document fixes as
/// a run holds a module parameter's.
#[test]
fn a_configuration_says_its_system_ports_and_what_their_maps_hand_over() {
    let linked = common::profile_suite::linked_configuration();
    let text = file_at(&linked, "ping_link_configuration");
    let sut = system_port(
        "sut",
        &one_message("value", "pong"),
        &one_message("value", "ping"),
        &handed_over(&[
            "fixed(\"opens_the_link\", ::sce_rust_runtime::json::Value::Bool(true))",
            "module_parameter(\"device_address\", \"device_address\")",
            "fixed(\"mode\", ::sce_rust_runtime::json::Value::Text(\"chatty\".to_string()))",
        ]),
    );
    assert!(
        text.contains("pub fn system_ports() -> Vec<::sce_rust_runtime::test::SystemPort> {")
            && text.contains(&sut),
        "ping_link_configuration holds `{sut}`:\n{text}"
    );
    assert!(
        text.contains("vec![\"limit\".to_string()]"),
        "a module parameter a map alone names is none its components read: {text}"
    );

    let profile = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile");
    let none = "Vec::new()";
    let octets = file_at(
        &profile.join("octets_message/octets_message_configuration.scxml"),
        "octets_message_configuration",
    );
    let sut = system_port("sut", none, &one_message("octets", "octets_16"), none);
    let aux = system_port(
        "aux",
        &one_message("value", "octets_message_ack"),
        &one_message("octets", "octets_16"),
        none,
    );
    assert!(
        at(&octets, &sut) < at(&octets, &aux),
        "the ports are in document order"
    );
    let codec = file_at(
        &profile.join("unreadable_octets/unreadable_octets_listener_configuration.scxml"),
        "unreadable_octets_listener_configuration",
    );
    at(
        &codec,
        &system_port(
            "sut",
            &one_message("octets", "unreadable_octets_frame"),
            none,
            none,
        ),
    );

    let serving = unit("serving_configuration");
    let ports = &serving[at(&serving, "pub fn system_ports() -> ")..];
    assert!(
        ports.contains("SystemPort> {\n    Vec::new()\n}"),
        "a configuration with no system port lists none: {ports}"
    );
}

/// docs/adr/0247, D12: a value a document fixes is written, for each type a map
/// parameter may have, as the runtime holds a value of a module parameter of
/// that type.
#[test]
fn a_value_a_map_fixes_is_written_for_every_type() {
    let dir = tempfile::tempdir().expect("a directory");
    let assembly =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/assembly");
    let documents = [
        (
            "typed_port",
            r#"sce:kind="test-port-type" name="typed_port">
  <sce:import kind="event-schema" src="{assembly}/ping.scxml" as="Request"/>
  <sce:import kind="event-schema" src="{assembly}/pong.scxml" as="Reply"/>
  <sce:message type="Request" direction="out"/>
  <sce:message type="Reply" direction="in"/>
  <sce:map-parameter id="offset" type="int8"/>
  <sce:map-parameter id="widest" type="uint64"/>
  <sce:map-parameter id="label" type="string[8]"/>
  <sce:map-parameter id="key" type="bytes[2]"/>
"#,
        ),
        (
            "typed_configuration",
            r#"sce:kind="test-configuration" name="typed_configuration">
  <sce:import kind="test-component" src="{assembly}/ping_tester.scxml" as="Tester"/>
  <sce:import kind="test-component" src="{assembly}/ping_helper.scxml" as="Helper"/>
  <sce:import kind="test-port-type" src="typed_port.scxml" as="TypedPort"/>
  <sce:mtc type="Tester"/>
  <sce:ptc id="helper" type="Helper"/>
  <sce:system-port id="sut" type="TypedPort"/>
  <sce:map component="mtc" port="sut" system-port="sut">
    <sce:map-param name="offset" value="-5"/>
    <sce:map-param name="widest" value="18446744073709551615"/>
    <sce:map-param name="label" value="a &quot;b&quot;"/>
    <sce:map-param name="key" value="0aff"/>
  </sce:map>
  <sce:connect>
    <sce:endpoint component="mtc" port="control"/>
    <sce:endpoint component="helper" port="control"/>
  </sce:connect>
"#,
        ),
    ];
    for (name, body) in documents {
        let body = body.replace("{assembly}", &assembly.display().to_string());
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
             xmlns:sce=\"http://sce.dev/ext\" version=\"1.0\" {body}</scxml>\n"
        );
        std::fs::write(dir.path().join(format!("{name}.scxml")), text)
            .expect("the document is written");
    }
    let text = file_at(
        &dir.path().join("typed_configuration.scxml"),
        "typed_configuration",
    );
    let fixed = handed_over(&[
        "fixed(\"offset\", <i8 as ::sce_rust_runtime::saved_state::SavedValue>::to_saved(&-5))",
        "fixed(\"widest\", <u64 as ::sce_rust_runtime::saved_state::SavedValue>::to_saved(\
         &18446744073709551615))",
        "fixed(\"label\", ::sce_rust_runtime::json::Value::Text(\"a \\\"b\\\"\".to_string()))",
        "fixed(\"key\", ::sce_rust_runtime::saved_state::bytes_to_saved(b\"\\x0a\\xff\"))",
    ]);
    assert!(
        text.contains(&fixed),
        "typed_configuration holds `{fixed}`:\n{text}"
    );
}

/// §3.3, §12.4: a guard past the microseconds the runtime's clock counts to is
/// refused by name rather than wrapped.
#[test]
fn a_guard_past_the_runtimes_clock_is_refused() {
    let dir = tempfile::tempdir().expect("a directory");
    let suite = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="endless">
  <sce:import kind="test-case" src="{runtime}/answers_the_job.scxml" as="AnswersTheJob"/>
  <sce:module-parameter id="job" type="uint32" value="7"/>
  <sce:execute test-case="AnswersTheJob" guard="9300000000000s"/>
</scxml>
"#,
        runtime = runtime_dir().display()
    );
    let path = dir.path().join("endless.scxml");
    std::fs::write(&path, suite).expect("the suite is written");
    let Err(err) = generate(&path) else {
        panic!("a guard past the runtime's clock generated on Rust");
    };
    assert!(
        matches!(
            err.error.to_diagnostics()[0].code,
            DiagnosticCode::GenerateUnsupportedFeature
        ),
        "{err:?}"
    );
    let ForgeError::Generate(boxed) = err.error else {
        panic!("not a generation refusal");
    };
    let GenerateError::UnsupportedFeature { detail, .. } = *boxed else {
        panic!("not an unsupported feature");
    };
    assert!(detail.starts_with("test-suite 'endless': "), "{detail}");
    assert!(
        detail.contains("the guard of 'AnswersTheJob' is 9300000000000000000 microseconds"),
        "{detail}"
    );
}

/// §11.3, §11.9: a port type writes no file on Rust: the units of the
/// components and configurations that read it hold what they need of it.
#[test]
fn a_port_type_writes_no_file() {
    let files = generate(&runtime_dir().join("exchange_port.scxml"))
        .unwrap_or_else(|e| panic!("a port type generates on Rust: {e:?}"));
    assert!(files.is_empty(), "{files:?}");
}

/// The examples of the kinds generate on Rust, the suite's selection over the
/// example feature model.
#[test]
fn the_kind_examples_generate_their_tables() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("kind-examples");
    let suite = file_at(&examples.join("test-suite.scxml"), "test_suite");
    for needle in [
        parameter(
            "elapsed_limit",
            &integer("Uint32"),
            &written("integer", "500_u32"),
        ),
        execute(
            "test_case",
            "Some(10000000)",
            &selects(&enabled("session-unicast")),
        ),
    ] {
        assert!(
            suite.contains(&needle),
            "the example suite holds `{needle}`"
        );
    }
    let case = file_at(&examples.join("test-case.scxml"), "test_case");
    assert!(case.contains("configuration: super::test_configuration::configuration(),"));
    let configuration = file_at(
        &examples.join("test-configuration.scxml"),
        "test_configuration",
    );
    assert!(configuration.contains("vec![\"elapsed_limit\".to_string()]"));
}

/// docs/SCE_TTCN3_LANE.md §10.5: two records a configuration's system ports
/// take that the export would name alike, the stems of their files, are
/// refused by name, since one reader and one type of the test log would hold
/// both. The twin of the Kotlin and C++ tests of the same name, over the one
/// refusal of the shared rows (`test_tables::trace_records`).
#[test]
fn two_records_named_alike_are_refused_by_name() {
    let dir = tempfile::tempdir().expect("a directory");
    let record = |name: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{name}.event">
  <datamodel>
    <data id="n" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#
        )
    };
    for (folder, name) in [("a", "twin_a"), ("b", "twin_b")] {
        let folder = dir.path().join(folder);
        std::fs::create_dir(&folder).expect("a folder");
        std::fs::write(folder.join("twin.scxml"), record(name)).expect("the record is written");
    }
    let documents = [
        (
            "twins_port.scxml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="twins_port">
  <sce:import kind="event-schema" src="a/twin.scxml" as="TwinA"/>
  <sce:import kind="event-schema" src="b/twin.scxml" as="TwinB"/>
  <sce:message type="TwinA" direction="in"/>
  <sce:message type="TwinB" direction="in"/>
</scxml>
"#,
        ),
        (
            "twins_listener.scxml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="twins_listener"
       datamodel="sce-static" initial="waiting">
  <sce:import kind="test-port-type" src="twins_port.scxml" as="TwinsPort"/>
  <sce:test-port id="sut" type="TwinsPort"/>
  <state id="waiting">
    <transition sce:receive="sut" target="done">
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <final id="done"/>
</scxml>
"#,
        ),
        (
            "twins_configuration.scxml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-configuration" name="twins_configuration">
  <sce:import kind="test-component" src="twins_listener.scxml" as="TwinsListener"/>
  <sce:import kind="test-port-type" src="twins_port.scxml" as="TwinsPort"/>
  <sce:mtc type="TwinsListener"/>
  <sce:system-port id="sut" type="TwinsPort"/>
  <sce:map component="mtc" port="sut" system-port="sut"/>
</scxml>
"#,
        ),
    ];
    for (file, text) in documents {
        std::fs::write(dir.path().join(file), text).expect("the document is written");
    }
    let Err(err) = generate(&dir.path().join("twins_configuration.scxml")) else {
        panic!("two records named alike generated on Rust");
    };
    let ForgeError::Generate(boxed) = err.error else {
        panic!("not a generation refusal: {err:?}");
    };
    let GenerateError::UnsupportedFeature { detail, .. } = *boxed else {
        panic!("not an unsupported feature");
    };
    assert!(
        detail.starts_with("test-configuration 'twins_configuration': "),
        "{detail}"
    );
    assert!(
        detail.contains("two records its system ports take are named 'twin': "),
        "{detail}"
    );
}

/// docs/adr/0242, D7: a suite writes the rounds its test case allows an
/// instant.
#[test]
fn a_suite_writes_the_rounds_its_test_case_allows() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/limits/limits_suite.scxml");
    let code = generate(&path)
        .unwrap_or_else(|e| panic!("limits_suite generates: {e:?}"))
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n");
    for needle in ["max_rounds: Some(5),", "max_rounds: None,"] {
        assert!(code.contains(needle), "{needle:?} is not in {code}");
    }
}
