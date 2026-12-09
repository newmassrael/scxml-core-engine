// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §tosa-2.5.17: TABLE, each element of `input1` looked up in `table`, a
//! compile time constant: an `i8_t` element is the entry at its value plus
//! 128 of a table of 256 `i8_t`, and an `i16_t` one (EXT-INT16), read as a
//! fixed-point 9.7 value, the entry at its 9 high bits of a table of 513
//! `i16_t` interpolated to the next by its 7 low bits, an `i32_t` 16.7 value
//! (§tosa-1.13.5, `apply_lookup_s`).

use alloc::vec::Vec;

use crate::tensor::{tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType, MAX_RANK};

fn signature(condition: &'static str) -> Invalid {
    Invalid::of(Operator::Table, Clause::Signature, condition)
}

/// The type of TABLE's output and the number of its table's entries for an
/// input of `in_t` and a table of `table_t`, the modes its Supported Data
/// Types give.
const fn mode(in_t: DType, table_t: DType) -> Option<(DType, usize)> {
    match (in_t, table_t) {
        (DType::I8, DType::I8) => Some((DType::I8, 256)),
        (DType::I16, DType::I16) => Some((DType::I32, 513)),
        _ => None,
    }
}

/// TABLE's conditions on its arguments, in the order the specification states
/// them: a mode of its Supported Data Types, a table of rank 1, an output of
/// the input's shape, the output's rank at the level, the table's length its
/// mode's `TABLE_SIZE` (a `REQUIRE` over the compile time constant alone,
/// judged before the first element), and the output's number of elements at
/// the level.
pub fn check_table(
    input1: TensorType<'_>,
    table: &Tensor,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    let Some((out_t, table_size)) = mode(input1.dtype, table.dtype()) else {
        return Err(signature(
            "in_t, table_t and out_t are i8_t, i8_t and i8_t, or i16_t, i16_t and i32_t",
        ));
    };
    if output.dtype != out_t {
        return Err(signature(
            "in_t, table_t and out_t are i8_t, i8_t and i8_t, or i16_t, i16_t and i32_t",
        ));
    }
    if table.rank() != 1 {
        return Err(signature("table is of rank 1"));
    }
    if output.shape != input1.shape {
        return Err(signature("output is of the shape of input1"));
    }
    if output.shape.len() > MAX_RANK {
        return Err(Invalid::of(
            Operator::Table,
            Clause::LevelCheck,
            "rank(shape) <= MAX_RANK",
        ));
    }
    if table.values().len() != table_size {
        return Err(Invalid::of(
            Operator::Table,
            Clause::Require,
            "length(table) == TABLE_SIZE",
        ));
    }
    if tensor_size(output.shape).is_none() {
        return Err(Invalid::of(
            Operator::Table,
            Clause::LevelCheck,
            "tensor_size(shape) < (1 << MAX_LOG2_SIZE)",
        ));
    }
    Ok(())
}

/// The index of the entry an `i16_t` `value` reads of a table of 513, and
/// the fraction it interpolates by toward the next.
pub(crate) const fn segment_of(value: i64) -> (usize, i64) {
    (((value + 32768) >> 7) as usize, value & 0x7f)
}

/// `apply_lookup_s` of the `i16_t` `value` in `table`, 513 entries of
/// `i16_t`, or the `REQUIRE` on the slope between the two entries it reads.
pub(crate) fn apply_lookup_s(table: &[i64], value: i64) -> Result<i64, Invalid> {
    let (index, fraction) = segment_of(value);
    let slope = slope_at(table, index)?;
    Ok(table[index] * 128 + slope * fraction)
}

/// The slope from the entry `index` of `table` to the next, which
/// `apply_lookup_s` requires to be a value of `i16_t`.
pub(crate) fn slope_at(table: &[i64], index: usize) -> Result<i64, Invalid> {
    let slope = table[index + 1] - table[index];
    if !DType::I16.holds(slope) {
        return Err(Invalid::of(
            Operator::Table,
            Clause::Require,
            "slope >= minimum<int16_t> && slope <= maximum<int16_t>",
        ));
    }
    Ok(slope)
}

/// TABLE of `input1` in `table`, or the condition that does not hold.
pub fn table(input1: &Tensor, table: &Tensor) -> Result<Tensor, Invalid> {
    let in_t = input1.dtype();
    // A table of no mode is refused by the check, whatever type is asked.
    let out_t = mode(in_t, table.dtype()).map_or(DType::I8, |(out_t, _)| out_t);
    check_table(
        input1.tensor_type(),
        table,
        TensorType {
            dtype: out_t,
            shape: input1.shape(),
        },
    )?;
    let entries = table.values();
    let values = input1
        .values()
        .iter()
        .map(|&value| {
            if in_t == DType::I8 {
                Ok(entries[(value + 128) as usize])
            } else {
                apply_lookup_s(entries, value)
            }
        })
        .collect::<Result<Vec<i64>, Invalid>>()?;
    Ok(Tensor::computed(out_t, input1.shape().to_vec(), values))
}
