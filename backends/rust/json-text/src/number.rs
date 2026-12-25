// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A float's one spelling in JSON text (`ARCHITECTURE.md`, "JSON Number Text"; docs/adr/0163,
//! D9).
//!
//! The digits are the shortest that read back as the same value in the value's own format, of
//! that many the nearest (Steele and White, "How to print floating-point numbers accurately",
//! PLDI 1990). They come from `core`'s shortest formatting (`{:e}` with no precision), which
//! computes them for the format of its argument: Grisu with Dragon4 where Grisu cannot decide
//! (Loitsch, PLDI 2010), the interval below a power of two taken as the narrower one it is. That
//! conversion is an assumption the tests hold: every case of the shared tables, and a sample of
//! the binary32 patterns with every power of two (docs/adr/0163, D14). The placement is
//! ECMAScript's Number::toString, from the count `k` of the digits and the exponent `n` of the
//! point, and is one for a float and for an exact decimal ([`Digits::place`]).

use core::fmt::{LowerExp, Write as _};
use core::num::FpCategory;

use crate::Sink;

/// Write `value` as ECMAScript's Number::toString writes a binary64, radix 10: the fewest digits
/// that read back as the same double, in decimal notation when `-6 < n <= 21` and as
/// `d[.ddd]e[+-]p` otherwise, no fraction on a whole value, and `0` for either zero. A value that
/// is not finite is `NaN`, `Infinity` or `-Infinity`, as `String(x)` writes it; a JSON writer,
/// which has no spelling for those, tests [`f64::is_finite`] before it calls this.
pub fn write_f64<S: Sink + ?Sized>(sink: &mut S, value: f64) -> Result<(), S::Error> {
    let negative = value < 0.0;
    write_float(
        sink,
        value.classify(),
        negative,
        if negative { -value } else { value },
    )
}

/// Write `value` as [`write_f64`] places a number, from the fewest digits that read back as the
/// same binary32, not a binary64's: `0.1` is `0.1` and `f32::MAX` is `3.4028235e+38`. Either zero
/// is `0`, and a value that is not finite is `NaN`, `Infinity` or `-Infinity`.
pub fn write_f32<S: Sink + ?Sized>(sink: &mut S, value: f32) -> Result<(), S::Error> {
    let negative = value < 0.0;
    write_float(
        sink,
        value.classify(),
        negative,
        if negative { -value } else { value },
    )
}

/// Write a float of the class `category`, its sign and its `magnitude`, in the format of
/// `magnitude`'s type.
fn write_float<S: Sink + ?Sized, F: LowerExp>(
    sink: &mut S,
    category: FpCategory,
    negative: bool,
    magnitude: F,
) -> Result<(), S::Error> {
    match category {
        FpCategory::Nan => sink.put("NaN"),
        FpCategory::Infinite => sink.put(if negative { "-Infinity" } else { "Infinity" }),
        FpCategory::Zero => sink.put("0"),
        FpCategory::Subnormal | FpCategory::Normal => {
            if negative {
                sink.put("-")?;
            }
            Shortest::of(magnitude).digits().place(sink)
        }
    }
}

/// The most digits a shortest form has: seventeen, a binary64's; a binary32's is at most nine.
const MOST_DIGITS: usize = 17;

/// Zeros enough for every run the placement writes: a whole number's past its digits (at most
/// twenty, the point at 21 and one digit) and a small number's before its digits (at most five).
const ZEROS: &str = "00000000000000000000";

/// The text of each decimal digit, by its value.
const DIGIT: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// The shortest decimal of a finite, nonzero magnitude: the value `0.d1 d2 ... dk * 10^point`,
/// `d1` not zero and `dk` not zero.
struct Shortest {
    digits: [u8; MOST_DIGITS],
    len: usize,
    point: i32,
}

