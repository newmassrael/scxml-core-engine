// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The pooling operators of TOSA 1.1.0, which slide a window of `kernel`
//! over the two spatial dimensions of an input of shape `[N,IH,IW,C]` by
//! `stride`, with `pad` rows and columns around the input that hold no
//! element, and fold the elements of each window the input holds into one.
//!
//! §tosa-2.3.3: AVG_POOL2D, the mean of the window's elements less the
//! input's zero point, divided by their number as `reciprocal_scale` and
//! `apply_scale_32` divide, plus the output's zero point, clipped to the
//! type.
//! §tosa-2.3.11: MAX_POOL2D, the greatest element of the window.
//!
//! A padding is less than the kernel along it, so the window of every
//! output element holds at least one element of the input.

use alloc::vec;

use crate::arith::{apply_add_s, apply_clip_s, apply_scale_32, apply_sub_s, count_leading_zeros};
use crate::tensor::{tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType};

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

/// The window a pooling operator slides, its attributes as its argument
/// table states them: `kernel`, `[kernel_y, kernel_x]`; `stride`,
/// `[stride_y, stride_x]`; and `pad`, `[pad_top, pad_bottom, pad_left,
/// pad_right]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window<'a> {
    pub kernel: &'a [i32],
    pub stride: &'a [i32],
    pub pad: &'a [i32],
}

/// The extents and the window the checks of a pooling operator admit: `N`
/// batches of `C` channels, the input's `[IH, IW]` and the output's
/// `[OH, OW]`, and the window, each of its attributes as an extent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pooling {
    pub n: usize,
    pub input: [usize; 2],
    pub output: [usize; 2],
    pub c: usize,
    pub kernel: [usize; 2],
    pub stride: [usize; 2],
    pub pad: [usize; 4],
}

impl Pooling {
    /// The coordinates of the input along `axis`, 0 for the rows and 1 for
    /// the columns, that the window of the output's coordinate `at` along it
    /// holds: from the first, included, to the second, excluded. The window
    /// begins `at * stride` past the padding's first row, so it holds the
    /// input's coordinates from that less the padding before the input, and
    /// `kernel` of them, of those the input has.
    pub(crate) fn span(self, axis: usize, at: usize) -> (usize, usize) {
        let (extent, kernel, stride, lead) = (
            self.input[axis],
            self.kernel[axis],
            self.stride[axis],
            self.pad[2 * axis],
        );
        let start = at * stride;
        (
            start.max(lead) - lead,
            (start + kernel).min(lead + extent) - lead,
        )
    }

    /// The number of the input's elements the window of the output's
    /// coordinates `[oy, ox]` holds.
    pub(crate) fn count(self, oy: usize, ox: usize) -> usize {
        let (rows, columns) = (self.span(0, oy), self.span(1, ox));
        (rows.1 - rows.0) * (columns.1 - columns.0)
    }
}

/// The attribute `list` as extents, refused by `condition` where it is not
/// of `length` values.
fn attribute<const LENGTH: usize>(
    operator: Operator,
    list: &[i32],
    condition: &'static str,
) -> Result<[i64; LENGTH], Invalid> {
    let values: [i32; LENGTH] = list
        .try_into()
        .map_err(|_| signature(operator, condition))?;
    Ok(values.map(i64::from))
}

/// The output's extent along a spatial dimension the window gives, as
/// `idiv_check(extent + lead + trail - kernel, stride) + 1` gives it, where
/// `idiv_check` refuses a quotient that is not exact.
fn spatial_extent(
    operator: Operator,
    extent: usize,
    lead: i64,
    trail: i64,
    kernel: i64,
    stride: i64,
    inexact: &'static str,
) -> Result<i64, Invalid> {
    let extent = i64::try_from(extent).map_err(|_| error_if(operator, inexact))?;
    let dividend = extent + lead + trail - kernel;
    if dividend % stride != 0 {
        return Err(error_if(operator, inexact));
    }
    Ok(dividend / stride + 1)
}

