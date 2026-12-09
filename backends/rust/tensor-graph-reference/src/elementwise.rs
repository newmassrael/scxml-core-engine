// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The elementwise operators of TOSA 1.1.0: each element of the output
//! computed from the elements of the inputs at its index, an input of extent
//! 1 along a dimension read at 0 along it (`apply_broadcast`).
//!
//! §tosa-2.5.2: ARITHMETIC_RIGHT_SHIFT, the shift right of a signed value,
//! rounded where `round` is set.
//! §tosa-2.5.3: BITWISE_AND. §tosa-2.5.4: BITWISE_OR. §tosa-2.5.5: BITWISE_XOR.
//! §tosa-2.5.6: INTDIV, the quotient rounded toward zero.
//! §tosa-2.5.7: LOGICAL_AND.
//! §tosa-2.5.8: LOGICAL_LEFT_SHIFT, whose result keeps the low bits of its type.
//! §tosa-2.5.9: LOGICAL_RIGHT_SHIFT, the shift right of the bits read unsigned.
//! §tosa-2.5.10: LOGICAL_OR. §tosa-2.5.11: LOGICAL_XOR.
//! §tosa-2.5.12: MAXIMUM. §tosa-2.5.13: MINIMUM.
//! §tosa-2.5.14: MUL, the product of `i8_t`, `i16_t` or `i32_t` as `i32_t`,
//! an `i32_t` product shifted right with rounding by `shift` or truncated.
//! §tosa-2.5.16: SUB.
//! §tosa-2.6.1: ABS. §tosa-2.6.2: BITWISE_NOT. §tosa-2.6.4: CLZ.
//! §tosa-2.6.9: LOGICAL_NOT.
//! §tosa-2.6.10: NEGATE, less and plus its zero points, clipped to its type.
//! §tosa-2.7.1: SELECT. §tosa-2.8.1: EQUAL. §tosa-2.8.2: GREATER.
//! §tosa-2.8.3: GREATER_EQUAL.
//!
//! ADD (`crate::add`) is one of them, computed here. Each operator's check
//! ([`check_elementwise`]) reads its inputs' types, its attributes and its
//! compile time constants, never an element of an input; a `REQUIRE` its
//! operation function states outside its loop reads only compile time
//! constants (MUL's `shift`), and is judged before the first element, so a
//! tensor of no element is held to it too.

use alloc::vec::Vec;

use crate::arith::{
    apply_add_s, apply_arith_rshift, apply_clip_s, apply_intdiv_s, apply_logical_rshift,
    apply_mul_s, apply_sub_s, count_leading_zeros, truncate,
};
use crate::tensor::{
    apply_broadcast, broadcast_shape, index_of, offset_of, tensor_size, Clause, DType, Invalid,
    Operator, Tensor, TensorType, MAX_RANK,
};

/// An elementwise operator, with what it reads beside its inputs: MUL's
/// `shift` and NEGATE's zero points, compile time constants of one value
/// each, and ARITHMETIC_RIGHT_SHIFT's `round`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elementwise<'a> {
    Add,
    ArithmeticRightShift {
        round: bool,
    },
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    Intdiv,
    LogicalAnd,
    LogicalLeftShift,
    LogicalRightShift,
    LogicalOr,
    LogicalXor,
    Maximum,
    Minimum,
    /// `shift`: one value of `i8_t`, which only an `i32_t` product reads.
    Mul {
        shift: &'a Tensor,
    },
    Sub,
    Abs,
    BitwiseNot,
    Clz,
    LogicalNot,
    /// Each zero point one value of the input's type, 0 unless `i8_t`.
    Negate {
        input1_zp: &'a Tensor,
        output_zp: &'a Tensor,
    },
    Select,
    Equal,
    Greater,
    GreaterEqual,
}

