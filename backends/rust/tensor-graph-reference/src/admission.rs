// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a tensor graph admits of what TOSA 1.1.0 names (docs/adr/0177, D2 and
//! D4): a data type, an operator, a profile, an extension, a rounding mode or
//! a resize mode read by its name in the specification, and each operator's
//! arguments.
//!
//! §tosa-1.7: the profiles and their extensions, each Complete or
//! Experimental, and the profiles each extension requires. PRO-INT and its
//! Complete extensions EXT-INT16, EXT-INT4 and EXT-DOUBLEROUND are admitted;
//! PRO-FP, and every extension that requires it alone, is a tolerance and is
//! not; an experimental extension is not.
//! §tosa-1.10.1: the extension a data type an extension introduces deduces,
//! which a mode of an operator that names no extension of its own requires.
//! §tosa-2.1: an operator's arguments, inputs and attributes, and the inputs
//! a profile makes compile time constants, which a conformant graph connects
//! to the output of a CONST, or of a CONST_SHAPE for a `shape_t` one.
//! §tosa-3.5: the rounding modes, and the extension each but SINGLE_ROUND
//! requires.

use crate::ops::RoundingMode;
use crate::resize::ResizeMode;
use crate::tensor::{DType, Operator};

/// What a name of the specification is to a tensor graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Admission<T> {
    /// Of PRO-INT or of one of its Complete extensions, and computed here.
    Admitted(T),
    /// Of PRO-FP, or of an extension that requires it alone: a floating-point
    /// semantics, whose compliance is a tolerance.
    FloatingPoint,
    /// Of an experimental extension, named as the specification names it.
    Experimental(&'static str),
    /// An operator of the specification the accepted set does not hold yet.
    NotYetAdmitted,
    /// A name the specification does not define.
    Unknown,
}

/// The operators the accepted set holds (docs/adr/0177, D4), in the order a
/// refusal names them: the first set, then the elementwise operators in the
/// order the specification states them, then the reductions, CAST, TABLE,
/// REVERSE and TRANSPOSE, then CONST_SHAPE and the data layout operators
/// that read a `shape_t` or a list of inputs, then GATHER and SCATTER, then
/// the pooling operators, then the convolutions.
pub const ADMITTED_OPERATORS: [Operator; 54] = [
    Operator::Const,
    Operator::Identity,
    Operator::Reshape,
    Operator::Add,
    Operator::Clamp,
    Operator::Matmul,
    Operator::Rescale,
    Operator::Argmax,
    Operator::ArithmeticRightShift,
    Operator::BitwiseAnd,
    Operator::BitwiseOr,
    Operator::BitwiseXor,
    Operator::Intdiv,
    Operator::LogicalAnd,
    Operator::LogicalLeftShift,
    Operator::LogicalRightShift,
    Operator::LogicalOr,
    Operator::LogicalXor,
    Operator::Maximum,
    Operator::Minimum,
    Operator::Mul,
    Operator::Sub,
    Operator::Abs,
    Operator::BitwiseNot,
    Operator::Clz,
    Operator::LogicalNot,
    Operator::Negate,
    Operator::Select,
    Operator::Equal,
    Operator::Greater,
    Operator::GreaterEqual,
    Operator::ReduceAll,
    Operator::ReduceAny,
    Operator::ReduceMax,
    Operator::ReduceMin,
    Operator::ReduceSum,
    Operator::Cast,
    Operator::Table,
    Operator::Reverse,
    Operator::Transpose,
    Operator::ConstShape,
    Operator::Concat,
    Operator::Pad,
    Operator::Slice,
    Operator::Tile,
    Operator::Gather,
    Operator::Scatter,
    Operator::AvgPool2d,
    Operator::MaxPool2d,
    Operator::Conv2d,
    Operator::Conv3d,
    Operator::DepthwiseConv2d,
    Operator::TransposeConv2d,
    Operator::Resize,
];

/// The data types of PRO-INT and its Complete extensions, in the order a
/// refusal names them; `shape_t` is the type of CONST_SHAPE's output and of
/// the inputs that read it, never of a graph's input or output (§tosa-2.2).
pub const ADMITTED_TYPES: [DType; 7] = [
    DType::Bool,
    DType::I4,
    DType::I8,
    DType::I16,
    DType::I32,
    DType::I48,
    DType::Shape,
];