/// The conditions both pooling operators state, in the order the
/// specification states them, after the zero points of AVG_POOL2D: `kernel`,
/// `stride` and `pad` of their lengths; their `LEVEL_CHECK`s, which hold at
/// the level "No level", whose `MAX_KERNEL` and `MAX_STRIDE` are the most
/// value of `i32_t`; a kernel and a stride of 1 or more, a padding of 0 or
/// more and less than the kernel along it; and an output whose spatial
/// extents are those the window gives, its number of elements at the level.
fn plan_window(
    operator: Operator,
    input: &[usize],
    window: Window<'_>,
    output: &[usize],
) -> Result<Pooling, Invalid> {
    let [kernel_y, kernel_x] = attribute::<2>(
        operator,
        window.kernel,
        "kernel is [kernel_y, kernel_x], of shape [2]",
    )?;
    let [stride_y, stride_x] = attribute::<2>(
        operator,
        window.stride,
        "stride is [stride_y, stride_x], of shape [2]",
    )?;
    let [pad_top, pad_bottom, pad_left, pad_right] = attribute::<4>(
        operator,
        window.pad,
        "pad is [pad_top, pad_bottom, pad_left, pad_right], of shape [4]",
    )?;
    if kernel_y < 1 || kernel_x < 1 {
        return Err(error_if(operator, "kernel_y < 1 || kernel_x < 1"));
    }
    if stride_y < 1 || stride_x < 1 {
        return Err(error_if(operator, "stride_y < 1 || stride_x < 1"));
    }
    if pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0 {
        return Err(error_if(
            operator,
            "pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0",
        ));
    }
    if pad_right >= kernel_x || pad_left >= kernel_x {
        return Err(error_if(
            operator,
            "pad_right >= kernel_x || pad_left >= kernel_x",
        ));
    }
    if pad_top >= kernel_y || pad_bottom >= kernel_y {
        return Err(error_if(
            operator,
            "pad_top >= kernel_y || pad_bottom >= kernel_y",
        ));
    }
    let (&[n, ih, iw, c], &[_, oh, ow, _]) = (input, output) else {
        unreachable!("the argument table held both of rank 4")
    };
    let height = spatial_extent(
        operator,
        ih,
        pad_top,
        pad_bottom,
        kernel_y,
        stride_y,
        "idiv_check(IH + pad_top + pad_bottom - kernel_y, stride_y): input1 % input2 != 0",
    )?;
    if usize::try_from(height).ok() != Some(oh) {
        return Err(error_if(
            operator,
            "OH != idiv_check(IH + pad_top + pad_bottom - kernel_y, stride_y) + 1",
        ));
    }
    let width = spatial_extent(
        operator,
        iw,
        pad_left,
        pad_right,
        kernel_x,
        stride_x,
        "idiv_check(IW + pad_left + pad_right - kernel_x, stride_x): input1 % input2 != 0",
    )?;
    if usize::try_from(width).ok() != Some(ow) {
        return Err(error_if(
            operator,
            "OW != idiv_check(IW + pad_left + pad_right - kernel_x, stride_x) + 1",
        ));
    }
    if tensor_size(output).is_none() {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    // Each attribute is at least 0, by the conditions above.
    let extent = |value: i64| value as usize;
    Ok(Pooling {
        n,
        input: [ih, iw],
        output: [oh, ow],
        c,
        kernel: [extent(kernel_y), extent(kernel_x)],
        stride: [extent(stride_y), extent(stride_x)],
        pad: [
            extent(pad_top),
            extent(pad_bottom),
            extent(pad_left),
            extent(pad_right),
        ],
    })
}

/// The conditions of a pooling operator's argument table on its tensors:
/// `in_out_t` one of PRO-INT's modes of it, `i8_t` or `i16_t`, the
/// output's as the input's, an input of rank 4 and an output of rank 4 of
/// the input's batches and channels.
fn plan_tensors(
    operator: Operator,
    input: TensorType<'_>,
    output: TensorType<'_>,
    types: &'static str,
) -> Result<(), Invalid> {
    if !matches!(input.dtype, DType::I8 | DType::I16) || output.dtype != input.dtype {
        return Err(signature(operator, types));
    }
    let &[n, _, _, c] = input.shape else {
        return Err(signature(operator, "input is [N,IH,IW,C], of rank 4"));
    };
    if !matches!(output.shape, &[on, _, _, oc] if on == n && oc == c) {
        return Err(signature(operator, "output is [N,OH,OW,C], of rank 4"));
    }
    Ok(())
}

/// MAX_POOL2D's conditions, in the order the specification states them, and
/// the extents and the window they admit.
pub(crate) fn plan_max_pool2d(
    input: TensorType<'_>,
    window: Window<'_>,
    output: TensorType<'_>,
) -> Result<Pooling, Invalid> {
    let operator = Operator::MaxPool2d;
    plan_tensors(
        operator,
        input,
        output,
        "in_out_t is i8_t or i16_t, the output's as the input's",
    )?;
    plan_window(operator, input.shape, window, output.shape)
}

/// MAX_POOL2D's check: its types, its shapes and its window.
pub fn check_max_pool2d(
    input: TensorType<'_>,
    window: Window<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_max_pool2d(input, window, output).map(|_| ())
}

/// The offset of the element `[n, y, x, c]` of the input of `pooling`.
pub(crate) fn input_offset(pooling: Pooling, n: usize, y: usize, x: usize, c: usize) -> usize {
    ((n * pooling.input[0] + y) * pooling.input[1] + x) * pooling.c + c
}

/// MAX_POOL2D of `input` over `window` into `shape`, or the condition that
/// does not hold.
pub fn max_pool2d(input: &Tensor, window: Window<'_>, shape: &[usize]) -> Result<Tensor, Invalid> {
    let in_out_t = input.dtype();
    let pooling = plan_max_pool2d(
        input.tensor_type(),
        window,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let mut output = vec![0; tensor_size(shape).unwrap_or(0)];
    let mut at = 0;
    for n in 0..pooling.n {
        for oy in 0..pooling.output[0] {
            for ox in 0..pooling.output[1] {
                let (rows, columns) = (pooling.span(0, oy), pooling.span(1, ox));
                for c in 0..pooling.c {
                    let mut acc = in_out_t.minimum_s();
                    for y in rows.0..rows.1 {
                        for x in columns.0..columns.1 {
                            acc = acc.max(input.values()[input_offset(pooling, n, y, x, c)]);
                        }
                    }
                    output[at] = acc;
                    at += 1;
                }
            }
        }
    }
    Ok(Tensor::computed(in_out_t, shape.to_vec(), output))
}

/// What AVG_POOL2D's check derives: the extents and the window, and the zero
/// points of the input and of the output.
pub(crate) struct AvgPlan {
    pub pooling: Pooling,
    pub input_zp: i64,
    pub output_zp: i64,
}

/// AVG_POOL2D's conditions, in the order the specification states them, and
/// what they derive: its argument table's, the zero points one value of
/// `in_out_t` each, `acc_t` `i32_t`, then each zero point 0 unless
/// `in_out_t` is `i8_t`, then the window's.
pub(crate) fn plan_avg_pool2d(
    input: TensorType<'_>,
    input_zp: &Tensor,
    output_zp: &Tensor,
    window: Window<'_>,
    output: TensorType<'_>,
) -> Result<AvgPlan, Invalid> {
    let operator = Operator::AvgPool2d;
    plan_tensors(
        operator,
        input,
        output,
        "in_out_t is i8_t or i16_t, the output's as the input's, and acc_t i32_t",
    )?;
    let in_out_t = input.dtype;
    let input_zp = input_zp
        .scalar_of(in_out_t)
        .ok_or_else(|| signature(operator, "input_zp is one value of in_out_t"))?;
    let output_zp = output_zp
        .scalar_of(in_out_t)
        .ok_or_else(|| signature(operator, "output_zp is one value of in_out_t"))?;
    if in_out_t != DType::I8 && input_zp != 0 {
        return Err(error_if(
            operator,
            "!is_same<in_out_t,i8_t>() && input_zp != 0",
        ));
    }
    if in_out_t != DType::I8 && output_zp != 0 {
        return Err(error_if(
            operator,
            "!is_same<in_out_t,i8_t>() && output_zp != 0",
        ));
    }
    let pooling = plan_window(operator, input.shape, window, output.shape)?;
    Ok(AvgPlan {
        pooling,
        input_zp,
        output_zp,
    })
}

/// AVG_POOL2D's check: its types, its shapes, its zero points and its window.
pub fn check_avg_pool2d(
    input: TensorType<'_>,
    input_zp: &Tensor,
    output_zp: &Tensor,
    window: Window<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_avg_pool2d(input, input_zp, output_zp, window, output).map(|_| ())
}

/// The multiplier and the shift that divide by `count`
/// (`reciprocal_scale`): `k` the bits of `count - 1`, the multiplier
/// `((1 << 30) + 1) << k` divided by `count` and the shift `30 + k`. The
/// count is the number of elements of a window, at least 1, read as the
/// `uint32_t` `reciprocal_scale` takes; a count that is not one is the
/// `REQUIRE` of `operator` that fails. What a lowering of AVG_POOL2D
/// scales each window's sum by, so it divides as the evaluator does.
pub fn reciprocal_scale(operator: Operator, count: usize) -> Result<(i64, i64), Invalid> {
    let count = u32::try_from(count).map_err(|_| {
        Invalid::of(
            operator,
            Clause::Require,
            "reciprocal_scale: value is a value of uint32_t",
        )
    })?;
    if count == 0 {
        return Err(Invalid::of(
            operator,
            Clause::Require,
            "reciprocal_scale: value > 0",
        ));
    }
    let k = 32 - count_leading_zeros(i64::from(count) - 1);
    let numerator = ((1i64 << 30) + 1) << k;
    Ok((numerator / i64::from(count), 30 + k))
}

/// The element AVG_POOL2D writes of `acc`, the sum of the `count` elements
/// of its window less the input's zero point: divided by `count`, plus
/// `output_zp`, clipped to `in_out_t`.
pub(crate) fn averaged(
    acc: i64,
    count: usize,
    output_zp: i64,
    in_out_t: DType,
) -> Result<i64, Invalid> {
    let operator = Operator::AvgPool2d;
    let (multiplier, shift) = reciprocal_scale(operator, count)?;
    let acc = apply_scale_32(operator, acc, multiplier, shift, false)?;
    let acc = apply_add_s(operator, DType::I32, acc, output_zp)?;
    apply_clip_s(operator, acc, in_out_t.minimum_s(), in_out_t.maximum_s())
}

/// AVG_POOL2D of `input` over `window` into `shape`, with the zero points
/// `input_zp` and `output_zp`, or the condition that does not hold.
pub fn avg_pool2d(
    input: &Tensor,
    input_zp: &Tensor,
    output_zp: &Tensor,
    window: Window<'_>,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let operator = Operator::AvgPool2d;
    let in_out_t = input.dtype();
    let AvgPlan {
        pooling,
        input_zp,
        output_zp,
    } = plan_avg_pool2d(
        input.tensor_type(),
        input_zp,
        output_zp,
        window,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let mut output = vec![0; tensor_size(shape).unwrap_or(0)];
    let mut at = 0;
    for n in 0..pooling.n {
        for oy in 0..pooling.output[0] {
            for ox in 0..pooling.output[1] {
                let (rows, columns) = (pooling.span(0, oy), pooling.span(1, ox));
                for c in 0..pooling.c {
                    let mut acc = 0;
                    for y in rows.0..rows.1 {
                        for x in columns.0..columns.1 {
                            let value = input.values()[input_offset(pooling, n, y, x, c)];
                            let value = apply_sub_s(operator, DType::I32, value, input_zp)?;
                            acc = apply_add_s(operator, DType::I32, acc, value)?;
                        }
                    }
                    output[at] = averaged(acc, pooling.count(oy, ox), output_zp, in_out_t)?;
                    at += 1;
                }
            }
        }
    }
    Ok(Tensor::computed(in_out_t, shape.to_vec(), output))
}
