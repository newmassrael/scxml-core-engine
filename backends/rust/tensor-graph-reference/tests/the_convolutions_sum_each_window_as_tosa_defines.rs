// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! CONV2D, CONV3D, DEPTHWISE_CONV2D and TRANSPOSE_CONV2D of TOSA 1.1.0 sum,
//! over the taps of each output element's window that read the input, the
//! input's element less its zero point times the weight's less its zero
//! point, in `acc_t`, and add the bias of the output's channel. A condition
//! of the specification that does not hold is named, and the bounds hold
//! every element the operators compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_convolution, convolution, Clause, Convolve, DType, Invalid, Operator, Tensor, TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// The window of `pad`, `stride` and `dilation`.
fn window<'a>(pad: &'a [i32], stride: &'a [i32], dilation: &'a [i32]) -> Convolve<'a> {
    Convolve {
        pad,
        stride,
        dilation,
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

/// The elements of the convolution `operator` of `input` by `weight`
/// plus `bias`, both zero points 0 but where `zps` gives them.
fn convolved(
    operator: Operator,
    (input, weight, bias): (&Tensor, &Tensor, &Tensor),
    zps: (i64, i64),
    attributes: Convolve<'_>,
    shape: &[usize],
) -> Vec<i64> {
    convolution(
        operator,
        input,
        weight,
        bias,
        &zp(input.dtype(), zps.0),
        &zp(weight.dtype(), zps.1),
        attributes,
        shape,
    )
    .expect("convolved")
    .values()
    .to_vec()
}

#[test]
fn a_convolution_sums_the_taps_of_each_window_that_read_the_input() {
    // A window of 2 by 2 over 3 by 3: (input - 1) * (weight + 1), the
    // weight [1, 2, 0, -1] read as [2, 3, 1, 0], plus 10.
    let grid = t(DType::I8, &[1, 3, 3, 1], &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let weight = t(DType::I8, &[1, 2, 2, 1], &[1, 2, 0, -1]);
    let bias = t(DType::I32, &[1], &[10]);
    assert_eq!(
        convolved(
            Operator::Conv2d,
            (&grid, &weight, &bias),
            (1, -1),
            window(&[0, 0, 0, 0], &[1, 1], &[1, 1]),
            &[1, 2, 2, 1],
        ),
        [16, 22, 34, 40]
    );
    // Padded by 1 before, by a stride of 2 and the taps 2 apart: the window
    // of the first element reads the input's element at 1, 1 alone, the
    // others at 1 or 3 along each dimension; two output channels, each of
    // its own bias.
    let sixteen: Vec<i64> = (1..=16).collect();
    let input = t(DType::I8, &[1, 4, 4, 1], &sixteen);
    let weight = t(DType::I8, &[2, 2, 2, 1], &[1, 2, 3, 4, -1, 0, 0, 1]);
    let bias = t(DType::I32, &[2], &[0, 100]);
    assert_eq!(
        convolved(
            Operator::Conv2d,
            (&input, &weight, &bias),
            (0, 0),
            window(&[1, 0, 1, 0], &[2, 2], &[2, 2]),
            &[1, 2, 2, 2],
        ),
        [24, 106, 50, 108, 68, 114, 128, 110]
    );
    // CONV3D: a window of 2 along the depth, [3, 4] by [1, 2], less 1.
    let depth = t(DType::I8, &[1, 2, 1, 1, 1], &[3, 4]);
    let weight = t(DType::I8, &[1, 2, 1, 1, 1], &[1, 2]);
    let bias = t(DType::I32, &[1], &[-1]);
    assert_eq!(
        convolved(
            Operator::Conv3d,
            (&depth, &weight, &bias),
            (0, 0),
            window(&[0; 6], &[1, 1, 1], &[1, 1, 1]),
            &[1, 1, 1, 1, 1],
        ),
        [10]
    );
}

#[test]
fn a_depthwise_convolution_reads_each_channel_alone() {
    // Two input channels of two output channels each: the output channel
    // `c * 2 + m` is the channel `c` times the weight's `[c, m]`.
    let input = t(DType::I8, &[1, 2, 2, 2], &[1, 2, 3, 4, 5, 6, 7, 8]);
    let weight = t(DType::I8, &[1, 1, 2, 2], &[1, -1, 10, 3]);
    let bias = t(DType::I32, &[4], &[0, 0, 0, 1000]);
    assert_eq!(
        convolved(
            Operator::DepthwiseConv2d,
            (&input, &weight, &bias),
            (0, 0),
            window(&[0, 0, 0, 0], &[1, 1], &[1, 1]),
            &[1, 2, 2, 4],
        ),
        [1, -1, 20, 1006, 3, -3, 40, 1012, 5, -5, 60, 1018, 7, -7, 80, 1024]
    );
}

#[test]
fn a_transposed_convolution_spreads_the_input_by_its_stride() {
    // The input [1, 2] spread 2 apart under the weight [1, 10, 100]: the
    // output at x sums the input at i by the weight at x - 2 * i.
    let input = t(DType::I8, &[1, 1, 2, 1], &[1, 2]);
    let weight = t(DType::I8, &[1, 1, 3, 1], &[1, 10, 100]);
    let bias = t(DType::I32, &[1], &[0]);
    let spread = |pad: &[i32], width: usize| {
        convolved(
            Operator::TransposeConv2d,
            (&input, &weight, &bias),
            (0, 0),
            window(pad, &[1, 2], &[]),
            &[1, 1, width, 1],
        )
    };
    assert_eq!(spread(&[0, 0, 0, 0], 5), [1, 10, 102, 20, 200]);
    // An out_pad below 0 drops the first column.
    assert_eq!(spread(&[0, 0, -1, 0], 4), [10, 102, 20, 200]);
}

#[test]
fn a_convolution_refuses_what_its_table_and_conditions_refuse() {
    let input = ty(DType::I8, &[1, 4, 4, 2]);
    let weight = ty(DType::I8, &[3, 3, 3, 2]);
    let bias = ty(DType::I32, &[3]);
    let output = ty(DType::I32, &[1, 4, 4, 3]);
    let fits = window(&[1, 1, 1, 1], &[1, 1], &[1, 1]);
    let zero = zp(DType::I8, 0);
    let conv = |input, weight, bias, input_zp: &Tensor, weight_zp: &Tensor, attributes, output| {
        refused(
            check_convolution(
                Operator::Conv2d,
                input,
                weight,
                bias,
                input_zp,
                weight_zp,
                attributes,
                output,
            ),
            Operator::Conv2d,
        )
    };
    assert_eq!(
        check_convolution(
            Operator::Conv2d,
            input,
            weight,
            bias,
            &zp(DType::I8, -3),
            &zp(DType::I8, 7),
            fits,
            output
        ),
        Ok(())
    );
    assert_eq!(
        conv(
            input,
            ty(DType::I16, &[3, 3, 3, 2]),
            bias,
            &zero,
            &zp(DType::I16, 0),
            fits,
            output
        )
        .1,
        "in_t, weight_t and out_t are of one mode: i8_t, i8_t and i32_t; i16_t, i8_t and \
         i48_t; or i8_t, i4_t and i32_t"
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            fits,
            ty(DType::I48, &[1, 4, 4, 3])
        ),
        (
            Clause::Signature,
            "output and bias are of out_t, the acc_t of the mode"
        )
    );
    assert_eq!(
        conv(
            ty(DType::I8, &[4, 4, 2]),
            weight,
            bias,
            &zero,
            &zero,
            fits,
            output
        ),
        (Clause::Signature, "input is [N,IH,IW,IC], of rank 4")
    );
    assert_eq!(
        conv(
            input,
            ty(DType::I8, &[3, 3, 3, 1]),
            bias,
            &zero,
            &zero,
            fits,
            output
        ),
        (
            Clause::Signature,
            "weight is [OC,KH,KW,IC], of rank 4, its IC the input's"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            fits,
            ty(DType::I32, &[1, 4, 4, 2])
        ),
        (
            Clause::Signature,
            "output is [N,OH,OW,OC], of rank 4, its N the input's and its OC the weight's"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            ty(DType::I32, &[1, 3]),
            &zero,
            &zero,
            fits,
            output
        ),
        (Clause::Signature, "bias is [BC], of rank 1")
    );
    assert_eq!(
        conv(input, weight, bias, &zp(DType::I16, 0), &zero, fits, output),
        (Clause::Signature, "input_zp is one value of in_t")
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[1, 1, 1], &[1, 1], &[1, 1]),
            output
        ),
        (
            Clause::Signature,
            "pad is [pad_top, pad_bottom, pad_left, pad_right], of shape [4]"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[1, 1, 1, 1], &[1, 1], &[i32::MAX, 1]),
            output
        ),
        (Clause::LevelCheck, "dilation_y * KH <= MAX_KERNEL")
    );
    let wide = ty(DType::I16, &[1, 4, 4, 2]);
    let wide_bias = ty(DType::I48, &[3]);
    let wide_output = ty(DType::I48, &[1, 4, 4, 3]);
    assert_eq!(
        conv(
            wide,
            weight,
            wide_bias,
            &zp(DType::I16, 1),
            &zero,
            fits,
            wide_output
        ),
        (Clause::ErrorIf, "!is_same<in_t,i8_t>() && input_zp != 0")
    );
    assert_eq!(
        conv(
            input,
            ty(DType::I4, &[3, 3, 3, 2]),
            bias,
            &zero,
            &zp(DType::I4, 1),
            fits,
            output
        ),
        (
            Clause::ErrorIf,
            "!is_same<weight_t,i8_t>() && weight_zp != 0"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[1, 1, -1, 1], &[1, 1], &[1, 1]),
            output
        ),
        (
            Clause::ErrorIf,
            "pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[1, 1, 1, 1], &[1, 0], &[1, 1]),
            output
        ),
        (Clause::ErrorIf, "stride_y < 1 || stride_x < 1")
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[1, 1, 1, 1], &[1, 1], &[0, 1]),
            output
        ),
        (Clause::ErrorIf, "dilation_y < 1 || dilation_x < 1")
    );
    assert_eq!(
        conv(input, weight, bias, &zero, &zero, window(&[1, 1, 1, 1], &[2, 1], &[1, 1]), output),
        (
            Clause::ErrorIf,
            "idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y): input1 % input2 != 0"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            bias,
            &zero,
            &zero,
            window(&[0, 0, 1, 1], &[1, 1], &[1, 1]),
            output
        ),
        (
            Clause::ErrorIf,
            "OH != idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y) + 1"
        )
    );
    assert_eq!(
        conv(
            input,
            weight,
            ty(DType::I32, &[2]),
            &zero,
            &zero,
            fits,
            output
        ),
        (Clause::ErrorIf, "BC != OC && BC != 1")
    );

    // TRANSPOSE_CONV2D: an out_pad of -KH or less, and the extent its
    // spread input and window give.
    let transposed = |pad: &[i32], output| {
        refused(
            check_convolution(
                Operator::TransposeConv2d,
                ty(DType::I8, &[1, 2, 2, 1]),
                ty(DType::I8, &[1, 3, 3, 1]),
                ty(DType::I32, &[1]),
                &zero,
                &zero,
                window(pad, &[2, 2], &[]),
                output,
            ),
            Operator::TransposeConv2d,
        )
    };
    assert_eq!(
        transposed(&[-3, 0, 0, 0], ty(DType::I32, &[1, 2, 5, 1])),
        (
            Clause::ErrorIf,
            "out_pad_top <= -KH || out_pad_bottom <= -KH"
        )
    );
    assert_eq!(
        transposed(&[0, 0, 0, 0], ty(DType::I32, &[1, 4, 5, 1])),
        (
            Clause::ErrorIf,
            "OH != (IH - 1) * stride_y + out_pad_top + out_pad_bottom + KH"
        )
    );
}

