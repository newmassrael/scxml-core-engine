// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A link with an `<sce:rx-pool>` gathers each frame it receives in a slot of
//! the pool and lends the slot to the frame's events (docs/adr/0111, D2 and D4,
//! amendment of 2026-12-08).
//!
//! The link is written with a second receive path, `pump_over` in the Rust lane
//! and `<link>_pump_over` in the C11 lane's `<link>_over.h`, handed a pool of
//! its receive pool's lending type and a world that writes where it is told. It
//! is written only where a call may fill the pool's slots: for a pool the link
//! imports, whose cache policy it reads, and which maintains no cache.
//!
//! The committed documents are
//! `tests/forge/conformance/link_events/link_events_gathered.scxml`, a stream
//! its framer's header frames, `link_events_gathered_blocking.scxml`, the same
//! under `block`, `link_events_gathered_datagram.scxml`, a datagram link, and
//! `link_events_rx_pool.scxml`, the pool the three receive into. A link that
//! has no such path is a copy of one of them with the one thing that takes it
//! away edited in.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// The links, their receive pool, and the codecs the links read.
const DOCUMENTS: &[&str] = &[
    "link_events_gathered.scxml",
    "link_events_gathered_blocking.scxml",
    "link_events_gathered_datagram.scxml",
    "link_events_rx_pool.scxml",
    "link_events_frame.scxml",
    "stream_header_frame.scxml",
    "stream_header_message.scxml",
];

/// The stream link, the datagram link, and their pool.
const STREAM: &str = "link_events_gathered.scxml";
const DATAGRAM: &str = "link_events_gathered_datagram.scxml";
const POOL: &str = "link_events_rx_pool.scxml";

/// A document, what it writes, and what a copy of it writes in its place.
type Edit = (&'static str, &'static str, &'static str);

/// The files of the link `name` for `language`, generated from the committed
/// documents, with `edit` made in the copy of the document it names, and under
/// `options`.
fn generated_with(
    name: &str,
    language: Language,
    edit: Option<Edit>,
    options: &sce_build::ForgeCompileOptions,
) -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for document in DOCUMENTS {
        let mut text = std::fs::read_to_string(fixtures().join(document)).expect("read a document");
        if let Some((edited, from, to)) = edit {
            if edited == *document {
                assert!(text.contains(from), "{document} writes {from}");
                text = text.replace(from, to);
            }
        }
        std::fs::write(dir.path().join(document), text).expect("write a document");
    }
    sce_build::compile_forge_file(&dir.path().join(name), language, &[], options)
        .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {refused}"))
        .files
}

/// The files of the committed link `name` for `language`.
fn generated(name: &str, language: Language) -> Vec<(String, String)> {
    generated_with(
        name,
        language,
        None,
        &sce_build::ForgeCompileOptions::default(),
    )
}

/// The one file the Rust lane writes of a link.
fn rust_link(files: &[(String, String)]) -> &str {
    let [(_, code)] = files else {
        panic!("the Rust lane writes a link as one file");
    };
    code
}

/// The lending header of a C11 pool, `<pool>_over.h`, among the files of its
/// generation.
fn c11_pool_over(files: &[(String, String)]) -> &str {
    files
        .iter()
        .find(|(name, _)| name.ends_with("_over.h"))
        .map(|(_, code)| code.as_str())
        .unwrap_or_else(|| panic!("a C11 pool writes its lending header `_over.h`"))
}

/// The header of a C11 link and the header of what it does over a pool that
/// lends.
fn c11_link(files: &[(String, String)]) -> (&str, &str) {
    let [(_, header), (over_name, over)] = files else {
        panic!("a C11 link that receives over a pool writes its header and its `_over.h`");
    };
    assert!(over_name.ends_with("_over.h"), "{over_name}");
    (header.as_str(), over.as_str())
}

fn assert_has(code: &str, needle: &str) {
    assert!(
        code.contains(needle),
        "expected `{needle}` in the generated link; full source:\n{code}"
    );
}

fn assert_lacks(code: &str, needle: &str) {
    assert!(
        !code.contains(needle),
        "expected no `{needle}` in the generated link; full source:\n{code}"
    );
}

