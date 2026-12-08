// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The texts whose reading by a `<sce:lift>` the build knows with no reader
//! of its own (docs/adr/0163, D15, "A violation through a lift").
//!
//! The model of a lift is a choice, since it holds no reader of a text. Of
//! two kinds of text the reading is known all the same. The text printed of a
//! value reads back as the value: for a lift by `schema` that text is the one
//! docs/adr/0185, D2 prints, which is the typed payload text of docs/adr/0086,
//! section 3.1, and it is written here by the writers the Rust runtime's
//! inject seam writes it by ([`printed`]). And a text is refused as the
//! reader refuses it: the build writes a few texts and keeps each the Rust
//! runtime's reader of a lift refuses at no place and with no bound
//! ([`refused_texts`]).
//!
//! A lift through a text codec has no text here: no lane holds the printer of
//! a grammar (docs/adr/0163, D6).

use serde_json::Value as Json;

use sce_rust_runtime::event_payload::{
    bytes_as_payload_text, list_json, quote, record_json, union_json, PayloadFields,
};

use super::document_model::{explored_integer_value, hex_bytes, Held};

/// The texts the build writes to be refused: the two a lift of every lane is
/// held to refuse so by `scenarios/static_lift.json`, the empty text and an
/// array. Neither opens a container below the first level, so the depth a
/// lift's schema allows refuses neither first.
const WRITTEN_TO_BE_REFUSED: [&str; 2] = ["", "[1]"];

/// The text docs/adr/0185, D2 prints of `value`, a value of the kind `held`
/// a lift by schema reads, written as JSON in the saved form an exploration
/// names it in: the text every lane's lift reads back as the value. One
/// compact text, a record's members ascending by the UTF-8 bytes of their
/// names with a union's tag among them, an absent optional `null`, an integer
/// of up to 32 bits as its digits and one of 64 as the quoted text of them, an
/// enum by its variant's name, and a byte string as the quoted Latin-1 text
/// of its bytes. Or why no text is printed of it: a value that is no record
/// and no union, which no lift by schema reads; one that holds a text with
/// U+0000, which no reader of a text reads, or a map or a set; and a text the
/// runtime's reader does not take as an object.
pub(super) fn printed(held: &Held, value: &Json) -> Result<String, String> {
    if !matches!(held, Held::Record { .. } | Held::Union { .. }) {
        return Err(
            "it is no record and no union, and a lift by schema reads no other".to_string(),
        );
    }
    let text = spelled(held, value)?;
    match PayloadFields::lift(&text, u32::MAX, u32::MAX, None) {
        Ok(_) => Ok(text),
        Err(refusal) => Err(format!(
            "the text printed of it is refused by the runtime's reader ({refusal})"
        )),
    }
}

/// [`printed`] of a value at any depth.
fn spelled(held: &Held, value: &Json) -> Result<String, String> {
    match held {
        Held::Integer(width) => {
            let number =
                explored_integer_value(value).ok_or_else(|| format!("{value} is no integer"))?;
            Ok(if width.bits > 32 {
                quote(&number.to_string())
            } else {
                number.to_string()
            })
        }
        Held::Boolean => value
            .as_bool()
            .map(|truth| truth.to_string())
            .ok_or_else(|| format!("{value} is no bool")),
        Held::Enum { alias, variants } => match value {
            Json::String(name) if variants.iter().any(|(variant, _)| variant == name) => {
                Ok(quote(name))
            }
            _ => Err(format!("{value} names no variant of the enum `{alias}`")),
        },
        Held::Text { .. } => match value {
            Json::String(text) if text.contains('\0') => Err(format!(
                "it holds the text {value}, with U+0000, which no reader of a text reads \
                 (docs/adr/0087, section 2.3)"
            )),
            Json::String(text) => Ok(quote(text)),
            _ => Err(format!("{value} is no text")),
        },
        Held::Bytes { .. } => value
            .as_object()
            .filter(|object| object.len() == 1)
            .and_then(|object| object.get("hex"))
            .and_then(Json::as_str)
            .and_then(hex_bytes)
            .map(|bytes| quote(&bytes_as_payload_text(&bytes)))
            .ok_or_else(|| format!("{value} is no byte string, written {{\"hex\": \"...\"}}")),
        Held::Optional(inner) => match value {
            Json::Null => Ok("null".to_string()),
            _ => spelled(inner, value),
        },
        Held::List { elem, .. } => {
            let items = value
                .as_array()
                .ok_or_else(|| format!("{value} is no list"))?;
            let each = items
                .iter()
                .map(|item| spelled(elem, item))
                .collect::<Result<Vec<String>, String>>()?;
            Ok(list_json(each, std::convert::identity))
        }
        Held::Record { alias, fields } => {
            let object = value
                .as_object()
                .ok_or_else(|| format!("{value} is no record `{alias}`"))?;
            let members = member_texts(fields, object)?;
            Ok(record_json(keyed(&members)))
        }
        Held::Union {
            alias, tag, cases, ..
        } => {
            let object = value
                .as_object()
                .ok_or_else(|| format!("{value} is no value of the union `{alias}`"))?;
            let variant = object.get(tag).and_then(Json::as_str).ok_or_else(|| {
                format!("{value} names no case of the union `{alias}` by its `{tag}`")
            })?;
            let case = cases
                .iter()
                .find(|case| case.variant == variant)
                .ok_or_else(|| format!("`{variant}` is no case of the union `{alias}`"))?;
            let members = match &case.fields {
                Some(fields) => member_texts(fields, object)?,
                None => Vec::new(),
            };
            Ok(union_json(tag, variant, keyed(&members)))
        }
        Held::Map { .. } | Held::Set { .. } => Err(
            "it holds a map or a set, which no lift by schema reads (docs/adr/0108, D7)"
                .to_string(),
        ),
    }
}

