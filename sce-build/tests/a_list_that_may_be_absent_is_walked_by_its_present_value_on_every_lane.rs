// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A `<foreach>` over the present value of an optional list walks what every other
//! read of that value reads (docs/adr/0055, section 3; docs/adr/0086, section 6): the
//! list the payload holds, spelled as the lane spells a value a test proved present,
//! on every generated lane and the Interpreter.
//!
//! # What was wrong
//!
//! The list a loop walks is a place, and a place was spelled field by field after its
//! root, so `_event.data.spare.value` was printed with the `.value` the author wrote:
//! a member of the held value on C11 alone. `len` of the same list went through the
//! expression path and was right, so `check` answered that the document lowers and six
//! lanes wrote a loop their compilers refuse. On Rust the length was wrong too: it took
//! the list out of a payload it only borrows.
//!
//! # What is held
//!
//! * On each lane, the loop over a list of numbers and the loop inside it, over a list
//!   of texts, over a list of records, and over a list of texts an element of either
//!   holds; the length and an index of such a list beside them.
//! * A loop over a list nothing proves present is refused as every read of one is
//!   (`expression/optional-read-unproven`), at the attribute as written.
//!
//! Held to `fixtures/static_datamodel/static_optional_list_payload.scxml`, which
//! `scenarios/static_optional_list_payload.json` replays on each lane. This file holds
//! the text the generator writes.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// The fixture, where it lies beside the schemas it imports.
fn fixture() -> PathBuf {
    fixtures().join("static_optional_list_payload.scxml")
}

