// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A JSON object of no schema in a model (docs/adr/0163, "Amendment
//! (2026-12-27)", V5).
//!
//! The model holds one as the function from the name of each member of its
//! first level to the canonical text of that member (`JsonObjectOf` of
//! `docs/formal/Values.tla`). The build reads each value an exploration names
//! by the one reader of the type, so the canonical texts of the model are those
//! of a lane ([`canonical`], [`term`]), and writes one a run holds back as the
//! object itself, the form a saved state and a run trace hold it in
//! ([`saved`]).
//!
//! The values explored are the ones the exploration names, so what a machine
//! does with a member is judged only where one of them has it. Which shapes of
//! each member the machine reads none of them has is gathered here
//! ([`unexplored`]) and said by the judgement.

use std::collections::{BTreeMap, BTreeSet};

use sce_json_text::object::{members, HeapRoom};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::document_model::Held;
use super::static_terms::code_points;

/// The canonical text of the object `text` says, held to the three bounds; or
/// why it is no value of the type.
fn canonical_of(text: &str, bytes: usize, depth: usize, count: usize) -> Result<String, String> {
    let mut room = HeapRoom::new(text, bytes, depth, count);
    let mut held = String::new();
    room.room()
        .read(text)
        .map_err(|refused| format!("it {refused}"))?
        .write(&mut held)
        .unwrap_or_else(|never| match never {});
    Ok(held)
}

/// A bound of the type as a length.
fn length(bound: u32) -> usize {
    usize::try_from(bound).unwrap_or(usize::MAX)
}

/// The canonical text of `value`, a value of
/// `json_object[bytes, depth D, members K]` as an exploration writes one: the
/// object itself. Or why it is none.
pub(super) fn canonical(
    value: &Json,
    bytes: u32,
    depth: u32,
    count: u32,
) -> Result<String, String> {
    canonical_of(
        &value.to_string(),
        length(bytes),
        length(depth),
        length(count),
    )
    .map_err(|why| {
        format!("{value} is no json_object[{bytes}, depth {depth}, members {count}]: {why}")
    })
}

/// The text the JSON string `quoted` says.
fn said(quoted: &str) -> String {
    serde_json::from_str(quoted).expect("a name of a canonical text is a JSON string")
}

/// The value whose canonical text is `object` as TLA+.
pub(super) fn term(object: &str) -> String {
    let each: Vec<String> = members(object)
        .map(|(name, text)| format!("<<{}, {}>>", code_points(&said(name)), code_points(text)))
        .collect();
    format!("JsonObjectOf(<<{}>>)", each.join(", "))
}

/// The object of `pairs`, each member's name and its canonical text, as the
/// object itself: what a saved state holds. None where a text is no JSON.
pub(super) fn saved(pairs: Vec<(String, String)>) -> Option<Json> {
    pairs
        .into_iter()
        .map(|(name, text)| Some((name, serde_json::from_str::<Json>(&text).ok()?)))
        .collect::<Option<serde_json::Map<String, Json>>>()
        .map(Json::Object)
}

/// Each text `value` gives a document that reads it by `member()`: the
/// canonical text of each member of its first level, added to `texts` once. A
/// value that is no object adds none; the exploration is told of it where the
/// value is read.
pub(super) fn texts(value: &Json, texts: &mut Vec<String>) {
    let Ok(held) = canonical_of(&value.to_string(), usize::MAX, usize::MAX, usize::MAX) else {
        return;
    };
    for (_, text) in members(&held) {
        if !texts.iter().any(|known| known == text) {
            texts.push(text.to_string());
        }
    }
}

/// Whether a value of the kind `held` holds a JSON object of no schema, at any
/// depth.
fn holds(held: &Held) -> bool {
    match held {
        Held::JsonObject { .. } => true,
        Held::Integer(_)
        | Held::Decimal(_)
        | Held::Boolean
        | Held::Enum { .. }
        | Held::Text { .. }
        | Held::Bytes { .. } => false,
        Held::Record { fields, .. } => fields.iter().any(|(_, held)| holds(held)),
        Held::Union { cases, .. } => cases
            .iter()
            .flat_map(|case| case.fields.iter().flatten())
            .any(|(_, held)| holds(held)),
        Held::Optional(inner) => holds(inner),
        Held::List { elem, .. } | Held::Set { key: elem, .. } => holds(elem),
        Held::Map { key, value, .. } => holds(key) || holds(value),
    }
}

