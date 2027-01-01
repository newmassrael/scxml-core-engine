// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The kinds of value the model of a `sce-static` document holds, and the
//! events whose data a run trace says (docs/adr/0156, D17).
//!
//! A run trace is judged against the model of its document, so a lane says the
//! data of exactly the events whose data that model gives a type: every
//! generator asks [`events_with_data`], and so do the judges
//! (`sce_gen_formal::formal`). What decides it is said here: which kinds of value there
//! are ([`Held`]), which type of a document is of one, and why another is of
//! none ([`held`], [`Unheld`]). How TLA+ writes a value of a kind is asked by
//! the judges alone and stands with them.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::model::{EnumModel, SceType};
use crate::forge::quantity::NumericBaseType;
use crate::forge::type_ctx::{StaticEnum, StaticEnumSpelling, StaticScope};
use crate::forge::types::{InferredType, OptionalElem};
use crate::forge::value_type::{
    Bound, BoundSlot, DecimalType, JsonObjectType, MapOrder, TypeOf, TypeScope, ValueType,
};
use crate::model::SCXMLModel;

/// The words TLA+ keeps, which no name of a module or a field may be.
pub const TLA_WORDS: [&str; 59] = [
    "ACTION",
    "ACTIONS",
    "ASSUME",
    "ASSUMPTION",
    "AXIOM",
    "BOOLEAN",
    "BY",
    "CASE",
    "CHOOSE",
    "CONSTANT",
    "CONSTANTS",
    "COROLLARY",
    "DEF",
    "DEFINE",
    "DEFS",
    "DOMAIN",
    "ELSE",
    "ENABLED",
    "EXCEPT",
    "EXTENDS",
    "FALSE",
    "HAVE",
    "HIDE",
    "IF",
    "IN",
    "INSTANCE",
    "LAMBDA",
    "LEMMA",
    "LET",
    "LOCAL",
    "MODULE",
    "NEW",
    "OBVIOUS",
    "OMITTED",
    "ONLY",
    "OTHER",
    "PICK",
    "PROOF",
    "PROPOSITION",
    "PROVE",
    "QED",
    "RECURSIVE",
    "STATE",
    "STATES",
    "STRING",
    "SUBSET",
    "SUFFICES",
    "TAKE",
    "TEMPORAL",
    "THEN",
    "THEOREM",
    "TRUE",
    "UNCHANGED",
    "UNION",
    "USE",
    "VARIABLE",
    "VARIABLES",
    "WITH",
    "WITNESS",
];

/// Whether `name` is a TLA+ identifier no word of TLA+ takes: letters, digits
/// and underscores, at least one letter, and not the prefix of a fairness.
pub fn is_tla_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && name.bytes().any(|b| b.is_ascii_alphabetic())
        && !name.starts_with("WF_")
        && !name.starts_with("SF_")
        && !TLA_WORDS.contains(&name)
}

/// The width of an integer type, as `docs/formal/Values.tla` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Width {
    pub signed: bool,
    pub bits: u8,
}

impl Width {
    /// The width of a scalar type, or none for a type that is no integer.
    pub fn of_scalar(ty: &SceType) -> Option<Self> {
        let (signed, bits) = match ty {
            SceType::Uint8 => (false, 8),
            SceType::Uint16 => (false, 16),
            SceType::Uint32 => (false, 32),
            SceType::Uint64 => (false, 64),
            SceType::Int8 => (true, 8),
            SceType::Int16 => (true, 16),
            SceType::Int32 => (true, 32),
            SceType::Int64 => (true, 64),
            _ => return None,
        };
        Some(Self { signed, bits })
    }

    /// The width an expression's node is typed at, or none for a node of no
    /// integer type.
    pub fn of_inferred(ty: InferredType) -> Option<Self> {
        match ty {
            InferredType::Int { signed, bits } => Some(Self { signed, bits }),
            _ => None,
        }
    }

    /// The width as `Values.tla` names it: `"uint8"` to `"int64"`.
    pub fn name(self) -> &'static str {
        match (self.signed, self.bits) {
            (true, 8) => "int8",
            (true, 16) => "int16",
            (true, 32) => "int32",
            (true, _) => "int64",
            (false, 8) => "uint8",
            (false, 16) => "uint16",
            (false, 32) => "uint32",
            (false, _) => "uint64",
        }
    }

    /// The type an expression reads a value of this width as.
    pub fn inferred(self) -> InferredType {
        InferredType::Int {
            signed: self.signed,
            bits: self.bits,
        }
    }

    /// The least and the most integer of the width.
    pub fn range(self) -> (i128, i128) {
        let bits = u32::from(self.bits);
        if self.signed {
            (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
        } else {
            (0, (1i128 << bits) - 1)
        }
    }
}

