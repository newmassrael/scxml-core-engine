// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The encoded length of a body is held to the largest frame of the body's
//! codec (`sce:length-from`, docs/adr/0065 §6 R9).
//!
//! A field an embedded body is read from the length of is derived: the encode
//! writes into it how many bytes the body encodes to (docs/adr/0058 §1). The
//! frame a body encodes to is no longer than the largest frame of its codec,
//! which `codec_size::largest_encoded_bytes` answers, so a field that holds
//! that many refuses no value, and the codec states no `sce:encode-may-fail`
//! for it. A body whose codec has no largest frame, or one past the field,
//! leaves the encode refusing at the length, and the refusal says which.
//!
//! # What was wrong
//!
//! Measured in the code on 2026-12-08: the totality analysis answered every
//! encoded length with no bound (`number_bound` had no arm for
//! `Derivation::EncodedLengthOf`), so a one-byte size before a record of at
//! most 254 bytes was refused as one that "may be past 255", and its document
//! had to state an encode that can fail for a refusal no value reaches.
//!
//! The documents are those of `sce-build/tests/fixtures/embed_length/`; a test
//! that needs one of them otherwise copies them beside each other and rewrites
//! the one attribute it names.

use std::path::{Path, PathBuf};

use sce_build::forge::codec_roles::ElementId;
use sce_build::forge::codec_totality::RefusalKind;
use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::encode_plan::{CodecPlan, Derive, Narrow, NumberInto};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::{
    codec_totality_file, compile_forge_with_imports, encode_plan_file, DocumentLabel,
    ForgeCompileOptions,
};
use tempfile::{tempdir, TempDir};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/embed_length")
}

/// The documents of [`fixtures`] in a directory of their own, the one named
/// `changed` with its one `from` written as `to`.
fn documents(changed: &str, from: &str, to: &str) -> TempDir {
    documents_with(&[(changed, from, to)])
}

/// [`documents`] with each of `changes` made, a document, its one `from` and
/// what it is written as, in order.
fn documents_with(changes: &[(&str, &str, &str)]) -> TempDir {
    let dir = tempdir().expect("a directory for the documents");
    let mut made = 0usize;
    for entry in std::fs::read_dir(fixtures()).expect("the fixtures are there") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a fixture has a name")
            .to_string();
        let mut text = std::fs::read_to_string(&path).expect("a fixture reads");
        for (changed, from, to) in changes {
            if *changed == name {
                assert_eq!(
                    text.matches(from).count(),
                    1,
                    "{changed} holds `{from}` once"
                );
                text = text.replace(from, to);
                made += 1;
            }
        }
        std::fs::write(dir.path().join(&name), text).expect("a document is written");
    }
    assert_eq!(made, changes.len(), "each change names a fixture");
    dir
}

/// Where the encode of the codec `stem` of `dir` can refuse a value: each
/// place's kind, element and reason, as the build finds them with the codec's
/// imports resolved.
fn refusals(dir: &Path, stem: &str) -> Vec<(RefusalKind, String, String)> {
    let (_, totality) = codec_totality_file(
        &dir.join(format!("{stem}.scxml")),
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|err| panic!("{stem}: {err:?}"))
    .unwrap_or_else(|| panic!("{stem} is not a codec"));
    totality
        .refusals()
        .iter()
        .map(|r| (r.kind, r.element.clone(), r.reason.clone()))
        .collect()
}

/// Holds that the encode of the codec `stem` of `dir` refuses no value.
fn refuses_nothing(dir: &Path, stem: &str) {
    let found = refusals(dir, stem);
    assert!(found.is_empty(), "{stem} refuses: {found:?}");
}

/// What compiling the codec `stem` of `dir` for `lang` answers: the
/// refusal's text, or `None` when it compiles.
fn refusal(dir: &Path, stem: &str, lang: Language) -> Option<String> {
    compiled(dir, stem, lang).err()
}

