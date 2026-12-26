// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §2: a variant refuses the tags its rules cover
//! (`<sce:refuse mask value [feature]>`), after its arms and before its default
//! arm. The parser reads each rule in document order, holds its mask and value
//! to the tag's bits, refuses a rule that covers no tag outside the arms, and
//! judges exhaustiveness as a partition into arms, rules in force in every
//! build and the default arm; a caller's tag is judged where its importer
//! dispatches it. The Rust printer refuses a covered tag with the rule's
//! ordinal and leaves it out of the default arm's tags, a rule under a feature
//! under its `cfg`; every other backend refuses the codec by name.

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::{CodecModel, ForgeDocument};
use sce_build::generator::Language;

/// A codec named `refusing_frame` on the four-bit `kind` of its header,
/// whose variant's children are `{children}`. Its arms hold the bodies of the
/// tree's fixtures.
fn codec(children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="refusing_frame">
  <sce:import src="codec_variant_tag_except_qos.scxml" kind="codec" as="codec_variant_tag_except_qos"/>
  <sce:import src="codec_variant_tag_except_unit.scxml" kind="codec" as="codec_variant_tag_except_unit"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
      <sce:flag name="more" bit="7"/>
    </sce:flags>
    <sce:variant tag="header.kind">
      <sce:arm value="0x1" type="codec_variant_tag_except_qos" default="true"/>
      <sce:arm value="0x2" type="codec_variant_tag_except_unit"/>
      {children}
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

/// The same codec on a two-bit `kind`, whose arms name 0 and 1.
fn narrow(children: &str) -> String {
    codec(children)
        .replace(r#"bit="0" width="4""#, r#"bit="0" width="2""#)
        .replace(r#"value="0x1" type"#, r#"value="0x0" type"#)
        .replace(r#"value="0x2" type"#, r#"value="0x1" type"#)
}

fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(
        xml,
        sce_build::DocumentLabel::symmetric("refusing_frame"),
    ) {
        Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
        Ok(_) => panic!("the document is a codec"),
        Err(located) => Err(located.error),
    }
}

/// The validation refusal `xml` is parsed to.
fn refused_at_parse(xml: &str) -> ValidationError {
    match parse(xml) {
        Err(ForgeError::Validation(boxed)) => *boxed,
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed"),
    }
}

/// The grammar's refusal of `xml`: the schema's message, which the
/// parser's own check of the same rule stands behind where the schema is
/// not shipped.
fn refused_by_grammar(xml: &str) -> String {
    match parse(xml) {
        Err(ForgeError::Xml(error)) => {
            let text = format!("{error:?}");
            assert!(text.contains("SchemaValidation"), "{text}");
            text
        }
        Err(other) => panic!("expected the schema's refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed"),
    }
}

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

/// The fixture `name` of the tree, parsed.
fn fixture(name: &str) -> CodecModel {
    let path = resources().join(format!("{name}.scxml"));
    let xml = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    match sce_build::forge::parser::parse_forge(&xml, sce_build::DocumentLabel::symmetric(name)) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        other => panic!(
            "{name} parses as a codec: {:?}",
            other.err().map(|e| e.error)
        ),
    }
}

/// The Rust unit the fixture `name` generates.
fn rust_unit(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Rust, &[], &options(Language::Rust))
        .unwrap_or_else(|e| panic!("{name} generates for Rust: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.rs"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{name}.rs`"))
}

/// Turns red where `parse_codec_variant` stops reading `<sce:refuse>`, reads
/// its rules out of document order, or loses an author's spelling or feature.
#[test]
fn each_rule_is_read_in_document_order_with_its_spelling() {
    let model = fixture("codec_variant_refuse");
    let variant = model.variant.as_ref().expect("the fixture is a variant");
    let read: Vec<_> = variant
        .refusals
        .iter()
        .map(|r| {
            (
                r.mask,
                r.mask_text.as_str(),
                r.value,
                r.value_text.as_str(),
                r.feature.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (0xC, "0xC", 0xC, "0xC", None),
            (0xF, "0xF", 0x8, "0x8", Some("strict-refusal")),
        ]
    );
    let in_force: Vec<usize> = variant
        .unconditional_refusals()
        .map(|(ordinal, _)| ordinal)
        .collect();
    assert_eq!(in_force, vec![0]);
    assert!(variant.default_arm.is_some());
}

/// Turns red where `refusals` loses its `skip_serializing_if`, or a refusal
/// serializes its spelling or a feature it does not name.
#[test]
fn a_variant_that_refuses_nothing_serializes_as_it_did() {
    let plain = parse(&codec(
        r#"<sce:default type="codec_variant_tag_except_unit"/>"#,
    ))
    .expect("the variant parses");
    let ast = serde_json::to_string(&plain.variant).expect("the variant serializes");
    assert!(!ast.contains("refusals"), "{ast}");

    let model = fixture("codec_variant_refuse");
    let ast = serde_json::to_string(&model.variant).expect("the variant serializes");
    assert!(
        ast.contains(
            r#""refusals":[{"mask":12,"value":12},{"mask":15,"value":8,"feature":"strict-refusal"}]"#
        ),
        "{ast}"
    );
    assert!(!ast.contains("mask_text"), "{ast}");
}

/// Turns red where a `<sce:refuse>` without its mask, or with a value that
/// is no unsigned integer, is let through.
#[test]
fn a_rule_states_its_mask_and_value_as_numbers() {
    let missing = refused_by_grammar(&codec(r#"<sce:refuse value="0x8"/>"#));
    assert!(
        missing.contains("The attribute 'mask' is required but missing"),
        "{missing}"
    );
    match refused_at_parse(&codec(r#"<sce:refuse mask="0xF" value="eight"/>"#)) {
        ValidationError::NumericParse { attr, value, .. } => {
            assert_eq!((attr.as_str(), value.as_str()), ("value", "eight"));
        }
        other => panic!("expected an unreadable value, got {other:?}"),
    }
}

/// Turns red where `parse_codec_variant` stops holding a rule's mask and value
/// to the tag's bits, or a feature to Cargo's spelling.
#[test]
fn a_rule_lies_inside_the_bits_of_its_tag() {
    match refused_at_parse(&codec(r#"<sce:refuse mask="0x10" value="0x0"/>"#)) {
        ValidationError::AttributeRuleViolated {
            attr, value, rule, ..
        } => {
            assert_eq!((attr.as_str(), value.as_str()), ("mask", "0x10"));
            assert_eq!(
                rule,
                "a mask inside the 4 bits of the tag 'header.kind', at most 0xf"
            );
        }
        other => panic!("expected the mask held to the tag's bits, got {other:?}"),
    }
    match refused_at_parse(&codec(r#"<sce:refuse mask="0xF" value="0x18"/>"#)) {
        ValidationError::AttributeRuleViolated { attr, value, .. } => {
            assert_eq!((attr.as_str(), value.as_str()), ("value", "0x18"));
        }
        other => panic!("expected the value held to the tag's bits, got {other:?}"),
    }
    let spelled = refused_by_grammar(&codec(
        r#"<sce:refuse mask="0xF" value="0x8" feature="Strict"/>
      <sce:default type="codec_variant_tag_except_unit"/>"#,
    ));
    assert!(spelled.contains("attribute 'feature'"), "{spelled}");
}

/// Turns red where a rule that covers no tag outside the arms, or none at
/// all, is let through.
#[test]
fn a_rule_that_covers_no_tag_outside_the_arms_is_unreachable() {
    let unreachable = |children: &str| match refused_at_parse(&codec(children)) {
        ValidationError::CodecVariantRefuseUnreachable {
            tag,
            mask,
            value,
            reason,
            ..
        } => (tag, mask, value, reason),
        other => panic!("expected codec/variant-refuse-unreachable, got {other:?}"),
    };
    let default = r#"<sce:default type="codec_variant_tag_except_unit"/>"#;
    assert_eq!(
        unreachable(&format!(r#"<sce:refuse mask="0xF" value="0x2"/>{default}"#)),
        (
            "header.kind".to_string(),
            "0xF".to_string(),
            "0x2".to_string(),
            "every tag it covers is one an arm names".to_string()
        )
    );
    assert_eq!(
        unreachable(&format!(r#"<sce:refuse mask="0x1" value="0x3"/>{default}"#)).3,
        "its value 0x3 sets a bit its mask 0x1 does not read"
    );
    // A rule that covers an arm's tag and others refuses the others: the arm
    // is tested first.
    parse(&codec(&format!(
        r#"<sce:refuse mask="0xE" value="0x2"/>{default}"#
    )))
    .expect("the rule covers 0x3 beside the arm 0x2");
}

/// Turns red where the grammar stops bounding the rules of a variant at the
/// number `MAX_REFUSALS` states.
#[test]
fn a_variant_states_at_most_256_rules() {
    let rules = |count: u64| -> String {
        (0..count)
            .map(|i| format!(r#"<sce:refuse mask="0xFFFF" value="{:#x}"/>"#, 0x100 + i))
            .collect::<Vec<_>>()
            .join("\n      ")
    };
    let wide = |count: u64| {
        codec(&format!(
            "{}\n      <sce:default type=\"codec_variant_tag_except_unit\"/>",
            rules(count)
        ))
        .replace(
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
      <sce:flag name="more" bit="7"/>
    </sce:flags>"#,
            r#"<sce:field id="kind" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>"#,
        )
        .replace(r#"tag="header.kind""#, r#"tag="kind""#)
    };
    let model = parse(&wide(256)).expect("256 rules parse");
    assert_eq!(model.variant.expect("a variant").refusals.len(), 256);
    assert_eq!(sce_build::forge::model::MAX_REFUSALS, 256);
    let past = refused_by_grammar(&wide(257));
    assert!(
        past.contains("Element '{http://sce.dev/ext}refuse': This element is not expected"),
        "{past}"
    );
}

/// Turns red where exhaustiveness counts a rule under a feature, stops
/// counting a rule in force, or lets a default arm that reaches no tag through.
#[test]
fn exhaustiveness_is_a_partition_into_arms_rules_and_the_default() {
    // The arms 0 and 1 and a rule of 2 and 3 cover the two-bit kind.
    let model = parse(&narrow(r#"<sce:refuse mask="0x2" value="0x2"/>"#))
        .expect("the arms and the rule cover the domain");
    assert!(model.variant.expect("a variant").default_arm.is_none());

    // A rule under a feature leaves its tags to no destination in a build
    // without the feature.
    match refused_at_parse(&narrow(
        r#"<sce:refuse mask="0x2" value="0x2" feature="strict"/>"#,
    )) {
        ValidationError::CodecVariantArmUnreachable { left, .. } => assert_eq!(
            left.as_deref(),
            Some("in a build without the feature 'strict', the tag 0x2 reaches no arm and no refusal")
        ),
        other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
    }
    // A variant that refuses nothing names no tag left, as before.
    match refused_at_parse(&narrow("")) {
        ValidationError::CodecVariantArmUnreachable { left, .. } => assert_eq!(left, None),
        other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
    }

    // Where the arms and the rules in force already cover the domain, a
    // default arm reaches no tag.
    match refused_at_parse(&narrow(
        r#"<sce:refuse mask="0x2" value="0x2"/>
      <sce:default type="codec_variant_tag_except_unit"/>"#,
    )) {
        ValidationError::CodecVariantDefaultUnreachable { tag, body, .. } => {
            assert_eq!(
                (tag.as_str(), body.as_str()),
                ("header.kind", "codec_variant_tag_except_unit")
            );
        }
        other => panic!("expected codec/variant-default-unreachable, got {other:?}"),
    }
    // Under a feature, the default keeps the rule's tags where it is off.
    parse(&narrow(
        r#"<sce:refuse mask="0x2" value="0x2" feature="strict"/>
      <sce:default type="codec_variant_tag_except_unit"/>"#,
    ))
    .expect("the default arm keeps 2 and 3 where strict is off");
}

/// Turns red where `validate_cross_codec_variant_dispatch` stops holding the
/// rules of a body whose tag its caller hands to the bits of the flag the
/// importer dispatches it on.
#[test]
fn a_rule_on_a_callers_tag_lies_inside_the_flag_it_is_dispatched_on() {
    let parent = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="little"
       name="refusing_parent">
  <sce:import src="codec_variant_tag_except_qos.scxml" kind="codec" as="codec_variant_tag_except_qos"/>
  <sce:import src="codec_variant_refuse_by_enc.scxml" kind="codec" as="codec_variant_refuse_by_enc">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="3"/>
      <sce:flag name="enc" bit="4" width="WIDTH"/>
    </sce:flags>
    <sce:variant tag="header.kind">
      <sce:arm value="0x1" type="codec_variant_tag_except_qos" default="true"/>
      <sce:arm value="0x2" type="codec_variant_refuse_by_enc"/>
      <sce:default type="codec_variant_tag_except_qos"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let compile = |width: &str| {
        sce_build::compile_forge_with_imports(
            &parent.replace("WIDTH", width),
            sce_build::DocumentLabel::symmetric("refusing_parent"),
            Language::Rust,
            &resources(),
            &options(Language::Rust),
        )
    };
    compile("2").expect("the rule 0x3 of the body lies inside two bits");
    match compile("1").err().map(|e| e.error) {
        Some(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => {
                assert_eq!((attr.as_str(), value.as_str()), ("mask", "0x3"));
                assert!(
                    rule.contains("inside the 1 bits of the flag 'header.enc'"),
                    "{rule}"
                );
            }
            other => panic!("expected the body's rule held to one bit, got {other:?}"),
        },
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

/// Turns red where the records of a sequence or the dispatch of a peeked tag
/// answer a covered tag with its refusal and not with the rule's ordinal, which
/// the error does not hold (docs/adr/0100 §8, amendment of 2026-12-25), or the
/// records stop answering it.
#[test]
fn the_records_and_the_dispatch_of_a_peeked_tag_keep_the_rule_that_refused_it() {
    let path = resources().join("codec_variant_refuse_peeked.scxml");
    let options = sce_build::ForgeCompileOptions {
        views: true,
        ..Default::default()
    };
    let code: String = sce_build::compile_forge_file(&path, Language::Rust, &[], &options)
        .unwrap_or_else(|e| panic!("the peeked refusal generates for Rust: {:?}", e.error))
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    for held in [
        "self.0.refuse_tag(0);",
        "=> Err(cursor.refuse_tag(0)),",
        "pub const fn refused_rule(&self) -> Option<u8> {",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    assert!(!code.contains("TagRefused {"), "{code}");
}

/// Turns red where the Rust decode stops refusing a covered tag after the arms
/// with the rule's ordinal, drops a rule's `cfg`, or the default arm's tag
/// stops leaving the covered tags out in each build.
#[test]
fn the_rust_decode_refuses_a_covered_tag_by_its_ordinal() {
    let code = rust_unit("codec_variant_refuse");
    for held in [
        "_t if ::sce_forge_runtime::codec::TagSpace::rule_covers(u64::from(_t), 0xc, 0xc) => \
         cursor.refuse_tag(0),",
        "#[cfg(feature = \"strict-refusal\")]",
        "0xf, 0x8) => cursor.refuse_tag(1),",
        "pub const REFUSALS: &[(u64, u64)] = &[(0xc, 0xc), (0xf, 0x8)];",
        ".refusing(&[(0xc, 0xc, true), (0xf, 0x8, cfg!(feature = \"strict-refusal\"))])",
        "_ if ::sce_forge_runtime::codec::TagSpace::rule_covers(tag as u64, 0xc, 0xc) => None,",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    // A peek-byte flag's rule refuses the tag it peeks, the frame unread.
    let peeked = rust_unit("codec_variant_refuse_peeked");
    assert!(
        peeked.contains("TagSpace::rule_covers(u64::from(_t), 0x2, 0x2)"),
        "{peeked}"
    );
}

/// Turns red where a backend that prints no rule writes a codec that states
/// one, or names it otherwise than by its mask and value.
#[test]
fn a_backend_that_prints_no_rule_refuses_the_codec_by_name() {
    let path = resources().join("codec_variant_refuse_peeked.scxml");
    for &lang in Language::ALL {
        if matches!(lang, Language::Rust) {
            continue;
        }
        let detail = match sce_build::compile_forge_file(&path, lang, &[], &options(lang))
            .err()
            .unwrap_or_else(|| panic!("{lang:?} generated a codec it prints no rule of"))
            .error
        {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
            },
            other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
        };
        assert_eq!(
            detail,
            format!(
                "codec 'codec_variant_refuse_peeked': the <sce:refuse mask=\"0x2\" value=\"0x2\"> \
                 of its variant, which refuses the tags it covers, has no {lang:?} lowering yet"
            )
        );
    }
}
