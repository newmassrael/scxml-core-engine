// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a build compiles a message to for one language (docs/adr/0158, D5): nothing to parse, no
//! option to look up and no language to choose at run time.
//!
//! A plan is a constant of a generated unit, its lists borrowed, and a value a build makes, its
//! lists owned.

use std::borrow::Cow;

use fixed_decimal::SignDisplay;

use crate::digits::Digits;
use crate::plural::PluralCategory;

/// A message: what its choice reads, and its variants. A message with no choice reads nothing and
/// has one variant of no key.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub selectors: Cow<'static, [Placed]>,
    /// The variants in the order the specification's pattern selection prefers them, so the first
    /// whose every key chooses is the one it chooses.
    pub variants: Cow<'static, [Variant]>,
}

/// One variant: a key to each selector, and its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub keys: Cow<'static, [Key]>,
    pub pattern: Cow<'static, [Part]>,
}

/// What a variant asks of one selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Every value.
    Any,
    /// The numbers of a plural category.
    Category(PluralCategory),
    /// The number these decimal digits are.
    Number(Cow<'static, str>),
    /// The text these characters are, in Normalization Form C, the name of a variant of an enum
    /// among them.
    Text(Cow<'static, str>),
}

/// A part of a text.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(Cow<'static, str>),
    Placed(Placed),
}

/// A value a message places or selects by, and how it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub operand: Operand,
    /// The operand as the message writes it where it is placed: `$name`, or a literal between bars.
    pub written: Cow<'static, str>,
    pub writes: Writes,
    /// The particle written after it, in Korean alone.
    pub particle: Option<Pair>,
}

/// What a placeholder writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// The argument at this place of the message.
    Argument(usize),
    /// The characters the message writes itself.
    Literal(Cow<'static, str>),
}

/// The function that writes a value, its options resolved (docs/adr/0158, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    Text,
    Number(NumberOptions),
    Date(Length),
    Time(Length, Precision),
    DateTime(Length, Precision),
}

/// How a number is written, and what a choice reads of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberOptions {
    pub digits: Digits,
    /// The digits before the point it is written with at least.
    pub least_integer: i16,
    pub sign: SignDisplay,
    pub grouping: Grouping,
    pub select: Select,
}

impl NumberOptions {
    /// A number of `digits`, and every other option as the specification gives it where a message
    /// writes none.
    pub const fn of(digits: Digits) -> Self {
        Self {
            digits,
            least_integer: 1,
            sign: SignDisplay::Auto,
            grouping: Grouping::Auto,
            select: Select::Plural,
        }
    }
}

/// Where a number is parted in groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    /// Where the language parts one.
    Auto,
    Always,
    Never,
    /// Where the first group has two digits at least.
    Min2,
}

/// What a choice reads of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    /// The number, and its category among the cardinals of the language.
    Plural,
    /// The number, and its category among the ordinals of the language.
    Ordinal,
    /// The number alone.
    Exact,
}

/// CLDR's length of a date's or a time's pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Long,
    Medium,
    Short,
}

/// The last unit of a time that is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    Minute,
    Second,
}

/// A particle of Korean by the two forms it has: one after a final consonant and one after none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
    Topic,
    Subject,
    Object,
    With,
    Toward,
}
