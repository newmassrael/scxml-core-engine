// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! RESIZE of TOSA 1.1.0, which scales the two spatial dimensions of an
//! input of shape `[N,IH,IW,C]`.
//!
//! §tosa-2.12.1: RESIZE, each output element sampled at the position
//! `oy * scale_y_d + offset_y` in units of `1 / scale_y_n` of the input's
//! rows, and the same of its columns: the element nearest the position
//! (NEAREST_NEIGHBOR), or the four around it each weighted by the position's
//! distance from the others, in units of `scale_y_n * scale_x_n` (BILINEAR),
//! which a later operator divides out.
//!
//! An integer result is exact, and no product leaves `acc_t`: a position's
//! weights are at most `scale_y_n * scale_x_n`, at most `1 << 22`, and sum
//! to it.

use alloc::vec::Vec;

use crate::tensor::{
    index_of, offset_of, tensor_size, Clause, DType, Invalid, Operator, Tensor, TensorType,
};

const OPERATOR: Operator = Operator::Resize;

fn signature(condition: &'static str) -> Invalid {
    Invalid::of(OPERATOR, Clause::Signature, condition)
}

fn error_if(condition: &'static str) -> Invalid {
    Invalid::of(OPERATOR, Clause::ErrorIf, condition)
}

fn level_check(condition: &'static str) -> Invalid {
    Invalid::of(OPERATOR, Clause::LevelCheck, condition)
}

/// RESIZE's `mode`, a `resize_mode_t`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeMode {
    /// `NEAREST_NEIGHBOR`: the element nearest the sampled position.
    NearestNeighbor,
    /// `BILINEAR`: the four elements around it, each weighted.
    Bilinear,
}

impl ResizeMode {
    /// The mode's name in the specification.
    pub const fn name(self) -> &'static str {
        match self {
            ResizeMode::NearestNeighbor => "NEAREST_NEIGHBOR",
            ResizeMode::Bilinear => "BILINEAR",
        }
    }
}

/// The scale of each ratio at the level "No level" (`MAX_SCALE`).
const MAX_SCALE: i128 = 2048;

/// The least extent of an image RESIZE does not admit.
const MOST_IMAGE: usize = 16384;

/// The modes of RESIZE's Supported Data Types table of PRO-INT and EXT-INT16:
/// `in_t`, `out_t` and the `mode` it is of.
const MODES: [(DType, DType, ResizeMode); 4] = [
    (DType::I8, DType::I8, ResizeMode::NearestNeighbor),
    (DType::I8, DType::I32, ResizeMode::Bilinear),
    (DType::I16, DType::I16, ResizeMode::NearestNeighbor),
    (DType::I16, DType::I48, ResizeMode::Bilinear),
];

/// The `out_t` of `mode` over an input of `in_t`, `None` where no mode of the
/// table reads `in_t`.
pub(crate) fn out_t_of(in_t: DType, mode: ResizeMode) -> Option<DType> {
    MODES
        .iter()
        .find(|&&(input, _, of)| input == in_t && of == mode)
        .map(|&(_, out_t, _)| out_t)
}

/// How a spatial dimension of the output samples the input's: the position
/// of the output's coordinate `at` is `at * step + offset` in units of
/// `1 / unit` of the input's coordinates, of which there are `extent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sampling {
    /// `scale_y_n` or `scale_x_n`.
    pub unit: i64,
    /// `scale_y_d` or `scale_x_d`.
    pub step: i64,
    /// `offset_y` or `offset_x`.
    pub offset: i64,
    /// `IH` or `IW`.
    pub extent: usize,
}

impl Sampling {
    /// The input's coordinates on either side of the position of the
    /// output's coordinate `at`, `iy0` and `iy1`, each held to the input,
    /// and the position's distance past the first in units of `1 / unit`,
    /// `dy`.
    pub(crate) fn around(&self, at: usize) -> (usize, usize, i64) {
        // An extent is below 16384 and a step at most 16 * 2048, so the
        // position is an `i64`.
        let position = at as i64 * self.step + self.offset;
        let below = position.div_euclid(self.unit);
        let distance = position - below * self.unit;
        let last = self.extent as i64 - 1;
        let first = below.max(0);
        let second = (below + 1).min(last);
        (first as usize, second as usize, distance)
    }

    /// The input's coordinate nearest the position of the output's
    /// coordinate `at`: the second of [`Sampling::around`] where the
    /// distance is at least half a unit, else the first.
    pub(crate) fn nearest(&self, at: usize) -> usize {
        let (first, second, distance) = self.around(at);
        if 2 * distance >= self.unit {
            second
        } else {
            first
        }
    }
}

