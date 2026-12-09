// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A link carries the events it declares (SCE Protocol-Synthesis RFC
//! link section, "Codegen contract", docs/adr/0106 #142): the receive path
//! `driver.poll() -> bytes -> framer.decode() -> event inject` and the
//! transmit path `event extract -> encode -> pool slot -> driver.send()`, on
//! the two backends that generate a link (Rust and C11), with the codecs read
//! through the link's own `<sce:import>`.

use std::fs;
use std::path::Path;
use tempfile::tempdir;

use sce_build::compile_forge_with_imports;
use sce_build::forge::error::ForgeError;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A fixed-layout codec of three bytes: what every link here frames by.
const FRAMER: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_frame_codec">
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="payload_len" sce:type="uint16" sce:byte="1" sce:bit-size="16"/>
  </datamodel>
</scxml>"##;

/// A transmit pool whose slot holds the framer's three bytes.
const TX_POOL: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="scout_tx_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
</scxml>"##;

/// The body of a greeting behind the framer's bytes (docs/adr/0111, D1): a
/// peer id, then a version where its caller says the greeting is wide.
const GREETING: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_greeting">
  <sce:flag-inputs>
    <sce:flag-input name="wide" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="peer" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="version" sce:type="uint16" sce:byte="1" sce:bit-size="16"
               sce:present-if="wide"/>
  </datamodel>
</scxml>"##;

/// An entry of the list [`BATCH`] carries.
const ITEM: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_item">
  <datamodel>
    <sce:field id="seq" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"##;

/// A body that carries a list (docs/adr/0111, D1): a count, then that many
/// entries of [`ITEM`], at most four.
const BATCH: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_batch">
  <sce:import as="scout_item" src="scout_item.scxml" kind="codec"/>
  <datamodel>
    <sce:field id="count" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="items" type="scout_item" sce:byte="1" count="count" max-count="4"/>
  </datamodel>
</scxml>"##;

/// A codec with no largest frame: a byte string to the end of the frame that
/// states no bound (docs/adr/0077 §7).
const OPEN: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_open">
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail"/>
  </datamodel>
</scxml>"##;

/// A link named `udp_scout` with `body` after its framer import, its class,
/// its framer and its policy.
fn link(body: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:import as="scout_frame_codec" src="scout_frame_codec.scxml" kind="codec"/>
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
{body}
</scxml>"##
    )
}

const INBOUND: &str = r##"  <sce:events>
    <sce:inbound event="scout.hello.received" when="decoded.msg_id === 0x02"/>
    <sce:inbound event="scout.any.received"/>
  </sce:events>"##;

const OUTBOUND: &str = r##"  <sce:events>
    <sce:outbound event="scout.query.send" encode="scout_frame_codec"/>
  </sce:events>"##;

const OUTBOUND_THROUGH_POOL: &str = r##"  <sce:import as="scout_tx_pool" src="scout_tx_pool.scxml" kind="buffer-pool"/>
  <sce:tx-pool ref="scout_tx_pool"/>
  <sce:events>
    <sce:outbound event="scout.query.send" encode="scout_frame_codec"/>
  </sce:events>"##;

/// A batching transmit side (docs/adr/0111, D3 and D4): two stages, a
/// two-byte headroom, and the room and closed events of its instances, with
/// no idle event.
const BATCHING: &str = r##"  <sce:import as="scout_tx_pool" src="scout_tx_pool.scxml" kind="buffer-pool"/>
  <sce:tx-pool ref="scout_tx_pool" headroom="2"/>
  <sce:stages count="2"/>
  <sce:tx-room event="scout.room"/>
  <sce:closed event="scout.closed"/>
  <sce:events>
    <sce:outbound event="scout.query.send" encode="scout_frame_codec"/>
  </sce:events>"##;

