// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `json_object[B, depth D, members K]`: a JSON object of a shape no document
//! declares, held as its canonical text (docs/adr/0163, "Amendment
//! (2026-12-25)", A1). `B` is the most UTF-8 bytes of that text, `D` the most
//! levels the value nests, its own object the first, and `K` the most members
//! the objects of the value hold together, at every depth.
//!
//! The three bounds are the type's, each a number or `name=N`, and all three are
//! written on every use: `B` is what a value takes, `D` the stack its one reader
//! holds and `K` that reader's table of members, so a build with no heap sizes
//! each. They are judged as written and again after a build moved one by its name
//! ([`JsonObjectType::refusal`]).
//!
//! Where a value of the type may stand is judged where a document's types are
//! read together ([`crate::forge::json_object_positions`]), and which lanes serve
//! it is one table ([`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`]).

use std::fmt;

use super::{
    bound_inside, enter_case, enter_record, enter_union, inner_bound, leave_case, Bound, BoundSlot,
    Cursor, SizeError, TypeEnv, TypeOf, TypeRefusal, ValueType,
};

/// The record of the type, as a refusal names it.
pub const JSON_OBJECT: &str = "docs/adr/0163, \"Amendment (2026-12-25)\"";

/// The record of what a view does with a value of the type.
pub const JSON_OBJECT_IN_A_VIEW: &str = "docs/adr/0163, \"Amendment (2026-12-27)\"";

/// The record a refusal of a value of the type names, where it stands in a place
/// that holds none.
pub const JSON_OBJECT_LANDING: &str = "docs/adr/0163, \"Amendment (2026-12-25)\", A1";

/// The three bounds of `json_object[B, depth D, members K]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonObjectType {
    /// The most UTF-8 bytes of a value's canonical text.
    pub bytes: Bound,
    /// The most levels a value nests, its own object the first.
    pub depth: Bound,
    /// The most members the objects of a value hold, together.
    pub members: Bound,
}

impl JsonObjectType {
    /// The constructor, as the grammar spells it.
    pub const WORD: &'static str = "json_object";

    /// The bytes of the shortest value, `{}`.
    pub const LEAST_BYTES: u32 = 2;

    /// Why the type has no value, or `None`: a bound of bytes below those of
    /// `{}`. A bound of zero is no bound of the grammar, so `D` and `K` are at
    /// least 1 wherever one is read.
    pub fn refusal(&self) -> Option<TypeRefusal> {
        (self.bytes.max < Self::LEAST_BYTES).then(|| TypeRefusal::JsonObjectTooSmall {
            place: self.to_string(),
            bytes: self.bytes.max,
        })
    }

    /// The same type with each of its bounds put through `moved`.
    pub(super) fn each_bound(self, mut moved: impl FnMut(Bound) -> Bound) -> Self {
        Self {
            bytes: moved(self.bytes),
            depth: moved(self.depth),
            members: moved(self.members),
        }
    }

    /// The numbers of its three bounds in this build, whatever names move them:
    /// the bytes, the levels and the members.
    pub fn numbers(&self) -> (u32, u32, u32) {
        (self.bytes.max, self.depth.max, self.members.max)
    }

    /// The same type, each bound its number in this build and no name: how a
    /// text a build is held to later spells it, since the name a build moves a
    /// bound by says nothing of the values it holds.
    pub fn by_numbers(&self) -> Self {
        self.clone().each_bound(|bound| Bound::of(bound.max))
    }

    /// Whether every value of the type is one of `place`: each bound of the
    /// place is at least the type's own (A1, "Assigning").
    pub fn fits(&self, place: &Self) -> bool {
        let (bytes, depth, members) = self.numbers();
        let (most_bytes, most_depth, most_members) = place.numbers();
        bytes <= most_bytes && depth <= most_depth && members <= most_members
    }
}

impl fmt::Display for JsonObjectType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}[{}, depth {}, members {}]",
            Self::WORD,
            bound_inside(&self.bytes),
            bound_inside(&self.depth),
            bound_inside(&self.members)
        )
    }
}

