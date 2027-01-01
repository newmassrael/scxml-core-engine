// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The generated host interface of a typed host-run `<invoke>` (SCE Accepted
//! Subset §2.12).
//!
//! `sce:request` and `sce:result` make an invocation's request and its
//! completion records. The engine's contract stays the generic one — a
//! registered handler receives `HostInvokeEvent`s whose params are text,
//! and a completion is `complete_host_invoke` with the record's JSON — so
//! what this generates sits ABOVE it:
//!
//! - one record struct per typed request and result;
//! - per declared `type` the document types an invoke of, an invoker
//!   interface with `start_<id>` / `cancel_<id>` taking and returning those
//!   records, never text;
//! - an adapter that registers that interface as the type's generic handler,
//!   dispatching by invoke id, and hands an invoke of the same type that is
//!   NOT typed to a fallback handler the host supplies with it;
//! - a typed completion for a typed result: `complete_invoke_<id>` where it
//!   stands among the engine's own functions ([`COMPLETION_HALF`]), and a
//!   function of the module or package elsewhere.
//!
//! The adapter's reading of a request cannot fail: every value was held to
//! its field where the invocation started (the generated start site calls
//! the runtime's `request_field_wire`), and what the adapter parses is the
//! text that check produced.
//!
//! A request is text, and holds no field that may be absent
//! (`typed_invoke::validate` refuses one by name). A result is the record's
//! JSON, which spells an absent value `null`, so a result's field may be
//! `optional<T>` (docs/adr/0055, section 4): the record holds it in the
//! backend's one optional type, and its `wire` writes `null` for an absent
//! value and what the field is written as otherwise.

use crate::{letter_case, literal_escape};
use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::GenerateError;
use crate::forge::model::{EntryField, EntrySchema, EntryType, SceType};
use crate::forge::static_lowering::StaticEnumType;
use crate::language::Language;
use crate::model::{Invoke, SCXMLModel};

mod composed_record;

/// Why the renderers of the lanes other than Rust and C++ never meet an enum
/// field of a host-run record: a result's is refused where the document is
/// parsed ([`crate::forge::typed_invoke::validate`]) but the completion of a
/// call of a seam, which Rust, C11 and C++ make
/// ([`crate::forge::seam_call::refuse_unserved`]) and C11 writes apart from
/// the records a host reads ([`c11_seam_result`]), and a request's where a
/// machine is written for such a lane
/// ([`crate::forge::standard_host::refuse_enum_request_fields`]).
const ENUM_FIELD_NOT_HERE: &str = "an enum field of a host-run record reaches only the Rust and \
     C++ renderers: typed_invoke::validate refuses one in a result, and \
     standard_host::refuse_enum_request_fields one in a request on every other lane";

/// The half a typed completion is spelled behind where it stands among the
/// engine's own functions: a function of the Rust engine (through
/// `<Machine>HostInvokers`) and of the C11 machine, in snake_case, and in
/// camelCase ([`COMPLETION_HALF_CAMEL`], [`POSTED_COMPLETION_HALF`]) a member
/// of the C++ and the Kotlin machine, which extend their engine.
///
/// A name built from an invoke's id ends in the id, behind a half that begins
/// no other name the lane builds from one and no function the lane fixes
/// (docs/adr/0213, "What a lane builds from an invoke's id", step 8b).
/// `complete_` began the engine's own `complete_host_invoke`,
/// `complete_host_invoke_from`, `complete_host_invoke_in`, `complete_seam_call`
/// and `complete_link_dial`, so a typed `<invoke id="host_invoke">` was handed a
/// function of the engine's: one the host's call by method syntax reached
/// instead of its own on Rust, one that hid the engine's on C++, and one
/// defined twice on C11. No function of an engine begins `complete_invoke_`.
/// Go, Swift and Python write the completion as a function of the package or
/// module, where nothing fixed begins with the half it has.
pub const COMPLETION_HALF: &str = "complete_invoke_";

/// [`COMPLETION_HALF`] as the C++ and the Kotlin machine spell a member.
pub const COMPLETION_HALF_CAMEL: &str = "completeInvoke";

/// The half the C++ and the Kotlin machine spell the completion posted from
/// another thread behind ([`COMPLETION_HALF`]).
pub const POSTED_COMPLETION_HALF: &str = "postCompleteInvoke";

/// The half a host registers a typed invoker behind where the registration
/// stands among the engine's own functions: a function of the Rust engine
/// (through `<Machine>HostInvokers`) and of the C11 machine, and in camelCase
/// ([`REGISTRATION_HALF_CAMEL`]) a member of the Kotlin machine, which extends
/// its engine. The type stands last ([`type_identifier`]).
///
/// Written `register_<type>_invoker`, the type stood between a half and a tail
/// the engine's own registration of a mesh request has
/// (`register_mesh_rpc_invoker`), so an `<invoke type="mesh-rpc">` the host
/// serves was given the engine's function on those three lanes. No function
/// of an engine begins `register_invoker_of_` (docs/adr/0213, step 8c). C++
/// and Python keep `register<Type>Invoker` and `register_<type>_invoker`: the
/// static engine of C++ and a Python module hold no name of that shape, and
/// Go and Swift name the machine in theirs.
pub const REGISTRATION_HALF: &str = "register_invoker_of_";

/// [`REGISTRATION_HALF`] as the Kotlin machine spells a member.
pub const REGISTRATION_HALF_CAMEL: &str = "registerInvokerOf";

/// The half C11 writes the names built from an invoke's `type` behind: the
/// invoker table `<machine>_invoker_of_<type>_t` (its tag `_s`) and the adapter
/// `<machine>_invoker_of_<type>_adapter` ([`c11_invoker_stem`]).
///
/// Written `<machine>_<type>_invoker_adapter`, the type came first in the one
/// namespace C11 has, so a type a typed completion goes on as
/// (`complete-invoke-q`) spelled the completion of another invoke
/// (`<invoke id="q_invoker_adapter">`'s `<machine>_complete_invoke_q_invoker_adapter`),
/// and the registration of a type a link's names go on as (`link-sender-x`)
/// spelled the registration of a link (`x_invoker`'s
/// `<machine>_register_link_sender_x_invoker`). No other name C11 builds from
/// a document name, and no name it fixes, begins `invoker_of_`.
pub const C11_INVOKER_HALF: &str = "invoker_of_";

/// The identifier the names built from `invoke_type` are spelled from, in
/// snake case: [`crate::model::invoke_type_identifier`], which gives distinct
/// types distinct identifiers. A fold of the type (`to_snake_case`) gave
/// `camera.v1`, `camera_v1` and `camera-v1` one name.
pub fn type_identifier(invoke_type: &str) -> String {
    crate::model::invoke_type_identifier(invoke_type)
}

/// [`type_identifier`] in Pascal case, as a type or a camelCase member is
/// written from it.
fn type_pascal_identifier(invoke_type: &str) -> String {
    letter_case::to_pascal_case(type_identifier(invoke_type))
}

/// What C11 writes the invoker table and the adapter of `invoke_type` from, in
/// the machine whose symbol stem is `sm`: the table is the stem and `_t`, its
/// tag the stem and `_s`, the adapter the stem and `_adapter`
/// ([`C11_INVOKER_HALF`]).
pub fn c11_invoker_stem(sm: &str, invoke_type: &str) -> String {
    format!("{sm}_{C11_INVOKER_HALF}{}", type_identifier(invoke_type))
}

/// What C11 declares for the record `what` (`Request` or `Result`) of the
/// typed invocation whose identifier is `field_suffix`, in the machine whose
/// symbol stem is `sm`, without its last part: the type is the stem and `_t`,
/// its tag the stem and `_s`, and a result's writer the stem and `_wire`.
///
/// C has one namespace for every name of a machine, so the id stands behind a
/// half of its own, `invoke_` (docs/adr/0213, step 8b). Written as
/// `<machine>_<id>_request_t`, the id came first, and the type was one the
/// machine fixes (`<machine>_host_request_t`, for `<invoke id="host">`) or one
/// another invoke's completion spells (`<invoke id="complete_x">`'s request
/// was `<invoke id="x_request_t">`'s completion).
pub fn c11_record_stem(sm: &str, field_suffix: &str, what: &str) -> String {
    format!(
        "{sm}_invoke_{}_{}",
        letter_case::to_snake_case(field_suffix.to_string()),
        what.to_ascii_lowercase()
    )
}

/// One host-run `<invoke>` that names a request or a result record.
pub struct TypedHostInvoke<'m> {
    /// The `type` it names, one the host declared.
    pub invoke_type: &'m str,
    /// Its `id` — required on a typed invoke, so it is the document's own.
    pub invoke_id: &'m str,
    /// The identifier every name generated for it is built from
    /// ([`crate::model::invoke_identifier`]): distinct ids, distinct names.
    /// [`Self::invoke_id`] is what the host is told at run time.
    pub field_suffix: &'m str,
    pub request: Option<&'m EntrySchema>,
    pub result: Option<&'m EntrySchema>,
    /// Every field of the request by its id, in the document's order, with
    /// whether it is a reference to a blob, which is no entry
    /// (docs/adr/0153, D3) and no field of [`Self::request`]. Only the lanes that
    /// hold a reference write one, and every other refuses the document
    /// ([`crate::forge::blob_ref::refuse_unserved`]).
    pub request_fields: Vec<(&'m str, bool)>,
    /// The alias of the result record where it holds a decimal (docs/adr/0162,
    /// D9) or a reference to a blob, neither an entry: [`Self::result`] is `None`
    /// for it. Only the lanes that serve either write one, and every other refuses
    /// the machine ([`crate::forge::standard_host::refuse_decimal_results`],
    /// [`crate::forge::blob_ref::refuse_unserved`]).
    pub composed_result: Option<&'m str>,
}

impl TypedHostInvoke<'_> {
    /// Whether the host completes the invocation with a record.
    fn has_result(&self) -> bool {
        self.result.is_some() || self.composed_result.is_some()
    }
}

/// The records the host-run invokes of `model` name, by alias, each read one entry per
/// field: [`SCXMLModel::entry_records`], and the fields of one entry of a request
/// that holds a reference to a blob too.
pub fn host_records(model: &SCXMLModel) -> BTreeMap<String, EntrySchema> {
    let mut records = model.entry_records();
    for info in host_invokes(model) {
        if !records.contains_key(info.request_record()) {
            records.extend(
                crate::forge::typed_invoke::request_entries(&model.imported_records, info)
                    .map(|entries| (info.request_record().to_string(), entries)),
            );
        }
    }
    records
}

/// The typed host-run invokes of `model`, in document order, each record read one
/// entry per field from `records` ([`host_records`]), but a result that holds a
/// decimal or a reference to a blob, which is named, and the references of a
/// request: a host-run record that holds any other composition is refused where the
/// invoke is judged ([`crate::forge::typed_invoke::validate`]).
pub fn typed_host_invokes<'m>(
    model: &'m SCXMLModel,
    records: &'m BTreeMap<String, EntrySchema>,
) -> Vec<TypedHostInvoke<'m>> {
    host_invokes(model)
        .filter_map(|info| {
            let request = records.get(info.request_record());
            let composed_result = crate::forge::typed_invoke::composed_result(model, info);
            let result = match composed_result {
                Some(_) => None,
                None => records.get(info.result_record()),
            };
            let references = crate::forge::blob_ref::reference_fields(
                &model.imported_type_scope,
                info.request_record(),
            );
            let request_fields = model
                .imported_records
                .get(info.request_record())
                .into_iter()
                .flat_map(|schema| schema.fields.iter())
                .map(|field| (field.id.as_str(), references.contains(&field.id.as_str())))
                .collect();
            let typed = TypedHostInvoke {
                invoke_type: &info.invoke_type,
                invoke_id: &info.base.invoke_id,
                field_suffix: &info.base.field_suffix,
                request,
                result,
                request_fields,
                composed_result,
            };
            (typed.request.is_some() || typed.has_result()).then_some(typed)
        })
        .collect()
}

/// Whether `model` runs an invoke of `invoke_type` that names no record — the
/// ones the adapter hands to the host's fallback handler.
fn has_untyped_invoke_of(model: &SCXMLModel, invoke_type: &str) -> bool {
    host_invokes(model).any(|info| {
        info.invoke_type == invoke_type
            && !model.imported_records.contains_key(info.request_record())
            && !model.imported_records.contains_key(info.result_record())
    })
}

fn host_invokes(model: &SCXMLModel) -> impl Iterator<Item = &crate::model::UnsupportedInvokeInfo> {
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    states
        .into_iter()
        .flat_map(|s| s.invokes.iter())
        .filter_map(|invoke| match invoke {
            Invoke::Unsupported(info) if info.host_served => Some(info),
            _ => None,
        })
}

