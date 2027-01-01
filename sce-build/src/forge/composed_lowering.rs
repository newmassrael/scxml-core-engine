// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A composed value of a statechart (docs/adr/0086), lowered for one backend by
//! one walk of its type, one case per constructor:
//!
//! * the type the machine holds a value in (section 7.1, the machine column),
//!   [`machine_type`];
//! * the records it names, each declared once, an inner one before the outer
//!   one that names it, [`held_records`];
//! * the reader that lifts it out of the event's data, one runtime call per
//!   constructor, which refuses a value outside its type before it keeps any of
//!   it and names the path to the place (section 4), [`reader`];
//! * the writer that spells it as the JSON the wire carries (section 3.1), or
//!   as the value a `<send>`'s params carry it in until they are written as
//!   that JSON (section 5.3), [`writer`].
//!
//! The walks are here, once; a backend supplies only the spelling of each case
//! ([`ComposedSpelling`]), so a composition of any depth is a composition of
//! the cases on every backend that spells them, and a backend that spells none
//! lowers none ([`crate::forge::event_schema_check::ComposedLowering`]).
//!
//! A record is held as the statechart holds its schema: by the alias the
//! statechart imports it under, its enums named as the statechart names them
//! ([`crate::forge::event_schema_check::name_schema_enums`]). A record a field
//! names in the scope of its own document is found by its document
//! ([`RecordEnv`]), so one record is one type of the machine whichever document
//! names it.
//!
//! A backend whose types carry a bound (section 7.4) copies a value into a
//! place of a larger bound by widening it at each depth where the two bounds
//! differ, the fit proven before ([`copier`], section 5.1); a backend whose
//! types carry none holds two places whose types differ only in their bounds
//! in one type, and copies a value that fits as it is.
//!
//! Each backend's spelling is a module of its own beside this file
//! (`composed_lowering/<backend>.rs`), which states that backend's row of
//! section 7.1, the type it holds each constructor in, and how it copies a
//! value; its unit tests sit with it, over the schemas this file's tests
//! share (`composed_lowering/test_support.rs`). Nothing in this file names a
//! backend beyond the lines that declare each module and re-export what the
//! generator names of it; what each backend lowers is decided once, by its row of
//! [`crate::forge::event_schema_check::ComposedLowering::of`]
//! (ARCHITECTURE.md, "Composed Values: One Walk, One Module per Backend").

use std::collections::BTreeMap;

use crate::forge::model::{EventSchemaModel, SceType};
use crate::forge::value_type::{
    DecimalType, JsonObjectType, ScopedCase, ScopedUnion, TypeScope, ValueType,
};

pub mod c11;
pub mod cpp;
pub mod ecmascript;
pub mod go;
pub mod kotlin;
pub mod python;
pub mod rust;
pub mod swift;
#[cfg(test)]
mod test_support;

pub use c11::C11Composed;
pub use cpp::{CppCarrier, CppComposed, CppPlace, CppTwins};
pub use ecmascript::JsComposed;
pub use go::{GoCarrier, GoComposed};
pub use kotlin::{KotlinCarrier, KotlinComposed};
pub use python::{PythonCarrier, PythonComposed};
pub use rust::{RustCarrier, RustComposed};
pub use swift::{SwiftCarrier, SwiftComposed};

pub use c11::{
    c11_case_ident, c11_pairs, c11_path_len, c11_shared_union_read, c11_union_crossing,
    c11_union_member, c11_unit_union_read, C11_BOUND, C11_INTO, C11_LENT_BYTES, C11_PATH,
    C11_PATH_CAP, C11_UNION_CASES, C11_UNION_TAG, C11_WIRE,
};
pub use cpp::{
    cpp_algorithm_bytes, cpp_algorithm_list, cpp_algorithm_list_mapped, cpp_algorithm_text,
    cpp_case_ident, cpp_case_read, cpp_held_bytes_view, cpp_held_list_view, cpp_owned_bytes,
    cpp_owned_list, cpp_owned_text, cpp_raise_checks, cpp_record_store, cpp_saved_field_read,
    cpp_union_member, cpp_unit_union_read, cpp_variant_reader, CPP_ALGORITHM_STORAGE,
    CPP_CASE_VALUE, CPP_FORGE, CPP_GROWN_STORAGE, CPP_HELD_TEXT_VIEW, CPP_MACHINE_STORAGE,
    CPP_UNION_CASES, CPP_UNION_KIND, CPP_UNIT_STORAGE, CPP_UNREACHED,
};
pub use go::{
    go_case_ident, go_case_member, go_case_read, go_raise_checks, go_union_member,
    go_unit_union_read, GO_UNION_KIND, GO_UNION_TAG,
};
pub use kotlin::{
    kotlin_init_block, kotlin_union_member, kotlin_unit_union_read, KOTLIN_UNION_KIND,
};
pub use python::{
    python_case_ident, python_case_read, python_post_init, python_union_member,
    python_unit_union_read, PYTHON_CASE_VALUE, PYTHON_PAYLOAD, PYTHON_UNION_KIND,
};
pub use rust::{
    rust_bounded_list, rust_bytes_type, rust_case_ident, rust_case_view, rust_decimal_type,
    rust_empty_map, rust_json_object_type, rust_machine_keeps_inline, rust_machine_storage,
    rust_map_type, rust_read_bytes, rust_read_regexp, rust_read_text, rust_regexp_checks,
    rust_text_type, rust_union_member, rust_union_tag_method, rust_unit_union_read,
    RUST_EMPTY_LIST, RUST_PORTABLE, RUST_STORAGE, RUST_TABLE_STORAGE,
};
pub use swift::{
    swift_case_ident, swift_case_read, swift_raise_checks, swift_union_member,
    swift_unit_union_read, SWIFT_UNION_KIND,
};

/// An enum as a machine holds it: the name the statechart holds it by, the
/// type it is declared as, and each variant's declared name with the
/// identifier the type gives it, in the enum's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineEnum {
    pub alias: String,
    pub ty: String,
    pub variants: Vec<(String, String)>,
}

/// A record a machine holds: the alias the statechart imports its schema
/// under, and the schema as the statechart holds it.
#[derive(Debug, Clone, Copy)]
pub struct HeldRecord<'m> {
    pub alias: &'m str,
    pub schema: &'m EventSchemaModel,
}

/// A union a machine holds (docs/adr/0092): the key the walks name it by (a
/// `within` its cases' records are read in, [`union_key`]), the union as the
/// type grammar reads it, and the alias the statechart imports its tag's enum
/// by, `None` where it imports no enum of the tag's.
#[derive(Debug, Clone)]
pub struct HeldUnion<'m> {
    pub key: String,
    pub union: &'m ScopedUnion,
    pub tag_enum: Option<String>,
}

impl HeldUnion<'_> {
    /// The alias of the enum of the tag as the machine holds it, or the
    /// sentence of a statechart that imports no enum of the tag's: the reader
    /// of a value reads its tag by that enum, and the tag's read answers one.
    pub fn tag_enum(&self) -> Result<&str, String> {
        self.tag_enum.as_deref().ok_or_else(|| {
            format!(
                "`union:{}` has its tag `{}` of an enum the statechart does not import; import \
                 the enum so the machine holds a type for it",
                self.union.name, self.union.tag
            )
        })
    }
}

/// What the key of a union opens with, so a `within` that names a union is
/// told from one that names a record by its alias.
const UNION_KEY: &str = "union:";

/// The key the walks name `union` by: its document's identity, or its name for
/// a union read from no file.
pub fn union_key(union: &ScopedUnion) -> String {
    format!("{UNION_KEY}{}", union.document_key())
}

/// Where the records and unions a composed value names are found.
pub trait RecordEnv {
    /// The record `alias` names, written in the statechart's own scope when
    /// `within` is `None`, and in the document of the record or union the
    /// statechart holds as `within` otherwise. `Err` is the sentence of a
    /// record the machine does not hold.
    fn record(&self, within: Option<&str>, alias: &str) -> Result<HeldRecord<'_>, String>;
    /// The union `alias` names, written in the scope `within` names as for
    /// [`Self::record`]. `Err` is the sentence of a union the machine cannot
    /// read.
    fn union(&self, within: Option<&str>, alias: &str) -> Result<HeldUnion<'_>, String>;
    /// The union the walks name by `key` ([`union_key`]).
    fn union_of_key(&self, key: &str) -> Result<HeldUnion<'_>, String>;
    /// The name the machine holds the enum `alias` names by, `alias` written in
    /// the document of the record or union the statechart holds as `within`
    /// (docs/adr/0086, section 1, item 8): the statechart's own alias of that
    /// enum where it imports it, and otherwise the name made for it
    /// (docs/adr/0054). `Err` is the sentence of an enum the machine holds no
    /// type for.
    fn enum_name(&self, within: &str, alias: &str) -> Result<String, String>;
}

/// The records of a statechart: the schemas it holds, by the name it holds
/// each under, the scope each document names its records in, and every union a
/// type it reads names at any depth, by key. Held apart from the model, so a
/// walk that rewrites the model's states reads them.
///
/// A record is held when the statechart imports it, under its alias, or when a
/// schema it holds names it at any depth, under the name made for it
/// ([`crate::model::SCXMLModel::schema_records`]): a type is resolved in the
/// scope of the document that declares it (docs/adr/0086, section 1.8, amended
/// 2026-12-03). Only the first is a name the statechart's own text writes, so a
/// record it names itself is held only when it imports it, which the parser
/// holds its text to; every walk here names a record by the name the machine
/// holds it under, made or imported.
#[derive(Debug, Clone)]
pub struct StatechartRecords {
    scope: TypeScope,
    records: BTreeMap<String, EventSchemaModel>,
    /// Every enum the machine holds, by the name it holds it under
    /// ([`crate::model::SCXMLModel::held_enums`]): what an enum a record's or
    /// a union's own document names is held as ([`RecordEnv::enum_name`]).
    enums: BTreeMap<String, crate::forge::value_type::ScopedEnum>,
    unions: BTreeMap<String, ScopedUnion>,
}

impl StatechartRecords {
    /// The records `model` holds.
    pub fn of(model: &crate::model::SCXMLModel) -> Self {
        let mut scope = crate::forge::value_path::statechart_scope(model);
        let mut records = model.imported_records.clone();
        for (name, record) in &model.schema_records {
            scope
                .records
                .entry(name.clone())
                .or_insert_with(|| record.scoped.clone());
            records
                .entry(name.clone())
                .or_insert_with(|| record.schema.clone());
        }
        let enums = model
            .held_enums()
            .iter()
            .map(|(name, held)| (name.clone(), crate::forge::import_source::scoped_enum(held)))
            .collect();
        let mut unions = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        gather_unions(&scope, &mut unions, &mut seen);
        Self {
            scope,
            records,
            enums,
            unions,
        }
    }

    /// The scope the record or union `within` names its types in.
    fn scope_within(&self, within: &str) -> Option<&TypeScope> {
        if within.starts_with(UNION_KEY) {
            self.unions.get(within).map(|union| &union.scope)
        } else {
            self.scope.records.get(within).map(|record| &record.scope)
        }
    }
}

/// Every union `scope` names at any depth, through its records' and its
/// unions' own scopes, by key; `seen` holds each record already walked, so
/// one document is walked once.
fn gather_unions(
    scope: &TypeScope,
    unions: &mut BTreeMap<String, ScopedUnion>,
    seen: &mut std::collections::BTreeSet<String>,
) {
    for union in scope.unions.values() {
        let key = union_key(union);
        if let std::collections::btree_map::Entry::Vacant(slot) = unions.entry(key) {
            slot.insert(union.clone());
            gather_unions(&union.scope, unions, seen);
        }
    }
    for record in scope.records.values() {
        if seen.insert(record.identity.clone()) {
            gather_unions(&record.scope, unions, seen);
        }
    }
}

impl RecordEnv for StatechartRecords {
    fn record(&self, within: Option<&str>, alias: &str) -> Result<HeldRecord<'_>, String> {
        let unheld = || {
            format!("`record:{alias}` names a record whose document the statechart does not import")
        };
        // A record named inside another, or inside a union, is named by that
        // document, and held by the statechart under the alias it imports the
        // same document by.
        let held: &str = match within {
            None => alias,
            Some(within) => {
                let identity = &self
                    .scope_within(within)
                    .and_then(|scope| scope.records.get(alias))
                    .ok_or_else(unheld)?
                    .identity;
                self.scope
                    .records
                    .iter()
                    .find(|(_, held)| held.identity == *identity)
                    .map(|(alias, _)| alias.as_str())
                    .ok_or_else(unheld)?
            }
        };
        let (alias, schema) = self.records.get_key_value(held).ok_or_else(unheld)?;
        Ok(HeldRecord { alias, schema })
    }

    fn union(&self, within: Option<&str>, alias: &str) -> Result<HeldUnion<'_>, String> {
        let scope = match within {
            None => Some(&self.scope),
            Some(within) => self.scope_within(within),
        };
        let union = scope
            .and_then(|scope| scope.unions.get(alias))
            .ok_or_else(|| format!("`union:{alias}` names a union the statechart cannot read"))?;
        self.union_of_key(&union_key(union))
    }

    fn union_of_key(&self, key: &str) -> Result<HeldUnion<'_>, String> {
        let union = self
            .unions
            .get(key)
            .ok_or_else(|| format!("`{key}` names a union the statechart cannot read"))?;
        Ok(HeldUnion {
            key: key.to_string(),
            union,
            tag_enum: crate::forge::value_path::tag_enum_alias(&self.scope, union),
        })
    }

    fn enum_name(&self, within: &str, alias: &str) -> Result<String, String> {
        let unheld = || format!("`enum:{alias}` names an enum the machine holds no type for");
        let written = self
            .scope_within(within)
            .and_then(|scope| scope.enums.get(alias))
            .ok_or_else(unheld)?;
        // The enum of the same document: an enum of the same values another
        // document declares is another enum (docs/adr/0086, section 5.1). The
        // statechart's own aliases are read with their documents' identities
        // first; the enums the machine holds are held with none
        // (`import_source::scoped_enum`), so among them a namesake of the same
        // values would pass for the field's document. A name made for a
        // document the statechart does not import (docs/adr/0054) is never one
        // of its aliases, and is found among the rest.
        if let Some((name, _)) = self.scope.enums.iter().find(|(_, own)| own.is(written)) {
            return Ok(name.clone());
        }
        self.enums
            .iter()
            .filter(|(name, _)| !self.scope.enums.contains_key(name.as_str()))
            .find(|(_, held)| held.is(written))
            .map(|(name, _)| name.clone())
            .ok_or_else(unheld)
    }
}

/// A place's type as the walks read it, and the record or union whose
/// document the records and unions it names are named in
/// ([`held_place`]).
#[derive(Debug, Clone)]
pub struct HeldPlace {
    /// The place's type, each enum it names under the name the machine holds
    /// it by ([`held_type`]).
    pub ty: ValueType,
    /// The record or union the place is reached through ([`within_of`]).
    pub within: Option<String>,
}

/// `place` as the walks read it: a place reached through a record or a union
/// has the type that document declares, its aliases written there
/// (docs/adr/0086, section 1, item 8), and every walk names a record by the
/// scope it is reached through and an enum by the name the machine holds it
/// by, as a held record's fields name it.
pub fn held_place(
    place: &crate::forge::value_path::Place,
    records: &dyn RecordEnv,
) -> Result<HeldPlace, String> {
    let within = within_of(&place.scope, records)?;
    let ty = held_type(&place.ty, within.as_deref(), records)?;
    Ok(HeldPlace { ty, within })
}

/// `ty`, written in the scope `within` names, with the enum it names (a type
/// has one leaf) under the name the machine holds it by
/// ([`RecordEnv::enum_name`]); unchanged in the statechart's own scope, whose
/// aliases are the machine's names. A record or union it names stays the alias
/// of `within`'s document, which the walks resolve in that scope.
pub fn held_type(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
) -> Result<ValueType, String> {
    let mut held = ty.clone();
    if let (Some(within), Some(reference)) = (within, held.enum_leaf_mut()) {
        reference.alias = records.enum_name(within, &reference.alias)?;
    }
    Ok(held)
}

