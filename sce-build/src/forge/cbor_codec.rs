// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `sce:encoding="cbor"` codec, generated (SCE_FORGE.md §4.6.1).
//
// A CBOR codec is one map whose entries are keyed by small unsigned integers:
// order-free on decode, unknown keys skipped, written in ascending key order
// with the shortest heads (RFC 8949 §4.2.1). None of the positional codec's
// machinery — byte offsets, bit sizes, flags, present-if, repeat, TLV — has
// anything to say about it, so it is rendered here rather than through
// `render_codec`'s positional path, which never sees one.
//
// The context below carries data only — each entry's kind, key, bounds and
// type spellings — and the template writes every statement: the reads and
// writes are the runtime's CBOR primitives (`sce_forge_runtime::cbor`), so
// no CBOR is spelled in this generator either.

use crate::forge::encode_plan::{CborField, CborPlan, CborRecord, CborShape, CborUnion};
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::generator::{
    insert_rust_storage, rust_origin_trait, rust_storage_field, rust_storage_tag,
    rust_storage_trait, ImportContext, LangCtx, ORIGIN_PARAM, OWNED_IN_ORIGIN_FN,
};
use crate::forge::model::{CborEntry, CodecModel, Measured, SceType};
use crate::forge::term::Term;
use crate::forge::value_type::{
    bytes_at_build, cbor_head_len, codec_cbor_max_len, codec_cbor_max_term, Composition, SizeError,
    TypeEnv, TypeScope, ValueType,
};

// ⚠ An entry's `name` is the backend's field identifier
// (`LangCtx::codec_field_id` — snake_case in Rust), the same spelling a
// positional codec gives its fields; the map key is `key`, never the name.
use crate::generator::Language;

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

/// Each entry of `plan` of a type the printers do not lower ([`unlowered_part`]),
/// as the clause a printer's list of the forms it does not print names it by
/// (docs/adr/0101, section 5.4), in declaration order; empty for a codec whose
/// every entry they print.
pub(crate) fn unlowered_forms(plan: &CborPlan<'_>) -> Vec<String> {
    plan.entries
        .iter()
        .filter_map(|item| unlowered_clause(item.entry))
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
        if let Some(what) = crate::forge::generator::swift_cbor_unlowered(m) {
            return Some(format!(
                "codec '{}': {what} has no Swift lowering yet",
                m.name
            ));
        }
    }
    None
}

/// Render a CBOR codec for `lang`.
///
/// A backend that cannot generate the document refuses it by name rather
/// than emitting a type with no fields: a codec that compiled and wrote an
/// empty map would be a wrong output, and this is a missing one.
pub fn render(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
    lang: Language,
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    if let Some(why) = refusal(lang, m) {
        return Err(ForgeError::from(GenerateError::unsupported_at(
            why,
            m.source_location.clone(),
        )));
    }
    // A printer of docs/adr/0085 Landing order step 3a writes a record of a
    // list as a map of unsigned integers, bools, texts and byte strings; a
    // record with a field of any other type is refused by name where it does
    // not print every shape (docs/adr/0101, section 5.4). The records are read
    // in the codec's imports, which the model alone does not hold.
    if !lowers_every_entry_type(lang) {
        let scope = crate::forge::generator::import_type_scope(imports);
        if let Some(why) = record_list_unlowered(m, &scope) {
            return Err(ForgeError::from(GenerateError::unsupported_at(
                format!("codec '{}': {why}", m.name),
                m.source_location.clone(),
            )));
        }
    }
    // Every order a template writes in is the plan's (docs/adr/0101, section
    // 5.1): the entries by key and each record's fields by key.
    let plan = CborPlan::of(m, imports);
    match lang {
        Language::Rust => render_rust(env, &plan, imports, options),
        Language::Kotlin => render_kotlin(env, &plan, imports),
        Language::Cpp => render_cpp(env, &plan, imports),
        Language::Go => render_go(env, &plan, imports),
        Language::Python => render_python(env, &plan, imports),
        Language::C11 => render_c(env, &plan, imports),
        Language::Swift => render_swift(env, &plan, imports),
    }
}

/// Why a value an entry of `m` holds, at any depth, has no type a backend
/// holds it in, its types read in `scope`, or `None` where every one has: an
/// enum, a record or a union the codec's imports do not resolve, and a record
/// of no field, for which its schema's unit declares no type (docs/adr/0101,
/// section 5.3). Refused by name, alike for every language, before any
/// renders.
pub(crate) fn unheld_value(m: &CodecModel, scope: &TypeScope) -> Option<String> {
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
pub(crate) enum CborComposite<'p> {
    Record(&'p CborRecord),
    Union(&'p CborUnion),
}

impl CborComposite<'_> {
    /// The name of the document it is.
    pub(crate) fn name(&self) -> &str {
        match self {
            CborComposite::Record(record) => &record.name,
            CborComposite::Union(union) => &union.name,
        }
    }
}

/// Each record and union document a value of `shape` reaches, once by its
/// document's name, appended to `out` in the order a walk of the shape meets
/// them, each before what it holds.
pub(crate) fn reach_composites<'p>(shape: &'p CborShape, out: &mut Vec<CborComposite<'p>>) {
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
pub(crate) fn reached_composites<'p>(plan: &'p CborPlan<'_>) -> Vec<CborComposite<'p>> {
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
        | CborShape::Bool
        | CborShape::Enum(_)
        | CborShape::Unresolved { .. } => false,
    }
}

/// Whether the record `record` holds a collection ([`holds_storage`]).
pub(crate) fn record_holds_storage(record: &CborRecord) -> bool {
    record
        .fields
        .iter()
        .any(|field| holds_storage(&field.shape))
}

