// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A join of two relations, inner or left (docs/adr/0151, D1 and D4).
//!
//! Each side's rows are held indexed by the values the join's condition
//! equates with the other side's (an arrangement, McSherry et al. 2020): a
//! change of one side reads the rows of the other side's index it meets, and
//! the condition, whole, decides each pair, so its work is its delta and the
//! rows that match it (D4). A condition that equates nothing indexes every row
//! under one value, and a change then reads the other side whole, as the
//! condition asks.
//!
//! A left join keeps a left row no right row meets, its right side absent: each
//! left row counts the right rows it meets, and the row with its right side
//! absent comes and goes as that count leaves and reaches zero.
//!
//! A step that changes both sides, a join of a table with itself, takes the
//! left side's changes against the right side before the step and then the
//! right side's against the left side after it, which is the join's delta,
//! `dL x R + L' x dR`.
//!
//! A join of a plan lifted over its viewers ([`Join::lifted`]) meets two rows
//! that each carry their viewer as their first part, indexed by it first, so
//! it meets the rows of one viewer with that viewer's alone (docs/adr/0151,
//! D6); the joined row carries the viewer once, the left row's.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::iter;

use super::atom::Atom;
use super::delta::{Changes, Update};
use super::work::ViewWork;

/// What a join's plan prints for it: the values a row of each side is indexed
/// by, the condition over a joined row, and the key of a joined row.
pub struct JoinRule<'r> {
    /// The values of a left row its condition equates with a right row's.
    pub left_on: &'r dyn Fn(&Atom) -> Atom,
    /// The values of a right row its condition equates with a left row's, in
    /// the same order.
    pub right_on: &'r dyn Fn(&Atom) -> Atom,
    /// The condition, whole, over a joined row.
    pub on: &'r dyn Fn(&Atom) -> bool,
    /// The key of a joined row (D2).
    pub key: &'r dyn Fn(&Atom) -> Atom,
}

/// A left row, and the count of the right rows it meets.
#[derive(Debug, Clone)]
struct Met {
    row: Atom,
    met: u64,
}

/// The state of a join: each side's rows, by the values its condition equates
/// and then by their key.
#[derive(Debug, Clone)]
pub struct Join {
    outer: bool,
    right_aliases: usize,
    /// The parts of a right row the joined row does not repeat: its viewer,
    /// in a lifted plan.
    right_skip: usize,
    left: BTreeMap<Atom, BTreeMap<Atom, Met>>,
    right: BTreeMap<Atom, BTreeMap<Atom, Atom>>,
}

/// The row of a join of `left` and `right`: the left row's parts, and the
/// right row's after its first `right_skip` beside them, each of its
/// `right_aliases` aliases absent where the right row is.
fn joined(left: &Atom, right: Option<&Atom>, right_aliases: usize, right_skip: usize) -> Atom {
    let mut parts = left.parts().to_vec();
    match right {
        Some(right) => parts.extend(right.parts().iter().skip(right_skip).cloned()),
        None => parts.extend(iter::repeat_n(Atom::Absent, right_aliases)),
    }
    Atom::Record(parts)
}

impl Join {
    /// An empty join, a left join where `outer`, whose right rows hold
    /// `right_aliases` aliases.
    pub fn new(outer: bool, right_aliases: usize) -> Self {
        Self {
            outer,
            right_aliases,
            right_skip: 0,
            left: BTreeMap::new(),
            right: BTreeMap::new(),
        }
    }

    /// An empty join of a plan lifted over its viewers: each side's rows carry
    /// their viewer first, which the joined row holds once.
    pub fn lifted(outer: bool, right_aliases: usize) -> Self {
        Self {
            right_skip: 1,
            ..Self::new(outer, right_aliases)
        }
    }

    /// The joined row of `left` and `right`.
    fn row(&self, left: &Atom, right: Option<&Atom>) -> Atom {
        joined(left, right, self.right_aliases, self.right_skip)
    }

    /// Take in the changes `input` of the left side, against the right side as
    /// it is, and write the joined rows that change to `out`.
    pub fn left(
        &mut self,
        input: Vec<Update>,
        rule: &JoinRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        for update in input {
            if let Some(old) = update.old {
                let on = (rule.left_on)(&old);
                let mut met = 0;
                if let Some(rows) = self.left.get_mut(&on) {
                    met = rows.remove(&update.key).map_or(0, |held| held.met);
                    if rows.is_empty() {
                        self.left.remove(&on);
                    }
                }
                work.count_read(1);
                if let Some(rights) = self.right.get(&on) {
                    for right in rights.values() {
                        work.count_read(1);
                        let row = self.row(&old, Some(right));
                        if (rule.on)(&row) {
                            out.remove((rule.key)(&row), row);
                        }
                    }
                }
                if self.outer && met == 0 {
                    let row = self.row(&old, None);
                    out.remove((rule.key)(&row), row);
                }
            }
            if let Some(new) = update.new {
                let on = (rule.left_on)(&new);
                let mut met = 0;
                if let Some(rights) = self.right.get(&on) {
                    for right in rights.values() {
                        work.count_read(1);
                        let row = self.row(&new, Some(right));
                        if (rule.on)(&row) {
                            met += 1;
                            out.insert((rule.key)(&row), row);
                        }
                    }
                }
                if self.outer && met == 0 {
                    let row = self.row(&new, None);
                    out.insert((rule.key)(&row), row);
                }
                self.left
                    .entry(on)
                    .or_default()
                    .insert(update.key, Met { row: new, met });
            }
        }
    }