/// `ty`, written in the document of the record the statechart holds as
/// `within`, with each record it names at any depth under the name the
/// statechart holds it by ([`RecordEnv::record`]): the type a variable of the
/// statechart would write. What a lowering reads that holds the map or the set
/// of a record's field as it holds a map variable (docs/adr/0108, D13 item 2),
/// whose key and value a statement names in the statechart's own scope. An
/// enum is named as every walk names one, and a union by the alias of
/// `within`'s document, which no map holds. The order a map or a set names
/// (docs/adr/0207, D1) is part of its type, and is kept.
pub fn statechart_type(
    ty: &ValueType,
    within: &str,
    records: &dyn RecordEnv,
) -> Result<ValueType, String> {
    let part = |part: &ValueType| statechart_type(part, within, records).map(Box::new);
    Ok(match ty {
        ValueType::Record { alias } => ValueType::Record {
            alias: records.record(Some(within), alias)?.alias.to_string(),
        },
        ValueType::Optional { elem } => ValueType::Optional { elem: part(elem)? },
        ValueType::List { elem, max } => ValueType::List {
            elem: part(elem)?,
            max: max.clone(),
        },
        ValueType::Map {
            key,
            value,
            max,
            order,
            lookup,
        } => ValueType::Map {
            key: part(key)?,
            value: part(value)?,
            max: max.clone(),
            order: order.clone(),
            lookup: *lookup,
        },
        ValueType::Set {
            key,
            max,
            order,
            lookup,
        } => ValueType::Set {
            key: part(key)?,
            max: max.clone(),
            order: order.clone(),
            lookup: *lookup,
        },
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Union { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => ty.clone(),
    })
}

/// Whether the record `alias` names, written in the scope `within` names
/// ([`RecordEnv::record`]), holds a map or a set at any depth
/// (docs/adr/0108, D13 item 2): in a field of its own, or in a record a field
/// of it holds, through every record. A list, an optional value and a union
/// hold no such record, which the judge refuses where the document is read,
/// so none is walked.
pub fn record_holds_map(
    within: Option<&str>,
    alias: &str,
    records: &dyn RecordEnv,
) -> Result<bool, String> {
    holds_map_through(within, alias, records, &mut Vec::new())
}

/// [`record_holds_map`], with `walked` the schema of each record the walk is
/// inside: a record met again holds nothing it has not been asked for
/// already, so a document that names itself ends the walk and is left to the
/// judge that refuses it.
fn holds_map_through(
    within: Option<&str>,
    alias: &str,
    records: &dyn RecordEnv,
    walked: &mut Vec<String>,
) -> Result<bool, String> {
    let held = records.record(within, alias)?;
    if walked.contains(&held.schema.name) {
        return Ok(false);
    }
    walked.push(held.schema.name.clone());
    for field in &held.schema.fields {
        let holds = match &field.sce_type {
            ValueType::Map { .. } | ValueType::Set { .. } => true,
            ValueType::Record { alias: inner } => {
                holds_map_through(Some(held.alias), inner, records, walked)?
            }
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => false,
        };
        if holds {
            return Ok(true);
        }
    }
    walked.pop();
    Ok(false)
}

/// A field of a record through which the record holds a map or a set
/// ([`keyed_members`]): its id, the type the machine holds it in, its place
/// among the schema's fields, which a backend that seeds each map where the
/// record stands draws the field's seed by, and whether it is a record that
/// holds a map or a set itself, and no map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyedMember {
    pub id: String,
    pub ty: String,
    pub ordinal: u32,
    pub record: bool,
}

/// Each field of the record the statechart holds as `alias` through which
/// the record holds a map or a set (docs/adr/0108, D13 item 2), in the
/// schema's order: a map or a set field, and a field of a record that holds
/// one at any depth ([`record_holds_map`]), each with the type `members`
/// names for it, the record's members as the machine declares them. Empty for
/// a record that holds none.
pub fn keyed_members(
    alias: &str,
    members: &[(String, String)],
    records: &dyn RecordEnv,
) -> Result<Vec<KeyedMember>, String> {
    let held = records.record(None, alias)?;
    let mut keyed = Vec::new();
    for (ordinal, field) in (0u32..).zip(&held.schema.fields) {
        let record = match &field.sce_type {
            ValueType::Map { .. } | ValueType::Set { .. } => false,
            ValueType::Record { alias: inner }
                if record_holds_map(Some(held.alias), inner, records)? =>
            {
                true
            }
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => continue,
        };
        let ty = members
            .iter()
            .find(|(id, _)| *id == field.id)
            .map(|(_, ty)| ty.clone())
            .ok_or_else(|| {
                format!(
                    "the field `{}` of `{}` has no member of the machine's record",
                    field.id, held.schema.name
                )
            })?;
        keyed.push(KeyedMember {
            id: field.id.clone(),
            ty,
            ordinal,
            record,
        });
    }
    Ok(keyed)
}

/// The record or union whose document the aliases of a place's type are
/// written in, as the statechart holds it, for a place reached through the
/// records and unions `chain` names, each alias in the scope of the one before
/// it ([`crate::forge::value_path::Place::scope`]); `None` for a place in the
/// statechart's own scope. A union is named by its key ([`union_key`]).
pub fn within_of(chain: &[String], records: &dyn RecordEnv) -> Result<Option<String>, String> {
    let mut within: Option<String> = None;
    for alias in chain {
        let held = match records.record(within.as_deref(), alias) {
            Ok(record) => record.alias.to_string(),
            Err(why) => records
                .union(within.as_deref(), alias)
                .map(|union| union.key)
                .map_err(|_| why)?,
        };
        within = Some(held);
    }
    Ok(within)
}

/// A value a writer spells: an expression that is the value (a place), or one
/// that is a reference to it (what a closure over the elements of a list is
/// handed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub text: String,
    pub by_reference: bool,
    /// How many bindings of an element or a present value the writer walk
    /// spells the value inside ([`writer`]): the depth an element or a present
    /// value of it is bound at ([`ComposedSpelling::write_binding`]). A value
    /// the walk is handed stands inside none.
    pub depth: usize,
}

impl Held {
    /// The value at the place `text`.
    pub fn place(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            by_reference: false,
            depth: 0,
        }
    }

    /// The value `text` is a reference to.
    pub fn reference(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            by_reference: true,
            depth: 0,
        }
    }

    /// The part of this value at the place `text` (a field of a record),
    /// spelled inside the bindings this value is.
    pub fn part(&self, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            by_reference: false,
            depth: self.depth,
        }
    }

    /// The reference `binding` an element or a present value of this value is
    /// bound to, spelled inside one binding more than this value is.
    pub fn bound_to(&self, binding: impl Into<String>) -> Self {
        Self {
            text: binding.into(),
            by_reference: true,
            depth: self.depth + 1,
        }
    }

    /// A reference to the value: `text` itself where it is one, and a borrow of
    /// the place otherwise.
    pub fn borrowed(&self) -> String {
        if self.by_reference {
            self.text.clone()
        } else {
            format!("&{}", self.text)
        }
    }
}

/// How one backend spells each case of the walks. Nothing here decides what a
/// value is or which cases there are: the walks do, once.
pub trait ComposedSpelling {
    /// The type a value of the scalar `ty` (a fixed-width number or `bool`, no
    /// enum) is held in.
    fn scalar_type(&self, ty: &SceType) -> String;
    /// The type a text of at most `max` bytes is held in.
    fn text_type(&self, max: u32) -> String;
    /// The type a byte string of at most `max` bytes is held in.
    fn bytes_type(&self, max: u32) -> String;
    /// The type a value that may be absent is held in, its present value held
    /// in `elem`.
    fn optional_type(&self, elem: &str) -> String;
    /// The type a list of at most `max` values held in `elem` is held in.
    fn list_type(&self, elem: &str, max: u32) -> String;
    /// The type a record of the schema the statechart imports as `alias` is
    /// held in.
    fn record_type(&self, alias: &str) -> String;
    /// The declaration of the record type `ty` of the schema imported as
    /// `alias`, one member per field, `(id, type)`, in the schema's order, and
    /// `checks`, what a value of it runs over its fields where it is made
    /// ([`Self::field_checks`]).
    fn record_def(
        &self,
        ty: &str,
        alias: &str,
        fields: &[(String, String)],
        checks: &[String],
    ) -> String;
    /// The statements that refuse, where a record is made, a value of one of
    /// `fields` (each its id with its type, in the schema's order) past a
    /// bound its type declares at any depth (docs/adr/0086, section 5.4): a
    /// host's value is refused where it is made, so a value that exists is one
    /// of its type. None for a backend whose types hold every bound themselves
    /// (Rust, section 7.4), which a value past it is no value of.
    fn field_checks(&self, _fields: &[(&str, &ValueType)]) -> Vec<String> {
        Vec::new()
    }

    /// The name a reader binds the value of an element, a present value or a
    /// field to, which the reader of that part reads.
    fn read_binding(&self) -> &'static str;
    /// The reader of the scalar `ty` (no enum) at the value `value`.
    fn read_scalar(&self, ty: &SceType, value: &str) -> String;
    /// The reader of a value of the enum `held`, by the variant's declared
    /// name, a name the enum does not declare refused.
    fn read_enum(&self, held: &MachineEnum, value: &str) -> String;
    /// The reader of a text of at most `max` bytes.
    fn read_text(&self, max: u32, value: &str) -> String;
    /// The reader of a regular expression supplied at run time
    /// (docs/adr/0149, D3): a text of at most `max` bytes, read as
    /// [`Self::read_text`] reads one, that is an I-Regexp (RFC 9485) whose
    /// Thompson automaton has at most `states` states, refused by the
    /// runtime's check otherwise (`invalidRegexp`, `regexpTooLarge`).
    fn read_regexp(&self, max: u32, states: u32, value: &str) -> String;
    /// The reader of a byte string of at most `max` bytes.
    fn read_bytes(&self, max: u32, value: &str) -> String;
    /// The type a JSON object of no schema is held in, its three bounds on it
    /// (docs/adr/0163, "Amendment (2026-12-25)", A1), and `None`, the default,
    /// for a backend that serves none
    /// ([`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`]), which every
    /// walk refuses by name. A backend that answers one answers
    /// [`Self::read_json_object`], [`Self::write_json_object`] and
    /// [`Self::copy_json_object`] too.
    fn json_object_type(&self, _ty: &JsonObjectType) -> Option<String> {
        None
    }
    /// The reader of a JSON object of no schema: the runtime's one reader of A4,
    /// which makes the canonical text or refuses the value.
    fn read_json_object(&self, _ty: &JsonObjectType, _value: &str) -> Option<String> {
        None
    }
    /// The type a decimal is held in, its precision and scale on it
    /// (docs/adr/0162, D12), and `None`, the default, for a backend that serves
    /// none ([`crate::forge::codegen_matrix::DECIMAL_BACKENDS`]), which every
    /// walk refuses by name. A backend that answers one answers
    /// [`Self::read_decimal`], [`Self::write_decimal`] and
    /// [`Self::copy_decimal`] too.
    fn decimal_type(&self, _ty: DecimalType) -> Option<String> {
        None
    }
    /// The reader of a decimal: the runtime's strict reader of its canonical
    /// text (docs/adr/0162, D9), which refuses every other text and a JSON
    /// number.
    fn read_decimal(&self, _ty: DecimalType, _value: &str) -> Option<String> {
        None
    }
    /// The reader of the `size` of a reference to a blob, a 64-bit unsigned value
    /// of at most `max`, the bound of the field the reference stands in
    /// (docs/adr/0153, D7): one past it is refused as a text past its
    /// `sce:max-size` is. `None`, the default, for a backend that holds no
    /// reference ([`crate::forge::blob_ref::BLOB_LANES`]), whose document is
    /// refused before it is lowered.
    fn read_blob_size(&self, _max: u32, _value: &str) -> Option<String> {
        None
    }
    /// The reader of a value that may be absent, `elem` the reader of its
    /// present value bound to [`Self::read_binding`], and `elem_ty` the type the
    /// machine holds that present value in, which a backend whose function
    /// literals name their types (Go) spells the reader's literal with.
    fn read_optional(&self, value: &str, elem: &str, elem_ty: &str) -> String;
    /// The reader of a list of at least `least` and at most `max` elements,
    /// `elem` the reader of an element bound to [`Self::read_binding`], and
    /// `elem_ty` the type the machine holds an element in; one past the bound,
    /// or short of the lower count, is refused before any element is read
    /// (docs/adr/0086, section 15.5). `least` is 0 for a list that states no
    /// lower count.
    fn read_list(&self, value: &str, least: u32, max: u32, elem: &str, elem_ty: &str) -> String;
    /// The reader of a record held in `ty`: `defaults` the JSON of the fields a
    /// later revision of its schema added, `fields` each field's id with the
    /// reader of its value bound to [`Self::read_binding`].
    fn read_record(
        &self,
        value: &str,
        defaults: Option<&str>,
        ty: &str,
        fields: &[(String, String)],
    ) -> String;

