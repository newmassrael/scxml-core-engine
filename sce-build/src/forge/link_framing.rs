// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What bounds a stream link's frames (docs/adr/0111, amendment of
//! 2026-12-07).
//!
//! A stream carries bytes, not frames, so a link that reads one has to find
//! where each frame ends. It does so one of two ways, which the link states on
//! its framer (`<sce:framer framing="...">`):
//!
//! * `prefix`, the default: the link writes a length of its own in front of
//!   each frame, in the headroom its transmit pool keeps, and reads it back.
//! * `codec`: the framer's own header states the frame's length, as a
//!   protocol whose header carries the length of the payload after it does.
//!   The link writes nothing of its own; the frame is the framer's bytes.
//!
//! A framer frames a stream when its header alone says how long the frame is:
//! its fields are of fixed width up to the last, and the last is either one
//! of them (a frame of one length) or a run of bytes whose length an earlier
//! field of the header carries, the body. That is a length field decoder's
//! textbook shape (a header of fixed length, a length field at a fixed offset
//! and width, an adjustment, and a bound on the body), and [`frame_length`]
//! reads it from the codec or says why the codec has none.

use crate::forge::error::ValidationError;
use crate::forge::generator::ImportContext;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, Endian, LinkFraming, LinkModel, SceType,
};

/// Where a framer's header states the length of its frame.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FrameLength {
    /// The bytes of the header: every field before the body, or the whole
    /// frame of a framer that has no body.
    pub header: u32,
    /// The field that carries the body's length; `None` for a framer whose
    /// every frame is its header.
    pub length: Option<LengthField>,
    /// The most bytes the body holds: the bound the field states
    /// (`sce:max-size`), met with what its length field can say. Zero for a
    /// framer with no body.
    pub body_max: u32,
    /// The body's field, which a row that names a codec decodes its value
    /// from; `None` for a framer with no body.
    pub body: Option<String>,
}

impl FrameLength {
    /// The most bytes a frame holds: its header and the largest body.
    pub fn max_frame(&self) -> u64 {
        u64::from(self.header) + u64::from(self.body_max)
    }
}

/// The field of a header that carries the body's length.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LengthField {
    /// The field's name.
    pub field: String,
    /// Its first byte within the header.
    pub offset: u32,
    /// Its bytes: one to four, the widths a codec's length field takes.
    pub width: u32,
    /// Its byte order on the wire.
    pub big_endian: bool,
    /// What is added to the field's value to give the body's length
    /// (`sce:length-arith`).
    pub adjust: i32,
}

/// The frame length `codec` states in its header, or why it states none, in
/// words that follow "the framer frames no stream by its header: ".
pub fn frame_length(codec: &CodecModel) -> Result<FrameLength, String> {
    if !matches!(codec.encoding, CodecEncoding::Positional) {
        return Err(format!(
            "the codec '{}' is not positional, so no field of it is at an offset a header \
             holds",
            codec.name
        ));
    }
    if codec.variant.is_some() {
        return Err(format!(
            "the codec '{}' is a variant, so its frame's length depends on an arm and not on \
             its header alone",
            codec.name
        ));
    }
    let Some((last, before)) = codec.fields.split_last() else {
        return Err(format!("the codec '{}' declares no field", codec.name));
    };
    for field in &codec.fields {
        if field.present_if.is_some() {
            return Err(format!(
                "its field '{}' is present only where a predicate holds, so where the next \
                 field starts depends on more than the header",
                field.id
            ));
        }
    }
    let header_field = |field: &CodecField| -> Result<(), String> {
        match field.bit_size {
            BitSize::Fixed { .. } => Ok(()),
            _ => Err(format!(
                "its field '{}' is of no fixed width and is not the last field, so the header \
                 has no length of its own",
                field.id
            )),
        }
    };
    for field in before {
        header_field(field)?;
    }
    match last.bit_size {
        BitSize::Fixed { .. } => {
            // A frame of one length: every field fixed, the header the frame.
            let header = header_end(&codec.fields)?;
            if header == 0 {
                return Err(format!("the codec '{}' holds no byte", codec.name));
            }
            Ok(FrameLength {
                header,
                length: None,
                body_max: 0,
                body: None,
            })
        }
        BitSize::LengthRef => {
            if !matches!(last.sce_type, SceType::Bytes) {
                return Err(format!(
                    "its last field '{}' is no run of bytes, and the body a header sizes is one",
                    last.id
                ));
            }
            let header = last.byte_offset;
            if last.bit_offset.is_some_and(|bit| bit != 0) {
                return Err(format!(
                    "its last field '{}' does not start on a byte",
                    last.id
                ));
            }
            if header_end(before)? > header {
                return Err(format!(
                    "a field of its header runs past byte {header}, where its last field '{}' \
                     starts",
                    last.id
                ));
            }
            if header == 0 {
                return Err(format!(
                    "its last field '{}' starts at byte 0, so the frame has no header to state \
                     its length",
                    last.id
                ));
            }
            let named = last.length_field.as_deref().unwrap_or_default();
            let carrier = before
                .iter()
                .find(|field| field.id == named)
                .ok_or_else(|| {
                    format!(
                        "the length of its last field '{}' is carried by '{named}', which is no \
                     field of its header",
                        last.id
                    )
                })?;
            let length = length_field(carrier, last, codec.default_endian)?;
            // The bound the document states, met with what the length field
            // can say. The width alone is no size a buffer is made to: a
            // 32-bit length would ask for four gigabytes.
            let unbounded = || {
                format!(
                    "its last field '{}' states no bound (sce:max-size), so no buffer is made \
                     to hold the longest frame a header may state",
                    last.id
                )
            };
            if last.declared_bound().is_none() {
                return Err(unbounded());
            }
            let body_max = last
                .bound(&codec.fields)
                .and_then(|max| u32::try_from(max).ok())
                .ok_or_else(unbounded)?;
            Ok(FrameLength {
                header,
                length: Some(length),
                body_max,
                body: Some(last.id.clone()),
            })
        }
        _ => Err(format!(
            "its last field '{}' is neither of fixed width nor a run of bytes whose length the \
             header carries (sce:bit-size=\"length-ref\")",
            last.id
        )),
    }
}

