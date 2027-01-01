// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plural rules of a language, CLDR's at the pinned version (UTS #35 Part 3, "Language Plural
//! Rules").

use icu_locale_core::LanguageIdentifier;
use icu_plurals::{PluralRuleType, PluralRules};

pub use icu_plurals::PluralCategory;

/// The plural categories, in the order of the specification.
pub const CATEGORIES: [PluralCategory; 6] = [
    PluralCategory::Zero,
    PluralCategory::One,
    PluralCategory::Two,
    PluralCategory::Few,
    PluralCategory::Many,
    PluralCategory::Other,
];

/// The name the specification gives a category, by which a message writes it as a key.
pub const fn name(category: PluralCategory) -> &'static str {
    match category {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

/// The category `written` names, as a key of a message.
pub fn named(written: &str) -> Option<PluralCategory> {
    CATEGORIES
        .into_iter()
        .find(|category| name(*category) == written)
}

/// The rules of the ordinals of `language`, or of its cardinals. A language the compiled data has no
/// rule for has the root's one.
///
/// A language counts alike in each script it is written in: CLDR gives its rules by the language,
/// and those of European Portuguese by a region. The compiled data is read along the parent
/// locales, which lead from a script that is not the likely one to the root, and from a region such
/// a script is likely in, so Serbian in Latin letters would be read by the root's rule. So the
/// script is not asked with, and a region the root answers for is answered for by its language.
pub fn rules(language: &LanguageIdentifier, ordinal: bool) -> PluralRules {
    let kind = if ordinal {
        PluralRuleType::Ordinal
    } else {
        PluralRuleType::Cardinal
    };
    let of = |region| {
        let mut spoken = LanguageIdentifier::from(language.language);
        spoken.region = region;
        PluralRules::try_new((&spoken).into(), kind.into())
            .expect("the compiled data answers for every language, by the root's rules at last")
    };
    let here = of(language.region);
    if here.categories().eq([PluralCategory::Other]) {
        of(None)
    } else {
        here
    }
}
