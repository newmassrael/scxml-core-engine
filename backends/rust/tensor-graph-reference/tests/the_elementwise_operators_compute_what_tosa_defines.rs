// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The elementwise operators of TOSA 1.1.0 compute what their operation
//! functions define, a condition of the specification that does not hold is
//! named, and their bounds hold every element they compute.
//!
//! Each expected value is worked by hand from the pseudocode: a quotient
//! rounded toward zero, a shift rounded, a product shifted with rounding, the
//! low bits a shift keeps.

use sce_tensor_graph_reference::admission::{self, Admission, Role};
use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_elementwise, elementwise, Clause, DType, Elementwise, Invalid, Operator, Tensor,
    TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// One value of `dtype`, a compile time constant.
fn one(dtype: DType, value: i64) -> Tensor {
    t(dtype, &[1], &[value])
}

/// The elements `operation` computes of `inputs` into `shape`, of
/// `dtype`.
fn computed(
    operation: Elementwise<'_>,
    inputs: &[&Tensor],
    dtype: DType,
    shape: &[usize],
) -> Vec<i64> {
    let tensor = elementwise(&operation, inputs, shape).expect("the operator computes");
    assert_eq!(tensor.dtype(), dtype);
    assert_eq!(tensor.shape(), shape);
    tensor.values().to_vec()
}

/// The condition a refused operator names, of `operator` and `clause`.
fn refused(computed: Result<Tensor, Invalid>, operator: Operator, clause: Clause) -> &'static str {
    let invalid = computed.expect_err("the operator refuses");
    assert_eq!(invalid.operator, Some(operator));
    assert_eq!(invalid.clause, clause);
    invalid.condition
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// Every element of `tensor` is in the interval `bounds` give it.
fn assert_within(bounds: &Bounds, tensor: &Tensor, what: &str) {
    assert_eq!(bounds.dtype(), tensor.dtype(), "{what}");
    for (offset, &value) in tensor.values().iter().enumerate() {
        let interval = bounds.of_element(offset);
        assert!(
            interval.contains(value),
            "{what}: element {offset} is {value}, outside {interval:?}"
        );
    }
}

#[test]
fn a_difference_a_maximum_and_a_minimum_are_of_i32_t() {
    let a = t(DType::I32, &[1, 3], &[5, -7, 100]);
    let b = t(DType::I32, &[1, 3], &[8, -7, -100]);
    assert_eq!(
        computed(Elementwise::Sub, &[&a, &b], DType::I32, &[1, 3]),
        [-3, 0, 200]
    );
    assert_eq!(
        computed(Elementwise::Maximum, &[&a, &b], DType::I32, &[1, 3]),
        [8, -7, 100]
    );
    assert_eq!(
        computed(Elementwise::Minimum, &[&a, &b], DType::I32, &[1, 3]),
        [5, -7, -100]
    );
    let least = one(DType::I32, i64::from(i32::MIN));
    assert_eq!(
        refused(
            elementwise(&Elementwise::Sub, &[&least, &one(DType::I32, 1)], &[1]),
            Operator::Sub,
            Clause::Require
        ),
        "apply_sub_s: a - b is a value of in_t"
    );
    let narrow = one(DType::I8, 1);
    assert_eq!(
        refused(
            elementwise(&Elementwise::Maximum, &[&narrow, &narrow], &[1]),
            Operator::Maximum,
            Clause::Signature
        ),
        "in_out_t is i32_t"
    );
}

#[test]
fn a_quotient_rounds_toward_zero_and_refuses_a_zero_divisor() {
    let a = t(DType::I32, &[4], &[7, -7, 7, -7]);
    let b = t(DType::I32, &[4], &[2, 2, -2, -2]);
    assert_eq!(
        computed(Elementwise::Intdiv, &[&a, &b], DType::I32, &[4]),
        [3, -3, -3, 3]
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::Intdiv,
                &[&one(DType::I32, 1), &one(DType::I32, 0)],
                &[1]
            ),
            Operator::Intdiv,
            Clause::Require
        ),
        "value2 != 0"
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::Intdiv,
                &[&one(DType::I32, i64::from(i32::MIN)), &one(DType::I32, -1)],
                &[1]
            ),
            Operator::Intdiv,
            Clause::Require
        ),
        "apply_intdiv_s: a / b is a value of in_t"
    );
}

