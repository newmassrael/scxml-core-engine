// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a Swift codec whose chain states which entries it admits
//! holds the chain's rules, each with the reads of the bodies a codec of the
//! document reads, and each admission set the document names as static
//! members of its struct; its read of a participant hands the decode's cursor
//! an admission, and the walk of the chain judges each entry it reads by the
//! runtime's one judge, `cursorAdmit`; its value answers its entries and the
//! entry each kept identity names, and its struct whether a participant's read
//! shows an entry. What each read answers, frame by frame, the Swift
//! conformance harness holds against `tests/forge/conformance/binary_model.py`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Swift file of the fixture `name`, its whitespace read as one space.
fn flat_swift(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Swift, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{name} generates for Swift: {:?}", e.error))
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Each part of `said` is in `code`.
fn assert_says(code: &str, said: &[&str]) {
    for part in said {
        assert!(
            code.contains(part),
            "the file does not say `{part}`:\n{code}"
        );
    }
}

/// docs/adr/0199, D2 to D4: the rules of a chain hold its known identities
/// whole and ascending (0x02 marked mandatory is 0x12), the one known under a
/// feature between the `#if` that its condition is not set and its `#endif`
/// (docs/adr/0072), each the read of its body by the codec the document names,
/// and the range of the carrier, the mark, the reserved value of `enc` and the
/// byte a body starts at.
///
/// Turns red where `rules_item` of `swift_admission.rs` writes another
/// identity, guard, read or range.
#[test]
fn swift_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_swift("codec_admission_push");
    assert_says(
        &code,
        &["public static let chainRulesExtensions: ChainRules = { \
             var known: [KnownIdentity] = [] \
             #if !SCE_FEATURE_GATED_KNOWN_OFF \
             known.append(KnownIdentity(id: 0x12, refuseRepeat: false, body: nil)) \
             #endif \
             known.append(KnownIdentity(id: 0x41, refuseRepeat: false, body: { \
             (cursor: inout SceCursor) throws(CodecError) in \
             _ = try CodecZenohTimestampExt.decode(&cursor) })) \
             known.append(KnownIdentity(id: 0x43, refuseRepeat: true, body: { \
             (cursor: inout SceCursor) throws(CodecError) in \
             _ = try CodecAdmissionSourceInfo.decode(&cursor) })) \
             return ChainRules( site: ChainSite(\"codec_admission_push\", \"extensions\"), \
             known: known, idShift: 0, idMask: 0x7f, mandatoryMask: 0x10, \
             reservedMask: 0x60, reservedBits: 0x60, bodyAt: 1) }()"],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// prints what it printed.
///
/// Turns red where `rules_item` of `swift_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn swift_says_of_a_chain_that_it_refuses_its_reserved_value() {
    assert_says(
        &flat_swift("codec_admission_request"),
        &["reservedBits: 0x60, bodyAt: 1, refuseReserved: true) }()"],
    );
    let push = flat_swift("codec_admission_push");
    assert!(
        !push.contains("refuseReserved"),
        "a chain that says nothing prints a refusal:\n{push}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a static member of the struct, its rules as the document states
/// them, and a set that reads a body by a codec of its own names it by the
/// chain's site and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `swift_admission.rs` writes another rule or
/// another body.
#[test]
fn swift_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_swift("codec_admission_push");
    assert_says(
        &code,
        &[
            "public static let admissionLenient = AdmissionSet( \
             refuseUnknownMandatory: false, reserved: .read, refuseUnreadBody: false, \
             bodies: [])",
            "public static let admissionStrict = AdmissionSet( \
             refuseUnknownMandatory: true, reserved: .refuse, refuseUnreadBody: true, \
             bodies: [])",
            "public static let admissionAudit = AdmissionSet( \
             refuseUnknownMandatory: true, reserved: .read, refuseUnreadBody: true, \
             bodies: [ SetBody( site: ChainSite(\"codec_admission_push\", \"extensions\"), \
             id: 0x43, codec: \"codec_admission_source_info_zid\", \
             read: { (cursor: inout SceCursor) throws(CodecError) in \
             _ = try CodecAdmissionSourceInfoZid.decode(&cursor) }), ])",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the
/// admission of the set it is handed, puts back the one it held and answers
/// the entry it refused, whether the decode threw or not; the walk notes where
/// each entry starts and judges it, by the entry's carrier, once it is read,
/// which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `items` of `swift_admission.rs` leaves the cursor unset,
/// or the Swift arm of `ChainAdmit::judge_lines` or the chain's walk of the
/// Swift codec template leaves out the judge.
#[test]
fn swift_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_swift("codec_admission_push");
    assert_says(
        &code,
        &[
            "public static func decodeAdmitting(_ cursor: inout SceCursor, \
             admissionSet: AdmissionSet?, refusedEntry: inout RefusedEntry?) \
             throws(CodecError) -> CodecAdmissionPush {",
            "let _admission = Admission(admissionSet) let _held = cursor.admission \
             cursor.admission = _admission defer { cursor.admission = _held \
             refusedEntry = _admission.refused } return try decode(&cursor)",
            "var _walk = ChainWalk() var extensions_items",
            "let _from = reader.position let entry = try CodecZenohExtEntry.decode(&reader) \
             try cursorAdmit(reader, Self.chainRulesExtensions, chainIdentifier(entry.header), \
             from: _from, &_walk)",
        ],
    );
}

/// docs/adr/0180, D6: the value answers the entries of the chain and the last
/// entry of each kept identity, none where this build does not know it, and
/// its struct whether a participant's read shows one.
///
/// Turns red where `chain_items` of `swift_admission.rs` keeps another
/// identity or reads the entries off another element.
#[test]
fn swift_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_swift("codec_admission_push");
    assert_says(
        &code,
        &[
            "public func chainEntriesExtensions() -> [CodecZenohExtEntry] { Array(extensions) }",
            "public static func chainShowsExtensions(_ entry: CodecZenohExtEntry) -> Bool { \
             chainKnows(chainRulesExtensions, chainIdentity(chainRulesExtensions, \
             chainIdentifier(entry.header))) }",
            "public func keptTimestamp() -> CodecZenohExtEntry? { \
             guard chainKnows(Self.chainRulesExtensions, 0x41) else { return nil } \
             return chainEntriesExtensions().last(where: { chainIdentity(Self.chainRulesExtensions, \
             chainIdentifier($0.header)) == 0x41 }) }",
            "guard chainKnows(Self.chainRulesExtensions, 0x12) else { return nil }",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on Swift too, its walk judging each entry and
/// handing the next the flag.
///
/// Turns red where `prints_chain_admission` leaves Swift out, or the Swift
/// walk of a chain that binds an entry's flag leaves out the judge.
#[test]
fn swift_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_swift("codec_admission_query");
    assert_says(
        &code,
        &[
            "public static func decodeAdmitting(",
            "try cursorAdmit(reader, Self.chainRulesExts, chainIdentifier(entry.header),",
            "public func chainEntriesExts() -> [CodecZenohValueEntry]",
            "public func keptShm() -> CodecZenohValueEntry?",
            "public func keptValue() -> CodecZenohValueEntry?",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's reader, so the message's walk judges its
/// chain by the set the request's reader names; a body a length bounds is read
/// through a part of the cursor that carries the same.
///
/// Turns red where the Swift embed of a body a length bounds reads it through
/// a cursor of its own that holds no admission.
#[test]
fn swift_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_swift("codec_admission_request");
    assert_says(
        &code,
        &[
            "public static func decodeAdmitting(",
            "try CodecAdmissionPush.decode(&reader)",
        ],
    );
    let bounded = flat_swift("codec_zenoh_source_info_ext");
    assert_says(&bounded, &["= reader.part(Array(try reader.peekSlice("]);
}

/// A chain whose memberships gate a field of its codec, `admission` the
/// attributes by which it states which entries it admits, or none.
fn chain_held_by_a_group(admission: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_chain_admit_held">
  <sce:import src="codec_chain_admit_entry.scxml" kind="codec" as="codec_chain_admit_entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="codec_chain_admit_entry" sce:byte="1"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"{admission}/>
    <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="extensions.has(0x1)"/>
  </datamodel>
</scxml>"#
    )
}

/// The Swift file of `source`, its whitespace read as one space.
fn flat_swift_of(source: &str) -> String {
    sce_build::compile_forge_with_imports(
        source,
        DocumentLabel::symmetric("codec_chain_admit_held"),
        Language::Swift,
        &resources(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the held chain generates for Swift: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}

/// docs/adr/0229: a codec the Swift printer prints from its plan holds a
/// chain whose memberships gate its fields in the arms of a group, each in a
/// type of the kinds it says (docs/adr/0065 §6 R6b), and answers no entries of
/// it in the frame's order; the same codec whose chain states which entries it
/// admits keeps the template, whose value holds the chain's entries as the
/// frame does, and answers them off that array.
///
/// Turns red where `group_unlowered` of `swift_codec/source.rs` prints such
/// a chain from its plan.
#[test]
fn swift_keeps_the_template_for_an_admitting_chain_a_group_holds() {
    let printed = flat_swift_of(&chain_held_by_a_group(""));
    assert_says(&printed, &["public protocol CodecChainAdmitHeldSource"]);
    let admitting = flat_swift_of(&chain_held_by_a_group(
        " unknown-mandatory=\"refuse\" mandatory-flag=\"header.M\"",
    ));
    assert!(
        !admitting.contains("public protocol CodecChainAdmitHeldSource"),
        "an admitting chain a group holds is printed from its plan:\n{admitting}"
    );
    assert_says(
        &admitting,
        &[
            "public static func decodeAdmitting(",
            "public func chainEntriesExtensions() -> [CodecChainAdmitEntry] { Array(extensions) }",
        ],
    );
}
