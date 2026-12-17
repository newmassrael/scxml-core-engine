// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0099, amendment of 2026-12-17: a text may be the rest of its frame
//! (`sce:type="string"` with `sce:bit-size="tail"`), its extent bounded by
//! what reads it, a parent that embeds its codec by `sce:length-from` among
//! them. The decode holds its bytes to UTF-8 and refuses bytes that are not
//! with `InvalidUtf8`, as it holds a text a length measures. The Rust and the
//! C11 printer print one; every other backend refuses a codec that holds one,
//! and a codec that imports it, by name.

use sce_build::forge::error::ForgeError;
use sce_build::forge::model::{BitSize, ForgeDocument, SceType};
use sce_build::generator::Language;

/// The tree's fixtures.
fn resources() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The fixture `name` of the resources.
fn fixture(name: &str) -> std::path::PathBuf {
    resources().join(format!("{name}.scxml"))
}

/// The options the generation of `lang` names: Go qualifies every import by
/// its module.
fn options(lang: Language) -> sce_build::ForgeCompileOptions {
    match lang {
        Language::Go => sce_build::ForgeCompileOptions {
            go_module_prefix: Some("example.com/generated".to_string()),
            ..Default::default()
        },
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Python
        | Language::C11
        | Language::Swift => sce_build::ForgeCompileOptions::default(),
    }
}

/// The files the fixture `name` generates on `lang`.
fn generated(name: &str, lang: Language) -> Vec<(String, String)> {
    sce_build::compile_forge_file(&fixture(name), lang, &[], &options(lang))
        .unwrap_or_else(|e| panic!("{name} generates for {lang:?}: {:?}", e.error))
        .files
}

