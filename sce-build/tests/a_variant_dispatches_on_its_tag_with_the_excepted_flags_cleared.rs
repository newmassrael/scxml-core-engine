// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §1.1: a variant dispatches on a whole field of its own with the
//! flags `tag-except` names cleared. The parser reads the attribute with the
//! reader and the resolver `entry-id-except` uses, refuses an arm value with an
//! excepted bit set and `value=` on a flag the tag covers, judges exhaustiveness
//! over the masked domain; the roles derive the covered flags from the arm and
//! keep the excepted ones' roles; a chain does not end on a covered flag. Rust
//! and Kotlin print the tag; every other backend refuses it by name.

use sce_build::forge::codec_constraints::TagPartition;
use sce_build::forge::codec_roles::{self, Derivation, ElementId};
use sce_build::forge::codec_totality::{self, RefusalKind};
use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{CodecModel, ForgeDocument};

/// The extension entry of docs/adr/0100 §1.5 without its refusals, with
/// `{tag}`, `{flags}`, `{arms}` and `{fields}` spliced in.
fn entry(tag: &str, flags: &str, arms: &str, fields: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="push_ext_entry">
  <sce:import src="qos.scxml" kind="codec" as="qos"/>
  <sce:import src="timestamp.scxml" kind="codec" as="timestamp"/>
  <sce:import src="node_id.scxml" kind="codec" as="node_id"/>
  <sce:import src="unknown_body.scxml" kind="codec" as="unknown_body"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      {flags}
    </sce:flags>
    {fields}
    <sce:variant {tag}>
      {arms}
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

const FLAGS: &str = r#"<sce:flag name="ext_id" bit="0" width="4"/>
      <sce:flag name="M" bit="4"/>
      <sce:flag name="enc" bit="5" width="2"/>
      <sce:flag name="Z" bit="7"/>"#;

const TAG: &str = r#"tag="header" tag-except="header.Z""#;

const ARMS: &str = r#"<sce:arm value="0x21" type="qos" default="true"/>
      <sce:arm value="0x42" type="timestamp"/>
      <sce:arm value="0x33" type="node_id"/>
      <sce:default type="unknown_body"/>"#;

fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(
        xml,
        sce_build::DocumentLabel::symmetric("push_ext_entry"),
    ) {
        Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
        Ok(_) => panic!("the document is a codec"),
        Err(located) => Err(located.error),
    }
}

/// The attribute-rule refusal `xml` is parsed to, as `(attr, value, rule)`.
fn rule_violated(xml: &str) -> (String, String, String) {
    match parse(xml) {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => (attr, value, rule),
            other => panic!("expected attribute-rule-violated, got {other:?}"),
        },
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed"),
    }
}

#[test]
fn a_tag_that_leaves_flags_out_is_read_and_partitioned() {
    let model = parse(&entry(TAG, FLAGS, ARMS, "")).expect("the entry parses");
    let variant = model.variant.as_ref().expect("the entry has a variant");
    assert_eq!(variant.tag_except, vec!["Z".to_string()]);
    let partition = TagPartition::of(&model).expect("the tag is the whole header");
    assert_eq!(partition.mask, 0x7f);
    assert_eq!(partition.domain_size(), Some(128));
    assert!(partition.default_admits(0x22));
    assert!(!partition.default_admits(0xa2));
}