/// That `value`, which an exploration's reader read of the JSON text
/// `written`, says what the text does, where a value of the kind `held` holds
/// an object of no schema: that reader holds a number past 64 bits as a double
/// and the last of two members of one name, and every lane reads the one by its
/// exact digits and refuses the other. A text it changed is refused, rather
/// than another value explored in its place.
pub(super) fn kept(held: &Held, written: &str, value: &Json) -> Result<(), String> {
    if !holds(held) {
        return Ok(());
    }
    let whole = |text: &str| {
        canonical_of(
            &format!("{{\"\":{text}}}"),
            usize::MAX,
            usize::MAX,
            usize::MAX,
        )
    };
    let meant = whole(written).map_err(|why| format!("`{written}` is no value: {why}"))?;
    let read = whole(&value.to_string());
    if read.as_ref() == Ok(&meant) {
        return Ok(());
    }
    Err(format!(
        "`{written}` holds a number of more digits than the reader of an exploration keeps, so \
         it is no value a run is made with"
    ))
}

/// Where a machine holds an object of no schema: the field of a record or of a
/// union by the document that declares it, or a variable.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The document the field is declared by; empty for a variable.
    declared: String,
    /// The field, or the variable.
    id: String,
}

impl Place {
    pub(super) fn field(declared: &str, id: &str) -> Self {
        Self {
            declared: declared.to_string(),
            id: id.to_string(),
        }
    }

    pub(super) fn variable(id: &str) -> Self {
        Self {
            declared: String::new(),
            id: id.to_string(),
        }
    }
}

/// A read of a member, `member(v, 'name')`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemberRead {
    /// The member's name.
    pub name: String,
    /// The object read, as the document names it.
    pub of: String,
    /// Where the object stands, for one read from a place.
    pub place: Option<Place>,
}

/// What a member of an object can be, as `member()` tells it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    /// The object has no member of the name.
    Absent,
    /// The member is JSON `null`.
    Null,
    /// The member is a number, a text or a truth value.
    Scalar,
    /// The member is an object or an array.
    Nested,
}

impl Shape {
    const ALL: [Shape; 4] = [Shape::Absent, Shape::Null, Shape::Scalar, Shape::Nested];

    fn of(member: Option<&Json>) -> Self {
        match member {
            None => Shape::Absent,
            Some(Json::Null) => Shape::Null,
            Some(Json::Bool(_) | Json::Number(_) | Json::String(_)) => Shape::Scalar,
            Some(Json::Array(_) | Json::Object(_)) => Shape::Nested,
        }
    }

    /// The shape in words.
    fn word(self) -> &'static str {
        match self {
            Shape::Absent => "absent",
            Shape::Null => "null",
            Shape::Scalar => "a number, a text or a truth value",
            Shape::Nested => "an object or an array",
        }
    }
}

/// An object an exploration names, where the machine is given it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExploredObject {
    place: Option<Place>,
    members: serde_json::Map<String, Json>,
}

/// Each object of no schema `value` holds, a value of the kind `held` an
/// exploration names, with where it stands, added to `found`; `at` is where
/// `value` itself does.
pub(super) fn gather(
    held: &Held,
    value: &Json,
    at: Option<Place>,
    found: &mut Vec<ExploredObject>,
) {
    match held {
        Held::JsonObject { .. } => {
            if let Json::Object(members) = value {
                found.push(ExploredObject {
                    place: at,
                    members: members.clone(),
                });
            }
        }
        Held::Optional(inner) => gather(inner, value, at, found),
        Held::List { elem, .. } | Held::Set { key: elem, .. } => {
            for item in value.as_array().into_iter().flatten() {
                gather(elem, item, at.clone(), found);
            }
        }
        Held::Map { key, value: of, .. } => {
            for entry in value.as_array().into_iter().flatten() {
                if let Some([k, v]) = entry.as_array().map(Vec::as_slice) {
                    gather(key, k, at.clone(), found);
                    gather(of, v, at.clone(), found);
                }
            }
        }
        Held::Record {
            identity, fields, ..
        } => gather_fields(identity, fields, value, found),
        Held::Union {
            identity,
            tag,
            cases,
            ..
        } => {
            let case = value
                .get(tag)
                .and_then(Json::as_str)
                .and_then(|variant| cases.iter().find(|case| case.variant == variant));
            if let Some(fields) = case.and_then(|case| case.fields.as_ref()) {
                gather_fields(identity, fields, value, found);
            }
        }
        Held::Integer(_)
        | Held::Decimal(_)
        | Held::Boolean
        | Held::Enum { .. }
        | Held::Text { .. }
        | Held::Bytes { .. } => {}
    }
}

