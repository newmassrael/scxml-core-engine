// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The viewer's rules of a lifted plan, as the reference evaluator keeps them
//! (docs/adr/0151, D6 and D7), proved by Verus.
//!
//! The evaluator holds a relation of a plan lifted over its viewers as one
//! partition of rows per kept viewer, and maps each partition by itself, so a
//! where, a select, a group, an order and its cut are each a function of one
//! viewer's rows (each keyed by the viewer first). What can meet the rows of one
//! viewer with what another may read is decided here, and nowhere else:
//!
//! - [`refusal_at`] holds each operator of a plan to the rule the build makes
//!   every plan by: a table is read through its filter, so a filter reads the
//!   scan of its own table and no other operator reads a scan; every operator
//!   reads only operators before it; and in a lifted plan every join is on
//!   equal viewers. The evaluator evaluates no plan it refuses, and the build's
//!   own check of a plan (`ViewPlan::verify` in `sce-build`) is this rule with
//!   the parts of a plan T1 does not rest on.
//! - [`partners`] names the partitions of a join's right side that one viewer's
//!   rows of its left side meet: the same viewer's, where the join is on equal
//!   viewers or its right side carries no viewer.
//!
//! Each function's contract is the specification of
//! `backends/rust/formal-spec/view.rs`, which this file includes by path under
//! `cfg(verus_only)`, and which proves T1 of every plan the rule admits: over
//! two contents a viewer reads alike, that viewer's rows are the same at every
//! operator but a scan. The checked caller at the end of this file runs the
//! evaluator's walk of a plan (`crate::eval::admits`, a loop of [`refusal_at`])
//! and proves that a plan it admits keeps the rule, so that T1 is of the plans
//! the evaluator evaluates. Without
//! `cfg(verus_only)` this file is the plain Rust it compiles as, and needs no
//! crate. `docs/formal/proofs.json` declares the proof, what it includes, and
//! the changes of this code it must refuse.

#[cfg(verus_only)]
use vstd::prelude::*;

/// The specification each function here is proved to compute, and T1.
#[cfg(verus_only)]
#[path = "../../formal-spec/view.rs"]
pub mod spec;

/// One operator of a plan, as the rule reads it: what it reads and how.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Every row of the table at `table`.
    Scan { table: usize },
    /// The rows of `input` each viewer may read as rows of the table at
    /// `table`.
    Filter { input: usize, table: usize },
    /// A join of `left` with `right`, on equal viewers where `on_viewers`
    /// says so.
    Join {
        left: usize,
        right: usize,
        on_viewers: bool,
    },
    /// A function of one viewer's rows of `input`: a where, a select, a group,
    /// an order or a cut.
    Local { input: usize },
}

/// Why the rule refuses an operator of a plan.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The operator at `at` reads the operator at `input`, which does not
    /// come before it.
    ForwardRead { at: usize, input: usize },
    /// The operator at `at` reads a table outside its filter: it is no filter
    /// and reads a scan, or it is a filter and reads no scan of its own table.
    TableReadOutsideItsFilter { at: usize },
    /// The operator at `at` joins two relations of a lifted plan on its own
    /// columns alone, so it meets the rows one viewer may read with the rows
    /// another may.
    JoinAcrossViewers { at: usize },
}

#[cfg(verus_only)]
verus! {

/// What the specification reads `step` as.
pub open spec fn shape(step: Step) -> spec::Shape {
    match step {
        Step::Scan { table } => spec::Shape::Scan { table: table as int },
        Step::Filter { input, table } => spec::Shape::Filter { input: input as int, table: table as int },
        Step::Join { left, right, on_viewers } => spec::Shape::Join {
            left: left as int,
            right: right as int,
            on_viewers,
        },
        Step::Local { input } => spec::Shape::Local { input: input as int },
    }
}

/// The plan `steps` as the specification reads it.
pub open spec fn shapes(steps: Seq<Step>) -> spec_fn(int) -> spec::Shape {
    |i: int| shape(steps[i])
}

} // verus!

/// Whether `step` is a scan, the one operator that carries no viewer.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(scan =>
    ensures
        scan == spec::is_scan(shape(step)),
))]
pub fn is_scan(step: Step) -> bool {
    matches!(step, Step::Scan { .. })
}

