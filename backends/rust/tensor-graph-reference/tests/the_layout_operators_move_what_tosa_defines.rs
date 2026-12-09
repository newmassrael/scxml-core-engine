// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The data layout operators of TOSA 1.1.0, REVERSE, TRANSPOSE, SLICE, PAD,
//! TILE and CONCAT, move each element where their operation functions define,
//! each `shape_t` argument the output of a CONST_SHAPE; a condition of the
//! specification that does not hold is named, and their bounds hold every
//! element they compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_concat, check_const_shape, check_constant, check_pad, check_reverse, check_slice,
    check_tile, check_transpose, concat, pad, reverse, slice, tile, transpose, Clause, DType,
    Invalid, Operator, Tensor, TensorType,
};

/// The `shape_t` of the elements `values`, a CONST_SHAPE's output.
fn shape_t(values: &[i64]) -> Tensor {
    t(DType::Shape, &[values.len()], values)
}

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

#[test]
fn a_shape_is_a_list_of_tensor_size_t_no_tensor_operator_takes() {
    let start = shape_t(&[0, -1, i64::MAX]);
    assert_eq!(
        check_const_shape(start.tensor_type(), ty(DType::Shape, &[3])),
        Ok(())
    );
    assert_eq!(
        refused(
            check_const_shape(start.tensor_type(), ty(DType::Shape, &[2])),
            Operator::ConstShape
        ),
        (Clause::Signature, "output is the shape_t of values")
    );
    let ints = t(DType::I32, &[2], &[0, 1]);
    assert_eq!(
        refused(
            check_const_shape(ints.tensor_type(), ty(DType::Shape, &[2])),
            Operator::ConstShape
        ),
        (
            Clause::Signature,
            "values and output are shape_t, a list of tensor_size_t"
        )
    );
    assert_eq!(
        refused(
            check_constant(start.tensor_type(), start.tensor_type()),
            Operator::Const
        ),
        (
            Clause::Signature,
            "out_t is a data type of a tensor, not shape_t"
        )
    );
}

#[test]
fn a_slice_reads_the_block_its_start_and_size_name() {
    let d = t(DType::I32, &[2, 3, 2], &(0..12).collect::<Vec<i64>>());
    let block = slice(&d, &shape_t(&[1, 0, 1]), &shape_t(&[1, 3, 1]), &[1, 3, 1]).expect("sliced");
    assert_eq!(block.values(), &[7, 9, 11]);
    let x = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let corner = slice(&x, &shape_t(&[0, 1]), &shape_t(&[2, 2]), &[2, 2]).expect("sliced");
    assert_eq!(corner.values(), &[2, 3, 5, 6]);
}

#[test]
fn a_pad_writes_its_constant_around_the_input() {
    let x = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let padded = pad(
        &x,
        &shape_t(&[1, 0, 0, 2]),
        &t(DType::I8, &[1], &[-7]),
        &[3, 5],
    )
    .expect("padded");
    assert_eq!(
        padded.values(),
        &[-7, -7, -7, -7, -7, 1, 2, 3, -7, -7, 4, 5, 6, -7, -7]
    );
    let p = t(DType::Bool, &[3], &[1, 0, 0]);
    let around = pad(&p, &shape_t(&[2, 1]), &t(DType::Bool, &[1], &[1]), &[6]).expect("padded");
    assert_eq!(around.values(), &[1, 1, 1, 0, 0, 1]);
}

#[test]
fn a_tile_repeats_the_input_along_each_dimension() {
    let w = t(DType::I16, &[2, 2], &[10, 20, 30, 40]);
    let tiled = tile(&w, &shape_t(&[2, 3]), &[4, 6]).expect("tiled");
    assert_eq!(
        &tiled.values()[..12],
        &[10, 20, 10, 20, 10, 20, 30, 40, 30, 40, 30, 40]
    );
    assert_eq!(&tiled.values()[12..], &tiled.values()[..12]);
}