/// What RESIZE's check admits: its mode, its `out_t`, and how each spatial
/// dimension of the output samples the input's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ResizePlan {
    pub mode: ResizeMode,
    pub out_t: DType,
    pub rows: Sampling,
    pub columns: Sampling,
}

impl ResizePlan {
    /// The elements of the input the output's element at `index`
    /// (`[n, oy, ox, c]`) reads, each at an index of the input and with its
    /// weight: one of weight 1 for NEAREST_NEIGHBOR, four for BILINEAR.
    pub(crate) fn taps(&self, index: &[usize]) -> Vec<([usize; 4], i64)> {
        let (n, oy, ox, c) = (index[0], index[1], index[2], index[3]);
        match self.mode {
            ResizeMode::NearestNeighbor => {
                alloc::vec![([n, self.rows.nearest(oy), self.columns.nearest(ox), c], 1)]
            }
            ResizeMode::Bilinear => {
                let (y0, y1, dy) = self.rows.around(oy);
                let (x0, x1, dx) = self.columns.around(ox);
                let (unit_y, unit_x) = (self.rows.unit, self.columns.unit);
                alloc::vec![
                    ([n, y0, x0, c], (unit_y - dy) * (unit_x - dx)),
                    ([n, y0, x1, c], (unit_y - dy) * dx),
                    ([n, y1, x0, c], dy * (unit_x - dx)),
                    ([n, y1, x1, c], dy * dx),
                ]
            }
        }
    }
}

/// The values of the `shape_t` argument `list`, refused by `condition` where
/// it is of another type or another length.
fn shape_list<'t>(
    list: &'t Tensor,
    length: usize,
    condition: &'static str,
) -> Result<&'t [i64], Invalid> {
    if list.dtype() != DType::Shape || list.shape() != [length] {
        return Err(signature(condition));
    }
    Ok(list.values())
}

