// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document declares its parameters and an import passes their arguments
//! (docs/adr/0166, D1 to D3 and D6, step 2 of its order of work): the
//! grammar reads `$E` where a type is written and `[$N]` where a bound is,
//! the reader reads the three declarations and the three arguments, and the
//! rules a reader decides alone are refused by their codes.
//!
//! The declarations are judged on inline documents through the library's
//! parse; an import's arguments are judged where every reader of an imported
//! document reads it (`import_source::imported`); the command line's flags are
//! judged through `sce-codegen`.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::import_source::{imported, ImportFailure};
use sce_build::forge::model::{AlgorithmValueType, ForgeDocument, ForgeImport, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::type_param::TypeClass;
use sce_build::forge::value_type::ValueType;
use sce_build::DocumentLabel;
use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// An event schema `entry` whose root holds `declarations` and whose
/// datamodel holds `fields`.
fn schema(declarations: &str, fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="entry" sce:event-name="probe.entry">
{declarations}
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
    )
}

/// The generic record of the observed-remove set (docs/adr/0166, D1), with
/// a text field bounded by a bound parameter.
fn generic_entry() -> String {
    schema(
        r#"  <sce:type-param name="E" of="key entry"/>
  <sce:bound-param name="N" min="2"/>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>
    <data id="label" sce:type="string[$N]" sce:direction="in"/>
    <data id="counter" sce:type="uint32" sce:direction="in"/>"#,
    )
}

/// An algorithm generic in the type of what it compares and in the order it
/// compares by, an algorithm parameter.
fn generic_algorithm(algorithm_param: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="first_of">
  <sce:type-param name="T" of="key"/>
{algorithm_param}
  <sce:signature>
    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="before(a, b)"/>
  </sce:body>
</scxml>
"#
    )
}

const BEFORE: &str = r#"  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:param name="y" type="$T"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#;

fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the generic parses: {e:?}"))
        .expect("a forge document")
}

/// The wire code of a refusal, and the line it is placed on.
fn code_of(err: &Located<ForgeError>) -> (DiagnosticCode, Option<u32>) {
    (err.error.to_diagnostics()[0].code, err.location.line)
}

fn refused(text: &str) -> (DiagnosticCode, Option<u32>) {
    let err = parse_forge_with_imports(text, LABEL).expect_err("the document is refused");
    code_of(&err)
}

#[test]
fn a_generic_schema_reads_its_parameters_and_a_parameter_where_a_type_or_a_bound_is_written() {
    let parsed = parse(&generic_entry());
    assert_eq!(parsed.parameters.types.len(), 1);
    assert_eq!(parsed.parameters.types[0].name, "E");
    assert_eq!(
        parsed.parameters.types[0].classes,
        [TypeClass::Key, TypeClass::Entry]
    );
    assert_eq!(parsed.parameters.bounds.len(), 1);
    assert_eq!(parsed.parameters.bounds[0].name, "N");
    assert_eq!(parsed.parameters.bounds[0].min, 2);
    let ForgeDocument::EventSchema(model) = &parsed.document else {
        panic!("an event schema, got {:?}", parsed.document.kind());
    };
    let element = model
        .fields
        .iter()
        .find(|field| field.id == "element")
        .expect("the field");
    assert_eq!(
        element.sce_type,
        ValueType::Param {
            name: "E".to_string()
        }
    );
    let label = model
        .fields
        .iter()
        .find(|field| field.id == "label")
        .expect("the field");
    assert_eq!(label.sce_type.to_string(), "string[$N]");
    assert_eq!(label.sce_type.bound_params(), vec!["N"]);
    // A bound parameter with no `min` ranges from 1.
    let parsed = parse(&schema(
        r#"  <sce:bound-param name="N"/>"#,
        r#"    <data id="label" sce:type="string[$N]" sce:direction="in"/>"#,
    ));
    assert_eq!(parsed.parameters.bounds[0].min, 1);
    // A document that declares none is read as it always was.
    let parsed = parse(&schema(
        "",
        r#"    <data id="counter" sce:type="uint32" sce:direction="in"/>"#,
    ));
    assert!(parsed.parameters.is_empty());
}

