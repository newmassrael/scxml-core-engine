// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The messages of a catalog as a person reads them (docs/adr/0158, D4, D5 and D7).
//!
//! A build reads a catalog, checks it and compiles each message to a [`Plan`]: its texts, its
//! placeholders with the function that writes each, and its variants in the order a choice prefers
//! them. [`Formatter`] writes the text of a plan for the values of a message's arguments, in the
//! numbers, dates and particles of one language, by ICU4X's compiled data at the versions
//! `unicode/pin.toml` names.
//!
//! What a build decides a catalog by and a host writes it by is one code: how many digits a number
//! is written with ([`Digits`]) and the plural category it then has ([`plural`]). Both are here without
//! the feature `format`, and so are the plan and what a language's tag says ([`language`]), so a build
//! links no data of a language's numbers and dates.
//!
//! The unit a build writes of a message set is a [`Message`] in the [`Languages`] its deployment
//! supports, and a host shows each message by the one [`Presentation`] it makes of a person's
//! preferences and zone. Such a person's order of a list of texts is a [`Collator`]'s (D7).

mod digits;
pub mod language;
mod plan;
pub mod plural;

#[cfg(feature = "format")]
mod collator;
#[cfg(feature = "format")]
mod dates;
#[cfg(feature = "format")]
mod format;
#[cfg(feature = "format")]
mod message;
#[cfg(feature = "format")]
mod particle;

pub use digits::{Digits, Priority};
pub use fixed_decimal::{RoundingIncrement, SignDisplay, SignedRoundingMode, UnsignedRoundingMode};
pub use language::Languages;
pub use plan::{
    Grouping, Key, Length, NumberOptions, Operand, Pair, Part, Placed, Plan, Precision, Select,
    Variant, Writes,
};

#[cfg(feature = "format")]
pub use collator::Collator;
#[cfg(feature = "format")]
pub use format::{BadOperand, CivilDate, CivilDateTime, Formatter, Value};
#[cfg(feature = "format")]
pub use message::{Message, Presentation};
#[cfg(feature = "format")]
pub use sce_rust_regexp::{is_unicode_version, UNICODE_VERSION};

/// The CLDR version of the data a message is checked and written by: the version `unicode/pin.toml`
/// names, which the `icu_*` crates of this one are required at exactly (docs/adr/0158, D6). A unit
/// of a message set declares it and [`UNICODE_VERSION`] as its build had them, and asserts when it is
/// compiled that they are these, so a plan checked under one pin is never written under another.
pub const CLDR_VERSION: &str = "48.2.0";

/// Whether `version` is [`CLDR_VERSION`], for the assertion of a unit.
#[cfg(feature = "format")]
pub const fn is_cldr_version(version: &str) -> bool {
    sce_rust_regexp::is_version(version, CLDR_VERSION)
}
