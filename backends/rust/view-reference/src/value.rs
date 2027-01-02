// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value of the language as the reference evaluator holds it, its one total
//! comparison (docs/adr/0151, D2), and its one deterministic CBOR form
//! (docs/adr/0101), whose bytes D7's statement is of.

use core::cmp::Ordering;

use sce_portable_bytes::compare::{bytes, integer, list, then, truth};
use sce_portable_bytes::decimal::exact;
use serde::{Deserialize, Serialize};

use crate::float;

/// A value: a number, a truth, a text, bytes, a list, a record, or the absent
/// value of an optional type.
///
/// A decimal is its coefficient at its scale, the integer `value 10^scale`
/// (docs/adr/0162, D2), so two of one type are one value exactly when their
/// coefficients are, and two of two scales when the numbers they denote are.
///
/// An enum's value is the integer its document declares for it (docs/adr/0047),
/// which is the order D2 gives it. A floating number is held as its bits, every
/// NaN as the one NaN docs/adr/0101 writes, so two values are one value exactly
/// when their deterministic forms are one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum Value {
    /// An optional value that is not there, the right side of a left join
    /// that met no row among them (docs/adr/0055).
    Absent,
    Bool(bool),
    /// An integer of any width the language has, and an enum's number.
    Int(i128),
    /// A `float32`, by its bits.
    F32(u32),
    /// A `float64`, by its bits.
    F64(u64),
    /// A decimal of `scale` fraction digits, `coefficient 10^-scale`: at most
    /// 38 digits, of which at most 38 follow the point (docs/adr/0162, D1).
    Decimal {
        /// Written as a text of its digits: a reader of a plan holds it in no
        /// number past 64 bits.
        #[serde(with = "digits")]
        coefficient: i128,
        scale: u8,
    },
    Text(String),
    Bytes(Vec<u8>),
    List(Vec<Value>),
    /// A record's fields, in the order its schema declares them.
    Record(Vec<(String, Value)>),
}

impl Value {
    /// A `float64`, a NaN as the one NaN.
    pub fn f64(x: f64) -> Self {
        Self::F64(float::canonical64(x).to_bits())
    }

    /// A `float32`, a NaN as the one NaN.
    pub fn f32(x: f32) -> Self {
        Self::F32(float::canonical32(x).to_bits())
    }

    /// The field `name` of a record, absent where the record holds none or
    /// the value is absent itself.
    pub fn field(&self, name: &str) -> Value {
        match self {
            Self::Record(fields) => fields
                .iter()
                .find(|(field, _)| field == name)
                .map_or(Value::Absent, |(_, value)| value.clone()),
            _ => Value::Absent,
        }
    }

    /// Whether the value is there.
    pub fn is_present(&self) -> bool {
        !matches!(self, Self::Absent)
    }

    /// The position of the value's kind among the kinds, the tag of a value of
    /// several shapes: an absent value first, as D2 places it.
    fn kind(&self) -> i128 {
        match self {
            Self::Absent => 0,
            Self::Bool(_) => 1,
            Self::Int(_) => 2,
            Self::F32(_) => 3,
            Self::F64(_) => 4,
            Self::Decimal { .. } => 5,
            Self::Text(_) => 6,
            Self::Bytes(_) => 7,
            Self::List(_) => 8,
            Self::Record(_) => 9,
        }
    }

    /// The deterministic CBOR form of the value (docs/adr/0101; RFC 8949,
    /// section 4.2.1): an integer, a length and a count in the shortest head,
    /// a floating number in the shortest of half, single and double precision
    /// that holds it exactly and a NaN as `f9 7e 00`, a decimal the decimal
    /// fraction of its scale (docs/adr/0162, D8), a record a map of its
    /// present fields keyed by their names, the keys in the order of their
    /// encoded bytes, and an absent element of a list `null`.
    pub fn cbor(&self) -> Vec<u8> {
        let mut out = Vec::new();
        encode(self, &mut out);
        out
    }
}

/// A coefficient as the text of its digits.
mod digits {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(coefficient: &i128, out: S) -> Result<S::Ok, S::Error> {
        out.collect_str(coefficient)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<i128, D::Error> {
        String::deserialize(from)?.parse().map_err(D::Error::custom)
    }
}

/// D2's comparison: two values are one value exactly when it says equal.
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        compare(self, other) == Ordering::Equal
    }
}

impl Eq for Value {}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(self, other)
    }
}

