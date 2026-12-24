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
fn the_rust_scan_of_a_chain_is_handed_its_admission_beside_its_rule() {
    let code = rust_of_admitted_chain();
    let runtime = "::sce_forge_runtime::codec::";
    for said in [
        // What the chain admits, an entry of the tables of its codec's chains
        // (docs/adr/0225, D7, fifth amendment).
        format!(
            "const ADMITS: &'static [{runtime}ChainAdmit] = &[ \
             {runtime}ChainAdmit::new( &[(0x1, {runtime}Repeat::Last), \
             (0x2, {runtime}Repeat::Refuse)], {runtime}Span {{ shift: 0, mask: 0x7f }}, \
             {runtime}Span::range(4, 1), ), ];"
        ),
        // The scan states nothing of what the chain admits, which the rule of
        // the chain's site holds beside it (docs/adr/0225, D3, amendment of
        // 2026-12-17, and D7).
        format!(
            "impl {runtime}ChainTables for CodecChainAdmitChains {{ \
             const SCANS: &'static [{runtime}ChainScanTable] = &[ \
             {runtime}ChainScanTable::new("
        ),
        format!(
            "const CODEC_CHAIN_ADMIT_EXTENSIONS_SITE_RULE: \
             {runtime}ChainSiteRule<{runtime}AdmitsReading<CodecChainAdmitChains, ()>> = \
             {runtime}ChainSiteRule::new(&CODEC_CHAIN_ADMIT_EXTENSIONS_SITE, \
             CodecChainAdmitChains::SCAN_"
        ),
        format!("{runtime}AdmitsReading::new(CodecChainAdmitChains::ADMIT_"),
        format!(
            "{runtime}ChainHook::walk::<super::codec_chain_admit_entry::CodecChainAdmitEntryWalk, \
             _, 0>(_hook, cursor, CODEC_CHAIN_ADMIT_EXTENSIONS_SITE_RULE, &mut _keep)"
        ),
    ] {
        assert!(
            code.contains(&said),
            "codec_chain_admit does not print `{said}`:\n{code}"
        );
    }
}

/// The backends that print no chain's admission: none. Rust prints one through
/// the chain's scan table, and C11, C++, Go, Kotlin, Swift and Python through
/// the walk of its read (docs/adr/0229). A backend added to `Language` is held
/// to print one until it is named here, and to refuse one by name from then on.
const PRINTS_NO_ADMISSION: &[Language] = &[];

/// The options the generation of `lang` names: Go qualifies every import by
/// its module.
fn options_of(lang: Language) -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: matches!(lang, Language::Go).then(|| "example.com/generated".to_string()),
        ..Default::default()
    }
}

