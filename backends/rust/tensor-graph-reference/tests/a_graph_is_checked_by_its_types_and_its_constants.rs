// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a tensor graph is refused for when it is read (docs/adr/0177, D5):
//! each operator's check over its arguments' types, its attributes and its
//! compile time constants, with no element of a variable input; a constant
//! read from its bytes; and the names of TOSA 1.1.0 a graph admits (D2, D4).

use sce_tensor_graph_reference::admission::{self, Admission, AttributeType, Role};
use sce_tensor_graph_reference::{
    check_add, check_argmax, check_clamp, check_constant, check_identity, check_matmul,
    check_rescale, check_reshape, Clause, DType, Invalid, Operator, Rescale, RoundingMode, Tensor,
    TensorType,
};

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// A zero point: one value of `dtype`.
fn zp(dtype: DType, value: i64) -> Tensor {
    Tensor::new(dtype, &[1], vec![value]).expect("a zero point of the type")
}

/// The condition a refused check names, which must be of `operator` and
/// `clause`.
fn refused(checked: Result<(), Invalid>, operator: Operator, clause: Clause) -> &'static str {
    let invalid = checked.expect_err("the check refuses");
    assert_eq!(invalid.operator, Some(operator));
    assert_eq!(invalid.clause, clause);
    invalid.condition
}

#[test]
fn a_product_of_matrices_is_checked_by_its_types_and_zero_points_alone() {
    let (a_zp, b_zp) = (zp(DType::I8, 0), zp(DType::I8, 0));
    // [1, 2, 4] by [1, 4, 3] into [1, 2, 3], accumulated in i32_t.
    let a = ty(DType::I8, &[1, 2, 4]);
    let b = ty(DType::I8, &[1, 4, 3]);
    assert_eq!(
        check_matmul(a, b, &a_zp, &b_zp, ty(DType::I32, &[1, 2, 3])),
        Ok(())
    );
    // The inner dimensions differ.
    assert_eq!(
        refused(
            check_matmul(
                a,
                ty(DType::I8, &[1, 5, 3]),
                &a_zp,
                &b_zp,
                ty(DType::I32, &[1, 2, 3])
            ),
            Operator::Matmul,
            Clause::ErrorIf,
        ),
        "C != B_shape[rank(B_shape) - 2]"
    );
    // The output is not the shape the batches and [H, W] make.
    assert_eq!(
        refused(
            check_matmul(a, b, &a_zp, &b_zp, ty(DType::I32, &[1, 3, 2])),
            Operator::Matmul,
            Clause::ErrorIf,
        ),
        "output_shape != expected_output_shape"
    );
    // The output is not the accumulator's type.
    assert_eq!(
        refused(
            check_matmul(a, b, &a_zp, &b_zp, ty(DType::I8, &[1, 2, 3])),
            Operator::Matmul,
            Clause::Signature,
        ),
        "output is of out_t"
    );
    // An i16_t operand's zero point is 0.
    let a16 = ty(DType::I16, &[1, 2, 4]);
    let b16 = ty(DType::I16, &[1, 4, 3]);
    assert_eq!(
        refused(
            check_matmul(
                a16,
                b16,
                &zp(DType::I16, 1),
                &zp(DType::I16, 0),
                ty(DType::I48, &[1, 2, 3])
            ),
            Operator::Matmul,
            Clause::ErrorIf,
        ),
        "!is_same<A_t,i8_t>() && A_zp != 0"
    );
}

#[test]
fn an_output_of_another_type_or_shape_than_its_operator_defines_is_refused() {
    let input = ty(DType::I8, &[2, 3]);
    assert_eq!(check_identity(input, input), Ok(()));
    assert_eq!(
        refused(
            check_identity(input, ty(DType::I8, &[3, 2])),
            Operator::Identity,
            Clause::Signature,
        ),
        "output is of in_out_t and the shape of input1"
    );
    assert_eq!(check_constant(input, input), Ok(()));
    assert_eq!(
        refused(
            check_constant(input, ty(DType::I16, &[2, 3])),
            Operator::Const,
            Clause::Signature,
        ),
        "output is of out_t and the shape of values"
    );
    assert_eq!(check_clamp(input, input, -1, 1), Ok(()));
    assert_eq!(
        refused(
            check_clamp(input, ty(DType::I8, &[6]), -1, 1),
            Operator::Clamp,
            Clause::Signature,
        ),
        "output is of in_out_t and the shape of input"
    );
    assert_eq!(check_reshape(input, ty(DType::I8, &[6])), Ok(()));
    assert_eq!(
        refused(
            check_reshape(input, ty(DType::I16, &[6])),
            Operator::Reshape,
            Clause::Signature,
        ),
        "output is of in_out_t"
    );
    assert_eq!(
        refused(
            check_reshape(input, ty(DType::I8, &[7])),
            Operator::Reshape,
            Clause::ErrorIf,
        ),
        "tensor_size(shape1) != tensor_size(shape)"
    );
    assert_eq!(check_argmax(input, 1, ty(DType::I32, &[2])), Ok(()));
    assert_eq!(
        refused(
            check_argmax(input, 1, ty(DType::I8, &[2])),
            Operator::Argmax,
            Clause::Signature,
        ),
        "output is of out_t, i32_t"
    );
    let wide = ty(DType::I32, &[2, 3]);
    assert_eq!(check_add(wide, ty(DType::I32, &[1, 3]), wide), Ok(()));
    assert_eq!(
        refused(
            check_add(wide, ty(DType::I32, &[2, 2]), wide),
            Operator::Add,
            Clause::ErrorIf,
        ),
        "shape2[i] != 1 && shape2[i] != shape[i]"
    );
}

