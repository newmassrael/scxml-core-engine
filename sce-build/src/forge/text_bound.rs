// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bound of an expression's text: the most bytes of the string a value
//! denotes, computed beside type inference (docs/adr/0086, section 8.6 (c)).
//!
//! The analysis is abstract interpretation with a domain of its own, the
//! lengths, over the tree [`crate::forge::expr`] parses and the environment
//! ([`TypeCtx`]) its inference reads. The type stays what
//! [`InferredType`] says, and the length is a second fact about the same
//! value: two expressions of one type are of one type whatever their bounds,
//! so the type keeps an equality that says what it means.
//!
//! The rules follow the lattice of lengths, whose top is [`TextBound::Unbounded`]:
//! - a typed place takes the `B` of its `string[B]` (a variable's
//!   `sce:capacity`, a record's or a payload's field's `sce:max-size`, a loop
//!   item's field, a field of a record an algorithm holds at any depth or of
//!   an item of a collection it walks), read
//!   through the place's declared type ([`TypeCtx::declared_place`]), the
//!   bound a parameter states, or the bound the data model declares for its
//!   name;
//! - a string literal takes the bytes of the text it denotes, its escapes read;
//! - a concatenation takes the saturating sum of its operands', a conditional
//!   the larger of its branches', and `x ?? d` the larger of `x`'s present text
//!   and `d`'s;
//! - a number or a boolean, read as text, takes the longest text of its type
//!   ([`longest_text`], the one table);
//! - a normal form of a text takes its operand's times the form's growth,
//!   `nfc(t)` three times `t`'s and `nfkc(t)` the pin's factor times it
//!   (docs/adr/0188, D6);
//! - a call takes the bound its callee's signature states on what it returns
//!   (an algorithm's `string[N]`, a helper's `returns-max-size`); a call
//!   whose callee states none has none;
//! - anything else has no bound, and says why, naming the subexpression that
//!   has none.
//!
//! A byte string an expression computes is bounded by the same reading of
//! places and calls ([`byte_string_bound_of`]): its length is its bytes, as a
//! text's is, and a text read as its bytes is bounded as the text is.
//!
//! One analysis for every lane. The C11 join of strings sizes its buffer by it
//! ([`crate::forge::expr`]), and the C11 size calculus measures the data a
//! machine writes by it ([`crate::forge::static_lowering`]).

use std::ops::Range;

use crate::forge::expr::reading::where_proven;
use crate::forge::expr::{self, BinOp, ExprKind, Refusal, TypedExpr};
use crate::forge::types::{InferredType, TypeCtx};
use crate::forge::value_type::ValueType;

/// The most bytes of the text an expression denotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextBound {
    /// At most this many bytes.
    Bounded(u64),
    /// No bound the build knows, and why.
    Unbounded(Unbounded),
}

/// Why an expression has no text bound: the subexpression that has none, as
/// the range of the text it was parsed from, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbounded {
    /// The range of the subexpression in the text the expression was parsed
    /// from; `None` for a node no text spells, which is reported as the whole.
    pub span: Option<Range<usize>>,
    /// What the subexpression is, as a refusal states it.
    pub why: String,
}

impl Unbounded {
    fn at(node: &TypedExpr, why: impl Into<String>) -> Self {
        Self {
            span: node.span.clone(),
            why: why.into(),
        }
    }

    /// The text of the subexpression that has no bound, in `source`, the text
    /// the expression was parsed from: the whole of it where the node records
    /// no range.
    pub fn subexpression<'s>(&self, source: &'s str) -> &'s str {
        self.span
            .clone()
            .and_then(|range| source.get(range))
            .unwrap_or(source)
            .trim()
    }

    /// The reason as a refusal states it: the subexpression of `source` and
    /// why it has no bound.
    pub fn describe(&self, source: &str) -> String {
        format!("`{}` {}", self.subexpression(source), self.why)
    }
}

impl TextBound {
    /// The bound, when there is one.
    pub fn bounded(&self) -> Option<u64> {
        match self {
            TextBound::Bounded(bytes) => Some(*bytes),
            TextBound::Unbounded(_) => None,
        }
    }

    /// The bound of a text made of this one and then `other`: the saturating
    /// sum, or the first of the two that has none.
    pub fn plus(self, other: TextBound) -> TextBound {
        match (self, other) {
            (TextBound::Bounded(a), TextBound::Bounded(b)) => {
                TextBound::Bounded(a.saturating_add(b))
            }
            (TextBound::Unbounded(why), _) | (_, TextBound::Unbounded(why)) => {
                TextBound::Unbounded(why)
            }
        }
    }

    /// The bound of a text at most `factor` times as long as this one: the
    /// saturating product, or none where this has none.
    pub fn times(self, factor: u64) -> TextBound {
        match self {
            TextBound::Bounded(bytes) => TextBound::Bounded(bytes.saturating_mul(factor)),
            unbounded @ TextBound::Unbounded(_) => unbounded,
        }
    }