#[test]
fn the_bounds_of_a_convolution_hold_every_sum_its_window_can_reach() {
    // The input in [-2, 3] and the weight in [1, 4]: the one tap's product
    // is in [-8, 12], plus the bias 5.
    let input = Bounds::within(
        ty(DType::I8, &[1, 1, 1, 1]),
        vec![Interval { least: -2, most: 3 }],
    )
    .expect("a domain");
    let weight = Bounds::within(
        ty(DType::I8, &[1, 1, 1, 1]),
        vec![Interval { least: 1, most: 4 }],
    )
    .expect("a domain");
    let bias = Bounds::within(ty(DType::I32, &[1]), vec![Interval::exactly(5)]).expect("a domain");
    let zero = zp(DType::I8, 0);
    let one = window(&[0, 0, 0, 0], &[1, 1], &[1, 1]);
    let summed = bounds::convolution(
        Operator::Conv2d,
        &input,
        &weight,
        &bias,
        &zero,
        &zero,
        one,
        &[1, 1, 1, 1],
    )
    .expect("bounds");
    assert_eq!(
        summed.of_element(0),
        Interval {
            least: -3,
            most: 17
        }
    );

    // 131072 taps of i8_t, each up to 128 * 128, may sum to 1 << 31: the
    // bounds do not show apply_add_s to hold, and the evaluator fails it on
    // the least input and weight.
    let shape = [1, 1, 1, 131_072];
    let whole = Bounds::of_type(ty(DType::I8, &shape));
    let no_bias =
        Bounds::within(ty(DType::I32, &[1]), vec![Interval::exactly(0)]).expect("a domain");
    assert_eq!(
        refused(
            bounds::convolution(
                Operator::Conv2d,
                &whole,
                &whole,
                &no_bias,
                &zero,
                &zero,
                one,
                &[1, 1, 1, 1],
            ),
            Operator::Conv2d
        ),
        (Clause::Require, "apply_add_s: a + b is a value of in_t")
    );
    let least = t(DType::I8, &shape, &vec![-128; 131_072]);
    assert_eq!(
        refused(
            convolution(
                Operator::Conv2d,
                &least,
                &least,
                &t(DType::I32, &[1], &[0]),
                &zero,
                &zero,
                one,
                &[1, 1, 1, 1],
            ),
            Operator::Conv2d
        ),
        (Clause::Require, "apply_add_s: a + b is a value of in_t")
    );
}

