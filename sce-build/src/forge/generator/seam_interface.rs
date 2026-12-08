// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The interface of a seam (docs/adr/0170, D2), generated for the lanes of
//! [`crate::forge::codegen_matrix::SEAM_BACKENDS`], Rust and C11, the
//! languages of the checkers that prove a body against its contract (Kani,
//! CBMC; the amendment of order step 2, item 9).
//!
//! What a body may use below the seam is the world, which a deployment gives
//! by an adapter to its stack; what it promises above the seam is its
//! operations; what a proof reads of it is its abstraction (D3). Each is one
//! item of the interface:
//!
//! | | Rust (`forge/rust/seam.rs.jinja2`) | C11 (`forge/c/seam.h.jinja2`) |
//! |---|---|---|
//! | the world | the trait `<Seam>World` | `<seam>_world_t` and `<seam>_world_<call>` |
//! | a handle | an associated type of `<Seam>World` | a pointer to an incomplete `struct` |
//! | the operations | the trait `<Seam><W>`, `init` among them | `<seam>_init` and `<seam>_<operation>` |
//! | the abstract state | the struct `<Seam>State` | `<seam>_state_t` |
//! | the abstraction | the trait `<Seam>Abstraction` | `<seam>_abstract` and `<seam>_invariant` |
//! | the checked call | `<Seam>Calls`, `<Seam>Caller` and `<Seam>Fault` | `<seam>_caller_t` and `<seam>_call_<operation>`, a breach as `sce_seam_fault_t` (`sce/seam_call.h`) |
//!
//! The clauses a call checks are decided once, for both lanes
//! ([`checked_calls`]), and each lane's caller is those clauses lowered into
//! its language by the one translation of a contract
//! ([`super::seam_contract::Translator`]).
//!
//! A handle is an abstract type (Mitchell and Plotkin, "Abstract types have
//! existential type", 1988): the world chooses its representation, and a body,
//! generic over its world, knows of it nothing but its name, so it can neither
//! copy one, nor make one, nor compute with one (Reynolds, "Types, abstraction
//! and parametric polymorphism", 1983). In Rust that is an associated type of
//! the world's trait with no bound; in C, a pointer to a `struct` only the
//! world completes, which a body can neither read through nor count with (the
//! amendment of order step 2, item 11).
//!
//! A contract is carried as the documentation of the item it binds: the
//! generated code does not execute it (docs/adr/0115, D10); the checks that
//! read contracts judge it.
//!
//! Every name is the document's, spelled as the language spells it; a name
//! the language reserves, and two names one scope would hold under one
//! spelling, are refused by name (`generate/unsupported-feature`), never left
//! to the compiler.

use std::collections::BTreeMap;

use super::*;
use crate::forge::seam::ResultRecord;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// The refusal of a seam whose interface cannot be written in a language:
/// `generate/unsupported-feature`, at the document's root.
pub(super) fn refused(m: &SeamModel, why: String) -> ForgeError {
    GenerateError::unsupported_at(
        format!("seam '{}': {why}", m.name),
        m.source_location.clone(),
    )
    .into()
}

/// The name a refusal calls a lane by.
fn language_name(language: Language) -> &'static str {
    match language {
        Language::Rust => "Rust",
        Language::C11 => "C11",
        Language::Cpp => "C++",
        Language::Kotlin => "Kotlin",
        Language::Go => "Go",
        Language::Python => "Python",
        Language::Swift => "Swift",
    }
}

/// The names one scope of the generated interface holds, each with what took
/// it, so that a second taker, or a word the language reserves, is refused by
/// name.
pub(super) struct Scope<'m> {
    seam: &'m SeamModel,
    language: Language,
    taken: BTreeMap<String, String>,
}

impl<'m> Scope<'m> {
    pub(super) fn new(seam: &'m SeamModel, language: Language) -> Self {
        Self {
            seam,
            language,
            taken: BTreeMap::new(),
        }
    }

    /// Take `name` for `what`.
    pub(super) fn take(&mut self, name: &str, what: String) -> Result<(), ForgeError> {
        let language = language_name(self.language);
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
    pub(super) fn hold(&mut self, name: &str, what: String) {
        self.taken.insert(name.to_string(), what);
    }
}

/// A name of the document as a function, a parameter or a field is spelled
/// in both lanes.
pub(super) fn snake(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// A text as a C string literal: printable ASCII as it is, but the quote, the
/// backslash and the question mark, which a trigraph begins, escaped, and
/// every other byte by its octal escape.
pub(super) fn c_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' | b'?' => {
                out.push('\\');
                out.push(char::from(byte));
            }
            b' '..=b'~' => out.push(char::from(byte)),
            other => out.push_str(&format!("\\{other:03o}")),
        }
    }
    out.push('"');
    out
}

/// Whether a value of `ty` is passed to a function of a seam's C11 header by
/// a pointer to the caller's: a byte string, a text and a fixed array, each a
/// `struct` of its buffer; every other value is passed as it is.
pub(super) fn by_pointer(ty: &SeamType) -> bool {
    matches!(
        ty.value(),
        Some(TypeOf::Bytes { .. } | TypeOf::Text { .. } | TypeOf::List { .. })
    )
}

/// A contract's condition on one line, as the documentation of its item
/// carries it.
fn condition(clause: &ContractClause) -> String {
    clause.cond.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The paragraphs of the documentation of a call, the init or an operation:
/// what it is, then its contract, its declared failures and its eventual
/// return (docs/adr/0170, D1).
fn contract_paragraphs(
    what: String,
    requires: &[ContractClause],
    ensures: &[ContractClause],
    fails: &[SeamFailure],
    within_us: Option<u64>,
) -> Vec<Vec<String>> {
    let mut paragraphs = vec![vec![what]];
    let clauses = |word: &str, clauses: &[ContractClause]| -> Vec<String> {
        clauses
            .iter()
            .map(|clause| format!("{word} `{}`.", condition(clause)))
            .collect()
    };
    for paragraph in [clauses("Requires", requires), clauses("Ensures", ensures)] {
        if !paragraph.is_empty() {
            paragraphs.push(paragraph);
        }
    }
    if !fails.is_empty() {
        paragraphs.push(
            fails
                .iter()
                .map(|failure| {
                    format!(
                        "Fails with `{}`, a declared failure the caller handles.",
                        failure.outcome
                    )
                })
                .collect(),
        );
    }
    if let Some(us) = within_us {
        paragraphs.push(vec![format!("Returns within {us} us.")]);
    }
    paragraphs
}

/// The paragraphs as Rust documentation lines.
fn rust_doc(paragraphs: &[Vec<String>]) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, paragraph) in paragraphs.iter().enumerate() {
        if i > 0 {
            lines.push("///".to_string());
        }
        lines.extend(paragraph.iter().map(|line| format!("/// {line}")));
    }
    lines
}

/// The paragraphs as one C comment, a closing `*/` in a condition broken so
/// it closes nothing.
fn c_doc(paragraphs: &[Vec<String>]) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, paragraph) in paragraphs.iter().enumerate() {
        if i > 0 {
            lines.push(" *".to_string());
        }
        for line in paragraph {
            let line = line.replace("*/", "* /");
            lines.push(if lines.is_empty() {
                format!("/* {line}")
            } else {
                format!(" * {line}")
            });
        }
    }
    lines.push(" */".to_string());
    lines
}

/// A field of the world state or of the abstract state as the documentation
/// of the world and of the state lists it: its name, its type and its value
/// before the first operation.
fn field_line(field: &SeamField) -> String {
    let initially = match &field.initial {
        SeamLiteral::EmptyBytes | SeamLiteral::EmptyText => "initially empty".to_string(),
        literal => format!("initially `{}`", written(literal)),
    };
    format!("`{}`, `{}`, {initially}.", field.name, field.sce_type)
}

