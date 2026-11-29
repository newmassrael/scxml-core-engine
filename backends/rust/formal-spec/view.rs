// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a view's plan means, as Verus reads it, and T1, the theorem that the
//! plans the build makes are noninterfering (docs/adr/0151, D7).
//!
//! This file holds specification functions and lemmas, and nothing that runs.
//! The reference evaluator's file of the viewer's rules
//! (`backends/rust/view-reference/src/lifted.rs`) includes it by path under
//! `cfg(verus_only)`, and no crate depends on it. It is changed by a commit of
//! its own that names its reason (docs/adr/0115, D11).
//!
//! What it says:
//!
//! - A plan is a list of operators, each reading only operators before it
//!   ([`Shape`]): a scan of a table, the filter of a table, a join of two
//!   operators, and an operator that is a function of one viewer's rows of
//!   its input (a where, a select, a group, an order and its cut, each keyed
//!   by the viewer first, D6), whose meaning is given ([`evaluate`]'s `local`).
//! - A row is a sequence of numbers, and what an expression of the plan
//!   computes of rows is given (`on`, `outer`, `local`): T1 holds whatever
//!   they compute, since each is a function of the rows it is given.
//! - A relation of a lifted plan is a list of partitions, one per kept viewer
//!   ([`evaluate`]): a scan gives every row of its table to every viewer, a
//!   filter keeps the rows the viewer may read ([`visible_rows`]), a join meets
//!   one viewer's rows of its left side with the rows of the right side's
//!   partitions [`partners`] names, and every other operator maps each
//!   partition by itself.
//! - What a viewer may read of the contents ([`vis`]) is, for each table, the
//!   rows of it the viewer may read, in the order the table holds them.
//! - [`built`] is the rule every plan the build makes keeps: a filter reads the
//!   scan of its own table, no other operator reads a scan, and in a lifted plan
//!   every join is on equal viewers.
//! - T1 ([`lemma_t1`]): for every plan the rule admits, every operator but a
//!   scan, and every viewer, the viewer's rows there are the same over two
//!   contents whose [`vis`] of that viewer are the same. It is proved by
//!   induction on the plan, the operator's position (D7).

use vstd::prelude::*;