/// Whether the operator `reader` reads the operator `read` as the rule says a
/// table is read (D6): a filter reads the scan of its own table, and any other
/// operator reads no scan.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(through =>
    ensures
        through ==> (shape(reader) matches spec::Shape::Filter { table, .. } ==> shape(read) == (spec::Shape::Scan { table })),
        through ==> (!(shape(reader) is Filter) ==> !spec::is_scan(shape(read))),
))]
pub fn through_its_filter(reader: Step, read: Step) -> bool {
    match (reader, read) {
        (Step::Filter { table, .. }, Step::Scan { table: scanned }) => scanned == table,
        (Step::Filter { .. }, _) => false,
        (_, read) => !is_scan(read),
    }
}

/// What the rule refuses of the operator at `at` of the plan `steps`, lifted
/// over its viewers where `lifted` says so; `None` where it keeps the rule.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(refused =>
    requires
        at < steps@.len(),
    ensures
        refused is None ==> spec::admitted_at(shapes(steps@), at as int, lifted),
))]
pub fn refusal_at(steps: &[Step], at: usize, lifted: bool) -> Option<Refusal> {
    let step = steps[at];
    match step {
        Step::Scan { .. } => None,
        Step::Filter { input, .. } => {
            if input >= at {
                return Some(Refusal::ForwardRead { at, input });
            }
            if !through_its_filter(step, steps[input]) {
                return Some(Refusal::TableReadOutsideItsFilter { at });
            }
            None
        }
        Step::Local { input } => {
            if input >= at {
                return Some(Refusal::ForwardRead { at, input });
            }
            if !through_its_filter(step, steps[input]) {
                return Some(Refusal::TableReadOutsideItsFilter { at });
            }
            None
        }
        Step::Join {
            left,
            right,
            on_viewers,
        } => {
            if left >= at {
                return Some(Refusal::ForwardRead { at, input: left });
            }
            if right >= at {
                return Some(Refusal::ForwardRead { at, input: right });
            }
            if !through_its_filter(step, steps[left]) || !through_its_filter(step, steps[right]) {
                return Some(Refusal::TableReadOutsideItsFilter { at });
            }
            if lifted && !on_viewers {
                return Some(Refusal::JoinAcrossViewers { at });
            }
            None
        }
    }
}

/// The partitions of a join's right side, from the first up to the end, that
/// the rows of the viewer at `viewer` of its left side meet, of `viewers` kept:
/// the same viewer's, where the join is on equal viewers (D6) or its right side
/// carries no viewer, and every viewer's otherwise.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(parts =>
    requires
        viewer < viewers,
    ensures
        parts.0 as int == spec::partners(viewers as int, viewer as int, on_viewers, right_carries).0,
        parts.1 as int == spec::partners(viewers as int, viewer as int, on_viewers, right_carries).1,
))]
pub fn partners(
    viewers: usize,
    viewer: usize,
    on_viewers: bool,
    right_carries: bool,
) -> (usize, usize) {
    if on_viewers || !right_carries {
        (viewer, viewer + 1)
    } else {
        (0, viewers)
    }
}

