// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Kani harness of an implementation of a seam is written from the seam's
//! contracts (docs/adr/0170, D3 and D4, and the amendment of order step 3,
//! items 1 and 3 to 7).
//!
//! # What is held
//!
//! - The world asserts each call's precondition, chooses the result and the
//!   fields its frame lists, and assumes the postcondition, each name
//!   read where its place puts it: an integer as `i128`, a byte string as its
//!   bytes, `old(e)` as the snapshot before the call.
//! - The init starts from the world's initial state and holds a success to
//!   `inv` and the initial abstract state, a failure to a declared one, and
//!   both to the postcondition and the world's frame.
//! - Each operation starts from any state `inv` admits, any world state and
//!   any arguments under its precondition, and is held to `inv`, its
//!   postcondition and the frame of the fields it does not list; each variant
//!   of an enumerated result is covered.
//! - The body is written of any value of each field, named, positional or
//!   none, and the unwinding bound is one past the largest loop of the body or
//!   length of a value of the seam.
//! - A name of the harness that a name of the seam's unit or a parameter would
//!   take is refused by name.
//! - An operation that answers a record (the fixture `answer`, docs/adr/0170,
//!   the amendment in order step 5) is held to a postcondition that reads the
//!   record field by field, and each variant of each enumerated field of it is
//!   covered.
//! - Above a seam (the fixture `transport`, over `link_tx`), the world holds
//!   the checked caller of the seam below over a stub that answers each of its
//!   operations within its contract, starts it as its init leaves it, and the
//!   proof holds the state below to the contracts above and to the frame.

use std::path::{Path, PathBuf};

use sce_build::forge::generator::{BodyFields, HarnessTarget};
use sce_build::{seam_harness_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// An implementation at `crate::generated::<seam>` of the type `body`.
fn target(seam: &str, body: &str, fields: BodyFields, body_loop_bound: u64) -> HarnessTarget {
    HarnessTarget {
        interface: format!("crate::generated::{seam}"),
        body: body.to_string(),
        fields,
        body_loop_bound,
    }
}

/// The harness of `target` for the seam at `path`, or the refusal.
fn harness(path: &Path, target: &HarnessTarget) -> Result<String, String> {
    seam_harness_file(path, &[], &ForgeCompileOptions::default(), target)
        .map_err(|e| e.error.to_string())
        .map(|written| written.expect("the document is a seam"))
}

/// The standard library's seam, the example docs/adr/0170 writes.
fn link_tx() -> PathBuf {
    repo_root().join("stdlib/link/link_tx.scxml")
}

/// The fixture of every form a seam's interface writes.
fn every_form() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/every_form.scxml")
}

/// Assert that `text` holds each of `lines`.
fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

/// The seam `probe` of `body` in a directory of its own, importing the two
/// standard enumerations a case may name; the directory lives as long as the
/// path is read.
fn probe(name: &str, body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(
        &path,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="{name}">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
{body}
</scxml>
"#
        ),
    )
    .expect("write the seam");
    (dir, path)
}

#[test]
fn the_world_of_link_tx_assumes_what_transmit_ensures() {
    let written = harness(
        &link_tx(),
        &target(
            "link_tx",
            "CopyingLinkTx",
            BodyFields::Named(vec!["staged".into()]),
            0,
        ),
    )
    .expect("link_tx has a harness");
    holds(
        &written,
        &[
            "use crate::generated::link_tx::*;",
            "use crate::generated::tx_result;",
            "use crate::generated::init_outcome;",
            "impl LinkTxWorld for HarnessWorld {",
            "    type FrameBuffer = FrameBufferHandle;",
            "    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> tx_result::TxResult {",
            "        let old = self.state.clone();",
            "        self.state.sent = Any::any();",
            "        let result: tx_result::TxResult = Any::any();",
            "        kani::assume((if (result == tx_result::TxResult::Sent) { \
             (self.state.sent.as_slice() == bytes.as_slice()) } else { \
             (self.state.sent.as_slice() == old.sent.as_slice()) }));",
            "impl Any for tx_result::TxResult {",
            "            tx_result::TxResult::Dropped,",
            "pub struct FrameBufferHandle(u32);",
            "            sent: LinkTxBytesFrameMax::new(),",
            // The count of the frames sent: chosen by the call, one more on
            // `sent` and as it was on `dropped`.
            "        self.state.frames = Any::any();",
            "        kani::assume((if (result == tx_result::TxResult::Sent) { \
             ((self.state.frames as i128) == ((old.frames as i128) + 1i128)) } else { \
             ((self.state.frames as i128) == (old.frames as i128)) }));",
        ],
    );
}