/// The bracket after `json_object`, read from the cursor on: its three bounds in
/// their one order, the second after the word `depth` and the third after
/// `members`, as docs/adr/0164, D3 writes the second bound of a member's use.
pub(super) fn read(cursor: &mut Cursor<'_>, start: usize) -> Result<JsonObjectType, TypeRefusal> {
    let text = cursor.text;
    cursor.skip_ws();
    if cursor.peek() != Some('[') {
        return Err(TypeRefusal::JsonObjectBounds {
            place: cursor.since(start),
        });
    }
    let open = cursor.pos + 1;
    let Some(close) = text[open..].find(']') else {
        return Err(TypeRefusal::Malformed {
            place: cursor.since(start),
            expected: "a `]` closes the bounds",
        });
    };
    let inside = &text[open..open + close];
    cursor.pos = open + close + 1;
    let place = cursor.since(start);
    let unstated = || TypeRefusal::JsonObjectBounds {
        place: place.clone(),
    };
    let parts: Vec<&str> = inside.split(',').collect();
    let [bytes, depth, members] = parts.as_slice() else {
        return Err(unstated());
    };
    let bound = |written: &str| {
        inner_bound(written).ok_or_else(|| TypeRefusal::BadBound {
            place: JsonObjectType::WORD.to_string(),
            written: written.trim().to_string(),
        })
    };
    let depth = named_bound("depth", depth).ok_or_else(unstated)?;
    let members = named_bound("members", members).ok_or_else(unstated)?;
    let ty = JsonObjectType {
        bytes: bound(bytes)?,
        depth: bound(depth)?,
        members: bound(members)?,
    };
    match ty.refusal() {
        Some(refusal) => Err(refusal),
        None => Ok(ty),
    }
}

/// What follows `word` and a space in `part`, a bound written after its name.
fn named_bound<'t>(word: &str, part: &'t str) -> Option<&'t str> {
    part.trim()
        .strip_prefix(word)
        .filter(|bound| bound.starts_with(char::is_whitespace))
}

/// One step from a JSON value to a part of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum JsonStep {
    /// The member of an object under this name.
    Member(String),
    /// Every element of an array.
    Each,
    /// The object of a union the way stands at, where its tag `tag` holds the
    /// case `variant`. A case's fields lie beside the tag, so the step enters no
    /// part of its own; two cases may each hold a field of one name, of two
    /// types, and it says in which of them the way goes on.
    Case { tag: String, variant: String },
}

/// A place of a type's JSON form that holds a JSON object of no schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonObjectPlace {
    /// The way to it from the value's root.
    pub way: Vec<JsonStep>,
    /// The type the place declares.
    pub ty: JsonObjectType,
}

/// Every place of a value of `ty` that holds a JSON object of no schema, in the
/// order the types declare them: the parts a reader of the value's text holds to
/// a depth of their own (A4), each to its own `D`, where the text around them is
/// held to the depth of the type's own values
/// ([`super::own_container_depth`]). A map and a set have no wire form and are
/// entered by none; so is a member of an inductive document, which holds no such
/// object.
pub fn json_object_places(
    ty: &ValueType,
    env: &dyn TypeEnv,
) -> Result<Vec<JsonObjectPlace>, SizeError> {
    let mut found = Vec::new();
    collect(ty, env, &mut Vec::new(), &mut Vec::new(), &mut found)?;
    Ok(found)
}

/// Where a value of a type stands, as A1 asks of a place that would hold a JSON
/// object of no schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonObjectStands {
    /// A field of an event schema or a variable of a statechart, or an optional
    /// of either: the object itself may stand here, and a record that holds one,
    /// or a union a case of which holds such a record.
    Held,
    /// An element of a list, or the value of a map, that stands where one is held:
    /// a record that holds one may stand here, and such a union, and no object of
    /// its own.
    Element,
    /// Any other place: no object, and nothing that holds one.
    Nowhere,
}

impl JsonObjectStands {
    /// Where an element of a list that stands here stands, and the value of a map
    /// that does.
    fn element(self) -> Self {
        match self {
            Self::Held | Self::Element => Self::Element,
            Self::Nowhere => Self::Nowhere,
        }
    }

