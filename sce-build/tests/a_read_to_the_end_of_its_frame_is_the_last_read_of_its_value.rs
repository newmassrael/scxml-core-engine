// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0102, amendment of 2026-12-22: a read that ends only at the end of
//! the frame is followed by no other read in the value an encode writes. A
//! codec some value of which reads to the end answers whether a value does
//! (`reads_to_end`), and a codec that holds such values before another read
//! refuses one that does (`read-to-end-not-last`). The Rust and the C++
//! printer print both; every other backend refuses a codec whose encode makes
//! the test by name.

use sce_build::forge::error::{ForgeError, GenerateError};
use sce_build::generator::Language;

/// The tree's fixtures.
fn resources() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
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

/// Every file the fixture `name` generates on `lang`, as one text.
fn generated(name: &str, lang: Language) -> String {
    sce_build::compile_forge_file(
        &resources().join(format!("{name}.scxml")),
        lang,
        &[],
        &options(lang),
    )
    .unwrap_or_else(|e| panic!("{name} generates for {lang:?}: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n")
}

/// The detail of the `generate/unsupported-feature` the document `xml`,
/// named `name` and importing from the resources, is refused with on `lang`.
fn refused_detail(name: &str, xml: &str, lang: Language) -> String {
    let refused = sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric(name),
        lang,
        &resources(),
        &options(lang),
    )
    .err()
    .unwrap_or_else(|| panic!("{lang:?} generated {name}, which it refuses"));
    match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
    }
}

/// The resource `name`, as its document reads.
fn resource(name: &str) -> String {
    std::fs::read_to_string(resources().join(format!("{name}.scxml")))
        .unwrap_or_else(|e| panic!("{name} reads: {e}"))
}

/// A codec `name` of a carrier of one flag `A`, a field `n` the flag decides
/// and `fields` after it, importing `codec_present_if_tail` as `entry`; its
/// encode may refuse a value where `may_fail` says.
fn flagged(name: &str, may_fail: bool, fields: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" sce:encode-may-fail="{may_fail}" name="{name}">
  <sce:import src="codec_present_if_tail.scxml" kind="codec" as="entry"/>
  <datamodel>
    <sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="A" bit="0"/>
    </sce:flags>
    <sce:field id="n" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="head.A"/>
    {fields}
  </datamodel>
</scxml>"#
    )
}

/// A codec whose last read is a payload to the end of the frame that a flag
/// decides answers whether a value holds it, on Rust and on C++.
///
/// Turns red where a printer stops printing `reads_to_end` of such a codec.
#[test]
fn a_codec_whose_last_read_may_be_to_the_end_answers_whether_a_value_ends_so() {
    let rust = generated("codec_present_if_tail", Language::Rust);
    assert!(rust.contains("pub fn reads_to_end<S: "), "{rust}");
    let cpp = generated("codec_present_if_tail", Language::Cpp);
    assert!(
        cpp.contains("[[nodiscard]] bool reads_to_end(const S& src)"),
        "{cpp}"
    );
    // A codec no value of which reads to the end has no such test.
    let fixed = generated("codec_simple_frame", Language::Cpp);
    assert!(!fixed.contains("reads_to_end"), "{fixed}");
}

/// A list read to the end whose entries may read to the end holds each entry
/// but its last to reading to no end, on Rust and on C++, and refuses a value
/// that does not with `ReadToEndNotLast`.
///
/// Turns red where a printer drops the test of an entry before the last.
#[test]
fn a_list_holds_each_entry_but_its_last_to_reading_to_no_end() {
    let rust = generated("codec_read_to_end_list", Language::Rust);
    assert!(rust.contains("CodecError::ReadToEndNotLast"), "{rust}");
    assert!(rust.contains("_i + 1 < _n"), "{rust}");
    let cpp = generated("codec_read_to_end_list", Language::Cpp);
    assert!(
        cpp.contains("::SCE::Forge::CodecError::ReadToEndNotLast"),
        "{cpp}"
    );
    assert!(cpp.contains("if (_i < _n && "), "{cpp}");
    assert!(cpp.contains("::reads_to_end(_x)"), "{cpp}");
}

/// Every backend that prints no such test refuses a codec whose encode makes
/// one by name, naming the element.
///
/// Turns red where a backend writes such a codec without the test, or prints
/// the test and is not listed above.
#[test]
fn every_other_backend_refuses_a_codec_that_tests_where_a_read_ends() {
    let xml = resource("codec_read_to_end_list");
    for lang in [
        Language::Kotlin,
        Language::Go,
        Language::Python,
        Language::Swift,
        Language::C11,
    ] {
        let detail = refused_detail("codec_read_to_end_list", &xml, lang);
        assert!(
            detail.contains("at 'items' may read to the end of the frame before another read"),
            "{lang:?}: {detail}"
        );
    }
}

/// A read to the end a group holds as the last read of its codec, which the
/// codec's own `reads_to_end` reads, is refused by name on C++ and printed
/// on Rust.
///
/// Turns red where the C++ printer prints a test that binds no group.
#[test]
fn a_read_to_the_end_a_group_holds_is_refused_by_name_on_cpp() {
    let xml = flagged(
        "grouped_tail",
        false,
        r#"<sce:field id="rest" sce:type="bytes" sce:byte="2" sce:bit-size="tail"
               sce:max-size="8" sce:present-if="head.A"/>"#,
    );
    let detail = refused_detail("grouped_tail", &xml, Language::Cpp);
    assert!(
        detail.contains("field 'rest': a read to the end of the frame a group holds"),
        "{detail}"
    );
    sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_tail"),
        Language::Rust,
        &resources(),
        &options(Language::Rust),
    )
    .unwrap_or_else(|e| panic!("Rust prints grouped_tail: {:?}", e.error));
}

/// A list a group holds whose entries may read to the end is refused by name
/// on C++, which binds no group to test them.
///
/// Turns red where the C++ printer tests the entries of a list a group holds.
#[test]
fn a_list_a_group_holds_whose_entries_may_read_to_the_end_is_refused_by_name_on_cpp() {
    let xml = flagged(
        "grouped_list",
        true,
        r#"<sce:repeat id="items" type="entry" sce:byte="2" until-eof="true" max-count="4"
                sce:present-if="head.A"/>"#,
    );
    let detail = refused_detail("grouped_list", &xml, Language::Cpp);
    assert!(
        detail.contains("field 'items': a body or a list a group holds"),
        "{detail}"
    );
}
