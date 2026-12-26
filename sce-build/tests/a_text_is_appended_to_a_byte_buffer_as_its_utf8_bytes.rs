// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text appended to a byte buffer appends its UTF-8 bytes (docs/adr/0187,
//! D1; SCE_FORGE.md §4.12, "byte-buffer-build"): the bytes `len` of the text
//! counts, on every backend and in the Interpreter, so a body frames a text by
//! its length and its bytes as it frames a byte string.
//!
//! * Each backend generates the append from the text's own encoding: the
//!   spelling is pinned here, and what it appends is held by the conformance
//!   cases of `algorithm_fingerprint_input`, which every lane replays.
//! * A wider integer is still refused, and the refusal names the three types a
//!   byte buffer takes.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// An algorithm named `name` whose signature is `signature` and whose body is
/// `body`.
fn algorithm(name: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>
    {signature}
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// A literal text and a text parameter, each appended whole to the byte
/// buffer the algorithm returns. The parameter's 14 bytes and the literal's
/// two fill the 16 the buffer holds, so every append is proven within it and
/// the algorithm declares no may-fail (SCE_FORGE.md §4.12).
fn framed() -> String {
    algorithm(
        "framed",
        r#"<sce:param name="label" type="string[14]"/>
    <sce:return type="bytes[16]"/>"#,
        r#"<sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="'K-'"/>
    <sce:append target="out" expr="label"/>
    <sce:return expr="out"/>"#,
    )
}

/// A directory that holds `document` as `<name>.scxml`, and its path.
fn written(name: &str, document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(&path, document).expect("write the document");
    (dir, path)
}

/// What `language` generates for the document at `path`. Go is handed the module
/// path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// Every file `language` generates for `document`, joined, with no whitespace.
fn compact_unit(name: &str, document: &str, language: Language) -> String {
    let (_dir, path) = written(name, document);
    let output = generated(&path, language).unwrap_or_else(|e| {
        panic!(
            "{name} does not generate on {}: {}",
            language.canonical_name(),
            e.error
        )
    });
    output
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Each backend appends a text's UTF-8 bytes to a byte buffer from the
/// encoding its text is held in, or encodes it to: Rust and C++ read the
/// bytes of their UTF-8 strings (C++ in the runtime's append, which is one that
/// is proven to find room in this algorithm), C11 the text to the zero that ends it, Go
/// spreads its string's bytes, and Python, Kotlin and Swift encode theirs.
/// Rust reads the text as a `string` parameter is lent one, a name sliced
/// whole (`&label[..]`) and a literal as the `&str` it is.
#[test]
fn each_backend_appends_a_texts_utf8_bytes() {
    let document = framed();
    for &(language, held) in &[
        (
            Language::Rust,
            &[
                "out.extend_from_slice(str::as_bytes(&(\"K-\")))?;",
                "out.extend_from_slice(str::as_bytes(&(&label[..])))?;",
            ][..],
        ),
        (
            Language::Cpp,
            &[
                "::SCE::Forge::OwnedBytes<16,::SCE::Forge::Inline>out{};",
                "SCE::Forge::Proven::appendText(out,label);",
                "returnout;",
            ][..],
        ),
        (
            Language::C11,
            &[
                "constchar*__src=label;",
                "for(;*__src!='\\0';++__src)",
                "=(uint8_t)*__src;",
            ][..],
        ),
        (Language::Go, &["out=append(out,(label)...)"][..]),
        (
            Language::Python,
            &[
                "out.extend((\"K-\").encode(\"utf-8\"))",
                "out.extend((label).encode(\"utf-8\"))",
            ][..],
        ),
        (
            Language::Kotlin,
            &[
                "out.addAll((\"K-\").encodeToByteArray())",
                "out.addAll((label).encodeToByteArray())",
            ][..],
        ),
        (
            Language::Swift,
            &["out.append(contentsOf:(label).utf8)"][..],
        ),
    ] {
        let code = compact_unit("framed", &document, language);
        for spelling in held {
            assert!(
                code.contains(spelling),
                "{}: no `{spelling}` in the algorithm:\n{code}",
                language.canonical_name()
            );
        }
    }
}

/// The Interpreter holds a byte string as an array of numbers, so a text is
/// appended as the array of its UTF-8 bytes, through the one encoder its
/// library writes beside the one that counts them.
#[test]
fn the_interpreter_appends_a_texts_utf8_bytes() {
    let (_dir, path) = written("framed", &framed());
    let lowered = lower_algorithm_document(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the Interpreter refused framed: {}", e.error));
    let code: String = lowered
        .install
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(
        code.contains("out=$SceStatic.extend(out,16,$SceStatic.utf8Bytes('K-'));"),
        "the literal is appended as its UTF-8 bytes:\n{}",
        lowered.install
    );
    assert!(
        code.contains("out=$SceStatic.extend(out,16,$SceStatic.utf8Bytes(label));"),
        "the parameter is appended as its UTF-8 bytes:\n{}",
        lowered.install
    );
}

/// A byte buffer takes a byte, a byte string or a text; a `uint16` is still
/// refused on every backend, and the refusal names the three.
#[test]
fn a_byte_buffer_refuses_a_wider_integer_naming_what_it_takes() {
    let document = algorithm(
        "wide",
        r#"<sce:param name="n" type="uint16"/>
    <sce:return type="bytes[4]"/>"#,
        r#"<sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>"#,
    );
    let (_dir, path) = written("wide", &document);
    for &language in Language::ALL {
        let refusal = match generated(&path, language) {
            Ok(_) => panic!("wide generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::AlgorithmAppendTypeMismatch),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(
            why.contains("expr must be uint8 or bytes or string, got uint16"),
            "{}: {why}",
            language.canonical_name()
        );
    }
}
