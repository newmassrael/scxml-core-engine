// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a Kotlin codec whose chain states which entries it admits
//! holds the chain's rules, each with the reads of the bodies a codec of the
//! document reads, and each admission set the document names as values of its
//! companion; its read of a participant hands the decode's cursor an admission,
//! and the walk of the chain judges each entry it reads by the runtime's one
//! judge, `cursorAdmit`; its value answers its entries and the entry each kept
//! identity names, and its companion whether a participant's read shows an
//! entry. What each read answers, frame by frame, the Kotlin conformance
//! harness holds against `tests/forge/conformance/binary_model.py`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Kotlin file of the fixture `name`, its whitespace read as one space.
fn flat_kotlin(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(
        &path,
        Language::Kotlin,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Kotlin: {:?}", e.error))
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
/// feature among them, as a Kotlin build keeps it (docs/adr/0072), each the
/// read of its body by the codec the document names, and the range of the
/// carrier, the mark, the reserved value of `enc` and the byte a body starts
/// at.
///
/// Turns red where `rules_item` of `kotlin_admission.rs` writes another
/// identity, read or range.
#[test]
fn kotlin_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_kotlin("codec_admission_push");
    assert_says(
        &code,
        &[
            "val chainRulesExtensions: com.sce.forge.runtime.ChainRules = \
             com.sce.forge.runtime.ChainRules( \
             site = com.sce.forge.runtime.ChainSite(\"codec_admission_push\", \"extensions\"), \
             known = listOf( \
             com.sce.forge.runtime.KnownIdentity(0x12uL, false, null), \
             com.sce.forge.runtime.KnownIdentity(0x41uL, false, com.sce.forge.runtime.BodyRead { \
             cursor -> CodecZenohTimestampExt.decode(cursor).errorOrNull() }), \
             com.sce.forge.runtime.KnownIdentity(0x43uL, true, com.sce.forge.runtime.BodyRead { \
             cursor -> CodecAdmissionSourceInfo.decode(cursor).errorOrNull() }), ), \
             idShift = 0, idMask = 0x7fuL, mandatoryMask = 0x10uL, reservedMask = 0x60uL, \
             reservedBits = 0x60uL, bodyAt = 1, )",
        ],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// prints what it printed.
///
/// Turns red where `rules_item` of `kotlin_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn kotlin_says_of_a_chain_that_it_refuses_its_reserved_value() {
    assert_says(
        &flat_kotlin("codec_admission_request"),
        &["reservedBits = 0x60uL, bodyAt = 1, refuseReserved = true, )"],
    );
    let push = flat_kotlin("codec_admission_push");
    assert!(
        !push.contains("refuseReserved"),
        "a chain that says nothing prints a refusal:\n{push}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a value of the companion, its rules as the document states them,
/// and a set that reads a body by a codec of its own names it by the chain's
/// site and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `kotlin_admission.rs` writes another rule or
/// another body.
#[test]
fn kotlin_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_kotlin("codec_admission_push");
    assert_says(
        &code,
        &[
            "val admissionLenient: com.sce.forge.runtime.AdmissionSet = \
             com.sce.forge.runtime.AdmissionSet( refuseUnknownMandatory = false, \
             reserved = com.sce.forge.runtime.ReservedRule.Read, refuseUnreadBody = false, bodies = emptyList(), )",
            "val admissionStrict: com.sce.forge.runtime.AdmissionSet = \
             com.sce.forge.runtime.AdmissionSet( refuseUnknownMandatory = true, \
             reserved = com.sce.forge.runtime.ReservedRule.Refuse, refuseUnreadBody = true, bodies = emptyList(), )",
            "val admissionAudit: com.sce.forge.runtime.AdmissionSet = \
             com.sce.forge.runtime.AdmissionSet( refuseUnknownMandatory = true, \
             reserved = com.sce.forge.runtime.ReservedRule.Read, refuseUnreadBody = true, bodies = listOf( \
             com.sce.forge.runtime.SetBody(com.sce.forge.runtime.ChainSite(\"codec_admission_push\", \
             \"extensions\"), 0x43uL, \"codec_admission_source_info_zid\", \
             com.sce.forge.runtime.BodyRead { cursor -> \
             CodecAdmissionSourceInfoZid.decode(cursor).errorOrNull() }), ), )",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the
/// admission of the set it is handed and puts back the one it held; the walk
/// notes where each entry starts and judges it, by the entry's carrier, once it
/// is read, which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `items` of `kotlin_admission.rs` leaves the cursor unset,
/// or the Kotlin arm of `ChainAdmit::judge_lines` or of
/// `tlv_chain_streaming_decode_stmt` leaves out the judge.
#[test]
fn kotlin_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_kotlin("codec_admission_push");
    assert_says(
        &code,
        &[
            "fun decodeAdmitting(cursor: SceCursor, admissionSet: \
             com.sce.forge.runtime.AdmissionSet?): \
             com.sce.forge.runtime.Admitted<CodecAdmissionPush> {",
            "val _admission = com.sce.forge.runtime.Admission(admissionSet) \
             val _held = cursor.admission cursor.admission = _admission \
             val _decoded = decode(cursor) cursor.admission = _held \
             return com.sce.forge.runtime.Admitted(_decoded, _admission.refused)",
            "val _walk = com.sce.forge.runtime.ChainWalk()",
            "val _from = cursor.position()",
            "com.sce.forge.runtime.cursorAdmit(cursor, chainRulesExtensions, \
             _entry.header.toULong(), _from, _walk)?.let { _refusal -> return Decoded.Refused(_refusal) }",
        ],
    );
}

/// docs/adr/0180, D6: the value answers the entries of the chain and the last
/// entry of each kept identity, and its companion whether a participant's read
/// shows one.
///
/// Turns red where `chain_items` of `kotlin_admission.rs` keeps another
/// identity or reads the entries off another element.
#[test]
fn kotlin_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_kotlin("codec_admission_push");
    assert_says(
        &code,
        &[
            "fun chainEntriesExtensions(): List<CodecZenohExtEntry",
            "fun chainShowsExtensions(entry: CodecZenohExtEntry",
            "com.sce.forge.runtime.chainKnows(chainRulesExtensions, \
             com.sce.forge.runtime.chainIdentity(chainRulesExtensions, entry.header.toULong()))",
            "fun keptTimestamp(): CodecZenohExtEntry",
            "chainEntriesExtensions().lastOrNull { com.sce.forge.runtime.chainIdentity(\
             chainRulesExtensions, it.header.toULong()) == 0x41uL }",
            "== 0x12uL }",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on Kotlin too, its walk judging each entry and
/// handing the next the flag.
///
/// Turns red where `prints_chain_admission` leaves Kotlin out, or the Kotlin
/// walk of a chain that binds an entry's flag leaves out the judge.
#[test]
fn kotlin_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_kotlin("codec_admission_query");
    assert_says(
        &code,
        &[
            "fun decodeAdmitting(",
            "com.sce.forge.runtime.cursorAdmit(cursor, chainRulesExts, _entry.header.toULong(),",
            "fun chainEntriesExts(): List<CodecZenohValueEntry",
            "fun keptShm(): CodecZenohValueEntry",
            "fun keptValue(): CodecZenohValueEntry",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's cursor, so the message's walk judges its
/// chain by the set the request's reader names; a body a length bounds is read
/// through a part of the cursor that carries the same.
///
/// Turns red where the Kotlin embed of a body reads it through a cursor of its
/// own that holds no admission.
#[test]
fn kotlin_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_kotlin("codec_admission_request");
    assert_says(
        &code,
        &["fun decodeAdmitting(", "CodecAdmissionPush.decode(cursor"],
    );
    let bounded = flat_kotlin("codec_zenoh_source_info_ext");
    assert_says(&bounded, &["val _inner = cursor.part(_raw)"]);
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

/// The Kotlin file of `source`, its whitespace read as one space.
fn flat_kotlin_of(source: &str) -> String {
    sce_build::compile_forge_with_imports(
        source,
        DocumentLabel::symmetric("codec_chain_admit_held"),
        Language::Kotlin,
        &resources(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the held chain generates for Kotlin: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
}

/// docs/adr/0229: a codec the Kotlin backend prints from its plan holds a
/// chain whose memberships gate its fields in the classes of the kinds each arm
/// of the group says (docs/adr/0065 §6 R6b), and answers no entries of it in
/// the frame's order; the same codec whose chain states which entries it
/// admits keeps the template, whose value holds the chain's entries as the
/// frame does, and answers them off that list.
///
/// Turns red where `positional_forms` of `kotlin_source.rs` prints such a
/// chain from its plan.
#[test]
fn kotlin_keeps_the_template_for_an_admitting_chain_a_group_holds() {
    let printed = flat_kotlin_of(&chain_held_by_a_group(""));
    assert_says(&printed, &["interface CodecChainAdmitHeldSource"]);
    let admitting = flat_kotlin_of(&chain_held_by_a_group(
        " unknown-mandatory=\"refuse\" mandatory-flag=\"header.M\"",
    ));
    assert!(
        !admitting.contains("interface CodecChainAdmitHeldSource"),
        "an admitting chain a group holds is printed from its plan:\n{admitting}"
    );
    assert_says(
        &admitting,
        &[
            "fun decodeAdmitting(",
            "fun chainEntriesExtensions(): List<CodecChainAdmitEntry> = this.extensions",
        ],
    );
}