#[test]
fn a_bitwise_operator_reads_the_twos_complement_bits() {
    let a = t(DType::I8, &[3], &[-1, 0x55, -128]);
    let b = t(DType::I8, &[3], &[0x0f, 0x0f, 1]);
    assert_eq!(
        computed(Elementwise::BitwiseAnd, &[&a, &b], DType::I8, &[3]),
        [15, 5, 0]
    );
    assert_eq!(
        computed(Elementwise::BitwiseOr, &[&a, &b], DType::I8, &[3]),
        [-1, 95, -127]
    );
    assert_eq!(
        computed(Elementwise::BitwiseXor, &[&a, &b], DType::I8, &[3]),
        [-16, 90, -127]
    );
    assert_eq!(
        computed(Elementwise::BitwiseNot, &[&a], DType::I8, &[3]),
        [0, -86, 127]
    );
}

#[test]
fn a_shift_keeps_the_bits_of_its_type_and_refuses_a_shift_past_them() {
    let a = t(DType::I8, &[4], &[-7, -7, 100, -1]);
    let b = t(DType::I8, &[4], &[1, 2, 1, 0]);
    // -7 >> 1 is -4 (bit 0 of -7 is set, so rounded -3); -7 >> 2 is -2 (bit
    // 1 of -7 is clear); 100 >> 1 is 50; a shift of 0 is the value.
    assert_eq!(
        computed(
            Elementwise::ArithmeticRightShift { round: false },
            &[&a, &b],
            DType::I8,
            &[4]
        ),
        [-4, -2, 50, -1]
    );
    assert_eq!(
        computed(
            Elementwise::ArithmeticRightShift { round: true },
            &[&a, &b],
            DType::I8,
            &[4]
        ),
        [-3, -2, 50, -1]
    );
    // 100 << 1 is 200, whose low 8 bits read -56; -1 read unsigned is 255.
    assert_eq!(
        computed(Elementwise::LogicalLeftShift, &[&a, &b], DType::I8, &[4]),
        [-14, -28, -56, -1]
    );
    assert_eq!(
        computed(Elementwise::LogicalRightShift, &[&a, &b], DType::I8, &[4]),
        [124, 62, 50, -1]
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::LogicalLeftShift,
                &[&one(DType::I8, 1), &one(DType::I8, 8)],
                &[1]
            ),
            Operator::LogicalLeftShift,
            Clause::Require
        ),
        "is_same<in_out_t,i8_t>() && 0 <= value2 && value2 <= 7"
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::ArithmeticRightShift { round: false },
                &[&one(DType::I32, 1), &one(DType::I32, -1)],
                &[1]
            ),
            Operator::ArithmeticRightShift,
            Clause::Require
        ),
        "is_same<in_out_t,i32_t>() && 0 <= value2 && value2 <= 31"
    );
}

