// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The filter of a plan lifted over its viewers (docs/adr/0151, D6 and D9): the
//! semi-join of a table's rows with the viewers kept that may read them, so
//! every row after it carries its viewer as its first part.
//!
//! The rows are held by the object a viewer reads them by (one object, the
//! absent value, for a table every viewer reads), and beside them the viewers
//! kept that may read each object. A change of a row is given to each viewer
//! that may read its object; a viewer granted an object, or refused one, is
//! given or taken each row of it. So the work of a change is the rows it
//! reaches for the viewers that read them, and none for the others (D4, D6).
//!
//! A row that names the position of the relations' stream its writer read is
//! given to no viewer while that position is above the one the relations were
//! followed to; following them past it gives it as any change does (D9). The
//! rows are held by their position as well, so following the relations reads
//! the rows that cross and no other. Where the relations are not followed, the
//! session's own facts ordered by its macrosteps, no position holds a row back.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::ops::Bound;

use super::atom::Atom;
use super::delta::{Changes, Update};
use super::work::ViewWork;

/// What a filter's plan prints for it: the object a viewer reads a row by, the
/// position a row was written under where its table names one, and the key
/// of a row the filter gives, its viewer first.
pub struct FilterRule<'r> {
    pub object: &'r dyn Fn(&Atom) -> Atom,
    pub at: Option<&'r dyn Fn(&Atom) -> i128>,
    pub key: &'r dyn Fn(&Atom) -> Atom,
}

/// A row of the table, and the position it was written under.
#[derive(Debug, Clone)]
struct Held {
    row: Atom,
    at: Option<i128>,
}

/// The state of a filter: the rows of its table by object and key, the same
/// by position, the viewers kept that may read each object, and the position
/// the relations were followed to, where they are followed.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    rows: BTreeMap<Atom, BTreeMap<Atom, Held>>,
    by_position: BTreeMap<i128, BTreeSet<(Atom, Atom)>>,
    readers: BTreeMap<Atom, BTreeSet<Atom>>,
    followed: Option<u64>,
}

/// The row `row` as the viewer `viewer` is given it: the viewer, and the
/// row's parts after it.
pub fn lift(viewer: &Atom, row: &Atom) -> Atom {
    let mut parts = Vec::with_capacity(row.parts().len() + 1);
    parts.push(viewer.clone());
    parts.extend(row.parts().iter().cloned());
    Atom::Record(parts)
}

impl Filter {
    /// No row, and no viewer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a row written under `at` is shown at the position followed.
    fn shown(&self, at: Option<i128>) -> bool {
        match (at, self.followed) {
            (Some(at), Some(followed)) => at <= i128::from(followed),
            _ => true,
        }
    }

    /// Take in the changes `input` of the table, each keyed by the key of its
    /// rows, and write the change of each viewer's rows to `out`.
    pub fn rows(
        &mut self,
        input: Vec<Update>,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        for update in input {
            if let Some(old) = update.old {
                let object = (rule.object)(&old);
                work.count_read(1);
                let held = self
                    .rows
                    .get_mut(&object)
                    .and_then(|rows| rows.remove(&update.key));
                if self.rows.get(&object).is_some_and(|rows| rows.is_empty()) {
                    self.rows.remove(&object);
                }
                if let Some(held) = held {
                    if let Some(at) = held.at {
                        self.unplace(at, &object, &update.key);
                    }
                    if self.shown(held.at) {
                        self.give(&object, &held.row, false, rule, out, work);
                    }
                }
            }
            if let Some(new) = update.new {
                let object = (rule.object)(&new);
                let at = rule.at.map(|at| at(&new));
                if let Some(at) = at {
                    self.by_position
                        .entry(at)
                        .or_default()
                        .insert((object.clone(), update.key.clone()));
                }
                if self.shown(at) {
                    self.give(&object, &new, true, rule, out, work);
                }
                self.rows
                    .entry(object)
                    .or_default()
                    .insert(update.key, Held { row: new, at });
            }
        }
    }

    /// `viewer`, kept, may read the rows of `object`: give it each of them that
    /// is shown, where it could not read them already.
    pub fn grant(
        &mut self,
        object: Atom,
        viewer: Atom,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        if !self
            .readers
            .entry(object.clone())
            .or_default()
            .insert(viewer.clone())
        {
            return;
        }
        self.each_shown(&object, &viewer, true, rule, out, work);
    }

    /// `viewer` may no longer read the rows of `object`, or is no longer kept:
    /// take from it each of them it was given.
    pub fn revoke(
        &mut self,
        object: &Atom,
        viewer: &Atom,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        let Some(viewers) = self.readers.get_mut(object) else {
            return;
        };
        if !viewers.remove(viewer) {
            return;
        }
        if viewers.is_empty() {
            self.readers.remove(object);
        }
        self.each_shown(object, viewer, false, rule, out, work);
    }

    /// The relations are followed to `position`: give each viewer the rows it
    /// may read that the move shows, and take those it hides.
    pub fn follow(
        &mut self,
        position: u64,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        let before = self.followed.replace(position);
        let crossed: Vec<(Atom, Atom)> = match before {
            Some(was) if was == position => return,
            Some(was) => self
                .by_position
                .range((
                    Bound::Excluded(i128::from(was.min(position))),
                    Bound::Included(i128::from(was.max(position))),
                ))
                .flat_map(|(_, rows)| rows.iter().cloned())
                .collect(),
            None => self
                .by_position
                .range((Bound::Excluded(i128::from(position)), Bound::Unbounded))
                .flat_map(|(_, rows)| rows.iter().cloned())
                .collect(),
        };
        let shows = before.is_some_and(|was| was < position);
        for (object, key) in crossed {
            if let Some(held) = self.rows.get(&object).and_then(|rows| rows.get(&key)) {
                work.count_read(1);
                self.give(&object, &held.row, shows, rule, out, work);
            }
        }
    }