impl<'a> Elementwise<'a> {
    /// The elementwise operator `operator` is, `None` for an operator of
    /// another kind: `constant` gives the tensor of the compile time constant
    /// its argument table names, and `boolean` the value of the `bool_t`
    /// attribute it names.
    pub fn of(
        operator: Operator,
        constant: impl Fn(&'static str) -> &'a Tensor,
        boolean: impl Fn(&'static str) -> bool,
    ) -> Option<Elementwise<'a>> {
        Some(match operator {
            Operator::Add => Elementwise::Add,
            Operator::ArithmeticRightShift => Elementwise::ArithmeticRightShift {
                round: boolean("round"),
            },
            Operator::BitwiseAnd => Elementwise::BitwiseAnd,
            Operator::BitwiseOr => Elementwise::BitwiseOr,
            Operator::BitwiseXor => Elementwise::BitwiseXor,
            Operator::Intdiv => Elementwise::Intdiv,
            Operator::LogicalAnd => Elementwise::LogicalAnd,
            Operator::LogicalLeftShift => Elementwise::LogicalLeftShift,
            Operator::LogicalRightShift => Elementwise::LogicalRightShift,
            Operator::LogicalOr => Elementwise::LogicalOr,
            Operator::LogicalXor => Elementwise::LogicalXor,
            Operator::Maximum => Elementwise::Maximum,
            Operator::Minimum => Elementwise::Minimum,
            Operator::Mul => Elementwise::Mul {
                shift: constant("shift"),
            },
            Operator::Sub => Elementwise::Sub,
            Operator::Abs => Elementwise::Abs,
            Operator::BitwiseNot => Elementwise::BitwiseNot,
            Operator::Clz => Elementwise::Clz,
            Operator::LogicalNot => Elementwise::LogicalNot,
            Operator::Negate => Elementwise::Negate {
                input1_zp: constant("input1_zp"),
                output_zp: constant("output_zp"),
            },
            Operator::Select => Elementwise::Select,
            Operator::Equal => Elementwise::Equal,
            Operator::Greater => Elementwise::Greater,
            Operator::GreaterEqual => Elementwise::GreaterEqual,
            Operator::Const
            | Operator::Identity
            | Operator::Reshape
            | Operator::Clamp
            | Operator::Matmul
            | Operator::Rescale
            | Operator::Argmax
            | Operator::ReduceAll
            | Operator::ReduceAny
            | Operator::ReduceMax
            | Operator::ReduceMin
            | Operator::ReduceSum
            | Operator::Cast
            | Operator::Table
            | Operator::Reverse
            | Operator::Transpose
            | Operator::ConstShape
            | Operator::Concat
            | Operator::Pad
            | Operator::Slice
            | Operator::Tile
            | Operator::Gather
            | Operator::Scatter
            | Operator::AvgPool2d
            | Operator::MaxPool2d
            | Operator::Conv2d
            | Operator::Conv3d
            | Operator::DepthwiseConv2d
            | Operator::TransposeConv2d
            | Operator::Resize => return None,
        })
    }

    /// The operator it is.
    pub const fn operator(&self) -> Operator {
        match self {
            Elementwise::Add => Operator::Add,
            Elementwise::ArithmeticRightShift { .. } => Operator::ArithmeticRightShift,
            Elementwise::BitwiseAnd => Operator::BitwiseAnd,
            Elementwise::BitwiseOr => Operator::BitwiseOr,
            Elementwise::BitwiseXor => Operator::BitwiseXor,
            Elementwise::Intdiv => Operator::Intdiv,
            Elementwise::LogicalAnd => Operator::LogicalAnd,
            Elementwise::LogicalLeftShift => Operator::LogicalLeftShift,
            Elementwise::LogicalRightShift => Operator::LogicalRightShift,
            Elementwise::LogicalOr => Operator::LogicalOr,
            Elementwise::LogicalXor => Operator::LogicalXor,
            Elementwise::Maximum => Operator::Maximum,
            Elementwise::Minimum => Operator::Minimum,
            Elementwise::Mul { .. } => Operator::Mul,
            Elementwise::Sub => Operator::Sub,
            Elementwise::Abs => Operator::Abs,
            Elementwise::BitwiseNot => Operator::BitwiseNot,
            Elementwise::Clz => Operator::Clz,
            Elementwise::LogicalNot => Operator::LogicalNot,
            Elementwise::Negate { .. } => Operator::Negate,
            Elementwise::Select => Operator::Select,
            Elementwise::Equal => Operator::Equal,
            Elementwise::Greater => Operator::Greater,
            Elementwise::GreaterEqual => Operator::GreaterEqual,
        }
    }

    /// The number of its inputs: one, two, or SELECT's three.
    pub const fn arity(&self) -> usize {
        match self {
            Elementwise::Abs
            | Elementwise::BitwiseNot
            | Elementwise::Clz
            | Elementwise::LogicalNot
            | Elementwise::Negate { .. } => 1,
            Elementwise::Select => 3,
            Elementwise::Add
            | Elementwise::ArithmeticRightShift { .. }
            | Elementwise::BitwiseAnd
            | Elementwise::BitwiseOr
            | Elementwise::BitwiseXor
            | Elementwise::Intdiv
            | Elementwise::LogicalAnd
            | Elementwise::LogicalLeftShift
            | Elementwise::LogicalRightShift
            | Elementwise::LogicalOr
            | Elementwise::LogicalXor
            | Elementwise::Maximum
            | Elementwise::Minimum
            | Elementwise::Mul { .. }
            | Elementwise::Sub
            | Elementwise::Equal
            | Elementwise::Greater
            | Elementwise::GreaterEqual => 2,
        }
    }

    /// The type of its output for inputs of `inputs`, as its argument table
    /// defines it: MUL's `out_t`, `i32_t`; a comparison's, `bool_t`;
    /// SELECT's, the type of the values it selects; and every other's, the
    /// type of its first input. An input that is not given reads as `bool_t`,
    /// which the check refuses by the operator's own condition.
    pub fn output_type(&self, inputs: &[DType]) -> DType {
        let input = |at: usize| inputs.get(at).copied().unwrap_or(DType::Bool);
        match self {
            Elementwise::Mul { .. } => DType::I32,
            Elementwise::Equal | Elementwise::Greater | Elementwise::GreaterEqual => DType::Bool,
            Elementwise::Select => input(1),
            _ => input(0),
        }
    }
}

/// What an elementwise operator's check derives from its arguments, which
/// its loop reads: the type of its mode, and the values of its compile time
/// constants, 0 where it has none.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub(crate) in_t: DType,
    pub(crate) shift: i64,
    pub(crate) input1_zp: i64,
    pub(crate) output_zp: i64,
}

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

