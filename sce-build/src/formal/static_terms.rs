// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The values and the expressions of a `sce-static` document as its model holds
//! and computes them (docs/adr/0156, D17).
//!
//! A value has one form per kind, so two values of the model are equal
//! exactly when the lanes' values are ([`Held`]): an integer of any width is
//! the mathematical integer, never a wrapped one, a `bool` is `TRUE` or `FALSE`, and
//! a value of an enum is its variant's name. Each kind has one predicate and
//! one type in Apalache's type system (Snowcat).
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

use crate::forge::expr::{BinOp, CheckedOp, ExprKind, TypedExpr, UnaryOp};
use crate::forge::model::{EnumModel, SceType};
use crate::forge::ring_ops::{LatticeOp, OverflowRule, RingOp, TotalOp};
use crate::forge::types::InferredType;
use crate::forge::value_type::TypeOf;

use super::document_model::{state_field, tla_string, Held, Width};

/// Why a type has no form the model holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unheld {
    /// A `float32` or a `float64` (`Construct::Real`).
    Real,
    /// A decimal (`Construct::Decimal`).
    Decimal,
    /// A value of a recursive type (`Construct::Inductive`).
    Inductive,
    /// A kind whose form no translation writes: what the reason says.
    Kind(&'static str),
}

/// What a value of the type `ty` holds, the enums it names read in `enums`
/// (the document's imports, by alias), or why it has no form here.
pub fn held<B>(ty: &TypeOf<B>, enums: &BTreeMap<String, EnumModel>) -> Result<Held, Unheld> {
    match ty {
        TypeOf::Scalar(scalar) => held_scalar(scalar, enums),
        TypeOf::Decimal(_) => Err(Unheld::Decimal),
        TypeOf::Inductive { .. } => Err(Unheld::Inductive),
        TypeOf::Text { .. } => Err(Unheld::Kind(TEXT)),
        TypeOf::Bytes { .. } => Err(Unheld::Kind(BYTES)),
        TypeOf::Optional { .. } => Err(Unheld::Kind(
            "an optional value, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::Record { .. } => Err(Unheld::Kind(
            "a record, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::Union { .. } => Err(Unheld::Kind(
            "a union, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::List { .. } => Err(Unheld::Kind(
            "a list, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::Map { .. } => Err(Unheld::Kind(
            "a map, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::Set { .. } => Err(Unheld::Kind(
            "a set, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        TypeOf::Param { .. } => Err(Unheld::Kind(
            "a type parameter, which a generic document's instance fixes",
        )),
    }
}

const TEXT: &str = "a text, whose form (docs/adr/0156, D17) no translation writes yet";
const BYTES: &str = "a byte string, whose form (docs/adr/0156, D17) no translation writes yet";

