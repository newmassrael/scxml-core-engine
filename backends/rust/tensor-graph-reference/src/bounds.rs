// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bounds of the values a tensor graph computes over its inputs' domain
//! (docs/adr/0177, D2 and D7): for each value, an interval that holds every
//! element it takes on every input of the domain, and for each `REQUIRE` an
//! operation function states over the elements, whether it holds on every one
//! of them.
//!
//! This is interval abstract interpretation (Cousot and Cousot, POPL 1977)
//! over the operators of the accepted set. Each operator's bounds hold its
//! arguments to its check first, as the operator does, and read its arguments
//! as the operator reads them. Where a helper is monotone in what it reads and
//! its `REQUIRE` holds on an interval exactly where it holds at the interval's
//! ends (a sum, a difference, a scale, a clip), the helper itself is evaluated
//! at the ends, so the bounds and the operator share one arithmetic.
//!
//! The bounds are sound: a `REQUIRE` they show to hold holds for every input
//! of the domain. One they do not show to hold is refused as unpredictable
//! ([`Clause::Require`]) whether or not an input that fails it exists, since a
//! graph is admitted only where its totality is proved (docs/adr/0133).
//!
//! A value's bounds are held per element along the dimensions where they vary
//! and once along every other: a graph input of the whole range of its type is
//! one interval, an input whose `<sce:requires>` bounds each element one
//! interval per element, a CONST one interval per element, and an operator's output
//! varies along a dimension only where an argument it reads there varies.

use alloc::vec;
use alloc::vec::Vec;

use crate::arith::{
    apply_add_s, apply_arith_rshift, apply_clip_s, apply_clip_u32, apply_intdiv_s, apply_scale_16,
    apply_scale_32, apply_sub_s, count_leading_zeros, zero_extend,
};
use crate::cast::check_cast;
use crate::conv::{plan_convolution, Convolve, MOST_RANK};
use crate::elementwise::{
    constant_requires, most_shift, plan_elementwise, product_round, shift_condition, Elementwise,
    Plan,
};
use crate::layout::{
    piece_of, plan_concat, plan_pad, plan_reverse, plan_slice, plan_tile, plan_transpose, unpadded,
};
use crate::ops::{
    check_clamp, check_reshape, plan_argmax, plan_matmul, plan_rescale, MatmulPlan, Rescale,
    RescalePlan, RoundingMode,
};
use crate::pool::{averaged, plan_avg_pool2d, plan_max_pool2d, AvgPlan, Pooling, Window};
use crate::reduce::{plan_reduce, Reduction};
use crate::resize::{out_t_of, plan_resize, ResizeMode};
use crate::scatter_gather::{
    gathered_row, plan_gather, plan_scatter, scattered_row, written_twice, Rows,
};
use crate::table::{apply_lookup_s, check_table, segment_of, slope_at};
use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
};

/// The least and the most value an element takes, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    pub least: i64,
    pub most: i64,
}

impl Interval {
    /// The interval of the one value `value`.
    pub const fn exactly(value: i64) -> Interval {
        Interval {
            least: value,
            most: value,
        }
    }

    /// Every value of `dtype` read signed.
    pub const fn of_type(dtype: DType) -> Interval {
        Interval {
            least: dtype.minimum_s(),
            most: dtype.maximum_s(),
        }
    }

    /// Whether `value` is in the interval.
    pub fn contains(self, value: i64) -> bool {
        (self.least..=self.most).contains(&value)
    }

    /// The least interval that holds both.
    fn hull(self, other: Interval) -> Interval {
        Interval {
            least: self.least.min(other.least),
            most: self.most.max(other.most),
        }
    }
}

/// The bounds of a value of a graph: its data type, its shape, and the
/// interval of each element, held along the dimensions where they vary.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Bounds {
    dtype: DType,
    shape: Vec<usize>,
    /// Each dimension's extent where the intervals vary along it, 1 where
    /// they do not; the shape itself for a value of no element.
    extents: Vec<usize>,
    /// The intervals in row-major order over `extents`.
    intervals: Vec<Interval>,
}

impl Bounds {
    /// The bounds of a graph input whose domain is every value of its type
    /// (docs/adr/0177, D7): one interval, the type's range.
    pub fn of_type(ty: TensorType<'_>) -> Bounds {
        Bounds::uniform(ty.dtype, ty.shape, Interval::of_type(ty.dtype))
    }

    /// The bounds of a tensor whose every element is known, a CONST's: each
    /// element its own value.
    pub fn of_tensor(tensor: &Tensor) -> Bounds {
        Bounds {
            dtype: tensor.dtype(),
            shape: tensor.shape().to_vec(),
            extents: tensor.shape().to_vec(),
            intervals: tensor
                .values()
                .iter()
                .map(|&value| Interval::exactly(value))
                .collect(),
        }
    }

    /// The bounds of a graph input whose domain its `<sce:requires>` narrows
    /// (docs/adr/0177, D7): every element in the one interval of `intervals`,
    /// or each element in its own, one interval per element in row-major
    /// order. `None` where `intervals` is neither one long nor one per
    /// element, or where an interval is empty or holds a value that is not of
    /// the data type.
    pub fn within(ty: TensorType<'_>, intervals: Vec<Interval>) -> Option<Bounds> {
        let whole = Interval::of_type(ty.dtype);
        if intervals.iter().any(|interval| {
            interval.least > interval.most
                || interval.least < whole.least
                || interval.most > whole.most
        }) {
            return None;
        }
        if intervals.len() == 1 {
            return Some(Bounds::uniform(ty.dtype, ty.shape, intervals[0]));
        }
        if Some(intervals.len()) != tensor_size(ty.shape) {
            return None;
        }
        Some(Bounds {
            dtype: ty.dtype,
            shape: ty.shape.to_vec(),
            extents: ty.shape.to_vec(),
            intervals,
        })
    }

    /// The bounds of a value of `dtype` and `shape` whose every element is in
    /// `interval`.
    fn uniform(dtype: DType, shape: &[usize], interval: Interval) -> Bounds {
        if tensor_size(shape) == Some(0) {
            return Bounds {
                dtype,
                shape: shape.to_vec(),
                extents: shape.to_vec(),
                intervals: Vec::new(),
            };
        }
        Bounds {
            dtype,
            shape: shape.to_vec(),
            extents: vec![1; shape.len()],
            intervals: vec![interval],
        }
    }

