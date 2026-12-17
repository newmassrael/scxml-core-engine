// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A seam's contracts translated into Rust (docs/adr/0170), for every place
//! that checks one: the Kani harness of a body (`seam_harness`), and the
//! caller a statechart calls a seam through, which checks the clauses that
//! read only the operation's parameters, `result` and the seam's
//! enumerations (the amendment of order step 6, item 5). That caller is
//! generated on every target, so this translation is compiled on every
//! target; the harness, which only the native judge renders, is not.
//!
//! A contract is translated into Rust here, each name read where its place
//! puts it: an integer as `i128`, wide enough for every bounded integer and so
//! free of the overflow of its own type, a byte string and a text as their
//! bytes, `old(e)` as the snapshot taken before the call. The same walk writes
//! the specification Verus verifies a pure seam's body against (`seam_verus`;
//! docs/adr/0170, the amendment in order step 7), in Verus's dialect of
//! specifications ([`Dialect::Verus`]). A form the translation does not know
//! is refused by name (`generate/unsupported-feature`).
//!
//! The CBMC harness of a C11 body (`seam_harness_c11`, docs/adr/0170, the
//! amendment of order step 4) reads the same contracts in C11 as CBMC reads it:
//! an integer as `__int128`, a byte string as a view of its bytes and its
//! length, a text as a view of the bytes before its terminator, and two byte
//! strings, two texts or two fixed arrays compared element by element, since C
//! compares none of them by `==`.
//!
//! The checked caller of a seam's C11 header (`seam_interface`, docs/adr/0170,
//! the amendment for a C11 machine that calls a seam) reads the clauses a call
//! checks in C11 as it runs ([`Dialect::C11Call`]): the same walk, with every
//! operation C leaves undefined (an overflow, a division by zero, a reading
//! outside an array or a byte string) written through a function of
//! `sce/seam_call.h` that clears a flag instead, so a clause holds where its
//! condition is true and every operation it evaluated had a value.
//!
//! A value that may be absent and a list of a count (the amendment for a value
//! that may be absent) are read by the words a statechart reads them by:
//! `null` beside `===` and `!==`, `??`, `.value`, `len(xs)` and `xs[i]`. In
//! Rust the first is an `Option` and the second the slice of the values it
//! holds; in C11 the first is the struct of its presence and its value and the
//! second the struct of its elements and its count, each compared by what it
//! holds. A byte string or a text that may be absent is read where it stands,
//! borrowed, since no read of a contract moves a buffer out of its place.

use std::collections::{BTreeMap, BTreeSet};

use super::seam_interface::{refused, snake, variant, Scope};
use super::*;
use crate::forge::contract::{fields_in, OLD, RESULT};
use crate::forge::expr::{
    dotted_path, parse_to_ast, BinOp, ExprKind, TypedExpr, UnaryOp, OPTIONAL_VALUE,
};
use crate::forge::seam::{ResultRecord, SLICE, WORLD};
use crate::forge::value_type::{TypeOf, ValueType};

/// The name a contract measures a byte string by, `len(b)`.
const LEN: &str = "len";

/// The method of a generated world that answers the function of the world
/// `name` (docs/adr/0170, the amendment of 2026-12-07), `sce_apply_<name>`,
/// which the world takes beside its calls' names, so a call that spells it is
/// refused by name.
pub(super) fn apply_method(name: &str) -> String {
    format!("sce_apply_{}", snake(name))
}

/// The call of a generated world's memo of the function of the world
/// `function` from the world's own method of it, `self.sce_apply_<name>(..)`:
/// each parameter read as a contract reads its shape in Rust, so a body that
/// calls the function and a contract that applies it ask the one memo with
/// the same arguments (docs/adr/0170, the amendment of 2026-12-07).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn applied_in_world(function: &SeamCall) -> String {
    let args: Vec<String> = function
        .params
        .iter()
        .map(|p| {
            let ident = snake(&p.name);
            // Rust reads every shape a function takes; a record, which it
            // does not read whole, is no parameter of one.
            Shape::of(&p.sce_type)
                .read(ident.clone(), Dialect::Rust)
                .unwrap_or(ident)
        })
        .collect();
    format!("self.{}({})", apply_method(&function.name), args.join(", "))
}

/// Whether `node` applies a function of the world of `m` anywhere in it.
fn applies_a_function(node: &TypedExpr, m: &SeamModel) -> bool {
    if let ExprKind::Call { callee, .. } = &node.kind {
        if matches!(&callee.kind, ExprKind::Ident(function) if m.function(function).is_some()) {
            return true;
        }
    }
    node.children()
        .into_iter()
        .any(|child| applies_a_function(child, m))
}

/// The specification function the Verus dialect writes a quotient by: the
/// expression language's quotient truncates toward zero, as Rust's does, and
/// the division of Verus's integers does not.
pub(super) const VERUS_QUOT: &str = "sce_quot";

/// The specification function the Verus dialect writes a remainder by, the
/// one [`VERUS_QUOT`]'s quotient leaves.
pub(super) const VERUS_REM: &str = "sce_rem";

/// The harness's view of a byte string in C11, its bytes and its length, made
/// by this function of the harness (`forge/c/seam_harness.c.jinja2`).
const C_VIEW: &str = "sce_seam_proof_view";
/// The harness's function in C11 that answers whether two views hold the same
/// bytes.
const C_SAME_BYTES: &str = "sce_seam_proof_same_bytes";
/// The harness's function in C11 that answers the view of a part of a view,
/// asserting that the part lies within it.
const C_SLICE: &str = "sce_seam_proof_slice";
/// The harness's function in C11 that answers the view of a text: the bytes
/// of its buffer before the first NUL, read no further than its bound.
const C_TEXT: &str = "sce_seam_proof_text";
/// The harness's function in C11 that answers whether a buffer holds a text
/// of its bound: a NUL ends it within the buffer.
#[cfg(not(target_arch = "wasm32"))]
const C_TEXT_HOLDS: &str = "sce_seam_proof_text_holds";

/// The flag a clause read at a call clears where an operation it evaluated has
/// no value ([`Dialect::C11Call`]): a local of the checked caller's function,
/// true before each clause is read.
pub(super) const C_CALL_DEFINED: &str = "sce_seam_defined";

/// Which C11 a contract is written in: the two read a byte string, a text and
/// an integer through functions of their own, and are one walk otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum C {
    /// As CBMC reads it, in the harness of a body ([`Dialect::C11`]), through
    /// the functions the harness defines.
    Proof,
    /// As it runs, in the checked caller of the seam's header
    /// ([`Dialect::C11Call`]), through the functions of `sce/seam_call.h`.
    Call,
}

impl C {
    /// The type an integer is read in.
    fn int(self) -> &'static str {
        match self {
            C::Proof => "__int128",
            C::Call => "sce_seam_int_t",
        }
    }

    /// The function that answers the view of a text: the bytes of its buffer
    /// before the first NUL, read no further than its bound.
    fn text(self) -> &'static str {
        match self {
            C::Proof => C_TEXT,
            C::Call => "sce_seam_text",
        }
    }

    /// The function that answers whether two views hold the same bytes.
    fn same_bytes(self) -> &'static str {
        match self {
            C::Proof => C_SAME_BYTES,
            C::Call => "sce_seam_same_bytes",
        }
    }
}

/// The bound of the text a C11 buffer at `place` holds, the bytes of its
/// buffer but the one its terminator takes: the buffer of a `string[N]` is
/// `char data[N + 1]` (`static_lowering::c_string_storage_def`), so the C
/// type gives the bound and no second spelling of it is written.
fn c_text_bound(place: &str) -> String {
    format!("sizeof (({place}).data) - 1u")
}

/// The view of the text a C11 buffer at `place` holds (docs/adr/0170, the
/// amendment for a C11 body that holds a text): its bytes before the first
/// NUL, as a contract reads a text, a byte string of its bytes.
fn c_text_view(place: &str, c: C) -> String {
    format!("{}(({place}).data, {})", c.text(), c_text_bound(place))
}

/// The C11 condition that the buffer at `place` holds a text of its bound:
/// a NUL within it ends the text. A local CBMC is given no value of holds any
/// bytes, so a text assumed so is of any length up to its bound and of any
/// bytes before its terminator, CBMC's model of a bounded string.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn c_text_holds(place: &str) -> String {
    format!("{C_TEXT_HOLDS}(({place}).data, {})", c_text_bound(place))
}