/// Whether a case of the union `union` holds a record that holds a collection.
pub(crate) fn union_holds_storage(union: &CborUnion) -> bool {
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
pub(crate) fn record_list_unlowered(m: &CodecModel, scope: &TypeScope) -> Option<String> {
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
pub(crate) fn record_field(ty: &ValueType) -> Option<(&'static str, Option<u32>)> {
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
/// and `int` and `float`, which only a printer of every shape meets), a list
/// of records as `record_list`, and any other list, a record and a union as
/// `composed`, which only a printer of every shape meets: a codec that holds
/// one is refused by name where the printer does not lower it ([`refusal`]).
pub(crate) fn kind(entry: &CborEntry) -> &'static str {
    match entry.leaf_type() {
        None if record_list(entry).is_some() => "record_list",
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

/// The type a present value of the leaf entry `e` is, asked where `e` is known
/// to be a leaf: by a backend that lowers no list of records, which [`refusal`]
/// refused a map that holds one before it renders, or after a list entry was
/// told apart.
fn leaf(e: &CborEntry) -> &SceType {
    e.leaf_type()
        .expect("a list of records is told apart before its present type is asked")
}

/// The largest number an integer type holds, as the bound its entry's read
/// is held to — written into the context once so no template spells a
/// language's own constant for it.
fn int_max(ty: &SceType) -> Option<u64> {
    Some(match ty {
        SceType::Uint8 => u64::from(u8::MAX),
        SceType::Uint16 => u64::from(u16::MAX),
        SceType::Uint32 => u64::from(u32::MAX),
        SceType::Uint64 => u64::MAX,
        SceType::Int8 => i8::MAX as u64,
        SceType::Int16 => i16::MAX as u64,
        SceType::Int32 => i32::MAX as u64,
        SceType::Int64 => i64::MAX as u64,
        _ => return None,
    })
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
pub(crate) const RUST_STORAGE_PARAM: &str = "S";

/// The module path the generated Rust codec reaches the runtime's storage policy
/// through, spelled as the positional codec's mirror spells it (`RUNTIME_CODEC` in
/// the generator).
pub(crate) const RUST_RUNTIME_CODEC: &str = "::sce_forge_runtime::codec";

/// The bounds a string or byte string entry's value is held to by its Rust type
/// (docs/adr/0065 §6 R1, docs/adr/0077 §3), as the const arguments of `Bytes`
/// or `Text` after the lifetime: the bound its type states for a string or
/// byte string (docs/adr/0101, section 1.3), and `sce:length` as both the most
/// and the fewest for an exact byte string. `None` for any other entry.
pub(crate) fn rust_bound_args(e: &CborEntry) -> Option<String> {
    match kind(e) {
        "text" | "bytes" => e.size_bound().map(|max| max.to_string()),
        "bytes_exact" => e.length.map(|n| format!("{n}, {n}")),
        _ => None,
    }
}

/// The Rust type of the present value of `e` borrowed for `lifetime`: a `Text`
/// or `Bytes` of its bounds ([`rust_bound_args`]), a list, a record or a union
/// as the map holds it ([`rust_composed_value_type`]), and any other entry as
/// the language names it. The one spelling the decoded map and its source
/// interface share.
pub(crate) fn rust_view_value_type(
    l: &LangCtx,
    imports: &[ImportContext],
    e: &CborEntry,
    lifetime: &str,
) -> String {
    let Some(present) = e.leaf_type() else {
        return rust_composed_value_type(imports, e);
    };
    let text = matches!(present, SceType::String);
    match (present, rust_bound_args(e)) {
        (SceType::String | SceType::Bytes, Some(bounds)) => format!(
            "{RUST_RUNTIME_CODEC}::{}<{lifetime}, {bounds}>",
            if text { "Text" } else { "Bytes" }
        ),
        (other, _) => l.type_name(other).into_owned(),
    }
}

/// The type of a record of the event schema imported as `alias`, as `lang`
/// names it in a codec that imports that schema: the payload type the schema's
/// own unit declares, which every algorithm that holds the record names too, so
/// a record has one type whatever holds it (docs/adr/0086, section 1.8). Empty
/// for an alias no event-schema import declares, which a compile refused before
/// any backend renders ([`record_list_unlowered`]).
pub(crate) fn record_payload_type(
    lang: Language,
    imports: &[ImportContext],
    alias: &str,
) -> String {
    imports
        .iter()
        .find(|i| i.kind == "event-schema" && i.alias == alias)
        .map(|i| crate::forge::generator::event_schema_payload_type(&i.document_name, lang))
        .unwrap_or_default()
}

/// The names of the codec's own read and write of one record of the event
/// schema imported as `alias`, as `(decode, encode)`: functions private to the
/// codec's scope, spelled as `lang` names one. Rust's module, C++'s and
/// Kotlin's and Swift's codec type and Python's class are the codec's own, so
/// the alias tells two records apart; a Go package and a C11 program are
/// shared by every codec of the unit, so the codec's name is part of the name.
pub(crate) fn record_codec_fns(lang: Language, codec: &str, alias: &str) -> (String, String) {
    let snake = crate::filters::to_snake_case(alias.to_string());
    let pascal = crate::filters::to_pascal_case(alias.to_string());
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
            let codec = crate::filters::to_pascal_case(codec.to_string());
            (
                format!("decode{codec}Record{pascal}"),
                format!("encode{codec}Record{pascal}"),
            )
        }
        Language::C11 => {
            let codec = crate::filters::to_snake_case(codec.to_string());
            (
                format!("{codec}_decode_record_{snake}"),
                format!("{codec}_encode_record_{snake}"),
            )
        }
    }
}

/// The Rust type the map holds the present value of `e`, a list, a record or a
/// union, in: the type a schema unit holds it in (docs/adr/0101, section 5.3),
/// a list the language's list of its bound (`BoundedList<T, N>`,
/// docs/adr/0086 section 7.4), whose every constructor refuses past the bound
/// on every profile, so the list the map holds is within it and its encode
/// refuses nothing for its count; a record the payload type of its event
/// schema's unit, and a union the type of its union's unit. Its types are read
/// in the codec's imports.
pub(crate) fn rust_composed_value_type(imports: &[ImportContext], e: &CborEntry) -> String {
    let scope = crate::forge::generator::import_type_scope(imports);
    crate::forge::generator::rust_cbor_composed_type(&CborShape::of(e.present_type(), &scope))
}

/// The type the Rust owned mirror holds the present value of `e` as: a string in
/// the profile's text container and a byte string in its byte container, each
/// the profile's for the entry's tag, and any other entry as the view holds it.
///
/// The container is held inside a `Bounded` of the entry's bounds, as a
/// positional codec's is (docs/adr/0077 §3), so the mirror's source read lends
/// it with its bounds and checks nothing. A list, a record and a union own
/// what they hold, so the mirror holds each as the view does.
pub(crate) fn rust_owned_value_type(
    l: &LangCtx,
    m: &CodecModel,
    imports: &[ImportContext],
    e: &CborEntry,
) -> String {
    let kind = match e.leaf_type() {
        None => return rust_composed_value_type(imports, e),
        Some(SceType::String) => "Str",
        Some(SceType::Bytes) => "Bytes",
        Some(other) => return l.type_name(other).into_owned(),
    };
    let tag = rust_storage_tag(&m.name, &e.id);
    let container =
        format!("<{RUST_STORAGE_PARAM} as {RUST_RUNTIME_CODEC}::Holds{kind}<{tag}>>::{kind}");
    let bounds = rust_bound_args(e).expect("a string or byte string entry has bounds");
    format!("{RUST_RUNTIME_CODEC}::Bounded<{container}, {bounds}>")
}

/// The string and byte string entries of the map `m` as the storage macro takes
/// them ([`rust_storage_field`]): each one a profile answers for, held by
/// `Inline` at what a storing form holds of it ([`CborEntry::storage_bytes`]),
/// which every such entry has, since each carries its bound in its type
/// (docs/adr/0101, section 1.3). A map with no owned mirror
/// ([`rust_owned_mirror`]) declares none.
pub(crate) fn rust_storage_fields(m: &CodecModel) -> Vec<serde_json::Value> {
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

/// The expression that builds the present value of `e` for the Rust owned mirror
/// from the view's field `field` and the origin parameter: a string or a byte
/// string through what the profile answers for the entry's tag (`OriginStr` by
/// `str_from` or `OriginBytes` by `bytes_from`, at the entry's capacity), an entry
/// that may be absent built only when present, and any other entry moved as
/// `try_into_owned_in` moves it. A fallible build is written with its `?`, so the
/// expression is the field's value.
fn rust_owned_origin_expr(m: &CodecModel, e: &CborEntry, field: &str) -> String {
    let (kind, constructor, held, held_as) = match e.leaf_type() {
        Some(SceType::String) => ("Str", "str_from", "from_built_text", "as_str"),
        Some(SceType::Bytes) => ("Bytes", "bytes_from", "from_built", "as_slice"),
        _ => return field.to_string(),
    };
    // The container the profile holds the entry in builds itself from the
    // view's bytes and the origin, and the bounds check the length it built
    // once (`Bounded::from_built`).
    let tag = rust_storage_tag(&m.name, &e.id);
    let build = |arg: &str| {
        format!(
            "{RUST_RUNTIME_CODEC}::Bounded::{held}(<{RUST_STORAGE_PARAM} as {RUST_RUNTIME_CODEC}::Origin{kind}<{tag}>>::{constructor}({ORIGIN_PARAM}, {arg}.into_inner().{held_as}()))",
        )
    };
    if e.is_required() {
        format!("{}?", build(field))
    } else {
        format!("{field}.map(|_v| {}).transpose()?", build("_v"))
    }
}

/// The carrier type of the enum `alias` names, as the import resolved it.
pub(crate) fn enum_carrier(imports: &[ImportContext], alias: &str) -> Option<SceType> {
    imports
        .iter()
        .find(|i| i.kind == "enum" && i.alias == alias)
        .and_then(|i| i.enum_underlying.clone())
}

/// The context every backend's template reads: one entry per map entry, in
/// declaration order and in key order, and the count of required entries.
/// `value_type` is this backend's type for one value of the entry; the
/// templates wrap it as their language makes an entry optional.
fn common_context(
    l: &LangCtx,
    m: &CodecModel,
    imports: &[ImportContext],
    value_type: impl Fn(&CborEntry) -> String,
) -> Result<serde_json::Map<String, serde_json::Value>, ForgeError> {
    let mut ctx = l.base_context(&m.name);
    // A record a list holds is the payload type of its event schema's own unit
    // ([`record_payload_type`]), so that unit is brought into scope as an enum's
    // is.
    l.insert_imports(&mut ctx, imports);
    let mut entries: Vec<serde_json::Value> = Vec::new();
    for e in &m.cbor_entries {
        let mut entry = serde_json::json!({
            "name": l.codec_field_id(&e.id),
            "key": e.key,
            // What a template branches on is whether the map must hold the key:
            // the entry is of a bare type (docs/adr/0055, section 8).
            "required": e.is_required(),
            "kind": kind(e),
            "value_type": value_type(e),
            "length": e.length,
            "max_size": e.size_bound(),
            "max": e.leaf_type().and_then(int_max),
        });
        // A list of records is read as an array of at least its lower count
        // and at most its bound, each record by the codec's own read of it.
        if let Some(list) = record_list(e) {
            let (decode, encode) = record_codec_fns(l.language(), &m.name, list.record);
            entry["record_type"] = record_payload_type(l.language(), imports, list.record).into();
            entry["record_decode_fn"] = decode.into();
            entry["record_encode_fn"] = encode.into();
            entry["list_max"] = list.max.into();
            entry["list_min"] = list.min.into();
        }
        if let Some(SceType::Enum(r)) = e.leaf_type() {
            let carrier = enum_carrier(imports, &r.alias).ok_or_else(|| {
                ForgeError::from(GenerateError::unsupported_at(
                    format!(
                        "codec '{}': entry '{}' names enum '{}', whose import resolved no carrier",
                        m.name, e.id, r.alias
                    ),
                    m.source_location.clone(),
                ))
            })?;
            entry["enum_from_underlying"] = l.enum_from_underlying(&r.alias).into();
            entry["enum_to_underlying"] = l.codec_carrier_expr(leaf(e), "v").into();
            entry["enum_is_open"] = l.enum_is_open(&r.alias).into();
            entry["carrier_type"] = l.type_name(&carrier).into_owned().into();
            // A signed carrier's number is written and read as a CBOR integer
            // of either sign, major type 1 below zero, within the carrier's
            // range (docs/adr/0101, section 2.1); an unsigned one's as an
            // unsigned integer, within its largest (`max`).
            entry["carrier_signed"] = matches!(
                carrier,
                SceType::Int8 | SceType::Int16 | SceType::Int32 | SceType::Int64
            )
            .into();
            entry["max"] = int_max(&carrier).into();
        }
        entries.push(entry);
    }
    let required = m.cbor_entries.iter().filter(|e| e.is_required()).count();
    ctx.insert("required_count".into(), required.into());
    ctx.insert(
        "optional_count".into(),
        (m.cbor_entries.len() - required).into(),
    );
    ctx.insert("entries".into(), entries.into());
    Ok(ctx)
}

/// Render `ctx` with `entries_by_key` beside `entries`: the same entries in
/// the order the plan writes them, ascending key (RFC 8949 §4.2.1;
/// [`CborPlan::by_key`]) — `entries` keeps the author's declaration order.
/// Taken here, after a backend has added its own fields to each entry, so the
/// two lists never disagree about what an entry carries.
fn render_in_key_order(
    l: &LangCtx,
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    mut ctx: serde_json::Map<String, serde_json::Value>,
) -> Result<String, ForgeError> {
    let by_key: Vec<serde_json::Value> = match ctx.get("entries") {
        Some(serde_json::Value::Array(entries)) => plan
            .by_key
            .iter()
            .filter_map(|&at| entries.get(at).cloned())
            .collect(),
        _ => Vec::new(),
    };
    ctx.insert("entries_by_key".into(), by_key.into());
    l.render(env, "codec_cbor", ctx)
}

fn render_kotlin(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::Kotlin, imports);
    // What the decode reads each entry into before the value holds it: a list
    // of records a `List` of the schema's payload.
    let mut ctx = common_context(&l, m, imports, |e| match e.leaf_type() {
        Some(present) => l.type_name(present).into_owned(),
        None => format!("List<{}>", record_type_of(&l, imports, e)),
    })?;
    // Each field of a record as the schema's Kotlin unit holds it: a text in a
    // `String`, a byte string in a `ByteArray`.
    insert_cbor_records(&l, plan, imports, &mut ctx, &|ty| {
        scalar_record_field_type(&l, ty)
    })?;
    // docs/adr/0081 step 4: the map is printed from its plan, each text, byte
    // string and list of records held in the value class of its bound and
    // encoded over any source; the value's property is declared as the
    // printer holds it, a required entry at its class's default and an
    // optional one absent (`null`), and the decode makes it as the printer
    // says.
    let (printed, declared) = crate::forge::generator::kotlin_cbor_printed(plan, imports);
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            let (ty, default, made) = &declared[&e.id];
            entry["field_type"] = ty.clone().into();
            entry["default"] = default.clone().into();
            entry["made"] = made.clone().into();
        }
    }
    ctx.insert("kotlin_source".into(), printed);
    render_in_key_order(&l, env, plan, ctx)
}

/// The type of a record the list entry `e` holds, as `l`'s language names it
/// ([`record_payload_type`]); empty for a leaf entry, which no caller asks.
fn record_type_of(l: &LangCtx, imports: &[ImportContext], e: &CborEntry) -> String {
    record_list(e)
        .map(|list| record_payload_type(l.language(), imports, list.record))
        .unwrap_or_default()
}

/// The type a record's field is held in where the schema's unit holds each
/// field as the language names its type ([`LangCtx::type_name`]): a text, a
/// byte string and a number alike. Empty for a type no record field is, which
/// a compile refused before any backend renders.
fn scalar_record_field_type(l: &LangCtx, ty: &ValueType) -> String {
    match ty {
        ValueType::Scalar(t) => l.type_name(t).into_owned(),
        ValueType::Text { .. } | ValueType::Regexp { .. } => {
            l.type_name(&SceType::String).into_owned()
        }
        ValueType::Bytes { .. } => l.type_name(&SceType::Bytes).into_owned(),
        ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => String::new(),
    }
}

fn render_swift(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::Swift, imports);
    // Owned values, as every Swift codec holds them: a text string is a `String` and a byte string a
    // `[UInt8]`. A required entry starts at its type's zero, an enum at its first declared variant,
    // and is filled in by decode; an optional one starts absent, so `{Name}()` is the infallible
    // initializer every codec offers. A list of records is an array of the schema's payload, which
    // carries no bound: the encode refuses a count past it, and a required one starts empty.
    let mut ctx = common_context(&l, m, imports, |e| match e.leaf_type() {
        Some(present) => l.type_name(present).into_owned(),
        None => format!("[{}]", record_type_of(&l, imports, e)),
    })?;
    // Each field of a record as the schema's Swift unit holds it: a text in a `String`, a byte
    // string in a `[UInt8]`.
    insert_cbor_records(&l, plan, imports, &mut ctx, &|ty| {
        scalar_record_field_type(&l, ty)
    })?;
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            entry["default"] = if !e.is_required() {
                "nil".to_string()
            } else {
                match (kind(e), e.leaf_type()) {
                    ("bool", _) => "false".to_string(),
                    ("text", _) => "\"\"".to_string(),
                    ("bytes" | "bytes_exact" | "record_list", _) => "[]".to_string(),
                    ("enum", Some(SceType::Enum(r))) => l.enum_default_expr(&r.alias),
                    _ => "0".to_string(),
                }
            }
            .into();
            // The common context spells the conversion of an enum's value as the variable `v`; the
            // Swift template names the value it writes `value`.
            if let Some(present @ SceType::Enum(r)) = e.leaf_type() {
                entry["enum_to_underlying"] = l.codec_carrier_expr(present, "value").into();
                // An open enum is a struct over its carrier that holds any number, whose
                // `fromUnderlying` is total; a closed enum answers nil for a number no variant
                // declares, which a decode refuses.
                entry["enum_is_open"] = l.enum_is_open(&r.alias).into();
            }
            // A negative number is no CBOR unsigned integer, which encode refuses and does not wrap.
            entry["signed"] = matches!(
                e.leaf_type(),
                Some(SceType::Int8 | SceType::Int16 | SceType::Int32 | SceType::Int64)
            )
            .into();
        }
    }
    render_in_key_order(&l, env, plan, ctx)
}