/// The generated file `file` of the fixture `name` on `lang`.
fn generated_file(name: &str, lang: Language, file: &str) -> String {
    generated(name, lang)
        .into_iter()
        .find(|(written, _)| written == file)
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{file}` for {lang:?}"))
}

/// The detail of the `generate/unsupported-feature` the fixture `name` is
/// refused with on `lang`.
fn refused_detail(name: &str, lang: Language) -> String {
    let refused = sce_build::compile_forge_file(&fixture(name), lang, &[], &options(lang))
        .err()
        .unwrap_or_else(|| panic!("{lang:?} generated {name}, which it refuses"));
    match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
    }
}

/// Turns red where the parser refuses a text whose size is `tail`, or reads
/// it as another type or size.
#[test]
fn a_text_to_the_end_of_its_frame_is_read() {
    let xml = std::fs::read_to_string(fixture("codec_text_tail")).expect("the fixture reads");
    let parsed = sce_build::forge::parser::parse_forge(
        &xml,
        sce_build::DocumentLabel::symmetric("codec_text_tail"),
    )
    .unwrap_or_else(|e| panic!("codec_text_tail parses: {:?}", e.error));
    let Some(ForgeDocument::Codec(model)) = parsed else {
        panic!("codec_text_tail is a codec");
    };
    let name = model
        .fields
        .iter()
        .find(|f| f.id == "name")
        .expect("the codec has a field 'name'");
    assert_eq!(name.sce_type, SceType::String);
    assert!(
        matches!(name.bit_size, BitSize::Tail),
        "{:?}",
        name.bit_size
    );
}

/// The Rust decode takes every byte the frame has left as the text and holds
/// it to UTF-8, refusing it with `InvalidUtf8`, where it would take the bytes
/// of a byte string as they are.
///
/// Turns red where `present_if_decode_tail` reads a text as a byte string.
#[test]
fn a_rust_decode_holds_a_text_to_the_end_of_its_frame_to_utf8() {
    let code = generated("codec_text_tail", Language::Rust)
        .into_iter()
        .next()
        .map(|(_, code)| code)
        .expect("codec_text_tail generates a unit");
    let taken = code
        .find("let _n = cursor.remaining();")
        .unwrap_or_else(|| panic!("the decode takes the bytes that remain:\n{code}"));
    let held = "cursor.settle(core::str::from_utf8(raw).map_err(|_| CodecError::InvalidUtf8))";
    assert!(
        code[taken..].contains(held),
        "{held:?} is not after the take in:\n{code}"
    );
}

/// The C11 decode holds the bytes that remain to UTF-8 before it copies them
/// into the text's array.
///
/// Turns red where a C11 arm of `present_if_decode_tail` drops its UTF-8 check,
/// or makes it after the bytes are held.
#[test]
fn a_c11_decode_holds_a_text_to_the_end_of_its_frame_to_utf8_before_it_holds_it() {
    let text = generated_file("codec_text_tail", Language::C11, "codec_text_tail.h");
    let judged = "if (!sce_forge_is_valid_utf8(raw, _n)) return SCE_FORGE_CODEC_INVALID_UTF8;";
    let at = text
        .find(judged)
        .unwrap_or_else(|| panic!("{judged:?} is not in:\n{text}"));
    let rest = &text[at..];
    let held = rest
        .find("out->name")
        .expect("the text is held in its member");
    let advanced = rest
        .find("sce_forge_cursor_advance(cursor, _n)")
        .expect("the cursor is advanced past the text");
    assert!(
        held < advanced,
        "the text is judged before it is held:\n{text}"
    );
}

/// A C11 program over the printed headers reads each frame of the fixtures'
/// comments, refuses a text that is no UTF-8 with the status a text of a stated
/// length is refused with, writes back what it read, and reads a parent's
/// trailer after the text its size bounds.
const C11_DRIVER: &str = r#"
#include <stdio.h>
#include <string.h>

#include "codec_text_tail.h"
#include "codec_text_tail_parent.h"

static int failures = 0;

#define CHECK(cond, what)                                    \
    do {                                                     \
        if (!(cond)) {                                       \
            fprintf(stderr, "FAIL: %s\n", what);             \
            ++failures;                                      \
        }                                                    \
    } while (0)

/* The decode of `codec` answers `status` for the frame `bytes`. */
#define ANSWERS(codec, bytes, status, what)                                  \
    do {                                                                     \
        static codec##_t out_;                                               \
        memset(&out_, 0, sizeof out_);                                       \
        sce_forge_cursor_t at_ = sce_forge_cursor_init(bytes, sizeof bytes); \
        CHECK(codec##_decode(&at_, &out_) == (status), what);                \
    } while (0)

/* The frame `bytes` reads, and the value read is written back as it. */
#define ROUND_TRIPS(codec, bytes, what)                                           \
    do {                                                                          \
        static codec##_t v_;                                                      \
        uint8_t buf_[64];                                                         \
        size_t n_ = 0;                                                            \
        memset(&v_, 0, sizeof v_);                                                \
        sce_forge_cursor_t at_ = sce_forge_cursor_init(bytes, sizeof bytes);      \
        CHECK(codec##_decode(&at_, &v_) == SCE_FORGE_CODEC_OK, what);             \
        CHECK(codec##_encode_to_buf(&v_, buf_, sizeof buf_, &n_) == SCE_FORGE_CODEC_OK && \
                  n_ == sizeof bytes && memcmp(buf_, bytes, n_) == 0,             \
              what);                                                              \
    } while (0)

int main(void) {
    static const uint8_t ok[] = {0x01, 0x6F, 0x6B};
    static const uint8_t hello[] = {0x02, 0x68, 0xC3, 0xA9, 0x6C, 0x6C, 0x6F};
    static const uint8_t empty[] = {0x03};
    ROUND_TRIPS(codec_text_tail, ok, "a text of two bytes");
    ROUND_TRIPS(codec_text_tail, hello, "a text of six bytes, one character two of them");
    ROUND_TRIPS(codec_text_tail, empty, "the empty text");

    codec_text_tail_t v;
    memset(&v, 0, sizeof v);
    sce_forge_cursor_t at = sce_forge_cursor_init(ok, sizeof ok);
    CHECK(codec_text_tail_decode(&at, &v) == SCE_FORGE_CODEC_OK && v.kind == 1u &&
              v.name_len == 2u && v.name[0] == 'o' && v.name[1] == 'k',
          "the text is the bytes after kind");

    static const uint8_t no_continuation[] = {0x01, 0xC3, 0x28};
    static const uint8_t surrogate[] = {0x01, 0x6F, 0xED, 0xA0, 0x80};
    static const uint8_t overlong[] = {0x01, 0xC0, 0xAF};
    static const uint8_t cut[] = {0x01, 0x6F, 0x6B, 0xE2, 0x82};
    ANSWERS(codec_text_tail, no_continuation, SCE_FORGE_CODEC_INVALID_UTF8,
            "a lead byte with no continuation is refused");
    ANSWERS(codec_text_tail, surrogate, SCE_FORGE_CODEC_INVALID_UTF8,
            "a surrogate is refused");
    ANSWERS(codec_text_tail, overlong, SCE_FORGE_CODEC_INVALID_UTF8,
            "a character spelled longer than UTF-8 allows is refused");
    ANSWERS(codec_text_tail, cut, SCE_FORGE_CODEC_INVALID_UTF8,
            "a frame that ends inside a character is refused");

    static const uint8_t parent_ok[] = {0x03, 0x01, 0x6F, 0x6B, 0x7E};
    static const uint8_t parent_empty[] = {0x01, 0x03, 0x00};
    ROUND_TRIPS(codec_text_tail_parent, parent_ok, "a body whose text ends before the trailer");
    ROUND_TRIPS(codec_text_tail_parent, parent_empty, "a body of kind alone");

    codec_text_tail_parent_t p;
    memset(&p, 0, sizeof p);
    sce_forge_cursor_t pat = sce_forge_cursor_init(parent_ok, sizeof parent_ok);
    CHECK(codec_text_tail_parent_decode(&pat, &p) == SCE_FORGE_CODEC_OK && p.body.kind == 1u &&
              p.body.name_len == 2u && p.body.name[0] == 'o' && p.body.name[1] == 'k' &&
              p.trailer == 0x7Eu,
          "the size bounds the body's text, and the trailer is read after it");

    static const uint8_t parent_no_utf8[] = {0x03, 0x01, 0xFF, 0xFE, 0x00};
    ANSWERS(codec_text_tail_parent, parent_no_utf8, SCE_FORGE_CODEC_INVALID_UTF8,
            "a body's text that is no UTF-8 is refused");

    return failures == 0 ? 0 : 1;
}
"#;

/// A program over the printed headers compiles as C11 with the strictest
/// warnings, reads and writes back each frame of the fixtures, and refuses a
/// text that is no UTF-8.
///
/// Turns red where the headers stop compiling (a text's `char` array written as
/// bytes without its cast), where a C11 arm of `present_if_decode_tail` drops
/// its UTF-8 check, or where the parent reads its text past the size.
#[test]
fn a_c11_program_reads_and_writes_a_text_to_the_end_of_its_frame() {
    let dir = tempfile::tempdir().expect("tempdir");
    for name in ["codec_text_tail", "codec_text_tail_parent"] {
        for (file, text) in generated(name, Language::C11) {
            std::fs::write(dir.path().join(file), text).expect("write a generated file");
        }
    }
    let driver = dir.path().join("driver.c");
    std::fs::write(&driver, C11_DRIVER).expect("write the driver");
    let binary = dir.path().join("driver");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let compiled = std::process::Command::new(&cc)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(dir.path())
        .arg("-I")
        .arg(backends_c.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends_c.join("runtime/include"))
        .arg(&driver)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C compiler runs");
    assert!(
        compiled.status.success(),
        "the driver compiles against the printed headers:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = std::process::Command::new(&binary)
        .output()
        .expect("the driver runs");
    assert!(
        run.status.success(),
        "the driver's checks hold:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// Every backend but Rust and C11 refuses a codec that holds a text to the end
/// of its frame by name, the field named, and a codec that imports one with
/// the import's refusal.
///
/// Turns red where `prints_text_tail` admits another backend, or
/// `codec_construct_refusal` stops asking `own_text_tail_refusal`.
#[test]
fn a_backend_that_prints_no_text_to_the_end_of_its_frame_refuses_it_by_name() {
    for &lang in Language::ALL {
        if matches!(lang, Language::Rust | Language::C11) {
            continue;
        }
        let own = format!(
            "codec 'codec_text_tail': the field 'name' is a text to the end of its frame \
             (sce:type=\"string\" sce:bit-size=\"tail\"), which has no {lang:?} lowering yet"
        );
        assert_eq!(refused_detail("codec_text_tail", lang), own);
        assert_eq!(
            refused_detail("codec_text_tail_parent", lang),
            format!(
                "codec 'codec_text_tail_parent': the codec `codec_text_tail` it imports is one \
                 the {lang:?} backend refuses ({own})"
            )
        );
    }
}
