// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The CBMC harness of a C11 implementation of a seam is written from the
//! seam's contracts (docs/adr/0170, D3 and D4, and the amendment of order
//! step 4).
//!
//! # What is held
//!
//! - The harness is one translation unit that includes the seam's header and
//!   the body's file, each by its absolute path, and refuses a path it cannot
//!   include so.
//! - Each world call is defined as its contract describes it, under the
//!   signature the seam's header declares.
//! - Its functions are the init's, where the seam has an init, then each
//!   operation's, each named by what its verdict names it and with the covers
//!   CBMC numbers in the order the function holds them.
//! - Every loop is unwound to one more than the longest buffer the seam holds:
//!   a byte string's bound, a text's bound and its terminator's byte, a fixed
//!   array's length.
//! - What the body hands a world call is asserted to be a value of its type.
//! - A text is a buffer a NUL ends within its bound: one the harness chooses
//!   is assumed to hold one, one the body gives is asserted to, and a contract
//!   reads, measures and compares it by the bytes before its terminator alone,
//!   in a parameter, a result, the world state and the abstract state alike.
//! - The abstract state a state of the invariant stands for is assumed to be a
//!   value of its type, and the one an operation leaves asserted to be.
//! - A seam above another is refused, since its world holds the checked caller
//!   of the seam below, which the world of a C11 seam does not answer.
//! - A value that may be absent and a list of a count (the fixture `inquiry`,
//!   docs/adr/0170, the amendment for a value that may be absent) are held to
//!   their types (a list no longer than its bound, each element within its
//!   count a value of its type; the value a present one holds a value of its
//!   type) and compared by what they hold; the value of one that may be absent
//!   and an element of a list are read under an assertion that the one is
//!   present and the other within the count.

use std::path::{Path, PathBuf};