#[test]
fn a_product_is_truncated_or_shifted_with_rounding() {
    let zero = one(DType::I8, 0);
    let a = t(DType::I32, &[3], &[65536, 3, -3]);
    let b = t(DType::I32, &[3], &[65536, 5, 5]);
    // 2^32 keeps its low 32 bits, 0.
    assert_eq!(
        computed(
            Elementwise::Mul { shift: &zero },
            &[&a, &b],
            DType::I32,
            &[3]
        ),
        [0, 15, -15]
    );
    // (15 + 2) >> 2 is 4, and (-15 + 2) >> 2 is -4; 2^32 >> 2 is 2^30.
    let two = one(DType::I8, 2);
    assert_eq!(
        computed(
            Elementwise::Mul { shift: &two },
            &[&a, &b],
            DType::I32,
            &[3]
        ),
        [1 << 30, 4, -4]
    );
    // A product of i8_t is of i32_t, and needs no shift.
    let x = t(DType::I8, &[2], &[-128, 127]);
    assert_eq!(
        computed(
            Elementwise::Mul { shift: &zero },
            &[&x, &x],
            DType::I32,
            &[2]
        ),
        [16384, 16129]
    );
    assert_eq!(
        refused(
            elementwise(&Elementwise::Mul { shift: &two }, &[&x, &x], &[2]),
            Operator::Mul,
            Clause::Require
        ),
        "is_same<in_t,i32_t>() || shift == 0"
    );
    // A shift of 63 is computed without leaving 64 bits: (2^62 + 2^62) >> 63.
    let least = one(DType::I32, i64::from(i32::MIN));
    let most_shift = one(DType::I8, 63);
    assert_eq!(
        computed(
            Elementwise::Mul { shift: &most_shift },
            &[&least, &least],
            DType::I32,
            &[1]
        ),
        [1]
    );
    let one_shift = one(DType::I8, 1);
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::Mul { shift: &one_shift },
                &[&least, &least],
                &[1]
            ),
            Operator::Mul,
            Clause::Require
        ),
        "product >= minimum_s<i32_t>() && product <= maximum_s<i32_t>()"
    );
    // The REQUIRE on shift is judged before any element, so a tensor of none
    // is held to it.
    let empty = t(DType::I32, &[0], &[]);
    let past = one(DType::I8, 64);
    assert_eq!(
        refused(
            elementwise(&Elementwise::Mul { shift: &past }, &[&empty, &empty], &[0]),
            Operator::Mul,
            Clause::Require
        ),
        "0 <= shift && shift <= 63"
    );
}

#[test]
fn a_comparison_and_a_logical_operator_are_of_bool_t() {
    let a = t(DType::I32, &[3], &[1, 2, 3]);
    let b = t(DType::I32, &[3], &[2, 2, 2]);
    assert_eq!(
        computed(Elementwise::Equal, &[&a, &b], DType::Bool, &[3]),
        [0, 1, 0]
    );
    assert_eq!(
        computed(Elementwise::Greater, &[&a, &b], DType::Bool, &[3]),
        [0, 0, 1]
    );
    assert_eq!(
        computed(Elementwise::GreaterEqual, &[&a, &b], DType::Bool, &[3]),
        [0, 1, 1]
    );
    let p = t(DType::Bool, &[4], &[0, 0, 1, 1]);
    let q = t(DType::Bool, &[4], &[0, 1, 0, 1]);
    assert_eq!(
        computed(Elementwise::LogicalAnd, &[&p, &q], DType::Bool, &[4]),
        [0, 0, 0, 1]
    );
    assert_eq!(
        computed(Elementwise::LogicalOr, &[&p, &q], DType::Bool, &[4]),
        [0, 1, 1, 1]
    );
    assert_eq!(
        computed(Elementwise::LogicalXor, &[&p, &q], DType::Bool, &[4]),
        [0, 1, 1, 0]
    );
    assert_eq!(
        computed(Elementwise::LogicalNot, &[&p], DType::Bool, &[4]),
        [1, 1, 0, 0]
    );
    assert_eq!(
        refused(
            elementwise(&Elementwise::LogicalAnd, &[&a, &b], &[3]),
            Operator::LogicalAnd,
            Clause::Signature
        ),
        "in_out_t is bool_t"
    );
}

#[test]
fn a_unary_operator_of_i32_t_counts_and_takes_magnitudes() {
    let a = t(DType::I32, &[4], &[0, 1, -1, 1 << 20]);
    assert_eq!(
        computed(Elementwise::Clz, &[&a], DType::I32, &[4]),
        [32, 31, 0, 11]
    );
    assert_eq!(
        computed(Elementwise::Abs, &[&a], DType::I32, &[4]),
        [0, 1, 1, 1 << 20]
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::Abs,
                &[&one(DType::I32, i64::from(i32::MIN))],
                &[1]
            ),
            Operator::Abs,
            Clause::Require
        ),
        "apply_sub_s: a - b is a value of in_t"
    );
}

