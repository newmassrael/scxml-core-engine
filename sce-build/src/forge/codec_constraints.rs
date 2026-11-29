// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a codec's declarations constrain, as sets (docs/adr/0100 §7).
//!
//! This module is the one place that turns the declarations a decode is judged
//! by into sets and masks, beside [`crate::forge::bit_layout`], and is read as
//! it is: the parser and the validators refuse by it, and the roles, the
//! totality, the encode plan and every printer read it. A reader that computes
//! one of these masks from the model again is a defect.
//!
//! It states, so far:
//!
//! - the flags a list such as `entry-id-except` leaves out of a carrier's
//!   value, and the bits that remain ([`resolve_excepted`]);

use crate::forge::model::CodecField;

/// The bits `width` wide that start at `bit`, as a mask over the carrier's
/// integer value: the numbering the flag getters and setters use.
pub fn flag_bits(bit: u32, width: u32) -> u64 {
    let ones = if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    ones.checked_shl(bit).unwrap_or(0)
}

/// Why a whitespace-separated list of `<field>.<flag>` was refused before any
/// flag was resolved ([`read_except_list`]). The caller words each, as it
/// knows which attribute names the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExceptListRefusal {
    /// A token is not `<identifier>.<identifier>`.
    Malformed,
    /// A token names a flag of another field than the one the list narrows.
    OtherField {
        /// The token as written.
        token: String,
    },
    /// A token is listed twice.
    Repeated {
        /// The token as written.
        token: String,
    },
    /// The list names no flag.
    Empty,
}

/// The flag names of `raw`, a whitespace-separated list of `<field>.<flag>`
/// each naming a flag of `field`, in the order written: the grammar of
/// `entry-id-except` on a chain and of `tag-except` on a variant
/// (SCE_FORGE.md §4.6.2), read by this one function.
pub fn read_except_list(raw: &str, field: &str) -> Result<Vec<String>, ExceptListRefusal> {
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let mut except: Vec<String> = Vec::new();
    for token in raw.split_whitespace() {
        let spelled_flag = token
            .split_once('.')
            .filter(|(carrier, flag)| is_ident(carrier) && is_ident(flag));
        let Some((carrier, flag)) = spelled_flag else {
            return Err(ExceptListRefusal::Malformed);
        };
        if carrier != field {
            return Err(ExceptListRefusal::OtherField {
                token: token.to_string(),
            });
        }
        if except.iter().any(|seen| seen == flag) {
            return Err(ExceptListRefusal::Repeated {
                token: token.to_string(),
            });
        }
        except.push(flag.to_string());
    }
    if except.is_empty() {
        return Err(ExceptListRefusal::Empty);
    }
    Ok(except)
}

/// One flag left out of a carrier's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptedFlag {
    /// The flag's name in the carrier.
    pub name: String,
    /// Its first bit.
    pub bit: u32,
    /// How many bits it has.
    pub width: u32,
}

/// The flags a list leaves out of a carrier's value, and the bits of the value
/// that remain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excepted {
    /// The flags left out, in the order the author listed them.
    pub flags: Vec<ExceptedFlag>,
    /// The bits of the carrier's value no listed flag occupies: never zero.
    pub mask: u64,
}

impl Excepted {
    /// The bits the listed flags occupy, their union.
    pub fn bits(&self) -> u64 {
        self.flags
            .iter()
            .fold(0, |taken, flag| taken | flag_bits(flag.bit, flag.width))
    }
}

/// Why the flags a list names could not be left out of a carrier
/// ([`resolve_excepted`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExceptRefusal {
    /// The carrier declares no flag of that name.
    UnknownFlag {
        /// The name listed.
        flag: String,
        /// The carrier's flags, each spelled `<field>.<flag>`.
        declared: Vec<String>,
    },
    /// The listed flags cover every bit of the carrier's `width` bits.
    NothingLeft {
        /// The carrier's width in bits.
        width: u32,
    },
}

