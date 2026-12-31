// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The arrangement a view searched by the members of a JSON object keeps
//! (docs/adr/0194, the amendment of 2026-12-31, B3): its rows of every binding in the
//! order of the view, as [`super::Arrangement`] keeps them, and beside them, for each
//! member that some row's object has, the rows that have it, in the same order.
//!
//! Each of these lists is an ordered, counted index like the first, so where the rows
//! of one member in one binding begin and end, and so how many they are, is found by
//! descents and before a row of them is read. A row is held once and its lists share
//! it; the text of a member is held once and the rows that have it share that. A row
//! keeps which members it has and not the object, so whether it has the others a read
//! asks for is read from the row.
//!
//! A read takes the shortest of the lists of the members it asks for, and looks at its
//! rows from the seek key on, until it has shown as many as it may or looked at as
//! many as it may (B2). So a page may show fewer rows than were asked for and a row
//! may still follow it, and the page says no count of the rows of its binding: that
//! would be the size of an intersection.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cmp::Ordering;

use sce_json_text::object::member_texts;

use super::arrangement::{by_keys, Asked, HeldRow, OrderKey, Ordered, Runs};
use super::atom::Atom;
use super::delta::Update;
use super::work::ViewWork;

/// A row of a searched arrangement: its columns, the searched object's empty, and the
/// text of each member the object has.
#[derive(Debug)]
struct Row {
    columns: Atom,
    members: Box<[Arc<str>]>,
}

impl Row {
    /// Whether the object of the row has the member whose text is `text`.
    fn has(&self, text: &str) -> bool {
        self.members.iter().any(|member| **member == *text)
    }
}

impl HeldRow for Arc<Row> {
    fn columns(&self) -> &Atom {
        &self.columns
    }
}

/// The page a read of members is answered with: its rows in their order, and the row
/// the next page is read after, the last the read looked at, where its list has a row
/// after it. That row may be none of those shown.
#[derive(Debug, Clone)]
pub struct Found<'a> {
    pub rows: Vec<&'a Atom>,
    pub next: Option<&'a Atom>,
    /// What the read cost: one row for each descent, and the rows it looked at; where
    /// everyone's rows are read beside a viewer's, at most as many again.
    pub work: ViewWork,
}

impl Found<'_> {
    /// The page of a viewer that is not kept: no row, and none after it.
    pub fn none() -> Self {
        Self {
            rows: Vec::new(),
            next: None,
            work: ViewWork::default(),
        }
    }
}

/// The rows of every binding of a view searched by the members of an object, in the
/// view's order, and the lists of its members.
#[derive(Debug, Clone)]
pub struct Searched {
    keys: &'static [OrderKey],
    /// The column of a row that holds the object, which no key of the order is.
    object: usize,
    /// Every row, the list of a read that asks for no member.
    rows: Ordered<Arc<Row>>,
    /// The rows that have a member, by its text. No list is empty.
    lists: BTreeMap<Arc<str>, Ordered<Arc<Row>>>,
}

impl Searched {
    /// No row, of the order `keys`, whose object is the column `object`.
    pub const fn new(keys: &'static [OrderKey], object: usize) -> Self {
        Self {
            keys,
            object,
            rows: Ordered::new(keys),
            lists: BTreeMap::new(),
        }
    }

    /// Take in the changes `input`, and give the change of its rows, which carry the
    /// object no longer: the two rows of a change of the object alone are equal.
    ///
    /// A row costs one descent, and one for each member it loses, gains or keeps.
    pub fn apply(&mut self, input: Vec<Update>, work: &mut ViewWork) -> Vec<Update> {
        let mut changes = Vec::with_capacity(input.len());
        // Every row that leaves its place leaves it before one comes, since a
        // step may give the place of one row to another.
        let mut coming = Vec::new();
        for mut update in input {
            if let Some(old) = &mut update.old {
                self.take_object(old);
            }
            let new = update.new.as_mut().map(|new| {
                let object = self.take_object(new);
                (new.clone(), object)
            });
            match (&update.old, new) {
                (Some(old), Some((new, object)))
                    if by_keys(self.keys, old, &new) == Ordering::Equal =>
                {
                    let row = self.row(new, &object);
                    self.replace(row, work);
                }
                (old, new) => {
                    if let Some(old) = old {
                        self.take(old, work);
                    }
                    coming.extend(new);
                }
            }
            changes.push(update);
        }
        for (new, object) in coming {
            let row = self.row(new, &object);
            self.put(row, work);
        }
        work.count_written(changes.len() as u64);
        changes
    }

