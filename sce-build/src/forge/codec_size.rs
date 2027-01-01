// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The largest number of bytes a codec document encodes to, as a constant of
//! the build (SCE Protocol-Synthesis RFC §synth-5-S; ADR 0062, section 4).
//!
//! A slot of a broadcast log holds the wire bytes of its element as a fixed
//! number of words, so the generator needs a size no value of the element can
//! exceed. [`largest_encoded_bytes`] answers it for the three wire forms a
//! codec has, or says why no such size exists ([`Unbounded`]).
//!
//! It is the one size of a codec's frame. Every number the build states of how
//! long a frame is reads it, counted for what the number is for ([`Measure`]):
//! the largest frame of the language, the largest this node's encode writes (a
//! generated `MAX_ENCODED_BYTES`, a transmit slot), the largest a decode here
//! accepts (a receive slot). No second formula sizes a buffer: a figure of its
//! own once did, and stated fewer bytes than the encode writes for a codec that
//! holds a variant beside a list or an embedded body, and for one written field
//! by field whose `sce:byte`s are its fields' places in the order.
//!
//! ⚠ SOUND BY REFUSAL. A bound that a value can exceed is a defect, because the
//! slot would hold part of a frame; a refusal is never one. So nothing here takes
//! a default: a variable field with no `sce:max-size`, a list with no
//! `max-count`, an import that does not resolve and a codec that imports itself
//! are all refusals. A codec refused here has no largest frame, and a backend
//! states no constant of one and reserves nothing for it.
//!
//! The bound is the size of what the encoder writes, read from the encoders:
//! - the positional path (`CodecModel::positional_layout_is_valid`) writes the
//!   fixed bytes from 0 to the end of the last fixed field's word
//!   (docs/adr/0095 §2), and a trailing payload after the padding a
//!   `sce:dma-burst-align` codec zero-fills up to the payload's own offset;
//! - the streaming path writes each field in declaration order: a fixed field
//!   at the bytes its width rounds up to, a VLE integer at the cap of the
//!   minimal encoding the encoder writes (a decode reads longer ones, which
//!   no slot holds: a slot holds what this encoder wrote), a payload at
//!   its `sce:max-size`, a list at its count times the body, an embedded body or
//!   the body of the arm a variant holds at that codec's own bound;
//! - a CBOR map and a content-line component are bounded by the arithmetic
//!   their C11 renderers already carry for `MAX_ENCODED_BYTES`, which this
//!   module calls and does not repeat.
//!
//! An optional field (`sce:present-if`, `optional<T>`) counts at its full width:
//! the bound is of the largest frame, the one with every optional present.
//!
//! The size is computed as a term of the limits its bounds name
//! ([`largest_encoded_term`], docs/adr/0118 D2, in the one algebra of
//! [`crate::forge::term`]): a bound written `name=N` is the limit `name`,
//! and the number every function here answers is the term's value at the
//! build's limits, held at the largest `u64` past it ([`frame_bytes`]).
//!
//! The module is pure. The file graph that resolves a codec's imports is read
//! by the caller (`validate_broadcast_log_cross_refs`), which hands over a
//! [`SizedCodec`] with every import it could read already resolved.

use std::collections::BTreeMap;
use std::fmt;

use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, ForgeKind, FrameBound, Measured, SceType,
};
use crate::forge::term::{Atom, Term};

/// A codec document together with what each of its imports resolved to, so that
/// its size can be judged without touching a file.
#[derive(Debug, Clone)]
pub struct SizedCodec {
    pub model: CodecModel,
    /// What each `<sce:import>` alias of the document names, for the aliases
    /// that name a readable document of the kind the size needs. An alias that
    /// is absent did not resolve (no such file, another kind, or a cycle of
    /// imports): a codec that needs it has no bound.
    pub imports: BTreeMap<String, SizedImport>,
    /// The document's `<sce:import>`s as it declares them, each with what it
    /// binds of the codec it names (its flag binds and its variant dispatch):
    /// what a read of the codec hands each codec it holds, which the crossing
    /// read of a variant's arm reads (`crate::forge::cross_plan`, docs/adr/0072,
    /// amendment of 2026-12-15). Empty where a test builds the codec by hand.
    pub declared: Vec<crate::forge::model::ForgeImport>,
    /// The enums and records the document's aliases name, read as the one type
    /// grammar's size calculus reads them (docs/adr/0086, section 2): what a
    /// CBOR entry's list of records is sized by. A record no import resolves is
    /// absent, and a codec whose list holds it has no bound.
    pub scope: crate::forge::value_type::TypeScope,
}

/// What an import contributes to the size of the codec that names it.
#[derive(Debug, Clone)]
pub enum SizedImport {
    /// A codec held as an embedded body, a list entry or a variant arm.
    Codec(Box<SizedCodec>),
    /// An enum a content-line entry is written as: the text of a variant, so
    /// the length in bytes of the longest of its texts (docs/adr/0015).
    Enum { longest_text: u64 },
}

/// Why a codec has no encoded size that is a constant of the build. It reads as
/// the clause that follows "is not a build-time constant: " in
/// `broadcast-log/element-size-unbounded`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbounded {
    /// The document has no wire form at all.
    NoWireForm(String),
    /// A declaration the bound needs is not written.
    Missing {
        /// The field or entry, and how it is declared.
        subject: String,
        /// The attribute that would bound it, as written in the document.
        declaration: &'static str,
    },
    /// An import the bound needs does not resolve to a readable document of the
    /// kind it needs, or closes a cycle of imports.
    Unresolved {
        /// The field, entry or arm that names the import.
        site: String,
        alias: String,
    },
    /// A codec held by this one has no bound.
    Within {
        site: String,
        alias: String,
        inner: Box<Unbounded>,
    },
    /// A byte string or a text is bounded by a limit the build that compiles
    /// the tree fixes (docs/adr/0222), so no number states the frame at
    /// generation. The codec's own constant names the limit
    /// ([`largest_frame_term_at_build`]); what needs a number (a slot of a
    /// broadcast log, the bound of a length that counts the codec's frame, the
    /// frame of a codec that holds it) has none.
    AtBuild {
        /// The field, and how it is declared.
        subject: String,
        /// The limit's name.
        limit: String,
    },
}

impl Unbounded {
    /// A document of a kind that is not a codec: it writes no bytes of its own
    /// (a procedure is a state machine; only a codec has a wire form).
    pub fn no_wire_form(kind: ForgeKind) -> Self {
        Self::NoWireForm(format!(
            "a {kind} document has no wire form, so it has no encoded size"
        ))
    }
}

impl fmt::Display for Unbounded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWireForm(why) => f.write_str(why),
            Self::Missing {
                subject,
                declaration,
            } => write!(f, "{subject} has no {declaration}"),
            Self::Unresolved { site, alias } => write!(
                f,
                "{site} names the import '{alias}', which is not a readable document of the \
                 kind needed here or closes a cycle of imports (a recursive codec has no \
                 largest size)"
            ),
            Self::Within { site, alias, inner } => write!(
                f,
                "{site} holds '{alias}', whose own size is unbounded: {inner}"
            ),
            Self::AtBuild { subject, limit } => write!(
                f,
                "{subject} is bounded by the build limit '{limit}', which the build that \
                 compiles the tree fixes, so no number states it at generation"
            ),
        }
    }
}

/// What the largest frame of a codec is counted for. One size, read three
/// ways, and never a second formula: the readings differ in what a byte string
/// and a list are counted at ([`Measured`]) and in how long a variable-length
/// integer is on the side that counts ([`FrameBound`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    /// What a byte string, a text and a list are counted at.
    pub held: Measured,
    /// The side of the wire the frame is counted on.
    pub side: FrameBound,
}

impl Measure {
    /// The largest frame of the language, as an encode writes it: every byte
    /// string and list at the bound the protocol states, on every node. What a
    /// broadcast log's slot holds (docs/adr/0062), what the encoded length of a
    /// body is bounded by (docs/adr/0065 §6 R9) and the most bytes a call of an
    /// encode answers (docs/adr/0205, D2).
    pub const LANGUAGE: Self = Self {
        held: Measured::Bound,
        side: FrameBound::Written,
    };

    /// The largest frame this node's encode writes: a byte string and a list
    /// at what the node's storing form holds, the deployment's capacity where
    /// it gives one and the bound where it gives none (docs/adr/0077 §7). What
    /// a generated `MAX_ENCODED_BYTES` states, what an encode's buffer is
    /// reserved at and what a transmit slot holds.
    pub const WRITTEN: Self = Self {
        held: Measured::Held,
        side: FrameBound::Written,
    };

    /// The largest frame a decode on this node accepts: [`Self::WRITTEN`] with
    /// each variable-length integer at the longest encoding a peer may send of
    /// it. What a receive slot holds.
    pub const RECEIVED: Self = Self {
        held: Measured::Held,
        side: FrameBound::Received,
    };

    /// What `field`, a byte string, a text or a list of the codec whose fields
    /// are `fields`, is counted at, as a term of the limit its bound names: its
    /// bound, or what a storing form holds of it. `None` where nothing states
    /// it.
    fn of(self, field: &CodecField, fields: &[CodecField]) -> Option<Term> {
        match self.held {
            Measured::Bound => field.bound_term(fields),
            Measured::Held => field.storage_term(fields),
        }
    }
}

/// The number a frame's term is at the build's limits: its value, held at the
/// largest `u64` past it, so that an absurd declaration keeps a bound and
/// never a wrapped, smaller one. Every atom of a frame's term has its number
/// at this build.
pub fn frame_bytes(term: &Term) -> u64 {
    term.at_build()
        .map_or(u64::MAX, |bytes| u64::try_from(bytes).unwrap_or(u64::MAX))
}

/// The most bytes any value of `codec` encodes to, or why there is no such
/// number: its largest frame as the language bounds it ([`Measure::LANGUAGE`]),
/// the value of [`largest_encoded_term`] at the build's limits.
pub fn largest_encoded_bytes(codec: &SizedCodec) -> Result<u64, Unbounded> {
    largest_frame_bytes(codec, Measure::LANGUAGE)
}

/// The largest frame of `codec` counted for `measure`, or why it has none:
/// the value of [`largest_frame_term`] at the build's limits.
pub fn largest_frame_bytes(codec: &SizedCodec, measure: Measure) -> Result<u64, Unbounded> {
    largest_frame_term(codec, measure).map(|term| frame_bytes(&term))
}

