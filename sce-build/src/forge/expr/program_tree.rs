// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The behaviour program of a suite image (docs/adr/0242, D3): the closed set of
//! instructions an expression of a document is written as for the evaluator the
//! image is read by, the emitter that writes them from the typed tree, and the
//! text the static lowering carries them in.
//!
//! An [`Instr`] says the meaning the typed tree holds: the type an operation is
//! computed at, the rule of a total operation, which integer operations are
//! checked. Nothing is read back from a backend's spelling. The text form is the
//! one of [`fmt::Display`], which [`Instr::parse`] reads back exactly; the
//! static lowering composes its statements from such texts as it does from the
//! text of any target.
//!
//! An optional value is the value itself where it is present and `null` where it
//! is absent, so a presence test is an equality with `null` and a proven read is
//! its subject.

use std::fmt;

use super::{
    argument_type, binary_operand_type, integer_literal_parts, integer_literal_value,
    is_float_literal_text, is_len_builtin, is_string_concatenation, optional_form,
    real_to_int_builtin, BinOp, CheckedOp, Discharge, ExprError, ExprKind, OptionalForm, RealToInt,
    TypedExpr, UnaryOp,
};
use crate::forge::ring_ops::{self, TotalOp};
use crate::forge::types::InferredType;
use crate::test_component::Verdict;

/// The type a value of a program is computed and held at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Bool,
    Int {
        signed: bool,
        bits: u8,
    },
    Float {
        bits: u8,
    },
    Text,
    Bytes,
    /// An enum, a record, a list or an optional value: compared and moved whole.
    Value,
}

/// One instruction: a tree whose leaves are constants and reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instr {
    Bool(bool),
    Int(Class, i128),
    /// A real constant, as the decimal text the document wrote.
    Real(Class, String),
    Text(String),
    Bytes(Vec<u8>),
    Null,
    /// A name bound in the program: a parameter, a variable, a loop item.
    Name(String),
    /// A variable of the machine.
    Field(String),
    /// The data of the event being taken (`_event.data`).
    Payload,
    Member(Box<Instr>, String),
    Index(Box<Instr>, Box<Instr>),
    /// The UTF-8 bytes of a text.
    Utf8(Box<Instr>),
    Unary(UnaryOp, Class, Box<Instr>),
    /// `op` of two operands converted to `operand`, answering `result`.
    Binary {
        op: BinOp,
        operand: Class,
        result: Class,
        left: Box<Instr>,
        right: Box<Instr>,
    },
    /// The join of two texts, an integer written in decimal.
    Concat(Box<Instr>, Box<Instr>),
    /// `condition ? consequent : alternate`, only the chosen branch evaluated.
    Choose(Box<Instr>, Box<Instr>, Box<Instr>),
    /// `value ?? fallback`: `fallback` is evaluated only when `value` is absent.
    Otherwise(Box<Instr>, Box<Instr>),
    /// A total operation at the width of `Class` (docs/adr/0063).
    Total(TotalOp, Class, Vec<Instr>),
    /// An operation that fails instead of answering (SCE_FORGE.md §3.4.1); its
    /// operands are the ones of [`CheckedOp`].
    Checked(CheckedOp, Class, Vec<Instr>),
    /// `len(x)`: the elements of a list, the UTF-8 bytes of a text.
    Len(Box<Instr>),
    /// `round(x)`: half away from zero.
    Round(Box<Instr>),
    /// `floor(x)`: toward negative infinity.
    Floor(Box<Instr>),
    Call(Box<Instr>, Vec<Instr>),
    /// The empty list.
    EmptyList,
    /// A record made whole, one member for each field of its type.
    Record(Vec<(String, Instr)>),
    /// A text or a byte string held to at most the bytes given, which fails
    /// where it is longer.
    Bounded(Box<Instr>, u32),
    /// A condition that can fail: its value, or `false` once the statements
    /// have run.
    Guarded(Box<Instr>, Vec<Stmt>),
    /// The value a template's matcher is asked about.
    Subject,
    /// A formal parameter of a template.
    Parameter(String),
    /// A list of the elements, in order.
    List(Vec<Instr>),
    /// A union value of the case named, holding its record or nothing.
    Variant(String, Option<Box<Instr>>),
    /// The template `unit` applied to the instructions: the value a specific
    /// template sends, or, where the first is what is matched, whether it
    /// matches.
    Apply(String, Vec<Instr>),
    /// The byte string `source` with the octets from `index` on replaced by
    /// `octets`.
    Replaced {
        source: Box<Instr>,
        index: u32,
        octets: Vec<u8>,
    },
}

/// One statement of a program, in its place among the statements of its block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// Write `value` into `place`, a variable or a member of one.
    Assign(Instr, Instr),
    /// Append `value` to the list at `place` while it holds fewer than
    /// `capacity` elements, or run `full` and end the block.
    Append {
        place: Instr,
        capacity: u32,
        value: Instr,
        full: Vec<Stmt>,
    },
    /// Empty the list at `place`.
    Clear(Instr),
    /// Record a `<log>` of a test component: its label and the value it writes.
    Log(String, Option<Instr>),
    SetVerdict(Verdict, Option<Instr>),
    StartTimer(String, TimerStart),
    StopTimer(String),
    /// A dynamic error (P13) with the runtime's prose.
    DynamicError(String),
    /// Raise `error.execution`: the reason the engine names and the message.
    Raise(String, String),
    /// Run `statement`; where an expression of it fails, write nothing of it,
    /// run `failed` and end the block.
    Receiving {
        statement: Vec<Stmt>,
        failed: Vec<Stmt>,
    },
    /// A condition of the `<if>` numbered here failed, so its block ends after
    /// the chain.
    ConditionFailed(u32),
    /// Hold the message the branch takes as the `_event.data` its content reads.
    BindMessage,
}

