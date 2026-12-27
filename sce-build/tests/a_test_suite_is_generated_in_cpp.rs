// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a test generated in C++ (docs/SCE_TEST_PROFILE.md §11.6 to
//! §11.9, §12.2, §12.6 slice 5): a test configuration's header declares the
//! configuration the profile's runtime reads, the factory of its components'
//! machines and the module parameters they read; a test case's header its
//! entry of the runner, through its configuration's unit; a suite's header the
//! features of its feature model, its module parameters, each with its type and
//! its default in the canonical form of that type, and its test cases in run
//! order, each with its guard and its selection. A port type writes no file.
//!
//! What the generated tables do when they run is held by
//! `tests/integration/ATestSuiteRunsEndToEndTest.cpp`, which compiles them from
//! the same fixtures and runs the suite through `SCE::Test::runSuite`.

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

fn options() -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    }
}

fn generate(path: &Path) -> Result<Vec<(String, String)>, Located<ForgeError>> {
    sce_build::compile_forge_file(path, Language::Cpp, &[], &options()).map(|output| output.files)
}

/// The one header the runtime fixture `name` generates on C++, `<name>.h`.
fn header(name: &str) -> String {
    let files = generate(&runtime_dir().join(format!("{name}.scxml")))
        .unwrap_or_else(|e| panic!("{name} generates on C++: {e:?}"));
    let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(names, [format!("{name}.h").as_str()], "{name}");
    files[0].1.clone()
}

/// Where `needle` first stands in `haystack`, which holds it.
fn at(haystack: &str, needle: &str) -> usize {
    haystack
        .find(needle)
        .unwrap_or_else(|| panic!("the generated code holds `{needle}`:\n{haystack}"))
}

/// §11.6, §12.2: a configuration is the table the runtime reads, its
/// components' machines named by their documents, and the module parameters
/// those components read.
#[test]
fn a_configuration_is_its_table_its_machines_and_what_they_read() {
    let asking = header("asking_configuration");
    for needle in [
        "namespace SCE::Generated::AskingConfiguration {",
        "#include \"test/TestCaseRun.h\"",
        "#include \"param_asker_sm.h\"",
        "configuration.mtcType = \"param_asker\";",
        "configuration.portsOfType.emplace(\"param_asker\", ::std::vector<::std::string>{\"sut\"});",
        "configuration.timersOfType.emplace(\"param_asker\", ::std::vector<::std::string>{\"deadline\"});",
        "configuration.mappings.push_back({::SCE::Test::Endpoint{\"mtc\", \"sut\"}, \"sut\"});",
        "if (componentType == \"param_asker\") {",
        "return ::std::make_unique<::SCE::Generated::param_asker::param_askerComponent>();",
        "return nullptr;",
        "return {\"job\"};",
    ] {
        assert!(asking.contains(needle), "asking_configuration holds `{needle}`");
    }
    assert!(
        !asking.contains("exchange_port"),
        "a port type writes no unit, so none is included"
    );

    let serving = header("serving_configuration");
    for needle in [
        "#include \"coordinator_sm.h\"",
        "#include \"answerer_sm.h\"",
        "configuration.mtcType = \"coordinator\";",
        "configuration.ptcTypes.emplace(\"answerer\", \"answerer\");",
        "configuration.connections.push_back({::SCE::Test::Endpoint{\"mtc\", \"peer\"}, \
         ::SCE::Test::Endpoint{\"answerer\", \"peer\"}});",
        "return {};",
    ] {
        assert!(
            serving.contains(needle),
            "serving_configuration holds `{needle}`"
        );
    }
    assert!(
        at(&serving, "componentType == \"coordinator\"")
            < at(&serving, "componentType == \"answerer\""),
        "the MTC's type comes first"
    );

    let keeping = header("keeping_configuration");
    for needle in [
        "configuration.timersOfType.emplace(\"ptc_keeper\", ::std::vector<::std::string>{\"patience\", \
         \"linger\"});",
        "configuration.portsOfType.emplace(\"idler\", ::std::vector<::std::string>{\"peer\"});",
        "configuration.mappings.push_back({::SCE::Test::Endpoint{\"idler\", \"peer\"}, \"quiet\"});",
    ] {
        assert!(keeping.contains(needle), "keeping_configuration holds `{needle}`");
    }
    assert!(
        !keeping.contains("configuration.portsOfType.emplace(\"ptc_keeper\""),
        "a type that declares no port has no entry"
    );
}

