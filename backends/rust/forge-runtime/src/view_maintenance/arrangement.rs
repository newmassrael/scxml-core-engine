// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The arrangement a view read by pages keeps (docs/adr/0194, D5): its rows of
//! every binding, uncut, in one ordered index of counted nodes
//! ([`super::ranked`]).
//!
//! A row's place is its viewer, where the view has one, then its lookups'
//! columns, then its seek key, so the rows of a binding stand together and a
//! seek bound keeps one run of them (D2). Each of these is a column of the row
//! ([`OrderKey`]), so the row is held alone and compared by them: a place kept
//! beside it would say again what it holds. A read finds where that run begins
//! and where it ends, each by one descent, and where the page begins by one
//! more: the count between the first two is `total`, and no row between the
//! run's first and the page's is read. The ends are of the binding, whose first
//! column is the viewer, so neither the rows nor the count of a page tells of
//! another viewer's rows, or of another binding's.
//!
//! Where the plan keeps the rows every viewer may read once, under the viewer that
//! is everyone (docs/adr/0194, the amendment of 2026-12-27, A3), a read finds two
//! runs in the same way, its viewer's and everyone's, which have no row in common
//! and one order. The page is the first rows of their merge, and `total` the sum of
//! the two counts.

use alloc::vec::Vec;
use core::cmp::Ordering;

use sce_portable_bytes::compare::list;
use sce_portable_bytes::ListStorage;

use super::atom::Atom;
use super::cut::{by_value, Term};
use super::delta::{Changes, Update};
use super::ranked::Ranked;
use super::work::ViewWork;

/// One key of the order of an arrangement: the column of its rows that holds it,
/// the first being 0, whether it is descending, and whether an absent value stands
/// first, `descending` applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderKey {
    pub column: usize,
    pub descending: bool,
    pub absent_first: bool,
}

impl OrderKey {
    /// How `row` stands to the value `value` of this key.
    fn stands(&self, row: &Atom, value: &Atom) -> Ordering {
        by_value(
            row.part(self.column),
            value,
            self.descending,
            self.absent_first,
        )
    }
}

/// How the row `a` stands to the row `b` by `keys`, the first key first.
pub(super) fn by_keys(keys: &[OrderKey], a: &Atom, b: &Atom) -> Ordering {
    list(keys.len(), keys.len(), |at| {
        keys[at].stands(a, b.part(keys[at].column))
    })
}

/// The comparison of a seek bound, the column on its left (docs/adr/0194, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekOp {
    Lt,
    Le,
    Gt,
    Ge,
}

/// A seek bound of a read: the rows whose seek column stands to a value as an
/// operator says.
#[derive(Debug, Clone)]
struct Seek {
    op: SeekOp,
    /// The keys of the order after the binding's and before the seek column,
    /// each fixed by a lookup, so one value of the whole binding.
    before: Vec<Term>,
    value: Term,
}

impl Seek {
    /// Whether the bound says where its rows begin in the order, or where they
    /// end, and whether that end is past the rows of the value itself.
    fn end(&self) -> (Side, Reach) {
        let (side, reach) = match self.op {
            SeekOp::Lt => (Side::End, Reach::Before),
            SeekOp::Le => (Side::End, Reach::Past),
            SeekOp::Gt => (Side::Start, Reach::Past),
            SeekOp::Ge => (Side::Start, Reach::Before),
        };
        if !self.value.is_descending() {
            return (side, reach);
        }
        // Read backwards, the rows below a value are those after it.
        match side {
            Side::Start => (Side::End, reach.other()),
            Side::End => (Side::Start, reach.other()),
        }
    }
}

/// An end of a run of rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Start,
    End,
}

/// Whether a descent stops before the rows that begin with the keys it seeks, or
/// past them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    Before,
    Past,
}

impl Reach {
    fn other(self) -> Self {
        match self {
            Self::Before => Self::Past,
            Self::Past => Self::Before,
        }
    }
}

/// What a read of a page asks (docs/adr/0194, D4): the values of the columns a
/// binding fixes, its seek bounds, the seek key it is read after, and how many
/// rows it may show.
#[derive(Debug, Clone)]
pub struct Asked {
    binding: Vec<Term>,
    seeks: Vec<Seek>,
    after: Option<Vec<Term>>,
    limit: usize,
    everyone: bool,
    withheld: bool,
}

impl Asked {
    /// The first page of at most `limit` rows of the binding whose columns hold
    /// the values `binding`, the viewer first where the view has one.
    pub fn first(binding: impl IntoIterator<Item = Term>, limit: usize) -> Self {
        Self {
            binding: binding.into_iter().collect(),
            seeks: Vec::new(),
            after: None,
            limit,
            everyone: false,
            withheld: false,
        }
    }

