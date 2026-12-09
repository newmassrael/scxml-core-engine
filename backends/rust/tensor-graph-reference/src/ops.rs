// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admitted operators, each its operation function in TOSA 1.1.0.
//!
//! A condition the operation function states inside its loop over the
//! elements, and that reads no element, is judged once before the first
//! element, so a tensor of no element is held to it too.
//!
//! Each operator's conditions on its arguments' types, on its attributes and
//! on the values of its compile time constants are its check (`check_add`,
//! `check_matmul`, ...), which reads no element of a variable input: what a
//! graph is refused for when it is read, before any value of it is computed.
//! The operator itself calls its check first, so the two never disagree.
//! The output is an argument of each check, as it is of the operator in the
//! specification: of the type and shape the operator defines.

use alloc::vec;
use alloc::vec::Vec;

use crate::arith::{
    apply_add_s, apply_clip_s, apply_clip_u32, apply_mul_s, apply_scale_16, apply_scale_32,
    apply_sub_s, truncate, zero_extend,
};
use crate::tensor::{
    apply_broadcast, broadcast_matmul_batch_shape, broadcast_shape, index_of, offset_of,
    right_align_matmul_batch_shape, tensor_size, Clause, DType, Invalid, Operator, Tensor,
    TensorType, MAX_RANK,
};

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

fn level_check(operator: Operator, rank: usize) -> Result<(), Invalid> {
    if rank > MAX_RANK {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "rank(shape) <= MAX_RANK",
        ));
    }
    Ok(())
}

/// The number of elements of an output of `shape`, refused by the level
/// where it is too many.
fn output_size(operator: Operator, shape: &[usize]) -> Result<usize, Invalid> {
    match tensor_size(shape) {
        Some(size) => Ok(size),
        None => Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        )),
    }
}

/// The one value of a zero point, a tensor of shape `[1]` of `dtype`.
fn zero_point(
    operator: Operator,
    zp: &Tensor,
    dtype: DType,
    condition: &'static str,
) -> Result<i64, Invalid> {
    match zp.scalar_of(dtype) {
        Some(value) => Ok(value),
        None => Err(signature(operator, condition)),
    }
}

/// The output is of `dtype` and `shape`, as the operator's argument table
/// defines it from its inputs.
fn output_is(
    operator: Operator,
    output: TensorType<'_>,
    dtype: DType,
    shape: &[usize],
    condition: &'static str,
) -> Result<(), Invalid> {
    if output.dtype != dtype || output.shape != shape {
        return Err(signature(operator, condition));
    }
    Ok(())
}

/// §tosa-2.14.1: CONST's check: the output is of the type and the shape of
/// its `values`, of any admitted type.
pub fn check_constant(values: TensorType<'_>, output: TensorType<'_>) -> Result<(), Invalid> {
    output_is(
        Operator::Const,
        output,
        values.dtype,
        values.shape,
        "output is of out_t and the shape of values",
    )
}

/// §tosa-2.14.1: CONST, a node holding constant data: its output is its
/// `values`, of any admitted type.
pub fn constant(values: &Tensor) -> Tensor {
    values.clone()
}

/// §tosa-2.14.2: IDENTITY's check: the output is of the type and the shape of
/// `input1`, of any admitted type.
pub fn check_identity(input1: TensorType<'_>, output: TensorType<'_>) -> Result<(), Invalid> {
    output_is(
        Operator::Identity,
        output,
        input1.dtype,
        input1.shape,
        "output is of in_out_t and the shape of input1",
    )
}

/// §tosa-2.14.2: IDENTITY, the input of any admitted type, unchanged.
pub fn identity(input1: &Tensor) -> Tensor {
    input1.clone()
}