/// The one total comparison of every value (docs/adr/0151, D2): an absent
/// value before every value there; `false` before `true`; an integer by its
/// number; a floating number by IEEE 754-2019 totalOrder, `-0` before `+0`
/// and the one NaN after the positive infinity; a decimal by the number it
/// denotes, whatever its scale (docs/adr/0162, D2); a text by its code points,
/// which is the order of its UTF-8 bytes, and bytes as unsigned bytes, a
/// prefix first; a list by its elements, a prefix first; a record by its fields
/// in the order its schema declares them. Two values of different kinds, which
/// no value of one type holds, are told apart by their kinds.
pub fn compare(a: &Value, b: &Value) -> Ordering {
    then(
        integer(a.kind(), b.kind()),
        match (a, b) {
            (Value::Bool(a), Value::Bool(b)) => truth(*a, *b),
            (Value::Int(a), Value::Int(b)) => integer(*a, *b),
            (Value::F32(a), Value::F32(b)) => float::total_order32(*a, *b),
            (Value::F64(a), Value::F64(b)) => float::total_order64(*a, *b),
            (
                Value::Decimal {
                    coefficient: a,
                    scale: of_a,
                },
                Value::Decimal {
                    coefficient: b,
                    scale: of_b,
                },
            ) => exact::compare(*a, u32::from(*of_a), *b, u32::from(*of_b)),
            (Value::Text(a), Value::Text(b)) => bytes(a.as_bytes(), b.as_bytes()),
            (Value::Bytes(a), Value::Bytes(b)) => bytes(a, b),
            (Value::List(a), Value::List(b)) => {
                list(a.len(), b.len(), |at| compare(&a[at], &b[at]))
            }
            (Value::Record(a), Value::Record(b)) => {
                list(a.len(), b.len(), |at| compare(&a[at].1, &b[at].1))
            }
            _ => Ordering::Equal,
        },
    )
}

/// The head of a CBOR item of the major type `major` and the argument
/// `argument`, in its shortest form.
fn head(major: u8, argument: u64, out: &mut Vec<u8>) {
    let major = major << 5;
    if argument < 24 {
        out.push(major | argument as u8);
    } else if argument <= u64::from(u8::MAX) {
        out.push(major | 24);
        out.push(argument as u8);
    } else if argument <= u64::from(u16::MAX) {
        out.push(major | 25);
        out.extend_from_slice(&(argument as u16).to_be_bytes());
    } else if argument <= u64::from(u32::MAX) {
        out.push(major | 26);
        out.extend_from_slice(&(argument as u32).to_be_bytes());
    } else {
        out.push(major | 27);
        out.extend_from_slice(&argument.to_be_bytes());
    }
}

/// An integer: major type 0 for one at or above zero, 1 for one below, and a
/// bignum (tags 2 and 3, RFC 8949 section 3.4.3) past 64 bits.
fn encode_integer(n: i128, out: &mut Vec<u8>) {
    let (major, magnitude) = if n >= 0 {
        (0u8, n as u128)
    } else {
        (1u8, (-1 - n) as u128)
    };
    match u64::try_from(magnitude) {
        Ok(small) => head(major, small, out),
        Err(_) => {
            head(6, 2 + u64::from(major), out);
            let be = magnitude.to_be_bytes();
            let first = be.iter().position(|b| *b != 0).unwrap_or(be.len());
            head(2, (be.len() - first) as u64, out);
            out.extend_from_slice(&be[first..]);
        }
    }
}

/// A floating number, in the shortest of half, single and double precision
/// that holds it exactly; a NaN as `f9 7e 00`.
fn encode_float(x: f64, out: &mut Vec<u8>) {
    if x.is_nan() {
        out.extend_from_slice(&[0xf9, 0x7e, 0x00]);
    } else if let Some(half) = float::exact_half(x) {
        out.push(0xf9);
        out.extend_from_slice(&half.to_be_bytes());
    } else if f64::from(x as f32).to_bits() == x.to_bits() {
        out.push(0xfa);
        out.extend_from_slice(&(x as f32).to_bits().to_be_bytes());
    } else {
        out.push(0xfb);
        out.extend_from_slice(&x.to_bits().to_be_bytes());
    }
}

