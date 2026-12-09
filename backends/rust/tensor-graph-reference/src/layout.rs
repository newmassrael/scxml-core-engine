// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The data layout operators of TOSA 1.1.0 that move the elements of one
//! tensor without converting them, each output element the input's element
//! at the index its own index reads.
//!
//! §tosa-2.10.4: REVERSE, the input with its elements reversed along `axis`.
//! §tosa-2.10.7: TRANSPOSE, the input with its dimensions permuted, the
//! output's dimension `i` the input's dimension `perms[i]`.

use alloc::vec;
use alloc::vec::Vec;

use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
    MAX_RANK,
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

/// The conditions both operators state on their types: `in_out_t` one of
/// PRO-INT's modes of them, `bool_t`, `i8_t`, `i16_t` or `i32_t`, the
/// output of the input's type, and an input of rank 1 or more.
fn plan_types(
    operator: Operator,
    input1: TensorType<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let in_out_t = input1.dtype;
    if !matches!(in_out_t, DType::Bool | DType::I8 | DType::I16 | DType::I32)
        || output.dtype != in_out_t
    {
        return Err(signature(
            operator,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, the output's as the input's",
        ));
    }
    if input1.shape.is_empty() {
        return Err(signature(operator, "input1 is of rank 1 to MAX_RANK"));
    }
    Ok(())
}

/// REVERSE's conditions, in the order the specification states them, and the
/// axis they admit: its types, an output of the input's shape, the rank at
/// the level, `axis` one of its dimensions, and the number of elements at
/// the level.
pub(crate) fn plan_reverse(
    input1: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<usize, Invalid> {
    let operator = Operator::Reverse;
    plan_types(operator, input1, output)?;
    if output.shape != input1.shape {
        return Err(signature(operator, "output is of the shape of input1"));
    }
    let shape = output.shape;
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    let axis = match usize::try_from(axis) {
        Ok(axis) if axis < shape.len() => axis,
        _ => return Err(error_if(operator, "axis < 0 || axis >= rank(shape)")),
    };
    if tensor_size(shape).is_none() {
        return Err(level_check(
            operator,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(axis)
}

/// REVERSE's check: its types, its shapes and its `axis`.
pub fn check_reverse(
    input1: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_reverse(input1, axis, output).map(|_| ())
}

/// REVERSE of `input1` along `axis`, or the condition that does not hold.
pub fn reverse(input1: &Tensor, axis: i32) -> Result<Tensor, Invalid> {
    let shape = input1.shape();
    let axis = plan_reverse(input1.tensor_type(), axis, input1.tensor_type())?;
    let size = tensor_size(shape).unwrap_or(0);
    let values = (0..size)
        .map(|offset| {
            let mut index = index_of(shape, offset);
            index[axis] = shape[axis] - 1 - index[axis];
            input1.values()[offset_of(shape, &index)]
        })
        .collect();
    Ok(Tensor::computed(input1.dtype(), shape.to_vec(), values))
}

/// TRANSPOSE's conditions, in the order the specification states them, and
/// the permutation they admit: its types, `perms` of the input's rank, the
/// output's rank at the level and the input's, the output's number of
/// elements the input's, each of `perms` a dimension of the input named
/// once, the output's dimension `i` the input's dimension `perms[i]`, and
/// the number of elements at the level.
pub(crate) fn plan_transpose(
    input1: TensorType<'_>,
    perms: &[i32],
    output: TensorType<'_>,
) -> Result<Vec<usize>, Invalid> {
    let operator = Operator::Transpose;
    plan_types(operator, input1, output)?;
    let (shape1, shape) = (input1.shape, output.shape);
    if perms.len() != shape1.len() {
        return Err(signature(operator, "perms is of length rank(shape1)"));
    }
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    if shape1.len() != shape.len() {
        return Err(error_if(operator, "rank(shape1) != rank(shape)"));
    }
    if tensor_size(shape1) != tensor_size(shape) {
        return Err(error_if(
            operator,
            "tensor_size(shape1) != tensor_size(shape)",
        ));
    }
    let mut used = vec![false; shape1.len()];
    let mut permutation = Vec::with_capacity(perms.len());
    for &index in perms {
        let Ok(index) = usize::try_from(index) else {
            return Err(error_if(operator, "index < 0"));
        };
        if index >= shape1.len() {
            return Err(error_if(operator, "index >= rank(shape1)"));
        }
        if used[index] {
            return Err(error_if(operator, "indexes_used[index] == true"));
        }
        used[index] = true;
        permutation.push(index);
    }
    if permutation
        .iter()
        .zip(shape)
        .any(|(&from, &extent)| shape1[from] != extent)
    {
        return Err(error_if(operator, "shape1[perms[i]] != shape[i]"));
    }
    if tensor_size(shape).is_none() {
        return Err(level_check(
            operator,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(permutation)
}

/// TRANSPOSE's check: its types, its shapes and `perms`.
pub fn check_transpose(
    input1: TensorType<'_>,
    perms: &[i32],
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_transpose(input1, perms, output).map(|_| ())
}

/// TRANSPOSE of `input1` by `perms` into `shape`, or the condition that does
/// not hold.
pub fn transpose(input1: &Tensor, perms: &[i32], shape: &[usize]) -> Result<Tensor, Invalid> {
    let in_out_t = input1.dtype();
    let permutation = plan_transpose(
        input1.tensor_type(),
        perms,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input1.shape();
    let size = tensor_size(shape).unwrap_or(0);
    let values = (0..size)
        .map(|offset| {
            let index = index_of(shape, offset);
            let mut read = vec![0; shape1.len()];
            for (&from, &at) in permutation.iter().zip(&index) {
                read[from] = at;
            }
            input1.values()[offset_of(shape1, &read)]
        })
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}