/// What a value of the model holds, by kind (docs/adr/0156, D17). How TLA+
/// writes a value of a kind is the judges' own (`sce_gen_formal::formal`).
#[derive(Debug, Clone)]
pub enum Held {
    /// An integer of the width, as the mathematical integer it is.
    Integer(Width),
    /// A decimal (docs/adr/0162, D13), as its coefficient at the scale of its
    /// type: the integer `value 10^scale`, of at most the type's precision in
    /// digits (Decimal.tla's `InDecimal`).
    Decimal(DecimalType),
    Boolean,
    /// A value of the enum the import `alias` names, as its variant's name:
    /// each variant by its name and the integer it is carried as, in the
    /// declared order. `identity` is the enum's document, which every alias
    /// a document imports it under names alike, as a record's is
    /// ([`Held::Record`]): two kinds of enum are one kind where they are of
    /// one document, whatever alias each is read by.
    Enum {
        alias: String,
        identity: String,
        variants: Vec<(String, i128)>,
    },
    /// A record of the event schema the import `alias` names, as a record of
    /// TLA+ of its fields: each field by its name with its kind, in the
    /// schema's order. `identity` is the schema's document, which every
    /// alias a document imports it under names alike
    /// ([`crate::forge::value_type::TypeEnv::record_key`]): two kinds of
    /// record are one kind where they are of one document, whatever alias
    /// each is read by, as every lane's judge holds a record to its schema
    /// (`crate::forge::types::RecordId`). A record the model makes of its own
    /// (a lift's) is named by what it is.
    Record {
        alias: String,
        identity: String,
        fields: Vec<(String, Held)>,
    },
    /// A value of the union the import `alias` names (docs/adr/0092), as the
    /// variant of its case, read only through `VariantTag`, `VariantGetUnsafe`
    /// and `VariantGetOrElse`: the key its tag is written under, the enum its
    /// tag is a value of (by the alias the union's document names it by, and
    /// by its document, `tag_identity`), and each case in the enum's declared
    /// order. `identity` is the union's document, which every alias names
    /// alike, as a record's is ([`Held::Record`]).
    Union {
        alias: String,
        identity: String,
        tag: String,
        tag_enum: String,
        tag_identity: String,
        cases: Vec<HeldCase>,
    },
    /// An optional value (docs/adr/0055): `Absent`, or `Present` of a value of
    /// the kind it holds.
    Optional(Box<Held>),
    /// A text of `string[bound]`, as its code points, at most `bound` UTF-8
    /// bytes (Values.tla's `IsText`).
    Text {
        bound: u32,
    },
    /// A byte string of `bytes[bound]`, as the sequence of its bytes, each
    /// from 0 to 255, at most `bound` of them (Values.tla's `IsBytes`).
    Bytes {
        bound: u32,
    },
    /// A list of `list<T>[least..bound]`, as the sequence of its elements, at
    /// least `least` of them (docs/adr/0086, section 15), 0 where its type
    /// states no lower count, and at most `bound` (Values.tla's `IsList`).
    List {
        elem: Box<Held>,
        least: u32,
        bound: u32,
    },
    /// A map of `map<K, V>[bound]` (docs/adr/0108, D1 and D2), as the
    /// sequence of its entries `<<k, v>>` in the order their keys were first
    /// put, no two keys equal, at most `bound` of them (Map.tla's `IsMap`).
    Map {
        key: Box<Held>,
        value: Box<Held>,
        bound: u32,
    },
    /// A set of `set<K>[bound]`, as the sequence of its keys in the order
    /// they were first put, no two equal, at most `bound` of them (Map.tla's
    /// `IsSet`).
    Set {
        key: Box<Held>,
        bound: u32,
    },
    /// A JSON object of no schema, `json_object[bytes, depth D, members K]`
    /// (docs/adr/0163, "Amendment (2026-12-27)", V5), as the function from the
    /// name of each member of its first level to the canonical text of that
    /// member (Values.tla's `JsonObjectOf`): what `member()` reads and an
    /// equality compares, and nothing of a deeper level but its text.
    JsonObject {
        bytes: u32,
        depth: u32,
        members: u32,
    },
}

/// The part of a [`Held`] its equality, its order and its hash read: an
/// enum, a record and a union by the document that declares it and what it
/// holds, never by the alias a document imports it under ([`Held::Record`]),
/// as every lane's judge holds them
/// ([`crate::forge::value_type::same_declaration`]); every other kind by all
/// it holds.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
enum HeldKey<'a> {
    Integer(Width),
    Decimal {
        precision: u8,
        scale: u8,
    },
    Boolean,
    Enum {
        identity: &'a str,
        variants: &'a [(String, i128)],
    },
    Record {
        identity: &'a str,
        fields: &'a [(String, Held)],
    },
    Union {
        identity: &'a str,
        tag: &'a str,
        tag_identity: &'a str,
        cases: &'a [HeldCase],
    },
    Optional(&'a Held),
    Text {
        bound: u32,
    },
    Bytes {
        bound: u32,
    },
    List {
        elem: &'a Held,
        least: u32,
        bound: u32,
    },
    Map {
        key: &'a Held,
        value: &'a Held,
        bound: u32,
    },
    Set {
        key: &'a Held,
        bound: u32,
    },
    JsonObject {
        bytes: u32,
        depth: u32,
        members: u32,
    },
}

impl Held {
    /// What two kinds are compared by ([`HeldKey`]).
    fn key(&self) -> HeldKey<'_> {
        match self {
            Held::Integer(width) => HeldKey::Integer(*width),
            Held::Decimal(ty) => HeldKey::Decimal {
                precision: ty.precision(),
                scale: ty.scale(),
            },
            Held::Boolean => HeldKey::Boolean,
            Held::Enum {
                identity, variants, ..
            } => HeldKey::Enum { identity, variants },
            Held::Record {
                identity, fields, ..
            } => HeldKey::Record { identity, fields },
            Held::Union {
                identity,
                tag,
                tag_identity,
                cases,
                ..
            } => HeldKey::Union {
                identity,
                tag,
                tag_identity,
                cases,
            },
            Held::Optional(held) => HeldKey::Optional(held),
            Held::Text { bound } => HeldKey::Text { bound: *bound },
            Held::Bytes { bound } => HeldKey::Bytes { bound: *bound },
            Held::List { elem, least, bound } => HeldKey::List {
                elem,
                least: *least,
                bound: *bound,
            },
            Held::Map { key, value, bound } => HeldKey::Map {
                key,
                value,
                bound: *bound,
            },
            Held::Set { key, bound } => HeldKey::Set { key, bound: *bound },
            Held::JsonObject {
                bytes,
                depth,
                members,
            } => HeldKey::JsonObject {
                bytes: *bytes,
                depth: *depth,
                members: *members,
            },
        }
    }
}

