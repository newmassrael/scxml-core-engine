// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which C11 codecs have a decode that borrows, and what it is (docs/adr/0111,
//! amendment of 2026-12-08, "a C11 decode lends the byte string it reads").
//!
//! A C11 codec's value holds a byte string in an array of its bound, which its
//! decode copies into. A codec laid out by position whose last field is a byte
//! string has a second decode, `{codec}_decode_borrowed`, into a
//! `{codec}_borrowed_t`: the members of the value, but the byte string is a
//! view of the bytes where the cursor read them. The two decodes are one text
//! but for the statements that hold the byte string, so they refuse the same
//! frames with the same status and move the cursor by the same bytes; the one
//! refusal the borrowing decode has none of is the capacity a deployment gives
//! the array, which its value does not have.
//!
//! The documents are resources of the forge conformance set. What the decode
//! does with bytes is run in C by
//! `backends/c/forge-runtime/tests/conformance/codec_borrowed_test.c`.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// The directory of the resources.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The options every C11 tree of the resources is generated with: the
/// capacities of the conformance run (`tests/forge/conformance/deploy.yaml`,
/// docs/adr/0077 §7), as its build and the goldens are given them.
fn options() -> ForgeCompileOptions {
    let path = resources()
        .parent()
        .expect("the resources sit under tests/forge")
        .join("conformance/deploy.yaml");
    let deployment = sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ForgeCompileOptions {
        codec_capacities: deployment.codec_capacities(),
        ..ForgeCompileOptions::default()
    }
}

/// Every file the resource `name` generates on C11 with `options`, as one
/// text.
fn generated_with(name: &str, options: &ForgeCompileOptions) -> String {
    let path = resources().join(format!("{name}.scxml"));
    compile_forge_file(&path, Language::C11, &[], options)
        .unwrap_or_else(|e| panic!("{name} generates on C11: {:?}", e.error))
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every file the resource `name` generates on C11, as one text.
fn generated(name: &str) -> String {
    generated_with(name, &options())
}

/// The function of `text` whose signature begins `head`, from that
/// signature to the brace that closes its body.
fn function<'t>(text: &'t str, head: &str) -> &'t str {
    let start = text
        .find(head)
        .unwrap_or_else(|| panic!("the header declares `{head}`:\n{text}"));
    let end = text[start..]
        .find("\n}\n")
        .unwrap_or_else(|| panic!("the body of `{head}` closes:\n{text}"));
    &text[start..start + end]
}

/// The decode of the codec `name` into the value that owns its bytes.
fn owning<'t>(text: &'t str, name: &str) -> &'t str {
    function(
        text,
        &format!(
            "sce_forge_codec_status_t {name}_decode(sce_forge_cursor_t *cursor, {name}_t *out"
        ),
    )
}

/// The decode of the codec `name` that borrows.
fn borrowing<'t>(text: &'t str, name: &str) -> &'t str {
    function(
        text,
        &format!(
            "sce_forge_codec_status_t {name}_decode_borrowed(sce_forge_cursor_t *cursor, \
             {name}_borrowed_t *out"
        ),
    )
}

/// The statements of a decode by position, from the first that reads the
/// cursor: what stands before it is the signature and the comment of each.
fn statements(decode: &str) -> &str {
    let first = "    size_t _frame_len = sce_forge_cursor_remaining(cursor);";
    let start = decode
        .find(first)
        .unwrap_or_else(|| panic!("the decode reads its frame by position:\n{decode}"));
    &decode[start..]
}

/// The struct of `text` that is named `name`, from `typedef struct {` to its
/// name.
fn struct_of<'t>(text: &'t str, name: &str) -> &'t str {
    let close = format!("}} {name};");
    let end = text
        .find(&close)
        .unwrap_or_else(|| panic!("the header declares `{name}`:\n{text}"));
    let start = text[..end]
        .rfind("typedef struct {")
        .unwrap_or_else(|| panic!("`{name}` is a struct:\n{text}"));
    &text[start..end + close.len()]
}

