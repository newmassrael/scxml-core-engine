// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge type system for expression transpilation.
//
// This module provides the abstract type lattice used by the expression
// transpiler to reason about operand and result types independently of the
// target language. Each language emitter consumes these types plus a small
// per-language coercion table to produce idiomatic output.
//
// Design rationale:
//
// * **Untyped numeric sentinels** — integer and float literals are assigned
//   `UntypedInt` / `UntypedFloat` rather than a fixed width. Their concrete
//   type is determined by context (bidirectional typing, as in Go "untyped
//   constants" and Haskell's `Num a => a`). Without this, an expression like
//   `celsius * 9 / 5 + 32` (celsius: f64) would be stuck with `9`/`5`/`32`
//   as i32, producing a type error in strict languages like Rust.
//
// * **No Coerce AST node** — coercion is performed at emission time by each
//   language emitter, comparing each child's natural type to the "expected"
//   type propagated down from the parent. This keeps the AST language-
//   agnostic and concentrates cast syntax in one place per language.
//
// * **Hex/binary/octal literals are NOT promotable to float** — an expression
//   like `x * 0xFF` (x: f64) is a compile error, not a silent `0xFF as f64`.
//   Users must rewrite to a decimal float literal. This matches textbook
//   strict type checking and prevents silent precision loss.

use crate::forge::model::{EntryType, SceType};
use crate::forge::quantity::{NumericBaseType, Quantity, Rational, UnitTag};
use crate::forge::value_type::{DecimalType, ValueType};
use std::collections::BTreeMap;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// What a shift's count is known to be
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// What the build knows of a shift's count against the width `W` of what it
/// shifts (SCE_FORGE.md §3.4.1, "The width of a shift"), from the least known
/// to the most. A shift by a count `n` at least 0 is its exact result reduced
/// to `W`, which never fails; one by a count below 0 has no exact result and
/// fails `out-of-range`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShiftCount {
    /// The count may be below 0.
    MayBeNegative,
    /// The count is at least 0, and may be `W` or more.
    NonNegative,
    /// The count is at least 0 and below `W`, where every language's own
    /// operator computes the shift.
    BelowWidth,
}

/// What the interval analysis proved of each shift's count in a body
/// ([`crate::forge::int_ranges::body_proofs`]): keyed by the expression as
/// written, trimmed, and the start and end of the shift in it, which is where
/// the expression pipeline finds the same shift when it lowers the same text. A
/// shift written once and judged at several points of the body holds the least
/// any of them proved.
pub type ShiftCounts = std::collections::BTreeMap<(String, usize, usize), ShiftCount>;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Inferred type lattice
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Abstract type of an expression node after inference.
///
/// The lattice has three families:
///
/// * **Untyped** (malleable) — `UntypedInt`, `UntypedFloat`: literal values
///   whose concrete type is determined by the surrounding context. An
///   untyped literal adopts the type of the context into which it flows.
///
/// * **Concrete** — `Int`, `Float`, `Bool`, `Str`, `Bytes`, `Null`: fully
///   determined types, usually flowing in from `TypeCtx::vars` lookups.
///
/// * **Unknown** — opaque: the node's type cannot be inferred from local
///   information (e.g., a member access on an external struct). Emitters
///   must refuse to insert coercion when either operand is `Unknown`; the
///   user is responsible for providing type-correct expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InferredType {
    /// Integer literal whose width/signedness is determined by context.
    /// Includes decimal, hex, binary, and octal forms. The emitter must
    /// inspect the original literal text to decide if promotion to float
    /// is legal (decimal: yes, hex/bin/oct: no).
    UntypedInt,

    /// Floating-point literal (contains `.`, `e`, or `E`) whose width
    /// (f32/f64) is determined by context. Defaults to f64 if unconstrained.
    UntypedFloat,

    /// Concrete integer with explicit sign and bit width.
    Int { signed: bool, bits: u8 },

    /// Concrete floating-point with explicit bit width (32 or 64).
    Float { bits: u8 },

    /// `decimal(P, S)` (docs/adr/0162): a number held exactly as an integer
    /// coefficient at its scale. The type of an operation of two is computed
    /// from their extremes (its D3) and never joined by the lattice below: a
    /// decimal meets an integer, exactly, and a real nowhere.
    Decimal(DecimalType),

    /// Boolean.
    Bool,

    /// String.
    Str,

    /// Byte array.
    Bytes,

    /// A `list<T>` value — a `sce-static` statechart's list variable
    /// (SCE Accepted Subset §2.15). Read only by `len(…)` and iterated by a
    /// typed `<foreach>`; no emitter lowers it as an operand.
    List(ListElem),

    /// A `list<T>` local an algorithm is building — its output or a working
    /// buffer (SCE_FORGE.md §4.12). Read like a list, by `len(…)`, `xs[i]` and
    /// a `<sce:foreach>` that does not append to it, but held in the
    /// algorithm's own storage rather than a caller's view: C11 reads it
    /// through the struct's `items`, Kotlin through the buffer's typed
    /// readers. A record-element buffer is one too, read by `len(…)` and a
    /// `<sce:foreach>` item, and never by index, as a list of records is not.
    ListBuffer(ListElem),

    /// The `bytes` local an algorithm is building — its own output buffer
    /// (SCE_FORGE.md §4.12, byte-buffer-build). Read back by `len(…)` and
    /// `out[i]`, a byte each, like a `bytes` parameter; but held in the
    /// algorithm's own storage rather than a caller's view, so it is not a
    /// `bytes` value anything else can take: C11 reads the result struct's
    /// `bytes`, Kotlin the buffer's own reader.
    BytesBuffer,

    /// A text buffer an algorithm is building — its own output, a `string[N]`
    /// local that states no `init` (docs/adr/0184, D3). Read back by `len(…)`
    /// alone, the bytes appended so far; it is no text value, so it is never
    /// compared, passed, indexed or walked, and is written by `<sce:append>`
    /// alone.
    TextBuffer,

    /// A JSON object of no schema, `json_object[B, depth D, members K]`
    /// (docs/adr/0163, "Amendment (2026-12-25)"): one value held as its one
    /// canonical text. Read by `===` and `!==` against another, whatever the
    /// bounds of each, by `member(v, 'name')`, and whole where a place holds
    /// one, which judges the bounds by the declared types; no text, so no
    /// operand of anything else.
    JsonObject,

    /// A record — a value of the event-schema document `RecordId` names
    /// (SCE_FORGE.md §4.12). It is passed whole by name, as an argument to
    /// an algorithm whose parameter is that record or as the value a record
    /// local is initialised from; it is never an operand, and its fields
    /// are read as `r.<field>`, each typed by the schema.
    Record(RecordId),

    /// The `null` literal: the absent value of whatever optional value it
    /// stands for, typed by the place it lands in (docs/adr/0055). It stands
    /// only where an optional value is expected.
    Null,

    /// An optional value, `optional<T>` (docs/adr/0055): absent, or a
    /// present value of `T`. Read only by a test (`x !== null`), `x ?? d`,
    /// `===`, and `x.value` where the build has proven `x` present; never an
    /// operand of an ordering, an arithmetic or a text join, never a truth
    /// test, and never what a place of `T` takes.
    Optional(OptionalElem),

    /// Opaque — type cannot be inferred from the expression alone.
    /// Produced by unresolved identifiers, unresolved member accesses,
    /// and calls to functions absent from the context's `funcs` table.
    Unknown,

    /// Physical-quantity-annotated numeric.
    ///
    /// Layers a `physical = raw * scale + offset` linear conversion over
    /// the inner `NumericBaseType`. Two `Quantity` values combine
    /// arithmetically iff their unit tags compare equal; mixing
    /// different units yields `Unknown` so a post-pass can surface
    /// the incompatibility as `validation/cross-kind-type-mismatch`.
    ///
    /// `Quantity` stays `Copy` because every component is `Copy`:
    /// `NumericBaseType` is plain-old-data, `Rational` is two `i64`s,
    /// and `UnitTag` is a process-wide interned `u16`.
    Quantity {
        base: NumericBaseType,
        scale: Rational,
        offset: Rational,
        unit: UnitTag,
    },
}

/// Which record type a [`InferredType::Record`] is: the event-schema
/// document it is a value of, by that document's `stdlib::identity`. Two
/// documents that import one schema by different `src` name one record; two
/// schemas that share a `name` in different places do not. The value of a
/// codec an algorithm imports is a record too, of the codec's document
/// (docs/adr/0205, D1; [`RecordId::intern_codec`]).
///
/// Interned like `UnitTag` so the lattice stays `Copy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordId(u16);

impl RecordId {
    /// The id of the schema whose document identity is `identity` and whose
    /// document declares `name` — the name its payload struct is spelled
    /// from on every backend (`payload_names::event_schema_payload_type`).
    pub fn intern(identity: &str, name: &str) -> Self {
        Self::intern_as(identity, name, RecordSource::EventSchema)
    }

    /// The id of the value of the codec whose document identity is
    /// `identity` and whose document declares `name` (docs/adr/0205, D1): the
    /// record an algorithm that imports the codec names as `record:<alias>`.
    pub fn intern_codec(identity: &str, name: &str) -> Self {
        Self::intern_as(identity, name, RecordSource::Codec)
    }

    fn intern_as(identity: &str, name: &str, source: RecordSource) -> Self {
        let mut guard = record_registry().lock().expect("record registry poisoned");
        if let Some(idx) = guard
            .iter()
            .position(|(existing, _, _)| *existing == identity)
        {
            return RecordId(idx as u16);
        }
        let idx = guard.len();
        assert!(
            idx < u16::MAX as usize,
            "record registry exhausted its u16 index space"
        );
        guard.push((
            Box::leak(identity.to_owned().into_boxed_str()),
            Box::leak(name.to_owned().into_boxed_str()),
            source,
        ));
        RecordId(idx as u16)
    }

    fn entry(self) -> RecordEntry {
        record_registry()
            .lock()
            .expect("record registry poisoned")
            .get(self.0 as usize)
            .copied()
            .expect("RecordId constructed only by intern()")
    }

    /// The schema document this id was interned from.
    pub fn identity(self) -> &'static str {
        self.entry().0
    }

    /// The `name` that schema document declares.
    pub fn schema_name(self) -> &'static str {
        self.entry().1
    }

    /// The record as a refusal names it: the schema's `name` and the file
    /// that declares it, or the codec's for the value of a codec. The file
    /// tells apart two schemas that share a name; only its last segment is
    /// written, since the identity of a document outside the standard library
    /// is an absolute path of the machine that read it.
    pub fn describe(self) -> String {
        let (identity, name, source) = self.entry();
        let file = identity.rsplit(['/', '\\']).next().unwrap_or(identity);
        match source {
            RecordSource::EventSchema => format!("record of event-schema `{name}` ({file})"),
            RecordSource::Codec => format!("value of codec `{name}` ({file})"),
        }
    }
}

/// The kind of document a record is a value of ([`RecordId`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordSource {
    /// An event schema: its payload.
    EventSchema,
    /// A codec: its value, as an algorithm that imports it holds it
    /// (docs/adr/0205, D1).
    Codec,
}

type RecordEntry = (&'static str, &'static str, RecordSource);

fn record_registry() -> &'static std::sync::Mutex<Vec<RecordEntry>> {
    static REG: std::sync::OnceLock<std::sync::Mutex<Vec<RecordEntry>>> =
        std::sync::OnceLock::new();
    REG.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// The element of a [`InferredType::List`]: a type of the one value type
/// (docs/adr/0086, section 1), any of them, its bounds inside it. Interned as
/// [`RecordId`] is, so the lattice stays `Copy` and a list of lists, of texts or
/// of optional values is the same lattice type as a list of numbers, with no
/// second set of what a list may hold.
///
/// A record element names its record by the alias of the scope the list was
/// typed in; it is read through a name or through the place it stands at
/// ([`crate::forge::value_path`]), each field typed by the record's schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListElem(u32);

impl ListElem {
    /// The element whose type is `elem`.
    pub fn of_value(elem: &ValueType) -> Self {
        let mut guard = list_elem_registry()
            .lock()
            .expect("list element registry poisoned");
        if let Some(idx) = guard.iter().position(|held| *held == elem) {
            return ListElem(idx as u32);
        }
        let idx = guard.len();
        assert!(
            idx < u32::MAX as usize,
            "list element registry exhausted its u32 index space"
        );
        guard.push(Box::leak(Box::new(elem.clone())));
        ListElem(idx as u32)
    }

    /// The type of one element.
    pub fn value(self) -> &'static ValueType {
        list_elem_registry()
            .lock()
            .expect("list element registry poisoned")
            .get(self.0 as usize)
            .copied()
            .expect("ListElem constructed only by of_value()")
    }

    /// The element of a list of the scalar `ty` that the lowerings of a slot
    /// hold: a fixed-width number or `bool`
    /// ([`crate::forge::value_type::WrittenType::list_elem_admitted`]); `None`
    /// for any other scalar.
    pub fn of(ty: &SceType) -> Option<Self> {
        crate::forge::value_type::WrittenType::list_elem_admitted(ty)
            .then(|| Self::of_value(&ValueType::Scalar(ty.clone())))
    }

    /// The element a list of the written element `elem` holds, every bound
    /// inside an element being stated; `None` for one that leaves a bound
    /// out, which is no type of the language.
    pub fn of_list(elem: &crate::forge::model::AlgorithmValueType) -> Option<Self> {
        elem.clone()
            .bounded()
            .ok()
            .map(|elem| Self::of_value(&elem))
    }

    /// Whether the element is a record.
    pub fn is_record(self) -> bool {
        matches!(self.value(), ValueType::Record { .. })
    }

    /// The alias the scope names the union by when the element is a value of a
    /// union (docs/adr/0099, "Still open" item 2); `None` for any other element.
    pub fn union_alias(self) -> Option<&'static str> {
        match self.value() {
            ValueType::Union { alias } => Some(alias.as_str()),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => None,
        }
    }

    /// The alias the scope names the enum by when the element is a value of an
    /// enum, as an algorithm's list may hold; `None` for any other element.
    pub fn enum_alias(self) -> Option<&'static str> {
        match self.value() {
            ValueType::Scalar(SceType::Enum(reference)) => Some(reference.alias.as_str()),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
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
        }
    }

    /// The type one element has as an operand ([`InferredType::of_value`]). A
    /// record element is `Unknown`: it has no operand type, and is read through
    /// its fields.
    pub fn element_type(self) -> InferredType {
        InferredType::of_value(self.value())
    }
}

fn list_elem_registry() -> &'static std::sync::Mutex<Vec<&'static ValueType>> {
    static REG: std::sync::OnceLock<std::sync::Mutex<Vec<&'static ValueType>>> =
        std::sync::OnceLock::new();
    REG.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// The element of an [`InferredType::Optional`] (docs/adr/0055): what a
/// present value of it is. Kept `Copy`, as [`ListElem`] is, so the lattice is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalElem {
    /// A number of a declared width.
    Number(NumericBaseType),
    Bool,
    Str,
    Bytes,
    /// A value of an enum. Which enum is not carried: the lattice names no
    /// type for an enum ([`InferredType::from_sce_type`]), and
    /// [`crate::forge::static_enum`] answers which one a path holds.
    Enum,
    /// A record of an event schema. Which record is not carried: the place
    /// that holds one names it.
    Record,
    /// A list of the element it holds (docs/adr/0086, section 1): an optional
    /// value may hold a list, as a list may hold optional values.
    List(ListElem),
    /// A JSON object of no schema ([`InferredType::JsonObject`]).
    JsonObject,
}

impl OptionalElem {
    /// The element of `optional<ty>` over a scalar.
    pub fn of(ty: &SceType) -> Self {
        let int = |signed: bool, bits: u8| Self::Number(NumericBaseType::Int { signed, bits });
        match ty {
            SceType::Uint8 => int(false, 8),
            SceType::Uint16 => int(false, 16),
            SceType::Uint32 => int(false, 32),
            SceType::Uint64 => int(false, 64),
            SceType::Int8 => int(true, 8),
            SceType::Int16 => int(true, 16),
            SceType::Int32 => int(true, 32),
            SceType::Int64 => int(true, 64),
            SceType::Float32 => Self::Number(NumericBaseType::Float { bits: 32 }),
            SceType::Float64 => Self::Number(NumericBaseType::Float { bits: 64 }),
            SceType::Bool => Self::Bool,
            SceType::String => Self::Str,
            SceType::Bytes => Self::Bytes,
            SceType::Enum(_) => Self::Enum,
        }
    }