/// Two kinds are one where they hold the same values ([`HeldKey`]): an enum,
/// a record and a union of one document are one kind whatever alias each is
/// read by.
impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Held {}

/// Kinds are ordered by what their equality reads ([`HeldKey`]), so two
/// kinds that are one are never ordered apart.
impl PartialOrd for Held {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Held {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.key().cmp(&other.key())
    }
}

/// A kind hashes what its equality reads ([`HeldKey`]).
impl std::hash::Hash for Held {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}

/// A case of a [`Held::Union`]: the variant of the tag's enum it is for, by
/// its name and the integer it is carried as, and the fields of the record it
/// holds, none for a case that holds its tag alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeldCase {
    pub variant: String,
    pub value: i128,
    pub fields: Option<Vec<(String, Held)>>,
}

impl HeldCase {
    /// The kind of the field `name` of the case's record, where it declares
    /// it.
    pub fn field(&self, name: &str) -> Option<&Held> {
        self.fields
            .iter()
            .flatten()
            .find(|(field, _)| field == name)
            .map(|(_, held)| held)
    }
}

impl Held {
    /// A value of the enum `model` the import `alias` names, of the document
    /// `identity` ([`Held::Enum`]): each variant by its name and the integer
    /// it is carried as, in the declared order.
    pub fn of_enum(alias: &str, identity: String, model: &EnumModel) -> Self {
        Held::Enum {
            alias: alias.to_string(),
            identity,
            variants: model
                .variants
                .iter()
                .map(|variant| (variant.name.clone(), variant.value))
                .collect(),
        }
    }

    /// Whether a value of this kind is a list, a map or a set itself.
    pub fn is_collection(&self) -> bool {
        matches!(
            self,
            Held::List { .. } | Held::Map { .. } | Held::Set { .. }
        )
    }

    /// Whether a value of this kind is a list, a map or a set that may hold
    /// nothing, which one written no value starts as (docs/adr/0108, D1).
    pub fn starts_empty(&self) -> bool {
        match self {
            Held::List { least, .. } => *least == 0,
            Held::Map { .. } | Held::Set { .. } => true,
            Held::Integer(_)
            | Held::Decimal(_)
            | Held::Boolean
            | Held::Enum { .. }
            | Held::Record { .. }
            | Held::Union { .. }
            | Held::Optional(_)
            | Held::Text { .. }
            | Held::Bytes { .. }
            | Held::JsonObject { .. } => false,
        }
    }

    /// Whether every value of this kind is, as the model holds it, one of the
    /// kind `place`: the kind itself, or a list, an optional value, a text or
    /// a byte string whose counts `place` admits (docs/adr/0086, section 5.1,
    /// as [`crate::forge::value_type::fits`] decides it of two types). A value
    /// that fits only as another value of the model, a `T` where `place` holds
    /// an optional one, is none.
    pub fn stands_as(&self, place: &Held) -> bool {
        match (self, place) {
            (
                Held::List { elem, least, bound },
                Held::List {
                    elem: of,
                    least: needed,
                    bound: most,
                },
            ) => elem.stands_as(of) && needed <= least && bound <= most,
            (Held::Optional(inner), Held::Optional(of)) => inner.stands_as(of),
            (Held::Text { bound }, Held::Text { bound: most })
            | (Held::Bytes { bound }, Held::Bytes { bound: most }) => bound <= most,
            _ => self == place,
        }
    }