fn assert_has(what: &str, text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "{what} holds `{needle}`:\n{text}");
    }
}

fn assert_lacks(what: &str, text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            !text.contains(needle),
            "{what} holds no `{needle}`:\n{text}"
        );
    }
}

/// A codec that ends in a tail declares the value that borrows, whose byte
/// string is the runtime's view and no array, and the header names the view's
/// own header.
#[test]
fn a_codec_that_ends_in_a_tail_declares_the_value_that_borrows() {
    let header = generated("codec_tail");
    assert_has("the header", &header, &["#include \"sce/c/forge/bytes.h\""]);
    assert_eq!(
        struct_of(&header, "codec_tail_borrowed_t"),
        "typedef struct {\n    \
         uint8_t msg_id;\n    \
         uint8_t status;\n    \
         /* the bytes of the frame (sce:bit-size=\"tail\"), where the cursor read them */\n    \
         sce_forge_bytes_view_t payload;\n\
         } codec_tail_borrowed_t;"
    );
    // The value that owns its bytes is as it was.
    assert_has(
        "the owning value",
        struct_of(&header, "codec_tail_t"),
        &["uint8_t payload[32];", "size_t  payload_len;"],
    );
}

/// The decode that borrows aims the view at the frame where the owning decode
/// copies out of it, after the same check of the tail against its bound.
#[test]
fn the_decode_that_borrows_aims_a_tail_s_view_at_the_frame() {
    let header = generated("codec_tail");
    let lent = borrowing(&header, "codec_tail");
    assert_has(
        "the decode that borrows",
        lent,
        &[
            "size_t _n = _frame_len - 2;",
            "if (!sce_forge_length_within_bound(_n, 32)) {",
            "return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;",
            "out->payload.data = raw + 2;",
            "out->payload.len = _n;",
        ],
    );
    assert_lacks("the decode that borrows", lent, &["memcpy(", "payload_len"]);
    let owned = owning(&header, "codec_tail");
    assert_has(
        "the owning decode",
        owned,
        &[
            "memcpy(out->payload, raw + 2, _n);",
            "out->payload_len = _n;",
        ],
    );
    assert_lacks("the owning decode", owned, &["payload.data", "payload.len"]);
}

/// A payload whose length a field before it states is lent the same way. The
/// length is no member of either value, as the encode derives it
/// (docs/adr/0081 §3), so the value that borrows is the number and the view.
#[test]
fn the_decode_that_borrows_aims_a_counted_payload_s_view_at_the_frame() {
    let header = generated("codec_length_ref");
    assert_eq!(
        struct_of(&header, "codec_length_ref_borrowed_t"),
        "typedef struct {\n    \
         uint8_t msg_id;\n    \
         /* the bytes of the frame (sce:bit-size=\"length-ref\"), where the cursor read them */\n    \
         sce_forge_bytes_view_t payload;\n\
         } codec_length_ref_borrowed_t;"
    );
    let lent = borrowing(&header, "codec_length_ref");
    assert_has(
        "the decode that borrows",
        lent,
        &[
            "const uint8_t _d_len = raw[1];",
            "if (_d_len > 32) {",
            "size_t _n = (size_t)_d_len;",
            "if (2 + _n > _frame_len) return SCE_FORGE_CODEC_NEED_MORE_BYTES;",
            "out->payload.data = raw + 2;",
            "out->payload.len = _n;",
            "if (2 + _n > _consumed) _consumed = 2 + _n;",
        ],
    );
    assert_lacks("the decode that borrows", lent, &["memcpy("]);
}