fn require(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Require, condition)
}

/// The one value of a compile time constant of `dtype`, a tensor of shape
/// `[1]`.
fn one_value(
    operator: Operator,
    tensor: &Tensor,
    dtype: DType,
    condition: &'static str,
) -> Result<i64, Invalid> {
    tensor
        .scalar_of(dtype)
        .ok_or_else(|| signature(operator, condition))
}

/// Whether `dtype` is `i8_t`, `i16_t` or `i32_t`.
const fn is_integer(dtype: DType) -> bool {
    matches!(dtype, DType::I8 | DType::I16 | DType::I32)
}

/// An elementwise operator's conditions on its arguments, in the order the
/// specification states them, and what they derive: each input's and the
/// output's type as the operator's Supported Data Types admit them, each
/// compile time constant one value of its type, the output's rank at the
/// level, and its shape the inputs' broadcast (the input's own shape for an
/// operator of one input); NEGATE's zero points 0 unless `i8_t`.
pub(crate) fn plan_elementwise(
    operation: &Elementwise<'_>,
    inputs: &[TensorType<'_>],
    output: TensorType<'_>,
) -> Result<Plan, Invalid> {
    let operator = operation.operator();
    if inputs.len() != operation.arity() {
        return Err(signature(
            operator,
            "each input of the argument table is given",
        ));
    }
    let dtypes: Vec<DType> = inputs.iter().map(|input| input.dtype).collect();
    let first = dtypes[0];
    let alike = dtypes.iter().all(|&dtype| dtype == first);
    let out_t = output.dtype;
    let (in_t, admitted, condition) = match operation {
        Elementwise::Add
        | Elementwise::Sub
        | Elementwise::Maximum
        | Elementwise::Minimum
        | Elementwise::Intdiv
        | Elementwise::Abs
        | Elementwise::Clz => (
            first,
            alike && first == DType::I32 && out_t == first,
            "in_out_t is i32_t",
        ),
        Elementwise::ArithmeticRightShift { .. }
        | Elementwise::BitwiseAnd
        | Elementwise::BitwiseOr
        | Elementwise::BitwiseXor
        | Elementwise::LogicalLeftShift
        | Elementwise::LogicalRightShift
        | Elementwise::BitwiseNot
        | Elementwise::Negate { .. } => (
            first,
            alike && is_integer(first) && out_t == first,
            "in_out_t is i8_t, i16_t or i32_t",
        ),
        Elementwise::LogicalAnd
        | Elementwise::LogicalOr
        | Elementwise::LogicalXor
        | Elementwise::LogicalNot => (
            first,
            alike && first == DType::Bool && out_t == first,
            "in_out_t is bool_t",
        ),
        Elementwise::Mul { .. } => (
            first,
            alike && is_integer(first) && out_t == DType::I32,
            "in_t is i8_t, i16_t or i32_t, and out_t i32_t",
        ),
        Elementwise::Equal | Elementwise::Greater | Elementwise::GreaterEqual => (
            first,
            alike && first == DType::I32 && out_t == DType::Bool,
            "in_t is i32_t, and out_t bool_t",
        ),
        Elementwise::Select => (
            dtypes[1],
            first == DType::Bool
                && dtypes[1] == dtypes[2]
                && matches!(dtypes[1], DType::Bool | DType::I8 | DType::I16 | DType::I32)
                && out_t == dtypes[1],
            "input1 is of bool_t, and input2, input3 and output of in_out_t, which is bool_t, \
             i8_t, i16_t or i32_t",
        ),
    };
    if !admitted {
        return Err(signature(operator, condition));
    }
    let mut plan = Plan {
        in_t,
        shift: 0,
        input1_zp: 0,
        output_zp: 0,
    };
    match operation {
        Elementwise::Mul { shift } => {
            plan.shift = one_value(operator, shift, DType::I8, "shift is one value of i8_t")?;
        }
        Elementwise::Negate {
            input1_zp,
            output_zp,
        } => {
            plan.input1_zp = one_value(
                operator,
                input1_zp,
                in_t,
                "input1_zp is one value of in_out_t",
            )?;
            plan.output_zp = one_value(
                operator,
                output_zp,
                in_t,
                "output_zp is one value of in_out_t",
            )?;
        }
        _ => {}
    }
    if output.shape.len() > MAX_RANK {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "rank(shape) <= MAX_RANK",
        ));
    }
    if operation.arity() == 1 {
        if output.shape != inputs[0].shape {
            return Err(signature(operator, "output is of the shape of input1"));
        }
    } else {
        let mut shape = inputs[0].shape.to_vec();
        for input in &inputs[1..] {
            shape = broadcast_shape(operator, &shape, input.shape)?;
        }
        if shape != output.shape {
            return Err(error_if(
                operator,
                if operation.arity() == 3 {
                    "shape != broadcast_shape(broadcast_shape(shape1, shape2), shape3)"
                } else {
                    "shape != broadcast_shape(shape1, shape2)"
                },
            ));
        }
    }
    if let Elementwise::Negate { .. } = operation {
        if in_t != DType::I8 && plan.input1_zp != 0 {
            return Err(error_if(
                operator,
                "!is_same<in_out_t,i8_t>() && input1_zp != 0",
            ));
        }
        if in_t != DType::I8 && plan.output_zp != 0 {
            return Err(error_if(
                operator,
                "!is_same<in_out_t,i8_t>() && output_zp != 0",
            ));
        }
    }
    if tensor_size(output.shape).is_none() {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(plan)
}

