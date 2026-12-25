// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON number as the exact decimal value it says (docs/adr/0163, "Amendment (2026-12-25)", A2):
//! read from its spelling and written by its own digits, all of them, never through a double.
//!
//! Two spellings of one value are one text: `1`, `1.0`, `1e0` and `10e-1` are `1`, and a zero of
//! any sign and any exponent is `0`. The digits are placed as a float's are ([`Digits::place`]).

use crate::number::Digits;
use crate::Sink;

/// The greatest exponent a number is read with, as its canonical text writes one: `n` in
/// `d[.ddd]e+n` or `d[.ddd]e-n`, before the choice of notation. RFC 8259 (section 9) lets a
/// reader set the range it takes.
const MOST_EXPONENT: i64 = 999_999_999;

/// Where the count of a written exponent stops. It is past [`MOST_EXPONENT`] by more than the
/// digits of any text could bring it back, since no text has 2^61 bytes.
const EXPONENT_COUNTED: i64 = 1 << 62;

/// A number as RFC 8259 (section 6) spells one, in its parts, each a run of decimal digits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spelled<'t> {
    negative: bool,
    /// The digits before the point: `0`, or a run that starts with no zero.
    whole: &'t str,
    /// The digits past the point, none where the spelling has no point.
    fraction: &'t str,
    exponent_negative: bool,
    /// The digits of the exponent, none where the spelling has no exponent.
    exponent: &'t str,
}

/// The value of a number read.
pub(crate) enum Exact<'t> {
    /// Zero, which has no sign.
    Zero,
    /// A value that is not zero, by its digits.
    Nonzero { negative: bool, digits: Digits<'t> },
}

/// The number is past the exponents a number is read with, either way.
#[derive(Debug)]
pub(crate) struct PastTheExponents;

impl<'t> Spelled<'t> {
    /// The number `text` spells from the byte `at`, a `-` or a digit, and where it ends; or
    /// `None` where no number of the grammar stands there. What follows the number is its
    /// reader's to judge, so `01` is the number `0` and a text that goes on.
    pub(crate) fn read(text: &'t str, at: usize) -> Option<(Self, usize)> {
        let bytes = text.as_bytes();
        let run = |from: usize| {
            let digits = bytes[from..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit());
            from + digits.count()
        };
        let negative = bytes.get(at) == Some(&b'-');
        let from = at + usize::from(negative);
        let mut end = match bytes.get(from) {
            Some(b'0') => from + 1,
            Some(b'1'..=b'9') => run(from),
            _ => return None,
        };
        let whole = &text[from..end];
        let mut fraction = "";
        if bytes.get(end) == Some(&b'.') {
            let from = end + 1;
            end = run(from);
            fraction = &text[from..end];
            if fraction.is_empty() {
                return None;
            }
        }
        let mut exponent = "";
        let mut exponent_negative = false;
        if let Some(b'e' | b'E') = bytes.get(end) {
            let sign = bytes.get(end + 1);
            exponent_negative = sign == Some(&b'-');
            let from = end + 1 + usize::from(matches!(sign, Some(b'-' | b'+')));
            end = run(from);
            exponent = &text[from..end];
            if exponent.is_empty() {
                return None;
            }
        }
        let spelled = Spelled {
            negative,
            whole,
            fraction,
            exponent_negative,
            exponent,
        };
        Some((spelled, end))
    }

    /// The value the spelling says, its digits with no zero before the first and none after the
    /// last.
    pub(crate) fn value(&self) -> Result<Exact<'t>, PastTheExponents> {
        let whole = self.whole.trim_start_matches('0');
        // Where the point stands, counted from the first digit that is no zero: `12.5` at 2,
        // `0.5` at 0 and `0.005` at -2.
        let (head, tail, point) = if whole.is_empty() {
            let digits = self.fraction.trim_start_matches('0');
            if digits.is_empty() {
                return Ok(Exact::Zero);
            }
            (digits, "", -((self.fraction.len() - digits.len()) as i64))
        } else {
            (whole, self.fraction, whole.len() as i64)
        };
        let tail = tail.trim_end_matches('0');
        let head = if tail.is_empty() {
            head.trim_end_matches('0')
        } else {
            head
        };
        // The limit is judged on the value: the exponent a canonical text would write is one
        // less than the point's, whatever exponent and zeros the spelling has.
        let point = point + self.exponent_value();
        if !(-MOST_EXPONENT..=MOST_EXPONENT).contains(&(point - 1)) {
            return Err(PastTheExponents);
        }
        let point = i32::try_from(point).map_err(|_| PastTheExponents)?;
        Ok(Exact::Nonzero {
            negative: self.negative,
            digits: Digits { head, tail, point },
        })
    }

    /// The written exponent, counted no further than [`EXPONENT_COUNTED`], so an exponent of any
    /// length is read and none wraps.
    fn exponent_value(&self) -> i64 {
        let counted = self.exponent.bytes().fold(0i64, |value, digit| {
            value
                .saturating_mul(10)
                .saturating_add(i64::from(digit - b'0'))
                .min(EXPONENT_COUNTED)
        });
        if self.exponent_negative {
            -counted
        } else {
            counted
        }
    }
}

