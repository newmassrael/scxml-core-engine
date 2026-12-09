// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The data layout operators of TOSA 1.1.0 that move the elements of one
//! tensor without converting them, each output element the input's element
//! at the index its own index reads.
//!
//! §tosa-2.10.1: CONCAT, the inputs of a list one after the other along
//! `axis`.
//! §tosa-2.10.2: PAD, the input with `pad_const` before and after it along
//! each dimension, as many elements as `padding` says.
//! §tosa-2.10.4: REVERSE, the input with its elements reversed along `axis`.
//! §tosa-2.10.5: SLICE, the block of the input that begins at `start` and is
//! of the extents `size` gives.
//! §tosa-2.10.6: TILE, the input repeated `multiples` times along each
//! dimension.
//! §tosa-2.10.7: TRANSPOSE, the input with its dimensions permuted, the
//! output's dimension `i` the input's dimension `perms[i]`.
//!
//! The `shape_t` arguments of PAD, SLICE and TILE are compile time
//! constants, so their checks read their values.

use alloc::vec;
use alloc::vec::Vec;

use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
    MAX_RANK,
};

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

fn error_if(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::ErrorIf, condition)
}

fn level_check(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::LevelCheck, condition)
}

/// The conditions every one of these operators states on its types:
/// `in_out_t` one of PRO-INT's modes of them, `bool_t`, `i8_t`, `i16_t` or
/// `i32_t`, the output of the input's type, and an input of rank 1 or more.
fn plan_types(
    operator: Operator,
    input1: TensorType<'_>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let in_out_t = input1.dtype;
    if !matches!(in_out_t, DType::Bool | DType::I8 | DType::I16 | DType::I32)
        || output.dtype != in_out_t
    {
        return Err(signature(
            operator,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, the output's as the input's",
        ));
    }
    if input1.shape.is_empty() {
        return Err(signature(operator, "input1 is of rank 1 to MAX_RANK"));
    }
    Ok(())
}