/// The definition in `code` of the function whose head starts with `head`, to
/// the line that closes its body.
fn function<'c>(code: &'c str, head: &str) -> &'c str {
    let start = code
        .find(head)
        .unwrap_or_else(|| panic!("the lane writes {head}:\n{code}"));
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

/// The Rust stream link is pumped over a pool of its receive pool's lending
/// type: the pool's own operations arm a slot at the pool's slot length, run
/// the two edges of the context that writes it once the frame is whole, and
/// lend it with the delivery's hold; `inject` is handed the slot's index before
/// what `pump` hands it. Red if the link names another pool's type, lends
/// with no hold or more than one, or hands a frame on before the slot is lent.
#[test]
fn the_rust_stream_link_is_pumped_over_its_receive_pool() {
    let files = generated(STREAM, Language::Rust);
    let code = rust_link(&files);
    assert_has(
        code,
        "use sce_link_runtime::gather::{Datagram, Gather, Gathered, LinkFill, RxLend};",
    );
    assert_has(
        code,
        "struct LinkEventsGatheredRxLend<'p, St: super::link_events_rx_pool::SlotStore>(\
         &'p super::link_events_rx_pool::LinkEventsRxPool<St>);",
    );
    assert_has(
        code,
        "    type Armed = super::link_events_rx_pool::Slot<super::link_events_rx_pool::DmaArmedRx, u64>;",
    );
    in_order(
        function(code, "    unsafe fn lend(&self, slot: Self::Armed)"),
        &[
            "let number = slot.index().slot as usize;",
            "unsafe { slot.dma_start_rx(self.0) };",
            "let whole = unsafe { self.0.rx_complete(number) }?;",
            "let index = match whole.lend(self.0, 1) {",
            "whole.pool_return(self.0);",
            "let span = self.0.lent(index)?;",
        ],
    );
    assert_has(code, "        self.0.link_arm_rx(self.0.slot_len()).ok()");
    assert_has(
        code,
        "    gather: Gather<super::link_events_rx_pool::Slot<super::link_events_rx_pool::DmaArmedRx, u64>>,",
    );
    assert_has(code, "            gather: Gather::new(),");
    in_order(
        function(code, "    pub fn pump_over<St, I, R>("),
        &[
            "pool: &super::link_events_rx_pool::LinkEventsRxPool<St>,",
            "St: super::link_events_rx_pool::SlotStore,",
            "W: LinkFill,",
            "I: FnMut(super::link_events_rx_pool::SlotIndex, &LinkEventsGatheredReceived<",
            "self.driver.poll(deadline_us);",
            "let lend = LinkEventsGatheredRxLend(pool);",
            "if pool.slot_len() < FRAME_LENGTH.header {",
            "reason: LinkEventsGatheredRefusalReason::Oversize,",
            "return 0;",
            "self.gather.stream(",
            "&mut self.deframe,",
            "&FRAME_LENGTH,",
            "|_| Ok::<(), core::convert::Infallible>(()),",
            "Gathered::Frame { index, frame } => {",
            "inject(index, received, decoded)",
            "Gathered::Oversize { header, .. } => refuse_oversize(header, &mut refused),",
            "Gathered::Refused { refused: never, .. } => match never {},",
            "Gathered::Lost { .. } => {}",
        ],
    );
    // No header of this framing can be refused, so no refusal closes the
    // instance and nothing asks whether the stream is lost.
    assert_lacks(code, "closes: ");
    assert_lacks(code, "pub fn is_lost(");
    assert_has(code, "    pub fn is_starved(&self) -> bool {");
    assert_has(
        code,
        "    pub fn close_over<St: super::link_events_rx_pool::SlotStore>(\
         &mut self, pool: &super::link_events_rx_pool::LinkEventsRxPool<St>) {",
    );
    // The first pump stays: an instance is pumped one way or the other.
    assert_has(code, "        slot: &mut [u8],");
    assert_lacks(code, "self.gather.datagrams(");
}