/// The floating-point data types, each of PRO-FP or of an extension that
/// requires it.
const FLOATING_POINT_TYPES: [&str; 16] = [
    "fp16_t",
    "fp32_t",
    "bf16_t",
    "fp8e4m3fn_t",
    "fp8e5m2_t",
    "fp6e3m2fn_t",
    "fp6e2m3fn_t",
    "fp4e2m1fn_t",
    "fp8ue8m0_t",
    "mxint8_t",
    "bs32_fp8ue8m0_fp8e4m3fn_t",
    "bs32_fp8ue8m0_fp8e5m2_t",
    "bs32_fp8ue8m0_fp6e3m2fn_t",
    "bs32_fp8ue8m0_fp6e2m3fn_t",
    "bs32_fp8ue8m0_fp4e2m1fn_t",
    "bs32_fp8ue8m0_mxint8_t",
];

/// The data type `name` names.
pub fn data_type(name: &str) -> Admission<DType> {
    if let Some(dtype) = ADMITTED_TYPES
        .into_iter()
        .find(|dtype| dtype.name() == name)
    {
        return Admission::Admitted(dtype);
    }
    if name == "i64_t" {
        return Admission::Experimental("EXT-INT64");
    }
    if FLOATING_POINT_TYPES.contains(&name) {
        return Admission::FloatingPoint;
    }
    Admission::Unknown
}

/// The operators of an experimental extension, each with it.
const EXPERIMENTAL_OPERATORS: [(&str, &str); 24] = [
    ("ARGMIN", "EXT-ARGMIN"),
    ("AVG_POOL2D_V2", "EXT-AVGPOOL2D-V2"),
    ("MATMUL_T", "EXT-MATMUL-T"),
    ("MAX_POOL2D_V2", "EXT-MAXPOOL2D-V2"),
    ("VARIABLE", "EXT-VARIABLE"),
    ("VARIABLE_WRITE", "EXT-VARIABLE"),
    ("VARIABLE_READ", "EXT-VARIABLE"),
    ("COND_IF", "EXT-CONTROLFLOW"),
    ("WHILE_LOOP", "EXT-CONTROLFLOW"),
    ("ADD_SHAPE", "EXT-SHAPE"),
    ("ASSERT_EQUAL_SHAPE", "EXT-SHAPE"),
    ("CONCAT_SHAPE", "EXT-SHAPE"),
    ("DIM", "EXT-SHAPE"),
    ("DIV_CEIL_SHAPE", "EXT-SHAPE"),
    ("DIV_FLOOR_SHAPE", "EXT-SHAPE"),
    ("EXP2_SHAPE", "EXT-SHAPE"),
    ("LOG2_CEIL_SHAPE", "EXT-SHAPE"),
    ("LOG2_FLOOR_SHAPE", "EXT-SHAPE"),
    ("MAX_SHAPE", "EXT-SHAPE"),
    ("MIN_SHAPE", "EXT-SHAPE"),
    ("MOD_SHAPE", "EXT-SHAPE"),
    ("MUL_SHAPE", "EXT-SHAPE"),
    ("SLICE_SHAPE", "EXT-SHAPE"),
    ("SUB_SHAPE", "EXT-SHAPE"),
];

/// Every other operator the specification defines, which the accepted set
/// grows to hold one at a time (docs/adr/0177, D4).
const OTHER_OPERATORS: [&str; 16] = [
    "FFT2D",
    "RFFT2D",
    "ERF",
    "SIGMOID",
    "TANH",
    "POW",
    "CEIL",
    "COS",
    "EXP",
    "FLOOR",
    "LOG",
    "RECIPROCAL",
    "RSQRT",
    "SIN",
    "REDUCE_PRODUCT",
    "CUSTOM",
];

/// The operator `name` names.
pub fn operator(name: &str) -> Admission<Operator> {
    if let Some(operator) = ADMITTED_OPERATORS
        .into_iter()
        .find(|operator| operator.name() == name)
    {
        return Admission::Admitted(operator);
    }
    if let Some(&(_, extension)) = EXPERIMENTAL_OPERATORS.iter().find(|(op, _)| *op == name) {
        return Admission::Experimental(extension);
    }
    if OTHER_OPERATORS.contains(&name) {
        return Admission::NotYetAdmitted;
    }
    Admission::Unknown
}