    /// The scalar a present value is, the inverse of [`Self::of`] — or `None`
    /// for an enum and a record, whose type the lattice does not carry (the
    /// place that holds one names it), and for a list, which is no scalar.
    pub fn scalar(self) -> Option<SceType> {
        Some(match self {
            Self::Number(NumericBaseType::Int { signed, bits }) => match (signed, bits) {
                (false, 8) => SceType::Uint8,
                (false, 16) => SceType::Uint16,
                (false, 32) => SceType::Uint32,
                (false, _) => SceType::Uint64,
                (true, 8) => SceType::Int8,
                (true, 16) => SceType::Int16,
                (true, 32) => SceType::Int32,
                (true, _) => SceType::Int64,
            },
            Self::Number(NumericBaseType::Float { bits: 32 }) => SceType::Float32,
            Self::Number(NumericBaseType::Float { .. }) => SceType::Float64,
            // A type of the one grammar whose parameters no scalar spells.
            Self::Number(NumericBaseType::Decimal(_)) => return None,
            Self::Bool => SceType::Bool,
            Self::Str => SceType::String,
            Self::Bytes => SceType::Bytes,
            Self::Enum | Self::Record | Self::List(_) | Self::JsonObject => return None,
        })
    }

    /// The element of the `optional<elem>` a variable declares: a scalar, a
    /// text, a byte string, a decimal, a record, a list or a JSON object of no
    /// schema. A
    /// list whose element leaves a bound out is no type of the language, and is
    /// held as the record no expression reads.
    pub fn of_value(elem: &crate::forge::model::AlgorithmValueType) -> Self {
        if elem.json_object().is_some() {
            return Self::JsonObject;
        }
        if let Some(decimal) = elem.decimal() {
            return Self::Number(NumericBaseType::Decimal(decimal));
        }
        match (elem.scalar(), elem.list_elem()) {
            (Some(ty), _) => Self::of(ty),
            (None, Some(list)) => ListElem::of_list(list).map_or(Self::Record, Self::List),
            (None, None) => Self::Record,
        }
    }

    /// The element of `optional<elem>`, for an element of the one value type
    /// (docs/adr/0086): what [`InferredType::of_value`] projects an optional
    /// value to. An optional value is never itself optional (the grammar
    /// refuses `optional<optional<T>>`), so an element that is one is read as
    /// the element it holds.
    pub fn of_element(elem: &ValueType) -> Self {
        match elem {
            ValueType::Scalar(ty) => Self::of(ty),
            ValueType::Text { .. } | ValueType::Regexp { .. } => Self::Str,
            ValueType::Bytes { .. } => Self::Bytes,
            ValueType::Record { .. } => Self::Record,
            // A union, like a record, has no operand type and is read through
            // its fields; no statechart holds one yet (docs/adr/0092, section
            // 7), so it is refused by name before an expression is typed.
            ValueType::Union { .. } => Self::Record,
            // A map and a set, like a record, have no operand type; no
            // statechart holds one inside an optional value (docs/adr/0108,
            // D10), so each is refused by name before an expression is typed.
            ValueType::Map { .. } | ValueType::Set { .. } => Self::Record,
            ValueType::Decimal(decimal) => Self::Number(NumericBaseType::Decimal(*decimal)),
            // A tree of a member of an inductive document, like a record, has
            // no operand type; no statechart holds one yet (docs/adr/0164,
            // D13), so it is refused by name before an expression is typed.
            ValueType::Inductive { .. } => Self::Record,
            ValueType::JsonObject(_) => Self::JsonObject,
            ValueType::List { elem, .. } => Self::List(ListElem::of_value(elem)),
            ValueType::Optional { elem } => Self::of_element(elem),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }

    /// The type a present value is: what a proven `x.value` reads. A value of
    /// an enum or a record has no operand type of its own (`Unknown`), as it
    /// has none where it is held whole.
    pub fn present(self) -> InferredType {
        match self {
            Self::Number(NumericBaseType::Int { signed, bits }) => {
                InferredType::Int { signed, bits }
            }
            Self::Number(NumericBaseType::Float { bits }) => InferredType::Float { bits },
            Self::Number(NumericBaseType::Decimal(decimal)) => InferredType::Decimal(decimal),
            Self::Bool => InferredType::Bool,
            Self::Str => InferredType::Str,
            Self::Bytes => InferredType::Bytes,
            Self::Enum | Self::Record => InferredType::Unknown,
            Self::List(elem) => InferredType::List(elem),
            Self::JsonObject => InferredType::JsonObject,
        }
    }

    /// The element an optional value of a present value of `ty` is — what a
    /// value of `ty` is lifted into where an optional one is expected, and what
    /// a conditional whose other branch is `null` is of. A literal no context
    /// typed takes the widest type of its kind, as [`InferredType::to_sce_type`]
    /// gives it. `None` for a value no optional holds (`null`, an optional
    /// value, a list) or one whose element the lattice cannot name.
    pub fn lifting(ty: InferredType) -> Option<Self> {
        Some(match ty.strip_quantity() {
            InferredType::Int { signed, bits } => {
                Self::Number(NumericBaseType::Int { signed, bits })
            }
            InferredType::Float { bits } => Self::Number(NumericBaseType::Float { bits }),
            InferredType::Decimal(decimal) => Self::Number(NumericBaseType::Decimal(decimal)),
            InferredType::UntypedInt => Self::Number(NumericBaseType::Int {
                signed: true,
                bits: 64,
            }),
            InferredType::UntypedFloat => Self::Number(NumericBaseType::Float { bits: 64 }),
            InferredType::Bool => Self::Bool,
            InferredType::Str => Self::Str,
            InferredType::Bytes => Self::Bytes,
            InferredType::Record(_) => Self::Record,
            InferredType::JsonObject => Self::JsonObject,
            _ => return None,
        })
    }

    /// The `T` of `optional<T>` as a diagnostic names it.
    fn describe(self) -> String {
        match self {
            Self::Enum => "enum".into(),
            Self::Record => "record".into(),
            other => other.present().describe(),
        }
    }
}

impl InferredType {
    /// The type a present value of an optional value is
    /// ([`OptionalElem::present`]), and the type itself for any other: what a
    /// literal in a place that takes an optional value is held to.
    pub fn unwrap_optional(self) -> Self {
        match self {
            Self::Optional(elem) => elem.present(),
            other => other,
        }
    }

    /// The element of the optional value a value of this type is lifted into
    /// where a place of `slot` takes it (docs/adr/0055, section 2: a value of `T`
    /// is a present value of `optional<T>`), or `None` where nothing is lifted:
    /// the place expects no optional value, or the value is one already, or is
    /// `null`, the absent value the place's type spells. A value this layer does
    /// not type (an enum's variant, a field of an enum) is lifted all the same:
    /// the judge has held it to the element where it stands.
    ///
    /// The one rule every emitter that lowers an optional value lifts by, where
    /// it coerces a value to the type its place expects.
    pub fn lifted_into(self, slot: InferredType) -> Option<OptionalElem> {
        match (self, slot) {
            (Self::Optional(_) | Self::Null, _) => None,
            (_, Self::Optional(elem)) => Some(elem),
            _ => None,
        }
    }

    /// Whether this is an optional value ([`Self::Optional`]).
    pub fn is_optional(self) -> bool {
        matches!(self, Self::Optional(_))
    }

    /// Whether this is a buffer an algorithm's body is building, of bytes, of
    /// a list's elements or of a text (SCE_FORGE.md §4.12; docs/adr/0184, D3):
    /// the body's own storage, read back where its kind allows and returned by
    /// name, and no value.
    pub fn is_buffer(self) -> bool {
        matches!(
            self,
            Self::BytesBuffer | Self::ListBuffer(_) | Self::TextBuffer
        )
    }

    /// Whether a `<sce:foreach>` walks a value of this type element by
    /// element: a byte string, a list, or a list buffer the body is building
    /// (SCE_FORGE.md §4.12). The one rule the lowering of a walk takes a typed
    /// source by ([`TypeCtx::walks`]).
    pub fn is_walked(self) -> bool {
        matches!(self, Self::Bytes | Self::List(_) | Self::ListBuffer(_))
    }

    /// Whether a value of this type is what an append to a text buffer takes
    /// as a code point (docs/adr/0184, D3): an unsigned integer of at most 32
    /// bits, or an integer literal. The one rule the append's type is judged
    /// by, and the one the range analysis asks to prove a scalar value of:
    /// a value of any other type is refused by its type, not by its range.
    pub fn is_code_point(self) -> bool {
        match self {
            Self::UntypedInt => true,
            Self::Int { signed, bits } => !signed && bits <= 32,
            _ => false,
        }
    }

    /// Is this type a concrete or untyped integer? Looks through a
    /// `Quantity` annotation so `Quantity { base: Int{..}, .. }` still
    /// reports as integer-like.
    pub fn is_integer_like(&self) -> bool {
        matches!(
            self,
            Self::UntypedInt
                | Self::Int { .. }
                | Self::Quantity {
                    base: NumericBaseType::Int { .. },
                    ..
                }
        )
    }

    /// Is this type a concrete or untyped float? Looks through a
    /// `Quantity` annotation so `Quantity { base: Float{..}, .. }` still
    /// reports as float-like.
    pub fn is_float_like(&self) -> bool {
        matches!(
            self,
            Self::UntypedFloat
                | Self::Float { .. }
                | Self::Quantity {
                    base: NumericBaseType::Float { .. },
                    ..
                }
        )
    }

    /// Does any arithmetic operand of this type require floating-point
    /// arithmetic? True for any float-family type.
    pub fn is_arith_float(&self) -> bool {
        self.is_float_like()
    }

    /// Is this a number — an integer or a float of any width, a literal of
    /// either, or a quantity over one?
    pub fn is_numeric(&self) -> bool {
        self.is_integer_like() || self.is_float_like()
    }

    /// The name a diagnostic gives this type: the declared spelling where
    /// there is one (`uint16`, `float64`, `bool`), and what the value is
    /// where there is not (`integer literal`).
    pub fn describe(&self) -> String {
        match self {
            Self::Int {
                signed: false,
                bits,
            } => format!("uint{bits}"),
            Self::Int { signed: true, bits } => format!("int{bits}"),
            Self::Float { bits } => format!("float{bits}"),
            Self::Decimal(decimal) => decimal.to_string(),
            Self::UntypedInt => "integer literal".into(),
            Self::UntypedFloat => "float literal".into(),
            Self::Bool => "bool".into(),
            Self::Str => "string".into(),
            Self::Bytes => "bytes".into(),
            Self::Null => "null".into(),
            Self::Optional(elem) => format!("optional<{}>", elem.describe()),
            Self::Unknown => "unknown".into(),
            Self::Quantity { .. } => "quantity".into(),
            // The element as its type is written (docs/adr/0086, section 1).
            Self::List(elem) | Self::ListBuffer(elem) => format!("list<{}>", elem.value()),
            Self::BytesBuffer => "bytes".into(),
            Self::TextBuffer => "string".into(),
            Self::JsonObject => crate::forge::value_type::JsonObjectType::WORD.into(),
            // By the schema document itself: two records of one `name` in
            // different places are different types, and the diagnostic
            // that refuses one for the other must say which is which.
            Self::Record(id) => id.describe(),
        }
    }

    /// Strip any `Quantity` wrapper to the raw numeric `InferredType`.
    /// `Quantity { base: Int{s,b}, .. }` → `Int{s,b}`; everything else
    /// passes through unchanged. Used by codegen sites that need the
    /// raw wire-level type without the unit annotation.
    pub fn strip_quantity(self) -> Self {
        match self {
            Self::Quantity { base, .. } => match base {
                NumericBaseType::Int { signed, bits } => Self::Int { signed, bits },
                NumericBaseType::Float { bits } => Self::Float { bits },
                NumericBaseType::Decimal(decimal) => Self::Decimal(decimal),
            },
            other => other,
        }
    }

    /// The least and greatest value of a declared integer width, or `None`
    /// for any other type — the bounds the integer arithmetic contract
    /// (SCE_FORGE.md §3.4.1) checks an operation against. A `Quantity`
    /// answers for its integer base. Every width SCE declares fits in `i128`,
    /// and so does the product of two of its values but for two `uint64`
    /// ones (`(2^64 − 1)^2` passes `i128::MAX`), which a caller computes
    /// checked or as an unsigned 128-bit product.
    pub(crate) fn int_bounds(self) -> Option<(i128, i128)> {
        match self.strip_quantity() {
            Self::Int { signed, bits } if bits > 0 && bits <= 64 => Some(if signed {
                let half = 1i128 << (bits - 1);
                (-half, half - 1)
            } else {
                (0, (1i128 << bits) - 1)
            }),
            _ => None,
        }
    }

    /// If this is a `Quantity`, return the conversion descriptor.
    pub fn quantity(self) -> Option<Quantity> {
        match self {
            Self::Quantity {
                base: _,
                scale,
                offset,
                unit,
            } => Some(Quantity {
                scale,
                offset,
                unit,
            }),
            _ => None,
        }
    }

    /// `true` when this is a `Quantity` variant.
    pub fn is_quantity(&self) -> bool {
        matches!(self, Self::Quantity { .. })
    }

    /// The `sce:type` a document declared to produce this type, when one
    /// did — the way back from [`Self::from_sce_type`] for the diagnostic
    /// that has to name a declaration to its author.
    ///
    /// `None` for what no declaration produces: untyped literals, `null`,
    /// `Unknown` (which is also what an enum-typed declaration maps to), and
    /// an integer width no `sce:type` spells. A `Quantity` answers with its
    /// wire type; the unit annotates that type rather than replacing it.
    pub fn declared_spelling(self) -> Option<&'static str> {
        Some(match self.strip_quantity() {
            Self::Int {
                signed: false,
                bits: 8,
            } => "uint8",
            Self::Int {
                signed: false,
                bits: 16,
            } => "uint16",
            Self::Int {
                signed: false,
                bits: 32,
            } => "uint32",
            Self::Int {
                signed: false,
                bits: 64,
            } => "uint64",
            Self::Int {
                signed: true,
                bits: 8,
            } => "int8",
            Self::Int {
                signed: true,
                bits: 16,
            } => "int16",
            Self::Int {
                signed: true,
                bits: 32,
            } => "int32",
            Self::Int {
                signed: true,
                bits: 64,
            } => "int64",
            Self::Float { bits: 32 } => "float32",
            Self::Float { bits: 64 } => "float64",
            Self::Bool => "bool",
            Self::Str => "string",
            Self::Bytes => "bytes",
            Self::Int { .. }
            | Self::Float { .. }
            | Self::UntypedInt
            | Self::UntypedFloat
            | Self::Null
            | Self::Unknown
            | Self::Quantity { .. } => return None,
            // Spelled from its parameters, its element or its schema, so not
            // one of the fixed spellings this returns — [`Self::describe`]
            // names it.
            Self::Decimal(_)
            | Self::List(_)
            | Self::ListBuffer(_)
            | Self::BytesBuffer
            | Self::TextBuffer
            | Self::JsonObject
            | Self::Record(_)
            | Self::Optional(_) => return None,
        })
    }