/// The Rust datagram link asks its world for one datagram at a time, and one
/// longer than a slot of the pool is refused as oversize by the framer's path,
/// with no value of the framer and the instance staying open. Red if a
/// datagram link reads through a stream's reader, or an oversize datagram is
/// handed to the rows.
#[test]
fn the_rust_datagram_link_is_pumped_over_its_receive_pool() {
    let files = generated(DATAGRAM, Language::Rust);
    let code = rust_link(&files);
    in_order(
        function(code, "    pub fn pump_over<St, I, R>("),
        &[
            "self.driver.poll(deadline_us);",
            "let lend = LinkEventsGatheredDatagramRxLend(pool);",
            "self.gather.datagrams(&lend, &mut self.driver, |datagram| match datagram {",
            "Datagram::Frame { index, frame } => {",
            "inject(index, received, decoded)",
            "Datagram::Oversize { .. } => refused(&LinkEventsGatheredDatagramRefusal {",
            "path: LinkEventsGatheredDatagramRefusalPath::LinkEventsFrame,",
            "reason: LinkEventsGatheredDatagramRefusalReason::Oversize,",
            "offset: 0,",
            "header: None,",
            "}),",
        ],
    );
    assert_lacks(code, "closes: ");
    assert_has(
        code,
        "    /// Or a datagram received over the receive pool is longer than a slot of",
    );
    assert_lacks(code, "self.gather.stream(");
    assert_lacks(code, "Deframe");
}

/// The C11 stream link keeps what its instance holds between two pumps in its
/// own header, which includes no pool, and has its pump over the pool in
/// `<link>_over.h`, which includes the pool's lending form: the pool's
/// operations as the runtime's reader calls them, `inject` handed the slot's
/// index first, and the pump giving the driver its tick before it reads. Red
/// if the link's own header includes the pool, if the lent slot has no hold or
/// more than one, or if the reader is handed another world than the driver's.
#[test]
fn the_c11_stream_link_is_pumped_over_its_receive_pool() {
    let files = generated(STREAM, Language::C11);
    let (header, over) = c11_link(&files);
    assert_has(header, "#include \"sce/c/forge/link_gather.h\"");
    assert_has(
        header,
        "    sce_link_gather_t gather;\n} link_events_gathered_link_t;",
    );
    assert_has(header, "    sce_link_gather_init(&self->gather);");
    assert_has(
        header,
        "static inline void link_events_gathered_refuse_header(link_events_gathered_refused_fn refused, void *ctx,\n    \
         const uint8_t *bytes, size_t len) {",
    );
    // No header of this framing can be refused: the gathered reader hands on
    // none as lost.
    assert_lacks(over, "SCE_LINK_GATHERED_LOST");
    assert_lacks(header, "link_events_rx_pool");
    assert_lacks(header, "_pump_over(");

    assert_has(over, "#include \"link_events_gathered.h\"");
    assert_has(over, "#include \"link_events_rx_pool_over.h\"");
    assert_lacks(over, "link_events_tx_pool");
    assert_lacks(over, "_link_send");
    // The link gathers by the operations the pool's lending header gives
    // every link that receives into it, in C and in C++ (docs/adr/0233, D9
    // step 2), and writes none of its own.
    assert_has(
        over,
        "        link_events_rx_pool_over_rx_arm, link_events_rx_pool_over_rx_room, \
         link_events_rx_pool_over_rx_lend,\n        link_events_rx_pool_over_rx_give_back, \
         link_events_rx_pool_over_rx_release};",
    );
    assert_lacks(over, "link_events_gathered_rx_lend(");
    let pool_files = generated(POOL, Language::C11);
    let pool = c11_pool_over(&pool_files);
    in_order(
        function(
            pool,
            "static inline const uint8_t *link_events_rx_pool_over_rx_lend(",
        ),
        &[
            "size_t idx = slot->idx;",
            "if (!link_events_rx_pool_over_dma_start_rx(over, slot)) {",
            "whole = link_events_rx_pool_over_rx_complete(over, idx);",
            "*index = link_events_rx_pool_over_lend(over, &whole, 1u);",
            "(void)link_events_rx_pool_over_pool_return(over, &whole);",
            "return link_events_rx_pool_over_lent(over, *index).ptr;",
        ],
    );
    assert_has(
        pool,
        "    *slot = link_events_rx_pool_over_link_arm_rx(over, link_events_rx_pool_over_slot_len(over));",
    );
    assert_has(
        over,
        "typedef void (*link_events_gathered_inject_over_fn)(void *ctx, sce_slot_index_t frame,",
    );
    in_order(
        function(
            over,
            "static inline bool link_events_gathered_over_gathered(",
        ),
        &[
            "if (gathered->kind == SCE_LINK_GATHERED_FRAME) {",
            "reading->frame = gathered->index;",
            "reading->injected += link_events_gathered_deliver(gathered->bytes, gathered->len, \
             link_events_gathered_over_inject,",
            "link_events_gathered_refuse_header(reading->refused, reading->ctx, gathered->bytes, gathered->len);",
        ],
    );
    let pump = function(
        over,
        "static inline size_t link_events_gathered_link_pump_over(",
    );
    in_order(
        pump,
        &[
            "link_events_gathered_link_t *self, link_events_rx_pool_over_t *pool, sce_forge_link_fill_fn fill, \
             uint32_t deadline_us,",
            "link_events_gathered_inject_over_fn inject, link_events_gathered_refused_fn refused, void *ctx) {",
            "sce_link_header_length_t length = link_events_gathered_frame_length();",
            "if (link_events_rx_pool_over_slot_len(pool) < length.header) {",
            "LINK_EVENTS_GATHERED_REFUSAL_REASON_OVERSIZE, SCE_FORGE_CODEC_OK, 0u, NULL);",
            "return 0u;",
            "self->driver.ops->poll(self->driver.self, deadline_us);",
            "sce_link_gather_stream(&self->gather, &self->deframe, &length, link_events_gathered_rx_pool_ops(), \
             pool, fill,",
            "self->driver.self, NULL, link_events_gathered_over_gathered, &reading);",
            "return reading.injected;",
        ],
    );
    assert!(
        !pump.contains("sce_link_gather_resume("),
        "a link that drops holds no frame to hand on again:\n{pump}"
    );
    assert_has(
        over,
        "static inline bool link_events_gathered_link_is_starved(const link_events_gathered_link_t *self) {",
    );
    assert_has(
        over,
        "static inline void link_events_gathered_link_close_over(link_events_gathered_link_t *self, \
         link_events_rx_pool_over_t *pool) {",
    );
}

