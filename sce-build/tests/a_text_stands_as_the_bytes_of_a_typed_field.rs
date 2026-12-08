// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A text stands where bytes are declared, as its UTF-8 bytes (SCE_FORGE.md
//! §3.4, "Typing convention"), so under `datamodel="sce-static"` a text that
//! lands in a field of bytes crosses as the byte string of its UTF-8: the field
//! of a request `sce:request` types, and the field of the schema an event a
//! `<send>` sends is declared by. A byte string crosses as its Latin-1 text,
//! one character to a byte (docs/adr/0005, decision 2), so a text that crossed
//! as itself would be read back as its characters one to a byte, and `é` would
//! arrive as the one byte 0xE9 and not as the two bytes 0xC3 0xA9 of its UTF-8.
//!
//! Each case writes a statechart beside the schemas it imports, since the
//! aliases resolve through sibling files, the path the CLI takes, and reads
//! what the generator wrote.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::static_js::lower_file_set;
use tempfile::{tempdir, TempDir};

/// A request of a byte string of 32 bytes, as a request that asks for a keyed
/// digest names the message it is taken over.
const MAC_REQUEST: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="mac_request" sce:kind="event-schema" sce:event-name="mac.request">
  <datamodel>
    <data id="message" sce:type="bytes[32]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

const MAC_RESULT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="mac_result" sce:kind="event-schema" sce:event-name="mac.result">
  <datamodel>
    <data id="ok" sce:type="bool" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// An event that carries a byte string of 8 bytes.
const SEALED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="sealed_out" sce:kind="event-schema" sce:event-name="sealed.out">
  <datamodel>
    <data id="blob" sce:type="bytes[8]" sce:direction="in"/>
  </datamodel>
</scxml>"#;

