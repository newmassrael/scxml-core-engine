// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! GATHER and SCATTER of TOSA 1.1.0 read and write the rows their indices
//! give, `row_count` 1 where it is left out; a condition of the
//! specification that does not hold is named, an index outside the rows and
//! a row written twice are `REQUIRE`s that fail, and their bounds hold every
//! element they compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_gather, check_scatter, gather, scatter, Clause, DType, Invalid, Operator, Tensor,
    TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// The clause and the condition of a refusal of `operator`.
fn refused<T: core::fmt::Debug>(
    result: Result<T, Invalid>,
    operator: Operator,
) -> (Clause, &'static str) {
    let invalid = result.expect_err("refused");
    assert_eq!(invalid.operator, Some(operator));
    (invalid.clause, invalid.condition)
}

/// The `row_count` CONST of `rows`.
fn rows(rows: i64) -> Tensor {
    t(DType::I32, &[1], &[rows])
}

#[test]
fn a_gather_reads_the_rows_each_index_gives() {
    let values = t(DType::I8, &[2, 4, 3], &(0..24).collect::<Vec<i64>>());
    let indices = t(DType::I32, &[2, 2], &[0, 2, 1, 0]);
    let gathered = gather(&values, &indices, Some(&rows(2)), &[2, 4, 3]).expect("gathered");
    assert_eq!(
        gathered.values(),
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 15, 16, 17, 18, 19, 20, 12, 13, 14, 15, 16, 17]
    );
    let p = t(DType::Bool, &[1, 3, 2], &[1, 0, 0, 1, 1, 0]);
    let at = t(DType::I32, &[1, 4], &[2, 0, 1, 1]);
    let one_row = gather(&p, &at, None, &[1, 4, 2]).expect("gathered");
    assert_eq!(one_row.values(), &[1, 0, 1, 0, 0, 1, 0, 1]);
    assert_eq!(
        refused(
            gather(&p, &t(DType::I32, &[1, 4], &[3, 0, 0, 0]), None, &[1, 4, 2]),
            Operator::Gather
        ),
        (Clause::Require, "0 <= k && (k+row_count) <= K")
    );
}

#[test]
fn a_scatter_writes_each_row_once_over_values_in() {
    let w = t(DType::I16, &[1, 5, 2], &(100..110).collect::<Vec<i64>>());
    let u = t(DType::I16, &[1, 4, 2], &(200..208).collect::<Vec<i64>>());
    let at = t(DType::I32, &[1, 2], &[3, 0]);
    let scattered = scatter(&w, &at, &u, Some(&rows(2))).expect("scattered");
    assert_eq!(
        scattered.values(),
        &[204, 205, 206, 207, 104, 105, 200, 201, 202, 203]
    );
    assert_eq!(
        refused(
            scatter(&w, &t(DType::I32, &[1, 2], &[4, 0]), &u, Some(&rows(2))),
            Operator::Scatter
        ),
        (Clause::Require, "0 <= k+r && k+r < K")
    );
    assert_eq!(
        refused(
            scatter(&w, &t(DType::I32, &[1, 2], &[1, 2]), &u, Some(&rows(2))),
            Operator::Scatter
        ),
        (Clause::Require, "output_modified[n,k+r,c] == false")
    );
}

