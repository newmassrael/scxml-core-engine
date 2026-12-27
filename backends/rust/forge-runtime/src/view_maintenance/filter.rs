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
//! A viewer may be everyone, the absent value (docs/adr/0194, the amendment of
//! 2026-12-27, A3), where the plan keeps the rows every viewer may read once: the
//! rows of an object everyone may read are given to it alone, whoever else may
//! read the object, and go back to those as everyone no longer may. So a row
//! stands for everyone or for viewers, and never for both.
//!
//! A row that names the position of the relations' stream its writer read is
//! given to no viewer while that position is above the one the relations were
//! followed to; following them past it gives it as any change does (D9). Only
//! the rows that wait for a position are held by it as well, so following the
//! relations forward, as their stream is written, reads the rows it shows and no
//! other. The first position followed, and one before the last, may hide any row
//! shown, and reads them all. Where the relations are not followed, the session's
//! own facts ordered by its macrosteps, no position holds a row back and none
//! waits.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::mem;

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

impl FilterRule<'_> {
    /// The position `row` was written under, where its table names one.
    fn at(&self, row: &Atom) -> Option<i128> {
        self.at.map(|at| at(row))
    }
}

/// The state of a filter: the rows of its table by object and key, the object and
/// the key of each row that waits for its position, by that position, the viewers
/// kept that may read each object, and the position the relations were followed
/// to, where they are followed.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    rows: BTreeMap<Atom, BTreeMap<Atom, Atom>>,
    waiting: BTreeMap<i128, BTreeSet<(Atom, Atom)>>,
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

    /// No row, of a table every row of which everyone may read.
    pub fn of_everyone() -> Self {
        Self {
            readers: BTreeMap::from([(Atom::Absent, BTreeSet::from([Atom::Absent]))]),
            ..Self::default()
        }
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
                if let Some(row) = held {
                    match rule.at(&row) {
                        Some(at) if !self.shown(Some(at)) => {
                            self.waits_no_more(at, &object, &update.key);
                        }
                        _ => self.give(&object, &row, false, rule, out, work),
                    }
                }
            }
            if let Some(new) = update.new {
                let object = (rule.object)(&new);
                match rule.at(&new) {
                    Some(at) if !self.shown(Some(at)) => {
                        self.waits(at, object.clone(), update.key.clone());
                    }
                    _ => self.give(&object, &new, true, rule, out, work),
                }
                self.rows.entry(object).or_default().insert(update.key, new);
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
        let readers = self.readers.entry(object.clone()).or_default();
        if !readers.insert(viewer.clone()) {
            return;
        }
        self.move_over(&object, &viewer, true, rule, out, work);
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
        let Some(readers) = self.readers.get_mut(object) else {
            return;
        };
        if !readers.remove(viewer) {
            return;
        }
        if readers.is_empty() {
            self.readers.remove(object);
        }
        self.move_over(object, viewer, false, rule, out, work);
    }

    /// `viewer` has come among the readers of `object`, or has left them where
    /// `!comes`: give the rows of the object where they now stand, and take them
    /// from where they stood. A viewer's own coming or going moves nothing while
    /// everyone may read the object; everyone's takes the rows from every viewer
    /// that reads it, or gives them back.
    fn move_over(
        &self,
        object: &Atom,
        viewer: &Atom,
        comes: bool,
        rule: &FilterRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        let readers = self.readers.get(object);
        if viewer.is_present() {
            if !readers.is_some_and(|readers| readers.contains(&Atom::Absent)) {
                self.each_shown(object, viewer, comes, rule, out, work);
            }
            return;
        }
        let others = readers.into_iter().flatten().filter(|v| v.is_present());
        for other in others {
            self.each_shown(object, other, !comes, rule, out, work);
        }
        self.each_shown(object, viewer, comes, rule, out, work);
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
        if rule.at.is_none() {
            return;
        }
        if before.is_some_and(|was| was <= position) {
            // Every row that waited up to the position comes.
            let past = self.waiting.split_off(&(i128::from(position) + 1));
            for (object, key) in mem::replace(&mut self.waiting, past)
                .into_values()
                .flatten()
            {
                if let Some(row) = self.rows.get(&object).and_then(|rows| rows.get(&key)) {
                    work.count_read(1);
                    self.give(&object, row, true, rule, out, work);
                }
            }
            return;
        }
        // Each row shown until now and written past the position waits for it.
        let shown = |at: i128| before.is_none_or(|was| at <= i128::from(was));
        let mut hidden = Vec::new();
        for (object, rows) in &self.rows {
            for (key, row) in rows {
                work.count_read(1);
                let Some(at) = rule.at(row).filter(|at| !self.shown(Some(*at))) else {
                    continue;
                };
                if shown(at) {
                    self.give(object, row, false, rule, out, work);
                    hidden.push((at, object.clone(), key.clone()));
                }
            }
        }
        for (at, object, key) in hidden {
            self.waits(at, object, key);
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
        if let Some(readers) = self.readers.get(object) {
            for viewer in given(readers) {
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
            for row in rows.values() {
                work.count_read(1);
                if self.shown(rule.at(row)) {
                    put(lift(viewer, row), insert, rule, out);
                }
            }
        }
    }

    /// The row `key` of `object` waits for the position `at`.
    fn waits(&mut self, at: i128, object: Atom, key: Atom) {
        self.waiting.entry(at).or_default().insert((object, key));
    }

    /// The row `key` of `object`, which waited for the position `at`, has left the
    /// table.
    fn waits_no_more(&mut self, at: i128, object: &Atom, key: &Atom) {
        if let Some(rows) = self.waiting.get_mut(&at) {
            rows.remove(&(object.clone(), key.clone()));
            if rows.is_empty() {
                self.waiting.remove(&at);
            }
        }
    }
}

/// The viewers the rows of an object read by `readers` are given to: everyone
/// alone where it is one of them, and each of them where it is not.
fn given(readers: &BTreeSet<Atom>) -> impl Iterator<Item = &Atom> {
    let everyone = readers.get(&Atom::Absent);
    let each = everyone.is_none().then_some(readers);
    everyone.into_iter().chain(each.into_iter().flatten())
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
    use alloc::collections::BTreeSet;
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

    #[test]
    fn a_row_stands_for_everyone_or_for_viewers_and_never_for_both() {
        let rule = FilterRule {
            object: &object,
            at: None,
            key: &key,
        };
        // Everyone, before the viewers in the order of D2, as 0 here.
        let of = |updates: &[Update]| -> Vec<(i128, bool)> {
            updates
                .iter()
                .map(|update| {
                    let row = update.new.as_ref().or(update.old.as_ref()).unwrap();
                    let viewer = match row.part(0) {
                        Atom::Absent => 0,
                        viewer => viewer.as_integer(),
                    };
                    (viewer, update.new.is_some())
                })
                .collect()
        };
        let mut filter = Filter::new();
        let mut work = ViewWork::default();
        let mut step = |filter: &mut Filter, viewer: Option<i128>, comes: bool| {
            let mut out = Changes::new();
            let viewer = viewer.map_or(Atom::Absent, Atom::Integer);
            if comes {
                filter.grant(Atom::Integer(10), viewer, &rule, &mut out, &mut work);
            } else {
                filter.revoke(&Atom::Integer(10), &viewer, &rule, &mut out, &mut work);
            }
            of(&out.into_updates(&mut work))
        };
        let mut out = Changes::new();
        filter.rows(
            vec![task(1, 10, 0)],
            &rule,
            &mut out,
            &mut ViewWork::default(),
        );
        assert_eq!(step(&mut filter, Some(7), true), [(7, true)]);
        // Everyone may read it: it leaves 7, and 8 that comes is given nothing.
        assert_eq!(step(&mut filter, None, true), [(0, true), (7, false)]);
        assert!(step(&mut filter, Some(8), true).is_empty());
        assert!(step(&mut filter, Some(7), false).is_empty());
        // A row that comes meanwhile is everyone's alone.
        let mut out = Changes::new();
        filter.rows(
            vec![task(2, 10, 0)],
            &rule,
            &mut out,
            &mut ViewWork::default(),
        );
        assert_eq!(of(&out.into_updates(&mut ViewWork::default())), [(0, true)]);
        // Everyone no longer may: both rows go to who still does.
        assert_eq!(
            step(&mut filter, None, false),
            [(0, false), (0, false), (8, true), (8, true)]
        );
    }

    #[test]
    fn a_table_everyone_may_read_gives_its_rows_to_everyone() {
        let no_object = |_: &Atom| Atom::Absent;
        let rule = FilterRule {
            object: &no_object,
            at: None,
            key: &key,
        };
        let mut filter = Filter::of_everyone();
        let mut out = Changes::new();
        let mut work = ViewWork::default();
        filter.rows(vec![task(1, 10, 0)], &rule, &mut out, &mut work);
        let given = out.into_updates(&mut work);
        assert_eq!(given.len(), 1);
        assert_eq!(*given[0].new.as_ref().unwrap().part(0), Atom::Absent);
    }

    /// The rows a viewer of the project 10 is shown by what the filter gave it, taken
    /// in as its changes come, each by its key.
    #[derive(Default)]
    struct Given(BTreeSet<i128>);

    impl Given {
        fn take_in(&mut self, out: Changes, work: &mut ViewWork) {
            for update in out.into_updates(work) {
                let key_of = |row: &Atom| row.at(&[1, 0]).as_integer();
                if let Some(old) = &update.old {
                    assert!(self.0.remove(&key_of(old)), "taken and not given");
                }
                if let Some(new) = &update.new {
                    assert!(self.0.insert(key_of(new)), "given twice");
                }
            }
        }
    }

    /// Ten tasks written at the positions 0 to 9, their keys as well: whatever
    /// position the relations are followed to, and from, a viewer is shown those
    /// written up to it. Only the rows that wait are held by their position, a row
    /// that goes while it waits no longer does, and following forward reads the rows
    /// it shows alone.
    #[test]
    fn only_the_rows_that_wait_are_held_by_their_position() {
        let rule = FilterRule {
            object: &object,
            at: Some(&at),
            key: &key,
        };
        let mut filter = Filter::new();
        let mut work = ViewWork::default();
        let mut out = Changes::new();
        let viewer = Atom::Integer(7);
        filter.grant(Atom::Integer(10), viewer, &rule, &mut out, &mut work);
        filter.rows(
            (0..10).map(|key| task(key, 10, key)).collect(),
            &rule,
            &mut out,
            &mut work,
        );
        let mut given = Given::default();
        given.take_in(out, &mut work);
        assert_eq!(given.0, (0..10).collect(), "no relation is followed yet");
        assert!(filter.waiting.is_empty());
        for position in [4, 4, 7, 2, 9, 0, 3] {
            let mut out = Changes::new();
            filter.follow(position, &rule, &mut out, &mut work);
            given.take_in(out, &mut work);
            let position = i128::from(position);
            assert_eq!(given.0, (0..=position).collect());
            let waiting: Vec<i128> = filter.waiting.keys().copied().collect();
            assert_eq!(waiting, (position + 1..10).collect::<Vec<_>>());
        }

        // The task written at 5 goes while it waits, and that at 1 while it is
        // shown.
        let mut out = Changes::new();
        let gone = [1, 5].map(|key| {
            let coming = task(key, 10, key);
            Update {
                old: coming.new,
                new: None,
                key: coming.key,
            }
        });
        filter.rows(gone.into(), &rule, &mut out, &mut work);
        given.take_in(out, &mut work);
        assert_eq!(given.0, [0, 2, 3].into());
        let (mut out, mut forward) = (Changes::new(), ViewWork::default());
        filter.follow(6, &rule, &mut out, &mut forward);
        // The tasks at 4 and 6, each read once and given to one viewer.
        assert_eq!(forward.read, 4);
        given.take_in(out, &mut work);
        assert_eq!(given.0, [0, 2, 3, 4, 6].into());
    }

    /// A table that names no position has no row that waits, whatever the relations
    /// are followed to, and following them reads none of it.
    #[test]
    fn a_table_of_no_position_waits_for_none() {
        let rule = FilterRule {
            object: &object,
            at: None,
            key: &key,
        };
        let mut filter = Filter::new();
        let mut out = Changes::new();
        let mut work = ViewWork::default();
        filter.rows(vec![task(1, 10, 5)], &rule, &mut out, &mut work);
        let mut following = ViewWork::default();
        filter.follow(3, &rule, &mut out, &mut following);
        filter.follow(1, &rule, &mut out, &mut following);
        assert_eq!(following.read, 0);
        assert!(filter.waiting.is_empty());
    }
}
