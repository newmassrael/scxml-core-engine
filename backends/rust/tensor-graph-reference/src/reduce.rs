// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reductions of TOSA 1.1.0: each element of the output, of the input's
//! shape with its `axis` of extent 1, folds the elements of the input along
//! `axis` at its index into an accumulator, from the value it starts at.
//!
//! §tosa-2.9.1: REDUCE_ALL, the logical AND of a `bool_t` tensor, from true.
//! §tosa-2.9.2: REDUCE_ANY, its logical OR, from false.
//! §tosa-2.9.3: REDUCE_MAX, the greatest element, from the least value of the
//! type.
//! §tosa-2.9.4: REDUCE_MIN, the least element, from the most value of the
//! type.
//! §tosa-2.9.6: REDUCE_SUM, the sum of an `i32_t` tensor, from 0,
//! unpredictable where a partial sum leaves `i32_t`.
//!
//! The `nan_mode` of REDUCE_MAX and REDUCE_MIN affects only a floating-point
//! type, and is no argument here.

use alloc::vec::Vec;

use crate::arith::apply_add_s;
use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
    MAX_RANK,
};

/// A reduction, by the operator it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reduction {
    All,
    Any,
    Max,
    Min,
    Sum,
}

impl Reduction {
    /// The reduction `operator` is, `None` for an operator of another kind.
    pub const fn of(operator: Operator) -> Option<Reduction> {
        match operator {
            Operator::ReduceAll => Some(Reduction::All),
            Operator::ReduceAny => Some(Reduction::Any),
            Operator::ReduceMax => Some(Reduction::Max),
            Operator::ReduceMin => Some(Reduction::Min),
            Operator::ReduceSum => Some(Reduction::Sum),
            _ => None,
        }
    }

    /// The operator it is.
    pub const fn operator(self) -> Operator {
        match self {
            Reduction::All => Operator::ReduceAll,
            Reduction::Any => Operator::ReduceAny,
            Reduction::Max => Operator::ReduceMax,
            Reduction::Min => Operator::ReduceMin,
            Reduction::Sum => Operator::ReduceSum,
        }
    }

    /// The value its accumulator starts at, for elements of `in_out_t`: the
    /// result along an axis of no element.
    pub const fn initial(self, in_out_t: DType) -> i64 {
        match self {
            Reduction::All => 1,
            Reduction::Any | Reduction::Sum => 0,
            Reduction::Max => in_out_t.minimum_s(),
            Reduction::Min => in_out_t.maximum_s(),
        }
    }

    /// The accumulator `acc` with the element `value` folded in, or the
    /// `REQUIRE` that fails.
    pub(crate) fn fold(self, acc: i64, value: i64) -> Result<i64, Invalid> {
        Ok(match self {
            Reduction::All => acc & value,
            Reduction::Any => acc | value,
            Reduction::Max => acc.max(value),
            Reduction::Min => acc.min(value),
            Reduction::Sum => apply_add_s(self.operator(), DType::I32, acc, value)?,
        })
    }
}

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

/// A reduction's conditions on its arguments, in the order the specification
/// states them, and the axis they admit: the input's and the output's type as
/// its Supported Data Types admit them, an input of rank 1 or more, an output
/// of its rank at the level, `axis` one of its dimensions, the output's extent
/// 1 along it and the input's along every other, and the output's number of
/// elements at the level.
pub(crate) fn plan_reduce(
    reduction: Reduction,
    input: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<usize, Invalid> {
    let operator = reduction.operator();
    let in_out_t = input.dtype;
    let (admitted, condition) = match reduction {
        Reduction::All | Reduction::Any => (in_out_t == DType::Bool, "in_out_t is bool_t"),
        Reduction::Max | Reduction::Min => (
            matches!(in_out_t, DType::I8 | DType::I16 | DType::I32),
            "in_out_t is i8_t, i16_t or i32_t",
        ),
        Reduction::Sum => (in_out_t == DType::I32, "in_out_t is i32_t"),
    };
    if !admitted || output.dtype != in_out_t {
        return Err(signature(operator, condition));
    }
    let (shape1, shape) = (input.shape, output.shape);
    if shape1.is_empty() {
        return Err(signature(operator, "input is of rank 1 to MAX_RANK"));
    }
    if shape.len() != shape1.len() {
        return Err(signature(operator, "output is of the rank of input"));
    }
    if shape.len() > MAX_RANK {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "rank(shape) <= MAX_RANK",
        ));
    }
    let axis = match usize::try_from(axis) {
        Ok(axis) if axis < shape1.len() => axis,
        _ => return Err(error_if(operator, "axis < 0 || axis >= rank(shape1)")),
    };
    if shape[axis] != 1 {
        return Err(error_if(operator, "shape[axis] != 1"));
    }
    let along_others = shape
        .iter()
        .zip(shape1)
        .enumerate()
        .all(|(dimension, (&extent, &extent1))| dimension == axis || extent == extent1);
    if !along_others {
        return Err(signature(
            operator,
            "output is of the shape of input along every dimension but axis",
        ));
    }
    if tensor_size(shape).is_none() {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(axis)
}

/// A reduction's check: its input's and output's types and shapes and its
/// `axis`, never an element.
pub fn check_reduce(
    reduction: Reduction,
    input: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_reduce(reduction, input, axis, output).map(|_| ())
}

/// A reduction of `input` along `axis` into `shape`, the input's shape with
/// `axis` of extent 1, or the condition that does not hold.
pub fn reduce(
    reduction: Reduction,
    input: &Tensor,
    axis: i32,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let in_out_t = input.dtype();
    let axis = plan_reduce(
        reduction,
        input.tensor_type(),
        axis,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input.shape();
    let size = tensor_size(shape).unwrap_or(0);
    let mut values = Vec::with_capacity(size);
    for offset in 0..size {
        let mut index = index_of(shape, offset);
        let mut acc = reduction.initial(in_out_t);
        for i in 0..shape1[axis] {
            index[axis] = i;
            acc = reduction.fold(acc, input.values()[offset_of(shape1, &index)])?;
        }
        values.push(acc);
    }
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}