#[test]
fn every_element_a_convolution_computes_is_within_its_bounds() {
    // Each element of the input and of the weight its own domain, and draws
    // from within them, for each convolution padded and spread: every
    // element is inside its interval.
    let around = |values: &[i64]| -> Vec<Interval> {
        values
            .iter()
            .map(|&value| Interval {
                least: value - 2,
                most: value + 2,
            })
            .collect()
    };
    let input_values: Vec<i64> = (0..18).map(|at| (at * 7) % 23 - 11).collect();
    let weight_values: Vec<i64> = (0..18).map(|at| (at * 5) % 13 - 6).collect();
    /// One convolution the bounds are held to: its operator, the shapes of
    /// its input and its weights, its padding and stride, and the shape it
    /// writes.
    struct Case {
        operator: Operator,
        input_shape: [usize; 4],
        weight_shape: [usize; 4],
        pad: &'static [i32],
        stride: &'static [i32],
        shape: [usize; 4],
    }
    let cases = [
        Case {
            operator: Operator::Conv2d,
            input_shape: [1, 3, 3, 2],
            weight_shape: [1, 3, 3, 2],
            pad: &[1, 1, 1, 1],
            stride: &[1, 1],
            shape: [1, 3, 3, 1],
        },
        Case {
            operator: Operator::DepthwiseConv2d,
            input_shape: [1, 3, 3, 2],
            weight_shape: [3, 3, 2, 1],
            pad: &[1, 1, 1, 1],
            stride: &[1, 1],
            shape: [1, 3, 3, 2],
        },
        Case {
            operator: Operator::TransposeConv2d,
            input_shape: [1, 3, 3, 2],
            weight_shape: [1, 3, 3, 2],
            pad: &[-1, 0, 0, -1],
            stride: &[2, 2],
            shape: [1, 6, 6, 1],
        },
    ];
    let input_zp = zp(DType::I8, 1);
    let weight_zp = zp(DType::I8, -1);
    for Case {
        operator,
        input_shape,
        weight_shape,
        pad,
        stride,
        shape,
    } in cases
    {
        let dilation: &[i32] = if operator == Operator::TransposeConv2d {
            &[]
        } else {
            &[1, 1]
        };
        let attributes = window(pad, stride, dilation);
        let channels = shape[3];
        let bias_values: Vec<i64> = (0..channels).map(|at| at as i64 * 3 - 1).collect();
        let domain = |dtype, shape: &[usize], values: &[i64]| {
            Bounds::within(ty(dtype, shape), around(values)).expect("a domain")
        };
        let held = bounds::convolution(
            operator,
            &domain(DType::I8, &input_shape, &input_values),
            &domain(DType::I8, &weight_shape, &weight_values),
            &domain(DType::I32, &[channels], &bias_values),
            &input_zp,
            &weight_zp,
            attributes,
            &shape,
        )
        .expect("bounds");
        for shift in -2..=2 {
            let moved = |values: &[i64], apart: usize| -> Vec<i64> {
                values
                    .iter()
                    .enumerate()
                    .map(|(at, &value)| {
                        if at % apart == 0 {
                            value + shift
                        } else {
                            value - shift
                        }
                    })
                    .collect()
            };
            let computed = convolution(
                operator,
                &t(DType::I8, &input_shape, &moved(&input_values, 2)),
                &t(DType::I8, &weight_shape, &moved(&weight_values, 3)),
                &t(DType::I32, &[channels], &moved(&bias_values, 1)),
                &input_zp,
                &weight_zp,
                attributes,
                &shape,
            )
            .expect("convolved");
            for (at, &value) in computed.values().iter().enumerate() {
                assert!(
                    held.of_element(at).contains(value),
                    "{} {at}: {value} in {:?}",
                    operator.name(),
                    held.of_element(at)
                );
            }
        }
    }
}
