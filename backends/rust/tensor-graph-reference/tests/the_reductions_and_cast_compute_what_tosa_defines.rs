// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The reductions and CAST of TOSA 1.1.0 compute what their operation
//! functions define, a condition of the specification that does not hold is
//! named, and their bounds hold every element they compute.

use sce_tensor_graph_reference::bounds::{self, Bounds, Interval};
use sce_tensor_graph_reference::{
    cast, check_cast, check_reduce, reduce, Clause, DType, Invalid, Operator, Reduction, Tensor,
    TensorType,
};

/// The tensor of `dtype` and `shape` whose elements are `values`.
fn t(dtype: DType, shape: &[usize], values: &[i64]) -> Tensor {
    Tensor::new(dtype, shape, values.to_vec()).expect("a tensor of the type")
}

/// The type of a value of `dtype` and `shape`.
fn ty(dtype: DType, shape: &[usize]) -> TensorType<'_> {
    TensorType { dtype, shape }
}

/// The elements of a computed tensor, which must be of `dtype` and `shape`.
fn values_of(computed: Result<Tensor, Invalid>, dtype: DType, shape: &[usize]) -> Vec<i64> {
    let tensor = computed.expect("the operator computes");
    assert_eq!(tensor.dtype(), dtype);
    assert_eq!(tensor.shape(), shape);
    tensor.values().to_vec()
}

/// The condition a refused operator names, of `operator` and `clause`.
fn refused(invalid: Invalid, operator: Operator, clause: Clause) -> &'static str {
    assert_eq!(invalid.operator, Some(operator));
    assert_eq!(invalid.clause, clause);
    invalid.condition
}

#[test]
fn a_reduction_folds_each_element_along_its_axis() {
    let x = t(DType::I8, &[2, 3], &[5, -7, 100, -128, 0, 3]);
    assert_eq!(
        values_of(reduce(Reduction::Max, &x, 1, &[2, 1]), DType::I8, &[2, 1]),
        [100, 3]
    );
    assert_eq!(
        values_of(reduce(Reduction::Min, &x, 0, &[1, 3]), DType::I8, &[1, 3]),
        [-128, -7, 3]
    );
    let s = t(DType::I32, &[2, 3], &[1, 2, 3, -10, 20, -30]);
    assert_eq!(
        values_of(reduce(Reduction::Sum, &s, 1, &[2, 1]), DType::I32, &[2, 1]),
        [6, -20]
    );
    let p = t(DType::Bool, &[2, 3], &[1, 1, 0, 1, 1, 1]);
    assert_eq!(
        values_of(reduce(Reduction::All, &p, 1, &[2, 1]), DType::Bool, &[2, 1]),
        [0, 1]
    );
    assert_eq!(
        values_of(reduce(Reduction::Any, &p, 0, &[1, 3]), DType::Bool, &[1, 3]),
        [1, 1, 1]
    );
    // Along an axis of no element each is the value its accumulator starts at.
    let none = t(DType::I16, &[2, 0], &[]);
    assert_eq!(
        values_of(
            reduce(Reduction::Max, &none, 1, &[2, 1]),
            DType::I16,
            &[2, 1]
        ),
        [-32768, -32768]
    );
    assert_eq!(
        values_of(
            reduce(Reduction::Min, &none, 1, &[2, 1]),
            DType::I16,
            &[2, 1]
        ),
        [32767, 32767]
    );
}

#[test]
fn a_reduction_refuses_what_its_table_and_conditions_refuse() {
    let s = t(DType::I32, &[1, 2], &[i64::from(i32::MAX), 1]);
    assert_eq!(
        refused(
            reduce(Reduction::Sum, &s, 1, &[1, 1]).expect_err("the sum leaves i32_t"),
            Operator::ReduceSum,
            Clause::Require
        ),
        "apply_add_s: a + b is a value of in_t"
    );
    let x = ty(DType::I8, &[2, 3]);
    assert_eq!(
        refused(
            check_reduce(Reduction::Sum, x, 1, ty(DType::I8, &[2, 1])).expect_err("i8_t"),
            Operator::ReduceSum,
            Clause::Signature
        ),
        "in_out_t is i32_t"
    );
    assert_eq!(
        refused(
            check_reduce(Reduction::All, x, 1, ty(DType::I8, &[2, 1])).expect_err("i8_t"),
            Operator::ReduceAll,
            Clause::Signature
        ),
        "in_out_t is bool_t"
    );
    assert_eq!(
        refused(
            check_reduce(Reduction::Max, x, 2, ty(DType::I8, &[2, 1])).expect_err("no axis 2"),
            Operator::ReduceMax,
            Clause::ErrorIf
        ),
        "axis < 0 || axis >= rank(shape1)"
    );
    assert_eq!(
        refused(
            check_reduce(Reduction::Max, x, 1, ty(DType::I8, &[2, 3])).expect_err("not 1"),
            Operator::ReduceMax,
            Clause::ErrorIf
        ),
        "shape[axis] != 1"
    );
    assert_eq!(
        refused(
            check_reduce(Reduction::Max, x, 1, ty(DType::I8, &[2])).expect_err("rank 1"),
            Operator::ReduceMax,
            Clause::Signature
        ),
        "output is of the rank of input"
    );
    assert_eq!(
        refused(
            check_reduce(Reduction::Min, x, 1, ty(DType::I8, &[3, 1])).expect_err("not 2"),
            Operator::ReduceMin,
            Clause::Signature
        ),
        "output is of the shape of input along every dimension but axis"
    );
    assert_eq!(
        check_reduce(Reduction::Min, x, 0, ty(DType::I8, &[1, 3])),
        Ok(())
    );
    assert_eq!(Reduction::of(Operator::ReduceAny), Some(Reduction::Any));
    assert_eq!(Reduction::of(Operator::Argmax), None);
    assert_eq!(Reduction::Sum.operator(), Operator::ReduceSum);
}

