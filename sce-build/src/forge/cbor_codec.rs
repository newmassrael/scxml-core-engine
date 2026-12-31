// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `sce:encoding="cbor"` codec (SCE_FORGE.md §4.6.1): which backend generates
// which part of one, what each refuses by name, and how long one may be.
//
// A CBOR codec is one map whose entries are keyed by small unsigned integers:
// order-free on decode, unknown keys skipped, written in ascending key order
// with the shortest heads (RFC 8949 §4.2.1). Its unit is rendered by
// `forge::cbor_unit`.

use crate::forge::encode_plan::{CborItem, CborPlan, CborRecord, CborShape, CborUnion};
use crate::forge::error::ForgeError;

use crate::forge::import_context::ImportContext;

use crate::forge::model::{CborEntry, CodecModel, Measured, SceType};
use crate::forge::storage_fields::rust_storage_field;
use crate::forge::term::Term;
use crate::forge::value_type::{
    bytes_at_build, cbor_head_len, codec_cbor_max_len, codec_cbor_max_term, Composition,
    DecimalType, SizeError, TypeEnv, TypeScope, ValueType,
};

// ⚠ An entry's `name` is the backend's field identifier
// (`LangCtx::codec_field_id` — snake_case in Rust), the same spelling a
// positional codec gives its fields; the map key is `key`, never the name.
use crate::language::Language;

/// Whether `lang` generates a CBOR codec — the one answer the generator's
/// refusal and the conformance harness's schedule both read, so a fixture
/// is run exactly where the generator admits it (the `lowers_may_fail`
/// pattern).
pub fn lowers(lang: Language) -> bool {
    match lang {
        Language::Rust
        | Language::Kotlin
        | Language::Cpp
        | Language::Go
        | Language::Python
        | Language::C11
        | Language::Swift => true,
    }
}

/// Whether `lang` generates a CBOR codec's entry that holds a bounded list of
/// records (docs/adr/0085, Landing order step 3a): the one answer the
/// generator's refusal ([`refusal`]), the conformance schedule and a broadcast
/// log over such a codec read. Rust, the reference, generates one, and so does
/// every backend whose template writes the array; the rest refuse the codec by
/// name. One arm per backend, so a backend's landing flips its own line.
#[allow(clippy::match_like_matches_macro)]
pub fn lowers_record_list(lang: Language) -> bool {
    match lang {
        Language::Rust => true,
        Language::Kotlin => true,
        Language::Cpp => true,
        Language::Go => true,
        Language::Python => true,
        Language::C11 => true,
        Language::Swift => true,
    }
}

/// Whether `lang` prints a CBOR entry of every type of the language
/// (docs/adr/0101, section 2.1): the one answer the generator's refusal
/// ([`refusal`]) and the conformance schedule read, so a fixture is run exactly
/// where it generates. A backend that does not prints the shapes of
/// docs/adr/0085 Landing order step 3a and refuses every other by name
/// ([`unlowered_part`]), and every record of a list whose field is of any other
/// type ([`record_list_unlowered`]). One arm per backend, so a backend's landing
/// flips its own line (docs/adr/0101, section 5.4). Rust, the reference, prints
/// every shape from the plan (Landing order step 4a), and so do C++ (step 4b)
/// and C11 (step 4f).
#[allow(clippy::match_like_matches_macro)]
pub fn lowers_every_entry_type(lang: Language) -> bool {
    match lang {
        Language::Rust => true,
        Language::Kotlin => false,
        Language::Cpp => true,
        Language::Go => false,
        Language::Python => false,
        Language::C11 => true,
        Language::Swift => false,
    }
}