    /// The list, the map or the set a value of this kind is or holds, at any
    /// depth, in the words a refusal names it by; none for a kind that holds
    /// none.
    pub fn collection(&self) -> Option<&'static str> {
        match self {
            Held::List { .. } => Some("a list"),
            Held::Map { .. } => Some("a map"),
            Held::Set { .. } => Some("a set"),
            Held::Integer(_)
            | Held::Decimal(_)
            | Held::Boolean
            | Held::Enum { .. }
            | Held::Text { .. }
            | Held::Bytes { .. }
            | Held::JsonObject { .. } => None,
            Held::Record { fields, .. } => fields.iter().find_map(|(_, held)| held.collection()),
            Held::Union { cases, .. } => cases
                .iter()
                .flat_map(|case| case.fields.iter().flatten())
                .find_map(|(_, held)| held.collection()),
            Held::Optional(inner) => inner.collection(),
        }
    }

    /// The kind in words, as a refusal names it.
    pub fn word(&self) -> String {
        match self {
            Held::Integer(width) => width.name().to_string(),
            Held::Decimal(ty) => ty.to_string(),
            Held::Boolean => "bool".to_string(),
            Held::Enum { alias, .. } => format!("value of the enum `{alias}`"),
            Held::Record { alias, .. } => format!("record `{alias}`"),
            Held::Union { alias, .. } => format!("value of the union `{alias}`"),
            Held::Optional(inner) => format!("optional {}", inner.word()),
            Held::Text { bound } => format!("string[{bound}]"),
            Held::Bytes { bound } => format!("bytes[{bound}]"),
            Held::List {
                elem,
                least: 0,
                bound,
            } => format!("list<{}>[{bound}]", elem.word()),
            Held::List { elem, least, bound } => {
                format!("list<{}>[{least}..{bound}]", elem.word())
            }
            Held::Map { key, value, bound } => {
                format!("map<{}, {}>[{bound}]", key.word(), value.word())
            }
            Held::Set { key, bound } => format!("set<{}>[{bound}]", key.word()),
            Held::JsonObject {
                bytes,
                depth,
                members,
            } => format!("json_object[{bytes}, depth {depth}, members {members}]"),
        }
    }

    /// The type a value stored in a place of this kind is judged against, or
    /// none for an enum, a record and a union, which the expression language
    /// types through their imports, for an optional value of one of them, and
    /// for a list, a map and a set, which no expression computes.
    pub fn inferred(&self) -> Option<InferredType> {
        match self {
            Held::Integer(width) => Some(width.inferred()),
            Held::Decimal(ty) => Some(InferredType::Decimal(*ty)),
            Held::Boolean => Some(InferredType::Bool),
            Held::Text { .. } => Some(InferredType::Str),
            Held::Bytes { .. } => Some(InferredType::Bytes),
            Held::JsonObject { .. } => Some(InferredType::JsonObject),
            Held::Optional(inner) => match **inner {
                Held::Integer(width) => Some(InferredType::Optional(OptionalElem::Number(
                    NumericBaseType::Int {
                        signed: width.signed,
                        bits: width.bits,
                    },
                ))),
                Held::Decimal(ty) => Some(InferredType::Optional(OptionalElem::Number(
                    NumericBaseType::Decimal(ty),
                ))),
                Held::Boolean => Some(InferredType::Optional(OptionalElem::Bool)),
                Held::Text { .. } => Some(InferredType::Optional(OptionalElem::Str)),
                Held::JsonObject { .. } => Some(InferredType::Optional(OptionalElem::JsonObject)),
                _ => None,
            },
            Held::Enum { .. }
            | Held::Record { .. }
            | Held::Union { .. }
            | Held::List { .. }
            | Held::Map { .. }
            | Held::Set { .. } => None,
        }
    }

    /// The kind of the parameter a host declares for an argument whose value
    /// is inferred at `ty` (docs/adr/0156, D17): the scalar every lane
    /// declares it at and hands it as
    /// ([`crate::forge::native_action::static_argument_type`]), an integer
    /// literal's an `int64`. A text parameter states no bound, so it holds
    /// a text of any length a lane can hand. None for a real and a byte
    /// string, of which the model holds no value.
    pub fn of_argument(ty: InferredType) -> Option<Self> {
        match ty.to_sce_type()? {
            SceType::Bool => Some(Held::Boolean),
            SceType::String => Some(Held::Text { bound: u32::MAX }),
            scalar => Width::of_scalar(&scalar).map(Held::Integer),
        }
    }

    /// The tag of a union of this kind, as a value of its enum; none for any
    /// other kind.
    pub fn tag(&self) -> Option<Held> {
        match self {
            Held::Union {
                tag_enum,
                tag_identity,
                cases,
                ..
            } => Some(Held::Enum {
                alias: tag_enum.clone(),
                identity: tag_identity.clone(),
                variants: cases
                    .iter()
                    .map(|case| (case.variant.clone(), case.value))
                    .collect(),
            }),
            _ => None,
        }
    }

    /// The kind of the field `field` of the case `variant` of a union of this
    /// kind, where that case declares it.
    pub fn case_field(&self, variant: &str, field: &str) -> Option<&Held> {
        match self {
            Held::Union { cases, .. } => cases
                .iter()
                .find(|case| case.variant == variant)
                .and_then(|case| case.field(field)),
            _ => None,
        }
    }
}

/// Why a type has no form the model holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unheld {
    /// A `float32` or a `float64` (`Construct::Real`).
    Real,
    /// A value of a recursive type (`Construct::Inductive`).
    Inductive,
    /// A kind whose form no translation writes: what the reason says.
    Kind(&'static str),
}

/// The document a record `scope` names `alias` is of, which every alias of
/// that document names alike ([`Held::Record`]'s identity); `alias` where
/// `scope` reads no document of it (a table of one set of aliases).
pub fn record_identity(scope: &TypeScope, alias: &str) -> String {
    declared(
        scope
            .records
            .get(alias)
            .map(|record| record.identity.as_str()),
        alias,
    )
}

/// The document an enum `scope` names `alias` is of ([`Held::Enum`]'s
/// identity), read as [`record_identity`] reads a record's.
pub fn enum_identity(scope: &TypeScope, alias: &str) -> String {
    declared(
        scope
            .enums
            .get(alias)
            .map(|declared| declared.identity.as_str()),
        alias,
    )
}

/// The document a union `scope` names `alias` is of ([`Held::Union`]'s
/// identity), read as [`record_identity`] reads a record's.
fn union_identity(scope: &TypeScope, alias: &str) -> String {
    declared(
        scope.unions.get(alias).map(|union| union.identity.as_str()),
        alias,
    )
}

/// The identity of a declared type, or `alias` where it was read from no
/// file: one rule for an enum, a record and a union, the rule every lane's
/// judge holds them to ([`crate::forge::value_type::same_declaration`]).
fn declared(identity: Option<&str>, alias: &str) -> String {
    identity
        .filter(|identity| !identity.is_empty())
        .unwrap_or(alias)
        .to_string()
}