impl Exact<'_> {
    /// Write the value by its digits, all of them: `9007199254740993` is `9007199254740993`, which
    /// no double holds, and `1E400` is `1e+400`, past every double.
    pub(crate) fn write<S: Sink + ?Sized>(&self, sink: &mut S) -> Result<(), S::Error> {
        match self {
            Exact::Zero => sink.put("0"),
            Exact::Nonzero { negative, digits } => {
                if *negative {
                    sink.put("-")?;
                }
                digits.place(sink)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Exact, Spelled};
    use crate::SliceSink;

    /// The canonical text of the number `spelling` is, or `None` where it is past the exponents.
    fn written(spelling: &str, room: &mut [u8]) -> Option<usize> {
        let (spelled, end) = Spelled::read(spelling, 0).expect("a number");
        assert_eq!(end, spelling.len(), "{spelling}");
        let value: Exact<'_> = spelled.value().ok()?;
        let mut sink = SliceSink::new(room);
        value.write(&mut sink).expect("the room holds it");
        Some(sink.len())
    }

    /// The rows of the record's table of numbers, and the digits on both sides of a point.
    #[test]
    fn a_number_is_written_by_the_digits_of_its_value() {
        for (spelling, expected) in [
            ("1", "1"),
            ("1.0", "1"),
            ("1e0", "1"),
            ("10e-1", "1"),
            ("-0", "0"),
            ("0.0", "0"),
            ("-0e5", "0"),
            ("0e99999999999999999999999", "0"),
            ("1E400", "1e+400"),
            ("10e399", "1e+400"),
            ("9007199254740993", "9007199254740993"),
            ("1e20", "100000000000000000000"),
            ("1e21", "1e+21"),
            ("0.000001", "0.000001"),
            ("0.0000001", "1e-7"),
            ("-12.50", "-12.5"),
            ("1200.340e1", "12003.4"),
            ("1200.340e2", "120034"),
            ("1200.340e-4", "0.120034"),
            ("120.034e30", "1.20034e+32"),
            ("120.034e-30", "1.20034e-28"),
            ("123456789012345678901.5", "123456789012345678901.5"),
            ("1234567890123456789012.5", "1.2345678901234567890125e+21"),
            ("1e1234567", "1e+1234567"),
            ("1e-1000", "1e-1000"),
        ] {
            let mut room = [0; 64];
            let len = written(spelling, &mut room).expect(spelling);
            assert_eq!(&room[..len], expected.as_bytes(), "{spelling}");
        }
    }

    /// The limit of the exponent is on the value and not on the spelling, and no exponent wraps.
    #[test]
    fn the_limit_of_the_exponent_is_on_the_value() {
        for (spelling, expected) in [
            ("1e999999999", Some("1e+999999999")),
            ("0.1e1000000000", Some("1e+999999999")),
            ("10e999999999", None),
            ("1e1000000000", None),
            ("1e-999999999", Some("1e-999999999")),
            ("10e-1000000000", Some("1e-999999999")),
            ("0.1e-999999999", None),
            ("1e18446744073709551617", None),
            ("1e-18446744073709551617", None),
            ("1e9223372036854775808", None),
            ("1e000000000000000000000000000001", Some("10")),
        ] {
            let mut room = [0; 64];
            let len = written(spelling, &mut room);
            assert_eq!(
                len.map(|len| &room[..len]),
                expected.map(str::as_bytes),
                "{spelling}"
            );
        }
    }

    /// Only a number of RFC 8259's grammar is read, and what stands after one is not.
    #[test]
    fn a_number_is_read_by_the_grammar_of_json() {
        for text in ["-", "+1", ".5", "1.", "1.e5", "1e", "1e+", "1E-", "-.5", ""] {
            assert!(Spelled::read(text, 0).is_none(), "{text:?} was read");
        }
        for (text, end) in [("01", 1), ("-01", 2), ("1.5.2", 3), ("1e5e", 3), ("7]", 1)] {
            assert_eq!(
                Spelled::read(text, 0).map(|(_, end)| end),
                Some(end),
                "{text:?}"
            );
        }
    }
}