/// The part of the type of `e` the printers of docs/adr/0085 Landing order
/// step 3a do not lower, or `None` for an entry they print. They print an
/// unsigned integer, a `bool`, a text, a byte string, a value of an enum and a
/// bounded list of records, each one bare or `optional<T>` (a record of the
/// list is judged apart, [`record_list_unlowered`]). Of any other type the part
/// is the entry's present type: a signed integer or a float itself, a record,
/// a union, or a list whose element is no record.
pub fn unlowered_part(e: &CborEntry) -> Option<&ValueType> {
    let present = e.present_type();
    let printed = match present {
        ValueType::Scalar(t) => t.is_unsigned() || matches!(t, SceType::Bool | SceType::Enum(_)),
        ValueType::Text { .. } | ValueType::Bytes { .. } => true,
        // docs/adr/0149, D6: a regular expression is made only by its check,
        // which no codec's reader runs, so no codec holds one.
        ValueType::Regexp { .. } => false,
        ValueType::List { elem, .. } => matches!(**elem, ValueType::Record { .. }),
        // docs/adr/0166, D5: a parameter's part is its instance's, judged
        // where the instance is generated.
        ValueType::Param { .. } => true,
        // A map has no wire form, and a codec's entry holds none (docs/adr/0108,
        // D7): refused where the entry is read, and named here as every other
        // form the printers do not lower.
        ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    };
    (!printed).then_some(present)
}

/// Each entry of `plan` the printer of `lang` does not lower, as the clause its
/// list of the forms it does not print names it by (docs/adr/0101, section 5.4),
/// in the order the codec is refused: first each entry that reaches a decimal on
/// a lane that serves none (docs/adr/0162, D12), then, where `lang` prints only
/// the types of docs/adr/0085 Landing order step 3a
/// ([`lowers_every_entry_type`]), each other entry of a type beyond them
/// ([`unlowered_part`]). Empty for a codec it prints.
pub fn unlowered_forms(plan: &CborPlan<'_>, lang: Language) -> Vec<String> {
    let unserved = |item: &CborItem<'_>| unserved_decimal(&item.entry.id, &item.value, lang);
    let past_step_3a = plan
        .entries
        .iter()
        .filter(|item| !lowers_every_entry_type(lang) && unserved(item).is_none())
        .filter_map(|item| unlowered_clause(item.entry));
    plan.entries
        .iter()
        .filter_map(unserved)
        .chain(past_step_3a)
        .collect()
}

/// The clause the entry `e` of a type the printers of docs/adr/0085 Landing
/// order step 3a do not lower ([`unlowered_part`]) is named by, or `None` for
/// an entry they print: one sentence for a printer's list of the forms it does
/// not print ([`unlowered_forms`]) and for the codec's refusal ([`refusal`]),
/// so each holds the other's words.
fn unlowered_clause(e: &CborEntry) -> Option<String> {
    let composition = Composition::of(unlowered_part(e)?);
    Some(format!(
        "CBOR entry '{}' holds `{}`, a type of the language whose {} the printer does not \
         lower in a CBOR codec yet",
        e.id, composition.place, composition.constructor
    ))
}

/// The list of records a CBOR codec's entry holds (docs/adr/0085, Landing
/// order step 3a): the alias of the event schema each record is, its bounds,
/// and the list's type outside any `optional<…>`, which its size is computed
/// from. The view the printers of that step read an entry through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordList<'a> {
    /// The alias the codec imports the record's event schema under.
    pub record: &'a str,
    /// The most records the list holds.
    pub max: u32,
    /// The fewest records the list holds, its lower count (docs/adr/0086,
    /// section 15); 0 where it states none.
    pub min: u32,
    /// `list<record:R>[N]` itself.
    pub list: &'a ValueType,
}

/// The list of records `e` holds, bare or `optional<…>`, or `None` for an
/// entry of any other type.
pub fn record_list(e: &CborEntry) -> Option<RecordList<'_>> {
    let list = e.present_type();
    let ValueType::List { elem, max } = list else {
        return None;
    };
    let ValueType::Record { alias } = &**elem else {
        return None;
    };
    Some(RecordList {
        record: alias,
        max: max.max,
        min: max.min,
        list,
    })
}