/// RESIZE's conditions, in the order the specification states them: its
/// argument table's on its types, its shapes and its `shape_t` arguments;
/// its `LEVEL_CHECK`s, each ratio at most `MAX_SCALE`; and its `ERROR_IF`s.
pub(crate) fn plan_resize(
    input: TensorType<'_>,
    scale: &Tensor,
    offset: &Tensor,
    border: &Tensor,
    mode: ResizeMode,
    output: TensorType<'_>,
) -> Result<ResizePlan, Invalid> {
    if out_t_of(input.dtype, mode) != Some(output.dtype) {
        return Err(signature(
            "in_t and out_t are of one mode: i8_t and i8_t, or i16_t and i16_t, \
             for NEAREST_NEIGHBOR; i8_t and i32_t, or i16_t and i48_t, for BILINEAR",
        ));
    }
    let &[n, ih, iw, c] = input.shape else {
        return Err(signature("input is [N,IH,IW,C], of rank 4"));
    };
    let &[on, oh, ow, oc] = output.shape else {
        return Err(signature(
            "output is [N,OH,OW,C], of rank 4, its N and C the input's",
        ));
    };
    if on != n || oc != c {
        return Err(signature(
            "output is [N,OH,OW,C], of rank 4, its N and C the input's",
        ));
    }
    let scale = shape_list(scale, 4, "scale is shape_t of [4]")?;
    let offset = shape_list(offset, 2, "offset is shape_t of [2]")?;
    let border = shape_list(border, 2, "border is shape_t of [2]")?;
    let (scale_y_n, scale_y_d, scale_x_n, scale_x_d) = (scale[0], scale[1], scale[2], scale[3]);
    // A ratio is a number, its numerator over its denominator; where the
    // denominator is not above 0 an `ERROR_IF` below refuses the scale.
    let above = |numerator: i64, denominator: i64| {
        denominator > 0 && i128::from(numerator) > MAX_SCALE * i128::from(denominator)
    };
    if above(scale_y_n, scale_y_d) {
        return Err(level_check("scale_y_n/scale_y_d <= MAX_SCALE"));
    }
    if above(scale_x_n, scale_x_d) {
        return Err(level_check("scale_x_n/scale_x_d <= MAX_SCALE"));
    }
    if [oh, ow, ih, iw].into_iter().max().unwrap_or(0) >= MOST_IMAGE {
        return Err(error_if("max(OH,OW,IH,IW) >= 16384"));
    }
    if scale.iter().any(|&value| value <= 0) {
        return Err(error_if(
            "scale_y_n <= 0 || scale_y_d <= 0 || scale_x_n <= 0 || scale_x_d <= 0",
        ));
    }
    if scale_y_n > 1 << 11 || scale_x_n > 1 << 11 {
        return Err(error_if("scale_y_n > (1 << 11) || scale_x_n > (1 << 11)"));
    }
    if scale_y_d >= 16 * scale_y_n || scale_x_d >= 16 * scale_x_n {
        return Err(error_if(
            "scale_y_d >= 16 * scale_y_n || scale_x_d >= 16 * scale_x_n",
        ));
    }
    let (offset_y, offset_x) = (offset[0], offset[1]);
    let (border_y, border_x) = (border[0], border[1]);
    if offset_y < -scale_y_n || offset_y >= 16 * scale_y_n {
        return Err(error_if(
            "offset_y < -scale_y_n || offset_y >= 16 * scale_y_n",
        ));
    }
    if offset_x < -scale_x_n || offset_x >= 16 * scale_x_n {
        return Err(error_if(
            "offset_x < -scale_x_n || offset_x >= 16 * scale_x_n",
        ));
    }
    if border_y < -16 * scale_y_n || border_y >= scale_y_n {
        return Err(error_if(
            "border_y < -16 * scale_y_n || border_y >= scale_y_n",
        ));
    }
    if border_x < -16 * scale_x_n || border_x >= scale_x_n {
        return Err(error_if(
            "border_x < -16 * scale_x_n || border_x >= scale_x_n",
        ));
    }
    // Each extent is below 16384 and each scale at most 16 * 2048, so every
    // term is an `i64`.
    let extents = [
        (
            ih, oh, scale_y_n, scale_y_d, offset_y, border_y,
            "idiv_check((IH - 1) * scale_y_n - offset_y + border_y, scale_y_d): input1 % input2 != 0",
            "OH != idiv_check((IH - 1) * scale_y_n - offset_y + border_y, scale_y_d) + 1",
        ),
        (
            iw, ow, scale_x_n, scale_x_d, offset_x, border_x,
            "idiv_check((IW - 1) * scale_x_n - offset_x + border_x, scale_x_d): input1 % input2 != 0",
            "OW != idiv_check((IW - 1) * scale_x_n - offset_x + border_x, scale_x_d) + 1",
        ),
    ];
    for (input_extent, output_extent, unit, step, offset, border, inexact, wrong) in extents {
        let dividend = (input_extent as i64 - 1) * unit - offset + border;
        if dividend % step != 0 {
            return Err(error_if(inexact));
        }
        if dividend / step + 1 != output_extent as i64 {
            return Err(error_if(wrong));
        }
    }
    if tensor_size(output.shape).is_none() {
        return Err(level_check("tensor_size(shape) < (1 << MAX_LOG2_SIZE)"));
    }
    Ok(ResizePlan {
        mode,
        out_t: output.dtype,
        rows: Sampling {
            unit: scale_y_n,
            step: scale_y_d,
            offset: offset_y,
            extent: ih,
        },
        columns: Sampling {
            unit: scale_x_n,
            step: scale_x_d,
            offset: offset_x,
            extent: iw,
        },
    })
}

/// RESIZE's check: its types, its shapes, `scale`, `offset` and `border`.
pub fn check_resize(
    input: TensorType<'_>,
    scale: &Tensor,
    offset: &Tensor,
    border: &Tensor,
    mode: ResizeMode,
    output: TensorType<'_>,
) -> Result<(), Invalid> {
    plan_resize(input, scale, offset, border, mode, output).map(|_| ())
}

/// RESIZE of `input` by `scale`, `offset` and `border` in `mode`, into
/// `shape`, of the `out_t` of the mode, or the condition that does not hold.
pub fn resize(
    input: &Tensor,
    scale: &Tensor,
    offset: &Tensor,
    border: &Tensor,
    mode: ResizeMode,
    shape: &[usize],
) -> Result<Tensor, Invalid> {
    let out_t = out_t_of(input.dtype(), mode).unwrap_or(input.dtype());
    let plan = plan_resize(
        input.tensor_type(),
        scale,
        offset,
        border,
        mode,
        TensorType {
            dtype: out_t,
            shape,
        },
    )?;
    let values = (0..tensor_size(shape).unwrap_or(0))
        .map(|offset| {
            plan.taps(&index_of(shape, offset))
                .into_iter()
                .map(|(at, weight)| input.values()[offset_of(input.shape(), &at)] * weight)
                .sum()
        })
        .collect();
    Ok(Tensor::computed(plan.out_t, shape.to_vec(), values))
}