/// The profile `name` names.
pub fn profile(name: &str) -> Admission<&'static str> {
    match name {
        "PRO-INT" => Admission::Admitted("PRO-INT"),
        "PRO-FP" => Admission::FloatingPoint,
        _ => Admission::Unknown,
    }
}

/// The extensions of PRO-INT whose status is Complete.
const COMPLETE_EXTENSIONS: [&str; 3] = ["EXT-INT16", "EXT-INT4", "EXT-DOUBLEROUND"];

/// The experimental extensions a graph of PRO-INT could name.
const EXPERIMENTAL_EXTENSIONS: [&str; 10] = [
    "EXT-INT64",
    "EXT-ARGMIN",
    "EXT-AVGPOOL2D-V2",
    "EXT-MATMUL-T",
    "EXT-MAXPOOL2D-V2",
    "EXT-VARIABLE",
    "EXT-CONTROLFLOW",
    "EXT-DYNAMIC",
    "EXT-INEXACTROUND",
    "EXT-SHAPE",
];

/// The extensions that require PRO-FP alone.
const FLOATING_POINT_EXTENSIONS: [&str; 11] = [
    "EXT-BF16",
    "EXT-FP8E4M3FN",
    "EXT-FP8E5M2",
    "EXT-FFT",
    "EXT-MX-COMMON",
    "EXT-MX-FP4E2M1FN",
    "EXT-MX-FP6E2M3FN",
    "EXT-MX-FP6E3M2FN",
    "EXT-MX-FP8E4M3FN",
    "EXT-MX-FP8E5M2",
    "EXT-MX-INT8",
];

/// The extension `name` names.
pub fn extension(name: &str) -> Admission<&'static str> {
    if let Some(&extension) = COMPLETE_EXTENSIONS.iter().find(|ext| **ext == name) {
        return Admission::Admitted(extension);
    }
    if let Some(&extension) = EXPERIMENTAL_EXTENSIONS.iter().find(|ext| **ext == name) {
        return Admission::Experimental(extension);
    }
    if FLOATING_POINT_EXTENSIONS.contains(&name) {
        return Admission::FloatingPoint;
    }
    Admission::Unknown
}

/// The extension of PRO-INT a mode of `operator` requires, `None` where
/// PRO-INT holds it. `mode` is the type of the operator's first input (its
/// first argument of role [`Role::Input`], or the first value of CONCAT's
/// list), the type of the output of CONST and of CONST_SHAPE:
/// the type its Supported Data Types table names the mode by, `out_t`,
/// `A_t`, `in_t` or `in_out_t`, except SELECT's, whose `bool_t` selector
/// names none; a convolution's mode is named by `in_t` and `weight_t`, and
/// the weight's type is read as a mode of its own ([`mode_arguments`]).
/// CONST, IDENTITY, RESHAPE, RESCALE, every elementwise
/// operator but ADD, the reductions, CAST, the data layout operators, GATHER
/// and SCATTER hold their 16-bit modes in PRO-INT; CONST_SHAPE's `shape_t` is PRO-INT's own;
/// every other mode of a type an extension introduces requires the
/// extension the type deduces.
/// Whether the operator's table holds the mode at all is its check's to say.
pub const fn extension_of_mode(operator: Operator, mode: DType) -> Option<&'static str> {
    match mode {
        DType::I4 => Some("EXT-INT4"),
        DType::I48 => Some("EXT-INT16"),
        DType::I16 => match operator {
            Operator::Add
            | Operator::Clamp
            | Operator::Matmul
            | Operator::Argmax
            | Operator::Table
            | Operator::AvgPool2d
            | Operator::MaxPool2d
            | Operator::Conv2d
            | Operator::Conv3d
            | Operator::DepthwiseConv2d
            | Operator::TransposeConv2d
            | Operator::Resize => Some("EXT-INT16"),
            Operator::Const
            | Operator::Identity
            | Operator::Reshape
            | Operator::Rescale
            | Operator::ArithmeticRightShift
            | Operator::BitwiseAnd
            | Operator::BitwiseOr
            | Operator::BitwiseXor
            | Operator::Intdiv
            | Operator::LogicalAnd
            | Operator::LogicalLeftShift
            | Operator::LogicalRightShift
            | Operator::LogicalOr
            | Operator::LogicalXor
            | Operator::Maximum
            | Operator::Minimum
            | Operator::Mul
            | Operator::Sub
            | Operator::Abs
            | Operator::BitwiseNot
            | Operator::Clz
            | Operator::LogicalNot
            | Operator::Negate
            | Operator::Select
            | Operator::Equal
            | Operator::Greater
            | Operator::GreaterEqual
            | Operator::ReduceAll
            | Operator::ReduceAny
            | Operator::ReduceMax
            | Operator::ReduceMin
            | Operator::ReduceSum
            | Operator::Cast
            | Operator::Reverse
            | Operator::Transpose
            | Operator::ConstShape
            | Operator::Concat
            | Operator::Pad
            | Operator::Slice
            | Operator::Tile
            | Operator::Gather
            | Operator::Scatter => None,
        },
        DType::Bool | DType::I8 | DType::I32 | DType::Shape => None,
    }
}