/// The first entry of `m` that holds a list of records, if any.
pub fn first_record_list(m: &CodecModel) -> Option<&CborEntry> {
    m.cbor_entries.iter().find(|e| record_list(e).is_some())
}

/// Why `lang` does not generate the CBOR codec `m`, or `None` when it does —
/// the one answer the generator's refusal and the conformance harness's
/// schedule both read, so a fixture is run exactly where it generates.
///
/// Beyond the language: an entry of a type the backend does not print yet is
/// refused naming the entry and the constructor ([`lowers_every_entry_type`]),
/// and a list of records is generated where [`lowers_record_list`] says so.
pub fn refusal(lang: Language, m: &CodecModel) -> Option<String> {
    if !lowers(lang) {
        return Some(format!(
            "codec '{}' is sce:encoding=\"cbor\", which has no {lang:?} generation yet",
            m.name
        ));
    }
    if !lowers_every_entry_type(lang) {
        if let Some(clause) = m.cbor_entries.iter().find_map(unlowered_clause) {
            return Some(format!("codec '{}': {clause}", m.name));
        }
    }
    if !lowers_record_list(lang) {
        if let Some(e) = first_record_list(m) {
            return Some(format!(
                "codec '{}': CBOR entry '{}' holds a list of records ({}), which has no \
                 {lang:?} lowering yet",
                m.name, e.id, e.sce_type
            ));
        }
    }
    if lang == Language::Swift {
        if let Some(what) = crate::forge::swift_unlowered::swift_cbor_unlowered(m) {
            return Some(format!(
                "codec '{}': {what} has no Swift lowering yet",
                m.name
            ));
        }
    }
    None
}

/// Why `lang` does not generate `m` for a decimal an entry reaches, at any
/// depth and through a record or a union of another document, its types read in
/// `scope`. `None` for a codec that reaches none. A decimal the codec's own
/// entry spells is refused in the same words before its imports are read
/// ([`crate::forge::decimal_lanes::refusal`]).
pub fn decimal_unserved(m: &CodecModel, scope: &TypeScope, lang: Language) -> Option<String> {
    m.cbor_entries
        .iter()
        .find_map(|e| unserved_decimal(&e.id, &CborShape::of(e.present_type(), scope), lang))
}

/// The clause that refuses the entry `id` of `shape` on `lang` for the first
/// decimal it reaches: the lanes that serve one are
/// [`crate::forge::codegen_matrix::DECIMAL_BACKENDS`] (docs/adr/0162, D12). `None`
/// on such a lane, and for an entry that reaches none.
fn unserved_decimal(id: &str, shape: &CborShape, lang: Language) -> Option<String> {
    if crate::forge::codegen_matrix::DECIMAL_BACKENDS.contains(&lang) {
        return None;
    }
    let decimal = first_decimal(shape)?.to_string();
    let why = crate::forge::value_type::decimal_unserved_on(&decimal, lang);
    Some(format!("the entry '{id}': {why}"))
}

/// The first decimal a value of `ty` holds at any depth, each record and union
/// it names read in `env`.
pub fn first_decimal_of(ty: &ValueType, env: &dyn TypeEnv) -> Option<DecimalType> {
    first_decimal(&CborShape::of(ty, env))
}

/// The first decimal a value of `shape` holds, in the order its type writes
/// them.
fn first_decimal(shape: &CborShape) -> Option<DecimalType> {
    let of_record = |record: &CborRecord| {
        record
            .fields
            .iter()
            .find_map(|field| first_decimal(&field.shape))
    };
    match shape {
        CborShape::Decimal(decimal) => Some(*decimal),
        CborShape::Record(record) => of_record(record),
        CborShape::Union(union) => union
            .cases
            .iter()
            .filter_map(|case| case.record.as_ref())
            .find_map(of_record),
        CborShape::List { elem, .. } | CborShape::Nullable(elem) => first_decimal(elem),
        CborShape::Int { .. }
        | CborShape::Float { .. }
        | CborShape::Bool
        | CborShape::Text { .. }
        | CborShape::Bytes { .. }
        | CborShape::Enum(_)
        | CborShape::Unresolved { .. } => None,
    }
}