/// The two decodes of a codec are one text but for the two statements that
/// hold the byte string: every check, every other field and the cursor's move
/// are the same, so the frames one refuses the other refuses, with the same
/// status.
#[test]
fn the_two_decodes_differ_only_in_how_they_hold_the_byte_string() {
    for (name, copied, lent) in [
        (
            "codec_tail",
            "memcpy(out->payload, raw + 2, _n);\n        out->payload_len = _n;",
            "out->payload.data = raw + 2;\n        out->payload.len = _n;",
        ),
        (
            "codec_length_ref",
            "memcpy(out->payload, raw + 2, _n);\n        out->payload_len = _n;",
            "out->payload.data = raw + 2;\n        out->payload.len = _n;",
        ),
        (
            "codec_length_ref_dotted_basic",
            "memcpy(out->payload, raw + 1, _n);\n        out->payload_len = _n;",
            "out->payload.data = raw + 1;\n        out->payload.len = _n;",
        ),
    ] {
        let header = generated(name);
        let owned = statements(owning(&header, name));
        assert!(
            owned.contains(copied),
            "{name}: the owning decode copies its byte string:\n{owned}"
        );
        assert_eq!(
            owned.replace(copied, lent),
            statements(borrowing(&header, name)),
            "{name}: the decode that borrows is the owning decode but for the hold"
        );
    }
}

/// Where a deployment gives the byte string a capacity below its bound, the
/// owning decode stores after it parses and answers the capacity
/// (docs/adr/0077 §7). The value that borrows has no array, so its decode
/// holds the bound alone and answers no capacity.
#[test]
fn the_decode_that_borrows_answers_no_capacity() {
    let deployment = sce_build::mesh::deploy::parse_deploy_str(
        "codecs:\n  codec_tail:\n    capacity:\n      payload: 8\n",
    )
    .unwrap_or_else(|e| panic!("the deployment reads: {e}"));
    let header = generated_with(
        "codec_tail",
        &ForgeCompileOptions {
            codec_capacities: deployment.codec_capacities(),
            ..ForgeCompileOptions::default()
        },
    );
    let owned = owning(&header, "codec_tail");
    assert_has(
        "the owning decode",
        owned,
        &[
            "bool _over = false;",
            "out->payload_len = sce_forge_codec_hold(out->payload, 8U, raw + 2, _n, &_over);",
            "if (_over) return SCE_FORGE_CODEC_CAPACITY_EXCEEDED;",
        ],
    );
    assert_has(
        "the owning value",
        struct_of(&header, "codec_tail_t"),
        &["uint8_t payload[8];"],
    );
    let lent = borrowing(&header, "codec_tail");
    assert_has(
        "the decode that borrows",
        lent,
        &[
            "if (!sce_forge_length_within_bound(_n, 32)) {",
            "out->payload.data = raw + 2;",
            "out->payload.len = _n;",
        ],
    );
    assert_lacks(
        "the decode that borrows",
        lent,
        &["_over", "sce_forge_codec_hold", "CAPACITY_EXCEEDED"],
    );
}

/// A codec with no byte string its decode finds at a constant offset has the
/// one value: fixed fields alone, a field after its payload, a text, a gated
/// tail, a list, a body it embeds, a variant, and a CBOR map.
#[test]
fn a_codec_with_no_byte_string_to_lend_has_the_one_decode() {
    for name in [
        "codec_little_endian",
        "codec_fixed_after_lengthref",
        "codec_zenoh_locator",
        "codec_present_if_tail",
        "codec_repeat_basic",
        "codec_embed_basic",
        "codec_variant_dispatch",
        "codec_cbor_map",
    ] {
        let header = generated(name);
        assert!(
            header.contains("_decode(sce_forge_cursor_t *cursor"),
            "{name} generates a codec:\n{header}"
        );
        assert_lacks(name, &header, &["_borrowed", "sce/c/forge/bytes.h"]);
    }
}

/// The decode that borrows is C11's: a Rust value borrows the frame it is
/// decoded from by its type, and has no second decode.
#[test]
fn the_rust_codec_has_no_second_decode() {
    let path = resources().join("codec_tail.scxml");
    let rust = compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("codec_tail generates on Rust: {:?}", e.error))
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n");
    assert_lacks("the Rust codec", &rust, &["borrowed_t", "decode_borrowed"]);
}
