// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The messages of a catalog as a person reads them (docs/adr/0158, D4 and D5).
//!
//! A build reads a catalog, checks it and compiles each message to a [`Plan`]: its texts, its
//! placeholders with the function that writes each, and its variants in the order a choice prefers
//! them. [`Formatter`] writes the text of a plan for the values of a message's arguments, in the
//! numbers, dates and particles of one language, by ICU4X's compiled data at the versions
//! `unicode/pin.toml` names.
//!
//! What a build decides a catalog by and a host writes it by is one code: how many digits a number
//! is written with ([`Digits`]) and the plural category it then has ([`plural`]). Both are here without
//! the feature `format`, and so is the plan, so a build links no data of a language's numbers and
//! dates.

mod digits;
mod plan;
pub mod plural;

#[cfg(feature = "format")]
mod dates;
#[cfg(feature = "format")]
mod format;
#[cfg(feature = "format")]
mod particle;

pub use digits::{Digits, Priority};
pub use fixed_decimal::{RoundingIncrement, SignDisplay, SignedRoundingMode, UnsignedRoundingMode};
pub use plan::{
    Grouping, Key, Length, NumberOptions, Operand, Pair, Part, Placed, Plan, Precision, Select,
    Variant, Writes,
};

#[cfg(feature = "format")]
pub use format::{BadOperand, CivilDate, CivilDateTime, Formatter, Value};