/// `invokes` grouped by the `type` they name, in name order — one generated
/// invoker interface and one registration per group.
fn by_type<'a, 'm>(
    invokes: &'a [TypedHostInvoke<'m>],
) -> BTreeMap<&'m str, Vec<&'a TypedHostInvoke<'m>>> {
    let mut groups: BTreeMap<&'m str, Vec<&'a TypedHostInvoke<'m>>> = BTreeMap::new();
    for invoke in invokes {
        groups.entry(invoke.invoke_type).or_default().push(invoke);
    }
    groups
}

/// An invoke's two records, each with the name suffix its generated type
/// takes and the sentence that type's documentation opens with.
fn records_of<'m>(
    invoke: &TypedHostInvoke<'m>,
) -> [(Option<&'m EntrySchema>, &'static str, &'static str); 2] {
    [
        (
            invoke.request,
            "Request",
            "`sce:request`: the record the host is asked to start",
        ),
        (
            invoke.result,
            "Result",
            "`sce:result`: the record the host completes",
        ),
    ]
}

/// A request field's type as every runtime's descriptor names it: a scalar's
/// variant name, or a `bytes` field's capacity.
pub enum RequestFieldSpelling {
    Scalar(&'static str),
    Bytes(u32),
}

/// The type a field of a typed record is held in on `lang`, given `present`,
/// the type a present value of it is spelled as there: `present` itself for a
/// field every record carries, and the backend's one optional type over it for
/// a field that may be absent (docs/adr/0055, section 5). Only a result holds
/// the second kind ([`typed_invoke::validate`](crate::forge::typed_invoke::validate)).
fn record_field_type(lang: Language, f: &EntryField, present: &str) -> String {
    match &f.sce_type {
        EntryType::Scalar(_) => present.to_string(),
        EntryType::Optional { .. } => crate::forge::type_spelling::optional_of(lang, present)
            .unwrap_or_else(|| {
                panic!(
                    "{} spells an optional field of a host-run record in a type of its own, \
                     which its renderer declares",
                    lang.canonical_name()
                )
            }),
    }
}

/// The machine's own type an enum field of a typed request, or of the
/// completion of a call of a seam, is held in ([`StaticEnumType`]), or `None`
/// for a field of any other type.
///
/// Only the Rust and C++ records hold one in a request (docs/adr/0109, step 4
/// of its order of work), and only Rust's, C11's and C++'s in the completion
/// of a call of a seam (docs/adr/0170, the amendment for the first seam
/// written above another, item 1, and the amendments for a C11 and for a C++
/// machine that calls a seam): a build for any other lane refuses the request
/// ([`crate::forge::standard_host::refuse_enum_request_fields`]) and the call
/// ([`crate::forge::seam_call::refuse_unserved`]). The type is the
/// one the static lowering declared for the enum, which declares the enum of
/// every such field ([`crate::forge::static_lowering::lower`]).
fn record_enum<'e>(
    f: &EntryField,
    static_enums: &'e [StaticEnumType],
) -> Option<&'e StaticEnumType> {
    match f.sce_type.present_type() {
        SceType::Enum(reference) => Some(crate::forge::payload_fields::static_enum_of(
            static_enums,
            &reference.alias,
        )),
        _ => None,
    }
}

/// Whether a record of `schema` holds an enum field, which has no default:
/// the enum is the machine's own, and no variant is the one to start from, as
/// a payload struct that holds one derives none either.
fn holds_an_enum(schema: &EntrySchema) -> bool {
    schema
        .fields
        .iter()
        .any(|f| matches!(f.sce_type.present_type(), SceType::Enum(_)))
}

/// Whether a typed host-run invoke of `model` names a request record that
/// holds an enum field: the one whose host interface needs the machine's own
/// enum types ([`render_rust`], [`render_cpp`]).
pub fn requests_hold_an_enum(model: &SCXMLModel) -> bool {
    let entry_records = host_records(model);
    typed_host_invokes(model, &entry_records)
        .iter()
        .any(|typed| typed.request.is_some_and(holds_an_enum))
}

/// A typed request holds no optional field (`typed_invoke::validate` refuses
/// one by name, docs/adr/0055), so every request field read in this module is
/// the scalar a present value of it is. An enum field crosses as the name its
/// enum declares for the value, a text, so the start site holds it as one: the
/// value was held to its enum where the document was judged
/// ([`crate::forge::static_datamodel`]), and its name is one the enum declares.
fn request_field_spelling(f: &EntryField) -> RequestFieldSpelling {
    RequestFieldSpelling::Scalar(match f.sce_type.present_type() {
        SceType::Uint8 => "Uint8",
        SceType::Uint16 => "Uint16",
        SceType::Uint32 => "Uint32",
        SceType::Uint64 => "Uint64",
        SceType::Int8 => "Int8",
        SceType::Int16 => "Int16",
        SceType::Int32 => "Int32",
        SceType::Int64 => "Int64",
        SceType::Float32 => "Float32",
        SceType::Float64 => "Float64",
        SceType::Bool => "Bool",
        SceType::String | SceType::Enum(_) => "String",
        SceType::Bytes => {
            return RequestFieldSpelling::Bytes(crate::forge::limits::resolve_bytes_max(f.max_size))
        }
    })
}

/// What a start site holds each typed request field to: invoke id → field
/// name → the runtime's field-type descriptor, as `spell` writes it.
pub fn request_checks(
    model: &SCXMLModel,
    spell: impl Fn(RequestFieldSpelling) -> String,
) -> BTreeMap<String, BTreeMap<String, String>> {
    let entry_records = host_records(model);
    typed_host_invokes(model, &entry_records)
        .into_iter()
        .filter_map(|typed| {
            let request = typed.request?;
            // A reference crosses as the JSON of its record, a text.
            let references = typed.request_fields.iter().filter(|(_, held)| *held);
            let fields = request
                .fields
                .iter()
                .map(|f| (f.id.clone(), spell(request_field_spelling(f))))
                .chain(references.map(|(id, _)| {
                    let text = RequestFieldSpelling::Scalar("String");
                    ((*id).to_string(), spell(text))
                }))
                .collect();
            Some((typed.invoke_id.to_string(), fields))
        })
        .collect()
}

/// [`request_checks`] spelled as the Rust runtime's `RequestFieldType`
/// variant.
pub fn rust_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    request_checks(model, |spelling| match spelling {
        RequestFieldSpelling::Scalar(variant) => variant.to_string(),
        RequestFieldSpelling::Bytes(cap) => format!("Bytes({cap})"),
    })
}

/// [`request_checks`] spelled as the Go runtime's `sce.RequestField*`.
pub fn go_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    request_checks(model, |spelling| match spelling {
        RequestFieldSpelling::Scalar(variant) => format!("sce.RequestField{variant}"),
        RequestFieldSpelling::Bytes(cap) => format!("sce.RequestFieldBytes({cap})"),
    })
}

