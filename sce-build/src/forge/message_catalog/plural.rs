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

use fixed_decimal::{Decimal, Sign, SignedRoundingMode, UnsignedDecimal};
use icu_locale_core::LanguageIdentifier;
use icu_plurals::{PluralOperands, PluralRules};
use sce_rust_text::plural::{self, name, CATEGORIES};
use sce_rust_text::Digits;

use crate::forge::value_type::DecimalType;

/// The names of the plural categories, in the order of the specification.
pub(super) fn names() -> [&'static str; 6] {
    CATEGORIES.map(name)
}

/// The numbers a selector reads.
pub(super) enum Numbers {
    /// Integers, written with no digit after the point.
    Integers,
    /// Numbers written with any count of digits after the point.
    Any,
    /// The values of a decimal type, each written with the digits its options say.
    Decimals(DecimalType, Digits),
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
    names()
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

/// The rules of `language`, a tag as a catalog writes it, and the root's for a text that is none.
fn rules(language: &str, ordinal: bool) -> PluralRules {
    let identifier = LanguageIdentifier::try_from_str(language);
    plural::rules(&identifier.unwrap_or(LanguageIdentifier::UNKNOWN), ordinal)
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
    use super::*;

    /// A language of each set of cardinal and of ordinal rules that reads more than the last digits.
    const LANGUAGES: [&str; 32] = [
        "en", "ko", "pl", "ru", "uk", "cs", "sl", "lt", "lv", "ar", "cy", "mt", "br", "ga", "gd",
        "fr", "es", "it", "pt", "pt-PT", "he", "mk", "is", "da", "fil", "az", "ka", "gu", "bn",
        "hu", "sq", "be",
    ];

    /// The digits of a decimal of scale `scale` written with no option.
    fn of_scale(scale: i16) -> Digits {
        Digits::of_fraction(scale, scale)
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
            ("ar", false, names().to_vec(), names().to_vec()),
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
            // A language the compiled data leaves out has the root's one category, and would be
            // held to nothing here.
            let cardinals = rules(language, false).categories().count();
            assert!(cardinals > 1 || language == "ko", "{language}");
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
    fn a_decimals_categories_are_those_of_the_digits_it_is_written_with() {
        let cents = decimal_type(10, 2);
        let whole = || of_scale(0);
        for (language, ty, digits, held) in [
            ("en", cents, of_scale(2), vec!["other"]),
            ("en", cents, whole(), vec!["one", "other"]),
            ("cs", cents, of_scale(2), vec!["many"]),
            (
                "cs",
                cents,
                Digits::of_fraction(0, 2),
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
            ("en", decimal_type(38, 38), of_scale(38), vec!["other"]),
        ] {
            assert_eq!(
                reached(language, false, &Numbers::Decimals(ty, digits)),
                held,
                "{language} {ty:?}"
            );
        }
    }
}
