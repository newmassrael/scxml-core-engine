// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The bounds of docs/adr/0177 (D2, D7) hold every element a value takes on
//! every input of the domain: where they show a `REQUIRE` to hold, the
//! operator computes on every input, and each element it computes is in the
//! interval the bounds give it. Where they do not, the condition they name is
//! the operator's own.
//!
//! The exact intervals are worked by hand from the pseudocode; the rest is
//! checked over inputs drawn from the domain, its extremes among them.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    add, argmax, clamp, matmul, rescale, reshape, Clause, DType, Invalid, Operator, Rescale,
    RoundingMode, Tensor, TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: Vec<i64>) -> Tensor {
    Tensor::new(dtype, shape, values).expect("a tensor of the type")
}

/// The bounds of a graph input of `dtype` and `shape` whose domain is every
/// value of its type.
fn domain(dtype: DType, shape: &[usize]) -> Bounds {
    Bounds::of_type(TensorType { dtype, shape })
}

/// The index of the element at `offset` in row-major order of `shape`.
fn index_of(shape: &[usize], offset: usize) -> Vec<usize> {
    let mut index = vec![0; shape.len()];
    let mut rest = offset;
    for (at, &extent) in index.iter_mut().zip(shape).rev() {
        *at = rest % extent;
        rest /= extent;
    }
    index
}

/// Every element of `tensor` is in the interval `bounds` give it.
fn assert_within(bounds: &Bounds, tensor: &Tensor, what: &str) {
    assert_eq!(bounds.dtype(), tensor.dtype(), "{what}");
    assert_eq!(bounds.shape(), tensor.shape(), "{what}");
    for (offset, &value) in tensor.values().iter().enumerate() {
        let index = index_of(tensor.shape(), offset);
        let interval = bounds.at(&index);
        assert!(
            interval.contains(value),
            "{what}: the element at {index:?} is {value}, outside {interval:?}"
        );
    }
}

/// A linear congruential generator (Knuth's MMIX constants), so every run
/// draws the same inputs.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// A number below `n`.
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).expect("a count fits u64"))
            .expect("below a usize")
    }

    /// A number of `[least, most]`.
    fn within(&mut self, least: i64, most: i64) -> i64 {
        let span = u64::try_from(i128::from(most) - i128::from(least) + 1).unwrap_or(u64::MAX);
        let offset = i128::from(self.next() % span);
        i64::try_from(i128::from(least) + offset).expect("within the two")
    }

    /// A value of `dtype`: its least or its most a quarter of the time each.
    fn value(&mut self, dtype: DType) -> i64 {
        match self.below(4) {
            0 => dtype.minimum_s(),
            1 => dtype.maximum_s(),
            _ => self.within(dtype.minimum_s(), dtype.maximum_s()),
        }
    }

    /// A tensor of `dtype` and `shape` drawn from every value of its type.
    fn tensor(&mut self, dtype: DType, shape: &[usize]) -> Tensor {
        let size: usize = shape.iter().product();
        t(dtype, shape, (0..size).map(|_| self.value(dtype)).collect())
    }
}

/// RESCALE's arguments as owned tensors.
struct Scaling {
    multiplier: Tensor,
    shift: Tensor,
    input_zp: Tensor,
    output_zp: Tensor,
    scale32: bool,
    rounding_mode: RoundingMode,
    per_channel: bool,
    input_unsigned: bool,
    output_unsigned: bool,
}

impl Scaling {
    /// Each element scaled by 1: a 32-bit multiplier of `1 << 30` and a shift
    /// of 30, both zero points 0.
    fn unit(in_t: DType, out_t: DType) -> Scaling {
        Scaling {
            multiplier: t(DType::I32, &[1], vec![1 << 30]),
            shift: t(DType::I8, &[1], vec![30]),
            input_zp: t(in_t, &[1], vec![0]),
            output_zp: t(out_t, &[1], vec![0]),
            scale32: true,
            rounding_mode: RoundingMode::SingleRound,
            per_channel: false,
            input_unsigned: false,
            output_unsigned: false,
        }
    }