/// What a value of the type `ty` holds, the enums, records and unions it
/// names read in `scope` (the imports of the document that writes the type,
/// by alias, each record and union with its own document's scope), or why it
/// has no form here. A record and a union are held where every field of
/// theirs is, and one that holds a kind with no form is refused by that kind.
pub fn held<B: BoundSlot>(ty: &TypeOf<B>, scope: &TypeScope) -> Result<Held, Unheld> {
    match ty {
        TypeOf::Scalar(scalar) => held_scalar(scalar, scope),
        // docs/adr/0162, D13: its coefficient.
        TypeOf::Decimal(ty) => Ok(Held::Decimal(*ty)),
        TypeOf::Inductive { .. } => Err(Unheld::Inductive),
        // docs/adr/0163, "Amendment (2026-12-27)", V5.
        TypeOf::JsonObject(ty) => held_json_object(ty),
        TypeOf::Text { max } | TypeOf::Regexp { max } => held_text(max.stated()),
        TypeOf::Bytes { max } => held_bytes(max.stated()),
        // docs/adr/0055: absent, or present with a value of the element,
        // which is never itself optional.
        TypeOf::Optional { elem } => held(elem, scope).map(|elem| Held::Optional(Box::new(elem))),
        TypeOf::Record { alias } => Ok(Held::Record {
            alias: alias.clone(),
            identity: record_identity(scope, alias),
            fields: record_fields(alias, scope)?,
        }),
        TypeOf::Union { alias } => held_union(alias, scope),
        // docs/adr/0108, D1 and D2: a list is the sequence of its elements,
        // a map the sequence of its entries in the order their keys were
        // first put, and a set the sequence of its keys in that order.
        TypeOf::List { elem, max } => {
            let bound = counted(max.stated(), &LIST_COUNT)?;
            Ok(Held::List {
                elem: Box::new(held(elem, scope)?),
                least: bound.min,
                bound: bound.max,
            })
        }
        TypeOf::Map {
            key,
            value,
            max,
            order,
            lookup: _,
        } => {
            walked_as_put(order, MAP_OF_AN_ORDER)?;
            Ok(Held::Map {
                key: Box::new(held(key, scope)?),
                value: Box::new(held(value, scope)?),
                bound: counted(max.stated(), &MAP_COUNT)?.max,
            })
        }
        // How a key is found is nothing the model holds: a sorted lookup
        // (docs/adr/0263) changes no value a document sees.
        TypeOf::Set {
            key,
            max,
            order,
            lookup: _,
        } => {
            walked_as_put(order, SET_OF_AN_ORDER)?;
            Ok(Held::Set {
                key: Box::new(held(key, scope)?),
                bound: counted(max.stated(), &SET_COUNT)?.max,
            })
        }
        TypeOf::Param { .. } => Err(Unheld::Kind(
            "a type parameter, which a generic document's instance fixes",
        )),
    }
}

/// A text of the bound `max` states (docs/adr/0156, D17): its code points,
/// at most `max` UTF-8 bytes. A text of no stated bound, or of a generic
/// document's bound parameter, has no bound the model holds it within.
fn held_text(max: Option<&Bound>) -> Result<Held, Unheld> {
    match max {
        Some(bound) if bound.expr.is_none() => Ok(Held::Text { bound: bound.max }),
        Some(_) => Err(Unheld::Kind(
            "a text of a bound parameter, which a generic document's instance fixes",
        )),
        None => Err(Unheld::Kind(UNBOUNDED_TEXT)),
    }
}

const UNBOUNDED_TEXT: &str = "a text of no stated bound, which no place of the model holds";

/// A JSON object of no schema within its three bounds. One of a generic
/// document's bound parameter has no bounds the model holds it within.
fn held_json_object(ty: &JsonObjectType) -> Result<Held, Unheld> {
    if [&ty.bytes, &ty.depth, &ty.members]
        .into_iter()
        .any(|bound| bound.expr.is_some())
    {
        return Err(Unheld::Kind(
            "a JSON object of a bound parameter, which a generic document's instance fixes",
        ));
    }
    let (bytes, depth, members) = ty.numbers();
    Ok(Held::JsonObject {
        bytes,
        depth,
        members,
    })
}

/// A byte string of the bound `max` states (docs/adr/0156, D17): its bytes,
/// at most `max` of them. One of no stated bound, or of a generic document's
/// bound parameter, has no bound the model holds it within, as a text has
/// none.
fn held_bytes(max: Option<&Bound>) -> Result<Held, Unheld> {
    match max {
        Some(bound) if bound.expr.is_none() => Ok(Held::Bytes { bound: bound.max }),
        Some(_) => Err(Unheld::Kind(
            "a byte string of a bound parameter, which a generic document's instance fixes",
        )),
        None => Err(Unheld::Kind(UNBOUNDED_BYTES)),
    }
}

const UNBOUNDED_BYTES: &str = "a byte string of no stated bound, which no place of the model holds";

/// Why a list, a map or a set has no number the model holds it within: one
/// of no stated bound, and one of a generic document's bound parameter.
struct Uncounted {
    unstated: &'static str,
    parameter: &'static str,
}

const LIST_COUNT: Uncounted = Uncounted {
    unstated: "a list of no stated bound, which no place of the model holds",
    parameter: "a list of a bound parameter, which a generic document's instance fixes",
};

const MAP_COUNT: Uncounted = Uncounted {
    unstated: "a map of no stated bound, which no place of the model holds",
    parameter: "a map of a bound parameter, which a generic document's instance fixes",
};

const SET_COUNT: Uncounted = Uncounted {
    unstated: "a set of no stated bound, which no place of the model holds",
    parameter: "a set of a bound parameter, which a generic document's instance fixes",
};

/// A map whose type names a comparison is walked in that comparison's order
/// (docs/adr/0207, D1), and the model holds a map as the sequence of its
/// entries in the order their keys were first put (`docs/formal/Map.tla`).
const MAP_OF_AN_ORDER: &str = "a map walked in the order of a comparison (docs/adr/0207, D1), \
     whose form no translation writes yet";

