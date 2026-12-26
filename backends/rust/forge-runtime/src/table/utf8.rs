// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The text of a frame's bytes (docs/adr/0128, amendment of 2026-12-26 on a
//! text's check): the one place the runtime judges the bytes a frame holds to be
//! a `str`, which [`super::FrameText`] then lends, by the verdict of
//! [`core::str::from_utf8`]. The tests below are of the interpreter's, which
//! `scripts/gates/forge-rust.sh` runs under Miri as `table::`.
//!
//! A text of a frame is most often a key or a name, ASCII and a few words long.
//! `core`'s check reads by words only from an aligned place, and two of them at
//! a time, so it reads such a text byte by byte. The check here asks first
//! whether the bytes are ASCII, a word at a time from the first byte, whatever
//! its alignment, and the last word over the end of the one before it; and it
//! hands `core` only the bytes that are not. A text past ASCII is judged by
//! `core` whole, so the characters of UTF-8 are read in no second place.

use crate::codec::CodecError;

/// The bytes a word holds.
const WORD: usize = size_of::<usize>();

/// `bytes` as the text they are, or [`CodecError::InvalidUtf8`]: of every byte
/// string the verdict of [`core::str::from_utf8`], and no bytes are the empty
/// text.
#[inline]
pub fn text_of(bytes: &[u8]) -> Result<&str, CodecError> {
    if !is_utf8(bytes) {
        return Err(CodecError::InvalidUtf8);
    }
    // SAFETY: `bytes` are UTF-8, which is what this asks for. `is_utf8` answers
    // true in two cases: where `is_ascii` found every byte below 0x80, each of
    // which is the whole of one character's UTF-8, and where
    // `core::str::from_utf8` took the bytes.
    Ok(unsafe { core::str::from_utf8_unchecked(bytes) })
}

/// Whether `bytes` are UTF-8. Out of line, so that a read of a text holds one
/// call and one test, and the check itself stands once in an image.
#[inline(never)]
fn is_utf8(bytes: &[u8]) -> bool {
    is_ascii(bytes) || core_takes(bytes)
}

/// Whether `core` takes `bytes`, of which one at least is past ASCII. A body of
/// its own, so that a text of ASCII pays nothing for the place `core` writes its
/// answer to.
#[cold]
#[inline(never)]
fn core_takes(bytes: &[u8]) -> bool {
    core::str::from_utf8(bytes).is_ok()
}

/// Whether every byte of `bytes` is below 0x80.
#[inline]
fn is_ascii(bytes: &[u8]) -> bool {
    let Some(last) = bytes.last_chunk::<WORD>() else {
        return is_ascii_within_a_word(bytes);
    };
    let mut rest = bytes;
    while let Some((word, after)) = rest.split_first_chunk::<WORD>() {
        if past_ascii(word) {
            return false;
        }
        rest = after;
    }
    // What `rest` still holds is fewer bytes than a word, so the last word of
    // `bytes` covers them.
    !past_ascii(last)
}

/// [`is_ascii`] of fewer bytes than a word: four of them or more by the first
/// four and the last four, which between them are all, and fewer by the byte.
#[inline]
fn is_ascii_within_a_word(bytes: &[u8]) -> bool {
    if let (Some(first), Some(last)) = (bytes.first_chunk::<4>(), bytes.last_chunk::<4>()) {
        let both = u32::from_ne_bytes(*first) | u32::from_ne_bytes(*last);
        return both & u32::from_ne_bytes([0x80; 4]) == 0;
    }
    bytes.iter().all(u8::is_ascii)
}