    /// The bound of a text that is this one or `other`: the larger, or the
    /// first of the two that has none.
    pub fn larger(self, other: TextBound) -> TextBound {
        match (self, other) {
            (TextBound::Bounded(a), TextBound::Bounded(b)) => TextBound::Bounded(a.max(b)),
            (TextBound::Unbounded(why), _) | (_, TextBound::Unbounded(why)) => {
                TextBound::Unbounded(why)
            }
        }
    }
}

/// The most bytes of the decimal text of an integer of type `ty`: the digits
/// of its largest magnitude and a minus sign for a signed one. A literal no
/// context typed takes the width of an `int64`, the widest it can be written
/// as.
pub fn integer_text_bound(ty: InferredType) -> u64 {
    // `bits * log10(2)` rounded up, in integers: 8 -> 3, 16 -> 5, 32 -> 10, 64 -> 20.
    let digits = |bits: u64| bits * 30103 / 100_000 + 1;
    match ty {
        InferredType::Int {
            signed: false,
            bits,
        } => digits(u64::from(bits)),
        InferredType::Int { signed: true, bits } => digits(u64::from(bits).saturating_sub(1)) + 1,
        _ => 20,
    }
}

/// The longest text a real is written as: ECMAScript's `Number::toString`,
/// which every engine spells a real by (ARCHITECTURE.md, "JSON Number Text"),
/// at most seventeen digits after `-0.00000`. The same number `J` of a real is
/// (docs/adr/0086, section 2.1), since the JSON of a real is that text.
const REAL_TEXT_MAX: u64 = 25;

/// The longest text of a boolean, `false`.
const BOOL_TEXT_MAX: u64 = 5;

/// The one table of the longest text a number or a boolean of type `ty` is
/// read as; `None` for a type that is neither.
pub fn longest_text(ty: InferredType) -> Option<u64> {
    match ty {
        InferredType::UntypedInt | InferredType::Int { .. } => Some(integer_text_bound(ty)),
        InferredType::UntypedFloat | InferredType::Float { .. } => Some(REAL_TEXT_MAX),
        InferredType::Bool => Some(BOOL_TEXT_MAX),
        // Its canonical text (docs/adr/0162, D9): the JSON string without its
        // quotes.
        InferredType::Decimal(decimal) => Some(decimal.json_max_len() - 2),
        _ => None,
    }
}

/// The bound of the text `node` denotes, its every node typed by
/// [`crate::forge::expr`]'s inference against `ctx`, which `ctx` the bounds
/// of its places are read from too.
pub(crate) fn text_bound(node: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    // A conditional is a choice of one of its branches, each judged by its own
    // type: its bound is the larger of theirs, whatever the inference makes of
    // the whole (two branches of different types meet at no one type).
    // Each is bounded where the condition is true and false, which may prove the
    // case of a union it is read from.
    if let ExprKind::Conditional {
        condition,
        consequent,
        alternate,
    } = &node.kind
    {
        return text_bound(consequent, &where_proven(condition, true, ctx))
            .larger(text_bound(alternate, &where_proven(condition, false, ctx)));
    }
    // A number or a boolean is read as the text of its value, which is never
    // longer than the longest text of its type, whatever computes it.
    if let Some(longest) = longest_text(node.ty) {
        return TextBound::Bounded(longest);
    }
    let why = match node.ty {
        InferredType::Str => return text_of_a_string(node, ctx),
        InferredType::Unknown => {
            "is a value whose type is not known here, so it has no text bound".to_string()
        }
        other => format!("is {}, which is not read as a text", other.describe()),
    };
    TextBound::Unbounded(Unbounded::at(node, why))
}

/// [`text_bound`] of a node typed as a string.
fn text_of_a_string(node: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    match &node.kind {
        // The UTF-8 bytes of the text the literal denotes, its escapes read.
        ExprKind::StringLit { value } => TextBound::Bounded(value.len() as u64),
        ExprKind::Ident(_) | ExprKind::Member { .. } | ExprKind::Index { .. } => {
            place_bound(node, ctx)
        }
        ExprKind::Binary { op, left, right }
            if expr::is_string_concatenation(*op, left.ty, right.ty) =>
        {
            text_bound(left, ctx).plus(text_bound(right, ctx))
        }
        // `x ?? d` is a choice: the present value of `x`, or `d`.
        ExprKind::Binary {
            op: BinOp::Coalesce,
            left,
            right,
        } => present_bound(left, ctx).larger(text_bound(right, ctx)),
        // A normal form grows its operand's text by its factor at most
        // (docs/adr/0188, D6).
        ExprKind::Call { callee, args, .. } => match (normal_form_growth(callee), args.first()) {
            (Some(growth), Some(text)) => text_bound(text, ctx).times(growth),
            // A regular expression made of a text is that text (docs/adr/0149, D3).
            (None, Some(text)) if expr::is_regexp_made(callee) => text_bound(text, ctx),
            _ => call_bound(node, callee, ctx),
        },
        _ => TextBound::Unbounded(Unbounded::at(
            node,
            "is a text computed by an operation the bound of whose text is not known",
        )),
    }
}