/// Every file `language` generates of the fixture, one after the other.
fn machine(language: Language) -> String {
    let output = compile_scxml_lang_typed(
        fixture().to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("{language:?} lowers static_optional_list_payload: {e:?}"));
    output
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` without its whitespace: a lane that wraps its lines breaks a loop's head
/// where it is long, which says nothing of what the loop walks.
fn unspaced(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// `code` holds each of `reads` and none of `never`, however its lines are broken.
fn holds(language: &str, code: &str, reads: &[&str], never: &[&str]) {
    let written = unspaced(code);
    for read in reads {
        assert!(
            written.contains(&unspaced(read)),
            "{language}: expected `{read}` in:\n{code}"
        );
    }
    for read in never {
        assert!(
            !written.contains(&unspaced(read)),
            "{language}: `{read}` names no member of what the machine holds:\n{code}"
        );
    }
}

/// Pinned by `place_text` (`sce-build/src/forge/static_lowering.rs`), which hands the
/// present value to `present_place` (`sce-build/src/forge/expr.rs`), and by
/// `rust_optional_form`'s proven read of a list (`rust_present_by_reference`), which
/// lends it: a payload is lent to the content that reads it, and a list is no `Copy`
/// value, so a read that took it would not compile. An index reads the lent list by
/// its slice, asked for by name (`rust_list_slice`): handed the reference as it is,
/// Rust 1.88 reads the slice the read takes as the list and refuses the call (E0308).
#[test]
fn rust_walks_measures_and_indexes_the_present_list_where_it_is_lent() {
    holds(
        "Rust",
        &machine(Language::Rust),
        &[
            "in sce_forge_runtime::optional::proven_ref(&ev.spare).clone().into_iter().enumerate()",
            "for other in sce_forge_runtime::optional::proven_ref(&ev.spare).clone() {",
            "for each in sce_forge_runtime::optional::proven_ref(&ev.names).clone() {",
            "for tag in sce_forge_runtime::optional::proven_ref(&row.maybe_tags).clone() {",
            "for extra in sce_forge_runtime::optional::proven_ref(&ev.spare_rows).clone() {",
            "for word in sce_forge_runtime::optional::proven_ref(&extra.maybe_tags).clone() {",
            "sce_forge_runtime::optional::proven_ref(&ev.spare).len()",
            "sce_forge_runtime::optional::proven_ref(&row.maybe_tags).len()",
            "(sce_forge_runtime::optional::proven_ref(&ev.spare).as_slice(), ",
            "(sce_forge_runtime::optional::proven_ref(&ev.names).as_slice(), ",
            "(sce_forge_runtime::optional::proven_ref(&ev.spare_rows).as_slice(), ",
        ],
        &[
            "ev.spare.value",
            "ev.names.value",
            "ev.spare_rows.value",
            "in row.maybe_tags.value",
            "optional::proven(ev.spare)",
            "optional::proven(row.maybe_tags)",
            "at(sce_forge_runtime::optional::proven_ref(&ev.spare), ",
            "at_ref(sce_forge_runtime::optional::proven_ref(&ev.names), ",
            "at_ref(sce_forge_runtime::optional::proven_ref(&ev.spare_rows), ",
        ],
    );
}

/// Pinned by `place_text` and `kotlin_optional_form`'s proven read (`KOTLIN_PROVEN`).
#[test]
fn kotlin_walks_the_present_list() {
    holds(
        "Kotlin",
        &machine(Language::Kotlin),
        &[
            "in com.sce.forge.runtime.SceOptional.proven(pendingBatchSentPayload!!.spare)\
             .withIndex())",
            "for (other in com.sce.forge.runtime.SceOptional.proven(\
             pendingBatchSentPayload!!.spare)) {",
            "for (each in com.sce.forge.runtime.SceOptional.proven(\
             pendingNotesSentPayload!!.names)) {",
            "for (tag in com.sce.forge.runtime.SceOptional.proven(row.maybe_tags)) {",
            "for (extra in com.sce.forge.runtime.SceOptional.proven(\
             pendingNotesSentPayload!!.spare_rows)) {",
            "for (word in com.sce.forge.runtime.SceOptional.proven(extra.maybe_tags)) {",
            "com.sce.forge.runtime.SceChecked.at(\
             com.sce.forge.runtime.SceOptional.proven(pendingBatchSentPayload!!.spare), ",
        ],
        &[
            "pendingBatchSentPayload!!.spare.value",
            "pendingNotesSentPayload!!.names.value",
            "pendingNotesSentPayload!!.spare_rows.value",
            "in row.maybe_tags.value",
        ],
    );
}

/// Pinned by `place_text` and `go_optional`'s proven read (`x.Proven()`).
#[test]
fn go_walks_a_copy_of_the_present_list() {
    holds(
        "Go",
        &machine(Language::Go),
        &[
            "for sceIndex, v := range append(p.pendingBatchSentPayload.spare.Proven()[:0:0], \
             p.pendingBatchSentPayload.spare.Proven()...) {",
            "for _, other := range append(p.pendingBatchSentPayload.spare.Proven()[:0:0], \
             p.pendingBatchSentPayload.spare.Proven()...) {",
            "for _, each := range append(p.pendingNotesSentPayload.names.Proven()[:0:0], \
             p.pendingNotesSentPayload.names.Proven()...) {",
            "for _, tag := range append(row.maybe_tags.Proven()[:0:0], \
             row.maybe_tags.Proven()...) {",
            "for _, extra := range append(p.pendingNotesSentPayload.spare_rows.Proven()[:0:0], \
             p.pendingNotesSentPayload.spare_rows.Proven()...) {",
            "for _, word := range append(extra.maybe_tags.Proven()[:0:0], \
             extra.maybe_tags.Proven()...) {",
            "scealgorithm.At(&sceFailure, p.pendingBatchSentPayload.spare.Proven()[:], ",
        ],
        &[
            "p.pendingBatchSentPayload.spare.value",
            "p.pendingNotesSentPayload.names.value",
            "p.pendingNotesSentPayload.spare_rows.value",
            "range append(row.maybe_tags.value",
        ],
    );
}

/// Pinned by `place_text` and `python_optional`'s proven read, which is the value
/// itself.
#[test]
fn python_walks_a_copy_of_the_present_list() {
    holds(
        "Python",
        &machine(Language::Python),
        &[
            "for i, v in enumerate(list(self._pending_batch_sent_payload.spare)):",
            "for other in list(self._pending_batch_sent_payload.spare):",
            "for each in list(self._pending_notes_sent_payload.names):",
            "for tag in list(row.maybe_tags):",
            "for extra in list(self._pending_notes_sent_payload.spare_rows):",
            "for word in list(extra.maybe_tags):",
            "sce_algorithm.at(self._pending_batch_sent_payload.spare, ",
        ],
        &[
            "self._pending_batch_sent_payload.spare.value",
            "self._pending_notes_sent_payload.names.value",
            "self._pending_notes_sent_payload.spare_rows.value",
            "list(row.maybe_tags.value",
        ],
    );
}

/// Pinned by `place_text` and `cpp_optional`'s proven read (`(*x)`), written as an
/// operand (`CppExpr::as_operand`) since a loop's head and a member read stand beside
/// it.
#[test]
fn cpp_walks_the_present_list_where_it_is_held() {
    holds(
        "C++",
        &machine(Language::Cpp),
        &[
            "i < (*pendingBatchSentPayload_.spare).size(); ++i) {",
            "const auto &v = (*pendingBatchSentPayload_.spare)[i];",
            "&other : (*pendingBatchSentPayload_.spare)) {",
            "&each : (*pendingNotesSentPayload_.names)) {",
            "&tag : (*row.maybe_tags)) {",
            "&extra : (*pendingNotesSentPayload_.spare_rows)) {",
            "&word : (*extra.maybe_tags)) {",
        ],
        &[
            "pendingBatchSentPayload_.spare.value",
            "pendingNotesSentPayload_.names.value",
            "pendingNotesSentPayload_.spare_rows.value",
            ": sceCopy(",
            ": row.maybe_tags.value",
        ],
    );
}

/// Pinned by `place_text` and `swift_optional_form`'s proven read
/// (`SceOptional.proven`).
#[test]
fn swift_walks_the_present_list() {
    holds(
        "Swift",
        &machine(Language::Swift),
        &[
            "in SceOptional.proven(self.pendingBatchSentPayload.spare).enumerated() {",
            "for other in SceOptional.proven(self.pendingBatchSentPayload.spare) {",
            "for each in SceOptional.proven(self.pendingNotesSentPayload.names) {",
            "for tag in SceOptional.proven(row.maybe_tags) {",
            "for extra in SceOptional.proven(self.pendingNotesSentPayload.spare_rows) {",
            "for word in SceOptional.proven(extra.maybe_tags) {",
            "Checked.at(SceOptional.proven(self.pendingBatchSentPayload.spare), ",
        ],
        &[
            "self.pendingBatchSentPayload.spare.value",
            "self.pendingNotesSentPayload.names.value",
            "self.pendingNotesSentPayload.spare_rows.value",
            "in row.maybe_tags.value",
        ],
    );
}

/// C11 holds an optional value as its flag and the value beside it, so the `.value` of
/// the document is a member of the struct and a loop over it was right before the other
/// lanes' were: what is held is that it stays so, through the one spelling
/// (`c_present_read`, `sce-build/src/forge/expr.rs`). The flag is tested on the record
/// the loop reads, the event's data the machine reads by its address
/// (docs/adr/0124, D2), and the loop's head copies the list out of it before the first
/// element is taken.
#[test]
fn c11_walks_a_copy_of_the_list_beside_the_flag() {
    holds(
        "C11",
        &machine(Language::C11),
        &[
            "if ((*sm->event_data.as.batch_sent).spare.present) {",
            "if ((*sm->event_data.as.notes_sent).names.present) {",
            "if (row.maybe_tags.present) {",
            "if ((*sm->event_data.as.notes_sent).spare_rows.present) {",
            "if (extra.maybe_tags.present) {",
            "->data, ((*sm->event_data.as.batch_sent).spare.value).data, ",
            "->data, ((*sm->event_data.as.notes_sent).names.value).data, ",
            "->data, (row.maybe_tags.value).data, ",
            "->data, ((*sm->event_data.as.notes_sent).spare_rows.value).data, ",
            "->data, (extra.maybe_tags.value).data, ",
            "= ((*sm->event_data.as.batch_sent).spare.value).len, ",
            "= ((*sm->event_data.as.notes_sent).names.value).len, ",
            "= (row.maybe_tags.value).len, ",
            "= ((*sm->event_data.as.notes_sent).spare_rows.value).len, ",
            "= (extra.maybe_tags.value).len, ",
        ],
        &[],
    );
}

/// Pinned by `place_text` and the Interpreter's proven read (`emit_js`), which is the
/// array the value is: the document the Interpreter loads names it in `array`, and an
/// array has no `value`, so the engine would walk nothing (§scxml-4.6).
#[test]
fn the_interpreter_is_handed_the_present_array() {
    let path = fixture();
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|e| {
                panic!("the Interpreter lowers static_optional_list_payload: {e:?}")
            });
    let document = roxmltree::Document::parse(&lowered).expect("well-formed");
    let walked: Vec<&str> = document
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "foreach")
        .filter_map(|n| n.attribute("array"))
        .collect();
    let batch = "$SceStatic.taken('batch.sent', _event.data)";
    let notes = "$SceStatic.taken('notes.sent', _event.data)";
    assert_eq!(
        walked,
        [
            format!("{batch}.spare"),
            format!("{batch}.spare"),
            format!("{notes}.names"),
            format!("{notes}.rows"),
            "row.maybe_tags".to_string(),
            format!("{notes}.spare_rows"),
            "extra.maybe_tags".to_string(),
        ],
        "{lowered}"
    );
}

/// The documents a reader of the two events imports, copied beside it.
const SIBLINGS: [&str; 5] = [
    "enum_signal_level.scxml",
    "event_batch_item.scxml",
    "event_batch.scxml",
    "event_note_row.scxml",
    "event_notes.scxml",
];

/// A statechart that counts in `turns` and runs `batch` on `batch.sent` and `notes` on
/// `notes.sent`.
fn reader(batch: &str, notes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="loop_probe">
  <sce:import kind="event-schema" src="event_batch.scxml" as="Batch"/>
  <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
  <sce:import kind="enum" src="enum_signal_level.scxml" as="SignalLevel"/>
  <sce:import kind="event-schema" src="event_notes.scxml" as="Notes"/>
  <sce:import kind="event-schema" src="event_note_row.scxml" as="NoteRow"/>
  <datamodel>
    <data id="turns" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="batch.sent" type="internal">{batch}</transition>
    <transition event="notes.sent" type="internal">{notes}</transition>
  </state>
</scxml>
"#
    )
}

/// A loop over `array` whose every turn is counted.
fn walk(array: &str) -> String {
    format!(
        r#"<foreach array="{array}" item="one"><assign location="turns" expr="turns + 1"/></foreach>"#
    )
}

/// `sce-codegen check` of `document` beside [`SIBLINGS`]: whether it passed, and what it
/// said, a record a line.
fn check(document: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for sibling in SIBLINGS {
        std::fs::copy(fixtures().join(sibling), dir.path().join(sibling)).expect("copy a sibling");
    }
    let path = dir.path().join("loop_probe.scxml");
    std::fs::write(&path, document).expect("write the probe");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("check")
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// `document` is refused at the read `read` of a value the build has not proven
/// present.
fn unproven(document: &str, read: &str) {
    let (ok, out) = check(document);
    assert!(
        !ok,
        "a loop over `{read}` that nothing proves is refused:\n{out}"
    );
    assert!(
        out.contains("\"code\":\"expression/optional-read-unproven\"")
            && out.contains(&format!("\"actual\":\"{read}\"")),
        "expected expression/optional-read-unproven at `{read}`:\n{out}"
    );
}

/// The list a loop walks is judged as every expression is, with what is proven where the
/// loop stands (`Judge::foreach`, `sce-build/src/forge/static_datamodel.rs`):
/// a loop no test stands around, one in the branch a test proves the list absent in, one
/// after the test, one a test of another value stands around, and one over a list each
/// element of a list holds. The same loop inside the test passes, so what refuses the
/// others is the proof they lack.
#[test]
fn a_loop_over_a_list_nothing_proves_present_is_refused_at_its_array() {
    const SPARE: &str = "_event.data.spare.value";
    let guarded = |test: &str, then: &str, otherwise: &str| {
        format!(r#"<if cond="{test}">{then}<else/>{otherwise}</if>"#)
    };
    let count = r#"<assign location="turns" expr="turns + 1"/>"#;

    let (ok, out) = check(&reader(
        &guarded("_event.data.spare !== null", &walk(SPARE), count),
        &format!(
            r#"<foreach array="_event.data.rows" item="row">{}</foreach>"#,
            guarded(
                "row.maybe_tags !== null",
                &walk("row.maybe_tags.value"),
                count
            )
        ),
    ));
    assert!(ok, "the loops inside their tests are proven:\n{out}");

    unproven(&reader(&walk(SPARE), count), SPARE);
    unproven(
        &reader(
            &guarded("_event.data.spare !== null", count, &walk(SPARE)),
            count,
        ),
        SPARE,
    );
    unproven(
        &reader(
            &format!(
                "{}{}",
                guarded("_event.data.spare !== null", count, count),
                walk(SPARE)
            ),
            count,
        ),
        SPARE,
    );
    unproven(
        &reader(
            count,
            &guarded(
                "_event.data.names !== null",
                &walk("_event.data.spare_rows.value"),
                count,
            ),
        ),
        "_event.data.spare_rows.value",
    );
    unproven(
        &reader(
            count,
            &format!(
                r#"<foreach array="_event.data.rows" item="row">{}</foreach>"#,
                walk("row.maybe_tags.value")
            ),
        ),
        "row.maybe_tags.value",
    );
}
