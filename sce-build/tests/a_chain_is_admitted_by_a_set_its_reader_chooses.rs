// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0199: a chain that states which entries it admits is judged by a
//! set its reader chooses, its known identities may be known only in a build
//! with a feature and may read their bodies by a codec of their own, and it may
//! reserve a value of its entries' carrier.
//!
//! A codec document names its sets (`<sce:admission-set>`), each rule one of
//! two words; a chain states its reserved value with `reserved-flag` and
//! `reserved-value`, both or neither and only beside its admission; a
//! `<sce:known>` names a `feature` in a build feature's grammar and a `body`,
//! the alias of a codec import whose decode takes no input, read from the bytes
//! after the entry's carrier, which is then the entry codec's first field. Each
//! part that breaks one of these is refused by name. What a participant's read
//! does with each set, frame by frame, is held by `chain::tests` in the runtime
//! and by the document vectors of `forge_conformance.rs`.

use crate::common;

use std::path::{Path, PathBuf};

use common::chain_site::number as site_number;
use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::{BitSize, CodecModel, ForgeDocument, TlvAdmission};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the entry codec `codec_chain_admit_entry` and the
/// codecs a body is read by are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// A codec of a chain of `codec_chain_admit_entry` (`ext_id` at bits 0 to 3,
/// `M` at bit 4, `Z` at bit 7), the chain carrying `attrs` and holding
/// `children`, the root holding `sets` before its data model. It imports a
/// codec of one VLE value as `zint_body`.
fn chain(sets: &str, attrs: &str, children: &str) -> String {
    chain_importing("", sets, attrs, children)
}

/// The imports of codecs no body may be read by: one whose decode takes a flag
/// input as `flag_body`, one whose variant's tag its caller supplies as
/// `tagless_body`, and an enum as `nrc`.
const NO_BODY: &str = r#"<sce:import src="codec_chain_flag_entry.scxml" kind="codec" as="flag_body"/>
  <sce:import src="codec_source_leaf.scxml" kind="codec" as="tagless_body"/>
  <sce:import src="enum_uds_nrc.scxml" kind="enum" as="nrc"/>"#;

/// [`chain`], the root importing `imports` besides.
fn chain_importing(imports: &str, sets: &str, attrs: &str, children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <sce:import src="codec_zenoh_ext_zint.scxml" kind="codec" as="zint_body"/>
  {imports}
  {sets}
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_chain_admit_entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="Z" max-depth="4"
                   entry-id="header" entry-id-except="header.Z"
                   {attrs}>
      {children}
    </sce:tlv-chain>
  </datamodel>
</scxml>"#
    )
}

/// The admission every chain below states but where a case leaves it out.
const ADMITS: &str = r#"unknown-mandatory="refuse" mandatory-flag="header.M""#;

/// Two sets: one that reads past what it may, one that refuses all of it.
const SETS: &str = r#"<sce:admission-set name="lenient" unknown-mandatory="read-past"/>
  <sce:admission-set name="strict" unknown-mandatory="refuse" reserved="refuse" unread-body="refuse"/>"#;

/// docs/adr/0199, amendment of 2026-12-10: a set that reads the body of the
/// identity 0x1 of the chain `exts` by the codec `zint_body` in place of the
/// document's, and refuses the bytes it leaves unread.
const AUDIT: &str = r#"<sce:admission-set name="audit" unread-body="refuse">
    <sce:body chain="exts" id="0x1" codec="zint_body"/>
  </sce:admission-set>"#;

/// The codec `xml` parses to, its grammar first where the build runs it.
fn parsed(xml: &str) -> CodecModel {
    match sce_build::forge::parser::parse_forge(xml, DocumentLabel::symmetric("push_message")) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        Ok(_) => panic!("the document is a codec"),
        Err(located) => panic!("the document parses: {:?}", located.error),
    }
}

/// The admission of the chain `exts` of `m`.
fn admission(m: &CodecModel) -> &TlvAdmission {
    let exts = m
        .fields
        .iter()
        .find(|f| f.id == "exts")
        .expect("the codec holds the chain");
    match &exts.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission,
        other => panic!("the chain states its admission: {other:?}"),
    }
}

