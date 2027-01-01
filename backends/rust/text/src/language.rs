// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The language a text is in, as its tag names it (docs/adr/0158, D2 and D5): the canonical form of a
//! Unicode language identifier, the languages its texts are inherited from, by the aliases and the
//! parent locales of the pinned CLDR (unicode/pin.toml), and the one language an application is shown
//! in.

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

/// The languages the compiled data holds the names of the months of, and the plural rules wherever
/// CLDR has more than one category for them, each as [`on_chain`] names it. One whose chain reaches
/// another of these is left out: `en-GB` is written from `en`, while `zh-Hant` inherits from the root
/// alone. A test holds the list to the data of `unicode/pin.toml`.
const HELD: &[&str] = &[
    "af", "ak", "am", "ar", "as", "ast", "az", "ba", "be", "bg", "bgc", "bho", "blo", "bn", "br",
    "brx", "bs", "bs-Cyrl", "bua", "ca", "ceb", "chr", "cs", "csw", "cv", "cy", "da", "de", "doi",
    "dsb", "ee", "el", "en", "eo", "es", "et", "eu", "fa", "fi", "fil", "fo", "fr", "fy", "ga",
    "gaa", "gd", "gl", "gu", "ha", "he", "hi", "hr", "hsb", "hu", "hy", "ia", "id", "ie", "ig",
    "ii", "is", "it", "ja", "jv", "ka", "kea", "kgp", "kk", "kk-Arab", "km", "kn", "ko", "kok",
    "kok-Latn", "ks", "ks-Deva", "ku", "kxv", "kxv-Deva", "kxv-Orya", "kxv-Telu", "ky", "lb",
    "lij", "lmo", "lo", "lt", "lv", "mai", "mi", "mk", "ml", "mn", "mni", "mr", "ms", "mt", "my",
    "nds", "ne", "nl", "no", "nqo", "nso", "oc", "om", "or", "pa", "pcm", "pl", "pms", "ps", "pt",
    "qu", "raj", "rm", "ro", "ru", "rw", "sa", "sah", "sat", "sc", "scn", "sd", "sd-Deva", "shn",
    "si", "sk", "sl", "so", "sq", "sr", "sr-Latn", "st", "su", "sv", "sw", "syr", "szl", "ta",
    "te", "tg", "th", "ti", "tk", "tn", "to", "tr", "tt", "tyv", "ug", "uk", "ur", "uz", "uz-Cyrl",
    "vec", "vi", "vmw", "wo", "xh", "xnr", "yo", "yrl", "yue", "yue-Hans", "za", "zh", "zh-Hant",
    "zu",
];

/// Whether the compiled data holds `language`, a canonical identifier, or a language it inherits
/// from. A number and a date of any other are written as the root writes them, a month as `M01`, and
/// its plurals are counted by the root's one category, which is the text of no language. The root is
/// itself, and held.
pub fn is_held(language: &str) -> bool {
    let chain = chain(language);
    chain[0] == ROOT || chain.iter().any(|name| HELD.contains(&name.as_str()))
}

/// The languages an application supports, as its deployment declares them: a build writes one type of
/// them, which every message set it holds is written in.
pub trait Languages: Copy + Eq + 'static {
    /// Each of them, in the order the deployment names them.
    const SUPPORTED: &'static [Self];
    /// The one shown where no preference reaches another.
    const DEFAULT: Self;
    /// Its canonical tag.
    fn tag(self) -> &'static str;
}

/// The language an application is shown in, for the languages a person prefers, the first most: RFC
/// 4647 section 3.4, Lookup. Each preference is taken in turn, and ends at the first supported
/// language among the preference itself, its parent locales but the root, and then the preference with
/// one subtag fewer each time. A preference that names no language, `*` among them, is passed over,
/// and with none reached it is [`Languages::DEFAULT`].
///
/// The RFC's own steps are the last ones. The parent locales before them are where CLDR knows a nearer
/// language: `zh-TW` is shown in `zh-Hant` where that is supported, and not in `zh`, whose script is
/// another.
pub fn lookup<L: Languages>(preferred: impl IntoIterator<Item = impl AsRef<str>>) -> L {
    let supported: Vec<(String, L)> = L::SUPPORTED
        .iter()
        .map(|language| (on_chain(language.tag()), *language))
        .collect();
    preferred
        .into_iter()
        .flat_map(|preference| ranges(preference.as_ref()))
        .find_map(|range| {
            let held = supported.iter().find(|(name, _)| *name == range);
            held.map(|(_, language)| *language)
        })
        .unwrap_or(L::DEFAULT)
}

/// What one preference is looked up as, in turn, each as a chain names it. An extension says how a
/// text is written and not its language, so the preference starts where its tag holds none.
fn ranges(preference: &str) -> Vec<String> {
    let shortened = std::iter::successors(Some(preference), |range| {
        range.rsplit_once('-').map(|(shorter, _)| shorter)
    });
    let mut shortened = shortened.filter_map(canonical);
    let Some(own) = shortened.next() else {
        return Vec::new();
    };
    let mut ranges = chain(&own);
    if own != ROOT {
        ranges.retain(|range| range != ROOT);
    }
    ranges.extend(shortened.map(|range| on_chain(&range)));
    ranges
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

    /// The languages of an application: `tag` of each of them, the first the default.
    macro_rules! application {
        ($name:ident: $($tag:literal),+) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            struct $name(&'static str);
            impl Languages for $name {
                const SUPPORTED: &'static [Self] = &[$($name($tag)),+];
                const DEFAULT: Self = Self::SUPPORTED[0];
                fn tag(self) -> &'static str {
                    self.0
                }
            }
        };
    }

    #[test]
    fn a_preference_is_looked_up_by_its_parents_and_then_with_fewer_subtags() {
        application!(Supported: "en", "en-AU", "pt", "pt-PT", "zh-Hans", "zh-Hant", "he", "sl-rozaj");
        for (preferred, shown) in [
            (vec![], "en"),
            (vec!["en-AU"], "en-AU"),
            (vec!["en-NZ"], "en"),
            (vec!["EN-au"], "en-AU"),
            (vec!["iw"], "he"),
            (vec!["he-IL-u-nu-latn"], "he"),
            // Angola's Portuguese inherits from Portugal's and not from Brazil's.
            (vec!["pt-AO"], "pt-PT"),
            (vec!["pt-BR"], "pt"),
            (vec!["zh-TW"], "zh-Hant"),
            (vec!["zh-SG"], "zh-Hans"),
            (vec!["sl-rozaj-1994"], "sl-rozaj"),
            // A preference nothing is supported of gives way to the next, and a later one never
            // comes before an earlier.
            (vec!["ja", "pt"], "pt"),
            (vec!["pt", "en"], "pt"),
            (vec!["*", "not a tag", "", "und", "he"], "he"),
            (vec!["ja", "ko"], "en"),
        ] {
            assert_eq!(
                lookup::<Supported>(&preferred).tag(),
                shown,
                "{preferred:?}"
            );
        }
    }

    #[test]
    fn a_script_no_catalog_is_in_is_shown_by_the_shorter_tag() {
        // The RFC's step where CLDR has none: the parent of `zh-Hant` is the root.
        application!(Simplified: "en", "zh");
        assert_eq!(lookup::<Simplified>(["zh-TW"]).tag(), "zh");
        application!(Rooted: "en", "und");
        assert_eq!(lookup::<Rooted>(["ja"]).tag(), "en");
        assert_eq!(lookup::<Rooted>(["und"]).tag(), "und");
    }
}
