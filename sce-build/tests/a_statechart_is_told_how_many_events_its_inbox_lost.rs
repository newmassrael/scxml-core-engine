// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that imports a link whose backpressure is `signal-event`
//! (docs/adr/0111, D2, as amended 2026-12-08): the event the link names
//! (`<sce:backpressure event>`) is an event of the machine, whose data is the
//! record `sce:std/link/backpressure.scxml` as the machine holds it: the
//! handle of the instance as `link`, and how many events of the instance's
//! rows the machine's inbox had no room for as `lost`.
//!
//! The inbox of a C11 machine is bounded: the post of a row's event the inbox
//! does not take counts the event in the tally of its instance, and the
//! machine's drain posts the signal, with the count, behind what it applied.
//! The inbox a Rust machine is posted into takes every event, so the Rust
//! machine holds the event's type and nothing posts it.
//!
//! The committed documents are
//! `tests/forge/conformance/link_events/link_events_signalled.scxml` and the
//! link it imports, `link_events_signalling.scxml`. Each refusal is a document
//! of its own, written beside copies of the links and the codecs it imports,
//! so the refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_rows::{row_alias, LINK_FIELD, LOST_FIELD};
use sce_build::forge::model::SceType;
use sce_build::forge::value_type::ValueType;
use sce_build::import_closure::{walk, WalkOptions};
use sce_build::model::{SCXMLModel, LINK_BACKPRESSURE_SRC, SLOT_INDEX_SRC};
use sce_build::parser::SCXMLParser;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The statechart `name` of the committed documents, parsed from its file so
/// its imports resolve.
fn committed(name: &str) -> SCXMLModel {
    let path = fixtures().join(name);
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
}

/// The committed machine that is told how many events its inbox lost.
fn signalled() -> SCXMLModel {
    committed("link_events_signalled.scxml")
}

/// The event the committed link signals its backpressure by.
const LOST: &str = "signalling.lost";

/// The links a document here imports, and the codecs they read.
const BESIDE: &[&str] = &[
    "link_events_signalling.scxml",
    "link_events_dialed.scxml",
    "link_events_frame.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
];

/// The import of the committed link as `signalling`.
const SIGNALLING: &str =
    r#"<sce:import kind="link" src="link_events_signalling.scxml" as="signalling"/>"#;

/// A `sce-static` document whose root carries `root`, its imports among it,
/// and whose one state takes no event.
fn document(root: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="signalled" initial="s0">
  {root}
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0"/>
</scxml>"#
    )
}

/// `text` parsed from a file of its own beside copies of the committed links
/// and codecs (`extra` written beside them too, a committed one's place
/// taken by the copy of its name), so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("signalled.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// The statechart `m`, as the Rust lane writes it, or its refusal.
fn rust_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .map_err(Box::new)
}

/// The statechart `m`, as the C11 lane writes it from the tree of every
/// lane's templates, its header and its source one after the other, or its
/// refusal.
fn c11_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(
        &m,
        &repository().join("tools/codegen/templates"),
        &stem,
        None,
    )?;
    Ok(output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The definition in `c11` of the function whose head starts with `head`, to
/// the line that closes its body.
fn c11_function<'c>(c11: &'c str, head: &str) -> &'c str {
    let start = c11
        .find(head)
        .unwrap_or_else(|| panic!("the C11 machine writes {head}:\n{c11}"));
    let end = start
        + c11[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{head} ends"));
    &c11[start..end]
}

/// Each of `parts` is in `text`, one after the other.
fn in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..]
            .find(part)
            .unwrap_or_else(|| panic!("`{part}` follows what is written before it:\n{text}"));
        from += at + part.len();
    }
}

