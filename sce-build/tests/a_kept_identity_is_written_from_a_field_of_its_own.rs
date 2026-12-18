// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0180, amendment of 2026-12-18 (SR30): a chain that states which
//! entries it admits may write each identity it keeps from a field of its own
//! of the codec's parts (`tail="list|none"`), the field holding the body's
//! parts, and hold only the entries after them as its list, or no list.
//!
//! The chain states it with `tail`, beside its admission and a `keep`, never
//! beside a place, ended by an entry flag and gated. Rust prints the fields and
//! writes each present one before the list, the flag that says another entry
//! follows set where a later field or the list holds one; every other backend
//! refuses the chain by its tail. What the written frames are, byte for byte,
//! is held by `forge_chain_kept.rs` of the conformance crate.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::{BitSize, CodecModel, ForgeDocument, TlvTail};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the entry codecs and their arms are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The path of the runtime's codec module, as the generated code names it.
const RUNTIME: &str = "::sce_forge_runtime::codec::";

/// A codec of a chain of `entry` gated by the flag `Z` of its first byte, the
/// chain stating its admission and carrying `attrs` besides, holding `children`,
/// and a trailer after it.
fn chain_of(entry: &str, attrs: &str, children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="{entry}.scxml" kind="codec" as="{entry}"/>
  <datamodel>
    <sce:flags id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="exts" type="{entry}" sce:byte="1"
                   sce:present-if="kind.Z"
                   terminate-on="entry-flag" entry-flag-name="Z" max-depth="4"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M"
                   {attrs}>
      {children}
    </sce:tlv-chain>
    <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
    )
}

/// [`chain_of`] a chain of Zenoh extensions (`codec_zenoh_ext_entry`: `ext_id` at
/// bits 0 to 3, `M` at bit 4, `enc` at bits 5 and 6, `Z` at bit 7, its variant's
/// arm chosen by `enc`).
fn chain(attrs: &str, children: &str) -> String {
    chain_of("codec_zenoh_ext_entry", attrs, children)
}

/// Three identities the chain keeps, one of each arm: the unit 0x02, the
/// integer 0x21 and the byte string 0x43, stated in the order they are written.
const KEPT: &str = r#"<sce:known id="0x02" mandatory="false" keep="marker"/>
      <sce:known id="0x21" mandatory="false" keep="count"/>
      <sce:known id="0x43" mandatory="false" keep="value"/>"#;

/// The codec `xml` parses to, its grammar first where the build runs it.
fn parsed(xml: &str) -> CodecModel {
    match sce_build::forge::parser::parse_forge(xml, DocumentLabel::symmetric("push_message")) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        Ok(_) => panic!("the document is a codec"),
        Err(located) => panic!("the document parses: {:?}", located.error),
    }
}

/// The tail the chain `exts` of `m` states.
fn tail(m: &CodecModel) -> Option<TlvTail> {
    let exts = m
        .fields
        .iter()
        .find(|f| f.id == "exts")
        .expect("the codec holds the chain");
    match &exts.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission.tail,
        other => panic!("the chain states its admission: {other:?}"),
    }
}

