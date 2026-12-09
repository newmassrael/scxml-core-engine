// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The convolutions of TOSA 1.1.0, each the sum, over the taps of the window
//! of an output element, of an element of the input less the input's zero
//! point times an element of the weight less the weight's zero point, in
//! `acc_t`, plus the bias of the output's channel.
//!
//! §tosa-2.3.5: CONV2D, a window of `[KH, KW]` over `[N,IH,IW,IC]` slid by
//! `stride` with `pad` around the input and its taps `dilation` apart,
//! each output channel reading every input channel.
//! §tosa-2.3.6: CONV3D, the same over a depth as well.
//! §tosa-2.3.7: DEPTHWISE_CONV2D, each input channel `c` read by `M`
//! output channels `c * M + m` of its own.
//! §tosa-2.3.14: TRANSPOSE_CONV2D, the input spread `stride` apart and
//! read by the window turned around, `out_pad` before and after the first
//! and the last element of the input.
//!
//! A tap whose coordinate is outside the input reads nothing and adds
//! nothing: an integer result is exact, so `tosa_extra_multiplies`, which
//! multiplies a 0 by the weight there, is the same function.

use alloc::vec;
use alloc::vec::Vec;

use crate::arith::{apply_add_s, apply_mul_s, apply_sub_s};
use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
};

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

fn level_check(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::LevelCheck, condition)
}

/// The attributes of a convolution as its argument table states them:
/// `pad`, TRANSPOSE_CONV2D's `out_pad`, the padding before and after the
/// input along each spatial dimension in turn; `stride`; and `dilation`,
/// which TRANSPOSE_CONV2D has none of and is given empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Convolve<'a> {
    pub pad: &'a [i32],
    pub stride: &'a [i32],
    pub dilation: &'a [i32],
}

/// The most of a spatial dimension's count: CONV3D's depth, rows and
/// columns.
const MOST_AXES: usize = 3;

/// The most rank of a convolution's input, weight and output, CONV3D's.
pub(crate) const MOST_RANK: usize = MOST_AXES + 2;

/// What the checks of a convolution admit: the extents and the window, each
/// attribute as an integer, and the zero points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Convolution {
    pub operator: Operator,
    /// `acc_t`, which is `out_t`.
    pub acc_t: DType,
    pub n: usize,
    /// The input's spatial extents, `[IH, IW]` or `[ID, IH, IW]`.
    pub input: Vec<usize>,
    /// The output's spatial extents.
    pub output: Vec<usize>,
    /// The weight's spatial extents, `[KH, KW]` or `[KD, KH, KW]`.
    pub kernel: Vec<usize>,
    pub stride: Vec<usize>,
    /// 1 along each dimension of TRANSPOSE_CONV2D.
    pub dilation: Vec<usize>,
    /// The padding before the input along each spatial dimension:
    /// `pad_top`, `pad_left`, or TRANSPOSE_CONV2D's `out_pad_top` and
    /// `out_pad_left`, which may be below 0.
    pub before: Vec<i64>,
    /// The padding after it.
    pub after: Vec<i64>,
    /// `IC`, or DEPTHWISE_CONV2D's `C`.
    pub channels: usize,
    /// DEPTHWISE_CONV2D's `M`, the output channels of each input channel; 1
    /// for the others.
    pub multiplier: usize,
    /// `OC`, or DEPTHWISE_CONV2D's `C * M`.
    pub out_channels: usize,
    /// `BC`, 1 where the bias is broadcast.
    pub bias_channels: usize,
    pub input_zp: i64,
    pub weight_zp: i64,
}

impl Convolution {
    pub(crate) fn depthwise(&self) -> bool {
        self.operator == Operator::DepthwiseConv2d
    }

    pub(crate) fn transposed(&self) -> bool {
        self.operator == Operator::TransposeConv2d
    }

    /// The number of taps of each output element's window: the weight's
    /// spatial elements, each over every input channel but where
    /// DEPTHWISE_CONV2D reads its channel alone.
    pub(crate) fn taps(&self) -> usize {
        let spatial: usize = self.kernel.iter().product();
        if self.depthwise() {
            spatial
        } else {
            spatial * self.channels
        }
    }

