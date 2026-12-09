// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The first operators of docs/adr/0177 (D4) compute what TOSA 1.1.0's
//! operation functions define, and a condition of the specification that does
//! not hold is named, as making the graph invalid or the result unpredictable.
//!
//! Each expected value is worked by hand from the pseudocode: a product of
//! matrices, the rounding of a scale, a clip, a broadcast.

use sce_tensor_graph_reference::{
    add, argmax, clamp, constant, identity, matmul, rescale, reshape, Clause, DType, Invalid,
    Operator, Rescale, RoundingMode, Tensor,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// A zero point: one value of `dtype`.
fn zp(dtype: DType, value: i64) -> Tensor {
    t(dtype, &[1], &[value])
}

/// RESCALE's arguments, each held so a case changes one of them.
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
    /// One 32-bit multiplier and one shift, zero points 0, single rounding,
    /// both sides read signed.
    fn by32(in_t: DType, out_t: DType, multiplier: i64, shift: i64) -> Scaling {
        Scaling {
            multiplier: t(DType::I32, &[1], &[multiplier]),
            shift: t(DType::I8, &[1], &[shift]),
            input_zp: zp(in_t, 0),
            output_zp: zp(out_t, 0),
            scale32: true,
            rounding_mode: RoundingMode::SingleRound,
            per_channel: false,
            input_unsigned: false,
            output_unsigned: false,
        }
    }

    fn apply(&self, input: &Tensor, out_t: DType) -> Result<Tensor, Invalid> {
        rescale(
            input,
            out_t,
            &Rescale {
                multiplier: &self.multiplier,
                shift: &self.shift,
                input_zp: &self.input_zp,
                output_zp: &self.output_zp,
                scale32: self.scale32,
                rounding_mode: self.rounding_mode,
                per_channel: self.per_channel,
                input_unsigned: self.input_unsigned,
                output_unsigned: self.output_unsigned,
            },
        )
    }
}

/// The values of a computed tensor, which must be of `dtype` and `shape`.
fn values_of(computed: Result<Tensor, Invalid>, dtype: DType, shape: &[usize]) -> Vec<i64> {
    let tensor = computed.expect("the operator computes");
    assert_eq!(tensor.dtype(), dtype);
    assert_eq!(tensor.shape(), shape);
    tensor.values().to_vec()
}

/// The condition a refused operator names, which must be of `operator` and
/// `clause`.
fn refused(computed: Result<Tensor, Invalid>, operator: Operator, clause: Clause) -> &'static str {
    let invalid = computed.expect_err("the operator refuses");
    assert_eq!(invalid.operator, Some(operator));
    assert_eq!(invalid.clause, clause);
    assert_eq!(invalid.is_unpredictable(), clause == Clause::Require);
    invalid.condition
}

#[test]
fn a_product_of_matrices_takes_each_zero_point_first() {
    let a = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let b = t(DType::I8, &[3, 2], &[7, 8, 9, 10, 11, 12]);
    let product = matmul(&a, &b, &zp(DType::I8, 0), &zp(DType::I8, 0), &[2, 2]);
    assert_eq!(values_of(product, DType::I32, &[2, 2]), [58, 64, 139, 154]);
    // A less 1 and B less -1: [[0, 1, 2], [3, 4, 5]] by [[8, 9], [10, 11], [12, 13]].
    let product = matmul(&a, &b, &zp(DType::I8, 1), &zp(DType::I8, -1), &[2, 2]);
    assert_eq!(values_of(product, DType::I32, &[2, 2]), [34, 37, 124, 136]);
}

#[test]
fn a_product_of_matrices_broadcasts_its_batches() {
    // Two batches of a 1x2 matrix by one 2x1 matrix, its missing batch of extent 1.
    let a = t(DType::I8, &[2, 1, 2], &[1, 2, 3, 4]);
    let b = t(DType::I8, &[2, 1], &[5, 6]);
    let product = matmul(&a, &b, &zp(DType::I8, 0), &zp(DType::I8, 0), &[2, 1, 1]);
    assert_eq!(values_of(product, DType::I32, &[2, 1, 1]), [17, 39]);
}

#[test]
fn a_product_of_int16_matrices_is_accumulated_in_48_bits() {
    let a = t(DType::I16, &[1, 2], &[-32768, -32768]);
    let b = t(DType::I16, &[2, 1], &[-32768, -32768]);
    let product = matmul(&a, &b, &zp(DType::I16, 0), &zp(DType::I16, 0), &[1, 1]);
    assert_eq!(values_of(product, DType::I48, &[1, 1]), [1_i64 << 31]);
}