fn encode(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Absent => out.push(0xf6),
        Value::Bool(false) => out.push(0xf4),
        Value::Bool(true) => out.push(0xf5),
        Value::Int(n) => encode_integer(*n, out),
        Value::F32(bits) => encode_float(f64::from(f32::from_bits(*bits)), out),
        Value::F64(bits) => encode_float(f64::from_bits(*bits), out),
        // `4([-scale, coefficient])` (RFC 8949, section 3.4.4), the exponent
        // the type's whatever the value.
        Value::Decimal { coefficient, scale } => {
            head(6, 4, out);
            head(4, 2, out);
            encode_integer(-i128::from(*scale), out);
            encode_integer(*coefficient, out);
        }
        Value::Text(text) => {
            head(3, text.len() as u64, out);
            out.extend_from_slice(text.as_bytes());
        }
        Value::Bytes(data) => {
            head(2, data.len() as u64, out);
            out.extend_from_slice(data);
        }
        Value::List(items) => {
            head(4, items.len() as u64, out);
            for item in items {
                encode(item, out);
            }
        }
        Value::Record(fields) => {
            let mut entries: Vec<(Vec<u8>, Vec<u8>)> = fields
                .iter()
                .filter(|(_, value)| value.is_present())
                .map(|(name, value)| {
                    let mut key = Vec::new();
                    head(3, name.len() as u64, &mut key);
                    key.extend_from_slice(name.as_bytes());
                    (key, value.cbor())
                })
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            head(5, entries.len() as u64, out);
            for (key, value) in entries {
                out.extend_from_slice(&key);
                out.extend_from_slice(&value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn an_integer_and_a_length_are_in_their_shortest_head() {
        assert_eq!(hex(&Value::Int(23).cbor()), "17");
        assert_eq!(hex(&Value::Int(24).cbor()), "1818");
        assert_eq!(hex(&Value::Int(1500).cbor()), "1905dc");
        assert_eq!(hex(&Value::Int(-1).cbor()), "20");
        assert_eq!(hex(&Value::Int(-500).cbor()), "3901f3");
        assert_eq!(hex(&Value::Text("A1".into()).cbor()), "624131");
    }

    #[test]
    fn a_float_is_in_its_shortest_exact_width() {
        assert_eq!(hex(&Value::f64(1.5).cbor()), "f93e00");
        assert_eq!(hex(&Value::f64(-0.0).cbor()), "f98000");
        assert_eq!(hex(&Value::f64(f64::INFINITY).cbor()), "f97c00");
        assert_eq!(hex(&Value::f64(f64::NAN).cbor()), "f97e00");
        assert_eq!(hex(&Value::f64(100000.0).cbor()), "fa47c35000");
        assert_eq!(hex(&Value::f64(1.1).cbor()), "fb3ff199999999999a");
        assert_eq!(hex(&Value::f32(1.5).cbor()), "f93e00");
    }

    fn decimal(coefficient: i128, scale: u8) -> Value {
        Value::Decimal { coefficient, scale }
    }

    /// docs/adr/0162, D8: the decimal fraction of the type's scale, its
    /// mantissa a bignum past 64 bits.
    #[test]
    fn a_decimal_is_the_decimal_fraction_of_its_scale() {
        assert_eq!(hex(&decimal(250, 2).cbor()), "c4822118fa");
        assert_eq!(hex(&decimal(-250, 2).cbor()), "c4822138f9");
        assert_eq!(hex(&decimal(0, 2).cbor()), "c4822100");
        assert_eq!(hex(&decimal(7, 0).cbor()), "c4820007");
        assert_eq!(
            hex(&decimal(1i128 << 64, 2).cbor()),
            "c48221c249010000000000000000"
        );
    }

    /// docs/adr/0162, D2: a decimal is compared by the number it denotes, even
    /// where the two at one scale are past 128 bits; and it is no integer.
    #[test]
    fn a_decimal_is_compared_by_the_number_it_denotes() {
        assert_eq!(decimal(25, 1), decimal(250, 2));
        assert!(decimal(25, 1) < decimal(251, 2));
        assert!(decimal(-25, 1) > decimal(-251, 2));
        let most = 10i128.pow(38) - 1;
        assert!(decimal(most, 0) > decimal(most, 38));
        assert_ne!(decimal(2, 0), Value::Int(2));
        assert!(Value::Absent < decimal(-1, 0));
    }

    /// A plan holds a literal past 64 bits whole.
    #[test]
    fn a_decimal_of_a_plan_reads_back() {
        let held = decimal(-(10i128.pow(38) - 1), 38);
        let form = serde_json::to_value(&held).expect("serialises");
        assert_eq!(
            form["value"]["coefficient"],
            "-99999999999999999999999999999999999999"
        );
        let back: Value = serde_json::from_value(form).expect("reads back");
        assert_eq!(back, held);
    }

    #[test]
    fn a_record_writes_its_present_fields_keyed_in_the_order_of_their_bytes() {
        let record = Value::Record(vec![
            ("id".into(), Value::Int(1)),
            ("note".into(), Value::Absent),
        ]);
        assert_eq!(hex(&record.cbor()), "a162696401");
        let list = Value::List(vec![Value::Int(7), Value::Absent, Value::Int(300)]);
        assert_eq!(hex(&list.cbor()), "8307f619012c");
    }

    #[test]
    fn the_comparison_is_d2s() {
        assert_eq!(
            compare(&Value::Absent, &Value::Int(i128::MIN)),
            Ordering::Less
        );
        assert_eq!(
            compare(&Value::Bool(false), &Value::Bool(true)),
            Ordering::Less
        );
        assert_eq!(compare(&Value::Int(-1), &Value::Int(0)), Ordering::Less);
        assert_eq!(compare(&Value::f64(-0.0), &Value::f64(0.0)), Ordering::Less);
        assert_eq!(
            compare(&Value::f64(f64::INFINITY), &Value::f64(f64::NAN)),
            Ordering::Less
        );
        assert_eq!(
            compare(&Value::f64(-f64::NAN), &Value::f64(f64::NAN)),
            Ordering::Equal
        );
        assert_eq!(
            compare(&Value::Text("ab".into()), &Value::Text("abc".into())),
            Ordering::Less
        );
        assert_eq!(
            compare(&Value::Text("\u{e9}".into()), &Value::Text("z".into())),
            Ordering::Greater
        );
    }
}