/// The text of `haystack` from the first `from` to the first `to` after it.
fn between<'h>(haystack: &'h str, from: &str, to: &str) -> &'h str {
    let start = at(haystack, from);
    let end = start
        + haystack[start..]
            .find(to)
            .unwrap_or_else(|| panic!("`{to}` after `{from}`:\n{haystack}"));
    &haystack[start..end]
}

/// docs/SCE_TTCN3_LANE.md §10.2, §10.5: a configuration's header reads each
/// record its system ports take from its canonical form and writes it back,
/// over the one walk of the form, and its `input` reads an input of a system
/// port by the record its type's `in` list names, refusing any other by name.
/// A configuration with no system port refuses every input.
#[test]
fn a_configuration_reads_the_inputs_of_its_system_ports() {
    let asking = header("asking_configuration");
    for needle in [
        "#include \"test/Trace.h\"",
        "#include \"test/FromCanonical.h\"",
        "#include \"test/Canonical.h\"",
        "#include \"job_reply.h\"",
        "inline ::SCE::Generated::JobReply::JobReplyPayload readJobReply(const ::SCE::Saved::JsonValue \
         &value) {",
        "inline ::SCE::Saved::JsonValue canonicalJobReply(const \
         ::SCE::Generated::JobReply::JobReplyPayload &value) {",
        "const ::SCE::Test::FromCanonical::CanonicalRecord record_0 = \
         ::SCE::Test::FromCanonical::record(value, {\"job\", \"code\"}, \"job_reply\");",
        "::SCE::Test::FromCanonical::integer<decltype(::SCE::Generated::JobReply::JobReplyPayload::job)>(\
         ::SCE::Test::FromCanonical::field(record_0, \"job\", \"job_reply.job\"), \"job_reply.job\")",
        "if (systemPort == \"sut\" && typeName == \"job_reply\") {",
        "return ::SCE::Test::Message{::SCE::Generated::JobReply::EVENT_NAME, \
         ::SCE::Test::messageValue(readJobReply(value), \"job_reply\", &canonicalJobReply)};",
        "throw ::SCE::Test::TraceRefusal::notAnInput(systemPort, typeName, {\"sut\"});",
    ] {
        assert!(asking.contains(needle), "`{needle}` in\n{asking}");
    }
    assert_eq!(
        asking.matches("readJobReply(const").count(),
        1,
        "a record is read by one function"
    );
    assert!(
        !asking.contains("job_request.h"),
        "a record the system port only sends is read by no one: {asking}"
    );
    assert!(
        !asking.contains("&record_"),
        "a record's object is bound as a view by value, never as a reference a call returned: \
         {asking}"
    );

    let keeping = header("keeping_configuration");
    assert!(
        keeping.contains("if (systemPort == \"quiet\" && typeName == \"job_reply\") {"),
        "{keeping}"
    );

    let serving = header("serving_configuration");
    assert!(
        serving.contains(
            "inline ::SCE::Test::Message input(const ::std::string &systemPort, const ::std::string \
             &typeName,\n                                  const ::SCE::Saved::JsonValue &) {\n    \
             throw ::SCE::Test::TraceRefusal::notAnInput(systemPort, typeName, {});\n}"
        ),
        "a configuration with no system port refuses every input: {serving}"
    );
    assert!(!serving.contains("readJob"), "{serving}");
    assert!(!serving.contains("FromCanonical.h"), "{serving}");
}

