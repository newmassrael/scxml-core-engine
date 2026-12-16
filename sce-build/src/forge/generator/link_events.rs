// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The events a link carries (the SCE Protocol-Synthesis RFC's link section,
//! "Codegen contract"; docs/adr/0106, item #142): what the Rust and C11 link templates
//! generate the receive path `driver.poll() -> bytes -> framer.decode() ->
//! event inject` and the transmit path `event extract -> encode -> pool slot ->
//! driver.send()` from.
//!
//! A link that declares no `<sce:events>` row is a byte endpoint and needs none
//! of this. A link that declares one is generated against the codecs its rows
//! name, read through the link's own `<sce:import kind="codec">`: the decode
//! and encode are the imported codecs' own functions, and the type, the
//! borrowing and the worst-case size of each are facts the import's enrichment
//! read from the codec's document. A codec named but not imported is refused
//! here, naming the import to add, rather than generated against a guess.
//!
//! Each `<sce:inbound>` row is a rule of its own: every row whose `when` holds
//! for a decoded frame injects its event, in document order, so a frame may
//! raise more than one event and a row without `when` raises its event for
//! every frame the framer decodes.

use crate::filters;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::expr::{self, ExprTarget};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::link_rows::{RefusalCodecs, NO_ROW_PATH};
use crate::forge::model::{BackpressurePolicy, LinkModel, SceType};
use crate::forge::types::InferredType;
use crate::generator::Language;

use super::ImportContext;

/// The name an `<sce:inbound when>` predicate reads the decoded frame by
/// (`when="decoded.msg_id === 0x02"`, the RFC's own example).
pub(crate) const DECODED: &str = "decoded";

/// One event name of a link, with the identifiers each template spells it by.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkEventName {
    /// The SCXML event name as the document wrote it.
    event: String,
    /// The Rust enum variant (`ScoutHelloReceived`).
    variant: String,
    /// The C11 enumerator's suffix (`SCOUT_HELLO_RECEIVED`), placed after the
    /// link's own prefix by the template.
    constant: String,
}

/// One `<sce:inbound>` row: the event it injects, its predicate, lowered, and
/// how its value is read (docs/adr/0111, D1).
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkInboundRow {
    #[serde(flatten)]
    name: LinkEventName,
    /// The `when` predicate in the target language over the local `decoded`;
    /// `None` for a row that injects every decoded frame.
    when: Option<String>,
    /// The codec `decode` names, which reads the bytes after the framer's;
    /// `None` for a row whose value is the framer's decoded frame.
    decode: Option<LinkRowDecode>,
    /// The list field of the row's value, in the target language's spelling,
    /// each entry of which is an event of its own; `None` for a row whose
    /// event carries its value whole.
    each: Option<String>,
    /// The C11 member of the received value's union its value is handed in
    /// ([`c11_value_member`]).
    member: String,
}

/// The codec an `<sce:inbound decode>` row decodes its value by.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkRowDecode {
    /// The type the row's value is decoded into: Rust `Pascal`; C11 `snake_t`,
    /// or `snake_borrowed_t` where the link hands the event's value on as the
    /// value that borrows its byte string
    /// ([`crate::forge::link_rows::c11_value_is_lent`]).
    codec_type: String,
    /// Where a value the codec refuses was refused ([`LinkRefusalPath`]).
    path: LinkRefusalPath,
    /// The C11 function that decodes it into `codec_type`: `snake_decode`, or
    /// `snake_decode_borrowed` for the value that borrows.
    decode_fn: String,
    /// Each flag input its decode takes, in its order: the row's `<sce:input>`
    /// expression over the local `decoded`, in the target language.
    inputs: Vec<String>,
}

/// An event a link injects, with the type of the value its rows carry
/// (docs/adr/0111, D1): the framer's frame, the value of the codec a row
/// decodes, or an entry of a list of either.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkReceivedEvent {
    #[serde(flatten)]
    name: LinkEventName,
    /// The value's type: Rust `Pascal`, C11 `snake_t`.
    value_type: String,
    /// The Rust value type carries the lifetime of the frame it is decoded
    /// from.
    value_borrowed: bool,
    /// The C11 member of the received value's union that points at it.
    member: String,
}

/// One place a frame the link receives may be refused (docs/adr/0111, D2): the
/// framer, or a codec a row decodes its value by, each named after the codec's
/// alias; a frame no row's `when` holds for is a place of its own, which the
/// templates spell themselves (`NoRow`, `NO_ROW`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(super) struct LinkRefusalPath {
    /// The codec's alias in the link.
    alias: String,
    /// The Rust enum variant (`LinkEventsGreeting`).
    variant: String,
    /// The C11 enumerator's suffix (`LINK_EVENTS_GREETING`).
    constant: String,
}

impl LinkRefusalPath {
    fn of(alias: &str) -> Self {
        Self {
            alias: alias.to_string(),
            variant: filters::to_pascal_case(alias.to_string()),
            constant: filters::to_upper_snake_case(alias.to_string()),
        }
    }
}