#[test]
fn a_variant_without_tag_except_serializes_as_it_did() {
    let plain = entry(r#"tag="header""#, FLAGS, ARMS, "");
    let model = parse(&plain).expect("the entry parses");
    let ast = serde_json::to_string(&model.variant).expect("the variant serializes");
    assert!(!ast.contains("tag_except"), "{ast}");
    let masked = parse(&entry(TAG, FLAGS, ARMS, "")).expect("the entry parses");
    let ast = serde_json::to_string(&masked.variant).expect("the variant serializes");
    assert!(ast.contains(r#""tag_except":["Z"]"#), "{ast}");
}

#[test]
fn tag_except_on_a_tag_that_is_not_a_whole_flags_field_is_refused() {
    let on_a_flag = entry(
        r#"tag="header.enc" tag-except="header.Z""#,
        FLAGS,
        r#"<sce:arm value="0x1" type="qos" default="true"/><sce:default type="unknown_body"/>"#,
        "",
    );
    let (attr, _, rule) = rule_violated(&on_a_flag);
    assert_eq!(attr, "tag-except");
    assert!(rule.contains("whole field"), "{rule}");

    let plain_field = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="plain">
  <sce:import src="qos.scxml" kind="codec" as="qos"/>
  <datamodel>
    <data id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="kind" tag-except="kind.Z">
      <sce:arm value="0x1" type="qos" default="true"/>
      <sce:default type="qos"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let (attr, _, rule) = rule_violated(plain_field);
    assert_eq!(attr, "tag-except");
    assert!(rule.contains("not a <sce:flags> carrier"), "{rule}");
}

#[test]
fn tag_except_is_read_and_resolved_as_entry_id_except_is() {
    let (attr, value, rule) =
        rule_violated(&entry(r#"tag="header" tag-except="Z""#, FLAGS, ARMS, ""));
    assert_eq!((attr.as_str(), value.as_str()), ("tag-except", "Z"));
    assert!(rule.contains("whitespace-separated list"), "{rule}");

    let (_, _, rule) = rule_violated(&entry(
        r#"tag="header" tag-except="other.Z""#,
        FLAGS,
        ARMS,
        "",
    ));
    assert!(
        rule.contains("'other.Z' is not a flag of 'header'"),
        "{rule}"
    );

    let (_, _, rule) = rule_violated(&entry(
        r#"tag="header" tag-except="header.Z header.Z""#,
        FLAGS,
        ARMS,
        "",
    ));
    assert!(rule.contains("listed more than once"), "{rule}");

    // A flag the field lacks: the refusal entry-id-except gives the same
    // mistake, naming the flags the field declares.
    let (attr, _, rule) = rule_violated(&entry(
        r#"tag="header" tag-except="header.Q""#,
        FLAGS,
        ARMS,
        "",
    ));
    assert_eq!(attr, "tag-except");
    assert!(rule.contains("declares no flag 'Q'"), "{rule}");
    assert!(rule.contains("header.Z"), "{rule}");
}

#[test]
fn an_arm_value_with_an_excepted_bit_is_refused_naming_it_without_the_bit() {
    let arms = r#"<sce:arm value="0x21" type="qos" default="true"/>
      <sce:arm value="0xc2" type="timestamp"/>
      <sce:default type="unknown_body"/>"#;
    let (attr, value, rule) = rule_violated(&entry(TAG, FLAGS, arms, ""));
    assert_eq!((attr.as_str(), value.as_str()), ("value", "0xc2"));
    assert!(rule.contains("header.Z"), "{rule}");
    assert!(rule.contains("0x42"), "{rule}");

    // The default="true" arm is held to the same.
    let arms = r#"<sce:arm value="0xa1" type="qos" default="true"/>
      <sce:default type="unknown_body"/>"#;
    let (attr, value, rule) = rule_violated(&entry(TAG, FLAGS, arms, ""));
    assert_eq!((attr.as_str(), value.as_str()), ("value", "0xa1"));
    assert!(rule.contains("0x21"), "{rule}");
}

/// Turns red where `covered_flags` of `codec_roles.rs` answers the flags of a
/// carrier derived whole alone, or a masked tag's alone, or takes the flag that
/// is the tag for one the tag covers.
#[test]
fn value_on_a_flag_the_tag_covers_is_refused() {
    let flags = FLAGS.replace(
        r#"<sce:flag name="M" bit="4"/>"#,
        r#"<sce:flag name="M" bit="4" value="1"/>"#,
    );
    let (attr, value, rule) = rule_violated(&entry(TAG, &flags, ARMS, ""));
    assert_eq!((attr.as_str(), value.as_str()), ("value", "1"));
    assert!(rule.contains("'header.M' lies inside the tag"), "{rule}");

    // The flag the tag leaves out keeps its value=.
    let flags = FLAGS.replace(
        r#"<sce:flag name="Z" bit="7"/>"#,
        r#"<sce:flag name="Z" bit="7" value="1"/>"#,
    );
    parse(&entry(TAG, &flags, ARMS, "")).expect("an excepted flag may carry value=");

    // A tag that leaves none out covers it.
    let (attr, value, rule) = rule_violated(&entry(r#"tag="header""#, &flags, ARMS, ""));
    assert_eq!((attr.as_str(), value.as_str()), ("value", "1"));
    assert!(
        rule.contains(
            "'header.Z' lies inside the tag of <sce:variant tag=\"header\">, whose arm states its \
             bits"
        ),
        "{rule}"
    );

    // A flag that is the tag is a bit of a header the value presents, and may
    // state what its marked arm says.
    let flags = FLAGS.replace(
        r#"<sce:flag name="ext_id" bit="0" width="4"/>"#,
        r#"<sce:flag name="ext_id" bit="0" width="4" value="0x1"/>"#,
    );
    let arms = r#"<sce:arm value="0x1" type="qos" default="true"/>
      <sce:default type="unknown_body"/>"#;
    parse(&entry(r#"tag="header.ext_id""#, &flags, arms, ""))
        .expect("the flag a variant is tagged by may carry value=");
}

#[test]
fn exhaustiveness_is_judged_over_the_masked_domain() {
    let few = r#"<sce:arm value="0x21" type="qos" default="true"/>
      <sce:arm value="0x42" type="timestamp"/>"#;
    match parse(&entry(TAG, FLAGS, few, "")) {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::CodecVariantArmUnreachable {
                domain_size,
                arm_count,
                ..
            } => {
                assert_eq!(domain_size, Some(128));
                assert_eq!(arm_count, 2);
            }
            other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
        },
        other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
    }

    // Every tag of the 128 with Z clear named: exhaustive with no default arm,
    // where the whole byte would want 256.
    let every: String = (0..128u32)
        .map(|v| {
            let marker = if v == 0 { r#" default="true""# } else { "" };
            format!(r#"<sce:arm value="{v:#x}" type="qos"{marker}/>"#)
        })
        .collect::<Vec<_>>()
        .join("\n");
    parse(&entry(TAG, FLAGS, &every, "")).expect("128 arms cover the masked domain");
}

#[test]
fn the_covered_flags_are_the_arms_and_the_excepted_flag_keeps_its_role() {
    let gated = r#"<sce:field id="opt" sce:type="uint32" sce:byte="1" sce:bit-size="vle" sce:present-if="header.M"/>"#;
    let model = parse(&entry(TAG, FLAGS, ARMS, gated)).expect("the entry parses");
    let roles = codec_roles::classify(&model, &[]);
    let derived = |flag: &str| -> Vec<Derivation> {
        roles
            .derived()
            .find(|(id, _)| {
                **id == ElementId::Flag {
                    field: "header".to_string(),
                    flag: flag.to_string(),
                }
            })
            .map(|(_, by)| by.to_vec())
            .unwrap_or_default()
    };
    for covered in ["ext_id", "M", "enc"] {
        assert_eq!(
            derived(covered),
            vec![Derivation::VariantTag {
                default_arm_presents: true
            }],
            "header.{covered}"
        );
    }
    assert_eq!(derived("Z"), Vec::new(), "the excepted flag is presented");
    // So the header is presented whole, not derived as a tag read whole is: the
    // bits it covers are the arm's, and Z is the value's.
    let header = model
        .fields
        .iter()
        .find(|f| f.id == "header")
        .expect("the entry declares its header");
    assert!(
        codec_totality::presented(&roles, header),
        "{:?}",
        roles.derived().collect::<Vec<_>>()
    );

    // A gate on a covered flag is a check of the gate against the tag, not a
    // second derivation of the flag.
    assert!(
        roles.checks.iter().any(|check| check.field == "opt"),
        "{:?}",
        roles.checks
    );
    let totality = codec_totality::analyse(&model, &mut codec_totality::Resolved(&[]));
    assert!(totality.refuses(RefusalKind::PresentIfMismatch, "opt"));
}

/// A tag that leaves no flag out covers every flag of its field, each the
/// arm's as the field is, and a gate on one is held to the arm as above.
///
/// Turns red where `classify_with` asks a tag that leaves flags out alone which
/// flags it covers.
#[test]
fn every_flag_of_a_whole_tag_is_the_arms() {
    let gated = r#"<sce:field id="opt" sce:type="uint32" sce:byte="1" sce:bit-size="vle" sce:present-if="header.M"/>"#;
    let model = parse(&entry(r#"tag="header""#, FLAGS, ARMS, gated)).expect("the entry parses");
    let roles = codec_roles::classify(&model, &[]);
    let flag = |flag: &str| ElementId::Flag {
        field: "header".to_string(),
        flag: flag.to_string(),
    };
    for id in [
        ElementId::Field("header".to_string()),
        flag("ext_id"),
        flag("M"),
        flag("enc"),
        flag("Z"),
    ] {
        assert_eq!(
            roles
                .derived()
                .find(|(derived, _)| **derived == id)
                .map(|(_, by)| by.to_vec()),
            Some(vec![Derivation::VariantTag {
                default_arm_presents: true
            }]),
            "{id}"
        );
    }
    assert!(roles.ambiguous().is_empty(), "{:?}", roles.ambiguous());
    assert!(
        roles.checks.iter().any(|check| check.field == "opt"),
        "{:?}",
        roles.checks
    );
    let totality = codec_totality::analyse(&model, &mut codec_totality::Resolved(&[]));
    assert!(totality.refuses(RefusalKind::PresentIfMismatch, "opt"));
}

/// Turns red where `validate_cross_codec_chain_end_outside_entry_tag` asks a
/// tag that leaves flags out alone, or a tag that covers the flag by its field.
#[test]
fn a_chain_does_not_end_on_a_flag_its_entry_tag_covers() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_tag_except_chain_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let leaf = |name: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="{name}">
  <datamodel><sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/></datamodel>
</scxml>"#
        )
    };
    for name in ["qos", "timestamp", "node_id", "unknown_body"] {
        std::fs::write(dir.join(format!("{name}.scxml")), leaf(name)).expect("write leaf");
    }
    let message = |flag: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="push_message">
  <sce:import src="push_ext_entry.scxml" kind="codec" as="push_ext_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="push_ext_entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="{flag}"/>
  </datamodel>
</scxml>"#
        )
    };
    // The entry's tag, and the flag the chain ends on.
    let compile = |tag: &str, flag: &str| {
        std::fs::write(
            dir.join("push_ext_entry.scxml"),
            entry(tag, FLAGS, ARMS, ""),
        )
        .expect("write entry");
        sce_build::compile_forge_with_imports(
            &message(flag),
            sce_build::DocumentLabel::symmetric("push_message"),
            sce_build::generator::Language::Rust,
            &dir,
            &sce_build::ForgeCompileOptions::default(),
        )
    };
    // A tag that is the header whole covers Z too.
    let whole = r#"tag="header""#;
    for (tag, flag) in [(TAG, "M"), (whole, "M"), (whole, "Z")] {
        match compile(tag, flag) {
            Err(located) => match located.error {
                ForgeError::Validation(boxed) => match *boxed {
                    ValidationError::CodecConstraintOnDerivedElement {
                        codec,
                        element,
                        derived_by,
                        ..
                    } => {
                        assert_eq!(codec, "push_message");
                        assert_eq!(
                            element,
                            format!("the flag 'header.{flag}' of 'push_ext_entry'")
                        );
                        assert_eq!(derived_by, "the tag of the variant of 'push_ext_entry'");
                    }
                    other => {
                        panic!("expected codec/constraint-on-derived-element, got {other:?}")
                    }
                },
                other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
            },
            Ok(_) => panic!("a chain that ends on a covered flag must be refused"),
        }
    }
    // Ending on the flag the tag leaves out is the shape the record states.
    if let Err(located) = compile(TAG, "Z") {
        assert!(
            !matches!(
                &located.error,
                ForgeError::Validation(boxed)
                    if matches!(**boxed, ValidationError::CodecConstraintOnDerivedElement { .. })
            ),
            "a chain that ends on the excepted flag is not a second derivation: {:?}",
            located.error
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tree's fixtures, where the chain of tag-except entries is.
fn resources() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The backends that print identity dispatch (docs/adr/0100 §1.1, §1.2):
/// every backend but those that refuse it ([`refusing`]), so a backend added
/// to `Language` is held to print it until it is named as one that refuses.
fn printing() -> Vec<sce_build::generator::Language> {
    let refused = refusing();
    sce_build::generator::Language::ALL
        .iter()
        .copied()
        .filter(|lang| refused.iter().all(|(other, _)| other != lang))
        .collect()
}

/// Every backend that does not print identity dispatch yet, each with the
/// options its generation names.
fn refusing() -> Vec<(
    sce_build::generator::Language,
    sce_build::ForgeCompileOptions,
)> {
    use sce_build::generator::Language;
    [Language::Swift]
        .into_iter()
        .map(|lang| (lang, sce_build::ForgeCompileOptions::default()))
        .collect()
}

/// The options a Go generation names: Go qualifies every import by its module.
fn go_options() -> sce_build::ForgeCompileOptions {
    sce_build::ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    }
}

/// The sentence of a refusal by name, `generate/unsupported-feature`.
fn unsupported(error: ForgeError) -> String {
    match error {
        ForgeError::Generate(boxed) => match *boxed {
            sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("expected generate/unsupported-feature, got {other:?}"),
    }
}

#[test]
fn a_codec_that_holds_a_tag_except_codec_is_refused_where_that_codec_is() {
    use sce_build::generator::Language;
    let chain = resources().join("codec_variant_tag_except_chain.scxml");
    for (lang, options) in refusing() {
        let refused = sce_build::compile_forge_file(&chain, lang, &[], &options)
            .err()
            .unwrap_or_else(|| panic!("{lang:?} wrote a chain of entries it does not write"));
        let detail = unsupported(refused.error);
        assert!(
            detail.starts_with(&format!(
                "codec 'codec_variant_tag_except_chain': the codec \
                 `codec_variant_tag_except_plain` it imports is one the {lang:?} backend refuses ("
            )),
            "{lang:?}: {detail}"
        );
        assert!(detail.contains("tag-except"), "{lang:?}: {detail}");
        // The conformance schedule reads the same sentence, so no lane runs a
        // case of the chain where its backend refuses it.
        let scheduled = sce_build::codec_construct_refusal_file(&chain, &[], &options, lang)
            .expect("the chain reads")
            .expect("the chain is a codec");
        assert_eq!(scheduled.as_deref(), Some(detail.as_str()), "{lang:?}");
    }
    // Every backend that prints the construct prints the chain that holds it,
    // Go with the module its imports are qualified by.
    for lang in printing() {
        let options = match lang {
            Language::Go => go_options(),
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Python
            | Language::C11
            | Language::Swift => sce_build::ForgeCompileOptions::default(),
        };
        if let Err(refused) = sce_build::compile_forge_file(&chain, lang, &[], &options) {
            panic!(
                "{lang:?} prints the chain of tag-except entries: {:?}",
                refused.error
            );
        }
        assert_eq!(
            sce_build::codec_construct_refusal_file(&chain, &[], &options, lang)
                .expect("the chain reads"),
            Some(None),
            "{lang:?}"
        );
    }
}

/// The Python text of the fixture `name`, every file of it.
fn python(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let output = sce_build::compile_forge_file(
        &path,
        sce_build::generator::Language::Python,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("Python prints {name}: {:?}", refused.error));
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn python_reads_the_tag_with_the_excepted_flags_cleared_and_writes_it_into_the_covered_bits() {
    let text = python("codec_variant_tag_except");
    // The decode dispatches on the header with Z cleared, and the default arm
    // keeps that tag.
    assert!(text.contains("if (f_header & 0x7F) == 33:"), "{text}");
    assert!(text.contains("elif (f_header & 0x7F) == 66:"), "{text}");
    assert!(
        text.contains("body = CodecVariantTagExceptDefault(tag=(f_header & 0x7F), body=_arm)"),
        "{text}"
    );
    // The unknown tag sets no bit the tag leaves out.
    assert!(text.contains("    EXCEPT = 0x80\n"), "{text}");
    // The encode writes the arm's tag into the covered bits once, and Z stays
    // the value's or the chain's.
    assert!(
        text.contains("_c_header = (_c_header & ~0x7F) | _t_body"),
        "{text}"
    );
    assert_eq!(text.matches("_t_body = ").count(), 1, "{text}");

    // Without tag-except nothing of it is printed.
    let plain = python("codec_variant_tag_except_by_enc");
    assert!(!plain.contains("EXCEPT"), "{plain}");
}

#[test]
fn python_hands_the_default_arm_bits_of_its_tag_and_holds_the_pair_checked() {
    let text = python("codec_variant_tag_except");
    // The default arm's body is handed the encoding, bits 5 and 6 of the tag.
    assert!(
        text.contains("_arm = CodecVariantTagExceptByEnc.decode(cursor, ((f_header >> 5) & 0x3))"),
        "{text}"
    );
    // Its value is the pair of the tag and the body, checked by one
    // constructor against the arm the body holds.
    assert!(
        text.contains("class CodecVariantTagExceptDefault(DefaultPair):"),
        "{text}"
    );
    assert!(text.contains("    BIT = 5\n    MASK = 0x3\n"), "{text}");
    assert!(
        text.contains("return sce_codec_variant_tag_except_by_enc.tag(body)"),
        "{text}"
    );
    // The known arm 0x04 fixes the encoding at 0, so it holds the unit arm and
    // reads it with no tag handed.
    assert!(text.contains("elif (f_header & 0x7F) == 4:"), "{text}");
    assert!(
        text.contains("_arm = CodecVariantTagExceptUnit.decode(cursor)\n"),
        "{text}"
    );
    // The default arm whose body takes no tag keeps the dataclass it had.
    let plain = python("codec_variant_tag_except_plain");
    assert!(!plain.contains("DefaultPair"), "{plain}");
    assert!(
        plain.contains("class CodecVariantTagExceptPlainDefault:"),
        "{plain}"
    );
}

#[test]
fn a_document_that_imports_a_tag_except_codec_is_refused_where_that_codec_is() {
    let validator = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="validator" version="1.0">
  <sce:import src="codec_variant_tag_except_plain.scxml" kind="codec" as="frame"/>
  <datamodel>
    <data id="msgId" sce:type="uint8" sce:direction="in"
          sce:range-min="0" sce:range-max="255"/>
    <data id="valid" sce:type="bool" sce:direction="out"
          sce:plausibility="msgId &lt;= 255"/>
  </datamodel>
</scxml>"#;
    for (lang, options) in refusing() {
        let refused = sce_build::compile_forge_with_imports(
            validator,
            sce_build::DocumentLabel::symmetric("tag_except_validator"),
            lang,
            &resources(),
            &options,
        )
        .err()
        .unwrap_or_else(|| panic!("{lang:?} wrote a validator over a codec it does not write"));
        let detail = unsupported(refused.error);
        assert!(
            detail.contains(&format!(
                ": the codec `frame` it imports is one the {lang:?} backend refuses (codec \
                 'codec_variant_tag_except_plain': "
            )),
            "{lang:?}: {detail}"
        );
    }
    // C11 prints the codec, so a document that imports it is not refused for it.
    if let Err(refused) = sce_build::compile_forge_with_imports(
        validator,
        sce_build::DocumentLabel::symmetric("tag_except_validator"),
        sce_build::generator::Language::C11,
        &resources(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        let detail = format!("{:?}", refused.error);
        assert!(
            !detail.contains("it imports is one the C11 backend refuses"),
            "{detail}"
        );
    }
}

/// The C11 header the resource `name` generates, `{name}.h`.
fn c11_header(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(
        &path,
        sce_build::generator::Language::C11,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates on C11: {:?}", refused.error))
    .files
    .into_iter()
    .find(|(file, _)| *file == format!("{name}.h"))
    .map(|(_, text)| text)
    .unwrap_or_else(|| panic!("{name} generates `{name}.h` on C11"))
}

/// The offset of `needle` in the header `text`, which holds it.
fn at(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("the header holds `{needle}`:\n{text}"))
}

/// The C11 decode dispatches on the header with Z cleared, and the default arm
/// keeps that tag; the encode reads the arm's tag once and writes it into the
/// bits the tag covers, before the chain's override of Z, so Z keeps its role
/// and no covered flag is a fold of its own.
///
/// Turns red where `render_codec` reads the C11 tag unmasked (the `read` of
/// its `(None, C11)` arm), or where `c11_source::encode_source` folds each
/// covered flag apart, reads the tag once per flag, or writes it after Z's
/// override.
#[test]
fn a_c11_variant_reads_its_tag_masked_and_writes_it_into_the_covered_bits() {
    let text = c11_header("codec_variant_tag_except_plain");
    at(&text, "switch ((uint8_t)(out->header & 0x7F)) {");
    at(
        &text,
        "out->body.default_tag = (uint8_t)(out->header & 0x7F);",
    );
    assert_eq!(
        text.matches("uint64_t _t_body = 0;").count(),
        1,
        "the tag is read once:\n{text}"
    );
    let covered = at(
        &text,
        "_f_header = (_f_header & ~0x7Full) | (_t_body & 0x7Full);",
    );
    let z = at(&text, "if (overrides.header_z.present) {");
    assert!(
        covered < z,
        "the tag is written before Z's override:\n{text}"
    );
    for apart in [
        "(_t_body & 0xFull)",
        "(_t_body & 0x1ull)",
        "(_t_body & 0x3ull)",
    ] {
        assert!(
            !text.contains(apart),
            "no covered flag is folded apart: {apart}\n{text}"
        );
    }
    // The chain of such entries is printed, and ends its entries on Z by their
    // overrides.
    let chain = c11_header("codec_variant_tag_except_chain");
    at(
        &chain,
        "_o.header_z = sce_optional_bool_some(_i + 1u < _e_extensions.count);",
    );
}

/// The Kotlin file the resource `name` generates, the one that declares its
/// data class.
fn kotlin_file(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let output = sce_build::compile_forge_file(
        &path,
        sce_build::generator::Language::Kotlin,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates on Kotlin: {:?}", refused.error));
    output
        .files
        .into_iter()
        .find(|(file, _)| file.ends_with(".kt"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates no Kotlin file"))
}

/// Kotlin prints a tag that leaves flags out: the decode dispatches on the
/// carrier masked by the partition, the class of the default arm's tag refuses
/// a tag that sets an excepted bit, and the encode writes the arm's tag into
/// the bits the tag covers once, whole, and leaves `Z` to the value and to
/// the chain that sets it.
///
/// Turns red where the Kotlin arm of `render_codec`'s `tag_match_expr` reads
/// the whole carrier, where `kotlin_source::unknown_tag_declaration` drops
/// its `except` test, or where `encode_source` folds the tag once per
/// covered flag or into the excepted bit.
#[test]
fn kotlin_prints_a_tag_that_leaves_flags_out() {
    let text = kotlin_file("codec_variant_tag_except_plain");
    for needle in [
        "when ((header.toInt() and 0x7F)) {",
        "CodecVariantTagExceptPlainUnknownTag.of((header.toInt() and 0x7F).toUByte())",
        "else -> if ((tag.toUInt() and 0x80u) != 0x0u) null else \
         CodecVariantTagExceptPlainUnknownTag(tag)",
        "fun fewest(): CodecVariantTagExceptPlainUnknownTag = \
         CodecVariantTagExceptPlainUnknownTag(0x0u.toUByte())",
        "_u_header = (_u_header and 0x7Fu.inv()) or _t_body.toUInt()\n",
        "overrides?.header_Z?.let {",
    ] {
        assert!(text.contains(needle), "the file holds `{needle}`:\n{text}");
    }
    assert_eq!(
        text.matches("val _t_body: ULong").count(),
        1,
        "the tag is derived once for every covered flag:\n{text}"
    );
    assert!(
        !text.contains("when (header.toInt()) {"),
        "the decode does not dispatch on the whole carrier:\n{text}"
    );
}