    /// Where a field of a record that stands here stands.
    fn field(self) -> Self {
        match self {
            Self::Held | Self::Element => Self::Held,
            Self::Nowhere => Self::Nowhere,
        }
    }
}

/// A JSON object of no schema that a type holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldJsonObject {
    /// The field of a record it is held in, each step one record deeper
    /// (`item.extra`), or none where the type itself writes it.
    pub field: Option<String>,
    /// Its type.
    pub ty: JsonObjectType,
}

impl HeldJsonObject {
    /// The same object as the record that holds what it is held in says it: under
    /// the field `id`.
    fn under(self, id: &str) -> Self {
        Self {
            field: Some(match self.field {
                Some(below) => format!("{id}.{below}"),
                None => id.to_string(),
            }),
            ty: self.ty,
        }
    }
}

/// The first JSON object of no schema a value of `ty` would hold in a place that
/// holds none (A1), where the value stands at `stands`: the type's own parts in
/// the order they are written, and each field of the records it names and of the
/// records the cases of the unions it names hold, read in their own documents. The
/// record of a union's case stands where the union does, the value of a map as an
/// element of a list does, and no key of one holds one. A record met again
/// inside itself ends the walk ([`super::contains_itself`] refuses it), and a name
/// `env` does not hold is another rule's to refuse. A member of an inductive
/// document is held to this rule where its own document is read.
pub fn misplaced_json_object<B: BoundSlot>(
    ty: &TypeOf<B>,
    stands: JsonObjectStands,
    env: &dyn TypeEnv,
) -> Option<HeldJsonObject> {
    misplaced_on(ty, stands, env, &mut Vec::new())
}

/// The first JSON object of no schema a record of `fields`, read in `env`, holds
/// at any depth.
pub fn fields_held_json_object(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
) -> Option<HeldJsonObject> {
    fields.iter().find_map(|(id, ty)| {
        misplaced_json_object(ty, JsonObjectStands::Nowhere, env).map(|held| held.under(id))
    })
}

/// The first JSON object of no schema the record `alias` holds, at any depth.
pub fn record_held_json_object(alias: &str, env: &dyn TypeEnv) -> Option<HeldJsonObject> {
    misplaced_in_record(alias, JsonObjectStands::Nowhere, env, &mut Vec::new())
}

fn misplaced_on<B: BoundSlot>(
    ty: &TypeOf<B>,
    stands: JsonObjectStands,
    env: &dyn TypeEnv,
    on_path: &mut Vec<String>,
) -> Option<HeldJsonObject> {
    match ty {
        TypeOf::JsonObject(object) => (stands != JsonObjectStands::Held).then(|| HeldJsonObject {
            field: None,
            ty: (**object).clone(),
        }),
        TypeOf::Optional { elem } => misplaced_on(elem, stands, env, on_path),
        TypeOf::List { elem, .. } => misplaced_on(elem, stands.element(), env, on_path),
        TypeOf::Map { key, value, .. } => {
            misplaced_on(key, JsonObjectStands::Nowhere, env, on_path)
                .or_else(|| misplaced_on(value, stands.element(), env, on_path))
        }
        TypeOf::Set { key, .. } => misplaced_on(key, JsonObjectStands::Nowhere, env, on_path),
        TypeOf::Record { alias } => misplaced_in_record(alias, stands, env, on_path),
        TypeOf::Union { alias } => {
            let union = env.union_type(alias)?;
            union
                .cases
                .iter()
                .filter_map(|case| case.record.as_deref())
                .find_map(|record| misplaced_in_record(record, stands, &union.scope, on_path))
        }
        TypeOf::Scalar(_)
        | TypeOf::Text { .. }
        | TypeOf::Regexp { .. }
        | TypeOf::Bytes { .. }
        | TypeOf::Decimal(_)
        | TypeOf::Param { .. }
        | TypeOf::Inductive { .. } => None,
    }
}