/// The arguments of `operator` other than its first input whose type names
/// its mode as well, each read by [`extension_of_mode`] as the first input's
/// is: a convolution's `weight`, whose `i4_t` is EXT-INT4's mode.
pub const fn mode_arguments(operator: Operator) -> &'static [&'static str] {
    match operator {
        Operator::Conv2d
        | Operator::Conv3d
        | Operator::DepthwiseConv2d
        | Operator::TransposeConv2d => &["weight"],
        _ => &[],
    }
}

/// The extension a rounding mode requires, `None` for SINGLE_ROUND, which
/// PRO-INT holds.
pub const fn extension_of_rounding(mode: RoundingMode) -> Option<&'static str> {
    match mode {
        RoundingMode::SingleRound => None,
        RoundingMode::DoubleRound => Some("EXT-DOUBLEROUND"),
    }
}

/// RESCALE's rounding mode `name` names: `INEXACT_ROUND` is of
/// EXT-INEXACTROUND, an experimental extension.
pub fn rounding_mode(name: &str) -> Admission<RoundingMode> {
    match name {
        "SINGLE_ROUND" => Admission::Admitted(RoundingMode::SingleRound),
        "DOUBLE_ROUND" => Admission::Admitted(RoundingMode::DoubleRound),
        "INEXACT_ROUND" => Admission::Experimental("EXT-INEXACTROUND"),
        _ => Admission::Unknown,
    }
}

/// RESIZE's mode `name` names.
pub fn resize_mode(name: &str) -> Admission<ResizeMode> {
    match name {
        "NEAREST_NEIGHBOR" => Admission::Admitted(ResizeMode::NearestNeighbor),
        "BILINEAR" => Admission::Admitted(ResizeMode::Bilinear),
        _ => Admission::Unknown,
    }
}

/// What an argument of an operator is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// An input tensor, a value the graph computes or holds.
    Input,
    /// An input tensor PRO-INT makes a compile time constant: the output of a
    /// CONST.
    ConstantInput,
    /// An input of `shape_t` PRO-INT makes a compile time constant: the
    /// output of a CONST_SHAPE.
    ShapeInput,
    /// A list of input tensors (`tensor_list_t`), written as the list of the
    /// values it reads, `[a, b]`.
    InputList,
    /// An attribute, a value of its type written with the operator.
    Attribute(AttributeType),
}

/// The type of an attribute, as the operator's argument table states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AttributeType {
    /// `bool_t`.
    Bool,
    /// `i32_t`.
    I32,
    /// A value of the operator's `in_out_t`.
    InOut,
    /// `rounding_mode_t`, a name [`rounding_mode`] reads.
    RoundingMode,
    /// `resize_mode_t`, a name [`resize_mode`] reads.
    ResizeMode,
    /// A tensor of `i32_t` of rank 1, written as the list of its elements.
    I32List,
    /// The `values` of CONST and of CONST_SHAPE, a tensor of the output's
    /// type and shape.
    Values,
}

/// One argument of an operator: its name in the specification, its role,
/// and whether the argument table marks it optional, so that a graph may
/// leave it out and the operator reads the value the table gives in its
/// place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Argument {
    pub name: &'static str,
    pub role: Role,
    pub optional: bool,
}

const fn argument(name: &'static str, role: Role) -> Argument {
    Argument {
        name,
        role,
        optional: false,
    }
}

const fn input(name: &'static str) -> Argument {
    argument(name, Role::Input)
}

const fn constant_input(name: &'static str) -> Argument {
    argument(name, Role::ConstantInput)
}

