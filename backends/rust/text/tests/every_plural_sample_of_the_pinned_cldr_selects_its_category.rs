// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Each sample of CLDR's cardinal and ordinal rules has the category its rule names, in every
//! language the compiled data holds (docs/adr/0158, order of work 5). The samples are those of
//! `unicode/cldr`, which the compiled data a message is written by leaves out; the languages it
//! leaves out as well are named here, and have the root's one category.

#![cfg(feature = "format")]

use std::collections::BTreeSet;

use fixed_decimal::{CompactDecimal, Decimal};
use icu_locale::{Locale, LocaleCanonicalizer};
use icu_plurals::{PluralOperands, PluralRules};
use sce_rust_text::plural;

const CARDINALS: &str = include_str!("../../../../unicode/cldr/plurals.xml");
const ORDINALS: &str = include_str!("../../../../unicode/cldr/ordinals.xml");

/// The languages CLDR has cardinal rules of more than one category for and the compiled data has
/// none.
const NO_CARDINALS: &str =
    "ff kab io ji yi guw ln mg wa tzm an asa bal bem bez ce cgg ckb dv fur gsw haw jgo jmc kaj \
    kcg kkj kl ksb lg mas mgo nah nd nnh nr ny nyn os pap rof rwk saq sdh seh sn ss ssy teo tig \
    ts ve vo vun wae xog prg lag ksh iu naq se sma smi smj smn sms shi lld sgs gv kw ars";

/// The same of the ordinal rules.
const NO_ORDINALS: &str = "bal lld kw";

/// The numbers a list of samples writes: each alone, or the first and the last of a run whose
/// numbers differ by one in the last place (UTS #35 Part 3, "Samples").
fn samples(list: &str) -> Vec<String> {
    let mut numbers = Vec::new();
    for sample in list.split(',').map(str::trim) {
        if sample.is_empty() || sample == "\u{2026}" {
            continue;
        }
        let Some((first, last)) = sample.split_once('~') else {
            numbers.push(sample.to_string());
            continue;
        };
        let places = first.split_once('.').map_or(0, |(_, after)| after.len());
        let count = |number: &str| -> u64 {
            let digits = number.replace('.', "");
            digits.parse().expect("the digits of a sample")
        };
        let one = 10u64.pow(u32::try_from(places).expect("a few digits"));
        for number in count(first)..=count(last) {
            numbers.push(match places {
                0 => number.to_string(),
                _ => format!("{}.{:0places$}", number / one, number % one),
            });
        }
    }
    numbers
}

fn operands(sample: &str) -> PluralOperands {
    if sample.contains('c') {
        let compact = CompactDecimal::try_from_str(sample).expect(sample);
        return PluralOperands::from(&compact);
    }
    PluralOperands::from(&Decimal::try_from_str(sample).expect(sample))
}

/// The language CLDR names `written`, in the canonical form a catalog writes it in.
fn language(written: &str) -> Locale {
    let mut locale = match written {
        "root" => Locale::UNKNOWN,
        _ => Locale::try_from_str(&written.replace('_', "-")).expect(written),
    };
    LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
    locale
}

/// Holds every sample of `file` to its rule in the languages the compiled data holds, and answers
/// how many languages and samples the file has, and the languages whose rules the data leaves out.
fn held(file: &str, ordinal: bool) -> (usize, usize, Vec<String>) {
    let document = roxmltree::Document::parse_with_options(
        file,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .expect("CLDR's rules are XML");
    let (mut languages, mut asked, mut left_out) = (0, 0, Vec::new());
    for set in document
        .descendants()
        .filter(|node| node.has_tag_name("pluralRules"))
    {
        let rules: Vec<(&str, &str)> = set
            .children()
            .filter(|node| node.has_tag_name("pluralRule"))
            .map(|rule| {
                let count = rule.attribute("count").expect("a rule names a category");
                (count, rule.text().expect("a rule has samples"))
            })
            .collect();
        let named: BTreeSet<&str> = rules.iter().map(|(count, _)| *count).collect();
        let locales = set.attribute("locales").expect("a set names its languages");
        for written in locales.split_whitespace() {
            languages += 1;
            let compiled: PluralRules = plural::rules(&language(written).id, ordinal);
            let categories: BTreeSet<&str> = compiled.categories().map(plural::name).collect();
            let root = categories.iter().eq(&["other"]);
            if categories != named {
                assert!(root, "{written}, ordinal {ordinal}: {categories:?}");
                left_out.push(written.to_string());
            }
            for (count, rule) in &rules {
                // The condition of the rule, and its samples of each kind.
                for list in rule.split('@').skip(1) {
                    let (_, list) = list.split_once(' ').expect("a kind and its samples");
                    for sample in samples(list) {
                        asked += 1;
                        if categories != named {
                            continue;
                        }
                        assert_eq!(
                            plural::name(compiled.category_for(operands(&sample))),
                            *count,
                            "{sample} in {written}, ordinal {ordinal}"
                        );
                    }
                }
            }
        }
    }
    (languages, asked, left_out)
}

#[test]
fn every_plural_sample_of_the_pinned_cldr_selects_its_category() {
    assert_eq!(samples("0~2, 9, \u{2026}"), ["0", "1", "2", "9"]);
    assert_eq!(samples("0.9~1.1"), ["0.9", "1.0", "1.1"]);
    assert_eq!(samples("0.08~0.10"), ["0.08", "0.09", "0.10"]);

    // The languages and the samples the files hold, so none is passed over unread.
    let (languages, asked, cardinals) = held(CARDINALS, false);
    assert_eq!((languages, asked), (227, 12_544));
    let (languages, asked, ordinals) = held(ORDINALS, true);
    assert_eq!((languages, asked), (110, 2_687));
    assert_eq!(
        (cardinals.join(" "), ordinals.join(" ")),
        (NO_CARDINALS.into(), NO_ORDINALS.into())
    );
}

/// A language counts alike in each of its scripts, those CLDR's inheritance leads to the root from
/// among them, and a region as its parent locale does.
#[test]
fn a_language_has_one_set_of_rules_in_every_script() {
    for (written, like) in [
        ("sr-Latn", "sr"),
        ("sr-Latn-ME", "sr"),
        ("az-Arab", "az"),
        ("pt-Latn-PT", "pt-PT"),
        ("pt-AO", "pt-PT"),
        ("pt-BR", "pt"),
    ] {
        for ordinal in [false, true] {
            let of = |tag: &str| -> Vec<&'static str> {
                let rules = plural::rules(&language(tag).id, ordinal);
                (0..200u32)
                    .map(|n| plural::name(rules.category_for(n)))
                    .collect()
            };
            assert_eq!(of(written), of(like), "{written}, ordinal {ordinal}");
        }
        let rules = plural::rules(&language(written).id, false);
        assert!(rules.categories().count() > 1, "{written}");
    }
}