    /// The name a writer binds a reference to an element or a present value to,
    /// of a value spelled inside `depth` such bindings ([`Held::depth`]). A
    /// spelling whose binding is the parameter of a closure names it alike at
    /// every depth, an inner one standing for the outer as the language lets
    /// it; one whose binding is a local of a nested block (C11) names each
    /// depth apart, so no local shadows another (`-Wshadow`).
    fn write_binding(&self, depth: usize) -> String;
    /// The JSON of the scalar `ty` (no enum).
    fn write_scalar(&self, ty: &SceType, held: &Held) -> String;
    /// The JSON of a value of an enum: the declared name of its variant.
    fn write_enum(&self, held: &Held) -> String;
    /// The JSON of a value of the enum the statechart holds as `alias`: what
    /// the walk writes an enum by, [`Self::write_enum`] for a spelling whose
    /// value names its variant without its enum (a method of the value), and
    /// the enum's own function of its declared names for one that has no
    /// method to call (C11).
    fn write_enum_of(&self, _alias: &str, held: &Held) -> String {
        self.write_enum(held)
    }
    /// The JSON of a text.
    fn write_text(&self, held: &Held) -> String;
    /// The JSON of a regular expression supplied at run time (docs/adr/0149,
    /// D3), of at most `max` UTF-8 bytes and `states` states: its text, as
    /// [`Self::write_text`] writes one, where the value was checked where it
    /// was made. A backend whose writer is handed a value no check made holds
    /// it to its type as it writes it.
    fn write_regexp(&self, _max: u32, _states: u32, held: &Held) -> String {
        self.write_text(held)
    }
    /// The JSON of a byte string.
    fn write_bytes(&self, held: &Held) -> String;
    /// The JSON of a JSON object of no schema: the object itself, in its
    /// canonical text, and never a string that holds one (docs/adr/0163,
    /// "Amendment (2026-12-25)", A6). `None` as for
    /// [`Self::json_object_type`].
    fn write_json_object(&self, _held: &Held) -> Option<String> {
        None
    }
    /// The JSON of a decimal: its canonical text, a string and never a JSON
    /// number (docs/adr/0162, D9). `None` as for [`Self::decimal_type`].
    fn write_decimal(&self, _held: &Held) -> Option<String> {
        None
    }
    /// The type the machine holds a part of the type `ty` in, written in the
    /// scope `within` names, for a spelling whose writer binds a reference to a
    /// part by a pointer that names its type ([`Self::write_optional`],
    /// [`Self::write_list`]; C11, which names no type it does not know):
    /// `Ok(None)` for one whose binding names no type, and the refusal of a
    /// type the machine holds no part of.
    fn written_type(
        &self,
        _ty: &ValueType,
        _within: Option<&str>,
        _records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// The JSON of a value that may be absent, `elem` the writer of its present
    /// value, a reference bound to [`Self::write_binding`] at `held`'s depth,
    /// of the type `elem_ty` ([`Self::written_type`]).
    fn write_optional(&self, held: &Held, elem: &str, elem_ty: Option<&str>) -> String;
    /// The JSON of a list, `elem` the writer of an element, a reference bound to
    /// [`Self::write_binding`] at `held`'s depth, of the type `elem_ty`
    /// ([`Self::written_type`]).
    fn write_list(&self, held: &Held, elem: &str, elem_ty: Option<&str>) -> String;
    /// The place of the field `field` of the record `held`.
    fn write_field(&self, held: &Held, field: &str) -> String;
    /// The JSON of a record: each field's id with the JSON of its value.
    fn write_record(&self, fields: &[(String, String)]) -> String;
    /// The value a `<send>` holds one of its params in, `written` being what
    /// this spelling's writers wrote the param's composed value as
    /// (docs/adr/0086, section 5.3): `written` itself where the writers write
    /// that value (Rust's `ScriptValue`, Kotlin's `List` and `Map`), and the
    /// holder made of it where they write the plain value the holder is made
    /// from (Python's `ScriptValue`, made of a `list` or a `dict`).
    fn send_param(&self, written: String) -> String {
        written
    }
    /// `sent`, what [`Self::send_param`] made of a list held at `held`, written
    /// only once the list is seen to hold at least `least` elements: the lower
    /// count of the field `field` reads it as, which a list filled by appends
    /// does not prove where the document is read (docs/adr/0086, section 15.6;
    /// [`crate::forge::value_type::fits_but_for_count`]). A list short of it
    /// fails the param as a checked operation that fails does, through the
    /// failure the target's `<send>` reads its params' failures from, so the
    /// event is refused whole with `error.execution`; a target that writes a
    /// param as statements (`StaticTarget::composed_param_writes`) refuses the
    /// wire before the pair is written, as its other checks do.
    /// `None` for a spelling that holds no such count, which the lowering
    /// refuses by name.
    fn send_counted(
        &self,
        _held: &Held,
        _field: &str,
        _least: u32,
        _sent: String,
    ) -> Option<String> {
        None
    }

    /// The name a copy binds a reference to an element or a present value to.
    fn copy_binding(&self) -> &'static str;
    /// A copy of `held`, a value of the very type of the place it is copied
    /// into; `plain` for a value the language copies as it reads it (a number,
    /// `bool`, an enum, an optional one of them).
    fn copy_whole(&self, held: &Held, plain: bool) -> String;
    /// A copy of the text `held` into a place of `max` bytes, at least its own.
    fn copy_text(&self, max: u32, held: &Held) -> String;
    /// A copy of the byte string `held` into a place of `max` bytes, at least
    /// its own.
    fn copy_bytes(&self, max: u32, held: &Held) -> String;
    /// A copy of the JSON object of no schema `held` into a place of `to`, each
    /// of whose bounds is at least its own. `None` as for
    /// [`Self::json_object_type`].
    fn copy_json_object(&self, _to: &JsonObjectType, _held: &Held) -> Option<String> {
        None
    }
    /// A copy of the decimal `held` into a place of `to`, which holds every
    /// value of its type (docs/adr/0162, D5). `None` as for
    /// [`Self::decimal_type`].
    fn copy_decimal(&self, _to: DecimalType, _held: &Held) -> Option<String> {
        None
    }
    /// A copy of the value that may be absent `held`, `elem` the copy of its
    /// present value, a reference bound to [`Self::copy_binding`], into a place
    /// whose present value the machine holds in `elem_ty`.
    fn copy_optional(&self, held: &Held, elem: &str, elem_ty: &str) -> String;
    /// `value`, a copy of a value of `T`, as the present value of a place of
    /// `optional<T>`.
    fn copy_present(&self, value: &str) -> String;
    /// A copy of the list `held`, `elem` the copy of an element, a reference
    /// bound to [`Self::copy_binding`], into a place whose element the machine
    /// holds in `elem_ty`.
    fn copy_list(&self, held: &Held, elem: &str, elem_ty: &str) -> String;
    /// A copy of the list `held` into a place the machine holds in `list_ty`,
    /// as [`Self::copy_list`] spells it: what the walk copies a list by,
    /// [`Self::copy_list`] for a spelling whose list's type is told by its
    /// element, and the constructor of the place's own type for one whose
    /// list's type is named by its bound too and that has no generic to name
    /// it by (C11). `elements_alike` is whether the machine holds an element of
    /// the list copied and one of the place in one type, so `elem` is the
    /// element as it is: the walk's judgement of the two types, which a
    /// spelling that copies only such a list (C11) holds the copy to.
    fn copy_list_into(
        &self,
        held: &Held,
        elem: &str,
        elem_ty: &str,
        _list_ty: &str,
        _elements_alike: bool,
    ) -> String {
        self.copy_list(held, elem, elem_ty)
    }
    /// A copy of the union value `held`, or of a union that may be absent, into
    /// a place of the same type (docs/adr/0092, section 6.1 item 5):
    /// [`Self::copy_whole`] of a value
    /// not copied as it is read, for a backend whose copy of such a value is
    /// one spelling whatever its type; a backend whose copy of a list is not
    /// the copy of a union spells it apart (Go).
    fn copy_union(&self, held: &Held) -> String {
        self.copy_whole(held, false)
    }
    /// A copy of the record value `held`, or of a record that may be absent,
    /// into a place of the same type: [`Self::copy_whole`] of a value not
    /// copied as it is read, for a backend whose copy of such a value is one
    /// spelling whatever its type; a backend that holds a record as a value the
    /// machine replaces a field of and never writes into, and whose copy of a
    /// list is not the copy of a record, spells it apart (Go).
    fn copy_record(&self, held: &Held) -> String {
        self.copy_whole(held, false)
    }
    /// The copy `value`, of a value of the type held in `present`, lifted into
    /// a place that may hold it absent: [`Self::copy_present`] for a backend
    /// whose lifting names no type; a backend whose optional value of each
    /// element is a type of its own names it by `present` (C11).
    fn copy_present_into(&self, value: &str, _present: &str) -> String {
        self.copy_present(value)
    }
    /// A copy of `held`, a value the language does not copy as it reads it, into a
    /// place the machine holds in `ty`, for a machine that holds the values of one
    /// type in more than one way, so that `held` may be held in another one than the
    /// place: a C++ machine some place of which its deployment lets grow
    /// (docs/adr/0086, section 16.12). `None` for one that holds every value of a
    /// type alike, whose copies are the ones above.
    fn copy_stored(&self, _ty: &str, _held: &Held) -> Option<String> {
        None
    }

    /// The read of the field `field` of `held`, a value of a record as its
    /// event schema's own unit declares it, which the machine's value of the
    /// record is made from ([`fields_from_unit`]): the message a test
    /// component's receive branch takes (docs/SCE_TEST_PROFILE.md §12.3).
    /// `None` for a backend that makes no machine's value from a unit's, which
    /// the walk refuses by name. A backend that answers holds a value that
    /// names no record, enum or union in one type in its units and its
    /// machine, which the walk copies whole ([`Self::copy_whole`]), but for a
    /// byte string that is one entry of a record ([`Self::unit_entry_bytes`]),
    /// and answers [`Self::unit_enum`], [`Self::unit_union`] and
    /// [`Self::record_of`] too.
    fn unit_field(&self, _held: &Held, _field: &str) -> Option<String> {
        None
    }
    /// The read of the element at `index` of `held`, a list as a record's
    /// unit declares it, which a test proved holds more elements than
    /// `index` ([`part_at_unit_path`]). `None`, the default, for a backend
    /// that makes no machine's value from a unit's, as for [`Self::unit_field`].
    fn unit_element(&self, _held: &Held, _index: u32) -> Option<String> {
        None
    }
    /// The read of the record of the case `variant` of `held`, a union as its
    /// own unit declares it, which a test proved is in that case
    /// ([`part_at_unit_path`]): the case's proven read, the one a union's
    /// unit declares for each case that holds a record. `None`, the default,
    /// as for [`Self::unit_field`].
    fn unit_case(&self, _held: &Held, _variant: &str) -> Option<String> {
        None
    }
    /// The machine's value of `held`, a value of `ty` that names no record,
    /// enum or union, which a record's unit and the machine hold in one type
    /// ([`fields_from_unit`]): [`Self::copy_whole`] of it, the default. A
    /// backend whose [`Self::copy_whole`] holds a narrower contract than every
    /// such type (Go's copies only a list) spells each here, and one whose
    /// unit holds such a value in a type of its own (C11's composite structs)
    /// converts it, `None` for a type it has no conversion of, which the walk
    /// refuses by name.
    fn unit_whole(&self, held: &Held, ty: &ValueType) -> Option<String> {
        Some(self.copy_whole(held, plain(ty)))
    }
    /// The machine's value of `held`, a byte string of at most `max` bytes that
    /// may be absent, one entry of a record, whose present value
    /// [`Self::unit_entry_bytes`] makes, held in `machine_ty` where it is
    /// present: [`Self::copy_optional`] of it, the default. `None` for a
    /// backend whose unit holds no such entry, which the walk refuses by name.
    fn unit_optional_entry_bytes(&self, max: u32, held: &Held, machine_ty: &str) -> Option<String> {
        Some(self.copy_optional(
            held,
            &self.unit_entry_bytes(max, &Held::reference(self.copy_binding())),
            machine_ty,
        ))
    }
    /// Whether [`Self::unit_enum`] and [`Self::unit_union`] name the type the
    /// enum's or the union's own unit declares, so the machine's unit imports
    /// that unit where a received message holds one: true, the default. A
    /// backend that reads a unit's value through its methods alone (Go) names
    /// no such type, and a language that refuses an unused import (Go) imports
    /// none.
    fn unit_values_name_their_units(&self) -> bool {
        true
    }
    /// The machine's value of `held`, a byte string of at most `max` bytes that
    /// a record's unit holds as one entry of the record (the field itself, or
    /// the present value of a field that may be absent), which the unit spells
    /// as it spells every field of one entry and not as the bounded type a
    /// composition holds a byte string in ([`crate::forge::schema_unit_type`]):
    /// `held` copied whole, the default, where the unit's entry is the
    /// machine's own type; a backend whose machine holds it in a type of its
    /// bound the unit's entry is not makes that value of it.
    fn unit_entry_bytes(&self, _max: u32, held: &Held) -> String {
        self.copy_whole(held, false)
    }
    /// The type a record's unit holds the part `unit` in, for a backend that
    /// names it where it binds a part of a unit's value (C11, whose binding is
    /// a pointer of the part's type): `None`, the default, for a backend that
    /// names none.
    fn unit_type(&self, _unit: &UnitPart<'_>) -> Option<String> {
        None
    }
    /// Whether the part `unit`, a list or a value that may be absent that
    /// names no record, enum or union, is made part by part, as one that names
    /// one is ([`Self::unit_list`], [`Self::unit_optional`]): false, the
    /// default, for a backend whose unit and machine hold such a value in one
    /// type, which [`Self::unit_whole`] copies. A backend whose unit holds it
    /// in a type of its own the machine's is not (C11's composite structs)
    /// answers true for it.
    fn unit_made_by_parts(&self, _unit: &UnitPart<'_>) -> bool {
        false
    }
    /// The machine's list held in `list_ty` made from `held`, a list of the
    /// type `unit` names as a record's unit declares it, `elem` the machine's
    /// value of an element, made from the one bound to
    /// [`Self::copy_binding`], held in `elem_ty`: [`Self::copy_list`],
    /// the default, for a backend that copies an element of a unit's list as
    /// it copies one of the machine's. A backend whose unit holds a list in a
    /// type of its own and that has no closure to make an element by (C11)
    /// makes it by a function of the machine over the unit's type, which
    /// `unit` names. `None` as for [`Self::unit_field`].
    fn unit_list(
        &self,
        held: &Held,
        _unit: &UnitPart<'_>,
        elem: &str,
        elem_ty: &str,
        _list_ty: &str,
    ) -> Option<String> {
        Some(self.copy_list(held, elem, elem_ty))
    }
    /// The machine's value that may be absent made from `held`, a value of the
    /// type `unit` names as a record's unit declares it, `elem` the machine's
    /// value of its present value, made from the one bound to
    /// [`Self::copy_binding`], held in `elem_ty`: [`Self::copy_optional`], the
    /// default. A backend as [`Self::unit_list`]'s makes it by a function of
    /// the machine. `None` as for [`Self::unit_field`].
    fn unit_optional(
        &self,
        held: &Held,
        _unit: &UnitPart<'_>,
        elem: &str,
        elem_ty: &str,
    ) -> Option<String> {
        Some(self.copy_optional(held, elem, elem_ty))
    }
    /// The machine's value of the enum `machine` names, made from `held`, a
    /// value of the type the enum document named `document` declares in its
    /// own unit: the variant of the same declared name. `None` as for
    /// [`Self::unit_field`].
    fn unit_enum(&self, _machine: &MachineEnum, _document: &str, _held: &Held) -> Option<String> {
        None
    }
    /// The machine's value of a union made from `held`, a value of the type
    /// the document of `union` declares in its own unit, by the arm of the
    /// case it is in. A backend that binds a case's record in no
    /// expression (C11) makes it by a function of the machine, which
    /// [`Self::take_functions`] answers. `None` as for [`Self::unit_field`].
    fn unit_union(
        &self,
        _held: &Held,
        _union: &ScopedUnion,
        _arms: &[UnitUnionArm],
    ) -> Option<String> {
        None
    }
    /// A value of the machine's record held in `ty`, each field's id with its
    /// value, in the schema's order: what the walk makes a record of from a
    /// unit's ([`Self::unit_field`]), and what a statechart's `record:R`
    /// variable of a record that holds a composition starts at where it is
    /// declared (docs/adr/0087, "Decided while landing item 8", decision 10).
    /// `None` for a backend that spells none, which each caller refuses by
    /// name.
    fn record_of(&self, _ty: &str, _fields: &[(String, String)]) -> Option<String> {
        None
    }
    /// The value of the record the event schema's own unit declares, made of
    /// `fields`, each field's id with the unit's value of it, in the schema's
    /// order: what the walk into a unit's types makes a record of
    /// ([`into_unit`]). `None`, the default, for a backend that makes no unit's
    /// value from a machine's, which the walk refuses by name. A backend that
    /// answers holds a value that names no record, enum or union in one type in
    /// its units and its machine, as one that answers [`Self::unit_field`] does,
    /// and answers [`Self::unit_enum_of`], [`Self::unit_list_of`] and
    /// [`Self::unit_optional_of`] too.
    fn unit_record_of(
        &self,
        _schema: &EventSchemaModel,
        _fields: &[(String, String)],
    ) -> Option<String> {
        None
    }
    /// The value of the type the enum document named `document` declares in its
    /// own unit, made from `held`, a value of the machine's enum `machine`: the
    /// variant of the same declared name. `None` as for
    /// [`Self::unit_record_of`].
    fn unit_enum_of(
        &self,
        _machine: &MachineEnum,
        _document: &str,
        _held: &Held,
    ) -> Option<String> {
        None
    }
    /// The list a unit holds made from the machine's list `held`, `elem` the
    /// unit's value of an element, made from the one bound to
    /// [`Self::copy_binding`]. `None` as for [`Self::unit_record_of`].
    fn unit_list_of(&self, _held: &Held, _elem: &str) -> Option<String> {
        None
    }
    /// The value that may be absent a unit holds made from the machine's `held`,
    /// `elem` the unit's value of its present value, made from the one bound to
    /// [`Self::copy_binding`]. `None` as for [`Self::unit_record_of`].
    fn unit_optional_of(&self, _held: &Held, _elem: &str) -> Option<String> {
        None
    }
    /// The empty list held in `ty`, the type the machine holds a list of no
    /// lower count in ([`Self::list_type`]): what a field of such a list starts
    /// at where a `record:R` variable of the record that holds it is declared
    /// (docs/adr/0087, "Decided while landing item 8", decision 10). `None`
    /// for a backend that spells none, which the lowering refuses by name.
    fn empty_list(&self, _ty: &str) -> Option<String> {
        None
    }
    /// The type the machine holds a field of a record in where the field is a
    /// map of at most `max` entries from `key` to `value`, each the type the
    /// machine holds it in, or a set of `key` where `value` is `None`
    /// (docs/adr/0108, D13 item 2). `None` for a backend whose records hold
    /// no map yet, which the walk refuses by name ([`machine_type`]). A
    /// backend that holds a map in a type of its own declares the field's as
    /// it declares a map variable's, where its machine's types are declared,
    /// so a record or an enum the map holds is held in its unit's type there
    /// too (D6 item 4).
    fn map_type(&self, _key: &str, _value: Option<&str>, _max: u32) -> Option<String> {
        None
    }
    /// The empty map or set held in `ty`, the type the machine holds one in
    /// ([`Self::map_type`]): what a map or a set field starts at where a
    /// `record:R` variable of the record that holds it is declared
    /// (docs/adr/0108, D13 item 2). `None` for a backend that spells none,
    /// which the lowering refuses by name.
    fn empty_map(&self, _ty: &str) -> Option<String> {
        None
    }
    /// The declaration, after the record type `ty`'s own, of what starts each
    /// map and set a value of it holds where the value stands
    /// (docs/adr/0108, D13 item 2), `members` each such field in the schema's
    /// order ([`keyed_members`]): for a backend whose empty map is no value an
    /// expression builds, storage a start makes a map of under a seed (C11),
    /// so a record a variable holds, one put at a key, and the record a read at
    /// an absent key gives each hold started maps. `None` for a backend whose
    /// empty map is a value ([`Self::empty_map`]).
    fn record_maps_start(&self, _ty: &str, _members: &[KeyedMember]) -> Option<String> {
        None
    }
    /// The member of a value of the machine's record that holds the field `id`,
    /// for a backend that writes a record's fields one at a time where the
    /// record lives rather than building the value [`Self::record_of`] spells
    /// (docs/adr/0175, D1): what a statechart's `record:R` variable of a record
    /// that holds a composition starts at, field by field
    /// ([`crate::forge::static_lowering::StaticField::parts`]). `None` for a
    /// backend that builds the record whole.
    fn record_member(&self, _id: &str) -> Option<String> {
        None
    }

    /// The declaration that writes the composed record `alias` as a saved state
    /// does and reads it back (docs/adr/0092, section 6.1 item 7), for a backend
    /// whose record type carries that form itself (a Swift record has
    /// `toSaved` and `fromSaved`); `None` for a backend that writes it
    /// elsewhere. Asked only for a record a variable holds.
    fn saved_record_ext(
        &self,
        _alias: &str,
        _records: &dyn RecordEnv,
        _enums: &BTreeMap<String, MachineEnum>,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// [`Self::saved_record_ext`], told the type the machine holds each field
    /// of the record in (`members`, each field's id with its type, in the
    /// schema's order): what a backend that declares its map types where its
    /// machine's types are declared reads a map or a set field's saved form by
    /// (docs/adr/0108, D13 item 2), the walks naming no such type. The same
    /// declaration for every backend whose saved form names none.
    fn saved_record_ext_held(
        &self,
        alias: &str,
        _members: &[(String, String)],
        records: &dyn RecordEnv,
        enums: &BTreeMap<String, MachineEnum>,
    ) -> Result<Option<String>, String> {
        self.saved_record_ext(alias, records, enums)
    }
    /// The declaration that writes the union `def` as a saved state does
    /// (its tag beside the fields of its case) and reads it back by its tag,
    /// the case's record read by [`Self::saved_record_ext`]'s; `None` for a
    /// backend that writes it elsewhere. Asked only for a union a variable holds.
    fn saved_union_ext(
        &self,
        _def: &UnionDef,
        _key: &str,
        _records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// The read of the field `id`, of `ty`, of a composed record whose saved
    /// form the machine's template writes
    /// ([`crate::forge::static_lowering::StaticRecord`]), for a field whose
    /// type states what the type the machine holds it in does not: a list's
    /// lower count (docs/adr/0086, section 15.6), which a restore holds as a
    /// delivery does. `None` where the field's own type reads all `ty` states,
    /// and for a backend whose record carries its saved form itself
    /// ([`Self::saved_record_ext`]), whose reader holds each count.
    fn saved_field_read(&self, _ty: &ValueType, _id: &str) -> Option<String> {
        None
    }
    /// The declarations of the types the walks reached since the last call,
    /// for a backend that declares a type per shape of a composition (C11),
    /// each under the guard of its name; none for a backend whose library
    /// names every shape. What a place outside a record's declaration that
    /// holds a composed value (a variable of a union that may be absent)
    /// declares beside it.
    fn take_declared(&self) -> Vec<String> {
        Vec::new()
    }
    /// The declarations and the functions the walks reached since the last
    /// call that the machine declares outside the expression a walk spelled,
    /// each under the guard of its name: a backend whose reader of a part is a
    /// function of the machine, as C has no closure (C11), answers the types
    /// and the readers a statement's reader names, and the functions that make
    /// the machine's value of a received message's part from its unit's
    /// ([`fields_from_unit`]); every other backend spells its readers where
    /// they are read, and answers none.
    fn take_functions(&self) -> Vec<String> {
        Vec::new()
    }
    /// The function value that writes a value of `ty`, written in the scope
    /// `within` names, for a backend whose writer of a record and of a union is
    /// a function of the machine, declared once ([`Self::take_codecs`]) and
    /// named wherever a value of the type is written, and whose writer of a
    /// list and of a value that may be absent is handed the one of its part
    /// (C++). `None` for a backend that writes each part where it is read.
    fn writer_function(
        &self,
        _ty: &ValueType,
        _within: Option<&str>,
        _records: &dyn RecordEnv,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// The writing of `held`, a value of `record`, by the function of the
    /// machine that writes one ([`Self::writer_function`]). `None` for a backend
    /// that writes a record field by field where it stands
    /// ([`Self::write_record`]).
    fn write_record_of(
        &self,
        _record: HeldRecord<'_>,
        _records: &dyn RecordEnv,
        _held: &Held,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// The functions that read and write the machine's records and unions the
    /// walks named since the last call, each before the one that calls it: what
    /// a backend that names them ([`Self::writer_function`]) declares once
    /// ([`declare_once`]) after the machine's types and before anything that
    /// reads or writes a value; none for every other backend.
    fn take_codecs(&self) -> Vec<String> {
        Vec::new()
    }
    /// The type a value of the union whose document is named `name` is held
    /// in (docs/adr/0092, section 7).
    fn union_type(&self, name: &str) -> String;
    /// The identifier of the case of the variant `variant` in a union's type.
    fn union_case_ident(&self, variant: &str) -> String;
    /// Why the case of the variant `variant` has no identifier in this
    /// backend's union, or `None`: a backend whose case is a member named as
    /// its variant (C11) refuses a variant spelled as a word its language
    /// reserves, which [`union_definition`] names before anything is declared.
    fn union_case_refused(&self, _variant: &str) -> Option<String> {
        None
    }
    /// The read of a union's tag under the key `tag`, `None` for a key this
    /// backend names no read by.
    fn union_tag_read(&self, tag: &str) -> Option<String>;
    /// The read of the record of the case of `variant` where a test proved it.
    fn union_case_read(&self, variant: &str) -> String;
    /// The read of the field `field` several cases share ([`SharedFieldDef`]).
    fn union_shared_read(&self, field: &str) -> String;
    /// The declaration of a union's type, its cases and its reads.
    fn union_def(&self, def: &UnionDef) -> String;
    /// A value of the union held in `ty`, whose tag is written under the key
    /// `tag`, in the case `case` (its identifier, [`Self::union_case_ident`])
    /// holding the record value `record`, or none for an empty case
    /// (docs/adr/0092, section 7 item 3: built only whole). A backend whose sum
    /// names its case by a constructor reads no `tag`; one whose union is the
    /// wire's own object (the Interpreter's) writes the case's declared name
    /// under it (section 2.1).
    fn union_value(&self, ty: &str, tag: &str, case: &str, record: Option<&str>) -> String;
    /// The reader of a value of a union at `value`, as `read` says it: its tag
    /// first, and then the case the tag names, by its arm.
    fn read_union(&self, value: &str, read: &UnionRead<'_>) -> String;
    /// The JSON of a value of a union held in `ty`: its tag under the key
    /// `tag` beside the fields of its case, by the arm of the case it is in,
    /// the case's record a reference bound to [`Self::write_binding`] at
    /// `held`'s depth.
    fn write_union(&self, held: &Held, ty: &str, tag: &str, arms: &[UnionWriteArm]) -> String;
    /// What follows a value of `union` to read its member `member` where it
    /// may be in the cases `left` (docs/adr/0092, section 6.1): its tag, or a
    /// field the cases left each declare. `Err` names a read this backend
    /// does not spell.
    fn union_member(
        &self,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<String, String>;
    /// The accessor of the place a read of a union (a case's record, a shared
    /// field) is written through, beside the read named `read`
    /// (docs/adr/0092, section 6.1 item 6).
    fn union_place_of(&self, read: &str) -> String;
    /// The place of the field `member` of `holder`, a value of `union`, where
    /// it may be in the cases `left` (docs/adr/0092, section 6.1 item 6): the
    /// field of the one case left, or a field the cases left share. `Err` for
    /// the tag, which is never written alone, and for a field this backend has
    /// no place of.
    fn union_member_place(
        &self,
        holder: &str,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<String, String>;
    /// How a value is written into the field `member` of `holder`, a value of
    /// `union`, where it may be in the cases `left` (docs/adr/0092, section
    /// 6.1 item 6): through the place of the field
    /// ([`Self::union_member_place`]) on a backend whose union is written in
    /// place, which is the default; a backend whose records are immutable
    /// values assigns the holder whole the next value of the union, the field
    /// replaced. `Err` as [`Self::union_member_place`]'s.
    fn union_member_write(
        &self,
        holder: &str,
        union: &ScopedUnion,
        left: &[&ScopedCase],
        member: &str,
    ) -> Result<UnionMemberWrite, String> {
        self.union_member_place(holder, union, left, member)
            .map(UnionMemberWrite::Place)
    }
}

/// How a field of a union value is written where its case is proven
/// (docs/adr/0092, section 6.1 item 6;
/// [`ComposedSpelling::union_member_write`]): the statement the target's
/// assignment makes of it.
pub enum UnionMemberWrite {
    /// The place of the field itself, which the value is assigned to.
    Place(String),
    /// The holder of the union, assigned whole the value `next` builds of the
    /// value written: the union in the case it is in, its record with that
    /// field replaced, as a backend whose records are immutable values writes
    /// a record's field.
    Holder { holder: String, next: UnionNext },
}

/// What builds the next value of a union from the value written into one of
/// its fields ([`UnionMemberWrite::Holder`]).
pub type UnionNext = Box<dyn Fn(&str) -> String>;

/// What a read of the member `member` of a value of `union` reads where the
/// value may be in the cases `left` (docs/adr/0092, section 6.1 item 2;
/// [`union_member_of`]), which each backend spells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnionMember<'u> {
    /// The tag, always readable.
    Tag,
    /// A field of the one case left, which declares it, read through that
    /// case's proven read.
    Case(&'u ScopedCase),
    /// A field every case left declares with one type, copied as it is read:
    /// on a machine's union through its one accessor over the cases
    /// ([`shared_plain_field`]), on a unit's by a test of the case over the
    /// cases left ([`unit_union_member_of`]).
    Shared,
}

/// The type the record of `case`, a case of `union`, declares `member` with,
/// if it declares it.
fn case_field<'u>(
    union: &'u ScopedUnion,
    case: &ScopedCase,
    member: &str,
) -> Option<&'u ValueType> {
    case.record
        .as_deref()
        .and_then(|record| union.scope.records.get(record))
        .and_then(|record| record.fields.iter().find(|(id, _)| id == member))
        .map(|(_, ty)| ty)
}

/// The cases `left`, each named in backquotes, for a sentence that says where
/// a read stands.
fn cases_named(left: &[&ScopedCase]) -> String {
    left.iter()
        .map(|case| format!("`{}`", case.variant.name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a read of `member` of a value of `union` that may be in the cases
/// `left` reads ([`UnionMember`]): its tag; the field of the one case left; or
/// a field the cases left share. `Err` for a field the cases left share whose
/// value is not copied as it is read, which no accessor answers yet, and for
/// one no case left declares, which the judge refused before
/// (`expression/union-read-unproven`).
pub fn union_member_of<'u>(
    union: &ScopedUnion,
    left: &[&'u ScopedCase],
    member: &str,
) -> Result<UnionMember<'u>, String> {
    if member == union.tag {
        return Ok(UnionMember::Tag);
    }
    let declares = |case: &ScopedCase| -> bool { case_field(union, case, member).is_some() };
    match left {
        [case] if declares(case) => Ok(UnionMember::Case(case)),
        _ if !left.is_empty()
            && left.iter().all(|case| declares(case))
            && shared_plain_field(union, member).is_some() =>
        {
            Ok(UnionMember::Shared)
        }
        _ => Err(format!(
            "`{member}` of `union:{}`, read where it may be in the cases {}, is a field those \
             cases share whose value is not copied as it is read, and a machine reads such a \
             field only where a test proves one case (docs/adr/0092, section 6.1)",
            union.name,
            cases_named(left)
        )),
    }
}

/// What a read of `member` of a value of `union` held in the type the union's
/// own unit declares reads, where the value may be in the cases `left`
/// ([`UnionMember`]; docs/adr/0092, section 6.1 item 2, and "Decided while
/// landing step 5" item 7): the read of an algorithm's parameter or local. Its
/// tag; the field of the one case left; or a field every case left declares
/// with one type, which the backend reads by a test of the case over the cases
/// left alone, so the unit needs no accessor of it and a case outside `left`
/// need not declare it alike, as a machine's one accessor needs
/// ([`union_member_of`]). A field is copied out as it is read, so `Err` for one
/// whose value is not ([`plain`]: a text, a byte string), for one no case left
/// declares, and for one the cases left declare with two types. One
/// classification for every backend that reads a unit's union.
pub fn unit_union_member_of<'u>(
    union: &ScopedUnion,
    left: &[&'u ScopedCase],
    member: &str,
) -> Result<UnionMember<'u>, String> {
    if member == union.tag {
        return Ok(UnionMember::Tag);
    }
    let refused = |why: &str| {
        format!(
            "`{member}` of `union:{}`, read where it may be in the cases {}, {why} \
             (docs/adr/0092, section 6.1)",
            union.name,
            cases_named(left)
        )
    };
    let mut types = left.iter().map(|case| case_field(union, case, member));
    let Some(Some(first)) = types.next() else {
        return Err(refused("is read where no case left declares it"));
    };
    if !types.all(|ty| ty == Some(first)) {
        return Err(refused("is not declared with one type by every case left"));
    }
    if !plain(first) {
        return Err(refused(
            "is a value an algorithm does not copy out of a union yet: a text or a byte string \
             of a case is read in a statechart",
        ));
    }
    Ok(match left {
        [case] => UnionMember::Case(case),
        _ => UnionMember::Shared,
    })
}

/// Whether a test of the case over the cases `left` of `union` needs an arm
/// for the others: it does where some case is not left, which the narrowing
/// proved the value is not in, and it must not where every case is left, since
/// a backend that holds its tests to every case warns of an arm none reaches.
pub(crate) fn unit_union_leaves_others(union: &ScopedUnion, left: &[&ScopedCase]) -> bool {
    left.len() < union.cases.len()
}

/// The sentence of the arm a test of the case over the cases `left` of `union`
/// takes for any other case, which the narrowing proved the value is not in
/// ([`unit_union_leaves_others`]): what the backend's statement that the arm is
/// never taken says.
pub(crate) fn unit_union_other_case(union: &ScopedUnion, left: &[&ScopedCase]) -> String {
    format!(
        "a value of {} read as one of its cases {} is in another case",
        union.name,
        left.iter()
            .map(|case| case.variant.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// One case of a union's declaration ([`UnionDef`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionCaseDef {
    /// The case's identifier in the union's type.
    pub ident: String,
    /// The variant's declared name.
    pub variant: String,
    /// The identifier of the variant in the tag's enum type ([`UnionDef::tag_ty`]).
    pub tag_ident: String,
    /// The type of the record the case holds, `None` for an empty case.
    pub record: Option<String>,
    /// The read of the case's record where a test proved it.
    pub proven: String,
}

/// A field two or more cases of a union declare with one type a value is
/// copied out as, read by one accessor over every case that declares it
/// (docs/adr/0092, section 6.1 item 2, open question 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFieldDef {
    pub field: String,
    pub accessor: String,
    pub ty: String,
    /// The identifier of each case that declares it.
    pub cases: Vec<String>,
}

/// A union's declaration in a machine (docs/adr/0092, section 7): its type,
/// its document's name, the read of its tag and the enum type it answers, each
/// case in the tag enum's order, and each field shared by several cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionDef {
    pub ty: String,
    pub name: String,
    pub tag_method: String,
    pub tag_ty: String,
    pub cases: Vec<UnionCaseDef>,
    pub shared: Vec<SharedFieldDef>,
}

/// What a union's reader reads ([`ComposedSpelling::read_union`]): the key of
/// its tag, the reader of the tag bound to [`ComposedSpelling::read_binding`],
/// the enum type it answers, the union's type, and one arm per case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionRead<'a> {
    pub tag: &'a str,
    pub tag_reader: String,
    pub tag_ty: &'a str,
    pub ty: String,
    pub arms: Vec<UnionReadArm>,
}

/// One arm of a union's reader: the identifier of the variant in the tag's
/// enum type, its declared name (what a backend that reads the tag against
/// the names its enum declares reads it by), the identifier of the case in the
/// union's type, and the reader of the case's record bound to
/// [`ComposedSpelling::read_binding`] (`None` for an empty case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionReadArm {
    pub tag_ident: String,
    pub variant: String,
    pub case_ident: String,
    pub record: Option<String>,
}

/// One arm of a union's writer: the identifier of the case in the union's
/// type, the variant's declared name its tag is written as, each field of
/// its record with the JSON of its value, and the type the machine holds the
/// record in, which a writer that binds the record by a pointer of its type
/// names (C11) (`None` for an empty case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionWriteArm {
    pub case_ident: String,
    pub variant: String,
    pub fields: Option<Vec<(String, String)>>,
    pub record_ty: Option<String>,
}

/// One case of a union whose machine's value is made from the value its own
/// unit declares ([`ComposedSpelling::unit_union`]): the variant's declared
/// name, which the unit names its case by, whether the case holds a record,
/// which the arm binds to [`ComposedSpelling::copy_binding`], and the machine's
/// value of the case, its record made from the one bound. `record_ty` is the
/// type the leaving value holds the case's record in, as
/// [`ComposedSpelling::unit_type`] names it, for a backend whose binding names
/// its type (C11); `None` for an empty case and where no type is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitUnionArm {
    pub variant: String,
    pub holds_record: bool,
    pub value: String,
    pub record_ty: Option<String>,
}

/// A part of a value as a record's unit declares it, which the machine's value
/// is made from ([`from_unit`]): its type, written in the scope `within`
/// names, with what names the types the unit holds it in, the statechart's
/// records and the document of each enum by the alias the machine holds it
/// by. What a backend that names the unit's own type of a part reads
/// ([`ComposedSpelling::unit_list`], [`ComposedSpelling::unit_optional`]).
#[derive(Clone, Copy)]
pub struct UnitPart<'u> {
    pub ty: &'u ValueType,
    pub within: Option<&'u str>,
    pub records: &'u dyn RecordEnv,
    pub documents: &'u BTreeMap<String, String>,
    /// Whether the part is a field of its record itself, which the unit
    /// spells as it spells every field of one entry where its type is one
    /// (a number, a `bool`, an enum, a bounded text or byte string, or an
    /// optional one of them), and as a composition otherwise
    /// ([`crate::forge::schema_unit_type`]); a part inside a field is a
    /// composition's.
    pub entry: bool,
}

/// The type `field` has in every case of `union` that declares it, where two
/// or more cases declare it, all with one type, and a value of it is copied as
/// it is read ([`plain`]): the fields a machine's union reads by one accessor
/// over the cases ([`SharedFieldDef`]). `None` for every other field.
pub fn shared_plain_field<'u>(union: &'u ScopedUnion, field: &str) -> Option<&'u ValueType> {
    let mut found: Option<&ValueType> = None;
    let mut declaring = 0usize;
    for case in &union.cases {
        let declared = case
            .record
            .as_deref()
            .and_then(|record| union.scope.records.get(record))
            .and_then(|record| record.fields.iter().find(|(id, _)| id == field));
        if let Some((_, ty)) = declared {
            match found {
                Some(held) if held != ty => return None,
                _ => found = Some(ty),
            }
            declaring += 1;
        }
    }
    found.filter(|ty| declaring >= 2 && plain(ty))
}