    /// Of the rows `column op value` holds of as well, the column the first of the
    /// order after the binding's and after those of `before`, which lookups fix.
    pub fn seek(mut self, op: SeekOp, before: impl IntoIterator<Item = Term>, value: Term) -> Self {
        self.seeks.push(Seek {
            op,
            before: before.into_iter().collect(),
            value,
        });
        self
    }

    /// The page after the row whose seek key is `key`, every key of the order after
    /// the binding's.
    pub fn after(mut self, key: impl IntoIterator<Item = Term>) -> Self {
        self.after = Some(key.into_iter().collect());
        self
    }

    /// Of the rows everyone may read as well, which stand under the absent viewer.
    pub fn and_everyones(mut self) -> Self {
        self.everyone = true;
        self
    }

    /// Of no row unless `named`, whether the viewer may name the value a parameter is
    /// read with (docs/adr/0194, the amendment of 2026-12-27, A4). The same descents
    /// are made and counted, so the page is that of a value nothing is of, in what it
    /// says and in what it costs.
    pub fn where_named(mut self, named: bool) -> Self {
        self.withheld |= !named;
        self
    }

    /// How many rows the read may show.
    pub(super) fn limit(&self) -> usize {
        if self.withheld {
            0
        } else {
            self.limit
        }
    }
}

/// What a read of a view by pages takes and gives (docs/adr/0194, D4), the types of
/// the view's own documents, which the circuit names over the storage `S` its
/// reader keeps them in: a machine that holds the circuit writes them through it.
pub trait PagedView<S: ListStorage> {
    /// The values of the view's parameters; `()` where it declares none.
    type Params;
    /// The seek key a page is read after.
    type After;
    /// A page: its rows, the count of every row and the seek key of the next.
    type Page;
}

/// The page a read is answered with: its rows in their order, the count of
/// every row of the binding within the seek bounds, and whether one follows the
/// last row shown, whose seek key the next page is then read after.
#[derive(Debug, Clone)]
pub struct Shown<'a> {
    pub rows: Vec<&'a Atom>,
    pub total: usize,
    pub more: bool,
    /// What the read cost: one row for each descent, and the rows shown.
    pub work: ViewWork,
}

impl<'a> Shown<'a> {
    /// The page of a viewer that is not kept: no row, and a count of none.
    pub fn none() -> Self {
        Self {
            rows: Vec::new(),
            total: 0,
            more: false,
            work: ViewWork::default(),
        }
    }

    /// The row the next page is read after, the last shown; none where no row
    /// follows it, and none of a page that shows no row.
    pub fn next(&self) -> Option<&'a Atom> {
        self.rows.last().copied().filter(|_| self.more)
    }
}

/// The rows a read is of under one viewer: those of its binding within its seek
/// bounds from `start` up to `end`, and those after its seek key from `from` on.
#[derive(Debug, Clone, Copy, Default)]
struct Run {
    start: usize,
    from: usize,
    end: usize,
}

/// The rows a read is of: those of its viewer and, where it asks them, everyone's.
#[derive(Debug, Clone, Copy)]
pub(super) struct Runs {
    own: Run,
    others: Run,
}

impl Runs {
    /// The count of the rows of the binding within the seek bounds.
    fn within(&self) -> usize {
        (self.own.end - self.own.start) + (self.others.end - self.others.start)
    }

    /// The count of those not taken yet that stand after the seek key.
    pub(super) fn left(&self) -> usize {
        (self.own.end - self.own.from) + (self.others.end - self.others.from)
    }
}

/// A row as an index holds it: its columns, or what the indexes of one view share.
pub(super) trait HeldRow {
    /// The columns of the row, a record of them.
    fn columns(&self) -> &Atom;
}

impl HeldRow for Atom {
    fn columns(&self) -> &Atom {
        self
    }
}

/// The first `limit` rows of `own` and `others` in the one order `keys`, each of the
/// two in it already and no row in both, and how many of them are of `own`.
fn merged<'a, R: HeldRow>(
    keys: &[OrderKey],
    own: Vec<&'a R>,
    others: Vec<&'a R>,
    limit: usize,
) -> (Vec<&'a R>, usize) {
    let mut rows = Vec::with_capacity(limit.min(own.len() + others.len()));
    let mut of_own = 0;
    let (mut own, mut others) = (own.into_iter().peekable(), others.into_iter().peekable());
    while rows.len() < limit {
        let mine_first = match (own.peek(), others.peek()) {
            (Some(mine), Some(theirs)) => {
                by_keys(keys, mine.columns(), theirs.columns()) != Ordering::Greater
            }
            (mine, _) => mine.is_some(),
        };
        let next = if mine_first {
            own.next()
        } else {
            others.next()
        };
        let Some(next) = next else { break };
        of_own += usize::from(mine_first);
        rows.push(next);
    }
    (rows, of_own)
}