/// What a printer of a lane that serves no decimal answers for one, which the
/// compile refused before any printer reads the plan ([`decimal_unserved`]).
pub fn decimal_unprinted(decimal: &DecimalType) -> ! {
    unreachable!(
        "`{decimal}` reached the printer of a lane that serves no decimal, which the compile \
         refuses before any printer reads the plan (`cbor_codec::decimal_unserved`)"
    )
}

/// Why a value an entry of `m` holds, at any depth, has no type a backend
/// holds it in, its types read in `scope`, or `None` where every one has: an
/// enum, a record or a union the codec's imports do not resolve, and a record
/// of no field, for which its schema's unit declares no type (docs/adr/0101,
/// section 5.3). Refused by name, alike for every language, before any
/// renders.
pub fn unheld_value(m: &CodecModel, scope: &TypeScope) -> Option<String> {
    m.cbor_entries.iter().find_map(|e| {
        unheld(&CborShape::of(e.present_type(), scope))
            .map(|why| format!("CBOR entry '{}' {why}", e.id))
    })
}

/// [`unheld_value`] of one value of `shape`.
fn unheld(shape: &CborShape) -> Option<String> {
    match shape {
        CborShape::Unresolved { what } => Some(format!(
            "names `{what}`, which the codec's imports do not resolve"
        )),
        CborShape::Record(record) => unheld_record(record),
        CborShape::Union(union) => union
            .cases
            .iter()
            .filter_map(|case| case.record.as_ref())
            .find_map(unheld_record),
        CborShape::List { elem, .. } | CborShape::Nullable(elem) => unheld(elem),
        CborShape::Int { .. }
        | CborShape::Float { .. }
        | CborShape::Decimal(_)
        | CborShape::Bool
        | CborShape::Text { .. }
        | CborShape::Bytes { .. }
        | CborShape::Enum(_) => None,
    }
}

/// A record or a union document a CBOR codec reaches, met first at a place of
/// one of its entries: what a printer of every shape reads, writes and checks
/// by one function of the codec's own each, named for the document and shared
/// wherever it is met (docs/adr/0101, section 5.1).
pub enum CborComposite<'p> {
    Record(&'p CborRecord),
    Union(&'p CborUnion),
}

impl CborComposite<'_> {
    /// The name of the document it is.
    pub fn name(&self) -> &str {
        match self {
            CborComposite::Record(record) => &record.name,
            CborComposite::Union(union) => &union.name,
        }
    }
}

/// Each record and union document a value of `shape` reaches, once by its
/// document's name, appended to `out` in the order a walk of the shape meets
/// them, each before what it holds.
pub fn reach_composites<'p>(shape: &'p CborShape, out: &mut Vec<CborComposite<'p>>) {
    match shape {
        CborShape::Record(record) => reach_record(record, out),
        CborShape::Union(union) => {
            if out.iter().all(|met| met.name() != union.name) {
                out.push(CborComposite::Union(union));
                for record in union.cases.iter().filter_map(|case| case.record.as_ref()) {
                    reach_record(record, out);
                }
            }
        }
        CborShape::List { elem, .. } | CborShape::Nullable(elem) => reach_composites(elem, out),
        CborShape::Int { .. }
        | CborShape::Float { .. }
        | CborShape::Decimal(_)
        | CborShape::Bool
        | CborShape::Text { .. }
        | CborShape::Bytes { .. }
        | CborShape::Enum(_)
        | CborShape::Unresolved { .. } => {}
    }
}

