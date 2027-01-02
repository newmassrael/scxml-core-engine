// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The types of a plan's columns, as the type grammar spells them, and the
//! language-neutral value form a table is given in: JSON read by the type of
//! the place it fills.
//!
//! A value's form: an integer and an enum's number a JSON number (or a string
//! of its digits, past what a double holds); a truth a JSON truth; a text a
//! JSON string; a JSON object of no schema a JSON string of its own JSON text,
//! in any spelling, since a JSON number read through a double is another value
//! (docs/adr/0163, "Amendment (2026-12-27)"); bytes a string of their
//! hexadecimal digits; a floating number
//! a JSON number, or the string `nan`, `inf`, `-inf` or `-0`; a decimal the
//! string of its canonical text (docs/adr/0162, D9); an absent
//! value `null`, or a record's field left out; a list an array; a record an
//! object of its fields by name; a map's entry and a set's key an object of
//! `key` and `value`.

use std::collections::BTreeMap;

use sce_json_text::object::HeapRoom;
use sce_portable_bytes::decimal::{coefficient_of, write_coefficient};
use serde_json::Value as Json;

use crate::value::Value;

/// A type of the language, as a plan names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Int {
        signed: bool,
        bits: u8,
    },
    Float {
        bits: u8,
    },
    /// `decimal(P, S)`: a number of at most `precision` digits, `scale` of them
    /// after the point (docs/adr/0162, D1).
    Decimal {
        precision: u8,
        scale: u8,
    },
    Bool,
    Text,
    /// `json_object[B, depth D, members K]`: a JSON object of no schema, held as
    /// its canonical text of at most `bytes` bytes, of a value of at most `depth`
    /// levels and `members` members.
    JsonObject {
        bytes: usize,
        depth: usize,
        members: usize,
    },
    Bytes,
    /// An enum, held as its declared number.
    Enum,
    /// A record of the alias a document imports it by.
    Record(String),
    Optional(Box<Type>),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Set(Box<Type>),
}

/// The records a plan names, each by its alias, with its fields in the order
/// its schema declares them.
pub type Records = BTreeMap<String, Vec<(String, Type)>>;

impl Type {
    /// Read the type the type grammar spells as `text`: `uint64`,
    /// `string[64]`, `optional<string[64]>`, `record:Task`, `enum:Phase`,
    /// `list<record:Line>[4]`, `map<uint64, record:Task>[tasks_max=10000]`,
    /// `set<record:Tuple>[4000]`, `json_object[256, depth 4, members 8]`,
    /// `decimal(9, 2)`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (base, rest) = match text.find(['<', '[', '(']) {
            Some(at) => (&text[..at], &text[at..]),
            None => (text, ""),
        };
        let scalar = |ty: Type| -> Result<Type, String> {
            if rest.is_empty() || rest.starts_with('[') {
                Ok(ty)
            } else {
                Err(format!("the type {text} has a part its grammar does not"))
            }
        };
        if let Some(alias) = base.strip_prefix("record:") {
            return scalar(Type::Record(alias.to_string()));
        }
        if base.starts_with("enum:") {
            return scalar(Type::Enum);
        }
        match base {
            "uint8" => scalar(Type::Int {
                signed: false,
                bits: 8,
            }),
            "uint16" => scalar(Type::Int {
                signed: false,
                bits: 16,
            }),
            "uint32" => scalar(Type::Int {
                signed: false,
                bits: 32,
            }),
            "uint64" => scalar(Type::Int {
                signed: false,
                bits: 64,
            }),
            "int8" => scalar(Type::Int {
                signed: true,
                bits: 8,
            }),
            "int16" => scalar(Type::Int {
                signed: true,
                bits: 16,
            }),
            "int32" => scalar(Type::Int {
                signed: true,
                bits: 32,
            }),
            "int64" => scalar(Type::Int {
                signed: true,
                bits: 64,
            }),
            "float32" => scalar(Type::Float { bits: 32 }),
            "float64" => scalar(Type::Float { bits: 64 }),
            "decimal" => decimal(rest)
                .ok_or_else(|| format!("the type {text} is no decimal of 1 to 38 digits")),
            "bool" => scalar(Type::Bool),
            "string" => scalar(Type::Text),
            "json_object" => {
                json_object(rest).ok_or_else(|| format!("the type {text} states no three bounds"))
            }
            "bytes" => scalar(Type::Bytes),
            "optional" | "list" | "set" | "map" => {
                let inner =
                    arguments(rest).ok_or_else(|| format!("the type {text} is not closed"))?;
                let parts = split_top(inner);
                let one = |parts: &[&str]| -> Result<Type, String> {
                    match parts {
                        [only] => Type::parse(only),
                        _ => Err(format!("the type {text} takes one type")),
                    }
                };
                match base {
                    "optional" => Ok(Type::Optional(Box::new(one(&parts)?))),
                    "list" => Ok(Type::List(Box::new(one(&parts)?))),
                    "set" => Ok(Type::Set(Box::new(one(&parts)?))),
                    _ => match parts.as_slice() {
                        [key, value] => Ok(Type::Map(
                            Box::new(Type::parse(key)?),
                            Box::new(Type::parse(value)?),
                        )),
                        _ => Err(format!("the type {text} takes a key and a value")),
                    },
                }
            }
            _ => Err(format!(
                "the type {text} is no type the reference evaluator reads"
            )),
        }
    }
}

