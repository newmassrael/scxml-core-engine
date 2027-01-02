// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The values and the expressions of a `sce-static` document as its model holds
//! and computes them (docs/adr/0156, D17).
//!
//! A value has one form per kind, so two values of the model are equal
//! exactly when the lanes' values are ([`Held`]): an integer of any width is
//! the mathematical integer, never a wrapped one, a `bool` is `TRUE` or `FALSE`,
//! a value of an enum is its variant's name, and a text its code points, held
//! within its bound in UTF-8 bytes; a record is a record of its schema's
//! fields, a union the variant of its case, and an optional value `Absent` or
//! `Present` of its value; a byte string is the sequence of its bytes, held
//! within its bound; a list is the sequence of its elements, a map the
//! sequence of its entries in the order their keys were first put, and a set
//! the sequence of its keys in that order (`docs/formal/Map.tla`), each held
//! within the number its bound states. Each kind has one predicate and one
//! type in Apalache's type system (Snowcat).
//!
//! An expression is the tree the data model's judge reads
//! ([`crate::forge::expr::judged`]), typed against the scope every lane reads
//! ([`crate::forge::type_ctx::StaticScope`]), and never read again from its text.
//! It is first a [`Computation`], which says what is computed and where it can
//! fail, and then printed ([`Printer`]) as the answer
//! `docs/formal/Checked.tla` gives each operation: `Ok` with its value, `Fail` with
//! the failure every lane names, or `Beyond`, which is no failure and withholds the
//! step that computes it. Every integer operation is written checked, at the
//! width the expression language types it at, those the build proves total
//! included; a failure ends the computation where it occurs, and the side of
//! an `&&`, an `||` or a `? :` that is not reached is not computed.
//!
//! What has no form here is named, never approximated ([`Untranslated`]): a
//! binary floating number by `Construct::Real`, and every other expression by why
//! it has none.

use std::collections::{BTreeMap, BTreeSet};

use sce_rust_regexp::{Expanded, Step, Test};

use crate::forge::expr::{
    BinOp, CheckedOp, ConcatOperand, DecimalOp, ExprKind, TypedExpr, UnaryOp, MEMBER_READ,
};
pub use crate::forge::held_kinds::{enum_identity, held, record_identity, LeftOut, Unheld};
use crate::forge::model::EnumModel;
use crate::forge::normal_form::{Formed, NormalForm};
use crate::forge::ring_ops::{LatticeOp, OverflowRule, RingOp, TotalOp};
use crate::forge::type_ctx::{StateArg, StateCallName, StaticSlot};
use crate::forge::types::InferredType;
use crate::forge::value_type::{DecimalType, TypeScope};

use super::algorithm_terms::Callees;
use super::decimal_terms::{self, DecimalOperation};
use super::document_model::{
    case_tag, fitted_value, of_one_form, state_field, tla_string, Held, HeldCase, TlaForm, Width,
};
use super::json_object::{MemberRead, Place};

/// A comparison of two values of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

impl Relation {
    fn tla(self) -> &'static str {
        match self {
            Relation::Equal => "=",
            Relation::NotEqual => "#",
            Relation::Less => "<",
            Relation::Greater => ">",
            Relation::LessOrEqual => "<=",
            Relation::GreaterOrEqual => ">=",
        }
    }

    fn orders(self) -> bool {
        !matches!(self, Relation::Equal | Relation::NotEqual)
    }

    /// The relation the operator `op` tells, or none where it is no comparison.
    pub(super) fn of(op: BinOp) -> Option<Self> {
        match op {
            BinOp::StrictEq => Some(Relation::Equal),
            BinOp::StrictNeq => Some(Relation::NotEqual),
            BinOp::Lt => Some(Relation::Less),
            BinOp::Gt => Some(Relation::Greater),
            BinOp::LtEq => Some(Relation::LessOrEqual),
            BinOp::GtEq => Some(Relation::GreaterOrEqual),
            _ => None,
        }
    }
}

/// An integer operation of `Checked.tla`, each answering `Ok`, `Fail` or
/// `Beyond`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Add,
    Sub,
    Mul,
    /// `/` in integer context: the quotient truncated toward zero.
    Quot,
    /// `%`: the remainder of the dividend's sign.
    Rem,
    Neg,
    /// A value stored where a width is declared: it must fit.
    Store,
    Shl,
    Shr,
    Ushr,
    BitAnd,
    BitOr,
    BitXor,
    BitNot,
    /// One of the four wrapping operations (SCE_FORGE.md section 3.4.2).
    Wrapping(RingOp),
    /// One of the four saturating operations.
    Saturating(RingOp),
}

impl Operation {
    /// The operator of `Checked.tla` that computes it.
    pub fn operator(self) -> &'static str {
        match self {
            Operation::Add => "Add",
            Operation::Sub => "Sub",
            Operation::Mul => "Mul",
            Operation::Quot => "Quot",
            Operation::Rem => "Rem",
            Operation::Neg => "Neg",
            Operation::Store => "Store",
            Operation::Shl => "Shl",
            Operation::Shr => "Shr",
            Operation::Ushr => "Ushr",
            Operation::BitAnd => "BitAnd",
            Operation::BitOr => "BitOr",
            Operation::BitXor => "BitXor",
            Operation::BitNot => "BitNot",
            Operation::Wrapping(RingOp::Add) => "WrappingAdd",
            Operation::Wrapping(RingOp::Sub) => "WrappingSub",
            Operation::Wrapping(RingOp::Mul) => "WrappingMul",
            Operation::Wrapping(RingOp::Neg) => "WrappingNeg",
            Operation::Saturating(RingOp::Add) => "SaturatingAdd",
            Operation::Saturating(RingOp::Sub) => "SaturatingSub",
            Operation::Saturating(RingOp::Mul) => "SaturatingMul",
            Operation::Saturating(RingOp::Neg) => "SaturatingNeg",
        }
    }
}

/// What an expression computes, and where it can fail: the one translation
/// of a `sce-static` expression, which [`Printer`] writes as TLA+.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Computation {
    /// An integer literal, the number it denotes.
    Integer(i128),
    Boolean(bool),
    /// A variant of the enum the import `alias` names.
    Variant {
        alias: String,
        name: String,
    },
    /// A `<data>` of the datamodel, by its id.
    Data(String),
    /// A field of the event's data: the record its schema declares, as
    /// `record` reads it from the event, and the field.
    Payload {
        record: String,
        field: String,
    },
    /// `In(id)`: whether the state `id` is active at the moment it is read.
    In(String),
    Not(Box<Computation>),
    Compare(Relation, Box<Computation>, Box<Computation>),
    /// `&&`: the right side is computed only where the left holds.
    And(Box<Computation>, Box<Computation>),
    /// `||`: the right side is computed only where the left does not hold.
    Or(Box<Computation>, Box<Computation>),
    /// `c ? y : n`: only the side the condition reaches is computed.
    Choose(Box<Computation>, Box<Computation>, Box<Computation>),
    /// An integer operation at a width, its operands computed in order.
    Checked(Operation, Width, Vec<Computation>),
    /// A decimal literal of a type, by its coefficient at the type's scale
    /// (docs/adr/0162, D13).
    Coefficient(i128, DecimalType),
    /// An operation of decimals, its operands computed in order, whose value is
    /// of the type `ty` ([`super::decimal_terms`]).
    Decimal {
        operation: DecimalOperation,
        ty: DecimalType,
        operands: Vec<Computation>,
    },
    /// Two decimals of two scales compared, each as if it were multiplied by
    /// the power of ten `raise` gives it, which brings the two to one scale;
    /// neither product is formed (Decimal.tla's `DecimalOrder`).
    DecimalOrder {
        relation: Relation,
        raise: [u8; 2],
        left: Box<Computation>,
        right: Box<Computation>,
    },
    /// `max` or `min` of two integers, one of them, never a failure.
    Lattice(LatticeOp, Box<Computation>, Box<Computation>),
    /// The record the event's data is, read whole (`_event.data`), as the
    /// text it holds reads it from the event.
    PayloadRecord(String),
    /// The origin of the event being processed (`_event.origin`), a text,
    /// as the text it holds reads it from the event (docs/adr/0214, the
    /// amendment of 2026-12-09, S15).
    Origin(String),
    /// `null`: the absent value of the optional value it stands for.
    Absent,
    /// A value of `T` where a place of `optional<T>` takes it: present.
    Present(Box<Computation>),
    /// Whether an optional value is present (`o !== null`).
    IsPresent(Box<Computation>),
    /// The value of an optional value a test proves present (`o.value`).
    Value(Box<Computation>),
    /// A field of a record (`r.f`).
    Field(Box<Computation>, String),
    /// The tag of a union (`u.kind`): the name of the variant its case is
    /// of, each case by its variant's name in the declared order.
    Tag(Box<Computation>, Vec<String>),
    /// A field of a union, read where a test proves the union in one of the
    /// cases that declare it (docs/adr/0092, section 6.1), each by its
    /// variant's name.
    CaseField {
        union: Box<Computation>,
        cases: Vec<String>,
        field: String,
    },
    /// A text literal, as the text it denotes.
    Text(String),
    /// A text stored where `string[n]` is declared: it must fit the bound,
    /// which counts its UTF-8 bytes (Checked.tla's `StoreText`).
    StoreText(u32, Box<Computation>),
    /// Texts joined in order (`a + b + c`), each part a text, at least one
    /// of them no literal: the code points of each after those of the part
    /// before it (docs/adr/0156, D17, amended 2026-12-09).
    Join(Vec<Computation>),
    /// The text of an integer as every lane joins one to a text: its decimal
    /// digits after a minus sign below zero (Values.tla's `IntegerText`).
    IntegerText(Box<Computation>),
    /// The canonical text of a decimal of a scale, as every lane that holds one
    /// joins it to a text (docs/adr/0162, D9; Decimal.tla's `CoefficientText`).
    CoefficientText(u8, Box<Computation>),
    /// Two texts ordered (docs/adr/0151, D2): by code point, the first that
    /// differs deciding and a text before every text it begins (Values.tla's
    /// `TextOrder`).
    TextOrder(Relation, Box<Computation>, Box<Computation>),
    /// `matches(t, r)` or `search(t, r)` (docs/adr/0149, D1): whether the
    /// text, or a part of it, is in the language of the automaton the build
    /// compiles the regular expression into (Values.tla's `RegexpTest`).
    TextTest {
        automaton: Automaton,
        search: bool,
        text: Box<Computation>,
    },
    /// A normal form of a text, or a test of one, of a text that is no
    /// literal (docs/adr/0188, D1 and D2): what the table of the form answers
    /// of the text, the table the build computes by the Rust lane's own
    /// function over every text the form is applied to
    /// ([`super::text_forms`]; docs/adr/0156, D17, amended 2026-12-09).
    NormalForm {
        form: NormalForm,
        of: Box<Computation>,
    },
    /// `regexp(t)` of a text that is no literal (docs/adr/0149, D3): the text,
    /// or the failure the table of the build's check answers of it, which the
    /// build computes by the check every lane's decode of a field of the type
    /// runs over every text `regexp` is applied to ([`super::text_forms`]). A
    /// literal is checked where it is written and is the literal.
    RegexpMade(Box<Computation>),
    /// A byte string literal, as the bytes it denotes.
    Bytes(Vec<u8>),
    /// `len(v)`: the bytes of a byte string, the elements of a list, the
    /// entries of a map or the keys of a set, or the UTF-8 bytes of a text
    /// (docs/adr/0187, D1), `text` saying which.
    Length {
        of: Box<Computation>,
        text: bool,
    },
    /// The byte of a byte string at an index from 0 (`b[i]`), which fails
    /// out-of-range at an index outside it (Checked.tla's `ByteAt`).
    ByteAt(Box<Computation>, Box<Computation>),
    /// A byte string stored where `bytes[n]` is declared: it must fit the
    /// bound (Checked.tla's `StoreBytes`).
    StoreBytes(u32, Box<Computation>),
    /// A list sent into a field that states a lower count the list's place
    /// does not prove: it must hold as many (Checked.tla's `HoldsAtLeast`).
    HoldsAtLeast(u32, Box<Computation>),
    /// A variable a `<foreach>` binds in its body, read there: its item, its
    /// index or the key of a map's entry, as the term the model's fold names
    /// it by, with its kind.
    Local {
        term: String,
        held: Held,
    },
    /// The list, the map or the set of the kind that holds nothing: what one
    /// starts as where a record is built and where a map of them is put a
    /// key with no value (docs/adr/0108, D12 rule 4).
    Empty(Held),
    /// The element of a list at an index from 0 (`l[i]`), which fails
    /// out-of-range at an index outside it (Checked.tla's `ElementAt`).
    ElementAt(Box<Computation>, Box<Computation>),
    /// The value a map holds at a key (`m[k]`), which fails out-of-range
    /// where it holds none (docs/adr/0108, D3; Map.tla's `MapGet`).
    ValueAt(Box<Computation>, Box<Computation>),
    /// `has(c, k)`: whether a map or a set holds a key (Map.tla's `MapHas`
    /// and `SetHas`), `set` saying which.
    Has {
        of: Box<Computation>,
        key: Box<Computation>,
        set: bool,
    },
    /// A record built where a `<data>` is declared, each field by its name.
    Record(Vec<(String, Computation)>),
    /// A union built where a `<data>` is declared: the case of the variant,
    /// and the fields of its record, none for a case that holds its tag alone.
    Case {
        variant: String,
        fields: Option<Vec<(String, Computation)>>,
    },
    /// `member(v, 'name')` of a JSON object of no schema (docs/adr/0163,
    /// "Amendment (2026-12-25)", A3): the canonical text of the member, at
    /// most the `bytes` of the object, or no value (Values.tla's
    /// `JsonMember`).
    JsonMember {
        of: Box<Computation>,
        bytes: u32,
        read: MemberRead,
    },
    /// A call of an imported algorithm: the operator its body is written as
    /// ([`super::algorithm_terms`]), which answers as every lane's function
    /// does, its arguments computed in order, and the kind of what it returns.
    Call {
        operator: String,
        args: Vec<Computation>,
        returns: Held,
    },
    /// The operands of a text a `<log>` joins, computed in order for their
    /// failures alone ([`logged`]): the joined text is shown to no one and
    /// changes nothing, so its value is none, `UNIT`.
    Evaluated(Vec<Computation>),
}