#[test]
fn the_init_of_link_tx_is_held_to_the_initial_state_and_the_world_s_frame() {
    let written = harness(
        &link_tx(),
        &target(
            "link_tx",
            "CopyingLinkTx",
            BodyFields::Named(vec!["staged".into()]),
            0,
        ),
    )
    .expect("link_tx has a harness");
    holds(
        &written,
        &[
            "#[kani::proof]\n#[kani::unwind(65)]\nfn init() {",
            "        state: HarnessWorldState::initial(),",
            "    kani::cover!(true, \"init reached\");",
            "    let (body, result) = match <Body as LinkTx<W>>::init(&mut world) {",
            "        Ok(body) => (Some(body), init_outcome::InitOutcome::Ready),",
            "            assert!(matches!(result, init_outcome::InitOutcome::Refused), \
             \"the init fails with a failure it declares\");",
            "    assert!(world.state.sent == world_before.sent, \
             \"the init leaves `sent` as it was\");",
            "        kani::cover!(true, \"init succeeds\");",
            "            <Body as LinkTxAbstraction>::abstract_state(&body) == LinkTxState::initial(),",
        ],
    );
}

#[test]
fn the_operation_of_link_tx_starts_from_any_state_inv_admits() {
    let written = harness(
        &link_tx(),
        &target(
            "link_tx",
            "CopyingLinkTx",
            BodyFields::Named(vec!["staged".into()]),
            0,
        ),
    )
    .expect("link_tx has a harness");
    holds(
        &written,
        &[
            "type Body = super::CopyingLinkTx;",
            "    Body { staged: Any::any() }",
            "fn operation_tx() {",
            "    let mut world = HarnessWorld { state: Any::any(), functions: HarnessFunctions::default() };",
            "    kani::assume(<Body as LinkTxAbstraction>::invariant(&body));",
            "    let before = <Body as LinkTxAbstraction>::abstract_state(&body);",
            "    let frame: LinkTxBytesFrameMax = Any::any();",
            "    kani::assume(before.open);",
            "    kani::cover!(true, \"tx reached\");",
            "    let result = <Body as LinkTx<W>>::tx(&mut body, &mut world, &frame);",
            "    assert!(<Body as LinkTxAbstraction>::invariant(&body), \
             \"the operation `tx` keeps the invariant\");",
            "    let after = <Body as LinkTxAbstraction>::abstract_state(&body);",
            "    assert!((if (result == tx_result::TxResult::Sent) { \
             (world.state.sent.as_slice() == frame.as_slice()) } else { \
             (world.state.sent.as_slice() == world_before.sent.as_slice()) }), ",
            "    assert!((if (result == tx_result::TxResult::Sent) { \
             ((world.state.frames as i128) == ((world_before.frames as i128) + 1i128)) } else { \
             ((world.state.frames as i128) == (world_before.frames as i128)) }), ",
            "    assert!(after.open == before.open, \
             \"the operation `tx` leaves `open` as it was\");",
            "    kani::cover!(result == tx_result::TxResult::Sent, \"tx answers `sent`\");",
            "    kani::cover!(result == tx_result::TxResult::Dropped, \"tx answers `dropped`\");",
        ],
    );
    for named in ["sent", "frames"] {
        assert!(
            !written.contains(&format!(
                "world.state.{named} == world_before.{named}, \"the operation"
            )),
            "tx lists world.{named}, so its frame leaves it out:\n{written}"
        );
    }
}

