// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plural categories a number has in a language (docs/adr/0158, D3): CLDR's rules at the pinned
//! version (UTS #35 Part 3, "Language Plural Rules"), asked of the numbers a selector reads as a
//! message writes them.
//!
//! The compiled rules answer the category of one number and hold no samples, so a category is found
//! by asking them of numbers. Every rule compares the integer part, or the number where its fraction
//! is zero, modulo a divisor of 1000000, and the digits after the point, modulo 100 at most, with
//! small ranges: the numbers here hold each class of both, and a test holds them to a scan of every
//! integer below two million and to every category the data has a rule for.

use fixed_decimal::{Decimal, RoundingIncrement, Sign, SignedRoundingMode, UnsignedDecimal};
use icu_locale_core::LanguageIdentifier;
use icu_plurals::{PluralCategory, PluralOperands, PluralRuleType, PluralRules};

use crate::forge::value_type::DecimalType;

/// The names of the plural categories, in the order of the specification.
pub(super) const CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// The numbers a selector reads.
pub(super) enum Numbers {
    /// Integers, written with no digit after the point.
    Integers,
    /// Numbers written with any count of digits after the point.
    Any,
    /// The values of a decimal type, each written with the digits its options say.
    Decimals(DecimalType, Digits),
}

/// How many digits a number is written with, and how it is rounded to them: the digit size options
/// of the specification's number functions, each option a message leaves out at its default.
pub(super) struct Digits {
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
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Priority {
    /// The significant digits where they are counted.
    Auto,
    More,
    Less,
}

/// The significant digits a number has where the two counts are compared and neither option counts
/// them: one at least, and as many as a number has.
const ANY_SIGNIFICANT: (i16, i16) = (1, 99);

impl Digits {
    /// `value` as a message writes it.
    fn written(&self, value: &Decimal) -> Decimal {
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

/// The categories the numbers `numbers` have in `language`, in the order of the specification: its
/// ordinals', or its cardinals'. A language the pinned CLDR has no rule for has the root's one.
pub(super) fn reached(language: &str, ordinal: bool, numbers: &Numbers) -> Vec<&'static str> {
    let rules = rules(language, ordinal);
    let mut found = Found(Vec::new());
    match numbers {
        Numbers::Integers => integers().for_each(|n| found.note(&rules, n)),
        Numbers::Any => {
            integers().for_each(|n| found.note(&rules, n));
            for whole in wholes_of_fractions() {
                for (scale, parts) in [(1, 10), (2, 100), (3, 100)] {
                    for part in 0..parts {
                        let number = decimal(u128::from(whole) * 10u128.pow(scale) + part, scale);
                        found.note(&rules, &number);
                    }
                }
            }
        }
        Numbers::Decimals(ty, digits) => {
            let signs: &[Sign] = match digits.mode {
                SignedRoundingMode::Unsigned(_) => &[Sign::None],
                _ => &[Sign::None, Sign::Negative],
            };
            for value in values(*ty) {
                for sign in signs {
                    let value = Decimal::new(*sign, value.absolute.clone());
                    found.note(&rules, &digits.written(&value));
                }
            }
        }
    }
    CATEGORIES
        .into_iter()
        .filter(|name| found.0.contains(name))
        .collect()
}

/// The categories met so far.
struct Found(Vec<&'static str>);

impl Found {
    fn note(&mut self, rules: &PluralRules, number: impl Into<PluralOperands>) {
        let name = name(rules.category_for(number));
        if !self.0.contains(&name) {
            self.0.push(name);
        }
    }
}

fn rules(language: &str, ordinal: bool) -> PluralRules {
    let kind = if ordinal {
        PluralRuleType::Ordinal
    } else {
        PluralRuleType::Cardinal
    };
    let of = |identifier: &LanguageIdentifier| PluralRules::try_new(identifier.into(), kind.into());
    LanguageIdentifier::try_from_str(language)
        .ok()
        .and_then(|identifier| of(&identifier).ok())
        .or_else(|| of(&LanguageIdentifier::UNKNOWN).ok())
        .expect("the compiled data holds the root's rules")
}

fn name(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

fn decimal(coefficient: u128, scale: u32) -> Decimal {
    let places = i16::try_from(scale).expect("a count of digits after the point");
    let absolute = UnsignedDecimal::from(coefficient).multiplied_pow10(-places);
    Decimal::new(Sign::None, absolute)
}

/// An integer of each class the rules tell apart.
fn integers() -> impl Iterator<Item = u64> {
    (0..=1_000)
        .chain((1..=100).map(|thousands| thousands * 1_000))
        .chain((1..=10).map(|hundreds| hundreds * 100_000))
        .chain([1_000_001, 1_100_000, 2_000_000])
}

/// An integer part of each class the rules tell apart beside a fraction that is not zero.
fn wholes_of_fractions() -> impl Iterator<Item = u64> {
    (0..=22)
        .chain(100..=114)
        .chain([1_000, 1_000_000, 2_000_000])
}

/// A value of `ty` of each class the rules tell apart, and each that rounds to one: the integers it
/// holds, its largest value, and beside some integers a fraction that ends at each place in each pair
/// of digits.
fn values(ty: DecimalType) -> impl Iterator<Item = Decimal> {
    let scale = u32::from(ty.scale());
    let one = 10u128.pow(scale);
    let largest = ty.largest_coefficient();
    let fractions = (1..=scale).flat_map(move |place| {
        let pairs = if place == 1 { 10 } else { 100 };
        (1..pairs)
            .filter(|pair| pair % 10 != 0)
            .map(move |pair| pair * 10u128.pow(scale - place))
    });
    integers()
        .map(move |whole| u128::from(whole).checked_mul(one))
        .chain(wholes_of_fractions().flat_map(move |whole| {
            let whole = u128::from(whole).checked_mul(one);
            fractions
                .clone()
                .map(move |part| whole.and_then(|whole| whole.checked_add(part)))
        }))
        .flatten()
        .filter(move |coefficient| *coefficient <= largest)
        .chain([largest])
        .map(move |coefficient| decimal(coefficient, scale))
}

#[cfg(test)]
mod tests {
    use fixed_decimal::UnsignedRoundingMode;

    use super::*;

    /// A language of each set of cardinal and of ordinal rules that reads more than the last digits.
    const LANGUAGES: [&str; 32] = [
        "en", "ko", "pl", "ru", "uk", "cs", "sl", "lt", "lv", "ar", "cy", "kw", "br", "ga", "gv",
        "fr", "es", "it", "pt", "pt-PT", "he", "mk", "is", "da", "fil", "az", "ka", "gu", "bn",
        "hu", "sq", "be",
    ];

    impl Digits {
        /// The digits of a decimal of scale `scale` written with no option.
        fn of_scale(scale: u8) -> Self {
            Self {
                least_fraction: scale.into(),
                most_fraction: scale.into(),
                significant: None,
                priority: Priority::Auto,
                increment: (RoundingIncrement::MultiplesOf1, 0),
                mode: SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand),
                strips_zeros_of_an_integer: false,
            }
        }
    }

    fn decimal_type(precision: u8, scale: u8) -> DecimalType {
        DecimalType::new(precision, scale).expect("a decimal type")
    }

    #[test]
    fn the_categories_of_a_language_are_cldrs() {
        for (language, ordinal, integers, any) in [
            ("en", false, vec!["one", "other"], vec!["one", "other"]),
            (
                "en",
                true,
                vec!["one", "two", "few", "other"],
                vec!["one", "two", "few", "other"],
            ),
            ("ko", false, vec!["other"], vec!["other"]),
            (
                "pl",
                false,
                vec!["one", "few", "many"],
                vec!["one", "few", "many", "other"],
            ),
            (
                "cs",
                false,
                vec!["one", "few", "other"],
                vec!["one", "few", "many", "other"],
            ),
            ("ar", false, CATEGORIES.to_vec(), CATEGORIES.to_vec()),
            (
                "fr",
                false,
                vec!["one", "many", "other"],
                vec!["one", "many", "other"],
            ),
            ("qaa", false, vec!["other"], vec!["other"]),
        ] {
            assert_eq!(
                reached(language, ordinal, &Numbers::Integers),
                integers,
                "{language} {ordinal}"
            );
            assert_eq!(
                reached(language, ordinal, &Numbers::Any),
                any,
                "{language} {ordinal}"
            );
        }
    }

    /// No category a rule of the data gives is missed, and none an integer below two million has.
    #[test]
    fn the_numbers_asked_of_hold_each_class_the_rules_tell_apart() {
        for language in LANGUAGES {
            for ordinal in [false, true] {
                let rules = rules(language, ordinal);
                let declared: Vec<_> = rules.categories().map(name).collect();
                assert_eq!(
                    reached(language, ordinal, &Numbers::Any),
                    declared,
                    "{language} {ordinal}"
                );
                let mut scanned = Found(Vec::new());
                (0..2_000_001u64).for_each(|n| scanned.note(&rules, n));
                let held = reached(language, ordinal, &Numbers::Integers);
                assert!(
                    held.len() == scanned.0.len() && held.iter().all(|c| scanned.0.contains(c)),
                    "{language} {ordinal}: {held:?} {:?}",
                    scanned.0
                );
            }
        }
    }

    #[test]
    fn a_number_is_written_with_the_digits_its_options_say() {
        let scale_2 = || Digits::of_scale(2);
        let least_most = |least_fraction, most_fraction| Digits {
            least_fraction,
            most_fraction,
            ..scale_2()
        };
        let significant = |least, most, priority| Digits {
            significant: Some((least, most)),
            priority,
            ..scale_2()
        };
        for (value, digits, text) in [
            ("1.50", scale_2(), "1.50"),
            ("1.00", scale_2(), "1.00"),
            ("1.00", least_most(0, 2), "1"),
            ("1.25", least_most(0, 1), "1.3"),
            ("999999.99", least_most(0, 0), "1000000"),
            ("1.00", least_most(4, 4), "1.0000"),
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
                    ..least_most(0, 0)
                },
                "-1",
            ),
        ] {
            let value = Decimal::try_from_str(value).expect("a number");
            assert_eq!(digits.written(&value).to_string(), text, "{value}");
        }
    }