/// A literal as the document writes it.
fn written(literal: &SeamLiteral) -> String {
    match literal {
        SeamLiteral::Bool(value) => value.to_string(),
        SeamLiteral::Int(value) => value.to_string(),
        SeamLiteral::Variant(variant) => variant.clone(),
        SeamLiteral::EmptyBytes | SeamLiteral::EmptyText => String::new(),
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

/// The lines that bring in the units of the enumerations the seam's types
/// name, then of the records its operations answer (the amendment in order
/// step 5), each once, in the order the document first names it: an import no
/// type names is brought in by no line, so none is left unread.
fn type_lines(m: &SeamModel, imports: &[ImportContext]) -> Vec<String> {
    let enumerations = m.enum_aliases().into_iter().map(|alias| ("enum", alias));
    let mut records: Vec<&str> = Vec::new();
    for alias in m
        .value_types()
        .into_iter()
        .flat_map(ValueType::record_aliases)
    {
        if !records.contains(&alias) {
            records.push(alias);
        }
    }
    enumerations
        .chain(records.into_iter().map(|alias| ("event-schema", alias)))
        .filter_map(|(kind, alias)| {
            imports
                .iter()
                .find(|import| import.kind == kind && import.alias == alias)
                .map(|import| import.include_stmt.trim().to_string())
        })
        .collect()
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
                ResultRecord {
                    document: record.name.clone(),
                    fields: record.fields.clone(),
                },
            ))
        })
        .collect()
}

/// The type of the record `alias` names among `records`, as `language` names
/// the payload of the event schema that declares it from a unit beside it.
fn record_type(
    records: &BTreeMap<String, ResultRecord>,
    alias: &str,
    language: Language,
) -> String {
    match records.get(alias) {
        // A Rust payload that holds a byte string or a text is generic over
        // the storage it holds them in (docs/adr/0086, section 16.3); a seam
        // holds its values inline, as its own byte strings are (the amendment
        // of 2026-12-07).
        Some(record)
            if matches!(language, Language::Rust)
                && record
                    .fields
                    .iter()
                    .any(|(_, ty)| matches!(ty, TypeOf::Bytes { .. } | TypeOf::Text { .. })) =>
        {
            format!(
                "{}<::sce_forge_runtime::portable::Inline>",
                event_schema_payload_type(&record.document, language)
            )
        }
        Some(record) => event_schema_payload_type(&record.document, language),
        None => unreachable!(
            "the record `{alias}` an operation answers is imported, as forge::seam::check holds \
             it, and these names are made with the seam's imports (with_records)"
        ),
    }
}

/// The first line of the documentation of the world call `call`: a function
/// of the world (docs/adr/0170, the amendment of 2026-12-07) says what an
/// implementation of the world owes it, the same answer for the same
/// arguments, since it states no contract.
fn world_call_head(call: &SeamCall) -> String {
    if call.function {
        format!(
            "The function `{}` of the world: it answers the same for the same arguments \
             and changes nothing.",
            call.name
        )
    } else {
        format!("The world call `{}`.", call.name)
    }
}

/// The bound of a byte string or a text as a seam's units name its type
/// (docs/adr/0170, the amendment for the first seam written above another,
/// item 4): the number of bytes the build holds it at, and the limit that
/// moves it, where the document names one (`bytes[frame_max=64]`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ByteBound {
    pub(super) max: u32,
    pub(super) limit: Option<String>,
}

impl ByteBound {
    /// The bound of a byte string a type writes.
    pub(super) fn of(bound: &crate::forge::value_type::Bound) -> Self {
        Self {
            max: bound.max,
            limit: bound.limit.clone(),
        }
    }

    /// The bound as the document writes it in the bracket: `64`, or
    /// `frame_max=64` at the number the build resolved the limit to.
    pub(super) fn written(&self) -> String {
        match &self.limit {
            Some(limit) => format!("{limit}={}", self.max),
            None => self.max.to_string(),
        }
    }
}

/// The bound of every byte string the seam's types write, each once, in
/// ascending order of its number.
pub(super) fn byte_bounds(m: &SeamModel) -> Vec<ByteBound> {
    bounds_of(m, |ty| match ty {
        TypeOf::Bytes { max } => Some(max),
        _ => None,
    })
}

/// The bound of every text the seam's types write, each once, in ascending
/// order of its number (the amendment for a call that carries a byte string
/// and a text).
pub(super) fn text_bounds(m: &SeamModel) -> Vec<ByteBound> {
    bounds_of(m, |ty| match ty {
        TypeOf::Text { max } => Some(max),
        _ => None,
    })
}

/// The bound `pick` reads of each type the seam writes, each once, in
/// ascending order of its number.
fn bounds_of(
    m: &SeamModel,
    pick: impl Fn(&ValueType) -> Option<&crate::forge::value_type::Bound>,
) -> Vec<ByteBound> {
    let mut bounds: Vec<ByteBound> = m
        .types()
        .iter()
        .filter_map(|ty| ty.value().and_then(&pick).map(ByteBound::of))
        .collect();
    bounds.sort_unstable();
    bounds.dedup();
    bounds
}

/// A variant of an imported enumeration, as `l`'s language names it.
pub(super) fn variant(l: &LangCtx, alias: &str, variant: &str) -> String {
    let imported = l.enum_import(alias);
    crate::forge::enum_naming::variant_ref(
        l.language(),
        &imported.qualified,
        &imported.source_name,
        variant,
    )
}

// ── Rust ───────────────────────────────────────────────────────

/// The Rust names of the interface of the seam `m`.
pub(super) struct RustNames {
    /// The document's name in Pascal case, the stem of every type.
    pub(super) pascal: String,
    /// The unit the names are read through from outside it, `<unit>::`;
    /// empty inside the unit.
    unit: String,
    /// The records the seam's operations may answer, by alias; empty until
    /// [`Self::with_records`] reads them.
    records: BTreeMap<String, ResultRecord>,
}

impl RustNames {
    pub(super) fn of(m: &SeamModel) -> Self {
        Self::named(&m.name)
    }

    /// The names of the interface of the seam whose document is named `name`.
    pub(super) fn named(name: &str) -> Self {
        Self {
            pascal: filters::to_pascal_case(name.to_string()),
            unit: String::new(),
            records: BTreeMap::new(),
        }
    }

    /// These names, each record an operation answers named as the unit of its
    /// event schema, beside the seam's, names it (the amendment in order step
    /// 5): read through the `use` line of its import, in the seam's unit.
    pub(super) fn with_records(self, imports: &[ImportContext]) -> Self {
        Self {
            records: result_records(imports),
            ..self
        }
    }