#[test]
fn every_form_reads_each_name_where_its_place_puts_it() {
    let written = harness(
        &every_form(),
        &target("every_form", "Body0", BodyFields::Tuple(2), 0),
    )
    .expect("every_form has a harness");
    holds(
        &written,
        &[
            "    fn borrow(&mut self) -> Option<Self::FrameBuffer> {",
            "        self.state.lent = Any::any();",
            "        let result: Option<Self::FrameBuffer> = Any::any();",
            "        kani::assume(((self.state.lent as i128) >= (old.lent as i128)));",
            "    fn release(&mut self, buffer: Self::FrameBuffer) {",
            "        assert!(((self.state.lent as i128) > 0i128), \
             \"the world call `release` requires `lent > 0`\");",
            "        kani::assume((((self.state.lent as i128) + 1i128) == (old.lent as i128)));",
            "    let budget: u32 = Any::any();",
            "    kani::assume(((budget as i128) > 0i128));",
            "match <Body as EveryForm<W>>::init(&mut world, budget) {",
            "    assert!((if (result == init_outcome::InitOutcome::Ready) { \
             ((world.state.lent as i128) == 0i128) } else { true }), ",
            "    kani::assume((before.open && ((frame.as_slice().len() as i128) > 2i128)));",
            "((&world.state.sent.as_slice()[(0i128) as usize..(2i128) as usize]) == \
             (&frame.as_slice()[(0i128) as usize..(2i128) as usize]))",
            "    assert!(((after.last == result) && \
             ((after.count as i128) == ((before.count as i128) + 1i128))), ",
            "    assert!(after.marks == before.marks, ",
            "    assert!(world.state.lent == world_before.lent, ",
            "    <Body as EveryForm<W>>::close(&mut body, &mut world);",
            "    assert!((!after.open), ",
            "    Body { 0: Any::any(), 1: Any::any() }",
            "#[kani::unwind(17)]",
        ],
    );
}

#[test]
fn the_unwinding_bound_is_one_past_the_largest_loop() {
    let longer = harness(
        &link_tx(),
        &target("link_tx", "BlockingLinkTx", BodyFields::Unit, 100),
    )
    .expect("link_tx has a harness");
    holds(&longer, &["#[kani::unwind(101)]", "    Body {}"]);
    assert!(!longer.contains("#[kani::unwind(65)]"), "{longer}");
    let shorter = harness(
        &link_tx(),
        &target("link_tx", "BlockingLinkTx", BodyFields::Unit, 3),
    )
    .expect("link_tx has a harness");
    holds(&shorter, &["#[kani::unwind(65)]"]);
}

/// A fixed array of integers is compared whole by `raw_eq`, which Kani
/// unrolls as a loop over its bytes, so the unwinding bound counts its bytes:
/// the four `uint64` generations `link_lend`'s state holds are 32 bytes,
/// unwound to 33, and a probe's three `uint16` are 6, unwound to 7. Turns red
/// if `lengths` counts a fixed array by its elements again (`bytewise_width`
/// in `forge::generator::seam_harness`), which leaves every harness that
/// compares the array whole (the init's, and each frame that keeps it) short
/// of its unwinding.
#[test]
fn the_unwinding_bound_counts_the_bytes_of_an_array_of_integers() {
    let lend = harness(
        &repo_root().join("stdlib/link/link_lend.scxml"),
        &target(
            "link_lend",
            "LoopbackLinkLend",
            BodyFields::Named(vec![
                "busy".into(),
                "first".into(),
                "slots".into(),
                "generations".into(),
            ]),
            0,
        ),
    )
    .expect("link_lend has a harness");
    holds(&lend, &["#[kani::unwind(33)]"]);
    assert!(!lend.contains("#[kani::unwind(5)]"), "{lend}");
    let (_dir, path) = probe(
        "wide",
        r#"  <sce:state>
    <sce:field name="marks" type="list&lt;uint16&gt;[3..3]" initial="0,0,0"/>
  </sce:state>
  <sce:operation name="tick"/>"#,
    );
    let wide =
        harness(&path, &target("wide", "Wide", BodyFields::Unit, 0)).expect("wide has a harness");
    holds(&wide, &["#[kani::unwind(7)]"]);
}