/// REVERSE's conditions, in the order the specification states them, and the
/// axis they admit: its types, an output of the input's shape, the rank at
/// the level, `axis` one of its dimensions, and the number of elements at
/// the level.
pub(crate) fn plan_reverse(
    input1: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<usize, Invalid> {
    let operator = Operator::Reverse;
    plan_types(operator, input1, output)?;
    if output.shape != input1.shape {
        return Err(signature(operator, "output is of the shape of input1"));
    }
    let shape = output.shape;
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    let axis = match usize::try_from(axis) {
        Ok(axis) if axis < shape.len() => axis,
        _ => return Err(error_if(operator, "axis < 0 || axis >= rank(shape)")),
    };
    if tensor_size(shape).is_none() {
        return Err(level_check(
            operator,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(axis)
}

/// REVERSE's check: its types, its shapes and its `axis`.
pub fn check_reverse(
    input1: TensorType<'_>,
    axis: i32,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_reverse(input1, axis, output).map(|_| ())
}

/// REVERSE of `input1` along `axis`, or the condition that does not hold.
pub fn reverse(input1: &Tensor, axis: i32) -> Result<Tensor, Invalid> {
    let shape = input1.shape();
    let axis = plan_reverse(input1.tensor_type(), axis, input1.tensor_type())?;
    let size = tensor_size(shape).unwrap_or(0);
    let values = (0..size)
        .map(|offset| {
            let mut index = index_of(shape, offset);
            index[axis] = shape[axis] - 1 - index[axis];
            input1.values()[offset_of(shape, &index)]
        })
        .collect();
    Ok(Tensor::computed(input1.dtype(), shape.to_vec(), values))
}

/// TRANSPOSE's conditions, in the order the specification states them, and
/// the permutation they admit: its types, `perms` of the input's rank, the
/// output's rank at the level and the input's, the output's number of
/// elements the input's, each of `perms` a dimension of the input named
/// once, the output's dimension `i` the input's dimension `perms[i]`, and
/// the number of elements at the level.
pub(crate) fn plan_transpose(
    input1: TensorType<'_>,
    perms: &[i32],
    output: TensorType<'_>,
) -> Result<Vec<usize>, Invalid> {
    let operator = Operator::Transpose;
    plan_types(operator, input1, output)?;
    let (shape1, shape) = (input1.shape, output.shape);
    if perms.len() != shape1.len() {
        return Err(signature(operator, "perms is of length rank(shape1)"));
    }
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    if shape1.len() != shape.len() {
        return Err(error_if(operator, "rank(shape1) != rank(shape)"));
    }
    if tensor_size(shape1) != tensor_size(shape) {
        return Err(error_if(
            operator,
            "tensor_size(shape1) != tensor_size(shape)",
        ));
    }
    let mut used = vec![false; shape1.len()];
    let mut permutation = Vec::with_capacity(perms.len());
    for &index in perms {
        let Ok(index) = usize::try_from(index) else {
            return Err(error_if(operator, "index < 0"));
        };
        if index >= shape1.len() {
            return Err(error_if(operator, "index >= rank(shape1)"));
        }
        if used[index] {
            return Err(error_if(operator, "indexes_used[index] == true"));
        }
        used[index] = true;
        permutation.push(index);
    }
    if permutation
        .iter()
        .zip(shape)
        .any(|(&from, &extent)| shape1[from] != extent)
    {
        return Err(error_if(operator, "shape1[perms[i]] != shape[i]"));
    }
    if tensor_size(shape).is_none() {
        return Err(level_check(
            operator,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(permutation)
}

/// TRANSPOSE's check: its types, its shapes and `perms`.
pub fn check_transpose(
    input1: TensorType<'_>,
    perms: &[i32],
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_transpose(input1, perms, output).map(|_| ())
}

/// TRANSPOSE of `input1` by `perms` into `shape`, or the condition that does
/// not hold.
pub fn transpose(input1: &Tensor, perms: &[i32], shape: &[usize]) -> Result<Tensor, Invalid> {
    let in_out_t = input1.dtype();
    let permutation = plan_transpose(
        input1.tensor_type(),
        perms,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input1.shape();
    let size = tensor_size(shape).unwrap_or(0);
    let values = (0..size)
        .map(|offset| {
            let index = index_of(shape, offset);
            let mut read = vec![0; shape1.len()];
            for (&from, &at) in permutation.iter().zip(&index) {
                read[from] = at;
            }
            input1.values()[offset_of(shape1, &read)]
        })
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}

/// The most tensors of a list at the level "No level"
/// (`MAX_TENSOR_LIST_SIZE`).
const MAX_TENSOR_LIST_SIZE: usize = 256;

/// The elements of the `shape_t` argument `list` of `operator`, refused by
/// `condition` where it is of another type.
fn shape_list<'t>(
    operator: Operator,
    list: &'t Tensor,
    condition: &'static str,
) -> Result<&'t [i64], Invalid> {
    if list.dtype() != DType::Shape || list.rank() != 1 {
        return Err(signature(operator, condition));
    }
    Ok(list.values())
}

/// The output's rank at the level, and the input's.
fn same_rank(operator: Operator, shape1: &[usize], shape: &[usize]) -> Result<(), Invalid> {
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    if shape1.len() != shape.len() {
        return Err(error_if(operator, "rank(shape1) != rank(shape)"));
    }
    Ok(())
}

/// The output's number of elements at the level.
fn size_at_level(operator: Operator, shape: &[usize]) -> Result<usize, Invalid> {
    tensor_size(shape)
        .ok_or_else(|| level_check(operator, "tensor_size(shape) < (1 << MAX_LOG2_SIZE)"))
}

/// SLICE's conditions, in the order the specification states them, and the
/// coordinates of the block's first element they admit: its types, `start`
/// and `size` each a `shape_t` of the input's rank, the output's rank at the
/// level and the input's, each coordinate at least 0, each extent at least 1,
/// the block inside the input and of the output's extents, and the number of
/// elements at the level.
pub(crate) fn plan_slice(
    input1: TensorType<'_>,
    start: &Tensor,
    size: &Tensor,
    output: TensorType<'_>,
) -> Result<Vec<usize>, Invalid> {
    let operator = Operator::Slice;
    plan_types(operator, input1, output)?;
    let start = shape_list(operator, start, "start is shape_t")?;
    let size = shape_list(operator, size, "size is shape_t")?;
    let (shape1, shape) = (input1.shape, output.shape);
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    if shape1.len() != start.len() || shape1.len() != size.len() {
        return Err(error_if(
            operator,
            "rank(shape1) != length(start) || rank(shape1) != length(size)",
        ));
    }
    if shape1.len() != shape.len() {
        return Err(error_if(operator, "rank(shape1) != rank(shape)"));
    }
    let mut first = Vec::with_capacity(shape1.len());
    for (((&at, &extent), &input_extent), &output_extent) in
        start.iter().zip(size).zip(shape1).zip(shape)
    {
        if at < 0 {
            return Err(error_if(operator, "start[index] < 0"));
        }
        if extent <= 0 {
            return Err(error_if(operator, "size[index] <= 0"));
        }
        if i128::from(at) + i128::from(extent) > input_extent as i128 {
            return Err(error_if(
                operator,
                "start[index] + size[index] > shape1[index]",
            ));
        }
        if output_extent as i128 != i128::from(extent) {
            return Err(error_if(operator, "shape[index] != size[index]"));
        }
        first.push(usize::try_from(at).expect("a coordinate inside the input"));
    }
    size_at_level(operator, shape)?;
    Ok(first)
}

/// SLICE's check: its types, its shapes, `start` and `size`.
pub fn check_slice(
    input1: TensorType<'_>,
    start: &Tensor,
    size: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_slice(input1, start, size, output).map(|_| ())
}

/// SLICE of `input1` at `start` of the extents `size`, into `shape`, or the
/// condition that does not hold.
pub fn slice(
    input1: &Tensor,
    start: &Tensor,
    size: &Tensor,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let in_out_t = input1.dtype();
    let first = plan_slice(
        input1.tensor_type(),
        start,
        size,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input1.shape();
    let values = (0..tensor_size(shape).unwrap_or(0))
        .map(|offset| {
            let mut index = index_of(shape, offset);
            for (at, &from) in index.iter_mut().zip(&first) {
                *at += from;
            }
            input1.values()[offset_of(shape1, &index)]
        })
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}

/// What PAD's check admits: the number of padding elements before the input
/// along each dimension, and the value of a padding element.
pub(crate) struct PadPlan {
    pub(crate) before: Vec<usize>,
    pub(crate) pad: i64,
}

/// PAD's conditions, in the order the specification states them: its types,
/// `padding` a `shape_t` of two values for each dimension of the input,
/// `pad_const` one value of `in_out_t`, the output's rank at the level and
/// the input's, each padding at least 0, each extent of the output the
/// input's with its padding, and the number of elements at the level.
pub(crate) fn plan_pad(
    input1: TensorType<'_>,
    padding: &Tensor,
    pad_const: &Tensor,
    output: TensorType<'_>,
) -> Result<PadPlan, Invalid> {
    let operator = Operator::Pad;
    plan_types(operator, input1, output)?;
    let (shape1, shape) = (input1.shape, output.shape);
    let padding = shape_list(
        operator,
        padding,
        "padding is shape_t of length 2 * rank(shape1)",
    )?;
    if padding.len() != 2 * shape1.len() {
        return Err(signature(
            operator,
            "padding is shape_t of length 2 * rank(shape1)",
        ));
    }
    let Some(pad) = pad_const.scalar_of(input1.dtype) else {
        return Err(signature(operator, "pad_const is one value of in_out_t"));
    };
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    if shape.len() != shape1.len() {
        return Err(error_if(operator, "rank(shape) != rank(shape1)"));
    }
    let mut before = Vec::with_capacity(shape.len());
    for ((pair, &input_extent), &output_extent) in padding.chunks_exact(2).zip(shape1).zip(shape) {
        let (lead, trail) = (pair[0], pair[1]);
        if lead < 0 || trail < 0 {
            return Err(error_if(
                operator,
                "padding[i * 2] < 0 || padding[(i * 2) + 1] < 0",
            ));
        }
        if output_extent as i128 != i128::from(lead) + input_extent as i128 + i128::from(trail) {
            return Err(error_if(
                operator,
                "shape[i] != padding[i * 2] + shape1[i] + padding[(i * 2) + 1]",
            ));
        }
        before.push(usize::try_from(lead).expect("a padding inside the output"));
    }
    size_at_level(operator, shape)?;
    Ok(PadPlan { before, pad })
}

/// PAD's check: its types, its shapes, `padding` and `pad_const`.
pub fn check_pad(
    input1: TensorType<'_>,
    padding: &Tensor,
    pad_const: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_pad(input1, padding, pad_const, output).map(|_| ())
}

/// The index of the input an element of PAD's output at `index` reads, or
/// `None` where it is a padding element: its index less the padding before
/// the input along each dimension, a padding element where that is outside
/// the input. The operation function writes the second bound as
/// `index[i] >= length(shape[i])`; it is read as the input's own extent,
/// `index1[i] >= shape1[i]`, the one reading under which the element read
/// is one of the input.
pub(crate) fn unpadded(index: &[usize], before: &[usize], shape1: &[usize]) -> Option<Vec<usize>> {
    index
        .iter()
        .zip(before)
        .zip(shape1)
        .map(|((&at, &lead), &extent)| at.checked_sub(lead).filter(|&read| read < extent))
        .collect()
}

/// PAD of `input1` by `padding` with `pad_const`, into `shape`, or the
/// condition that does not hold.
pub fn pad(
    input1: &Tensor,
    padding: &Tensor,
    pad_const: &Tensor,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let in_out_t = input1.dtype();
    let plan = plan_pad(
        input1.tensor_type(),
        padding,
        pad_const,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input1.shape();
    let values = (0..tensor_size(shape).unwrap_or(0))
        .map(
            |offset| match unpadded(&index_of(shape, offset), &plan.before, shape1) {
                Some(read) => input1.values()[offset_of(shape1, &read)],
                None => plan.pad,
            },
        )
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}

/// TILE's conditions, in the order the specification states them: its
/// types, `multiples` a `shape_t` of the input's rank, the output's rank at
/// the level and the input's, each extent of the output the input's times
/// its multiple, and the number of elements at the level.
pub(crate) fn plan_tile(
    input1: TensorType<'_>,
    multiples: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let operator = Operator::Tile;
    plan_types(operator, input1, output)?;
    let (shape1, shape) = (input1.shape, output.shape);
    let multiples = shape_list(
        operator,
        multiples,
        "multiples is shape_t of length rank(shape1)",
    )?;
    if multiples.len() != shape1.len() {
        return Err(signature(
            operator,
            "multiples is shape_t of length rank(shape1)",
        ));
    }
    same_rank(operator, shape1, shape)?;
    if shape1.iter().zip(multiples).zip(shape).any(
        |((&input_extent, &multiple), &output_extent)| {
            input_extent as i128 * i128::from(multiple) != output_extent as i128
        },
    ) {
        return Err(error_if(operator, "shape1[i] * multiples[i] != shape[i]"));
    }
    size_at_level(operator, shape)?;
    Ok(())
}

/// TILE's check: its types, its shapes and `multiples`.
pub fn check_tile(
    input1: TensorType<'_>,
    multiples: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_tile(input1, multiples, output)
}

/// TILE of `input1` by `multiples` into `shape`, or the condition that does
/// not hold.
pub fn tile(input1: &Tensor, multiples: &Tensor, shape: &[usize]) -> Result<Tensor, Invalid> {
    let in_out_t = input1.dtype();
    plan_tile(
        input1.tensor_type(),
        multiples,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let shape1 = input1.shape();
    let values = (0..tensor_size(shape).unwrap_or(0))
        .map(|offset| {
            let mut index = index_of(shape, offset);
            for (at, &extent) in index.iter_mut().zip(shape1) {
                *at %= extent;
            }
            input1.values()[offset_of(shape1, &index)]
        })
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}

/// CONCAT's conditions, in the order the specification states them, and the
/// axis they admit: its types, each input of rank 1 or more, the list's
/// length and the output's rank at the level, a list of one input or more,
/// `axis` a dimension of the first, every input of the first's rank and of
/// its extents but along `axis`, the output's extent along `axis` the sum of
/// the inputs', and the number of elements at the level.
///
/// The operation function reads each input at the output's index, its
/// coordinate along `axis` moved, so `tensor_index_to_offset` requires the
/// output to be of the inputs' rank and of no greater extent along every other
/// dimension: a `REQUIRE` of the shapes alone, judged here.
pub(crate) fn plan_concat(
    inputs: &[TensorType<'_>],
    axis: i32,
    output: TensorType<'_>,
) -> Result<usize, Invalid> {
    let operator = Operator::Concat;
    let in_out_t = output.dtype;
    if !matches!(in_out_t, DType::Bool | DType::I8 | DType::I16 | DType::I32)
        || inputs.iter().any(|input| input.dtype != in_out_t)
    {
        return Err(signature(
            operator,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, each input's and the output's",
        ));
    }
    if inputs.iter().any(|input| input.shape.is_empty()) {
        return Err(signature(
            operator,
            "each of input1 is of rank 1 to MAX_RANK",
        ));
    }
    if inputs.len() > MAX_TENSOR_LIST_SIZE {
        return Err(level_check(
            operator,
            "length(tensor_list_shape(input1)) <= MAX_TENSOR_LIST_SIZE",
        ));
    }
    let shape = output.shape;
    if shape.len() > MAX_RANK {
        return Err(level_check(operator, "rank(shape) <= MAX_RANK"));
    }
    let Some(first) = inputs.first().map(|input| input.shape) else {
        return Err(error_if(operator, "input1 == []"));
    };
    let axis = match usize::try_from(axis) {
        Ok(axis) if axis < first.len().max(1) => axis,
        _ => {
            return Err(error_if(
                operator,
                "axis < 0 || axis >= max(1,rank(shapes1[0]))",
            ))
        }
    };
    let mut axis_sum: u128 = 0;
    for input in inputs {
        if input.shape.len() != first.len() {
            return Err(error_if(
                operator,
                "rank(shapes1[shape_index]) != rank(shapes1[0])",
            ));
        }
        for (axis_index, (&extent, &first_extent)) in input.shape.iter().zip(first).enumerate() {
            if axis_index == axis {
                axis_sum += extent as u128;
            } else if extent != first_extent {
                return Err(error_if(
                    operator,
                    "shapes1[shape_index][axis_index] != shapes1[0][axis_index]",
                ));
            }
        }
    }
    if shape.get(axis).map(|&extent| extent as u128) != Some(axis_sum) {
        return Err(error_if(operator, "axis_sum != shape[axis]"));
    }
    if shape.len() != first.len()
        || shape
            .iter()
            .zip(first)
            .enumerate()
            .any(|(d, (&extent, &first_extent))| d != axis && extent > first_extent)
    {
        return Err(Invalid::of(
            operator,
            Clause::Require,
            "index[i] >= 0 && index[i] < shape[i]",
        ));
    }
    size_at_level(operator, shape)?;
    Ok(axis)
}

/// CONCAT's check: its inputs' types and shapes, `axis` and the output's.
pub fn check_concat(
    inputs: &[TensorType<'_>],
    axis: i32,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_concat(inputs, axis, output).map(|_| ())
}

/// The input of a list concatenated along `axis` that the coordinate `at`
/// along it reads, and the coordinate in that input; `extents` the inputs'
/// along `axis`, whose sum `at` is below.
pub(crate) fn piece_of(extents: impl IntoIterator<Item = usize>, at: usize) -> (usize, usize) {
    let mut rest = at;
    for (t, extent) in extents.into_iter().enumerate() {
        if rest < extent {
            return (t, rest);
        }
        rest -= extent;
    }
    unreachable!("the output's extent along axis is the sum of the inputs'")
}

/// CONCAT of `inputs` along `axis` into `shape`, or the condition that does
/// not hold.
pub fn concat(inputs: &[&Tensor], axis: i32, shape: &[usize]) -> Result<Tensor, Invalid> {
    let in_out_t = inputs.first().map_or(DType::Bool, |input| input.dtype());
    let types: Vec<TensorType<'_>> = inputs.iter().map(|input| input.tensor_type()).collect();
    let axis = plan_concat(
        &types,
        axis,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let values = (0..tensor_size(shape).unwrap_or(0))
        .map(|offset| {
            let mut index = index_of(shape, offset);
            let (t, at) = piece_of(inputs.iter().map(|input| input.shape()[axis]), index[axis]);
            index[axis] = at;
            inputs[t].values()[offset_of(inputs[t].shape(), &index)]
        })
        .collect();
    Ok(Tensor::computed(in_out_t, shape.to_vec(), values))
}
