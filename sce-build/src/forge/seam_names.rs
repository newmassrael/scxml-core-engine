// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The names of a seam (docs/adr/0170), as its interface and every caller of it
//! write them, in Rust and in C11: the caller's type, the parameters an entry
//! crosses in, and the call.

use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::import_context::ImportContext;
use crate::forge::lang_ctx::{C11Optional, LangCtx};
use crate::forge::model::ContractClause;
use crate::forge::model::{SceType, SeamLiteral, SeamModel, SeamOperation, SeamParam, SeamType};
use crate::forge::payload_names::event_schema_payload_type;
use crate::forge::seam::{fixed, ResultRecord};
use crate::forge::type_spelling::c_type;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::language::Language;
use crate::letter_case;
use std::collections::BTreeMap;

/// The refusal of a seam whose interface cannot be written in a language:
/// `generate/unsupported-feature`, at the document's root.
pub fn refused(m: &SeamModel, why: String) -> ForgeError {
    GenerateError::unsupported_at(
        format!("seam '{}': {why}", m.name),
        m.source_location.clone(),
    )
    .into()
}

/// The names one scope of the generated interface holds, each with what took
/// it, so that a second taker, or a word the language reserves, is refused by
/// name.
pub struct Scope<'m> {
    pub seam: &'m SeamModel,
    language: Language,
    taken: BTreeMap<String, String>,
}

impl<'m> Scope<'m> {
    pub fn new(seam: &'m SeamModel, language: Language) -> Self {
        Self {
            seam,
            language,
            taken: BTreeMap::new(),
        }
    }

    /// Take `name` for `what`.
    pub fn take(&mut self, name: &str, what: String) -> Result<(), ForgeError> {
        let language = self.language.display_name();
        if crate::reader_names::is_reserved_word(self.language, name) {
            return Err(refused(
                self.seam,
                format!("{what} is `{name}` in {language}, a word {language} reserves"),
            ));
        }
        if let Some(first) = self.taken.get(name) {
            return Err(refused(
                self.seam,
                format!("{first} and {what} are both `{name}` in {language}"),
            ));
        }
        self.taken.insert(name.to_string(), what);
        Ok(())
    }

    /// Hold `name`, a name the interface itself writes in this scope (a
    /// receiver, the world's parameter, the init), for `what`. A name of the
    /// document that meets it is refused by [`Self::take`]; it is not judged as
    /// a word the language reserves, since the interface writes it as the
    /// language spells it: `self` is Rust's receiver.
    pub fn hold(&mut self, name: &str, what: String) {
        self.taken.insert(name.to_string(), what);
    }
}

/// A name of the document as a function, a parameter or a field is spelled
/// in both lanes.
pub fn snake(name: &str) -> String {
    letter_case::to_snake_case(name.to_string())
}

/// Whether a value of `ty` is passed to a function of a seam's C11 header by
/// a pointer to the caller's: a byte string, a text, a fixed array and a list
/// of a count, each a `struct` of its buffer, and a byte string or a text
/// that may be absent, the `struct` of one; every other value is passed as it
/// is.
pub fn by_pointer(ty: &SeamType) -> bool {
    match ty.value() {
        Some(
            TypeOf::Bytes { .. }
            | TypeOf::Text { .. }
            | TypeOf::Regexp { .. }
            | TypeOf::List { .. },
        ) => true,
        Some(TypeOf::Optional { elem }) => in_a_buffer(elem),
        _ => false,
    }
}

/// Whether a value of `ty` is held in a buffer of its bound: a byte string and
/// a text, which no language copies as it copies a number.
fn in_a_buffer(ty: &ValueType) -> bool {
    matches!(
        ty,
        TypeOf::Bytes { .. } | TypeOf::Text { .. } | TypeOf::Regexp { .. }
    )
}

/// A literal as the document writes it.
pub fn written(literal: &SeamLiteral) -> String {
    match literal {
        SeamLiteral::Bool(value) => value.to_string(),
        SeamLiteral::Int(value) => value.to_string(),
        SeamLiteral::Variant(variant) => variant.clone(),
        SeamLiteral::EmptyBytes | SeamLiteral::EmptyText => String::new(),
        SeamLiteral::Null => "null".to_string(),
        SeamLiteral::Array(items) => items.iter().map(written).collect::<Vec<_>>().join(", "),
    }
}

/// The enumeration `ty` is of, when it is one.
fn enumeration(ty: &ValueType) -> Option<&str> {
    match ty {
        TypeOf::Scalar(SceType::Enum(reference)) => Some(&reference.alias),
        _ => None,
    }
}

/// The records the operations of a seam may answer, by the alias of their
/// import, as the import enrichment read each event schema the seam imports
/// (`ImportContext::record_type`): what the units and the harnesses read a
/// record's type and fields from (docs/adr/0170, the amendment in order step
/// 5). Each field's type reads in the seam's scope as it is written, which
/// `forge::seam::check` holds it to.
pub(super) fn result_records(imports: &[ImportContext]) -> BTreeMap<String, ResultRecord> {
    imports
        .iter()
        .filter(|import| import.kind == "event-schema")
        .filter_map(|import| {
            let record = import.record_type.as_ref()?;
            Some((
                import.alias.clone(),
                ResultRecord::of_types(record.name.clone(), record.fields.clone()),
            ))
        })
        .collect()
}

/// The storage a Rust unit of a seam names the payload of `record` in, `None` for
/// a payload that holds no text and no byte string and so names none
/// (docs/adr/0086, section 16.3). A seam holds its values inline, as its own byte
/// strings are (the amendment of 2026-12-07), but a change of a page that holds a
/// JSON object of no schema (docs/adr/0163, "Amendment (2026-12-25)", A1): the
/// caller lends the page from the frame of the call's body, a page is
/// `journal_page` changes, and an object of 16384 bytes held in place would make
/// it a frame of a megabyte. Such a change is held on the heap, which the runner
/// that ends the call off the engine's thread has. Each field's type is a value of
/// a seam's (`forge::seam::check`), so it names no record.
fn record_storage(record: &ResultRecord) -> Option<&'static str> {
    let holds = |ty: &ValueType| {
        crate::forge::schema_unit_type::holds_storage(
            ty,
            &crate::forge::value_type::TypeScope::default(),
        )
    };
    if record
        .fields
        .iter()
        .any(|(_, ty)| ty.json_object().is_some())
    {
        Some("Heap")
    } else if record.fields.iter().any(|(_, ty)| holds(ty)) {
        Some("Inline")
    } else {
        None
    }
}