/// The language a contract is translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    /// Rust that runs, in a Kani harness or at a call: an integer read as
    /// `i128`.
    Rust,
    /// Verus's specifications (docs/adr/0170, the amendment in order step 7):
    /// an integer read as `int`, the mathematical integers, so no operation
    /// of a contract overflows; a quotient and a remainder as [`VERUS_QUOT`]
    /// and [`VERUS_REM`]. A byte string and a fixed array have no
    /// translation: a pure seam's specification holds the truth values and
    /// the fixed-width integers.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Verus,
    /// C11 as CBMC reads it, for the harness of a C11 body (docs/adr/0170, the
    /// amendment of order step 4): an integer read as `__int128`, a byte
    /// string and a text as the harness's view of their bytes, and two byte
    /// strings, two texts or two fixed arrays compared element by element,
    /// since C compares none of them by `==`.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    C11,
    /// C11 as it runs, for the checked caller of a seam's header
    /// (docs/adr/0170, the amendment for a C11 machine that calls a seam): an
    /// integer read as `sce_seam_int_t`, the 128-bit integer of
    /// `sce/seam_call.h`, and every operation C leaves undefined written
    /// through a function of that header, which clears [`C_CALL_DEFINED`]
    /// where the operation has no value. A byte string, a text and a fixed
    /// array are compared as [`Dialect::C11`] compares them, by their bytes.
    C11Call,
}

impl Dialect {
    /// Which C11 the dialect writes; `None` for a dialect of Rust.
    fn c(self) -> Option<C> {
        match self {
            Dialect::C11 => Some(C::Proof),
            Dialect::C11Call => Some(C::Call),
            Dialect::Rust | Dialect::Verus => None,
        }
    }
}

/// What a contract's value is in the harness, which decides how a name of it
/// is read and how two of it are compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shape {
    Bool,
    Int,
    Enum,
    Bytes,
    Text,
    /// A fixed array, `list<T>[N..N]`: exactly `N` values.
    List(Box<Shape>),
    /// A list of a count, `list<T>[N]` (docs/adr/0170, the amendment for a
    /// value that may be absent): at most `N` values, read as the values it
    /// holds.
    Sequence(Box<Shape>),
    /// A value that may be absent, `optional<T>` (the same amendment).
    Optional(Box<Shape>),
    Handle,
    /// A record an operation answers (docs/adr/0170, the amendment in order
    /// step 5), which a contract reads field by field and never whole.
    Record(Vec<RecordField>),
}

/// A field of a record an operation answers, as a contract reads it: its id,
/// the identifier the language's record names it by, and its shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RecordField {
    name: String,
    ident: String,
    shape: Shape,
}

impl Shape {
    pub(super) fn of_value(ty: &ValueType) -> Self {
        match ty {
            TypeOf::Scalar(SceType::Bool) => Shape::Bool,
            TypeOf::Scalar(SceType::Enum(_)) => Shape::Enum,
            TypeOf::Scalar(_) => Shape::Int,
            TypeOf::Bytes { .. } => Shape::Bytes,
            TypeOf::Text { .. } | TypeOf::Regexp { .. } => Shape::Text,
            TypeOf::List { elem, max } if crate::forge::seam::fixed(max) => {
                Shape::List(Box::new(Shape::of_value(elem)))
            }
            TypeOf::List { elem, .. } => Shape::Sequence(Box::new(Shape::of_value(elem))),
            TypeOf::Optional { elem } => Shape::Optional(Box::new(Shape::of_value(elem))),
            other => unreachable!(
                "a seam takes no `{other}`: its reader admits the bounded types alone \
                 (forge::seam::admits)"
            ),
        }
    }

    pub(super) fn of(ty: &SeamType) -> Self {
        match ty.value() {
            Some(value) => Shape::of_value(value),
            None => Shape::Handle,
        }
    }

    /// The shape of an operation's result `ty`, a record read from
    /// `records` with each field named as `language`'s record names it
    /// (docs/adr/0170, the amendment in order step 5), every other type as
    /// [`Self::of`] reads it.
    pub(super) fn of_result(
        ty: &SeamType,
        records: &BTreeMap<String, ResultRecord>,
        language: crate::generator::Language,
    ) -> Self {
        let Some(alias) = ty.record_alias() else {
            return Shape::of(ty);
        };
        let Some(record) = records.get(alias) else {
            unreachable!(
                "the record `{alias}` an operation answers is read where the seam is checked \
                 (forge::seam::check)"
            )
        };
        Shape::Record(
            record
                .fields
                .iter()
                .map(|(name, ty)| RecordField {
                    name: name.clone(),
                    ident: event_schema_field_ident(name, language),
                    shape: Shape::of_value(ty),
                })
                .collect(),
        )
    }

    /// The place `place` read as a value of this shape in `dialect`: in Rust a
    /// text as its UTF-8 bytes, and in C11 as the bytes before its terminator,
    /// so that it is measured, sliced and compared as the contract module
    /// explores it, a byte string of them. A list of a count is read in Rust
    /// as the slice of the values it holds, whatever holds them, and a value
    /// that may be absent as the `Option` it is, its present value read where
    /// a word of the contract reaches it. None where the dialect has no
    /// translation of the shape.
    fn read(&self, place: String, dialect: Dialect) -> Option<String> {
        match (self, dialect) {
            (_, Dialect::C11) => Some(self.read_c11(place, C::Proof)),
            (_, Dialect::C11Call) => Some(self.read_c11(place, C::Call)),
            (Shape::Int, Dialect::Rust) => Some(format!("({place} as i128)")),
            (Shape::Int, Dialect::Verus) => Some(format!("({place} as int)")),
            (Shape::Bytes | Shape::Sequence(_), Dialect::Rust) => {
                Some(format!("{place}.as_slice()"))
            }
            (Shape::Text, Dialect::Rust) => Some(format!("{place}.as_bytes()")),
            (Shape::Bool | Shape::Enum, _)
            | (Shape::List(_) | Shape::Optional(_) | Shape::Handle, Dialect::Rust) => Some(place),
            (
                Shape::Bytes
                | Shape::Text
                | Shape::List(_)
                | Shape::Sequence(_)
                | Shape::Optional(_)
                | Shape::Handle,
                Dialect::Verus,
            )
            | (Shape::Record(_), Dialect::Rust | Dialect::Verus) => None,
        }
    }

    /// The present value `value` of a value that may be absent, whose element
    /// is this shape, read as a value of it in `dialect`: `value` is the name
    /// Rust binds the present value by, and in C11 the place of it.
    fn read_present(&self, value: String, dialect: Dialect) -> String {
        match dialect.c() {
            Some(c) => self.read_c11(value, c),
            None => match self {
                Shape::Int => format!("({value} as i128)"),
                Shape::Bytes => format!("{value}.as_slice()"),
                Shape::Text => format!("{value}.as_bytes()"),
                _ => value,
            },
        }
    }

    /// The Rust `Option` at `place`, whose element is this shape, as a
    /// contract reads its present value from it: borrowed where the element is
    /// held in a buffer (a byte string, a text), which a read must leave in
    /// its place, and as it is where the element is copied.
    fn lent(&self, place: &str) -> String {
        match self {
            Shape::Bytes | Shape::Text => format!("{place}.as_ref()"),
            _ => place.to_string(),
        }
    }

    /// The place `place` read as a value of this shape in the C11 `c`: a byte
    /// string as the view of its bytes and its length, and a text, which C11
    /// holds in a buffer its text begins and a NUL ends, as the view of the
    /// bytes before the NUL, so that no byte past its length is read. At a
    /// call, where no proof holds a byte string to its bound, its length is
    /// read no further than its buffer.
    fn read_c11(&self, place: String, c: C) -> String {
        match (self, c) {
            (Shape::Int, _) => format!("(({})({place}))", c.int()),
            (Shape::Bytes, C::Proof) => format!("{C_VIEW}(({place}).data, ({place}).len)"),
            (Shape::Bytes, C::Call) => {
                format!("sce_seam_bytes(({place}).data, ({place}).len, sizeof (({place}).data))")
            }
            (Shape::Text, _) => c_text_view(&place, c),
            (
                Shape::Bool
                | Shape::Enum
                | Shape::List(_)
                | Shape::Sequence(_)
                | Shape::Optional(_)
                | Shape::Handle
                | Shape::Record(_),
                _,
            ) => place,
        }
    }
}

