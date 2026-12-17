// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The simulated world of a seam is written from the seam's contracts
//! (docs/adr/0178, D6), read as the Kani harness's world reads them.
//!
//! # What is held
//!
//! - A world call asserts its precondition as the harness's world asserts it,
//!   tries each result and each value of the fields its frame lists,
//!   and keeps the answers the postcondition the harness assumes holds of: one
//!   reading of the call, two printers.
//! - The values it tries are the contract module's (`IntValues`,
//!   `ByteValues`, `MaxBytesLength`), each candidate beside the call's
//!   arguments and the world state's fields before the call of its type, and
//!   beside each term the postcondition equates it to, an integer reckoned in
//!   the integers and kept where it fits the type; a field its frame does not
//!   list keeps its value. That a world that counts answers its
//!   success call after call is held where the world is compiled
//!   (`backends/rust/world`,
//!   a_simulated_world_answers_what_its_contract_admits_call_after_call).
//! - A handle result is a fresh handle the world numbers, or none where it is
//!   optional; an answer is written as `{"result": .., "<field>": ..}`, the
//!   fields in the order the document declares them, and the host is handed
//!   the contract module, the call and the texts of the answers.
//! - A seam with a seam below it, and a parameter that takes a name of the
//!   world's own, are refused by name.
//! - A value that may be absent is tried at no value and at each value of the
//!   domain of the one it holds, and a list of a count at the lists the
//!   contract module explores, of lengths up to `MaxListLength` and its bound
//!   over its element's domain, and each value a call chooses at what the
//!   lists among its arguments and the world state before it hold besides
//!   (docs/adr/0170, the amendment for a value that may be absent).

use std::path::{Path, PathBuf};

use sce_build::forge::generator::{BodyFields, HarnessTarget};
use sce_build::{seam_harness_file, seam_sim_world_file, seam_sim_world_name, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The simulated world of the seam at `path`, or the refusal.
fn sim_world(path: &Path) -> Result<String, String> {
    seam_sim_world_file(path, &[], &ForgeCompileOptions::default())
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

/// The seam `probe` of `body` in a directory of its own; the directory lives
/// as long as the path is read.
fn probe(body: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("probe.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="probe">
{body}
</scxml>
"#
        ),
    )
    .expect("write the seam");
    (dir, path)
}

/// Red if the simulated world reads `transmit` otherwise than the harness's
/// world does: its postcondition is the conjunction of the conditions the
/// harness assumes, translated once (`seam_world`), and its precondition and
/// the fields its frame lists are the harness's too; or if `frames` is not tried at the
/// count one above the last, which its postcondition equates it to.
#[test]
fn the_simulated_world_of_link_tx_keeps_the_answers_the_harness_assumes() {
    let simulated = sim_world(&link_tx()).expect("link_tx has a simulated world");
    let harness = seam_harness_file(
        &link_tx(),
        &[],
        &ForgeCompileOptions::default(),
        &HarnessTarget {
            interface: "crate::generated::link_tx".to_string(),
            body: "CopyingLinkTx".to_string(),
            fields: BodyFields::Named(vec!["staged".into()]),
            body_loop_bound: 0,
        },
    )
    .map_err(|e| e.error.to_string())
    .expect("link_tx has a harness")
    .expect("link_tx is a seam");
    // The harness's world's `transmit`, up to the end of its body.
    let transmit = harness
        .split_once("for HarnessWorld {")
        .and_then(|(_, world)| world.split_once("    fn transmit("))
        .and_then(|(_, call)| call.split_once("\n    }\n"))
        .map(|(body, _)| body)
        .expect("the harness's world calls transmit");
    let assumed: Vec<&str> = transmit
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("kani::assume(")
                .and_then(|rest| rest.strip_suffix(");"))
        })
        .collect();
    assert_eq!(
        assumed.len(),
        2,
        "the harness's world assumes each clause transmit ensures:\n{transmit}"
    );
    let kept = format!(
        "        if {} {{",
        assumed
            .iter()
            .map(|condition| format!("({condition})"))
            .collect::<Vec<_>>()
            .join(" && ")
    );
    holds(&simulated, &[kept.as_str()]);
    holds(
        &simulated,
        &[
            "use super::link_tx::*;",
            "use super::tx_result;",
            "pub const SIM_MODULE: &str = \"LinkTx\";",
            "pub const SIM_INT_VALUES: [i128; 3] = [-1, 0, 1];",
            "pub const SIM_BYTE_VALUES: [u8; 2] = [0, 1];",
            "pub const SIM_MAX_BYTES_LENGTH: usize = 2;",
            "pub struct LinkTxSimWorldState {",
            "    pub sent: LinkTxBytesFrameMax,",
            "    pub frames: u64,",
            "            sent: LinkTxBytesFrameMax::new(),",
            "            frames: 0,",
            "impl<C> LinkTxWorld for LinkTxSimWorld<C>",
            "    type FrameBuffer = FrameBufferHandle;",
            "    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> tx_result::TxResult {",
            "        let old = self.state.clone();",
            "        for result in sim_among::<tx_result::TxResult>(&[]) {",
            "        for chosen_sent in sim_among::<LinkTxBytesFrameMax>(&[Some(bytes.clone()), \
             Some(old.sent.clone())]) {",
            "        self.state.sent = chosen_sent;",
            "        for chosen_frames in sim_among::<u64>(&[Some(old.frames.clone()), \
             <u64>::try_from(((old.frames as i128) + 1i128)).ok()]) {",
            "        self.state.frames = chosen_frames;",
            r#"            text.push_str("\"result\": ");"#,
            "            SimAnswer::write(&result, &mut text);",
            r#"            text.push_str(", \"sent\": ");"#,
            "            SimAnswer::write(&self.state.sent, &mut text);",
            r#"            text.push_str(", \"frames\": ");"#,
            "            SimAnswer::write(&self.state.frames, &mut text);",
            "            answers.push((text, result.clone(), self.state.clone()));",
            "        let at = (self.choose)(SIM_MODULE, \"transmit\", &offered);",
            "        self.state = answer.2;",
            "        answer.1",
        ],
    );
    assert!(
        !simulated.contains("self.handles += 1;"),
        "transmit gives no handle:\n{simulated}"
    );
}

