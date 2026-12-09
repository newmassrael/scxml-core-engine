// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust machine writes a text or a byte string where its place stands, by a
//! method of the place called with the value (docs/adr/0175, amendment of
//! 2026-12-09): `self.v_label.assign_str(&value)`. The place is borrowed
//! mutably for the call, and the value is computed while that borrow is
//! reserved, so the value may read any other field of the machine but must not
//! borrow the machine whole: a method of the policy itself, called in the
//! value, would hold a borrow of all of it while the place's borrow is taken,
//! which the compiler refuses (E0502).
//!
//! The lowering reaches the machine in a value by its fields alone (a
//! variable, the payload binding, the event's metadata and the turn's sample
//! are each a field or a binding of the hook), with one exception: an `In()`
//! is lowered as the policy's `self.is_state_active(..)`, which every
//! template that writes a lowered statement turns into the engine's test,
//! `engine.is_active(..)` (`rust_in_predicate`), a borrow of the hook's
//! argument and none of the machine. A value that reads the place it replaces
//! is computed whole first and never written in place
//! (`Rewrites::written_apart`). This pins that every value written in place,
//! an `In()` among them, reaches the machine by a field.

use std::path::Path;

use sce_build::generator::Language;

const WRITTEN_IN_PLACE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="busy" datamodel="sce-static" name="written_in_place">
  <datamodel>
    <data id="label" sce:type="string[16]" expr="'idle'"/>
    <data id="other" sce:type="string[16]" expr="'x'"/>
    <data id="frame" sce:type="bytes[8]" expr="'ab'"/>
    <data id="copy" sce:type="bytes[8]" expr="'cd'"/>
  </datamodel>
  <state id="busy">
    <transition event="mark" type="internal">
      <assign location="label" expr="In('busy') ? 'on' : 'off'"/>
      <assign location="other" expr="In('busy') ? label : 'none'"/>
      <assign location="copy" expr="frame"/>
    </transition>
  </state>
</scxml>
"#;

/// Every file the Rust backend writes for the document at `path`, joined.
fn rust_output(path: &Path) -> String {
    let output = sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a UTF-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .unwrap_or_else(|refusal| panic!("the document generates: {refusal}"));
    output
        .files
        .iter()
        .map(|(_, code)| code.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `statement` borrows the machine whole: it names `self` bare, or
/// calls a method of the policy itself, where every other read reaches a
/// field of it (`self.v_label`, `self.pending_event_origin`).
fn borrows_the_machine_whole(statement: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(found) = statement[from..].find("self") {
        let at = from + found;
        let after = &statement[at + "self".len()..];
        from = at + "self".len();
        // Part of another name (`myself`, `self_test`).
        if statement[..at].chars().next_back().is_some_and(word) || after.starts_with(word) {
            continue;
        }
        let Some(member) = after.strip_prefix('.') else {
            return true;
        };
        let name = member.find(|c: char| !word(c)).unwrap_or(member.len());
        if member[name..].trim_start().starts_with('(') {
            return true;
        }
    }
    false
}

/// The lines of `code` that write field `place` of the machine by a method
/// of the field (`self.v_label.assign_str(..)`).
fn written<'a>(code: &'a str, place: &str) -> Vec<&'a str> {
    let call = format!("self.{place}.assign_");
    code.lines().filter(|line| line.contains(&call)).collect()
}

#[test]
fn a_value_written_where_a_rust_place_stands_reaches_the_machine_by_its_fields() {
    // The judge of a statement, judged first: a field read is not a whole
    // borrow, a method of the policy and a bare `self` are.
    assert!(!borrows_the_machine_whole(
        "self.v_other.assign_str(&self.v_label[..])?;"
    ));
    assert!(borrows_the_machine_whole(
        "self.v_other.assign_str(&self.is_state_active(\"busy\"))?;"
    ));
    assert!(borrows_the_machine_whole("sce_render(self, &self.v_label)"));

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("written_in_place.scxml");
    std::fs::write(&path, WRITTEN_IN_PLACE).expect("write the document");
    let code = rust_output(&path);

    // Each of the three is written where its place stands, by a method of the
    // place: a text by `assign_within` or `assign_str`, a byte string by
    // `assign_from_slice`, and never by an assignment of a value of the bound.
    for place in ["v_label", "v_other", "v_copy"] {
        let lines = written(&code, place);
        assert!(
            !lines.is_empty(),
            "{place} is written where it stands:\n{code}"
        );
        for line in &lines {
            assert!(
                !borrows_the_machine_whole(line),
                "the value written into {place} borrows only fields of the machine: {line}"
            );
        }
    }
    // The two `In()` reads are the engine's, in the very statements that
    // write the place, and no test of the policy's own is left anywhere.
    for place in ["v_label", "v_other"] {
        assert!(
            written(&code, place)
                .iter()
                .any(|line| line.contains("engine.is_active(WrittenInPlaceState::Busy)")),
            "the In() the value of {place} reads is asked of the engine:\n{code}"
        );
    }
    assert!(
        !code.contains("is_state_active("),
        "every In() is asked of the engine:\n{code}"
    );
}