/// The Rust host interface for `model`'s typed host-run invokes; empty when
/// it has none, or under `no_std`, which has no host invokers.
///
/// `static_enums` are the enums the machine declares
/// ([`crate::forge::static_lowering::StaticLowering::enums`]): a request's enum
/// field is held in the machine's own type for it, and the adapter reads it
/// back from the name it crossed as through that type's `FromStr`, which
/// `request_field` parses with.
pub fn render_rust(
    model: &SCXMLModel,
    machine_name: &str,
    policy_generics_decl: &str,
    policy_generics_use: &str,
    no_std: bool,
    static_enums: &[StaticEnumType],
) -> String {
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() || no_std {
        return String::new();
    }
    let mut records = String::new();
    for invoke in &typed {
        for (record, what, role) in records_of(invoke) {
            if let Some(schema) = record {
                let references: &[(&str, bool)] = match what {
                    "Request" => &invoke.request_fields,
                    _ => &[],
                };
                records.push_str(&rust_record(
                    &rust_record_type(machine_name, invoke.field_suffix, what),
                    &format!(
                        "/// {role} `<invoke id=\"{}\">`\n/// with (SCE Accepted Subset \u{a7}2.12).\n",
                        invoke.invoke_id
                    ),
                    schema,
                    references,
                    static_enums,
                ));
            }
        }
        // A result that holds a decimal or a reference to a blob is no schema of
        // entries, and is written by the walks of a composed payload
        // (docs/adr/0162, D9; docs/adr/0153, D3).
        if let Some(alias) = invoke.composed_result {
            let name = rust_record_type(machine_name, invoke.field_suffix, "Result");
            let (members, written) =
                composed_record::rust(model, machine_name, alias, alias, static_enums);
            records.push_str(&rust_struct(
                &name,
                &format!(
                    "/// `sce:result`: the record the host completes `<invoke id=\"{}\">`\n/// with (SCE Accepted Subset \u{a7}2.12).\n",
                    invoke.invoke_id
                ),
                "Clone, Debug, PartialEq",
                &members,
            ));
            records.push_str(&wire_impl(
                &name,
                &format!("`done.invoke.{}`", invoke.invoke_id),
                &written,
            ));
        }
    }
    // The record the body of a call of an operation that pulls builds of each
    // change of its page (docs/adr/0243, D2), whose wire the record codec
    // writes the change's entry of the observed stream from.
    for info in host_invokes(model) {
        let Some(call) = info.seam_call.as_deref() else {
            continue;
        };
        for page in &call.page {
            let name = rust_record_type(
                machine_name,
                &info.base.field_suffix,
                &crate::forge::seam_call::page_record_role(&page.alias),
            );
            let doc = format!(
                "/// A change of the record `{}` of the page of `<invoke id=\"{}\">`\n/// (docs/adr/0243, D2).\n",
                page.alias, info.base.invoke_id
            );
            let carrier = format!(
                "an entry of the observed stream `{}`",
                call.observes.as_deref().unwrap_or_default()
            );
            // A record that holds a JSON object of no schema is no schema of
            // entries, and is written by the walks of a composed payload.
            let Some(schema) = entry_records.get(&page.record) else {
                let (members, written) = composed_record::rust(
                    model,
                    machine_name,
                    &page.alias,
                    &page.record,
                    static_enums,
                );
                records.push_str(&rust_struct(
                    &name,
                    &doc,
                    "Clone, Debug, PartialEq",
                    &members,
                ));
                records.push_str(&wire_impl(&name, &carrier, &written));
                continue;
            };
            records.push_str(&rust_record(&name, &doc, schema, &[], static_enums));
            records.push_str(&record_wire(&name, &carrier, schema, static_enums));
        }
    }

    let mut interfaces = String::new();
    let mut ext_methods = String::new();
    let mut ext_impls = String::new();
    // A call of a seam is made by the machine itself, through the seam's checked
    // caller its host holds (docs/adr/0170, the amendment of order step 6, item
    // 9), so no invoker serves its type: only its records are written above. A
    // dial is served by the dialer the host registers for each link kind
    // (docs/adr/0111, D1), never by an invoker of the type.
    for (invoke_type, invokes) in by_type(&typed).iter().filter(|(invoke_type, _)| {
        **invoke_type != crate::forge::seam_call::SEAM_INVOKE_TYPE
            && **invoke_type != crate::forge::link_dial::LINK_DIAL_TYPE
    }) {
        let type_pascal = type_pascal_identifier(invoke_type);
        let register = format!("{REGISTRATION_HALF}{}", type_identifier(invoke_type));
        let trait_name = format!("{machine_name}{type_pascal}Invoker");
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_arms = String::new();
        let mut cancel_arms = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
            let snake = letter_case::to_snake_case(invoke.field_suffix.to_string());
            let complete = format!("{COMPLETION_HALF}{snake}");
            let request_param = invoke
                .request
                .map(|_| format!("request: {machine_name}{pascal}Request, "))
                .unwrap_or_default();
            let returns = if invoke.has_result() {
                format!("{machine_name}{pascal}Result")
            } else {
                "::sce_rust_runtime::HostInvokeResponse".to_string()
            };
            methods.push_str(&format!(
                "    /// \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. `token` names this start;\n    \
/// a host that finishes later hands it back to `{complete}` (or\n    \
/// `complete_host_invoke`). `Some` completes the invocation now.\n    \
fn start_{snake}(&mut self, {request_param}token: u64) -> Option<{returns}>;\n    \
/// \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while the start\n    \
/// `token` names was still running. Stop it.\n    \
fn cancel_{snake}(&mut self, token: u64);\n"
            ));
            let read_request = match invoke.request {
                Some(schema) => {
                    let fields: String = invoke
                        .request_fields
                        .iter()
                        .map(|(id, reference)| {
                            let bytes = |f: &EntryField| {
                                f.id == *id && matches!(f.sce_type.present_type(), SceType::Bytes)
                            };
                            let reader = if *reference {
                                "request_blob_field"
                            } else if schema.fields.iter().any(bytes) {
                                "request_bytes_field"
                            } else {
                                "request_field"
                            };
                            format!(
                                "                        {id}: ::sce_rust_runtime::{reader}(&request, \"{id}\"),\n"
                            )
                        })
                        .collect();
                    format!(
                        "                    let typed = {machine_name}{pascal}Request {{\n{fields}                    }};\n"
                    )
                }
                None => String::new(),
            };
            let typed_arg = if invoke.request.is_some() {
                "typed, "
            } else {
                ""
            };
            let answer = if invoke.has_result() {
                format!(
                    ".map(|result| ::sce_rust_runtime::HostInvokeResponse {{\n                            \
done_data: Some({machine_name}{pascal}Result::wire(&result)),\n                            \
..::sce_rust_runtime::HostInvokeResponse::default()\n                        }})"
                )
            } else {
                String::new()
            };
            start_arms.push_str(&format!(
                "                \"{id}\" => {{\n{read_request}                    \
invoker\n                        .start_{snake}({typed_arg}request.token){answer}\n                }}\n"
            ));
            cancel_arms.push_str(&format!(
                "                \"{id}\" => {{\n                    invoker.cancel_{snake}(cancel.token);\n                    None\n                }}\n"
            ));
            if let Some(schema) = invoke.result {
                records.push_str(&result_wire(machine_name, invoke, schema, static_enums));
            }
            if invoke.has_result() {
                ext_methods.push_str(&format!(
                    "    /// Complete `<invoke id=\"{id}\">`'s start `token` with its record —\n    \
/// `complete_host_invoke` with the record's JSON, so a stale or unknown\n    \
/// token is refused the same way (`false`).\n    \
fn {complete}(&mut self, token: u64, result: {machine_name}{pascal}Result) -> bool;\n"
                ));
                ext_impls.push_str(&format!(
                    "    fn {complete}(&mut self, token: u64, result: {machine_name}{pascal}Result) -> bool {{\n        \
self.complete_host_invoke(\"{invoke_type}\", \"{id}\", token, &result.wire())\n    }}\n"
                ));
            }
        }
        interfaces.push_str(&format!(
            "/// The host side of this document's typed `<invoke type=\"{invoke_type}\">`s\n\
/// (SCE Accepted Subset \u{a7}2.12). Register it with\n\
/// `{register}`.\n\
pub trait {trait_name}: Send + 'static {{\n{methods}}}\n\n"
        ));
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as `error.execution`, not as running.
        let (fallback_generic, fallback_param, fallback_where, start_rest, cancel_rest) =
            if fallback {
                (
                    ", F",
                    ", fallback: F",
                    "\n        F: FnMut(::sce_rust_runtime::HostInvokeEvent) -> Option<::sce_rust_runtime::HostInvokeResponse>\n            + Send\n            + 'static,",
                    "fallback(::sce_rust_runtime::HostInvokeEvent::Start(request))",
                    "fallback(::sce_rust_runtime::HostInvokeEvent::Cancel(cancel))",
                )
            } else {
                // Every invoke of this type is typed, so no other id reaches
                // this handler.
                ("", "", "", "None", "None")
            };
        let fallback_doc = if fallback {
            "\n    /// `fallback` serves the invokes of this type the document does not type."
        } else {
            ""
        };
        let signature = format!(
            "fn {register}<I{fallback_generic}>(&mut self, invoker: I{fallback_param})\n    \
where\n        I: {trait_name},{fallback_where}"
        );
        ext_methods.push_str(&format!(
            "    /// Register `invoker` as the handler for `type=\"{invoke_type}\"`.{fallback_doc}\n    \
{signature};\n"
        ));
        // A binding pattern is refused in a declaration without a body, so
        // only the implementation spells the parameters `mut`.
        let signature_body = signature
            .replace("invoker: I", "mut invoker: I")
            .replace("fallback: F)", "mut fallback: F)");
        ext_impls.push_str(&format!(
            "    {signature_body}\n    {{\n        \
self.register_invoker(\"{invoke_type}\", move |event| match event {{\n            \
::sce_rust_runtime::HostInvokeEvent::Start(request) => match request.invoke_id.as_str() {{\n\
{start_arms}                _ => {start_rest},\n            }},\n            \
::sce_rust_runtime::HostInvokeEvent::Cancel(cancel) => match cancel.invoke_id.as_str() {{\n\
{cancel_arms}                _ => {cancel_rest},\n            }},\n        }});\n    }}\n"
        ));
    }
    // The machine completes a call of a seam with the JSON of its completion
    // record, as a host completes a typed invocation.
    for invoke in typed
        .iter()
        .filter(|invoke| invoke.invoke_type == crate::forge::seam_call::SEAM_INVOKE_TYPE)
    {
        if let Some(schema) = invoke.result {
            records.push_str(&result_wire(machine_name, invoke, schema, static_enums));
        }
    }
    // A document whose every typed invocation calls a seam has no invoker to
    // register, nor any invocation a host completes.
    if ext_methods.is_empty() {
        return format!("{records}{interfaces}");
    }

    format!(
        "{records}{interfaces}/// Registration and typed completion for this document's typed host-run\n\
/// invokes. Bring into scope with `use …::{machine_name}HostInvokers;`.\n\
pub trait {machine_name}HostInvokers {{\n{ext_methods}}}\n\n\
impl{policy_generics_decl} {machine_name}HostInvokers for ::sce_rust_runtime::Engine<{machine_name}Policy{policy_generics_use}> {{\n{ext_impls}}}\n"
    )
}

/// The Rust type of the record `what` (`Request` or `Result`) of the typed
/// invocation whose identifier is `field_suffix`, in the machine
/// `machine_name`: `<Machine><Invoke>Request` or `<Machine><Invoke>Result`.
pub(crate) fn rust_record_type(machine_name: &str, field_suffix: &str, what: &str) -> String {
    format!(
        "{machine_name}{}{what}",
        letter_case::to_pascal_case(field_suffix.to_string())
    )
}

/// The Rust type a host-run record holds a reference to a blob in: the runtime's own,
/// which a host makes and reads apart from any machine.
const RUST_BLOB_REF: &str = "::sce_rust_runtime::BlobRef";

/// The Rust struct `name` of the record `schema`, documented by `doc`, whole lines
/// each opened by `///`: each field by its id, an enum field held in the machine's own
/// type for it (`static_enums`). `fields` is the order of a record that holds a
/// reference to a blob, and which are ([`TypedHostInvoke::request_fields`]); empty for
/// one whose fields are the schema's.
fn rust_record(
    name: &str,
    doc: &str,
    schema: &EntrySchema,
    fields: &[(&str, bool)],
    static_enums: &[StaticEnumType],
) -> String {
    let derives = if holds_an_enum(schema) {
        "Clone, Debug, PartialEq"
    } else {
        "Clone, Debug, Default, PartialEq"
    };
    let mut members: Vec<(String, String)> = schema
        .fields
        .iter()
        .map(|f| (f.id.clone(), rust_field_type(f, static_enums)))
        .collect();
    for (at, (id, _)) in fields.iter().enumerate().filter(|(_, (_, held))| *held) {
        members.insert(at, ((*id).to_string(), RUST_BLOB_REF.to_string()));
    }
    rust_struct(name, doc, derives, &members)
}

/// The Rust type the field `f` of a host-run record is held in: the machine's
/// own for an enum (`static_enums`).
fn rust_field_type(f: &EntryField, static_enums: &[StaticEnumType]) -> String {
    record_enum(f, static_enums).map_or_else(
        || crate::forge::payload_fields::rust_record_type(f),
        |declared| declared.ty.clone(),
    )
}

/// The Rust struct `name`, documented by `doc`, of `members`, each a field's id
/// and its type.
fn rust_struct(name: &str, doc: &str, derives: &str, members: &[(String, String)]) -> String {
    let fields: String = members
        .iter()
        .map(|(id, ty)| format!("    pub {id}: {ty},\n"))
        .collect();
    format!("{doc}#[derive({derives})]\npub struct {name} {{\n{fields}}}\n\n")
}

/// The `wire` of the completion record `schema` of the typed invocation
/// `invoke`: the JSON `done.invoke.<id>` carries the record as, an enum field
/// (the completion of a call of a seam alone holds one) as the name its
/// variant declares, held in the machine's own type for it (`static_enums`).
fn result_wire(
    machine_name: &str,
    invoke: &TypedHostInvoke<'_>,
    schema: &EntrySchema,
    static_enums: &[StaticEnumType],
) -> String {
    record_wire(
        &rust_record_type(machine_name, invoke.field_suffix, "Result"),
        &format!("`done.invoke.{}`", invoke.invoke_id),
        schema,
        static_enums,
    )
}

/// The `wire` of the Rust struct `name` of the record `schema`, which `carrier`
/// carries the record as: its JSON, an enum field as the name its variant
/// declares, held in the machine's own type for it (`static_enums`).
fn record_wire(
    name: &str,
    carrier: &str,
    schema: &EntrySchema,
    static_enums: &[StaticEnumType],
) -> String {
    wire_impl(
        name,
        carrier,
        &crate::forge::payload_fields::rust_record_wire_of(
            &schema.fields,
            "self",
            "        ",
            static_enums,
        ),
    )
}

/// The `wire` of the Rust struct `name`, which `carrier` carries the record as:
/// `written`, the expression that answers it.
fn wire_impl(name: &str, carrier: &str, written: &str) -> String {
    format!(
        "impl {name} {{\n    \
/// The JSON {carrier} carries this record as.\n    \
pub fn wire(&self) -> ::sce_rust_runtime::SceString {{\n        {written}\n    }}\n}}\n\n"
    )
}

