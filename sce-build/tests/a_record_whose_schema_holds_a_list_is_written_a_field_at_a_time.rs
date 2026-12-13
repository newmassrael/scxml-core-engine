// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A record variable is one whatever its schema's fields hold (SCE Accepted Subset
//! §2.15): a record whose schema holds a list is filled from a typed payload a field
//! at a time, as it must be, since a payload whose schema holds a list is not taken
//! whole. Each field is written through the record the machine reaches by its
//! variable's name, a field of one entry by the rule of its own type and a field that
//! holds a composition by a copy of the place the value names, held to the fit a
//! list variable's copy is held to (docs/adr/0086, sections 5.1 and 6.1).
//!
//! Held to `sce-build/tests/fixtures/static_datamodel/static_record_list_fields.scxml`,
//! whose `shipment.packed` writes every field of `last` (a byte string, a text, a
//! list of texts, a number and an optional number) and reads the weight back;
//! `scenarios/static_record_list_fields.json` replays it on each lane. This file
//! holds the text the generator writes for those writes, and the judge's refusals of
//! a value a composed field cannot take.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

/// The fixture's directory, where its schema lies beside it.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

/// The fields of `last` the fixture writes, in the order it writes them.
const FIELDS: [&str; 5] = ["code", "label", "tags", "weight", "due"];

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

/// The fixture as `language` generates it.
fn machine(language: Language) -> Result<String, String> {
    generated(
        language,
        &fixtures().join("static_record_list_fields.scxml"),
    )
}

/// Each write of a field of `last` in `code` that names the record by the bare
/// document name, `last.<field> = ...`, rather than by the place the machine reaches
/// the variable by (`self.last`, `v_last`, `p.vLast`): a name no generated machine
/// declares. A comparison (`==`) is no write.
fn bare_writes(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    for field in FIELDS {
        let write = format!("last.{field} =");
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

/// Pinned by `write_place` (`sce-build/src/forge/static_lowering.rs`), which writes a
/// field through the record the machine reaches by its variable's name, `self.last`
/// on Rust: the byte string and the text written where the field stands, held to
/// their schema's bounds (docs/adr/0175, D10), the list copied whole out of the
/// payload into the field, the number and the optional number as they are.
#[test]
fn rust_writes_every_field_of_a_record_whose_schema_holds_a_list_through_self() {
    let code = machine(Language::Rust).unwrap_or_else(|e| {
        panic!("Rust lowers a record whose schema holds a list, field by field: {e}")
    });
    holds(
        "Rust",
        &code,
        &[
            "self.v_last.code.assign_from_slice(",
            "self.v_last.label.assign_within::<16>(",
            "self.v_last.tags.clone_from(",
            "self.v_last.weight = ",
            "self.v_last.due = ",
            "self.v_weighed = self.v_last.weight",
        ],
    );
    assert_eq!(bare_writes(&code), Vec::<String>::new(), "Rust");
}

/// The same writes on C++, where the machine reaches the variable as its member
/// `v_last`.
#[test]
fn cpp_writes_every_field_of_a_record_whose_schema_holds_a_list_through_its_member() {
    let code = machine(Language::Cpp).unwrap_or_else(|e| {
        panic!("C++ lowers a record whose schema holds a list, field by field: {e}")
    });
    holds(
        "C++",
        &code,
        &[
            "v_last.code = ",
            "v_last.label = ",
            "v_last.tags = ",
            "v_last.weight = ",
            "v_last.due = ",
        ],
    );
    assert_eq!(bare_writes(&code), Vec::<String>::new(), "C++");
}

/// Every lane that lowers a composed payload writes each field through the place it
/// reaches the variable by, and none by the document's bare name; a lane that does
/// not lower the document refuses it by name, which its tree skips.
#[test]
fn no_lane_that_lowers_a_composed_payload_writes_a_field_by_the_bare_name() {
    for &language in Language::ALL {
        let Ok(code) = machine(language) else {
            continue;
        };
        assert_eq!(
            bare_writes(&code),
            Vec::<String>::new(),
            "{language:?} writes a field of `last` by the document's bare name"
        );
    }
}

/// A statechart named `record_list_misfit` beside the fixtures, whose `last` is a
/// record of the shipment schema and whose one transition writes `expr` into
/// `last.tags`, a `list<string[8]>[4]`.
fn misfit(expr: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::copy(
        fixtures().join("schema_shipment.scxml"),
        dir.path().join("schema_shipment.scxml"),
    )
    .expect("copy the schema");
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="record_list_misfit">
  <sce:import kind="event-schema" src="schema_shipment.scxml" as="Shipment"/>
  <datamodel>
    <data id="last" sce:type="record:Shipment">
      <sce:set name="code" expr="''"/>
      <sce:set name="label" expr="''"/>
      <sce:set name="weight" expr="0"/>
      <sce:set name="due" expr="null"/>
    </data>
    <data id="weighed" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="waiting">
    <transition event="shipment.packed" type="internal">
      <assign location="last.tags" expr="{expr}"/>
    </transition>
  </state>
</scxml>
"#
    );
    let path = dir.path().join("record_list_misfit.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    (dir, path)
}

/// A field that holds a list takes one a place holds, or a call of an imported
/// algorithm returns, whole (docs/adr/0223, D1): any other value is refused by name,
/// since nothing else in an expression makes a list.
#[test]
fn a_composed_field_takes_no_value_no_place_holds() {
    let (_dir, path) = misfit("1 + 2");
    let refusal = generated(Language::Rust, &path)
        .expect_err("a list field takes no value an expression makes");
    assert!(
        refusal.contains("which is taken whole from a place that holds one"),
        "{refusal}"
    );
}

/// ... and a place whose value does not fit the field's type is refused by name,
/// naming the place, as a list variable's copy is.
#[test]
fn a_composed_field_takes_no_place_whose_value_does_not_fit_it() {
    let (_dir, path) = misfit("weighed");
    let refusal = generated(Language::Rust, &path).expect_err("a list field takes no number");
    assert!(refusal.contains("where a"), "{refusal}");
    assert!(refusal.contains("is expected"), "{refusal}");
}