fn misplaced_in_record(
    alias: &str,
    stands: JsonObjectStands,
    env: &dyn TypeEnv,
    on_path: &mut Vec<String>,
) -> Option<HeldJsonObject> {
    let record = env.record_key(alias);
    if on_path.contains(&record) {
        return None;
    }
    let fields = env.record_fields(alias)?;
    let scope = env.record_scope(alias).unwrap_or(env);
    on_path.push(record);
    let found = fields.iter().find_map(|(id, ty)| {
        misplaced_on(ty, stands.field(), scope, on_path).map(|held| held.under(id))
    });
    on_path.pop();
    found
}

fn collect(
    ty: &ValueType,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
    way: &mut Vec<JsonStep>,
    found: &mut Vec<JsonObjectPlace>,
) -> Result<(), SizeError> {
    match ty {
        ValueType::JsonObject(object) => found.push(JsonObjectPlace {
            way: way.clone(),
            ty: (**object).clone(),
        }),
        ValueType::Optional { elem } => collect(elem, env, records, way, found)?,
        ValueType::List { elem, .. } => {
            way.push(JsonStep::Each);
            collect(elem, env, records, way, found)?;
            way.pop();
        }
        ValueType::Record { alias } => {
            let (fields, inner) = enter_record(alias, env, records)?;
            collect_fields(&fields, inner, records, way, found)?;
            records.pop();
        }
        ValueType::Union { alias } => {
            let union = enter_union(alias, env, records)?;
            for case in &union.cases {
                let (fields, inner) = enter_case(union, case, records)?;
                way.push(JsonStep::Case {
                    tag: union.tag.clone(),
                    variant: case.variant.name.clone(),
                });
                collect_fields(&fields, inner, records, way, found)?;
                way.pop();
                leave_case(case, records);
            }
            records.pop();
        }
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => {}
    }
    Ok(())
}