#[cfg(verus_only)]
verus! {

/// The walk of `crate::eval::admits` over a plan: a plan whose every operator
/// [`refusal_at`] keeps is one the rule of the specification admits.
fn a_plan_the_walk_admits_keeps_the_rule(steps: &[Step], lifted: bool) -> (admitted: bool)
    ensures
        admitted ==> spec::built(steps@.len() as int, shapes(steps@), lifted),
{
    let mut at: usize = 0;
    while at < steps.len()
        invariant
            at <= steps.len(),
            forall|j: int| 0 <= j < at ==> #[trigger] spec::admitted_at(shapes(steps@), j, lifted),
        decreases steps.len() - at,
    {
        match refusal_at(steps, at, lifted) {
            Some(_) => {
                return false;
            },
            None => {},
        }
        at = at + 1;
    }
    true
}

/// T1 of the plans the evaluator evaluates: over two contents the viewer at `k`
/// reads alike, every operator but a scan of a lifted plan the walk admits gives
/// that viewer the same rows.
proof fn a_plan_the_evaluator_admits_is_noninterfering(
    steps: Seq<Step>,
    i: int,
    rows: spec_fn(int) -> Seq<spec::Row>,
    visible: spec_fn(int, int, spec::Row) -> bool,
    other_rows: spec_fn(int) -> Seq<spec::Row>,
    other_visible: spec_fn(int, int, spec::Row) -> bool,
    viewers: Seq<int>,
    on: spec_fn(int, spec::Row, spec::Row) -> bool,
    outer: spec_fn(int) -> bool,
    local: spec_fn(int, Seq<spec::Row>) -> Seq<spec::Row>,
    k: int,
)
    requires
        spec::built(steps.len() as int, shapes(steps), true),
        0 <= i < steps.len(),
        !spec::is_scan(shape(steps[i])),
        0 <= k < viewers.len(),
        spec::agree(rows, visible, other_rows, other_visible, viewers[k]),
    ensures
        spec::evaluate(shapes(steps), i, rows, visible, viewers, on, outer, local)[k]
            == spec::evaluate(shapes(steps), i, other_rows, other_visible, viewers, on, outer, local)[k],
{
    assert(shapes(steps)(i) == shape(steps[i]));
    spec::lemma_t1(
        steps.len() as int,
        shapes(steps),
        i,
        rows,
        visible,
        other_rows,
        other_visible,
        viewers,
        on,
        outer,
        local,
        k,
    );
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::admits;

    /// The board of docs/adr/0151, D1, as the rule reads it: three tables each
    /// scanned and filtered, two joins on equal viewers, a where, a group, an
    /// order and its cut.
    fn board() -> Vec<Step> {
        vec![
            Step::Scan { table: 0 },
            Step::Filter { input: 0, table: 0 },
            Step::Scan { table: 1 },
            Step::Filter { input: 2, table: 1 },
            Step::Join {
                left: 1,
                right: 3,
                on_viewers: true,
            },
            Step::Scan { table: 2 },
            Step::Filter { input: 5, table: 2 },
            Step::Join {
                left: 4,
                right: 6,
                on_viewers: true,
            },
            Step::Local { input: 7 },
            Step::Local { input: 8 },
            Step::Local { input: 9 },
            Step::Local { input: 10 },
        ]
    }

    #[test]
    fn the_board_keeps_the_rule() {
        assert_eq!(admits(&board(), true), Ok(()));
    }

    #[test]
    fn a_join_that_reads_a_scan_is_refused() {
        let mut moved = board();
        moved[4] = Step::Join {
            left: 0,
            right: 3,
            on_viewers: true,
        };
        assert_eq!(
            admits(&moved, true),
            Err(Refusal::TableReadOutsideItsFilter { at: 4 })
        );
    }

    #[test]
    fn a_filter_over_a_join_is_refused() {
        let mut moved = board();
        moved[6] = Step::Filter { input: 4, table: 2 };
        assert_eq!(
            admits(&moved, true),
            Err(Refusal::TableReadOutsideItsFilter { at: 6 })
        );
    }

    #[test]
    fn a_filter_of_another_table_is_refused() {
        let mut moved = board();
        moved[1] = Step::Filter { input: 0, table: 1 };
        assert_eq!(
            admits(&moved, true),
            Err(Refusal::TableReadOutsideItsFilter { at: 1 })
        );
    }

    #[test]
    fn a_join_across_viewers_is_refused_only_where_the_plan_is_lifted() {
        let mut crossed = board();
        crossed[4] = Step::Join {
            left: 1,
            right: 3,
            on_viewers: false,
        };
        assert_eq!(
            admits(&crossed, true),
            Err(Refusal::JoinAcrossViewers { at: 4 })
        );
        assert_eq!(admits(&crossed, false), Ok(()));
    }

    #[test]
    fn a_read_of_a_later_operator_is_refused() {
        let mut forward = board();
        forward[8] = Step::Local { input: 9 };
        assert_eq!(
            admits(&forward, true),
            Err(Refusal::ForwardRead { at: 8, input: 9 })
        );
    }

    #[test]
    fn a_join_on_equal_viewers_meets_the_viewers_own_partition() {
        assert_eq!(partners(4, 2, true, true), (2, 3));
        assert_eq!(partners(4, 2, false, false), (2, 3));
        assert_eq!(partners(4, 2, false, true), (0, 4));
    }
}