/// The Go host interface for `model`'s typed host-run invokes; empty when it
/// has none.
///
/// The shapes are the Rust ones in Go's idiom: record structs with exported
/// fields, an invoker interface per declared `type`, and — because `Engine`
/// is a foreign type — free functions for registration and completion.
pub fn render_go(model: &SCXMLModel, machine_name: &str) -> String {
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return String::new();
    }
    let engine = format!("*sce.Engine[{machine_name}State, {machine_name}Event]");
    let exported = |suffix: &str| letter_case::to_pascal_case(suffix.to_string());
    let mut out = String::new();
    for invoke in &typed {
        let pascal = exported(invoke.field_suffix);
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let name = format!("{machine_name}{pascal}{what}");
            let fields: String = schema
                .fields
                .iter()
                .map(|f| {
                    let present = crate::forge::type_spelling::go_type(f.sce_type.present_type());
                    format!(
                        "\t{} {}\n",
                        exported(&f.id),
                        record_field_type(Language::Go, f, present)
                    )
                })
                .collect();
            out.push_str(&format!(
                "// {name} is {role} `<invoke id=\"{id}\">`\n// with (SCE Accepted Subset \u{a7}2.12).\n\
type {name} struct {{\n{fields}}}\n\n",
                id = invoke.invoke_id,
            ));
            if what == "Result" {
                let items: String = schema
                    .fields
                    .iter()
                    .map(|f| {
                        // How a present value `held` of the field is written: as
                        // the payload an inject seam writes it, so a 64-bit
                        // integer crosses as the text of its digits.
                        let present = |held: &str| {
                            crate::forge::payload_fields::go_payload_wire_value(
                                f.sce_type.present_type(),
                                held,
                            )
                        };
                        let held = format!("r.{}", exported(&f.id));
                        let value = match &f.sce_type {
                            EntryType::Scalar(_) => present(&held),
                            // An absent value is `nil`, which `PayloadJSON` writes
                            // as `null`, its key written all the same
                            // (docs/adr/0055, section 4).
                            EntryType::Optional { .. } => format!(
                                "optional.Wire({held}, func(v {}) any {{ return {} }})",
                                crate::forge::type_spelling::go_type(f.sce_type.present_type()),
                                present("v")
                            ),
                        };
                        format!("sce.Pair(\"{}\", {value}), ", f.id)
                    })
                    .collect();
                // In schema order, as every other engine writes the record.
                out.push_str(&format!(
                    "// Wire is the JSON `done.invoke.{id}` carries this record as.\n\
func (r {name}) Wire() string {{\n\treturn sce.PayloadJSON({items})\n}}\n\n",
                    id = invoke.invoke_id,
                    items = items.trim_end_matches(", "),
                ));
            }
        }
    }
    for (invoke_type, invokes) in &by_type(&typed) {
        let interface = format!(
            "{machine_name}{}Invoker",
            type_pascal_identifier(invoke_type)
        );
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_cases = String::new();
        let mut cancel_cases = String::new();
        let mut completions = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let pascal = exported(invoke.field_suffix);
            let request_param = invoke
                .request
                .map(|_| format!("request {machine_name}{pascal}Request, "))
                .unwrap_or_default();
            let returns = if invoke.result.is_some() {
                format!("*{machine_name}{pascal}Result")
            } else {
                "*sce.HostInvokeResponse".to_string()
            };
            methods.push_str(&format!(
                "\t// Start{pascal} is \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. token names\n\
\t// this start; a host that finishes later hands it back to\n\
\t// Complete{machine_name}{pascal} (or CompleteHostInvoke). Non-nil completes\n\
\t// the invocation now.\n\
\tStart{pascal}({request_param}token uint64) {returns}\n\
\t// Cancel{pascal} is \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while\n\
\t// the start token names was still running. Stop it.\n\
\tCancel{pascal}(token uint64)\n"
            ));
            let (read_request, typed_arg) = match invoke.request {
                Some(schema) => {
                    let fields: String = schema
                        .fields
                        .iter()
                        .map(|f| format!("{}: {}, ", exported(&f.id), go_request_reader(f)))
                        .collect();
                    (
                        format!(
                            "\t\t\t\ttyped := {machine_name}{pascal}Request{{{}}}\n",
                            fields.trim_end_matches(", ")
                        ),
                        "typed, ",
                    )
                }
                None => (String::new(), ""),
            };
            let start = if invoke.result.is_some() {
                format!(
                    "\t\t\t\tif result := invoker.Start{pascal}({typed_arg}start.Token); result != nil {{\n\
\t\t\t\t\tdata := result.Wire()\n\t\t\t\t\treturn &sce.HostInvokeResponse{{DoneData: &data}}\n\
\t\t\t\t}}\n\t\t\t\treturn nil\n"
                )
            } else {
                format!("\t\t\t\treturn invoker.Start{pascal}({typed_arg}start.Token)\n")
            };
            start_cases.push_str(&format!("\t\t\tcase \"{id}\":\n{read_request}{start}"));
            cancel_cases.push_str(&format!(
                "\t\t\tcase \"{id}\":\n\t\t\t\tinvoker.Cancel{pascal}(cancel.Token)\n\t\t\t\treturn nil\n"
            ));
            if invoke.result.is_some() {
                completions.push_str(&format!(
                    "// Complete{machine_name}{pascal} completes `<invoke id=\"{id}\">`'s start token\n\
// with its record — CompleteHostInvoke with the record's JSON, so a stale\n\
// or unknown token is refused the same way (false).\n\
func Complete{machine_name}{pascal}(e {engine}, token uint64, result {machine_name}{pascal}Result) bool {{\n\
\treturn e.CompleteHostInvoke(\"{invoke_type}\", \"{id}\", token, result.Wire())\n}}\n\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as error.execution, not as running.
        let (fallback_param, fallback_doc, rest) = if fallback {
            (
                ", fallback sce.HostInvokeHandler",
                "\n// fallback serves the invokes of this type the document does not type.",
                "fallback(event)",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this
            // handler.
            ("", "", "nil")
        };
        out.push_str(&format!(
            "// {interface} is the host side of this document's typed\n\
// `<invoke type=\"{invoke_type}\">`s (SCE Accepted Subset \u{a7}2.12). Register it with\n\
// Register{interface}.\n\
type {interface} interface {{\n{methods}}}\n\n\
// Register{interface} registers invoker as the handler for\n\
// `type=\"{invoke_type}\"`.{fallback_doc}\n\
func Register{interface}(e {engine}, invoker {interface}{fallback_param}) {{\n\
\te.RegisterInvoker(\"{invoke_type}\", func(event sce.HostInvokeEvent) *sce.HostInvokeResponse {{\n\
\t\tif start := event.Start; start != nil {{\n\t\t\tswitch start.InvokeID {{\n{start_cases}\t\t\t}}\n\t\t\treturn {rest}\n\t\t}}\n\
\t\tif cancel := event.Cancel; cancel != nil {{\n\t\t\tswitch cancel.InvokeID {{\n{cancel_cases}\t\t\t}}\n\t\t\treturn {rest}\n\t\t}}\n\
\t\treturn nil\n\t}})\n}}\n\n{completions}"
        ));
    }
    out
}

/// The Swift host interface for `model`'s typed host-run invokes; empty when it
/// has none.
///
/// The Go shapes in Swift's idiom: a struct per result record with its `wire`, an
/// invoker protocol per declared `type`, a function that registers one as the
/// type's handler and, because `Engine` is generic over the machine's policy, a free
/// `complete…` function per typed result.
///
/// A request field is read back out of the text the start site wrote it as, with the
/// runtime's `HostInvokeRequest.request…` reader of its type.
pub fn render_swift(model: &SCXMLModel, machine_name: &str) -> String {
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return String::new();
    }
    let engine = format!("Engine<{machine_name}Policy>");
    let pascal = |text: &str| letter_case::to_pascal_case(text.to_string());
    let mut out = String::new();
    for invoke in &typed {
        let suffix = pascal(invoke.field_suffix);
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let name = format!("{machine_name}{suffix}{what}");
            let mut fields = String::new();
            let mut params = Vec::new();
            let mut assigns = String::new();
            let mut pairs = Vec::new();
            for f in &schema.fields {
                let present = crate::forge::type_spelling::swift_type(f.sce_type.present_type());
                let ty = match &f.sce_type {
                    EntryType::Scalar(_) => present.to_string(),
                    EntryType::Optional { .. } => format!("{present}?"),
                };
                fields.push_str(&format!("    public var {}: {ty}\n", f.id));
                params.push(format!("{}: {ty}", f.id));
                assigns.push_str(&format!("        self.{0} = {0}\n", f.id));
                pairs.push(crate::forge::payload_fields::swift_payload_pair(f));
            }
            let wire = if what == "Result" {
                format!(
                    "\n    /// The JSON `done.invoke.{id}` carries this record as, in the schema's order.\n\
                     \x20   public var wire: String {{\n        payloadJSON({pairs})\n    }}\n",
                    id = invoke.invoke_id,
                    pairs = pairs.join(", "),
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "/// {role} `<invoke id=\"{id}\">`\n\
                 /// with (SCE Accepted Subset \u{a7}2.12).\n\
                 public struct {name}: Equatable, Sendable {{\n{fields}\n\
                 \x20   public init({params}) {{\n{assigns}    }}\n{wire}}}\n\n",
                id = invoke.invoke_id,
                params = params.join(", "),
            ));
        }
    }
    for (invoke_type, invokes) in &by_type(&typed) {
        let interface = format!(
            "{machine_name}{}Invoker",
            type_pascal_identifier(invoke_type)
        );
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_cases = String::new();
        let mut cancel_cases = String::new();
        let mut completions = String::new();
        for invoke in invokes {
            let id = literal_escape::escape_swift(invoke.invoke_id.to_string());
            let suffix = pascal(invoke.field_suffix);
            let result = format!("{machine_name}{suffix}Result");
            let request_param = invoke
                .request
                .map(|_| format!("_ request: {machine_name}{suffix}Request, "))
                .unwrap_or_default();
            let returns = if invoke.result.is_some() {
                format!("{result}?")
            } else {
                "HostInvokeResponse?".to_string()
            };
            methods.push_str(&format!(
                "    /// \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. `token` names this start; a\n\
                 \x20   /// host that finishes later hands it back to `complete{machine_name}{suffix}`\n\
                 \x20   /// (or `completeHostInvoke`). A non-nil answer completes the invocation now.\n\
                 \x20   func start{suffix}({request_param}token: UInt64) -> {returns}\n\n\
                 \x20   /// \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while the start `token`\n\
                 \x20   /// names was still running. Stop it.\n\
                 \x20   func cancel{suffix}(token: UInt64)\n\n"
            ));
            // The request is rebuilt from the text the start site wrote each field as.
            let (read_request, typed_arg) = match invoke.request {
                Some(schema) => {
                    let fields: Vec<String> = schema
                        .fields
                        .iter()
                        .map(|f| format!("{}: {}", f.id, swift_request_reader(f)))
                        .collect();
                    (
                        format!(
                            "                let typed = {machine_name}{suffix}Request({})\n",
                            fields.join(", ")
                        ),
                        "typed, ",
                    )
                }
                None => (String::new(), ""),
            };
            let start = if invoke.result.is_some() {
                format!(
                    "                if let result = invoker.start{suffix}({typed_arg}token: start.token) {{\n\
                     \x20                   return .done(result.wire)\n\
                     \x20               }}\n\
                     \x20               return nil\n"
                )
            } else {
                format!(
                    "                return invoker.start{suffix}({typed_arg}token: start.token)\n"
                )
            };
            start_cases.push_str(&format!(
                "            if start.invokeID.utf8.elementsEqual(\"{id}\".utf8) {{\n{read_request}{start}            }}\n"
            ));
            cancel_cases.push_str(&format!(
                "            if cancel.invokeID.utf8.elementsEqual(\"{id}\".utf8) {{\n\
                 \x20               invoker.cancel{suffix}(token: cancel.token)\n\
                 \x20               return nil\n\
                 \x20           }}\n"
            ));
            if invoke.result.is_some() {
                completions.push_str(&format!(
                    "/// Completes `<invoke id=\"{id}\">`'s start `token` with its record:\n\
                     /// `completeHostInvoke` with the record's JSON, so a stale or unknown token is\n\
                     /// refused the same way (false).\n\
                     @discardableResult\n\
                     public func complete{machine_name}{suffix}(on engine: {engine}, token: UInt64, result: {result}) -> Bool {{\n\
                     \x20   engine.completeHostInvoke(processorType: \"{invoke_type}\", invokeID: \"{id}\", token: token, doneData: result.wire)\n\
                     }}\n\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a handler;
        // without one the adapter could only drop it, and a start nobody performed must
        // read as error.execution, not as running.
        let (fallback_param, fallback_doc, rest) = if fallback {
            (
                ", fallback: @escaping HostInvokeHandler",
                "\n/// `fallback` serves the invokes of this type the document does not type.",
                "fallback(event)",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this handler.
            ("", "", "nil")
        };
        out.push_str(&format!(
            "/// The host side of this document's typed `<invoke type=\"{invoke_type}\">`s (SCE\n\
             /// Accepted Subset \u{a7}2.12). Register it with `register{interface}`.\n\
             public protocol {interface}: AnyObject {{\n{methods}}}\n\n\
             /// Registers `invoker` as the handler for `type=\"{invoke_type}\"`.{fallback_doc}\n\
             public func register{interface}(on engine: {engine}, invoker: {interface}{fallback_param}) throws(HostRegistrationError) {{\n\
             \x20   try engine.registerInvoker(\"{invoke_type}\") {{ event in\n\
             \x20       switch event {{\n\
             \x20       case .start(let start):\n{start_cases}            return {rest}\n\
             \x20       case .cancel(let cancel):\n{cancel_cases}            return {rest}\n\
             \x20       }}\n    }}\n}}\n\n{completions}"
        ));
    }
    out.trim_end().to_string()
}

/// [`request_checks`] spelled as the Python runtime's `RequestFieldType`,
/// imported by the generated module as `_RequestFieldType`.
pub fn python_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    request_checks(model, python_spelling)
}

/// The Python host interface for `model`'s typed host-run invokes; empty
/// when it has none.
///
/// The shapes are the Rust ones in Python's idiom: dataclass records, a
/// `Protocol` invoker per declared `type`, and module-level functions for
/// registration and completion. The names the generated module imports for
/// it (`dataclass`, `Protocol`, `_json`, `_request_field`,
/// `_RequestFieldType`) are gated in its header on this being non-empty.
pub fn render_python(model: &SCXMLModel) -> String {
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return String::new();
    }
    let l = |ty: &SceType| -> &'static str {
        match ty {
            SceType::Float32 | SceType::Float64 => "float",
            SceType::Bool => "bool",
            SceType::String => "str",
            SceType::Bytes => "bytes",
            SceType::Enum(_) => unreachable!("{ENUM_FIELD_NOT_HERE}"),
            _ => "int",
        }
    };
    let mut out = String::new();
    for invoke in &typed {
        let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let fields: String = schema
                .fields
                .iter()
                .map(|f| {
                    format!(
                        "    {}: {}\n",
                        f.id,
                        record_field_type(Language::Python, f, l(f.sce_type.present_type()))
                    )
                })
                .collect();
            let wire = if what == "Result" {
                let items: Vec<String> = schema
                    .fields
                    .iter()
                    .map(|f| {
                        // A field rides as an inject seam writes it: a `bytes`
                        // field as its byte-exact Latin-1 text and a 64-bit
                        // integer as the text of its digits. An absent optional
                        // field is the `None` it is, which `json.dumps` writes
                        // as `null` (docs/adr/0055, section 4).
                        let optional = matches!(f.sce_type, EntryType::Optional { .. });
                        let held = format!("self.{}", f.id);
                        match crate::forge::payload_fields::python_payload_wire_value(
                            f.sce_type.present_type(),
                            &held,
                        ) {
                            Some(text) if optional => {
                                format!("\"{0}\": None if {held} is None else {text}", f.id)
                            }
                            Some(text) => format!("\"{0}\": {text}", f.id),
                            None => format!("\"{0}\": {held}", f.id),
                        }
                    })
                    .collect();
                format!(
                    "\n    def wire(self) -> str:\n        \
\"\"\"The JSON `done.invoke.{id}` carries this record as.\"\"\"\n        \
return _json.dumps({{{}}}, separators=(\",\", \":\"), ensure_ascii=False)\n",
                    items.join(", "),
                    id = invoke.invoke_id,
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "@dataclass\nclass {pascal}{what}:\n    \
\"\"\"{role} `<invoke id=\"{id}\">` with (SCE Accepted\n    \
Subset \u{a7}2.12).\"\"\"\n\n{fields}{wire}\n\n",
                id = invoke.invoke_id,
            ));
        }
    }
    for (invoke_type, invokes) in &by_type(&typed) {
        let type_pascal = type_pascal_identifier(invoke_type);
        let type_snake = type_identifier(invoke_type);
        let protocol = format!("{type_pascal}Invoker");
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_arms = String::new();
        let mut cancel_arms = String::new();
        let mut completions = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
            let snake = letter_case::to_snake_case(invoke.field_suffix.to_string());
            let request_param = invoke
                .request
                .map(|_| format!("request: {pascal}Request, "))
                .unwrap_or_default();
            let returns = if invoke.result.is_some() {
                format!("Optional[{pascal}Result]")
            } else {
                "Optional[_HostInvokeResponse]".to_string()
            };
            methods.push_str(&format!(
                "    def start_{snake}(self, {request_param}token: int) -> {returns}:\n        \
\"\"\"W3C SCXML 6.4: begin `<invoke id=\"{id}\">`. `token` names this\n        \
start; a host that finishes later hands it back to `complete_{snake}`\n        \
(or `complete_host_invoke`). A value completes the invocation now.\"\"\"\n        \
...\n\n    \
def cancel_{snake}(self, token: int) -> None:\n        \
\"\"\"W3C SCXML 6.4: `<invoke id=\"{id}\">`'s state exited while the start\n        \
`token` names was still running. Stop it.\"\"\"\n        \
...\n\n"
            ));
            let (read_request, typed_arg) = match invoke.request {
                Some(schema) => {
                    let fields: Vec<String> = schema
                        .fields
                        .iter()
                        .map(|f| {
                            format!(
                                "                    {0}=_request_field(start, \"{0}\", {1}),\n",
                                f.id,
                                python_spelling(request_field_spelling(f))
                            )
                        })
                        .collect();
                    (
                        format!(
                            "                typed = {pascal}Request(\n{}                )\n",
                            fields.concat()
                        ),
                        "typed, ",
                    )
                }
                None => (String::new(), ""),
            };
            let start = if invoke.result.is_some() {
                format!(
                    "                result = invoker.start_{snake}({typed_arg}start.token)\n                \
return None if result is None else _HostInvokeResponse(done_data=result.wire())\n"
                )
            } else {
                format!("                return invoker.start_{snake}({typed_arg}start.token)\n")
            };
            start_arms.push_str(&format!(
                "            if start.invoke_id == \"{id}\":\n{read_request}{start}"
            ));
            cancel_arms.push_str(&format!(
                "            if cancel.invoke_id == \"{id}\":\n                \
invoker.cancel_{snake}(cancel.token)\n                return None\n"
            ));
            if invoke.result.is_some() {
                completions.push_str(&format!(
                    "def complete_{snake}(engine, token: int, result: {pascal}Result) -> bool:\n    \
\"\"\"Complete `<invoke id=\"{id}\">`'s start `token` with its record —\n    \
`complete_host_invoke` with the record's JSON, so a stale or unknown token\n    \
is refused the same way (False).\"\"\"\n    \
return engine.complete_host_invoke(\"{invoke_type}\", \"{id}\", token, result.wire())\n\n\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as error.execution, not as running.
        let (fallback_param, fallback_doc, rest) = if fallback {
            (
                ", fallback",
                "\n\n    `fallback` serves the invokes of this type the document does not type.",
                "fallback(event)",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this
            // handler.
            ("", "", "None")
        };
        out.push_str(&format!(
            "class {protocol}(Protocol):\n    \
\"\"\"The host side of this document's typed `<invoke type=\"{invoke_type}\">`s\n    \
(SCE Accepted Subset \u{a7}2.12). Register it with\n    \
`register_{type_snake}_invoker`.\"\"\"\n\n{methods}\n\
def register_{type_snake}_invoker(engine, invoker: {protocol}{fallback_param}) -> None:\n    \
\"\"\"Register `invoker` as the handler for `type=\"{invoke_type}\"`.{fallback_doc}\"\"\"\n\n    \
def handler(event):\n        \
start = event.start\n        \
if start is not None:\n{start_arms}            \
return {rest}\n        \
cancel = event.cancel\n        \
if cancel is not None:\n{cancel_arms}            \
return {rest}\n        \
return None\n\n    \
engine.register_invoker(\"{invoke_type}\", handler)\n\n\n{completions}"
        ));
    }
    out
}

/// [`request_checks`] spelled as the Kotlin runtime's
/// `TypedRequest.FieldType`.
pub fn kotlin_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    request_checks(model, |spelling| match spelling {
        RequestFieldSpelling::Scalar(variant) => {
            format!("TypedRequest.FieldType.{}", variant.to_ascii_uppercase())
        }
        RequestFieldSpelling::Bytes(cap) => format!("TypedRequest.FieldType.bytes({cap})"),
    })
}

/// The Kotlin host interface: what goes beside the machine class (`defs` —
/// the records and one invoker interface per declared `type`) and what goes
/// inside it (`members` — registration and typed completion, which reach the
/// engine's own `registerInvoker` / `completeHostInvoke`). Both empty when
/// the document has no typed host-run invoke.
pub struct KotlinHostInvokerInterface {
    pub defs: String,
    pub members: String,
}

/// The Kotlin host interface for `model`'s typed host-run invokes.
pub fn render_kotlin(model: &SCXMLModel, machine_name: &str) -> KotlinHostInvokerInterface {
    let mut defs = String::new();
    let mut members = String::new();
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return KotlinHostInvokerInterface { defs, members };
    }
    for invoke in &typed {
        let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let params: Vec<String> = schema
                .fields
                .iter()
                .map(|f| {
                    format!(
                        "    val {}: {},\n",
                        f.id,
                        record_field_type(
                            Language::Kotlin,
                            f,
                            crate::forge::type_spelling::kotlin_type(f.sce_type.present_type())
                        )
                    )
                })
                .collect();
            let body = if what == "Result" {
                // An absent optional field is the `null` it is, which
                // `EventPayload.encode` writes as `null` (docs/adr/0055,
                // section 4), its key written all the same.
                let items: Vec<String> = schema
                    .fields
                    .iter()
                    .map(|f| format!("\"{0}\" to {0}", f.id))
                    .collect();
                format!(
                    " {{\n    /** The JSON `done.invoke.{id}` carries this record as. */\n    \
fun wire(): String = EventPayload.encode(mapOf({}))\n}}",
                    items.join(", "),
                    id = invoke.invoke_id,
                )
            } else {
                String::new()
            };
            defs.push_str(&format!(
                "/** {role} `<invoke id=\"{id}\">` with (SCE Accepted Subset \u{a7}2.12). */\n\
data class {machine_name}{pascal}{what}(\n{}){body}\n\n",
                params.concat(),
                id = invoke.invoke_id,
            ));
        }
    }
    for (invoke_type, invokes) in &by_type(&typed) {
        let type_pascal = type_pascal_identifier(invoke_type);
        let register = format!("{REGISTRATION_HALF_CAMEL}{type_pascal}");
        let interface = format!("{machine_name}{type_pascal}Invoker");
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_arms = String::new();
        let mut cancel_arms = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
            let complete = format!("{COMPLETION_HALF_CAMEL}{pascal}");
            let posted = format!("{POSTED_COMPLETION_HALF}{pascal}");
            let request_param = invoke
                .request
                .map(|_| format!("request: {machine_name}{pascal}Request, "))
                .unwrap_or_default();
            let returns = if invoke.result.is_some() {
                format!("{machine_name}{pascal}Result?")
            } else {
                "StateMachineEngine.HostInvokeResponse?".to_string()
            };
            methods.push_str(&format!(
                "    /**\n     * \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. [token] names this start;\n     \
* a host that finishes later hands it back to `{complete}` (or\n     \
* `completeHostInvoke`). Non-null completes the invocation now.\n     */\n    \
fun start{pascal}({request_param}token: Long): {returns}\n\n    \
/** \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while the start [token] names was still running. */\n    \
fun cancel{pascal}(token: Long)\n"
            ));
            let (read_request, typed_arg) = match invoke.request {
                Some(schema) => {
                    let fields: Vec<String> = schema
                        .fields
                        .iter()
                        .map(|f| {
                            format!(
                                "                            {0} = TypedRequest.{1}(start.params, start.invokeId, \"{0}\"),\n",
                                f.id,
                                kotlin_request_reader(f.sce_type.present_type())
                            )
                        })
                        .collect();
                    (
                        format!(
                            "                        val typed = {machine_name}{pascal}Request(\n{}                        )\n",
                            fields.concat()
                        ),
                        "typed, ",
                    )
                }
                None => (String::new(), ""),
            };
            let answer = if invoke.result.is_some() {
                "?.let { HostInvokeResponse(doneData = it.wire()) }"
            } else {
                ""
            };
            let start_method = format!("start{pascal}");
            start_arms.push_str(&format!(
                "                    \"{id}\" -> {{\n{read_request}                        \
invoker.{start_method}({typed_arg}start.token){answer}\n                    }}\n"
            ));
            cancel_arms.push_str(&format!(
                "                    \"{id}\" -> {{\n                        invoker.cancel{pascal}(cancel.token)\n                        null\n                    }}\n"
            ));
            if invoke.result.is_some() {
                // The direct completion is an owner-thread operation of the
                // engine (ARCHITECTURE.md "Engine Threading"), and a host whose
                // invocation finishes on a thread of its own is given the inbox
                // route beside it, typed the same way.
                members.push_str(&format!(
                    "\n    /**\n     * Complete `<invoke id=\"{id}\">`'s start [token] with its record —\n     \
* `completeHostInvoke` with the record's JSON, so a stale or unknown token is\n     \
* refused the same way (`false`). An owner-thread operation; from another\n     \
* thread, [{posted}].\n     */\n    \
fun {complete}(token: Long, result: {machine_name}{pascal}Result): Boolean =\n        \
completeHostInvoke(\"{invoke_type}\", \"{id}\", token, result.wire())\n\n    \
/**\n     * [{complete}] from any thread: the completion is posted to this\n     \
* machine's `inbox`, and its owner applies it with `completeHostInvoke` at\n     \
* its next macrostep boundary, where the token is checked. `true` when the\n     \
* inbox took it.\n     */\n    \
fun {posted}(token: Long, result: {machine_name}{pascal}Result): Boolean =\n        \
inbox.post(\n            \
com.sce.runtime.InboxInput.HostInvokeEnding(\n                \
sessionId = null,\n                \
processorType = \"{invoke_type}\",\n                \
invokeId = \"{id}\",\n                \
token = token,\n                \
done = true,\n                \
data = result.wire(),\n            \
),\n        \
)\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as error.execution, not as running.
        let (fallback_param, fallback_doc, rest) = if fallback {
            (
                ", fallback: (HostInvokeEvent) -> HostInvokeResponse?",
                "\n     * [fallback] serves the invokes of this type the document does not type.",
                "fallback(event)",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this
            // handler.
            ("", "", "null")
        };
        defs.push_str(&format!(
            "/**\n * The host side of this document's typed `<invoke type=\"{invoke_type}\">`s\n \
* (SCE Accepted Subset \u{a7}2.12). Register it with `{register}`.\n */\n\
interface {interface} {{\n{methods}}}\n\n"
        ));
        members.push_str(&format!(
            "\n    /**\n     * Register [invoker] as the handler for `type=\"{invoke_type}\"`.{fallback_doc}\n     */\n    \
fun {register}(invoker: {interface}{fallback_param}) {{\n        \
registerInvoker(\"{invoke_type}\") {{ event ->\n            \
val start = event.start\n            \
val cancel = event.cancel\n            \
if (start != null) {{\n                \
when (start.invokeId) {{\n{start_arms}                    else -> {rest}\n                }}\n            \
}} else if (cancel != null) {{\n                \
when (cancel.invokeId) {{\n{cancel_arms}                    else -> {rest}\n                }}\n            \
}} else {{\n                null\n            }}\n        }}\n    }}\n"
        ));
    }
    KotlinHostInvokerInterface { defs, members }
}

/// [`request_checks`] spelled as the C++ runtime's `RequestFieldType`.
pub fn cpp_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    request_checks(model, |spelling| match spelling {
        RequestFieldSpelling::Scalar(variant) => {
            format!("::SCE::RequestFieldType{{::SCE::RequestFieldKind::{variant}}}")
        }
        RequestFieldSpelling::Bytes(cap) => {
            format!("::SCE::RequestFieldType{{::SCE::RequestFieldKind::Bytes, {cap}}}")
        }
    })
}

/// The type a C++ machine holds the completion of the call of a seam it makes
/// as the invocation whose names are built from `field_suffix` in
/// (docs/adr/0170, the amendment for a C++ machine that calls a seam): the
/// record [`render_cpp`] declares for the invocation's result, which the start
/// site fills and writes as the JSON `done.invoke.<id>` carries
/// ([`crate::forge::seam_call::cpp_call_sites`]).
pub(crate) fn cpp_seam_result_type(field_suffix: &str) -> String {
    cpp_record_type(field_suffix, "Result")
}

/// The type [`render_cpp`] declares for the record `what`, `Request` or
/// `Result`, of the invocation whose names are built from `field_suffix`.
fn cpp_record_type(field_suffix: &str, what: &str) -> String {
    format!(
        "{}{what}",
        letter_case::to_pascal_case(field_suffix.to_string())
    )
}

/// The C++ host interface: what goes before the machine class (`defs` — the
/// records and one abstract invoker per declared `type`) and what goes inside
/// it (`members` — registration and typed completion, which reach the
/// engine's own `registerInvoker` / `completeHostInvoke`). Both empty when the
/// document has no typed host-run invoke.
pub struct CppHostInvokerInterface {
    pub defs: String,
    pub members: String,
}

/// The C++ host interface for `model`'s typed host-run invokes.
///
/// Header-only like the payload channel beside it: the records' JSON is
/// spelled by `EventPayloadLift.h`, and the adapter's reading by
/// `core/TypedHostInvokeRequest.h`.
///
/// `static_enums` are the enums the machine declares
/// ([`crate::forge::static_lowering::StaticLowering::enums`]): a request's enum
/// field is held in the machine's own type for it, and the adapter reads it
/// back from the name it crossed as through that type's `<type>FromSceName`.
///
/// A call of a seam is made by the machine itself, through the entry of the
/// seam's C11 header (docs/adr/0170, the amendment for a C++ machine that
/// calls a seam): of such an invocation only the completion record is
/// written, which the start site fills. It has no request, since the site
/// hands the entry each argument in its own type, no invoker, since no host
/// serves the type, and no completion a host calls.
pub fn render_cpp(model: &SCXMLModel, static_enums: &[StaticEnumType]) -> CppHostInvokerInterface {
    let mut defs = String::new();
    let mut members = String::new();
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return CppHostInvokerInterface { defs, members };
    }
    // The type a present value of `f` is held in: what a request's reader
    // names (`requestField<T>`), and what the optional type of a result's
    // field wraps; the machine's own enum for a request's enum field.
    let cpp_type = |f: &EntryField| -> String {
        record_enum(f, static_enums).map_or_else(
            || crate::forge::type_spelling::cpp_type(f.sce_type.present_type()).to_string(),
            |declared| declared.ty.clone(),
        )
    };
    let calls_a_seam = |invoke: &TypedHostInvoke<'_>| {
        invoke.invoke_type == crate::forge::seam_call::SEAM_INVOKE_TYPE
    };
    for invoke in &typed {
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let role = match (calls_a_seam(invoke), what) {
                (true, "Request") => continue,
                (true, _) => "The completion of the call of a seam the machine makes as",
                (false, _) => role,
            };
            let record_type = cpp_record_type(invoke.field_suffix, what);
            let fields: String = schema
                .fields
                .iter()
                .map(|f| {
                    format!(
                        "    {} {}{{}};\n",
                        record_field_type(Language::Cpp, f, &cpp_type(f)),
                        f.id
                    )
                })
                .collect();
            let wire = if what == "Result" {
                let items: Vec<String> = schema
                    .fields
                    .iter()
                    // The item an inject seam writes for the same field, so a
                    // 64-bit integer crosses as the text of its digits and an
                    // absent value as `null`, its key written all the same
                    // (docs/adr/0055, section 4).
                    .map(|f| crate::forge::payload_fields::cpp_payload_data_item(f, &f.id))
                    .collect();
                format!(
                    "\n    /// The JSON `done.invoke.{id}` carries this record as.\n    \
std::string wire() const {{\n        \
return ::SCE::Common::EventPayloadFields::wire({{{}}});\n    }}\n",
                    items.join(", "),
                    id = invoke.invoke_id,
                )
            } else {
                String::new()
            };
            let comparison =
                cpp_member_wise_equality(&record_type, schema.fields.iter().map(|f| f.id.as_str()));
            let with = if calls_a_seam(invoke) { "" } else { " with" };
            defs.push_str(&format!(
                "/// {role} `<invoke id=\"{id}\">`{with} (SCE Accepted Subset \u{a7}2.12).\n\
struct {record_type} {{\n{fields}{wire}\n{comparison}}};\n\n",
                id = invoke.invoke_id,
            ));
        }
    }
    for (invoke_type, invokes) in by_type(&typed)
        .iter()
        .filter(|(invoke_type, _)| **invoke_type != crate::forge::seam_call::SEAM_INVOKE_TYPE)
    {
        let type_pascal = type_pascal_identifier(invoke_type);
        let interface = format!("{type_pascal}Invoker");
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut methods = String::new();
        let mut start_arms = String::new();
        let mut cancel_arms = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let pascal = letter_case::to_pascal_case(invoke.field_suffix.to_string());
            let complete = format!("{COMPLETION_HALF_CAMEL}{pascal}");
            let posted = format!("{POSTED_COMPLETION_HALF}{pascal}");
            let request_param = invoke
                .request
                .map(|_| format!("const {pascal}Request &request, "))
                .unwrap_or_default();
            let returns = if invoke.result.is_some() {
                format!("std::optional<{pascal}Result>")
            } else {
                "std::optional<::SCE::HostInvokeResponse>".to_string()
            };
            methods.push_str(&format!(
                "    /// \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. `token` names this start; a\n    \
/// host that finishes later hands it back to `{complete}` (or\n    \
/// `completeHostInvoke`). A value completes the invocation now.\n    \
virtual {returns} start{pascal}({request_param}uint64_t token) = 0;\n    \
/// \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while the start `token`\n    \
/// names was still running. Stop it.\n    \
virtual void cancel{pascal}(uint64_t token) = 0;\n"
            ));
            let (read_request, typed_arg) = match invoke.request {
                Some(schema) => {
                    let fields: String = schema
                        .fields
                        .iter()
                        .map(|f| match record_enum(f, static_enums) {
                            // The start site sent the name of a value of this
                            // very enum, so the name is a variant's: `value()`
                            // throws only where the two halves of the generated
                            // code disagree, as `requestField` does.
                            Some(declared) => format!(
                                "                    typed.{0} = {1}FromSceName(::SCE::requestField<std::string>(start, \"{0}\")).value();\n",
                                f.id, declared.ty
                            ),
                            None => format!(
                                "                    typed.{0} = ::SCE::requestField<{1}>(start, \"{0}\");\n",
                                f.id,
                                cpp_type(f)
                            ),
                        })
                        .collect();
                    (
                        format!("                    {pascal}Request typed;\n{fields}"),
                        "typed, ",
                    )
                }
                None => (String::new(), ""),
            };
            let start = if invoke.result.is_some() {
                // By position, in the order `core/HostProcessor.h` declares
                // `HostInvokeResponse` (docs/adr/0059, section 5).
                let response = crate::forge::value_spelling::cpp_positional_init(&[
                    ("doneData", "result->wire()"),
                    ("refusal", "std::nullopt"),
                ]);
                format!(
                    "                    const auto result = invoker->start{pascal}({typed_arg}start.token);\n                    \
if (!result) {{\n                        return std::nullopt;\n                    }}\n                    \
return ::SCE::HostInvokeResponse{{{response}}};\n"
                )
            } else {
                format!(
                    "                    return invoker->start{pascal}({typed_arg}start.token);\n"
                )
            };
            start_arms.push_str(&format!(
                "                if (start.invokeId == \"{id}\") {{\n{read_request}{start}                }}\n"
            ));
            cancel_arms.push_str(&format!(
                "                if (cancel.invokeId == \"{id}\") {{\n                    \
invoker->cancel{pascal}(cancel.token);\n                    return std::nullopt;\n                }}\n"
            ));
            if invoke.result.is_some() {
                // The direct completion is an owner-thread operation of the
                // engine (ARCHITECTURE.md "Engine Threading"), and a host whose
                // invocation finishes on a thread of its own is given the inbox
                // route beside it, typed the same way. Both aggregates are
                // initialized by position (docs/adr/0059, section 5), in the
                // order `core/HostProcessor.h` and the engine declare them.
                let ending = crate::forge::value_spelling::cpp_positional_init(&[
                    ("processorType", format!("\"{invoke_type}\"")),
                    ("invokeId", format!("\"{id}\"")),
                    ("token", "token".to_string()),
                    ("done", "true".to_string()),
                    ("data", "result.wire()".to_string()),
                    // docs/adr/0090: a typed completion names no party, so
                    // its origin is none rather than half of a pair.
                    ("origin", "std::nullopt".to_string()),
                ]);
                let posted_init = crate::forge::value_spelling::cpp_positional_init(&[
                    ("sessionId", "\"\"".to_string()),
                    ("ending", format!("::SCE::HostInvokeEnding{{{ending}}}")),
                ]);
                members.push_str(&format!(
                    "    /// Complete `<invoke id=\"{id}\">`'s start `token` with its record —\n    \
/// `completeHostInvoke` with the record's JSON, so a stale or unknown token\n    \
/// is refused the same way (`false`). An owner-thread operation; from another\n    \
/// thread, `{posted}`.\n    \
bool {complete}(uint64_t token, const {pascal}Result &result) {{\n        \
return this->completeHostInvoke(\"{invoke_type}\", \"{id}\", token, result.wire());\n    }}\n\n    \
/// `{complete}` from any thread: the completion is posted to this\n    \
/// machine's `inbox()`, and its owner applies it with `completeHostInvoke` at\n    \
/// its next macrostep boundary, where the token is checked. `true` when the\n    \
/// inbox took it.\n    \
bool {posted}(uint64_t token, const {pascal}Result &result) const {{\n        \
using Posted = typename ::SCE::Static::StaticExecutionEngine<PolicyType>::InboxHostInvokeEnding;\n        \
return this->inbox().post(Posted{{{posted_init}}});\n    }}\n\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as error.execution, not as running.
        let (fallback_param, fallback_doc, rest) = if fallback {
            (
                ", ::SCE::HostInvokeHandler fallback",
                "\n    /// `fallback` serves the invokes of this type the document does not type.",
                "fallback(event)",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this
            // handler.
            ("", "", "std::nullopt")
        };
        let capture = if fallback {
            "invoker, fallback = std::move(fallback)"
        } else {
            "invoker"
        };
        defs.push_str(&format!(
            "/// The host side of this document's typed `<invoke type=\"{invoke_type}\">`s\n\
/// (SCE Accepted Subset \u{a7}2.12). Register it with `register{type_pascal}Invoker`.\n\
class {interface} {{\npublic:\n    virtual ~{interface}() = default;\n{methods}}};\n\n"
        ));
        members.push_str(&format!(
            "    /// Register `invoker` as the handler for `type=\"{invoke_type}\"`; the\n    \
/// engine shares its ownership.{fallback_doc}\n    \
void register{type_pascal}Invoker(std::shared_ptr<{interface}> invoker{fallback_param}) {{\n        \
this->registerInvoker(\"{invoke_type}\", [{capture}](const ::SCE::HostInvokeEvent &event)\n                                      \
-> std::optional<::SCE::HostInvokeResponse> {{\n            \
if (event.start) {{\n                const auto &start = *event.start;\n{start_arms}                return {rest};\n            }}\n            \
if (event.cancel) {{\n                const auto &cancel = *event.cancel;\n{cancel_arms}                return {rest};\n            }}\n            \
return std::nullopt;\n        }});\n    }}\n\n"
        ));
    }
    CppHostInvokerInterface { defs, members }
}

/// The comparison of a C++ record `ty` whose members are `members`, in the
/// order it declares them (docs/adr/0059, section 6): an `operator==` that
/// compares member by member and an `operator!=` that negates it, because C++17
/// has no defaulted comparison. Each member is read as `this->` and `rhs.`, so a
/// member of any name compares; a record of no member is equal to any other and
/// names no parameter it would not read.
fn cpp_member_wise_equality<'a>(ty: &str, members: impl IntoIterator<Item = &'a str>) -> String {
    let compared: Vec<String> = members
        .into_iter()
        .map(|member| format!("this->{member} == rhs.{member}"))
        .collect();
    let (parameter, equal) = if compared.is_empty() {
        ("", "true".to_string())
    } else {
        ("rhs", compared.join(" && "))
    };
    format!(
        "    bool operator==(const {ty} &{parameter}) const {{\n        return {equal};\n    }}\n\n    \
bool operator!=(const {ty} &rhs) const {{\n        return !(*this == rhs);\n    }}\n"
    )
}

/// [`request_checks`] spelled as the C11 runtime's `sce_request_field_type_t`.
/// A call of a seam is left out: a C11 machine hands the call each argument in
/// its own type and writes no request for a host to read (docs/adr/0170, the
/// amendment for a C11 machine that calls a seam), so there is no text of a
/// request to hold to its fields.
pub fn c11_request_checks(model: &SCXMLModel) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut checks = request_checks(model, |spelling| match spelling {
        RequestFieldSpelling::Scalar(variant) => format!(
            "(sce_request_field_type_t){{SCE_REQUEST_FIELD_{}, 0u}}",
            variant.to_ascii_uppercase()
        ),
        RequestFieldSpelling::Bytes(cap) => {
            format!("(sce_request_field_type_t){{SCE_REQUEST_FIELD_BYTES, {cap}u}}")
        }
    });
    for info in crate::forge::standard_host::host_invokes(model) {
        if info.seam_call.is_some() {
            checks.remove(&info.base.invoke_id);
        }
    }
    checks
}

/// The C11 host interface: the header's declarations (`decls` — the records,
/// one invoker table per declared `type`, registration and typed completion)
/// and the source's definitions (`defs` — the adapter, and the two functions).
/// Both empty when the document has no typed host-run invoke.
///
/// A result whose field may be absent (docs/adr/0055, section 4) holds it in the
/// struct `sce/c/forge/optional.h` declares for its element and writes it with the
/// wire writer of `sce/c/forge/wire.h`: the two includes a machine of any data
/// model needs for it are named in `header_includes` and `source_includes`, empty
/// where no field is optional.
pub struct C11HostInvokerInterface {
    pub decls: String,
    pub defs: String,
    /// The lines the header includes before `decls`.
    pub header_includes: Vec<String>,
    /// The lines the source includes before `defs`.
    pub source_includes: Vec<String>,
    /// The completion record of each call of a seam the machine makes, and the
    /// function that writes it as JSON ([`c11_seam_result`]): the source's
    /// alone, since the machine makes the call itself and no host reads the
    /// record (docs/adr/0170, the amendment for a C11 machine that calls a
    /// seam). Empty for a machine that makes none.
    pub seam_results: String,
    /// The lines the source includes for [`Self::seam_results`]: the struct
    /// and the wire writer of a field that may be absent (docs/adr/0055,
    /// section 4), empty where no completion holds one.
    pub seam_result_includes: Vec<String>,
}

/// The line that includes the wire writer a C11 result's field that may be
/// absent is written through (docs/adr/0055, section 4).
const C11_WIRE_INCLUDE: &str = "#include <sce/c/forge/wire.h>";

/// The names of the completion record of the call of a seam the invocation
/// `field_suffix` of the C11 machine `sm` makes, and of the function that
/// writes it as the JSON `done.invoke.<id>` carries: named as a typed
/// result's and its writer are, which a call of a seam declares none of.
pub(crate) fn c11_seam_result_names(sm: &str, field_suffix: &str) -> (String, String) {
    let stem = c11_record_stem(sm, field_suffix, "Result");
    (format!("{stem}_t"), format!("{stem}_wire"))
}

/// The completion record of the call of a seam `invoke` makes, of the fields
/// `schema` declares, and the function that writes it as JSON, for the source
/// of the C11 machine `sm`. A field of an enumeration is held in the machine's
/// own type of it and written as the name its variant declares
/// (`static_enums`), as a payload's is; a text is borrowed from the operation's
/// answer for the length of the delivery.
fn c11_seam_result(
    sm: &str,
    invoke: &TypedHostInvoke<'_>,
    schema: &EntrySchema,
    static_enums: &[StaticEnumType],
) -> String {
    let (name, wire) = c11_seam_result_names(sm, invoke.field_suffix);
    let fields: String = schema
        .fields
        .iter()
        .map(|f| match record_enum(f, static_enums) {
            Some(declared) => format!("    {} {};\n", declared.ty, f.id),
            None => crate::forge::payload_fields::c11_record_field_decl(f),
        })
        .collect();
    let crate::forge::payload_fields::C11RecordWire { body } =
        crate::forge::payload_fields::c11_record_wire_of(&schema.fields, "result", static_enums);
    format!(
        "/* The completion of the call of a seam `<invoke id=\"{id}\">` makes (docs/adr/0170):\n   \
what the operation answered. A text is borrowed from the answer for the delivery. */\n\
typedef struct {tag}_s {{\n{fields}}} {name};\n\n\
/* The JSON `done.invoke.{id}` carries `result` as, into `out` of `cap` bytes;\n   \
false when it does not fit. */\n\
SCE_SM_FN static bool {wire}(const {name} *result, char *out, size_t cap) {{\n\
{body}    return true;\n}}\n\n",
        id = invoke.invoke_id,
        tag = name.trim_end_matches("_t"),
    )
}

/// The C11 host interface for `model`'s typed host-run invokes. `sm` is the
/// machine's symbol stem (`<prefix><name>`), and `data_len` the name of its
/// slot of `_event.data` (`forge::generator::c11_data_len`), the
/// most a result's record may take, written into the machine's scratch before
/// it completes the invocation (docs/adr/0086, sections 8.1 and 8.5 (d)).
///
/// C has no closure, so the invoker is a table of function pointers with the
/// `user_data` handed back to each, as the runtime's own registry is, and the
/// adapter is registered with that table as its `user_data`. The table must
/// outlive the registry it is registered in.
///
/// Refused, as `generate/unsupported-feature`, when a result holds an optional
/// text or byte string that declares no `sce:max-size`: the struct that holds it
/// is over the buffer of its bound, and a field with none has no buffer.
pub fn render_c11(
    model: &SCXMLModel,
    sm: &str,
    data_len: &str,
    static_enums: &[StaticEnumType],
) -> Result<C11HostInvokerInterface, GenerateError> {
    let mut decls = String::new();
    let mut defs = String::new();
    let mut header_includes: Vec<String> = Vec::new();
    let mut source_includes: Vec<String> = Vec::new();
    let mut seam_results = String::new();
    let mut seam_result_includes: Vec<String> = Vec::new();
    let entry_records = host_records(model);
    let typed = typed_host_invokes(model, &entry_records);
    if typed.is_empty() {
        return Ok(C11HostInvokerInterface {
            decls,
            defs,
            header_includes,
            source_includes,
            seam_results,
            seam_result_includes,
        });
    }
    // The declarations of the optional text and byte string a result holds, each
    // written once however many records hold it (the guards they are under say
    // the same to a program that includes another unit holding it).
    let mut declared = BTreeSet::new();
    // The same of the completions of the calls of a seam, which the source
    // declares for itself.
    let mut seam_declared = BTreeSet::new();
    for invoke in &typed {
        // A call of a seam is made by the machine itself, through the seam's
        // checked caller its host holds (docs/adr/0170, the amendment for a C11
        // machine that calls a seam), each argument handed in its own type: no
        // host reads its request, and its completion is the source's alone.
        if invoke.invoke_type == crate::forge::seam_call::SEAM_INVOKE_TYPE {
            if let Some(schema) = invoke.result {
                // A field that may be absent is held in the struct
                // `sce/c/forge/optional.h` declares for its element and written
                // through the wire writer, as a typed result's is; a text's is
                // over the buffer of its bound, which the build derived the
                // record with (`crate::forge::seam_call::carried`).
                for field in &schema.fields {
                    let EntryType::Optional { elem } = &field.sce_type else {
                        continue;
                    };
                    if seam_result_includes.is_empty() {
                        seam_result_includes
                            .push(crate::forge::static_lowering::C11_OPTIONAL_INCLUDE.into());
                        seam_result_includes.push(C11_WIRE_INCLUDE.to_string());
                    }
                    if let (SceType::String | SceType::Bytes, Some(bound)) = (elem, field.max_size)
                    {
                        if let Some(def) =
                            crate::forge::static_lowering::c11_optional_buffer_def(elem, bound)
                        {
                            if seam_declared.insert(def.clone()) {
                                seam_results.push_str(&format!("{def}\n\n"));
                            }
                        }
                    }
                }
                seam_results.push_str(&c11_seam_result(sm, invoke, schema, static_enums));
            }
            continue;
        }
        for (record, what, role) in records_of(invoke) {
            let Some(schema) = record else { continue };
            let stem = c11_record_stem(sm, invoke.field_suffix, what);
            let name = format!("{stem}_t");
            for field in &schema.fields {
                let EntryType::Optional { elem } = &field.sce_type else {
                    continue;
                };
                if header_includes.is_empty() {
                    header_includes
                        .push(crate::forge::static_lowering::C11_OPTIONAL_INCLUDE.into());
                    source_includes.push(C11_WIRE_INCLUDE.to_string());
                }
                match (elem, field.max_size) {
                    (SceType::String | SceType::Bytes, None) => {
                        return Err(crate::forge::static_lowering::optional_not_lowered(
                            &format!(
                                "the field `{}` of `{name}`, sce:type=\"{}\", a text or a byte \
                                 string with no sce:max-size, which the buffer it is held in is \
                                 declared over",
                                field.id,
                                field.sce_type.as_attr()
                            ),
                            Language::C11.canonical_name(),
                        ));
                    }
                    (SceType::String | SceType::Bytes, Some(bound)) => {
                        if let Some(def) =
                            crate::forge::static_lowering::c11_optional_buffer_def(elem, bound)
                        {
                            if declared.insert(def.clone()) {
                                decls.push_str(&format!("{def}\n\n"));
                            }
                        }
                    }
                    // A number and a `bool` are declared by the runtime's header,
                    // and an enum is refused where the schema is judged.
                    _ => {}
                }
            }
            let fields: String = schema
                .fields
                .iter()
                .map(crate::forge::payload_fields::c11_record_field_decl)
                .collect();
            decls.push_str(&format!(
                "/* {role} `<invoke id=\"{id}\">` with (SCE Accepted Subset \u{a7}2.12).\n   \
A text field of a request is borrowed from it, valid for the start call. */\n\
typedef struct {stem}_s {{\n{fields}}} {name};\n\n",
                id = invoke.invoke_id,
            ));
            if what == "Result" {
                let crate::forge::payload_fields::C11RecordWire { body } =
                    crate::forge::payload_fields::c11_record_wire(&schema.fields, "result");
                defs.push_str(&format!(
                    "/* The JSON `done.invoke.{id}` carries `result` as, into `out` of `cap` bytes;\n   \
false when it does not fit. */\n\
SCE_SM_FN static bool {stem}_wire(const {name} *result, char *out, size_t cap) {{\n\
{body}    return true;\n}}\n\n",
                    id = invoke.invoke_id,
                ));
            }
        }
    }
    // No invoker serves the type of a call of a seam, as none does on Rust
    // ([`render_rust`]).
    for (invoke_type, invokes) in by_type(&typed)
        .iter()
        .filter(|(invoke_type, _)| **invoke_type != crate::forge::seam_call::SEAM_INVOKE_TYPE)
    {
        let stem = c11_invoker_stem(sm, invoke_type);
        let table = format!("{stem}_t");
        let register = format!("{sm}_{REGISTRATION_HALF}{}", type_identifier(invoke_type));
        let fallback = has_untyped_invoke_of(model, invoke_type);
        let mut members = String::new();
        let mut start_arms = String::new();
        let mut cancel_arms = String::new();
        for invoke in invokes {
            let id = invoke.invoke_id;
            let snake = letter_case::to_snake_case(invoke.field_suffix.to_string());
            let request_t = format!("{}_t", c11_record_stem(sm, invoke.field_suffix, "Request"));
            let result_stem = c11_record_stem(sm, invoke.field_suffix, "Result");
            let complete = format!("{sm}_{COMPLETION_HALF}{snake}");
            let request_param = invoke
                .request
                .map(|_| format!("const {request_t} *request, "))
                .unwrap_or_default();
            let (returns, answer_param, answer_doc) = if invoke.result.is_some() {
                (
                    "bool",
                    format!(", {result_stem}_t *result"),
                    "Return true with `*result` filled to complete the invocation now.",
                )
            } else {
                (
                    "void",
                    ", sce_host_invoke_response_t *out".to_string(),
                    "Fill `*out` to complete the invocation now.",
                )
            };
            members.push_str(&format!(
                "    /* \u{a7}scxml-6.4: begin `<invoke id=\"{id}\">`. `token` names this start; a host\n       \
that finishes later hands it back to `{complete}`. {answer_doc} */\n    \
{returns} (*start_{snake})(void *user_data, {request_param}uint64_t token{answer_param});\n    \
/* \u{a7}scxml-6.4: `<invoke id=\"{id}\">`'s state exited while the start `token` names\n       \
was still running. Stop it. */\n    \
void (*cancel_{snake})(void *user_data, uint64_t token);\n"
            ));
            let read_request = match invoke.request {
                Some(schema) => {
                    let reads: Vec<String> = schema
                        .fields
                        .iter()
                        .map(|f| c11_request_read(f.sce_type.present_type(), &f.id))
                        .collect();
                    format!(
                        "            {request_t} request;\n            \
memset(&request, 0, sizeof(request));\n            \
/* The start site checked every field, so a reading that fails is a broken\n               \
promise between two halves of generated code; stop rather than hand the\n               \
host a record the document never sent. */\n            \
if (!({})) {{\n                SCE_UNREACHED();\n            }}\n",
                        reads.join(" &&\n                  ")
                    )
                }
                None => String::new(),
            };
            let request_arg = if invoke.request.is_some() {
                "&request, "
            } else {
                ""
            };
            let start = if invoke.result.is_some() {
                format!(
                    "            {result_stem}_t result;\n            \
memset(&result, 0, sizeof(result));\n            \
if (invoker->start_{snake}(invoker->user_data, {request_arg}event->token, &result)) {{\n                \
/* docs/adr/0086, section 8.5 (b): written into the machine's storage, or\n                   \
refused whole, which the machine counts and raises. */\n                \
if (out->text != NULL && {result_stem}_wire(&result, out->text, out->text_cap)) {{\n                    \
out->has_done_data = true;\n                    \
out->done_data = out->text;\n                \
}} else {{\n                    \
out->oversized = true;\n                \
}}\n            \
}}\n"
                )
            } else {
                format!(
                    "            invoker->start_{snake}(invoker->user_data, {request_arg}event->token, out);\n"
                )
            };
            start_arms.push_str(&format!(
                "        if (sce_text_compare(event->invoke_id, \"{id}\") == 0) {{\n{read_request}{start}            return;\n        }}\n"
            ));
            cancel_arms.push_str(&format!(
                "        if (sce_text_compare(event->invoke_id, \"{id}\") == 0) {{\n            \
invoker->cancel_{snake}(invoker->user_data, event->token);\n            return;\n        }}\n"
            ));
            if invoke.result.is_some() {
                decls.push_str(&format!(
                    "/* Complete `<invoke id=\"{id}\">`'s start `token` with its record —\n   \
`_complete_host_invoke` with the record's JSON, so a stale or unknown token is\n   \
refused the same way (false), as is a record too long for {data_len}. */\n\
bool {complete}({sm}_t *sm, uint64_t token, const {result_stem}_t *result);\n\n"
                ));
                defs.push_str(&format!(
                    "SCE_SM_FN bool {complete}({sm}_t *sm, uint64_t token, const {result_stem}_t *result) {{\n    \
/* sce-scratch-activity: result */\n    \
/* docs/adr/0086, section 8.5 (d): written into the machine's scratch. */\n    \
if (sm == NULL || !{result_stem}_wire(result, sm->scratch.result, sizeof(sm->scratch.result))) {{\n        \
return false;\n    }}\n    \
return {sm}_complete_host_invoke(sm, \"{invoke_type}\", \"{id}\", token, sm->scratch.result);\n}}\n\n"
                ));
            }
        }
        // An invoke of this type the document does not type still needs a
        // handler; without one the adapter could only drop it, and a start
        // nobody performed must read as error.execution, not as running.
        let (fallback_members, rest) = if fallback {
            (
                "    /* Serves the invokes of this type the document does not type. */\n    \
sce_host_invoke_handler_fn fallback;\n    void *fallback_user_data;\n",
                "    invoker->fallback(invoker->fallback_user_data, event, out);\n",
            )
        } else {
            // Every invoke of this type is typed, so no other id reaches this
            // handler.
            ("", "")
        };
        decls.push_str(&format!(
            "/* The host side of this document's typed `<invoke type=\"{invoke_type}\">`s (SCE\n   \
Accepted Subset \u{a7}2.12). Register it with `{register}`. */\n\
typedef struct {stem}_s {{\n    \
/* Handed back unchanged to every function below. */\n    void *user_data;\n{members}{fallback_members}}} {table};\n\n\
/* Register `invoker` as the handler for `type=\"{invoke_type}\"` in `registry`. The\n   \
table is borrowed, and must outlive the registry. False when the registry\n   \
refuses it. */\n\
bool {register}(sce_host_invoker_registry_t *registry, const {table} *invoker);\n\n"
        ));
        defs.push_str(&format!(
            "SCE_SM_FN static void {stem}_adapter(void *user_data, const sce_host_invoke_event_t *event,\n        \
sce_host_invoke_response_t *out) {{\n    \
const {table} *invoker = (const {table} *)user_data;\n    \
if (event->phase == SCE_HOST_INVOKE_START) {{\n{start_arms}    }} else {{\n{cancel_arms}    }}\n{rest}}}\n\n\
SCE_SM_FN bool {register}(sce_host_invoker_registry_t *registry, const {table} *invoker) {{\n    \
if (invoker == NULL) {{\n        return false;\n    }}\n    \
return sce_host_invoker_register(registry, \"{invoke_type}\", {stem}_adapter, (void *)invoker);\n}}\n\n"
        ));
    }
    Ok(C11HostInvokerInterface {
        decls,
        defs,
        header_includes,
        source_includes,
        seam_results,
        seam_result_includes,
    })
}

/// The `sce_request_read_*` call reading field `id` of type `ty` into the
/// adapter's local `request`.
fn c11_request_read(ty: &SceType, id: &str) -> String {
    let suffix = match ty {
        SceType::Uint8 => "u8",
        SceType::Uint16 => "u16",
        SceType::Uint32 => "u32",
        SceType::Uint64 => "u64",
        SceType::Int8 => "i8",
        SceType::Int16 => "i16",
        SceType::Int32 => "i32",
        SceType::Int64 => "i64",
        SceType::Float32 => "f32",
        SceType::Float64 => "f64",
        SceType::Bool => "bool",
        SceType::String => "text",
        SceType::Bytes => {
            return format!(
                "sce_request_read_bytes(event, \"{id}\", request.{id}, sizeof(request.{id}), &request.{id}_len)"
            )
        }
        SceType::Enum(_) => {
            unreachable!("{ENUM_FIELD_NOT_HERE}")
        }
    };
    format!("sce_request_read_{suffix}(event, \"{id}\", &request.{id})")
}

/// The `TypedRequest` reader for a field of type `ty`.
fn kotlin_request_reader(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "uint8",
        SceType::Uint16 => "uint16",
        SceType::Uint32 => "uint32",
        SceType::Uint64 => "uint64",
        SceType::Int8 => "int8",
        SceType::Int16 => "int16",
        SceType::Int32 => "int32",
        SceType::Int64 => "int64",
        SceType::Float32 => "float32",
        SceType::Float64 => "float64",
        SceType::Bool => "boolean",
        SceType::String => "string",
        SceType::Bytes => "bytes",
        SceType::Enum(_) => {
            unreachable!("{ENUM_FIELD_NOT_HERE}")
        }
    }
}

fn python_spelling(spelling: RequestFieldSpelling) -> String {
    match spelling {
        RequestFieldSpelling::Scalar(variant) => {
            format!("_RequestFieldType(\"{}\")", variant.to_ascii_lowercase())
        }
        RequestFieldSpelling::Bytes(cap) => format!("_RequestFieldType(\"bytes\", {cap})"),
    }
}

/// The Swift expression reading `f` out of the checked request `start`.
fn swift_request_reader(f: &EntryField) -> String {
    let id = &f.id;
    let integer = |ty: &str| format!("start.requestInteger(\"{id}\", as: {ty}.self)");
    match f.sce_type.present_type() {
        SceType::Uint8 => integer("UInt8"),
        SceType::Uint16 => integer("UInt16"),
        SceType::Uint32 => integer("UInt32"),
        SceType::Uint64 => integer("UInt64"),
        SceType::Int8 => integer("Int8"),
        SceType::Int16 => integer("Int16"),
        SceType::Int32 => integer("Int32"),
        SceType::Int64 => integer("Int64"),
        SceType::Float32 => format!("start.requestReal(\"{id}\", as: Float.self)"),
        SceType::Float64 => format!("start.requestReal(\"{id}\", as: Double.self)"),
        SceType::Bool => format!("start.requestBool(\"{id}\")"),
        SceType::String => format!("start.requestString(\"{id}\")"),
        SceType::Bytes => format!("start.requestBytes(\"{id}\")"),
        SceType::Enum(_) => {
            unreachable!("{ENUM_FIELD_NOT_HERE}")
        }
    }
}

/// The Go expression reading `f` out of the checked request `start`.
fn go_request_reader(f: &EntryField) -> String {
    let id = &f.id;
    let present = f.sce_type.present_type();
    let ty = crate::forge::type_spelling::go_type(present);
    match present {
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64 => {
            format!("sce.RequestUnsigned[{ty}](*start, \"{id}\")")
        }
        SceType::Int8 | SceType::Int16 | SceType::Int32 | SceType::Int64 => {
            format!("sce.RequestSigned[{ty}](*start, \"{id}\")")
        }
        SceType::Float32 | SceType::Float64 => format!("sce.RequestFloat[{ty}](*start, \"{id}\")"),
        SceType::Bool => format!("sce.RequestBool(*start, \"{id}\")"),
        SceType::String => format!("sce.RequestString(*start, \"{id}\")"),
        SceType::Bytes => format!("sce.RequestBytes(*start, \"{id}\")"),
        SceType::Enum(_) => {
            unreachable!("{ENUM_FIELD_NOT_HERE}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cpp_member_wise_equality;

    /// A C++ record compares member by member, in its declaration order, and
    /// `!=` is that comparison negated: C++17 has no defaulted comparison
    /// (docs/adr/0059, section 6).
    #[test]
    fn a_cpp_record_compares_member_by_member() {
        let written = cpp_member_wise_equality("ScanResult", ["level", "label"]);
        assert_eq!(
            written,
            "    bool operator==(const ScanResult &rhs) const {\n        \
             return this->level == rhs.level && this->label == rhs.label;\n    }\n\n    \
             bool operator!=(const ScanResult &rhs) const {\n        \
             return !(*this == rhs);\n    }\n"
        );
        assert!(
            !written.contains("= default"),
            "no defaulted comparison:\n{written}"
        );
    }

    /// A record of no member is equal to any other, and its `==` names no
    /// parameter it would not read, which `-Wextra` would refuse as unused.
    #[test]
    fn a_cpp_record_of_no_member_is_equal_to_any_other() {
        let written = cpp_member_wise_equality("Empty", Vec::<&str>::new());
        assert!(
            written.contains("bool operator==(const Empty &) const {\n        return true;\n    }"),
            "{written}"
        );
        assert!(
            written.contains("bool operator!=(const Empty &rhs) const {"),
            "{written}"
        );
    }
}