#[test]
fn a_concatenation_reads_each_input_where_the_axis_holds_it() {
    let x = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let y = t(DType::I8, &[2, 2], &[2, 3, 5, 6]);
    let joined = concat(&[&x, &y, &x], 1, &[2, 8]).expect("joined");
    assert_eq!(
        joined.values(),
        &[1, 2, 3, 2, 3, 1, 2, 3, 4, 5, 6, 5, 6, 4, 5, 6]
    );
    let stacked = concat(&[&y, &y], 0, &[4, 2]).expect("joined");
    assert_eq!(stacked.values(), &[2, 3, 5, 6, 2, 3, 5, 6]);
}

#[test]
fn a_shape_operator_refuses_what_its_table_and_conditions_refuse() {
    let x = ty(DType::I8, &[2, 3]);
    let block = ty(DType::I8, &[2, 2]);
    let slice_of = |start: &[i64], size: &[i64], output| {
        refused(
            check_slice(x, &shape_t(start), &shape_t(size), output),
            Operator::Slice,
        )
    };
    assert_eq!(
        refused(
            check_slice(x, &t(DType::I32, &[2], &[0, 1]), &shape_t(&[2, 2]), block),
            Operator::Slice
        ),
        (Clause::Signature, "start is shape_t")
    );
    assert_eq!(
        slice_of(&[0], &[2, 2], block),
        (
            Clause::ErrorIf,
            "rank(shape1) != length(start) || rank(shape1) != length(size)"
        )
    );
    assert_eq!(
        slice_of(&[0, -1], &[2, 2], block),
        (Clause::ErrorIf, "start[index] < 0")
    );
    assert_eq!(
        slice_of(&[0, 1], &[2, 0], block),
        (Clause::ErrorIf, "size[index] <= 0")
    );
    assert_eq!(
        slice_of(&[0, 2], &[2, 2], block),
        (
            Clause::ErrorIf,
            "start[index] + size[index] > shape1[index]"
        )
    );
    assert_eq!(
        slice_of(&[0, 0], &[2, 3], block),
        (Clause::ErrorIf, "shape[index] != size[index]")
    );
    assert_eq!(
        check_slice(x, &shape_t(&[0, 1]), &shape_t(&[2, 2]), block),
        Ok(())
    );

    let k = t(DType::I8, &[1], &[0]);
    let padded = ty(DType::I8, &[3, 5]);
    assert_eq!(
        refused(
            check_pad(x, &shape_t(&[1, 0, 0]), &k, padded),
            Operator::Pad
        ),
        (
            Clause::Signature,
            "padding is shape_t of length 2 * rank(shape1)"
        )
    );
    assert_eq!(
        refused(
            check_pad(
                x,
                &shape_t(&[1, 0, 0, 2]),
                &t(DType::I16, &[1], &[0]),
                padded
            ),
            Operator::Pad
        ),
        (Clause::Signature, "pad_const is one value of in_out_t")
    );
    assert_eq!(
        refused(
            check_pad(x, &shape_t(&[1, 0, -1, 3]), &k, padded),
            Operator::Pad
        ),
        (
            Clause::ErrorIf,
            "padding[i * 2] < 0 || padding[(i * 2) + 1] < 0"
        )
    );
    assert_eq!(
        refused(
            check_pad(x, &shape_t(&[1, 0, 0, 1]), &k, padded),
            Operator::Pad
        ),
        (
            Clause::ErrorIf,
            "shape[i] != padding[i * 2] + shape1[i] + padding[(i * 2) + 1]"
        )
    );
    assert_eq!(check_pad(x, &shape_t(&[1, 0, 0, 2]), &k, padded), Ok(()));

    let tiled = ty(DType::I8, &[2, 6]);
    assert_eq!(
        refused(check_tile(x, &shape_t(&[1]), tiled), Operator::Tile),
        (
            Clause::Signature,
            "multiples is shape_t of length rank(shape1)"
        )
    );
    assert_eq!(
        refused(check_tile(x, &shape_t(&[2, 2]), tiled), Operator::Tile),
        (Clause::ErrorIf, "shape1[i] * multiples[i] != shape[i]")
    );
    assert_eq!(check_tile(x, &shape_t(&[1, 2]), tiled), Ok(()));

    let joined = ty(DType::I8, &[2, 6]);
    assert_eq!(
        refused(check_concat(&[], 0, joined), Operator::Concat),
        (Clause::ErrorIf, "input1 == []")
    );
    assert_eq!(
        refused(check_concat(&[x, x], 2, joined), Operator::Concat),
        (
            Clause::ErrorIf,
            "axis < 0 || axis >= max(1,rank(shapes1[0]))"
        )
    );
    assert_eq!(
        refused(
            check_concat(&[x, ty(DType::I8, &[3, 3])], 1, joined),
            Operator::Concat
        ),
        (
            Clause::ErrorIf,
            "shapes1[shape_index][axis_index] != shapes1[0][axis_index]"
        )
    );
    assert_eq!(
        refused(
            check_concat(&[x, x], 1, ty(DType::I8, &[2, 5])),
            Operator::Concat
        ),
        (Clause::ErrorIf, "axis_sum != shape[axis]")
    );
    assert_eq!(
        refused(
            check_concat(&[x, x], 1, ty(DType::I8, &[3, 6])),
            Operator::Concat
        ),
        (Clause::Require, "index[i] >= 0 && index[i] < shape[i]")
    );
    assert_eq!(
        refused(
            check_concat(&[x, ty(DType::I16, &[2, 3])], 1, joined),
            Operator::Concat
        ),
        (
            Clause::Signature,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, each input's and the output's"
        )
    );
    assert_eq!(check_concat(&[x, x], 1, joined), Ok(()));
    assert_eq!(check_concat(&[x, x], 1, ty(DType::I8, &[1, 6])), Ok(()));
}