/// `code` without the parentheses around the whole of it, where it has them:
/// what a place of Rust that delimits its own operand writes it as (an
/// argument, a match arm, a closure's body), where Rust warns of parentheses
/// (`unused_parens`) and the unit a checked caller is written in allows none.
fn bare(code: &str) -> &str {
    let Some(inner) = code
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return code;
    };
    // The first parenthesis closes at the last character only where no
    // parenthesis within closes one it did not open; a text's own are none.
    let mut depth = 0usize;
    let mut in_text = false;
    let mut escaped = false;
    for c in inner.chars() {
        if in_text {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => in_text = true,
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return code;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    inner
}

/// The count of the values the C11 list of a count `list` holds, read at a
/// call: no further than the places the list has, since no proof holds the
/// count a body answered to its bound there.
fn c_held(list: &str) -> String {
    let places = format!("sizeof (({list}).items) / sizeof (({list}).items[0])");
    format!("((({list}).len <= {places}) ? ({list}).len : {places})")
}

/// What a clause read at a call of C11 reads in the place of a value of
/// `shape` that it has none of, the flag cleared: zero, false, the empty byte
/// string, and for a value of an enumeration, whose type a clause does not
/// name, whatever `place` holds.
fn c_no_value(shape: &Shape, place: &str) -> String {
    let cleared = format!("sce_seam_undefined(&{C_CALL_DEFINED})");
    match shape {
        Shape::Int => cleared,
        Shape::Bool => format!("({cleared} != 0)"),
        Shape::Bytes | Shape::Text => {
            format!("((void){cleared}, sce_seam_view((const uint8_t *)\"\", 0u))")
        }
        _ => format!("((void){cleared}, {place})"),
    }
}

/// Whether the C11 values `a` and `b` of `shape`, each read as its shape is
/// ([`Shape::read_c11`]), are equal in the C11 `c`: a byte string and a text
/// by their lengths and the bytes within them; a fixed array element by
/// element, in a harness by a loop of its length whose index is named for
/// `depth`, and at a call by its bytes, since the header of a seam is standard
/// C11, which has no loop inside an expression, and a seam's fixed array holds
/// truth values, integers or values of an enumeration, none of which has a byte
/// of padding; a list of a count by its count and the elements within it, in a
/// harness by such a loop and at a call by the bytes of the values it holds; a
/// value that may be absent by its presence and, where it is present, its
/// value; every other value by `==`.
fn c_equal(shape: &Shape, a: &str, b: &str, depth: usize, c: C) -> String {
    match (shape, c) {
        (Shape::Bytes | Shape::Text, _) => format!("{}({a}, {b})", c.same_bytes()),
        (Shape::Sequence(element), C::Proof) => {
            let index = format!("sce_seam_proof_i{depth}");
            let same = format!("sce_seam_proof_same{depth}");
            let left = element.read_c11(format!("({a}).items[{index}]"), c);
            let right = element.read_c11(format!("({b}).items[{index}]"), c);
            format!(
                "(({a}).len == ({b}).len && ({{ bool {same} = true; for (size_t {index} = 0; \
                 {index} < ({a}).len; ++{index}) {{ {same} = {same} && {}; }} {same}; }}))",
                c_equal(element, &left, &right, depth + 1, c)
            )
        }
        (Shape::Sequence(element), C::Call) => {
            assert!(
                matches!(**element, Shape::Bool | Shape::Int | Shape::Enum),
                "a list of byte strings or of texts is compared at no call of C11 \
                 (`Translator::term`)"
            );
            let held = c_held(a);
            let items = |of: &str| {
                format!("sce_seam_items(({of}).items, {held} * sizeof (({of}).items[0]))")
            };
            format!(
                "(({a}).len == ({b}).len && {}({}, {}))",
                c.same_bytes(),
                items(a),
                items(b)
            )
        }
        (Shape::Optional(element), _) => {
            let left = element.read_c11(format!("({a}).value"), c);
            let right = element.read_c11(format!("({b}).value"), c);
            format!(
                "(({a}).present == ({b}).present && (!({a}).present || {}))",
                c_equal(element, &left, &right, depth, c)
            )
        }
        (Shape::List(element), C::Proof) => {
            let index = format!("sce_seam_proof_i{depth}");
            let same = format!("sce_seam_proof_same{depth}");
            let left = element.read_c11(format!("({a}).items[{index}]"), c);
            let right = element.read_c11(format!("({b}).items[{index}]"), c);
            format!(
                "({{ bool {same} = true; for (size_t {index} = 0; {index} < sizeof ({a}).items / \
                 sizeof ({a}).items[0]; ++{index}) {{ {same} = {same} && {}; }} {same}; }})",
                c_equal(element, &left, &right, depth + 1, c)
            )
        }
        (Shape::List(element), C::Call) => {
            assert!(
                matches!(**element, Shape::Bool | Shape::Int | Shape::Enum),
                "a seam's fixed array holds truth values, integers or values of an enumeration \
                 (forge::seam::admits)"
            );
            let items = |of: &str| format!("sce_seam_items(({of}).items, sizeof (({of}).items))");
            format!("{}({}, {})", c.same_bytes(), items(a), items(b))
        }
        (Shape::Bool | Shape::Int | Shape::Enum | Shape::Handle, _) => format!("({a} == {b})"),
        // C compares no two structs by `==`: a record is equal where each
        // field is.
        (Shape::Record(fields), _) => {
            let each: Vec<String> = fields
                .iter()
                .map(|f| {
                    let left = f.shape.read_c11(format!("({a}).{}", f.ident), c);
                    let right = f.shape.read_c11(format!("({b}).{}", f.ident), c);
                    c_equal(&f.shape, &left, &right, depth, c)
                })
                .collect();
            if each.is_empty() {
                "true".to_string()
            } else {
                format!("({})", each.join(" && "))
            }
        }
    }
}

/// Whether the C11 places `a` and `b`, each a value of `shape`, hold the same
/// value: what the harness of a C11 body asserts of a field its frame leaves
/// out, and of the abstract state an init must make.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn c_same(shape: &Shape, a: &str, b: &str) -> String {
    c_equal(
        shape,
        &shape.read_c11(a.to_string(), C::Proof),
        &shape.read_c11(b.to_string(), C::Proof),
        0,
        C::Proof,
    )
}

/// An integer as a constant of the type the C11 `c` reads an integer in, 128
/// bits wide, which no decimal constant of C writes beyond 64 bits: None for
/// one whose magnitude does not fit them.
fn c_wide(value: i128, c: C) -> Option<String> {
    let magnitude = u64::try_from(value.unsigned_abs()).ok()?;
    let int = c.int();
    Some(if value < 0 {
        format!("(-(({int}){magnitude}ULL))")
    } else {
        format!("(({int}){magnitude}ULL)")
    })
}

/// A name a contract reads: its Rust identifier and its shape.
#[derive(Debug, Clone)]
pub(super) struct Named {
    ident: String,
    shape: Shape,
}

impl Named {
    /// The value `ident` names in the generated code, of `shape`.
    pub(super) fn new(ident: String, shape: Shape) -> Self {
        Self { ident, shape }
    }

    /// The value it names in the generated code.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn ident(&self) -> &str {
        &self.ident
    }
}

/// Where the names of one contract are read: the fields it reads bare, after
/// the call (`now`) and inside `old` (`then`); the world state's fields as
/// `world.<path>` likewise, each by its path below `world`; the state of the
/// seams below, `world.<alias>.<field>` and `world.<alias>.world.<field>`,
/// likewise, where it is held apart from the world state; its parameters; and
/// its result.
pub(super) struct Reading<'r> {
    pub(super) bare: &'r BTreeMap<String, Named>,
    pub(super) bare_now: &'r str,
    pub(super) bare_then: &'r str,
    pub(super) world: &'r BTreeMap<String, Named>,
    pub(super) world_now: &'r str,
    pub(super) world_then: &'r str,
    pub(super) below: &'r BTreeMap<String, Named>,
    pub(super) below_now: &'r str,
    pub(super) below_then: &'r str,
    pub(super) params: BTreeMap<String, Named>,
    pub(super) result: Option<Shape>,
}