/// The one file a link writes when it sends through no pool's lending form.
fn generate(body: &str, lang: Language) -> Result<String, ForgeError> {
    let mut files = generate_files(body, lang)?;
    assert_eq!(
        files.len(),
        1,
        "a link emits one file: {:?}",
        files.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    Ok(files.remove(0).1)
}

/// Every file a link writes, by name.
fn generate_files(body: &str, lang: Language) -> Result<Vec<(String, String)>, ForgeError> {
    let dir = tempdir().expect("tempdir");
    fs::write(dir.path().join("scout_frame_codec.scxml"), FRAMER).expect("write framer");
    fs::write(dir.path().join("scout_tx_pool.scxml"), TX_POOL).expect("write pool");
    fs::write(dir.path().join("scout_greeting.scxml"), GREETING).expect("write greeting");
    fs::write(dir.path().join("scout_item.scxml"), ITEM).expect("write item");
    fs::write(dir.path().join("scout_batch.scxml"), BATCH).expect("write batch");
    fs::write(dir.path().join("scout_open.scxml"), OPEN).expect("write open");
    compile(&link(body), lang, dir.path())
}

fn compile(
    scxml: &str,
    lang: Language,
    base_dir: &Path,
) -> Result<Vec<(String, String)>, ForgeError> {
    let out = compile_forge_with_imports(
        scxml,
        DocumentLabel::symmetric("udp_scout"),
        lang,
        base_dir,
        &ForgeCompileOptions::default(),
    )
    .map_err(|e| e.error)?;
    Ok(out.files)
}

/// The line after the `when` row's comment opens with `opening` and reads the
/// decoded frame's field.
fn assert_guarded_by_the_decoded_frame(body: &str, opening: &str) {
    let comment = "`<sce:inbound event=\"scout.hello.received\">` when it holds.";
    let at = body
        .find(comment)
        .unwrap_or_else(|| panic!("the `when` row is commented; full source:\n{body}"));
    let guard = body[at..].lines().nth(1).unwrap_or_default();
    assert!(
        guard.starts_with(opening) && guard.contains("decoded.msg_id"),
        "the `when` row is an `if` over the decoded frame, got `{guard}`; full source:\n{body}"
    );
}

fn assert_has(body: &str, needle: &str) {
    assert!(
        body.contains(needle),
        "expected `{needle}` in the generated link; full source:\n{body}"
    );
}

// ─── Rust ───────────────────────────────────────────────────────────

#[test]
fn rust_receive_path_decodes_with_the_framer_and_injects_every_row_that_holds() {
    let body = generate(INBOUND, Language::Rust).expect("rust link with inbound rows");
    assert_has(&body, "use super::scout_frame_codec::ScoutFrameCodec;");
    assert_has(&body, "pub enum UdpScoutInbound {");
    assert_has(
        &body,
        "Self::ScoutHelloReceived => \"scout.hello.received\",",
    );
    assert_has(&body, "pub fn pump<I, R>(");
    assert_has(&body, "I: FnMut(&UdpScoutReceived<'_>, &ScoutFrameCodec),");
    assert_has(&body, "self.driver.poll(deadline_us);");
    assert_has(&body, "ScoutFrameCodec::decode(&mut cursor)");
    // docs/adr/0111, D2: a frame the framer refuses is handed on as the
    // refusal record, naming the framer.
    assert_has(
        &body,
        "injected += deliver(frame.data, &mut inject, &mut refused);",
    );
    assert_has(&body, "R: FnMut(&UdpScoutRefusal<'_>),");
    assert_has(&body, "path: UdpScoutRefusalPath::ScoutFrameCodec,");
    assert_has(&body, "reason: UdpScoutRefusalReason::Codec(error),");
    // The row with `when` is guarded by the predicate over the decoded frame;
    // the row without it injects every frame.
    assert_guarded_by_the_decoded_frame(&body, "    if ");
    assert_has(
        &body,
        "    {\n        inject(&UdpScoutReceived::ScoutAnyReceived(&decoded), &decoded);\n        injected += 1;\n    }",
    );
    // A row raises its event for every frame, so no frame is one no row
    // holds for.
    assert!(
        !body.contains("UdpScoutRefusalPath::NoRow,"),
        "a link whose every frame some row holds for refuses none as unmatched:\n{body}"
    );
    // docs/adr/0111, D1: the event is handed with the value its row carries,
    // here the framer's frame.
    assert_has(&body, "pub enum UdpScoutReceived<'v> {");
    assert_has(&body, "ScoutAnyReceived(&'v ScoutFrameCodec),");
    assert_has(
        &body,
        "Self::ScoutAnyReceived(_) => UdpScoutInbound::ScoutAnyReceived,",
    );
}

/// docs/adr/0111, D1: rows whose values are decoded by codecs of their own
/// behind the framer's bytes, one with the flag input its codec takes and one
/// that raises its event for each entry of a list.
const DECODING: &str = r##"  <sce:import as="scout_greeting" src="scout_greeting.scxml" kind="codec"/>
  <sce:import as="scout_batch" src="scout_batch.scxml" kind="codec"/>
  <sce:events>
    <sce:inbound event="session.greeting" when="decoded.msg_id === 0x11" decode="scout_greeting">
      <sce:input name="wide" expr="1"/>
    </sce:inbound>
    <sce:inbound event="session.item" when="decoded.msg_id === 0x03" decode="scout_batch" each="items"/>
  </sce:events>"##;

#[test]
fn rust_a_row_decodes_its_value_behind_the_framer_and_injects_each_entry_of_its_list() {
    let body = generate(DECODING, Language::Rust).expect("rust link whose rows decode");
    assert_has(&body, "use super::scout_greeting::ScoutGreeting;");
    // The entries' codec is not an import of the link; the row's value names
    // it, so the link brings it in.
    assert_has(&body, "use super::scout_item::ScoutItem;");
    assert_has(&body, "let mut body = cursor;");
    assert_has(&body, "match ScoutGreeting::decode(&mut body, ");
    assert_has(&body, "match ScoutBatch::decode(&mut body) {");
    assert_has(&body, "Err(error) => refused(&UdpScoutRefusal {");
    assert_has(&body, "path: UdpScoutRefusalPath::ScoutGreeting,");
    assert_has(&body, "path: UdpScoutRefusalPath::ScoutBatch,");
    // docs/adr/0111, D2: every row has a `when`, so a frame none holds for is
    // refused as unmatched.
    assert_has(&body, "let mut held = false;");
    assert_has(&body, "path: UdpScoutRefusalPath::NoRow,");
    assert_has(
        &body,
        "inject(&UdpScoutReceived::SessionGreeting(&value), &decoded);",
    );
    assert_has(&body, "for entry in value.items.list_iter() {");
    assert_has(
        &body,
        "inject(&UdpScoutReceived::SessionItem(entry), &decoded);",
    );
    assert_has(&body, "SessionGreeting(&'v ScoutGreeting");
    assert_has(&body, "SessionItem(&'v ScoutItem),");
}

/// A row held to its codec is refused for what the codec does not take, in
/// both backends, by the same words.
#[test]
fn a_row_its_codec_does_not_read_is_refused() {
    let cases: [(&str, &str); 4] = [
        (
            r##"  <sce:import as="scout_greeting" src="scout_greeting.scxml" kind="codec"/>
  <sce:events>
    <sce:inbound event="session.greeting" decode="scout_greeting"/>
  </sce:events>"##,
            "its <sce:inbound event=\"session.greeting\"> row: the codec 'scout_greeting' takes \
             the flag input 'wide', and the row binds it no <sce:input name=\"wide\"",
        ),
        (
            r##"  <sce:import as="scout_batch" src="scout_batch.scxml" kind="codec"/>
  <sce:events>
    <sce:inbound event="session.batch" decode="scout_batch">
      <sce:input name="wide" expr="1"/>
    </sce:inbound>
  </sce:events>"##,
            "its <sce:input name=\"wide\"> names no flag input of the codec 'scout_batch', \
             which takes none",
        ),
        (
            r##"  <sce:import as="scout_batch" src="scout_batch.scxml" kind="codec"/>
  <sce:events>
    <sce:inbound event="session.item" decode="scout_batch" each="count"/>
  </sce:events>"##,
            "each=\"count\" names a field of the codec 'scout_batch' that is no list",
        ),
        (
            r##"  <sce:import as="scout_batch" src="scout_batch.scxml" kind="codec"/>
  <sce:events>
    <sce:inbound event="session.any" decode="scout_batch"/>
    <sce:inbound event="session.any"/>
  </sce:events>"##,
            "its <sce:inbound event=\"session.any\"> rows carry values of two types",
        ),
    ];
    for (body, why) in cases {
        for lang in [Language::Rust, Language::C11] {
            let text = generate(body, lang)
                .expect_err("a row its codec does not read is refused")
                .to_string();
            assert!(
                text.contains("link 'udp_scout'") && text.contains(why),
                "{lang:?}: expected the refusal to say `{why}`; got {text}"
            );
        }
    }
}

#[test]
fn a_row_that_decodes_by_a_codec_the_link_does_not_import_is_refused() {
    let body = r##"  <sce:events>
    <sce:inbound event="session.greeting" decode="scout_greeting">
      <sce:input name="wide" expr="1"/>
    </sce:inbound>
  </sce:events>"##;
    for lang in [Language::Rust, Language::C11] {
        let text = generate(body, lang)
            .expect_err("a codec the link does not import is refused")
            .to_string();
        assert!(
            text.contains("scout_greeting"),
            "{lang:?}: the refusal names the codec; got {text}"
        );
    }
}

#[test]
fn rust_transmit_path_encodes_into_a_buffer_of_the_largest_encoding() {
    let body = generate(OUTBOUND, Language::Rust).expect("rust link with an outbound row");
    assert_has(&body, "pub enum UdpScoutOutbound {");
    assert_has(&body, "ScoutQuerySend(ScoutFrameCodec),");
    // What a machine that sends over the link hands the sender its host
    // registers (docs/adr/0111, D3): the link's own value, borrowing nothing.
    assert_has(&body, "pub type UdpScoutSent = UdpScoutOutbound;");
    assert_has(
        &body,
        "pub fn send(&mut self, event: &UdpScoutOutbound) -> Result<(), UdpScoutSendError> {",
    );
    assert_has(&body, "let mut buffer = [0u8; 3];");
    assert_has(
        &body,
        "UdpScoutOutbound::ScoutQuerySend(value) => value.encode(&mut sink),",
    );
    assert_has(&body, ".map_err(UdpScoutSendError::Link)");
    assert!(
        !body.contains("PoolExhausted"),
        "a link with no transmit pool has no pool to exhaust; full source:\n{body}"
    );
    assert!(
        !body.contains("pub fn pump"),
        "a link with no inbound row has no receive path; full source:\n{body}"
    );
}

/// A note behind the framer's bytes: a name, its length first, then a tag of
/// the bytes that are left. Its Rust value borrows both from the bytes it was
/// decoded of, or from its maker.
const NOTE: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="scout_note">
  <datamodel>
    <sce:field id="name_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="name" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="name_len" sce:max-size="8"/>
    <sce:field id="tag" sce:type="bytes" sce:byte="2" sce:bit-size="tail" sce:max-size="4"/>
  </datamodel>
</scxml>"##;

/// docs/adr/0111, D3: the value a machine hands the sender its host registers
/// is kept by the engine's own types, so it borrows nothing: a link whose
/// outbound value borrows names it at the lifetime that outlives every
/// borrow. Red if the alias is written without the lifetime the enum takes,
/// which does not compile, or with one a sender's type cannot name.
#[test]
fn rust_a_link_whose_outbound_value_borrows_names_the_sent_value_as_static() {
    let dir = tempdir().expect("tempdir");
    fs::write(dir.path().join("scout_frame_codec.scxml"), FRAMER).expect("write framer");
    fs::write(dir.path().join("scout_note.scxml"), NOTE).expect("write note");
    let noting = r##"  <sce:import as="scout_note" src="scout_note.scxml" kind="codec"/>
  <sce:events>
    <sce:outbound event="scout.note.send" encode="scout_note"/>
  </sce:events>"##;
    let files = compile(&link(noting), Language::Rust, dir.path())
        .expect("rust link with an outbound row whose value borrows");
    let [(_, body)] = files.as_slice() else {
        panic!("a link emits one file");
    };
    assert_has(body, "pub enum UdpScoutOutbound<'a> {");
    assert_has(body, "pub type UdpScoutSent = UdpScoutOutbound<'static>;");
}

/// docs/adr/0111 D4: a send takes its transmit pool by the pool's `TxPool`, so
/// the storage's type decides how: `&mut` the pool over its own storage, `&`
/// one that lends at run time. The link's document says nothing of it.
#[test]
fn rust_transmit_path_encodes_into_a_slot_of_the_transmit_pool() {
    let body =
        generate(OUTBOUND_THROUGH_POOL, Language::Rust).expect("rust link with a transmit pool");
    assert_has(
        &body,
        "pub fn send<TxP: super::scout_tx_pool::TxPool>(&mut self, mut tx_pool: TxP, event: &UdpScoutOutbound)",
    );
    assert_has(&body, ".tx_acquire()");
    assert_has(&body, ".ok_or(UdpScoutSendError::PoolExhausted)?;");
    assert_has(&body, "SliceSink::new(tx_pool.tx_room(&mut slot))");
    assert_has(&body, ".tx(&tx_pool.tx_bytes(&slot)[..length])");
    assert_has(&body, "tx_pool.tx_return(slot);");
}

/// A send with no transmit pool encodes into a buffer of its codec's largest
/// frame, and a codec that has none leaves no size the buffer could be: a
/// buffer of any other size refuses a frame the codec writes. The link is
/// refused, naming the codec and why it has no largest frame. Through a pool
/// the slot holds the frame, so the same row generates. Turns red where a
/// codec with no largest frame is given a buffer of a number no frame states.
#[test]
fn a_send_with_no_pool_is_refused_for_a_codec_with_no_largest_frame() {
    const IMPORT: &str = r##"  <sce:import as="scout_open" src="scout_open.scxml" kind="codec"/>"##;
    const ROW: &str = r##"  <sce:events>
    <sce:outbound event="scout.open.send" encode="scout_open"/>
  </sce:events>"##;
    let with_no_pool = format!("{IMPORT}\n{ROW}");
    for lang in [Language::Rust, Language::C11] {
        let text = generate_files(&with_no_pool, lang)
            .expect_err("a buffer of no size is refused")
            .to_string();
        assert!(
            text.contains("link 'udp_scout'")
                && text.contains(
                    "the codec 'scout_open' its outbound event 'scout.open.send' is encoded by \
                     has no largest frame"
                )
                && text.contains("field 'payload'")
                && text.contains("names no <sce:tx-pool>"),
            "{lang:?}: expected the refusal to name the codec and its field; got {text}"
        );
    }
    let through_pool = format!(
        r##"{IMPORT}
  <sce:import as="scout_tx_pool" src="scout_tx_pool.scxml" kind="buffer-pool"/>
  <sce:tx-pool ref="scout_tx_pool"/>
{ROW}"##
    );
    let files = generate_files(&through_pool, Language::Rust)
        .expect("a slot of the pool holds the frame of a codec with no largest one");
    let encodes = "UdpScoutOutbound::ScoutOpenSend(value) => value.encode(&mut sink),";
    assert!(
        files.iter().any(|(_, text)| text.contains(encodes)),
        "the send encodes the event's value into the slot: {:?}",
        files.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
}

/// docs/adr/0111, D3 and D4: a link that declares its stages lends its
/// transmit pool to the runtime's channel of instances, by the pool's own
/// lending operations, and names the events it declares for them; a link
/// that declares none has none of it.
#[test]
fn rust_batching_transmit_side_lends_its_pool_to_a_channel_of_instances() {
    let body = generate(BATCHING, Language::Rust).expect("rust link with a batching side");
    assert_has(
        &body,
        "use sce_link_runtime::batch::{Encoding, LendRefusal, LinkChannel, LinkEvent, Posts, TxLend};",
    );
    assert_has(
        &body,
        "pub struct UdpScoutLend<'p, St: super::scout_tx_pool::SlotStore>(&'p super::scout_tx_pool::ScoutTxPool<St>);",
    );
    assert_has(&body, "pub const STAGES: usize = 2;");
    assert_has(&body, "pub const HEADROOM: usize = 2;");
    assert_has(&body, "    { super::scout_tx_pool::SLOT_COUNT },");
    assert_has(
        &body,
        "    room: true,\n    idle: false,\n    closed: true,",
    );
    assert_has(&body, "LinkEvent::Room => Some(\"scout.room\"),");
    assert_has(&body, "LinkEvent::Idle => None,");
    assert_has(&body, "LinkEvent::Closed(_) => Some(\"scout.closed\"),");
    assert_has(
        &body,
        "Err(CodecError::BufferOverflow) => Err(Encoding::Short),",
    );
    assert_has(
        &body,
        "LinkChannel::new(Self(pool), HEADROOM, POSTS, observer)",
    );
    assert_has(&body, ".pool_acquire_for_encode(len, headroom)");
    assert_has(&body, "slot.link_arm_tx(self.0, frame)");
    assert_has(&body, "self.0.take_prefixed(index, prefix)");

    let plain = generate(OUTBOUND_THROUGH_POOL, Language::Rust).expect("rust link with a pool");
    for absent in ["sce_link_runtime::batch", "encode_into", "UdpScoutLend"] {
        assert!(
            !plain.contains(absent),
            "a link without stages must not name `{absent}`; full source:\n{plain}"
        );
    }
}

#[test]
fn a_link_without_events_stays_a_byte_endpoint() {
    let body = generate("", Language::Rust).expect("rust link without events");
    assert_has(
        &body,
        "pub fn tx(&mut self, bytes: &[u8]) -> Result<(), LinkError>",
    );
    assert!(
        !body.contains("CodecError")
            && !body.contains("pub fn pump")
            && !body.contains("pub fn send"),
        "a link that declares no event decodes and encodes nothing; full source:\n{body}"
    );
}

#[test]
fn events_through_a_framer_the_link_does_not_import_are_refused() {
    let dir = tempdir().expect("tempdir");
    let scxml = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="udp_scout" version="1.0">
  <sce:link-class>udp</sce:link-class>
  <sce:framer ref="scout_frame_codec"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:events>
    <sce:inbound event="scout.hello.received"/>
  </sce:events>
</scxml>"##;
    for lang in [Language::Rust, Language::C11] {
        let err = compile(scxml, lang, dir.path()).expect_err("an unread framer is refused");
        let text = err.to_string();
        assert!(
            text.contains("link 'udp_scout'")
                && text.contains(
                    "the codec 'scout_frame_codec' its <sce:framer ref> names is not an import"
                ),
            "{lang:?}: the refusal names the link, the codec and the import to add; got {text}"
        );
    }
}

#[test]
fn two_events_spelled_alike_in_generated_code_are_refused() {
    let body = r##"  <sce:events>
    <sce:inbound event="scout.hello"/>
    <sce:inbound event="scout-hello"/>
  </sce:events>"##;
    let err = generate(body, Language::Rust).expect_err("a variant two names share is refused");
    let text = err.to_string();
    assert!(
        text.contains("its events 'scout.hello' and 'scout-hello' are spelled alike"),
        "the refusal names both events; got {text}"
    );
}

// ─── C11 ────────────────────────────────────────────────────────────

#[test]
fn c11_receive_path_decodes_with_the_framer_and_injects_every_row_that_holds() {
    let body = generate(INBOUND, Language::C11).expect("c11 link with inbound rows");
    assert_has(&body, "#include \"sce/c/forge/codec.h\"");
    assert_has(&body, "#include \"scout_frame_codec.h\"");
    assert_has(&body, "UDP_SCOUT_INBOUND_SCOUT_HELLO_RECEIVED = 0,");
    assert_has(&body, "} udp_scout_inbound_t;");
    assert_has(&body, "static inline size_t udp_scout_link_pump(");
    assert_has(
        &body,
        "self->driver.ops->poll(self->driver.self, deadline_us);",
    );
    assert_has(
        &body,
        "sce_forge_codec_status_t status = scout_frame_codec_decode(&cursor, &decoded);",
    );
    assert_has(&body, "UDP_SCOUT_REFUSAL_PATH_SCOUT_FRAME_CODEC,");
    assert_has(
        &body,
        "UDP_SCOUT_REFUSAL_REASON_CODEC, status, cursor.pos, NULL);",
    );
    assert_has(
        &body,
        "injected += udp_scout_deliver(frame.data, frame.len, inject, refused, ctx);",
    );
    assert_guarded_by_the_decoded_frame(&body, "    if (");
    assert_has(
        &body,
        "        received.event = UDP_SCOUT_INBOUND_SCOUT_ANY_RECEIVED;\n        received.value.ev_scout_any_received = &decoded;\n        inject(ctx, &received, &decoded);\n        ++injected;",
    );
    // docs/adr/0111, D1: the event is handed with the value its row carries,
    // here the framer's frame.
    assert_has(&body, "const scout_frame_codec_t *ev_scout_any_received;");
    assert_has(&body, "} udp_scout_received_t;");
    assert_has(
        &body,
        "typedef void (*udp_scout_inject_fn)(void *ctx, const udp_scout_received_t *received,",
    );
}

#[test]
fn c11_a_row_decodes_its_value_behind_the_framer_and_injects_each_entry_of_its_list() {
    let body = generate(DECODING, Language::C11).expect("c11 link whose rows decode");
    assert_has(&body, "#include \"scout_greeting.h\"");
    assert_has(&body, "#include \"scout_item.h\"");
    assert_has(&body, "sce_forge_cursor_t body = cursor;");
    assert_has(&body, "scout_greeting_t value;");
    assert_has(
        &body,
        "sce_forge_codec_status_t row_status = scout_greeting_decode(&body, &value, ",
    );
    assert_has(
        &body,
        "sce_forge_codec_status_t row_status = scout_batch_decode(&body, &value);",
    );
    assert_has(&body, "UDP_SCOUT_REFUSAL_PATH_SCOUT_GREETING,");
    assert_has(
        &body,
        "UDP_SCOUT_REFUSAL_REASON_CODEC, row_status, behind + body.pos, &decoded);",
    );
    assert_has(&body, "UDP_SCOUT_REFUSAL_PATH_NO_ROW,");
    assert_has(
        &body,
        "for (size_t entry = 0; entry < (size_t)value.items_len; ++entry) {",
    );
    assert_has(
        &body,
        "received.value.ev_session_item = &value.items[entry];",
    );
    assert_has(&body, "received.value.ev_session_greeting = &value;");
    assert_has(&body, "const scout_greeting_t *ev_session_greeting;");
    assert_has(&body, "const scout_item_t *ev_session_item;");
}

#[test]
fn c11_transmit_path_encodes_into_a_buffer_of_the_largest_encoding() {
    let body = generate(OUTBOUND, Language::C11).expect("c11 link with an outbound row");
    assert_has(
        &body,
        "static inline udp_scout_send_result_t udp_scout_link_send_scout_query_send(",
    );
    assert_has(&body, "uint8_t buffer[3];");
    assert_has(
        &body,
        "result.codec_status = scout_frame_codec_encode_to_buf(value, buffer, sizeof buffer, &length);",
    );
    assert_has(
        &body,
        "result.link_status = self->driver.ops->tx(self->driver.self, frame);",
    );
}

#[test]
fn c11_transmit_path_encodes_into_a_slot_of_the_transmit_pool() {
    let files = generate_files(OUTBOUND_THROUGH_POOL, Language::C11)
        .expect("c11 link with a transmit pool");
    assert_eq!(
        files
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["udp_scout.h", "udp_scout_over.h"],
        "a link that sends through a pool writes its header and the header of its sends \
         into a pool of the pool's lending type",
    );
    let body = &files[0].1;
    let over = &files[1].1;
    // docs/adr/0111 D4: the link's own header includes the pool's header
    // alone, so a program that lends nothing includes nothing of the lending
    // form through the link.
    assert_has(body, "#include \"scout_tx_pool.h\"");
    for absent in ["scout_tx_pool_over", "_send_scout_query_send_over("] {
        assert!(
            !body.contains(absent),
            "the link's own header must not name `{absent}`; full source:\n{body}"
        );
    }
    // docs/adr/0111 D4: the pool over the header's own storage lends a slot
    // whole, as a send did before the book.
    assert_has(body, "slot = scout_tx_pool_pool_acquire_for_encode();");
    assert_has(body, "result.pool_exhausted = true;");
    assert_has(
        body,
        "scout_tx_pool_slot_write(&slot), SCOUT_TX_POOL_SLOT_SIZE, &length);",
    );
    assert_has(body, "(void)scout_tx_pool_pool_return(&slot);");
    // A pool of the lending type over the caller's storage has a send of its
    // own, chosen by the pool's type rather than a declaration, in the header
    // beside the link's, which includes the pool's lending form.
    assert_has(over, "#include \"udp_scout.h\"");
    assert_has(over, "#include \"scout_tx_pool_over.h\"");
    assert_has(
        over,
        "static inline udp_scout_send_result_t udp_scout_link_send_scout_query_send_over(",
    );
    assert_has(over, " *self, scout_tx_pool_over_t *pool, const ");
    assert_has(
        over,
        "slot = scout_tx_pool_over_pool_acquire_for_encode(pool, scout_tx_pool_over_slot_len(pool), 0u);",
    );
    assert_has(
        over,
        "scout_tx_pool_over_slot_capacity(pool, &slot), &length);",
    );
    assert_has(over, "(void)scout_tx_pool_over_pool_return(pool, &slot);");
}

/// docs/adr/0111, D3: a C11 link that sends names each row it sends and
/// declares one value of a row with the event it is sent for, which one send
/// takes for whichever row: what a machine that imports the link hands the
/// sender its host registers. A link that sends through a pool has the same
/// send into a pool of the lending type, in the header of those sends, and a
/// link with no outbound row declares none of it. Red if the send hands a
/// row's value to another row's path, or a value that names no row is
/// answered as sent.
#[test]
fn c11_one_send_takes_the_value_of_whichever_row_it_names() {
    let body = generate(OUTBOUND, Language::C11).expect("c11 link with an outbound row");
    for needle in [
        "    UDP_SCOUT_OUTBOUND_SCOUT_QUERY_SEND = 0, /* `scout.query.send` */\n} udp_scout_outbound_t;",
        "    udp_scout_outbound_t event;\n    union {\n        const ",
        " *ev_scout_query_send; /* `scout.query.send` */\n    } value;\n} udp_scout_sent_t;",
        "static inline udp_scout_send_result_t udp_scout_link_send(\n    udp_scout_link_t *self, \
         const udp_scout_sent_t *sent) {",
        "    case UDP_SCOUT_OUTBOUND_SCOUT_QUERY_SEND:\n        return \
         udp_scout_link_send_scout_query_send(self, sent->value.ev_scout_query_send);",
        "    }\n    result.codec_status = SCE_FORGE_CODEC_OK;\n    result.link_status = \
         SCE_FORGE_LINK_ERR_DRIVER;\n    return result;",
    ] {
        assert_has(&body, needle);
    }
    assert!(
        !body.contains("pool_exhausted"),
        "a link that names no pool answers nothing of one; full source:\n{body}"
    );

    let files = generate_files(OUTBOUND_THROUGH_POOL, Language::C11)
        .expect("c11 link with a transmit pool");
    let pooled = &files[0].1;
    let over = &files[1].1;
    assert_has(
        pooled,
        "    }\n    result.pool_exhausted = false;\n    result.codec_status = SCE_FORGE_CODEC_OK;\n    \
         result.link_status = SCE_FORGE_LINK_ERR_DRIVER;",
    );
    assert!(
        !pooled.contains("_over_send("),
        "the link's own header sends into no lent pool; full source:\n{pooled}"
    );
    assert_has(
        over,
        "static inline udp_scout_send_result_t udp_scout_link_over_send(\n    udp_scout_link_t *self, \
         scout_tx_pool_over_t *pool, const udp_scout_sent_t *sent) {",
    );
    assert_has(
        over,
        "    case UDP_SCOUT_OUTBOUND_SCOUT_QUERY_SEND:\n        return \
         udp_scout_link_send_scout_query_send_over(self, pool, sent->value.ev_scout_query_send);",
    );

    let inbound = generate(INBOUND, Language::C11).expect("c11 link with inbound rows alone");
    for absent in ["_outbound_t", "_sent_t", "udp_scout_link_send("] {
        assert!(
            !inbound.contains(absent),
            "a link that sends nothing must not name `{absent}`; full source:\n{inbound}"
        );
    }
}

/// docs/adr/0111, D3 and D4: a C11 link that declares its stages gives the
/// runtime's channel (sce/c/forge/link_batch.h) the table of its pool's lending
/// operations, in the header of its sends into a pool of the lending type, and
/// names the events it declares for its instances; a link that declares none
/// includes none of it.
#[test]
fn c11_batching_transmit_side_lends_its_pool_to_a_channel_of_instances() {
    let files = generate_files(BATCHING, Language::C11).expect("c11 link with a batching side");
    assert_eq!(
        files
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["udp_scout.h", "udp_scout_over.h"],
    );
    let body = &files[0].1;
    let over = &files[1].1;
    assert!(
        !body.contains("link_batch.h"),
        "the link's own header includes nothing of the lending form; full source:\n{body}"
    );
    for needle in [
        "#include \"sce/c/forge/link_batch.h\"",
        "#define UDP_SCOUT_STAGES 2u",
        "#define UDP_SCOUT_HEADROOM 2u",
        "#define UDP_SCOUT_ARMED(places) ((places) * SCOUT_TX_POOL_SLOT_COUNT)",
        "*slot = scout_tx_pool_over_pool_acquire_for_encode(over, len, headroom);",
        "sce_slot_handle_t slot = scout_tx_pool_over_un_arm_tx(over, armed.idx);",
        "scout_tx_pool_over_take_prefixed(over, scout_tx_pool_over_slot_index(over, &armed), prefix, prefix_len);",
        "return scout_tx_pool_over_tx_complete((scout_tx_pool_over_t *)pool, busy.idx);",
        "    posts.room = true;\n    posts.idle = false;\n    posts.closed = true;",
        "    case SCE_LINK_EVENT_ROOM:\n        return \"scout.room\";",
        "    case SCE_LINK_EVENT_IDLE:\n        return NULL;",
        "    case SCE_LINK_EVENT_CLOSED:\n        return \"scout.closed\";",
        "return sce_link_encoding_of(scout_frame_codec_encode_to_buf(",
        "static inline sce_link_message_t udp_scout_message_scout_query_send(const ",
        "static inline void udp_scout_close(sce_link_instance_t *instance, sce_link_close_cause_t cause) {",
    ] {
        assert_has(over, needle);
    }

    let plain = generate_files(OUTBOUND_THROUGH_POOL, Language::C11).expect("c11 link with a pool");
    let plain_over = &plain[1].1;
    for absent in ["link_batch.h", "_message_", "UDP_SCOUT_STAGES"] {
        assert!(
            !plain_over.contains(absent),
            "a link without stages must not name `{absent}`; full source:\n{plain_over}"
        );
    }
}

/// docs/adr/0111, D3 and D4: a link's batching transmit side is refused,
/// on both backends, without what it needs of the rest of the document: a
/// transmit pool and an outbound row for its stages, and stages for its
/// headroom and the events an instance is posted.
#[test]
fn a_transmit_side_without_what_it_needs_is_refused() {
    let pool =
        r##"  <sce:import as="scout_tx_pool" src="scout_tx_pool.scxml" kind="buffer-pool"/>"##;
    let cases = [
        (
            format!("  <sce:stages count=\"2\"/>\n{OUTBOUND}"),
            "it declares <sce:stages> and no <sce:tx-pool>",
        ),
        (
            format!("{pool}\n  <sce:tx-pool ref=\"scout_tx_pool\"/>\n  <sce:stages count=\"2\"/>"),
            "it declares <sce:stages> and no <sce:outbound> row",
        ),
        (
            format!("{OUTBOUND_THROUGH_POOL}\n  <sce:tx-room event=\"scout.room\"/>"),
            "it declares <sce:tx-room> and no <sce:stages>",
        ),
        (
            format!("{pool}\n  <sce:tx-pool ref=\"scout_tx_pool\" headroom=\"4\"/>\n{OUTBOUND}"),
            "it declares <sce:tx-pool headroom> and no <sce:stages>",
        ),
    ];
    for (body, why) in &cases {
        for lang in [Language::Rust, Language::C11] {
            let err = generate_files(body, lang)
                .expect_err("a transmit side without what it needs is refused");
            let text = err.to_string();
            assert!(
                text.contains(why),
                "{lang:?}: expected `{why}` in the refusal, got: {text}"
            );
        }
    }
}