#[test]
fn the_bounds_of_a_shape_operator_move_with_its_elements() {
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
    let corner = bounds::slice(&x, &shape_t(&[0, 1]), &shape_t(&[2, 2]), &[2, 2]).expect("bounds");
    assert_eq!(corner.of_element(0), Interval { least: 2, most: 3 });
    assert_eq!(
        corner.of_element(3),
        Interval {
            least: 10,
            most: 11
        }
    );
    let padded = bounds::pad(
        &x,
        &shape_t(&[1, 0, 0, 2]),
        &t(DType::I8, &[1], &[-7]),
        &[3, 5],
    )
    .expect("bounds");
    assert_eq!(padded.of_element(0), Interval::exactly(-7));
    assert_eq!(padded.of_element(6), Interval { least: 2, most: 3 });
    assert_eq!(padded.of_element(8), Interval::exactly(-7));
    let uniform = Bounds::of_type(ty(DType::I8, &[2, 3]));
    let padded_uniform = bounds::pad(
        &uniform,
        &shape_t(&[0, 0, 1, 0]),
        &t(DType::I8, &[1], &[5]),
        &[2, 4],
    )
    .expect("bounds");
    assert_eq!(padded_uniform.of_element(4), Interval::exactly(5));
    assert_eq!(padded_uniform.of_element(5), Interval::of_type(DType::I8));
    let tiled = bounds::tile(&x, &shape_t(&[1, 2]), &[2, 6]).expect("bounds");
    assert_eq!(tiled.of_element(4), Interval { least: 2, most: 3 });
    let joined = bounds::concat(&[&x, &uniform], 0, &[4, 3]).expect("bounds");
    assert_eq!(
        joined.of_element(5),
        Interval {
            least: 10,
            most: 11
        }
    );
    assert_eq!(joined.of_element(6), Interval::of_type(DType::I8));
}
