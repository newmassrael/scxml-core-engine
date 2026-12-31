// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The viewers a machine keeps for those who read a view's pages
//! (docs/adr/0194, D7). A read is answered at once and holds nothing after it,
//! and the next page is asked soon after: a viewer that reads is therefore kept
//! for `read_hold_ms` past its last read, one hold for each viewer however many
//! read as it, and let go when that time has passed.
//!
//! Which viewer reads is the subject of a principal, a text, read as the type a
//! tuple's subject is ([`text_subject`], [`number_subject`]).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::atom::Atom;
use super::viewers::ViewHold;

/// A viewer's hold and when it lapses.
#[derive(Debug)]
struct ReadHold<V> {
    hold: ViewHold<V>,
    lapses_ms: u64,
}

/// The holds of the viewers of the view `V` that read its pages, each until
/// `hold_ms` after the viewer's last read, on the clock its caller reads.
#[derive(Debug)]
pub struct ReadHolds<V> {
    hold_ms: u64,
    held: BTreeMap<Atom, ReadHold<V>>,
    /// When each hold lapses, the first first: `held` by its other key.
    lapses: BTreeSet<(u64, Atom)>,
}

impl<V> ReadHolds<V> {
    /// No hold, each to come kept for `hold_ms` past its viewer's last read.
    pub fn new(hold_ms: u64) -> Self {
        Self {
            hold_ms,
            held: BTreeMap::new(),
            lapses: BTreeSet::new(),
        }
    }

    /// `viewer` reads at `now_ms`: whether it is held, its hold then lasting
    /// `hold_ms` from now. A clock that went back shortens no hold.
    pub fn read(&mut self, viewer: &Atom, now_ms: u64) -> bool {
        let Some(held) = self.held.get_mut(viewer) else {
            return false;
        };
        let lapses_ms = now_ms.saturating_add(self.hold_ms);
        if lapses_ms > held.lapses_ms {
            self.lapses.remove(&(held.lapses_ms, viewer.clone()));
            self.lapses.insert((lapses_ms, viewer.clone()));
            held.lapses_ms = lapses_ms;
        }
        true
    }

    /// Keep `hold`, of a viewer that first reads at `now_ms`. The hold its
    /// viewer had, where it had one, is handed back to be given back.
    #[must_use = "a hold keeps its viewer until it is given back"]
    pub fn keep(&mut self, hold: ViewHold<V>, now_ms: u64) -> Option<ViewHold<V>> {
        let viewer = hold.viewer().clone();
        let lapses_ms = now_ms.saturating_add(self.hold_ms);
        self.lapses.insert((lapses_ms, viewer.clone()));
        let before = self
            .held
            .insert(viewer.clone(), ReadHold { hold, lapses_ms })?;
        if before.lapses_ms != lapses_ms {
            self.lapses.remove(&(before.lapses_ms, viewer));
        }
        Some(before.hold)
    }

    /// The hold of `viewer`, where it has one.
    pub fn hold_of(&self, viewer: &Atom) -> Option<&ViewHold<V>> {
        self.held.get(viewer).map(|held| &held.hold)
    }

    /// Take the holds that have lapsed at `now_ms`, to be given back.
    #[must_use = "a hold keeps its viewer until it is given back"]
    pub fn lapsed(&mut self, now_ms: u64) -> Vec<ViewHold<V>> {
        let mut lapsed = Vec::new();
        while let Some((lapses_ms, _)) = self.lapses.first() {
            if *lapses_ms > now_ms {
                break;
            }
            let held = self
                .lapses
                .pop_first()
                .and_then(|(_, viewer)| self.held.remove(&viewer))
                .expect("a lapse is of a hold that is kept");
            lapsed.push(held.hold);
        }
        lapsed
    }

    /// When the next hold lapses, where one is kept.
    pub fn next_lapse_ms(&self) -> Option<u64> {
        self.lapses.first().map(|(lapses_ms, _)| *lapses_ms)
    }

    /// The count of viewers held.
    pub fn len(&self) -> usize {
        self.held.len()
    }