/// The decimal type whose parenthesis `rest` is: its precision and its scale,
/// within the grammar's (docs/adr/0162, D1).
fn decimal(rest: &str) -> Option<Type> {
    let inside = rest.strip_prefix('(')?.strip_suffix(')')?;
    let (precision, scale) = inside.split_once(',')?;
    let precision = precision.trim().parse().ok()?;
    let scale = scale.trim().parse().ok()?;
    ((1..=38).contains(&precision) && scale <= precision)
        .then_some(Type::Decimal { precision, scale })
}

/// The type whose bracket `rest` is: its three bounds, each a number or
/// `name=N`, the second after `depth` and the third after `members`.
fn json_object(rest: &str) -> Option<Type> {
    let inside = rest.strip_prefix('[')?.strip_suffix(']')?;
    let [bytes, depth, members] = split_top(inside)[..] else {
        return None;
    };
    let bound = |written: &str| {
        let number = written.rsplit('=').next().unwrap_or(written);
        number.trim().parse().ok()
    };
    Some(Type::JsonObject {
        bytes: bound(bytes)?,
        depth: bound(depth.strip_prefix("depth ")?)?,
        members: bound(members.strip_prefix("members ")?)?,
    })
}

/// What is between the `<` that opens `rest` and its matching `>`.
fn arguments(rest: &str) -> Option<&str> {
    let body = rest.strip_prefix('<')?;
    let mut depth = 1usize;
    for (at, c) in body.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&body[..at]);
                }
            }
            _ => {}
        }
    }
    None
}

