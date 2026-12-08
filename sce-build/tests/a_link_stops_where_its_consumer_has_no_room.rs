// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A link's `<sce:backpressure>` says what becomes of an event of its receive
//! path its consumer has no room for (docs/adr/0111, D2, as amended
//! 2026-12-08). The policies are the C11 lane's: the inbox of a C11 machine is
//! bounded, and the inbox a Rust machine's link is pumped into takes every
//! event, so the Rust link of any policy is written as any other's.
//!
//! Under `block` the C11 receive path stops at the first event its consumer
//! does not take: `inject` answers whether it took the event, the frame is
//! kept, and the next pump goes on from that event before it gives the driver
//! its tick or asks it for more. The machine's post of a row's event counts no
//! refusal of its inbox for an event the pump keeps.
//!
//! The committed documents are
//! `tests/forge/conformance/link_events/link_events_blocking.scxml`, a
//! datagram link, `link_events_stream_blocking.scxml`, a stream its framer's
//! header frames, and `link_events_blocker.scxml`, the machine that imports
//! the first. A link of another policy is a copy of one of them with its
//! policy edited in.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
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

/// The links, the machine and the codecs the links read.
const DOCUMENTS: &[&str] = &[
    "link_events_blocking.scxml",
    "link_events_stream_blocking.scxml",
    "link_events_blocker.scxml",
    "link_events_frame.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
    "stream_header_frame.scxml",
    "stream_header_message.scxml",
];

/// The policy the committed links declare.
const BLOCK: &str = "<sce:backpressure>block</sce:backpressure>";

/// Write the committed documents into `dir`, each link's policy `policy`.
fn write_with(dir: &Path, policy: &str) {
    let declared = format!("<sce:backpressure>{policy}</sce:backpressure>");
    for name in DOCUMENTS {
        let text = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.join(name), text.replace(BLOCK, &declared)).expect("write a document");
    }
}

/// The one file of the link `name` in `dir` for `language`.
fn link(dir: &Path, name: &str, language: Language) -> String {
    let generated = sce_build::compile_forge_file(
        &dir.join(name),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {}", refused.error));
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

/// The link `name` of the committed documents under `policy`, for `language`.
fn link_under(policy: &str, name: &str, language: Language) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_with(dir.path(), policy);
    link(dir.path(), name, language)
}

/// The machine of the committed documents, its link's policy `policy`, as the
/// C11 lane writes it from the tree of every lane's templates, its header and
/// its source one after the other; and whether its model says the link blocks.
fn machine_under(policy: &str) -> (String, bool) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_with(dir.path(), policy);
    let path = dir.path().join("link_events_blocker.scxml");
    let mut m = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the machine parses: {:?}", e.error));
    let [kind] = m.link_kinds.as_slice() else {
        panic!("the machine imports one link");
    };
    let blocks = kind.blocks;
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(
        &m,
        &repository().join("tools/codegen/templates"),
        &stem,
        None,
    )
    .unwrap_or_else(|refused| panic!("it is written: {refused:?}"));
    let text = output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    (text, blocks)
}