    /// The records the seam's operations may answer, by alias.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn records(&self) -> &BTreeMap<String, ResultRecord> {
        &self.records
    }

    /// The names of the interface of the seam `m`, read from outside its
    /// unit, `unit`: a type of it as `unit::<Type>`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn in_unit(m: &SeamModel, unit: &str) -> Self {
        Self {
            unit: format!("{unit}::"),
            ..Self::of(m)
        }
    }

    /// `name`, an item of the unit, as it is read where these names are.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn qualified(&self, name: &str) -> String {
        format!("{}{name}", self.unit)
    }

    /// The trait of the world's calls, `<Seam>World`.
    pub(super) fn world_trait(&self) -> String {
        format!("{}World", self.pascal)
    }

    /// The trait of the operations, `<Seam>`.
    pub(super) fn operations_trait(&self) -> String {
        self.pascal.clone()
    }

    /// The abstract state's struct, `<Seam>State`.
    pub(super) fn state_type(&self) -> String {
        format!("{}State", self.pascal)
    }

    /// The trait of the abstraction, `<Seam>Abstraction`.
    pub(super) fn abstraction_trait(&self) -> String {
        format!("{}Abstraction", self.pascal)
    }

    /// The breach of a call, `<Seam>Fault` (docs/adr/0170, the amendment of
    /// order step 6, item 7).
    pub(super) fn fault_type(&self) -> String {
        format!("{}Fault", self.pascal)
    }

    /// The trait of the checked calls, `<Seam>Calls`.
    pub(super) fn calls_trait(&self) -> String {
        format!("{}Calls", self.pascal)
    }

    /// The checked caller, `<Seam>Caller`.
    pub(super) fn caller_type(&self) -> String {
        format!("{}Caller", self.pascal)
    }

    /// The associated type of the world's trait a handle named `handle` is.
    pub(super) fn handle(&self, handle: &str) -> String {
        filters::to_pascal_case(handle.to_string())
    }

    /// The alias of a byte string of `bound`, held in place: `<Seam>Bytes<N>`
    /// for a bound the document writes as a number, and `<Seam>Bytes<Limit>`
    /// for one it names, `bytes[frame_max=64]` as `<Seam>BytesFrameMax`, so
    /// that code naming the type compiles unchanged at every number a
    /// deployment gives the limit (docs/adr/0170, the amendment for the first
    /// seam written above another, item 4).
    pub(super) fn bytes(&self, bound: &ByteBound) -> String {
        self.held_in_place("Bytes", bound)
    }

    /// The alias of a text of `bound`, held in place, named as a byte string's
    /// is ([`Self::bytes`]): `<Seam>Text<N>`, or `<Seam>Text<Limit>` for a
    /// bound the document names (the amendment for a call that carries a byte
    /// string and a text).
    pub(super) fn text(&self, bound: &ByteBound) -> String {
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
                filters::to_pascal_case(limit.clone())
            ),
            None => format!("{}{}{stem}{}", self.unit, self.pascal, bound.max),
        }
    }

    /// The Rust type of a value of `ty`.
    pub(super) fn value(&self, l: &LangCtx, ty: &ValueType) -> String {
        match ty {
            TypeOf::Scalar(scalar) => l.type_name(scalar).into_owned(),
            TypeOf::Bytes { max } => self.bytes(&ByteBound::of(max)),
            TypeOf::Text { max } => self.text(&ByteBound::of(max)),
            TypeOf::List { elem, max } => format!("[{}; {}]", self.value(l, elem), max.max),
            TypeOf::Record { alias } => record_type(&self.records, alias, Language::Rust),
            other => unreachable!(
                "a seam takes no `{other}`: its reader admits the bounded types alone \
                 (forge::seam::admits)"
            ),
        }
    }

    /// The Rust type of a slot of `ty` in the world's trait, a handle as the
    /// trait's associated type.
    pub(super) fn slot(&self, l: &LangCtx, ty: &SeamType) -> String {
        match ty {
            SeamType::Value(value) => self.value(l, value),
            SeamType::Handle { handle } => format!("Self::{}", self.handle(handle)),
            SeamType::OptionalHandle { optional_handle } => {
                format!("Option<Self::{}>", self.handle(optional_handle))
            }
        }
    }

    /// A parameter of `ty`: a byte string and a text by reference, every
    /// other value as it is.
    pub(super) fn param(&self, l: &LangCtx, ty: &SeamType) -> String {
        match ty.value() {
            Some(TypeOf::Bytes { .. } | TypeOf::Text { .. }) => format!("&{}", self.slot(l, ty)),
            _ => self.slot(l, ty),
        }
    }

    /// A literal of `ty`, as a field's `initial` writes it.
    pub(super) fn literal(&self, l: &LangCtx, literal: &SeamLiteral, ty: &ValueType) -> String {
        match (literal, ty) {
            (SeamLiteral::Bool(value), _) => value.to_string(),
            (SeamLiteral::Int(value), _) => value.to_string(),
            (SeamLiteral::Variant(name), TypeOf::Scalar(SceType::Enum(reference))) => {
                variant(l, &reference.alias, name)
            }
            (SeamLiteral::EmptyBytes, TypeOf::Bytes { max }) => {
                format!("{}::new()", self.bytes(&ByteBound::of(max)))
            }
            (SeamLiteral::EmptyText, TypeOf::Text { max }) => {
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
    pub(super) fn params(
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
pub(crate) fn seam_caller_names(name: &str) -> (String, String) {
    let names = RustNames::named(name);
    (names.calls_trait(), names.fault_type())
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
        TypeOf::Text { max } => Some(names.text(&ByteBound::of(max))),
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
pub(crate) fn seam_c_sequence(m: &SeamModel, ty: &ValueType) -> Option<(String, String)> {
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
        TypeOf::Text { max } => {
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

/// The most bytes of the data a breach of the contract of the seam `m` is
/// delivered with, the JSON a machine's `error.seam.contract` and
/// `error.seam.timeout` carry (`{"seam":..,"operation":..,"clause":..}` and
/// `{"seam":..,"operation":..,"within_us":..,"took_us":..}`): over every
/// clause the document writes of an operation, whichever of them a call
/// checks ([`checked_calls`]), and every operation that returns within a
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

/// The names of the Rust unit of a seam that a reader of a body of it reads
/// the body by (docs/adr/0170, the amendment of order step 3, item 8): each
/// spelled here as the unit spells it, so the unit and its reader spell it once.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamRustNames {
    /// `<Seam>`, the trait whose impl holds the operations.
    pub operations_trait: String,
    /// `<Seam>World`.
    pub world_trait: String,
    /// `<Seam>Abstraction`.
    pub abstraction_trait: String,
    /// The methods of the operations' trait: `init` where the seam has one,
    /// then each operation.
    pub operations: Vec<String>,
    /// The methods of the world's trait, one per call.
    pub world_calls: Vec<String>,
    /// The associated types of the world's trait, one per handle.
    pub handles: Vec<String>,
    /// The aliases of the seam's byte strings, `<Seam>Bytes<N>`.
    pub byte_strings: Vec<String>,
    /// The aliases of the seam's texts, `<Seam>Text<N>`.
    pub texts: Vec<String>,
    /// The types of the seam's enumerations, each by its last segment.
    pub enumerations: Vec<String>,
    /// The seams below the seam, each by the accessor of its checked caller
    /// (docs/adr/0170, the amendment for the first seam written above
    /// another, item 2).
    pub below: Vec<SeamBelowNames>,
}

/// A seam below a seam as a body calls it: the accessor of the world that
/// answers its checked caller, and the methods of that caller, each an
/// operation of the seam below and a world call of the seam above.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamBelowNames {
    /// `<alias>`, the accessor of `<Seam>World`.
    pub accessor: String,
    /// The methods of `<Below>Calls`, one per operation.
    pub operations: Vec<String>,
}

/// The names of the Rust unit of `m` a reader of a body reads it by, and of
/// each seam `below` it.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn seam_rust_names(
    m: &SeamModel,
    imports: &[ImportContext],
    below: &[crate::forge::seam::Below],
) -> SeamRustNames {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m);
    SeamRustNames {
        operations_trait: names.operations_trait(),
        world_trait: names.world_trait(),
        abstraction_trait: names.abstraction_trait(),
        operations: m
            .init
            .iter()
            .map(|_| "init".to_string())
            .chain(m.operations.iter().map(|op| snake(&op.name)))
            .collect(),
        world_calls: m.world.calls.iter().map(|call| snake(&call.name)).collect(),
        handles: m
            .world
            .handles
            .iter()
            .map(|h| names.handle(&h.name))
            .collect(),
        byte_strings: byte_bounds(m).iter().map(|b| names.bytes(b)).collect(),
        texts: text_bounds(m).iter().map(|b| names.text(b)).collect(),
        enumerations: m
            .enum_aliases()
            .into_iter()
            .map(|alias| {
                let qualified = l.enum_type(alias);
                qualified
                    .rsplit("::")
                    .next()
                    .unwrap_or(qualified)
                    .to_string()
            })
            .collect(),
        below: below
            .iter()
            .map(|one| SeamBelowNames {
                accessor: snake(&one.alias),
                operations: one
                    .model()
                    .operations
                    .iter()
                    .map(|op| snake(&op.name))
                    .collect(),
            })
            .collect(),
    }
}

/// The names of the C11 header of a seam that the rule reads a C11 body by
/// (docs/adr/0170, the amendment of order step 4): each spelled here as the
/// header spells it, so the header and its reader spell it once.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamCNames {
    /// `<seam>`, the start of every name of the header.
    pub prefix: String,
    /// `<seam>_world_<call>`, one per call: the functions of the world a body
    /// calls and never defines.
    pub world_calls: Vec<String>,
    /// The functions a body defines: `<seam>_init` where the seam has an init,
    /// each `<seam>_<operation>`, `<seam>_abstract` where it has an abstract
    /// state, and `<seam>_invariant`.
    pub defined: Vec<String>,
    /// The functions the header defines itself: `<seam>_initial_state` where
    /// the seam has an abstract state, and the function that fills each byte
    /// string the seam holds from the runtime's view of bytes, its buffer's
    /// and, where the document names its bound by a limit, its own.
    pub header: Vec<String>,
}

/// The names of the C11 header of `m` a reader of a body reads it by.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn seam_c_names(m: &SeamModel) -> SeamCNames {
    let names = CNames::of(m);
    let p = names.prefix();
    let mut defined: Vec<String> = m.init.iter().map(|_| format!("{p}_init")).collect();
    defined.extend(
        m.operations
            .iter()
            .map(|op| format!("{p}_{}", snake(&op.name))),
    );
    let mut header = Vec::new();
    if !m.state.is_empty() {
        defined.push(format!("{p}_abstract"));
        header.push(format!("{p}_initial_state"));
    }
    for bound in byte_bounds(m) {
        header.push(crate::forge::static_lowering::c_bytes_storage_of(bound.max));
        if bound.limit.is_some() {
            header.push(names.bytes_of(&bound));
        }
    }
    header.sort();
    header.dedup();
    defined.push(format!("{p}_invariant"));
    SeamCNames {
        prefix: p.to_string(),
        world_calls: m
            .world
            .calls
            .iter()
            .map(|call| format!("{p}_world_{}", snake(&call.name)))
            .collect(),
        defined,
        header,
    }
}

/// The module that seals `<Seam>Calls`, so that the checked caller is its one
/// implementation (docs/adr/0170, the amendment of order step 6, item 7).
const SEALED_MODULE: &str = "sce_sealed";

/// The word a breach names a precondition by, before its condition.
const REQUIRES: &str = "requires";

/// The word a breach names a postcondition by, before its condition.
const ENSURES: &str = "ensures";

/// What a call of one operation is held to where a machine makes it
/// (docs/adr/0170, the amendment of order step 6, item 5), in no language: the
/// preconditions checked before the body runs and the postconditions checked
/// after it, each a clause of the document that reads only the operation's
/// parameters, its result and the seam's enumerations, in the order the
/// document writes them; and the time the operation returns within. Every
/// lane's checked caller lowers these clauses into its own language
/// ([`super::seam_contract::Translator`]), so no lane decides for itself which
/// clause a call checks.
pub(super) struct CheckedCall<'m> {
    /// The operation called.
    pub(super) operation: &'m SeamOperation,
    /// The preconditions checked before the body runs.
    pub(super) requires: Vec<&'m ContractClause>,
    /// The postconditions checked after it returned in time.
    pub(super) ensures: Vec<&'m ContractClause>,
}

