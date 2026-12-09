// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A frame read in the slot of a pool that lends it, held by a value
//! (docs/adr/0111, D4, as amended 2026-12-09): the hold of a lent slot, and a
//! byte string and a text of the frame that each hold the slot they lie in.
//!
//! A receive pool lends the slot a frame was read into to the events the frame
//! raises, under a count of the holds taken of it, and the slot is the pool's
//! again at the release that leaves none. Here a hold is a value: making one
//! takes it, a clone takes another, and the drop releases, so every path a
//! holder ends on returns what it held and none is written. A [`FrameBytes`]
//! and a [`FrameText`] are what an event queued past the call that read its
//! frame keeps of it: the bytes stay where the wire put them, and are read
//! there by whoever takes the event.
//!
//! A hold names its pool as a [`FramePool`], through a reference that lives
//! for the program: a queued event carries no borrow, and whether a pool owns
//! its storage or is made over its host's is its host's choice, which the type
//! of an event does not say.

use core::fmt;
use core::ops::Deref;

use crate::SlotIndex;

/// A pool that lends a slot to the holders of the frame in it, as a hold
/// reaches it (docs/adr/0111, D4): a pool whose book every context that holds
/// a slot may move, so it is `Sync`.
///
/// # Safety
///
/// An implementation promises that from a [`hold`](Self::hold) it answered
/// true to the [`release`](Self::release) of that hold, [`frame`](Self::frame)
/// answers, of the same index, one address that is not null and one length,
/// and that the bytes there are valid for reads and written by nothing.
pub unsafe trait FramePool: Sync {
    /// One more hold of the lent slot `index` names; false for an index that
    /// names no slot the pool holds lent, and for a slot whose holds the book
    /// counts no further.
    fn hold(&self, index: SlotIndex) -> bool;

    /// One hold fewer of the lent slot `index` names: the last returns the
    /// slot to the pool. False for an index that names no slot the pool holds
    /// lent.
    fn release(&self, index: SlotIndex) -> bool;

    /// Where the lent slot `index` names lies and how many bytes it is, the
    /// frame at their front; none for an index that names no slot the pool
    /// holds lent.
    fn frame(&self, index: SlotIndex) -> Option<(*const u8, usize)>;
}

/// One hold of a slot a pool lent (docs/adr/0111, D4): taken where the value
/// is made, taken again by a clone, and released by the drop.
pub struct FrameHold {
    pool: &'static dyn FramePool,
    index: SlotIndex,
}

impl FrameHold {
    /// A hold of the slot `index` names in `pool`; none where the pool holds
    /// no such slot lent, and then nothing was taken.
    pub fn take<P: FramePool + 'static>(pool: &'static P, index: SlotIndex) -> Option<Self> {
        if pool.hold(index) {
            Some(Self { pool, index })
        } else {
            None
        }
    }

    /// The index of the slot held.
    pub fn index(&self) -> SlotIndex {
        self.index
    }

    /// The bytes of the slot held, the frame at their front.
    pub fn bytes(&self) -> &[u8] {
        match self.pool.frame(self.index) {
            // SAFETY: this value took a hold of the slot and has not released
            // it, so by the pool's promise (`FramePool`) the bytes at this
            // address stand, written by nothing, until its drop, which the
            // borrow this answers does not outlive.
            Some((at, len)) if !at.is_null() => unsafe { core::slice::from_raw_parts(at, len) },
            _ => &[],
        }
    }

    /// A view of `part`, bytes of the slot held, which holds the slot by a
    /// hold of its own; none for bytes that do not lie in the slot. Bytes of
    /// no length lie in every slot.
    pub fn bytes_of(&self, part: &[u8]) -> Option<FrameBytes> {
        let whole = self.bytes();
        let at = if part.is_empty() {
            0
        } else {
            let at = (part.as_ptr() as usize).checked_sub(whole.as_ptr() as usize)?;
            if at.checked_add(part.len())? > whole.len() {
                return None;
            }
            at
        };
        Some(FrameBytes {
            frame: self.clone(),
            at,
            len: part.len(),
        })
    }

    /// A view of `part`, a text of the slot held, which holds the slot by a
    /// hold of its own; none for a text that does not lie in the slot.
    pub fn text_of(&self, part: &str) -> Option<FrameText> {
        self.bytes_of(part.as_bytes()).map(FrameText)
    }
}

impl Clone for FrameHold {
    /// Another hold of the same slot.
    ///
    /// # Panics
    ///
    /// Where the pool's book counts no further hold of the slot: a count is
    /// never wrapped, and a value that says it holds does.
    fn clone(&self) -> Self {
        assert!(
            self.pool.hold(self.index),
            "the pool counts no further hold of a slot this value holds"
        );
        Self {
            pool: self.pool,
            index: self.index,
        }
    }
}

impl Drop for FrameHold {
    fn drop(&mut self) {
        self.pool.release(self.index);
    }
}

impl fmt::Debug for FrameHold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FrameHold")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