/// How a link that frames a stream by its framer's header finds each frame's
/// length (docs/adr/0111, amendment of 2026-12-07): the
/// [`crate::forge::link_framing::FrameLength`] the templates write as the
/// runtime's `HeaderLength`.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkStream {
    /// The bytes of the framer's header.
    header: u32,
    /// The length field's first byte within it.
    offset: u32,
    /// The length field's bytes.
    width: u32,
    /// The length field's byte order.
    big_endian: bool,
    /// The length counts the whole frame, the header among it, and not the
    /// bytes that follow the header.
    counts_frame: bool,
    /// The length field's name.
    field: String,
    /// The framer is its header alone, so its value of a header is its decode
    /// of the header's bytes, and an oversize frame's refusal carries it.
    framer_is_header: bool,
    /// The framer's decode of a header alone can refuse it, so the stream's
    /// reader judges each header by it.
    framer_judges: bool,
    /// The first field of the framer's header whose read can refuse, where
    /// the framer judges headers; empty otherwise.
    judged_field: String,
    /// A header can be refused, which loses where the stream's frames start
    /// ([`crate::forge::link_framing::FrameLength::loses_boundary`]).
    loses: bool,
}

/// The type of the value a row's event carries, as [`LinkReceivedEvent`] holds
/// it, and the import line that brings the type in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RowValue {
    value_type: String,
    borrowed: bool,
    include: String,
}

/// One `<sce:outbound>` row: the event a caller hands the link and the codec
/// its value is encoded by.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkOutboundRow {
    #[serde(flatten)]
    name: LinkEventName,
    /// The event's name in snake case (`scout_query_send`): the C11 send
    /// function's suffix.
    snake: String,
    /// The C11 member of the link's sent value that points at the row's value
    /// ([`c11_value_member`]).
    member: String,
    /// The codec's value type: Rust `Pascal`, C11 `snake_t`.
    codec_type: String,
    /// The codec's function prefix in C11 (`snake`, for `snake_encode_to_buf`).
    codec_prefix: String,
    /// The Rust value type carries a lifetime (`Pascal<'a>`).
    codec_borrowed: bool,
    /// The most bytes the codec encodes to, at least one: the C11 send
    /// function's buffer, which C does not let be empty. Read by a link with
    /// no transmit pool, each of whose codecs has a largest frame.
    max_bytes: u64,
}

/// The buffer pool whose slots a link's transmit path encodes into
/// (`<sce:tx-pool ref>`, a buffer-pool document).
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkTxPool {
    /// The Rust pool type, by its module path (`super::scout_tx_pool::ScoutTxPool`).
    rust_type: String,
    /// The C11 function prefix (`scout_tx_pool`) and macro prefix (`SCOUT_TX_POOL`).
    prefix: String,
    upper: String,
    /// The `#include` of the C11 pool header.
    c_include: String,
    /// The `#include` of the C11 header of the pool's lending form,
    /// `<pool>_over.h` (docs/adr/0111 D4), which only the link's sends into a
    /// pool of that type, `<link>_over.h`, include.
    c_over_include: String,
    /// The Rust pool's module path (`super::scout_tx_pool`), whose `TxPool`
    /// a send takes the pool by: `&mut` the pool over its own storage, or `&`
    /// one that lends at run time (docs/adr/0111 D4). The storage's type
    /// decides which, so the link's document says nothing of it.
    rust_module: String,
}

/// The buffer pool whose slots a link's receive path gathers its frames in
/// (`<sce:rx-pool ref>`, a buffer-pool document the link imports; docs/adr/0111,
/// amendment of 2026-12-08).
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkRxPool {
    /// The Rust pool type, by its module path
    /// (`super::scout_rx_pool::ScoutRxPool`).
    rust_type: String,
    /// The Rust pool's module path (`super::scout_rx_pool`), whose handles,
    /// markers and `SlotStore` the link's `RxLend` is written over.
    rust_module: String,
    /// The C11 function prefix (`scout_rx_pool`).
    prefix: String,
    /// The `#include` of the C11 header of the pool's lending form,
    /// `<pool>_over.h` (docs/adr/0111 D4), which `<link>_over.h` includes.
    c_over_include: String,
}