    /// The page `asked` of the rows whose object has each member of the object
    /// `members`, of a read that looks at no more than `examines` rows: those of the
    /// shortest list from the seek key on, of two as short that of the member whose
    /// name is first. Each list is found by the descents of a page of any view, each
    /// made whether or not another list has no row, so what a read costs tells of no
    /// more than its lists.
    pub fn read(&self, asked: &Asked, members: &Atom, examines: usize) -> Found<'_> {
        let mut work = ViewWork::default();
        let wanted: Vec<&str> = member_texts(members.as_text()).collect();
        let mut least: Option<(&Ordered<Arc<Row>>, Runs)> = None;
        let mut lacking = false;
        if wanted.is_empty() {
            least = Some((&self.rows, self.rows.runs_of(asked, &mut work)));
        }
        for text in &wanted {
            let Some(list) = self.lists.get(*text) else {
                // No row has it, so none has them all.
                lacking = true;
                continue;
            };
            let runs = list.runs_of(asked, &mut work);
            if least
                .as_ref()
                .is_none_or(|(_, least)| runs.left() < least.left())
            {
                least = Some((list, runs));
            }
        }
        let Some((list, mut runs)) = least.filter(|_| !lacking) else {
            return Found {
                work,
                ..Found::none()
            };
        };
        let limit = asked.limit();
        let mut rows = Vec::new();
        let mut next = None;
        let mut looked = 0;
        // Each time as many rows as could all be shown, so none is taken that is not
        // looked at.
        while rows.len() < limit && looked < examines {
            let taken = list.take_next(
                &mut runs,
                (limit - rows.len()).min(examines - looked),
                &mut work,
            );
            let Some(last) = taken.last() else { break };
            next = Some(&last.columns);
            looked += taken.len();
            rows.extend(
                taken
                    .iter()
                    .filter(|row| wanted.iter().all(|text| row.has(text)))
                    .map(|row| &row.columns),
            );
        }
        Found {
            rows,
            next: next.filter(|_| runs.left() > 0),
            work,
        }
    }

    /// The count of the rows of every binding.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether no binding has a row.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The count of the members some row has, each once.
    pub fn members(&self) -> usize {
        self.lists.len()
    }

    /// The object of `row`, taken out of it.
    fn take_object(&self, row: &mut Atom) -> Atom {
        match row {
            Atom::Record(columns) => columns.get_mut(self.object).map_or(Atom::Absent, |object| {
                core::mem::replace(object, Atom::Absent)
            }),
            _ => Atom::Absent,
        }
    }

    /// The row of the columns `columns` whose object is `object`, each member's text
    /// the one its list is held by.
    fn row(&self, columns: Atom, object: &Atom) -> Arc<Row> {
        let members = member_texts(object.as_text())
            .map(|text| {
                self.lists
                    .get_key_value(text)
                    .map_or_else(|| Arc::from(text), |(held, _)| Arc::clone(held))
            })
            .collect();
        Arc::new(Row { columns, members })
    }

    /// The row `row` comes at its place, and at its place in the list of each member.
    fn put(&mut self, row: Arc<Row>, work: &mut ViewWork) {
        for member in &row.members {
            self.enter(member, &row, work);
        }
        self.rows.put(row, work);
    }

    /// The row in the place of `old` leaves, and leaves the list of each member.
    fn take(&mut self, old: &Atom, work: &mut ViewWork) {
        let Some(left) = self.rows.take(old, work) else {
            return;
        };
        for member in &left.members {
            self.leave(member, &left, work);
        }
    }

    /// The row in the place of `row` gives it to `row`: it leaves the lists of the
    /// members `row` has not, `row` enters those of the members it had not, and stands
    /// in its place in the others.
    fn replace(&mut self, row: Arc<Row>, work: &mut ViewWork) {
        let Some(left) = self.rows.replace(Arc::clone(&row), work) else {
            return;
        };
        for member in left.members.iter().filter(|member| !row.has(member)) {
            self.leave(member, &left, work);
        }
        for member in &row.members {
            if !left.has(member) {
                self.enter(member, &row, work);
            } else if let Some(list) = self.lists.get_mut(member) {
                list.replace(Arc::clone(&row), work);
            }
        }
    }

    /// `row` enters the list of the member `member`.
    fn enter(&mut self, member: &Arc<str>, row: &Arc<Row>, work: &mut ViewWork) {
        self.lists
            .entry(Arc::clone(member))
            .or_insert_with(|| Ordered::new(self.keys))
            .put(Arc::clone(row), work);
    }

    /// `row` leaves the list of the member `member`, which goes with its last row.
    fn leave(&mut self, member: &Arc<str>, row: &Arc<Row>, work: &mut ViewWork) {
        let Some(list) = self.lists.get_mut(member) else {
            return;
        };
        list.take(&row.columns, work);
        if list.is_empty() {
            self.lists.remove(member);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, Searched};
    use crate::view_maintenance::{Asked, Atom, OrderKey, SeekOp, Term, Update, ViewWork};
    use alloc::collections::BTreeMap;
    use alloc::format;
    use alloc::string::String;
    use alloc::sync::Arc;
    use alloc::vec;
    use alloc::vec::Vec;
    use sce_json_text::object::contains;

    /// An entry of a viewer: `[viewer, project, at, id, name]` and its labels, read by
    /// its viewer and its project, the newest first, then by its id.
    type Entry = ([i128; 5], String);

    /// The viewer that is everyone, whose rows carry the absent one.
    const EVERYONE: i128 = -1;

    /// The column of a row that holds the labels, between the others.
    const LABELS: usize = 3;

    const fn by(column: usize, descending: bool) -> OrderKey {
        OrderKey {
            column,
            descending,
            absent_first: !descending,
        }
    }

    const ORDER: &[OrderKey] = &[by(0, false), by(1, false), by(2, true), by(4, false)];

    fn viewer_atom(viewer: i128) -> Atom {
        if viewer == EVERYONE {
            Atom::Absent
        } else {
            Atom::Integer(viewer)
        }
    }

    fn atom(([viewer, project, at, id, name], labels): &Entry) -> Atom {
        Atom::record([
            viewer_atom(*viewer),
            Atom::Integer(*project),
            Atom::Integer(*at),
            Atom::text(labels),
            Atom::Integer(*id),
            Atom::Integer(*name),
        ])
    }

    /// The columns of a row but the labels, which it is without.
    fn shown(row: &Atom) -> [i128; 5] {
        assert!(!row.part(LABELS).is_present(), "a held row has no object");
        [0, 1, 2, 4, 5].map(|at| match row.part(at) {
            Atom::Absent => EVERYONE,
            part => part.as_integer(),
        })
    }

    fn change(old: Option<&Entry>, new: Option<&Entry>) -> Update {
        Update {
            key: old
                .or(new)
                .map_or(Atom::Absent, |entry| Atom::Integer(entry.0[3])),
            old: old.map(atom),
            new: new.map(atom),
        }
    }

    fn ascending(value: i128) -> Term {
        Term::new(Atom::Integer(value), false, true)
    }

    fn newest(at: i128) -> Term {
        Term::new(Atom::Integer(at), true, false)
    }

    /// The first page of at most `limit` rows of the viewer 1 in the project 1.
    fn asked(limit: usize) -> Asked {
        Asked::first([ascending(1), ascending(1)], limit)
    }

    fn having<'a>(kept: &'a Searched, asked: &Asked, labels: &str, examines: usize) -> Found<'a> {
        kept.read(asked, &Atom::text(labels), examines)
    }

    /// The next number below `below` of a recorded sequence (xorshift, Marsaglia
    /// 2003).
    fn next(state: &mut u64, below: i128) -> i128 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        i128::from(*state >> 33) % below
    }

    /// An object of some of three names, each with one of three values.
    fn labels(state: &mut u64) -> String {
        const VALUES: [&str; 3] = ["null", "1", r#"{"a":[1,",}"]}"#];
        let members: Vec<String> = [r#""a""#, r#""b\"""#, r#""c""#]
            .into_iter()
            .filter_map(|name| {
                let value = VALUES[next(state, 3) as usize];
                (next(state, 3) != 0).then(|| format!("{name}:{value}"))
            })
            .collect();
        format!("{{{}}}", members.join(","))
    }

    /// What a page of members means, by filters over `rows`, those of the binding after
    /// the seek key in their order, and no list kept (B2): the columns shown, the row
    /// the next page is read after, and how many rows were looked at.
    fn meant(
        rows: &[Entry],
        wanted: &str,
        limit: usize,
        examines: usize,
    ) -> (Vec<[i128; 5]>, Option<[i128; 5]>, usize) {
        let members: Vec<String> = sce_json_text::object::members(wanted)
            .map(|(name, value)| format!("{{{name}:{value}}}"))
            .collect();
        // The first of the shortest lists, which is what `min_by_key` answers.
        let list: Vec<&Entry> = members
            .iter()
            .map(|member| {
                rows.iter()
                    .filter(|row| contains(&row.1, member))
                    .collect::<Vec<_>>()
            })
            .min_by_key(Vec::len)
            .unwrap_or_else(|| rows.iter().collect());
        let mut page = Vec::new();
        let mut looked = 0;
        while looked < list.len().min(examines) && page.len() < limit {
            if contains(&list[looked].1, wanted) {
                page.push(list[looked].0);
            }
            looked += 1;
        }
        let next = (0 < looked && looked < list.len()).then(|| list[looked - 1].0);
        (page, next, looked)
    }

    #[test]
    fn a_page_of_members_is_what_its_meaning_says() {
        let mut state = 0x0194_c0de_1231_0b03;
        let mut kept = Searched::new(ORDER, LABELS);
        let mut rows: BTreeMap<i128, Entry> = BTreeMap::new();
        let mut work = ViewWork::default();
        let (mut short, mut empty, mut of_both) = (0, 0, 0);
        for name in 0..4000 {
            // Rows of several keys in one step, which take each other's places.
            let mut step = Vec::new();
            for id in [next(&mut state, 20), 20 + next(&mut state, 20)] {
                let old = rows.get(&id).cloned();
                let new = (next(&mut state, 5) != 0).then(|| {
                    let columns = match &old {
                        // A change of the labels alone, or of the name with them.
                        Some(old) if next(&mut state, 2) == 0 => {
                            let mut columns = old.0;
                            columns[4] += next(&mut state, 2);
                            columns
                        }
                        _ => [
                            next(&mut state, 3) + EVERYONE,
                            next(&mut state, 2),
                            next(&mut state, 6),
                            id,
                            name,
                        ],
                    };
                    (columns, labels(&mut state))
                });
                step.push(change(old.as_ref(), new.as_ref()));
                match new {
                    Some(new) => rows.insert(id, new),
                    None => rows.remove(&id),
                };
            }
            assert_eq!(kept.apply(step, &mut work).len(), 2);
            assert_eq!(kept.len(), rows.len());

            let (viewer, project) = (next(&mut state, 2), next(&mut state, 2));
            let everyone = next(&mut state, 2) == 0;
            let bound = (next(&mut state, 2) == 0).then(|| next(&mut state, 7));
            let after =
                (next(&mut state, 2) == 0).then(|| (next(&mut state, 7), next(&mut state, 40)));
            let (limit, examines) = (
                next(&mut state, 5) as usize,
                1 + next(&mut state, 6) as usize,
            );
            let wanted = labels(&mut state);
            let mut asked = Asked::first([ascending(viewer), ascending(project)], limit);
            if everyone {
                asked = asked.and_everyones();
            }
            if let Some(until) = bound {
                asked = asked.seek(SeekOp::Le, [], newest(until));
            }
            if let Some((at, id)) = after {
                asked = asked.after([newest(at), ascending(id)]);
            }
            let found = having(&kept, &asked, &wanted, examines);
            let mut following: Vec<Entry> = rows
                .values()
                .filter(|(row, _)| row[0] == viewer || everyone && row[0] == EVERYONE)
                .filter(|(row, _)| row[1] == project)
                .filter(|(row, _)| bound.is_none_or(|until| row[2] <= until))
                .filter(|(row, _)| after.is_none_or(|(at, id)| (-row[2], row[3]) > (-at, id)))
                .cloned()
                .collect();
            following.sort_by_key(|(row, _)| (-row[2], row[3]));
            let (page, last, looked) = meant(&following, &wanted, limit, examines);
            let read: Vec<[i128; 5]> = found.rows.iter().map(|row| shown(row)).collect();
            assert_eq!(read, page, "the rows of a page of {wanted}");
            assert_eq!(
                found.next.map(shown),
                last,
                "the row the next is read after"
            );
            // For each member asked for, or the order itself, two descents to the ends
            // of each run and one to its key; and the rows looked at, of two runs at
            // most as many again.
            let lists = sce_json_text::object::members(&wanted).count().max(1);
            let runs = 1 + usize::from(everyone);
            let descents = lists * runs * (2 + usize::from(after.is_some()));
            assert!(
                found.work.read <= (descents + runs * looked) as u64,
                "{:?}",
                found.work
            );
            short += usize::from(last.is_some() && page.len() < limit);
            empty += usize::from(last.is_some() && page.is_empty() && limit > 0);
            of_both += usize::from(
                read.iter().any(|row| row[0] == EVERYONE)
                    && read.iter().any(|row| row[0] != EVERYONE),
            );
        }
        assert!(short > 100, "{short} pages end at the rows looked at");
        assert!(empty > 30, "{empty} of them show no row");
        assert!(of_both > 30, "{of_both} pages hold rows of both");

        // A list goes with its last row, and a text with its list.
        let leaving = rows.values().map(|row| change(Some(row), None)).collect();
        kept.apply(leaving, &mut work);
        assert!(kept.is_empty());
        assert_eq!(kept.members(), 0);
    }

    /// An entry of the viewer 1 in the project 1.
    fn entry(id: i128, labels: &str) -> Entry {
        ([1, 1, id, id, 0], String::from(labels))
    }

    fn holding(entries: &[Entry]) -> Searched {
        let mut kept = Searched::new(ORDER, LABELS);
        let coming = entries.iter().map(|row| change(None, Some(row))).collect();
        kept.apply(coming, &mut ViewWork::default());
        kept
    }

    #[test]
    fn a_read_of_one_member_costs_its_rows_and_not_those_that_lack_it() {
        let cost = |others: i128| {
            let mut entries: Vec<Entry> = (0..others)
                .map(|id| entry(id, &format!(r#"{{"team":{}}}"#, id % 9)))
                .collect();
            entries.extend((others..others + 30).map(|id| entry(id, r#"{"rare":1}"#)));
            let kept = holding(&entries);
            let found = having(&kept, &asked(5), r#"{"rare":1}"#, 1000);
            assert_eq!(found.rows.len(), 5);
            assert!(found.next.is_some());
            found.work
        };
        assert_eq!(cost(10_000), cost(20_000));
        // The two ends of the member's rows, and five of them.
        assert_eq!(cost(100).read, 7);
    }

    #[test]
    fn a_read_of_two_members_looks_at_no_more_rows_than_it_may() {
        // Half the rows have one of the two, half the other, and the oldest both.
        let mut entries: Vec<Entry> = (1..=2000)
            .map(|id| {
                entry(
                    id,
                    if id % 2 == 0 {
                        r#"{"a":1}"#
                    } else {
                        r#"{"b":1}"#
                    },
                )
            })
            .collect();
        entries.push(entry(0, r#"{"a":1,"b":1}"#));
        let kept = holding(&entries);
        let found = having(&kept, &asked(20), r#"{"a":1,"b":1}"#, 100);
        assert!(found.rows.is_empty(), "none of the first hundred has both");
        // Of two lists as long the first by the name is read: the even ids.
        assert_eq!(found.next.map(shown), Some([1, 1, 1802, 1802, 0]));
        // Two ends of each list, and the rows looked at.
        assert_eq!(found.work.read, 4 + 100);

        let mut walked = 0;
        let mut reads = 0;
        let mut asked_after = asked(20);
        loop {
            let found = having(&kept, &asked_after, r#"{"a":1,"b":1}"#, 100);
            reads += 1;
            walked += found.rows.len();
            let Some(last) = found.next.map(shown) else {
                break;
            };
            asked_after = asked(20).after([newest(last[2]), ascending(last[3])]);
        }
        // 1001 rows of the list, the one with both the last.
        assert_eq!((walked, reads), (1, 11));
    }

    #[test]
    fn a_change_costs_a_descent_for_each_member_it_moves() {
        let mut kept = holding(
            &(0..5000)
                .map(|id| entry(id, r#"{"a":1,"b":2}"#))
                .collect::<Vec<_>>(),
        );
        let mut cost = |old: Option<&Entry>, new: Option<&Entry>| {
            let mut work = ViewWork::default();
            kept.apply(vec![change(old, new)], &mut work);
            assert_eq!(work.written, 1);
            work.read
        };
        let was = entry(7, r#"{"a":1,"b":2}"#);
        let is = entry(7, r#"{"a":1,"c":3,"d":4}"#);
        // Its place among all the rows, one member kept, one lost and two gained.
        assert_eq!(cost(Some(&was), Some(&is)), 1 + 1 + 1 + 2);
        let mut moved = is.clone();
        moved.0[2] = 9000;
        // It leaves and comes, among all and in each of its three lists.
        assert_eq!(cost(Some(&is), Some(&moved)), 2 + 2 * 3);
        assert_eq!(cost(Some(&moved), None), 1 + 3);
        assert_eq!(cost(None, Some(&entry(7, "{}"))), 1);
    }

    #[test]
    fn a_row_and_a_members_text_are_held_once() {
        let kept = holding(&[entry(1, r#"{"a":1,"b":2}"#), entry(2, r#"{"a":1}"#)]);
        let text = kept
            .lists
            .get_key_value(r#""a":1"#)
            .map(|(text, _)| text)
            .expect("the list of the member");
        // The list and its two rows share the text.
        assert_eq!(Arc::strong_count(text), 3);
    }

    #[test]
    fn a_read_the_viewer_may_not_make_shows_nothing_and_costs_as_much() {
        let kept = holding(&[entry(1, r#"{"a":1,"b":2}"#), entry(2, r#"{"a":1}"#)]);
        let withheld = having(&kept, &asked(5).where_named(false), r#"{"a":1,"b":2}"#, 9);
        assert!(withheld.rows.is_empty() && withheld.next.is_none());
        // As a read of a project of no row.
        let nothing = Asked::first([ascending(1), ascending(8)], 5);
        assert_eq!(
            withheld.work,
            having(&kept, &nothing, r#"{"a":1,"b":2}"#, 9).work
        );
        assert_eq!(withheld.work.read, 4);
        // Nor does a viewer that is not kept read a row.
        assert!(Found::none().rows.is_empty() && Found::none().next.is_none());
    }
}