impl CheckedCall<'_> {
    /// The microseconds the operation's `<sce:returns within>` allows a call,
    /// measured by the deployment's clock; `None` for an operation that
    /// declares none.
    pub(super) fn within_us(&self) -> Option<u64> {
        self.operation.returns_within_us
    }
}

/// A clause as a breach of it names it, the `clause` of `error.seam.contract`
/// on every lane: `word`, [`REQUIRES`] or [`ENSURES`], then the condition on
/// one line, as the document writes it.
pub(super) fn breach_clause(word: &str, clause: &ContractClause) -> String {
    format!("{word} {}", super::seam_contract::quoted(clause))
}

/// The operations of `m` as a machine calls them (the amendment of order
/// step 6, item 7), each with the clauses its call checks. Every operation is
/// one: its parameters and its result are values, since a handle stands only
/// in a world call (the amendment of order step 2, item 2), and the parser
/// refuses one anywhere else. A clause that reads the abstract state or the
/// world, after the call or inside `old`, or applies a function of the world,
/// is the body's proof's (D4), and no call checks it: `translator`, of any
/// language, answers which a clause is.
pub(super) fn checked_calls<'m>(
    m: &'m SeamModel,
    translator: &super::seam_contract::Translator<'_>,
) -> Result<Vec<CheckedCall<'m>>, ForgeError> {
    let state_names: std::collections::BTreeSet<&str> =
        m.state.iter().map(|f| f.name.as_str()).collect();
    let at_the_call = |clauses: &'m [ContractClause], params: &[SeamParam]| {
        let mut checked = Vec::new();
        for clause in clauses {
            if !translator.reads_a_field(clause, &state_names, params)? {
                checked.push(clause);
            }
        }
        Ok::<_, ForgeError>(checked)
    };
    m.operations
        .iter()
        .map(|operation| {
            Ok(CheckedCall {
                operation,
                requires: at_the_call(&operation.requires, &operation.params)?,
                ensures: at_the_call(&operation.ensures, &operation.params)?,
            })
        })
        .collect()
}