/// The largest frame of `codec` as the language bounds it, as a term of the
/// limits its bounds and the bounds of every codec it holds name
/// (docs/adr/0118, D2): a bound written `name=N` is the limit `name`, every
/// other a number. Its value at the build's limits is
/// [`largest_encoded_bytes`], and at any other setting of them the frame the
/// build computes under that setting. Refused with the reasons
/// [`largest_encoded_bytes`] gives.
pub fn largest_encoded_term(codec: &SizedCodec) -> Result<Term, Unbounded> {
    largest_frame_term(codec, Measure::LANGUAGE)
}

/// The largest frame of `codec` counted for `measure`, as a term of the
/// limits its bounds name ([`largest_encoded_term`]), or why it has none.
pub fn largest_frame_term(codec: &SizedCodec, measure: Measure) -> Result<Term, Unbounded> {
    match codec.model.encoding {
        CodecEncoding::Positional => {
            largest_frame_term_with(&codec.model, measure, &mut |alias: &str| match codec
                .imports
                .get(alias)
            {
                Some(SizedImport::Codec(body)) => Some(largest_frame_term(body, measure)),
                _ => None,
            })
        }
        CodecEncoding::Cbor => cbor_codec(codec, measure.held),
        CodecEncoding::ContentLine => content_line_codec(codec, measure.held),
        // A text a grammar reads is lifted from a text and printed into one
        // (docs/adr/0163, D12); no frame holds it, so it has no encoded size.
        CodecEncoding::Grammar => Err(Unbounded::NoWireForm(format!(
            "codec '{}' is a text a grammar reads (docs/adr/0163), which no frame holds, so it \
             has no encoded size",
            codec.model.name
        ))),
    }
}

/// A CBOR map: `C` of the codec (docs/adr/0101, section 4.1), the one size its
/// C11 renderer's `<NAME>_MAX_BYTES` states too, once every enum, record and
/// union an entry's type names resolves in the codec's imports
/// ([`SizedCodec::scope`]), each top-level text and byte string counted at
/// `measured`. Every text and byte string states its bound
/// (docs/adr/0101, section 1.3). A size past 2^64 - 1 bytes, which a compile of
/// the codec refuses (`validation/encoded-size-overflow`), is held at the
/// largest `u64`, as every size this pass computes is.
fn cbor_codec(codec: &SizedCodec, measured: Measured) -> Result<Term, Unbounded> {
    use crate::forge::value_type::SizeError;
    let m = &codec.model;
    let unresolved = |site: String, why: SizeError| match why {
        SizeError::Unresolved { alias } => Some(Unbounded::Unresolved { site, alias }),
        SizeError::ContainsItself { cycle } => Some(Unbounded::Unresolved {
            site,
            alias: cycle.first().cloned().unwrap_or_default(),
        }),
        SizeError::Overflow => None,
        // A codec's entry holds no map, refused where the entry is read
        // (docs/adr/0108, D7); one built here has no size, and says why.
        why @ SizeError::NoWireForm { .. } => Some(Unbounded::NoWireForm(format!("{site}: {why}"))),
        // A generic codec has no wire form of its own: each instance has its
        // argument's (docs/adr/0166, D5).
        why @ SizeError::Parameter { .. } => Some(Unbounded::NoWireForm(format!("{site}: {why}"))),
        // A use of a member whose bounds no term fits holds no value, refused
        // where the import is read (docs/adr/0164, D3); one built here says why.
        why @ SizeError::NoValue { .. } => Some(Unbounded::NoWireForm(format!("{site}: {why}"))),
    };
    for entry in &m.cbor_entries {
        if let Err(why) =
            crate::forge::value_type::codec_cbor_max_len(entry.present_type(), &codec.scope)
        {
            if let Some(refusal) = unresolved(format!("entry '{}'", entry.id), why) {
                return Err(refusal);
            }
        }
    }
    match crate::forge::cbor_codec::max_encoded_term(m, measured, &codec.scope) {
        Ok(term) => Ok(term),
        Err(why) => unresolved(format!("codec '{}'", m.name), why)
            .map_or(Ok(Term::constant(u128::from(u64::MAX))), Err),
    }
}

/// A content-line component: the arithmetic of the C11 renderer, over the
/// longest text of each enum the codec imports, once every entry has what that
/// arithmetic counts it at (`measured`: its bounds, or what a storing form
/// holds of it; [`crate::forge::model::ContentLineEntry::uncounted`]) and
/// every enum it imports resolves.
fn content_line_codec(codec: &SizedCodec, measured: Measured) -> Result<Term, Unbounded> {
    let Some(component) = codec.model.content_line.as_ref() else {
        return Err(Unbounded::NoWireForm(
            "the codec is written as content lines and declares no component".to_string(),
        ));
    };
    for entry in &component.entries {
        if let SceType::Enum(reference) = entry.present_type() {
            if !matches!(
                codec.imports.get(&reference.alias),
                Some(SizedImport::Enum { .. })
            ) {
                return Err(Unbounded::Unresolved {
                    site: format!("entry '{}'", entry.id),
                    alias: reference.alias.clone(),
                });
            }
        }
        if let Some(held) = entry.uncounted(measured) {
            return Err(Unbounded::Missing {
                subject: format!("entry '{}'", entry.id),
                declaration: held.declaration(),
            });
        }
    }
    let longest_text = |alias: &str| match codec.imports.get(alias) {
        Some(SizedImport::Enum { longest_text }) => *longest_text,
        _ => 0,
    };
    Ok(crate::forge::content_line_codec::max_encoded_term_with(
        &codec.model,
        &longest_text,
        measured,
    )
    .expect("every entry was found to have what it is counted at above"))
}

/// What a codec reads of the largest frame of a codec it holds, by the alias
/// that imports it: the frame, why it has none, or `None` where the alias names
/// no codec the build could read ([`held_bytes`]).
pub type HeldFrames<'a> = dyn FnMut(&str) -> Option<Result<u64, Unbounded>> + 'a;

/// [`HeldFrames`] of terms: what a codec reads of the largest frame of a codec
/// it holds, as a term of the limits that codec's bounds name.
pub type HeldTerms<'a> = dyn FnMut(&str) -> Option<Result<Term, Unbounded>> + 'a;

/// The largest frame of `m`, a codec of byte-positioned fields
/// (`CodecEncoding::Positional`), counted for `measure`: its fields in wire
/// order, then the arm a variant holds. `held` answers the largest frame of each
/// codec it holds, counted for the same measure.
///
/// The one formula, whoever resolves the imports: the pass that reads a codec's
/// documents ([`largest_frame_bytes`]) recurses through it, and the generator,
/// which is handed imports already measured, reads their answers through it.
pub fn largest_frame_bytes_with(
    m: &CodecModel,
    measure: Measure,
    held: &mut HeldFrames<'_>,
) -> Result<u64, Unbounded> {
    largest_frame_term_with(m, measure, &mut |alias: &str| held_term(held, alias))
        .map(|term| frame_bytes(&term))
}

/// [`largest_frame_bytes_with`] as a term of the limits the bounds of `m`
/// and of each codec it holds name: `held` answers the term of each codec it
/// holds. The one formula: [`largest_frame_bytes_with`] is its value at the
/// build's limits.
pub fn largest_frame_term_with(
    m: &CodecModel,
    measure: Measure,
    held: &mut HeldTerms<'_>,
) -> Result<Term, Unbounded> {
    frame_term(m, measure, Late::Refused, held)
}

/// What a byte string or a text whose bound the build that compiles the tree
/// fixes (docs/adr/0222) is counted at, where the deployment gives it no
/// capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Late {
    /// Nothing: what needs a number of the frame has none
    /// ([`Unbounded::AtBuild`]).
    Refused,
    /// The limit, an atom of the term ([`Atom::BuildLimit`]).
    Counted,
}

/// The one formula of a frame: [`largest_frame_term_with`], each field
/// whose bound the build that compiles the tree fixes counted as `late` says.
fn frame_term(
    m: &CodecModel,
    measure: Measure,
    late: Late,
    held: &mut HeldTerms<'_>,
) -> Result<Term, Unbounded> {
    let mut total = if m.positional_layout_is_valid() {
        positional_fields(m, measure, late)?
    } else {
        streamed_fields(m, measure, late, held)?
    };
    if let Some(variant) = &m.variant {
        // Exactly one arm is written, so the codec is bounded by its largest.
        let mut widest = Term::zero();
        for arm in &variant.arms {
            let site = format!("the variant arm for tag value {}", arm.value);
            widest = widest.max(&held_bytes(&site, &arm.body_alias, held(&arm.body_alias))?);
        }
        if let Some(arm) = &variant.default_arm {
            widest = widest.max(&held_bytes(
                "the default variant arm",
                &arm.body_alias,
                held(&arm.body_alias),
            )?);
        }
        total = total.plus(&widest);
    }
    Ok(total)
}

/// The positional encode: the fixed bytes up to the end of the last fixed
/// field's word, a byte no field holds among them (docs/adr/0095 §2), then the
/// payload.
fn positional_fields(m: &CodecModel, measure: Measure, late: Late) -> Result<Term, Unbounded> {
    let mut written = Term::constant(u128::from(crate::forge::bit_layout::fixed_end(
        &m.fields,
        m.default_endian,
    )));
    for field in m.fields.iter().filter(|f| f.is_variable_length()) {
        // A codec with a `sce:dma-burst-align` field zero-fills up to the offset
        // of each payload before writing it.
        if m.has_dma_aligned_fields() {
            written = written.max(&Term::constant(u128::from(field.byte_offset)));
        }
        written = written.plus(&payload_bytes(field, &m.fields, measure, late)?);
    }
    Ok(written)
}

