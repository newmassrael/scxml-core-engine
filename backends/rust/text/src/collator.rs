// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The order a list of texts is shown in to the readers of a language (docs/adr/0158, D7).

use std::cmp::Ordering;

use icu_collator::options::{AlternateHandling, CollatorOptions, Strength};
use icu_collator::CollatorBorrowed;
use icu_locale_core::LanguageIdentifier;

/// The order of texts for a person who reads one language: CLDR's root collation with the tailoring
/// of the language (UTS #35 Part 5), by the data of `unicode/pin.toml`. A language the compiled data
/// tailors nothing for is in the order of the root.
///
/// A host sorts by it what it is about to show, and nothing else. A collation moves with the version
/// of its data, and answers [`Ordering::Equal`] for texts that differ, the two spellings of `é` among
/// them, so no order a machine computes and none that is saved is of it: those go by the bytes of a
/// text. A list two rows of which compare equal is shown in one order where the host sorts it with a
/// stable sort from one order, or goes on by another key.
#[derive(Debug)]
pub struct Collator {
    order: CollatorBorrowed<'static>,
}

impl Collator {
    /// The order of `language`, a BCP 47 tag, with CLDR's settings for it, or `None` for a text that
    /// is no language identifier. In most languages a space and a punctuation mark come before every
    /// digit and letter.
    pub fn new(language: &str) -> Option<Self> {
        Self::with(language, CollatorOptions::default())
    }

    /// The order of `language` in which spaces and punctuation tell texts apart only where nothing
    /// else does, so that `co-op` stands beside `coop` and not before `coal` (`alternate=shifted` at
    /// the quaternary strength, UTS #35 Part 5, "Collation Settings").
    pub fn with_punctuation_last(language: &str) -> Option<Self> {
        let mut options = CollatorOptions::default();
        options.alternate_handling = Some(AlternateHandling::Shifted);
        options.strength = Some(Strength::Quaternary);
        Self::with(language, options)
    }

    fn with(language: &str, options: CollatorOptions) -> Option<Self> {
        let language = LanguageIdentifier::try_from_str(language).ok()?;
        let order = CollatorBorrowed::try_new((&language).into(), options).expect(
            "the compiled data holds the root collation, which every language falls back to",
        );
        Some(Self { order })
    }

    /// Whether `left` is shown before `right`, after it, or as the same text.
    pub fn compare(&self, left: &str, right: &str) -> Ordering {
        self.order.compare(left, right)
    }
}