#[test]
fn an_accumulator_that_leaves_int32_is_unpredictable() {
    // Each term is (-128 - 127) * (127 + 128) = -65025: 33025 of them reach
    // -2147450625, one more passes the least int32_t.
    let product = |inner: usize| {
        let a = t(DType::I8, &[1, inner], &vec![-128; inner]);
        let b = t(DType::I8, &[inner, 1], &vec![127; inner]);
        matmul(&a, &b, &zp(DType::I8, 127), &zp(DType::I8, -128), &[1, 1])
    };
    assert_eq!(
        values_of(product(33025), DType::I32, &[1, 1]),
        [-2_147_450_625]
    );
    assert_eq!(
        refused(product(33026), Operator::Matmul, Clause::Require),
        "apply_add_s: a + b is a value of in_t"
    );
}

#[test]
fn a_product_of_matrices_refuses_what_its_conditions_refuse() {
    let a = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let i8_zp = zp(DType::I8, 0);
    let b = t(DType::I8, &[2, 2], &[1, 2, 3, 4]);
    assert_eq!(
        refused(
            matmul(&a, &b, &i8_zp, &i8_zp, &[2, 2]),
            Operator::Matmul,
            Clause::ErrorIf
        ),
        "C != B_shape[rank(B_shape) - 2]"
    );
    let b = t(DType::I8, &[3, 2], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(
        refused(
            matmul(&a, &b, &i8_zp, &i8_zp, &[2, 3]),
            Operator::Matmul,
            Clause::ErrorIf
        ),
        "output_shape != expected_output_shape"
    );
    let row = t(DType::I8, &[3], &[1, 2, 3]);
    assert_eq!(
        refused(
            matmul(&row, &b, &i8_zp, &i8_zp, &[2]),
            Operator::Matmul,
            Clause::ErrorIf
        ),
        "rank(A_shape) < 2"
    );
    let wide = t(DType::I16, &[3, 2], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(
        refused(
            matmul(&a, &wide, &i8_zp, &zp(DType::I16, 0), &[2, 2]),
            Operator::Matmul,
            Clause::Signature
        ),
        "A_t and B_t are both i8_t, or both i16_t"
    );
    let narrow = t(DType::I16, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(
        refused(
            matmul(
                &narrow,
                &wide,
                &zp(DType::I16, 1),
                &zp(DType::I16, 0),
                &[2, 2]
            ),
            Operator::Matmul,
            Clause::ErrorIf
        ),
        "!is_same<A_t,i8_t>() && A_zp != 0"
    );
    let two = t(DType::I8, &[2, 1, 1], &[1, 2]);
    let three = t(DType::I8, &[3, 1, 1], &[1, 2, 3]);
    assert_eq!(
        refused(
            matmul(&two, &three, &i8_zp, &i8_zp, &[3, 1, 1]),
            Operator::Matmul,
            Clause::ErrorIf
        ),
        "shape2[i] != 1 && shape2[i] != shape[i]"
    );
}

#[test]
fn a_rescale_by_one_keeps_each_value() {
    let input = t(DType::I8, &[3], &[-128, 0, 127]);
    let scaled = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30).apply(&input, DType::I8);
    assert_eq!(values_of(scaled, DType::I8, &[3]), [-128, 0, 127]);
    let input = t(DType::I16, &[2], &[-32768, 32767]);
    let mut by16 = Scaling::by32(DType::I16, DType::I16, 1 << 14, 14);
    by16.multiplier = t(DType::I16, &[1], &[1 << 14]);
    by16.scale32 = false;
    assert_eq!(
        values_of(by16.apply(&input, DType::I16), DType::I16, &[2]),
        [-32768, 32767]
    );
}

#[test]
fn a_rescale_rounds_a_half_up() {
    let input = t(DType::I8, &[4], &[-3, -1, 1, 3]);
    let halved = Scaling::by32(DType::I8, DType::I8, 1 << 30, 31).apply(&input, DType::I8);
    assert_eq!(values_of(halved, DType::I8, &[4]), [-1, 0, 1, 2]);
}

#[test]
fn a_double_rounding_rounds_at_bit_31_and_again_at_the_shift() {
    // A quarter: 0.25 rounds to 0 once, and to 0.5 then 1 twice.
    let input = t(DType::I8, &[4], &[-2, -1, 1, 2]);
    let mut quarter = Scaling::by32(DType::I8, DType::I8, 1 << 30, 32);
    assert_eq!(
        values_of(quarter.apply(&input, DType::I8), DType::I8, &[4]),
        [0, 0, 0, 1]
    );
    quarter.rounding_mode = RoundingMode::DoubleRound;
    assert_eq!(
        values_of(quarter.apply(&input, DType::I8), DType::I8, &[4]),
        [-1, 0, 1, 1]
    );
}

#[test]
fn a_rescale_adds_the_output_zero_point_and_clips_to_the_output_type() {
    let input = t(DType::I32, &[3], &[1000, -1000, 10]);
    let mut scaling = Scaling::by32(DType::I32, DType::I8, 1 << 30, 30);
    scaling.output_zp = zp(DType::I8, -128);
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[3]),
        [127, -128, -118]
    );
}