    #[test]
    fn a_decimals_categories_are_those_of_the_digits_it_is_written_with() {
        let cents = decimal_type(10, 2);
        let whole = || Digits {
            least_fraction: 0,
            most_fraction: 0,
            ..Digits::of_scale(2)
        };
        for (language, ty, digits, held) in [
            ("en", cents, Digits::of_scale(2), vec!["other"]),
            ("en", cents, whole(), vec!["one", "other"]),
            ("cs", cents, Digits::of_scale(2), vec!["many"]),
            (
                "cs",
                cents,
                Digits {
                    least_fraction: 0,
                    ..Digits::of_scale(2)
                },
                vec!["one", "few", "many", "other"],
            ),
            ("fr", cents, whole(), vec!["one", "many", "other"]),
            // No value of it is as large as a million.
            ("fr", decimal_type(5, 2), whole(), vec!["one", "other"]),
            // ... and one of this is rounded to it.
            (
                "fr",
                decimal_type(8, 2),
                whole(),
                vec!["one", "many", "other"],
            ),
            (
                "en",
                decimal_type(38, 38),
                Digits::of_scale(38),
                vec!["other"],
            ),
        ] {
            assert_eq!(
                reached(language, false, &Numbers::Decimals(ty, digits)),
                held,
                "{language} {ty:?}"
            );
        }
    }
}
