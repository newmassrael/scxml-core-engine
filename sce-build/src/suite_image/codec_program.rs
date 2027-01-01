// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The codec program of a codec message type (docs/adr/0242, D3): the codec's
//! read and write as data, made from the plan its printed forms are printed
//! from, which the profile's C++ codec walker runs. A program says what the
//! wire says of each field of the record view, the entry's key and its shape;
//! what a value is, its variants and its record fields' names, is the record
//! view's type descriptor, which the walker walks beside it. Two emissions of
//! one codec are the same bytes.
//!
//! The layout is docs/SCE_SUITE_IMAGE.md, "Codec programs".

use crate::forge::encode_plan::{CborPlan, CborShape};
use crate::forge::import_context::ImportContext;
use crate::forge::model::{CodecEncoding, CodecModel};

use super::ImageError;

/// The first byte of the program of a CBOR codec.
const CBOR: u8 = 1;

/// The codec program of `codec`, whose imports are `imports`, in the order of
/// its record view's fields; refused by name for a form no program states.
pub fn emit(codec: &CodecModel, imports: &[ImportContext]) -> Result<Vec<u8>, ImageError> {
    match codec.encoding {
        CodecEncoding::Cbor => {
            let plan = CborPlan::of(codec, imports);
            let mut out = Bytes(vec![CBOR]);
            out.count(plan.entries.len())?;
            for item in &plan.entries {
                out.0.push(item.entry.key);
                out.0.push(u8::from(item.required));
                out.shape(&item.value)?;
            }
            out.count(plan.by_key.len())?;
            for &at in &plan.by_key {
                out.count(at)?;
            }
            Ok(out.0)
        }
        CodecEncoding::ContentLine | CodecEncoding::Positional | CodecEncoding::Grammar => {
            Err(ImageError::Unsupported(format!(
                "the codec '{}' is of an encoding no codec program states yet",
                codec.name
            )))
        }
    }
}

/// The bytes of one program, its numbers little-endian and its texts inline.
struct Bytes(Vec<u8>);

impl Bytes {
    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn count(&mut self, count: usize) -> Result<(), ImageError> {
        self.u32(u32::try_from(count).map_err(|_| ImageError::TooLarge("a codec program"))?);
        Ok(())
    }

    fn octets(&mut self, octets: &[u8]) -> Result<(), ImageError> {
        self.count(octets.len())?;
        self.0.extend_from_slice(octets);
        Ok(())
    }

    fn shape(&mut self, shape: &CborShape) -> Result<(), ImageError> {
        match shape {
            CborShape::Int { bits, signed } => {
                self.0.push(0);
                self.u32(*bits);
                self.0.push(u8::from(*signed));
            }
            CborShape::Float { bits } => {
                self.0.push(1);
                self.u32(*bits);
            }
            CborShape::Decimal(decimal) => {
                self.0.push(2);
                self.0.push(decimal.precision());
                self.0.push(decimal.scale());
            }
            CborShape::Bool => self.0.push(3),
            CborShape::Text { max } => {
                self.0.push(4);
                self.u32(*max);
            }
            CborShape::Bytes { max, exact } => {
                self.0.push(5);
                self.u32(*max);
                self.0.push(u8::from(*exact));
            }
            // The variants a number may be are the descriptor's.
            CborShape::Enum(declared) => {
                self.0.push(6);
                self.0.push(u8::from(declared.closed));
            }
            CborShape::Record(record) => {
                self.0.push(7);
                self.count(record.fields.len())?;
                for field in &record.fields {
                    self.octets(field.id.as_bytes())?;
                    self.0.push(u8::from(field.optional));
                    match &field.default {
                        None => self.0.push(0),
                        Some(default) => {
                            self.0.push(1);
                            self.octets(default)?;
                        }
                    }
                    self.shape(&field.shape)?;
                }
                self.count(record.by_key.len())?;
                for &at in &record.by_key {
                    self.count(at)?;
                }
            }
            CborShape::Union(union) => {
                self.0.push(8);
                self.count(union.cases.len())?;
                for case in &union.cases {
                    self.octets(case.variant.as_bytes())?;
                    match &case.record {
                        None => self.0.push(0),
                        Some(record) => {
                            self.0.push(1);
                            self.shape(&CborShape::Record(record.clone()))?;
                        }
                    }
                }
            }
            CborShape::List { elem, max, min } => {
                self.0.push(9);
                self.u32(*max);
                self.u32(*min);
                self.shape(elem)?;
            }
            CborShape::Nullable(elem) => {
                self.0.push(10);
                self.shape(elem)?;
            }
            CborShape::Unresolved { what } => {
                return Err(ImageError::Unsupported(format!(
                    "the type '{what}' has no CBOR wire form"
                )))
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_source::DocumentLabel;
    use crate::forge::model::ForgeDocument;
    use crate::forge::parser::parse_forge;

    /// The CBOR codec whose data model holds `body`.
    fn codec(body: &str) -> CodecModel {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="codec_cbor_program" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
{body}
  </datamodel>
</scxml>"#
        );
        let label = DocumentLabel {
            identifier: "codec_cbor_program",
            diagnostic_label: ".scxml-fixture",
        };
        match parse_forge(&xml, label) {
            Ok(Some(ForgeDocument::Codec(model))) => model,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    /// The entries stand in the record view's order, each with its key and
    /// shape, and the keys' ascending order follows. Red if the program is
    /// written in key order, or a required entry is written as absent-able.
    #[test]
    fn a_cbor_program_says_each_entrys_key_and_shape_in_the_view_order() {
        let model = codec(
            r#"    <data id="urgent" sce:type="optional&lt;bool&gt;" sce:key="7" sce:direction="out"/>
    <data id="id" sce:type="uint8" sce:key="3" sce:direction="out"/>"#,
        );
        let program = emit(&model, &[]).expect("the codec has a program");
        let expected = [
            CBOR, 2, 0, 0, 0, // two entries
            7, 0, 3, // key 7, absent-able, a truth value
            3, 1, 0, 8, 0, 0, 0, 0, // key 3, required, an unsigned byte
            2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, // by key: the second, then the first
        ];
        assert_eq!(program, expected);
        assert_eq!(emit(&model, &[]).expect("again"), program);
    }

    /// A text and a byte string of an exact length state their bounds.
    #[test]
    fn a_cbor_program_states_the_bounds_the_wire_is_held_to() {
        let model = codec(
            r#"    <data id="name" sce:type="string[64]" sce:key="1" sce:direction="out"/>
    <data id="digest" sce:type="bytes" sce:key="0" sce:length="16" sce:direction="out"/>"#,
        );
        let program = emit(&model, &[]).expect("the codec has a program");
        let expected = [
            CBOR, 2, 0, 0, 0, // two entries
            1, 1, 4, 64, 0, 0, 0, // a text of 64 bytes
            0, 1, 5, 16, 0, 0, 0, 1, // sixteen bytes exactly
            2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(program, expected);
    }
}
