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
//!   induction on the plan, the operator's position (D7). It is carried over
//!   the strata of a document of relations ([`lemma_t1_over_strata`]): where
//!   the visibility is the least fixed point the relations derive by strata
//!   ([`strata`]) from the table of tuples, T1 holds of it as of every
//!   visibility, since it is one the tuples alone give.
//! - T3 ([`lemma_t3`], docs/adr/0194, D9): the selection a parameter makes of
//!   its column ([`part`]) commutes with every operator after it the rule of
//!   [`lets_pass`] admits: one that gives rows of each row, each holding the
//!   row's value of the column ([`flat`]), and a group whose by holds the
//!   column and one of whose fields gives it ([`grouped`]). So the part of the
//!   lifted plan keyed by a value is the plan with the value in place. The
//!   reference evaluator's `page.rs` includes this file as well, and its
//!   `passes` is the rule the build's check holds a plan to.
//! - T4 ([`lemma_t4`]): a walk of pages, each read after the last seek key of
//!   the one before ([`walk`]), reads keys strictly ascending across the walk,
//!   and every key in every content of the walk exactly once. It rests on the
//!   seek keys of a binding being strictly ascending, which the seek key's
//!   holding the result's key makes so ([`lemma_seek_key_tells_rows_apart`]),
//!   and on each read's limit being 1 at least. [`lemma_seek_begins_the_page`]
//!   says the descent `first_after` begins the page this specification reads.
//! - T4 of a walk of members ([`lemma_t4_of_members`], docs/adr/0194, the
//!   amendment of 2026-12-31, B5): each read looks at rows of a list of its own,
//!   as many as [`looked`] says, which is 1 at least of a list with a row
//!   ([`lemma_looked`]), and shows some of them; a row every list has is shown by
//!   one read and by no other. The reference evaluator's `looked_at` counts them.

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

/// A pair a document of relations derives (D5): the relation, the object and
/// the subject, each as a number.
pub type Pair = (int, int, int);

/// What one round of a stratum derives: given the stratum, the rows of the
/// table of tuples, the pairs the strata before it derived and the pairs the
/// stratum derived the round before, the pairs its rules derive (D5's
/// rewrites, whatever they are).
pub type Rules = spec_fn(int, Seq<Row>, Set<Pair>, Set<Pair>) -> Set<Pair>;

/// The pairs the stratum `s` derives after `m` rounds over the tuples
/// `tuples` and the pairs `below` the strata before it derived: no pair, and
/// then each round what its rules derive of the round before. A rule of `s`
/// excludes only a relation of a stratum before it (D5), so `below` holds
/// still while `s` rounds.
pub open spec fn rounds(rules: Rules, s: int, tuples: Seq<Row>, below: Set<Pair>, m: nat) -> Set<Pair>
    decreases m,
{
    if m == 0 {
        Set::empty()
    } else {
        rules(s, tuples, below, rounds(rules, s, tuples, below, (m - 1) as nat))
    }
}

/// The pairs the first `count` strata derive over the tuples `tuples`, each
/// stratum rounded `bound` times over the pairs of the strata before it: the
/// least fixed point of each stratum by strata, where `bound` is at least the
/// count of pairs a derived relation may hold (D5).
pub open spec fn strata(rules: Rules, tuples: Seq<Row>, count: nat, bound: nat) -> Set<Pair>
    decreases count,
{
    if count == 0 {
        Set::empty()
    } else {
        let below = strata(rules, tuples, (count - 1) as nat, bound);
        below.union(rounds(rules, (count - 1) as int, tuples, below, bound))
    }
}

/// The visibility the strata derive over the tuples `tuples`: a row of the
/// table `table` is visible to the viewer `viewer` where the pair of the
/// relation the table's filter names (`relation_of`), the object the row is
/// (`object_of`) and the viewer is derived.
pub open spec fn derived_visible(
    rules: Rules,
    tuples: Seq<Row>,
    count: nat,
    bound: nat,
    relation_of: spec_fn(int) -> int,
    object_of: spec_fn(int, Row) -> int,
) -> spec_fn(int, int, Row) -> bool {
    |viewer: int, table: int, row: Row|
        strata(rules, tuples, count, bound).contains(
            (relation_of(table), object_of(table, row), viewer),
        )
}

/// The visibility the strata derive reads the table of tuples alone: two
/// contents whose tables of tuples hold the same rows derive the same.
pub proof fn lemma_strata_read_the_tuples_alone(
    rules: Rules,
    rows: spec_fn(int) -> Seq<Row>,
    other_rows: spec_fn(int) -> Seq<Row>,
    tuples_table: int,
    count: nat,
    bound: nat,
    relation_of: spec_fn(int) -> int,
    object_of: spec_fn(int, Row) -> int,
)
    requires
        rows(tuples_table) == other_rows(tuples_table),
    ensures
        derived_visible(rules, rows(tuples_table), count, bound, relation_of, object_of)
            == derived_visible(rules, other_rows(tuples_table), count, bound, relation_of, object_of),
{
}

