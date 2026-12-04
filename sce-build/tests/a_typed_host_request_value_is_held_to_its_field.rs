// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host-run `<invoke>` typed by `sce:request` (docs/SCE_ACCEPTED_SUBSET.md
//! §2.12) promised its host the whole record, so under `datamodel="sce-static"`
//! each `<param>` is held to the field it supplies where it is written: a
//! computed value by its type, which this model knows before the machine runs.
//!
//! Each case writes a statechart whose one invoke asks with a record of four
//! fields, `text` (16 bytes), `n` (int32), `flag` and `ratio` (float32), and
//! changes one argument. The accepted case comes first: without it, every
//! refusal below could be the document failing for a reason of its own.
//!
//! A text or a byte string is held to its field's bound by the bound its type
//! gives it (docs/adr/0086, section 8.6 (c)): a variable's `sce:capacity`, the
//! `string[B]` or `bytes[B]` of a field of a record the machine holds, the sum
//! of a join's parts. The cases of a record's fields ask with a record of a
//! text of 16 bytes and a byte string of 32.
//!
//! A text stands where bytes are declared, as its UTF-8 bytes (SCE_FORGE.md
//! §3.4, "Typing convention"), held to the field's bound by the UTF-8 bytes
//! its own type bounds it to; a byte string never stands where a text is
//! declared, since not every byte string is UTF-8.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;
use tempfile::tempdir;

const REQUEST: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="ask_request" sce:kind="event-schema" sce:event-name="ask.request">
  <datamodel>
    <data id="text" sce:type="string" sce:max-size="16" sce:direction="in"/>
    <data id="n" sce:type="int32" sce:direction="in"/>
    <data id="flag" sce:type="bool" sce:direction="in"/>
    <data id="ratio" sce:type="float32" sce:direction="in"/>
  </datamodel>
</scxml>"#;

const RESULT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="ask_result" sce:kind="event-schema" sce:event-name="ask.result">
  <datamodel>
    <data id="ok" sce:type="bool" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// A request of a text of 16 bytes and a byte string of 32, as a request that
/// asks for a keyed digest names its key and its tag.
const SIGN_REQUEST: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="sign_request" sce:kind="event-schema" sce:event-name="sign.request">
  <datamodel>
    <data id="text" sce:type="string[16]" sce:direction="in"/>
    <data id="key" sce:type="bytes[32]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// The record the machine holds: texts of 8, 16 and 17 bytes and byte strings
/// of 32 and 33, each a field the request's field of 16 or of 32 holds, or
/// one byte past it, and a text of 40 bytes, past the byte string of 32.
const PENDING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="pending_held" sce:kind="event-schema" sce:event-name="pending.held">
  <datamodel>
    <data id="half" sce:type="string[8]" sce:direction="in"/>
    <data id="whole" sce:type="string[16]" sce:direction="in"/>
    <data id="over" sce:type="string[17]" sce:direction="in"/>
    <data id="key" sce:type="bytes[32]" sce:direction="in"/>
    <data id="wider" sce:type="bytes[33]" sce:direction="in"/>
    <data id="lengthy" sce:type="string[40]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen check <args> <doc>` with the schemas beside the document:
/// whether it succeeded, and everything it wrote.
fn check(args: &[&str], doc: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("ask_request.scxml"), REQUEST).expect("write schema");
    std::fs::write(dir.path().join("ask_result.scxml"), RESULT).expect("write schema");
    std::fs::write(dir.path().join("sign_request.scxml"), SIGN_REQUEST).expect("write schema");
    std::fs::write(dir.path().join("pending_held.scxml"), PENDING).expect("write schema");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("check")
        .args(args)
        .args(["--host-invoker", "x-app-host"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// A statechart holding `capacity`-byte text `label`, a `uint32`, an `int32`, a
/// `bool` and two reals, whose invoke supplies each field of the record by the
/// expression given.
fn doc(capacity: &str, text: &str, n: &str, flag: &str, ratio: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="ask_request.scxml" as="AskRequest"/>
  <sce:import kind="event-schema" src="ask_result.scxml" as="AskResult"/>
  <datamodel>
    <data id="label" sce:type="string" sce:capacity="{capacity}" expr="''"/>
    <data id="count_u" sce:type="uint32" expr="0"/>
    <data id="count_s" sce:type="int32" expr="0"/>
    <data id="byte_v" sce:type="uint8" expr="0"/>
    <data id="truth" sce:type="bool" expr="false"/>
    <data id="real_s" sce:type="float32" expr="0.0"/>
    <data id="real_d" sce:type="float64" expr="0.0"/>
    <data id="finished" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="a">
    <transition event="go" target="b"/>
  </state>
  <state id="b">
    <invoke type="x-app-host" id="ask" sce:request="AskRequest" sce:result="AskResult">
      <param name="text" expr="{text}"/>
      <param name="n" expr="{n}"/>
      <param name="flag" expr="{flag}"/>
      <param name="ratio" expr="{ratio}"/>
    </invoke>
    <transition event="done.invoke.ask" target="a">
      <assign location="finished" expr="_event.data.ok"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A statechart holding the record `pending` and the text `label` of 24
/// bytes, whose invoke asks with the record of a text and a byte string, each
/// supplied by the expression given.
fn held_doc(text: &str, key: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="sign_request.scxml" as="SignRequest"/>
  <sce:import kind="event-schema" src="ask_result.scxml" as="AskResult"/>
  <sce:import kind="event-schema" src="pending_held.scxml" as="Pending"/>
  <datamodel>
    <data id="pending" sce:type="record:Pending">
      <sce:set name="half" expr="''"/>
      <sce:set name="whole" expr="''"/>
      <sce:set name="over" expr="''"/>
      <sce:set name="key" expr="''"/>
      <sce:set name="wider" expr="''"/>
      <sce:set name="lengthy" expr="''"/>
    </data>
    <data id="label" sce:type="string[24]" expr="''"/>
    <data id="finished" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="a">
    <transition event="go" target="b"/>
  </state>
  <state id="b">
    <invoke type="x-app-host" id="sign" sce:request="SignRequest" sce:result="AskResult">
      <param name="text" expr="{text}"/>
      <param name="key" expr="{key}"/>
    </invoke>
    <transition event="done.invoke.sign" target="a">
      <assign location="finished" expr="_event.data.ok"/>
    </transition>
  </state>
</scxml>
"#
    )
}

#[test]
fn values_the_fields_hold_are_accepted_on_every_backend() {
    // `byte_v` widens into an int32, `label` is bound within the field's 16
    // bytes, and a float32 variable is the field's own type.
    let accepted = doc("16", "label", "byte_v", "truth", "real_s");
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (ok, text) = check(&["-l", language], &accepted);
        assert!(ok, "{language} refused a request every field holds: {text}");
    }
    let (ok, text) = check(
        &[],
        &doc("8", "label", "count_s", "truth &amp;&amp; !truth", "real_s"),
    );
    assert!(
        ok,
        "a smaller text, an int32 and a bool expression were refused: {text}"
    );
    // Two texts of 8 bytes joined hold 16 at most.
    let (ok, text) = check(
        &[],
        &doc("8", "label + label", "count_s", "truth", "real_s"),
    );
    assert!(ok, "a join within the field's bound was refused: {text}");
}

#[test]
fn a_value_a_field_cannot_hold_is_refused_where_it_is_written() {
    let refused = [
        // 17 bytes may be held where the field holds 16.
        doc("17", "label", "count_s", "truth", "real_s"),
        // A uint32 does not fit an int32 whole.
        doc("16", "label", "count_u", "truth", "real_s"),
        // A number is no text, and a text no number.
        doc("16", "count_s", "count_s", "truth", "real_s"),
        doc("16", "label", "label", "truth", "real_s"),
        // An integer is no truth value.
        doc("16", "label", "count_s", "count_s", "real_s"),
        // A double does not fit a float32 whole.
        doc("16", "label", "count_s", "truth", "real_d"),
        // Two texts of 16 bytes joined may hold 32.
        doc("16", "label + label", "count_s", "truth", "real_s"),
    ];
    for document in &refused {
        let (ok, text) = check(&[], document);
        assert!(
            !ok,
            "a value its field cannot hold was accepted: {document}"
        );
        assert!(
            text.contains("scxml/static-datamodel-rule"),
            "the refusal is not on its row: {text}"
        );
    }
}

#[test]
fn a_field_of_a_record_is_held_by_the_bound_its_type_declares_on_every_backend() {
    // A text of 16 bytes and a byte string of 32, read from the fields of a
    // record the machine holds: no variable of their own declares a capacity.
    let accepted = held_doc("pending.whole", "pending.key");
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let (ok, text) = check(&["-l", language], &accepted);
        assert!(
            ok,
            "{language} refused fields of a record the request's fields hold: {text}"
        );
    }
    for (text_value, why) in [
        ("pending.half", "a text of 8 bytes"),
        ("pending.half + pending.half", "two texts of 8 bytes joined"),
        (
            "'ab' + pending.half",
            "a literal of 2 bytes and a text of 8 joined",
        ),
    ] {
        let (ok, text) = check(&[], &held_doc(text_value, "pending.key"));
        assert!(ok, "{why} was refused a field of 16 bytes: {text}");
    }
}