const fn shape_input(name: &'static str) -> Argument {
    argument(name, Role::ShapeInput)
}

const fn attribute(name: &'static str, of: AttributeType) -> Argument {
    argument(name, Role::Attribute(of))
}

/// `argument`, which a graph may leave out.
const fn optional(argument: Argument) -> Argument {
    Argument {
        optional: true,
        ..argument
    }
}

const CONST_ARGUMENTS: [Argument; 1] = [attribute("values", AttributeType::Values)];
const UNARY_ARGUMENTS: [Argument; 1] = [input("input1")];
const BINARY_ARGUMENTS: [Argument; 2] = [input("input1"), input("input2")];
const ARITHMETIC_RIGHT_SHIFT_ARGUMENTS: [Argument; 3] = [
    input("input1"),
    input("input2"),
    attribute("round", AttributeType::Bool),
];
const MUL_ARGUMENTS: [Argument; 3] = [input("input1"), input("input2"), constant_input("shift")];
const NEGATE_ARGUMENTS: [Argument; 3] = [
    input("input1"),
    constant_input("input1_zp"),
    constant_input("output_zp"),
];
const SELECT_ARGUMENTS: [Argument; 3] = [input("input1"), input("input2"), input("input3")];
const CLAMP_ARGUMENTS: [Argument; 3] = [
    input("input"),
    attribute("min_val", AttributeType::InOut),
    attribute("max_val", AttributeType::InOut),
];
const MATMUL_ARGUMENTS: [Argument; 4] = [
    input("A"),
    input("B"),
    constant_input("A_zp"),
    constant_input("B_zp"),
];
const RESCALE_ARGUMENTS: [Argument; 10] = [
    input("input"),
    constant_input("multiplier"),
    constant_input("shift"),
    constant_input("input_zp"),
    constant_input("output_zp"),
    attribute("scale32", AttributeType::Bool),
    attribute("rounding_mode", AttributeType::RoundingMode),
    attribute("per_channel", AttributeType::Bool),
    attribute("input_unsigned", AttributeType::Bool),
    attribute("output_unsigned", AttributeType::Bool),
];
const AXIS_ARGUMENTS: [Argument; 2] = [input("input"), attribute("axis", AttributeType::I32)];
const TABLE_ARGUMENTS: [Argument; 2] = [input("input1"), constant_input("table")];
const REVERSE_ARGUMENTS: [Argument; 2] = [input("input1"), attribute("axis", AttributeType::I32)];
const TRANSPOSE_ARGUMENTS: [Argument; 2] =
    [input("input1"), attribute("perms", AttributeType::I32List)];
const CONCAT_ARGUMENTS: [Argument; 2] = [
    argument("input1", Role::InputList),
    attribute("axis", AttributeType::I32),
];
const PAD_ARGUMENTS: [Argument; 3] = [
    input("input1"),
    shape_input("padding"),
    constant_input("pad_const"),
];
const SLICE_ARGUMENTS: [Argument; 3] = [input("input1"), shape_input("start"), shape_input("size")];
const TILE_ARGUMENTS: [Argument; 2] = [input("input1"), shape_input("multiples")];
const GATHER_ARGUMENTS: [Argument; 3] = [
    input("values"),
    input("indices"),
    optional(constant_input("row_count")),
];
const SCATTER_ARGUMENTS: [Argument; 4] = [
    input("values_in"),
    input("indices"),
    input("input"),
    optional(constant_input("row_count")),
];
const AVG_POOL2D_ARGUMENTS: [Argument; 6] = [
    input("input"),
    constant_input("input_zp"),
    constant_input("output_zp"),
    attribute("kernel", AttributeType::I32List),
    attribute("stride", AttributeType::I32List),
    attribute("pad", AttributeType::I32List),
];
const MAX_POOL2D_ARGUMENTS: [Argument; 4] = [
    input("input"),
    attribute("kernel", AttributeType::I32List),
    attribute("stride", AttributeType::I32List),
    attribute("pad", AttributeType::I32List),
];
const CONVOLUTION_ARGUMENTS: [Argument; 8] = [
    input("input"),
    input("weight"),
    input("bias"),
    constant_input("input_zp"),
    constant_input("weight_zp"),
    attribute("pad", AttributeType::I32List),
    attribute("stride", AttributeType::I32List),
    attribute("dilation", AttributeType::I32List),
];
const TRANSPOSE_CONV2D_ARGUMENTS: [Argument; 7] = [
    input("input"),
    input("weight"),
    input("bias"),
    constant_input("input_zp"),
    constant_input("weight_zp"),
    attribute("out_pad", AttributeType::I32List),
    attribute("stride", AttributeType::I32List),
];
const RESIZE_ARGUMENTS: [Argument; 5] = [
    input("input"),
    shape_input("scale"),
    shape_input("offset"),
    shape_input("border"),
    attribute("mode", AttributeType::ResizeMode),
];
const CAST_ARGUMENTS: [Argument; 2] = [
    input("input"),
    attribute("input_unsigned", AttributeType::Bool),
];