/// The byte after the last bit `fields` occupy, each of fixed width.
fn header_end(fields: &[CodecField]) -> Result<u32, String> {
    let mut end_bits: u64 = 0;
    for field in fields {
        let BitSize::Fixed { bits } = field.bit_size else {
            continue;
        };
        let start = u64::from(field.byte_offset) * 8 + u64::from(field.bit_offset.unwrap_or(0));
        end_bits = end_bits.max(start + u64::from(bits));
    }
    u32::try_from(end_bits.div_ceil(8)).map_err(|_| "its header is too long".to_string())
}

/// The header field `carrier` as the length of `body`: an unsigned integer
/// of whole bytes, in a byte order the wire states.
fn length_field(
    carrier: &CodecField,
    body: &CodecField,
    default_endian: Endian,
) -> Result<LengthField, String> {
    let BitSize::Fixed { bits } = carrier.bit_size else {
        return Err(format!(
            "its length field '{}' is of no fixed width",
            carrier.id
        ));
    };
    let unsigned = matches!(
        carrier.sce_type,
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
    );
    if !unsigned || !matches!(bits, 8 | 16 | 24 | 32) || carrier.bit_offset.is_some_and(|b| b != 0)
    {
        return Err(format!(
            "its length field '{}' is no unsigned integer of one to four whole bytes",
            carrier.id
        ));
    }
    let big_endian = match carrier.effective_endian(default_endian) {
        Endian::Big => true,
        Endian::Little => false,
        Endian::Native => {
            return Err(format!(
                "its length field '{}' is in the byte order of the host, which no peer reads",
                carrier.id
            ))
        }
    };
    Ok(LengthField {
        field: carrier.id.clone(),
        offset: carrier.byte_offset,
        width: bits / 8,
        big_endian,
        adjust: body.length_arith.unwrap_or(0),
    })
}

/// The frame length of `link`'s framer where the link frames by it
/// (`framing="codec"`), read from the framer's import among `imports`.
/// `Ok(None)` for a link a prefix frames, and for one whose framer is not an
/// import the build read, which the reference's own check refuses.
pub fn judge_link(
    link: &LinkModel,
    imports: &[ImportContext],
) -> Result<Option<FrameLength>, ValidationError> {
    if link.framing != LinkFraming::Codec {
        return Ok(None);
    }
    let Some(framer) = imports.iter().find(|import| import.alias == link.framer) else {
        return Ok(None);
    };
    match &framer.codec_frame {
        None => Ok(None),
        Some(Ok(frame)) => Ok(Some(frame.clone())),
        Some(Err(why)) => Err(ValidationError::LinkCodecFramingUnbounded {
            link_name: link.name.clone(),
            framer_alias: link.framer.clone(),
            why: why.clone(),
        }),
    }
}