#[test]
fn a_rescale_is_checked_by_its_constants_and_attributes() {
    let multiplier = Tensor::new(DType::I32, &[1], vec![1 << 30]).expect("a multiplier");
    let shift = Tensor::new(DType::I8, &[1], vec![30]).expect("a shift");
    let (input_zp, output_zp) = (zp(DType::I32, 0), zp(DType::I8, 0));
    let arguments = Rescale {
        multiplier: &multiplier,
        shift: &shift,
        input_zp: &input_zp,
        output_zp: &output_zp,
        scale32: true,
        rounding_mode: RoundingMode::SingleRound,
        per_channel: false,
        input_unsigned: false,
        output_unsigned: false,
    };
    let input = ty(DType::I32, &[1, 3]);
    assert_eq!(
        check_rescale(input, ty(DType::I8, &[1, 3]), &arguments),
        Ok(())
    );
    assert_eq!(
        refused(
            check_rescale(input, ty(DType::I8, &[3]), &arguments),
            Operator::Rescale,
            Clause::Signature,
        ),
        "output is of the shape of input"
    );
    // A 16-bit multiplier does not double round.
    let multiplier16 = Tensor::new(DType::I16, &[1], vec![1 << 14]).expect("a multiplier");
    let double16 = Rescale {
        multiplier: &multiplier16,
        scale32: false,
        rounding_mode: RoundingMode::DoubleRound,
        ..arguments
    };
    assert_eq!(
        refused(
            check_rescale(input, ty(DType::I8, &[1, 3]), &double16),
            Operator::Rescale,
            Clause::ErrorIf,
        ),
        "!scale32 && (rounding_mode == DOUBLE_ROUND)"
    );
}

#[test]
fn a_constant_is_read_from_its_bytes_little_endian_in_row_major_order() {
    let read = |dtype, shape: &[usize], bytes: &[u8]| {
        Tensor::from_bytes(dtype, shape, bytes).map(|tensor| tensor.values().to_vec())
    };
    assert_eq!(read(DType::I8, &[2], &[0x01, 0xff]), Ok(vec![1, -1]));
    assert_eq!(read(DType::I16, &[1], &[0x00, 0x80]), Ok(vec![-32768]));
    assert_eq!(
        read(DType::I32, &[1], &[0xfe, 0xff, 0xff, 0xff]),
        Ok(vec![-2])
    );
    assert_eq!(read(DType::I48, &[1], &[0xff; 6]), Ok(vec![-1]));
    assert_eq!(read(DType::Bool, &[2], &[1, 0]), Ok(vec![1, 0]));
    // Two i4_t share a byte, the first in its low four bits.
    assert_eq!(read(DType::I4, &[3], &[0x1f, 0x07]), Ok(vec![-1, 1, 7]));
    let refusal = |bytes: Result<Vec<i64>, Invalid>| {
        let invalid = bytes.expect_err("the bytes are refused");
        assert_eq!(invalid.operator, None);
        assert_eq!(invalid.clause, Clause::Signature);
        invalid.condition
    };
    assert_eq!(
        refusal(read(DType::I16, &[2], &[0, 0, 0])),
        "the bytes are as many as the type and the shape take"
    );
    assert_eq!(
        refusal(read(DType::I4, &[1], &[0x11])),
        "the four bits after the last i4_t are 0"
    );
    // -8 is no value of i4_t, and 2 none of bool_t.
    assert_eq!(
        refusal(read(DType::I4, &[2], &[0x08])),
        "each value is a value of the data type"
    );
    assert_eq!(
        refusal(read(DType::Bool, &[1], &[2])),
        "each value is a value of the data type"
    );
}