    pub fn dtype(&self) -> DType {
        self.dtype
    }

    pub fn shape(&self) -> &[usize] {
        &self.shape
    }

    /// The type of the value: its data type and its shape.
    pub fn tensor_type(&self) -> TensorType<'_> {
        TensorType {
            dtype: self.dtype,
            shape: &self.shape,
        }
    }

    /// The interval of the element at `index`. An index of more dimensions
    /// than the value's is read right-aligned, its leading ones left out, and
    /// a dimension along which the intervals do not vary is read at 0, which
    /// is how an operand is read where it is broadcast.
    pub fn at(&self, index: &[usize]) -> Interval {
        let skip = index.len().saturating_sub(self.extents.len());
        let read: Vec<usize> = self
            .extents
            .iter()
            .zip(&index[skip..])
            .map(|(&extent, &at)| if extent == 1 { 0 } else { at })
            .collect();
        self.intervals[offset_of(&self.extents, &read)]
    }

    /// The interval of the element at `offset` in row-major order, which is
    /// below the value's number of elements.
    pub fn of_element(&self, offset: usize) -> Interval {
        self.at(&index_of(&self.shape, offset))
    }

    /// Whether the intervals vary along `axis` of a value of `rank`
    /// dimensions the value is right-aligned in.
    fn varies_along(&self, rank: usize, axis: usize) -> bool {
        let skip = rank.saturating_sub(self.extents.len());
        axis >= skip && self.extents[axis - skip] != 1
    }
}

/// The bounds of a value of `dtype` and `shape` that vary along the
/// dimensions where `extents` is not 1, each element's interval what
/// `interval` gives for its index among them; no interval is asked of a value
/// of no element.
fn tabulate(
    operator: Operator,
    dtype: DType,
    shape: &[usize],
    extents: Vec<usize>,
    mut interval: impl FnMut(&[usize]) -> Result<Interval, Invalid>,
) -> Result<Bounds, Invalid> {
    if tensor_size(shape) == Some(0) {
        return Ok(Bounds::uniform(dtype, shape, Interval::exactly(0)));
    }
    let Some(size) = tensor_size(&extents) else {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    };
    let intervals = (0..size)
        .map(|offset| interval(&index_of(&extents, offset)))
        .collect::<Result<Vec<Interval>, Invalid>>()?;
    Ok(Bounds {
        dtype,
        shape: shape.to_vec(),
        extents,
        intervals,
    })
}

/// `f` of every value of `interval`, `f` nondecreasing: its value at each
/// end, each end refused as `f` refuses it.
fn monotone(
    interval: Interval,
    mut f: impl FnMut(i64) -> Result<i64, Invalid>,
) -> Result<Interval, Invalid> {
    Ok(Interval {
        least: f(interval.least)?,
        most: f(interval.most)?,
    })
}

/// `a * b` for every `a` and `b` of the two intervals, converted to `t`
/// (`apply_mul_s`): the products of the ends, or every value of `t` where a
/// product leaves it and is truncated.
fn product(t: DType, a: Interval, b: Interval) -> Interval {
    let ends = [
        i128::from(a.least) * i128::from(b.least),
        i128::from(a.least) * i128::from(b.most),
        i128::from(a.most) * i128::from(b.least),
        i128::from(a.most) * i128::from(b.most),
    ];
    let least = ends.iter().copied().fold(i128::MAX, i128::min);
    let most = ends.iter().copied().fold(i128::MIN, i128::max);
    let whole = Interval::of_type(t);
    if least < i128::from(whole.least) || most > i128::from(whole.most) {
        return whole;
    }
    Interval {
        least: least as i64,
        most: most as i64,
    }
}

/// `truncate` of every value of `interval` to `width` bits read signed: the
/// values shifted by a multiple of `1 << width` where the interval lies in one
/// window of that many values, every value of the width otherwise.
fn truncated(interval: Interval, width: u32) -> Interval {
    let span = 1i64 << width;
    let whole = Interval {
        least: -(span / 2),
        most: span / 2 - 1,
    };
    let window = |value: i64| (value - whole.least).div_euclid(span);
    if window(interval.least) != window(interval.most) {
        return whole;
    }
    let shift = window(interval.least) * span;
    Interval {
        least: interval.least - shift,
        most: interval.most - shift,
    }
}

/// `zero_extend` of every value of `interval`, values of a type of `width`
/// bits: a negative value reads `1 << width` more.
fn zero_extended(interval: Interval, width: u32) -> Interval {
    let span = 1i64 << width;
    if interval.least >= 0 {
        interval
    } else if interval.most < 0 {
        Interval {
            least: interval.least + span,
            most: interval.most + span,
        }
    } else {
        Interval {
            least: 0,
            most: span - 1,
        }
    }
}

/// `apply_clip_u<i32_t>` of every value of `interval`, values of `i32_t`, to
/// `[0, most]`, `most` below `1 << 31`: a value that is negative read signed
/// reads at least `1 << 31` unsigned and clips to `most`, and every other is
/// clipped as it reads.
fn clipped_unsigned(
    operator: Operator,
    interval: Interval,
    most: i64,
) -> Result<Interval, Invalid> {
    let clip = |value: i64| apply_clip_u32(operator, value, 0, most);
    if interval.least >= 0 {
        return monotone(interval, clip);
    }
    let negative = Interval::exactly(clip(interval.least)?);
    if interval.most < 0 {
        return Ok(negative);
    }
    let rest = monotone(
        Interval {
            least: 0,
            most: interval.most,
        },
        clip,
    )?;
    Ok(rest.hull(negative))
}

/// IDENTITY's bounds: its input's.
pub fn identity(input1: &Bounds) -> Bounds {
    input1.clone()
}

/// RESHAPE's bounds: its input's elements in their row-major order, read in
/// `shape`.
pub fn reshape(input1: &Bounds, shape: &[usize]) -> Result<Bounds, Invalid> {
    let operator = Operator::Reshape;
    check_reshape(
        input1.tensor_type(),
        TensorType {
            dtype: input1.dtype,
            shape,
        },
    )?;
    if input1.intervals.len() == 1 && input1.extents.iter().all(|&extent| extent == 1) {
        return Ok(Bounds::uniform(input1.dtype, shape, input1.intervals[0]));
    }
    tabulate(operator, input1.dtype, shape, shape.to_vec(), |index| {
        Ok(input1.at(&index_of(&input1.shape, offset_of(shape, index))))
    })
}

