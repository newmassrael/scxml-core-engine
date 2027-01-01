// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An exchange taken in part (docs/adr/0248, the amendment of 2026-12-28 to decision D5;
//! SCE_MESH.md section 22.3): a client that can go on without some of what it carried says so
//! ([`PARTIAL_HEADER`]), and the `200` it is answered names the envelopes its server did not take
//! in ([`UNTAKEN_HEADER`]), which the client carries again after the wait it asks. Of a client that
//! does not say so an exchange is taken whole or answered `503`.

#[cfg(any(feature = "https", test))]
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::time::Duration;

/// The request header by which an exchange that carries envelopes says it may be taken in part.
/// Its one value is `1`.
pub const PARTIAL_HEADER: &str = "Sce-Mesh-Partial";
/// The value of [`PARTIAL_HEADER`].
pub(crate) const PARTIAL: &str = "1";
/// The header of a `200` to such an exchange that names what was not taken in: the places of the
/// envelopes in the request's body, the first of them 0, as ranges in ascending order joined by
/// commas, and after `;after=` the milliseconds to wait before they are carried again
/// (`0-2,5;after=1000`). Absent where all was taken in.
pub const UNTAKEN_HEADER: &str = "Sce-Mesh-Untaken";
/// The most envelopes an exchange that may be taken in part carries, and so the most
/// [`UNTAKEN_HEADER`] names; the most a client keeps waiting to be carried again; and how far past
/// the oldest of those it numbers what it carries.
pub(crate) const PARTIAL_MOST: usize = 1024;

/// What a `200` says was not taken in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Untaken {
    /// The places of the envelopes in the request's body, ascending.
    pub(super) places: Vec<usize>,
    /// How long the client waits before it carries them again.
    pub(super) after: Duration,
}

impl Untaken {
    /// The value of [`UNTAKEN_HEADER`] that says it; `None` where nothing was left out.
    #[cfg(any(feature = "https", test))]
    pub(super) fn field(&self) -> Option<String> {
        let mut text = String::new();
        let mut places = self.places.iter().copied().peekable();
        while let Some(first) = places.next() {
            let mut last = first;
            while let Some(next) = places.next_if(|next| *next == last + 1) {
                last = next;
            }
            if !text.is_empty() {
                text.push(',');
            }
            text.push_str(&first.to_string());
            if last != first {
                text.push('-');
                text.push_str(&last.to_string());
            }
        }
        (!text.is_empty()).then(|| alloc::format!("{text};after={}", self.after.as_millis()))
    }

    /// What the field `text` of an answer to a request that carried `carried` envelopes says;
    /// `None` for a text of another form, or one that names a place the request did not have.
    pub(super) fn read(text: &str, carried: usize) -> Option<Untaken> {
        let (ranges, after) = text.trim().split_once(";after=")?;
        let mut places: Vec<usize> = Vec::new();
        for range in ranges.split(',') {
            let (first, last) = match range.split_once('-') {
                None => {
                    let place = decimal(range)?;
                    (place, place)
                }
                Some((first, last)) => (decimal(first)?, decimal(last)?),
            };
            let (first, last) = (usize::try_from(first).ok()?, usize::try_from(last).ok()?);
            if first > last || last >= carried || places.last().is_some_and(|held| *held >= first) {
                return None;
            }
            places.extend(first..=last);
        }
        Some(Untaken {
            places,
            after: Duration::from_millis(decimal(after)?),
        })
    }
}

/// The number `text` spells in decimal digits and nothing else.
fn decimal(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a server writes is what a client reads, a run of places as one range. Red if either
    /// counts from another place, or a range leaves out its end.
    #[test]
    fn the_places_left_out_are_written_as_ranges_and_read_back() {
        for (places, text) in [
            (alloc::vec![0], "0;after=1000"),
            (alloc::vec![0, 1, 2, 5], "0-2,5;after=1000"),
            (alloc::vec![1, 3, 4], "1,3-4;after=1000"),
        ] {
            let untaken = Untaken {
                places,
                after: Duration::from_secs(1),
            };
            assert_eq!(untaken.field().as_deref(), Some(text));
            assert_eq!(Untaken::read(text, 6), Some(untaken));
        }
        let whole = Untaken {
            places: Vec::new(),
            after: Duration::ZERO,
        };
        assert_eq!(whole.field(), None, "nothing was left out");
    }

    /// Red if the reader takes a place the request did not have, one named twice, or a text of
    /// another form: the client would carry again what it does not hold, or let go of what was not
    /// taken in.
    #[test]
    fn a_field_that_names_what_was_not_carried_is_not_read() {
        for text in [
            "",
            "0",
            ";after=1",
            "0;after=",
            "0;after=-1",
            "+0;after=1",
            "0;AFTER=1",
            "2;after=1",
            "0-2;after=1",
            "1-0;after=1",
            "1,0;after=1",
            "0,0;after=1",
            "0-1,1;after=1",
            "0,;after=1",
            "0, 1;after=1",
            "0-;after=1",
            "0;after=18446744073709551616",
        ] {
            assert_eq!(Untaken::read(text, 2), None, "{text}");
        }
    }
}