/// A byte string of a frame, read where the frame lies in the slot of a pool
/// (docs/adr/0111, D4): it holds the slot, so the bytes stand for as long as
/// the value lives, and no byte is copied to make it or to clone it.
///
/// Dereferences to the bytes. Two are equal when their bytes are, and `Debug`
/// says the slot and the place, not the bytes.
#[derive(Clone)]
pub struct FrameBytes {
    frame: FrameHold,
    at: usize,
    len: usize,
}

impl FrameBytes {
    /// The bytes viewed.
    pub fn as_slice(&self) -> &[u8] {
        self.frame
            .bytes()
            .get(self.at..)
            .and_then(|rest| rest.get(..self.len))
            .unwrap_or(&[])
    }

    /// The index of the slot the bytes lie in, which this value holds.
    pub fn index(&self) -> SlotIndex {
        self.frame.index()
    }
}

impl Deref for FrameBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl PartialEq for FrameBytes {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Eq for FrameBytes {}

impl fmt::Debug for FrameBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FrameBytes")
            .field("index", &self.frame.index)
            .field("at", &self.at)
            .field("len", &self.len)
            .finish()
    }
}

/// A text of a frame, read where the frame lies in the slot of a pool
/// (docs/adr/0111, D4): a [`FrameBytes`] made of a text, which it still is
/// for as long as the value lives.
///
/// Dereferences to the text. Two are equal when their texts are.
#[derive(Clone, PartialEq, Eq)]
pub struct FrameText(FrameBytes);

impl FrameText {
    /// The text viewed.
    pub fn as_str(&self) -> &str {
        // SAFETY: the view was made of a `&str` over these bytes
        // (`FrameHold::text_of`), and it holds their slot, so by the pool's
        // promise (`FramePool`) nothing has written them since; a view that
        // reads no slot reads no byte, which is a text.
        unsafe { core::str::from_utf8_unchecked(self.0.as_slice()) }
    }

    /// The index of the slot the text lies in, which this value holds.
    pub fn index(&self) -> SlotIndex {
        self.0.index()
    }
}