    fn arguments(&self) -> Rescale<'_> {
        Rescale {
            multiplier: &self.multiplier,
            shift: &self.shift,
            input_zp: &self.input_zp,
            output_zp: &self.output_zp,
            scale32: self.scale32,
            rounding_mode: self.rounding_mode,
            per_channel: self.per_channel,
            input_unsigned: self.input_unsigned,
            output_unsigned: self.output_unsigned,
        }
    }
}

fn require(operator: Operator, condition: &'static str) -> Invalid {
    Invalid {
        operator: Some(operator),
        clause: Clause::Require,
        condition,
    }
}

// ── Worked by hand ─────────────────────────────────────────────────────────

#[test]
fn a_sum_that_may_leave_i32_t_is_not_shown_to_hold() {
    let bias = Bounds::of_tensor(&t(DType::I32, &[1, 2], vec![0, 1]));
    assert_eq!(
        bounds::add(&domain(DType::I32, &[1, 2]), &bias, &[1, 2]),
        Err(require(
            Operator::Add,
            "apply_add_s: a + b is a value of in_t"
        ))
    );
    let x = t(DType::I32, &[1, 2], vec![0, i64::from(i32::MAX)]);
    assert_eq!(
        add(&x, &t(DType::I32, &[1, 2], vec![0, 1]), &[1, 2]),
        Err(require(
            Operator::Add,
            "apply_add_s: a + b is a value of in_t"
        )),
        "the condition the bounds name is the one the operator fails"
    );
}

#[test]
fn a_domain_its_requires_narrows_bounds_a_sum_the_whole_type_would_not() {
    // x of [-1000, 1000] in every element, as `<sce:requires least="-1000"
    // most="1000"/>` writes it: x + [0, 1] is a value of i32_t on every
    // input, element by element [-1000, 1000] and [-999, 1001].
    let ty = TensorType {
        dtype: DType::I32,
        shape: &[1, 2],
    };
    let x = Bounds::within(
        ty,
        vec![Interval {
            least: -1000,
            most: 1000,
        }],
    )
    .expect("one interval of i32_t");
    assert_eq!(
        x.at(&[0, 1]),
        Interval {
            least: -1000,
            most: 1000
        }
    );
    let bias = Bounds::of_tensor(&t(DType::I32, &[1, 2], vec![0, 1]));
    let sum = bounds::add(&x, &bias, &[1, 2]).expect("every sum is a value of i32_t");
    assert_eq!(
        sum.at(&[0, 0]),
        Interval {
            least: -1000,
            most: 1000
        }
    );
    assert_eq!(
        sum.at(&[0, 1]),
        Interval {
            least: -999,
            most: 1001
        }
    );
    assert!(
        bounds::add(&Bounds::of_type(ty), &bias, &[1, 2]).is_err(),
        "over every value of i32_t the same sum is not shown to hold"
    );
}

#[test]
fn a_domain_is_one_interval_or_one_per_element_each_of_its_type() {
    let ty = TensorType {
        dtype: DType::I8,
        shape: &[2, 2],
    };
    let each = [
        Interval { least: -1, most: 1 },
        Interval { least: 0, most: 0 },
        Interval {
            least: -128,
            most: 127,
        },
        Interval { least: 5, most: 9 },
    ];
    let domain = Bounds::within(ty, each.to_vec()).expect("one interval per element");
    for (offset, interval) in each.iter().enumerate() {
        assert_eq!(domain.of_element(offset), *interval, "element {offset}");
    }
    assert_eq!(domain.at(&[1, 0]), each[2]);
    let one = Bounds::within(ty, vec![each[3]]).expect("one interval");
    assert!((0..4).all(|offset| one.of_element(offset) == each[3]));
    assert_eq!(
        Bounds::within(ty, each[..3].to_vec()),
        None,
        "three intervals for four elements"
    );
    assert_eq!(
        Bounds::within(ty, vec![Interval { least: 1, most: 0 }]),
        None,
        "an empty interval"
    );
    assert_eq!(
        Bounds::within(
            ty,
            vec![Interval {
                least: 0,
                most: 128
            }]
        ),
        None,
        "an interval past the most value of i8_t"
    );
    assert_eq!(
        Bounds::within(
            TensorType {
                dtype: DType::I4,
                shape: &[1],
            },
            vec![Interval { least: -8, most: 0 }],
        ),
        None,
        "-8 is no value of i4_t"
    );
}

