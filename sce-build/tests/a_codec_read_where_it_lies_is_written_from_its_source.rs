// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec states what its Rust writer reads a value from (docs/adr/0232).
//!
//! `sce:source="in-place"` on the root of a positional codec makes its source
//! trait the one every form of its value is written through, unsealed, so a
//! consumer's own type implements it and the writer reads each accessor where
//! the value lies, in every build; `parts`, the default, leaves the build to
//! decide: it is the same source where the build prints the codec, and the
//! sealed form and the parts a consumer's value is read into where the build
//! reads the codec by its table (docs/adr/0171, amendment of 2026-12-17). The
//! Rust printer alone prints it; every other lane refuses it by name. Each codec a codec read where it lies holds
//! is read where it lies, and such a codec is never a table.
//!
//! The bytes the two writers write are held equal by
//! `backends/rust/forge-conformance/tests/forge_in_place_writer.rs`.

use sce_build::forge::body_reads::InlineDecode;
use sce_build::forge::model::{CodecSource, ForgeDocument};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::pseudo::render;
use sce_build::forge::unpseudo;
use sce_build::generator::Language;
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};
use std::path::{Path, PathBuf};

/// A positional codec of one byte, `root` the statements on its root beside
/// its kind and name.
fn probe(root: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_probe"{root}>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
    )
}

/// The catalog's documents, which a probe that holds a codec imports.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

fn parsed(text: &str) -> ForgeDocument {
    parse_forge_with_imports(text, DocumentLabel::symmetric("codec_probe"))
        .unwrap_or_else(|e| panic!("the probe parses: {e}"))
        .expect("a codec document")
        .document
}

/// The Rust the probe compiles to, its files joined.
fn rust_of(text: &str) -> String {
    rust_with(text, &ForgeCompileOptions::default())
}

/// The Rust the probe compiles to under `options`, its files joined.
fn rust_with(text: &str, options: &ForgeCompileOptions) -> String {
    let output = compile_forge_with_imports(
        text,
        DocumentLabel::symmetric("codec_probe"),
        Language::Rust,
        &resources(),
        options,
    )
    .unwrap_or_else(|e| panic!("the Rust printer prints the probe: {e:?}"));
    output
        .files
        .iter()
        .map(|(_, code)| code.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The statement reaches the model, `parts` and no statement read alike,
/// and a codec that states `parts` serializes as one that states nothing.
///
/// Turns red where `parse_source` of `parser.rs` drops the statement, or
/// `CodecModel::source` is serialized where it is `parts`.
#[test]
fn the_statement_reaches_the_model_and_parts_is_the_default() {
    let read = |root: &str| match parsed(&probe(root)) {
        ForgeDocument::Codec(m) => m,
        _ => panic!("expected a codec"),
    };
    assert_eq!(
        read(" sce:source=\"in-place\"").source,
        CodecSource::InPlace
    );
    assert_eq!(read(" sce:source=\"parts\"").source, CodecSource::Parts);
    let unstated = read("");
    assert_eq!(unstated.source, CodecSource::Parts);
    let json = serde_json::to_value(&unstated).expect("a codec serializes");
    assert!(
        json.get("source").is_none(),
        "a codec that reads its parts must not carry the key: {json}"
    );
    let in_place = serde_json::to_value(read(" sce:source=\"in-place\"")).expect("serializes");
    assert_eq!(in_place["source"], "in-place");
}

/// The page of a codec read where it lies says so on its head and reads back
/// to the same model.
///
/// Turns red where `render_codec` of `pseudo.rs` leaves `Word::InPlace` off
/// the head, or `states_source` of `unpseudo.rs` does not read it back.
#[test]
fn the_page_says_the_statement_and_reads_back() {
    let document = parsed(&probe(" sce:source=\"in-place\""));
    let page = render(&document).expect("the probe has a page");
    let head = page
        .lines()
        .find(|line| line.starts_with("codec "))
        .expect("a head");
    assert!(head.ends_with(" in-place"), "the head says it: {head}");
    let back = unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&back).expect("serializes"),
        unpseudo::ir_for_comparison(&document).expect("serializes"),
    );
    let parts_page = render(&parsed(&probe(""))).expect("the probe has a page");
    assert!(!parts_page.contains("in-place"), "{parts_page}");
}

