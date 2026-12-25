// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust codec's eager decode builds each list, embedded body and chain of a
//! group where the arm that holds it lives (docs/adr/0065 §6 R4b, R5, R6;
//! docs/adr/0077 §7).
//!
//! A list held inline moves by copying its whole capacity, so a decode that
//! read a group's elements into locals and assembled the arm by value at the
//! end carried a copy of each list in its frame, and more for each move the
//! assembly made. The decode now installs the arm the gates name before the
//! first element it builds and reads each element into the arm's field; the
//! chain whose memberships are the gates is read through `decode_chain_in` or
//! `decode_placed_in`, which install the arm and check the chain where it
//! lives. Here the eager `read_into` of each such codec, the body its
//! `decode_into` reads a frame through (docs/adr/0128), is read for a local of
//! an element's type and for the writes that build the elements in place.
//!
//! What the decode does, frame by frame, is held by the round trips the
//! conformance crate runs over the committed goldens of these codecs.

use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn resource_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .join("tests/forge/resources")
}

/// The eager decode of the codec `name`, generated for Rust from its resource,
/// with its view: its `read_into`, which reads the frame in one pass
/// (docs/adr/0077 §7) through the frame's reader (docs/adr/0128).
fn eager_decode(name: &str) -> String {
    let path = resource_dir().join(format!("{name}.scxml"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    let output = sce_build::compile_forge_with_imports(
        &source,
        DocumentLabel::symmetric(name),
        Language::Rust,
        &resource_dir(),
        &ForgeCompileOptions {
            views: true,
            ..ForgeCompileOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {e}"));
    let code = output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n");
    let start = code
        .find("pub fn read_into")
        .unwrap_or_else(|| panic!("{name} has an eager decode"));
    let body = &code[start..];
    let end = body
        .find("\n    }\n")
        .unwrap_or_else(|| panic!("{name}'s eager decode closes"));
    body[..end].to_string()
}

/// No local of the element `id` is declared in `body`.
fn assert_no_local(name: &str, body: &str, id: &str) {
    for declared in [format!("let mut {id}:"), format!("let {id}:")] {
        assert!(
            !body.contains(&declared),
            "{name} declares a local `{id}` its group should hold in place:\n{body}"
        );
    }
}

fn assert_contains(name: &str, body: &str, needle: &str) {
    assert!(
        body.contains(needle),
        "{name}'s eager decode has no `{needle}`:\n{body}"
    );
}

/// The chain decides the arm by whether it holds an entry of kind 0x2; the
/// slices are in the arm where it does, the payload where it does not. The
/// chain is read through the door that installs the arm and checks it, the
/// slices where that arm holds them, and nothing is assembled by value.
#[test]
fn a_chain_whose_kinds_decide_the_arm_is_read_where_the_arm_holds_it() {
    let name = "codec_chain_has_envelope";
    let body = eager_decode(name);
    assert_no_local(name, &body, "extensions");
    assert_no_local(name, &body, "slices");
    assert_contains(
        name,
        &body,
        "::sce_forge_runtime::codec::decode_chain_in(&mut _out.extensions_has_0x2,",
    );
    assert_contains(name, &body, "_p.refill(|_vec|");
    // The old assembly moved the chain out of its local into the arm.
    assert!(
        !body.contains(".into_inner()"),
        "{name} still moves a list into its arm:\n{body}"
    );
    assert!(
        !body.contains("Chain::new("),
        "{name} still refines a chain it built elsewhere:\n{body}"
    );
    // A chain of the other kind is read again into the arm it names.
    assert_contains(name, &body, "cursor.rewind(_extensions_at);");
    // The payload, which the decode does not build, is stored in the arm.
    assert_contains(name, &body, "*_p_payload = payload.unwrap_or_default();");
}

/// A bare entry's one membership: the arm where it holds is the chain placed at
/// its first entry of the kind, read through `decode_placed_in`.
#[test]
fn a_bare_entrys_chain_is_placed_where_its_arm_holds_it() {
    let name = "codec_chain_has_marker";
    let body = eager_decode(name);
    assert_no_local(name, &body, "extensions");
    assert_no_local(name, &body, "slices");
    assert_contains(
        name,
        &body,
        "::sce_forge_runtime::codec::decode_placed_in(&mut _out.extensions_has_0x12,",
    );
    assert_contains(
        name,
        &body,
        "::sce_forge_runtime::codec::decode_chain_in(&mut _out.extensions_has_0x12,",
    );
    assert!(
        !body.contains("place_first"),
        "{name} still places a chain moved out of a local:\n{body}"
    );
}

/// Two memberships and a flag decide eight arms; the chain is read into the one
/// the flag and the expected kinds name, and the scalars are stored in it.
#[test]
fn a_chain_of_several_memberships_is_read_into_the_arm_they_name() {
    let name = "codec_chain_has_tagged";
    let body = eager_decode(name);
    assert_no_local(name, &body, "entries");
    assert_contains(
        name,
        &body,
        "decode_chain_in(&mut _out.entries_has_0x7_has_0x9_header_wide,",
    );
    assert_contains(name, &body, "let mut _has_entries_7 = false;");
    assert_contains(name, &body, "let mut _has_entries_9 = false;");
    assert!(
        !body.contains(".into_inner()"),
        "{name} still moves a list into its arm:\n{body}"
    );
}

/// A chain read again whose kinds its value still cannot hold, a profile with
/// fewer entries than the chain has gated kinds, leaves the value at its default
/// and the decode reads on, so a frame cut after the chain is refused for that
/// and the capacity is said once the frame is read whole (docs/adr/0077 §7).
#[test]
fn a_chain_whose_kinds_its_value_cannot_hold_is_read_on_to_the_frames_end() {
    let name = "codec_chain_has_tagged";
    let body = eager_decode(name);
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_contains(
        name,
        &flat,
        "if _entries_full { cursor.note_capacity(); break; }",
    );
    assert!(
        !flat.contains("if _entries_full { cursor.fail(CodecError::CapacityExceeded); break; }"),
        "{name} answers the capacity before the frame is read whole:\n{body}"
    );
}

/// Where an arm holds a list read after the chain, the list has no place to be
/// read into but the arm the value cannot hold, so the decode answers the
/// capacity at the chain rather than read on past the list unread
/// (docs/adr/0077 §7).
#[test]
fn a_chain_whose_arm_holds_a_later_list_answers_the_capacity_at_the_chain() {
    let name = "codec_chain_has_marker";
    let body = eager_decode(name);
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_contains(
        name,
        &flat,
        "if _extensions_full { cursor.fail(CodecError::CapacityExceeded); break; }",
    );
    assert!(
        !flat.contains("if _extensions_full { cursor.note_capacity(); break; }"),
        "{name} reads on past a list its arm would hold:\n{body}"
    );
}

/// A flag-input decides the arm before any element is read, so the arm is
/// installed first and the slices are read into it.
#[test]
fn a_list_of_an_arm_a_flag_input_names_is_read_into_that_arm() {
    let name = "codec_zenoh_value_zbuf";
    let body = eager_decode(name);
    assert_no_local(name, &body, "slices");
    assert_contains(
        name,
        &body,
        "_out.after_shm = if (after_shm & 0x01u8) != 0 {",
    );
    assert_contains(name, &body, "_p.refill(|_vec|");
    assert_contains(name, &body, "*_p_value = value.unwrap_or_default();");
}

/// An embedded body the arms of a disjunction hold is decoded into the arm the
/// flags name, the value holding no arm where neither is set.
#[test]
fn an_embedded_body_of_an_arm_is_decoded_into_that_arm() {
    let name = "codec_zenoh_interest";
    let body = eager_decode(name);
    assert_no_local(name, &body, "body");
    assert_contains(name, &body, "_out.header_current_or_future = match (");
    assert_contains(name, &body, "::read_into(cursor, _p);");
}

/// Two lists of one count are filled in their pair where the arm holds both, and
/// the first alone where the arm holds it alone.
#[test]
fn two_lists_of_one_count_are_filled_where_their_arm_holds_them() {
    let name = "codec_repeat_unconditional_count";
    let body = eager_decode(name);
    assert_no_local(name, &body, "links");
    assert_no_local(name, &body, "weights");
    assert_contains(name, &body, "_p.refill_first(|_vec|");
    assert_contains(name, &body, "_p.refill_second(|_vec|");
    assert!(
        !body.contains("Aligned::new("),
        "{name} still pairs two lists moved out of locals:\n{body}"
    );
}

/// Two lists of one count whose second is held to a law are not filled in their
/// pair: the pair's door gives the second as many default entries as the first,
/// which need not follow the law (docs/adr/0065 §6 R8), so the decode reads both
/// lists into locals, the second from the flag it hands its entries, and pairs
/// them by value, where the one count is held with the law. The pairing is a
/// construction the gates make hold, whose refusal the frame's reader records
/// rather than answers with `?` (docs/adr/0128).
#[test]
fn two_lists_of_one_count_whose_second_is_lawful_are_paired_by_value() {
    let name = "codec_repeat_flag_aligned_group";
    let body = eager_decode(name);
    assert!(
        !body.contains("refill_second("),
        "{name} fills a list held to its law through the pair's door:\n{body}"
    );
    assert_contains(
        name,
        &body,
        "weights.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill_from(",
    );
    assert_contains(name, &body, "_out.head_h = Option::unwrap_or_default(");
    assert_contains(name, &body, "links_weights: _m0");
    assert_contains(
        name,
        &body,
        "cursor.require(weights, CodecError::PresentIfMismatch).and_then(|_s| \
         cursor.require(::sce_forge_runtime::codec::Aligned::new(links, _s), \
         CodecError::InconsistentSource))",
    );
}

/// A group of scalars builds nothing in place, so its arm is assembled from its
/// elements' locals as before.
#[test]
fn a_group_of_scalars_is_still_assembled_from_its_locals() {
    let name = "codec_present_if_disjunction";
    let body = eager_decode(name);
    assert_contains(name, &body, "_out.flags_wants_a_or_wants_b = match (");
    assert_contains(name, &body, "seq.unwrap_or_default()");
}

/// A decode past a capacity reads its frame once: each field and body notes a
/// capacity it was past in the frame's reader and reads on, and the reader
/// answers `CapacityExceeded` once the frame is read, after every refusal of
/// the frame's own (docs/adr/0077 §7, docs/adr/0128). The body returns no
/// verdict of its own, and no second reading of the frame judges it, so no
/// value of a second form takes room in the decode's frame.
#[test]
fn a_decode_past_a_capacity_reads_its_frame_once() {
    for name in [
        "codec_chain_has_envelope",
        "codec_chain_has_marker",
        "codec_repeat_unconditional_count",
        "codec_zenoh_value_zbuf",
        "codec_zenoh_interest",
    ] {
        let body = eager_decode(name);
        assert_contains(name, &body, "cursor.hold_with(|cursor| ");
        // A list's fill answers its capacity to the list it fills, which the
        // reader then holds: that `return` is the fill's, not the frame's.
        for verdict in [")?;", "_over"] {
            assert!(
                !body.contains(verdict),
                "{name} answers a verdict of its own (`{verdict}`):\n{body}"
            );
        }
        for judge in ["past_capacity", "View::decode", "store_into", "_frame"] {
            assert!(
                !body.contains(judge),
                "{name} judges its frame a second time (`{judge}`):\n{body}"
            );
        }
    }
    // A list notes the entries it read and did not hold, and says so once it
    // is read whole.
    let body = eager_decode("codec_repeat_unconditional_count");
    assert_contains(
        "codec_repeat_unconditional_count",
        &body,
        "push_keeping::<_, ::sce_forge_runtime::codec::NoKinds>(_vec, _entry, &mut _full);",
    );
    assert_contains("codec_repeat_unconditional_count", &body, "if _full {");
    // A chain notes the kinds its gates ask for of every entry it read, in the
    // list the runtime's read of the chain is handed (docs/adr/0136).
    let body = eager_decode("codec_chain_has_envelope");
    assert_contains(
        "codec_chain_has_envelope",
        &body,
        "let mut _found_extensions = [false; ",
    );
    assert_contains("codec_chain_has_envelope", &body, "&mut _found_extensions)");
}

/// A gated list is installed empty where the value holds none and filled
/// where it lies. Its `Default` is its fewest entries, built whole in the
/// frame of the read and moved into the place, which the fill then empties:
/// a whole list in the read's frame for a list of one entry or more
/// (`scripts/codec_frame_probe.sh`).
#[test]
fn a_gated_list_is_installed_empty_before_it_is_filled_in_place() {
    let name = "codec_tlv_chain_present_if_basic";
    let body = eager_decode(name);
    assert_contains(
        name,
        &body,
        "_out.entries.get_or_insert_with(::sce_forge_runtime::codec::Unfilled::unfilled).refill(",
    );
    assert!(
        !body.contains("get_or_insert_with(Default::default)"),
        "{name} installs a gated list as its default:\n{body}"
    );
}