/// §tosa-2.10.3: RESHAPE's check: `input1` of `bool_t`, `i8_t`, `i16_t` or
/// `i32_t`, and an output of its type whose shape, RESHAPE's `shape`, has as
/// many elements.
pub fn check_reshape(input1: TensorType<'_>, output: TensorType<'_>) -> Result<(), Invalid> {
    let operator = Operator::Reshape;
    if !matches!(
        input1.dtype,
        DType::Bool | DType::I8 | DType::I16 | DType::I32
    ) {
        return Err(signature(
            operator,
            "in_out_t is bool_t, i8_t, i16_t or i32_t",
        ));
    }
    if output.dtype != input1.dtype {
        return Err(signature(operator, "output is of in_out_t"));
    }
    level_check(operator, input1.shape.len())?;
    level_check(operator, output.shape.len())?;
    if tensor_size(output.shape).is_none() || tensor_size(output.shape) != tensor_size(input1.shape)
    {
        return Err(error_if(
            operator,
            "tensor_size(shape1) != tensor_size(shape)",
        ));
    }
    Ok(())
}

/// §tosa-2.10.3: RESHAPE, the elements of `input1` in their row-major order,
/// read in `shape`, which has as many elements. `bool_t`, `i8_t`, `i16_t`
/// and `i32_t`.
pub fn reshape(input1: &Tensor, shape: &[usize]) -> Result<Tensor, Invalid> {
    check_reshape(
        input1.tensor_type(),
        TensorType {
            dtype: input1.dtype(),
            shape,
        },
    )?;
    Ok(Tensor::computed(
        input1.dtype(),
        shape.to_vec(),
        input1.values().to_vec(),
    ))
}

/// §tosa-2.5.1: ADD's check: two `i32_t` inputs that broadcast to the
/// output's shape, `shape`, and an `i32_t` output.
pub fn check_add(
    input1: TensorType<'_>,
    input2: TensorType<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let operator = Operator::Add;
    if input1.dtype != DType::I32 || input2.dtype != DType::I32 || output.dtype != DType::I32 {
        return Err(signature(operator, "in_out_t is i32_t"));
    }
    level_check(operator, output.shape.len())?;
    if broadcast_shape(operator, input1.shape, input2.shape)? != output.shape {
        return Err(error_if(
            operator,
            "shape != broadcast_shape(shape1, shape2)",
        ));
    }
    output_size(operator, output.shape)?;
    Ok(())
}

/// §tosa-2.5.1: ADD, the elementwise sum of two `i32_t` tensors broadcast to
/// `shape`, unpredictable where a sum leaves `i32_t`.
pub fn add(input1: &Tensor, input2: &Tensor, shape: &[usize]) -> Result<Tensor, Invalid> {
    let operator = Operator::Add;
    check_add(
        input1.tensor_type(),
        input2.tensor_type(),
        TensorType {
            dtype: DType::I32,
            shape,
        },
    )?;
    let size = output_size(operator, shape)?;
    let values = (0..size)
        .map(|offset| -> Result<i64, Invalid> {
            let index = index_of(shape, offset);
            let index1 = apply_broadcast(operator, shape, input1.shape(), &index)?;
            let index2 = apply_broadcast(operator, shape, input2.shape(), &index)?;
            let value1 = input1.values()[offset_of(input1.shape(), &index1)];
            let value2 = input2.values()[offset_of(input2.shape(), &index2)];
            apply_add_s(operator, DType::I32, value1, value2)
        })
        .collect::<Result<Vec<i64>, Invalid>>()?;
    Ok(Tensor::computed(DType::I32, shape.to_vec(), values))
}

/// §tosa-2.4.1: CLAMP's check: an `i8_t` or `i16_t` input, `min_val` and
/// `max_val` two values of its type in order, and an output of its type and
/// shape.
pub fn check_clamp(
    input: TensorType<'_>,
    output: TensorType<'_>,
    min_val: i64,
    max_val: i64,
) -> Result<(), Invalid> {
    let operator = Operator::Clamp;
    let dtype = input.dtype;
    if !matches!(dtype, DType::I8 | DType::I16) {
        return Err(signature(operator, "in_out_t is i8_t or i16_t"));
    }
    if !dtype.holds(min_val) || !dtype.holds(max_val) {
        return Err(signature(
            operator,
            "min_val and max_val are values of in_out_t",
        ));
    }
    output_is(
        operator,
        output,
        dtype,
        input.shape,
        "output is of in_out_t and the shape of input",
    )?;
    level_check(operator, input.shape.len())?;
    if max_val < min_val {
        return Err(error_if(operator, "max_val < min_val"));
    }
    Ok(())
}