/// The streaming encode: each field in declaration order, at the bytes its own
/// width takes. A field's `sce:byte` is its place in the order here and counts
/// for nothing.
fn streamed_fields(
    m: &CodecModel,
    measure: Measure,
    late: Late,
    held: &mut HeldTerms<'_>,
) -> Result<Term, Unbounded> {
    let mut total = Term::zero();
    for field in &m.fields {
        let site = format!("field '{}'", field.id);
        let bytes = match &field.bit_size {
            BitSize::Fixed { bits } => Term::constant(u128::from(bits.div_ceil(8))),
            BitSize::Tail | BitSize::LengthRef { .. } => {
                payload_bytes(field, &m.fields, measure, late)?
            }
            BitSize::Vle { width_bits } => {
                Term::constant(u128::from(measure.side.vle_bytes(*width_bits)))
            }
            BitSize::QuicVarint { width_bits } => {
                Term::constant(u128::from(measure.side.quic_varint_bytes(*width_bits)))
            }
            BitSize::Repeat { .. } => {
                let count = measure
                    .of(field, &m.fields)
                    .ok_or_else(|| Unbounded::Missing {
                        subject: format!("field '{}' (a <sce:repeat>)", field.id),
                        declaration: "max-count",
                    })?;
                let alias = field.repeat_body_alias.as_deref().unwrap_or_default();
                held_bytes(&site, alias, held(alias))?.times(&count)
            }
            BitSize::TlvChain { .. } => {
                let depth = measure
                    .of(field, &m.fields)
                    .ok_or_else(|| Unbounded::Missing {
                        subject: format!("field '{}' (a <sce:tlv-chain>)", field.id),
                        declaration: "max-depth",
                    })?;
                let alias = field.tlv_chain_body_alias.as_deref().unwrap_or_default();
                held_bytes(&site, alias, held(alias))?.times(&depth)
            }
            BitSize::Embed => {
                let alias = field.embed_body_alias.as_deref().unwrap_or_default();
                held_bytes(&site, alias, held(alias))?
            }
        };
        total = total.plus(&bytes);
    }
    Ok(total)
}

/// A `tail` or `length-ref` payload at what `measure` counts it at: its bound
/// ([`CodecField::bound`]), its `sce:max-size` met with what the field that
/// carries its length can say, or what a storing form holds of it
/// ([`CodecField::storage_held`]); one whose bound the build that compiles the
/// tree fixes at what `late` says. `fields` is the codec's field list.
fn payload_bytes(
    field: &CodecField,
    fields: &[CodecField],
    measure: Measure,
    late: Late,
) -> Result<Term, Unbounded> {
    if let Some(bytes) = measure.of(field, fields) {
        return Ok(bytes);
    }
    let subject = format!(
        "field '{}' (sce:bit-size=\"{}\")",
        field.id,
        field.bit_size.as_attr()
    );
    match (field.bound_at_build(), late) {
        (Some(limit), Late::Counted) => Ok(Term::atom(Atom::BuildLimit {
            name: limit.name().to_string(),
        })),
        (Some(limit), Late::Refused) => Err(Unbounded::AtBuild {
            subject,
            limit: limit.name().to_string(),
        }),
        (None, _) => Err(Unbounded::Missing {
            subject,
            declaration: "sce:max-size",
        }),
    }
}

/// [`largest_frame_term_with`] of `m`, counted for `measure`, where a byte
/// string or a text whose bound the build that compiles the tree fixes
/// (docs/adr/0222) is counted at that limit, an atom with no number at
/// generation ([`Atom::BuildLimit`]): the frame as that build states it, by
/// the one formula. A field the deployment gives a capacity is counted at it,
/// a number, as it is everywhere; where no field is counted at such a limit,
/// the term is the one [`largest_frame_term_with`] answers. `held` answers the
/// number of each codec `m` holds: a codec that holds one whose frame such a
/// limit moves has none.
///
/// A codec that zero-fills up to a payload's offset (`sce:dma-burst-align`)
/// with a field counted at such a limit is refused by the first such field,
/// as it was where the frame was the sum of an empty frame and the limits:
/// the term would state the larger of the padding and what precedes it, and
/// stating it is a change of what the tree holds that docs/adr/0222 does not
/// make.
pub fn largest_frame_term_at_build(
    m: &CodecModel,
    measure: Measure,
    held: &mut HeldFrames<'_>,
) -> Result<Term, Unbounded> {
    if m.has_dma_aligned_fields() {
        if let Some(field) = m.fields.iter().find(|field| {
            field.bound_at_build().is_some() && measure.of(field, &m.fields).is_none()
        }) {
            return payload_bytes(field, &m.fields, measure, Late::Refused);
        }
    }
    frame_term(m, measure, Late::Counted, &mut |alias: &str| {
        held_term(held, alias)
    })
}

/// The frame `held` answers of the codec `alias` names, as a term: its number.
fn held_term(held: &mut HeldFrames<'_>, alias: &str) -> Option<Result<Term, Unbounded>> {
    held(alias).map(|frame| frame.map(|bytes| Term::constant(u128::from(bytes))))
}

/// What the codec that holds the import `alias` at `site` reads of the
/// import's bound: `held` is the largest frame of the codec the alias names
/// ([`largest_frame_bytes`]), or `None` where the alias names no codec the
/// build could read, one that closes a cycle of imports among them. A codec it
/// holds having no bound, it has none either, and says through which site.
///
/// The one reading of a held codec's bound: the size of a codec that holds
/// another ([`largest_frame_bytes_with`]) and the bound of a length that counts
/// a body (`codec_totality`, docs/adr/0065 §6 R9) both answer through it, so the
/// two name an unbounded body with one sentence.
pub fn held_bytes<T>(
    site: &str,
    alias: &str,
    held: Option<Result<T, Unbounded>>,
) -> Result<T, Unbounded> {
    match held {
        Some(Ok(bytes)) => Ok(bytes),
        Some(Err(inner)) => Err(Unbounded::Within {
            site: site.to_string(),
            alias: alias.to_string(),
            inner: Box::new(inner),
        }),
        None => Err(Unbounded::Unresolved {
            site: site.to_string(),
            alias: alias.to_string(),
        }),
    }
}

/// The first list of `codec` whose walk no frame ends (docs/adr/0077 §7): one
/// that states no `max-count` and whose entry can take no bytes. A list read to
/// the end of the frame never reaches the end, and one read by count runs as many
/// times as the frame says, reading nothing. A chain is no such list, since its
/// entry reads a header.
pub fn list_that_cannot_move(codec: &SizedCodec) -> Option<&CodecField> {
    codec.model.fields.iter().find(|field| {
        matches!(field.bit_size, BitSize::Repeat { .. })
            && field.max_count.is_none()
            && body_can_take_no_bytes(
                codec,
                field.repeat_body_alias.as_deref().unwrap_or_default(),
            )
    })
}

/// Whether some value of `codec` encodes to no bytes. ⚠ SOUND BY REFUSAL, as the
/// bound above: yes wherever a byte is not certain, an import that does not
/// resolve among them, since the answer is what lets a list go unbounded.
fn can_take_no_bytes(codec: &SizedCodec) -> bool {
    match codec.model.encoding {
        CodecEncoding::Positional => {
            !codec.model.fields.iter().any(|f| always_writes(codec, f))
                && codec.model.variant.as_ref().is_none_or(|variant| {
                    variant
                        .arms
                        .iter()
                        .chain(variant.default_arm.iter())
                        .any(|arm| body_can_take_no_bytes(codec, &arm.body_alias))
                })
        }
        // A CBOR map writes its head, and a content-line component its lines.
        // A text a grammar reads is held by no frame, whose size it would leave
        // unbounded (`largest_encoded_bytes`), so it takes no part here.
        CodecEncoding::Cbor | CodecEncoding::ContentLine | CodecEncoding::Grammar => false,
    }
}

/// Whether `field` writes a byte in every value of `codec`. A length or a count is
/// a field of its own, so the content it measures need not write one.
fn always_writes(codec: &SizedCodec, field: &CodecField) -> bool {
    field.present_if.is_none()
        && match &field.bit_size {
            BitSize::Fixed { bits } => *bits > 0,
            BitSize::Vle { .. } | BitSize::QuicVarint { .. } => true,
            BitSize::Tail
            | BitSize::LengthRef { .. }
            | BitSize::Repeat { .. }
            | BitSize::TlvChain { .. } => false,
            BitSize::Embed => !body_can_take_no_bytes(
                codec,
                field.embed_body_alias.as_deref().unwrap_or_default(),
            ),
        }
}