/// What must hold of a transition for the round to take it: its `cond`, and for
/// a receive branch the values its template is matched with, in this order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guard {
    pub condition: Option<Instr>,
    pub matched: Option<Vec<Instr>>,
}

/// How long a `<sce:start-timer>` starts its timer for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerStart {
    /// The timer's own duration.
    Default,
    /// Microseconds the document wrote.
    Micros(u64),
    /// A quotient of seconds read as the timer starts: the runtime divides,
    /// and a division by zero or a negative duration is a dynamic error.
    Seconds(Instr, Instr),
}

/// The value a `<send>` of a test component carries: the specific template and
/// the values bound to its formal parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub unit: String,
    pub event: String,
    pub args: Vec<Instr>,
}

/// The head of a `<foreach>` over a list as a program holds it: the loop's
/// variables, and the list as it is when the loop begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    pub item: String,
    pub index: Option<String>,
    pub list: Instr,
}

impl Loop {
    /// The loop head `text` is written as, or `None` where it is none.
    pub fn parse(text: &str) -> Option<Self> {
        let mut reader = Reader { rest: text };
        reader.eat('(')?;
        if reader.word()? != "foreach" {
            return None;
        }
        let item = reader.quoted()?;
        let list = reader.instr(0)?;
        reader.skip_space();
        let index = if reader.rest.starts_with(')') {
            None
        } else {
            Some(reader.quoted()?)
        };
        reader.eat(')')?;
        reader.skip_space();
        reader.rest.is_empty().then_some(Self { item, index, list })
    }
}

fn refused(construct: impl Into<String>) -> ExprError {
    ExprError::UnsupportedConstruct {
        construct: construct.into(),
        observed: None,
    }
}

/// The class a value of `ty` has where `ty` names one, `None` for a type no
/// program holds.
fn class_of(ty: InferredType) -> Option<Class> {
    match ty.strip_quantity() {
        InferredType::Bool => Some(Class::Bool),
        InferredType::Int { signed, bits } => Some(Class::Int { signed, bits }),
        // Two literals meet in the widest signed type.
        InferredType::UntypedInt => Some(Class::Int {
            signed: true,
            bits: 64,
        }),
        InferredType::Float { bits } => Some(Class::Float { bits }),
        InferredType::UntypedFloat => Some(Class::Float { bits: 64 }),
        InferredType::Str => Some(Class::Text),
        InferredType::Bytes => Some(Class::Bytes),
        InferredType::Decimal(_)
        | InferredType::JsonObject
        | InferredType::BytesBuffer
        | InferredType::TextBuffer => None,
        _ => Some(Class::Value),
    }
}

fn class(ty: InferredType, what: &str) -> Result<Class, ExprError> {
    class_of(ty).ok_or_else(|| refused(format!("{what} of {} in a suite image", ty.describe())))
}

fn integer_class(ty: InferredType, what: &str) -> Result<Class, ExprError> {
    match class(ty, what)? {
        found @ Class::Int { .. } => Ok(found),
        _ => Err(refused(format!(
            "{what} of {} in a suite image",
            ty.describe()
        ))),
    }
}

/// An integer literal, negated where the document wrote it under a `-`, at the
/// type the place wants or else at its own.
fn integer(
    node: &TypedExpr,
    expected: InferredType,
    text: &str,
    negated: bool,
) -> Result<Instr, ExprError> {
    let magnitude = integer_literal_value(text).ok_or_else(|| {
        refused(format!(
            "the integer literal {text}, past u64, in a suite image"
        ))
    })?;
    let value = if negated {
        -i128::from(magnitude)
    } else {
        i128::from(magnitude)
    };
    if let Some(Class::Float { bits }) = class_of(expected) {
        return Ok(Instr::Real(Class::Float { bits }, value.to_string()));
    }
    let ty = match class_of(expected) {
        Some(found @ Class::Int { .. }) => found,
        _ => integer_class(node.ty, "an integer literal")?,
    };
    Ok(Instr::Int(ty, value))
}

