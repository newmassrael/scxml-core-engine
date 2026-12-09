// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The scatter and gather operators of TOSA 1.1.0, which read rows of a
//! value of shape `[N,K,C]` at the indices a tensor of `index_t` holds.
//!
//! §tosa-2.11.1: GATHER, the `row_count` rows of `values` from each index
//! of `indices` on, one after the other.
//! §tosa-2.11.2: SCATTER, `values_in` with the rows of `input` written from
//! each index of `indices` on, each row written once.
//!
//! `row_count`, a compile time constant, is optional and 1 where it is not
//! given. An index is an element of a variable input, so whether it is in
//! range, and whether SCATTER writes a row twice, is a `REQUIRE` the
//! operator judges element by element and the interval analysis holds to the
//! bounds of the indices.

use alloc::vec;
use alloc::vec::Vec;

use crate::tensor::{tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType};

fn signature(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Signature, condition)
}

/// The extents GATHER and SCATTER read: `N` batches, `K` rows of `C`
/// channels in each, `W` indices in each batch, and `row_count` rows read
/// or written from each index on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rows {
    pub n: usize,
    pub k: usize,
    pub c: usize,
    pub w: usize,
    pub row_count: usize,
}

impl Rows {
    /// The shape `[N,W*row_count,C]`, `None` where its extent is past any
    /// number of elements.
    fn spread(self) -> Option<[usize; 3]> {
        Some([self.n, self.w.checked_mul(self.row_count)?, self.c])
    }
}

/// The conditions GATHER and SCATTER state alike, in the order the
/// specification states them, and the extents they admit: `in_out_t` one
/// of PRO-INT's modes, `bool_t`, `i8_t`, `i16_t` or `i32_t`, the type of
/// each of `others` too, and `index_t` `i32_t`; `row_count` one value of
/// `i32_t`, 1 where it is not given; the value of shape `[N,K,C]`, `rows`,
/// of rank 3 and `indices` of shape `[N,W]`; and `ERROR_IF(row_count < 1)`.
fn plan_rows(
    operator: Operator,
    rows: TensorType<'_>,
    rows_shape: &'static str,
    indices: TensorType<'_>,
    row_count: Option<&Tensor>,
    others: &[DType],
) -> Result<Rows, Invalid> {
    let in_out_t = rows.dtype;
    if !matches!(in_out_t, DType::Bool | DType::I8 | DType::I16 | DType::I32)
        || others.iter().any(|&other| other != in_out_t)
        || indices.dtype != DType::I32
    {
        return Err(signature(
            operator,
            "in_out_t is bool_t, i8_t, i16_t or i32_t, each value's of it, and index_t i32_t",
        ));
    }
    let row_count = match row_count {
        None => 1,
        Some(row_count) => row_count
            .scalar_of(DType::I32)
            .ok_or_else(|| signature(operator, "row_count is one value of i32_t"))?,
    };
    let &[n, k, c] = rows.shape else {
        return Err(signature(operator, rows_shape));
    };
    let w = match indices.shape {
        &[batches, w] if batches == n => w,
        _ => return Err(signature(operator, "indices is [N,W], of rank 2")),
    };
    let Ok(row_count) = usize::try_from(row_count) else {
        return Err(Invalid::of(operator, Clause::ErrorIf, "row_count < 1"));
    };
    if row_count == 0 {
        return Err(Invalid::of(operator, Clause::ErrorIf, "row_count < 1"));
    }
    Ok(Rows {
        n,
        k,
        c,
        w,
        row_count,
    })
}

