// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0173 decision 5: a `<sce:tlv-chain>` states which entries it
//! admits. Admission is one statement headed by `unknown-mandatory="refuse"`,
//! with the `mandatory-flag` it reads, the `entry-id` its known identities are
//! values of, and one `<sce:known>` per identity; each part without the head,
//! and the head without a part, is refused, as is an identity known twice, a
//! mark that is no one-bit flag of the carrier the identity is read from, and
//! an identity no entry has. A known identity may name a field its entry is
//! kept in (`keep`, docs/adr/0180, D6), which the codec's view adds; a name
//! a field of the codec or another kept identity has is refused. The Rust
//! backend prints the admission into the chain's scan table and the kept
//! entries into the one scan of the chain; every other backend refuses the
//! codec by name, the keep first, and so does the conformance schedule. What a participant's read does with it, frame
//! by frame, is held by `chain::tests` in the runtime and by
//! `backends/rust/forge-conformance/tests/forge_chain_admission.rs` over the
//! corpus.

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::{BitSize, ForgeDocument, TlvRepeat};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the entry codec `codec_chain_admit_entry` is.
fn resources() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// A codec of a chain of `codec_chain_admit_entry` whose `<sce:tlv-chain>`
/// carries `attrs` and holds `children`.
fn chain(attrs: &str, children: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_chain_admit_entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="Z" {attrs}>
      {children}
    </sce:tlv-chain>
  </datamodel>
</scxml>"#
    )
}

/// The identity the admitted chains read: the header less the flag that ends
/// the chain.
const IDENTITY: &str = r#"entry-id="header" entry-id-except="header.Z""#;

const ADMITS: &str = r#"unknown-mandatory="refuse" mandatory-flag="header.M""#;

/// The refusal `xml` is generated to for Rust, its imports read from the
/// tree's fixtures.
fn refused(xml: &str) -> ForgeError {
    match sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric("push_message"),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    ) {
        Err(located) => located.error,
        Ok(_) => panic!("expected a refusal, the document generated:\n{xml}"),
    }
}