/// Rows of every binding in one order, each found by descents: the index an
/// arrangement keeps its rows in.
#[derive(Debug, Clone)]
pub(super) struct Ordered<R> {
    /// The keys of the order. The build completes them by the key of the rows
    /// (docs/adr/0151, D2), so no two rows are equal by them all.
    keys: &'static [OrderKey],
    rows: Ranked<R>,
}

impl<R: HeldRow> Ordered<R> {
    /// No row, of the order `keys`.
    pub(super) const fn new(keys: &'static [OrderKey]) -> Self {
        Self {
            keys,
            rows: Ranked::new(),
        }
    }

    /// The count of the rows of every binding.
    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether no binding has a row.
    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The rows `asked`, found by a descent to each end of them and, where they are
    /// read after a seek key, by one more; of everyone's rows as well where it asks
    /// them, by as many again.
    pub(super) fn runs_of(&self, asked: &Asked, work: &mut ViewWork) -> Runs {
        let binding: Vec<&Term> = asked.binding.iter().collect();
        let own = self.run_of(asked, binding.clone(), work);
        let others = match binding.split_first().filter(|_| asked.everyone) {
            None => Run::default(),
            Some((viewer, lookups)) => {
                let everyone = viewer.holding(Atom::Absent);
                let binding = [&everyone].into_iter().chain(lookups.iter().copied());
                self.run_of(asked, binding.collect(), work)
            }
        };
        Runs { own, others }
    }

    /// The first `count` rows of `runs` not taken yet, taken from them. Where they
    /// are of two viewers, at most as many are read again as are taken.
    pub(super) fn take_next(&self, runs: &mut Runs, count: usize, work: &mut ViewWork) -> Vec<&R> {
        let mut first = |run: &Run| {
            let rows = self
                .rows
                .run(run.from, run.from + count.min(run.end - run.from));
            work.count_read(rows.len() as u64);
            rows
        };
        let (own, others) = (first(&runs.own), first(&runs.others));
        // Two rows of one binding whose viewers, the first key, are read past.
        let behind = self.keys.get(1..).unwrap_or_default();
        let (rows, of_own) = merged(behind, own, others, count);
        runs.own.from += of_own;
        runs.others.from += rows.len() - of_own;
        rows
    }

    /// The run of the rows `asked` whose first keys are `binding`, within its seek
    /// bounds.
    fn run_of(&self, asked: &Asked, binding: Vec<&Term>, work: &mut ViewWork) -> Run {
        let mut descend = |keys: &[&Term], reach: Reach| {
            work.count_read(1);
            self.descend(keys, reach)
        };
        let (mut start, mut end): (Option<usize>, Option<usize>) = (None, None);
        for seek in &asked.seeks {
            let mut keys = binding.clone();
            keys.extend(&seek.before);
            keys.push(&seek.value);
            let (side, reach) = seek.end();
            let at = descend(&keys, reach);
            match side {
                Side::Start => start = start.max(Some(at)),
                Side::End => end = Some(end.map_or(at, |end| end.min(at))),
            }
        }
        // A bound's end is within the binding, so the binding's own is asked
        // only where no bound says it.
        let start = start.unwrap_or_else(|| descend(&binding, Reach::Before));
        // Bounds no value meets both of keep no row.
        let end = end
            .unwrap_or_else(|| descend(&binding, Reach::Past))
            .max(start);
        let from = match &asked.after {
            None => start,
            Some(after) => {
                let mut keys = binding;
                keys.extend(after);
                descend(&keys, Reach::Past).clamp(start, end)
            }
        };
        Run { start, from, end }
    }

    /// The count of the rows before those whose first keys are `values`, and of
    /// those as well where `reach` is past them.
    fn descend(&self, values: &[&Term], reach: Reach) -> usize {
        let keys = &self.keys[..values.len().min(self.keys.len())];
        self.rows.partition_point(|row| {
            let stands = list(keys.len(), values.len(), |at| {
                keys[at].stands(row.columns(), values[at].value())
            });
            match stands {
                Ordering::Less => true,
                Ordering::Equal => reach == Reach::Past,
                Ordering::Greater => false,
            }
        })
    }

    /// Where `row` stands, or would.
    fn rank(&self, row: &Atom, work: &mut ViewWork) -> usize {
        work.count_read(1);
        self.rows
            .partition_point(|held| by_keys(self.keys, held.columns(), row) == Ordering::Less)
    }

