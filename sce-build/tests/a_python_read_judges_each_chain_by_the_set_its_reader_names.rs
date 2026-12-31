// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0229: a Python codec whose chain states which entries it admits
//! holds the chain's rules, each with the reads of the bodies a codec of the
//! document reads, and each admission set the document names as constants of
//! its module; its read of a participant hands the decode's cursor the set,
//! and the walk of the chain judges each entry it reads by the runtime's one
//! judge, `cursor_admit`, which raises the entry it refuses; its value answers
//! its entries and the entry each kept identity names, and its module whether
//! a participant's read shows an entry. What each read answers, frame by
//! frame, the Python conformance harness holds against
//! `tests/forge/conformance/binary_model.py`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The tree's fixtures, where the admission documents are.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The Python module of the fixture `name`, its whitespace read as one space.
fn flat_python(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(
        &path,
        Language::Python,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Python: {:?}", e.error))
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
            "the module does not say `{part}`:\n{code}"
        );
    }
}

/// docs/adr/0199, D2 to D4: the rules of a chain hold its known identities
/// whole and ascending (0x02 marked mandatory is 0x12), each the read of its
/// body by the codec the document names, and the range of the carrier, the
/// mark, the reserved value of `enc` and the byte a body starts at; the module
/// imports the runtime's `admission` under a name of its own.
///
/// Turns red where `rules_item` of `python_admission.rs` writes another
/// identity, read or range.
#[test]
fn python_rules_a_chain_by_its_identities_reserved_value_and_bodies() {
    let code = flat_python("codec_admission_push");
    assert_says(
        &code,
        &[
            "from sce_forge_runtime import admission as _sce_admission",
            "CHAIN_RULES_EXTENSIONS = _sce_admission.ChainRules( \
             site=_sce_admission.ChainSite(\"codec_admission_push\", \"extensions\"), \
             known=( _sce_admission.KnownIdentity(0x12, False, None), \
             _sce_admission.KnownIdentity(0x41, False, CodecZenohTimestampExt.decode), \
             _sce_admission.KnownIdentity(0x43, True, CodecAdmissionSourceInfo.decode), ), \
             id_shift=0, id_mask=0x7f, mandatory_mask=0x10, reserved_mask=0x60, \
             reserved_bits=0x60, body_at=1, )",
        ],
    );
}

/// docs/adr/0199, D2, amendment of 2026-12-31: a chain whose own rule refuses the
/// value it reserves says so of its rules, and one that says nothing of it
/// prints what it printed.
///
/// Turns red where `rules_item` of `python_admission.rs` leaves the refusal out or
/// prints it of every chain.
#[test]
fn python_says_of_a_chain_that_it_refuses_its_reserved_value() {
    assert_says(
        &flat_python("codec_admission_request"),
        &["reserved_bits=0x60, body_at=1, refuse_reserved=True, )"],
    );
    let push = flat_python("codec_admission_push");
    assert!(
        !push.contains("refuse_reserved"),
        "a chain that says nothing prints a refusal:\n{push}"
    );
}

/// docs/adr/0199, D1 and its amendment of 2026-12-10: each set the document
/// names is a constant of the module, its rules as the document states them,
/// and a set that reads a body by a codec of its own names it by the chain's
/// site and the identity, whole, beside the read of it.
///
/// Turns red where `set_item` of `python_admission.rs` writes another rule or
/// another body.
#[test]
fn python_prints_each_set_and_the_bodies_it_reads_by_codecs_of_their_own() {
    let code = flat_python("codec_admission_push");
    assert_says(
        &code,
        &[
            "ADMISSION_LENIENT = _sce_admission.AdmissionSet( refuse_unknown_mandatory=False, \
             reserved=_sce_admission.ReservedRule.READ, refuse_unread_body=False, bodies=(), )",
            "ADMISSION_STRICT = _sce_admission.AdmissionSet( refuse_unknown_mandatory=True, \
             reserved=_sce_admission.ReservedRule.REFUSE, refuse_unread_body=True, bodies=(), )",
            "ADMISSION_AUDIT = _sce_admission.AdmissionSet( refuse_unknown_mandatory=True, \
             reserved=_sce_admission.ReservedRule.READ, refuse_unread_body=True, bodies=( \
             _sce_admission.SetBody(_sce_admission.ChainSite(\"codec_admission_push\", \
             \"extensions\"), 0x43, \"codec_admission_source_info_zid\", \
             CodecAdmissionSourceInfoZid.decode), ), )",
        ],
    );
}

/// docs/adr/0229: the read of a participant hands the decode's cursor the set
/// it is handed, the document's rules where it is handed none, and puts back
/// the set the cursor held whatever the decode raises; the walk notes where
/// each entry starts and judges it, by the entry's carrier, once it is read,
/// which an observer's read, whose cursor holds none, passes.
///
/// Turns red where `items` of `python_admission.rs` leaves the cursor unset or
/// set, or the Python arm of `ChainAdmit::judge_lines` or of
/// `tlv_chain_streaming_decode_stmt` leaves out the judge.
#[test]
fn python_judges_each_entry_of_the_walk_where_the_read_is_a_participants() {
    let code = flat_python("codec_admission_push");
    assert_says(
        &code,
        &[
            "@classmethod def decode_admitting(cls, cursor: SceCursor, *, \
             admission_set: Optional[_sce_admission.AdmissionSet] = None) -> CodecAdmissionPush:",
            "_held = cursor.admission cursor.admission = _sce_admission.DOCUMENT if \
             admission_set is None else admission_set try: return cls.decode(cursor) \
             finally: cursor.admission = _held",
            "f_extensions = [] _walk = _sce_admission.ChainWalk()",
            "_from = cursor.mark() _elem = CodecZenohExtEntry.decode(cursor) \
             _sce_admission.cursor_admit(cursor, CHAIN_RULES_EXTENSIONS, int(_elem.header), \
             _from, _walk)",
        ],
    );
}