#[test]
fn a_gather_or_a_scatter_refuses_what_its_table_and_conditions_refuse() {
    let values = ty(DType::I8, &[2, 4, 3]);
    let indices = ty(DType::I32, &[2, 2]);
    let output = ty(DType::I8, &[2, 4, 3]);
    assert_eq!(
        refused(
            check_gather(values, ty(DType::I16, &[2, 2]), Some(&rows(2)), output),
            Operator::Gather
        ),
        (
            Clause::Signature,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, each value's of it, and index_t i32_t"
        )
    );
    assert_eq!(
        refused(
            check_gather(values, indices, Some(&t(DType::I8, &[1], &[2])), output),
            Operator::Gather
        ),
        (Clause::Signature, "row_count is one value of i32_t")
    );
    assert_eq!(
        refused(
            check_gather(ty(DType::I8, &[8, 3]), indices, Some(&rows(2)), output),
            Operator::Gather
        ),
        (Clause::Signature, "values is [N,K,C], of rank 3")
    );
    assert_eq!(
        refused(
            check_gather(values, ty(DType::I32, &[1, 2]), Some(&rows(2)), output),
            Operator::Gather
        ),
        (Clause::Signature, "indices is [N,W], of rank 2")
    );
    assert_eq!(
        refused(
            check_gather(values, indices, Some(&rows(0)), output),
            Operator::Gather
        ),
        (Clause::ErrorIf, "row_count < 1")
    );
    assert_eq!(
        refused(
            check_gather(values, indices, None, output),
            Operator::Gather
        ),
        (Clause::Signature, "output is [N,W*row_count,C], of rank 3")
    );
    assert_eq!(
        check_gather(values, indices, Some(&rows(2)), output),
        Ok(())
    );
    assert_eq!(
        check_gather(values, indices, None, ty(DType::I8, &[2, 2, 3])),
        Ok(())
    );

    let values_in = ty(DType::I16, &[1, 5, 2]);
    let at = ty(DType::I32, &[1, 2]);
    let input = ty(DType::I16, &[1, 4, 2]);
    assert_eq!(
        refused(
            check_scatter(
                values_in,
                at,
                ty(DType::I16, &[1, 2, 2]),
                Some(&rows(2)),
                values_in
            ),
            Operator::Scatter
        ),
        (Clause::Signature, "input is [N,W*row_count,C], of rank 3")
    );
    assert_eq!(
        refused(
            check_scatter(
                values_in,
                at,
                input,
                Some(&rows(2)),
                ty(DType::I16, &[1, 4, 2])
            ),
            Operator::Scatter
        ),
        (Clause::Signature, "values_out is [N,K,C], of rank 3")
    );
    assert_eq!(
        refused(
            check_scatter(
                values_in,
                at,
                ty(DType::I8, &[1, 4, 2]),
                Some(&rows(2)),
                values_in
            ),
            Operator::Scatter
        ),
        (
            Clause::Signature,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, each value's of it, and index_t i32_t"
        )
    );
    assert_eq!(
        check_scatter(values_in, at, input, Some(&rows(2)), values_in),
        Ok(())
    );
}

#[test]
fn the_bounds_of_a_gather_or_a_scatter_hold_every_row_an_index_can_reach() {
    let per_element = |dtype: DType, shape: &[usize], intervals: &[(i64, i64)]| {
        Bounds::within(
            ty(dtype, shape),
            intervals
                .iter()
                .map(|&(least, most)| Interval { least, most })
                .collect(),
        )
        .expect("a domain")
    };
    // Three rows of one channel, 10, 20 and 30; an index of [0, 1].
    let values = per_element(DType::I8, &[1, 3, 1], &[(10, 10), (20, 20), (30, 30)]);
    let index = per_element(DType::I32, &[1, 1], &[(0, 1)]);
    let gathered = bounds::gather(&values, &index, Some(&rows(2)), &[1, 2, 1]).expect("bounds");
    assert_eq!(
        gathered.of_element(0),
        Interval {
            least: 10,
            most: 20
        }
    );
    assert_eq!(
        gathered.of_element(1),
        Interval {
            least: 20,
            most: 30
        }
    );
    let wide = per_element(DType::I32, &[1, 1], &[(0, 2)]);
    assert_eq!(
        refused(
            bounds::gather(&values, &wide, Some(&rows(2)), &[1, 2, 1]),
            Operator::Gather
        ),
        (Clause::Require, "0 <= k && (k+row_count) <= K")
    );

    let values_in = per_element(DType::I8, &[1, 4, 1], &[(0, 0), (1, 1), (2, 2), (3, 3)]);
    let input = per_element(DType::I8, &[1, 2, 1], &[(-5, -5), (-7, -7)]);
    let apart = per_element(DType::I32, &[1, 2], &[(0, 0), (2, 3)]);
    let scattered = bounds::scatter(&values_in, &apart, &input, None).expect("bounds");
    // Row 0 is written by the first index, of one value; row 1 by none; rows
    // 2 and 3 may be written by the second.
    assert_eq!(scattered.of_element(0), Interval::exactly(-5));
    assert_eq!(scattered.of_element(1), Interval::exactly(1));
    assert_eq!(scattered.of_element(2), Interval { least: -7, most: 2 });
    assert_eq!(scattered.of_element(3), Interval { least: -7, most: 3 });
    let meeting = per_element(DType::I32, &[1, 2], &[(0, 1), (1, 3)]);
    assert_eq!(
        refused(
            bounds::scatter(&values_in, &meeting, &input, None),
            Operator::Scatter
        ),
        (Clause::Require, "output_modified[n,k+r,c] == false")
    );
}