    /// The row at `rank` where it stands in the place of `row`.
    fn in_place_of(&self, rank: usize, row: &Atom) -> Option<&R> {
        self.rows
            .get(rank)
            .filter(|held| by_keys(self.keys, held.columns(), row) == Ordering::Equal)
    }

    /// `row` comes at its place, found by one descent.
    pub(super) fn put(&mut self, row: R, work: &mut ViewWork) {
        let rank = self.rank(row.columns(), work);
        self.rows.put(rank, row);
    }

    /// The row in the place of `row` leaves, found by one descent.
    pub(super) fn take(&mut self, row: &Atom, work: &mut ViewWork) -> Option<R> {
        let rank = self.rank(row, work);
        self.in_place_of(rank, row)?;
        self.rows.take(rank)
    }

    /// The row in the place of `row` gives it to `row`, found by one descent: a
    /// change of columns the order does not hold.
    pub(super) fn replace(&mut self, row: R, work: &mut ViewWork) -> Option<R> {
        let rank = self.rank(row.columns(), work);
        self.in_place_of(rank, row.columns())?;
        self.rows.replace(rank, row)
    }
}

/// The rows of every binding of a view read by pages, in the view's order.
#[derive(Debug, Clone)]
pub struct Arrangement {
    index: Ordered<Atom>,
    /// How many keys of the order a binding fixes.
    fixed: usize,
    /// How many rows of a binding its value holds, the first page: the change
    /// an arrangement gives is of them.
    first: usize,
}

impl Arrangement {
    /// No row, of the order `keys`, whose first `fixed` a binding fixes, giving the
    /// change of the `first` rows of each binding, or of every row for
    /// `usize::MAX`.
    pub const fn new(keys: &'static [OrderKey], fixed: usize, first: usize) -> Self {
        Self {
            index: Ordered::new(keys),
            fixed,
            first,
        }
    }

    /// Take in the changes `input`, `key` giving the key of a row, and give the
    /// change of the first rows of each binding.
    pub fn apply(
        &mut self,
        input: Vec<Update>,
        key: impl Fn(&Atom) -> Atom,
        work: &mut ViewWork,
    ) -> Vec<Update> {
        let mut changes = Changes::new();
        // Every row that leaves its place leaves it before one comes, since a
        // step may give the place of one row to another.
        let mut coming = Vec::new();
        for update in input {
            match (update.old, update.new) {
                (Some(old), Some(new))
                    if by_keys(self.index.keys, &old, &new) == Ordering::Equal =>
                {
                    self.replace(new, &key, &mut changes, work);
                }
                (old, new) => {
                    if let Some(old) = old {
                        self.take_out(&old, &key, &mut changes, work);
                    }
                    coming.extend(new);
                }
            }
        }
        for new in coming {
            self.put(new, &key, &mut changes, work);
        }
        changes.into_updates(work)
    }

