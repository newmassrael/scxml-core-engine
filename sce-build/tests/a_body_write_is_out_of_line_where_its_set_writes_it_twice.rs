// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0219, amendment of 2026-12-13: the function that holds a codec's
//! printed write is out of line where its generated set writes the codec from
//! two sites or more and its body is larger than its call, so the body is one
//! function for each type of sink every site calls; it carries no attribute
//! where the set writes it from one site, or where its body is no larger than
//! its call, which leaves it to the compiler.
//!
//! The set is written to a scratch folder: a pair of two numbers, a once of
//! two numbers, and a byte of one, each a body two parents hold; the pair and
//! the byte are held by both parents, the once by the first alone. Its sites
//! are counted as a build counts them ([`BodyReadSites::of_documents`]).

use std::path::Path;

use sce_build::forge::body_reads::BodyReadSites;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A body named `name` of `fields`, each a name and a fixed width in bits,
/// laid out in turn from the frame's first byte.
fn body(name: &str, fields: &[(&str, u32)]) -> String {
    let mut at = 0;
    let fields: String = fields
        .iter()
        .map(|(id, bits)| {
            let field = format!(
                r#"    <sce:field id="{id}" sce:type="uint{bits}" sce:byte="{at}" sce:bit-size="{bits}"/>
"#
            );
            at += bits / 8;
            field
        })
        .collect();
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
{fields}  </datamodel>
</scxml>"#
    )
}

/// A parent named `name` that holds each body of `held` in turn.
fn parent(name: &str, held: &[&str]) -> String {
    let imports: String = held
        .iter()
        .map(|body| {
            format!(
                r#"  <sce:import src="{body}.scxml" kind="codec" as="{body}"/>
"#
            )
        })
        .collect();
    let embeds: String = held
        .iter()
        .enumerate()
        .map(|(at, body)| {
            format!(
                r#"    <sce:embed id="f{at}" type="{body}" sce:byte="{at}"/>
"#
            )
        })
        .collect();
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
{imports}  <datamodel>
{embeds}  </datamodel>
</scxml>"#
    )
}

/// The documents of the set, each by its codec's name and its text.
fn documents() -> Vec<(String, String)> {
    vec![
        (
            "codec_iw_pair".to_string(),
            body("codec_iw_pair", &[("a", 16), ("b", 16)]),
        ),
        (
            "codec_iw_once".to_string(),
            body("codec_iw_once", &[("c", 16), ("d", 16)]),
        ),
        (
            "codec_iw_byte".to_string(),
            body("codec_iw_byte", &[("e", 8)]),
        ),
        (
            "codec_iw_first".to_string(),
            parent(
                "codec_iw_first",
                &["codec_iw_pair", "codec_iw_once", "codec_iw_byte"],
            ),
        ),
        (
            "codec_iw_second".to_string(),
            parent("codec_iw_second", &["codec_iw_pair", "codec_iw_byte"]),
        ),
    ]
}

/// The Rust of each document of `set`, by its codec's name, the set written
/// to `dir` and its sites counted as one set where `as_a_set`, and as a
/// document generated alone where not.
fn generated(dir: &Path, set: &[(String, String)], as_a_set: bool) -> Vec<(String, String)> {
    let paths: Vec<String> = set
        .iter()
        .map(|(name, text)| {
            let path = dir.join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path.display().to_string()
        })
        .collect();
    let body_reads = if as_a_set {
        BodyReadSites::of_documents(&paths, &[], |_| false)
    } else {
        BodyReadSites::default()
    };
    let options = ForgeCompileOptions {
        body_reads,
        ..ForgeCompileOptions::default()
    };
    set.iter()
        .map(|(name, text)| {
            let output = sce_build::compile_forge_with_imports(
                text,
                DocumentLabel::symmetric(name),
                Language::Rust,
                dir,
                &options,
            )
            .unwrap_or_else(|e| panic!("{name} generates for Rust: {e:?}"));
            let code: String = output
                .files
                .iter()
                .filter(|(file, _)| file.ends_with(".rs"))
                .map(|(_, code)| code.as_str())
                .collect();
            (name.clone(), code)
        })
        .collect()
}

/// The line before the function of `codes`' document `name` that holds its
/// printed write, trimmed: the parts writer of a codec its parts are made of
/// (docs/adr/0058, amendment of 2026-11-25), or its `write_printed`.
fn mark_of(codes: &[(String, String)], name: &str) -> String {
    let code = &codes
        .iter()
        .find(|(document, _)| document == name)
        .unwrap_or_else(|| panic!("the set holds {name}"))
        .1;
    let lines: Vec<&str> = code.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim_start().starts_with("fn write_parts<"))
        .or_else(|| {
            lines
                .iter()
                .position(|line| line.trim_start().starts_with("pub fn write_printed<"))
        })
        .unwrap_or_else(|| panic!("{name} prints no write:\n{code}"));
    lines[at - 1].trim().to_string()
}

/// A body two parents write is out of line; one a single parent writes, and
/// one no larger than its call, carry no attribute.
///
/// Turns red where `BodyReadSites::count` of `body_reads.rs` counts no write
/// of a held codec, where `body_write_attribute` of `rust_source.rs` puts a
/// body of one site out of line or leaves one of two in place, or where
/// `call_sized` of `rust_source.rs` reads a body of two writes as no larger
/// than its call.
#[test]
fn a_body_written_from_two_sites_is_out_of_line() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), true);
    assert_eq!(mark_of(&codes, "codec_iw_pair"), "#[inline(never)]");
    for name in ["codec_iw_once", "codec_iw_byte"] {
        let mark = mark_of(&codes, name);
        assert!(
            !mark.starts_with("#[inline"),
            "{name} is marked {mark}, which its sites do not ask"
        );
    }
}

/// A document generated alone, written from no site its set counted, leaves
/// its body to the compiler.
///
/// Turns red where `body_write_attribute` of `rust_source.rs` puts a body
/// out of line its set did not count.
#[test]
fn a_body_generated_alone_carries_no_attribute() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(), false);
    let mark = mark_of(&codes, "codec_iw_pair");
    assert!(
        !mark.starts_with("#[inline"),
        "codec_iw_pair, generated alone, is marked {mark}"
    );
}