#[test]
fn a_sum_of_widened_bytes_is_bounded_element_by_element() {
    let scaling = Scaling::unit(DType::I8, DType::I32);
    let wide = bounds::rescale(
        &domain(DType::I8, &[1, 2]),
        DType::I32,
        &scaling.arguments(),
    )
    .expect("a byte scaled by 1 is a value of i32_t");
    assert_eq!(wide.at(&[0, 1]), Interval::of_type(DType::I8));
    let bias = Bounds::of_tensor(&t(DType::I32, &[1, 2], vec![1, 2]));
    let sum = bounds::add(&wide, &bias, &[1, 2]).expect("every sum is a value of i32_t");
    assert_eq!(
        sum.at(&[0, 0]),
        Interval {
            least: -127,
            most: 128
        }
    );
    assert_eq!(
        sum.at(&[0, 1]),
        Interval {
            least: -126,
            most: 129
        }
    );
}

#[test]
fn a_matrix_product_by_constant_weights_is_bounded_column_by_column() {
    let weights = t(
        DType::I8,
        &[1, 4, 3],
        vec![12, -3, 7, -5, 20, 1, 8, 2, -14, 0, -9, 11],
    );
    let zero = t(DType::I8, &[1], vec![0]);
    let scores = bounds::matmul(
        &domain(DType::I8, &[1, 1, 4]),
        &Bounds::of_tensor(&weights),
        &zero,
        &zero,
        &[1, 1, 3],
    )
    .expect("four products of bytes are a value of i32_t");
    assert_eq!(scores.dtype(), DType::I32);
    // Each term is the weight times -128 or 127, whichever is further from
    // zero in its direction.
    assert_eq!(
        scores.at(&[0, 0, 0]),
        Interval {
            least: -3195,
            most: 3180
        }
    );
    assert_eq!(
        scores.at(&[0, 0, 1]),
        Interval {
            least: -4340,
            most: 4330
        }
    );
    assert_eq!(
        scores.at(&[0, 0, 2]),
        Interval {
            least: -4210,
            most: 4205
        }
    );
}

#[test]
fn an_accumulator_that_may_leave_i32_t_is_not_shown_to_hold() {
    // Each term is at most 255 * 255 = 65025, and 33026 of them pass
    // maximum<int32_t>().
    let inner = 33_100;
    let zp = t(DType::I8, &[1], vec![-128]);
    let weights = t(DType::I8, &[1, inner, 1], vec![127; inner]);
    let refusal = require(Operator::Matmul, "apply_add_s: a + b is a value of in_t");
    assert_eq!(
        bounds::matmul(
            &domain(DType::I8, &[1, 1, inner]),
            &Bounds::of_tensor(&weights),
            &zp,
            &zp,
            &[1, 1, 1],
        ),
        Err(refusal)
    );
    let most = t(DType::I8, &[1, 1, inner], vec![127; inner]);
    assert_eq!(
        matmul(&most, &weights, &zp, &zp, &[1, 1, 1]),
        Err(refusal),
        "an input of the domain fails the condition the bounds name"
    );
}

#[test]
fn a_scale_whose_value_may_leave_its_range_is_not_shown_to_hold() {
    let scaling = Scaling::unit(DType::I32, DType::I8);
    let refusal = require(
        Operator::Rescale,
        "apply_scale_32: value >= (-1 << (shift - 1)) && value < (1 << (shift - 1))",
    );
    assert_eq!(
        bounds::rescale(&domain(DType::I32, &[2]), DType::I8, &scaling.arguments()),
        Err(refusal)
    );
    assert_eq!(
        rescale(
            &t(DType::I32, &[2], vec![0, 1 << 29]),
            DType::I8,
            &scaling.arguments()
        ),
        Err(refusal)
    );
}