/// The type the statecharts' host runs, declared to every build.
const HOST_TYPE: &str = "x-app-host";

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A statechart holding the text `label` of 24 bytes, whose invoke asks its
/// host with the record of one byte string, supplied by `message`.
fn request_doc(message: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="mac_request.scxml" as="MacRequest"/>
  <sce:import kind="event-schema" src="mac_result.scxml" as="MacResult"/>
  <datamodel>
    <data id="label" sce:type="string[24]" expr="'license_key'"/>
    <data id="finished" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="a">
    <transition event="go" target="b"/>
  </state>
  <state id="b">
    <invoke type="x-app-host" id="tag" sce:request="MacRequest" sce:result="MacResult">
      <param name="message" expr="{message}"/>
    </invoke>
    <transition event="done.invoke.tag" target="a">
      <assign location="finished" expr="_event.data.ok"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A statechart holding the text `name` of 8 bytes, which sends `sealed.out`
/// with `blob` supplied by `blob`.
fn send_doc(blob: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="sealed_out.scxml" as="SealedOut"/>
  <datamodel>
    <data id="name" sce:type="string[8]" expr="'ab'"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <send event="sealed.out">
        <param name="blob" expr="{blob}"/>
      </send>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A statechart holding the text `name` of 8 bytes and the record `last` of
/// the schema of `sealed.out`, whose byte string it writes from `value`.
fn record_doc(value: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="sealed_out.scxml" as="SealedOut"/>
  <datamodel>
    <data id="name" sce:type="string[8]" expr="'ab'"/>
    <data id="last" sce:type="record:SealedOut" sce:direction="out">
      <sce:set name="blob" expr="'cd'"/>
    </data>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="last.blob" expr="{value}"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A fresh directory holding `doc` as `probe.scxml` beside the schemas it
/// imports.
fn written(doc: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in [
        ("mac_request.scxml", MAC_REQUEST),
        ("mac_result.scxml", MAC_RESULT),
        ("sealed_out.scxml", SEALED),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    (dir, path)
}

/// `sce-codegen generate -l <language> --host-invoker x-app-host --no-format`
/// of `doc`: the text of every file it wrote named after the machine, `probe`,
/// as the generator spelled it (no formatter rewraps a line read below).
fn generate(language: &str, doc: &str) -> String {
    let (_dir, path) = written(doc);
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", language])
        .args(["--host-invoker", HOST_TYPE])
        .arg(&path)
        .arg("-o")
        .arg(out_dir.path())
        .arg("--no-format")
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "{language} refused the machine: {}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let mut text = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("the output directory") {
        let path = entry.expect("an entry").path();
        let of_machine = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().to_lowercase().contains("probe"));
        if path.is_file() && of_machine {
            text.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            text.push('\n');
        }
    }
    assert!(
        !text.is_empty(),
        "{language} wrote no file named after the machine: a test that read none would pass"
    );
    text
}

/// What the Rust machine writes a text in a field of bytes as: the payload
/// writer's text of the slice of its UTF-8, the byte string it stands for.
const RUST_TEXT_BYTES: [&str; 2] = [
    "::sce_rust_runtime::event_payload::bytes_as_payload_text((",
    ").as_bytes())",
];

/// The request's byte string supplied by a text variable crosses, on Rust, as
/// the byte string of the text's UTF-8. Red if the text crosses as itself
/// (`ScriptValue::String` of the text), which the host reads back one
/// character to a byte (`StaticTarget::wire_text_bytes` not asked).
#[test]
fn a_text_variable_crosses_a_request_as_its_utf8_bytes_on_rust() {
    let text = generate("rust", &request_doc("label"));
    for said in RUST_TEXT_BYTES {
        assert!(
            text.contains(said),
            "the machine holds no `{said}`:\n{text}"
        );
    }
}

/// A text literal past ASCII is written as the text of its UTF-8 bytes, one
/// character to a byte, the form a byte string's literal crosses in: `é` is
/// the two characters U+00C3 U+00A9. Red if the literal is written as itself,
/// which the host reads back as the one byte 0xE9.
#[test]
fn a_text_literal_crosses_a_request_as_its_utf8_bytes_on_rust() {
    let text = generate("rust", &request_doc("'cl\u{e9}'"));
    let bytes = "\"cl\u{c3}\u{a9}\"";
    assert!(
        text.contains(bytes),
        "the literal is not the text of its UTF-8 bytes:\n{text}"
    );
    assert!(
        !text.contains("\"cl\u{e9}\""),
        "the literal crosses as its characters:\n{text}"
    );
}

/// A text sent in the field of bytes of the event's schema crosses the same
/// way: the receiver reads the field as the byte string it is declared. Red if
/// a typed send's text crosses as itself, or the judge refuses it
/// (`SentValue::misfit` holding a byte-string field to byte strings alone).
#[test]
fn a_text_sent_in_a_field_of_bytes_crosses_as_its_utf8_bytes_on_rust() {
    let text = generate("rust", &send_doc("name"));
    for said in RUST_TEXT_BYTES {
        assert!(
            text.contains(said),
            "the machine holds no `{said}`:\n{text}"
        );
    }
}

/// The C++ machine spells the bytes through `SCE::Latin1Bytes`, which it
/// includes for them though it holds no byte string of its own. Red if the
/// include follows only the machine's own fields (`StaticLowering::wires_bytes`
/// not read), which leaves `SCE::Latin1Bytes::textOf` undeclared.
#[test]
fn the_cpp_machine_includes_what_spells_the_bytes_of_a_text() {
    let text = generate("cpp", &request_doc("label"));
    for said in [
        "#include \"common/Latin1Bytes.h\"",
        "SCE::Latin1Bytes::textOf([](const std::string &sceText) { return \
         std::vector<std::uint8_t>(sceText.begin(), sceText.end()); }(",
    ] {
        assert!(
            text.contains(said),
            "the machine holds no `{said}`:\n{text}"
        );
    }
}

/// A record's field of bytes written from a text holds the bytes of its UTF-8,
/// held to the field's bound, on Rust: the text is lent as the slice of its
/// UTF-8, which the field's own checked constructor copies. Red if the text
/// is refused where bytes are held (`TypeCtx::texts_stand_as_bytes` not set
/// for a statechart), or written as itself.
#[test]
fn a_text_written_to_a_field_of_bytes_holds_its_utf8_bytes_on_rust() {
    for value in ["name", "name + 'z'", "'cl\u{e9}'"] {
        let text = generate("rust", &record_doc(value));
        assert!(
            text.contains(".as_bytes()[..])?"),
            "`{value}` is not written as the bytes of its UTF-8:\n{text}"
        );
    }
}

/// The C machine lends the bytes of the text's buffer as their view, which the
/// field's place copies, and the C++ machine copies them into the vector a byte
/// string is: the one spelling a text crosses the wire in. Red if either
/// writes the text as itself, or the C view is read as a held byte string's
/// `{data, len}` (the call written twice).
#[test]
fn a_text_written_to_a_field_of_bytes_holds_its_utf8_bytes_on_c_and_cpp() {
    let c = generate("c", &record_doc("name"));
    assert!(
        c.contains("sce_forge_text_bytes("),
        "the C machine holds no `sce_forge_text_bytes(`:\n{c}"
    );
    // Each call stands whole: the view it answers is not taken apart into the
    // `.data` and `.len` of a byte string the machine holds.
    let read_whole = c.split("sce_forge_text_bytes(").skip(1).all(|rest| {
        let mut depth = 1;
        for (at, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return !rest[at + 1..].starts_with(".data");
                    }
                }
                _ => {}
            }
        }
        true
    });
    assert!(
        read_whole,
        "the C machine reads the view as a held byte string:\n{c}"
    );
    let cpp = generate("cpp", &record_doc("name"));
    let lambda = "std::vector<std::uint8_t>(sceText.begin(), sceText.end()); }(";
    assert!(
        cpp.contains(lambda),
        "the C++ machine holds no `{lambda}`:\n{cpp}"
    );
}

/// The Interpreter's library writes a text where a byte string is held as the
/// text of its UTF-8 bytes, one character to a byte, the form it holds a byte
/// string in. Red if the Interpreter is handed the text as it is.
#[test]
fn the_interpreter_holds_a_text_written_to_a_field_of_bytes_as_its_utf8_bytes() {
    for value in ["name", "'cl\u{e9}'"] {
        let (_dir, path) = written(&record_doc(value));
        let lowered = lower_file_set(path.to_str().expect("a UTF-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("`{value}` was refused: {refusal:?}"));
        let text = &lowered[0].text;
        assert!(
            text.contains("$SceStatic.textBytes("),
            "`{value}` is not held as the text of its UTF-8 bytes:\n{text}"
        );
    }
}

/// The Interpreter runs the document's own `<invoke>`, whose `<param>` is
/// rewritten to the library's text of the UTF-8 bytes, for a variable and for
/// a literal past ASCII alike. Red if the Interpreter is handed the text as it
/// is, which it would carry one character to a byte.
#[test]
fn the_interpreter_crosses_a_text_as_its_utf8_bytes() {
    for message in ["label", "'cl\u{e9}'"] {
        let (_dir, path) = written(&request_doc(message));
        let lowered = lower_file_set(path.to_str().expect("a UTF-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("`{message}` was refused: {refusal:?}"));
        let text = &lowered[0].text;
        assert!(
            text.contains("$SceStatic.textBytes("),
            "`{message}` is not written as the text of its UTF-8 bytes:\n{text}"
        );
    }
}
