// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm builds the text it returns forward in a text buffer
//! (docs/adr/0184, D3; SCE_FORGE.md §4.12, "text-buffer-build"): a `string[M]`
//! local that states no `init`, filled only by `<sce:append>`, each append a
//! whole text or the code point an unsigned integer names, encoded as UTF-8.
//!
//! * Rust builds it in the caller's destination: the generated text, and the
//!   text compiled and run.
//! * A code point is checked in a `may-fail` body and proved a Unicode scalar
//!   value in any other, which is refused where the proof fails.
//! * What the buffer takes, how it is written and read, and what is returned
//!   are judged before any backend is asked, or where Rust lowers the body.
//! * Every other backend refuses such an algorithm by name.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::ALGORITHM_TEXT_BUFFER_BACKENDS;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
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

/// A key of a prefix, a letter the range analysis proves in `A..Z`, a literal
/// code point of two UTF-8 bytes and, while the text is short, a mark: every
/// code point proved a scalar value, so the body need not declare `may-fail`.
fn key_of() -> String {
    algorithm(
        "key_of",
        r#"<sce:param name="b" type="uint8"/>
    <sce:return type="string[8]"/>"#,
        r#"<sce:var name="out" type="string[8]"/>
    <sce:append target="out" expr="'K-'"/>
    <sce:append target="out" expr="65 + (b % 26)"/>
    <sce:append target="out" expr="233"/>
    <sce:if cond="len(out) &lt; 6">
      <sce:append target="out" expr="'!'"/>
    </sce:if>
    <sce:return expr="out"/>"#,
    )
}

/// The text of the one code point `cp` names, in a body that declares
/// `may-fail` and so checks it.
fn point_of() -> String {
    algorithm(
        "point_of",
        r#"<sce:param name="cp" type="uint32"/>
    <sce:return type="string[4]" may-fail="true"/>"#,
        r#"<sce:var name="out" type="string[4]"/>
    <sce:append target="out" expr="cp"/>
    <sce:return expr="out"/>"#,
    )
}

/// An algorithm `name` that returns `string[8]` from a body that declares the text
/// buffer `out` and then runs `rest`, which returns it; `params` are its
/// parameters.
fn building(name: &str, params: &str, rest: &str) -> String {
    algorithm(
        name,
        &format!("{params}\n    <sce:return type=\"string[8]\"/>"),
        &format!("<sce:var name=\"out\" type=\"string[8]\"/>\n    {rest}"),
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

/// The Rust unit of `document`, named `name`.
fn rust_unit(name: &str, document: &str) -> String {
    let (_dir, path) = written(name, document);
    let output = generated(&path, Language::Rust)
        .unwrap_or_else(|e| panic!("{name} does not generate on Rust: {}", e.error));
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(name))
        .unwrap_or_else(|| panic!("{name}: no Rust unit named for it"))
        .1
}

/// The code of the first record the refusal of `document` on `language` carries, and
/// its text.
fn refused(name: &str, document: &str, language: Language) -> (DiagnosticCode, String) {
    let (_dir, path) = written(name, document);
    let err = match generated(&path, language) {
        Ok(_) => panic!("{name} generated on {}", language.canonical_name()),
        Err(refusal) => refusal,
    };
    let record = err.error.to_diagnostics().remove(0);
    (record.code, err.error.to_string())
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Rust takes the caller's destination as the buffer itself, a parameter of
/// its name, empties it where the body declares it, appends a text by
/// `try_push_str` and a proved code point by `try_push_char` with the fallback the
/// proof leaves unreached, and answers that the text was written.
#[test]
fn rust_builds_the_text_in_the_callers_destination() {
    let source = rust_unit("key_of", &key_of());
    let code = compact(&source);
    for held in [
        "out:&mut::sce_portable_bytes::SceString<8,SceStorage>)->Result<(),CapacityExceeded>",
        "out.clear();",
        "out.try_push_str(&(\"K-\"))?;",
        "out.try_push_char(char::from_u32(",
        ".unwrap_or(char::REPLACEMENT_CHARACTER))?;",
        "returnOk(());",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the algorithm:\n{source}"
        );
    }
    assert!(
        !code.contains("sce_text_out"),
        "the buffer is the destination, and no second one is taken:\n{source}"
    );
    assert!(
        !code.contains("OutOfRange"),
        "a body that is not may-fail checks no code point:\n{source}"
    );
}

/// A `may-fail` body checks the code point it appends and fails
/// `out-of-range` for one that is no scalar value; the failure is answered once.
#[test]
fn a_may_fail_body_checks_the_code_point_it_appends() {
    let source = rust_unit("point_of", &point_of());
    let code = compact(&source);
    for held in [
        "out:&mut::sce_portable_bytes::SceString<4,SceStorage>)\
         ->Result<(),sce_forge_runtime::algorithm::AlgorithmError>",
        "out.try_push_char(char::from_u32(",
        ".ok_or(sce_forge_runtime::algorithm::AlgorithmError::OutOfRange)?)?;",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the algorithm:\n{source}"
        );
    }
    assert!(
        !code.contains("REPLACEMENT_CHARACTER"),
        "a checked code point falls back on nothing:\n{source}"
    );
}

