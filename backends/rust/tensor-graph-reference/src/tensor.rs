// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A tensor of an integer type, its shape, and the conditions that make an
//! operator's arguments invalid or its result unpredictable.
//!
//! §tosa-1.10: the number formats, each type's least and most value.
//! §tosa-4.6.6: the broadcast helpers, the shape two operands broadcast to and
//! the index of an operand an output index reads.

use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

/// The most dimensions a tensor has at the level "No level" (`MAX_RANK`).
pub const MAX_RANK: usize = 32;

/// A data type the admitted operators read or write: `bool_t`, the
/// signless integers `i4_t` (EXT-INT4), `i8_t`, `i16_t`, `i32_t` and `i48_t`
/// (EXT-INT16), and `shape_t`, a list of `tensor_size_t`, a shape or the
/// coordinates of an element (§tosa-1.12.1), held as a tensor of rank 1 whose
/// elements are the list's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DType {
    Bool,
    I4,
    I8,
    I16,
    I32,
    I48,
    Shape,
}

impl DType {
    /// The number of bits of the type; one for `bool_t`, whose values are 0
    /// and 1.
    pub const fn width(self) -> u32 {
        match self {
            DType::Bool => 1,
            DType::I4 => 4,
            DType::I8 => 8,
            DType::I16 => 16,
            DType::I32 => 32,
            DType::I48 => 48,
            DType::Shape => 64,
        }
    }

    /// The least value of the type read signed (`minimum_s`). `int4_t`'s is
    /// -7: the format leaves -8 out, so its range is symmetric about zero.
    pub const fn minimum_s(self) -> i64 {
        match self {
            DType::Bool => 0,
            DType::I4 => -7,
            DType::I8 => -128,
            DType::I16 => -32768,
            DType::I32 => i32::MIN as i64,
            DType::I48 => -(1 << 47),
            DType::Shape => i64::MIN,
        }
    }

    /// The most value of the type read signed (`maximum_s`).
    pub const fn maximum_s(self) -> i64 {
        match self {
            DType::Bool => 1,
            DType::I4 => 7,
            DType::I8 => 127,
            DType::I16 => 32767,
            DType::I32 => i32::MAX as i64,
            DType::I48 => (1 << 47) - 1,
            DType::Shape => i64::MAX,
        }
    }

    /// The most value of the type read unsigned (`maximum_u`), all of its
    /// bits set. `tensor_size_t`, the element of a `shape_t`, is signed and
    /// of 64 bits, whose every bit set no `i64` holds; no operator reads it
    /// unsigned, and its most value read signed is given.
    pub const fn maximum_u(self) -> i64 {
        match self {
            DType::Shape => i64::MAX,
            _ => (1i64 << self.width()) - 1,
        }
    }

    /// Whether `value` is a value of the type read signed.
    pub fn holds(self, value: i64) -> bool {
        (self.minimum_s()..=self.maximum_s()).contains(&value)
    }

    /// The type's name in the specification.
    pub const fn name(self) -> &'static str {
        match self {
            DType::Bool => "bool_t",
            DType::I4 => "i4_t",
            DType::I8 => "i8_t",
            DType::I16 => "i16_t",
            DType::I32 => "i32_t",
            DType::I48 => "i48_t",
            DType::Shape => "shape_t",
        }
    }

    /// The number of bytes an element of the type takes where a tensor is
    /// written as bytes ([`Tensor::from_bytes`]); `i4_t` takes half of one.
    const fn bytes_per_element(self) -> usize {
        match self {
            DType::Bool | DType::I4 | DType::I8 => 1,
            DType::I16 => 2,
            DType::I32 => 4,
            DType::I48 => 6,
            DType::Shape => 8,
        }
    }
}