/// [`reach_composites`] of a record.
fn reach_record<'p>(record: &'p CborRecord, out: &mut Vec<CborComposite<'p>>) {
    if out.iter().all(|met| met.name() != record.name) {
        out.push(CborComposite::Record(record));
        for field in &record.fields {
            reach_composites(&field.shape, out);
        }
    }
}

/// Each record and union document the entries of `plan` reach, at any depth,
/// once, in the order a walk of the entries meets them
/// ([`reach_composites`]).
pub fn reached_composites<'p>(plan: &'p CborPlan<'_>) -> Vec<CborComposite<'p>> {
    let mut reached = Vec::new();
    for item in &plan.entries {
        reach_composites(&item.value, &mut reached);
    }
    reached
}

/// Whether a value of `shape` holds a text, a byte string or a list at any
/// depth, as [`crate::forge::schema_unit_type::holds_storage`] asks of its
/// type: a record or a union that does is generic over its storage on Rust and
/// C++ (docs/adr/0086, sections 16.3 and 16.12).
fn holds_storage(shape: &CborShape) -> bool {
    match shape {
        CborShape::Text { .. } | CborShape::Bytes { .. } | CborShape::List { .. } => true,
        CborShape::Nullable(elem) => holds_storage(elem),
        CborShape::Record(record) => record_holds_storage(record),
        CborShape::Union(union) => union_holds_storage(union),
        CborShape::Int { .. }
        | CborShape::Float { .. }
        | CborShape::Decimal(_)
        | CborShape::Bool
        | CborShape::Enum(_)
        | CborShape::Unresolved { .. } => false,
    }
}

/// Whether the record `record` holds a collection ([`holds_storage`]).
pub fn record_holds_storage(record: &CborRecord) -> bool {
    record
        .fields
        .iter()
        .any(|field| holds_storage(&field.shape))
}

/// Whether a case of the union `union` holds a record that holds a collection.
pub fn union_holds_storage(union: &CborUnion) -> bool {
    union
        .cases
        .iter()
        .any(|case| case.record.as_ref().is_some_and(record_holds_storage))
}

/// [`unheld_value`] of a record.
fn unheld_record(record: &CborRecord) -> Option<String> {
    if record.fields.is_empty() {
        return Some(format!(
            "holds a record of `{}`, which declares no field",
            record.name
        ));
    }
    record.fields.iter().find_map(|field| unheld(&field.shape))
}

/// Why the records the lists of `m` hold are not written as a printer of
/// docs/adr/0085 Landing order step 3a writes them, or `None` when they are,
/// `scope` naming the records the codec's imports resolve. Such a printer
/// writes a record a list holds as a map of every field of its schema
/// (docs/adr/0086, section 9.2), each field an unsigned integer, a `bool`, a
/// text or a byte string, bounded by its type ([`record_field`]). A record
/// whose event schema no import resolves, one of no field, and one with a field
/// of any other type are refused by name, the field named, by a backend that
/// does not print every shape ([`lowers_every_entry_type`]).
pub fn record_list_unlowered(m: &CodecModel, scope: &TypeScope) -> Option<String> {
    for e in &m.cbor_entries {
        let Some(list) = record_list(e) else {
            continue;
        };
        let Some(record) = scope.records.get(list.record) else {
            return Some(format!(
                "CBOR entry '{}' names `record:{}`, whose event schema no import resolves",
                e.id, list.record
            ));
        };
        if record.fields.is_empty() {
            return Some(format!(
                "CBOR entry '{}' holds records of `{}`, which declares no field",
                e.id, record.name
            ));
        }
        if let Some((id, ty)) = record
            .fields
            .iter()
            .find(|(_, ty)| record_field(ty).is_none())
        {
            return Some(format!(
                "CBOR entry '{}' holds records of `{}`, whose field `{id}` is `{ty}`: a record \
                 a CBOR codec's list holds is a map of unsigned integers, bools, texts and \
                 byte strings",
                e.id, record.name
            ));
        }
    }
    None
}

