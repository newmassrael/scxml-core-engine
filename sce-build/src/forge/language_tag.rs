// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The language a text is in, as its tag names it (docs/adr/0158, D2): the canonical form of a
//! Unicode language identifier, and the languages its texts are inherited from, by the aliases and
//! the parent locales of the pinned CLDR (unicode/pin.toml).

use icu_locale::{LocaleCanonicalizer, LocaleFallbacker};
use icu_locale_core::{LanguageIdentifier, Locale};

/// The tag of no language, the root every chain ends at (UTS #35 Part 1, "Inheritance").
pub const ROOT: &str = "und";

/// The canonical form of the language identifier `written`, each alias replaced (UTS #35 Part 1,
/// "Canonical Unicode Locale Identifiers"): `he` of `iw`, `en-GB` of `EN-gb`. `None` for a text that
/// is no language identifier, one with an extension among them.
pub fn canonical(written: &str) -> Option<String> {
    let mut locale = Locale::from(LanguageIdentifier::try_from_str(written).ok()?);
    LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
    Some(locale.id.to_string())
}

/// The languages a text in `language`, a canonical identifier, is inherited from, nearest first: the
/// language itself, each of its parent locales, and the root. A script a language is written in when
/// its tag names none is left out, so `zh-Hans` is `zh` here and `zh-TW` reaches `zh-Hant`, not `zh`.
pub fn chain(language: &str) -> Vec<String> {
    let Ok(identifier) = LanguageIdentifier::try_from_str(language) else {
        return vec![language.to_string()];
    };
    let mut chain = Vec::new();
    // A step reads one variant. A tag of more is its own language, and its chain goes on without
    // them.
    let mut at = identifier.clone();
    if at.variants.len() > 1 {
        chain.push(at.to_string());
        at.variants.clear();
    }
    let mut step = LocaleFallbacker::new()
        .for_config(Default::default())
        .fallback_for((&at).into());
    loop {
        let reached = step.get().to_string();
        let last = reached == ROOT;
        chain.push(reached);
        if last {
            return chain;
        }
        step.step();
    }
}

/// The name of `language` on a chain: two tags of one name are of one language.
pub fn on_chain(language: &str) -> String {
    chain(language).swap_remove(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_has_one_canonical_form() {
        for (written, form) in [
            ("en-GB", Some("en-GB")),
            ("EN-gb", Some("en-GB")),
            ("iw", Some("he")),
            ("sh", Some("sr-Latn")),
            ("und", Some("und")),
            ("en-u-nu-latn", None),
            ("english language", None),
            ("", None),
        ] {
            assert_eq!(canonical(written).as_deref(), form, "{written}");
        }
    }

    #[test]
    fn a_language_inherits_along_its_parent_locales() {
        for (language, held) in [
            ("en", vec!["en", "und"]),
            ("en-GB", vec!["en-GB", "en-001", "en", "und"]),
            ("es-MX", vec!["es-MX", "es-419", "es", "und"]),
            ("pt-AO", vec!["pt-AO", "pt-PT", "pt", "und"]),
            ("zh-Hans", vec!["zh", "und"]),
            ("zh-TW", vec!["zh-TW", "zh-Hant", "und"]),
            ("sl-rozaj", vec!["sl-rozaj", "sl", "und"]),
            ("sl-nedis-rozaj", vec!["sl-nedis-rozaj", "sl", "und"]),
            ("und", vec!["und"]),
        ] {
            assert_eq!(chain(language), held, "{language}");
        }
        assert_eq!(on_chain("zh-Hans"), on_chain("zh"));
    }
}