    /// The declared type a value of this inferred type is carried as — the
    /// inverse of [`Self::from_sce_type`] for every concrete type, for a
    /// place that takes its type FROM the value rather than declaring one
    /// (a `<sce:action>` argument under the static data model).
    ///
    /// A literal no context typed takes the widest type of its kind —
    /// `int64`, `float64` — so the value is never narrowed by a choice the
    /// document did not make. A quantity is carried as its numeric base.
    /// `None` for a value of no type anyone could declare (`null`, a name the
    /// inference could not type).
    pub fn to_sce_type(self) -> Option<SceType> {
        let int = |signed: bool, bits: u8| match (signed, bits) {
            (false, 8) => Some(SceType::Uint8),
            (false, 16) => Some(SceType::Uint16),
            (false, 32) => Some(SceType::Uint32),
            (false, 64) => Some(SceType::Uint64),
            (true, 8) => Some(SceType::Int8),
            (true, 16) => Some(SceType::Int16),
            (true, 32) => Some(SceType::Int32),
            (true, 64) => Some(SceType::Int64),
            _ => None,
        };
        let float = |bits: u8| match bits {
            32 => Some(SceType::Float32),
            64 => Some(SceType::Float64),
            _ => None,
        };
        match self {
            Self::UntypedInt => Some(SceType::Int64),
            Self::UntypedFloat => Some(SceType::Float64),
            Self::Int { signed, bits } => int(signed, bits),
            Self::Float { bits } => float(bits),
            Self::Bool => Some(SceType::Bool),
            Self::Str => Some(SceType::String),
            Self::Bytes => Some(SceType::Bytes),
            Self::Quantity { base, .. } => match base {
                NumericBaseType::Int { signed, bits } => int(signed, bits),
                NumericBaseType::Float { bits } => float(bits),
                NumericBaseType::Decimal(_) => None,
            },
            // A list or a record is not a scalar a host method or a field
            // declares, and an optional value is no scalar: it may be absent. A
            // decimal is a number no scalar spells.
            Self::Decimal(_)
            | Self::Null
            | Self::Unknown
            | Self::List(_)
            | Self::ListBuffer(_)
            | Self::BytesBuffer
            | Self::TextBuffer
            | Self::JsonObject
            | Self::Record(_)
            | Self::Optional(_) => None,
        }
    }

    /// Whether this is a 64-bit integer, which crosses the wire as the text of its
    /// digits (SCE Accepted Subset §2.15, "A 64-bit integer").
    pub fn is_wide(self) -> bool {
        matches!(self, Self::Int { bits: 64, .. })
    }

    /// The type a `<param>`'s value is lowered as when it crosses to a host
    /// (SCE Accepted Subset §2.15), or `None` for one that has no wire spelling
    /// every backend reads alike.
    ///
    /// A `<param>` crosses twice, as text and as a JSON value in the event's
    /// data, and each backend renders both from its own native type. A bool, a
    /// string, an integer and a real are carried exactly by all of them. A
    /// 64-bit integer is carried as the text of its digits ([`Self::is_wide`]), a
    /// JSON string: written as a JSON number it would cross exactly on a backend
    /// that keeps the digits and with its low bits wrong, and no error, on one
    /// that reads the number through a `Double` — two backends giving one
    /// document two values. A byte string is carried exactly too, as its
    /// byte-exact Latin-1 text (docs/adr/0005, decision 2), each backend spelling
    /// the text its own way ([`StaticTarget::wire_bytes`]) and refusing by name
    /// until it does. A decimal is its canonical text, a JSON string as a wide
    /// integer's digits are (docs/adr/0162, D9), on a backend that holds one. A
    /// list and a record have no such spelling yet. A literal no
    /// context typed is the narrowest it can be (`int32`, `float64`) rather than
    /// the widest ([`Self::to_sce_type`]'s choice).
    ///
    /// [`StaticTarget::wire_bytes`]: crate::forge::static_lowering::StaticTarget::wire_bytes
    pub fn wire_param_slot(self) -> Option<InferredType> {
        match self {
            Self::Bool
            | Self::Str
            | Self::Bytes
            | Self::Float { .. }
            | Self::Int { .. }
            | Self::Decimal(_) => Some(self),
            Self::UntypedInt => Some(Self::Int {
                signed: true,
                bits: 32,
            }),
            Self::UntypedFloat => Some(Self::Float { bits: 64 }),
            _ => None,
        }
    }

    /// The type of the one value a place declared `ty` holds where an expression
    /// reads or writes it: a scalar's, as [`Self::from_sce_type`] maps it, and a
    /// decimal's. `None` for a type of more than one value, and for one whose
    /// value may be absent.
    pub fn of_place(ty: &crate::forge::model::AlgorithmValueType) -> Option<Self> {
        match ty.decimal() {
            Some(decimal) => Some(Self::Decimal(decimal)),
            None => ty.scalar().map(Self::from_sce_type),
        }
    }

    /// Map an `SceType` from the model layer to an inferred concrete type.
    ///
    /// This is the single entry point from the generator-layer type system
    /// into the inference layer. All `TypeCtx::vars` and `FuncSig` entries
    /// produced by generator code flow through this converter.
    pub fn from_sce_type(ty: &SceType) -> Self {
        match ty {
            SceType::Uint8 => Self::Int {
                signed: false,
                bits: 8,
            },
            SceType::Uint16 => Self::Int {
                signed: false,
                bits: 16,
            },
            SceType::Uint32 => Self::Int {
                signed: false,
                bits: 32,
            },
            SceType::Uint64 => Self::Int {
                signed: false,
                bits: 64,
            },
            SceType::Int8 => Self::Int {
                signed: true,
                bits: 8,
            },
            SceType::Int16 => Self::Int {
                signed: true,
                bits: 16,
            },
            SceType::Int32 => Self::Int {
                signed: true,
                bits: 32,
            },
            SceType::Int64 => Self::Int {
                signed: true,
                bits: 64,
            },
            SceType::Float32 => Self::Float { bits: 32 },
            SceType::Float64 => Self::Float { bits: 64 },
            SceType::Bool => Self::Bool,
            SceType::String => Self::Str,
            SceType::Bytes => Self::Bytes,
            // An enum-typed value's concrete
            // integer width is determined by the imported enum
            // document's `sce:underlying-type` — cross-doc
            // information not visible at the model layer. Map to
            // `Unknown` so the inference layer takes the conservative
            // "opaque" path; the cross-kind binding pass and the
            // literal-width narrowing resolve the imported enum and
            // perform explicit typecheck against the declared
            // underlying type, independent of this inference path.
            // `Unknown` here means "this layer declines to claim the
            // type", not "type mismatch".
            SceType::Enum(_) => Self::Unknown,
        }
    }

    /// The type a field of an event schema is read as (docs/adr/0055): a
    /// scalar field as [`Self::from_sce_type`] maps its type, and an optional
    /// one as the optional value it is.
    pub fn of_field(ty: &EntryType) -> Self {
        match ty {
            EntryType::Scalar(t) => Self::from_sce_type(t),
            EntryType::Optional { elem } => Self::Optional(OptionalElem::of(elem)),
        }
    }

