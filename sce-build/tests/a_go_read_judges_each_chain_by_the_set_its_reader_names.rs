// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a Go codec whose chain states which entries it admits holds
//! the chain's rules, the reads of the bodies a codec of the document reads and
//! each admission set the document names as values of its package, each
//! answered by a function; its read of a participant hands the decode's cursor
//! an admission, and the walk of the chain judges each entry it reads by the
//! runtime's one judge, `codec.CursorAdmit`; its value answers its entries,
//! whether a participant's read shows one, and the entry each kept identity
//! names. What each read answers, frame by frame, the Go conformance harness
//! holds against `tests/forge/conformance/binary_model.py`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Go package of the fixture `name`, its whitespace read as one space.
fn flat_go(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    sce_build::compile_forge_file(&path, Language::Go, &[], &options)
        .unwrap_or_else(|e| panic!("{name} generates for Go: {:?}", e.error))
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
            "the package does not say `{part}`:\n{code}"
        );
    }
}

/// docs/adr/0199, D2 to D4: the rules of a chain hold its known identities
/// whole and ascending (0x02 marked mandatory is 0x12), the one known under a
/// feature among them, as a Go build keeps it (docs/adr/0072), each the read
/// of its body by the codec the document names, and the range of the carrier,
/// the mark, the reserved value of `enc` and the byte a body starts at.
///
/// Turns red where `rules_item` of `go_admission.rs` writes another
/// identity, read or range.
#[test]
fn go_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_go("codec_admission_push");
    assert_says(
        &code,
        &[
            "var chainRulesExtensions = codec.ChainRules{ \
             Site: codec.ChainSite{Codec: \"codec_admission_push\", Field: \"extensions\"}, \
             Known: []codec.KnownIdentity{ \
             {ID: 0x12, RefuseRepeat: false, Body: nil}, \
             {ID: 0x41, RefuseRepeat: false, Body: chainBodyExtensions41}, \
             {ID: 0x43, RefuseRepeat: true, Body: chainBodyExtensions43}, }, \
             IDShift: 0, IDMask: 0x7f, MandatoryMask: 0x10, ReservedMask: 0x60, \
             ReservedBits: 0x60, BodyAt: 1, }",
            "func ChainRulesExtensions() *codec.ChainRules { return &chainRulesExtensions }",
            "func chainBodyExtensions41(cursor *codec.SceCursor) error { \
             _, err := codec_zenoh_timestamp_ext.DecodeCodecZenohTimestampExt(cursor) return err }",
        ],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// prints what it printed.
///
/// Turns red where `rules_item` of `go_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn go_says_of_a_chain_that_it_refuses_its_reserved_value() {
    assert_says(
        &flat_go("codec_admission_request"),
        &["ReservedBits: 0x60, RefuseReserved: true, BodyAt: 1, }"],
    );
    let push = flat_go("codec_admission_push");
    assert!(
        !push.contains("RefuseReserved"),
        "a chain that says nothing prints a refusal:\n{push}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a value of the package, its rules as the document states them, and
/// a set that reads a body by a codec of its own names it by the chain's site
/// and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `go_admission.rs` writes another rule or
/// another body.
#[test]
fn go_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_go("codec_admission_push");
    assert_says(
        &code,
        &[
            "var admissionLenient = codec.AdmissionSet{ RefuseUnknownMandatory: false, \
             Reserved: codec.ReservedRead, RefuseUnreadBody: false, Bodies: nil, }",
            "var admissionStrict = codec.AdmissionSet{ RefuseUnknownMandatory: true, \
             Reserved: codec.ReservedRefuse, RefuseUnreadBody: true, Bodies: nil, }",
            "var admissionAudit = codec.AdmissionSet{ RefuseUnknownMandatory: true, \
             Reserved: codec.ReservedRead, RefuseUnreadBody: true, Bodies: []codec.SetBody{ \
             {Site: codec.ChainSite{Codec: \"codec_admission_push\", Field: \"extensions\"}, \
             ID: 0x43, Codec: \"codec_admission_source_info_zid\", \
             Read: chainBodyExtensions43ByAudit}, }, }",
            "func AdmissionAudit() *codec.AdmissionSet { return &admissionAudit }",
            "func chainBodyExtensions43ByAudit(cursor *codec.SceCursor) error { \
             _, err := codec_admission_source_info_zid.DecodeCodecAdmissionSourceInfoZid(cursor) \
             return err }",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the
/// admission of the set it is handed and puts back the one it held; the walk
/// notes where each entry starts and judges it, by the entry's carrier, once it
/// is read, which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `items` of `go_admission.rs` leaves the cursor unset, or
/// the Go arm of `ChainAdmit::judge_lines` or of
/// `tlv_chain_streaming_decode_stmt` leaves out the judge.
#[test]
fn go_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_go("codec_admission_push");
    assert_says(
        &code,
        &[
            "func DecodeCodecAdmissionPushAdmitting(cursor *codec.SceCursor, \
             admissionSet *codec.AdmissionSet, refusedEntry *codec.RefusedEntry) \
             (*CodecAdmissionPush, error) {",
            "_admission := codec.NewAdmission(admissionSet) _held := cursor.Admission() \
             cursor.SetAdmission(_admission) _value, _err := DecodeCodecAdmissionPush(cursor) \
             cursor.SetAdmission(_held)",
            "var _seen uint64 _place := 0",
            "_from := cursor.Position()",
            "if err := codec.CursorAdmit(cursor, ChainRulesExtensions(), uint64(_elem.Header()), \
             _from, _place, &_seen); err != nil { return nil, err } _place++",
        ],
    );
}

/// docs/adr/0180, D6: the value answers the entries of the chain, whether a
/// participant's read shows one, and the last entry of each kept identity. A
/// value printed from its plan (docs/adr/0081 step 4) holds the chain as a
/// list of its entries' sources, each the entry its decode read.
///
/// Turns red where `chain_items` of `go_admission.rs` keeps another identity
/// or collects the entries of another element.
#[test]
fn go_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_go("codec_admission_push");
    assert_says(
        &code,
        &[
            "func (s *CodecAdmissionPush) ChainEntriesExtensions() \
             []codec_zenoh_ext_entry.CodecZenohExtEntrySource { _chain := s.Extensions()",
            "for _entry := range _chain.All() { _entries = append(_entries, _entry) }",
            "func ChainShowsExtensions(entry codec_zenoh_ext_entry.CodecZenohExtEntrySource) bool { \
             _rules := ChainRulesExtensions() return codec.ChainKnows(_rules, \
             codec.ChainIdentity(_rules, uint64(entry.Header()))) }",
            "func (s *CodecAdmissionPush) KeptTimestamp() codec_zenoh_ext_entry.CodecZenohExtEntrySource {",
            "if codec.ChainIdentity(ChainRulesExtensions(), uint64(_entry.Header())) == 0x41 { \
             _kept = _entry }",
            "== 0x12 { _kept = _entry }",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on Go too, its walk judging each entry and handing
/// the next the flag; a value of the template holds the chain as a slice of
/// its entries, whose places it answers.
///
/// Turns red where `prints_chain_admission` leaves Go out, or the Go walk of
/// a chain that binds an entry's flag leaves out the judge.
#[test]
fn go_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_go("codec_admission_query");
    assert_says(
        &code,
        &[
            "func DecodeCodecAdmissionQueryAdmitting(",
            "codec.CursorAdmit(cursor, ChainRulesExts(), uint64(_elem.Header()),",
            "func (s *CodecAdmissionQuery) ChainEntriesExts() \
             []*codec_zenoh_value_entry.CodecZenohValueEntry { _chain := s.Exts",
            "_entries[_i] = &_chain[_i]",
            "KeptShm()",
            "KeptValue()",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's cursor, so the message's walk judges its
/// chain by the set the request's reader names; a body a length bounds is read
/// through a part of the cursor that carries the same.
///
/// Turns red where the Go embed of a body reads it through a cursor of its own
/// that holds no admission.
#[test]
fn go_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_go("codec_admission_request");
    assert_says(
        &code,
        &[
            "func DecodeCodecAdmissionRequestAdmitting(",
            "codec_admission_push.DecodeCodecAdmissionPush(cursor",
        ],
    );
    let bounded = flat_go("codec_zenoh_source_info_ext");
    assert_says(&bounded, &["_inner := cursor.Part(_raw)"]);
}
