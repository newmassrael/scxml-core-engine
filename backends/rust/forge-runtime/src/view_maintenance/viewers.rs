// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table of viewers of a view with a viewer (docs/adr/0151, D8 and D9): the
//! viewers whose values a machine keeps, each kept while a hold keeps it and
//! counted once, at most `max_viewers` of them.
//!
//! A viewer asked for past the bound is refused, with the bound as the
//! reason, and no viewer kept is evicted to make room: a full table answers
//! full, as a full map does (docs/adr/0108, D4), under the policy docs/adr/0157
//! D1 calls `refuse`, so the one refused loses nothing that was kept. A hold
//! names the view it was given for by its type, so a hold of one view is no
//! hold of another.

use alloc::collections::{BTreeMap, BTreeSet};
use core::fmt;
use core::marker::PhantomData;

use super::atom::Atom;

/// The refusal of a viewer past the bound: the bound, `max_viewers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewersFull {
    pub max_viewers: usize,
}

impl fmt::Display for ViewersFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the view keeps max_viewers = {} viewers, and no kept viewer is evicted to make room \
             (docs/adr/0151, D8)",
            self.max_viewers
        )
    }
}

/// A hold of a viewer of the view `V`: while it is held, the viewer's value
/// is kept. Given back to the table it came from, it lets the viewer go where
/// no other hold keeps it.
#[must_use = "a hold keeps its viewer until it is given back"]
pub struct ViewHold<V> {
    viewer: Atom,
    view: PhantomData<fn() -> V>,
}

impl<V> ViewHold<V> {
    /// The viewer held, as the view's circuit reads it.
    pub fn viewer(&self) -> &Atom {
        &self.viewer
    }
}

impl<V> fmt::Debug for ViewHold<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewHold")
            .field("viewer", &self.viewer)
            .finish()
    }
}

/// The viewers kept, each with the count of holds that keep it.
#[derive(Debug, Clone)]
pub struct Viewers {
    max_viewers: usize,
    holds: BTreeMap<Atom, usize>,
}

impl Viewers {
    /// No viewer, at most `max_viewers` of them.
    pub fn new(max_viewers: usize) -> Self {
        Self {
            max_viewers,
            holds: BTreeMap::new(),
        }
    }

    /// Hold `viewer`: the hold, and whether the viewer is kept for the first
    /// time, which costs one evaluation of what it may read. Refused, the table
    /// as it was, where the viewer is not kept and `max_viewers` are.
    pub fn hold<V>(&mut self, viewer: Atom) -> Result<(ViewHold<V>, bool), ViewersFull> {
        let first = match self.holds.get_mut(&viewer) {
            Some(count) => {
                *count += 1;
                false
            }
            None if self.holds.len() >= self.max_viewers => {
                return Err(ViewersFull {
                    max_viewers: self.max_viewers,
                })
            }
            None => {
                self.holds.insert(viewer.clone(), 1);
                true
            }
        };
        Ok((
            ViewHold {
                viewer,
                view: PhantomData,
            },
            first,
        ))
    }

    /// Give `hold` back: its viewer, where no hold keeps it any more.
    pub fn release<V>(&mut self, hold: ViewHold<V>) -> Option<Atom> {
        let count = self.holds.get_mut(&hold.viewer)?;
        *count -= 1;
        if *count > 0 {
            return None;
        }
        self.holds.remove(&hold.viewer);
        Some(hold.viewer)
    }

    /// Every viewer kept, in the order of D2.
    pub fn kept(&self) -> impl Iterator<Item = &Atom> {
        self.holds.keys()
    }

    /// The count of viewers kept.
    pub fn len(&self) -> usize {
        self.holds.len()
    }

    /// Whether no viewer is kept.
    pub fn is_empty(&self) -> bool {
        self.holds.is_empty()
    }
}

/// The viewers a circuit lifted over its viewers computes for (D6): those its
/// machine keeps, each once, with no bound of its own, the machine's
/// [`Viewers`] holding it to `max_viewers`.
#[derive(Debug, Clone, Default)]
pub struct KeptViewers {
    viewers: BTreeSet<Atom>,
}

impl KeptViewers {
    /// No viewer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep `viewer`: whether it was not kept already.
    pub fn insert(&mut self, viewer: Atom) -> bool {
        self.viewers.insert(viewer)
    }

    /// Stop keeping `viewer`: whether it was kept.
    pub fn remove(&mut self, viewer: &Atom) -> bool {
        self.viewers.remove(viewer)
    }

    /// Whether `viewer` is kept.
    pub fn contains(&self, viewer: &Atom) -> bool {
        self.viewers.contains(viewer)
    }

    /// Every viewer kept, in the order of D2.
    pub fn iter(&self) -> impl Iterator<Item = &Atom> {
        self.viewers.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptViewers, Viewers, ViewersFull};
    use crate::view_maintenance::Atom;

    struct Board;

    #[test]
    fn a_viewer_past_the_bound_is_refused_and_no_kept_viewer_is_evicted() {
        let mut viewers = Viewers::new(2);
        let (ann, first) = viewers.hold::<Board>(Atom::Integer(7)).unwrap();
        assert!(first);
        let (bob, _) = viewers.hold::<Board>(Atom::Integer(8)).unwrap();
        let (again, first) = viewers.hold::<Board>(Atom::Integer(7)).unwrap();
        assert!(!first, "a viewer held twice is counted once");
        assert_eq!(
            viewers.hold::<Board>(Atom::Integer(9)).unwrap_err(),
            ViewersFull { max_viewers: 2 }
        );
        assert_eq!(viewers.len(), 2);
        // The first of two holds of Ann lets nothing go; the second lets her go,
        // and the room she leaves is taken.
        assert_eq!(viewers.release(again), None);
        assert_eq!(viewers.release(ann), Some(Atom::Integer(7)));
        let (carl, first) = viewers.hold::<Board>(Atom::Integer(9)).unwrap();
        assert!(first);
        assert_eq!(viewers.release(bob), Some(Atom::Integer(8)));
        assert_eq!(viewers.release(carl), Some(Atom::Integer(9)));
        assert!(viewers.is_empty());
    }

    #[test]
    fn a_circuit_keeps_each_viewer_once() {
        let mut kept = KeptViewers::new();
        assert!(kept.insert(Atom::Integer(8)));
        assert!(kept.insert(Atom::Integer(7)));
        assert!(
            !kept.insert(Atom::Integer(7)),
            "a viewer kept twice is kept once"
        );
        assert!(kept.contains(&Atom::Integer(7)));
        assert_eq!(
            kept.iter().cloned().collect::<alloc::vec::Vec<_>>(),
            [Atom::Integer(7), Atom::Integer(8)]
        );
        assert!(kept.remove(&Atom::Integer(7)));
        assert!(!kept.remove(&Atom::Integer(7)));
        assert!(!kept.contains(&Atom::Integer(7)));
    }
}