/// What `xml` generates to for Rust with its views, its imports read from the
/// tree's fixtures under `dir`.
fn generated_in(xml: &str, dir: &Path) -> Result<String, ForgeError> {
    sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric("push_message"),
        Language::Rust,
        dir,
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .map(|out| {
        out.files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|located| located.error)
}

/// The validation refusal `xml` is generated to.
fn validation(xml: &str) -> ValidationError {
    match generated_in(xml, &resources()) {
        Err(ForgeError::Validation(boxed)) => *boxed,
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document generated:\n{xml}"),
    }
}

/// The attribute, its value and the rule of the attribute refusal `xml` is
/// generated to.
fn attribute_refusal(xml: &str) -> (String, String, String, String) {
    match validation(xml) {
        ValidationError::AttributeRuleViolated {
            element,
            attr,
            value,
            rule,
        } => (element, attr, value, rule),
        other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
    }
}

#[test]
fn a_document_states_its_sets_and_a_chain_its_reserved_value_features_and_bodies() {
    let m = parsed(&chain(
        SETS,
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf""#),
        r#"<sce:known id="0x1" mandatory="false" body="zint_body"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse" feature="transport-shm"/>
      <sce:known id="0x3" mandatory="false"/>"#,
    ));
    let sets: Vec<(&str, bool, bool, bool)> = m
        .admission_sets
        .iter()
        .map(|set| {
            (
                set.name.as_str(),
                set.refuse_unknown_mandatory,
                set.refuse_reserved,
                set.refuse_unread_body,
            )
        })
        .collect();
    // A rule a set does not state is the document's admission of
    // docs/adr/0173 decision 5.
    assert_eq!(
        sets,
        vec![
            ("lenient", false, false, false),
            ("strict", true, true, true)
        ]
    );
    let admission = admission(&m);
    let reserved = admission
        .reserved
        .as_ref()
        .expect("the chain reserves a value");
    assert_eq!(
        (
            reserved.carrier.as_str(),
            reserved.flag.as_str(),
            reserved.value
        ),
        ("header", "ext_id", 0xf)
    );
    let known: Vec<(u64, Option<&str>, Option<&str>)> = admission
        .known
        .iter()
        .map(|k| (k.id, k.feature.as_deref(), k.body.as_deref()))
        .collect();
    assert_eq!(
        known,
        vec![
            (1, None, Some("zint_body")),
            (2, Some("transport-shm"), None),
            (3, None, None)
        ]
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain states what its own rule
/// does with an entry of the value it reserves; one that says nothing, or that
/// it reads it, is the chain it was, its serialized form without the key.
///
/// Turns red where `parse_tlv_reserved` of `parser.rs` reads the word otherwise,
/// or where `TlvReserved` writes the default out.
#[test]
fn a_chain_states_whether_its_own_rule_refuses_the_value_it_reserves() {
    for (rule, refuses) in [
        ("", false),
        (r#" reserved="read""#, false),
        (r#" reserved="refuse""#, true),
    ] {
        let m = parsed(&chain(
            "",
            &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf"{rule}"#),
            r#"<sce:known id="0x1" mandatory="false"/>"#,
        ));
        let reserved = admission(&m)
            .reserved
            .as_ref()
            .expect("the chain reserves a value");
        assert_eq!((reserved.value, reserved.refuse), (0xf, refuses), "{rule}");
        let ast = serde_json::to_value(reserved).expect("the reserved value serializes");
        assert_eq!(
            ast.get("refuse"),
            refuses.then_some(&serde_json::Value::Bool(true)),
            "{rule}: {ast}"
        );
    }
}

/// A word the chain's own rule does not take: the grammar refuses it first
/// where it runs, and the parser in its own words where it does not.
#[test]
fn a_rule_of_a_reserved_value_that_is_no_word_it_takes_is_refused() {
    let attrs =
        format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf" reserved="maybe""#);
    let refused = match sce_build::forge::parser::parse_forge(
        &chain("", &attrs, r#"<sce:known id="0x1" mandatory="false"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a rule that is no word it takes must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/invalid-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

#[test]
fn a_document_that_states_none_of_it_keeps_its_ast() {
    let m = parsed(&chain(
        "",
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    ));
    let ast = serde_json::to_value(&m).expect("the codec serializes");
    assert!(
        ast.get("admission_sets").is_none(),
        "a document that names no set carries no key: {ast}"
    );
    let text = ast.to_string();
    for key in [
        "\"reserved\"",
        "\"feature\"",
        "\"body\"",
        "\"bodies\"",
        "\"place_by_identity\"",
    ] {
        assert!(
            !text.contains(key),
            "a chain that states none of docs/adr/0199 carries no {key}: {text}"
        );
    }
    // The mark is a part of every known identity (amendment of 2026-12-10).
    assert!(text.contains("\"mandatory\":false"), "{text}");
}

/// docs/adr/0199, amendment of 2026-12-10: every `<sce:known>` states the
/// mandatory mark its identity's entries bear, `true` or `false`.
#[test]
fn a_known_identity_states_the_mandatory_mark_its_entries_bear() {
    let m = parsed(&chain(
        "",
        ADMITS,
        r#"<sce:known id="0x1" mandatory="true"/>
      <sce:known id="0x2" mandatory="false"/>"#,
    ));
    let marks: Vec<(u64, bool)> = admission(&m)
        .known
        .iter()
        .map(|k| (k.id, k.mandatory))
        .collect();
    assert_eq!(marks, vec![(1, true), (2, false)]);
}

/// docs/adr/0199, amendment of 2026-12-10: a `<sce:known>` that states no
/// mandatory mark is refused: by the grammar where the build checks it, and
/// by the parser, which names the element and the attribute, where it does
/// not (`cargo test -p sce-build --no-default-features --test codec_sets --
/// a_chain_is_admitted_by_a_set_its_reader_chooses::`).
///
/// Turns red where `parse_tlv_admission` of `parser.rs` reads a missing
/// `mandatory` as a default, or where the grammar's `known` element leaves
/// it optional.
#[test]
fn a_known_identity_that_states_no_mark_is_refused() {
    let refused = match sce_build::forge::parser::parse_forge(
        &chain("", ADMITS, r#"<sce:known id="0x1" repeat="refuse"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a known identity that states no mark must be refused"),
    };
    if cfg!(feature = "xsd") {
        assert_eq!(
            refused.diagnostic_payload().code.as_str(),
            "xml/schema-validation"
        );
        return;
    }
    match refused.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::MissingAttribute { element, attr } => {
                assert_eq!(
                    (element.as_str(), attr.as_str()),
                    ("<sce:known id='0x1'>", "mandatory")
                );
            }
            other => panic!("expected validation/missing-attribute, got {other:?}"),
        },
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

/// A mark that is not `true` or `false` is refused: by the grammar where the
/// build checks it, and by the parser, which names the attribute, where it
/// does not.
#[test]
fn a_mark_that_is_no_word_it_takes_is_refused() {
    let refused = match sce_build::forge::parser::parse_forge(
        &chain("", ADMITS, r#"<sce:known id="0x1" mandatory="yes"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a mark that is no word it takes must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/invalid-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

#[test]
fn a_set_named_twice_is_refused() {
    let sets = r#"<sce:admission-set name="strict" reserved="refuse"/>
  <sce:admission-set name="strict"/>"#;
    match sce_build::forge::parser::parse_forge(
        &chain(sets, ADMITS, r#"<sce:known id="0x1" mandatory="false"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => match located.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::AttributeRuleViolated {
                    attr, value, rule, ..
                } => {
                    assert_eq!((attr.as_str(), value.as_str()), ("name", "strict"));
                    assert!(rule.contains("no other"), "{rule}");
                }
                other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
            },
            other => panic!("expected a validation refusal, got {other:?}"),
        },
        Ok(_) => panic!("a set named twice must be refused"),
    }
}

/// A set whose rule is no word it takes: the grammar refuses it first where it
/// runs, and the parser in its own words where it does not (the browser build,
/// `cargo test -p sce-build --no-default-features --test codec_sets --
/// a_chain_is_admitted_by_a_set_its_reader_chooses::`).
#[test]
fn a_rule_of_a_set_that_is_no_word_it_takes_is_refused() {
    let sets = r#"<sce:admission-set name="strict" unread-body="maybe"/>"#;
    let refused = match sce_build::forge::parser::parse_forge(
        &chain(sets, ADMITS, r#"<sce:known id="0x1" mandatory="false"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a rule that is no word it takes must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/invalid-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

#[test]
fn a_reserved_value_without_its_other_attribute_or_its_admission_is_refused() {
    for (attrs, stated, missing) in [
        (
            format!(r#"{ADMITS} reserved-flag="header.ext_id""#),
            r#"reserved-flag="header.ext_id""#,
            "reserved-value",
        ),
        (
            format!(r#"{ADMITS} reserved-value="0xf""#),
            r#"reserved-value="0xf""#,
            "reserved-flag",
        ),
        (
            r#"reserved-flag="header.ext_id" reserved-value="0xf""#.to_string(),
            r#"reserved-flag="header.ext_id""#,
            r#"unknown-mandatory="refuse""#,
        ),
        // The chain's own rule of a value it does not reserve, with its
        // admission and without.
        (
            format!(r#"{ADMITS} reserved="refuse""#),
            r#"reserved="refuse""#,
            "reserved-flag",
        ),
        (
            r#"reserved="refuse""#.to_string(),
            r#"reserved="refuse""#,
            r#"unknown-mandatory="refuse""#,
        ),
    ] {
        match validation(&chain("", &attrs, "")) {
            ValidationError::CodecChainAdmissionIncomplete {
                stated: said,
                missing: needed,
                ..
            } => assert_eq!(
                (said.as_str(), needed.as_str()),
                (stated, missing),
                "{attrs}"
            ),
            other => panic!("expected codec/chain-admission-incomplete, got {other:?}"),
        }
    }
}

#[test]
fn a_reserved_flag_of_no_flag_of_the_carrier_or_a_value_past_it_is_refused() {
    for flag in ["header.nope", "kind.ext_id"] {
        let (element, attr, value, rule) = attribute_refusal(&chain(
            "",
            &format!(r#"{ADMITS} reserved-flag="{flag}" reserved-value="1""#),
            r#"<sce:known id="0x1" mandatory="false"/>"#,
        ));
        assert_eq!(element, "<sce:tlv-chain id='exts'>");
        assert_eq!((attr.as_str(), value.as_str()), ("reserved-flag", flag));
        assert!(
            rule.ends_with("whose flags are header.ext_id, header.M, header.Z"),
            "{rule}"
        );
    }
    let (_, attr, value, rule) = attribute_refusal(&chain(
        "",
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0x10""#),
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    ));
    assert_eq!((attr.as_str(), value.as_str()), ("reserved-value", "0x10"));
    assert_eq!(rule, "the flag 'header.ext_id' holds 4 bits (0..=15)");
}

#[test]
fn a_known_identity_that_holds_the_reserved_value_is_refused() {
    let xml = chain(
        "",
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0b11""#),
        r#"<sce:known id="0x1" mandatory="false"/><sce:known id="0x3" mandatory="false"/>"#,
    );
    match validation(&xml) {
        ValidationError::CodecChainKnownIdOutsideIdentity { id, why, .. } => {
            assert_eq!(id, "0x3");
            assert_eq!(
                why,
                "holds the value 0b11 the chain reserves of 'header.ext_id'"
            );
        }
        other => panic!("expected codec/chain-known-id-outside-identity, got {other:?}"),
    }
}

/// docs/adr/0199, amendment of 2026-12-10: the mandatory mark is a bit of the
/// identity, whole, so a value reserved of it is held by each known identity
/// that states that mark, which is refused, and by none that states the other.
///
/// Turns red where `resolve_chain_admission` of `generator.rs` judges the
/// reserved value against the identity with its mark clear.
#[test]
fn a_value_reserved_of_the_mark_is_held_by_the_identities_that_state_it() {
    let reserved = format!(r#"{ADMITS} reserved-flag="header.M" reserved-value="1""#);
    let xml = chain(
        SETS,
        &reserved,
        r#"<sce:known id="0x1" mandatory="false"/><sce:known id="0x3" mandatory="true"/>"#,
    );
    match validation(&xml) {
        ValidationError::CodecChainKnownIdOutsideIdentity { id, why, .. } => {
            assert_eq!(id, "0x3");
            assert_eq!(why, "holds the value 1 the chain reserves of 'header.M'");
        }
        other => panic!("expected codec/chain-known-id-outside-identity, got {other:?}"),
    }
    let xml = chain(
        SETS,
        &reserved,
        r#"<sce:known id="0x1" mandatory="false"/><sce:known id="0x3" mandatory="false"/>"#,
    );
    generated_in(&xml, &resources())
        .unwrap_or_else(|e| panic!("a value no known identity holds generates: {e:?}"));
}

#[test]
fn a_body_is_read_by_a_codec_import_whose_decode_takes_no_input() {
    for (body, why) in [
        ("nothing", "'nothing' names no <sce:import> of the codec"),
        (
            "nrc",
            "'nrc' names an import of kind 'enum', and a body is read by a codec",
        ),
        (
            "flag_body",
            "'flag_body' names the codec 'codec_chain_flag_entry', whose decode takes flag \
             inputs the chain does not hand it",
        ),
        (
            "tagless_body",
            "'tagless_body' names the codec 'codec_source_leaf', whose variant's tag its \
             caller supplies",
        ),
    ] {
        let (element, attr, value, rule) = attribute_refusal(&chain_importing(
            NO_BODY,
            "",
            ADMITS,
            &format!(r#"<sce:known id="0x1" mandatory="false" body="{body}"/>"#),
        ));
        assert_eq!(element, "<sce:known id='0x1'>");
        assert_eq!((attr.as_str(), value.as_str()), ("body", body));
        assert!(rule.ends_with(why), "{rule}");
    }
    // A codec whose decode takes nothing reads it.
    generated_in(
        &chain(
            SETS,
            ADMITS,
            r#"<sce:known id="0x1" mandatory="false" body="zint_body"/><sce:known id="0x2" mandatory="false"/>"#,
        ),
        &resources(),
    )
    .unwrap_or_else(|e| panic!("a body read by a codec of no input generates: {e:?}"));
}

/// The entry codec of an entry whose identifier carrier is its second field,
/// after a length byte, and the body codec, written to a fresh directory the
/// caller removes.
fn late_carrier_fixture() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_late_carrier_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the fixture directory");
    let entry = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_chain_admit_entry">
  <datamodel>
    <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:flags id="header" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      <sce:flag name="ext_id" bit="0" width="4"/>
      <sce:flag name="M"      bit="4"/>
      <sce:flag name="Z"      bit="7"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    std::fs::write(dir.join("codec_chain_admit_entry.scxml"), entry).expect("write the entry");
    let body = "codec_zenoh_ext_zint.scxml";
    std::fs::copy(resources().join(body), dir.join(body)).expect("copy the body codec");
    dir
}

#[test]
fn a_body_of_an_entry_whose_carrier_is_not_its_first_field_is_refused() {
    let dir = late_carrier_fixture();
    let refused = generated_in(
        &chain(
            "",
            ADMITS,
            r#"<sce:known id="0x1" mandatory="false" body="zint_body"/>"#,
        ),
        &dir,
    );
    let _ = std::fs::remove_dir_all(&dir);
    match refused {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                rule,
                ..
            } => {
                assert_eq!(element, "<sce:known id='0x1'>");
                assert_eq!(attr, "body");
                assert!(rule.ends_with("'header' is not"), "{rule}");
            }
            other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
        },
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

/// What `xml` generates to for Rust with its views, its whitespace read as one
/// space.
fn flat_rust(xml: &str) -> String {
    generated_in(xml, &resources())
        .unwrap_or_else(|e| panic!("the document generates for Rust: {e:?}\n{xml}"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The path of the runtime's codec module, as the generated code names it.
const RUNTIME: &str = "::sce_forge_runtime::codec::";

/// The walk of `codec_zenoh_ext_zint`, at which the runtime's one read of a
/// known body is instantiated to read a body by that codec (docs/adr/0199,
/// D4; docs/adr/0225, D7, amendment of 2026-12-20).
const ZINT_WALK: &str = "super::codec_zenoh_ext_zint::CodecZenohExtZintWalk";

/// The bodies of the chains of a set, which its module of shared bodies prints
/// and each chain over an entry one of whose chains reads a body reads by
/// (docs/adr/0225, D7, amendment of 2026-12-20 and fifth amendment).
const SET_BODIES: &str = "super::shared_bodies::SetBodies";

/// The tables of the chains of a set, which its module of shared bodies
/// prints and the rule and the table of each chain of the set name what the
/// chain is scanned and judged by in (docs/adr/0225, D7, fifth amendment).
const SET_CHAINS: &str = "super::shared_bodies::SetChains";

/// The view a body read by `codec_zenoh_ext_zint` is shown to the hook as:
/// the entry its walk reads, at the frame's lifetime.
const ZINT_VIEW: &str = "<super::codec_zenoh_ext_zint::CodecZenohExtZintWalk as \
     ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>";

/// docs/adr/0199, D1: each set is a `static` of the codec's module, its name
/// the upper snake case of the set's, each rule as the document states it or
/// its default; a document that names no set prints none.
///
/// Turns red where `admission_set_items` of `rust_view.rs` writes a rule of
/// another set, or `codec.rs.jinja2` leaves out `admission_set_items`.
#[test]
fn rust_prints_each_set_as_a_static_of_the_codecs_module() {
    let code = flat_rust(&chain(
        SETS,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    ));
    for (name, rules) in [
        ("LENIENT", [false, false, false]),
        ("STRICT", [true, true, true]),
    ] {
        let [unknown, reserved, unread] = rules;
        let reserved = if reserved { "Refuse" } else { "Read" };
        let said = format!(
            "pub static ADMISSION_{name}: {RUNTIME}AdmissionSet = {RUNTIME}AdmissionSet {{ \
             refuse_unknown_mandatory: {unknown}, refuse_unknown: false, \
             reserved: {RUNTIME}ReservedRule::{reserved}, \
             refuse_unread_body: {unread}, bodies: &[], }};"
        );
        assert!(
            code.contains(&said),
            "the set is not printed as `{said}`:\n{code}"
        );
    }
    let none = flat_rust(&chain(
        "",
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    ));
    assert!(
        !none.contains("pub static ADMISSION_"),
        "a document that names no set prints one:\n{none}"
    );
}

/// docs/adr/0199, D2, D4 and D6: a chain that reserves a value names it in the
/// `ChainRules` its admission is ruled by, and reads each body by a type of
/// the module where its set is its document alone, the codec's bodies, a
/// `match` on the number of a codec whose arm is the runtime's one read of a
/// known body at the walk of the codec alone, judged without a hook, and the
/// same `match` for a hook that looks at a body, which shows it the view the
/// read answered (docs/adr/0225, D7, amendments of 2026-12-20 and fifth
/// amendment), each rank's number held by the table of those bodies, and
/// where the chain's start and where an entry's body starts by the chain's
/// admission: the rule of the chain's site, which the walk is handed, admits
/// by that admission, reading by those bodies, and names the site by the
/// public constant of the module, and the hook trait asks for the hook of the
/// bodies, which asks for the view's `BodyHook`.
///
/// Turns red where `chain_rules_new` of `forge_rust_table.jinja2` or the
/// `rules` of `ChainScanPlan::context` name a body, where `chain_admit_new`
/// leaves out `.ruled`, where `numbered_bodies_item` of `rust_view.rs` reads
/// the body by another number or walk, or shows a hook a view where its
/// `BodyHook` shows none, where `chain_bodies` numbers a rank by another
/// codec, where `numbered_bodies_item` prints no table of the numbers, where
/// `chain_admit_new` leaves their place or the body's start out of the
/// admission, where `chain_site_rule_item` admits by the bare admission,
/// where `hook_item` leaves the hook of the bodies out of the trait, or where
/// `numbered_bodies_item` has bodies no set chooses ask a set
/// (`CHOSEN_BY_SETS`).
#[test]
fn rust_rules_a_chain_by_its_reserved_value_and_reads_each_body_by_its_codec() {
    let code = flat_rust(&chain(
        SETS,
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf""#),
        r#"<sce:known id="0x1" mandatory="false" body="zint_body"/><sce:known id="0x2" mandatory="false"/>"#,
    ));
    for said in [
        // What the chain admits, an entry of the tables of its codec's chains,
        // what it adds to the identities it knows made in its expression
        // (docs/adr/0225, D7, fifth amendment).
        format!(
            "const ADMITS: &'static [{RUNTIME}ChainAdmit] = &[ {RUNTIME}ChainAdmit::new( \
             &[(0x1, {RUNTIME}Repeat::Last), (0x2, {RUNTIME}Repeat::Last)], \
             {RUNTIME}Span {{ shift: 0, mask: 0x7f }}, {RUNTIME}Span::range(4, 1), )"
        ),
        format!(
            ".ruled(&{RUNTIME}ChainRules::new() \
             .reserving({RUNTIME}Span::range(0, 4), 0xf)).reading(0, 1), ];"
        ),
        format!(
            "impl {RUNTIME}ChainBodies for PushMessageBodies {{ \
             const CODECS: &'static [&'static str] = &[\"codec_zenoh_ext_zint\"]; \
             const NUMBERS: &'static [u8] = &[0, {RUNTIME}NO_PLACE]; \
             const CHOSEN_BY_SETS: bool = false;"
        ),
        // The first 32 bits of the SHA-256 of `push_message.exts`.
        format!(
            "pub const PUSH_MESSAGE_EXTS_SITE: {RUNTIME}ChainSite = \
             {RUNTIME}ChainSite::new(0x9e3791d6);"
        ),
        "pub enum PushMessageBodies {}".to_string(),
        format!("pub trait PushMessageBodiesHook<'f>: {RUNTIME}BodyHook<'f, {ZINT_VIEW}> {{}}"),
        format!(
            "match number {{ 0 => {RUNTIME}judge_known_body::<{ZINT_WALK}>(reader), _ => false, }}"
        ),
        format!(
            "impl<'f, H: ?Sized + PushMessageBodiesHook<'f>> {RUNTIME}ChainBodiesShown<'f, H> \
             for PushMessageBodies {{ const SHOWN: bool = <H as {RUNTIME}BodyHook<'f, {ZINT_VIEW}>>::SHOWS;"
        ),
        format!(
            "match number {{ 0 => {RUNTIME}read_known_body::<{ZINT_WALK}>(body, refuse_unread) \
             .map(|view| {RUNTIME}show_body(reader, hook, entry_of, &view, body)), _ => Ok(()), }}"
        ),
        format!(
            "const PUSH_MESSAGE_EXTS_SITE_RULE: \
             {RUNTIME}ChainSiteRule<{RUNTIME}AdmitsReading<PushMessageChains, PushMessageBodies>> = \
             {RUNTIME}ChainSiteRule::new(PUSH_MESSAGE_EXTS_SITE, PushMessageChains::SCAN_"
        ),
        format!("{RUNTIME}AdmitsReading::new(PushMessageChains::ADMIT_"),
        "(_hook, cursor, PUSH_MESSAGE_EXTS_SITE_RULE, &mut _keep)".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    let hook = code
        .split("pub trait PushMessageHook<'f>")
        .nth(1)
        .and_then(|after| after.split('{').next())
        .unwrap_or_else(|| panic!("push_message prints no hook trait:\n{code}"));
    assert!(
        hook.contains("PushMessageBodiesHook<'f>"),
        "the hook trait does not ask for the hook of the chain's bodies: {hook}"
    );
    for unsaid in [
        "fn read_push_message_exts_body_",
        "KnownBody",
        "read_body::<",
        "_BODIES: &[u8]",
    ] {
        assert!(
            !code.contains(unsaid),
            "push_message prints `{unsaid}`:\n{code}"
        );
    }
    // A chain that adds nothing to the identities it knows is ruled by nothing.
    let plain = flat_rust(&chain(
        SETS,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    ));
    assert!(
        !plain.contains("ChainRules") && !plain.contains(".ruled("),
        "a chain that reserves nothing and reads no body is ruled:\n{plain}"
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses
/// the value it reserves says so of the rules its admission is ruled by, and one
/// whose rule reads it prints what it printed.
///
/// Turns red where `chain_rules_new` of `forge_rust_table.jinja2` leaves the
/// refusal out or prints it of every chain, or where `ChainScanPlan::context`
/// drops it.
#[test]
fn rust_says_of_a_chain_that_it_refuses_its_reserved_value() {
    let ruled = |rule: &str| {
        flat_rust(&chain(
            "",
            &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf"{rule}"#),
            r#"<sce:known id="0x1" mandatory="false"/>"#,
        ))
    };
    let reserving = format!(".reserving({RUNTIME}Span::range(0, 4), 0xf)");
    let refusing = ruled(r#" reserved="refuse""#);
    assert!(
        refusing.contains(&format!("{reserving} .refusing_reserved())")),
        "the chain's refusal is not printed:\n{refusing}"
    );
    let reading = ruled("");
    assert!(
        reading.contains(&format!("{reserving})")) && !reading.contains("refusing_reserved"),
        "a chain that says nothing prints a refusal:\n{reading}"
    );
    assert_eq!(reading, ruled(r#" reserved="read""#));
}

/// docs/adr/0199, D3: an identity known only in a build with a feature is
/// stated by its admission in every build and left out by one without the
/// feature, so its rank is one number in all of them (docs/adr/0229, D8,
/// amendment of 2026-12-17), and the view keeps its entry where the build knows
/// it: the admission makes the view's table of slots by rank and keeps an
/// identity the build does not know in none, so the
/// view names every kept identity in every build (docs/adr/0225, D2,
/// amendment of 2026-12-17); its field is in every build.
///
/// Turns red where `chain_admit_new` of `forge_rust_table.jinja2` or
/// `rust_identities_left_out` of `generator.rs` drops what the build leaves
/// out, or where `ChainNotes::rule_places` in `rust_view.rs`
/// counts the identities otherwise than as the document knows them.
#[test]
fn rust_knows_a_featured_identity_only_under_its_feature() {
    let code = flat_rust(&chain(
        SETS,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false" keep="one_ext"/>
      <sce:known id="0x2" mandatory="false" feature="transport-shm" keep="shm_ext"/>"#,
    ));
    for said in [
        format!(
            "&[(0x1, {RUNTIME}Repeat::Last), (0x2, {RUNTIME}Repeat::Last)], \
             {RUNTIME}Span {{ shift: 0, mask: 0x7f }}, {RUNTIME}Span::range(4, 1), )\
             .lacking(&[#[cfg(not(feature = \"transport-shm\"))] 0x2]),"
        ),
        "as usize].kept_by_rank::<2>(&[(0x1, 0), (0x2, 1)]), ]);".to_string(),
        ".placing(PushMessageChains::PLACES_".to_string(),
        ".keeping(&mut _slots_exts)".to_string(),
        format!(
            "let mut _slots_exts: [&mut {RUNTIME}Maybe<super::codec_chain_admit_entry::\
             CodecChainAdmitEntryView>; 2] = [&mut _out.one_ext, &mut _out.shm_ext];"
        ),
        format!("pub shm_ext: {RUNTIME}Maybe<"),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
}

/// docs/adr/0199, amendment of 2026-12-10: the admission knows each identity
/// whole, its mark one of its bits, ascending as the runtime checks them
/// distinct by, and reads the identity off an entry with its mark; the view
/// keeps an entry by its whole identity. Nothing else rules the chain: a
/// mark is no rule apart from the identity it is a bit of.
///
/// Turns red where `resolve_chain_admission` of `generator.rs` leaves the
/// mark out of the identity's span or `AdmissionSpans::whole` out of the
/// identity, or where `kept_fields` of `rust_view.rs` keeps by the identity
/// `<sce:known id>` states rather than whole.
#[test]
fn rust_knows_each_identity_whole_its_mark_among_its_bits() {
    let code = flat_rust(&chain(
        SETS,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="true" keep="one_ext"/>
      <sce:known id="0x2" mandatory="false" feature="transport-shm"/>
      <sce:known id="0x3" mandatory="false" keep="three_ext"/>"#,
    ));
    for said in [
        format!(
            "const ADMITS: &'static [{RUNTIME}ChainAdmit] = &[ {RUNTIME}ChainAdmit::new( \
             &[(0x2, {RUNTIME}Repeat::Last), \
             (0x3, {RUNTIME}Repeat::Last), (0x11, {RUNTIME}Repeat::Last)], \
             {RUNTIME}Span {{ shift: 0, mask: 0x7f }}, {RUNTIME}Span::range(4, 1), )\
             .lacking(&[#[cfg(not(feature = \"transport-shm\"))] 0x2]), ];"
        ),
        "kept_by_rank::<3>(&[(0x11, 0), (0x3, 1)]), ]);".to_string(),
        ".keeping(&mut _slots_exts)".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    assert!(
        !code.contains("ChainRules") && !code.contains(".ruled("),
        "a chain that reserves nothing and reads no body is ruled:\n{code}"
    );
}

/// The documents of the tree's fixtures that hold a chain, each by its file's
/// name, with its text and the codec it parses to.
fn codecs_with_a_chain() -> Vec<(String, String, CodecModel)> {
    let mut found = Vec::new();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(resources())
        .expect("the fixtures are a directory")
        .map(|entry| entry.expect("a fixture is readable").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
        .collect();
    paths.sort();
    for path in paths {
        let xml = std::fs::read_to_string(&path).expect("a fixture is readable");
        if !xml.contains("<sce:tlv-chain") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a fixture has a name")
            .to_string();
        if let Ok(Some(ForgeDocument::Codec(m))) =
            sce_build::forge::parser::parse_forge(&xml, DocumentLabel::symmetric(&stem))
        {
            found.push((stem, xml, m));
        }
    }
    found
}

/// docs/adr/0199, D6: the site of every chain of every fixture Rust generates
/// is a public constant of its codec's module, named by the codec's and the
/// field's names, which the module's scan of the chain names.
///
/// Turns red where `chain_site_item` of `rust_view.rs` is not printed for a
/// chain, or names its constant otherwise than `chain_site_name` does.
#[test]
fn rust_names_the_site_of_every_chain_as_a_public_constant() {
    let mut chains = 0;
    for (stem, xml, m) in codecs_with_a_chain() {
        let Ok(code) = sce_build::compile_forge_with_imports(
            &xml,
            DocumentLabel::symmetric(&stem),
            Language::Rust,
            &resources(),
            &ForgeCompileOptions {
                views: true,
                ..ForgeCompileOptions::default()
            },
        ) else {
            // A codec Rust refuses is held to its refusal by its own tests.
            continue;
        };
        let code = code
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for f in m
            .fields
            .iter()
            .filter(|f| matches!(f.bit_size, BitSize::TlvChain { .. }))
        {
            let name = format!(
                "{}_{}_SITE",
                sce_build::filters::to_upper_snake_case(m.name.clone()),
                sce_build::filters::to_upper_snake_case(f.id.clone())
            );
            let said = format!(
                "pub const {name}: {RUNTIME}ChainSite = {RUNTIME}ChainSite::new(0x{:08x});",
                site_number(&m.name, &f.id)
            );
            assert!(
                code.contains(&said),
                "{}: the chain `{}` has no public site `{said}`:\n{code}",
                m.name,
                f.id
            );
            assert!(
                code.matches(name.as_str()).count() > 1,
                "{}: no scan of the chain `{}` names `{name}`:\n{code}",
                m.name,
                f.id
            );
            chains += 1;
        }
    }
    // The tree's fixtures hold the chains of the Zenoh messages, so a walk
    // that found few of them read the fixtures wrong.
    assert!(chains >= 10, "only {chains} chains were held to their site");
}

/// A fresh directory holding `xml` as `push_message.scxml` and the fixtures
/// it imports, which the caller removes.
fn push_message_dir(xml: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_admission_table_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the fixture directory");
    for imported in [
        "codec_chain_admit_entry.scxml",
        "codec_zenoh_ext_zint.scxml",
    ] {
        std::fs::copy(resources().join(imported), dir.join(imported))
            .expect("copy an imported fixture");
    }
    std::fs::write(dir.join("push_message.scxml"), xml).expect("write the document");
    dir
}

/// docs/adr/0199 on a view read by its table (docs/adr/0180): the rules are
/// made in the admission's entry of the tables of its set's chains, which the
/// chain's row names, as it names its scan's (docs/adr/0225, D7, fifth
/// amendment), the kept places are by the rank that admission makes, an identity known under a
/// feature among them in every build (docs/adr/0229, D8), the chain's row
/// names the site's constant, and the hook the table is handed answers the
/// entries it is shown and nothing of what the chain admits, which is judged
/// by the set the reader carries (docs/adr/0229, D2).
///
/// A body of a known identity the table admitted is read by the hook trait,
/// by the runtime's one body step at the bodies of the chain's set, which its
/// module of shared bodies prints, at the chain's numbers, and the adapter the
/// table is handed asks the trait (docs/adr/0225, D7, amendment of 2026-12-20
/// and fifth amendment).
///
/// Turns red where `read_of` of `rust_table.rs` names the admission or the
/// scan anywhere but in the set's tables or leaves the kept places'
/// admission out, where `chain_admit_new` of `forge_rust_table.jinja2`
/// makes no rules or `layout` keeps by the identity, where
/// `hook_item` or `table_answers` of `rust_view.rs` answers a refusal, or
/// reads no body of the chain the table admitted or reads it by a type of the
/// codec's own module, or where `set_bodies_item` prints no read of it.
#[test]
fn a_view_read_by_its_table_is_ruled_and_its_hook_answers_no_set() {
    let (code, shared) = flat_rust_by_tables(&chain(
        SETS,
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf""#),
        r#"<sce:known id="0x1" mandatory="false" body="zint_body"/>
      <sce:known id="0x2" mandatory="false" feature="transport-shm" keep="shm_ext"/>
      <sce:known id="0x3" mandatory="false" keep="three_ext"/>"#,
    ));
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
    for said in [
        format!("scan: &<{SET_CHAINS} as {RUNTIME}ChainTables>::SCANS[{SET_CHAINS}::SCAN_"),
        format!("admit: Some(&<{SET_CHAINS} as {RUNTIME}ChainTables>::ADMITS[{SET_CHAINS}::ADMIT_"),
        format!("slot_of: &const {{ <{SET_CHAINS} as {RUNTIME}ChainTables>::ADMITS[{SET_CHAINS}::ADMIT_"),
        "as usize].kept_by_rank::<3>(&[(0x2, 0), (0x3, 1)]) },".to_string(),
        format!("{RUNTIME}KeptEntry {{ at: ::core::mem::offset_of!(Self, shm_ext),"),
        "kept: Some(Self::LAYOUT_EXTS_KEPT),".to_string(),
        "site: PUSH_MESSAGE_EXTS_SITE,".to_string(),
        format!("return Some(<Self as {RUNTIME}ChainHook<'f, {entry}>>::entry("),
        "<H as PushMessageHook<'f>>::show_table_entry(self.0, site, bytes, entry)".to_string(),
        format!(
            "if entry_of.0 == PUSH_MESSAGE_EXTS_SITE {{ {RUNTIME}body_step::<{SET_BODIES}, Self>(admit, \
             reader, self, entry_of, rank, entry); return true; }}"
        ),
        "<H as PushMessageHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);"
            .to_string(),
        format!("{SET_BODIES}Hook<'f>"),
    ] {
        assert!(
            code.contains(&said),
            "push_message's table does not print `{said}`:\n{code}"
        );
    }
    for said in [
        "const CODECS: &'static [&'static str] = &[\"codec_zenoh_ext_zint\"];".to_string(),
        format!("0 => {RUNTIME}judge_known_body::<{ZINT_WALK}>(reader),"),
        format!("const NUMBERS: &'static [u8] = &[0, {RUNTIME}NO_PLACE, {RUNTIME}NO_PLACE];"),
        // What the chain admits, the entry of the set's tables, which makes
        // its rules and holds where its bodies' numbers start.
        format!(
            ".lacking(&[#[cfg(not(feature = \"transport-shm\"))] 0x2])\
             .ruled(&{RUNTIME}ChainRules::new() \
             .reserving({RUNTIME}Span::range(0, 4), 0xf)).reading(0, 1)"
        ),
    ] {
        assert!(
            shared.contains(&said),
            "the set's shared bodies do not print `{said}`:\n{shared}"
        );
    }
    assert!(
        !code.contains("pub enum PushMessageBodies")
            && !code.contains("const NUMBERS")
            && !code.contains("ChainTables for"),
        "push_message prints bodies or tables of its own beside its set's:\n{code}"
    );
    for unsaid in [
        "fn admission(",
        "fn refused(",
        "fn admits(",
        "RefusedEntry",
        "KnownBody",
    ] {
        assert!(
            !code.contains(unsaid),
            "push_message's hook answers `{unsaid}`:\n{code}"
        );
    }
}

/// docs/adr/0180, D6, amendment of 2026-12-22: a view that keeps the body of
/// an identity its document reads by a codec holds the body's view, which no
/// table's walker reads, so the codec is printed in a build that makes tables
/// and its unit says why by the chain, the identity and its keep; its field
/// holds the view of the body's codec, its place handed the walk by the
/// identity beside the slots of the entries it keeps. An identity known under a
/// feature keeps its entry, as a field a build may leave out does (the tail
/// precedent of D6), so its field's type is the entry's.
///
/// Turns red where `read_of` of `rust_table.rs` lays a table out for a chain
/// that keeps a body as its view, where `kept_fields` of `rust_view.rs` types
/// the field by the entry or keeps the body of an identity known under a
/// feature, or where `keep` hands the walk no place of the body.
#[test]
fn a_view_that_keeps_a_body_as_its_view_is_printed_where_a_build_makes_tables() {
    let (code, _) = flat_rust_cold(&chain(
        SETS,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false" body="zint_body" keep="one_ext"/>
      <sce:known id="0x2" mandatory="false" feature="transport-shm" keep="shm_ext"/>"#,
    ));
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
    for said in [
        "// `PushMessage` is not a table of its value's layout (docs/adr/0180, D1): \
         // the chain `exts` keeps the body of the identity `0x1` as its view \
         (keep=\"one_ext\"), which no table's walker reads, so every build reads and \
         writes it by its printed body."
            .to_string(),
        format!("pub one_ext: {RUNTIME}Maybe<super::codec_zenoh_ext_zint::CodecZenohExtZintView>,"),
        format!("pub shm_ext: {RUNTIME}Maybe<{entry}>,"),
        format!(
            "let mut _bodies_exts = \
             [(0x1, {SET_BODIES}Kept::CodecZenohExtZint(&mut _out.one_ext))];"
        ),
        format!(
            ".keeping(&mut _slots_exts)\
             .keeping_bodies({RUNTIME}KeptBodies::new(&mut _bodies_exts))"
        ),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    assert!(
        !code.contains("::sce_forge_runtime::table::TableType for PushMessageView"),
        "push_message's view is read by a table:\n{code}"
    );
}

/// docs/adr/0199, amendment of 2026-12-10, on a view read by its table: a
/// chain only a set reads a body of is ruled by nothing, its body read by the
/// chain's bodies by the codec the set names where the reader carries that
/// set, and by none where not (docs/adr/0225, D7, amendment of 2026-12-20),
/// and the table keeps an entry by its whole identity.
///
/// Turns red where `read_of` of `rust_table.rs` rules a chain only a set
/// reads a body of, where `chain_bodies` of `rust_view.rs` numbers a body
/// the document reads by no codec, where `numbered_bodies_item` numbers the
/// set's codec by another name or reads it by another walk, or where the
/// table's `KeptPlaces` names the identity with its mark clear.
#[test]
fn a_view_read_by_its_table_is_ruled_where_a_set_reads_a_body_of_it() {
    let (code, shared) = flat_rust_by_tables(&chain(
        AUDIT,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="true" keep="one_ext"/>
      <sce:known id="0x2" mandatory="false"/>"#,
    ));
    for said in [
        "as usize].kept_by_rank::<2>(&[(0x11, 0)])".to_string(),
        format!(
            "{RUNTIME}SetBody::of::<{SET_BODIES}>(PUSH_MESSAGE_EXTS_SITE, 0x11, \
             \"codec_zenoh_ext_zint\")"
        ),
        "if entry_of.0 == PUSH_MESSAGE_EXTS_SITE {".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "push_message's table does not print `{said}`:\n{code}"
        );
    }
    for said in [
        "const CODECS: &'static [&'static str] = &[\"codec_zenoh_ext_zint\"];".to_string(),
        format!("0 => {RUNTIME}judge_known_body::<{ZINT_WALK}>(reader),"),
        format!("const NUMBERS: &'static [u8] = &[{RUNTIME}NO_PLACE, {RUNTIME}NO_PLACE];"),
        format!("{RUNTIME}Span::range(4, 1), ).reading(0, 1)"),
    ] {
        assert!(
            shared.contains(&said),
            "the set's shared bodies do not print `{said}`:\n{shared}"
        );
    }
    assert!(
        !shared.contains(".ruled("),
        "the set's tables rule a chain only a set reads a body of:\n{shared}"
    );
    for unsaid in ["LAYOUT_EXTS_RULES", ".ruled(", "_BODIES: &[u8]"] {
        assert!(
            !code.contains(unsaid),
            "push_message's table prints `{unsaid}`:\n{code}"
        );
    }
}

/// What `xml` generates to for Rust with its views read by their tables
/// (docs/adr/0180), and the items of its set's module of shared bodies it
/// names (docs/adr/0225, D6), each with its whitespace read as one space: a
/// fresh directory holds it and the fixtures it imports, every codec cold.
fn flat_rust_by_tables(xml: &str) -> (String, String) {
    let (root, shared) = flat_rust_cold(xml);
    assert!(
        root.contains("::sce_forge_runtime::table::TableType for PushMessageView"),
        "push_message's view is not read by its table:\n{root}"
    );
    (root, shared)
}

/// What `xml` generates to for Rust with every codec cold, as a build that
/// makes tables generates it, a table of its view's layout or not, and the
/// items of its set's module of shared bodies it names, as
/// [`flat_rust_by_tables`] answers them.
fn flat_rust_cold(xml: &str) -> (String, String) {
    use sce_build::forge::body_reads::{ColdCodecs, InlineDecode};
    let dir = push_message_dir(xml);
    let document = dir.join("push_message.scxml").display().to_string();
    let sites = sce_build::forge::body_reads::of_documents(&[document], &[], |_| true);
    let none_hot = sites
        .hot_codecs(core::iter::empty::<&str>())
        .unwrap_or_else(|e| panic!("a list that names no codec is a list: {e}"));
    let options = ForgeCompileOptions {
        views: true,
        inline_decode: InlineDecode::Codecs(none_hot),
        body_reads: sites,
        cold_codecs: ColdCodecs::Tables,
        ..ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric("push_message"),
        Language::Rust,
        &dir,
        &options,
    )
    .unwrap_or_else(|e| panic!("push_message generates its tables: {e:?}"));
    let flat = |texts: Vec<&str>| {
        texts
            .join("\n")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let root = flat(output.files.iter().map(|(_, code)| code.as_str()).collect());
    let shared = flat(output.shared.iter().map(|item| item.text()).collect());
    let _ = std::fs::remove_dir_all(&dir);
    (root, shared)
}

/// Every backend `keep` holds of, each with the options its generation
/// names: Go qualifies every import by its module.
fn backends_where(keep: impl Fn(Language) -> bool) -> Vec<(Language, ForgeCompileOptions)> {
    Language::ALL
        .iter()
        .copied()
        .filter(|lang| keep(*lang))
        .map(|lang| {
            let options = ForgeCompileOptions {
                go_module_prefix: matches!(lang, Language::Go)
                    .then(|| "example.com/generated".to_string()),
                ..Default::default()
            };
            (lang, options)
        })
        .collect()
}

/// Every backend but Rust, the one that places a chain's entries by identity
/// (docs/adr/0199, D7).
fn non_rust() -> Vec<(Language, ForgeCompileOptions)> {
    backends_where(|lang| lang != Language::Rust)
}

/// Every backend that prints no admission: all but Rust, C11, C++, Go, Kotlin,
/// Swift and Python, which is none of the backends there are (docs/adr/0229);
/// a backend added to `Language` is held to refuse each construct by name
/// until it prints them.
fn refusing() -> Vec<(Language, ForgeCompileOptions)> {
    backends_where(|lang| {
        !matches!(
            lang,
            Language::Rust
                | Language::C11
                | Language::Cpp
                | Language::Go
                | Language::Kotlin
                | Language::Swift
                | Language::Python
        )
    })
}

/// The sentence the backend of `lang` refuses `xml` with.
fn refused_on(lang: Language, options: &ForgeCompileOptions, xml: &str) -> String {
    let refused = sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric("push_message"),
        lang,
        &resources(),
        options,
    )
    .err()
    .unwrap_or_else(|| panic!("{lang:?} wrote what it does not judge:\n{xml}"));
    match refused.error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("expected generate/unsupported-feature, got {other:?}"),
    }
}

/// Each construct is named in the order the refusal reads them: a known
/// identity's `feature`, then its `body`, then the chain's reserved value,
/// and a document whose chains state no admission by its first set, a set
/// that reads a body by a codec of its own among them.
#[test]
fn every_backend_that_prints_no_admission_refuses_each_construct_by_name() {
    let feature = chain(
        "",
        ADMITS,
        r#"<sce:known id="0x1" mandatory="false" feature="transport-shm" body="zint_body"/>"#,
    );
    let body = chain(
        "",
        ADMITS,
        r#"<sce:known id="0x1" body="zint_body" mandatory="true"/>"#,
    );
    let reserved = chain(
        "",
        &format!(r#"{ADMITS} reserved-flag="header.ext_id" reserved-value="0xf""#),
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    );
    let sets_alone = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  {SETS}
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
    );
    for (lang, options) in refusing() {
        assert_eq!(
            refused_on(lang, &options, &feature),
            format!(
                "codec 'push_message': the <sce:known id='0x1' feature='transport-shm'> of the \
                 <sce:tlv-chain id='exts'>, which knows the identity only in a build with the \
                 feature, has no {lang:?} lowering yet"
            )
        );
        assert_eq!(
            refused_on(lang, &options, &body),
            format!(
                "codec 'push_message': the <sce:known id='0x1' body='zint_body'> of the \
                 <sce:tlv-chain id='exts'>, which reads the entry's body by a codec of its own, \
                 has no {lang:?} lowering yet"
            )
        );
        assert_eq!(
            refused_on(lang, &options, &reserved),
            format!(
                "codec 'push_message': the <sce:tlv-chain id='exts' \
                 reserved-flag='header.ext_id'>, which reserves a value of its entries' \
                 carrier, has no {lang:?} lowering yet"
            )
        );
        assert_eq!(
            refused_on(lang, &options, &sets_alone),
            format!(
                "codec 'push_message': the <sce:admission-set name='lenient'>, which names a \
                 set a read judges the codec's chains by, has no {lang:?} lowering yet"
            )
        );
    }
}

/// A codec whose chain of `codec_chain_admit_entry` is gated by the flag `Z`
/// of its first byte and states its admission, the chain carrying `attrs`
/// besides and holding `children`: the shape a chain placed by identity takes
/// (docs/adr/0199, D7).
fn gated_chain(attrs: &str, children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:flags id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="exts" type="codec_chain_admit_entry" sce:byte="1"
                   sce:present-if="kind.Z"
                   terminate-on="entry-flag" entry-flag-name="Z" max-depth="4"
                   entry-id="header" entry-id-except="header.Z"
                   {ADMITS} {attrs}>
      {children}
    </sce:tlv-chain>
    <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
    )
}

/// The attribute that places a chain's parts by identity.
const PLACED: &str = r#"place="by-identity""#;

/// Two identities, stated in the order the chain writes them: 0x2 before 0x1.
const PLACES: &str = r#"<sce:known id="0x2" mandatory="false" repeat="refuse" keep="two_ext"/>
      <sce:known id="0x1" mandatory="false" keep="one_ext"/>"#;

#[test]
fn a_chain_states_that_its_parts_are_placed_by_identity() {
    let placed = parsed(&gated_chain(PLACED, PLACES));
    assert!(admission(&placed).place_by_identity);
    let ast = serde_json::to_value(&placed).expect("the codec serializes");
    assert!(
        ast.to_string().contains("\"place_by_identity\":true"),
        "a placed chain says so in its AST: {ast}"
    );
    // `list`, the default, spelled or not, holds the chain as its list.
    for attrs in ["", r#"place="list""#] {
        assert!(!admission(&parsed(&gated_chain(attrs, PLACES))).place_by_identity);
    }
}

/// A place that is no word it takes: the grammar refuses it first where it
/// runs, and the parser in its own words where it does not.
#[test]
fn a_place_that_is_no_word_it_takes_is_refused() {
    let refused = match sce_build::forge::parser::parse_forge(
        &gated_chain(r#"place="sideways""#, PLACES),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a place that is no word it takes must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/invalid-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

/// docs/adr/0199, D7 and D9: a place is a part of the admission, named by the
/// `keep` of each identity.
///
/// Turns red where `parse_tlv_admission` reads `place` on a chain that states
/// no admission, or places an identity that names no `keep`.
#[test]
fn a_place_without_the_admission_or_a_keep_is_refused() {
    let without_admission = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_chain_admit_entry" sce:byte="1" max-depth="4" {PLACED}/>
  </datamodel>
</scxml>"#
    );
    let without_keep = gated_chain(
        PLACED,
        r#"<sce:known id="0x1" mandatory="false" keep="one_ext"/><sce:known id="0x2" mandatory="false"/>"#,
    );
    for (xml, missing) in [
        (without_admission, r#"unknown-mandatory="refuse""#),
        (without_keep, "keep on <sce:known id='0x2'>"),
    ] {
        match validation(&xml) {
            ValidationError::CodecChainAdmissionIncomplete {
                stated, missing: m, ..
            } => assert_eq!(
                (stated.as_str(), m.as_str()),
                (r#"place="by-identity""#, missing)
            ),
            other => panic!("expected codec/chain-admission-incomplete, got {other:?}"),
        }
    }
}

/// docs/adr/0199, D7: a placed chain is one its parts write whole: one a frame
/// may hold none of, a place for each identity within its depth, and no
/// identity kept in the member the forwarded entries are in.
///
/// Turns red where `validate_placed_chain` lets an ungated chain ended by an
/// entry flag or a chain past its depth through, or `validate_codec_chain_keeps`
/// a `keep` named `forwarded`.
#[test]
fn a_placed_chain_its_parts_cannot_write_whole_is_refused() {
    let (element, attr, value, rule) =
        attribute_refusal(&chain("", &format!("{ADMITS} {PLACED}"), PLACES));
    assert_eq!(element, "<sce:tlv-chain id='exts'>");
    assert_eq!((attr.as_str(), value.as_str()), ("place", "by-identity"));
    assert!(rule.contains("gate it by sce:present-if"), "{rule}");
    let five: String = (1..=5)
        .map(|id| format!(r#"<sce:known id="0x{id}" mandatory="false" keep="ext_{id}"/>"#))
        .collect();
    let (_, attr, _, rule) = attribute_refusal(&gated_chain(PLACED, &five));
    assert_eq!(attr, "place");
    assert!(rule.ends_with("its max-depth (4); it knows 5"), "{rule}");
    let (element, attr, value, rule) = attribute_refusal(&gated_chain(
        PLACED,
        r#"<sce:known id="0x1" mandatory="false" keep="forwarded"/>"#,
    ));
    assert!(element.starts_with("<sce:known id='0x1'>"), "{element}");
    assert_eq!((attr.as_str(), value.as_str()), ("keep", "forwarded"));
    assert!(rule.contains("forwarded unread"), "{rule}");
    // The same chain held as its list keeps a field named `forwarded`.
    generated_in(
        &gated_chain(
            "",
            r#"<sce:known id="0x1" mandatory="false" keep="forwarded"/>"#,
        ),
        &resources(),
    )
    .unwrap_or_else(|e| panic!("a listed chain keeps `forwarded`: {e:?}"));
}

/// docs/adr/0199, D7: the parts hold a placed chain as `{Codec}{Chain}Placed`,
/// one `Maybe` of the entry's parts per identity in the document's order and
/// the forwarded entries within the depth the places leave; the placed value
/// is one source of the chain by identity (`{Codec}{Chain}Source`,
/// docs/adr/0232, D4), whose walk the parts present as the chain's entries,
/// there where it holds one, and the codec's source says the chain as a walk
/// of any source's entries.
///
/// Turns red where `placed_definitions` or `placed_source` of
/// `rust_source.rs` orders the places otherwise or bounds the forwarded
/// entries otherwise, or where `parts_read` or `parts_field_type` hold the
/// chain as its list.
#[test]
fn rust_holds_a_placed_chain_in_the_parts_as_its_places_in_wire_order() {
    let code = flat_rust(&gated_chain(PLACED, PLACES));
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryParts";
    for said in [
        "pub struct PushMessageExtsPlaced<'a> {".to_string(),
        format!("pub two_ext: {RUNTIME}Maybe<{entry}>, /// The entry of the identity `0x1`"),
        format!("pub one_ext: {RUNTIME}Maybe<{entry}>,"),
        format!("pub forwarded: {RUNTIME}Bounded<{RUNTIME}FrameSlice<'a, {entry}>, 2>,"),
        format!("two_ext: {RUNTIME}Maybe::none(), one_ext: {RUNTIME}Maybe::none(), forwarded: {RUNTIME}Bounded::empty(),"),
        "pub trait PushMessageExtsSource {".to_string(),
        format!(
            "fn entries(&self) -> {RUNTIME}BoundedIter<impl ExactSizeIterator<Item = Self::Entry<'_>> + Clone, 4> {{ \
             {RUNTIME}placed_walk([self.two_ext(), self.one_ext()], self.forwarded()) }}"
        ),
        format!(
            "impl<'a> PushMessageExtsSource for PushMessageExtsPlaced<'a> {{ type Entry<'s> = &'s {entry} where Self: 's;"
        ),
        "fn two_ext(&self) -> Option<Self::Entry<'_>> { self.two_ext.as_option() }".to_string(),
        "pub exts: PushMessageExtsPlaced<'a>,".to_string(),
        "PushMessageExtsSource::entries(&self.exts).present::<1>()".to_string(),
        format!(
            "fn exts(&self) -> Option<{RUNTIME}BoundedIter<impl ExactSizeIterator<Item = impl \
             super::codec_chain_admit_entry::CodecChainAdmitEntryForm> + Clone, 4, 1>>;"
        ),
    ] {
        assert!(code.contains(&said), "push_message does not print `{said}`:\n{code}");
    }
    // The view keeps each placed identity's entry as a listed chain's does,
    // in a field of the same name as the place.
    assert!(code.matches("pub two_ext: ").count() >= 2, "{code}");
    // A chain held as its list has no places.
    let listed = flat_rust(&gated_chain("", PLACES));
    assert!(
        !listed.contains("PushMessageExtsPlaced"),
        "a chain held as its list is placed:\n{listed}"
    );
}

/// docs/adr/0199, D8: every backend but Rust refuses a placed chain by its
/// place, before the `keep` of its first identity.
#[test]
fn every_backend_but_rust_refuses_a_placed_chain_by_its_place() {
    let placed = gated_chain(PLACED, PLACES);
    for (lang, options) in non_rust() {
        assert_eq!(
            refused_on(lang, &options, &placed),
            format!(
                "codec 'push_message': the <sce:tlv-chain id='exts' place=\"by-identity\">, which \
                 places the chain's entries in the codec's parts by identity, has no {lang:?} \
                 lowering yet"
            )
        );
    }
}

/// docs/adr/0199, amendment of 2026-12-10: a set names each body it reads by a
/// codec of its own, by the chain, the identity as its `<sce:known id>` states
/// it and the codec's import alias, in the order it names them; a set that
/// names none carries no key.
#[test]
fn a_set_states_the_bodies_it_reads_by_codecs_of_their_own() {
    let m = parsed(&chain(
        &format!("{AUDIT}\n  {SETS}"),
        ADMITS,
        r#"<sce:known id="0x1" mandatory="true" body="zint_body"/>"#,
    ));
    /// A body a set reads: the chain, the identity and the codec it reads by.
    type Body<'a> = (&'a str, u64, &'a str);
    let bodies: Vec<(&str, Vec<Body<'_>>)> = m
        .admission_sets
        .iter()
        .map(|set| {
            (
                set.name.as_str(),
                set.bodies
                    .iter()
                    .map(|body| (body.chain.as_str(), body.id, body.codec.as_str()))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        bodies,
        vec![
            ("audit", vec![("exts", 1, "zint_body")]),
            ("lenient", vec![]),
            ("strict", vec![]),
        ]
    );
    let ast = serde_json::to_value(&m).expect("the codec serializes");
    let sets = ast["admission_sets"]
        .as_array()
        .expect("the sets serialize");
    assert_eq!(
        sets[0]["bodies"],
        serde_json::json!([{ "chain": "exts", "id": 1, "codec": "zint_body" }])
    );
    assert!(sets[1].get("bodies").is_none(), "{ast}");
}

/// A set that names one identity of one chain twice is refused by the parser,
/// which the grammar leaves it to.
///
/// Turns red where `parse_set_bodies` of `parser.rs` keeps a second body of
/// an identity.
#[test]
fn a_set_that_reads_one_body_twice_is_refused() {
    let sets = r#"<sce:admission-set name="audit">
    <sce:body chain="exts" id="0x1" codec="zint_body"/>
    <sce:body chain="exts" id="1" codec="zint_body"/>
  </sce:admission-set>"#;
    match sce_build::forge::parser::parse_forge(
        &chain(sets, ADMITS, r#"<sce:known id="0x1" mandatory="false"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => match located.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::AttributeRuleViolated {
                    element,
                    attr,
                    value,
                    rule,
                } => {
                    assert_eq!(element, "<sce:body> of <sce:admission-set name='audit'>");
                    assert_eq!((attr.as_str(), value.as_str()), ("id", "1"));
                    assert!(rule.contains("no other <sce:body>"), "{rule}");
                }
                other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
            },
            other => panic!("expected a validation refusal, got {other:?}"),
        },
        Ok(_) => panic!("a set that reads one body twice must be refused"),
    }
}

/// A body that names no attribute it needs: the grammar refuses it first where
/// it runs, and the parser names the attribute where it does not.
#[test]
fn a_set_body_without_its_codec_is_refused() {
    let sets = r#"<sce:admission-set name="audit">
    <sce:body chain="exts" id="0x1"/>
  </sce:admission-set>"#;
    let refused = match sce_build::forge::parser::parse_forge(
        &chain(sets, ADMITS, r#"<sce:known id="0x1" mandatory="false"/>"#),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a body without its codec must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/missing-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

/// docs/adr/0199, amendment of 2026-12-10: a set reads the body of an identity
/// a chain of its document knows, by a codec import whose decode takes no
/// input; a body of another chain, of an identity the chain does not know, or
/// by a codec it may not read by, is refused by the attribute that names it.
///
/// Turns red where `validate_admission_set_bodies` of `generator.rs` lets
/// one of them through, or names another attribute.
#[test]
fn a_set_body_of_no_chain_no_known_identity_or_no_body_codec_is_refused() {
    for (body, attr, value, why) in [
        (
            r#"chain="nope" id="0x1" codec="zint_body""#,
            "chain",
            "nope",
            "that states which entries it admits (unknown-mandatory)",
        ),
        (
            r#"chain="exts" id="0x9" codec="zint_body""#,
            "id",
            "0x9",
            "as its <sce:known id> states it, and it knows 0x1",
        ),
        (
            r#"chain="exts" id="0x1" codec="nothing""#,
            "codec",
            "nothing",
            "'nothing' names no <sce:import> of the codec",
        ),
        (
            r#"chain="exts" id="0x1" codec="nrc""#,
            "codec",
            "nrc",
            "'nrc' names an import of kind 'enum', and a body is read by a codec",
        ),
        (
            r#"chain="exts" id="0x1" codec="flag_body""#,
            "codec",
            "flag_body",
            "'flag_body' names the codec 'codec_chain_flag_entry', whose decode takes flag \
             inputs the chain does not hand it",
        ),
    ] {
        let sets = format!(
            r#"<sce:admission-set name="audit">
    <sce:body {body}/>
  </sce:admission-set>"#
        );
        let (element, said_attr, said_value, rule) = attribute_refusal(&chain_importing(
            NO_BODY,
            &sets,
            ADMITS,
            r#"<sce:known id="0x1" mandatory="false"/>"#,
        ));
        assert_eq!(element, "<sce:body> of <sce:admission-set name='audit'>");
        assert_eq!((said_attr.as_str(), said_value.as_str()), (attr, value));
        assert!(rule.ends_with(why), "{rule}");
    }
    // A body of an entry whose carrier is not its first field is refused as a
    // body its document names is.
    let dir = late_carrier_fixture();
    let refused = generated_in(
        &chain(AUDIT, ADMITS, r#"<sce:known id="0x1" mandatory="false"/>"#),
        &dir,
    );
    let _ = std::fs::remove_dir_all(&dir);
    match refused {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated { attr, rule, .. } => {
                assert_eq!(attr, "id");
                assert!(
                    rule.ends_with("'header' of the chain 'exts' is not"),
                    "{rule}"
                );
            }
            other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
        },
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

/// docs/adr/0199, amendment of 2026-12-10: a set's body is a `SetBody` of the
/// set's `static`, at the chain's site and the identity whole, numbering the
/// codec by its document among the chain's bodies' codecs, of the one type
/// `SetBody::of` is handed, where the `static` is evaluated (docs/adr/0225,
/// D7, sixth and seventeenth amendments), so a read
/// compares no name; the chain's bodies read it by that codec's walk
/// where the reader carries the set, and nothing reads it where the document
/// names no codec for it and the reader carries another set (docs/adr/0225,
/// D7, amendment of 2026-12-20). The chain is ruled by nothing: the rules hold
/// no read of a body.
///
/// Turns red where `admission_set_items` of `rust_view.rs` prints no body,
/// prints a read in it, names the identity with its mark clear or another
/// site, numbers the codec among another type's codecs or by its name at the
/// read, where `numbered_bodies_item` numbers the set's codec by another name
/// or reads it by another walk, where `chain_bodies` numbers a rank the
/// document reads by no codec, where `ChainScanPlan::context` rules the
/// chain, or where `NumberedBodies::add` leaves the bodies a set chooses
/// asking no set (`CHOSEN_BY_SETS`).
#[test]
fn rust_prints_a_sets_bodies_and_rules_the_chain_it_reads_a_body_of() {
    let code = flat_rust(&chain(
        AUDIT,
        ADMITS,
        r#"<sce:known id="0x1" mandatory="true"/>"#,
    ));
    for said in [
        format!(
            "pub static ADMISSION_AUDIT: {RUNTIME}AdmissionSet = {RUNTIME}AdmissionSet {{ \
             refuse_unknown_mandatory: true, refuse_unknown: false, \
             reserved: {RUNTIME}ReservedRule::Read, \
             refuse_unread_body: true, \
             bodies: &[ {RUNTIME}SetBody::of::<PushMessageBodies>(PUSH_MESSAGE_EXTS_SITE, 0x11, \
             \"codec_zenoh_ext_zint\"), \
             ], }};"
        ),
        "const CODECS: &'static [&'static str] = &[\"codec_zenoh_ext_zint\"];".to_string(),
        format!("0 => {RUNTIME}judge_known_body::<{ZINT_WALK}>(reader),"),
        ").reading(0, 1), ];".to_string(),
        format!("const NUMBERS: &'static [u8] = &[{RUNTIME}NO_PLACE];"),
        format!(
            "{RUNTIME}ChainSiteRule<{RUNTIME}AdmitsReading<PushMessageChains, PushMessageBodies>>"
        ),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    for unsaid in [
        "fn read_push_message_exts_body_",
        "PUSH_MESSAGE_EXTS_RULES",
        ".ruled(",
        "read_body::<",
        "CHOSEN_BY_SETS",
    ] {
        assert!(
            !code.contains(unsaid),
            "push_message prints `{unsaid}`:\n{code}"
        );
    }
}

/// A codec of a chain of Zenoh extensions (`codec_zenoh_ext_entry`: `ext_id`
/// at bits 0 to 3, `M` at bit 4, `enc` at bits 5 and 6, `Z` at bit 7, its
/// variant's arm chosen by `enc`), the root holding `sets`, the chain holding
/// `children`. It imports the integer codec of the ZInt arm as `zint_body`,
/// the empty codec of the Unit arm as `unit_body`, and a timestamp, a codec of
/// no arm that frames its bytes by a length, as `stamp_body`.
fn zenoh_chain(sets: &str, children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <sce:import src="codec_zenoh_ext_zint.scxml" kind="codec" as="zint_body"/>
  <sce:import src="codec_zenoh_ext_unit.scxml" kind="codec" as="unit_body"/>
  <sce:import src="codec_zenoh_timestamp_ext.scxml" kind="codec" as="stamp_body"/>
  {sets}
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_zenoh_ext_entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="Z" max-depth="4"
                   entry-id="header" entry-id-except="header.Z"
                   {ADMITS}>
      {children}
    </sce:tlv-chain>
  </datamodel>
</scxml>"#
    )
}

/// docs/adr/0199, amendment of 2026-12-10: where the entry codec's variant
/// dispatches on bits of the identity, the identity states its encoding, the
/// arm those bits select, and a body's codec agrees with it: that arm's own
/// codec, or a codec of no arm that presents something where the arm does.
/// Another arm's codec, or a codec that presents something for an arm that
/// presents nothing, is refused, of a `<sce:known body>` and of a set's
/// `<sce:body>` alike.
///
/// Turns red where `body_encoding_refusal` of `generator.rs` reads the tag
/// off other bits than the identity's, compares the body to no arm, or is not
/// asked by `validate_chain_bodies` or `validate_admission_set_bodies`.
#[test]
fn a_body_whose_codec_disagrees_with_its_identitys_encoding_is_refused() {
    let rule = "the body of an entry of the chain 'exts' of 'push_message' is read by a \
                codec whose encoding agrees with the identity's, the arm of the variant of \
                its entry codec 'codec_zenoh_ext_entry' the identity's bits select; ";
    for (id, body, why) in [
        (
            "0x41",
            "zint_body",
            "'zint_body' is the codec 'codec_zenoh_ext_zint' of the arm 0x1, and the \
             identity's bits select the arm 0x2, whose codec is 'codec_zenoh_ext_zbuf'",
        ),
        (
            "0x21",
            "unit_body",
            "'unit_body' is the codec 'codec_zenoh_ext_unit' of the arm 0x0, and the \
             identity's bits select the arm 0x1, whose codec is 'codec_zenoh_ext_zint'",
        ),
        (
            "0x02",
            "stamp_body",
            "'stamp_body' presents fields, and the arm 0x0 the identity's bits select, \
             'codec_zenoh_ext_unit', presents nothing: an entry of the identity holds no \
             byte after its carrier",
        ),
    ] {
        let (element, attr, value, said) = attribute_refusal(&zenoh_chain(
            "",
            &format!(r#"<sce:known id="{id}" mandatory="false" body="{body}"/>"#),
        ));
        assert_eq!(element, format!("<sce:known id='{id}'>"));
        assert_eq!((attr.as_str(), value.as_str()), ("body", body));
        assert_eq!(said, format!("{rule}{why}"));
    }
    // A set's body is held to the same encoding.
    let (element, attr, value, said) = attribute_refusal(&zenoh_chain(
        r#"<sce:admission-set name="audit">
    <sce:body chain="exts" id="0x41" codec="zint_body"/>
  </sce:admission-set>"#,
        r#"<sce:known id="0x41" mandatory="false" body="stamp_body"/>"#,
    ));
    assert_eq!(element, "<sce:body> of <sce:admission-set name='audit'>");
    assert_eq!((attr.as_str(), value.as_str()), ("codec", "zint_body"));
    assert!(said.starts_with(rule), "{said}");
    // The arm's own codec agrees, and so does a codec of no arm that presents
    // something where the arm does.
    generated_in(
        &zenoh_chain(
            r#"<sce:admission-set name="audit">
    <sce:body chain="exts" id="0x41" codec="stamp_body"/>
  </sce:admission-set>"#,
            r#"<sce:known id="0x21" mandatory="false" body="zint_body"/>
      <sce:known id="0x41" mandatory="false"/>
      <sce:known id="0x02" mandatory="true" body="unit_body"/>"#,
        ),
        &resources(),
    )
    .unwrap_or_else(|e| panic!("bodies that agree with their encodings generate: {e:?}"));
}