/// The `LEVEL_CHECK` of the number of elements of a value of `shape`.
fn size_at_level(operator: Operator, shape: &[usize]) -> Result<(), Invalid> {
    if tensor_size(shape).is_none() {
        return Err(Invalid::of(
            operator,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(())
}

/// GATHER's conditions, in the order the specification states them, and the
/// extents they admit: those it states as SCATTER does, then an output of
/// shape `[N,W*row_count,C]` and of `in_out_t`, and its number of elements
/// at the level.
pub(crate) fn plan_gather(
    values: TensorType<'_>,
    indices: TensorType<'_>,
    row_count: Option<&Tensor>,
    output: TensorType<'_>,
) -> Result<Rows, Invalid> {
    let operator = Operator::Gather;
    let rows = plan_rows(
        operator,
        values,
        "values is [N,K,C], of rank 3",
        indices,
        row_count,
        &[output.dtype],
    )?;
    if rows.spread().as_ref().map(|shape| &shape[..]) != Some(output.shape) {
        return Err(signature(
            operator,
            "output is [N,W*row_count,C], of rank 3",
        ));
    }
    size_at_level(operator, output.shape)?;
    Ok(rows)
}

/// GATHER's check: its types, its shapes and `row_count`.
pub fn check_gather(
    values: TensorType<'_>,
    indices: TensorType<'_>,
    row_count: Option<&Tensor>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_gather(values, indices, row_count, output).map(|_| ())
}

/// The first row GATHER reads from the index `index`: the index itself,
/// where `REQUIRE(0 <= k && (k+row_count) <= K)` holds of it.
pub(crate) fn gathered_row(index: i64, rows: Rows) -> Result<usize, Invalid> {
    match usize::try_from(index) {
        Ok(first) if first <= rows.k && rows.k - first >= rows.row_count => Ok(first),
        _ => Err(Invalid::of(
            Operator::Gather,
            Clause::Require,
            "0 <= k && (k+row_count) <= K",
        )),
    }
}

/// GATHER of `values` at `indices` into `shape`, or the condition that
/// does not hold.
pub fn gather(
    values: &Tensor,
    indices: &Tensor,
    row_count: Option<&Tensor>,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let in_out_t = values.dtype();
    let rows = plan_gather(
        values.tensor_type(),
        indices.tensor_type(),
        row_count,
        TensorType {
            dtype: in_out_t,
            shape,
        },
    )?;
    let Rows {
        n,
        k,
        c,
        w,
        row_count,
    } = rows;
    let mut output = vec![0; tensor_size(shape).unwrap_or(0)];
    for batch in 0..n {
        for at in 0..w {
            for channel in 0..c {
                let first = gathered_row(indices.values()[batch * w + at], rows)?;
                for row in 0..row_count {
                    output[((batch * w + at) * row_count + row) * c + channel] =
                        values.values()[(batch * k + first + row) * c + channel];
                }
            }
        }
    }
    Ok(Tensor::computed(in_out_t, shape.to_vec(), output))
}

/// SCATTER's conditions, in the order the specification states them, and
/// the extents they admit: those it states as GATHER does, then `input` of
/// shape `[N,W*row_count,C]`, an output of the shape and type of
/// `values_in`, and the numbers of their elements at the level.
pub(crate) fn plan_scatter(
    values_in: TensorType<'_>,
    indices: TensorType<'_>,
    input: TensorType<'_>,
    row_count: Option<&Tensor>,
    output: TensorType<'_>,
) -> Result<Rows, Invalid> {
    let operator = Operator::Scatter;
    let rows = plan_rows(
        operator,
        values_in,
        "values_in is [N,K,C], of rank 3",
        indices,
        row_count,
        &[input.dtype, output.dtype],
    )?;
    if rows.spread().as_ref().map(|shape| &shape[..]) != Some(input.shape) {
        return Err(signature(operator, "input is [N,W*row_count,C], of rank 3"));
    }
    if output.shape != values_in.shape {
        return Err(signature(operator, "values_out is [N,K,C], of rank 3"));
    }
    size_at_level(operator, input.shape)?;
    size_at_level(operator, output.shape)?;
    Ok(rows)
}

/// SCATTER's check: its types, its shapes and `row_count`.
pub fn check_scatter(
    values_in: TensorType<'_>,
    indices: TensorType<'_>,
    input: TensorType<'_>,
    row_count: Option<&Tensor>,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_scatter(values_in, indices, input, row_count, output).map(|_| ())
}

/// The row SCATTER writes the row `row` from the index `index` to:
/// `k+r`, where `REQUIRE(0 <= k+r && k+r < K)` holds of it.
pub(crate) fn scattered_row(index: i64, row: usize, rows: Rows) -> Result<usize, Invalid> {
    match usize::try_from(i128::from(index) + row as i128) {
        Ok(to) if to < rows.k => Ok(to),
        _ => Err(Invalid::of(
            Operator::Scatter,
            Clause::Require,
            "0 <= k+r && k+r < K",
        )),
    }
}

/// The `REQUIRE` of SCATTER that no element of its output is written twice.
pub(crate) fn written_twice() -> Invalid {
    Invalid::of(
        Operator::Scatter,
        Clause::Require,
        "output_modified[n,k+r,c] == false",
    )
}

/// SCATTER of the rows of `input` into `values_in` at `indices`, or the
/// condition that does not hold.
pub fn scatter(
    values_in: &Tensor,
    indices: &Tensor,
    input: &Tensor,
    row_count: Option<&Tensor>,
) -> Result<Tensor, Invalid> {
    let rows = plan_scatter(
        values_in.tensor_type(),
        indices.tensor_type(),
        input.tensor_type(),
        row_count,
        values_in.tensor_type(),
    )?;
    let Rows {
        n,
        k,
        c,
        w,
        row_count,
    } = rows;
    let mut output = values_in.values().to_vec();
    let mut modified: Vec<bool> = vec![false; output.len()];
    for batch in 0..n {
        for at in 0..w {
            for channel in 0..c {
                let index = indices.values()[batch * w + at];
                for row in 0..row_count {
                    let to = (batch * k + scattered_row(index, row, rows)?) * c + channel;
                    if modified[to] {
                        return Err(written_twice());
                    }
                    output[to] = input.values()[((batch * w + at) * row_count + row) * c + channel];
                    modified[to] = true;
                }
            }
        }
    }
    Ok(Tensor::computed(
        values_in.dtype(),
        values_in.shape().to_vec(),
        output,
    ))
}
