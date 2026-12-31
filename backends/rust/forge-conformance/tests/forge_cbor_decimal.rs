// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// docs/adr/0162, D8 — a CBOR map of decimals, generated for Rust from
// `tests/forge/conformance/codec_cbor_decimal/codec_cbor_decimal.scxml` with the
// record and the union it reaches, and held to the corpus
// (`tests/forge/conformance/numerical_reference.json`, `codec_cbor_decimal`):
// each case written in its one form and read back, each other decimal fraction
// of a value read to that value and written again in the one form, and each
// input that is no value of its type refused by the name of its class, leaving
// the cursor where it was.
//
// A decimal is written in the corpus as its canonical text (D9), which the
// type's own reader reads.
#![cfg(feature = "alloc")]

use core::fmt::Debug;
use core::str::FromStr;

// Each generated unit is a sibling module, as the codec names it
// (`use super::<module>;`). A unit's API is offered whether or not this test
// reads it.
#[allow(dead_code)]
mod cbor_decimal_kind {
    include!(concat!(env!("OUT_DIR"), "/cbor_decimal_kind.rs"));
}

#[allow(dead_code)]
mod cbor_decimal_line {
    include!(concat!(env!("OUT_DIR"), "/cbor_decimal_line.rs"));
}

#[allow(dead_code)]
mod cbor_decimal_charge {
    include!(concat!(env!("OUT_DIR"), "/cbor_decimal_charge.rs"));
}

#[allow(dead_code)]
mod codec_cbor_decimal {
    include!(concat!(env!("OUT_DIR"), "/codec_cbor_decimal.rs"));
}

use cbor_decimal_charge::CborDecimalCharge as Charge;
use cbor_decimal_line::CborDecimalLinePayload as Line;
use codec_cbor_decimal::CodecCborDecimal;
use sce_forge_runtime::codec::{BoundedList, CodecError, SceCursor};
use sce_rust_runtime::record_cbor;
use serde_json::Value;

/// The corpus's entry of the codec.
fn corpus() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: Value = serde_json::from_str(&text).expect("the reference is JSON");
    reference["codecs"]["codec_cbor_decimal"].clone()
}

/// The rows of the corpus's entry under `key`, at least one.
fn rows<'c>(corpus: &'c Value, key: &str) -> &'c [Value] {
    let rows = corpus[key]
        .as_array()
        .unwrap_or_else(|| panic!("the corpus holds its {key}"));
    assert!(!rows.is_empty(), "the corpus holds {key}");
    rows
}

fn bytes_of(v: &Value) -> Vec<u8> {
    v.as_array()
        .expect("bytes are an array")
        .iter()
        .map(|b| {
            b.as_u64()
                .and_then(|b| u8::try_from(b).ok())
                .expect("a byte")
        })
        .collect()
}

/// The value the text `v` writes, a decimal's canonical text or an integer's
/// digits.
fn spelled<T: FromStr<Err: Debug>>(v: &Value) -> T {
    let text = v.as_str().expect("a number is written as its text");
    text.parse()
        .unwrap_or_else(|e| panic!("{text} is no value of its type: {e:?}"))
}

/// `v` read by `each`, or `None` where it is absent: a field or an entry left
/// out reads as `null`.
fn present<T>(v: &Value, each: impl Fn(&Value) -> T) -> Option<T> {
    (!v.is_null()).then(|| each(v))
}

fn line(v: &Value) -> Line {
    Line {
        price: spelled(&v["price"]),
        weight: present(&v["weight"], spelled),
        fee: spelled(&v["fee"]),
    }
}

/// A value of the union: an object of one member, named by its case.
fn charge(v: &Value) -> Charge {
    let object = v.as_object().expect("a union is an object");
    assert_eq!(object.len(), 1, "a union is an object of one member: {v}");
    let (case, record) = object.iter().next().expect("one member");
    match case.as_str() {
        "waived" => Charge::Waived,
        "priced" => Charge::Priced(line(record)),
        other => panic!("no case is named {other}"),
    }
}

/// The value the corpus writes as `v`.
fn value(v: &Value) -> CodecCborDecimal {
    CodecCborDecimal {
        amount: present(&v["amount"], spelled),
        ratio: present(&v["ratio"], spelled),
        rate: present(&v["rate"], spelled),
        whole: present(&v["whole"], spelled),
        wide: present(&v["wide"], spelled),
        most: present(&v["most"], spelled),
        fine: present(&v["fine"], spelled),
        rates: present(&v["rates"], |rates| {
            let rates = rates.as_array().expect("a list is an array");
            BoundedList::try_from_iter(rates.iter().map(|rate| present(rate, spelled)))
                .expect("the case is within the list's bound")
        }),
        line: present(&v["line"], line),
        charge: present(&v["charge"], charge),
        count: present(&v["count"], spelled),
    }
}