/// The bound of the text or byte string the present value of `node` is: the `B`
/// of the `optional<string[B]>` or `optional<bytes[B]>` a place declares, or the
/// bound a call's callee declares on what it returns. An absent value carries no
/// bytes, so an optional value is bounded by its element (docs/adr/0055, section
/// 1). A value that is no optional one is its own present value: a byte string is
/// bounded as [`byte_string_bound`] bounds it, and anything else as
/// [`text_bound`] does.
pub(crate) fn present_bound(node: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    match node.ty {
        InferredType::Optional(_) => {}
        InferredType::Bytes => return byte_string_bound(node, ctx),
        _ => return text_bound(node, ctx),
    }
    // A call's present value is bounded by what its callee returns, and the text
    // of a member by the object it is read of (docs/adr/0163, "Amendment
    // (2026-12-25)", A3).
    if let ExprKind::Call { callee, args, .. } = &node.kind {
        if let Some(bytes) = expr::json_object::member_bound(callee, args, ctx) {
            return TextBound::Bounded(bytes);
        }
        return call_bound(node, callee, ctx);
    }
    let path = expr::place_path(node);
    // An optional regular expression an algorithm's name holds is bounded by the
    // bound the name states (docs/adr/0149, D3).
    if let Some(bound) = path
        .as_deref()
        .and_then(|path| ctx.regexp_name(path))
        .and_then(|name| name.max)
    {
        return TextBound::Bounded(u64::from(bound.max));
    }
    // A parameter or a local of an optional text or byte string holds at most
    // the bound its type states, as one of a text does.
    if let Some(bound) = path.as_deref().and_then(|path| stated_bound(path, ctx)) {
        return TextBound::Bounded(u64::from(bound.max));
    }
    let held = path.and_then(|path| ctx.declared_place(&path));
    if let Some(place) = held {
        if let ValueType::Optional { elem } = &place.ty {
            if let ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } =
                elem.as_ref()
            {
                return TextBound::Bounded(u64::from(max.max));
            }
        }
    }
    TextBound::Unbounded(Unbounded::at(
        node,
        "is an optional value whose present text no place's type bounds",
    ))
}

/// The bound the body whose scope is `ctx` states of what is held at `path`
/// ([`TypeCtx::stated_lengths`]): of a parameter, a local or a walk's item by
/// its name, and of the present value of an optional one, read at
/// `label.value`, by the name of the optional value.
fn stated_bound<'c>(
    path: &str,
    ctx: &'c TypeCtx<'_>,
) -> Option<&'c crate::forge::value_type::Bound> {
    if let Some(bound) = ctx.stated_lengths.get(path) {
        return Some(bound);
    }
    let holder = crate::forge::static_enum::present_value_of(path)?;
    match ctx.lookup_var(holder) {
        InferredType::Optional(_) => ctx.stated_lengths.get(holder),
        _ => None,
    }
}

/// The bound of the text a place holds: the `B` of the `string[B]` its type
/// declares, or the bound the data model declares for its name.
fn place_bound(node: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    let Some(path) = expr::place_path(node) else {
        return TextBound::Unbounded(Unbounded::at(node, "reads no place a type bounds"));
    };
    if let Some(place) = ctx.declared_place(&path) {
        if let ValueType::Text { max } | ValueType::Regexp { max } = &place.ty {
            return TextBound::Bounded(u64::from(max.max));
        }
    }
    // A parameter that states the bound of what it takes, and a local, holds
    // at most it (docs/adr/0192, D3).
    if let Some(bound) = stated_bound(&path, ctx) {
        return TextBound::Bounded(u64::from(bound.max));
    }
    // ... and a local that holds a regular expression the bound of its type
    // (docs/adr/0149, D3).
    if let Some(bound) = ctx.regexp_name(&path).and_then(|name| name.max) {
        return TextBound::Bounded(u64::from(bound.max));
    }
    match ctx.string_capacities.get(path.as_str()) {
        Some(bytes) => TextBound::Bounded(*bytes as u64),
        None => TextBound::Unbounded(Unbounded::at(
            node,
            "is a text whose place declares no bound (`sce:capacity`, `sce:max-size` or \
             `string[B]`)",
        )),
    }
}

/// The name a build moves the bound of the text or the byte string the place
/// `node` reads by (`string[name=B]`, `bytes[name=B]`, docs/adr/0050), where
/// its declared type states one ([`TypeCtx::declared_place`]), or the
/// parameter it reads states one. A refusal of the value for its length names
/// it ([`crate::forge::expr`]'s judge of a bounded argument): the number such
/// a bound has is the build's, so one build takes what another refuses, and
/// the name says which number moved.
pub(crate) fn place_limit(node: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<String> {
    // A text read as its bytes is bounded by the text's place.
    if let ExprKind::BytesView { source, .. } = &node.kind {
        return place_limit(source, ctx);
    }
    let path = expr::place_path(node)?;
    if let Some(place) = ctx.declared_place(&path) {
        if let ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } =
            place.ty
        {
            return max.limit;
        }
    }
    stated_bound(&path, ctx).and_then(|bound| bound.limit.clone())
}