impl<'r> Reading<'r> {
    /// The names a clause checked at a call reads (docs/adr/0170, the amendment
    /// of order step 6, item 5): the operation's parameters, as `params` holds
    /// them, and its result, of `result`'s shape where it answers one. No field
    /// is read, so `none`, the empty map, stands for both kinds of field.
    pub(super) fn at_the_call(
        params: BTreeMap<String, Named>,
        result: Option<Shape>,
        none: &'r BTreeMap<String, Named>,
    ) -> Self {
        Self {
            bare: none,
            bare_now: "",
            bare_then: "",
            world: none,
            world_now: "",
            world_then: "",
            below: none,
            below_now: "",
            below_then: "",
            params,
            result,
        }
    }
}

/// The translation of a contract's condition into Rust, into Verus's
/// specifications, or into C11. `enums` are the aliases of the seam's
/// enumerations, whose variants a condition names.
pub(super) struct Translator<'t> {
    m: &'t SeamModel,
    l: &'t LangCtx,
    enums: &'t BTreeSet<String>,
    dialect: Dialect,
    /// The place a function of the world is applied at, where the
    /// translation's code holds one: the Kani harness's world, which answers
    /// each by a memo of its own ([`apply_method`]). None where a contract
    /// that applies one has no translation.
    functions: Option<&'t str>,
}

/// A translated expression: its Rust text and its shape.
struct Term {
    code: String,
    shape: Shape,
}

impl<'t> Translator<'t> {
    /// The translation of the contracts of `m`, its enumerations' variants
    /// named as `l` names them.
    pub(super) fn new(m: &'t SeamModel, l: &'t LangCtx, enums: &'t BTreeSet<String>) -> Self {
        Self {
            m,
            l,
            enums,
            dialect: Dialect::Rust,
            functions: None,
        }
    }

