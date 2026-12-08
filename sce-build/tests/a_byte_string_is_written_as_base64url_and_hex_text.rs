// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust statechart writes the 32-byte tag `sce-host-mac` answers as the
//! base64url and the lower-case hex text of a header (docs/adr/0186), through
//! the instances at N = 32 of the standard generics `sce:std/text/base64url`
//! and `sce:std/text/hex` (docs/adr/0192, D5), which its imports name.
//!
//! * The statechart lends its tag to each instance and takes each text into a
//!   variable of the text's bound, 43 and 64, the bounds the instances'
//!   returns evaluate to.
//! * A variable one byte shorter than the text of 32 bytes is refused, naming
//!   both bounds.
//!
//! What the instances write, at every bound and against RFC 4648 section 10,
//! is held by `a_byte_string_is_written_as_text_by_a_generic_over_its_bound.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A statechart that holds the 32-byte tag `sce-host-mac` answers and the
/// texts of a header: each text taken by an `<assign>` of the call of the
/// instance its import names at N = 32.
fn tag_statechart(signature: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="signer" initial="idle">
  <sce:import kind="algorithm" src="sce:std/text/base64url.scxml" as="Base64url">
    <sce:bound-arg name="N" bound="32"/>
  </sce:import>
  <sce:import kind="algorithm" src="sce:std/text/hex.scxml" as="Hex">
    <sce:bound-arg name="N" bound="32"/>
  </sce:import>
  <datamodel>
    <data id="tag" sce:type="bytes[32]" expr="''"/>
    {signature}
    <data id="digits" sce:type="string[64]" expr="''"/>
  </datamodel>
  <state id="idle">
    <transition event="signed">
      <assign location="signature" expr="Base64url(tag)"/>
      <assign location="digits" expr="Hex(tag)"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// `sce-codegen --error-format=json <args…> <statechart>` on `statechart`,
/// written in a directory of its own; `-o` a directory of its own where
/// `out_dir` is given. Returns `(exit_ok, stderr + stdout)`.
fn run_codegen(statechart: &str, args: &[&str], out_dir: Option<&Path>) -> (bool, String) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("signer.scxml");
    std::fs::write(&path, statechart).expect("write the statechart");
    let mut command = Command::new(sce_codegen_bin());
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path);
    if let Some(out_dir) = out_dir {
        command.arg("-o").arg(out_dir);
    }
    let out = command.output().expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// Every `.rs` file under `dir`, appended to `into`.
fn rust_files(dir: &Path, into: &mut String) {
    for entry in std::fs::read_dir(dir).expect("read the output directory") {
        let path = entry.expect("an entry of the output directory").path();
        if path.is_dir() {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            into.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
}

/// A Rust statechart lends its 32-byte tag to each document and takes each
/// text into a variable of the text's bound, the store a text the build proves
/// fits takes (docs/adr/0184, D1 and D2).
#[test]
fn a_rust_statechart_writes_its_tag_as_header_text() {
    let out_dir = tempfile::tempdir().expect("an output directory");
    let statechart = tag_statechart(r#"<data id="signature" sce:type="string[43]" expr="''"/>"#);
    let (ok, out) = run_codegen(
        &statechart,
        &["generate", "-l", "rust"],
        Some(out_dir.path()),
    );
    assert!(ok, "Rust writes the tag as text:\n{out}");
    let mut code = String::new();
    rust_files(out_dir.path(), &mut code);
    let code = compact(&code);
    for held in [
        "&(self.v_tag)",
        "SceString::<43,SceStorage>::within::<43>(",
        "SceString::<64,SceStorage>::within::<64>(",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the Rust of the statechart:\n{code}"
        );
    }
}

/// The text of 32 bytes is 43 characters, so a variable of 42 is refused where
/// the document is built, naming both bounds.
#[test]
fn a_variable_shorter_than_the_text_of_32_bytes_is_refused() {
    let statechart = tag_statechart(r#"<data id="signature" sce:type="string[42]" expr="''"/>"#);
    let (ok, out) = run_codegen(&statechart, &["check", "-l", "rust"], None);
    assert!(!ok, "the checker refuses a variable of 42:\n{out}");
    assert!(
        out.contains(
            "`Base64url` may return a text of 43 bytes, and `signature` holds at most 42: \
             declare it at least 43"
        ),
        "the refusal names both bounds:\n{out}"
    );
}