/// The signal's event carries the standard record as the machine holds it: the
/// handle of the instance before the record's own field, the count. Red if
/// `link_signal` drops the handle, moves it, or stops typing the event.
#[test]
fn the_signal_s_event_carries_the_standard_record_as_the_machine_holds_it() {
    assert_eq!((LINK_FIELD, LOST_FIELD), ("link", "lost"));
    let m = signalled();
    let slot = m
        .host_handle_record(SLOT_INDEX_SRC)
        .expect("a handle's record is imported");
    let alias = row_alias(LOST);
    let carried = &m
        .imported_type_scope
        .records
        .get(&alias)
        .unwrap_or_else(|| panic!("the record {alias} is derived"))
        .fields;
    assert_eq!(
        carried.as_slice(),
        [
            (
                LINK_FIELD.to_string(),
                ValueType::Record {
                    alias: slot.to_string(),
                },
            ),
            (LOST_FIELD.to_string(), ValueType::Scalar(SceType::Uint32)),
        ]
        .as_slice()
    );
    let schema = m
        .imported_event_schemas
        .get(LOST)
        .expect("the signal's event is typed");
    assert_eq!(schema.event_name, LOST);
    let derived = m
        .imported_records
        .get(&alias)
        .unwrap_or_else(|| panic!("{alias} is a record of the machine"));
    assert_eq!(schema.name, derived.name, "{LOST} carries {alias}");
}

/// The signal's event is an event of the machine its link raises, which no
/// other producer may post, no row of the link raises and no refusal is posted
/// as. Red if the kind stops keeping the event, or the model stops answering
/// which link signals by it.
#[test]
fn the_signal_s_event_is_an_event_of_the_machine_its_link_raises() {
    let m = signalled();
    assert_eq!(m.link_kinds.len(), 1);
    let kind = &m.link_kinds[0];
    assert_eq!(kind.alias, "signalling");
    assert_eq!(kind.backpressure_event.as_deref(), Some(LOST));
    assert!(!kind.blocks, "a link that signals does not stop its pump");
    assert_eq!(
        kind.rows,
        ["signalling.greeting", "signalling.item", "signalling.list"]
    );
    assert_eq!(
        kind.raised_events().collect::<Vec<_>>(),
        [
            "signalling.greeting",
            "signalling.item",
            "signalling.list",
            "signalling.refused",
            LOST
        ]
    );
    assert!(m.events.contains(LOST));
    assert_eq!(m.link_signalled_by(LOST), Some(0));
    assert_eq!(m.link_raised_by(LOST), Some(0));
    assert_eq!(m.link_carried_by(LOST), Some(0));
    assert!(m.is_link_table_event(LOST), "no host injects it");
    assert!(!m.is_link_row(LOST), "no row raises it");
    assert_eq!(m.link_refused_by(LOST), None);
    assert_eq!(m.link_signalled_by("signalling.item"), None);
    assert_eq!(m.link_signalled_by("signalling.refused"), None);
}

/// The standard record is imported where a link the document imports signals
/// its backpressure, whether its text imports it or not, and nowhere else.
/// Red if `derive_imports` imports it for every link, or for none.
#[test]
fn the_standard_record_is_imported_only_where_a_link_signals_its_backpressure() {
    assert!(signalled()
        .host_handle_record(LINK_BACKPRESSURE_SRC)
        .is_some());
    let auditor = committed("link_events_auditor.scxml");
    assert_eq!(auditor.host_handle_record(LINK_BACKPRESSURE_SRC), None);
    assert_eq!(auditor.link_kinds[0].backpressure_event, None);
}

/// A run that generates the machine reaches the standard record through the
/// link that signals with it; a link that signals nothing brings none. Red if
/// `forge_references` stops naming the record for a link that declares
/// `<sce:backpressure event>`.
#[test]
fn a_link_that_signals_its_backpressure_brings_the_record_into_the_run() {
    let reached = |name: &str| -> Vec<String> {
        let document = fixtures().join(name).display().to_string();
        walk(&[document], WalkOptions::default())
            .unwrap_or_else(|refusal| panic!("the walk of {name} is refused: {}", refusal.error))
            .into_iter()
            .map(|unit| unit.name)
            .collect()
    };
    let signalled = reached("link_events_signalled.scxml");
    for unit in ["link_events_signalling", "backpressure", "link_refusal"] {
        assert!(
            signalled.iter().any(|name| name == unit),
            "{unit} is reached: {signalled:?}"
        );
    }
    let auditor = reached("link_events_auditor.scxml");
    assert!(
        !auditor.iter().any(|name| name == "backpressure"),
        "a link that signals nothing names no record of a signal: {auditor:?}"
    );
}

