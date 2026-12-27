// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0102, amendment of 2026-12-22: a read that ends only at the end of
//! the frame is followed by no other read in the value an encode writes. A
//! codec some value of which reads to the end answers whether a value does
//! (`reads_to_end`), and a codec that holds such values before another read
//! refuses one that does (`read-to-end-not-last`). The Rust, the C++, the
//! Kotlin, the Go, the Python and the Swift printer print both; every other
//! backend refuses a codec whose encode makes the test by name.

use crate::common;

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
/// decides answers whether a value holds it, on Rust, C++, Kotlin, Go,
/// Python and Swift.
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
    let kotlin = generated("codec_present_if_tail", Language::Kotlin);
    assert!(
        kotlin.contains("fun readsToEnd(src: CodecPresentIfTailSource): Boolean {"),
        "{kotlin}"
    );
    let go = generated("codec_present_if_tail", Language::Go);
    assert!(
        go.contains("func CodecPresentIfTailReadsToEnd(src CodecPresentIfTailSource) bool {"),
        "{go}"
    );
    let python = generated("codec_present_if_tail", Language::Python);
    assert!(
        python.contains("def reads_to_end(src: CodecPresentIfTailSource) -> bool:"),
        "{python}"
    );
    let swift = generated("codec_present_if_tail", Language::Swift);
    assert!(
        swift.contains(
            "public static func readsToEnd<Source: CodecPresentIfTailSource>(_ source: Source) \
             -> Bool {"
        ) && swift.contains("return source.payload != nil"),
        "{swift}"
    );
    // A codec no value of which reads to the end has no such test.
    let fixed = generated("codec_simple_frame", Language::Cpp);
    assert!(!fixed.contains("reads_to_end"), "{fixed}");
}

/// A list read to the end whose entries may read to the end holds each entry
/// but its last to reading to no end, on Rust, C++, Kotlin, Go, Python and
/// Swift, and
/// refuses a value that does not with `ReadToEndNotLast`.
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
    let kotlin = generated("codec_read_to_end_list", Language::Kotlin);
    assert!(
        kotlin.contains("return CodecError.ReadToEndNotLast"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("if ((_i + 1 < ") && kotlin.contains("CodecPresentIfTail.readsToEnd(_x)"),
        "{kotlin}"
    );
    let go = generated("codec_read_to_end_list", Language::Go);
    assert!(go.contains("return codec.ErrReadToEndNotLast"), "{go}");
    assert!(
        go.contains("if _i < _n && ") && go.contains("CodecPresentIfTailReadsToEnd(_x)"),
        "{go}"
    );
    let python = generated("codec_read_to_end_list", Language::Python);
    assert!(
        python.contains("raise ReadToEndNotLast(\"items\")")
            && python.contains("ReadToEndNotLast, SceCursor"),
        "{python}"
    );
    assert!(
        python.contains("if _i + 1 < _n and ") && python.contains(".reads_to_end(_x)"),
        "{python}"
    );
    let swift = generated("codec_read_to_end_list", Language::Swift);
    assert!(
        swift.contains("for (index, entry) in source.items.enumerated() {")
            && swift.contains("if index + 1 < source.items.count && ")
            && swift.contains(".readsToEnd(entry) { throw CodecError.readToEndNotLast }"),
        "{swift}"
    );
}