/// ADD's bounds: each sum of the two inputs broadcast to `shape`, where
/// `apply_add_s` requires it to be a value of `i32_t`.
pub fn add(input1: &Bounds, input2: &Bounds, shape: &[usize]) -> Result<Bounds, Invalid> {
    elementwise(&Elementwise::Add, &[input1, input2], shape)
}

/// An elementwise operator's bounds: each element's interval from the
/// intervals of the inputs' elements at its index, each input broadcast to
/// `shape`, varying along a dimension where an input's bounds vary along it.
/// Its `REQUIRE`s over its compile time constants hold or fail for every
/// input alike; each one over the elements is held to the intervals.
pub fn elementwise(
    operation: &Elementwise<'_>,
    inputs: &[&Bounds],
    shape: &[usize],
) -> Result<Bounds, Invalid> {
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
    let rank = shape.len();
    let extents = shape
        .iter()
        .enumerate()
        .map(|(axis, &extent)| {
            if inputs.iter().any(|input| input.varies_along(rank, axis)) {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(operator, out_t, shape, extents, |index| {
        let intervals: Vec<Interval> = inputs.iter().map(|input| input.at(index)).collect();
        elementwise_interval(operation, &plan, &intervals)
    })
}

/// The least interval that holds `f` of each corner of the two intervals:
/// every value `f` takes on them where it is monotone in each argument with
/// the other held, whatever the direction.
fn corners(
    a: Interval,
    b: Interval,
    mut f: impl FnMut(i64, i64) -> Result<i64, Invalid>,
) -> Result<Interval, Invalid> {
    let first = Interval::exactly(f(a.least, b.least)?);
    Ok(first
        .hull(Interval::exactly(f(a.least, b.most)?))
        .hull(Interval::exactly(f(a.most, b.least)?))
        .hull(Interval::exactly(f(a.most, b.most)?)))
}

/// The least `2^k - 1` at least `value`, which is at least 0: the most a
/// bitwise OR or XOR of two values from 0 to `value` gives.
fn ones_through(value: i64) -> i64 {
    if value == 0 {
        0
    } else {
        (1i64 << (64 - value.leading_zeros())) - 1
    }
}

/// The interval of an element of an elementwise operator from the intervals
/// `x` of its inputs' elements at its index, each `REQUIRE` it states over
/// them held to every value of theirs.
fn elementwise_interval(
    operation: &Elementwise<'_>,
    plan: &Plan,
    x: &[Interval],
) -> Result<Interval, Invalid> {
    let operator = operation.operator();
    let in_t = plan.in_t;
    let a = x[0];
    let b = x.get(1).copied().unwrap_or(Interval::exactly(0));
    let require = |condition: &'static str| Invalid::of(operator, Clause::Require, condition);
    let shift_in_range = || {
        if b.least >= 0 && b.most <= most_shift(in_t) {
            Ok(())
        } else {
            Err(require(shift_condition(in_t)))
        }
    };
    let bool_of = |holds: bool, fails: bool| {
        if holds {
            Interval::exactly(1)
        } else if fails {
            Interval::exactly(0)
        } else {
            Interval::of_type(DType::Bool)
        }
    };
    Ok(match operation {
        Elementwise::Add => Interval {
            least: apply_add_s(operator, in_t, a.least, b.least)?,
            most: apply_add_s(operator, in_t, a.most, b.most)?,
        },
        Elementwise::Sub => Interval {
            least: apply_sub_s(operator, in_t, a.least, b.most)?,
            most: apply_sub_s(operator, in_t, a.most, b.least)?,
        },
        Elementwise::Maximum => Interval {
            least: a.least.max(b.least),
            most: a.most.max(b.most),
        },
        Elementwise::Minimum => Interval {
            least: a.least.min(b.least),
            most: a.most.min(b.most),
        },
        Elementwise::BitwiseAnd => {
            // A value at least 0 keeps only bits of the other at least 0.
            match (a.least >= 0, b.least >= 0) {
                (true, true) => Interval {
                    least: 0,
                    most: a.most.min(b.most),
                },
                (true, false) => Interval {
                    least: 0,
                    most: a.most,
                },
                (false, true) => Interval {
                    least: 0,
                    most: b.most,
                },
                (false, false) => Interval::of_type(in_t),
            }
        }
        Elementwise::BitwiseOr | Elementwise::BitwiseXor => {
            if a.least >= 0 && b.least >= 0 {
                Interval {
                    least: 0,
                    most: ones_through(a.most.max(b.most)),
                }
            } else {
                Interval::of_type(in_t)
            }
        }
        Elementwise::LogicalAnd => Interval {
            least: a.least & b.least,
            most: a.most & b.most,
        },
        Elementwise::LogicalOr => Interval {
            least: a.least | b.least,
            most: a.most | b.most,
        },
        Elementwise::LogicalXor => {
            if a.least == a.most && b.least == b.most {
                Interval::exactly(a.least ^ b.least)
            } else {
                Interval::of_type(DType::Bool)
            }
        }
        Elementwise::Intdiv => {
            if b.contains(0) {
                return Err(require("value2 != 0"));
            }
            // The divisors are all above 0 or all below it, so the quotient
            // rounded toward zero is monotone in each argument with the
            // other held, and each REQUIRE of apply_intdiv_s holds on the
            // rectangle where it holds at its corners.
            corners(a, b, |value1, value2| {
                apply_intdiv_s(operator, in_t, value1, value2)
            })?
        }
        Elementwise::Mul { .. } => {
            if in_t == DType::I32 && plan.shift > 0 {
                let ends = [
                    i128::from(a.least) * i128::from(b.least),
                    i128::from(a.least) * i128::from(b.most),
                    i128::from(a.most) * i128::from(b.least),
                    i128::from(a.most) * i128::from(b.most),
                ];
                let shifted = |product: i128| -> Result<i64, Invalid> {
                    let result = (product + product_round(plan.shift)) >> plan.shift;
                    if (i128::from(i32::MIN)..=i128::from(i32::MAX)).contains(&result) {
                        Ok(result as i64)
                    } else {
                        Err(require(
                            "product >= minimum_s<i32_t>() && product <= maximum_s<i32_t>()",
                        ))
                    }
                };
                // The rounded shift is nondecreasing in the product.
                Interval {
                    least: shifted(ends.iter().copied().fold(i128::MAX, i128::min))?,
                    most: shifted(ends.iter().copied().fold(i128::MIN, i128::max))?,
                }
            } else {
                product(DType::I32, a, b)
            }
        }
        Elementwise::ArithmeticRightShift { round } => {
            shift_in_range()?;
            // With or without its rounding, the shift is nondecreasing in
            // the value and monotone in the shift, in the direction of the
            // value's sign.
            corners(a, b, |value1, value2| {
                let result = apply_arith_rshift(value1, value2);
                Ok(
                    if *round && value2 > 0 && apply_arith_rshift(value1, value2 - 1) & 1 != 0 {
                        result + 1
                    } else {
                        result
                    },
                )
            })?
        }
        Elementwise::LogicalLeftShift => {
            shift_in_range()?;
            let shifted = corners(a, b, |value1, value2| Ok(value1 << value2))?;
            truncated(shifted, in_t.width())
        }
        Elementwise::LogicalRightShift => {
            shift_in_range()?;
            let bits = zero_extended(a, in_t.width());
            truncated(
                Interval {
                    least: bits.least >> b.most,
                    most: bits.most >> b.least,
                },
                in_t.width(),
            )
        }
        Elementwise::Equal => bool_of(
            a.least == a.most && b.least == b.most && a.least == b.least,
            a.most < b.least || b.most < a.least,
        ),
        Elementwise::Greater => bool_of(a.least > b.most, a.most <= b.least),
        Elementwise::GreaterEqual => bool_of(a.least >= b.most, a.most < b.least),
        Elementwise::Abs => {
            // `apply_sub_s(0, value1)` of each value below 0, which fails
            // only at the least value of the type.
            let negated = |value: i64| apply_sub_s(operator, in_t, 0, value);
            if a.least >= 0 {
                a
            } else if a.most <= 0 {
                Interval {
                    least: negated(a.most)?,
                    most: negated(a.least)?,
                }
            } else {
                Interval {
                    least: 0,
                    most: negated(a.least)?.max(a.most),
                }
            }
        }
        Elementwise::BitwiseNot => Interval {
            least: !a.most,
            most: !a.least,
        },
        Elementwise::Clz => {
            // 0 for a value below 0, 32 for 0, and nonincreasing above it.
            if a.least >= 0 {
                Interval {
                    least: count_leading_zeros(a.most),
                    most: count_leading_zeros(a.least),
                }
            } else if a.most < 0 {
                Interval::exactly(0)
            } else {
                Interval { least: 0, most: 32 }
            }
        }
        Elementwise::LogicalNot => Interval {
            least: 1 - a.most,
            most: 1 - a.least,
        },
        Elementwise::Negate { .. } => {
            // Each step is monotone, so the chain is nonincreasing in the
            // value and each REQUIRE holds where it holds at the ends.
            let negate = |value: i64| -> Result<i64, Invalid> {
                let value = apply_sub_s(operator, DType::I32, value, plan.input1_zp)?;
                let value = apply_sub_s(operator, DType::I32, 0, value)?;
                let value = apply_add_s(operator, DType::I32, value, plan.output_zp)?;
                apply_clip_s(operator, value, in_t.minimum_s(), in_t.maximum_s())
            };
            Interval {
                least: negate(a.most)?,
                most: negate(a.least)?,
            }
        }
        Elementwise::Select => {
            let (when, otherwise) = (b, x[2]);
            if a.least == a.most {
                if a.least != 0 {
                    when
                } else {
                    otherwise
                }
            } else {
                when.hull(otherwise)
            }
        }
    })
}

/// CLAMP's bounds: each interval clipped to `[min_val, max_val]`.
pub fn clamp(input: &Bounds, min_val: i64, max_val: i64) -> Result<Bounds, Invalid> {
    let operator = Operator::Clamp;
    check_clamp(input.tensor_type(), input.tensor_type(), min_val, max_val)?;
    let intervals = input
        .intervals
        .iter()
        .map(|&interval| {
            monotone(interval, |value| {
                apply_clip_s(operator, value, min_val, max_val)
            })
        })
        .collect::<Result<Vec<Interval>, Invalid>>()?;
    Ok(Bounds {
        dtype: input.dtype,
        shape: input.shape.clone(),
        extents: input.extents.clone(),
        intervals,
    })
}

/// MATMUL's bounds: each sum, along the inner dimension, of the products of
/// the two operands less their zero points, where `apply_sub_s` requires each
/// difference and `apply_add_s` each partial sum to be a value of the
/// accumulator's type.
pub fn matmul(
    a: &Bounds,
    b: &Bounds,
    a_zp: &Tensor,
    b_zp: &Tensor,
    output_shape: &[usize],
) -> Result<Bounds, Invalid> {
    let operator = Operator::Matmul;
    let MatmulPlan {
        out_t,
        a_zp,
        b_zp,
        height,
        inner,
        width,
        output_batch_shape,
        ..
    } = plan_matmul(a.tensor_type(), b.tensor_type(), a_zp, b_zp, output_shape)?;
    let batch_rank = output_batch_shape.len();
    let rank = batch_rank + 2;
    let mut extents: Vec<usize> = output_batch_shape
        .iter()
        .enumerate()
        .map(|(axis, &extent)| {
            if a.varies_along(rank, axis) || b.varies_along(rank, axis) {
                extent
            } else {
                1
            }
        })
        .collect();
    extents.push(if a.varies_along(rank, rank - 2) {
        height
    } else {
        1
    });
    extents.push(if b.varies_along(rank, rank - 1) {
        width
    } else {
        1
    });
    tabulate(operator, out_t, output_shape, extents, |index| {
        let (h, w) = (index[rank - 2], index[rank - 1]);
        let mut a_index = index.to_vec();
        let mut b_index = index.to_vec();
        let mut acc = Interval::exactly(0);
        for c in 0..inner {
            a_index[rank - 2] = h;
            a_index[rank - 1] = c;
            b_index[rank - 2] = c;
            b_index[rank - 1] = w;
            let (value1, value2) = (a.at(&a_index), b.at(&b_index));
            let value1 = Interval {
                least: apply_sub_s(operator, out_t, value1.least, a_zp)?,
                most: apply_sub_s(operator, out_t, value1.most, a_zp)?,
            };
            let value2 = Interval {
                least: apply_sub_s(operator, out_t, value2.least, b_zp)?,
                most: apply_sub_s(operator, out_t, value2.most, b_zp)?,
            };
            let term = product(out_t, value1, value2);
            acc = Interval {
                least: apply_add_s(operator, out_t, acc.least, term.least)?,
                most: apply_add_s(operator, out_t, acc.most, term.most)?,
            };
        }
        Ok(acc)
    })
}

/// RESCALE's bounds: each element less the input's zero point, scaled with
/// rounding, plus the output's zero point and clipped to `out_t`, where the
/// scaling helper requires its multiplier, its shift and its value, and
/// `apply_add_s` the sum, to be what they state.
pub fn rescale(input: &Bounds, out_t: DType, arguments: &Rescale<'_>) -> Result<Bounds, Invalid> {
    let operator = Operator::Rescale;
    let RescalePlan {
        channels,
        input_zp,
        output_zp,
    } = plan_rescale(input.tensor_type(), out_t, arguments)?;
    let (in_width, out_width) = (input.dtype.width(), out_t.width());
    let double_round = arguments.rounding_mode == RoundingMode::DoubleRound;
    let rank = input.shape.len();
    let mut extents = input.extents.clone();
    if arguments.per_channel && channels > 1 {
        extents[rank - 1] = channels;
    }
    tabulate(operator, out_t, &input.shape, extents, |index| {
        let read = input.at(index);
        let value = if arguments.input_unsigned {
            let read = zero_extended(read, in_width);
            let zp = zero_extend(input_zp, in_width);
            Interval {
                least: read.least - zp,
                most: read.most - zp,
            }
        } else {
            Interval {
                least: read.least - input_zp,
                most: read.most - input_zp,
            }
        };
        let channel = if arguments.per_channel {
            index[rank - 1]
        } else {
            0
        };
        let multiplier = arguments.multiplier.values()[channel];
        let shift = arguments.shift.values()[channel];
        let result = if arguments.scale32 {
            monotone(truncated(value, 32), |value| {
                apply_scale_32(operator, value, multiplier, shift, double_round)
            })?
        } else {
            monotone(value, |value| {
                apply_scale_16(operator, value, multiplier, shift)
            })?
        };
        if arguments.output_unsigned {
            let zp = zero_extend(output_zp, out_width);
            let result = monotone(result, |result| {
                apply_add_s(operator, DType::I32, result, zp)
            })?;
            let clipped = clipped_unsigned(operator, result, out_t.maximum_u())?;
            Ok(truncated(clipped, out_width))
        } else {
            let result = monotone(result, |result| {
                apply_add_s(operator, DType::I32, result, output_zp)
            })?;
            monotone(result, |result| {
                apply_clip_s(operator, result, out_t.minimum_s(), out_t.maximum_s())
            })
        }
    })
}

/// ARGMAX's bounds: an index along `axis`, which a `REQUIRE` holds to a value
/// of `i32_t`.
pub fn argmax(input: &Bounds, axis: i32, shape: &[usize]) -> Result<Bounds, Invalid> {
    let operator = Operator::Argmax;
    let axis = plan_argmax(input.tensor_type(), axis, shape)?;
    let most = i64::try_from(input.shape[axis].saturating_sub(1)).unwrap_or(i64::MAX);
    if most > i64::from(i32::MAX) {
        return Err(Invalid::of(
            operator,
            Clause::Require,
            "i <= maximum<out_t>()",
        ));
    }
    Ok(Bounds::uniform(
        DType::I32,
        shape,
        Interval { least: 0, most },
    ))
}

/// A reduction's bounds: each element's interval the fold of the intervals
/// of the input's elements along `axis` at its index, from the value the
/// accumulator starts at. Each fold is monotone in both its arguments, so
/// the least and the most accumulators are the folds of the leasts and of
/// the mosts, and REDUCE_SUM's `apply_add_s` requires each partial sum of
/// both to be a value of `i32_t`, which holds every partial sum between.
pub fn reduce(
    reduction: Reduction,
    input: &Bounds,
    axis: i32,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let in_out_t = input.dtype;
    let axis = plan_reduce(
        reduction,
        input.tensor_type(),
        axis,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let rank = shape.len();
    let length = input.shape[axis];
    let extents = shape
        .iter()
        .enumerate()
        .map(|(dimension, &extent)| {
            if dimension != axis && input.varies_along(rank, dimension) {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(reduction.operator(), in_out_t, shape, extents, |index| {
        let mut at = index.to_vec();
        let mut acc = Interval::exactly(reduction.initial(in_out_t));
        for i in 0..length {
            at[axis] = i;
            let value = input.at(&at);
            acc = Interval {
                least: reduction.fold(acc.least, value.least)?,
                most: reduction.fold(acc.most, value.most)?,
            };
        }
        Ok(acc)
    })
}

/// CAST's bounds: each element's interval converted as CAST converts a value,
/// a conversion nondecreasing in it but for a truncation, whose wrap
/// [`truncated`] holds.
pub fn cast(input: &Bounds, out_t: DType, input_unsigned: bool) -> Result<Bounds, Invalid> {
    let in_t = input.dtype;
    check_cast(
        input.tensor_type(),
        input_unsigned,
        TensorType {
            dtype: out_t,
            shape: &input.shape,
        },
    )?;
    let converted = |interval: Interval| {
        if out_t == DType::Bool {
            if !interval.contains(0) {
                Interval::exactly(1)
            } else if interval == Interval::exactly(0) {
                Interval::exactly(0)
            } else {
                Interval::of_type(DType::Bool)
            }
        } else if input_unsigned {
            truncated(zero_extended(interval, in_t.width()), out_t.width())
        } else if in_t == DType::Bool || out_t.width() >= in_t.width() {
            interval
        } else {
            truncated(interval, out_t.width())
        }
    };
    Ok(Bounds {
        dtype: out_t,
        shape: input.shape.clone(),
        extents: input.extents.clone(),
        intervals: input.intervals.iter().copied().map(converted).collect(),
    })
}

/// TABLE's bounds: for an `i8_t` input, the least and the most entry of the
/// table its interval reaches; for an `i16_t` one, the least and the most
/// value `apply_lookup_s` gives over it, each segment of the table it
/// reaches linear in the fraction, so its values over a run of the segment
/// are those at the run's ends, and each segment's slope required to be a
/// value of `i16_t`.
pub fn table(input: &Bounds, table: &Tensor) -> Result<Bounds, Invalid> {
    let in_t = input.dtype;
    let out_t = if in_t == DType::I16 {
        DType::I32
    } else {
        DType::I8
    };
    check_table(
        input.tensor_type(),
        table,
        TensorType {
            dtype: out_t,
            shape: &input.shape,
        },
    )?;
    let entries = table.values();
    let looked_up = |interval: Interval| -> Result<Interval, Invalid> {
        if in_t == DType::I8 {
            let reached =
                &entries[(interval.least + 128) as usize..=(interval.most + 128) as usize];
            return Ok(Interval {
                least: reached.iter().copied().min().unwrap_or(0),
                most: reached.iter().copied().max().unwrap_or(0),
            });
        }
        let (first, _) = segment_of(interval.least);
        let (last, _) = segment_of(interval.most);
        let mut found: Option<Interval> = None;
        for index in first..=last {
            slope_at(entries, index)?;
            let start = (index as i64) * 128 - 32768;
            let ends = [interval.least.max(start), interval.most.min(start + 127)];
            for value in ends {
                let result = Interval::exactly(apply_lookup_s(entries, value)?);
                found = Some(found.map_or(result, |found| found.hull(result)));
            }
        }
        Ok(found.unwrap_or(Interval::exactly(0)))
    };
    Ok(Bounds {
        dtype: out_t,
        shape: input.shape.clone(),
        extents: input.extents.clone(),
        intervals: input
            .intervals
            .iter()
            .copied()
            .map(looked_up)
            .collect::<Result<Vec<Interval>, Invalid>>()?,
    })
}

/// REVERSE's bounds: the input's intervals reversed along `axis`.
pub fn reverse(input: &Bounds, axis: i32) -> Result<Bounds, Invalid> {
    let axis = plan_reverse(input.tensor_type(), axis, input.tensor_type())?;
    let extents = input.extents.clone();
    let along = extents.get(axis).copied().unwrap_or(1);
    tabulate(
        Operator::Reverse,
        input.dtype,
        &input.shape,
        extents,
        |index| {
            let mut read = index.to_vec();
            read[axis] = along - 1 - index[axis];
            Ok(input.at(&read))
        },
    )
}

/// TRANSPOSE's bounds: the input's intervals with their dimensions permuted,
/// the output varying along its dimension `i` where the input varies along
/// its dimension `perms[i]`.
pub fn transpose(input: &Bounds, perms: &[i32], shape: &[usize]) -> Result<Bounds, Invalid> {
    let permutation = plan_transpose(
        input.tensor_type(),
        perms,
        TensorType {
            dtype: input.dtype,
            shape,
        },
    )?;
    let rank = input.shape.len();
    let extents = permutation
        .iter()
        .zip(shape)
        .map(|(&from, &extent)| {
            if input.varies_along(rank, from) {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(Operator::Transpose, input.dtype, shape, extents, |index| {
        let mut read = vec![0; rank];
        for (&from, &at) in permutation.iter().zip(index) {
            read[from] = at;
        }
        Ok(input.at(&read))
    })
}

/// SLICE's bounds: the input's intervals of the block it reads, the output
/// varying along a dimension where the input does.
pub fn slice(
    input: &Bounds,
    start: &Tensor,
    size: &Tensor,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let first = plan_slice(
        input.tensor_type(),
        start,
        size,
        TensorType {
            dtype: input.dtype,
            shape,
        },
    )?;
    let rank = input.shape.len();
    let extents = varying(input, rank, shape);
    tabulate(Operator::Slice, input.dtype, shape, extents, |index| {
        let read: Vec<usize> = index
            .iter()
            .zip(&first)
            .map(|(&at, &from)| at + from)
            .collect();
        Ok(input.at(&read))
    })
}

/// PAD's bounds: `pad_const` at a padding element and the input's interval
/// at every other, the output varying along a dimension where the input
/// does or that is padded.
pub fn pad(
    input: &Bounds,
    padding: &Tensor,
    pad_const: &Tensor,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let plan = plan_pad(
        input.tensor_type(),
        padding,
        pad_const,
        TensorType {
            dtype: input.dtype,
            shape,
        },
    )?;
    let rank = input.shape.len();
    let extents: Vec<usize> = shape
        .iter()
        .zip(&input.shape)
        .enumerate()
        .map(|(axis, (&extent, &input_extent))| {
            if input.varies_along(rank, axis) || extent != input_extent {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(Operator::Pad, input.dtype, shape, extents, |index| {
        Ok(match unpadded(index, &plan.before, &input.shape) {
            Some(read) => input.at(&read),
            None => Interval::exactly(plan.pad),
        })
    })
}

/// TILE's bounds: the input's intervals repeated, the output varying along a
/// dimension where the input does.
pub fn tile(input: &Bounds, multiples: &Tensor, shape: &[usize]) -> Result<Bounds, Invalid> {
    plan_tile(
        input.tensor_type(),
        multiples,
        TensorType {
            dtype: input.dtype,
            shape,
        },
    )?;
    let rank = input.shape.len();
    let extents = varying(input, rank, shape);
    tabulate(Operator::Tile, input.dtype, shape, extents, |index| {
        let read: Vec<usize> = index
            .iter()
            .zip(&input.shape)
            .map(|(&at, &extent)| at % extent)
            .collect();
        Ok(input.at(&read))
    })
}

/// CONCAT's bounds: each input's intervals where the output holds it, the
/// output varying along a dimension where an input does, and along `axis`
/// where it holds more than one input.
pub fn concat(inputs: &[&Bounds], axis: i32, shape: &[usize]) -> Result<Bounds, Invalid> {
    let dtype = inputs.first().map_or(DType::Bool, |input| input.dtype);
    let types: Vec<TensorType<'_>> = inputs.iter().map(|input| input.tensor_type()).collect();
    let axis = plan_concat(&types, axis, TensorType { dtype, shape })?;
    let rank = shape.len();
    let extents: Vec<usize> = shape
        .iter()
        .enumerate()
        .map(|(d, &extent)| {
            let varies = inputs.iter().any(|input| input.varies_along(rank, d))
                || (d == axis && inputs.len() > 1);
            if varies {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(Operator::Concat, dtype, shape, extents, |index| {
        let mut read = index.to_vec();
        let (t, at) = piece_of(inputs.iter().map(|input| input.shape[axis]), index[axis]);
        read[axis] = at;
        Ok(inputs[t].at(&read))
    })
}

/// The extents of an output of `shape` that reads `input`, of `rank`
/// dimensions, along each of its dimensions: its own where the input varies
/// along it, 1 where it does not.
fn varying(input: &Bounds, rank: usize, shape: &[usize]) -> Vec<usize> {
    shape
        .iter()
        .enumerate()
        .map(|(axis, &extent)| {
            if input.varies_along(rank, axis) {
                extent
            } else {
                1
            }
        })
        .collect()
}

/// GATHER's bounds: each output element the least interval that holds the
/// elements of `values` its index's interval reaches, every index's
/// interval held to `REQUIRE(0 <= k && (k+row_count) <= K)` at both ends;
/// no index is read where the output has no element.
pub fn gather(
    values: &Bounds,
    indices: &Bounds,
    row_count: Option<&Tensor>,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let rows = plan_gather(
        values.tensor_type(),
        indices.tensor_type(),
        row_count,
        TensorType {
            dtype: values.dtype,
            shape,
        },
    )?;
    tabulate(
        Operator::Gather,
        values.dtype,
        shape,
        shape.to_vec(),
        |index| {
            let (batch, channel) = (index[0], index[2]);
            let (at, row) = (index[1] / rows.row_count, index[1] % rows.row_count);
            let reach = indices.at(&[batch, at]);
            let least = gathered_row(reach.least, rows)?;
            let most = gathered_row(reach.most, rows)?;
            let mut found = values.at(&[batch, least + row, channel]);
            for first in least + 1..=most {
                found = found.hull(values.at(&[batch, first + row, channel]));
            }
            Ok(found)
        },
    )
}

/// SCATTER's bounds: each output element the interval of `values_in`'s
/// where no index can write it, the interval of the one row of `input`
/// written there where an index of one value writes it, and the least
/// interval that holds them all where an index of more values can. Every
/// index's interval is held to `REQUIRE(0 <= k+r && k+r < K)` at both
/// ends, and the rows two indices of a batch can write to
/// `REQUIRE(output_modified[n,k+r,c] == false)`: no row of one is a row of
/// the other for any of their values. No index is read where the operator
/// writes no element.
pub fn scatter(
    values_in: &Bounds,
    indices: &Bounds,
    input: &Bounds,
    row_count: Option<&Tensor>,
) -> Result<Bounds, Invalid> {
    let rows = plan_scatter(
        values_in.tensor_type(),
        indices.tensor_type(),
        input.tensor_type(),
        row_count,
        values_in.tensor_type(),
    )?;
    let Rows {
        n, c, w, row_count, ..
    } = rows;
    if n == 0 || w == 0 || c == 0 {
        return Ok(values_in.clone());
    }
    // The first and the last row each index can write.
    let reach = (0..n * w)
        .map(|at| {
            let index = indices.at(&[at / w, at % w]);
            let first = scattered_row(index.least, 0, rows)?;
            let last = scattered_row(index.most, row_count - 1, rows)?;
            Ok((first, last))
        })
        .collect::<Result<Vec<(usize, usize)>, Invalid>>()?;
    for batch in reach.chunks_exact(w) {
        for (at, &(first, last)) in batch.iter().enumerate() {
            if batch[at + 1..]
                .iter()
                .any(|&(other_first, other_last)| other_first <= last && first <= other_last)
            {
                return Err(written_twice());
            }
        }
    }
    let shape = values_in.shape.clone();
    tabulate(
        Operator::Scatter,
        values_in.dtype,
        &shape,
        shape.clone(),
        |index| {
            let (batch, to, channel) = (index[0], index[1], index[2]);
            let mut found = values_in.at(index);
            for at in 0..w {
                let (first, last) = reach[batch * w + at];
                // The least and the most value of the index.
                let (least, most) = (first, last + 1 - row_count);
                for row in 0..row_count {
                    if least + row <= to && to <= most + row {
                        let written = input.at(&[batch, at * row_count + row, channel]);
                        if least == most {
                            return Ok(written);
                        }
                        found = found.hull(written);
                    }
                }
            }
            Ok(found)
        },
    )
}

/// The dimensions along which the bounds of a pooling operator's output
/// vary: its batches and its channels where the input's vary along them,
/// and each of its spatial coordinates, whose windows hold fewer elements at
/// the input's edges.
fn pooled_extents(input: &Bounds, pooling: Pooling) -> Vec<usize> {
    vec![
        if input.varies_along(4, 0) {
            pooling.n
        } else {
            1
        },
        pooling.output[0],
        pooling.output[1],
        if input.varies_along(4, 3) {
            pooling.c
        } else {
            1
        },
    ]
}

/// MAX_POOL2D's bounds: the greatest element of a window is at least the
/// greatest of its elements' least values and at most the greatest of their
/// most values.
pub fn max_pool2d(input: &Bounds, window: Window<'_>, shape: &[usize]) -> Result<Bounds, Invalid> {
    let in_out_t = input.dtype;
    let pooling = plan_max_pool2d(
        input.tensor_type(),
        window,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let extents = pooled_extents(input, pooling);
    tabulate(Operator::MaxPool2d, in_out_t, shape, extents, |index| {
        let (rows, columns) = (pooling.span(0, index[1]), pooling.span(1, index[2]));
        let mut acc = Interval::exactly(in_out_t.minimum_s());
        for y in rows.0..rows.1 {
            for x in columns.0..columns.1 {
                let value = input.at(&[index[0], y, x, index[3]]);
                acc = Interval {
                    least: acc.least.max(value.least),
                    most: acc.most.max(value.most),
                };
            }
        }
        Ok(acc)
    })
}

/// AVG_POOL2D's bounds: each element of a window less the input's zero point,
/// summed in `i32_t`, where `apply_sub_s` and `apply_add_s` require each
/// difference and each partial sum to stay in it, then divided by the number
/// of the window's elements, plus the output's zero point and clipped, a
/// division nondecreasing in the sum whose `REQUIRE`s hold on an interval
/// where they hold at its ends.
pub fn avg_pool2d(
    input: &Bounds,
    input_zp: &Tensor,
    output_zp: &Tensor,
    window: Window<'_>,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let operator = Operator::AvgPool2d;
    let in_out_t = input.dtype;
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
    let extents = pooled_extents(input, pooling);
    tabulate(operator, in_out_t, shape, extents, |index| {
        let (oy, ox) = (index[1], index[2]);
        let (rows, columns) = (pooling.span(0, oy), pooling.span(1, ox));
        let mut acc = Interval::exactly(0);
        for y in rows.0..rows.1 {
            for x in columns.0..columns.1 {
                let value = monotone(input.at(&[index[0], y, x, index[3]]), |value| {
                    apply_sub_s(operator, DType::I32, value, input_zp)
                })?;
                acc = Interval {
                    least: apply_add_s(operator, DType::I32, acc.least, value.least)?,
                    most: apply_add_s(operator, DType::I32, acc.most, value.most)?,
                };
            }
        }
        let count = pooling.count(oy, ox);
        monotone(acc, |acc| averaged(acc, count, output_zp, in_out_t))
    })
}

/// A convolution's bounds: over each tap of an output element's window that
/// reads the input, the input's element less its zero point times the
/// weight's less its zero point, where `apply_sub_s` requires each
/// difference and `apply_add_s` each partial sum to stay in `acc_t`, then
/// plus the bias of the element's channel, which `apply_add_s` requires of
/// `out_t`. The bounds vary along the batches and a spatial dimension where
/// the input's do, along a spatial dimension where a window may reach past
/// the input or, transposed, step over its elements, and along the channels
/// where the weight's or the bias's do, or DEPTHWISE_CONV2D's input's.
#[allow(clippy::too_many_arguments)]
pub fn convolution(
    operator: Operator,
    input: &Bounds,
    weight: &Bounds,
    bias: &Bounds,
    input_zp: &Tensor,
    weight_zp: &Tensor,
    attributes: Convolve<'_>,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let plan = plan_convolution(
        operator,
        input.tensor_type(),
        weight.tensor_type(),
        bias.tensor_type(),
        input_zp,
        weight_zp,
        attributes,
        TensorType {
            dtype: bias.dtype,
            shape,
        },
    )?;
    let acc_t = plan.acc_t;
    let rank = shape.len();
    let mut extents = vec![if input.varies_along(rank, 0) {
        plan.n
    } else {
        1
    }];
    let reaches = plan.before.iter().zip(&plan.after);
    for (axis, (&extent, (&before, &after))) in plan.output.iter().zip(reaches).enumerate() {
        let clipped = plan.transposed() || before != 0 || after != 0;
        extents.push(if clipped || input.varies_along(rank, axis + 1) {
            extent
        } else {
            1
        });
    }
    let channels_vary = bias.varies_along(1, 0)
        || if plan.depthwise() {
            input.varies_along(rank, rank - 1)
                || weight.varies_along(rank, rank - 2)
                || weight.varies_along(rank, rank - 1)
        } else {
            weight.varies_along(rank, 0)
        };
    extents.push(if channels_vary { plan.out_channels } else { 1 });
    let (mut input_at, mut weight_at) = ([0usize; MOST_RANK], [0usize; MOST_RANK]);
    tabulate(operator, acc_t, shape, extents, |index| {
        let mut acc = Interval::exactly(0);
        for t in 0..plan.taps() {
            if !plan.tap(index, t, &mut input_at[..rank], &mut weight_at[..rank]) {
                continue;
            }
            let value = monotone(input.at(&input_at[..rank]), |value| {
                apply_sub_s(operator, acc_t, value, plan.input_zp)
            })?;
            let weight_el = monotone(weight.at(&weight_at[..rank]), |value| {
                apply_sub_s(operator, acc_t, value, plan.weight_zp)
            })?;
            let term = product(acc_t, value, weight_el);
            acc = Interval {
                least: apply_add_s(operator, acc_t, acc.least, term.least)?,
                most: apply_add_s(operator, acc_t, acc.most, term.most)?,
            };
        }
        let bias_el = bias.at(&[plan.bias_at(index[rank - 1])]);
        Ok(Interval {
            least: apply_add_s(operator, acc_t, acc.least, bias_el.least)?,
            most: apply_add_s(operator, acc_t, acc.most, bias_el.most)?,
        })
    })
}

/// RESIZE's bounds: each element a sum of the input's elements its position
/// reads, each by a weight at least 0, so the least of the sum is the sum of
/// the least values by their weights and its most the sum of the most
/// values. An element's taps along a dimension the input does not vary
/// along read elements of one interval, and its weights sum to one number,
/// so the bounds vary along it no more than the input's do.
pub fn resize(
    input: &Bounds,
    scale: &Tensor,
    offset: &Tensor,
    border: &Tensor,
    mode: ResizeMode,
    shape: &[usize],
) -> Result<Bounds, Invalid> {
    let out_t = out_t_of(input.dtype, mode).unwrap_or(input.dtype);
    let plan = plan_resize(
        input.tensor_type(),
        scale,
        offset,
        border,
        mode,
        TensorType {
            dtype: out_t,
            shape,
        },
    )?;
    let extents = shape
        .iter()
        .enumerate()
        .map(|(axis, &extent)| {
            if input.varies_along(4, axis) {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(Operator::Resize, plan.out_t, shape, extents, |index| {
        let mut sum = Interval::exactly(0);
        for (at, weight) in plan.taps(index) {
            let element = input.at(&at);
            sum = Interval {
                least: sum.least + element.least * weight,
                most: sum.most + element.most * weight,
            };
        }
        Ok(sum)
    })
}
