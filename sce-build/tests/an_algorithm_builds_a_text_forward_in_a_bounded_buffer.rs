// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm builds the text it returns forward in a text buffer
//! (docs/adr/0184, D3; SCE_FORGE.md §4.12, "text-buffer-build"): a `string[M]`
//! local that states no `init`, filled only by `<sce:append>`, each append a
//! whole text or the code point an unsigned integer names, encoded as UTF-8.
//!
//! * Rust and C11 build it in the caller's destination: the generated text, and
//!   the text compiled and run, a code point of several bytes, one that is no
//!   scalar value and one past the bound among what is run.
//! * A code point is checked in a `may-fail` body and proved a Unicode scalar
//!   value in any other, which is refused where the proof fails.
//! * What the buffer takes, how it is written and read, and what is returned
//!   are judged before any backend is asked, or where Rust lowers the body.
//! * C++ builds it in a value of the body's own that holds the bound's room in
//!   itself, and answers it in a result: an append past the bound is a failure
//!   there as on Rust and C11 (docs/adr/0086, section 16.12).
//! * Go, Kotlin, Python and Swift build it in a buffer of the body's own, which
//!   could grow past the bound: the runtime is handed the bound with each append,
//!   and one past it is the same failure (docs/adr/0184, D1), answered beside the
//!   text whether or not the algorithm declares `may-fail`. The generated text of
//!   these five is pinned here, and each runtime's own tests hold how a code point
//!   is encoded and what an append past the bound leaves.
//! * Every backend builds such an algorithm, and none refuses it.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::ALGORITHM_TEXT_BUFFER_BACKENDS;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::toolchain;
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