impl Computation {
    /// The computations it is made of, in the order they are computed.
    pub(super) fn parts(&self) -> Vec<&Computation> {
        match self {
            Computation::Integer(_)
            | Computation::Coefficient(..)
            | Computation::Boolean(_)
            | Computation::Variant { .. }
            | Computation::Data(_)
            | Computation::Payload { .. }
            | Computation::PayloadRecord(_)
            | Computation::Origin(_)
            | Computation::In(_)
            | Computation::Text(_)
            | Computation::Bytes(_)
            | Computation::Local { .. }
            | Computation::Empty(_)
            | Computation::Absent => Vec::new(),
            Computation::Not(inner)
            | Computation::Present(inner)
            | Computation::IsPresent(inner)
            | Computation::Value(inner)
            | Computation::Field(inner, _)
            | Computation::Tag(inner, _)
            | Computation::StoreText(_, inner)
            | Computation::StoreBytes(_, inner)
            | Computation::HoldsAtLeast(_, inner)
            | Computation::IntegerText(inner)
            | Computation::CoefficientText(_, inner)
            | Computation::TextTest { text: inner, .. }
            | Computation::NormalForm { of: inner, .. }
            | Computation::RegexpMade(inner)
            | Computation::JsonMember { of: inner, .. }
            | Computation::Length { of: inner, .. } => vec![inner],
            Computation::ByteAt(of, at)
            | Computation::ElementAt(of, at)
            | Computation::ValueAt(of, at)
            | Computation::Has { of, key: at, .. } => vec![of, at],
            Computation::CaseField { union, .. } => vec![union],
            Computation::Compare(_, left, right)
            | Computation::And(left, right)
            | Computation::Or(left, right)
            | Computation::TextOrder(_, left, right)
            | Computation::DecimalOrder { left, right, .. }
            | Computation::Lattice(_, left, right) => vec![left, right],
            Computation::Choose(condition, yes, no) => vec![condition, yes, no],
            Computation::Checked(_, _, operands) | Computation::Decimal { operands, .. } => {
                operands.iter().collect()
            }
            Computation::Record(fields) => fields.iter().map(|(_, value)| value).collect(),
            Computation::Case { fields, .. } => {
                fields.iter().flatten().map(|(_, value)| value).collect()
            }
            Computation::Call { args, .. } => args.iter().collect(),
            Computation::Evaluated(parts) => parts.iter().collect(),
            Computation::Join(parts) => parts.iter().collect(),
        }
    }

    /// Whether it applies a normal form of a text, or calls an algorithm,
    /// which may apply one: what the tables of the forms are computed from
    /// ([`super::text_forms`]).
    pub fn reaches_forms(&self) -> bool {
        matches!(
            self,
            Computation::NormalForm { .. } | Computation::RegexpMade(_) | Computation::Call { .. }
        ) || self.parts().into_iter().any(Computation::reaches_forms)
    }

    /// Whether it reads the event's data.
    pub fn reads_payload(&self) -> bool {
        matches!(
            self,
            Computation::Payload { .. } | Computation::PayloadRecord(_)
        ) || self.parts().into_iter().any(Computation::reads_payload)
    }

    /// The kind of its value, the kinds of what it reads given by `reading`,
    /// where it is the value of a place or a field the model holds, or a
    /// decimal, whose type says where its coefficient's point stands: none for
    /// the value of another operation, another literal and `null`.
    pub fn held(&self, reading: &Reading<'_>) -> Option<Held> {
        match self {
            Computation::Data(id) => reading.variables.get(id).cloned(),
            Computation::Payload { field, .. } => reading
                .payload_held()
                .and_then(|payload| payload.field(field))
                .cloned(),
            Computation::PayloadRecord(_) => reading.payload_held().map(|payload| Held::Record {
                alias: payload.schema.to_string(),
                identity: payload.identity.to_string(),
                fields: payload.fields.to_vec(),
            }),
            Computation::Variant { alias, .. } => reading
                .enums
                .get(alias)
                .map(|model| Held::of_enum(alias, enum_identity(reading.types, alias), model)),
            Computation::Field(record, field) => match record.held(reading)? {
                Held::Record { fields, .. } => fields
                    .into_iter()
                    .find(|(name, _)| name == field)
                    .map(|(_, held)| held),
                _ => None,
            },
            Computation::Tag(union, _) => union.held(reading)?.tag(),
            Computation::CaseField {
                union,
                cases,
                field,
            } => {
                let held = union.held(reading)?;
                let first = cases.first()?;
                held.case_field(first, field).cloned()
            }
            Computation::Value(optional) => match optional.held(reading)? {
                Held::Optional(inner) => Some(*inner),
                _ => None,
            },
            Computation::Present(value) => value
                .held(reading)
                .map(|held| Held::Optional(Box::new(held))),
            // What an algorithm returns is of the kind its signature declares.
            Computation::Call { returns, .. } => Some(returns.clone()),
            Computation::Local { held, .. } | Computation::Empty(held) => Some(held.clone()),
            Computation::ElementAt(list, _) => match list.held(reading)? {
                Held::List { elem, .. } => Some(*elem),
                _ => None,
            },
            Computation::ValueAt(map, _) => match map.held(reading)? {
                Held::Map { value, .. } => Some(*value),
                _ => None,
            },
            Computation::JsonMember { bytes, .. } => {
                Some(Held::Optional(Box::new(Held::Text { bound: *bytes })))
            }
            // A text stored is held within the bound of the place it lands in.
            Computation::StoreText(bound, _) => Some(Held::Text { bound: *bound }),
            Computation::StoreBytes(bound, _) => Some(Held::Bytes { bound: *bound }),
            Computation::HoldsAtLeast(least, list) => match list.held(reading)? {
                Held::List { elem, bound, .. } => Some(Held::List {
                    elem,
                    least: *least,
                    bound,
                }),
                _ => None,
            },
            Computation::Coefficient(_, ty) | Computation::Decimal { ty, .. } => {
                Some(Held::Decimal(*ty))
            }
            // A value that is made present on one side and is absent on the
            // other.
            Computation::Choose(_, some, none) | Computation::Choose(_, none, some)
                if matches!(**none, Computation::Absent) =>
            {
                some.held(reading)
                    .filter(|held| matches!(held, Held::Optional(_)))
            }
            // A kind both sides hold: a literal's width is the place's to
            // check, not a kind it holds.
            Computation::Choose(_, yes, no) => {
                let known = yes.held(reading)?;
                (no.held(reading).as_ref() == Some(&known)).then_some(known)
            }
            _ => None,
        }
    }

    /// The type of its value, as Snowcat writes it, the kinds of what it reads
    /// given by `reading`.
    pub fn snowcat(&self, reading: &Reading<'_>) -> String {
        if let Some(held) = self.held(reading) {
            return held.snowcat();
        }
        match self {
            Computation::Boolean(_)
            | Computation::In(_)
            | Computation::Not(_)
            | Computation::Compare(..)
            | Computation::And(..)
            | Computation::Or(..)
            | Computation::Has { .. }
            | Computation::TextOrder(..)
            | Computation::DecimalOrder { .. }
            | Computation::TextTest { .. }
            | Computation::IsPresent(_) => "Bool".to_string(),
            Computation::NormalForm { form, .. } if !form.answers_text() => "Bool".to_string(),
            Computation::NormalForm { .. } | Computation::RegexpMade(_) => TEXT_TYPE.to_string(),
            Computation::Variant { .. } => "Str".to_string(),
            Computation::Text(_)
            | Computation::Origin(_)
            | Computation::Join(_)
            | Computation::IntegerText(_)
            | Computation::CoefficientText(..) => TEXT_TYPE.to_string(),
            Computation::Bytes(_) => BYTES_TYPE.to_string(),
            // `c ? null : v` is of the type of the side that is no `null`.
            Computation::Choose(_, yes, no) if matches!(**yes, Computation::Absent) => {
                no.snowcat(reading)
            }
            Computation::Choose(_, yes, _) => yes.snowcat(reading),
            Computation::Absent => ABSENT_TYPE.to_string(),
            Computation::Evaluated(_) => "UNIT".to_string(),
            _ => "Int".to_string(),
        }
    }

    /// Whether it may be `null`: `null` itself, or a side of a `? :` that
    /// may be.
    pub fn may_be_absent(&self) -> bool {
        match self {
            Computation::Absent => true,
            Computation::Choose(_, yes, no) => yes.may_be_absent() || no.may_be_absent(),
            _ => false,
        }
    }

    /// Each integer literal it writes that TLC cannot hold, past a signed
    /// 32-bit integer's range: TLC refuses a numeral past its range where it
    /// reads the module, so a run of TLC is refused by the literal's name
    /// (docs/adr/0156, D17), and Apalache reads it whole.
    pub fn literals_past_tlc(&self, found: &mut Vec<i128>) {
        if let Computation::Integer(n) | Computation::Coefficient(n, _) = self {
            if *n > i128::from(i32::MAX) || *n < i128::from(i32::MIN) {
                found.push(*n);
            }
        }
        for part in self.parts() {
            part.literals_past_tlc(found);
        }
    }

    /// Each integer it writes as a literal: what a self-composition draws
    /// the identities its viewer may be from (docs/adr/0151, step 4 of its
    /// order).
    pub fn integer_literals(&self, found: &mut BTreeSet<i128>) {
        if let Computation::Integer(n) = self {
            found.insert(*n);
        }
        for part in self.parts() {
            part.integer_literals(found);
        }
    }

    /// Each text it writes as a literal, which no id the machine generates
    /// may begin as (docs/adr/0156, D17).
    pub fn text_literals(&self, found: &mut BTreeSet<String>) {
        if let Computation::Text(text) = self {
            found.insert(text.clone());
        }
        for part in self.parts() {
            part.text_literals(found);
        }
    }

    /// Each member of a JSON object of no schema it reads, added to `found`:
    /// what a judgement holds the exploration's values to
    /// ([`super::json_object::unexplored`]).
    pub fn member_reads(&self, found: &mut BTreeSet<MemberRead>) {
        if let Computation::JsonMember { read, .. } = self {
            found.insert(read.clone());
        }
        for part in self.parts() {
            part.member_reads(found);
        }
    }

    /// Whether it joins texts one of which is no literal, which spell a text
    /// no literal of the document is: an id the machine generates is kept
    /// apart from every such text by a code point no literal holds
    /// (docs/adr/0156, D17, amended 2026-12-09).
    pub fn joins(&self) -> bool {
        matches!(self, Computation::Join(_)) || self.parts().into_iter().any(Computation::joins)
    }
}

/// The type of a text, as Snowcat writes it: its code points.
pub const TEXT_TYPE: &str = "Seq(Int)";

/// The type of a byte string, as Snowcat writes it: its bytes.
pub const BYTES_TYPE: &str = "Seq(Int)";

/// The Apalache type of a JSON object of no schema: the function from the name
/// of each member of its first level to its canonical text (docs/adr/0163,
/// "Amendment (2026-12-27)", V5).
pub const JSON_OBJECT_TYPE: &str = "(Seq(Int) -> Seq(Int))";

/// A byte string written as the sequence of its bytes (Values.tla's form of
/// a byte string): `<<2, 62, 128>>` for `02 3E 80`.
pub fn byte_sequence(bytes: &[u8]) -> String {
    let each: Vec<String> = bytes.iter().map(u8::to_string).collect();
    format!("<<{}>>", each.join(", "))
}

/// The name of the table of `form` in a module whose definitions are named
/// `prefix`: the function from each text the form is applied to to what it
/// answers of it ([`super::text_forms`]).
pub fn form_table(prefix: &str, form: NormalForm) -> String {
    format!("{prefix}TextForm_{}", form.name())
}

/// The name of the table of the build's check of `regexp(t)` in a module
/// whose definitions are named `prefix`: the function from each text
/// `regexp` is applied to to the failure it answers of it, the empty text
/// where it answers none ([`super::text_forms::written_regexps`]).
pub fn regexp_table(prefix: &str) -> String {
    format!("{prefix}RegexpMade")
}

/// A text written as the sequence of its code points (Values.tla's form of
/// a text): `<<104, 105>>` for `hi`.
pub fn code_points(text: &str) -> String {
    let points: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
    format!("<<{}>>", points.join(", "))
}

/// The code points `.` reads in a regular expression: every scalar value but
/// line feed and carriage return (docs/adr/0149, D2; XSD-2, section F.1).
const DOT: [(u32, u32); 4] = [(0, 0x09), (0x0B, 0x0C), (0x0E, 0xD7FF), (0xE000, 0x10_FFFF)];

/// The Thompson automaton over code points the build compiles a regular
/// expression into (docs/adr/0149, D2), as Values.tla's `RegexpTest` reads
/// it: each class expanded from the pinned Unicode data into the ranges of
/// its code points (`sce_rust_regexp::Compiled::expanded`), the construction
/// every lane's walk is built from, so the model tests the lanes' language.
/// Its states are numbered from 0 here and from 1 in TLA+.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Automaton {
    /// The ranges of the code points each state reads, none for a state that
    /// reads nothing or goes on to no state.
    reads: Vec<Vec<(u32, u32)>>,
    /// The state each state goes on to once it has read, none for one that
    /// reads nothing.
    next: Vec<Option<usize>>,
    /// The states each state reaches reading nothing, itself among them.
    closure: Vec<BTreeSet<usize>>,
    start: usize,
    accept: usize,
}

impl Automaton {
    /// The automaton `expanded` is.
    pub fn of(expanded: &Expanded) -> Automaton {
        let states = expanded.states();
        let ranges: Vec<(u32, u32)> = expanded.ranges().collect();
        let classes: Vec<(u32, u32)> = expanded.classes().collect();
        // An out-edge to no state of the automaton is none.
        let to = |state: u32| Some(state as usize).filter(|at| *at < states);
        let mut reads = Vec::with_capacity(states);
        let mut next = Vec::with_capacity(states);
        let mut splits: Vec<Vec<usize>> = Vec::with_capacity(states);
        for step in expanded.steps() {
            let (read, after, split) = match step {
                Step::CodePoint { code_point, next } => {
                    (vec![(code_point, code_point)], to(next), Vec::new())
                }
                Step::Dot { next } => (DOT.to_vec(), to(next), Vec::new()),
                Step::Class { class, next } => {
                    let read = classes
                        .get(class as usize)
                        .and_then(|&(first, len)| {
                            ranges.get(first as usize..(first as usize + len as usize))
                        })
                        .map(<[(u32, u32)]>::to_vec)
                        .unwrap_or_default();
                    (read, to(next), Vec::new())
                }
                Step::Split { first, second } => (
                    Vec::new(),
                    None,
                    [first, second].into_iter().filter_map(to).collect(),
                ),
                Step::Accept => (Vec::new(), None, Vec::new()),
            };
            reads.push(if after.is_some() { read } else { Vec::new() });
            next.push(after);
            splits.push(split);
        }
        let closure = (0..states).map(|state| reached(state, &splits)).collect();
        Automaton {
            reads,
            next,
            closure,
            start: expanded.start() as usize,
            accept: expanded.accept() as usize,
        }
    }

    /// The automaton as the first five arguments of Values.tla's
    /// `RegexpTest`: what each state reads, where it goes on to (0 for
    /// none), what it reaches reading nothing, and the start and accepting
    /// states, each state numbered from 1.
    pub fn arguments(&self) -> String {
        let set = |items: Vec<String>| format!("{{{}}}", items.join(", "));
        let reads: Vec<String> = self
            .reads
            .iter()
            .map(|ranges| {
                set(ranges
                    .iter()
                    .map(|(first, last)| format!("<<{first}, {last}>>"))
                    .collect())
            })
            .collect();
        let next: Vec<String> = self
            .next
            .iter()
            .map(|to| to.map_or(0, |to| to + 1).to_string())
            .collect();
        let closure: Vec<String> = self
            .closure
            .iter()
            .map(|states| set(states.iter().map(|state| (state + 1).to_string()).collect()))
            .collect();
        format!(
            "<<{}>>, <<{}>>, <<{}>>, {}, {}",
            reads.join(", "),
            next.join(", "),
            closure.join(", "),
            self.start + 1,
            self.accept + 1
        )
    }
}