fn held_scalar(scalar: &SceType, enums: &BTreeMap<String, EnumModel>) -> Result<Held, Unheld> {
    if let Some(width) = Width::of_scalar(scalar) {
        return Ok(Held::Integer(width));
    }
    match scalar {
        SceType::Bool => Ok(Held::Boolean),
        SceType::Float32 | SceType::Float64 => Err(Unheld::Real),
        SceType::String => Err(Unheld::Kind(TEXT)),
        SceType::Bytes => Err(Unheld::Kind(BYTES)),
        SceType::Enum(reference) => match enums.get(&reference.alias) {
            Some(model) => Ok(Held::Enum {
                alias: reference.alias.clone(),
                variants: model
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
    /// `max` or `min` of two integers, one of them, never a failure.
    Lattice(LatticeOp, Box<Computation>, Box<Computation>),
}

impl Computation {
    /// Whether it reads the event's data.
    pub fn reads_payload(&self) -> bool {
        match self {
            Computation::Payload { .. } => true,
            Computation::Integer(_)
            | Computation::Boolean(_)
            | Computation::Variant { .. }
            | Computation::Data(_)
            | Computation::In(_) => false,
            Computation::Not(inner) => inner.reads_payload(),
            Computation::Compare(_, left, right)
            | Computation::And(left, right)
            | Computation::Or(left, right)
            | Computation::Lattice(_, left, right) => left.reads_payload() || right.reads_payload(),
            Computation::Choose(condition, yes, no) => {
                condition.reads_payload() || yes.reads_payload() || no.reads_payload()
            }
            Computation::Checked(_, _, operands) => operands.iter().any(Computation::reads_payload),
        }
    }

    /// The type of its value, as Snowcat writes it, the kinds of what it reads
    /// given by `reading`.
    pub fn snowcat(&self, reading: &Reading<'_>) -> &'static str {
        match self {
            Computation::Integer(_) | Computation::Checked(..) | Computation::Lattice(..) => "Int",
            Computation::Boolean(_)
            | Computation::In(_)
            | Computation::Not(_)
            | Computation::Compare(..)
            | Computation::And(..)
            | Computation::Or(..) => "Bool",
            Computation::Variant { .. } => "Str",
            Computation::Data(id) => reading.variables.get(id).map_or("Int", Held::snowcat),
            Computation::Payload { field, .. } => reading
                .payload
                .as_ref()
                .and_then(|payload| payload.fields.get(field))
                .map_or("Int", Held::snowcat),
            Computation::Choose(_, yes, _) => yes.snowcat(reading),
        }
    }

    /// Each integer literal it writes that TLC cannot hold, past a signed
    /// 32-bit integer's range: TLC refuses a numeral past its range where it
    /// reads the module, so a run of TLC is refused by the literal's name
    /// (docs/adr/0156, D17), and Apalache reads it whole.
    pub fn literals_past_tlc(&self, found: &mut Vec<i128>) {
        match self {
            Computation::Integer(n) => {
                if *n > i128::from(i32::MAX) || *n < i128::from(i32::MIN) {
                    found.push(*n);
                }
            }
            Computation::Boolean(_)
            | Computation::Variant { .. }
            | Computation::Data(_)
            | Computation::Payload { .. }
            | Computation::In(_) => {}
            Computation::Not(inner) => inner.literals_past_tlc(found),
            Computation::Compare(_, left, right)
            | Computation::And(left, right)
            | Computation::Or(left, right)
            | Computation::Lattice(_, left, right) => {
                left.literals_past_tlc(found);
                right.literals_past_tlc(found);
            }
            Computation::Choose(condition, yes, no) => {
                condition.literals_past_tlc(found);
                yes.literals_past_tlc(found);
                no.literals_past_tlc(found);
            }
            Computation::Checked(_, _, operands) => {
                for operand in operands {
                    operand.literals_past_tlc(found);
                }
            }
        }
    }

    /// The enum whose value it is, by its import's alias, where it is one.
    fn enum_alias<'r>(&'r self, reading: &'r Reading<'_>) -> Option<&'r str> {
        let of = |held: &'r Held| match held {
            Held::Enum { alias, .. } => Some(alias.as_str()),
            _ => None,
        };
        match self {
            Computation::Variant { alias, .. } => Some(alias.as_str()),
            Computation::Data(id) => reading.variables.get(id).and_then(of),
            Computation::Payload { field, .. } => reading
                .payload
                .as_ref()
                .and_then(|payload| payload.fields.get(field))
                .and_then(of),
            Computation::Choose(_, yes, _) => yes.enum_alias(reading),
            _ => None,
        }
    }
}

/// The data of the event a condition or a block reads: the kind of each
/// field its schema declares, and how the record of them is read from the
/// event.
#[derive(Debug, Clone, Copy)]
pub struct Payload<'p> {
    pub fields: &'p BTreeMap<String, Held>,
    pub record: &'p str,
}

/// What an expression of a document reads, beside its literals.
#[derive(Debug, Clone, Copy)]
pub struct Reading<'r> {
    /// Each `<data>` the model holds, by id, with its kind.
    pub variables: &'r BTreeMap<String, Held>,
    /// Each `<data>` declared with no form the model holds, refused where it
    /// is declared.
    pub unheld: &'r BTreeSet<String>,
    /// Each input's id (docs/adr/0172, D1).
    pub inputs: &'r [String],
    /// The event's data, where the expression stands on a transition whose
    /// event's schema declares fields.
    pub payload: Option<Payload<'r>>,
    /// The id of every state.
    pub states: &'r BTreeSet<String>,
    /// The enums the document imports, by alias.
    pub enums: &'r BTreeMap<String, EnumModel>,
}

/// Why an expression has no computation here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untranslated {
    /// It computes a binary floating number (`Construct::Real`).
    Real,
    /// It reads the input of this id (docs/adr/0172, D1).
    Input(String),
    /// It reads the turn's instant, `_x.now_ms` (docs/adr/0172, D3).
    Instant,
    /// What it holds that has no translation, and why.
    Why(String),
}