#[test]
fn a_rescale_per_channel_takes_the_multiplier_of_the_innermost_index() {
    let input = t(DType::I8, &[2, 2], &[10, 10, 20, 20]);
    let mut scaling = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30);
    scaling.multiplier = t(DType::I32, &[2], &[1 << 30, 1 << 29]);
    scaling.shift = t(DType::I8, &[2], &[30, 30]);
    scaling.per_channel = true;
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[2, 2]),
        [10, 5, 20, 10]
    );
}

#[test]
fn a_rescale_reads_an_unsigned_side_by_its_bits() {
    // The bits of -1 read unsigned are 255; less an unsigned zero point of 128.
    let input = t(DType::I8, &[1], &[-1]);
    let mut scaling = Scaling::by32(DType::I8, DType::I16, 1 << 30, 30);
    scaling.input_unsigned = true;
    assert_eq!(
        values_of(scaling.apply(&input, DType::I16), DType::I16, &[1]),
        [255]
    );
    let mut scaling = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30);
    scaling.input_unsigned = true;
    scaling.input_zp = zp(DType::I8, -128);
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[1]),
        [127]
    );
    // 300 clipped to the most unsigned 8-bit value, 255, whose bits read signed are -1.
    let input = t(DType::I16, &[2], &[300, 100]);
    let mut scaling = Scaling::by32(DType::I16, DType::I8, 1 << 30, 30);
    scaling.output_unsigned = true;
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[2]),
        [-1, 100]
    );
}

#[test]
fn a_negative_result_read_unsigned_clips_to_the_most_unsigned_value() {
    // apply_clip_u<i32_t> compares the zero-extended bits of the 32-bit result,
    // so -5, and -200 plus the zero point 128, read as at least 1 << 31 and clip
    // to 255, whose bits read signed are -1. The specification's text is the
    // norm here (docs/adr/0177, step 3); the run of the TOSA reference model
    // (D9.2) holds it against that model.
    let input = t(DType::I16, &[2], &[-5, -200]);
    let mut scaling = Scaling::by32(DType::I16, DType::I8, 1 << 30, 30);
    scaling.output_unsigned = true;
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[2]),
        [-1, -1]
    );
    scaling.output_zp = zp(DType::I8, -128);
    let input = t(DType::I16, &[2], &[-200, 10]);
    // -200 + 128 = -72 clips to 255; 10 + 128 = 138, whose bits read signed are -118.
    assert_eq!(
        values_of(scaling.apply(&input, DType::I8), DType::I8, &[2]),
        [-1, -118]
    );
}