verus! {

/// A row: the values of its columns, as numbers.
pub type Row = Seq<int>;

/// One operator of a plan, and what it reads.
pub enum Shape {
    /// Every row of the table `table`.
    Scan { table: int },
    /// The rows of the operator `input` a viewer may read as rows of `table`.
    Filter { input: int, table: int },
    /// The rows of `left` each joined with the rows of `right` its condition
    /// holds of; `on_viewers` says it joins on equal viewers as well.
    Join { left: int, right: int, on_viewers: bool },
    /// A function of one viewer's rows of `input`.
    Local { input: int },
}

/// Whether `shape` is a scan, which carries no viewer.
pub open spec fn is_scan(shape: Shape) -> bool {
    shape is Scan
}

/// The rows of `rows` the viewer `viewer` may read as rows of the table
/// `table`, in their order.
pub open spec fn visible_rows(
    rows: Seq<Row>,
    visible: spec_fn(int, int, Row) -> bool,
    viewer: int,
    table: int,
) -> Seq<Row>
    decreases rows.len(),
{
    if rows.len() == 0 {
        rows
    } else {
        let rest = visible_rows(rows.drop_last(), visible, viewer, table);
        if visible(viewer, table, rows.last()) {
            rest.push(rows.last())
        } else {
            rest
        }
    }
}

/// What the viewer `viewer` may read of the table `table` of the contents
/// `rows`, under the visibility `visible` those contents derive: `Vis` of D7.
pub open spec fn vis(
    rows: spec_fn(int) -> Seq<Row>,
    visible: spec_fn(int, int, Row) -> bool,
    viewer: int,
    table: int,
) -> Seq<Row> {
    visible_rows(rows(table), visible, viewer, table)
}

/// Two contents the viewer `viewer` reads alike: every table's rows it may
/// read are the same.
pub open spec fn agree(
    rows: spec_fn(int) -> Seq<Row>,
    visible: spec_fn(int, int, Row) -> bool,
    other_rows: spec_fn(int) -> Seq<Row>,
    other_visible: spec_fn(int, int, Row) -> bool,
    viewer: int,
) -> bool {
    forall|table: int|
        #[trigger] vis(rows, visible, viewer, table) == vis(other_rows, other_visible, viewer, table)
}

/// The rows of `ys` the row `x` meets by the condition of the join at `at`,
/// each joined to it.
pub open spec fn meet(x: Row, ys: Seq<Row>, on: spec_fn(int, Row, Row) -> bool, at: int) -> Seq<Row>
    decreases ys.len(),
{
    if ys.len() == 0 {
        Seq::empty()
    } else {
        let rest = meet(x, ys.drop_last(), on, at);
        if on(at, x, ys.last()) {
            rest.push(x + ys.last())
        } else {
            rest
        }
    }
}

/// The join at `at` of `xs` with `ys`: each row of `xs` with every row of
/// `ys` it meets, and, for a left join (`outer`), alone where it meets none.
pub open spec fn joined(
    xs: Seq<Row>,
    ys: Seq<Row>,
    on: spec_fn(int, Row, Row) -> bool,
    at: int,
    outer: bool,
) -> Seq<Row>
    decreases xs.len(),
{
    if xs.len() == 0 {
        Seq::empty()
    } else {
        let met = meet(xs.last(), ys, on, at);
        joined(xs.drop_last(), ys, on, at, outer) + (if outer && met.len() == 0 {
            seq![xs.last()]
        } else {
            met
        })
    }
}

/// The partitions `first` up to `end` of `parts`, one after another.
pub open spec fn gather(parts: Seq<Seq<Row>>, first: int, end: int) -> Seq<Row>
    decreases end - first,
{
    if first < end {
        gather(parts, first, end - 1) + parts[end - 1]
    } else {
        Seq::empty()
    }
}

/// The partitions of a join's right side the rows of the viewer at `viewer`
/// of its left side meet, from the first up to the end: the same viewer's,
/// where the join is on equal viewers or the right side carries no viewer, and
/// every viewer's otherwise.
pub open spec fn partners(viewers: int, viewer: int, on_viewers: bool, right_carries: bool) -> (
    int,
    int,
) {
    if on_viewers || !right_carries {
        (viewer, viewer + 1)
    } else {
        (0, viewers)
    }
}

/// The relation the operator at `i` of the plan `step` gives over the contents
/// `rows`, the visibility `visible` and the kept viewers `viewers`: one
/// partition per viewer, in the order of `viewers`. `on` and `outer` are what
/// each join's condition and kind say, and `local` what each operator that
/// maps a viewer's rows computes of them.
pub open spec fn evaluate(
    step: spec_fn(int) -> Shape,
    i: int,
    rows: spec_fn(int) -> Seq<Row>,
    visible: spec_fn(int, int, Row) -> bool,
    viewers: Seq<int>,
    on: spec_fn(int, Row, Row) -> bool,
    outer: spec_fn(int) -> bool,
    local: spec_fn(int, Seq<Row>) -> Seq<Row>,
) -> Seq<Seq<Row>>
    decreases i,
{
    let count = viewers.len();
    match step(i) {
        Shape::Scan { table } => Seq::new(count, |_k: int| rows(table)),
        Shape::Filter { input, table } => if 0 <= input < i {
            let read = evaluate(step, input, rows, visible, viewers, on, outer, local);
            Seq::new(count, |k: int| visible_rows(read[k], visible, viewers[k], table))
        } else {
            Seq::new(count, |_k: int| Seq::<Row>::empty())
        },
        Shape::Join { left, right, on_viewers } => if 0 <= left < i && 0 <= right < i {
            let l = evaluate(step, left, rows, visible, viewers, on, outer, local);
            let r = evaluate(step, right, rows, visible, viewers, on, outer, local);
            let carries = !is_scan(step(right));
            Seq::new(
                count,
                |k: int|
                    joined(
                        l[k],
                        gather(
                            r,
                            partners(count as int, k, on_viewers, carries).0,
                            partners(count as int, k, on_viewers, carries).1,
                        ),
                        on,
                        i,
                        outer(i),
                    ),
            )
        } else {
            Seq::new(count, |_k: int| Seq::<Row>::empty())
        },
        Shape::Local { input } => if 0 <= input < i {
            let read = evaluate(step, input, rows, visible, viewers, on, outer, local);
            Seq::new(count, |k: int| local(i, read[k]))
        } else {
            Seq::new(count, |_k: int| Seq::<Row>::empty())
        },
    }
}

/// The rule the operator at `i` of the plan `step` keeps: it reads only
/// operators before it; a filter reads the scan of its own table; no other
/// operator reads a scan; and, where the plan is `lifted` over its viewers, a
/// join is on equal viewers (D6).
pub open spec fn admitted_at(step: spec_fn(int) -> Shape, i: int, lifted: bool) -> bool {
    match step(i) {
        Shape::Scan { .. } => true,
        Shape::Filter { input, table } => 0 <= input < i && step(input) == (Shape::Scan { table }),
        Shape::Join { left, right, on_viewers } => {
            &&& 0 <= left < i
            &&& 0 <= right < i
            &&& !is_scan(step(left))
            &&& !is_scan(step(right))
            &&& (lifted ==> on_viewers)
        },
        Shape::Local { input } => 0 <= input < i && !is_scan(step(input)),
    }
}

/// The rule every plan of `n` operators the build makes keeps (D6).
pub open spec fn built(n: int, step: spec_fn(int) -> Shape, lifted: bool) -> bool {
    forall|i: int| 0 <= i < n ==> #[trigger] admitted_at(step, i, lifted)
}

/// T1 (docs/adr/0151, D7): over two contents the viewer at `k` reads alike,
/// every operator but a scan of a lifted plan the rule admits gives that viewer
/// the same rows. Proved by induction on the operator's position: a filter
/// reads its scan, so its rows are what the viewer may read of its table; a
/// join is on equal viewers, so it meets the viewer's rows of its sides alone;
/// and every other operator is a function of the viewer's rows of its input.
pub proof fn lemma_t1(
    n: int,
    step: spec_fn(int) -> Shape,
    i: int,
    rows: spec_fn(int) -> Seq<Row>,
    visible: spec_fn(int, int, Row) -> bool,
    other_rows: spec_fn(int) -> Seq<Row>,
    other_visible: spec_fn(int, int, Row) -> bool,
    viewers: Seq<int>,
    on: spec_fn(int, Row, Row) -> bool,
    outer: spec_fn(int) -> bool,
    local: spec_fn(int, Seq<Row>) -> Seq<Row>,
    k: int,
)
    requires
        0 <= i < n,
        0 <= k < viewers.len(),
        built(n, step, true),
        !is_scan(step(i)),
        agree(rows, visible, other_rows, other_visible, viewers[k]),
    ensures
        evaluate(step, i, rows, visible, viewers, on, outer, local)[k] == evaluate(
            step,
            i,
            other_rows,
            other_visible,
            viewers,
            on,
            outer,
            local,
        )[k],
    decreases i,
{
    assert(admitted_at(step, i, true));
    match step(i) {
        Shape::Scan { .. } => {},
        Shape::Filter { input, table } => {
            let read = evaluate(step, input, rows, visible, viewers, on, outer, local);
            let other = evaluate(step, input, other_rows, other_visible, viewers, on, outer, local);
            assert(read[k] == rows(table));
            assert(other[k] == other_rows(table));
            assert(vis(rows, visible, viewers[k], table) == vis(
                other_rows,
                other_visible,
                viewers[k],
                table,
            ));
        },
        Shape::Join { left, right, on_viewers } => {
            lemma_t1(n, step, left, rows, visible, other_rows, other_visible, viewers, on, outer, local, k);
            lemma_t1(n, step, right, rows, visible, other_rows, other_visible, viewers, on, outer, local, k);
            let r = evaluate(step, right, rows, visible, viewers, on, outer, local);
            let other = evaluate(step, right, other_rows, other_visible, viewers, on, outer, local);
            assert(partners(viewers.len() as int, k, on_viewers, !is_scan(step(right))) == (k, k + 1));
            lemma_one_partition(r, k);
            lemma_one_partition(other, k);
        },
        Shape::Local { input } => {
            lemma_t1(n, step, input, rows, visible, other_rows, other_visible, viewers, on, outer, local, k);
        },
    }
}

/// The partitions from `k` up to `k + 1` are the partition at `k`.
pub proof fn lemma_one_partition(parts: Seq<Seq<Row>>, k: int)
    ensures
        gather(parts, k, k + 1) == parts[k],
{
    assert(gather(parts, k, k) == Seq::<Row>::empty());
    assert(gather(parts, k, k + 1) =~= parts[k]);
}

} // verus!