/// [`gather`] of each field of `fields`, which `declared` declares, the object
/// `value` gives.
fn gather_fields(
    declared: &str,
    fields: &[(String, Held)],
    value: &Json,
    found: &mut Vec<ExploredObject>,
) {
    for (field, held) in fields {
        if let Some(member) = value.get(field) {
            gather(held, member, Some(Place::field(declared, field)), found);
        }
    }
}

/// A member a machine or its properties read, with the shapes of it no object
/// the exploration names has: nothing is judged of what is done with one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnexploredMember {
    /// The member's name.
    pub member: String,
    /// The object it is read of, as the document names it.
    pub of: String,
    /// The shapes, at least one.
    pub missing: Vec<Shape>,
}

impl std::fmt::Display for UnexploredMember {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let missing: Vec<&str> = self.missing.iter().map(|shape| shape.word()).collect();
        write!(
            f,
            "member({}, '{}') is judged of no object where the member is {}: the exploration \
             names none",
            self.of,
            self.member,
            missing.join(", or ")
        )
    }
}

/// Each member among `reads` whose every shape no object of `explored` has, in
/// the order of its name. A read is held to the objects given where its object
/// stands, since a member that is null in one field says nothing of another
/// field's; one of an object no value is given to there, a variable another
/// place's object is assigned to, to every object the exploration names.
pub(super) fn unexplored(
    reads: &BTreeSet<MemberRead>,
    explored: &[ExploredObject],
) -> Vec<UnexploredMember> {
    let mut seen: BTreeMap<&MemberRead, BTreeSet<Shape>> = BTreeMap::new();
    for read in reads {
        let given: Vec<&ExploredObject> = explored
            .iter()
            .filter(|object| read.place.is_some() && object.place == read.place)
            .collect();
        let given = if given.is_empty() {
            explored.iter().collect()
        } else {
            given
        };
        seen.insert(
            read,
            given
                .iter()
                .map(|object| Shape::of(object.members.get(&read.name)))
                .collect(),
        );
    }
    seen.into_iter()
        .filter_map(|(read, seen)| {
            let missing: Vec<Shape> = Shape::ALL
                .into_iter()
                .filter(|shape| !seen.contains(shape))
                .collect();
            (!missing.is_empty()).then(|| UnexploredMember {
                member: read.name.clone(),
                of: read.of.clone(),
                missing,
            })
        })
        .collect()
}