#[test]
fn a_seam_of_no_init_and_no_state_has_neither_harness_part() {
    let (_dir, path) = probe(
        "probe",
        r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
  </sce:operation>"#,
    );
    let written =
        harness(&path, &target("probe", "P", BodyFields::Unit, 0)).expect("probe has a harness");
    for absent in ["fn init()", "abstract_state", "let before", "let after"] {
        assert!(!written.contains(absent), "{absent}:\n{written}");
    }
    holds(
        &written,
        &[
            "fn operation_tx() {",
            "    kani::assume(<Body as ProbeAbstraction>::invariant(&body));",
            "#[kani::unwind(9)]",
        ],
    );
}

#[test]
fn a_seam_whose_unit_takes_a_name_of_the_harness_is_refused() {
    let (_dir, path) = probe("harness", r#"  <sce:operation name="tx"/>"#);
    let why = harness(&path, &target("harness", "H", BodyFields::Unit, 0))
        .expect_err("HarnessWorld is the seam's trait and the harness's world");
    assert!(
        why.contains("seam 'harness'")
            && why.contains(
                "`HarnessWorld` of the seam's unit and the harness's world are both \
                 `HarnessWorld` in Rust"
            ),
        "{why}"
    );
}

#[test]
fn a_parameter_a_harness_local_takes_is_refused() {
    let (_dir, path) = probe(
        "probe",
        r#"  <sce:operation name="tx">
    <sce:param name="before" type="uint8"/>
  </sce:operation>"#,
    );
    let why = harness(&path, &target("probe", "P", BodyFields::Unit, 0))
        .expect_err("before is the harness's abstract state before the call");
    assert!(
        why.contains(
            "the harness's abstract state before the call and the parameter `before` of \
             the operation `tx` are both `before` in Rust"
        ),
        "{why}"
    );
}

/// The frame is the list each element declares (docs/adr/0170, the amendment
/// "the frame is stated", item 3), not the fields its postconditions name: the
/// world call `note` reads `sent` after the call and lists nothing, so the
/// world chooses no field of it; `peek` reads `count` after the call and
/// lists nothing, so its proof holds `count` to its value before; and `take`,
/// which lists `count` and names it only inside `old`, is held to no frame of
/// it. Turns red if a reader infers the frame from the postconditions again
/// (`call.frame()` in `seam_world::WorldCall`, or `op.frame()` in
/// `seam_harness`, given way to the fields the clauses name).
#[test]
fn the_world_and_the_proof_read_the_frame_each_element_declares() {
    let (_dir, path) = probe(
        "framed",
        r#"  <sce:world>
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
  </sce:operation>"#,
    );
    let written = harness(&path, &target("framed", "Framed", BodyFields::Unit, 0))
        .unwrap_or_else(|why| panic!("{why}"));
    holds(
        &written,
        &[
            "    fn note(&mut self) -> u8 {",
            "    assert!(after.count == before.count, \
             \"the operation `peek` leaves `count` as it was\");",
        ],
    );
    for absent in [
        "self.state.sent = Any::any();",
        "\"the operation `take` leaves `count` as it was\"",
    ] {
        assert!(!written.contains(absent), "`{absent}` in:\n{written}");
    }
}

/// The fixture of a seam written above another: the standard library's
/// `link_tx` below it, imported as `link`.
fn transport() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml")
}