/// §tosa-2.4.1: CLAMP, each element of an `i8_t` or `i16_t` tensor clipped
/// to `[min_val, max_val]`, two values of its type.
pub fn clamp(input: &Tensor, min_val: i64, max_val: i64) -> Result<Tensor, Invalid> {
    let operator = Operator::Clamp;
    check_clamp(input.tensor_type(), input.tensor_type(), min_val, max_val)?;
    let values = input
        .values()
        .iter()
        .map(|&value| apply_clip_s(operator, value, min_val, max_val))
        .collect::<Result<Vec<i64>, Invalid>>()?;
    Ok(Tensor::computed(
        input.dtype(),
        input.shape().to_vec(),
        values,
    ))
}

/// What MATMUL's check derives from its arguments, which its loop reads.
pub(crate) struct MatmulPlan {
    pub(crate) out_t: DType,
    pub(crate) a_zp: i64,
    pub(crate) b_zp: i64,
    pub(crate) height: usize,
    pub(crate) inner: usize,
    pub(crate) width: usize,
    pub(crate) output_batch_shape: Vec<usize>,
    pub(crate) a_batch_shape: Vec<usize>,
    pub(crate) b_batch_shape: Vec<usize>,
}

/// MATMUL's conditions on its arguments, in the order the specification
/// states them, and what they derive.
pub(crate) fn plan_matmul(
    a: TensorType<'_>,
    b: TensorType<'_>,
    a_zp: &Tensor,
    b_zp: &Tensor,
    output_shape: &[usize],
) -> Result<MatmulPlan, Invalid> {
    let operator = Operator::Matmul;
    let out_t = match (a.dtype, b.dtype) {
        (DType::I8, DType::I8) => DType::I32,
        (DType::I16, DType::I16) => DType::I48,
        _ => {
            return Err(signature(
                operator,
                "A_t and B_t are both i8_t, or both i16_t",
            ))
        }
    };
    let a_zp = zero_point(operator, a_zp, a.dtype, "A_zp is one value of A_t")?;
    let b_zp = zero_point(operator, b_zp, b.dtype, "B_zp is one value of B_t")?;
    let (a_shape, b_shape) = (a.shape, b.shape);
    if a_shape.len() < 2 {
        return Err(error_if(operator, "rank(A_shape) < 2"));
    }
    if b_shape.len() < 2 {
        return Err(error_if(operator, "rank(B_shape) < 2"));
    }
    if a_shape.len() > MAX_RANK || b_shape.len() > MAX_RANK || output_shape.len() > MAX_RANK {
        return Err(signature(
            operator,
            "A, B and output are of rank 2 to MAX_RANK",
        ));
    }
    let height = a_shape[a_shape.len() - 2];
    let inner = a_shape[a_shape.len() - 1];
    if inner != b_shape[b_shape.len() - 2] {
        return Err(error_if(operator, "C != B_shape[rank(B_shape) - 2]"));
    }
    let width = b_shape[b_shape.len() - 1];
    let output_batch_shape = broadcast_matmul_batch_shape(operator, a_shape, b_shape)?;
    let batch_rank = output_batch_shape.len();
    let a_batch_shape = right_align_matmul_batch_shape(operator, a_shape, batch_rank)?;
    let b_batch_shape = right_align_matmul_batch_shape(operator, b_shape, batch_rank)?;
    let mut expected_output_shape = output_batch_shape.clone();
    expected_output_shape.extend([height, width]);
    if output_shape != expected_output_shape.as_slice() {
        return Err(error_if(operator, "output_shape != expected_output_shape"));
    }
    if a.dtype != DType::I8 && a_zp != 0 {
        return Err(error_if(operator, "!is_same<A_t,i8_t>() && A_zp != 0"));
    }
    if b.dtype != DType::I8 && b_zp != 0 {
        return Err(error_if(operator, "!is_same<B_t,i8_t>() && B_zp != 0"));
    }
    output_size(operator, output_shape)?;
    output_size(operator, &output_batch_shape)?;
    Ok(MatmulPlan {
        out_t,
        a_zp,
        b_zp,
        height,
        inner,
        width,
        output_batch_shape,
        a_batch_shape,
        b_batch_shape,
    })
}