/// C11 holds each entry of such a list but its last to reading to no end too,
/// each tested by the `{prefix}_reads_to_end` of the entry's codec over the
/// entry the walk is at, and refuses a value that does not with
/// `SCE_FORGE_CODEC_READ_TO_END_NOT_LAST`; the entry's codec answers by its
/// own, of the source it is handed.
///
/// Turns red where the C11 printer drops the test of an entry before the
/// last, or the entry's codec stops printing its `reads_to_end`.
#[test]
fn a_c11_list_holds_each_entry_but_its_last_to_reading_to_no_end() {
    let c11 = generated("codec_read_to_end_list", Language::C11);
    assert!(
        c11.contains("return SCE_FORGE_CODEC_READ_TO_END_NOT_LAST;"),
        "{c11}"
    );
    assert!(
        c11.contains("if (_i + 1u < _e_items.count && codec_present_if_tail_reads_to_end(_e_items.entry, _at)) {"),
        "{c11}"
    );
    let tail = generated("codec_present_if_tail", Language::C11);
    assert!(
        tail.contains(
            "static inline bool codec_present_if_tail_reads_to_end(\
             const codec_present_if_tail_source_t *src, const void *ctx) {"
        ),
        "{tail}"
    );
    assert!(
        tail.contains(
            "    if (_e_payload.present) {\n        return true;\n    }\n    return false;\n"
        ),
        "{tail}"
    );
}