/// docs/adr/0180, D6: the value answers the entries of the chain and the last
/// entry of each kept identity, and its module whether a participant's read
/// shows one.
///
/// Turns red where `chain_items` of `python_admission.rs` keeps another
/// identity or reads the entries off another element.
#[test]
fn python_answers_the_entries_shown_and_kept_of_a_value() {
    let code = flat_python("codec_admission_push");
    assert_says(
        &code,
        &[
            "def chain_entries_extensions(self) -> List[CodecZenohExtEntry]:",
            "return list(self.extensions)",
            "def chain_shows_extensions(entry: CodecZenohExtEntry) -> bool:",
            "return _sce_admission.chain_knows(CHAIN_RULES_EXTENSIONS, \
             _sce_admission.chain_identity(CHAIN_RULES_EXTENSIONS, int(entry.header)))",
            "def kept_timestamp(self) -> Optional[CodecZenohExtEntry]:",
            "for _entry in reversed(self.chain_entries_extensions()): if \
             _sce_admission.chain_identity(CHAIN_RULES_EXTENSIONS, int(_entry.header)) == 0x41: \
             return _entry return None",
            "int(_entry.header)) == 0x12:",
        ],
    );
}

/// docs/adr/0229, R-C: a chain that states its admission and carries the flag
/// of a marker to the entry after it, the shape of a zenoh Query's
/// extensions, is printed on Python too, its walk judging each entry and
/// handing the next the flag, and its value answering the entries of the
/// chain its law holds.
///
/// Turns red where `prints_chain_admission` leaves Python out, or the Python
/// walk of a chain that binds an entry's flag leaves out the judge.
#[test]
fn python_prints_a_chain_that_carries_a_markers_flag_and_states_its_admission() {
    let code = flat_python("codec_admission_query");
    assert_says(
        &code,
        &[
            "def decode_admitting(",
            "_elem = CodecZenohValueEntry.decode(cursor, _prev_exts_after_shm) \
             _sce_admission.cursor_admit(cursor, CHAIN_RULES_EXTS, int(_elem.header), _from, _walk)",
            "def chain_entries_exts(self) -> List[CodecZenohValueEntry]: \
             \"\"\"The entries of the chain ``exts`` the value holds, in the order the frame \
             holds them.\"\"\" return list(self.exts)",
            "def kept_shm(self) -> Optional[CodecZenohValueEntry]:",
            "def kept_value(self) -> Optional[CodecZenohValueEntry]:",
        ],
    );
}

/// docs/adr/0229: a request whose own chain states its admission and which
/// embeds a message whose chain does is read by one admission: the embed's
/// decode is handed the request's cursor, so the message's walk judges its
/// chain by the set the request's reader names; a body a length bounds is read
/// through a part of the cursor that carries the same.
///
/// Turns red where the Python embed of a body reads it through a cursor of its
/// own that holds no admission.
#[test]
fn python_reads_an_embedded_chain_by_the_admission_of_its_parents_read() {
    let code = flat_python("codec_admission_request");
    assert_says(
        &code,
        &[
            "def decode_admitting(",
            "f_push = CodecAdmissionPush.decode(cursor)",
        ],
    );
    let bounded = flat_python("codec_zenoh_source_info_ext");
    assert_says(
        &bounded,
        &["_inner = cursor.part(bytes(cursor.peek_slice(_len)))"],
    );
}

/// A chain whose memberships gate a field of its codec, `admission` the
/// attributes by which it states which entries it admits.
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

/// docs/adr/0229: a Python codec is printed from its plan whether or not its
/// chain states its admission, and where a gate group of the chain's
/// memberships holds the chain (docs/adr/0065 §6 R4), the value answers its
/// entries off the arm of the group it holds, `None` read as none.
///
/// Turns red where `chain_entries` of `python_source.rs` reads the chain off
/// the value's own attribute, which a value whose group holds the chain does
/// not have.
#[test]
fn python_answers_the_entries_of_an_admitting_chain_a_group_holds_off_its_arm() {
    let code = sce_build::compile_forge_with_imports(
        &chain_held_by_a_group(" unknown-mandatory=\"refuse\" mandatory-flag=\"header.M\""),
        DocumentLabel::symmetric("codec_chain_admit_held"),
        Language::Python,
        &resources(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the held chain generates for Python: {e}"))
    .files
    .into_iter()
    .map(|(_, code)| code)
    .collect::<Vec<_>>()
    .join("\n")
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ");
    assert_says(
        &code,
        &[
            "class CodecChainAdmitHeldSource(Protocol):",
            "def decode_admitting(",
            "def chain_entries_extensions(self) -> List[CodecChainAdmitEntry]:",
            "_entries = self.extensions_has_0x1.extensions \
             return [] if _entries is None else list(_entries)",
        ],
    );
}