/// The harness of a body above a seam holds the seam below as the world of
/// the body holds it, its checked caller, over a stub that answers each
/// operation below within its contract: it asserts the precondition, chooses
/// the result and the fields its frame lists, and assumes the
/// postcondition (docs/adr/0170, the amendment for the first seam written
/// above another, item 2).
#[test]
fn the_world_above_a_seam_answers_each_operation_below_by_its_contract() {
    let written = harness(
        &transport(),
        &target("transport", "Sender", BodyFields::Unit, 0),
    )
    .expect("transport has a harness");
    holds(
        &written,
        &[
            "use crate::generated::transport::*;",
            "use crate::generated::link_tx;",
            "pub struct BelowLink {",
            "    pub open: bool,",
            "    pub world: BelowLinkWorld,",
            "pub struct BelowLinkWorld {",
            "    pub sent: link_tx::LinkTxBytesFrameMax,",
            "            sent: link_tx::LinkTxBytesFrameMax::new(),",
            "            open: true,",
            "        let result: init_outcome::InitOutcome = init_outcome::InitOutcome::Ready;",
            "pub struct BelowLinkUnused;",
            "impl link_tx::LinkTxWorld for BelowLinkUnused {",
            "    type FrameBuffer = ();",
            "    fn transmit(&mut self, bytes: &link_tx::LinkTxBytesFrameMax) -> tx_result::TxResult {",
            "impl link_tx::LinkTx<BelowLinkUnused> for BelowLink {",
            "    fn init(world: &mut BelowLinkUnused) -> Result<Self, init_outcome::InitOutcome> {",
            "    fn tx(&mut self, world: &mut BelowLinkUnused, frame: &link_tx::LinkTxBytesFrameMax) \
             -> tx_result::TxResult {",
            "        assert!(self.open, \"the operation `tx` of the seam below `link` requires `open`\");",
            "        let old = self.clone();",
            "        self.world.sent = Any::any();",
            "        kani::assume((if (result == tx_result::TxResult::Sent) { \
             (self.world.sent.as_slice() == frame.as_slice()) } else { \
             (self.world.sent.as_slice() == old.world.sent.as_slice()) }));",
            "        self.world.frames = Any::any();",
            "        kani::assume((if (result == tx_result::TxResult::Sent) { \
             ((self.world.frames as i128) == ((old.world.frames as i128) + 1i128)) } else { \
             ((self.world.frames as i128) == (old.world.frames as i128)) }));",
        ],
    );
}

/// The world above holds the checked caller of the seam below and answers it
/// by the accessor of its trait; a proof reads the state below before and
/// after the call, holds a contract above to it, and holds each field below
/// that the frame above does not list to the frame.
#[test]
fn the_harness_of_a_body_above_calls_the_seam_below_through_its_contract() {
    let written = harness(
        &transport(),
        &target("transport", "Sender", BodyFields::Unit, 0),
    )
    .expect("transport has a harness");
    holds(
        &written,
        &[
            "    pub link: link_tx::LinkTxCaller<BelowLink, BelowLinkUnused, fn() -> u64>,",
            "    fn link(&mut self) -> &mut dyn link_tx::LinkTxCalls {",
            "        &mut self.link",
            "fn any_clock() -> u64 {",
            "pub struct HarnessBelow {",
            "    pub link: BelowLink,",
            "            link: self.link.body().clone(),",
            "        link: link_tx::LinkTxCaller::new(BelowLink::initial(), BelowLinkUnused, \
             any_clock as fn() -> u64),",
            "        link: link_tx::LinkTxCaller::new(BelowLink::any(), BelowLinkUnused, \
             any_clock as fn() -> u64),",
            "    let below_before = world.below();",
            "    let below_after = world.below();",
            "    kani::assume((before.ready && below_before.link.open));",
            "    assert!((if (result == tx_result::TxResult::Sent) { \
             (below_after.link.world.sent.as_slice() == frame.as_slice()) } else { \
             (below_after.link.world.sent.as_slice() == \
             below_before.link.world.sent.as_slice()) }), ",
            "    assert!(below_after.link.open == below_before.link.open, \
             \"the operation `send` leaves `world.link.open` as it was\");",
            "    assert!(below_after.link.world.sent == below_before.link.world.sent, \
             \"the operation `start` leaves `world.link.world.sent` as it was\");",
            "    assert!(below_after.link.open == below_before.link.open, \
             \"the init leaves `world.link.open` as it was\");",
            "    assert!((if (result == tx_result::TxResult::Sent) { \
             ((below_after.link.world.frames as i128) == \
             ((below_before.link.world.frames as i128) + 1i128)) } else { \
             ((below_after.link.world.frames as i128) == \
             (below_before.link.world.frames as i128)) }), ",
            "    assert!(below_after.link.world.frames == below_before.link.world.frames, \
             \"the operation `start` leaves `world.link.world.frames` as it was\");",
            "#[kani::unwind(65)]",
        ],
    );
    for named in ["sent", "frames"] {
        assert!(
            !written.contains(&format!(
                "\"the operation `send` leaves `world.link.world.{named}` as it was\""
            )),
            "send lists world.link.world.{named}, so its frame leaves it out:\n{written}"
        );
    }
}