    /// The same translation, each function of the world applied at `place`
    /// (docs/adr/0170, the amendment of 2026-12-07): `<place>.sce_apply_<name>(..)`,
    /// a method of the world that answers the same for the same arguments.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn applying_functions_at(mut self, place: &'t str) -> Self {
        self.functions = Some(place);
        self
    }

    /// The translation of the contracts of `m` into Verus's specifications
    /// (docs/adr/0170, the amendment in order step 7).
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn verus(m: &'t SeamModel, l: &'t LangCtx, enums: &'t BTreeSet<String>) -> Self {
        Self {
            m,
            l,
            enums,
            dialect: Dialect::Verus,
            functions: None,
        }
    }

    /// `place` read as a value of `shape`, or the refusal of `node` where
    /// the dialect has no translation of the shape.
    fn read(
        &self,
        shape: &Shape,
        place: String,
        node: &TypedExpr,
        cond: &str,
    ) -> Result<String, ForgeError> {
        shape.read(place, self.dialect).ok_or_else(|| {
            self.untranslated(
                node,
                cond,
                "a byte string, a fixed array, a list, a value that may be absent or a handle in \
                 Verus's specification",
            )
        })
    }

    /// The translation of the contracts of `m` into C11, its enumerations'
    /// variants named as `l`, a C11 context, names them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn c11(m: &'t SeamModel, l: &'t LangCtx, enums: &'t BTreeSet<String>) -> Self {
        Self {
            m,
            l,
            enums,
            dialect: Dialect::C11,
            functions: None,
        }
    }

    /// The translation of the clauses a call of `m` checks into C11 as it
    /// runs ([`Dialect::C11Call`]), its enumerations' variants named as `l`, a
    /// C11 context, names them. Written on every target, as the Rust caller's
    /// is, since the header of a seam is.
    pub(super) fn c11_call(m: &'t SeamModel, l: &'t LangCtx, enums: &'t BTreeSet<String>) -> Self {
        Self {
            m,
            l,
            enums,
            dialect: Dialect::C11Call,
            functions: None,
        }
    }

    /// `clause` as one condition of the translator's language.
    pub(super) fn condition(
        &self,
        clause: &ContractClause,
        reading: &Reading<'_>,
    ) -> Result<String, ForgeError> {
        let tree = parse_to_ast(&clause.cond).map_err(|_| {
            refused(
                self.m,
                format!("the harness cannot read the condition `{}`", clause.cond),
            )
        })?;
        Ok(self.term(&tree, reading, true, &clause.cond)?.code)
    }

    fn untranslated(&self, node: &TypedExpr, cond: &str, what: &str) -> ForgeError {
        let written = node
            .span
            .clone()
            .and_then(|span| cond.get(span))
            .unwrap_or(cond);
        refused(
            self.m,
            format!(
                "the harness has no translation of {what} in `{}`",
                written.split_whitespace().collect::<Vec<_>>().join(" ")
            ),
        )
    }

    /// `node` in the translator's language, the values the call changes read
    /// after it where `now` says so, and before it inside `old`.
    fn term(
        &self,
        node: &TypedExpr,
        reading: &Reading<'_>,
        now: bool,
        cond: &str,
    ) -> Result<Term, ForgeError> {
        let dialect = self.dialect;
        let named = |prefix: &str, name: &Named| -> Result<Term, ForgeError> {
            Ok(Term {
                code: self.read(&name.shape, format!("{prefix}.{}", name.ident), node, cond)?,
                shape: name.shape.clone(),
            })
        };
        match &node.kind {
            ExprKind::BoolLit(value) => Ok(Term {
                code: value.to_string(),
                shape: Shape::Bool,
            }),
            ExprKind::NumberLit(text) => match (parse_int_literal(text), dialect) {
                (Some(value), Dialect::Rust) => Ok(Term {
                    code: format!("{value}i128"),
                    shape: Shape::Int,
                }),
                (Some(value), Dialect::Verus) => Ok(Term {
                    code: format!("({value} as int)"),
                    shape: Shape::Int,
                }),
                (Some(value), Dialect::C11) => match c_wide(value, C::Proof) {
                    Some(code) => Ok(Term {
                        code,
                        shape: Shape::Int,
                    }),
                    None => Err(self.untranslated(node, cond, "a number wider than 64 bits")),
                },
                (Some(value), Dialect::C11Call) => match c_wide(value, C::Call) {
                    Some(code) => Ok(Term {
                        code,
                        shape: Shape::Int,
                    }),
                    None => Err(self.untranslated(node, cond, "a number wider than 64 bits")),
                },
                (None, _) => Err(self.untranslated(node, cond, "a number that is no integer")),
            },
            ExprKind::Ident(name) if name == RESULT => match &reading.result {
                Some(Shape::Record(_)) => Err(self.untranslated(
                    node,
                    cond,
                    "a record whole, which a contract reads field by field",
                )),
                Some(shape) => Ok(Term {
                    code: self.read(shape, RESULT.to_string(), node, cond)?,
                    shape: shape.clone(),
                }),
                None => {
                    Err(self.untranslated(node, cond, "`result` of a call that answers nothing"))
                }
            },
            ExprKind::Ident(name) => {
                if let Some(param) = reading.params.get(name) {
                    return Ok(Term {
                        code: self.read(&param.shape, param.ident.clone(), node, cond)?,
                        shape: param.shape.clone(),
                    });
                }
                match reading.bare.get(name) {
                    Some(field) => named(
                        if now {
                            reading.bare_now
                        } else {
                            reading.bare_then
                        },
                        field,
                    ),
                    None => Err(self.untranslated(node, cond, &format!("the name `{name}`"))),
                }
            }
            ExprKind::NullLit => Err(self.untranslated(
                node,
                cond,
                "`null` where no `===` and no `!==` compares a value that may be absent with it",
            )),
            ExprKind::Member { object, property } => {
                // The present value of a value that may be absent, `x.value`,
                // which the contract's typing admits where the clause has
                // proven it present. A record's field and a variant named
                // `value` are of no such value, and are read below.
                if property == OPTIONAL_VALUE {
                    if let Ok(Term {
                        code,
                        shape: Shape::Optional(element),
                    }) = self.term(object, reading, now, cond)
                    {
                        return Ok(Term {
                            code: self.present_value(&element, &code),
                            shape: *element,
                        });
                    }
                }
                let world_path = dotted_path(node).and_then(|path| {
                    path.strip_prefix(WORLD)
                        .and_then(|rest| rest.strip_prefix('.'))
                        .map(str::to_string)
                });
                if let Some(path) = world_path {
                    if let Some(field) = reading.world.get(&path) {
                        return named(
                            if now {
                                reading.world_now
                            } else {
                                reading.world_then
                            },
                            field,
                        );
                    }
                    return match reading.below.get(&path) {
                        Some(field) => named(
                            if now {
                                reading.below_now
                            } else {
                                reading.below_then
                            },
                            field,
                        ),
                        None => Err(self.untranslated(node, cond, &format!("`world.{path}`"))),
                    };
                }
                // A field of a record the operation answers, `result.<field>`
                // (the amendment in order step 5).
                if let (ExprKind::Ident(name), Some(Shape::Record(fields))) =
                    (&object.kind, &reading.result)
                {
                    if name == RESULT {
                        let Some(field) = fields.iter().find(|f| f.name == *property) else {
                            return Err(self.untranslated(
                                node,
                                cond,
                                &format!("the field `{property}` of the result"),
                            ));
                        };
                        return Ok(Term {
                            code: self.read(
                                &field.shape,
                                format!("{RESULT}.{}", field.ident),
                                node,
                                cond,
                            )?,
                            shape: field.shape.clone(),
                        });
                    }
                }
                match &object.kind {
                    ExprKind::Ident(alias) if self.enums.contains(alias) => Ok(Term {
                        code: variant(self.l, alias, property),
                        shape: Shape::Enum,
                    }),
                    _ => Err(self.untranslated(node, cond, "a member")),
                }
            }
            ExprKind::Index { object, index } => {
                let list = self.term(object, reading, now, cond)?;
                let (element, counted) = match list.shape {
                    Shape::List(element) => (element, false),
                    Shape::Sequence(element) => (element, true),
                    _ => return Err(self.untranslated(node, cond, "the reading of one byte")),
                };
                let index = self.term(index, reading, now, cond)?;
                let place = match dialect {
                    Dialect::Rust | Dialect::Verus => {
                        format!("{}[({}) as usize]", list.code, index.code)
                    }
                    // An element of a list of a count is one of the values it
                    // holds: C11 keeps a place for each up to the bound, so the
                    // harness asserts what Rust's slice does, that the index is
                    // within the count.
                    Dialect::C11 if counted => format!(
                        "(*({{ size_t sce_seam_proof_at = (size_t)({}); \
                         __CPROVER_assert(sce_seam_proof_at < ({list}).len, \"an element of a \
                         list is read within its count\"); &({list}).items[sce_seam_proof_at]; \
                         }}))",
                        index.code,
                        list = list.code
                    ),
                    Dialect::C11 => format!("({}).items[(size_t)({})]", list.code, index.code),
                    // At a call no proof holds the index within the count of
                    // a list, nor the count within the places the list has.
                    Dialect::C11Call if counted => format!(
                        "({list}).items[sce_seam_index({index}, {held}, &{C_CALL_DEFINED})]",
                        list = list.code,
                        index = index.code,
                        held = c_held(&list.code)
                    ),
                    // At a call no proof holds the index within the array.
                    Dialect::C11Call => format!(
                        "({list}).items[sce_seam_index({index}, sizeof (({list}).items) / sizeof \
                         (({list}).items[0]), &{C_CALL_DEFINED})]",
                        list = list.code,
                        index = index.code
                    ),
                };
                Ok(Term {
                    code: self.read(&element, place, node, cond)?,
                    shape: *element,
                })
            }
            ExprKind::Call { callee, args, .. } => {
                let ExprKind::Ident(function) = &callee.kind else {
                    return Err(self.untranslated(node, cond, "a call"));
                };
                if let Some(applied) = self.m.function(function) {
                    return self.apply(applied, args, reading, now, node, cond);
                }
                match (function.as_str(), args.as_slice()) {
                    (OLD, [value]) => self.term(value, reading, false, cond),
                    (LEN | SLICE, _) if dialect == Dialect::Verus => {
                        Err(self.untranslated(node, cond, "a byte string in Verus's specification"))
                    }
                    (LEN, [value]) => {
                        let value = self.term(value, reading, now, cond)?.code;
                        Ok(Term {
                            code: match dialect {
                                Dialect::Rust | Dialect::Verus => {
                                    format!("({value}.len() as i128)")
                                }
                                Dialect::C11 => format!("((__int128)({value}).len)"),
                                Dialect::C11Call => format!("((sce_seam_int_t)({value}).len)"),
                            },
                            shape: Shape::Int,
                        })
                    }
                    (SLICE, [bytes, from, to]) => {
                        let bytes = self.term(bytes, reading, now, cond)?.code;
                        let from = self.term(from, reading, now, cond)?.code;
                        let to = self.term(to, reading, now, cond)?.code;
                        Ok(Term {
                            code: match dialect {
                                Dialect::Rust | Dialect::Verus => {
                                    format!("(&{bytes}[({from}) as usize..({to}) as usize])")
                                }
                                Dialect::C11 => format!("{C_SLICE}({bytes}, {from}, {to})"),
                                Dialect::C11Call => format!(
                                    "sce_seam_slice({bytes}, {from}, {to}, &{C_CALL_DEFINED})"
                                ),
                            },
                            shape: Shape::Bytes,
                        })
                    }
                    _ => Err(self.untranslated(node, cond, &format!("the call `{function}`"))),
                }
            }
            ExprKind::Unary { op, operand } => {
                let inner = self.term(operand, reading, now, cond)?;
                let code = match op {
                    UnaryOp::Pos => return Ok(inner),
                    UnaryOp::Neg if dialect == Dialect::C11Call => {
                        format!("sce_seam_neg({}, &{C_CALL_DEFINED})", inner.code)
                    }
                    UnaryOp::Neg => format!("(-{})", inner.code),
                    UnaryOp::Not => format!("(!{})", inner.code),
                    UnaryOp::BitNot => return Err(self.untranslated(node, cond, "`~`")),
                };
                Ok(Term {
                    code,
                    shape: inner.shape,
                })
            }
            ExprKind::Binary { op, left, right } => {
                if let (Dialect::Verus, BinOp::Div | BinOp::Mod) = (self.dialect, op) {
                    let function = if matches!(op, BinOp::Div) {
                        VERUS_QUOT
                    } else {
                        VERUS_REM
                    };
                    return Ok(Term {
                        code: format!(
                            "{function}({}, {})",
                            self.term(left, reading, now, cond)?.code,
                            self.term(right, reading, now, cond)?.code
                        ),
                        shape: Shape::Int,
                    });
                }
                // `x === null` and `x !== null`: whether a value that may be
                // absent holds one.
                if matches!(op, BinOp::StrictEq | BinOp::StrictNeq) {
                    let tested = match (&left.kind, &right.kind) {
                        (ExprKind::NullLit, ExprKind::NullLit) => {
                            return Ok(Term {
                                code: (*op == BinOp::StrictEq).to_string(),
                                shape: Shape::Bool,
                            });
                        }
                        (ExprKind::NullLit, _) => Some(right),
                        (_, ExprKind::NullLit) => Some(left),
                        _ => None,
                    };
                    if let Some(tested) = tested {
                        let value = self.term(tested, reading, now, cond)?;
                        if !matches!(value.shape, Shape::Optional(_)) {
                            return Err(self.untranslated(
                                node,
                                cond,
                                "`null` beside a value that is never absent",
                            ));
                        }
                        return Ok(Term {
                            code: self.absence(&value.code, *op == BinOp::StrictEq),
                            shape: Shape::Bool,
                        });
                    }
                }
                if *op == BinOp::Coalesce {
                    return self.otherwise(left, right, reading, now, node, cond);
                }
                let (symbol, shape) = match op {
                    BinOp::Add => ("+", Shape::Int),
                    BinOp::Sub => ("-", Shape::Int),
                    BinOp::Mul => ("*", Shape::Int),
                    // The expression language's quotient and remainder are
                    // truncated toward zero, as Rust's are.
                    BinOp::Div => ("/", Shape::Int),
                    BinOp::Mod => ("%", Shape::Int),
                    BinOp::StrictEq => ("==", Shape::Bool),
                    BinOp::StrictNeq => ("!=", Shape::Bool),
                    BinOp::Lt => ("<", Shape::Bool),
                    BinOp::Gt => (">", Shape::Bool),
                    BinOp::LtEq => ("<=", Shape::Bool),
                    BinOp::GtEq => (">=", Shape::Bool),
                    BinOp::And => ("&&", Shape::Bool),
                    BinOp::Or => ("||", Shape::Bool),
                    other => {
                        return Err(self.untranslated(node, cond, &format!("`{}`", other.token())));
                    }
                };
                let left = self.term(left, reading, now, cond)?;
                let right = self.term(right, reading, now, cond)?;
                // A value that may be absent is compared with one, and with a
                // value that is never absent, which it equals where it holds
                // that value; no other operator reads one whole.
                let optional = matches!(left.shape, Shape::Optional(_))
                    || matches!(right.shape, Shape::Optional(_));
                if optional {
                    let equal = match (op, &left.shape, &right.shape) {
                        (
                            BinOp::StrictEq | BinOp::StrictNeq,
                            Shape::Optional(l),
                            Shape::Optional(r),
                        ) => match dialect.c() {
                            Some(c) => c_equal(&left.shape, &left.code, &right.code, 0, c),
                            None => format!(
                                "({} == {})",
                                self.widened(l, &left.code),
                                self.widened(r, &right.code)
                            ),
                        },
                        (BinOp::StrictEq | BinOp::StrictNeq, Shape::Optional(element), _) => {
                            self.holds(element, &left.code, &right.code)
                        }
                        (BinOp::StrictEq | BinOp::StrictNeq, _, Shape::Optional(element)) => {
                            self.holds(element, &right.code, &left.code)
                        }
                        _ => {
                            return Err(self.untranslated(
                                node,
                                cond,
                                &format!("`{}` of a value that may be absent", op.token()),
                            ));
                        }
                    };
                    return Ok(Term {
                        code: if *op == BinOp::StrictEq {
                            equal
                        } else {
                            format!("(!{equal})")
                        },
                        shape: Shape::Bool,
                    });
                }
                // C11 compares no two byte strings, texts, fixed arrays or
                // lists by `==`, and orders none of them.
                let whole = matches!(
                    left.shape,
                    Shape::Bytes | Shape::Text | Shape::List(_) | Shape::Sequence(_)
                );
                // A fixed array and a list of a count are two structs in C11,
                // the one with no count to compare.
                if dialect.c().is_some()
                    && matches!(
                        (&left.shape, &right.shape),
                        (Shape::List(_), Shape::Sequence(_)) | (Shape::Sequence(_), Shape::List(_))
                    )
                {
                    return Err(self.untranslated(
                        node,
                        cond,
                        "the comparison of a fixed array with a list of a count",
                    ));
                }
                // At a call, C11 has no loop inside an expression, so a list
                // is compared by the bytes of the values it holds, which a
                // byte string and a text, whose buffers hold bytes that are no
                // part of them, are not compared by.
                if dialect == Dialect::C11Call
                    && matches!(op, BinOp::StrictEq | BinOp::StrictNeq)
                    && matches!(&left.shape, Shape::Sequence(element)
                        if matches!(**element, Shape::Bytes | Shape::Text))
                {
                    return Err(self.untranslated(
                        node,
                        cond,
                        "the comparison of two lists of byte strings or of texts at a call of C11",
                    ));
                }
                // At a call, C11 gives the arithmetic of two integers no value
                // where it overflows or divides by zero: each is the function
                // of `sce/seam_call.h` that says so through the flag.
                let total = match op {
                    BinOp::Add => Some("sce_seam_add"),
                    BinOp::Sub => Some("sce_seam_sub"),
                    BinOp::Mul => Some("sce_seam_mul"),
                    BinOp::Div => Some("sce_seam_div"),
                    BinOp::Mod => Some("sce_seam_rem"),
                    _ => None,
                };
                let code = match (dialect.c(), op, total) {
                    (Some(C::Call), _, Some(function)) => format!(
                        "{function}({}, {}, &{C_CALL_DEFINED})",
                        left.code, right.code
                    ),
                    (Some(c), BinOp::StrictEq, _) if whole => {
                        c_equal(&left.shape, &left.code, &right.code, 0, c)
                    }
                    (Some(c), BinOp::StrictNeq, _) if whole => {
                        format!("(!{})", c_equal(&left.shape, &left.code, &right.code, 0, c))
                    }
                    (Some(_), BinOp::Lt | BinOp::Gt | BinOp::LtEq | BinOp::GtEq, _) if whole => {
                        return Err(self.untranslated(
                            node,
                            cond,
                            "the order of two byte strings, two texts, two fixed arrays or two lists",
                        ));
                    }
                    _ => format!("({} {symbol} {})", left.code, right.code),
                };
                Ok(Term { code, shape })
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.term(condition, reading, now, cond)?;
                let consequent = self.term(consequent, reading, now, cond)?;
                let alternate = self.term(alternate, reading, now, cond)?;
                // The two branches are one type in Rust and in C11: a value
                // that may be absent beside one that never is has none.
                if matches!(consequent.shape, Shape::Optional(_))
                    != matches!(alternate.shape, Shape::Optional(_))
                {
                    return Err(self.untranslated(
                        node,
                        cond,
                        "a conditional one of whose branches alone may be absent",
                    ));
                }
                // An `if` delimits its condition and the blocks its branches'
                // values end, so Rust writes each bare (`unused_parens`, which
                // a checked caller's unit allows none of); each term inside
                // keeps its own parentheses, so no branch begins with a block
                // that the rest of its value would follow.
                Ok(Term {
                    code: match dialect {
                        Dialect::Rust | Dialect::Verus => format!(
                            "(if {} {{ {} }} else {{ {} }})",
                            bare(&condition.code),
                            bare(&consequent.code),
                            bare(&alternate.code)
                        ),
                        Dialect::C11 | Dialect::C11Call => format!(
                            "(({}) ? ({}) : ({}))",
                            condition.code, consequent.code, alternate.code
                        ),
                    },
                    shape: consequent.shape,
                })
            }
            _ => Err(self.untranslated(node, cond, "a construct")),
        }
    }

    /// Whether the value that may be absent `value` holds none, where
    /// `absent` says so, or holds one.
    fn absence(&self, value: &str, absent: bool) -> String {
        match (self.dialect.c().is_some(), absent) {
            (true, true) => format!("(!({value}).present)"),
            (true, false) => format!("(({value}).present)"),
            (false, true) => format!("{value}.is_none()"),
            (false, false) => format!("{value}.is_some()"),
        }
    }

    /// The Rust `Option` `value`, whose element is of `element`'s shape, with
    /// its present value read as a contract reads that shape: an integer as
    /// `i128`, so two of two widths compare, and a byte string and a text as
    /// their bytes, so two of two bounds do.
    fn widened(&self, element: &Shape, value: &str) -> String {
        match element {
            Shape::Int | Shape::Bytes | Shape::Text => format!(
                "{}.map(|sce_v| {})",
                element.lent(value),
                bare(&element.read_present("sce_v".to_string(), self.dialect))
            ),
            _ => value.to_string(),
        }
    }

    /// Whether the value that may be absent `optional`, whose element is of
    /// `element`'s shape, holds the value `present`, a value read as that
    /// shape is: it holds one, and the one it holds equals it.
    fn holds(&self, element: &Shape, optional: &str, present: &str) -> String {
        match self.dialect.c() {
            Some(c) => format!(
                "(({optional}).present && {})",
                c_equal(
                    element,
                    &element.read_c11(format!("({optional}).value"), c),
                    present,
                    0,
                    c
                )
            ),
            None => {
                format!(
                    "({} == Some({}))",
                    self.widened(element, optional),
                    bare(present)
                )
            }
        }
    }

    /// The present value of the value that may be absent `optional`, whose
    /// element is of `element`'s shape, read as that shape is (`x.value`).
    /// The contract's typing admits the read where the clause has proven the
    /// value present, so the arm of none is never reached; the C11 harness
    /// asserts it, and at a call of C11 a read of none leaves the clause no
    /// value.
    fn present_value(&self, element: &Shape, optional: &str) -> String {
        match self.dialect.c() {
            Some(C::Proof) => format!(
                "({{ __CPROVER_assert(({optional}).present, \"the value of a value that may \
                 be absent is read where it is present\"); {}; }})",
                element.read_c11(format!("({optional}).value"), C::Proof)
            ),
            Some(C::Call) => {
                let place = format!("({optional}).value");
                format!(
                    "(({optional}).present ? {} : {})",
                    element.read_c11(place.clone(), C::Call),
                    c_no_value(element, &place)
                )
            }
            None => format!(
                "(match {} {{ Some(sce_v) => {}, None => unreachable!(\"the value of \
                 a value that may be absent is read where it is present\") }})",
                element.lent(optional),
                bare(&element.read_present("sce_v".to_string(), self.dialect))
            ),
        }
    }

    /// `left ?? right`: the present value of `left`, a value that may be
    /// absent, and `right` where it holds none. A default that may itself be
    /// absent leaves a value that may be, which no word of this translation
    /// reads from an expression, so it is refused by name.
    fn otherwise(
        &self,
        left: &TypedExpr,
        right: &TypedExpr,
        reading: &Reading<'_>,
        now: bool,
        node: &TypedExpr,
        cond: &str,
    ) -> Result<Term, ForgeError> {
        let value = self.term(left, reading, now, cond)?;
        let Shape::Optional(element) = value.shape else {
            return Err(self.untranslated(node, cond, "`??` on a value that is never absent"));
        };
        if matches!(right.kind, ExprKind::NullLit) {
            return Err(self.untranslated(node, cond, "`??` whose default is `null`"));
        }
        let default = self.term(right, reading, now, cond)?;
        if matches!(default.shape, Shape::Optional(_)) {
            return Err(self.untranslated(node, cond, "`??` whose default may itself be absent"));
        }
        let code = match (self.dialect.c(), element.as_ref()) {
            (Some(c), element) => format!(
                "((({value}).present) ? ({}) : ({}))",
                element.read_c11(format!("({}).value", value.code), c),
                default.code,
                value = value.code
            ),
            (None, Shape::Int | Shape::Bytes | Shape::Text) => format!(
                "{}.map_or({}, |sce_v| {})",
                element.lent(&value.code),
                bare(&default.code),
                bare(&element.read_present("sce_v".to_string(), self.dialect))
            ),
            (None, _) => {
                format!("{}.unwrap_or({})", value.code, bare(&default.code))
            }
        };
        Ok(Term {
            code,
            shape: *element,
        })
    }

    /// The function of the world `applied` applied to `args`: in the Rust of
    /// a translation that holds a world (`applying_functions_at`), the
    /// world's memo of it, `<place>.sce_apply_<name>(..)`, each argument read
    /// as its shape is (a byte string and a text as their bytes, an integer
    /// as `i128`), its answer read as its result's shape is. Every other
    /// translation has none: the checked caller holds no world, and Verus's and
    /// CBMC's harnesses apply no function (docs/adr/0170, the amendment of
    /// 2026-12-07).
    fn apply(
        &self,
        applied: &SeamCall,
        args: &[TypedExpr],
        reading: &Reading<'_>,
        now: bool,
        node: &TypedExpr,
        cond: &str,
    ) -> Result<Term, ForgeError> {
        let (Dialect::Rust, Some(place)) = (self.dialect, self.functions) else {
            return Err(self.untranslated(
                node,
                cond,
                &format!(
                    "the function `{}` of the world, which the Rust harness alone applies",
                    applied.name
                ),
            ));
        };
        let Some(SeamType::Value(answer)) = &applied.result else {
            unreachable!(
                "a function of the world answers a value: its reader requires one \
                 (forge::parser::seam::read_function)"
            )
        };
        let args = args
            .iter()
            .map(|arg| Ok(self.term(arg, reading, now, cond)?.code))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let shape = Shape::of_value(answer);
        Ok(Term {
            code: self.read(
                &shape,
                format!(
                    "{place}.{}({})",
                    apply_method(&applied.name),
                    args.join(", ")
                ),
                node,
                cond,
            )?,
            shape,
        })
    }

    /// Whether `clause` reads a field of `fields` bare or a field of the
    /// world, outside `old` or inside it, or applies a function of the world:
    /// a clause the checked caller leaves to the body's proof, since the
    /// caller holds neither the abstract state nor the world (docs/adr/0170,
    /// the amendment of order step 6, item 5, and the amendment of
    /// 2026-12-07).
    pub(super) fn reads_a_field(
        &self,
        clause: &ContractClause,
        fields: &BTreeSet<&str>,
        params: &[SeamParam],
    ) -> Result<bool, ForgeError> {
        let (bare, world) = self.fields(std::slice::from_ref(clause), fields, params)?;
        if !bare.is_empty() || !world.is_empty() {
            return Ok(true);
        }
        let tree = parse_to_ast(&clause.cond).map_err(|_| {
            refused(
                self.m,
                format!("the harness cannot read the condition `{}`", clause.cond),
            )
        })?;
        Ok(applies_a_function(&tree, self.m))
    }

    /// The fields `clauses` read, of `fields` read bare and of the world,
    /// inside `old` and outside it ([`fields_in`]).
    fn fields(
        &self,
        clauses: &[ContractClause],
        fields: &BTreeSet<&str>,
        params: &[SeamParam],
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), ForgeError> {
        let params: BTreeSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
        let mut bare = BTreeSet::new();
        let mut world = BTreeSet::new();
        for clause in clauses {
            let tree = parse_to_ast(&clause.cond).map_err(|_| {
                refused(
                    self.m,
                    format!("the harness cannot read the condition `{}`", clause.cond),
                )
            })?;
            fields_in(
                &tree,
                fields,
                &params,
                &|alias| self.enums.contains(alias),
                &mut bare,
                &mut world,
            );
        }
        Ok((bare, world))
    }
}