/// `text` split at each comma outside every bracket.
fn split_top(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, c) in text.char_indices() {
        match c {
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// The value of the type `ty` the JSON `json` gives, the records `records`
/// naming each record's fields.
pub fn decode(json: &Json, ty: &Type, records: &Records) -> Result<Value, String> {
    let wrong = || format!("{json} is no value of {ty:?}");
    match ty {
        Type::Optional(inner) => {
            if json.is_null() {
                Ok(Value::Absent)
            } else {
                decode(json, inner, records)
            }
        }
        Type::Int { signed, bits } => {
            let n = integer_of(json).ok_or_else(wrong)?;
            let (low, high) = if *signed {
                (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
            } else {
                (0, (1i128 << bits) - 1)
            };
            if n < low || n > high {
                return Err(wrong());
            }
            Ok(Value::Int(n))
        }
        Type::Enum => Ok(Value::Int(integer_of(json).ok_or_else(wrong)?)),
        Type::Float { bits } => {
            let x = match json {
                Json::Number(n) => n.as_f64().ok_or_else(wrong)?,
                Json::String(s) => match s.as_str() {
                    "nan" => f64::NAN,
                    "inf" => f64::INFINITY,
                    "-inf" => f64::NEG_INFINITY,
                    "-0" => -0.0,
                    _ => return Err(wrong()),
                },
                _ => return Err(wrong()),
            };
            Ok(if *bits == 32 {
                Value::f32(x as f32)
            } else {
                Value::f64(x)
            })
        }
        Type::Decimal { precision, scale } => {
            let text = json.as_str().ok_or_else(wrong)?;
            let coefficient = coefficient_of(text, *precision, *scale)
                .map_err(|refused| format!("{json} is no value of {ty:?}: {refused:?}"))?;
            Ok(Value::Decimal {
                coefficient,
                scale: *scale,
            })
        }
        Type::Bool => json.as_bool().map(Value::Bool).ok_or_else(wrong),
        Type::Text => json
            .as_str()
            .map(|s| Value::Text(s.to_string()))
            .ok_or_else(wrong),
        Type::JsonObject {
            bytes,
            depth,
            members,
        } => {
            let text = json.as_str().ok_or_else(wrong)?;
            let mut held = String::new();
            HeapRoom::new(text, *bytes, *depth, *members)
                .room()
                .read(text)
                .map_err(|refusal| format!("{json} is no value of {ty:?}: {refusal:?}"))?
                .write(&mut held)
                .unwrap_or_else(|never| match never {});
            Ok(Value::Text(held))
        }
        Type::Bytes => {
            let digits = json.as_str().ok_or_else(wrong)?;
            if digits.len() % 2 != 0 {
                return Err(wrong());
            }
            (0..digits.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).map_err(|_| wrong()))
                .collect::<Result<Vec<u8>, String>>()
                .map(Value::Bytes)
        }
        Type::List(element) | Type::Set(element) => json
            .as_array()
            .ok_or_else(wrong)?
            .iter()
            .map(|item| decode(item, element, records))
            .collect::<Result<Vec<Value>, String>>()
            .map(Value::List),
        Type::Map(key, value) => json
            .as_array()
            .ok_or_else(wrong)?
            .iter()
            .map(|entry| {
                Ok(Value::Record(vec![
                    ("key".to_string(), decode(&entry["key"], key, records)?),
                    (
                        "value".to_string(),
                        decode(&entry["value"], value, records)?,
                    ),
                ]))
            })
            .collect::<Result<Vec<Value>, String>>()
            .map(Value::List),
        Type::Record(alias) => {
            let fields = records
                .get(alias)
                .ok_or_else(|| format!("the record {alias} is not one the plan names"))?;
            let object = json.as_object().ok_or_else(wrong)?;
            if let Some(unknown) = object.keys().find(|k| !fields.iter().any(|(f, _)| f == *k)) {
                return Err(format!("the record {alias} declares no field {unknown}"));
            }
            fields
                .iter()
                .map(|(name, field)| {
                    let given = object.get(name).unwrap_or(&Json::Null);
                    if given.is_null() && !matches!(field, Type::Optional(_)) {
                        return Err(format!("the field {name} of {alias} is not given"));
                    }
                    Ok((name.clone(), decode(given, field, records)?))
                })
                .collect::<Result<Vec<(String, Value)>, String>>()
                .map(Value::Record)
        }
    }
}

/// The integer `json` gives: a number, or a string of its digits.
fn integer_of(json: &Json) -> Option<i128> {
    match json {
        Json::Number(n) => n
            .as_i64()
            .map(i128::from)
            .or_else(|| n.as_u64().map(i128::from)),
        Json::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// The language-neutral form of `value`: what [`decode`] reads back.
pub fn encode(value: &Value) -> Json {
    match value {
        Value::Absent => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(n) => match i64::try_from(*n) {
            Ok(small) => Json::from(small),
            Err(_) => match u64::try_from(*n) {
                Ok(large) => Json::from(large),
                Err(_) => Json::String(n.to_string()),
            },
        },
        Value::F32(bits) => float_json(f64::from(f32::from_bits(*bits))),
        Value::F64(bits) => float_json(f64::from_bits(*bits)),
        Value::Decimal { coefficient, scale } => {
            let mut text = String::new();
            write_coefficient(&mut text, *coefficient, *scale)
                .expect("a text grows to what is written");
            Json::String(text)
        }
        Value::Text(s) => Json::String(s.clone()),
        Value::Bytes(data) => Json::String(data.iter().map(|b| format!("{b:02x}")).collect()),
        Value::List(items) => Json::Array(items.iter().map(encode).collect()),
        Value::Record(fields) => Json::Object(
            fields
                .iter()
                .filter(|(_, v)| v.is_present())
                .map(|(name, v)| (name.clone(), encode(v)))
                .collect(),
        ),
    }
}

fn float_json(x: f64) -> Json {
    if x.is_nan() {
        Json::String("nan".into())
    } else if x == f64::INFINITY {
        Json::String("inf".into())
    } else if x == f64::NEG_INFINITY {
        Json::String("-inf".into())
    } else if x == 0.0 && x.is_sign_negative() {
        Json::String("-0".into())
    } else {
        serde_json::Number::from_f64(x).map_or(Json::Null, Json::Number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_grammar_is_read() {
        assert_eq!(
            Type::parse("uint64"),
            Ok(Type::Int {
                signed: false,
                bits: 64
            })
        );
        assert_eq!(Type::parse("string[name=64]"), Ok(Type::Text));
        assert_eq!(
            Type::parse("optional<string[64]>"),
            Ok(Type::Optional(Box::new(Type::Text)))
        );
        assert_eq!(
            Type::parse("map<uint64, record:Task>[tasks_max=10000]"),
            Ok(Type::Map(
                Box::new(Type::Int {
                    signed: false,
                    bits: 64
                }),
                Box::new(Type::Record("Task".into()))
            ))
        );
        assert_eq!(
            Type::parse("set<record:Tuple>[4000]"),
            Ok(Type::Set(Box::new(Type::Record("Tuple".into()))))
        );
        assert!(Type::parse("quaternion").is_err());
        assert_eq!(
            Type::parse("optional<json_object[extra_text=256, depth extra_depth=4, members 8]>"),
            Ok(Type::Optional(Box::new(Type::JsonObject {
                bytes: 256,
                depth: 4,
                members: 8
            })))
        );
        assert_eq!(
            Type::parse("map<decimal(9, 2), optional<decimal(38, 38)>>[4]"),
            Ok(Type::Map(
                Box::new(Type::Decimal {
                    precision: 9,
                    scale: 2
                }),
                Box::new(Type::Optional(Box::new(Type::Decimal {
                    precision: 38,
                    scale: 38
                })))
            ))
        );
        for none in ["decimal", "decimal(9)", "decimal(39, 2)", "decimal(2, 3)"] {
            assert!(Type::parse(none).is_err(), "{none}");
        }
        assert!(Type::parse("json_object[256]").is_err());
        assert!(Type::parse("json_object[256, members 8, depth 4]").is_err());
    }

    /// A JSON object of no schema is read from its text, in any spelling, and is its
    /// canonical text; a text past a bound of the type is no value of it.
    #[test]
    fn a_json_object_of_no_schema_is_its_canonical_text() {
        let ty = Type::JsonObject {
            bytes: 32,
            depth: 2,
            members: 2,
        };
        let read = |text: &str| decode(&Json::from(text), &ty, &Records::new());
        let held = Value::Text(r#"{"a":[1],"b":9007199254740993}"#.to_string());
        assert_eq!(
            read(r#"{ "b": 9007199254740993, "a": [1.0] }"#),
            Ok(held.clone())
        );
        assert_eq!(decode(&encode(&held), &ty, &Records::new()), Ok(held));
        for past in [r#"{"a":[[]]}"#, r#"{"a":1,"b":2,"c":3}"#, "[]", "null", "{"] {
            assert!(read(past).is_err(), "{past}");
        }
        assert!(decode(&serde_json::json!({"a": 1}), &ty, &Records::new()).is_err());
    }

    /// docs/adr/0162, D9: a decimal is its canonical text, which is one for each
    /// value, and a text of any other spelling or of a number the type does not
    /// hold is no value of it.
    #[test]
    fn a_decimal_is_its_canonical_text() {
        let ty = Type::parse("decimal(5, 2)").expect("a type");
        let read = |json: &Json| decode(json, &ty, &Records::new());
        let held = Value::Decimal {
            coefficient: -250,
            scale: 2,
        };
        assert_eq!(read(&Json::from("-2.50")), Ok(held.clone()));
        assert_eq!(encode(&held), Json::from("-2.50"));
        for none in ["-2.5", "1000.00", "2.505", "+2.50", "", "02.50"] {
            assert!(read(&Json::from(none)).is_err(), "{none}");
        }
        assert!(read(&serde_json::json!(2.5)).is_err());
    }

    #[test]
    fn a_value_reads_back_from_its_form() {
        let records: Records = [(
            "R".to_string(),
            vec![
                (
                    "n".to_string(),
                    Type::Int {
                        signed: true,
                        bits: 64,
                    },
                ),
                ("x".to_string(), Type::Float { bits: 64 }),
                ("note".to_string(), Type::Optional(Box::new(Type::Text))),
                ("raw".to_string(), Type::Bytes),
            ],
        )]
        .into_iter()
        .collect();
        let json = serde_json::json!({"n": -3, "x": "-0", "raw": "00ff"});
        let value = decode(&json, &Type::Record("R".into()), &records).expect("a value");
        assert_eq!(value.field("note"), Value::Absent);
        assert_eq!(value.field("x").cbor(), Value::f64(-0.0).cbor());
        assert_eq!(encode(&value), json);
    }
}
