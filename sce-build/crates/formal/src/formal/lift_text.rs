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
//! For a lift through a text codec the build holds a reader and a printer of
//! its own, the codec's plan walked ([`crate::forge::grammar_walk`]): no lane
//! prints a text by a grammar (docs/adr/0163, D6), so the text of a value is
//! printed here from the plan and kept only where the same plan reads it back
//! as the value ([`printed_through`]); a text written to be refused is kept
//! with the refusal the read gives it; and a text the exploration names is
//! read as it stands ([`texts_named`]). A value and a refusal cross between
//! the saved form an exploration writes and the shape a plan's sites write by
//! [`shaped`], [`saved`] and [`refusal_saved`].

use serde_json::Value as Json;

use sce_rust_runtime::event_payload::{
    bytes_as_payload_text, list_json, quote, record_json, union_json, PayloadFields,
};

use super::document_model::{explored_integer_value, hex_bytes, Held};
use crate::forge::grammar_walk::{Code, Refused, Unread, Value as Shape, Walker};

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
        // docs/adr/0162, D9: a decimal is the text of its canonical form.
        Held::Decimal(ty) => match value {
            Json::String(text) => ty
                .hold_text(text)
                .map(|()| quote(text))
                .map_err(|rule| format!("{value} is not {rule}")),
            _ => Err(format!("{value} is no {ty}, written as its text")),
        },
        Held::Boolean => value
            .as_bool()
            .map(|truth| truth.to_string())
            .ok_or_else(|| format!("{value} is no bool")),
        Held::Enum {
            alias, variants, ..
        } => match value {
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
        Held::Record { alias, fields, .. } => {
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
        // docs/adr/0163, "Amendment (2026-12-25)", A6: the object itself, in
        // its canonical text.
        Held::JsonObject {
            bytes,
            depth,
            members,
        } => super::json_object::canonical(value, *bytes, *depth, *members),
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

/// `value`, a value of the kind `held` written as JSON in the saved form, in
/// the shape the sites of a text codec's plan write a value of its type
/// ([`Shape`]). Or why it has none: it is no value of the kind, or it holds
/// what no part of a grammar binds.
pub(super) fn shaped(held: &Held, value: &Json) -> Result<Shape, String> {
    match held {
        Held::Integer(_) => explored_integer_value(value)
            .map(Shape::Number)
            .ok_or_else(|| format!("{value} is no integer")),
        Held::Enum {
            alias, variants, ..
        } => match value {
            Json::String(name) if variants.iter().any(|(variant, _)| variant == name) => {
                Ok(Shape::Variant(name.clone()))
            }
            _ => Err(format!("{value} names no variant of the enum `{alias}`")),
        },
        Held::Text { .. } => match value {
            Json::String(text) => Ok(Shape::Text(text.clone())),
            _ => Err(format!("{value} is no text")),
        },
        Held::Optional(inner) => match value {
            Json::Null => Ok(Shape::Optional(None)),
            _ => Ok(Shape::Optional(Some(Box::new(shaped(inner, value)?)))),
        },
        Held::List { elem, .. } => {
            let items = value
                .as_array()
                .ok_or_else(|| format!("{value} is no list"))?;
            let each = items
                .iter()
                .map(|item| shaped(elem, item))
                .collect::<Result<Vec<Shape>, String>>()?;
            Ok(Shape::List(each))
        }
        Held::Record { alias, fields, .. } => {
            let object = value
                .as_object()
                .ok_or_else(|| format!("{value} is no record `{alias}`"))?;
            Ok(Shape::Record(shaped_fields(fields, object)?))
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
            let record = match &case.fields {
                Some(fields) => Some(Box::new(Shape::Record(shaped_fields(fields, object)?))),
                None => None,
            };
            Ok(Shape::Case(variant.to_string(), record))
        }
        Held::Decimal(_)
        | Held::Boolean
        | Held::Bytes { .. }
        | Held::Map { .. }
        | Held::Set { .. }
        | Held::JsonObject { .. } => Err(
            "it holds a decimal, a truth value, a byte string, a map, a set or a JSON object of no \
             schema, which no part of a grammar binds (docs/adr/0163, D3)"
                .to_string(),
        ),
    }
}

/// Each field of `fields` with the shape of the value `object` gives it.
fn shaped_fields(
    fields: &[(String, Held)],
    object: &serde_json::Map<String, Json>,
) -> Result<std::collections::BTreeMap<String, Shape>, String> {
    fields
        .iter()
        .map(|(field, held)| {
            let value = object
                .get(field)
                .ok_or_else(|| format!("the field `{field}` is given no value"))?;
            shaped(held, value).map(|shape| (field.clone(), shape))
        })
        .collect()
}

/// What [`saved`] answers of a shape that is no value of its kind.
fn unheld() -> String {
    "the value read is no value of the kind the variable holds".to_string()
}

/// `shape`, a value a text codec read, as JSON in the saved form of the kind
/// `held`: the inverse of [`shaped`], an integer of more than 32 bits as the
/// text of its digits and a union's case under its tag. `Err` where the shape
/// is no value of the kind, which a codec whose type is the variable's
/// (docs/adr/0163, D12) never reads.
pub(super) fn saved(held: &Held, shape: &Shape) -> Result<Json, String> {
    match (held, shape) {
        (Held::Integer(width), Shape::Number(number)) => Ok(match i64::try_from(*number) {
            Ok(small) if width.bits <= 32 => Json::from(small),
            _ => Json::String(number.to_string()),
        }),
        (Held::Enum { .. }, Shape::Variant(name)) => Ok(Json::String(name.clone())),
        (Held::Text { .. }, Shape::Text(text)) => Ok(Json::String(text.clone())),
        (Held::Optional(_), Shape::Optional(None)) => Ok(Json::Null),
        (Held::Optional(inner), Shape::Optional(Some(present))) => saved(inner, present),
        (Held::List { elem, .. }, Shape::List(items)) => items
            .iter()
            .map(|item| saved(elem, item))
            .collect::<Result<Vec<Json>, String>>()
            .map(Json::Array),
        (Held::Record { fields, .. }, Shape::Record(members)) => {
            saved_fields(fields, members, serde_json::Map::new()).map(Json::Object)
        }
        (Held::Union { tag, cases, .. }, Shape::Case(variant, record)) => {
            let case = cases
                .iter()
                .find(|case| &case.variant == variant)
                .ok_or_else(unheld)?;
            let mut object = serde_json::Map::new();
            object.insert(tag.clone(), Json::String(variant.clone()));
            match (&case.fields, record.as_deref()) {
                (Some(fields), Some(Shape::Record(members))) => {
                    saved_fields(fields, members, object).map(Json::Object)
                }
                (None, None) => Ok(Json::Object(object)),
                _ => Err(unheld()),
            }
        }
        _ => Err(unheld()),
    }
}

/// `object` with each field of `fields` as `members` holds it, saved.
fn saved_fields(
    fields: &[(String, Held)],
    members: &std::collections::BTreeMap<String, Shape>,
    mut object: serde_json::Map<String, Json>,
) -> Result<serde_json::Map<String, Json>, String> {
    for (field, held) in fields {
        let member = members.get(field).ok_or_else(unheld)?;
        object.insert(field.clone(), saved(held, member)?);
    }
    Ok(object)
}

/// The text the grammar of a text codec prints of `value`, a value of the
/// kind `held` written as JSON in the saved form, with the value in the shape
/// the codec reads it as: the text `walker` prints of it, kept only where
/// `walker` reads it back as the same value, as a lane's reader of the same
/// plan does (docs/adr/0163, D2, checks 5 and 6). Or why no text is known of
/// it: it has no shape a grammar binds, a case or a variant of it is read by
/// no alternative, or its text is refused or reads back as another value,
/// which is a value the codec's encode refuses (D4): a number past its
/// range, a text past its bound or outside its token's language, a list past
/// its count.
pub(super) fn printed_through(
    walker: &Walker<'_>,
    held: &Held,
    value: &Json,
) -> Result<(String, Shape), String> {
    let shape = shaped(held, value)?;
    let text = walker.print(&shape)?;
    let written = Json::String(text.clone());
    match walker.read(&text) {
        Ok(read) if read == shape => Ok((text, shape)),
        Ok(_) => Err(format!(
            "the text its grammar prints of it, {written}, reads back as another value \
             (docs/adr/0163, D4)"
        )),
        Err(Unread::Refused(refused)) => Err(format!(
            "the text its grammar prints of it, {written}, is refused as `{}` at {} \
             (docs/adr/0163, D4)",
            refused.code.name(),
            shown_pointer(&refused)
        )),
        Err(Unread::Disagrees(why)) => Err(why),
    }
}

/// The place a refusal names, as a sentence names it: its pointer, or the
/// whole value.
fn shown_pointer(refused: &Refused) -> String {
    let pointer = refused.pointer();
    if pointer.is_empty() {
        "the value itself".to_string()
    } else {
        format!("`{pointer}`")
    }
}

/// A count a refusal record holds in a `uint32`, absent where it holds more,
/// as a lane writes it.
fn counted(count: usize) -> Json {
    u32::try_from(count).map_or(Json::Null, Json::from)
}

/// `refused`, the refusal of a text by a text codec, as the record of the
/// refusal document a lane writes of it (docs/adr/0163, D12), JSON in the
/// saved form of the kind `kind`: the code by its name, the pointer to the
/// place, the bound broken where there is one, and the offset of the byte
/// refused. `Err` names a field the record declares that no refusal of a
/// text codec writes.
pub(super) fn refusal_saved(kind: &Held, refused: &Refused) -> Result<Json, String> {
    let Held::Record { fields, .. } = kind else {
        return Err("the variable its refusal is written to holds no record".to_string());
    };
    let mut record = serde_json::Map::new();
    for (field, _) in fields {
        let value = match field.as_str() {
            crate::forge::lift::REFUSAL_CODE_FIELD => Json::String(refused.code.name().to_string()),
            crate::forge::lift::REFUSAL_PATH_FIELD => Json::String(refused.pointer()),
            "bound" => refused.bound.map_or(Json::Null, counted),
            crate::forge::lift::REFUSAL_OFFSET_FIELD => counted(refused.offset),
            other => {
                return Err(format!(
                    "the refusal record declares `{other}`, which no refusal of a text codec \
                     writes"
                ))
            }
        };
        record.insert(field.clone(), value);
    }
    Ok(Json::Object(record))
}

/// Why the build writes no text that a read by a grammar refuses with
/// `code`, where [`Walker::witnesses`] kept none.
pub(super) fn unwitnessed(code: Code) -> &'static str {
    match code {
        Code::NulInText => {
            "a text that holds U+0000 is one no statement is given (docs/adr/0087, section 2.3)"
        }
        Code::Unexpected | Code::OutOfRange | Code::TooLong | Code::TooMany | Code::TooFew => {
            "no text the build writes of the values the exploration names is refused so"
        }
    }
}

/// Each text `value` holds, a value of the kind `held` written as JSON in the
/// saved form, at any depth, added to `texts` in the order held, each once:
/// the texts a document may hand a lift from a value the exploration names. A
/// part that is no value of its kind adds none; the exploration is told of it
/// where the value is read.
pub(super) fn texts_named(held: &Held, value: &Json, texts: &mut Vec<String>) {
    match held {
        Held::Text { .. } => {
            if let Json::String(text) = value {
                if !texts.contains(text) {
                    texts.push(text.clone());
                }
            }
        }
        Held::Optional(inner) => {
            if !value.is_null() {
                texts_named(inner, value, texts);
            }
        }
        Held::List { elem, .. } | Held::Set { key: elem, .. } => {
            for item in value.as_array().into_iter().flatten() {
                texts_named(elem, item, texts);
            }
        }
        Held::Map { key, value: of, .. } => {
            for entry in value.as_array().into_iter().flatten() {
                if let Some([k, v]) = entry.as_array().map(Vec::as_slice) {
                    texts_named(key, k, texts);
                    texts_named(of, v, texts);
                }
            }
        }
        Held::Record { fields, .. } => fields_texts(fields, value, texts),
        Held::Union { tag, cases, .. } => {
            let case = value
                .get(tag)
                .and_then(Json::as_str)
                .and_then(|variant| cases.iter().find(|case| case.variant == variant));
            if let Some(fields) = case.and_then(|case| case.fields.as_ref()) {
                fields_texts(fields, value, texts);
            }
        }
        Held::JsonObject { .. } => super::json_object::texts(value, texts),
        Held::Integer(_)
        | Held::Decimal(_)
        | Held::Boolean
        | Held::Enum { .. }
        | Held::Bytes { .. } => {}
    }
}

/// [`texts_named`] of each field of `fields` the object `value` gives.
fn fields_texts(fields: &[(String, Held)], value: &Json, texts: &mut Vec<String>) {
    for (field, held) in fields {
        if let Some(member) = value.get(field) {
            texts_named(held, member, texts);
        }
    }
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
            identity: "Answer".to_string(),
            fields: vec![
                ("id".to_string(), integer(false, 32)),
                ("amount".to_string(), integer(true, 64)),
                ("title".to_string(), Held::Text { bound: 16 }),
                (
                    "kind".to_string(),
                    Held::Enum {
                        alias: "LiftKind".to_string(),
                        identity: "LiftKind".to_string(),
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

    /// docs/adr/0162, D9: a decimal is printed as the quoted canonical text it
    /// crosses as, which the reader of a lift reads back whole, and a number in
    /// its place is no value of it. Turns red if one is printed as a JSON number,
    /// or a number is taken for its text.
    #[test]
    fn a_decimal_is_printed_as_its_canonical_text() {
        let rate = Held::Record {
            alias: "Rate".to_string(),
            identity: "Rate".to_string(),
            fields: vec![(
                "rate".to_string(),
                Held::Decimal(crate::forge::value_type::DecimalType::new(5, 3).expect("a decimal")),
            )],
        };
        let text = printed(&rate, &json(r#"{"rate": "-0.025"}"#)).expect("a text");
        assert_eq!(text, r#"{"rate":"-0.025"}"#);
        let read = PayloadFields::lift(&text, 1, 64, None).expect("the reader takes the text");
        assert_eq!(
            read.field("rate")
                .and_then(|rate| rate.text_within(6).map(str::to_string)),
            Ok("-0.025".to_string())
        );
        for refused in ["-0.025", r#""0.25""#, "null"] {
            assert!(
                printed(&rate, &json(&format!("{{\"rate\": {refused}}}"))).is_err(),
                "{refused}"
            );
        }
    }

    /// A list is the array of its elements and a union one object of its tag
    /// among its case's members, a case of no field its tag alone
    /// (docs/adr/0092, section 2.1). Turns red if the tag is written apart
    /// from the members or first, or an element out of its order.
    #[test]
    fn a_list_and_a_union_are_printed_as_a_lift_reads_them() {
        let shape = Held::Union {
            alias: "Shape".to_string(),
            identity: "Shape".to_string(),
            tag: "kind".to_string(),
            tag_enum: "ShapeKind".to_string(),
            tag_identity: "ShapeKind".to_string(),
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
            identity: "Plan".to_string(),
            fields: vec![(
                "steps".to_string(),
                Held::List {
                    elem: Box::new(shape),
                    least: 0,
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
            identity: "Titled".to_string(),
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
            crate::PACKAGE_DIR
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

    /// The identifier of `union_semver_identifier.scxml` as the model holds
    /// its kind.
    fn identifier() -> Held {
        Held::Union {
            alias: "Identifier".to_string(),
            identity: "Identifier".to_string(),
            tag: "kind".to_string(),
            tag_enum: "IdentifierKind".to_string(),
            tag_identity: "IdentifierKind".to_string(),
            cases: vec![
                HeldCase {
                    variant: "numeric".to_string(),
                    value: 0,
                    fields: Some(vec![("number".to_string(), integer(false, 64))]),
                },
                HeldCase {
                    variant: "alphanumeric".to_string(),
                    value: 1,
                    fields: Some(vec![("text".to_string(), Held::Text { bound: 64 })]),
                },
            ],
        }
    }

    /// The version of `semver_version.scxml`, which `codec_semver_text.scxml`
    /// reads a text into, as the model holds its kind.
    fn version() -> Held {
        Held::Record {
            alias: "Version".to_string(),
            identity: "Version".to_string(),
            fields: vec![
                ("major".to_string(), integer(false, 64)),
                ("minor".to_string(), integer(false, 64)),
                ("patch".to_string(), integer(false, 64)),
                (
                    "pre".to_string(),
                    Held::List {
                        elem: Box::new(identifier()),
                        least: 0,
                        bound: 16,
                    },
                ),
                (
                    "build".to_string(),
                    Held::List {
                        elem: Box::new(Held::Text { bound: 64 }),
                        least: 0,
                        bound: 16,
                    },
                ),
            ],
        }
    }

    /// A record of a shape, each field by its name.
    fn record(fields: &[(&str, Shape)]) -> Shape {
        Shape::Record(
            fields
                .iter()
                .map(|(name, shape)| ((*name).to_string(), shape.clone()))
                .collect(),
        )
    }

    /// docs/adr/0163, D15: a value the exploration names crosses into the
    /// shape the sites of a plan write and back into the saved form, an
    /// integer of more than 32 bits saved as the text of its digits, a
    /// union's case under its tag, an absent optional as `null`. A value
    /// that holds what no part of a grammar binds, or that is no value of
    /// its kind, has no shape and says why. Turns red if a 64-bit number is
    /// saved as a number, a case's record is saved apart from its tag, or a
    /// byte string is given a shape.
    #[test]
    fn a_value_crosses_between_its_saved_form_and_the_shape_a_grammar_binds() {
        let written = json(
            r#"{"major": 1, "minor": "4", "patch": "0",
                "pre": [{"kind": "alphanumeric", "text": "beta"}, {"kind": "numeric", "number": 2}],
                "build": ["build", "7"]}"#,
        );
        let shape = shaped(&version(), &written).expect("a shape");
        let case = |variant: &str, field: &str, held: Shape| {
            Shape::Case(
                variant.to_string(),
                Some(Box::new(record(&[(field, held)]))),
            )
        };
        assert_eq!(
            shape,
            record(&[
                ("major", Shape::Number(1)),
                ("minor", Shape::Number(4)),
                ("patch", Shape::Number(0)),
                (
                    "pre",
                    Shape::List(vec![
                        case("alphanumeric", "text", Shape::Text("beta".to_string())),
                        case("numeric", "number", Shape::Number(2)),
                    ])
                ),
                (
                    "build",
                    Shape::List(vec![
                        Shape::Text("build".to_string()),
                        Shape::Text("7".to_string())
                    ])
                ),
            ])
        );
        assert_eq!(
            saved(&version(), &shape),
            Ok(json(
                r#"{"major": "1", "minor": "4", "patch": "0",
                    "pre": [{"kind": "alphanumeric", "text": "beta"}, {"kind": "numeric", "number": "2"}],
                    "build": ["build", "7"]}"#
            ))
        );
        let small = Held::Record {
            alias: "Small".to_string(),
            identity: "Small".to_string(),
            fields: vec![
                ("id".to_string(), integer(false, 32)),
                ("low".to_string(), integer(true, 8)),
                (
                    "kind".to_string(),
                    Held::Enum {
                        alias: "LiftKind".to_string(),
                        identity: "LiftKind".to_string(),
                        variants: vec![("meeting".to_string(), 0), ("task".to_string(), 1)],
                    },
                ),
                (
                    "note".to_string(),
                    Held::Optional(Box::new(Held::Text { bound: 8 })),
                ),
                (
                    "shape".to_string(),
                    Held::Union {
                        alias: "Shape".to_string(),
                        identity: "Shape".to_string(),
                        tag: "kind".to_string(),
                        tag_enum: "ShapeKind".to_string(),
                        tag_identity: "ShapeKind".to_string(),
                        cases: vec![HeldCase {
                            variant: "dot".to_string(),
                            value: 0,
                            fields: None,
                        }],
                    },
                ),
            ],
        };
        for (written, note) in [
            (
                r#"{"id": 7, "low": -3, "kind": "task", "note": null, "shape": {"kind": "dot"}}"#,
                Shape::Optional(None),
            ),
            (
                r#"{"id": 7, "low": -3, "kind": "task", "note": "hi", "shape": {"kind": "dot"}}"#,
                Shape::Optional(Some(Box::new(Shape::Text("hi".to_string())))),
            ),
        ] {
            let shape = shaped(&small, &json(written)).expect("a shape");
            assert_eq!(
                shape,
                record(&[
                    ("id", Shape::Number(7)),
                    ("low", Shape::Number(-3)),
                    ("kind", Shape::Variant("task".to_string())),
                    ("note", note),
                    ("shape", Shape::Case("dot".to_string(), None)),
                ])
            );
            assert_eq!(saved(&small, &shape), Ok(json(written)));
        }
        // What has no shape, and what is no value of its kind.
        let bytes = json(
            r#"{"id": 7, "amount": "-42", "title": "Plan", "kind": "task", "note": null,
                "tag": {"hex": "6162"}, "priority": 1}"#,
        );
        for (held, written, why) in [
            (
                answer(),
                bytes,
                "it holds a decimal, a truth value, a byte string, a map, a set or a JSON object \
                 of no schema, which no part of a grammar binds (docs/adr/0163, D3)",
            ),
            (
                version(),
                json(r#"{"major": 1}"#),
                "the field `minor` is given no value",
            ),
            (
                identifier(),
                json(r#"{"kind": "other"}"#),
                "`other` is no case of the union `Identifier`",
            ),
            (
                identifier(),
                json(r#"{"number": 1}"#),
                "{\"number\":1} names no case of the union `Identifier` by its `kind`",
            ),
            (integer(false, 8), json("true"), "true is no integer"),
            (Held::Text { bound: 8 }, json("7"), "7 is no text"),
        ] {
            assert_eq!(shaped(&held, &written), Err(why.to_string()), "{written}");
        }
        let unheld = Err("the value read is no value of the kind the variable holds".to_string());
        assert_eq!(
            saved(&integer(false, 8), &Shape::Text("a".to_string())),
            unheld
        );
        assert_eq!(
            saved(&identifier(), &Shape::Case("other".to_string(), None)),
            unheld
        );
        assert_eq!(
            saved(&identifier(), &Shape::Case("numeric".to_string(), None)),
            unheld
        );
        assert_eq!(saved(&version(), &record(&[])), unheld);
    }

    /// docs/adr/0163, D15, "A violation through a lift", over the codec every
    /// lane reads a version by: the text the grammar prints of a value is
    /// kept, with the value as the codec reads it, only where the plan reads
    /// it back as the value. A value the codec's encode refuses (D4) has no
    /// text and says how its text reads: an alphanumeric identifier with no
    /// letter as a number, a number past its type and an empty build
    /// identifier as refusals, each by its code and place. Turns red if a
    /// text is kept that reads back as another value or is refused, or if a
    /// value with no text does not say why.
    #[test]
    fn the_text_a_grammar_prints_is_kept_only_where_it_reads_back_as_the_value() {
        let machine = crate::parser::SCXMLParser::new()
            .parse_file(&format!(
                "{}/tests/fixtures/static_datamodel/static_lift_version.scxml",
                crate::PACKAGE_DIR
            ))
            .expect("the statechart parses");
        let codec = &machine.imported_text_codecs["VersionText"];
        let walker = Walker::new(&codec.plan, &codec.value_type, &codec.scope)
            .expect("the plan fits its type");
        let whole = json(
            r#"{"major": "1", "minor": "4", "patch": "0",
                "pre": [{"kind": "alphanumeric", "text": "beta"}, {"kind": "numeric", "number": "2"}],
                "build": ["build", "7"]}"#,
        );
        let (text, shape) = printed_through(&walker, &version(), &whole).expect("a text");
        assert_eq!(text, "1.4.0-beta.2+build.7");
        assert_eq!(saved(&version(), &shape), Ok(whole));
        assert_eq!(walker.read(&text), Ok(shape));
        let versioned = |pre: &str, build: &str, major: &str| {
            json(&format!(
                r#"{{"major": "{major}", "minor": "0", "patch": "0", "pre": [{pre}], "build": [{build}]}}"#
            ))
        };
        for (value, why) in [
            (
                versioned(r#"{"kind": "alphanumeric", "text": "7"}"#, "", "1"),
                "the text its grammar prints of it, \"1.0.0-7\", reads back as another value \
                 (docs/adr/0163, D4)",
            ),
            (
                versioned("", r#""a.b""#, "1"),
                "the text its grammar prints of it, \"1.0.0+a.b\", reads back as another value \
                 (docs/adr/0163, D4)",
            ),
            (
                versioned("", "", "18446744073709551616"),
                "the text its grammar prints of it, \"18446744073709551616.0.0\", is refused as \
                 `outOfRange` at `/major` (docs/adr/0163, D4)",
            ),
            (
                versioned("", r#""""#, "1"),
                "the text its grammar prints of it, \"1.0.0+\", is refused as `unexpected` at \
                 `/build/0` (docs/adr/0163, D4)",
            ),
            (
                versioned(r#"{"kind": "other"}"#, "", "1"),
                "`other` is no case of the union `Identifier`",
            ),
        ] {
            assert_eq!(
                printed_through(&walker, &version(), &value),
                Err(why.to_string()),
                "{value}"
            );
        }
        let whole_value = Refused {
            code: Code::Unexpected,
            offset: 3,
            place: Vec::new(),
            bound: None,
        };
        assert_eq!(shown_pointer(&whole_value), "the value itself");
    }

    /// docs/adr/0163, D12: the refusal of a text by a text codec is saved as
    /// the record a lane writes of it, the code by its name, the pointer to
    /// the place, the bound broken or `null`, and the offset, a count past
    /// `uint32` absent. A record that declares another field, and a variable
    /// that holds no record, have no such refusal and say so. Turns red if
    /// the place is saved as anything but its pointer, the offset is left
    /// out, or a field no codec writes is given a value.
    #[test]
    fn a_refusal_of_a_text_codec_is_saved_as_the_record_a_lane_writes() {
        use crate::forge::grammar_walk::Step;
        let fields = |more: &[&str]| {
            let mut fields = vec![
                (
                    "code".to_string(),
                    Held::Enum {
                        alias: "RefusalCode".to_string(),
                        identity: "RefusalCode".to_string(),
                        variants: vec![("unexpected".to_string(), 0), ("tooLong".to_string(), 1)],
                    },
                ),
                ("path".to_string(), Held::Text { bound: 64 }),
                (
                    "bound".to_string(),
                    Held::Optional(Box::new(integer(false, 32))),
                ),
                (
                    "offset".to_string(),
                    Held::Optional(Box::new(integer(false, 32))),
                ),
            ];
            fields.extend(more.iter().map(|name| ((*name).to_string(), Held::Boolean)));
            Held::Record {
                alias: "Refusal".to_string(),
                identity: "Refusal".to_string(),
                fields,
            }
        };
        let refused = Refused {
            code: Code::TooLong,
            offset: 19,
            place: vec![Step::Member("build".to_string()), Step::Index(1)],
            bound: Some(64),
        };
        assert_eq!(
            refusal_saved(&fields(&[]), &refused),
            Ok(json(
                r#"{"code": "tooLong", "path": "/build/1", "bound": 64, "offset": 19}"#
            ))
        );
        let far = Refused {
            code: Code::Unexpected,
            offset: usize::try_from(u64::from(u32::MAX) + 1).expect("a count of 64 bits"),
            place: Vec::new(),
            bound: None,
        };
        assert_eq!(
            refusal_saved(&fields(&[]), &far),
            Ok(json(
                r#"{"code": "unexpected", "path": "", "bound": null, "offset": null}"#
            ))
        );
        assert_eq!(
            refusal_saved(&fields(&["line"]), &refused),
            Err(
                "the refusal record declares `line`, which no refusal of a text codec writes"
                    .to_string()
            )
        );
        assert_eq!(
            refusal_saved(&Held::Boolean, &refused),
            Err("the variable its refusal is written to holds no record".to_string())
        );
    }

    /// docs/adr/0163, D15: the texts a value the exploration names holds are
    /// each one a document may hand a lift, at any depth: a text itself, a
    /// present optional's, each element's of a list, key's and value's of a
    /// map, key's of a set and field's of a union's case, in the order held
    /// and each once. A part that is no value of its kind adds none. Turns
    /// red if a text inside a list or a case is missed, a text is added
    /// twice, or a number is taken for a text.
    #[test]
    fn the_texts_a_named_value_holds_are_gathered_at_any_depth() {
        let text = || Box::new(Held::Text { bound: 8 });
        let kind = Held::Record {
            alias: "Given".to_string(),
            identity: "Given".to_string(),
            fields: vec![
                ("text".to_string(), Held::Text { bound: 96 }),
                ("note".to_string(), Held::Optional(text())),
                (
                    "many".to_string(),
                    Held::List {
                        elem: text(),
                        least: 0,
                        bound: 4,
                    },
                ),
                (
                    "by".to_string(),
                    Held::Map {
                        key: text(),
                        value: text(),
                        bound: 2,
                    },
                ),
                (
                    "of".to_string(),
                    Held::Set {
                        key: text(),
                        bound: 2,
                    },
                ),
                ("which".to_string(), identifier()),
                ("count".to_string(), integer(false, 8)),
            ],
        };
        let mut texts = vec!["seen".to_string()];
        texts_named(
            &kind,
            &json(
                r#"{"text": "1.0.0", "note": null, "many": ["a", "1.0.0", "seen", "b"],
                    "by": [["k", "v"]], "of": ["s"],
                    "which": {"kind": "alphanumeric", "text": "w"}, "count": 3}"#,
            ),
            &mut texts,
        );
        assert_eq!(texts, ["seen", "1.0.0", "a", "b", "k", "v", "s", "w"]);
        texts_named(
            &kind,
            &json(
                r#"{"text": 7, "note": "hi", "many": "a", "by": [["only"]],
                    "which": {"kind": "numeric", "number": 1}}"#,
            ),
            &mut texts,
        );
        assert_eq!(texts, ["seen", "1.0.0", "a", "b", "k", "v", "s", "w", "hi"]);
    }
}