/// The instructions `expr` is where a value of `expected` is wanted.
pub(super) fn emit_program(expr: &TypedExpr, expected: InferredType) -> Result<Instr, ExprError> {
    match optional_form(expr) {
        Some(OptionalForm::Proven { subject }) => return emit_program(subject, expected),
        Some(OptionalForm::Otherwise { value, fallback }) => {
            return Ok(Instr::Otherwise(
                Box::new(emit_program(value, value.ty)?),
                Box::new(emit_program(fallback, expr.ty.unwrap_optional())?),
            ))
        }
        Some(
            OptionalForm::Test { .. } | OptionalForm::Equality { .. } | OptionalForm::Constant(_),
        )
        | None => {}
    }
    if let Some((text, negated)) = integer_literal_parts(expr) {
        return integer(expr, expected, &text, negated);
    }
    let any = InferredType::Unknown;
    Ok(match &expr.kind {
        ExprKind::NumberLit(text) => {
            debug_assert!(is_float_literal_text(text), "an integer is read above");
            let width = match class_of(expected) {
                Some(found @ Class::Float { .. }) => found,
                _ => Class::Float { bits: 64 },
            };
            Instr::Real(width, text.clone())
        }
        ExprKind::StringLit { value } => Instr::Text(value.clone()),
        ExprKind::BytesLit { bytes } => Instr::Bytes(bytes.clone()),
        ExprKind::BytesView { source, .. } => {
            Instr::Utf8(Box::new(emit_program(source, InferredType::Str)?))
        }
        ExprKind::BoolLit(value) => Instr::Bool(*value),
        ExprKind::NullLit => Instr::Null,
        ExprKind::Ident(name) => Instr::Name(name.clone()),
        ExprKind::Raw(text) => Instr::parse(text).ok_or_else(|| {
            refused(format!(
                "`{text}`, a fragment no instruction of a suite image is written as"
            ))
        })?,
        ExprKind::Binary { op, left, right } => binary(expr, expected, *op, left, right)?,
        ExprKind::Unary { op, operand } => {
            let ty = match op {
                UnaryOp::Not => InferredType::Bool,
                UnaryOp::Neg | UnaryOp::Pos | UnaryOp::BitNot => expr.ty,
            };
            Instr::Unary(
                *op,
                class(ty, "a prefix operator")?,
                Box::new(emit_program(operand, ty)?),
            )
        }
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => Instr::Choose(
            Box::new(emit_program(condition, InferredType::Bool)?),
            Box::new(emit_program(consequent, expr.ty)?),
            Box::new(emit_program(alternate, expr.ty)?),
        ),
        ExprKind::Member { object, property } => {
            Instr::Member(Box::new(emit_program(object, any)?), property.clone())
        }
        ExprKind::Index { object, index } => Instr::Index(
            Box::new(emit_program(object, any)?),
            Box::new(emit_program(index, any)?),
        ),
        ExprKind::Call {
            callee,
            args,
            params,
            ..
        } => {
            if is_len_builtin(callee, args) {
                return Ok(Instr::Len(Box::new(emit_program(&args[0], any)?)));
            }
            if let Some(op) = real_to_int_builtin(callee, args) {
                let inner = Box::new(emit_program(&args[0], InferredType::Float { bits: 64 })?);
                return Ok(match op {
                    RealToInt::Round => Instr::Round(inner),
                    RealToInt::Floor => Instr::Floor(inner),
                });
            }
            let mut values = Vec::with_capacity(args.len());
            for (i, arg) in args.iter().enumerate() {
                values.push(emit_program(arg, argument_type(params, i))?);
            }
            Instr::Call(Box::new(emit_program(callee, any)?), values)
        }
        ExprKind::Total { op, left, right } => {
            let width = integer_class(expr.ty, "a total operation")?;
            let mut operands = vec![emit_program(left, expr.ty)?];
            if let Some(right) = right {
                operands.push(emit_program(right, expr.ty)?);
            }
            Instr::Total(*op, width, operands)
        }
        ExprKind::Checked {
            discharge: Discharge::AtBuild,
            ..
        } => return Err(super::proven_operation_outside_rust()),
        ExprKind::Checked {
            op, left, right, ..
        } => {
            let (left_ty, right_ty) = match op {
                CheckedOp::Index => (any, any),
                CheckedOp::Narrow => (left.ty, any),
                _ => (expr.ty, expr.ty),
            };
            let mut operands = vec![emit_program(left, left_ty)?];
            if let Some(right) = right {
                operands.push(emit_program(right, right_ty)?);
            }
            Instr::Checked(*op, class(expr.ty, "a checked operation")?, operands)
        }
        ExprKind::Decimal { .. } => return Err(refused("a decimal in a suite image")),
    })
}

fn binary(
    expr: &TypedExpr,
    expected: InferredType,
    op: BinOp,
    left: &TypedExpr,
    right: &TypedExpr,
) -> Result<Instr, ExprError> {
    if is_string_concatenation(op, left.ty, right.ty) {
        for side in [left, right] {
            if !matches!(class_of(side.ty), Some(Class::Text | Class::Int { .. })) {
                return Err(refused(format!(
                    "a text joined to {} in a suite image",
                    side.ty.describe()
                )));
            }
        }
        return Ok(Instr::Concat(
            Box::new(emit_program(left, left.ty)?),
            Box::new(emit_program(right, right.ty)?),
        ));
    }
    let operand_ty = if op.is_arith() && matches!(expected, InferredType::Float { .. }) {
        expected
    } else if op.is_bitwise() {
        expr.ty
    } else if matches!(op, BinOp::And | BinOp::Or) {
        InferredType::Bool
    } else {
        binary_operand_type(op, left.ty, right.ty)
    };
    // Two values compared with no type the lattice names (two enums, a value and
    // `null`) are compared whole.
    let operand = match class_of(operand_ty) {
        Some(Class::Value) | None => match (class_of(left.ty), class_of(right.ty)) {
            (Some(left), Some(right)) if left == right => left,
            _ => Class::Value,
        },
        Some(named) => named,
    };
    let result = if op.is_comparison() || matches!(op, BinOp::And | BinOp::Or) {
        Class::Bool
    } else {
        class(expr.ty, "an operation")?
    };
    let child_ty = if operand == Class::Value {
        None
    } else {
        Some(operand_ty)
    };
    Ok(Instr::Binary {
        op,
        operand,
        result,
        left: Box::new(emit_program(left, child_ty.unwrap_or(left.ty))?),
        right: Box::new(emit_program(right, child_ty.unwrap_or(right.ty))?),
    })
}

/// Every operator but `??`, which is written as `otherwise`.
pub(crate) const BINARY_WORDS: [(BinOp, &str); 19] = [
    (BinOp::Add, "add"),
    (BinOp::Sub, "sub"),
    (BinOp::Mul, "mul"),
    (BinOp::Div, "div"),
    (BinOp::Mod, "mod"),
    (BinOp::StrictEq, "eq"),
    (BinOp::StrictNeq, "ne"),
    (BinOp::Lt, "lt"),
    (BinOp::Gt, "gt"),
    (BinOp::LtEq, "le"),
    (BinOp::GtEq, "ge"),
    (BinOp::And, "and"),
    (BinOp::Or, "or"),
    (BinOp::BitAnd, "bitand"),
    (BinOp::BitOr, "bitor"),
    (BinOp::BitXor, "bitxor"),
    (BinOp::Shl, "shl"),
    (BinOp::Shr, "shr"),
    (BinOp::UShr, "ushr"),
];