/// The `REQUIRE`s an elementwise operator states outside its loop, over its
/// compile time constants alone: MUL's `shift` is 0 to 63, and 0 unless the
/// product is of `i32_t`.
pub(crate) fn constant_requires(operation: &Elementwise<'_>, plan: &Plan) -> Result<(), Invalid> {
    if let Elementwise::Mul { .. } = operation {
        let operator = operation.operator();
        if !(0..=63).contains(&plan.shift) {
            return Err(require(operator, "0 <= shift && shift <= 63"));
        }
        if plan.in_t != DType::I32 && plan.shift != 0 {
            return Err(require(operator, "is_same<in_t,i32_t>() || shift == 0"));
        }
    }
    Ok(())
}

/// The `REQUIRE` of a shift of a value of `in_t` by `value2`: 0 to one less
/// than its width.
pub(crate) const fn shift_condition(in_t: DType) -> &'static str {
    match in_t {
        DType::I8 => "is_same<in_out_t,i8_t>() && 0 <= value2 && value2 <= 7",
        DType::I16 => "is_same<in_out_t,i16_t>() && 0 <= value2 && value2 <= 15",
        _ => "is_same<in_out_t,i32_t>() && 0 <= value2 && value2 <= 31",
    }
}

/// The most a shift of a value of `in_t` may be, one less than its width.
pub(crate) const fn most_shift(in_t: DType) -> i64 {
    in_t.width() as i64 - 1
}

/// The rounding term of an `i32_t` product shifted right by `shift`, which
/// is above 0: half of what the shift divides by.
pub(crate) const fn product_round(shift: i64) -> i128 {
    1i128 << (shift - 1)
}