/// docs/SCE_TTCN3_LANE.md §10.3: the configuration whose system port takes a
/// record of every form C++ holds generates a reader and a writer of each,
/// which `tests/integration/ARecordReadsBackTheFormItWritesTest.cpp` compiles
/// and round-trips; the one whose record holds a union reads and writes the
/// union a case at a time. A record and a union that hold a text, a byte string
/// or a list are named in the heap's storage (docs/adr/0086, section 16.12).
#[test]
fn a_configuration_reads_a_record_of_every_form_it_holds() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/trace_forms/unionless_forms_configuration.scxml");
    let files =
        generate(&path).unwrap_or_else(|e| panic!("the configuration generates on C++: {e:?}"));
    assert_eq!(files[0].0, "unionless_forms_configuration.h");
    let forms = &files[0].1;
    for (record, function) in [
        ("order_taken", "OrderTaken"),
        ("job_status", "JobStatus"),
        ("form_extras", "FormExtras"),
    ] {
        for needle in [
            format!("#include \"{record}.h\""),
            format!("read{function}(const ::SCE::Saved::JsonValue &value) {{"),
            format!("::SCE::Saved::JsonValue canonical{function}(const "),
            format!("if (systemPort == \"sut\" && typeName == \"{record}\") {{"),
        ] {
            assert!(forms.contains(&needle), "`{needle}` in\n{forms}");
        }
    }
    for needle in [
        "::SCE::Test::FromCanonical::openEnumerated<::SCE::Generated::ShapeKindOpen::ShapeKindOpen>(",
        "&::SCE::Generated::ShapeKindOpen::from_underlying, \"form_extras.shape\")",
        "::SCE::Test::FromCanonical::enumerated<::SCE::Generated::PaintColor::PaintColor>(",
        "{\"green\", ::SCE::Generated::PaintColor::PaintColor::Green}",
        "::SCE::Test::FromCanonical::nullable(item_0)",
        "::SCE::Test::FromCanonical::optionalField(record_0, \"note\")",
        "::SCE::Test::FromCanonical::bytes<decltype(::SCE::Generated::OrderTaken::OrderTakenPayload<\
         ::SCE::Forge::Heap>::voucher_code)>(",
        "::SCE::Test::FromCanonical::elements(::SCE::Test::FromCanonical::field(record_0, \"flags\", \
         \"form_extras.flags\"), 1u, 2u, \"form_extras.flags\")",
        "decltype(::SCE::Generated::FormExtras::FormExtrasPayload<::SCE::Forge::Heap>::grid)\
         ::value_type::value_type",
        "return ::std::nullopt;",
    ] {
        assert!(forms.contains(needle), "`{needle}` in\n{forms}");
    }
    let readers = between(forms, "readOrderTaken(", "input(const");
    assert!(
        !readers.contains("union"),
        "no record a C++ configuration reads holds a union:\n{readers}"
    );

    // docs/adr/0092: the configuration whose record holds a union reads and
    // writes it too, by the runtime's `unionCase`, a case at a time, each
    // case's record read into the `value` the alternative of its case holds.
    let union = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/trace_forms/forms_configuration.scxml");
    let files = generate(&union)
        .unwrap_or_else(|e| panic!("the configuration with a union generates on C++: {e:?}"));
    let with_union = &files[0].1;
    let payment = "::SCE::Generated::OrderPayment::OrderPayment<::SCE::Forge::Heap>";
    for needle in [
        format!(
            "[&]() -> {payment} {{ const ::SCE::Test::FromCanonical::CanonicalCase union_0 = \
             ::SCE::Test::FromCanonical::unionCase(::SCE::Test::FromCanonical::field(record_0, \
             \"payment\", \"order_placed.payment\"), {{\"card\", \"cash\", \"voucher\"}}, \
             \"order_placed.payment\"); if (union_0.variant() == \"card\") {{ const \
             ::SCE::Saved::JsonValue &case_0 = union_0.value(); return {payment}{{{payment}::Card{{"
        ),
        "decltype(decltype(::SCE::Generated::OrderPlaced::OrderPlacedPayload<::SCE::Forge::Heap>\
         ::payment)::Card::value)"
            .to_string(),
        format!(
            "if (union_0.variant() == \"cash\") {{ \
             ::SCE::Test::FromCanonical::noRecord(union_0.value(), \
             \"order_placed.payment.cash\"); return {payment}{{{payment}::Cash{{}}}}; }} "
        ),
        "::std::abort(); }()".to_string(),
        format!(
            "struct CanonicalCases0 {{ ::SCE::Saved::JsonValue operator()(const {payment}::Card \
             &case_0) const {{ return ::SCE::Test::Canonical::unionCase(\"card\", "
        ),
    ] {
        assert!(with_union.contains(&needle), "`{needle}` in\n{with_union}");
    }
}

/// §11.7: a test case is its name and its configuration's tables, reached
/// through the configuration's unit.
#[test]
fn a_test_case_names_its_configurations_tables() {
    let case = header("answers_the_job");
    for needle in [
        "namespace SCE::Generated::AnswersTheJob {",
        "#include \"test/Suite.h\"",
        "#include \"asking_configuration.h\"",
        "inline constexpr const char *NAME = \"answers_the_job\";",
        "::SCE::Generated::AskingConfiguration::configuration()",
        "&::SCE::Generated::AskingConfiguration::machine",
        "::SCE::Generated::AskingConfiguration::moduleParameters()",
        "&::SCE::Generated::AskingConfiguration::input};",
    ] {
        assert!(case.contains(needle), "answers_the_job holds `{needle}`");
    }
}

/// The entry of the feature `name` in a suite's table, which requires
/// `requires`, the elements of a list.
fn feature(name: &str, requires: &str) -> String {
    format!(
        "suite.features.push_back(::SCE::Test::Feature{{\"{name}\", \
         ::std::vector<::std::string>{{{requires}}}}});"
    )
}