#[test]
fn a_name_of_the_specification_is_admitted_floating_point_experimental_or_unknown() {
    assert_eq!(admission::data_type("i8_t"), Admission::Admitted(DType::I8));
    assert_eq!(
        admission::data_type("i48_t"),
        Admission::Admitted(DType::I48)
    );
    assert_eq!(admission::data_type("fp32_t"), Admission::FloatingPoint);
    assert_eq!(admission::data_type("bf16_t"), Admission::FloatingPoint);
    assert_eq!(
        admission::data_type("i64_t"),
        Admission::Experimental("EXT-INT64")
    );
    assert_eq!(admission::data_type("int8"), Admission::Unknown);

    assert_eq!(
        admission::operator("MATMUL"),
        Admission::Admitted(Operator::Matmul)
    );
    assert_eq!(
        admission::operator("MATMUL_T"),
        Admission::Experimental("EXT-MATMUL-T")
    );
    assert_eq!(
        admission::operator("CONST_SHAPE"),
        Admission::Admitted(Operator::ConstShape)
    );
    assert_eq!(
        admission::operator("SLICE_SHAPE"),
        Admission::Experimental("EXT-SHAPE")
    );
    assert_eq!(
        admission::data_type("shape_t"),
        Admission::Admitted(DType::Shape)
    );
    assert_eq!(
        admission::operator("CONV2D"),
        Admission::Admitted(Operator::Conv2d)
    );
    assert_eq!(admission::operator("FFT2D"), Admission::NotYetAdmitted);
    assert_eq!(admission::operator("matmul"), Admission::Unknown);
    for operator in admission::ADMITTED_OPERATORS {
        assert_eq!(
            admission::operator(operator.name()),
            Admission::Admitted(operator)
        );
    }

    assert_eq!(
        admission::profile("PRO-INT"),
        Admission::Admitted("PRO-INT")
    );
    assert_eq!(admission::profile("PRO-FP"), Admission::FloatingPoint);
    assert_eq!(
        admission::extension("EXT-DOUBLEROUND"),
        Admission::Admitted("EXT-DOUBLEROUND")
    );
    assert_eq!(
        admission::extension("EXT-DYNAMIC"),
        Admission::Experimental("EXT-DYNAMIC")
    );
    assert_eq!(admission::extension("EXT-BF16"), Admission::FloatingPoint);
    assert_eq!(
        admission::rounding_mode("DOUBLE_ROUND"),
        Admission::Admitted(RoundingMode::DoubleRound)
    );
    assert_eq!(
        admission::rounding_mode("INEXACT_ROUND"),
        Admission::Experimental("EXT-INEXACTROUND")
    );
}

#[test]
fn the_compile_time_constants_of_an_operator_are_its_zero_points_multiplier_and_shift() {
    let constants = |operator: Operator| -> Vec<&'static str> {
        operator
            .arguments()
            .iter()
            .filter(|argument| argument.role == Role::ConstantInput)
            .map(|argument| argument.name)
            .collect()
    };
    assert_eq!(constants(Operator::Matmul), ["A_zp", "B_zp"]);
    assert_eq!(
        constants(Operator::Rescale),
        ["multiplier", "shift", "input_zp", "output_zp"]
    );
    assert!(constants(Operator::Add).is_empty());
    assert_eq!(constants(Operator::Mul), ["shift"]);
    assert_eq!(constants(Operator::Negate), ["input1_zp", "output_zp"]);
    assert!(constants(Operator::Select).is_empty());
    assert_eq!(constants(Operator::Table), ["table"]);
}

#[test]
fn a_mode_of_a_type_an_extension_introduces_requires_the_extension() {
    assert_eq!(
        admission::extension_of_mode(Operator::Matmul, DType::I8),
        None
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Matmul, DType::I16),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Clamp, DType::I16),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Argmax, DType::I16),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Rescale, DType::I16),
        None
    );
    // The 16-bit modes of every elementwise operator but ADD are of PRO-INT.
    assert_eq!(
        admission::extension_of_mode(Operator::Mul, DType::I16),
        None
    );
    assert_eq!(
        admission::extension_of_mode(Operator::BitwiseAnd, DType::I16),
        None
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Add, DType::I16),
        Some("EXT-INT16")
    );
    // So are those of the reductions and of CAST.
    assert_eq!(
        admission::extension_of_mode(Operator::ReduceMax, DType::I16),
        None
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Cast, DType::I16),
        None
    );
    // TABLE's 16-bit mode is EXT-INT16's.
    assert_eq!(
        admission::extension_of_mode(Operator::Table, DType::I16),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Const, DType::I16),
        None
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Rescale, DType::I48),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Const, DType::I4),
        Some("EXT-INT4")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Const, DType::Bool),
        None
    );
    assert_eq!(
        admission::extension_of_rounding(RoundingMode::DoubleRound),
        Some("EXT-DOUBLEROUND")
    );
    assert_eq!(
        admission::extension_of_rounding(RoundingMode::SingleRound),
        None
    );
}