/// Whether a value of `ty` is copied as it is read, which a copy says
/// ([`ComposedSpelling::copy_whole`]).
pub fn plain(ty: &ValueType) -> bool {
    match ty {
        // A decimal is its coefficient, one integer.
        ValueType::Scalar(_) | ValueType::Decimal(_) => true,
        ValueType::Optional { elem } => {
            matches!(**elem, ValueType::Scalar(_) | ValueType::Decimal(_))
        }
        ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// A copy of a value into a place of the machine ([`copy_of`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    /// The copy, an expression of the place's own type ([`copier`]).
    pub value: String,
    /// The value copied, where the machine holds it in the very type it holds
    /// the place in and does not copy it as it reads it (a list,
    /// a text, a byte string, a record, a union, or one of them that may be
    /// absent): what a target that writes such a copy where the place stands
    /// reads, so the copy reuses the storage the place holds and is never built
    /// beside it (docs/adr/0175, D2). A target whose copies store a value held
    /// in either of two ways ([`ComposedSpelling::copy_stored`]) writes every one
    /// where the place stands. `None` for a value copied as it is read and for
    /// one whose parts are converted on the way.
    pub source: Option<Held>,
}

/// [`copier`] of `held` into a place of `to`, with the value a copy written
/// where the place stands reads ([`Copied::source`]): the one decision, by the
/// shape of the two types, of which copy a place may take where it stands.
#[allow(clippy::too_many_arguments)]
pub fn copy_of(
    from: &ValueType,
    from_within: Option<&str>,
    to: &ValueType,
    to_within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<Copied, String> {
    let value = copier(
        from,
        from_within,
        to,
        to_within,
        records,
        enums,
        spelling,
        held,
    )?;
    let in_place = !plain(from)
        && (stored(to, to_within, records, enums, spelling, held)?.is_some()
            || held_alike(from, from_within, to, to_within, records, enums, spelling)?);
    Ok(Copied {
        value,
        source: in_place.then(|| held.clone()),
    })
}

/// The copy of `held` into a place of `to`, written in the scope `to_within` names,
/// where the machine holds values of one type in more than one way
/// ([`ComposedSpelling::copy_stored`]); `None` in every other machine, and for a
/// value the language copies as it reads it.
fn stored(
    to: &ValueType,
    to_within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<Option<String>, String> {
    if plain(to) {
        return Ok(None);
    }
    let ty = machine_type(to, to_within, records, enums, spelling)?;
    Ok(spelling.copy_stored(&ty, held))
}

/// Whether the machine holds a value of `from`, written in the scope
/// `from_within` names, in the type it holds a place of `to` in, written in the
/// scope `to_within` names: a copy of one into the other is then the value as
/// it is ([`copier`]).
fn held_alike(
    from: &ValueType,
    from_within: Option<&str>,
    to: &ValueType,
    to_within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
) -> Result<bool, String> {
    Ok(machine_type(from, from_within, records, enums, spelling)?
        == machine_type(to, to_within, records, enums, spelling)?)
}

/// The copy of `held`, a value of `from` written in the scope `from_within`
/// names, into a place of `to` written in the scope `to_within` names, `from`
/// fitting `to` (docs/adr/0086, section 5.1, proven where the document was
/// read): the value as it is where the machine holds the two in one type, and
/// otherwise each part copied by the case of its constructor, a text into the
/// larger bound of the place. A copy that cannot fail, since the fit was
/// proven. `Err` names a pair of types the walk has no copy of.
#[allow(clippy::too_many_arguments)]
pub fn copier(
    from: &ValueType,
    from_within: Option<&str>,
    to: &ValueType,
    to_within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    if let Some(copy) = stored(to, to_within, records, enums, spelling, held)? {
        return Ok(copy);
    }
    if held_alike(from, from_within, to, to_within, records, enums, spelling)? {
        // A union and a record, and one that may be absent, are copied as a
        // union and a record are.
        let present = match from {
            ValueType::Optional { elem } => &**elem,
            other @ (ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. }) => other,
        };
        return Ok(match present {
            ValueType::Union { .. } => spelling.copy_union(held),
            ValueType::Record { .. } => spelling.copy_record(held),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => spelling.copy_whole(held, plain(from)),
        });
    }
    let element = Held::reference(spelling.copy_binding());
    // The type the place copied into holds a part in, which a backend whose
    // function literals name their types spells the copy of the part with.
    let typed = |to: &ValueType| machine_type(to, to_within, records, enums, spelling);
    let part = |from: &ValueType, to: &ValueType, held: &Held| {
        copier(
            from,
            from_within,
            to,
            to_within,
            records,
            enums,
            spelling,
            held,
        )
    };
    match (from, to) {
        // docs/adr/0149, D3: a regular expression is copied into a text's
        // place and into one of its own, never a text into a regular
        // expression's, which only its check makes.
        (ValueType::Text { .. } | ValueType::Regexp { .. }, ValueType::Text { max })
        | (ValueType::Regexp { .. }, ValueType::Regexp { max }) => {
            Ok(spelling.copy_text(max.max, held))
        }
        (ValueType::Bytes { .. }, ValueType::Bytes { max }) => {
            Ok(spelling.copy_bytes(max.max, held))
        }
        (ValueType::JsonObject(_), ValueType::JsonObject(object)) => spelling
            .copy_json_object(object, held)
            .ok_or_else(|| json_object_unspelled(to)),
        // docs/adr/0162, D5: a value held at fewer digits, its fit proven.
        (ValueType::Decimal(_), ValueType::Decimal(decimal)) => spelling
            .copy_decimal(*decimal, held)
            .ok_or_else(|| decimal_unspelled(to)),
        (ValueType::Optional { elem: from }, ValueType::Optional { elem: to }) => {
            Ok(spelling.copy_optional(held, &part(from, to, &element)?, &typed(to)?))
        }
        (from, ValueType::Optional { elem: to }) => {
            Ok(spelling.copy_present_into(&part(from, to, held)?, &typed(to)?))
        }
        (ValueType::List { elem: from, .. }, ValueType::List { elem: to_elem, .. }) => Ok(spelling
            .copy_list_into(
                held,
                &part(from, to_elem, &element)?,
                &typed(to_elem)?,
                &typed(to)?,
                held_alike(
                    from,
                    from_within,
                    to_elem,
                    to_within,
                    records,
                    enums,
                    spelling,
                )?,
            )),
        (from, to) => Err(format!(
            "`{from}` copied into a place of `{to}` has no copy that changes its type yet"
        )),
    }
}

/// The enum the machine holds as `alias`, or the sentence of one it does not.
fn machine_enum<'e>(
    enums: &'e BTreeMap<String, MachineEnum>,
    alias: &str,
) -> Result<&'e MachineEnum, String> {
    enums
        .get(alias)
        .ok_or_else(|| format!("`enum:{alias}` names an enum the machine holds no type for"))
}