    /// The type a value of the one value type (docs/adr/0086) is read as by an
    /// expression: a scalar as [`Self::from_sce_type`] maps it, a text and a
    /// byte string as `string` and `bytes`, an optional value as the optional
    /// value of its element, and a list as the list of its element, whatever
    /// the element is. A record is `Unknown`, as a statechart's record is where
    /// it is named: it has no operand type, and is read through its fields.
    ///
    /// For every type an event schema's field could hold one entry of, the
    /// same type [`Self::of_field`] reads that entry as.
    pub fn of_value(ty: &ValueType) -> Self {
        match ty {
            ValueType::Scalar(t) => Self::from_sce_type(t),
            ValueType::Text { .. } | ValueType::Regexp { .. } => Self::Str,
            ValueType::Bytes { .. } => Self::Bytes,
            ValueType::Optional { elem } => Self::Optional(OptionalElem::of_element(elem)),
            // A union is read through its tag and its cases' fields, as a
            // record is through its fields (docs/adr/0092, section 6.1).
            ValueType::Record { .. } | ValueType::Union { .. } => Self::Unknown,
            // A map and a set are no operand (docs/adr/0108, D2): each is read
            // through `len`, `has` and the value at a key (D3).
            ValueType::Map { .. } | ValueType::Set { .. } => Self::Unknown,
            ValueType::Decimal(decimal) => Self::Decimal(*decimal),
            // A tree is read through its places, never as an operand
            // (docs/adr/0164, D6).
            ValueType::Inductive { .. } => Self::Unknown,
            // docs/adr/0163, "Amendment (2026-12-25)", A3 and A6.
            ValueType::JsonObject(_) => Self::JsonObject,
            ValueType::List { elem, .. } => Self::List(ListElem::of_value(elem)),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Lattice joins (used by inference for arithmetic / comparison / branch)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Arithmetic join: result type of `left op right` where `op` is any of
/// `+ - * / %` or the arithmetic-unifying context in comparisons and
/// conditional branches.
///
/// Rules (commutative):
/// * `Unknown ⊔ _` = `Unknown` (propagates the opacity)
/// * `UntypedInt ⊔ UntypedInt` = `UntypedInt`
/// * `UntypedFloat ⊔ UntypedFloat` = `UntypedFloat`
/// * `UntypedInt ⊔ UntypedFloat` = `UntypedFloat`
/// * `UntypedInt ⊔ Int{s,b}` = `Int{s,b}` (literal adopts concrete)
/// * `UntypedInt ⊔ Float{b}` = `Float{b}`
/// * `UntypedFloat ⊔ Int{_,b}` = `Float{max(32, b)}` — float wins
/// * `UntypedFloat ⊔ Float{b}` = `Float{b}`
/// * `Int{s1,b1} ⊔ Int{s2,b2}` = `Int{s1||s2, max(b1,b2)}` (widen, prefer signed)
/// * `Int{_,bi} ⊔ Float{bf}` = `Float{max(bf, 32)}`
/// * `Float{b1} ⊔ Float{b2}` = `Float{max(b1,b2)}`
/// * Everything else (Bool, Str, Bytes, Null) mixed with a numeric → `Unknown`;
///   a `Decimal` with anything, the type of whose operations is computed from
///   the extremes of both (docs/adr/0162, D3) where each is typed
pub fn join_arith(left: InferredType, right: InferredType) -> InferredType {
    use InferredType::*;
    // Quantity handling sits at the top so unit-mismatch detection
    // doesn't fall through to the unit-stripped numeric joins below.
    // The lattice rules for Quantity:
    //
    // * `Quantity ⊔ Quantity`   — unit-equal: keep one quantity, joined
    //   base. unit-mismatch:    yields `Unknown` so a post-pass can
    //   surface `validation/cross-kind-type-mismatch`.
    // * `Quantity ⊔ Untyped`    — literal adopts the quantity (acts as
    //   a dimensionless multiplier in `raw * literal`-style expressions);
    //   unit annotation stays sticky.
    // * `Quantity ⊔ Concrete`   — explicit raw numeric drops the unit
    //   annotation. The author authored a typed bare numeric, so the
    //   result is the joined raw base. (Use cases like ARXML COMPU-METHOD
    //   evaluation pass raw bytes into `phys = raw * scale + offset` —
    //   that emission goes through the codegen accessor, not direct
    //   arithmetic in author expressions.)
    if matches!(left, Quantity { .. }) || matches!(right, Quantity { .. }) {
        return join_arith_quantity(left, right);
    }

    match (left, right) {
        (Unknown, _) | (_, Unknown) => Unknown,

        (UntypedInt, UntypedInt) => UntypedInt,
        (UntypedFloat, UntypedFloat) => UntypedFloat,
        (UntypedInt, UntypedFloat) | (UntypedFloat, UntypedInt) => UntypedFloat,

        (UntypedInt, Int { signed, bits }) | (Int { signed, bits }, UntypedInt) => {
            Int { signed, bits }
        }
        (UntypedInt, Float { bits }) | (Float { bits }, UntypedInt) => Float { bits },

        (UntypedFloat, Int { bits, .. }) | (Int { bits, .. }, UntypedFloat) => {
            Float { bits: bits.max(32) }
        }
        (UntypedFloat, Float { bits }) | (Float { bits }, UntypedFloat) => Float { bits },

        (
            Int {
                signed: s1,
                bits: b1,
            },
            Int {
                signed: s2,
                bits: b2,
            },
        ) => Int {
            signed: s1 || s2,
            bits: b1.max(b2),
        },
        (Int { bits: bi, .. }, Float { bits: bf }) | (Float { bits: bf }, Int { bits: bi, .. }) => {
            let _ = bi; // integer width ignored when unified with float
            Float { bits: bf.max(32) }
        }
        (Float { bits: b1 }, Float { bits: b2 }) => Float { bits: b1.max(b2) },

        // Mixing non-numeric with numeric is opaque — the user has written
        // a semantically invalid expression; don't silently paper over it.
        _ => Unknown,
    }
}

/// Quantity-aware arithmetic join. Called from [`join_arith`] when at
/// least one operand is `InferredType::Quantity`. Mismatched units
/// collapse to `Unknown`; the dedicated post-typing checker
/// (`forge::quantity_check`) re-walks the AST and produces the typed
/// `validation/cross-kind-type-mismatch` diagnostic.
fn join_arith_quantity(left: InferredType, right: InferredType) -> InferredType {
    use InferredType::*;
    match (left, right) {
        (Unknown, _) | (_, Unknown) => Unknown,

        // Both quantities — unit equality is the gate.
        (
            Quantity {
                base: b1,
                scale: s1,
                offset: o1,
                unit: u1,
            },
            Quantity {
                base: b2,
                scale: _s2,
                offset: _o2,
                unit: u2,
            },
        ) => {
            if u1 != u2 {
                Unknown
            } else {
                // Keep the left operand's conversion factors. Two
                // operand-level Quantity declarations on the same unit
                // are expected to match (the parser canonicalises both),
                // but if they drift the left one is the natural anchor
                // — the right is normally an interior subexpression.
                join_numeric_base(b1, b2).map_or(Unknown, |base| Quantity {
                    base,
                    scale: s1,
                    offset: o1,
                    unit: u1,
                })
            }
        }

        // Quantity ⊔ untyped literal — literal adopts the quantity.
        (Quantity { .. }, UntypedInt) | (UntypedInt, Quantity { .. }) => {
            if matches!(left, Quantity { .. }) {
                left
            } else {
                right
            }
        }
        (Quantity { .. }, UntypedFloat) | (UntypedFloat, Quantity { .. }) => {
            // Untyped float against an integer-backed quantity widens
            // to a float-backed quantity in the same unit; against a
            // float-backed quantity, retain the float backing.
            let q = if matches!(left, Quantity { .. }) {
                left
            } else {
                right
            };
            if let Quantity {
                base,
                scale,
                offset,
                unit,
            } = q
            {
                let base = match base {
                    NumericBaseType::Int { bits, .. } => {
                        NumericBaseType::Float { bits: bits.max(32) }
                    }
                    NumericBaseType::Float { bits } => NumericBaseType::Float { bits },
                    NumericBaseType::Decimal(_) => return Unknown,
                };
                Quantity {
                    base,
                    scale,
                    offset,
                    unit,
                }
            } else {
                Unknown
            }
        }

        // Quantity ⊔ concrete numeric — strip the unit; explicit
        // typed-bare-numeric authorship means the user opted out of
        // unit checking at this site.
        (quantity @ Quantity { .. }, raw @ (Int { .. } | Float { .. }))
        | (raw @ (Int { .. } | Float { .. }), quantity @ Quantity { .. }) => {
            join_arith(quantity.strip_quantity(), raw)
        }

        // Any non-numeric combinations involving a Quantity are opaque.
        _ => Unknown,
    }
}

/// The base two quantities of one unit join in, or `None` where one is a
/// decimal, which this lattice joins with nothing ([`join_arith`]).
fn join_numeric_base(a: NumericBaseType, b: NumericBaseType) -> Option<NumericBaseType> {
    Some(match (a, b) {
        (NumericBaseType::Decimal(_), _) | (_, NumericBaseType::Decimal(_)) => return None,
        (
            NumericBaseType::Int {
                signed: s1,
                bits: b1,
            },
            NumericBaseType::Int {
                signed: s2,
                bits: b2,
            },
        ) => NumericBaseType::Int {
            signed: s1 || s2,
            bits: b1.max(b2),
        },
        (NumericBaseType::Float { bits: f1 }, NumericBaseType::Float { bits: f2 }) => {
            NumericBaseType::Float { bits: f1.max(f2) }
        }
        (NumericBaseType::Int { bits: _bi, .. }, NumericBaseType::Float { bits: bf })
        | (NumericBaseType::Float { bits: bf }, NumericBaseType::Int { bits: _bi, .. }) => {
            NumericBaseType::Float { bits: bf.max(32) }
        }
    })
}

/// Shift join: the type of `left << count`, `left >> count` and
/// `left >>> count` (SCE_FORGE.md §3.4.1, "The width of a shift"). It is the
/// type of the left operand: the count says how far to shift, an integer of
/// any width, and does not widen what it shifts, as it does not in any
/// backend's own shift. A literal left operand leaves the shift untyped
/// (`UntypedInt`), to take the type of the place it lands in; a count or a
/// left operand that is no integer poisons the result to `Unknown`, as
/// [`join_int`] does.
pub fn join_shift(left: InferredType, count: InferredType) -> InferredType {
    match join_int(count, InferredType::UntypedInt) {
        InferredType::Unknown => InferredType::Unknown,
        _ => join_int(left, InferredType::UntypedInt),
    }
}

/// Integer-only join, used for the bitwise operations `& | ^` (a shift is
/// [`join_shift`]). Non-integer operands poison the result to `Unknown`
/// (bitwise on floats/bools/strings is nonsense).
///
/// `Quantity` operands strip their unit annotation here: bit-twiddling on
/// a unit-annotated raw value carries no physical interpretation, so the
/// caller is implicitly working at the raw layer (typical for codec
/// flag-bit extraction). Two `Quantity` operands with **different** units
/// still collapse to `Unknown` so the post-pass can flag the mismatch.
pub fn join_int(left: InferredType, right: InferredType) -> InferredType {
    use InferredType::*;
    // Unit mismatch in bitwise context surfaces the same way as in
    // arith — `Unknown`, with the post-pass producing the diagnostic.
    if let (Quantity { unit: u1, .. }, Quantity { unit: u2, .. }) = (left, right) {
        if u1 != u2 {
            return Unknown;
        }
    }
    // Strip Quantity wrappers so the underlying int joins reach the
    // ordinary `Int` paths below. Bitwise ops carry no unit semantics.
    let left = left.strip_quantity();
    let right = right.strip_quantity();

    match (left, right) {
        (Unknown, _) | (_, Unknown) => Unknown,

        (UntypedInt, UntypedInt) => UntypedInt,

        (UntypedInt, Int { signed, bits }) | (Int { signed, bits }, UntypedInt) => {
            Int { signed, bits }
        }

        (
            Int {
                signed: s1,
                bits: b1,
            },
            Int {
                signed: s2,
                bits: b2,
            },
        ) => Int {
            signed: s1 || s2,
            bits: b1.max(b2),
        },

        _ => Unknown,
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Function signatures and type context
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// An imported `sce:kind="enum"` document as an expression can name it:
/// `<alias>.<variant>`.
#[derive(Debug, Clone, Copy)]
pub struct EnumScope<'a> {
    /// Declared variant names, in the enum document's own spelling — the
    /// spelling an expression writes.
    pub variants: &'a [String],
    /// This backend's qualified type for the enum.
    pub qualified_type: &'a str,
    /// The enum document's own name; `enum_naming` derives each variant's
    /// backend identifier from it.
    pub source_name: &'a str,
    /// The integer the enum is carried as (`sce:underlying-type`): what
    /// `<alias>.toNumber(value)` answers and `<alias>.fromNumber(number)` takes
    /// ([`ENUM_TO_NUMBER`], [`ENUM_FROM_NUMBER`]). `Unknown` where the context
    /// was built without it.
    pub carrier: InferredType,
    /// The function `<alias>.toNumber(value)` is lowered to on this backend,
    /// called with the value: it answers the number the value's variant declares.
    pub to_number: &'a str,
    /// The function `<alias>.fromNumber(number)` is lowered to on this backend,
    /// called with the number: it answers the variant that declares the number,
    /// or that none does, in the shape the backend's wrapper turns into a
    /// failure ([`crate::forge::expr`]'s conversion lowering).
    pub from_number: &'a str,
    /// The enum declares `sce:strict-variants="false"`: every number of its
    /// carrier is a value of it, so `fromNumber` cannot fail and answers the
    /// value itself.
    pub open: bool,
    /// The enum is the one a rounding of a decimal takes its mode from,
    /// `sce:std/decimal/rounding.scxml` (docs/adr/0162, D4;
    /// [`crate::forge::expr::decimal::names_roundings`]).
    pub names_roundings: bool,
}

/// The conversion every imported enum carries from a value to the number its
/// variant declares: `<alias>.toNumber(value)`, a value of the enum's carrier.
pub const ENUM_TO_NUMBER: &str = "toNumber";

/// The conversion every imported enum carries from a number to the variant that
/// declares it: `<alias>.fromNumber(number)`. A number no variant of a closed enum
/// declares fails `out-of-range`, as a delivery that names no variant is refused,
/// so the call is `may-fail` (SCE_FORGE.md §3.4.1); an open enum holds every
/// number of its carrier, and its call cannot fail.
pub const ENUM_FROM_NUMBER: &str = "fromNumber";

impl EnumScope<'_> {
    /// The signature of the conversion `method` of this enum, when it is one
    /// ([`ENUM_TO_NUMBER`], [`ENUM_FROM_NUMBER`]). A value of an enum is typed
    /// `Unknown` (its kind is held by [`crate::forge::static_enum`]), so the one
    /// parameter of `toNumber` and the return of `fromNumber` are.
    pub fn conversion(&self, method: &str) -> Option<FuncSig> {
        match method {
            ENUM_TO_NUMBER => Some(FuncSig::new(vec![InferredType::Unknown], self.carrier)),
            ENUM_FROM_NUMBER => Some(FuncSig {
                may_fail: !self.open,
                ..FuncSig::new(vec![self.carrier], InferredType::Unknown)
            }),
            _ => None,
        }
    }
}

/// The union a parameter of an imported algorithm takes whole (docs/adr/0092,
/// "Decided while handing a union from one algorithm to another"): the identity
/// of the union's document, which the union an argument names is held to, as a
/// record is held to its schema's document (SCE_FORGE.md §4.12), and the
/// document's name, which a refusal names. A union is typed `Unknown` in the
/// expression pipeline, so which union a parameter takes is said here, beside
/// the parameter's type ([`FuncSig::unions`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionParam {
    pub identity: String,
    pub document: String,
}

/// A list an imported algorithm takes as a parameter or returns, as its own
/// document declares it (docs/adr/0086, section 1): the type of its element,
/// every bound inside it stated, the bound of a returned list, and the scope
/// the callee names the records, enums and unions of its element in. A list is
/// typed by no operand type in the expression pipeline, so which list a slot
/// takes is said here, beside the slot's type ([`FuncSig::lists`]).
///
/// A parameter is a view of its argument (SCE_FORGE.md §4.12) and states the
/// most elements it takes ([`Self::taken`], docs/adr/0169, D2.4): a list lent
/// to it is held to that bound and to its element by the relation "fits"
/// (docs/adr/0086, section 5.1), each record, enum and union of the argument
/// read in the caller's scope and each of the slot in this one. A returned list holds its `returns-max-size`, which
/// the list local that takes it whole holds it to, element and bound.
#[derive(Debug, Clone)]
pub struct ListParam {
    /// The type of one element, every bound in it stated.
    pub elem: ValueType,
    /// The most elements a returned list holds; `None` for a parameter, a view
    /// of whatever list it is lent.
    pub returned: Option<crate::forge::value_type::Bound>,
    /// The most elements a parameter takes, the bound it states
    /// (docs/adr/0169, D2.4), which the list lent to it is held to; `None`
    /// for a return.
    pub taken: Option<crate::forge::value_type::Bound>,
    /// The type as the callee's document spells it, the bound of a returned
    /// list included, which a refusal names.
    pub written: String,
    /// The scope the callee's document names the types of [`Self::elem`] in.
    pub scope: crate::forge::value_type::TypeScope,
}

impl ListParam {
    /// The type of the list a call returns, its bound stated; `None` for a
    /// parameter, which holds no bound of its own.
    pub fn returned_type(&self) -> Option<ValueType> {
        Some(ValueType::List {
            elem: Box::new(self.elem.clone()),
            max: self.returned.clone()?,
        })
    }
}

/// A list an algorithm's body holds ([`TypeCtx::held_lists`]): the type of
/// its element and the most elements it holds.
#[derive(Debug, Clone)]
pub struct HeldList {
    /// The type of one element, every bound in it stated.
    pub elem: ValueType,
    /// The most elements the place holds: the bound its type states, or the
    /// one its parameter states (docs/adr/0169, D2.4); `None` where neither
    /// is stated.
    pub max: Option<crate::forge::value_type::Bound>,
}

/// Signature of a function that may appear in a SCXML expression as
/// `callee(args...)`. Used to type `Call` nodes where the callee is a
/// cross-file import or a built-in intrinsic.
#[derive(Debug, Clone)]
pub struct FuncSig {
    /// Parameter types, in positional order.
    pub params: Vec<InferredType>,
    /// Return type.
    pub ret: InferredType,
    /// Why no expression may call this function whatever its arguments —
    /// `None` for every callable one. Set for an imported algorithm whose
    /// signature takes or returns a `list<T>` (the text names the slot,
    /// e.g. "returns `list<int64>`") where the caller is handed no such slot
    /// (SCE_FORGE.md §4.12, "Where a list crosses"). Built by
    /// [`FuncSig::host_only`].
    ///
    /// ⚠ `params` and `ret` are empty then and say nothing. The refusal
    /// comes from this reason, never from an arity or kind check against a
    /// signature nobody declared, and never from an `Unknown` that reads as
    /// "not judged".
    pub host_only: Option<String>,
    /// The function declares `may-fail` (SCE_FORGE.md §3.4.1): a call hands
    /// its caller a failure in place of a value. Only a `may-fail`
    /// algorithm's body receives one ([`TypeCtx::receives_failures`]); a
    /// call anywhere else is refused, since nothing there could pass the
    /// failure on.
    pub may_fail: bool,
    /// How the call's value is read from what the function answers
    /// ([`CallReading`]): the answer itself for every function but a validator's
    /// check and a lookup whose miss is an error, which a `sce-static` statechart
    /// calls.
    pub reading: CallReading,
    /// The storage the caller holds for the call, handed after the arguments it is
    /// written with, as the backend spells a pointer to it (docs/adr/0082): the
    /// member of a C11 machine's `scratch` a call of an algorithm writes its list
    /// into, or copies the machine's records into before it is called
    /// ([`CallStorage`]). `None` for a call that is handed none, which is every
    /// call but those.
    pub storage: Option<CallStorage>,
    /// The most bytes of the text or byte string the function returns, the
    /// present value's for an optional one, where its signature states the
    /// bound: an algorithm's `string[N]` or `bytes[N]` return, a helper's
    /// `returns-max-size`. What [`crate::forge::text_bound`] bounds a call by
    /// (docs/adr/0086, section 8.6 (c)); `None` for a return of no length and
    /// for one whose bound nothing states, which leaves the call unbounded.
    pub ret_bound: Option<u64>,
    /// The union each parameter takes whole, by position, `None` at a parameter
    /// that takes none: an imported algorithm's parameter of `union:<alias>`
    /// ([`UnionParam`]). Its argument is the name of a union the caller holds of
    /// the same document, judged and spelled where the call is lowered
    /// ([`crate::forge::expr`]). Empty for a function that takes no union.
    pub unions: Vec<Option<UnionParam>>,
    /// The list each parameter takes, by position, `None` at a parameter that
    /// takes none: an imported algorithm's parameter of `list<T>`
    /// ([`ListParam`]). Its argument is the name of a list the caller holds, or
    /// the list field of a record it holds, judged and spelled where the call
    /// is lowered ([`crate::forge::expr`]). Empty for a function that takes no
    /// list.
    pub lists: Vec<Option<ListParam>>,
    /// The bound each parameter states of the text or byte string it takes, by
    /// position, `None` at a parameter that states none: an imported
    /// algorithm's `<sce:param type="bytes[N]">` (docs/adr/0192, D3). Each
    /// argument of a call is held to it where the call is judged
    /// ([`crate::forge::expr`]). Empty for a function none of whose
    /// parameters states one.
    pub bounds: Vec<Option<crate::forge::value_type::Bound>>,
    /// Which parameters take, and whether the return is, a regular expression
    /// supplied at run time (docs/adr/0149, D3): an argument of one is one by
    /// the rule of [`crate::forge::regexp_value`], judged where the call is
    /// ([`crate::forge::expr`]), and a call of a function that returns one
    /// stands where one is held. None for a function that is no algorithm.
    pub regexps: crate::forge::regexp_value::RegexpSlots,
}

/// How the value of a call is read from what the called function answers, where
/// the two differ (docs/adr/0048). The expression layer reads the call so
/// (`crate::forge::expr`'s `lower_call_readings`) before the callee is renamed to
/// the function a backend calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallReading {
    /// The function answers the value.
    #[default]
    Value,
    /// The function answers the value or that it found none, in the backend's own
    /// optional shape: a lookup whose miss is an error. The call may fail
    /// ([`FuncSig::may_fail`]), and a miss is its `out-of-range` failure, read
    /// through the runtime's `found` as the variant an enum's number declares is.
    Found,
    /// The function answers a validation result, whose `valid` is the value: one
    /// check by a validator built for the call.
    Validity,
    /// The function is an algorithm that returns a list, which a statechart takes
    /// whole. On the backends whose algorithms write the list into a destination
    /// their caller holds, Rust and C11 (docs/adr/0082), the call hands one in and
    /// its value is that destination; on the others it answers the list.
    IntoDestination,
    /// The function is a C11 statechart's adapter of an algorithm that answers a
    /// value (docs/adr/0175, D11), which answers the machine as an algorithm
    /// answers its caller: one that may fail is handed the statement's failure
    /// record after every other argument and records its failure there, and one
    /// whose storage names a destination ([`CallStorage::destination`]) writes the
    /// record, the optional record or the union it answers there and answers its
    /// address, which the call's value is read through.
    Adapted,
}

impl FuncSig {
    /// The signature of a function any expression may call, that returns a
    /// value rather than a failure.
    pub fn new(params: Vec<InferredType>, ret: InferredType) -> Self {
        Self {
            params,
            ret,
            host_only: None,
            may_fail: false,
            reading: CallReading::Value,
            storage: None,
            ret_bound: None,
            unions: Vec::new(),
            lists: Vec::new(),
            bounds: Vec::new(),
            regexps: crate::forge::regexp_value::RegexpSlots::default(),
        }
    }

    /// The signature of a function only a host may call, and why.
    pub fn host_only(reason: impl Into<String>) -> Self {
        Self {
            host_only: Some(reason.into()),
            ..Self::new(Vec::new(), InferredType::Unknown)
        }
    }
}

/// What a caller holds for a call and hands it after the arguments it is
/// written with, each address as the backend spells a pointer to it
/// (docs/adr/0082, [`FuncSig::storage`]): the storage of an algorithm's own
/// maps (docs/adr/0108, D4 "Storage"), the destination it writes what it
/// returns into, the working lists it builds beside it (docs/adr/0082, section
/// 7), or an adapter's storage, in the order the callee takes them. The
/// destination is named apart, since a call that takes a byte string back reads
/// it from there and from no other address it hands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallStorage {
    /// Every address handed, in the order the callee's parameters take them.
    pub handed: Vec<String>,
    /// The one of them the callee writes what it returns into, `None` for
    /// storage that holds no destination.
    pub destination: Option<String>,
}

impl CallStorage {
    /// One address handed, which holds no destination.
    pub fn handed(address: String) -> Self {
        Self {
            handed: vec![address],
            destination: None,
        }
    }

    /// The destination the callee writes what it returns into, handed alone.
    pub fn destination(address: String) -> Self {
        Self {
            handed: vec![address.clone()],
            destination: Some(address),
        }
    }

    /// This storage with `address` handed after every address it hands.
    pub fn followed_by(mut self, address: String) -> Self {
        self.handed.push(address);
        self
    }

    /// This storage with `address` handed before every address it hands.
    pub fn preceded_by(mut self, address: String) -> Self {
        self.handed.insert(0, address);
        self
    }
}

/// The call a read of a transform's output is ([`TypeCtx::output_calls`]):
/// the output's own function, handed the parameters the reading function was
/// handed. Every output function of a transform takes the same parameters, so
/// the reader forwards its own unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputCall {
    /// The function, as the target spells it.
    pub function: String,
    /// The parameters handed on, in order, as the target spells each.
    pub args: Vec<String>,
}

