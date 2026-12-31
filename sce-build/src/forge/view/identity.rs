// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which viewer of a view the subject of a principal is (docs/adr/0194, D7 and
//! A2): a principal is told the server as a text, its issuer's name for it, and
//! a viewer's identity is a value of the type a tuple's `subject_id` is
//! (docs/adr/0151, D5).

use crate::forge::model::SceType;
use crate::forge::value_type::ValueType;

/// How the subject of a principal is read as a viewer's identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectIdentity {
    /// The identity is a text of at most `max` bytes, the subject as it is.
    Text { max: u32 },
    /// The identity is an unsigned integer of at most `most`, the subject its one
    /// decimal spelling.
    Unsigned { most: u64 },
}

impl SubjectIdentity {
    /// How a subject is read as an identity of `ty`; `None` for a type a subject is
    /// no value of.
    pub fn of(ty: &ValueType) -> Option<Self> {
        match ty {
            ValueType::Text { max } => Some(Self::Text { max: max.max }),
            ValueType::Scalar(scalar) => match scalar {
                SceType::Uint8 => Some(u64::from(u8::MAX)),
                SceType::Uint16 => Some(u64::from(u16::MAX)),
                SceType::Uint32 => Some(u64::from(u32::MAX)),
                SceType::Uint64 => Some(u64::MAX),
                SceType::Int8
                | SceType::Int16
                | SceType::Int32
                | SceType::Int64
                | SceType::Float32
                | SceType::Float64
                | SceType::Bool
                | SceType::String
                | SceType::Bytes
                | SceType::Enum(_) => None,
            }
            .map(|most| Self::Unsigned { most }),
            ValueType::Bytes { .. }
            | ValueType::Regexp { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::Inductive { .. }
            | ValueType::JsonObject(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::WrittenType;

    /// Red if a subject is read as a value of another kind, or past the bound of its
    /// type.
    #[test]
    fn a_subject_is_a_text_or_an_unsigned_integer() {
        let of = |text: &str| {
            let ty = WrittenType::read(text).expect("a type");
            SubjectIdentity::of(&ty.bounded().expect("every bound stated"))
        };
        assert_eq!(of("string[64]"), Some(SubjectIdentity::Text { max: 64 }));
        assert_eq!(of("uint8"), Some(SubjectIdentity::Unsigned { most: 255 }));
        assert_eq!(
            of("uint64"),
            Some(SubjectIdentity::Unsigned { most: u64::MAX })
        );
        for other in ["int64", "bool", "bytes[16]", "regexp[16]", "enum:Kind"] {
            assert_eq!(of(other), None, "{other}");
        }
    }
}