/// A read to the end a group holds as the last read of its codec, which the
/// codec's own `reads_to_end` reads, is refused by name on C++ and printed
/// on Rust, on Kotlin and on Python, whose test reads it off the arm the
/// value holds. Swift keeps the template's encode for such a codec, which
/// tests nothing, so a codec that holds it is refused by name.
///
/// Turns red where the C++ printer prints a test that binds no group, the
/// Kotlin or the Python printer stops reading the member off its group, or
/// the Swift printer prints a test that binds no group.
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
    let kotlin = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_tail"),
        Language::Kotlin,
        &resources(),
        &options(Language::Kotlin),
    )
    .unwrap_or_else(|e| panic!("Kotlin prints grouped_tail: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(kotlin.contains("val _r_rest = "), "{kotlin}");
    assert!(kotlin.contains("return _r_rest != null"), "{kotlin}");
    let python = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_tail"),
        Language::Python,
        &resources(),
        &options(Language::Python),
    )
    .unwrap_or_else(|e| panic!("Python prints grouped_tail: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(
        python.contains("    return _e_rest is not None"),
        "{python}"
    );
    let swift = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_tail"),
        Language::Swift,
        &resources(),
        &options(Language::Swift),
    )
    .unwrap_or_else(|e| panic!("Swift writes grouped_tail: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(!swift.contains("readsToEnd"), "{swift}");
    // C11 keeps the template's encode for such a codec, which has no test of
    // where its value ends.
    let c11 = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_tail"),
        Language::C11,
        &resources(),
        &options(Language::C11),
    )
    .unwrap_or_else(|e| panic!("C11 writes grouped_tail: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(!c11.contains("_reads_to_end("), "{c11}");
}

/// A list a group holds whose entries may read to the end is refused by name
/// on C++, which binds no group to test them, and tested entry by entry on
/// Kotlin and on Python, off the arm the value holds. Go and Swift, whose own
/// test of where a value ends reads no group, refuse it by name.
///
/// Turns red where the C++ printer tests the entries of a list a group holds,
/// or the Kotlin or the Python printer stops testing them; and where Go or
/// Swift, which read no group in the codec's own test, write the codec
/// without the check (`read_to_end_unprinted`).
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
    let kotlin = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_list"),
        Language::Kotlin,
        &resources(),
        &options(Language::Kotlin),
    )
    .unwrap_or_else(|e| panic!("Kotlin prints grouped_list: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(
        kotlin.contains("for ((_i, _x) in (_e_items?.entries ?: emptyList()).withIndex())"),
        "{kotlin}"
    );
    let python = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric("grouped_list"),
        Language::Python,
        &resources(),
        &options(Language::Python),
    )
    .unwrap_or_else(|e| panic!("Python prints grouped_list: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(
        python.contains("    if _e_items is not None:\n        _n = len(_e_items)\n"),
        "{python}"
    );
    let detail = refused_detail("grouped_list", &xml, Language::Go);
    assert!(
        detail.starts_with(
            "codec 'grouped_list': a value of 'entry' at 'items' may read to the end of the \
             frame before another read (docs/adr/0102, amendment of 2026-12-22), which Go \
             refuses (read-to-end-not-last) only in the encode it prints from a codec's plan"
        ) && detail.contains("field 'items': a read to the end of the frame a group holds"),
        "{detail}"
    );
    let detail = refused_detail("grouped_list", &xml, Language::Swift);
    assert!(
        detail.starts_with(
            "codec 'grouped_list': a value of 'entry' at 'items' may read to the end of the \
             frame before another read (docs/adr/0102, amendment of 2026-12-22), which Swift \
             refuses (read-to-end-not-last) only in the encode it prints from a codec's plan"
        ),
        "{detail}"
    );
    let detail = refused_detail("grouped_list", &xml, Language::C11);
    assert!(
        detail.starts_with(
            "codec 'grouped_list': a value of 'entry' at 'items' may read to the end of the \
             frame before another read (docs/adr/0102, amendment of 2026-12-22), which C11 \
             refuses (read-to-end-not-last) only in the encode it prints from a codec's plan"
        ) && detail.contains("field 'items': a body or a list a group holds"),
        "{detail}"
    );
}

/// A codec whose encode holds a list's entries to reading to no end, beside a
/// form the Kotlin printer does not lower, a `float32`, is refused by name on
/// Kotlin: the template's encode, which it would keep, makes no such check.
///
/// Turns red where `read_to_end_unprinted` stops asking the Kotlin printer.
#[test]
fn a_kotlin_codec_whose_plan_is_not_lowered_is_refused_where_a_read_may_end_first() {
    let xml = flagged(
        "unlowered_list",
        true,
        r#"<sce:field id="reading" sce:type="float32" sce:byte="2" sce:bit-size="32"/>
    <sce:repeat id="items" type="entry" sce:byte="6" until-eof="true" max-count="4"/>"#,
    );
    assert_eq!(
        refused_detail("unlowered_list", &xml, Language::Kotlin),
        "codec 'unlowered_list': a value of 'entry' at 'items' may read to the end of the frame \
         before another read (docs/adr/0102, amendment of 2026-12-22), which Kotlin refuses \
         (read-to-end-not-last) only in the encode it prints from a codec's plan, and the plan \
         holds field 'reading': a `float32` field, which that encode does not lower"
    );
}

/// A directory of documents for one test, removed when it is dropped.
struct Documents(std::path::PathBuf);

impl Documents {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sce_read_to_the_end_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        Self(dir)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(format!("{name}.scxml")), text).expect("write document");
    }
}

impl Drop for Documents {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A codec `name` of the one field `field`.
fn one_field(name: &str, field: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="{name}">
  <datamodel>{field}</datamodel>
</scxml>"#
    )
}

/// A field of a byte.
const BYTE: &str = r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;

/// A payload to the end of the frame.
const TAIL_PAYLOAD: &str = r#"<sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="tail" sce:max-size="64"/>"#;

/// A variant whose tag its caller supplies, of a byte (`0x0`, `0x1`) or a
/// payload to the end of the frame (`0x3`).
const BY_ENC: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="by_enc">
  <sce:import src="unit.scxml" kind="codec" as="unit"/>
  <sce:import src="zbuf.scxml" kind="codec" as="zbuf"/>
  <sce:import src="tail_only.scxml" kind="codec" as="tail_only"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x0" type="unit" default="true"/>
      <sce:arm value="0x1" type="zbuf"/>
      <sce:arm value="0x3" type="tail_only"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// A variant on its whole header but `Z`, two of whose arms hold `by_enc`
/// with its tag inside the header's: `0x22` its byte arm, `0x63` its arm to
/// the end of the frame (docs/adr/0100 §1.2); any other tag is a byte.
const ENDS_BY_ARM: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="ends_by_arm">
  <sce:import src="unit.scxml" kind="codec" as="unit"/>
  <sce:import src="by_enc.scxml" kind="codec" as="by_byte">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <sce:import src="by_enc.scxml" kind="codec" as="by_rest">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="ext_id" bit="0" width="4"/>
      <sce:flag name="M" bit="4"/>
      <sce:flag name="enc" bit="5" width="2"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:variant tag="header" tag-except="header.Z">
      <sce:arm value="0x21" type="unit" default="true"/>
      <sce:arm value="0x22" type="by_byte"/>
      <sce:arm value="0x63" type="by_rest"/>
      <sce:default type="unit"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// An arm whose body's tag lies inside the variant's own holds the one arm of
/// the body that tag names, so whether its value reads to the end is the test
/// of that arm's codec: the arm `0x63` holds the payload to the end of the
/// frame and is tested by it, and the arm `0x22` holds a byte, which has no
/// such test, and reads to no end, on Rust, C++, Kotlin, Go and Python.
///
/// Turns red where the encode plan names the arms that may read to the end by
/// the codec of the body (`held_reading_to_end` in `EncodePlan::of`): Rust
/// then asks the byte's codec, which has no such test, and C++ asks no arm.
#[test]
fn an_arm_that_holds_one_arm_of_its_body_reads_to_the_end_as_that_arm_does() {
    let docs = Documents::new("inner_arm");
    docs.write("unit", &one_field("unit", BYTE));
    docs.write("zbuf", &one_field("zbuf", BYTE));
    docs.write("tail_only", &one_field("tail_only", TAIL_PAYLOAD));
    docs.write("by_enc", BY_ENC);
    for lang in [Language::Rust, Language::Cpp] {
        let text = sce_build::compile_forge_with_imports(
            ENDS_BY_ARM,
            sce_build::DocumentLabel::symmetric("ends_by_arm"),
            lang,
            &docs.0,
            &options(lang),
        )
        .unwrap_or_else(|e| panic!("ends_by_arm generates for {lang:?}: {:?}", e.error))
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n");
        let asked: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("::reads_to_end("))
            .collect();
        assert_eq!(asked.len(), 1, "{lang:?}: {asked:?}\n{text}");
        let asked = asked[0].to_lowercase();
        assert!(
            asked.contains("tail_only") || asked.contains("tailonly"),
            "{lang:?}: {asked}"
        );
    }
    let kotlin = sce_build::compile_forge_with_imports(
        ENDS_BY_ARM,
        sce_build::DocumentLabel::symmetric("ends_by_arm"),
        Language::Kotlin,
        &docs.0,
        &options(Language::Kotlin),
    )
    .unwrap_or_else(|e| panic!("ends_by_arm generates for Kotlin: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert_eq!(
        kotlin.matches(".readsToEnd(_b.body)").count(),
        1,
        "{kotlin}"
    );
    assert!(kotlin.contains("TailOnly.readsToEnd(_b.body)"), "{kotlin}");
    let go = sce_build::compile_forge_with_imports(
        ENDS_BY_ARM,
        sce_build::DocumentLabel::symmetric("ends_by_arm"),
        Language::Go,
        &docs.0,
        &options(Language::Go),
    )
    .unwrap_or_else(|e| panic!("ends_by_arm generates for Go: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    assert_eq!(go.matches("ReadsToEnd(_b.Body())").count(), 1, "{go}");
    assert!(go.contains("TailOnlyReadsToEnd(_b.Body())"), "{go}");
    let python = sce_build::compile_forge_with_imports(
        ENDS_BY_ARM,
        sce_build::DocumentLabel::symmetric("ends_by_arm"),
        Language::Python,
        &docs.0,
        &options(Language::Python),
    )
    .unwrap_or_else(|e| panic!("ends_by_arm generates for Python: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    let asked: Vec<&str> = python
        .lines()
        .filter(|line| line.contains(".reads_to_end(_v_body)"))
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}\n{python}");
    assert!(asked[0].contains("tail_only"), "{}", asked[0]);
    let c11 = sce_build::compile_forge_with_imports(
        ENDS_BY_ARM,
        sce_build::DocumentLabel::symmetric("ends_by_arm"),
        Language::C11,
        &docs.0,
        &options(Language::C11),
    )
    .unwrap_or_else(|e| panic!("ends_by_arm generates for C11: {:?}", e.error))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n");
    let asked: Vec<&str> = c11
        .lines()
        .filter(|line| line.contains("_t = ") && line.contains("_reads_to_end("))
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}\n{c11}");
    assert!(asked[0].contains("tail_only_reads_to_end("), "{}", asked[0]);
}

/// A variant on `header.kind` both of whose arms hold the whole of `by_enc`,
/// each under an alias of its own, which `header.enc` dispatches: the bits
/// lie outside the tag, so no arm holds one inner arm of the body.
const TWO_ALIASES: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="two_aliases">
  <sce:import src="by_enc.scxml" kind="codec" as="first">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <sce:import src="by_enc.scxml" kind="codec" as="second">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="1"/>
      <sce:flag name="enc" bit="4" width="2"/>
    </sce:flags>
    <sce:variant tag="header.kind">
      <sce:arm value="0x0" type="first" default="true"/>
      <sce:arm value="0x1" type="second"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// The `use` lines of `code` that it prints more than once.
fn repeated_uses(code: &str) -> Vec<&str> {
    let mut seen = std::collections::BTreeSet::new();
    code.lines()
        .filter(|line| line.starts_with("use "))
        .filter(|line| !seen.insert(*line))
        .collect()
}

/// A document a codec imports under two aliases is one module its Rust
/// imports each name of once, and only where the unit names it: the set,
/// generated as a build generates it, compiles as a crate that denies every
/// warning. `two_aliases` holds `by_enc` whole under both aliases, so it
/// names its view and its mirror once each; `ends_by_arm` holds only one inner
/// arm of it under each, so it names `by_enc` by no import.
///
/// Turns red where the Rust codec prints the import line of each alias
/// (`import_lines` in the generator), which `rustc` refuses as a name
/// imported twice (E0252), and where it imports the mirror of a codec it
/// holds only as inner arms (`EncodePlan::unheld_imports`), which it warns
/// of as unused.
#[test]
fn a_document_imported_under_two_aliases_is_imported_once() {
    if !common::shared_set::rustc_present() {
        return;
    }
    let docs = Documents::new("two_aliases");
    let set: Vec<(String, String)> = [
        ("unit", one_field("unit", BYTE)),
        ("zbuf", one_field("zbuf", BYTE)),
        ("tail_only", one_field("tail_only", TAIL_PAYLOAD)),
        ("by_enc", BY_ENC.to_string()),
        ("ends_by_arm", ENDS_BY_ARM.to_string()),
        ("two_aliases", TWO_ALIASES.to_string()),
    ]
    .into_iter()
    .map(|(name, text)| (name.to_string(), text))
    .collect();
    let generated = common::shared_set::generated(&docs.0, &set, true);
    let by_enc_uses = |name: &str| -> Vec<String> {
        generated
            .code(name)
            .lines()
            .filter(|line| line.starts_with("use ") && line.contains("by_enc::"))
            .map(str::to_string)
            .collect()
    };
    for name in ["ends_by_arm", "two_aliases"] {
        let code = generated.code(name);
        assert_eq!(repeated_uses(code), Vec::<&str>::new(), "{name}:\n{code}");
    }
    assert_eq!(by_enc_uses("ends_by_arm"), Vec::<String>::new());
    assert_eq!(
        by_enc_uses("two_aliases"),
        [
            "use super::by_enc::ByEncView;",
            "use super::by_enc::ByEncOwned;"
        ]
    );
    common::shared_set::compile_alone(
        &docs.0.join("build"),
        &generated,
        &[
            "unit",
            "zbuf",
            "tail_only",
            "by_enc",
            "ends_by_arm",
            "two_aliases",
        ],
    )
    .unwrap_or_else(|refused| panic!("the set compiles: {refused}"));
}