impl Deref for FrameText {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for FrameText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("FrameText").field(&self.0).finish()
    }
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicU32, Ordering};

    /// Moves `count` by `next` where `next` answers a value, and says whether
    /// it did. A compare-exchange loop, because `fetch_update` is deprecated by
    /// the pinned toolchain and `try_update` is newer than the workspace's
    /// `rust-version`.
    fn step(count: &AtomicU32, next: impl Fn(u32) -> Option<u32>) -> bool {
        let mut held = count.load(Ordering::SeqCst);
        while let Some(moved) = next(held) {
            match count.compare_exchange_weak(held, moved, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return true,
                Err(now) => held = now,
            }
        }
        false
    }

    use super::{FrameHold, FramePool};
    use crate::SlotIndex;

    /// The one slot of a [`Shelf`], at its first lending.
    const SLOT: SlotIndex = SlotIndex::new(0, 0);

    /// A pool of one slot, lent while its count of holds is above zero, that
    /// counts each release it is asked for.
    struct Shelf {
        bytes: [u8; 12],
        holds: AtomicU32,
        releases: AtomicU32,
    }

    impl Shelf {
        /// The slot lent, under `holds` holds.
        const fn lent(bytes: [u8; 12], holds: u32) -> Self {
            Self {
                bytes,
                holds: AtomicU32::new(holds),
                releases: AtomicU32::new(0),
            }
        }

        fn holds(&self) -> u32 {
            self.holds.load(Ordering::SeqCst)
        }

        fn releases(&self) -> u32 {
            self.releases.load(Ordering::SeqCst)
        }
    }

    // SAFETY: the bytes are never written, and `frame` answers their one
    // address and length whenever the slot is lent.
    unsafe impl FramePool for Shelf {
        fn hold(&self, index: SlotIndex) -> bool {
            index == SLOT
                && step(&self.holds, |held| {
                    if held == 0 {
                        None
                    } else {
                        held.checked_add(1)
                    }
                })
        }

        fn release(&self, index: SlotIndex) -> bool {
            self.releases.fetch_add(1, Ordering::SeqCst);
            index == SLOT && step(&self.holds, |held| held.checked_sub(1))
        }

        fn frame(&self, index: SlotIndex) -> Option<(*const u8, usize)> {
            if index == SLOT && self.holds() > 0 {
                Some((self.bytes.as_ptr(), self.bytes.len()))
            } else {
                None
            }
        }
    }

    /// A hold is counted where it is taken and given back where it is
    /// dropped, and reads the slot's bytes meanwhile. Red if `take` answers a
    /// value without asking the pool, or if the drop releases nothing.
    #[test]
    fn a_hold_is_taken_where_it_is_made_and_released_where_it_is_dropped() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the slot is lent");
        assert_eq!(SHELF.holds(), 2, "the delivery's hold and this one");
        assert_eq!(hold.index(), SLOT);
        assert_eq!(hold.bytes(), b"hello, frame");
        drop(hold);
        assert_eq!((SHELF.holds(), SHELF.releases()), (1, 1));
    }

    /// Nothing is held of a slot the pool does not hold lent, or of an index
    /// that names another, and nothing is released for it. Red if `take`
    /// makes the value before the pool answered: its drop would release a
    /// hold nobody took.
    #[test]
    fn no_hold_is_taken_of_a_slot_the_pool_does_not_hold_lent() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", 0);
        assert!(FrameHold::take(&SHELF, SLOT).is_none());
        static LENT: Shelf = Shelf::lent(*b"hello, frame", 1);
        assert!(FrameHold::take(&LENT, SlotIndex::new(0, 1)).is_none());
        assert_eq!((SHELF.holds(), SHELF.releases()), (0, 0));
        assert_eq!((LENT.holds(), LENT.releases()), (1, 0));
    }

    /// A clone holds by a hold of its own, so the slot stays lent until both
    /// are dropped. Red if a clone copies the index without asking the pool.
    #[test]
    fn a_clone_takes_a_hold_of_its_own() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the slot is lent");
        let again = hold.clone();
        assert_eq!(SHELF.holds(), 3);
        drop(hold);
        assert_eq!(SHELF.holds(), 2);
        assert_eq!(again.bytes(), b"hello, frame");
        drop(again);
        assert_eq!(SHELF.holds(), 1);
    }

    /// A clone the book counts no hold for is not made: a value that says it
    /// holds does. Red if the clone is made anyway, whose drop would release
    /// a hold another value took.
    #[test]
    #[should_panic(expected = "counts no further hold")]
    fn a_clone_the_book_has_no_count_for_is_not_made() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", u32::MAX - 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the last hold the book counts");
        let _never = hold.clone();
    }

    /// A view of a part of the frame holds the slot past the hold it was made
    /// of, reads the bytes where they lie, and gives its hold back where it
    /// is dropped. Red if a view copies its bytes, takes no hold, or reads
    /// from the slot's start.
    #[test]
    fn a_view_holds_the_slot_past_the_hold_it_was_made_of() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the slot is lent");
        let view = hold
            .bytes_of(&hold.bytes()[7..])
            .expect("the part lies in the slot");
        assert_eq!(
            SHELF.holds(),
            3,
            "the delivery's, the hold's and the view's"
        );
        drop(hold);
        assert_eq!(SHELF.holds(), 2);
        assert_eq!(&*view, b"frame");
        assert_eq!(view.index(), SLOT);
        assert_eq!(
            view.as_ptr() as usize,
            SHELF.bytes.as_ptr() as usize + 7,
            "the view reads the slot, not a copy"
        );
        let again = view.clone();
        assert_eq!(SHELF.holds(), 3, "a clone of a view holds too");
        assert!(again == view);
        drop(view);
        drop(again);
        assert_eq!(SHELF.holds(), 1);
    }

    /// Bytes that do not lie in the slot have no view, whether they lie
    /// elsewhere or run past the slot's end, and asking takes no hold. Red if
    /// a view is made of bytes the hold does not cover.
    #[test]
    fn bytes_outside_the_slot_have_no_view() {
        static SHELF: Shelf = Shelf::lent(*b"hello, frame", 1);
        static OTHER: Shelf = Shelf::lent(*b"other bytes.", 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the slot is lent");
        assert!(hold.bytes_of(&OTHER.bytes[..4]).is_none());
        assert!(hold.text_of("a text of the program").is_none());
        assert_eq!(SHELF.holds(), 2, "a view not made took no hold");
        let nothing = hold
            .bytes_of(&[])
            .expect("bytes of no length lie in every slot");
        assert!(nothing.is_empty());
        assert_eq!(SHELF.holds(), 3, "and its view holds as any other");
    }

    /// A text of the frame is read as the text it was, and two views are
    /// equal when their bytes are, wherever they lie. Red if a text's view
    /// reads other bytes than its own, or if equality is of the places.
    #[test]
    fn a_text_is_read_where_it_lies_and_views_are_equal_by_their_bytes() {
        static SHELF: Shelf = Shelf::lent(*b"abc, abc, de", 1);
        let hold = FrameHold::take(&SHELF, SLOT).expect("the slot is lent");
        let whole = core::str::from_utf8(hold.bytes()).expect("the shelf holds a text");
        let first = hold.text_of(&whole[..3]).expect("in the slot");
        let second = hold.text_of(&whole[5..8]).expect("in the slot");
        let last = hold.text_of(&whole[10..]).expect("in the slot");
        assert_eq!(&*first, "abc");
        assert_eq!(first.as_str(), second.as_str());
        assert!(first == second, "two places, one text");
        assert!(first != last);
        assert_eq!(last.len(), 2);
        assert_eq!(last.index(), SLOT);
        assert_eq!(SHELF.holds(), 5);
    }
}