    /// The coordinate of the input along `axis` that the tap at the
    /// weight's coordinate `k` of the output's coordinate `at` reads, or
    /// `None` where it is not of the input: `at * stride - before + k *
    /// dilation`, or for TRANSPOSE_CONV2D `(at - before - k) / stride`
    /// where that is a whole coordinate of the input.
    pub(crate) fn reads(&self, axis: usize, at: usize, k: usize) -> Option<usize> {
        // An extent is a `usize` and an attribute an `i32_t`, so no term
        // leaves `i128`.
        let wide = |value: usize| value as i128;
        let (at, k, before) = (wide(at), wide(k), i128::from(self.before[axis]));
        let stride = wide(self.stride[axis]);
        let coordinate = if self.transposed() {
            let spread = at - before - k;
            if spread < 0 || spread % stride != 0 {
                return None;
            }
            spread / stride
        } else {
            at * stride - before + k * wide(self.dilation[axis])
        };
        (0..wide(self.input[axis]))
            .contains(&coordinate)
            .then_some(coordinate as usize)
    }

    /// The indices of the input element and of the weight element that the
    /// tap `t` of the output element at `index` (`[n, spatial.., oc]`)
    /// multiplies, written to `input` and `weight`; `false` where the tap
    /// reads no element of the input. The taps are in the order the
    /// operation function reads them, the weight's spatial coordinates and
    /// then its input channel.
    pub(crate) fn tap(
        &self,
        index: &[usize],
        t: usize,
        input: &mut [usize],
        weight: &mut [usize],
    ) -> bool {
        let axes = self.kernel.len();
        let oc = index[axes + 1];
        let (mut rest, ic) = if self.depthwise() {
            (t, oc / self.multiplier)
        } else {
            (t / self.channels, t % self.channels)
        };
        let mut kernel = [0usize; MOST_AXES];
        for (slot, &extent) in kernel[..axes].iter_mut().zip(&self.kernel).rev() {
            *slot = rest % extent;
            rest /= extent;
        }
        input[0] = index[0];
        let window = index[1..=axes].iter().zip(&kernel[..axes]);
        for (axis, (&at, &k)) in window.enumerate() {
            match self.reads(axis, at, k) {
                Some(coordinate) => input[axis + 1] = coordinate,
                None => return false,
            }
        }
        input[axes + 1] = ic;
        if self.depthwise() {
            weight[..axes].copy_from_slice(&kernel[..axes]);
            weight[axes] = ic;
            weight[axes + 1] = oc % self.multiplier;
        } else {
            weight[0] = oc;
            weight[1..=axes].copy_from_slice(&kernel[..axes]);
            weight[axes + 1] = ic;
        }
        true
    }

    /// The bias of the output channel `oc`, at 0 where it is broadcast.
    pub(crate) fn bias_at(&self, oc: usize) -> usize {
        if self.bias_channels == 1 {
            0
        } else {
            oc
        }
    }
}

/// The conditions an operator's attribute `list` states of its length.
fn attribute(
    operator: Operator,
    list: &[i32],
    length: usize,
    condition: &'static str,
) -> Result<Vec<i64>, Invalid> {
    if list.len() != length {
        return Err(signature(operator, condition));
    }
    Ok(list.iter().map(|&value| i64::from(value)).collect())
}