/// What a field of a record a CBOR list holds is on the wire, as the templates
/// branch on it, with the bound of a text or a byte string: `uint`, `bool`,
/// `text` or `bytes`. `None` for a type no codec writes there
/// ([`record_list_unlowered`]).
pub fn record_field(ty: &ValueType) -> Option<(&'static str, Option<u32>)> {
    match ty {
        ValueType::Scalar(SceType::Bool) => Some(("bool", None)),
        ValueType::Scalar(t) if t.is_unsigned() => Some(("uint", None)),
        ValueType::Text { max } => Some(("text", Some(max.max))),
        ValueType::Bytes { max } => Some(("bytes", Some(max.max))),
        ValueType::Scalar(_)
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
        | ValueType::Inductive { .. } => None,
    }
}

/// What an entry is on the wire, as the templates branch on it: a leaf by the
/// kind of its value (`bool`, `text`, `bytes`, `bytes_exact`, `enum`, `uint`,
/// and `int`, `float` and `decimal`, which only a printer of every shape meets), a list
/// of records as `record_list`, and any other list, a record and a union as
/// `composed`, which only a printer of every shape meets: a codec that holds
/// one is refused by name where the printer does not lower it ([`refusal`]).
pub fn kind(entry: &CborEntry) -> &'static str {
    match entry.leaf_type() {
        None if record_list(entry).is_some() => "record_list",
        None if entry.present_type().decimal().is_some() => "decimal",
        None => "composed",
        Some(SceType::Bool) => "bool",
        Some(SceType::String) => "text",
        Some(SceType::Bytes) if entry.length.is_some() => "bytes_exact",
        Some(SceType::Bytes) => "bytes",
        Some(SceType::Enum(_)) => "enum",
        Some(t) if t.is_float() => "float",
        Some(t) if t.is_signed() => "int",
        Some(_) => "uint",
    }
}

/// Whether the Rust form of the CBOR codec `m` has an owned mirror,
/// `{Name}Owned<S>` (SCE_FORGE.md §4.6.1): it decodes a string or a byte string to
/// a view of the buffer, so the map borrows, and a mirror is what a consumer that
/// keeps a decoded value past its buffer copies it into. A CBOR text or byte
/// string carries its bound in its type or is refused at it (docs/adr/0101,
/// section 1.3), so every such entry has a size, the deployment's capacity or
/// that bound, and the mirror holds it in the profile's container for its tag,
/// which `Inline` answers for at that size. A map of scalars borrows nothing and
/// is its own owned form; so does a list of records, which the map holds by
/// value in the language's bounded types, so the mirror moves it whole.
pub fn rust_owned_mirror(m: &CodecModel) -> bool {
    m.cbor_entries
        .iter()
        .any(|e| matches!(e.leaf_type(), Some(SceType::String | SceType::Bytes)))
}

/// The storage-profile parameter of the Rust owned mirror: the generic parameter
/// every `{Name}Owned<S>` is declared over, the one the positional codec's mirror
/// uses (`STORAGE_PARAM` in the generator).
pub const RUST_STORAGE_PARAM: &str = "S";

/// The module path the generated Rust codec reaches the runtime's storage policy
/// through, spelled as the positional codec's mirror spells it (`RUNTIME_CODEC` in
/// the generator).
pub const RUST_RUNTIME_CODEC: &str = "::sce_forge_runtime::codec";

/// The type of a record of the event schema imported as `alias`, as `lang`
/// names it in a codec that imports that schema: the payload type the schema's
/// own unit declares, which every algorithm that holds the record names too, so
/// a record has one type whatever holds it (docs/adr/0086, section 1.8). Empty
/// for an alias no event-schema import declares, which a compile refused before
/// any backend renders ([`record_list_unlowered`]).
pub fn record_payload_type(lang: Language, imports: &[ImportContext], alias: &str) -> String {
    imports
        .iter()
        .find(|i| i.kind == "event-schema" && i.alias == alias)
        .map(|i| crate::forge::payload_names::event_schema_payload_type(&i.document_name, lang))
        .unwrap_or_default()
}

