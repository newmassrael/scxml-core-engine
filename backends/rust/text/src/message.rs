// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a host shows its messages by (docs/adr/0158, D5): one language, chosen once for every message
//! set of the application, and one zone.

use crate::collator::Collator;
use crate::format::{BadOperand, Formatter, Value};
use crate::language::{lookup, Languages};
use crate::plan::Plan;

/// A message a person reads: a value of a message set, in each language `L` the application supports.
/// A build writes it beside the message set's type, from the catalogs of the set.
pub trait Message<L> {
    /// The text of this message in `language`, of its catalog or of the nearest it inherits it from.
    fn plan(&self, language: L) -> &'static Plan;

    /// The arguments its plans read, each at the place a plan names it by.
    fn arguments(&self) -> Vec<Value<'_>>;
}

/// The messages of an application as one person reads them: in one language, the times in one zone.
///
/// The choice is made once. A message set is one type over the languages of the application, so each
/// answers in the language chosen here, and no screen holds two.
#[derive(Debug, Clone)]
pub struct Presentation<L, Z> {
    language: L,
    formatter: Formatter<Z>,
}

impl<L: Languages, Z: Fn(i64) -> Option<i32>> Presentation<L, Z> {
    /// In the language [`lookup`] answers for the languages a person prefers, the first most.
    /// `utc_offset_at` is of [`Formatter::new`]: it is asked an instant in seconds, not in the
    /// milliseconds a record holds it in.
    pub fn preferred(
        preferred: impl IntoIterator<Item = impl AsRef<str>>,
        utc_offset_at: Z,
    ) -> Self {
        Self::new(lookup(preferred), utc_offset_at)
    }

    /// In `language`, which a person chose of the supported ones.
    ///
    /// # Panics
    ///
    /// Where its tag is no language identifier, which no build writes.
    pub fn new(language: L, utc_offset_at: Z) -> Self {
        let tag = language.tag();
        Self {
            language,
            formatter: Formatter::new(tag, utc_offset_at)
                .unwrap_or_else(|| panic!("the tag {tag:?} is a language identifier")),
        }
    }

    /// The language every message is written in.
    pub fn language(&self) -> L {
        self.language
    }

    /// The order a list of texts is shown in to who reads the messages: that of their language.
    ///
    /// # Panics
    ///
    /// As [`Presentation::new`].
    pub fn collator(&self) -> Collator {
        let tag = self.language.tag();
        Collator::new(tag).unwrap_or_else(|| panic!("the tag {tag:?} is a language identifier"))
    }

    /// The text of `message`.
    ///
    /// # Errors
    ///
    /// A [`BadOperand`] where a value has no text, which holds the message's text all the same.
    pub fn text(&self, message: &impl Message<L>) -> Result<String, BadOperand> {
        self.formatter
            .format(message.plan(self.language), &message.arguments())
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;
    use crate::plan::{Operand, Part, Placed, Variant, Writes};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Language {
        En,
        Ko,
    }

    impl Languages for Language {
        const SUPPORTED: &'static [Self] = &[Self::En, Self::Ko];
        const DEFAULT: Self = Self::En;
        fn tag(self) -> &'static str {
            match self {
                Self::En => "en",
                Self::Ko => "ko",
            }
        }
    }

    /// A message of one argument as a build writes it: each plan a constant of the unit.
    struct Paid(String);

    const NAME: Part = Part::Placed(Placed {
        operand: Operand::Argument(0),
        written: Cow::Borrowed("$name"),
        writes: Writes::Text,
        particle: None,
    });

    impl Message<Language> for Paid {
        fn plan(&self, language: Language) -> &'static Plan {
            match language {
                Language::En => {
                    static PLAN: Plan = Plan {
                        selectors: Cow::Borrowed(&[]),
                        variants: Cow::Borrowed(&[Variant {
                            keys: Cow::Borrowed(&[]),
                            pattern: Cow::Borrowed(&[Part::Text(Cow::Borrowed("Paid ")), NAME]),
                        }]),
                    };
                    &PLAN
                }
                Language::Ko => {
                    static PLAN: Plan = Plan {
                        selectors: Cow::Borrowed(&[]),
                        variants: Cow::Borrowed(&[Variant {
                            keys: Cow::Borrowed(&[]),
                            pattern: Cow::Borrowed(&[NAME]),
                        }]),
                    };
                    &PLAN
                }
            }
        }

        fn arguments(&self) -> Vec<Value<'_>> {
            vec![Value::Text(&self.0)]
        }
    }

    #[test]
    fn a_message_is_shown_in_the_language_of_the_presentation() {
        let paid = Paid("Ana".into());
        let utc = |_| Some(0);
        let chosen = Presentation::<Language, _>::preferred(["ko-KR", "en"], utc);
        assert_eq!(chosen.language(), Language::Ko);
        assert_eq!(chosen.text(&paid).unwrap(), "\u{2068}Ana\u{2069}");
        let other = Presentation::new(Language::En, utc);
        assert_eq!(other.text(&paid).unwrap(), "Paid \u{2068}Ana\u{2069}");
    }
}