/// What a link's typed receive and transmit paths are generated from.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkEvents {
    /// The framer's import line in the target language.
    framer_include: String,
    /// The framer's value type: Rust `Pascal`, C11 `snake_t`.
    framer_type: String,
    /// The framer's function prefix in C11 (`snake`, for `snake_decode`).
    framer_prefix: String,
    /// The Rust value type carries a lifetime: it borrows the received bytes,
    /// so a decoded frame is handed to the inject callback and not kept.
    framer_borrowed: bool,
    /// The distinct inbound events, in the order the rows first name them,
    /// each with the type of the value its rows carry.
    inbound_events: Vec<LinkReceivedEvent>,
    /// Some inbound value type carries a lifetime, so the Rust received value
    /// does.
    received_borrowed: bool,
    /// Every `<sce:inbound>` row, in document order.
    inbound_rows: Vec<LinkInboundRow>,
    /// Every `<sce:outbound>` row, in document order.
    outbound: Vec<LinkOutboundRow>,
    /// Some outbound value type carries a lifetime, so the Rust outbound enum
    /// does.
    outbound_borrowed: bool,
    /// The import lines of the outbound codecs and the enums a predicate may
    /// name, each once and none the framer's.
    includes: Vec<String>,
    /// The most bytes any outbound value encodes to: the size of the transmit
    /// buffer a link with no transmit pool encodes into.
    tx_bytes: u64,
    /// The pool the transmit path encodes into, when the link names one.
    tx_pool: Option<LinkTxPool>,
    /// The pool the receive path gathers each frame into a slot of and lends
    /// to the frame's events (docs/adr/0111, amendment of 2026-12-08): the
    /// one `<sce:rx-pool>` names, when the link declares an `<sce:inbound>`
    /// row, imports the pool, and the pool's slots are a call's to fill.
    rx_pool: Option<LinkRxPool>,
    /// The batching transmit side, when the link declares its stages.
    batching: Option<LinkBatching>,
    /// Where a frame the framer refuses, or its header, was refused.
    framer_path: LinkRefusalPath,
    /// Where a value a row's codec refuses was refused: one for each codec the
    /// rows decode by other than the framer, in the order the rows first name
    /// them.
    row_paths: Vec<LinkRefusalPath>,
    /// Some `<sce:inbound>` row has no `when`, so it raises its event for every
    /// frame the framer decodes and no frame is one no row holds for.
    every_frame_holds: bool,
    /// The path that hands a whole frame to the rows can refuse it: the
    /// framer's decode of the frame can refuse it (it is not its header alone,
    /// which the stream's reader judged before), a row decodes its value by a
    /// codec, or a frame can be one no row holds for. A path that can refuse
    /// none is not handed where its refusals go.
    deliver_refuses: bool,
    /// How the link finds each frame's length in the stream, when it frames a
    /// stream by its framer's header.
    stream: Option<LinkStream>,
    /// The stream can lose where its frames start, so the link has a lost
    /// boundary's path: a refusal says whether it closes the instance, and the
    /// link answers whether it is lost. False for a link of datagrams or of a
    /// prefix of its own, and for one whose header nothing can refuse.
    loses_boundary: bool,
    /// The receive path stops at an event its consumer does not take and
    /// hands it on again at its next pump (`<sce:backpressure>block`,
    /// docs/adr/0111, D2), which the C11 link writes; false for a link that
    /// declares no `<sce:inbound>` row, which injects nothing.
    blocks: bool,
}

/// A link's batching transmit side (docs/adr/0111, D3 and D4): its stages,
/// the headroom each lent slot keeps in front of its frame, and the events
/// its instances are posted, each `None` where the link declares none.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct LinkBatching {
    /// `<sce:stages count>`.
    stages: u8,
    /// `<sce:tx-pool headroom>`.
    headroom: u32,
    /// `<sce:tx-room event>`.
    room: Option<LinkEventName>,
    /// `<sce:tx-idle event>`.
    idle: Option<LinkEventName>,
    /// `<sce:closed event>`.
    closed: Option<LinkEventName>,
}

impl LinkEvents {
    /// The transmit path encodes into a slot of a pool the link names, so a
    /// C11 link has sends into a pool of that pool's lending type too
    /// (docs/adr/0111 D4).
    pub(super) fn sends_through_a_pool(&self) -> bool {
        self.tx_pool.is_some()
    }

    /// The receive path gathers its frames in the slots of a pool the link
    /// names, so a C11 link has a pump over a pool of that pool's lending
    /// type too (docs/adr/0111, amendment of 2026-12-08).
    pub(super) fn receives_over_a_pool(&self) -> bool {
        self.rx_pool.is_some()
    }

    /// What of this plan the C++ lane does not print yet (docs/adr/0233, D7),
    /// in the words its refusal names it by; none for a plan it prints whole.
    pub(super) fn cpp_unprinted(&self) -> Option<&'static str> {
        if self.blocks {
            Some("the backpressure policy `block`")
        } else if self.tx_pool.is_some() {
            Some("a transmit pool (`<sce:tx-pool>`)")
        } else if self.batching.is_some() {
            Some("a batching transmit side (`<sce:stages>`)")
        } else {
            None
        }
    }
}