fn render_cpp(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::Cpp, imports);
    // The header's context: the namespace, the guard, the imports a record's
    // payload type and a union's type are brought into scope by, and the
    // refusal of an entry whose enum resolved no carrier, which every backend
    // makes. The printer spells every entry's type, so the template reads none
    // of them: a leaf's is the language's, and a list's, a record's and a
    // union's is the printer's alone.
    let mut ctx = common_context(&l, m, imports, |e| {
        e.leaf_type()
            .map(|present| l.type_name(present).into_owned())
            .unwrap_or_default()
    })?;
    // docs/adr/0081 step 4, docs/adr/0101 Landing order step 4b: the map is
    // printed from its plan, its entries presented through accessors and
    // encoded over any source, a list, a record and a union lent in the type a
    // schema unit holds it in.
    ctx.insert(
        "cpp_source".into(),
        crate::forge::generator::cpp_cbor_printed(plan, imports).into(),
    );
    l.render(env, "codec_cbor", ctx)
}

fn render_go(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::Go, imports);
    // Owned values, as every Go codec holds them. An optional entry is the one
    // optional type (docs/adr/0055, section 5), so an absent byte string and a
    // present empty one stay two values; a required one is the value itself.
    // A list of records is a slice of the schema's payload, which carries no
    // bound: the encode refuses a count past it.
    let mut ctx = common_context(&l, m, imports, |e| match e.leaf_type() {
        Some(present) => l.type_name(present).into_owned(),
        None => format!("[]{}", record_type_of(&l, imports, e)),
    })?;
    // Each field of a record as the schema's Go unit holds it: a text in a
    // `string`, a byte string in a `[]byte`.
    insert_cbor_records(&l, plan, imports, &mut ctx, &|ty| {
        scalar_record_field_type(&l, ty)
    })?;
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            let value_type = entry["value_type"].as_str().unwrap_or_default().to_string();
            let optional = l.codec_optional_of(&value_type);
            // A decode holds every entry it reads as an optional value until
            // the map has been read to its end: a key given twice, and a
            // required key that was never given, are told from the value.
            entry["held_type"] = optional.clone().into();
            entry["field_type"] = if e.is_required() {
                value_type
            } else {
                optional
            }
            .into();
            // A required enum starts at its first declared variant, as the
            // other backends' do: a closed set need not declare the zero Go
            // would otherwise start it at.
            entry["init"] = match e.leaf_type() {
                Some(SceType::Enum(r)) if e.is_required() => l.enum_default_expr(&r.alias),
                _ => String::new(),
            }
            .into();
        }
    }
    render_in_key_order(&l, env, plan, ctx)
}