impl Operator {
    /// The operator's arguments other than its output, in the order its
    /// argument table states them. The `values` of CONST and of CONST_SHAPE
    /// are their attribute; RESHAPE's
    /// `shape`, a `shape_t` compile time constant, is its output's shape; the
    /// `nan_mode` of CLAMP, ARGMAX, MAXIMUM, MINIMUM, REDUCE_MAX, REDUCE_MIN
    /// and MAX_POOL2D, which no integer type reads, is not one, nor is
    /// AVG_POOL2D's `acc_type`, which every mode of an integer type must
    /// write as INT32, the `acc_t` its table gives it, nor a convolution's
    /// `acc_type`, its mode's `acc_t`, or its `local_bound`, which bounds
    /// a floating-point error alone. GATHER's and SCATTER's `row_count` is
    /// optional, 1 where it is left out.
    pub const fn arguments(self) -> &'static [Argument] {
        match self {
            Operator::Const | Operator::ConstShape => &CONST_ARGUMENTS,
            Operator::Identity
            | Operator::Reshape
            | Operator::Abs
            | Operator::BitwiseNot
            | Operator::Clz
            | Operator::LogicalNot => &UNARY_ARGUMENTS,
            Operator::Add
            | Operator::BitwiseAnd
            | Operator::BitwiseOr
            | Operator::BitwiseXor
            | Operator::Intdiv
            | Operator::LogicalAnd
            | Operator::LogicalLeftShift
            | Operator::LogicalRightShift
            | Operator::LogicalOr
            | Operator::LogicalXor
            | Operator::Maximum
            | Operator::Minimum
            | Operator::Sub
            | Operator::Equal
            | Operator::Greater
            | Operator::GreaterEqual => &BINARY_ARGUMENTS,
            Operator::ArithmeticRightShift => &ARITHMETIC_RIGHT_SHIFT_ARGUMENTS,
            Operator::Mul => &MUL_ARGUMENTS,
            Operator::Negate => &NEGATE_ARGUMENTS,
            Operator::Select => &SELECT_ARGUMENTS,
            Operator::Clamp => &CLAMP_ARGUMENTS,
            Operator::Matmul => &MATMUL_ARGUMENTS,
            Operator::Rescale => &RESCALE_ARGUMENTS,
            Operator::Argmax
            | Operator::ReduceAll
            | Operator::ReduceAny
            | Operator::ReduceMax
            | Operator::ReduceMin
            | Operator::ReduceSum => &AXIS_ARGUMENTS,
            Operator::Cast => &CAST_ARGUMENTS,
            Operator::Table => &TABLE_ARGUMENTS,
            Operator::Reverse => &REVERSE_ARGUMENTS,
            Operator::Transpose => &TRANSPOSE_ARGUMENTS,
            Operator::Concat => &CONCAT_ARGUMENTS,
            Operator::Pad => &PAD_ARGUMENTS,
            Operator::Slice => &SLICE_ARGUMENTS,
            Operator::Tile => &TILE_ARGUMENTS,
            Operator::Gather => &GATHER_ARGUMENTS,
            Operator::Scatter => &SCATTER_ARGUMENTS,
            Operator::AvgPool2d => &AVG_POOL2D_ARGUMENTS,
            Operator::MaxPool2d => &MAX_POOL2D_ARGUMENTS,
            Operator::Conv2d | Operator::Conv3d | Operator::DepthwiseConv2d => {
                &CONVOLUTION_ARGUMENTS
            }
            Operator::TransposeConv2d => &TRANSPOSE_CONV2D_ARGUMENTS,
            Operator::Resize => &RESIZE_ARGUMENTS,
        }
    }
}
