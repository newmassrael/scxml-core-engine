// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a C11 codec whose chain states which entries it admits
//! prints the chain's rules, the reads of the bodies a codec of the document
//! reads and each admission set the document names, each a function of its
//! header; its read of a participant hands the decode's cursor an admission,
//! and the walk of the chain judges each entry it reads by the runtime's one
//! judge, `sce_forge_cursor_admit`; its value answers how many entries it
//! holds and the one at a place, whether a participant's read shows one, and
//! the entry each kept identity's member names. What each read answers, frame by frame, the C11 conformance harness
//! holds against `tests/forge/conformance/binary_model.py`.

use crate::common;

use std::path::{Path, PathBuf};

use common::chain_site::number as site_number;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The C11 header of the fixture `name`, its whitespace read as one space.
fn flat_c11(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::C11, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{name} generates for C11: {:?}", e.error))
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
            "the header does not say `{part}`:\n{code}"
        );
    }
}

/// docs/adr/0199, D2 to D4: the rules of a chain hold its known identities
/// whole and ascending (0x02 marked mandatory is 0x12), the one known under a
/// feature between the `#if` of its macro and its `#endif`, each the read of
/// its body by the codec the document names, and the range of the carrier, the
/// mark, the reserved value of `enc` and the byte a body starts at.
///
/// Turns red where `rules_item` of `c11_admission.rs` writes another
/// identity, read or range, or `under_feature` leaves out the guard.
#[test]
fn c11_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_c11("codec_admission_push");
    assert_says(
        &code,
        &[
            "static inline const sce_forge_chain_rules_t *codec_admission_push_extensions_rules(void) {",
            "#if SCE_FEATURE_GATED_KNOWN {0x12u, false, NULL}, #endif",
            "{0x41u, false, codec_admission_push_extensions_body_41},",
            "{0x43u, true, codec_admission_push_extensions_body_43},",
            "{UINT64_MAX, false, NULL},",
            "{ CODEC_ADMISSION_PUSH_EXTENSIONS_SITE, 0u, false, known, (sizeof known / sizeof known[0]) - 1u, \
             0x7fu, 0x10u, 0x60u, 0x60u, 1u, };",
            "static inline sce_forge_codec_status_t codec_admission_push_extensions_body_41(sce_forge_cursor_t *cursor) { \
             codec_zenoh_timestamp_ext_t _body; return codec_zenoh_timestamp_ext_decode(cursor, &_body); }",
            "#ifndef SCE_FEATURE_GATED_KNOWN #define SCE_FEATURE_GATED_KNOWN 1 #endif",
        ],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// that its set may read it.
///
/// Turns red where `rules_item` of `c11_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn c11_says_of_a_chain_that_it_refuses_its_reserved_value() {
    for (codec, site, refuses) in [
        (
            "codec_admission_push",
            "CODEC_ADMISSION_PUSH_EXTENSIONS_SITE",
            false,
        ),
        (
            "codec_admission_request",
            "CODEC_ADMISSION_REQUEST_EXTENSIONS_SITE",
            true,
        ),
    ] {
        assert_says(
            &flat_c11(codec),
            &[&format!("{{ {site}, 0u, {refuses}, known,")],
        );
    }
}

