// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table of viewers of a view with a viewer (docs/adr/0151, D8 and D9): the
//! viewers whose values a machine keeps, each kept while a hold keeps it and
//! counted once, at most `max_viewers` of them.
//!
//! A viewer asked for past the bound is refused, with the bound as the
//! reason, and no viewer kept is evicted to make room: a full table answers
//! full, as a full map does (docs/adr/0108, D4), under the policy docs/adr/0157
//! D1 calls `refuse`, so the one refused loses nothing that was kept.
//!
//! A hold is a capability bound to the table that gave it. It names the view
//! it was given for by its type, so a hold of one view is no hold of another,
//! and it carries the identity of its table, so a hold one machine gave is no
//! hold of another machine of the same view: given to a table that did not
//! give it, it is refused as [`ForeignHold`] and counts nothing there. The
//! identity is a value only that table holds, an allocation the table and its
//! holds share and compare by address; no other table can hold it while either
//! lives, so no hold is taken for a later table's, and the crate keeps no
//! global state to number its tables by.

use alloc::collections::btree_map::Entry;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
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

/// The refusal of a hold given to a table of viewers that did not give it: a
/// hold of the same view another machine, or this machine before a restore,
/// gave. The table is left as it was. `hold` is what was given: the hold
/// itself where it was given back, which [`ForeignHold::into_hold`] returns so
/// it can still be given back where it was given, and nothing where it was
/// only read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForeignHold<H = ()> {
    hold: H,
}

impl<H> ForeignHold<H> {
    /// The hold refused, unchanged.
    pub fn into_hold(self) -> H {
        self.hold
    }
}

impl<H> fmt::Display for ForeignHold<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the hold was given by another table of viewers, and a table answers only the \
             holds it gave (docs/adr/0151, D9)",
        )
    }
}

/// A hold of a viewer of the view `V`: while it is held, the viewer's value
/// is kept. Given back to the table it came from, it lets the viewer go where
/// no other hold keeps it; given to any other table, it is refused.
#[must_use = "a hold keeps its viewer until it is given back"]
pub struct ViewHold<V> {
    viewer: Atom,
    table: Arc<()>,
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

/// The viewers kept, each with the count of holds that keep it, and the
/// identity its holds carry. Not `Clone`: a copy would share the identity, and
/// so take each hold of the one as a hold of the other.
#[derive(Debug)]
pub struct Viewers {
    max_viewers: usize,
    holds: BTreeMap<Atom, usize>,
    table: Arc<()>,
}

impl Viewers {
    /// No viewer, at most `max_viewers` of them, under an identity no other
    /// table holds.
    pub fn new(max_viewers: usize) -> Self {
        Self {
            max_viewers,
            holds: BTreeMap::new(),
            table: Arc::new(()),
        }
    }

    /// Whether this table gave `hold`.
    fn gave<V>(&self, hold: &ViewHold<V>) -> bool {
        Arc::ptr_eq(&self.table, &hold.table)
    }

    /// Hold `viewer`: the hold, and whether the viewer is kept for the first
    /// time, which costs one evaluation of what it may read. Refused, the table
    /// as it was, where the viewer is not kept and `max_viewers` are.
    pub fn hold<V>(&mut self, viewer: Atom) -> Result<(ViewHold<V>, bool), ViewersFull> {
        let kept = self.holds.len();
        let first = match self.holds.entry(viewer.clone()) {
            Entry::Occupied(mut count) => {
                *count.get_mut() += 1;
                false
            }
            Entry::Vacant(_) if kept >= self.max_viewers => {
                return Err(ViewersFull {
                    max_viewers: self.max_viewers,
                })
            }
            Entry::Vacant(count) => {
                count.insert(1);
                true
            }
        };
        Ok((
            ViewHold {
                viewer,
                table: Arc::clone(&self.table),
                view: PhantomData,
            },
            first,
        ))
    }

    /// The viewer `hold` holds, where this table gave it; refused otherwise.
    pub fn viewer_of<'h, V>(&self, hold: &'h ViewHold<V>) -> Result<&'h Atom, ForeignHold> {
        if self.gave(hold) {
            Ok(&hold.viewer)
        } else {
            Err(ForeignHold { hold: () })
        }
    }

    /// Give `hold` back: its viewer, where no hold keeps it any more. A hold
    /// this table did not give is refused and handed back, the table as it
    /// was.
    pub fn release<V>(
        &mut self,
        hold: ViewHold<V>,
    ) -> Result<Option<Atom>, ForeignHold<ViewHold<V>>> {
        if !self.gave(&hold) {
            return Err(ForeignHold { hold });
        }
        // A hold is neither cloned nor given back twice, since giving it back
        // takes it, so one this table gave has its viewer counted here.
        let count = self
            .holds
            .get_mut(&hold.viewer)
            .expect("a hold this table gave keeps its viewer counted until it is given back");
        *count -= 1;
        if *count > 0 {
            return Ok(None);
        }
        self.holds.remove(&hold.viewer);
        Ok(Some(hold.viewer))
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
    use super::{ForeignHold, KeptViewers, Viewers, ViewersFull};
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
        assert_eq!(viewers.release(again).unwrap(), None);
        assert_eq!(viewers.release(ann).unwrap(), Some(Atom::Integer(7)));
        let (carl, first) = viewers.hold::<Board>(Atom::Integer(9)).unwrap();
        assert!(first);
        assert_eq!(viewers.release(bob).unwrap(), Some(Atom::Integer(8)));
        assert_eq!(viewers.release(carl).unwrap(), Some(Atom::Integer(9)));
        assert!(viewers.is_empty());
    }

    #[test]
    fn a_hold_another_table_gave_is_refused_and_counts_nothing_there() {
        // Two tables of one view, as two machines of one document hold them,
        // each holding the same viewer once.
        let mut one = Viewers::new(2);
        let mut other = Viewers::new(2);
        let (from_one, _) = one.hold::<Board>(Atom::Integer(7)).unwrap();
        let (from_other, _) = other.hold::<Board>(Atom::Integer(7)).unwrap();

        assert_eq!(
            other.viewer_of(&from_one),
            Err(ForeignHold { hold: () }),
            "a hold is read only by the table that gave it"
        );
        let refused = other.release(from_one).unwrap_err();
        assert_eq!(
            other.kept().cloned().collect::<alloc::vec::Vec<_>>(),
            [Atom::Integer(7)],
            "the refusal lets go of no viewer the other table keeps"
        );
        assert_eq!(other.viewer_of(&from_other), Ok(&Atom::Integer(7)));

        // The hold refused is handed back whole, and its own table takes it.
        let from_one = refused.into_hold();
        assert_eq!(one.viewer_of(&from_one), Ok(&Atom::Integer(7)));
        assert_eq!(one.release(from_one).unwrap(), Some(Atom::Integer(7)));
        assert!(one.is_empty());
        assert_eq!(other.release(from_other).unwrap(), Some(Atom::Integer(7)));
        assert!(other.is_empty());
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