/// `Ok` for the map or the set `ty` walked in the order its keys were put, the
/// one order [`ComposedSpelling::map_type`] names a type for, and the sentence
/// of the refusal of one whose type names a comparison (docs/adr/0207, D6),
/// which no record's field holds.
fn put_order(ty: &ValueType, order: &crate::forge::value_type::MapOrder) -> Result<(), String> {
    match order.comparison() {
        None => Ok(()),
        Some(_) => Err(crate::forge::value_type::record_map_order_unheld(
            &ty.to_string(),
        )),
    }
}

/// `Ok` for the map or the set `ty` of the hashed lookup, the one a record's
/// field holds, and the sentence of the refusal of one whose type names the
/// sorted lookup (docs/adr/0263, D6).
fn hashed_lookup(
    ty: &ValueType,
    lookup: crate::forge::value_type::MapLookup,
) -> Result<(), String> {
    match lookup {
        crate::forge::value_type::MapLookup::Hashed => Ok(()),
        crate::forge::value_type::MapLookup::Sorted => Err(
            crate::forge::value_type::record_map_lookup_unheld(&ty.to_string()),
        ),
    }
}

/// The type the machine holds a value of `ty` in, written in the scope
/// `within` names ([`RecordEnv::record`]).
pub fn machine_type(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
) -> Result<String, String> {
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            machine_enum(enums, &reference.alias)?.ty.clone()
        }
        ValueType::Scalar(scalar) => spelling.scalar_type(scalar),
        ValueType::Text { max } | ValueType::Regexp { max } => spelling.text_type(max.max),
        ValueType::Bytes { max } => spelling.bytes_type(max.max),
        ValueType::Optional { elem } => {
            spelling.optional_type(&machine_type(elem, within, records, enums, spelling)?)
        }
        ValueType::List { elem, max } => spelling.list_type(
            &machine_type(elem, within, records, enums, spelling)?,
            max.max,
        ),
        ValueType::Record { alias } => spelling.record_type(records.record(within, alias)?.alias),
        // docs/adr/0092, section 7: the machine's own sum, named by the
        // union's document, whichever alias names it.
        ValueType::Union { alias } => {
            spelling.union_type(&records.union(within, alias)?.union.name)
        }
        // docs/adr/0108, D13 item 2: a map or a set a record's field holds, in
        // the type the backend holds one in; a backend whose records hold none
        // yet refuses it by name (D10). The type is the one a map in the order
        // its keys were put is held in, so one whose type names a comparison
        // is refused by name (docs/adr/0207, D6), never held in a type of
        // another order.
        ValueType::Map {
            key,
            value,
            max,
            order,
            lookup,
        } => {
            put_order(ty, order)?;
            hashed_lookup(ty, *lookup)?;
            let key = machine_type(key, within, records, enums, spelling)?;
            let value = machine_type(value, within, records, enums, spelling)?;
            spelling
                .map_type(&key, Some(&value), max.max)
                .ok_or_else(|| crate::forge::value_type::map_unlowered(&ty.to_string()))?
        }
        ValueType::Set {
            key,
            max,
            order,
            lookup,
        } => {
            put_order(ty, order)?;
            hashed_lookup(ty, *lookup)?;
            let key = machine_type(key, within, records, enums, spelling)?;
            spelling
                .map_type(&key, None, max.max)
                .ok_or_else(|| crate::forge::value_type::map_unlowered(&ty.to_string()))?
        }
        ValueType::JsonObject(object) => spelling
            .json_object_type(object)
            .ok_or_else(|| json_object_unspelled(ty))?,
        ValueType::Decimal(decimal) => spelling
            .decimal_type(*decimal)
            .ok_or_else(|| decimal_unspelled(ty))?,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
    })
}

/// What a value of a type names from outside it, at any depth: the records,
/// each once, an inner one before the outer one that names it, and the enums.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Reached {
    /// The statechart's alias of each record.
    pub records: Vec<String>,
    /// The statechart's name of each enum.
    pub enums: std::collections::BTreeSet<String>,
    /// The key of each union ([`union_key`]), each once, after the records
    /// its cases hold.
    pub unions: Vec<String>,
}

