// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The canonical text of a decimal and its strict reader (docs/adr/0162, D9).
//!
//! The canonical text of a value of `decimal(p, s)` is a minus sign for a
//! negative value, the integer part in ASCII digits with no leading zero (a
//! lone `0` for a value below one), and, where `s > 0`, a point and exactly
//! `s` digits. Zero has no sign. It is the coefficient written at its scale,
//! the one member of its cohort the type holds, so the text and the CBOR form
//! name one representation. The reader takes that spelling and no other.

use core::fmt;

/// Why a text is no value of a decimal type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRefused {
    /// The text is not the canonical spelling of a number at the type's scale:
    /// a sign other than one minus, a leading zero, a negative zero, another
    /// count of fraction digits, a point with no digit on either side, an
    /// exponent, a space, or a character that is no ASCII digit.
    NotCanonical,
    /// The canonical spelling of a number with more integer digits than the
    /// type holds.
    OutOfRange,
}

impl fmt::Display for TextRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TextRefused::NotCanonical => {
                "is not the canonical text of a decimal of the type's scale"
            }
            TextRefused::OutOfRange => "is past the largest value of the decimal's type",
        })
    }
}

/// The most bytes a canonical text takes: a sign, `0`, a point and 38
/// fraction digits.
pub(crate) const LONGEST: usize = 41;

/// The canonical text of the coefficient `coefficient` at the scale `scale`,
/// written into the end of `buffer`.
pub(crate) fn canonical(buffer: &mut [u8; LONGEST], coefficient: i128, scale: u8) -> &str {
    let mut magnitude = coefficient.unsigned_abs();
    let mut at = buffer.len();
    let mut written: u8 = 0;
    loop {
        if written == scale && scale > 0 {
            at -= 1;
            buffer[at] = b'.';
        }
        at -= 1;
        buffer[at] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        written += 1;
        if magnitude == 0 && written > scale {
            break;
        }
    }
    if coefficient < 0 {
        at -= 1;
        buffer[at] = b'-';
    }
    core::str::from_utf8(&buffer[at..]).expect("a canonical text is ASCII")
}

/// Write the canonical text of the coefficient `coefficient` at the scale
/// `scale`, for a writer that holds its type as numbers; what
/// [`coefficient_of`] reads.
pub fn write_coefficient<W: fmt::Write + ?Sized>(
    w: &mut W,
    coefficient: i128,
    scale: u8,
) -> fmt::Result {
    let mut buffer = [0u8; LONGEST];
    w.write_str(canonical(&mut buffer, coefficient, scale))
}

/// The coefficient `text` spells at the scale `scale`, where it is the
/// canonical text of a value of `decimal(precision, scale)`, a type of the
/// language: a precision from 1 to 38 and a scale from 0 to the precision.
pub fn coefficient_of(text: &str, precision: u8, scale: u8) -> Result<i128, TextRefused> {
    let bytes = text.as_bytes();
    let (negative, body) = match bytes.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, bytes),
    };
    let (integer, fraction) = match body.iter().position(|&byte| byte == b'.') {
        Some(point) => (&body[..point], Some(&body[point + 1..])),
        None => (body, None),
    };
    let digits_only = |part: &[u8]| part.iter().all(u8::is_ascii_digit);
    if integer.is_empty() || !digits_only(integer) || (integer.len() > 1 && integer[0] == b'0') {
        return Err(TextRefused::NotCanonical);
    }
    let fraction = match (scale, fraction) {
        (0, None) => &[][..],
        (written, Some(digits)) if written > 0 => {
            if digits.len() != usize::from(written) || !digits_only(digits) {
                return Err(TextRefused::NotCanonical);
            }
            digits
        }
        _ => return Err(TextRefused::NotCanonical),
    };
    let integer_digits = if integer == b"0" { 0 } else { integer.len() };
    if integer_digits > usize::from(precision - scale) {
        return Err(TextRefused::OutOfRange);
    }
    let magnitude = integer
        .iter()
        .chain(fraction)
        .fold(0i128, |held, digit| held * 10 + i128::from(digit - b'0'));
    if negative && magnitude == 0 {
        return Err(TextRefused::NotCanonical);
    }
    Ok(if negative { -magnitude } else { magnitude })
}