/// The refusal the corpus names `name` (docs/adr/0101, section 3.3).
fn refusal(name: &Value) -> CodecError {
    match name.as_str().expect("a refusal is named") {
        "need-more-bytes" => CodecError::NeedMoreBytes,
        "cbor-malformed" => CodecError::CborMalformed,
        "cbor-wrong-type" => CodecError::CborWrongType,
        "cbor-out-of-range" => CodecError::CborOutOfRange,
        other => panic!("no refusal of this codec's decode is named {other}"),
    }
}

/// Every vector of D8 is a case. The encode refuses no value, so it returns
/// the bytes and no result.
#[test]
fn every_decimal_is_written_as_one_decimal_fraction_and_read_back() {
    let corpus = corpus();
    for case in rows(&corpus, "cases") {
        let why = &case["note"];
        let want = value(&case["decoded"]);
        let bytes = bytes_of(&case["encoded"]);
        assert_eq!(want.encode_to_vec(), bytes, "{why}");
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(CodecCborDecimal::decode(&mut cursor), Ok(want), "{why}");
        assert_eq!(cursor.remaining(), 0, "{why}: read whole");
    }
}

#[test]
fn another_decimal_fraction_of_a_value_is_read_and_written_in_its_one_form() {
    let corpus = corpus();
    for variant in rows(&corpus, "variants") {
        let why = &variant["why"];
        let bytes = bytes_of(&variant["encoded"]);
        let canonical = bytes_of(&variant["canonical"]);
        assert_ne!(bytes, canonical, "{why}: the encode never writes it");
        let read = CodecCborDecimal::decode(&mut SceCursor::new(&bytes))
            .unwrap_or_else(|e| panic!("{why}: refused with {e:?}"));
        assert_eq!(read, value(&variant["decoded"]), "{why}");
        assert_eq!(read.encode_to_vec(), canonical, "{why}");
    }
}

/// The type of the record under `line` as the build describes it to the record
/// codec: its second revision's fee reads 0.50 in a map of the first.
const LINE: &str = r#"{"record":[["fee",false,{"decimal":{"precision":5,"scale":2}},"c482211832"],["price",false,{"decimal":{"precision":9,"scale":2}},null],["weight",true,{"decimal":{"precision":9,"scale":3}},null]]}"#;

/// A record signed by name and a fact of a journal are written by the runtime's
/// record codec, and a peer reads them with the printed one (docs/adr/0162,
/// D10): the two write one set of bytes for a record of decimals, and each reads
/// what the other wrote.
#[test]
fn the_record_codec_writes_the_bytes_of_the_printed_codec() {
    let corpus = corpus();
    let mut held = 0;
    for row in rows(&corpus, "cases")
        .iter()
        .chain(rows(&corpus, "variants"))
    {
        let mut record = row["decoded"]["line"].clone();
        let Some(fields) = record.as_object_mut() else {
            continue;
        };
        held += 1;
        // The payload of a record holds every field, an absent one as null.
        fields.entry("weight").or_insert(Value::Null);

        let printed = value(&serde_json::json!({ "line": &record })).encode_to_vec();
        let map = printed
            .strip_prefix(&[0xa1, 0x08])
            .expect("a map of the one entry under key 8");
        assert_eq!(
            record_cbor::encode(&record.to_string(), LINE).as_deref(),
            Ok(map),
            "{record}: one set of bytes"
        );
        let read = record_cbor::decode(map, LINE)
            .unwrap_or_else(|e| panic!("{record}: the record codec reads it: {e}"));
        let read: Value = serde_json::from_str(&read).expect("a record is JSON");
        assert_eq!(read, record, "the record codec's value");
    }
    assert!(held >= 3, "the corpus holds a record of decimals");

    // {"price": 2.50}, a map of the first revision, reads the fee's default.
    let first = [
        0xa1, 0x65, b'p', b'r', b'i', b'c', b'e', 0xc4, 0x82, 0x21, 0x18, 0xfa,
    ];
    assert_eq!(
        record_cbor::decode(&first, LINE).as_deref(),
        Ok(r#"{"fee":"0.50","price":"2.50","weight":null}"#)
    );
}

/// A fraction that is no value of the type is refused and never rounded, and a
/// bignum stays refused where an integer type stands.
#[test]
fn what_is_no_value_of_the_type_is_refused_by_the_name_of_its_class() {
    let corpus = corpus();
    for reject in rows(&corpus, "rejects") {
        let why = &reject["why"];
        let bytes = bytes_of(&reject["encoded"]);
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            CodecCborDecimal::decode(&mut cursor),
            Err(refusal(&reject["error"])),
            "{why}"
        );
        assert_eq!(cursor.remaining(), bytes.len(), "{why}: the cursor moved");
    }
}