/// Resolve `names`, flags of the flags carrier `carrier` of `width` bits,
/// to the bits they occupy and the bits that remain: the one resolution of
/// `entry-id-except` and of `tag-except` (docs/adr/0100 §1.1), so that a
/// chain's identifier and a variant's tag cannot read one list two ways.
pub fn resolve_excepted(
    carrier: &CodecField,
    width: u32,
    names: &[String],
) -> Result<Excepted, ExceptRefusal> {
    let mut flags: Vec<ExceptedFlag> = Vec::new();
    let mut taken = 0u64;
    for name in names {
        let Some(flag) = carrier.flags.iter().find(|f| &f.name == name) else {
            return Err(ExceptRefusal::UnknownFlag {
                flag: name.clone(),
                declared: carrier
                    .flags
                    .iter()
                    .map(|f| format!("{}.{}", carrier.id, f.name))
                    .collect(),
            });
        };
        taken |= flag_bits(flag.bit, flag.width);
        flags.push(ExceptedFlag {
            name: flag.name.clone(),
            bit: flag.bit,
            width: flag.width,
        });
    }
    let mask = flag_bits(0, width) & !taken;
    if mask == 0 {
        return Err(ExceptRefusal::NothingLeft { width });
    }
    Ok(Excepted { flags, mask })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{CodecModel, ForgeDocument};

    /// A codec document, parsed as the generator parses it.
    pub(super) fn codec(xml: &str) -> CodecModel {
        let label = crate::DocumentLabel {
            identifier: "codec_constraints_unit",
            diagnostic_label: ".scxml-fixture",
        };
        match crate::forge::parser::parse_forge(xml, label) {
            Ok(Some(ForgeDocument::Codec(m))) => m,
            _ => panic!("the document is a codec document"),
        }
    }

    /// An extension entry's header: `ext_id` 0..3, `M` 4, `enc` 5..6, `Z` 7.
    fn header() -> CodecField {
        codec(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     sce:kind="codec" sce:default-endian="little" name="entry">
              <datamodel>
                <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                  <sce:flag name="ext_id" bit="0" width="4"/>
                  <sce:flag name="M" bit="4"/>
                  <sce:flag name="enc" bit="5" width="2"/>
                  <sce:flag name="Z" bit="7"/>
                </sce:flags>
              </datamodel>
            </scxml>"#,
        )
        .fields
        .remove(0)
    }

    #[test]
    fn a_flag_occupies_its_width_from_its_bit() {
        assert_eq!(flag_bits(5, 2), 0x60);
        assert_eq!(flag_bits(7, 1), 0x80);
        assert_eq!(flag_bits(0, 64), u64::MAX);
        assert_eq!(flag_bits(64, 1), 0);
    }

    #[test]
    fn a_list_names_flags_of_its_own_field_once_each() {
        assert_eq!(
            read_except_list("header.Z header.M", "header"),
            Ok(vec!["Z".to_string(), "M".to_string()])
        );
        assert_eq!(
            read_except_list("header", "header"),
            Err(ExceptListRefusal::Malformed)
        );
        assert_eq!(
            read_except_list("other.Z", "header"),
            Err(ExceptListRefusal::OtherField {
                token: "other.Z".to_string()
            })
        );
        assert_eq!(
            read_except_list("header.Z header.Z", "header"),
            Err(ExceptListRefusal::Repeated {
                token: "header.Z".to_string()
            })
        );
        assert_eq!(
            read_except_list("  ", "header"),
            Err(ExceptListRefusal::Empty)
        );
    }

    #[test]
    fn the_flags_left_out_leave_the_rest_of_the_carrier() {
        let excepted = resolve_excepted(&header(), 8, &["Z".to_string()]).expect("Z is a flag");
        assert_eq!(excepted.mask, 0x7f);
        assert_eq!(excepted.bits(), 0x80);
        assert_eq!(
            excepted.flags,
            vec![ExceptedFlag {
                name: "Z".to_string(),
                bit: 7,
                width: 1
            }]
        );
    }

    #[test]
    fn a_flag_the_carrier_lacks_or_a_list_that_leaves_nothing_is_refused() {
        assert_eq!(
            resolve_excepted(&header(), 8, &["Q".to_string()]),
            Err(ExceptRefusal::UnknownFlag {
                flag: "Q".to_string(),
                declared: vec![
                    "header.ext_id".to_string(),
                    "header.M".to_string(),
                    "header.enc".to_string(),
                    "header.Z".to_string(),
                ],
            })
        );
        let all: Vec<String> = ["ext_id", "M", "enc", "Z"].map(String::from).to_vec();
        assert_eq!(
            resolve_excepted(&header(), 8, &all),
            Err(ExceptRefusal::NothingLeft { width: 8 })
        );
    }
}
