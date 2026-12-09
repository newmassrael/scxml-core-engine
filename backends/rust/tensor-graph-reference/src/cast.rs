// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §tosa-2.13.1: CAST between the types of PRO-INT: a `bool_t` to an integer
//! as 1 or 0, an integer to `bool_t` as whether it is not 0, an integer
//! sign extended to a wider type and truncated to a narrower one, or, where
//! `input_unsigned` is set, its bits zero extended before either.

use alloc::vec::Vec;

use crate::arith::{truncate, zero_extend};
use crate::tensor::{tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType, MAX_RANK};

fn signature(condition: &'static str) -> Invalid {
    Invalid::of(Operator::Cast, Clause::Signature, condition)
}

/// Whether `dtype` is `i8_t`, `i16_t` or `i32_t`, an integer of PRO-INT.
const fn is_integer(dtype: DType) -> bool {
    matches!(dtype, DType::I8 | DType::I16 | DType::I32)
}

/// CAST's conditions on its arguments, in the order the specification states
/// them: a pair of types PRO-INT casts between (`bool_t` to an integer, an
/// integer to `bool_t`, or two integers of different widths), the output of
/// the input's shape, `input_unsigned` only for an integer input, and the
/// output's rank and number of elements at the level.
pub fn check_cast(
    input: TensorType<'_>,
    input_unsigned: bool,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let (in_t, out_t) = (input.dtype, output.dtype);
    let admitted = (in_t == DType::Bool && is_integer(out_t))
        || (is_integer(in_t) && out_t == DType::Bool)
        || (is_integer(in_t) && is_integer(out_t) && in_t != out_t);
    if !admitted {
        return Err(signature(
            "in_t and out_t are bool_t and an integer, an integer and bool_t, or two \
             integers of different widths",
        ));
    }
    if input.shape != output.shape {
        return Err(signature("output is of the shape of input"));
    }
    if input_unsigned && !is_integer(in_t) {
        return Err(Invalid::of(
            Operator::Cast,
            Clause::ErrorIf,
            "input_unsigned && !is_integer<in_t>()",
        ));
    }
    if output.shape.len() > MAX_RANK {
        return Err(Invalid::of(
            Operator::Cast,
            Clause::LevelCheck,
            "rank(shape) <= MAX_RANK",
        ));
    }
    if tensor_size(output.shape).is_none() {
        return Err(Invalid::of(
            Operator::Cast,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(())
}

/// The value of `out_t` CAST writes for the element `value` of `in_t`.
pub(crate) const fn apply_cast(in_t: DType, out_t: DType, input_unsigned: bool, value: i64) -> i64 {
    if matches!(out_t, DType::Bool) {
        (value != 0) as i64
    } else if input_unsigned {
        truncate(zero_extend(value, in_t.width()), out_t.width())
    } else if matches!(in_t, DType::Bool) || out_t.width() >= in_t.width() {
        value
    } else {
        truncate(value, out_t.width())
    }
}

/// CAST of `input` to `out_t`, or the condition that does not hold.
pub fn cast(input: &Tensor, out_t: DType, input_unsigned: bool) -> Result<Tensor, Invalid> {
    let in_t = input.dtype();
    check_cast(
        input.tensor_type(),
        input_unsigned,
        TensorType {
            dtype: out_t,
            shape: input.shape(),
        },
    )?;
    let values: Vec<i64> = input
        .values()
        .iter()
        .map(|&value| apply_cast(in_t, out_t, input_unsigned, value))
        .collect();
    Ok(Tensor::computed(out_t, input.shape().to_vec(), values))
}