fn collect_fields(
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
    way: &mut Vec<JsonStep>,
    found: &mut Vec<JsonObjectPlace>,
) -> Result<(), SizeError> {
    for (name, field) in fields {
        way.push(JsonStep::Member(name.clone()));
        collect(field, env, records, way, found)?;
        way.pop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::forge::value_type::{
        container_depth, fits, gbnf_of, json_binding, json_schema_of, longest_pointer,
        own_container_depth, saved_depth, GbnfRules, GrammarError, JsonBindingError, MisfitReason,
        SchemaDefs, ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant, TypeIdentity,
        TypeScope, WrittenType,
    };

    /// Records by alias, each field's type read in the same table.
    struct Records(BTreeMap<String, Vec<(String, ValueType)>>);

    impl TypeEnv for Records {
        fn record_fields(&self, alias: &str) -> Option<Vec<(String, ValueType)>> {
            self.0.get(alias).cloned()
        }
        fn enum_type(&self, _alias: &str) -> Option<&ScopedEnum> {
            None
        }
        fn union_type(&self, _alias: &str) -> Option<&ScopedUnion> {
            None
        }
    }

    /// No two aliases of one document: what a type of no alias is held by.
    struct ByAlias;

    impl TypeIdentity for ByAlias {
        fn same_record(&self, from: &str, to: &str) -> bool {
            from == to
        }
        fn same_enum(&self, from: &str, to: &str) -> bool {
            from == to
        }
        fn same_union(&self, from: &str, to: &str) -> bool {
            from == to
        }
        fn same_member(&self, from: &str, to: &str) -> bool {
            from == to
        }
    }

    /// A page of entries whose fact is one of three records: two hold an object
    /// under one name, at two depths, and the third a list of lists there.
    fn facts() -> TypeScope {
        let record = |name: &str, field: &str, text: &str| ScopedRecord {
            identity: name.to_string(),
            name: name.to_string(),
            fields: vec![(field.to_string(), ty(text))],
            ..ScopedRecord::default()
        };
        let mut cases = TypeScope::default();
        for (name, text) in [
            ("Narrow", "json_object[64, depth 2, members 8]"),
            ("Wide", "optional<json_object[64, depth 4, members 8]>"),
            ("Lists", "list<list<uint8>[2]>[2]"),
        ] {
            cases
                .records
                .insert(name.to_string(), record(name, "extra", text));
        }
        let mut entry = record("Entry", "fact", "union:Fact");
        let fact = ScopedUnion {
            identity: "fact".to_string(),
            name: "fact".to_string(),
            tag: "kind".to_string(),
            tag_enum: "Kind".to_string(),
            cases: ["Narrow", "Wide", "Lists"]
                .iter()
                .zip(0..)
                .map(|(name, value)| ScopedCase {
                    variant: ScopedVariant {
                        name: name.to_lowercase(),
                        value,
                    },
                    record: Some(name.to_string()),
                })
                .collect(),
            scope: cases,
        };
        entry.scope.unions.insert("Fact".to_string(), fact.clone());
        let mut page = record("Page", "entries", "list<record:Entry>[3]");
        page.scope
            .records
            .insert("Entry".to_string(), entry.clone());
        let mut scope = TypeScope::default();
        scope.unions.insert("Fact".to_string(), fact);
        scope.records.insert("Entry".to_string(), entry);
        scope.records.insert("Page".to_string(), page);
        scope
    }

    fn ty(text: &str) -> ValueType {
        WrittenType::read(text)
            .and_then(WrittenType::bounded)
            .unwrap_or_else(|refused| panic!("{text}: {refused:?}"))
    }

    /// The record of an item: an id, an object of no schema that may be absent
    /// and one that is not; and of a page of them.
    fn records() -> Records {
        Records(BTreeMap::from([
            (
                "Item".to_string(),
                vec![
                    ("id".to_string(), ty("uint32")),
                    (
                        "extra".to_string(),
                        ty("optional<json_object[64, depth 4, members 8]>"),
                    ),
                    ("tags".to_string(), ty("list<string[8]>[4]")),
                ],
            ),
            (
                "Page".to_string(),
                vec![
                    ("items".to_string(), ty("list<record:Item>[3]")),
                    (
                        "note".to_string(),
                        ty("json_object[32, depth 2, members 2]"),
                    ),
                ],
            ),
        ]))
    }

    /// The type is read with its three bounds, each a number or one a build
    /// moves by its name, and printed, exported and written back as read.
    #[test]
    fn the_type_is_read_and_printed_with_its_three_bounds() {
        let named = "json_object[extra_text=16384, depth extra_depth=4, members extra_members=64]";
        for (text, printed) in [
            (
                "json_object[16384, depth 4, members 64]",
                "json_object[16384, depth 4, members 64]",
            ),
            (named, named),
            (
                " json_object [ 2 ,depth  1,  members\t1 ] ",
                "json_object[2, depth 1, members 1]",
            ),
        ] {
            let written = WrittenType::read(text).expect(text);
            assert_eq!(written.to_string(), printed);
            assert_eq!(written.constructor(), "json_object");
            assert_eq!(WrittenType::read(printed).as_ref(), Ok(&written));
            let held = written.clone().bounded().expect(text);
            assert_eq!(held.written(), written);
        }
        let ValueType::JsonObject(object) = ty(named) else {
            panic!("a JSON object of no schema");
        };
        assert_eq!(object.bytes, Bound::named("extra_text", 16384));
        assert_eq!(object.depth, Bound::named("extra_depth", 4));
        assert_eq!(object.members, Bound::named("extra_members", 64));
        assert_eq!(
            serde_json::to_value(ty("optional<json_object[16, depth 4, members 2]>"))
                .expect("a type is a JSON value"),
            serde_json::json!({"optional": {"json_object": 16, "depth": 4, "members": 2}})
        );
    }

    /// A bracket that lacks a bound, or states one in another form or order,
    /// is refused as one that does not state its three; a bound of zero is no
    /// bound; and a bound of bytes below `{}` leaves the type no value.
    #[test]
    fn a_type_that_lacks_a_bound_or_a_value_is_refused_by_name() {
        for text in [
            "json_object",
            "json_object[16384]",
            "json_object[16384, depth 4]",
            "json_object[16384, members 64]",
            "json_object[16384, 4, 64]",
            "json_object[16384, members 64, depth 4]",
            "json_object[16384, depth=4, members=64]",
            "json_object[16384, depth 4, members 64, nodes 3]",
        ] {
            let refused = WrittenType::read(text).expect_err(text);
            assert!(
                matches!(&refused, TypeRefusal::JsonObjectBounds { place } if place == text),
                "{text}: {refused:?}"
            );
            assert!(refused.rule().contains("does not state its three bounds"));
        }
        for text in [
            "json_object[0, depth 4, members 64]",
            "json_object[16384, depth 0, members 64]",
            "json_object[16384, depth 4, members 0]",
            "json_object[16384, depth four, members 64]",
            "json_object[-1, depth 4, members 64]",
            "json_object[16384, depth 4, members 4294967296]",
            "json_object[$N, depth 4, members 64]",
        ] {
            assert!(
                matches!(WrittenType::read(text), Err(TypeRefusal::BadBound { .. })),
                "{text}"
            );
        }
        assert_eq!(
            WrittenType::read("json_object[1, depth 4, members 64]"),
            Err(TypeRefusal::JsonObjectTooSmall {
                place: "json_object[1, depth 4, members 64]".to_string(),
                bytes: 1,
            })
        );
        assert!(WrittenType::read("json_object[2, depth 1, members 1]").is_ok());
        assert!(matches!(
            WrittenType::read("json_object[8, depth 1, members 1"),
            Err(TypeRefusal::Malformed { .. })
        ));
    }

    /// Each bound moves by its name, and the type is judged again after it.
    #[test]
    fn a_build_moves_each_bound_by_its_name_and_judges_the_type_again() {
        let written =
            WrittenType::read("json_object[text=16384, depth depth=4, members members=64]")
                .expect("a type");
        let moved = |text: u32| {
            written
                .clone()
                .resolve_limits(&mut |name, written| match name {
                    "text" => text,
                    "depth" => 7,
                    "members" => 65,
                    _ => written,
                })
                .bounded()
        };
        assert_eq!(
            moved(100).expect("a type").to_string(),
            "json_object[text=100, depth depth=7, members members=65]"
        );
        assert!(matches!(
            moved(1),
            Err(TypeRefusal::JsonObjectTooSmall { bytes: 1, .. })
        ));
    }

    /// A value fits a place whose three bounds are each at least its own, and
    /// no text and no other type's place.
    #[test]
    fn a_value_fits_a_place_whose_every_bound_is_at_least_its_own() {
        let bounds = [2, 3];
        let mut types = Vec::new();
        for bytes in bounds {
            for depth in bounds {
                for members in bounds {
                    types.push((bytes, depth, members));
                }
            }
        }
        let spelled = |(bytes, depth, members): (u32, u32, u32)| {
            ty(&format!(
                "json_object[{bytes}, depth {depth}, members {members}]"
            ))
        };
        for from in &types {
            for to in &types {
                let held = from.0 <= to.0 && from.1 <= to.1 && from.2 <= to.2;
                let judged = fits(&spelled(*from), &spelled(*to), &ByAlias);
                assert_eq!(judged.is_ok(), held, "{from:?} into {to:?}");
                if let Err(misfit) = judged {
                    assert_eq!(misfit.why, MisfitReason::Bound);
                }
            }
        }
        let object = ty("json_object[8, depth 1, members 1]");
        for other in ["string[8]", "bytes[8]", "regexp[8]", "list<uint8>[8]"] {
            for (from, to) in [(&object, &ty(other)), (&ty(other), &object)] {
                assert_eq!(
                    fits(from, to, &ByAlias).map_err(|misfit| misfit.why),
                    Err(MisfitReason::Constructor),
                    "{from} into {to}"
                );
            }
        }
        let optional = ty("optional<json_object[8, depth 1, members 1]>");
        assert_eq!(fits(&object, &optional, &ByAlias), Ok(()));
        assert_eq!(
            fits(&optional, &object, &ByAlias).map_err(|misfit| misfit.why),
            Err(MisfitReason::MayBeAbsent)
        );
    }

    /// The levels of a value count where a delivery and a saved state are held
    /// to a reader's bound, and not in the depth of the type's own values,
    /// beside which a lift holds each such part to its own.
    #[test]
    fn the_levels_of_a_value_are_told_from_those_of_the_types_around_it() {
        let env = records();
        for (text, carried, own) in [
            ("json_object[64, depth 4, members 8]", 4, 0),
            ("optional<json_object[64, depth 4, members 8]>", 4, 0),
            ("record:Item", 5, 2),
            ("list<record:Item>[2]", 6, 3),
            ("record:Page", 7, 4),
        ] {
            assert_eq!(container_depth(&ty(text), &env), Ok(carried), "{text}");
            assert_eq!(saved_depth(&ty(text), &env), Ok(carried), "{text}");
            assert_eq!(own_container_depth(&ty(text), &env), Ok(own), "{text}");
        }
        let member = |name: &str| JsonStep::Member(name.to_string());
        let ValueType::JsonObject(extra) = ty("json_object[64, depth 4, members 8]") else {
            panic!("a JSON object of no schema");
        };
        let ValueType::JsonObject(note) = ty("json_object[32, depth 2, members 2]") else {
            panic!("a JSON object of no schema");
        };
        assert_eq!(
            json_object_places(&ty("record:Page"), &env),
            Ok(vec![
                JsonObjectPlace {
                    way: vec![member("items"), JsonStep::Each, member("extra")],
                    ty: *extra,
                },
                JsonObjectPlace {
                    way: vec![member("note")],
                    ty: *note,
                },
            ])
        );
        assert_eq!(json_object_places(&ty("list<uint8>[2]"), &env), Ok(vec![]));
        // No name below an object is one a type declares.
        assert_eq!(
            longest_pointer(&ty("list<json_object[64, depth 4, members 8]>[3]"), &env),
            Ok(("/2".to_string(), 2))
        );
    }

    /// A union opens one container, its case's fields beside its tag, so the
    /// levels of a value in a case count from the union's own; and each case's
    /// part is found by its case, since two may hold one name at two depths.
    #[test]
    fn a_value_in_a_case_is_held_where_its_case_holds_it() {
        let env = facts();
        for (text, carried, own) in [
            ("union:Fact", 5, 3),
            ("record:Entry", 6, 4),
            ("record:Page", 8, 6),
        ] {
            assert_eq!(container_depth(&ty(text), &env), Ok(carried), "{text}");
            assert_eq!(saved_depth(&ty(text), &env), Ok(carried), "{text}");
            assert_eq!(own_container_depth(&ty(text), &env), Ok(own), "{text}");
        }
        let member = |name: &str| JsonStep::Member(name.to_string());
        let way = |variant: &str| {
            vec![
                member("entries"),
                JsonStep::Each,
                member("fact"),
                JsonStep::Case {
                    tag: "kind".to_string(),
                    variant: variant.to_string(),
                },
                member("extra"),
            ]
        };
        let found: Vec<_> = json_object_places(&ty("record:Page"), &env)
            .expect("a page has a form")
            .into_iter()
            .map(|place| (place.way, place.ty.depth.max))
            .collect();
        assert_eq!(found, [(way("narrow"), 2), (way("wide"), 4)]);
    }

    /// A payload schema states any object with the three bounds beside it, which
    /// a reader enforces; a grammar that must be exact, and a print of a value,
    /// refuse the type by name.
    #[test]
    fn a_schema_states_the_bounds_and_an_exact_grammar_refuses_the_type() {
        let object = ty("json_object[64, depth 4, members 8]");
        let env = records();
        let schema = json_schema_of(&object, &env, &mut SchemaDefs::default()).expect("a schema");
        assert_eq!(
            schema.text(),
            r#"{"type":"object","x-sce-max-bytes":64,"x-sce-max-depth":4,"x-sce-max-members":8}"#
        );
        let place = object.to_string();
        let refused = gbnf_of(&object, &env, &mut GbnfRules::default())
            .expect_err("no grammar counts members");
        assert_eq!(
            refused,
            GrammarError::JsonObjectUncounted {
                place: place.clone()
            }
        );
        assert!(refused.to_string().contains(&place), "{refused}");
        let refused = json_binding(&object, &env).expect_err("no print holds one");
        assert_eq!(
            refused,
            JsonBindingError::JsonObject {
                place: place.clone()
            }
        );
        assert!(refused.to_string().contains(&place), "{refused}");
    }

    /// A field, a variable and an optional of either hold an object, and a list's
    /// element and a map's value hold a record that holds one; the object itself as
    /// either, a map's key and anything that stands nowhere are misplaced, the
    /// field of a record named by the way to it.
    #[test]
    fn an_object_is_misplaced_where_no_place_holds_one() {
        use JsonObjectStands::{Held, Nowhere};
        let env = records();
        let object = "json_object[16, depth 2, members 3]";
        let itself = Some(None);
        let at = |way: &str| Some(Some(way.to_string()));
        for (text, stands, misplaced) in [
            (object.to_string(), Held, None),
            (format!("optional<{object}>"), Held, None),
            ("record:Page".to_string(), Held, None),
            ("list<record:Page>[2]".to_string(), Held, None),
            ("optional<list<record:Item>[2]>".to_string(), Held, None),
            ("list<uint8>[2]".to_string(), Nowhere, None),
            ("record:Absent".to_string(), Nowhere, None),
            (format!("list<{object}>[2]"), Held, itself.clone()),
            (format!("list<optional<{object}>>[2]"), Held, itself.clone()),
            (format!("map<uint8, {object}>[2]"), Held, itself.clone()),
            ("map<uint8, record:Item>[2]".to_string(), Held, None),
            (
                "map<uint8, map<uint8, record:Item>[2]>[2]".to_string(),
                Held,
                None,
            ),
            ("map<record:Item, uint8>[2]".to_string(), Held, at("extra")),
            ("set<record:Item>[2]".to_string(), Held, at("extra")),
            (
                "map<uint8, record:Item>[2]".to_string(),
                Nowhere,
                at("extra"),
            ),
            (object.to_string(), Nowhere, itself),
            ("record:Page".to_string(), Nowhere, at("items.extra")),
        ] {
            let found = misplaced_json_object(&ty(&text), stands, &env);
            assert_eq!(
                found.map(|held| held.field),
                misplaced,
                "{text} where {stands:?}"
            );
        }
        let held = record_held_json_object("Item", &env).expect("an item holds one");
        assert_eq!(held.ty.to_string(), "json_object[64, depth 4, members 8]");
        // The record of a union's case stands where the union does.
        let env = facts();
        for (text, stands, misplaced) in [
            ("union:Fact", Held, None),
            ("optional<union:Fact>", Held, None),
            ("list<union:Fact>[2]", Held, None),
            ("record:Page", Held, None),
            ("map<uint8, union:Fact>[2]", Held, None),
            ("union:Fact", Nowhere, at("extra")),
            ("record:Page", Nowhere, at("entries.fact.extra")),
        ] {
            let found = misplaced_json_object(&ty(text), stands, &env);
            assert_eq!(
                found.map(|held| held.field),
                misplaced,
                "{text} where {stands:?}"
            );
        }
    }

    /// The type is no key, and no slot but a statechart's variable holds it.
    #[test]
    fn no_other_place_of_the_grammar_holds_the_type() {
        let object = "json_object[8, depth 1, members 1]";
        for text in [
            format!("set<{object}>[2]"),
            format!("map<{object}, uint8>[2]"),
        ] {
            assert!(
                matches!(WrittenType::read(&text), Err(TypeRefusal::NotAKey { .. })),
                "{text}"
            );
        }
        let refused: BTreeSet<Option<&str>> = [
            object.to_string(),
            format!("optional<{object}>"),
            format!("list<{object}>[2]"),
            format!("map<uint8, {object}>[2]"),
        ]
        .iter()
        .map(|text| {
            let written = WrittenType::read(text).expect(text);
            assert_eq!(
                written.json_object_inside().map(ToString::to_string),
                Some(object.to_string())
            );
            assert!(written.scalar().is_none(), "{text}");
            let refused = written.algorithm_view().expect_err(text);
            assert_eq!(refused.place, object, "{text}");
            refused.landing()
        })
        .collect();
        assert_eq!(refused, BTreeSet::from([Some(JSON_OBJECT_LANDING)]));
    }
}
