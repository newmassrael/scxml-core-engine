// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The present value of an optional record is a record of its schema whatever the
//! schema's fields hold (SCE Accepted Subset §2.15; docs/adr/0055, step 9): where a
//! test proves it present, each field of it is written through the place the machine
//! reaches the variable by, a field of one entry by the rule of its own type and a
//! field that holds a composition by a copy of the place the value names, held to the
//! fit a record variable's composed field is held to (docs/adr/0086, sections 5.1 and
//! 6.1). A write by the document's bare path (`kept.value.tags = ...`) names nothing a
//! generated machine declares.
//!
//! `sce-build/tests/fixtures/static_datamodel/static_lift_list.scxml` writes two
//! fields of one entry of such a record, and its scenario replays them on each lane;
//! this file holds the text the generator writes for every kind of field, the list
//! among them, and the judge's refusals of a value a composed field cannot take.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

/// The fields of the present value of `kept` the statechart writes.
const FIELDS: [&str; 4] = ["code", "label", "tags", "weight"];

/// A statechart named `optional_record_list_fields` beside a copy of the shipment
/// schema, a record whose `tags` is a `list<string[8]>[4]`: `kept` is an optional
/// record of it and `last` a record of it. `body` is the content of the one
/// transition on `shipment.packed`.
fn statechart(body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/static_datamodel/schema_shipment.scxml"),
        dir.path().join("schema_shipment.scxml"),
    )
    .expect("copy the schema");
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="optional_record_list_fields">
  <sce:import kind="event-schema" src="schema_shipment.scxml" as="Shipment"/>
  <datamodel>
    <data id="last" sce:type="record:Shipment">
      <sce:set name="code" expr="''"/>
      <sce:set name="label" expr="''"/>
      <sce:set name="weight" expr="0"/>
      <sce:set name="due" expr="null"/>
    </data>
    <data id="kept" sce:type="optional&lt;record:Shipment&gt;" expr="null"/>
    <data id="weighed" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="waiting">
    <transition event="shipment.packed" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    );
    let path = dir.path().join("optional_record_list_fields.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    (dir, path)
}

/// The statechart whose `shipment.packed` writes each of [`FIELDS`] of the present
/// value of `kept` from the payload, reads the weight back, and copies the list of
/// `last`, a place of the field's very type, into the present value's list.
fn writes_every_field() -> (tempfile::TempDir, PathBuf) {
    statechart(
        r#"      <if cond="kept !== null">
        <assign location="kept.value.code" expr="_event.data.code"/>
        <assign location="kept.value.label" expr="_event.data.label"/>
        <assign location="kept.value.tags" expr="_event.data.tags"/>
        <assign location="kept.value.weight" expr="_event.data.weight"/>
        <assign location="weighed" expr="kept.value.weight"/>
        <assign location="kept.value.tags" expr="last.tags"/>
      </if>"#,
    )
}

/// Every file `language` generates of the document at `path`, one after the other,
/// or the generator's refusal of it.
fn generated(language: Language, path: &Path) -> Result<String, String> {
    compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|e| format!("{e:?}"))
}