/// The entry of the module parameter `id` in a suite's table: its type
/// `parameter_type`, of the runtime's `ParameterType`, and its default, the
/// expression of an optional.
fn parameter(id: &str, parameter_type: &str, default: &str) -> String {
    format!(
        "suite.moduleParameters.push_back(::SCE::Test::ModuleParameter{{\"{id}\", \
         ::SCE::Test::ParameterType::{parameter_type}, {default}}});"
    )
}

/// A default written by the writer `form` of the canonical form of a value.
fn written(form: &str, value: &str) -> String {
    format!("::SCE::Test::Canonical::{form}({value})")
}

/// docs/SCE_TTCN3_LANE.md §4: a suite's header declares the runner program's
/// `main`, which hands the runner the suite, whose table says all a value given
/// on the command line is judged by, so the header writes no reader of one.
#[test]
fn a_suite_declares_its_runner_program() {
    let suite = header("runtime_suite");
    for needle in [
        "#include \"test/Runner.h\"",
        "inline int main(int argc, char **argv) {",
        "return ::SCE::Test::Runner::main(suite(), argc, argv);",
    ] {
        assert!(suite.contains(needle), "`{needle}` in\n{suite}");
    }
    assert!(!suite.contains(" moduleParameter("), "{suite}");
}

/// §11.8, §12.4, P11: a suite holds the features of its feature model, each
/// with what it requires, its module parameters with their types and defaults,
/// and its test cases in run order, each with its guard and its selection over
/// the features; the feature model writes no unit, so none is included.
#[test]
fn a_suite_holds_its_cases_in_order_with_guards_and_selections() {
    let suite = header("runtime_suite");
    for needle in [
        "namespace SCE::Generated::RuntimeSuite {".to_string(),
        "#include \"test/Canonical.h\"".to_string(),
        "#include \"test/Suite.h\"".to_string(),
        "suite.name = \"runtime_suite\";".to_string(),
        feature("ptcs", ""),
        feature("removal", "\"ptcs\""),
        feature("guard", ""),
        parameter("job", "Integer::Uint32", &written("integer", "uint32_t{7}")),
    ] {
        assert!(
            suite.contains(&needle),
            "runtime_suite holds `{needle}`:\n{suite}"
        );
    }
    assert!(!suite.contains("runtime_features"), "{suite}");
    let executes = [
        "::SCE::Test::Execute{::SCE::Generated::AnswersTheJob::testCase(), \
         ::SCE::Test::Duration{10000000}, nullptr}",
        "::SCE::Test::Execute{::SCE::Generated::ServesAPtc::testCase(), ::std::nullopt, \
         [](const ::SCE::Test::Features &world) { return ::SCE::Test::enabled(world, \
         \"ptcs\"); }}",
        "::SCE::Test::Execute{::SCE::Generated::KeepsAPtc::testCase(), ::std::nullopt, \
         [](const ::SCE::Test::Features &world) { return (::SCE::Test::enabled(world, \
         \"ptcs\") && ::SCE::Test::enabled(world, \"removal\")); }}",
        "::SCE::Test::Execute{::SCE::Generated::AnswersBeforeTheGuard::testCase(), \
         ::SCE::Test::Duration{100}, [](const ::SCE::Test::Features &world) { return \
         (::SCE::Test::enabled(world, \"guard\") || ::SCE::Test::enabled(world, \
         \"removal\")); }}",
    ];
    let mut last = 0;
    for execute in executes {
        let found = at(&suite, execute);
        assert!(found > last, "the test cases are in run order: `{execute}`");
        last = found;
    }
    for include in [
        "answers_the_job.h",
        "serves_a_ptc.h",
        "keeps_a_ptc.h",
        "answers_before_the_guard.h",
    ] {
        assert!(
            suite.contains(&format!("#include \"{include}\"")),
            "{include}"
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
    let files = generate(&path).unwrap_or_else(|e| panic!("the suite generates on C++: {e:?}"));
    let text = &files[0].1;
    for needle in [
        parameter("job", "Integer::Uint32", &written("integer", "uint32_t{7}")),
        parameter("armed", "Bool{}", &written("boolean", "true")),
        parameter("offset", "Integer::Int8", &written("integer", "int8_t{-5}")),
        parameter(
            "widest",
            "Integer::Uint64",
            &written("integer", "uint64_t{18446744073709551615ULL}"),
        ),
        parameter("label", "Text{8u}", &written("text", "\"nightly\"")),
        parameter(
            "key",
            "Bytes{2u}",
            &written("bytes", "::std::vector<::std::uint8_t>{0x0a, 0xff}"),
        ),
        parameter(
            "color",
            "Enum{\"paint_color\", ::std::vector<::std::string>{\"red\", \"green\", \"blue\"}}",
            &written("enumerated", "\"green\""),
        ),
        "::SCE::Test::Execute{::SCE::Generated::AnswersTheJob::testCase(), ::std::nullopt, \
         nullptr}"
            .to_string(),
    ] {
        assert!(
            text.contains(&needle),
            "typed_defaults holds `{needle}`:\n{text}"
        );
    }
    assert!(
        !text.contains("paint_color.h"),
        "an enum is known by its names, so its unit is not included"
    );
}

/// §11.8, docs/adr/0247, D12: a module parameter with no default has none in the
/// suite's table, which says what a value given for it is judged by as it says it
/// of any other.
#[test]
fn a_module_parameter_with_no_default_has_none_in_the_table() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = common::profile_suite::write_suite_without_defaults(dir.path(), &runtime_dir());
    let files = generate(&path).unwrap_or_else(|e| panic!("the suite generates on C++: {e:?}"));
    let text = &files[0].1;
    for needle in [
        parameter("job", "Integer::Uint32", "::std::nullopt"),
        parameter("run_label", "Text{8u}", &written("text", "\"nightly\"")),
        parameter("key", "Bytes{2u}", "::std::nullopt"),
    ] {
        assert!(
            text.contains(&needle),
            "no_defaults holds `{needle}`:\n{text}"
        );
    }
}

/// §11.8: a suite that imports no feature model, declares no module parameter and
/// runs no test case holds the empty tables a suite begins with.
#[test]
fn an_empty_suite_has_empty_tables() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("empty_suite.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="empty_suite">
</scxml>
"#,
    )
    .expect("the suite is written");
    let files = generate(&path).unwrap_or_else(|e| panic!("the suite generates on C++: {e:?}"));
    let text = &files[0].1;
    assert!(text.contains("suite.name = \"empty_suite\";"), "{text}");
    assert!(!text.contains("push_back"), "{text}");
}