    /// Take in the changes `input` of the right side, against the left side as
    /// it is, and write the joined rows that change to `out`.
    pub fn right(
        &mut self,
        input: Vec<Update>,
        rule: &JoinRule<'_>,
        out: &mut Changes,
        work: &mut ViewWork,
    ) {
        let (right_aliases, right_skip) = (self.right_aliases, self.right_skip);
        for update in input {
            if let Some(old) = update.old {
                let on = (rule.right_on)(&old);
                if let Some(rows) = self.right.get_mut(&on) {
                    rows.remove(&update.key);
                    if rows.is_empty() {
                        self.right.remove(&on);
                    }
                }
                work.count_read(1);
                if let Some(lefts) = self.left.get_mut(&on) {
                    for left in lefts.values_mut() {
                        work.count_read(1);
                        let row = joined(&left.row, Some(&old), right_aliases, right_skip);
                        if (rule.on)(&row) {
                            out.remove((rule.key)(&row), row);
                            left.met -= 1;
                            if self.outer && left.met == 0 {
                                let alone = joined(&left.row, None, right_aliases, right_skip);
                                out.insert((rule.key)(&alone), alone);
                            }
                        }
                    }
                }
            }
            if let Some(new) = update.new {
                let on = (rule.right_on)(&new);
                if let Some(lefts) = self.left.get_mut(&on) {
                    for left in lefts.values_mut() {
                        work.count_read(1);
                        let row = joined(&left.row, Some(&new), right_aliases, right_skip);
                        if (rule.on)(&row) {
                            if self.outer && left.met == 0 {
                                let alone = joined(&left.row, None, right_aliases, right_skip);
                                out.remove((rule.key)(&alone), alone);
                            }
                            left.met += 1;
                            out.insert((rule.key)(&row), row);
                        }
                    }
                }
                self.right.entry(on).or_default().insert(update.key, new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Join, JoinRule};
    use crate::view_maintenance::{Atom, Changes, Update, ViewWork};
    use alloc::vec;
    use alloc::vec::Vec;

    // A left row `[[key, project]]`, a right row `[[key]]`: joined on
    // `left.project === right.key`, keyed by the left key, as a join on the
    // right side's key is. Each part of the rule is a function of its own.

    /// The left side's join value, its project.
    fn left_on(row: &Atom) -> Atom {
        Atom::record([row.at(&[0, 1]).clone()])
    }

    /// The right side's join value, its key.
    fn right_on(row: &Atom) -> Atom {
        Atom::record([row.at(&[0, 0]).clone()])
    }

    /// Whether a joined row's left project is its right key.
    fn on(row: &Atom) -> bool {
        row.at(&[0, 1]) == row.at(&[1, 0])
    }

    /// A joined row's key, its left key.
    fn key(row: &Atom) -> Atom {
        Atom::record([row.at(&[0, 0]).clone()])
    }

    fn task(key: i128, project: i128) -> Update {
        Update {
            key: Atom::Integer(key),
            old: None,
            new: Some(Atom::record([Atom::record([
                Atom::Integer(key),
                Atom::Integer(project),
            ])])),
        }
    }

    fn project(key: i128, there: bool) -> Update {
        let row = Atom::record([Atom::record([Atom::Integer(key)])]);
        Update {
            key: Atom::Integer(key),
            old: (!there).then(|| row.clone()),
            new: there.then_some(row),
        }
    }

    #[test]
    fn a_left_row_no_right_row_meets_is_kept_with_its_right_side_absent() {
        let rule = JoinRule {
            left_on: &left_on,
            right_on: &right_on,
            on: &on,
            key: &key,
        };
        let mut join = Join::new(true, 1);
        let mut work = ViewWork::default();
        let step = |join: &mut Join, left: Vec<Update>, right: Vec<Update>, work: &mut ViewWork| {
            let mut out = Changes::new();
            join.left(left, &rule, &mut out, work);
            join.right(right, &rule, &mut out, work);
            out.into_updates(work)
        };
        let alone = step(&mut join, vec![task(1, 10)], Vec::new(), &mut work);
        assert_eq!(alone.len(), 1);
        assert_eq!(*alone[0].new.as_ref().unwrap().part(1), Atom::Absent);
        // The project comes: the row with its right side absent becomes the
        // row with the project, under the same key.
        let met = step(&mut join, Vec::new(), vec![project(10, true)], &mut work);
        assert_eq!(met.len(), 1);
        assert_eq!(*met[0].old.as_ref().unwrap().part(1), Atom::Absent);
        assert_eq!(*met[0].new.as_ref().unwrap().at(&[1, 0]), Atom::Integer(10));
        // It goes again, and the task is alone again.
        let gone = step(&mut join, Vec::new(), vec![project(10, false)], &mut work);
        assert_eq!(gone.len(), 1);
        assert_eq!(*gone[0].new.as_ref().unwrap().part(1), Atom::Absent);
    }

    #[test]
    fn an_inner_join_reads_only_the_rows_its_change_meets() {
        let rule = JoinRule {
            left_on: &left_on,
            right_on: &right_on,
            on: &on,
            key: &key,
        };
        let mut join = Join::new(false, 1);
        let mut work = ViewWork::default();
        let mut out = Changes::new();
        join.right(
            (0..100).map(|p| project(p, true)).collect(),
            &rule,
            &mut out,
            &mut work,
        );
        join.left(
            (0..1000).map(|t| task(t, t % 100)).collect(),
            &rule,
            &mut out,
            &mut work,
        );
        assert_eq!(out.into_updates(&mut work).len(), 1000);
        let before = work;
        let mut out = Changes::new();
        join.left(vec![task(5000, 7)], &rule, &mut out, &mut work);
        assert_eq!(out.into_updates(&mut work).len(), 1);
        // One row of the right side meets it, and one joined row is written.
        assert_eq!(work.since(before).read, 1);
        assert_eq!(work.since(before).written, 1);
    }
}