/// The type of the record `alias` names among `records`, as `language` names
/// the payload of the event schema that declares it from a unit beside it.
fn record_type(
    records: &BTreeMap<String, ResultRecord>,
    alias: &str,
    language: Language,
) -> String {
    match records.get(alias) {
        Some(record) => {
            let payload = event_schema_payload_type(&record.document, language);
            match record_storage(record) {
                Some(storage) if matches!(language, Language::Rust) => {
                    format!("{payload}<::sce_forge_runtime::portable::{storage}>")
                }
                _ => payload,
            }
        }
        None => unreachable!(
            "the record `{alias}` an operation answers is imported, as forge::seam::check holds \
             it, and these names are made with the seam's imports (with_records)"
        ),
    }
}

/// The bound of a byte string or a text as a seam's units name its type
/// (docs/adr/0170, the amendment for the first seam written above another,
/// item 4): the number of bytes the build holds it at, and the limit that
/// moves it, where the document names one (`bytes[frame_max=64]`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ByteBound {
    pub max: u32,
    pub limit: Option<String>,
}

impl ByteBound {
    /// The bound of a byte string a type writes.
    pub fn of(bound: &crate::forge::value_type::Bound) -> Self {
        Self {
            max: bound.max,
            limit: bound.limit.clone(),
        }
    }

    /// The bound as the document writes it in the bracket: `64`, or
    /// `frame_max=64` at the number the build resolved the limit to.
    pub fn written(&self) -> String {
        match &self.limit {
            Some(limit) => format!("{limit}={}", self.max),
            None => self.max.to_string(),
        }
    }
}

/// A variant of an imported enumeration, as `l`'s language names it.
pub fn variant(l: &LangCtx, alias: &str, variant: &str) -> String {
    let imported = l.enum_import(alias);
    crate::forge::enum_naming::variant_ref(
        l.language(),
        &imported.qualified,
        &imported.source_name,
        variant,
    )
}

/// Whether a Rust function of a seam takes a value of `ty` by reference: a
/// byte string, a text and a list of a count, which are held in place and no
/// `Copy`, and a byte string or a text that may be absent, the `Option` of
/// one. What spells a parameter and what passes an argument both ask here.
pub fn by_reference(ty: &SeamType) -> bool {
    match ty.value() {
        Some(TypeOf::Bytes { .. } | TypeOf::Text { .. } | TypeOf::Regexp { .. }) => true,
        Some(TypeOf::List { max, .. }) => !fixed(max),
        Some(TypeOf::Optional { elem }) => in_a_buffer(elem),
        _ => false,
    }
}

/// The Rust names of the interface of the seam `m`.
pub struct RustNames {
    /// The document's name in Pascal case, the stem of every type.
    pub pascal: String,
    /// The unit the names are read through from outside it, `<unit>::`;
    /// empty inside the unit.
    unit: String,
    /// The records the seam's operations may answer, by alias; empty until
    /// [`Self::with_records`] reads them.
    pub records: BTreeMap<String, ResultRecord>,
}

impl RustNames {
    pub fn of(m: &SeamModel) -> Self {
        Self::named(&m.name)
    }

    /// The names of the interface of the seam whose document is named `name`.
    pub fn named(name: &str) -> Self {
        Self {
            pascal: letter_case::to_pascal_case(name.to_string()),
            unit: String::new(),
            records: BTreeMap::new(),
        }
    }

    /// These names, each record an operation answers named as the unit of its
    /// event schema, beside the seam's, names it (the amendment in order step
    /// 5): read through the `use` line of its import, in the seam's unit.
    pub fn with_records(self, imports: &[ImportContext]) -> Self {
        Self {
            records: result_records(imports),
            ..self
        }
    }