/// The definition in `code` of the function whose head starts with `head`, to
/// the line that closes its body.
fn function<'c>(code: &'c str, head: &str) -> &'c str {
    let start = code
        .find(head)
        .unwrap_or_else(|| panic!("the C11 lane writes {head}:\n{code}"));
    let end = start
        + code[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{head} ends"));
    &code[start..end]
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

/// Under `block` the C11 link's `inject` answers whether its consumer took
/// the event, and a delivery of a frame stops at the first it did not take.
/// What the frame hands on is numbered, an event or a refusal alike, and a
/// delivery passes by as many as were handed on before, so the frame
/// delivered again goes on from the event that stopped it. Red if a hand-on
/// is not numbered (it is handed on twice), if a refusal is not (the count of
/// the events behind it moves), or if `done` is counted on before the
/// consumer took the event (the event is lost).
#[test]
fn the_c11_link_that_blocks_stops_a_frame_at_the_event_its_consumer_did_not_take() {
    let code = link_under("block", "link_events_blocking.scxml", Language::C11);
    assert!(
        code.contains("typedef bool (*link_events_blocking_inject_fn)(void *ctx,"),
        "inject answers whether the consumer took the event:\n{code}"
    );
    let deliver = function(
        &code,
        "static inline bool link_events_blocking_deliver(const uint8_t *data, size_t len,",
    );
    in_order(
        deliver,
        &[
            "void *ctx, size_t *done,",
            "size_t *injected) {",
            "size_t at = 0u;",
            // The framer's refusal is the one thing its frame hands on.
            "if (*done == 0u) {",
            "LINK_EVENTS_BLOCKING_REFUSAL_PATH_LINK_EVENTS_FRAME,",
            "*done = 1u;",
            "return true;",
            // A row's codec's refusal is numbered as its event would be.
            "if (at++ >= *done) {",
            "LINK_EVENTS_BLOCKING_REFUSAL_PATH_LINK_EVENTS_GREETING,",
            "*done = at;",
            "if (at++ >= *done) {",
            "received.value.ev_blocking_greeting = &value;",
            "if (!inject(ctx, &received, &decoded)) {",
            "return false;",
            "++*injected;",
            "*done = at;",
            // Each entry of a list is numbered.
            "LINK_EVENTS_BLOCKING_REFUSAL_PATH_LINK_EVENTS_BATCH,",
            "for (size_t entry = 0; entry < (size_t)value.items_len; ++entry) {",
            "if (at++ >= *done) {",
            "received.value.ev_blocking_item = &value.items[entry];",
            "if (!inject(ctx, &received, &decoded)) {",
            "return false;",
            "++*injected;",
            "*done = at;",
            // The row that carries the framer's own value.
            "if (at++ >= *done) {",
            "received.value.ev_blocking_list = &decoded;",
            "if (!inject(ctx, &received, &decoded)) {",
            "return false;",
            "*done = at;",
            // A frame no row holds for.
            "if (!held && at++ >= *done) {",
            "LINK_EVENTS_BLOCKING_REFUSAL_PATH_NO_ROW,",
            "*done = at;",
            "return true;",
        ],
    );
    assert!(
        !deliver.contains("return injected;"),
        "a delivery that may stop answers whether it ended:\n{deliver}"
    );
}

/// The pump of a C11 datagram link that blocks keeps the frame it stopped at,
/// whose bytes its driver holds until it is asked for the next, and delivers
/// it again before it gives the driver its tick or asks it for a frame. Red
/// if the tick or the next frame comes before the frame held (the driver
/// reuses the bytes), or if a frame read starts from the count of the last.
#[test]
fn the_c11_datagram_pump_delivers_the_frame_it_holds_before_it_asks_for_another() {
    let code = link_under("block", "link_events_blocking.scxml", Language::C11);
    for written in [
        "    sce_forge_link_rx_frame_t frame;\n} link_events_blocking_held_t;",
        "    link_events_blocking_held_t held;\n} link_events_blocking_link_t;",
        "    link_events_blocking_held_init(&self->held);",
        "static inline bool link_events_blocking_link_is_blocked(const link_events_blocking_link_t *self) {\n    \
         return self->held.blocked;",
    ] {
        assert!(code.contains(written), "the link writes {written}:\n{code}");
    }
    let pump = function(
        &code,
        "static inline size_t link_events_blocking_link_pump(",
    );
    in_order(
        pump,
        &[
            "if (self->held.blocked) {",
            "if (!link_events_blocking_deliver(self->held.frame.data, self->held.frame.len, inject, refused, ctx,",
            "&self->held.done, &injected)) {",
            "return injected;",
            "self->held.blocked = false;",
            "self->driver.ops->poll(self->driver.self, deadline_us);",
            "while (self->driver.ops->rx(self->driver.self, &frame)) {",
            "self->held.done = 0u;",
            "if (!link_events_blocking_deliver(frame.data, frame.len, inject, refused, ctx, &self->held.done, &injected)) {",
            "self->held.frame = frame;",
            "self->held.blocked = true;",
            "break;",
            "return injected;",
        ],
    );
}

/// The pump of a C11 stream link that blocks keeps the frame in the slot the
/// instance reads into and the rest of the piece the frame came in, and goes
/// on from the frame, then from that rest, before it gives the driver its
/// tick or asks it for a piece; it reads a piece one frame at a time
/// (`sce_link_deframe_step`), since a frame read behind the one held would
/// take its place in the slot. Red if the pump reads a whole piece at once,
/// or if the rest of the piece is not kept.
#[test]
fn the_c11_stream_pump_keeps_its_frame_in_the_slot_and_the_rest_of_the_piece() {
    let code = link_under("block", "link_events_stream_blocking.scxml", Language::C11);
    for written in [
        "    const uint8_t *rest;\n    size_t rest_len;\n} link_events_stream_blocking_held_t;",
        "    link_events_stream_blocking_held_t held;\n} link_events_stream_blocking_link_t;",
        "        reading->done = 0u;\n        \
         if (!link_events_stream_blocking_deliver(read->bytes, read->len, reading->inject, reading->refused, \
         reading->ctx,\n",
        "            reading->blocked = true;\n            reading->frame_len = read->len;",
        "static inline bool link_events_stream_blocking_link_is_blocked(",
    ] {
        assert!(code.contains(written), "the link writes {written}:\n{code}");
    }
    let pump = function(
        &code,
        "static inline size_t link_events_stream_blocking_link_pump(",
    );
    in_order(
        pump,
        &[
            "if (self->held.blocked) {",
            "if (!link_events_stream_blocking_deliver(slot, self->held.frame_len, inject, refused, ctx, &self->held.done,",
            "return reading.injected;",
            "self->held.blocked = false;",
            "rest = self->held.rest;",
            "rest_len = self->held.rest_len;",
            "while (rest_len > 0u && !self->deframe.lost) {",
            "size_t taken = sce_link_deframe_step(&self->deframe, &length, slot, slot_len, rest, rest_len,",
            "rest += taken;",
            "rest_len -= taken;",
            "if (reading.blocked) {",
            "self->held.blocked = true;",
            "self->held.frame_len = reading.frame_len;",
            "self->held.done = reading.done;",
            "self->held.rest = rest;",
            "self->held.rest_len = rest_len;",
            "return reading.injected;",
            "if (!polled) {",
            "self->driver.ops->poll(self->driver.self, deadline_us);",
            "if (self->deframe.lost || !self->driver.ops->rx(self->driver.self, &piece)) {",
            "rest = piece.data;",
            "rest_len = piece.len;",
        ],
    );
    assert!(
        !pump.contains("sce_link_deframe_feed("),
        "a pump that may stop reads no whole piece at once:\n{pump}"
    );
}

/// A link that drops is written with the receive path every link had: its
/// `inject` answers nothing, a delivery answers how many events it injected,
/// and nothing of a frame is kept. Red if the stop is written for a policy
/// that does not ask for it.
#[test]
fn the_c11_link_that_drops_is_written_with_a_path_that_does_not_stop() {
    let datagram = link_under("drop", "link_events_blocking.scxml", Language::C11);
    let stream = link_under("drop", "link_events_stream_blocking.scxml", Language::C11);
    for written in [
        "typedef void (*link_events_blocking_inject_fn)(void *ctx,",
        "static inline size_t link_events_blocking_deliver(const uint8_t *data, size_t len,",
        "#define LINK_EVENTS_BLOCKING_LINK_BACKPRESSURE \"drop\"",
    ] {
        assert!(
            datagram.contains(written),
            "the link writes {written}:\n{datagram}"
        );
    }
    assert!(
        stream.contains(
            "sce_link_deframe_feed(&self->deframe, &length, slot, slot_len, piece.data, piece.len,"
        ),
        "a stream that drops reads each piece whole:\n{stream}"
    );
    for (code, which) in [(&datagram, "datagram"), (&stream, "stream")] {
        for stop in ["*done", "_is_blocked(", "_held_t", "sce_link_deframe_step("] {
            assert!(
                !code.contains(stop),
                "the {which} link that drops writes no {stop}:\n{code}"
            );
        }
    }
}

/// The policies are the C11 lane's: the inbox a Rust machine's link is pumped
/// into takes every event, so the Rust link of one policy differs from
/// another's only where it names the policy. Red if the Rust lane writes a
/// stop its inbox never asks for.
#[test]
fn the_rust_link_of_a_policy_differs_from_another_s_only_where_it_names_it() {
    for name in [
        "link_events_blocking.scxml",
        "link_events_stream_blocking.scxml",
    ] {
        // One directory for both, so each is generated from the same path.
        let dir = tempfile::tempdir().expect("a scratch directory");
        write_with(dir.path(), "block");
        let blocks = link(dir.path(), name, Language::Rust);
        write_with(dir.path(), "drop");
        let drops = link(dir.path(), name, Language::Rust);
        assert!(
            blocks.contains("pub const BACKPRESSURE: &'static str = \"block\";"),
            "{name} says its policy:\n{blocks}"
        );
        assert_eq!(
            blocks.lines().count(),
            drops.lines().count(),
            "{name} has as many lines under either policy"
        );
        for (block, drop) in blocks.lines().zip(drops.lines()) {
            assert!(
                block == drop || block.replace("block", "drop") == drop,
                "{name} differs past the name of its policy:\n{block}\n{drop}"
            );
        }
    }
}

/// The machine's post of a row's event of a link that blocks offers the event
/// to its inbox and counts no refusal where the inbox has no room, nor where
/// the latch of the instance holds a refusal the event may not pass: the pump
/// keeps the event and hands it on again, so nothing was refused. The post of
/// a link that drops counts both. Red if `_refused_inbox_posts` counts an
/// event the link did not lose.
#[test]
fn the_c11_machine_counts_no_refusal_for_an_event_its_blocking_link_keeps() {
    const POST: &str = "SCE_SM_FN sce_link_post_t link_events_blocker_post_blocking(";
    let (blocking, blocks) = machine_under("block");
    assert!(blocks, "the machine's model says its link blocks");
    let post = function(&blocking, POST);
    in_order(
        post,
        &[
            "sce_link_latch_holds(&sm->link_latches.blocking_latches[instance.slot], instance.generation)) {",
            "return SCE_LINK_POST_FULL;",
            "return sce_inbox_offer_with(&sm->inbox, (unsigned char *)sm->inbox_slots, sizeof(sm->inbox_slots[0]),",
            "link_events_blocker_post_write_blocking, &posted)",
            "? SCE_LINK_POST_TAKEN",
            ": SCE_LINK_POST_FULL;",
        ],
    );
    for counted in ["sce_inbox_count_refusal(", "sce_inbox_post_with("] {
        assert!(
            !post.contains(counted),
            "an event the pump keeps is no post the inbox refused ({counted}):\n{post}"
        );
    }

    let (dropping, blocks) = machine_under("drop");
    assert!(!blocks, "the machine's model says its link does not block");
    let post = function(&dropping, POST);
    in_order(
        post,
        &[
            "sce_link_latch_holds(&sm->link_latches.blocking_latches[instance.slot], instance.generation)) {",
            "sce_inbox_count_refusal(&sm->inbox);",
            "return SCE_LINK_POST_FULL;",
            "return sce_inbox_post_with(&sm->inbox, (unsigned char *)sm->inbox_slots, sizeof(sm->inbox_slots[0]),",
            "link_events_blocker_post_write_blocking, &posted)",
        ],
    );
    assert!(
        !post.contains("sce_inbox_offer_with("),
        "an event a link that drops loses is a post the inbox refused:\n{post}"
    );
}
