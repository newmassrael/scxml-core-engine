// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A flag input is as wide as it declares, 1 to 64 bits (docs/adr/0100 §1.4).
//!
//! Held here: the parser reads the width and refuses one outside 1 to 64; a
//! gate reads a wider input only through a comparison; the parent binds it to
//! a flag or an input of its own width (`codec/flag-bind-width-mismatch`); an
//! `<sce:entry-flag-bind>` binds only a one-bit input; and every backend
//! refuses a codec that declares a wider input by name, and a codec that
//! imports one for it, until its step of docs/adr/0100.

use std::path::Path;

use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{CodecModel, ForgeDocument};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A codec `name` whose imports are `imports`, handed `inputs`, whose
/// carrier `head` holds the one-bit flags `A` and `Z` and the two-bit flag
/// `enc`, with `fields` after it. Each codec here reads an input through a
/// gate or holds one that does, which its encode checks, so each states that
/// its encode may fail.
fn codec(name: &str, imports: &str, inputs: &str, fields: &str) -> String {
    let inputs = if inputs.is_empty() {
        String::new()
    } else {
        format!("  <sce:flag-inputs>\n{inputs}\n  </sce:flag-inputs>\n")
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="{name}">
{imports}
{inputs}  <datamodel>
    <sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="A" bit="0"/>
      <sce:flag name="enc" bit="1" width="2"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
{fields}
  </datamodel>
</scxml>"#
    )
}

/// The child: handed `enc`, `width` bits wide, its one field present where
/// the input holds 1.
fn child(width: u32) -> String {
    codec(
        "child",
        "",
        &format!(r#"    <sce:flag-input name="enc" width="{width}"/>"#),
        r#"    <sce:field id="value" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="enc == 1"/>"#,
    )
}

fn parse(name: &str, text: &str) -> Result<CodecModel, Located<ForgeError>> {
    parse_forge_with_imports(text, DocumentLabel::symmetric(name)).map(|parsed| {
        match parsed.expect("a codec document").document {
            ForgeDocument::Codec(model) => model,
            other => panic!("expected a codec, got {other:?}"),
        }
    })
}

/// The options of `language`: Go qualifies every import by its module.
fn options(language: Language) -> ForgeCompileOptions {
    match language {
        Language::Go => ForgeCompileOptions {
            go_module_prefix: Some("example.com/generated".to_string()),
            ..ForgeCompileOptions::default()
        },
        _ => ForgeCompileOptions::default(),
    }
}

/// What generating `text`, the codec `name` whose imports are read from
/// `base`, on `language` is refused with.
fn refused(text: &str, name: &str, language: Language, base: &Path) -> Located<ForgeError> {
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        language,
        base,
        &options(language),
    )
    .err()
    .unwrap_or_else(|| panic!("{language:?} must refuse {name}"))
}

const LANGUAGES: [Language; 7] = [
    Language::Rust,
    Language::Cpp,
    Language::C11,
    Language::Go,
    Language::Kotlin,
    Language::Python,
    Language::Swift,
];

/// Every width from 1 to 64 is read as declared.
#[test]
fn a_width_from_one_to_sixty_four_is_read() {
    for width in [1, 2, 3, 8, 63, 64] {
        // A one-bit input is read as itself, a wider one through a comparison.
        let text = if width == 1 {
            child(width).replace("enc == 1", "enc")
        } else {
            child(width)
        };
        let model =
            parse("child", &text).unwrap_or_else(|e| panic!("width {width} parses: {:?}", e.error));
        assert_eq!(model.flag_inputs[0].width, width);
    }
}

/// A width past 64 is refused on the attribute, naming the range.
#[test]
fn a_width_past_sixty_four_is_refused() {
    let err = parse("child", &child(65)).expect_err("65 bits is no input");
    let payload = err.diagnostic_payload();
    assert_eq!(payload.code.as_str(), "validation/attribute-rule-violated");
    assert!(
        payload
            .expected
            .unwrap_or_default()
            .iter()
            .any(|rule| rule.contains("1 to 64")),
        "the refusal names the range"
    );
}