/// Add to `reached` what a value of `ty`, written in the scope `within` names,
/// names at any depth.
pub fn held_records(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    reached: &mut Reached,
) -> Result<(), String> {
    match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            reached.enums.insert(reference.alias.clone());
        }
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::Decimal(_) => {}
        ValueType::Optional { elem } | ValueType::List { elem, .. } => {
            held_records(elem, within, records, reached)?;
        }
        ValueType::Record { alias } => {
            let held = records.record(within, alias)?;
            if reached.records.iter().any(|r| r == held.alias) {
                return Ok(());
            }
            for field in &held.schema.fields {
                held_records(&field.sce_type, Some(held.alias), records, reached)?;
            }
            // A record that holds itself is refused where its document is read
            // (docs/adr/0086, section 1.5), so the walk above ends; it is added
            // after its fields, so an inner record is declared first.
            if !reached.records.iter().any(|r| r == held.alias) {
                reached.records.push(held.alias.to_string());
            }
        }
        // docs/adr/0092, section 7: the union, its tag's enum, and the record
        // each case holds, which the machine's sum holds as the machine's
        // records; a union that holds itself is refused where its document is
        // read (section 1.1), so the walk ends.
        ValueType::Union { alias } => {
            let held = records.union(within, alias)?;
            if reached.unions.contains(&held.key) {
                return Ok(());
            }
            reached.enums.insert(held.tag_enum()?.to_string());
            for case in &held.union.cases {
                if let Some(record) = &case.record {
                    held_records(
                        &ValueType::Record {
                            alias: record.clone(),
                        },
                        Some(&held.key),
                        records,
                        reached,
                    )?;
                }
            }
            if !reached.unions.contains(&held.key) {
                reached.unions.push(held.key);
            }
        }
        // docs/adr/0108, D13 item 2: what the key and the value of a map a
        // record's field holds name, the key first. A backend whose records
        // hold no map refuses the field where it spells its type
        // ([`machine_type`]).
        ValueType::Map { key, value, .. } => {
            held_records(key, within, records, reached)?;
            held_records(value, within, records, reached)?;
        }
        ValueType::Set { key, .. } => {
            held_records(key, within, records, reached)?;
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
    }
    Ok(())
}

/// The first union a value of `ty`, written in the scope `within` names,
/// holds at any depth, through the lists, optional values and records that
/// hold it, as it is written (`union:Shape`); `None` for a type that holds
/// none. A record the statechart does not hold is passed over: the walk that
/// reads it refuses it in its own words. A lowering that holds no union asks
/// this before a walk could meet one (docs/adr/0092, section 7).
pub fn union_reached(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
) -> Option<ValueType> {
    fn walk<'r>(
        ty: &ValueType,
        within: Option<&str>,
        records: &'r dyn RecordEnv,
        seen: &mut std::collections::BTreeSet<&'r str>,
    ) -> Option<ValueType> {
        match ty {
            ValueType::Union { .. } => Some(ty.clone()),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::JsonObject(_)
            | ValueType::Decimal(_) => None,
            ValueType::Optional { elem } | ValueType::List { elem, .. } => {
                walk(elem, within, records, seen)
            }
            // The key first, then the value (docs/adr/0108, D1).
            ValueType::Map { key, value, .. } => {
                walk(key, within, records, seen).or_else(|| walk(value, within, records, seen))
            }
            ValueType::Set { key, .. } => walk(key, within, records, seen),
            // A member's tree is no union a machine holds (docs/adr/0164, D13).
            ValueType::Inductive { .. } => None,
            ValueType::Record { alias } => {
                let held = records.record(within, alias).ok()?;
                // Each record is walked once, so the walk ends whatever names
                // what.
                if !seen.insert(held.alias) {
                    return None;
                }
                held.schema
                    .fields
                    .iter()
                    .find_map(|field| walk(&field.sce_type, Some(held.alias), records, seen))
            }
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }
    walk(ty, within, records, &mut std::collections::BTreeSet::new())
}

/// The declaration of the union the walks name by `key` ([`union_key`]) in
/// the machine (docs/adr/0092, section 7): each case in its tag enum's order,
/// holding the machine's record of its case or nothing, the read of the tag
/// as the machine's enum, a proven read per case that holds a record, and an
/// accessor per field several cases share ([`shared_plain_field`]). `Err`
/// names a union the machine has no declaration of: a tag of an enum the
/// statechart does not import, a key the backend names no read by, a record
/// the statechart does not import, or two reads of one name.
pub fn union_definition(
    key: &str,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
) -> Result<UnionDef, String> {
    let held = records.union_of_key(key)?;
    let union = held.union;
    let tag = machine_enum(enums, held.tag_enum()?)?;
    let tag_method = spelling.union_tag_read(&union.tag).ok_or_else(|| {
        format!(
            "`union:{}`: the tag's key `{}` names no method its value can be read by",
            union.name, union.tag
        )
    })?;
    let mut methods = std::collections::BTreeSet::new();
    methods.insert(tag_method.clone());
    let mut cases = Vec::with_capacity(union.cases.len());
    let mut case_records: BTreeMap<String, &str> = BTreeMap::new();
    for case in &union.cases {
        let variant = case.variant.name.as_str();
        let (_, tag_ident) = tag
            .variants
            .iter()
            .find(|(declared, _)| declared == variant)
            .ok_or_else(|| {
                format!(
                    "`union:{}`: the machine's `{}` has no variant `{variant}`",
                    union.name, tag.ty
                )
            })?;
        if let Some(why) = spelling.union_case_refused(variant) {
            return Err(format!("`union:{}`: {why}", union.name));
        }
        // Two variants are two cases of the type: the enum that declares them
        // declares no two a backend's spelling of a case joins
        // (docs/adr/0213, D9).
        let ident = spelling.union_case_ident(variant);
        let record = match &case.record {
            None => None,
            Some(record) => {
                let held_record = records.record(Some(key), record)?;
                case_records.insert(variant.to_string(), held_record.alias);
                Some(spelling.record_type(held_record.alias))
            }
        };
        let proven = spelling.union_case_read(variant);
        if record.is_some() {
            for method in [proven.clone(), spelling.union_place_of(&proven)] {
                if !methods.insert(method.clone()) {
                    return Err(format!(
                        "`union:{}`: the case `{variant}` is read by `{method}`, which another \
                         read of the union is named too",
                        union.name
                    ));
                }
            }
        }
        cases.push(UnionCaseDef {
            ident,
            variant: variant.to_string(),
            tag_ident: tag_ident.clone(),
            record,
            proven,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut shared = Vec::new();
    for case in &union.cases {
        let Some(record) = case
            .record
            .as_deref()
            .and_then(|r| union.scope.records.get(r))
        else {
            continue;
        };
        for (field, ty) in &record.fields {
            if !seen.insert(field.clone()) || shared_plain_field(union, field).is_none() {
                continue;
            }
            let accessor = spelling.union_shared_read(field);
            for method in [accessor.clone(), spelling.union_place_of(&accessor)] {
                if !methods.insert(method.clone()) {
                    return Err(format!(
                        "`union:{}`: the field `{field}` several cases share is read by \
                         `{method}`, which another read of the union is named too",
                        union.name
                    ));
                }
            }
            let within = case_records.get(&case.variant.name).copied();
            shared.push(SharedFieldDef {
                field: field.clone(),
                accessor,
                ty: machine_type(ty, within, records, enums, spelling)?,
                cases: union
                    .cases
                    .iter()
                    .filter(|other| {
                        other
                            .record
                            .as_deref()
                            .and_then(|r| union.scope.records.get(r))
                            .is_some_and(|r| r.fields.iter().any(|(id, _)| id == field))
                    })
                    .map(|other| spelling.union_case_ident(&other.variant.name))
                    .collect(),
            });
        }
    }
    Ok(UnionDef {
        ty: spelling.union_type(&union.name),
        name: union.name.clone(),
        tag_method,
        tag_ty: tag.ty.clone(),
        cases,
        shared,
    })
}

/// The members of the record the statechart holds as `alias`, each field's id
/// with the type the machine holds it in, in the schema's order.
pub fn record_members(
    alias: &str,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
) -> Result<Vec<(String, String)>, String> {
    let held = records.record(None, alias)?;
    held.schema
        .fields
        .iter()
        .map(|field| {
            Ok((
                field.id.clone(),
                machine_type(&field.sce_type, Some(held.alias), records, enums, spelling)?,
            ))
        })
        .collect()
}

/// What a value of the record the statechart holds as `alias` runs over its
/// fields where it is made ([`ComposedSpelling::field_checks`]), in the
/// schema's order: what holds a host's value to its type (docs/adr/0086,
/// section 5.4).
pub fn record_checks(
    alias: &str,
    records: &dyn RecordEnv,
    spelling: &dyn ComposedSpelling,
) -> Result<Vec<String>, String> {
    let held = records.record(None, alias)?;
    let fields: Vec<(&str, &ValueType)> = held
        .schema
        .fields
        .iter()
        .map(|field| (field.id.as_str(), &field.sce_type))
        .collect();
    Ok(spelling.field_checks(&fields))
}

/// The reader of a value of `ty` at `value`, written in the scope `within`
/// names: one call of the runtime per constructor, the reader of each part
/// inside the call of the part that holds it.
pub fn reader(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    value: &str,
) -> Result<String, String> {
    reader_in(ty, None, within, records, enums, spelling, value)
}

/// [`reader`] of a value in a place whose references to blobs, where `ty` names
/// the record of one, name one of at most `blob` bytes (docs/adr/0153, D7).
fn reader_in(
    ty: &ValueType,
    blob: Option<u32>,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    value: &str,
) -> Result<String, String> {
    let bound = spelling.read_binding();
    // The type the machine holds a part in, which a backend whose function
    // literals name their types spells the reader of the part with.
    let typed = |part: &ValueType| machine_type(part, within, records, enums, spelling);
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            spelling.read_enum(machine_enum(enums, &reference.alias)?, value)
        }
        ValueType::Scalar(scalar) => spelling.read_scalar(scalar, value),
        ValueType::Text { max } => spelling.read_text(max.max, value),
        ValueType::Regexp { max } => spelling.read_regexp(
            max.max,
            crate::forge::regexp_literal::nfa_state_bound(),
            value,
        ),
        ValueType::Bytes { max } => spelling.read_bytes(max.max, value),
        ValueType::JsonObject(object) => spelling
            .read_json_object(object, value)
            .ok_or_else(|| json_object_unspelled(ty))?,
        ValueType::Optional { elem } => spelling.read_optional(
            value,
            &reader_in(elem, blob, within, records, enums, spelling, bound)?,
            &typed(elem)?,
        ),
        ValueType::List { elem, max } => spelling.read_list(
            value,
            max.min,
            max.max,
            &reader_in(elem, blob, within, records, enums, spelling, bound)?,
            &typed(elem)?,
        ),
        ValueType::Decimal(decimal) => spelling
            .read_decimal(*decimal, value)
            .ok_or_else(|| decimal_unspelled(ty))?,
        // docs/adr/0108, D7: a map has no wire form, so no payload holds one.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
        ValueType::Record { alias } => {
            let held = records.record(within, alias)?;
            let mut fields = field_readers(held, records, enums, spelling)?;
            if let Some(max) = blob {
                for (id, read) in &mut fields {
                    if id == "size" {
                        *read = spelling.read_blob_size(max, bound).ok_or_else(|| {
                            format!("`{ty}`: a reference to a blob is held by no such backend")
                        })?;
                    }
                }
            }
            spelling.read_record(
                value,
                crate::forge::schema_revision::composed_defaults_wire(held.schema).as_deref(),
                &spelling.record_type(held.alias),
                &fields,
            )
        }
        // docs/adr/0092, section 4: the tag first, by its enum's reader, and
        // then the record of the case it names, from the same object.
        ValueType::Union { alias } => {
            let held = records.union(within, alias)?;
            let tag = machine_enum(enums, held.tag_enum()?)?;
            let ty = spelling.union_type(&held.union.name);
            let mut arms = Vec::with_capacity(held.union.cases.len());
            for case in &held.union.cases {
                let variant = case.variant.name.as_str();
                let (_, tag_ident) = tag
                    .variants
                    .iter()
                    .find(|(declared, _)| declared == variant)
                    .ok_or_else(|| {
                        format!(
                            "`union:{}`: the machine's `{}` has no variant `{variant}`",
                            held.union.name, tag.ty
                        )
                    })?;
                let record = match &case.record {
                    None => None,
                    Some(record) => Some(reader(
                        &ValueType::Record {
                            alias: record.clone(),
                        },
                        Some(&held.key),
                        records,
                        enums,
                        spelling,
                        bound,
                    )?),
                };
                arms.push(UnionReadArm {
                    tag_ident: tag_ident.clone(),
                    variant: variant.to_string(),
                    case_ident: spelling.union_case_ident(variant),
                    record,
                });
            }
            spelling.read_union(
                value,
                &UnionRead {
                    tag: &held.union.tag,
                    tag_reader: spelling.read_enum(tag, bound),
                    tag_ty: &tag.ty,
                    ty,
                    arms,
                },
            )
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    })
}

/// Each field of the record `held` with the reader of its value bound to the
/// spelling's [`ComposedSpelling::read_binding`]: what a record's reader reads,
/// and what an event's whole payload, a record of its schema, is lifted by.
pub fn field_readers(
    held: HeldRecord<'_>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
) -> Result<Vec<(String, String)>, String> {
    held.schema
        .fields
        .iter()
        .map(|field| {
            // Of the fields that hold a record, one that names a blob alone
            // states a bound in bytes, which its schema's reader held it to.
            let blob = match &field.sce_type {
                ValueType::Record { .. } | ValueType::List { .. } | ValueType::Optional { .. } => {
                    field.max_size
                }
                _ => None,
            };
            Ok((
                field.id.clone(),
                reader_in(
                    &field.sce_type,
                    blob,
                    Some(held.alias),
                    records,
                    enums,
                    spelling,
                    spelling.read_binding(),
                )?,
            ))
        })
        .collect()
}

/// The JSON a value of `ty` held at `held` is spelled as, written in the scope
/// `within` names: one call of the runtime's writers per constructor. An
/// element or a present value of it, and the record of its case, are bound one
/// binding deeper than `held` ([`Held::bound_to`]), and a field is spelled
/// inside the bindings its record is ([`Held::part`]).
pub fn writer(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    let bound = held.bound_to(spelling.write_binding(held.depth));
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            spelling.write_enum_of(&reference.alias, held)
        }
        ValueType::Scalar(scalar) => spelling.write_scalar(scalar, held),
        ValueType::Text { .. } => spelling.write_text(held),
        ValueType::Regexp { max } => spelling.write_regexp(
            max.max,
            crate::forge::regexp_literal::nfa_state_bound(),
            held,
        ),
        ValueType::Bytes { .. } => spelling.write_bytes(held),
        ValueType::JsonObject(_) => spelling
            .write_json_object(held)
            .ok_or_else(|| json_object_unspelled(ty))?,
        ValueType::Optional { elem } => spelling.write_optional(
            held,
            &part_writer(elem, within, records, spelling, &bound)?,
            spelling.written_type(elem, within, records)?.as_deref(),
        ),
        ValueType::List { elem, .. } => spelling.write_list(
            held,
            &part_writer(elem, within, records, spelling, &bound)?,
            spelling.written_type(elem, within, records)?.as_deref(),
        ),
        ValueType::Decimal(_) => spelling
            .write_decimal(held)
            .ok_or_else(|| decimal_unspelled(ty))?,
        // docs/adr/0108, D7: a map has no wire form, so no payload holds one.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            return Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => {
            return Err(crate::forge::value_type::inductive_unlowered(
                &ty.to_string(),
            ))
        }
        ValueType::Record { alias } => {
            let record = records.record(within, alias)?;
            match spelling.write_record_of(record, records, held)? {
                Some(written) => written,
                None => spelling.write_record(&field_writers(record, records, spelling, held)?),
            }
        }
        // docs/adr/0092, section 2.1: the tag beside the fields of the case
        // the value is in, each field of the case's record read through the
        // reference its arm binds.
        ValueType::Union { alias } => {
            let union = records.union(within, alias)?;
            let ty = spelling.union_type(&union.union.name);
            let mut arms = Vec::with_capacity(union.union.cases.len());
            for case in &union.union.cases {
                let (fields, record_ty) = match &case.record {
                    None => (None, None),
                    Some(record) => {
                        let held_record = records.record(Some(&union.key), record)?;
                        (
                            Some(field_writers(held_record, records, spelling, &bound)?),
                            Some(spelling.record_type(held_record.alias)),
                        )
                    }
                };
                arms.push(UnionWriteArm {
                    case_ident: spelling.union_case_ident(&case.variant.name),
                    variant: case.variant.name.clone(),
                    fields,
                    record_ty,
                });
            }
            spelling.write_union(held, &ty, &union.union.tag, &arms)
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    })
}