/// Under `block` the C11 pump over the pool hands the frame an earlier pump
/// stopped at on again before it gives the driver its tick, and reads nothing
/// while the consumer still takes no event of it; `inject` answers whether the
/// consumer took the event, and the link says it is blocked while a frame
/// waits in its slot. Red if the driver is ticked or the world asked while a
/// frame waits, or if the stop is not seen by `is_blocked`.
#[test]
fn the_c11_link_that_blocks_hands_the_frame_in_its_slot_on_before_it_reads() {
    let files = generated("link_events_gathered_blocking.scxml", Language::C11);
    let (header, over) = c11_link(&files);
    assert_has(
        header,
        "    return self->held.blocked || sce_link_gather_is_blocked(&self->gather);",
    );
    assert_has(
        over,
        "typedef bool (*link_events_gathered_blocking_inject_over_fn)(void *ctx, sce_slot_index_t frame,",
    );
    assert_has(
        over,
        "    return reading->inject(reading->ctx, reading->frame, received, decoded);",
    );
    assert_has(
        over,
        "        return link_events_gathered_blocking_deliver(gathered->bytes, gathered->len, \
         link_events_gathered_blocking_over_inject,\n            \
         link_events_gathered_blocking_over_refused, reading, gathered->done, &reading->injected);",
    );
    in_order(
        function(
            over,
            "static inline size_t link_events_gathered_blocking_link_pump_over(",
        ),
        &[
            "if (!sce_link_gather_resume(&self->gather, link_events_gathered_blocking_rx_pool_ops(), pool, \
             link_events_gathered_blocking_over_gathered,",
            "return reading.injected;",
            "self->driver.ops->poll(self->driver.self, deadline_us);",
            "sce_link_gather_stream(&self->gather, &self->deframe, &length,",
            "return reading.injected;",
        ],
    );
}