/// §11.6, docs/adr/0247, D12: the tables of a configuration hold no value a map
/// hands the system adapter yet, so a configuration whose map hands it one is
/// refused by the parameter's name rather than written without it.
#[test]
fn a_map_that_hands_the_adapter_a_value_is_refused_by_name() {
    let configuration = common::profile_suite::linked_configuration();
    common::profile_suite::assert_map_parameters_are_not_generated(
        generate(&configuration),
        Language::Cpp,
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
        panic!("a guard past the runtime's clock generated on C++");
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

/// §11.3, §11.9: a port type writes no file on C++: the units of the
/// components and configurations that read it hold what they need of it.
#[test]
fn a_port_type_writes_no_file() {
    let files = generate(&runtime_dir().join("exchange_port.scxml"))
        .unwrap_or_else(|e| panic!("a port type generates on C++: {e:?}"));
    assert!(files.is_empty(), "{files:?}");
}

/// The examples of the kinds generate on C++, the suite's selection over the
/// example feature model.
#[test]
fn the_kind_examples_generate_their_tables() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("kind-examples");
    let suite = generate(&examples.join("test-suite.scxml"))
        .unwrap_or_else(|e| panic!("the example suite generates on C++: {e:?}"));
    assert_eq!(suite[0].0, "test_suite.h");
    for needle in [
        parameter(
            "elapsed_limit",
            "Integer::Uint32",
            &written("integer", "uint32_t{500}"),
        ),
        "::SCE::Test::Execute{::SCE::Generated::TestCase::testCase(), \
         ::SCE::Test::Duration{10000000}, [](const ::SCE::Test::Features &world) { return \
         ::SCE::Test::enabled(world, \"session-unicast\"); }}"
            .to_string(),
    ] {
        assert!(
            suite[0].1.contains(&needle),
            "the example suite holds `{needle}`"
        );
    }
    let case = generate(&examples.join("test-case.scxml"))
        .unwrap_or_else(|e| panic!("the example case generates on C++: {e:?}"));
    assert!(case[0]
        .1
        .contains("::SCE::Generated::TestConfiguration::configuration()"));
    let configuration = generate(&examples.join("test-configuration.scxml"))
        .unwrap_or_else(|e| panic!("the example configuration generates on C++: {e:?}"));
    assert!(configuration[0].1.contains("return {\"elapsed_limit\"};"));
}

/// docs/SCE_TTCN3_LANE.md §10.5: two records a configuration's system ports
/// take that the export would name alike, the stems of their files, are
/// refused by name, since one reader and one type of the test log would hold
/// both. The twin of the Kotlin and Rust tests of the same name, over the one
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
        panic!("two records named alike generated on C++");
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