/// Resolve the events of `m` for `lang`, or `None` for a link that declares no
/// `<sce:events>` row.
pub(super) fn resolve(
    m: &LinkModel,
    imports: &[ImportContext],
    lang: Language,
    options: &crate::ForgeCompileOptions,
) -> Result<Option<LinkEvents>, ForgeError> {
    transmit_side_is_whole(m)?;
    // docs/adr/0111, amendment of 2026-12-07: a link that frames a stream by
    // its framer's header names a framer whose header states the length.
    let frame_length = crate::forge::link_framing::judge_link(m, imports)?;
    if m.inbound.is_empty() && m.outbound.is_empty() {
        return Ok(None);
    }
    let framer = imported_codec(m, imports, &m.framer, "<sce:framer ref>")?;
    if let Some(why) = takes_caller_inputs(framer, Direction::Decode) {
        return Err(refused(
            m,
            format!(
                "its framer '{framer}' {why}, and a frame the link receives says nothing it \
                 does not carry: a framer's decode takes the bytes alone",
                framer = m.framer
            ),
        ));
    }

    let mut includes: Vec<String> = Vec::new();
    let mut names = EventNames::new(m);

    let decoded_fields: Vec<(String, SceType)> = framer
        .member_field_types
        .iter()
        .filter_map(|(key, ty)| {
            key.split_once('.')
                .map(|(_, field)| (format!("{DECODED}.{field}"), ty.clone()))
        })
        .collect();
    let type_ctx = crate::forge::type_ctx::link_inbound(&decoded_fields, imports);
    let renamed: Vec<(String, String)> = decoded_fields
        .iter()
        .map(|(path, _)| {
            let field = path.split_once('.').map_or(path.as_str(), |(_, f)| f);
            (
                path.clone(),
                format!("{DECODED}.{}", field_read(field, lang)),
            )
        })
        .collect();
    let renames: std::collections::HashMap<&str, &str> = renamed
        .iter()
        .map(|(from, to)| (from.as_str(), to.as_str()))
        .collect();
    let target = ExprTarget::of(lang);

    let mut inbound_events: Vec<LinkReceivedEvent> = Vec::new();
    let mut inbound_rows = Vec::with_capacity(m.inbound.len());
    // docs/adr/0111, D2: each codec that can refuse a frame or a value is a
    // place a refusal names, the framer first.
    let framer_path = LinkRefusalPath::of(&framer.alias);
    let mut refusal_codecs = RefusalCodecs::of_framer(&framer.alias);
    let mut row_paths: Vec<LinkRefusalPath> = Vec::new();
    for row in &m.inbound {
        let name = names.name(&row.event, Side::Inbound)?;
        let when = match &row.when {
            Some(source) => {
                let site = ExpressionSite::new(source, row.when_spelling.as_ref());
                Some(
                    expr::transpile_into(
                        site.source,
                        target,
                        &type_ctx,
                        &renames,
                        InferredType::Bool,
                    )
                    .map_err(|refusal| site.place(refusal))?,
                )
            }
            None => None,
        };
        // docs/adr/0111, D1: the row's value is the framer's frame, or the
        // value of the codec it decodes by, and each entry of the list it
        // names is an event of its own.
        let codec = match row.decode.as_deref() {
            Some(alias) => imported_codec(m, imports, alias, "<sce:inbound decode>")?,
            None => framer,
        };
        let judged = crate::forge::link_rows::judge(
            row,
            &crate::forge::link_rows::RowCodec {
                alias: &codec.alias,
                fields: &codec.codec_fields,
                flag_inputs: &codec.codec_flag_inputs,
                caller_tag: codec.codec_variant_is_caller_tag,
            },
        )
        .map_err(|why| {
            refused(
                m,
                format!("its <sce:inbound event=\"{}\"> row: {why}", row.event),
            )
        })?;
        // docs/adr/0111, amendment of 2026-12-08: a C11 link hands an event's
        // value on as the value that borrows its byte string where every row
        // of the event decodes by a codec that has that decode, and a C++ link
        // likewise (docs/adr/0233, D9 step 2).
        let lent = matches!(lang, Language::C11 | Language::Cpp)
            && crate::forge::link_rows::c11_value_is_lent(m, &row.event, |alias| {
                imports
                    .iter()
                    .any(|import| import.alias == alias && import.decode_lends_bytes)
            });
        let decode = if row.decode.is_some() {
            let mut inputs = Vec::with_capacity(judged.inputs.len());
            for input in &judged.inputs {
                let site = ExpressionSite::new(&input.expr, input.expr_spelling.as_ref());
                inputs.push(
                    expr::transpile_into(
                        site.source,
                        target,
                        &type_ctx,
                        &renames,
                        InferredType::Int {
                            signed: false,
                            bits: 8,
                        },
                    )
                    .map_err(|refusal| site.place(refusal))?,
                );
            }
            let path = LinkRefusalPath::of(&codec.alias);
            if refusal_codecs.name(&codec.alias) {
                if let Some(other) = std::iter::once(&framer_path)
                    .chain(&row_paths)
                    .find(|given| given.variant == path.variant || given.constant == path.constant)
                {
                    return Err(refused(
                        m,
                        format!(
                            "the codecs '{}' and '{}' it decodes by are spelled alike in \
                             generated code ('{}'), and a refusal names the codec it came \
                             from; import one under another alias",
                            other.alias, path.alias, path.variant
                        ),
                    ));
                }
                row_paths.push(path.clone());
            }
            let (codec_type, decode_fn) = if lent && matches!(lang, Language::Cpp) {
                // The value of the C++ codec that borrows, decoded by its own
                // static function.
                let borrowed = super::cpp_source::borrowed_type(&codec.member_type);
                let decode = format!("{borrowed}::decode");
                (borrowed, decode)
            } else if lent {
                (
                    super::c11_borrowed_type(&codec.namespace),
                    super::c11_decode_borrowed(&codec.namespace),
                )
            } else if matches!(lang, Language::Cpp) {
                // A C++ codec decodes by the static function of its value's
                // type, which answers a `Decoded`.
                (
                    codec.member_type.clone(),
                    format!("{}::decode", codec.member_type),
                )
            } else {
                (
                    codec.member_type.clone(),
                    format!("{}_decode", codec.namespace),
                )
            };
            Some(LinkRowDecode {
                codec_type,
                path,
                decode_fn,
                inputs,
            })
        } else {
            None
        };
        let value = match judged.each {
            Some(field) => {
                let list = codec
                    .codec_lists
                    .iter()
                    .find(|list| list.field == field.id)
                    .ok_or_else(|| {
                        refused(
                            m,
                            format!(
                                "its <sce:inbound event=\"{}\"> row: the entries of the list \
                                 '{}' of the codec '{}' are of a codec this generation could \
                                 not read",
                                row.event, field.id, codec.alias
                            ),
                        )
                    })?;
                let entry = super::forge_import_identity(&list.document_name, &lang, true, options);
                RowValue {
                    value_type: entry.member_type,
                    borrowed: list.borrowed,
                    include: entry.include_stmt,
                }
            }
            None => RowValue {
                value_type: if lent && matches!(lang, Language::Cpp) {
                    super::cpp_source::borrowed_type(&codec.member_type)
                } else if lent {
                    super::c11_borrowed_type(&codec.namespace)
                } else {
                    codec.member_type.clone()
                },
                borrowed: codec.codec_is_borrowed,
                include: codec.include_stmt.clone(),
            },
        };
        match inbound_events.iter().find(|e| e.name.event == row.event) {
            Some(given)
                if given.value_type != value.value_type
                    || given.value_borrowed != value.borrowed =>
            {
                return Err(refused(
                    m,
                    format!(
                        "its <sce:inbound event=\"{}\"> rows carry values of two types, {} \
                         and {}: an event is of one type, so the rows of one event decode \
                         one value",
                        row.event, given.value_type, value.value_type
                    ),
                ));
            }
            Some(_) => {}
            None => inbound_events.push(LinkReceivedEvent {
                member: c11_value_member(&name.constant),
                name: name.clone(),
                value_type: value.value_type.clone(),
                value_borrowed: value.borrowed,
            }),
        }
        // The codec a row decodes by, and the codec of its value where that is
        // an entry of a list, which the link need not import.
        let decode_include = decode.as_ref().map(|_| codec.include_stmt.clone());
        for include in decode_include.into_iter().chain([value.include]) {
            if include != framer.include_stmt && !includes.contains(&include) {
                includes.push(include);
            }
        }
        inbound_rows.push(LinkInboundRow {
            member: c11_value_member(&name.constant),
            name,
            when,
            decode,
            each: judged.each.map(|field| field_read(&field.id, lang)),
        });
    }

    let mut outbound = Vec::with_capacity(m.outbound.len());
    let mut tx_bytes: u64 = 0;
    for row in &m.outbound {
        if outbound
            .iter()
            .any(|given: &LinkOutboundRow| given.name.event == row.event)
        {
            return Err(refused(
                m,
                format!(
                    "it declares the outbound event '{event}' twice, and a value handed to the \
                     link for it is encoded by one codec",
                    event = row.event
                ),
            ));
        }
        // docs/adr/0111, amendment of 2026-12-07: under codec framing the
        // frame is the framer's bytes and the link writes nothing of its own,
        // so a peer finds where a value ends only if the framer wrote it.
        if m.framer_length.is_some() && row.encode != m.framer {
            return Err(refused(
                m,
                format!(
                    "it frames the stream by its framer's header (<sce:framer length-field>), and \
                     its outbound event '{event}' is encoded by '{codec}', not by the framer \
                     '{framer}': a frame is the framer's bytes, so each value it sends is one",
                    event = row.event,
                    codec = row.encode,
                    framer = m.framer
                ),
            ));
        }
        let name = names.name(&row.event, Side::Outbound)?;
        let codec = imported_codec(m, imports, &row.encode, "<sce:outbound encode>")?;
        if let Some(why) = takes_caller_inputs(codec, Direction::Encode) {
            return Err(refused(
                m,
                format!(
                    "the codec '{codec}' its outbound event '{event}' is encoded by {why}, and \
                     the event's value is all the link is handed to encode",
                    codec = row.encode,
                    event = row.event
                ),
            ));
        }
        // The buffer a send with no transmit pool encodes into is one of the
        // codec's largest frame, so the codec has to have one: a buffer of any
        // other size refuses a frame the codec writes. A send into a pool is
        // held by the slot it is lent.
        let max_bytes = match largest_written_bytes(codec) {
            Ok(bytes) => bytes,
            Err(_) if m.tx_pool.is_some() => 0,
            Err(why) => {
                return Err(refused(
                    m,
                    format!(
                        "the codec '{codec}' its outbound event '{event}' is encoded by has no \
                         largest frame ({why}), and the link names no <sce:tx-pool>: a send \
                         encodes into a buffer of the codec's largest frame, so bound the codec \
                         or name a transmit pool, whose slot holds the frame",
                        codec = row.encode,
                        event = row.event
                    ),
                ));
            }
        };
        tx_bytes = tx_bytes.max(max_bytes);
        if codec.alias != framer.alias && !includes.contains(&codec.include_stmt) {
            includes.push(codec.include_stmt.clone());
        }
        outbound.push(LinkOutboundRow {
            snake: filters::to_snake_case(row.event.clone()),
            member: c11_value_member(&name.constant),
            name,
            codec_type: codec.member_type.clone(),
            codec_prefix: codec.namespace.clone(),
            codec_borrowed: codec.codec_is_borrowed,
            max_bytes: max_bytes.max(1),
        });
    }

    // A predicate may compare a decoded field with a value of an enum the link
    // imports; its spelling names the enum's unit.
    for imp in imports.iter().filter(|imp| imp.kind == "enum") {
        if !includes.contains(&imp.include_stmt) {
            includes.push(imp.include_stmt.clone());
        }
    }

    let tx_pool = if outbound.is_empty() {
        None
    } else {
        m.tx_pool
            .as_deref()
            .map(|pool| tx_pool_of(pool, imports, lang, options))
    };

    // docs/adr/0111, amendment of 2026-12-08: the pool the link gathers its
    // frames in, by the rule a machine that imports the link reads too.
    let rx_pool = crate::forge::link_rows::gathers_in(m, |alias| {
        imports
            .iter()
            .find(|imp| imp.alias == alias && imp.kind == "buffer-pool")
            .and_then(|imp| imp.buffer_pool_cache_policy)
    })
    .and_then(|pool| rx_pool_of(pool, imports, lang, options));

    let batching = match m.tx.stages {
        Some(stages) => {
            // The events an instance is posted are the machine's, as an
            // inbound row's are, and spelled as one.
            let mut posted = |event: Option<&str>| {
                event
                    .map(|event| names.name(event, Side::Inbound))
                    .transpose()
            };
            Some(LinkBatching {
                stages,
                headroom: m.tx.headroom,
                room: posted(m.tx.tx_room.as_deref())?,
                idle: posted(m.tx.tx_idle.as_deref())?,
                closed: posted(m.instances.closed.as_deref())?,
            })
        }
        None => None,
    };

    // A frame no row holds for is a place of its own, which no codec's path
    // may be spelled as.
    if let Some(path) = std::iter::once(&framer_path)
        .chain(&row_paths)
        .find(|path| path.variant == NO_ROW_PATH)
    {
        return Err(refused(
            m,
            format!(
                "the codec '{}' is spelled '{NO_ROW_PATH}' in generated code, which names a \
                 frame no row holds for; import it under another alias",
                path.alias
            ),
        ));
    }
    let every_frame_holds = m.inbound.iter().any(|row| row.when.is_none());
    let stream = frame_length.map(|length| LinkStream {
        header: length.header,
        offset: length.offset,
        width: length.width,
        big_endian: length.big_endian,
        counts_frame: matches!(length.counts, crate::forge::model::LengthCounts::Frame),
        framer_is_header: length.framer_is_header(),
        framer_judges: length.framer_refuses_header(),
        judged_field: match &length.judge {
            crate::forge::link_framing::HeaderJudge::Refusing { field } => field.clone(),
            crate::forge::link_framing::HeaderJudge::Frame
            | crate::forge::link_framing::HeaderJudge::Total => String::new(),
        },
        loses: length.loses_boundary(),
        field: length.field,
    });
    let loses_boundary = stream.as_ref().is_some_and(|stream| stream.loses);
    let deliver_refuses = !stream
        .as_ref()
        .is_some_and(|stream| stream.framer_is_header)
        || inbound_rows.iter().any(|row| row.decode.is_some())
        || !every_frame_holds;

    let outbound_borrowed = outbound.iter().any(|row| row.codec_borrowed);
    let received_borrowed = inbound_events.iter().any(|e| e.value_borrowed);
    Ok(Some(LinkEvents {
        framer_include: framer.include_stmt.clone(),
        framer_type: framer.member_type.clone(),
        framer_prefix: framer.namespace.clone(),
        framer_borrowed: framer.codec_is_borrowed,
        inbound_events,
        received_borrowed,
        inbound_rows,
        outbound,
        outbound_borrowed,
        includes,
        tx_bytes,
        tx_pool,
        rx_pool,
        batching,
        framer_path,
        row_paths,
        every_frame_holds,
        deliver_refuses,
        stream,
        loses_boundary,
        blocks: m.backpressure == BackpressurePolicy::Block && !m.inbound.is_empty(),
    }))
}

