// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The total order of a view's rows and its cut (docs/adr/0151, D2 and D4).
//!
//! The rows are held in their order, the first `bound` of them apart from the
//! rest, so a row that comes or goes takes or leaves its place and moves at
//! most the one row that crosses the cut: its work is that place and that row
//! (D4). The value is the first rows, and the count of them all (`total`).
//! What the cut writes is the change of its first rows, which a view that reads
//! this one takes in as the change of its table (D3).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cmp::Ordering;

use sce_portable_bytes::compare::list;

use super::atom::{compare, Atom};
use super::delta::{Changes, Update};
use super::work::ViewWork;

/// One key of a total order: its value, whether it is descending, and where
/// an absent value is placed, `desc` applied.
#[derive(Debug, Clone)]
pub struct Term {
    value: Atom,
    descending: bool,
    absent_first: bool,
}

impl Term {
    /// The key `value` of an order's key that is `descending` or not, an absent
    /// value first where `absent_first`.
    pub fn new(value: Atom, descending: bool, absent_first: bool) -> Self {
        Self {
            value,
            descending,
            absent_first,
        }
    }

    /// The value of the key.
    pub(super) fn value(&self) -> &Atom {
        &self.value
    }

    /// The key of the same order whose value is `value`.
    pub(super) fn holding(&self, value: Atom) -> Self {
        Self {
            value,
            ..self.clone()
        }
    }

    /// Whether the key is descending.
    pub(super) fn is_descending(&self) -> bool {
        self.descending
    }
}

/// Two values of one key of an order: an absent one where `absent_first`
/// places it, and two present ones by D2's comparison, reversed where the key
/// is descending.
fn by_term(a: &Term, b: &Term) -> Ordering {
    by_value(&a.value, &b.value, a.descending, a.absent_first)
}

