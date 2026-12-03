// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A byte string is written as text by two standard algorithms
//! (docs/adr/0186): `sce:std/text/base64url_32`, its base64url text without
//! padding (RFC 4648 section 5), and `sce:std/text/hex_32`, its lower-case hex
//! text, each of a byte string of at most 32 bytes, the size of the tag
//! `sce-host-mac` answers.
//!
//! * Each is proved: it declares no failure, and Rust writes it into the
//!   caller's text of the return's bound, each character a proved code point.
//! * A Rust statechart takes the text of its 32-byte tag into a variable of
//!   the text's bound, and a variable one byte shorter is refused.
//! * Both are compiled and run: RFC 4648 section 10's vectors and a 32-byte
//!   tag are written, and a byte string past the bound is refused, not cut.
//!
//! The cases of the numerical conformance harness (`base64url_32`, `hex_32` in
//! `tests/forge/conformance/fixtures.json`) hold the texts to an independent
//! model on every backend that builds a text in a buffer.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

/// The Rust unit of the standard document `stdlib/text/<name>.scxml`.
fn rust_unit(name: &str) -> String {
    let path = repo_root()
        .join("stdlib/text")
        .join(format!("{name}.scxml"));
    let output =
        sce_build::compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{name} does not generate on Rust: {}", e.error));
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(name))
        .unwrap_or_else(|| panic!("{name}: no Rust unit named for it"))
        .1
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Each document writes its text into the caller's `SceString` of the bound of
/// the text of 32 bytes, 43 and 64, and answers only whether it fit: it
/// declares no failure of its own, and each character is appended by the
/// proved conversion, whose fallback the proof leaves unreached. A body whose
/// index or code point the range analysis did not prove would be refused
/// before it generated.
#[test]
fn each_encoding_is_proved_and_written_into_the_callers_text() {
    for (name, bound) in [("base64url_32", 43), ("hex_32", 64)] {
        let source = rust_unit(name);
        let code = compact(&source);
        for held in [
            format!(
                "out:&mut::sce_portable_bytes::SceString<{bound},SceStorage>)\
                 ->Result<(),CapacityExceeded>"
            ),
            "&[u8]".to_string(),
            ".unwrap_or(char::REPLACEMENT_CHARACTER))?;".to_string(),
        ] {
            assert!(
                code.contains(&held),
                "{name}: no `{held}` in the algorithm:\n{source}"
            );
        }
        assert!(
            !code.contains("AlgorithmError"),
            "{name} declares no failure of its own:\n{source}"
        );
    }
}

/// A statechart that holds the 32-byte tag `sce-host-mac` answers and the
/// texts of a header: each text taken by an `<assign>` of the call.
fn tag_statechart(signature: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="signer" initial="idle">
  <sce:import kind="algorithm" src="sce:std/text/base64url_32.scxml" as="Base64url"/>
  <sce:import kind="algorithm" src="sce:std/text/hex_32.scxml" as="Hex"/>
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
        "&(self.tag)",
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

/// What the program prints: the base64url texts of "", "f", "foobar" (RFC 4648
/// section 10), of FB FF BF (the two URL-safe characters) and of the tag; the
/// hex texts of "foobar" and of the tag; and whether a byte string of 33 bytes
/// is refused by each.
const EXPECTED_RUN: &str = "|Zg|Zm9vYmFy|-_-_|W9zBRr9gdU5qBCQmCJV1x1oAPwidJzmDnexYuWTsOEM|\
                            666f6f626172|\
                            5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843|\
                            true|true";

/// Both documents are compiled and run: a caller holds the text in storage of
/// its own choosing and reads what was written there, and a byte string past
/// the bound fails the call rather than giving a cut text. The tag is the
/// HMAC-SHA-256 of RFC 4231 test case 2.
#[test]
fn the_texts_written_are_rfc_4648s_and_a_longer_byte_string_is_refused() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let base64url = rust_unit("base64url_32");
    let hex = rust_unit("hex_32");
    let dir = scratch("rs");
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod base64url {{\n{base64url}\n}}\n\
             mod hex {{\n{hex}\n}}\n\
             type Text<const M: usize> = ::sce_portable_bytes::SceString<M, ::sce_portable_bytes::Inline>;\n\
             const TAG: [u8; 32] = [0x5b, 0xdc, 0xc1, 0x46, 0xbf, 0x60, 0x75, 0x4e, 0x6a, 0x04, 0x24, 0x26, 0x08, 0x95, 0x75, 0xc7, 0x5a, 0x00, 0x3f, 0x08, 0x9d, 0x27, 0x39, 0x83, 0x9d, 0xec, 0x58, 0xb9, 0x64, 0xec, 0x38, 0x43];\n\
             fn url(data: &[u8]) -> Text<43> {{\n\
             \x20   let mut out = Text::<43>::new();\n\
             \x20   base64url::base64url_32(data, &mut out).expect(\"the text fits its bound\");\n\
             \x20   out\n\
             }}\n\
             fn digits(data: &[u8]) -> Text<64> {{\n\
             \x20   let mut out = Text::<64>::new();\n\
             \x20   hex::hex_32(data, &mut out).expect(\"the text fits its bound\");\n\
             \x20   out\n\
             }}\n\
             fn main() {{\n\
             \x20   let long = [0x5au8; 33];\n\
             \x20   let refused_url = base64url::base64url_32(&long, &mut Text::<43>::new()).is_err();\n\
             \x20   let refused_hex = hex::hex_32(&long, &mut Text::<64>::new()).is_err();\n\
             \x20   println!(\n\
             \x20       \"{{}}|{{}}|{{}}|{{}}|{{}}|{{}}|{{}}|{{}}|{{}}\",\n\
             \x20       url(b\"\"), url(b\"f\"), url(b\"foobar\"), url(&[0xfb, 0xff, 0xbf]), url(&TAG),\n\
             \x20       digits(b\"foobar\"), digits(&TAG), refused_url, refused_hex\n\
             \x20   );\n\
             }}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new("rustc");
    compile
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&dir.join("runtime")))
        .current_dir(&dir);
    run(compile, "rustc");
    let mut probe = Command::new(dir.join("probe"));
    probe.current_dir(&dir);
    let printed = run(probe, "the compiled Rust probe");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(printed, EXPECTED_RUN, "the texts written are RFC 4648's");
}

/// Run `command` and return its standard output, or fail with what it said.
fn run(mut command: Command, what: &str) -> String {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn scratch(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sce-text-encoding-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch folder");
    dir
}

fn tool_present(tool: &str, flag: &str) -> bool {
    let present = Command::new(tool)
        .arg(flag)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !present {
        assert!(
            std::env::var_os("SCE_REQUIRE_ALL_COMPILERS").is_none(),
            "{tool} is required (SCE_REQUIRE_ALL_COMPILERS is set) and is absent"
        );
        eprintln!("not run: {tool} is not installed here");
    }
    present
}