/// The kind of condition that does not hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clause {
    /// An argument whose type, shape or rank the operator's argument table and
    /// its supported data types do not admit: the graph is not valid.
    Signature,
    /// An `ERROR_IF` of the operation function holds: the graph is not valid.
    ErrorIf,
    /// A `LEVEL_CHECK` fails at the level "No level": the graph is not valid
    /// at the level.
    LevelCheck,
    /// A `REQUIRE` fails: the result is unpredictable.
    Require,
}

/// An operator of the admitted set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operator {
    Const,
    Identity,
    Reshape,
    Add,
    Clamp,
    Matmul,
    Rescale,
    Argmax,
    ArithmeticRightShift,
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
    Mul,
    Sub,
    Abs,
    BitwiseNot,
    Clz,
    LogicalNot,
    Negate,
    Select,
    Equal,
    Greater,
    GreaterEqual,
    ReduceAll,
    ReduceAny,
    ReduceMax,
    ReduceMin,
    ReduceSum,
    Cast,
    Table,
    Reverse,
    Transpose,
    ConstShape,
    Concat,
    Pad,
    Slice,
    Tile,
    Gather,
    Scatter,
    AvgPool2d,
    MaxPool2d,
    Conv2d,
    Conv3d,
    DepthwiseConv2d,
    TransposeConv2d,
    Resize,
}

impl Operator {
    /// The operator's name in the specification.
    pub const fn name(self) -> &'static str {
        match self {
            Operator::Const => "CONST",
            Operator::Identity => "IDENTITY",
            Operator::Reshape => "RESHAPE",
            Operator::Add => "ADD",
            Operator::Clamp => "CLAMP",
            Operator::Matmul => "MATMUL",
            Operator::Rescale => "RESCALE",
            Operator::Argmax => "ARGMAX",
            Operator::ArithmeticRightShift => "ARITHMETIC_RIGHT_SHIFT",
            Operator::BitwiseAnd => "BITWISE_AND",
            Operator::BitwiseOr => "BITWISE_OR",
            Operator::BitwiseXor => "BITWISE_XOR",
            Operator::Intdiv => "INTDIV",
            Operator::LogicalAnd => "LOGICAL_AND",
            Operator::LogicalLeftShift => "LOGICAL_LEFT_SHIFT",
            Operator::LogicalRightShift => "LOGICAL_RIGHT_SHIFT",
            Operator::LogicalOr => "LOGICAL_OR",
            Operator::LogicalXor => "LOGICAL_XOR",
            Operator::Maximum => "MAXIMUM",
            Operator::Minimum => "MINIMUM",
            Operator::Mul => "MUL",
            Operator::Sub => "SUB",
            Operator::Abs => "ABS",
            Operator::BitwiseNot => "BITWISE_NOT",
            Operator::Clz => "CLZ",
            Operator::LogicalNot => "LOGICAL_NOT",
            Operator::Negate => "NEGATE",
            Operator::Select => "SELECT",
            Operator::Equal => "EQUAL",
            Operator::Greater => "GREATER",
            Operator::GreaterEqual => "GREATER_EQUAL",
            Operator::ReduceAll => "REDUCE_ALL",
            Operator::ReduceAny => "REDUCE_ANY",
            Operator::ReduceMax => "REDUCE_MAX",
            Operator::ReduceMin => "REDUCE_MIN",
            Operator::ReduceSum => "REDUCE_SUM",
            Operator::Cast => "CAST",
            Operator::Table => "TABLE",
            Operator::Reverse => "REVERSE",
            Operator::Transpose => "TRANSPOSE",
            Operator::ConstShape => "CONST_SHAPE",
            Operator::Concat => "CONCAT",
            Operator::Pad => "PAD",
            Operator::Slice => "SLICE",
            Operator::Tile => "TILE",
            Operator::Gather => "GATHER",
            Operator::Scatter => "SCATTER",
            Operator::AvgPool2d => "AVG_POOL2D",
            Operator::MaxPool2d => "MAX_POOL2D",
            Operator::Conv2d => "CONV2D",
            Operator::Conv3d => "CONV3D",
            Operator::DepthwiseConv2d => "DEPTHWISE_CONV2D",
            Operator::TransposeConv2d => "TRANSPOSE_CONV2D",
            Operator::Resize => "RESIZE",
        }
    }
}