#[test]
fn a_negation_takes_its_zero_points_and_clips_to_its_type() {
    let x = t(DType::I8, &[3], &[-128, 0, 127]);
    let (input1_zp, output_zp) = (one(DType::I8, 5), one(DType::I8, -3));
    // -(x - 5) - 3: 130 clips to 127, 2, and -125.
    assert_eq!(
        computed(
            Elementwise::Negate {
                input1_zp: &input1_zp,
                output_zp: &output_zp
            },
            &[&x],
            DType::I8,
            &[3]
        ),
        [127, 2, -125]
    );
    let w = t(DType::I16, &[1], &[-32768]);
    let (zero, five) = (one(DType::I16, 0), one(DType::I16, 5));
    assert_eq!(
        computed(
            Elementwise::Negate {
                input1_zp: &zero,
                output_zp: &zero
            },
            &[&w],
            DType::I16,
            &[1]
        ),
        [32767]
    );
    assert_eq!(
        refused(
            elementwise(
                &Elementwise::Negate {
                    input1_zp: &five,
                    output_zp: &zero
                },
                &[&w],
                &[1]
            ),
            Operator::Negate,
            Clause::ErrorIf
        ),
        "!is_same<in_out_t,i8_t>() && input1_zp != 0"
    );
}

#[test]
fn a_selection_broadcasts_each_of_its_three_inputs() {
    let p = t(DType::Bool, &[2, 1], &[1, 0]);
    let a = t(DType::I8, &[1, 3], &[1, 2, 3]);
    let b = t(DType::I8, &[1, 1], &[9]);
    assert_eq!(
        computed(Elementwise::Select, &[&p, &a, &b], DType::I8, &[2, 3]),
        [1, 2, 3, 9, 9, 9]
    );
    assert_eq!(
        refused(
            elementwise(&Elementwise::Select, &[&p, &a, &b], &[3, 3]),
            Operator::Select,
            Clause::ErrorIf
        ),
        "shape != broadcast_shape(broadcast_shape(shape1, shape2), shape3)"
    );
    let wide = t(DType::I16, &[1, 1], &[9]);
    assert_eq!(
        refused(
            elementwise(&Elementwise::Select, &[&p, &a, &wide], &[2, 3]),
            Operator::Select,
            Clause::Signature
        ),
        "input1 is of bool_t, and input2, input3 and output of in_out_t, which is bool_t, \
         i8_t, i16_t or i32_t"
    );
}

#[test]
fn a_check_reads_the_types_and_the_constants_alone() {
    let row = [1, 4];
    let i32_row = ty(DType::I32, &row);
    assert_eq!(
        check_elementwise(&Elementwise::Sub, &[i32_row, i32_row], i32_row),
        Ok(())
    );
    let unary = check_elementwise(&Elementwise::Clz, &[i32_row], ty(DType::I32, &[4]))
        .expect_err("the output is not of the input's shape");
    assert_eq!(unary.condition, "output is of the shape of input1");
    let bad_shift = one(DType::I16, 0);
    let refused = check_elementwise(
        &Elementwise::Mul { shift: &bad_shift },
        &[i32_row, i32_row],
        i32_row,
    )
    .expect_err("shift is of i8_t");
    assert_eq!(refused.condition, "shift is one value of i8_t");
    assert_eq!(
        check_elementwise(&Elementwise::Sub, &[i32_row], i32_row)
            .expect_err("one input of two")
            .condition,
        "each input of the argument table is given"
    );
}

#[test]
fn an_elementwise_operator_is_named_by_its_operator_and_read_from_its_table() {
    let shift = one(DType::I8, 0);
    let zp = one(DType::I8, 0);
    for operator in admission::ADMITTED_OPERATORS {
        let made = Elementwise::of(operator, |_| &shift, |_| true);
        match operator {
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
            | Operator::Resize => assert_eq!(made, None, "{}", operator.name()),
            _ => {
                let made = made.unwrap_or_else(|| panic!("{} is elementwise", operator.name()));
                assert_eq!(made.operator(), operator);
                let inputs = operator
                    .arguments()
                    .iter()
                    .filter(|argument| argument.role == Role::Input)
                    .count();
                assert_eq!(made.arity(), inputs, "{}", operator.name());
                assert_eq!(
                    admission::operator(operator.name()),
                    Admission::Admitted(operator)
                );
            }
        }
    }
    assert_eq!(
        Elementwise::of(
            Operator::ArithmeticRightShift,
            |_| &shift,
            |name| name == "round"
        ),
        Some(Elementwise::ArithmeticRightShift { round: true })
    );
    assert_eq!(
        Elementwise::of(Operator::Negate, |_| &zp, |_| false),
        Some(Elementwise::Negate {
            input1_zp: &zp,
            output_zp: &zp
        })
    );
    assert_eq!(admission::operator("FFT2D"), Admission::NotYetAdmitted);
}

