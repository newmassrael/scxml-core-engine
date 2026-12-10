// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! RESIZE of TOSA 1.1.0 samples each output element at `oy * scale_y_d +
//! offset_y` in units of `1 / scale_y_n` of the input's rows, and the same
//! of its columns: the nearest element, or the four around the position each
//! by its weight, in units of `scale_y_n * scale_x_n`. A condition of the
//! specification that does not hold is named, and the bounds hold every
//! element it computes.

use sce_tensor_graph_reference::admission::{self, Admission};
use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    check_resize, resize, Clause, DType, Invalid, Operator, ResizeMode, Tensor, TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// The `shape_t` list `values`.
fn list(values: &[i64]) -> Tensor {
    t(DType::Shape, &[values.len()], values)
}

/// The clause and the condition of a refusal of RESIZE.
fn refused<T: core::fmt::Debug>(result: Result<T, Invalid>) -> (Clause, &'static str) {
    let invalid = result.expect_err("refused");
    assert_eq!(invalid.operator, Some(Operator::Resize));
    (invalid.clause, invalid.condition)
}

/// The elements of RESIZE of `input` by `scale`, `offset` and `border` in
/// `mode`, into `shape`, and their type.
fn resized(
    input: &Tensor,
    [scale, offset, border]: [&[i64]; 3],
    mode: ResizeMode,
    shape: &[usize],
) -> (DType, Vec<i64>) {
    let output = resize(
        input,
        &list(scale),
        &list(offset),
        &list(border),
        mode,
        shape,
    )
    .expect("resized");
    (output.dtype(), output.values().to_vec())
}

#[test]
fn a_nearest_neighbor_resize_reads_the_element_nearest_each_position() {
    // Doubling [1, 2; 3, 4] with its corners kept: the rows at 0, 1/2 and 1
    // of the input's, the one at 1/2 the second, being half a unit past
    // the first.
    let square = t(DType::I8, &[1, 2, 2, 1], &[1, 2, 3, 4]);
    let twice: [&[i64]; 3] = [&[2, 1, 2, 1], &[0, 0], &[0, 0]];
    assert_eq!(
        resized(&square, twice, ResizeMode::NearestNeighbor, &[1, 3, 3, 1]),
        (DType::I8, vec![1, 2, 2, 3, 4, 4, 3, 4, 4])
    );
    // Halving two batches of two channels: every second row and column.
    let values: Vec<i64> = (0..36).collect();
    let batches = t(DType::I16, &[2, 3, 3, 2], &values);
    assert_eq!(
        resized(
            &batches,
            [&[1, 2, 1, 2], &[0, 0], &[0, 0]],
            ResizeMode::NearestNeighbor,
            &[2, 2, 2, 2]
        ),
        (
            DType::I16,
            vec![0, 1, 4, 5, 12, 13, 16, 17, 18, 19, 22, 23, 30, 31, 34, 35]
        )
    );
}

#[test]
fn a_bilinear_resize_weighs_the_four_elements_around_each_position() {
    // The same doubling in units of 2 * 2: the corners 4 times the input's,
    // the middle the sum of the four.
    let square = t(DType::I8, &[1, 2, 2, 1], &[1, 2, 3, 4]);
    assert_eq!(
        resized(
            &square,
            [&[2, 1, 2, 1], &[0, 0], &[0, 0]],
            ResizeMode::Bilinear,
            &[1, 3, 3, 1]
        ),
        (DType::I32, vec![4, 6, 8, 8, 10, 12, 12, 14, 16])
    );
    // i16_t into i48_t from a quarter of a unit before the first row and
    // column: the first position is held to the input's first element, in
    // units of 4 * 4.
    let wide = t(DType::I16, &[1, 2, 2, 1], &[-32768, 32767, 100, -100]);
    assert_eq!(
        resized(
            &wide,
            [&[4, 2, 4, 2], &[-1, -1], &[1, 1]],
            ResizeMode::Bilinear,
            &[1, 4, 4, 1]
        ),
        (
            DType::I48,
            vec![
                -524_288, -262_148, 262_132, 524_272, -392_816, -196_411, 196_399, 392_804,
                -129_872, -64_937, 64_933, 129_868, 1600, 800, -800, -1600
            ]
        )
    );
}