fn render_c(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::C11, imports);
    // A number, a `bool`, a text, a byte string and an enum are each its
    // language's type; what any other entry is held in the printer spells.
    let mut ctx = common_context(&l, m, imports, |e| {
        e.leaf_type()
            .map(|present| l.type_name(present).into_owned())
            .unwrap_or_default()
    })?;
    crate::forge::generator::insert_c_codec_symbols(&mut ctx, &m.name);
    // docs/adr/0081 step 4, docs/adr/0101 Landing order step 4f: a signed
    // integer, a float, a list, a record and a union are printed from the plan,
    // each read in place into the type a schema unit holds it in, a list a
    // fixed array of its bound beside its length, a record its schema's payload
    // struct and a union its unit's struct; the records and unions the entries
    // reach are read, written and checked by functions of the codec's own.
    let printed = crate::forge::generator::c11_cbor_printed(plan, imports);
    // A required text or byte string is a fixed array of its capacity beside
    // its length (the capacity is the deployment's or the bound its type
    // states, docs/adr/0101 section 1.3), an exact-length one an array of that
    // length alone. A read refuses a length past the bound as a frame of no
    // protocol and one past the capacity as one this node cannot hold
    // (docs/adr/0077 §7), so the bound is written apart, `SIZE_MAX` for an
    // exact byte string, whose length is its bound. An entry that may be
    // absent is the struct `sce/c/forge/optional.h` declares for its element
    // (docs/adr/0055, section 5), the one a statechart's variable of the same
    // type is held in: its value is the member `value`, a text the buffer of
    // its bound and a byte string that buffer and its length. The template
    // reads each entry through the member paths set here, so the one place
    // that knows how an entry is held is this one.
    let mut declarations: Vec<String> = printed.declarations;
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for ((entry, e), statements) in entries.iter_mut().zip(&m.cbor_entries).zip(printed.entries)
        {
            let name = entry["name"].as_str().unwrap_or_default().to_string();
            let capacity = e.storage_bytes();
            entry["capacity"] = capacity.into();
            entry["bound"] = e
                .size_bound()
                .map_or_else(|| "SIZE_MAX".to_string(), |max| format!("{max}U"))
                .into();
            let optional = !e.is_required();
            entry["present_ref"] = format!("{name}.present").into();
            if let Some(statements) = statements {
                entry["decode_stmts"] = statements.decode.into();
                entry["encode_stmts"] = statements.encode.into();
                entry["check_stmts"] = statements.check.into();
                // A list, a record and a union are held in the type the
                // printer spells, an optional one's `present` flag inside it.
                if let Some(field_type) = statements.field_type {
                    entry["field_type"] = field_type.into();
                    continue;
                }
            }
            let value = if optional {
                let held = l.c11_codec_optional(leaf(e), capacity);
                if !held.declaration.is_empty() && !declarations.contains(&held.declaration) {
                    declarations.push(held.declaration);
                }
                entry["field_type"] = held.type_name.into();
                format!("{name}.value")
            } else {
                name.clone()
            };
            let (data, len) = match (leaf(e), optional) {
                (SceType::String, true) => (format!("{value}.data"), None),
                (SceType::Bytes, true) => (format!("{value}.data"), Some(format!("{value}.len"))),
                (SceType::String | SceType::Bytes, false) => {
                    (name.clone(), Some(format!("{name}_len")))
                }
                _ => (value.clone(), None),
            };
            entry["value_ref"] = value.clone().into();
            entry["data_ref"] = data.into();
            entry["len_ref"] = len.into();
            // C11's encode reads the value in place rather than binding it,
            // so the conversion is spelled over the struct member.
            if matches!(leaf(e), SceType::Enum(_)) {
                entry["enum_to_underlying"] = l
                    .codec_carrier_expr(leaf(e), &format!("self->{value}"))
                    .into();
            }
        }
    }
    ctx.insert("optional_declarations".into(), declarations.into());
    ctx.insert("cbor_composites".into(), printed.composites.into());
    // What this node's encode writes at most, `C` of the codec (docs/adr/0101,
    // section 4.1): each string at what it holds, the deployment's capacity
    // where it gives one.
    let max_encoded_bytes = max_encoded_bytes(
        m,
        Measured::Held,
        &crate::forge::generator::import_type_scope(imports),
    )
    .expect(
        "a compile refuses a CBOR codec whose enum or record does not resolve or whose size \
         is past 2^64 - 1 bytes before any language renders it",
    );
    ctx.insert("max_encoded_bytes".into(), max_encoded_bytes.into());
    render_in_key_order(&l, env, plan, ctx)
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
pub(crate) fn max_encoded_bytes(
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

fn render_python(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let m = plan.model;
    let l = LangCtx::new(Language::Python, imports);
    // A list of records is a `list` of the schema's payload, which carries no
    // bound: the encode refuses a count past it.
    let mut ctx = common_context(&l, m, imports, |e| match e.leaf_type() {
        Some(present) => l.type_name(present).into_owned(),
        None => format!("list[{}]", record_type_of(&l, imports, e)),
    })?;
    // Each field of a record as the schema's Python unit holds it: a text in a
    // `str`, a byte string in `bytes`, a number in an `int`.
    insert_cbor_records(&l, plan, imports, &mut ctx, &|ty| {
        scalar_record_field_type(&l, ty)
    })?;
    // docs/adr/0081 step 4: the map is printed from its plan, each entry held
    // in the class of its bound or width and encoded over any source; the
    // value's field is declared as the printer holds it, a required entry at
    // its class's default and an optional one absent (`None`).
    let (printed, declared) = crate::forge::generator::python_cbor_printed(plan, imports);
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            let (ty, default) = &declared[&e.id];
            entry["field_type"] = ty.clone().into();
            entry["default"] = default.clone().into();
        }
    }
    ctx.insert("python_source".into(), printed);
    ctx.insert(
        "has_closed_enum".into(),
        m.cbor_entries
            .iter()
            .any(|e| matches!(e.leaf_type(), Some(SceType::Enum(r)) if !l.enum_is_open(&r.alias)))
            .into(),
    );
    render_in_key_order(&l, env, plan, ctx)
}