#[cfg(test)]
impl Automaton {
    /// Whether `text` is in the language (`search` false) or holds a part
    /// that is (`search` true), read as Values.tla's `RegexpTest` reads the
    /// automaton: the states reached reading nothing from the start, then
    /// for each code point the closures of the states a state that reads it
    /// goes on to, the start's closure added at each code point of a search.
    fn accepts(&self, search: bool, text: &str) -> bool {
        let start = &self.closure[self.start];
        let mut states = start.clone();
        let mut found = states.contains(&self.accept);
        for c in text.chars().map(u32::from) {
            let mut after: BTreeSet<usize> = BTreeSet::new();
            for &state in &states {
                let reads = self.reads[state]
                    .iter()
                    .any(|&(first, last)| (first..=last).contains(&c));
                if let (true, Some(to)) = (reads, self.next[state]) {
                    after.extend(self.closure[to].iter().copied());
                }
            }
            if search {
                after.extend(start.iter().copied());
            }
            found = found || after.contains(&self.accept);
            states = after;
        }
        if search {
            found
        } else {
            states.contains(&self.accept)
        }
    }
}

/// The states `from` reaches through the splits `splits` names of each
/// state, reading nothing: `from` itself and every state a split it reaches
/// goes on to.
fn reached(from: usize, splits: &[Vec<usize>]) -> BTreeSet<usize> {
    let mut seen = BTreeSet::from([from]);
    let mut pending = vec![from];
    while let Some(state) = pending.pop() {
        for &to in splits.get(state).into_iter().flatten() {
            if seen.insert(to) {
                pending.push(to);
            }
        }
    }
    seen
}

/// The field of the datamodel the model holds the turn's instant under,
/// `_x.now_ms` (docs/adr/0172, D3 and D6), where the exploration names the
/// moments a turn may open at: no `<data>` of a document is held under it,
/// since a variable's id does not begin with `_` and a document that
/// declares one is refused where it is read (docs/adr/0213).
pub const INSTANT_DATA: &str = "_x_now_ms";

/// The type of `null` before a place gives it one: absent, of any element.
pub const ABSENT_TYPE: &str = "Absent(UNIT) | Present(a)";

/// The path that reads the origin of the event being processed
/// (docs/adr/0214, the amendment of 2026-12-09, S15).
const EVENT_ORIGIN: &str = "_event.origin";

/// The data of the event a condition or a block reads: the kind of each
/// field its schema declares, in the schema's order, how the record of them
/// is read from the event, and the schema's name.
#[derive(Debug, Clone, Copy)]
pub struct Payload<'p> {
    pub fields: &'p [(String, Held)],
    pub record: &'p str,
    pub schema: &'p str,
    /// The document of the schema ([`Held::Record`]'s identity).
    pub identity: &'p str,
}

impl<'p> Payload<'p> {
    /// The kind of the field `name`, where the schema declares it.
    fn field(&self, name: &str) -> Option<&'p Held> {
        self.fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, held)| held)
    }
}

/// What an event whose schema declares fields carries, as the model holds it.
#[derive(Debug, Clone, Copy)]
pub enum Carried<'p> {
    /// The record of its schema's fields.
    Held(Payload<'p>),
    /// Nothing: a field of the schema has no form.
    LeftOut(&'p LeftOut),
}

/// A variable a `<foreach>` binds in its body, as an expression of the body
/// reads it: the term the model's fold names it by, and its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub term: String,
    pub held: Held,
}

/// The variables the loops around an expression bind, by the name the
/// document gives each.
pub type Locals = BTreeMap<String, Local>;

/// The variables of no loop: what an expression outside every `<foreach>`
/// reads.
pub static NO_LOCALS: Locals = BTreeMap::new();

/// The views with a viewer of an expression read where the document holds
/// none ([`Reading::viewed`]).
pub static NO_VIEWS: BTreeSet<String> = BTreeSet::new();

/// The calls of an expression that hand an algorithm a record, a list, a
/// union or a map the document keeps, or a value of an enum, as the
/// expression every lane's judge types writes them
/// ([`crate::forge::type_ctx::StaticScope::rewrite_state_calls`]): the call
/// under a name that says how each such argument is held, and the argument
/// under a name that stands in its place.
#[derive(Debug, Clone, Copy)]
pub struct StateCalls<'r> {
    /// Every such call the document makes, by the name the expression gives
    /// it, with the alias the document imports its algorithm under.
    pub names: &'r [StateCallName],
    /// Each argument the expression hands whole, by the name that stands in
    /// its place, with what the document wrote there.
    pub args: &'r [StateArg],
}

/// The calls of an expression that hands no algorithm a value the document
/// keeps: what an algorithm's own body reads.
pub const NO_STATE_CALLS: StateCalls<'static> = StateCalls {
    names: &[],
    args: &[],
};

impl<'r> StateCalls<'r> {
    /// The alias the document imports the algorithm under that a call by
    /// `name` calls: the alias of the call `name` stands for, and `name`
    /// itself where it stands for none.
    fn alias<'n>(&self, name: &'n str) -> &'n str
    where
        'r: 'n,
    {
        self.names
            .iter()
            .find(|call| call.name == name)
            .map_or(name, |call| call.alias.as_str())
    }

    /// The argument `name` stands in the place of, where it stands in one.
    fn argument(&self, name: &str) -> Option<&'r StateArg> {
        self.args.iter().find(|arg| arg.placeholder == name)
    }
}

/// What an expression of a document reads, beside its literals.
#[derive(Debug, Clone, Copy)]
pub struct Reading<'r> {
    /// Each `<data>` the model holds, by id, with its kind.
    pub variables: &'r BTreeMap<String, Held>,
    /// Each `<data>` declared with no form the model holds, refused where it
    /// is declared.
    pub unheld: &'r BTreeSet<String>,
    /// Each `<data>` that holds a view with a viewer, whose value is one per
    /// viewer and no field of the data (docs/adr/0151, D9; [`NO_VIEWS`] where
    /// the document holds none).
    pub viewed: &'r BTreeSet<String>,
    /// Each input's id (docs/adr/0172, D1).
    pub inputs: &'r [String],
    /// The event's data, where the expression stands on a transition whose
    /// event's schema declares fields.
    pub payload: Option<Carried<'r>>,
    /// How the origin of the event being processed is read from it
    /// (`_event.origin`), where the model's events carry one
    /// (docs/adr/0214, the amendment of 2026-12-09, S15).
    pub origin: Option<&'r str>,
    /// The id of every state.
    pub states: &'r BTreeSet<String>,
    /// The enums the document imports, by alias.
    pub enums: &'r BTreeMap<String, EnumModel>,
    /// The types the document imports, by alias, each read in its own
    /// document's scope: what names the document of an enum a variant is of
    /// ([`enum_identity`]).
    pub types: &'r TypeScope,
    /// The algorithms the document imports, by the alias it calls each by:
    /// the operator each is written as, or why it has none.
    pub algorithms: &'r Callees,
    /// The variables the loops around the expression bind
    /// ([`NO_LOCALS`] outside every loop).
    pub locals: &'r Locals,
    /// The calls of the expression that hand an algorithm a value the
    /// document keeps ([`NO_STATE_CALLS`] where it makes none).
    pub state: StateCalls<'r>,
}

impl<'r> Reading<'r> {
    /// The event's data, where the model holds it.
    fn payload_held(&self) -> Option<Payload<'r>> {
        match self.payload {
            Some(Carried::Held(payload)) => Some(payload),
            Some(Carried::LeftOut(_)) | None => None,
        }
    }
}

/// Why an expression has no computation here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untranslated {
    /// It computes a binary floating number (`Construct::Real`).
    Real,
    /// It reads the input of this id (docs/adr/0172, D1).
    Input(String),
    /// It reads the turn's instant, `_x.now_ms` (docs/adr/0172, D3), of
    /// which the exploration names no moment.
    Instant,
    /// What it holds that has no translation, and why.
    Why(String),
}

fn why(reason: impl Into<String>) -> Untranslated {
    Untranslated::Why(reason.into())
}

/// How an expression is read into what it computes: [`computation`] for a
/// value some place reads, [`logged`] for the expression of a `<log>`.
pub type Reader =
    for<'e, 'r, 'd> fn(&'e TypedExpr, &'r Reading<'d>) -> Result<Computation, Untranslated>;

/// `expr`, the expression of a `<log>`, as what the model computes of it
/// (docs/adr/0156, D17, amended 2026-12-09). A `<log>` changes no value of
/// the datamodel and its text is shown to no one, so what the model keeps of
/// it is whether computing it fails, which raises error.execution and ends
/// the block. A join of texts fails only where an operand fails: the text of
/// a text is itself and of an integer its decimal digits, and no lane bounds
/// a logged text (the one that joins into a buffer sizes it from its
/// operands' bounds). So a concatenation is its operands, the nested joins
/// among them taken apart too, computed in order ([`Computation::Evaluated`]),
/// and an operand no lowering carries into a text is refused in the words
/// every lowering refuses it by. Any other expression is [`computation`]
/// of it.
pub fn logged(expr: &TypedExpr, reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    if crate::forge::expr::concatenation_operands(expr).is_none() {
        return computation(expr, reading);
    }
    let mut parts = Vec::new();
    logged_parts(expr, reading, &mut parts)?;
    Ok(Computation::Evaluated(parts))
}

/// Each operand of the join `expr`, in the order it is computed, onto
/// `into`: a join among them taken apart in turn ([`logged`]).
fn logged_parts(
    expr: &TypedExpr,
    reading: &Reading<'_>,
    into: &mut Vec<Computation>,
) -> Result<(), Untranslated> {
    let Some(operands) = crate::forge::expr::concatenation_operands(expr) else {
        if let Some(what) = crate::forge::expr::concatenation_refuses(expr.ty) {
            return Err(why(format!(
                "a concatenation of texts with {what}, whose text is not the same on every lane"
            )));
        }
        into.push(computation(expr, reading)?);
        return Ok(());
    };
    for operand in operands {
        logged_parts(operand, reading, into)?;
    }
    Ok(())
}

/// `expr` as what it computes over `reading`, or why it has no computation.
pub fn computation(expr: &TypedExpr, reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    if matches!(
        expr.ty,
        InferredType::Float { .. } | InferredType::UntypedFloat
    ) {
        return Err(Untranslated::Real);
    }
    match &expr.kind {
        // docs/adr/0162, D13: an operation of decimals, of coefficients. The
        // caller settled the tree into the steps that compute it
        // ([`crate::forge::expr::settled`]), so no operation stands unsettled.
        ExprKind::Decimal { op, operands } => match op {
            DecimalOp::Settled(step, _) => decimal_terms::step(expr, *step, operands, reading),
            _ => Err(why(format!(
                "{} of a decimal, which is settled into no step",
                op.name()
            ))),
        },
        ExprKind::NumberLit(written) => integer_literal(written)
            .map(Computation::Integer)
            .ok_or_else(|| why(format!("`{written}` is no integer"))),
        ExprKind::BoolLit(value) => Ok(Computation::Boolean(*value)),
        ExprKind::Ident(name) => match reading.state.argument(name) {
            Some(arg) => state_argument(arg, reading),
            None => named(name, reading),
        },
        ExprKind::Member { object, property } => member(expr, object, property, reading),
        ExprKind::Unary { op, operand } => match op {
            UnaryOp::Not => Ok(Computation::Not(boxed(operand, reading)?)),
            UnaryOp::Pos => computation(operand, reading),
            UnaryOp::Neg => match computation(operand, reading)? {
                // A literal's sign is part of the literal.
                Computation::Integer(n) if matches!(operand.kind, ExprKind::NumberLit(_)) => {
                    Ok(Computation::Integer(-n))
                }
                value => Ok(Computation::Checked(
                    Operation::Neg,
                    width_of(expr)?,
                    vec![value],
                )),
            },
            UnaryOp::BitNot => Ok(Computation::Checked(
                Operation::BitNot,
                width_of(expr)?,
                vec![computation(operand, reading)?],
            )),
        },
        ExprKind::Binary { op, left, right } => binary(*op, expr, left, right, reading),
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => Ok(Computation::Choose(
            boxed(condition, reading)?,
            boxed(consequent, reading)?,
            boxed(alternate, reading)?,
        )),
        ExprKind::Call { callee, args, .. } => call(callee, args, reading),
        ExprKind::Total { op, left, right } => {
            let width = width_of(expr)?;
            match op {
                TotalOp::Ring(ring, rule) => {
                    let mut operands = vec![computation(left, reading)?];
                    if let Some(right) = right {
                        operands.push(computation(right, reading)?);
                    }
                    let operation = match rule {
                        OverflowRule::Wrapping => Operation::Wrapping(*ring),
                        OverflowRule::Saturating => Operation::Saturating(*ring),
                    };
                    Ok(Computation::Checked(operation, width, operands))
                }
                TotalOp::Lattice(lattice) => match right {
                    Some(right) => Ok(Computation::Lattice(
                        *lattice,
                        boxed(left, reading)?,
                        boxed(right, reading)?,
                    )),
                    None => Err(why("`max` or `min` of one operand")),
                },
            }
        }
        ExprKind::Checked {
            op, left, right, ..
        } => {
            let operation = match op {
                CheckedOp::Add => Operation::Add,
                CheckedOp::Sub => Operation::Sub,
                CheckedOp::Mul => Operation::Mul,
                CheckedOp::Div => Operation::Quot,
                CheckedOp::Rem => Operation::Rem,
                CheckedOp::Neg => Operation::Neg,
                CheckedOp::Narrow => Operation::Store,
                CheckedOp::Shl => Operation::Shl,
                CheckedOp::Shr => Operation::Shr,
                CheckedOp::UShr => Operation::Ushr,
                CheckedOp::Index => {
                    return match right {
                        Some(index) => indexed(left, index, reading),
                        None => Err(why("an index of no position")),
                    };
                }
            };
            let mut operands = vec![computation(left, reading)?];
            if let Some(right) = right {
                operands.push(computation(right, reading)?);
            }
            Ok(Computation::Checked(operation, width_of(expr)?, operands))
        }
        ExprKind::StringLit { value } => Ok(Computation::Text(value.clone())),
        ExprKind::BytesLit { bytes } => Ok(Computation::Bytes(bytes.clone())),
        ExprKind::BytesView { .. } => Err(why(
            "a text read as its UTF-8 bytes, whose form (docs/adr/0156, D17) no translation \
             writes yet",
        )),
        ExprKind::Index { object, index } => indexed(object, index, reading),
        // docs/adr/0055: the absent value of the optional value the place it
        // lands in, or the value it is compared with, holds.
        ExprKind::NullLit => Ok(Computation::Absent),
        ExprKind::Raw(text) => Err(why(format!("`{text}`, which no translation reads"))),
    }
}

/// What the name `name` reads: a variable a loop around the expression
/// binds, a `<data>` the model holds, or why it reads no value here.
fn named(name: &str, reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    // A loop's variable is a name nothing else in scope means: the data
    // model's judge refuses one that hides another.
    if let Some(local) = reading.locals.get(name) {
        Ok(Computation::Local {
            term: local.term.clone(),
            held: local.held.clone(),
        })
    } else if reading.variables.contains_key(name) {
        Ok(Computation::Data(name.to_string()))
    } else if reading.inputs.iter().any(|id| id == name) {
        Err(Untranslated::Input(name.to_string()))
    } else if reading.viewed.contains(name) {
        Err(why(format!(
            "`{name}` holds the value of a view with a viewer, one value per viewer, which is no \
             field of the data an expression of the machine reads (docs/adr/0151, D9)"
        )))
    } else if reading.unheld.contains(name) {
        Err(why(format!(
            "`{name}` holds a value the model refuses where it is declared"
        )))
    } else {
        Err(why(format!("`{name}` is no <data> of the document")))
    }
}

