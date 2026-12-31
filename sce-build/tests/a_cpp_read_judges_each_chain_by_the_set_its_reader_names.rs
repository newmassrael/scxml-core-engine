// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a C++ codec whose chain states which entries it admits
//! holds the chain's rules, the reads of the bodies a codec of the document
//! reads and each admission set the document names as static members of its
//! struct; its read of a participant hands the decode's cursor an admission,
//! and the walk of the chain judges each entry it reads by the runtime's one
//! judge, `::SCE::Forge::cursor_admit`; its value answers its entries, whether
//! a participant's read shows one, and the entry each kept identity names. What
//! each read answers, frame by frame, the C++ conformance harness holds against
//! `tests/forge/conformance/binary_model.py`.

use crate::common;

use std::path::{Path, PathBuf};

use common::chain_site::number as site_number;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The C++ header of the fixture `name`, its whitespace read as one space.
fn flat_cpp(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Cpp, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{name} generates for C++: {:?}", e.error))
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

/// The entry codec of the push message's chain, as the C++ header names it.
const EXT_ENTRY: &str = "::SCE::Generated::CodecZenohExtEntry::CodecZenohExtEntry";

/// docs/adr/0199, D2 to D4: the rules of a chain hold its known identities
/// whole and ascending (0x02 marked mandatory is 0x12), the one known under a
/// feature between the `#if` of its macro and its `#endif`, each the read of
/// its body by the codec the document names, and the range of the carrier, the
/// mark, the reserved value of `enc` and the byte a body starts at.
///
/// Turns red where `rules_item` of `cpp_admission.rs` writes another
/// identity, read or range, or `under_feature` leaves out the guard.
#[test]
fn cpp_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_cpp("codec_admission_push");
    assert_says(
        &code,
        &[
            "static const ::SCE::Forge::ChainRules& chain_rules_extensions() noexcept {",
            "#if SCE_FEATURE_GATED_KNOWN {0x12u, false, nullptr}, #endif",
            "{0x41u, false, chain_body_extensions_41},",
            "{0x43u, true, chain_body_extensions_43},",
            "{UINT64_MAX, false, nullptr},",
            "{ chain_site_of_extensions, 0u, false, known, (sizeof known / sizeof known[0]) - 1u, \
             0x7fu, 0x10u, 0x60u, 0x60u, 1u, };",
            "static std::optional<::SCE::Forge::CodecError> chain_body_extensions_41(::SCE::Forge::SceCursor& cursor) { \
             const auto _body = ::SCE::Generated::CodecZenohTimestampExt::CodecZenohTimestampExt::decode(cursor); \
             if (!_body.has_value()) return _body.error(); return std::nullopt; }",
            "#ifndef SCE_FEATURE_GATED_KNOWN #define SCE_FEATURE_GATED_KNOWN 1 #endif",
        ],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// that its set may read it.
///
/// Turns red where `rules_item` of `cpp_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn cpp_says_of_a_chain_that_it_refuses_its_reserved_value() {
    for (codec, refuses) in [
        ("codec_admission_push", false),
        ("codec_admission_request", true),
    ] {
        assert_says(
            &flat_cpp(codec),
            &[&format!(
                "{{ chain_site_of_extensions, 0u, {refuses}, known,"
            )],
        );
    }
}

/// docs/adr/0225, D7, sixteenth amendment: the site of the chain is a constant
/// of the struct, the first 32 bits of the SHA-256 of its two names, and one
/// static member answers the names; no rule holds a text of them. A codec none
/// of whose chains states its admission has neither.
///
/// Turns red where `site_item` of `cpp_admission.rs` writes another number or
/// `site_name_item` leaves a chain out.
#[test]
fn cpp_names_the_site_of_its_chain_by_a_number_and_answers_its_names_once() {
    let code = flat_cpp("codec_admission_push");
    let site = format!(
        "static constexpr ::SCE::Forge::ChainSite chain_site_of_extensions{{{:#010x}u}};",
        site_number("codec_admission_push", "extensions")
    );
    assert_says(
        &code,
        &[
            &site,
            "[[nodiscard]] static std::optional<::SCE::Forge::ChainSiteName> chain_site_name( \
             ::SCE::Forge::ChainSite site) noexcept { if (site == chain_site_of_extensions) \
             return ::SCE::Forge::ChainSiteName{\"codec_admission_push\", \"extensions\"}; \
             return std::nullopt; }",
        ],
    );
    assert_eq!(
        code.matches("{\"codec_admission_push\", \"extensions\"}")
            .count(),
        1,
        "a rule or a set holds the names of its chain's site beside their one function:\n{code}"
    );
    let states_none = flat_cpp("codec_tlv_chain_basic");
    assert!(
        !states_none.contains("chain_site_"),
        "a chain that states no admission has a site no read answers:\n{states_none}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a static member of the struct, its rules as the document states
/// them, and a set that reads a body by a codec of its own names it by the
/// chain's site and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `cpp_admission.rs` writes another rule or
/// another body.
#[test]
fn cpp_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_cpp("codec_admission_push");
    assert_says(
        &code,
        &[
            "static const ::SCE::Forge::AdmissionSet& admission_lenient() noexcept { \
             static const ::SCE::Forge::AdmissionSet set{false, ::SCE::Forge::ReservedRule::Read, false, nullptr, 0u}; return set; }",
            "static const ::SCE::Forge::AdmissionSet& admission_strict() noexcept { \
             static const ::SCE::Forge::AdmissionSet set{true, ::SCE::Forge::ReservedRule::Refuse, true, nullptr, 0u}; return set; }",
            "{chain_site_of_extensions, 0x43u, \"codec_admission_source_info_zid\", \
             chain_body_extensions_43_by_audit},",
            "static const ::SCE::Forge::AdmissionSet set{true, ::SCE::Forge::ReservedRule::Read, true, bodies, sizeof bodies / sizeof bodies[0]};",
            "static std::optional<::SCE::Forge::CodecError> chain_body_extensions_43_by_audit(::SCE::Forge::SceCursor& cursor) { \
             const auto _body = ::SCE::Generated::CodecAdmissionSourceInfoZid::CodecAdmissionSourceInfoZid::decode(cursor);",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the
/// admission of the set it is handed and puts back the one it held; the walk
/// notes where each entry starts and judges it, by the entry's carrier, once it
/// is read, which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `members` of `cpp_admission.rs` leaves the cursor unset,
/// or the C++ arm of `ChainAdmit::judge_lines` or of
/// `tlv_chain_streaming_decode_stmt` leaves out the judge.
#[test]
fn cpp_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_cpp("codec_admission_push");
    assert_says(
        &code,
        &[
            "static ::SCE::Forge::Decoded<CodecAdmissionPush> decode_admitting(::SCE::Forge::SceCursor& cursor, \
             const ::SCE::Forge::AdmissionSet* admission_set, ::SCE::Forge::RefusedEntry* refused_entry) {",
            "::SCE::Forge::Admission _admission(admission_set);",
            "cursor.set_admission(&_admission); auto _decoded = decode(cursor); cursor.set_admission(_held);",
            "std::uint64_t _seen = 0; std::size_t _place = 0;",
            "const std::size_t _from = cursor.position();",
            "const std::optional<::SCE::Forge::CodecError> _admit = ::SCE::Forge::cursor_admit(cursor, \
             chain_rules_extensions(), static_cast<std::uint64_t>((*_elem).header()), _from, _place++, _seen); \
             if (_admit.has_value()) return *_admit;",
        ],
    );
}

/// docs/adr/0180, D6 and docs/adr/0199, D3: the value answers the entries of
/// the chain, whether a participant's read shows one, and the last entry of
/// each kept identity, none where the build does not know it.
///
/// Turns red where `chain_members` of `cpp_admission.rs` keeps another
/// identity or leaves out the feature's guard.
#[test]
fn cpp_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_cpp("codec_admission_push");
    let entries = format!(
        "[[nodiscard]] ::SCE::Forge::ChainEntries<{EXT_ENTRY}> chain_entries_extensions() const noexcept {{ \
         return ::SCE::Forge::entries_of<{EXT_ENTRY}>(extensions()); }}"
    );
    let shows = format!(
        "[[nodiscard]] static bool chain_shows_extensions(const {EXT_ENTRY}& entry) noexcept {{"
    );
    let kept = format!("[[nodiscard]] const {EXT_ENTRY}* kept_timestamp() const noexcept {{");
    assert_says(
        &code,
        &[
            &entries,
            &shows,
            &kept,
            "== 0x41u) { kept = &entry; }",
            "kept_shm() const noexcept { #if SCE_FEATURE_GATED_KNOWN",
            "== 0x12u) { kept = &entry; } } return kept; #else return nullptr; #endif }",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on C++ too, its walk judging each entry and handing
/// the next the flag.
///
/// Turns red where `prints_chain_admission` leaves C++ out, or the C++ walk
/// of a chain that binds an entry's flag leaves out the judge.
#[test]
fn cpp_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_cpp("codec_admission_query");
    assert_says(
        &code,
        &[
            "decode_admitting(",
            "::SCE::Forge::cursor_admit(cursor, chain_rules_exts(), static_cast<std::uint64_t>((*_elem).header()),",
            "kept_shm()",
            "kept_value()",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's cursor, so the message's walk judges its
/// chain by the set the request's reader names; a body a length bounds is read
/// through a part of the cursor that carries the same.
///
/// Turns red where the C++ embed of a body reads it through a cursor of its
/// own that holds no admission.
#[test]
fn cpp_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_cpp("codec_admission_request");
    assert_says(
        &code,
        &[
            "decode_admitting(",
            "::SCE::Generated::CodecAdmissionPush::CodecAdmissionPush::decode(cursor",
        ],
    );
    let bounded = flat_cpp("codec_zenoh_source_info_ext");
    assert_says(
        &bounded,
        &["::SCE::Forge::SceCursor _inner = cursor.part(_raw, _len);"],
    );
}
