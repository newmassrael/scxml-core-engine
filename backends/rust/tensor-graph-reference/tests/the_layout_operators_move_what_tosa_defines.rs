// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! REVERSE and TRANSPOSE of TOSA 1.1.0 move each element where their
//! operation functions define, a condition of the specification that does
//! not hold is named, and their bounds hold every element they compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_reverse, check_transpose, reverse, transpose, Clause, DType, Invalid, Operator, Tensor,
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
fn refused(result: Result<(), Invalid>, operator: Operator) -> (Clause, &'static str) {
    let invalid = result.expect_err("refused");
    assert_eq!(invalid.operator, Some(operator));
    (invalid.clause, invalid.condition)
}

#[test]
fn a_reversal_reads_each_element_from_the_other_end_of_its_axis() {
    let x = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(
        reverse(&x, 1).expect("reversed").values(),
        &[3, 2, 1, 6, 5, 4]
    );
    assert_eq!(
        reverse(&x, 0).expect("reversed").values(),
        &[4, 5, 6, 1, 2, 3]
    );
    let d = t(DType::I32, &[2, 3, 2], &(0..12).collect::<Vec<i64>>());
    assert_eq!(
        reverse(&d, 1).expect("reversed").values(),
        &[4, 5, 2, 3, 0, 1, 10, 11, 8, 9, 6, 7]
    );
    let p = t(DType::Bool, &[3], &[1, 0, 0]);
    assert_eq!(reverse(&p, 0).expect("reversed").values(), &[0, 0, 1]);
}

#[test]
fn a_transposition_moves_each_dimension_where_perms_names_it() {
    let x = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let swapped = transpose(&x, &[1, 0], &[3, 2]).expect("transposed");
    assert_eq!(swapped.shape(), &[3, 2]);
    assert_eq!(swapped.values(), &[1, 4, 2, 5, 3, 6]);
    let d = t(DType::I16, &[2, 3, 4], &(0..24).collect::<Vec<i64>>());
    let cycled = transpose(&d, &[1, 2, 0], &[3, 4, 2]).expect("transposed");
    assert_eq!(&cycled.values()[..6], &[0, 12, 1, 13, 2, 14]);
    let same = transpose(&x, &[0, 1], &[2, 3]).expect("transposed");
    assert_eq!(same.values(), x.values());
}

#[test]
fn a_layout_operator_refuses_what_its_table_and_conditions_refuse() {
    let x = ty(DType::I8, &[2, 3]);
    assert_eq!(
        refused(check_reverse(x, 2, x), Operator::Reverse),
        (Clause::ErrorIf, "axis < 0 || axis >= rank(shape)")
    );
    assert_eq!(
        refused(
            check_reverse(x, 0, ty(DType::I8, &[3, 2])),
            Operator::Reverse
        ),
        (Clause::Signature, "output is of the shape of input1")
    );
    let wide = ty(DType::I48, &[2]);
    assert_eq!(
        refused(check_reverse(wide, 0, wide), Operator::Reverse),
        (
            Clause::Signature,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, the output's as the input's"
        )
    );
    let scalar = ty(DType::I8, &[]);
    assert_eq!(
        refused(check_reverse(scalar, 0, scalar), Operator::Reverse),
        (Clause::Signature, "input1 is of rank 1 to MAX_RANK")
    );
    let out = ty(DType::I8, &[3, 2]);
    assert_eq!(
        refused(check_transpose(x, &[1], out), Operator::Transpose),
        (Clause::Signature, "perms is of length rank(shape1)")
    );
    assert_eq!(
        refused(check_transpose(x, &[1, 1], out), Operator::Transpose),
        (Clause::ErrorIf, "indexes_used[index] == true")
    );
    assert_eq!(
        refused(check_transpose(x, &[-1, 0], out), Operator::Transpose),
        (Clause::ErrorIf, "index < 0")
    );
    assert_eq!(
        refused(check_transpose(x, &[2, 0], out), Operator::Transpose),
        (Clause::ErrorIf, "index >= rank(shape1)")
    );
    assert_eq!(
        refused(check_transpose(x, &[0, 1], out), Operator::Transpose),
        (Clause::ErrorIf, "shape1[perms[i]] != shape[i]")
    );
    assert_eq!(
        refused(
            check_transpose(x, &[1, 0], ty(DType::I8, &[3, 3])),
            Operator::Transpose
        ),
        (Clause::ErrorIf, "tensor_size(shape1) != tensor_size(shape)")
    );
    assert_eq!(
        refused(
            check_transpose(x, &[1, 0], ty(DType::I8, &[6])),
            Operator::Transpose
        ),
        (Clause::ErrorIf, "rank(shape1) != rank(shape)")
    );
    assert_eq!(check_transpose(x, &[1, 0], out), Ok(()));
}

#[test]
fn the_bounds_of_a_layout_operator_move_with_its_elements() {
    let per_element = |intervals: &[(i64, i64)]| {
        Bounds::within(
            ty(DType::I8, &[2, 3]),
            intervals
                .iter()
                .map(|&(least, most)| Interval { least, most })
                .collect(),
        )
        .expect("a domain")
    };
    let x = per_element(&[(0, 1), (2, 3), (4, 5), (6, 7), (8, 9), (10, 11)]);
    let reversed = bounds::reverse(&x, 1).expect("bounds");
    assert_eq!(reversed.of_element(0), Interval { least: 4, most: 5 });
    assert_eq!(reversed.of_element(5), Interval { least: 6, most: 7 });
    let swapped = bounds::transpose(&x, &[1, 0], &[3, 2]).expect("bounds");
    assert_eq!(swapped.of_element(1), Interval { least: 6, most: 7 });
    assert_eq!(swapped.of_element(4), Interval { least: 4, most: 5 });
    let uniform = Bounds::of_type(ty(DType::I8, &[2, 3]));
    let moved = bounds::transpose(&uniform, &[1, 0], &[3, 2]).expect("bounds");
    assert_eq!(moved.of_element(5), Interval::of_type(DType::I8));
    let flipped = bounds::reverse(&uniform, 0).expect("bounds");
    assert_eq!(flipped.of_element(0), Interval::of_type(DType::I8));
}