#[test]
fn a_cast_converts_each_element_as_its_pair_of_types_does() {
    let wide = t(DType::I32, &[4], &[300, -1, 127, -129]);
    // Truncated to i8_t: 300 is 44, -129 is 127.
    assert_eq!(
        values_of(cast(&wide, DType::I8, false), DType::I8, &[4]),
        [44, -1, 127, 127]
    );
    assert_eq!(
        values_of(cast(&wide, DType::Bool, false), DType::Bool, &[4]),
        [1, 1, 1, 1]
    );
    let narrow = t(DType::I8, &[3], &[-1, 0, 100]);
    assert_eq!(
        values_of(cast(&narrow, DType::I32, false), DType::I32, &[3]),
        [-1, 0, 100]
    );
    // Zero extended: -1 of i8_t reads 255.
    assert_eq!(
        values_of(cast(&narrow, DType::I16, true), DType::I16, &[3]),
        [255, 0, 100]
    );
    assert_eq!(
        values_of(cast(&narrow, DType::Bool, false), DType::Bool, &[3]),
        [1, 0, 1]
    );
    let p = t(DType::Bool, &[2], &[1, 0]);
    assert_eq!(
        values_of(cast(&p, DType::I16, false), DType::I16, &[2]),
        [1, 0]
    );
    assert_eq!(
        refused(
            check_cast(ty(DType::I8, &[2]), false, ty(DType::I8, &[2])).expect_err("one type"),
            Operator::Cast,
            Clause::Signature
        ),
        "in_t and out_t are bool_t and an integer, an integer and bool_t, or two integers of \
         different widths"
    );
    assert_eq!(
        refused(
            check_cast(ty(DType::Bool, &[2]), true, ty(DType::I8, &[2])).expect_err("unsigned"),
            Operator::Cast,
            Clause::ErrorIf
        ),
        "input_unsigned && !is_integer<in_t>()"
    );
    assert_eq!(
        refused(
            check_cast(ty(DType::I8, &[2]), false, ty(DType::I32, &[3])).expect_err("shape"),
            Operator::Cast,
            Clause::Signature
        ),
        "output is of the shape of input"
    );
}

#[test]
fn the_bounds_of_a_reduction_and_a_cast_hold_what_they_compute() {
    let within = |dtype, least, most| {
        Bounds::within(ty(dtype, &[2, 3]), vec![Interval { least, most }]).expect("a domain")
    };
    let s = within(DType::I32, -1000, 1000);
    let sum = bounds::reduce(Reduction::Sum, &s, 1, &[2, 1]).expect("in i32_t");
    assert_eq!(
        sum.of_element(1),
        Interval {
            least: -3000,
            most: 3000
        }
    );
    let whole = Bounds::of_type(ty(DType::I32, &[2, 3]));
    assert!(
        bounds::reduce(Reduction::Sum, &whole, 1, &[2, 1]).is_err(),
        "a sum of two values of i32_t may leave it"
    );
    let x = within(DType::I8, -5, 9);
    let most = bounds::reduce(Reduction::Max, &x, 0, &[1, 3]).expect("a maximum");
    assert_eq!(most.of_element(2), Interval { least: -5, most: 9 });
    let p = Bounds::of_type(ty(DType::Bool, &[2, 3]));
    let all = bounds::reduce(Reduction::All, &p, 1, &[2, 1]).expect("a conjunction");
    assert_eq!(all.of_element(0), Interval { least: 0, most: 1 });

    let narrow = bounds::cast(&within(DType::I32, 100, 200), DType::I8, false).expect("a cast");
    // 100 to 200 wraps past 127 in i8_t, so every value of it.
    assert_eq!(narrow.of_element(0), Interval::of_type(DType::I8));
    let kept = bounds::cast(&within(DType::I32, -100, 100), DType::I8, false).expect("a cast");
    assert_eq!(
        kept.of_element(0),
        Interval {
            least: -100,
            most: 100
        }
    );
    let unsigned = bounds::cast(&x, DType::I32, true).expect("a cast");
    assert_eq!(
        unsigned.of_element(0),
        Interval {
            least: 0,
            most: 255
        }
    );
    let positive = bounds::cast(&within(DType::I32, 1, 9), DType::Bool, false).expect("a cast");
    assert_eq!(positive.of_element(0), Interval::exactly(1));

    for value in [-128, -77, -5, 0, 9, 127] {
        let tensor = t(DType::I8, &[2, 3], &[value; 6]);
        for (out_t, input_unsigned) in [
            (DType::I32, true),
            (DType::I32, false),
            (DType::I16, true),
            (DType::Bool, false),
        ] {
            let found = bounds::cast(
                &Bounds::of_type(ty(DType::I8, &[2, 3])),
                out_t,
                input_unsigned,
            )
            .expect("a cast");
            let computed = cast(&tensor, out_t, input_unsigned).expect("a cast");
            for (offset, &element) in computed.values().iter().enumerate() {
                assert!(
                    found.of_element(offset).contains(element),
                    "{value} to {out_t:?}, unsigned {input_unsigned}: {element}"
                );
            }
        }
    }
}