#[test]
fn a_resize_refuses_what_its_table_and_conditions_refuse() {
    let input = ty(DType::I8, &[1, 2, 2, 1]);
    let output = ty(DType::I8, &[1, 3, 3, 1]);
    let (scale, offset, border) = (list(&[2, 1, 2, 1]), list(&[0, 0]), list(&[0, 0]));
    let nearest = ResizeMode::NearestNeighbor;
    let check = |scale: &[i64], offset: &[i64], border: &[i64], output| {
        refused(check_resize(
            input,
            &list(scale),
            &list(offset),
            &list(border),
            nearest,
            output,
        ))
    };
    assert_eq!(
        check_resize(input, &scale, &offset, &border, nearest, output),
        Ok(())
    );
    assert_eq!(
        check_resize(
            input,
            &scale,
            &offset,
            &border,
            ResizeMode::Bilinear,
            ty(DType::I32, &[1, 3, 3, 1])
        ),
        Ok(())
    );
    assert_eq!(
        refused(check_resize(
            input,
            &scale,
            &offset,
            &border,
            ResizeMode::Bilinear,
            output
        )),
        (
            Clause::Signature,
            "in_t and out_t are of one mode: i8_t and i8_t, or i16_t and i16_t, for \
             NEAREST_NEIGHBOR; i8_t and i32_t, or i16_t and i48_t, for BILINEAR"
        )
    );
    assert_eq!(
        refused(check_resize(
            ty(DType::I8, &[2, 2, 1]),
            &scale,
            &offset,
            &border,
            nearest,
            output
        )),
        (Clause::Signature, "input is [N,IH,IW,C], of rank 4")
    );
    assert_eq!(
        check(
            &[2, 1, 2, 1],
            &[0, 0],
            &[0, 0],
            ty(DType::I8, &[1, 3, 3, 2])
        ),
        (
            Clause::Signature,
            "output is [N,OH,OW,C], of rank 4, its N and C the input's"
        )
    );
    assert_eq!(
        check(&[2, 1, 2], &[0, 0], &[0, 0], output),
        (Clause::Signature, "scale is shape_t of [4]")
    );
    assert_eq!(
        refused(check_resize(
            input,
            &scale,
            &t(DType::I32, &[2], &[0, 0]),
            &border,
            nearest,
            output
        )),
        (Clause::Signature, "offset is shape_t of [2]")
    );
    assert_eq!(
        check(&[2, 1, 2, 1], &[0, 0], &[0], output),
        (Clause::Signature, "border is shape_t of [2]")
    );
    assert_eq!(
        check(&[4098, 2, 2, 1], &[0, 0], &[0, 0], output),
        (Clause::LevelCheck, "scale_y_n/scale_y_d <= MAX_SCALE")
    );
    assert_eq!(
        check(&[2, 1, 2049, 1], &[0, 0], &[0, 0], output),
        (Clause::LevelCheck, "scale_x_n/scale_x_d <= MAX_SCALE")
    );
    assert_eq!(
        refused(check_resize(
            ty(DType::I8, &[1, 16384, 2, 1]),
            &scale,
            &offset,
            &border,
            nearest,
            output
        )),
        (Clause::ErrorIf, "max(OH,OW,IH,IW) >= 16384")
    );
    assert_eq!(
        check(&[2, 0, 2, 1], &[0, 0], &[0, 0], output),
        (
            Clause::ErrorIf,
            "scale_y_n <= 0 || scale_y_d <= 0 || scale_x_n <= 0 || scale_x_d <= 0"
        )
    );
    assert_eq!(
        check(&[4096, 2, 2, 1], &[0, 0], &[0, 0], output),
        (
            Clause::ErrorIf,
            "scale_y_n > (1 << 11) || scale_x_n > (1 << 11)"
        )
    );
    assert_eq!(
        check(&[2, 1, 2, 32], &[0, 0], &[0, 0], output),
        (
            Clause::ErrorIf,
            "scale_y_d >= 16 * scale_y_n || scale_x_d >= 16 * scale_x_n"
        )
    );
    assert_eq!(
        check(&[2, 1, 2, 1], &[-3, 0], &[0, 0], output),
        (
            Clause::ErrorIf,
            "offset_y < -scale_y_n || offset_y >= 16 * scale_y_n"
        )
    );
    assert_eq!(
        check(&[2, 1, 2, 1], &[0, 32], &[0, 0], output),
        (
            Clause::ErrorIf,
            "offset_x < -scale_x_n || offset_x >= 16 * scale_x_n"
        )
    );
    assert_eq!(
        check(&[2, 1, 2, 1], &[0, 0], &[2, 0], output),
        (
            Clause::ErrorIf,
            "border_y < -16 * scale_y_n || border_y >= scale_y_n"
        )
    );
    assert_eq!(
        check(&[2, 1, 2, 1], &[0, 0], &[0, -33], output),
        (
            Clause::ErrorIf,
            "border_x < -16 * scale_x_n || border_x >= scale_x_n"
        )
    );
    assert_eq!(
        check(&[2, 3, 2, 1], &[0, 0], &[0, 0], output),
        (
            Clause::ErrorIf,
            "idiv_check((IH - 1) * scale_y_n - offset_y + border_y, scale_y_d): input1 % input2 != 0"
        )
    );
    assert_eq!(
        check(
            &[2, 1, 2, 1],
            &[0, 0],
            &[0, 0],
            ty(DType::I8, &[1, 3, 2, 1])
        ),
        (
            Clause::ErrorIf,
            "OW != idiv_check((IW - 1) * scale_x_n - offset_x + border_x, scale_x_d) + 1"
        )
    );
}

