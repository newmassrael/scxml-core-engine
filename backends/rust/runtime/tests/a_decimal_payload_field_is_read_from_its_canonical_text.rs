// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//! A payload field a schema declares `decimal(P, S)` is read from its canonical
//! text and from nothing else (docs/adr/0162, D9; docs/SCE_ACCEPTED_SUBSET.md,
//! section 2.15): every other spelling of a number, and a JSON number, is refused
//! at the field, by the code and the pointer a machine reads.
#![cfg(feature = "std")]

use sce_rust_runtime::event_payload::{
    list_json, optional_json, quote, PayloadFields, PayloadRefusal, RefusalCode,
};
use sce_rust_runtime::portable::decimal::{Decimal, Decimal128, Decimal32, Decimal64};
use sce_rust_runtime::portable::Inline;

/// The field `value` of a payload that gives it the JSON `json`.
fn read<T: Decimal>(json: &str) -> Result<T, PayloadRefusal> {
    PayloadFields::decode(&format!("{{\"value\":{json}}}"))
        .expect("the payload is JSON")
        .decimal("value")
}

/// The refusal of `json` for a `decimal(9, 2)`, held to `code` at the field.
fn refused(json: &str, code: RefusalCode) -> String {
    let refusal = read::<Decimal32<9, 2>>(json).expect_err(json);
    assert_eq!(refusal.code(), code, "{json}: {refusal}");
    assert_eq!(refusal.pointer(), "/value", "{json}");
    assert!(refusal.reason().contains("'value'"), "{json}: {refusal}");
    refusal.reason().to_string()
}

#[test]
fn a_canonical_text_is_read_exactly_and_written_as_the_same_bytes() {
    fn same<T: Decimal>(text: &str, coefficient: i128) {
        let json = format!("\"{text}\"");
        let held: T = read(&json).expect(text);
        assert_eq!(held.coefficient(), coefficient, "{text}");
        assert_eq!(quote(&held.to_string()), json);
    }
    same::<Decimal32<9, 2>>("2.50", 250);
    same::<Decimal32<9, 2>>("-2.50", -250);
    same::<Decimal32<9, 2>>("0.00", 0);
    same::<Decimal32<9, 2>>("-0.01", -1);
    same::<Decimal32<9, 2>>("9999999.99", 999_999_999);
    same::<Decimal32<9, 2>>("-9999999.99", -999_999_999);
    same::<Decimal32<5, 3>>("0.025", 25);
    same::<Decimal32<4, 0>>("7", 7);
    // Past what a binary64 holds, whole or in its fraction.
    same::<Decimal64<18, 0>>("900719925474099301", 900_719_925_474_099_301);
    same::<Decimal128<38, 38>>(
        "0.10000000000000000000000000000000000001",
        10_000_000_000_000_000_000_000_000_000_000_000_001,
    );
}

#[test]
fn every_other_spelling_of_a_number_is_refused_at_the_field() {
    for text in [
        "2.5",
        "2.500",
        "2",
        "+2.50",
        "02.50",
        "-0.00",
        ".50",
        "2.",
        "-",
        "",
        "2.5e0",
        "2.50e0",
        " 2.50",
        "2.50 ",
        "2,50",
        "2.5\u{0660}",
        "1_000.00",
        "NaN",
    ] {
        let why = refused(&format!("\"{text}\""), RefusalCode::BadNumber);
        assert!(
            why.contains(
                "is not the canonical text of a decimal of 9 digits, 2 of them after the point"
            ),
            "{text}: {why}"
        );
    }
}

#[test]
fn a_number_past_the_type_is_refused_and_not_rounded() {
    for text in ["10000000.00", "-10000000.00"] {
        let why = refused(&format!("\"{text}\""), RefusalCode::OutOfRange);
        assert!(why.contains("past the largest value"), "{text}: {why}");
    }
}

#[test]
fn a_json_number_is_no_decimal() {
    for number in ["2.50", "2", "0", "-1", "1e2"] {
        let why = refused(number, RefusalCode::WrongKind);
        assert!(why.contains("is a JSON number"), "{number}: {why}");
    }
}

#[test]
fn a_value_of_another_kind_and_a_missing_field_are_refused() {
    for other in ["true", "[]", "{}"] {
        refused(other, RefusalCode::WrongKind);
    }
    refused("null", RefusalCode::NullNotOptional);
    let refusal = PayloadFields::decode("{\"other\":\"2.50\"}")
        .expect("the payload is JSON")
        .decimal::<Decimal32<9, 2>>("value")
        .expect_err("the field is missing");
    assert_eq!(refusal.code(), RefusalCode::Missing);
}

/// A decimal inside a list and a value that may be absent is read by the same
/// reader, its place named to the element.
#[test]
fn a_decimal_inside_another_value_is_read_and_refused_at_its_place() {
    let list = |json: &str| {
        PayloadFields::decode(&format!("{{\"value\":{json}}}"))
            .expect("the payload is JSON")
            .field("value")?
            .list::<_, 3, Inline>(|v| v.optional(|v| v.decimal::<Decimal32<9, 2>>()))
    };
    let json = "[\"2.50\",null,\"-0.05\"]";
    let held = list(json).expect("each element is a decimal or absent");
    assert_eq!(
        list_json(held.iter(), |h| optional_json(h.as_ref(), |h| quote(
            &h.to_string()
        ))),
        json
    );
    let refusal = list("[\"2.50\",\"2.5\"]").expect_err("the second is not canonical");
    assert_eq!(refusal.pointer(), "/value/1");
    assert_eq!(refusal.code(), RefusalCode::BadNumber);
}