/// What `xml` generates to for `lang`, its imports read from the tree's
/// fixtures.
fn generated(
    xml: &str,
    lang: Language,
    options: &ForgeCompileOptions,
) -> Result<String, ForgeError> {
    sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric("push_message"),
        lang,
        &resources(),
        options,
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

/// What `xml` generates to for Rust with its views, its whitespace read as one
/// space.
fn flat_rust(xml: &str) -> String {
    let options = ForgeCompileOptions {
        views: true,
        ..ForgeCompileOptions::default()
    };
    generated(xml, Language::Rust, &options)
        .unwrap_or_else(|e| panic!("the document generates for Rust: {e:?}\n{xml}"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The validation refusal `xml` is generated to.
fn validation(xml: &str) -> ValidationError {
    match generated(xml, Language::Rust, &ForgeCompileOptions::default()) {
        Err(ForgeError::Validation(boxed)) => *boxed,
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document generated:\n{xml}"),
    }
}

/// The attribute, its value and the rule of the attribute refusal `xml` is
/// generated to.
fn attribute_refusal(xml: &str) -> (String, String, String) {
    match validation(xml) {
        ValidationError::AttributeRuleViolated {
            attr, value, rule, ..
        } => (attr, value, rule),
        other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
    }
}

/// The sentence the backend of `lang` refuses `xml` with.
fn refused_on(lang: Language, xml: &str) -> String {
    let options = ForgeCompileOptions {
        go_module_prefix: matches!(lang, Language::Go).then(|| "example.com/generated".to_string()),
        ..Default::default()
    };
    match generated(xml, lang, &options) {
        Err(ForgeError::Generate(boxed)) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        Err(other) => panic!("expected generate/unsupported-feature, got {other:?}"),
        Ok(_) => panic!("{lang:?} wrote what it does not judge:\n{xml}"),
    }
}

/// The chain states what the parts hold of it beside its kept identities, and
/// says so in its AST; a chain that does not state it keeps its AST.
///
/// Turns red where `parse_tlv_admission` reads `tail` as another word, or
/// `TlvAdmission::tail` serializes where it is not stated.
#[test]
fn a_chain_states_what_its_parts_hold_beside_the_identities_it_keeps() {
    assert_eq!(
        tail(&parsed(&chain(r#"tail="list""#, KEPT))),
        Some(TlvTail::List)
    );
    let unlisted = parsed(&chain(r#"tail="none""#, KEPT));
    assert_eq!(tail(&unlisted), Some(TlvTail::Unlisted));
    let ast = serde_json::to_value(&unlisted).expect("the codec serializes");
    assert!(ast.to_string().contains("\"tail\":\"none\""), "{ast}");
    let listed = parsed(&chain("", KEPT));
    assert_eq!(tail(&listed), None);
    let ast = serde_json::to_value(&listed).expect("the codec serializes");
    assert!(!ast.to_string().contains("\"tail\""), "{ast}");
}

/// A tail that is no word it takes: the grammar refuses it first where it
/// runs, and the parser in its own words where it does not.
#[test]
fn a_tail_that_is_no_word_it_takes_is_refused() {
    let refused = match sce_build::forge::parser::parse_forge(
        &chain(r#"tail="some""#, KEPT),
        DocumentLabel::symmetric("push_message"),
    ) {
        Err(located) => located,
        Ok(_) => panic!("a tail that is no word it takes must be refused"),
    };
    let expected = if cfg!(feature = "xsd") {
        "xml/schema-validation"
    } else {
        "validation/invalid-attribute"
    };
    assert_eq!(refused.diagnostic_payload().code.as_str(), expected);
}

/// A tail is a part of the admission, written from the identities it keeps,
/// and a chain placed by identity holds its entries otherwise.
///
/// Turns red where `parse_tlv_admission` reads `tail` on a chain that states no
/// admission, on one no identity of which names a `keep`, or beside `place`.
#[test]
fn a_tail_without_the_admission_or_a_keep_or_beside_a_place_is_refused() {
    let without_admission = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_zenoh_ext_entry" sce:byte="1" max-depth="4" tail="list"/>
  </datamodel>
</scxml>"#;
    match validation(without_admission) {
        ValidationError::CodecChainAdmissionIncomplete {
            stated, missing, ..
        } => assert_eq!(
            (stated.as_str(), missing.as_str()),
            (r#"tail="list""#, r#"unknown-mandatory="refuse""#)
        ),
        other => panic!("expected codec/chain-admission-incomplete, got {other:?}"),
    }
    let (attr, value, rule) = attribute_refusal(&chain(
        r#"tail="none""#,
        r#"<sce:known id="0x02" mandatory="false"/>"#,
    ));
    assert_eq!((attr.as_str(), value.as_str()), ("tail", "none"));
    assert!(
        rule.ends_with("no <sce:known> of the chain names a keep"),
        "{rule}"
    );
    let (attr, value, rule) = attribute_refusal(&chain(r#"tail="list" place="by-identity""#, KEPT));
    assert_eq!((attr.as_str(), value.as_str()), ("tail", "list"));
    assert!(rule.ends_with("state one or the other"), "{rule}");
}

/// A chain whose fields and tail may hold no entry is gated, and one whose
/// entries say whether another follows is ended by an entry flag.
///
/// Turns red where `validate_tail_chain` lets an ungated chain through.
#[test]
fn a_tail_chain_its_fields_cannot_write_whole_is_refused() {
    let ungated = chain(r#"tail="list""#, KEPT).replace(r#"sce:present-if="kind.Z""#, "");
    let (attr, value, rule) = attribute_refusal(&ungated);
    assert_eq!((attr.as_str(), value.as_str()), ("tail", "list"));
    assert!(rule.contains("gate it by sce:present-if"), "{rule}");
}

/// Every backend but Rust refuses the chain by its tail.
///
/// Turns red where `tail_chain_refusal` of `generator.rs` is not asked by a backend,
/// or `prints_tail_chain` holds of one that does not print it.
#[test]
fn every_backend_but_rust_refuses_a_tail_chain_by_its_tail() {
    let unlisted = chain(r#"tail="none""#, KEPT);
    for lang in Language::ALL
        .iter()
        .copied()
        .filter(|lang| *lang != Language::Rust)
    {
        assert_eq!(
            refused_on(lang, &unlisted),
            format!(
                "codec 'push_message': the <sce:tlv-chain id='exts' tail=\"none\">, which writes \
                 each identity the chain keeps from a field of its own of the codec's parts, has \
                 no {lang:?} lowering yet"
            )
        );
    }
}

/// The parts hold the body of each kept identity in a field of its own, of
/// the parts of the codec of the arm its bits select, and the list within the
/// depth those fields leave; the form says each field; the encode writes each
/// present one before the list, its header the identity with `Z` set where a
/// later field or the list holds an entry, and the message's `Z` where any does.
///
/// Turns red where `parts_definition`, `parts_list_bound_args` or `kept_entries`
/// of `rust_source.rs` print otherwise.
#[test]
fn rust_writes_each_kept_identity_from_a_field_of_its_own() {
    let code = flat_rust(&chain(r#"tail="list""#, KEPT));
    let entry = "super::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'a>";
    for said in [
        format!("pub marker: {RUNTIME}Maybe<super::codec_zenoh_ext_unit::CodecZenohExtUnitParts>,"),
        format!("pub count: {RUNTIME}Maybe<super::codec_zenoh_ext_zint::CodecZenohExtZintParts>,"),
        format!("pub value: {RUNTIME}Maybe<super::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts<'a>>,"),
        format!("pub exts: {RUNTIME}Maybe<{RUNTIME}Bounded<{RUNTIME}FrameSlice<'a, {entry}>, 1, 1>>,"),
        "fn count(&self) -> Option<&impl super::codec_zenoh_ext_zint::CodecZenohExtZintForm>;"
            .to_string(),
        "fn value(&self) -> Option<&impl super::codec_zenoh_ext_zbuf::CodecZenohExtZbufForm> { self.value.as_option() }"
            .to_string(),
        "0x02 | (u8::from(src.count().is_some() || src.value().is_some() || _k_exts > 0) << 7)"
            .to_string(),
        "0x21 | (u8::from(src.value().is_some() || _k_exts > 0) << 7)".to_string(),
        "0x43 | (u8::from(_k_exts > 0) << 7)".to_string(),
        "let _p_kind_z_0: bool = src.exts().is_some() || src.marker().is_some() || src.count().is_some() || src.value().is_some();"
            .to_string(),
        "marker: {RUNTIME}Maybe::none(), count: {RUNTIME}Maybe::none(), value: {RUNTIME}Maybe::none(),"
            .replace("{RUNTIME}", RUNTIME),
    ] {
        assert!(code.contains(&said), "push_message does not print `{said}`:\n{code}");
    }
    // The same chain under `tail="none"` holds no list in its parts, and
    // its form presents the list as none.
    let unlisted = flat_rust(&chain(r#"tail="none""#, KEPT));
    assert!(
        !unlisted.contains(&format!(
            "pub exts: {RUNTIME}Maybe<{RUNTIME}Bounded<{RUNTIME}FrameSlice<"
        )),
        "a chain of no tail holds its list in the parts:\n{unlisted}"
    );
    let none = format!(
        "None::<{RUNTIME}BoundedIter<::core::iter::Empty<&'static {}<'static>>, 4, 1>>",
        "super::codec_zenoh_ext_entry::CodecZenohExtEntryParts"
    );
    assert!(unlisted.contains(&none), "{unlisted}");
    // The same chain held as its list writes no field of its own.
    let listed = flat_rust(&chain("", KEPT));
    assert!(
        !listed.contains("fn count(&self) -> Option<&impl"),
        "a chain held as its list writes a field of its own:\n{listed}"
    );
}

/// An identity the bind waits for is not written from a field, and the body of
/// one that says the input the bind hands set is refused before a byte is
/// written: a field follows no entry the bind waits for.
///
/// Turns red where `kept_in_fields` of `generator.rs` keeps the identity a bind
/// waits for, or `kept_checks` of `rust_source.rs` does not hold the body to the
/// input.
#[test]
fn rust_writes_a_kept_value_only_where_it_says_no_marker_before_it() {
    let xml = chain_of(
        "codec_zenoh_value_entry",
        r#"tail="none""#,
        r#"<sce:entry-flag-bind input="after_shm" previous-entry-id="0x4"/>
      <sce:known id="0x4" mandatory="false" keep="shm"/>
      <sce:known id="0x43" mandatory="false" repeat="refuse" keep="value"/>"#,
    );
    // The encode refuses such a body, which the codec states.
    let refusing = r#"sce:kind="codec" sce:encode-may-fail="true""#;
    match validation(&xml) {
        ValidationError::CodecUndeclaredEncodeRefusal { element, kind, .. } => assert_eq!(
            (element.as_str(), kind.as_str()),
            ("exts", "PresentIfMismatch")
        ),
        other => panic!("expected codec/undeclared-encode-refusal, got {other:?}"),
    }
    let code = flat_rust(&xml.replacen(r#"sce:kind="codec""#, refusing, 1));
    for said in [
        format!("pub value: {RUNTIME}Maybe<super::codec_zenoh_value_zbuf::CodecZenohValueZbufParts<'a>>,"),
        "if src.value().is_some_and(super::codec_zenoh_value_zbuf::CodecZenohValueZbufWire::input_after_shm) { return Err(CodecError::PresentIfMismatch); }"
            .to_string(),
        "0x43 | (u8::from(_k_exts > 0) << 7)".to_string(),
    ] {
        assert!(code.contains(&said), "push_message does not print `{said}`:\n{code}");
    }
    assert!(
        !code.contains("fn shm(&self) -> Option<&impl"),
        "the marker a bind waits for is written from a field:\n{code}"
    );
}

/// The printer refuses, by the chain, a chain whose entries carry a flag no
/// field of its own says, and one whose fields leave its list no entry.
///
/// Turns red where `kept_writes` of `rust_source.rs` lets either through.
#[test]
fn rust_refuses_a_tail_chain_its_fields_cannot_write() {
    let flagged = chain(
        r#"tail="none""#,
        r#"<sce:known id="0x2" mandatory="false" keep="marker"/>"#,
    )
    .replace(
        r#"entry-id="header" entry-id-except="header.Z""#,
        r#"entry-id="header.ext_id""#,
    );
    let said = refused_on(Language::Rust, &flagged);
    assert!(
        said.contains("the chain `exts` writes its kept identities from fields of their own"),
        "{said}"
    );
    assert!(
        said.contains("is neither a bit of the identity nor"),
        "{said}"
    );
    let four = format!(r#"{KEPT}<sce:known id="0x01" mandatory="false" keep="other"/>"#);
    let said = refused_on(Language::Rust, &chain(r#"tail="list""#, &four));
    assert!(
        said.contains("which leaves no entry of its max-depth (4) for its list"),
        "{said}"
    );
    // The same four under `tail="none"` hold no list, and are written.
    flat_rust(&chain(r#"tail="none""#, &four));
}