/// §tosa-2.3.9: MATMUL's check: `A` (`[..., H, C]`) and `B` (`[..., C, W]`)
/// both `i8_t` or both `i16_t`, their zero points `A_zp` and `B_zp`, compile
/// time constants, 0 unless `i8_t`, and an output of the accumulator's type
/// whose shape is the broadcast batches and `[H, W]`.
pub fn check_matmul(
    a: TensorType<'_>,
    b: TensorType<'_>,
    a_zp: &Tensor,
    b_zp: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let plan = plan_matmul(a, b, a_zp, b_zp, output.shape)?;
    if output.dtype != plan.out_t {
        return Err(signature(Operator::Matmul, "output is of out_t"));
    }
    Ok(())
}

/// §tosa-2.3.9: MATMUL, the products of the matrices of the two innermost
/// dimensions of `a` (`[..., H, C]`) and `b` (`[..., C, W]`), their leading
/// dimensions broadcast as batches, each operand less its zero point: `i8_t`
/// accumulated in `i32_t`, or `i16_t` (EXT-INT16) in `i48_t`, whose zero
/// points are 0. Unpredictable where a difference or the sum leaves the
/// accumulator's type.
pub fn matmul(
    a: &Tensor,
    b: &Tensor,
    a_zp: &Tensor,
    b_zp: &Tensor,
    output_shape: &[usize],
) -> Result<Tensor, Invalid> {
    let operator = Operator::Matmul;
    let MatmulPlan {
        out_t,
        a_zp,
        b_zp,
        height,
        inner,
        width,
        output_batch_shape,
        a_batch_shape,
        b_batch_shape,
    } = plan_matmul(a.tensor_type(), b.tensor_type(), a_zp, b_zp, output_shape)?;
    let mut a_read_shape = a_batch_shape.clone();
    a_read_shape.extend([height, inner]);
    let mut b_read_shape = b_batch_shape.clone();
    b_read_shape.extend([inner, width]);
    let size = output_size(operator, output_shape)?;
    let batches = output_size(operator, &output_batch_shape)?;
    let mut values = vec![0; size];
    for batch_offset in 0..batches {
        let output_batch_index = index_of(&output_batch_shape, batch_offset);
        let a_prefix = apply_broadcast(
            operator,
            &output_batch_shape,
            &a_batch_shape,
            &output_batch_index,
        )?;
        let b_prefix = apply_broadcast(
            operator,
            &output_batch_shape,
            &b_batch_shape,
            &output_batch_index,
        )?;
        for h in 0..height {
            for w in 0..width {
                let mut acc = 0;
                for c in 0..inner {
                    let mut a_index = a_prefix.clone();
                    a_index.extend([h, c]);
                    let mut b_index = b_prefix.clone();
                    b_index.extend([c, w]);
                    let value1 = a.values()[offset_of(&a_read_shape, &a_index)];
                    let value2 = b.values()[offset_of(&b_read_shape, &b_index)];
                    let value1 = apply_sub_s(operator, out_t, value1, a_zp)?;
                    let value2 = apply_sub_s(operator, out_t, value2, b_zp)?;
                    acc = apply_add_s(operator, out_t, acc, apply_mul_s(out_t, value1, value2))?;
                }
                let mut output_index = output_batch_index.clone();
                output_index.extend([h, w]);
                values[offset_of(output_shape, &output_index)] = acc;
            }
        }
    }
    Ok(Tensor::computed(out_t, output_shape.to_vec(), values))
}

/// RESCALE's rounding: `SINGLE_ROUND`, or `DOUBLE_ROUND` (EXT-DOUBLEROUND).
/// `INEXACT_ROUND` needs EXT-INEXACTROUND, an experimental extension, so it is
/// not admitted (docs/adr/0177, D2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoundingMode {
    SingleRound,
    DoubleRound,
}

