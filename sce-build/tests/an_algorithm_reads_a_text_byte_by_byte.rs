// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm reads a text byte by byte: `text[i]` is the `uint8` at `i` of
//! the text's UTF-8, the bytes `len(text)` counts (docs/adr/0187, D1), read
//! through the byte view a text handed to a byte string parameter is read
//! through, and checked or proved as any index is. It is what a decoder of a
//! text reads (`sce:std/text/base64url_bytes`, docs/adr/0192, D5).
//!
//! * Rust serves it: an index proved below the text's length is printed
//!   through the proved read of `str::as_bytes`, and the compiled algorithm
//!   reads bytes, not characters.
//! * Every other lane that generates algorithms, and the Interpreter, refuse
//!   the read by name where its expression is lowered
//!   (`codegen_matrix::ALGORITHM_TEXT_BYTE_READ_BACKENDS`).

mod common;

use std::path::PathBuf;
use std::process::Command;

use sce_build::forge::codegen_matrix::{emitting_in_part, ALGORITHM_TEXT_BYTE_READ_BACKENDS};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::Language;
use sce_build::{check_forge_files, compile_forge_file, ForgeCompileOptions};

/// Whether `text` holds the byte `byte` anywhere in its UTF-8: each byte read
/// at an index below the length `len` counts, so every read is proved and the
/// algorithm declares no failure.
const HOLDS_BYTE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="holds_byte" version="1.0">
  <sce:signature>
    <sce:param name="text" type="string[256]"/>
    <sce:param name="byte" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:var name="n" type="uint32" init="len(text)"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:var name="found" type="bool" init="false"/>
    <sce:while cond="i &lt; n" max-iter="256">
      <sce:if cond="text[i] === byte">
        <sce:assign target="found" expr="true"/>
      </sce:if>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="found"/>
  </sce:body>
</scxml>
"#;

/// The document, written into a directory of its own.
fn written() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("holds_byte.scxml");
    std::fs::write(&path, HOLDS_BYTE).expect("write the algorithm");
    (dir, path)
}

fn options_for(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    // Go names every import by its module path.
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/consumer/generated".to_string());
    }
    options
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The words a lane's refusal of the read names it by.
fn refusal_on(lane: &str) -> String {
    format!("a byte of a text read at an index, on the {lane} lane")
}

/// Rust prints the read through the proved read of the text's bytes: the
/// interval analysis relates `i` to the length of the text it indexes, the
/// length of the byte view the text is read through.
#[test]
fn rust_reads_a_byte_of_the_text_through_its_bytes() {
    let (_dir, path) = written();
    let output = compile_forge_file(&path, Language::Rust, &[], &options_for(Language::Rust))
        .unwrap_or_else(|e| panic!("Rust reads a text byte by byte: {}", e.error));
    let source = output
        .files
        .iter()
        .find(|(file, _)| file.ends_with(".rs"))
        .map(|(_, text)| text.clone())
        .expect("a Rust unit");
    let code = compact(&source);
    assert!(
        code.contains("proven::at(&text.as_bytes(),"),
        "the read is the proved read of the text's bytes:\n{source}"
    );
    assert!(
        !code.contains("AlgorithmError"),
        "the algorithm declares no failure:\n{source}"
    );
}

/// Every lane that generates algorithms and does not read a byte of a text
/// refuses the read by name, and so does the Interpreter; a lane that joins
/// `ALGORITHM_TEXT_BYTE_READ_BACKENDS` is held to the read the day it joins.
#[test]
fn every_other_lane_refuses_the_read_by_name() {
    let (_dir, path) = written();
    let mut failures = Vec::new();
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let name = language.canonical_name();
        let check = check_forge_files(
            std::slice::from_ref(&path),
            language,
            &[],
            &options_for(language),
        )
        .remove(0);
        let said: Vec<&str> = check
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .collect();
        let served = ALGORITHM_TEXT_BYTE_READ_BACKENDS.contains(&language);
        match (served, check.passed()) {
            (true, true) => {}
            (true, false) => failures.push(format!("{name}: refused: {}", said.join("; "))),
            (false, _) => {
                if !said
                    .iter()
                    .any(|message| message.contains(&refusal_on(name)))
                {
                    failures.push(format!(
                        "{name}: the read is not refused by name: {}",
                        said.join("; ")
                    ));
                }
            }
        }
    }
    match lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        Ok(_) => failures.push("interpreter: the read is lowered".to_string()),
        Err(refused) => {
            let said = refused.to_string();
            if !said.contains(&refusal_on("Interpreter")) {
                failures.push(format!("interpreter: not refused by name: {said}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The compiled algorithm reads bytes: `é` is the two bytes C3 A9 in UTF-8, so
/// the text "héllo" holds the byte C3 and "hello" does not, and no character of
/// either is the byte E9, the code point of `é`.
#[test]
fn the_compiled_algorithm_reads_the_bytes_of_the_text() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let (_dir, path) = written();
    let output = compile_forge_file(&path, Language::Rust, &[], &options_for(Language::Rust))
        .unwrap_or_else(|e| panic!("Rust reads a text byte by byte: {}", e.error));
    let unit = output
        .files
        .iter()
        .find(|(file, _)| file.ends_with(".rs"))
        .map(|(_, text)| text.clone())
        .expect("a Rust unit");
    let dir = scratch();
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod unit {{\n{unit}\n}}\n\
             fn main() {{\n\
             \x20   println!(\n\
             \x20       \"{{}}|{{}}|{{}}|{{}}\",\n\
             \x20       unit::holds_byte(\"h\\u{{e9}}llo\", 0xc3),\n\
             \x20       unit::holds_byte(\"hello\", 0xc3),\n\
             \x20       unit::holds_byte(\"h\\u{{e9}}llo\", 0xe9),\n\
             \x20       unit::holds_byte(\"\", 0x00)\n\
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
    assert_eq!(
        printed, "true|false|false|false",
        "the bytes of the text are read"
    );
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

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sce-text-bytes-{}", std::process::id()));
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