#[test]
fn an_index_along_an_axis_is_bounded_by_its_length() {
    let index = bounds::argmax(&domain(DType::I8, &[2, 5]), 1, &[2])
        .expect("an index of five is a value of i32_t");
    assert_eq!(index.dtype(), DType::I32);
    assert_eq!(index.at(&[1]), Interval { least: 0, most: 4 });
}

// ── Over inputs drawn from the domain ──────────────────────────────────────

#[test]
fn every_element_a_rescale_computes_is_within_its_bounds() {
    let mut draw = Draw(0x0177_0005);
    let types = [DType::I8, DType::I16, DType::I32];
    let shape = [2, 3];
    for case in 0..600 {
        let in_t = types[draw.below(3)];
        let out_t = types[draw.below(3)];
        let scale32 = draw.below(2) == 0;
        let per_channel = draw.below(2) == 0;
        let channels = if per_channel { shape[1] } else { 1 };
        let mul_t = if scale32 { DType::I32 } else { DType::I16 };
        let multiplier = (0..channels)
            .map(|_| {
                if draw.below(16) == 0 {
                    -1
                } else {
                    draw.within(0, mul_t.maximum_s())
                }
            })
            .collect();
        let shift = (0..channels).map(|_| draw.within(1, 63)).collect();
        let input_unsigned = in_t != DType::I32 && draw.below(3) == 0;
        let output_unsigned = !input_unsigned && out_t != DType::I32 && draw.below(3) == 0;
        // A zero point of i8_t is any of its values, one of an unsigned i16_t 0
        // or 32768, and every other 0, as RESCALE's ERROR_IFs admit them.
        let zero_point = |draw: &mut Draw, dtype: DType, unsigned: bool| {
            let half = draw.below(2) == 0;
            match dtype {
                DType::I8 => draw.value(DType::I8),
                DType::I16 if unsigned && half => -32768,
                _ => 0,
            }
        };
        let scaling = Scaling {
            multiplier: t(mul_t, &[channels], multiplier),
            shift: t(DType::I8, &[channels], shift),
            input_zp: t(
                in_t,
                &[1],
                vec![zero_point(&mut draw, in_t, input_unsigned)],
            ),
            output_zp: t(
                out_t,
                &[1],
                vec![zero_point(&mut draw, out_t, output_unsigned)],
            ),
            scale32,
            rounding_mode: if scale32 && draw.below(2) == 0 {
                RoundingMode::DoubleRound
            } else {
                RoundingMode::SingleRound
            },
            per_channel,
            input_unsigned,
            output_unsigned,
        };
        let arguments = scaling.arguments();
        match bounds::rescale(&domain(in_t, &shape), out_t, &arguments) {
            Ok(found) => {
                for _ in 0..16 {
                    let input = draw.tensor(in_t, &shape);
                    let output = rescale(&input, out_t, &arguments).unwrap_or_else(|refusal| {
                        panic!("case {case}: the bounds hold and the operator refuses: {refusal}")
                    });
                    assert_within(&found, &output, &format!("case {case}"));
                }
            }
            // Not shown to hold: nothing is claimed of the inputs.
            Err(refusal) if refusal.is_unpredictable() => {}
            Err(refusal) => assert_eq!(
                rescale(&draw.tensor(in_t, &shape), out_t, &arguments),
                Err(refusal),
                "case {case}: the bounds refuse the arguments as the operator does"
            ),
        }
    }
}