#[test]
fn an_algorithm_declares_an_algorithm_parameter_its_body_calls_by_name() {
    let parsed = parse(&generic_algorithm(BEFORE));
    assert_eq!(parsed.parameters.algorithms.len(), 1);
    let before = &parsed.parameters.algorithms[0];
    assert_eq!(before.name, "before");
    assert_eq!(before.signature.params.len(), 2);
    assert!(!before.signature.may_fail);
    let ForgeDocument::Algorithm(model) = &parsed.document else {
        panic!("an algorithm, got {:?}", parsed.document.kind());
    };
    assert_eq!(
        model.signature.params[0].sce_type,
        AlgorithmValueType::Param {
            name: "T".to_string()
        }
    );
}

#[test]
fn a_kind_that_takes_no_parameter_refuses_a_declaration() {
    // An enum is no kind of D1's four.
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="level">
  <sce:type-param name="E"/>
  <datamodel>
    <data id="low" expr="0"/>
  </datamodel>
</scxml>
"#;
    let got = refused(text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamKindNotParametric, Some(4))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
    // An event schema takes a type parameter, and an algorithm parameter is
    // an algorithm's alone.
    let text = schema(
        r#"  <sce:type-param name="E"/>
  <sce:algorithm-param name="before">
    <sce:signature>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
    );
    let got = refused(&text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamKindNotParametric, Some(5))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
}

#[test]
fn a_statechart_refuses_a_declaration_and_a_use() {
    let dir = tempdir().expect("tempdir");
    let declares = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="generic_probe">
  <sce:type-param name="E"/>
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle"/>
</scxml>
"#;
    let uses = declares
        .replace("  <sce:type-param name=\"E\"/>\n", "")
        .replace(r#"sce:type="uint32""#, r#"sce:type="$E""#);
    for (name, text, code) in [
        (
            "declares.scxml",
            declares.to_string(),
            "type-param/kind-not-parametric",
        ),
        ("uses.scxml", uses, "type-param/unknown-parameter"),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write the probe");
        let out = Command::new(sce_codegen_bin())
            .arg("--workspace-root")
            .arg(repo_root())
            .arg("--error-format=json")
            .args(["check", "-l", "rust"])
            .arg(dir.path().join(name))
            .output()
            .expect("invoke sce-codegen");
        let said = String::from_utf8_lossy(&out.stderr).into_owned()
            + &String::from_utf8_lossy(&out.stdout);
        assert!(!out.status.success(), "{name} is refused: {said}");
        assert!(said.contains(code), "{name} is refused as {code}: {said}");
    }
}

#[test]
fn a_use_names_a_declared_parameter_of_its_sort() {
    // A type no parameter declares.
    let text = schema(
        r#"  <sce:type-param name="E"/>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>
    <data id="other" sce:type="list&lt;$F&gt;[4]" sce:direction="in"/>"#,
    );
    let got = refused(&text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamUnknownParameter, Some(7))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
    // A type parameter where a bound is written.
    let text = schema(
        r#"  <sce:type-param name="N"/>"#,
        r#"    <data id="label" sce:type="string[$N]" sce:direction="in"/>"#,
    );
    let got = refused(&text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamUnknownParameter, Some(6))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
    // A document that declares none names none.
    let text = schema(
        "",
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
    );
    let got = refused(&text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamUnknownParameter, Some(6))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
}

#[test]
fn a_parameter_nothing_names_is_refused() {
    let text = schema(
        r#"  <sce:type-param name="E"/>
  <sce:bound-param name="N"/>"#,
        r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
    );
    let got = refused(&text);
    assert!(
        matches!(got, (DiagnosticCode::TypeParamParameterUnused, Some(5))),
        "{}: {:?}",
        got.0.as_str(),
        got.1
    );
    // An algorithm parameter the body never calls.
    let text = generic_algorithm(BEFORE).replace("before(a, b)", "a === b");
    let got = refused(&text).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamParameterUnused),
        "{}",
        got.as_str()
    );
}

#[test]
fn an_algorithm_parameter_carries_no_contract() {
    let with_contract = BEFORE.replace(
        "    </sce:signature>\n",
        "    </sce:signature>\n    <sce:require cond=\"true\"/>\n",
    );
    let got = refused(&generic_algorithm(&with_contract)).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamAlgorithmParamContract),
        "{}",
        got.as_str()
    );
}

/// An event schema `holder` that holds the generic `entry` as a record,
/// imported with `arguments`, read beside it from `dir`; then the import
/// read as every reader of an imported document reads it.
fn import_with(dir: &Path, arguments: &str) -> Result<Option<ParsedForge>, Located<ForgeError>> {
    std::fs::write(dir.join("entry.scxml"), generic_entry()).expect("write the generic");
    let holder = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
{arguments}
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Entry" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    );
    let parsed = parse(&holder);
    read_import(dir, &parsed.imports[0])
}

