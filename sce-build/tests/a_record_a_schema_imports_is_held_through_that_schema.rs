// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A type is resolved in the scope of the document that declares it
//! (docs/adr/0086, section 1.8, amended 2026-12-03). A record an imported event
//! schema holds, at any depth, is known through that schema's own imports: the
//! statechart that imports the schema holds a value of it, carries it whole and
//! relays it, and imports the record's document only to write its name. A
//! record or an enum the statechart names in its own text is refused without its
//! import, as before. Enums and records follow one rule (docs/adr/0054).

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};
use tempfile::{tempdir, TempDir};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The level of a grade.
const LEVEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="probe_level" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A record of terms: a number and a list, so a record that holds it holds a
/// list at depth 2.
const TERMS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_terms" sce:event-name="terms.held">
  <datamodel>
    <data id="seats" sce:type="uint32" sce:direction="in"/>
    <data id="features" sce:type="list&lt;string[8]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record of entries: a number and a text.
const KEY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_key" sce:event-name="key.held">
  <datamodel>
    <data id="pool" sce:type="uint32" sce:direction="in"/>
    <data id="owner" sce:type="string" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A request that holds two records whose documents it imports itself.
const CREATE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_create" sce:event-name="policy.create">
  <sce:import src="probe_terms.scxml" kind="event-schema" as="Terms"/>
  <sce:import src="probe_key.scxml" kind="event-schema" as="Key"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="terms" sce:type="record:Terms" sce:direction="in"/>
    <data id="key" sce:type="record:Key" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record that holds an enum, whose document it imports itself.
const GRADED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_graded" sce:event-name="graded.held">
  <sce:import src="probe_level.scxml" kind="enum" as="Level"/>
  <datamodel>
    <data id="seats" sce:type="uint32" sce:direction="in"/>
    <data id="level" sce:type="enum:Level" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A request that holds a record that holds an enum.
const GRADE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_grade" sce:event-name="policy.grade">
  <sce:import src="probe_graded.scxml" kind="event-schema" as="Graded"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="graded" sce:type="record:Graded" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A request that holds a list of an enum and a record that holds the same
/// enum, each named by the request's own imports.
const RANK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_rank" sce:event-name="policy.rank">
  <sce:import src="probe_level.scxml" kind="enum" as="Level"/>
  <sce:import src="probe_graded.scxml" kind="event-schema" as="Graded"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="levels" sce:type="list&lt;enum:Level&gt;[2]" sce:direction="in"/>
    <data id="graded" sce:type="record:Graded" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The tag of a verdict: held back, or graded.
const VERDICT_KIND: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="probe_verdict_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="held_back" value="0"/>
      <sce:variant name="graded" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A union one of whose cases is a record that holds an enum, each named by
/// the union's own imports.
const VERDICT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="union" name="probe_verdict">
  <sce:import src="probe_verdict_kind.scxml" kind="enum" as="VerdictKind"/>
  <sce:import src="probe_graded.scxml" kind="event-schema" as="Graded"/>
  <datamodel>
    <data id="kind" sce:type="enum:VerdictKind">
      <sce:case variant="held_back"/>
      <sce:case variant="graded" record="Graded"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A request that holds a union, and through it alone the record of a case and
/// the enum that record holds.
const JUDGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_judge" sce:event-name="policy.judge">
  <sce:import src="probe_verdict.scxml" kind="union" as="Verdict"/>
  <datamodel>
    <data id="policy_id" sce:type="uint32" sce:direction="in"/>
    <data id="verdict" sce:type="union:Verdict" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Every document a probe may import, by the file it is written to.
const DOCUMENTS: [(&str, &str); 10] = [
    ("probe_level.scxml", LEVEL),
    ("probe_terms.scxml", TERMS),
    ("probe_key.scxml", KEY),
    ("probe_create.scxml", CREATE),
    ("probe_graded.scxml", GRADED),
    ("probe_grade.scxml", GRADE),
    ("probe_rank.scxml", RANK),
    ("probe_verdict_kind.scxml", VERDICT_KIND),
    ("probe_verdict.scxml", VERDICT),
    ("probe_judge.scxml", JUDGE),
];