/// [`can_take_no_bytes`] of the codec the import `alias` names.
fn body_can_take_no_bytes(codec: &SizedCodec, alias: &str) -> bool {
    match codec.imports.get(alias) {
        Some(SizedImport::Codec(body)) => can_take_no_bytes(body),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_source::DocumentLabel;
    use crate::forge::model::ForgeDocument;
    use crate::forge::parser::parse_forge;

    /// A codec document: `attrs` follow `sce:kind="codec"` on the root, `imports`
    /// are the `<sce:import>` lines and `body` the data model's elements.
    fn codec_xml(attrs: &str, imports: &str, body: &str) -> String {
        format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" {attrs} name="sized" version="1.0">
{imports}
  <datamodel>
{body}
  </datamodel>
</scxml>"##
        )
    }

    /// A byte-positioned codec, big endian.
    fn positional_xml(imports: &str, body: &str) -> String {
        codec_xml(r#"sce:default-endian="big""#, imports, body)
    }

    fn model_of(xml: &str) -> CodecModel {
        let label = DocumentLabel {
            identifier: "sized",
            diagnostic_label: ".scxml-fixture",
        };
        match parse_forge(xml, label) {
            Ok(Some(ForgeDocument::Codec(model))) => model,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    /// An entry that holds one byte, always or only under the input `N`.
    fn entry(gate: &str) -> SizedImport {
        let body =
            format!(r#"<sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8" {gate}/>"#);
        SizedImport::Codec(Box::new(sized(
            &positional_xml(
                r#"<sce:flag-inputs><sce:flag-input name="N" width="1"/></sce:flag-inputs>"#,
                &body,
            ),
            Vec::new(),
        )))
    }

    /// A list of the entries imported as `entry`, with its `max-count` taken away
    /// when `bounded` is false. The parser still requires one, so the model is
    /// what can state none (docs/adr/0077 §7).
    fn list_of(imports: Vec<(&str, SizedImport)>, bounded: bool) -> SizedCodec {
        let mut codec = sized(
            &positional_xml(
                r#"<sce:import src="entry.scxml" kind="codec" as="entry"/>"#,
                r#"<sce:repeat id="items" type="entry" sce:byte="0" until-eof="true" max-count="4"/>"#,
            ),
            imports,
        );
        if !bounded {
            codec.model.fields[0].max_count = None;
        }
        codec
    }

    fn cannot_move(codec: &SizedCodec) -> Option<&str> {
        list_that_cannot_move(codec).map(|field| field.id.as_str())
    }

    #[test]
    fn a_list_with_no_bound_moves_only_on_an_entry_that_takes_a_byte() {
        assert_eq!(
            cannot_move(&list_of(vec![("entry", entry(""))], false)),
            None
        );
        assert_eq!(
            cannot_move(&list_of(
                vec![("entry", entry(r#"sce:present-if="N""#))],
                false
            )),
            Some("items")
        );
    }

    #[test]
    fn a_stated_bound_ends_a_walk_whatever_its_entry_takes() {
        assert_eq!(
            cannot_move(&list_of(
                vec![("entry", entry(r#"sce:present-if="N""#))],
                true
            )),
            None
        );
    }

    #[test]
    fn an_entry_that_does_not_resolve_is_taken_to_take_nothing() {
        assert_eq!(cannot_move(&list_of(Vec::new(), false)), Some("items"));
    }

    /// A variant whose tag is its caller's, so it writes only the arm it holds:
    /// one arm that takes a byte, and `other`.
    fn variant(other: SizedImport) -> SizedImport {
        SizedImport::Codec(Box::new(sized(
            &positional_xml(
                r#"<sce:import src="a.scxml" kind="codec" as="full"/>
                   <sce:import src="b.scxml" kind="codec" as="other"/>"#,
                r#"<sce:variant>
                     <sce:arm value="0x00" type="full"/>
                     <sce:arm value="0x01" type="other" default="true"/>
                   </sce:variant>"#,
            ),
            vec![("full", entry("")), ("other", other)],
        )))
    }

    #[test]
    fn a_variant_takes_a_byte_only_if_every_arm_does() {
        assert_eq!(
            cannot_move(&list_of(vec![("entry", variant(entry("")))], false)),
            None
        );
        assert_eq!(
            cannot_move(&list_of(
                vec![("entry", variant(entry(r#"sce:present-if="N""#)))],
                false
            )),
            Some("items")
        );
    }

    #[test]
    fn a_byte_a_field_always_writes_makes_the_arms_no_matter() {
        let tagged = SizedImport::Codec(Box::new(sized(
            &positional_xml(
                r#"<sce:import src="b.scxml" kind="codec" as="other"/>"#,
                r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                   <sce:variant tag="tag">
                     <sce:arm value="0x00" type="other"/>
                     <sce:default type="other"/>
                   </sce:variant>"#,
            ),
            vec![("other", entry(r#"sce:present-if="N""#))],
        )));
        assert_eq!(cannot_move(&list_of(vec![("entry", tagged)], false)), None);
    }

    /// The codec with the imports the test resolves by hand.
    fn sized(xml: &str, imports: Vec<(&str, SizedImport)>) -> SizedCodec {
        SizedCodec {
            model: model_of(xml),
            imports: imports
                .into_iter()
                .map(|(alias, import)| (alias.to_string(), import))
                .collect(),
            declared: Vec::new(),
            scope: crate::forge::value_type::TypeScope::default(),
        }
    }

    fn body(xml: &str) -> SizedImport {
        SizedImport::Codec(Box::new(sized(xml, Vec::new())))
    }

    /// The refusal of a codec that has none of its imports.
    fn refusal(xml: &str) -> Unbounded {
        largest_encoded_bytes(&sized(xml, Vec::new())).expect_err("the codec has no bound")
    }

    /// The codec of `xml` with the bound of its field `id` taken away. A
    /// document cannot leave it out, since the parser requires it
    /// (docs/adr/0077 §5), and the size of a model that has none is still
    /// refused by name.
    fn without_bound(xml: &str, id: &str, imports: Vec<(&str, SizedImport)>) -> SizedCodec {
        let mut codec = sized(xml, imports);
        let field = codec
            .model
            .fields
            .iter_mut()
            .find(|f| f.id == id)
            .expect("the field is declared");
        field.max_size = None;
        field.max_count = None;
        codec
    }

    /// A body whose bound is the bytes of one `uint16` / one `uint32`.
    fn uint16_body() -> SizedImport {
        body(&positional_xml(
            "",
            r#"<data id="seq" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>"#,
        ))
    }

    fn uint32_body() -> SizedImport {
        body(&positional_xml(
            "",
            r#"<data id="word" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>"#,
        ))
    }

    /// A locator: a 64-bit VLE length and a string of at most 128 bytes.
    fn locator_xml(string_attrs: &str) -> String {
        positional_xml(
            "",
            &format!(
                r#"<sce:field id="locator_len" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="locator" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="locator_len" {string_attrs}/>"#
            ),
        )
    }

    // --- The positional path ---

    #[test]
    fn fixed_fields_are_the_sum_of_their_widths() {
        // byte 0: uint32 = 4 bytes; byte 4: uint16 = 2 bytes. 4 + 2 = 6.
        let xml = positional_xml(
            "",
            r#"<data id="sensor" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
    <data id="level" sce:type="uint16" sce:byte="4" sce:bit-size="16"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(6));
    }

    #[test]
    fn sub_byte_fields_that_share_an_offset_are_one_byte() {
        // Three fields at byte 0 (3 + 3 + 2 bits) are one byte; the uint8 at
        // byte 1 is another. 1 + 1 = 2.
        let xml = positional_xml(
            "",
            r#"<data id="priority" sce:type="uint8" sce:byte="0" sce:bit-offset="5" sce:bit-size="3"/>
    <data id="channel" sce:type="uint8" sce:byte="0" sce:bit-offset="2" sce:bit-size="3"/>
    <data id="direction" sce:type="uint8" sce:byte="0" sce:bit-offset="0" sce:bit-size="2"/>
    <data id="after" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(2));
    }

    #[test]
    fn a_length_ref_payload_adds_its_max_size() {
        // msgId (1) + len (1) + payload at most 32 = 34.
        let xml = positional_xml(
            "",
            r#"<data id="msgId" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <data id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
          sce:length-field="len" sce:max-size="32"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(34));
    }

    #[test]
    fn a_dma_aligned_payload_starts_at_its_own_offset() {
        // msg_id (1) + reserved (1) are zero-filled up to byte 32, where the
        // payload of at most 64 bytes starts: 32 + 64 = 96.
        let xml = positional_xml(
            "",
            r#"<sce:field id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="reserved" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="aligned_payload" sce:type="bytes" sce:byte="32"
               sce:bit-size="tail" sce:max-size="64"
               sce:dma-burst-align="32"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(96));
    }

    // --- The streaming path ---

    #[test]
    fn a_gated_field_counts_at_its_full_width() {
        // flags (1) + seq (2, present when the flag is set) = 3.
        let xml = positional_xml(
            "",
            r#"<sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_seq" bit="0"/>
    </sce:flags>
    <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="16"
               sce:present-if="flags.has_seq"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(3));
    }

    #[test]
    fn a_vle_integer_counts_at_its_cap_and_a_string_at_its_max_size() {
        // A u64 VLE is at most 9 bytes; the string is at most 128: 9 + 128 = 137.
        let xml = locator_xml(r#"sce:max-size="128""#);
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(137));
    }

    /// A bound that names a limit is counted at the number the build gives the
    /// name (docs/adr/0077 section 8): the model holds that number, so the size
    /// moves with the limit, and is the number written when the build gives none.
    #[test]
    fn a_named_max_size_is_counted_at_the_number_the_build_gives_it() {
        let xml = locator_xml(r#"sce:max-size="locator=128""#);
        {
            let _as_written = crate::limits::scope(&crate::limits::Limits::none());
            assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(137));
        }
        let given = crate::limits::Limits::parse(["locator=262148"]).expect("a limit");
        let _scope = crate::limits::scope(&given);
        let model = model_of(&xml);
        let locator = model
            .fields
            .iter()
            .find(|f| f.id == "locator")
            .expect("the field is declared");
        assert_eq!(locator.max_size, Some(262_148));
        assert_eq!(locator.max_size_limit.as_deref(), Some("locator"));
        // A u64 VLE is at most 9 bytes: 9 + 262148.
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(262_157));
        assert!(
            crate::limits::unused().is_empty(),
            "the field took the limit"
        );
    }

    #[test]
    fn a_quic_varint_counts_at_the_longest_length_its_width_takes() {
        // RFC 9000 §16: a uint8 past 63 takes 2 bytes, a uint16 past 16383
        // takes 4, a uint32 past 2^30 - 1 and any uint64 take 8: 2 + 4 + 8 + 8 = 22.
        let xml = positional_xml(
            "",
            r#"<sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="quic-varint"/>
    <sce:field id="b" sce:type="uint16" sce:byte="1" sce:bit-size="quic-varint"/>
    <sce:field id="c" sce:type="uint32" sce:byte="2" sce:bit-size="quic-varint"/>
    <sce:field id="d" sce:type="uint64" sce:byte="3" sce:bit-size="quic-varint"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(22));
    }

    #[test]
    fn an_embedded_codec_adds_its_own_bound() {
        // tag (1) + the locator embedded as is (137) = 138.
        let xml = positional_xml(
            r#"<sce:import src="locator.scxml" kind="codec" as="locator_codec"/>"#,
            r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="locator" type="locator_codec" sce:byte="1"/>"#,
        );
        let locator = body(&locator_xml(r#"sce:max-size="128""#));
        assert_eq!(
            largest_encoded_bytes(&sized(&xml, vec![("locator_codec", locator)])),
            Ok(138)
        );
    }

    #[test]
    fn a_repeat_is_its_count_times_its_body() {
        // num_frags (1) + at most 32 entries of a uint16 (2 each) = 1 + 64 = 65.
        let xml = positional_xml(
            r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>"#,
            r#"<sce:field id="num_frags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="frags" type="elem" sce:byte="1" count="num_frags" max-count="32"/>"#,
        );
        assert_eq!(
            largest_encoded_bytes(&sized(&xml, vec![("elem", uint16_body())])),
            Ok(65)
        );
    }

    #[test]
    fn a_tlv_chain_is_its_depth_times_its_entry() {
        // The entry is type (1) + len (1) + a value of at most 32 = 34.
        // header (1) + at most 8 entries = 1 + 8 * 34 = 273.
        let entry = body(&positional_xml(
            "",
            r#"<sce:field id="entry_type" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="entry_len"  sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="entry_body" sce:type="bytes" sce:byte="2"
               sce:bit-size="length-ref" sce:length-field="entry_len"
               sce:max-size="32"/>"#,
        ));
        let xml = positional_xml(
            r#"<sce:import src="entry.scxml" kind="codec" as="entry"/>"#,
            r#"<sce:field id="header_flags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="entry" sce:byte="1"
                   max-depth="8"/>"#,
        );
        assert_eq!(
            largest_encoded_bytes(&sized(&xml, vec![("entry", entry)])),
            Ok(273)
        );
    }

    /// A repeat's `max-count` and a chain's `max-depth` that name a limit are
    /// counted at the numbers the build gives them, as a field's `sce:max-size`
    /// is.
    #[test]
    fn a_named_count_and_depth_are_counted_at_the_numbers_the_build_gives_them() {
        let entry = body(&positional_xml(
            "",
            r#"<sce:field id="entry_type" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="entry_len"  sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="entry_body" sce:type="bytes" sce:byte="2"
               sce:bit-size="length-ref" sce:length-field="entry_len"
               sce:max-size="32"/>"#,
        ));
        let repeated = positional_xml(
            r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>"#,
            r#"<sce:field id="num_frags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="frags" type="elem" sce:byte="1" count="num_frags"
                max-count="frags=32"/>"#,
        );
        let chained = positional_xml(
            r#"<sce:import src="entry.scxml" kind="codec" as="entry"/>"#,
            r#"<sce:field id="header_flags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="entry" sce:byte="1"
                   max-depth="depth=8"/>"#,
        );
        let given = crate::limits::Limits::parse(["frags=100", "depth=16"]).expect("limits");
        let _scope = crate::limits::scope(&given);
        // num_frags (1) + at most 100 entries of a uint16 (2 each) = 201.
        assert_eq!(
            largest_encoded_bytes(&sized(&repeated, vec![("elem", uint16_body())])),
            Ok(201)
        );
        // header (1) + at most 16 entries of 34 = 545.
        assert_eq!(
            largest_encoded_bytes(&sized(&chained, vec![("entry", entry)])),
            Ok(545)
        );
        assert!(crate::limits::unused().is_empty(), "both took their limits");
        let names = |xml: &str| {
            model_of(xml)
                .fields
                .iter()
                .map(|f| (f.max_count_limit.clone(), f.max_depth_limit.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&repeated)[1], (Some("frags".to_string()), None));
        assert_eq!(names(&chained)[1], (None, Some("depth".to_string())));
    }

    #[test]
    fn a_variant_is_its_tag_and_its_largest_arm() {
        // tag (1) + the largest of the arms: leaf 2, scalar 4, default 4 = 5.
        let xml = positional_xml(
            r#"<sce:import src="leaf.scxml" kind="codec" as="leaf"/>
  <sce:import src="scalar.scxml" kind="codec" as="scalar"/>"#,
            r#"<data id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="tag">
      <sce:arm value="0x01" type="leaf"/>
      <sce:arm value="0x02" type="scalar" default="true"/>
      <sce:default type="scalar"/>
    </sce:variant>"#,
        );
        let imports = vec![("leaf", uint16_body()), ("scalar", uint32_body())];
        assert_eq!(largest_encoded_bytes(&sized(&xml, imports)), Ok(5));
    }

    // --- The CBOR map ---

    const CBOR_ENTRIES: &str = r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="source" sce:type="string" sce:key="1" sce:max-size="64" sce:direction="out"/>
    <data id="id" sce:type="bytes" sce:key="0" sce:length="16" sce:direction="out"/>
    <data id="pattern" sce:type="uint8" sce:key="3" sce:direction="out"/>
    <data id="payload" sce:type="bytes" sce:key="5" sce:max-size="256" sce:direction="out"/>
    <data id="deadline" sce:type="optional&lt;uint64&gt;" sce:key="12" sce:direction="out"/>
    <data id="urgent" sce:type="optional&lt;bool&gt;" sce:key="7" sce:direction="out"/>"#;

    const CBOR_ATTRS: &str = r#"sce:encoding="cbor" sce:codec-format="2""#;

    #[test]
    fn a_cbor_map_is_the_bound_its_c11_renderer_carries() {
        // `C` of the codec (docs/adr/0101, section 4.1): the map head for 6
        // entries is 1 byte, then key + value per entry, each number at the
        // longest head its width takes:
        //   source   (key 1)  1 + (head(64) = 2 + 64)   = 67
        //   id       (key 0)  1 + (head(16) = 1 + 16)   = 18
        //   pattern  (key 3)  1 + 2 (a uint8)           = 3
        //   payload  (key 5)  1 + (head(256) = 3 + 256) = 260
        //   deadline (key 12) 1 + 9 (a uint64)          = 10
        //   urgent   (key 7)  1 + 1                     = 2
        // 1 + 67 + 18 + 3 + 260 + 10 + 2 = 361, where every integer counted
        // at 9 bytes made it 368 (docs/adr/0101, section 8.4).
        let xml = codec_xml(CBOR_ATTRS, "", CBOR_ENTRIES);
        let codec = sized(&xml, Vec::new());
        assert_eq!(largest_encoded_bytes(&codec), Ok(361));
        assert_eq!(
            crate::forge::cbor_codec::max_encoded_bytes(
                &codec.model,
                crate::forge::model::Measured::Bound,
                &codec.scope
            ),
            Ok(361)
        );
    }

    /// The scope of a closed enum `Level` of `uint8` numbers 0 to 2, a closed
    /// enum `Status` of `int8` whose longest number, -25, takes a two-byte head,
    /// and an open enum `Nrc` over `uint16`.
    fn enum_scope() -> crate::forge::value_type::TypeScope {
        use crate::forge::value_type::{ScopedEnum, ScopedVariant, TypeScope};
        let enumeration = |underlying: SceType, strict: bool, values: &[i128]| ScopedEnum {
            identity: String::new(),
            name: "e".to_string(),
            variants: values
                .iter()
                .map(|&value| ScopedVariant {
                    name: format!("v{value}"),
                    value,
                })
                .collect(),
            underlying,
            strict,
        };
        let mut scope = TypeScope::default();
        scope.enums.insert(
            "Level".to_string(),
            enumeration(SceType::Uint8, true, &[0, 1, 2]),
        );
        scope.enums.insert(
            "Status".to_string(),
            enumeration(SceType::Int8, true, &[0, 5, -25]),
        );
        scope.enums.insert(
            "Nrc".to_string(),
            enumeration(SceType::Uint16, false, &[0, 16]),
        );
        scope
    }

    #[test]
    fn a_cbor_enum_and_a_narrow_integer_are_their_longest_heads() {
        // docs/adr/0101, section 4.1: a closed enum is the longest head of its
        // declared numbers, -25 being major type 1 of 24, two bytes; an open
        // enum is its carrier's; a narrow integer its width's. The map head is
        // 1 and every key 1.
        let xml = codec_xml(
            CBOR_ATTRS,
            r#"  <sce:import kind="enum" src="level.scxml" as="Level"/>
  <sce:import kind="enum" src="status.scxml" as="Status"/>
  <sce:import kind="enum" src="nrc.scxml" as="Nrc"/>"#,
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="level" sce:type="enum:Level" sce:key="0" sce:direction="out"/>
    <data id="status" sce:type="optional&lt;enum:Status&gt;" sce:key="1" sce:direction="out"/>
    <data id="nrc" sce:type="enum:Nrc" sce:key="2" sce:direction="out"/>
    <data id="small" sce:type="int16" sce:key="3" sce:direction="out"/>"#,
        );
        let codec = SizedCodec {
            scope: enum_scope(),
            ..sized(&xml, Vec::new())
        };
        // 1 + (1 + 1) + (1 + 2) + (1 + 3) + (1 + 3) = 14.
        assert_eq!(largest_encoded_bytes(&codec), Ok(14));
        // An enum the imports do not resolve has no size, and is named at its
        // entry.
        let unresolved = sized(&xml, Vec::new());
        assert_eq!(
            largest_encoded_bytes(&unresolved),
            Err(Unbounded::Unresolved {
                site: "entry 'level'".to_string(),
                alias: "Level".to_string(),
            })
        );
    }

    #[test]
    fn the_job_status_codec_is_the_size_docs_adr_0101_works_out() {
        // docs/adr/0101, section 4.2: 1 + (1 + 5) + (1 + 34) + (1 + 9) +
        // (1 + 2) + (1 + 2) + (1 + 5) = 64.
        let xml = codec_xml(
            CBOR_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="elapsed_ms" sce:type="uint32" sce:key="0" sce:direction="out"/>
    <data id="note" sce:type="optional&lt;string[32]&gt;" sce:key="1" sce:direction="out"/>
    <data id="codes" sce:type="list&lt;uint8&gt;[4]" sce:key="2" sce:direction="out"/>
    <data id="tag" sce:type="optional&lt;uint8&gt;" sce:key="3" sce:direction="out"/>
    <data id="retry" sce:type="optional&lt;uint8&gt;" sce:key="4" sce:direction="out"/>
    <data id="count" sce:type="uint32" sce:key="5" sce:direction="out"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(64));
    }

    #[test]
    fn a_cbor_map_past_the_largest_size_is_held_at_it() {
        // `list<list<list<record:Entry>[N]>[N]>[N]` at N = 2^32 - 1: each
        // record is 38 bytes, so the outer list is past 2^64 - 1 bytes. The
        // compile refuses it (`validation/encoded-size-overflow`); this pass
        // holds it at the largest `u64`, never at a wrapped, smaller number.
        let xml = codec_xml(
            CBOR_ATTRS,
            r#"  <sce:import kind="event-schema" src="entry.scxml" as="Entry"/>"#,
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="huge" sce:type="list&lt;list&lt;list&lt;record:Entry&gt;[4294967295]&gt;[4294967295]&gt;[4294967295]" sce:key="0" sce:direction="out"/>"#,
        );
        let codec = SizedCodec {
            scope: entry_scope(),
            ..sized(&xml, Vec::new())
        };
        assert_eq!(largest_encoded_bytes(&codec), Ok(u64::MAX));
        assert_eq!(
            crate::forge::cbor_codec::entry_past_encoded_size(&codec.model, &codec.scope),
            Some((
                "huge".to_string(),
                "list<list<list<record:Entry>[4294967295]>[4294967295]>[4294967295]".to_string()
            ))
        );
    }

    /// A map of an exact id and a list of at most three records of `author`
    /// (`bytes[16]`) and `seq` (`uint64`), the shape of a causal context.
    fn record_list_codec(scope: crate::forge::value_type::TypeScope) -> SizedCodec {
        let xml = codec_xml(
            CBOR_ATTRS,
            r#"  <sce:import kind="event-schema" src="entry.scxml" as="Entry"/>"#,
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="id" sce:type="bytes" sce:key="0" sce:length="16" sce:direction="out"/>
    <data id="context" sce:type="list&lt;record:Entry&gt;[3]" sce:key="4" sce:direction="out"/>"#,
        );
        SizedCodec {
            scope,
            ..sized(&xml, Vec::new())
        }
    }

    fn entry_scope() -> crate::forge::value_type::TypeScope {
        use crate::forge::value_type::{Bound, ScopedRecord, TypeScope, ValueType};
        let mut scope = TypeScope::default();
        scope.records.insert(
            "Entry".to_string(),
            ScopedRecord {
                identity: "entry".to_string(),
                name: "entry".to_string(),
                fields: vec![
                    (
                        "author".to_string(),
                        ValueType::Bytes { max: Bound::of(16) },
                    ),
                    ("seq".to_string(), ValueType::Scalar(SceType::Uint64)),
                ],
                scope: TypeScope::default(),
                added: Default::default(),
                lineage: Default::default(),
                blobs: Default::default(),
            },
        );
        scope
    }

    #[test]
    fn a_cbor_list_of_records_is_its_bound_times_its_largest_record() {
        // The map head for 2 entries is 1 byte, then key + value per entry:
        //   id      (key 0)  1 + (head(16) = 1 + 16)                  = 18
        //   context (key 4)  1 + (head(3) = 1) + 3 * record           = 116
        // where a record is head(2) + "author" (1 + 6) + bytes[16] (1 + 16)
        // + "seq" (1 + 3) + uint64 (9) = 1 + 7 + 17 + 4 + 9 = 38, so the list
        // is 1 + 3 * 38 = 115 and the entry 1 + 115 = 116.
        // 1 + 18 + 116 = 135.
        let codec = record_list_codec(entry_scope());
        assert_eq!(largest_encoded_bytes(&codec), Ok(135));
    }

    #[test]
    fn a_cbor_list_whose_record_does_not_resolve_has_no_bound() {
        let codec = record_list_codec(crate::forge::value_type::TypeScope::default());
        assert_eq!(
            largest_encoded_bytes(&codec),
            Err(Unbounded::Unresolved {
                site: "entry 'context'".to_string(),
                alias: "Entry".to_string(),
            })
        );
    }

    // --- The content-line component ---

    const CONTENT_LINE_ATTRS: &str =
        r#"sce:encoding="content-line" sce:codec-format="2" sce:component="VEVENT""#;

    #[test]
    fn a_content_line_component_is_the_bound_its_c11_renderer_carries() {
        // BEGIN:VEVENT CRLF and END:VEVENT CRLF: 2 * 6 + 6 + 4 + 4 = 26, for the
        // six letters of VEVENT.
        //   UID      logical 3 + 1 + 8 (the string)   = 12; physical 12 + 2 + 3 * 1 = 17
        //   SEQUENCE logical 8 + 1 + 20 (an integer)  = 29; physical 29 + 2 + 3 * 1 = 34
        // 26 + 17 + 34 = 77.
        let xml = codec_xml(
            CONTENT_LINE_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="8"/>
    <data id="seq" sce:type="optional&lt;uint16&gt;" sce:property="SEQUENCE"/>"#,
        );
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(77));
    }

    /// A content-line entry's bound names its limit in its own attribute, as a
    /// positional field's does (docs/adr/0077 section 8), and is counted at the
    /// number the build gives the name.
    #[test]
    fn a_content_line_entry_bound_is_counted_at_the_number_the_build_gives_it() {
        let xml = codec_xml(
            CONTENT_LINE_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="uid_max=8"/>
    <data id="seq" sce:type="optional&lt;uint16&gt;" sce:property="SEQUENCE"/>"#,
        );
        {
            // As written, the bound is the 8 of the test above: 77.
            let _as_written = crate::limits::scope(&crate::limits::Limits::none());
            assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(77));
        }
        let given = crate::limits::Limits::parse(["uid_max=40"]).expect("a limit");
        let _scope = crate::limits::scope(&given);
        let model = model_of(&xml);
        let uid = model
            .content_line
            .as_ref()
            .and_then(|c| c.entries.iter().find(|e| e.id == "uid"))
            .expect("the entry is declared");
        assert_eq!(uid.max_size, Some(40));
        assert_eq!(uid.max_size_limit.as_deref(), Some("uid_max"));
        // UID logical 3 + 1 + 40 = 44; physical 44 + 2 + 3 * 1 = 49.
        // 26 + 49 + 34 = 109.
        assert_eq!(largest_encoded_bytes(&sized(&xml, Vec::new())), Ok(109));
        assert!(
            crate::limits::unused().is_empty(),
            "the entry took the limit"
        );
    }

    fn enum_entry_xml() -> String {
        codec_xml(
            CONTENT_LINE_ATTRS,
            r#"<sce:import src="lifecycle.scxml" kind="enum" as="lifecycle"/>"#,
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="status" sce:type="optional&lt;enum:lifecycle&gt;" sce:property="STATUS"/>"#,
        )
    }

    #[test]
    fn a_content_line_enum_is_written_as_its_longest_text() {
        // 26 for the component (see the test above), then STATUS: logical
        // 6 + 1 + 12 (the longest text) = 19; physical 19 + 2 + 3 * 1 = 24.
        // 26 + 24 = 50.
        let imports = vec![("lifecycle", SizedImport::Enum { longest_text: 12 })];
        assert_eq!(
            largest_encoded_bytes(&sized(&enum_entry_xml(), imports)),
            Ok(50)
        );
    }

    #[test]
    fn a_content_line_enum_that_did_not_resolve_is_refused() {
        match refusal(&enum_entry_xml()) {
            Unbounded::Unresolved { site, alias } => {
                assert!(site.contains("'status'"), "{site}");
                assert_eq!(alias, "lifecycle");
            }
            other => panic!("expected Unresolved, got {other:?}"),
        }
    }

    #[test]
    fn a_content_line_string_without_a_bound_is_refused() {
        // The parser holds every string to a bound; a model built another way
        // is refused here and not bounded by zero.
        let xml = codec_xml(
            CONTENT_LINE_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="8"/>"#,
        );
        let mut codec = sized(&xml, Vec::new());
        let component = codec.model.content_line.as_mut().expect("a component");
        component.entries[0].max_size = None;
        match largest_encoded_bytes(&codec) {
            Err(Unbounded::Missing {
                subject,
                declaration,
            }) => {
                assert!(subject.contains("'uid'"), "{subject}");
                assert_eq!(declaration, "sce:max-size");
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }

    #[test]
    fn a_content_line_codec_with_no_component_is_refused() {
        let xml = codec_xml(
            CONTENT_LINE_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="8"/>"#,
        );
        let mut codec = sized(&xml, Vec::new());
        codec.model.content_line = None;
        assert!(matches!(
            largest_encoded_bytes(&codec),
            Err(Unbounded::NoWireForm(_))
        ));
    }

    // --- What has no bound ---

    #[test]
    fn a_tail_payload_without_a_max_size_is_refused_by_name() {
        let xml = positional_xml(
            "",
            r#"<data id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="8"/>"#,
        );
        match largest_encoded_bytes(&without_bound(&xml, "payload", Vec::new()))
            .expect_err("the payload has no bound")
        {
            Unbounded::Missing {
                subject,
                declaration,
            } => {
                assert!(subject.contains("'payload'"), "{subject}");
                assert!(subject.contains("tail"), "{subject}");
                assert_eq!(declaration, "sce:max-size");
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }

    /// A payload with no `sce:max-size` is bounded by the width of its length
    /// (docs/adr/0077 §1, §7): a `uint8` length says at most 255 bytes.
    #[test]
    fn a_length_ref_payload_without_a_max_size_counts_at_its_lengths_width() {
        let xml = positional_xml(
            "",
            r#"<data id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="body" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
          sce:length-field="len" sce:max-size="8"/>"#,
        );
        assert_eq!(
            largest_encoded_bytes(&without_bound(&xml, "body", Vec::new())),
            Ok(1 + 255)
        );
    }

    /// A payload whose length a VLE `uint64` carries and that states no
    /// `sce:max-size` has a bound past `u32::MAX`, which is held as none, and
    /// is refused naming the field and the declaration that bounds it.
    #[test]
    fn a_length_ref_payload_bounded_by_nothing_is_refused_by_name() {
        let xml = positional_xml(
            "",
            r#"<data id="len" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <data id="body" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
          sce:length-field="len" sce:max-size="8"/>"#,
        );
        match largest_encoded_bytes(&without_bound(&xml, "body", Vec::new()))
            .expect_err("the body has no bound")
        {
            Unbounded::Missing {
                subject,
                declaration,
            } => {
                assert!(subject.contains("'body'"), "{subject}");
                assert!(subject.contains("length-ref"), "{subject}");
                assert_eq!(declaration, "sce:max-size");
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }

    #[test]
    fn a_string_without_a_max_size_is_refused_on_the_streaming_path_too() {
        let codec = without_bound(&locator_xml(r#"sce:max-size="128""#), "locator", Vec::new());
        match largest_encoded_bytes(&codec).expect_err("the locator has no bound") {
            Unbounded::Missing {
                subject,
                declaration,
            } => {
                assert!(subject.contains("'locator'"), "{subject}");
                assert_eq!(declaration, "sce:max-size");
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }

    #[test]
    fn a_repeat_with_no_count_bound_is_refused_by_name() {
        let xml = positional_xml(
            r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>"#,
            r#"<sce:repeat id="msgs" type="elem" sce:byte="0" until-eof="true" max-count="4"/>"#,
        );
        let codec = without_bound(&xml, "msgs", vec![("elem", uint16_body())]);
        match largest_encoded_bytes(&codec) {
            Err(Unbounded::Missing {
                subject,
                declaration,
            }) => {
                assert!(subject.contains("'msgs'"), "{subject}");
                assert_eq!(declaration, "max-count");
            }
            other => panic!("expected Missing, got {other:?}"),
        }
    }

    #[test]
    fn an_embedded_codec_that_did_not_resolve_is_refused() {
        // The alias is absent from the resolved imports: a file that is not
        // there, a document of another kind, or a codec that imports itself.
        let xml = positional_xml(
            r#"<sce:import src="locator.scxml" kind="codec" as="locator_codec"/>"#,
            r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="locator" type="locator_codec" sce:byte="1"/>"#,
        );
        match refusal(&xml) {
            Unbounded::Unresolved { site, alias } => {
                assert!(site.contains("'locator'"), "{site}");
                assert_eq!(alias, "locator_codec");
            }
            other => panic!("expected Unresolved, got {other:?}"),
        }
    }

    #[test]
    fn a_variant_arm_that_did_not_resolve_is_refused() {
        let xml = positional_xml(
            r#"<sce:import src="leaf.scxml" kind="codec" as="leaf"/>"#,
            r#"<data id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="tag">
      <sce:arm value="0x01" type="leaf" default="true"/>
      <sce:default type="leaf"/>
    </sce:variant>"#,
        );
        match refusal(&xml) {
            Unbounded::Unresolved { site, alias } => {
                assert!(site.contains("variant arm"), "{site}");
                assert_eq!(alias, "leaf");
            }
            other => panic!("expected Unresolved, got {other:?}"),
        }
    }

    #[test]
    fn a_body_with_no_bound_is_named_through_the_codec_that_holds_it() {
        let xml = positional_xml(
            r#"<sce:import src="locator.scxml" kind="codec" as="locator_codec"/>"#,
            r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="locator" type="locator_codec" sce:byte="1"/>"#,
        );
        let locator = SizedImport::Codec(Box::new(without_bound(
            &locator_xml(r#"sce:max-size="128""#),
            "locator",
            Vec::new(),
        )));
        let codec = sized(&xml, vec![("locator_codec", locator)]);
        let refused = largest_encoded_bytes(&codec).expect_err("the body has no bound");
        match &refused {
            Unbounded::Within { site, alias, inner } => {
                assert!(site.contains("'locator'"), "{site}");
                assert_eq!(alias, "locator_codec");
                assert!(matches!(**inner, Unbounded::Missing { .. }), "{inner:?}");
            }
            other => panic!("expected Within, got {other:?}"),
        }
        let text = refused.to_string();
        assert!(text.contains("'locator_codec'"), "{text}");
        assert!(text.contains("sce:max-size"), "{text}");
    }

    #[test]
    fn a_document_that_is_not_a_codec_has_no_wire_form() {
        let refused = Unbounded::no_wire_form(ForgeKind::Procedure);
        assert!(matches!(refused, Unbounded::NoWireForm(_)));
        assert!(refused.to_string().contains("procedure"), "{refused}");
    }

    #[test]
    fn every_refusal_reads_as_a_clause() {
        let missing = Unbounded::Missing {
            subject: "field 'payload'".to_string(),
            declaration: "sce:max-size",
        };
        assert_eq!(missing.to_string(), "field 'payload' has no sce:max-size");
        let unresolved = Unbounded::Unresolved {
            site: "field 'body'".to_string(),
            alias: "elem".to_string(),
        };
        let text = unresolved.to_string();
        assert!(
            text.starts_with("field 'body' names the import 'elem'"),
            "{text}"
        );
        assert!(text.ends_with("has no largest size)"), "{text}");
        for reason in [&missing, &unresolved] {
            assert!(!reason.to_string().ends_with('.'), "{reason}");
        }
    }

    // --- One size, read for what it is for ---

    /// A codec that holds a list, an embedded body and a variant.
    fn list_body_and_variant_xml() -> String {
        positional_xml(
            r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>
  <sce:import src="leaf.scxml" kind="codec" as="leaf"/>
  <sce:import src="scalar.scxml" kind="codec" as="scalar"/>"#,
            r#"<sce:field id="count" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="items" type="elem" sce:byte="1" count="count" max-count="4"/>
    <sce:embed id="inner" type="elem" sce:byte="2"/>
    <sce:field id="kind" sce:type="uint8" sce:byte="3" sce:bit-size="8"/>
    <sce:variant tag="kind">
      <sce:arm value="0x01" type="leaf"/>
      <sce:arm value="0x02" type="scalar" default="true"/>
      <sce:default type="scalar"/>
    </sce:variant>"#,
        )
    }

    /// The arm of a variant is written after everything else the codec holds,
    /// so the frame is all of it: a size that counted a variant codec as its
    /// fixed bytes and its widest arm left the list and the embedded body out,
    /// and a buffer of that size refused a frame the encode writes. Turns red
    /// where a variant ends the count before the list or the body is added.
    #[test]
    fn a_variant_beside_a_list_and_an_embedded_body_counts_all_three() {
        // count (1) + 4 entries of a uint16 (8) + the embedded uint16 (2) +
        // kind (1) + the widest arm, a uint32 (4) = 16.
        let codec = sized(
            &list_body_and_variant_xml(),
            vec![
                ("elem", uint16_body()),
                ("leaf", uint16_body()),
                ("scalar", uint32_body()),
            ],
        );
        for measure in [Measure::LANGUAGE, Measure::WRITTEN, Measure::RECEIVED] {
            assert_eq!(largest_frame_bytes(&codec, measure), Ok(16), "{measure:?}");
        }
    }

    /// A codec written field by field writes each at its own width, one after
    /// the other: its `sce:byte`s are places in that order, so two eight-byte
    /// fields at bytes 1 and 2 are sixteen bytes and not the nine their
    /// numbers span. Turns red where a field written in turn is counted up to
    /// the byte it names.
    #[test]
    fn fields_written_in_turn_are_each_their_own_width() {
        let xml = positional_xml(
            "",
            r#"<sce:field id="seq" sce:type="uint32" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="sent" sce:type="uint64" sce:byte="1" sce:bit-size="64"/>
    <sce:field id="acked" sce:type="uint64" sce:byte="2" sce:bit-size="64"/>"#,
        );
        let codec = sized(&xml, Vec::new());
        // A u32 VLE is at most 5 bytes written: 5 + 8 + 8.
        assert_eq!(largest_frame_bytes(&codec, Measure::LANGUAGE), Ok(21));
        assert_eq!(largest_frame_bytes(&codec, Measure::WRITTEN), Ok(21));
        // A decode accepts it padded to the 9 bytes of the longest ZInt.
        assert_eq!(largest_frame_bytes(&codec, Measure::RECEIVED), Ok(25));
    }

    /// A frame a decode accepts is longer than any the encode writes by every
    /// variable-length integer a peer may pad: a VLE to nine bytes, a QUIC
    /// integer to eight.
    #[test]
    fn a_received_frame_counts_each_variable_integer_at_its_longest_encoding() {
        let xml = positional_xml(
            "",
            r#"<sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="n" sce:type="uint8" sce:byte="1" sce:bit-size="quic-varint"/>"#,
        );
        let codec = sized(&xml, Vec::new());
        // Written: a u16 VLE is at most 3 bytes, a uint8 QUIC integer 2.
        assert_eq!(largest_frame_bytes(&codec, Measure::WRITTEN), Ok(5));
        assert_eq!(largest_frame_bytes(&codec, Measure::RECEIVED), Ok(9 + 8));
    }

    /// `codec` with the capacity `capacity` given its field `id`, as a
    /// deployment gives it (docs/adr/0077 §7).
    fn with_capacity(mut codec: SizedCodec, id: &str, capacity: u32) -> SizedCodec {
        let field = codec
            .model
            .fields
            .iter_mut()
            .find(|f| f.id == id)
            .expect("the field is declared");
        field.capacity = Some(capacity);
        codec
    }

    const TAILED: &str = r#"<data id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="32"/>"#;

    /// What a node's encode writes is counted at what its storing form holds,
    /// the deployment's capacity, and the frame of the language at the bound
    /// the protocol states, whatever a deployment holds. Turns red where the
    /// two readings count a byte string or a list at one number.
    #[test]
    fn a_capacity_sizes_the_frame_of_its_node_and_not_the_frame_of_the_language() {
        let tailed = with_capacity(sized(&positional_xml("", TAILED), Vec::new()), "payload", 8);
        assert_eq!(largest_frame_bytes(&tailed, Measure::LANGUAGE), Ok(1 + 32));
        assert_eq!(largest_frame_bytes(&tailed, Measure::WRITTEN), Ok(1 + 8));
        assert_eq!(largest_frame_bytes(&tailed, Measure::RECEIVED), Ok(1 + 8));

        let listed = positional_xml(
            r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>"#,
            r#"<sce:field id="num_frags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="frags" type="elem" sce:byte="1" count="num_frags" max-count="32"/>"#,
        );
        let listed = with_capacity(sized(&listed, vec![("elem", uint16_body())]), "frags", 3);
        assert_eq!(
            largest_frame_bytes(&listed, Measure::LANGUAGE),
            Ok(1 + 32 * 2)
        );
        assert_eq!(
            largest_frame_bytes(&listed, Measure::WRITTEN),
            Ok(1 + 3 * 2)
        );
    }

    /// A byte string the protocol bounds by nothing has no largest frame in
    /// the language, and has one on a node whose deployment holds it. A codec
    /// that holds such a body reads the body's frame for the same reading.
    #[test]
    fn a_capacity_gives_a_frame_to_a_node_where_the_language_has_none() {
        let open = with_capacity(
            without_bound(&positional_xml("", TAILED), "payload", Vec::new()),
            "payload",
            8,
        );
        assert!(matches!(
            largest_frame_bytes(&open, Measure::LANGUAGE),
            Err(Unbounded::Missing { .. })
        ));
        assert_eq!(largest_frame_bytes(&open, Measure::WRITTEN), Ok(1 + 8));

        let holder = positional_xml(
            r#"<sce:import src="open.scxml" kind="codec" as="open"/>"#,
            r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="body" type="open" sce:byte="1"/>"#,
        );
        let holder = sized(&holder, vec![("open", SizedImport::Codec(Box::new(open)))]);
        assert!(matches!(
            largest_frame_bytes(&holder, Measure::LANGUAGE),
            Err(Unbounded::Within { .. })
        ));
        assert_eq!(
            largest_frame_bytes(&holder, Measure::WRITTEN),
            Ok(1 + 1 + 8)
        );
    }

    /// A content-line text is counted as a positional byte string is: at its
    /// bound for the language, at what the node holds of it for the node, and
    /// refused by name where the reading has nothing to count it at.
    #[test]
    fn a_content_line_text_is_counted_at_its_bound_or_at_what_its_node_holds() {
        let xml = codec_xml(
            CONTENT_LINE_ATTRS,
            "",
            r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="40"/>"#,
        );
        let mut codec = sized(&xml, Vec::new());
        let count_uid_at = |codec: &mut SizedCodec, bound, capacity| {
            let component = codec.model.content_line.as_mut().expect("a component");
            component.entries[0].max_size = bound;
            component.entries[0].capacity.text = capacity;
        };
        // BEGIN and END: 26. UID at 40: logical 3 + 1 + 40 = 44, physical
        // 44 + 2 + 3 = 49. UID at 8: logical 12, physical 17.
        count_uid_at(&mut codec, Some(40), Some(8));
        assert_eq!(largest_frame_bytes(&codec, Measure::LANGUAGE), Ok(26 + 49));
        assert_eq!(largest_frame_bytes(&codec, Measure::WRITTEN), Ok(26 + 17));
        count_uid_at(&mut codec, None, Some(8));
        assert!(matches!(
            largest_frame_bytes(&codec, Measure::LANGUAGE),
            Err(Unbounded::Missing { .. })
        ));
        assert_eq!(largest_frame_bytes(&codec, Measure::WRITTEN), Ok(26 + 17));
        count_uid_at(&mut codec, None, None);
        assert_eq!(
            largest_frame_bytes(&codec, Measure::WRITTEN),
            Err(Unbounded::Missing {
                subject: "entry 'uid'".to_string(),
                declaration: "sce:max-size",
            })
        );
    }

    /// The generator is handed imports already measured and reads their
    /// answers through the same formula: a codec it holds no answer for, or
    /// one whose answer is a refusal, leaves the holder with no largest frame.
    /// Turns red where a body with no answer is counted for nothing.
    #[test]
    fn a_frame_read_off_measured_imports_refuses_what_they_do_not_answer() {
        fn answered(alias: &str) -> Option<Result<u64, Unbounded>> {
            match alias {
                "elem" | "leaf" => Some(Ok(2)),
                "scalar" => Some(Ok(4)),
                _ => None,
            }
        }
        let model = model_of(&list_body_and_variant_xml());
        assert_eq!(
            largest_frame_bytes_with(&model, Measure::WRITTEN, &mut answered),
            Ok(16)
        );
        assert_eq!(
            largest_frame_bytes_with(&model, Measure::WRITTEN, &mut |alias: &str| {
                answered(alias).filter(|_| alias != "elem")
            }),
            Err(Unbounded::Unresolved {
                site: "field 'items'".to_string(),
                alias: "elem".to_string(),
            })
        );
        let open = Unbounded::Missing {
            subject: "field 'payload'".to_string(),
            declaration: "sce:max-size",
        };
        match largest_frame_bytes_with(&model, Measure::WRITTEN, &mut |alias: &str| {
            if alias == "scalar" {
                Some(Err(open.clone()))
            } else {
                answered(alias)
            }
        }) {
            Err(Unbounded::Within { alias, inner, .. }) => {
                assert_eq!(alias, "scalar");
                assert_eq!(*inner, open);
            }
            other => panic!("expected Within, got {other:?}"),
        }
    }

    // --- The term of the limits a codec's bounds name (docs/adr/0118, D2) ---

    /// The names of the limits `term` reads.
    fn limit_names(term: &Term) -> std::collections::BTreeSet<&str> {
        term.atoms()
            .into_iter()
            .filter_map(|atom| match atom {
                crate::forge::term::Atom::Limit { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The value of `term` where each limit `at` names has the number it gives,
    /// every other atom its value at this build.
    fn value_at(term: &Term, at: &BTreeMap<String, u64>) -> Option<u64> {
        term.value(&|atom| match atom {
            crate::forge::term::Atom::Limit { name, value } => {
                Some(u128::from(at.get(name).copied().unwrap_or(*value)))
            }
            _ => atom.at_build(),
        })
        .and_then(|bytes| u64::try_from(bytes).ok())
    }

    /// The term of the codec `build` reads with no limit given, held to the
    /// sizes the build computes: its value is the largest frame as written, it
    /// names exactly the limits of `moved`, and its value where each of them
    /// has its number there is the largest frame `build` reads under that
    /// setting.
    fn term_follows(build: &dyn Fn() -> SizedCodec, moved: &[(&str, u32)]) -> Term {
        let term = {
            let _as_written = crate::limits::scope(&crate::limits::Limits::none());
            let codec = build();
            let term = largest_encoded_term(&codec).expect("the codec has a bound");
            assert_eq!(
                largest_encoded_bytes(&codec),
                Ok(frame_bytes(&term)),
                "{term} as written"
            );
            term
        };
        let mut given = crate::limits::Limits::none();
        let mut at = BTreeMap::new();
        for (name, value) in moved {
            given = given.with(name, *value).expect("a limit");
            at.insert(name.to_string(), u64::from(*value));
        }
        assert_eq!(
            limit_names(&term),
            at.keys()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>(),
            "the limits {term} names"
        );
        let _moved = crate::limits::scope(&given);
        assert_eq!(
            largest_encoded_bytes(&build()).ok(),
            value_at(&term, &at),
            "{term} at {at:?}"
        );
        term
    }

    /// A payload whose `sce:max-size` names a limit, its length carried by a
    /// `uint8`: the least of the limit and the 255 the carrier can say. Turns
    /// red if the bound is counted at its number and not at the limit, or the
    /// carrier's 255 is lost from the term.
    #[test]
    fn a_named_payload_is_the_least_of_its_limit_and_its_carrier() {
        let build = || {
            sized(
                &positional_xml(
                    "",
                    r#"<sce:field id="msg" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="payload_max=32"/>"#,
                ),
                Vec::new(),
            )
        };
        // msg (1) + len (1) + the payload: 32 as written, 100 moved below the
        // carrier's 255, and the carrier's 255 moved past it.
        let term = term_follows(&build, &[("payload_max", 100)]);
        assert_eq!(term.at_build(), Some(34));
        assert_eq!(term.to_string(), "2 + min(255, payload_max)");
        term_follows(&build, &[("payload_max", 300)]);
        let past = BTreeMap::from([("payload_max".to_string(), 300)]);
        assert_eq!(value_at(&term, &past), Some(257));
    }

    /// A list's `max-count` that names a limit is a factor of the frame, and a
    /// limit a held codec's bound names is a term of the codec that holds it.
    #[test]
    fn a_named_count_and_a_held_codecs_limit_are_terms_of_the_frame() {
        let repeated = || {
            sized(
                &positional_xml(
                    r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>"#,
                    r#"<sce:field id="num_frags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="frags" type="elem" sce:byte="1" count="num_frags"
                max-count="frags=32"/>"#,
                ),
                vec![("elem", uint16_body())],
            )
        };
        // num_frags (1) + 2 bytes for each entry, at most 255 by its count.
        let term = term_follows(&repeated, &[("frags", 100)]);
        assert_eq!(term.at_build(), Some(65));
        term_follows(&repeated, &[("frags", 1000)]);
        let embedding = || {
            sized(
                &positional_xml(
                    r#"<sce:import src="locator.scxml" kind="codec" as="locator_codec"/>"#,
                    r#"<sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="locator" type="locator_codec" sce:byte="1"/>"#,
                ),
                vec![(
                    "locator_codec",
                    body(&locator_xml(r#"sce:max-size="locator=128""#)),
                )],
            )
        };
        // tag (1) + the locator's VLE (9) + its string: 138 as written.
        let term = term_follows(&embedding, &[("locator", 1000)]);
        assert_eq!(term.at_build(), Some(138));
    }

    /// A CBOR text's bound and a list's that name limits: each is counted with
    /// the head its number takes, which grows a byte at 24 and two at 256.
    /// Turns red if a head is counted at the number the build gives the limit.
    #[test]
    fn a_cbor_map_is_a_term_of_its_entries_limits() {
        let build = || {
            sized(
                &codec_xml(
                    CBOR_ATTRS,
                    "",
                    r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="source" sce:type="string[src_max=20]" sce:key="1" sce:direction="out"/>
    <data id="items" sce:type="list&lt;uint16&gt;[items=3]" sce:key="2" sce:direction="out"/>"#,
                ),
                Vec::new(),
            )
        };
        // The map head (1), then key + value per entry:
        //   source (key 1)  1 + head(20) (1) + 20  = 22
        //   items  (key 2)  1 + head(3) (1) + 3 * 3 = 11
        // 1 + 22 + 11 = 34. At src_max = 300 and items = 30:
        //   source 1 + 3 + 300 = 304; items 1 + 2 + 90 = 93; 1 + 304 + 93 = 398.
        let term = term_follows(&build, &[("src_max", 300), ("items", 30)]);
        assert_eq!(term.at_build(), Some(34));
        let moved = BTreeMap::from([("src_max".to_string(), 300), ("items".to_string(), 30)]);
        assert_eq!(value_at(&term, &moved), Some(398));
    }

    /// A content line's text whose bound names a limit is cut once more for
    /// each 70 octets the limit adds to its line. Turns red if the cuts are
    /// counted at the number the build gives the limit.
    #[test]
    fn a_content_line_is_folded_by_the_term_of_its_limit() {
        let build = || {
            sized(
                &codec_xml(
                    CONTENT_LINE_ATTRS,
                    "",
                    r#"    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="uid" sce:type="string" sce:property="UID" sce:max-size="uid_max=8"/>
    <data id="seq" sce:type="optional&lt;uint16&gt;" sce:property="SEQUENCE"/>"#,
                ),
                Vec::new(),
            )
        };
        // 77 as written (the test of the component above). At 200, UID's
        // logical line is 3 + 1 + 200 = 204, cut three times: 204 + 2 + 3 * 3
        // = 215, and 26 + 215 + 34 = 275.
        let term = term_follows(&build, &[("uid_max", 200)]);
        assert_eq!(term.at_build(), Some(77));
        let moved = BTreeMap::from([("uid_max".to_string(), 200)]);
        assert_eq!(value_at(&term, &moved), Some(275));
    }
}