/// The growth of the normal form `callee` names, for a call of `nfc` or `nfkc`
/// ([`crate::forge::normal_form::NormalForm::growth`]).
fn normal_form_growth(callee: &TypedExpr) -> Option<u64> {
    match &callee.kind {
        ExprKind::Ident(name) => crate::forge::normal_form::NormalForm::named(name)
            .and_then(crate::forge::normal_form::NormalForm::growth),
        _ => None,
    }
}

/// The bound of the text or byte string the call `node` answers, `callee` its
/// callee: the bound its signature states on what it returns
/// ([`crate::forge::types::FuncSig::ret_bound`]), read by the two spellings a
/// signature is resolved by, a bare name and `object.method`. A call whose
/// callee declares no such bound, or that this context does not register, has
/// none.
fn call_bound(node: &TypedExpr, callee: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    match declared_return_bound(callee, ctx) {
        Some(bytes) => TextBound::Bounded(bytes),
        None => TextBound::Unbounded(Unbounded::at(
            node,
            "is a call whose callee declares no bound on what it returns",
        )),
    }
}

/// The bound the signature of `callee` states on the text or byte string it
/// returns, read by the two spellings a signature is resolved by.
fn declared_return_bound(callee: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<u64> {
    match &callee.kind {
        ExprKind::Ident(name) => ctx.lookup_func(name).and_then(|sig| sig.ret_bound),
        ExprKind::Member { object, property } => match &object.kind {
            ExprKind::Ident(object) => ctx
                .lookup_member_func(object, property)
                .and_then(|sig| sig.ret_bound),
            _ => None,
        },
        _ => None,
    }
}

/// The most bytes of the text or byte string `node` answers where it is,
/// whole, a call whose callee's signature states the bound of what it returns
/// ([`crate::forge::types::FuncSig::ret_bound`]): an imported algorithm that
/// returns `string[M]` or `bytes[M]` (docs/adr/0210, D4), the encode of an
/// imported codec (docs/adr/0205). `None` for every other expression and for
/// a call whose callee states none. What an append of the call adds to a
/// buffer at most ([`crate::forge::int_ranges`]).
pub(crate) fn called_bound(node: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<u64> {
    match &node.kind {
        ExprKind::Call { callee, .. } => declared_return_bound(callee, ctx),
        _ => None,
    }
}

/// The most bytes of the byte string `node` denotes, its every node typed by
/// [`crate::forge::expr`]'s inference against `ctx`: a place's `B` of its
/// `bytes[B]`, a call's bound its callee declares on what it returns, and the
/// larger of a conditional's branches. Anything else has no bound, and says
/// why (docs/adr/0086, section 8.6 (c)).
pub(crate) fn byte_string_bound(node: &TypedExpr, ctx: &TypeCtx<'_>) -> TextBound {
    // A conditional is a byte string when both its branches are, each judged
    // by its own type, whatever the inference makes of the whole.
    if let ExprKind::Conditional {
        condition,
        consequent,
        alternate,
    } = &node.kind
    {
        return byte_string_bound(consequent, &where_proven(condition, true, ctx)).larger(
            byte_string_bound(alternate, &where_proven(condition, false, ctx)),
        );
    }
    if node.ty != InferredType::Bytes {
        return TextBound::Unbounded(Unbounded::at(
            node,
            format!("is {}, which is not a byte string", node.ty.describe()),
        ));
    }
    match &node.kind {
        ExprKind::Ident(_) | ExprKind::Member { .. } | ExprKind::Index { .. } => {
            let path = expr::place_path(node);
            let held = path.as_deref().and_then(|path| ctx.declared_place(path));
            // A parameter that states the bound of what it takes, and a local,
            // holds at most it (docs/adr/0192, D3).
            let stated = path
                .as_deref()
                .and_then(|path| stated_bound(path, ctx))
                .map(|bound| u64::from(bound.max));
            match (held.map(|place| place.ty), stated) {
                (Some(ValueType::Bytes { max }), _) => TextBound::Bounded(u64::from(max.max)),
                (_, Some(bytes)) => TextBound::Bounded(bytes),
                _ => TextBound::Unbounded(Unbounded::at(
                    node,
                    "is a byte string whose place declares no bound (`bytes[B]`)",
                )),
            }
        }
        ExprKind::Call { callee, .. } => call_bound(node, callee, ctx),
        // A text read as its bytes, a text handed to a `bytes` parameter
        // (`project_str_as_bytes_view`), is as many bytes as its UTF-8 is: the
        // text's bound.
        ExprKind::BytesView { source, .. } if source.ty == InferredType::Str => {
            text_bound(source, ctx)
        }
        _ => TextBound::Unbounded(Unbounded::at(
            node,
            "is a byte string computed by an operation the bound of whose length is not known",
        )),
    }
}

/// [`byte_string_bound`] of the expression `written`, read against `ctx` as
/// [`text_bound_of`] reads it.
pub fn byte_string_bound_of(written: &str, ctx: &TypeCtx<'_>) -> Result<TextBound, Refusal> {
    let tree = expr::resolve(written, ctx)?;
    Ok(byte_string_bound(&tree, ctx))
}

/// The bound of the text the expression `written` denotes, read against
/// `ctx`: the expression parsed, its names resolved and its nodes typed as
/// every lowering reads them (`crate::forge::expr::resolve`). A refusal is
/// the expression's own, which the lowering that reads it raises too. The
/// range of an [`Unbounded`] is a range of `written.trim()`.
pub fn text_bound_of(written: &str, ctx: &TypeCtx<'_>) -> Result<TextBound, Refusal> {
    let tree = expr::resolve(written, ctx)?;
    Ok(text_bound(&tree, ctx))
}

/// The most bytes the value of the expression `written` holds where it is
/// present, read against `ctx` as [`text_bound_of`] reads it: a text's bound, a
/// byte string's, or the bound of the element of an optional value of either, an
/// absent value carrying no bytes. What a field that reads a sent value, a hole of
/// a render and a lift hold a value to.
pub fn present_bound_of(written: &str, ctx: &TypeCtx<'_>) -> Result<TextBound, Refusal> {
    let tree = expr::resolve(written, ctx)?;
    Ok(present_bound(&tree, ctx))
}

/// The most bytes a literal text takes as a JSON string, its quotes included,
/// as either writer of a C11 machine spells it: the build's
/// ([`crate::literal_escape::escape_json_string`]) and the runtime's
/// (`sce_forge_wire_put_text`), which writes a backspace and a form feed as
/// `\u00XX` where the build writes `\b` and `\f`. Each control is counted at
/// the longer of the two.
pub fn json_literal_len(text: &str) -> u64 {
    let body: u64 = text
        .chars()
        .map(|c| match c {
            '"' | '\\' | '\n' | '\r' | '\t' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8() as u64,
        })
        .sum();
    body.saturating_add(2)
}

/// The most bytes of the JSON object a list of `<param>`s is written as, each
/// pair its name and the bound of the JSON of its value: the braces, each
/// name as a quoted key with its colon, and a comma between each two
/// members. Pairs are taken by name, as the writers take them (ascending by
/// name, ARCHITECTURE.md "JSON Object Key Order"): one value is the member's
/// value, and more than one under one name an array of them, with its
/// brackets and its commas, since every value of a repeated name is
/// delivered.
pub fn params_json_bound<'p>(pairs: impl IntoIterator<Item = (&'p str, TextBound)>) -> TextBound {
    let mut by_name: std::collections::BTreeMap<&str, Vec<TextBound>> =
        std::collections::BTreeMap::new();
    for (name, value) in pairs {
        by_name.entry(name).or_default().push(value);
    }
    let commas = (by_name.len() as u64).saturating_sub(1);
    let mut total = TextBound::Bounded(2u64.saturating_add(commas));
    for (name, values) in by_name {
        let key = json_literal_len(name).saturating_add(1);
        let count = values.len() as u64;
        let value = if count == 1 {
            values
                .into_iter()
                .fold(TextBound::Bounded(0), TextBound::plus)
        } else {
            values
                .into_iter()
                .fold(TextBound::Bounded(2 + (count - 1)), TextBound::plus)
        };
        total = total.plus(TextBound::Bounded(key)).plus(value);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_path::Place;
    use crate::forge::value_type::Bound;

    /// A context that declares `wait` a `uint32`, `level` an `int8`, `on` a
    /// boolean, `ratio` a `float32`, `name` a text of eight bytes by its
    /// capacity, `note` a text of twelve by its type, the payload's `label` a
    /// text of six by its schema, and `loose` a text nothing bounds.
    fn ctx() -> TypeCtx<'static> {
        let mut ctx = TypeCtx::new();
        ctx.insert_var(
            "wait",
            InferredType::Int {
                signed: false,
                bits: 32,
            },
        );
        ctx.insert_var(
            "level",
            InferredType::Int {
                signed: true,
                bits: 8,
            },
        );
        ctx.insert_var("on", InferredType::Bool);
        ctx.insert_var("ratio", InferredType::Float { bits: 32 });
        ctx.insert_var("name", InferredType::Str);
        ctx.insert_string_capacity("name", 8);
        ctx.insert_value("note", Place::of(ValueType::Text { max: Bound::of(12) }));
        ctx.insert_value(
            "_event.data.label",
            Place::of(ValueType::Text { max: Bound::of(6) }),
        );
        ctx.insert_var("loose", InferredType::Str);
        ctx
    }

    fn bound(written: &str) -> TextBound {
        text_bound_of(written, &ctx()).expect("the expression resolves")
    }

    #[test]
    fn a_literal_takes_the_bytes_of_the_text_it_denotes() {
        assert_eq!(bound("'abc'"), TextBound::Bounded(3));
        // An escape is read: `\n` is one byte of the text.
        assert_eq!(bound(r"'a\nb'"), TextBound::Bounded(3));
        // A character past ASCII is its UTF-8 bytes.
        assert_eq!(bound("'\u{e9}'"), TextBound::Bounded(2));
    }

    /// A place whose bound a name carries answers the name, a member of the
    /// payload as a variable does; a place of a bound no name carries, a
    /// place of another type and what is no place answer none.
    #[test]
    fn a_place_names_the_limit_that_moves_its_bound() {
        let mut ctx = ctx();
        ctx.insert_var("drawn", InferredType::Bytes);
        ctx.insert_value(
            "drawn",
            Place::of(ValueType::Bytes {
                max: Bound::named("random_bytes", 256),
            }),
        );
        ctx.insert_value(
            "_event.data.title",
            Place::of(ValueType::Text {
                max: Bound::named("title", 64),
            }),
        );
        let limit = |written: &str| {
            let tree = expr::resolve(written, &ctx).expect("the expression resolves");
            place_limit(&tree, &ctx)
        };
        assert_eq!(limit("drawn").as_deref(), Some("random_bytes"));
        assert_eq!(limit("_event.data.title").as_deref(), Some("title"));
        assert_eq!(limit("note"), None);
        assert_eq!(limit("wait"), None);
        assert_eq!(limit("note + 'x'"), None);
    }

    /// [`ctx`] holding `order`, a record of `Order`, `part`, a loop's item
    /// that is one, and `maybe`, an optional one, as an algorithm's body holds
    /// them: `Order`'s `label` is a text of 16 bytes the name `label_max`
    /// moves, its `note` an optional text of 8, and its `inner` a record of
    /// `Inner`, whose `code` is a byte string of 4. Each field read is typed
    /// as the body types it, by its path.
    fn holding_ctx() -> TypeCtx<'static> {
        use crate::forge::model::SceType;
        use crate::forge::types::OptionalElem;
        use crate::forge::value_type::{ScopedRecord, TypeScope};
        let inner = ScopedRecord {
            fields: vec![("code".to_string(), ValueType::Bytes { max: Bound::of(4) })],
            ..ScopedRecord::default()
        };
        let mut nested = TypeScope::default();
        nested.records.insert("Inner".to_string(), inner);
        let order = ScopedRecord {
            fields: vec![
                (
                    "label".to_string(),
                    ValueType::Text {
                        max: Bound::named("label_max", 16),
                    },
                ),
                (
                    "note".to_string(),
                    ValueType::Optional {
                        elem: Box::new(ValueType::Text { max: Bound::of(8) }),
                    },
                ),
                (
                    "inner".to_string(),
                    ValueType::Record {
                        alias: "Inner".to_string(),
                    },
                ),
            ],
            scope: nested,
            ..ScopedRecord::default()
        };
        let mut scope = TypeScope::default();
        scope.records.insert("Order".to_string(), order);
        let scope: &'static TypeScope = Box::leak(Box::new(scope));
        let record = || ValueType::Record {
            alias: "Order".to_string(),
        };
        let mut ctx = ctx();
        ctx.held_records.insert("order", Place::of(record()));
        ctx.held_records.insert("part", Place::of(record()));
        ctx.held_records.insert(
            "maybe",
            Place::of(ValueType::Optional {
                elem: Box::new(record()),
            }),
        );
        ctx.record_scope = Some(scope);
        for path in ["order.label", "part.label", "maybe.value.label"] {
            ctx.insert_var(path, InferredType::Str);
        }
        ctx.insert_var(
            "order.note",
            InferredType::Optional(OptionalElem::of(&SceType::String)),
        );
        ctx.insert_var("order.inner.code", InferredType::Bytes);
        ctx
    }

    /// A field read from a record an algorithm's body holds takes the bound
    /// its schema declares of it, through a loop's item, an optional record's
    /// present value and a nested record alike, and names the limit that
    /// moves it; the same read where the body holds no such record has no
    /// bound. Red where `TypeCtx::declared_place` reads `values` alone, or
    /// where `place_bound`, `present_bound`, `byte_string_bound` or
    /// `place_limit` read a place by `TypeCtx::value_of`.
    #[test]
    fn a_field_of_a_held_record_takes_the_bound_its_schema_declares() {
        let ctx = holding_ctx();
        let text = |written: &str| text_bound_of(written, &ctx).expect("the expression resolves");
        assert_eq!(text("order.label"), TextBound::Bounded(16));
        assert_eq!(text("part.label"), TextBound::Bounded(16));
        assert_eq!(text("maybe.value.label"), TextBound::Bounded(16));
        // 16 + 1: a field is an operand as any bounded text is.
        assert_eq!(text("order.label + 'x'"), TextBound::Bounded(17));
        assert_eq!(
            present_bound_of("order.note", &ctx).expect("the expression resolves"),
            TextBound::Bounded(8)
        );
        assert_eq!(
            byte_string_bound_of("order.inner.code", &ctx).expect("the expression resolves"),
            TextBound::Bounded(4)
        );
        let tree = expr::resolve("order.label", &ctx).expect("the expression resolves");
        assert_eq!(place_limit(&tree, &ctx).as_deref(), Some("label_max"));
        let mut unheld = ctx.clone();
        unheld.held_records.clear();
        assert!(text_bound_of("order.label", &unheld)
            .expect("the expression resolves")
            .bounded()
            .is_none());
    }

    #[test]
    fn a_typed_place_takes_the_bound_of_its_type() {
        // By the type the place holds.
        assert_eq!(bound("note"), TextBound::Bounded(12));
        // By the capacity the data model declares for the name.
        assert_eq!(bound("name"), TextBound::Bounded(8));
    }

    #[test]
    fn a_payload_field_takes_its_schema_bound() {
        assert_eq!(bound("_event.data.label"), TextBound::Bounded(6));
    }

    #[test]
    fn a_concatenation_takes_the_sum_of_its_operands() {
        // 8 + 2.
        assert_eq!(bound("name + 'ms'"), TextBound::Bounded(10));
        // 1 + 10 + 1: a number is its longest text.
        assert_eq!(bound("'a' + wait + 'b'"), TextBound::Bounded(12));
        // 12 + 6 + 8.
        assert_eq!(
            bound("note + _event.data.label + name"),
            TextBound::Bounded(26)
        );
    }

    // docs/adr/0188, D6: a normal form takes its operand's bound times its
    // growth, and an operand nothing bounds leaves it none.
    #[test]
    fn a_normal_form_takes_its_operands_bound_times_its_growth() {
        assert_eq!(bound("nfc(note)"), TextBound::Bounded(36));
        assert_eq!(bound("nfkc(note)"), TextBound::Bounded(132));
        // (8 + 2) * 11.
        assert_eq!(bound("nfkc(name + 'ms')"), TextBound::Bounded(110));
        // 1 + 6 * 11.
        assert_eq!(
            bound("'a' + nfkc(_event.data.label)"),
            TextBound::Bounded(67)
        );
        let written = "nfkc(loose)";
        let TextBound::Unbounded(why) = bound(written) else {
            panic!("the normal form of a text nothing bounds has no bound");
        };
        assert_eq!(why.subexpression(written), "loose");
    }

    #[test]
    fn a_conditional_takes_the_larger_of_its_branches() {
        assert_eq!(bound("on ? name : 'x'"), TextBound::Bounded(8));
        assert_eq!(bound("on ? 'x' : note"), TextBound::Bounded(12));
    }

    #[test]
    fn a_coalescing_choice_takes_the_larger_of_the_present_text_and_the_default() {
        let mut ctx = ctx();
        ctx.insert_value(
            "maybe",
            Place::of(ValueType::Optional {
                elem: Box::new(ValueType::Text { max: Bound::of(9) }),
            }),
        );
        let at = |written: &str| text_bound_of(written, &ctx).expect("the expression resolves");
        assert_eq!(at("maybe ?? 'x'"), TextBound::Bounded(9));
        assert_eq!(at("maybe ?? note"), TextBound::Bounded(12));
    }

    #[test]
    fn a_number_or_a_boolean_takes_the_longest_text_of_its_type() {
        assert_eq!(bound("wait"), TextBound::Bounded(10));
        assert_eq!(bound("level"), TextBound::Bounded(4));
        assert_eq!(bound("on"), TextBound::Bounded(5));
        assert_eq!(bound("ratio"), TextBound::Bounded(25));
        // A literal no context typed is as wide as an `int64`.
        assert_eq!(bound("1000"), TextBound::Bounded(20));
        assert_eq!(
            longest_text(InferredType::Int {
                signed: true,
                bits: 64
            }),
            Some(20)
        );
        assert_eq!(
            longest_text(InferredType::Int {
                signed: false,
                bits: 8
            }),
            Some(3)
        );
        assert_eq!(longest_text(InferredType::Str), None);
    }

    #[test]
    fn anything_else_has_no_bound_and_names_the_subexpression_that_has_none() {
        let written = "name + loose";
        let TextBound::Unbounded(why) = bound(written) else {
            panic!("a text nothing bounds has no bound");
        };
        assert_eq!(why.subexpression(written), "loose");
        assert!(why
            .describe(written)
            .starts_with("`loose` is a text whose place"));
        // An unbounded operand leaves the whole without a bound, whichever
        // side it stands on.
        assert!(bound("loose + 'x'").bounded().is_none());
        assert!(bound("on ? 'x' : loose").bounded().is_none());
    }

    /// [`ctx`] with `Label(n)`, which returns a text of 40 bytes by its
    /// signature, `Free(n)`, a text whose bound its signature states nowhere,
    /// `Maybe()`, an optional text of 9 bytes, `Frame()`, a byte string of 16
    /// bytes, `Raw()`, a byte string no signature bounds, and `blob`, a byte
    /// string of 24 bytes by its type.
    fn calling_ctx() -> TypeCtx<'static> {
        use crate::forge::model::SceType;
        use crate::forge::types::{FuncSig, OptionalElem};
        let int32 = InferredType::Int {
            signed: true,
            bits: 32,
        };
        let mut ctx = ctx();
        ctx.insert_func(
            "Label",
            FuncSig {
                ret_bound: Some(40),
                ..FuncSig::new(vec![int32], InferredType::Str)
            },
        );
        ctx.insert_func("Free", FuncSig::new(vec![int32], InferredType::Str));
        ctx.insert_func(
            "Maybe",
            FuncSig {
                ret_bound: Some(9),
                ..FuncSig::new(
                    Vec::new(),
                    InferredType::Optional(OptionalElem::of(&SceType::String)),
                )
            },
        );
        ctx.insert_func(
            "Frame",
            FuncSig {
                ret_bound: Some(16),
                ..FuncSig::new(Vec::new(), InferredType::Bytes)
            },
        );
        ctx.insert_func("Raw", FuncSig::new(Vec::new(), InferredType::Bytes));
        ctx.insert_var("blob", InferredType::Bytes);
        ctx.insert_value("blob", Place::of(ValueType::Bytes { max: Bound::of(24) }));
        ctx
    }

    #[test]
    fn a_call_takes_the_bound_its_callee_declares_on_what_it_returns() {
        let ctx = calling_ctx();
        let at = |written: &str| text_bound_of(written, &ctx).expect("the expression resolves");
        assert_eq!(at("Label(1)"), TextBound::Bounded(40));
        // 40 + 2: a call is an operand as any bounded text is.
        assert_eq!(at("Label(1) + 'ms'"), TextBound::Bounded(42));
        // The present text of an optional one, beside its default.
        assert_eq!(at("Maybe() ?? 'x'"), TextBound::Bounded(9));
        assert_eq!(at("Maybe() ?? note"), TextBound::Bounded(12));
        // A conditional is the larger of its branches, each judged by its own
        // type, whatever the inference makes of the whole.
        assert_eq!(at("on ? Label(1) : note"), TextBound::Bounded(40));
        assert_eq!(at("on ? (Maybe() ?? 'x') : note"), TextBound::Bounded(12));
        assert!(at("on ? Label(1) : Free(1)").bounded().is_none());
    }

    #[test]
    fn a_call_whose_callee_declares_no_bound_has_none() {
        let ctx = calling_ctx();
        let written = "name + Free(1)";
        let TextBound::Unbounded(why) = text_bound_of(written, &ctx).expect("resolves") else {
            panic!("a call with no declared result has no bound");
        };
        assert_eq!(why.subexpression(written), "Free(1)");
        assert!(
            why.describe(written).contains("declares no bound"),
            "{}",
            why.describe(written)
        );
    }

    #[test]
    fn a_computed_byte_string_takes_its_declared_capacity() {
        let ctx = calling_ctx();
        let at =
            |written: &str| byte_string_bound_of(written, &ctx).expect("the expression resolves");
        assert_eq!(at("Frame()"), TextBound::Bounded(16));
        assert_eq!(at("blob"), TextBound::Bounded(24));
        assert_eq!(at("on ? Frame() : blob"), TextBound::Bounded(24));
        assert!(at("Raw()").bounded().is_none());
        assert!(at("on ? Raw() : blob").bounded().is_none());
        // A text is no byte string, whatever bounds it.
        assert!(at("name").bounded().is_none());
    }

    #[test]
    fn a_present_value_takes_the_bound_of_its_element_and_a_value_its_own() {
        use crate::forge::types::OptionalElem;
        let mut ctx = calling_ctx();
        ctx.insert_value(
            "maybe",
            Place::of(ValueType::Optional {
                elem: Box::new(ValueType::Text { max: Bound::of(9) }),
            }),
        );
        ctx.insert_var("framed", InferredType::Optional(OptionalElem::Bytes));
        ctx.insert_value(
            "framed",
            Place::of(ValueType::Optional {
                elem: Box::new(ValueType::Bytes { max: Bound::of(20) }),
            }),
        );
        let at = |written: &str| present_bound_of(written, &ctx).expect("the expression resolves");
        // An optional value is bounded by its element: absent, it carries no bytes.
        assert_eq!(at("maybe"), TextBound::Bounded(9));
        assert_eq!(at("framed"), TextBound::Bounded(20));
        assert_eq!(at("Maybe()"), TextBound::Bounded(9));
        // A text and a byte string are bounded as each is.
        assert_eq!(at("note + 'x'"), TextBound::Bounded(13));
        assert_eq!(at("on ? name : 'x'"), TextBound::Bounded(8));
        assert_eq!(at("blob"), TextBound::Bounded(24));
        assert_eq!(at("Frame()"), TextBound::Bounded(16));
        assert!(at("loose").bounded().is_none());
        assert!(at("Raw()").bounded().is_none());
    }

    #[test]
    fn json_of_params_takes_each_name_and_groups_a_repeated_one() {
        // `{"a":<3>}`: braces 2, key `"a":` 4, value 3.
        assert_eq!(
            params_json_bound([("a", TextBound::Bounded(3))]),
            TextBound::Bounded(9)
        );
        // `{"a":[<3>,<4>],"b":<1>}`: 2 + 1 comma, `"a":` 4 + `[` `]` 2 + 3 + 1
        // comma + 4, `"b":` 4 + 1.
        assert_eq!(
            params_json_bound([
                ("b", TextBound::Bounded(1)),
                ("a", TextBound::Bounded(3)),
                ("a", TextBound::Bounded(4)),
            ]),
            TextBound::Bounded(3 + 4 + 2 + 3 + 1 + 4 + 4 + 1)
        );
        assert!(params_json_bound([(
            "a",
            TextBound::Unbounded(Unbounded {
                span: None,
                why: String::new()
            })
        )])
        .bounded()
        .is_none());
        // A quote and a control each at their longest escape.
        assert_eq!(json_literal_len("a\"\u{8}"), 2 + 1 + 2 + 6);
    }
}