/// The value an algorithm is handed whole ("State an algorithm takes and
/// gives back" of docs/SCE_ACCEPTED_SUBSET.md), which the data model's judge
/// has held to the type the algorithm takes: a `<data>` or a loop's item by
/// its name, the event's data as the record it is, or `null`. A record handed
/// where the algorithm takes an optional record is the present value of one
/// (docs/adr/0055, step 9), and an optional record `<data>` the value it is.
fn state_argument(arg: &StateArg, reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    let value = match arg.code {
        'n' => return Ok(Computation::Absent),
        'p' => event_data(reading)?,
        // A name, however it is parenthesised.
        _ => named(
            arg.written
                .trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace()),
            reading,
        )?,
    };
    Ok(
        if matches!(arg.slot, StaticSlot::OptionalRecord(_)) && arg.code != 'o' {
            Computation::Present(Box::new(value))
        } else {
            value
        },
    )
}

/// `object[index]`: the byte of a byte string or the element of a list at
/// the index, each failing out-of-range outside it, or the value a map holds
/// at the key, failing out-of-range where it holds none (docs/adr/0108, D3).
/// A set holds its keys alone, and what is no such value is named.
fn indexed(
    object: &TypedExpr,
    index: &TypedExpr,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let of = computation(object, reading)?;
    match of.held(reading) {
        Some(Held::List { .. }) => Ok(Computation::ElementAt(Box::new(of), boxed(index, reading)?)),
        Some(Held::Map { key, .. }) => {
            let at = key_of(&key, index, reading)?;
            Ok(Computation::ValueAt(Box::new(of), Box::new(at)))
        }
        Some(Held::Set { .. }) => Err(why(
            "a key of a set read as a value: a set holds its keys alone, and `has` asks for one",
        )),
        Some(Held::Bytes { .. }) => Ok(Computation::ByteAt(Box::new(of), boxed(index, reading)?)),
        _ if is_byte_string(object.ty) => {
            Ok(Computation::ByteAt(Box::new(of), boxed(index, reading)?))
        }
        _ => Err(why(
            "an index into a value that is no byte string, list or map the model holds",
        )),
    }
}

/// `key` read as a key of the kind `kind` a map or a set holds its keys as
/// ([`key_fitted`]).
fn key_of(
    kind: &Held,
    key: &TypedExpr,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let value = computation(key, reading)?;
    key_fitted(
        kind,
        &value,
        value.held(reading).as_ref(),
        &value.snowcat(reading),
    )
    .map_err(why)
}

/// `value`, of the kind `held` where it has one and of the type `ty`, as a
/// key of the kind `kind` a map or a set holds its keys as: the value itself
/// where it is one as it stands ([`fitted_value`]), a literal of the kind
/// among them. A key that would have to be held to the kind where it is read
/// (an integer of another width, a text or a byte string of a longer bound)
/// is named: a key is compared with the keys held, and no rule of the lanes
/// this model writes says what a key outside the kind is compared as.
pub fn key_fitted(
    kind: &Held,
    value: &Computation,
    held: Option<&Held>,
    ty: &str,
) -> Result<Computation, String> {
    let stored = |fitted: &Computation| {
        matches!(
            fitted,
            Computation::StoreText(..)
                | Computation::StoreBytes(..)
                | Computation::Checked(Operation::Store, ..)
        )
    };
    match fitted_value(kind, value, held, ty) {
        Some(fitted) if fitted == *value || !stored(&fitted) => Ok(fitted),
        Some(_) => Err(format!(
            "a key held to a {} where it is read, whose form (docs/adr/0156, D17) no \
             translation writes yet",
            kind.word()
        )),
        None => Err(format!("a key that is no {}", kind.word())),
    }
}

/// Whether a value of the type is a byte string the model holds as the
/// sequence of its bytes: a `bytes` value, or a buffer an algorithm builds
/// one in.
fn is_byte_string(ty: InferredType) -> bool {
    matches!(ty, InferredType::Bytes | InferredType::BytesBuffer)
}

/// [`computation`] of a node, boxed as an operand of another.
fn boxed(node: &TypedExpr, reading: &Reading<'_>) -> Result<Box<Computation>, Untranslated> {
    computation(node, reading).map(Box::new)
}

/// The number an integer literal written in any base the expression language
/// reads denotes, its digit separators dropped.
fn integer_literal(written: &str) -> Option<i128> {
    let digits: String = written.chars().filter(|c| *c != '_').collect();
    crate::forge::model::parse_int_literal(&digits)
}

/// The width a node is typed at, or why an integer operation has none.
fn width_of(node: &TypedExpr) -> Result<Width, Untranslated> {
    Width::of_inferred(node.ty).ok_or_else(|| {
        why("an integer operation of no width: neither operand is a value of a typed place")
    })
}

/// A value of no form, in the words that name its kind.
pub fn unheld_words(unheld: Unheld) -> String {
    match unheld {
        Unheld::Real => "a binary floating number, which the model holds no form of".to_string(),
        Unheld::Inductive => {
            "a value of a recursive type, whose form no translation writes yet".to_string()
        }
        Unheld::Kind(reason) => reason.to_string(),
    }
}

/// The field that leaves an event's data out of the model, and its kind.
pub fn left_out_field(left_out: &LeftOut) -> String {
    let (field, unheld) = left_out.cause();
    format!("`{field}` holds {}", unheld_words(unheld))
}

/// Why the data of an event is left out of the model: the field of no form.
fn left_out_words(left_out: &LeftOut) -> String {
    format!(
        "the model holds none of the event's data, whose field {}",
        left_out_field(left_out)
    )
}

/// The event's data read whole, `_event.data`.
fn event_data(reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    let data = crate::forge::event_schema_check::EVENT_DATA_PATH;
    match reading.payload {
        Some(Carried::Held(payload)) => Ok(Computation::PayloadRecord(payload.record.to_string())),
        Some(Carried::LeftOut(left_out)) => Err(why(format!(
            "`{data}` is not held: {}",
            left_out_words(left_out)
        ))),
        None => Err(why(format!(
            "`{data}` reads no event's data the model holds"
        ))),
    }
}

/// The field `name` of the event's data. One its schema declares and the model
/// leaves out is refused by the kind that has no form, its own or that of the
/// field it is left out with.
fn event_field(name: &str, reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    let data = crate::forge::event_schema_check::EVENT_DATA_PATH;
    let undeclared = || {
        Err(why(format!(
            "`{data}.{name}` reads no field of the event's data the model holds"
        )))
    };
    match reading.payload {
        Some(Carried::Held(payload)) if payload.field(name).is_some() => Ok(Computation::Payload {
            record: payload.record.to_string(),
            field: name.to_string(),
        }),
        Some(Carried::LeftOut(left_out)) => match left_out.field(name) {
            Some(Some(unheld)) => Err(why(format!(
                "`{data}.{name}` holds {}",
                unheld_words(unheld)
            ))),
            Some(None) => Err(why(format!(
                "`{data}.{name}` is not held: {}",
                left_out_words(left_out)
            ))),
            None => undeclared(),
        },
        Some(Carried::Held(_)) | None => undeclared(),
    }
}

/// A member: the event's data or a field of it, a variant of an enum, the
/// turn's instant, a field of a record, a union's tag or a field of its case,
/// or the value of an optional value.
fn member(
    expr: &TypedExpr,
    object: &TypedExpr,
    property: &str,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let data = crate::forge::event_schema_check::EVENT_DATA_PATH;
    if let Some(path) = crate::forge::expr::dotted_path(expr) {
        if path == crate::forge::expr::TURN_INSTANT {
            // docs/adr/0172, D6: the moment the turn opened at, chosen as it
            // opened where the exploration names the moments, held under
            // its own field of the datamodel.
            return if reading.variables.contains_key(INSTANT_DATA) {
                Ok(Computation::Data(INSTANT_DATA.to_string()))
            } else {
                Err(Untranslated::Instant)
            };
        }
        // docs/adr/0116, "Amendment of 2026-12-25", item 10: the model holds no
        // position of a journal, so a document that reads the one its session
        // has taken in is refused by it, by its name.
        if path == crate::forge::expr::SESSION_POSITION {
            return Err(why(format!(
                "`{path}` reads the position a session has taken in of the journals its machine \
                 follows, and the model holds no position of a journal"
            )));
        }
        // docs/adr/0240, D2: the invokeid a document reads is the id of the
        // request the event is, which no event of the model carries: a model
        // of the document is refused by it, by its name.
        if path == crate::forge::static_lowering::EVENT_INVOKEID {
            return Err(why(format!(
                "`{path}` reads the invokeid of an event, which the events of the model carry \
                 none of"
            )));
        }
        if path == EVENT_ORIGIN {
            return match reading.origin {
                Some(read) => Ok(Computation::Origin(read.to_string())),
                None => Err(why(format!(
                    "`{EVENT_ORIGIN}` reads the origin of an event, which the events of the \
                     model carry none of"
                ))),
            };
        }
        if path == data {
            return event_data(reading);
        }
    }
    if crate::forge::expr::dotted_path(object).as_deref() == Some(data) {
        return event_field(property, reading);
    }
    if let ExprKind::Ident(alias) = &object.kind {
        if let Some(model) = reading
            .enums
            .get(alias)
            .filter(|_| !reading.variables.contains_key(alias))
        {
            if model
                .variants
                .iter()
                .any(|variant| variant.name == property)
            {
                return Ok(Computation::Variant {
                    alias: alias.clone(),
                    name: property.to_string(),
                });
            }
            return Err(why(format!(
                "`{alias}.{property}` is no variant of the enum"
            )));
        }
    }
    if object.ty == InferredType::Str {
        return Err(why(format!("`.{property}` of a text, {TEXT_FUNCTION}")));
    }
    let inner = computation(object, reading)?;
    match inner.held(reading) {
        Some(Held::Record { alias, fields, .. }) => {
            if fields.iter().any(|(field, _)| field == property) {
                Ok(Computation::Field(Box::new(inner), property.to_string()))
            } else {
                Err(why(format!(
                    "`{property}` is no field of the record `{alias}`"
                )))
            }
        }
        Some(held @ Held::Union { .. }) => union_member(inner, &held, property),
        Some(Held::Optional(_)) if property == crate::forge::expr::OPTIONAL_VALUE => {
            Ok(Computation::Value(Box::new(inner)))
        }
        _ => Err(why(format!(
            "`.{property}` of a value that is no record, union or optional value the model \
             holds"
        ))),
    }
}

/// A member of the union `held`, the value `union` computes: its tag, or a
/// field of its case, read through every case that declares it, each of one
/// kind. The data model's judge has refused a read of a field where no test
/// proves the union in one of those cases (docs/adr/0092, section 6.1).
fn union_member(
    union: Computation,
    held: &Held,
    property: &str,
) -> Result<Computation, Untranslated> {
    let Held::Union {
        alias, tag, cases, ..
    } = held
    else {
        return Err(why(format!("`.{property}` of a value that is no union")));
    };
    if property == tag {
        return Ok(Computation::Tag(
            Box::new(union),
            cases.iter().map(|case| case.variant.clone()).collect(),
        ));
    }
    let declaring: Vec<&HeldCase> = cases
        .iter()
        .filter(|case| case.field(property).is_some())
        .collect();
    let Some(kind) = declaring.first().and_then(|case| case.field(property)) else {
        return Err(why(format!(
            "`{property}` is no field of a case of the union `{alias}`"
        )));
    };
    if !declaring.iter().all(|case| {
        case.field(property)
            .is_some_and(|field| of_one_form(field, kind))
    }) {
        return Err(why(format!(
            "`{property}` is a field the cases of the union `{alias}` declare of two kinds"
        )));
    }
    Ok(Computation::CaseField {
        union: Box::new(union),
        cases: declaring.iter().map(|case| case.variant.clone()).collect(),
        field: property.to_string(),
    })
}

/// A call: `In(id)`, whose id is written as a literal, `len(v)`, a call of an
/// imported algorithm the model writes as an operator, and `has(c, k)` of a
/// map or a set where the document imports no algorithm of that name; every
/// other call is named.
fn call(
    callee: &TypedExpr,
    args: &[TypedExpr],
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let name = match &callee.kind {
        ExprKind::Ident(name) | ExprKind::Raw(name) => name.as_str(),
        _ => return Err(why("a call of a value that is no name")),
    };
    // A call that hands the algorithm a value the document keeps is written
    // under a name that says how each is held: the algorithm is its alias's.
    let name = reading.state.alias(name);
    if name == "In" {
        return match args {
            [TypedExpr {
                kind: ExprKind::StringLit { value },
                ..
            }] if reading.states.contains(value) => Ok(Computation::In(value.clone())),
            [TypedExpr {
                kind: ExprKind::StringLit { value },
                ..
            }] => Err(why(format!(
                "`In('{value}')` names no state of the document"
            ))),
            _ => Err(why(
                "`In()` of a value that is no state's id written as a literal",
            )),
        };
    }
    // `len(v)`: the bytes of a byte string, the UTF-8 bytes of a text
    // (docs/adr/0187, D1), or how many a list, a map or a set holds.
    if name == "len" {
        return match args {
            [arg] if is_byte_string(arg.ty) => Ok(Computation::Length {
                of: boxed(arg, reading)?,
                text: false,
            }),
            [arg] if matches!(arg.ty, InferredType::Str | InferredType::TextBuffer) => {
                Ok(Computation::Length {
                    of: boxed(arg, reading)?,
                    text: true,
                })
            }
            [arg] => {
                let of = computation(arg, reading)?;
                match of.held(reading) {
                    Some(Held::List { .. } | Held::Map { .. } | Held::Set { .. }) => {
                        Ok(Computation::Length {
                            of: Box::new(of),
                            text: false,
                        })
                    }
                    _ => Err(why(LEN_OF_NO_LENGTH)),
                }
            }
            _ => Err(why(LEN_OF_OTHER_THAN_ONE)),
        };
    }
    // `matches(t, r)` and `search(t, r)` (docs/adr/0149, D1), the
    // vocabulary's whatever the document imports.
    if let Some(test) = crate::forge::regexp_literal::test_named(name) {
        return text_test(test, args, reading);
    }
    // `nfc`, `nfkc` and their tests (docs/adr/0188, D1 and D2), the
    // vocabulary's whatever the document imports.
    if let Some(form) = NormalForm::named(name) {
        return normal_form(form, args, reading);
    }
    // `regexp(t)` (docs/adr/0149, D3), the vocabulary's whatever the document
    // imports.
    if name == crate::forge::expr::REGEXP_MADE {
        return regexp_made(args, reading);
    }
    // `member(v, 'name')` (docs/adr/0163, "Amendment (2026-12-25)", A3), the
    // vocabulary's whatever the document imports.
    if name == MEMBER_READ {
        return json_member(args, reading);
    }
    // An imported algorithm: the operator its body is written as, of its
    // arguments, or the reason its body has none.
    match reading.algorithms.get(name) {
        Some(Ok(callee)) => {
            return Ok(Computation::Call {
                operator: callee.operator.clone(),
                args: args
                    .iter()
                    .map(|arg| computation(arg, reading))
                    .collect::<Result<Vec<_>, _>>()?,
                returns: callee.returns.clone(),
            });
        }
        Some(Err(reason)) => return Err(why(format!("a call of `{name}`: {reason}"))),
        None => {}
    }
    // `has(c, k)`: whether a map or a set holds the key (docs/adr/0108, D3).
    if let ("has", [of, key]) = (name, args) {
        let of = computation(of, reading)?;
        return match of.held(reading) {
            Some(Held::Map { key: kind, .. }) => Ok(Computation::Has {
                of: Box::new(of),
                key: Box::new(key_of(&kind, key, reading)?),
                set: false,
            }),
            Some(Held::Set { key: kind, .. }) => Ok(Computation::Has {
                of: Box::new(of),
                key: Box::new(key_of(&kind, key, reading)?),
                set: true,
            }),
            _ => Err(why(
                "`has()` of a value that is no map or set the model holds",
            )),
        };
    }
    if args.iter().any(|arg| arg.ty == InferredType::Str) {
        return Err(why(format!(
            "a call of `{name}` on a text, {TEXT_FUNCTION}"
        )));
    }
    Err(why(format!(
        "a call of `{name}`, which no translation of the model writes yet"
    )))
}

