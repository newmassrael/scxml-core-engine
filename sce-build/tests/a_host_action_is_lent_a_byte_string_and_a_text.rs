// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host action's argument of a byte string or a text, under
//! `datamodel="sce-static"`, reaches the method in the type the method declares for
//! it, whatever expression gives it (`forge::expr::transpile_host_argument`): a Rust
//! method takes `&[u8]` and `&str`, so the machine lends each value it holds; a
//! C11 method takes a byte string as its pointer and its length, so the machine
//! holds the value's view and hands its two parts; a C++ method takes a
//! `std::string_view` and a `Span<const std::uint8_t>`, which every value the
//! machine holds converts to, so a conditional is of one type before it is handed.
//!
//! The document is `static_host_bytes.scxml`, which the Rust lane compiles and runs
//! with every fixture of its directory (`backends/rust/tests/tests/static_datamodel.rs`)
//! and the C11 lane with `test_static_host_call.c`; this file holds what the
//! generator writes, so a regression is named before anything is compiled.
//!
//! # What was wrong
//!
//! Measured in the code on 2026-12-07: a `bytes[8]` variable handed to a Rust
//! method of `frame: &[u8]` was written `self.actions.tx_frame(self.can_id,
//! self.out)`, the machine's `BoundedList<u8, 8, _>` by value, and a `string[N]`
//! variable its `SceString<N, _>` by value where `&str` is declared: `E0308` once
//! per call. A C11 method declares a byte string as two parameters and was handed
//! one value. `sce-codegen check` accepted the document, as it should: the
//! document is sound, and the generator must write code that builds for every
//! document `check` accepts. And a conditional of two byte strings had no type
//! (`forge::expr`'s `join_branches` joined two texts and no two byte strings),
//! so every target refused it as an argument, for a read of `_event.data` it does
//! not make.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The document: `txFrame(canId, frame)` handed a byte string from a variable, a
/// record's field, a conditional and the event's payload, and `showLabel(label)` a
/// text from a variable and a conditional of it and a literal.
fn document() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel/static_host_bytes.scxml")
}

/// The text of every file `sce-codegen generate -l <language>` writes for the
/// document, which it must generate.
fn generated(language: &str) -> String {
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", language])
        .arg(document())
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "{language} generates the document:\n{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let mut written = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            written.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            written.push('\n');
        }
    }
    written
}

/// What follows each occurrence of `call` in `written`, up to the end of its line.
fn arguments_after<'w>(written: &'w str, call: &str) -> Vec<&'w str> {
    written
        .match_indices(call)
        .map(|(at, _)| {
            let rest = &written[at + call.len()..];
            rest.split('\n').next().unwrap_or(rest)
        })
        .collect()
}

/// A conditional of two byte strings is a byte string, the type the method
/// declares; one whose branches are of two types is refused by what its branches
/// are, and not for a read of `_event.data` it does not make.
#[test]
fn a_conditional_of_two_types_is_refused_by_its_branches() {
    let dir = tempdir().expect("tempdir");
    let document = dir.path().join("mixed_branches.scxml");
    std::fs::write(
        &document,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="mixed_branches">
  <datamodel>
    <data id="canId" sce:type="uint16" expr="7"/>
    <data id="outgoing" sce:type="bytes[8]" expr="'ab'"/>
    <data id="useLast" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="idle">
    <transition event="choice" type="internal">
      <sce:action name="txFrame" effect="notice">
        <sce:arg name="frame" expr="useLast ? outgoing : canId"/>
      </sce:action>
    </transition>
  </state>
</scxml>
"#,
    )
    .expect("write the document");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust"])
        .arg(&document)
        .arg("-o")
        .arg(dir.path().join("out"))
        .output()
        .expect("invoke sce-codegen");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(!out.status.success(), "the document is refused:\n{said}");
    assert!(
        said.contains("its branches `outgoing` and `canId` are bytes and uint16"),
        "the refusal names the two branches and their types:\n{said}"
    );
    assert!(
        !said.contains("_event.data"),
        "the refusal names no read the argument does not make:\n{said}"
    );
}