/// Each write of a field of the present value of `kept` in `code` that names it by
/// the document's bare path, `kept.value.<field> = ...`, rather than through the
/// place the machine reaches the variable by. A comparison (`==`) is no write.
fn bare_writes(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    for field in FIELDS {
        let write = format!("kept.value.{field} =");
        let mut from = 0;
        while let Some(at) = code[from..].find(&write) {
            let start = from + at;
            let end = start + write.len();
            from = end;
            if code[end..].starts_with('=') {
                continue;
            }
            let named_by_the_document = code[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'));
            if named_by_the_document {
                let line_start = code[..start].rfind('\n').map_or(0, |n| n + 1);
                let line_end = code[start..].find('\n').map_or(code.len(), |n| start + n);
                found.push(code[line_start..line_end].trim().to_string());
            }
        }
    }
    found
}

/// `code` holds each of `writes`.
fn holds(language: &str, code: &str, writes: &[&str]) {
    for write in writes {
        assert!(
            code.contains(write),
            "{language}: expected `{write}` in:\n{code}"
        );
    }
}

/// Pinned by `write_field` and `write_copy` (`sce-build/src/forge/static_lowering.rs`)
/// over `field_location`, which tells a field of the present value of every optional
/// record variable, a record whose schema holds a list among them: on Rust each field
/// is written through the runtime's `proven_mut` of the variable, the byte string and
/// the text where the field stands (docs/adr/0175, D10), and the list of a place of
/// its very type is copied where the field stands by `clone_from`.
#[test]
fn rust_writes_every_field_of_the_present_record_through_proven_mut() {
    let (_dir, path) = writes_every_field();
    let code = generated(Language::Rust, &path).unwrap_or_else(|e| {
        panic!("Rust lowers a write of each field of a present record that holds a list: {e}")
    });
    holds(
        "Rust",
        &code,
        &[
            "proven_mut(&mut self.v_kept).code.assign_from_slice(",
            "proven_mut(&mut self.v_kept).label.assign_within::<16>(",
            "proven_mut(&mut self.v_kept).tags",
            "proven_mut(&mut self.v_kept).weight = ",
            "proven_mut(&mut self.v_kept).tags.clone_from(",
        ],
    );
    assert_eq!(bare_writes(&code), Vec::<String>::new(), "Rust");
}

/// The same writes on C++, where the present record is read through
/// `std::optional`'s own `*` of the member `v_kept`.
#[test]
fn cpp_writes_every_field_of_the_present_record_through_its_member() {
    let (_dir, path) = writes_every_field();
    let code = generated(Language::Cpp, &path).unwrap_or_else(|e| {
        panic!("C++ lowers a write of each field of a present record that holds a list: {e}")
    });
    holds(
        "C++",
        &code,
        &[
            "(*v_kept).code = ",
            "(*v_kept).label = ",
            "(*v_kept).tags = ",
            "(*v_kept).weight = ",
        ],
    );
    assert_eq!(bare_writes(&code), Vec::<String>::new(), "C++");
}

/// Every lane that lowers the statechart writes each field through the place it
/// reaches the variable by, and none by the document's bare path; a lane that does
/// not lower it refuses it by name.
#[test]
fn no_lane_writes_a_field_of_the_present_record_by_the_bare_path() {
    let (_dir, path) = writes_every_field();
    for &language in Language::ALL {
        let Ok(code) = generated(language, &path) else {
            continue;
        };
        assert_eq!(
            bare_writes(&code),
            Vec::<String>::new(),
            "{language:?} writes a field of the present value of `kept` by the bare path"
        );
    }
}

/// The statechart whose one write puts `expr` into `kept.value.tags` where a test
/// proves `kept` present.
fn proven_write(expr: &str) -> (tempfile::TempDir, PathBuf) {
    statechart(&format!(
        r#"      <if cond="kept !== null">
        <assign location="kept.value.tags" expr="{expr}"/>
      </if>"#
    ))
}

/// A field that holds a list takes one a place holds, whole: a value no place holds
/// is refused by name, since nothing in an expression makes a list.
#[test]
fn a_composed_field_of_the_present_record_takes_no_value_no_place_holds() {
    let (_dir, path) = proven_write("1 + 2");
    let refusal = generated(Language::Rust, &path)
        .expect_err("a list field takes no value an expression makes");
    assert!(
        refusal.contains("which is taken whole from a place that holds one"),
        "{refusal}"
    );
}

/// ... and a place whose value does not fit the field's type is refused by name,
/// naming the place, as a record variable's composed field is.
#[test]
fn a_composed_field_of_the_present_record_takes_no_place_whose_value_does_not_fit_it() {
    let (_dir, path) = proven_write("weighed");
    let refusal = generated(Language::Rust, &path).expect_err("a list field takes no number");
    assert!(refusal.contains("where a"), "{refusal}");
    assert!(refusal.contains("is expected"), "{refusal}");
}

/// A field of a present value is written only where a test proves it present: an
/// absent record has no field to write, and the copy into a composed field is held
/// to that rule as a field of one entry is.
#[test]
fn a_composed_field_of_an_unproven_record_is_refused() {
    let (_dir, path) =
        statechart(r#"      <assign location="kept.value.tags" expr="_event.data.tags"/>"#);
    let refusal = generated(Language::Rust, &path)
        .expect_err("no write of a field of a record no test proves present");
    assert!(refusal.contains("where no test proves"), "{refusal}");
}