/// Red if a precondition is not asserted as the harness asserts it, a field
/// the frame lists is not chosen, an integer the seam's initial values
/// write is not tried, a term the postcondition equates a field to with a
/// number moved across (`lent + 1 === old(lent)`) is not tried, a handle
/// result is not a fresh one, or a call of no result writes one.
#[test]
fn every_form_is_answered_from_the_contract_module_s_values() {
    let simulated = sim_world(&every_form()).expect("every_form has a simulated world");
    holds(
        &simulated,
        &[
            "pub const SIM_INT_VALUES: [i128; 6] = [-3, -1, 0, 1, 2, 3];",
            "pub struct FrameBufferHandle(pub u64);",
            "    type FrameBuffer = FrameBufferHandle;",
            "    fn borrow(&mut self) -> Option<Self::FrameBuffer> {",
            "        for result in vec![None, Some(FrameBufferHandle(self.handles))] {",
            "        for chosen_lent in sim_among::<u8>(&[Some(old.lent.clone())]) {",
            "        for chosen_lent in sim_among::<u8>(&[Some(old.lent.clone()), \
             <u8>::try_from(((old.lent as i128) - 1i128)).ok()]) {",
            "        if (((self.state.lent as i128) >= (old.lent as i128))) {",
            "        self.handles += 1;",
            "    fn release(&mut self, buffer: Self::FrameBuffer) {",
            "        assert!(((self.state.lent as i128) > 0i128), \
             \"the world call `release` requires `lent > 0`\");",
            "        if ((((self.state.lent as i128) + 1i128) == (old.lent as i128))) {",
            r#"            text.push_str("\"lent\": ");"#,
            "            answers.push((text, (), self.state.clone()));",
        ],
    );
    // `release` lists `lent` alone: `sent` keeps its value, and no handle is
    // given.
    let release = simulated
        .split("    fn release(")
        .nth(1)
        .expect("the world call release");
    assert!(
        !release.contains("chosen_sent") && !release.contains("self.handles += 1;"),
        "{release}"
    );
}

/// A world call answers by changing only the fields its frame lists
/// (docs/adr/0170, the amendment "the frame is stated", item 3): `note` reads
/// `sent` after the call and lists nothing, so the simulated world tries no
/// value of `sent` and keeps it. Turns red if the world's call is read with a
/// frame inferred from its postcondition again (`call.frame()` in
/// `seam_world::world_calls`).
#[test]
fn a_world_call_changes_only_the_fields_its_frame_lists() {
    let (_dir, path) = probe(
        r#"  <sce:world>
    <sce:world-state>
      <sce:field name="sent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="note" result="uint8">
      <sce:ensure cond="result === sent"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
    );
    let simulated = sim_world(&path).expect("the probe has a simulated world");
    let note = simulated
        .split("    fn note(")
        .nth(1)
        .unwrap_or_else(|| panic!("no world call note in:\n{simulated}"));
    holds(note, &["        for result in sim_among::<u8>("]);
    assert!(
        !note.contains("chosen_sent") && !note.contains("self.state.sent = "),
        "{note}"
    );
}