#[test]
fn a_rescale_refuses_what_its_conditions_refuse() {
    let input = t(DType::I8, &[1], &[2]);
    let error_if = |scaling: &Scaling, out_t: DType| {
        refused(
            scaling.apply(&input, out_t),
            Operator::Rescale,
            Clause::ErrorIf,
        )
    };
    let mut scaling = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30);
    scaling.multiplier = t(DType::I16, &[1], &[1 << 14]);
    scaling.scale32 = false;
    scaling.rounding_mode = RoundingMode::DoubleRound;
    assert_eq!(
        error_if(&scaling, DType::I8),
        "!scale32 && (rounding_mode == DOUBLE_ROUND)"
    );
    let mut scaling = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30);
    scaling.input_unsigned = true;
    scaling.output_unsigned = true;
    assert_eq!(
        error_if(&scaling, DType::I8),
        "input_unsigned && output_unsigned"
    );
    let mut scaling = Scaling::by32(DType::I8, DType::I32, 1 << 30, 30);
    scaling.output_zp = zp(DType::I32, 1);
    assert_eq!(
        error_if(&scaling, DType::I32),
        "!is_same<out_t,i8_t>() && (!is_same<out_t,i16_t>() || output_unsigned == false) && output_zp != 0"
    );
    let wide = t(DType::I16, &[1], &[2]);
    let mut scaling = Scaling::by32(DType::I16, DType::I8, 1 << 30, 30);
    scaling.input_unsigned = true;
    scaling.input_zp = zp(DType::I16, 1);
    assert_eq!(
        refused(
            scaling.apply(&wide, DType::I8),
            Operator::Rescale,
            Clause::ErrorIf
        ),
        "is_same<in_t,i16_t>() && input_unsigned == true && input_zp != 0 && input_zp != 32768"
    );
    // An unsigned 16-bit zero point of 32768, whose bits read signed are -32768.
    scaling.input_zp = zp(DType::I16, -32768);
    assert_eq!(
        values_of(scaling.apply(&wide, DType::I8), DType::I8, &[1]),
        [-128]
    );
    let long = t(DType::I48, &[1], &[2]);
    let scaling = Scaling::by32(DType::I48, DType::I8, 1 << 30, 30);
    assert_eq!(
        refused(
            scaling.apply(&long, DType::I8),
            Operator::Rescale,
            Clause::ErrorIf
        ),
        "scale32 && is_same<in_t,i48_t>()"
    );
    let mut scaling = Scaling::by32(DType::I8, DType::I8, 1 << 30, 30);
    scaling.multiplier = t(DType::I16, &[1], &[1 << 14]);
    assert_eq!(
        refused(
            scaling.apply(&input, DType::I8),
            Operator::Rescale,
            Clause::Signature
        ),
        "multiplier is [NC] values of mul_t"
    );
}

#[test]
fn a_scale_outside_what_its_helper_requires_is_unpredictable() {
    let input = t(DType::I8, &[1], &[2]);
    let require = |multiplier: i64, shift: i64| {
        let scaling = Scaling::by32(DType::I8, DType::I8, multiplier, shift);
        refused(
            scaling.apply(&input, DType::I8),
            Operator::Rescale,
            Clause::Require,
        )
    };
    assert_eq!(
        require(1 << 30, 1),
        "apply_scale_32: 2 <= shift && shift <= 62"
    );
    assert_eq!(
        require(1 << 30, 63),
        "apply_scale_32: 2 <= shift && shift <= 62"
    );
    assert_eq!(require(-1, 30), "apply_scale_32: multiplier >= 0");
    // A shift of 2 takes values in [-2, 2): 2 is not one.
    assert_eq!(
        require(1, 2),
        "apply_scale_32: value >= (-1 << (shift - 1)) && value < (1 << (shift - 1))"
    );
    let below = t(DType::I8, &[1], &[1]);
    let scaling = Scaling::by32(DType::I8, DType::I8, 1, 2);
    assert_eq!(
        values_of(scaling.apply(&below, DType::I8), DType::I8, &[1]),
        [0]
    );
    // 2^46 by 32767 shifted by 2 leaves 32 bits.
    let long = t(DType::I48, &[1], &[1 << 46]);
    let mut scaling = Scaling::by32(DType::I48, DType::I32, 32767, 2);
    scaling.multiplier = t(DType::I16, &[1], &[32767]);
    scaling.scale32 = false;
    assert_eq!(
        refused(
            scaling.apply(&long, DType::I32),
            Operator::Rescale,
            Clause::Require
        ),
        "apply_scale_16: result >= minimum<int32_t> && result <= maximum<int32_t>"
    );
}

#[test]
fn a_sum_broadcasts_each_operand_and_refuses_one_that_leaves_int32() {
    let column = t(DType::I32, &[2, 1], &[1, 2]);
    let row = t(DType::I32, &[1, 3], &[10, 20, 30]);
    assert_eq!(
        values_of(add(&column, &row, &[2, 3]), DType::I32, &[2, 3]),
        [11, 21, 31, 12, 22, 32]
    );
    assert_eq!(
        refused(add(&column, &row, &[3, 2]), Operator::Add, Clause::ErrorIf),
        "shape != broadcast_shape(shape1, shape2)"
    );
    let three = t(DType::I32, &[3], &[1, 2, 3]);
    let two = t(DType::I32, &[2], &[1, 2]);
    assert_eq!(
        refused(add(&three, &two, &[3]), Operator::Add, Clause::ErrorIf),
        "shape2[i] != 1 && shape2[i] != shape[i]"
    );
    assert_eq!(
        refused(add(&three, &column, &[3]), Operator::Add, Clause::ErrorIf),
        "rank(shape1) != rank(shape2)"
    );
    let most = t(DType::I32, &[1], &[i64::from(i32::MAX)]);
    let one = t(DType::I32, &[1], &[1]);
    assert_eq!(
        refused(add(&most, &one, &[1]), Operator::Add, Clause::Require),
        "apply_add_s: a + b is a value of in_t"
    );
    let narrow = t(DType::I8, &[1], &[1]);
    assert_eq!(
        refused(
            add(&narrow, &narrow, &[1]),
            Operator::Add,
            Clause::Signature
        ),
        "in_out_t is i32_t"
    );
}