impl Shortest {
    fn of<F: LowerExp>(magnitude: F) -> Self {
        let mut form = Form::new();
        // `{:e}` of a finite float with no precision is its shortest digits in its own format,
        // `d[.ddd]e<p>`, with no trailing zero: `1e21`, `1.5e-7`, `3.4028235e38`.
        write!(form, "{magnitude:e}").expect("a float's shortest form is at most 24 bytes");
        let text = form.text();
        let split = text
            .iter()
            .position(|&byte| byte == b'e')
            .unwrap_or(text.len());
        let (mantissa, exponent) = text.split_at(split);
        let mut shortest = Shortest {
            digits: [b'0'; MOST_DIGITS],
            len: 0,
            point: 1,
        };
        for &byte in mantissa.iter().filter(|byte| byte.is_ascii_digit()) {
            if shortest.len < MOST_DIGITS {
                shortest.digits[shortest.len] = byte;
                shortest.len += 1;
            }
        }
        let (negative, power) = match exponent.get(1..) {
            Some([b'-', power @ ..]) => (true, power),
            Some(power) => (false, power),
            None => (false, &[][..]),
        };
        let power = power
            .iter()
            .fold(0i32, |value, &digit| value * 10 + i32::from(digit - b'0'));
        // The form's exponent is the first digit's; the point stands one place to its left.
        shortest.point = if negative { 1 - power } else { power + 1 };
        shortest
    }

    /// The digits and their point.
    fn digits(&self) -> Digits<'_> {
        Digits {
            // Every byte held is an ASCII digit, so the bytes are UTF-8 and the default is never
            // taken.
            head: core::str::from_utf8(&self.digits[..self.len]).unwrap_or_default(),
            tail: "",
            point: self.point,
        }
    }
}

/// The digits of a nonzero magnitude and where its point stands: the value
/// `0.d1 d2 ... dk * 10^point`, `d1` not zero and `dk` not zero. The digits are `head` and then
/// `tail`, since a text that was read holds them on both sides of its own point.
pub(crate) struct Digits<'t> {
    pub(crate) head: &'t str,
    pub(crate) tail: &'t str,
    pub(crate) point: i32,
}

impl Digits<'_> {
    /// Write the digits `from..to`, counted from the first.
    fn put<S: Sink + ?Sized>(&self, sink: &mut S, from: usize, to: usize) -> Result<(), S::Error> {
        let cut = self.head.len();
        if from < cut {
            sink.put(&self.head[from..to.min(cut)])?;
        }
        if to > cut {
            sink.put(&self.tail[from.max(cut) - cut..to - cut])?;
        }
        Ok(())
    }

    /// Write the digits placed by ECMAScript's Number::toString (ECMA-262, Number::toString, step
    /// 6 onwards), from `k`, the count of the digits, and `n`, the point.
    pub(crate) fn place<S: Sink + ?Sized>(&self, sink: &mut S) -> Result<(), S::Error> {
        let count = self.head.len() + self.tail.len();
        let n = self.point;
        // A count past every point compares as the greatest one does.
        let k = i32::try_from(count).unwrap_or(i32::MAX);
        if k <= n && n <= 21 {
            // A whole number: the digits, then zeros up to the point.
            self.put(sink, 0, count)?;
            sink.put(&ZEROS[..(n - k) as usize])
        } else if 0 < n && n <= 21 {
            // The point among the digits.
            self.put(sink, 0, n as usize)?;
            sink.put(".")?;
            self.put(sink, n as usize, count)
        } else if -6 < n && n <= 0 {
            // A small number: zeros between the point and the digits.
            sink.put("0.")?;
            sink.put(&ZEROS[..(-n) as usize])?;
            self.put(sink, 0, count)
        } else {
            // The exponent form, the first digit before the point.
            self.put(sink, 0, 1)?;
            if count > 1 {
                sink.put(".")?;
                self.put(sink, 1, count)?;
            }
            let power = n - 1;
            sink.put(if power < 0 { "e-" } else { "e+" })?;
            write_power(sink, power.unsigned_abs())
        }
    }
}

/// Write `power` in decimal.
fn write_power<S: Sink + ?Sized>(sink: &mut S, power: u32) -> Result<(), S::Error> {
    // The greatest power of ten a `u32` holds, then down to the first digit's.
    let mut unit = 1_000_000_000;
    while unit > power && unit > 1 {
        unit /= 10;
    }
    while unit > 0 {
        sink.put(DIGIT[(power / unit % 10) as usize])?;
        unit /= 10;
    }
    Ok(())
}

/// The bytes of a float's shortest form, held while its digits are read out.
struct Form {
    bytes: [u8; 32],
    len: usize,
}

impl Form {
    fn new() -> Self {
        Self {
            bytes: [0; 32],
            len: 0,
        }
    }

    fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl core::fmt::Write for Form {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.len + text.len();
        let room = self.bytes.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        room.copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}