/// The buffer a C11 machine holds for the joins of strings its statements
/// write (docs/adr/0175, D11), handed out as the joins are lowered: each join
/// takes the part of it its operands' bounds size, after every part the
/// statement it stands in took before it, so the joins one statement holds at
/// once never share a byte. A statement reads its joins before the next one
/// runs, so each statement takes the buffer from its start again
/// ([`Self::open_statement`]), and the buffer is as long as the most any one
/// statement takes ([`Self::held`]).
#[derive(Debug, Default)]
pub struct JoinBuffers {
    /// The bytes the statement being lowered has taken.
    taken: std::cell::Cell<usize>,
    /// The most bytes any statement took.
    held: std::cell::Cell<usize>,
}

impl JoinBuffers {
    /// Opens the statement whose joins are lowered next.
    pub fn open_statement(&self) {
        self.taken.set(0);
    }

    /// The offset of a part of `capacity` bytes, the next the statement has
    /// not taken.
    pub fn take(&self, capacity: usize) -> usize {
        let at = self.taken.get();
        let end = at + capacity;
        self.taken.set(end);
        self.held.set(self.held.get().max(end));
        at
    }

    /// The bytes the buffer holds: the most any statement took, 0 where no
    /// join was written into it.
    pub fn held(&self) -> usize {
        self.held.get()
    }
}

/// Type context for expression inference. Built by the generator from a
/// kind model (transform/condition/validator/procedure/etc.) and passed
/// into `expr::transpile_typed` at every call site.
///
/// The context has two namespaces:
/// * `vars` — identifier → type. Populated from the kind's input/internal/
///   output fields. For stateful imports, member-access paths like
///   `alias_.field` are also folded in as pre-composed keys (e.g., `alias_`
///   is a member whose fields appear via property access; see the per-kind
///   builders in `forge::type_ctx`).
/// * `funcs` — function name → signature. Populated from cross-file import
///   aliases for stateless kinds (Transform, Condition, Lookup).
#[derive(Debug, Clone, Default)]
pub struct TypeCtx<'a> {
    pub vars: BTreeMap<&'a str, InferredType>,
    pub funcs: BTreeMap<&'a str, FuncSig>,
    /// Per-identifier element type for indexable containers — populated
    /// by RFC §synth-5-A `<sce:const name=… type="array<elem, N>">` so that
    /// `CRC16_TABLE[idx]` can be inferred as `elem` instead of falling
    /// through to `Unknown`. Without this, Kotlin's narrow-unsigned
    /// arithmetic widening cannot insert `.toInt()` at the index access
    /// (the index node has no parent-type signal otherwise).
    pub array_elems: BTreeMap<&'a str, InferredType>,
    /// Wildcard-keyexpr Str-argument projection: when `true`, [`infer_types`] projects a
    /// `Str` argument that flows into a `bytes` function parameter into a
    /// borrowed `bytes` view (an [`ExprKind::BytesView`] node), so a
    /// bounded-string element field (`entry.pattern`) lowers to each
    /// backend's byte-view idiom at the call site. Set
    /// only by the algorithm renderer — the projection's per-backend emit
    /// assumes the algorithm-kind string representation (a codec
    /// `&str` / `std::string` / `char[N]+_len` field), so leaving it
    /// `false` everywhere else keeps codec / procedure expression
    /// inference byte-identical to pre-W-project. A text the body reads at an
    /// index is projected the same way, so `text[i]` is the byte at `i` of
    /// its UTF-8 (docs/adr/0187, D1), on the lanes
    /// [`crate::forge::codegen_matrix::ALGORITHM_TEXT_BYTE_READ_BACKENDS`] lists.
    ///
    /// [`ExprKind::BytesView`]: crate::forge::expr::ExprKind::BytesView
    /// [`infer_types`]: crate::forge::expr::infer_types
    pub project_str_args_as_bytes_view: bool,
    /// Whether the expression sits where a failure can be handed on — the
    /// body of an algorithm that declares `may-fail` (SCE_FORGE.md §3.4.1),
    /// set by the algorithm renderer and nowhere else. There every integer
    /// `+ - * / %` and unary `-` is emitted checked (an
    /// [`ExprKind::Checked`] node), and a call to a `may-fail` function
    /// passes its failure on; everywhere else such a call is refused.
    ///
    /// [`ExprKind::Checked`]: crate::forge::expr::ExprKind::Checked
    pub receives_failures: bool,
    /// Whether the expression sits in the body of an algorithm that does not
    /// declare `may-fail`, whose integer operations and index reads the
    /// interval analysis proved never fail (SCE_FORGE.md §3.4.1, "Enforced"),
    /// set by the algorithm renderer and nowhere else. There the Rust emitter
    /// prints each such operation through the forge runtime's
    /// `algorithm::proven` rather than as its operator or index
    /// ([`prove_integer_operations`]); every other backend prints the
    /// operator.
    ///
    /// [`prove_integer_operations`]: crate::forge::expr::prove_integer_operations
    pub integers_proven: bool,
    /// Whether the expression sits in the body of an algorithm evaluated at
    /// build (`<sce:signature evaluated-at-build="true">`, docs/adr/0231), set
    /// by the algorithm renderer for the Rust backend and nowhere else. There the
    /// Rust emitter writes the expression as the body of a `const fn`: what a
    /// constant cannot evaluate is refused by name, two values of an enum are
    /// compared by their carrier values, and a failure is handed on by the
    /// `match` `?` stands for.
    pub evaluated_at_build: bool,
    /// Whether an integer operation of an expression that receives failures
    /// ([`Self::receives_failures`]) is checked only where it can fail when
    /// every value it reads holds any value of its declared type
    /// (docs/adr/0133): a `sce-static` statechart's expression, whose
    /// variables and payload fields hold exactly that, set with
    /// `receives_failures` by the scope it is typed in and nowhere else. An
    /// operation proven so records no failure: Rust prints it through the forge
    /// runtime's `algorithm::proven` and every other backend prints its
    /// operator ([`discharge_proven_arithmetic`]). The body of an algorithm
    /// that declares `may-fail` leaves it off: what the analysis of the whole
    /// body proved is read there instead ([`Self::proven_in_body`]).
    ///
    /// [`discharge_proven_arithmetic`]: crate::forge::expr::discharge_proven_arithmetic
    pub proves_operations: bool,
    /// What the interval analysis proved of each shift's count in the body of
    /// an algorithm ([`ShiftCounts`]), set by the algorithm renderer and empty
    /// everywhere else. A shift it holds is printed as the language's own
    /// operator where the count is proven below the width, as the total shift
    /// where it is proven at least 0, and, in a `may-fail` body, checked where
    /// it is proven neither (SCE_FORGE.md §3.4.1, "The width of a shift"); a
    /// shift it does not hold is judged by its count's type and spelling alone.
    pub shift_counts: ShiftCounts,
    /// What the interval analysis proved of the integer operations, index
    /// reads and narrowing stores of the body of an algorithm that declares
    /// `may-fail`, by the expression each is written in, set by the algorithm
    /// renderer and empty everywhere else. Where failures are received
    /// ([`Self::receives_failures`]) an operation it proves is discharged at
    /// build and keeps the form it has in a body that declares no failure,
    /// and only one it does not prove is checked when it runs (SCE_FORGE.md
    /// §3.4.1).
    pub proven_in_body: crate::forge::int_ranges::ProvenInBody,
    /// The locals of the body of an algorithm the Rust backend renders that
    /// hold the length of a sequence parameter and are never written again,
    /// each to the parameter whose length it holds (`<sce:var name="n"
    /// init="len(k)"/>`), set by the algorithm renderer and empty everywhere
    /// else. A comparison Rust writes in `usize` reads such a local as the
    /// length itself (docs/adr/0219, D7), the comparison the bounds test of a
    /// read of the sequence makes.
    pub length_locals: std::collections::BTreeMap<String, String>,
    /// Whether `len(x)` is a `uint32` here rather than an untyped integer that
    /// takes the width of what it meets. Set for a `sce-static` statechart,
    /// whose accepted subset says a length is a `uint32` (docs/SCE_ACCEPTED_SUBSET.md
    /// §2.15): `len(picked) - 1` is then a checked unsigned subtraction that
    /// fails on an empty list on every backend, where an untyped one is
    /// computed in each host's own length type (`usize`, `Int`, `size_t`) and
    /// wraps, panics or refuses to compile as that host does.
    pub lengths_are_uint32: bool,
    /// Whether an integer expression of this context may be a value an
    /// ECMAScript Number cannot hold — the body of an algorithm lowered for the
    /// Interpreter, where it is computed exactly as a BigInt
    /// (`forge::static_js_algorithm`). `false` everywhere else, and
    /// there a 64-bit integer expression leaves through the library's `out`,
    /// which refuses a value the Interpreter's data model would lose without a
    /// word. Read by the ECMAScript emitter only.
    pub exact_integers: bool,
    /// Whether a call to a name this context does not carry is an ERROR.
    ///
    /// ⚠ OFF by default, and the default is the interesting half. A statechart
    /// guard may legitimately call something the host provides —
    /// `computeKey(seed, 0x01)`, `securityResponse.decode(_event.data)` — and
    /// those expressions are emitted verbatim on purpose, so a check that
    /// refused an unregistered callee everywhere would reject them. Three
    /// tests assert exactly that passthrough and they are right to.
    ///
    /// A FORGE KIND is the opposite case: its expression may reach only its
    /// own inputs, the builtins, and what its imports and `<sce:helper>`
    /// declarations registered — there is no host to supply a `round`. So the
    /// per-kind builders in [`crate::forge::type_ctx`] turn this on and
    /// nothing else does. Measured 2026-09-17: without it, both
    /// `expr="round(v)"` and `expr="totallyMadeUpFn(v)"` generated with exit 0
    /// and emitted C++ that did not compile.
    pub reject_unknown_callees: bool,
    /// Whether a free identifier this context does not carry is an ERROR —
    /// the value-position twin of [`reject_unknown_callees`](Self::reject_unknown_callees).
    ///
    /// ⚠ The callee check left the far more common mistake open: a
    /// misspelled OPERAND. Measured 2026-09-21, `expr="conut + 1"` beside
    /// `<data id="count">` generated with exit 0 on all six backends, and
    /// the emitted code named an identifier nothing bound — a compile error
    /// in five backends and, in Python, a `NameError` the first time the
    /// line runs. Off by default for the same reason the callee check is:
    /// a statechart guard reads what the host provides.
    pub reject_unknown_identifiers: bool,
    /// Every enum this document imports, keyed by its alias — the only
    /// names an `<alias>.<variant>` reference may use.
    ///
    /// ⚠ Carried HERE so the one pass that reads an expression's names is
    /// also the one that knows which variants exist. Before, a transform
    /// resolved a declared variant through a rename table built beside
    /// the renderer, and an undeclared one fell through that table to a
    /// verbatim emit: `Mode.RUN` against an enum that declares `RUN_BATCH`
    /// generated with exit 0. Every other kind had no table at all.
    pub enums: BTreeMap<&'a str, EnumScope<'a>>,
    /// RFC c7-wildcard W-project (§8 Smell A fix): qualified member path
    /// (`"entry.pattern"`) → its **length sibling member name**
    /// (`"pattern_len"`). Populated by the algorithm renderer from the
    /// element-type codec's `length_field` SSOT (or the auto `<field>_len`
    /// for a tail/fixed `bytes` field). The `BytesView` projection consults
    /// this so the C11 borrowed view references the actual length member
    /// instead of guessing `<field>_len`. Empty for every other kind and
    /// for algorithms with no byte-addressable element field.
    pub member_len_fields: BTreeMap<&'a str, &'a str>,
    /// The places a target holds as an array and the length beside it and reads
    /// as the view of the two, keyed by the path an expression names the place by
    /// (`_event.data.frame`): the pointer's spelling and the length's. A C11
    /// payload's byte string is one (`forge::static_lowering`'s
    /// `payload_bytes_view`). The expression layer reads each as the typed view
    /// of the two (`forge::expr`'s `lower_byte_views`), so an emitter tells by
    /// the node that the value is a view already. Empty for every target whose
    /// payload holds a byte string as a value.
    pub byte_views: BTreeMap<String, (String, String)>,
    /// Every name whose members an expression may read — a stateful
    /// import's alias, a procedure's `_event`, an algorithm's item over a
    /// bounded collection — and whether its members are known. Each is also
    /// in `vars`, typed `Unknown`.
    ///
    /// ⚠ The map is the POSITIVE half on purpose. Every other name a forge
    /// kind declares — a field, a parameter, a const, a local, a byte item —
    /// is a value, and a value has no members; `len(x)` is how an expression
    /// asks one for its length. Before this set, `x.foo` on a `uint8` input
    /// generated with exit 0 on all six backends (measured 2026-09-21), and
    /// the emitted `x.foo` named nothing in any of them.
    ///
    /// ⚠⚠ A record's members were once "other passes' business", and no
    /// pass minded it: the cross-kind validator walked algorithms only, where
    /// an import's alias is not a value at all, so `frame.msgIdd` in a
    /// procedure generated with exit 0 (measured 2026-09-21). A
    /// [`RecordShape::Closed`] record's members are exactly its registered
    /// `"<record>.<member>"` fields and methods, and anything else is refused.
    pub records: BTreeMap<&'a str, RecordShape>,
    /// A transform's cells: the field `previous(<field>)` names → the
    /// parameter that read lowers to (`forge::previous_value::Cell`).
    ///
    /// ⚠ Empty everywhere but a transform whose outputs read through
    /// `previous()`, and emptiness is what keeps every other context's
    /// `previous(…)` exactly what it was: a call of a name the context does
    /// not carry.
    pub previous_cells: BTreeMap<&'a str, &'a str>,
    /// A transform's outputs the expression may read, each with the call of
    /// its own function that a read of it is (`forge::transform_dep_check`
    /// refuses the cycle such a call could not serve).
    ///
    /// Empty everywhere but a transform with more than one output, and
    /// emptiness is what keeps every other context's names exactly what they
    /// were. A read is lowered to the call as a call node, not as a rename's
    /// fragment, so an emitter reads it as a value a call makes and not as a
    /// place that stands where it is read.
    pub output_calls: BTreeMap<&'a str, OutputCall>,
    /// The bound, in UTF-8 bytes, of each string variable the data model
    /// declares one for (`sce:capacity`, docs/SCE_ACCEPTED_SUBSET.md §2.15) —
    /// what a value that joins strings is sized from where the target holds a
    /// string in storage of its own and not in a growing one (C11).
    ///
    /// ⚠ Empty everywhere but a `sce-static` statechart, and emptiness is what
    /// keeps every other context's string concatenation exactly what it was: a
    /// name with no bound here has a size nothing declares.
    pub string_capacities: BTreeMap<&'a str, usize>,
    /// The most each parameter of an algorithm holds where it states a bound
    /// of a number (docs/adr/0192, D3; docs/adr/0169, D2.4): the bytes of a
    /// text or a byte string, what the bound of a value read from it is
    /// ([`crate::forge::text_bound`]), and the elements or entries of a list,
    /// a map or a set, what an argument it is lent as is held to. So does each
    /// local of a text, or of an optional text or byte string, whose bound
    /// every value stored in it is held to
    /// ([`crate::forge::int_ranges::HeldStores`]), and each element of a
    /// parameter's list of texts, at `<list>[]`. An optional value is held
    /// under its own name, and its bound is its present value's. The bound is
    /// kept as the type states it, with the name a build moves it by where one
    /// carries it (`[name=N]`, docs/adr/0050), which a refusal of an argument
    /// it lends names. Empty everywhere but an algorithm's body.
    pub stated_lengths: BTreeMap<&'a str, crate::forge::value_type::Bound>,
    /// Each parameter and local of an algorithm that holds a regular
    /// expression supplied at run time (docs/adr/0149, D3), by its name: what
    /// [`crate::forge::regexp_value`] reads a name as a value of the type by,
    /// and [`crate::forge::text_bound`] a local's bound. A place of
    /// [`TypeCtx::values`], a statechart's variable among them, is read by its
    /// declared type and stands in no entry here. Empty everywhere but an
    /// algorithm's body.
    pub regexps: BTreeMap<&'a str, crate::forge::regexp_value::RegexpName>,
    /// Where a join of strings is written, into a part of the buffer the
    /// machine holds for joins sized from the bounds of its operands
    /// ([`TypeCtx::string_capacities`], [`JoinBuffers`]) — present where the
    /// text is read in the statement that computes it, as a `sce-static`
    /// statechart's are (a delay, an event name, an id, a request's source),
    /// and `None` where a string can be returned or kept, since a part of the
    /// buffer is taken again by the next statement.
    pub join_buffers: Option<&'a JoinBuffers>,
    /// Whether a text that lands where a byte string is held stands there as
    /// the byte string of its UTF-8 (SCE_FORGE.md §3.4, "Typing convention"),
    /// as a `sce-static` statechart's does: a variable, a record's field or an
    /// element written from a text holds its bytes, each held to the bound of
    /// its place. False everywhere else, where only a literal of printable ASCII
    /// stands for bytes and any other text is refused by name
    /// ([`crate::forge::expr`]'s `land_strings_in_bytes_slot`).
    pub texts_stand_as_bytes: bool,
    /// Whether two places declared of one type may be of two types in the target's
    /// language, as those of a C++ machine are whose deployment lets some place of it
    /// grow and holds every other in the machine itself (docs/adr/0086, section
    /// 16.12). False everywhere else, where a declared type is held in one.
    pub places_in_two_storages: bool,
    /// Whether an operation on 32-bit reals is rounded to binary32 where it is
    /// made, by the target that holds a real in a double — Python and the
    /// Interpreter's ECMAScript, whose `float` and `Number` are binary64. True
    /// by default, for every kind: a document declares its reals' widths and
    /// every engine must give it one answer (SCE_FORGE.md, "Single-precision
    /// reals"). The pass acts only where a 32-bit real is an operand or the
    /// place a value lands, and only for those two targets, so a document with
    /// none, and every other target, is written as it always was. False is the
    /// opt-out for a test that wants the language's own arithmetic.
    pub rounds_to_single: bool,
    /// The `"<record>.<field>"` path of every `string` field of an algorithm's
    /// records (SCE_FORGE.md §4.12). Each is also in `vars`, typed as the
    /// string it is, but the text lives in a buffer of the schema's bound and
    /// not in a value of the language's own string type, so only the two reads
    /// a backend lowers alike are admitted: the whole value copied into
    /// another record's string field, and an operand of `==` / `!=`
    /// (`crate::forge::expr::reject_record_text_misuse`).
    ///
    /// ⚠ Empty everywhere but an algorithm whose records hold text, which is
    /// what keeps every other context's string exactly what it was.
    pub record_text: std::collections::BTreeSet<&'a str>,
    /// The bounds the document names (`sce:limit`), each with the number the build
    /// resolved it to ([`crate::forge::type_ctx::BuildLimit`]): what
    /// `_x.limits.<name>` reads, the integer the build gave the name, written into
    /// the expression where it is read (docs/adr/0050).
    ///
    /// ⚠ Read only where the scope is closed (a `sce-static` statechart, an
    /// algorithm): there a read of a name this does not hold is refused naming the
    /// ones it does; anywhere else the expression is left as it was written.
    pub limits: BTreeMap<&'a str, crate::forge::type_ctx::BuildLimit>,
    /// How each argument of a call of the function a key names, and its value, cross
    /// between the caller and the function, where the two hold it apart
    /// ([`CallCrossing`]): a `sce-static` statechart's call of a transform, condition,
    /// lookup or validator (docs/adr/0051).
    ///
    /// ⚠ Empty everywhere but a lowered `sce-static` statechart, and emptiness is
    /// what keeps every other call exactly what it was.
    pub crossings: BTreeMap<&'a str, CallCrossing<'a>>,
    /// The subjects proven present where the expression is read
    /// ([`crate::forge::narrowing`], docs/adr/0055): `x.value` reads an
    /// optional `x` only where `x` is one of them. Empty wherever no walker of
    /// a body has proven one, so a read there is refused.
    pub proven: crate::forge::narrowing::Facts,
    /// The searches of a map an algorithm made once before the statement the
    /// expression is read in (docs/adr/0161, D1), each to the local that holds
    /// what it found: a read of `has(m, k)`, `m[k]` or `m[k].field` that is
    /// one of them reads through that local instead of searching again. Empty
    /// wherever no lane keeps a search, so every read searches as it did.
    pub found: std::collections::BTreeMap<crate::forge::map_searches::Search, String>,
    /// Each name that holds a value of the one value type (docs/adr/0086,
    /// section 6.2) — a `sce-static` statechart's variable, the payload of the
    /// event a transition is on (`_event.data`), the item of a `<foreach>` — with
    /// that value's place. Every path read from one, a field, an element or the
    /// present value of an optional one at any depth, is typed by walking its
    /// type ([`TypeCtx::value_of`]), and by nothing else.
    ///
    /// ⚠ Empty everywhere but a `sce-static` statechart, and emptiness is what
    /// keeps every other context's member and index reads exactly what they
    /// were: a path no name here starts is typed by `vars` alone.
    pub values: BTreeMap<&'a str, crate::forge::value_path::Place>,
    /// The scope the records of [`TypeCtx::values`] are read in, the
    /// statechart's own ([`crate::forge::value_path::statechart_scope`]).
    pub value_scope: Option<&'a crate::forge::value_type::TypeScope>,
    /// Each list an algorithm's body holds, by the place it is read at, with
    /// the type of its element in the scope of [`TypeCtx::list_scope`] and the
    /// most elements it holds: a list parameter, a list local and the list
    /// field of a record parameter (`<record>.<field>`). What an argument
    /// handed to an imported algorithm's list parameter is held to
    /// ([`FuncSig::lists`]): its element, and the bound the parameter states
    /// (docs/adr/0169, D2.4).
    ///
    /// Empty everywhere but an algorithm's body.
    pub held_lists: BTreeMap<&'a str, HeldList>,
    /// The scope the types of [`TypeCtx::held_lists`] name their records, enums
    /// and unions in: the algorithm's own imports. `None` wherever
    /// [`TypeCtx::held_lists`] is empty.
    pub list_scope: Option<&'a crate::forge::value_type::TypeScope>,
    /// Each record an algorithm's body holds, by its name: a record parameter
    /// or local, an optional one, the item of a `<sce:foreach>` over a list of
    /// records, and the item of one over a bounded collection, a record of the
    /// collection's element under the collection's alias, with the place its
    /// type declares (`record:<alias>`, `optional<record:<alias>>`), walked in
    /// [`TypeCtx::record_scope`]. What
    /// the bound of a value read from a field of one at any depth is read from
    /// ([`TypeCtx::declared_place`]): the bytes of a text or a byte string,
    /// and the most a list or an optional value holds. A read is still typed by
    /// [`TypeCtx::vars`], so a record here types nothing.
    ///
    /// Empty everywhere but an algorithm's body.
    pub held_records: BTreeMap<&'a str, crate::forge::value_path::Place>,
    /// The scope the places of [`TypeCtx::held_records`] name their records
    /// in: the algorithm's own imports, and the element of each collection a
    /// `<sce:foreach>` walks. `None` wherever
    /// [`TypeCtx::held_records`] is empty.
    pub record_scope: Option<&'a crate::forge::value_type::TypeScope>,
    /// Each list local of [`TypeCtx::held_lists`] the backend lends to another
    /// algorithm's list parameter by a spelling other than the place it reads it
    /// at, by the local's name: Kotlin's `SceListBuf` as the primitive array a
    /// parameter is, C11's list as the view a parameter is, over the items its
    /// caller's storage holds (SCE_FORGE.md section 4.12, "Where a list
    /// crosses"). Written by the backend that renders the body, which spells
    /// the local; empty on every other backend and everywhere but an
    /// algorithm's body.
    pub lent_lists: BTreeMap<String, String>,
    /// Each list of records an algorithm's body reads an element of at an
    /// index (SCE_FORGE.md §4.12): a list parameter and a list local of records,
    /// whose element's fields are typed under `<list>[].<field>`, as a static
    /// statechart's are ([`TypeCtx::reads_elements_of`]), by name, with the
    /// alias of the element's schema ([`TypeCtx::indexed_element_alias`]).
    ///
    /// Empty everywhere but an algorithm's body.
    pub indexed_records: BTreeMap<&'a str, &'a str>,
    /// Each name of [`TypeCtx::values`] that is the item of a `<foreach>` over a
    /// list a place holds, the payload or an enclosing loop's item, rather than
    /// a list variable (docs/adr/0086, section 6.1): a part of a composed value,
    /// whose texts are held where the composed value holds them, as every place
    /// below the payload of an event whose schema holds a composition is.
    ///
    /// ⚠ Empty everywhere but the body of such a loop, and emptiness is what
    /// keeps every other name's reads exactly what they were.
    pub place_items: std::collections::BTreeSet<&'a str>,
    /// Each union an algorithm holds a value of (docs/adr/0092, Landing order
    /// step 5), by the alias the algorithm imports it under, with the type the
    /// union's own unit declares as the target spells it. A place of one of
    /// these unions holds the unit's type, not a machine's, and a read of its
    /// member is spelled on that type
    /// ([`crate::forge::composed_lowering::rust_unit_union_read`]).
    ///
    /// ⚠ Empty everywhere but an algorithm that holds a union, and emptiness is
    /// what keeps a statechart's union reads exactly what they were.
    pub unit_unions: BTreeMap<&'a str, String>,
    /// The parameters a C11 algorithm is lent by a const pointer
    /// (docs/adr/0175, D11): a record, a union and an optional record, by the
    /// names the document gives them. A read of one is spelled through the
    /// pointer, `(*name)`, and one handed on to another algorithm is the
    /// pointer itself.
    ///
    /// ⚠ Empty everywhere but a C11 algorithm that takes one.
    pub c11_lent: std::collections::BTreeSet<String>,
    /// The functions an expression calls that are generated algorithms, by the
    /// names it calls them by, called as their C11 signature takes a call
    /// (docs/adr/0175, D11): a record and an optional record lent by their
    /// address, and a value that may fail written where the call's `_take`
    /// holds it ([`crate::forge::expr`]'s `lower_c11_algorithm_calls`). Read on
    /// C11 alone.
    pub algorithm_callees: std::collections::BTreeSet<String>,
    /// The aliases of the bounded collections an algorithm imports, each a
    /// `<sce:foreach>` source the collection's own walk visits, though no
    /// expression reads the alias as a value ([`TypeCtx::walks`]).
    pub walked_collections: std::collections::BTreeSet<String>,
    /// The pointer a C11 statement writes the whole value of its expression
    /// through, where the expression is, whole, a call of a generated
    /// algorithm that returns a record or an optional record
    /// ([`TypeCtx::algorithm_callees`], docs/adr/0175, D11): the address of
    /// the local the statement declares or assigns, or the algorithm's own
    /// `sce_out_` where it returns the call. Handed to the call after its
    /// arguments, as a destination is.
    ///
    /// ⚠ `None` everywhere but the one statement that writes such a call.
    pub c11_written_to: Option<String>,
    /// The function a read of a map hands the map's lookup with the payload of
    /// the event the transition is on taken whole as a record key
    /// (`has(m, _event.data)`, docs/adr/0108, D3), for a target whose lookup
    /// takes the function that writes the key it is handed
    /// ([`crate::forge::static_lowering::StaticTarget::payload_key_feed`]).
    ///
    /// ⚠ `None` everywhere but a transition of a C11 statechart whose payload
    /// is of the schema of a record a map is keyed by.
    pub payload_key_feed: Option<String>,
    /// How a read of a map an algorithm's body holds is spelled on the lane
    /// that lowers it ([`AlgorithmMapReads`]).
    ///
    /// ⚠ `None` everywhere but the body of an algorithm that holds a map, and
    /// `None` is what keeps every machine's read of a map as it is.
    pub algorithm_maps: Option<AlgorithmMapReads>,
    /// Each record and each enum a map of the statechart holds as its key or
    /// its value in the type the entry's own unit declares (docs/adr/0108, D6
    /// item 4), with that type and the functions an entry crosses by
    /// ([`MapUnits`], asked of the target once per machine by
    /// [`crate::forge::static_lowering::StaticTarget::map_unit`]): what a read
    /// of an entry, or of a field of one, crosses back by.
    ///
    /// ⚠ Empty everywhere but a statechart of a target that holds a map's
    /// entries so, and emptiness is what keeps every other read of a map
    /// exactly what it was, an algorithm's among them, whose map holds the
    /// units' types already.
    pub map_units: MapUnits,
    /// Each name of [`TypeCtx::values`] bound to a record where a map holds
    /// it, in its unit's type ([`MapUnits::records`]): the item or the key of a
    /// `<foreach>` over such a map. A field of one is read where it stands, and
    /// a statement that takes the name whole crosses it into the machine's own
    /// record ([`TypeCtx::unit_held_name`]).
    ///
    /// ⚠ Empty everywhere but the body of such a loop.
    pub unit_held_names: std::collections::BTreeSet<&'a str>,
    /// Each function a call of which is handed a seed for the keys of the map
    /// locals it builds, as its last argument (docs/adr/0108, D8,
    /// [`crate::forge::model::AlgorithmModel::takes_map_seed`]): by its name as
    /// the expression calls it (an imported algorithm's alias, or the name a
    /// rewrite gave a call of it), with the seed as the caller spells it, a
    /// machine's own or one an algorithm draws from a map it holds.
    ///
    /// ⚠ Empty everywhere but a caller of such an algorithm on a lane that
    /// hands one a seed, and emptiness keeps every other call as it was.
    pub seeded_calls: BTreeMap<&'a str, String>,
    /// The range each name holds where it is declared narrower than its type
    /// (docs/adr/0172, D1a): an input of a `sce-static` statechart that declares
    /// `sce:range-min` or `sce:range-max`, the range its host's value lies in.
    /// The interval analysis reads such a name at this range and not at its
    /// type's ([`crate::forge::int_ranges`]). A later declaration of the name
    /// ([`TypeCtx::insert_var`]) is a value of its type alone, and takes the
    /// range away.
    ///
    /// ⚠ Empty everywhere but such a statechart, and emptiness keeps every other
    /// name read at its type's range.
    pub input_ranges: BTreeMap<&'a str, (i128, i128)>,
}