/// Each field of `fields` with the text of the value `object` gives it.
fn member_texts(
    fields: &[(String, Held)],
    object: &serde_json::Map<String, Json>,
) -> Result<Vec<(String, String)>, String> {
    fields
        .iter()
        .map(|(field, held)| {
            let value = object
                .get(field)
                .ok_or_else(|| format!("the field `{field}` is given no value"))?;
            spelled(held, value).map(|text| (field.clone(), text))
        })
        .collect()
}

/// `members`, each a key with its text, as the runtime's writers take them.
fn keyed(members: &[(String, String)]) -> Vec<(&str, String)> {
    members
        .iter()
        .map(|(key, text)| (key.as_str(), text.clone()))
        .collect()
}

/// Each text the build writes that a lift by schema refuses at no place and
/// with no bound, by the name of the code it is refused with: what the Rust
/// runtime's reader of a lift answers of each of the texts written to be
/// refused, asked here, so no code is paired with a text by hand. The depth
/// and the room of a pointer a schema gives the reader are left unbounded,
/// since neither text reaches them.
pub(super) fn refused_texts() -> Vec<(&'static str, &'static str)> {
    WRITTEN_TO_BE_REFUSED
        .into_iter()
        .filter_map(
            |text| match PayloadFields::lift(text, u32::MAX, u32::MAX, None) {
                Err(refusal) if refusal.pointer().is_empty() && refusal.bound().is_none() => {
                    Some((refusal.code().name(), text))
                }
                _ => None,
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::document_model::{HeldCase, Width};

    fn integer(signed: bool, bits: u8) -> Held {
        Held::Integer(Width { signed, bits })
    }

    /// The record of `lift_answer.scxml`, the answer every lane lifts in
    /// `scenarios/static_lift.json`, as the model holds its kind.
    fn answer() -> Held {
        Held::Record {
            alias: "Answer".to_string(),
            fields: vec![
                ("id".to_string(), integer(false, 32)),
                ("amount".to_string(), integer(true, 64)),
                ("title".to_string(), Held::Text { bound: 16 }),
                (
                    "kind".to_string(),
                    Held::Enum {
                        alias: "LiftKind".to_string(),
                        variants: vec![("meeting".to_string(), 0), ("task".to_string(), 1)],
                    },
                ),
                (
                    "note".to_string(),
                    Held::Optional(Box::new(Held::Text { bound: 8 })),
                ),
                ("tag".to_string(), Held::Bytes { bound: 4 }),
                ("priority".to_string(), integer(false, 8)),
            ],
        }
    }

    fn json(text: &str) -> Json {
        serde_json::from_str(text).expect("JSON")
    }

    /// docs/adr/0185, D2 over the answer of `scenarios/static_lift.json`: the
    /// text printed of a value is one compact object, its members ascending
    /// by their names, the 64-bit integer the quoted text of its digits, the
    /// enum its variant's name, the absent optional `null` and the byte
    /// string its Latin-1 text; and the Rust runtime's reader of a lift reads
    /// the value back from it, field by field. Turns red if a member is
    /// written in the order the schema declares it, a 64-bit integer as a
    /// number, a byte string as its hexadecimal digits, or a text the reader
    /// does not read back.
    #[test]
    fn the_text_printed_of_a_value_is_the_one_a_lift_reads_back() {
        let value = json(
            r#"{"id": 7, "amount": "-42", "title": "Plan", "kind": "task", "note": null,
                "tag": {"hex": "6162"}, "priority": 1}"#,
        );
        let text = printed(&answer(), &value).expect("a text");
        assert_eq!(
            text,
            r#"{"amount":"-42","id":7,"kind":"task","note":null,"priority":1,"tag":"ab","title":"Plan"}"#
        );
        let read = PayloadFields::lift(&text, 1, 256, None).expect("the reader takes the text");
        assert_eq!(read.unsigned::<u32>("id"), Ok(7));
        assert_eq!(read.signed64("amount"), Ok(-42));
        assert_eq!(read.unsigned::<u8>("priority"), Ok(1));
        assert_eq!(
            read.field("kind")
                .and_then(|kind| kind.name().map(str::to_string)),
            Ok("task".to_string())
        );
        assert_eq!(
            read.field("title")
                .and_then(|title| title.text_within(16).map(str::to_string)),
            Ok("Plan".to_string())
        );
        assert_eq!(
            read.field("tag")
                .and_then(|tag| tag.text_within(4).map(str::to_string)),
            Ok("ab".to_string())
        );
        assert_eq!(read.field("note").map(|note| note.is_null()), Ok(true));
        let present = json(
            r#"{"id": 8, "amount": "9007199254740993", "title": "a\"b", "kind": "meeting",
                "note": "hi", "tag": {"hex": ""}, "priority": 0}"#,
        );
        assert_eq!(
            printed(&answer(), &present).as_deref(),
            Ok(
                r#"{"amount":"9007199254740993","id":8,"kind":"meeting","note":"hi","priority":0,"tag":"","title":"a\"b"}"#
            )
        );
    }

    /// A list is the array of its elements and a union one object of its tag
    /// among its case's members, a case of no field its tag alone
    /// (docs/adr/0092, section 2.1). Turns red if the tag is written apart
    /// from the members or first, or an element out of its order.
    #[test]
    fn a_list_and_a_union_are_printed_as_a_lift_reads_them() {
        let shape = Held::Union {
            alias: "Shape".to_string(),
            tag: "kind".to_string(),
            tag_enum: "ShapeKind".to_string(),
            cases: vec![
                HeldCase {
                    variant: "dot".to_string(),
                    value: 0,
                    fields: None,
                },
                HeldCase {
                    variant: "circle".to_string(),
                    value: 1,
                    fields: Some(vec![
                        ("radius".to_string(), integer(false, 32)),
                        ("around".to_string(), Held::Boolean),
                    ]),
                },
            ],
        };
        assert_eq!(
            printed(
                &shape,
                &json(r#"{"kind": "circle", "radius": 3, "around": true}"#)
            )
            .as_deref(),
            Ok(r#"{"around":true,"kind":"circle","radius":3}"#)
        );
        assert_eq!(
            printed(&shape, &json(r#"{"kind": "dot"}"#)).as_deref(),
            Ok(r#"{"kind":"dot"}"#)
        );
        let plan = Held::Record {
            alias: "Plan".to_string(),
            fields: vec![(
                "steps".to_string(),
                Held::List {
                    elem: Box::new(shape),
                    bound: 4,
                },
            )],
        };
        assert_eq!(
            printed(
                &plan,
                &json(r#"{"steps": [{"kind": "dot"}, {"kind": "circle", "radius": 1, "around": false}]}"#)
            )
            .as_deref(),
            Ok(r#"{"steps":[{"kind":"dot"},{"around":false,"kind":"circle","radius":1}]}"#)
        );
    }

    /// What no text is printed of is said by name: a value that is no record
    /// and no union, a text that holds U+0000, and a value that holds a map.
    /// Turns red if a text is printed of one, which a lift would refuse or
    /// read as another value.
    #[test]
    fn a_value_with_no_text_is_named_with_why() {
        assert_eq!(
            printed(&integer(false, 8), &json("3")),
            Err("it is no record and no union, and a lift by schema reads no other".to_string())
        );
        let titled = |held: Held| Held::Record {
            alias: "Titled".to_string(),
            fields: vec![("title".to_string(), held)],
        };
        let nul = printed(
            &titled(Held::Text { bound: 8 }),
            &json(r#"{"title": "a\u0000b"}"#),
        )
        .expect_err("a text with U+0000 has no text a lift reads");
        assert!(nul.contains("with U+0000"), "{nul}");
        let map = printed(
            &titled(Held::Map {
                key: Box::new(integer(false, 8)),
                value: Box::new(Held::Boolean),
                bound: 2,
            }),
            &json(r#"{"title": []}"#),
        )
        .expect_err("a map has no text a lift by schema reads");
        assert!(map.contains("a map or a set"), "{map}");
    }

    /// The texts written to be refused are the two every lane refuses in
    /// `scenarios/static_lift.json`, each paired with its code by the Rust
    /// runtime's reader and not by hand: the empty text is no JSON and an
    /// array is no object, each at no place and with no bound, at the depth
    /// of the shallowest schema a lift reads as at any other. Turns red if a
    /// text is paired with another code, or one the reader refuses at a
    /// place or with a bound is kept.
    #[test]
    fn a_text_written_to_be_refused_is_paired_with_the_code_the_reader_gives() {
        assert_eq!(refused_texts(), [("notJson", ""), ("notObject", "[1]")]);
        for (code, text) in refused_texts() {
            let refusal = PayloadFields::lift(text, 1, 256, None).expect_err("a refused text");
            assert_eq!(
                (refusal.code().name(), refusal.pointer(), refusal.bound()),
                (code, "", None),
                "{text:?}"
            );
        }
        let scenario = std::fs::read_to_string(format!(
            "{}/tests/fixtures/static_datamodel/scenarios/static_lift.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("the scenario every lane replays");
        for (code, text) in refused_texts() {
            let step = format!(r#""data": {{"text": "{text}"}}"#);
            let line = scenario
                .lines()
                .find(|line| line.contains(&step))
                .unwrap_or_else(|| panic!("no step of the scenario gives the text {text:?}"));
            assert!(
                line.contains(&format!(
                    r#""why": {{"code": "{code}", "path": "", "bound": null, "offset": null}}"#
                )),
                "{line}"
            );
        }
    }
}