    /// The page `asked`, found by a descent to each end of its rows and, where
    /// it is read after a seek key, by one more; of everyone's rows as well where it
    /// asks them, by as many again and at most as many rows read as it shows.
    pub fn read(&self, asked: &Asked) -> Shown<'_> {
        let mut work = ViewWork::default();
        let mut runs = self.index.runs_of(asked, &mut work);
        let rows = self.index.take_next(&mut runs, asked.limit(), &mut work);
        Shown {
            total: if asked.withheld { 0 } else { runs.within() },
            more: !rows.is_empty() && runs.left() > 0,
            rows,
            work,
        }
    }

    /// The count of the rows of every binding.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Whether no binding has a row.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The keys a binding fixes.
    fn binding(&self) -> &'static [OrderKey] {
        &self.index.keys[..self.fixed.min(self.index.keys.len())]
    }

    /// Whether `row`, at `rank`, is among the first rows of its binding, and the
    /// rank of the first row after those; every row is, and none is after them,
    /// where the arrangement gives the change of all.
    fn among_first(&self, rank: usize, row: &Atom, work: &mut ViewWork) -> Option<usize> {
        if self.first == usize::MAX {
            return Some(usize::MAX);
        }
        let start = if self.fixed == 0 {
            0
        } else {
            work.count_read(1);
            let binding = self.binding();
            self.index
                .rows
                .partition_point(|held| by_keys(binding, held, row) == Ordering::Less)
        };
        (rank - start < self.first).then(|| start.saturating_add(self.first))
    }

    /// The row at `rank` where it is of the binding of `row`.
    fn of_binding(&self, rank: usize, row: &Atom) -> Option<&Atom> {
        self.index
            .rows
            .get(rank)
            .filter(|held| by_keys(self.binding(), held, row) == Ordering::Equal)
    }

    /// The row in the place of `old` leaves; where it was among the first rows,
    /// the one after them takes a place among them.
    fn take_out(
        &mut self,
        old: &Atom,
        key: &impl Fn(&Atom) -> Atom,
        changes: &mut Changes,
        work: &mut ViewWork,
    ) {
        let rank = self.index.rank(old, work);
        if self.index.in_place_of(rank, old).is_none() {
            return;
        }
        let past = self.among_first(rank, old, work);
        let Some(left) = self.index.rows.take(rank) else {
            return;
        };
        let Some(past) = past else { return };
        changes.remove(key(&left), left);
        if past != usize::MAX {
            work.count_read(1);
            if let Some(row) = self.of_binding(past - 1, old) {
                changes.insert(key(row), row.clone());
            }
        }
    }

    /// The row `new` comes at its place; where it is among the first rows, the
    /// last of them leaves them.
    fn put(
        &mut self,
        new: Atom,
        key: &impl Fn(&Atom) -> Atom,
        changes: &mut Changes,
        work: &mut ViewWork,
    ) {
        let rank = self.index.rank(&new, work);
        let past = self.among_first(rank, &new, work);
        if let Some(past) = past {
            changes.insert(key(&new), new.clone());
            if past != usize::MAX {
                // The last of the first rows, which `new` pushes past them.
                work.count_read(1);
                if let Some(row) = self.of_binding(past - 1, &new) {
                    changes.remove(key(row), row.clone());
                }
            }
        }
        self.index.rows.put(rank, new);
    }

    /// The row at the place of `new` gives it to `new`: a change of columns the
    /// order does not hold.
    fn replace(
        &mut self,
        new: Atom,
        key: &impl Fn(&Atom) -> Atom,
        changes: &mut Changes,
        work: &mut ViewWork,
    ) {
        let rank = self.index.rank(&new, work);
        if self.index.in_place_of(rank, &new).is_none() {
            return;
        }
        let shown = self.among_first(rank, &new, work).is_some();
        let row = shown.then(|| new.clone());
        if let (Some(left), Some(row)) = (self.index.rows.replace(rank, new), row) {
            changes.remove(key(&left), left);
            changes.insert(key(&row), row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arrangement, Asked, OrderKey, SeekOp};
    use crate::view_maintenance::{Atom, Term, Update, ViewWork};
    use alloc::collections::BTreeMap;
    use alloc::vec;
    use alloc::vec::Vec;

    /// An event of a viewer: `[viewer, resource, at, id, name]`, read by its
    /// viewer and its resource, in the order of its resource, which a binding
    /// fixes, then the newest first, then of its id.
    type Event = [i128; 5];

    /// The viewer that is everyone, whose rows carry the absent one.
    const EVERYONE: i128 = -1;

    fn viewer_atom(viewer: i128) -> Atom {
        if viewer == EVERYONE {
            Atom::Absent
        } else {
            Atom::Integer(viewer)
        }
    }

    fn atom([viewer, of @ ..]: Event) -> Atom {
        Atom::record(
            [viewer_atom(viewer)]
                .into_iter()
                .chain(of.map(Atom::Integer)),
        )
    }

    fn event(row: &Atom) -> Event {
        core::array::from_fn(|at| match row.part(at) {
            Atom::Absent => EVERYONE,
            part => part.as_integer(),
        })
    }

    fn ascending(value: i128) -> Term {
        Term::new(Atom::Integer(value), false, true)
    }

    fn newest(at: i128) -> Term {
        Term::new(Atom::Integer(at), true, false)
    }

    /// The key of the order that is the column `column`, `descending` or not.
    const fn by(column: usize, descending: bool) -> OrderKey {
        OrderKey {
            column,
            descending,
            absent_first: !descending,
        }
    }

    /// The order of the events: a column twice where a lookup takes one the order
    /// names as well.
    const ORDER: &[OrderKey] = &[
        by(0, false),
        by(1, false),
        by(1, false),
        by(2, true),
        by(3, false),
    ];

    /// The key of a row: its viewer, its resource and its id.
    fn key(row: &Atom) -> Atom {
        Atom::record([0, 1, 3].map(|at| row.part(at).clone()))
    }

    fn change(old: Option<Event>, new: Option<Event>) -> Update {
        Update {
            key: old.or(new).map_or(Atom::Absent, |row| key(&atom(row))),
            old: old.map(atom),
            new: new.map(atom),
        }
    }

    /// The next number below `below` of a recorded sequence (xorshift, Marsaglia
    /// 2003).
    fn next(state: &mut u64, below: i128) -> i128 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        i128::from(*state >> 33) % below
    }

    /// The rows of the binding, by its meaning: selected, then sorted.
    fn of_binding(rows: &BTreeMap<[i128; 3], Event>, viewer: i128, resource: i128) -> Vec<Event> {
        let mut kept: Vec<Event> = rows
            .values()
            .filter(|row| row[0] == viewer && row[1] == resource)
            .copied()
            .collect();
        kept.sort_by_key(|row| (-row[2], row[3]));
        kept
    }

    fn holds(op: SeekOp, at: i128, value: i128) -> bool {
        match op {
            SeekOp::Lt => at < value,
            SeekOp::Le => at <= value,
            SeekOp::Gt => at > value,
            SeekOp::Ge => at >= value,
        }
    }

    const OPS: [SeekOp; 4] = [SeekOp::Lt, SeekOp::Le, SeekOp::Gt, SeekOp::Ge];

    #[test]
    fn a_page_is_the_rows_after_its_key_of_its_binding_and_its_bounds() {
        let mut state = 0x2545_f491_4f6c_dd1d;
        let mut arrangement = Arrangement::new(ORDER, 2, usize::MAX);
        let mut rows: BTreeMap<[i128; 3], Event> = BTreeMap::new();
        let mut work = ViewWork::default();
        let mut walked = 0;
        for name in 0..3000 {
            let key_of = [
                next(&mut state, 3),
                next(&mut state, 3),
                next(&mut state, 9),
            ];
            let old = rows.get(&key_of).copied();
            let new = (next(&mut state, 3) != 0).then(|| {
                let at = match old {
                    // A change of a column the order does not hold.
                    Some(old) if next(&mut state, 3) == 0 => old[2],
                    _ => next(&mut state, 6),
                };
                [key_of[0], key_of[1], at, key_of[2], name]
            });
            match new {
                Some(new) => rows.insert(key_of, new),
                None => rows.remove(&key_of),
            };
            let given = arrangement.apply(vec![change(old, new)], key, &mut work);
            let expected = if old == new {
                vec![]
            } else {
                vec![change(old, new)]
            };
            assert_eq!(given, expected, "the change of every row");
            assert_eq!(arrangement.len(), rows.len());

            let (viewer, resource) = (next(&mut state, 4), next(&mut state, 3));
            let bounds: Vec<(SeekOp, i128)> = (0..next(&mut state, 3))
                .map(|_| (OPS[next(&mut state, 4) as usize], next(&mut state, 7)))
                .collect();
            let after =
                (next(&mut state, 2) == 0).then(|| (next(&mut state, 7), next(&mut state, 9)));
            let limit = next(&mut state, 5) as usize;
            let mut asked = Asked::first([ascending(viewer), ascending(resource)], limit);
            for &(op, value) in &bounds {
                asked = asked.seek(op, [ascending(resource)], newest(value));
            }
            if let Some((at, id)) = after {
                asked = asked.after([ascending(resource), newest(at), ascending(id)]);
            }
            let shown = arrangement.read(&asked);
            let mut binding = of_binding(&rows, viewer, resource);
            binding.retain(|row| bounds.iter().all(|&(op, value)| holds(op, row[2], value)));
            let following: Vec<Event> = binding
                .iter()
                .filter(|row| after.is_none_or(|(at, id)| (-row[2], row[3]) > (-at, id)))
                .copied()
                .collect();
            let page = limit.min(following.len());
            let read: Vec<Event> = shown.rows.iter().map(|row| event(row)).collect();
            assert_eq!(read, following[..page], "the rows of a page");
            assert_eq!(shown.total, binding.len(), "the count of its binding");
            assert_eq!(shown.more, page > 0 && page < following.len());
            assert_eq!(
                shown.next().map(event),
                following[..page].last().copied().filter(|_| shown.more),
                "the row the next page is read after"
            );
            walked += page;
        }
        assert!(walked > 500, "the pages read {walked} rows");
    }

    /// Rows equal in every column but their key, which alone decides their order: a
    /// walk of pages reads each once whatever order they came in, and one that goes
    /// or is written again is that one and no other.
    #[test]
    fn rows_equal_in_every_column_shown_are_told_apart_by_their_key() {
        const ROWS: i128 = 40;
        let mut arrangement = Arrangement::new(ORDER, 2, usize::MAX);
        let mut work = ViewWork::default();
        let row = |id: i128, name: i128| [1, 1, 5, id, name];
        // 7 and 40 have no common divisor, so each comes once, out of order.
        let coming = (0..ROWS).map(|at| change(None, Some(row(at * 7 % ROWS, 0))));
        arrangement.apply(coming.collect(), key, &mut work);
        let walk = |arrangement: &Arrangement| {
            let mut read: Vec<Event> = Vec::new();
            loop {
                let mut asked = Asked::first([ascending(1), ascending(1)], 3);
                if let Some(last) = read.last() {
                    asked = asked.after([ascending(1), newest(last[2]), ascending(last[3])]);
                }
                let shown = arrangement.read(&asked);
                assert_eq!(shown.total, arrangement.len());
                read.extend(shown.rows.iter().map(|row| event(row)));
                if !shown.more {
                    return read;
                }
            }
        };
        let mut expected: Vec<Event> = (0..ROWS).map(|id| row(id, 0)).collect();
        assert_eq!(walk(&arrangement), expected);

        let step = vec![
            change(Some(row(17, 0)), None),
            change(Some(row(18, 0)), Some(row(18, 9))),
        ];
        assert_eq!(arrangement.apply(step, key, &mut work).len(), 2);
        expected[18][4] = 9;
        expected.remove(17);
        assert_eq!(walk(&arrangement), expected);
    }

    /// Events of a viewer or of everyone, never of both, moved from one to the other
    /// as they change: each viewer's page is that of the two together, whatever
    /// key it is read after, and its count is of each once.
    #[test]
    fn a_page_is_the_merge_of_a_viewers_rows_and_everyones() {
        let mut state = 0x0bad_cafe_0194_0a03;
        let mut arrangement = Arrangement::new(ORDER, 2, usize::MAX);
        // By the resource and the id, which one row at a time has.
        let mut rows: BTreeMap<[i128; 2], Event> = BTreeMap::new();
        let mut work = ViewWork::default();
        let (mut mixed, mut limited) = (0, 0);
        for name in 0..3000 {
            let key_of = [next(&mut state, 2), next(&mut state, 14)];
            let old = rows.get(&key_of).copied();
            let new = (next(&mut state, 5) != 0).then(|| {
                let viewer = next(&mut state, 3) + EVERYONE;
                [viewer, key_of[0], next(&mut state, 6), key_of[1], name]
            });
            match new {
                Some(new) => rows.insert(key_of, new),
                None => rows.remove(&key_of),
            };
            // A row that changes parts leaves one and comes to the other.
            let input = match (old, new) {
                (Some(was), Some(is)) if was[0] != is[0] => {
                    vec![change(None, new), change(old, None)]
                }
                _ => vec![change(old, new)],
            };
            arrangement.apply(input, key, &mut work);

            let (viewer, resource) = (next(&mut state, 2), next(&mut state, 2));
            let op = OPS[next(&mut state, 4) as usize];
            let bound = (next(&mut state, 2) == 0).then(|| next(&mut state, 7));
            let after =
                (next(&mut state, 2) == 0).then(|| (next(&mut state, 7), next(&mut state, 14)));
            let limit = next(&mut state, 6) as usize;
            let mut asked =
                Asked::first([ascending(viewer), ascending(resource)], limit).and_everyones();
            if let Some(value) = bound {
                asked = asked.seek(op, [ascending(resource)], newest(value));
            }
            if let Some((at, id)) = after {
                asked = asked.after([ascending(resource), newest(at), ascending(id)]);
            }
            let shown = arrangement.read(&asked);
            let mut binding: Vec<Event> = rows
                .values()
                .filter(|row| [viewer, EVERYONE].contains(&row[0]) && row[1] == resource)
                .filter(|row| bound.is_none_or(|value| holds(op, row[2], value)))
                .copied()
                .collect();
            binding.sort_by_key(|row| (-row[2], row[3]));
            let following: Vec<Event> = binding
                .iter()
                .filter(|row| after.is_none_or(|(at, id)| (-row[2], row[3]) > (-at, id)))
                .copied()
                .collect();
            let page = limit.min(following.len());
            let read: Vec<Event> = shown.rows.iter().map(|row| event(row)).collect();
            assert_eq!(read, following[..page], "the rows of a page");
            assert_eq!(shown.total, binding.len(), "each row counted once");
            assert_eq!(shown.more, page > 0 && page < following.len());
            // Two descents to the ends of each run and one to its key, and no row
            // read but those a page of either run alone would show.
            let descents = 2 * (2 + usize::from(after.is_some()));
            assert!(
                shown.work.read <= (descents + 2 * page) as u64,
                "{:?}",
                shown.work
            );
            mixed += usize::from(
                read.iter().any(|row| row[0] == EVERYONE)
                    && read.iter().any(|row| row[0] != EVERYONE),
            );
            limited += usize::from(shown.more);
        }
        assert!(mixed > 300, "{mixed} pages hold rows of both");
        assert!(limited > 300, "{limited} pages end before their rows do");
    }

    #[test]
    fn a_page_costs_its_rows_and_not_those_of_other_bindings() {
        let cost = |others: i128| {
            let mut arrangement = Arrangement::new(ORDER, 2, usize::MAX);
            let mut work = ViewWork::default();
            let of_others =
                (0..others).map(|id| change(None, Some([1 + id % 7, id % 5, id, id, 0])));
            let own = (0..30).map(|id| change(None, Some([4, 9, id, id, 0])));
            arrangement.apply(of_others.chain(own).collect(), key, &mut work);
            let shown = arrangement.read(
                &Asked::first([ascending(4), ascending(9)], 5)
                    .seek(SeekOp::Le, [ascending(9)], newest(25))
                    .after([ascending(9), newest(20), ascending(20)]),
            );
            assert_eq!((shown.rows.len(), shown.total, shown.more), (5, 26, true));
            let work = shown.work;
            let changed = arrangement.apply(
                vec![change(Some([4, 9, 3, 3, 0]), Some([4, 9, 60, 3, 0]))],
                key,
                &mut ViewWork::default(),
            );
            assert_eq!(changed.len(), 1);
            work
        };
        assert_eq!(cost(10_000), cost(20_000));
        // The two ends of the binding within its bound, the key read after, and
        // five rows.
        assert_eq!(cost(100).read, 8);
    }

    #[test]
    fn the_change_of_the_first_rows_of_each_binding_is_their_difference() {
        let mut state = 0x1234_5678_9abc_def1;
        for first in [1, 3] {
            let mut arrangement = Arrangement::new(ORDER, 1, first);
            let mut rows: BTreeMap<[i128; 3], Event> = BTreeMap::new();
            let mut work = ViewWork::default();
            // The first rows of each viewer, by their keys.
            let firsts = |rows: &BTreeMap<[i128; 3], Event>| -> BTreeMap<Atom, Atom> {
                (0..3)
                    .flat_map(|viewer| {
                        let mut kept: Vec<Event> = rows
                            .values()
                            .filter(|row| row[0] == viewer)
                            .copied()
                            .collect();
                        kept.sort_by_key(|row| (row[1], -row[2], row[3]));
                        kept.truncate(first);
                        kept
                    })
                    .map(|row| (key(&atom(row)), atom(row)))
                    .collect()
            };
            for name in 0..1500 {
                let before = firsts(&rows);
                // Two rows change in one step, or one twice as likely alone.
                let mut step: BTreeMap<[i128; 3], Option<Event>> = BTreeMap::new();
                for _ in 0..1 + next(&mut state, 2) {
                    let key_of = [
                        next(&mut state, 3),
                        next(&mut state, 2),
                        next(&mut state, 4),
                    ];
                    let new = (next(&mut state, 3) != 0)
                        .then(|| [key_of[0], key_of[1], next(&mut state, 5), key_of[2], name]);
                    step.insert(key_of, new);
                }
                let input = step
                    .into_iter()
                    .map(|(key_of, new)| {
                        let old = match new {
                            Some(new) => rows.insert(key_of, new),
                            None => rows.remove(&key_of),
                        };
                        change(old, new)
                    })
                    .collect();
                let given = arrangement.apply(input, key, &mut work);
                let mut held = before.clone();
                for update in &given {
                    assert_eq!(held.get(&update.key), update.old.as_ref(), "a row before");
                    match &update.new {
                        Some(row) => held.insert(update.key.clone(), row.clone()),
                        None => held.remove(&update.key),
                    };
                }
                assert_eq!(held, firsts(&rows), "the first {first} rows");
            }
        }
    }

    #[test]
    fn a_place_one_row_leaves_another_takes_in_the_same_step() {
        // Keyed by their names, which the order does not hold: each event takes
        // the place of the other.
        let name = |row: &Atom| Atom::record([row.part(4).clone()]);
        let named = |old: Option<Event>, new: Option<Event>| Update {
            key: Atom::Absent,
            old: old.map(atom),
            new: new.map(atom),
        };
        let mut arrangement = Arrangement::new(ORDER, 2, usize::MAX);
        let mut work = ViewWork::default();
        let (a, b) = ([1, 1, 5, 1, 70], [1, 1, 6, 2, 80]);
        arrangement.apply(
            vec![named(None, Some(a)), named(None, Some(b))],
            name,
            &mut work,
        );
        let (a_there, b_there) = ([1, 1, 6, 2, 70], [1, 1, 5, 1, 80]);
        arrangement.apply(
            vec![named(Some(a), Some(a_there)), named(Some(b), Some(b_there))],
            name,
            &mut work,
        );
        let shown = arrangement.read(&Asked::first([ascending(1), ascending(1)], 9));
        let read: Vec<Event> = shown.rows.iter().map(|row| event(row)).collect();
        assert_eq!(read, [a_there, b_there]);
    }
}