/// The C11 datagram link asks its world for one datagram at a time, and
/// refuses one longer than a slot of the pool as oversize by the framer's
/// path. Red if it reads through a stream's reader, or names a header's
/// refusal it does not have.
#[test]
fn the_c11_datagram_link_is_pumped_over_its_receive_pool() {
    let files = generated(DATAGRAM, Language::C11);
    let (header, over) = c11_link(&files);
    assert_lacks(header, "_refuse_header(");
    in_order(
        function(
            over,
            "static inline bool link_events_gathered_datagram_over_gathered(",
        ),
        &[
            "reading->injected += link_events_gathered_datagram_deliver(gathered->bytes, gathered->len, \
             link_events_gathered_datagram_over_inject,",
            "link_events_gathered_datagram_refuse(reading->refused, reading->ctx, \
             LINK_EVENTS_GATHERED_DATAGRAM_REFUSAL_PATH_LINK_EVENTS_FRAME,",
            "LINK_EVENTS_GATHERED_DATAGRAM_REFUSAL_REASON_OVERSIZE, SCE_FORGE_CODEC_OK, 0u, NULL);",
        ],
    );
    in_order(
        function(
            over,
            "static inline size_t link_events_gathered_datagram_link_pump_over(",
        ),
        &[
            "self->driver.ops->poll(self->driver.self, deadline_us);",
            "sce_link_gather_datagrams(&self->gather, link_events_gathered_datagram_rx_pool_ops(), pool, fill, \
             self->driver.self,",
            "link_events_gathered_datagram_over_gathered, &reading);",
        ],
    );
    assert_lacks(over, "sce_link_gather_stream(");
    assert_lacks(over, "_frame_length()");
}

/// The judged link, a framer whose closed enum can refuse a header, given the
/// committed receive pool, its length counting the whole frame where
/// `counts_frame` says so, and generated for `language`.
fn judged_over_a_pool(language: Language, counts_frame: bool) -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for document in [
        "link_events_kind.scxml",
        "link_events_kinded_frame.scxml",
        "link_events_rx_pool.scxml",
    ] {
        let text = std::fs::read_to_string(fixtures().join(document)).expect("read a document");
        std::fs::write(dir.path().join(document), text).expect("write a document");
    }
    let mut link = std::fs::read_to_string(fixtures().join("link_events_judged.scxml"))
        .expect("read the judged link");
    let mut edits = vec![
        (
            r#"<sce:import as="link_events_kinded_frame" src="link_events_kinded_frame.scxml" kind="codec"/>"#,
            r#"<sce:import as="link_events_kinded_frame" src="link_events_kinded_frame.scxml" kind="codec"/>
  <sce:import as="link_events_rx_pool" src="link_events_rx_pool.scxml" kind="buffer-pool"/>"#,
        ),
        (
            r#"<sce:instances capacity="1"/>"#,
            r#"<sce:instances capacity="1"/>
  <sce:rx-pool ref="link_events_rx_pool"/>"#,
        ),
    ];
    if counts_frame {
        edits.push((
            r#"length-field="payload_len"/>"#,
            r#"length-field="payload_len" length-counts="frame"/>"#,
        ));
    }
    for (from, to) in edits {
        assert!(link.contains(from), "the judged link writes {from}");
        link = link.replace(from, to);
    }
    std::fs::write(dir.path().join("link_events_judged.scxml"), link).expect("write the link");
    sce_build::compile_forge_file(
        &dir.path().join("link_events_judged.scxml"),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| {
        panic!("the judged link over a pool generates for {language:?}: {refused}")
    })
    .files
}

