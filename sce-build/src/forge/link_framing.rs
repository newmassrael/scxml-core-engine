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

use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::generator::ImportContext;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecModel, Endian, FramerLength, LengthCounts, LinkModel, SceType,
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
    /// The framer is its header alone, so its decode of the header's bytes is
    /// its judgment of the header. A framer that reads past its header (a
    /// payload its length field bounds) holds no value until the whole frame
    /// is read, and judges the frame then.
    pub framer_is_header: bool,
}

/// The frame length the framer `codec` states by its field `length`, or why it
/// states none, in words that follow "the framer's header states no frame
/// length by it: ".
pub fn frame_length(codec: &CodecModel, length: &FramerLength) -> Result<FrameLength, String> {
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
    Ok(FrameLength {
        header,
        field: carrier.id.clone(),
        offset: carrier.byte_offset,
        width: bits / 8,
        big_endian,
        counts: length.counts,
        framer_is_header: placed.len() == codec.fields.len(),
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
    frame_length(codec, length).map(Some).map_err(|why| {
        ValidationError::LinkFramingLengthField {
            link_name: link.name.clone(),
            framer_alias: link.framer.clone(),
            length_field: length.field.clone(),
            why,
        }
        .into()
    })
}