pub(crate) const UNARY_WORDS: [(UnaryOp, &str); 4] = [
    (UnaryOp::Neg, "neg"),
    (UnaryOp::Pos, "pos"),
    (UnaryOp::Not, "not"),
    (UnaryOp::BitNot, "bitnot"),
];

pub(crate) const CHECKED_OPS: [CheckedOp; 11] = [
    CheckedOp::Add,
    CheckedOp::Sub,
    CheckedOp::Mul,
    CheckedOp::Div,
    CheckedOp::Rem,
    CheckedOp::Neg,
    CheckedOp::Narrow,
    CheckedOp::Index,
    CheckedOp::Shl,
    CheckedOp::Shr,
    CheckedOp::UShr,
];

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool => f.write_str("bool"),
            Self::Int { signed, bits } => {
                write!(f, "{}{bits}", if *signed { "i" } else { "u" })
            }
            Self::Float { bits } => write!(f, "f{bits}"),
            Self::Text => f.write_str("text"),
            Self::Bytes => f.write_str("bytes"),
            Self::Value => f.write_str("value"),
        }
    }
}

impl Class {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "bool" => Self::Bool,
            "text" => Self::Text,
            "bytes" => Self::Bytes,
            "value" => Self::Value,
            _ => {
                let (kind, width) = (word.get(..1)?, word.get(1..)?);
                let bits: u8 = width.parse().ok()?;
                match kind {
                    "u" => Self::Int {
                        signed: false,
                        bits,
                    },
                    "i" => Self::Int { signed: true, bits },
                    "f" => Self::Float { bits },
                    _ => return None,
                }
            }
        })
    }
}

/// `text` between double quotes, as [`Reader::quoted`] reads it back.
fn quoted(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in text.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            c if c.is_control() => write!(f, "\\u{{{:x}}}", u32::from(c))?,
            c => write!(f, "{c}")?,
        }
    }
    f.write_str("\"")
}

fn list(f: &mut fmt::Formatter<'_>, head: &str, children: &[&Instr]) -> fmt::Result {
    write!(f, "({head}")?;
    for child in children {
        write!(f, " {child}")?;
    }
    f.write_str(")")
}

impl fmt::Display for Instr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "(bool {value})"),
            Self::Int(class, value) => write!(f, "(int {class} {value})"),
            Self::Real(class, text) => {
                write!(f, "(real {class} ")?;
                quoted(f, text)?;
                f.write_str(")")
            }
            Self::Text(text) => {
                f.write_str("(text ")?;
                quoted(f, text)?;
                f.write_str(")")
            }
            Self::Bytes(bytes) => {
                f.write_str("(bytes \"")?;
                for byte in bytes {
                    write!(f, "{byte:02x}")?;
                }
                f.write_str("\")")
            }
            Self::Null => f.write_str("(null)"),
            Self::Name(name) => {
                f.write_str("(name ")?;
                quoted(f, name)?;
                f.write_str(")")
            }
            Self::Field(name) => {
                f.write_str("(field ")?;
                quoted(f, name)?;
                f.write_str(")")
            }
            Self::Payload => f.write_str("(payload)"),
            Self::Subject => f.write_str("(subject)"),
            Self::Parameter(name) => {
                f.write_str("(parameter ")?;
                quoted(f, name)?;
                f.write_str(")")
            }
            Self::List(elements) => {
                f.write_str("(list")?;
                for element in elements {
                    write!(f, " {element}")?;
                }
                f.write_str(")")
            }
            Self::Variant(variant, record) => {
                f.write_str("(variant ")?;
                quoted(f, variant)?;
                if let Some(record) = record {
                    write!(f, " {record}")?;
                }
                f.write_str(")")
            }
            Self::Apply(unit, args) => {
                f.write_str("(apply ")?;
                quoted(f, unit)?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                f.write_str(")")
            }
            Self::Replaced {
                source,
                index,
                octets,
            } => {
                write!(f, "(replaced {index} \"")?;
                for byte in octets {
                    write!(f, "{byte:02x}")?;
                }
                write!(f, "\" {source})")
            }
            Self::Member(object, property) => {
                write!(f, "(member {object} ")?;
                quoted(f, property)?;
                f.write_str(")")
            }
            Self::Index(object, index) => list(f, "index", &[object, index]),
            Self::Utf8(source) => list(f, "utf8", &[source]),
            Self::Unary(op, class, operand) => {
                let word = UNARY_WORDS
                    .iter()
                    .find(|(o, _)| o == op)
                    .map(|(_, word)| *word)
                    .ok_or(fmt::Error)?;
                write!(f, "(un {word} {class} {operand})")
            }
            Self::Binary {
                op,
                operand,
                result,
                left,
                right,
            } => {
                let word = binary_word(*op).ok_or(fmt::Error)?;
                write!(f, "(bin {word} {operand} {result} {left} {right})")
            }
            Self::Concat(left, right) => list(f, "concat", &[left, right]),
            Self::Choose(condition, consequent, alternate) => {
                list(f, "choose", &[condition, consequent, alternate])
            }
            Self::Otherwise(value, fallback) => list(f, "otherwise", &[value, fallback]),
            Self::Total(op, class, operands) => {
                write!(f, "(total {} {class}", ring_ops::name(*op))?;
                for operand in operands {
                    write!(f, " {operand}")?;
                }
                f.write_str(")")
            }
            Self::Checked(op, class, operands) => {
                write!(f, "(checked {} {class}", op.helper())?;
                for operand in operands {
                    write!(f, " {operand}")?;
                }
                f.write_str(")")
            }
            Self::Len(of) => list(f, "len", &[of]),
            Self::Round(of) => list(f, "round", &[of]),
            Self::Floor(of) => list(f, "floor", &[of]),
            Self::Call(callee, args) => {
                write!(f, "(call {callee}")?;
                for arg in args {
                    write!(f, " {arg}")?;
                }
                f.write_str(")")
            }
            Self::EmptyList => f.write_str("(empty)"),
            Self::Record(fields) => {
                f.write_str("(record")?;
                for (name, value) in fields {
                    f.write_str(" (")?;
                    quoted(f, name)?;
                    write!(f, " {value})")?;
                }
                f.write_str(")")
            }
            Self::Bounded(value, capacity) => write!(f, "(bounded {capacity} {value})"),
            Self::Guarded(value, failed) => {
                write!(f, "(guarded {value} ")?;
                block(f, failed)?;
                f.write_str(")")
            }
        }
    }
}