fn render_rust(
    env: &minijinja::Environment,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Rust, imports);
    render_in_key_order(&l, env, plan, rust_context(&l, plan, imports, options)?)
}

/// The origin-aware projection of the Rust owned mirror, `try_into_owned_in_origin`
/// (`--owned-origin`), as the text that follows the module the default output is,
/// or `None` for a map with no mirror, which has no projection to add.
///
/// A template of its own, rendered from the context the module is, because the
/// caller appends it after the codec's source interface: the module without the
/// option is then a prefix of the module with it, the property every other
/// generated owned form holds. The signature, the names and the origin parameter
/// are the positional codec's (`OWNED_IN_ORIGIN_FN`, `ORIGIN_PARAM`).
pub fn render_rust_owned_origin(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<Option<String>, ForgeError> {
    if !rust_owned_mirror(m) {
        return Ok(None);
    }
    let l = LangCtx::new(Language::Rust, imports);
    let plan = CborPlan::of(m, imports);
    let mut ctx = rust_context(&l, &plan, imports, options)?;
    ctx.insert("owned_in_origin_fn".into(), OWNED_IN_ORIGIN_FN.into());
    ctx.insert("origin_param".into(), ORIGIN_PARAM.into());
    ctx.insert(
        "origin_ref_type".into(),
        format!("&<{RUST_STORAGE_PARAM} as {RUST_RUNTIME_CODEC}::OriginStorage>::Origin").into(),
    );
    // What the projection asks of the profile is the codec's `{Codec}Origin`,
    // which the template declares beside it (`insert_rust_storage` says what it
    // asks): every string and byte string built from the origin by the
    // container the profile holds it in.
    ctx.insert(
        "origin_generics_impl".into(),
        format!("<{RUST_STORAGE_PARAM}: {}>", rust_origin_trait(&m.name)).into(),
    );
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            let field = format!("self.{}", entry["name"].as_str().unwrap_or_default());
            entry["owned_origin_expr"] = rust_owned_origin_expr(m, e, &field).into();
        }
    }
    l.render(env, "codec_cbor_origin", ctx).map(Some)
}