/// How a read of a map or a set an algorithm's body holds (`len`, `has`,
/// `m[k]`, docs/adr/0108, D3, D6 items 1 and 4) is spelled on the lane that
/// lowers it, where it is not spelled as a machine's read of its own map.
#[derive(Debug, Clone)]
pub enum AlgorithmMapReads {
    /// Rust: the path whose functions a read calls, the leaf crate the
    /// algorithm's map type is declared in, as its other bounded types are,
    /// rather than the machine's own (`expr::RUST_MAP_READS`, through the
    /// runtime a machine's crate depends on alone).
    Rust(&'static str),
    /// C11: each map the body reaches by the address of its storage rather
    /// than in a type of its bound, by name, with the C type it holds its
    /// values in, so a read at a key of it names the type of the value it
    /// reads, which no type of the map says.
    C11(BTreeMap<String, String>),
}

impl TypeCtx<'_> {
    /// The path a Rust algorithm's reads of its maps call
    /// ([`AlgorithmMapReads::Rust`]); `None` everywhere else.
    pub fn rust_algorithm_map_reads(&self) -> Option<&'static str> {
        match &self.algorithm_maps {
            Some(AlgorithmMapReads::Rust(path)) => Some(*path),
            Some(AlgorithmMapReads::C11(_)) | None => None,
        }
    }

    /// The C type the values of the map `name` a C11 algorithm reaches by an
    /// address are held in ([`AlgorithmMapReads::C11`]); `None` everywhere
    /// else.
    pub fn c11_algorithm_map_value(&self, name: &str) -> Option<&str> {
        match &self.algorithm_maps {
            Some(AlgorithmMapReads::C11(values)) => values.get(name).map(String::as_str),
            Some(AlgorithmMapReads::Rust(_)) | None => None,
        }
    }
}