/// What the codec `stem` of `dir` compiles to for `lang`, its files one after
/// another with each run of white space written as one space, or the refusal's
/// text.
fn compiled(dir: &Path, stem: &str, lang: Language) -> Result<String, String> {
    let text = std::fs::read_to_string(dir.join(format!("{stem}.scxml")))
        .unwrap_or_else(|err| panic!("{stem}: {err}"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/sce-forge".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_with_imports(&text, DocumentLabel::symmetric(stem), lang, dir, &options)
        .map(|output| {
            output
                .files
                .iter()
                .flat_map(|(_, code)| code.split_whitespace())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .map_err(|e| e.error.to_string())
}

/// The backends that emit a codec, from the registry: a backend that gains an
/// emitter joins the run by itself.
fn every_codec_backend() -> Vec<Language> {
    emitting(ForgeKind::Codec).collect()
}

/// How the plan of the codec `stem` of `dir` makes the number it derives into
/// the field `length` a value of the field's type.
fn narrowed(dir: &Path, stem: &str, length: &str) -> Narrow {
    encode_plan_file(
        &dir.join(format!("{stem}.scxml")),
        &[],
        &ForgeCompileOptions::default(),
        |plan| {
            let CodecPlan::Positional(plan) = plan else {
                panic!("{stem} is not a positional codec");
            };
            let element = ElementId::Field(length.to_string());
            let narrows: Vec<Narrow> = plan
                .derivations
                .iter()
                .filter(|d| d.element == element)
                .filter_map(|d| match &d.by {
                    Derive::Number(number) => match &number.into {
                        NumberInto::Field { narrow, .. } => Some(*narrow),
                        NumberInto::Flag => None,
                    },
                    _ => None,
                })
                .collect();
            let [narrow] = narrows.as_slice() else {
                panic!("{stem}: `{length}` is not one number derived into a field");
            };
            *narrow
        },
    )
    .unwrap_or_else(|err| panic!("{stem}: {err:?}"))
    .unwrap_or_else(|| panic!("{stem} is not a codec"))
}

/// What the encode says of a one-byte size whose body may encode to `bytes`.
fn past_one_byte(bytes: u64) -> (RefusalKind, String, String) {
    (
        RefusalKind::LengthOutOfRange,
        "len".to_string(),
        format!(
            "the number may be past 255, the largest its field holds: the body it counts \
             encodes to as many as {bytes} bytes"
        ),
    )
}

/// A one-byte size before a record of at most 254 bytes refuses no value: the
/// analysis names no refusal, the plan writes the size with nothing to check,
/// and every backend compiles the document, which states no
/// `sce:encode-may-fail`.
///
/// Turns red where `codec_totality::number_bound` answers an encoded length
/// with no bound, where `validate_and_enrich_imports` stops giving an import
/// its largest frame (`ImportContext::codec_largest_encoded_bytes`), or where a
/// backend's printer does not write a length it has nothing to check.
#[test]
fn a_size_that_holds_every_frame_of_its_body_refuses_nothing() {
    let dir = fixtures();
    refuses_nothing(&dir, "bounded_body");
    refuses_nothing(&dir, "embed_length_bound");
    assert_eq!(narrowed(&dir, "embed_length_bound", "len"), Narrow::Cast);
    for lang in every_codec_backend() {
        assert_eq!(
            refusal(&dir, "embed_length_bound", lang),
            None,
            "{lang:?} compiles a size that holds every frame of its body"
        );
    }
}

/// The bound is the body's largest frame to the byte: a rest of 253 bytes
/// makes a record of at most 255, the most one byte says, and a rest of 254
/// makes one of 256, which the size may not hold. The document is then refused
/// on every backend where it states an encode that cannot fail, with the
/// number the body may encode to.
///
/// Turns red where the bound is taken a byte short or long
/// (`codec_size::positional_fields`), where `number_fits` admits a bound past
/// the field, or where `derived` drops what the length is past its field by.
#[test]
fn a_size_one_byte_short_of_its_bodys_largest_frame_is_refused() {
    let fits = documents(
        "bounded_body.scxml",
        r#"sce:max-size="252""#,
        r#"sce:max-size="253""#,
    );
    refuses_nothing(fits.path(), "embed_length_bound");
    assert_eq!(
        narrowed(fits.path(), "embed_length_bound", "len"),
        Narrow::Cast
    );

    let past = documents(
        "bounded_body.scxml",
        r#"sce:max-size="252""#,
        r#"sce:max-size="254""#,
    );
    assert_eq!(
        refusals(past.path(), "embed_length_bound"),
        vec![past_one_byte(256)]
    );
    assert_eq!(
        narrowed(past.path(), "embed_length_bound", "len"),
        Narrow::Checked
    );
    for lang in every_codec_backend() {
        let refused = refusal(past.path(), "embed_length_bound", lang)
            .unwrap_or_else(|| panic!("{lang:?} compiles a size its body may be past"));
        for fragment in [
            "the encode refuses a value at `len`",
            "the number may be past 255, the largest its field holds",
            "the body it counts encodes to as many as 256 bytes",
            "sce:encode-may-fail",
        ] {
            assert!(
                refused.contains(fragment),
                "{lang:?} refuses it saying `{fragment}`:\n{refused}"
            );
        }
    }
}

/// How the encode printed for `lang` compares a number with `largest`, the
/// most its field holds, white space as [`compiled`] writes it.
fn comparison(lang: Language, largest: u64) -> String {
    match lang {
        Language::Rust => format!("*_m <= 0x{largest:X})"),
        Language::C11 => format!(", {largest})"),
        Language::Cpp => format!("> 0x{largest:X}ull"),
        Language::Kotlin => format!("> 0x{largest:X})"),
        Language::Go | Language::Swift => format!("> 0x{largest:X} {{"),
        Language::Python => format!("> 0x{largest:X}:"),
    }
}

/// A size in fewer bits than its type is held to its bits: the encode writes
/// no others (SCE_FORGE.md, "Where a fixed field's bits lie"), so a body past
/// them would leave with a size that counts another. A record of as many bytes
/// as the bits say is one no encode refuses, and one a byte longer is refused
/// at the size, by the document's analysis and by the encode each backend
/// prints where the document states that it may fail.
///
/// Turns red where `codec_totality::largest_held` answers the largest value of
/// the field's type, or where `rust_source::narrow_number` holds the number to
/// the type alone.
#[test]
fn a_size_in_fewer_bits_than_its_type_is_held_to_its_bits() {
    const LEN: &str = r#"sce:type="uint8" sce:byte="0" sce:bit-size="8""#;
    const BODY: &str = r#"type="bounded_body" sce:byte="1""#;
    const REST: &str = r#"sce:max-size="252""#;
    const KIND: &str = r#"sce:kind="codec""#;
    for (len, after, largest) in [
        (
            r#"sce:type="uint16" sce:byte="0" sce:bit-size="8""#,
            r#"type="bounded_body" sce:byte="1""#,
            0xFF_u64,
        ),
        (
            r#"sce:type="uint32" sce:byte="0" sce:bit-size="24""#,
            r#"type="bounded_body" sce:byte="3""#,
            0xFF_FFFF,
        ),
    ] {
        // The record is two bytes and its rest.
        let fits = format!(r#"sce:max-size="{}""#, largest - 2);
        let past = format!(r#"sce:max-size="{}""#, largest - 1);

        let dir = documents_with(&[
            ("embed_length_bound.scxml", LEN, len),
            ("embed_length_bound.scxml", BODY, after),
            ("bounded_body.scxml", REST, fits.as_str()),
        ]);
        refuses_nothing(dir.path(), "embed_length_bound");
        assert_eq!(
            narrowed(dir.path(), "embed_length_bound", "len"),
            Narrow::Cast,
            "{len}"
        );

        let dir = documents_with(&[
            (
                "embed_length_bound.scxml",
                KIND,
                r#"sce:kind="codec" sce:encode-may-fail="true""#,
            ),
            ("embed_length_bound.scxml", LEN, len),
            ("embed_length_bound.scxml", BODY, after),
            ("bounded_body.scxml", REST, past.as_str()),
        ]);
        assert_eq!(
            refusals(dir.path(), "embed_length_bound"),
            vec![(
                RefusalKind::LengthOutOfRange,
                "len".to_string(),
                format!(
                    "the number may be past {largest}, the largest its field holds: the body it \
                     counts encodes to as many as {} bytes",
                    largest + 1
                )
            )]
        );
        assert_eq!(
            narrowed(dir.path(), "embed_length_bound", "len"),
            Narrow::Checked,
            "{len}"
        );
        for lang in every_codec_backend() {
            let code = compiled(dir.path(), "embed_length_bound", lang)
                .unwrap_or_else(|refused| panic!("{lang:?} {len}: {refused}"));
            let held = comparison(lang, largest);
            assert!(
                code.contains(&held),
                "{lang:?}: the encode does not hold the size to `{held}`:\n{code}"
            );
        }
    }
}

/// A body whose codec has no largest frame leaves its size with no bound, as
/// it was before the body's size was asked: the encode refuses at the size,
/// and the refusal names the field of the body that states no bound.
///
/// Turns red where `number_bound` takes a body with no largest frame as
/// one of no bytes, or where the reason of `codec_size::Unbounded` is not
/// carried into the refusal.
#[test]
fn a_size_of_a_body_with_no_largest_frame_is_refused_naming_its_field() {
    let dir = documents("bounded_body.scxml", r#" sce:max-size="252""#, "");
    let reason = "the number may be past 255, the largest its field holds: field 'body' holds \
                  'bounded_body', whose own size is unbounded: field 'rest' \
                  (sce:bit-size=\"tail\") has no sce:max-size";
    assert_eq!(
        refusals(dir.path(), "embed_length_bound"),
        vec![(
            RefusalKind::LengthOutOfRange,
            "len".to_string(),
            reason.to_string()
        )]
    );
    assert_eq!(
        narrowed(dir.path(), "embed_length_bound", "len"),
        Narrow::Checked
    );
    let refused = refusal(dir.path(), "embed_length_bound", Language::Rust)
        .expect("a size of a body with no bound is refused where it states no failure");
    assert!(refused.contains(reason), "{refused}");
}

/// The largest frame of a body is counted through what it holds: a field a
/// flag may leave out at its full width, and a codec of its own at that
/// codec's largest frame. Counted by hand, `nested_body` is 1 + 2 + 252 =
/// 255 bytes, which one byte says; a byte more in the codec it holds is 256.
///
/// Turns red where `codec_size::streamed_fields` leaves a gated field or an
/// embedded codec out of the count, or counts either short.
#[test]
fn a_bodys_largest_frame_counts_what_it_holds() {
    let dir = fixtures();
    refuses_nothing(&dir, "nested_body");
    refuses_nothing(&dir, "embed_length_nested");
    assert_eq!(narrowed(&dir, "embed_length_nested", "len"), Narrow::Cast);

    let past = documents(
        "nested_leaf.scxml",
        r#"sce:max-size="251""#,
        r#"sce:max-size="252""#,
    );
    assert_eq!(
        refusals(past.path(), "embed_length_nested"),
        vec![past_one_byte(256)]
    );
}

/// A codec that holds one whose size holds every frame of its body refuses
/// nothing either. Whether a held codec can refuse is computed from the held
/// codec's own document, its imports read where the question is asked, and
/// that reading asks the same largest frame of the body.
///
/// Turns red where `UnresolvedImports::codec_largest_encoded_bytes` answers no
/// frame for an import the build reads: the held codec is then one that may
/// fail, and this one refuses with it.
#[test]
fn a_codec_that_holds_such_a_size_refuses_nothing_either() {
    let dir = fixtures();
    refuses_nothing(&dir, "embed_length_holder");
    assert_eq!(refusal(&dir, "embed_length_holder", Language::Rust), None);

    // The held codec's size one byte short of its body: the holder refuses
    // with the codec it holds, and at nothing of its own.
    let past = documents(
        "bounded_body.scxml",
        r#"sce:max-size="252""#,
        r#"sce:max-size="254""#,
    );
    let found = refusals(past.path(), "embed_length_holder");
    let [(kind, element, _)] = found.as_slice() else {
        panic!("the holder refuses at one place: {found:?}");
    };
    assert_eq!((*kind, element.as_str()), (RefusalKind::Child, "held"));
}

/// A document that states an encode that can fail for a size its body always
/// fits states what is not true, and is refused for it (docs/adr/0065 §3): the
/// declaration this refusal once asked for is to be dropped.
///
/// Turns red where the analysis names the refusal again, which the
/// declaration would then be true of.
#[test]
fn a_size_that_holds_every_frame_no_longer_makes_its_codec_one_that_may_fail() {
    let dir = documents(
        "embed_length_bound.scxml",
        r#"sce:kind="codec""#,
        r#"sce:kind="codec" sce:encode-may-fail="true""#,
    );
    let refused = refusal(dir.path(), "embed_length_bound", Language::Rust)
        .expect("a codec that refuses nothing and states it may fail is refused");
    assert!(
        refused.contains("its encode refuses no value") && refused.contains("drop the declaration"),
        "{refused}"
    );
}