/// Red if the simulated world's file is named otherwise than beside the
/// seam's own unit.
#[test]
fn the_simulated_world_is_written_beside_the_seam_s_unit() {
    assert_eq!(seam_sim_world_name("link_tx"), "link_tx_sim_world.rs");
    assert_eq!(seam_sim_world_name("LinkTx"), "link_tx_sim_world.rs");
}

/// Red if a seam above another is given a world that answers for the seam
/// below it, which its contract module is not.
#[test]
fn a_seam_with_a_seam_below_has_no_simulated_world() {
    let transport =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml");
    let why = sim_world(&transport).expect_err("transport is written above link_tx");
    assert!(
        why.contains("seam 'transport'")
            && why.contains("the seam below imported as `link` is a world of seams"),
        "{why}"
    );
}

/// Red if a parameter that a local of the simulated world takes is written
/// into a call, where it would be shadowed.
#[test]
fn a_parameter_a_local_of_the_simulated_world_takes_is_refused() {
    let (_dir, path) = probe(
        r#"  <sce:world>
    <sce:call name="put">
      <sce:param name="answers" type="uint8"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
    );
    let why = sim_world(&path).expect_err("answers is the simulated world's local");
    assert!(
        why.contains(
            "the simulated world's admitted answers and the parameter `answers` of the \
             world call `put` are both `answers` in Rust"
        ),
        "{why}"
    );
}

/// Red if a world call that answers a text is not answered from the texts the
/// contract module explores, the texts whose UTF-8 bytes are its byte strings,
/// if a text with U+0000, which no text holds (docs/adr/0087, section 2.3), is
/// among them, or if an argument of the same text type is not among the
/// answers tried.
#[test]
fn a_text_is_answered_from_the_byte_strings_the_contract_module_explores() {
    let (_dir, path) = probe(
        r#"  <sce:world>
    <sce:call name="echo" result="string[8]">
      <sce:param name="name" type="string[8]"/>
      <sce:ensure cond="len(result) &lt;= len(name)"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
    );
    let simulated = sim_world(&path).expect("a seam of a text has a simulated world");
    holds(
        &simulated,
        &[
            "impl<const N: usize> SimDomain for ::sce_rust_runtime::portable::SceString<N, ::sce_rust_runtime::portable::Inline> {",
            "            .filter(|bytes| !bytes.contains(&0))\n            \
             .filter_map(|bytes| core::str::from_utf8(bytes).ok())",
            "::sce_rust_runtime::json::push_escaped(out, self.as_str());",
            "Text8>(&[Some(name.clone())])",
        ],
    );
}