/// How a target holds one record or one enum as a map's key or value in the
/// type the entry's own unit declares, rather than in the machine's own type
/// (docs/adr/0108, D6 item 4), and the two functions a value crosses between
/// the two by: the answer of
/// [`crate::forge::static_lowering::StaticTarget::map_unit`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct MapUnit {
    /// The type the unit declares (Rust `<schema>::<Schema>Payload` or the
    /// enum's own type, C11 `<Schema>Payload_t`).
    pub ty: String,
    /// The function that builds a value of [`Self::ty`] from one of the
    /// machine's own type: what a put of one holds.
    pub into: String,
    /// The function that builds a value of the machine's own type from one of
    /// [`Self::ty`]: what a read of an entry taken whole is.
    pub back: String,
    /// The function that writes the canonical bytes (D1) of a key the machine
    /// holds in its own type, for a target whose map's lookup is handed the
    /// function that writes the key it is given (C11), the map's own feed
    /// being of [`Self::ty`]; `None` for a target whose key types give their
    /// atoms themselves (Rust's `MapKey`).
    pub key_feed: Option<String>,
}

/// Every record and every enum a machine's maps hold in their units' types
/// ([`MapUnit`]), each by the alias the statechart imports it under
/// ([`TypeCtx::map_units`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapUnits {
    /// Each record, by the alias of its schema.
    pub records: BTreeMap<String, MapUnit>,
    /// Each enum, as a key, a value or a field of a record entry, by its alias.
    pub enums: BTreeMap<String, MapUnit>,
}

impl MapUnits {
    /// The unit a map holds a part of the type `ty` in: a record of the
    /// schema, or a value of the enum, its alias names; `None` for a part the
    /// map holds in the machine's own type.
    pub fn of_value(&self, ty: &ValueType) -> Option<&MapUnit> {
        match ty {
            ValueType::Record { alias } => self.records.get(alias),
            ValueType::Scalar(SceType::Enum(reference)) => self.enums.get(&reference.alias),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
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

    /// ... and the unit a map holds a part of the declared type `ty` in.
    pub fn of_slot(&self, ty: &crate::forge::model::AlgorithmValueType) -> Option<&MapUnit> {
        use crate::forge::model::AlgorithmValueType;
        match ty {
            AlgorithmValueType::Record { alias } => self.records.get(alias),
            AlgorithmValueType::Scalar(SceType::Enum(reference)) => {
                self.enums.get(&reference.alias)
            }
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::Param { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => None,
        }
    }
}

/// How the arguments of one call, and the value it answers, cross between a
/// statechart and the function it calls ([`TypeCtx::crossings`]).
#[derive(Debug, Clone, Default)]
pub struct CallCrossing<'a> {
    /// One per parameter, in order.
    pub params: Vec<SlotCrossing<'a>>,
    /// The function a value of an enum the call answers is taken back through, from
    /// the type the enum document declares into the statechart's own; `None` where
    /// the call answers no enum, or both hold one type.
    pub ret: Option<&'a str>,
}

/// How one argument crosses into the function a statechart calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotCrossing<'a> {
    /// As it is.
    AsIs,
    /// A value of an enum, through the function that answers the variant of the
    /// same declared name in the type the enum document declares.
    Enum(&'a str),
    /// A text or a byte string, which a target whose machine owns its strings
    /// and byte strings lends to a function that borrows one (Rust's `&str`
    /// and `&[u8]`).
    Lent,
    /// A text handed to a function that is no algorithm (a condition, a
    /// transform, a lookup, a validator): lent as [`Self::Lent`] is, and made
    /// the `std::string` such a function takes in C++, whose machine holds a
    /// text in place and whose algorithms alone take a view.
    Taken,
}

/// Whether a record's members are known to the expression that reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordShape {
    /// Its members are exactly the fields registered in `vars` and the
    /// methods registered in `funcs` under `"<record>.<member>"`.
    Closed,
    /// Its members belong to something this context does not carry — the
    /// triggering event's schema for `_event`, an element type the build
    /// did not thread for a bounded-collection item — so a member this
    /// context cannot list is not one it may refuse.
    Open,
}

impl<'a> TypeCtx<'a> {
    pub fn new() -> Self {
        Self {
            vars: BTreeMap::new(),
            funcs: BTreeMap::new(),
            array_elems: BTreeMap::new(),
            project_str_args_as_bytes_view: false,
            receives_failures: false,
            integers_proven: false,
            evaluated_at_build: false,
            proves_operations: false,
            shift_counts: ShiftCounts::new(),
            proven_in_body: std::collections::BTreeMap::new(),
            length_locals: std::collections::BTreeMap::new(),
            lengths_are_uint32: false,
            exact_integers: false,
            reject_unknown_callees: false,
            reject_unknown_identifiers: false,
            enums: BTreeMap::new(),
            member_len_fields: BTreeMap::new(),
            byte_views: BTreeMap::new(),
            records: BTreeMap::new(),
            previous_cells: BTreeMap::new(),
            output_calls: BTreeMap::new(),
            string_capacities: BTreeMap::new(),
            stated_lengths: BTreeMap::new(),
            regexps: BTreeMap::new(),
            join_buffers: None,
            texts_stand_as_bytes: false,
            places_in_two_storages: false,
            rounds_to_single: true,
            record_text: std::collections::BTreeSet::new(),
            limits: BTreeMap::new(),
            crossings: BTreeMap::new(),
            proven: crate::forge::narrowing::Facts::none(),
            found: std::collections::BTreeMap::new(),
            values: BTreeMap::new(),
            value_scope: None,
            held_lists: BTreeMap::new(),
            list_scope: None,
            held_records: BTreeMap::new(),
            record_scope: None,
            lent_lists: BTreeMap::new(),
            indexed_records: BTreeMap::new(),
            place_items: std::collections::BTreeSet::new(),
            unit_unions: BTreeMap::new(),
            c11_lent: std::collections::BTreeSet::new(),
            algorithm_callees: std::collections::BTreeSet::new(),
            walked_collections: std::collections::BTreeSet::new(),
            c11_written_to: None,
            payload_key_feed: None,
            algorithm_maps: None,
            map_units: MapUnits::default(),
            unit_held_names: std::collections::BTreeSet::new(),
            seeded_calls: BTreeMap::new(),
            input_ranges: BTreeMap::new(),
        }
    }

    /// The unit the name `name` holds a record in, where a walk binds it to a
    /// record a map holds in the type the record's unit declares
    /// ([`TypeCtx::unit_held_names`], docs/adr/0108, D6 item 4), with the
    /// function it crosses back into the machine's own record by; `None` for
    /// any other name.
    pub fn unit_held_name(&self, name: &str) -> Option<&MapUnit> {
        if !self.unit_held_names.contains(name) {
            return None;
        }
        match self.value_of(name)?.ty {
            ValueType::Record { alias } => self.map_units.records.get(&alias),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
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

    /// Declare `name` a name that holds the value `place` holds. See
    /// [`TypeCtx::values`].
    pub fn insert_value(&mut self, name: &'a str, place: crate::forge::value_path::Place) {
        self.values.insert(name, place);
    }

    /// The place `path` (a name of [`TypeCtx::values`] and the steps after it,
    /// `_event.data.items[].tags`) holds, walked through its type; `None` for a
    /// path no such name starts or whose steps its type does not have. A union
    /// on the way is read over the cases [`TypeCtx::proven`] leaves it in
    /// (docs/adr/0092, section 6.1).
    pub fn value_of(&self, path: &str) -> Option<crate::forge::value_path::Place> {
        self.value_where(path, &self.proven)
    }

    /// [`TypeCtx::value_of`] where `facts` hold in place of [`TypeCtx::proven`]: what a
    /// pass that grows the facts itself as it walks an expression asks.
    pub(crate) fn value_where(
        &self,
        path: &str,
        facts: &crate::forge::narrowing::Facts,
    ) -> Option<crate::forge::value_path::Place> {
        crate::forge::value_path::resolve_narrowed(
            self.value_scope,
            |name| self.values.get(name),
            path,
            Some(facts),
        )
    }

    /// The regular expression an algorithm's parameter or local holds at the
    /// path `path` ([`TypeCtx::regexps`]): the name's own, or, for `name.value`,
    /// the present value of an optional one, which holds no absent value. `None`
    /// for every other path.
    pub fn regexp_name(&self, path: &str) -> Option<crate::forge::regexp_value::RegexpName> {
        if let Some(name) = self.regexps.get(path) {
            return Some(name.clone());
        }
        let holder = crate::forge::static_enum::present_value_of(path)?;
        let name = self.regexps.get(holder).filter(|name| name.optional)?;
        Some(crate::forge::regexp_value::RegexpName {
            optional: false,
            ..name.clone()
        })
    }

    /// The place `path` reads, typed as its declaration states it: a place of
    /// [`TypeCtx::values`] ([`TypeCtx::value_of`]), or a field of a record an
    /// algorithm's body holds ([`TypeCtx::held_records`]) at any depth, an
    /// element of its list field and the present value of an optional one on
    /// the way. What the bound of the value a place holds is read from, one
    /// reading for a text, a byte string, a list and an optional value
    /// ([`crate::forge::text_bound`], the judge of a lent argument in
    /// [`crate::forge::expr`]). `None` for a path neither starts.
    pub fn declared_place(&self, path: &str) -> Option<crate::forge::value_path::Place> {
        self.value_of(path).or_else(|| {
            crate::forge::value_path::resolve_narrowed(
                self.record_scope,
                |name| self.held_records.get(name),
                path,
                Some(&self.proven),
            )
        })
    }

    /// Opens the statement whose expressions are lowered next: the joins it
    /// writes take the buffer for joins from its start again
    /// ([`JoinBuffers::open_statement`]). Nothing for a context that writes
    /// no join into a buffer.
    pub fn open_statement(&self) {
        if let Some(joins) = self.join_buffers {
            joins.open_statement();
        }
    }

    /// This context with `facts` the subjects proven present where an
    /// expression of it is read ([`TypeCtx::proven`]).
    pub fn proving(&self, facts: crate::forge::narrowing::Facts) -> TypeCtx<'a> {
        let mut ctx = self.clone();
        ctx.proven = facts;
        ctx
    }

    /// This context with `found` the searches made once before the statement
    /// an expression of it is read in ([`TypeCtx::found`]).
    pub fn finding(
        &self,
        found: std::collections::BTreeMap<crate::forge::map_searches::Search, String>,
    ) -> TypeCtx<'a> {
        let mut ctx = self.clone();
        ctx.found = found;
        ctx
    }

    /// The local that holds what a search of the map `map` at the key `key`
    /// found, where the search was made once before the expression is read
    /// ([`TypeCtx::found`]).
    pub(crate) fn found_search(
        &self,
        map: &crate::forge::expr::TypedExpr,
        key: &crate::forge::expr::TypedExpr,
    ) -> Option<&str> {
        if self.found.is_empty() {
            return None;
        }
        let search = crate::forge::map_searches::search_of(map, key, &|_| true)?;
        self.found.get(&search).map(String::as_str)
    }

    /// Declare `path`, a `"<record>.<field>"`, a record's text field. See
    /// [`TypeCtx::record_text`].
    pub fn insert_record_text(&mut self, path: &'a str) {
        self.record_text.insert(path);
    }

    /// Declare the bound of the string variable `name`. See
    /// [`TypeCtx::string_capacities`].
    pub fn insert_string_capacity(&mut self, name: &'a str, bytes: usize) {
        self.string_capacities.insert(name, bytes);
    }

    /// Declare a name whose members an expression may read. See
    /// [`TypeCtx::records`] for which names those are.
    pub fn insert_record(&mut self, name: &'a str, shape: RecordShape) {
        self.vars.insert(name, InferredType::Unknown);
        self.records.insert(name, shape);
    }

    /// Whether `name` was declared through [`TypeCtx::insert_record`].
    pub fn is_record(&self, name: &str) -> bool {
        self.records.contains_key(name)
    }

    /// The members of `record` — its registered fields and methods, sorted
    /// — when the record is [`RecordShape::Closed`]; `None` for an open
    /// record or a name that is no record.
    pub fn closed_record_members(&self, record: &str) -> Option<Vec<&'a str>> {
        if self.records.get(record) != Some(&RecordShape::Closed) {
            return None;
        }
        let prefix = format!("{record}.");
        let mut members: Vec<&'a str> = self
            .vars
            .keys()
            .chain(self.funcs.keys())
            .filter_map(|key| key.strip_prefix(prefix.as_str()))
            // A nested path (`frame.header.id`) is a member of a member.
            .filter(|member| !member.contains('.'))
            .collect();
        members.sort_unstable();
        members.dedup();
        Some(members)
    }

    /// Register an imported enum under its alias.
    pub fn insert_enum(&mut self, alias: &'a str, scope: EnumScope<'a>) {
        self.enums.insert(alias, scope);
    }