use sce_build::forge::generator::{C11Harness, C11HarnessTarget};
use sce_build::{seam_c11_harness_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A body at `/work/<body>` that compiles against `/work/<header>`.
fn target(header: &str, body: &str) -> C11HarnessTarget {
    C11HarnessTarget {
        interface: PathBuf::from("/work").join(header),
        body: PathBuf::from("/work").join(body),
    }
}

/// The harness of `target` for the seam at `path`, or the refusal.
fn harness(path: &Path, target: &C11HarnessTarget) -> Result<C11Harness, String> {
    seam_c11_harness_file(path, &[], &ForgeCompileOptions::default(), target)
        .map_err(|e| e.error.to_string())
        .map(|written| written.expect("the document is a seam"))
}

/// Each function of `harness` by its name and what its verdict names it.
fn functions(harness: &C11Harness) -> Vec<(&str, &str)> {
    harness
        .functions
        .iter()
        .map(|f| (f.function.as_str(), f.what.as_str()))
        .collect()
}

/// Assert that `text` holds each of `lines`.
fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

/// Turns red if the harness of `link_tx` stops including the header and the
/// body by their paths, defines the world call under another signature than
/// the header's, stops asserting that the frame the body hands the world is
/// within its bound, names its functions or their covers otherwise, or unwinds
/// a loop to another bound than one past the frame of 64 bytes.
#[test]
fn the_harness_of_link_tx_proves_its_init_and_its_operation() {
    let written = harness(
        &repo_root().join("stdlib/link/link_tx.scxml"),
        &target("link_tx.h", "link_tx_copying.c"),
    )
    .expect("link_tx has a harness");
    holds(
        &written.text,
        &[
            "#include \"/work/link_tx.h\"",
            "#include \"/work/link_tx_copying.c\"",
            "struct link_tx_world {",
            "link_tx_world_transmit(link_tx_world_t *world, const link_tx_bytes_frame_max_t *bytes) {",
            "void sce_seam_proof_init(void) {",
            "void sce_seam_proof_operation_tx(void) {",
            "__CPROVER_assume(link_tx_invariant(&body));",
            "__CPROVER_assert((((*bytes)).len <= 64u), \"the body hands the world call `transmit` a value of its type as `bytes`\");",
        ],
    );
    assert_eq!(
        functions(&written),
        [
            ("sce_seam_proof_init", "init"),
            ("sce_seam_proof_operation_tx", "step tx"),
        ]
    );
    assert_eq!(
        written.functions[0].covers,
        ["init reached", "init succeeds"]
    );
    assert_eq!(
        written.functions[1].covers,
        ["tx reached", "tx answers `sent`", "tx answers `dropped`"]
    );
    assert_eq!(written.unwind, 65);
}

/// Turns red if a seam of no init is given a harness of its init, a world call
/// of no result or of an integer result is defined otherwise than its header
/// declares it, or a seam of no byte string or array is unwound past one.
#[test]
fn the_harness_of_the_clock_proves_its_one_operation() {
    let written = harness(
        &repo_root().join("stdlib/clock/monotonic_clock.scxml"),
        &target("monotonic_clock.h", "monotonic_clock.c"),
    )
    .expect("the clock has a harness");
    holds(
        &written.text,
        &[
            "void monotonic_clock_world_sample(monotonic_clock_world_t *world) {",
            "uint32_t monotonic_clock_world_read_seconds(monotonic_clock_world_t *world) {",
            "void sce_seam_proof_operation_now_ms(void) {",
        ],
    );
    assert!(
        !written.text.contains("sce_seam_proof_init"),
        "a seam of no init has no harness of one:\n{}",
        written.text
    );
    assert_eq!(
        functions(&written),
        [("sce_seam_proof_operation_now_ms", "step now_ms")]
    );
    assert_eq!(written.functions[0].covers, ["now_ms reached"]);
    assert_eq!(written.unwind, 1);
}

/// Turns red if the harness includes a file by a path it cannot name as a
/// quoted absolute path.
#[test]
fn a_file_the_harness_cannot_include_by_its_absolute_path_is_refused() {
    let relative = C11HarnessTarget {
        interface: PathBuf::from("link_tx.h"),
        body: PathBuf::from("/work/link_tx_copying.c"),
    };
    let refusal = harness(&repo_root().join("stdlib/link/link_tx.scxml"), &relative)
        .expect_err("a relative header is refused");
    assert!(refusal.contains("by its absolute path"), "{refusal}");
}

/// Turns red if a body of a seam above another is given a C11 harness, whose
/// world would need the checked caller of the seam below.
#[test]
fn a_seam_above_another_is_refused_in_c11() {
    let refusal = harness(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml"),
        &target("transport.h", "transport.c"),
    )
    .expect_err("a seam above another has no C11 harness");
    assert!(refusal.contains("C11"), "{refusal}");
}

/// Turns red if a seam whose operations and world calls take and answer a
/// text is refused a C11 harness, if a text is passed otherwise than by a
/// pointer to the caller's buffer, if a text the harness chooses is not
/// assumed to end within its bound, one the body answers or hands the world
/// not asserted to, `len` of a text measures other than the bytes before its
/// terminator, or the loops are unwound short of a text's whole buffer: a
/// `string[16]` is `char data[17]`, so the bound is 18 (`buffers` in
/// `seam_harness_c11` counting a text as its bound alone gives 17).
#[test]
fn the_harness_of_a_seam_that_takes_a_text_reads_it_by_its_terminator() {
    let written = harness(
        &repo_root().join("backends/rust/seam-conformance/documents/label.scxml"),
        &target("label.h", "label.c"),
    )
    .expect("a seam whose operations take and answer a text has a C11 harness");
    holds(
        &written.text,
        &[
            "static bool sce_seam_proof_text_holds(const char *data, size_t bound) {",
            "sce_static_string_16_t label_world_print(label_world_t *world, const sce_static_string_8_t *name, const sce_static_bytes_4_t *code) {",
            "__CPROVER_assert(sce_seam_proof_text_holds(((*name)).data, sizeof (((*name)).data) - 1u), \"the body hands the world call `print` a value of its type as `name`\");",
            "__CPROVER_assume(sce_seam_proof_text_holds((result).data, sizeof ((result).data) - 1u));",
            "__CPROVER_assume((((__int128)(sce_seam_proof_text((result).data, sizeof ((result).data) - 1u)).len) >= ((__int128)(sce_seam_proof_text(((*name)).data, sizeof (((*name)).data) - 1u)).len)));",
            "    sce_static_string_8_t name;\n    __CPROVER_assume(sce_seam_proof_text_holds((name).data, sizeof ((name).data) - 1u));",
            "sce_static_string_16_t result = label_title(&body, &world, &name, &code);",
            "__CPROVER_assert(sce_seam_proof_text_holds((result).data, sizeof ((result).data) - 1u), \"the operation `title` answers a value of its type\");",
            "label_file(&body, &world, &title, &code);",
        ],
    );
    assert_eq!(
        functions(&written),
        [
            ("sce_seam_proof_operation_title", "step title"),
            ("sce_seam_proof_operation_scan", "step scan"),
            ("sce_seam_proof_operation_file", "step file"),
        ]
    );
    assert_eq!(written.unwind, 18);
}

/// Turns red if a text of the abstract state or of the world state is
/// refused a C11 harness, or compared otherwise than by the bytes before
/// each one's terminator (`sce_seam_proof_same_bytes` of the two views), in a
/// postcondition, in a world call's postcondition and in the frame alike; if
/// the abstract state a state of the invariant stands for is not assumed to
/// hold a text, or the one an operation leaves not asserted to; or if the
/// loops are unwound short of a `string[8]`'s buffer of 9 bytes.
#[test]
fn the_harness_of_a_seam_whose_state_holds_a_text_compares_it_by_its_bytes() {
    let written = harness(
        &repo_root().join("backends/rust/seam-conformance/documents/badge.scxml"),
        &target("badge.h", "badge.c"),
    )
    .expect("a seam whose abstract state holds a text has a C11 harness");
    holds(
        &written.text,
        &[
            "void badge_world_show(badge_world_t *world, const sce_static_string_8_t *text) {",
            "__CPROVER_assume(sce_seam_proof_text_holds((chosen).data, sizeof ((chosen).data) - 1u));",
            "__CPROVER_assume(sce_seam_proof_same_bytes(sce_seam_proof_text(((*world).shown).data, sizeof (((*world).shown).data) - 1u), sce_seam_proof_text(((*text)).data, sizeof (((*text)).data) - 1u)));",
            "__CPROVER_assume(sce_seam_proof_text_holds((world.shown).data, sizeof ((world.shown).data) - 1u));",
            "__CPROVER_assume(sce_seam_proof_text_holds((before.holder).data, sizeof ((before.holder).data) - 1u));",
            "__CPROVER_assert(sce_seam_proof_text_holds((after.holder).data, sizeof ((after.holder).data) - 1u), \"the operation `issue` leaves an abstract state of its type\");",
            "sce_seam_proof_same_bytes(sce_seam_proof_text((after.holder).data, sizeof ((after.holder).data) - 1u), sce_seam_proof_text((name).data, sizeof ((name).data) - 1u))",
            "sce_seam_proof_same_bytes(sce_seam_proof_text((world.shown).data, sizeof ((world.shown).data) - 1u), sce_seam_proof_text((name).data, sizeof ((name).data) - 1u))",
            "__CPROVER_assert(sce_seam_proof_same_bytes(sce_seam_proof_text((result).data, sizeof ((result).data) - 1u), sce_seam_proof_text((before.holder).data, sizeof ((before.holder).data) - 1u)), \"the operation `read` ensures `result === old(holder)`\");",
            "__CPROVER_assert(sce_seam_proof_same_bytes(sce_seam_proof_text((after.holder).data, sizeof ((after.holder).data) - 1u), sce_seam_proof_text((before.holder).data, sizeof ((before.holder).data) - 1u)), \"the operation `read` leaves `holder` as it was\");",
            "__CPROVER_assert(sce_seam_proof_same_bytes(sce_seam_proof_text((world.shown).data, sizeof ((world.shown).data) - 1u), sce_seam_proof_text((world_before.shown).data, sizeof ((world_before.shown).data) - 1u)), \"the operation `read` leaves `shown` as it was\");",
            "badge_issue(&body, &world, &name);",
        ],
    );
    assert_eq!(
        functions(&written),
        [
            ("sce_seam_proof_operation_issue", "step issue"),
            ("sce_seam_proof_operation_read", "step read"),
        ]
    );
    assert_eq!(written.unwind, 10);
}

/// The frame is the list each element declares (docs/adr/0170, the amendment
/// "the frame is stated", item 3), not the fields its postconditions name: the
/// world call `note` reads `sent` after the call and lists nothing, so it
/// chooses no field; `peek` reads `count` after the call and lists nothing,
/// so its proof asserts `count` kept; and `take`, which lists `count` and
/// names it only inside `old`, asserts no frame of it. Turns red if the C11
/// harness infers the frame from the postconditions again (`call.frame()` and
/// `op.frame()` in `render_seam_harness_c11`).
#[test]
fn the_harness_reads_the_frame_each_element_declares() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("framed.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="framed">
  <sce:world>
    <sce:world-state>
      <sce:field name="sent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="note" result="uint8">
      <sce:ensure cond="result === sent"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="count" type="int16" initial="0"/>
  </sce:state>
  <sce:operation name="peek" result="int16">
    <sce:ensure cond="result === count"/>
  </sce:operation>
  <sce:operation name="take" result="int16">
    <sce:modifies field="count"/>
    <sce:ensure cond="result === old(count)"/>
  </sce:operation>
</scxml>
"#,
    )
    .expect("write the seam");
    let written =
        harness(&path, &target("framed.h", "framed.c")).unwrap_or_else(|why| panic!("{why}"));
    holds(
        &written.text,
        &[
            "uint8_t framed_world_note(framed_world_t *world) {",
            "\"the operation `peek` leaves `count` as it was\"",
        ],
    );
    for absent in [
        "world->sent = chosen;",
        "\"the operation `take` leaves `count` as it was\"",
    ] {
        assert!(
            !written.text.contains(absent),
            "`{absent}` in:\n{}",
            written.text
        );
    }
}