    /// The records the seam's operations may answer, by alias.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn records(&self) -> &BTreeMap<String, ResultRecord> {
        &self.records
    }

    /// The names of the interface of the seam `m`, read from outside its
    /// unit, `unit`: a type of it as `unit::<Type>`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_unit(m: &SeamModel, unit: &str) -> Self {
        Self {
            unit: format!("{unit}::"),
            ..Self::of(m)
        }
    }

    /// `name`, an item of the unit, as it is read where these names are.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn qualified(&self, name: &str) -> String {
        format!("{}{name}", self.unit)
    }

    /// The trait of the world's calls, `<Seam>World`.
    pub fn world_trait(&self) -> String {
        format!("{}World", self.pascal)
    }

    /// The trait of the operations, `<Seam>`.
    pub fn operations_trait(&self) -> String {
        self.pascal.clone()
    }

    /// The abstract state's struct, `<Seam>State`.
    pub fn state_type(&self) -> String {
        format!("{}State", self.pascal)
    }

    /// The trait of the abstraction, `<Seam>Abstraction`.
    pub fn abstraction_trait(&self) -> String {
        format!("{}Abstraction", self.pascal)
    }

    /// The breach of a call, `<Seam>Fault` (docs/adr/0170, the amendment of
    /// order step 6, item 7).
    pub fn fault_type(&self) -> String {
        format!("{}Fault", self.pascal)
    }

    /// The trait of the checked calls, `<Seam>Calls`.
    pub fn calls_trait(&self) -> String {
        format!("{}Calls", self.pascal)
    }

    /// The checked caller, `<Seam>Caller`.
    pub fn caller_type(&self) -> String {
        format!("{}Caller", self.pascal)
    }

    /// The change of the page of the operation `operation` that pulls,
    /// `<Seam><Operation>Change` (docs/adr/0243, D2): one variant per record
    /// its `page` names.
    pub fn pull_change(&self, operation: &str) -> String {
        self.of_operation(operation, "Change")
    }

    /// An entry of the page of the operation `operation` that pulls,
    /// `<Seam><Operation>Entry`: its change, its origin and its version.
    pub fn pull_entry(&self, operation: &str) -> String {
        self.of_operation(operation, "Entry")
    }

    /// The page the caller of the operation `operation` that pulls lends its
    /// body, `<Seam><Operation>Page`.
    pub fn pull_page(&self, operation: &str) -> String {
        self.of_operation(operation, "Page")
    }

    /// `<Seam><Operation><stem>`, read where these names are.
    fn of_operation(&self, operation: &str, stem: &str) -> String {
        format!(
            "{}{}{}{stem}",
            self.unit,
            self.pascal,
            letter_case::to_pascal_case(operation.to_string())
        )
    }

    /// The associated type of the world's trait a handle named `handle` is.
    pub fn handle(&self, handle: &str) -> String {
        letter_case::to_pascal_case(handle.to_string())
    }

    /// The alias of a byte string of `bound`, held in place: `<Seam>Bytes<N>`
    /// for a bound the document writes as a number, and `<Seam>Bytes<Limit>`
    /// for one it names, `bytes[frame_max=64]` as `<Seam>BytesFrameMax`, so
    /// that code naming the type compiles unchanged at every number a
    /// deployment gives the limit (docs/adr/0170, the amendment for the first
    /// seam written above another, item 4).
    pub fn bytes(&self, bound: &ByteBound) -> String {
        self.held_in_place("Bytes", bound)
    }

    /// The alias of a text of `bound`, held in place, named as a byte string's
    /// is ([`Self::bytes`]): `<Seam>Text<N>`, or `<Seam>Text<Limit>` for a
    /// bound the document names (the amendment for a call that carries a byte
    /// string and a text).
    pub fn text(&self, bound: &ByteBound) -> String {
        self.held_in_place("Text", bound)
    }

    /// The alias of a value of `bound` held in place, `<Seam><stem><N>` or
    /// `<Seam><stem><Limit>`.
    fn held_in_place(&self, stem: &str, bound: &ByteBound) -> String {
        match &bound.limit {
            Some(limit) => format!(
                "{}{}{stem}{}",
                self.unit,
                self.pascal,
                letter_case::to_pascal_case(limit.clone())
            ),
            None => format!("{}{}{stem}{}", self.unit, self.pascal, bound.max),
        }
    }

    /// The Rust type of a value of `ty`.
    pub fn value(&self, l: &LangCtx, ty: &ValueType) -> String {
        match ty {
            TypeOf::Scalar(scalar) => l.type_name(scalar).into_owned(),
            TypeOf::Bytes { max } => self.bytes(&ByteBound::of(max)),
            TypeOf::Text { max } | TypeOf::Regexp { max } => self.text(&ByteBound::of(max)),
            TypeOf::List { elem, max } if fixed(max) => {
                format!("[{}; {}]", self.value(l, elem), max.max)
            }
            // A list of a count is the runtime's bounded list held in place,
            // as a byte string, a list of bytes, is (docs/adr/0170, the
            // amendment for a value that may be absent, item 4).
            TypeOf::List { elem, max } => format!(
                "::sce_forge_runtime::portable::BoundedList<{}, {}, ::sce_forge_runtime::portable::Inline>",
                self.value(l, elem),
                max.max
            ),
            TypeOf::Optional { elem } => format!("Option<{}>", self.value(l, elem)),
            TypeOf::Record { alias } => record_type(&self.records, alias, Language::Rust),
            other => unreachable!(
                "a seam takes no `{other}`: its reader admits the bounded types alone \
                 (forge::seam::admits)"
            ),
        }
    }

    /// The Rust type of a slot of `ty` in the world's trait, a handle as the
    /// trait's associated type.
    pub fn slot(&self, l: &LangCtx, ty: &SeamType) -> String {
        match ty {
            SeamType::Value(value) => self.value(l, value),
            SeamType::Handle { handle } => format!("Self::{}", self.handle(handle)),
            SeamType::OptionalHandle { optional_handle } => {
                format!("Option<Self::{}>", self.handle(optional_handle))
            }
        }
    }

    /// A parameter of `ty`: a byte string, a text, a list of a count and a
    /// byte string or a text that may be absent by reference
    /// ([`by_reference`]), every other value as it is.
    pub(crate) fn param(&self, l: &LangCtx, ty: &SeamType) -> String {
        if by_reference(ty) {
            format!("&{}", self.slot(l, ty))
        } else {
            self.slot(l, ty)
        }
    }

    /// A literal of `ty`, as a field's `initial` writes it.
    pub fn literal(&self, l: &LangCtx, literal: &SeamLiteral, ty: &ValueType) -> String {
        match (literal, ty) {
            (SeamLiteral::Null, TypeOf::Optional { .. }) => "None".to_string(),
            (present, TypeOf::Optional { elem }) => {
                format!("Some({})", self.literal(l, present, elem))
            }
            (SeamLiteral::Array(items), TypeOf::List { elem, max }) if !fixed(max) => {
                if items.is_empty() {
                    format!("<{}>::new()", self.value(l, ty))
                } else {
                    format!(
                        "<{}>::proven(&[{}])",
                        self.value(l, ty),
                        items
                            .iter()
                            .map(|item| self.literal(l, item, elem))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
            (SeamLiteral::Bool(value), _) => value.to_string(),
            (SeamLiteral::Int(value), _) => value.to_string(),
            (SeamLiteral::Variant(name), TypeOf::Scalar(SceType::Enum(reference))) => {
                variant(l, &reference.alias, name)
            }
            (SeamLiteral::EmptyBytes, TypeOf::Bytes { max }) => {
                format!("{}::new()", self.bytes(&ByteBound::of(max)))
            }
            (SeamLiteral::EmptyText, TypeOf::Text { max } | TypeOf::Regexp { max }) => {
                format!("{}::new()", self.text(&ByteBound::of(max)))
            }
            (SeamLiteral::Array(items), TypeOf::List { elem, .. }) => format!(
                "[{}]",
                items
                    .iter()
                    .map(|item| self.literal(l, item, elem))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            (literal, ty) => unreachable!(
                "`{}` is no literal of `{ty}`: the reader holds each initial value to its \
                 field's type",
                written(literal)
            ),
        }
    }

    /// The parameters of a function after its receiver and its world, each
    /// taken in `scope`.
    pub fn params(
        &self,
        l: &LangCtx,
        params: &[SeamParam],
        scope: &mut Scope<'_>,
        of: &str,
    ) -> Result<String, ForgeError> {
        let mut spelled = String::new();
        for p in params {
            let ident = snake(&p.name);
            scope.take(&ident, format!("the parameter `{}` of {of}", p.name))?;
            spelled.push_str(&format!(", {ident}: {}", self.param(l, &p.sce_type)));
        }
        Ok(spelled)
    }
}

/// The names a statechart that imports the seam whose document is named `name`
/// spells the seam's checked calls and its breach by (docs/adr/0170, the
/// amendment of order step 6, items 7 and 9): `<Seam>Calls` and `<Seam>Fault`,
/// as the seam's unit declares them.
pub fn seam_caller_names(name: &str) -> (String, String) {
    let names = RustNames::named(name);
    (names.calls_trait(), names.fault_type())
}

/// The checked caller of the seam whose document is named `name`, as its unit
/// declares it: `<Seam>Caller`, which a program that builds the host of a
/// machine makes of the body and the world it is given (docs/adr/0238, D1).
pub(crate) fn seam_caller_type(name: &str) -> String {
    RustNames::named(name).caller_type()
}

/// The type a statechart that imports the seam whose document is named `name`,
/// through its unit `unit`, holds a byte string or a text of `ty` in to pass
/// it to the seam (the amendment of docs/adr/0170 for a call that carries a
/// byte string and a text): the seam's alias of it, `<unit>::<Seam>Bytes<N>` or
/// `<unit>::<Seam>Text<N>`, as the seam's unit declares it. `None` for a value
/// of any other type, which the call passes as it is.
pub(crate) fn seam_sequence_type(name: &str, unit: &str, ty: &ValueType) -> Option<String> {
    let names = RustNames {
        unit: format!("{unit}::"),
        ..RustNames::named(name)
    };
    match ty {
        TypeOf::Bytes { max } => Some(names.bytes(&ByteBound::of(max))),
        TypeOf::Text { max } | TypeOf::Regexp { max } => Some(names.text(&ByteBound::of(max))),
        _ => None,
    }
}

/// The C11 type of the checked caller of the seam `m`, `<seam>_caller_t`, as
/// a machine that imports the seam names it (docs/adr/0170, the amendment for
/// a C11 machine that calls a seam): what the accessor of the machine's host
/// answers a pointer to.
pub(crate) fn seam_c_caller_type(m: &SeamModel) -> String {
    CNames::of(m).caller_type()
}

/// The C11 function a machine that imports the seam `m` calls its operation
/// `operation` through, `<seam>_call_<operation>`, which checks the call
/// (docs/adr/0170, the amendment for a C11 machine that calls a seam).
pub(crate) fn seam_c_call(m: &SeamModel, operation: &str) -> String {
    CNames::of(m).call(operation)
}

/// The C11 type the header of the seam `m` holds a byte string or a text of
/// `ty` in, and the function that fills one from the runtime's view of bytes
/// or from a text that fits it: the seam's own name of the two where the
/// document names the bound by a limit, and the buffer of the bound every
/// unit shares otherwise ([`CNames::value`]). `None` for a value of any other
/// type, which a call passes as it is.
pub fn seam_c_sequence(m: &SeamModel, ty: &ValueType) -> Option<(String, String)> {
    let names = CNames::of(m);
    match ty {
        TypeOf::Bytes { max } => {
            let bound = ByteBound::of(max);
            Some(if bound.limit.is_some() {
                (names.bytes(&bound), names.bytes_of(&bound))
            } else {
                (
                    crate::forge::static_lowering::c_bytes_storage_type(bound.max),
                    crate::forge::static_lowering::c_bytes_storage_of(bound.max),
                )
            })
        }
        TypeOf::Text { max } | TypeOf::Regexp { max } => {
            let bound = ByteBound::of(max);
            Some(if bound.limit.is_some() {
                (names.text(&bound), names.text_of(&bound))
            } else {
                (
                    crate::forge::static_lowering::c_string_storage_type(bound.max),
                    crate::forge::static_lowering::c_string_storage_of(bound.max),
                )
            })
        }
        _ => None,
    }
}

/// The struct the header of the seam `m` holds a list of a count in, as a C11
/// machine that passes one names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeamCList {
    /// The struct's type, `<seam>_<element>_list_<N>_t`.
    pub ty: String,
    /// The most elements it holds.
    pub bound: u32,
    /// For a list of texts, the most bytes of each element's buffer, which
    /// a C11 machine fills where the list stands from its characters, as
    /// [`seam_c_sequence`]'s function would (docs/adr/0175, D11); `None` for
    /// a list of numbers, each copied as it is.
    pub text: Option<u32>,
}

/// The struct the header of the seam `m` holds a list of a count of `ty` in
/// ([`CNames::value`]); `None` for a value of any other type, a fixed array
/// among them.
pub(crate) fn seam_c_list(m: &SeamModel, ty: &ValueType) -> Option<SeamCList> {
    match ty {
        TypeOf::List { elem, max } if !fixed(max) => Some(SeamCList {
            ty: CNames::of(m).list(elem, max.max),
            bound: max.max,
            text: match &**elem {
                TypeOf::Text { max } | TypeOf::Regexp { max } => Some(max.max),
                _ => None,
            },
        }),
        _ => None,
    }
}

/// How a value crosses an entry of a seam's C11 header (docs/adr/0170, the
/// amendment for a C++ machine that calls a seam), in a type C and C++ spell
/// alike: what the header that defines an entry and the machine that declares
/// and calls it both read a parameter's and an answer's form from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryCrossing {
    /// A `bool` or an integer, in the type named, as it is.
    Plain(&'static str),
    /// A value of an enumeration, as the number its document declares for it,
    /// widened to 64 bits: a number of a signed carrier with its sign.
    Number,
    /// A byte string: its bytes and their count where it is taken, and a
    /// buffer, the bytes it holds and the place of the count where it is
    /// answered.
    Bytes,
    /// A text: its characters ended by a NUL where it is taken, and a buffer
    /// and the bytes it holds, its terminator's among them, where it is
    /// answered.
    Text,
    /// A `bool` or an integer that may be absent, in the type named: whether
    /// it is present, then its value, which is one only where it is present.
    Absent(&'static str),
    /// A text that may be absent, where it is answered: whether it is
    /// present, then the buffer and the bytes it holds, as a text's. No entry
    /// takes one ([`Self::given`]).
    AbsentText,
    /// A byte string that may be absent: whether it is present, then what a
    /// byte string crosses as, where it is taken and where it is answered
    /// (docs/adr/0212, the order of work, step 6).
    AbsentBytes,
    /// A list of a count of integers, each in the type named, where it is
    /// taken: its elements and their count. No entry answers one
    /// ([`Self::answers`]).
    Listed(&'static str),
    /// A list of a count of texts, where it is taken: the characters of
    /// each, ended by a NUL, and their count. No entry answers one
    /// ([`Self::answers`]).
    ListedTexts,
}

impl EntryCrossing {
    /// Whether a value of `scalar` crosses as it is ([`Self::Plain`]): a
    /// `bool` or a fixed-width integer, which C and C++ spell alike.
    pub(crate) fn plain(scalar: &SceType) -> bool {
        !matches!(scalar, SceType::Enum(_))
            && (matches!(scalar, SceType::Bool) || scalar.int_value_range().is_some())
    }

    /// Whether `scalar` is a fixed-width integer: what a list of a count an
    /// entry takes holds, beside a text. A `bool` is none: no entry takes
    /// a list of them yet.
    pub fn integer(scalar: &SceType) -> bool {
        !matches!(scalar, SceType::Bool) && Self::plain(scalar)
    }

    /// How a value of `ty` crosses; `None` for a type no entry carries: a
    /// fixed array, which no statechart holds a value of, a value that may
    /// be absent of any element but a `bool`, an integer, a byte string and
    /// a text, and a list of a count of any element but an integer and a text.
    pub fn of(ty: &ValueType) -> Option<Self> {
        Some(match ty {
            TypeOf::Scalar(SceType::Enum(_)) => Self::Number,
            TypeOf::Scalar(scalar) if Self::plain(scalar) => Self::Plain(c_type(scalar)),
            TypeOf::Bytes { .. } => Self::Bytes,
            TypeOf::Text { .. } | TypeOf::Regexp { .. } => Self::Text,
            TypeOf::Optional { elem } => match &**elem {
                TypeOf::Scalar(scalar) if Self::plain(scalar) => Self::Absent(c_type(scalar)),
                TypeOf::Text { .. } | TypeOf::Regexp { .. } => Self::AbsentText,
                TypeOf::Bytes { .. } => Self::AbsentBytes,
                _ => return None,
            },
            TypeOf::List { elem, max } if !fixed(max) => match &**elem {
                TypeOf::Scalar(scalar) if Self::integer(scalar) => Self::Listed(c_type(scalar)),
                TypeOf::Text { .. } | TypeOf::Regexp { .. } => Self::ListedTexts,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// Whether an entry takes a value that crosses so as a parameter: every
    /// form but a text that may be absent, which an entry answers and never
    /// takes, since the struct that holds one is filled inside no expression
    /// of C11.
    fn given(self) -> bool {
        !matches!(self, Self::AbsentText)
    }

    /// Whether an entry answers a value that crosses so: every form but a
    /// list of a count, which an entry takes and never answers, since a call
    /// carries one into an operation alone.
    pub(crate) fn answers(self) -> bool {
        !matches!(self, Self::Listed(_) | Self::ListedTexts)
    }

    /// The parameters an entry takes a value named `ident` by.
    fn taken(self, ident: &str) -> String {
        match self {
            Self::Plain(ty) => format!("{ty} {ident}"),
            Self::Number => format!("uint64_t {ident}"),
            Self::Bytes => format!("const uint8_t *{ident}, size_t {}", entry_len(ident)),
            Self::Text => format!("const char *{ident}"),
            Self::Absent(ty) => format!("bool {}, {ty} {ident}", entry_has(ident)),
            Self::AbsentBytes => format!(
                "bool {}, const uint8_t *{ident}, size_t {}",
                entry_has(ident),
                entry_len(ident)
            ),
            Self::AbsentText => {
                unreachable!("no entry takes a text that may be absent (EntryShape::of)")
            }
            Self::Listed(ty) => format!("const {ty} *{ident}, size_t {}", entry_len(ident)),
            Self::ListedTexts => {
                format!("const char *const *{ident}, size_t {}", entry_len(ident))
            }
        }
    }

    /// The parameters an entry answers a value through, the places `places`
    /// names ([`entry_places`]).
    fn answered(self, places: &EntryPlaces) -> String {
        let EntryPlaces { out, cap, len, has } = places;
        match self {
            Self::Plain(ty) => format!("{ty} *{out}"),
            Self::Number => format!("uint64_t *{out}"),
            Self::Bytes => format!("uint8_t *{out}, size_t {cap}, size_t *{len}"),
            Self::Text => format!("char *{out}, size_t {cap}"),
            Self::Absent(ty) => format!("bool *{has}, {ty} *{out}"),
            Self::AbsentText => format!("bool *{has}, char *{out}, size_t {cap}"),
            Self::AbsentBytes => {
                format!("bool *{has}, uint8_t *{out}, size_t {cap}, size_t *{len}")
            }
            Self::Listed(_) | Self::ListedTexts => {
                unreachable!("no entry answers a list of a count (EntryShape::of)")
            }
        }
    }
}

/// The parameter of an entry that carries the count of the bytes of the byte
/// string `ident`, or of the elements of the list of a count `ident`.
pub fn entry_len(ident: &str) -> String {
    format!("sce_seam_len_{ident}")
}

/// The parameter of an entry that says whether `ident`, a value that may be
/// absent, is present.
pub fn entry_has(ident: &str) -> String {
    format!("sce_seam_has_{ident}")
}

/// The parameters of an entry a value is answered through: the place, or the
/// buffer, of the value; the bytes a buffer holds; the place of the count of
/// a byte string's bytes; and the place that says whether a value that may be
/// absent is present.
pub struct EntryPlaces {
    pub out: String,
    pub cap: String,
    pub len: String,
    pub has: String,
}

/// The places an entry answers the field `field` of a record through, or, for
/// `None`, a result that is no record. Each stem is a name of the header's
/// own, and no stem begins another, so no two places of one entry are one
/// name, whatever a field is called.
pub fn entry_places(field: Option<&str>) -> EntryPlaces {
    let place = |stem: &str| match field {
        Some(field) => format!("sce_seam_{stem}_{field}"),
        None => format!("sce_seam_{stem}"),
    };
    EntryPlaces {
        out: place("out"),
        cap: place("outcap"),
        len: place("outlen"),
        has: place("outhas"),
    }
}

/// What crosses the entry of one operation: each parameter, by the identifier
/// the header names it by, and each value the operation answers, by the field
/// of the record it is, or `None` for a result that is no record, in the
/// order the seam and the record declare them.
pub struct EntryShape<'m> {
    pub params: Vec<(String, EntryCrossing)>,
    pub answers: Vec<(Option<&'m str>, EntryCrossing)>,
}

impl<'m> EntryShape<'m> {
    /// The shape of the entry of `op`, a record it answers read from
    /// `records`; `None` for an operation that takes or answers a value no
    /// entry carries ([`EntryCrossing::of`]), takes one an entry only
    /// answers ([`EntryCrossing::given`]), or answers one an entry only
    /// takes ([`EntryCrossing::answers`]), which has none.
    pub fn of(op: &'m SeamOperation, records: &'m BTreeMap<String, ResultRecord>) -> Option<Self> {
        let params = op
            .params
            .iter()
            .map(|param| {
                let crossing = EntryCrossing::of(param.sce_type.value()?)?;
                crossing.given().then(|| (snake(&param.name), crossing))
            })
            .collect::<Option<Vec<_>>>()?;
        let answers = match &op.result {
            None => Vec::new(),
            Some(result) => match result.record_alias() {
                Some(alias) => records
                    .get(alias)?
                    .fields
                    .iter()
                    .map(|(field, ty)| Some((Some(field.as_str()), EntryCrossing::of(ty)?)))
                    .collect::<Option<Vec<_>>>()?,
                None => vec![(None, EntryCrossing::of(result.value()?)?)],
            },
        };
        answers
            .iter()
            .all(|(_, crossing)| crossing.answers())
            .then_some(Self { params, answers })
    }

    /// Whether the entry takes a list of a count.
    pub fn carries_list(&self) -> bool {
        self.params.iter().any(|(_, crossing)| {
            matches!(
                crossing,
                EntryCrossing::Listed(_) | EntryCrossing::ListedTexts
            )
        })
    }

    /// Whether a value that may be absent crosses the entry, as a parameter
    /// or in what it answers.
    pub fn carries_absent(&self) -> bool {
        self.params
            .iter()
            .map(|(_, crossing)| crossing)
            .chain(self.answers.iter().map(|(_, crossing)| crossing))
            .any(|crossing| {
                matches!(
                    crossing,
                    EntryCrossing::Absent(_)
                        | EntryCrossing::AbsentText
                        | EntryCrossing::AbsentBytes
                )
            })
    }

    /// The declaration of the entry `function` of a seam whose checked
    /// caller is the struct `caller`, with no `;` after it: one text, which
    /// the seam's C11 header declares and defines the entry by and a C++
    /// machine that imports the seam declares it by.
    pub fn prototype(&self, function: &str, caller: &str) -> String {
        let mut params = format!("{caller} *{ENTRY_CALLER}");
        for (ident, crossing) in &self.params {
            params.push_str(", ");
            params.push_str(&crossing.taken(ident));
        }
        for (field, crossing) in &self.answers {
            params.push_str(", ");
            params.push_str(&crossing.answered(&entry_places(*field)));
        }
        format!(
            "int {function}({params}, const char **{ENTRY_CLAUSE}, uint64_t *{ENTRY_WITHIN_US}, \
             uint64_t *{ENTRY_TOOK_US})"
        )
    }
}

/// The parameter of an entry that is handed the seam's checked caller.
pub const ENTRY_CALLER: &str = "sce_seam_caller";

/// The parameter of an entry the clause a call broke is answered through.
pub const ENTRY_CLAUSE: &str = "sce_seam_clause";

/// The parameter of an entry the time a late call was allowed is answered
/// through.
pub const ENTRY_WITHIN_US: &str = "sce_seam_within_us";

/// The parameter of an entry the time a late call took is answered through.
pub const ENTRY_TOOK_US: &str = "sce_seam_took_us";

/// The entry of an operation of a seam, as a C++ machine that imports the
/// seam reads it (docs/adr/0170, the amendment for a C++ machine that calls a
/// seam).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeamEntry {
    /// The function, `<seam>_enter_<operation>`.
    pub function: String,
    /// Its declaration, with no `;` after it, the text the seam's C11 header
    /// declares it by.
    pub(crate) prototype: String,
}

/// The entry of the operation `operation` of the seam `m`, a record it
/// answers read from `records`: the function of external linkage the seam's
/// C11 header declares over the operation's checked call, whose every
/// parameter is a type C and C++ spell alike ([`EntryCrossing`]). `None` for
/// an operation the seam does not declare, and for one that has no entry
/// ([`EntryShape::of`]).
pub(crate) fn seam_c_entry(
    m: &SeamModel,
    records: &BTreeMap<String, ResultRecord>,
    operation: &str,
) -> Option<SeamEntry> {
    let names = CNames::of(m);
    let op = m.operations.iter().find(|op| op.name == operation)?;
    let shape = EntryShape::of(op, records)?;
    let function = names.entry(&op.name);
    Some(SeamEntry {
        prototype: shape.prototype(&function, &names.caller_struct()),
        function,
    })
}

/// The tag of the struct the checked caller of the seam `m` is,
/// `<seam>_caller`, as C and C++ both name it: what an entry is handed a
/// pointer to, and what a C++ machine that imports the seam declares and
/// never completes.
pub(crate) fn seam_c_caller_tag(m: &SeamModel) -> String {
    CNames::of(m).caller_tag()
}

/// The function of the Rust unit that checks the preconditions of the
/// operation `operation` that read only its parameters, `admit_<operation>`, which a
/// machine asks where a call of an operation that waits starts and its checked
/// caller asks before the body runs (docs/adr/0243, D1).
pub fn seam_admit_ident(operation: &str) -> String {
    format!("admit_{}", snake(operation))
}

/// The change and the page of the operation `operation` that pulls, of the
/// seam whose document is named `seam`, as its unit names them:
/// `<Seam><Operation>Change` and `<Seam><Operation>Page` (docs/adr/0243, D2).
pub(crate) fn seam_pull_types(seam: &str, operation: &str) -> (String, String) {
    let names = RustNames::named(seam);
    (names.pull_change(operation), names.pull_page(operation))
}

/// The C names of the interface of the seam `m`, every one carrying the
/// document's name, since C has no namespace to put them in.
pub struct CNames {
    pub prefix: String,
    /// The records the seam's operations may answer, by alias; empty until
    /// [`Self::with_records`] reads them.
    pub records: BTreeMap<String, ResultRecord>,
}

impl CNames {
    pub fn of(m: &SeamModel) -> Self {
        Self {
            prefix: snake(&m.name),
            records: BTreeMap::new(),
        }
    }

    /// These names, each record an operation answers named as the header of
    /// its event schema, which the seam's header includes, names it (the
    /// amendment in order step 5).
    pub fn with_records(self, imports: &[ImportContext]) -> Self {
        Self {
            records: result_records(imports),
            ..self
        }
    }

    /// The records the seam's operations may answer, by alias.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn records(&self) -> &BTreeMap<String, ResultRecord> {
        &self.records
    }

    /// `<seam>`, the start of every name of the header.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The struct a fixed array of `elem` and `bound` elements is held in,
    /// so that it is passed and returned as one value.
    pub fn array(&self, elem: &ValueType, bound: u32) -> String {
        let elem = match enumeration(elem) {
            Some(alias) => snake(alias),
            None => match elem {
                TypeOf::Scalar(scalar) => scalar.as_attr(),
                other => {
                    unreachable!("a seam's fixed array holds no `{other}` (forge::seam::admits)")
                }
            },
        };
        format!("{}_{elem}_array_{bound}_t", self.prefix)
    }

    /// The struct a list of a count of `elem` and at most `bound` elements
    /// is held in, its elements and the count of those it holds (docs/adr/0170,
    /// the amendment for a value that may be absent, item 4), named by its
    /// element and its bound.
    pub fn list(&self, elem: &ValueType, bound: u32) -> String {
        let elem = match elem {
            TypeOf::Scalar(SceType::Enum(reference)) => snake(&reference.alias),
            TypeOf::Scalar(scalar) => scalar.as_attr(),
            TypeOf::Bytes { max } => format!("bytes_{}", max.max),
            TypeOf::Text { max } | TypeOf::Regexp { max } => format!("string_{}", max.max),
            other => {
                unreachable!("a seam's list holds no `{other}` (forge::seam::admits)")
            }
        };
        format!("{}_{elem}_list_{bound}_t", self.prefix)
    }

    /// The struct a value of `elem` that may be absent is held in, the one
    /// `sce/c/forge/optional.h` gives every such value in C11
    /// (`sce_optional_<elem>_t`, docs/adr/0055), and what a header declares
    /// for it first: nothing for a number or a `bool`, the runtime's own; for
    /// an enumeration the struct over its type; and for a byte string or a
    /// text the struct over the buffer of its bound, `sce_optional_bytes_<N>_t`
    /// or `sce_optional_string_<N>_t`, named by the number the build resolved
    /// the bound to, whatever limit the document names it by, since it is the
    /// type every unit of a program holds such a value in.
    pub fn optional(&self, l: &LangCtx, elem: &ValueType) -> C11Optional {
        match elem {
            TypeOf::Scalar(scalar) => l.c11_codec_optional(scalar, None),
            TypeOf::Bytes { max } => l.c11_codec_optional(&SceType::Bytes, Some(max.max)),
            TypeOf::Text { max } | TypeOf::Regexp { max } => {
                l.c11_codec_optional(&SceType::String, Some(max.max))
            }
            other => unreachable!(
                "a seam's value that may be absent holds no `{other}` (forge::seam::admits)"
            ),
        }
    }

    /// The C type of a value of `ty`.
    pub fn value(&self, l: &LangCtx, ty: &ValueType) -> String {
        match ty {
            TypeOf::Scalar(scalar) => l.type_name(scalar).into_owned(),
            TypeOf::Bytes { max } => {
                let bound = ByteBound::of(max);
                if bound.limit.is_some() {
                    self.bytes(&bound)
                } else {
                    crate::forge::static_lowering::c_bytes_storage_type(bound.max)
                }
            }
            TypeOf::Text { max } | TypeOf::Regexp { max } => {
                let bound = ByteBound::of(max);
                if bound.limit.is_some() {
                    self.text(&bound)
                } else {
                    crate::forge::static_lowering::c_string_storage_type(bound.max)
                }
            }
            TypeOf::List { elem, max } if fixed(max) => self.array(elem, max.max),
            TypeOf::List { elem, max } => self.list(elem, max.max),
            TypeOf::Optional { elem } => self.optional(l, elem).type_name,
            TypeOf::Record { alias } => record_type(&self.records, alias, Language::C11),
            other => unreachable!(
                "a seam takes no `{other}`: its reader admits the bounded types alone \
                 (forge::seam::admits)"
            ),
        }
    }

    /// The type of a text whose bound the document names,
    /// `<seam>_string_<limit>_t`, as a byte string's is ([`Self::bytes`]); a
    /// bound written as a number is the buffer every unit shares,
    /// `sce_static_string_<N>_t`.
    pub fn text(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_string_{}_t", self.prefix, snake(limit))
    }

    /// The function that fills the type [`Self::text`] names from a text that
    /// fits it, `<seam>_string_<limit>_of`.
    pub fn text_of(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_string_{}_of", self.prefix, snake(limit))
    }

    /// The type of a byte string whose bound the document names,
    /// `<seam>_bytes_<limit>_t`: the buffer of the number the build resolved
    /// the limit to, named by the limit, so that code naming it compiles
    /// unchanged at every number a deployment gives the limit (docs/adr/0170,
    /// the amendment for the first seam written above another, item 4). A bound
    /// written as a number is the buffer every unit shares,
    /// `sce_static_bytes_<N>_t`.
    pub fn bytes(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_bytes_{}_t", self.prefix, snake(limit))
    }

    /// The function that fills the type [`Self::bytes`] names from the
    /// runtime's view of bytes, `<seam>_bytes_<limit>_of`.
    pub fn bytes_of(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_bytes_{}_of", self.prefix, snake(limit))
    }

    /// The type of the checked caller, `<seam>_caller_t`.
    pub fn caller_type(&self) -> String {
        format!("{}_caller_t", self.prefix)
    }

    /// The function that calls `operation` checked, `<seam>_call_<operation>`.
    pub fn call(&self, operation: &str) -> String {
        format!("{}_call_{}", self.prefix, snake(operation))
    }

    /// The tag of the struct the checked caller is, `<seam>_caller`.
    fn caller_tag(&self) -> String {
        format!("{}_caller", self.prefix)
    }

    /// The struct the checked caller is, `struct <seam>_caller`, which
    /// [`Self::caller_type`] is the `typedef` of.
    pub fn caller_struct(&self) -> String {
        format!("struct {}", self.caller_tag())
    }

    /// The entry of `operation`, `<seam>_enter_<operation>`.
    pub fn entry(&self, operation: &str) -> String {
        format!("{}_enter_{}", self.prefix, snake(operation))
    }

    /// The macro the one C source of a program that defines the entries
    /// defines before it includes the header, `<SEAM>_SEAM_ENTRIES`.
    pub fn entries_macro(&self) -> String {
        format!("{}_SEAM_ENTRIES", self.prefix.to_uppercase())
    }

    /// The type a handle named `handle` is held in: a pointer to the
    /// `struct` only the world completes, `NULL` where an optional handle is
    /// none.
    pub fn handle(&self, handle: &str) -> String {
        format!("{}_{}_t", self.prefix, snake(handle))
    }

    /// The C type of a slot of `ty`, a result or a field.
    pub fn slot(&self, l: &LangCtx, ty: &SeamType) -> String {
        match ty {
            SeamType::Value(value) => self.value(l, value),
            SeamType::Handle { handle } => self.handle(handle),
            SeamType::OptionalHandle { optional_handle } => self.handle(optional_handle),
        }
    }

    /// A parameter of `ty` named `ident`: a byte string, a text, a fixed
    /// array, a list of a count and a byte string or a text that may be absent
    /// by a pointer to the caller's ([`by_pointer`]), every other value as it
    /// is.
    fn param(&self, l: &LangCtx, ty: &SeamType, ident: &str) -> String {
        if by_pointer(ty) {
            format!("const {} *{ident}", self.slot(l, ty))
        } else {
            format!("{} {ident}", self.slot(l, ty))
        }
    }

    /// The statements that write `literal`, a value of `ty`, where `place`
    /// stands in a value whose bytes were zeroed first: a number, a `bool` and
    /// a variant assigned; each element of a list at its index, and the count
    /// of a list of a count after them; the value of one that may be absent and
    /// then its `present`. An absent value, an empty text and an empty byte
    /// string are the zeroed bytes as they stand. No initializer list is
    /// written, so a header that holds them reads alike in C11 and in C++17,
    /// which takes no designated initializer.
    pub fn initial_writes(
        &self,
        l: &LangCtx,
        place: &str,
        literal: &SeamLiteral,
        ty: &ValueType,
        writes: &mut Vec<String>,
    ) {
        match (literal, ty) {
            (SeamLiteral::Null | SeamLiteral::EmptyBytes | SeamLiteral::EmptyText, _) => {}
            (present, TypeOf::Optional { elem }) => {
                self.initial_writes(l, &format!("{place}.value"), present, elem, writes);
                writes.push(format!("{place}.present = true;"));
            }
            (SeamLiteral::Array(items), TypeOf::List { elem, max }) => {
                for (at, item) in items.iter().enumerate() {
                    self.initial_writes(l, &format!("{place}.items[{at}]"), item, elem, writes);
                }
                if !fixed(max) {
                    writes.push(format!("{place}.len = {};", items.len()));
                }
            }
            (literal, ty) => writes.push(format!("{place} = {};", self.literal(l, literal, ty))),
        }
    }

    /// A literal of `ty`, as an initializer writes it.
    pub fn literal(&self, l: &LangCtx, literal: &SeamLiteral, ty: &ValueType) -> String {
        match (literal, ty) {
            (SeamLiteral::Null, TypeOf::Optional { .. }) => "{ .present = false }".to_string(),
            (present, TypeOf::Optional { elem }) => format!(
                "{{ .present = true, .value = {} }}",
                self.literal(l, present, elem)
            ),
            // A list of a count is its elements and their count: the elements
            // it does not hold are zero, as every member an initializer leaves
            // out is.
            (SeamLiteral::Array(items), TypeOf::List { elem, max }) if !fixed(max) => {
                if items.is_empty() {
                    "{ .len = 0 }".to_string()
                } else {
                    format!(
                        "{{ .items = {{ {} }}, .len = {} }}",
                        items
                            .iter()
                            .map(|item| self.literal(l, item, elem))
                            .collect::<Vec<_>>()
                            .join(", "),
                        items.len()
                    )
                }
            }
            (SeamLiteral::Bool(value), _) => value.to_string(),
            (SeamLiteral::Int(value), TypeOf::Scalar(scalar)) => c_integer(*value, scalar),
            (SeamLiteral::Variant(name), TypeOf::Scalar(SceType::Enum(reference))) => {
                variant(l, &reference.alias, name)
            }
            (SeamLiteral::EmptyBytes, TypeOf::Bytes { .. }) => "{ { 0 }, 0 }".to_string(),
            (SeamLiteral::EmptyText, TypeOf::Text { .. } | TypeOf::Regexp { .. }) => {
                "{ { 0 } }".to_string()
            }
            (SeamLiteral::Array(items), TypeOf::List { elem, .. }) => format!(
                "{{ {{ {} }} }}",
                items
                    .iter()
                    .map(|item| self.literal(l, item, elem))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            (literal, ty) => unreachable!(
                "`{}` is no literal of `{ty}`: the reader holds each initial value to its \
                 field's type",
                written(literal)
            ),
        }
    }

    /// The parameters of a function after its receiver and its world, each
    /// taken in `scope`.
    pub fn params(
        &self,
        l: &LangCtx,
        params: &[SeamParam],
        scope: &mut Scope<'_>,
        of: &str,
    ) -> Result<String, ForgeError> {
        let mut spelled = String::new();
        for p in params {
            let ident = snake(&p.name);
            scope.take(&ident, format!("the parameter `{}` of {of}", p.name))?;
            spelled.push_str(&format!(", {}", self.param(l, &p.sce_type, &ident)));
        }
        Ok(spelled)
    }
}

/// An integer of `scalar` as a C constant of that type's width: a 32-bit or
/// 64-bit value through the `<stdint.h>` macro of its type, and the least
/// value of a signed type by its limit, which no decimal constant negated
/// writes.
fn c_integer(value: i128, scalar: &SceType) -> String {
    match scalar {
        SceType::Uint32 => format!("UINT32_C({value})"),
        SceType::Uint64 => format!("UINT64_C({value})"),
        SceType::Int32 if value == i128::from(i32::MIN) => "INT32_MIN".to_string(),
        SceType::Int64 if value == i128::from(i64::MIN) => "INT64_MIN".to_string(),
        SceType::Int64 => format!("INT64_C({value})"),
        _ => value.to_string(),
    }
}

/// The value the function of an entry, and the site of a C11 machine that
/// calls a seam, start the fault of a call at (`sce/seam_call.h`): no breach,
/// every member spelled.
pub const SEAM_C_NO_FAULT: &str = "{ SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u }";

/// The most bytes of the data a breach of the contract of the seam `m` is
/// delivered with, the JSON a machine's `error.seam.contract` and
/// `error.seam.timeout` carry (`{"seam":..,"operation":..,"clause":..}` and
/// `{"seam":..,"operation":..,"within_us":..,"took_us":..}`): over every
/// clause the document writes of an operation, whichever of them a call
/// checks (`forge::generator::seam_interface::checked_calls`), and every operation that returns within a
/// time, the time a call took counted at the longest a 64-bit count is
/// written. What a machine with no heap sizes the place it writes a breach
/// into by (docs/adr/0086, section 8.6 (c)). A name or a clause holds no
/// control character XML does not carry, so each is counted as the wire
/// writer of the C11 runtime writes it.
pub(crate) fn seam_breach_max_len(m: &SeamModel) -> u64 {
    use crate::forge::value_type::json_escaped_len;
    // The digits of the largest 64-bit count.
    const COUNT: u64 = 20;
    let quoted = |text: &str| 2 + json_escaped_len(text);
    let head = "{\"seam\":".len() as u64 + quoted(&m.name) + ",\"operation\":".len() as u64;
    m.operations
        .iter()
        .flat_map(|operation| {
            let named = head + quoted(&operation.name);
            let clauses = [
                (REQUIRES, &operation.requires),
                (ENSURES, &operation.ensures),
            ]
            .into_iter()
            .flat_map(|(word, clauses)| clauses.iter().map(move |clause| (word, clause)))
            .map(move |(word, clause)| {
                named + ",\"clause\":".len() as u64 + quoted(&breach_clause(word, clause)) + 1
            });
            let late = operation.returns_within_us.map(|within_us| {
                named
                    + ",\"within_us\":".len() as u64
                    + within_us.to_string().len() as u64
                    + ",\"took_us\":".len() as u64
                    + COUNT
                    + 1
            });
            clauses.chain(late)
        })
        .max()
        .unwrap_or(0)
}

/// The word a breach names a precondition by, before its condition.
pub const REQUIRES: &str = "requires";

/// The word a breach names a postcondition by, before its condition.
pub const ENSURES: &str = "ensures";

/// A clause as a breach of it names it, the `clause` of `error.seam.contract`
/// on every lane: `word`, [`REQUIRES`] or [`ENSURES`], then the condition on
/// one line, as the document writes it.
pub fn breach_clause(word: &str, clause: &ContractClause) -> String {
    format!("{word} {}", quoted(clause))
}

/// A contract's condition on one line, as a message quotes it.
pub fn quoted(clause: &ContractClause) -> String {
    clause.cond.split_whitespace().collect::<Vec<_>>().join(" ")
}