/// A condition of the specification that does not hold: the operator it is
/// of (none for a tensor built outside any operator), its kind, and the
/// condition as the specification writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Invalid {
    pub operator: Option<Operator>,
    pub clause: Clause,
    pub condition: &'static str,
}

impl Invalid {
    pub(crate) const fn of(operator: Operator, clause: Clause, condition: &'static str) -> Invalid {
        Invalid {
            operator: Some(operator),
            clause,
            condition,
        }
    }

    /// Whether the condition makes the result unpredictable (a `REQUIRE`)
    /// rather than the graph invalid.
    pub const fn is_unpredictable(&self) -> bool {
        matches!(self.clause, Clause::Require)
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let clause = match self.clause {
            Clause::Signature => "the argument table",
            Clause::ErrorIf => "ERROR_IF",
            Clause::LevelCheck => "LEVEL_CHECK",
            Clause::Require => "REQUIRE",
        };
        match self.operator {
            Some(operator) => write!(f, "{}: {clause}: {}", operator.name(), self.condition),
            None => write!(f, "{clause}: {}", self.condition),
        }
    }
}

/// A tensor: its data type, its static shape and its elements in row-major
/// order, each the signed reading of its bits.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tensor {
    dtype: DType,
    shape: Vec<usize>,
    values: Vec<i64>,
}

impl Tensor {
    /// The tensor of `dtype` and `shape` whose elements, in row-major order,
    /// are `values`. Refused where the shape has more elements than the level
    /// admits, where `values` is not `tensor_size(shape)` long, or where an
    /// element is not a value of the type (a `bool_t` is 0 or 1).
    pub fn new(dtype: DType, shape: &[usize], values: Vec<i64>) -> Result<Tensor, Invalid> {
        let refused = |clause, condition| Invalid {
            operator: None,
            clause,
            condition,
        };
        let Some(size) = tensor_size(shape) else {
            return Err(refused(
                Clause::LevelCheck,
                "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
            ));
        };
        if values.len() != size {
            return Err(refused(
                Clause::Signature,
                "tensor_size(shape) values are given",
            ));
        }
        if !values.iter().all(|&value| dtype.holds(value)) {
            return Err(refused(
                Clause::Signature,
                "each value is a value of the data type",
            ));
        }
        Ok(Tensor {
            dtype,
            shape: shape.to_vec(),
            values,
        })
    }

    /// A tensor an operator computed, whose elements are values of `dtype`
    /// and `tensor_size(shape)` in number by the operator's own reading.
    pub(crate) fn computed(dtype: DType, shape: Vec<usize>, values: Vec<i64>) -> Tensor {
        Tensor {
            dtype,
            shape,
            values,
        }
    }

    pub fn dtype(&self) -> DType {
        self.dtype
    }

    pub fn shape(&self) -> &[usize] {
        &self.shape
    }

    pub fn rank(&self) -> usize {
        self.shape.len()
    }

    /// The elements in row-major order.
    pub fn values(&self) -> &[i64] {
        &self.values
    }