/// `statements` as one form, which [`Reader::block`] reads back.
fn block(f: &mut fmt::Formatter<'_>, statements: &[Stmt]) -> fmt::Result {
    f.write_str("(seq")?;
    for statement in statements {
        write!(f, " {statement}")?;
    }
    f.write_str(")")
}

impl fmt::Display for Stmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Assign(place, value) => write!(f, "(assign {place} {value})"),
            Self::Append {
                place,
                capacity,
                value,
                full,
            } => {
                write!(f, "(append {capacity} {place} {value} ")?;
                block(f, full)?;
                f.write_str(")")
            }
            Self::Clear(place) => write!(f, "(clear {place})"),
            Self::Log(label, value) => {
                f.write_str("(log ")?;
                quoted(f, label)?;
                if let Some(value) = value {
                    write!(f, " {value}")?;
                }
                f.write_str(")")
            }
            Self::SetVerdict(verdict, reason) => {
                write!(f, "(setverdict {}", verdict.as_attr())?;
                if let Some(reason) = reason {
                    write!(f, " {reason}")?;
                }
                f.write_str(")")
            }
            Self::StartTimer(timer, start) => {
                f.write_str("(start-timer ")?;
                quoted(f, timer)?;
                match start {
                    TimerStart::Default => {}
                    TimerStart::Micros(micros) => write!(f, " (micros {micros})")?,
                    TimerStart::Seconds(numerator, denominator) => {
                        write!(f, " (seconds {numerator} {denominator})")?;
                    }
                }
                f.write_str(")")
            }
            Self::StopTimer(timer) => {
                f.write_str("(stop-timer ")?;
                quoted(f, timer)?;
                f.write_str(")")
            }
            Self::DynamicError(why) => {
                f.write_str("(dynamic-error ")?;
                quoted(f, why)?;
                f.write_str(")")
            }
            Self::Raise(reason, message) => {
                f.write_str("(raise ")?;
                quoted(f, reason)?;
                f.write_str(" ")?;
                quoted(f, message)?;
                f.write_str(")")
            }
            Self::Receiving { statement, failed } => {
                f.write_str("(receiving ")?;
                block(f, statement)?;
                f.write_str(" ")?;
                block(f, failed)?;
                f.write_str(")")
            }
            Self::ConditionFailed(ordinal) => write!(f, "(condition-failed {ordinal})"),
            Self::BindMessage => f.write_str("(bind-message)"),
        }
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(message ")?;
        quoted(f, &self.unit)?;
        f.write_str(" ")?;
        quoted(f, &self.event)?;
        for arg in &self.args {
            write!(f, " {arg}")?;
        }
        f.write_str(")")
    }
}

fn binary_word(op: BinOp) -> Option<&'static str> {
    BINARY_WORDS
        .iter()
        .find(|(o, _)| *o == op)
        .map(|(_, word)| *word)
}

fn binary_op(word: &str) -> Option<BinOp> {
    BINARY_WORDS
        .iter()
        .find(|(_, spelled)| *spelled == word)
        .map(|(op, _)| *op)
}

/// The depth a program is read to, past which it is refused rather than
/// overflowing the reader's stack.
const MAX_DEPTH: usize = 256;

struct Reader<'t> {
    rest: &'t str,
}