/// Whether a byte of `word` has its top bit set.
#[inline]
fn past_ascii(word: &[u8; WORD]) -> bool {
    usize::from_ne_bytes(*word) & usize::from_ne_bytes([0x80; WORD]) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The longest text the tests below read: five words of eight bytes, or,
    /// under Miri, which runs a hundred times slower, two and what is left of a
    /// third, which every path of the check is reached by.
    const LONGEST: usize = if cfg!(miri) { 20 } else { 40 };

    /// Bytes that start at a multiple of eight, room for a text of [`LONGEST`]
    /// and a character of four bytes at each of the eight places after it.
    #[repr(align(8))]
    struct Aligned([u8; LONGEST + 4 + 8]);

    /// Hold the check to `core`'s of `bytes`, read from a place of each
    /// alignment: the same verdict and the same text, and ASCII found where
    /// `core` finds it, which the verdict alone would not show, a text taken for
    /// one past ASCII being judged by `core`. The answers are held before a
    /// `str` is made by them, which would be none a failure could print where
    /// one of them is wrong.
    fn judged_as_core_judges(bytes: &[u8]) {
        for start in 0..8 {
            let mut held = Aligned([0xFF; LONGEST + 4 + 8]);
            held.0[start..start + bytes.len()].copy_from_slice(bytes);
            let read = &held.0[start..start + bytes.len()];
            let core_says = core::str::from_utf8(bytes);
            assert_eq!(is_ascii(read), bytes.is_ascii(), "{bytes:02x?} at {start}");
            assert_eq!(is_utf8(read), core_says.is_ok(), "{bytes:02x?} at {start}");
            assert_eq!(
                text_of(read),
                core_says.map_err(|_| CodecError::InvalidUtf8),
                "{bytes:02x?} at {start}"
            );
        }
    }

    /// Ask `of` for each length up to [`LONGEST`] of a text of ASCII: the byte
    /// 0x7F, then the bytes from 0 up.
    fn of_each_ascii(mut of: impl FnMut(&[u8])) {
        let mut text = [0u8; LONGEST];
        for (at, byte) in text.iter_mut().enumerate() {
            *byte = ((0x7F + at) % 0x80) as u8;
        }
        for length in 0..=LONGEST {
            of(&text[..length]);
        }
    }

    /// Turns red where a word, the last word or a short text's bytes are read
    /// against another mask, or an empty text is refused.
    #[test]
    fn a_text_of_ascii_is_taken_at_every_length_and_alignment() {
        assert_eq!(text_of(&[]), Ok(""));
        of_each_ascii(|text| {
            assert!(text.is_ascii(), "the text is of ASCII");
            judged_as_core_judges(text);
        });
    }

    /// Turns red where any byte of a text is read by no word: the last word left
    /// out, a text shorter than a word judged by its first four bytes, or the
    /// walk of the words stopped one early.
    #[test]
    fn a_byte_past_ascii_is_found_at_every_place() {
        of_each_ascii(|text| {
            for place in 0..text.len() {
                for past in [0x80, 0xC0, 0xFF] {
                    let mut held = [0u8; LONGEST];
                    held[..text.len()].copy_from_slice(text);
                    held[place] = past;
                    let read = &held[..text.len()];
                    judged_as_core_judges(read);
                    assert_eq!(text_of(read), Err(CodecError::InvalidUtf8));
                }
            }
        });
    }

    /// Characters of two, three and four bytes at every place of a text, so
    /// across the edge of every word, whole and cut short; cut at the end of the
    /// text and before a byte of ASCII.
    ///
    /// Turns red where a text past ASCII is refused, or taken, without `core`.
    #[test]
    fn a_character_of_several_bytes_is_judged_by_core() {
        for character in ["\u{E9}", "\u{D55C}", "\u{1F600}"] {
            let whole = character.as_bytes();
            for cut in 1..=whole.len() {
                of_each_ascii(|text| {
                    for place in 0..=text.len() {
                        let mut held = [0u8; LONGEST + 4];
                        held[..place].copy_from_slice(&text[..place]);
                        held[place..place + cut].copy_from_slice(&whole[..cut]);
                        held[place + cut..text.len() + cut].copy_from_slice(&text[place..]);
                        let read = &held[..text.len() + cut];
                        judged_as_core_judges(read);
                        assert_eq!(text_of(read).is_ok(), cut == whole.len());
                    }
                });
            }
        }
    }
}