/// The checked calls of `m` ([`checked_calls`]) as the Rust checked caller
/// writes each: its parameters, its result, the clauses checked before and
/// after the body runs, each in Rust, and the time it returns within.
fn caller_items(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    use super::seam_contract::{param_shapes, Reading, Shape, Translator};
    let enum_aliases: std::collections::BTreeSet<String> =
        m.enum_aliases().into_iter().map(str::to_string).collect();
    let translator = Translator::new(m, l, &enum_aliases);
    let no_fields = BTreeMap::new();
    let mut items = Vec::new();
    for call in checked_calls(m, &translator)? {
        let op = call.operation;
        let what = format!("the operation `{}`", op.name);
        let mut scope = Scope::new(m, Language::Rust);
        for (local, role) in [
            ("self", "the caller"),
            (crate::forge::contract::RESULT, "the call's result"),
            ("sce_started", "the time the call began"),
            ("sce_took", "the time the call took"),
        ] {
            scope.hold(local, role.to_string());
        }
        let shapes = param_shapes(&op.params, &mut scope, &what)?;
        let spelled = names.params(l, &op.params, &mut Scope::new(m, Language::Rust), &what)?;
        let lowered = |clauses: &[&ContractClause], word: &str, result: Option<Shape>| {
            let reading = Reading::at_the_call(shapes.clone(), result, &no_fields);
            clauses
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "rust": translator.condition(clause, &reading)?,
                        "clause": format!("{:?}", breach_clause(word, clause)),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()
        };
        let requires = lowered(&call.requires, REQUIRES, None)?;
        let ensures = lowered(
            &call.ensures,
            ENSURES,
            op.result
                .as_ref()
                .map(|ty| Shape::of_result(ty, &names.records, Language::Rust)),
        )?;
        items.push(serde_json::json!({
            "doc": rust_doc(&[vec![format!(
                "The operation `{}`, checked at the call: a breach of a clause that \
                 reads only its parameters and its result{} is a [`{}`].",
                op.name,
                if call.within_us().is_some() {
                    ", or a return later than it is due,"
                } else {
                    ""
                },
                names.fault_type()
            )]]),
            "ident": snake(&op.name),
            "operation": format!("{:?}", op.name),
            "params": spelled,
            "arguments": op
                .params
                .iter()
                .map(|p| format!(", {}", snake(&p.name)))
                .collect::<String>(),
            "has_result": op.result.is_some(),
            "returns": op
                .result
                .as_ref()
                .map_or_else(|| "()".to_string(), |ty| names.slot(l, ty)),
            "requires": requires,
            "ensures": ensures,
            "within_us": call.within_us(),
        }));
    }
    Ok(items)
}

/// An item of a trait: its documentation lines and its declaration.
fn item(doc: Vec<String>, decl: String) -> serde_json::Value {
    serde_json::json!({ "doc": doc, "decl": decl })
}