/// As [`MAP_OF_AN_ORDER`], of a set.
const SET_OF_AN_ORDER: &str = "a set walked in the order of a comparison (docs/adr/0207, D1), \
     whose form no translation writes yet";

/// Whether a map or a set of `order` is walked in the order its keys were
/// first put, the one order the model holds one in; one of the order of a
/// comparison is refused by `why`.
fn walked_as_put(order: &MapOrder, why: &'static str) -> Result<(), Unheld> {
    match order {
        MapOrder::Put => Ok(()),
        MapOrder::By(_) => Err(Unheld::Kind(why)),
    }
}

/// The bound `max` states for a list, a map or a set (docs/adr/0156, D17):
/// the most elements, entries or keys it holds, the number a build's limit
/// gives its name where it carries one (`crate::limits`). One of no stated
/// bound, or of a generic document's bound parameter, is refused by `why`.
fn counted<'b>(max: Option<&'b Bound>, why: &Uncounted) -> Result<&'b Bound, Unheld> {
    match max {
        Some(bound) if bound.expr.is_none() => Ok(bound),
        Some(_) => Err(Unheld::Kind(why.parameter)),
        None => Err(Unheld::Kind(why.unstated)),
    }
}

/// The fields of the record `alias` names in `scope`, in the schema's order,
/// each with its kind read in the record's own scope.
fn record_fields(alias: &str, scope: &TypeScope) -> Result<Vec<(String, Held)>, Unheld> {
    let record = scope
        .records
        .get(alias)
        .ok_or(Unheld::Kind("a record no import of the document declares"))?;
    if record.fields.is_empty() {
        return Err(Unheld::Kind(
            "a record of no fields, which no record of TLA+ holds",
        ));
    }
    record
        .fields
        .iter()
        .map(|(name, ty)| {
            if !is_tla_identifier(name) {
                return Err(Unheld::Kind(
                    "a record with a field whose name no record of TLA+ holds",
                ));
            }
            held(ty, &record.scope).map(|held| (name.clone(), held))
        })
        .collect()
}

/// The union `alias` names in `scope` (docs/adr/0092): its tag's key, the
/// enum its tag is a value of, and each case in the enum's declared order with
/// the fields of its record, read in the union's own scope.
fn held_union(alias: &str, scope: &TypeScope) -> Result<Held, Unheld> {
    let union = scope
        .unions
        .get(alias)
        .ok_or(Unheld::Kind("a union no import of the document declares"))?;
    let cases = union
        .cases
        .iter()
        .map(|case| {
            let fields = case
                .record
                .as_deref()
                .map(|record| record_fields(record, &union.scope))
                .transpose()?;
            Ok(HeldCase {
                variant: case.variant.name.clone(),
                value: case.variant.value,
                fields,
            })
        })
        .collect::<Result<Vec<_>, Unheld>>()?;
    Ok(Held::Union {
        alias: alias.to_string(),
        identity: union_identity(scope, alias),
        tag: union.tag.clone(),
        tag_enum: union.tag_enum.clone(),
        tag_identity: enum_identity(&union.scope, &union.tag_enum),
        cases,
    })
}

fn held_scalar(scalar: &SceType, scope: &TypeScope) -> Result<Held, Unheld> {
    if let Some(width) = Width::of_scalar(scalar) {
        return Ok(Held::Integer(width));
    }
    match scalar {
        SceType::Bool => Ok(Held::Boolean),
        SceType::Float32 | SceType::Float64 => Err(Unheld::Real),
        SceType::String => Err(Unheld::Kind(UNBOUNDED_TEXT)),
        SceType::Bytes => Err(Unheld::Kind(UNBOUNDED_BYTES)),
        SceType::Enum(reference) => match scope.enums.get(&reference.alias) {
            Some(scoped) => Ok(Held::Enum {
                alias: reference.alias.clone(),
                identity: enum_identity(scope, &reference.alias),
                variants: scoped
                    .variants
                    .iter()
                    .map(|variant| (variant.name.clone(), variant.value))
                    .collect(),
            }),
            None => Err(Unheld::Kind(
                "a value of an enum no import of the document declares",
            )),
        },
        _ => Err(Unheld::Kind("a scalar of no kind the model holds")),
    }
}

/// The data of an event whose schema declares fields, as the model holds it:
/// the kind of each field in the schema's order, or why it holds none.
pub type EventPayload = Result<Vec<(String, Held)>, LeftOut>;

/// The data of an event the model holds none of. It holds the record of all
/// the fields a schema declares or no record, so one field of no form leaves
/// out the others with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// Each field in the schema's order, with why it has no form where it has
    /// none.
    fields: Vec<(String, Option<Unheld>)>,
    /// The first of them that has none, and why.
    cause: (String, Unheld),
}

impl LeftOut {
    /// The field that leaves the data out, the first of no form, and why it
    /// has none.
    pub fn cause(&self) -> (&str, Unheld) {
        (&self.cause.0, self.cause.1)
    }

    /// Whether the schema declares the field `name`, and why the field has no
    /// form where it has none of its own.
    pub fn field(&self, name: &str) -> Option<Option<Unheld>> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, why)| *why)
    }
}