#[test]
fn a_resize_mode_is_read_by_its_name() {
    assert_eq!(
        admission::resize_mode("NEAREST_NEIGHBOR"),
        Admission::Admitted(ResizeMode::NearestNeighbor)
    );
    assert_eq!(
        admission::resize_mode("BILINEAR"),
        Admission::Admitted(ResizeMode::Bilinear)
    );
    assert_eq!(admission::resize_mode("bilinear"), Admission::Unknown);
    for mode in [ResizeMode::NearestNeighbor, ResizeMode::Bilinear] {
        assert_eq!(
            admission::resize_mode(mode.name()),
            Admission::Admitted(mode)
        );
    }
    assert_eq!(
        admission::operator("RESIZE"),
        Admission::Admitted(Operator::Resize)
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Resize, DType::I16),
        Some("EXT-INT16")
    );
    assert_eq!(
        admission::extension_of_mode(Operator::Resize, DType::I8),
        None
    );
}

#[test]
fn the_bounds_of_a_resize_weigh_the_bounds_of_what_it_reads() {
    // A row of two, [0, 1] and [-5, 5], doubled with its corners kept:
    // the middle sums both, each by 1, in units of 2.
    let row = Bounds::within(
        ty(DType::I8, &[1, 1, 2, 1]),
        vec![
            Interval { least: 0, most: 1 },
            Interval { least: -5, most: 5 },
        ],
    )
    .expect("a domain");
    let shape_of = [list(&[1, 1, 2, 1]), list(&[0, 0]), list(&[0, 0])];
    let blended = bounds::resize(
        &row,
        &shape_of[0],
        &shape_of[1],
        &shape_of[2],
        ResizeMode::Bilinear,
        &[1, 1, 3, 1],
    )
    .expect("bounds");
    assert_eq!(blended.of_element(0), Interval { least: 0, most: 2 });
    assert_eq!(blended.of_element(1), Interval { least: -5, most: 6 });
    assert_eq!(
        blended.of_element(2),
        Interval {
            least: -10,
            most: 10
        }
    );
    let nearest = bounds::resize(
        &row,
        &shape_of[0],
        &shape_of[1],
        &shape_of[2],
        ResizeMode::NearestNeighbor,
        &[1, 1, 3, 1],
    )
    .expect("bounds");
    assert_eq!(nearest.of_element(1), Interval { least: -5, most: 5 });
    // An input of every value of its type: the bounds are its type's in
    // the units of the scale, and the same at every position.
    let whole = Bounds::of_type(ty(DType::I16, &[1, 2, 2, 1]));
    let scaled = bounds::resize(
        &whole,
        &list(&[4, 2, 4, 2]),
        &list(&[-1, -1]),
        &list(&[1, 1]),
        ResizeMode::Bilinear,
        &[1, 4, 4, 1],
    )
    .expect("bounds");
    for at in 0..16 {
        assert_eq!(
            scaled.of_element(at),
            Interval {
                least: -32768 * 16,
                most: 32767 * 16
            }
        );
    }
}

#[test]
fn every_element_a_resize_computes_is_within_its_bounds() {
    let values: Vec<i64> = (0..24).map(|at| (at * 37) % 201 - 100).collect();
    let intervals: Vec<Interval> = values
        .iter()
        .map(|&value| Interval {
            least: value - 3,
            most: value + 3,
        })
        .collect();
    let shape = [1, 3, 4, 2];
    let domain = Bounds::within(ty(DType::I8, &shape), intervals).expect("a domain");
    /// One resize the bounds are held to: its attributes, its mode and the
    /// shape it writes.
    struct Case {
        scale: [i64; 4],
        offset: [i64; 2],
        border: [i64; 2],
        mode: ResizeMode,
        output: [usize; 4],
    }
    let cases = [
        Case {
            scale: [4, 2, 4, 2],
            offset: [-3, -1],
            border: [1, 1],
            mode: ResizeMode::NearestNeighbor,
            output: [1, 7, 8, 2],
        },
        Case {
            scale: [2, 1, 3, 2],
            offset: [0, 0],
            border: [0, 1],
            mode: ResizeMode::Bilinear,
            output: [1, 5, 6, 2],
        },
        Case {
            scale: [3, 2, 3, 2],
            offset: [-1, -1],
            border: [1, 0],
            mode: ResizeMode::Bilinear,
            output: [1, 5, 6, 2],
        },
    ];
    for Case {
        scale,
        offset,
        border,
        mode,
        output,
    } in cases
    {
        let (scale, offset, border) = (list(&scale), list(&offset), list(&border));
        let held =
            bounds::resize(&domain, &scale, &offset, &border, mode, &output).expect("bounds");
        for shift in -3..=3 {
            let drawn: Vec<i64> = values
                .iter()
                .enumerate()
                .map(|(at, &value)| {
                    if at % 2 == 0 {
                        value + shift
                    } else {
                        value - shift
                    }
                })
                .collect();
            let computed = resize(
                &t(DType::I8, &shape, &drawn),
                &scale,
                &offset,
                &border,
                mode,
                &output,
            )
            .expect("resized");
            for (at, &value) in computed.values().iter().enumerate() {
                assert!(
                    held.of_element(at).contains(value),
                    "{} {at}: {value} in {:?}",
                    mode.name(),
                    held.of_element(at)
                );
            }
        }
    }
}
