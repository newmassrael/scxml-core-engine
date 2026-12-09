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
    apply_add_s, apply_clip_s, apply_clip_u32, apply_scale_16, apply_scale_32, apply_sub_s,
    zero_extend,
};
use crate::ops::{
    check_add, check_clamp, check_reshape, plan_argmax, plan_matmul, plan_rescale, MatmulPlan,
    Rescale, RescalePlan, RoundingMode,
};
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
    let operator = Operator::Add;
    check_add(
        input1.tensor_type(),
        input2.tensor_type(),
        TensorType {
            dtype: DType::I32,
            shape,
        },
    )?;
    let rank = shape.len();
    let extents = shape
        .iter()
        .enumerate()
        .map(|(axis, &extent)| {
            if input1.varies_along(rank, axis) || input2.varies_along(rank, axis) {
                extent
            } else {
                1
            }
        })
        .collect();
    tabulate(operator, DType::I32, shape, extents, |index| {
        let (a, b) = (input1.at(index), input2.at(index));
        Ok(Interval {
            least: apply_add_s(operator, DType::I32, a.least, b.least)?,
            most: apply_add_s(operator, DType::I32, a.most, b.most)?,
        })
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
