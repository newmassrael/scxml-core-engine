// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A secret of a standard host request reaches its host only from a place that
//! marks it (docs/adr/0193, D6): under `datamodel="sce-static"` the `<param>` of
//! a request field the library marks `sce:sensitivity="secret"` is a read of a
//! place whose last step is a field an event schema marks secret, or the empty
//! literal. Anything else is refused where it is written, as
//! `validation/secret-request-field-unmarked`, on the `<param>`'s row.
//!
//! Each case writes a statechart that imports a MAC key, its material given by
//! the expression the case names, beside a schema of the machine's own that
//! marks two fields secret and leaves a third unmarked. The accepted cases come
//! first: without them, every refusal below could be the document failing for
//! a reason of its own.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

/// The record the machine keeps an enrolment's material in: `seed` and
/// `spare` marked secret, `plain` of no mark, each as wide as the request's
/// `material`.
const ENROLMENT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="enrolment" sce:kind="event-schema" sce:event-name="enrol">
  <datamodel>
    <data id="seed" sce:type="bytes[64]" sce:direction="in" sce:sensitivity="secret"/>
    <data id="spare" sce:type="bytes[64]" sce:direction="in" sce:sensitivity="secret"/>
    <data id="plain" sce:type="bytes[64]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// The text of the `<param>` the cases rewrite.
const MATERIAL_PARAM: &str = "<param name=\"material\"";

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A statechart that keeps an enrolment it is sent and imports a key whose
/// material is `material`, as an HMAC-SHA-1 key.
fn statechart(material: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="sce:std/host/key_import_request.scxml" as="Request"/>
  <sce:import kind="event-schema" src="sce:std/host/key_import_result.scxml" as="Result"/>
  <sce:import kind="enum" src="sce:std/host/key_algorithm.scxml" as="KeyAlgorithm"/>
  <sce:import kind="event-schema" src="enrolment.scxml" as="Enrolment"/>
  <datamodel>
    <data id="enrolment" sce:type="record:Enrolment">
      <sce:set name="seed" expr="''"/>
      <sce:set name="spare" expr="''"/>
      <sce:set name="plain" expr="''"/>
    </data>
    <data id="algorithm" sce:type="enum:KeyAlgorithm" expr="KeyAlgorithm.hmac_sha1"/>
    <data id="loose" sce:type="bytes[64]" expr="''"/>
    <data id="first" sce:type="bool" expr="true"/>
    <data id="failed" sce:type="string[24]" expr="''" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="enrol" target="importing">
      <assign location="enrolment" expr="_event.data"/>
    </transition>
  </state>
  <state id="importing">
    <invoke type="sce-host-key-import" id="import" sce:request="Request" sce:result="Result">
      <param name="algorithm" expr="algorithm"/>
      {MATERIAL_PARAM} expr="{material}"/>
      <param name="label" expr="''"/>
    </invoke>
    <transition event="done.invoke.import" target="idle">
      <assign location="failed" expr="_event.data.error"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// What `sce-codegen check -l rust` said of the statechart whose material is
/// `material`: whether it was accepted, and the JSON records it wrote.
fn check(material: &str) -> (bool, Vec<serde_json::Value>, String) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("enrolment.scxml"), ENROLMENT).expect("write schema");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, statechart(material)).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let records = stderr
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|record| record.get("code").is_some())
        .collect();
    let text = stderr + &String::from_utf8_lossy(&out.stdout);
    (out.status.success(), records, text)
}

/// The 1-based row of the material's `<param>` in the statechart.
fn material_row() -> u64 {
    let text = statechart("''");
    let at = text
        .find(MATERIAL_PARAM)
        .expect("the probe writes the param");
    text[..at].matches('\n').count() as u64 + 1
}

/// The material `material` is refused as a secret of no mark, on its row,
/// naming the field, with the value as written as the record's `actual`.
fn refused(material: &str) {
    let (ok, records, text) = check(material);
    assert!(!ok, "`{material}` was handed to a secret field: {text}");
    let record = records
        .iter()
        .find(|record| record["code"] == "validation/secret-request-field-unmarked")
        .unwrap_or_else(|| panic!("`{material}` was refused for another reason: {text}"));
    assert_eq!(record["actual"], material, "{text}");
    assert_eq!(
        record["location"]["line"].as_u64(),
        Some(material_row()),
        "the refusal is placed on the <param>: {text}"
    );
    let message = record["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("<param name=\"material\">") && message.contains("secret"),
        "{message}"
    );
}

#[test]
fn a_read_of_a_field_a_schema_marks_secret_is_handed() {
    for material in ["enrolment.seed", "enrolment.spare"] {
        let (ok, _, text) = check(material);
        assert!(
            ok,
            "`{material}` reads a marked field and was refused: {text}"
        );
    }
}

/// The empty literal holds nothing: what a request that gives no secret writes
/// (a derivation from a key, a verification of a person the document does not
/// know).
#[test]
fn the_empty_literal_is_handed() {
    let (ok, _, text) = check("''");
    assert!(ok, "the empty value was refused: {text}");
}

/// A secret written in the document's text is no secret (CWE-798).
#[test]
fn a_literal_of_a_secret_is_refused() {
    refused("'0123456789abcdef'");
}

#[test]
fn a_variable_of_no_mark_is_refused() {
    refused("loose");
}

#[test]
fn a_field_no_schema_marks_is_refused() {
    refused("enrolment.plain");
}

/// The rule reads the one place a value is read from, and follows no mark
/// through an expression: a conditional of two marked places is no read of a
/// marked field, and is refused.
#[test]
fn a_conditional_of_two_marked_places_is_refused() {
    refused("first ? enrolment.seed : enrolment.spare");
}