/// A gate reads a wider input through a comparison, and not as a truth value.
#[test]
fn a_wide_input_is_read_only_through_a_comparison() {
    parse("child", &child(2)).expect("a two-bit input compared with 1");
    let err = parse("child", &child(2).replace("enc == 1", "enc"))
        .expect_err("a two-bit input is no truth value");
    let payload = err.diagnostic_payload();
    assert_eq!(payload.code.as_str(), "codec/predicate-operand-width");
    assert_eq!(payload.actual.as_deref(), Some("enc"));
}

/// Every backend refuses a codec that declares a wider input by name.
#[test]
fn every_backend_refuses_a_wide_input_by_name() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    for language in LANGUAGES {
        let message = refused(&child(2), "child", language, base).to_string();
        assert!(
            message.contains("the flag input 'enc' is 2 bits wide")
                && message.contains(&format!("has no {language:?} lowering yet")),
            "{language:?} refuses it by name: {message}"
        );
    }
}

/// The parent that binds the child's two-bit input to its two-bit flag.
fn parent(source: &str) -> String {
    codec(
        "parent",
        &format!(
            r#"  <sce:import src="child.scxml" kind="codec" as="child">
    <sce:flag-bind input="enc" source="{source}"/>
  </sce:import>"#
        ),
        "",
        r#"    <sce:embed id="body" type="child" sce:byte="1"/>"#,
    )
}

/// A parent binds a wider input to a flag of its width, and a codec that
/// imports one a backend refuses is refused for it on every backend.
#[test]
fn a_parent_binds_a_wide_input_to_a_flag_of_its_width() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("child.scxml"), child(2)).expect("write the child");
    for language in LANGUAGES {
        let message = refused(&parent("head.enc"), "parent", language, dir.path()).to_string();
        assert!(
            message.contains("the codec `child` it imports is one the")
                && message.contains("the flag input 'enc' is 2 bits wide"),
            "{language:?} refuses the parent for its import: {message}"
        );
    }
}

/// A flag of another width is no source of the input.
#[test]
fn a_flag_of_another_width_is_refused_as_its_source() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("child.scxml"), child(2)).expect("write the child");
    let err = refused(&parent("head.A"), "parent", Language::Rust, dir.path());
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "codec/flag-bind-width-mismatch",
        "{err}"
    );
}

/// An entry-flag-bind supplies a truth value, and binds no wider input.
#[test]
fn an_entry_flag_bind_of_a_wide_input_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let entry = codec(
        "entry",
        "",
        r#"    <sce:flag-input name="after" width="2"/>"#,
        r#"    <sce:field id="value" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="after == 1"/>"#,
    )
    .replace(
        r#"<sce:flag name="enc" bit="1" width="2"/>"#,
        r#"<sce:flag name="kind" bit="1" width="4"/>"#,
    );
    std::fs::write(dir.path().join("entry.scxml"), entry).expect("write the entry");
    let holder = codec(
        "holder",
        r#"  <sce:import src="entry.scxml" kind="codec" as="entry"/>"#,
        "",
        r#"    <sce:tlv-chain id="entries" type="entry" sce:byte="1" max-depth="4"
                   terminate-on="entry-flag"
                   entry-flag-name="Z" entry-id="head.kind">
      <sce:entry-flag-bind input="after" previous-entry-id="0x4"/>
    </sce:tlv-chain>"#,
    );
    let err = refused(&holder, "holder", Language::Rust, dir.path());
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "validation/attribute-rule-violated",
        "{err}"
    );
    assert!(
        err.to_string().contains("the input 'after'") && err.to_string().contains("is 2 bits wide"),
        "the refusal names the input and its width: {err}"
    );
}