/// The context the Rust module is rendered from, with the owned mirror's names and
/// each entry's owned type when the map has a mirror.
fn rust_context(
    l: &LangCtx,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<serde_json::Map<String, serde_json::Value>, ForgeError> {
    let m = plan.model;
    // A string or byte string is a view of the input, so the struct borrows
    // only when one of its entries does. A list of records owns what it holds.
    let borrows = m
        .cbor_entries
        .iter()
        .any(|e| matches!(e.leaf_type(), Some(SceType::String | SceType::Bytes)));
    let mut ctx = common_context(l, m, imports, |e| rust_view_value_type(l, imports, e, "'a"))?;
    // Each record and union document the entries reach, at any depth, read,
    // written and, where a value of it can be refused, checked by functions of
    // the module's own, named for the document and shared wherever it is met
    // (docs/adr/0101, section 5.1). The plan says every order they write in.
    ctx.insert(
        "rust_composites".into(),
        crate::forge::generator::rust_cbor_composites(plan).into(),
    );
    // The documents those functions name that the codec does not import
    // itself (an enum a record holds, a union's records), each brought in by
    // the line the import identity writes for an import of it: the sibling
    // module, or the module the build names for the document (docs/adr/0174,
    // D1), so no line here spells a path of its own. A module one of the
    // codec's own imports brings in under the same name is not brought in
    // twice.
    let reached: Vec<String> = crate::forge::generator::rust_cbor_reached_modules(plan)
        .into_iter()
        .filter(|module| {
            !imports
                .iter()
                .any(|i| !i.is_stateful && i.namespace == *module)
        })
        .map(|module| {
            crate::forge::generator::forge_import_identity(&module, &Language::Rust, false, options)
                .include_stmt
        })
        .collect();
    ctx.insert("reached_uses".into(), reached.into());
    // docs/adr/0065: whether the encode can refuse a value, which decides what
    // `encode` and `encode_to_vec` return.
    ctx.insert("encode_may_fail".into(), (!plan.totality.is_total()).into());
    // docs/adr/0137, amendment of 2026-12-13: a map its document states is
    // exchanged per link is decoded by functions out of line and cold.
    ctx.insert("frame_read_cold".into(), m.frequency.is_per_link().into());
    if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
        for (entry, item) in entries.iter_mut().zip(&plan.entries) {
            // A signed integer, a float, a list, a record and a union are read
            // by the expression the plan's shape prints: a list, a record and a
            // union into the type a schema unit holds it in (section 5.3).
            match kind(item.entry) {
                "int" | "float" => {
                    entry["decode_expr"] =
                        crate::forge::generator::rust_cbor_decode(&item.value, "&mut c").into();
                }
                "record_list" | "composed" => {
                    entry["kind"] = "composed".into();
                    entry["decode_expr"] =
                        crate::forge::generator::rust_cbor_decode(&item.value, "&mut c").into();
                    // Whether the type it is held in is `Copy`, which the
                    // mirror's `as_borrowed` copies rather than clones.
                    entry["copied"] =
                        crate::forge::generator::rust_cbor_composed_is_copy(&item.value).into();
                }
                _ => {}
            }
        }
        for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
            let value_type = entry["value_type"].as_str().unwrap_or_default().to_string();
            entry["field_type"] = if entry["required"].as_bool() == Some(true) {
                value_type
            } else {
                l.codec_optional_of(&value_type)
            }
            .into();
            // A string or byte string held within its bounds is made through
            // the type's one door once read, as what the frame lends
            // (docs/adr/0180, D2), and the door's refusal is the error the read
            // gives for the same value (docs/adr/0077 §3).
            if rust_bound_args(e).is_some() {
                let refusal = if kind(e) == "bytes_exact" {
                    "CborWrongLength"
                } else {
                    "CborOutOfRange"
                };
                entry["bounded_refusal"] = refusal.into();
                entry["bounded_lend"] =
                    crate::forge::generator::rust_frame_lend(kind(e) == "text").into();
            }
        }
    }
    ctx.insert("lifetime".into(), if borrows { "<'a>" } else { "" }.into());
    ctx.insert(
        "cursor_lifetime".into(),
        if borrows { "'a" } else { "'_" }.into(),
    );
    // A value made by `new` holds every required entry at its type's default,
    // which a record's payload type and a union's type do not declare: a map
    // that requires one has no such value, and no `new`.
    let defaults = plan.entries.iter().all(|item| {
        !item.required || !matches!(item.value, CborShape::Record(_) | CborShape::Union(_))
    });
    ctx.insert("derives_default".into(), defaults.into());
    let derives = crate::rust_derive_policy::RustDeriveCategory::CodecStruct;
    ctx.insert(
        "codec_struct_derives_attr".into(),
        if defaults {
            format!("#[derive(Default, {})]", derives.derives().join(", "))
        } else {
            derives.derives_attr()
        }
        .into(),
    );
    // The owned mirror: only a map that borrows and can name a capacity for each
    // string and byte string it holds has one (`rust_owned_mirror`). The names are
    // the positional codec's, so a consumer reaches either mirror the same way.
    let mirror = rust_owned_mirror(m);
    ctx.insert("emit_owned".into(), mirror.into());
    if mirror {
        let storage = rust_storage_trait(&m.name);
        insert_rust_storage(&mut ctx, &m.name, rust_storage_fields(m), &[], false);
        // The mirror defaults to the build's profile only where `Inline`, that
        // profile on the heap-free tier, holds the map: a struct's default is
        // checked against its bound (docs/adr/0077 §7).
        let default_holds = crate::forge::generator::codec_inline_holds(m, imports);
        ctx.insert("default_profile_holds".into(), default_holds.into());
        let default = if default_holds {
            format!(" = {RUST_RUNTIME_CODEC}::DefaultStorage")
        } else {
            String::new()
        };
        ctx.insert(
            "owned_generics_decl".into(),
            format!("<{RUST_STORAGE_PARAM}: {storage}{default}>").into(),
        );
        ctx.insert(
            "owned_generics_impl".into(),
            format!("<{RUST_STORAGE_PARAM}: {storage}>").into(),
        );
        ctx.insert(
            "owned_generics_args".into(),
            format!("<{RUST_STORAGE_PARAM}>").into(),
        );
        let name = crate::filters::to_pascal_case(m.name.clone());
        ctx.insert(
            "owned_in_generics".into(),
            format!("<{RUST_STORAGE_PARAM}: {name}From<'a>>").into(),
        );
        ctx.insert(
            "codec_storage_path".into(),
            format!("for<'x> {name}From<'x>").into(),
        );
        ctx.insert(
            "codec_owned_derives_attr".into(),
            crate::rust_derive_policy::RustDeriveCategory::CodecStruct
                .derives_attr()
                .into(),
        );
        if let Some(serde_json::Value::Array(entries)) = ctx.get_mut("entries") {
            for (entry, e) in entries.iter_mut().zip(&m.cbor_entries) {
                let owned = rust_owned_value_type(l, m, imports, e);
                entry["storage_tag"] = rust_storage_tag(&m.name, &e.id).into();
                entry["owned_field_type"] = if e.is_required() {
                    owned
                } else {
                    l.codec_optional_of(&owned)
                }
                .into();
            }
        }
    }
    Ok(ctx)
}