#[test]
fn an_attribute_is_of_the_type_its_argument_table_states() {
    let of = |operator: Operator, name: &str| {
        operator
            .arguments()
            .iter()
            .find(|argument| argument.name == name)
            .map(|argument| argument.role)
    };
    assert_eq!(
        of(Operator::Clamp, "min_val"),
        Some(Role::Attribute(AttributeType::InOut))
    );
    assert_eq!(
        of(Operator::Argmax, "axis"),
        Some(Role::Attribute(AttributeType::I32))
    );
    assert_eq!(
        of(Operator::ReduceSum, "axis"),
        Some(Role::Attribute(AttributeType::I32))
    );
    assert_eq!(of(Operator::ReduceAll, "input"), Some(Role::Input));
    assert_eq!(
        of(Operator::Cast, "input_unsigned"),
        Some(Role::Attribute(AttributeType::Bool))
    );
    assert_eq!(
        of(Operator::Transpose, "perms"),
        Some(Role::Attribute(AttributeType::I32List))
    );
    assert_eq!(
        of(Operator::Reverse, "axis"),
        Some(Role::Attribute(AttributeType::I32))
    );
    assert_eq!(of(Operator::Slice, "start"), Some(Role::ShapeInput));
    assert_eq!(of(Operator::Pad, "padding"), Some(Role::ShapeInput));
    assert_eq!(of(Operator::Pad, "pad_const"), Some(Role::ConstantInput));
    assert_eq!(of(Operator::Tile, "multiples"), Some(Role::ShapeInput));
    assert_eq!(of(Operator::Concat, "input1"), Some(Role::InputList));
    assert_eq!(of(Operator::Gather, "indices"), Some(Role::Input));
    assert_eq!(
        of(Operator::AvgPool2d, "input_zp"),
        Some(Role::ConstantInput)
    );
    assert_eq!(
        of(Operator::MaxPool2d, "pad"),
        Some(Role::Attribute(AttributeType::I32List))
    );
    assert_eq!(of(Operator::MaxPool2d, "input_zp"), None);
    assert_eq!(of(Operator::Conv2d, "weight"), Some(Role::Input));
    assert_eq!(of(Operator::Conv3d, "weight_zp"), Some(Role::ConstantInput));
    assert_eq!(
        of(Operator::TransposeConv2d, "out_pad"),
        Some(Role::Attribute(AttributeType::I32List))
    );
    assert_eq!(of(Operator::TransposeConv2d, "dilation"), None);
    assert_eq!(of(Operator::Resize, "scale"), Some(Role::ShapeInput));
    assert_eq!(
        of(Operator::Resize, "mode"),
        Some(Role::Attribute(AttributeType::ResizeMode))
    );
    // A convolution's mode is its input's type and its weight's.
    assert_eq!(
        admission::mode_arguments(Operator::DepthwiseConv2d),
        ["weight"]
    );
    assert!(admission::mode_arguments(Operator::Matmul).is_empty());
    assert_eq!(
        of(Operator::Scatter, "row_count"),
        Some(Role::ConstantInput)
    );
    let optional: Vec<(&str, &str)> = admission::ADMITTED_OPERATORS
        .into_iter()
        .flat_map(|operator| {
            operator
                .arguments()
                .iter()
                .filter(|argument| argument.optional)
                .map(move |argument| (operator.name(), argument.name))
        })
        .collect();
    assert_eq!(
        optional,
        [("GATHER", "row_count"), ("SCATTER", "row_count")],
        "only row_count is optional"
    );
    assert_eq!(
        of(Operator::ConstShape, "values"),
        Some(Role::Attribute(AttributeType::Values))
    );
    assert_eq!(
        of(Operator::Rescale, "rounding_mode"),
        Some(Role::Attribute(AttributeType::RoundingMode))
    );
    assert_eq!(
        of(Operator::Rescale, "per_channel"),
        Some(Role::Attribute(AttributeType::Bool))
    );
    assert_eq!(
        of(Operator::Const, "values"),
        Some(Role::Attribute(AttributeType::Values))
    );
    assert_eq!(of(Operator::Matmul, "A"), Some(Role::Input));
    assert_eq!(
        of(Operator::ArithmeticRightShift, "round"),
        Some(Role::Attribute(AttributeType::Bool))
    );
    assert_eq!(of(Operator::Select, "input3"), Some(Role::Input));
}