    /// The tensor of `dtype` and `shape` written as `bytes`: its elements in
    /// row-major order, the linear packed layout of §tosa-1.12.2, each the
    /// little-endian two's complement of its bits in as many bytes as its
    /// width takes; a `bool_t` is one byte, 0 or 1, and two `i4_t` share a
    /// byte, the first in its low four bits, the high four bits of a last odd
    /// one 0. Refused as [`Self::new`] refuses its values, and where `bytes`
    /// is not the length the type and the shape take.
    pub fn from_bytes(dtype: DType, shape: &[usize], bytes: &[u8]) -> Result<Tensor, Invalid> {
        let refused = |clause, condition| Invalid {
            operator: None,
            clause,
            condition,
        };
        let Some(size) = tensor_size(shape) else {
            return Err(refused(
                Clause::LevelCheck,
                "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
            ));
        };
        let length = match dtype {
            DType::I4 => size.div_ceil(2),
            _ => match size.checked_mul(dtype.bytes_per_element()) {
                Some(length) => length,
                None => {
                    return Err(refused(
                        Clause::LevelCheck,
                        "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
                    ))
                }
            },
        };
        if bytes.len() != length {
            return Err(refused(
                Clause::Signature,
                "the bytes are as many as the type and the shape take",
            ));
        }
        let values: Vec<i64> = match dtype {
            DType::I4 => {
                if size % 2 == 1 && bytes[length - 1] >> 4 != 0 {
                    return Err(refused(
                        Clause::Signature,
                        "the four bits after the last i4_t are 0",
                    ));
                }
                (0..size)
                    .map(|at| {
                        let nibble = i64::from((bytes[at / 2] >> (4 * (at % 2))) & 0x0f);
                        if nibble >= 8 {
                            nibble - 16
                        } else {
                            nibble
                        }
                    })
                    .collect()
            }
            DType::Bool => bytes.iter().map(|&byte| i64::from(byte)).collect(),
            _ => {
                let width = dtype.bytes_per_element();
                bytes
                    .chunks_exact(width)
                    .map(|element| {
                        let mut wide = [0u8; 8];
                        wide[..width].copy_from_slice(element);
                        if element[width - 1] & 0x80 != 0 {
                            wide[width..].fill(0xff);
                        }
                        i64::from_le_bytes(wide)
                    })
                    .collect()
            }
        };
        Tensor::new(dtype, shape, values)
    }

    /// The type of the tensor: its data type and its shape.
    pub fn tensor_type(&self) -> TensorType<'_> {
        TensorType {
            dtype: self.dtype,
            shape: &self.shape,
        }
    }

    /// The one element of a tensor of shape `[1]` of `dtype` (a zero point),
    /// or `None` for any other tensor.
    pub(crate) fn scalar_of(&self, dtype: DType) -> Option<i64> {
        if self.dtype == dtype && self.shape.len() == 1 && self.shape[0] == 1 {
            Some(self.values[0])
        } else {
            None
        }
    }
}

/// The type of a tensor, what a graph declares of a value before any of it is
/// computed: its data type and its static shape. An operator's check reads
/// its arguments' types and the values of its compile time constants alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TensorType<'a> {
    pub dtype: DType,
    pub shape: &'a [usize],
}

/// The number of elements of a tensor of `shape`, or `None` where it is not
/// below `1 << MAX_LOG2_SIZE` (63 at the level "No level") or not a `usize`.
pub fn tensor_size(shape: &[usize]) -> Option<usize> {
    let mut size: u64 = 1;
    for &extent in shape {
        size = size.checked_mul(u64::try_from(extent).ok()?)?;
    }
    if size >= 1u64 << 63 {
        return None;
    }
    usize::try_from(size).ok()
}

/// The place in row-major order of the element at `index` of a tensor of
/// `shape` (`tensor_index_to_offset`).
pub(crate) fn offset_of(shape: &[usize], index: &[usize]) -> usize {
    index
        .iter()
        .zip(shape)
        .fold(0, |offset, (&at, &extent)| offset * extent + at)
}

/// The index of the element at `offset` in row-major order of a tensor of
/// `shape` (`tensor_offset_to_index`); `offset` is below its size, so no
/// extent is zero.
pub(crate) fn index_of(shape: &[usize], offset: usize) -> Vec<usize> {
    let mut index = vec![0; shape.len()];
    let mut rest = offset;
    for (at, &extent) in index.iter_mut().zip(shape).rev() {
        *at = rest % extent;
        rest /= extent;
    }
    index
}