/// An event is posted by one producer: an event a link signals by that
/// another link's table posts is refused where the link is imported. Red if
/// the signal's event is left out of the events `type_rows` holds to one
/// producer.
#[test]
fn a_signal_s_event_another_link_s_table_posts_is_refused() {
    let committed = std::fs::read_to_string(fixtures().join("link_events_signalling.scxml"))
        .expect("read the link");
    let twin = committed.replace("event=\"signalling.lost\"", "event=\"dialed.closed\"");
    assert_ne!(twin, committed, "the copy renames the signal's event");
    let root = format!(
        "{SIGNALLING}\n  <sce:import kind=\"link\" src=\"link_events_dialed.scxml\" as=\"dialed\"/>"
    );
    let refused = match read_beside(&document(&root), &[("link_events_signalling.scxml", &twin)]) {
        Ok(_) => panic!("the document is refused"),
        Err(error) => error,
    };
    match refused {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::DuplicateId { what, id, .. } => {
                assert_eq!(id, "dialed.closed");
                assert!(what.contains("signals its backpressure by"), "{what}");
            }
            other => panic!("refused, but not for a name taken twice: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// docs/adr/0111, D2, as amended 2026-12-08: the post of a row's event of a
/// link that signals offers the event to the inbox and, where the inbox does
/// not take it, counts it in the tally of its instance instead of the inbox's
/// refusals; an event that follows a run the machine has not been told of is
/// counted into the run before the inbox is asked, and so is one behind a
/// refusal the latch holds. The first of a run wakes the machine. Red if an
/// event the tally counts is counted as a post the inbox refused, if an event
/// passes a run not yet told, or if the first of a run wakes no one.
#[test]
fn the_c11_post_counts_an_event_its_inbox_has_no_room_for_in_a_tally() {
    let c11 = c11_of(signalled()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for written in [
        "#include \"sce/link_latch.h\"",
        "    sce_link_tally_t signalling_tallies[2];\n",
        "    link_events_signalled_link_tallies_t link_tallies;\n",
        "SCE_SM_FN static void link_tallies_flush(link_events_signalled_t *sm);",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
    let lost = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_signalled_link_lost_signalling(link_events_signalled_t *sm, \
         sce_slot_index_t instance) {",
    );
    in_order(
        lost,
        &[
            "if (instance.slot < 2u) {",
            "switch (sce_link_tally_count(&sm->link_tallies.signalling_tallies[instance.slot], \
             instance.generation)) {",
            "case SCE_LINK_TALLY_FIRST:\n            sce_inbox_wake(&sm->inbox);\n            return;",
            "case SCE_LINK_TALLY_MORE:\n            return;",
            "sce_inbox_count_refusal(&sm->inbox);",
        ],
    );
    let post = c11_function(
        &c11,
        "SCE_SM_FN sce_link_post_t link_events_signalled_post_signalling(",
    );
    in_order(
        post,
        &[
            "sce_link_latch_holds(&sm->link_latches.signalling_latches[instance.slot], \
             instance.generation)) {",
            "link_events_signalled_link_lost_signalling(sm, instance);",
            "return SCE_LINK_POST_FULL;",
            "sce_link_tally_follow(&sm->link_tallies.signalling_tallies[instance.slot], \
             instance.generation)) {",
            "return SCE_LINK_POST_FULL;",
            "if (sce_inbox_offer_with(&sm->inbox, (unsigned char *)sm->inbox_slots, \
             sizeof(sm->inbox_slots[0]),",
            "link_events_signalled_post_write_signalling, &posted)) {",
            "return SCE_LINK_POST_TAKEN;",
            "link_events_signalled_link_lost_signalling(sm, instance);",
            "return SCE_LINK_POST_FULL;",
        ],
    );
    for counted in ["sce_inbox_count_refusal(", "sce_inbox_post_with("] {
        assert!(
            !post.contains(counted),
            "an event the tally counts is no post the inbox refused ({counted}):\n{post}"
        );
    }

    // A link that drops keeps no tally, and its post counts what the inbox
    // refuses.
    let auditor = c11_of(committed("link_events_auditor.scxml"))
        .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(
        !auditor.contains("link_tall"),
        "a link that signals nothing keeps no tally"
    );
    let post = c11_function(
        &auditor,
        "SCE_SM_FN sce_link_post_t link_events_auditor_post_audited(",
    );
    assert!(
        post.contains("return sce_inbox_post_with("),
        "and its post counts a refusal of the inbox:\n{post}"
    );
}

/// docs/adr/0111, D2, as amended 2026-12-08: the machine's drain posts the
/// signal of each run behind the refusals its latches held, for each instance
/// its table holds whose tally counts any, and the count is taken in the step
/// that writes the slot, which is the signal's by then. An entry is minted
/// with its tally opened for the new instance, and the machine holds the
/// signal's handle to the link's table where it takes the event. The slot
/// keeps the signal as its record and no JSON of it (docs/adr/0086, section 8,
/// item 8). Red if the count is read before the slot is the signal's, if a
/// signal is posted for an instance the table no longer holds, if a table is
/// minted past its tallies, or if the writer writes the record's text into
/// the slot.
#[test]
fn the_c11_drain_posts_the_signal_of_each_run_with_its_count() {
    let c11 = c11_of(signalled()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    let flush = c11_function(
        &c11,
        "SCE_SM_FN static void link_tallies_flush(link_events_signalled_t *sm) {",
    );
    in_order(
        flush,
        &[
            "for (uint32_t slot = 0u; slot < 2u; ++slot) {",
            "signalled.tally = &sm->link_tallies.signalling_tallies[slot];",
            "signalled.instance = sce_slot_index(slot, sm->links.signalling_entries[slot].generation);",
            "if (!sce_link_holds(sm->links.signalling_entries, 2u, signalled.instance) ||",
            "!sce_link_tally_pending(signalled.tally, signalled.instance.generation)) {\n            \
             continue;",
            "if (!sce_inbox_offer_with(",
            "link_events_signalled_link_signal_write_signalling, &signalled)) {\n            return;",
        ],
    );
    let write = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_signalled_link_signal_write_signalling(void *slot, \
         const void *context) {",
    );
    in_order(
        write,
        &[
            "link_events_signalled_signalling_lost_payload_t *const _row = \
             &input->as.event.payload.as.signalling_lost;",
            "memset(input, 0, sizeof(*input));",
            "input->as.event.event = LINK_EVENTS_SIGNALLED_EVENT_SIGNALLING_LOST;",
            "input->as.event.payload.tag = LINK_EVENTS_SIGNALLED_PAYLOAD_SIGNALLING_LOST;",
            "_row->link.slot = instance.slot;",
            "_row->link.generation = instance.generation;",
            "_row->lost = sce_link_tally_take(signalled->tally);",
        ],
    );
    assert!(
        !write.contains("_wire_") && !write.contains("_TRACE_PORT"),
        "the slot keeps the record, and no JSON of it in any build:\n{write}"
    );
    let drain = c11_function(
        &c11,
        "SCE_SM_FN static void drain_inbox(link_events_signalled_t *sm) {",
    );
    in_order(
        drain,
        &[
            "sm->draining_inbox = false;",
            "link_latches_flush(sm);",
            "link_tallies_flush(sm);",
        ],
    );
    let mint = c11_function(
        &c11,
        "SCE_SM_FN static bool link_mint_signalling(link_events_signalled_t *sm, \
         sce_slot_index_t *handle) {",
    );
    in_order(
        mint,
        &[
            "if (!sce_link_mint_latched(sm->links.signalling_entries, \
             sm->link_latches.signalling_latches, 2u,",
            "return false;",
            "sce_link_tally_open(&sm->link_tallies.signalling_tallies[handle->slot], \
             handle->generation);",
            "return true;",
        ],
    );
    assert!(
        c11.contains(
            "    case LINK_EVENTS_SIGNALLED_PAYLOAD_SIGNALLING_LOST:\n        \
             return sce_link_holds(sm->links.signalling_entries, 2u,"
        ),
        "the signal's handle is held to the link's table:\n{c11}"
    );
    // docs/adr/0086, section 8, item 8: a save leaves out the record of a
    // signal, as it leaves out a row's.
    let saved = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_signalled_saved_holds_link_record(\
         const link_events_signalled_queued_event_t *queued) {\n",
    );
    assert!(
        saved.contains("    case LINK_EVENTS_SIGNALLED_PAYLOAD_SIGNALLING_LOST:\n"),
        "a save tells the entry that holds the signal's record:\n{saved}"
    );
}

/// The machine itself posts the signal, and under the drive, where each event
/// is processed within its pump's call, none is lost: no host injects the
/// event and none lends its data, so the C11 machine writes neither seam for
/// it, while the events of the link's rows keep their lend. Red if an entry a
/// host could post the signal through is written, or a lend nothing calls,
/// which a build that refuses unused functions would refuse.
#[test]
fn the_c11_machine_writes_no_seam_a_host_posts_the_signal_through() {
    let c11 = c11_of(signalled()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    assert!(
        c11.contains(
            "SCE_SM_FN static SCE_C_UNUSED bool link_events_signalled_wire_signalling_lost(\
             const link_events_signalled_signalling_lost_payload_t *payload, char *out, size_t cap) {"
        ),
        "the signal's record is written as the JSON its event carries:\n{c11}"
    );
    assert!(
        c11.contains("SCE_SM_FN static bool link_events_signalled_lend_signalling_item("),
        "a row's event is lent to the call that processes it"
    );
    for seam in [
        "link_events_signalled_lend_signalling_lost(",
        "link_events_signalled_raise_signalling_lost_typed(",
        "link_events_signalled_process_signalling_lost_with(",
    ] {
        assert!(
            !c11.contains(seam),
            "no inject seam or lend raises the signal: {seam}"
        );
    }
}

/// docs/adr/0086, section 8, items 7 and 8: the event a link signals its
/// backpressure by is the machine's own input of the slot of `_event.data`
/// whether or not a transition takes it, and says how it arrives. The machine
/// posts the signal as its typed record, which the entry holds, so no entry
/// holds its text: the trace port of a build that has one writes it from the
/// record where it opens the step that takes the signal. Red if the event is
/// sized as one any host hands the machine as text, left out where no
/// transition takes it, or missing from the trace port's writer of a machine
/// whose run trace says its data.
#[test]
fn the_c11_slot_of_event_data_holds_a_signal_as_its_machine_s_input() {
    let input = |c11: &str| -> String {
        let opening = format!("`{LOST}` (");
        c11.lines()
            .find(|line| line.trim_start().starts_with(&opening))
            .unwrap_or_else(|| panic!("{LOST} is an input of the slot:\n{c11}"))
            .to_string()
    };
    let taken = c11_of(signalled()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    let untaken = c11_of(
        read_beside(&document(SIGNALLING), &[])
            .unwrap_or_else(|error| panic!("the document parses: {error:?}")),
    )
    .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for c11 in [&taken, &untaken] {
        let line = input(c11);
        assert!(
            line.contains("), which a link signals its backpressure by: ")
                && line.ends_with(" bytes of text, which no entry holds"),
            "{line}"
        );
    }
    let said = sce_build::formal::document_model::events_with_data(&signalled());
    assert!(
        said.iter().any(|held| held == LOST),
        "the run trace says the data of {LOST}: {said:?}"
    );
    let written = c11_function(
        &taken,
        "SCE_SM_FN static const char *trace_port_coupled_data(link_events_signalled_t *sm) {",
    );
    assert!(
        written.contains(
            "    case LINK_EVENTS_SIGNALLED_PAYLOAD_SIGNALLING_LOST:\n        \
             if (!link_events_signalled_wire_signalling_lost(sm->event_data.as.signalling_lost, \
             sm->trace_data,\n"
        ),
        "the trace port writes the signal's text from its record:\n{written}"
    );
}

/// The inbox a Rust machine is posted into takes every event, so none is lost
/// to it: the Rust machine holds the type of the signal's event, which its
/// transitions read, and writes no entry that posts it. Red if the Rust lane
/// stops typing the event, or writes an inject seam for it.
#[test]
fn the_rust_machine_holds_the_signal_s_type_and_no_entry_posts_it() {
    let rust = rust_of(signalled()).unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    for written in [
        "LinkEventsSignalledEventData::SignallingLost(",
        "fn post_signalling(",
        "fn post_refused_signalling(",
    ] {
        assert!(rust.contains(written), "the Rust machine writes {written}");
    }
    for seam in [
        "fn raise_signalling_lost(",
        "fn process_signalling_lost_with(",
    ] {
        assert!(!rust.contains(seam), "no entry posts the signal: {seam}");
    }
}