/// A value that may be absent and a list of a count in C11 (docs/adr/0170,
/// the amendment for a value that may be absent, item 5). C11 holds a place
/// for the value of an absent one and for each element up to a list's bound,
/// so the harness says what Rust's types say: a list is no longer than its
/// bound and each element within its count is a value of its type; two
/// optional values are equal where both are absent or both hold one value; two
/// lists where their counts are and each element within them is; `x.value` and
/// `xs[i]` are read under an assertion that `x` is present and `i` within the
/// count, since a clause that reads either elsewhere reads no value of the
/// contract. A text or a byte string that may be absent is the struct over
/// the buffer of its bound, taken by a pointer: where it holds one, the text
/// ends within its buffer and the byte string is no longer than its bound,
/// and it is read as the bytes it holds.
///
/// Turns red if `WellFormed::value` in `seam_harness_c11` holds a list of a
/// count to no bound or reads an element past its count, or an optional
/// enumeration to no variant; if `c_equal` in `seam_contract` compares a
/// value that may be absent by its value alone or a list without its count;
/// if `present_value`, `otherwise`, `holds` or the `Index` arm writes another
/// term; if `by_pointer` in `seam_interface` hands a text that may be absent
/// by value, which the header's prototype does not take; or if the loops are
/// unwound short of the text of 8 bytes and its terminator a list holds.
#[test]
fn the_harness_holds_a_value_that_may_be_absent_and_a_list_of_a_count_to_their_types() {
    let written = harness(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/inquiry.scxml"),
        &target("inquiry.h", "inquiry.c"),
    )
    .unwrap_or_else(|why| panic!("{why}"));
    holds(
        &written.text,
        &[
            // The world call: its signature, what the body hands it, what it
            // chooses and what it assumes.
            "sce_optional_uint16_t inquiry_world_ask(inquiry_world_t *world, sce_optional_uint32_t age, const inquiry_string_8_list_2_t *wanted) {",
            "__CPROVER_assert(((((*wanted)).len <= 2u) && ({ bool sce_seam_proof_all0 = true; for (size_t sce_seam_proof_k0 = 0; sce_seam_proof_k0 < ((*wanted)).len && sce_seam_proof_k0 < 2u; ++sce_seam_proof_k0) { sce_seam_proof_all0 = sce_seam_proof_all0 && sce_seam_proof_text_holds((((*wanted)).items[sce_seam_proof_k0]).data, sizeof ((((*wanted)).items[sce_seam_proof_k0]).data) - 1u); } sce_seam_proof_all0; })), \"the body hands the world call `ask` a value of its type as `wanted`\");",
            "        sce_optional_uint32_t chosen;\n        world->asked = chosen;",
            "        inquiry_string_8_list_2_t chosen;\n        __CPROVER_assume((((chosen).len <= 2u) && ({ bool sce_seam_proof_all0 = true;",
            "        world->classes = chosen;",
            "    sce_optional_uint16_t result;\n    __CPROVER_assume((",
            "(((*world).asked).present == (age).present && (!((*world).asked).present || (((__int128)(((*world).asked).value)) == ((__int128)((age).value)))))",
            "(((*world).classes).len == ((*wanted)).len && ({ bool sce_seam_proof_same0 = true; for (size_t sce_seam_proof_i0 = 0; sce_seam_proof_i0 < ((*world).classes).len; ++sce_seam_proof_i0) { sce_seam_proof_same0 = sce_seam_proof_same0 && sce_seam_proof_same_bytes(sce_seam_proof_text((((*world).classes).items[sce_seam_proof_i0]).data, sizeof ((((*world).classes).items[sce_seam_proof_i0]).data) - 1u), sce_seam_proof_text((((*wanted)).items[sce_seam_proof_i0]).data, sizeof ((((*wanted)).items[sce_seam_proof_i0]).data) - 1u)); } sce_seam_proof_same0; }))",
            "__CPROVER_assume(((!(result).present) || (({ __CPROVER_assert((result).present, \"the value of a value that may be absent is read where it is present\"); ((__int128)((result).value)); }) > ((__int128)0ULL))));",
            // The operation: its arguments and the state it starts from.
            "    inquiry_uint16_list_4_t codes;\n    __CPROVER_assume(((codes).len <= 4u));",
            "(!(before.last).present || ((before.last).value == TX_RESULT_SENT || (before.last).value == TX_RESULT_DROPPED))",
            "__CPROVER_assume(((before.marks).len <= 4u));",
            "__CPROVER_assume(((((age).present) ? (((__int128)((age).value))) : (((__int128)60ULL))) >= ((__int128)1ULL)));",
            "__CPROVER_assume(((((__int128)(codes).len) > ((__int128)0ULL)) && (((__int128)((*({ size_t sce_seam_proof_at = (size_t)(((__int128)0ULL)); __CPROVER_assert(sce_seam_proof_at < (codes).len, \"an element of a list is read within its count\"); &(codes).items[sce_seam_proof_at]; })))) > ((__int128)0ULL))));",
            "sce_optional_uint16_t result = inquiry_begin(&body, &world, age, &wanted, &codes);",
            // What it is held to.
            "__CPROVER_assert((((after.marks).len == (codes).len && ({ bool sce_seam_proof_same0 = true; for (size_t sce_seam_proof_i0 = 0; sce_seam_proof_i0 < (after.marks).len; ++sce_seam_proof_i0) { sce_seam_proof_same0 = sce_seam_proof_same0 && (((__int128)((after.marks).items[sce_seam_proof_i0])) == ((__int128)((codes).items[sce_seam_proof_i0]))); } sce_seam_proof_same0; })) && ((after.limit).present && (((__int128)((after.limit).value)) == ((__int128)3ULL)))), \"the operation `begin` ensures `marks === codes && limit === 3`\");",
            "__CPROVER_assert(((!(after.last).present) || ((after.last).present && ((after.last).value == TX_RESULT_SENT))), \"the operation `begin` ensures `last === null || last === tx_result.sent`\");",
            "__CPROVER_assert(((after.limit).present == (before.limit).present && (!(after.limit).present || (((__int128)((after.limit).value)) == ((__int128)((before.limit).value))))), \"the operation `begin` leaves `limit` as it was\");",
            // A text and a byte string that may be absent: what the body
            // hands the world call, what the call chooses and assumes.
            "sce_optional_string_8_t inquiry_world_note(inquiry_world_t *world, const sce_optional_string_8_t *given, const sce_optional_bytes_4_t *seal) {",
            "__CPROVER_assert((!((*given)).present || sce_seam_proof_text_holds((((*given)).value).data, sizeof ((((*given)).value).data) - 1u)), \"the body hands the world call `note` a value of its type as `given`\");",
            "__CPROVER_assert((!((*seal)).present || ((((*seal)).value).len <= 4u)), \"the body hands the world call `note` a value of its type as `seal`\");",
            "        sce_optional_string_8_t chosen;\n        __CPROVER_assume((!(chosen).present || sce_seam_proof_text_holds(((chosen).value).data, sizeof (((chosen).value).data) - 1u)));\n        world->label = chosen;",
            "    sce_optional_string_8_t result;\n    __CPROVER_assume((!(result).present || sce_seam_proof_text_holds(((result).value).data, sizeof (((result).value).data) - 1u)));",
            "__CPROVER_assume((((*world).label).present == ((*given)).present && (!((*world).label).present || sce_seam_proof_same_bytes(sce_seam_proof_text((((*world).label).value).data, sizeof ((((*world).label).value).data) - 1u), sce_seam_proof_text((((*given)).value).data, sizeof ((((*given)).value).data) - 1u)))));",
            // The operation: its arguments, what it is handed, what it is
            // held to.
            "__CPROVER_assume((!(world.label).present || sce_seam_proof_text_holds(((world.label).value).data, sizeof (((world.label).value).data) - 1u)));",
            "    sce_optional_string_8_t given;\n    __CPROVER_assume((!(given).present || sce_seam_proof_text_holds(((given).value).data, sizeof (((given).value).data) - 1u)));",
            "    sce_optional_bytes_4_t seal;\n    __CPROVER_assume((!(seal).present || (((seal).value).len <= 4u)));",
            "__CPROVER_assume(((!(given).present) || (((__int128)(({ __CPROVER_assert((given).present, \"the value of a value that may be absent is read where it is present\"); sce_seam_proof_text(((given).value).data, sizeof (((given).value).data) - 1u); })).len) > ((__int128)0ULL))));",
            "__CPROVER_assume((((__int128)((((given).present) ? (sce_seam_proof_text(((given).value).data, sizeof (((given).value).data) - 1u)) : (sce_seam_proof_text((fallback).data, sizeof ((fallback).data) - 1u)))).len) <= ((__int128)8ULL)));",
            "sce_optional_string_8_t result = inquiry_tag(&body, &world, &given, &seal, &fallback);",
            "__CPROVER_assert((!(result).present || sce_seam_proof_text_holds(((result).value).data, sizeof (((result).value).data) - 1u)), \"the operation `tag` answers a value of its type\");",
            "__CPROVER_assert(((world.label).present == (given).present && (!(world.label).present || sce_seam_proof_same_bytes(sce_seam_proof_text(((world.label).value).data, sizeof (((world.label).value).data) - 1u), sce_seam_proof_text(((given).value).data, sizeof (((given).value).data) - 1u)))), \"the operation `tag` ensures `world.label === given`\");",
            "sce_seam_proof_same_bytes(({ __CPROVER_assert((result).present, \"the value of a value that may be absent is read where it is present\"); sce_seam_proof_text(((result).value).data, sizeof (((result).value).data) - 1u); }), sce_seam_proof_text((fallback).data, sizeof ((fallback).data) - 1u))",
        ],
    );
    assert_eq!(
        functions(&written),
        [
            ("sce_seam_proof_operation_begin", "step begin"),
            ("sce_seam_proof_operation_tag", "step tag")
        ]
    );
    assert_eq!(written.unwind, 10);
}

/// A fixed array holds exactly its count and a list of a count at most its
/// bound, two structs in C11, the one with no count: a clause that compares
/// one with the other is refused by name, never written as a comparison of
/// one struct's elements with another's. Turns red if the translation in
/// `seam_contract` writes `c_equal` of the two shapes.
#[test]
fn a_fixed_array_compared_with_a_list_of_a_count_is_refused_by_name() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("mixed.scxml");
    std::fs::write(
        &path,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="mixed">
  <sce:state>
    <sce:field name="marks" type="list&lt;uint8&gt;[3..3]" initial="0,0,0"/>
  </sce:state>
  <sce:operation name="put">
    <sce:param name="codes" type="list&lt;uint8&gt;[3]"/>
    <sce:modifies field="marks"/>
    <sce:ensure cond="marks === codes"/>
  </sce:operation>
</scxml>
"#,
    )
    .expect("write the seam");
    let why = match harness(&path, &target("mixed.h", "mixed.c")) {
        Ok(written) => panic!("a harness of the comparison:\n{}", written.text),
        Err(why) => why,
    };
    assert!(
        why.contains("the comparison of a fixed array with a list of a count"),
        "{why}"
    );
}