/// The frame of `transport` and the frame of `link_tx` below it are bounded
/// by one name, `frame_max` (docs/adr/0170, the amendment for the first seam
/// written above another, item 4): the harness of a body above, written where
/// the deployment gives it 2048, holds the frame it is handed, the bytes the
/// world below last sent and the frame it hands below by the types named by
/// that limit, now of 2048 bytes, and unwinds one past them. Turns red if
/// `link_tx`'s frame is written as a number again, which leaves the state
/// below at `LinkTxBytes64`, or if a type is named by its number.
#[test]
fn the_harness_above_holds_the_frame_below_at_the_bound_the_deployment_gives() {
    let _limits = sce_build::limits::scope(
        &sce_build::limits::Limits::parse(["frame_max=2048"]).expect("a limit"),
    );
    let written = harness(
        &transport(),
        &target("transport", "Sender", BodyFields::Unit, 0),
    )
    .expect("transport has a harness");
    holds(
        &written,
        &[
            "    pub sent: link_tx::LinkTxBytesFrameMax,",
            "            sent: link_tx::LinkTxBytesFrameMax::new(),",
            "    fn tx(&mut self, world: &mut BelowLinkUnused, frame: &link_tx::LinkTxBytesFrameMax) \
             -> tx_result::TxResult {",
            "    let frame: TransportBytesFrameMax = Any::any();",
            "#[kani::unwind(2049)]",
        ],
    );
    for numbered in ["Bytes64", "Bytes2048", "#[kani::unwind(65)]"] {
        assert!(
            !written.contains(numbered),
            "`{numbered}` under frame_max=2048:\n{written}"
        );
    }
}

/// An operation that answers a record is held to its postcondition read field
/// by field, `result.<field>`, and each variant of the record's enumerated
/// field is covered, as each variant of an enumerated result is. Turns red if
/// the harness reads the result whole (`Shape::of_result` in
/// `seam_contract`), or covers no variant of a record's field (the record
/// arm of the covers in `render_seam_harness_rust`).
#[test]
fn an_operation_that_answers_a_record_is_held_and_covered_field_by_field() {
    let (dir, path) = probe(
        "tally",
        r#"  <sce:import kind="event-schema" src="answer.scxml" as="answer"/>
  <sce:state>
    <sce:field name="count" type="uint32" initial="0"/>
  </sce:state>
  <sce:operation name="tally" result="record:answer">
    <sce:ensure cond="result.count &lt;= 9"/>
  </sce:operation>"#,
    );
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/answer.scxml"),
        dir.path().join("answer.scxml"),
    )
    .expect("copy the record");
    let written = harness(
        &path,
        &target("tally", "Tally", BodyFields::Named(vec!["count".into()]), 0),
    )
    .unwrap_or_else(|why| panic!("{why}"));
    holds(
        &written,
        &[
            "fn operation_tally() {",
            "    assert!(((result.count as i128) <= 9i128), ",
            "    kani::cover!(result.outcome == tx_result::TxResult::Sent, \
             \"tally answers `outcome` `sent`\");",
            "    kani::cover!(result.outcome == tx_result::TxResult::Dropped, \
             \"tally answers `outcome` `dropped`\");",
        ],
    );
}
