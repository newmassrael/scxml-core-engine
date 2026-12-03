// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//! A typed value is written as one JSON text (docs/adr/0185, D7): what each of
//! the Rust writers of a typed value writes for the same value, and what the
//! Rust lift reads of the text one of them writes.
//!
//! Three writers write a typed record's JSON on Rust, each called by generated
//! code in its own shape, which each test here calls the runtime in:
//!
//! - the inject seam of a schema of entries (`rust_record_wire_of`,
//!   `sce-build/src/forge/generator.rs`): one `format_args!` of the fields in
//!   declared order, through `payload_wire`;
//! - the inject seam of a composed schema (`RustCarrier::Json`): the runtime's
//!   `record_json`, each number written by `to_string()`;
//! - a `<send>`'s composed param (`RustCarrier::ScriptValue`): the parameter
//!   writer, a `float32` widened to `f64` first.
//!
//! Each test pins what its writer writes for a value and names the step of
//! docs/adr/0185's "Order of work" that moves it onto the one text, `ARCHITECTURE.md`'s
//! "JSON Object Key Order" and "JSON Number Text": a member order of the bytes of
//! the names, and a float by its own shortest digits in ECMAScript's notation.
//! A test of a text that is not yet the one text says so in its name.
#![cfg(feature = "std")]

use std::collections::BTreeMap;

use sce_rust_runtime::event_payload::{record_json, PayloadFields, RefusalCode};
use sce_rust_runtime::helpers::event_data::build_json_from_typed_params;
use sce_rust_runtime::{payload_wire, ScriptValue};

/// The entry seam's text of a record whose schema declares `b` before `a`, in
/// the shape the generator writes it: the fields in declared order, each after
/// `", "`, a number as `Display` writes it.
fn entry_seam<B: std::fmt::Display, A: std::fmt::Display>(b: B, a: A) -> String {
    payload_wire(format_args!("{{\"b\":{}, \"a\":{}}}", b, a))
}

/// The composed seam's text of the same record: `record_json` over the members
/// the generator hands it in declared order, each number by `to_string()`.
fn composed_seam(b: String, a: String) -> String {
    record_json(vec![("b", b), ("a", a)])
}

/// The parameter writer's text of one param `x` holding `value`.
fn send_param(value: ScriptValue) -> String {
    let mut params = BTreeMap::new();
    params.insert("x".to_string(), vec![value]);
    build_json_from_typed_params(&params)
}

#[test]
fn the_entry_seam_writes_the_declared_order_with_a_space_until_step_8() {
    assert_eq!(entry_seam(2_u32, 1_u32), r#"{"b":2, "a":1}"#);
}

#[test]
fn the_composed_seam_writes_the_members_in_the_order_of_their_bytes() {
    assert_eq!(
        composed_seam(2_u32.to_string(), 1_u32.to_string()),
        r#"{"a":1,"b":2}"#
    );
}

#[test]
fn the_send_param_writes_its_object_in_the_order_of_its_bytes() {
    let mut params = BTreeMap::new();
    params.insert("b".to_string(), vec![ScriptValue::Int(2)]);
    params.insert("a".to_string(), vec![ScriptValue::Int(1)]);
    assert_eq!(build_json_from_typed_params(&params), r#"{"a":1,"b":2}"#);
}

#[test]
fn the_seams_write_a_float32_by_display_until_step_3() {
    // `Display` writes the binary32's own shortest digits, and never an
    // exponent: `f32::MAX` is thirty-nine digits where ECMAScript's notation
    // writes `3.4028235e+38`, and the values that are not finite are words that
    // are not JSON.
    for (value, written) in [
        (0.1_f32, "0.1"),
        (f32::MAX, "340282350000000000000000000000000000000"),
        (-0.0_f32, "-0"),
        (f32::NAN, "NaN"),
    ] {
        assert_eq!(
            entry_seam(value, 1_u32),
            format!("{{\"b\":{written}, \"a\":1}}")
        );
        assert_eq!(
            composed_seam(value.to_string(), 1_u32.to_string()),
            format!("{{\"a\":1,\"b\":{written}}}")
        );
    }
}

#[test]
fn the_seams_write_a_float64_by_display_until_step_3() {
    for (value, written) in [
        (1e21_f64, "1000000000000000000000"),
        (1e-7_f64, "0.0000001"),
    ] {
        assert_eq!(
            entry_seam(value, 1_u32),
            format!("{{\"b\":{written}, \"a\":1}}")
        );
        assert_eq!(
            composed_seam(value.to_string(), 1_u32.to_string()),
            format!("{{\"a\":1,\"b\":{written}}}")
        );
    }
}

#[test]
fn the_send_param_writes_a_float32_by_its_doubles_digits_until_step_9() {
    // The composed walk widens a `float32` to the `f64` that holds it exactly,
    // whose shortest digits are not the single's own.
    for (value, written) in [
        (0.1_f32, "0.10000000149011612"),
        (f32::MAX, "3.4028234663852886e+38"),
        (-0.0_f32, "0"),
        (f32::NAN, "null"),
    ] {
        assert_eq!(
            send_param(ScriptValue::Double(f64::from(value))),
            format!("{{\"x\":{written}}}")
        );
    }
}

#[test]
fn the_send_param_writes_a_float64_by_ecmascripts_notation() {
    for (value, written) in [(1e21_f64, "1e+21"), (1e-7_f64, "1e-7")] {
        assert_eq!(
            send_param(ScriptValue::Double(value)),
            format!("{{\"x\":{written}}}")
        );
    }
}

#[test]
fn the_lift_refuses_the_shortest_spelling_of_the_largest_single_until_step_3() {
    // `3.4028235e38` is the binary32 `f32::MAX` by its own shortest digits; read
    // through a binary64 it is past `f32::MAX`, and refused.
    let refusal = PayloadFields::decode(r#"{"x":3.4028235e38}"#)
        .expect("one JSON object")
        .float32("x")
        .expect_err("read through a binary64, past the largest single");
    assert_eq!(refusal.code(), RefusalCode::OutOfRange);
}