/// What a link declares of its batching transmit side (docs/adr/0111, D3 and
/// D4) has what it needs of the rest of the document: a batch is built in a
/// lent slot of the transmit pool, holds the messages the outbound rows
/// encode, and the headroom and the events an instance is posted are those of
/// a batching instance, so a link that declares no stages declares none of
/// them.
fn transmit_side_is_whole(m: &LinkModel) -> Result<(), ForgeError> {
    // docs/adr/0111, amendment of 2026-12-07: under codec framing the link
    // writes nothing in front of a frame, so a slot keeps no room for it.
    if m.framer_length.is_some() && m.tx.headroom != 0 {
        return Err(refused(
            m,
            format!(
                "it frames the stream by its framer's header (<sce:framer length-field>) and \
                 declares <sce:tx-pool headroom=\"{}\">: under that framing the link writes nothing \
                 in front of a frame, so a slot keeps no headroom",
                m.tx.headroom
            ),
        ));
    }
    if m.tx.stages.is_some() {
        if m.tx_pool.is_none() {
            return Err(refused(
                m,
                "it declares <sce:stages> and no <sce:tx-pool>: an instance builds each \
                 batch in a slot the link's transmit pool lends"
                    .to_string(),
            ));
        }
        if m.outbound.is_empty() {
            return Err(refused(
                m,
                "it declares <sce:stages> and no <sce:outbound> row: a batch holds the \
                 messages the link's outbound rows encode"
                    .to_string(),
            ));
        }
        return Ok(());
    }
    let unbatched = [
        ("<sce:tx-pool headroom>", m.tx.headroom != 0),
        ("<sce:tx-room>", m.tx.tx_room.is_some()),
        ("<sce:tx-idle>", m.tx.tx_idle.is_some()),
    ];
    match unbatched.iter().find(|(_, declared)| *declared) {
        Some((element, _)) => Err(refused(
            m,
            format!(
                "it declares {element} and no <sce:stages>: it is a part of the transmit \
                 side of a link that builds batches, which <sce:stages count=\"N\"/> \
                 declares"
            ),
        )),
        None => Ok(()),
    }
}

