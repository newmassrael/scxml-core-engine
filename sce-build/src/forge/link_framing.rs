// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What bounds a stream link's frames (docs/adr/0111, amendment of
//! 2026-12-07).
//!
//! A stream carries bytes, not frames, so a link that reads one has to find
//! where each frame ends. It does so one of two ways, which the link states on
//! its framer:
//!
//! * By a prefix of its own, the default: the link writes a length in front of
//!   each frame, in the headroom its transmit pool keeps, and reads it back.
//! * By its framer's header (`<sce:framer length-field="F">`), as a protocol
//!   whose header carries the length of the payload after it does. The link
//!   writes nothing of its own; a frame is the framer's header and the bytes
//!   its length field counts (`length-counts="following"`, the default), or
//!   as many bytes as the field counts, the header among them
//!   (`length-counts="frame"`, an IPv4 total length).
//!
//! The header is the run of the framer's fields from its first byte that are
//! each of fixed width and present in every frame, so that the header alone
//! places each of them; the length field is one of them, an unsigned integer
//! of whole bytes. That is a length field decoder's textbook shape (a header
//! of fixed length, a length field at a fixed offset and width, and what the
//! length counts), and [`frame_length`] reads it from the framer or says why
//! the framer has none. The bound a frame is held to is no fact of the
//! framer: it is the length of the slot the instance receives into, which
//! the deployment chooses.
//!
//! Whether a header can be refused, which loses where the stream's frames
//! start, is a fact of the document too, and [`FrameLength::judge`] states it
//! once for every target: the framer judges a header only where it is its
//! header alone, and its decode of the header's bytes can refuse one only where
//! a field of it reads a value from some patterns of its bits and not others
//! ([`HeaderJudge`]). A link whose header nothing can refuse, its length
//! counting what follows, generates no path for a lost boundary
//! ([`FrameLength::loses_boundary`]).

use crate::forge::import_context::ImportContext;
use std::path::Path;

use crate::forge::error::{ForgeError, ValidationError};

use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, Endian, ForgeImport, ForgeKind, FramerLength,
    LengthCounts, LinkModel, SceType,
};

/// Where a framer's header states the length of its frame.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FrameLength {
    /// The bytes of the header: the run of the framer's fields from its first
    /// byte each of fixed width and present in every frame.
    pub header: u32,
    /// The field's name.
    pub field: String,
    /// Its first byte within the header.
    pub offset: u32,
    /// Its bytes: one to four, the widths a codec's length field takes.
    pub width: u32,
    /// Its byte order on the wire.
    pub big_endian: bool,
    /// What its value counts.
    pub counts: LengthCounts,
    /// Who judges a header, and whether the judgment can refuse one.
    pub judge: HeaderJudge,
}

/// Who judges a framer's header, and whether its judgment can refuse one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum HeaderJudge {
    /// The framer reads past its header: a field of no fixed width, one
    /// present only where a predicate holds, or a variant's arm. It holds no
    /// value until the whole frame is read and judges the frame then, so no
    /// header alone is refused by it.
    Frame,
    /// The framer is its header alone and its decode of the header's bytes
    /// refuses none: every field a number of fixed width or a value of an open
    /// enum, none holding one value alone, so every pattern of the header's
    /// bits is a value.
    Total,
    /// The framer is its header alone and its decode of the header's bytes can
    /// refuse one.
    Refusing {
        /// The first field whose read can refuse.
        field: String,
    },
}

impl FrameLength {
    /// The framer is its header alone, so its value of a header is its decode
    /// of the header's bytes, and an oversize frame's refusal carries it.
    pub fn framer_is_header(&self) -> bool {
        !matches!(self.judge, HeaderJudge::Frame)
    }

    /// The framer's decode of a header alone can refuse it, so the stream's
    /// reader judges each header by it.
    pub fn framer_refuses_header(&self) -> bool {
        matches!(self.judge, HeaderJudge::Refusing { .. })
    }

    /// A header can be refused, which loses where the stream's frames start:
    /// by the framer's decode of it, or, where the length counts the whole
    /// frame, by a length shorter than the header. Where neither can, every
    /// header states a frame: the stream's reader ends a frame whole or
    /// oversize and in no other way, and no refusal closes the instance.
    pub fn loses_boundary(&self) -> bool {
        self.framer_refuses_header() || matches!(self.counts, LengthCounts::Frame)
    }
}

/// The aliases of the enums among `imports`, a codec's own, read against
/// `dir`, whose set is open (`sce:strict-variants="false"`): a field of one
/// reads a value from every carrier, which tells whether the codec's decode
/// of its header can refuse one ([`HeaderJudge`]). One reading for the link's
/// own generation and for a machine that imports the link
/// (`crate::forge::link_rows::refusal_closes`), so both say the same of a
/// lost boundary.
pub fn open_enums(imports: &[ForgeImport], dir: &Path) -> Vec<String> {
    imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Enum)
        .filter(|import| {
            crate::forge::import_source::enum_model_in(imports, dir, &import.alias)
                .is_some_and(|model| !model.strict_variants)
        })
        .map(|import| import.alias.clone())
        .collect()
}