    /// Whether no viewer is held.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

/// The viewer whose identity is a text of at most `max` bytes and that is the
/// principal of the subject `subject`; `None` where the subject is longer, or
/// empty, which names nobody.
pub fn text_subject(subject: &str, max: usize) -> Option<Atom> {
    (!subject.is_empty() && subject.len() <= max).then(|| Atom::text(subject))
}

/// The viewer whose identity is an unsigned integer of at most `most` and that is
/// the principal of the subject `subject`; `None` where the subject is not the
/// decimal digits of one with no zero before them. A number has that one
/// spelling, so no two subjects are one viewer.
pub fn number_subject(subject: &str, most: u64) -> Option<Atom> {
    let digits = subject.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (subject.len() > 1 && subject.starts_with('0')) {
        return None;
    }
    let number: u64 = subject.parse().ok()?;
    (number <= most).then(|| Atom::Integer(i128::from(number)))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{number_subject, text_subject, ReadHolds};
    use crate::view_maintenance::{Atom, ViewHold, Viewers};

    struct Board;

    fn viewers_of(holds: &[ViewHold<Board>]) -> Vec<Atom> {
        holds.iter().map(|hold| hold.viewer().clone()).collect()
    }

    /// Red if a read does not lengthen its viewer's hold, lengthens another's, or a
    /// hold is let go before its time or kept past it.
    #[test]
    fn a_viewer_is_held_for_a_time_past_its_last_read() {
        let mut viewers = Viewers::new(2);
        let mut readers = ReadHolds::<Board>::new(100);
        let (ann, bob) = (Atom::Integer(7), Atom::Integer(8));
        for (viewer, now) in [(&ann, 1_000), (&bob, 1_010)] {
            assert!(!readers.read(viewer, now), "no hold stands yet");
            let (hold, _) = viewers.hold(viewer.clone()).unwrap();
            assert!(readers.keep(hold, now).is_none());
        }
        assert_eq!(readers.next_lapse_ms(), Some(1_100));
        assert!(readers.read(&ann, 1_050));
        assert_eq!(
            readers.next_lapse_ms(),
            Some(1_110),
            "Bob's is now the first"
        );
        assert!(readers.lapsed(1_109).is_empty());
        let lapsed = readers.lapsed(1_110);
        assert_eq!(viewers_of(&lapsed), std::slice::from_ref(&bob));
        assert!(readers.hold_of(&bob).is_none());
        assert_eq!(readers.hold_of(&ann).map(ViewHold::viewer), Some(&ann));
        assert_eq!(readers.len(), 1);
        for hold in lapsed.into_iter().chain(readers.lapsed(1_150)) {
            assert!(viewers.release(hold).unwrap().is_some());
        }
        assert!(readers.is_empty() && viewers.is_empty());
        assert_eq!(readers.next_lapse_ms(), None);
    }

    /// Red if a clock that goes back, or one at its end, lets a hold go early.
    #[test]
    fn a_hold_is_shortened_by_no_clock() {
        let mut viewers = Viewers::new(1);
        let mut readers = ReadHolds::<Board>::new(100);
        let ann = Atom::Integer(7);
        let (hold, _) = viewers.hold(ann.clone()).unwrap();
        assert!(readers.keep(hold, 1_000).is_none());
        assert!(readers.read(&ann, 10));
        assert_eq!(readers.next_lapse_ms(), Some(1_100));
        assert!(readers.read(&ann, u64::MAX - 1));
        assert_eq!(readers.next_lapse_ms(), Some(u64::MAX));
    }

    /// Red if a second hold of one viewer drops the first, which would keep the viewer
    /// for ever, or leaves its lapse behind.
    #[test]
    fn a_hold_put_in_anothers_place_hands_that_one_back() {
        let mut viewers = Viewers::new(1);
        let mut readers = ReadHolds::<Board>::new(100);
        let ann = Atom::Integer(7);
        for (now, before) in [(1_000, false), (1_000, true), (1_020, true)] {
            let (hold, _) = viewers.hold(ann.clone()).unwrap();
            let replaced = readers.keep(hold, now);
            assert_eq!(replaced.is_some(), before);
            if let Some(hold) = replaced {
                assert_eq!(viewers.release(hold).unwrap(), None);
            }
        }
        assert_eq!(readers.next_lapse_ms(), Some(1_120));
        let last = readers.lapsed(1_120).pop().expect("Ann's hold lapses");
        assert_eq!(viewers.release(last).unwrap(), Some(ann));
        assert_eq!(readers.next_lapse_ms(), None);
    }

    /// Red if a subject that is no identity is read as one, or two subjects are read as
    /// one viewer.
    #[test]
    fn a_subject_is_the_one_spelling_of_its_identity() {
        assert_eq!(text_subject("ann", 3), Some(Atom::text("ann")));
        assert_eq!(text_subject("anne", 3), None);
        assert_eq!(text_subject("", 3), None);
        assert_eq!(number_subject("0", 255), Some(Atom::Integer(0)));
        assert_eq!(number_subject("255", 255), Some(Atom::Integer(255)));
        assert_eq!(
            number_subject("18446744073709551615", u64::MAX),
            Some(Atom::Integer(i128::from(u64::MAX)))
        );
        for other in [
            "", "256", "007", "00", "+7", "-7", " 7", "7 ", "7.0", "0x7", "ann", "\u{0667}",
        ] {
            assert_eq!(number_subject(other, 255), None, "{other:?}");
        }
        assert_eq!(number_subject("18446744073709551616", u64::MAX), None);
    }
}