/// The writer of `elem`, an element or a present value bound to `bound`, as the
/// writer of the value that holds it is handed it: the function value of a
/// backend that has one ([`ComposedSpelling::writer_function`]), and otherwise
/// what the part bound there is spelled as ([`writer`]).
fn part_writer(
    elem: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    spelling: &dyn ComposedSpelling,
    bound: &Held,
) -> Result<String, String> {
    match spelling.writer_function(elem, within, records)? {
        Some(write) => Ok(write),
        None => writer(elem, within, records, spelling, bound),
    }
}

/// Add to `defs` each declaration of `more` it does not hold yet: the functions
/// a statement's walk named and the ones another named are declared once
/// ([`ComposedSpelling::take_codecs`]).
pub fn declare_once(defs: &mut Vec<String>, more: impl IntoIterator<Item = String>) {
    for def in more {
        if !defs.contains(&def) {
            defs.push(def);
        }
    }
}

/// Each field of the record `record`, held at `held`, with the JSON of its
/// value: what a record's writer writes, and what an event's whole payload is
/// written as.
pub fn field_writers(
    record: HeldRecord<'_>,
    records: &dyn RecordEnv,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<Vec<(String, String)>, String> {
    record
        .schema
        .fields
        .iter()
        .map(|field| {
            let place = held.part(spelling.write_field(held, &field.id));
            Ok((
                field.id.clone(),
                writer(
                    &field.sce_type,
                    Some(record.alias),
                    records,
                    spelling,
                    &place,
                )?,
            ))
        })
        .collect()
}

/// Whether a value of `ty` names a record, an enum or a union at any depth:
/// the types a unit and a machine each declare of their own, which
/// [`from_unit`] makes case by case.
fn names_a_declared_type(ty: &ValueType) -> bool {
    match ty {
        ValueType::Scalar(SceType::Enum(_))
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Inductive { .. } => true,
        ValueType::Optional { elem } | ValueType::List { elem, .. } => names_a_declared_type(elem),
        ValueType::Map { key, value, .. } => {
            names_a_declared_type(key) || names_a_declared_type(value)
        }
        ValueType::Set { key, .. } => names_a_declared_type(key),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::Decimal(_) => false,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The refusal of the JSON object of no schema `ty` by a spelling that holds
/// none, by the one sentence every lane refuses the type with.
fn json_object_unspelled(ty: &ValueType) -> String {
    crate::forge::value_type::json_object_unserved(&ty.to_string(), "this lowering")
}

/// The refusal of the decimal `ty` by a spelling that holds none, by the one
/// sentence every lane refuses the type with.
fn decimal_unspelled(ty: &ValueType) -> String {
    crate::forge::value_type::decimal_unserved(&ty.to_string(), "this lowering")
}

/// The sentence of `what`, a part of a value the backend makes no machine's
/// value of from the value its unit declares ([`from_unit`]).
fn unmade(what: &str) -> String {
    format!("{what} has no machine's value made from its unit's on this backend")
}

/// The machine's value of `ty`, written in the scope `within` names, made from
/// `held`, the same value as the units of its types declare it: a record as
/// its event schema's unit, an enum as its enum document's, a union as its
/// union document's (docs/SCE_TEST_PROFILE.md §12.3: the message a test
/// component's receive branch takes, which its template's unit matched). Each
/// record, enum and union is made case by case at any depth, the parts of a
/// list and of a present value through the map of them from the unit's
/// ([`ComposedSpelling::unit_list`], [`ComposedSpelling::unit_optional`]);
/// a value that names none of them is one type in the unit and the machine
/// ([`ComposedSpelling::unit_field`]) and is copied whole, but a byte string
/// that is one entry of a record, which the record's own walk makes
/// ([`field_from_unit`]), and a list or a value that may be absent the
/// backend's unit holds in a type of its own, which is made part by part
/// ([`ComposedSpelling::unit_made_by_parts`]). `documents` is the
/// name of the document of each enum, by the alias the machine holds it by,
/// which the enum's unit is named by. `Err` names a part the backend makes no
/// value of. A `<sce:lift codec>` makes the machine's value of the text read
/// by it, as the codec's unit declares it (docs/adr/0208).
pub fn from_unit(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    documents: &BTreeMap<String, String>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    let unit = UnitPart {
        ty,
        within,
        records,
        documents,
        entry: false,
    };
    part_from_unit(&unit, enums, spelling, held)
}

/// [`from_unit`] of the part `unit` names, which says whether the part is one
/// entry of a record ([`UnitPart::entry`]); no part inside it is.
fn part_from_unit(
    unit: &UnitPart<'_>,
    enums: &BTreeMap<String, MachineEnum>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    let UnitPart {
        ty,
        within,
        records,
        documents,
        ..
    } = *unit;
    let element = Held::reference(spelling.copy_binding());
    // The type the machine holds a part in, which a backend whose function
    // literals name their types spells the copy of the part with.
    let typed = |part: &ValueType| machine_type(part, within, records, enums, spelling);
    let part = |part: &ValueType, held: &Held| {
        from_unit(part, within, records, enums, documents, spelling, held)
    };
    match ty {
        ValueType::Optional { elem }
            if names_a_declared_type(elem) || spelling.unit_made_by_parts(unit) =>
        {
            spelling
                .unit_optional(held, unit, &part(elem, &element)?, &typed(elem)?)
                .ok_or_else(|| unmade(&format!("`{ty}`")))
        }
        ValueType::List { elem, .. }
            if names_a_declared_type(elem) || spelling.unit_made_by_parts(unit) =>
        {
            spelling
                .unit_list(
                    held,
                    unit,
                    &part(elem, &element)?,
                    &typed(elem)?,
                    &typed(ty)?,
                )
                .ok_or_else(|| unmade(&format!("`{ty}`")))
        }
        ValueType::Scalar(SceType::Enum(reference)) => {
            let machine = machine_enum(enums, &reference.alias)?;
            let document = documents.get(&reference.alias).ok_or_else(|| {
                format!(
                    "`enum:{}` names an enum whose document the machine does not hold",
                    reference.alias
                )
            })?;
            spelling
                .unit_enum(machine, document, held)
                .ok_or_else(|| unmade(&format!("`enum:{}`", reference.alias)))
        }
        ValueType::Record { alias } => {
            let record = records.record(within, alias)?;
            let fields = fields_from_unit(record, records, enums, documents, spelling, held)?;
            spelling
                .record_of(&spelling.record_type(record.alias), &fields)
                .ok_or_else(|| unmade(&format!("`record:{alias}`")))
        }
        // docs/adr/0092, section 7: the machine's own sum, its case the one of
        // the same variant, holding the record made from the unit's case's.
        ValueType::Union { alias } => {
            let union = records.union(within, alias)?;
            let ty = spelling.union_type(&union.union.name);
            let mut arms = Vec::with_capacity(union.union.cases.len());
            for case in &union.union.cases {
                let record = match &case.record {
                    None => None,
                    Some(record) => Some(from_unit(
                        &ValueType::Record {
                            alias: record.clone(),
                        },
                        Some(&union.key),
                        records,
                        enums,
                        documents,
                        spelling,
                        &element,
                    )?),
                };
                let record_ty = case.record.as_ref().and_then(|record| {
                    spelling.unit_type(&UnitPart {
                        ty: &ValueType::Record {
                            alias: record.clone(),
                        },
                        within: Some(&union.key),
                        records,
                        documents,
                        entry: false,
                    })
                });
                arms.push(UnitUnionArm {
                    variant: case.variant.name.clone(),
                    holds_record: record.is_some(),
                    record_ty,
                    value: spelling.union_value(
                        &ty,
                        &union.union.tag,
                        &spelling.union_case_ident(&case.variant.name),
                        record.as_deref(),
                    ),
                });
            }
            spelling
                .unit_union(held, union.union, &arms)
                .ok_or_else(|| unmade(&format!("`union:{alias}`")))
        }
        // One type in the unit and the machine, on a backend that serves it.
        ValueType::Decimal(decimal) => spelling
            .decimal_type(*decimal)
            .and_then(|_| spelling.unit_whole(held, ty))
            .ok_or_else(|| decimal_unspelled(ty)),
        // docs/adr/0108, D7: no unit holds a map, which has no wire form.
        ValueType::Map { .. } | ValueType::Set { .. } => {
            Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet.
        ValueType::Inductive { .. } => Err(crate::forge::value_type::inductive_unlowered(
            &ty.to_string(),
        )),
        // A number, a truth value, a text, a byte string, and a list or a
        // value that may be absent of them: one type in the unit and the
        // machine.
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::Optional { .. }
        | ValueType::List { .. } => spelling
            .unit_whole(held, ty)
            .ok_or_else(|| unmade(&format!("`{ty}`"))),
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// Each field of the record `record` with the machine's value of it, made from
/// `held`, a value of the record as its event schema's unit declares it
/// ([`from_unit`]), in the schema's order: what the machine's record is made
/// of, and what the payload a test component's receive branch binds its
/// message as is (docs/SCE_TEST_PROFILE.md §12.3). `documents` as
/// [`from_unit`]'s.
pub fn fields_from_unit(
    record: HeldRecord<'_>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    documents: &BTreeMap<String, String>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<Vec<(String, String)>, String> {
    record
        .schema
        .fields
        .iter()
        .map(|field| {
            let read = spelling.unit_field(held, &field.id).ok_or_else(|| {
                unmade(&format!(
                    "the field `{}` of `record:{}`",
                    field.id, record.alias
                ))
            })?;
            Ok((
                field.id.clone(),
                field_from_unit(
                    &field.sce_type,
                    Some(record.alias),
                    records,
                    enums,
                    documents,
                    spelling,
                    &Held::place(read),
                )?,
            ))
        })
        .collect()
}

/// The machine's value of `held`, a field of `ty` of a record as the record's
/// unit declares it, written in the scope `within` names: a byte string that
/// is one entry of the record, or the present value of one that may be absent,
/// as the unit holds every entry ([`ComposedSpelling::unit_entry_bytes`]), and
/// any other value by [`from_unit`]. `documents` as [`from_unit`]'s.
fn field_from_unit(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    documents: &BTreeMap<String, String>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    let field = UnitPart {
        ty,
        within,
        records,
        documents,
        entry: true,
    };
    match ty {
        ValueType::Bytes { max } => Ok(spelling.unit_entry_bytes(max.max, held)),
        ValueType::Optional { elem } => match &**elem {
            ValueType::Bytes { max } => spelling
                .unit_optional_entry_bytes(
                    max.max,
                    held,
                    &machine_type(elem, within, records, enums, spelling)?,
                )
                .ok_or_else(|| unmade(&format!("`{ty}`"))),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => part_from_unit(&field, enums, spelling, held),
        },
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => part_from_unit(&field, enums, spelling, held),
    }
}

/// The value of `ty`, written in the scope `within` names, as the units of its
/// types declare it, made from `held`, the machine's value of it: [`from_unit`]
/// the other way, for a value the machine hands a function of a unit (a row of a
/// table of a view, which the view's circuit takes in the type the row's unit
/// declares; docs/adr/0151, D9). A record and an enum are made case by case at
/// any depth, the parts of a list and of a present value through the map of
/// them, and a value that names none of them is copied whole. `documents` as
/// [`from_unit`]'s. `Err` names a part no unit's value is made of: a union,
/// which nothing hands a unit yet, a map and a set, and any part on a backend
/// that makes none.
pub fn into_unit(
    ty: &ValueType,
    within: Option<&str>,
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    documents: &BTreeMap<String, String>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<String, String> {
    let unmade = || format!("`{ty}` has no unit's value made from the machine's on this backend");
    let element = Held::reference(spelling.copy_binding());
    let part =
        |part: &ValueType| into_unit(part, within, records, enums, documents, spelling, &element);
    match ty {
        ValueType::Optional { elem } if names_a_declared_type(elem) => spelling
            .unit_optional_of(held, &part(elem)?)
            .ok_or_else(unmade),
        ValueType::List { elem, .. } if names_a_declared_type(elem) => {
            spelling.unit_list_of(held, &part(elem)?).ok_or_else(unmade)
        }
        ValueType::Scalar(SceType::Enum(reference)) => {
            let document = documents.get(&reference.alias).ok_or_else(|| {
                format!(
                    "`enum:{}` names an enum whose document the machine does not hold",
                    reference.alias
                )
            })?;
            spelling
                .unit_enum_of(machine_enum(enums, &reference.alias)?, document, held)
                .ok_or_else(unmade)
        }
        ValueType::Record { alias } => {
            let record = records.record(within, alias)?;
            let fields = record
                .schema
                .fields
                .iter()
                .map(|field| {
                    Ok((
                        field.id.clone(),
                        into_unit(
                            &field.sce_type,
                            Some(record.alias),
                            records,
                            enums,
                            documents,
                            spelling,
                            &Held::place(spelling.write_field(held, &field.id)),
                        )?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            spelling
                .unit_record_of(record.schema, &fields)
                .ok_or_else(unmade)
        }
        ValueType::Union { .. } => Err(unmade()),
        ValueType::Decimal(decimal) => spelling
            .decimal_type(*decimal)
            .map(|_| spelling.copy_whole(held, true))
            .ok_or_else(|| decimal_unspelled(ty)),
        ValueType::Map { .. } | ValueType::Set { .. } => {
            Err(crate::forge::value_type::map_unlowered(&ty.to_string()))
        }
        ValueType::Inductive { .. } => Err(crate::forge::value_type::inductive_unlowered(
            &ty.to_string(),
        )),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::Optional { .. }
        | ValueType::List { .. } => Ok(spelling.copy_whole(held, plain(ty))),
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// One step of a path into a value as the units of its types declare it
/// ([`part_at_unit_path`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitStep<'p> {
    /// `.name`: the field of a record, or the case of a union, which a path
    /// names by one form, as TTCN-3's field reference does.
    Named(&'p str),
    /// `[n]`: the element at the index `n` of a list.
    Element(u32),
}

/// The part a path reaches in a value as the units of its types declare it
/// ([`part_at_unit_path`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitPathPart {
    /// The machine's value of the part.
    pub value: String,
    /// The part's type, the only one of the message's the value crosses into.
    pub ty: ValueType,
    /// The record or union whose document `ty` is written in.
    pub within: Option<String>,
}

/// The machine's value of the part `path` reaches in `held`, a value of `ty`,
/// written in the scope `within` names, as the units of its types declare it
/// (a record as its event schema's unit, a union as its own): each field read as
/// [`fields_from_unit`] reads it ([`ComposedSpelling::unit_field`]), each
/// element by [`ComposedSpelling::unit_element`] and each case by its proven
/// read ([`ComposedSpelling::unit_case`]), and the part reached made as
/// [`from_unit`] makes it, a field of a record as [`fields_from_unit`] makes
/// one. What a test component's value redirect stores
/// (docs/SCE_TEST_PROFILE.md §11.5): the template the message matched proved
/// each case the path names and each index inside its list, so no read here
/// tests either. `Err` names a step the type does not hold, a value that may
/// be absent on the way, which no proof reaches into, and a part the backend
/// makes no value of.
#[allow(clippy::too_many_arguments)]
pub fn part_at_unit_path(
    ty: &ValueType,
    within: Option<&str>,
    path: &[UnitStep<'_>],
    records: &dyn RecordEnv,
    enums: &BTreeMap<String, MachineEnum>,
    documents: &BTreeMap<String, String>,
    spelling: &dyn ComposedSpelling,
    held: &Held,
) -> Result<UnitPathPart, String> {
    let unread = |what: &str| unmade(&format!("the read of {what} of a path"));
    let mut ty = ty.clone();
    let mut within = within.map(str::to_string);
    let mut at = held.clone();
    // Whether the part reached is a field of a record, which a record's unit
    // holds as one entry ([`field_from_unit`]).
    let mut entry = false;
    for step in path {
        let (next, next_within, read, is_field) = match (step, &ty) {
            (UnitStep::Named(name), ValueType::Record { alias }) => {
                let held_record = records.record(within.as_deref(), alias)?;
                let field = held_record
                    .schema
                    .fields
                    .iter()
                    .find(|field| field.id == *name)
                    .ok_or_else(|| format!("`record:{alias}` holds no field `{name}`"))?;
                let read = spelling
                    .unit_field(&at, name)
                    .ok_or_else(|| unread(&format!("the field `{name}`")))?;
                (
                    field.sce_type.clone(),
                    Some(held_record.alias.to_string()),
                    read,
                    true,
                )
            }
            (UnitStep::Named(name), ValueType::Union { alias }) => {
                let union = records.union(within.as_deref(), alias)?;
                let case = union
                    .union
                    .cases
                    .iter()
                    .find(|case| case.variant.name == *name)
                    .ok_or_else(|| format!("`union:{alias}` has no case `{name}`"))?;
                let record = case.record.clone().ok_or_else(|| {
                    format!("the case `{name}` of `union:{alias}` holds no record to read")
                })?;
                let read = spelling
                    .unit_case(&at, name)
                    .ok_or_else(|| unread(&format!("the case `{name}`")))?;
                (
                    ValueType::Record { alias: record },
                    Some(union.key.clone()),
                    read,
                    false,
                )
            }
            (UnitStep::Element(index), ValueType::List { elem, .. }) => {
                let read = spelling
                    .unit_element(&at, *index)
                    .ok_or_else(|| unread(&format!("the element {index}")))?;
                ((**elem).clone(), within.clone(), read, false)
            }
            (UnitStep::Named(name), _) => {
                return Err(format!("`{ty}` is no record or union to read `{name}` of"));
            }
            (UnitStep::Element(index), _) => {
                return Err(format!("`{ty}` is no list to read the element {index} of"));
            }
        };
        if matches!(next, ValueType::Optional { .. }) {
            return Err(format!(
                "`{next}` may be absent, and a path reads no part of a value no test proved \
                 present"
            ));
        }
        ty = next;
        within = next_within;
        at = at.part(read);
        entry = is_field;
    }
    let make = if entry { field_from_unit } else { from_unit };
    let value = make(
        &ty,
        within.as_deref(),
        records,
        enums,
        documents,
        spelling,
        &at,
    )?;
    Ok(UnitPathPart { value, ty, within })
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    /// docs/adr/0086, section 5.1: the enum a record's field holds is named by
    /// the statechart's alias of that document, and where the statechart
    /// imports only another document of the same name and values, by the name
    /// made for the field's own document (docs/adr/0054), never by the alias
    /// of the namesake. Turns red if `StatechartRecords::enum_name` reads the
    /// enums the machine holds, which carry no identity, before the
    /// statechart's own aliases.
    #[test]
    fn a_fields_enum_is_named_by_its_document_and_not_by_a_namesake() {
        use crate::forge::value_type::{ScopedEnum, ScopedRecord, ScopedVariant};
        let level_of = |identity: &str| ScopedEnum {
            identity: identity.to_string(),
            name: "level".to_string(),
            variants: vec![ScopedVariant {
                name: "low".to_string(),
                value: 0,
            }],
            underlying: SceType::Uint8,
            strict: true,
        };
        let mut order = ScopedRecord {
            identity: "/a/order.scxml".to_string(),
            name: "order".to_string(),
            ..ScopedRecord::default()
        };
        order
            .scope
            .enums
            .insert("Level".to_string(), level_of("/a/level.scxml"));
        let mut scope = TypeScope::default();
        scope
            .enums
            .insert("Level".to_string(), level_of("/b/level.scxml"));
        scope.records.insert("Order".to_string(), order);
        let mut records = StatechartRecords {
            scope,
            records: BTreeMap::new(),
            enums: BTreeMap::from([
                ("Level".to_string(), level_of("")),
                ("level_2".to_string(), level_of("")),
            ]),
            unions: BTreeMap::new(),
        };
        assert_eq!(
            records.enum_name("Order", "Level"),
            Ok("level_2".to_string())
        );
        records
            .scope
            .enums
            .insert("Mine".to_string(), level_of("/a/level.scxml"));
        assert_eq!(records.enum_name("Order", "Level"), Ok("Mine".to_string()));
    }

    #[test]
    fn each_record_is_reached_once_an_inner_one_first() {
        let held = held();
        let mut reached = Reached::default();
        held_records(&ty("record:Batch"), None, &held, &mut reached).expect("reached");
        held_records(&ty("list<record:Item>[2]"), None, &held, &mut reached).expect("reached");
        assert_eq!(
            reached.records,
            vec!["Item".to_string(), "Batch".to_string()]
        );
        assert_eq!(reached.enums.into_iter().collect::<Vec<_>>(), vec!["Level"]);
    }

    /// docs/adr/0108, D13 item 2: a map or a set a record's field holds names
    /// what its key and its value name, the key first, and is held in the type
    /// the backend spells for it; a backend whose records hold none refuses it
    /// by name where it spells the type.
    #[test]
    fn a_map_names_what_its_key_and_its_value_name_and_is_refused_where_none_is_spelled() {
        let held = held();
        let enums = enums();
        let mut reached = Reached::default();
        held_records(
            &ty("map<enum:Level, record:Item>[2]"),
            None,
            &held,
            &mut reached,
        )
        .expect("reached");
        held_records(&ty("set<uint8>[2]"), None, &held, &mut reached).expect("reached");
        assert_eq!(reached.records, vec!["Item".to_string()]);
        assert_eq!(reached.enums.into_iter().collect::<Vec<_>>(), vec!["Level"]);
        // Kotlin spells no map of a record's field yet; Rust and C11 do, each
        // asked beside its own spelling.
        let kotlin = KotlinComposed {
            machine: "M",
            carrier: KotlinCarrier::Json,
        };
        for refused in ["map<uint8, uint16>[2]", "set<uint8>[2]"] {
            assert_eq!(
                machine_type(&ty(refused), None, &held, &enums, &kotlin),
                Err(crate::forge::value_type::map_unlowered(refused))
            );
        }
    }

    /// docs/adr/0207, D6: a map or a set a record's field holds is held in the
    /// type of the order its keys were put, so one whose type names a
    /// comparison is refused by name by a backend that spells a map's type, at
    /// any depth of the field's type; read as a variable of the statechart
    /// would write it, the type keeps the order it names.
    #[test]
    fn a_fields_map_that_names_an_order_is_refused_by_name_and_keeps_its_order() {
        let held = held();
        let enums = enums();
        let rust = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        let typed = |text: &str| machine_type(&ty(text), None, &held, &enums, &rust);
        let (key, value) = (
            typed("uint8").expect("a key"),
            typed("uint16").expect("a value"),
        );
        assert_eq!(
            typed("map<uint8, uint16>[2]"),
            Ok(rust
                .map_type(&key, Some(&value), 2)
                .expect("Rust spells a record's map"))
        );
        for (refused, ordered) in [
            (
                "map<uint8, uint16, order:Before>[2]",
                "map<uint8, uint16, order:Before>[2]",
            ),
            ("set<uint8, order:Before>[2]", "set<uint8, order:Before>[2]"),
            (
                "map<uint8, set<uint16, order:Before>[2]>[2]",
                "set<uint16, order:Before>[2]",
            ),
        ] {
            assert_eq!(
                typed(refused),
                Err(crate::forge::value_type::record_map_order_unheld(
                    &ty(ordered).to_string()
                ))
            );
            assert_eq!(
                statechart_type(&ty(refused), "Batch", &held),
                Ok(ty(refused))
            );
        }
        // docs/adr/0263, D6: a field's type holds no map of the sorted lookup,
        // and a statechart's own variable keeps one.
        for refused in [
            "map<uint8, uint16, lookup:sorted>[2]",
            "set<uint8, lookup:sorted>[2]",
        ] {
            assert_eq!(
                typed(refused),
                Err(crate::forge::value_type::record_map_lookup_unheld(
                    &ty(refused).to_string()
                ))
            );
            assert_eq!(
                statechart_type(&ty(refused), "Batch", &held),
                Ok(ty(refused))
            );
        }
    }

    /// A backend whose union is written in place writes a field through the
    /// place its spelling gives the field ([`ComposedSpelling::union_member_write`],
    /// by default).
    #[test]
    fn a_union_written_in_place_is_written_through_the_place_of_its_field() {
        let shapes = shapes();
        let union = &shapes.union;
        let disc: Vec<&ScopedCase> = union
            .cases
            .iter()
            .filter(|case| case.variant.name == "disc")
            .collect();
        let rust = RustComposed {
            machine: "M",
            carrier: RustCarrier::Json,
        };
        match rust.union_member_write("self.s", union, &disc, "radius") {
            Ok(UnionMemberWrite::Place(place)) => {
                assert_eq!(place, "self.s.proven_disc_mut().radius")
            }
            Ok(UnionMemberWrite::Holder { holder, .. }) => {
                panic!("a Rust union is written in place, not through {holder}")
            }
            Err(why) => panic!("{why}"),
        }
    }

    /// The first union a type holds at any depth, through a list, an optional
    /// value and a record, and none where it holds none.
    #[test]
    fn a_union_is_found_at_any_depth_or_not_at_all() {
        let shapes = shapes();
        assert_eq!(
            union_reached(&ty("list<optional<union:Shape>>[3]"), None, &shapes),
            Some(ty("union:Shape"))
        );
        assert_eq!(union_reached(&ty("list<uint8>[3]"), None, &shapes), None);
        assert_eq!(union_reached(&ty("record:Radius"), None, &shapes), None);
        let held = held();
        assert_eq!(union_reached(&ty("record:Batch"), None, &held), None);
    }

    /// docs/adr/0108, D13 item 2: a record holds a map where a field of it is
    /// a map or a set, or a record that holds one at any depth, each field
    /// read in the scope of the document that names it; a record of lists and
    /// texts holds none, a name no record has is refused, and a record that
    /// names itself ends the walk.
    #[test]
    fn a_record_holds_a_map_in_a_field_of_its_own_or_of_a_record_it_holds() {
        let hats = hats();
        assert_eq!(record_holds_map(None, "Hat", &hats), Ok(true));
        assert_eq!(record_holds_map(None, "Worn", &hats), Ok(true));
        assert_eq!(record_holds_map(Some("Worn"), "Top", &hats), Ok(true));
        let held = held();
        assert_eq!(record_holds_map(None, "Batch", &held), Ok(false));
        assert_eq!(record_holds_map(None, "Item", &held), Ok(false));
        assert_eq!(
            record_holds_map(None, "Top", &hats),
            Err("no record `Top`".to_string())
        );
        assert_eq!(record_holds_map(None, "Worn", &looped()), Ok(false));
    }

    /// docs/adr/0108, D13 item 2: the fields a record holds a map through are
    /// its map and set fields and the records that hold one, each with the
    /// type the machine's record declares for it and its place among the
    /// schema's fields, whatever stands before it; a record that holds none
    /// has none, and a field the machine's record has no member for is
    /// refused by its id.
    #[test]
    fn the_fields_a_record_holds_a_map_through_keep_their_place_in_the_schema() {
        let hats = hats();
        let members = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(id, ty)| (id.to_string(), ty.to_string()))
                .collect()
        };
        let keyed = |id: &str, ty: &str, ordinal: u32, record: bool| KeyedMember {
            id: id.to_string(),
            ty: ty.to_string(),
            ordinal,
            record,
        };
        assert_eq!(
            keyed_members(
                "Hat",
                &members(&[("id", "Id"), ("subs", "Subs"), ("seen", "Seen")]),
                &hats
            ),
            Ok(vec![
                keyed("subs", "Subs", 1, false),
                keyed("seen", "Seen", 2, false)
            ])
        );
        assert_eq!(
            keyed_members("Worn", &members(&[("by", "By"), ("hat", "Hat")]), &hats),
            Ok(vec![keyed("hat", "Hat", 1, true)])
        );
        let held = held();
        assert_eq!(
            keyed_members("Batch", &members(&[("items", "Items")]), &held),
            Ok(Vec::new())
        );
        let unnamed = keyed_members("Hat", &members(&[("id", "Id")]), &hats)
            .expect_err("a map field the machine's record has no member for");
        assert!(unnamed.contains("`subs`"), "{unnamed}");
    }

    /// docs/adr/0213, D9: a union's cases are the variants of its tag's enum,
    /// and an enum declares no two variants that snake_case, camelCase or
    /// PascalCase spells alike. Every backend names a case, and the read of
    /// its record, by one of those spellings of the variant, so no union is
    /// asked whether two of its cases are one name: the refusals that asked
    /// are gone, and this holds each spelling to the rule in their place.
    /// Turns red where a backend names a case or its read another way.
    #[test]
    fn no_backend_spells_two_variants_the_folds_keep_apart_as_one_case() {
        let machines: [(&str, &dyn ComposedSpelling); 6] = [
            (
                "Kotlin",
                &KotlinComposed {
                    machine: "M",
                    carrier: KotlinCarrier::Json,
                },
            ),
            (
                "Rust",
                &RustComposed {
                    machine: "M",
                    carrier: RustCarrier::Json,
                },
            ),
            (
                "C++",
                &CppComposed::new("M", CppCarrier::Json, CppPlace::IN_PLACE),
            ),
            (
                "Go",
                &GoComposed {
                    machine: "M",
                    carrier: GoCarrier::Json,
                },
            ),
            (
                "Python",
                &PythonComposed {
                    machine: "M",
                    carrier: PythonCarrier::Json,
                },
            ),
            (
                "Swift",
                &SwiftComposed {
                    machine: "M",
                    carrier: SwiftCarrier::Json,
                },
            ),
        ];
        for (backend, spelling) in machines {
            crate::test_folds::assert_no_spelling_joins_what_the_folds_keep_apart(
                &format!("{backend}: the case of a machine's union"),
                |variant| Some(spelling.union_case_ident(variant)),
            );
            crate::test_folds::assert_no_spelling_joins_what_the_folds_keep_apart(
                &format!("{backend}: the proven read of a machine's union"),
                |variant| Some(spelling.union_case_read(variant)),
            );
        }
        // What a unit's union is written with, and a C11 union's member, which
        // a machine's and a unit's share.
        type Spelled = fn(&str) -> String;
        let units: [(&str, Spelled); 9] = [
            (
                "Kotlin: the class of a unit's case",
                crate::forge::local_spelling::kotlin_case_ident,
            ),
            ("Rust: the view of a unit's case", rust_case_view),
            ("C++: the proven read of a unit's case", cpp_case_read),
            ("Go: the proven read of a unit's case", go_case_read),
            ("Python: the class of a unit's case", python_case_ident),
            ("Python: the proven read of a unit's case", python_case_read),
            ("Swift: the case of a unit's union", |variant| {
                swift_case_ident("pair_kind", variant)
            }),
            ("Swift: the proven read of a unit's case", swift_case_read),
            ("C11: the member of a case", c11_case_ident),
        ];
        for (what, spell) in units {
            crate::test_folds::assert_no_spelling_joins_what_the_folds_keep_apart(
                what,
                |variant| Some(spell(variant)),
            );
        }
    }
}
