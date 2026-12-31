// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What an enum value may be used for in a `sce-static` document's expressions
// (docs/SCE_ACCEPTED_SUBSET.md §2.15).
//
// The expression typer declines to claim a type for an enum value
// ([`crate::forge::types::InferredType::from_sce_type`]): the integer an enum
// is carried as belongs to the enum document, which a statechart does not read
// the width of. That is the right answer for the layers that do arithmetic, and
// it leaves nothing to stop `mode == 3` or `mode + 1` or `mode = 7` from being
// accepted and written out, to fail in the generated code's own compiler where
// the author never sees the document.
//
// So this pass says it where the document is read. An enum value is one of
// five things — an `<alias>.<variant>`, a variable declared `enum:<alias>` (or
// a field or the value at a key of a map, read where it is held), a
// conditional whose two branches are values of one enum, the call of an
// imported algorithm that returns one, or `<alias>.fromNumber(n)` — and what it
// may be used for is deliberately small: stored in a variable of its own enum,
// logged, compared with `==` or `!=` to a value of that same enum, handed to an
// imported algorithm whose parameter takes that same enum, and handed to
// `<alias>.toNumber`, which reads the number its variant declares (docs/adr/0047).
// No ordering, no arithmetic, no argument to any other call.
//
// An algorithm's body is held to the same rule ([`check_algorithm`]): its
// parameters, locals, loop items and record fields are typed by the enum they
// are declared as, an element of a list of enum values by the list's, and its
// return by the signature. Before that pass an
// algorithm that returned an enum parameter as an `int64`, or an `int64` as an
// enum, passed `check` on every backend, and the Rust it generated
// (`fn status_number(s: Status) -> i64 { return s; }`) did not compile.

use crate::forge::algorithm_types::AlgorithmTypes;
use crate::forge::error::{ExprError, ForgeError};
use crate::forge::expr::{
    dotted_path, parse_to_ast, BinOp, ExprKind, Refusal, TypedExpr, OPTIONAL_VALUE,
};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::import_context::{CalleeEnum, ImportContext};

use crate::forge::model::{AlgorithmModel, AlgorithmStmt, AlgorithmValueType, SceType};
use crate::forge::type_ctx::INDEXED_ELEMENT;
use crate::forge::types::{InferredType, TypeCtx};

/// The enum each slot of a call of an imported algorithm holds, by the alias the
/// statechart imports it under ([`crate::forge::type_ctx::StaticScope::call_enums`]):
/// what an argument of the call is held to, and what the call is a value of.
#[derive(Debug, Clone)]
pub(crate) struct CallEnums {
    /// The alias the statechart imports the algorithm under, which a refusal names.
    pub callee: String,
    /// One per parameter, in order: the enum it takes, or `None` for a parameter
    /// that is not an enum.
    pub params: Vec<Option<EnumSlot>>,
    /// The enum it returns, if it returns one.
    pub ret: Option<EnumSlot>,
}

/// The enum a slot of a call holds, by the alias the importing document names
/// it, and whether the slot may be absent (docs/adr/0055): a parameter of
/// `optional<enum:…>` takes `null`, an optional value of its enum and a value of
/// it, and a return of one is an optional value of it.
#[derive(Debug, Clone)]
pub(crate) struct EnumSlot {
    pub alias: String,
    pub optional: bool,
}

impl EnumSlot {
    /// A slot of a value of the enum `alias`, which is never absent.
    pub fn present(alias: impl Into<String>) -> Self {
        Self {
            alias: alias.into(),
            optional: false,
        }
    }
}

/// What [`value_enum`] asks of the document it reads.
pub(crate) struct EnumReading<'r> {
    /// Which enum a variable or a field of the document is declared as, for the
    /// identifiers and paths that name one.
    pub var_alias: &'r dyn Fn(&str) -> Option<String>,
    /// The enums of the slots of the call a name is ([`CallEnums`]), for a name
    /// that is the call of an imported algorithm.
    pub calls: &'r dyn Fn(&str) -> Option<CallEnums>,
}

/// The enum alias `expr` is a value of, or `None` when it is not an enum
/// value — refused when it uses one for what an enum value is not for.
pub(crate) fn value_enum(
    expr: &str,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<Option<String>, Refusal> {
    let ast = parse_to_ast(expr)?;
    class_of(&ast, ctx, reading)
}

/// What a value is as far as an enum goes: a value of one, an optional value of
/// one (docs/adr/0055), `null`, or neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Held {
    /// No enum's: a number, a bool, a text, or an optional value of one.
    Neither,
    /// A value of the enum of this alias.
    Enum(String),
    /// An optional value of the enum of this alias: absent, or a value of it.
    Optional(String),
    /// `null`, which is an optional value of the enum of the place it lands in.
    Null,
}