impl<'t> Reader<'t> {
    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(' ');
    }

    fn eat(&mut self, c: char) -> Option<()> {
        self.skip_space();
        self.rest = self.rest.strip_prefix(c)?;
        Some(())
    }

    /// A word: a head, a class, a number.
    fn word(&mut self) -> Option<&'t str> {
        self.skip_space();
        let end = self
            .rest
            .find([' ', '(', ')', '"'])
            .unwrap_or(self.rest.len());
        if end == 0 {
            return None;
        }
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        Some(word)
    }

    fn quoted(&mut self) -> Option<String> {
        self.eat('"')?;
        let mut out = String::new();
        let mut chars = self.rest.char_indices();
        loop {
            let (at, c) = chars.next()?;
            match c {
                '"' => {
                    self.rest = &self.rest[at + 1..];
                    return Some(out);
                }
                '\\' => match chars.next()?.1 {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'u' => {
                        if chars.next()?.1 != '{' {
                            return None;
                        }
                        let mut code = String::new();
                        loop {
                            match chars.next()?.1 {
                                '}' => break,
                                digit => code.push(digit),
                            }
                        }
                        out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
                    }
                    _ => return None,
                },
                c => out.push(c),
            }
        }
    }

    fn class(&mut self) -> Option<Class> {
        Class::parse(self.word()?)
    }

    fn boxed(&mut self, depth: usize) -> Option<Box<Instr>> {
        self.instr(depth).map(Box::new)
    }

    /// The instructions up to the `)` that closes the list being read.
    fn operands(&mut self, depth: usize) -> Option<Vec<Instr>> {
        let mut out = Vec::new();
        loop {
            self.skip_space();
            if self.rest.starts_with(')') {
                return Some(out);
            }
            out.push(self.instr(depth)?);
        }
    }

    /// One `(seq …)` form.
    fn block(&mut self, depth: usize) -> Option<Vec<Stmt>> {
        self.eat('(')?;
        if self.word()? != "seq" {
            return None;
        }
        let mut statements = Vec::new();
        loop {
            self.skip_space();
            if self.rest.starts_with(')') {
                break;
            }
            statements.push(self.statement(depth)?);
        }
        self.eat(')')?;
        Some(statements)
    }

    /// An instruction before the `)` of a form, `None` inside where the form
    /// holds none.
    fn optional(&mut self, depth: usize) -> Option<Option<Instr>> {
        self.skip_space();
        if self.rest.starts_with(')') {
            return Some(None);
        }
        self.instr(depth).map(Some)
    }

    fn statement(&mut self, depth: usize) -> Option<Stmt> {
        if depth > MAX_DEPTH {
            return None;
        }
        let depth = depth + 1;
        self.eat('(')?;
        let read = match self.word()? {
            "assign" => Stmt::Assign(self.instr(depth)?, self.instr(depth)?),
            "append" => {
                let capacity = self.word()?.parse().ok()?;
                Stmt::Append {
                    capacity,
                    place: self.instr(depth)?,
                    value: self.instr(depth)?,
                    full: self.block(depth)?,
                }
            }
            "clear" => Stmt::Clear(self.instr(depth)?),
            "log" => {
                let label = self.quoted()?;
                Stmt::Log(label, self.optional(depth)?)
            }
            "setverdict" => {
                let verdict = Verdict::from_attr(self.word()?)?;
                Stmt::SetVerdict(verdict, self.optional(depth)?)
            }
            "start-timer" => {
                let timer = self.quoted()?;
                self.skip_space();
                let start = if self.rest.starts_with(')') {
                    TimerStart::Default
                } else {
                    self.eat('(')?;
                    let start = match self.word()? {
                        "micros" => TimerStart::Micros(self.word()?.parse().ok()?),
                        "seconds" => TimerStart::Seconds(self.instr(depth)?, self.instr(depth)?),
                        _ => return None,
                    };
                    self.eat(')')?;
                    start
                };
                Stmt::StartTimer(timer, start)
            }
            "stop-timer" => Stmt::StopTimer(self.quoted()?),
            "dynamic-error" => Stmt::DynamicError(self.quoted()?),
            "raise" => Stmt::Raise(self.quoted()?, self.quoted()?),
            "receiving" => Stmt::Receiving {
                statement: self.block(depth)?,
                failed: self.block(depth)?,
            },
            "condition-failed" => Stmt::ConditionFailed(self.word()?.parse().ok()?),
            "bind-message" => Stmt::BindMessage,
            _ => return None,
        };
        self.eat(')')?;
        Some(read)
    }

    /// The octets a quoted string writes in hex.
    fn octets(&mut self) -> Option<Vec<u8>> {
        let hex = self.quoted()?;
        if !hex.is_ascii() || hex.len() % 2 != 0 {
            return None;
        }
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
            .collect()
    }

    fn instr(&mut self, depth: usize) -> Option<Instr> {
        if depth > MAX_DEPTH {
            return None;
        }
        let depth = depth + 1;
        self.eat('(')?;
        let read = match self.word()? {
            "bool" => Instr::Bool(self.word()?.parse().ok()?),
            "int" => {
                let class = self.class()?;
                Instr::Int(class, self.word()?.parse().ok()?)
            }
            "real" => {
                let class = self.class()?;
                Instr::Real(class, self.quoted()?)
            }
            "text" => Instr::Text(self.quoted()?),
            "bytes" => Instr::Bytes(self.octets()?),
            "null" => Instr::Null,
            "name" => Instr::Name(self.quoted()?),
            "field" => Instr::Field(self.quoted()?),
            "payload" => Instr::Payload,
            "subject" => Instr::Subject,
            "parameter" => Instr::Parameter(self.quoted()?),
            "list" => Instr::List(self.operands(depth)?),
            "variant" => {
                let variant = self.quoted()?;
                self.skip_space();
                let record = if self.rest.starts_with(')') {
                    None
                } else {
                    Some(self.boxed(depth)?)
                };
                Instr::Variant(variant, record)
            }
            "apply" => {
                let unit = self.quoted()?;
                Instr::Apply(unit, self.operands(depth)?)
            }
            "replaced" => {
                let index = self.word()?.parse().ok()?;
                let octets = self.octets()?;
                Instr::Replaced {
                    source: self.boxed(depth)?,
                    index,
                    octets,
                }
            }
            "member" => {
                let object = self.boxed(depth)?;
                Instr::Member(object, self.quoted()?)
            }
            "index" => Instr::Index(self.boxed(depth)?, self.boxed(depth)?),
            "utf8" => Instr::Utf8(self.boxed(depth)?),
            "un" => {
                let word = self.word()?;
                let op = UNARY_WORDS.iter().find(|(_, w)| *w == word)?.0;
                let class = self.class()?;
                Instr::Unary(op, class, self.boxed(depth)?)
            }
            "bin" => {
                let op = binary_op(self.word()?)?;
                let operand = self.class()?;
                let result = self.class()?;
                Instr::Binary {
                    op,
                    operand,
                    result,
                    left: self.boxed(depth)?,
                    right: self.boxed(depth)?,
                }
            }
            "concat" => Instr::Concat(self.boxed(depth)?, self.boxed(depth)?),
            "choose" => Instr::Choose(self.boxed(depth)?, self.boxed(depth)?, self.boxed(depth)?),
            "otherwise" => Instr::Otherwise(self.boxed(depth)?, self.boxed(depth)?),
            "total" => {
                let op = ring_ops::lookup(self.word()?)?;
                let class = self.class()?;
                let operands = self.operands(depth)?;
                if operands.len() != op.arity() {
                    return None;
                }
                Instr::Total(op, class, operands)
            }
            "checked" => {
                let word = self.word()?;
                let op = CHECKED_OPS.into_iter().find(|op| op.helper() == word)?;
                let class = self.class()?;
                let operands = self.operands(depth)?;
                let arity = if op == CheckedOp::Neg || op == CheckedOp::Narrow {
                    1
                } else {
                    2
                };
                if operands.len() != arity {
                    return None;
                }
                Instr::Checked(op, class, operands)
            }
            "len" => Instr::Len(self.boxed(depth)?),
            "round" => Instr::Round(self.boxed(depth)?),
            "floor" => Instr::Floor(self.boxed(depth)?),
            "call" => {
                let callee = self.boxed(depth)?;
                Instr::Call(callee, self.operands(depth)?)
            }
            "empty" => Instr::EmptyList,
            "record" => {
                let mut fields = Vec::new();
                loop {
                    self.skip_space();
                    if self.rest.starts_with(')') {
                        break;
                    }
                    self.eat('(')?;
                    let name = self.quoted()?;
                    let value = self.instr(depth)?;
                    self.eat(')')?;
                    fields.push((name, value));
                }
                Instr::Record(fields)
            }
            "bounded" => {
                let capacity = self.word()?.parse().ok()?;
                Instr::Bounded(self.boxed(depth)?, capacity)
            }
            "guarded" => {
                let value = self.boxed(depth)?;
                Instr::Guarded(value, self.block(depth)?)
            }
            _ => return None,
        };
        self.eat(')')?;
        Some(read)
    }
}