/// docs/adr/0225, D7, sixteenth amendment: the site of the chain is a constant
/// of the header, the first 32 bits of the SHA-256 of its two names, which a
/// `switch` takes as a label, and one function of the header answers the names;
/// no rule holds a text of them. A codec none of whose chains states its
/// admission has neither.
///
/// Turns red where `site_item` of `c11_admission.rs` writes another number or
/// `site_name_item` leaves a chain out.
#[test]
fn c11_names_the_site_of_its_chain_by_a_number_and_answers_its_names_once() {
    let code = flat_c11("codec_admission_push");
    let site = format!(
        "#define CODEC_ADMISSION_PUSH_EXTENSIONS_SITE ((sce_forge_chain_site_t){:#010x}u)",
        site_number("codec_admission_push", "extensions")
    );
    assert_says(
        &code,
        &[
            &site,
            "static inline bool codec_admission_push_chain_site_name(sce_forge_chain_site_t site, \
             sce_forge_chain_site_name_t *name) { if (site == CODEC_ADMISSION_PUSH_EXTENSIONS_SITE) { \
             name->codec = \"codec_admission_push\"; name->field = \"extensions\"; return true; } return false; }",
        ],
    );
    assert!(
        !code.contains("{\"codec_admission_push\", \"extensions\"}"),
        "a rule or a set holds the names of its chain's site:\n{code}"
    );
    let states_none = flat_c11("codec_tlv_chain_basic");
    assert!(
        !states_none.contains("_SITE") && !states_none.contains("_chain_site_name("),
        "a chain that states no admission has a site no read answers:\n{states_none}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a function of the header, its rules as the document states them,
/// and a set that reads a body by a codec of its own names it by the chain's
/// site and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `c11_admission.rs` writes another rule or
/// another body.
#[test]
fn c11_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_c11("codec_admission_push");
    assert_says(
        &code,
        &[
            "static inline const sce_forge_admission_set_t *codec_admission_push_admission_lenient(void) { \
             static const sce_forge_admission_set_t set = {false, SCE_FORGE_RESERVED_READ, false, NULL, 0u}; return &set; }",
            "static inline const sce_forge_admission_set_t *codec_admission_push_admission_strict(void) { \
             static const sce_forge_admission_set_t set = {true, SCE_FORGE_RESERVED_REFUSE, true, NULL, 0u}; return &set; }",
            "{CODEC_ADMISSION_PUSH_EXTENSIONS_SITE, 0x43u, \"codec_admission_source_info_zid\", \
             codec_admission_push_extensions_body_43_by_audit},",
            "static const sce_forge_admission_set_t set = {true, SCE_FORGE_RESERVED_READ, true, bodies, sizeof bodies / sizeof bodies[0]};",
            "static inline sce_forge_codec_status_t codec_admission_push_extensions_body_43_by_audit(sce_forge_cursor_t *cursor) { \
             codec_admission_source_info_zid_t _body; return codec_admission_source_info_zid_decode(cursor, &_body); }",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the
/// admission of the set it is handed and puts back the one it held; the walk
/// notes where each entry starts and judges it, by the entry's carrier, once it
/// is read, which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `entry_points` of `c11_admission.rs` leaves the cursor
/// unset, or the C11 arm of `ChainAdmit::judge_lines` or of
/// `tlv_chain_streaming_decode_stmt` leaves out the judge.
#[test]
fn c11_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_c11("codec_admission_push");
    assert_says(
        &code,
        &[
            "static inline sce_forge_codec_status_t codec_admission_push_decode_admitting(sce_forge_cursor_t *cursor, \
             codec_admission_push_t *out, const sce_forge_admission_set_t *set, sce_forge_refused_entry_t *refused) {",
            "sce_forge_admission_t _admission = sce_forge_admission_init(set);",
            "cursor->admission = &_admission; const sce_forge_codec_status_t _st = codec_admission_push_decode(cursor, out); \
             cursor->admission = _held;",
            "uint64_t _seen = 0u; size_t _place = 0u;",
            "const size_t _from = cursor->pos;",
            "const sce_forge_codec_status_t _admit = sce_forge_cursor_admit(cursor, codec_admission_push_extensions_rules(), \
             (uint64_t)(out->extensions[_just].header), _from, _place++, &_seen); \
             if (_admit != SCE_FORGE_CODEC_OK) return _admit;",
        ],
    );
}

/// docs/adr/0180, D6 and docs/adr/0199, D3: the value answers how many entries
/// of the chain it holds and the one at a place, whether a participant's read
/// shows one, and the last entry of each kept identity, none where the build
/// does not know it.
///
/// Turns red where `chain_entry_points` of `c11_admission.rs` keeps another
/// identity or leaves out the feature's guard.
#[test]
fn c11_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_c11("codec_admission_push");
    assert_says(
        &code,
        &[
            "typedef codec_zenoh_ext_entry_t codec_admission_push_extensions_entry_t;",
            "static inline size_t codec_admission_push_extensions_entry_count(\
             const codec_admission_push_t *self) { return self->extensions_len; }",
            "static inline const codec_admission_push_extensions_entry_t *codec_admission_push_extensions_entry_at(\
             const codec_admission_push_t *self, size_t at) { \
             return at < self->extensions_len ? &self->extensions[at] : NULL; }",
            "static inline bool codec_admission_push_extensions_shows(const codec_admission_push_extensions_entry_t *entry) {",
            "static inline const codec_admission_push_extensions_entry_t *codec_admission_push_kept_timestamp(\
             const codec_admission_push_t *self) {",
            "for (size_t at = codec_admission_push_extensions_entry_count(self); at > 0u; --at) {",
            "== 0x41u) { return entry; } } return NULL; }",
            "codec_admission_push_kept_shm(const codec_admission_push_t *self) { #if SCE_FEATURE_GATED_KNOWN",
            "== 0x12u) { return entry; } } return NULL; #else (void)self; return NULL; #endif }",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on C11 too, its walk judging each entry and handing
/// the next the flag.
///
/// Turns red where `prints_chain_admission` leaves C11 out, or the C11 walk
/// of a chain that binds an entry's flag leaves out the judge.
#[test]
fn c11_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_c11("codec_admission_query");
    assert_says(
        &code,
        &[
            "codec_admission_query_decode_admitting(",
            "sce_forge_cursor_admit(cursor, codec_admission_query_exts_rules(), (uint64_t)(out->exts[_just].header),",
            "codec_admission_query_kept_shm(",
            "codec_admission_query_kept_value(",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's cursor, so the message's walk judges its
/// chain by the set the request's reader names.
///
/// Turns red where the C11 embed of a body reads it through a cursor of its
/// own that holds no admission.
#[test]
fn c11_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_c11("codec_admission_request");
    assert_says(
        &code,
        &[
            "codec_admission_request_decode_admitting(",
            "codec_admission_push_decode(cursor, &out->push)",
        ],
    );
}
