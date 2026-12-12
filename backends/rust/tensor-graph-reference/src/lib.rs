// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reference evaluator of a tensor graph (docs/adr/0177, D9): the
//! operators of TOSA 1.1.0's integer profile, PRO-INT, and of its Complete
//! extensions EXT-INT16, EXT-INT4 and EXT-DOUBLEROUND, computed as the
//! operation functions of the specification define them, at the level "No
//! level" (D2).
//!
//! - [`Tensor`] holds a value of one of the integer types and its static
//!   shape; [`DType`] names the types the admitted operators read and write.
//! - [`admission`] reads a name of the specification, a data type, an
//!   operator, a profile, an extension, a rounding mode or a resize mode, as
//!   a tensor graph admits it, and states each operator's arguments.
//! - [`bounds`] holds every value a graph computes to an interval over its
//!   inputs' domain, operator by operator, and names each `REQUIRE` it does
//!   not show to hold for every input: what a graph is refused for as
//!   possibly unpredictable when it is read.
//! - Each operator's check (`check_matmul`, ...) reads its arguments' types,
//!   its attributes and its compile time constants, never an element of a
//!   variable input: what a graph is refused for when it is read.
//! - Each operator is a function of its inputs and attributes. It returns the
//!   output, or the condition of the specification that does not hold
//!   ([`Invalid`]): an argument the operator's table does not admit
//!   ([`Clause::Signature`]), an `ERROR_IF` that holds ([`Clause::ErrorIf`]) or a
//!   `LEVEL_CHECK` that fails ([`Clause::LevelCheck`]), each of which makes the
//!   graph invalid, or a `REQUIRE` that fails ([`Clause::Require`]), which
//!   makes the result unpredictable. A document whose graph can reach either is
//!   refused (D2, `tensor-graph/unpredictable-reachable`); this evaluator names
//!   the condition for one input.
//! - The operators are the first set of D4, what a quantized multilayer
//!   perceptron needs: [`constant`], [`identity`], [`reshape`], [`add`],
//!   [`clamp`], [`matmul`], [`rescale`] and [`argmax`]; and the elementwise
//!   operators of the profile, each computed by [`elementwise`] as
//!   [`Elementwise`] names it, ADD among them; the reductions, each computed
//!   by [`reduce`] as [`Reduction`] names it; [`cast`]; [`table`]; and
//!   the data layout operators [`concat()`], [`pad`], [`reverse`], [`slice()`],
//!   [`tile`] and [`transpose`], whose `shape_t` arguments are the outputs of a
//!   CONST_SHAPE ([`check_const_shape`]); [`gather`] and [`scatter`]; and
//!   the pooling operators [`avg_pool2d`] and [`max_pool2d`], over the
//!   [`Window`] their attributes give; and the convolutions CONV2D,
//!   CONV3D, DEPTHWISE_CONV2D and TRANSPOSE_CONV2D, each computed by
//!   [`convolution`] over the window [`Convolve`] gives; and [`resize`],
//!   in the [`ResizeMode`] its `mode` names. With RESIZE every operator
//!   PRO-INT defines is here but CUSTOM, whose operation the specification
//!   leaves to an implementation; an experimental extension's is not (D4).
//!
//! An element is held as an `i64`, the signed (two's complement) reading of
//! its bits, as the specification reads a signless integer unless an operator
//! says otherwise; an operator that reads a value unsigned (RESCALE's
//! `input_unsigned` and `output_unsigned`) zero-extends those bits, so an
//! unsigned 8-bit 255 is held as -1.
//!
//! `no_std`, with `alloc` for the elements, and no dependency.

#![no_std]

extern crate alloc;

pub mod admission;
mod arith;
pub mod bounds;
mod cast;
mod conv;
mod elementwise;
mod layout;
mod ops;
mod pool;
mod reduce;
mod resize;
mod scatter_gather;
mod table;
mod tensor;

pub use cast::{cast, check_cast};
pub use conv::{check_convolution, convolution, Convolve};
pub use elementwise::{check_elementwise, elementwise, Elementwise};
pub use layout::{
    check_concat, check_pad, check_reverse, check_slice, check_tile, check_transpose, concat, pad,
    reverse, slice, tile, transpose,
};
pub use ops::{
    add, argmax, check_add, check_argmax, check_clamp, check_const_shape, check_constant,
    check_identity, check_matmul, check_rescale, check_reshape, clamp, constant, identity, matmul,
    rescale, reshape, Rescale, RoundingMode,
};
pub use pool::{
    avg_pool2d, check_avg_pool2d, check_max_pool2d, max_pool2d, reciprocal_scale, Window,
};
pub use reduce::{check_reduce, reduce, Reduction};
pub use resize::{check_resize, resize, ResizeMode};
pub use scatter_gather::{check_gather, check_scatter, gather, scatter};
pub use table::{check_table, table};
pub use tensor::{tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType, MAX_RANK};