/// Whether `text` is a name alone, which a pass that writes a name where an
/// expression stands ([`super::ExprKind::Raw`]) hands as it is.
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

impl Stmt {
    /// The statements `text` is written as, one after another, or `None` where
    /// it is no program. The empty text is no statement.
    pub fn parse_all(text: &str) -> Option<Vec<Self>> {
        let mut reader = Reader { rest: text };
        let mut statements = Vec::new();
        loop {
            reader.skip_space();
            if reader.rest.is_empty() {
                return Some(statements);
            }
            statements.push(reader.statement(0)?);
        }
    }
}

impl Guard {
    /// The guard `text` is written as: empty for a transition with none, an
    /// instruction for a `cond`, `(match …)` for a branch's match, and
    /// `(then cond (match …))` for both. `None` where it is none of those.
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty() {
            return Some(Self::default());
        }
        let mut reader = Reader { rest: text };
        let guard = reader.guard()?;
        reader.skip_space();
        reader.rest.is_empty().then_some(guard)
    }
}

impl Reader<'_> {
    fn matched(&mut self) -> Option<Vec<Instr>> {
        self.eat('(')?;
        if self.word()? != "match" {
            return None;
        }
        let values = self.operands(0)?;
        self.eat(')')?;
        Some(values)
    }

    fn guard(&mut self) -> Option<Guard> {
        let mut ahead = Reader { rest: self.rest };
        ahead.eat('(')?;
        match ahead.word()? {
            "match" => Some(Guard {
                condition: None,
                matched: Some(self.matched()?),
            }),
            "then" => {
                self.eat('(')?;
                self.word()?;
                let condition = self.instr(0)?;
                let matched = self.matched()?;
                self.eat(')')?;
                Some(Guard {
                    condition: Some(condition),
                    matched: Some(matched),
                })
            }
            _ => Some(Guard {
                condition: Some(self.instr(0)?),
                matched: None,
            }),
        }
    }
}

impl Message {
    /// The message `text` is written as, or `None` where it is none.
    pub fn parse(text: &str) -> Option<Self> {
        let mut reader = Reader { rest: text };
        reader.eat('(')?;
        if reader.word()? != "message" {
            return None;
        }
        let unit = reader.quoted()?;
        let event = reader.quoted()?;
        let args = reader.operands(0)?;
        reader.eat(')')?;
        reader.skip_space();
        reader.rest.is_empty().then_some(Self { unit, event, args })
    }
}

/// `text` between double quotes, for a writer of a program's forms.
pub fn quoted_text(text: &str) -> String {
    Instr::Text(text.to_string())
        .to_string()
        .strip_prefix("(text ")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::to_string)
        .unwrap_or_default()
}

impl Instr {
    /// The instructions `text` is written as, or `None` where it is no program.
    pub fn parse(text: &str) -> Option<Self> {
        if is_name(text) {
            return Some(Self::Name(text.to_string()));
        }
        let mut reader = Reader { rest: text };
        let read = reader.instr(0)?;
        reader.skip_space();
        reader.rest.is_empty().then_some(read)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::forge::expr::{transpile_typed, ExprTarget, TypeCtx};

    fn int(signed: bool, bits: u8) -> InferredType {
        InferredType::Int { signed, bits }
    }

    fn ctx() -> TypeCtx<'static> {
        let mut ctx = TypeCtx::new();
        ctx.insert_var("n", int(false, 8));
        ctx.insert_var("w", int(false, 64));
        ctx.insert_var("s", InferredType::Str);
        ctx.insert_var("ok", InferredType::Bool);
        ctx.insert_var("x", InferredType::Float { bits: 64 });
        ctx.insert_var("raw", InferredType::Bytes);
        ctx
    }

    fn written(expr: &str, expected: InferredType) -> String {
        transpile_typed(expr, ExprTarget::Program, &ctx(), &HashMap::new(), expected)
            .unwrap_or_else(|e| panic!("{expr} is written as instructions: {e:?}"))
    }

    /// Every program the emitter writes is read back as the one it wrote.
    fn reads_back(text: &str) {
        let read = Instr::parse(text).unwrap_or_else(|| panic!("{text} is a program"));
        assert_eq!(read.to_string(), text);
    }