/// What the program prints: two keys, a code point of three UTF-8 bytes, and
/// whether a surrogate and a code point past its bound fail.
const EXPECTED_RUN: &str = "K-A\u{e9}! K-B\u{e9}! \u{20ac} true true";

/// Both algorithms are compiled and run: a caller holds the destination in
/// storage of its own choosing and reads the text built there; a surrogate is
/// refused, and so is a text past the bound, the character appended whole or
/// not at all.
#[test]
fn the_text_built_in_the_buffer_is_the_one_returned() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let key = rust_unit("key_of", &key_of());
    let point = rust_unit("point_of", &point_of());
    let dir = scratch("rs");
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod key {{\n{key}\n}}\n\
             mod point {{\n{point}\n}}\n\
             type Text<const M: usize> = ::sce_portable_bytes::SceString<M, ::sce_portable_bytes::Inline>;\n\
             fn key(b: u8) -> Text<8> {{\n\
             \x20   let mut out = Text::<8>::new();\n\
             \x20   key::key_of(b, &mut out).expect(\"the key fits its bound\");\n\
             \x20   out\n\
             }}\n\
             fn main() {{\n\
             \x20   let mut euro = Text::<4>::new();\n\
             \x20   assert!(point::point_of(0x20ac, &mut euro).is_ok());\n\
             \x20   let mut surrogate = Text::<4>::new();\n\
             \x20   let refused = point::point_of(0xd800, &mut surrogate).is_err() && surrogate.len() == 0;\n\
             \x20   let mut past = Text::<4>::new();\n\
             \x20   let beyond = point::point_of(0x11_0000, &mut past).is_err();\n\
             \x20   println!(\"{{}} {{}} {{}} {{}} {{}}\", key(0), key(27), euro, refused, beyond);\n\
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
    assert_eq!(printed, EXPECTED_RUN, "the text built is the one returned");
}

/// A body that does not declare `may-fail` appends only a code point the range
/// analysis proves a scalar value: a `uint32` it does not bound is refused as
/// an undeclared failure, as an index it does not prove in bounds is.
#[test]
fn an_unproved_code_point_is_refused_in_a_body_that_cannot_fail() {
    let document = building(
        "any_point",
        r#"<sce:param name="cp" type="uint32"/>"#,
        r#"<sce:append target="out" expr="cp"/>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("any_point", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::AlgorithmUndeclaredIntegerFailure),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("can append a code point that is no Unicode scalar value"),
        "{why}"
    );
}

/// A guard that bounds the code point below the surrogates is the proof the
/// body needs.
#[test]
fn a_guarded_code_point_is_proved_a_scalar_value() {
    let document = building(
        "low_point",
        r#"<sce:param name="cp" type="uint32"/>"#,
        r#"<sce:if cond="cp &lt; 55296">
      <sce:append target="out" expr="cp"/>
    </sce:if>
    <sce:return expr="out"/>"#,
    );
    let code = compact(&rust_unit("low_point", &document));
    assert!(
        code.contains(".unwrap_or(char::REPLACEMENT_CHARACTER))?;"),
        "the proved append generates:\n{code}"
    );
}

/// A text buffer takes a text or an unsigned integer of at most 32 bits; a
/// signed integer is refused, naming the four types it takes.
#[test]
fn a_text_buffer_refuses_what_is_neither_a_text_nor_a_code_point() {
    let document = building(
        "signed_point",
        r#"<sce:param name="n" type="int16"/>"#,
        r#"<sce:append target="out" expr="n"/>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("signed_point", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::AlgorithmAppendTypeMismatch),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("expr must be string or uint8 or uint16 or uint32, got int16"),
        "{why}"
    );
}

/// An `<sce:assign>` to the buffer would write it other than one whole text
/// or code point at a time, so it is refused before any backend is asked.
#[test]
fn an_assign_to_a_text_buffer_is_refused() {
    let document = building(
        "assigned",
        r#"<sce:param name="b" type="uint8"/>"#,
        r#"<sce:assign target="out" expr="'x'"/>
    <sce:return expr="out"/>"#,
    );
    for &language in Language::ALL {
        let (code, why) = refused("assigned", &document, language);
        assert!(
            matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
            "{language:?}: {code:?}: {why}"
        );
        assert!(
            why.contains("writes the text buffer 'out'"),
            "{language:?}: {why}"
        );
    }
}

/// One text buffer is the output, and a second has nothing to be.
#[test]
fn a_second_text_buffer_is_refused() {
    let document = building(
        "two_texts",
        r#"<sce:param name="b" type="uint8"/>"#,
        r#"<sce:var name="more" type="string[8]"/>
    <sce:append target="more" expr="'x'"/>
    <sce:append target="out" expr="'y'"/>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("two_texts", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::ValidationIncompatibleAttributes),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("string buffer 'more' beside the output buffer 'out'"),
        "{why}"
    );
}

/// The buffer's bound is the return's.
#[test]
fn a_text_buffer_of_another_bound_than_the_return_is_refused() {
    let document = algorithm(
        "short_buffer",
        r#"<sce:param name="b" type="uint8"/>
    <sce:return type="string[8]"/>"#,
        r#"<sce:var name="out" type="string[6]"/>
    <sce:append target="out" expr="'x'"/>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("short_buffer", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::ValidationInvalidAttribute),
        "{code:?}: {why}"
    );
    assert!(why.contains("'6'") && why.contains("8"), "{why}");
}

/// A body that builds its text in a buffer returns the buffer from every
/// return: a literal returned beside it is refused where Rust lowers it.
#[test]
fn a_return_of_another_text_than_the_buffer_is_refused() {
    let document = building(
        "literal_too",
        r#"<sce:param name="b" type="uint8"/>"#,
        r#"<sce:append target="out" expr="'x'"/>
    <sce:if cond="b &gt; 0">
      <sce:return expr="'none'"/>
    </sce:if>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("literal_too", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct),
        "{code:?}: {why}"
    );
    assert!(
        why.contains("a string return that is not the text buffer the body builds"),
        "{why}"
    );
}

/// The buffer is no text value: it is read back by `len(out)` alone, so a
/// comparison with it is refused.
#[test]
fn a_text_buffer_used_as_a_value_is_refused() {
    let document = building(
        "compared",
        r#"<sce:param name="b" type="uint8"/>"#,
        r#"<sce:append target="out" expr="'x'"/>
    <sce:if cond="out === 'x'">
      <sce:append target="out" expr="'y'"/>
    </sce:if>
    <sce:return expr="out"/>"#,
    );
    let (code, why) = refused("compared", &document, Language::Rust);
    assert!(
        matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct),
        "{code:?}: {why}"
    );
    assert!(why.contains("a text buffer the body is building"), "{why}");
}

/// Every backend either builds a text in a buffer, listed in
/// `ALGORITHM_TEXT_BUFFER_BACKENDS`, or refuses the algorithm by name, naming
/// the buffer.
#[test]
fn a_backend_that_builds_no_text_in_a_buffer_refuses_one_by_name() {
    let document = key_of();
    let (_dir, path) = written("key_of", &document);
    for &language in Language::ALL {
        let result = generated(&path, language);
        if ALGORITHM_TEXT_BUFFER_BACKENDS.contains(&language) {
            if let Err(refusal) = result {
                panic!(
                    "{language:?} builds a text in a buffer and refused key_of: {}",
                    refusal.error
                );
            }
            continue;
        }
        let lane = language.canonical_name();
        let (code, why) = refused("key_of", &document, language);
        assert!(
            matches!(code, DiagnosticCode::GenerateUnsupportedFeature),
            "{lane}: {code:?}: {why}"
        );
        assert!(
            why.contains(&format!(
                "algorithm 'key_of' builds its text in the text buffer `out`, and {lane} does \
                 not build a text in a buffer yet"
            )),
            "{lane}: {why}"
        );
    }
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
    let dir = std::env::temp_dir().join(format!("sce-text-buffer-{label}-{}", std::process::id()));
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