/// The document `import` names, read from `dir` and parsed as every reader of
/// an imported document reads it ([`imported`]): its parse, or the refusal of
/// the document or of the arguments the import passes. The document is there.
fn read_import(
    dir: &Path,
    import: &ForgeImport,
) -> Result<Option<ParsedForge>, Located<ForgeError>> {
    match imported(dir, import) {
        Ok(imported) => Ok(imported.parsed),
        Err(ImportFailure::Refused(refusal)) => Err(refusal),
        Err(ImportFailure::Unread(error)) => panic!("the document reads: {error}"),
    }
}

#[test]
fn an_import_passes_each_parameter_exactly_one_argument() {
    let dir = tempdir().expect("tempdir");
    // The arguments are read on the import, in the importer's names.
    let holder = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="string[tag_text=32]"/>
    <sce:bound-arg name="N" bound="tags_max=256"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Entry" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    );
    let arguments = &holder.imports[0].arguments;
    assert_eq!(arguments.types[0].name, "E");
    assert_eq!(arguments.types[0].ty.to_string(), "string[tag_text=32]");
    assert_eq!(arguments.bounds[0].name, "N");
    assert_eq!(arguments.bounds[0].bound.max, 256);
    // A parameter left without its argument.
    let missing = import_with(dir.path(), r#"    <sce:type-arg name="E" type="uint64"/>"#)
        .expect_err("the import is refused");
    let got = code_of(&missing).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamArgumentMissing),
        "{}",
        got.as_str()
    );
    // An argument no parameter takes.
    let unknown = import_with(
        dir.path(),
        r#"    <sce:type-arg name="E" type="uint64"/>
    <sce:bound-arg name="N" bound="8"/>
    <sce:type-arg name="F" type="uint64"/>"#,
    )
    .expect_err("the import is refused");
    let got = code_of(&unknown).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamArgumentUnknown),
        "{}",
        got.as_str()
    );
    // An argument of another sort than its parameter.
    let sort = import_with(
        dir.path(),
        r#"    <sce:type-arg name="E" type="uint64"/>
    <sce:type-arg name="N" type="uint64"/>"#,
    )
    .expect_err("the import is refused");
    let got = code_of(&sort).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamArgumentUnknown),
        "{}",
        got.as_str()
    );
    // An argument to a document that declares none.
    std::fs::write(
        dir.path().join("plain.scxml"),
        schema(
            "",
            r#"    <data id="counter" sce:type="uint32" sce:direction="in"/>"#,
        ),
    )
    .expect("write the plain schema");
    let plain = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="plain.scxml" as="Plain">
    <sce:type-arg name="E" type="uint64"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Plain" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    );
    let refused = read_import(dir.path(), &plain.imports[0]).expect_err("the import is refused");
    let got = code_of(&refused).0;
    assert!(
        matches!(got, DiagnosticCode::TypeParamArgumentUnknown),
        "{}",
        got.as_str()
    );
}

/// `sce-codegen --error-format=json <args…> entry.scxml` beside the generic:
/// whether it exited 0, and what it said.
fn codegen(args: &[&str]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("entry.scxml"), generic_entry()).expect("write the generic");
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(dir.path().join("entry.scxml"))
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

