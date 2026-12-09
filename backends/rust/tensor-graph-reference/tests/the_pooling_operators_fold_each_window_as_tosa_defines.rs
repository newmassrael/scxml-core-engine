// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! AVG_POOL2D and MAX_POOL2D of TOSA 1.1.0 fold the elements of each window
//! the input holds, the padding holding none: the greatest of them, or their
//! sum less the input's zero point divided by their number as
//! `reciprocal_scale` and `apply_scale_32` divide, plus the output's zero
//! point and clipped. A condition of the specification that does not hold is
//! named, and the bounds hold every element the operators compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    avg_pool2d, check_avg_pool2d, check_max_pool2d, max_pool2d, Clause, DType, Invalid, Operator,
    Tensor, TensorType, Window,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// The window of `kernel`, `stride` and `pad`.
fn window<'a>(kernel: &'a [i32], stride: &'a [i32], pad: &'a [i32]) -> Window<'a> {
    Window {
        kernel,
        stride,
        pad,
    }
}

/// The zero point `value` of `dtype`.
fn zp(dtype: DType, value: i64) -> Tensor {
    t(dtype, &[1], &[value])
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

/// The 25 elements of the `[1, 5, 5, 1]` input the averages are worked on.
const GRID: [i64; 25] = [
    -30, 7, -17, 20, -4, -28, 9, -15, 22, -2, -26, 11, -13, 24, 0, -24, 13, -11, 26, 2, -22, 15,
    -9, 28, 4,
];

#[test]
fn a_max_pool_takes_the_greatest_element_each_window_holds() {
    let input = t(DType::I8, &[1, 3, 3, 1], &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let pooled = max_pool2d(
        &input,
        window(&[2, 2], &[1, 1], &[0, 0, 0, 0]),
        &[1, 2, 2, 1],
    )
    .expect("pooled");
    assert_eq!(pooled.values(), &[5, 6, 8, 9]);
    // Two channels, a row of padding above and a column after: the first
    // row of windows holds one row of the input, the last column one column.
    let channels = t(DType::I16, &[1, 2, 2, 2], &[1, -2, 3, -4, 5, -6, 7, -8]);
    let padded = max_pool2d(
        &channels,
        window(&[2, 2], &[1, 1], &[1, 0, 0, 1]),
        &[1, 2, 2, 2],
    )
    .expect("pooled");
    assert_eq!(padded.values(), &[3, -2, 3, -4, 7, -2, 7, -4]);
}

#[test]
fn an_average_pool_divides_by_the_elements_each_window_holds() {
    // A kernel of 3 by stride 2 over 5 with a padding of 1 around: the
    // windows hold 2, 3 and 2 rows and columns, 4, 6 or 9 elements, each
    // less the input's zero point 3, the output's zero point -2 added.
    let input = t(DType::I8, &[1, 5, 5, 1], &GRID);
    let pooled = avg_pool2d(
        &input,
        &zp(DType::I8, 3),
        &zp(DType::I8, -2),
        window(&[3, 3], &[2, 2], &[1, 1, 1, 1]),
        &[1, 3, 3, 1],
    )
    .expect("pooled");
    assert_eq!(pooled.values(), &[-16, -1, 4, -13, 2, 7, -10, 5, 10]);
    // reciprocal_scale's multiplier is a little above the reciprocal, so a
    // sum of -3 over two elements is -2, of 3 is 2, of -2 over three is -1.
    let average = |values: &[i64]| {
        let width = values.len();
        let kernel = [1, i32::try_from(width).expect("a kernel of i32_t")];
        avg_pool2d(
            &t(DType::I16, &[1, 1, width, 1], values),
            &zp(DType::I16, 0),
            &zp(DType::I16, 0),
            window(&kernel, &[1, 1], &[0, 0, 0, 0]),
            &[1, 1, 1, 1],
        )
        .expect("pooled")
        .values()[0]
    };
    assert_eq!(average(&[-1, -2]), -2);
    assert_eq!(average(&[1, 2]), 2);
    assert_eq!(average(&[-1, -1, 0]), -1);
    assert_eq!(average(&[1, 1, 0]), 1);
    // The output's zero point is added before the clip to the type.
    let clipped = avg_pool2d(
        &t(DType::I8, &[1, 1, 6, 1], &[-128, -128, -128, 127, 127, 127]),
        &zp(DType::I8, -128),
        &zp(DType::I8, -1),
        window(&[1, 3], &[1, 3], &[0, 0, 0, 0]),
        &[1, 1, 2, 1],
    )
    .expect("pooled");
    assert_eq!(clipped.values(), &[-1, 127]);
}

#[test]
fn a_pool_refuses_what_its_table_and_conditions_refuse() {
    let input = ty(DType::I8, &[1, 5, 5, 1]);
    let output = ty(DType::I8, &[1, 3, 3, 1]);
    let fits = window(&[3, 3], &[2, 2], &[1, 1, 1, 1]);
    let max = |input, window, output| {
        refused(check_max_pool2d(input, window, output), Operator::MaxPool2d)
    };
    assert_eq!(check_max_pool2d(input, fits, output), Ok(()));
    assert_eq!(
        max(
            ty(DType::I32, &[1, 5, 5, 1]),
            fits,
            ty(DType::I32, &[1, 3, 3, 1])
        ),
        (
            Clause::Signature,
            "in_out_t is i8_t or i16_t, the output's as the input's"
        )
    );
    assert_eq!(
        max(ty(DType::I8, &[5, 5, 1]), fits, output),
        (Clause::Signature, "input is [N,IH,IW,C], of rank 4")
    );
    assert_eq!(
        max(input, fits, ty(DType::I8, &[1, 3, 3, 2])),
        (Clause::Signature, "output is [N,OH,OW,C], of rank 4")
    );
    assert_eq!(
        max(input, window(&[3, 3, 1], &[2, 2], &[1, 1, 1, 1]), output),
        (
            Clause::Signature,
            "kernel is [kernel_y, kernel_x], of shape [2]"
        )
    );
    assert_eq!(
        max(input, window(&[0, 3], &[2, 2], &[1, 1, 1, 1]), output),
        (Clause::ErrorIf, "kernel_y < 1 || kernel_x < 1")
    );
    assert_eq!(
        max(input, window(&[3, 3], &[2, 0], &[1, 1, 1, 1]), output),
        (Clause::ErrorIf, "stride_y < 1 || stride_x < 1")
    );
    assert_eq!(
        max(input, window(&[3, 3], &[2, 2], &[1, 1, -1, 1]), output),
        (
            Clause::ErrorIf,
            "pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0"
        )
    );
    assert_eq!(
        max(input, window(&[3, 3], &[2, 2], &[1, 1, 1, 3]), output),
        (
            Clause::ErrorIf,
            "pad_right >= kernel_x || pad_left >= kernel_x"
        )
    );
    assert_eq!(
        max(input, window(&[3, 3], &[2, 2], &[3, 1, 1, 1]), output),
        (
            Clause::ErrorIf,
            "pad_top >= kernel_y || pad_bottom >= kernel_y"
        )
    );
    assert_eq!(
        max(input, window(&[3, 3], &[2, 2], &[1, 0, 1, 1]), output),
        (
            Clause::ErrorIf,
            "idiv_check(IH + pad_top + pad_bottom - kernel_y, stride_y): input1 % input2 != 0"
        )
    );
    assert_eq!(
        max(input, window(&[3, 3], &[1, 2], &[1, 1, 1, 1]), output),
        (
            Clause::ErrorIf,
            "OH != idiv_check(IH + pad_top + pad_bottom - kernel_y, stride_y) + 1"
        )
    );

    let avg = |input, input_zp: &Tensor, output_zp: &Tensor, output| {
        refused(
            check_avg_pool2d(input, input_zp, output_zp, fits, output),
            Operator::AvgPool2d,
        )
    };
    assert_eq!(
        check_avg_pool2d(input, &zp(DType::I8, 5), &zp(DType::I8, -5), fits, output),
        Ok(())
    );
    assert_eq!(
        avg(input, &zp(DType::I16, 0), &zp(DType::I8, 0), output),
        (Clause::Signature, "input_zp is one value of in_out_t")
    );
    let wide = ty(DType::I16, &[1, 5, 5, 1]);
    let wide_output = ty(DType::I16, &[1, 3, 3, 1]);
    assert_eq!(
        avg(wide, &zp(DType::I16, 1), &zp(DType::I16, 0), wide_output),
        (
            Clause::ErrorIf,
            "!is_same<in_out_t,i8_t>() && input_zp != 0"
        )
    );
    assert_eq!(
        avg(wide, &zp(DType::I16, 0), &zp(DType::I16, 1), wide_output),
        (
            Clause::ErrorIf,
            "!is_same<in_out_t,i8_t>() && output_zp != 0"
        )
    );
}

#[test]
fn a_window_with_padding_holds_at_least_one_element_and_counts_only_those() {
    // A padding below the kernel leaves every window an element: the corner
    // windows of a kernel of 2 padded by 1 hold one element each.
    let input = t(DType::I8, &[1, 2, 2, 1], &[8, 0, 0, 0]);
    let pooled = avg_pool2d(
        &input,
        &zp(DType::I8, 0),
        &zp(DType::I8, 0),
        window(&[2, 2], &[1, 1], &[1, 1, 1, 1]),
        &[1, 3, 3, 1],
    )
    .expect("pooled");
    assert_eq!(pooled.values(), &[8, 4, 0, 4, 2, 0, 0, 0, 0]);
}

#[test]
fn the_bounds_of_a_pool_hold_every_window_its_elements_can_fill() {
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
    // A row of three: [0, 1], [-5, 5] and [10, 20].
    let row = per_element(DType::I8, &[1, 1, 3, 1], &[(0, 1), (-5, 5), (10, 20)]);
    let greatest = bounds::max_pool2d(&row, window(&[1, 2], &[1, 1], &[0, 0, 0, 1]), &[1, 1, 3, 1])
        .expect("bounds");
    assert_eq!(greatest.of_element(0), Interval { least: 0, most: 5 });
    assert_eq!(
        greatest.of_element(1),
        Interval {
            least: 10,
            most: 20
        }
    );
    assert_eq!(
        greatest.of_element(2),
        Interval {
            least: 10,
            most: 20
        }
    );
    let averaged = bounds::avg_pool2d(
        &row,
        &zp(DType::I8, 0),
        &zp(DType::I8, 0),
        window(&[1, 2], &[1, 1], &[0, 0, 0, 1]),
        &[1, 1, 3, 1],
    )
    .expect("bounds");
    // [0 - 5, 1 + 5] over two is [-3, 3], the multiplier a little above
    // the reciprocal; the last window holds one element.
    assert_eq!(averaged.of_element(0), Interval { least: -3, most: 3 });
    assert_eq!(averaged.of_element(1), Interval { least: 3, most: 13 });
    assert_eq!(
        averaged.of_element(2),
        Interval {
            least: 10,
            most: 20
        }
    );

    // A window of 257 by 257 i16_t elements may sum past i32_t: the bounds
    // do not show apply_add_s to hold, and the evaluator fails it on the
    // least input.
    let shape = [1, 257, 257, 1];
    let whole = Bounds::of_type(ty(DType::I16, &shape));
    let wide = window(&[257, 257], &[1, 1], &[0, 0, 0, 0]);
    let zero = zp(DType::I16, 0);
    assert_eq!(
        refused(
            bounds::avg_pool2d(&whole, &zero, &zero, wide, &[1, 1, 1, 1]),
            Operator::AvgPool2d
        ),
        (Clause::Require, "apply_add_s: a + b is a value of in_t")
    );
    let least = t(DType::I16, &shape, &vec![-32768; 257 * 257]);
    assert_eq!(
        refused(
            avg_pool2d(&least, &zero, &zero, wide, &[1, 1, 1, 1]),
            Operator::AvgPool2d
        ),
        (Clause::Require, "apply_add_s: a + b is a value of in_t")
    );
    assert_eq!(
        bounds::max_pool2d(&whole, wide, &[1, 1, 1, 1])
            .expect("a greatest element needs no sum")
            .of_element(0),
        Interval::of_type(DType::I16)
    );
}

#[test]
fn every_element_a_pool_computes_is_within_its_bounds() {
    // The grid's elements as their own domains, and a draw of inputs from
    // within them: every pooled element is inside its interval.
    let intervals: Vec<Interval> = GRID
        .iter()
        .map(|&value| Interval {
            least: value - 3,
            most: value + 3,
        })
        .collect();
    let domain = Bounds::within(ty(DType::I8, &[1, 5, 5, 1]), intervals.clone()).expect("a domain");
    let fits = window(&[3, 3], &[2, 2], &[1, 1, 1, 1]);
    let (input_zp, output_zp) = (zp(DType::I8, 3), zp(DType::I8, -2));
    let averaged =
        bounds::avg_pool2d(&domain, &input_zp, &output_zp, fits, &[1, 3, 3, 1]).expect("bounds");
    let greatest = bounds::max_pool2d(&domain, fits, &[1, 3, 3, 1]).expect("bounds");
    for shift in -3..=3 {
        for (stride, offset) in [(1, 0), (2, 1), (3, 2)] {
            let values: Vec<i64> = intervals
                .iter()
                .enumerate()
                .map(|(at, interval)| {
                    let moved = if (at + offset) % stride == 0 {
                        shift
                    } else {
                        -shift
                    };
                    (interval.least + 3 + moved).clamp(interval.least, interval.most)
                })
                .collect();
            let input = t(DType::I8, &[1, 5, 5, 1], &values);
            let pooled =
                avg_pool2d(&input, &input_zp, &output_zp, fits, &[1, 3, 3, 1]).expect("pooled");
            let most = max_pool2d(&input, fits, &[1, 3, 3, 1]).expect("pooled");
            for at in 0..9 {
                assert!(
                    averaged.of_element(at).contains(pooled.values()[at]),
                    "{at}"
                );
                assert!(greatest.of_element(at).contains(most.values()[at]), "{at}");
            }
        }
    }
}