/// T1 carried over the strata (docs/adr/0151, D5 and D7, step 8 of its order):
/// where the visibility the filters of a lifted plan read is the one the
/// strata derive from the rows of the table of tuples `tuples_table`, two
/// contents the viewer at `k` reads alike, each under the visibility it
/// derives, give that viewer the same rows at every operator but a scan. T1
/// holds for every visibility a content derives, and the strata derive one of
/// the content's tuples alone ([`lemma_strata_read_the_tuples_alone`]).
pub proof fn lemma_t1_over_strata(
    n: int,
    step: spec_fn(int) -> Shape,
    i: int,
    rows: spec_fn(int) -> Seq<Row>,
    other_rows: spec_fn(int) -> Seq<Row>,
    rules: Rules,
    tuples_table: int,
    count: nat,
    bound: nat,
    relation_of: spec_fn(int) -> int,
    object_of: spec_fn(int, Row) -> int,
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
        agree(
            rows,
            derived_visible(rules, rows(tuples_table), count, bound, relation_of, object_of),
            other_rows,
            derived_visible(rules, other_rows(tuples_table), count, bound, relation_of, object_of),
            viewers[k],
        ),
    ensures
        evaluate(
            step,
            i,
            rows,
            derived_visible(rules, rows(tuples_table), count, bound, relation_of, object_of),
            viewers,
            on,
            outer,
            local,
        )[k] == evaluate(
            step,
            i,
            other_rows,
            derived_visible(rules, other_rows(tuples_table), count, bound, relation_of, object_of),
            viewers,
            on,
            outer,
            local,
        )[k],
{
    lemma_t1(
        n,
        step,
        i,
        rows,
        derived_visible(rules, rows(tuples_table), count, bound, relation_of, object_of),
        other_rows,
        derived_visible(rules, other_rows(tuples_table), count, bound, relation_of, object_of),
        viewers,
        on,
        outer,
        local,
        k,
    );
}


// docs/adr/0194: a view's parameters, which a lookup and a seek bound keep, and
// its pages.

/// What an operator after a lookup's selection is to the lookup's column, as the
/// check of a plan reads it (docs/adr/0194, D3): one that gives, of each row of
/// its input, rows that each hold the column's value where `gives` says so (a
/// filter, a join, a where, a select, an order); or a group, whose by holds the
/// column where `holds` says so and one of whose fields gives it where `gives`
/// says so.
pub enum Pass {
    Each { gives: bool },
    Group { holds: bool, gives: bool },
}

/// Whether a lookup's column passes the operator `pass` reads: T3 is of plans
/// whose every operator after the selection it lets pass.
pub open spec fn lets_pass(pass: Pass) -> bool {
    match pass {
        Pass::Each { gives } => gives,
        Pass::Group { holds, gives } => holds && gives,
    }
}

/// The rows of `rows` whose column `c` holds a value `keep` keeps, in their
/// order: the selection a lookup makes, `keep` the equality with its value, or a
/// seek bound's, `keep` its comparison (docs/adr/0194, D2).
pub open spec fn part(rows: Seq<Row>, c: int, keep: spec_fn(int) -> bool) -> Seq<Row>
    decreases rows.len(),
{
    if rows.len() == 0 {
        rows
    } else {
        let rest = part(rows.drop_last(), c, keep);
        if keep(rows.last()[c]) {
            rest.push(rows.last())
        } else {
            rest
        }
    }
}

/// The rows the operator at `i`, which gives rows of each row of its input,
/// gives of `rows`: each row's, `each(i, row)`, one after another.
pub open spec fn flat(rows: Seq<Row>, each: spec_fn(int, Row) -> Seq<Row>, i: int) -> Seq<Row>
    decreases rows.len(),
{
    if rows.len() == 0 {
        Seq::empty()
    } else {
        flat(rows.drop_last(), each, i) + each(i, rows.last())
    }
}

/// The values of the by of the group at `i` over `rows`, each once, in the
/// order of the first row of each.
pub open spec fn group_keys(rows: Seq<Row>, key_of: spec_fn(int, Row) -> Row, i: int) -> Seq<Row>
    decreases rows.len(),
{
    if rows.len() == 0 {
        Seq::empty()
    } else {
        let held = group_keys(rows.drop_last(), key_of, i);
        if held.contains(key_of(i, rows.last())) {
            held
        } else {
            held.push(key_of(i, rows.last()))
        }
    }
}

/// The rows of `rows` the group at `i` keys by `key`, in their order.
pub open spec fn members(rows: Seq<Row>, key_of: spec_fn(int, Row) -> Row, i: int, key: Row) -> Seq<Row>
    decreases rows.len(),
{
    if rows.len() == 0 {
        rows
    } else {
        let rest = members(rows.drop_last(), key_of, i, key);
        if key_of(i, rows.last()) == key {
            rest.push(rows.last())
        } else {
            rest
        }
    }
}

/// The row the group at `i` gives of the rows of each key of `keys`.
pub open spec fn outs(
    rows: Seq<Row>,
    keys: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
    i: int,
) -> Seq<Row>
    decreases keys.len(),
{
    if keys.len() == 0 {
        Seq::empty()
    } else {
        outs(rows, keys.drop_last(), key_of, give, i).push(give(i, members(rows, key_of, i, keys.last())))
    }
}

/// The rows the group at `i` gives of `rows`: one for each value of its by.
pub open spec fn grouped(
    rows: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
    i: int,
) -> Seq<Row> {
    outs(rows, group_keys(rows, key_of, i), key_of, give, i)
}

/// The rows of the first `n` operators after a lookup's selection over `rows`,
/// each of the kind `pass` names.
pub open spec fn run(
    n: int,
    pass: spec_fn(int) -> Pass,
    rows: Seq<Row>,
    each: spec_fn(int, Row) -> Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
) -> Seq<Row>
    decreases n,
{
    if n <= 0 {
        rows
    } else {
        let read = run(n - 1, pass, rows, each, key_of, give);
        match pass(n - 1) {
            Pass::Each { .. } => flat(read, each, n - 1),
            Pass::Group { .. } => grouped(read, key_of, give, n - 1),
        }
    }
}

/// What the operator at `i` does to the column, at `c` in a row of its input
/// and at `d` in a row it gives, as `pass` says it does: each row it gives of a
/// row holds the row's value of the column; and, for a group, the value at
/// `held` of a row's key is the row's value of the column, and the row it gives
/// of a key's rows holds the first's value of the column.
pub open spec fn carries_at(
    pass: Pass,
    i: int,
    c: int,
    d: int,
    held: int,
    each: spec_fn(int, Row) -> Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
) -> bool {
    match pass {
        Pass::Each { gives } => gives ==> forall|x: Row, j: int|
            0 <= j < each(i, x).len() ==> (#[trigger] each(i, x)[j])[d] == x[c],
        Pass::Group { holds, gives } => {
            &&& holds ==> forall|r: Row| (#[trigger] key_of(i, r))[held] == r[c]
            &&& gives ==> forall|ms: Seq<Row>|
                ms.len() > 0 ==> (#[trigger] give(i, ms))[d] == ms[0][c]
        },
    }
}

/// A sequence with one more value holds what it held and that value.
pub proof fn lemma_push_contains<A>(s: Seq<A>, v: A, y: A)
    ensures
        s.push(v).contains(y) == (s.contains(y) || v == y),
{
    if s.contains(y) {
        let k = choose|k: int| 0 <= k < s.len() && s[k] == y;
        assert(s.push(v)[k] == y);
        assert(s.push(v).contains(y));
    }
    if v == y {
        assert(s.push(v)[s.len() as int] == y);
        assert(s.push(v).contains(y));
    }
    if s.push(v).contains(y) {
        let k = choose|k: int| 0 <= k < s.push(v).len() && s.push(v)[k] == y;
        if k < s.len() {
            assert(s[k] == y);
            assert(s.contains(y));
        }
    }
}

/// A selection of the rows of two relations, one after the other, is the
/// selection of each, one after the other.
pub proof fn lemma_part_add(a: Seq<Row>, b: Seq<Row>, c: int, keep: spec_fn(int) -> bool)
    ensures
        part(a + b, c, keep) == part(a, c, keep) + part(b, c, keep),
    decreases b.len(),
{
    if b.len() == 0 {
        assert(a + b =~= a);
        assert(part(a, c, keep) + part(b, c, keep) =~= part(a, c, keep));
    } else {
        lemma_part_add(a, b.drop_last(), c, keep);
        assert((a + b).drop_last() =~= a + b.drop_last());
        assert((a + b).last() == b.last());
        let pa = part(a, c, keep);
        let pb = part(b.drop_last(), c, keep);
        assert((pa + pb).push(b.last()) =~= pa + pb.push(b.last()));
    }
}

/// The selection of rows that all hold `v` in the column keeps all or none.
pub proof fn lemma_part_constant(ys: Seq<Row>, c: int, v: int, keep: spec_fn(int) -> bool)
    requires
        forall|j: int| 0 <= j < ys.len() ==> (#[trigger] ys[j])[c] == v,
    ensures
        part(ys, c, keep) == if keep(v) {
            ys
        } else {
            Seq::<Row>::empty()
        },
    decreases ys.len(),
{
    if ys.len() == 0 {
        assert(ys =~= Seq::<Row>::empty());
    } else {
        let init = ys.drop_last();
        assert forall|j: int| 0 <= j < init.len() implies (#[trigger] init[j])[c] == v by {
            assert(init[j] == ys[j]);
        }
        lemma_part_constant(init, c, v, keep);
        assert(ys[ys.len() - 1][c] == v);
        assert(init.push(ys.last()) =~= ys);
    }
}

/// T3 for an operator that gives rows of each row: the selection commutes with
/// it, since each row it gives holds the value of the row it is given.
pub proof fn lemma_flat_part(
    rows: Seq<Row>,
    each: spec_fn(int, Row) -> Seq<Row>,
    i: int,
    c: int,
    d: int,
    keep: spec_fn(int) -> bool,
)
    requires
        forall|x: Row, j: int| 0 <= j < each(i, x).len() ==> (#[trigger] each(i, x)[j])[d] == x[c],
    ensures
        part(flat(rows, each, i), d, keep) == flat(part(rows, c, keep), each, i),
    decreases rows.len(),
{
    if rows.len() > 0 {
        let init = rows.drop_last();
        let x = rows.last();
        lemma_flat_part(init, each, i, c, d, keep);
        lemma_part_add(flat(init, each, i), each(i, x), d, keep);
        assert forall|j: int| 0 <= j < each(i, x).len() implies (#[trigger] each(i, x)[j])[d] == x[c] by {}
        lemma_part_constant(each(i, x), d, x[c], keep);
        let pi = part(init, c, keep);
        if keep(x[c]) {
            assert(pi.push(x).drop_last() =~= pi);
            assert(pi.push(x).last() == x);
        } else {
            assert(flat(pi, each, i) + Seq::<Row>::empty() =~= flat(pi, each, i));
        }
    }
}

/// Every row of a key's rows is keyed by it.
pub proof fn lemma_members_key(rows: Seq<Row>, key_of: spec_fn(int, Row) -> Row, i: int, key: Row)
    ensures
        forall|j: int|
            0 <= j < members(rows, key_of, i, key).len() ==> key_of(i, #[trigger] members(rows, key_of, i, key)[j]) == key,
    decreases rows.len(),
{
    if rows.len() > 0 {
        lemma_members_key(rows.drop_last(), key_of, i, key);
        let rest = members(rows.drop_last(), key_of, i, key);
        let x = rows.last();
        if key_of(i, x) == key {
            assert forall|j: int| 0 <= j < rest.push(x).len() implies key_of(i, #[trigger] rest.push(x)[j]) == key by {
                if j < rest.len() {
                    assert(rest.push(x)[j] == rest[j]);
                }
            }
        }
    }
}

/// A key the group gives has a row.
pub proof fn lemma_members_nonempty(rows: Seq<Row>, key_of: spec_fn(int, Row) -> Row, i: int, key: Row)
    requires
        group_keys(rows, key_of, i).contains(key),
    ensures
        members(rows, key_of, i, key).len() > 0,
    decreases rows.len(),
{
    if rows.len() == 0 {
        assert(!Seq::<Row>::empty().contains(key));
    } else {
        let init = rows.drop_last();
        let x = rows.last();
        let held = group_keys(init, key_of, i);
        lemma_push_contains(held, key_of(i, x), key);
        if held.contains(key) {
            lemma_members_nonempty(init, key_of, i, key);
        }
    }
}

/// A key of a group whose by holds the column, of a value the selection keeps,
/// has the same rows before and after the selection.
pub proof fn lemma_members_part(
    rows: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    i: int,
    c: int,
    held: int,
    keep: spec_fn(int) -> bool,
    key: Row,
)
    requires
        forall|r: Row| (#[trigger] key_of(i, r))[held] == r[c],
        keep(key[held]),
    ensures
        members(part(rows, c, keep), key_of, i, key) == members(rows, key_of, i, key),
    decreases rows.len(),
{
    if rows.len() > 0 {
        let init = rows.drop_last();
        let x = rows.last();
        lemma_members_part(init, key_of, i, c, held, keep, key);
        let pi = part(init, c, keep);
        assert(key_of(i, x)[held] == x[c]);
        if keep(x[c]) {
            assert(pi.push(x).drop_last() =~= pi);
            assert(pi.push(x).last() == x);
        }
    }
}

/// A selection holds a value where what it selects of holds it and keeps it.
pub proof fn lemma_part_contains(ks: Seq<Row>, h: int, keep: spec_fn(int) -> bool, y: Row)
    ensures
        part(ks, h, keep).contains(y) == (ks.contains(y) && keep(y[h])),
    decreases ks.len(),
{
    if ks.len() == 0 {
        assert(!ks.contains(y));
    } else {
        let init = ks.drop_last();
        let x = ks.last();
        lemma_part_contains(init, h, keep, y);
        assert(init.push(x) =~= ks);
        lemma_push_contains(init, x, y);
        lemma_push_contains(part(init, h, keep), x, y);
    }
}

/// The keys of a group of the selected rows are the selection of its keys, by
/// the value of the column the by holds.
pub proof fn lemma_keys_part(
    rows: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    i: int,
    c: int,
    held: int,
    keep: spec_fn(int) -> bool,
)
    requires
        forall|r: Row| (#[trigger] key_of(i, r))[held] == r[c],
    ensures
        group_keys(part(rows, c, keep), key_of, i) == part(group_keys(rows, key_of, i), held, keep),
    decreases rows.len(),
{
    if rows.len() > 0 {
        let init = rows.drop_last();
        let x = rows.last();
        let kx = key_of(i, x);
        lemma_keys_part(init, key_of, i, c, held, keep);
        let ks = group_keys(init, key_of, i);
        let pi = part(init, c, keep);
        assert(kx[held] == x[c]);
        lemma_part_contains(ks, held, keep, kx);
        assert(ks.push(kx).drop_last() =~= ks);
        assert(ks.push(kx).last() == kx);
        if keep(x[c]) {
            assert(pi.push(x).drop_last() =~= pi);
            assert(pi.push(x).last() == x);
        }
    }
}

/// T3 for a group's rows of keys `keys`, each a key of the group: the selection
/// of what it gives is what it gives of the selection's keys.
pub proof fn lemma_outs_part(
    rows: Seq<Row>,
    keys: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
    i: int,
    c: int,
    d: int,
    held: int,
    keep: spec_fn(int) -> bool,
)
    requires
        forall|r: Row| (#[trigger] key_of(i, r))[held] == r[c],
        forall|ms: Seq<Row>| ms.len() > 0 ==> (#[trigger] give(i, ms))[d] == ms[0][c],
        forall|j: int| 0 <= j < keys.len() ==> group_keys(rows, key_of, i).contains(#[trigger] keys[j]),
    ensures
        part(outs(rows, keys, key_of, give, i), d, keep) == outs(
            part(rows, c, keep),
            part(keys, held, keep),
            key_of,
            give,
            i,
        ),
    decreases keys.len(),
{
    if keys.len() > 0 {
        let k0 = keys.drop_last();
        let k = keys.last();
        assert forall|j: int| 0 <= j < k0.len() implies group_keys(rows, key_of, i).contains(#[trigger] k0[j]) by {
            assert(k0[j] == keys[j]);
        }
        lemma_outs_part(rows, k0, key_of, give, i, c, d, held, keep);
        assert(group_keys(rows, key_of, i).contains(keys[keys.len() - 1]));
        lemma_members_nonempty(rows, key_of, i, k);
        lemma_members_key(rows, key_of, i, k);
        let ms = members(rows, key_of, i, k);
        assert(key_of(i, ms[0]) == k);
        assert(key_of(i, ms[0])[held] == ms[0][c]);
        let o = give(i, ms);
        assert(o[d] == k[held]);
        let po = outs(rows, k0, key_of, give, i);
        assert(po.push(o).drop_last() =~= po);
        assert(po.push(o).last() == o);
        let pk = part(k0, held, keep);
        if keep(k[held]) {
            lemma_members_part(rows, key_of, i, c, held, keep, k);
            assert(pk.push(k).drop_last() =~= pk);
            assert(pk.push(k).last() == k);
        }
    }
}

/// T3 for a group whose by holds the column and one of whose fields gives it.
pub proof fn lemma_grouped_part(
    rows: Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
    i: int,
    c: int,
    d: int,
    held: int,
    keep: spec_fn(int) -> bool,
)
    requires
        forall|r: Row| (#[trigger] key_of(i, r))[held] == r[c],
        forall|ms: Seq<Row>| ms.len() > 0 ==> (#[trigger] give(i, ms))[d] == ms[0][c],
    ensures
        part(grouped(rows, key_of, give, i), d, keep) == grouped(part(rows, c, keep), key_of, give, i),
{
    let ks = group_keys(rows, key_of, i);
    assert forall|j: int| 0 <= j < ks.len() implies ks.contains(#[trigger] ks[j]) by {}
    lemma_outs_part(rows, ks, key_of, give, i, c, d, held, keep);
    lemma_keys_part(rows, key_of, i, c, held, keep);
}

/// T3 (docs/adr/0194, D9): the part of the rows of a plan the rule of
/// `lets_pass` admits, after the selection of a lookup, whose column holds a
/// value `keep` keeps, is the plan's rows over the part of its input that does:
/// the selection commutes with every operator after it, so the lifted plan
/// keyed by a value answers as the plan with the value in place. `column(i)` is
/// where the column stands in the rows the operator at `i` reads, and
/// `held(i)` where a group's key holds it. A seek bound is a selection as well,
/// of a range of the value, and commutes alike.
pub proof fn lemma_t3(
    n: int,
    pass: spec_fn(int) -> Pass,
    rows: Seq<Row>,
    each: spec_fn(int, Row) -> Seq<Row>,
    key_of: spec_fn(int, Row) -> Row,
    give: spec_fn(int, Seq<Row>) -> Row,
    column: spec_fn(int) -> int,
    held: spec_fn(int) -> int,
    keep: spec_fn(int) -> bool,
)
    requires
        0 <= n,
        forall|i: int| 0 <= i < n ==> lets_pass(#[trigger] pass(i)),
        forall|i: int|
            0 <= i < n ==> carries_at(#[trigger] pass(i), i, column(i), column(i + 1), held(i), each, key_of, give),
    ensures
        part(run(n, pass, rows, each, key_of, give), column(n), keep) == run(
            n,
            pass,
            part(rows, column(0), keep),
            each,
            key_of,
            give,
        ),
    decreases n,
{
    if n > 0 {
        let i = n - 1;
        lemma_t3(i, pass, rows, each, key_of, give, column, held, keep);
        let read = run(i, pass, rows, each, key_of, give);
        assert(lets_pass(pass(i)));
        assert(carries_at(pass(i), i, column(i), column(i + 1), held(i), each, key_of, give));
        match pass(i) {
            Pass::Each { .. } => {
                lemma_flat_part(read, each, i, column(i), column(i + 1), keep);
            },
            Pass::Group { .. } => {
                lemma_grouped_part(read, key_of, give, i, column(i), column(i + 1), held(i), keep);
            },
        }
    }
}

/// The keys of an order a page is sought by, from the first up to the end, of an
/// order whose first `fixed` keys a binding fixes, then the `written` keys the
/// document writes and the `appended` keys of the result's key the order does not
/// name (docs/adr/0194, D4).
pub open spec fn seek_range(fixed: int, written: int, appended: int) -> (int, int) {
    (fixed, fixed + written + appended)
}

/// The seek key tells apart every two rows of a binding: rows whose order keys
/// differ and agree on the keys a binding fixes differ in their seek keys, since
/// the order ends with the result's key, which no two rows share.
pub proof fn lemma_seek_key_tells_rows_apart(
    x: Seq<int>,
    y: Seq<int>,
    fixed: int,
    written: int,
    appended: int,
)
    requires
        0 <= fixed,
        0 <= written,
        0 <= appended,
        x.len() == fixed + written + appended,
        y.len() == x.len(),
        x != y,
        forall|k: int| 0 <= k < fixed ==> x[k] == y[k],
    ensures
        x.subrange(seek_range(fixed, written, appended).0, seek_range(fixed, written, appended).1)
            != y.subrange(seek_range(fixed, written, appended).0, seek_range(fixed, written, appended).1),
{
    let end = fixed + written + appended;
    if x.subrange(fixed, end) == y.subrange(fixed, end) {
        assert forall|k: int| 0 <= k < x.len() implies x[k] == y[k] by {
            if k >= fixed {
                assert(x.subrange(fixed, end)[k - fixed] == x[k]);
                assert(y.subrange(fixed, end)[k - fixed] == y[k]);
            }
        }
        assert(x =~= y);
    }
}

/// Whether the comparisons `s` of a binding's rows, in the order, with the key a
/// page is read after never go down: the rows are in the order of their seek
/// keys.
pub open spec fn ascending_cmp(s: Seq<i8>) -> bool {
    forall|i: int, j: int| 0 <= i <= j < s.len() ==> s[i] <= s[j]
}

/// Whether a page begins at `first` of rows whose comparisons with the key read
/// after are `s`: every row before it is not after the key, and every row from
/// it is.
pub open spec fn begins_after(s: Seq<i8>, first: int) -> bool {
    &&& 0 <= first <= s.len()
    &&& forall|i: int| 0 <= i < first ==> s[i] <= 0
    &&& forall|i: int| first <= i < s.len() ==> s[i] > 0
}

/// Whether the seek keys `keys` of a binding's rows are strictly ascending, as
/// a total order makes them.
pub open spec fn ascending(keys: Seq<int>) -> bool {
    forall|i: int, j: int| 0 <= i < j < keys.len() ==> keys[i] < keys[j]
}

/// Whether every value of `xs` is below every value of `ys`.
pub open spec fn below(xs: Seq<int>, ys: Seq<int>) -> bool {
    forall|a: int, b: int| 0 <= a < xs.len() && 0 <= b < ys.len() ==> xs[a] < ys[b]
}

/// The seek keys of `keys` after the key `after`, where `continues` says a page is read
/// after one, in their order.
pub open spec fn past(keys: Seq<int>, continues: bool, after: int) -> Seq<int>
    decreases keys.len(),
{
    if keys.len() == 0 {
        keys
    } else {
        let rest = past(keys.drop_last(), continues, after);
        if !continues || keys.last() > after {
            rest.push(keys.last())
        } else {
            rest
        }
    }
}

/// The rows of a page of a binding whose rows' seek keys are `keys`, read after
/// `after` where `continues` says so, `limit` the lesser of the rows asked for and
/// the result's bound: the first `limit` of those after it.
pub open spec fn page_of(keys: Seq<int>, continues: bool, after: int, limit: int) -> Seq<int> {
    let rest = past(keys, continues, after);
    rest.take(
        if limit < rest.len() {
            limit
        } else {
            rest.len() as int
        },
    )
}

/// The seek key the next page is read after, where a row follows the page: the
/// last row's.
pub open spec fn next_of(keys: Seq<int>, continues: bool, after: int, limit: int) -> (bool, int) {
    let rest = past(keys, continues, after);
    if 0 < limit < rest.len() {
        (true, rest[limit - 1])
    } else {
        (false, 0)
    }
}

/// The key the read at `j` of a walk is read after: none for the first, and the
/// next of the read before for every other, over the contents `contents(j)` of
/// each read and its limit `limits(j)`.
pub open spec fn walk_after(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, j: int) -> (
    bool,
    int,
)
    decreases j,
{
    if j <= 0 {
        (false, 0)
    } else {
        let before = walk_after(contents, limits, j - 1);
        next_of(contents(j - 1), before.0, before.1, limits(j - 1))
    }
}

/// The rows the read at `j` of a walk reads.
pub open spec fn walk_read(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, j: int) -> Seq<int> {
    page_of(contents(j), walk_after(contents, limits, j).0, walk_after(contents, limits, j).1, limits(j))
}

/// A walk of the reads `0` to `last`: each over contents in a total order, each
/// of a limit of 1 at least (a read's limit and a bound, D9), each but the last
/// with a next page, and the last without.
pub open spec fn walk(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int) -> bool {
    &&& 0 <= last
    &&& forall|j: int| 0 <= j <= last ==> ascending(#[trigger] contents(j)) && limits(j) >= 1
    &&& forall|j: int| 0 < j <= last ==> (#[trigger] walk_after(contents, limits, j)).0
    &&& !walk_after(contents, limits, last + 1).0
}

/// Every key of what is after a key is a key of `keys` after it.
pub proof fn lemma_past_from(keys: Seq<int>, continues: bool, after: int)
    ensures
        forall|k: int|
            0 <= k < past(keys, continues, after).len() ==> keys.contains(#[trigger] past(keys, continues, after)[k])
                && (!continues || past(keys, continues, after)[k] > after),
    decreases keys.len(),
{
    if keys.len() > 0 {
        let init = keys.drop_last();
        let x = keys.last();
        lemma_past_from(init, continues, after);
        let rest = past(init, continues, after);
        assert forall|k: int| 0 <= k < rest.len() implies keys.contains(#[trigger] rest[k]) && (!continues || rest[k] > after) by {
            let w = choose|w: int| 0 <= w < init.len() && init[w] == rest[k];
            assert(keys[w] == init[w]);
            assert(keys[w] == rest[k]);
        }
        if !continues || x > after {
            assert forall|k: int| 0 <= k < rest.push(x).len() implies keys.contains(#[trigger] rest.push(x)[k]) && (!continues || rest.push(x)[k] > after) by {
                if k < rest.len() {
                    assert(rest.push(x)[k] == rest[k]);
                } else {
                    assert(keys[keys.len() - 1] == rest.push(x)[k]);
                }
            }
        }
    }
}

/// A key of `keys` after the key read is among those after it.
pub proof fn lemma_past_has(keys: Seq<int>, continues: bool, after: int, u: int)
    requires
        keys.contains(u),
        !continues || u > after,
    ensures
        past(keys, continues, after).contains(u),
    decreases keys.len(),
{
    let w = choose|w: int| 0 <= w < keys.len() && keys[w] == u;
    let init = keys.drop_last();
    let x = keys.last();
    let rest = past(init, continues, after);
    if x == u {
        assert(rest.push(x)[rest.len() as int] == u);
    } else {
        assert(w < keys.len() - 1);
        assert(init[w] == u);
        lemma_past_has(init, continues, after, u);
        if !continues || x > after {
            let v = choose|v: int| 0 <= v < rest.len() && rest[v] == u;
            assert(rest.push(x)[v] == u);
        }
    }
}

/// What is after a key of keys in a total order is in that order.
pub proof fn lemma_past_ascending(keys: Seq<int>, continues: bool, after: int)
    requires
        ascending(keys),
    ensures
        ascending(past(keys, continues, after)),
    decreases keys.len(),
{
    if keys.len() > 0 {
        let init = keys.drop_last();
        let x = keys.last();
        assert forall|i: int, j: int| 0 <= i < j < init.len() implies init[i] < init[j] by {
            assert(init[i] == keys[i]);
            assert(init[j] == keys[j]);
        }
        lemma_past_ascending(init, continues, after);
        lemma_past_from(init, continues, after);
        let rest = past(init, continues, after);
        if !continues || x > after {
            assert forall|i: int, j: int| 0 <= i < j < rest.push(x).len() implies rest.push(x)[i] < rest.push(x)[j] by {
                assert(rest.push(x)[i] == rest[i]);
                if j < rest.len() {
                    assert(rest.push(x)[j] == rest[j]);
                } else {
                    let w = choose|w: int| 0 <= w < init.len() && init[w] == rest[i];
                    assert(keys[w] == init[w]);
                    assert(keys[w] < keys[keys.len() - 1]);
                }
            }
        }
    }
}

/// The page a descent begins at `first` is what is after the key read: the
/// rows from `first` on (`first_after` in `sce_view_reference::page`).
pub proof fn lemma_seek_begins_the_page(keys: Seq<int>, after: int, cmp: Seq<i8>, first: int)
    requires
        ascending(keys),
        cmp.len() == keys.len(),
        forall|i: int| 0 <= i < keys.len() ==> ((#[trigger] cmp[i]) > 0) == (keys[i] > after),
        begins_after(cmp, first),
    ensures
        keys.subrange(first, keys.len() as int) == past(keys, true, after),
    decreases keys.len(),
{
    if keys.len() == 0 {
        assert(keys.subrange(first, 0) =~= keys);
    } else {
        let n = keys.len() as int;
        let init = keys.drop_last();
        let ci = cmp.drop_last();
        let f = if first < n {
            first
        } else {
            n - 1
        };
        assert forall|i: int, j: int| 0 <= i < j < init.len() implies init[i] < init[j] by {
            assert(init[i] == keys[i]);
            assert(init[j] == keys[j]);
        }
        assert forall|i: int| 0 <= i < init.len() implies ((#[trigger] ci[i]) > 0) == (init[i] > after) by {
            assert(ci[i] == cmp[i]);
            assert(init[i] == keys[i]);
        }
        assert forall|i: int| 0 <= i < f implies ci[i] <= 0 by {
            assert(ci[i] == cmp[i]);
        }
        assert forall|i: int| f <= i < ci.len() implies ci[i] > 0 by {
            assert(ci[i] == cmp[i]);
        }
        lemma_seek_begins_the_page(init, after, ci, f);
        if first < n {
            assert(cmp[n - 1] > 0);
            assert(keys.subrange(first, n) =~= init.subrange(first, n - 1).push(keys.last()));
        } else {
            assert(cmp[n - 1] <= 0);
            assert(keys.subrange(first, n) =~= init.subrange(n - 1, n - 1));
        }
    }
}

/// A read of a walk reads keys in the order, each after the key it is read after.
pub proof fn lemma_read_after(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int, j: int)
    requires
        walk(contents, limits, last),
        0 <= j <= last,
    ensures
        ascending(walk_read(contents, limits, j)),
        forall|a: int|
            0 <= a < walk_read(contents, limits, j).len() ==> (walk_after(contents, limits, j).0
                ==> #[trigger] walk_read(contents, limits, j)[a] > walk_after(contents, limits, j).1),
{
    let after = walk_after(contents, limits, j);
    let keys = contents(j);
    assert(ascending(keys) && limits(j) >= 1);
    lemma_past_ascending(keys, after.0, after.1);
    lemma_past_from(keys, after.0, after.1);
    let rest = past(keys, after.0, after.1);
    let page = walk_read(contents, limits, j);
    assert forall|a: int, b: int| 0 <= a < b < page.len() implies page[a] < page[b] by {
        assert(page[a] == rest[a]);
        assert(page[b] == rest[b]);
    }
    assert forall|a: int| 0 <= a < page.len() && after.0 implies #[trigger] page[a] > after.1 by {
        assert(page[a] == rest[a]);
    }
}

/// A read of a walk but the last has a next page: it read its limit of rows,
/// the next read is after its last, and a row follows it.
pub proof fn lemma_next(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int, j: int)
    requires
        walk(contents, limits, last),
        0 <= j < last,
    ensures
        0 < limits(j) < past(contents(j), walk_after(contents, limits, j).0, walk_after(contents, limits, j).1).len(),
        walk_after(contents, limits, j + 1) == (
            true,
            past(contents(j), walk_after(contents, limits, j).0, walk_after(contents, limits, j).1)[limits(j) - 1],
        ),
        walk_read(contents, limits, j) == past(
            contents(j),
            walk_after(contents, limits, j).0,
            walk_after(contents, limits, j).1,
        ).take(limits(j)),
{
    assert(walk_after(contents, limits, j + 1).0);
}

/// Every key a read of a walk reads is at most the key every later read is read
/// after, and that read is after one.
pub proof fn lemma_mono(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int, j1: int, j2: int)
    requires
        walk(contents, limits, last),
        0 <= j1 < j2 <= last,
    ensures
        walk_after(contents, limits, j2).0,
        forall|a: int|
            0 <= a < walk_read(contents, limits, j1).len() ==> #[trigger] walk_read(contents, limits, j1)[a]
                <= walk_after(contents, limits, j2).1,
    decreases j2 - j1,
{
    if j2 == j1 + 1 {
        lemma_next(contents, limits, last, j1);
        let after = walk_after(contents, limits, j1);
        assert(ascending(contents(j1)) && limits(j1) >= 1);
        lemma_past_ascending(contents(j1), after.0, after.1);
        let rest = past(contents(j1), after.0, after.1);
        let l = limits(j1);
        let page = walk_read(contents, limits, j1);
        assert forall|a: int| 0 <= a < page.len() implies #[trigger] page[a] <= walk_after(contents, limits, j2).1 by {
            assert(page[a] == rest[a]);
            if a < l - 1 {
                assert(rest[a] < rest[l - 1]);
            }
        }
    } else {
        lemma_mono(contents, limits, last, j1, j2 - 1);
        lemma_next(contents, limits, last, j2 - 1);
        lemma_read_after(contents, limits, last, j2 - 1);
        let r = walk_read(contents, limits, j2 - 1);
        let l = limits(j2 - 1);
        assert(r[l - 1] > walk_after(contents, limits, j2 - 1).1);
        assert(walk_after(contents, limits, j2).1 == r[l - 1]);
    }
}

/// A key in every content of a walk that the read at `j` is not yet past is
/// read by that read or a later one.
pub proof fn lemma_found(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int, u: int, j: int)
    requires
        walk(contents, limits, last),
        0 <= j <= last,
        forall|jj: int| 0 <= jj <= last ==> (#[trigger] contents(jj)).contains(u),
        walk_after(contents, limits, j).0 ==> u > walk_after(contents, limits, j).1,
    ensures
        exists|jj: int| 0 <= jj <= last && (#[trigger] walk_read(contents, limits, jj)).contains(u),
    decreases last - j,
{
    let after = walk_after(contents, limits, j);
    let keys = contents(j);
    assert(keys.contains(u));
    assert(ascending(keys) && limits(j) >= 1);
    lemma_past_has(keys, after.0, after.1, u);
    lemma_past_ascending(keys, after.0, after.1);
    let rest = past(keys, after.0, after.1);
    let idx = choose|idx: int| 0 <= idx < rest.len() && rest[idx] == u;
    let page = walk_read(contents, limits, j);
    if j == last {
        assert(!walk_after(contents, limits, last + 1).0);
        assert(!(0 < limits(j) < rest.len()));
        assert(page =~= rest);
        assert(page[idx] == u);
        assert(walk_read(contents, limits, j).contains(u));
    } else {
        lemma_next(contents, limits, last, j);
        if idx < limits(j) {
            assert(page[idx] == u);
            assert(walk_read(contents, limits, j).contains(u));
        } else {
            assert(rest[limits(j) - 1] < rest[idx]);
            lemma_found(contents, limits, last, u, j + 1);
        }
    }
}

/// T4 (docs/adr/0194, D9): a walk reads each unmoved row once. Over every walk,
/// each read's rows are in the order, every row a read reads is before every row
/// a later read reads, and a row whose seek key is in every content of the walk
/// is read by one read and by no other. It rests on the order being total, so
/// a binding's seek keys are strictly ascending, and on each limit being 1 at
/// least.
pub proof fn lemma_t4(contents: spec_fn(int) -> Seq<int>, limits: spec_fn(int) -> int, last: int, u: int)
    requires
        walk(contents, limits, last),
    ensures
        forall|j: int| 0 <= j <= last ==> ascending(#[trigger] walk_read(contents, limits, j)),
        forall|j1: int, j2: int|
            0 <= j1 < j2 <= last ==> below(
                #[trigger] walk_read(contents, limits, j1),
                #[trigger] walk_read(contents, limits, j2),
            ),
        (forall|j: int| 0 <= j <= last ==> (#[trigger] contents(j)).contains(u)) ==> exists|j: int|
            0 <= j <= last && (#[trigger] walk_read(contents, limits, j)).contains(u),
        forall|j1: int, j2: int|
            0 <= j1 < j2 <= last && (#[trigger] walk_read(contents, limits, j1)).contains(u)
                ==> !(#[trigger] walk_read(contents, limits, j2)).contains(u),
{
    assert forall|j: int| 0 <= j <= last implies ascending(#[trigger] walk_read(contents, limits, j)) by {
        lemma_read_after(contents, limits, last, j);
    }
    assert forall|j1: int, j2: int| 0 <= j1 < j2 <= last implies below(
        #[trigger] walk_read(contents, limits, j1),
        #[trigger] walk_read(contents, limits, j2),
    ) by {
        lemma_mono(contents, limits, last, j1, j2);
        lemma_read_after(contents, limits, last, j2);
    }
    if forall|j: int| 0 <= j <= last ==> (#[trigger] contents(j)).contains(u) {
        assert(walk_after(contents, limits, 0) == (false, 0int));
        lemma_found(contents, limits, last, u, 0);
    }
    assert forall|j1: int, j2: int|
        0 <= j1 < j2 <= last && (#[trigger] walk_read(contents, limits, j1)).contains(u) implies !(#[trigger] walk_read(contents, limits, j2)).contains(u) by {
        if walk_read(contents, limits, j2).contains(u) {
            lemma_mono(contents, limits, last, j1, j2);
            lemma_read_after(contents, limits, last, j2);
            let r1 = walk_read(contents, limits, j1);
            let r2 = walk_read(contents, limits, j2);
            let a = choose|a: int| 0 <= a < r1.len() && r1[a] == u;
            let b = choose|b: int| 0 <= b < r2.len() && r2[b] == u;
            assert(r1[a] <= walk_after(contents, limits, j2).1);
            assert(r2[b] > walk_after(contents, limits, j2).1);
        }
    }
}

/// How many rows of a list a read of members looks at in the end (docs/adr/0194, the
/// amendment of 2026-12-31, B2), where it looked at `at` of them so far and showed
/// `shown`, `shows` saying of each row whether the read shows it: it goes on until
/// `limit` are shown, `examines` are looked at, or the list ends.
pub open spec fn looked(shows: Seq<bool>, limit: int, examines: int, at: int, shown: int) -> int
    decreases shows.len() - at,
{
    if at < shows.len() && at < examines && shown < limit {
        looked(
            shows,
            limit,
            examines,
            at + 1,
            if shows[at] {
                shown + 1
            } else {
                shown
            },
        )
    } else {
        at
    }
}

/// A read looks at no more rows than the list has and than it may, and, where the
/// list has a row and a read may look at one and show one, at one at least: so each
/// read but one of an empty list decides a row, and a walk over rows that do not
/// change ends.
pub proof fn lemma_looked(shows: Seq<bool>, limit: int, examines: int, at: int, shown: int)
    requires
        0 <= at <= shows.len(),
        at <= examines,
    ensures
        at <= looked(shows, limit, examines, at, shown) <= shows.len(),
        looked(shows, limit, examines, at, shown) <= examines,
        at < shows.len() && at < examines && shown < limit ==> at < looked(
            shows,
            limit,
            examines,
            at,
            shown,
        ),
    decreases shows.len() - at,
{
    if at < shows.len() && at < examines && shown < limit {
        lemma_looked(
            shows,
            limit,
            examines,
            at + 1,
            if shows[at] {
                shown + 1
            } else {
                shown
            },
        );
    }
}

/// Whether the read at `j` of a walk of members shows the row whose seek key is
/// `key`: it looks at the row, and the row has every member it asks for.
pub open spec fn shown_at(
    lists: spec_fn(int) -> Seq<int>,
    looks: spec_fn(int) -> int,
    shows: spec_fn(int, int) -> bool,
    j: int,
    key: int,
) -> bool {
    walk_read(lists, looks, j).contains(key) && shows(j, key)
}

/// T4 of a walk of members (docs/adr/0194, the amendment of 2026-12-31, B2 and B5): a
/// row that has every member asked for, in every content of the walk, is shown by one
/// read and by no other, though each read looks at a list of its own. The read at `j`
/// looks at the list `lists(j)`, the rows of its content that have one of the members,
/// after the last row the read before looked at, up to `looks(j)` of them
/// ([`looked`], and 1 of an empty list), and shows those that have them all. A row
/// that has every member is in the list of each, so which list a read takes does not
/// matter to it. It is [`lemma_t4`] of the rows looked at.
pub proof fn lemma_t4_of_members(
    lists: spec_fn(int) -> Seq<int>,
    looks: spec_fn(int) -> int,
    shows: spec_fn(int, int) -> bool,
    last: int,
    key: int,
)
    requires
        walk(lists, looks, last),
        forall|j: int| 0 <= j <= last ==> (#[trigger] lists(j)).contains(key) && shows(j, key),
    ensures
        exists|j: int| 0 <= j <= last && (#[trigger] shown_at(lists, looks, shows, j, key)),
        forall|j1: int, j2: int|
            0 <= j1 < j2 <= last && (#[trigger] shown_at(lists, looks, shows, j1, key))
                ==> !(#[trigger] shown_at(lists, looks, shows, j2, key)),
{
    lemma_t4(lists, looks, last, key);
    let j = choose|j: int|
        0 <= j <= last && (#[trigger] walk_read(lists, looks, j)).contains(key);
    assert(lists(j).contains(key));
    assert(shown_at(lists, looks, shows, j, key));
    assert forall|j1: int, j2: int|
        0 <= j1 < j2 <= last && (#[trigger] shown_at(lists, looks, shows, j1, key)) implies !(#[trigger] shown_at(
        lists,
        looks,
        shows,
        j2,
        key,
    )) by {
        assert(walk_read(lists, looks, j1).contains(key));
        assert(!walk_read(lists, looks, j2).contains(key));
    }
}

} // verus!