/// The type a backend holds a field of a record a CBOR list holds in, by the
/// field's type in the one grammar: each of the types [`record_field`] admits,
/// and empty for any other, which a compile refused before any backend renders.
type RecordFieldType<'a> = &'a dyn Fn(&ValueType) -> String;

/// Insert `cbor_records` into `ctx`: each record the lists of `plan` hold, as
/// a backend's template declares it in the codec's own scope
/// ([`record_contexts`]), each field held in the type `field_type` spells.
fn insert_cbor_records(
    l: &LangCtx,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
    ctx: &mut serde_json::Map<String, serde_json::Value>,
    field_type: RecordFieldType<'_>,
) -> Result<(), ForgeError> {
    ctx.insert(
        "cbor_records".into(),
        record_contexts(l, plan, imports, field_type)?.into(),
    );
    Ok(())
}

/// Each record the lists of `plan` hold, once, in the order the entries first
/// name them, as every backend's template reads and writes it: the payload type
/// its event schema's own unit declares ([`record_payload_type`]), read and
/// written by functions of the codec's own ([`record_codec_fns`]), each field
/// named as that unit names it and held in the type `field_type` spells, which
/// is the unit's; its fields in the schema's order, and the same fields in the
/// order its map writes them, which the plan decides
/// ([`CborRecord::fields_by_key`]). A field carries its key, the id as text, as
/// a quoted literal every backend reads alike (an id is an XML name, so it
/// holds no quote, backslash or `$`) and its length in bytes; the kind its wire
/// form is, the bound of a text or a byte string, and the largest number an
/// unsigned integer holds; and, for a field a later revision of the schema
/// added, the bytes of the value a map that lacks its key reads in its place
/// (`default_cbor`, [`crate::forge::encode_plan::CborField::default`]), which
/// the template reads with the field's own reader, `null` for any other.
///
/// A compile refuses a record no import resolves before any language renders
/// ([`unheld_value`]), and [`render`] one with a field these printers do not
/// write ([`record_list_unlowered`]); the refusal here is that one, for a
/// caller that renders the module directly.
fn record_contexts(
    l: &LangCtx,
    plan: &CborPlan<'_>,
    imports: &[ImportContext],
    field_type: RecordFieldType<'_>,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    let m = plan.model;
    let scope = crate::forge::generator::import_type_scope(imports);
    let lang = l.language();
    if let Some(why) = record_list_unlowered(m, &scope) {
        return Err(ForgeError::from(GenerateError::unsupported_at(
            format!("codec '{}': {why}", m.name),
            m.source_location.clone(),
        )));
    }
    let field = |f: &CborField| -> serde_json::Value {
        let (kind, bound) =
            record_field(&f.ty).expect("record_list_unlowered refused a field no codec writes");
        let largest = match &f.ty {
            ValueType::Scalar(t) => int_max(t),
            ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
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
        };
        serde_json::json!({
            "name": crate::forge::generator::event_schema_field_ident(&f.id, lang),
            "key": f.id,
            "key_literal": format!("{:?}", f.id),
            "key_len": f.id.len(),
            "kind": kind,
            "max": bound,
            "int_max": largest,
            "value_type": field_type(&f.ty),
            // The bytes a map that lacks the field's key reads in its place, for
            // a field a later revision of the schema added (docs/adr/0044).
            "default_cbor": f.default,
        })
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for item in &plan.entries {
        let Some(record) = item.value.listed_record() else {
            continue;
        };
        if seen.contains(&record.alias.as_str()) {
            continue;
        }
        seen.push(&record.alias);
        let (decode_fn, encode_fn) = record_codec_fns(lang, &m.name, &record.alias);
        out.push(serde_json::json!({
            "type_name": record_payload_type(lang, imports, &record.alias),
            "decode_fn": decode_fn,
            "encode_fn": encode_fn,
            "alias": record.alias,
            "schema": record.name,
            "field_count": record.fields.len(),
            "fields": record.fields.iter().map(field).collect::<Vec<_>>(),
            "fields_by_key": record.fields_by_key().map(field).collect::<Vec<_>>(),
        }));
    }
    Ok(out)
}