/// The validation refusal `xml` is generated to.
fn validation(xml: &str) -> ValidationError {
    match refused(xml) {
        ForgeError::Validation(boxed) => *boxed,
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

#[test]
fn a_chain_reads_its_admission_as_its_document_states_it() {
    let xml = chain(
        &format!("{IDENTITY} {ADMITS}"),
        r#"<sce:known id="0x1" mandatory="false"/><sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
    );
    let model =
        match sce_build::forge::parser::parse_forge(&xml, DocumentLabel::symmetric("push_message"))
        {
            Ok(Some(ForgeDocument::Codec(m))) => m,
            Ok(_) => panic!("the chain is a codec"),
            Err(located) => panic!("the chain parses: {:?}", located.error),
        };
    let exts = model
        .fields
        .iter()
        .find(|f| f.id == "exts")
        .expect("the codec holds the chain");
    let BitSize::TlvChain {
        admission: Some(admission),
        ..
    } = &exts.bit_size
    else {
        panic!("the chain states its admission: {:?}", exts.bit_size);
    };
    assert_eq!(admission.mandatory_carrier, "header");
    assert_eq!(admission.mandatory_flag, "M");
    let known: Vec<(u64, TlvRepeat)> = admission.known.iter().map(|k| (k.id, k.repeat)).collect();
    assert_eq!(known, vec![(1, TlvRepeat::Last), (2, TlvRepeat::Refuse)]);
}

#[test]
fn a_part_of_an_admission_without_its_head_or_the_head_without_a_part_is_refused() {
    for (attrs, children, stated, missing) in [
        (
            format!(r#"{IDENTITY} unknown-mandatory="refuse""#),
            "",
            r#"unknown-mandatory="refuse""#,
            "mandatory-flag",
        ),
        (
            ADMITS.to_string(),
            "",
            r#"unknown-mandatory="refuse""#,
            "entry-id",
        ),
        (
            format!(r#"{IDENTITY} mandatory-flag="header.M""#),
            "",
            r#"mandatory-flag="header.M""#,
            r#"unknown-mandatory="refuse""#,
        ),
        (
            IDENTITY.to_string(),
            r#"<sce:known id="0x1" mandatory="false"/>"#,
            "<sce:known>",
            r#"unknown-mandatory="refuse""#,
        ),
    ] {
        match validation(&chain(&attrs, children)) {
            ValidationError::CodecChainAdmissionIncomplete {
                codec,
                chain,
                stated: said,
                missing: needed,
            } => {
                assert_eq!((codec.as_str(), chain.as_str()), ("push_message", "exts"));
                assert_eq!(
                    (said.as_str(), needed.as_str()),
                    (stated, missing),
                    "{attrs}"
                );
            }
            other => panic!("expected codec/chain-admission-incomplete, got {other:?}"),
        }
    }
}

#[test]
fn an_identity_known_twice_is_refused() {
    let xml = chain(
        &format!("{IDENTITY} {ADMITS}"),
        r#"<sce:known id="0x2" mandatory="false"/><sce:known id="2" mandatory="false" repeat="refuse"/>"#,
    );
    match validation(&xml) {
        ValidationError::CodecChainKnownIdDuplicate { chain, id, .. } => {
            assert_eq!((chain.as_str(), id.as_str()), ("exts", "2"));
        }
        other => panic!("expected codec/chain-known-id-duplicate, got {other:?}"),
    }
}

#[test]
fn a_mark_that_is_no_one_bit_flag_of_the_identitys_carrier_is_refused() {
    let xml = chain(
        &format!(r#"{IDENTITY} unknown-mandatory="refuse" mandatory-flag="header.ext_id""#),
        r#"<sce:known id="0x1" mandatory="false"/>"#,
    );
    match validation(&xml) {
        ValidationError::CodecChainMandatoryFlagNotCarrierBit {
            flag,
            carrier,
            entry,
            candidates,
            ..
        } => {
            assert_eq!(flag, "header.ext_id");
            assert_eq!(carrier, "header");
            assert_eq!(entry, "codec_chain_admit_entry");
            assert_eq!(
                candidates,
                vec!["header.M".to_string(), "header.Z".to_string()]
            );
        }
        other => panic!("expected codec/chain-mandatory-flag-not-carrier-bit, got {other:?}"),
    }
}

#[test]
fn an_identity_no_entry_has_is_refused() {
    for (id, why) in [
        ("0x11", "sets the mandatory flag 'header.M'"),
        (
            "0x80",
            "sets a bit outside the identity the chain's entry-id reads",
        ),
    ] {
        let xml = chain(
            &format!("{IDENTITY} {ADMITS}"),
            &format!(
                r#"<sce:known id="0x1" mandatory="false"/><sce:known id="{id}" mandatory="false"/>"#
            ),
        );
        match validation(&xml) {
            ValidationError::CodecChainKnownIdOutsideIdentity {
                id: known,
                why: said,
                mask,
                ..
            } => {
                assert_eq!((known.as_str(), said.as_str()), (id, why));
                // The header less Z and M.
                assert_eq!(mask, 0x6f);
            }
            other => panic!("expected codec/chain-known-id-outside-identity, got {other:?}"),
        }
    }
}

/// The Rust the admitted chain of the tree generates with its views, its
/// whitespace read as one space.
fn rust_of_admitted_chain() -> String {
    let path = resources().join("codec_chain_admit.scxml");
    let source = std::fs::read_to_string(&path).expect("the fixture is readable");
    let code = sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric("codec_chain_admit"),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("codec_chain_admit generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n");
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_rust_scan_table_of_a_chain_holds_its_admission() {
    let code = rust_of_admitted_chain();
    let runtime = "::sce_forge_runtime::codec::";
    for said in [
        format!(
            "static CODEC_CHAIN_ADMIT_EXTENSIONS_ADMIT: {runtime}ChainAdmit = \
             {runtime}ChainAdmit::new( &[(0x1, {runtime}Repeat::Last), \
             (0x2, {runtime}Repeat::Refuse)], {runtime}Span {{ shift: 0, mask: 0x7f }}, \
             {runtime}Span::range(4, 1), );"
        ),
        // The scan table's admission is its type, so the scan of a chain that
        // states none calls no judgement (docs/adr/0173 decision 4).
        format!(
            "static CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN: \
             {runtime}ChainScanTable<&'static {runtime}ChainAdmit> = \
             {runtime}ChainScanTable::new("
        ),
        ".admitting(&CODEC_CHAIN_ADMIT_EXTENSIONS_ADMIT);".to_string(),
        format!(
            "{runtime}walk_chain_with::<super::codec_chain_admit_entry::CodecChainAdmitEntryWalk, \
             _, _, 0>(cursor, &CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN, \
             CODEC_CHAIN_ADMIT_EXTENSIONS_SITE, _hook,"
        ),
    ] {
        assert!(
            code.contains(&said),
            "codec_chain_admit does not print `{said}`:\n{code}"
        );
    }
}

/// The backends that print a chain's admission: Rust, through the chain's
/// scan table, and C11, C++, Go, Kotlin, Swift and Python, through the walk of
/// its read (docs/adr/0229): every backend there is.
const PRINTS_ADMISSION: [Language; 7] = [
    Language::Rust,
    Language::C11,
    Language::Cpp,
    Language::Go,
    Language::Kotlin,
    Language::Swift,
    Language::Python,
];

/// The options the generation of `lang` names: Go qualifies every import by
/// its module.
fn options_of(lang: Language) -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: matches!(lang, Language::Go).then(|| "example.com/generated".to_string()),
        ..Default::default()
    }
}

/// Every backend that prints no admission, each with the options its generation
/// names: Go qualifies every import by its module. Every backend but those of
/// [`PRINTS_ADMISSION`], a backend added to `Language` among them, is held to
/// refuse it.
fn refusing() -> Vec<(Language, ForgeCompileOptions)> {
    Language::ALL
        .iter()
        .copied()
        .filter(|lang| !PRINTS_ADMISSION.contains(lang))
        .map(|lang| (lang, options_of(lang)))
        .collect()
}

#[test]
fn a_known_identity_reads_the_field_its_entry_is_kept_in() {
    let xml = chain(
        &format!("{IDENTITY} {ADMITS}"),
        r#"<sce:known id="0x1" mandatory="false" keep="first_ext"/><sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
    );
    let model =
        match sce_build::forge::parser::parse_forge(&xml, DocumentLabel::symmetric("push_message"))
        {
            Ok(Some(ForgeDocument::Codec(m))) => m,
            Ok(_) => panic!("the chain is a codec"),
            Err(located) => panic!("the chain parses: {:?}", located.error),
        };
    let BitSize::TlvChain {
        admission: Some(admission),
        ..
    } = &model
        .fields
        .iter()
        .find(|f| f.id == "exts")
        .expect("the codec holds the chain")
        .bit_size
    else {
        panic!("the chain states its admission");
    };
    let kept: Vec<(u64, Option<&str>)> = admission
        .known
        .iter()
        .map(|k| (k.id, k.keep.as_deref()))
        .collect();
    assert_eq!(kept, vec![(1, Some("first_ext")), (2, None)]);
}

#[test]
fn a_keep_whose_name_a_field_or_another_keep_has_is_refused() {
    for (children, value, clash) in [
        (
            r#"<sce:known id="0x1" mandatory="false" keep="kind"/>"#,
            "kind",
            "a field of the codec has this name",
        ),
        (
            r#"<sce:known id="0x1" mandatory="false" keep="body"/>"#,
            "body",
            "a field of the codec has this name",
        ),
        (
            r#"<sce:known id="0x1" mandatory="false" keep="ext"/><sce:known id="0x2" mandatory="false" keep="ext"/>"#,
            "ext",
            "another identity is kept in a field of this name",
        ),
    ] {
        match validation(&chain(&format!("{IDENTITY} {ADMITS}"), children)) {
            ValidationError::AttributeRuleViolated {
                attr,
                value: said,
                rule,
                ..
            } => {
                assert_eq!((attr.as_str(), said.as_str()), ("keep", value));
                assert!(rule.ends_with(clash), "{rule}");
            }
            other => panic!("expected an attribute rule refusal of keep, got {other:?}"),
        }
    }
}

/// docs/adr/0180, D6 and docs/adr/0225, D2: the view keeps each entry it
/// names a field for by the runtime's one keep, handed its admission, the
/// place of the carrier, its table of each kept identity and slot, and the
/// slots, each taken into its field after the scan.
///
/// Turns red where `ChainNotes::keep` of `rust_view.rs` writes a slot other
/// than the kept field's place or an identity other than the whole one, or
/// where `ChainNotes::around` takes the slots into the fields out of order.
#[test]
fn the_rust_view_keeps_an_entry_from_its_one_scan_of_the_chain() {
    let code = rust_of_admitted_chain();
    let runtime = "::sce_forge_runtime::codec::";
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
    for said in [
        format!("pub ext_one: {runtime}Maybe<{entry}>,"),
        format!("pub ext_two: {runtime}Maybe<{entry}>,"),
        format!(
            "let mut _slots_extensions: [{runtime}Maybe<{entry}>; 2] = \
             [{runtime}Maybe::none(), {runtime}Maybe::none()];"
        ),
        // The scan keeps each entry by the identity that names it, in the
        // slot of the field it is kept in, by the keep its read hands it; the
        // chain ends at the entry whose flag is clear, so it holds one entry or
        // more, and the same keep holds its first entry.
        format!(
            "Some(&mut {runtime}KeepByIdentity::new(&CODEC_CHAIN_ADMIT_EXTENSIONS_ADMIT, 0, \
             &[(0x1, 0), (0x2, 1)], &mut _slots_extensions).keeping_first(&mut _first))"
        ),
        "let [_kept_ext_one, _kept_ext_two] = _slots_extensions;".to_string(),
        "ext_one: _kept_ext_one,".to_string(),
        "ext_two: _kept_ext_two,".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "codec_chain_admit does not print `{said}`:\n{code}"
        );
    }
}

/// docs/adr/0225, D2: a view whose scan of a chain only keeps entries, those
/// of the identities it names a field for and the chain's first entry,
/// declares no judge of its own: no struct beside its scan and no impl of the
/// runtime's `Judge`, which the runtime's keep is the one impl of.
///
/// Turns red where `ChainNotes::judge` of `rust_view.rs` declares `Noted`
/// for a site whose only steps are its keep, or keeps the first entry of a
/// chain that keeps entries by a step of its own (`if headed && keep.is_none()`).
#[test]
fn a_view_that_only_keeps_declares_no_judge() {
    let code = rust_of_admitted_chain();
    for unsaid in ["struct Noted", "for Noted<", "Judge<", "self.kept_"] {
        assert!(
            !code.contains(unsaid),
            "codec_chain_admit declares a judge of its own (`{unsaid}`):\n{code}"
        );
    }
}

#[test]
fn every_backend_that_prints_no_admission_refuses_it_by_name() {
    let xml = chain(
        &format!(r#"{IDENTITY} {ADMITS} max-depth="4""#),
        r#"<sce:known id="0x1" mandatory="false"/><sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
    );
    for (lang, options) in refusing() {
        let refused = sce_build::compile_forge_with_imports(
            &xml,
            DocumentLabel::symmetric("push_message"),
            lang,
            &resources(),
            &options,
        )
        .err()
        .unwrap_or_else(|| panic!("{lang:?} wrote a chain's admission it does not judge"));
        match refused.error {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => assert_eq!(
                    detail,
                    format!(
                        "codec 'push_message': the <sce:tlv-chain id='exts' \
                         unknown-mandatory=\"refuse\">, which states which entries the chain \
                         admits, has no {lang:?} lowering yet"
                    ),
                ),
                other => panic!("expected generate/unsupported-feature, got {other:?}"),
            },
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        }
    }
}

#[test]
fn every_backend_that_prints_no_admission_refuses_a_keep_by_name_and_the_schedule_reads_it() {
    let admitted = resources().join("codec_chain_admit.scxml");
    for (lang, options) in refusing() {
        let refused = sce_build::compile_forge_file(&admitted, lang, &[], &options)
            .err()
            .unwrap_or_else(|| panic!("{lang:?} wrote a chain's keep it does not lower"));
        let detail = match refused.error {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("expected generate/unsupported-feature, got {other:?}"),
            },
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        };
        assert_eq!(
            detail,
            format!(
                "codec 'codec_chain_admit': the <sce:known id='0x1' keep='ext_one'> of the \
                 <sce:tlv-chain id='extensions'>, which keeps an entry of the chain in a field \
                 of the view, has no {lang:?} lowering yet"
            ),
        );
        let scheduled = sce_build::codec_construct_refusal_file(&admitted, &[], &options, lang)
            .expect("the chain reads")
            .expect("the chain is a codec");
        assert_eq!(scheduled.as_deref(), Some(detail.as_str()), "{lang:?}");
    }
    for lang in PRINTS_ADMISSION {
        assert_eq!(
            sce_build::codec_construct_refusal_file(&admitted, &[], &options_of(lang), lang)
                .expect("the chain reads"),
            Some(None),
            "{lang:?}"
        );
    }
}
