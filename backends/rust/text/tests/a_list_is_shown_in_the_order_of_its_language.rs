// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A list of texts is shown in the order of the reader's language, which is not that of their bytes
//! and not one for every language (docs/adr/0158, D7). That the root's order is CLDR's is held for
//! every line of its conformance test, on native and wasm32, by `sce-rust-scenarios`
//! (`src/collation.rs`).

#![cfg(feature = "format")]

use std::cmp::Ordering;

use sce_rust_text::{Collator, Languages, Presentation};

/// `texts` in the order `collator` shows them.
fn shown<'t>(collator: &Collator, texts: &[&'t str]) -> Vec<&'t str> {
    let mut texts = texts.to_vec();
    texts.sort_by(|left, right| collator.compare(left, right));
    texts
}

#[test]
fn a_list_is_shown_in_the_order_of_its_language() {
    let names = ["Åsa", "Zoe", "Örjan", "anna", "Bo", "Ärla"];
    for (language, order) in [
        // After z come three letters of their own in Swedish, and in German none does.
        ("sv", ["anna", "Bo", "Zoe", "Åsa", "Ärla", "Örjan"]),
        ("de", ["anna", "Ärla", "Åsa", "Bo", "Örjan", "Zoe"]),
        // A language is in the order of the one it inherits from, and one with no tailoring in
        // the root's.
        ("sv-FI", ["anna", "Bo", "Zoe", "Åsa", "Ärla", "Örjan"]),
        ("und", ["anna", "Ärla", "Åsa", "Bo", "Örjan", "Zoe"]),
    ] {
        let collator = Collator::new(language).expect("a language");
        assert_eq!(shown(&collator, &names), order, "{language}");
    }
}

#[test]
fn texts_that_differ_may_stand_at_one_place() {
    let collator = Collator::new("fr").expect("a language");
    assert_eq!(
        collator.compare("caf\u{e9}", "cafe\u{301}"),
        Ordering::Equal
    );
    assert_eq!(collator.compare("cafe", "caf\u{e9}"), Ordering::Less);
    assert_eq!(collator.compare("caf\u{e9}", "Cafe"), Ordering::Greater);
}

#[test]
fn punctuation_tells_texts_apart_first_or_last() {
    let titles = ["coop", "coat", "co-op", "cop"];
    let first = Collator::new("en").expect("a language");
    assert_eq!(shown(&first, &titles), ["co-op", "coat", "coop", "cop"]);
    let last = Collator::with_punctuation_last("en").expect("a language");
    assert_eq!(shown(&last, &titles), ["coat", "co-op", "coop", "cop"]);
    assert_ne!(last.compare("co-op", "coop"), Ordering::Equal);
}

#[test]
fn a_text_that_is_no_language_has_no_order() {
    for written in ["", "no language", "en-u-co-phonebk"] {
        assert!(Collator::new(written).is_none(), "{written:?}");
        assert!(
            Collator::with_punctuation_last(written).is_none(),
            "{written:?}"
        );
    }
}

/// The order of a screen's lists is of the language its messages are in.
#[test]
fn a_presentation_orders_a_list_in_the_language_of_its_messages() {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Language {
        En,
        Sv,
    }
    impl Languages for Language {
        const SUPPORTED: &'static [Self] = &[Self::En, Self::Sv];
        const DEFAULT: Self = Self::En;
        fn tag(self) -> &'static str {
            match self {
                Self::En => "en",
                Self::Sv => "sv",
            }
        }
    }
    let names = ["Örjan", "Zoe"];
    for (preferred, order) in [("sv-SE", ["Zoe", "Örjan"]), ("en", ["Örjan", "Zoe"])] {
        let screen = Presentation::<Language, _>::preferred([preferred], |_| Some(0));
        assert_eq!(shown(&screen.collator(), &names), order, "{preferred}");
    }
}