#[test]
fn a_clamp_clips_each_value_to_its_bounds() {
    let input = t(DType::I8, &[3], &[-100, 0, 100]);
    assert_eq!(
        values_of(clamp(&input, -10, 10), DType::I8, &[3]),
        [-10, 0, 10]
    );
    assert_eq!(
        refused(clamp(&input, 10, -10), Operator::Clamp, Clause::ErrorIf),
        "max_val < min_val"
    );
    assert_eq!(
        refused(clamp(&input, -129, 10), Operator::Clamp, Clause::Signature),
        "min_val and max_val are values of in_out_t"
    );
}

#[test]
fn an_argmax_gives_the_first_index_of_the_greatest_value() {
    let input = t(DType::I8, &[2, 3], &[1, 5, 5, 7, -2, 7]);
    assert_eq!(values_of(argmax(&input, 1, &[2]), DType::I32, &[2]), [1, 0]);
    assert_eq!(
        values_of(argmax(&input, 0, &[3]), DType::I32, &[3]),
        [1, 0, 1]
    );
    let least = t(DType::I8, &[2], &[-128, -128]);
    assert_eq!(values_of(argmax(&least, 0, &[]), DType::I32, &[]), [0]);
    for axis in [-1, 2] {
        assert_eq!(
            refused(
                argmax(&input, axis, &[2]),
                Operator::Argmax,
                Clause::ErrorIf
            ),
            "axis < 0 || axis >= rank(shape1)"
        );
    }
    assert_eq!(
        refused(argmax(&input, 1, &[3]), Operator::Argmax, Clause::ErrorIf),
        "flatten(left_shape, right_shape) != shape"
    );
}

#[test]
fn a_reshape_reads_the_same_elements_in_another_shape() {
    let input = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(
        values_of(reshape(&input, &[3, 2]), DType::I8, &[3, 2]),
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        refused(reshape(&input, &[4, 2]), Operator::Reshape, Clause::ErrorIf),
        "tensor_size(shape1) != tensor_size(shape)"
    );
    assert_eq!(
        refused(
            reshape(&input, &[1; 33]),
            Operator::Reshape,
            Clause::LevelCheck
        ),
        "rank(shape) <= MAX_RANK"
    );
    let long = t(DType::I48, &[1], &[1]);
    assert_eq!(
        refused(
            reshape(&long, &[1, 1]),
            Operator::Reshape,
            Clause::Signature
        ),
        "in_out_t is bool_t, i8_t, i16_t or i32_t"
    );
}

#[test]
fn a_constant_and_an_identity_are_their_tensor() {
    let weights = t(DType::I4, &[2], &[-7, 7]);
    assert_eq!(constant(&weights), weights);
    assert_eq!(identity(&weights), weights);
}

#[test]
fn a_tensor_holds_values_of_its_type_and_shape() {
    let refused = |dtype: DType, shape: &[usize], values: &[i64]| {
        let invalid = Tensor::new(dtype, shape, values.to_vec()).expect_err("refused");
        assert_eq!(invalid.operator, None);
        assert_eq!(invalid.clause, Clause::Signature);
    };
    refused(DType::I8, &[2], &[1]);
    refused(DType::I8, &[1], &[128]);
    refused(DType::I4, &[1], &[-8]);
    refused(DType::Bool, &[1], &[2]);
    assert!(Tensor::new(DType::Bool, &[2], vec![0, 1]).is_ok());
}

#[test]
fn a_refusal_is_written_with_its_operator_and_clause() {
    let a = t(DType::I8, &[2, 3], &[1, 2, 3, 4, 5, 6]);
    let i8_zp = zp(DType::I8, 0);
    let invalid = matmul(&a, &a, &i8_zp, &i8_zp, &[2, 3]).expect_err("refused");
    assert_eq!(
        invalid.to_string(),
        "MATMUL: ERROR_IF: C != B_shape[rank(B_shape) - 2]"
    );
}