/// Each event of `model` whose schema declares fields, by its name, with its
/// data as the model holds it.
pub fn event_payloads(model: &SCXMLModel) -> BTreeMap<String, EventPayload> {
    model
        .imported_event_schemas
        .iter()
        .filter(|(_, schema)| !schema.fields.is_empty())
        .map(|(event, schema)| {
            // The record the document imports the schema as holds each
            // field's type as the schema's own document writes it, with
            // the scope that document's aliases are read in. The schema
            // as the document holds it names a field's enum by the
            // document's own name for the enum
            // ([`crate::forge::event_schema_check::name_schema_enums`]),
            // a name that scope does not hold, so a field is read from
            // the record, type and scope together. An event a link's
            // table posts carries a standard record the document imports
            // under an alias of its own, typed by the posted event's name
            // (`crate::forge::link_dial`), so the record's lineage names
            // the record's own event and the record is found by its
            // document. A schema no record of the document is of is read
            // in the document's own scope.
            let record = model
                .imported_type_scope
                .records
                .values()
                .find(|record| record.lineage.event == *event)
                .or_else(|| {
                    model
                        .imported_records
                        .iter()
                        .find(|(_, imported)| imported.name == schema.name)
                        .and_then(|(alias, _)| model.imported_type_scope.records.get(alias))
                });
            let payload = match record {
                Some(record) => payload_of(
                    record.fields.iter().map(|(id, ty)| (id.as_str(), ty)),
                    &record.scope,
                ),
                None => payload_of(
                    schema
                        .fields
                        .iter()
                        .map(|field| (field.id.as_str(), &field.sce_type)),
                    &model.imported_type_scope,
                ),
            };
            (event.clone(), payload)
        })
        .collect()
}

/// The data of an event whose schema declares `fields`, each by its id with
/// its type, read in `scope`, the scope of the document that writes the types.
fn payload_of<'f>(
    fields: impl Iterator<Item = (&'f str, &'f ValueType)>,
    scope: &TypeScope,
) -> EventPayload {
    let read: Vec<(String, Result<Held, Unheld>)> = fields
        .map(|(id, ty)| (id.to_string(), held_field(id, ty, scope)))
        .collect();
    let cause = read
        .iter()
        .find_map(|(id, held)| held.as_ref().err().map(|why| (id.clone(), *why)));
    match cause {
        Some(cause) => Err(LeftOut {
            fields: read
                .into_iter()
                .map(|(id, held)| (id, held.err()))
                .collect(),
            cause,
        }),
        None => Ok(read
            .into_iter()
            .filter_map(|(id, held)| Some((id, held.ok()?)))
            .collect()),
    }
}

/// What the field `id` of an event's data holds, its type `ty` read in
/// `scope`, or why the model holds nothing of it: a kind it holds no value
/// of, or a name TLA+ has no identifier of.
fn held_field(id: &str, ty: &ValueType, scope: &TypeScope) -> Result<Held, Unheld> {
    let held = held(ty, scope)?;
    if is_tla_identifier(id) {
        Ok(held)
    } else {
        Err(Unheld::Kind(
            "a value under a name no record of TLA+ holds a field by",
        ))
    }
}