    /// Give `row`, of `object`, to each viewer that may read it, or take it
    /// from each.
    fn give(
        &self,
        object: &Atom,
        row: &Atom,
        insert: bool,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        if let Some(viewers) = self.readers.get(object) {
            for viewer in viewers {
                work.count_read(1);
                put(lift(viewer, row), insert, rule, out);
            }
        }
    }

    /// Give each row of `object` that is shown to `viewer`, or take each.
    fn each_shown(
        &self,
        object: &Atom,
        viewer: &Atom,
        insert: bool,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        if let Some(rows) = self.rows.get(object) {
            for held in rows.values() {
                work.count_read(1);
                if self.shown(held.at) {
                    put(lift(viewer, &held.row), insert, rule, out);
                }
            }
        }
    }

    fn unplace(&mut self, at: i128, object: &Atom, key: &Atom) {
        if let Some(rows) = self.by_position.get_mut(&at) {
            rows.remove(&(object.clone(), key.clone()));
            if rows.is_empty() {
                self.by_position.remove(&at);
            }
        }
    }
}

/// Write the lifted row `lifted` to `out`, coming where `insert`, leaving
/// where not.
fn put(lifted: Atom, insert: bool, rule: &FilterRule<'_>, out: &mut Changes) {
    let key = (rule.key)(&lifted);
    if insert {
        out.insert(key, lifted);
    } else {
        out.remove(key, lifted);
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, FilterRule};
    use crate::view_maintenance::{Atom, Changes, Update, ViewWork};
    use alloc::vec;
    use alloc::vec::Vec;

    // A row `[[key, [project, at]]]`, read by the viewers of its project; the
    // filter gives `[viewer, [key, [project, at]]]`, keyed by viewer and key.

    fn object(row: &Atom) -> Atom {
        row.at(&[0, 1, 0]).clone()
    }

    fn at(row: &Atom) -> i128 {
        row.at(&[0, 1, 1]).as_integer()
    }

    fn key(row: &Atom) -> Atom {
        Atom::record([row.part(0).clone(), row.at(&[1, 0]).clone()])
    }

    fn task(key: i128, project: i128, at: i128) -> Update {
        Update {
            key: Atom::Integer(key),
            old: None,
            new: Some(Atom::record([Atom::record([
                Atom::Integer(key),
                Atom::record([Atom::Integer(project), Atom::Integer(at)]),
            ])])),
        }
    }

    fn viewers(updates: &[Update]) -> Vec<(i128, bool)> {
        updates
            .iter()
            .map(|update| {
                let row = update.new.as_ref().or(update.old.as_ref()).unwrap();
                (row.part(0).as_integer(), update.new.is_some())
            })
            .collect()
    }

    #[test]
    fn a_row_reaches_the_viewers_of_its_object_and_no_other() {
        let rule = FilterRule {
            object: &object,
            at: None,
            key: &key,
        };
        let mut filter = Filter::new();
        let mut work = ViewWork::default();
        let mut out = Changes::new();
        filter.grant(
            Atom::Integer(10),
            Atom::Integer(7),
            &rule,
            &mut out,
            &mut work,
        );
        filter.rows(
            vec![task(1, 10, 0), task(2, 11, 0)],
            &rule,
            &mut out,
            &mut work,
        );
        assert_eq!(viewers(&out.into_updates(&mut work)), vec![(7, true)]);
        // A second viewer granted project 11 is given its one task.
        let mut out = Changes::new();
        filter.grant(
            Atom::Integer(11),
            Atom::Integer(8),
            &rule,
            &mut out,
            &mut work,
        );
        assert_eq!(viewers(&out.into_updates(&mut work)), vec![(8, true)]);
        // The first loses project 10, and its task with it.
        let mut out = Changes::new();
        filter.revoke(
            &Atom::Integer(10),
            &Atom::Integer(7),
            &rule,
            &mut out,
            &mut work,
        );
        assert_eq!(viewers(&out.into_updates(&mut work)), vec![(7, false)]);
    }

    #[test]
    fn a_row_written_past_the_position_followed_waits_for_it() {
        let rule = FilterRule {
            object: &object,
            at: Some(&at),
            key: &key,
        };
        let mut filter = Filter::new();
        let mut work = ViewWork::default();
        let mut out = Changes::new();
        filter.follow(5, &rule, &mut out, &mut work);
        filter.grant(
            Atom::Integer(10),
            Atom::Integer(7),
            &rule,
            &mut out,
            &mut work,
        );
        filter.rows(
            vec![task(1, 10, 5), task(2, 10, 9)],
            &rule,
            &mut out,
            &mut work,
        );
        // The task written at 9 is not shown at 5.
        assert_eq!(viewers(&out.into_updates(&mut work)), vec![(7, true)]);
        let mut out = Changes::new();
        filter.follow(9, &rule, &mut out, &mut work);
        let shown = out.into_updates(&mut work);
        assert_eq!(viewers(&shown), vec![(7, true)]);
        assert_eq!(
            *shown[0].new.as_ref().unwrap().at(&[1, 0]),
            Atom::Integer(2)
        );
    }
}