/// A `sce-static` statechart that imports `imports` (each a file of
/// [`DOCUMENTS`], its kind and its alias) and nothing else, holds `data` and is
/// in the state `relaying`, whose content is `transitions`.
fn statechart(imports: &[(&str, &str, &str)], data: &str, transitions: &str) -> String {
    let imports: Vec<String> = imports
        .iter()
        .map(|(file, kind, alias)| {
            format!(r#"  <sce:import kind="{kind}" src="{file}" as="{alias}"/>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="relaying" datamodel="sce-static" name="probe">
{}
  <datamodel>
    <data id="relays" sce:type="uint32" expr="0"/>
    {data}
  </datamodel>
  <state id="relaying">
    {transitions}
  </state>
</scxml>
"#,
        imports.join("\n")
    )
}

/// A transition on `event` that sends `sent` with `content` as its
/// `<content expr>`.
fn relay(event: &str, sent: &str, content: &str) -> String {
    format!(
        r#"<transition event="{event}" type="internal">
      <assign location="relays" expr="relays + 1"/>
      <send event="{sent}">
        <content expr="{content}"/>
      </send>
    </transition>"#
    )
}

/// `document` written as `probe.scxml` beside every document of [`DOCUMENTS`],
/// in a directory that lives as long as what is returned.
fn written(document: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    for (file, text) in DOCUMENTS {
        std::fs::write(dir.path().join(file), text).expect("write a document");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the probe");
    (dir, path)
}

/// `sce-codegen check -l rust` over `document`, and whether it succeeded, with
/// what it said.
fn check(document: &str) -> (bool, String) {
    let (_dir, path) = written(document);
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// Every file `language` generates of `document`, one after the other.
fn generated(document: &str, language: Language) -> String {
    let (_dir, path) = written(document);
    let output = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("{language:?} generates the probe: {e:?}"));
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The document the Interpreter runs of `document`.
fn lowered_for_the_interpreter(document: &str) -> String {
    let (_dir, path) = written(document);
    sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
        .unwrap_or_else(|e| panic!("the Interpreter lowers the probe: {e:?}"))
}

/// The administration client's relay: a request that holds two records, and
/// one that holds a list of an enum and a record that holds it, each forwarded
/// under its own name by `<content expr="_event.data"/>`, by a statechart that
/// imports the requests' schemas and no record's or enum's. The list of the enum
/// is sent as a field of the request, so its type is read as the request's
/// document declares it, the enum named there.
fn relay_of_records_it_does_not_import() -> String {
    statechart(
        &[
            ("probe_create.scxml", "event-schema", "Create"),
            ("probe_rank.scxml", "event-schema", "Rank"),
        ],
        "",
        &format!(
            "{}\n    {}",
            relay("policy.create", "policy.create", "_event.data"),
            relay("policy.rank", "policy.rank", "_event.data")
        ),
    )
}

/// Each field the records hold and the requests do not: a machine that holds
/// the records declares them.
const RECORD_FIELDS: [&str; 4] = ["seats", "features", "pool", "owner"];

fn holds(language: &str, code: &str, reads: &[&str]) {
    for read in reads {
        assert!(
            code.contains(read),
            "{language}: expected `{read}` in:\n{code}"
        );
    }
}

#[test]
fn the_judge_holds_a_record_a_schema_imports() {
    let (ok, out) = check(&relay_of_records_it_does_not_import());
    assert!(
        ok,
        "a record the imported schema holds is known through the schema's imports:\n{out}"
    );
}

#[test]
fn rust_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Rust);
    holds("Rust", &code, &RECORD_FIELDS);
}

#[test]
fn kotlin_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Kotlin);
    holds("Kotlin", &code, &RECORD_FIELDS);
}

#[test]
fn go_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Go);
    holds("Go", &code, &RECORD_FIELDS);
}

#[test]
fn python_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Python);
    holds("Python", &code, &RECORD_FIELDS);
}

#[test]
fn cpp_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Cpp);
    holds("C++", &code, &RECORD_FIELDS);
}

#[test]
fn swift_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::Swift);
    holds("Swift", &code, &RECORD_FIELDS);
}

#[test]
fn c11_relays_a_record_a_schema_imports() {
    let code = generated(&relay_of_records_it_does_not_import(), Language::C11);
    holds("C11", &code, &RECORD_FIELDS);
}

#[test]
fn the_interpreter_relays_a_record_a_schema_imports() {
    let lowered = lowered_for_the_interpreter(&relay_of_records_it_does_not_import());
    holds("Interpreter", &lowered, &["policy.create"]);
}

/// A record that holds an enum, reached through the request's schema: neither
/// the record nor the enum is imported by the statechart, and the enum is held
/// under a name made for it as an enum field of an imported schema is.
#[test]
fn an_enum_a_record_a_schema_imports_holds_needs_no_import() {
    let document = statechart(
        &[("probe_grade.scxml", "event-schema", "Grade")],
        "",
        &relay("policy.grade", "policy.grade", "_event.data"),
    );
    let (ok, out) = check(&document);
    assert!(ok, "the enum is known through the record's imports:\n{out}");
    holds("Rust", &generated(&document, Language::Rust), &["seats"]);
}