/// The names of the codec's own read and write of one record of the event
/// schema imported as `alias`, as `(decode, encode)`: functions private to the
/// codec's scope, spelled as `lang` names one. Rust's module, C++'s and
/// Kotlin's and Swift's codec type and Python's class are the codec's own, so
/// the alias tells two records apart; a Go package and a C11 program are
/// shared by every codec of the unit, so the codec's name is part of the name.
pub fn record_codec_fns(lang: Language, codec: &str, alias: &str) -> (String, String) {
    let snake = crate::letter_case::to_snake_case(alias.to_string());
    let pascal = crate::letter_case::to_pascal_case(alias.to_string());
    match lang {
        Language::Rust | Language::Cpp => (
            format!("decode_record_{snake}"),
            format!("encode_record_{snake}"),
        ),
        Language::Python => (
            format!("_decode_record_{snake}"),
            format!("_encode_record_{snake}"),
        ),
        Language::Kotlin | Language::Swift => (
            format!("decodeRecord{pascal}"),
            format!("encodeRecord{pascal}"),
        ),
        Language::Go => {
            let codec = crate::letter_case::to_pascal_case(codec.to_string());
            (
                format!("decode{codec}Record{pascal}"),
                format!("encode{codec}Record{pascal}"),
            )
        }
        Language::C11 => {
            let codec = crate::letter_case::to_snake_case(codec.to_string());
            (
                format!("{codec}_decode_record_{snake}"),
                format!("{codec}_encode_record_{snake}"),
            )
        }
    }
}

/// The string and byte string entries of the map `m` as the storage macro takes
/// them ([`rust_storage_field`]): each one a profile answers for, held by
/// `Inline` at what a storing form holds of it ([`CborEntry::storage_bytes`]),
/// which every such entry has, since each carries its bound in its type
/// (docs/adr/0101, section 1.3). A map with no owned mirror
/// ([`rust_owned_mirror`]) declares none.
pub fn rust_storage_fields(m: &CodecModel) -> Vec<serde_json::Value> {
    if !rust_owned_mirror(m) {
        return Vec::new();
    }
    m.cbor_entries
        .iter()
        .filter_map(|e| {
            let kind = match e.leaf_type() {
                Some(SceType::String) => "Str",
                Some(SceType::Bytes) => "Bytes",
                _ => return None,
            };
            Some(rust_storage_field(&m.name, &e.id, kind, e.storage_bytes()))
        })
        .collect()
}

/// `C` of the codec `m` (docs/adr/0101, section 4.1), the most bytes it encodes
/// to: its map head and, for every entry, its key, one byte, and `C` of its
/// present type ([`codec_cbor_max_len`]), every enum, record and union read in
/// `env`, an optional entry counted present. Tight: the value at its largest
/// encodes to exactly this many bytes, which is what `<NAME>_MAX_BYTES` states
/// and a broadcast log's slot holds (docs/adr/0101, section 4.2).
///
/// `measured` says what a top-level text or byte string is measured at: its
/// bound, the largest frame of the language; or what this node holds of it,
/// the deployment's capacity where it gives one (docs/adr/0077 §7), the size
/// C11 callers size an `encode_to_buf` buffer by.
///
/// The refusal of an enum, a record or a union `env` does not hold or that
/// holds itself, and [`SizeError::Overflow`] for a size past 2^64 - 1 bytes,
/// which a compile refuses as `validation/encoded-size-overflow`
/// (docs/adr/0101, section 4.4).
pub fn max_encoded_bytes(
    m: &CodecModel,
    measured: Measured,
    env: &dyn TypeEnv,
) -> Result<u64, SizeError> {
    bytes_at_build(&max_encoded_term(m, measured, env)?)
}

