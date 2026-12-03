// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The normal forms of a text, by the pinned Unicode data (docs/adr/0149, D5).
//!
//! A normal form is written into a [`core::fmt::Write`] sink the caller holds, so this module
//! allocates no text: a machine writes it into a place whose bound the build computed from the
//! bound of the text and the growth of the form ([`NFC_GROWTH`]). The normaliser is ICU4X's
//! composing normaliser over the compiled data of the version [`UNICODE_VERSION`] names, the data
//! `icu_properties` reads for the classes of a regular expression.
//!
//! A `string` is well-formed UTF-8 on every lane (docs/adr/0149, D8), and a `&str` is, so no
//! operation here tests well-formedness.
//!
//! [`UNICODE_VERSION`]: crate::UNICODE_VERSION

use core::fmt::{Result, Write};

use icu_normalizer::ComposingNormalizerBorrowed;

/// The most NFC multiplies the length of a text in UTF-8 bytes: a code point of four bytes whose
/// canonical decomposition is three code points of four bytes (U+1D160), which no composition
/// joins again. The Stability Policy keeps this bound for every later version of Unicode
/// (UAX #15, section 9). The bound of `nfc(t)` is this times the bound of `t`.
pub const NFC_GROWTH: usize = 3;

/// Writes the NFC of `text` (UAX #15) into `into`: canonical decomposition, the combining marks
/// put in canonical order, then canonical composition. Total: it fails only where `into` refuses
/// a write, and then `into` holds a prefix of the normal form.
pub fn nfc<W: Write + ?Sized>(text: &str, into: &mut W) -> Result {
    ComposingNormalizerBorrowed::new_nfc().normalize_to(text, into)
}

/// Whether `text` is in NFC: whether [`nfc`] writes it unchanged.
pub fn is_nfc(text: &str) -> bool {
    ComposingNormalizerBorrowed::new_nfc().is_normalized(text)
}