/// What each convolution's table and conditions say, by the operator: the
/// spatial dimensions it slides over, the text of each condition.
struct Statement {
    axes: usize,
    input: &'static str,
    weight: &'static str,
    output: &'static str,
    pad: &'static str,
    stride: &'static str,
    dilation: &'static str,
    pad_below: &'static str,
    stride_below: &'static str,
    dilation_below: &'static str,
    /// The level's condition on each dimension's reach, `dilation * K`.
    reach: [&'static str; MOST_AXES],
    /// The exact quotient and the extent the output's spatial dimensions are.
    inexact: [&'static str; MOST_AXES],
    extent: [&'static str; MOST_AXES],
    bias: &'static str,
}

const CONV2D: Statement = Statement {
    axes: 2,
    input: "input is [N,IH,IW,IC], of rank 4",
    weight: "weight is [OC,KH,KW,IC], of rank 4, its IC the input's",
    output: "output is [N,OH,OW,OC], of rank 4, its N the input's and its OC the weight's",
    pad: "pad is [pad_top, pad_bottom, pad_left, pad_right], of shape [4]",
    stride: "stride is [stride_y, stride_x], of shape [2]",
    dilation: "dilation is [dilation_y, dilation_x], of shape [2]",
    pad_below: "pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0",
    stride_below: "stride_y < 1 || stride_x < 1",
    dilation_below: "dilation_y < 1 || dilation_x < 1",
    reach: [
        "dilation_y * KH <= MAX_KERNEL",
        "dilation_x * KW <= MAX_KERNEL",
        "",
    ],
    inexact: [
        "idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y): input1 % input2 != 0",
        "idiv_check(IW - 1 + pad_left + pad_right - (KW - 1) * dilation_x, stride_x): input1 % input2 != 0",
        "",
    ],
    extent: [
        "OH != idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y) + 1",
        "OW != idiv_check(IW - 1 + pad_left + pad_right - (KW - 1) * dilation_x, stride_x) + 1",
        "",
    ],
    bias: "BC != OC && BC != 1",
};

const CONV3D: Statement = Statement {
    axes: 3,
    input: "input is [N,ID,IH,IW,IC], of rank 5",
    weight: "weight is [OC,KD,KH,KW,IC], of rank 5, its IC the input's",
    output: "output is [N,OD,OH,OW,OC], of rank 5, its N the input's and its OC the weight's",
    pad: "pad is [pad_d0, pad_d1, pad_top, pad_bottom, pad_left, pad_right], of shape [6]",
    stride: "stride is [stride_d, stride_y, stride_x], of shape [3]",
    dilation: "dilation is [dilation_d, dilation_y, dilation_x], of shape [3]",
    pad_below: "pad_d0 < 0 || pad_d1 < 0 || pad_top < 0 || pad_bottom < 0 || pad_left < 0 || pad_right < 0",
    stride_below: "stride_d < 1 || stride_y < 1 || stride_x < 1",
    dilation_below: "dilation_d < 1 || dilation_y < 1 || dilation_x < 1",
    reach: [
        "dilation_d * KD <= MAX_KERNEL",
        "dilation_y * KH <= MAX_KERNEL",
        "dilation_x * KW <= MAX_KERNEL",
    ],
    inexact: [
        "idiv_check(ID - 1 + pad_d0 + pad_d1 - (KD - 1) * dilation_d, stride_d): input1 % input2 != 0",
        "idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y): input1 % input2 != 0",
        "idiv_check(IW - 1 + pad_left + pad_right - (KW - 1) * dilation_x, stride_x): input1 % input2 != 0",
    ],
    extent: [
        "OD != idiv_check(ID - 1 + pad_d0 + pad_d1 - (KD - 1) * dilation_d, stride_d) + 1",
        "OH != idiv_check(IH - 1 + pad_top + pad_bottom - (KH - 1) * dilation_y, stride_y) + 1",
        "OW != idiv_check(IW - 1 + pad_left + pad_right - (KW - 1) * dilation_x, stride_x) + 1",
    ],
    bias: "BC != OC && BC != 1",
};

const DEPTHWISE_CONV2D: Statement = Statement {
    input: "input is [N,IH,IW,C], of rank 4",
    weight: "weight is [KH,KW,C,M], of rank 4, its C the input's",
    output: "output is [N,OH,OW,C*M], of rank 4, its N the input's",
    bias: "BC != C*M && BC != 1",
    ..CONV2D
};

const TRANSPOSE_CONV2D: Statement = Statement {
    pad: "out_pad is [out_pad_top, out_pad_bottom, out_pad_left, out_pad_right], of shape [4]",
    dilation: "",
    pad_below: "",
    dilation_below: "",
    reach: ["KH <= MAX_KERNEL", "KW <= MAX_KERNEL", ""],
    inexact: ["", "", ""],
    extent: [
        "OH != (IH - 1) * stride_y + out_pad_top + out_pad_bottom + KH",
        "OW != (IW - 1) * stride_x + out_pad_left + out_pad_right + KW",
        "",
    ],
    ..CONV2D
};

/// TRANSPOSE_CONV2D's conditions on its `out_pad`, each spatial
/// dimension's in turn.
const OUT_PAD_BELOW: [&str; 2] = [
    "out_pad_top <= -KH || out_pad_bottom <= -KH",
    "out_pad_left <= -KW || out_pad_right <= -KW",
];

/// The modes of a convolution's Supported Data Types table of PRO-INT and its
/// Complete extensions: `in_t`, `weight_t`, and `out_t`, which is `acc_t`.
const MODES: [(DType, DType, DType); 3] = [
    (DType::I8, DType::I8, DType::I32),
    (DType::I16, DType::I8, DType::I48),
    (DType::I8, DType::I4, DType::I32),
];

/// A convolution's conditions, in the order the specification states them:
/// its argument table's on its tensors, its zero points and its attributes;
/// its `LEVEL_CHECK`s, the reach of each dimension of the window at most
/// `MAX_KERNEL`, the most value of `i32_t` at the level "No level", whose
/// `MAX_STRIDE` and every other padding's limit an `i32_t` attribute
/// holds; and its `ERROR_IF`s.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_convolution(
    operator: Operator,
    input: TensorType<'_>,
    weight: TensorType<'_>,
    bias: TensorType<'_>,
    input_zp: &Tensor,
    weight_zp: &Tensor,
    attributes: Convolve<'_>,
    output: TensorType<'_>,
) -> Result<Convolution, Invalid> {
    let statement = match operator {
        Operator::Conv2d => CONV2D,
        Operator::Conv3d => CONV3D,
        Operator::DepthwiseConv2d => DEPTHWISE_CONV2D,
        Operator::TransposeConv2d => TRANSPOSE_CONV2D,
        _ => unreachable!("only a convolution is planned as one"),
    };
    let axes = statement.axes;
    let Some(&(_, _, acc_t)) = MODES
        .iter()
        .find(|&&(in_t, weight_t, _)| input.dtype == in_t && weight.dtype == weight_t)
    else {
        return Err(signature(
            operator,
            "in_t, weight_t and out_t are of one mode: i8_t, i8_t and i32_t; i16_t, i8_t \
             and i48_t; or i8_t, i4_t and i32_t",
        ));
    };
    if output.dtype != acc_t || bias.dtype != acc_t {
        return Err(signature(
            operator,
            "output and bias are of out_t, the acc_t of the mode",
        ));
    }
    if input.shape.len() != axes + 2 {
        return Err(signature(operator, statement.input));
    }
    let (n, channels) = (input.shape[0], input.shape[axes + 1]);
    let (kernel, multiplier, out_channels) = match weight.shape {
        shape if shape.len() != axes + 2 => return Err(signature(operator, statement.weight)),
        &[kh, kw, c, m] if operator == Operator::DepthwiseConv2d => {
            if c != channels {
                return Err(signature(operator, statement.weight));
            }
            (vec![kh, kw], m, c * m)
        }
        shape => {
            if shape[axes + 1] != channels {
                return Err(signature(operator, statement.weight));
            }
            (shape[1..=axes].to_vec(), 1, shape[0])
        }
    };
    if output.shape.len() != axes + 2
        || output.shape[0] != n
        || output.shape[axes + 1] != out_channels
    {
        return Err(signature(operator, statement.output));
    }
    let &[bias_channels] = bias.shape else {
        return Err(signature(operator, "bias is [BC], of rank 1"));
    };
    let input_zp = input_zp
        .scalar_of(input.dtype)
        .ok_or_else(|| signature(operator, "input_zp is one value of in_t"))?;
    let weight_zp = weight_zp
        .scalar_of(weight.dtype)
        .ok_or_else(|| signature(operator, "weight_zp is one value of weight_t"))?;
    let pad = attribute(operator, attributes.pad, 2 * axes, statement.pad)?;
    let stride = attribute(operator, attributes.stride, axes, statement.stride)?;
    let dilation = if operator == Operator::TransposeConv2d {
        vec![1; axes]
    } else {
        attribute(operator, attributes.dilation, axes, statement.dilation)?
    };
    for ((&apart, &k), condition) in dilation.iter().zip(&kernel).zip(statement.reach) {
        // An extent is a `usize` and a dilation an `i32_t`, so the product
        // is an `i128`.
        if i128::from(apart) * k as i128 > i128::from(i32::MAX) {
            return Err(level_check(operator, condition));
        }
    }
    if input.dtype != DType::I8 && input_zp != 0 {
        return Err(error_if(operator, "!is_same<in_t,i8_t>() && input_zp != 0"));
    }
    if weight.dtype != DType::I8 && weight_zp != 0 {
        return Err(error_if(
            operator,
            "!is_same<weight_t,i8_t>() && weight_zp != 0",
        ));
    }
    // An extent the level admits with the reach above is below `1 << 63`.
    let extent = |value: usize| value as i64;
    if operator == Operator::TransposeConv2d {
        for ((pads, &k), condition) in pad.chunks(2).zip(&kernel).zip(OUT_PAD_BELOW) {
            if pads.iter().any(|&value| value <= -extent(k)) {
                return Err(error_if(operator, condition));
            }
        }
    } else if pad.iter().any(|&value| value < 0) {
        return Err(error_if(operator, statement.pad_below));
    }
    if stride.iter().any(|&value| value < 1) {
        return Err(error_if(operator, statement.stride_below));
    }
    if dilation.iter().any(|&value| value < 1) {
        return Err(error_if(operator, statement.dilation_below));
    }
    let dimensions = input.shape[1..=axes]
        .iter()
        .zip(&output.shape[1..=axes])
        .zip(kernel.iter().zip(pad.chunks(2)))
        .zip(stride.iter().zip(&dilation))
        .zip(statement.inexact.iter().zip(statement.extent));
    for ((((&i, &o), (&k, pads)), (&s, &d)), (&inexact, wrong)) in dimensions {
        let (i, k, padded) = (extent(i), extent(k), pads[0] + pads[1]);
        let expected = if operator == Operator::TransposeConv2d {
            (i - 1) * s + padded + k
        } else {
            let dividend = i - 1 + padded - (k - 1) * d;
            if dividend % s != 0 {
                return Err(error_if(operator, inexact));
            }
            dividend / s + 1
        };
        if usize::try_from(expected).ok() != Some(o) {
            return Err(error_if(operator, wrong));
        }
    }
    if bias_channels != out_channels && bias_channels != 1 {
        return Err(error_if(operator, statement.bias));
    }
    if tensor_size(output.shape).is_none() {
        return Err(level_check(
            operator,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    // A stride and a dilation are at least 1 by the conditions above.
    let whole = |values: Vec<i64>| -> Vec<usize> {
        values.into_iter().map(|value| value as usize).collect()
    };
    Ok(Convolution {
        operator,
        acc_t,
        n,
        input: input.shape[1..=axes].to_vec(),
        output: output.shape[1..=axes].to_vec(),
        kernel,
        stride: whole(stride),
        dilation: whole(dilation),
        before: pad.iter().step_by(2).copied().collect(),
        after: pad.iter().skip(1).step_by(2).copied().collect(),
        channels,
        multiplier,
        out_channels,
        bias_channels,
        input_zp,
        weight_zp,
    })
}

/// A convolution's check: its types, its shapes, its zero points and its
/// window. `operator` is CONV2D, CONV3D, DEPTHWISE_CONV2D or
/// TRANSPOSE_CONV2D.
#[allow(clippy::too_many_arguments)]
pub fn check_convolution(
    operator: Operator,
    input: TensorType<'_>,
    weight: TensorType<'_>,
    bias: TensorType<'_>,
    input_zp: &Tensor,
    weight_zp: &Tensor,
    attributes: Convolve<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_convolution(
        operator, input, weight, bias, input_zp, weight_zp, attributes, output,
    )
    .map(|_| ())
}

/// The convolution `operator` of `input` by `weight`, plus `bias`, into
/// `shape`, or the condition that does not hold: each output element the
/// sum, in `acc_t`, over its window's taps that read the input, of the
/// input's element less `input_zp` times the weight's less `weight_zp`,
/// where `apply_sub_s` requires each difference and `apply_add_s` each
/// partial sum to stay in it, then plus the bias of its channel, which
/// `apply_add_s` requires of `out_t`.
#[allow(clippy::too_many_arguments)]
pub fn convolution(
    operator: Operator,
    input: &Tensor,
    weight: &Tensor,
    bias: &Tensor,
    input_zp: &Tensor,
    weight_zp: &Tensor,
    attributes: Convolve<'_>,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let plan = plan_convolution(
        operator,
        input.tensor_type(),
        weight.tensor_type(),
        bias.tensor_type(),
        input_zp,
        weight_zp,
        attributes,
        TensorType {
            dtype: bias.dtype(),
            shape,
        },
    )?;
    let acc_t = plan.acc_t;
    let rank = shape.len();
    let size = tensor_size(shape).unwrap_or(0);
    let mut output = vec![0; size];
    let (mut input_at, mut weight_at) = ([0usize; MOST_RANK], [0usize; MOST_RANK]);
    for (offset, element) in output.iter_mut().enumerate() {
        let index = index_of(shape, offset);
        let mut acc = 0;
        for t in 0..plan.taps() {
            if !plan.tap(&index, t, &mut input_at[..rank], &mut weight_at[..rank]) {
                continue;
            }
            let value = input.values()[offset_of(input.shape(), &input_at[..rank])];
            let value = apply_sub_s(operator, acc_t, value, plan.input_zp)?;
            let weight_el = weight.values()[offset_of(weight.shape(), &weight_at[..rank])];
            let weight_el = apply_sub_s(operator, acc_t, weight_el, plan.weight_zp)?;
            acc = apply_add_s(operator, acc_t, acc, apply_mul_s(acc_t, value, weight_el))?;
        }
        let channel = plan.bias_at(index[rank - 1]);
        *element = apply_add_s(operator, acc_t, acc, bias.values()[channel])?;
    }
    Ok(Tensor::computed(acc_t, shape.to_vec(), output))
}