/// A value that may be absent and a list of a count in the simulated world
/// (docs/adr/0170, the amendment for a value that may be absent, item 5): the
/// first is tried at no value, then at each value of the domain of the one it
/// holds; the second at the lists of `sim_lists`, of lengths up to
/// `SIM_MAX_LIST_LENGTH` (the contract module's `MaxListLength`) and its bound
/// over its element's domain, through an `impl` written for its element; each
/// beside the arguments and the fields before the call of its type; and the
/// answers kept are those of the postcondition as the harness reads it. A
/// value a call chooses is tried too at each value a list among the call's
/// arguments and the world state before it holds, held where the value may be
/// absent: the domain of a text is the texts the contract module explores,
/// and an answer a contract holds to be one of the texts a caller listed is
/// none of them.
///
/// Red if `Units::composed` in `seam_world` names no element of a list or
/// leaves `optional_any` unset (the unit then has no `SimDomain` of either
/// and does not compile), if the template writes no `sim_lists`, if
/// `witnesses` tries neither the argument nor the field before the call, if
/// `held` tries no element of a list (the call `note` then admits no answer
/// but none where the list holds a text outside the domain), or if a call no
/// list reaches is written through `sim_among_held`.
#[test]
fn a_value_that_may_be_absent_and_a_list_of_a_count_are_tried_at_their_domains() {
    const WANTED: &str = "::sce_forge_runtime::portable::BoundedList<InquiryText8, 2, \
                          ::sce_forge_runtime::portable::Inline>";
    const OF_TEXTS: &str = "::sce_rust_runtime::portable::BoundedList<\
                            ::sce_rust_runtime::portable::SceString<8, \
                            ::sce_rust_runtime::portable::Inline>, N, \
                            ::sce_rust_runtime::portable::Inline>";
    const TRIED: &str = "&[Some(given.clone()), Some(old.label.clone())], \
                         &[old.classes.as_slice()].concat().into_iter().map(Some)\
                         .collect::<Vec<_>>()";
    let simulated =
        sim_world(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/inquiry.scxml"))
            .unwrap_or_else(|why| panic!("{why}"));
    let expected = [
        "pub const SIM_MAX_LIST_LENGTH: usize = 2;".to_string(),
        "fn sim_lists<T: Clone>(values: &[T], bound: usize) -> Vec<Vec<T>> {".to_string(),
        "impl<T: SimDomain> SimDomain for Option<T> {".to_string(),
        "            .chain(T::domain().into_iter().map(Some))".to_string(),
        format!("impl<const N: usize> SimAnswer for {OF_TEXTS} {{"),
        format!("impl<const N: usize> SimDomain for {OF_TEXTS} {{"),
        "    pub asked: Option<u32>,".to_string(),
        format!("    pub classes: {WANTED},"),
        "            asked: None,".to_string(),
        format!("            classes: <{WANTED}>::new(),"),
        format!("    fn ask(&mut self, age: Option<u32>, wanted: &{WANTED}) -> Option<u16> {{"),
        "        for result in sim_among::<Option<u16>>(&[]) {".to_string(),
        "        for chosen_asked in sim_among::<Option<u32>>(&[Some(age.clone()), \
         Some(old.asked.clone())]) {"
            .to_string(),
        format!(
            "        for chosen_classes in sim_among::<{WANTED}>(&[Some(wanted.clone()), \
             Some(old.classes.clone())]) {{"
        ),
        "(self.state.asked.map(|sce_v| sce_v as i128) == age.map(|sce_v| sce_v as i128))"
            .to_string(),
        "(self.state.classes.as_slice() == wanted.as_slice())".to_string(),
        // A text that may be absent: lent by reference, and tried at what the
        // list of texts before the call holds.
        "pub fn sim_among_held<T: SimDomain>(witnesses: &[Option<T>], held: &[T]) -> Vec<T> {"
            .to_string(),
        "    pub label: Option<InquiryText8>,".to_string(),
        "            label: None,".to_string(),
        "    fn note(&mut self, given: &Option<InquiryText8>, seal: &Option<InquiryBytes4>) \
         -> Option<InquiryText8> {"
            .to_string(),
        format!("        for result in sim_among_held::<Option<InquiryText8>>({TRIED}) {{"),
        format!("        for chosen_label in sim_among_held::<Option<InquiryText8>>({TRIED}) {{"),
        "(self.state.label.as_ref().map(|sce_v| sce_v.as_bytes()) == \
         given.as_ref().map(|sce_v| sce_v.as_bytes()))"
            .to_string(),
        "(seal.is_some() || result.is_none())".to_string(),
    ];
    for line in &expected {
        assert!(
            simulated.contains(line.as_str()),
            "missing `{line}` in:\n{simulated}"
        );
    }
}

/// A value that may be absent that a postcondition equates to an integer is
/// tried at that integer, where it fits the type of the value it holds: the
/// domain of `optional<uint8>` holds the integers the contract module
/// explores and no `old(count) + 1`. Red if `witnesses` in `seam_world`
/// tries no term for a value that may be absent, or tries one that is no
/// `Option` of an `Option` (`.ok()` alone, which is the type of a candidate
/// of the value it holds and does not compile).
#[test]
fn a_value_that_may_be_absent_is_tried_at_the_integer_it_is_equated_to() {
    let (_dir, path) = probe(
        r#"  <sce:world>
    <sce:world-state>
      <sce:field name="count" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="next" result="optional&lt;uint8&gt;">
      <sce:ensure cond="result === null || result === old(count) + 1"/>
    </sce:call>
  </sce:world>
  <sce:operation name="tx"/>"#,
    );
    let simulated = sim_world(&path).unwrap_or_else(|why| panic!("{why}"));
    holds(
        &simulated,
        &[
            "        for result in sim_among::<Option<u8>>(&[<u8>::try_from(((old.count as \
             i128) + 1i128)).ok().map(Some)]) {",
            "(result.is_none() || (result.map(|sce_v| sce_v as i128) == \
             Some((old.count as i128) + 1i128)))",
        ],
    );
    // No list of a count is written of: the world holds no `sim_lists`, and
    // tries no value at what one holds.
    assert!(!simulated.contains("SIM_MAX_LIST_LENGTH"), "{simulated}");
    assert!(!simulated.contains("sim_among_held"), "{simulated}");
}