/// A Rust link whose framer judges each header, pumped over its receive pool,
/// hands the gathering reader the judgment by name and refuses a header the
/// judgment refused by the refusal the reader hands on: the header is decoded
/// once, to judge it, and the refusal decodes nothing. A length that counts
/// the frame adds the refusal of a short length, which the judgment was not
/// asked of. Red if the refused header is judged or decoded again for its
/// refusal, or the judgment is handed as a test of whether a header decodes.
#[test]
fn a_rust_link_over_a_pool_refuses_a_judged_header_by_the_judgment_s_refusal() {
    for counts_frame in [false, true] {
        let files = judged_over_a_pool(Language::Rust, counts_frame);
        let code = rust_link(&files);
        let pump = function(code, "    pub fn pump_over<St, I, R>(");
        in_order(
            pump,
            &[
                "self.gather.stream(",
                "&FRAME_LENGTH,",
                "judge_header,",
                "Gathered::Oversize { header, .. } => refuse_oversize(header, &mut refused),",
                "Gathered::Refused { header, refused: error } => refuse_lost(header, error, &mut refused),",
            ],
        );
        if counts_frame {
            assert_has(
                pump,
                "Gathered::Lost { header } => refuse_short(header, &mut refused),",
            );
        } else {
            assert_has(pump, "Gathered::Lost { .. } => {}");
            assert_lacks(code, "fn refuse_short");
        }
        assert_eq!(
            code.matches("judge_header(").count(),
            1,
            "the judgment is written with its arguments in its definition alone:\n{code}"
        );
        assert_lacks(function(code, "fn refuse_lost<R>("), "decode(");
    }
}

/// The C11 link of a framer that judges each header, pumped over its receive
/// pool, hands the gathering reader the judgment, and refuses a header the
/// judgment refused by the status the reader hands on with it, with no decode
/// of its own. Red if the refusal of a refused header decodes it again.
#[test]
fn a_c11_link_over_a_pool_refuses_a_judged_header_by_the_judgment_s_refusal() {
    for counts_frame in [false, true] {
        let files = judged_over_a_pool(Language::C11, counts_frame);
        let (header, over) = c11_link(&files);
        in_order(
            function(over, "static inline size_t link_events_judged_link_pump_over("),
            &[
                "sce_link_gather_stream(&self->gather, &self->deframe, &length,",
                "self->driver.self, link_events_judged_judge_header, link_events_judged_over_gathered, &reading);",
            ],
        );
        assert_has(
            over,
            "link_events_judged_refuse_header(reading->refused, reading->ctx, gathered->bytes, gathered->len,\n        \
             gathered->kind == SCE_LINK_GATHERED_LOST, gathered->refused);",
        );
        let refuse = function(
            header,
            "static inline void link_events_judged_refuse_header(",
        );
        let start = refuse
            .find("    if (lost) {")
            .unwrap_or_else(|| panic!("the refusal has a lost branch:\n{refuse}"));
        let lost = &refuse[start..];
        let lost = &lost[..lost
            .find("        return;\n    }\n")
            .unwrap_or_else(|| panic!("the lost branch returns:\n{refuse}"))];
        assert_has(lost, "(sce_forge_codec_status_t)judged, len, NULL, true);");
        // The one decode of a lost header is that of a short length, which
        // the judgment was not asked of.
        assert_eq!(
            lost.matches("_decode(").count(),
            usize::from(counts_frame),
            "{lost}"
        );
    }
}

/// What takes the pump over the pool away from a committed link: why, the
/// link, and the one thing edited into a copy of the documents.
fn without_a_pump_over() -> [(&'static str, &'static str, Edit); 3] {
    [
        (
            "a pool that maintains a cache, whose completion invalidates what a call wrote",
            STREAM,
            (
                POOL,
                "<sce:cache-policy>none</sce:cache-policy>",
                "<sce:cache-policy>maintain</sce:cache-policy>",
            ),
        ),
        (
            "a pool the link names and does not import, whose cache policy it cannot read",
            STREAM,
            (
                STREAM,
                "  <sce:import as=\"link_events_rx_pool\" src=\"link_events_rx_pool.scxml\" kind=\"buffer-pool\"/>\n",
                "",
            ),
        ),
        (
            "a link with no inbound row, which injects nothing",
            DATAGRAM,
            (
                DATAGRAM,
                "    <sce:inbound event=\"parcel.hello\" when=\"decoded.msg_id === 0x02\"/>\n    \
                 <sce:inbound event=\"parcel.any\"/>\n",
                "    <sce:outbound event=\"parcel.send\" encode=\"link_events_frame\"/>\n",
            ),
        ),
    ]
}