#[test]
fn a_field_of_a_record_past_the_bound_is_refused_by_the_bound_its_type_declares() {
    for (text_value, key, said) in [
        (
            "pending.over",
            "pending.key",
            "`pending.over` holds up to 17 bytes, past the 16 the field holds",
        ),
        (
            "pending.whole",
            "pending.wider",
            "`pending.wider` holds up to 33 bytes, past the 32 the field holds",
        ),
        (
            "pending.half + pending.whole",
            "pending.key",
            "`pending.half + pending.whole` holds up to 24 bytes, past the 16 the field holds",
        ),
    ] {
        let document = held_doc(text_value, key);
        let (ok, text) = check(&[], &document);
        assert!(
            !ok,
            "a value past its field's bound was accepted: {document}"
        );
        assert!(
            text.contains("scxml/static-datamodel-rule"),
            "the refusal is not on its row: {text}"
        );
        assert!(
            text.contains(said),
            "the refusal does not say {said:?}: {text}"
        );
    }
}

/// SCE_FORGE.md §3.4, "Typing convention": a string stands where bytes are
/// declared, as its UTF-8 bytes, held to the field's bound as a byte string
/// is. A string variable, a string field of a record, a join of the two and a
/// literal, one of them past ASCII, each supply the request's byte string of
/// 32 bytes on every backend. Red if the judge holds a byte-string field to
/// byte strings alone (`request_scalar_value`), or a backend has no spelling of
/// a text's bytes (`StaticTarget::wire_text_bytes`).
#[test]
fn a_string_stands_as_the_bytes_of_a_byte_string_field_on_every_backend() {
    for key in [
        "label",
        "pending.whole",
        "label + pending.half",
        "'license_key'",
        "'cl\u{e9}'",
    ] {
        let accepted = held_doc("pending.whole", key);
        for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
            let (ok, text) = check(&["-l", language], &accepted);
            assert!(
                ok,
                "{language} refused the string `{key}` for a byte string of 32 bytes: {text}"
            );
        }
    }
}

/// A string past the bytes its field holds is refused, naming the UTF-8 bytes
/// its type bounds it to and the bytes the field holds. A literal is counted in
/// its UTF-8 bytes and not in its characters: seventeen `é` are thirty-four
/// bytes, which a field of 32 does not hold. Red if a string is held to a
/// byte-string field by no bound, or a literal by its characters.
#[test]
fn a_string_past_the_bytes_of_its_field_is_refused_naming_both_bounds() {
    let seventeen = format!("'{}'", "\u{e9}".repeat(17));
    for (key, code, said) in [
        (
            "pending.lengthy",
            "scxml/static-datamodel-rule",
            "`pending.lengthy` holds up to 40 bytes, past the 32 the field holds",
        ),
        (
            "label + pending.whole",
            "scxml/static-datamodel-rule",
            "`label + pending.whole` holds up to 40 bytes, past the 32 the field holds",
        ),
        (
            seventeen.as_str(),
            "validation/typed-invoke-request",
            "is 34 UTF-8 bytes, past the 32 bytes 'key' declares",
        ),
    ] {
        let document = held_doc("pending.whole", key);
        let (ok, text) = check(&[], &document);
        assert!(
            !ok,
            "a string past its field's bytes was accepted: {document}"
        );
        assert!(
            text.contains(code) && text.contains(said),
            "the refusal of `{key}` is not {code} saying {said:?}: {text}"
        );
    }
}

/// A byte string never stands where a string is declared: not every byte
/// string is UTF-8 text, so taking one as a text is a narrowing, refused where
/// it is written whatever its bound. Red if the judge lets bytes into a text
/// field the way it lets a text into a byte-string field.
#[test]
fn a_byte_string_is_refused_where_a_string_is_declared() {
    let document = held_doc("pending.key", "pending.key");
    let (ok, text) = check(&[], &document);
    assert!(!ok, "a byte string was taken for a text: {document}");
    assert!(
        text.contains("scxml/static-datamodel-rule")
            && text.contains("not every byte string is UTF-8 text"),
        "the refusal does not say why a byte string is no text: {text}"
    );
}