#[test]
fn the_command_line_binds_the_root_document_alone() {
    // A parameter the flags leave without an argument: the generic makes no
    // instance, and generates nothing of its own (docs/adr/0166, D6).
    let (ok, said) = codegen(&["generate", "-l", "rust", "--type-arg", "E=uint64"]);
    assert!(!ok, "{said}");
    assert!(said.contains("type-param/uninstantiated"), "{said}");
    // It is placed on the declaration of the parameter it names, the line
    // that writes the record's `actual` (SCE_ERROR_CONTRACT.md §2.2).
    let declared = generic_entry()
        .lines()
        .position(|line| line.contains(r#"<sce:bound-param name="N""#))
        .map(|at| at as u64 + 1);
    let placed: Vec<Option<u64>> = said
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .filter(|record| record["code"] == "type-param/uninstantiated")
        .map(|record| record["location"]["line"].as_u64())
        .collect();
    assert_eq!(placed, [declared], "{said}");
    // A flag that names no parameter of the document.
    let (ok, said) = codegen(&[
        "generate",
        "-l",
        "rust",
        "--type-arg",
        "E=uint64",
        "--bound-arg",
        "N=8",
        "--type-arg",
        "F=uint8",
    ]);
    assert!(!ok, "{said}");
    assert!(said.contains("type-param/argument-unknown"), "{said}");
    // In a set, the flags name no one document's parameter.
    let (ok, said) = codegen(&[
        "generate",
        "--with-imports",
        "-l",
        "rust",
        "--type-arg",
        "E=uint64",
    ]);
    assert!(!ok, "{said}");
    assert!(said.contains("type-param/argument-flag-in-a-set"), "{said}");
}

/// The documents of `sce-build/tests/fixtures/type_param/`: a generic of each
/// parametric sort the grammar declares, and an importer of each that passes
/// every sort of argument. They are the documents of the checkout that write
/// each declaration and each argument, so a reader that stopped taking one is
/// seen here as well as by the grammar's own sweep.
#[test]
fn the_fixtures_declare_every_parameter_and_pass_every_argument() {
    let dir = repo_root().join("sce-build/tests/fixtures/type_param");
    let read = |name: &str| {
        std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
    };
    let entry = parse(&read("generic_entry.scxml"));
    assert_eq!(entry.parameters.types[0].name, "E");
    assert_eq!(
        entry.parameters.types[0].classes,
        [TypeClass::Key, TypeClass::Entry]
    );
    assert_eq!(entry.parameters.bounds[0].name, "N");
    assert_eq!(entry.parameters.bounds[0].min, 2);
    let first_of = parse(&read("first_of.scxml"));
    assert_eq!(first_of.parameters.types[0].name, "T");
    assert_eq!(first_of.parameters.algorithms[0].name, "before");

    let holder = parse(&read("entry_holder.scxml"));
    let arguments = &holder.imports[0].arguments;
    assert_eq!(arguments.types[0].name, "E");
    assert_eq!(arguments.types[0].ty.to_string(), "string[tag_text=32]");
    assert_eq!(arguments.bounds[0].name, "N");
    assert_eq!(arguments.bounds[0].bound.max, 256);
    let ordered = parse(&read("ordered_first.scxml"));
    let generic = ordered
        .imports
        .iter()
        .find(|import| import.alias == "first_of")
        .expect("the import of the generic");
    assert_eq!(generic.arguments.types[0].name, "T");
    assert_eq!(generic.arguments.algorithms[0].name, "before");
    assert_eq!(generic.arguments.algorithms[0].alias, "less_than");

    // Every argument given, each import of a generic is read as the instance
    // its arguments make (D5): a document that declares no parameter, each
    // parameter written as its argument, a named limit as its number in this
    // build (D8), and an algorithm argument imported under the name of the
    // parameter it is given to, which the body calls.
    let instance = |importer: &ParsedForge, alias: &str| {
        let import = importer
            .imports
            .iter()
            .find(|import| import.alias == alias)
            .expect("the import of the generic");
        let parsed = read_import(&dir, import)
            .unwrap_or_else(|refused| panic!("{alias}: the instance is read: {refused:?}"))
            .expect("an instance is a forge document");
        assert!(
            parsed.parameters.is_empty(),
            "{alias}: an instance declares no parameter"
        );
        parsed
    };
    let entry = instance(&holder, "Entry");
    let ForgeDocument::EventSchema(model) = &entry.document else {
        panic!("an event schema, got {:?}", entry.document.kind());
    };
    let field = |id: &str| {
        model
            .fields
            .iter()
            .find(|field| field.id == id)
            .unwrap_or_else(|| panic!("the field {id}"))
            .sce_type
            .to_string()
    };
    assert_eq!(field("element"), "string[32]");
    assert_eq!(field("label"), "string[256]");
    assert_eq!(field("counter"), "uint32");
    let first = instance(&ordered, "first_of");
    let ForgeDocument::Algorithm(model) = &first.document else {
        panic!("an algorithm, got {:?}", first.document.kind());
    };
    for param in &model.signature.params {
        assert_eq!(param.sce_type.to_string(), "uint32", "{}", param.name);
    }
    let before = first
        .imports
        .iter()
        .find(|import| import.alias == "before")
        .expect("the algorithm argument, imported under its parameter's name");
    assert!(before.src.ends_with("less_than.scxml"), "{}", before.src);
}