/// The shape two operands of equal rank broadcast to (`broadcast_shape`).
pub(crate) fn broadcast_shape(
    operator: Operator,
    shape1: &[usize],
    shape2: &[usize],
) -> Result<Vec<usize>, Invalid> {
    if shape1.len() != shape2.len() {
        return Err(Invalid::of(
            operator,
            Clause::ErrorIf,
            "rank(shape1) != rank(shape2)",
        ));
    }
    let mut shape = shape1.to_vec();
    for (extent, &other) in shape.iter_mut().zip(shape2) {
        if *extent == 1 {
            *extent = other;
        } else if other != 1 && other != *extent {
            return Err(Invalid::of(
                operator,
                Clause::ErrorIf,
                "shape2[i] != 1 && shape2[i] != shape[i]",
            ));
        }
    }
    Ok(shape)
}

/// The index of the operand of `in_shape` that the element at `index` of the
/// output of `out_shape` reads: index 0 along each axis the operand is
/// broadcast on (`apply_broadcast`).
pub(crate) fn apply_broadcast(
    operator: Operator,
    out_shape: &[usize],
    in_shape: &[usize],
    index: &[usize],
) -> Result<Vec<usize>, Invalid> {
    if out_shape.len() != in_shape.len() {
        return Err(Invalid::of(
            operator,
            Clause::ErrorIf,
            "rank(out_shape) != rank(in_shape)",
        ));
    }
    if out_shape.len() != index.len() {
        return Err(Invalid::of(
            operator,
            Clause::ErrorIf,
            "rank(out_shape) != rank(index)",
        ));
    }
    let mut read = index.to_vec();
    for ((at, &out_extent), &in_extent) in read.iter_mut().zip(out_shape).zip(in_shape) {
        if out_extent != in_extent {
            if in_extent != 1 {
                return Err(Invalid::of(operator, Clause::ErrorIf, "in_shape[i] != 1"));
            }
            *at = 0;
        }
    }
    Ok(read)
}

/// The batch dimensions of a MATMUL operand right-aligned in
/// `output_batch_rank` dimensions, a missing leading one of extent 1
/// (`right_align_matmul_batch_shape`).
pub(crate) fn right_align_matmul_batch_shape(
    operator: Operator,
    shape: &[usize],
    output_batch_rank: usize,
) -> Result<Vec<usize>, Invalid> {
    if shape.len() < 2 {
        return Err(Invalid::of(operator, Clause::ErrorIf, "rank(shape) < 2"));
    }
    let batch_rank = shape.len() - 2;
    if output_batch_rank < batch_rank {
        return Err(Invalid::of(
            operator,
            Clause::ErrorIf,
            "output_batch_rank < batch_rank",
        ));
    }
    let mut batch_shape = vec![1; output_batch_rank];
    batch_shape[output_batch_rank - batch_rank..].copy_from_slice(&shape[..batch_rank]);
    Ok(batch_shape)
}

/// The batch dimensions two MATMUL operands broadcast to, the two innermost
/// left out (`broadcast_matmul_batch_shape`).
pub(crate) fn broadcast_matmul_batch_shape(
    operator: Operator,
    shape1: &[usize],
    shape2: &[usize],
) -> Result<Vec<usize>, Invalid> {
    if shape1.len() < 2 {
        return Err(Invalid::of(operator, Clause::ErrorIf, "rank(shape1) < 2"));
    }
    if shape2.len() < 2 {
        return Err(Invalid::of(operator, Clause::ErrorIf, "rank(shape2) < 2"));
    }
    let output_batch_rank = (shape1.len() - 2).max(shape2.len() - 2);
    let batch_shape1 = right_align_matmul_batch_shape(operator, shape1, output_batch_rank)?;
    let batch_shape2 = right_align_matmul_batch_shape(operator, shape2, output_batch_rank)?;
    broadcast_shape(operator, &batch_shape1, &batch_shape2)
}