/// The events of `model` whose data its model holds (docs/adr/0156, D17):
/// each of a `sce-static` document whose schema declares fields of kinds the
/// model holds, and each it sends by its name with a `<content>` and no
/// schema of fields, the one value the send carries (docs/adr/0214, D2), by
/// its name. A run trace says the data of these events and of no other, so
/// every lane's generator asks this, and a lane says the data of exactly the
/// events whose data the model gives a type; a send of one value the model
/// refuses leaves no model to judge the run by.
pub fn events_with_data(model: &SCXMLModel) -> Vec<String> {
    let Some(scope) = StaticScope::of(model) else {
        return Vec::new();
    };
    let enums = StaticEnum::from_imports(&model.imported_enums, |alias, _| {
        StaticEnumSpelling::unlowered(alias)
    });
    let payloads = event_payloads(model);
    // A `<content>` is read as the model's send reads it: in the scope of
    // the transition's event, a record a place holds or else one value.
    let mut one_values: BTreeSet<String> = BTreeSet::new();
    for block in model.content_blocks() {
        let trigger = match block.site {
            crate::model::ContentSite::Transition(index) => model
                .states
                .get(block.state)
                .and_then(|state| state.transitions.get(index))
                .map(|transition| transition.event.as_str())
                .filter(|event| !event.is_empty()),
            _ => None,
        };
        let paths = scope.event_data(trigger);
        let ctx = scope.ctx(&paths, &enums);
        for action in block.actions() {
            action.walk(&mut |send| {
                let content = send.contentexpr.trim();
                let one_value = if content.is_empty() {
                    !send.content.trim().is_empty()
                } else {
                    crate::forge::static_datamodel::content_record_of(
                        &ctx,
                        &scope.type_scope,
                        &[],
                        &BTreeMap::new(),
                        content,
                    )
                    .is_none()
                };
                if send.action_type == "send"
                    && one_value
                    && !send.event.is_empty()
                    && send.eventexpr.trim().is_empty()
                    && !payloads.contains_key(&send.event)
                {
                    one_values.insert(send.event.clone());
                }
            });
        }
    }
    // docs/adr/0111, D7: a run trace says no data of an event whose schema
    // holds a byte string lent on, which has no form as text.
    let lent = crate::forge::lent::lent_fields(model);
    let mut events: BTreeSet<String> = payloads
        .into_iter()
        .filter_map(|(event, payload)| payload.ok().map(|_| event))
        .filter(|event| !lent.contains_key(event))
        .collect();
    events.extend(one_values);
    events.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::MapLookup;

    /// docs/adr/0156, D17: the model holds an event's data whole or not at
    /// all, so where a field has no form each field the schema declares is
    /// left out, one of no form with why it has none, and the first of them
    /// is the cause. Turns red if a field is left out unsaid, a name no record
    /// of TLA+ holds is held, or data of no such field is left out.
    #[test]
    fn an_event_s_data_is_held_whole_or_each_field_says_why_not() {
        let scope = TypeScope::default();
        let flag = ValueType::Scalar(SceType::Bool);
        let real = ValueType::Scalar(SceType::Float64);
        let text = ValueType::Scalar(SceType::String);
        assert_eq!(
            payload_of([("ready", &flag)].into_iter(), &scope),
            Ok(vec![("ready".to_string(), Held::Boolean)])
        );
        let fields = [
            ("ready", &flag),
            ("note", &text),
            ("level", &real),
            ("IF", &flag),
        ];
        let left_out = payload_of(fields.into_iter(), &scope).expect_err("a text of no bound");
        assert_eq!(left_out.cause(), ("note", Unheld::Kind(UNBOUNDED_TEXT)));
        assert_eq!(left_out.field("ready"), Some(None));
        assert_eq!(left_out.field("level"), Some(Some(Unheld::Real)));
        assert!(matches!(left_out.field("IF"), Some(Some(Unheld::Kind(_)))));
        assert_eq!(left_out.field("gone"), None);
    }

    /// docs/adr/0086, sections 5.1 and 15: a list is held between its two
    /// counts, and stands in the place of another exactly where each of its
    /// elements does and both its counts are within the place's. Turns red if
    /// the lower count is no part of the kind, a list that states one starts
    /// empty, or a list stands where the place asks more elements or admits
    /// fewer.
    #[test]
    fn a_list_stands_where_its_counts_are_within_the_place_s() {
        let list = |elem: u32, least: u32, bound: u32| Held::List {
            elem: Box::new(Held::Text { bound: elem }),
            least,
            bound,
        };
        let declared = TypeOf::List {
            elem: Box::new(TypeOf::Text { max: Bound::of(4) }),
            max: Bound {
                min: 2,
                ..Bound::of(3)
            },
        };
        assert_eq!(held(&declared, &TypeScope::default()), Ok(list(4, 2, 3)));
        assert_eq!(list(4, 2, 3).word(), "list<string[4]>[2..3]");
        assert_eq!(list(4, 0, 3).word(), "list<string[4]>[3]");
        assert!(list(4, 0, 3).starts_empty() && !list(4, 2, 3).starts_empty());
        for (place, stands) in [
            (list(4, 2, 3), true),
            (list(4, 0, 3), true),
            (list(8, 1, 5), true),
            (list(4, 3, 3), false),
            (list(4, 2, 2), false),
            (list(3, 2, 3), false),
        ] {
            assert_eq!(list(4, 2, 3).stands_as(&place), stands, "{place:?}");
            let optional = |held: Held| Held::Optional(Box::new(held));
            assert_eq!(
                optional(list(4, 2, 3)).stands_as(&optional(place.clone())),
                stands,
                "optional {place:?}"
            );
        }
        let optional = Held::Optional(Box::new(list(4, 2, 3)));
        assert!(!list(4, 2, 3).stands_as(&optional), "written another way");
    }

    /// docs/adr/0207, D1: a map or a set whose type names a comparison is
    /// walked in that order, which the model holds none in, so it is named;
    /// one of no order is held as the sequence its keys were first put in.
    /// Turns red if a map of a comparison's order is held as a map of the
    /// put order.
    #[test]
    fn a_map_or_a_set_of_a_comparison_s_order_is_named() {
        let scope = TypeScope::default();
        let flag = || Box::new(TypeOf::<Bound>::Scalar(SceType::Bool));
        let map = |order: MapOrder| TypeOf::Map {
            key: flag(),
            value: flag(),
            max: Bound::of(4),
            order,
            lookup: MapLookup::Hashed,
        };
        let set = |order: MapOrder| TypeOf::Set {
            key: flag(),
            max: Bound::of(4),
            order,
            lookup: MapLookup::Hashed,
        };
        let by = || MapOrder::By("by_rank".to_string());
        assert_eq!(held(&map(by()), &scope), Err(Unheld::Kind(MAP_OF_AN_ORDER)));
        assert_eq!(held(&set(by()), &scope), Err(Unheld::Kind(SET_OF_AN_ORDER)));
        assert_eq!(
            held(&map(MapOrder::Put), &scope),
            Ok(Held::Map {
                key: Box::new(Held::Boolean),
                value: Box::new(Held::Boolean),
                bound: 4,
            })
        );
        assert_eq!(
            held(&set(MapOrder::Put), &scope),
            Ok(Held::Set {
                key: Box::new(Held::Boolean),
                bound: 4,
            })
        );
    }

    /// docs/adr/0163, "Amendment (2026-12-27)", V5: an object of no schema is
    /// held within its three bounds, and is no collection of the document's: it
    /// is compared, and read by `member()` alone.
    #[test]
    fn a_json_object_is_held_within_its_three_bounds() {
        let ty = Box::new(JsonObjectType {
            bytes: Bound::of(64),
            depth: Bound::of(3),
            members: Bound::of(8),
        });
        let object = held(&ValueType::JsonObject(ty), &TypeScope::default()).expect("held");
        assert_eq!(
            object,
            Held::JsonObject {
                bytes: 64,
                depth: 3,
                members: 8,
            }
        );
        assert_eq!(object.word(), "json_object[64, depth 3, members 8]");
        assert_eq!(object.collection(), None);
        assert_eq!(object.inferred(), Some(InferredType::JsonObject));
        assert_eq!(
            Held::Optional(Box::new(object)).inferred(),
            Some(InferredType::Optional(OptionalElem::JsonObject))
        );
    }
}