/// [`max_encoded_bytes`] as a term of the limits the entries' bounds name
/// (docs/adr/0118, D2): a text or a byte string this node holds at the
/// capacity the deployment gives it is that number, and every other entry the
/// term of its present type's length ([`codec_cbor_max_term`]). Its value at
/// this build's limits is [`max_encoded_bytes`]; a sum past 2^64 - 1 there is
/// refused where it is formed.
pub(crate) fn max_encoded_term(
    m: &CodecModel,
    measured: Measured,
    env: &dyn TypeEnv,
) -> Result<Term, SizeError> {
    let mut total = Term::constant(u128::from(cbor_head_len(m.cbor_entries.len() as u64)));
    for e in &m.cbor_entries {
        let key = Term::constant(u128::from(cbor_head_len(u64::from(e.key))));
        let value = match (measured, e.capacity, e.text_bound()) {
            (Measured::Held, Some(capacity), Some(_)) => {
                let n = u64::from(capacity);
                Term::constant(u128::from(cbor_head_len(n) + n))
            }
            _ => codec_cbor_max_term(e.present_type(), env)?,
        };
        total = total.plus(&key).plus(&value);
        bytes_at_build(&total)?;
    }
    Ok(total)
}

/// The first entry of `m` whose largest encoding is past 2^64 - 1 bytes, its
/// types read in `env` (docs/adr/0101, section 4.4): the entry and its type as
/// the grammar spells it. `None` where every entry has a size, or where one
/// names a record or union `env` does not resolve, which is refused by its
/// own name ([`unheld_value`]).
pub fn entry_past_encoded_size(m: &CodecModel, env: &dyn TypeEnv) -> Option<(String, String)> {
    m.cbor_entries.iter().find_map(|e| {
        matches!(
            codec_cbor_max_len(e.present_type(), env),
            Err(SizeError::Overflow)
        )
        .then(|| (e.id.clone(), e.sce_type.to_string()))
    })
}

/// The refusal of the CBOR codec `m` whose largest encoding is past 2^64 - 1
/// bytes, its types read in `env` (docs/adr/0101, section 4.4,
/// `validation/encoded-size-overflow`): at the first entry whose own largest
/// encoding is, placed on its row; else at the codec's root, its map spelled
/// as section 2.6 spells it (`{ 0 => T0, ? 1 => T1 }`), where each entry has a
/// size and their sum has none. `None` for a codec of any other encoding and
/// for one the build sizes.
pub fn size_overflow(m: &CodecModel, env: &dyn TypeEnv) -> Option<ForgeError> {
    use crate::forge::error::ValidationError;
    if m.encoding != crate::forge::model::CodecEncoding::Cbor {
        return None;
    }
    if let Some((id, ty)) = entry_past_encoded_size(m, env) {
        let line = m
            .cbor_entries
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.line);
        return Some(
            ForgeError::from(ValidationError::EncodedSizeOverflow {
                ty,
                place: format!("entry '{id}' of codec '{}'", m.name),
            })
            .at_line(line),
        );
    }
    if !matches!(
        max_encoded_bytes(m, Measured::Bound, env),
        Err(SizeError::Overflow)
    ) {
        return None;
    }
    let members: Vec<String> = crate::forge::encode_plan::entry_key_order(&m.cbor_entries)
        .into_iter()
        .map(|at| {
            let e = &m.cbor_entries[at];
            let optional = if e.is_required() { "" } else { "? " };
            format!("{optional}{} => {}", e.key, e.present_type())
        })
        .collect();
    Some(
        ForgeError::from(ValidationError::EncodedSizeOverflow {
            ty: format!("{{ {} }}", members.join(", ")),
            place: format!("codec '{}'", m.name),
        })
        .at_line(
            m.source_location
                .as_ref()
                .and_then(|location| location.line),
        ),
    )
}