/// [`by_term`] of two values of a key that is `descending` or not, an absent value
/// first where `absent_first`.
pub(super) fn by_value(a: &Atom, b: &Atom, descending: bool, absent_first: bool) -> Ordering {
    match (a.is_present(), b.is_present()) {
        (false, false) => Ordering::Equal,
        (false, true) => {
            if absent_first {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
        (true, false) => {
            if absent_first {
                Ordering::Greater
            } else {
                Ordering::Less
            }
        }
        (true, true) => {
            let order = compare(a, b);
            if descending {
                order.reverse()
            } else {
                order
            }
        }
    }
}

/// A row's place in a total order: the values of the order's keys. The build
/// completes every order by a key of its rows (D2), so no two rows have one
/// place.
#[derive(Debug, Clone)]
pub struct SortKey(Vec<Term>);

impl SortKey {
    /// The place of the values `terms`, the first key first.
    pub fn of(terms: impl IntoIterator<Item = Term>) -> Self {
        Self(terms.into_iter().collect())
    }
}

impl PartialEq for SortKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for SortKey {}

impl PartialOrd for SortKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortKey {
    fn cmp(&self, other: &Self) -> Ordering {
        list(self.0.len(), other.0.len(), |at| {
            by_term(&self.0[at], &other.0[at])
        })
    }
}

/// The order of a view's rows and its cut at `bound`.
#[derive(Debug, Clone)]
pub struct Cut {
    bound: usize,
    /// The first `bound` rows, by their place.
    window: BTreeMap<SortKey, Atom>,
    /// Every other row, by its place, each after every row of `window`.
    rest: BTreeMap<SortKey, Atom>,
}

impl Cut {
    /// No row, cut at `bound`.
    pub fn new(bound: usize) -> Self {
        Self {
            bound,
            window: BTreeMap::new(),
            rest: BTreeMap::new(),
        }
    }

    /// Take in the changes `input`, `order` giving each row's place and `key`
    /// the key of a row (D2), and give the change of the first rows.
    pub fn apply(
        &mut self,
        input: Vec<Update>,
        order: impl Fn(&Atom) -> SortKey,
        key: impl Fn(&Atom) -> Atom,
        work: &mut ViewWork,
    ) -> Vec<Update> {
        let mut changes = Changes::new();
        for update in input {
            if let Some(old) = update.old {
                self.take_out(&order(&old), &key, &mut changes, work);
            }
            if let Some(new) = update.new {
                self.put(order(&new), new, &key, &mut changes, work);
            }
        }
        changes.into_updates(work)
    }

    /// The first rows, in their order.
    pub fn rows(&self) -> impl Iterator<Item = &Atom> {
        self.window.values()
    }

    /// The count of every row, before the cut.
    pub fn total(&self) -> usize {
        self.window.len() + self.rest.len()
    }

    /// The row at `place` leaves; where it was among the first rows, the first
    /// of the rest takes its place among them.
    fn take_out(
        &mut self,
        place: &SortKey,
        key: &impl Fn(&Atom) -> Atom,
        changes: &mut Changes,
        work: &mut ViewWork,
    ) {
        work.count_read(1);
        match self.window.remove(place) {
            Some(row) => {
                changes.remove(key(&row), row);
                if let Some((next, row)) = self.rest.pop_first() {
                    work.count_read(1);
                    changes.insert(key(&row), row.clone());
                    self.window.insert(next, row);
                }
            }
            None => {
                self.rest.remove(place);
            }
        }
    }

    /// The row `row` comes at `place`; where it is among the first rows, the
    /// last of them leaves them for the rest.
    fn put(
        &mut self,
        place: SortKey,
        row: Atom,
        key: &impl Fn(&Atom) -> Atom,
        changes: &mut Changes,
        work: &mut ViewWork,
    ) {
        work.count_read(1);
        if self.window.len() < self.bound {
            changes.insert(key(&row), row.clone());
            self.window.insert(place, row);
            return;
        }
        let among_first = matches!(self.window.last_key_value(), Some((last, _)) if place < *last);
        if !among_first {
            self.rest.insert(place, row);
            return;
        }
        changes.insert(key(&row), row.clone());
        self.window.insert(place, row);
        if let Some((last, crossed)) = self.window.pop_last() {
            work.count_read(1);
            changes.remove(key(&crossed), crossed.clone());
            self.rest.insert(last, crossed);
        }
    }
}

/// The order of a lifted view's rows and its cut, one for each viewer
/// (docs/adr/0151, D6): every row carries its viewer as its first part, and
/// the first column of its key, so a change of one viewer's rows moves that
/// viewer's cut alone, and each viewer's value is its own first rows.
#[derive(Debug, Clone)]
pub struct Cuts {
    bound: usize,
    viewers: BTreeMap<Atom, Cut>,
}

impl Cuts {
    /// No row, each viewer's rows cut at `bound`.
    pub fn new(bound: usize) -> Self {
        Self {
            bound,
            viewers: BTreeMap::new(),
        }
    }

    /// Take in the changes `input`, each of one viewer's rows, as
    /// [`Cut::apply`] does, and give the change of each viewer's first rows.
    pub fn apply(
        &mut self,
        input: Vec<Update>,
        order: impl Fn(&Atom) -> SortKey,
        key: impl Fn(&Atom) -> Atom,
        work: &mut ViewWork,
    ) -> Vec<Update> {
        let mut by_viewer: BTreeMap<Atom, Vec<Update>> = BTreeMap::new();
        for update in input {
            let viewer = update
                .new
                .as_ref()
                .or(update.old.as_ref())
                .map_or(Atom::Absent, |row| row.part(0).clone());
            by_viewer.entry(viewer).or_default().push(update);
        }
        let bound = self.bound;
        let mut out = Vec::new();
        for (viewer, updates) in by_viewer {
            let cut = self
                .viewers
                .entry(viewer.clone())
                .or_insert_with(|| Cut::new(bound));
            out.extend(cut.apply(updates, &order, &key, work));
            if cut.total() == 0 {
                self.viewers.remove(&viewer);
            }
        }
        out
    }

    /// The first rows of `viewer`, in their order; none for a viewer that has
    /// none, kept or not (docs/adr/0151, open question 4).
    pub fn rows(&self, viewer: &Atom) -> impl Iterator<Item = &Atom> {
        self.viewers.get(viewer).into_iter().flat_map(Cut::rows)
    }

    /// The count of every row of `viewer`, before the cut.
    pub fn total(&self, viewer: &Atom) -> usize {
        self.viewers.get(viewer).map_or(0, Cut::total)
    }
}

#[cfg(test)]
mod tests {
    use super::{Cut, Cuts, SortKey, Term};
    use crate::view_maintenance::{Atom, Update, ViewWork};
    use alloc::vec;
    use alloc::vec::Vec;

    fn due(task: i128, due: Option<i128>) -> Atom {
        Atom::record([Atom::Integer(task), due.map_or(Atom::Absent, Atom::Integer)])
    }

    /// By due date ascending, an absent one last, then by task.
    fn place(row: &Atom) -> SortKey {
        SortKey::of([
            Term::new(row.part(1).clone(), false, false),
            Term::new(row.part(0).clone(), false, true),
        ])
    }

    fn key(row: &Atom) -> Atom {
        Atom::record([row.part(0).clone()])
    }

    fn put(row: Atom) -> Update {
        Update {
            key: key(&row),
            old: None,
            new: Some(row),
        }
    }

    fn first(cut: &Cut) -> Vec<i128> {
        cut.rows()
            .map(|row| match row.part(0) {
                Atom::Integer(n) => *n,
                _ => -1,
            })
            .collect()
    }

    #[test]
    fn a_change_moves_at_most_the_row_that_crosses_the_cut() {
        let mut cut = Cut::new(2);
        let mut work = ViewWork::default();
        cut.apply(
            vec![
                put(due(1, Some(5))),
                put(due(2, None)),
                put(due(3, Some(1))),
            ],
            place,
            key,
            &mut work,
        );
        assert_eq!(first(&cut), vec![3, 1]);
        assert_eq!(cut.total(), 3);
        // A task due first comes: it takes the first place, and task 1 crosses
        // the cut.
        let changed = cut.apply(vec![put(due(4, Some(0)))], place, key, &mut work);
        assert_eq!(first(&cut), vec![4, 3]);
        assert_eq!(changed.len(), 2);
        // Task 3 goes: task 1 crosses back.
        let gone = Update {
            key: key(&due(3, Some(1))),
            old: Some(due(3, Some(1))),
            new: None,
        };
        cut.apply(vec![gone], place, key, &mut work);
        assert_eq!(first(&cut), vec![4, 1]);
        assert_eq!(cut.total(), 3);
        // A change after the cut changes no first row.
        let after = Update {
            key: key(&due(2, None)),
            old: Some(due(2, None)),
            new: Some(due(2, Some(9))),
        };
        assert!(cut.apply(vec![after], place, key, &mut work).is_empty());
    }

    #[test]
    fn each_viewer_is_cut_apart_from_the_others() {
        // A row `[viewer, task, due]`, by viewer, then due date, then task.
        let row = |viewer: i128, task: i128, due: i128| {
            Atom::record([
                Atom::Integer(viewer),
                Atom::Integer(task),
                Atom::Integer(due),
            ])
        };
        let place = |row: &Atom| {
            SortKey::of([
                Term::new(row.part(0).clone(), false, true),
                Term::new(row.part(2).clone(), false, false),
                Term::new(row.part(1).clone(), false, true),
            ])
        };
        let key = |row: &Atom| Atom::record([row.part(0).clone(), row.part(1).clone()]);
        let put = |row: Atom| Update {
            key: key(&row),
            old: None,
            new: Some(row),
        };
        let mut cuts = Cuts::new(1);
        let mut work = ViewWork::default();
        cuts.apply(
            vec![put(row(7, 1, 5)), put(row(7, 2, 3)), put(row(8, 1, 5))],
            place,
            key,
            &mut work,
        );
        let tasks = |cuts: &Cuts, viewer: i128| -> Vec<i128> {
            cuts.rows(&Atom::Integer(viewer))
                .map(|row| row.part(1).as_integer())
                .collect()
        };
        assert_eq!(tasks(&cuts, 7), vec![2]);
        assert_eq!(cuts.total(&Atom::Integer(7)), 2);
        assert_eq!(tasks(&cuts, 8), vec![1]);
        assert_eq!(cuts.total(&Atom::Integer(8)), 1);
        assert!(tasks(&cuts, 9).is_empty());
        assert_eq!(cuts.total(&Atom::Integer(9)), 0);
    }

    #[test]
    fn a_descending_key_reverses_only_present_values() {
        let a = SortKey::of([Term::new(Atom::Integer(1), true, false)]);
        let b = SortKey::of([Term::new(Atom::Integer(2), true, false)]);
        let absent = SortKey::of([Term::new(Atom::Absent, true, false)]);
        assert!(b < a);
        assert!(a < absent);
    }
}