#[test]
fn the_bounds_of_an_elementwise_operator_hold_what_it_computes() {
    let within = |dtype, least, most| {
        Bounds::within(ty(dtype, &[1, 3]), vec![Interval { least, most }]).expect("a domain")
    };
    let a = within(DType::I32, -1000, 1000);
    let b = within(DType::I32, 1, 50);
    let quotient =
        bounds::elementwise(&Elementwise::Intdiv, &[&a, &b], &[1, 3]).expect("no divisor is 0");
    assert_eq!(
        quotient.of_element(0),
        Interval {
            least: -1000,
            most: 1000
        }
    );
    let sum = bounds::elementwise(&Elementwise::Sub, &[&a, &b], &[1, 3]).expect("in i32_t");
    assert_eq!(
        sum.of_element(2),
        Interval {
            least: -1050,
            most: 999
        }
    );
    let zero = within(DType::I32, 0, 50);
    assert_eq!(
        bounds::elementwise(&Elementwise::Intdiv, &[&a, &zero], &[1, 3]),
        Err(Invalid {
            operator: Some(Operator::Intdiv),
            clause: Clause::Require,
            condition: "value2 != 0",
        })
    );
    let shift = one(DType::I8, 3);
    let scaled = bounds::elementwise(&Elementwise::Mul { shift: &shift }, &[&a, &b], &[1, 3])
        .expect("the shifted product is of i32_t");
    // (-50000 + 4) >> 3 and (50000 + 4) >> 3.
    assert_eq!(
        scaled.of_element(1),
        Interval {
            least: -6250,
            most: 6250
        }
    );
    let x = Bounds::of_type(ty(DType::I8, &[1, 3]));
    let s = within(DType::I8, 0, 7);
    for operation in [
        Elementwise::ArithmeticRightShift { round: true },
        Elementwise::ArithmeticRightShift { round: false },
        Elementwise::LogicalLeftShift,
        Elementwise::LogicalRightShift,
        Elementwise::BitwiseAnd,
        Elementwise::BitwiseOr,
        Elementwise::BitwiseXor,
    ] {
        let found = bounds::elementwise(&operation, &[&x, &s], &[1, 3])
            .unwrap_or_else(|why| panic!("{operation:?}: {why}"));
        for value1 in [-128, -77, -1, 0, 1, 77, 127] {
            for value2 in 0..=7 {
                let computed = elementwise(
                    &operation,
                    &[
                        &t(DType::I8, &[1, 3], &[value1; 3]),
                        &t(DType::I8, &[1, 3], &[value2; 3]),
                    ],
                    &[1, 3],
                )
                .unwrap_or_else(|why| panic!("{operation:?}: {why}"));
                assert_within(
                    &found,
                    &computed,
                    &format!("{operation:?} {value1} {value2}"),
                );
            }
        }
    }
    let whole_shift = Bounds::of_type(ty(DType::I8, &[1, 3]));
    assert!(
        bounds::elementwise(&Elementwise::LogicalLeftShift, &[&x, &whole_shift], &[1, 3]).is_err(),
        "a shift of every value of i8_t may pass 7"
    );
    let whole = Bounds::of_type(ty(DType::I32, &[1, 3]));
    assert!(
        bounds::elementwise(&Elementwise::Abs, &[&whole], &[1, 3]).is_err(),
        "the least value of i32_t has no magnitude in i32_t"
    );
    let greater = bounds::elementwise(
        &Elementwise::Greater,
        &[&a, &within(DType::I32, 2000, 3000)],
        &[1, 3],
    )
    .expect("a comparison requires nothing");
    assert_eq!(greater.of_element(0), Interval::exactly(0));
}