#[test]
fn every_element_a_matrix_product_computes_is_within_its_bounds() {
    let mut draw = Draw(0x0177_0009);
    for case in 0..200 {
        let a_t = if draw.below(2) == 0 {
            DType::I8
        } else {
            DType::I16
        };
        let (height, inner, width) = (1 + draw.below(3), 1 + draw.below(4), 1 + draw.below(3));
        let a_shape = [1, height, inner];
        let b_shape = [1, inner, width];
        let zero_point = |draw: &mut Draw| {
            t(
                a_t,
                &[1],
                vec![if a_t == DType::I8 {
                    draw.value(DType::I8)
                } else {
                    0
                }],
            )
        };
        let (a_zp, b_zp) = (zero_point(&mut draw), zero_point(&mut draw));
        let output_shape = [1, height, width];
        let weights = draw.tensor(a_t, &b_shape);
        let b_is_constant = draw.below(2) == 0;
        let b_bounds = if b_is_constant {
            Bounds::of_tensor(&weights)
        } else {
            domain(a_t, &b_shape)
        };
        let found = bounds::matmul(
            &domain(a_t, &a_shape),
            &b_bounds,
            &a_zp,
            &b_zp,
            &output_shape,
        )
        .unwrap_or_else(|refusal| panic!("case {case}: a few products fit: {refusal}"));
        let flat = [height * width];
        // RESHAPE takes the i32_t product of i8_t inputs and refuses the i48_t
        // one of i16_t inputs, which no in_out_t of it is: the bounds refuse
        // it as the operator does.
        let flat_found = bounds::reshape(&found, &flat);
        assert_eq!(
            flat_found.is_ok(),
            a_t == DType::I8,
            "case {case}: RESHAPE takes an i32_t product alone: {flat_found:?}"
        );
        for _ in 0..16 {
            let a = draw.tensor(a_t, &a_shape);
            let b = if b_is_constant {
                weights.clone()
            } else {
                draw.tensor(a_t, &b_shape)
            };
            let output = matmul(&a, &b, &a_zp, &b_zp, &output_shape)
                .unwrap_or_else(|refusal| panic!("case {case}: {refusal}"));
            assert_within(&found, &output, &format!("case {case}"));
            let flat_output = reshape(&output, &flat);
            match &flat_found {
                Ok(flat_found) => {
                    let flat_output = flat_output.expect("as many elements");
                    assert_within(flat_found, &flat_output, &format!("case {case}, reshaped"));
                }
                Err(refusal) => assert_eq!(
                    flat_output.err(),
                    Some(*refusal),
                    "case {case}: the bounds refuse the reshape as the operator does"
                ),
            }
        }
    }
}

#[test]
fn every_element_a_sum_a_clamp_and_an_argmax_compute_is_within_its_bounds() {
    let mut draw = Draw(0x0177_0001);
    let scaling = Scaling::unit(DType::I16, DType::I32);
    let shape = [2, 3];
    for case in 0..200 {
        let wide = bounds::rescale(
            &domain(DType::I16, &shape),
            DType::I32,
            &scaling.arguments(),
        )
        .expect("a 16-bit value scaled by 1 is a value of i32_t");
        let bias = t(
            DType::I32,
            &[1, 3],
            (0..3).map(|_| draw.within(-(1 << 30), 1 << 30)).collect(),
        );
        let sum = bounds::add(&wide, &Bounds::of_tensor(&bias), &shape)
            .expect("a 16-bit value and a bias below 1 << 30 sum in i32_t");
        let low = draw.within(-128, 127);
        let high = draw.within(low, 127);
        let clamped =
            bounds::clamp(&domain(DType::I8, &shape), low, high).expect("an ordered pair of bytes");
        let axis = i32::try_from(draw.below(2)).expect("an axis");
        let index_shape = [shape[1 - usize::try_from(axis).expect("an axis")]];
        let index = bounds::argmax(&domain(DType::I8, &shape), axis, &index_shape)
            .expect("an index of three");
        for _ in 0..16 {
            let x = draw.tensor(DType::I16, &shape);
            let widened = rescale(&x, DType::I32, &scaling.arguments()).expect("scaled by 1");
            let total = add(&widened, &bias, &shape).expect("within i32_t");
            assert_within(&sum, &total, &format!("case {case}, ADD"));
            let bytes = draw.tensor(DType::I8, &shape);
            let clipped = clamp(&bytes, low, high).expect("an ordered pair");
            assert_within(&clamped, &clipped, &format!("case {case}, CLAMP"));
            let found = argmax(&bytes, axis, &index_shape).expect("an index of three");
            assert_within(&index, &found, &format!("case {case}, ARGMAX"));
        }
    }
}
