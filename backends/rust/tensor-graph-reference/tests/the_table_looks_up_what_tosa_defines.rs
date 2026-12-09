// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! TABLE of TOSA 1.1.0 looks each element up as its operation function
//! defines, a condition of the specification that does not hold is named,
//! and its bounds hold every element it computes.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{check_table, table, Clause, DType, Operator, Tensor, TensorType};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// A table of 256 `i8_t`, the entry at `i` `(i * 37 + 11) % 256 - 128`.
fn table8() -> Tensor {
    let entries: Vec<i64> = (0..256).map(|i| (i * 37 + 11) % 256 - 128).collect();
    t(DType::I8, &[256], &entries)
}

/// A table of 513 `i16_t`, the entry at `i` `(i * 53) % 2001 - 1000`.
fn table16() -> Tensor {
    let entries: Vec<i64> = (0..513).map(|i| (i * 53) % 2001 - 1000).collect();
    t(DType::I16, &[513], &entries)
}

#[test]
fn an_i8_element_is_the_entry_at_its_value_plus_128() {
    let x = t(DType::I8, &[1, 4], &[0, -128, 127, -1]);
    let looked = table(&x, &table8()).expect("a lookup");
    assert_eq!(looked.dtype(), DType::I8);
    assert_eq!(looked.shape(), &[1, 4]);
    // The entries at 128, 0, 255 and 127.
    assert_eq!(looked.values(), &[11, -117, 102, -26]);
}

#[test]
fn an_i16_element_is_interpolated_between_two_entries_by_its_low_bits() {
    let w = t(DType::I16, &[4], &[0, 32767, -32768, 12345]);
    let looked = table(&w, &table16()).expect("a lookup");
    assert_eq!(looked.dtype(), DType::I32);
    // 0 reads the entry at 256, 562, with no fraction: 562 * 128. 32767
    // reads the entries at 511 and 512, 70 and 123, by 127: 70 * 128 + 53 *
    // 127.
    assert_eq!(looked.values(), &[71936, 15691, -128000, -42163]);
}

#[test]
fn a_table_refuses_what_its_table_and_conditions_refuse() {
    let x = TensorType {
        dtype: DType::I8,
        shape: &[1, 4],
    };
    let refused = |result: Result<(), sce_tensor_graph_reference::Invalid>| {
        let invalid = result.expect_err("refused");
        assert_eq!(invalid.operator, Some(Operator::Table));
        (invalid.clause, invalid.condition)
    };
    assert_eq!(
        refused(check_table(x, &table16(), x)),
        (
            Clause::Signature,
            "in_t, table_t and out_t are i8_t, i8_t and i8_t, or i16_t, i16_t and i32_t"
        )
    );
    let short = t(DType::I8, &[255], &[0; 255]);
    assert_eq!(
        refused(check_table(x, &short, x)),
        (Clause::Require, "length(table) == TABLE_SIZE")
    );
    let square = t(DType::I8, &[16, 16], &[0; 256]);
    assert_eq!(
        refused(check_table(x, &square, x)),
        (Clause::Signature, "table is of rank 1")
    );
    let other = TensorType {
        dtype: DType::I8,
        shape: &[4],
    };
    assert_eq!(
        refused(check_table(x, &table8(), other)),
        (Clause::Signature, "output is of the shape of input1")
    );
    let mut steep: Vec<i64> = vec![0; 513];
    steep[257] = 32767;
    steep[256] = -1;
    let steep = t(DType::I16, &[513], &steep);
    let w = t(DType::I16, &[1], &[5]);
    let invalid = table(&w, &steep).expect_err("the slope leaves i16_t");
    assert_eq!(invalid.clause, Clause::Require);
    assert_eq!(
        invalid.condition,
        "slope >= minimum<int16_t> && slope <= maximum<int16_t>"
    );
    assert!(
        bounds::table(&Bounds::of_type(w.tensor_type()), &steep).is_err(),
        "an input of the whole type reaches the steep segment"
    );
}

#[test]
fn the_bounds_of_a_table_hold_what_it_computes() {
    let ty8 = TensorType {
        dtype: DType::I8,
        shape: &[3],
    };
    let x = Bounds::within(ty8, vec![Interval { least: -1, most: 1 }]).expect("a domain");
    let found = bounds::table(&x, &table8()).expect("bounds");
    // The entries at 127, 128 and 129: -26, 11 and 48.
    assert_eq!(
        found.of_element(0),
        Interval {
            least: -26,
            most: 48
        }
    );

    let ty16 = TensorType {
        dtype: DType::I16,
        shape: &[1],
    };
    let entries = table16();
    let whole = bounds::table(&Bounds::of_type(ty16), &entries).expect("bounds");
    let run = Bounds::within(
        ty16,
        vec![Interval {
            least: 100,
            most: 900,
        }],
    )
    .expect("a domain");
    let part = bounds::table(&run, &entries).expect("bounds");
    for value in (-32768..=32767).step_by(97).chain([100, 900, 32767]) {
        let computed = table(&t(DType::I16, &[1], &[value]), &entries).expect("a lookup");
        let element = computed.values()[0];
        assert!(whole.of_element(0).contains(element), "{value}: {element}");
        if (100..=900).contains(&value) {
            assert!(part.of_element(0).contains(element), "{value}: {element}");
        }
    }
}