impl Held {
    /// The alias of the enum this is a value of, when it is a present one: what
    /// [`value_enum`] answers.
    pub(crate) fn present_enum(self) -> Option<String> {
        match self {
            Held::Enum(alias) => Some(alias),
            Held::Neither | Held::Optional(_) | Held::Null => None,
        }
    }
}

/// [`Held`] of `expr`, refused when it uses an enum value for what an enum value
/// is not for, as [`value_enum`] refuses it.
pub(crate) fn value_held(
    expr: &str,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<Held, Refusal> {
    let ast = parse_to_ast(expr)?;
    held(&ast, ctx, reading)
}

/// [`Held`] of a tree its caller parsed and typed, refused as [`value_held`]
/// refuses `expr`: for a reader that types a form the language is extended by
/// before this reads it, a contract's `old(e)` ([`crate::forge::contract`]).
pub(crate) fn tree_held(
    ast: &TypedExpr,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<Held, Refusal> {
    held(ast, ctx, reading)
}

/// The path the present value of the optional value at `holder` is read at
/// (`due` gives `due.value`): where the enum an `optional<enum:…>` holds is
/// registered, since that path, and not the optional value, is a value of it.
pub fn present_value_path(holder: &str) -> String {
    format!("{holder}.{OPTIONAL_VALUE}")
}

/// The optional value whose present value `path` reads (`due.value` gives
/// `due`), the inverse of [`present_value_path`].
pub(crate) fn present_value_of(path: &str) -> Option<&str> {
    path.strip_suffix(OPTIONAL_VALUE)?.strip_suffix('.')
}

/// The enum `node` holds an optional value of, when it names a path that does:
/// a variable, a field of a record or of the payload, a loop item's field, and
/// the field of the element a list of records is indexed at. The path is one
/// `ctx` types optional, so a record's field named `value` is that field.
fn optional_enum_at(
    node: &TypedExpr,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Option<String> {
    let path = match dotted_path(node) {
        Some(path) => path,
        None => {
            let ExprKind::Member { object, property } = &node.kind else {
                return None;
            };
            let ExprKind::Index { object: list, .. } = &object.kind else {
                return None;
            };
            let ExprKind::Ident(name) = &list.kind else {
                return None;
            };
            format!("{name}{INDEXED_ELEMENT}{property}")
        }
    };
    if !ctx.lookup_var(&path).is_optional() {
        return None;
    }
    (reading.var_alias)(&present_value_path(&path))
}

/// [`Held`] of one node. An optional value of an enum is compared with `===`
/// and `!==` to `null` and to a value, present or optional, of the same enum;
/// read with `??` and a default of that enum; and is a branch of a conditional
/// whose other branch is `null` or a value of that enum, which is then an
/// optional value of it. A value of an enum is never absent, so `null` beside
/// one, and `??` on one, are refused.
fn held(node: &TypedExpr, ctx: &TypeCtx<'_>, reading: &EnumReading<'_>) -> Result<Held, Refusal> {
    if matches!(node.kind, ExprKind::NullLit) {
        return Ok(Held::Null);
    }
    if let Some(alias) = optional_enum_at(node, ctx, reading) {
        return Ok(Held::Optional(alias));
    }
    match &node.kind {
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            if class_of(condition, ctx, reading)?.is_some() {
                return Err(refuse(condition, "an enum value as a condition"));
            }
            let then = held(consequent, ctx, reading)?;
            let otherwise = held(alternate, ctx, reading)?;
            match (then, otherwise) {
                (Held::Neither | Held::Null, Held::Neither) | (Held::Neither, Held::Null) => {
                    Ok(Held::Neither)
                }
                (Held::Null, Held::Null) => Ok(Held::Null),
                (Held::Enum(a), Held::Enum(b)) if a == b => Ok(Held::Enum(a)),
                (Held::Enum(a) | Held::Optional(a), Held::Null)
                | (Held::Null, Held::Enum(a) | Held::Optional(a)) => Ok(Held::Optional(a)),
                (Held::Enum(a) | Held::Optional(a), Held::Enum(b) | Held::Optional(b))
                    if a == b =>
                {
                    Ok(Held::Optional(a))
                }
                _ => Err(refuse(
                    node,
                    "a conditional whose branches are not both values of one enum (present, \
                     optional or `null`), or both not enum values",
                )),
            }
        }
        ExprKind::Binary {
            op: BinOp::Coalesce,
            left,
            right,
        } => match (held(left, ctx, reading)?, held(right, ctx, reading)?) {
            (Held::Optional(a), Held::Enum(b)) if a == b => Ok(Held::Enum(a)),
            (Held::Optional(a), Held::Optional(b)) if a == b => Ok(Held::Optional(a)),
            (Held::Optional(a), Held::Null) => Ok(Held::Optional(a)),
            (Held::Optional(a), _) => Err(refuse(
                right,
                &format!(
                    "a default that is not of the enum `{a}` for an optional value of it (write \
                     `{a}.<variant>`, or another value of that enum)"
                ),
            )),
            (Held::Enum(a), _) => Err(refuse(
                left,
                &format!("`??` on a value of the enum `{a}`, which is never absent"),
            )),
            (_, Held::Enum(_) | Held::Optional(_)) => Err(refuse(right, NOT_AN_OPERAND)),
            _ => Ok(Held::Neither),
        },
        // The call of an imported algorithm that returns an optional value of an
        // enum is one, its arguments held to the enums its parameters take as
        // any call's are.
        ExprKind::Call { callee, .. } => {
            let present = class_of(node, ctx, reading)?;
            let optional = match &callee.kind {
                ExprKind::Ident(name) => (reading.calls)(name)
                    .and_then(|slots| slots.ret)
                    .filter(|slot| slot.optional),
                _ => None,
            };
            Ok(match (present, optional) {
                (Some(alias), _) => Held::Enum(alias),
                (None, Some(slot)) => Held::Optional(slot.alias),
                (None, None) => Held::Neither,
            })
        }
        _ => Ok(class_of(node, ctx, reading)?.map_or(Held::Neither, Held::Enum)),
    }
}

/// A refusal placed on `node`.
fn refuse(node: &TypedExpr, what: &str) -> Refusal {
    ExprError::UnsupportedConstruct {
        construct: what.to_string(),
        observed: None,
    }
    .at(node.span.clone())
}

/// What an enum value used where none may stand is refused as.
const NOT_AN_OPERAND: &str = "an enum value used as an operand or an argument (an enum value is \
     compared with === and !== to one of its own enum, stored in a variable of it, logged, \
     handed to an imported algorithm whose parameter takes that enum, or read as the number its \
     variant declares by `<alias>.toNumber(value)`)";

fn class_of(
    node: &TypedExpr,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<Option<String>, Refusal> {
    match &node.kind {
        // `<alias>.<variant>`: the variant itself was judged against the
        // enum's own set by the expression pass that ran before this one.
        ExprKind::Member { object, property } => {
            if let ExprKind::Ident(alias) = &object.kind {
                if ctx.lookup_enum(alias).is_some() {
                    return Ok(Some(alias.clone()));
                }
            }
            // `<record>.<field>` or `_event.data.<field>`: the path of a field of
            // a record, or of the payload, that holds an enum — whatever the
            // number of names it is spelled in.
            if let Some(held) = dotted_path(node).and_then(|path| (reading.var_alias)(&path)) {
                return Ok(Some(held));
            }
            // `<list>[<index>].<field>`: the field of the element a list of records
            // is indexed at, held under `<list>[].<field>` whatever the index is.
            if let ExprKind::Index {
                object: list,
                index,
            } = &object.kind
            {
                if let ExprKind::Ident(name) = &list.kind {
                    if let Some(held) =
                        (reading.var_alias)(&format!("{name}{INDEXED_ELEMENT}{property}"))
                    {
                        index_held(list, index, ctx, reading)?;
                        return Ok(Some(held));
                    }
                }
                // An enum field or a union's tag read through an element of any
                // list (`_event.data.lines[i].color`, `_event.data.shapes[i].kind`,
                // docs/adr/0092, section 6.1), or through the value at a key of a
                // map (`m[k].kind`, docs/adr/0108, D3): the place the read writes,
                // every index an element.
                if let Some(held) =
                    crate::forge::expr::place_path(node).and_then(|path| (reading.var_alias)(&path))
                {
                    index_held(list, index, ctx, reading)?;
                    return Ok(Some(held));
                }
            }
            nothing_but(node, ctx, reading)
        }
        // `<map>[<key>]`: the value at a key of a map of enum values is a value
        // of that enum (docs/adr/0108, D3), read at the place the read writes,
        // the key an element as a list's index is, so it is held to its enum as
        // a variable of the enum is; a key of an enum is a value of the enum the
        // map is keyed by.
        ExprKind::Index { object, index }
            if crate::forge::expr::keyed_place(object, ctx).is_some() =>
        {
            index_held(object, index, ctx, reading)?;
            Ok(crate::forge::expr::place_path(node).and_then(|path| (reading.var_alias)(&path)))
        }
        // `<list>[<index>]`: an element of a list of enum values an algorithm
        // holds is a value of that enum, whatever the index is.
        ExprKind::Index { object, index } => match listed_enum(object, ctx) {
            Some(alias) => {
                index_held(object, index, ctx, reading)?;
                Ok(Some(alias))
            }
            None => nothing_but(node, ctx, reading),
        },
        ExprKind::Ident(name) => Ok((reading.var_alias)(name)),
        // A conditional and a read with a default are values of an enum when
        // [`held`] says they are present ones; an optional one is no value of it.
        ExprKind::Conditional { .. }
        | ExprKind::Binary {
            op: BinOp::Coalesce,
            ..
        } => Ok(match held(node, ctx, reading)? {
            Held::Enum(alias) => Some(alias),
            Held::Neither | Held::Optional(_) | Held::Null => None,
        }),
        // Equality is total over an optional value (docs/adr/0055): an optional
        // value of an enum is compared with `null` and with a value, present or
        // optional, of the same enum.
        ExprKind::Binary {
            op: BinOp::StrictEq | BinOp::StrictNeq,
            left,
            right,
        } => {
            let l = held(left, ctx, reading)?;
            let r = held(right, ctx, reading)?;
            match (l, r) {
                (Held::Neither | Held::Null, Held::Neither | Held::Null) => Ok(None),
                (Held::Optional(_), Held::Null) | (Held::Null, Held::Optional(_)) => Ok(None),
                (Held::Enum(a) | Held::Optional(a), Held::Enum(b) | Held::Optional(b))
                    if a == b =>
                {
                    Ok(None)
                }
                (Held::Enum(a), Held::Null) | (Held::Null, Held::Enum(a)) => Err(refuse(
                    node,
                    &format!(
                        "`null` beside a value of the enum `{a}`, which is never absent (`null` \
                         is compared with an optional value)"
                    ),
                )),
                _ => Err(refuse(
                    node,
                    "a comparison of an enum value with anything but a value of the same enum",
                )),
            }
        }
        // A conversion of an imported enum: `toNumber` takes a value of the enum
        // and is the number its variant declares, and `fromNumber` takes a number
        // and is a value of the enum (docs/adr/0047).
        ExprKind::Call { callee, args, .. }
            if crate::forge::expr::is_enum_conversion(callee, ctx) =>
        {
            let ExprKind::Member { object, property } = &callee.kind else {
                return nothing_but(node, ctx, reading);
            };
            let ExprKind::Ident(alias) = &object.kind else {
                return nothing_but(node, ctx, reading);
            };
            let to_number = property == crate::forge::types::ENUM_TO_NUMBER;
            for arg in args {
                let held = class_of(arg, ctx, reading)?;
                let wrong = match (to_number, held) {
                    (true, Some(held)) if held == *alias => None,
                    (true, Some(held)) => Some(format!(
                        "a value of the enum `{held}` handed to `{alias}.{property}`, which takes \
                         a value of the enum `{alias}`"
                    )),
                    (true, None) => Some(format!(
                        "a value that is not of the enum `{alias}` handed to `{alias}.{property}`, \
                         which takes a value of that enum (write `{alias}.<variant>`, or a \
                         variable or a field of the enum)"
                    )),
                    (false, None) => None,
                    (false, Some(held)) => Some(format!(
                        "a value of the enum `{held}` handed to `{alias}.{property}`, which takes \
                         a number (`{held}.{}(value)` reads the number its variant declares)",
                        crate::forge::types::ENUM_TO_NUMBER
                    )),
                };
                if let Some(wrong) = wrong {
                    return Err(refuse(arg, &wrong));
                }
            }
            Ok((!to_number).then(|| alias.clone()))
        }
        // The call of an imported algorithm: each argument is held to the enum its
        // parameter takes, which the statechart and the algorithm import from one
        // document (docs/SCE_ACCEPTED_SUBSET.md §2.15), and the call is a value of
        // the enum it returns.
        ExprKind::Call { callee, args, .. } => {
            let slots = match &callee.kind {
                ExprKind::Ident(name) => (reading.calls)(name),
                _ => None,
            };
            let Some(slots) = slots else {
                return nothing_but(node, ctx, reading);
            };
            for (index, arg) in args.iter().enumerate() {
                let slot = slots.params.get(index).cloned().flatten();
                // A parameter of an optional value of an enum takes `null`, an
                // optional value of its enum and a value of it, which is present
                // (docs/adr/0055); anything else is no value of the enum.
                if let Some(EnumSlot {
                    alias: wanted,
                    optional: true,
                }) = &slot
                {
                    match held(arg, ctx, reading)? {
                        Held::Null => {}
                        Held::Enum(given) | Held::Optional(given) if given == *wanted => {}
                        Held::Enum(given) => {
                            return Err(refuse(
                                arg,
                                &format!(
                                    "a value of the enum `{given}` handed to `{}`, whose \
                                     parameter takes an optional value of the enum `{wanted}`",
                                    slots.callee
                                ),
                            ))
                        }
                        Held::Optional(given) => {
                            return Err(refuse(
                                arg,
                                &format!(
                                    "an optional value of the enum `{given}` handed to `{}`, \
                                     whose parameter takes an optional value of the enum \
                                     `{wanted}`",
                                    slots.callee
                                ),
                            ))
                        }
                        Held::Neither => {
                            return Err(refuse(
                                arg,
                                &format!(
                                    "a value that is neither `null` nor of the enum `{wanted}` \
                                     handed to `{}`, whose parameter takes an optional value of \
                                     it (write `{wanted}.<variant>`, `null`, or a variable or a \
                                     field of that enum)",
                                    slots.callee
                                ),
                            ))
                        }
                    }
                    continue;
                }
                let held = class_of(arg, ctx, reading)?;
                let wanted = slot.map(|slot| slot.alias);
                match (wanted, held) {
                    (None, None) => {}
                    (Some(wanted), Some(held)) if wanted == held => {}
                    (Some(wanted), Some(held)) => {
                        return Err(refuse(
                            arg,
                            &format!(
                                "a value of the enum `{held}` handed to `{}`, whose parameter \
                                 takes a value of the enum `{wanted}`",
                                slots.callee
                            ),
                        ))
                    }
                    (Some(wanted), None) => {
                        return Err(refuse(
                            arg,
                            &format!(
                                "a value that is not of the enum `{wanted}` handed to `{}`, \
                                 whose parameter takes one (write `{wanted}.<variant>`, or a \
                                 variable or a field of that enum)",
                                slots.callee
                            ),
                        ))
                    }
                    (None, Some(_)) => return Err(refuse(arg, NOT_AN_OPERAND)),
                }
            }
            // A return of an optional value of an enum is no value of the enum
            // ([`held`] reads it as one that may be absent).
            Ok(slots
                .ret
                .filter(|slot| !slot.optional)
                .map(|slot| slot.alias))
        }
        // A rounding of a decimal takes its mode, its last operand, from the one
        // enum of the modes (docs/adr/0162, D4); its other operands, and those of
        // a conversion to a real, are numbers.
        ExprKind::Decimal { op, operands } => {
            let (numbers, mode) = match operands.split_last() {
                Some((mode, numbers)) if op.takes_a_mode() => (numbers, Some(mode)),
                _ => (operands.as_slice(), None),
            };
            for number in numbers {
                if class_of(number, ctx, reading)?.is_some() {
                    return Err(refuse(number, NOT_AN_OPERAND));
                }
            }
            let Some(mode) = mode else {
                return Ok(None);
            };
            let of = class_of(mode, ctx, reading)?;
            let named = of
                .as_deref()
                .and_then(|alias| ctx.lookup_enum(alias))
                .is_some_and(|scope| scope.names_roundings);
            if named {
                return Ok(None);
            }
            Err(refuse(
                mode,
                &format!(
                    "{} as the rounding mode of {}, which is a value of the enum \
                     `sce:std/decimal/rounding.scxml` (import it and write \
                     `<alias>.ties_to_even`, or a variable or a field of that enum)",
                    of.map_or("a value of no enum".to_string(), |alias| format!(
                        "a value of the enum `{alias}`"
                    )),
                    op.name()
                ),
            ))
        }
        _ => nothing_but(node, ctx, reading),
    }
}

/// The enum an element of the list `object` names is a value of, when it names
/// a `list<enum:<alias>>` parameter or local of an algorithm (SCE_FORGE.md
/// §4.12), by the alias the algorithm imports the enum under. `None` for any
/// other list, and for any other node.
///
/// A statechart's list is a place of the one value type whose elements its
/// scope types ([`TypeCtx::reads_elements_of`]), read by the statechart's own
/// rules; this is an algorithm's rule, and passes such a list by.
fn listed_enum(object: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<String> {
    let ExprKind::Ident(name) = &object.kind else {
        return None;
    };
    if ctx.reads_elements_of(name) {
        return None;
    }
    match ctx.lookup_var(name) {
        InferredType::List(elem) | InferredType::ListBuffer(elem) => {
            elem.enum_alias().map(str::to_string)
        }
        _ => None,
    }
}

/// Refuses `index`, the index of `object[index]`, where it is a value of an
/// enum and no key of the map `object` names: a list is indexed by a number,
/// and a map keyed by an enum by a value of that enum (docs/adr/0108, D3).
fn index_held(
    object: &TypedExpr,
    index: &TypedExpr,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<(), Refusal> {
    let Some(given) = class_of(index, ctx, reading)? else {
        return Ok(());
    };
    let key = crate::forge::expr::keyed_place(object, ctx)
        .and_then(|place| place.map_key())
        .and_then(|key| crate::forge::value_path::enum_alias(ctx.value_scope?, &key));
    if key.as_deref() == Some(given.as_str()) {
        Ok(())
    } else {
        Err(refuse(index, "an enum value as an index"))
    }
}

/// `node` is none of the shapes an enum value can take: no part of it may be
/// one either, since an operator or a call has no meaning for an enum value.
fn nothing_but(
    node: &TypedExpr,
    ctx: &TypeCtx<'_>,
    reading: &EnumReading<'_>,
) -> Result<Option<String>, Refusal> {
    for child in node.children() {
        if class_of(child, ctx, reading)?.is_some() {
            return Err(refuse(child, NOT_AN_OPERAND));
        }
    }
    Ok(None)
}

/// What a place of an algorithm's body holds: a value of one enum, by the alias the
/// algorithm imports it under; a number, a bool, a string or bytes; or a record or a
/// list, which is named and not computed, and holds no enum value whole.
enum Slot {
    Enum(String),
    /// An optional value of the enum of this alias (docs/adr/0055): `null`, or
    /// a value, present or optional, of that enum.
    OptionalEnum(String),
    Scalar,
    Named,
}

impl Slot {
    /// The place a value of `ty` is declared to stand in.
    fn of(ty: &AlgorithmValueType) -> Self {
        // An optional value is a place of the kind its present value is.
        match ty.optional_elem().map(|elem| elem.scalar()) {
            Some(Some(SceType::Enum(reference))) => {
                return Self::OptionalEnum(reference.alias.clone())
            }
            Some(Some(_)) => return Self::Scalar,
            Some(None) => return Self::Named,
            None => {}
        }
        match ty.scalar() {
            Some(SceType::Enum(reference)) => Self::Enum(reference.alias.clone()),
            Some(_) => Self::Scalar,
            None => Self::Named,
        }
    }

    /// The place a parameter of a call that holds the enum `slot` names (`None` for
    /// a parameter that holds none) is: a place of that enum, or of an optional
    /// value of it (docs/adr/0055).
    fn of_call(slot: Option<&EnumSlot>) -> Self {
        match slot {
            None => Self::Scalar,
            Some(slot) if slot.optional => Self::OptionalEnum(slot.alias.clone()),
            Some(slot) => Self::Enum(slot.alias.clone()),
        }
    }
}

/// Every expression of the algorithm `m`'s body held to the rule this module
/// keeps for a statechart: an enum value stands only where a value of that enum
/// is declared — a parameter, a local, a record field or a slot of a call of that
/// enum, or the return of an algorithm that returns it — and a number never does.
/// `imports` is the algorithm's own, enriched ([`crate::forge::import_context::ImportContext::enum_slots`] names
/// the enum each slot of an imported algorithm holds). Judged once, before any
/// backend renders the body, so the verdict does not depend on the backend.
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    let types = AlgorithmTypes::collect(m, imports)?;
    let ctx = types.type_ctx(m, imports);
    let var_alias = |path: &str| types.enum_at(path).map(str::to_string);
    let calls = |name: &str| callee_enums(imports, name);
    let reading = EnumReading {
        var_alias: &var_alias,
        calls: &calls,
    };
    let walk = AlgorithmWalk {
        m,
        types: &types,
        imports,
        ctx: &ctx,
        reading: &reading,
    };
    walk.block(&m.body)
}

/// The enums of the slots of the algorithm `name` names — its alias, or the
/// `<alias>.<name>` spelling a `<sce:call>` may write — among `imports`.
pub(crate) fn callee_enums(imports: &[ImportContext], name: &str) -> Option<CallEnums> {
    let alias = name.split_once('.').map_or(name, |(alias, _)| alias);
    let import = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "algorithm")?;
    let slots = import.enum_slots.as_ref()?;
    // A slot of one algorithm's call of another holds a value of an enum, or an
    // optional value of one (docs/adr/0055), by the alias this body imports it under
    // ([`crate::forge::import_context::CalleeEnumSlots`]).
    let slot = |held: &CalleeEnum| EnumSlot {
        alias: held.alias.clone(),
        optional: held.optional,
    };
    Some(CallEnums {
        callee: alias.to_string(),
        params: slots
            .params
            .iter()
            .map(|held| held.as_ref().map(slot))
            .collect(),
        ret: slots.ret.as_ref().map(slot),
    })
}

/// The walk of one algorithm's body ([`check_algorithm`]).
struct AlgorithmWalk<'w, 'c> {
    m: &'w AlgorithmModel,
    types: &'w AlgorithmTypes<'w>,
    imports: &'w [ImportContext],
    ctx: &'w TypeCtx<'c>,
    reading: &'w EnumReading<'w>,
}

impl AlgorithmWalk<'_, '_> {
    fn block(&self, body: &[AlgorithmStmt]) -> Result<(), ForgeError> {
        body.iter().try_for_each(|stmt| self.statement(stmt))
    }

    fn statement(&self, stmt: &AlgorithmStmt) -> Result<(), ForgeError> {
        match stmt {
            AlgorithmStmt::Var {
                sce_type,
                init: Some(init),
                init_spelling,
                ..
            } => self.expect(init, init_spelling.as_ref(), &Slot::of(sce_type)),
            AlgorithmStmt::Var { init: None, .. } => Ok(()),
            AlgorithmStmt::RecordVar { name, fields, .. } => {
                let record = self
                    .types
                    .records
                    .iter()
                    .find(|(held, _, _)| *held == name.as_str())
                    .map(|(_, _, record)| *record);
                for field in fields {
                    let slot = match record.and_then(|r| r.field(&field.name)) {
                        Some(declared) => Slot::of(&declared.ty.value_type()),
                        // A field the schema does not declare is refused where the
                        // record is resolved; its value is judged as a number's.
                        None => Slot::Scalar,
                    };
                    self.expect(&field.expr, field.expr_spelling.as_ref(), &slot)?;
                }
                Ok(())
            }
            AlgorithmStmt::RecordFromCall {
                init,
                init_spelling,
                ..
            } => self.expect(init, init_spelling.as_ref(), &Slot::Named),
            // A union local's tag is a value of its enum, and each field of its
            // case is held to the enum it declares, as a record local's field
            // is (docs/adr/0092, section 6.1 item 5).
            AlgorithmStmt::UnionVar { name, fields, .. } => {
                for field in fields {
                    let slot = self.place(&format!("{name}.{}", field.name));
                    self.expect(&field.expr, field.expr_spelling.as_ref(), &slot)?;
                }
                Ok(())
            }
            // A union local copied whole from an element names a value of no
            // enum; its index is read as any expression is (docs/adr/0099,
            // section 5.2).
            AlgorithmStmt::UnionCopied {
                init,
                init_spelling,
                ..
            } => self.expect(init, init_spelling.as_ref(), &Slot::Named),
            AlgorithmStmt::Assign {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                let slot = self.place(target.trim());
                self.expect(expr, expr_spelling.as_ref(), &slot)
            }
            AlgorithmStmt::Append {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                let slot = self.buffer_element(target.trim());
                self.expect(expr, expr_spelling.as_ref(), &slot)
            }
            // A map's key and value each stand in a place of the map's key and
            // value type (docs/adr/0108, D3); a set's put names no value.
            AlgorithmStmt::Put {
                target,
                key,
                key_spelling,
                expr,
                expr_spelling,
                ..
            } => {
                let map = self.map_type(target.trim());
                let key_slot = map
                    .and_then(|ty| ty.map_key())
                    .map_or(Slot::Scalar, Slot::of);
                self.expect(key, key_spelling.as_ref(), &key_slot)?;
                match (expr, map) {
                    (Some(expr), Some(AlgorithmValueType::Map { value, .. })) => {
                        self.expect(expr, expr_spelling.as_ref(), &Slot::of(value))
                    }
                    (Some(expr), _) => self.expect(expr, expr_spelling.as_ref(), &Slot::Scalar),
                    (None, _) => Ok(()),
                }
            }
            AlgorithmStmt::Remove {
                target,
                key,
                key_spelling,
                ..
            } => {
                let key_slot = self
                    .map_type(target.trim())
                    .and_then(|ty| ty.map_key())
                    .map_or(Slot::Scalar, Slot::of);
                self.expect(key, key_spelling.as_ref(), &key_slot)
            }
            AlgorithmStmt::Clear { .. } => Ok(()),
            AlgorithmStmt::If {
                cond,
                cond_spelling,
                then_body,
                else_body,
                else_location: _,
            } => {
                self.expect(cond, cond_spelling.as_ref(), &Slot::Scalar)?;
                self.block(then_body)?;
                else_body.as_deref().map_or(Ok(()), |body| self.block(body))
            }
            AlgorithmStmt::While {
                cond,
                cond_spelling,
                body,
                ..
            } => {
                self.expect(cond, cond_spelling.as_ref(), &Slot::Scalar)?;
                self.block(body)
            }
            AlgorithmStmt::Foreach { body, .. } => self.block(body),
            AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } => {
                let slot = self
                    .m
                    .signature
                    .return_type
                    .as_ref()
                    .map_or(Slot::Scalar, Slot::of);
                self.expect(expr, expr_spelling.as_ref(), &slot)
            }
            AlgorithmStmt::Return { expr: None, .. } => Ok(()),
            AlgorithmStmt::Call { target, args, .. } => {
                let slots = callee_enums(self.imports, target.trim());
                for (index, arg) in args.iter().enumerate() {
                    let wanted = slots
                        .as_ref()
                        .and_then(|s| s.params.get(index))
                        .and_then(Option::as_ref);
                    self.expect(&arg.expr, arg.spelling.as_ref(), &Slot::of_call(wanted))?;
                }
                Ok(())
            }
            AlgorithmStmt::Require {
                cond,
                cond_spelling,
            } => self.expect(cond, cond_spelling.as_ref(), &Slot::Scalar),
            // docs/adr/0165, amendment of 2026-12-22: a graph's expressions and
            // a statement's roots are held to a vertex's type or to an unsigned
            // integer, neither of them an enum's, where the graph is judged
            // ([`crate::forge::algorithm_graph::check_algorithm`]).
            AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => Ok(()),
            // docs/adr/0209, D2: no written document holds a static statement.
            AlgorithmStmt::Static(_) => Ok(()),
        }
    }

    /// The place the path `target` names is, as a value written to it stands in
    /// it: a place of an enum, of an optional value of one, or of a number.
    fn place(&self, target: &str) -> Slot {
        match self.types.enum_at(target) {
            Some(alias) => Slot::Enum(alias.to_string()),
            None => self
                .types
                .enum_at(&present_value_path(target))
                .map_or(Slot::Scalar, |alias| Slot::OptionalEnum(alias.to_string())),
        }
    }

    /// The place an element appended to the buffer local `target` stands in.
    fn buffer_element(&self, target: &str) -> Slot {
        use crate::forge::model::AlgorithmBinding;
        self.m
            .body_bindings()
            .into_iter()
            .find_map(|binding| match binding {
                AlgorithmBinding::Local { name, sce_type } if name == target => {
                    Some(match sce_type.list_elem() {
                        Some(elem) => Slot::of(elem),
                        None => Slot::Scalar,
                    })
                }
                _ => None,
            })
            .unwrap_or(Slot::Scalar)
    }

    /// The type of the map or set parameter or local `target` names
    /// (docs/adr/0108, D5), whose key and value a statement of it writes.
    fn map_type(&self, target: &str) -> Option<&AlgorithmValueType> {
        use crate::forge::model::AlgorithmBinding;
        let param = self
            .m
            .signature
            .params
            .iter()
            .find(|p| p.name == target)
            .map(|p| &p.sce_type);
        param
            .or_else(|| {
                self.m
                    .body_bindings()
                    .into_iter()
                    .find_map(|binding| match binding {
                        AlgorithmBinding::Local { name, sce_type } if name == target => {
                            Some(sce_type)
                        }
                        _ => None,
                    })
            })
            .filter(|ty| ty.map_key().is_some())
    }

    /// `expr`, written at `spelling`, held to the place `slot` it stands in.
    fn expect(
        &self,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        slot: &Slot,
    ) -> Result<(), ForgeError> {
        let site = ExpressionSite::new(expr, spelling);
        let held = value_held(expr, self.ctx, self.reading).map_err(|r| site.place(r))?;
        let construct = match (slot, held) {
            (Slot::Named, _) | (Slot::Scalar, Held::Neither | Held::Null) => return Ok(()),
            (Slot::Enum(wanted), Held::Enum(held)) if *wanted == held => return Ok(()),
            (Slot::OptionalEnum(_), Held::Null) => return Ok(()),
            (Slot::OptionalEnum(wanted), Held::Enum(held) | Held::Optional(held))
                if *wanted == held =>
            {
                return Ok(())
            }
            (Slot::Scalar, Held::Enum(held)) => format!(
                "a value of the enum `{held}` where a number or a bool is expected \
                 (`{held}.toNumber(value)` is the number its variant declares)"
            ),
            (Slot::Scalar, Held::Optional(held)) => format!(
                "an optional value of the enum `{held}` where a number or a bool is expected"
            ),
            (Slot::Enum(wanted) | Slot::OptionalEnum(wanted), Held::Enum(held)) => format!(
                "a value of the enum `{held}` where a value of the enum `{wanted}` is declared"
            ),
            (Slot::Enum(wanted), Held::Optional(held)) => format!(
                "an optional value of the enum `{held}` where a value of the enum `{wanted}` is \
                 declared, which is never absent (read it with `??` and a default, or with \
                 `.value` where a `!== null` test proves it present)"
            ),
            (Slot::OptionalEnum(wanted), Held::Optional(held)) => format!(
                "an optional value of the enum `{held}` where an optional value of the enum \
                 `{wanted}` is declared"
            ),
            (Slot::Enum(wanted), Held::Neither | Held::Null) => format!(
                "a value that is not of the enum `{wanted}` where a value of it is declared \
                 (write `{wanted}.<variant>`, or a parameter, a local or a field of that enum)"
            ),
            (Slot::OptionalEnum(wanted), Held::Neither) => format!(
                "a value that is neither `null` nor of the enum `{wanted}` where an optional \
                 value of it is declared (write `{wanted}.<variant>`, `null`, or a parameter, a \
                 local or a field of that enum)"
            ),
        };
        Err(site.place(
            ExprError::UnsupportedConstruct {
                construct,
                observed: Some(expr.trim().to_string()),
            }
            .at(None),
        ))
    }
}
