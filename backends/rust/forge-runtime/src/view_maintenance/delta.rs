// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A change of a relation of a view's plan (docs/adr/0151, D4).
//!
//! The build proves a key of every operator's rows (D2): each row of a relation
//! has its own value of the key. So a change of a relation is a key with its row
//! before and its row after, either absent, which is DBSP's delta of a Z-set
//! (the old row with weight -1, the new with +1) where every weight a key holds
//! is 0 or 1. An operator gathers the changes of one step in [`Changes`], which
//! nets them by key: a row taken out and put back is no change, and what leaves
//! is the change from the row before the step to the row after it.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::atom::Atom;
use super::work::ViewWork;

/// The change of one key of a relation: its row before and after, absent
/// where the key held none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub key: Atom,
    pub old: Option<Atom>,
    pub new: Option<Atom>,
}

/// The changes of a relation in one step, each key's once, in the order of
/// the keys.
pub type Updates = Vec<Update>;

/// The changes of one step of an operator, netted by key: for each key its row
/// before the step's first change of it, and its row after the last.
#[derive(Debug, Default)]
pub struct Changes {
    keys: BTreeMap<Atom, (Option<Atom>, Option<Atom>)>,
}

impl Changes {
    /// No change.
    pub fn new() -> Self {
        Self::default()
    }

    /// The row `row`, there under `key`, leaves.
    pub fn remove(&mut self, key: Atom, row: Atom) {
        match self.keys.get_mut(&key) {
            Some((_, after)) => *after = None,
            None => {
                self.keys.insert(key, (Some(row), None));
            }
        }
    }

    /// The row `row` comes under `key`, which holds none.
    pub fn insert(&mut self, key: Atom, row: Atom) {
        match self.keys.get_mut(&key) {
            Some((_, after)) => *after = Some(row),
            None => {
                self.keys.insert(key, (None, Some(row)));
            }
        }
    }

    /// Take in `update`: its old row leaves and its new one comes.
    pub fn push(&mut self, update: Update) {
        if let Some(old) = update.old {
            self.remove(update.key.clone(), old);
        }
        if let Some(new) = update.new {
            self.insert(update.key, new);
        }
    }

    /// The changes, each key whose row after differs from its row before, in
    /// the order of the keys; each row of them counted as written.
    pub fn into_updates(self, work: &mut ViewWork) -> Vec<Update> {
        let mut updates = Vec::new();
        for (key, (old, new)) in self.keys {
            if old == new {
                continue;
            }
            work.count_written(u64::from(old.is_some()) + u64::from(new.is_some()));
            updates.push(Update { key, old, new });
        }
        updates
    }
}

/// The change of a table's row under one key, as a scan gives it (docs/adr/0151,
/// D4): the row `old` before and the row `new` after, either absent, keyed by
/// what `key` reads of either. No change where the two are one row. A scan
/// holds no state, so it reads none.
pub fn scan(old: Option<Atom>, new: Option<Atom>, key: impl Fn(&Atom) -> Atom) -> Updates {
    if old == new {
        return Updates::new();
    }
    let key = match (&old, &new) {
        (_, Some(row)) | (Some(row), None) => key(row),
        (None, None) => return Updates::new(),
    };
    alloc::vec![Update { key, old, new }]
}

/// A where and a select (docs/adr/0151, D1), each a function of one row:
/// `row` gives the row a row of the input becomes, none where a where drops
/// it, and `key` the key of a row it gives. Its work is the delta it takes
/// (D4): it holds no state.
pub fn map(
    input: Vec<Update>,
    row: impl Fn(&Atom) -> Option<Atom>,
    key: impl Fn(&Atom) -> Atom,
    work: &mut ViewWork,
) -> Vec<Update> {
    let mut changes = Changes::new();
    for update in input {
        if let Some(old) = update.old.as_ref().and_then(&row) {
            changes.remove(key(&old), old);
        }
        if let Some(new) = update.new.as_ref().and_then(&row) {
            changes.insert(key(&new), new);
        }
    }
    changes.into_updates(work)
}

#[cfg(test)]
mod tests {
    use super::{map, scan, Changes, Update};
    use crate::view_maintenance::{Atom, ViewWork};
    use alloc::vec;

    #[test]
    fn a_row_taken_out_and_put_back_is_no_change() {
        let mut changes = Changes::new();
        changes.remove(Atom::Integer(1), Atom::text("a"));
        changes.insert(Atom::Integer(1), Atom::text("a"));
        changes.insert(Atom::Integer(2), Atom::text("b"));
        changes.remove(Atom::Integer(2), Atom::text("b"));
        changes.remove(Atom::Integer(3), Atom::text("c"));
        changes.insert(Atom::Integer(3), Atom::text("d"));
        let mut work = ViewWork::default();
        assert_eq!(
            changes.into_updates(&mut work),
            vec![Update {
                key: Atom::Integer(3),
                old: Some(Atom::text("c")),
                new: Some(Atom::text("d")),
            }]
        );
        assert_eq!(work.written, 2);
    }

    #[test]
    fn a_scan_gives_one_change_keyed_by_its_row_and_none_for_the_same_row() {
        let key = |row: &Atom| Atom::record([row.part(0).clone()]);
        let row = |n: i128| Atom::record([Atom::Integer(n), Atom::text("a")]);
        let put = scan(None, Some(row(4)), key);
        assert_eq!(put.len(), 1);
        assert_eq!(put[0].key, Atom::record([Atom::Integer(4)]));
        let gone = scan(Some(row(4)), None, key);
        assert_eq!(gone[0].key, Atom::record([Atom::Integer(4)]));
        assert!(gone[0].new.is_none());
        assert!(scan(Some(row(4)), Some(row(4)), key).is_empty());
        assert!(scan(None, None, key).is_empty());
    }

    #[test]
    fn a_where_drops_a_row_and_its_change() {
        let even = |row: &Atom| match row {
            Atom::Integer(n) if n % 2 == 0 => Some(row.clone()),
            _ => None,
        };
        let input = vec![
            Update {
                key: Atom::Integer(1),
                old: Some(Atom::Integer(3)),
                new: Some(Atom::Integer(4)),
            },
            Update {
                key: Atom::Integer(2),
                old: Some(Atom::Integer(5)),
                new: Some(Atom::Integer(7)),
            },
        ];
        let mut work = ViewWork::default();
        // Keyed by the row itself: the row 4 comes, and 3, 5 and 7 are dropped.
        let out = map(input, even, |row: &Atom| row.clone(), &mut work);
        assert_eq!(
            out,
            vec![Update {
                key: Atom::Integer(4),
                old: None,
                new: Some(Atom::Integer(4)),
            }]
        );
    }
}