/// The backends that print no admission, or the ones that do, as `prints` asks,
/// each with the options its generation names.
fn backends(prints: bool) -> Vec<(Language, ForgeCompileOptions)> {
    Language::ALL
        .iter()
        .copied()
        .filter(|lang| PRINTS_NO_ADMISSION.contains(lang) != prints)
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

/// docs/adr/0180, D6 and docs/adr/0225, D2, amendment of 2026-12-17: the view
/// keeps each entry it names a field for by the scan itself, handed the slot
/// of each rank as a constant the chain's admission makes of each kept
/// identity and its slot, and the slots; the chain's first entry is kept by
/// the runtime's keep of it. docs/adr/0227, amendment of 2026-12-22: the view
/// keeps an entry, so it is read into the place its caller names, and each
/// slot is a borrow of its field there, made none before the scan, with no
/// array of slots taken into the fields after it.
///
/// Turns red where `ChainNotes::rule_places` of `rust_view.rs` writes a slot
/// other than the kept field's place, an identity other than the whole one, or
/// a count other than the identities the document knows, where
/// `ChainNotes::keep` hands the walk other slots, where
/// `ChainNotes::kept_slots` borrows the fields out of order or makes none of
/// them none, or where `view_read_in_place` of `codec.rs.jinja2` reads a
/// view that keeps an entry by its value read.
#[test]
fn the_rust_view_keeps_an_entry_from_its_one_scan_of_the_chain() {
    let code = rust_of_admitted_chain();
    let runtime = "::sce_forge_runtime::codec::";
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
    for said in [
        format!("pub ext_one: {runtime}Maybe<{entry}>,"),
        format!("pub ext_two: {runtime}Maybe<{entry}>,"),
        format!("_out.ext_one = {runtime}Maybe::none();"),
        format!("_out.ext_two = {runtime}Maybe::none();"),
        format!(
            "let mut _slots_extensions: [&mut {runtime}Maybe<{entry}>; 2] = \
             [&mut _out.ext_one, &mut _out.ext_two];"
        ),
        // The scan keeps each entry by the rank its admission reads, in the
        // slot of the field it is kept in, a run of the tables of the codec's
        // chains the admission makes, which the rule of the chain's site
        // places for each rank, and notes no kind; the chain ends at the entry
        // whose flag is clear, so it holds one entry or more, and the keep
        // holds its first.
        "as usize].kept_by_rank::<2>(&[(0x1, 0), (0x2, 1)]), ]);".to_string(),
        ".placing(CodecChainAdmitChains::PLACES_".to_string(),
        format!(", {runtime}NO_PLACES));"),
        format!(
            "let mut _keep: {runtime}Kept<'_, {entry}, 0, _, _, _> = {runtime}Kept::new([])\
             .keeping(&mut _slots_extensions).heading(&mut _first);"
        ),
    ] {
        assert!(
            code.contains(&said),
            "codec_chain_admit does not print `{said}`:\n{code}"
        );
    }
    for unsaid in [
        "= _slots_extensions;",
        "_kept_ext_one",
        "*_out = Self::read_with(cursor, _hook);",
    ] {
        assert!(
            !code.contains(unsaid),
            "codec_chain_admit reads a kept entry by a copy (`{unsaid}`):\n{code}"
        );
    }
}

/// docs/adr/0225, D2: a view whose scan of a chain only keeps entries, those
/// of the identities it names a field for and the chain's first entry,
/// declares no judge of its own: no struct beside its scan and no impl of the
/// runtime's `Judge`, which the runtime's keep is the one impl of.
///
/// Turns red where `ChainNotes::judge` of `rust_view.rs` declares a struct or
/// keeps the entries it keeps by identity by a judge of its own.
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
    for (lang, options) in backends(false) {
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
    for (lang, options) in backends(false) {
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
    for (lang, options) in backends(true) {
        assert_eq!(
            sce_build::codec_construct_refusal_file(&admitted, &[], &options, lang)
                .expect("the chain reads"),
            Some(None),
            "{lang:?}"
        );
    }
}

/// The Rust `xml`, the document of the codec `name`, generates with its
/// views, its whitespace read as one space.
fn rust_with_views(name: &str, xml: &str) -> String {
    let code = sce_build::compile_forge_with_imports(
        xml,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resources(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n");
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A codec of a chain of `codec_chain_admit_entry` that states its admission,
/// keeps identity 1, and whose field after it is read where the chain holds
/// an entry of the identity `asked`.
fn gated_by(asked: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="push_message">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="codec_chain_admit_entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="Z" {IDENTITY} {ADMITS}>
      <sce:known id="0x1" mandatory="false" keep="one_ext"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>
    </sce:tlv-chain>
    <sce:field id="marked" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="exts.has({asked})"/>
  </datamodel>
</scxml>"#
    )
}

/// docs/adr/0225, D2, amendment of 2026-12-17: a gate after a chain that
/// asks for an identity its admission knows is read from the notes the scan
/// takes by the rank it reads each entry's identity at, beside the entries it
/// keeps; a gate that asks for an identity the admission does not state is
/// noted by its test of each entry, by the runtime's judge of the kinds beside
/// its keep of the first entry. The view declares no judge for either.
///
/// Turns red where `chain_ranked_kinds` of `rust_view.rs` answers a kind
/// whose identity the admission does not state, where `ChainNotes::judge`
/// hands a test of a kind the scan notes by rank or declares a struct, or where
/// `tlv_chain_decode_stmt` makes the notes of anything but the scan's count
/// and the first entry it noted of each kind.
#[test]
fn a_gate_on_an_identity_the_admission_knows_reads_the_notes_the_scan_takes_by_rank() {
    let runtime = "::sce_forge_runtime::codec::";
    let code = rust_with_views("push_message", &gated_by("0x2"));
    for said in [
        "let mut _noted_kinds = [None::<usize>; 1];".to_string(),
        "as usize].kept_by_rank::<2>(&[(0x1, 0)]),".to_string(),
        "as usize].by_rank::<2>(&[(0x2, 0)]),".to_string(),
        "::sce_forge_runtime::codec::AdmitsReading::new(PushMessageChains::ADMIT_".to_string(),
        ".placing(PushMessageChains::PLACES_".to_string(),
        ".keeping(&mut _slots_exts).noting(&mut _noted_kinds)".to_string(),
        format!("_notes_exts = {runtime}ChainNotes::scanned(_count, _noted_kinds);"),
        "let _has_exts_2 = _notes_exts.has(0);".to_string(),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    // Both runs are placed: the slots it keeps and the kinds it notes.
    for unsaid in ["struct Noted", "NoteKinds", "Judge<", "NO_PLACES"] {
        assert!(
            !code.contains(unsaid),
            "push_message notes a kind its scan notes by rank (`{unsaid}`):\n{code}"
        );
    }
    // Identity 3 is no identity the admission states: the runtime's judge of
    // the kinds tests each entry for it, beside the keep of the first entry.
    let code = rust_with_views("push_message", &gated_by("0x3"));
    let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
    let asked = format!("impl {runtime}EntryKinds<{entry}> for Asked {{");
    let judges = format!("let mut _judge = {runtime}NoteKinds::<Asked, 1>::new(&mut _notes_exts);");
    let keep = ".keeping(&mut _slots_exts).heading(&mut _first).judging(&mut _judge);";
    assert!(
        code.contains(&asked)
            && code.contains(&judges)
            && code.contains(keep)
            && !code.contains(".noting("),
        "push_message does not note a kind its admission does not state entry by entry:\n{code}"
    );
    assert!(
        !code.contains("struct Noted") && !code.contains("Judge<"),
        "push_message declares a judge of its own:\n{code}"
    );
}

/// docs/adr/0229, D8, amendment of 2026-12-17: a gate on an identity the
/// document states under a build feature is read from the notes the scan takes
/// by rank, in every build, since the admission states the identity in every
/// build and says which of them a build leaves out: the fields the gate decides
/// follow the entries of the frame and not the build.
///
/// Turns red where `chain_ranked_kinds` of `rust_view.rs` tests a featured
/// identity entry by entry, or where `chain_admit_new` of
/// `forge_rust_table.jinja2` states an identity under a `cfg`, so that its rank
/// moves with the build.
#[test]
fn a_gate_on_an_identity_known_under_a_feature_is_noted_by_its_rank_in_every_build() {
    let runtime = "::sce_forge_runtime::codec::";
    let code = rust_with_views(
        "push_message",
        &gated_by("0x2").replace(
            r#"mandatory="false" repeat="refuse"/>"#,
            r#"mandatory="false" repeat="refuse" feature="transport-shm"/>"#,
        ),
    );
    for said in [
        format!("&[(0x1, {runtime}Repeat::Last), (0x2, {runtime}Repeat::Refuse)],"),
        ".lacking(&[#[cfg(not(feature = \"transport-shm\"))] 0x2])".to_string(),
        "as usize].by_rank::<2>(&[(0x2, 0)]),".to_string(),
        ".noting(&mut _noted_kinds)".to_string(),
        format!("_notes_exts = {runtime}ChainNotes::scanned(_count, _noted_kinds);"),
    ] {
        assert!(
            code.contains(&said),
            "push_message does not print `{said}`:\n{code}"
        );
    }
    for unsaid in ["NoteKinds", "#[cfg(feature = \"transport-shm\")]"] {
        assert!(
            !code.contains(unsaid),
            "push_message notes a featured kind by the build (`{unsaid}`):\n{code}"
        );
    }
}