/// What a term a postcondition equates a chosen value to is, where it is one
/// name alone: a parameter of the call, or a field of the world state read
/// before the call, each by its document name.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Source {
    Param(String),
    Old(String),
}

/// A term a postcondition equates a value the call chooses to, read before
/// that value is chosen ([`Translator::equated`]): its Rust text, its shape,
/// and the name it is where it is one alone.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub(super) struct Equated {
    pub(super) code: String,
    pub(super) shape: Shape,
    pub(super) source: Option<Source>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Translator<'_> {
    /// The terms `clauses` equate `target` to, `result` or a field of the
    /// world state the clauses read bare after the call: for every `==` in
    /// any branch of any clause, outside `old`, with `target` alone on one
    /// side, the other side; with the value `target` holds where it may be
    /// absent, `target.value`, alone on one side, the other side, which is
    /// what it then holds; and with `target` on one side under `+` and `-`
    /// of terms read before it is chosen, the other side with those terms moved
    /// across, in the integers. A term is read before the value is chosen when
    /// it reads the call's parameters, the world state inside `old`, the
    /// seam's enumerations and literals, and, for a field, `result`, which a
    /// world call chooses first. What the clauses equate `target` to only
    /// through another value chosen with it is not among them.
    pub(super) fn equated(
        &self,
        clauses: &[ContractClause],
        target: &str,
        reading: &Reading<'_>,
    ) -> Result<Vec<Equated>, ForgeError> {
        let mut out = Vec::new();
        for clause in clauses {
            let tree = parse_to_ast(&clause.cond).map_err(|_| {
                refused(
                    self.m,
                    format!("the harness cannot read the condition `{}`", clause.cond),
                )
            })?;
            self.equalities(&tree, target, reading, &clause.cond, &mut out)?;
        }
        Ok(out)
    }

    /// The terms the equalities in `node` equate `target` to, into `out`.
    fn equalities(
        &self,
        node: &TypedExpr,
        target: &str,
        reading: &Reading<'_>,
        cond: &str,
        out: &mut Vec<Equated>,
    ) -> Result<(), ForgeError> {
        match &node.kind {
            // What `old` holds is the state before the call: no value the
            // call chooses is equated inside it.
            ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(function) if function == OLD) => {
                Ok(())
            }
            ExprKind::Binary { op, left, right } => {
                if *op == BinOp::StrictEq {
                    for (side, other) in [(left, right), (right, left)] {
                        if self.settled(other, target, reading, true) {
                            let term = self.term(other, reading, true, cond)?;
                            let equated = Equated {
                                code: term.code,
                                shape: term.shape,
                                source: self.source(other, reading),
                            };
                            self.isolate(side, equated, target, reading, cond, out)?;
                        }
                    }
                }
                self.equalities(left, target, reading, cond, out)?;
                self.equalities(right, target, reading, cond, out)
            }
            ExprKind::Unary { operand, .. } => self.equalities(operand, target, reading, cond, out),
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.equalities(condition, target, reading, cond, out)?;
                self.equalities(consequent, target, reading, cond, out)?;
                self.equalities(alternate, target, reading, cond, out)
            }
            ExprKind::Call { args, .. } => {
                for arg in args {
                    self.equalities(arg, target, reading, cond, out)?;
                }
                Ok(())
            }
            ExprKind::Index { object, index } => {
                self.equalities(object, target, reading, cond, out)?;
                self.equalities(index, target, reading, cond, out)
            }
            _ => Ok(()),
        }
    }

    /// `other`, which `side` equals, as a term `target` equals: itself where
    /// `side` is `target` alone or the value it holds, and where `side` adds
    /// or subtracts a term read before `target` is chosen, `other` with that
    /// term moved across.
    fn isolate(
        &self,
        side: &TypedExpr,
        other: Equated,
        target: &str,
        reading: &Reading<'_>,
        cond: &str,
        out: &mut Vec<Equated>,
    ) -> Result<(), ForgeError> {
        if self.is_target(side, target, reading) {
            out.push(other);
            return Ok(());
        }
        // The value `target` holds where it may be absent, `target.value`:
        // the term is what it holds, which `target` is tried at holding.
        if let ExprKind::Member { object, property } = &side.kind {
            if property == OPTIONAL_VALUE && self.is_target(object, target, reading) {
                out.push(other);
            }
            return Ok(());
        }
        let ExprKind::Binary { op, left, right } = &side.kind else {
            return Ok(());
        };
        if !matches!(op, BinOp::Add | BinOp::Sub) || other.shape != Shape::Int {
            return Ok(());
        }
        let subtract = *op == BinOp::Sub;
        let (rest, code) = if self.settled(right, target, reading, true) {
            // `rest + r == e` is `rest == e - r`; `rest - r == e` is
            // `rest == e + r`.
            let r = self.term(right, reading, true, cond)?.code;
            let sign = if subtract { "+" } else { "-" };
            (left, format!("({} {sign} {r})", other.code))
        } else if self.settled(left, target, reading, true) {
            // `l + rest == e` is `rest == e - l`; `l - rest == e` is
            // `rest == l - e`.
            let l = self.term(left, reading, true, cond)?.code;
            let code = if subtract {
                format!("({l} - {})", other.code)
            } else {
                format!("({} - {l})", other.code)
            };
            (right, code)
        } else {
            return Ok(());
        };
        let moved = Equated {
            code,
            shape: Shape::Int,
            source: None,
        };
        self.isolate(rest, moved, target, reading, cond, out)
    }

    /// Whether `node` is `target` read after the call.
    fn is_target(&self, node: &TypedExpr, target: &str, reading: &Reading<'_>) -> bool {
        match &node.kind {
            ExprKind::Ident(name) if name == RESULT => target == RESULT,
            ExprKind::Ident(name) => name == target && !reading.params.contains_key(name),
            _ => false,
        }
    }

    /// Whether `node` is read before `target` is chosen (`Translator::equated`),
    /// the fields of the world state read after the call where `now` says so.
    fn settled(&self, node: &TypedExpr, target: &str, reading: &Reading<'_>, now: bool) -> bool {
        match &node.kind {
            ExprKind::BoolLit(_) | ExprKind::NumberLit(_) => true,
            ExprKind::Ident(name) if name == RESULT => target != RESULT && reading.result.is_some(),
            ExprKind::Ident(name) => {
                reading.params.contains_key(name) || (!now && reading.bare.contains_key(name))
            }
            ExprKind::Member { object, .. } => {
                matches!(&object.kind, ExprKind::Ident(alias) if self.enums.contains(alias))
            }
            ExprKind::Call { callee, args, .. } => {
                let ExprKind::Ident(function) = &callee.kind else {
                    return false;
                };
                let inside = if function == OLD {
                    false
                } else if function == LEN || function == SLICE {
                    now
                } else {
                    return false;
                };
                args.iter()
                    .all(|arg| self.settled(arg, target, reading, inside))
            }
            ExprKind::Unary { operand, .. } => self.settled(operand, target, reading, now),
            ExprKind::Binary { left, right, .. } => {
                self.settled(left, target, reading, now)
                    && self.settled(right, target, reading, now)
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.settled(condition, target, reading, now)
                    && self.settled(consequent, target, reading, now)
                    && self.settled(alternate, target, reading, now)
            }
            // An element of a list of a count is read within its count, and
            // a term read before a value is chosen is read whatever the list
            // holds: what a list holds is tried as it stands
            // (`seam_world::witnesses`), and no term reads an element of it.
            ExprKind::Index { object, index } => {
                !self.counted(object, reading)
                    && self.settled(object, target, reading, now)
                    && self.settled(index, target, reading, now)
            }
            _ => false,
        }
    }

    /// Whether `node` names a list of a count, a parameter or a field of the
    /// world state, as it is or inside `old`.
    fn counted(&self, node: &TypedExpr, reading: &Reading<'_>) -> bool {
        match &node.kind {
            ExprKind::Ident(name) => reading
                .params
                .get(name)
                .or_else(|| reading.bare.get(name))
                .is_some_and(|named| matches!(named.shape, Shape::Sequence(_))),
            ExprKind::Call { callee, args, .. } => match (&callee.kind, args.as_slice()) {
                (ExprKind::Ident(function), [value]) => {
                    function == OLD && self.counted(value, reading)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The name `node` is, where it is a parameter alone or a field of the
    /// world state alone inside `old`.
    fn source(&self, node: &TypedExpr, reading: &Reading<'_>) -> Option<Source> {
        match &node.kind {
            ExprKind::Ident(name) if name != RESULT && reading.params.contains_key(name) => {
                Some(Source::Param(name.clone()))
            }
            ExprKind::Call { callee, args, .. } => match (&callee.kind, args.as_slice()) {
                (ExprKind::Ident(function), [value]) if function == OLD => match &value.kind {
                    ExprKind::Ident(name)
                        if !reading.params.contains_key(name)
                            && reading.bare.contains_key(name) =>
                    {
                        Some(Source::Old(name.clone()))
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }
}

/// A contract's condition on one line, as a message quotes it.
pub(super) fn quoted(clause: &ContractClause) -> String {
    clause.cond.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The parameters `params` by their document names, each taken in `scope`.
pub(super) fn param_shapes(
    params: &[SeamParam],
    scope: &mut Scope<'_>,
    of: &str,
) -> Result<BTreeMap<String, Named>, ForgeError> {
    let mut named = BTreeMap::new();
    for p in params {
        let ident = snake(&p.name);
        scope.take(&ident, format!("the parameter `{}` of {of}", p.name))?;
        named.insert(p.name.clone(), Named::new(ident, Shape::of(&p.sce_type)));
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use super::bare;

    /// Red if `bare` leaves the parentheses around a whole term, which a
    /// checked caller's unit then warns of (`unused_parens`); if it takes the
    /// parentheses of two terms side by side for one pair around both, which
    /// writes a term that does not parse; or if it counts a parenthesis a
    /// text holds.
    #[test]
    fn a_term_is_written_without_the_parentheses_around_the_whole_of_it() {
        assert_eq!(bare("(sce_v as i128)"), "sce_v as i128");
        assert_eq!(bare("((a as i128) + 1i128)"), "(a as i128) + 1i128");
        assert_eq!(bare("60i128"), "60i128");
        assert_eq!(bare("(a) + (b)"), "(a) + (b)");
        assert_eq!(bare("(f(\")\") + 1)"), "f(\")\") + 1");
        assert_eq!(bare("(f(\"\\\")\") + 1)"), "f(\"\\\")\") + 1");
    }
}
