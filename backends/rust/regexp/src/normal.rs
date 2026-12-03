// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The normal forms of a text, and the test of a stabilised text, by the pinned Unicode data
//! (docs/adr/0149, D5; docs/adr/0188, D1 and D2).
//!
//! A normal form is written into a [`core::fmt::Write`] sink the caller holds, so this module
//! allocates no text: a machine writes it into a place whose bound the build computed from the
//! bound of the text and the growth of the form ([`NFC_GROWTH`], [`NFKC_GROWTH`]). The normaliser is ICU4X's
//! composing normaliser over the compiled data of the version [`UNICODE_VERSION`] names, the data
//! `icu_properties` reads for the classes of a regular expression.
//!
//! A `string` is well-formed UTF-8 on every lane (docs/adr/0149, D8), and a `&str` is, so no
//! operation here tests well-formedness.
//!
//! [`UNICODE_VERSION`]: crate::UNICODE_VERSION

use core::fmt::{Result, Write};

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory, NoncharacterCodePoint};
use icu_properties::{CodePointMapData, CodePointSetData};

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

/// The most NFKC multiplies the length of a text in UTF-8 bytes at the pinned Unicode version,
/// rounded up: U+FDFA, three bytes, whose compatibility decomposition is eighteen code points of
/// 33 bytes, none of which compose. No stability policy keeps this bound for a later version,
/// which may assign a code point whose compatibility decomposition is longer, so it is a fact of
/// the pin: `nfkc_growth` in `unicode/pin.toml` names the same number, and a test computes it
/// from the data (docs/adr/0188, D1). The bound of `nfkc(t)` is this times the bound of `t`.
pub const NFKC_GROWTH: usize = 11;

/// Writes the NFKC of `text` (UAX #15) into `into`: compatibility decomposition, the combining
/// marks put in canonical order, then canonical composition. Total: it fails only where `into`
/// refuses a write, and then `into` holds a prefix of the normal form.
pub fn nfkc<W: Write + ?Sized>(text: &str, into: &mut W) -> Result {
    ComposingNormalizerBorrowed::new_nfkc().normalize_to(text, into)
}

/// Whether `text` is in NFKC: whether [`nfkc`] writes it unchanged.
pub fn is_nfkc(text: &str) -> bool {
    ComposingNormalizerBorrowed::new_nfkc().is_normalized(text)
}

/// Whether no later version of Unicode normalises `text` otherwise than the pinned one does: whether
/// none of its code points is unassigned in the pinned data (UAX #15, "Stabilized Strings").
///
/// A code point not yet assigned has no decomposition now and may gain one when it is assigned; an
/// assigned one keeps its normal forms by the Stability Policy. A noncharacter is of
/// General_Category `Cn` as an unassigned code point is, but it is designated permanently and never
/// gains a decomposition, so it does not unstabilise a text. Whether a text that is not stabilised
/// is refused is the caller's rule; this only answers (docs/adr/0188, D2).
pub fn is_stabilized(text: &str) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new();
    let noncharacter = CodePointSetData::new::<NoncharacterCodePoint>();
    text.chars()
        .all(|c| category.get(c) != GeneralCategory::Unassigned || noncharacter.contains(c))
}