/// RESCALE's arguments beside its input: the multiplier and the shift of each
/// channel, the zero points and the attributes.
#[derive(Clone, Copy, Debug)]
pub struct Rescale<'a> {
    /// `[NC]` values of `i32_t` where `scale32`, of `i16_t` otherwise.
    pub multiplier: &'a Tensor,
    /// `[NC]` values of `i8_t`.
    pub shift: &'a Tensor,
    /// One value of the input's type.
    pub input_zp: &'a Tensor,
    /// One value of the output's type.
    pub output_zp: &'a Tensor,
    pub scale32: bool,
    pub rounding_mode: RoundingMode,
    /// One multiplier and shift per index of the innermost dimension
    /// (`NC = shape[rank(shape) - 1]`), or one for every element (`NC = 1`).
    pub per_channel: bool,
    pub input_unsigned: bool,
    pub output_unsigned: bool,
}

/// What RESCALE's check derives from its arguments, which its loop reads.
pub(crate) struct RescalePlan {
    pub(crate) channels: usize,
    pub(crate) input_zp: i64,
    pub(crate) output_zp: i64,
}

/// RESCALE's conditions on its arguments, in the order the specification
/// states them, and what they derive.
pub(crate) fn plan_rescale(
    input: TensorType<'_>,
    out_t: DType,
    arguments: &Rescale<'_>,
) -> Result<RescalePlan, Invalid> {
    let operator = Operator::Rescale;
    let in_t = input.dtype;
    if !matches!(in_t, DType::I8 | DType::I16 | DType::I32 | DType::I48)
        || !matches!(out_t, DType::I8 | DType::I16 | DType::I32)
    {
        return Err(signature(
            operator,
            "in_t is i8_t, i16_t, i32_t or i48_t, and out_t i8_t, i16_t or i32_t",
        ));
    }
    let rank = input.shape.len();
    level_check(operator, rank)?;
    if arguments.per_channel && rank < 1 {
        return Err(error_if(operator, "per_channel && rank(input) < 1"));
    }
    let channels = if arguments.per_channel {
        input.shape[rank - 1]
    } else {
        1
    };
    let mul_t = if arguments.scale32 {
        DType::I32
    } else {
        DType::I16
    };
    let per_channel_values = |tensor: &Tensor, dtype: DType| {
        tensor.dtype() == dtype && tensor.shape().len() == 1 && tensor.shape()[0] == channels
    };
    if !per_channel_values(arguments.multiplier, mul_t) {
        return Err(signature(operator, "multiplier is [NC] values of mul_t"));
    }
    if !per_channel_values(arguments.shift, DType::I8) {
        return Err(signature(operator, "shift is [NC] values of i8_t"));
    }
    let input_zp = zero_point(
        operator,
        arguments.input_zp,
        in_t,
        "input_zp is one value of in_t",
    )?;
    let output_zp = zero_point(
        operator,
        arguments.output_zp,
        out_t,
        "output_zp is one value of out_t",
    )?;
    let input_unsigned = arguments.input_unsigned;
    let output_unsigned = arguments.output_unsigned;
    let double_round = arguments.rounding_mode == RoundingMode::DoubleRound;
    let conditions: [(bool, &'static str); 13] = [
        (
            in_t != DType::I8 && (in_t != DType::I16 || !input_unsigned) && input_zp != 0,
            "!is_same<in_t,i8_t>() && (!is_same<in_t,i16_t>() || input_unsigned == false) && input_zp != 0",
        ),
        (
            out_t != DType::I8 && (out_t != DType::I16 || !output_unsigned) && output_zp != 0,
            "!is_same<out_t,i8_t>() && (!is_same<out_t,i16_t>() || output_unsigned == false) && output_zp != 0",
        ),
        (
            in_t == DType::I16
                && input_unsigned
                && input_zp != 0
                && zero_extend(input_zp, 16) != 32768,
            "is_same<in_t,i16_t>() && input_unsigned == true && input_zp != 0 && input_zp != 32768",
        ),
        (
            out_t == DType::I16
                && output_unsigned
                && output_zp != 0
                && zero_extend(output_zp, 16) != 32768,
            "is_same<out_t,i16_t>() && output_unsigned == true && output_zp != 0 && output_zp != 32768",
        ),
        (
            arguments.scale32 && in_t == DType::I48,
            "scale32 && is_same<in_t,i48_t>()",
        ),
        (
            !arguments.scale32 && double_round,
            "!scale32 && (rounding_mode == DOUBLE_ROUND)",
        ),
        (
            input_unsigned && output_unsigned,
            "input_unsigned && output_unsigned",
        ),
        (
            out_t == DType::I32 && input_unsigned,
            "is_same<out_t,i32_t>() && input_unsigned",
        ),
        (
            in_t == DType::I32 && output_unsigned,
            "is_same<in_t,i32_t>() && output_unsigned",
        ),
        (
            in_t == DType::I48 && output_unsigned,
            "is_same<in_t,i48_t>() && output_unsigned",
        ),
        (
            in_t == DType::I48 && input_unsigned,
            "is_same<in_t, i48_t>() && input_unsigned",
        ),
        (
            in_t == DType::I32 && input_unsigned,
            "is_same<in_t, i32_t>() && input_unsigned",
        ),
        (
            out_t == DType::I32 && output_unsigned,
            "is_same<out_t, i32_t>() && output_unsigned",
        ),
    ];
    if let Some(&(_, condition)) = conditions.iter().find(|(holds, _)| *holds) {
        return Err(error_if(operator, condition));
    }
    Ok(RescalePlan {
        channels,
        input_zp,
        output_zp,
    })
}

/// §tosa-2.13.2: RESCALE's check: `i8_t`, `i16_t`, `i32_t` or `i48_t` in and
/// `i8_t`, `i16_t` or `i32_t` out, the output of the input's shape, the
/// multiplier, the shift and the two zero points compile time constants of
/// their types and lengths, and the attributes in none of the combinations an
/// `ERROR_IF` names.
pub fn check_rescale(
    input: TensorType<'_>,
    output: TensorType<'_>,
    arguments: &Rescale<'_>,
) -> Result<(), Invalid> {
    plan_rescale(input, output.dtype, arguments)?;
    if output.shape != input.shape {
        return Err(signature(
            Operator::Rescale,
            "output is of the shape of input",
        ));
    }
    Ok(())
}

/// §tosa-2.13.2: RESCALE, each element less the input's zero point, scaled by
/// `multiplier / 2^shift` with rounding, plus the output's zero point, and
/// clipped to the output's type, of `out_t`. `i8_t`, `i16_t` and `i32_t` in
/// and out, and `i48_t` in (EXT-INT16) with a 16-bit multiplier; an `i8_t` or
/// `i16_t` side may be read unsigned. Where the output is read unsigned, the
/// 32-bit result is clipped as `apply_clip_u` reads it, unsigned.
pub fn rescale(input: &Tensor, out_t: DType, arguments: &Rescale<'_>) -> Result<Tensor, Invalid> {
    let operator = Operator::Rescale;
    let RescalePlan {
        channels,
        input_zp,
        output_zp,
    } = plan_rescale(input.tensor_type(), out_t, arguments)?;
    let in_t = input.dtype();
    let input_unsigned = arguments.input_unsigned;
    let output_unsigned = arguments.output_unsigned;
    let double_round = arguments.rounding_mode == RoundingMode::DoubleRound;
    let (in_width, out_width) = (in_t.width(), out_t.width());
    let values = input
        .values()
        .iter()
        .enumerate()
        .map(|(offset, &in_value)| -> Result<i64, Invalid> {
            let value = if input_unsigned {
                zero_extend(in_value, in_width) - zero_extend(input_zp, in_width)
            } else {
                in_value - input_zp
            };
            let channel = if arguments.per_channel {
                offset % channels
            } else {
                0
            };
            let multiplier = arguments.multiplier.values()[channel];
            let shift = arguments.shift.values()[channel];
            let result = if arguments.scale32 {
                // `value` is passed as the `int32_t` the helper takes; no
                // admitted input and zero point leave 32 bits.
                apply_scale_32(
                    operator,
                    truncate(value, 32),
                    multiplier,
                    shift,
                    double_round,
                )?
            } else {
                apply_scale_16(operator, value, multiplier, shift)?
            };
            if output_unsigned {
                let result = apply_add_s(
                    operator,
                    DType::I32,
                    result,
                    zero_extend(output_zp, out_width),
                )?;
                let clipped = apply_clip_u32(operator, result, 0, out_t.maximum_u())?;
                Ok(truncate(clipped, out_width))
            } else {
                let result = apply_add_s(operator, DType::I32, result, output_zp)?;
                apply_clip_s(operator, result, out_t.minimum_s(), out_t.maximum_s())
            }
        })
        .collect::<Result<Vec<i64>, Invalid>>()?;
    Ok(Tensor::computed(out_t, input.shape().to_vec(), values))
}

/// ARGMAX's conditions on its arguments, in the order the specification
/// states them, and the axis they admit.
pub(crate) fn plan_argmax(
    input: TensorType<'_>,
    axis: i32,
    shape: &[usize],
) -> Result<usize, Invalid> {
    let operator = Operator::Argmax;
    let in_t = input.dtype;
    if !matches!(in_t, DType::I8 | DType::I16) {
        return Err(signature(
            operator,
            "in_t is i8_t or i16_t, and out_t i32_t",
        ));
    }
    let shape1 = input.shape;
    if shape1.is_empty() {
        return Err(signature(operator, "input is of rank 1 to MAX_RANK"));
    }
    level_check(operator, shape1.len())?;
    let axis = match usize::try_from(axis) {
        Ok(axis) if axis < shape1.len() => axis,
        _ => return Err(error_if(operator, "axis < 0 || axis >= rank(shape1)")),
    };
    let (left_shape, right_shape) = (&shape1[..axis], &shape1[axis + 1..]);
    let flattened: Vec<usize> = left_shape.iter().chain(right_shape).copied().collect();
    if flattened != shape {
        return Err(error_if(
            operator,
            "flatten(left_shape, right_shape) != shape",
        ));
    }
    Ok(axis)
}

/// §tosa-2.3.1: ARGMAX's check: an `i8_t` or `i16_t` input of rank 1 or more,
/// `axis` one of its dimensions, and an `i32_t` output whose shape is the
/// input's without `axis`.
pub fn check_argmax(
    input: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_argmax(input, axis, output.shape)?;
    if output.dtype != DType::I32 {
        return Err(signature(Operator::Argmax, "output is of out_t, i32_t"));
    }
    Ok(())
}

/// §tosa-2.3.1: ARGMAX, along `axis`, the index of the first greatest element
/// of an `i8_t` or `i16_t` (EXT-INT16) tensor, as `i32_t`, in `shape`, the
/// input's shape without `axis`.
pub fn argmax(input: &Tensor, axis: i32, shape: &[usize]) -> Result<Tensor, Invalid> {
    let operator = Operator::Argmax;
    let axis = plan_argmax(input.tensor_type(), axis, shape)?;
    let in_t = input.dtype();
    let shape1 = input.shape();
    let (left_shape, right_shape) = (&shape1[..axis], &shape1[axis + 1..]);
    let length = shape1[axis];
    let left = output_size(operator, left_shape)?;
    let right = output_size(operator, right_shape)?;
    let maximum_out = i64::from(i32::MAX);
    let mut values = Vec::new();
    for left_offset in 0..left {
        for right_offset in 0..right {
            let mut max_value = in_t.minimum_s();
            let mut max_index = 0;
            for i in 0..length {
                let value = input.values()[(left_offset * length + i) * right + right_offset];
                let result = value.max(max_value);
                if result != max_value {
                    max_value = result;
                    let i = i64::try_from(i).unwrap_or(i64::MAX);
                    if i > maximum_out {
                        return Err(Invalid::of(
                            operator,
                            Clause::Require,
                            "i <= maximum<out_t>()",
                        ));
                    }
                    max_index = i;
                }
            }
            values.push(max_index);
        }
    }
    Ok(Tensor::computed(DType::I32, shape.to_vec(), values))
}