/// How a value of a codec is read for its field `id` in `lang`, after the
/// value: a C++ codec value presents each field through its accessor, named as
/// the document names the field (docs/adr/0081, step 4); the Rust and the C11
/// values hold it as a member in snake case.
fn field_read(id: &str, lang: Language) -> String {
    if matches!(lang, Language::Cpp) {
        format!("{id}()")
    } else {
        filters::to_snake_case(id.to_string())
    }
}

/// The codec import `alias` names, enriched from its document, or the refusal
/// that says to import it.
fn imported_codec<'i>(
    m: &LinkModel,
    imports: &'i [ImportContext],
    alias: &str,
    named_by: &str,
) -> Result<&'i ImportContext, ForgeError> {
    match imports
        .iter()
        .find(|imp| imp.alias == alias && imp.kind == "codec")
    {
        Some(imp) if imp.codec_largest_written_bytes.is_some() => Ok(imp),
        _ => Err(refused(
            m,
            format!(
                "it declares events, and the codec '{alias}' its {named_by} names is not an \
                 import this generation read: the decode and encode of a link's events are \
                 generated from the codec's document, which the link reads through \
                 <sce:import as=\"{alias}\" kind=\"codec\" src=\"...\"/>"
            ),
        )),
    }
}

/// The largest frame an encode of `codec` writes on this node, or why it has
/// none. `codec` is one [`imported_codec`] admits, which enrichment sized; an
/// import it did not size answers as one that did not resolve.
fn largest_written_bytes(
    codec: &ImportContext,
) -> Result<u64, crate::forge::codec_size::Unbounded> {
    codec
        .codec_largest_written_bytes
        .clone()
        .unwrap_or_else(|| {
            Err(crate::forge::codec_size::Unbounded::Unresolved {
                site: "the link".to_string(),
                alias: codec.alias.clone(),
            })
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Decode,
    Encode,
}

/// What a codec's decode or encode asks its caller for besides the bytes or
/// the value, said as the clause a refusal reads; `None` when it asks nothing.
///
/// A flag input the value says (ADR 0065 §6 R4a) is taken by the decode but
/// not by the encode; a variant tag the caller supplies is taken by the decode.
fn takes_caller_inputs(codec: &ImportContext, direction: Direction) -> Option<String> {
    let flags: Vec<&str> = codec
        .codec_flag_inputs
        .iter()
        .map(|input| input.name.as_str())
        .filter(|name| {
            direction == Direction::Decode
                || !codec.codec_says_inputs.iter().any(|s| s.as_str() == *name)
        })
        .collect();
    if !flags.is_empty() {
        return Some(format!(
            "takes the flag input(s) {} from its caller",
            flags.join(", ")
        ));
    }
    if direction == Direction::Decode && codec.codec_variant_is_caller_tag {
        return Some("takes its variant's tag from its caller".to_string());
    }
    None
}

/// The pool `pool` names: by its import when the link imports it (the import's
/// document name is the pool's), by its own name when the build lists it.
fn tx_pool_of(
    pool: &str,
    imports: &[ImportContext],
    lang: Language,
    options: &crate::ForgeCompileOptions,
) -> LinkTxPool {
    let name = imports
        .iter()
        .find(|imp| imp.alias == pool && imp.kind == "buffer-pool")
        .map_or(pool, |imp| imp.document_name.as_str());
    let identity = super::forge_import_identity(name, &lang, true, options);
    LinkTxPool {
        rust_type: format!("super::{}::{}", identity.namespace, identity.type_name),
        rust_module: format!("super::{}", identity.namespace),
        prefix: filters::to_snake_case(name.to_string()),
        upper: super::to_upper_snake(name),
        c_include: format!(
            "#include \"{}.h\"",
            filters::to_snake_case(name.to_string())
        ),
        c_over_include: format!(
            "#include \"{}_over.h\"",
            filters::to_snake_case(name.to_string())
        ),
    }
}

/// The pool `pool` names as the receive path gathers frames into it
/// (docs/adr/0111, amendment of 2026-12-08): the buffer pool the link imports
/// under that alias, which
/// [`gathers_in`](crate::forge::link_rows::gathers_in) answered a call may
/// fill; `None` for an alias the link imports no buffer pool under.
fn rx_pool_of(
    pool: &str,
    imports: &[ImportContext],
    lang: Language,
    options: &crate::ForgeCompileOptions,
) -> Option<LinkRxPool> {
    let import = imports
        .iter()
        .find(|imp| imp.alias == pool && imp.kind == "buffer-pool")?;
    let name = import.document_name.as_str();
    let identity = super::forge_import_identity(name, &lang, true, options);
    let prefix = filters::to_snake_case(name.to_string());
    Some(LinkRxPool {
        rust_type: format!("super::{}::{}", identity.namespace, identity.type_name),
        rust_module: format!("super::{}", identity.namespace),
        c_over_include: format!("#include \"{prefix}_over.h\""),
        prefix,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Inbound,
    Outbound,
}

/// The identifiers of a link's event names, each name given one, and two
/// names that would be given the same refused.
struct EventNames<'m> {
    link: &'m LinkModel,
    given: Vec<GivenName>,
}

/// A name [`EventNames`] gave identifiers to.
struct GivenName {
    side: Side,
    event: String,
    variant: String,
    constant: String,
}

impl<'m> EventNames<'m> {
    fn new(link: &'m LinkModel) -> Self {
        Self {
            link,
            given: Vec::new(),
        }
    }

    fn name(&mut self, event: &str, side: Side) -> Result<LinkEventName, ForgeError> {
        let variant = filters::to_pascal_case(event.to_string());
        let constant = c11_event_constant(event);
        let spellable = variant
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
            && variant
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            && constant
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !spellable {
            return Err(refused(
                self.link,
                format!(
                    "its event '{event}' has no spelling as an identifier: an event a link \
                     carries is written of letters, digits, '.', '-' and '_', beginning with a \
                     letter"
                ),
            ));
        }
        // The Rust variant and the C11 enumerator are each one spelling of the
        // name, and two names may meet in either (`AB` and `ab` differ as
        // variants and are both the enumerator `AB`).
        if let Some(given) = self.given.iter().find(|given| {
            given.side == side
                && given.event != event
                && (given.variant == variant || given.constant == constant)
        }) {
            return Err(refused(
                self.link,
                format!(
                    "its events '{other}' and '{event}' are spelled alike in generated code \
                     ('{variant}', '{constant}'); rename one",
                    other = given.event
                ),
            ));
        }
        if !self
            .given
            .iter()
            .any(|given| given.side == side && given.event == event)
        {
            self.given.push(GivenName {
                side,
                event: event.to_string(),
                variant: variant.clone(),
                constant: constant.clone(),
            });
        }
        Ok(LinkEventName {
            event: event.to_string(),
            variant,
            constant,
        })
    }
}

/// The suffix of the C11 enumerator a link names its event `event` by, placed
/// after the link's own prefix and the side the event is of
/// (`<LINK>_INBOUND_<suffix>`, `<LINK>_OUTBOUND_<suffix>`): what the link's
/// header declares, and what a machine that imports the link names the event
/// by.
pub(crate) fn c11_event_constant(event: &str) -> String {
    filters::to_upper_snake_case(event.to_string())
}

/// The C11 member of a link's received value, or of its sent one, that points
/// at the value of the event whose enumerator's suffix is `constant`
/// ([`c11_event_constant`]): the suffix in lower case, after `ev_`, so that no
/// event name spells a keyword of the language. Two names of one side are
/// never one enumerator ([`EventNames`]), so no two are one member.
pub(crate) fn c11_value_member(constant: &str) -> String {
    format!("ev_{}", constant.to_ascii_lowercase())
}

fn refused(m: &LinkModel, why: String) -> ForgeError {
    ForgeError::from(GenerateError::InvalidConfig(format!(
        "link '{name}': {why}",
        name = m.name
    )))
}