/// Whether the decode of `field`, a header field of fixed width present in
/// every frame, reads a value from every pattern of its bits: a number, or a
/// value of an enum whose set is open (`sce:strict-variants="false"`), its
/// alias among `open_enums`. A closed enum refuses a carrier no variant
/// declares (`UndeclaredEnumValue`), a field or a flag of it that states the
/// one value every frame holds (`fixed`, docs/adr/0100, section 3) refuses
/// any other (`FixedValueMismatch`), and any other type is held to refuse, so
/// that no header a decode can refuse is called total.
fn read_is_total(field: &CodecField, open_enums: &[String]) -> bool {
    if field.fixed.is_some() || field.flags.iter().any(|flag| flag.fixed.is_some()) {
        return false;
    }
    match &field.sce_type {
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Uint64
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32
        | SceType::Int64
        | SceType::Float32
        | SceType::Float64 => true,
        SceType::Enum(reference) => open_enums.contains(&reference.alias),
        SceType::Bool | SceType::String | SceType::Bytes => false,
    }
}

/// The frame length the framer `codec` states by its field `length`, or why it
/// states none, in words that follow "the framer's header states no frame
/// length by it: ". `open_enums` are the aliases of the open enums the framer
/// imports, whose fields read a value from every carrier.
pub fn frame_length(
    codec: &CodecModel,
    length: &FramerLength,
    open_enums: &[String],
) -> Result<FrameLength, String> {
    if !matches!(codec.encoding, CodecEncoding::Positional) {
        return Err(format!(
            "the codec '{}' is not positional, so no field of it is at an offset a header \
             holds",
            codec.name
        ));
    }
    // The header: the leading fields each of fixed width and present in
    // every frame, in declaration order.
    let mut header_bits: u64 = 0;
    let mut placed = Vec::new();
    for field in &codec.fields {
        let BitSize::Fixed { bits } = field.bit_size else {
            break;
        };
        if field.present_if.is_some() {
            break;
        }
        let start = u64::from(field.byte_offset) * 8 + u64::from(field.bit_offset.unwrap_or(0));
        header_bits = header_bits.max(start + u64::from(bits));
        placed.push(field);
    }
    let header =
        u32::try_from(header_bits.div_ceil(8)).map_err(|_| "its header is too long".to_string())?;
    let Some(carrier) = placed.iter().find(|field| field.id == length.field) else {
        if codec.fields.iter().any(|field| field.id == length.field) {
            return Err(format!(
                "its field '{}' is not placed by the header alone: a field before it, or the \
                 field itself, is of no fixed width or is present only where a predicate \
                 holds",
                length.field
            ));
        }
        return Err(format!("it has no field '{}'", length.field));
    };
    let BitSize::Fixed { bits } = carrier.bit_size else {
        unreachable!("the header holds fields of fixed width");
    };
    let unsigned = matches!(
        carrier.sce_type,
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
    );
    if !unsigned || !matches!(bits, 8 | 16 | 24 | 32) || carrier.bit_offset.is_some_and(|b| b != 0)
    {
        return Err(format!(
            "its field '{}' is no unsigned integer of one to four whole bytes",
            carrier.id
        ));
    }
    let big_endian = match carrier.effective_endian(codec.default_endian) {
        Endian::Big => true,
        Endian::Little => false,
        Endian::Native => {
            return Err(format!(
                "its field '{}' is in the byte order of the host, which no peer reads",
                carrier.id
            ))
        }
    };
    let judge = if placed.len() < codec.fields.len() || codec.variant.is_some() {
        HeaderJudge::Frame
    } else {
        match placed
            .iter()
            .find(|field| !read_is_total(field, open_enums))
        {
            Some(field) => HeaderJudge::Refusing {
                field: field.id.clone(),
            },
            None => HeaderJudge::Total,
        }
    };
    Ok(FrameLength {
        header,
        field: carrier.id.clone(),
        offset: carrier.byte_offset,
        width: bits / 8,
        big_endian,
        counts: length.counts,
        judge,
    })
}

/// The frame length of `link`'s framer where the link frames a stream by its
/// framer's header, read from the framer's import among `imports`.
/// `Ok(None)` for a link a prefix of its own frames, and for one whose framer
/// is not an import the build read, which the reference's own check refuses.
/// The refusal is a [`ValidationError::LinkFramingLengthField`] carried as a
/// [`ForgeError`], the shape a link's generation and its document's check
/// both return.
pub fn judge_link(
    link: &LinkModel,
    imports: &[ImportContext],
) -> Result<Option<FrameLength>, ForgeError> {
    let Some(length) = &link.framer_length else {
        return Ok(None);
    };
    let Some(framer) = imports
        .iter()
        .find(|import| import.alias == link.framer && import.kind == "codec")
    else {
        return Ok(None);
    };
    let Some(codec) = &framer.codec_model else {
        return Ok(None);
    };
    frame_length(codec, length, &framer.codec_open_enums)
        .map(Some)
        .map_err(|why| {
            ValidationError::LinkFramingLengthField {
                link_name: link.name.clone(),
                framer_alias: link.framer.clone(),
                length_field: length.field.clone(),
                why,
            }
            .into()
        })
}