fn why(reason: impl Into<String>) -> Untranslated {
    Untranslated::Why(reason.into())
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
        ExprKind::NumberLit(written) => integer_literal(written)
            .map(Computation::Integer)
            .ok_or_else(|| why(format!("`{written}` is no integer"))),
        ExprKind::BoolLit(value) => Ok(Computation::Boolean(*value)),
        ExprKind::Ident(name) => {
            if reading.variables.contains_key(name) {
                Ok(Computation::Data(name.clone()))
            } else if reading.inputs.iter().any(|id| id == name) {
                Err(Untranslated::Input(name.clone()))
            } else if reading.unheld.contains(name) {
                Err(why(format!(
                    "`{name}` holds a value the model refuses where it is declared"
                )))
            } else {
                Err(why(format!("`{name}` is no <data> of the document")))
            }
        }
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
                    return Err(why(
                        "an element of a list, whose form (docs/adr/0156, D17) no translation \
                         writes yet",
                    ))
                }
            };
            let mut operands = vec![computation(left, reading)?];
            if let Some(right) = right {
                operands.push(computation(right, reading)?);
            }
            Ok(Computation::Checked(operation, width_of(expr)?, operands))
        }
        ExprKind::StringLit { .. } => Err(why(TEXT)),
        ExprKind::BytesLit { .. } | ExprKind::BytesView { .. } => Err(why(BYTES)),
        ExprKind::Index { .. } => Err(why(
            "an element of a list or the value at a key of a map, whose forms \
             (docs/adr/0156, D17) no translation writes yet",
        )),
        ExprKind::NullLit => Err(why(
            "an absent value, whose form (docs/adr/0156, D17) no translation writes yet",
        )),
        ExprKind::Raw(text) => Err(why(format!("`{text}`, which no translation reads"))),
    }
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

/// A member: a field of the event's data, a variant of an enum, or the turn's
/// instant.
fn member(
    expr: &TypedExpr,
    object: &TypedExpr,
    property: &str,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    if let Some(path) = crate::forge::expr::dotted_path(expr) {
        if path == crate::forge::expr::TURN_INSTANT {
            return Err(Untranslated::Instant);
        }
        let data = crate::forge::event_schema_check::EVENT_DATA_PATH;
        if let Some(field) = path
            .strip_prefix(data)
            .and_then(|rest| rest.strip_prefix('.'))
        {
            return match reading.payload {
                Some(payload) if payload.fields.contains_key(field) => Ok(Computation::Payload {
                    record: payload.record.to_string(),
                    field: field.to_string(),
                }),
                _ => Err(why(format!(
                    "`{data}.{field}` reads no field of the event's data the model holds"
                ))),
            };
        }
    }
    if let ExprKind::Ident(alias) = &object.kind {
        if let Some(model) = reading.enums.get(alias) {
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
    Err(why(
        "a field of a record, whose form (docs/adr/0156, D17) no translation writes yet",
    ))
}

/// A call: `In(id)`, whose id is written as a literal; every other call is
/// named.
fn call(
    callee: &TypedExpr,
    args: &[TypedExpr],
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let name = match &callee.kind {
        ExprKind::Ident(name) | ExprKind::Raw(name) => name.as_str(),
        _ => return Err(why("a call of a value that is no name")),
    };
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
    Err(why(format!(
        "a call of `{name}`, which no translation of the model writes yet"
    )))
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
    let relation = match op {
        BinOp::StrictEq => Some(Relation::Equal),
        BinOp::StrictNeq => Some(Relation::NotEqual),
        BinOp::Lt => Some(Relation::Less),
        BinOp::Gt => Some(Relation::Greater),
        BinOp::LtEq => Some(Relation::LessOrEqual),
        BinOp::GtEq => Some(Relation::GreaterOrEqual),
        _ => None,
    };
    let l = computation(left, reading)?;
    let r = computation(right, reading)?;
    if let Some(relation) = relation {
        return compare(relation, l, r, reading);
    }
    let operation = match op {
        BinOp::And => return Ok(Computation::And(Box::new(l), Box::new(r))),
        BinOp::Or => return Ok(Computation::Or(Box::new(l), Box::new(r))),
        BinOp::Coalesce => {
            return Err(why(
                "`??` of an optional value, whose form (docs/adr/0156, D17) no \
                 translation writes yet",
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
/// compared with the variant carried as that integer, or with none.
fn compare(
    relation: Relation,
    l: Computation,
    r: Computation,
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let enumerated = l.enum_alias(reading).or_else(|| r.enum_alias(reading));
    if let Some(alias) = enumerated {
        if relation.orders() {
            return Err(why(format!(
                "orders values of the enum `{alias}`, which the model compares by \
                 equality alone"
            )));
        }
        let alias = alias.to_string();
        let as_variant = |side: Computation| match side {
            Computation::Integer(n) => {
                let named = reading.enums.get(&alias).and_then(|model| {
                    model
                        .variants
                        .iter()
                        .find(|variant| variant.value == n)
                        .map(|variant| variant.name.clone())
                });
                named.map(|name| Computation::Variant {
                    alias: alias.clone(),
                    name,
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
    Ok(Computation::Compare(relation, Box::new(l), Box::new(r)))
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
            Computation::Integer(n) if *n < 0 => Printed::value(format!("({n})")),
            Computation::Integer(n) => Printed::value(n.to_string()),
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
        }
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
