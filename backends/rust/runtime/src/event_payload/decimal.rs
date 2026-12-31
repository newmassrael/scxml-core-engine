// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A field that holds a decimal, `decimal(P, S)` (docs/adr/0162, D9): a JSON
//! string of its canonical text, and no other text.
//!
//! No JSON number is taken. The reader of a 64-bit integer takes one up to
//! `2^53 - 1`, which every reader that takes numbers through a binary64 holds
//! exactly; a fraction has no such range, since `0.1` is no binary64.

use sce_portable_bytes::decimal::{Decimal, TextRefused};

use super::{PayloadFields, PayloadRefusal, PayloadValue, RefusalCode};
use crate::json::Value;

impl PayloadFields {
    /// A decimal field ([`PayloadValue::decimal`]).
    pub fn decimal<T: Decimal>(&self, name: &str) -> Result<T, PayloadRefusal> {
        self.field(name)?.decimal()
    }
}

impl PayloadValue<'_> {
    /// The decimal whose canonical text this value is.
    ///
    /// `"2.5"` for a type of two fraction digits is refused, as `"007"` is for
    /// an integer: a value read and written again is the same bytes. A number
    /// past the type's digits is refused rather than rounded.
    pub fn decimal<T: Decimal>(&self) -> Result<T, PayloadRefusal> {
        let digits = || {
            format!(
                "a decimal of {} digits, {} of them after the point",
                T::PRECISION,
                T::SCALE
            )
        };
        match self.value {
            Value::Text(text) => text.parse().map_err(|refused| match refused {
                TextRefused::NotCanonical => self.refuse(
                    RefusalCode::BadNumber,
                    &format!("is not the canonical text of {} ({text})", digits()),
                ),
                TextRefused::OutOfRange => self.refuse(
                    RefusalCode::OutOfRange,
                    &format!("is past the largest value of {} ({text})", digits()),
                ),
            }),
            Value::Number(text) => Err(self.refuse(
                RefusalCode::WrongKind,
                &format!(
                    "is a JSON number, and {} is written as a text of its digits ({text})",
                    digits()
                ),
            )),
            _ => Err(self.wrong_kind("is not a decimal written as a text of its digits")),
        }
    }
}