/// The text of a code point appended twice to a buffer of five bytes, in a body
/// that declares `may-fail`: a code point of three UTF-8 bytes fits once, and the
/// second is the buffer's capacity failure, appended whole or not at all.
fn pair_of() -> String {
    algorithm(
        "pair_of",
        r#"<sce:param name="cp" type="uint32"/>
    <sce:return type="string[5]" may-fail="true"/>"#,
        r#"<sce:var name="out" type="string[5]"/>
    <sce:append target="out" expr="cp"/>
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

/// Every file `language` generates for `document`, named `name`, whose name ends
/// in `suffix`, one after the other.
fn unit(name: &str, document: &str, language: Language, suffix: &str) -> String {
    let (_dir, path) = written(name, document);
    let output = generated(&path, language).unwrap_or_else(|e| {
        panic!(
            "{name} does not generate on {}: {}",
            language.canonical_name(),
            e.error
        )
    });
    let text: String = output
        .files
        .into_iter()
        .filter(|(file, _)| file.ends_with(suffix))
        .map(|(_, text)| text)
        .collect();
    assert!(
        !text.is_empty(),
        "{name}: no {suffix} file generated on {}",
        language.canonical_name()
    );
    text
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
/// proof leaves unreached, and answers that the text was written. The body is
/// `key_of_into`, written against a part of a text its caller holds, and
/// `key_of` is that function over the whole of the caller's text
/// (docs/adr/0210, D8).
#[test]
fn rust_builds_the_text_in_the_callers_destination() {
    let source = rust_unit("key_of", &key_of());
    let code = compact(&source);
    for held in [
        "out:&mut::sce_forge_runtime::portable::SceString<8,SceStorage>)->Result<(),CapacityExceeded>",
        "pubfnkey_of<SceStorage:::sce_forge_runtime::portable::ListStorage>(b:u8,out:\
         &mut::sce_forge_runtime::portable::SceString<8,SceStorage>)->Result<(),CapacityExceeded>\
         {key_of_into(b,&mutout.destination())}",
        "pubfnkey_of_into<SceStorage:::sce_forge_runtime::portable::ListStorage,constSCE_ROOM:usize>(\
         b:u8,out:&mut::sce_forge_runtime::portable::TextDestination<'_,SCE_ROOM,SceStorage>)\
         ->Result<(),CapacityExceeded>{",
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
        "out:&mut::sce_forge_runtime::portable::SceString<4,SceStorage>)\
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

/// What a program prints, on Rust and on C11 alike: two keys, a code point of
/// three UTF-8 bytes, whether a surrogate and a code point past U+10FFFF fail
/// `out-of-range` with nothing appended, and whether a second code point past
/// the buffer's bound fails as its capacity failure with the first one whole and
/// nothing of the second.
const EXPECTED_RUN: &str = "K-A\u{e9}! K-B\u{e9}! \u{20ac} true true true";

/// Both algorithms are compiled and run: a caller holds the destination in
/// storage of its own choosing and reads the text built there; a surrogate is
/// refused, and so is a text past the bound, the character appended whole or
/// not at all.
#[test]
fn the_text_built_in_the_buffer_is_the_one_returned() {
    let Some(rustc) = toolchain::require_or_skip("rustc", "read the text built in the buffer")
    else {
        return;
    };
    let key = rust_unit("key_of", &key_of());
    let point = rust_unit("point_of", &point_of());
    let pair = rust_unit("pair_of", &pair_of());
    let dir = scratch("rs");
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod key {{\n{key}\n}}\n\
             mod point {{\n{point}\n}}\n\
             mod pair {{\n{pair}\n}}\n\
             type Text<const M: usize> = ::sce_forge_runtime::portable::SceString<M, ::sce_forge_runtime::portable::Inline>;\n\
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
             \x20   let beyond = point::point_of(0x11_0000, &mut past)\n\
             \x20       == Err(::sce_forge_runtime::algorithm::AlgorithmError::OutOfRange);\n\
             \x20   let mut two = Text::<5>::new();\n\
             \x20   let whole = pair::pair_of(0x20ac, &mut two)\n\
             \x20       == Err(::sce_forge_runtime::algorithm::AlgorithmError::CapacityExceeded)\n\
             \x20       && two.len() == 3;\n\
             \x20   println!(\"{{}} {{}} {{}} {{}} {{}} {{}}\", key(0), key(27), euro, refused, beyond, whole);\n\
             }}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new(rustc);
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

/// C11 builds the text in the caller's `<symbol>_text_t`, behind a pointer of the
/// buffer's name: empty and terminated where the body declares it, each append
/// made whole by the runtime or answered `false` as the capacity failure, and the
/// call answers `true` once the text is written.
#[test]
fn c11_builds_the_text_in_the_callers_destination() {
    let code = compact(&unit("key_of", &key_of(), Language::C11, ".h"));
    for held in [
        "typedefstruct{chartext[8+1];size_tlen;}key_of_text_t;",
        "staticinlineboolkey_of(",
        "key_of_text_t*out)",
        "(*out).len=0u;(*out).text[0]='\\0';",
        "if(!sce_forge_algorithm_text_append((*out).text,&(*out).len,8u,",
        "if(!sce_forge_algorithm_text_append_code_point((*out).text,&(*out).len,8u,",
        "{returnfalse;}",
        "returntrue;",
    ] {
        assert!(code.contains(held), "no `{held}` in the header:\n{code}");
    }
    assert!(
        !code.contains("sce_forge_checked_text_append_code_point"),
        "a body that is not may-fail checks no code point:\n{code}"
    );
}

/// A `may-fail` C11 body checks the code point it appends through the runtime,
/// which records a code point that is no scalar value, or the capacity failure,
/// and the statement after it passes what was recorded on into the caller's
/// record.
#[test]
fn a_may_fail_c11_body_records_the_failure_of_an_append() {
    let code = compact(&unit("point_of", &point_of(), Language::C11, ".h"));
    for held in [
        "point_of_text_t*out,sce_forge_algorithm_failure_t*sce_caller_failure_)",
        "sce_forge_checked_text_append_code_point(&sce_failure_,(*out).text,&(*out).len,4u,",
        "if(sce_failure_.failed){sce_forge_algorithm_fail(sce_caller_failure_,sce_failure_.error);returnfalse;}",
    ] {
        assert!(code.contains(held), "no `{held}` in the header:\n{code}");
    }
}

/// The three algorithms are compiled as C11 and run: a caller holds each
/// destination and reads the text built there, and the same line is printed as
/// the Rust program prints.
#[test]
fn the_text_c11_builds_in_the_destination_is_the_one_returned() {
    let Some(cc) = toolchain::require_or_skip("cc", "read the text built in the destination")
    else {
        return;
    };
    let dir = scratch("c");
    for (name, document) in [
        ("key_of", key_of()),
        ("point_of", point_of()),
        ("pair_of", pair_of()),
    ] {
        std::fs::write(
            dir.join(format!("{name}.h")),
            unit(name, &document, Language::C11, ".h"),
        )
        .expect("write the header");
    }
    std::fs::write(
        dir.join("main.c"),
        "#include <stdbool.h>\n\
         #include <stdio.h>\n\
         #include \"key_of.h\"\n\
         #include \"point_of.h\"\n\
         #include \"pair_of.h\"\n\
         static sce_forge_algorithm_failure_t none(void) {\n\
         \x20   sce_forge_algorithm_failure_t f = { false, SCE_FORGE_ALGORITHM_OVERFLOW };\n\
         \x20   return f;\n\
         }\n\
         int main(void) {\n\
         \x20   key_of_text_t first;\n\
         \x20   key_of_text_t second;\n\
         \x20   if (!key_of(0, &first) || !key_of(27, &second)) {\n\
         \x20       return 2;\n\
         \x20   }\n\
         \x20   point_of_text_t euro;\n\
         \x20   sce_forge_algorithm_failure_t f = none();\n\
         \x20   if (!point_of(0x20ACu, &euro, &f)) {\n\
         \x20       return 3;\n\
         \x20   }\n\
         \x20   point_of_text_t surrogate;\n\
         \x20   sce_forge_algorithm_failure_t g = none();\n\
         \x20   const bool refused = !point_of(0xD800u, &surrogate, &g) && g.failed\n\
         \x20       && g.error == SCE_FORGE_ALGORITHM_OUT_OF_RANGE && surrogate.len == 0u;\n\
         \x20   point_of_text_t past;\n\
         \x20   sce_forge_algorithm_failure_t h = none();\n\
         \x20   const bool beyond = !point_of(0x110000u, &past, &h) && h.failed\n\
         \x20       && h.error == SCE_FORGE_ALGORITHM_OUT_OF_RANGE;\n\
         \x20   pair_of_text_t two;\n\
         \x20   sce_forge_algorithm_failure_t k = none();\n\
         \x20   const bool whole = !pair_of(0x20ACu, &two, &k) && k.failed\n\
         \x20       && k.error == SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED && two.len == 3u\n\
         \x20       && two.text[3] == '\\0';\n\
         \x20   printf(\"%s %s %s %s %s %s\\n\", first.text, second.text, euro.text,\n\
         \x20       refused ? \"true\" : \"false\", beyond ? \"true\" : \"false\", whole ? \"true\" : \"false\");\n\
         \x20   return 0;\n\
         }\n",
    )
    .expect("write the program");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build sits in the repository");
    let mut compile = Command::new(cc);
    compile
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(root.join("backends/c/forge-runtime/include"))
        .arg("-I")
        .arg(root.join("backends/c/runtime/include"))
        .args(["main.c", "-o", "probe"])
        .current_dir(&dir);
    run(compile, "cc");
    let mut probe = Command::new(dir.join("probe"));
    probe.current_dir(&dir);
    let printed = run(probe, "the compiled C11 probe");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(printed, EXPECTED_RUN, "the text built is the one returned");
}

/// The text of 8 bytes a C++ algorithm builds and answers, held in place, in a
/// unit with no whitespace.
const CPP_TEXT_OF_8: &str = "::SCE::Forge::OwnedText<8,::SCE::Forge::Inline>";

/// C++ builds the text in a value of the body's own that holds its bound's room
/// in itself, a text and the bytes of a code point appended by the runtime where
/// there is room for all of them, and answers it in a result: an append past the
/// bound is a failure of an algorithm that declares no `may-fail` too, as Rust
/// and C11 answer one (docs/adr/0086, section 16.12). Red where the buffer grows
/// past its bound, and where the failure of an append is not returned.
#[test]
fn cpp_builds_the_text_in_place_and_answers_whether_it_fit() {
    let code = compact(&unit("key_of", &key_of(), Language::Cpp, ".h"));
    let returned = format!("inlineSCE::Forge::AlgorithmResult<{CPP_TEXT_OF_8}>key_of(");
    let declared = format!("{CPP_TEXT_OF_8}out{{}};");
    let failed = format!(
        "if(sce_failure_.failed())returnSCE::Forge::AlgorithmResult<{CPP_TEXT_OF_8}>::failure(\
         sce_failure_.error());"
    );
    for held in [
        "#include<sce/forge/algorithm.h>",
        "#include<sce/forge/bounded.h>",
        &returned,
        "SCE::Forge::AlgorithmFailuresce_failure_;",
        &declared,
        "SCE::Forge::Checked::appendText(sce_failure_,out,",
        "SCE::Forge::Checked::appendCodePoint(sce_failure_,out,",
        "::success(out);",
    ] {
        assert!(code.contains(held), "no `{held}` in the header:\n{code}");
    }
    let appends = code.matches("SCE::Forge::Checked::append").count();
    assert_eq!(
        code.matches(&failed).count(),
        appends,
        "each append returns its failure:\n{code}"
    );
    assert!(
        !code.contains("std::stringout") && !code.contains(".reserve("),
        "nothing of it grows:\n{code}"
    );
}

/// A `may-fail` C++ body checks the code point it appends through the runtime,
/// which records one that is no scalar value, and the statement after it
/// returns the failure, once.
#[test]
fn a_may_fail_cpp_body_records_a_code_point_that_is_no_scalar_value() {
    let code = compact(&unit("point_of", &point_of(), Language::Cpp, ".h"));
    for held in [
        "SCE::Forge::Checked::appendCodePoint(sce_failure_,out,",
        "if(sce_failure_.failed())return",
    ] {
        assert!(code.contains(held), "no `{held}` in the header:\n{code}");
    }
    assert!(
        !code.contains("sce_failure_.error());if(sce_failure_.failed())"),
        "the failure of a statement is read once:\n{code}"
    );
}

/// Go builds the text in the `[]byte` a byte buffer is, appends a text's bytes
/// and a code point through the runtime, which is handed the bound, returns the
/// failure of an append right after it, and answers the bytes as a `string`
/// beside no error. Turns red where an append of a body that declares no
/// `may-fail` is written with no bound, or with no return of its failure.
#[test]
fn go_builds_the_text_in_a_byte_slice_of_its_own() {
    let code = compact(&unit("key_of", &key_of(), Language::Go, ".go"));
    let failed = "ifsceFailure.Failed(){returnsceValue,sceFailure.Err()}";
    for held in [
        "(sceValuestring,sceErrerror){",
        "varsceFailurescealgorithm.Failure",
        "out:=make([]byte,0,8)",
        "out=scealgorithm.AppendBytes(&sceFailure,out,8,",
        "out=scealgorithm.AppendCodePoint(&sceFailure,out,8,",
        "returnstring(out),nil",
    ] {
        assert!(code.contains(held), "no `{held}` in the unit:\n{code}");
    }
    let appends = code.matches("out=scealgorithm.Append").count();
    assert_eq!(appends, 4, "the four appends of the body:\n{code}");
    assert_eq!(
        code.matches(failed).count(),
        appends,
        "each append returns its failure, and nothing else is checked:\n{code}"
    );
}

/// A `may-fail` Go body checks the code point it appends through the runtime,
/// which records one that is no scalar value, and the statement after it
/// returns the failure.
#[test]
fn a_may_fail_go_body_records_a_code_point_that_is_no_scalar_value() {
    let code = compact(&unit("point_of", &point_of(), Language::Go, ".go"));
    let held = "out=scealgorithm.AppendCodePoint(&sceFailure,out,4,cp)\
                ifsceFailure.Failed(){returnsceValue,sceFailure.Err()}\
                returnstring(out),nil";
    assert!(
        code.contains(held),
        "the failure of the append is returned before the text is, and read once:\n{code}"
    );
}

/// Kotlin builds the text in the `SceByteBuf` a byte buffer is, imported as a
/// byte string's return imports it, appends a text and a code point through the
/// runtime, which is handed the bound, and answers the text its bytes encode in
/// a result, whose failure the body's boundary answers. Turns red where an
/// append of a body that declares no `may-fail` is the buffer's own.
#[test]
fn kotlin_builds_the_text_in_a_byte_buffer_of_its_own() {
    let code = compact(&unit("key_of", &key_of(), Language::Kotlin, ".kt"));
    for held in [
        "importcom.sce.forge.runtime.SceByteBuf",
        "valout=SceByteBuf(8)",
        "com.sce.forge.runtime.SceChecked.addText(out,8,",
        "com.sce.forge.runtime.SceChecked.addCodePoint(out,8,",
        ":com.sce.forge.runtime.AlgorithmResult<String>",
        "com.sce.forge.runtime.AlgorithmResult.Ok(out.toText())",
        "com.sce.forge.runtime.AlgorithmResult.Failed(",
    ] {
        assert!(code.contains(held), "no `{held}` in the unit:\n{code}");
    }
    assert!(
        !code.contains("out.add"),
        "no append is the buffer's own, which would grow it:\n{code}"
    );
}

/// A `may-fail` Kotlin body checks the code point it appends through the
/// runtime, whose failure the body's boundary answers.
#[test]
fn a_may_fail_kotlin_body_checks_the_code_point_it_appends() {
    let code = compact(&unit("point_of", &point_of(), Language::Kotlin, ".kt"));
    for held in [
        "com.sce.forge.runtime.SceChecked.addCodePoint(out,4,",
        "com.sce.forge.runtime.AlgorithmResult.Ok(out.toText())",
    ] {
        assert!(code.contains(held), "no `{held}` in the unit:\n{code}");
    }
}

/// Python builds the text in the `bytearray` a byte buffer is, appends a text
/// and a code point through the runtime, which the unit imports for it and hands
/// the bound, and returns the text its bytes encode. Turns red where an append
/// of a body that declares no `may-fail` is the buffer's own.
#[test]
fn python_builds_the_text_in_a_bytearray_of_its_own() {
    let code = compact(&unit("key_of", &key_of(), Language::Python, ".py"));
    for held in [
        "fromsce_forge_runtimeimportalgorithmassce_algorithm",
        "out=bytearray()",
        "sce_algorithm.append_text(out,8,",
        "sce_algorithm.append_code_point(out,8,",
        "returnout.decode(\"utf-8\")",
    ] {
        assert!(code.contains(held), "no `{held}` in the unit:\n{code}");
    }
    assert!(
        !code.contains("out.extend") && !code.contains("out.append"),
        "no append is the buffer's own, which would grow it:\n{code}"
    );
}

/// A `may-fail` Python body checks the code point it appends through the
/// runtime, which raises the failure.
#[test]
fn a_may_fail_python_body_checks_the_code_point_it_appends() {
    let code = compact(&unit("point_of", &point_of(), Language::Python, ".py"));
    assert!(
        code.contains("sce_algorithm.append_code_point(out,4,"),
        "no checked append in the unit:\n{code}"
    );
}

/// Swift builds the text in the `[UInt8]` a byte buffer is, appends a text and a
/// code point through the runtime, which the unit imports for it and hands the
/// bound, throws the failure of one past it, and returns the `String` its bytes
/// decode to. Turns red where an append of a body that declares no `may-fail` is
/// the array's own.
#[test]
fn swift_builds_the_text_in_a_byte_array_of_its_own() {
    let code = compact(&unit("key_of", &key_of(), Language::Swift, ".swift"));
    for held in [
        "importSceForgeRuntime",
        "varout:[UInt8]=[]",
        "out.reserveCapacity(8)",
        "throws(AlgorithmError)->String{",
        "tryChecked.appendText(&out,8,",
        "tryChecked.appendCodePoint(&out,8,",
        "returnString(decoding:out,as:UTF8.self)",
    ] {
        assert!(code.contains(held), "no `{held}` in the unit:\n{code}");
    }
    assert!(
        !code.contains("out.append("),
        "no append is the array's own, which would grow it:\n{code}"
    );
}

/// A `may-fail` Swift body checks the code point it appends through the
/// runtime, which throws the failure.
#[test]
fn a_may_fail_swift_body_checks_the_code_point_it_appends() {
    let code = compact(&unit("point_of", &point_of(), Language::Swift, ".swift"));
    assert!(
        code.contains("tryChecked.appendCodePoint(&out,4,"),
        "no checked append in the unit:\n{code}"
    );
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

/// Every backend builds a text in a buffer: each is listed in
/// `ALGORITHM_TEXT_BUFFER_BACKENDS`, and each generates the algorithm that
/// builds one rather than refusing it.
#[test]
fn every_backend_builds_a_text_in_a_buffer() {
    let (_dir, path) = written("key_of", &key_of());
    for &language in Language::ALL {
        assert!(
            ALGORITHM_TEXT_BUFFER_BACKENDS.contains(&language),
            "{language:?} is not listed as a backend that builds a text in a buffer"
        );
        if let Err(refusal) = generated(&path, language) {
            panic!(
                "{language:?} builds a text in a buffer and refused key_of: {}",
                refusal.error
            );
        }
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