    #[test]
    fn an_expression_is_written_with_the_types_it_is_computed_at() {
        assert_eq!(
            written("n === 3", InferredType::Bool),
            r#"(bin eq u8 bool (name "n") (int u8 3))"#
        );
        assert_eq!(
            written("ok && n > 0", InferredType::Bool),
            r#"(bin and bool bool (name "ok") (bin gt u8 bool (name "n") (int u8 0)))"#
        );
        assert_eq!(
            written("!ok", InferredType::Bool),
            r#"(un not bool (name "ok"))"#
        );
        assert_eq!(
            written("'id-' + n", InferredType::Str),
            r#"(concat (text "id-") (name "n"))"#
        );
        assert_eq!(
            written("len(s) > 0 ? wrappingAdd(w, 1) : 0", int(false, 64)),
            r#"(choose (bin gt i64 bool (len (name "s")) (int i64 0)) (total wrappingAdd u64 (name "w") (int u64 1)) (int u64 0))"#
        );
        assert_eq!(
            written("x > 1.5", InferredType::Bool),
            r#"(bin gt f64 bool (name "x") (real f64 "1.5"))"#
        );
        assert_eq!(
            written("raw === 'ack'", InferredType::Bool),
            r#"(bin eq bytes bool (name "raw") (bytes "61636b"))"#
        );
    }

    #[test]
    fn a_program_is_read_back_as_it_was_written() {
        for (expr, expected) in [
            ("n === 3", InferredType::Bool),
            ("-5 + x", InferredType::Float { bits: 64 }),
            ("s === 'a \"quoted\" \\\\ line\\n'", InferredType::Bool),
            ("len(s) + floor(x)", int(true, 64)),
            ("(w >>> 2) & 7", int(false, 64)),
            ("ok ? 'yes' : 'no'", InferredType::Str),
        ] {
            reads_back(&written(expr, expected));
        }
        for text in [
            r#"(checked add i32 (field "count") (int i32 1))"#,
            r#"(checked neg i32 (member (payload) "delta"))"#,
            r#"(checked at u8 (utf8 (name "s")) (int u32 0))"#,
            r#"(otherwise (member (payload) "limit") (int u32 10))"#,
            r#"(call (name "render") (index (field "rows") (int u32 1)) (null))"#,
        ] {
            reads_back(text);
        }
    }

    /// The instructions only a template writes are read back as written.
    #[test]
    fn a_templates_instructions_are_read_back() {
        let text = concat!(
            r#"(apply "t" (subject) (parameter "p")) (list) (list (subject) (null))"#,
            r#" (variant "v") (variant "v" (record ("a" (subject))))"#,
            r#" (replaced 2 "0aff" (parameter "p"))"#,
        );
        let list = format!("(list {text})");
        let read = Instr::parse(&list).expect("instructions");
        assert_eq!(read.to_string(), list);
        assert!(matches!(&read, Instr::List(parts) if parts.len() == 6));
        assert_eq!(Instr::parse("(replaced 2 \"0a0\" (subject))"), None);
    }

    /// Every form a target writes a statement, a guard or a message as is read
    /// back as what it wrote.
    #[test]
    fn statements_guards_and_messages_are_read_back() {
        let text = concat!(
            r#"(assign (field "n") (bounded 4 (name "s")))"#,
            r#" (append 8 (field "l") (record ("a" (int u8 1))) (seq (raise "r" "m")))"#,
            r#" (clear (field "l")) (log "a") (log "a" (empty))"#,
            r#" (setverdict pass) (setverdict fail (text "why"))"#,
            r#" (start-timer "t") (start-timer "t" (micros 5))"#,
            r#" (start-timer "t" (seconds (int i64 1) (int i64 2)))"#,
            r#" (stop-timer "t") (dynamic-error "e") (bind-message)"#,
            r#" (receiving (seq (assign (field "n") (null))) (seq)) (condition-failed 2)"#,
        );
        let read = Stmt::parse_all(text).expect("statements");
        assert_eq!(read.len(), 15);
        let written: Vec<String> = read.iter().map(Stmt::to_string).collect();
        assert_eq!(written.join(" "), text);
        assert_eq!(Stmt::parse_all(""), Some(Vec::new()));
        assert_eq!(Stmt::parse_all("(assign (null))"), None);

        assert_eq!(Guard::parse(""), Some(Guard::default()));
        let guard = Guard::parse(r#"(then (bool true) (match (field "a")))"#).expect("a guard");
        assert_eq!(guard.condition, Some(Instr::Bool(true)));
        assert_eq!(guard.matched, Some(vec![Instr::Field("a".to_string())]));
        assert_eq!(
            Guard::parse("(match)").and_then(|g| g.matched),
            Some(Vec::new())
        );
        assert_eq!(
            Guard::parse("(bool false)").and_then(|g| g.condition),
            Some(Instr::Bool(false))
        );
        assert_eq!(Guard::parse("(then (bool true))"), None);

        let message = Message::parse(r#"(message "u" "e" (field "a"))"#).expect("a message");
        assert_eq!(message.to_string(), r#"(message "u" "e" (field "a"))"#);
        assert_eq!(Message::parse("(bool true)"), None);
    }

    #[test]
    fn what_is_no_program_is_not_read() {
        for text in [
            "",
            "a.b",
            "(bool yes)",
            "(int u8)",
            "(text \"open)",
            "(name \"a\") (name \"b\")",
            "(total wrappingAdd u8 (int u8 1))",
            "(checked neg i32 (int i32 1) (int i32 2))",
            "(bin nand bool bool (bool true) (bool true))",
            "(unknown)",
        ] {
            assert_eq!(Instr::parse(text), None, "{text:?}");
        }
        let deep = "(len ".repeat(MAX_DEPTH + 2) + "(null)" + &")".repeat(MAX_DEPTH + 2);
        assert_eq!(Instr::parse(&deep), None);
    }
}