/// The Rust unit of a seam document (docs/adr/0170, D2, the Rust row): the
/// trait `<Seam>World` of the world's calls, a handle its associated type;
/// the trait `<Seam><W: <Seam>World>` of the operations, `init` among them
/// as `fn init(world: &mut W, ..) -> Result<Self, <Outcome>>`; the abstract
/// state's struct `<Seam>State` and its `initial()`; and the trait
/// `<Seam>Abstraction` of `abs` and `inv` (D3). A byte string is a
/// `<Seam>Bytes<N>`, the portable bounded bytes held in place, a text a
/// `<Seam>Text<N>`, the portable bounded text held in place, and a fixed
/// array `[T; N]`; an enumeration is its unit's type, through the
/// `use super::<snake>;` line of its import.
pub(super) fn render_seam_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m).with_records(imports);
    let world_trait = names.world_trait();
    let operations_trait = names.operations_trait();
    let state_type = names.state_type();
    let abstraction_trait = names.abstraction_trait();
    let bounds = byte_bounds(m);

    let mut module = Scope::new(m, Language::Rust);
    module.take(&operations_trait, "the trait of the operations".to_string())?;
    module.take(&world_trait, "the trait of the world".to_string())?;
    module.take(&state_type, "the abstract state's type".to_string())?;
    module.take(
        &abstraction_trait,
        "the trait of the abstraction".to_string(),
    )?;
    let fault_type = names.fault_type();
    let calls_trait = names.calls_trait();
    let caller_type = names.caller_type();
    module.take(&fault_type, "the breach of a call".to_string())?;
    module.take(&calls_trait, "the trait of the checked calls".to_string())?;
    module.take(&caller_type, "the checked caller".to_string())?;
    module.take(
        SEALED_MODULE,
        "the module that seals the checked calls".to_string(),
    )?;
    let mut byte_strings = Vec::with_capacity(bounds.len());
    for bound in &bounds {
        let ident = names.bytes(bound);
        let written = bound.written();
        module.take(&ident, format!("the type of a `bytes[{written}]`"))?;
        byte_strings.push(serde_json::json!({
            "ident": ident,
            "bound": bound.max,
            "written": written,
            "limit": bound.limit,
        }));
    }
    let mut texts = Vec::new();
    for bound in &text_bounds(m) {
        let ident = names.text(bound);
        let written = bound.written();
        module.take(&ident, format!("the type of a `string[{written}]`"))?;
        texts.push(serde_json::json!({
            "ident": ident,
            "bound": bound.max,
            "written": written,
            "limit": bound.limit,
        }));
    }

    // The world's trait: one associated type per handle, one method per call.
    let mut world_items = Vec::new();
    let mut handle_types = Scope::new(m, Language::Rust);
    for handle in &m.world.handles {
        let ident = names.handle(&handle.name);
        handle_types.take(&ident, format!("the handle `{}`", handle.name))?;
        world_items.push(item(
            rust_doc(&[vec![
                format!(
                    "The handle `{}`: a value the world gives and takes back.",
                    handle.name
                ),
                "An implementation, generic over its world, knows it by its name alone, so it \
                 neither copies, nor makes, nor computes with one."
                    .to_string(),
            ]]),
            format!("type {ident};"),
        ));
    }
    let mut calls = Scope::new(m, Language::Rust);
    for call in &m.world.calls {
        let ident = snake(&call.name);
        let what = format!("the world call `{}`", call.name);
        calls.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::Rust);
        params.hold("self", "the world".to_string());
        let spelled = names.params(&l, &call.params, &mut params, &what)?;
        let returns = call
            .result
            .as_ref()
            .map(|ty| format!(" -> {}", names.slot(&l, ty)))
            .unwrap_or_default();
        world_items.push(item(
            rust_doc(&contract_paragraphs(
                world_call_head(call),
                &call.requires,
                &call.ensures,
                &[],
                None,
            )),
            format!("fn {ident}(&mut self{spelled}){returns};"),
        ));
    }
    // Each seam below: an accessor of its checked caller, whose operations are
    // world calls of this seam (docs/adr/0170, the amendment for the first
    // seam written above another, item 2).
    for below in &m.below {
        let ident = snake(&below.alias);
        let what = format!(
            "the accessor of the seam below imported as `{}`",
            below.alias
        );
        calls.take(&ident, what)?;
        let Some(import) = imports
            .iter()
            .find(|import| import.kind == "seam" && import.alias == below.alias)
        else {
            return Err(refused(
                m,
                format!("the seam below imported as `{}` was not read", below.alias),
            ));
        };
        let (below_calls, _) = seam_caller_names(&import.document_name);
        world_items.push(item(
            rust_doc(&[
                vec![format!(
                    "The seam `{}` below, imported as `{}`: its checked caller, which the world \
                     holds by value.",
                    import.document_name, below.alias
                )],
                vec![
                    "Each operation of it is a world call: its precondition the implementation \
                     keeps, its postcondition what the implementation may assume, and its \
                     abstract state and its world state are world state of this seam, which \
                     only its operations change."
                        .to_string(),
                ],
            ]),
            format!(
                "fn {ident}(&mut self) -> &mut dyn {}::{below_calls};",
                import.module
            ),
        ));
    }

    // The operations' trait: `init`, then each operation.
    let mut operation_items = Vec::new();
    let mut operations = Scope::new(m, Language::Rust);
    if let Some(init) = &m.init {
        operations.hold("init", "the init".to_string());
        let mut params = Scope::new(m, Language::Rust);
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &init.params, &mut params, "the init")?;
        let outcome = names.slot(&l, &init.result);
        let what = if m.state.is_empty() {
            "The initialisation: `Ok` with the implementation's state, or the declared \
             failure the world refused it with."
                .to_string()
        } else {
            format!(
                "The initialisation: `Ok` with the implementation's state, whose abstraction \
                 is [`{state_type}::initial`], or the declared failure the world refused it with."
            )
        };
        operation_items.push(item(
            rust_doc(&contract_paragraphs(
                what,
                &init.requires,
                &init.ensures,
                &init.fails,
                None,
            )),
            format!("fn init(world: &mut W{spelled}) -> Result<Self, {outcome}>;"),
        ));
    }
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        operations.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::Rust);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &op.params, &mut params, &what)?;
        let returns = op
            .result
            .as_ref()
            .map(|ty| format!(" -> {}", names.slot(&l, ty)))
            .unwrap_or_default();
        operation_items.push(item(
            rust_doc(&contract_paragraphs(
                format!("The operation `{}`.", op.name),
                &op.requires,
                &op.ensures,
                &op.fails,
                op.returns_within_us,
            )),
            format!("fn {ident}(&mut self, world: &mut W{spelled}){returns};"),
        ));
    }

    // The abstract state.
    let mut fields = Scope::new(m, Language::Rust);
    let mut state_fields = Vec::with_capacity(m.state.len());
    for field in &m.state {
        let ident = snake(&field.name);
        fields.take(&ident, format!("the field `{}`", field.name))?;
        state_fields.push(serde_json::json!({
            "ident": ident,
            "ty": names.value(&l, &field.sce_type),
            "initial": names.literal(&l, &field.initial, &field.sce_type),
        }));
    }

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert(
        "rust_type_imports".into(),
        serde_json::json!(type_lines(m, imports)),
    );
    ctx.insert("byte_strings".into(), serde_json::json!(byte_strings));
    ctx.insert("texts".into(), serde_json::json!(texts));
    ctx.insert("world_trait".into(), world_trait.into());
    ctx.insert(
        "world_state".into(),
        serde_json::json!(m.world.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("world_items".into(), serde_json::json!(world_items));
    ctx.insert("operations_trait".into(), operations_trait.into());
    ctx.insert("operation_items".into(), serde_json::json!(operation_items));
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert(
        "state_lines".into(),
        serde_json::json!(m.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert(
        "state_derives_attr".into(),
        crate::rust_derive_policy::RustDeriveCategory::SeamAbstractState
            .derives_attr()
            .into(),
    );
    ctx.insert("state_fields".into(), serde_json::json!(state_fields));
    ctx.insert("abstraction_trait".into(), abstraction_trait.into());
    ctx.insert("fault_type".into(), fault_type.into());
    ctx.insert("calls_trait".into(), calls_trait.into());
    ctx.insert("caller_type".into(), caller_type.into());
    ctx.insert("sealed_module".into(), SEALED_MODULE.into());
    ctx.insert(
        "call_items".into(),
        serde_json::json!(caller_items(m, &l, &names)?),
    );
    l.render(env, "seam", ctx)
}

// ── C11 ────────────────────────────────────────────────────────

/// The C names of the interface of the seam `m`, every one carrying the
/// document's name, since C has no namespace to put them in.
pub(super) struct CNames {
    prefix: String,
    /// The records the seam's operations may answer, by alias; empty until
    /// [`Self::with_records`] reads them.
    records: BTreeMap<String, ResultRecord>,
}

impl CNames {
    pub(super) fn of(m: &SeamModel) -> Self {
        Self {
            prefix: snake(&m.name),
            records: BTreeMap::new(),
        }
    }

    /// These names, each record an operation answers named as the header of
    /// its event schema, which the seam's header includes, names it (the
    /// amendment in order step 5).
    pub(super) fn with_records(self, imports: &[ImportContext]) -> Self {
        Self {
            records: result_records(imports),
            ..self
        }
    }

    /// The records the seam's operations may answer, by alias.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn records(&self) -> &BTreeMap<String, ResultRecord> {
        &self.records
    }

    /// `<seam>`, the start of every name of the header.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The struct a fixed array of `elem` and `bound` elements is held in,
    /// so that it is passed and returned as one value.
    fn array(&self, elem: &ValueType, bound: u32) -> String {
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

    /// The C type of a value of `ty`.
    pub(super) fn value(&self, l: &LangCtx, ty: &ValueType) -> String {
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
            TypeOf::Text { max } => {
                let bound = ByteBound::of(max);
                if bound.limit.is_some() {
                    self.text(&bound)
                } else {
                    crate::forge::static_lowering::c_string_storage_type(bound.max)
                }
            }
            TypeOf::List { elem, max } => self.array(elem, max.max),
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
    fn text(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_string_{}_t", self.prefix, snake(limit))
    }

    /// The function that fills the type [`Self::text`] names from a text that
    /// fits it, `<seam>_string_<limit>_of`.
    fn text_of(&self, bound: &ByteBound) -> String {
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
    fn bytes(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_bytes_{}_t", self.prefix, snake(limit))
    }

    /// The function that fills the type [`Self::bytes`] names from the
    /// runtime's view of bytes, `<seam>_bytes_<limit>_of`.
    fn bytes_of(&self, bound: &ByteBound) -> String {
        let limit = bound.limit.as_deref().unwrap_or_default();
        format!("{}_bytes_{}_of", self.prefix, snake(limit))
    }

    /// The type of the checked caller, `<seam>_caller_t`.
    fn caller_type(&self) -> String {
        format!("{}_caller_t", self.prefix)
    }

    /// The function that calls `operation` checked, `<seam>_call_<operation>`.
    fn call(&self, operation: &str) -> String {
        format!("{}_call_{}", self.prefix, snake(operation))
    }

    /// The type a handle named `handle` is held in: a pointer to the
    /// `struct` only the world completes, `NULL` where an optional handle is
    /// none.
    fn handle(&self, handle: &str) -> String {
        format!("{}_{}_t", self.prefix, snake(handle))
    }

    /// The C type of a slot of `ty`, a result or a field.
    pub(super) fn slot(&self, l: &LangCtx, ty: &SeamType) -> String {
        match ty {
            SeamType::Value(value) => self.value(l, value),
            SeamType::Handle { handle } => self.handle(handle),
            SeamType::OptionalHandle { optional_handle } => self.handle(optional_handle),
        }
    }

    /// A parameter of `ty` named `ident`: a byte string, a text and a fixed
    /// array by a pointer to the caller's, every other value as it is.
    fn param(&self, l: &LangCtx, ty: &SeamType, ident: &str) -> String {
        if by_pointer(ty) {
            format!("const {} *{ident}", self.slot(l, ty))
        } else {
            format!("{} {ident}", self.slot(l, ty))
        }
    }

    /// A literal of `ty`, as an initializer writes it.
    pub(super) fn literal(&self, l: &LangCtx, literal: &SeamLiteral, ty: &ValueType) -> String {
        match (literal, ty) {
            (SeamLiteral::Bool(value), _) => value.to_string(),
            (SeamLiteral::Int(value), TypeOf::Scalar(scalar)) => c_integer(*value, scalar),
            (SeamLiteral::Variant(name), TypeOf::Scalar(SceType::Enum(reference))) => {
                variant(l, &reference.alias, name)
            }
            (SeamLiteral::EmptyBytes, TypeOf::Bytes { .. }) => "{ { 0 }, 0 }".to_string(),
            (SeamLiteral::EmptyText, TypeOf::Text { .. }) => "{ { 0 } }".to_string(),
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
    pub(super) fn params(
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

/// The C11 unit of a seam document (docs/adr/0170, D2, the C11 row): a header
/// of the world's type `<seam>_world_t` and its calls' prototypes
/// `<seam>_world_<call>`, each handle as a pointer to an incomplete `struct`
/// the world completes; the implementation's type `<seam>_t`, which a
/// deployment completes, with the prototypes `<seam>_init` and
/// `<seam>_<operation>`; the abstract state's `struct`, its initial value
/// `<seam>_initial_state`, and the abstraction's prototypes `<seam>_abstract`
/// and `<seam>_invariant` (D3). A byte string and a text are the buffer of
/// their bound a `sce-static` machine holds one in, and a fixed array a
/// `struct` of it; each is passed by a pointer to the caller's and returned
/// as a value.
pub(super) fn render_seam_c11(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    // A seam above another holds the checked caller of each seam below in its
    // world. The C11 header of a seam has that caller, and the world of a seam
    // above another does not answer it yet, nor does the CBMC harness of its
    // body describe the seam below (docs/adr/0170, the amendment for a C11
    // machine that calls a seam, which records what remains).
    if let Some(below) = m.below.first() {
        return Err(refused(
            m,
            format!(
                "the seam below imported as `{}` is a world call of this seam through its \
                 checked caller, which the world of a C11 seam does not answer and the harness \
                 of its body does not describe (docs/adr/0170, the amendment for a C11 machine \
                 that calls a seam, records what remains of it); a seam above another is \
                 generated for Rust",
                below.alias
            ),
        ));
    }
    let l = LangCtx::new(Language::C11, imports);
    let names = CNames::of(m).with_records(imports);
    let p = &names.prefix;
    let impl_type = format!("{p}_t");
    let world_type = format!("{p}_world_t");
    let state_type = format!("{p}_state_t");
    let mut global = Scope::new(m, Language::C11);
    global.take(&impl_type, "the implementation's type".to_string())?;
    global.take(&world_type, "the world's type".to_string())?;
    global.take(&format!("{p}_invariant"), "the invariant".to_string())?;
    if !m.state.is_empty() {
        global.take(&state_type, "the abstract state's type".to_string())?;
        global.take(
            &format!("{p}_initial_state"),
            "the initial state".to_string(),
        )?;
        global.take(&format!("{p}_abstract"), "the abstraction".to_string())?;
    }

    // The fixed arrays the seam's types write, each once.
    let mut arrays: Vec<serde_json::Value> = Vec::new();
    for ty in m.types() {
        if let Some(TypeOf::List { elem, max }) = ty.value() {
            let ident = names.array(elem, max.max);
            if arrays.iter().any(|a| a["ident"] == ident.as_str()) {
                continue;
            }
            global.take(&ident, format!("the type of a `{}`", ty))?;
            arrays.push(serde_json::json!({
                "ident": ident,
                "elem": names.value(&l, elem),
                "bound": max.max,
                "written": ty.to_string(),
            }));
        }
    }

    // The texts whose bound the document names, likewise.
    let mut named_texts: Vec<serde_json::Value> = Vec::new();
    for bound in text_bounds(m).iter().filter(|b| b.limit.is_some()) {
        let ident = names.text(bound);
        let of = names.text_of(bound);
        let written = bound.written();
        global.take(&ident, format!("the type of a `string[{written}]`"))?;
        global.take(&of, format!("the fill function of a `string[{written}]`"))?;
        named_texts.push(serde_json::json!({
            "ident": ident,
            "of": of,
            "written": written,
            "limit": bound.limit,
            "storage": crate::forge::static_lowering::c_string_storage_type(bound.max),
            "storage_of": crate::forge::static_lowering::c_string_storage_of(bound.max),
        }));
    }

    // The byte strings whose bound the document names, each a type of its own
    // named by the limit, over the buffer of the number the build resolved it to.
    let mut named_bytes: Vec<serde_json::Value> = Vec::new();
    for bound in byte_bounds(m).iter().filter(|b| b.limit.is_some()) {
        let ident = names.bytes(bound);
        let of = names.bytes_of(bound);
        let written = bound.written();
        global.take(&ident, format!("the type of a `bytes[{written}]`"))?;
        global.take(&of, format!("the fill function of a `bytes[{written}]`"))?;
        named_bytes.push(serde_json::json!({
            "ident": ident,
            "of": of,
            "written": written,
            "limit": bound.limit,
            "storage": crate::forge::static_lowering::c_bytes_storage_type(bound.max),
            "storage_of": crate::forge::static_lowering::c_bytes_storage_of(bound.max),
        }));
    }

    let mut handles = Vec::with_capacity(m.world.handles.len());
    for handle in &m.world.handles {
        let ident = names.handle(&handle.name);
        global.take(&ident, format!("the handle `{}`", handle.name))?;
        handles.push(serde_json::json!({
            "name": handle.name,
            "tag": format!("{p}_{}", snake(&handle.name)),
            "ident": ident,
        }));
    }

    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let ident = format!("{p}_world_{}", snake(&call.name));
        let what = format!("the world call `{}`", call.name);
        global.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &call.params, &mut params, &what)?;
        let returns = call
            .result
            .as_ref()
            .map(|ty| names.slot(&l, ty))
            .unwrap_or_else(|| "void".to_string());
        calls.push(item(
            c_doc(&contract_paragraphs(
                world_call_head(call),
                &call.requires,
                &call.ensures,
                &[],
                None,
            )),
            format!("{returns} {ident}({world_type} *world{spelled});"),
        ));
    }

    let mut operations = Vec::with_capacity(m.operations.len() + 1);
    if let Some(init) = &m.init {
        let ident = format!("{p}_init");
        global.take(&ident, "the init".to_string())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &init.params, &mut params, "the init")?;
        let what = if m.state.is_empty() {
            "The initialisation: its success with the implementation's state made in \
             `*self`, or the declared failure the world refused it with, `*self` made of \
             nothing."
                .to_string()
        } else {
            format!(
                "The initialisation: its success with the implementation's state made in \
                 `*self`, whose abstraction is `{p}_initial_state()`, or the declared failure \
                 the world refused it with, `*self` made of nothing."
            )
        };
        operations.push(item(
            c_doc(&contract_paragraphs(
                what,
                &init.requires,
                &init.ensures,
                &init.fails,
                None,
            )),
            format!(
                "{} {ident}({impl_type} *self, {world_type} *world{spelled});",
                names.slot(&l, &init.result)
            ),
        ));
    }
    for op in &m.operations {
        let ident = format!("{p}_{}", snake(&op.name));
        let what = format!("the operation `{}`", op.name);
        global.take(&ident, what.clone())?;
        let mut params = Scope::new(m, Language::C11);
        params.hold("self", "the implementation".to_string());
        params.hold("world", "the world".to_string());
        let spelled = names.params(&l, &op.params, &mut params, &what)?;
        let returns = op
            .result
            .as_ref()
            .map(|ty| names.slot(&l, ty))
            .unwrap_or_else(|| "void".to_string());
        operations.push(item(
            c_doc(&contract_paragraphs(
                format!("The operation `{}`.", op.name),
                &op.requires,
                &op.ensures,
                &op.fails,
                op.returns_within_us,
            )),
            format!("{returns} {ident}({impl_type} *self, {world_type} *world{spelled});"),
        ));
    }

    let mut fields = Scope::new(m, Language::C11);
    let mut state_fields = Vec::with_capacity(m.state.len());
    let mut initial = Vec::with_capacity(m.state.len());
    for field in &m.state {
        let ident = snake(&field.name);
        fields.take(&ident, format!("the field `{}`", field.name))?;
        state_fields.push(format!("{} {ident};", names.value(&l, &field.sce_type)));
        initial.push(format!(
            ".{ident} = {}",
            names.literal(&l, &field.initial, &field.sce_type)
        ));
    }

    let caller_type = names.caller_type();
    global.take(&caller_type, "the checked caller's type".to_string())?;
    let call_items = c_caller_items(m, &l, &names, &mut global)?;

    // One buffer per number, which a named bound and a written one of the
    // same number share.
    let mut storages: Vec<u32> = byte_bounds(m).iter().map(|b| b.max).collect();
    storages.dedup();
    let mut text_storages: Vec<u32> = text_bounds(m).iter().map(|b| b.max).collect();
    text_storages.dedup();
    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("prefix".into(), p.clone().into());
    ctx.insert("holds_bytes".into(), (!storages.is_empty()).into());
    ctx.insert(
        "c_type_includes".into(),
        serde_json::json!(type_lines(m, imports)),
    );
    ctx.insert(
        "bytes_defs".into(),
        serde_json::json!(storages
            .iter()
            .map(|bound| crate::forge::static_lowering::c_bytes_storage_def(*bound))
            .collect::<Vec<_>>()),
    );
    ctx.insert("named_bytes".into(), serde_json::json!(named_bytes));
    ctx.insert(
        "string_defs".into(),
        serde_json::json!(text_storages
            .iter()
            .map(|bound| crate::forge::static_lowering::c_string_storage_def(*bound))
            .collect::<Vec<_>>()),
    );
    ctx.insert("named_texts".into(), serde_json::json!(named_texts));
    ctx.insert("arrays".into(), serde_json::json!(arrays));
    ctx.insert("world_type".into(), world_type.into());
    ctx.insert(
        "world_state".into(),
        serde_json::json!(m.world.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("handles".into(), serde_json::json!(handles));
    ctx.insert("calls".into(), serde_json::json!(calls));
    ctx.insert("impl_type".into(), impl_type.into());
    ctx.insert("operations".into(), serde_json::json!(operations));
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert(
        "state_lines".into(),
        serde_json::json!(m.state.iter().map(field_line).collect::<Vec<_>>()),
    );
    ctx.insert("state_fields".into(), serde_json::json!(state_fields));
    ctx.insert(
        "initial_state".into(),
        format!("{{ {} }}", initial.join(", ")).into(),
    );
    ctx.insert("caller_type".into(), caller_type.into());
    ctx.insert("seam_literal".into(), c_string(&m.name).into());
    ctx.insert(
        "defined".into(),
        super::seam_contract::C_CALL_DEFINED.into(),
    );
    ctx.insert("call_items".into(), serde_json::json!(call_items));
    l.render(env, "seam", ctx)
}

/// The names the function of a checked call holds for itself, each with what
/// it is: a parameter of the document that meets one is refused by name.
/// `result` is the name a contract reads the call's result by, so the local
/// that holds the body's answer has it, and the place the answer is handed
/// back through has a name of the header's own.
const C_CALL_LOCALS: &[(&str, &str)] = &[
    ("sce_seam_caller", "the caller"),
    (crate::forge::contract::RESULT, "the call's result"),
    (
        "sce_seam_result",
        "the place the call's result is answered in",
    ),
    ("sce_seam_fault", "the place a breach is answered in"),
    (
        super::seam_contract::C_CALL_DEFINED,
        "the flag of a clause that has no value",
    ),
    ("sce_seam_started", "the time the call began"),
    ("sce_seam_took", "the time the call took"),
];

/// The checked calls of `m` ([`checked_calls`]) as the checked caller of its
/// C11 header writes each (docs/adr/0170, the amendment for a C11 machine that
/// calls a seam): the function `<seam>_call_<operation>`, taken in `global`,
/// its parameters as the operation's own function takes them, its result's
/// type, the clauses checked before and after the body runs, each in C11 as it
/// runs ([`super::seam_contract::Dialect::C11Call`]), and the time it returns
/// within. A breach names the seam, the operation and the clause as the Rust
/// caller's does ([`breach_clause`]).
fn c_caller_items(
    m: &SeamModel,
    l: &LangCtx,
    names: &CNames,
    global: &mut Scope<'_>,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    use super::seam_contract::{Named, Reading, Shape, Translator};
    let enum_aliases: std::collections::BTreeSet<String> =
        m.enum_aliases().into_iter().map(str::to_string).collect();
    let translator = Translator::c11_call(m, l, &enum_aliases);
    let no_fields = BTreeMap::new();
    let p = &names.prefix;
    let mut items = Vec::new();
    for call in checked_calls(m, &translator)? {
        let op = call.operation;
        let what = format!("the operation `{}`", op.name);
        let function = names.call(&op.name);
        global.take(&function, format!("the checked call of {what}"))?;
        let mut scope = Scope::new(m, Language::C11);
        for (local, role) in C_CALL_LOCALS {
            scope.hold(local, role.to_string());
        }
        let spelled = names.params(l, &op.params, &mut scope, &what)?;
        // A clause reads a parameter passed by a pointer through the pointer.
        let shapes: BTreeMap<String, Named> = op
            .params
            .iter()
            .map(|param| {
                let ident = snake(&param.name);
                let place = if by_pointer(&param.sce_type) {
                    format!("(*{ident})")
                } else {
                    ident
                };
                (
                    param.name.clone(),
                    Named::new(place, Shape::of(&param.sce_type)),
                )
            })
            .collect();
        let lowered = |clauses: &[&ContractClause], word: &str, result: Option<Shape>| {
            let reading = Reading::at_the_call(shapes.clone(), result, &no_fields);
            clauses
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "c": translator.condition(clause, &reading)?,
                        "clause": c_string(&breach_clause(word, clause)),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()
        };
        let requires = lowered(&call.requires, REQUIRES, None)?;
        let ensures = lowered(
            &call.ensures,
            ENSURES,
            op.result
                .as_ref()
                .map(|ty| Shape::of_result(ty, &names.records, Language::C11)),
        )?;
        let within_us = call.within_us();
        let checks = !requires.is_empty() || !ensures.is_empty();
        let faults = checks || within_us.is_some();
        let mut doc = vec![
            format!("The operation `{}`, checked at the call.", op.name),
            if op.result.is_some() {
                "True when the call kept its contract, with `*sce_seam_result` its result."
            } else {
                "True when the call kept its contract."
            }
            .to_string(),
        ];
        if faults {
            doc.push(
                if op.result.is_some() {
                    "False, with `*sce_seam_fault` the breach and `*sce_seam_result` as it was,"
                } else {
                    "False, with `*sce_seam_fault` the breach,"
                }
                .to_string(),
            );
            doc.push(
                match (checks, within_us.is_some()) {
                    (true, true) => {
                        "when a clause that reads only its parameters and its result did not \
                         hold, or it returned later than it is due."
                    }
                    (true, false) => {
                        "when a clause that reads only its parameters and its result did not hold."
                    }
                    (false, _) => "when it returned later than it is due.",
                }
                .to_string(),
            );
        } else {
            doc.push(
                "It declares no clause a call checks and no time to return within, so it is \
                 never false."
                    .to_string(),
            );
        }
        items.push(serde_json::json!({
            "doc": c_doc(&[doc]),
            "function": function,
            "body": format!("{p}_{}", snake(&op.name)),
            "operation": c_string(&op.name),
            "params": spelled,
            "arguments": op
                .params
                .iter()
                .map(|param| format!(", {}", snake(&param.name)))
                .collect::<String>(),
            "returns": op.result.as_ref().map(|ty| names.slot(l, ty)),
            "result_param": op
                .result
                .as_ref()
                .map(|ty| format!(", {} *sce_seam_result", names.slot(l, ty)))
                .unwrap_or_default(),
            "requires": requires,
            "ensures": ensures,
            "within_us": within_us,
            "checks": checks,
            "faults": faults,
        }));
    }
    Ok(items)
}