/// A link is pumped over its receive pool only where a call may fill the
/// pool's slots and there is an event to lend them to: not for a pool that
/// maintains a cache, not for one the link does not import, and not for a
/// link with no inbound row. Such a link is written as it was before the
/// path existed, the C11 one as its header alone. A pool in a region that is
/// not cached is a call's to fill as a CPU-managed one is. Red if a path is
/// written whose slots a bus master's completion would empty, or whose pool
/// the link cannot name.
#[test]
fn a_link_is_pumped_over_its_receive_pool_only_where_a_call_may_fill_it() {
    let options = sce_build::ForgeCompileOptions::default();
    for (why, link, edit) in without_a_pump_over() {
        let rust = generated_with(link, Language::Rust, Some(edit), &options);
        let code = rust_link(&rust);
        for gone in ["pump_over", "gather::", "Gather<", "RxLend", "is_starved"] {
            assert!(
                !code.contains(gone),
                "{why}: the Rust link writes no {gone}:\n{code}"
            );
        }
        let c11 = generated_with(link, Language::C11, Some(edit), &options);
        let [(name, header)] = c11.as_slice() else {
            panic!("{why}: the C11 link is its header alone");
        };
        assert_eq!(*name, link.replace(".scxml", ".h"), "{why}");
        for gone in ["link_gather.h", "sce_link_gather_t", "pump_over"] {
            assert!(
                !header.contains(gone),
                "{why}: the C11 link writes no {gone}:\n{header}"
            );
        }
    }

    let uncached = (
        POOL,
        "<sce:cache-policy>none</sce:cache-policy>",
        "<sce:cache-policy>non-cacheable</sce:cache-policy>",
    );
    let rust = generated_with(STREAM, Language::Rust, Some(uncached), &options);
    assert_has(rust_link(&rust), "    pub fn pump_over<St, I, R>(");
    let c11 = generated_with(STREAM, Language::C11, Some(uncached), &options);
    let (_, over) = c11_link(&c11);
    assert_has(
        over,
        "static inline size_t link_events_gathered_link_pump_over(",
    );
}

/// A listener link's sibling half carries the same events, so it is pumped
/// over the pool as the listener half is, with a reader of its own. Red if
/// the sibling half is written without the path, or shares the listener
/// half's reader.
#[test]
fn a_listener_link_s_sibling_half_is_pumped_over_the_pool_too() {
    let options = sce_build::ForgeCompileOptions {
        listener_links: Some(std::iter::once("link_events_gathered".to_string()).collect()),
        ..sce_build::ForgeCompileOptions::default()
    };

    let rust = generated_with(STREAM, Language::Rust, None, &options);
    let code = rust_link(&rust);
    assert_eq!(
        code.matches("    pub fn pump_over<St, I, R>(").count(),
        2,
        "each half has its pump over the pool:\n{code}"
    );
    assert_eq!(
        code.matches("            gather: Gather::new(),").count(),
        2,
        "each half has a reader of its own:\n{code}"
    );

    let c11 = generated_with(STREAM, Language::C11, None, &options);
    let (header, over) = c11_link(&c11);
    assert_has(
        header,
        "    sce_link_gather_t gather;\n} link_events_gathered_established_session_t;",
    );
    assert_eq!(
        header
            .matches("    sce_link_gather_init(&self->gather);")
            .count(),
        2,
        "each half's reader is made by its init:\n{header}"
    );
    for written in [
        "static inline size_t link_events_gathered_established_session_pump_over(",
        "static inline bool link_events_gathered_established_session_is_starved(",
        "static inline void link_events_gathered_established_session_close_over(",
    ] {
        assert_has(over, written);
    }
}