/// `member(v, 'name')`: the read of the member `name` of the object `v`, with
/// where the object stands and how the document names it, by which a judgement
/// says what of the member no value of the exploration has.
fn json_member(args: &[TypedExpr], reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    let [object, TypedExpr {
        kind: ExprKind::StringLit { value: name },
        ..
    }] = args
    else {
        return Err(why(MEMBER_OF_NO_OBJECT));
    };
    let object = computation(object, reading)?;
    let Some(Held::JsonObject { bytes, .. }) = object.held(reading) else {
        return Err(why(MEMBER_OF_NO_OBJECT));
    };
    let read = MemberRead {
        name: name.clone(),
        of: place_words(&object),
        place: object_place(&object, reading),
    };
    Ok(Computation::JsonMember {
        of: Box::new(object),
        bytes,
        read,
    })
}

/// Why `member()` is refused of anything but an object of no schema and a name
/// written as a literal, which every lane's judge refuses first.
pub const MEMBER_OF_NO_OBJECT: &str = "`member()` of other than a JSON object of no schema the \
     model holds and a name written as a literal";

/// Where the object `value` reads stands: the field of a record, of a union or
/// of an event's data by the document that declares it, or a variable; none for
/// a value read from no place.
fn object_place(value: &Computation, reading: &Reading<'_>) -> Option<Place> {
    match value {
        Computation::Value(inner) | Computation::Present(inner) => object_place(inner, reading),
        Computation::Data(id) => Some(Place::variable(id)),
        Computation::Payload { field, .. } => reading
            .payload_held()
            .map(|payload| Place::field(payload.identity, field)),
        Computation::Field(holder, field)
        | Computation::CaseField {
            union: holder,
            field,
            ..
        } => match holder.held(reading)? {
            Held::Record { identity, .. } | Held::Union { identity, .. } => {
                Some(Place::field(&identity, field))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The object `value` reads, as the document names it.
fn place_words(value: &Computation) -> String {
    match value {
        Computation::Value(inner) => format!("{}.value", place_words(inner)),
        Computation::Present(inner) => place_words(inner),
        Computation::Data(id) => id.clone(),
        Computation::PayloadRecord(_) => "_event.data".to_string(),
        Computation::Payload { field, .. } => format!("_event.data.{field}"),
        Computation::Field(holder, field)
        | Computation::CaseField {
            union: holder,
            field,
            ..
        } => format!("{}.{field}", place_words(holder)),
        Computation::ValueAt(map, _) => format!("an entry of {}", place_words(map)),
        Computation::ElementAt(list, _) => format!("an element of {}", place_words(list)),
        _ => "a value".to_string(),
    }
}

/// `matches(t, r)` or `search(t, r)` (docs/adr/0149, D1): whether the text
/// `t` is, or holds a part that is, in the language of `r`, read by the
/// automaton the build compiles `r` into ([`Automaton`]). `r` is a literal
/// the build judges (docs/adr/0149, D2), or `regexp(t)` of one, and one it
/// refuses is named; a test against a value of `regexp[N]` (D3) is named as
/// one the model does not write.
fn text_test(
    test: Test,
    args: &[TypedExpr],
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let name = crate::forge::regexp_literal::test_name(test);
    let [text, regexp] = args else {
        return Err(why(format!(
            "`{name}()` of other than a text and a regular expression"
        )));
    };
    if !matches!(text.ty, InferredType::Str | InferredType::TextBuffer) {
        return Err(why(format!("`{name}()` of a value that is no text")));
    }
    // A value of `regexp[N]` is a language the run alone knows, which no
    // automaton the build writes into the model reads.
    let Some(value) = crate::forge::expr::tested_literal(regexp) else {
        return Err(why(format!(
            "`{name}()` of a regular expression that is no string literal (docs/adr/0149, D2)"
        )));
    };
    let compiled = crate::forge::regexp_literal::compiled(value).map_err(|_| {
        why(format!(
            "`{name}()` of a regular expression the build refuses (docs/adr/0149, D2)"
        ))
    })?;
    Ok(Computation::TextTest {
        automaton: Automaton::of(&compiled.expanded()),
        search: test == Test::Search,
        text: boxed(text, reading)?,
    })
}

/// `form` of the text `args` hands it (docs/adr/0188, D1 and D2): of a literal,
/// the text or the truth the build computes by the function a Rust machine
/// calls, as a join of literals is the literal it spells; of any other text,
/// what the table of the form answers of it, which the build computes over
/// every text the form is applied to (docs/adr/0156, D17, amended
/// 2026-12-09).
fn normal_form(
    form: NormalForm,
    args: &[TypedExpr],
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let name = form.name();
    let [text] = args else {
        return Err(why(format!("`{name}()` of other than one text")));
    };
    if !matches!(text.ty, InferredType::Str | InferredType::TextBuffer) {
        return Err(why(format!("`{name}()` of a value that is no text")));
    }
    Ok(match computation(text, reading)? {
        Computation::Text(literal) => match form.of(&literal) {
            Formed::Text(formed) => Computation::Text(formed),
            Formed::Truth(truth) => Computation::Boolean(truth),
        },
        of => Computation::NormalForm {
            form,
            of: Box::new(of),
        },
    })
}

/// `regexp(t)` (docs/adr/0149, D3): of a literal, the literal, which the build
/// checked where it is written; of any other text, the text where the table of
/// the build's check answers no failure of it, and the failure otherwise.
fn regexp_made(args: &[TypedExpr], reading: &Reading<'_>) -> Result<Computation, Untranslated> {
    let [text] = args else {
        return Err(why("`regexp()` of other than one text"));
    };
    if !matches!(text.ty, InferredType::Str | InferredType::TextBuffer) {
        return Err(why("`regexp()` of a value that is no text"));
    }
    if let ExprKind::StringLit { value } = &text.kind {
        return Ok(Computation::Text(value.clone()));
    }
    Ok(Computation::RegexpMade(boxed(text, reading)?))
}

/// Why a function of a text has no computation here.
const TEXT_FUNCTION: &str =
    "a function of texts, whose form (docs/adr/0156, D17) no translation writes yet";

/// Why `len()` is refused of a value of no length.
pub const LEN_OF_NO_LENGTH: &str =
    "`len()` of a value that is no byte string, text, list, map or set the model holds";

/// Why `len()` is refused of other than one value.
pub const LEN_OF_OTHER_THAN_ONE: &str = "`len()` of other than one value";

/// Why texts are not ordered.
const TEXTS_UNORDERED: &str =
    "orders texts, an order (docs/adr/0151, D2) no translation of the model writes yet";

/// Why byte strings are not ordered.
const BYTES_UNORDERED: &str =
    "orders byte strings, an order no translation of the model writes yet";

/// `l` compared with `r` by `relation` where neither reads the document:
/// each the value of a term written already with its kind
/// ([`Computation::Local`]), a literal or `null`, as a property reads an
/// observation (`super::properties`). The comparison of the document's own
/// expressions ([`compare`]): a text, a byte string, a record and a union
/// are ordered by none, and each is compared by equality alone. Its refusal
/// is in the words of the document's own.
pub fn compare_read(
    relation: Relation,
    l: Computation,
    r: Computation,
) -> Result<Computation, String> {
    let (variables, unheld, states, enums, algorithms) = (
        BTreeMap::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeMap::new(),
        Callees::new(),
    );
    let types = TypeScope::default();
    let reading = Reading {
        variables: &variables,
        unheld: &unheld,
        viewed: &NO_VIEWS,
        inputs: &[],
        payload: None,
        origin: None,
        states: &states,
        enums: &enums,
        types: &types,
        algorithms: &algorithms,
        locals: &NO_LOCALS,
        state: NO_STATE_CALLS,
    };
    if relation.orders() {
        for side in [&l, &r] {
            let refused = match (side, side.held(&reading)) {
                (Computation::Text(_), _) | (_, Some(Held::Text { .. })) => Some(TEXTS_UNORDERED),
                (Computation::Bytes(_), _) | (_, Some(Held::Bytes { .. })) => Some(BYTES_UNORDERED),
                (_, Some(Held::Record { .. } | Held::Union { .. })) => {
                    Some("orders a record or a union, which the model compares by equality alone")
                }
                _ => None,
            };
            if let Some(refused) = refused {
                return Err(refused.to_string());
            }
        }
    }
    compare(relation, l, r, &reading).map_err(|untranslated| match untranslated {
        Untranslated::Why(why) => why,
        // A comparison computes no binary floating number and reads no input
        // and no instant: it compares what was read.
        Untranslated::Real | Untranslated::Input(_) | Untranslated::Instant => {
            format!("{untranslated:?}")
        }
    })
}

/// A binary operator: a comparison, a logical operator, or an integer
/// operation at the node's width.
fn binary(
    op: BinOp,
    node: &TypedExpr,
    left: &TypedExpr,
    right: &TypedExpr,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let relation = Relation::of(op);
    let l = computation(left, reading)?;
    let r = computation(right, reading)?;
    let texts = left.ty == InferredType::Str || right.ty == InferredType::Str;
    if let Some(relation) = relation {
        if texts && relation.orders() {
            if left.ty != right.ty {
                return Err(why("orders a text against a value that is no text"));
            }
            // docs/adr/0151, D2: by code point (Values.tla's TextOrder). An
            // optional text is refused as every optional value ordered is.
            return match compare(relation, l, r, reading)? {
                Computation::Compare(relation, l, r) => Ok(Computation::TextOrder(relation, l, r)),
                other => Ok(other),
            };
        }
        if (is_byte_string(left.ty) || is_byte_string(right.ty)) && relation.orders() {
            return Err(why(BYTES_UNORDERED));
        }
        return compare(relation, l, r, reading);
    }
    if crate::forge::expr::is_string_concatenation(op, left.ty, right.ty) {
        return joined([(l, left.ty), (r, right.ty)]);
    }
    let operation = match op {
        BinOp::And => return Ok(Computation::And(Box::new(l), Box::new(r))),
        BinOp::Or => return Ok(Computation::Or(Box::new(l), Box::new(r))),
        // docs/adr/0055: the value of `l` where it is present, and `r`,
        // computed only where it is absent, where it is not.
        BinOp::Coalesce => {
            return Ok(Computation::Choose(
                Box::new(Computation::IsPresent(Box::new(l.clone()))),
                Box::new(Computation::Value(Box::new(l))),
                Box::new(r),
            ))
        }
        BinOp::Add => Operation::Add,
        BinOp::Sub => Operation::Sub,
        BinOp::Mul => Operation::Mul,
        BinOp::Div => Operation::Quot,
        BinOp::Mod => Operation::Rem,
        BinOp::BitAnd => Operation::BitAnd,
        BinOp::BitOr => Operation::BitOr,
        BinOp::BitXor => Operation::BitXor,
        BinOp::Shl => Operation::Shl,
        BinOp::Shr => Operation::Shr,
        BinOp::UShr => Operation::Ushr,
        BinOp::StrictEq | BinOp::StrictNeq | BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq => {
            return Err(why("a comparison read as an operation"))
        }
    };
    if node.ty == InferredType::UntypedInt {
        return folded(operation, &l, &r).map(Computation::Integer);
    }
    Ok(Computation::Checked(operation, width_of(node)?, vec![l, r]))
}

/// `a + b` of a text with a text or an integer (docs/adr/0156, D17, amended
/// 2026-12-09): the operands' texts in order, each operand taken as every
/// lane takes it ([`crate::forge::expr::concat_operand`]), an integer as its
/// decimal text (Values.tla's `IntegerText`). A chain is one join of its
/// operands, literals side by side are the one literal they spell, and a
/// join of literals alone is that literal. Every other operand is named.
fn joined(operands: [(Computation, InferredType); 2]) -> Result<Computation, Untranslated> {
    let mut parts: Vec<Computation> = Vec::new();
    for (value, ty) in operands {
        let text = match crate::forge::expr::concat_operand(ty) {
            ConcatOperand::Text => value,
            ConcatOperand::Decimal => match value {
                Computation::Integer(n) => Computation::Text(n.to_string()),
                other => Computation::IntegerText(Box::new(other)),
            },
            // docs/adr/0162, D9: its canonical text.
            ConcatOperand::Canonical => match (value, ty.strip_quantity()) {
                (Computation::Coefficient(coefficient, of), _) => {
                    Computation::Text(of.text(coefficient))
                }
                (value, InferredType::Decimal(of)) => {
                    Computation::CoefficientText(of.scale(), Box::new(value))
                }
                _ => return Err(why("a join of a text with a decimal of no type")),
            },
            ConcatOperand::Refused(what) => {
                return Err(why(format!(
                    "a join of a text with {what}, which no lane joins"
                )));
            }
        };
        match text {
            Computation::Join(inner) => {
                for part in inner {
                    join_part(&mut parts, part);
                }
            }
            other => join_part(&mut parts, other),
        }
    }
    if parts.len() == 1 {
        if let Some(only) = parts.pop() {
            return Ok(only);
        }
    }
    Ok(Computation::Join(parts))
}

/// `part` after `parts`: a literal after a literal is one literal.
fn join_part(parts: &mut Vec<Computation>, part: Computation) {
    if let (Some(Computation::Text(before)), Computation::Text(after)) = (parts.last_mut(), &part) {
        before.push_str(after);
        return;
    }
    parts.push(part);
}

/// An operation of two literals no typed place gives a width: the number it
/// denotes, computed as every lane computes it at build time, a quotient
/// truncated toward zero and a remainder of the dividend's sign.
fn folded(operation: Operation, l: &Computation, r: &Computation) -> Result<i128, Untranslated> {
    let (Computation::Integer(a), Computation::Integer(b)) = (l, r) else {
        return Err(why(
            "an integer operation of no width: neither operand is a value of a typed place",
        ));
    };
    let (a, b) = (*a, *b);
    let shift = || u32::try_from(b).ok().filter(|n| *n < 127);
    let value = match operation {
        Operation::Add => a.checked_add(b),
        Operation::Sub => a.checked_sub(b),
        Operation::Mul => a.checked_mul(b),
        Operation::Quot => a.checked_div(b),
        Operation::Rem => a.checked_rem(b),
        Operation::BitAnd => Some(a & b),
        Operation::BitOr => Some(a | b),
        Operation::BitXor => Some(a ^ b),
        Operation::Shl => shift().and_then(|n| a.checked_shl(n)),
        Operation::Shr | Operation::Ushr => shift().map(|n| a >> n),
        _ => None,
    };
    value.ok_or_else(|| {
        why("an operation of literals with no value: a division by zero or past every width")
    })
}

/// A comparison. A value of an enum compared with an integer literal is
/// compared with the variant carried as that integer, or with none; an
/// optional value is compared by equality alone ([`optional_equal`]).
pub(super) fn compare(
    relation: Relation,
    l: Computation,
    r: Computation,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    // docs/adr/0108, D2, and docs/adr/0156, the amendment of 2026-12-09: a
    // value that holds a list, a map or a set is compared by equality as the
    // value it is. The model holds a list as the sequence of its elements, and
    // a map or a set as the sequence of its entries in the order their keys
    // were first put, the order a walk, the saved form and a snapshot read; so
    // two are equal exactly when they hold equal entries in one order, the
    // equality the Rust runtime's `BoundedMap` and `BoundedSet` give a host.
    // A test against `null` asks whether the other side is present. No order
    // is read of a value that holds one.
    if relation.orders() {
        if let Some(kind) = [&l, &r]
            .into_iter()
            .find_map(|side| side.held(reading).and_then(|held| held.collection()))
        {
            return Err(why(format!(
                "orders a value that holds {kind}, which the model compares by equality \
                 alone (docs/adr/0108, D2)"
            )));
        }
    }
    if is_optional(&l, reading) || is_optional(&r, reading) {
        if relation.orders() {
            return Err(why(
                "orders an optional value, which the model compares by equality alone",
            ));
        }
        let equal = optional_equal(l, r, reading)?;
        return Ok(match (relation, equal) {
            (Relation::Equal, equal) => equal,
            // `o !== null` is `IsPresent(o)`, never its negation negated.
            (_, Computation::Not(present)) => *present,
            (_, equal) => Computation::Not(Box::new(equal)),
        });
    }
    let enumerated = [&l, &r]
        .into_iter()
        .find_map(|side| match side.held(reading) {
            Some(Held::Enum {
                alias, variants, ..
            }) => Some((alias, variants)),
            _ => None,
        });
    if let Some((alias, variants)) = enumerated {
        if relation.orders() {
            return Err(why(format!(
                "orders values of the enum `{alias}`, which the model compares by \
                 equality alone"
            )));
        }
        let as_variant = |side: Computation| match side {
            Computation::Integer(n) => {
                variants
                    .iter()
                    .find(|(_, value)| *value == n)
                    .map(|(name, _)| Computation::Variant {
                        alias: alias.clone(),
                        name: name.clone(),
                    })
            }
            other => Some(other),
        };
        return Ok(match (as_variant(l), as_variant(r)) {
            (Some(l), Some(r)) => Computation::Compare(relation, Box::new(l), Box::new(r)),
            // An integer no variant is carried as: no value of the enum is it.
            _ => Computation::Boolean(relation == Relation::NotEqual),
        });
    }
    // docs/adr/0162, D2: two decimals are compared by the numbers they are,
    // whatever scale each is held at. Two of one scale are compared by their
    // coefficients, as integers are.
    if let Some(raise) = decimal_terms::meeting(l.held(reading).as_ref(), r.held(reading).as_ref())
    {
        if raise != [0, 0] {
            return Ok(Computation::DecimalOrder {
                relation,
                raise,
                left: Box::new(l),
                right: Box::new(r),
            });
        }
    }
    Ok(Computation::Compare(relation, Box::new(l), Box::new(r)))
}

/// Whether `side` is an optional value: one that may be `null`, or the value
/// of a place or a field of an optional kind.
fn is_optional(side: &Computation, reading: &Reading<'_>) -> bool {
    side.may_be_absent() || matches!(side.held(reading), Some(Held::Optional(_)))
}

/// Whether `l` and `r`, one of them optional, are equal (docs/adr/0055): both
/// absent, or both present with equal values; a value that is no optional one
/// equals an optional value present with it. Written through `IsPresent` and
/// the present values, so no absent value is compared with a present one.
fn optional_equal(
    l: Computation,
    r: Computation,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let optional = |side: &Computation| is_optional(side, reading);
    let present = |side: &Computation| Box::new(Computation::IsPresent(Box::new(side.clone())));
    let value = |side: Computation| Computation::Value(Box::new(side));
    Ok(match (l, r) {
        (Computation::Absent, Computation::Absent) => Computation::Boolean(true),
        (Computation::Absent, other) | (other, Computation::Absent) => {
            Computation::Not(present(&other))
        }
        (l, r) => match (optional(&l), optional(&r)) {
            (true, true) => {
                let (l_present, r_present) = (present(&l), present(&r));
                let same = compare(Relation::Equal, value(l), value(r), reading)?;
                Computation::Choose(
                    l_present,
                    Box::new(Computation::And(r_present.clone(), Box::new(same))),
                    Box::new(Computation::Not(r_present)),
                )
            }
            (true, false) => {
                let l_present = present(&l);
                let same = compare(Relation::Equal, value(l), r, reading)?;
                Computation::And(l_present, Box::new(same))
            }
            _ => {
                let r_present = present(&r);
                let same = compare(Relation::Equal, l, value(r), reading)?;
                Computation::And(r_present, Box::new(same))
            }
        },
    })
}

/// A computation written as TLA+: its text, and whether that text is an
/// answer of `Checked.tla` (`Ok`, `Fail` or `Beyond`) or the value itself,
/// which cannot fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    pub text: String,
    pub answer: bool,
}

impl Printed {
    pub fn value(text: String) -> Self {
        Self {
            text,
            answer: false,
        }
    }

    pub fn answered(text: String) -> Self {
        Self { text, answer: true }
    }

    /// The text as an answer: a value that cannot fail is `Ok` of it.
    pub fn as_answer(&self) -> String {
        if self.answer {
            self.text.clone()
        } else {
            format!("Ok({})", self.text)
        }
    }
}

/// Where a computation is written: the name of the datamodel it reads and
/// of the configuration `In()` reads.
#[derive(Debug, Clone, Copy)]
pub struct At<'a> {
    pub data: &'a str,
    pub conf: &'a str,
}

/// Writes computations as TLA+, each name a `LET` it writes defines numbered
/// across the module: no two definitions of the specification a checker
/// flattens share a name.
pub struct Printer<'n> {
    prefix: &'n str,
    next: &'n mut usize,
}

impl<'n> Printer<'n> {
    pub fn new(prefix: &'n str, next: &'n mut usize) -> Self {
        Self { prefix, next }
    }

    /// A name no other definition of the module takes.
    pub fn fresh(&mut self, what: &str) -> String {
        *self.next += 1;
        format!("{}{what}{}", self.prefix, *self.next)
    }

    /// `computation` as TLA+ at `at`.
    pub fn print(&mut self, computation: &Computation, at: At<'_>) -> Printed {
        match computation {
            Computation::Integer(n) | Computation::Coefficient(n, _) if *n < 0 => {
                Printed::value(format!("({n})"))
            }
            Computation::Integer(n) | Computation::Coefficient(n, _) => {
                Printed::value(n.to_string())
            }
            Computation::Boolean(value) => {
                Printed::value(String::from(if *value { "TRUE" } else { "FALSE" }))
            }
            Computation::Variant { name, .. } => Printed::value(tla_string(name)),
            Computation::Data(id) => Printed::value(format!("{}.{id}", at.data)),
            Computation::Payload { record, field } => Printed::value(format!("{record}.{field}")),
            Computation::In(id) => Printed::value(format!("{}.{}", at.conf, state_field(id))),
            Computation::Not(inner) => {
                let printed = self.print(inner, at);
                self.sequence(vec![printed], |values| {
                    Printed::value(format!("(~{})", values[0]))
                })
            }
            Computation::Compare(relation, left, right) => {
                let printed = vec![self.print(left, at), self.print(right, at)];
                self.sequence(printed, |values| {
                    Printed::value(format!("({} {} {})", values[0], relation.tla(), values[1]))
                })
            }
            Computation::And(left, right) => {
                let (l, r) = (self.print(left, at), self.print(right, at));
                if !l.answer && !r.answer {
                    return Printed::value(format!("({} /\\ {})", l.text, r.text));
                }
                let rest = r.as_answer();
                self.sequence(vec![l], |values| {
                    Printed::answered(format!("(IF {} THEN {rest} ELSE Ok(FALSE))", values[0]))
                })
            }
            Computation::Or(left, right) => {
                let (l, r) = (self.print(left, at), self.print(right, at));
                if !l.answer && !r.answer {
                    return Printed::value(format!("({} \\/ {})", l.text, r.text));
                }
                let rest = r.as_answer();
                self.sequence(vec![l], |values| {
                    Printed::answered(format!("(IF {} THEN Ok(TRUE) ELSE {rest})", values[0]))
                })
            }
            Computation::Choose(condition, yes, no) => {
                let c = self.print(condition, at);
                let (y, n) = (self.print(yes, at), self.print(no, at));
                if !c.answer && !y.answer && !n.answer {
                    return Printed::value(format!(
                        "(IF {} THEN {} ELSE {})",
                        c.text, y.text, n.text
                    ));
                }
                let (yes, no) = (y.as_answer(), n.as_answer());
                self.sequence(vec![c], |values| {
                    Printed::answered(format!("(IF {} THEN {yes} ELSE {no})", values[0]))
                })
            }
            Computation::Checked(operation, width, operands) => {
                let printed = operands
                    .iter()
                    .map(|operand| self.print(operand, at))
                    .collect();
                let width = tla_string(width.name());
                self.sequence(printed, |values| {
                    Printed::answered(format!(
                        "{}({width}, {})",
                        operation.operator(),
                        values.join(", ")
                    ))
                })
            }
            Computation::Decimal {
                operation,
                operands,
                ..
            } => {
                let printed = operands
                    .iter()
                    .map(|operand| self.print(operand, at))
                    .collect();
                self.sequence(printed, |values| Printed::answered(operation.call(values)))
            }
            Computation::DecimalOrder {
                relation,
                raise: [raised, other],
                left,
                right,
            } => {
                let printed = vec![self.print(left, at), self.print(right, at)];
                self.sequence(printed, |values| {
                    Printed::value(format!(
                        "(DecimalOrder({raised}, {other}, {}, {}) {} 0)",
                        values[0],
                        values[1],
                        relation.tla()
                    ))
                })
            }
            Computation::Lattice(lattice, left, right) => {
                let printed = vec![self.print(left, at), self.print(right, at)];
                let operator = match lattice {
                    LatticeOp::Max => "Larger",
                    LatticeOp::Min => "Smaller",
                };
                self.sequence(printed, |values| {
                    Printed::value(format!("{operator}({}, {})", values[0], values[1]))
                })
            }
            Computation::PayloadRecord(record) => Printed::value(record.clone()),
            Computation::Origin(read) => Printed::value(read.clone()),
            Computation::Text(text) => Printed::value(code_points(text)),
            Computation::StoreText(bound, inner) => {
                let printed = self.print(inner, at);
                self.sequence(vec![printed], |values| {
                    Printed::answered(format!("StoreText({bound}, {})", values[0]))
                })
            }
            Computation::Bytes(bytes) => Printed::value(byte_sequence(bytes)),
            Computation::JsonMember { of, read, .. } => {
                let name = code_points(&read.name);
                self.wrapped(of, at, |value| format!("JsonMember({value}, {name})"))
            }
            Computation::Length { of, text } => self.wrapped(of, at, |value| {
                if *text {
                    format!("Utf8Length({value})")
                } else {
                    format!("Len({value})")
                }
            }),
            Computation::ByteAt(bytes, index) => {
                let printed = vec![self.print(bytes, at), self.print(index, at)];
                self.sequence(printed, |values| {
                    Printed::answered(format!("ByteAt({}, {})", values[0], values[1]))
                })
            }
            Computation::Local { term, .. } => Printed::value(term.clone()),
            Computation::Empty(_) => Printed::value("<<>>".to_string()),
            Computation::ElementAt(list, index) => {
                let printed = vec![self.print(list, at), self.print(index, at)];
                self.sequence(printed, |values| {
                    Printed::answered(format!("ElementAt({}, {})", values[0], values[1]))
                })
            }
            Computation::ValueAt(map, key) => {
                let printed = vec![self.print(map, at), self.print(key, at)];
                self.sequence(printed, |values| {
                    Printed::answered(format!("MapGet({}, {})", values[0], values[1]))
                })
            }
            Computation::Has { of, key, set } => {
                let printed = vec![self.print(of, at), self.print(key, at)];
                let operator = if *set { "SetHas" } else { "MapHas" };
                self.sequence(printed, |values| {
                    Printed::value(format!("{operator}({}, {})", values[0], values[1]))
                })
            }
            Computation::StoreBytes(bound, inner) => {
                let printed = self.print(inner, at);
                self.sequence(vec![printed], |values| {
                    Printed::answered(format!("StoreBytes({bound}, {})", values[0]))
                })
            }
            Computation::HoldsAtLeast(least, inner) => {
                let printed = self.print(inner, at);
                self.sequence(vec![printed], |values| {
                    Printed::answered(format!("HoldsAtLeast({least}, {})", values[0]))
                })
            }
            Computation::Absent => Printed::value("Absent".to_string()),
            Computation::Present(inner) => {
                self.wrapped(inner, at, |value| format!("Present({value})"))
            }
            Computation::IsPresent(inner) => {
                self.wrapped(inner, at, |value| format!("IsPresent({value})"))
            }
            Computation::Value(inner) => self.wrapped(inner, at, |value| {
                format!("VariantGetUnsafe(\"Present\", {value})")
            }),
            Computation::Field(inner, field) => {
                self.wrapped(inner, at, |value| format!("{value}.{field}"))
            }
            Computation::Tag(inner, cases) => self.wrapped(inner, at, |value| {
                let arms: Vec<String> = cases
                    .iter()
                    .map(|case| {
                        format!(
                            "VariantTag({value}) = {} -> {}",
                            tla_string(&case_tag(case)),
                            tla_string(case)
                        )
                    })
                    .collect();
                format!("(CASE {})", arms.join(" [] "))
            }),
            Computation::CaseField {
                union,
                cases,
                field,
            } => self.wrapped(union, at, |value| {
                let read = |case: &str| {
                    format!(
                        "VariantGetUnsafe({}, {value}).{field}",
                        tla_string(&case_tag(case))
                    )
                };
                match cases.as_slice() {
                    [only] => read(only.as_str()),
                    _ => {
                        let arms: Vec<String> = cases
                            .iter()
                            .map(|case| {
                                format!(
                                    "VariantTag({value}) = {} -> {}",
                                    tla_string(&case_tag(case)),
                                    read(case.as_str())
                                )
                            })
                            .collect();
                        format!("(CASE {})", arms.join(" [] "))
                    }
                }
            }),
            Computation::Record(fields) => {
                let printed = fields
                    .iter()
                    .map(|(_, value)| self.print(value, at))
                    .collect();
                self.sequence(printed, |values| {
                    Printed::value(format!("[{}]", record_text(fields, values)))
                })
            }
            Computation::Call { operator, args, .. } => {
                if args.is_empty() {
                    return Printed::answered(operator.clone());
                }
                let printed = args.iter().map(|arg| self.print(arg, at)).collect();
                self.sequence(printed, |values| {
                    Printed::answered(format!("{operator}({})", values.join(", ")))
                })
            }
            Computation::Join(parts) => {
                let printed = parts.iter().map(|part| self.print(part, at)).collect();
                self.sequence(printed, |values| {
                    Printed::value(format!("({})", values.join(" \\o ")))
                })
            }
            Computation::IntegerText(inner) => {
                self.wrapped(inner, at, |value| format!("IntegerText({value})"))
            }
            Computation::CoefficientText(scale, inner) => self.wrapped(inner, at, |value| {
                format!("CoefficientText({scale}, {value})")
            }),
            Computation::TextOrder(relation, left, right) => {
                let printed = vec![self.print(left, at), self.print(right, at)];
                self.sequence(printed, |values| {
                    Printed::value(format!(
                        "(TextOrder({}, {}) {} 0)",
                        values[0],
                        values[1],
                        relation.tla()
                    ))
                })
            }
            Computation::NormalForm { form, of } => {
                let table = form_table(self.prefix, *form);
                self.wrapped(of, at, |value| format!("{table}[{value}]"))
            }
            Computation::RegexpMade(of) => {
                let table = regexp_table(self.prefix);
                let printed = self.print(of, at);
                self.sequence(vec![printed], |values| {
                    let value = &values[0];
                    Printed::answered(format!(
                        "(IF {table}[{value}] = \"\" THEN Ok({value}) ELSE Fail({table}[{value}]))"
                    ))
                })
            }
            Computation::TextTest {
                automaton,
                search,
                text,
            } => {
                let arguments = automaton.arguments();
                let search = if *search { "TRUE" } else { "FALSE" };
                self.wrapped(text, at, |value| {
                    format!("RegexpTest({arguments}, {search}, {value})")
                })
            }
            Computation::Case { variant, fields } => {
                let tag = tla_string(&case_tag(variant));
                match fields {
                    None => Printed::value(format!("Variant({tag}, UNIT)")),
                    Some(fields) => {
                        let printed = fields
                            .iter()
                            .map(|(_, value)| self.print(value, at))
                            .collect();
                        self.sequence(printed, |values| {
                            Printed::value(format!(
                                "Variant({tag}, [{}])",
                                record_text(fields, values)
                            ))
                        })
                    }
                }
            }
            Computation::Evaluated(parts) => {
                let printed = parts.iter().map(|part| self.print(part, at)).collect();
                self.sequence(printed, |_| Printed::value("UNIT".to_string()))
            }
        }
    }

    /// `inner` written at `at`, then `finish` of its value, which cannot
    /// fail: `inner`'s failure or `Beyond` the whole's answer.
    fn wrapped(
        &mut self,
        inner: &Computation,
        at: At<'_>,
        finish: impl FnOnce(&str) -> String,
    ) -> Printed {
        let printed = self.print(inner, at);
        self.sequence(vec![printed], |values| Printed::value(finish(&values[0])))
    }

    /// The parts computed in order, then `finish` of their values: each part
    /// that answers is bound by a `LET` of its own, the parts after it computed
    /// only where it is `Ok`, and its failure or `Beyond` the whole's answer
    /// otherwise.
    pub fn sequence(
        &mut self,
        parts: Vec<Printed>,
        finish: impl FnOnce(&[String]) -> Printed,
    ) -> Printed {
        let mut bound = Vec::new();
        let mut values = Vec::with_capacity(parts.len());
        for part in parts {
            if part.answer {
                let name = self.fresh("Answer");
                values.push(format!("ValueOf({name})"));
                bound.push((name, part.text));
            } else {
                values.push(part.text);
            }
        }
        let mut done = finish(&values);
        for (name, answer) in bound.into_iter().rev() {
            done = Printed::answered(format!(
                "(LET {name} == {answer} IN IF IsOk({name}) THEN {} ELSE IF IsFail({name}) \
                 THEN Fail(FailureOf({name})) ELSE Beyond)",
                done.as_answer()
            ));
        }
        done
    }
}

/// The fields of a record literal, each name of `fields` with the value
/// `values` writes at its index: `a |-> 1, b |-> TRUE`.
fn record_text(fields: &[(String, Computation)], values: &[String]) -> String {
    fields
        .iter()
        .zip(values)
        .map(|((field, _), value)| format!("{field} |-> {value}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::algorithm_terms::Callee;

    /// docs/adr/0156, D17: a call that hands an algorithm a value the
    /// document keeps is read from the expression every lane's judge types:
    /// the callee is the algorithm of the alias its name stands for, and each
    /// argument what the document wrote where its placeholder stands, a
    /// `<data>` and a loop's item by name, the event's data as its record,
    /// `null` as the absent value, and a record handed where an optional
    /// record is taken as the present value of one. Turns red if the call is
    /// looked up under the name that says how its arguments are held, a
    /// placeholder is read as a `<data>`, or a record is handed bare where an
    /// optional record is taken.
    #[test]
    fn a_call_reads_each_value_the_document_hands_it_as_it_is_held() {
        let fields = vec![(
            "amount".to_string(),
            Held::Integer(Width {
                signed: true,
                bits: 32,
            }),
        )];
        let entry = Held::Record {
            alias: "Entry".to_string(),
            identity: "Entry".to_string(),
            fields: fields.clone(),
        };
        let variables = BTreeMap::from([
            ("best".to_string(), entry.clone()),
            ("kept".to_string(), Held::Optional(Box::new(entry.clone()))),
        ]);
        let locals = Locals::from([(
            "row".to_string(),
            Local {
                term: "DocItem1".to_string(),
                held: entry.clone(),
            },
        )]);
        let (unheld, states, enums) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
        let types = TypeScope::default();
        let algorithms = Callees::from([(
            "Larger".to_string(),
            Ok(Callee {
                operator: "DocAlgorithm_larger".to_string(),
                returns: entry.clone(),
            }),
        )]);
        let names = [StateCallName {
            name: "Larger__vp".to_string(),
            alias: "Larger".to_string(),
            codes: vec!['v', 'p'],
        }];
        let arg = |code: char, written: &str, slot: StaticSlot| {
            let placeholder = if code == 'p' { "__st1" } else { "__st0" };
            StateArg {
                placeholder: placeholder.to_string(),
                code,
                written: written.to_string(),
                slot,
                callee: "Larger".to_string(),
            }
        };
        let record = || StaticSlot::Record("Entry".to_string());
        let optional = || StaticSlot::OptionalRecord("Entry".to_string());
        let args = [
            arg('v', "best", record()),
            arg('p', "_event.data", record()),
        ];
        let reading = Reading {
            variables: &variables,
            unheld: &unheld,
            viewed: &NO_VIEWS,
            inputs: &[],
            payload: Some(Carried::Held(Payload {
                fields: &fields,
                record: "DocData1",
                schema: "Entry",
                identity: "Entry",
            })),
            origin: None,
            states: &states,
            enums: &enums,
            types: &types,
            algorithms: &algorithms,
            locals: &locals,
            state: StateCalls {
                names: &names,
                args: &args,
            },
        };
        let data = || Computation::Data("best".to_string());
        let payload = || Computation::PayloadRecord("DocData1".to_string());
        let item = || Computation::Local {
            term: "DocItem1".to_string(),
            held: entry.clone(),
        };
        let call = crate::forge::expr::parse_to_ast("Larger__vp(__st0, __st1)").expect("a call");
        assert_eq!(
            computation(&call, &reading),
            Ok(Computation::Call {
                operator: "DocAlgorithm_larger".to_string(),
                args: vec![data(), payload()],
                returns: entry.clone(),
            })
        );
        // A name that stands for no such call is the algorithm's own alias,
        // and one that stands in no argument's place a `<data>`.
        let plain = crate::forge::expr::parse_to_ast("Larger(best)").expect("a call");
        assert_eq!(
            computation(&plain, &reading),
            Ok(Computation::Call {
                operator: "DocAlgorithm_larger".to_string(),
                args: vec![data()],
                returns: entry.clone(),
            })
        );
        for (handed, expected) in [
            (arg('i', "(row)", record()), item()),
            (arg('n', "null", optional()), Computation::Absent),
            (
                arg('v', "best", optional()),
                Computation::Present(Box::new(data())),
            ),
            (
                arg('i', "row", optional()),
                Computation::Present(Box::new(item())),
            ),
            (
                arg('p', "_event.data", optional()),
                Computation::Present(Box::new(payload())),
            ),
            (
                arg('o', "kept", optional()),
                Computation::Data("kept".to_string()),
            ),
        ] {
            assert_eq!(
                state_argument(&handed, &reading),
                Ok(expected),
                "{handed:?}"
            );
        }
        // The data of an event the model holds none of, and a name that is
        // no `<data>`, are each named.
        let no_event = Reading {
            payload: None,
            ..reading
        };
        assert_eq!(
            state_argument(&arg('p', "_event.data", record()), &no_event),
            Err(why("`_event.data` reads no event's data the model holds"))
        );
        assert_eq!(
            state_argument(&arg('v', "gone", record()), &reading),
            Err(why("`gone` is no <data> of the document"))
        );
    }

    /// docs/adr/0156, D17: a name an event's schema does not declare is no
    /// field, whether the model holds the event's data, leaves it out or the
    /// event carries none, and the data left out is refused whole by the field
    /// that leaves it out. Turns red if a name of no field is told a kind, or
    /// the data left out is read as an event's that has none.
    #[test]
    fn a_name_no_schema_declares_is_no_field_of_the_event_s_data() {
        let model = {
            let path = format!(
                "{}/tests/fixtures/static_datamodel/formal_model.scxml",
                crate::PACKAGE_DIR
            );
            crate::parser::SCXMLParser::new()
                .parse_file_text(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                            version="1.0" datamodel="sce-static" initial="a">
                        <sce:import kind="event-schema" src="schema_reading.scxml" as="Reading"/>
                        <state id="a"/>
                    </scxml>"#,
                    &path,
                )
                .expect("the document is valid")
        };
        let payloads = crate::forge::held_kinds::event_payloads(&model);
        let left_out = payloads["reading.taken"]
            .as_ref()
            .expect_err("a binary floating number");
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let fields = [("sensor".to_string(), Held::Boolean)];
        let held = Carried::Held(Payload {
            fields: &fields,
            record: "DocData1",
            schema: "Reading",
            identity: "Reading",
        });
        let read = |text: &str, payload: Option<Carried<'_>>| {
            let reading = Reading {
                payload,
                ..bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types)
            };
            let expr = crate::forge::expr::parse_to_ast(text).expect("a member");
            computation(&expr, &reading)
        };
        for payload in [None, Some(held), Some(Carried::LeftOut(left_out))] {
            assert_eq!(
                read("_event.data.gone", payload),
                Err(why(
                    "`_event.data.gone` reads no field of the event's data the model holds"
                )),
                "{payload:?}"
            );
        }
        assert_eq!(
            read("_event.data", Some(Carried::LeftOut(left_out))),
            Err(why(
                "`_event.data` is not held: the model holds none of the event's data, whose \
                 field `value` holds a binary floating number, which the model holds no form of"
            ))
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S15: `_event.origin` is
    /// the origin of the event being processed, a text, as the reading reads
    /// it from the event, and is named where the model's events carry none.
    /// Turns red if the path is read as anything else, typed as no text, or
    /// taken where no origin is carried.
    #[test]
    fn the_origin_of_the_event_is_read_where_the_events_carry_it() {
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = Reading {
            variables: &variables,
            unheld: &unheld,
            viewed: &NO_VIEWS,
            inputs: &[],
            payload: None,
            origin: Some("DocOriginOf(event)"),
            states: &states,
            enums: &enums,
            types: &types,
            algorithms: &algorithms,
            locals: &NO_LOCALS,
            state: NO_STATE_CALLS,
        };
        let read = crate::forge::expr::parse_to_ast("_event.origin").expect("a path");
        let origin = Computation::Origin("DocOriginOf(event)".to_string());
        assert_eq!(computation(&read, &reading), Ok(origin.clone()));
        assert_eq!(origin.snowcat(&reading), TEXT_TYPE);
        let carried_none = Reading {
            origin: None,
            ..reading
        };
        assert_eq!(
            computation(&read, &carried_none),
            Err(why(
                "`_event.origin` reads the origin of an event, which the events of the model \
                 carry none of"
            ))
        );
    }

    /// docs/adr/0240, D2: `_event.invokeid` is read by no model, which names it
    /// where a document reads it. Turns red if the path is read as anything
    /// else, or taken.
    #[test]
    fn the_invokeid_of_the_event_is_refused_by_its_name() {
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = Reading {
            origin: Some("DocOriginOf(event)"),
            ..bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types)
        };
        let read = crate::forge::expr::parse_to_ast("_event.invokeid").expect("a path");
        assert_eq!(
            computation(&read, &reading),
            Err(why(
                "`_event.invokeid` reads the invokeid of an event, which the events of the \
                 model carry none of"
            ))
        );
    }

    /// docs/adr/0116, "Amendment of 2026-12-25", item 10: `_x.position` is read by no model,
    /// which names it where a document reads it. Turns red if the path is read as anything
    /// else, or taken.
    #[test]
    fn the_position_a_session_took_in_is_refused_by_its_name() {
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types);
        let read = crate::forge::expr::parse_to_ast("_x.position").expect("a path");
        assert_eq!(
            computation(&read, &reading),
            Err(why(
                "`_x.position` reads the position a session has taken in of the journals its \
                 machine follows, and the model holds no position of a journal"
            ))
        );
    }

    /// docs/adr/0149, D3: `regexp` of a literal is the literal, which the build
    /// checked, and of any other text the text where the table of the build's
    /// check names no failure of it and that failure otherwise. Turns red if a
    /// literal is looked up in the table, or the table's failure is not the
    /// answer's.
    #[test]
    fn a_regexp_made_of_a_text_answers_the_text_or_the_failure_its_table_names() {
        let variables = BTreeMap::from([("r".to_string(), Held::Text { bound: 16 })]);
        let (unheld, states) = (BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types);
        let typed = |written: &str| {
            let mut call = crate::forge::expr::parse_to_ast(written).expect("a call");
            if let ExprKind::Call { args, .. } = &mut call.kind {
                for arg in args.iter_mut() {
                    arg.ty = InferredType::Str;
                }
            }
            call
        };
        assert_eq!(
            computation(&typed("regexp('a+')"), &reading),
            Ok(Computation::Text("a+".to_string()))
        );
        let made = Computation::RegexpMade(Box::new(Computation::Data("r".to_string())));
        assert_eq!(computation(&typed("regexp(r)"), &reading), Ok(made.clone()));
        assert!(made.reaches_forms());
        assert_eq!(made.snowcat(&reading), TEXT_TYPE);
        let mut next = 0;
        let printed = Printer::new("Doc", &mut next).print(
            &made,
            At {
                data: "d",
                conf: "c",
            },
        );
        assert!(printed.answer);
        assert_eq!(
            printed.text,
            "(IF DocRegexpMade[d.r] = \"\" THEN Ok(d.r) ELSE Fail(DocRegexpMade[d.r]))"
        );
    }

    /// A reading of nothing but what a test hands `compare` as locals.
    fn bare_reading<'r>(
        variables: &'r BTreeMap<String, Held>,
        unheld: &'r BTreeSet<String>,
        states: &'r BTreeSet<String>,
        enums: &'r BTreeMap<String, EnumModel>,
        algorithms: &'r Callees,
        types: &'r TypeScope,
    ) -> Reading<'r> {
        Reading {
            variables,
            unheld,
            viewed: &NO_VIEWS,
            inputs: &[],
            payload: None,
            origin: None,
            states,
            enums,
            types,
            algorithms,
            locals: &NO_LOCALS,
            state: NO_STATE_CALLS,
        }
    }

    /// docs/adr/0108, D2, and docs/adr/0156, the amendment of 2026-12-09: a
    /// value that holds a map or a set, at any depth and inside a list too,
    /// is compared by equality as the value it is, the sequence of its entries
    /// in the order their keys were first put, which is the equality the Rust
    /// runtime gives two maps and two sets; an optional one is tested against
    /// `null` by whether it is present, and no value that holds a list, a map
    /// or a set is ordered. Turns red if such an equality is refused or
    /// written otherwise than the equality of the two values, a test against
    /// `null` reads the value, or such a value is ordered.
    #[test]
    fn a_value_that_holds_a_map_or_a_set_is_compared_as_its_entries_in_order() {
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types);
        let set = Held::Set {
            key: Box::new(Held::Boolean),
            bound: 2,
        };
        let seat = Held::Record {
            alias: "Seat".to_string(),
            identity: "Seat".to_string(),
            fields: vec![("codes".to_string(), set.clone())],
        };
        let local = |term: &str, held: &Held| Computation::Local {
            term: term.to_string(),
            held: held.clone(),
        };
        let equal = |relation: Relation, held: &Held| {
            assert_eq!(
                compare(relation, local("a", held), local("b", held), &reading),
                Ok(Computation::Compare(
                    relation,
                    Box::new(local("a", held)),
                    Box::new(local("b", held))
                )),
                "{relation:?} of {held:?}"
            );
        };
        // A map held by the records a list holds is held by the list.
        let rows = Held::List {
            elem: Box::new(Held::Record {
                alias: "Row".to_string(),
                identity: "Row".to_string(),
                fields: vec![(
                    "seen".to_string(),
                    Held::Map {
                        key: Box::new(Held::Boolean),
                        value: Box::new(Held::Boolean),
                        bound: 2,
                    },
                )],
            }),
            least: 0,
            bound: 3,
        };
        for relation in [Relation::Equal, Relation::NotEqual] {
            equal(relation, &set);
            equal(relation, &seat);
            equal(relation, &rows);
        }
        let ordered = |kind: &str| -> Result<Computation, Untranslated> {
            Err(why(format!(
                "orders a value that holds {kind}, which the model compares by equality \
                 alone (docs/adr/0108, D2)"
            )))
        };
        let tags = Held::Record {
            alias: "Tagged".to_string(),
            identity: "Tagged".to_string(),
            fields: vec![(
                "tags".to_string(),
                Held::List {
                    elem: Box::new(Held::Boolean),
                    least: 0,
                    bound: 2,
                },
            )],
        };
        assert_eq!(
            compare(
                Relation::Less,
                local("a", &tags),
                local("b", &tags),
                &reading
            ),
            ordered("a list")
        );
        assert_eq!(
            compare(
                Relation::GreaterOrEqual,
                local("a", &seat),
                local("b", &seat),
                &reading
            ),
            ordered("a set")
        );
        // `kept === null` and `kept !== null` of an optional record that holds
        // a set: whether it is present, nothing of the set read.
        let kept = || local("kept", &Held::Optional(Box::new(seat.clone())));
        let present = || Computation::IsPresent(Box::new(kept()));
        assert_eq!(
            compare(Relation::Equal, kept(), Computation::Absent, &reading),
            Ok(Computation::Not(Box::new(present())))
        );
        assert_eq!(
            compare(Relation::NotEqual, kept(), Computation::Absent, &reading),
            Ok(present())
        );
    }

    /// docs/adr/0156, the amendment of 2026-12-09: a value that holds a list,
    /// a record of an event schema that holds one among them, is compared by
    /// equality as the value it is, the list the sequence of its elements, so
    /// two are equal exactly when they hold the same elements in the same
    /// order; an optional one is tested against `null` by whether it is
    /// present, and two optional ones are equal where both are absent or
    /// both present with equal values. Turns red if such a comparison is
    /// refused, or written otherwise than the equality of the two values.
    #[test]
    fn a_value_that_holds_a_list_is_compared_as_the_sequence_it_is() {
        let (variables, unheld, states) = (BTreeMap::new(), BTreeSet::new(), BTreeSet::new());
        let (enums, algorithms) = (BTreeMap::new(), Callees::new());
        let types = TypeScope::default();
        let reading = bare_reading(&variables, &unheld, &states, &enums, &algorithms, &types);
        let file = Held::Record {
            alias: "DeviceFile".to_string(),
            identity: "DeviceFile".to_string(),
            fields: vec![
                (
                    "serial".to_string(),
                    Held::Integer(Width {
                        signed: false,
                        bits: 32,
                    }),
                ),
                (
                    "features".to_string(),
                    Held::List {
                        elem: Box::new(Held::Text { bound: 32 }),
                        least: 0,
                        bound: 32,
                    },
                ),
            ],
        };
        let whole = |term: &str| Computation::Local {
            term: term.to_string(),
            held: file.clone(),
        };
        for relation in [Relation::Equal, Relation::NotEqual] {
            assert_eq!(
                compare(relation, whole("a"), whole("b"), &reading),
                Ok(Computation::Compare(
                    relation,
                    Box::new(whole("a")),
                    Box::new(whole("b"))
                )),
                "{relation:?}"
            );
        }
        let optional = |term: &str| Computation::Local {
            term: term.to_string(),
            held: Held::Optional(Box::new(file.clone())),
        };
        let present = |term: &str| Box::new(Computation::IsPresent(Box::new(optional(term))));
        // `device_file === null`, written either way round, and its negation.
        assert_eq!(
            compare(
                Relation::Equal,
                optional("kept"),
                Computation::Absent,
                &reading
            ),
            Ok(Computation::Not(present("kept")))
        );
        assert_eq!(
            compare(
                Relation::Equal,
                Computation::Absent,
                optional("kept"),
                &reading
            ),
            Ok(Computation::Not(present("kept")))
        );
        assert_eq!(
            compare(
                Relation::NotEqual,
                optional("kept"),
                Computation::Absent,
                &reading
            ),
            Ok(*present("kept"))
        );
        let value = |term: &str| Box::new(Computation::Value(Box::new(optional(term))));
        assert_eq!(
            compare(Relation::Equal, optional("a"), optional("b"), &reading),
            Ok(Computation::Choose(
                present("a"),
                Box::new(Computation::And(
                    present("b"),
                    Box::new(Computation::Compare(
                        Relation::Equal,
                        value("a"),
                        value("b")
                    ))
                )),
                Box::new(Computation::Not(present("b")))
            ))
        );
    }

    /// docs/adr/0156, D17: a key is read as a key of the kind the map or the
    /// set holds its keys as where it is one as it stands, a literal of the
    /// kind among them; one that would have to be held to the kind where it
    /// is read, and one of another kind, are each named. Turns red if a key
    /// of a longer bound is stored to the key's bound and compared, or a key
    /// that fits is refused.
    #[test]
    fn a_key_is_one_of_the_kind_as_it_stands_or_is_named() {
        let (narrow, wide) = (Held::Text { bound: 8 }, Held::Text { bound: 16 });
        let key = Computation::Data("code".to_string());
        assert_eq!(
            key_fitted(&narrow, &key, Some(&narrow), TEXT_TYPE),
            Ok(key.clone())
        );
        assert_eq!(
            key_fitted(&wide, &key, Some(&narrow), TEXT_TYPE),
            Ok(key.clone())
        );
        assert_eq!(
            key_fitted(&narrow, &key, Some(&wide), TEXT_TYPE),
            Err(
                "a key held to a string[8] where it is read, whose form (docs/adr/0156, D17) \
                 no translation writes yet"
                    .to_string()
            )
        );
        let literal = Computation::Text("red".to_string());
        assert_eq!(
            key_fitted(&narrow, &literal, None, TEXT_TYPE),
            Ok(literal.clone())
        );
        assert_eq!(
            key_fitted(&narrow, &Computation::Integer(1), None, "Int"),
            Err("a key that is no string[8]".to_string())
        );
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a join is the operands'
    /// texts in order, an integer as its decimal text, a chain one join and
    /// literals side by side one literal; an operand no lane joins is named.
    /// Turns red if a literal integer is joined as its operation rather than
    /// its digits, a chain is nested, two literals stay apart, or a boolean
    /// is joined.
    #[test]
    fn a_join_is_its_operands_texts_in_order() {
        let text = |t: &str| Computation::Text(t.to_string());
        let data = |id: &str| Computation::Data(id.to_string());
        let int32 = InferredType::Int {
            signed: true,
            bits: 32,
        };
        assert_eq!(
            joined([
                (text("a"), InferredType::Str),
                (Computation::Integer(5), InferredType::UntypedInt)
            ]),
            Ok(text("a5"))
        );
        assert_eq!(
            joined([
                (text("x"), InferredType::Str),
                (Computation::Integer(-5), InferredType::UntypedInt)
            ]),
            Ok(text("x-5"))
        );
        let head = joined([
            (text("k:"), InferredType::Str),
            (data("t"), InferredType::Str),
        ])
        .expect("a join");
        assert_eq!(head, Computation::Join(vec![text("k:"), data("t")]));
        let chain =
            joined([(head, InferredType::Str), (text(":"), InferredType::Str)]).expect("a join");
        assert_eq!(
            chain,
            Computation::Join(vec![text("k:"), data("t"), text(":")])
        );
        assert!(chain.joins());
        assert!(!text("k:").joins());
        let chain =
            joined([(chain, InferredType::Str), (text("!"), InferredType::Str)]).expect("a join");
        assert_eq!(
            chain,
            Computation::Join(vec![text("k:"), data("t"), text(":!")])
        );
        assert_eq!(
            joined([(data("t"), InferredType::Str), (data("n"), int32)]),
            Ok(Computation::Join(vec![
                data("t"),
                Computation::IntegerText(Box::new(data("n")))
            ]))
        );
        assert_eq!(
            joined([
                (data("t"), InferredType::Str),
                (Computation::Boolean(true), InferredType::Bool)
            ]),
            Err(why("a join of a text with a boolean, which no lane joins"))
        );
        // A join is printed as the operands' sequences joined by `\o`.
        let mut next = 0;
        let printed = Printer::new("Doc", &mut next).print(
            &Computation::Join(vec![
                text("k"),
                data("t"),
                Computation::IntegerText(Box::new(data("n"))),
            ]),
            At {
                data: "d",
                conf: "c",
            },
        );
        assert_eq!(
            printed,
            Printed::value("(<<107>> \\o d.t \\o IntegerText(d.n))".to_string())
        );
    }

    /// docs/adr/0151, D2: two texts are ordered by Values.tla's TextOrder,
    /// compared with 0 by the relation written. Turns red if the order is
    /// printed as an order of integers or its relation is lost.
    #[test]
    fn two_texts_are_ordered_by_their_code_points() {
        let mut next = 0;
        let printed = Printer::new("Doc", &mut next).print(
            &Computation::TextOrder(
                Relation::GreaterOrEqual,
                Box::new(Computation::Data("a".to_string())),
                Box::new(Computation::Text("b".to_string())),
            ),
            At {
                data: "d",
                conf: "c",
            },
        );
        assert_eq!(
            printed,
            Printed::value("(TextOrder(d.a, <<98>>) >= 0)".to_string())
        );
    }

    /// docs/adr/0149, D2 and D3: the automaton the model prints accepts
    /// exactly the texts the build's own automaton accepts, by `matches` and
    /// by `search`, read as Values.tla's RegexpTest reads it. Turns red if a
    /// state's ranges, its next state, its closure, its start or its accept
    /// is printed otherwise, or a search is read as a match.
    #[test]
    fn the_printed_automaton_accepts_what_the_build_s_automaton_accepts() {
        let regexps = [
            "a|b",
            "[0-9a-f]{2}-x",
            "a(b|c)*d",
            "\\p{Lu}+",
            ".",
            "x?",
            "[^a]b",
        ];
        let texts = [
            "", "a", "b", "ab", "0f-x", "zz0f-xzz", "abcbd", "ad", "AB", "Ab", "\n", "\u{e9}",
            "xx", "x", "bb", "zab",
        ];
        for regexp in regexps {
            let compiled = crate::forge::regexp_literal::compiled(regexp).expect("an I-Regexp");
            let automaton = Automaton::of(&compiled.expanded());
            for text in texts {
                for (test, search) in [(Test::Matches, false), (Test::Search, true)] {
                    assert_eq!(
                        automaton.accepts(search, text),
                        compiled.test(test, text.as_bytes()),
                        "{regexp:?} {test:?} {text:?}"
                    );
                }
            }
        }
        let printed = Automaton::of(
            &crate::forge::regexp_literal::compiled("a")
                .expect("an I-Regexp")
                .expanded(),
        )
        .arguments();
        assert!(printed.contains("{<<97, 97>>}"), "{printed}");
    }

    /// docs/adr/0151, D9: a `<data>` that holds a view with a viewer holds
    /// one value per viewer, which no expression of the machine reads, and
    /// is refused by that name where one does; a `<data>` the model refuses
    /// for another reason keeps its own refusal. Turns red if a read of a
    /// viewed variable is answered as an unheld one, or the order of the two
    /// checks moves.
    #[test]
    fn a_view_with_a_viewer_is_read_by_no_expression() {
        let (variables, states, enums) = (BTreeMap::new(), BTreeSet::new(), BTreeMap::new());
        let algorithms = Callees::new();
        let unheld = BTreeSet::from(["desk".to_string(), "board".to_string()]);
        let viewed = BTreeSet::from(["desk".to_string()]);
        let types = TypeScope::default();
        let reading = Reading {
            variables: &variables,
            unheld: &unheld,
            viewed: &viewed,
            inputs: &[],
            payload: None,
            origin: None,
            states: &states,
            enums: &enums,
            types: &types,
            algorithms: &algorithms,
            locals: &NO_LOCALS,
            state: NO_STATE_CALLS,
        };
        assert_eq!(
            named("desk", &reading),
            Err(why(
                "`desk` holds the value of a view with a viewer, one value per viewer, which is \
                 no field of the data an expression of the machine reads (docs/adr/0151, D9)"
            ))
        );
        assert_eq!(
            named("board", &reading),
            Err(why(
                "`board` holds a value the model refuses where it is declared"
            ))
        );
    }
}