/// The same through a union: the record of a case that holds an enum is reached
/// by the request's schema through the union alone, and neither the union, the
/// record nor the enum is imported by the statechart, on every backend. The enum of
/// the union's tag is: a tag is read by its enum's name (docs/adr/0092).
#[test]
fn an_enum_a_case_of_a_union_a_schema_imports_holds_needs_no_import() {
    let document = statechart(
        &[
            ("probe_judge.scxml", "event-schema", "Judge"),
            ("probe_verdict_kind.scxml", "enum", "VerdictKind"),
        ],
        "",
        &relay("policy.judge", "policy.judge", "_event.data"),
    );
    let (ok, out) = check(&document);
    assert!(ok, "the enum is known through the union's imports:\n{out}");
    for language in Language::ALL.iter().copied() {
        holds(
            language.canonical_name(),
            &generated(&document, language),
            &["seats"],
        );
    }
}

/// A test component that reads a message of a CBOR codec (docs/adr/0102, the
/// amendment of 2026-12-27) holds each record an entry of the codec names, and
/// each record and enum one of those reaches, itself or through a case of a
/// union, without an import of its own: the parts it stores stand in such
/// records, one of them of an enum it imports under another name than the
/// record's document does.
#[test]
fn a_test_component_holds_the_records_the_entries_of_a_cbor_message_name() {
    let tester = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/cbor_message/cbor_message_tester.scxml");
    let output = compile_scxml_lang_typed(
        tester.to_str().expect("a utf-8 path"),
        &find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .unwrap_or_else(|e| panic!("the tester is generated in Rust: {e:?}"));
    let code: String = output.files.into_iter().map(|(_, code)| code).collect();
    holds(
        "Rust",
        &code,
        &[
            "v_column = sce_forge_runtime::union_case::proven(sce_value.marks[1].as_spot()).x;",
            "v_tone = match sce_forge_runtime::union_case::proven(sce_value.mark.as_trail()).tone { cbor_message_level::CborMessageLevel::Low => CborMessageTesterLoudnessEnum::Low, cbor_message_level::CborMessageLevel::High => CborMessageTesterLoudnessEnum::High };",
        ],
    );
}

/// The record imported and the enum it holds not: the enum is known through the
/// record's own import, so the statechart imports it only to write its name.
#[test]
fn an_enum_an_imported_record_holds_needs_no_import() {
    let document = statechart(
        &[
            ("probe_grade.scxml", "event-schema", "Grade"),
            ("probe_graded.scxml", "event-schema", "Graded"),
        ],
        "",
        &relay("policy.grade", "policy.grade", "_event.data"),
    );
    let (ok, out) = check(&document);
    assert!(ok, "the enum is known through the record's imports:\n{out}");
}

/// The statechart's own text names the record: it imports it, or the name is
/// refused, whatever schema it imports holds the record.
#[test]
fn a_record_the_statechart_names_without_importing_it_is_refused() {
    let document = statechart(
        &[("probe_create.scxml", "event-schema", "Create")],
        r#"<data id="kept" sce:type="record:Terms">
      <sce:set name="seats" expr="3"/>
    </data>"#,
        "",
    );
    let (ok, out) = check(&document);
    assert!(
        !ok,
        "`record:Terms` is no name the statechart imports:\n{out}"
    );
    assert!(
        out.contains("Terms"),
        "the refusal names the record:\n{out}"
    );
}

/// The name made for a record held through a schema is the machine's, not the
/// author's: the statechart's text cannot write it.
#[test]
fn the_name_made_for_a_record_held_through_a_schema_is_not_written() {
    let document = statechart(
        &[("probe_create.scxml", "event-schema", "Create")],
        r#"<data id="kept" sce:type="record:probe_terms">
      <sce:set name="seats" expr="3"/>
    </data>"#,
        "",
    );
    let (ok, out) = check(&document);
    assert!(
        !ok,
        "`record:probe_terms` is no name the statechart imports:\n{out}"
    );
    assert!(
        out.contains("probe_terms"),
        "the refusal names the record:\n{out}"
    );
}

/// The statechart's own text names the enum: it imports it, or the name is
/// refused, whatever record it holds holds the enum.
#[test]
fn an_enum_the_statechart_names_without_importing_it_is_refused() {
    let document = statechart(
        &[("probe_grade.scxml", "event-schema", "Grade")],
        r#"<data id="level" sce:type="enum:Level" expr="Level.low"/>"#,
        "",
    );
    let (ok, out) = check(&document);
    assert!(
        !ok,
        "`enum:Level` is no name the statechart imports:\n{out}"
    );
    assert!(out.contains("Level"), "the refusal names the enum:\n{out}");
}