    /// The imported enum an alias names, if it names one.
    pub fn lookup_enum(&self, alias: &str) -> Option<&EnumScope<'a>> {
        self.enums.get(alias)
    }

    /// The signature `<object>.<method>(…)` is called by: a member function
    /// registered under `"<object>.<method>"` (a stateful import's), or a
    /// conversion of the imported enum `object` names ([`EnumScope::conversion`]).
    pub fn lookup_member_func(&self, object: &str, method: &str) -> Option<FuncSig> {
        if let Some(sig) = self.funcs.get(format!("{object}.{method}").as_str()) {
            return Some(sig.clone());
        }
        self.lookup_enum(object)?.conversion(method)
    }

    /// Register a member path's C11 length sibling (W-project §8 Smell A).
    pub fn insert_member_len_field(&mut self, path: &'a str, len_member: &'a str) {
        self.member_len_fields.insert(path, len_member);
    }

    /// Register `path` as a place held as the array `data` and the length `len`
    /// beside it, read as the view of the two ([`TypeCtx::byte_views`]).
    pub fn insert_byte_view(&mut self, path: &str, data: &str, len: &str) {
        self.byte_views
            .insert(path.to_string(), (data.to_string(), len.to_string()));
    }

    /// The array and the length `path` is read as the view of, if it is one.
    pub fn lookup_byte_view(&self, path: &str) -> Option<(&str, &str)> {
        self.byte_views
            .get(path)
            .map(|(data, len)| (data.as_str(), len.as_str()))
    }

    /// Look up a member path's C11 length sibling member name, if recorded.
    pub fn lookup_member_len_field(&self, path: &str) -> Option<&'a str> {
        self.member_len_fields.get(path).copied()
    }

    /// Look up an identifier's type. Returns `Unknown` if absent so that
    /// inference can still proceed on expressions mixing known and unknown
    /// identifiers.
    ///
    /// A path a name of [`TypeCtx::values`] starts is typed by walking that
    /// name's value ([`TypeCtx::value_of`]), at any depth.
    pub fn lookup_var(&self, name: &str) -> InferredType {
        if let Some(ty) = self.vars.get(name) {
            return *ty;
        }
        self.value_of(name).map_or(InferredType::Unknown, |place| {
            InferredType::of_value(&place.ty)
        })
    }

    /// Whether `expr` is the name of a buffer the body is building
    /// ([`InferredType::is_buffer`]): what a `<sce:return>` hands back by its
    /// name (SCE_FORGE.md §4.12; docs/adr/0184, D3), where there is no value to
    /// judge. The one answer each judge of a body asks before it reads what a
    /// return returns as a value, which the typed pipeline refuses a buffer
    /// as. That the buffer a return names is the body's output, of the type
    /// the signature returns, is the parser's rule, held before any judge is
    /// asked.
    pub fn names_buffer(&self, expr: &str) -> bool {
        self.lookup_var(expr.trim()).is_buffer()
    }

    /// Whether `name` already means something here — a variable, a record, a
    /// function, an imported enum or a place a value holds — so a name a
    /// statement is about to bring into scope (a loop's variable) would hide
    /// it.
    pub fn declares(&self, name: &str) -> bool {
        self.vars.contains_key(name)
            || self.funcs.contains_key(name)
            || self.enums.contains_key(name)
            || self.value_of(name).is_some()
    }

    /// Whether a `<sce:foreach>` walks `source`, its `in` as written: a value
    /// [`InferredType::is_walked`] holds, a bounded collection's alias
    /// ([`TypeCtx::walked_collections`]), or a name declared with no operand
    /// type of its own, as a map or a set is, which its own lowering walks.
    /// The lowering of a walk refuses any other source, a name nothing
    /// declares among them, as `algorithm/foreach-source-not-iterable`, and
    /// the range analysis judges no body that walks one.
    pub fn walks(&self, source: &str) -> bool {
        let source = source.trim();
        if self.walked_collections.contains(source) {
            return true;
        }
        match self.lookup_var(source) {
            InferredType::Unknown => self.declares(source),
            typed => typed.is_walked(),
        }
    }

    /// Whether this scope types the fields of the element the list at the path
    /// `list` is indexed at, `<list>[].<field>` — a static statechart does, by
    /// walking the list's type ([`TypeCtx::values`]), and an algorithm does for
    /// each list of records its body holds ([`TypeCtx::indexed_records`]).
    /// Where it does not, `xs[i].f` is no way to read a record and is refused
    /// at `xs[i]`, the element that has no name.
    pub fn reads_elements_of(&self, list: &str) -> bool {
        self.indexed_records.contains_key(list)
            || self
                .value_of(&format!("{list}{}", crate::forge::value_path::ELEMENT))
                .is_some()
    }

    /// The alias of the schema of the element of `list`, a list of records an
    /// algorithm's body reads at an index ([`TypeCtx::indexed_records`]): the
    /// record a field read at an index, `xs[i].f`, is a field of, which a text
    /// written into a record's text field from it is judged by. `None` for any
    /// other name.
    pub fn indexed_element_alias(&self, list: &str) -> Option<&'a str> {
        self.indexed_records.get(list).copied()
    }

    /// Look up a function signature. Returns `None` if absent.
    pub fn lookup_func(&self, name: &str) -> Option<&FuncSig> {
        self.funcs.get(name)
    }

    /// Look up the element type of an indexable container by name.
    /// Returns `None` for unknown identifiers — caller falls through to
    /// `Unknown`-element semantics (mirrors the `lookup_var` contract).
    pub fn lookup_array_elem(&self, name: &str) -> Option<InferredType> {
        self.array_elems.get(name).copied()
    }

    /// Insert a typed identifier. Convenience for builders.
    pub fn insert_var(&mut self, name: &'a str, ty: InferredType) {
        self.vars.insert(name, ty);
        self.input_ranges.remove(name);
    }

    /// Declare the range the input `name` holds, `(least, most)`, narrower than
    /// its type's (docs/adr/0172, D1a). See [`TypeCtx::input_ranges`].
    pub fn insert_input_range(&mut self, name: &'a str, range: (i128, i128)) {
        self.input_ranges.insert(name, range);
    }

    /// The range `name` is declared to hold, where it is declared narrower than
    /// its type ([`TypeCtx::input_ranges`]); `None` for any other name.
    pub fn input_range(&self, name: &str) -> Option<(i128, i128)> {
        self.input_ranges.get(name).copied()
    }

    /// Insert a function signature. Convenience for builders.
    pub fn insert_func(&mut self, name: &'a str, sig: FuncSig) {
        self.funcs.insert(name, sig);
    }

    /// Insert an indexable-container element type for `name`.
    /// Used by the algorithm renderer to register `<sce:const>` arrays
    /// so `name[idx]` gets typed as `elem`.
    pub fn insert_array_elem(&mut self, name: &'a str, elem: InferredType) {
        self.array_elems.insert(name, elem);
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Unit tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;

    /// The storage of a call hands its addresses in the order the callee takes
    /// them, the maps of its own first, then the destination, then the working
    /// lists it builds beside it (docs/adr/0082, section 7), and names the
    /// destination apart, which a byte string's call reads back from that and
    /// from no other address.
    #[test]
    fn a_calls_storage_hands_its_addresses_in_order_and_names_its_destination() {
        let storage = CallStorage::destination("&into".to_string())
            .followed_by("&work".to_string())
            .preceded_by("&maps".to_string());
        assert_eq!(storage.handed, ["&maps", "&into", "&work"]);
        assert_eq!(storage.destination.as_deref(), Some("&into"));
        assert_eq!(
            CallStorage::handed("&adapter".to_string()).destination,
            None
        );
    }

    fn int(signed: bool, bits: u8) -> InferredType {
        InferredType::Int { signed, bits }
    }
    fn float(bits: u8) -> InferredType {
        InferredType::Float { bits }
    }

    // ── from_sce_type ───────────────────────────────────────────

    #[test]
    fn from_sce_type_covers_all_variants() {
        assert_eq!(InferredType::from_sce_type(&SceType::Uint8), int(false, 8));
        assert_eq!(InferredType::from_sce_type(&SceType::Int64), int(true, 64));
        assert_eq!(InferredType::from_sce_type(&SceType::Float32), float(32));
        assert_eq!(InferredType::from_sce_type(&SceType::Float64), float(64));
        assert_eq!(
            InferredType::from_sce_type(&SceType::Bool),
            InferredType::Bool
        );
        assert_eq!(
            InferredType::from_sce_type(&SceType::String),
            InferredType::Str
        );
        assert_eq!(
            InferredType::from_sce_type(&SceType::Bytes),
            InferredType::Bytes
        );
    }

    /// A diagnostic that names a declaration's type has to spell it the
    /// way the author wrote it, so every scalar `sce:type` must come back
    /// from inference as itself.
    #[test]
    fn declared_spelling_inverts_from_sce_type_for_every_scalar() {
        for name in SceType::SCALAR_ATTR_NAMES {
            let ty = SceType::from_attr(name).expect("a listed scalar parses");
            assert_eq!(
                InferredType::from_sce_type(&ty).declared_spelling(),
                Some(*name),
            );
        }
        assert_eq!(InferredType::Unknown.declared_spelling(), None);
        assert_eq!(InferredType::UntypedInt.declared_spelling(), None);
    }

    // ── join_arith ──────────────────────────────────────────────

    #[test]
    fn arith_untyped_int_and_concrete_float_promotes_to_float() {
        assert_eq!(join_arith(InferredType::UntypedInt, float(64)), float(64));
        assert_eq!(join_arith(float(32), InferredType::UntypedInt), float(32));
    }

    #[test]
    fn arith_untyped_int_and_concrete_int_adopts_concrete() {
        assert_eq!(
            join_arith(InferredType::UntypedInt, int(true, 32)),
            int(true, 32)
        );
        assert_eq!(
            join_arith(int(false, 16), InferredType::UntypedInt),
            int(false, 16)
        );
    }

    #[test]
    fn arith_two_untyped_ints_stay_untyped() {
        assert_eq!(
            join_arith(InferredType::UntypedInt, InferredType::UntypedInt),
            InferredType::UntypedInt
        );
    }

    #[test]
    fn arith_untyped_float_and_int_widens_to_float() {
        // UntypedFloat ⊔ Int{u, 16} → Float{bits: max(32, 16)} = Float{32}
        assert_eq!(
            join_arith(InferredType::UntypedFloat, int(false, 16)),
            float(32)
        );
        // UntypedFloat ⊔ Int{i, 64} → Float{bits: max(32, 64)} = Float{64}
        assert_eq!(
            join_arith(int(true, 64), InferredType::UntypedFloat),
            float(64)
        );
    }

    #[test]
    fn arith_int_and_float_concrete_yields_float_min_32() {
        assert_eq!(join_arith(int(false, 8), float(64)), float(64));
        assert_eq!(join_arith(float(32), int(true, 16)), float(32));
    }

    #[test]
    fn arith_int_widening_prefers_signed() {
        // u16 ⊔ i32 → i32 (widen to 32, prefer signed)
        assert_eq!(join_arith(int(false, 16), int(true, 32)), int(true, 32));
        // u32 ⊔ u64 → u64
        assert_eq!(join_arith(int(false, 32), int(false, 64)), int(false, 64));
    }

    #[test]
    fn arith_float_widening_picks_max_bits() {
        assert_eq!(join_arith(float(32), float(64)), float(64));
        assert_eq!(join_arith(float(64), float(32)), float(64));
    }

    #[test]
    fn arith_unknown_propagates() {
        assert_eq!(
            join_arith(InferredType::Unknown, float(64)),
            InferredType::Unknown
        );
        assert_eq!(
            join_arith(int(true, 32), InferredType::Unknown),
            InferredType::Unknown
        );
    }

    #[test]
    fn arith_nonnumeric_with_numeric_is_unknown() {
        assert_eq!(
            join_arith(InferredType::Bool, int(true, 32)),
            InferredType::Unknown
        );
        assert_eq!(
            join_arith(float(64), InferredType::Str),
            InferredType::Unknown
        );
    }

    // ── join_int ────────────────────────────────────────────────

    #[test]
    fn int_two_untyped_ints_stay_untyped() {
        assert_eq!(
            join_int(InferredType::UntypedInt, InferredType::UntypedInt),
            InferredType::UntypedInt
        );
    }

    #[test]
    fn int_untyped_adopts_concrete() {
        assert_eq!(
            join_int(InferredType::UntypedInt, int(false, 32)),
            int(false, 32)
        );
    }

    #[test]
    fn int_bitwise_with_float_is_unknown() {
        assert_eq!(join_int(int(true, 32), float(64)), InferredType::Unknown);
        assert_eq!(
            join_int(InferredType::UntypedFloat, int(false, 8)),
            InferredType::Unknown
        );
    }

    #[test]
    fn int_widening_prefers_signed() {
        assert_eq!(join_int(int(false, 16), int(true, 8)), int(true, 16));
    }

    // ── join_shift ──────────────────────────────────────────────

    /// A shift is as wide as what it shifts: a count of another width does
    /// not widen it, and a literal left operand leaves it to its context.
    #[test]
    fn a_shift_is_typed_by_its_left_operand_alone() {
        assert_eq!(join_shift(int(false, 8), int(true, 64)), int(false, 8));
        assert_eq!(join_shift(int(false, 64), int(false, 8)), int(false, 64));
        assert_eq!(
            join_shift(InferredType::UntypedInt, int(false, 8)),
            InferredType::UntypedInt,
            "a literal shifted by a uint8 is not a uint8"
        );
        assert_eq!(join_shift(int(true, 32), float(64)), InferredType::Unknown);
        assert_eq!(join_shift(float(64), int(true, 32)), InferredType::Unknown);
    }

    // ── TypeCtx ─────────────────────────────────────────────────

    #[test]
    fn ctx_unknown_for_missing_var() {
        let ctx = TypeCtx::new();
        assert_eq!(ctx.lookup_var("nope"), InferredType::Unknown);
    }

    #[test]
    fn ctx_insert_and_lookup_roundtrip() {
        let mut ctx = TypeCtx::new();
        ctx.insert_var("celsius", float(64));
        assert_eq!(ctx.lookup_var("celsius"), float(64));
    }

    // ── Quantity (physical units) ─────────────────────────────────

    fn celsius_q_i8() -> InferredType {
        InferredType::Quantity {
            base: NumericBaseType::Int {
                signed: true,
                bits: 8,
            },
            scale: Rational::parse("0.5").unwrap(),
            offset: Rational::from_int(-40),
            unit: UnitTag::intern("celsius-types-test"),
        }
    }

    fn kelvin_q_i8() -> InferredType {
        InferredType::Quantity {
            base: NumericBaseType::Int {
                signed: true,
                bits: 8,
            },
            scale: Rational::parse("0.5").unwrap(),
            offset: Rational::zero(),
            unit: UnitTag::intern("kelvin-types-test"),
        }
    }

    #[test]
    fn quantity_is_integer_or_float_like_per_base() {
        let q_i = celsius_q_i8();
        assert!(q_i.is_integer_like());
        assert!(!q_i.is_float_like());

        let q_f = InferredType::Quantity {
            base: NumericBaseType::Float { bits: 32 },
            scale: Rational::one(),
            offset: Rational::zero(),
            unit: UnitTag::intern("hz-types-test"),
        };
        assert!(!q_i_or_f_swap_check(q_i, q_f));
        assert!(q_f.is_float_like());
        assert!(!q_f.is_integer_like());
    }

    fn q_i_or_f_swap_check(q_i: InferredType, q_f: InferredType) -> bool {
        q_i.is_float_like() && q_f.is_integer_like()
    }

    #[test]
    fn quantity_strip_returns_underlying_numeric_type() {
        let q = celsius_q_i8();
        assert_eq!(q.strip_quantity(), int(true, 8));

        let q_f = InferredType::Quantity {
            base: NumericBaseType::Float { bits: 64 },
            scale: Rational::one(),
            offset: Rational::zero(),
            unit: UnitTag::intern("strip-types-test"),
        };
        assert_eq!(q_f.strip_quantity(), float(64));

        // Non-quantity passes through.
        assert_eq!(int(false, 16).strip_quantity(), int(false, 16));
    }

    #[test]
    fn arith_quantity_same_unit_keeps_quantity() {
        let a = celsius_q_i8();
        let b = celsius_q_i8();
        match join_arith(a, b) {
            InferredType::Quantity { unit, .. } => {
                assert_eq!(unit.as_str(), "celsius-types-test");
            }
            other => panic!("expected Quantity, got {other:?}"),
        }
    }

    #[test]
    fn arith_quantity_different_units_collapses_to_unknown() {
        let a = celsius_q_i8();
        let b = kelvin_q_i8();
        assert_eq!(join_arith(a, b), InferredType::Unknown);
        assert_eq!(join_arith(b, a), InferredType::Unknown);
    }

    #[test]
    fn arith_quantity_with_untyped_int_keeps_quantity() {
        let q = celsius_q_i8();
        // celsius * 9 — literal adopts the quantity.
        let r = join_arith(q, InferredType::UntypedInt);
        assert!(matches!(r, InferredType::Quantity { .. }));
        let r = join_arith(InferredType::UntypedInt, q);
        assert!(matches!(r, InferredType::Quantity { .. }));
    }

    #[test]
    fn arith_quantity_with_untyped_float_promotes_base() {
        let q = celsius_q_i8();
        // celsius * 0.5 — int-backed quantity widens to float-backed.
        let r = join_arith(q, InferredType::UntypedFloat);
        match r {
            InferredType::Quantity { base, .. } => {
                assert_eq!(base, NumericBaseType::Float { bits: 32 });
            }
            other => panic!("expected float-backed Quantity, got {other:?}"),
        }
    }

    #[test]
    fn arith_quantity_with_concrete_int_strips_unit() {
        let q = celsius_q_i8();
        // celsius * (i32) — explicit raw int authorship drops the unit.
        let r = join_arith(q, int(true, 32));
        assert_eq!(r, int(true, 32));
    }

    #[test]
    fn arith_quantity_with_concrete_float_strips_unit() {
        let q = celsius_q_i8();
        let r = join_arith(q, float(64));
        assert_eq!(r, float(64));
    }

    #[test]
    fn int_join_quantity_unit_mismatch_is_unknown() {
        let a = celsius_q_i8();
        let b = kelvin_q_i8();
        assert_eq!(join_int(a, b), InferredType::Unknown);
    }

    #[test]
    fn int_join_quantity_same_unit_strips_to_int() {
        let a = celsius_q_i8();
        let b = celsius_q_i8();
        // Bitwise on unit-annotated raws strips the annotation; the
        // result is the underlying int join.
        assert_eq!(join_int(a, b), int(true, 8));
    }

    #[test]
    fn ctx_func_lookup() {
        let mut ctx = TypeCtx::new();
        ctx.insert_func("temp_xform", FuncSig::new(vec![int(false, 16)], float(64)));
        assert!(ctx.lookup_func("temp_xform").is_some());
        assert!(ctx.lookup_func("missing").is_none());
    }

    /// docs/adr/0205, D1: the value of a codec is a record of the codec's
    /// document, and a refusal names it as one, not as an event schema's
    /// payload. Turns red where `RecordId::describe` reads no
    /// `RecordSource`.
    #[test]
    fn a_record_is_named_by_the_kind_of_document_it_is_a_value_of() {
        let schema = RecordId::intern("/records/kinds/probe_reading.scxml", "probe_reading");
        let codec = RecordId::intern_codec("/records/kinds/probe_frame.scxml", "probe_frame");
        assert_ne!(schema, codec);
        assert_eq!(
            schema.describe(),
            "record of event-schema `probe_reading` (probe_reading.scxml)"
        );
        assert_eq!(
            codec.describe(),
            "value of codec `probe_frame` (probe_frame.scxml)"
        );
        assert_eq!(codec.schema_name(), "probe_frame");
        // One document is one record, whichever name asks for it again.
        assert_eq!(
            RecordId::intern_codec("/records/kinds/probe_frame.scxml", "probe_frame"),
            codec
        );
    }
}