/// The output element of an elementwise operator for the elements `values`
/// of its inputs at its index, as its operation function computes it, or the
/// `REQUIRE` that fails.
pub(crate) fn apply(
    operation: &Elementwise<'_>,
    plan: &Plan,
    values: &[i64],
) -> Result<i64, Invalid> {
    let operator = operation.operator();
    let in_t = plan.in_t;
    let value1 = values[0];
    let value2 = values.get(1).copied().unwrap_or(0);
    let shift_in_range = || {
        if (0..=most_shift(in_t)).contains(&value2) {
            Ok(())
        } else {
            Err(require(operator, shift_condition(in_t)))
        }
    };
    Ok(match operation {
        Elementwise::Add => apply_add_s(operator, in_t, value1, value2)?,
        Elementwise::Sub => apply_sub_s(operator, in_t, value1, value2)?,
        Elementwise::Maximum => value1.max(value2),
        Elementwise::Minimum => value1.min(value2),
        Elementwise::BitwiseAnd | Elementwise::LogicalAnd => value1 & value2,
        Elementwise::BitwiseOr | Elementwise::LogicalOr => value1 | value2,
        Elementwise::BitwiseXor | Elementwise::LogicalXor => value1 ^ value2,
        Elementwise::Intdiv => {
            if value2 == 0 {
                return Err(require(operator, "value2 != 0"));
            }
            apply_intdiv_s(operator, in_t, value1, value2)?
        }
        Elementwise::Mul { .. } => {
            if in_t == DType::I32 && plan.shift > 0 {
                let product = i128::from(value1) * i128::from(value2);
                let shifted = (product + product_round(plan.shift)) >> plan.shift;
                if !(i128::from(i32::MIN)..=i128::from(i32::MAX)).contains(&shifted) {
                    return Err(require(
                        operator,
                        "product >= minimum_s<i32_t>() && product <= maximum_s<i32_t>()",
                    ));
                }
                shifted as i64
            } else {
                apply_mul_s(DType::I32, value1, value2)
            }
        }
        Elementwise::ArithmeticRightShift { round } => {
            shift_in_range()?;
            let result = apply_arith_rshift(value1, value2);
            if *round && value2 > 0 && apply_arith_rshift(value1, value2 - 1) & 1 != 0 {
                result + 1
            } else {
                result
            }
        }
        Elementwise::LogicalLeftShift => {
            shift_in_range()?;
            truncate(value1 << value2, in_t.width())
        }
        Elementwise::LogicalRightShift => {
            shift_in_range()?;
            apply_logical_rshift(value1, value2, in_t.width())
        }
        Elementwise::Equal => i64::from(value1 == value2),
        Elementwise::Greater => i64::from(value1 > value2),
        Elementwise::GreaterEqual => i64::from(value1 >= value2),
        Elementwise::Abs => {
            if value1 < 0 {
                apply_sub_s(operator, in_t, 0, value1)?
            } else {
                value1
            }
        }
        Elementwise::BitwiseNot => !value1,
        Elementwise::Clz => count_leading_zeros(value1),
        Elementwise::LogicalNot => 1 - value1,
        Elementwise::Negate { .. } => {
            let value = apply_sub_s(operator, DType::I32, value1, plan.input1_zp)?;
            let value = apply_sub_s(operator, DType::I32, 0, value)?;
            let value = apply_add_s(operator, DType::I32, value, plan.output_zp)?;
            apply_clip_s(operator, value, in_t.minimum_s(), in_t.maximum_s())?
        }
        Elementwise::Select => {
            if value1 != 0 {
                value2
            } else {
                values[2]
            }
        }
    })
}

/// An elementwise operator's check: its inputs' types, the output's type and
/// shape, its compile time constants, its output's rank and number of
/// elements at the level, and NEGATE's zero points, each condition in the
/// order the specification states it.
pub fn check_elementwise(
    operation: &Elementwise<'_>,
    inputs: &[TensorType<'_>],
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_elementwise(operation, inputs, output).map(|_| ())
}

/// An elementwise operator of `inputs`, its output of `shape`: each element
/// computed from the elements of the inputs at its index, each input
/// broadcast to `shape`, as its operation function computes it.
pub fn elementwise(
    operation: &Elementwise<'_>,
    inputs: &[&Tensor],
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let operator = operation.operator();
    let types: Vec<TensorType<'_>> = inputs.iter().map(|input| input.tensor_type()).collect();
    let dtypes: Vec<DType> = types.iter().map(|ty| ty.dtype).collect();
    let out_t = operation.output_type(&dtypes);
    let plan = plan_elementwise(
        operation,
        &types,
        TensorType {
            dtype: out_t,
            shape,
        },
    )?;
    constant_requires(operation, &plan)?;
    let size = tensor_size(shape).unwrap_or(0);
    let mut values = Vec::with_capacity(size);
    let mut read = Vec::with_capacity(inputs.len());
    for offset in 0..size {
        let index = index_of(shape, offset);
        read.clear();
        for input in inputs {
            let at = apply_broadcast(operator, shape, input.shape(), &index)?;
            read.push(input.values()[offset_of(input.shape(), &at)]);
        }
        values.push(apply(operation, &plan, &read)?);
    }
    Ok(Tensor::computed(out_t, shape.to_vec(), values))
}