/// Rust: the method takes `&[u8]` and `&str`, and every call lends the value, the
/// conditional arm by arm, never the machine's own field by value.
#[test]
fn rust_lends_a_byte_string_and_a_text_as_the_slice_the_method_takes() {
    let rust = generated("rust");
    for declared in [
        "fn tx_frame(&mut self, can_id: u16, frame: &[u8]);",
        "fn show_label(&mut self, label: &str);",
    ] {
        assert!(
            rust.contains(declared),
            "the trait declares `{declared}`:\n{rust}"
        );
    }
    for lent in [
        "self.actions.tx_frame(self.v_can_id, &self.v_outgoing[..])",
        "self.actions.tx_frame(self.v_can_id, &self.v_last.frame[..])",
        "self.actions.tx_frame(self.v_can_id, if self.v_use_last { &self.v_last.frame[..] } else { &self.v_outgoing[..] })",
        "self.actions.show_label(&self.v_label[..])",
        "self.actions.show_label(if self.v_use_last { &self.v_label[..] } else { \"none\" })",
    ] {
        assert!(rust.contains(lent), "the machine calls `{lent}`:\n{rust}");
    }
    // The payload's field too, however the payload is spelled: each of the four
    // calls is handed a borrow or a conditional of borrows.
    let frames = arguments_after(&rust, "self.actions.tx_frame(self.v_can_id, ");
    assert!(frames.len() >= 4, "four calls of tx_frame:\n{rust}");
    for frame in frames {
        assert!(
            frame.starts_with('&') || frame.starts_with("if "),
            "a byte string is lent, not moved: `{frame}`"
        );
    }
}

/// C++: the method takes a `std::string_view` and a `Span<const std::uint8_t>`
/// (docs/adr/0086, section 16.12). A variable is handed as it is held, and converts
/// to either; so is a conditional of two byte strings of one bound. A conditional of
/// a text and a literal is made of two views, since C++ finds no type the
/// `OwnedText` of a bound and a `const char *` share: each stands past the call,
/// so nothing is copied.
#[test]
fn cpp_hands_a_conditional_of_a_text_and_a_literal_as_one_type() {
    let cpp = generated("cpp");
    for call in [
        "SCE::Forge::Span<const std::uint8_t> frame) = 0;",
        "std::string_view label) = 0;",
        "v_label)",
        "v_use_last ? std::string_view(v_label) : std::string_view(\"none\"))",
        "v_use_last ? v_last.frame : v_outgoing)",
    ] {
        assert!(
            cpp.contains(call),
            "the machine calls with `{call}`:\n{cpp}"
        );
    }
}

/// C11: the member takes a byte string as its pointer and its length, and each call
/// holds the value's view in a local and hands its two parts; a call of a text alone
/// is the call as it was.
#[test]
fn c11_hands_a_byte_string_as_the_pointer_and_length_of_its_view() {
    let c = generated("c11");
    for declared in [
        "void (*tx_frame)(void *sce_user_data, uint16_t can_id, const uint8_t *frame, size_t frame_len);",
        "void (*show_label)(void *sce_user_data, const char *label);",
    ] {
        assert!(c.contains(declared), "the table declares `{declared}`:\n{c}");
    }
    let calls = arguments_after(&c, "sm->actions.tx_frame(sm->actions.user_data");
    assert!(calls.len() >= 4, "four calls of tx_frame:\n{c}");
    for call in &calls {
        assert!(
            call.starts_with(", sce_arg0, sce_arg1.data, sce_arg1.len);"),
            "the view's two parts are handed: `{call}`"
        );
    }
    assert_eq!(
        c.matches("sce_forge_bytes_view_t sce_arg1 = ").count(),
        calls.len(),
        "each call holds its byte string's view once:\n{c}"
    );
    assert!(
        !c.contains("const uint8_t * sce_arg"),
        "no byte string is held as a bare pointer, whose length would be lost:\n{c}"
    );
}

/// C11: a payload's byte string is read as the typed view of its array and its
/// length, so the call holds that view as it is and does not wrap it in a second
/// one. The payload is the struct the data of the event being processed points
/// at (docs/adr/0124, amendment of 2026-12-08).
#[test]
fn c11_hands_a_payload_byte_string_on_as_the_view_it_is_read_as() {
    let c = generated("c11");
    let payload = "(*sm->event_data.as.framed_taken)";
    let held = format!(
        "sce_forge_bytes_view_t sce_arg1 = (sce_forge_bytes_view_t){{ (const uint8_t *){payload}.frame, {payload}.frame_len }};"
    );
    assert!(
        c.contains(&held),
        "the payload's view is held once, `{held}`:\n{c}"
    );
    assert!(
        !c.contains("(sce_forge_bytes_view_t){ (sce_forge_bytes_view_t)"),
        "no view is wrapped in another:\n{c}"
    );
}
