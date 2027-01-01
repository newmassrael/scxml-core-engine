// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which languages the compiled data holds (docs/adr/0158, D8): those a catalog is written in, as
//! `language::is_held` answers without the data of a language's dates. A language with no data is
//! written by the root, whose months are `M01` to `M12`, so one that has names of its own for them is
//! one the data holds.

#![cfg(feature = "format")]

use std::collections::BTreeSet;

use icu_datetime::provider::names::DatetimeNamesMonthGregorianV1;
use icu_datetime::provider::semantic_skeletons::marker_attrs;
use icu_datetime::provider::Baked;
use icu_locale::LanguageIdentifier;
use icu_properties::props::Script;
use icu_properties::PropertyNamesShort;
use icu_provider::{DataIdentifierBorrowed, DataProvider, DataRequest};
use sce_rust_text::language::{canonical, chain, is_held, on_chain, ROOT};
use sce_rust_text::plural;

const CARDINALS: &str = include_str!("../../../../unicode/cldr/plurals.xml");

/// The languages whose months the data names and whose plural rules it leaves out, each of which
/// CLDR has more than one category for: a count would be written in the wrong form.
const UNCOUNTED: &str = "bal-Latn ff-Adlm";

/// Whether the data has names of the months for `language` itself, and not for one it inherits from.
fn names_its_months(language: &str) -> bool {
    let locale = LanguageIdentifier::try_from_str(language)
        .expect("a language identifier")
        .into();
    let asked = DataRequest {
        id: DataIdentifierBorrowed::for_marker_attributes_and_locale(marker_attrs::WIDE, &locale),
        metadata: Default::default(),
    };
    let provider: &dyn DataProvider<DatetimeNamesMonthGregorianV1> = &Baked;
    let answered = provider.load(asked).expect("the root answers at last");
    // The data states the locale it fell back to, and none where it did not.
    answered.metadata.locale.is_none()
}

/// Each language CLDR has cardinal rules for, and whether the compiled data leaves them out.
fn cardinals() -> Vec<(String, bool)> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document =
        roxmltree::Document::parse_with_options(CARDINALS, options).expect("CLDR's rules are XML");
    let mut languages = Vec::new();
    for set in document
        .descendants()
        .filter(|node| node.has_tag_name("pluralRules"))
    {
        let rules = set
            .children()
            .filter(|node| node.has_tag_name("pluralRule"))
            .count();
        let locales = set.attribute("locales").expect("a set names its languages");
        for written in locales.split_whitespace().filter(|name| *name != "root") {
            let language = canonical(&written.replace('_', "-")).expect("a language identifier");
            let identifier = LanguageIdentifier::try_from_str(&language).expect("canonical");
            let compiled = plural::rules(&identifier, false).categories().count();
            languages.push((language, rules > 1 && compiled == 1));
        }
    }
    languages
}

/// The codes of two and of three letters, any of which may be a language's.
fn codes() -> Vec<String> {
    let letters = || (b'a'..=b'z').map(char::from);
    let two = letters().flat_map(|first| letters().map(move |last| format!("{first}{last}")));
    let two: Vec<String> = two.collect();
    let three = two
        .iter()
        .flat_map(|two| letters().map(move |last| format!("{two}{last}")));
    let three: Vec<String> = three.collect();
    two.into_iter().chain(three).collect()
}

#[test]
fn a_language_is_held_where_the_compiled_data_names_its_months() {
    assert!(names_its_months("ja") && names_its_months(ROOT));
    assert!(!names_its_months("gsw") && !names_its_months("zh-Hans"));

    let codes = codes();
    assert_eq!(codes.len(), 26 * 26 + 26 * 26 * 26);
    let cardinals = cardinals();
    let uncounted: BTreeSet<&str> = cardinals
        .iter()
        .filter(|(_, left_out)| *left_out)
        .map(|(language, _)| language.as_str())
        .collect();

    // Each language by its code alone, and each the data or CLDR's rules know in every script.
    let mut asked: Vec<String> = codes;
    let known: BTreeSet<String> = asked
        .iter()
        .filter(|code| names_its_months(code))
        .cloned()
        .chain(cardinals.iter().map(|(language, _)| on_chain(language)))
        .collect();
    let names = PropertyNamesShort::<Script>::new();
    let scripts: Vec<&str> = (0..=300)
        .filter_map(|value| names.get(Script::from_icu4c_value(value)))
        .chain(["Hans", "Hant", "Jpan", "Kore"])
        .collect();
    assert!(scripts.len() > 150, "{}", scripts.len());
    for language in known.iter().filter(|language| !language.contains('-')) {
        asked.extend(scripts.iter().map(|script| format!("{language}-{script}")));
    }

    let mut held: BTreeSet<String> = BTreeSet::new();
    let mut without_rules: BTreeSet<String> = BTreeSet::new();
    for tag in &asked {
        // The root is no language, and an alias is another language's name, which a catalog is
        // refused for.
        if tag == ROOT || canonical(tag).as_ref() != Some(tag) || on_chain(tag) != *tag {
            continue;
        }
        let chain = chain(tag);
        let inherited = chain[1..]
            .iter()
            .any(|name| name != ROOT && names_its_months(name));
        let code = tag.split('-').next().expect("a tag begins with a language");
        if inherited {
            continue;
        }
        if !names_its_months(tag) {
            assert!(!is_held(tag), "{tag} has no data and is held");
        } else if uncounted.contains(code) {
            assert!(!is_held(tag), "{tag} has no plural rules and is held");
            without_rules.insert(tag.clone());
        } else {
            held.insert(tag.clone());
        }
    }
    let of = |held: &BTreeSet<String>| held.iter().cloned().collect::<Vec<_>>().join(" ");
    let missed: Vec<&String> = held.iter().filter(|tag| !is_held(tag)).collect();
    assert!(
        missed.is_empty(),
        "the data holds {}, and `is_held` answers no for {missed:?}",
        of(&held)
    );
    assert_eq!(of(&without_rules), UNCOUNTED);

    for (tag, answer) in [
        (ROOT, true),
        ("en-GB", true),
        ("zh-TW", true),
        ("sr-Latn-ME", true),
        ("gsw", false),
        ("mg", false),
        ("tlh", false),
    ] {
        assert_eq!(is_held(tag), answer, "{tag}");
    }
}
