// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How many digits a number is written with: the digit size options of the specification's number
//! functions (UTS #35 Part 9), resolved.

use fixed_decimal::{Decimal, RoundingIncrement, SignedRoundingMode, UnsignedRoundingMode};

/// How many digits a number is written with, and how it is rounded to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digits {
    pub least_fraction: i16,
    pub most_fraction: i16,
    /// The least and the most significant digits, where an option counts them.
    pub significant: Option<(i16, i16)>,
    pub priority: Priority,
    /// The increment of the last place, and how many places above it that place stands.
    pub increment: (RoundingIncrement, i16),
    pub mode: SignedRoundingMode,
    pub strips_zeros_of_an_integer: bool,
}

/// Which count decides where fraction and significant digits are both counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// The significant digits where they are counted.
    Auto,
    More,
    Less,
}

/// The significant digits a number has where the two counts are compared and neither option counts
/// them: one at least, and as many as a number has.
const ANY_SIGNIFICANT: (i16, i16) = (1, 99);

impl Digits {
    /// From `least` to `most` digits after the point, and every other option as the specification
    /// gives it where a message writes none.
    pub const fn of_fraction(least: i16, most: i16) -> Self {
        Self {
            least_fraction: least,
            most_fraction: most,
            significant: None,
            priority: Priority::Auto,
            increment: (RoundingIncrement::MultiplesOf1, 0),
            mode: SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
            strips_zeros_of_an_integer: false,
        }
    }

    /// `value` as a message writes it.
    pub fn written(&self, value: &Decimal) -> Decimal {
        let by_fraction = (-self.most_fraction, -self.least_fraction);
        let counted = |(least, most): (i16, i16)| {
            let first = value.absolute.nonzero_magnitude_start();
            (first - most + 1, first - least + 1)
        };
        let (place, shown) = match (self.priority, self.significant) {
            (Priority::Auto, None) => by_fraction,
            (Priority::Auto, Some(significant)) => counted(significant),
            (priority, significant) => {
                let by_significant = counted(significant.unwrap_or(ANY_SIGNIFICANT));
                let finer = by_significant.0 <= by_fraction.0;
                if finer == (priority == Priority::More) {
                    by_significant
                } else {
                    by_fraction
                }
            }
        };
        let (increment, above) = self.increment;
        let mut written = value.clone();
        written.round_with_mode_and_increment(place + above, self.mode, increment);
        written.absolute.trim_end();
        written.absolute.pad_end(shown.min(0));
        if self.strips_zeros_of_an_integer {
            written.absolute.trim_end_if_integer();
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_written_with_the_digits_its_options_say() {
        let scale_2 = || Digits::of_fraction(2, 2);
        let significant = |least, most, priority| Digits {
            significant: Some((least, most)),
            priority,
            ..scale_2()
        };
        for (value, digits, text) in [
            ("1.50", scale_2(), "1.50"),
            ("1.00", scale_2(), "1.00"),
            ("1.00", Digits::of_fraction(0, 2), "1"),
            ("1.25", Digits::of_fraction(0, 1), "1.3"),
            ("999999.99", Digits::of_fraction(0, 0), "1000000"),
            ("1.00", Digits::of_fraction(4, 4), "1.0000"),
            ("1234.56", significant(1, 2, Priority::Auto), "1200"),
            ("1.00", significant(3, 99, Priority::Auto), "1.00"),
            ("0.00", significant(1, 99, Priority::Auto), "0"),
            ("1234.56", significant(1, 2, Priority::More), "1234.56"),
            ("1234.56", significant(1, 2, Priority::Less), "1200"),
            (
                "1.00",
                Digits {
                    strips_zeros_of_an_integer: true,
                    ..scale_2()
                },
                "1",
            ),
            (
                "1.13",
                Digits {
                    increment: (RoundingIncrement::MultiplesOf5, 1),
                    ..scale_2()
                },
                "1.00",
            ),
            (
                "-1.50",
                Digits {
                    mode: SignedRoundingMode::Ceil,
                    ..Digits::of_fraction(0, 0)
                },
                "-1",
            ),
        ] {
            let value = Decimal::try_from_str(value).expect("a number");
            assert_eq!(digits.written(&value).to_string(), text, "{value}");
        }
    }
}