/// The Rust of a codec read where it lies declares its source trait
/// unsealed, as the trait every form is written through, and reads no form
/// into the parts, in a build that prints every codec and in one that reads
/// by its table each codec a table lays out. The Rust of the same codec
/// stating nothing is the same writer in the first build, and in the second
/// seals its form and reads a consumer's value into the parts.
///
/// Turns red where `source_trait_definition` of `rust_source.rs` seals the
/// trait, where `parts_of_definition` prints `of` for a codec the build
/// prints, or where the build reads by its table a codec that states
/// `sce:source="in-place"`.
#[test]
fn the_rust_of_a_codec_read_where_it_lies_has_an_unsealed_source() {
    let stated = probe(" sce:source=\"in-place\"");
    let unstated = probe("");
    let unsealed = |code: &str| {
        assert!(code.contains("pub trait CodecProbeSource {"), "{code}");
        assert!(
            code.contains("pub use self::CodecProbeSource as CodecProbeForm;"),
            "{code}"
        );
        assert!(!code.contains("__private::Form"), "{code}");
        assert!(!code.contains("pub fn of<"), "{code}");
        assert!(!code.contains("fn lowered<"), "{code}");
        assert!(code.contains("pub fn write_printed<"), "{code}");
    };
    unsealed(&rust_of(&stated));
    unsealed(&rust_of(&unstated));

    let dir = tempfile::tempdir().expect("a scratch folder");
    let tables = |text: &str| {
        let path = dir.path().join("codec_probe.scxml");
        std::fs::write(&path, text).expect("the probe is written");
        let sites =
            sce_build::forge::body_reads::of_documents(&[path.display().to_string()], &[], |_| {
                true
            });
        let none_hot = sites
            .hot_codecs(core::iter::empty::<&str>())
            .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
        rust_with(
            text,
            &ForgeCompileOptions {
                inline_decode: InlineDecode::Codecs(none_hot),
                body_reads: sites,
                ..ForgeCompileOptions::default()
            },
        )
    };
    unsealed(&tables(&stated));
    let by_table = tables(&unstated);
    assert!(
        by_table.contains("pub trait CodecProbeForm: ::sce_forge_runtime::__private::Form"),
        "{by_table}"
    );
    assert!(by_table.contains("pub trait CodecProbeSource {"));
    assert!(by_table.contains("pub fn of<S: CodecProbeSource + ?Sized>"));
    assert!(!by_table.contains("pub fn write_printed<"), "{by_table}");
}

/// Every lane but Rust refuses a codec read where it lies by name, naming
/// the lane; Rust prints it.
///
/// Turns red where `prints_in_place_source` of `generator.rs` answers true
/// for a lane that prints no source a consumer's type implements, or false
/// for Rust.
#[test]
fn a_lane_that_prints_no_source_in_place_refuses_the_codec_by_name() {
    let text = probe(" sce:source=\"in-place\"");
    for language in Language::ALL
        .iter()
        .copied()
        .filter(|language| *language != Language::Rust)
    {
        let refusal = match compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric("codec_probe"),
            language,
            &resources(),
            &ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{language:?} prints no source in place and must refuse the codec"),
            Err(e) => format!("{e:?}"),
        };
        assert!(
            refusal.contains("codec 'codec_probe'")
                && refusal.contains(&format!(
                    "a writer that reads a consumer's value where it lies, has no {language:?} \
                     lowering yet"
                )),
            "{language:?} refuses the codec by its statement: {refusal}"
        );
    }
    rust_of(&text);
}

/// A codec read where it lies that holds a codec reading its parts is refused
/// on Rust, naming the codec it holds: its consumer would build that codec's
/// parts after all.
///
/// Turns red where `Plan::of` of `rust_source.rs` admits a held codec whose
/// source is `parts`.
#[test]
fn a_codec_read_where_it_lies_holds_only_codecs_read_where_they_lie() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_probe"
       sce:source="in-place">
  <sce:import src="codec_zenoh_put.scxml" kind="codec" as="codec_zenoh_put"/>
  <sce:import src="codec_zenoh_del.scxml" kind="codec" as="codec_zenoh_del"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid"  bit="0" width="5"/>
      <sce:flag name="rest" bit="5" width="3"/>
    </sce:flags>
    <sce:variant tag="header.mid">
      <sce:arm value="0x01" type="codec_zenoh_put" default="true"/>
      <sce:arm value="0x02" type="codec_zenoh_del"/>
      <sce:default type="codec_zenoh_put"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let refusal = match compile_forge_with_imports(
        text,
        DocumentLabel::symmetric("codec_probe"),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("a codec read where it lies must not hold a codec that reads its parts"),
        Err(e) => format!("{e:?}"),
    };
    assert!(
        refusal.contains("the codec `codec_zenoh_put` it holds reads its parts"),
        "the refusal names the held codec: {refusal}"
    );
}