/// The rows `docs/formal/JsonObjectLaws.tla` holds of `table`, the text of
/// `tests/json_text/json_object_members.json`: each case's two values as a
/// module this generator writes holds them, what `member()` answers of each
/// name and whether the first holds the members of the second. A lane's runtime
/// answers the same table, so a model that read a member otherwise is told
/// apart from the lanes by a run and not by reading.
pub fn law_rows(table: &str) -> Result<String, String> {
    let table: Json =
        serde_json::from_str(table).map_err(|error| format!("the table is no JSON: {error}"))?;
    let cases = table["cases"]
        .as_array()
        .ok_or_else(|| "the table has no `cases`".to_string())?;
    let mut rows = Vec::with_capacity(cases.len());
    for case in cases {
        let name = case["name"]
            .as_str()
            .ok_or_else(|| format!("{case} has no `name`"))?;
        let value = |side: &str| {
            let text = case[side]
                .as_str()
                .ok_or_else(|| format!("{name}: no `{side}`"))?;
            canonical_of(text, usize::MAX, usize::MAX, usize::MAX)
                .map(|held| term(&held))
                .map_err(|why| format!("{name}, `{side}`: {why}"))
        };
        let mut reads = Vec::new();
        for (member, text) in case["members"]
            .as_object()
            .ok_or_else(|| format!("{name}: no `members`"))?
        {
            let answer = match text {
                Json::Null => "Absent".to_string(),
                Json::String(text) => format!("Present({})", code_points(text)),
                _ => return Err(format!("{name}: `{member}` is no text and no null")),
            };
            reads.push(format!("<<{}, {answer}>>", code_points(member)));
        }
        let contains = case["contains"]
            .as_bool()
            .ok_or_else(|| format!("{name}: no `contains`"))?;
        rows.push(format!(
            "    \\* {name}\n    [object |-> {},\n     part |-> {},\n     members |-> <<{}>>,\n     \
             contains |-> {}]",
            value("object")?,
            value("part")?,
            reads.join(", "),
            if contains { "TRUE" } else { "FALSE" }
        ));
    }
    Ok(rows.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object() -> Held {
        Held::JsonObject {
            bytes: 64,
            depth: 3,
            members: 8,
        }
    }

    /// V5: a value is the function of its members' canonical texts, whatever
    /// the spelling and the order it is written in, and comes back as the
    /// object. Red where a name keeps its escapes, a text its spelling, or an
    /// empty object is no function.
    #[test]
    fn an_object_is_written_by_its_members_canonical_texts() {
        let written = json!({"b": [1.0, {"d": 1, "c": null}], "a": "x"});
        let held = canonical(&written, 64, 3, 8).expect("a value of the type");
        assert_eq!(held, r#"{"a":"x","b":[1,{"c":null,"d":1}]}"#);
        assert_eq!(
            term(&held),
            format!(
                "JsonObjectOf(<<<<{}, {}>>, <<{}, {}>>>>)",
                code_points("a"),
                code_points("\"x\""),
                code_points("b"),
                code_points(r#"[1,{"c":null,"d":1}]"#),
            )
        );
        assert_eq!(term("{}"), "JsonObjectOf(<<>>)");
        assert_eq!(
            term(r#"{"a\"b":0}"#),
            format!("JsonObjectOf(<<<<{}, <<48>>>>>>)", code_points("a\"b"))
        );
        assert_eq!(
            saved(vec![
                ("a".to_string(), "\"x\"".to_string()),
                ("b".to_string(), "[1]".to_string()),
            ]),
            Some(json!({"a": "x", "b": [1]}))
        );
        assert_eq!(saved(Vec::new()), Some(json!({})));
    }

    /// A value past a bound of the type is refused, and so is a text whose
    /// number or whose repeated member the reader of an exploration would
    /// change. Red where another value is explored in its place.
    #[test]
    fn a_value_the_type_does_not_hold_is_refused() {
        for (written, what) in [
            (json!({"a": {"b": {"c": 1}}}), None),
            (json!({"a": {"b": {"c": {}}}}), Some("depth 3")),
            (json!({"a": "x".repeat(64)}), Some("json_object[64")),
            (json!([1]), Some("json_object[64")),
        ] {
            let answer = canonical(&written, 64, 3, 8);
            match what {
                None => assert!(answer.is_ok(), "{written}: {answer:?}"),
                Some(what) => {
                    let why = answer.expect_err("past a bound");
                    assert!(why.contains(what), "{why}");
                }
            }
        }
        let whole = |written: &str, held: &Held| {
            let value: Json = serde_json::from_str(written).expect("JSON");
            kept(held, written, &value)
        };
        for text in [r#"{"n":9007199254740993}"#, r#"{"n":1.0, "m":[0.5]}"#] {
            assert_eq!(whole(text, &object()), Ok(()), "{text}");
        }
        for text in [r#"{"n":0.1000000000000000055}"#, r#"{"n":1,"n":2}"#] {
            assert!(whole(text, &object()).is_err(), "{text}");
            assert_eq!(whole(text, &Held::Boolean), Ok(()), "{text}");
        }
    }

    /// The shapes of a member no object given to its place has are named, and
    /// an object of another field answers for none of them. Red where a null
    /// member is read as none, or the objects of every field are read together.
    #[test]
    fn each_shape_of_a_member_no_object_has_is_named() {
        let asset = Held::Record {
            alias: "asset".to_string(),
            identity: "asset.scxml".to_string(),
            fields: vec![
                ("extra".to_string(), Held::Optional(Box::new(object()))),
                ("other".to_string(), object()),
            ],
        };
        let mut explored = Vec::new();
        for value in [
            json!({"extra": {"due": null}, "other": {"due": [1]}}),
            json!({"extra": {"due": 1}, "other": {}}),
            json!({"extra": null, "other": {}}),
        ] {
            gather(&asset, &value, None, &mut explored);
        }
        let read = |of: &str, place: Option<Place>| MemberRead {
            name: "due".to_string(),
            of: of.to_string(),
            place,
        };
        let missing = |read: MemberRead| {
            unexplored(&BTreeSet::from([read]), &explored)
                .into_iter()
                .flat_map(|lack| lack.missing)
                .collect::<Vec<_>>()
        };
        let field = |id: &str| Some(Place::field("asset.scxml", id));
        assert_eq!(
            missing(read("asset.extra", field("extra"))),
            [Shape::Absent, Shape::Nested]
        );
        assert_eq!(
            missing(read("asset.other", field("other"))),
            [Shape::Null, Shape::Scalar]
        );
        // A variable no value is given to holds the object of any field.
        assert!(missing(read("held", Some(Place::variable("held")))).is_empty());
        assert!(missing(read("held", None)).is_empty());
        let lack = unexplored(
            &BTreeSet::from([read("asset.extra", field("extra"))]),
            &explored,
        );
        assert_eq!(
            lack[0].to_string(),
            "member(asset.extra, 'due') is judged of no object where the member is absent, or an \
             object or an array: the exploration names none"
        );
    }
}
